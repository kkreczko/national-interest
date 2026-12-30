use super::{Country, Date};
use crate::{data::{CountryDef, GameData}, ids::PersonId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DESKS: [&str; 7] = ["tax", "customs", "police", "courts", "ministries", "regions", "tenders"];
pub const TAX: usize = 0;
pub const CUSTOMS: usize = 1;
pub const POLICE: usize = 2;
pub const COURTS: usize = 3;
pub const MINISTRIES: usize = 4;
pub const REGIONS: usize = 5;
pub const TENDERS: usize = 6;
pub const USUAL: f64 = 0.9;
const FLOOR: f64 = 0.02;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BureauRules {
    pub forms: crate::forms::Forms,
    pub weight: [f64; 7],
    pub settle: u32,
    pub pace: f64,
    pub custom: f64,
    pub keep: f64,
    pub pay: f64,
    pub press: f64,
    pub courts: f64,
    pub caught: f64,
    pub merit: f64,
    pub tone: f64,
    pub digital: f64,
    pub law: f64,
    pub offers: f64,
    pub offers_base: f64,
    pub contracts: f64,
    pub contracts_base: f64,
    pub open: f64,
    pub risk: [f64; 4],
    pub memory: f64,
    pub convicted: f64,
    pub freed: f64,
    pub procurement: f64,
    pub overprice: f64,
    pub petty: f64,
    pub theft: [f64; 7],
    pub taker: [f64; 3],
    pub fair: [f64; 3],
    pub order: [f64; 2],
    pub affair: f64,
    pub affair_weight: [f64; 7],
    pub eye: [f64; 5],
    pub payer: [f64; 7],
    pub quiet: f64,
    pub weak: f64,
    pub evidence: [f64; 2],
    pub scandal: [f64; 2],
    pub anger: f64,
    pub party: f64,
    pub step_down: f64,
    pub inquiry: [f64; 2],
    pub share: [f64; 6],
    pub vacant: f64,
    pub leave: f64,
    pub school: f64,
    pub hands: f64,
    pub raw: f64,
    pub tools: f64,
    pub chiefs: f64,
    pub slow: f64,
    pub craft: f64,
    pub habit: f64,
    pub quit: f64,
    pub quit_pay: f64,
    pub quit_sour: f64,
    pub slack: f64,
    pub fill: f64,
    pub fill_pay: f64,
    pub talent_pay: f64,
    pub talent_merit: f64,
    pub talent_school: f64,
    pub posts: f64,
    pub plan: f64,
    pub shed: f64,
    pub rush: f64,
    pub best: f64,
    pub settle_in: f64,
    pub grudge: f64,
    pub overwork: f64,
    pub attack: f64,
    pub calm: f64,
    pub strike: [f64; 3],
    pub spoils: [f64; 3],
    pub patronage: f64,
    pub gap: [f64; 4],
    pub fresh: f64,
    pub loyal: f64,
    pub carry: f64,
    pub sift: f64,
    pub shock: f64,
    pub guard: f64,
    pub resist: f64,
    pub leak: f64,
    pub permit: [f64; 2],
    pub agenda: [f64; 5],
    pub politics_swap: f64,
    pub no_media: f64,
    pub press_power: f64,
    pub looked: f64,
    pub nobody: [f64; 2],
    pub nobody_wealth: f64,
    pub span: f64,
    pub law_level: [f64; 5],
    pub law_sums: Vec<f64>,
    pub law_step: f64,
    pub law_months: Vec<f64>,
    pub law_usual: f64,
    pub loud_affair: [f64; 3],
    pub scandal_press: [f64; 2],
    pub anger_rank: f64,
    pub party_rank: f64,
    pub fall: [f64; 2],
    pub buried: i32,
    pub hope_span: [f64; 2],
    pub bite_most: f64,
    pub affairs_kept: i32,
    pub tone_base: f64,
    pub least: f64,
    pub courts_own: f64,
    pub late_least: f64,
    pub late_most: f64,
    pub trend: usize,
    pub idle_least: f64,
    pub shown_rest: f64,
    pub idle_most: f64,
    pub gap_span: [f64; 2],
    pub able_least: f64,
    pub slack_span: [f64; 2],
    pub sour_most: f64,
    pub pay_least: f64,
    pub fresh_span: [f64; 2],
    pub talent_span: [f64; 2],
    pub strain_most: f64,
    pub strike_end: f64,
    pub strike_union: [f64; 2],
    pub strike_vent: f64,
    pub union_least: f64,
    pub told_months: i32,
    pub loud_strike: f64,
    pub strike_spread: f64,
    pub wage_span: [f64; 2],
    pub spoils_loud: f64,
    pub loud_spoils: f64,
    pub work_least: f64,
    pub loyal_loss: f64,
    pub purge_swap: f64,
    pub purge_shock: f64,
    pub inquiry_cost: f64,
    pub inquiry_loud: f64,
    pub inquiry_anger: f64,
    pub purge_again: f64,
    pub purge_cost: [f64; 3],
    pub purge_anger: f64,
    pub chiefs_again: f64,
    pub chiefs_cost: f64,
    pub chiefs_swap: [f64; 2],
    pub chiefs_talent: f64,
    pub thaw_cost: f64,
    pub freeze_cost: f64,
    pub freeze_floor: f64,
    pub freeze_anger: [f64; 3],
    pub loud_inquiry: f64,
    pub loud_purge: [f64; 2],
    pub loud_chiefs: f64,
    pub loud_freeze: f64,
    pub wish_every: i32,
    pub wish_rest: i32,
    pub wish_need: [f64; 4],
    pub wish_least: f64,
    pub wish_inquiry: [f64; 4],
    pub young: i32,
    pub purge_if: [f64; 3],
    pub purge_share: [f64; 2],
    pub wish_purge: [f64; 4],
    pub shaken: [f64; 4],
    pub wish_loyal: [f64; 3],
    pub hole: [f64; 2],
    pub freeze_months: i32,
    pub wish_freeze: [f64; 3],
    pub thaw_if: f64,
    pub wish_thaw: [f64; 2],
    pub shown_least: [f64; 2],
}
pub fn bureau_rules(d: &GameData) -> &'static BureauRules {
    d.table(|d| {
        let mut v = d.extra("state/rules.json").expect("data/state/rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/state/rules.json does not hold every rule of the state's bodies")
    })
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct DeskData { fields: Vec<String>, states: BTreeMap<String, Vec<f64>> }
#[derive(Default, Deserialize)]
struct Administrations { since: BTreeMap<String, (i32, u32)> }
pub fn administration_since(d: &GameData, iso3: &str, now: Date) -> Option<Date> {
    let all: &Administrations = d.table(|d| d.extra("state/administrations.json").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default());
    all.since.get(iso3).map(|(y, m)| Date::new(*y, *m)).filter(|x| *x <= now)
}
fn desk_data(d: &GameData) -> &'static DeskData { d.table(|d| d.extra("state/desks.json").and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()) }

pub fn logit(x: f64) -> f64 { let x = x.clamp(FLOOR, 1.0 - FLOOR); (x / (1.0 - x)).ln() }
pub fn logistic(x: f64) -> f64 { (1.0 / (1.0 + (-x).exp())).clamp(FLOOR, 1.0 - FLOOR) }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Trail { pub seen: f64, pub months: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    pub honest: f64,
    pub custom: f64,
    pub root: f64,
    pub trails: [Trail; 5],
    pub taken: f64,
    pub hit: Option<Date>,
    pub inquiry: Option<Date>,
    pub staff: f64,
    pub posts: f64,
    pub green: f64,
    pub talent: f64,
    pub swap: f64,
    pub work: f64,
    pub able: f64,
    pub left: f64,
    pub hired: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Affair { pub date: Date, pub desk: u8, pub who: PersonId, pub amount: f64, pub by: String, pub end: String, pub probe: Option<u32> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bureaus {
    pub ready: bool,
    pub clean: f64,
    pub able: f64,
    pub fair: f64,
    pub clean0: f64,
    pub able0: f64,
    pub fair0: f64,
    pub desks: [Desk; 7],
    pub months: u32,
    pub start: BTreeMap<String, f64>,
    pub bite: f64,
    pub offered: f64,
    pub contracts: f64,
    pub graft: f64,
    pub affairs: Vec<Affair>,
    pub told: BTreeMap<String, Date>,
    pub trend: Vec<(f32, f32)>,
    pub staffed: bool,
    pub pay: f64,
    pub hope: f64,
    pub wage: f64,
    pub strain: f64,
    pub strike: f64,
    pub strikes: u32,
    pub freeze: Option<Date>,
    pub collect: f64,
    pub guard: f64,
    pub bench: f64,
    pub rule: Option<(Date, Option<u8>)>,
}
impl Bureaus {
    pub fn seed(d: &GameData, def: &CountryDef) -> Self {
        let r = bureau_rules(d);
        let data = desk_data(d);
        let row = data.states.get(&def.iso3);
        let shift = |k: usize| data.fields.iter().position(|f| f == DESKS[k]).and_then(|i| row?.get(i).copied()).unwrap_or(0.0);
        let clean = def.ind("corruption").clamp(FLOOR, 1.0 - FLOOR);
        let all: f64 = r.weight.iter().sum();
        let centre = (0..7).map(|k| r.weight[k] * shift(k)).sum::<f64>() / all;
        let room = 4.0 * clean * (1.0 - clean);
        let mut b = Bureaus { ready: true, clean, clean0: clean, able: def.ind("gov_eff"), able0: def.ind("gov_eff"), fair: def.ind("rule_of_law"), fair0: def.ind("rule_of_law"), ..Default::default() };
        for k in 0..7 { let v = (clean + (shift(k) - centre) * room).clamp(FLOOR, 1.0 - FLOOR); b.desks[k] = Desk { honest: v, custom: v, root: v, ..Default::default() }; }
        b.clean0 = b.mean(r);
        b.clean = b.clean0;
        b
    }
    pub fn staff_of(d: &GameData, iso: &str) -> f64 {
        let data = desk_data(d);
        let i = data.fields.iter().position(|f| f == "staff");
        i.and_then(|i| data.states.get(iso)?.get(i).copied()).unwrap_or_else(|| { let mut v: Vec<f64> = data.states.values().filter_map(|x| x.last().copied()).collect(); v.sort_by(f64::total_cmp); v.get(v.len() / 2).copied().unwrap_or(20.0) })
    }
    pub fn need(&self, r: &BureauRules, wage: f64, office: f64) -> [f64; 2] {
        if !self.staffed { return [0.0; 2]; }
        let short = |k: &str, now: f64| (self.at(k).max(1e-6) / now.max(1e-6)).ln().max(0.0);
        [r.agenda[0] * short("wage_pay", wage) + r.agenda[1] * self.strain.min(1.0), r.agenda[0] * short("money_office", office)]
    }
    pub fn work(&self, k: usize) -> f64 { let x = self.desks[k].work; if self.staffed && x > 0.0 { x } else { 1.0 } }
    pub fn split(&mut self, share: f64) -> [f64; 7] { std::array::from_fn(|k| { let v = self.desks[k].staff * share; self.desks[k].staff -= v; self.desks[k].posts *= 1.0 - share; v }) }
    pub fn join(&mut self, staff: [f64; 7]) { for (x, v) in self.desks.iter_mut().zip(staff) { x.staff += v; x.posts += v; } }
    pub fn mean(&self, r: &BureauRules) -> f64 { (0..7).map(|k| r.weight[k] * self.desks[k].honest).sum::<f64>() / r.weight.iter().sum::<f64>().max(1e-9) }
    pub fn at(&self, k: &str) -> f64 { self.start.get(k).copied().unwrap_or(0.0) }
    pub fn honest(&self, k: usize) -> f64 { if self.ready { self.desks[k].honest } else { 0.5 } }
    pub fn theft(&self, r: &BureauRules) -> f64 { 1.0 - (0..7).map(|k| r.theft[k] * self.honest(k)).sum::<f64>() / r.theft.iter().sum::<f64>().max(1e-9) }
    pub fn takers(&self, r: &BureauRules) -> f64 { 1.0 - (r.taker[0] * self.honest(POLICE) + r.taker[1] * self.honest(CUSTOMS) + r.taker[2] * self.honest(COURTS)) / r.taker.iter().sum::<f64>().max(1e-9) }
    pub fn overprice(&self, r: &BureauRules) -> f64 { r.overprice * (1.0 - self.honest(TENDERS)).powi(2) }
    pub fn drift(&self) -> f64 { logit(self.clean) - logit(self.clean0) }
}

impl Country {
    pub fn clean(&self) -> f64 { self.bureaus.clean }
    pub fn able(&self) -> f64 { self.bureaus.able }
    pub fn fair(&self) -> f64 { self.bureaus.fair }
    pub fn honesty(&self) -> f64 { USUAL * self.bureaus.clean }
    pub fn order(&self, d: &GameData, start: f64) -> f64 {
        let (b, r) = (&self.bureaus, bureau_rules(d));
        logistic(logit(start) + r.order[0] * b.drift() + r.order[1] * (logit(b.able) - logit(b.able0)))
    }
}
