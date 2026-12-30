use ni_core::prelude::*;
use ni_economy::Economy;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "pl").save().unwrap()) }
fn engine() -> Engine { Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), start()).unwrap() }
fn calm() -> &'static Engine { static C: OnceLock<Engine> = OnceLock::new(); C.get_or_init(|| { let mut e = engine(); months(&mut e, 12); e }) }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn enact(e: &mut Engine, who: &str, op: LawOp) { let cause = e.world.cause(Some(id(who)), "cause.law", args! {}, false); ni_core::laws::enact(&mut e.world, &data(), id(who), &[op], cause); }
fn econ<'a>(e: &'a Engine, k: &str) -> &'a Econ { &e.world.country(id(k)).econ }
fn made(e: &Engine, k: &str, i: &str) -> f64 { econ(e, k).x.output[data().industry(i).i()] }
fn good(k: &str) -> usize { data().good(k).i() }
fn ban(subject: &str) -> LawOp { LawOp::Ban { subject: subject.into(), label: String::new(), on: true, penalty: Default::default(), enforcement: 0.6, months: 0 } }

#[test]
fn every_state_burns_what_its_sectors_use() {
    let e = calm();
    let burnt = |k: &str| econ(e, k).x.burn;
    let all: f64 = e.world.countries.iter().map(|c| c.econ.x.burn.iter().sum::<f64>()).sum::<f64>() / 1000.0;
    println!("world {all:.1} Gt, Poland {:?}, Norway {:?}", burnt("POL"), burnt("NOR"));
    assert!((34.0..43.0).contains(&all));
    assert!(burnt("POL")[0] > 10.0 * burnt("NOR")[0]);
    for c in &e.world.countries { assert!(c.econ.x.burn.iter().all(|v| v.is_finite() && *v >= 0.0), "{}", c.iso3); }
}

#[test]
fn support_turns_the_fleet_and_costs_money() {
    let (a, mut b) = (calm(), engine());
    enact(&mut b, "POL", LawOp::SetPolicy { policy: "support_electric_cars".into(), value: 0.4 });
    months(&mut b, 12);
    let (x, y) = (econ(a, "POL").x.fleet, econ(&b, "POL").x.fleet);
    println!("share of sales {:.3} -> {:.3}, paid {:.1}", x.share, y.share, y.paid[0]);
    assert!(y.goal > x.goal && y.share > x.share && y.paid[0] > 0.0 && x.paid[0] == 0.0);
}

#[test]
fn plants_without_coal_stand_still() {
    let (a, mut b) = (calm(), engine());
    let mut usual = engine();
    enact(&mut b, "POL", ban("coal"));
    let price = |e: &Engine| econ(e, "POL").price[good("electricity")];
    let dear: Vec<f64> = (0..12).map(|_| { months(&mut b, 1); months(&mut usual, 1); price(&b) / price(&usual) }).collect();
    let coal = made(&b, "POL", "power_coal") / made(a, "POL", "power_coal");
    let gas = made(&b, "POL", "power_gas") / made(a, "POL", "power_gas");
    println!("coal power {coal:.2}, gas power {gas:.2}, price of power by month {dear:.2?}");
    assert!(coal < 0.5 && gas > 1.05 && dear.iter().any(|v| *v > 1.1));
}

#[test]
fn missing_power_is_dear_and_stops_factories() {
    let (a, mut b) = (calm(), engine());
    let plants: Vec<IndustryId> = ["power_coal", "power_gas", "power_nuclear", "power_renewable"].iter().map(|k| data().industry(k)).collect();
    for p in b.world.country_mut(id("JPN")).econ.plants.iter_mut().filter(|p| plants.contains(&p.industry)) { p.capacity *= 0.5; }
    let g = good("electricity");
    let mut lit = 1.0f64;
    for _ in 0..12 { months(&mut b, 1); lit = lit.min(econ(&b, "JPN").x.fill[g]); }
    let price = econ(&b, "JPN").price[g] / econ(a, "JPN").price[g];
    let steel = made(&b, "JPN", "steelmaking") / made(a, "JPN", "steelmaking");
    println!("least filled {lit:.2}, price {price:.2}, steel {steel:.2}");
    assert!(lit < 0.9 && price > 1.5 && steel < 0.95);
    assert!(b.world.events.iter().any(|x| x.key == "blackout" && x.countries.contains(&id("JPN"))));
}

#[test]
fn a_state_that_loses_plants_gets_its_power_back() {
    let plants: Vec<IndustryId> = ["power_coal", "power_gas", "power_nuclear", "power_renewable"].iter().map(|k| data().industry(k)).collect();
    for who in ["JPN", "EGY", "PAK"] {
        let mut b = engine();
        for p in b.world.country_mut(id(who)).econ.plants.iter_mut().filter(|p| plants.contains(&p.industry)) { p.capacity *= 0.7 * p.utilization; }
        let mut gap = vec![];
        for _ in 0..36 { months(&mut b, 1); gap.push(econ(&b, who).x.short[good("electricity")].max(0.0)); }
        let worst = gap.iter().copied().fold(0.0, f64::max);
        println!("{who}: missing {gap:.3?}");
        assert!(worst > 0.05 && gap[35] < 0.5 * worst, "{who}: {gap:?}");
    }
}

fn rivers(e: &mut Engine, who: &str, level: f32) {
    let all = e.world.region_loc.len();
    e.world.climate.effects.resize(all, Default::default());
    let own: Vec<usize> = e.world.country(id(who)).regions.iter().map(|r| r.id.i()).collect();
    for i in own { e.world.climate.effects[i].hydro = level; }
}
fn gas(e: &Engine, who: &str) -> [f64; 3] {
    let i = data().industry("power_gas");
    let own = econ(e, who).plants.iter().filter(|p| p.industry == i);
    own.fold([0.0; 3], |a, p| [a[0] + p.capacity, a[1] + p.capacity * p.utilization, a[2] + p.workers])
}

#[test]
fn a_plant_idle_for_a_year_answers_within_the_week() {
    let i = data().industry("power_gas").i();
    let mut seen = vec![];
    for who in ["VEN", "BRA", "COL"] {
        let mut e = engine();
        rivers(&mut e, who, 1.35);
        months(&mut e, 12);
        let idle = gas(&e, who);
        let (x, stat) = (&econ(&e, who).x, ni_economy::stat::Stat::new(&data()));
        let (book, people) = (x.ind_avg[i], idle[2] / x.labor_force);
        let wages = book.wages * 12.0 / econ(&e, who).m.gdp;
        rivers(&mut e, who, 0.55);
        let weeks: Vec<f64> = (0..8).map(|n| { if n % 4 == 0 { while !e.at_rest() { e.step(&[]); } e.step(&[]); } e.step(&[]); gas(&e, who)[1] }).collect();
        let most = weeks.iter().copied().fold(0.0, f64::max);
        println!("{who}: capacity {:.1}, idle {:.1} with {:.2} thousand people ({:.4}% of the labour force, wages {:.4}% of output a year, sales {:.4}%), called, by week {weeks:.1?}", idle[0], idle[1], idle[2], 100.0 * people, 100.0 * wages, 100.0 * book.revenue * 12.0 / econ(&e, who).m.gdp);
        seen.push((who, idle[1], weeks[0], most, wages));
    }
    for (who, idle, first, most, wages) in seen { assert!(wages > 0.0, "{who}: the crew of an idle plant is not paid"); assert!(most > 1.2 * idle && first > 0.9 * most, "{who}: idle {idle:.2}, first week {first:.2}, most {most:.2}"); }
}

#[test]
fn a_drought_after_a_wet_year_finds_the_reserve_manned() {
    let mut seen = vec![];
    for who in ["VEN", "BRA", "COL"] {
        let mut e = engine();
        rivers(&mut e, who, 1.35);
        months(&mut e, 12);
        rivers(&mut e, who, 0.6);
        let gap: Vec<f64> = (0..12).map(|_| { months(&mut e, 1); econ(&e, who).x.short[good("electricity")].max(0.0) }).collect();
        println!("{who}: missing by month {gap:.3?}, gas {:.1?}", gas(&e, who));
        seen.push((who, gap));
    }
    for (who, gap) in seen { assert!(gap.iter().all(|v| *v < 0.03), "{who}: {gap:?}"); }
}

fn stoves(e: &Engine, who: &str) -> [f64; 2] {
    let (d, c, coal) = (data(), e.world.country(id(who)), good("coal"));
    let st = ni_economy::stat::Stat::new(&d);
    let rules = ni_economy::week::Rules::new(&st, &d, c, e.world.date);
    let home = ni_economy::fleet::les(&st, &rules, c).0[coal] * c.econ.x.homes.tilt.get(coal).copied().unwrap_or(1.0);
    [home, c.econ.x.dem[coal] - home]
}

#[test]
fn a_policed_ban_empties_the_stoves_and_nobody_else_burns_less() {
    let grip = |e: &Engine| { let d = data(); let c = e.world.country(id("POL")); ni_economy::laws::read(&ni_economy::stat::Stat::new(&d), &d, c, e.world.date).policed };
    let pace: f64 = serde_json::from_str::<Value>(&std::fs::read_to_string(GameData::locate().join("economy/fleet.json")).unwrap()).unwrap()["ban"]["sweep"].as_f64().unwrap();
    let mut seen = vec![];
    for seed in [2u64, 3] {
        let world = |strict: Option<f64>| {
            let mut e = Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), seed, "en");
            if let Some(enforcement) = strict { enact(&mut e, "POL", LawOp::Ban { subject: "coal_heating".into(), label: String::new(), on: true, penalty: Penalty::Prison, enforcement, months: 0 }); }
            months(&mut e, 8);
            (stoves(&e, "POL"), grip(&e))
        };
        let ((free, _), (ban, held), (loose, slack)) = (world(None), world(Some(0.9)), world(Some(0.0)));
        let cut = [ban, loose].map(|v| [v[0] / free[0] - 1.0, v[1] / free[1] - 1.0]);
        println!("seed {seed} grip {held:.3} homes {:+.4} others {:+.4} all {:+.4} | nobody checks: grip {slack:.3} homes {:+.4}", cut[0][0], cut[0][1], ban.iter().sum::<f64>() / free.iter().sum::<f64>() - 1.0, cut[1][0]);
        seen.push((cut, held));
    }
    for (cut, held) in seen {
        assert!(cut[0][0] < -0.5 * (1.0 - (-pace * held * 8.0 / 12.0).exp()));
        assert!(cut[0][1] > -0.02);
        assert!(cut[1][0] > 0.5 * cut[0][0]);
    }
}

#[test]
fn a_state_that_loses_its_plants_orders_the_missing_power_abroad() {
    let (lit, kind) = (good("electricity"), data().industry("power_renewable"));
    for who in ["VAT", "LUX"] {
        let mut e = engine();
        months(&mut e, 3);
        let before = econ(&e, who).x.order[lit];
        for p in e.world.country_mut(id(who)).econ.plants.iter_mut().filter(|p| p.industry == kind) { p.capacity *= 0.4; }
        months(&mut e, 3);
        let (x, stat) = (&econ(&e, who).x, ni_economy::stat::Stat::new(&data()));
        println!("{who}: orders {before:.5} to {:.5}, missing {:.4}", x.order[lit], x.short[lit]);
        assert!(x.order[lit] > 2.0 * before && x.short[lit] < 0.02);
    }
}

#[test]
fn saved_energy_is_paid_once_and_not_gained_twice() {
    let rules = data().extra("economy/fleet.json").unwrap()["thrift"].clone();
    let paid = rules["payback"].as_f64().unwrap() / rules["life"].as_f64().unwrap();
    let mut e = engine();
    months(&mut e, 24);
    for who in ["DEU", "USA", "POL", "IND"] {
        let v = &econ(&e, who).x.fleet;
        let (saved, held) = (1.0 - v.frugal, v.held[0]);
        println!("{who} saved {saved:.4}, paid {paid:.3} of it, out of productivity {held:.5}");
        assert!(saved > 0.0 && held > 0.0 && held < saved, "{who}");
        let (x, stat) = (&econ(&e, who).x, ni_economy::stat::Stat::new(&data()));
        let (steel, gear) = (data().industry("steelmaking").i(), good("machinery"));
        let part = |r: &[(usize, f64)], g: usize| r.iter().filter(|e| e.0 == g).map(|e| e.1).sum::<f64>();
        let before = stat.recipe(&data(), steel, &x.intensity, x.gasless);
        let mut after = before.clone();
        ni_economy::fleet::mend(&stat, &data(), x, steel, &mut after);
        let fuel: f64 = before.iter().filter(|e| stat.energy[e.0]).map(|e| e.1).sum();
        let bought = part(&after, gear) - part(&before, gear);
        assert!((bought - paid * saved * fuel).abs() < 1e-9 && bought > 0.0, "{who}: {bought} against {}", paid * saved * fuel);
    }
}
