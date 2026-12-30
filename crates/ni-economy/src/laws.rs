use crate::stat::Stat;
use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Act { want: Vec<(usize, f64)>, run: Vec<(Option<usize>, f64)>, crew: Vec<(Option<usize>, f64)>, fat: Vec<(Option<usize>, f64)>, uses: Vec<(Option<usize>, usize, f64)>, labor: f64, top: f64, vacancy: f64, undeclared: f64, more: [f64; 5], slow: f64, place: BTreeMap<String, f64>, machine: [f64; 4] }

pub const MACHINES: [&str; 4] = ["car", "coal_stove", "gas_boiler", "lorry"];
pub const MORE: [&str; 5] = ["wary", "heirs", "staff", "home", "shell"];

#[derive(Clone, Debug, Default)]
pub struct Table { ban: BTreeMap<String, Act>, limit: BTreeMap<String, Act>, levy: BTreeMap<String, Act> }

impl Table {
    pub fn load(d: &GameData) -> Self {
        let v = d.extra("economy/laws.json").unwrap_or(Value::Null);
        let good = |k: &str| d.find_good(k).map(|g| g.i());
        let industry = |k: &str| if k == "*" { Some(None) } else { d.find_industry(k).map(|i| Some(i.i())) };
        let list = |a: &Value, key: &str| -> Vec<(String, f64)> { a[key].as_object().map_or(vec![], |o| o.iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0))).collect()) };
        let act = |a: &Value| {
            let side = |key: &str| list(a, key).into_iter().filter_map(|(k, v)| industry(&k).map(|i| (i, v))).collect::<Vec<_>>();
            let one = |key: &str| a[key].as_f64().unwrap_or(0.0);
            let uses = a["use"].as_object().map_or(vec![], |o| o.iter().filter_map(|(k, v)| industry(k).map(|i| (i, v))).flat_map(|(i, v)| v.as_object().map_or(vec![], |q| q.iter().filter_map(|(g, x)| good(g).map(|g| (i, g, x.as_f64().unwrap_or(0.0)))).collect::<Vec<_>>())).collect());
            Act { want: list(a, "want").into_iter().filter_map(|(k, v)| good(&k).map(|g| (g, v))).collect(), run: side("run"), crew: side("crew"), fat: side("fat"), uses, labor: one("labor"), top: one("top"), vacancy: one("vacancy"), undeclared: one("undeclared"), more: MORE.map(one), slow: one("slow"), place: list(a, "place").into_iter().collect(), machine: MACHINES.map(|k| a["machine"][k].as_f64().unwrap_or(0.0)) }
        };
        let part = |k: &str| v[k].as_object().map_or(BTreeMap::new(), |o| o.iter().map(|(k, a)| (k.clone(), act(a))).collect());
        Table { ban: part("ban"), limit: part("limit"), levy: part("levy") }
    }
    pub fn knows(&self, kind: &str, id: &str) -> bool { match kind { "ban" => &self.ban, "limit" => &self.limit, _ => &self.levy }.contains_key(id) }
}

#[derive(Clone, Debug)]
pub struct Law { pub want: Vec<f64>, pub hidden: Vec<f64>, pub shut: Vec<f64>, pub legal: Vec<(usize, bool)>, pub run: Vec<f64>, pub crew: Vec<f64>, pub fat: Vec<f64>, pub entry: Vec<f64>, pub uses: Vec<(Option<usize>, usize, f64)>, pub push: Vec<f64>, pub labor: f64, pub top: f64, pub vacancy: f64, pub undeclared: f64, pub wary: f64, pub heirs: f64, pub staff: f64, pub home: f64, pub shell: f64, pub machine: [f64; 4], pub policed: f64, pub active: bool }

impl Law {
    fn plain(st: &Stat) -> Self { Law { want: vec![1.0; st.ng], hidden: vec![0.0; st.ng], shut: vec![0.0; st.ng], legal: vec![], run: vec![1.0; st.ni], crew: vec![1.0; st.ni], fat: vec![1.0; st.ni], entry: vec![1.0; st.ni], uses: vec![], push: vec![0.0; st.ni], labor: 1.0, top: 0.0, vacancy: 0.0, undeclared: 0.0, wary: 0.0, heirs: 0.0, staff: 0.0, home: 0.0, shell: 0.0, machine: [0.0; 4], policed: 0.0, active: false } }
    fn add(&mut self, st: &Stat, a: &Act, k: f64) {
        for (g, v) in &a.want { self.want[*g] *= (1.0 + v * k).max(0.02); }
        let public = |i: usize| st.public.contains(&i);
        let spread = |list: &[(Option<usize>, f64)], to: &mut [f64]| for (i, v) in list { match i { Some(i) => to[*i] *= (1.0 + v * k).max(0.0), None => for (n, x) in to.iter_mut().enumerate() { if !public(n) { *x *= (1.0 + v * k).max(0.0); } } } };
        spread(&a.run, &mut self.run);
        spread(&a.crew, &mut self.crew);
        spread(&a.fat, &mut self.fat);
        for (i, g, v) in &a.uses { self.uses.push((*i, *g, (1.0 + v * k).max(0.0))); }
        self.labor *= 1.0 + a.labor * k;
        self.top = (self.top + a.top * k).min(0.6);
        self.vacancy += a.vacancy * k;
        self.undeclared += a.undeclared * k;
        for (v, x) in [&mut self.wary, &mut self.heirs, &mut self.staff, &mut self.home, &mut self.shell].into_iter().zip(a.more) { *v = (*v + x * k).clamp(0.0, 1.0); }
        for (v, x) in self.machine.iter_mut().zip(a.machine) { *v = 1.0 - (1.0 - *v) * (1.0 - x * k).clamp(0.0, 1.0); }
        self.active = true;
    }
}

pub fn craving(good: &str) -> f64 { match good { "alcohol" => 0.8, "cigarettes" => 0.75, "meat_dairy" | "cars" => 0.85, "opiates" | "cocaine" | "synthetic_drugs" => 0.5, "cannabis" => 0.65, "small_arms" => 0.3, "media" | "motor_fuels" | "coffee_cocoa" | "pharmaceuticals" => 0.8, _ => 0.4 } }

fn guard(c: &Country) -> f64 { c.institutions.list.get("police").map_or(1.0, |i| if i.base > 0.02 && i.service > 0.0 { (i.service / i.base).clamp(0.05, 1.3) } else { 1.0 }) }
pub fn grip(st: &Stat, c: &Country, enforcement: f64, penalty: f64) -> f64 {
    let force = (crate::shadow::force(st, &c.policies) / c.econ.x.enforcement0.max(1e-3)).clamp(0.05, 1.5);
    (enforcement * (0.45 + 0.55 * penalty) * (0.4 + 0.6 * guard(c) * force)).clamp(0.0, 1.0)
}

fn severity(m: &MatterDef, min: Option<f64>, max: Option<f64>) -> f64 {
    if m.unit == "none" { return 1.0; }
    let v = if m.side == "min" { min.or(max) } else { max.or(min) }.unwrap_or(m.default);
    if (m.free - m.strict).abs() < 1e-9 { return 1.0; }
    let k = if m.free / m.strict.max(1e-9) > 6.0 { (m.free / v.max(1e-6)).ln() / (m.free / m.strict.max(1e-3)).ln() } else { (v - m.free) / (m.strict - m.free) };
    k.clamp(0.0, 1.4)
}

fn settled(a: &Act, date: Date, since: Date) -> f64 { if a.slow > 0.0 { (0.1 + 0.9 * date.months_since(since) as f64 / a.slow).clamp(0.1, 1.0) } else { 1.0 } }

pub fn read(st: &Stat, d: &GameData, c: &Country, date: Date) -> Law {
    let mut law = Law::plain(st);
    let ramp = |since: Date, months: i32| if months > 0 { (date.months_since(since) as f64 / months as f64).clamp(0.0, 1.0) } else { 1.0 };
    for m in &c.measures {
        match &m.op {
            LawOp::GoodLegality { good, legal } => if let Some(g) = d.find_good(good).map(|g| g.i()) {
                law.legal.push((g, *legal));
                if !st.illegal[g] && !*legal { prohibit(&mut law, g, g == st.id.alcohol || g == st.id.cigarettes, craving(good) * (1.0 - 0.75 * grip(st, c, 0.5, 0.45)), 1.0, c.econ.x.shadow.undeclared); }
            },
            LawOp::Ban { subject, on, penalty, enforcement, months, .. } => {
                let (g, up) = (grip(st, c, *enforcement, penalty.weight()), ramp(m.since, *months));
                if let Some(good) = d.find_good(subject).map(|g| g.i()) {
                    if st.illegal[good] { law.legal.push((good, !*on)); }
                    else if *on { prohibit(&mut law, good, good == st.id.alcohol || good == st.id.cigarettes, craving(subject) * (1.0 - 0.75 * g), up, c.econ.x.shadow.undeclared); }
                } else if *on && let Some(a) = st.laws.ban.get(subject) {
                    let wish = d.book.matter("ban", subject).map_or(0.3, |m| m.demand);
                    let place = if a.place.is_empty() { 1.0 } else { a.place.get(&c.iso3).copied().unwrap_or(0.0) };
                    let obey = 1.0 - 0.6 * wish * (1.0 - 0.8 * g);
                    law.add(st, a, obey * up * place * settled(a, date, m.since));
                    if a.machine[1] > 0.0 { law.policed = law.policed.max(a.machine[1] * g * up * place); }
                }
            }
            LawOp::Limit { matter, on: true, min, max, months, .. } => if let (Some(a), Some(def)) = (st.laws.limit.get(matter), d.book.matter("limit", matter)) { let k = severity(def, *min, *max) * ramp(m.since, *months) * settled(a, date, m.since); law.add(st, a, k); },
            LawOp::Levy { base, who, rate, amount, .. } if *rate > 0.0 || *amount > 0.0 => {
                let Some(def) = d.book.matter("levy", base) else { continue };
                if let Some(a) = st.laws.levy.get(base) { law.add(st, a, if *rate > 0.0 { *rate } else { 0.1 }); }
                if def.firms.is_empty() || !who.is_empty() { continue; }
                let share = if def.payers.is_empty() { 1.0 } else { 0.5 };
                let due = c.institutions.flows.get(&format!("matter.levy.{base}")).copied().unwrap_or(0.0).max(0.0) * 12.0 * share;
                let total: f64 = def.firms.values().sum::<f64>().max(1e-9);
                let sales = |i: usize| c.econ.x.ind_avg.get(i).map_or(0.0, |p| p.revenue * 12.0);
                if due <= 0.0 { continue; }
                law.active = true;
                if def.firms.contains_key("*") { let all: f64 = (0..st.ni).map(sales).sum::<f64>().max(1e-9); for v in &mut law.push { *v += due / all; } }
                else { for (k, w) in &def.firms { if let Some(i) = d.find_industry(k).map(|i| i.i()) { law.push[i] += due * w / total / sales(i).max(1e-9); } } }
            }
            LawOp::IndustryRule { industry, rule, months, .. } => if let Some(i) = d.find_industry(industry).map(|i| i.i()) {
                let up = ramp(m.since, *months);
                let (fat, entry) = match rule { Rule::Closed => { law.run[i] *= 1.0 - up; (1.0, 0.0) } Rule::Monopoly => (1.6, 0.0), Rule::State => (0.9, 0.0), Rule::Licensed => (1.2, 0.3), Rule::Open => (0.92, 1.8), Rule::Private | Rule::Normal => (1.0, 1.0) };
                law.fat[i] *= 1.0 + (fat - 1.0) * up;
                law.entry[i] *= entry;
                law.active = true;
            },
            _ => {}
        }
    }
    let lax = c.econ.x.rivals0.map_or(0.0, |r| r - c.policies[st.p.antitrust]);
    if lax.abs() > 1e-6 { for (f, k) in law.fat.iter_mut().zip(hands(st, c)) { *f *= 1.0 + st.rivalry * lax * k; } law.active = true; }
    law
}

fn hands(st: &Stat, c: &Country) -> Vec<f64> {
    let mut held: std::collections::BTreeMap<(usize, Option<FirmId>), f64> = Default::default();
    let mut all = vec![1e-9; st.ni];
    for p in &c.econ.plants { *held.entry((p.industry.i(), p.owner)).or_default() += p.capacity; all[p.industry.i()] += p.capacity; }
    let mut top = vec![0.0f64; st.ni];
    for ((i, o), v) in held { if o.is_some() { top[i] = top[i].max(v / all[i]); } }
    top
}

fn prohibit(law: &mut Law, g: usize, vice: bool, black: f64, up: f64, grey: f64) {
    law.want[g] *= 1.0 - up;
    law.hidden[g] = black * up;
    if vice { law.uses.push((None, g, 1.0 - up)); } else { law.shut[g] = up * (1.0 - black * grey.clamp(0.0, 1.0)); }
    law.active = true;
}
