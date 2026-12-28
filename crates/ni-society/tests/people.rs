use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn fed(e: &mut Engine) { for c in &mut e.world.countries { c.politics.capital = 100.0; for r in &mut c.regions { r.econ.fed = [1.0; 10]; for g in &mut r.groups { g.income = 1.0; } } } }
fn engine(d: Arc<GameData>, seed: u64) -> Engine {
    let mut e = Engine::new(d, vec![Box::new(SocietySystem)], Box::new(Idle), seed, "en");
    e.world.plagues.calm = true;
    fed(&mut e);
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn folk<'a>(e: &'a Engine, k: &str) -> &'a Folk { &e.world.country(id(k)).society.folk }
fn years(e: &mut Engine, n: u32, mut f: impl FnMut(&mut World)) { for _ in 0..n * 12 { f(&mut e.world); fed(e); e.step_month(&[]); } }

#[test]
fn every_start_opens_with_the_recorded_ages() {
    for year in [2000, 2008, 2014, 2022, 2027] {
        let d = Arc::new(GameData::load_start(&GameData::locate(), year).unwrap());
        let e = engine(d.clone(), 1);
        let book = folk_book(&d);
        for c in &e.world.countries {
            let f = &c.society.folk;
            let Some(s) = book.starts[&year].get(&c.iso3) else { continue };
            let (real, all) = (s.bands(), c.population());
            let sum: f64 = real.iter().sum();
            assert!(f.ready() && (f.total() / all - 1.0).abs() < 1e-6, "{year} {}: {} against {all}", c.iso3, f.total());
            for (b, x) in f.bands(f.passed(e.world.date)).iter().enumerate() { assert!(((x[0] + x[1]) / all - real[b] / sum).abs() < 1e-6, "{year} {} band {b}", c.iso3); }
        }
        let of = |k: &str| e.world.countries.iter().find(|c| c.iso3 == k).unwrap().society.folk.median(0.0);
        println!("{year}: median age JPN {:.1}, POL {:.1}, NER {:.1}", of("JPN"), of("POL"), of("NER"));
        assert!(of("JPN") > of("POL") && of("POL") > of("NER") + 15.0);
    }
}

#[test]
fn a_bulge_grows_older_by_a_year_every_year() {
    let mut e = engine(data(), 2);
    let peak = |f: &Folk, from: usize| (from..from + 25).max_by(|a, b| (f.men[*a] + f.women[*a]).total_cmp(&(f.men[*b] + f.women[*b]))).unwrap();
    let before = peak(folk(&e, "POL"), 34);
    years(&mut e, 15, |_| {});
    let after = peak(folk(&e, "POL"), 49);
    println!("the largest Polish year of birth was {before} years back, fifteen years later {after}");
    assert!((before + 14..=before + 16).contains(&after));
    for c in e.world.countries.iter().filter(|c| c.alive()) {
        let (f, n) = (&c.society.folk, c.population());
        assert!((f.total() / n - 1.0).abs() < 0.02, "{}: {} against {n}", c.iso3, f.total());
    }
}

#[test]
fn long_lives_slow_down_by_themselves() {
    let mut e = engine(data(), 3);
    let mean = |e: &Engine| e.world.countries.iter().map(|c| c.society.ills.body.life * c.population()).sum::<f64>() / e.world.countries.iter().map(|c| c.population()).sum::<f64>();
    let start = mean(&e);
    years(&mut e, 40, |_| {});
    let top = e.world.countries.iter().filter(|c| c.population() > 1000.0).map(|c| (c.society.ills.body.life, c.iso3.clone())).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    println!("the world lives {start:.1} and after forty years {:.1} years; the longest {:.1} in {}", mean(&e), top.0, top.1);
    assert!((2.0..9.0).contains(&(mean(&e) - start)));
    assert!((84.0..93.0).contains(&top.0));
}

#[test]
fn births_follow_schools_and_contraception_and_money_moves_them_little() {
    let run = |seed: u64, name: &str, by: f64, k: &str| {
        let mut e = engine(data(), seed);
        let (c, i) = (id(k), data().policy(name).i());
        years(&mut e, 15, |w| { let x = w.country_mut(c); let was = x.policies[i]; if x.society.folk.start.get("test").is_none() { x.policies[i] = was + by; x.society.folk.start.insert("test".into(), 1.0); } });
        folk(&e, k).period
    };
    for seed in [4, 5, 6] {
        let calm = run(seed, "child_benefit", 0.0, "POL");
        let paid = run(seed, "child_benefit", 0.15, "POL");
        let (idle, school) = (run(seed, "spend_education", 0.0, "NER"), run(seed, "spend_education", 0.06, "NER"));
        println!("seed {seed}: Poland {calm:.3}, with higher benefits {paid:.3}; Niger {idle:.3}, with twice the money for schools {school:.3}");
        assert!((1.01..1.3).contains(&(paid / calm)), "{paid} {calm}");
        assert!(school < idle);
    }
}

#[test]
fn lost_work_puts_off_births_where_families_are_small_and_only_famine_where_they_are_large() {
    let run = |seed: u64, k: &str, idle: f64, starved: f64| {
        let mut e = engine(data(), seed);
        let c = id(k);
        let usual = e.world.country(c).econ.m.unemployment;
        years(&mut e, 1, |w| w.country_mut(c).econ.m.unemployment = usual);
        years(&mut e, 1, |w| { let x = w.country_mut(c); x.econ.m.unemployment = usual + idle; let n = x.population(); x.society.ills.body.starved = n * starved; });
        folk(&e, k).period
    };
    for seed in [4, 5, 6] {
        let [small, large] = ["POL", "NER"].map(|k| run(seed, k, 0.1, 0.0) / run(seed, k, 0.0, 0.0));
        let famine = run(seed, "NER", 0.0, 0.01) / run(seed, "NER", 0.0, 0.0);
        println!("seed {seed}: ten points of unemployment, births in Poland {small:.3}, in Niger {large:.3}; one in a hundred starved in a year, Niger {famine:.3}");
        assert!((0.9..0.98).contains(&small), "{small}");
        assert!((large - 1.0).abs() < (1.0 - small) / 3.0, "{large} beside {small}");
        assert!((0.82..0.93).contains(&famine), "{famine}");
    }
}

#[test]
fn soldiers_who_fall_are_mostly_men_and_empty_years_leave_fewer_recruits() {
    let mut e = engine(data(), 7);
    years(&mut e, 1, |_| {});
    let k = id("UKR");
    let men = |e: &Engine| folk(e, "UKR").aged(20, 45, 0.5);
    let bytes = e.save().unwrap();
    let mut calm = Engine::load(data(), vec![Box::new(SocietySystem)], Box::new(Idle), &bytes).unwrap();
    fed(&mut calm);
    calm.step_month(&[]);
    let before = men(&calm);
    let ranks = folk(&calm, "UKR").ranks();
    let c = e.world.country_mut(k);
    c.mourn(home_rules(&data()), 500_000.0);
    fed(&mut e);
    e.step_month(&[]);
    let after = men(&e);
    println!("half a million fallen: men {:.0} to {:.0} k, women {:.0} to {:.0} k, recruits {:.3} to {:.3}", before[0], after[0], before[1], after[1], ranks, folk(&e, "UKR").ranks());
    assert!(before[0] - after[0] > 5.0 * (before[1] - after[1]).abs() && folk(&e, "UKR").ranks() < ranks);
}

#[test]
fn an_old_save_receives_cohorts_and_a_new_one_keeps_them() {
    let mut e = engine(data(), 8);
    years(&mut e, 2, |_| {});
    let bytes = e.save().unwrap();
    let mut back = Engine::load(data(), vec![Box::new(SocietySystem)], Box::new(Idle), &bytes).unwrap();
    assert_eq!(back.world.country(id("POL")).society.folk.men, folk(&e, "POL").men);
    for c in &mut back.world.countries { c.society.folk = Folk::default(); c.society.ills.body.mix.clear(); }
    years(&mut back, 1, |_| {});
    let f = &back.world.country(id("POL")).society.folk;
    println!("a save without cohorts: life {:.1}, births per woman {:.2}, relatives abroad known for {}", back.world.country(id("POL")).society.ills.body.life, f.period, f.kin.len());
    assert!(f.ready() && !f.kin.is_empty() && (f.total() / back.world.country(id("POL")).population() - 1.0).abs() < 0.02);
}

#[test]
fn a_wider_door_brings_more_people_and_a_poor_harvest_moves_them_only_for_some_years() {
    for seed in [9, 10, 11] {
        let run = |k: &str, open: f64| {
            let mut e = engine(data(), seed);
            let (c, i) = (id(k), data().policy("immigration").i());
            years(&mut e, 2, |w| { let x = w.country_mut(c); if x.society.folk.start.get("test").is_none() { x.policies[i] = (x.policies[i] + open).min(1.0); x.society.folk.start.insert("test".into(), 1.0); } });
            let s = &e.world.country(c).society;
            (s.migration, s.folk.came)
        };
        for k in ["POL", "USA"] {
            let (shut, open) = (run(k, 0.0), run(k, 0.4));
            println!("seed {seed} {k}: net {:.0} to {:.0} k, arrivals {:.0} to {:.0} k", shut.0, open.0, shut.1, open.1);
            assert!(open.0 > shut.0 && open.1 > 1.2 * shut.1);
        }
    }
    let mut e = engine(data(), 12);
    let ner = id("NER");
    let mut path = vec![];
    for _ in 0..20 {
        years(&mut e, 1, |w| for r in w.country(ner).regions.iter().map(|r| r.id.i()).collect::<Vec<_>>() { if w.climate.effects.len() <= r { w.climate.effects.resize(r + 1, Default::default()); } w.climate.effects[r].crops = 0.7; });
        path.push(e.world.country(ner).society.refuge.left_y);
    }
    println!("leaving Niger a year after harvests fell by a third for good: {:.1} k in the third year, {:.1} k in the twentieth", path[2], path[19]);
    assert!(path[2] > 1.0 && path[19] < 0.2 * path[2]);
}
