use ni_core::prelude::*;
use ni_politics::night::Count;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("data"))).clone() }

#[test]
fn small_places_report_before_large_ones() {
    let c = data().find_country("POL").unwrap();
    let mut e = ni_server::new_engine(data(), 5, "en");
    let next = e.world.date.plus(1);
    e.world.country_mut(c).politics.next_election = Some(next);
    for _ in 0..2 { e.step_month(&[]); }
    let x = e.world.country(c).politics.elections.iter().rev().find(|x| x.night.is_some()).expect("a night");
    let n = x.night.as_ref().unwrap();
    let d = data();
    let count = Count::new(n, &d, &x.seats);
    let half = count.hours().into_iter().map(|h| count.frame(h)).find(|f| f.counted >= 0.3).unwrap();
    let part = |kind: u8| { let (a, b) = n.places.iter().zip(&half.done).filter(|p| p.0.kind == kind).fold((0.0, 0.0), |s, (p, f)| (s.0 + p.cast() * f, s.1 + p.cast())); a / b };
    assert!(part(0) > part(1) && part(1) > part(2), "{} {} {}", part(0), part(1), part(2));
}

#[test]
fn a_leader_who_stays_away_is_not_heard_in_the_debate() {
    let c = data().find_country("POL").unwrap();
    let run = |stay: bool| {
        let mut e = ni_server::new_engine(data(), 6, "en");
        e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).expect("control");
        let next = e.world.date.plus(3);
        e.world.country_mut(c).politics.next_election = Some(next);
        let me = e.world.country(c).politics.government.coalition[0];
        let ops = json!([{"op": "set_policy", "policy": "retirement_age", "value": 60}]);
        e.execute(Command::new(c, Source::Player, "politics.campaign_promise", json!({"ops": ops}))).expect("a promise");
        if stay { e.execute(Command::new(c, Source::Player, "politics.debate", json!({"attend": false}))).expect("a refusal"); }
        for _ in 0..4 {
            e.step_month(&[]);
            if let Some(d) = e.world.country(c).politics.trail.as_ref().and_then(|t| t.debate.clone()) { return (d, me); }
        }
        panic!("no debate was held");
    };
    let ((came, me), (away, _)) = (run(false), run(true));
    let seen = |d: &Debate| d.seen.iter().find(|x| x.0 == me).map(|x| x.1);
    assert!(seen(&came).is_some_and(|x| x > 0.0));
    assert!(seen(&away).is_none() && !away.seen.is_empty());
    assert!(came.gain[me as usize] > away.gain[me as usize], "{:?} {:?}", came.gain, away.gain);
}
