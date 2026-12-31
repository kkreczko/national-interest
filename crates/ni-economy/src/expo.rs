use crate::{calib, stat::*, state::tax_rate, week};
use ni_core::prelude::*;

use ni_core::tail::{Base, RICH};

pub const SIDES: [(&str, &str); 34] = [
    ("why.dear_homes", "why.reachable_homes"),
    ("why.homes_lose", "why.homes_gain"),
    ("why.lending_cut", "why.more_lending"),
    ("why.seized_currency", "why.free_currency"),
    ("why.state_money", "why.private_money"),
    ("why.dear_credit", "why.cheap_credit"),
    ("why.export_loss", "why.export_gain"),
    ("why.import_cost", "why.import_relief"),
    ("why.dearer_imports", "why.cheaper_imports"),
    ("why.dearer_assets_lost", "why.dearer_assets"),
    ("why.taxes", "why.lower_taxes"),
    ("why.labor_cost", "why.cheaper_labor"),
    ("why.dearer_shopping", "why.cheaper_shopping"),
    ("why.weaker_demand", "why.stronger_demand"),
    ("why.dearer_fuel", "why.cheaper_fuel"),
    ("why.dearer_energy", "why.cheaper_energy"),
    ("why.dearer_supplies", "why.cheaper_supplies"),
    ("why.audit", "why.fewer_audits"),
    ("why.bank_rules", "why.looser_bank_rules"),
    ("why.carbon", "why.cheaper_emissions"),
    ("why.regulation", "why.fewer_rules"),
    ("why.lost_market", "why.regained_market"),
    ("why.trade_cut", "why.trade_restored"),
    ("why.tariff", "why.lower_tariff"),
    ("why.price_cap", "why.price_freed"),
    ("why.price_cap_lost", "why.price_cap_gain"),
    ("why.more_competition", "why.less_competition"),
    ("why.subsidy_cut", "why.subsidy"),
    ("why.fewer_orders", "why.state_orders"),
    ("why.state_jobs_lost", "why.state_jobs"),
    ("why.foreign_capital_out", "why.foreign_capital"),
    ("why.green_edge_lost", "why.green_edge"),
    ("why.crackdown", "why.softer_policing"),
    ("why.market_closed", "why.new_market"),
];
pub fn facing(key: &str, gain: bool) -> &str { SIDES.iter().find(|p| p.0 == key || p.1 == key).map_or(key, |p| if gain { p.1 } else { p.0 }) }

struct Sum<'a> { st: &'a Stat, d: &'a GameData, w: &'a World, c: &'a Country, out: Vec<Exposure> }

impl Sum<'_> {
    fn push(&mut self, target: EntityRef, magnitude: f64, money: f64, key: &str) {
        if !magnitude.is_finite() || !money.is_finite() || magnitude.abs() < 0.004 && money.abs() < 1e-5 * self.c.econ.m.gdp { return; }
        let m = magnitude.clamp(-1.0, 1.0);
        let key = facing(key, if m == 0.0 { money > 0.0 } else { m > 0.0 });
        match self.out.iter_mut().find(|e| e.target == target && e.key == key) { Some(e) => { e.magnitude = (e.magnitude + m).clamp(-1.0, 1.0); e.money += money; } None => self.out.push(Exposure { target, magnitude: m, money, key: key.into() }) }
    }
    fn group(&mut self, k: usize, money: f64, key: &str) {
        let income: f64 = self.c.regions.iter().map(|r| r.econ.steady[k].max(0.0)).sum::<f64>() * 12.0;
        if income > 1e-9 { self.push(EntityRef::Group(self.c.id, k as u8), money / income * 6.0, money, key); }
    }
    fn groups(&mut self, share: impl Fn(usize) -> f64, money: f64, key: &str) {
        let v: Vec<f64> = (0..10).map(|k| share(k) * self.size(k)).collect();
        let sum: f64 = v.iter().sum::<f64>().max(1e-12);
        for (k, s) in v.into_iter().enumerate() { self.group(k, money * s / sum, key); }
    }
    fn few(&mut self, base: Base, people: f64, money: f64, key: &str) {
        let weight: Vec<f64> = (0..10).map(|k| self.size(k) * RICH[k].powf(base.alpha)).collect();
        let sum: f64 = weight.iter().sum::<f64>().max(1e-12);
        for (k, v) in weight.into_iter().enumerate() {
            let n = self.size(k);
            let (paid, among) = (money * v / sum, (base.people * people * v / sum / n.max(1e-9)).min(1.0));
            let income = self.c.regions.iter().map(|r| r.econ.steady[k].max(0.0)).sum::<f64>() * 12.0 * among;
            if n > 0.0 && income > 1e-9 { self.push(EntityRef::Group(self.c.id, k as u8), (paid / income * 6.0).clamp(-1.0, 1.0) * among, paid, key); }
        }
    }
    fn size(&self, k: usize) -> f64 { self.c.regions.iter().map(|r| r.groups[k].size).sum() }
    fn firms(&mut self, f: impl Fn(&Firm) -> f64, key: &str) {
        let mut v: Vec<(f64, FirmId, f64)> = self.c.firms.iter().filter(|x| !x.bankrupt).map(|x| (f(x), x.id, (x.profit_y.abs()).max(x.revenue_y * 0.05).max(1e-9))).filter(|x| x.0.abs() > 1e-9).collect();
        v.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()).then(a.1.cmp(&b.1)));
        for (money, id, size) in v.into_iter().take(12) { self.push(EntityRef::Firm(id), money / size * 0.8, money, key); }
    }
    fn industry(&mut self, i: usize, money: f64, key: &str) {
        let a = &self.c.econ.x.ind_avg[i];
        let size = (a.profit().abs().max(a.revenue * 0.05) * 12.0).max(1e-9);
        self.push(EntityRef::Industry(self.c.id, IndustryId(i as u16)), money / size * 0.8, money, key);
        let turnover = (a.revenue * 12.0).max(1e-9);
        self.firms(|f| if f.industry.i() == i { money * (f.revenue_y / turnover).min(1.0) } else { 0.0 }, key);
    }
    fn price(&mut self, g: usize, rise: f64, key: &str) {
        let x = &self.c.econ.x;
        let (home, value) = (x.gamma[g] + x.beta[g], self.c.econ.price[g]);
        if home > 0.0 { let people: f64 = (0..10).map(|k| self.size(k)).sum(); let money = (x.gamma[g] * people * value * WEEKS_PER_YEAR + x.beta[g] * self.c.regions.iter().map(|r| r.econ.plan.iter().sum::<f64>()).sum::<f64>() * WEEKS_PER_YEAR * 0.5) * rise; self.groups(|k| 0.6 + 0.4 * RICH[k], -money, key); }
        let mut users: Vec<(f64, usize)> = self.d.industries.iter().enumerate().filter_map(|(i, d)| d.inputs.iter().find(|v| v.0.i() == g).map(|v| (v.1 * self.c.econ.x.output[i] * WEEKS_PER_YEAR * value * rise, i))).filter(|v| v.0.abs() > 1e-9).collect();
        users.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        for (money, i) in users.into_iter().take(5) { self.industry(i, -money * 0.6, key); }
    }
    fn makers(&mut self, g: usize, money: f64, key: &str) {
        let x = &self.c.econ.x;
        let v: Vec<(usize, f64)> = self.st.makers[g].iter().map(|(i, o)| (*i, x.output[*i] * x.mix[*i][*o])).collect();
        let sum: f64 = v.iter().map(|v| v.1).sum::<f64>().max(1e-12);
        for (i, s) in v { if s > 0.0 { self.industry(i, money * s / sum, key); } }
    }
    fn barrier(&mut self, v: &mut Vec<(f64, f64, usize)>, most: usize) -> f64 {
        v.retain(|v| v.0 > 0.0);
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (a, rate, g) in v.iter().take(most) {
            let need = (self.c.econ.x.dem[*g] * self.c.econ.price[*g] * WEEKS_PER_YEAR).max(1e-9);
            self.makers(*g, a * rate * 0.35, "why.less_competition");
            self.price(*g, (a / need).min(1.0) * rate * 0.5, "why.dearer_supplies");
        }
        v.iter().map(|v| v.0).sum()
    }
    fn regions(&mut self) {
        let hit: Vec<(usize, f64)> = self.out.iter().filter_map(|x| match x.target { EntityRef::Industry(k, i) if k == self.c.id => Some((i.i(), x.magnitude)), _ => None }).collect();
        for (n, r) in self.c.regions.iter().enumerate() {
            let (mut all, mut sum) = (0.0, 0.0);
            for p in self.c.econ.plants.iter().filter(|p| usize::from(p.region) == n) { all += p.workers; sum += p.workers * hit.iter().filter(|h| h.0 == p.industry.i()).map(|h| h.1).sum::<f64>(); }
            if all > 0.0 { self.push(EntityRef::Region(r.id), sum / all, 0.0, "why.region_works"); }
        }
    }
    fn trade_value(&self, importer: CountryId, exporter: CountryId, g: usize) -> f64 {
        let i = importer.i();
        let Some(k) = self.w.trade.shares[i][g].iter().position(|s| s.0 == exporter) else { return 0.0 };
        self.w.trade.plan[i][g].get(k).copied().unwrap_or(0.0) as f64 * WEEKS_PER_YEAR * self.w.country(exporter).econ.x.pd[g] / self.w.country(exporter).econ.m.fx
    }
    fn cut(&mut self, other: CountryId, only: Option<usize>, sign: f64) {
        let (me, fx, y) = (self.c.id, self.c.econ.m.fx, self.c.econ.m.gdp);
        let (mut bought, mut sold) = (0.0, 0.0);
        let mut list: Vec<(f64, f64, usize)> = vec![];
        for g in 0..self.st.ng {
            if only.is_some_and(|o| o != g) || self.st.illegal[g] { continue; }
            let (a, b) = (self.trade_value(me, other, g) * fx, self.trade_value(other, me, g) * fx);
            bought += a;
            sold += b;
            if a + b > 1e-5 * y { list.push((a, b, g)); }
        }
        list.sort_by(|a, b| (b.0 + b.1).total_cmp(&(a.0 + a.1)));
        for (a, b, g) in list.into_iter().take(14) {
            if b > 0.0 { self.makers(g, -b * 0.25 * sign, "why.lost_market"); }
            if a > 0.0 {
                let need = self.c.econ.x.dem[g] * self.c.econ.price[g] * WEEKS_PER_YEAR;
                let share = (a / need.max(1e-9)).min(1.0);
                self.price(g, share * 0.35 * sign, "why.dearer_supplies");
                self.makers(g, a * 0.12 * sign, "why.less_competition");
            }
        }
        let them = self.w.country(other).econ.m.gdp / self.w.country(other).econ.m.fx * fx;
        self.push(EntityRef::Country(other), -(bought + sold) / them * 12.0 * sign, -bought * sign, "why.trade_cut");
    }
}

pub fn exposure(st: &Stat, w: &World, ctx: &Ctx, actor: CountryId, ops: &[LawOp]) -> Vec<Exposure> {
    let d = ctx.data;
    let c = w.country(actor);
    if c.econ.x.ind_avg.is_empty() || c.econ.x.pd.is_empty() { return vec![]; }
    let mut s = Sum { st, d, w, c, out: vec![] };
    let mut now = c.policies.clone();
    for op in ops {
        match op {
            LawOp::SetPolicy { policy, value } => if let Some(p) = d.find_policy(policy) { let old = now.clone(); now[p.i()] = *value; if (value - old[p.i()]).abs() > 1e-9 { lever(&mut s, p.i(), &old, &now); } },
            op => measure(&mut s, op),
        }
    }
    fortunes(&mut s, ops, now[st.p.wealth_tax]);
    s.out.sort_by(|a, b| b.magnitude.abs().total_cmp(&a.magnitude.abs()));
    s.out.truncate(60);
    s.out
}

fn fortunes(s: &mut Sum, ops: &[LawOp], rate: f64) {
    let (t, c) = (&s.st.tails, s.c);
    let (y, old) = (c.econ.m.gdp, c.policies[s.st.p.wealth_tax]);
    let people: f64 = c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum();
    let (was, new) = (t.wealth_floor(c, y, people), t.wealth_planned(c, y, people, ops));
    let money = t.wealth_yield(y, people, rate, new) - t.wealth_yield(y, people, old, was);
    if money.abs() < 1e-9 { return; }
    s.few(t.wealth(y, people, if rate > 0.0 { new } else { was }), people, -money * c.econ.x.tax_effort, "why.taxes");
}
fn lever(s: &mut Sum, p: usize, old: &[f64], new: &[f64]) {
    let (st, d, c) = (s.st, s.d, s.c);
    let q = &st.p;
    let dv = new[p] - old[p];
    let (x, m) = (&c.econ.x, &c.econ.m);
    let y = m.gdp;
    let year = |f: Flow| c.econ.ledger.flow_last(f) * 12.0;
    let earned: Vec<f64> = (0..10).map(|k| c.regions.iter().map(|r| r.econ.steady[k].max(0.0)).sum::<f64>() * 12.0).collect();
    let people: f64 = (0..10).map(|k| s.size(k)).sum::<f64>().max(1e-9);
    if p == q.income_tax_low || p == q.income_tax_mid || p == q.income_tax_high || p == q.social_contributions {
        let ratio = 0.75 * y / people;
        for k in 0..10 {
            let n = s.size(k);
            if n <= 0.0 || matches!(k, 8 | 9) && p == q.social_contributions { continue; }
            let rel = earned[k] / n / ratio;
            let change = if p == q.social_contributions { dv * 0.82 } else { tax_rate(rel, new[q.income_tax_low], new[q.income_tax_mid], new[q.income_tax_high]) - tax_rate(rel, old[q.income_tax_low], old[q.income_tax_mid], old[q.income_tax_high]) };
            s.group(k, -change * earned[k] * x.tax_effort * x.reach[if p == q.social_contributions { 3 } else { 2 }], "why.taxes");
        }
        if p == q.social_contributions { s.firms(|f| -dv * 0.15 * f.pnl_avg.wages * 12.0, "why.labor_cost"); }
    } else if p == q.vat || p == q.vat_food {
        let food = p == q.vat_food;
        let base: f64 = (0..st.ng).filter(|g| st.food[*g] == food && !st.illegal[*g]).map(|g| x.gamma[g] * people * c.econ.price[g] * WEEKS_PER_YEAR + x.beta[g] * c.regions.iter().map(|r| r.econ.plan.iter().sum::<f64>()).sum::<f64>() * WEEKS_PER_YEAR * 0.5).sum::<f64>() * 1.25;
        s.groups(|k| if food { 0.8 + 0.2 * RICH[k] } else { 0.35 + 0.65 * RICH[k] }, -dv * base * x.tax_effort * x.reach[0], "why.dearer_shopping");
        let v = dv * base * 0.15;
        if food { for k in ["food_processing", "meat_dairy_ind"] { s.industry(d.industry(k).i(), -v * 0.4, "why.weaker_demand"); } } else { s.industry(d.industry("retail_ind").i(), -v * 0.5, "why.weaker_demand"); s.industry(d.industry("hospitality_ind").i(), -v * 0.3, "why.weaker_demand"); }
    } else if p == q.excise_fuel {
        s.price(st.id.motor, dv * 0.6, "why.dearer_fuel");
    } else if p == q.fuel_price {
        let full = x.dem[st.id.motor] * c.econ.price[st.id.motor] / week::ruled(st, x, st.id.motor) * WEEKS_PER_YEAR;
        s.price(st.id.motor, dv / week::ruled(st, x, st.id.motor), "why.dearer_fuel");
        s.industry(d.industry("oil_extraction").i(), dv * full, "why.price_cap");
    } else if p == q.excise_alcohol_tobacco {
        s.price(st.id.alcohol, dv * 0.5, "why.dearer_shopping");
        s.price(st.id.cigarettes, dv * 0.5, "why.dearer_shopping");
        let v = year(Flow::Excise) * 0.3 * dv;
        s.industry(d.industry("tobacco_ind").i(), -v * 0.5, "why.weaker_demand");
        s.industry(d.industry("beverage_ind").i(), -v * 0.5, "why.weaker_demand");
    } else if p == q.corporate_tax {
        s.firms(|f| -dv * f.pnl_avg.profit().max(0.0) * 12.0 * (1.0 - f.tax_evasion) * x.tax_effort * x.reach[4], "why.taxes");
        s.group(6, -dv * y * 0.03, "why.taxes");
    } else if p == q.audit_large {
        s.firms(|f| { let cost = |a: f64| f.revenue_y * 0.004 * a * a + f.hidden * a * 0.05 * 12.0 * (new[q.corporate_tax] + 0.12); cost(old[p]) - cost(new[p]) }, "why.audit");
    } else if p == q.audit_small {
        let base: f64 = c.regions.iter().map(|r| r.econ.small_avg.revenue).sum::<f64>() * 12.0;
        s.group(6, -(new[p].powi(2) - old[p].powi(2)) * base * 0.006, "why.audit");
        s.group(1, -(new[p].powi(2) - old[p].powi(2)) * base * 0.0004, "why.audit");
    } else if p == q.property_tax {
        s.groups(|k| RICH[k], -dv * y * 2.2 * x.tax_effort, "why.taxes");
    } else if p == q.capital_gains_tax {
        s.groups(|k| [0.05, 0.0, 0.0, 0.8, 1.2, 0.1, 2.6, 0.0, 0.4, 0.0][k], -dv * year(Flow::Dividend) * 0.5, "why.taxes");
    } else if p == q.bank_levy || p == q.bank_capital {
        let v = if p == q.bank_levy { dv * (c.econ.loans + x.bonds.bank) } else { dv * c.econ.loans * 0.25 };
        s.industry(st.id.i_finance, -v, "why.bank_rules");
    } else if p == q.resource_royalty {
        for i in 0..st.ni { if st.sec[i] == Sec::Mining { let v = x.ind_avg[i].profit().max(0.0) * 12.0 * dv; if v != 0.0 { s.industry(i, -v, "why.taxes"); } } }
    } else if p == q.carbon_tax {
        let mut v: Vec<(f64, usize)> = (0..st.ni).map(|i| (d.industries[i].inputs.iter().map(|(g, a)| a * st.carbon(g.i())).sum::<f64>() * x.output[i] * WEEKS_PER_YEAR * dv, i)).filter(|v| v.0.abs() > 1e-9).collect();
        v.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        for (v, i) in v.into_iter().take(8) { s.industry(i, -v * 0.7, "why.carbon"); }
        for g in (0..st.ng).filter(|g| st.carbon(*g) > 0.0) { for (i, o) in &st.makers[g] { s.industry(*i, -0.35 * dv * st.carbon(g) * x.output[*i] * x.mix[*i][*o] * x.pd[g] * WEEKS_PER_YEAR, "why.carbon"); } }
        s.industry(st.id.power[3], dv * y * 0.0006, "why.green_edge");
    } else if p == q.windfall_tax {
        s.firms(|f| { let last = f.profit_hist.last().copied().unwrap_or(0.0) as f64; -dv * (last - f.pnl_avg.profit().max(0.0) * 1.3).max(0.0) * 12.0 }, "why.taxes");
    } else if p == q.tariff_general {
        let v = c.econ.m.imports * dv;
        s.groups(|k| 0.35 + 0.65 * RICH[k], -v * 0.45, "why.dearer_shopping");
        let mut list: Vec<(f64, usize)> = (0..st.ng).filter(|g| st.storable[*g] && !st.illegal[*g]).map(|g| (c.econ.imports[g] * c.econ.price[g] * WEEKS_PER_YEAR * dv * 0.3, g)).collect();
        list.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        for (v, g) in list.into_iter().take(6) { s.makers(g, v, "why.less_competition"); }
    } else if p == q.foreign_ownership || p == q.capital_controls {
        let sign = if p == q.foreign_ownership { 1.0 } else { -1.0 };
        let list: Vec<FirmId> = c.firms.iter().filter(|f| !f.bankrupt && f.ownership == Ownership::Foreign).map(|f| f.id).collect();
        for f in list.into_iter().take(8) { s.push(EntityRef::Firm(f), sign * dv * 0.6, 0.0, "why.foreign_capital"); }
        s.push(EntityRef::Industry(c.id, IndustryId(st.id.i_finance as u16)), sign * dv * 0.4, 0.0, "why.foreign_capital");
        s.push(EntityRef::Group(c.id, 6), sign * dv * 0.2, 0.0, "why.foreign_capital");
    } else if p == q.minimum_wage {
        let more = crate::supply::bill(st, d, c, old[p], new[p]);
        s.firms(|f| -more[f.industry.i()] * f.pnl_avg.wages * 12.0, "why.labor_cost");
        let mut large = vec![0.0; st.ni];
        for f in c.firms.iter().filter(|f| !f.bankrupt) { large[f.industry.i()] += f.pnl_avg.wages; }
        let (mut paid, mut lost) = ([0.0; 10], [0.0; 10]);
        for (i, k) in more.iter().enumerate().filter(|v| st.sec[v.0] != Sec::Illegal) {
            let all = x.ind_avg[i].wages;
            for g in 0..10 { paid[g] += 12.0 * k * all * st.pay_to[i][0][g]; lost[g] += 12.0 * k * (all - large[i]).max(0.0) * st.own_to[st.sec[i] as usize][g]; }
        }
        for g in 0..10 { s.group(g, paid[g], "why.wages"); s.group(g, -lost[g], "why.labor_cost"); }
    } else if p == q.union_rights || p == q.labor_protection || p == q.working_week {
        let k = if p == q.working_week { -dv / 40.0 * 0.5 } else { 0.06 * dv };
        s.firms(|f| -k * f.pnl_avg.wages * 12.0 * 0.6, "why.labor_cost");
        s.group(6, -k * y * 0.02, "why.labor_cost");
    } else if p == q.subsidy_farming || p == q.subsidy_industry || p == q.subsidy_hightech || p == q.subsidy_renewables {
        let pick = |i: usize| if p == q.subsidy_farming { st.sec[i] == Sec::Agr } else if p == q.subsidy_renewables { i == st.id.power[3] } else if p == q.subsidy_hightech { d.industries[i].sector == "high" || d.industries[i].id == "software_ind" } else { matches!(d.industries[i].sector.as_str(), "heavy" | "light" | "mining") };
        let total: f64 = (0..st.ni).filter(|i| pick(*i)).map(|i| x.output[i]).sum::<f64>().max(1e-9);
        let mut v: Vec<(f64, usize)> = (0..st.ni).filter(|i| pick(*i)).map(|i| (dv * y * x.output[i] / total, i)).collect();
        v.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        for (v, i) in v.into_iter().take(6) { s.industry(i, v, "why.subsidy"); }
    } else if p == q.subsidy_energy {
        s.groups(|k| 0.7 + 0.3 * RICH[k], dv * y * 0.45, "why.cheaper_energy");
        for k in ["steelmaking", "aluminium_smelting", "cement_works", "petrochemicals", "fertilizer_plants"] { let i = d.industry(k).i(); s.industry(i, dv * y * 0.45 * x.output[i] / x.output.iter().sum::<f64>().max(1e-9) * 5.0, "why.cheaper_energy"); }
    } else if p == q.business_regulation || p == q.environment_regulation || p == q.antitrust {
        s.firms(|f| { let i = f.industry.i(); let k = if p == q.business_regulation { 0.006 } else if p == q.antitrust { 0.006 * (f.revenue_y / y * 100.0).min(2.0) } else if st.sec[i] == Sec::Mining || d.industries[i].sector == "heavy" || i == st.id.power[0] { 0.012 } else { 0.0 }; -dv * f.revenue_y * k }, "why.regulation");
        if p == q.business_regulation { s.push(EntityRef::Group(c.id, 6), -dv * 0.5, 0.0, "why.regulation"); }
    } else if p == q.nuclear_power {
        s.industry(st.id.power[2], dv * x.ind_avg[st.id.power[2]].revenue * 12.0 * 0.5, "why.nuclear");
        if x.output[st.id.power[2]] > 0.0 { s.price(st.id.electricity, -dv * 0.15, "why.dearer_energy"); }
    } else if p == q.mortgage_subsidy || p == q.down_payment_guarantee || p == q.down_payment || p == q.debt_service_limit {
        let k = if p == q.mortgage_subsidy { dv / 0.03 } else if p == q.down_payment_guarantee { 0.5 * dv } else if p == q.down_payment { -dv / 0.15 } else { dv / 0.2 };
        let lent = c.econ.x.homes.lent * 12.0;
        s.group(0, k * lent * 0.02, "why.reachable_homes");
        s.group(1, k * lent * 0.01, "why.reachable_homes");
        s.group(3, k * lent * 0.02, "why.reachable_homes");
        s.push(EntityRef::Group(c.id, 7), k * 0.15, 0.0, "why.reachable_homes");
        s.push(EntityRef::Group(c.id, 6), k * 0.12, 0.0, "why.homes_gain");
        s.push(EntityRef::Industry(c.id, IndustryId(st.id.i_construction as u16)), k * 0.3, k * lent * 0.2, "why.stronger_demand");
        s.push(EntityRef::Industry(c.id, IndustryId(st.id.i_finance as u16)), k * 0.2, k * lent * 0.02, "why.more_lending");
    } else if p == q.vacancy_tax {
        let v = dv * c.regions.iter().map(crate::housing::worth).sum::<f64>() * 0.08;
        for (g, a) in [(6usize, 0.5), (4, 0.25), (3, 0.15), (8, 0.1)] { s.group(g, -v * a, "why.homes_lose"); }
        for (g, a) in [(7u8, 8.0), (0, 3.0), (2, 4.0)] { s.push(EntityRef::Group(c.id, g), dv * a, 0.0, "why.reachable_homes"); }
        s.industry(st.id.i_real_estate, -v * 0.3, "why.homes_lose");
    } else if p == q.reserve_requirement {
        s.industry(st.id.i_finance, -dv * c.econ.loans * 0.12, "why.bank_rules");
        s.groups(|k| [0.1, 0.1, 0.1, 0.6, 0.9, 0.4, 1.4, 0.0, 0.1, 0.0][k], -dv * c.econ.loans * 0.06, "why.dear_credit");
    } else if p == q.export_conversion {
        let list = crate::money::touched(st, c, 0.2, 14);
        for (e, m, _) in list { if m > 0.0 && matches!(e, EntityRef::Firm(_)) { s.push(e, -dv * m * 0.8, 0.0, "why.seized_currency"); } }
        s.push(EntityRef::Group(c.id, 6), -dv * 0.15, 0.0, "why.seized_currency");
    } else if p == q.digital_currency {
        s.push(EntityRef::Industry(c.id, IndustryId(st.id.i_finance as u16)), -dv * 0.35, -dv * c.econ.loans * 0.01, "why.state_money");
        for (g, m) in [(6u8, -0.2), (7, -0.12), (4, -0.1)] { s.push(EntityRef::Group(c.id, g), dv * m, 0.0, "why.state_money"); }
    } else if p == q.fx_intervention || p == q.cb_independence || p == q.inflation_target {
        let looser = if p == q.inflation_target { dv * 4.0 } else if p == q.cb_independence { -dv * 0.25 } else { -dv * 0.1 };
        for (e, m, k) in crate::money::touched(st, c, looser * 0.3, 8) { s.push(e, m, 0.0, k); }
    } else if p == q.crypto_policy {
        s.push(EntityRef::Industry(c.id, IndustryId(st.id.i_finance as u16)), dv * 0.15, 0.0, "why.crypto_rules");
        s.push(EntityRef::Group(c.id, 7), dv * 0.15, 0.0, "why.crypto_rules");
    } else if p == q.drug_policy || p == q.organized_crime_focus || p == q.border_control || p == q.cannabis_legal || p == q.anticorruption {
        let k = if p == q.cannabis_legal { 0.4 } else if p == q.border_control || p == q.anticorruption { 0.35 } else { 0.7 };
        let list: Vec<(GangId, f64, f64)> = s.w.gangs.iter().filter(|g| p != q.cannabis_legal || g.goods.iter().any(|x| x.i() == st.id.cannabis)).filter_map(|g| g.presence.iter().find(|x| x.0 == c.id).map(|x| (g.id, x.1, g.revenue))).collect();
        for (g, share, rev) in list.into_iter().take(6) { s.push(EntityRef::Gang(g), -dv * k * (0.4 + share), -dv * k * rev * 12.0 * share * 0.3, "why.crackdown"); }
    } else if d.policies[p].unit == "gdp" {
        let mut v = vec![0.0; st.ng];
        calib::gov_demand(st, d, new, &crate::army::initial(st, d, c.id, new), |g, a, _| v[g] += a, |_, _, _| {});
        calib::gov_demand(st, d, old, &crate::army::initial(st, d, c.id, old), |g, a, _| v[g] -= a, |_, _, _| {});
        let mut b = vec![0.0; st.ng];
        calib::gov_demand(st, d, new, &crate::army::initial(st, d, c.id, new), |_, _, _| {}, |g, a, _| b[g] += a);
        calib::gov_demand(st, d, old, &crate::army::initial(st, d, c.id, old), |_, _, _| {}, |g, a, _| b[g] -= a);
        for g in 0..st.ng { let a = (v[g] + b[g]) * y; if a.abs() > 1e-6 * y { s.makers(g, a * 0.3, "why.state_orders"); } }
    } else if p == q.export_controls {
        for k in ["chip_ind", "advanced_chip_ind", "chip_tools_ind", "aerospace", "advanced_arms", "nuclear_fuel_ind"] { let i = d.industry(k).i(); let sold: f64 = d.industries[i].outputs.iter().map(|(g, _)| c.econ.exports[g.i()] * c.econ.price[g.i()]).sum::<f64>() * WEEKS_PER_YEAR; s.industry(i, -dv * sold * 0.12, "why.lost_market"); }
    } else if p == q.private_healthcare { s.push(EntityRef::Industry(c.id, IndustryId(st.id.i_health as u16)), dv * 0.3, 0.0, "why.new_market"); }
    else if p == q.alcohol_control { s.industry(d.industry("beverage_ind").i(), -dv * x.ind_avg[d.industry("beverage_ind").i()].revenue * 12.0 * 0.04, "why.regulation"); }
}

fn measure(s: &mut Sum, op: &LawOp) {
    let (st, d, c, w) = (s.st, s.d, s.c, s.w);
    let y = c.econ.m.gdp;
    match op {
        LawOp::Tariff { country, good, rate } => {
            let list: Vec<usize> = match good { Some(g) => d.find_good(g).map(|g| g.i()).into_iter().collect(), None => (0..st.ng).filter(|g| st.storable[*g] && !st.illegal[*g]).collect() };
            let from = country.as_ref().and_then(|k| d.find_country(k));
            let mut v: Vec<(f64, f64, usize)> = list.into_iter().map(|g| (match from { Some(e) => s.trade_value(c.id, e, g) * c.econ.m.fx, None => c.econ.imports[g] * c.econ.price[g] * WEEKS_PER_YEAR }, *rate, g)).collect();
            let total = s.barrier(&mut v, if good.is_some() { 1 } else { 10 });
            if let Some(e) = from { let them = w.country(e).econ.m.gdp / w.country(e).econ.m.fx * c.econ.m.fx; s.push(EntityRef::Country(e), -total * rate / them * 12.0 - 0.05, -total * rate, "why.tariff"); }
        }
        LawOp::Ratify { country } => if let Some(e) = d.find_country(country) {
            let bans = crate::trade::Bans::new(d, w);
            let general = d.policy("tariff_general");
            let goods = || (0..st.ng).filter(|g| st.storable[*g] && !st.illegal[*g]);
            let mut bought: Vec<(f64, f64, usize)> = goods().map(|g| (s.trade_value(c.id, e, g) * c.econ.m.fx, -bans.duty(c.policy(general), c.id.i(), e.i(), g, st.food[g]), g)).collect();
            let sold: Vec<(f64, usize)> = goods().map(|g| (s.trade_value(e, c.id, g) * c.econ.m.fx * bans.duty(w.country(e).policy(general), e.i(), c.id.i(), g, st.food[g]), g)).filter(|v| v.0 > 0.0).collect();
            s.barrier(&mut bought, 10);
            for (gain, g) in sold { s.makers(g, gain * 0.35, "why.new_market"); }
            s.regions();
        },
        LawOp::Embargo { country, good, on } => if let Some(o) = d.find_country(country) { s.cut(o, good.as_ref().and_then(|g| d.find_good(g)).map(|g| g.i()), if *on { 1.0 } else { -1.0 }); },
        LawOp::ExportBan { good, on } => if let Some(g) = d.find_good(good) {
            let g = g.i();
            let sign = if *on { 1.0 } else { -1.0 };
            let sold = c.econ.exports[g] * c.econ.price[g] * WEEKS_PER_YEAR;
            s.makers(g, -sold * 0.3 * sign, "why.lost_market");
            s.price(g, -(sold / (c.econ.demand[g] * c.econ.price[g] * WEEKS_PER_YEAR).max(1e-9)).min(0.4) * 0.5 * sign, "why.cheaper_supplies");
        },
        LawOp::Subsidy { industry, rate } => if let Some(i) = d.find_industry(industry) {
            let i = i.i();
            let old = c.measures.iter().find_map(|m| match &m.op { LawOp::Subsidy { industry: k, rate } if k == industry => Some(*rate), _ => None }).unwrap_or(0.0);
            s.industry(i, (rate - old) * c.econ.x.ind_avg[i].revenue * 12.0, if *rate >= old { "why.subsidy" } else { "why.levy" });
        },
        LawOp::GoodLegality { good, legal } => if let Some(g) = d.find_good(good) {
            let g = g.i();
            let value = c.econ.x.dem[g] * c.econ.price[g] * WEEKS_PER_YEAR;
            if st.illegal[g] {
                let list: Vec<(GangId, f64)> = w.gangs.iter().filter(|x| x.goods.iter().any(|y| y.i() == g)).filter_map(|x| x.presence.iter().find(|p| p.0 == c.id).map(|p| (x.id, p.1))).collect();
                for (id, k) in list.into_iter().take(8) { s.push(EntityRef::Gang(id), if *legal { -0.5 } else { 0.2 } * (0.4 + k), 0.0, "why.legal_market"); }
            } else if !legal { s.makers(g, -value * 0.4, "why.banned"); s.price(g, 0.3, "why.banned"); } else { s.makers(g, value * 0.3, "why.legal_market"); }
        },
        LawOp::PriceControl { good, max_price } => if let Some(g) = d.find_good(good) {
            let g = g.i();
            let price = c.econ.price[g];
            let gap = max_price.map_or(0.0, |m| (1.0 - m / price.max(1e-9)).max(0.0));
            let turnover = c.econ.x.dem[g] * price * WEEKS_PER_YEAR;
            s.makers(g, -gap * turnover, "why.price_cap");
            s.price(g, -gap, "why.price_cap_gain");
        },
        LawOp::Nationalize { firm, compensation } => if let Some(f) = c.firms.get(firm.idx()) {
            let v = crate::act::value(f);
            s.push(EntityRef::Firm(*firm), -1.0 + 0.6 * compensation, -(1.0 - compensation) * v, "why.nationalize");
            s.push(EntityRef::Group(c.id, 6), -0.35 * (1.0 - 0.6 * compensation), 0.0, "why.nationalize");
            s.push(EntityRef::Industry(c.id, f.industry), -0.4 * (1.0 - 0.6 * compensation), 0.0, "why.nationalize");
            for (o, k) in &f.owners { match o { EntityRef::Country(_) => {} EntityRef::Firm(x) if x.country() != c.id => { s.push(*o, -(1.0 - compensation) * k, -(1.0 - compensation) * v * k, "why.nationalize"); s.push(EntityRef::Country(x.country()), -(1.0 - compensation) * 0.4, 0.0, "why.nationalize"); } _ => s.push(*o, -(1.0 - compensation) * (0.3 + k).min(1.0), -(1.0 - compensation) * v * k, "why.nationalize") } }
            s.push(EntityRef::Group(c.id, 0), 0.08, 0.0, "why.state_jobs");
        },
        LawOp::Privatize { firm, share } => if let Some(f) = c.firms.get(firm.idx()) {
            s.push(EntityRef::Firm(*firm), 0.2 * share, 0.0, "why.privatize");
            s.push(EntityRef::Group(c.id, 6), 0.25 * share, crate::act::value(f) * share * 0.1, "why.privatize");
            s.push(EntityRef::Group(c.id, 5), -0.2 * share, 0.0, "why.state_jobs");
            s.push(EntityRef::Group(c.id, 0), -(f.workers / c.econ.x.labor_force.max(1e-9) * 8.0).min(0.3) * share, 0.0, "why.state_jobs");
        },
        LawOp::Program { kind, target, budget, .. } => {
            let v = budget * y;
            let to: &[(&str, f64)] = match kind.as_str() { "stem_women" | "stem" | "vocational" => &[("education_ind", 0.3)], "health" | "anti_drug" | "family" | "veterans" => &[("healthcare_ind", 0.3)], "housing" | "jobs" => &[("construction_ind", 0.35)], "culture" | "patriotism" => &[("media_ind", 0.35)], "digital" => &[("telecom_ind", 0.15), ("software_ind", 0.15)], _ => &[("public_ind", 0.2)] };
            for (k, a) in to { s.industry(d.industry(k).i(), v * a, "why.state_orders"); }
            if let Some(i) = d.find_industry(target) { s.industry(i.i(), v * 0.3, "why.state_orders"); }
            let (share, to) = st.programmes.reach(c, kind);
            if share > 0.0 { s.groups(|k| to[k], v * share, "why.programme"); }
        }
        LawOp::CancelProgram { name } => if let Some(LawOp::Program { target, budget, .. }) = c.measures.iter().map(|m| &m.op).find(|o| matches!(o, LawOp::Program { name: n, .. } if n == name)) { if let Some(i) = d.find_industry(target) { s.industry(i.i(), -budget * y * 0.3, "why.state_orders"); } },
        _ => {}
    }
}
