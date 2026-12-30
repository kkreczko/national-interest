use ni_core::{data::GameData, ids::CauseId, model::*};

const ENGLAND: [(usize, f64, f64); 5] = [(6, 0.041, 0.027), (18, 0.062, 0.027), (30, 0.109, 0.023), (42, 0.136, 0.029), (54, 0.111, 0.027)];

fn play(d: &GameData, months: i32, span: usize) -> Vec<[f64; 2]> {
    let r = reform_rules(d);
    let start = Date::new(2008, 1);
    let mut i = Institution { awaits: [r.upset, 1.0], until: (months > 0).then(|| start.plus(months)), ..Default::default() };
    let (mut lost, mut handed) = (0.0, 0.0);
    (0..span).map(|m| {
        let [_, turned] = i.hand_over(start.plus(m as i32));
        handed += turned;
        i.turned = r.settled(i.turned, turned);
        lost = r.hospital_loss(lost, i.turned);
        [handed, lost]
    }).collect()
}

#[test]
fn hospitals_lose_the_work_that_merged_english_hospitals_lost() {
    let d = GameData::load(&GameData::locate()).unwrap();
    let run = play(&d, 0, 60);
    for (month, record, error) in ENGLAND {
        let lost = run[month - 1][1];
        println!("month {month}: {lost:.3} against {record:.3} with an error of {error:.3}");
        assert!((lost - record).abs() < error);
    }
}

#[test]
fn a_reform_disturbs_as_it_is_carried_out() {
    let d = GameData::load(&GameData::locate()).unwrap();
    let (now, slow) = (play(&d, 0, 60), play(&d, 24, 60));
    assert!((now[0][0] - 1.0).abs() < 1e-9);
    assert!(slow[0][0] < 0.05 && (slow[11][0] - 0.48).abs() < 0.02 && (slow[59][0] - 1.0).abs() < 1e-9);
    for (a, b) in now.iter().zip(&slow).take(24) { assert!(b[1] < a[1]); }
}

#[test]
fn two_laws_in_transition_end_where_and_when_they_would_alone() {
    let phase = |from: f64, to: f64, months: i32| Phase { policy: "social_contributions".into(), from, to, since: Date::new(2027, 1), months, cause: CauseId(0) };
    let mut one = vec![phase(0.33, 0.13, 12), phase(0.13, 0.05, 24)];
    let mut two = vec![phase(0.33, 0.25, 24), phase(0.25, 0.05, 12)];
    for month in 1..=24 {
        let at = Date::new(2027, 1).plus(month);
        let (a, b) = (Phase::walk(&mut one, at)[0].1, Phase::walk(&mut two, at)[0].1);
        let alone = 0.33 - 0.2 * (month as f64 / 12.0).min(1.0) - 0.08 * month as f64 / 24.0;
        assert!((a - b).abs() < 1e-12 && (a - alone).abs() < 1e-12, "month {month}: {a} {b} {alone}");
    }
    assert!(one.is_empty() && two.is_empty());
}
