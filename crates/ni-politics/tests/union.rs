use ni_core::{laws::validate, prelude::*, treaty};
use ni_politics::{PoliticsSystem, issue, once};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone()
}
fn engine(seed: u64) -> Engine { let mut e = Engine::new(data(), vec![Box::new(PoliticsSystem)], Box::new(Idle), seed, "pl"); e.paranoid = true; e }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn set(policy: &str, value: f64) -> LawOp { LawOp::SetPolicy { policy: policy.into(), value } }
fn shift(w: &World, c: CountryId, policy: &str, by: f64) -> LawOp { set(policy, w.country(c).enacted(&data(), data().policy(policy)) + by) }
fn brick(kind: &str, id: &str) -> LawOp {
    match kind {
        "ban" => LawOp::Ban { subject: id.into(), label: String::new(), on: true, penalty: Penalty::Fine, enforcement: 0.5, months: 0 },
        "levy" => LawOp::Levy { base: id.into(), label: String::new(), who: String::new(), rate: 0.1, amount: 0.0, above: 0.0 },
        _ => LawOp::Limit { matter: id.into(), label: String::new(), who: String::new(), min: None, max: None, on: true, months: 0 },
    }
}
fn full(e: &Engine, c: CountryId, op: LawOp) -> Vec<LawOp> { validate(&e.world, &data(), c, &[op]).expect("a law that may be tabled") }
fn play(e: &mut Engine, c: CountryId) { let w = e.world.country_mut(c); w.controller = Controller::Player { player: 1 }; w.politics.capital = 200.0; }
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Outcome { e.execute(Command::new(c, Source::Player, action, params)).unwrap_or_else(|x| panic!("{action}: {x}")) }

#[test]
fn a_member_cannot_table_what_it_has_handed_to_its_union() {
    let mut e = engine(1);
    let (pol, deu, gbr, kaz) = (id("POL"), id("DEU"), id("GBR"), id("KAZ"));
    for c in [pol, deu, gbr, kaz] { let p = data().policy("tariff_general").i(); e.world.country_mut(c).policies[p] = 0.05; for k in ["capital_controls", "export_conversion"] { let p = data().policy(k).i(); e.world.country_mut(c).policies[p] = 0.2; } }
    let no = |e: &Engine, c: CountryId, op: LawOp| validate(&e.world, &data(), c, &[op]).err().unwrap_or_default();
    let goods = |good: &str| LawOp::ExportBan { good: good.into(), on: true };
    let steel = |rate: f64| LawOp::Tariff { country: None, good: Some("steel".into()), rate };
    for by in [0.05, -0.02] { assert!(no(&e, pol, shift(&e.world, pol, "tariff_general", by)).contains("customs union"), "{by}"); }
    for op in [steel(0.25), goods("cereals"), shift(&e.world, pol, "capital_controls", 0.1), shift(&e.world, pol, "export_conversion", 0.1), brick("levy", "remittances"), brick("ban", "foreign_land"), brick("ban", "foreign_ngos")] {
        assert!(!no(&e, pol, op.clone()).is_empty(), "{op:?} is open to a member");
        assert_eq!(no(&e, gbr, op.clone()), "", "{op:?} is closed to a state outside");
    }
    for op in [goods("small_arms"), shift(&e.world, pol, "capital_controls", -0.1), shift(&e.world, pol, "export_conversion", -0.1), set("inflation_target", 0.04)] { assert_eq!(no(&e, pol, op.clone()), "", "{op:?}"); }
    assert!(no(&e, deu, set("inflation_target", 0.04)).contains("common currency"), "a state of the euro area has no target of its own");
    assert!(no(&e, kaz, shift(&e.world, kaz, "tariff_general", 0.05)).contains("Eurasian") && no(&e, kaz, steel(0.25)).is_empty());

    let cause = e.world.cause(Some(pol), "cause.law", args! {}, false);
    let since = e.world.date;
    e.world.country_mut(pol).measures.push(Measure { op: steel(0.25), since, until: None, cause });
    assert_eq!(no(&e, pol, steel(0.0)), "", "a duty left from before the accession may be lifted");

    let until = e.world.date.plus(12);
    e.world.country_mut(pol).econ.x.quiet.push(("bank_run".into(), until));
    assert_eq!(no(&e, pol, shift(&e.world, pol, "capital_controls", 0.1)), "", "a run on the banks opens the exception of article 65");
    assert!(!no(&e, pol, shift(&e.world, pol, "export_conversion", 0.1)).is_empty());

    e.world.country_mut(pol).blocs.retain(|b| b != "EU");
    for op in [shift(&e.world, pol, "tariff_general", 0.05), steel(0.3), goods("cereals")] { assert_eq!(no(&e, pol, op.clone()), "", "{op:?} after leaving"); }
}

#[test]
fn a_player_is_told_why_in_both_languages() {
    let mut e = engine(1);
    let c = id("POL");
    play(&mut e, c);
    let bill = json!({"title": "Duties", "ops": [shift(&e.world, c, "tariff_general", 0.1)]});
    let said = e.preview(&Command::new(c, Source::Player, "politics.bill", bill.clone())).unwrap_err();
    assert!(e.execute(Command::new(c, Source::Player, "politics.bill", bill.clone())).is_err());
    assert!(e.execute(Command::new(c, Source::Editor, "politics.decree", bill)).is_ok(), "the editor is not bound by a treaty");
    let pairs: Vec<[String; 2]> = serde_json::from_str(include_str!("../../../client/i18n/errors/treaty.json")).unwrap();
    let known = |s: &str| pairs.iter().any(|p| p[1] == s && !p[0].is_empty() && p[0] != s);
    let frame = &pairs.iter().find(|p| p[1].starts_with("{} ({}, art. {})")).expect("the frame of the refusal")[1];
    for u in treaty::unions(&data()).values() {
        assert!(known(&u.act), "{}", u.act);
        for h in &u.matters { assert!(known(treaty::reason(&h.what)), "{}", h.what); }
    }
    let (u, h) = (&treaty::unions(&data())["EU"], &treaty::unions(&data())["EU"].matters[0]);
    assert_eq!(said, [treaty::reason(&h.what), u.act.as_str(), h.articles.as_str()].iter().fold(frame.clone(), |s, x| s.replacen("{}", x, 1)));
}

#[test]
fn every_matter_of_a_treaty_is_one_the_law_knows() {
    let d = data();
    for (name, u) in treaty::unions(&d) {
        assert!(d.countries.iter().any(|c| c.blocs.contains(name)), "{name}");
        for h in &u.matters {
            assert!(h.policy.is_empty() != h.op.is_empty() && !h.articles.is_empty(), "{h:?}");
            assert!(h.policy.is_empty() || d.find_policy(&h.policy).is_some(), "{h:?}");
            assert!(h.subject.is_empty() || d.book.matter(&h.op, &h.subject).is_some(), "{h:?}");
            assert!(h.free.iter().all(|g| d.find_good(g).is_some()) && treaty::reason(&h.what) != treaty::reason(""), "{h:?}");
        }
    }
}

#[test]
fn governments_of_members_leave_the_matters_of_the_union_alone() {
    let tabled = |inside: bool| {
        let mut e = engine(3);
        let members: Vec<CountryId> = e.world.countries.iter().filter(|c| c.in_bloc("EU")).map(|c| c.id).collect();
        for c in &members {
            let co = e.world.country_mut(*c);
            if !inside { co.blocs.retain(|b| b != "EU"); }
            for q in &mut co.politics.parties { q.views = [-0.6, 0.6, 0.6, 0.9]; }
        }
        let mut n = 0;
        for _ in 0..6 {
            for c in &members {
                let mut member = e.world.country(*c).clone();
                if !inside { member.blocs.push("EU".into()); }
                let thought = e.candidates(*c).into_iter().filter(|x| x.params["ops"].is_array()).map(|x| serde_json::from_value::<Vec<LawOp>>(x.params["ops"].clone()).unwrap());
                let before = e.world.date.plus(-1);
                let moved = member.politics.bills.iter().filter(|b| b.introduced >= before).map(|b| b.ops.clone()).collect::<Vec<_>>();
                n += thought.chain(moved).flatten().filter(|o| treaty::bar(&data(), &member, e.world.date, o).is_some()).count();
            }
            e.step_month(&[]);
        }
        n
    };
    let (inside, outside) = (tabled(true), tabled(false));
    println!("matters of the union thought of or tabled in six months under 27 nationalist governments: {inside} as members, {outside} outside");
    assert!(inside == 0 && outside > 0);
}

fn worry(e: &mut Engine, c: CountryId, about: f64) {
    let v = &mut e.world.country_mut(c).society.issues;
    v.clear();
    v.push(("issue.jobs".into(), 0.4));
    if about > 0.0 { v.push(("issue.migration".into(), about)); }
}

#[test]
fn a_law_against_foreigners_is_tabled_where_newcomers_are_a_worry() {
    let mut e = engine(2);
    let c = id("GBR");
    let party = e.world.country(c).politics.parties.iter().position(|q| q.live() && q.seats > 0).unwrap();
    e.world.country_mut(c).politics.parties[party].views = [0.2, 0.8, 0.5, 0.9];
    let op = brick("limit", "foreign_benefits");
    let mut seen = vec![];
    for about in [0.0, 0.2, 0.4] {
        worry(&mut e, c, about);
        let l = issue::live(&e.world, &data(), c, &op).unwrap();
        let wishes = e.query(Viewer { country: Some(c), omniscient: true }, "politics.wishes", &json!({"party": EntityRef::Party(c, party as u8)})).unwrap().to_string();
        let family = ["foreign_benefits", "foreign_workers", "remittances", "dual_citizenship"].iter().any(|k| wishes.contains(k));
        println!("worry {about}: share {:.2}, weight {:.2}, in the wishes of the party: {family}", l.share, l.weight);
        seen.push((l.share, family));
    }
    assert_eq!(seen[0], (0.0, false));
    assert!(seen[1].0 < seen[2].0 && seen[2] == (1.0, true));
    let unread = issue::live(&e.world, &data(), c, &brick("limit", "humanities_hours")).unwrap();
    assert!(unread.issue.is_none() && unread.share == 1.0, "a matter nothing in the game measures weighs as much as a worry does on average: {unread:?}");
    let mut lift = op.clone();
    if let LawOp::Limit { on, .. } = &mut lift { *on = false; }
    assert!(issue::live(&e.world, &data(), c, &lift).is_none(), "to lift such a law needs no worry");
}

#[test]
fn a_ban_on_money_from_abroad_answers_meddling_that_came_to_light() {
    let mut e = engine(2);
    let (c, by) = (id("GBR"), id("RUS"));
    let op = brick("ban", "foreign_ngos");
    let share = |e: &Engine| issue::live(&e.world, &data(), c, &op).unwrap().share;
    e.world.info.unmasked.clear();
    assert_eq!(share(&e), 0.0);
    let (date, cause) = (e.world.date, e.world.cause(Some(by), "cause.law", args! {}, false));
    for (by, against, weight) in [(c, by, 0.9), (by, c, 0.3), (by, c, 0.6)] { e.world.info.unmasked.push(Unmasked { by, against, date, weight, hands: weight, story: 0, cause }); }
    assert_eq!(share(&e), 0.6);
}

#[test]
fn a_law_that_eases_a_worry_weighs_as_much_as_the_worry() {
    let mut e = engine(2);
    let c = id("GBR");
    let share = |e: &Engine, op: &LawOp| issue::live(&e.world, &data(), c, op).unwrap().share;
    let (classes, pupils) = (brick("limit", "class_size"), |e: &mut Engine, v: f64| e.world.country_mut(c).society.issues = vec![("issue.jobs".into(), 0.5), ("issue.schools".into(), v)]);
    pupils(&mut e, 0.1);
    let calm = share(&e, &classes);
    pupils(&mut e, 0.4);
    assert!((calm - 0.2).abs() < 1e-9 && (share(&e, &classes) - 0.8).abs() < 1e-9);
    let p = data().policy("spend_military");
    let now = e.world.country(c).enacted(&data(), p);
    let n = e.world.countries.len();
    e.world.diplomacy.guards.resize(n, Default::default());
    let drill = brick("limit", "national_anthem");
    let mut wants = |want: f64| { e.world.diplomacy.guards[c.i()].want = want; share(&e, &drill) };
    let (safe, uneasy, alarmed) = (wants(now * 0.9), wants(now * 1.1), wants(now * 2.0));
    assert!(safe == 0.0 && uneasy > 0.0 && alarmed > uneasy && alarmed < 1.0, "{safe} {uneasy} {alarmed}");
}

#[test]
fn a_state_does_not_think_of_a_law_against_the_faith_of_its_majority() {
    let mut e = engine(2);
    let c = id("KWT");
    worry(&mut e, c, 0.4);
    let sunni = ni_core::model::faith_index("sunni").unwrap();
    let veil = brick("ban", "face_covering");
    let mut share = |of: f64| {
        for r in &mut e.world.country_mut(c).regions { r.pop.faith.share = Default::default(); r.pop.faith.share[sunni] = of; }
        issue::live(&e.world, &data(), c, &veil).unwrap().share
    };
    assert_eq!((share(0.1), share(0.7)), (1.0, 0.0));
}

#[test]
fn every_law_that_answers_a_worry_is_one_the_law_knows() {
    let d = data();
    for (k, a) in issue::answered(&d) {
        let (kind, id) = k.split_once('.').unwrap();
        assert!(d.book.matter(kind, id).is_some(), "{k}");
        for lang in ["pl", "en"] { let key = format!("issue.{a}"); assert_ne!(d.text(lang, &key), key, "{k}: {a}"); }
    }
}

#[test]
fn a_matter_just_decided_is_not_voted_on_again() {
    let mut e = engine(1);
    let c = id("POL");
    play(&mut e, c);
    let d = data();
    let now = e.world.country(c).policy(d.policy("spend_health"));
    let bill = |e: &mut Engine, title: &str, ops: Vec<LawOp>| act(e, c, "politics.bill", json!({"title": title, "ops": ops})).data["bill"].as_u64().unwrap() as u32;
    let first = bill(&mut e, "First", vec![set("spend_health", now + 0.003)]);
    let again = bill(&mut e, "Again", vec![set("spend_health", now + 0.002)]);
    let wider = bill(&mut e, "Wider", vec![set("spend_health", now + 0.002), set("spend_education", 0.05)]);
    e.step_month(&[]);
    e.step_month(&[]);
    let stage = |n: u32| e.world.country(c).politics.bills.iter().find(|b| b.id == n).unwrap().stage;
    assert_eq!((stage(first), stage(again)), (BillStage::Passed, BillStage::Withdrawn));
    assert!(!matches!(stage(wider), BillStage::Withdrawn), "a bill that also rules on something else goes to its vote");
    assert_eq!(e.world.events.iter().filter(|x| x.key == "politics.bill_settled" && x.countries.contains(&c)).count(), 1);
}

#[test]
fn a_demand_of_a_partner_does_not_table_the_same_bill_twice() {
    let mut e = engine(1);
    let c = id("POL");
    play(&mut e, c);
    let partner = *e.world.country(c).politics.government.coalition.get(1).expect("a coalition");
    let ops = full(&e, c, brick("limit", "foreign_benefits"));
    let ask = |e: &mut Engine, ops: &[LawOp]| {
        let (now, n) = (e.world.date, 1);
        let mut p = Petition::new("coalition", EntityRef::Party(c, partner), None, args! {"party" => EntityRef::Party(c, partner), "title" => "Demand"});
        p.ops = ops.to_vec();
        e.world.country_mut(c).politics.audience.raise(now, n, p);
        let k = e.world.country(c).politics.audience.open().map(|p| p.id).max().unwrap();
        act(e, c, "politics.hear", json!({"petition": k, "reply": "yes"}));
    };
    let count = |e: &Engine| { let p = &e.world.country(c).politics; (p.bills.iter().filter(|b| b.stage == BillStage::Debate && once::decides(&data(), &b.ops, &ops)).count(), p.pledges.iter().filter(|x| x.to == Some(partner)).count()) };
    let start = count(&e).1;
    ask(&mut e, &ops);
    assert_eq!(count(&e), (1, start + 1));
    ask(&mut e, &ops);
    assert_eq!(count(&e), (1, start + 2), "the promise is made, the house keeps one bill");
}

#[test]
fn a_law_and_what_follows_from_it_are_one_subject() {
    let (e, d) = (engine(1), data());
    let c = id("POL");
    let whole = full(&e, c, brick("limit", "foreign_benefits"));
    assert!(whole.len() > 1 && once::subjects(&d, &whole).len() == 1, "{whole:?}");
    assert!(once::decides(&d, &whole, &whole));
    assert!(!once::decides(&d, &whole, &[set("social_assistance", 0.1)]), "a bill on assistance is another matter");
    assert!(!once::decides(&d, &[set("social_assistance", 0.1)], &whole));
    let tariff = |k: &str| LawOp::Tariff { country: Some(k.into()), good: None, rate: 0.1 };
    assert!(once::same(&d, &tariff("CHN"), &tariff("CHN")) && !once::same(&d, &tariff("CHN"), &tariff("USA")));
}
