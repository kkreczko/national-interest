use ni_cabinet::inbox;
use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).expect("country") }
fn game(seed: u64, k: &str, rein: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), seed, "en");
    let c = id(k);
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": rein}))).expect("reins");
    e.world.country_mut(c).politics.capital = 100.0;
    (e, c)
}
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Outcome { e.world.country_mut(c).politics.capital = 100.0; e.execute(Command::new(c, Source::Player, action, params)).unwrap_or_else(|x| panic!("{action}: {x}")) }
fn months(e: &mut Engine, n: i32) { for _ in 0..n { e.step_month(&[]); } }
fn ask(e: &Engine, c: CountryId, lang: &str) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, "cabinet.inbox", &json!({"lang": lang})).expect("inbox") }
fn has(e: &Engine, c: CountryId, call: &str) -> bool { inbox::open(&e.world, &e.ctx(), c).iter().any(|x| x.call.id == call) }
fn item(e: &Engine, c: CountryId, call: &str) -> inbox::Item { inbox::open(&e.world, &e.ctx(), c).into_iter().find(|x| x.call.id == call).unwrap_or_else(|| panic!("no {call}")) }

fn offer(e: &mut Engine, from: CountryId, to: CountryId, what: OfferKind) -> String {
    let n = e.world.diplomacy.next_id;
    e.world.diplomacy.next_id += 1;
    let until = e.world.date.plus(3);
    e.world.diplomacy.offers.push(Offer { id: n, from, to, what, until });
    format!("offer:{n}")
}
fn threat(e: &mut Engine, from: CountryId, to: CountryId, months: i32) -> String {
    let n = e.world.diplomacy.next_id;
    e.world.diplomacy.next_id += 1;
    let made = e.world.date;
    e.world.diplomacy.threats.push(Threat { id: n, from, to, demand: "tribute".into(), action: "sanctions".into(), params: json!({}), made, deadline: made.plus(months), nuclear: false, believed: 0.0, resolved: false, shown: 0.0, raised: false, why: vec![], defied: false });
    format!("{}:{n}", if months == 0 { "ours" } else { "threat" })
}
fn bribe(e: &mut Engine, c: CountryId, what: &str) -> String {
    let to = e.world.interest.lands[c.i()].leader;
    let by = e.world.people.iter().find(|p| p.country == c && p.active() && p.id != to).expect("an executive").id;
    let firm = e.world.country(c).firms.iter().find(|f| !f.bankrupt).expect("firm").id;
    let since = e.world.date;
    e.world.interest.offers.push(Approach { id: 9000 + what.len() as u32, country: c, to, from: EntityRef::Firm(firm), by, what: what.into(), matter: String::new(), firm: Some(firm), amount: 50.0, gain: 500.0, since, until: since.plus(3), talk: None });
    format!("bribe:{}", 9000 + what.len())
}
fn stuck(e: &mut Engine, c: CountryId, step: Step) -> u32 {
    act(e, c, "politics.bill", json!({"title": "Trial", "ops": [{"op": "set_policy", "policy": "vat", "value": 0.2}]}));
    let next = e.world.date.plus(1);
    let b = e.world.country_mut(c).politics.bills.last_mut().expect("bill");
    b.path.step = step;
    b.path.waited = true;
    b.path.upper = Some((40, 60, 51));
    b.vote_on = next;
    b.id
}
fn struck(e: &mut Engine, c: CountryId) -> u32 {
    let (date, law) = (e.world.date, e.world.country(c).politics.laws.last().map_or(CauseId(0), |l| l.cause));
    let k = e.world.country_mut(c).politics.powers.court.as_mut().expect("court");
    k.cases.push(Case { id: 700, law, title: "Trial".into(), by: EntityRef::Country(c), grounds: vec![], merit: 0.7, filed: date, due: date.plus(3), state: CaseState::Struck, ruled: Some(date), votes: vec![], promises: vec![], pressure: 0.0, lean: vec![] });
    700
}
fn contract() -> OfferKind { OfferKind::Contract { good: data().find_good("copper").unwrap_or(GoodId(0)), weekly: 0.1, price: 0.5, months: 12, sell: true } }

#[test]
fn everything_that_waits_for_the_leader_is_in_one_place() {
    let (mut e, c) = game(1, "POL", "mine"); months(&mut e, 1);
    let (de, cz, by) = (id("DEU"), id("CZE"), id("BLR"));
    offer(&mut e, de, c, OfferKind::Treaty { treaty: TreatyKind::IntelSharing, secret: true, scope: None });
    offer(&mut e, cz, c, contract());
    let home = EntityRef::Region(e.world.country(c).regions[0].id);
    if let EntityRef::Region(r) = home { offer(&mut e, by, c, OfferKind::Land { regions: vec![r], price: 0.0, swap: vec![], ask: true }); }
    threat(&mut e, by, c, 3);
    threat(&mut e, c, by, 0);
    bribe(&mut e, c, "contract");
    bribe(&mut e, c, "obey");
    stuck(&mut e, c, Step::Signature);
    stuck(&mut e, c, Step::Upper);
    struck(&mut e, c);
    e.execute(Command::new(c, Source::Editor, "crisis.launch", json!({"kind": "bank_run"}))).expect("crisis");
    e.execute(Command::new(c, Source::Algorithm, "cabinet.raise", json!({"action": "politics.address", "params": {"topic": "economy"}, "due": e.world.date.0 + 3, "why": ["grave"], "grave": true, "go": false, "story": {"field": "health", "value": {"survival": 0.4}, "key": "", "args": {}, "levers": []}}))).expect("raise");
    for lang in ["en", "pl"] {
        let v = ask(&e, c, lang);
        let calls = v["calls"].as_array().unwrap();
        let classes: std::collections::BTreeSet<&str> = calls.iter().map(|x| x["class"].as_str().unwrap()).collect();
        for k in ["crisis", "threat", "foreign", "bill", "court", "offer", "minister"] { assert!(classes.contains(k), "{k} missing in {classes:?}"); }
        for x in calls {
            for k in ["title", "class_name", "lapse"] { let s = x[k].as_str().unwrap(); assert!(!s.is_empty() && !s.contains('{') && !s.contains("call.") && !s.contains("lapse."), "{lang} {k}: {s} in {}", x["id"]); }
            println!("{lang} {} | {} | {} | {} | {}", x["id"], x["title"], x["now"], x["stakes"], x["why"]);
            assert!(!x["stakes"].as_array().unwrap().is_empty(), "nothing hangs on {}", x["id"]);
            for s in ["why", "now", "stakes"].iter().flat_map(|k| x[*k].as_array().unwrap()).chain([&x["text"]]) { let s = s.as_str().unwrap(); assert!(!s.contains('{') && !s.contains("call.") && !s.contains('#'), "{lang}: {s} in {}", x["id"]); }
            let n = x["replies"].as_array().unwrap().len() + usize::from(!x["room"].is_null());
            assert!((2..=4).contains(&n), "{} answers to {}", n, x["id"]);
            for r in x["replies"].as_array().unwrap() { let s = r["name"].as_str().unwrap(); assert!(!s.contains("reply.") && !s.is_empty(), "{s}"); }
        }
        for k in v["classes"].as_array().unwrap() { for f in ["name", "about"] { assert!(!k[f].as_str().unwrap().contains("call."), "{k}"); } }
    }
    assert!(e.query(Viewer { country: Some(de), omniscient: false }, "cabinet.inbox", &json!({"country": "POL"})).is_err());
}

#[test]
fn an_answer_does_what_the_ordinary_order_does_and_closes_the_matter() {
    let (mut e, c) = game(2, "POL", "mine");
    let de = id("DEU");
    let x = offer(&mut e, de, c, OfferKind::Treaty { treaty: TreatyKind::IntelSharing, secret: false, scope: None });
    act(&mut e, c, "cabinet.decide", json!({"call": x, "reply": "yes"}));
    assert!(e.world.diplomacy.treaty(c, de, TreatyKind::IntelSharing) && !has(&e, c, &x));
    assert!(e.world.country(c).politics.cabinet.pinned("treaty:DEU:intel_sharing"), "{:?}", e.world.country(c).politics.cabinet.pins);
    let t = threat(&mut e, id("BLR"), c, 3);
    act(&mut e, c, "cabinet.decide", json!({"call": t, "reply": "no"}));
    assert!(!has(&e, c, &t) && e.world.diplomacy.threats.iter().any(|t| !t.resolved && t.to == c), "a defied ultimatum still runs, but it is not asked about again");
    let b = stuck(&mut e, c, Step::Upper);
    let k = format!("bill:{b}:upper");
    act(&mut e, c, "cabinet.decide", json!({"call": k, "reply": "stand"}));
    assert!(!has(&e, c, &k));
    let b = stuck(&mut e, c, Step::Upper);
    act(&mut e, c, "cabinet.decide", json!({"call": format!("bill:{b}:upper"), "reply": "withdraw"}));
    assert_eq!(e.world.country(c).politics.bills.iter().find(|x| x.id == b).unwrap().stage, BillStage::Withdrawn);
    assert!(e.execute(Command::new(c, Source::Player, "cabinet.decide", json!({"call": x, "reply": "yes"}))).is_err());
}

#[test]
fn an_answer_costs_what_the_order_costs() {
    let (mut e, c) = game(3, "POL", "mine");
    let t = threat(&mut e, id("BLR"), c, 3);
    e.world.country_mut(c).politics.capital = 50.0;
    let n: u32 = t.split(':').nth(1).unwrap().parse().unwrap();
    let price = e.preview(&Command::new(c, Source::Player, "nations.answer", json!({"threat": n, "accept": true}))).unwrap().cost.capital;
    e.execute(Command::new(c, Source::Player, "cabinet.decide", json!({"call": t, "reply": "yes"}))).unwrap();
    assert!(price > 0.0 && (e.world.country(c).politics.capital - (50.0 - price)).abs() < 1e-9, "{price} {}", e.world.country(c).politics.capital);
}

#[test]
fn what_cannot_wait_stops_the_turn_and_the_leader_can_change_that() {
    let (mut e, c) = game(4, "POL", "mine");
    act(&mut e, c, "cabinet.reserve", json!({"value": 0.0}));
    e.world.country_mut(c).politics.cabinet.pace = 3;
    let near = threat(&mut e, id("BLR"), c, 3);
    let far = threat(&mut e, id("RUS"), c, 9);
    assert_eq!((item(&e, c, &near).press, item(&e, c, &far).press), (Press::Stop, Press::Notice));
    assert_eq!(inbox::stops(&e.world, &e.ctx(), c), vec![near.clone()]);
    act(&mut e, c, "cabinet.interrupt", json!({"class": "threat", "level": "tray"}));
    assert_eq!(item(&e, c, &near).press, Press::Tray);
    act(&mut e, c, "cabinet.interrupt", json!({"class": "threat", "level": "usual"}));
    assert_eq!(item(&e, c, &near).press, Press::Stop);
}

#[test]
fn a_matter_left_alone_takes_its_default() {
    let (mut e, c) = game(5, "DEU", "mine"); months(&mut e, 1);
    let o = offer(&mut e, id("FRA"), c, contract());
    let b = bribe(&mut e, c, "contract");
    let k = struck(&mut e, c);
    let t = threat(&mut e, id("RUS"), c, 3);
    let deals = e.world.interest.deals.len();
    months(&mut e, 5);
    assert!(!has(&e, c, &o) && !has(&e, c, &b) && !has(&e, c, &t));
    assert!(!e.world.trade.contracts.iter().any(|x| (x.from, x.to) == (id("FRA"), c) && x.price == 0.5), "silence is not consent");
    assert_eq!(e.world.interest.deals.iter().skip(deals).filter(|d| d.what == "contract" && d.country == c && d.amount > 0.0).count(), 0);
    assert_eq!(e.world.country(c).politics.powers.court.as_ref().unwrap().cases.iter().find(|x| x.id == k).unwrap().state, CaseState::Obeyed);
}

#[test]
fn a_class_left_to_a_minister_is_answered_by_the_minister() {
    let (mut e, c) = game(6, "POL", "mine");
    act(&mut e, c, "cabinet.leave", json!({"class": "court", "on": true}));
    act(&mut e, c, "cabinet.leave", json!({"class": "foreign", "on": true}));
    struck(&mut e, c);
    let o = offer(&mut e, id("CZE"), c, contract());
    let call = offer(&mut e, id("JPN"), c, OfferKind::Treaty { treaty: TreatyKind::Alliance, secret: false, scope: None });
    for k in ["case:700", o.as_str()] { let x = item(&e, c, k); assert!(x.handled && x.press == Press::Tray, "{k}"); }
    months(&mut e, 1);
    let b = &e.world.country(c).politics.cabinet;
    assert!(!has(&e, c, "case:700") && b.deeds.iter().any(|d| d.action == "politics.verdict"), "{:?}", b.deeds);
    assert!(!has(&e, c, &o), "the contract was not answered");
    assert!(!e.world.diplomacy.treaty(c, id("JPN"), TreatyKind::Alliance), "an alliance is never signed over the leader's head");
    if has(&e, c, &call) { let x = item(&e, c, &call); assert!(!x.handled); }
    assert!(b.deeds.iter().all(|d| matches!(d.field.as_str(), "justice" | "foreign")), "{:?}", b.deeds);
    act(&mut e, c, "cabinet.field", json!({"field": "foreign", "rein": "mine"}));
    let left = &e.world.country(c).politics.cabinet.left;
    assert!(!left.contains("foreign") && left.contains("court"), "{left:?}");
    assert!(e.execute(Command::new(c, Source::Player, "cabinet.leave", json!({"class": "offer", "on": true}))).is_err());
}

#[test]
fn a_minister_never_undoes_what_the_leader_has_fixed() {
    let (mut e, c) = game(7, "POL", "mine");
    act(&mut e, c, "cabinet.leave", json!({"class": "foreign", "on": true}));
    let first = offer(&mut e, id("CZE"), c, contract());
    act(&mut e, c, "cabinet.decide", json!({"call": first, "reply": "no"}));
    let pins = e.world.country(c).politics.cabinet.pins.len();
    assert!(pins > 0);
    let second = offer(&mut e, id("CZE"), c, contract());
    let n = e.world.trade.contracts.len();
    months(&mut e, 1);
    assert!(has(&e, c, &second) || !e.world.trade.contracts.iter().skip(n).any(|x| x.to == c && x.from == id("CZE")), "the minister signed what the leader had refused");
    assert!(!e.world.country(c).politics.cabinet.deeds.iter().any(|d| d.action == "nations.reply" && d.params["accept"] == true && d.args.get("country") == Some(&json!(EntityRef::Country(id("CZE"))))));
}

#[test]
fn a_minister_s_opinion_on_a_letter_is_shown_with_the_letter() {
    let (mut e, c) = game(8, "POL", "ask");
    let t = threat(&mut e, id("BLR"), c, 4);
    let n: u32 = t.split(':').nth(1).unwrap().parse().unwrap();
    let who = e.world.country(c).politics.holder(Office::Foreign);
    e.execute(Command::new(c, Source::Algorithm, "cabinet.raise", json!({"action": "nations.answer", "params": {"threat": n, "accept": true}, "due": e.world.date.0 + 2, "why": ["sole"], "grave": true, "go": true, "story": {"field": "foreign", "who": who, "value": {"security": 0.4}, "key": "option.comply", "args": {}, "levers": ["demand:BLR:tribute"]}}))).expect("raise");
    let all = inbox::open(&e.world, &e.ctx(), c);
    assert_eq!(all.iter().filter(|x| matches!(x.call.class.as_str(), "threat" | "minister")).count(), 1);
    assert!(all.iter().any(|x| x.call.id == t && x.advice.as_ref().is_some_and(|m| m.who == who)));
    act(&mut e, c, "cabinet.decide", json!({"call": t, "reply": "no"}));
    assert!(e.world.country(c).politics.cabinet.open().next().is_none(), "the minister's paper stayed open");
}

#[test]
fn the_president_can_be_talked_round_for_a_price() {
    for talked in [true, false] {
        let (mut e, c) = game(3, "POL", "mine");
        let p = &mut e.world.country_mut(c).politics;
        let rival = (0..p.parties.len() as u8).filter(|i| !p.governing(*i) && p.parties[*i as usize].dissolved.is_none()).max_by_key(|i| p.parties[*i as usize].seats).expect("an opposition");
        let x = p.presidency.as_mut().unwrap();
        (x.veto_override, x.party) = (1.1, Some(rival));
        let who = x.person.expect("a president");
        e.world.person_mut(who).fear = 0.0;
        let b = stuck(&mut e, c, Step::Signature);
        e.world.country_mut(c).politics.bills.iter_mut().find(|x| x.id == b).unwrap().ops = vec![LawOp::SetPolicy { policy: "vat".into(), value: 0.26 }];
        let mut asked = vec![];
        let price = (0..=20).find_map(|n| {
            e.world.country_mut(c).politics.powers.feud = 0.05 * n as f64;
            e.world.person_mut(who).opinion.insert(EntityRef::Country(c), -0.05 * n as f64);
            let x = e.preview(&Command::new(c, Source::Player, "politics.persuade", json!({"bill": b}))).map(|p| p.cost.capital);
            asked.push(x.clone());
            x.ok().filter(|x| *x > 1.0)
        });
        assert!(price.is_some_and(|x| x < 22.0), "{asked:?}");
        if talked { act(&mut e, c, "cabinet.decide", json!({"call": format!("bill:{b}:desk"), "reply": "persuade"})); }
        months(&mut e, 1);
        let x = e.world.country(c).politics.bills.iter().find(|x| x.id == b).unwrap().clone();
        assert_eq!(x.stage == BillStage::Passed && x.path.signed == Some(true), talked, "{:?} {:?}", x.stage, x.path);
    }
}

#[test]
fn a_bill_sent_back_can_be_softened_until_it_is_signed_or_pressed_with_the_votes_to_override() {
    let (mut e, c) = game(3, "POL", "mine");
    let data = data();
    let vat = data.find_policy("vat").unwrap();
    let p = &mut e.world.country_mut(c).politics;
    let rival = (0..p.parties.len() as u8).filter(|i| !p.governing(*i) && p.parties[*i as usize].dissolved.is_none()).max_by_key(|i| p.parties[*i as usize].seats).expect("an opposition");
    let x = p.presidency.as_mut().unwrap();
    (x.veto_override, x.party) = (1.1, Some(rival));
    let who = x.person.expect("a president");
    e.world.person_mut(who).fear = 0.0;
    let b = stuck(&mut e, c, Step::Signature);
    let bill = |e: &Engine| e.world.country(c).politics.bills.iter().find(|x| x.id == b).unwrap().clone();
    let old = e.world.country(c).enacted(&data, vat);
    let full = 0.27;
    e.world.country_mut(c).politics.bills.iter_mut().find(|x| x.id == b).unwrap().ops = vec![LawOp::SetPolicy { policy: "vat".into(), value: full }];
    let ask = |e: &Engine| e.preview(&Command::new(c, Source::Player, "politics.soften", json!({"bill": b})));
    let mut asked = vec![];
    let kept = (0..=20).find_map(|n| {
        e.world.country_mut(c).politics.powers.feud = 0.05 * n as f64;
        e.world.person_mut(who).opinion.insert(EntityRef::Country(c), -0.05 * n as f64);
        let x = ask(&e).map(|p| p.effects["change_kept"]);
        asked.push(x.clone());
        x.ok()
    });
    let kept = kept.unwrap_or_else(|| panic!("{asked:?}"));
    assert!(kept > 0.0 && kept < 1.0);
    let desk = format!("bill:{b}:desk");
    let replies = |e: &Engine| item(e, c, &desk).call.replies.into_iter().map(|r| (r.id, r.key)).collect::<Vec<_>>();
    assert!(replies(&e).iter().any(|r| r.0 == "soften") && replies(&e).iter().any(|r| r.1 == "reply.stand"));
    e.world.country_mut(c).politics.presidency.as_mut().unwrap().veto_override = 0.01;
    let k = item(&e, c, &desk).call;
    assert!(k.key == "call.bill_back" && k.replies.iter().any(|r| r.key == "reply.insist"));
    e.world.country_mut(c).politics.presidency.as_mut().unwrap().veto_override = 1.1;
    act(&mut e, c, "cabinet.decide", json!({"call": desk, "reply": "soften"}));
    let soft = bill(&e);
    let LawOp::SetPolicy { value, .. } = soft.ops[0] else { panic!() };
    assert!((value - (old + kept * (full - old))).abs() < 1e-3, "{old} {value} {kept}");
    assert!(soft.path.step == Step::Lower && !soft.path.waited);
    assert!(ask(&e).is_err());
    months(&mut e, 2);
    let x = bill(&e);
    assert!(x.stage == BillStage::Passed && x.path.signed == Some(true), "{:?} {:?}", x.stage, x.path);
}

#[test]
fn a_member_of_a_coalition_is_told_what_a_separate_peace_means() {
    let (mut e, c) = game(9, "BGR", "mine");
    let (foe, lead) = (id("TUR"), id("GRC"));
    let cause = e.world.cause(None, "cause.history", args! {}, false);
    let d = data();
    let ctx = Ctx { data: &d, seed: 9, tick: 0, systems: &[] };
    ni_nations::war::declare(&mut e.world, &ctx, foe, lead, "regions", vec![], cause);
    let i = e.world.wars.len() - 1;
    e.world.wars[i].attackers = vec![foe];
    e.world.wars[i].defenders = vec![lead, c];
    let k = offer(&mut e, foe, c, OfferKind::Peace { war: i as u32, terms: "white".into(), reparations: 0.0, held: Kept::Return });
    let x = item(&e, c, &k);
    assert!(x.call.grave && x.call.sole && x.call.key == "call.offer.peace_alone");
    let v = ask(&e, c, "en");
    let y = v["calls"].as_array().unwrap().iter().find(|y| y["id"] == k.as_str()).unwrap();
    assert!(y["text"].as_str().unwrap().contains("Greece") && y["why"].as_array().unwrap().len() > 1, "{y}");
    let yes = x.call.replies[0].id.clone();
    act(&mut e, c, "cabinet.decide", json!({"call": k, "reply": yes}));
    assert!(!ni_nations::at_war(&e.world, c, foe) && ni_nations::at_war(&e.world, lead, foe));
}

#[test]
fn a_bill_of_a_party_that_moves_a_settled_figure_comes_to_the_desk() {
    let (mut e, c) = game(31, "POL", "run");
    months(&mut e, 2);
    let data = data();
    let p = data.find_policy("public_wages").unwrap();
    let old = e.world.country(c).enacted(&data, p);
    let table = |e: &mut Engine, policy: &str, value: f64| {
        let q = &e.world.country(c).politics;
        let lead = ni_politics::lead(q);
        let i = (0..q.parties.len() as u8).find(|i| Some(*i) != lead && q.parties[*i as usize].seats > 0 && !q.governing(*i)).unwrap();
        let ops = vec![LawOp::SetPolicy { policy: policy.into(), value }];
        let introduced = e.world.date;
        let p = &mut e.world.country_mut(c).politics;
        let id = p.next_bill;
        p.next_bill += 1;
        p.bills.push(Bill { id, title: "Test".into(), text: String::new(), ops, unsupported: vec![], proposer: EntityRef::Party(c, i), stage: BillStage::Debate, introduced, vote_on: introduced.plus(1), support: vec![], cause: None, government: 0.0, result: None, path: Path::default(), promises: vec![] });
        (id, i)
    };
    let (free, _) = table(&mut e, "public_wages", old * 0.8);
    assert!(!has(&e, c, &format!("bill:{free}:limits")));
    act(&mut e, c, "cabinet.limit", json!({"lever": "policy:public_wages", "bound": "forbid"}));
    let x = item(&e, c, &format!("bill:{free}:limits"));
    assert_eq!(x.call.replies.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["oppose", "amend", "stand"]);
    assert!(x.call.why.iter().any(|w| w.0 == "call.why.overrides_value") && x.call.stakes.iter().any(|w| w.0.starts_with("call.stake.bill_")) && x.call.why.iter().any(|w| w.0.starts_with("call.why.would_")));
    let (other, _) = table(&mut e, "spend_culture", 0.0);
    assert!(!has(&e, c, &format!("bill:{other}:limits")));
    act(&mut e, c, "politics.position", json!({"bill": free, "stance": "oppose"}));
    assert_eq!(e.world.country(c).politics.bills.iter().find(|b| b.id == free).unwrap().government, -0.8);

    let (soft, i) = table(&mut e, "public_wages", old * 0.8);
    let q = &mut e.world.country_mut(c).politics.parties[i as usize];
    q.relation = 0.6;
    q.views = [1.0, 0.0, 0.0, 0.0];
    let reply = item(&e, c, &format!("bill:{soft}:limits")).call.replies.into_iter().find(|r| r.id == "amend").unwrap();
    act(&mut e, c, &reply.action, reply.params);
    let b = e.world.country(c).politics.bills.iter().find(|b| b.id == soft).unwrap();
    let LawOp::SetPolicy { value, .. } = &b.ops[0] else { panic!() };
    assert!((value - old * 0.9).abs() < 1e-6 && b.government == 0.8);
}
