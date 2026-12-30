use EntityRef as E;
use ni_core::prelude::*;
use ni_people::{interest::{self, purse}, make::income_unit};
use std::sync::Arc;

fn begin(seed: u64) -> Engine { let mut e = ni_server::new_engine(Arc::new(GameData::load(&GameData::locate()).unwrap()), seed, "pl"); e.step_month(&[]); e }
fn cmd(c: CountryId, action: &str, p: Value) -> Command { Command::new(c, Source::Player, action, p) }
fn endow(e: &mut Engine, p: PersonId, incomes: f64) {
    let c = e.world.person(p).country;
    let v = incomes * income_unit(&e.world, c);
    let x = e.world.person_mut(p);
    purse::absorb(x, ni_people::rules::rules(&e.data));
    purse::add(&mut x.fortune, Asset { kind: AssetKind::Cash, place: c, value: v, declared: true, trace: 0.2, dirty: 0.0, frozen: None });
    purse::settle(x);
}

#[test]
fn a_bribe_changes_the_vote_and_leaves_a_trail() {
    let mut e = begin(5);
    let c = e.data.find_country("POL").unwrap();
    e.world.country_mut(c).controller = Controller::Player { player: 0 };
    let b = interest::leader(&e.world, c).unwrap();
    endow(&mut e, b, 5000.0);
    let deputy = e.world.people.iter().find(|p| p.country == c && p.active() && p.id != b && p.roles.contains(&Role::Mp)).unwrap().id;
    { let x = e.world.person_mut(deputy); x.traits.integrity = 0.15; x.traits.greed = 0.9; x.traits.cunning = 0.5; }
    let now = e.world.date;
    let bill = Bill { id: 900, title: "Test".into(), text: String::new(), ops: vec![], unsupported: vec![], proposer: E::Country(c), stage: BillStage::Debate, introduced: now, vote_on: now.plus(2), support: vec![], cause: None, government: 1.0, result: None, path: Default::default(), promises: vec![] };
    e.world.country_mut(c).politics.bills.push(bill);
    let amount = 60.0 * income_unit(&e.world, c);
    let before = e.world.person(b).wealth;
    let r = e.execute(cmd(c, "people.pay", json!({"person": E::Person(deputy), "purpose": "vote", "matter": "bill:900", "amount": amount, "source": "purse"}))).unwrap();
    assert_eq!(r.key, "result.people.pay", "{r:?}");
    let promised = e.world.country(c).politics.bills.iter().find(|x| x.id == 900).unwrap().promises.clone();
    assert!(promised.iter().any(|q| q.0 == deputy && q.1 > 0.0), "{promised:?}");
    let deal = e.world.interest.deals.last().unwrap().clone();
    assert_eq!((deal.taker, deal.payer, deal.what.as_str()), (deputy, E::Person(b), "vote"));
    assert!((before - e.world.person(b).wealth - amount).abs() < 1e-6 * amount);
    let has = |p: PersonId, k: &str| e.world.person(p).secrets.iter().any(|s| s.key == k && !s.public);
    assert!(has(deputy, "sold_vote") && has(b, "bribe_given"));
}
