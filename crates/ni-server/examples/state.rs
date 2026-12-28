use ni_core::prelude::*;
use ni_server::{new_engine, programme::enact};
use std::sync::Arc;

const TREAT: [&str; 8] = ["POL", "BRA", "NGA", "ZAF", "GEO", "IND", "ITA", "KEN"];

fn show(e: &Engine, arm: &str, seed: u64, iso: &str) {
    let c = e.world.country(e.data.find_country(iso).unwrap());
    let (m, x) = (&c.econ.m, &c.econ.x);
    let list: Vec<(&str, f64)> = vec![
        ("tax", m.revenue / m.gdp), ("effort", x.tax_effort), ("capacity", c.politics.delivery.capacity), ("stolen", c.politics.delivery.stolen / m.gdp), ("gdp_real", m.gdp_real), ("inflation", m.inflation), ("trust", c.society.trust),
        ("crime", c.society.crime), ("approval", c.politics.approval), ("stability", c.politics.stability), ("legitimacy", c.politics.legitimacy), ("scandal", c.services.pressure.scandal), ("bribes", x.shadow.bribes * 12.0 / m.gdp), ("loan", m.loan_rate), ("shadow", m.shadow_share),
        ("kickback", c.bureaus.honest(TENDERS)), ("wages", c.policy(e.data.policy("public_wages"))), ("press", c.policy(e.data.policy("press_freedom"))), ("courts", c.policy(e.data.policy("judicial_independence"))), ("unemployment", m.unemployment), ("debt", m.debt / m.gdp), ("balance", (m.revenue - m.spending) / m.gdp),
    ];
    let b = &c.bureaus;
    let ends = |k: &str| b.affairs.iter().filter(|a| a.end == k).count() as f64;
    let desks = DESKS.iter().zip(&b.desks).map(|(k, x)| (*k, x.honest));
    let more = [("clean", b.clean), ("able", b.able), ("fair", b.fair), ("graft", b.graft), ("bite", b.bite), ("contracts", b.contracts), ("affairs", b.affairs.len() as f64), ("convicted", ends("convicted")), ("acquitted", ends("acquitted")), ("dropped", ends("dropped")), ("buried", ends("buried")), ("corruption_issue", c.society.issues.iter().find(|x| x.0 == "corruption").map_or(0.0, |x| x.1))];
    let six = |f: &dyn Fn(&Desk) -> f64| b.desks[..6].iter().map(|x| f(x)).sum::<f64>() / 6.0;
    let staff = [("staff", b.desks.iter().map(|x| x.staff).sum::<f64>()), ("empty", six(&|x| 1.0 - x.staff / x.posts.max(1e-9))), ("green", six(&|x| x.green)), ("talent", six(&|x| x.talent)), ("swap", six(&|x| x.swap)), ("strain", b.strain), ("strikes", b.strikes as f64), ("collect", b.collect), ("work_tax", b.desks[TAX].work), ("work_police", b.desks[POLICE].work), ("work_regions", b.desks[REGIONS].work), ("public_pay", b.pay)];
    let list = list.into_iter().chain(more).chain(staff).chain(desks);
    for (k, v) in list { println!("{arm},{seed},{},{},{iso},{k},{v:.6}", e.world.date.year(), e.world.date.month()); }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (arm, seed, years, start) = (a.first().map_or("none", |x| x.as_str()), a.get(1).and_then(|x| x.parse().ok()).unwrap_or(1u64), a.get(2).and_then(|x| x.parse().ok()).unwrap_or(1), a.get(3).and_then(|x| x.parse().ok()).unwrap_or(2027));
    let watch: Vec<String> = a.get(4).map_or(TREAT.iter().map(|x| x.to_string()).collect(), |x| x.split(',').map(String::from).collect());
    let mut e = new_engine(Arc::new(GameData::load_start(&GameData::locate(), start).unwrap()), seed, "en");
    for _ in 0..3 { e.step_month(&[]); }
    let ids: Vec<CountryId> = TREAT.iter().map(|x| e.data.find_country(x).unwrap()).collect();
    let policy = |k: &str| e.data.policy(k).i();
    let merit = policy("merit_service");
    let (pay, press, courts, open, chase) = (policy("public_wages"), policy("press_freedom"), policy("judicial_independence"), policy("open_tenders"), policy("anticorruption"));
    let before: Vec<Vec<f64>> = ids.iter().map(|c| e.world.country(*c).policies.clone()).collect();
    if arm == "placebo" { for c in &ids { if let Err(x) = enact(&mut e, *c, "Declare a new national holiday.") { eprintln!("{x}"); } } }
    if let "purge" | "purge_loyal" | "reform" = arm {
        let ground = if arm != "purge_loyal" { "integrity" } else { "loyalty" };
        for c in &ids { e.world.country_mut(*c).politics.capital = 100.0; if let Err(x) = e.execute(Command::new(*c, Source::Player, "state.purge", json!({"body": "all", "share": if arm == "reform" { 0.6 } else { 0.3 }, "ground": ground}))) { eprintln!("{x}"); } }
    }
    if arm == "freeze" { for c in &ids { if let Err(x) = e.execute(Command::new(*c, Source::Player, "state.freeze_pay", json!({"months": 48}))) { eprintln!("{x}"); } } }
    let clock = std::time::Instant::now();
    for m in 0..years * 12 {
        for (c, was) in ids.iter().zip(&before) {
            let p = &mut e.world.country_mut(*c).policies;
            match arm {
                "pay" => p[pay] = was[pay] * 2.0 / 3.0,
                "silence" => { p[press] = 0.1; p[courts] = 0.1; }
                "reform" => { p[pay] = was[pay] * 1.5; p[merit] = 0.9; p[open] = 0.95; p[chase] = 0.95; p[courts] = was[courts].max(0.7); }
                "merit" => p[merit] = 0.95,
                "patronage" => p[merit] = 0.05,
                "open" => p[open] = 0.95,
                "closed" => p[open] = 0.05,
                "chase" => p[chase] = 0.9,
                "free" => { p[press] = 0.95; p[courts] = 0.95; }
                _ => {}
            }
        }
        e.step_month(&[]);
        if m % 12 == 11 { for iso in &watch { show(&e, arm, seed, iso); } }
    }
    if arm == "none" { let all: Vec<String> = e.world.countries.iter().filter(|c| c.alive()).map(|c| format!("{} {:.4} {:.4} {:.4} {:.4} {}", c.iso3, c.bureaus.clean0, c.bureaus.clean, c.bureaus.able0, c.bureaus.able, c.bureaus.affairs.len())).collect(); eprintln!("{}", all.join("\n")); }
    eprintln!("{arm} {seed}: {:.0} s", clock.elapsed().as_secs_f64());
}
