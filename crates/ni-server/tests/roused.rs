use ni_core::{engine::Engine, prelude::*};
use ni_people::hold;
use std::{path::Path, sync::Arc};

const SEEDS: [u64; 3] = [114, 115, 116];
const HELP: f64 = 0.42e-6;
const WARM: usize = 12;
const MONTHS: usize = 6;

fn data() -> Arc<GameData> { Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), ni_core::genesis::START_YEAR).unwrap()) }

fn anger(c: &Country) -> f64 { c.regions.iter().map(|r| r.sparks.iter().take(3).sum::<f64>()).sum::<f64>() / c.regions.len().max(1) as f64 }
fn run(d: &Arc<GameData>, e: &mut Engine, by: CountryId, on: &[CountryId], turned: bool) -> Vec<f64> {
    let s = &mut e.world.country_mut(by);
    s.services.points = 1e4;
    s.politics.capital = 1e3;
    let base = e.world.ops.len();
    for c in on {
        let mut o = e.world.ops[0].clone();
        (o.actor, o.kind, o.target, o.params) = (by, "rouse".into(), EntityRef::Country(*c), json!({"country": EntityRef::Country(*c), "what": "protest"}));
        o.budget = HELP * e.world.country(by).econ.m.gdp;
        (o.published, o.leak, o.intercepted, o.case) = (None, None, None, Default::default());
        e.world.ops.push(o);
        let i = e.world.ops.len() - 1;
        hold::begin(&mut e.world, d, i);
    }
    let mut sum = vec![0.0; on.len()];
    for _ in 0..MONTHS {
        for (o, c) in e.world.ops[base..].iter_mut().zip(on) {
            o.status = OpStatus::Running;
            (o.published, o.leak, o.detected_by) = (None, None, vec![]);
            let h = o.case.hold.as_mut().unwrap();
            (h.depth, h.turned) = (1.0, turned.then_some(*c));
        }
        e.step_month(&[]);
        for (s, c) in sum.iter_mut().zip(on) { *s += e.world.country(*c).unrest() / MONTHS as f64; }
    }
    sum
}

#[test]
fn help_carries_anger_further_and_makes_none() {
    let d = data();
    let by = d.find_country("USA").unwrap();
    let (mut angry, mut calm) = (vec![], vec![]);
    for seed in SEEDS {
        let start = || { let mut e: Engine = ni_server::new_engine(d.clone(), seed, "en"); for _ in 0..WARM { e.step_month(&[]); } e };
        let mut helped = start();
        let mut list: Vec<(f64, CountryId)> = helped.world.countries.iter().filter(|c| c.full() && c.id != by).map(|c| (anger(c), c.id)).collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let on: Vec<CountryId> = list[..3].iter().chain(&list[list.len() - 3..]).map(|x| x.1).collect();
        let (with, without) = (run(&d, &mut helped, by, &on, false), run(&d, &mut start(), by, &on, true));
        for (i, c) in on.iter().enumerate() {
            println!("{} seed {seed}: anger {:.3}, unrest {:.4} without, {:.4} with", d.countries[c.i()].iso3, list.iter().find(|x| x.1 == *c).unwrap().0, without[i], with[i]);
            if i < 3 { angry.push(with[i] - without[i]); } else { calm.push(with[i] - without[i]); }
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let m = mean(&angry);
    let error = (angry.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (angry.len() - 1) as f64).sqrt() / (angry.len() as f64).sqrt();
    println!("angry: mean {m:.4}, standard error {error:.4}; calm: mean {:.4}", mean(&calm));
    assert!(angry.iter().all(|x| *x > 0.0) && m > 3.0 * error);
    assert!(mean(&calm) < 0.1 * m);
}

#[test]
fn an_attack_on_the_banks_costs_little_of_a_year() {
    let d = data();
    let c = d.find_country("DEU").unwrap();
    let run = |days: f64| {
        let mut e = ni_server::new_engine(d.clone(), SEEDS[0], "en");
        for _ in 0..2 { e.step_month(&[]); }
        hold::outage(&mut e.world, &d, c, "banks", days);
        let mut sum = (0.0, 0.0);
        for _ in 0..12 { e.step_month(&[]); let x = &e.world.country(c).econ; sum = (sum.0 + x.x.output[d.industry("finance_ind").i()], sum.1 + x.m.gdp); }
        sum
    };
    let table = &hold::rules(&d).outage;
    let (calm, usual, worst) = (run(0.0), run(hold::at(table, 0.5)), run(table.last().unwrap()[1]));
    let lost = |x: (f64, f64)| (1.0 - x.0 / calm.0, 1.0 - x.1 / calm.1);
    println!("lost of a year of finance and of all output: the middle outage {:.5} {:.6}, the longest {:.5} {:.6}", lost(usual).0, lost(usual).1, lost(worst).0, lost(worst).1);
    assert!(lost(worst).0 > lost(usual).0 && lost(usual).1 < 0.001);
}
