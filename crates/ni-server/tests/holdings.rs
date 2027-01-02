use ni_core::prelude::*;
use ni_economy::held;
use ni_nations::{bond, demands, embargo, trade_share, war};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn engine() -> Engine { let mut e = ni_server::new_engine(data(), 201, "en"); e.step_month(&[]); e }
fn name(c: CountryId) -> String { data().countries[c.i()].iso3.clone() }

#[test]
fn what_a_state_owns_in_another_makes_a_break_dearer() {
    let mut e = engine();
    let d = data();
    let w = &e.world;
    let mut pairs: Vec<(f64, f64, CountryId, CountryId)> = w.country_ids().flat_map(|a| w.country_ids().map(move |b| (a, b))).filter(|(a, b)| a != b && w.country(*a).alive() && w.country(*b).alive()).map(|(a, b)| (bond::share(w, &d, a, b), trade_share(w, a, b), a, b)).collect();
    assert!(pairs.iter().filter(|p| held::closed(w, p.2, p.3)).all(|p| p.0 == 0.0));
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    for p in pairs.iter().take(25) { println!("{} owns in {}: {:.3} beside trade {:.3}, {:.0} m a year", name(p.2), name(p.3), p.0, p.1, held::earned(w, p.2, p.3)); }
    let mut ratio: Vec<f64> = pairs.iter().filter(|p| p.1 > 0.05).map(|p| p.0 / p.1).collect();
    ratio.sort_by(f64::total_cmp);
    println!("pairs over 5% of trade: {}, owned against trade: median {:.3}, ninth tenth {:.3}", ratio.len(), ratio[ratio.len() / 2], ratio[ratio.len() * 9 / 10]);
    for (a, b) in [("USA", "CHN"), ("CHN", "USA"), ("DEU", "POL"), ("POL", "DEU"), ("USA", "RUS"), ("JPN", "CHN"), ("GBR", "USA")] { println!("{a} in {b}: owned {:.3}, trade {:.3}", bond::share(w, &d, id(a), id(b)), trade_share(w, id(a), id(b))); }
    println!("told at the start: {}", w.events.iter().filter(|x| x.key == "income_held").count());
    let (me, x) = (id("DEU"), id("POL"));
    let near = ni_nations::menace::Field::new(w, &d);
    let own = bond::share(w, &d, me, x);
    assert!(own > 0.0);
    let ours = |w: &World, scope: &str| embargo::bites(w, &d, me, x).into_iter().find(|b| b.scope == scope).unwrap().ours;
    let with = [demands::act_worth(w, &d, &near, me, x, "break_relations", 0.0, 0.0), ours(w, "finance"), ours(w, "everything"), ours(w, "energy")];
    e.world.trade.earn.iter_mut().for_each(|r| r.fill(0.0));
    let w = &e.world;
    let bare = [demands::act_worth(w, &d, &near, me, x, "break_relations", 0.0, 0.0), ours(w, "finance"), ours(w, "everything"), ours(w, "energy")];
    assert!(with[0] < bare[0] && (with[1] - bare[1] - own).abs() < 1e-9 && (with[2] - bare[2] - own).abs() < 1e-9 && with[3] == bare[3], "{with:?} {bare:?}");
}

#[test]
fn a_war_holds_back_what_the_enemy_earns_and_the_peace_divides_it() {
    let mut e = engine();
    let d = data();
    let (a, b) = (id("CHN"), id("SGP"));
    e.world.country_mut(a).politics.capital = 100.0;
    e.execute(Command::new(a, Source::Editor, "nations.war", json!({"country": "SGP", "goal": "punish"}))).unwrap();
    let mut seen = [0.0; 2];
    for _ in 0..3 {
        e.step_month(&[]);
        let now = [held::total(&e.world, a, b), held::total(&e.world, b, a)];
        println!("held {now:?} of a year's {:?}", [held::earned(&e.world, b, a), held::earned(&e.world, a, b)]);
        assert!(now[0] > seen[0] && now[1] > seen[1]);
        seen = now;
    }
    assert!(e.world.events.iter().any(|x| x.key == "income_held" && x.countries.contains(&a) && x.countries.contains(&b)));
    let i = e.world.wars.iter().position(|x| x.until.is_none() && x.attackers.contains(&a) && x.defenders.contains(&b)).unwrap();
    let locked = |w: &World, c: CountryId| { let x = &w.country(c).econ; x.x.locked.map_or(0.0, |l| x.ledger.balance(l)) / x.m.fx };
    let value = |kept, share| war::asked(&e.world, &d, i, b, "white", war::Bill { share, held: kept }).iter().filter(|p| p.0 == "why.held_income").map(|p| p.1).sum::<f64>();
    assert!(value(Kept::Return, 0.0) > value(Kept::Take, 0.0));
    let after = |terms: &str, share: f64, kept: Kept| { let mut w = e.world.clone(); war::close(&mut w, &d, i, terms, a, war::Bill { share, held: kept }); w };
    let gov = |w: &World, c: CountryId| { let x = &w.country(c).econ; x.ledger.balance(x.gov) / x.m.fx };
    let (base, take) = (after("white", 0.0, Kept::Return), after("white", 0.0, Kept::Take));
    assert!(held::total(&take, a, b) < 1e-6 && held::total(&take, b, a) > 0.0, "the winner keeps, the loser gives back later");
    assert!((gov(&take, a) - gov(&base, a) - seen[0]).abs() < 1e-3 * seen[0].max(1.0), "{} {} {}", gov(&take, a), gov(&base, a), seen[0]);
    let (plain, set) = (after("white", 0.02, Kept::Return), after("white", 0.02, Kept::Reparation));
    assert!(held::total(&set, a, b) < 0.01 * seen[0].max(1.0) && (gov(&plain, a) - gov(&set, a)).abs() < 1e-3 * seen[0].max(1.0), "the sum kept counts against the reparations: {} {}", gov(&plain, a), gov(&set, a));
    war::close(&mut e.world, &d, i, "white", a, war::Bill::default());
    e.step_month(&[]);
    assert!(held::total(&e.world, a, b) < 1e-6 && held::total(&e.world, b, a) < 1e-6 && locked(&e.world, a) < seen[0]);
    assert!(e.world.events.iter().any(|x| x.key == "held_returned"));
}
