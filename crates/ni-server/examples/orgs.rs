use ni_core::prelude::*;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let year = a.first().and_then(|x| x.parse().ok()).unwrap_or(2027);
    let years: u32 = a.get(1).and_then(|x| x.parse().ok()).unwrap_or(5);
    let d = std::sync::Arc::new(GameData::load_start(&GameData::locate(), year).unwrap());
    let mut e = ni_server::new_engine(d.clone(), 7, "pl");
    for _ in 0..years * 12 { e.step_month(&[]); }
    let w = &e.world;
    let mut n = std::collections::BTreeMap::new();
    for x in w.events.iter().filter(|x| d.text("pl", &format!("event.{}.title", x.key)).len() > 3) { *n.entry(x.key.as_str()).or_insert(0) += 1; }
    let ours = |k: &str| ["un_", "fund_", "bank_", "court_", "mission_", "atom_", "inspectors", "observers", "org_", "dues", "council", "trade_case", "war_mandated", "war_unlawful"].iter().any(|p| k.starts_with(p)) && !(k.starts_with("bank_") && k != "bank_loan");
    println!("{:?}", n.iter().filter(|x| ours(x.0)).collect::<Vec<_>>());
    for x in w.events.iter().filter(|x| ours(&x.key) && !matches!(x.key.as_str(), "fund_tranche" | "bank_loan" | "observers_clean" | "observers_barred" | "un_draft" | "un_draft_assembly")) {
        println!("{}-{:02} [{:.0}] {} | {}", x.date.year(), x.date.month(), x.importance, w.render(&d, "pl", &format!("event.{}.title", x.key), &x.args), w.render(&d, "pl", &format!("event.{}.body", x.key), &x.args));
    }
    let iso = |c: CountryId| w.country(c).iso3.as_str();
    let mut cold: Vec<(f64, &str)> = w.country_ids().map(|c| (w.orgs.isolated(c), iso(c))).filter(|x| x.0 > 0.15).collect();
    cold.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("isolation {:?}", cold.iter().map(|x| format!("{} {:.2}", x.1, x.0)).collect::<Vec<_>>());
    for r in &w.orgs.regimes { println!("sanctions {} {} since {} evaded by {:?}", iso(r.target), r.scope, r.since.year(), r.evaders.iter().map(|x| format!("{}{}", iso(x.country), if x.known.is_some() { "!" } else { "" })).collect::<Vec<_>>()); }
    for x in &w.orgs.dossiers { println!("case {} {:?} {:?} evidence {:.2}/{:.2} {:?}", iso(x.country), x.victim.map(iso), x.stage, x.evidence, x.limit, x.facts); }
    for p in &w.orgs.programmes { println!("programme {} {:?} {:.0} of {:.0} instalments {} slips {} {:?}", iso(p.country), p.phase, p.drawn, p.total, p.paid, p.strikes, p.conditions.iter().map(|c| format!("{}{}", c.key, if c.met { "+" } else { "-" })).collect::<Vec<_>>()); }
    let ctx = e.ctx();
    let t = std::time::Instant::now();
    let n: usize = w.country_ids().map(|c| ni_nations::orgs::candidates(w, &ctx, c).len()).sum();
    println!("ideas of countries: {n} in {:?}", t.elapsed());
    println!("treasury {:.0}; time {:?}", w.orgs.treasury, e.spent().iter().filter(|x| x.0.starts_with("nations") || x.0.starts_with("decisions")).collect::<Vec<_>>());
}
