use ni_core::{data::GameData, model::*};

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
