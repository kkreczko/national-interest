use EntityRef as E;
use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

const UNIT: f64 = 1e-6;
fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).expect("country") }
fn game(seed: u64, k: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), seed, "en");
    let c = id(k);
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": "mine"}))).expect("reins");
    e.step_month(&[]);
    (e, c)
}
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Result<Outcome, String> { e.execute(Command::new(c, Source::Player, action, params)) }
fn boss(e: &Engine, c: CountryId) -> PersonId { ni_people::interest::leader(&e.world, c).unwrap() }
fn endow(e: &mut Engine, c: CountryId, sum: f64) {
    let p = boss(e, c);
    let x = e.world.person_mut(p);
    x.fortune.assets.push(Asset { kind: AssetKind::Cash, place: c, value: sum, declared: true, trace: 0.2, dirty: 0.0, frozen: None });
    x.wealth += sum;
    x.fortune.seen += sum;
}
fn rival(e: &Engine, c: CountryId) -> u8 { let p = &e.world.country(c).politics; let mine = e.world.person(boss(e, c)).party; (0..p.parties.len() as u8).filter(|i| p.parties[*i as usize].live() && !p.governing(*i) && Some(*i) != mine).max_by(|a, b| p.parties[*a as usize].polls.total_cmp(&p.parties[*b as usize].polls)).unwrap() }
fn view(e: &Engine, c: CountryId, party: u8, sum: f64) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, "cabinet.sway", &json!({"party": E::Party(c, party), "amount": sum})).expect("sway") }
fn vote_now(e: &mut Engine, c: CountryId) -> Election { let n = e.world.country(c).politics.elections.len(); let next = e.world.date.plus(1); e.world.country_mut(c).politics.next_election = Some(next); for _ in 0..3 { e.step_month(&[]); if e.world.country(c).politics.elections.len() > n { break; } } e.world.country(c).politics.elections[n].clone() }

#[test]
fn money_moves_odds_by_the_fitted_power_and_nothing_moves_nothing() {
    let (e, c) = game(5, "POL");
    let co = e.world.country(c);
    let own = campaign_money(&data(), co);
    let pot = campaign_pot(&data(), co);
    assert!((own.iter().sum::<f64>() / pot - 1.0).abs() < 1e-9);
    let r = ballot_rules(&data());
    assert_eq!(campaign_weight(&data(), co, own[0], 0.0, 0.0), 1.0);
    let k = campaign_weight(&data(), co, own[0], own[0] + r.floor * pot, 0.0);
    assert!((k - 2f64.powf(r.elasticity[0])).abs() < 1e-9, "{k}");
    let room = campaign_room(&data(), co, 0);
    assert!((room / (own[0] + r.floor * pot) - (r.reach.exp() - 1.0)).abs() < 1e-9);
    assert_eq!(campaign_weight(&data(), co, own[0], room, 0.0), campaign_weight(&data(), co, own[0], 50.0 * room, 0.0));
    let none = ni_politics::elections::gift_effect(&e.world, &data(), c, ElectionKind::Parliament, 0, 0.0);
    assert_eq!(none, ([0.0; 3], [0; 3]));
    let some = ni_politics::elections::gift_effect(&e.world, &data(), c, ElectionKind::Parliament, 0, own[0]).0;
    assert!(some[1] > 0.0 && some[0] > some[1] && some[2] > some[0] && some[2] < 0.03, "{some:?}");
}

#[test]
fn the_first_day_shows_every_way_and_says_that_money_waits_for_the_first_month() {
    let mut e = ni_server::new_engine(data(), 5, "en");
    let c = id("POL");
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.open();
    let first = view(&e, c, 0, 1e-3);
    let refused = act(&mut e, c, "people.fund_campaign", json!({"amount": 1e-3, "party": E::Party(c, 0), "way": "open"})).unwrap_err();
    let ways = first["gift"]["ways"].as_array().unwrap();
    assert!(ways.len() == GiftWay::OWN.len() && ways.iter().all(|x| x["stop"] == refused.as_str()), "{first}");
    e.step_month(&[]);
    let later = view(&e, c, 0, 1e-3);
    let (a, b) = (first["gift"]["free"].as_f64().unwrap(), later["gift"]["free"].as_f64().unwrap());
    println!("at hand on the first day {a:.3}, after a month {b:.3}");
    assert!(a > 0.0 && (a / b - 1.0).abs() < 0.5, "{a} {b}");
    assert!(later["gift"]["ways"][0]["stop"].is_null(), "{later}");
    for k in ["date", "rules", "ahead", "press", "policies"] { assert!(first[k].is_object(), "{k}"); }
    for k in ["districts", "threshold", "court", "settled"] { assert_eq!(first["rules"][k], later["rules"][k], "{k}"); }
    assert_eq!(first["press"], later["press"]);
    assert_eq!(first["ahead"]["kinds"].as_array().unwrap().len(), later["ahead"]["kinds"].as_array().unwrap().len());
}

#[test]
fn the_law_of_the_state_decides_what_a_gift_is() {
    let of = |k: &str| { let (e, c) = game(5, k); let l = party_law(&data(), e.world.country(c)); (l.limit.map(|x| (x * 1e6).round()), l.foreign, l.firms) };
    assert_eq!(of("FRA"), (Some(7500.0), true, true));
    assert_eq!(of("GBR"), (None, true, false));
    let (mut e, c) = game(5, "POL");
    endow(&mut e, c, 50.0);
    let who = rival(&e, c);
    let limit = party_law(&data(), e.world.country(c)).limit.unwrap();
    let err = act(&mut e, c, "people.fund_campaign", json!({"amount": 10.0 * limit, "party": E::Party(c, who), "way": "open"})).unwrap_err();
    assert!(err.contains("no more than"), "{err}");
    act(&mut e, c, "people.fund_campaign", json!({"amount": 0.6 * limit, "party": E::Party(c, who), "way": "open"})).unwrap();
    assert!(act(&mut e, c, "people.fund_campaign", json!({"amount": 0.6 * limit, "party": E::Party(c, who), "way": "open"})).is_err());
    let me = E::Person(boss(&e, c));
    assert!(e.world.interest.deals.iter().all(|d| d.payer != me));
    let p = data().policy("party_funding_limits");
    e.world.country_mut(c).policies[p.i()] = 0.0;
    let loose = party_law(&data(), e.world.country(c));
    assert!(loose.limit.is_none() && !loose.firms && loose.foreign, "{loose:?}");
}

#[test]
fn a_hidden_gift_moves_votes_and_leaves_a_hole_that_the_auditors_find() {
    let (mut e, c) = game(5, "POL");
    endow(&mut e, c, 200.0);
    let who = rival(&e, c);
    let taker = ni_people::interest::chest::head(&e.world, c, who, None).unwrap();
    { let t = &mut e.world.person_mut(taker).traits; t.integrity = 0.0; t.greed = 1.0; t.cunning = 1.0; }
    let v = view(&e, c, who, 40.0);
    let ways = v["gift"]["ways"].as_array().unwrap();
    assert!(ways[0]["stop"].is_string() && ways[1]["found"] == true && ways[1]["broken"].as_array().unwrap().len() == 2, "{v}");
    let out = act(&mut e, c, "people.fund_campaign", json!({"amount": 40.0, "party": E::Party(c, who), "way": "quiet"})).unwrap();
    assert_eq!(out.key, "result.people.fund_campaign");
    let x = vote_now(&mut e, c);
    let chest = x.chests.iter().find(|k| k.party == who).expect("the gift is in the record of the vote");
    println!("own {:.1} given {:.1} votes {:?} seats {:?}", chest.own, chest.given(), chest.votes, chest.seats);
    assert!(chest.given() >= 40.0 && chest.votes[0] > 0.0 && chest.votes[1] < chest.votes[0] && chest.votes[2] > chest.votes[0]);
    assert!(e.world.country(c).politics.parties.iter().all(|q| q.chest.is_empty()));
    let funds = e.world.country(c).politics.parties[who as usize].funds;
    for _ in 0..=ballot_rules(&data()).audit_months { e.step_month(&[]); }
    assert!(e.world.events.iter().any(|x| x.key == "people.campaign_accounts" && x.countries.contains(&c)), "no audit");
    assert!(e.world.interest.probes.iter().any(|p| p.who == taker), "no case");
    assert!(e.world.country(c).politics.parties[who as usize].funds < funds);
}

#[test]
fn a_go_between_covers_part_of_the_hole_and_shields_the_giver() {
    let (mut e, c) = game(5, "POL");
    endow(&mut e, c, 200.0);
    let me = boss(&e, c);
    let own = e.world.person(me).party.unwrap_or(e.world.country(c).politics.government.coalition[0]);
    act(&mut e, c, "people.fund_campaign", json!({"amount": 1.0, "party": E::Party(c, own), "way": "between"})).unwrap();
    let d = e.world.interest.deals.iter().find(|d| d.what == "campaign" && d.payer == E::Person(me)).unwrap().clone();
    let g = &e.world.country(c).politics.parties[own as usize].chest.iter().find(|g| g.from == E::Person(me)).unwrap();
    assert!(d.via.is_some() && g.shown > 0.0 && g.shown < g.sum, "{d:?} {g:?}");
    let mut w = e.world.clone();
    let ctx = e.ctx();
    let n = ni_people::interest::deals::secret_index(&w, d.taker, d.id).unwrap();
    w.person_mut(d.taker).secrets[n].public = true;
    ni_people::interest::deals::month(&mut w, &ctx);
    let x = w.events.iter().rfind(|x| x.key == "people.campaign_front").expect("a straw donor in the news");
    assert!(!x.entities.contains(&E::Person(me)));
    assert!(w.interest.probes.iter().any(|p| Some(p.who) == d.via) && !w.interest.probes.iter().any(|p| p.who == me));
}

fn twin(e: &Engine) -> Engine { let mut t = ni_server::new_engine(data(), 5, "en"); t.world = e.world.clone(); t }
fn mood(e: &Engine, c: CountryId, g: usize) -> [f64; 2] {
    let mut s = [0.0; 3];
    for x in e.world.country(c).regions.iter().map(|r| &r.groups[g]) { s[0] += x.size; s[1] += x.size * x.approval; s[2] += x.size * x.income; }
    [s[1] / s[0], s[2] / s[0]]
}

#[test]
fn benefits_paid_ahead_raise_incomes_before_the_vote_and_lower_them_after_it() {
    let (mut plain, c) = game(5, "POL");
    let mut paid = twin(&plain);
    act(&mut paid, c, "economy.pay_ahead", json!({"kind": "pensions", "part": 0.3, "months": 4.0})).unwrap();
    assert!(act(&mut paid, c, "economy.pay_ahead", json!({"kind": "social", "part": 0.3, "months": 4.0})).unwrap_err().contains("already"));
    let old = GroupKind::Retirees.i();
    let part = view(&plain, c, 0, 0.0)["ahead"]["kinds"].as_array().unwrap().iter().find(|k| k["kind"] == "pensions").unwrap()["of_income"].as_f64().unwrap();
    println!("pensions are {part:.3} of the income of the retired");
    for _ in 0..4 { plain.step_month(&[]); paid.step_month(&[]); }
    let (a, b) = (mood(&plain, c, old), mood(&paid, c, old));
    let drive = |e: &Engine| e.world.country(c).society.drivers["why.income"];
    let glad = drive(&paid) - drive(&plain);
    let owed = paid.world.country(c).econ.x.ahead.owed;
    println!("before the vote: approval {:.4} against {:.4}, income {:.4}; owed {owed:.0}", b[0], a[0], b[1] / a[1]);
    let full = 0.3 * part;
    let felt = 1.0 - 0.88f64.powi(4);
    assert!(b[0] > a[0] && owed > 0.0);
    assert!(((b[1] / a[1] - 1.0) / (full * felt) - 1.0).abs() < 0.2, "rise {:.4}, expected {:.4}", b[1] / a[1] - 1.0, full * felt);
    assert!(paid.world.events.iter().any(|x| x.key == "pay_ahead_ends" && x.countries.contains(&c)));
    for _ in 0..4 { plain.step_month(&[]); paid.step_month(&[]); }
    let (a, b) = (mood(&plain, c, old), mood(&paid, c, old));
    println!("after the vote: approval {:.4} against {:.4}, income {:.4}", b[0], a[0], b[1] / a[1]);
    let back = full * felt * (1.0 - felt) - full * felt;
    assert!(glad > 0.0 && drive(&paid) - drive(&plain) < 0.5 * glad, "{glad} {}", drive(&paid) - drive(&plain));
    assert!(((b[1] / a[1] - 1.0) / back - 1.0).abs() < 0.35, "fall {:.4}, expected {back:.4}", b[1] / a[1] - 1.0);
    for _ in 0..2 { paid.step_month(&[]); }
    assert!(!paid.world.country(c).econ.x.ahead.runs(), "{:?}", paid.world.country(c).econ.x.ahead);
}

#[test]
fn a_law_on_voting_is_judged_by_seats_and_by_the_court() {
    let (mut e, c) = game(5, "POL");
    let d = data();
    let co = e.world.country(c);
    let ops = |k: &str, v: f64| vec![LawOp::SetPolicy { policy: k.into(), value: v }];
    let gain = ni_politics::elections::law_gain(co, &d, &ops("district_seats", 1.0)).unwrap();
    assert!(gain.iter().sum::<f64>().abs() < 1e-9 && gain.iter().any(|g| *g > 0.02) && gain.iter().any(|g| *g < -0.02), "{gain:?}");
    assert!(ni_politics::elections::law_gain(co, &d, &ops("vat", 0.2)).is_none());
    let vote = co.politics.next_election.unwrap();
    let merit = |date: Date| ni_politics::court_merit(co, &d, date, &ops("election_threshold", 0.1));
    let (near, far) = (merit(vote.plus(-3)), merit(vote.plus(-30)));
    assert!(near.0 > far.0 && far.0 > 0.0 && near.1.contains(&"democracy".to_string()), "{near:?} {far:?}");
    let cause = e.world.cause(Some(c), "cause.law", args! {}, false);
    ni_core::laws::enact(&mut e.world, &d, c, &ops("district_seats", 1.0), cause);
    e.step_month(&[]);
    assert_eq!(e.world.country(c).politics.chamber.voting, Voting::Majoritarian);
    let g = ni_server::new_engine(d.clone(), 5, "en");
    let k = d.policy("district_seats");
    assert_eq!(g.world.country(id("GBR")).policy(k), 1.0);
    assert_eq!(g.world.country(id("DEU")).politics.chamber.districts, Some(g.world.country(id("DEU")).policy(k)));
}

#[test]
fn a_rich_giver_stops_where_money_stops_moving_votes_and_pays_from_his_own_purse() {
    let (mut e, c) = game(5, "POL");
    let who = rival(&e, c);
    endow(&mut e, c, 200.0);
    let giver = boss(&e, c);
    let room = campaign_room(&data(), e.world.country(c), who);
    let mut w = e.world.clone();
    w.ties.list.retain(|t| t.from != E::Person(giver) || !matches!(t.kind, TieKind::Owns | TieKind::WorksFor));
    w.ties.reindex();
    let ctx = e.ctx();
    let had = w.person(giver).wealth;
    let sum = ni_people::interest::chest::from_circle(&mut w, &ctx, c, who, giver, 1e6, true);
    assert!(sum > 0.0 && sum <= room + UNIT && campaign_room(&data(), w.country(c), who) <= room - sum + UNIT, "{sum} {room}");
    assert!((had - w.person(giver).wealth - sum).abs() < 0.01 * sum, "{had} {} {sum}", w.person(giver).wealth);
    println!("gave {sum:.2}, room {room:.2}, wealth {had:.2} then {:.2}", w.person(giver).wealth);
    assert!(ni_people::interest::chest::from_circle(&mut w, &ctx, c, who, giver, 1e6, true) <= room - sum + UNIT);
}

#[test]
fn every_figure_of_the_page_is_the_figure_of_its_card() {
    let (mut e, c) = game(5, "POL");
    let who = rival(&e, c);
    endow(&mut e, c, 20.0);
    let v = Viewer { country: Some(c), omniscient: false };
    let g = view(&e, c, who, 0.5);
    let card = |topic: String, sees: bool| {
        let (concept, item) = match topic.split_once('/') { Some((a, b)) => (a, b), None => match topic.strip_prefix("paid_ahead.") { Some(k) => ("paid_ahead.*", k), None => (topic.as_str(), "") } };
        let ask = CardAsk { viewer: v, concept, item, subject: E::Country(c), country: c, sees, lang: "en" };
        e.ctx().systems.iter().find_map(|s| s.card(&e.world, &e.ctx(), &ask))
    };
    let same = |topic: String, shown: &Value| { let x = card(topic.clone(), true).and_then(|k| k.value).unwrap_or_else(|| panic!("{topic} has no value")); let y = shown.as_f64().unwrap(); assert!((x - y).abs() < 1e-9 * y.abs().max(1.0), "{topic}: the card {x}, the page {y}"); };
    same("campaign_pot".into(), &g["pot"]);
    for x in g["parties"].as_array().unwrap() { same(format!("campaign_money/{}", x["party"]["id"]), &json!(x["own"].as_f64().unwrap() + x["given"].as_f64().unwrap())); }
    let x = &g["gift"];
    same(format!("gift_effect/{who}:0.5"), &json!(100.0 * x["effect"]["votes"][0].as_f64().unwrap()));
    same(format!("gift_room/{who}"), &x["room"]);
    for w in x["ways"].as_array().unwrap() {
        let item = format!("{}:{who}:0.5", w["id"].as_str().unwrap());
        same(format!("gift_circle/{item}"), &w["know"]);
        same(format!("gift_gap/{item}"), &w["gap"]);
        assert_eq!(w["know"] == 0, w["id"] == "open");
        assert!(card(format!("gift_circle/{item}"), false).is_none(), "another state sees who knows");
    }
    for o in g["rules"]["options"].as_array().unwrap() { same(format!("voting_change/{}:{}", o["districts"], o["threshold"]), &o["mine"]); }
    for k in g["ahead"]["kinds"].as_array().unwrap() { same(format!("paid_ahead.{}", k["kind"].as_str().unwrap()), &k["monthly"]); }
    same("state_newsrooms".into(), &g["press"]["owned"]);
}

#[test]
fn as_many_people_know_of_a_gift_as_the_page_said() {
    let (mut e, c) = game(5, "POL");
    let who = rival(&e, c);
    endow(&mut e, c, 20.0);
    let cause = e.world.cause(Some(c), "cause.law", args! {}, false);
    ni_core::laws::enact(&mut e.world, &data(), c, &[LawOp::SetPolicy { policy: "party_funding_limits".into(), value: 0.0 }], cause);
    let g = view(&e, c, who, 0.5);
    let mut told = 0;
    for w in g["gift"]["ways"].as_array().unwrap().iter().filter(|w| w["id"] != "open" && w["stop"].is_null()) {
        let mut trial = e.world.clone();
        let id = |k: &str| w[k]["id"].as_str().map(|s| s.parse::<E>().unwrap());
        let give = ni_people::interest::chest::Give { party: who, amount: 0.5, way: GiftWay::parse(w["id"].as_str().unwrap()).unwrap(), via: id("via").map(|x| match x { E::Person(p) => p, _ => panic!() }), firm: id("firm").map(|x| match x { E::Firm(f) => f, _ => panic!() }) };
        let out = ni_people::interest::chest::give(&mut trial, &e.ctx(), c, boss(&e, c), give).expect("the gift");
        let Some(d) = out.data["deal"].as_u64().and_then(|n| trial.interest.deal(n as u32)) else { continue };
        let mut all: Vec<PersonId> = d.knows.iter().copied().chain([d.taker]).chain(d.via).filter(|p| *p != boss(&e, c)).collect();
        all.sort();
        all.dedup();
        assert_eq!(json!(all.len()), w["know"], "{w}");
        told += 1;
    }
    assert!(told > 0);
}
