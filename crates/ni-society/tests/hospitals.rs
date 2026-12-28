use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data(start: i32) -> Arc<GameData> {
    static D: OnceLock<[Arc<GameData>; 3]> = OnceLock::new();
    let all = D.get_or_init(|| [2000, 2008, 2027].map(|y| Arc::new(GameData::load_start(&GameData::locate(), y).unwrap())));
    all[match start { 2000 => 0, 2008 => 1, _ => 2 }].clone()
}
fn engine(start: i32, seed: u64) -> Engine {
    let mut e = Engine::new(data(start), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "en");
    for c in &mut e.world.countries { c.econ.m.wage = 1.0; c.econ.m.cpi = 1.0; c.econ.x.fill = vec![1.0; e.data.goods.len()]; c.econ.x.dem = vec![c.population(); e.data.goods.len()]; c.politics.capital = 100.0; c.politics.stability = 0.6; for r in &mut c.regions { r.econ.fed = [1.0; 10]; for g in &mut r.groups { g.income = 1.0; } } }
    e.world.plagues.calm = true;
    months(&mut e, 4);
    e
}
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn id(e: &Engine, k: &str) -> CountryId { e.data.find_country(k).unwrap() }
fn c<'a>(e: &'a Engine, k: &str) -> &'a Country { e.world.country(id(e, k)) }
fn h<'a>(e: &'a Engine, k: &str) -> &'a Hospitals { &c(e, k).society.hospitals }
fn lost(e: &Engine, k: &str) -> f64 { h(e, k).lost() / c(e, k).population() * 1e5 }
fn dead(e: &Engine, k: &str) -> f64 { c(e, k).regions.iter().map(|r| r.pop.deaths_y).sum() }

#[test]
fn the_start_agrees_with_the_record_and_holds() {
    for start in [2000, 2008, 2027] {
        let mut e = engine(start, 1);
        let facts: serde_json::Value = data(start).extra("society/hospitals.json").unwrap();
        let all: Vec<String> = e.world.countries.iter().filter(|x| x.full()).map(|x| x.iso3.clone()).collect();
        for k in &all {
            let row = &facts["starts"][start.to_string()][k];
            let Some(beds) = row[0].as_f64() else { continue };
            let has = c(&e, k).regions.iter().map(|r| r.ward.beds).sum::<f64>() / c(&e, k).population();
            assert!((has / beds - 1.0).abs() < 0.05, "{start} {k}: {has:.2} beds against {beds:.2}");
            assert!((h(&e, k).pool[0] / c(&e, k).population() / row[1].as_f64().unwrap() - 1.0).abs() < 0.05, "{start} {k}: doctors");
        }
        let before: Vec<f64> = all.iter().map(|k| lost(&e, k)).collect();
        months(&mut e, 120);
        for (k, b) in all.iter().zip(before) { let now = lost(&e, k); assert!(now.is_finite() && now < 2.5 * b + 40.0 && h(&e, k).pool[0] > 0.0, "{start} {k}: {b:.0} then {now:.0}"); }
    }
}

#[test]
fn poorer_states_lose_more_people_that_care_would_save() {
    let e = engine(2027, 1);
    let mut all: Vec<(f64, f64, f64)> = e.world.countries.iter().filter(|x| x.full() && x.population() > 1000.0).map(|x| (x.econ.m.gdp / x.econ.m.fx / x.population(), x.population(), x.society.hospitals.lost())).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let part = |l: &[(f64, f64, f64)]| l.iter().map(|x| x.2).sum::<f64>() / l.iter().map(|x| x.1).sum::<f64>() * 1e5;
    let (poor, rich) = (part(&all[..all.len() / 4]), part(&all[3 * all.len() / 4..]));
    println!("avoidable deaths per 100,000: poorest quarter {poor:.0}, richest {rich:.0}; ROU {:.0}, POL {:.0}, DEU {:.0}, CHE {:.0}", lost(&e, "ROU"), lost(&e, "POL"), lost(&e, "DEU"), lost(&e, "CHE"));
    assert!(poor > 2.0 * rich);
    assert!(lost(&e, "ROU") > lost(&e, "DEU") && lost(&e, "POL") > lost(&e, "CHE"));
}

#[test]
fn with_more_than_enough_of_everything_almost_nobody_dies_for_want_of_care() {
    for (seed, k) in [(1, "POL"), (2, "NGA"), (3, "BRA")] {
        let mut e = engine(2027, seed);
        let before = lost(&e, k);
        let i = id(&e, k);
        for _ in 0..24 {
            let x = e.world.country_mut(i);
            let n = x.population();
            let s = &mut x.society.hospitals;
            for q in 0..2 { s.pool[q] = 60.0 * n; }
            for key in ["posts_0", "posts_1"] { s.start.insert(key.into(), 60.0); }
            for r in &mut x.regions { let n = r.pop.total(); r.ward.beds = 40.0 * n; r.ward.plan = 40.0; r.ward.staff = [60.0 * n; 2]; }
if let Some(i) = x.institutions.list.get_mut("health") { i.base = 1.0; i.covered = [1.0; 10]; }
            months(&mut e, 1);
        }
        let after = lost(&e, k);
        println!("{k}: {before:.0} avoidable deaths per 100,000, with abundant care {after:.1}, waiting {:.1} weeks", h(&e, k).wait);
        assert!(after < 0.1 * before, "{k}: {before:.0} then {after:.1}");
    }
}

#[test]
fn halving_the_hospitals_of_a_region_is_felt_there_and_next_door() {
    for (seed, k) in [(1, "POL"), (2, "ITA"), (3, "TUR")] {
        let run = |cut: f64| {
            let mut e = engine(2027, seed);
            let i = id(&e, k);
            let at = c(&e, k).regions.iter().enumerate().max_by(|a, b| a.1.pop.total().total_cmp(&b.1.pop.total())).unwrap().0;
            let w = &mut e.world.country_mut(i).regions[at].ward;
            w.beds *= cut; w.plan *= cut; w.staff = w.staff.map(|x| x * cut);
            months(&mut e, 6);
            (e, at)
        };
        let ((calm, at), (cut, _), (tiny, _)) = (run(1.0), run(0.5), run(0.999));
        let of = |e: &Engine| { let r = &c(e, k).regions; let w = &r[at].ward; let others = r.iter().enumerate().filter(|x| x.0 != at); (w.wait, w.lost / r[at].pop.total(), others.clone().map(|x| x.1.ward.taken).sum::<f64>(), others.map(|x| x.1.ward.load * x.1.pop.total()).sum::<f64>()) };
        let (a, b, p) = (of(&calm), of(&cut), of(&tiny));
        println!("{k}: waiting {:.1} to {:.1} weeks, avoidable deaths {:+.0}%, patients taken by others {:.0}, load next door {:+.2}%; placebo {:+.2}%", a.0, b.0, 100.0 * (b.1 / a.1 - 1.0), b.2, 100.0 * (b.3 / a.3 - 1.0), 100.0 * (p.1 / a.1 - 1.0));
        assert!(b.0 > 1.2 * a.0 && b.1 > 1.15 * a.1 && b.1 - a.1 > 3.0 * (p.1 - a.1).abs());
        assert!(b.2 > 0.0 && b.3 > a.3, "{k}: the neighbours felt nothing");
    }
}

#[test]
fn an_open_market_draws_doctors_from_poorer_members() {
    for (start, k, seed) in [(2000, "POL", 1), (2000, "ROU", 2), (2000, "POL", 3)] {
        let run = |join: Option<&str>| {
            let mut e = engine(start, seed);
            if let Some(b) = join { let i = id(&e, k); e.world.country_mut(i).blocs.push(b.into()); }
            let mut gone = 0.0;
            for _ in 0..36 { months(&mut e, 1); gone += h(&e, k).left[0] / 12.0; }
            (gone / h(&e, k).pool[0], h(&e, k).pool[0])
        };
        let (out, inside, other) = (run(None), run(Some("EU")), run(Some("NOWHERE")));
        println!("{k} from {start}: {:.1}% of doctors left in three years outside, {:.1}% inside the common market, {:.1}% in an empty bloc", 100.0 * out.0, 100.0 * inside.0, 100.0 * other.0);
        assert!(inside.0 > 1.5 * out.0 && inside.1 < out.1 && (other.0 - out.0).abs() < 1e-6);
        assert!((0.03..0.15).contains(&inside.0));
    }
}

#[test]
fn an_epidemic_overwhelms_the_region_it_strikes() {
    for (seed, ill) in [(1, 3000.0), (2, 5000.0)] {
        let run = |people: f64| {
            let mut e = engine(2027, seed);
            let i = id(&e, "ITA");
            let at = c(&e, "ITA").regions.iter().enumerate().max_by(|a, b| a.1.pop.total().total_cmp(&b.1.pop.total())).unwrap().0;
            for _ in 0..2 { let n = c(&e, "ITA").regions[at].pop.total() / 10_000.0; e.world.country_mut(i).regions[at].ward.admit(3, people * 10.0 * n); months(&mut e, 1); }
            let r = &c(&e, "ITA").regions[at];
            (r.ward.load, r.ward.lost / r.pop.total() * 1e5, r.ward.sent, r.ward.minutes)
        };
        let (calm, full, few) = (run(0.0), run(ill), run(5.0));
        println!("{} patients a month per million: load {:.2} to {:.2}, avoidable deaths of others {:.0} to {:.0} per 100,000, {:.0} moved away, ambulances {:.0} to {:.0} minutes", ill, calm.0, full.0, calm.1, full.1, full.2, calm.3, full.3);
        assert!(full.0 > 1.0 && full.0 > calm.0 + 0.2 && full.1 > calm.1 && full.1 - calm.1 > 3.0 * (few.1 - calm.1).abs());
    }
}

#[test]
fn pay_that_falls_behind_ends_in_a_strike() {
    for (seed, k) in [(1, "GBR"), (2, "POL"), (3, "KOR")] {
        let run = |pay: f64| {
            let mut e = engine(2027, seed);
            let i = id(&e, k);
            let p = e.data.policy("public_wages").i();
            e.world.country_mut(i).policies[p] *= pay;
            let mut first = None;
            for m in 0..60 { months(&mut e, 1); if first.is_none() && h(&e, k).strike > 0.0 { first = Some(m); } }
            (first, h(&e, k).pool[0], h(&e, k).wait)
        };
        let (calm, cut, tiny, more) = (run(1.0), run(0.72), run(1.001), run(1.4));
        println!("{k}: pay up 40%, doctors {:+.1}%, waiting {:.1} against {:.1} weeks, placebo {:.2}", 100.0 * (more.1 / calm.1 - 1.0), more.2, calm.2, tiny.2);
        assert!(more.1 > calm.1 && calm.2 - more.2 > 3.0 * (calm.2 - tiny.2).abs(), "{k}: better pay did not shorten the wait");
        println!("{k}: pay down 28%, first strike after {:?} months (without the cut {:?}), doctors {:+.1}%, waiting {:.1} against {:.1} weeks", cut.0, calm.0, 100.0 * (cut.1 / calm.1 - 1.0), cut.2, calm.2);
        assert!(cut.0.is_some_and(|m| calm.0.is_none_or(|n| m < n)) && cut.1 < calm.1);
    }
}

#[test]
fn empty_pharmacies_and_the_wounded_cost_lives() {
    for (seed, k) in [(1, "POL"), (2, "TUR"), (3, "MEX")] {
        let run = |fill: f64, wounded: f64| {
            let mut e = engine(2027, seed);
            let i = id(&e, k);
            let g = e.data.find_good("pharmaceuticals").unwrap().i();
            for _ in 0..12 {
                let x = e.world.country_mut(i);
                x.econ.x.fill[g] = fill;
                x.forces.wounded = wounded * x.population();
                months(&mut e, 1);
            }
            (lost(&e, k), h(&e, k).load, dead(&e, k), h(&e, k).wait)
        };
        let (calm, dry, war, tiny) = (run(1.0, 0.0), run(0.3, 0.0), run(1.0, 4.0), run(0.999, 0.0));
        println!("{k}: avoidable deaths {:.0}, without medicines {:.0}, deaths {:+.1}%; wounded: load {:.2} to {:.2}, waiting {:.1} to {:.1}", calm.0, dry.0, 100.0 * (dry.2 / calm.2 - 1.0), calm.1, war.1, calm.3, war.3);
        assert!(dry.0 > 1.2 * calm.0 && dry.2 > calm.2 && dry.0 - calm.0 > 3.0 * (tiny.0 - calm.0).abs());
        assert!(war.1 > calm.1 + 0.05 && war.3 > calm.3);
    }
}

#[test]
fn accidents_have_a_way_in() {
    let mut e = engine(2027, 1);
    let i = id(&e, "FRA");
    let before = c(&e, "FRA").regions[0].ward.load;
    let n = c(&e, "FRA").regions[0].pop.total();
    e.world.country_mut(i).regions[0].ward.admit(2, 5.0 * n);
    months(&mut e, 1);
    let w = &c(&e, "FRA").regions[0].ward;
    assert!(w.load > before && w.inside[2] > 0.0 && w.harmed == [0.0; 4]);
}

#[test]
fn the_wounded_lie_near_the_front_and_poor_care_leaves_more_of_them_lame() {
    let run = |wounded: bool, staff: f64| {
        let mut e = engine(2027, 1);
        let i = id(&e, "POL");
        let at = e.world.country(i).regions[0].id;
        for _ in 0..6 {
            let x = e.world.country_mut(i);
            let n = if wounded { 8.0 * x.regions[0].pop.total() } else { 0.0 };
            x.forces.wounded = n;
            x.forces.hurt = if wounded { vec![(at, n)] } else { vec![] };
            for v in x.society.hospitals.pool.iter_mut() { *v *= staff; }
            months(&mut e, 1);
        }
        let x = c(&e, "POL");
        (x.regions[0].ward.load, x.regions[0].ward.wait, x.regions.iter().skip(1).map(|r| r.ward.inside[0]).sum::<f64>(), x.regions[0].ward.inside[0], x.forces.harm)
    };
    let (calm, war, thin) = (run(false, 1.0), run(true, 1.0), run(true, 0.9));
    println!("load, wait, wounded elsewhere, wounded there, harm: {calm:?}, with wounded {war:?}, with fewer hands {thin:?}");
    assert!(war.0 > calm.0 && war.1 > calm.1 && war.2 == 0.0 && war.3 > 0.0);
    assert!(calm.4 == 1.0 && war.4 > 0.0 && thin.4 > war.4);
}
