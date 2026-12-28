use crate::{firms::Out, stat::*, state::Quiet};
use ni_core::prelude::*;

pub const COINS: [(&str, &str, f64, f64, f64, f64); 5] = [("Veridium", "VRD", 0.55, 0.2, 0.9, 62000.0), ("Etheron", "ETR", 0.25, 0.25, 0.1, 2400.0), ("Obol", "OBL", 0.09, 0.95, 0.5, 140.0), ("Stalwart Dollar", "SWD", 0.08, 0.15, 0.0, 1.0), ("Lunaro", "LNR", 0.03, 0.4, 0.2, 0.35)];
const MARKET: f64 = 0.022;
const BORN: [i32; 5] = [2009, 2015, 2014, 2015, 2014];
fn market(date: Date) -> f64 { let y = f64::from(date.0) / 12.0; if y >= 2027.0 { MARKET } else { MARKET / (1.0 + (-0.9 * (y - 2018.5)).exp()) } }
fn mint(k: usize, world: f64, date: Date) -> Crypto {
    let (name, code, share, privacy, pow, price) = COINS[k];
    let supply = world * MARKET * share / price;
    let price = if code == "SWD" { price } else { price * market(date) / MARKET };
    let supply = if code == "SWD" { supply * market(date) / MARKET } else { supply };
    Crypto { name: name.into(), code: code.into(), price, supply, trust: if code == "LNR" { 0.45 } else { 0.8 }, mining: 0.0, holdings: vec![], history: vec![price as f32], privacy, proof_of_work: pow, appeal: share, price0: price, held: 0.0, base: [0.0; 2] }
}

const GANG_A: [&str; 16] = ["Black", "Iron", "Ghost", "Red", "Harbour", "Silent", "Golden", "Night", "Broken", "Salt", "Copper", "White", "Seventh", "Stone", "Velvet", "Northern"];
const GANG_B: [&str; 14] = ["Circle", "Brotherhood", "Syndicate", "Cartel", "Hand", "Clan", "Wolves", "Company", "Ring", "Table", "Vipers", "Union", "Lanterns", "Dockers"];

pub fn init(st: &Stat, w: &mut World, ctx: &Ctx) {
    let world: f64 = w.countries.iter().map(|c| c.econ.m.gdp).sum();
    for k in 0..COINS.len() { if BORN[k] <= w.date.year() { let c = mint(k, world, w.date); w.crypto.push(c); } }
    let mut rng = ctx.rng("economy.shadow", 0);
    let mut hosts: Vec<(f64, FirmId)> = w.countries.iter().filter(|c| c.policies[st.p.crypto_policy] > 0.5).flat_map(|c| c.firms.iter().filter(|f| f.industry.i() == st.id.i_finance && f.ownership != Ownership::State).map(|f| (f.workers, f.id))).collect();
    hosts.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for k in 0..4 { if let Some((_, f)) = hosts.get(3 + k * 5) { for c in &mut w.crypto { let q = c.supply * 0.02 / (k as f64 + 1.0); c.holdings.push((EntityRef::Firm(*f), q)); } } }
    for (iso, share) in [("SLV", 0.0004), ("USA", 0.008), ("CHN", 0.006), ("PRK", 0.0015), ("GBR", 0.002), ("RUS", 0.001), ("IRN", 0.0005), ("ARE", 0.001), ("UKR", 0.0008), ("BTN", 0.0004)] { if w.date.year() >= 2020 && let Some(c) = ctx.data.find_country(iso) { let q = w.crypto[0].supply * share; w.crypto[0].holdings.push((EntityRef::Country(c), q)); } }
    let mut order: Vec<(f64, usize)> = w.countries.iter().enumerate().map(|(i, c)| { let x = &c.econ.x; let out: f64 = (0..st.ni).filter(|i| st.sec[*i] == Sec::Illegal).map(|i| x.output[i]).sum(); ((out * WEEKS_PER_YEAR).sqrt() * (0.3 + x.shadow.organized), i) }).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut used: Vec<String> = vec![];
    let top = order.first().map_or(1.0, |o| o.0);
    for (score, i) in order.into_iter().take(75) {
        let n = if score > 0.5 * top { 3 } else if score > 0.2 * top { 2 } else { 1 };
        for k in 0..n {
            let id = GangId(w.gangs.len() as u16);
            let polish = w.countries[i].iso3 == "POL";
            let name = (0..60).map(|r| if polish { format!("#gang.pol.{}", rng.below(8)) } else { let s = format!("{} {}", GANG_A[1 + rng.below(15)], GANG_B[rng.below(14)]); if r < 40 { s } else { format!("{s} {}", r - 38) } }).find(|s| !used.contains(s)).unwrap_or_else(|| format!("Syndicate {}", id.0));
            used.push(name.clone());
            let c = &mut w.countries[i];
            let acc = c.econ.ledger.open(AccKind::Gang, false);
            let mut goods: Vec<(f64, usize)> = (0..st.ng).filter(|g| st.illegal[*g]).map(|g| (c.econ.x.dem_ex[g] + c.econ.x.dem[g] * (1.0 + c.econ.x.shadow.markup[g]) * rng.range(0.5, 1.5), g)).collect();
            goods.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut presence = vec![(c.id, 0.6 / (k as f64 + 1.0))];
            let main = goods[0].1;
            let mut abroad: Vec<(f32, CountryId)> = w.trade.shares.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(j, s)| s[main].iter().find(|v| v.0.i() == i).map(|v| (v.1, CountryId(j as u16)))).collect();
            abroad.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            presence.extend(abroad.into_iter().take(3 + n - k).map(|v| (v.1, (v.0 as f64 * 0.8).min(0.5))));
            w.gangs.push(Gang { id, name, home: CountryId(i as u16), acc, power: (score / top).clamp(0.05, 1.0) * 0.8 / (k as f64 * 0.5 + 1.0), heat: 0.2, goods: goods.into_iter().take(1 + n).map(|g| GoodId(g.1 as u16)).collect(), presence, boss: None, revenue: 0.0, bribes: 0.0, laundered: 0.0, fronts: vec![] });
        }
    }
    for c in &mut w.countries {
        let border = c.policies[st.p.border_control];
        let left = streets(st, ctx.data, c);
        let x = &mut c.econ.x;
        x.shadow.left = left;
        x.enforcement0 = force(st, &c.policies);
        x.shadow.interdiction = 0.05 + 0.15 * border;
        let v: f64 = (0..st.ng).filter(|g| st.illegal[*g]).map(|g| x.dem[g] * (1.0 + x.shadow.markup[g]) + x.dem_ex[g]).sum::<f64>() * 6.0;
        if let Some(a) = x.crime { c.econ.ledger.issue(a, v, Flow::Loan); }
    }
    for c in &mut w.crypto { c.held = c.holdings.iter().map(|h| h.1).sum(); }
}

pub fn markup(id: &str) -> f64 { match id { "opiates" | "cocaine" => 5.0, "cannabis" => 2.0, "synthetic_drugs" => 3.5, "contraband" => 0.6, "counterfeits" => 0.8, _ => 1.0 } }
pub fn force(st: &Stat, p: &[f64]) -> f64 { 0.35 * p[st.p.drug_policy] + 0.35 * p[st.p.organized_crime_focus] + 0.15 * p[st.p.border_control] + 0.15 * p[st.p.anticorruption] + 6.0 * p[st.p.spend_police] }

pub fn streets(st: &Stat, d: &GameData, c: &Country) -> Vec<f64> {
    let r = trade_rules(d);
    (0..st.ng).map(|g| if st.illegal[g] { r.street(dealing(c, d, &d.goods[g].id), if g == st.id.cannabis { c.policies[st.p.excise_alcohol_tobacco] } else { 0.0 }) } else { 0.0 }).collect()
}

pub fn country(st: &Stat, d: &GameData, c: &mut Country, out: &mut Out) {
    let id = c.id;
    let p = |k: usize| c.policies[k];
    let (border, focus, small_audit) = (p(st.p.border_control), p(st.p.organized_crime_focus), p(st.p.audit_small));
    let guard = c.bureaus.work(CUSTOMS);
    let honest = USUAL * (1.0 - c.bureaus.takers(bureau_rules(d)));
    let tax = p(st.p.social_contributions) * 0.5 + p(st.p.vat) * 0.5 + p(st.p.income_tax_low) * 0.5 + 0.15 * p(st.p.business_regulation) + 0.1 * p(st.p.minimum_wage);
    let levies: f64 = c.measures.iter().map(|m| match &m.op { LawOp::Levy { base, rate, .. } if base == "payroll" => 0.5 * rate, LawOp::Levy { base, rate, .. } if base == "revenue" => 2.0 * rate, _ => 0.0 }).sum();
    let tax = tax + levies;
    let push = force(st, &c.policies);
    let trust = c.society.trust;
    let law = crate::laws::read(st, d, c, out.date);
    let left = streets(st, d, c);
    let hidden = c.econ.x.shadow.banned / (c.econ.m.gdp / 12.0).max(1e-9);
    let Country { regions, econ, bureaus, .. } = c;
    let Econ { ledger, gov, x, m, .. } = econ;
    let gov = *gov;
    let Some(crime) = x.crime else { return };
    if x.sales_ref.is_empty() { return; }
    if x.tax_wage_base <= 0.0 { x.tax_wage_base = tax; x.trust0 = trust; x.audit0 = small_audit; }
    if x.shadow.left.len() != st.ng { x.shadow.left = left; } else { for (v, to) in x.shadow.left.iter_mut().zip(left) { let r = trade_rules(d); *v = if to >= 1.0 { 1.0 } else if *v >= 1.0 { to + (1.0 - to) * r.street_first } else { *v + (to - *v) / r.street_months }; } }
    let press = x.enforcement0 - push;
    if x.shadow.organized0 <= 0.0 { x.shadow.organized0 = x.shadow.organized.max(0.02); }
    let rules = trade_rules(d);
    let now = x.shadow.revenue / (m.gdp / 12.0).max(1e-9);
    if x.shadow.earned[1] <= 0.0 { x.shadow.earned = [now; 2]; }
    x.shadow.earned[0] += (now - x.shadow.earned[0]) / rules.living_months;
    let living = (x.shadow.earned[0] / x.shadow.earned[1].max(1e-9) - 1.0).clamp(rules.living_bound[0], rules.living_bound[1]);
    let gangs = (x.shadow.organized0 * (1.0 + 1.5 * press + 1.2 * (m.unemployment - x.u_base).clamp(-0.1, 0.25) + rules.living * living) + 0.4 * (x.shadow.undeclared - x.shadow.undeclared0)).clamp(0.01, 1.0);
    x.shadow.organized += (gangs - x.shadow.organized) / 48.0;
    x.shadow.turf = rules.turf * (x.shadow.organized - x.shadow.organized0);
    let lighter = tax - x.tax_wage_base;
    x.own.edge = lighter - 0.2 * (small_audit - x.audit0);
    let to = (x.shadow.undeclared0 + lighter * if lighter < 0.0 { 1.6 * x.shadow.undeclared0 } else { 0.6 } - 0.2 * (small_audit - x.audit0) - 0.25 * (trust - x.trust0) - 0.12 * c.policies[st.p.digital_currency] + 0.6 * (m.unemployment - x.u_natural).clamp(-0.05, 0.2) + law.undeclared + 2.0 * hidden).clamp(0.01, 0.75);
    x.shadow.undeclared += (to - x.shadow.undeclared) * if to < x.shadow.undeclared { 0.012 } else { 0.03 };
    x.shadow.interdiction += (((0.05 + 0.15 * border + 0.08 * focus) * guard - 0.05 * x.shadow.transit).clamp(0.01, 0.4) - x.shadow.interdiction) * 0.15;
    let cash = ledger.balance(crime);
    let scale = x.shadow.revenue.max(cash * 0.05);
    bureaus.offered = (0.05 * scale).min(cash);
    let bribes = (0.05 * scale * (1.3 - honest)).min(cash);
    let paid = ledger.pay(crime, regions[0].groups[5].acc, bribes, Flow::Bribe);
    regions[0].econ.other_income[5] += paid;
    x.shadow.bribes = paid;
    let seized = ledger.pay(crime, gov, cash * (0.01 + 0.05 * focus * push).min(0.1), Flow::Seizure);
    x.shadow.seized += seized;
    let keep = scale * 1.5;
    let clean = ((ledger.balance(crime) - keep).max(0.0) * 0.35).max(0.0);
    let mut washed = 0.0;
    let n: f64 = regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.econ.gdp_y).sum::<f64>().max(1e-9);
    for r in regions.iter().filter(|r| r.occupied_by.is_none()) { if let Some(a) = r.econ.small_acc { washed += ledger.pay(crime, a, clean * r.econ.gdp_y / n, Flow::Crime); } }
    x.shadow.laundered = washed;
    let mut black = 0.0;
    for g in 0..st.ng {
        if st.illegal[g] { let base = markup(&d.goods[g].id); let to: f64 = base * (1.0 - 1.2 * press).clamp(0.4, 2.5) / x.fill[g].max(0.4); let v = &mut x.shadow.markup[g]; *v += (to - *v) * 0.08; }
        else if x.capped.get(g).is_some_and(|v| *v) && x.fill[g] < 0.97 { let q = (1.0 - x.fill[g]) * x.dem[g] * 0.5; x.shadow.black_market[g] = q; black += q * econ.price[g] * 4.0; }
        else if law.hidden[g] <= 0.0 && let Some(v) = x.shadow.black_market.get_mut(g) { *v = 0.0; }
    }
    if black > 0.0 {
        let total: f64 = regions.iter().flat_map(|r| r.econ.steady.iter()).sum::<f64>().max(1e-9);
        for r in regions.iter() { for k in 0..10 { ledger.pay(r.groups[k].acc, crime, black * r.econ.steady[k].max(0.0) / total, Flow::Crime); } }
        if black > 0.002 * m.gdp / 12.0 && x.quiet_ok("black_market", out.date) { x.quiet.push(("black_market".into(), out.date.plus(12))); out.notes.push(crate::firms::Note { key: "cause.price_cap".into(), event: Some(Event::new("black_market", 34.0).country(id).args(args! {"country" => EntityRef::Country(id), "money" => black.round()})), ..Default::default() }); }
    }
}

pub fn world(st: &Stat, w: &mut World, ctx: &Ctx) {
    gangs(st, w, bureau_rules(ctx.data));
    crypto(st, w, ctx);
}

fn gangs(st: &Stat, w: &mut World, rules: &BureauRules) {
    let mut weight: Vec<f64> = vec![0.0; w.countries.len()];
    for g in &w.gangs { for (c, p) in &g.presence { weight[c.i()] += p * g.power; } }
    let mut got = vec![0.0; w.gangs.len()];
    for (gi, g) in w.gangs.iter().enumerate() {
        for (c, p) in &g.presence {
            let k = p * g.power / weight[c.i()].max(1e-9);
            let co = &mut w.countries[c.i()];
            let Some(crime) = co.econ.x.crime else { continue };
            let cash = co.econ.ledger.balance(crime);
            let v = (cash - co.econ.x.shadow.revenue).max(0.0) * 0.4 * k;
            if v <= 0.0 { continue; }
            if *c == g.home { got[gi] += co.econ.ledger.pay(crime, g.acc, v, Flow::Crime); } else {
                let (dealer, fx) = (co.econ.fx_dealer, co.econ.m.fx);
                let usd = co.econ.ledger.pay(crime, dealer, v, Flow::Crime) / fx;
                let h = &mut w.countries[g.home.i()];
                let (dealer, fx) = (h.econ.fx_dealer, h.econ.m.fx);
                got[gi] += h.econ.ledger.pay(dealer, g.acc, usd * fx, Flow::Crime);
            }
        }
    }
    let total: f64 = got.iter().zip(&w.gangs).map(|(v, g)| v / w.countries[g.home.i()].econ.m.fx).sum::<f64>().max(1e-9);
    let n = w.gangs.len().max(1) as f64;
    for gi in 0..w.gangs.len() {
        let g = w.gangs[gi].clone();
        let home = &mut w.countries[g.home.i()];
        let honest = USUAL * (1.0 - home.bureaus.takers(rules));
        let push = force(st, &home.policies);
        let cash = home.econ.ledger.balance(g.acc);
        let state = home.regions.iter().position(|r| r.id == home.capital).unwrap_or(0);
        let bribe = home.econ.ledger.pay(g.acc, home.regions[state].groups[5].acc, cash * 0.03 * (1.2 - honest), Flow::Bribe);
        let fronts: Vec<Acc> = g.fronts.iter().filter(|f| f.country() == g.home).filter_map(|f| home.firms.get(f.idx())).filter(|f| !f.bankrupt).map(|f| f.acc).collect();
        let wash = cash * 0.12;
        let mut clean = 0.0;
        if fronts.is_empty() { if let Some(a) = home.regions[state].econ.small_acc { clean = home.econ.ledger.pay(g.acc, a, wash * 0.5, Flow::Crime); } } else { for a in &fronts { clean += home.econ.ledger.pay(g.acc, *a, wash / fronts.len() as f64, Flow::Crime); } }
        let wages = home.econ.ledger.pay(g.acc, home.regions[state].groups[9].acc, cash * 0.1, Flow::Wages);
        home.regions[state].econ.other_income[9] += wages;
        let rel = got[gi] / home.econ.m.fx / (total / n);
        let gang = &mut w.gangs[gi];
        gang.revenue = got[gi];
        gang.bribes = bribe;
        gang.laundered = clean;
        gang.heat += ((0.7 * push * (0.5 + gang.power) - 0.3 * (bribe / cash.max(1e-9) * 10.0).min(1.0)).clamp(0.0, 1.0) - gang.heat) * 0.05;
        let to = (0.35 * rel.sqrt() * (1.3 - 0.8 * gang.heat)).clamp(0.01, 1.0);
        gang.power += (to - gang.power) * 0.02;
        let (e, s) = (&w.countries[gang.home.i()].econ, &w.countries[gang.home.i()].econ.x.shadow);
        let worth = |g: usize| if st.illegal[g] { e.x.dem[g] * e.price[g] * (1.0 + s.markup[g]) * s.street(g, 1.0) } else { s.black_market.get(g).copied().unwrap_or(0.0) * e.price[g] * crate::week::STREET };
        gang.goods.retain(|g| if st.illegal[g.i()] { s.street(g.i(), 1.0) > 0.5 } else { worth(g.i()) > 0.0 });
        if gang.goods.len() < 4 {
            let least = gang.goods.iter().map(|g| worth(g.i())).fold(f64::INFINITY, f64::min);
            let best = (0..st.ng).filter(|g| !gang.goods.iter().any(|x| x.i() == *g) && worth(*g) > 0.0).max_by(|a, b| worth(*a).total_cmp(&worth(*b)).then(b.cmp(a)));
            if let Some(g) = best && (gang.goods.is_empty() || !st.illegal[g] && worth(g) > least) { gang.goods.push(GoodId(g as u16)); }
        }
        for (c, p) in &mut gang.presence { let push = force(st, &w.countries[c.i()].policies) - w.countries[c.i()].econ.x.enforcement0; *p = (*p * (1.0 - 0.02 * push.clamp(-1.0, 1.0))).clamp(0.01, 0.9); }
        if gang.fronts.len() < 3 && cash > 0.0 {
            let c = &w.countries[gang.home.i()];
            let pick = c.firms.iter().filter(|f| !f.bankrupt && f.ownership == Ownership::Private && f.owners.iter().map(|o| o.1).sum::<f64>() < 0.7 && !gang.fronts.contains(&f.id)).map(|f| (f.shares * f.share_price * 0.3, f.id)).filter(|f| f.0 > 0.0 && f.0 < cash * 0.4).max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((price, f)) = pick {
                let c = &mut w.countries[gang.home.i()];
                let to = c.firms[f.idx()].acc;
                c.econ.ledger.pay(gang.acc, to, price, Flow::Crime);
                c.firms[f.idx()].owners.push((EntityRef::Gang(gang.id), 0.3));
                gang.fronts.push(f);
                let (from, to) = (EntityRef::Firm(f), EntityRef::Gang(gang.id));
                w.ties.add(Tie { from, to, kind: TieKind::Owes, strength: 0.6, since: w.date, hidden: true, known_to: vec![] });
            }
        }
    }
}

fn crypto(st: &Stat, w: &mut World, ctx: &Ctx) {
    let mut rng = ctx.rng("economy.crypto", 1);
    let appetite: Vec<f64> = w.countries.iter().map(|c| {
        let m = &c.econ.m;
        let need = 0.6 + 1.5 * (m.inflation - 0.03).clamp(0.0, 0.6) + 0.5 * c.econ.x.panic + 0.4 * c.policies[st.p.capital_controls];
        m.gdp / m.fx * (0.15 + 0.85 * c.policies[st.p.crypto_policy]) * need
    }).collect();
    let all: f64 = appetite.iter().sum::<f64>().max(1e-9);
    let crime: f64 = w.countries.iter().map(|c| c.econ.x.shadow.revenue / c.econ.m.fx).sum::<f64>() * 12.0;
    for (k, coin) in COINS.iter().enumerate() {
        if BORN[k] > w.date.year() || w.crypto.iter().any(|c| c.code == coin.1) { continue; }
        let world: f64 = w.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx).sum();
        let c = mint(k, world, w.date);
        w.crypto.push(c);
        w.emit(Event::new("coin_launch", 22.0).args(args! {"coin" => coin.0.to_string()}));
    }
    if w.crypto.is_empty() { return; }
    let first = w.crypto[0].history.len() < 2;
    let base = if first { all } else { w.crypto[0].base[0].max(1e-9) };
    if first { w.crypto[0].base = [all, crime.max(1e-9)]; }
    let crime0 = w.crypto[0].base[1].max(1e-9);
    let world: f64 = w.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx).sum();
    let mut stolen = vec![];
    let date = w.date;
    let mut reward = 0.0;
    for (k, c) in w.crypto.iter_mut().enumerate() {
        let held: f64 = c.holdings.iter().map(|h| h.1).sum();
        if held < c.held * 0.985 && c.held > 0.0 { stolen.push(k); c.trust *= 1.0 - ((c.held - held) / c.supply * 8.0).min(0.35); }
        let h = &c.history;
        let trend = if h.len() > 3 { (c.price / (h[h.len() - 3] as f64).max(1e-9)).ln().clamp(-0.6, 0.6) } else { 0.0 };
        let value = world * market(date) * (all / base).powf(0.8) * c.appeal * (c.trust / 0.8).powf(1.5) * (1.0 + 0.25 * c.privacy * (crime / crime0 - 1.0).clamp(-0.5, 2.0));
        let fair = value / c.supply.max(1e-9);
        let stable = c.code == "SWD";
        let noise = if stable { 0.0 } else { 0.09 * rng.normal() * (1.2 - c.trust) };
        let step = 0.18 * (fair / c.price).ln().clamp(-1.0, 1.0) + 0.35 * trend * 0.4 + noise;
        if stable { let grow = value / c.price; c.supply += (grow - c.supply) * 0.1; c.price = c.price0 * if c.trust < 0.35 { 0.4 + c.trust } else { 1.0 }; } else { c.price = (c.price * step.clamp(-0.6, 0.6).exp()).max(c.price0 * 1e-5); }
        if c.trust < 0.8 { c.trust += (0.8 - c.trust) * 0.03; }
        let new = if stable { 0.0 } else { c.supply * 0.008 / 12.0 };
        c.supply += new;
        c.mining = c.proof_of_work * new * c.price;
        reward += c.mining;
        c.history.push(c.price as f32);
        if c.history.len() > 240 { c.history.remove(0); }
        c.held = c.holdings.iter().map(|h| h.1).sum();
    }
    let pull: Vec<f64> = w.countries.iter().map(|c| c.policies[st.p.crypto_policy].powi(2) * c.econ.m.gdp.sqrt() / c.econ.m.fx.sqrt() * (c.econ.price[st.id.electricity] / c.econ.m.fx).max(0.05).powf(-3.0) * c.econ.x.fill[st.id.electricity].powi(8)).collect();
    let sum: f64 = pull.iter().sum::<f64>().max(1e-9);
    for (i, c) in w.countries.iter_mut().enumerate() {
        let (dealer, fx) = (c.econ.fx_dealer, c.econ.m.fx);
        let v = reward * pull[i] / sum * fx;
        let Some(small) = c.regions.first().and_then(|r| r.econ.small_acc) else { continue };
        c.econ.ledger.pay(dealer, small, v, Flow::CryptoTrade);
        let buy = reward * appetite[i] / all * fx;
        let n: f64 = c.regions.iter().map(|r| r.groups[4].size + r.groups[7].size).sum::<f64>().max(1e-9);
        for r in &c.regions { for k in [4, 7] { c.econ.ledger.pay(r.groups[k].acc, dealer, buy * r.groups[k].size / n, Flow::CryptoTrade); } }
        c.econ.x.mining = v * 0.7 / 4.0 / c.econ.price[st.id.electricity].max(1e-6);
        c.econ.x.extra_use = if c.econ.x.mining > 1e-9 { vec![(st.id.electricity as u16, c.econ.x.mining)] } else { vec![] };
        let mine = c.econ.x.state_mining * c.econ.m.gdp / 12.0;
        if mine > 0.0 {
            c.econ.x.gov_plan[st.id.electricity] += mine / 4.0;
            c.econ.x.gov_keys.push(("crypto_mining".into(), mine * 12.0 / c.econ.m.gdp));
            let coin = (c.econ.x.state_coin as usize).min(w.crypto.len() - 1);
            let y = &mut w.crypto[coin];
            let q = mine / c.econ.price[st.id.electricity].max(1e-6) * 0.95 / y.price;
            match y.holdings.iter_mut().find(|h| h.0 == EntityRef::Country(CountryId(i as u16))) { Some(h) => h.1 += q, None => y.holdings.push((EntityRef::Country(CountryId(i as u16)), q)) }
            y.supply += q * 0.1;
            y.held += q;
        }
    }
    for g in &w.gangs {
        let c = &mut w.countries[g.home.i()];
        let v = c.econ.ledger.balance(g.acc) * 0.03;
        let (dealer, fx) = (c.econ.fx_dealer, c.econ.m.fx);
        let usd = c.econ.ledger.pay(g.acc, dealer, v, Flow::CryptoTrade) / fx;
        let Some(y) = w.crypto.iter_mut().find(|y| y.code == "OBL") else { continue };
        let q = usd / y.price;
        match y.holdings.iter_mut().find(|h| h.0 == EntityRef::Gang(g.id)) { Some(h) => { h.1 += q; if h.1 * y.price > 8.0 * usd.max(1e-9) * 12.0 { let sell = h.1 * 0.05; h.1 -= sell; let c = &mut w.countries[g.home.i()]; let d = c.econ.fx_dealer; c.econ.ledger.pay(d, g.acc, sell * y.price * fx, Flow::CryptoTrade); y.held -= sell; } } None => y.holdings.push((EntityRef::Gang(g.id), q)) }
        y.held += q;
    }
    for k in stolen {
        let name = w.crypto[k].name.clone();
        let cause = w.cause(None, "cause.crypto_theft", args! {"coin" => name}, false);
        w.emit(Event::new("crypto_crash", 35.0).args(args! {"coin" => name}).cause(cause));
    }
}
