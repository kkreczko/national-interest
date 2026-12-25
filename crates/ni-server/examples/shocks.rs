use ni_core::prelude::*;
use std::sync::Arc;

fn law(e: &mut Engine, data: &GameData, c: CountryId, ops: Vec<LawOp>) {
    let cause = e.world.cause(Some(c), "cause.law", args! {}, false);
    ni_core::laws::enact(&mut e.world, data, c, &ops, cause);
    let date = e.world.date;
    e.world.country_mut(c).politics.laws.push(Law { title: "trial".into(), ops, date, cause, previous: vec![], decree: true, repealed: false });
}
fn set(k: &str, v: f64) -> LawOp { LawOp::SetPolicy { policy: k.into(), value: v } }
fn row(e: &Engine, c: CountryId) -> [f64; 8] {
    let c = e.world.country(c);
    let (m, x) = (&c.econ.m, &c.econ.x);
    let y = m.gdp.max(1e-9);
    [x.gdp_real_months.iter().rev().take(3).sum::<f64>() / 3.0, m.cpi, m.unemployment * 100.0, m.fx, m.policy_rate * 100.0, x.final_year.iter().map(|v| v[2]).sum::<f64>() / y * 100.0, (m.revenue - m.spending) / y * 100.0, x.gdp_real_months.iter().rev().take(12).sum::<f64>()]
}
const PURSE: [&str; 11] = ["deposits", "household loans", "consumption", "imports", "exports", "inflation", "expected", "dollar share", "bank loans", "reserves", "real wage"];
fn purse(e: &Engine, c: CountryId) -> [f64; 11] {
    let c = e.world.country(c);
    let (m, x) = (&c.econ.m, &c.econ.x);
    let y = m.gdp.max(1e-9) / 100.0;
    let held: f64 = c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| c.econ.ledger.balance(g.acc)).sum();
    [held / y, x.hh_loans / y, x.final_year.iter().map(|v| v[0]).sum::<f64>() / y, m.imports / y, m.exports / y, m.inflation * 100.0, x.expected * 100.0, x.cur.dollar * 100.0, c.econ.loans / y, m.reserves * m.fx / y, m.wage / m.cpi * 100.0]
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let months: usize = args.get(1).map_or(36, |v| v.parse().expect("months"));
    let pick: Vec<String> = args.get(2).map(|v| v.split(',').map(String::from).collect()).unwrap_or_default();
    let data = Arc::new(GameData::load_start(&GameData::locate(), std::env::var("NI_START").ok().and_then(|v| v.parse().ok()).unwrap_or(2027)).expect("data"));
    let whole = std::env::var("NI_FULL").is_ok();
    let build = || if whole { ni_server::new_engine(data.clone(), 7, "pl") } else { Engine::new(data.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), 7, "pl") };
    let list = [("cit60", "USA"), ("cit60", "POL"), ("printing", "POL"), ("tariff_war", "USA"), ("tariff_war", "CHN"), ("leave_euro", "ITA"), ("dear_credit", "GBR"), ("dear_credit", "POL"), ("shadow_tax", "POL"), ("gift", "TUR"), ("gift", "POL")];
    let mut calm = build();
    let mut quiet: Vec<Vec<[f64; 8]>> = vec![];
    let mut purses: Vec<Vec<[f64; 11]>> = vec![];
    let who: Vec<CountryId> = list.iter().map(|x| data.find_country(x.1).expect("country")).collect();
    for _ in 0..months { calm.step_month(&[]); quiet.push(who.iter().map(|c| row(&calm, *c)).collect()); purses.push(who.iter().map(|c| purse(&calm, *c)).collect()); }
    for (n, (kind, iso)) in list.iter().enumerate() {
        if !pick.is_empty() && !pick.iter().any(|p| p == kind || p == iso) { continue; }
        let mut e = build();
        let c = who[n];
        match *kind {
            "cit60" => law(&mut e, &data, c, vec![set("corporate_tax", 0.6)]),
            "printing" => { e.world.country_mut(c).politics.capital = 100.0; if let Err(x) = e.execute(Command::new(c, Source::Editor, "economy.print_money", json!({"amount": 0.1}))) { println!("printing: {x}"); } }
            "tariff_war" => { let foe = if *iso == "USA" { "CHN" } else { "USA" }; let (a, b) = (c, data.find_country(foe).expect("country")); for (x, y) in [(a, b), (b, a)] { let to = e.world.country(y).iso3.clone(); law(&mut e, &data, x, vec![LawOp::Tariff { country: Some(to), good: None, rate: 0.6 }]); } }
            "leave_euro" => { e.world.country_mut(c).politics.capital = 100.0; e.world.country_mut(c).controller = Controller::Player { player: 0 }; if let Err(x) = e.execute(Command::new(c, Source::Editor, "economy.currency_regime", json!({"regime": "float"}))) { println!("exit: {x}"); } e.world.country_mut(c).controller = Controller::Algorithm; }
            "shadow_tax" => law(&mut e, &data, c, vec![set("income_tax_low", 0.0), set("income_tax_mid", 0.0), set("income_tax_high", 0.0), set("social_contributions", 0.0)]),
            "gift" => {
                let y = e.world.country(c).econ.m.gdp;
                let c = e.world.country_mut(c);
                let heads: f64 = c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| g.size).sum();
                let (regions, l) = (&c.regions, &mut c.econ.ledger);
                for g in regions.iter().flat_map(|r| r.groups.iter()) { l.issue(g.acc, 0.4 * y * g.size / heads, Flow::Other); }
            }
            _ => {}
        }
        println!("== {kind} {iso}: gap to the calm run (GDP %, prices %, unemployment pp, exchange rate %, policy rate pp, investment pp of GDP, budget balance pp)");
        for m in 0..months {
            if *kind == "dear_credit" { let x = &mut e.world.country_mut(c).econ.x.cur; if m < 18 { x.forced = Some(quiet[0][n][4] / 100.0 + 0.05); x.forced_left = 2; } else { x.forced = None; } }
            e.step_month(&[]);
            if m % 3 == 2 {
                let (a, b) = (quiet[m][n], row(&e, c));
                println!("  month {:2}: {:+6.2} {:+6.2} {:+5.2} {:+6.1} {:+5.2} {:+5.2} {:+5.2} | shadow economy {:.1}%", m + 1, (b[0] / a[0] - 1.0) * 100.0, (b[1] / a[1] - 1.0) * 100.0, b[2] - a[2], (b[3] / a[3] - 1.0) * 100.0, b[4] - a[4], b[5] - a[5], b[6] - a[6], e.world.country(c).econ.m.shadow_share * 100.0);
                if *kind == "gift" { let (a, b) = (purse(&e, c), purses[m][n]); println!("      with the gift / without: {}", PURSE.iter().zip(a.iter().zip(&b)).map(|(k, (x, y))| format!("{k} {x:.1}/{y:.1}")).collect::<Vec<_>>().join(", ")); }
            }
        }
    }
}
