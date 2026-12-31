use ni_core::prelude::*;
use ni_politics::{PoliticsSystem, trail};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone()
}
struct Pays;
impl System for Pays {
    fn id(&self) -> &'static str { "pays" }
    fn exposure(&self, _: &World, _: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> {
        let one = |g: GroupKind, x: f64| Exposure { target: EntityRef::Group(actor, g.i() as u8), magnitude: x, money: 0.0, key: "why.own_interest".into() };
        ops.iter().filter_map(|o| match o { LawOp::SetPolicy { policy, value } if policy == "subsidy_farming" => Some(*value), _ => None }).flat_map(|_| [one(GroupKind::Farmers, 0.8), one(GroupKind::Workers, -0.2)]).collect()
    }
}
fn engine(seed: u64) -> Engine { Engine::new(data(), vec![Box::new(PoliticsSystem), Box::new(Pays)], Box::new(Idle), seed, "en") }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn play(e: &mut Engine, c: CountryId, months: i32) {
    let next = e.world.date.plus(months);
    let w = e.world.country_mut(c);
    w.controller = Controller::Player { player: 1 };
    w.politics.next_election = Some(next);
}
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Result<Outcome, String> { e.execute(Command::new(c, Source::Player, action, params)) }
fn view(e: &Engine, c: CountryId) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, "politics.trail", &json!({})).unwrap() }
fn more(e: &Engine, c: CountryId) -> Value { let d = data(); let p = d.find_policy("subsidy_farming").unwrap(); let x = &d.policies[p.i()]; let now = e.world.country(c).policy(p); json!([{"op": "set_policy", "policy": "subsidy_farming", "value": (now + 0.3 * (x.max - x.min)).min(x.max)}]) }
fn lead(e: &Engine, c: CountryId) -> usize { e.world.country(c).politics.government.coalition[0] as usize }
fn moved(e: &Engine, c: CountryId) -> f64 { let i = lead(e, c) as u64; view(e, c)["parties"].as_array().unwrap().iter().find(|x| x["party"]["id"] == i).unwrap()["moved"].as_f64().unwrap() }

#[test]
fn a_visit_without_a_promise_changes_nothing_and_a_promise_moves_those_it_touches() {
    let c = id("POL");
    let mut e = engine(3);
    play(&mut e, c, 6);
    let r = e.world.country(c).regions[0].id;
    act(&mut e, c, "politics.tour", json!({"region": EntityRef::Region(r), "days": 10})).unwrap();
    assert_eq!(moved(&e, c), 0.0);
    let ops = more(&e, c);
    act(&mut e, c, "politics.campaign_promise", json!({"ops": ops})).unwrap();
    let d = data();
    let l = trail::lifts(e.world.country(c), &d).unwrap();
    let mine = &l[lead(&e, c)];
    let (farm, work) = (GroupKind::Farmers.i(), GroupKind::Workers.i());
    assert!(mine.iter().all(|x| x[farm] > 0.0 && x[work] < 0.0));
    assert!(mine[0][farm] > mine[1][farm], "a visit reached nobody");
    assert!((mine[0][farm] / mine[0][work] + 4.0).abs() < 1e-9, "a promise weighs otherwise than its law");
}

#[test]
fn a_leader_has_only_the_days_of_the_campaign() {
    let c = id("POL");
    let mut e = engine(3);
    play(&mut e, c, 6);
    let r = EntityRef::Region(e.world.country(c).regions[0].id);
    act(&mut e, c, "politics.tour", json!({"region": r, "days": 40})).unwrap();
    assert!(act(&mut e, c, "politics.tour", json!({"region": r, "days": 40})).unwrap_err().contains("days left"));
    act(&mut e, c, "politics.tour", json!({"region": r, "group": "farmers", "days": 20})).unwrap();
}

#[test]
fn a_party_that_breaks_its_word_is_believed_less() {
    let c = id("POL");
    let mut e = engine(3);
    let i = lead(&e, c);
    let d = data();
    let r = trail_rules(&d);
    let before = trail::credit(e.world.country(c), r, i);
    e.world.country_mut(c).politics.parties[i].word = [0.0, 2.0];
    let after = trail::credit(e.world.country(c), r, i);
    assert!(after < before);
    e.world.country_mut(c).politics.parties[i].word = [2.0, 0.0];
    assert!(trail::credit(e.world.country(c), r, i) > before);
}

#[test]
fn every_party_campaigns_and_the_winner_is_held_to_its_promises() {
    let c = id("POL");
    let mut e = engine(3);
    play(&mut e, c, 3);
    let ops = more(&e, c);
    act(&mut e, c, "politics.campaign_promise", json!({"ops": ops})).unwrap();
    let mine = lead(&e, c) as u8;
    let mut said = vec![];
    let mut seen = None;
    for _ in 0..12 {
        e.step_month(&[]);
        let p = &e.world.country(c).politics;
        if let Some(t) = &p.trail { said.clone_from(&t.stands); seen = Some(t.clone()); }
        if p.elections.iter().any(|x| x.night.is_some()) && p.trail.is_none() && p.forming.is_none() { break; }
    }
    let t = seen.expect("a campaign");
    let d = data();
    assert!(said.iter().any(|s| s.party != mine), "only the player spoke");
    for i in 0..e.world.country(c).politics.parties.len() as u8 { assert!(t.days(i) <= trail_rules(&d).all_days() + 1e-6); }
    let p = &e.world.country(c).politics;
    assert!(p.trail.is_none(), "the campaign never ended");
    let l = p.government.coalition[0];
    assert!(said.iter().any(|s| s.party == l), "the winner had promised nothing");
    for s in said.iter().filter(|s| s.party == l) {
        assert!(p.pledges.iter().any(|x| x.to.is_none() && matches!(&x.what, PledgeKind::Law { ops } if serde_json::to_string(ops).unwrap() == serde_json::to_string(&s.ops).unwrap())), "a promise of the winner was forgotten");
    }
}
