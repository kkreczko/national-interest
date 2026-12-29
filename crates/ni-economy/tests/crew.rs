use ni_economy::crew;

const ROOM: f64 = 100.0;
const EACH: f64 = 0.2;
const LEAVE: f64 = 0.035;

fn idle_then_called(usual: f64, fed: f64) -> (f64, f64) {
    let mut workers = crew::need(ROOM * usual, 0.0, EACH, 1.0);
    let start = workers;
    let stand = crew::stand(ROOM, 1.0, fed, usual);
    for _ in 0..52 { workers = crew::turn(workers, crew::need(0.0, stand, EACH, 1.0), 1.0, LEAVE); }
    let kept = workers / start;
    let stand = crew::stand(ROOM, 1.0, 1.0, usual);
    workers = crew::turn(workers, crew::need(ROOM, stand, EACH, 1.0), 1.0, LEAVE);
    (kept, crew::able(workers, ROOM, stand, EACH, 1.0))
}

#[test]
fn a_plant_idle_for_a_year_gives_its_capacity_in_the_week_it_is_called() {
    let seen: Vec<(f64, f64, f64)> = [0.15, 0.4, 0.8].into_iter().map(|usual| { let (kept, gives) = idle_then_called(usual, 1.0); (usual, kept, gives) }).collect();
    println!("usual running, crew kept, given in the first week: {seen:?}");
    for (usual, kept, gives) in seen { assert!(kept > 0.999 && gives >= 0.9 * ROOM, "usual {usual}: kept {kept}, gives {gives}"); }
}

#[test]
fn a_plant_without_fuel_for_a_year_loses_its_crew() {
    let (kept, gives) = idle_then_called(0.4, 0.0);
    println!("crew kept {kept}, given in the first week {gives}");
    assert!(kept < 0.2 && gives < 0.5 * ROOM, "kept {kept}, gives {gives}");
}
