use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }
fn game(seed: u64, k: &str) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), seed, "en");
    let c = data().find_country(k).expect("country");
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
    e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": "mine"}))).expect("reins");
    e.step_month(&[]);
    (e, c)
}
fn pol(e: &Engine, c: CountryId) -> &Politics { &e.world.country(c).politics }
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Result<Outcome, String> { e.execute(Command::new(c, Source::Player, action, params)) }
fn change(e: &mut Engine, c: CountryId, set: &[u8], reason: &str) { let d = data(); ni_politics::government::change(&mut e.world, &Ctx { data: &d, seed: 1, tick: 0, systems: &[] }, c, set.to_vec(), None, reason, None); }
fn ministers(e: &Engine, c: CountryId) -> Vec<(Office, Option<u8>)> { Office::CABINET.iter().filter_map(|o| pol(e, c).holder(*o).map(|x| (*o, e.world.person(x).party))).collect() }

#[test]
fn ministers_of_a_party_that_lost_power_leave_with_it() {
    let (mut e, c) = game(5, "POL");
    let old = pol(&e, c).government.coalition.clone();
    let mut other: Vec<u8> = (0..pol(&e, c).parties.len() as u8).filter(|i| !old.contains(i) && pol(&e, c).parties[*i as usize].seats > 0).collect();
    other.sort_by_key(|i| std::cmp::Reverse(pol(&e, c).parties[*i as usize].seats));
    assert!(ministers(&e, c).iter().any(|x| x.1.is_some_and(|i| old.contains(&i))));
    change(&mut e, c, &other[..2], "election");
    let now = ministers(&e, c);
    assert!(now.len() == Office::CABINET.len() && now.iter().all(|x| x.1.is_none_or(|i| other[..2].contains(&i))), "{now:?}, governing {:?}", &other[..2]);
    let gone = other[1];
    e.world.country_mut(c).politics.capital = 100.0;
    act(&mut e, c, "politics.coalition", json!({"party": format!("party:{}:{gone}", c.0), "join": false})).expect("out of the cabinet");
    let now = ministers(&e, c);
    assert!(now.iter().all(|x| x.1 != Some(gone)), "{now:?}, {gone} was put out");
}
