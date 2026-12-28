use ni_core::prelude::*;

pub type Why = Vec<(&'static str, f64)>;

pub fn policy(c: &Country, d: &GameData, k: &str) -> f64 { c.policy(d.policy(k)) }
pub fn pay(c: &Country, d: &GameData) -> f64 { let f = c.econ.x.funding; policy(c, d, "public_wages") * if f > 0.0 { f.min(1.0) } else { 1.0 } }
pub fn paybill(c: &Country, d: &GameData) -> f64 { (policy(c, d, "spend_administration") + policy(c, d, "spend_police")) * c.econ.m.gdp / 12.0 * pay(c, d) }
pub fn risk(c: &Country, d: &GameData, r: &BureauRules) -> f64 { (r.risk[0] + r.risk[1] * policy(c, d, "anticorruption")) * (r.risk[2] + r.risk[3] * policy(c, d, "judicial_independence")) }
pub fn tone(w: &World, c: CountryId) -> f64 { (1.0 + w.interest.lands.get(c.i()).map_or(0.0, |l| l.kickback) / 0.01).ln() }

fn now(w: &World, d: &GameData, c: CountryId, r: &BureauRules) -> [(&'static str, f64); 12] {
    let co = w.country(c);
    let b = &co.bureaus;
    [("pay", pay(co, d).max(0.05)), ("press", policy(co, d, "press_freedom")), ("courts", policy(co, d, "judicial_independence")), ("risk", risk(co, d, r)), ("merit", d.find_policy("merit_service").map_or(0.0, |p| co.policy(p))), ("tone", tone(w, c)), ("digital", co.politics.delivery.digital),
        ("offers", b.offered / paybill(co, d).max(1e-9)), ("contracts", b.contracts), ("open", policy(co, d, "open_tenders")), ("graft", b.overprice(r)), ("arms", arms(co, d))]
}

pub fn arms(c: &Country, d: &GameData) -> f64 { c.econ.x.army.bought(&c.econ.price, d.good("public_admin").i()) * 12.0 / c.econ.m.gdp.max(1e-9) }

pub fn levers(w: &World, d: &GameData, c: CountryId, k: usize) -> Why {
    let r = bureau_rules(d);
    let co = w.country(c);
    let b = &co.bureaus;
    if b.months < r.settle { return vec![]; }
    let v = now(w, d, c, r);
    let at = |k: &str| v.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
    let more = |k: &str| at(k) - b.at(k);
    let grown = |k: &str, base: f64| ((at(k) + base) / (b.at(k) + base).max(1e-9)).max(1e-6).ln();
    let mut out: Why = vec![
        ("pay", r.pay * grown("pay", 0.0)), ("press", r.press * more("press")), ("courts", r.courts * more("courts") * if k == COURTS { 1.5 } else { 1.0 }), ("caught", r.caught * (grown("risk", 0.0) + b.bite)),
        ("merit", r.merit * more("merit")), ("tone", -r.tone * more("tone")), ("law", -r.law * co.institutions.effect("corruption")),
    ];
    if matches!(k, TAX | CUSTOMS | REGIONS) { out.push(("digital", r.digital * more("digital"))); }
    if matches!(k, POLICE | CUSTOMS | COURTS) { out.push(("offers", -r.offers * grown("offers", r.offers_base))); }
    if k == TENDERS { out.push(("open", r.open * more("open"))); out.push(("contracts", -r.contracts * grown("contracts", r.contracts_base))); }
    let swap = if k < 6 { b.desks[k].swap } else { b.desks[MINISTRIES].swap };
    if swap > 0.0 { out.push(("patronage", -r.patronage * swap * (1.0 - at("merit")))); }
    if b.desks[k].inquiry.is_some_and(|x| x > w.date) { out.push(("inquiry", r.inquiry[0])); }
    out
}
pub fn aim(w: &World, d: &GameData, c: CountryId, k: usize) -> f64 { logistic(logit(w.country(c).bureaus.desks[k].custom) + levers(w, d, c, k).iter().map(|x| x.1).sum::<f64>()) }

pub fn month(w: &mut World, d: &GameData, c: CountryId) {
    let r = bureau_rules(d);
    let co = w.country_mut(c);
    let year = co.econ.m.gdp.max(1e-9);
    let arms = arms(co, d);
    let signed: f64 = co.econ.x.army.signed.iter().zip(&co.econ.price).map(|(n, p)| n * p).sum();
    let built = (co.econ.x.program_goods.iter().sum::<f64>() + signed) * 12.0 / year;
    let b = &mut co.bureaus;
    let open = policy_open(d, &co.policies);
    b.contracts += (built * (1.0 - open) - b.contracts) / if b.months < r.settle { (b.months + 1) as f64 } else { 12.0 };
    b.months += 1;
    b.bite -= b.bite / r.memory;
    if b.months == r.settle { let v = now(w, d, c, r); w.country_mut(c).bureaus.start.extend(v.into_iter().map(|(k, x)| (k.to_string(), x))); }
    let aims: [f64; 7] = std::array::from_fn(|k| aim(w, d, c, k));
    let co = w.country_mut(c);
    let b = &mut co.bureaus;
    if b.months > r.settle {
        for (k, x) in b.desks.iter_mut().enumerate() {
            x.honest += (aims[k] - x.honest) / r.pace;
            x.custom += (r.keep * x.root + (1.0 - r.keep) * x.honest - x.custom) / r.custom;
        }
    }
    b.clean = b.mean(r);
    let over = b.overprice(r);
    for (k, x) in b.desks.iter_mut().enumerate() { x.taken = if k == TENDERS { over * r.procurement } else { r.petty * r.affair_weight[k] * (1.0 - x.honest).powi(2) }; }
    b.graft = b.desks.iter().map(|x| x.taken).sum();
    let cases = &co.society.prisons;
    let late = if cases.ready && cases.at("backlog") > 0.0 { (cases.backlog() / cases.at("backlog")).max(0.01).ln().clamp(-1.5, 1.5) } else { 0.0 };
    b.fair = logistic(logit(b.fair0) + r.fair[0] * (logit(b.desks[COURTS].honest) - logit(b.desks[COURTS].root)) + r.fair[2] * -late + if b.months > r.settle { r.fair[1] * (co.policies[d.policy("judicial_independence").i()] - b.at("courts")) } else { 0.0 });
    b.trend.push((b.clean as f32, b.able as f32));
    let extra = b.trend.len().saturating_sub(24);
    b.trend.drain(..extra);
    let bought = (r.procurement + if b.start.contains_key("arms") { arms - b.at("arms") } else { 0.0 }).max(0.0);
    let more = if b.months > r.settle { (over - b.at("graft")) * bought * year / 12.0 } else { 0.0 };
    let honest = b.honest(TENDERS);
    co.econ.x.tax_wage = honest;
    overpay(co, more);
}
fn policy_open(d: &GameData, p: &[f64]) -> f64 { p[d.policy("open_tenders").i()] }
fn overpay(co: &mut Country, more: f64) {
    if !more.is_finite() || more.abs() < 1e-9 { return; }
    let k = GroupKind::Entrepreneurs.i();
    let gov = co.econ.gov;
    let total: f64 = co.regions.iter().map(|r| r.groups[k].size).sum::<f64>().max(1e-9);
    let mut sum = 0.0;
    for r in &mut co.regions {
        let v = more * r.groups[k].size / total;
        let acc = r.groups[k].acc;
        if v > 0.0 { let q = co.econ.ledger.pay(gov, acc, v, Flow::Bribe); r.econ.other_income[k] += q; sum -= q; } else { sum += co.econ.ledger.pay(acc, gov, -v, Flow::Other); }
    }
    co.econ.x.enter("graft", sum, if more > 0.0 { Flow::Bribe } else { Flow::Other });
}
pub fn newborn(c: &mut Country) { let b = &mut c.bureaus; b.staffed = false; b.able0 = b.able; b.collect = 0.0; b.start.retain(|k, _| !k.starts_with("posts_")); b.affairs.clear(); b.told.clear(); for x in &mut b.desks { x.trail = 0.0; x.hit = None; x.inquiry = None; } }
