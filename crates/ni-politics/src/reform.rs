use ni_core::{prelude::*, statute, tail::{RICH, Tails}};
use std::collections::BTreeMap;

pub const ILLICIT: [&str; 7] = ["opiates", "cocaine", "cannabis", "synthetic_drugs", "illicit_arms", "contraband", "counterfeits"];
const WORKING: [bool; 10] = [true, true, true, true, true, true, true, false, false, false];

#[derive(Clone, Debug, Default)]
pub struct Part { pub effects: BTreeMap<String, f64>, pub mood: [f64; 10], pub yearly: f64, pub black: f64 }
impl Part {
    fn add(&mut self, k: &str, v: f64) { if v.abs() > 1e-9 { *self.effects.entry(k.into()).or_default() += v; } }
    pub fn join(&mut self, o: &Part, k: f64) {
        for (a, v) in &o.effects { self.add(a, v * k); }
        for i in 0..10 { self.mood[i] += o.mood[i] * k; }
        self.yearly += o.yearly * k;
        self.black += o.black * k;
    }
    pub fn empty(&self) -> bool { self.effects.values().all(|x| x.abs() < 5e-4) && self.mood.iter().all(|x| x.abs() < 1e-3) && self.yearly.abs() < 1e-9 }
}

#[derive(Clone, Debug, Default)]
pub struct Crowd { pub size: [f64; 10], pub income: [f64; 10], pub mean: f64, pub all: f64, pub gdp: f64 }
impl Crowd {
    pub fn of(c: &Country) -> Self {
        let mut x = Crowd { gdp: c.econ.m.gdp.max(1e-6), ..Default::default() };
        for r in &c.regions { for (k, g) in r.groups.iter().enumerate().take(10) { x.size[k] += g.size; x.income[k] += g.income.max(0.0) * g.size; } }
        x.all = x.size.iter().sum::<f64>().max(1e-9);
        let sum: f64 = x.income.iter().sum();
        for k in 0..10 { x.income[k] /= x.size[k].max(1e-9); }
        x.mean = sum / x.all;
        if x.mean <= 1e-9 {
            let guess = x.gdp * 0.55 / 12.0 * 1000.0 / x.all;
            x.income = [0.9, 0.7, 0.75, 1.3, 1.8, 1.1, 2.6, 0.35, 0.6, 0.35].map(|k| k * guess);
            x.mean = guess;
        }
        x
    }
    fn rich(&self, k: usize) -> f64 { self.income[k] / self.mean.max(1e-9) }
}

pub fn reach(d: &InstitutionDef, s: &Setup, x: &Crowd) -> [f64; 10] {
    let nominal = matches!(d.funding, Funding::Pocket) && matches!(s.provider, Provider::State | Provider::Local);
    std::array::from_fn(|k| {
        let rich = x.rich(k);
        let buys = (1.0 - (-1.1 * rich.powf(1.3)).exp()).clamp(0.03, 0.97);
        let insured = (1.25 * rich / (rich + 0.45)).clamp(0.05, 0.96);
        if s.provider == Provider::Nobody { return (0.04 + 0.2 * (rich - 0.6).max(0.0)).min(0.4); }
        let allowed = match s.access {
            Access::All => 1.0, Access::Citizens => 0.97,
            Access::Insured => if WORKING[k] { 0.98 } else if k == 9 { 0.6 } else { 0.92 },
            Access::Workers => if WORKING[k] { 0.97 } else if k == 8 { 0.93 } else { 0.25 },
            Access::Poor => if rich < 0.55 || k == 9 { 0.97 } else { (0.9 - 0.7 * (rich - 0.55)).clamp(0.05, 0.9) },
        };
        let paid = match s.funding { Funding::Taxes | Funding::Contributions => allowed, Funding::Insurance => if s.access == Access::Poor { insured.max(allowed * 0.85) } else if s.access == Access::All { insured.max(0.88) } else { insured }, Funding::Pocket => if nominal { allowed * (0.75 + 0.25 * buys) } else if s.access == Access::Poor { buys.max(allowed * 0.8) } else { buys } };
        let private = if s.access == Access::Poor && s.funding != Funding::Pocket { buys * 0.9 } else { 0.0 };
        paid.max(private) * s.scope.min(1.0)
    })
}
pub fn quality(c: &Country, data: &GameData, d: &InstitutionDef, s: &Setup) -> f64 {
    let p = |k: &str| data.find_policy(k).map_or(0.5, |i| c.policy(i));
    let honest = c.honesty();
    match s.provider {
        Provider::State => 1.0, Provider::Local => 0.96 + 0.1 * p("decentralization"), Provider::Nonprofit => 0.95, Provider::Nobody => 0.6,
        Provider::Firms => 1.0 + d.market * (0.6 + 0.8 * p("antitrust")) - if s.funding.public() { 0.16 * (1.0 - honest) } else { 0.0 },
    }
}
trait Public { fn public(self) -> bool; }
impl Public for Funding { fn public(self) -> bool { matches!(self, Funding::Taxes | Funding::Contributions) } }

pub fn service(d: &InstitutionDef, covered: &[f64; 10], quality: f64, x: &Crowd) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for k in 0..10 { let w = x.size[k] * d.need[k]; s += w * covered[k]; n += w; }
    s / f64::max(n, 1e-9) * quality
}
fn institution_part(d: &InstitutionDef, covered: &[f64; 10], quality: f64, base: f64, usual: &[f64; 10], x: &Crowd) -> Part {
    let mut out = Part::default();
    let loss = if base > 0.02 { 1.0 - service(d, covered, quality, x) / base } else { -service(d, covered, quality, x) };
    let k = if loss < 0.0 { (loss * 0.6).max(-0.6) } else { loss.min(1.0) };
    for (ch, v) in &d.loss { out.add(ch, v * k); }
    let top = d.need.iter().copied().fold(0.0, f64::max).max(1e-9);
    for g in 0..10 { let gone = usual[g] - covered[g] * quality; out.mood[g] = -0.3 * d.weight * d.need[g] / top * if gone < 0.0 { 0.5 * gone } else { gone }; }
    out
}

fn ramp(months: i32, age: Option<i32>) -> f64 { match age { Some(a) if months > 0 => (a as f64 / months as f64).clamp(0.0, 1.0), _ => 1.0 } }
fn fade(age: Option<i32>) -> f64 { age.map_or(1.0, |a| 0.35 + 0.65 * (-(a.max(0) as f64) / 60.0).exp()) }

fn good_share(c: &Country, g: GoodId, gdp: f64) -> f64 { let i = g.i(); let v = c.econ.demand.get(i).copied().unwrap_or(0.0) * c.econ.price.get(i).copied().unwrap_or(1.0) * WEEKS_PER_YEAR / gdp; if v > 1e-6 { v.min(0.12) } else { 0.008 } }
fn craving(good: &str) -> f64 { match good { "alcohol" => 0.8, "cigarettes" => 0.75, "meat_dairy" | "cars" => 0.85, "opiates" | "cocaine" | "synthetic_drugs" => 0.5, "cannabis" => 0.65, "small_arms" => 0.3, "media" | "motor_fuels" | "coffee_cocoa" | "pharmaceuticals" => 0.8, _ => 0.4 } }

pub fn guard(c: &Country) -> f64 { c.institutions.list.get("police").map_or(1.0, |i| if i.base > 0.02 && i.service > 0.0 { (i.service / i.base).clamp(0.05, 1.3) } else { 1.0 }) }

pub fn grip(c: &Country, enforcement: f64, penalty: Penalty) -> f64 { (enforcement * (0.45 + 0.55 * penalty.weight()) * (0.4 + 0.6 * guard(c))).clamp(0.0, 1.0) }

pub fn firms_of<'a>(c: &'a Country, data: &GameData, industry: &str) -> Vec<&'a Firm> { data.find_industry(industry).map_or(vec![], |i| c.firms.iter().filter(|f| f.industry == i && !f.bankrupt).collect()) }

pub fn levy_weights(m: &MatterDef, who: &str, x: &Crowd) -> [f64; 10] {
    let mut v = by_group(&m.payers);
    if v.iter().all(|z| *z <= 0.0) && m.firms.is_empty() { v = [1.0; 10]; }
    match who {
        "" => {}
        "rich" => for k in 0..10 { v[k] = if x.rich(k) > 1.25 { v[k].max(0.5) * x.rich(k) } else { 0.0 } },
        "poor" => for k in 0..10 { v[k] = if x.rich(k) < 0.7 { v[k].max(0.5) } else { 0.0 } },
        g => if let Some(i) = GroupKind::ALL.iter().position(|z| z.id() == g) { for (k, z) in v.iter_mut().enumerate() { *z = if k == i { z.max(0.5) } else { 0.0 }; } },
    }
    v
}
pub fn levy_yield(c: &Country, _: &GameData, m: &MatterDef, rate: f64, amount: f64, x: &Crowd) -> f64 {
    let honest = c.honesty();
    let office = c.institutions.list.get("tax_office").map_or(1.0, |i| if i.base > 0.02 && i.service > 0.0 { (i.service / i.base).clamp(0.05, 1.05) } else { 1.0 });
    let comply = (0.55 + 0.4 * honest) * office;
    let people = c.population();
    if m.take > 0.0 && rate > 0.0 { m.take * x.gdp * rate * (-m.avoid * rate * 2.0).exp() * comply }
    else if amount > 0.0 {
        let units = if m.count > 0.0 { m.count * people } else { m.take * x.gdp * 1000.0 / (x.mean * 12.0).max(1e-9) * 0.1 };
        let burden = amount / (x.mean * 12.0).max(1e-9);
        amount * units / 1000.0 * (-1.5 * burden).exp() * comply
    } else if rate > 0.0 { let price = x.mean * 12.0 * m.amount.max(0.002) * 5.0; price * rate * m.count * people / 1000.0 * comply } else { 0.0 }
}
pub fn eligible(c: &Country, m: &MatterDef, condition: &str, x: &Crowd) -> [f64; 10] {
    if m.id == "newborn" {
        let births: f64 = c.regions.iter().map(|r| r.pop.births_y).sum::<f64>() / 12.0;
        let w = [1.0, 0.8, 1.0, 1.1, 1.1, 1.0, 0.8, 0.2, 0.0, 0.8];
        let n: f64 = (0..10).map(|k| w[k] * x.size[k]).sum::<f64>().max(1e-9);
        return std::array::from_fn(|k| births * w[k] * x.size[k] / n);
    }
    let e = by_group(&m.eligible);
    std::array::from_fn(|k| {
        let cut = match condition { "work" => if WORKING[k] { 1.0 } else if k == 9 { 0.35 } else { 0.05 }, "poor" => if x.rich(k) < 0.7 { 0.95 } else { 0.08 }, "school" => 0.85, "children" => 0.4, "vaccinated" => 0.75, "resident" => 0.94, _ => 1.0 };
        e[k] * cut * x.size[k]
    })
}

pub fn severity(c: &Country, m: &MatterDef, min: Option<f64>, max: Option<f64>) -> f64 {
    if m.unit == "none" { return 1.0; }
    let v = if m.side == "min" { min.or(max) } else { max.or(min) }.unwrap_or(m.default);
    let free = if m.id == "seats" { c.politics.seats_total as f64 } else { m.free };
    let strict = if m.id == "seats" { free * 0.2 } else { m.strict };
    if (free - strict).abs() < 1e-9 { return 1.0; }
    let k = if free / strict.max(1e-9) > 6.0 { (free / v.max(1e-6)).ln() / (free / strict.max(1e-3)).ln() } else { (v - free) / (strict - free) };
    k.clamp(0.0, 1.4)
}

pub fn brick(c: &Country, data: &GameData, x: &Crowd, op: &LawOp, age: Option<i32>) -> Part {
    let mut out = Part::default();
    let honest = c.honesty();
    let guess = if age.is_none() { 1.0 } else { 0.0 };
    match op {
        LawOp::Ban { subject, on: true, penalty: penalty @ (Penalty::Spared | Penalty::Prescribed), .. } if ILLICIT.contains(&subject.as_str()) => {
            let mild = if *penalty == Penalty::Spared { 0.3 } else { 0.5 } * if subject == "cannabis" { 0.3 } else { 1.0 };
            for k in 0..10 { out.mood[k] = 0.05 * mild * [-0.7, -1.2, -0.6, -0.5, 0.1, -0.5, -0.3, 0.7, -1.6, 0.2][k] * fade(age); }
        }
        LawOp::Ban { subject, on: true, penalty, enforcement, months, .. } => {
            let (g, up, old) = (grip(c, *enforcement, *penalty), ramp(*months, age), fade(age));
            if let Some(good) = data.find_good(subject) {
                let (want, share) = (craving(subject), good_share(c, good, x.gdp));
                let big = (share / 0.012).powf(0.4).clamp(0.4, 2.0);
                let black = want * (1.0 - 0.75 * g) * up;
                let obey = (1.0 - black) * up;
                out.black = black * share * x.gdp * 1.6;
                out.add("crime", 0.075 * black * big);
                out.add("corruption", 0.07 * black * big * (1.2 - honest));
                out.add("trust", -0.03 * want * big * up);
                match subject.as_str() { "alcohol" => out.add("crime", -0.02 * obey), "meat_dairy" => out.add("health", -0.015 * obey), "pharmaceuticals" => out.add("health", -0.2 * obey), "cars" => { out.add("health", 0.012 * obey); } "small_arms" => out.add("crime", -0.02 * obey), _ => {} }
                if !ILLICIT.contains(&subject.as_str()) { for k in 0..10 { out.mood[k] = -(want * 0.09 * big).min(0.28) * (0.5 + 0.5 * g) * old * up * [1.2, 1.2, 1.0, 1.0, 1.0, 0.9, 1.2, 1.1, 0.7, 1.1][k]; } }
            } else if let Some(m) = data.book.matter("ban", subject).filter(|m| m.share > 0.0) {
                let who = m.covers(&c.iso3);
                let caught = g * m.visible;
                for (k, v) in &m.effects { out.add(k, v * who * caught * up); }
                let harsh = 0.7 + 0.6 * penalty.weight();
                out.add("trust", -0.35 * who * harsh * up - 0.006);
                out.add("cohesion", (-0.3 * who.sqrt() * (0.4 + 0.6 * caught) * harsh - 0.01) * up);
                out.add("crime", 0.05 * who * (1.0 - caught) * up);
                out.add("corruption", 0.04 * who * (1.2 - honest) * up);
                out.add("strikes", 0.25 * who * harsh * up);
                for k in 0..10 { let civic = [0.01, 0.005, 0.015, 0.025, 0.06, 0.03, 0.02, 0.07, 0.005, 0.015][k]; out.mood[k] = -(1.1 * who * harsh + civic).min(1.0) * fade(age) * up; }
            } else if let Some(m) = data.book.matter("ban", subject) {
                let black = m.demand * (1.0 - 0.8 * g) * up;
                for (k, v) in &m.effects { out.add(k, v * (1.0 - 0.6 * black) * up); }
                out.add("crime", 0.03 * black * m.demand);
                out.add("corruption", 0.03 * black * m.demand * (1.2 - honest));
                let v = by_group(&m.groups);
                for k in 0..10 { out.mood[k] = v[k] * (0.55 + 0.45 * g) * old * up; }
                if penalty.weight() > 0.7 && m.demand > 0.15 { out.add("trust", -0.02 * penalty.weight()); }
            }
        }
        LawOp::Ban { subject, on: false, .. } | LawOp::GoodLegality { good: subject, legal: true } if ILLICIT.contains(&subject.as_str()) && !(subject == "cannabis" && data.find_policy("cannabis_legal").is_some_and(|p| c.policy(p) > 0.5)) => {
            let hard = if subject == "cannabis" { 0.3 } else { 1.0 };
            out.add("health", -0.022 * if subject == "cannabis" { trade_rules(data).harm } else { 1.0 });
            out.add("crime", -0.02 * craving(subject));
            out.add("corruption", -0.012);
            for k in 0..10 { out.mood[k] = 0.05 * hard * [-0.7, -1.2, -0.6, -0.5, 0.1, -0.5, -0.3, 0.7, -1.6, 0.2][k] * fade(age); }
        }
        LawOp::Ban { subject, on: false, .. } => if let Some(m) = data.book.matter("ban", subject).filter(|m| m.start > 0.0) { for (k, v) in &m.effects { out.add(k, -0.5 * v); } },
        LawOp::Limit { matter, on: true, min, max, months, .. } => if let Some(m) = data.book.matter("limit", matter) {
            let k = severity(c, m, *min, *max) * ramp(*months, age);
            for (ch, v) in &m.effects { out.add(ch, v * k); }
            let v = by_group(&m.groups);
            for g in 0..10 { out.mood[g] = v[g] * k * fade(age); }
        },
        LawOp::Levy { base, rate, above, .. } if base == "wealth" || base == "incomes" => {
            let t = Tails::of(data);
            let (gdp, people) = (x.gdp, x.all);
            let (due, share) = if base == "wealth" {
                let at = |floor: f64| t.wealth(gdp, people, floor);
                let usual = t.wealth_floor(c, gdp, people);
                let b = at(if *above > 0.0 { *above } else { usual });
                let r = rate.min(0.05);
                (r * (1.0 - t.wealth_lost(r)) * (b.money - at(usual).money), b.people)
            } else {
                let b = t.incomes(gdp, people, c.econ.m.gini, t.income_floor(*above, gdp, people));
                let usual = c.policy(data.policy("income_tax_high"));
                ((rate - usual).max(0.0) * (1.0 - t.income_lost(*rate, usual, b.alpha)) * b.money, b.people)
            };
            out.yearly = due;
            if *rate > 0.0 { for g in 0..10 { out.mood[g] = -(0.3 * share * RICH[g].powf(1.5)).min(0.1) * guess; } }
        }
        LawOp::Levy { base, who, rate, amount, .. } => if let Some(m) = data.book.matter("levy", base) {
            let y = levy_yield(c, data, m, *rate, *amount, x);
            out.yearly = y;
            let k = if m.rate > 0.0 && *rate > 0.0 { (rate / m.rate).clamp(0.1, 2.5) } else if m.amount > 0.0 && *amount > 0.0 { (amount / (m.amount * x.mean * 12.0).max(1e-9)).clamp(0.1, 2.5) } else { 1.0 }.sqrt();
            if y > 0.0 { for (ch, v) in &m.effects { out.add(ch, v * k); } }
            let v = levy_weights(m, who, x);
            let n: f64 = (0..10).map(|g| v[g] * x.size[g]).sum::<f64>().max(1e-9);
            let home = if m.firms.is_empty() || !who.is_empty() { 1.0 } else if m.payers.is_empty() { 0.0 } else { 0.5 };
            if home > 0.0 { for g in 0..10 { let each = y * home * v[g] / n * 1000.0 / 12.0; out.mood[g] = -(1.6 * each / x.income[g].max(1e-9)).min(0.3) * guess - if v[g] > 0.0 { 0.004 } else { 0.0 }; } }
            if !m.firms.is_empty() { out.mood[6] -= (y / x.gdp * 8.0).min(0.08) * guess; }
        },
        LawOp::Benefit { who, amount, condition, .. } if *amount > 0.0 => if let Some(m) = data.book.matter("benefit", who) {
            let e = eligible(c, m, condition, x);
            out.yearly = -amount * e.iter().sum::<f64>() * 12.0 / 1000.0;
            let k = (amount / (m.amount * x.mean).max(1e-9)).clamp(0.05, 2.5).sqrt();
            for (ch, v) in &m.effects { out.add(ch, v * k); }
            if condition == "work" { out.add("crime", 0.004); }
            if condition == "vaccinated" { out.add("health", 0.012 * k); }
            for g in 0..10 { let share = (e[g] / x.size[g].max(1e-9)).min(1.0); out.mood[g] = (0.9 * amount * share / x.income[g].max(1e-9)).min(0.28) * guess; }
        },
        LawOp::IndustryRule { industry, rule, compensation, .. } => {
            let own: f64 = firms_of(c, data, industry).iter().map(|f| f.revenue_y).sum::<f64>() / x.gdp;
            let big = (own * 12.0).clamp(0.25, 1.3);
            let (corrupt, trust, e, w) = match rule { Rule::Monopoly => (0.03, -0.01, -0.07, 0.01), Rule::State => (0.02, -0.03 * (1.0 - compensation), -0.06 - 0.08 * (1.0 - compensation), 0.015), Rule::Licensed => (0.012, 0.004, -0.03, 0.0), Rule::Open => (-0.006, -0.002, 0.03, -0.005), Rule::Private => (0.008, -0.004, 0.02, -0.02), Rule::Closed => (0.01, -0.02, -0.09, -0.05), Rule::Normal => (0.0, 0.0, 0.0, 0.0) };
            out.add("corruption", corrupt * big);
            out.add("trust", trust * big);
            out.mood[6] = e * big * fade(age);
            out.mood[0] = w * big * fade(age);
        }
        LawOp::Amnesty { who, share, months } => if age.is_none() {
            let p = &c.society.prisons;
            let r = prison_rules(data);
            let (held, wait) = p.touched(r, who, *share, *months);
            let gone: f64 = held.iter().chain(&wait).sum();
            let more = c.society.crime * r.jump(p, who, *share, *months).exp_m1();
            out.add("crime", more);
            out.yearly = r.keep * gone * 1e-5 * x.gdp;
            let (fear, glad) = r.feeling(p, more, &held);
            for k in 0..10 { out.mood[k] = fear * r.fear_groups[k] + glad * r.glad_groups[k]; }
        },
        LawOp::Declaration { on: true, .. } => { let k = age.map_or(1.0, |a| (-(a.max(0) as f64) / 8.0).exp()); for (g, v) in [(1, 0.01), (8, 0.012), (4, -0.004), (0, 0.005)] { out.mood[g] = v * k; } }
        _ => {}
    }
    out
}

fn twin(c: &Country, op: &LawOp) -> Option<LawOp> {
    c.measures.iter().map(|m| &m.op).find(|o| match (o, op) {
        (LawOp::Ban { subject: a, label: x, .. }, LawOp::Ban { subject: b, label: y, .. }) | (LawOp::Limit { matter: a, label: x, .. }, LawOp::Limit { matter: b, label: y, .. }) => a == b && (x == y || a != "other" && (x.is_empty() || y.is_empty())),
        (LawOp::Levy { base: a, label: x, who: g, .. }, LawOp::Levy { base: b, label: y, who: h, .. }) => a == b && g == h && (a != "other" || x == y),
        (LawOp::Benefit { who: a, label: x, .. }, LawOp::Benefit { who: b, label: y, .. }) => a == b && x == y,
        (LawOp::IndustryRule { industry: a, .. }, LawOp::IndustryRule { industry: b, .. }) => a == b,
        (LawOp::Declaration { matter: a, label: x, .. }, LawOp::Declaration { matter: b, label: y, .. }) => a == b && x == y,
        _ => false,
    }).cloned()
}
pub fn outlook(c: &Country, data: &GameData, x: &Crowd, op: &LawOp) -> Part {
    let mut out = Part::default();
    match op {
        LawOp::Institution { institution, .. } => {
            let (Some(i), Some(d)) = (c.institutions.list.get(institution), data.book.institution(institution)) else { return out };
            let new = statute::change(i.now, op);
            if new == i.now { return out; }
            let was = reach(d, &i.now, x);
            let q0 = quality(c, data, d, &i.now);
            let (base, usual) = if i.base > 0.0 { (i.base, i.usual) } else { (service(d, &was, q0, x), was.map(|z| z * q0)) };
            out.join(&institution_part(d, &reach(d, &new, x), quality(c, data, d, &new), base, &usual, x), 1.0);
            out.join(&institution_part(d, &was, q0, base, &usual, x), -1.0);
            if let LawOp::Institution { compensation, months, .. } = op { if *compensation > 0.0 { out.yearly -= claim(c, data, d, i.now, new, x) * compensation / (*months).max(24) as f64 * 12.0; } }
        }
        LawOp::GoodLegality { .. } => {}
        _ => { out.join(&brick(c, data, x, op, None), 1.0); if let Some(o) = twin(c, op) { out.join(&brick(c, data, x, &o, None), -1.0); } }
    }
    out
}
pub fn outlooks(c: &Country, data: &GameData, ops: &[LawOp]) -> Part {
    let mut out = Part::default();
    if !ops.iter().any(is_brick) { return out; }
    let x = Crowd::of(c);
    for op in ops { out.join(&outlook(c, data, &x, op), 1.0); }
    out
}
pub fn is_brick(op: &LawOp) -> bool { matches!(op, LawOp::Institution { .. } | LawOp::IndustryRule { .. } | LawOp::Ban { .. } | LawOp::Levy { .. } | LawOp::Benefit { .. } | LawOp::Limit { .. } | LawOp::Declaration { .. } | LawOp::Amnesty { .. }) }

pub fn chaos(p: &Part) -> f64 {
    let e = |k: &str| p.effects.get(k).copied().unwrap_or(0.0);
    (1.3 * e("crime").max(0.0) - 1.3 * e("health").min(0.0) - 1.1 * e("education").min(0.0) + 0.7 * e("corruption").max(0.0) - 0.8 * e("trust").min(0.0) - 0.5 * e("cohesion").min(0.0)).clamp(0.0, 1.5)
}

pub fn claim(c: &Country, data: &GameData, d: &InstitutionDef, old: Setup, new: Setup, x: &Crowd) -> f64 {
    let lost = (old.public() - new.public()).max(0.0) * if new.provider == Provider::Nobody || new.funding != old.funding { 1.0 } else { 0.5 };
    if lost <= 0.0 { return 0.0; }
    let yearly = match &d.spend {
        Some((p, k)) => { let i = data.policy(p); let v = c.policy(i); if data.policies[i.i()].unit == "gdp" { v * k * x.gdp } else { v * k * x.size[8] * x.income[..7].iter().zip(&x.size).map(|(a, b)| a * b).sum::<f64>() / x.size[..7].iter().sum::<f64>().max(1e-9) * 12.0 / 1000.0 } }
        None => 0.002 * x.gdp,
    };
    yearly * lost * if d.id == "pensions" { 7.0 } else { 0.6 }
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let (data, date, start) = (ctx.data, w.date, w.settings.start);
    let co = w.country_mut(c);
    if co.institutions.list.is_empty() { co.institutions = statute::start(data, &co.iso3, &co.policies, start); }
    let mut phases = std::mem::take(&mut co.institutions.phases);
    phases.retain(|f| {
        let t = (date.months_since(f.since) as f64 / f.months.max(1) as f64).clamp(0.0, 1.0);
        if let Some(p) = data.find_policy(&f.policy) { co.policies[p.i()] = f.from + (f.to - f.from) * t; }
        t < 1.0
    });
    co.institutions.phases = phases;
    let x = Crowd::of(co);
    let mut total = Part::default();
    let mut reasons: Vec<(String, f64, Option<CauseId>)> = vec![];
    let pay = data.find_policy("public_wages").map_or(1.0, |p| co.policy(p));
    let mut list = std::mem::take(&mut co.institutions.list);
    for d in &data.book.institutions {
        let Some(i) = list.get_mut(&d.id) else { continue };
        if d.id == "health" && i.cause.is_none() {
            let private = data.find_policy("private_healthcare").map_or(0.0, |p| co.policy(p));
            if private >= 0.8 && matches!(i.now.provider, Provider::State | Provider::Local) { i.before = Some(i.now); i.now.provider = Provider::Firms; i.since = date; i.disorder = 0.3; }
            else if private <= 0.08 && i.now.provider == Provider::Firms { i.before = Some(i.now); i.now.provider = Provider::State; i.since = date; i.disorder = 0.3; }
        }
        let mut cover = reach(d, &i.now, &x);
        let mut q = quality(co, data, d, &i.now);
        if let (Some(old), Some(until)) = (i.before, i.until) {
            let span = until.months_since(i.since).max(1) as f64;
            let t = (date.months_since(i.since) as f64 / span).clamp(0.0, 1.0);
            let was = reach(d, &old, &x);
            for k in 0..10 { cover[k] = was[k] + (cover[k] - was[k]) * t; }
            q = quality(co, data, d, &old) * (1.0 - t) + q * t;
            if t >= 1.0 { i.until = None; }
        }
        if i.base <= 0.0 { i.usual = cover.map(|z| z * q); i.base = service(d, &cover, q, &x); }
        i.disorder = (i.disorder * 0.94).max(0.0);
        i.quality = q * (1.0 - 0.35 * i.disorder);
        i.covered = cover;
        i.service = service(d, &cover, i.quality, &x);
        let part = institution_part(d, &cover, i.quality, i.base, &i.usual, &x);
        for k in 0..10 { i.usual[k] += (cover[k] * i.quality - i.usual[k]) / 96.0; }
        let staff = d.staff * co.population() * match i.now.provider { Provider::Nobody => 0.0, Provider::Firms => 0.85, _ => 1.0 } * i.now.scope;
        if i.staff <= 0.0 && i.cause.is_none() { i.staff = staff; } else { i.staff += (staff - i.staff) / 9.0; }
        let morale = 0.6 + if matches!(i.now.provider, Provider::State | Provider::Local) { 0.3 * (pay - 1.0) } else { 0.0 } - 0.45 * i.disorder;
        i.morale += (morale.clamp(0.0, 1.0) - i.morale) * 0.1;
        let right = if d.guaranteed { 1.0 } else { 0.4 } * i.now.public().min(1.0);
        i.vested += (right - i.vested) / 120.0;
        let weight = chaos(&part) + part.mood.iter().zip(&x.size).map(|(m, s)| m.abs() * s).sum::<f64>() / x.all;
        if weight > 0.004 { reasons.push((format!("institution.{}", d.id), part.mood.iter().zip(&x.size).map(|(m, s)| m * s).sum::<f64>() / x.all, i.cause)); }
        total.join(&part, 1.0);
    }
    co.institutions.list = list;
    let measures = co.measures.clone();
    let (mut flows, mut black): (BTreeMap<String, f64>, BTreeMap<String, f64>) = Default::default();
    for m in &measures {
        let weak = crate::powers::regions::resistance(co, m.cause);
        let op = match &m.op { LawOp::Ban { enforcement, .. } if weak > 0.0 => { let mut o = m.op.clone(); if let LawOp::Ban { enforcement: e, .. } = &mut o { *e = enforcement * (1.0 - weak); } o } _ => m.op.clone() };
        let part = brick(co, data, &x, &op, Some(date.months_since(m.since)));
        if part.empty() { continue; }
        let key = subject_key(data, &m.op);
        let got = match &m.op { LawOp::Levy { base, .. } if base == "wealth" || base == "incomes" => 0.0, LawOp::Levy { base, who, .. } => collect(co, data, base, who, part.yearly / 12.0, &x), LawOp::Benefit { who, condition, .. } => -hand_out(co, data, who, condition, -part.yearly / 12.0, &x), _ => 0.0 };
        if got != 0.0 { *flows.entry(key.clone()).or_default() += got; if got > 0.0 { co.econ.x.enter("law_levies", got, Flow::Fee); } else { co.econ.x.enter("law_benefits", got, Flow::SocialAid); } }
        if part.black > 0.0 { if let LawOp::Ban { subject, .. } = &m.op { black.insert(subject.clone(), part.black); } }
        let mood = part.mood.iter().zip(&x.size).map(|(m, s)| m * s).sum::<f64>() / x.all;
        if mood.abs() > 0.002 || chaos(&part) > 0.004 { reasons.push((key, mood, Some(m.cause))); }
        total.join(&part, 1.0);
    }
    let gov = co.econ.gov;
    let mut left = std::mem::take(&mut co.institutions.payouts);
    for p in &left {
        let n: f64 = (0..10).map(|k| p.weights[k] * x.size[k]).sum::<f64>().max(1e-9);
        let mut paid = 0.0;
        for r in &mut co.regions { for (k, g) in r.groups.iter().enumerate().take(10) { let q = co.econ.ledger.pay(gov, g.acc, p.monthly * p.weights[k] * g.size / n, Flow::Pension); r.econ.other_income[k] += q; paid += q; } }
        *flows.entry(format!("payout.{}", p.institution)).or_default() -= paid;
        co.econ.x.enter("law_compensation", -paid, Flow::Pension);
    }
    left.retain(|p| p.until > date);
    co.institutions.payouts = left;
    reasons.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(&b.0)));
    reasons.truncate(12);
    let i = &mut co.institutions;
    i.effects = total.effects.into_iter().map(|(k, v)| (k, v.clamp(-0.6, 0.6))).collect();
    i.mood = total.mood.map(|v| v.clamp(-0.4, 0.3));
    i.reasons = reasons;
    i.flows = flows;
    i.black = black;
}

pub fn subject_key(data: &GameData, op: &LawOp) -> String {
    match op {
        LawOp::Institution { institution, .. } => format!("institution.{institution}"),
        LawOp::IndustryRule { industry, .. } => format!("industry.{industry}"),
        LawOp::Ban { subject, .. } => if data.find_good(subject).is_some() { format!("good.{subject}") } else { format!("matter.ban.{subject}") },
        LawOp::GoodLegality { good, .. } => format!("good.{good}"),
        LawOp::Levy { base, .. } => format!("matter.levy.{base}"),
        LawOp::Benefit { who, .. } => format!("matter.benefit.{who}"),
        LawOp::Limit { matter, .. } => format!("matter.limit.{matter}"),
        LawOp::Declaration { matter, .. } => format!("matter.declaration.{matter}"),
        LawOp::Amnesty { who, .. } => format!("freed.{who}"),
        _ => String::new(),
    }
}

fn collect(co: &mut Country, data: &GameData, base: &str, who: &str, month: f64, x: &Crowd) -> f64 {
    let Some(m) = data.book.matter("levy", base) else { return 0.0 };
    let gov = co.econ.gov;
    let home = if m.firms.is_empty() || !who.is_empty() { 1.0 } else if m.payers.is_empty() { 0.0 } else { 0.5 };
    let mut got = 0.0;
    if home > 0.0 {
        let v = levy_weights(m, who, x);
        let n: f64 = (0..10).map(|g| v[g] * x.size[g]).sum::<f64>().max(1e-9);
        for r in &mut co.regions { for (k, g) in r.groups.iter().enumerate().take(10) { let q = co.econ.ledger.pay(g.acc, gov, month * home * v[k] * g.size / n, Flow::Fee); r.econ.other_income[k] -= q; got += q; } }
    }
    if home < 1.0 {
        let total: f64 = m.firms.values().sum::<f64>().max(1e-9);
        if m.firms.contains_key("*") {
            let sales: f64 = co.firms.iter().filter(|f| !f.bankrupt).map(|f| f.revenue_y.max(0.0)).sum();
            if sales > 0.0 { for f in co.firms.iter().filter(|f| !f.bankrupt) { got += co.econ.ledger.pay(f.acc, gov, month * (1.0 - home) * f.revenue_y.max(0.0) / sales, Flow::Fee); } }
        }
        for (ind, share) in &m.firms {
            let Some(id) = data.find_industry(ind) else { continue };
            let due = month * (1.0 - home) * share / total;
            let sales: f64 = co.firms.iter().filter(|f| f.industry == id && !f.bankrupt).map(|f| f.revenue_y.max(0.0)).sum();
            if sales > 0.0 { for f in co.firms.iter().filter(|f| f.industry == id && !f.bankrupt) { got += co.econ.ledger.pay(f.acc, gov, due * f.revenue_y.max(0.0) / sales, Flow::Fee); } }
            else { let n = co.population().max(1e-9); for r in &co.regions { if let Some(a) = r.econ.small_acc { got += co.econ.ledger.pay(a, gov, due * r.pop.total() / n, Flow::Fee); } } }
        }
    }
    got
}
fn hand_out(co: &mut Country, data: &GameData, who: &str, condition: &str, month: f64, x: &Crowd) -> f64 {
    let Some(m) = data.book.matter("benefit", who) else { return 0.0 };
    let e = eligible(co, m, condition, x);
    let n: f64 = e.iter().sum::<f64>().max(1e-9);
    let gov = co.econ.gov;
    let mut out = 0.0;
    for r in &mut co.regions { for (k, g) in r.groups.iter().enumerate().take(10) { if x.size[k] > 0.0 { let q = co.econ.ledger.pay(gov, g.acc, month * e[k] / n * g.size / x.size[k], Flow::SocialAid); r.econ.other_income[k] += q; out += q; } } }
    out
}

pub fn enacted(w: &mut World, ctx: &Ctx, c: CountryId, before: &BTreeMap<String, Institution>, ops: &[LawOp], cause: CauseId) {
    let (data, date) = (ctx.data, w.date);
    let home = EntityRef::Country(c);
    let mut news: Vec<Event> = vec![];
    let mut offended: Vec<&MatterDef> = vec![];
    let co = w.country_mut(c);
    let k = crate::government::weight(co);
    let x = Crowd::of(co);
    for op in ops {
        let name = subject_key(data, op);
        match op {
            LawOp::Institution { institution, months, compensation, .. } => {
                let (Some(old), Some(d)) = (before.get(institution), data.book.institution(institution)) else { continue };
                let new = co.institutions.list[institution].now;
                if new == old.now { continue; }
                let shift = ((new.market() - old.now.market()).abs() + (new.presence() - old.now.presence()).abs()).min(1.6);
                let calm = 1.0 / (1.0 + *months as f64 / 18.0);
                let i = co.institutions.list.get_mut(institution).expect("checked above");
                i.disorder = (i.disorder + 0.55 * shift * calm).min(1.0);
                i.morale = (i.morale - 0.35 * shift * calm).max(0.0);
                let owed = if *compensation > 0.0 { claim(co, data, d, old.now, new, &x) * compensation } else { 0.0 };
                if owed > 0.0 {
                    let span = (*months).max(24);
                    let age = [1.0, 0.8, 0.9, 1.0, 1.0, 1.1, 0.7, 0.0, 1.6, 0.6];
                    let weights = std::array::from_fn(|g| if d.id == "pensions" { age[g] * x.income[g] / x.mean.max(1e-9) } else { d.need[g] });
                    co.institutions.payouts.push(Payout { weights, monthly: owed / span as f64, until: date.plus(span), cause, institution: institution.clone() });
                }
                if let Some(p) = d.pillar {
                    let drop = 0.22 * d.weight * shift * calm.max(0.3) * if new.presence() < old.now.presence() { 1.0 } else { -0.3 };
                    co.politics.pillars[p] = (co.politics.pillars[p] - drop).clamp(0.0, 1.0);
                    co.explain.add(&format!("pillar.{}", crate::power::PILLARS[p]), "why.pillar.reform", -drop, Some(cause));
                }
                let key = match new.provider { Provider::Nobody => "politics.institution_gone", Provider::Firms if old.now.provider != Provider::Firms => "politics.institution_sold", Provider::State | Provider::Local if matches!(old.now.provider, Provider::Firms | Provider::Nobody | Provider::Nonprofit) => "politics.institution_taken", _ => "politics.institution_changed" };
                news.push(Event::new(key, (30.0 + 42.0 * d.weight * shift.min(1.0)) * k).country(c).cause(cause).args(args! {"country" => home, "what" => format!("#{name}")}));
            }
            LawOp::Ban { on, label, subject, .. } => {
                if let Some(m) = data.book.matter("ban", subject).filter(|m| m.share > 0.0 && *on) { offended.push(m); } let want = if data.find_good(subject).is_some() { craving(subject) } else { data.book.matter("ban", subject).map_or(0.3, |m| m.demand) }; news.push(Event::new(if *on { "politics.ban" } else { "politics.ban_lifted" }, (22.0 + 40.0 * want) * k).country(c).cause(cause).args(args! {"country" => home, "what" => if label.is_empty() { format!("#{name}") } else { label.clone() }})); }
            LawOp::IndustryRule { rule, .. } if matches!(rule, Rule::State | Rule::Monopoly | Rule::Private | Rule::Closed) => news.push(Event::new(&format!("politics.industry_{}", rule.id()), 50.0 * k).country(c).cause(cause).args(args! {"country" => home, "what" => format!("#{name}")})),
            _ => {}
        }
    }
    for e in news { w.emit(e); }
    for m in offended {
        let near: Vec<(CountryId, f64)> = w.country_ids().filter(|k| *k != c).map(|k| (k, m.covers(&w.country(k).iso3))).filter(|x| x.1 >= 0.5).collect();
        for (k, share) in &near { w.diplomacy.add_score(c, *k, -28.0 * share); }
        if !near.is_empty() { let k = crate::government::weight(w.country(c)); w.emit(Event::new("politics.ban_abroad", 40.0 * k).country(c).cause(cause).args(args! {"country" => home, "what" => format!("#matter.ban.{}", m.id), "count" => near.len()})); }
    }
}

pub fn exposure(w: &World, data: &GameData, c: CountryId, ops: &[LawOp]) -> Vec<Exposure> {
    let co = w.country(c);
    let mut out: Vec<Exposure> = vec![];
    if !ops.iter().any(is_brick) { return out; }
    let x = Crowd::of(co);
    let staff_of = |k: f64| (k * 6.0).clamp(0.05, 0.6);
    let mut push = |target: EntityRef, magnitude: f64, money: f64, key: &str| if magnitude.abs() > 0.01 { out.push(Exposure { target, magnitude: magnitude.clamp(-1.0, 1.0), money, key: key.into() }); };
    for op in ops {
        let p = outlook(co, data, &x, op);
        let key = match op { LawOp::Institution { .. } => "why.reform.service", LawOp::Levy { .. } => "why.reform.levy", LawOp::Benefit { .. } => "why.reform.benefit", LawOp::Amnesty { who, .. } => if who == "political" { "why.political_prisoners" } else { "why.crime" }, _ => "why.reform.rules" };
        for g in 0..10 { let money = if p.yearly != 0.0 { p.mood[g] * x.income[g] * x.size[g] * 12.0 / 1000.0 } else { 0.0 }; push(EntityRef::Group(c, g as u8), p.mood[g] * 2.2, money, key); }
        match op {
            LawOp::Institution { institution, months, compensation, .. } => {
                let (Some(i), Some(d)) = (co.institutions.list.get(institution), data.book.institution(institution)) else { continue };
                let new = statute::change(i.now, op);
                let calm = 1.0 / (1.0 + *months as f64 / 36.0);
                let was = matches!(i.now.provider, Provider::State | Provider::Local);
                let left = if new.provider == Provider::Nobody { 1.0 } else if was && new.provider == Provider::Firms { 0.55 } else if was && new.provider == Provider::Nonprofit { 0.3 } else if !was && matches!(new.provider, Provider::State | Provider::Local) { -0.25 } else { 0.0 };
                push(EntityRef::Group(c, GroupKind::PublicServants.i() as u8), -left * staff_of(d.staff) * calm, 0.0, "why.reform.staff");
                for q in w.people.iter().filter(|q| q.country == c && q.active() && q.influence > 0.05) {
                    let hit = match d.id.as_str() { "courts" => q.roles.contains(&Role::Judge), "army" => q.roles.contains(&Role::Officer) && q.office == Some(Office::ArmyChief) || q.roles.contains(&Role::Officer), "intelligence" | "police" | "border_guard" => q.roles.contains(&Role::Spy), "public_media" => q.roles.iter().any(|r| matches!(r, Role::Journalist | Role::Editor)), "universities" | "schools" => q.roles.contains(&Role::Scientist), _ => false } || left > 0.0 && q.roles.contains(&Role::UnionLeader);
                    if hit && left != 0.0 { push(EntityRef::Person(q.id), -left * 0.7 * d.weight, 0.0, "why.reform.staff"); }
                }
                let lost = (i.now.public() - new.public()).max(0.0) * i.vested * calm * (1.0 - 0.8 * compensation);
                if lost > 0.02 && d.guaranteed { let top = d.need.iter().copied().fold(0.0, f64::max).max(1e-9); for g in 0..10 { push(EntityRef::Group(c, g as u8), -0.7 * lost * d.need[g] / top * d.weight, 0.0, "why.reform.rights"); } }
                if new.provider == Provider::Firms && !was && i.now.provider != Provider::Firms || was && new.provider == Provider::Firms { push(EntityRef::Group(c, 6), 0.2 * d.weight, 0.0, "why.reform.market"); }
            }
            LawOp::IndustryRule { industry, rule, compensation, .. } => if let Some(id) = data.find_industry(industry) {
                let e = EntityRef::Industry(c, id);
                match rule {
                    Rule::State | Rule::Monopoly => push(e, -0.35 - 0.6 * (1.0 - compensation), 0.0, "why.reform.taken"),
                    Rule::Closed => push(e, -1.0, 0.0, "why.reform.closed"), Rule::Licensed => push(e, 0.1, 0.0, "why.reform.licence"), Rule::Open => push(e, -0.2, 0.0, "why.reform.rivals"), Rule::Private => push(e, 0.2, 0.0, "why.reform.market"), Rule::Normal => {}
                }
            },
            LawOp::Ban { subject, on, penalty, enforcement, .. } => if let Some(g) = data.find_good(subject) {
                let g0 = grip(co, *enforcement, *penalty);
                for (n, i) in data.industries.iter().enumerate() { if let Some(o) = i.outputs.iter().find(|o| o.0 == g) { push(EntityRef::Industry(c, IndustryId(n as u16)), if *on { -0.9 } else { 0.4 } * o.1.min(1.0), 0.0, "why.reform.banned"); } }
                for gang in w.gangs.iter().filter(|z| z.presence.iter().any(|y| y.0 == c && y.1 > 0.01)) { push(EntityRef::Gang(gang.id), if *on { 0.5 * craving(subject) * (1.0 - 0.6 * g0) } else { -0.4 }, 0.0, "why.reform.black_market"); }
            },
            LawOp::Levy { base, .. } => if let Some(m) = data.book.matter("levy", base) { for (ind, s) in &m.firms { if let Some(id) = data.find_industry(ind) { push(EntityRef::Industry(c, id), -(0.12 + p.yearly / x.gdp * 20.0).min(0.6) * s.min(1.0), -p.yearly * 0.3, "why.reform.levy"); } } },
            _ => {}
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach { Works, Partial, Pending, Nothing }
impl Reach { pub fn id(self) -> &'static str { match self { Reach::Works => "works", Reach::Partial => "partial", Reach::Pending => "pending", Reach::Nothing => "none" } } }

pub fn status(c: &Country, data: &GameData, x: &Crowd, op: &LawOp) -> (Reach, Reach) {
    let brick = |kind: &str, id: &str| data.book.matter(kind, id).map_or(Reach::Nothing, |m| match m.economy.as_str() { "works" => Reach::Works, "partial" => Reach::Partial, "pending" => Reach::Pending, _ => if m.links.is_empty() { Reach::Nothing } else { Reach::Partial } });
    let society = if is_brick(op) { let p = outlook(c, data, x, op); let quiet = p.effects.values().all(|v| v.abs() < 5e-4) && p.mood.iter().all(|v| v.abs() < 1e-3); if quiet { Reach::Nothing } else if matches!(op, LawOp::Declaration { .. }) || label(op).is_some_and(|_| other(op)) { Reach::Partial } else { Reach::Works } } else { Reach::Works };
    let economy = match op {
        LawOp::Institution { institution, .. } => { let alone = statute::expand(c, data, vec![op.clone()]); let moves = alone.len() > 1; let d = data.book.institution(institution); if moves { if d.is_some_and(|d| d.spend.as_ref().is_some_and(|s| s.1 >= 0.5)) { Reach::Works } else { Reach::Partial } } else { Reach::Pending } }
        LawOp::IndustryRule { industry, rule, .. } => { let firms = firms_of(c, data, industry); if *rule == Rule::Private && !firms.iter().any(|f| f.ownership == Ownership::State) { Reach::Pending } else { Reach::Works } }
        LawOp::Ban { subject, .. } => if data.find_good(subject).is_some() { Reach::Works } else { brick("ban", subject) },
        LawOp::GoodLegality { good, .. } => if ILLICIT.contains(&good.as_str()) { Reach::Partial } else { Reach::Works },
        LawOp::Levy { base, .. } => brick("levy", base),
        LawOp::Benefit { who, .. } => brick("benefit", who),
        LawOp::Limit { matter, .. } => brick("limit", matter),
        LawOp::Declaration { .. } => Reach::Nothing,
        _ => Reach::Works,
    };
    (society, economy)
}
fn other(op: &LawOp) -> bool { matches!(op, LawOp::Ban { subject: k, .. } | LawOp::Levy { base: k, .. } | LawOp::Limit { matter: k, .. } if k == "other") }
pub fn label(op: &LawOp) -> Option<&str> { match op { LawOp::Ban { label, .. } | LawOp::Levy { label, .. } | LawOp::Benefit { label, .. } | LawOp::Limit { label, .. } | LawOp::Declaration { label, .. } if !label.is_empty() => Some(label), _ => None } }
pub fn unset(op: &LawOp) -> bool { is_brick(op) && !matches!(op, LawOp::Institution { .. }) && other(op) }
