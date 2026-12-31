use super::Date;
use crate::{ids::*, ledger::Acc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const BOOKS: usize = 7;
pub const TRACE: usize = 10;
pub const PARTS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Holder { Retail, Active, Index, Pension, Insurer, Hedge, Sovereign }
impl Holder {
    pub const ALL: [Holder; BOOKS] = [Holder::Retail, Holder::Active, Holder::Index, Holder::Pension, Holder::Insurer, Holder::Hedge, Holder::Sovereign];
    pub fn i(self) -> usize { self as usize }
    pub fn id(self) -> &'static str { ["retail", "active", "index", "pension", "insurer", "hedge", "sovereign"][self as usize] }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Book { pub acc: Option<Acc>, pub tilt: f64, pub wealth: f64, pub paid: f64, pub reach: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Jolt { pub date: Date, pub change: f64, pub why: Vec<(String, f64, Option<CauseId>)> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Order { pub who: Option<EntityRef>, pub buy: bool, pub share: f64, pub limit: f64, pub until: Date, pub weeks: i32, pub done: f64, pub paid: f64, pub cause: Option<CauseId>, pub inside: bool, pub id: u32 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Listing {
    pub firm: u32,
    pub since: Date,
    pub moved: Date,
    pub own: [f64; BOOKS],
    pub base: [f64; BOOKS],
    pub abroad: Vec<f64>,
    pub abase: Vec<f64>,
    pub pot: f64,
    pub got: f64,
    pub once: f64,
    pub due: f64,
    pub capital: f64,
    pub flow: f64,
    pub dividend: f64,
    pub paid: Vec<f32>,
    pub earn: f64,
    pub kin: f64,
    pub fair: f64,
    pub belief: f64,
    pub shock: f64,
    pub trend: f64,
    pub var: f64,
    pub volume: f64,
    pub back: f64,
    pub halted: i32,
    pub golden: bool,
    pub last: f64,
    pub depth: f64,
    pub hist: Vec<f32>,
    pub marks: Vec<Jolt>,
    pub orders: Vec<Order>,
    pub news: Vec<(String, f64, Option<CauseId>)>,
    pub rating: f64,
    pub parts: [f64; PARTS],
}
impl Listing {
    pub fn lines(&self) -> f64 { self.own.iter().sum::<f64>() + self.abroad.iter().sum::<f64>() }
    pub fn scale(&mut self, k: f64) { for v in self.own.iter_mut().chain(&mut self.base).chain(&mut self.abroad).chain(&mut self.abase) { *v *= k; } }
    pub fn foreign(&self) -> f64 { self.abroad.iter().sum() }
    pub fn money(&mut self, k: f64) {
        for v in [&mut self.pot, &mut self.got, &mut self.once, &mut self.due, &mut self.capital, &mut self.flow, &mut self.dividend, &mut self.earn, &mut self.kin, &mut self.fair, &mut self.back, &mut self.last] { *v *= k; }
        for v in self.paid.iter_mut().chain(&mut self.hist) { *v *= k as f32; }
        for o in &mut self.orders { o.limit *= k; o.paid *= k; }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mind {
    pub growth: f64, pub news: f64, pub chart: f64, pub score: [f64; 2], pub long: f64, pub quick: f64, pub usual: f64, pub trend: f64, pub year: f64, pub past: f64, pub real: f64, pub premium: f64, pub normal: f64, pub pull: f64, pub shut: f64, pub cheap: f64, pub rate: f64, pub real_gdp: f64, pub stake: f64, pub calm: f64, pub mid: f64, pub lean: f64, pub seen: [f64; 3],
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Counts { pub ipos: f64, pub delisted: f64, pub takeovers: f64, pub hostile: f64, pub issues: f64, pub raised: f64, pub buybacks: f64, pub dividends: f64, pub traded: f64, pub calls: f64, pub tax: f64, pub foreign: f64, pub halts: f64 }

impl Counts {
    pub fn add(&mut self, o: &Counts) {
        for (a, b) in [(&mut self.ipos, o.ipos), (&mut self.delisted, o.delisted), (&mut self.takeovers, o.takeovers), (&mut self.hostile, o.hostile), (&mut self.issues, o.issues), (&mut self.raised, o.raised), (&mut self.buybacks, o.buybacks), (&mut self.dividends, o.dividends), (&mut self.traded, o.traded), (&mut self.calls, o.calls), (&mut self.tax, o.tax), (&mut self.foreign, o.foreign), (&mut self.halts, o.halts)] { *a += b; }
    }
    fn money(&mut self, k: f64) { for v in [&mut self.raised, &mut self.buybacks, &mut self.dividends, &mut self.traded, &mut self.tax, &mut self.foreign] { *v *= k; } }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sale { pub firm: u32, pub left: f64, pub pace: f64, pub cause: Option<CauseId>, pub got: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Aid { pub monthly: f64, pub left: i32, pub bank: bool, pub cause: Option<CauseId>, pub spent: f64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fill { pub who: EntityRef, pub firm: FirmId, pub share: f64, pub money: f64, pub inside: bool, pub done: bool }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Code { pub shorts: bool, pub insiders: f64, pub levy: f64, pub gains: f64, pub foreign: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Floor {
    pub ready: bool,
    pub city: [String; 2],
    pub size: f64,
    pub turnover: f64,
    pub foreign: f64,
    pub roots: [f64; BOOKS],
    pub beat: i32,
    pub closed: i32,
    pub list: Vec<Listing>,
    pub books: [Book; BOOKS],
    pub world: Book,
    pub pot: Option<Acc>,
    pub hub: Option<Acc>,
    pub index: f64,
    pub total: f64,
    pub cap: f64,
    pub peak: f64,
    pub peaked: Date,
    pub lent: f64,
    pub cap0: f64,
    pub mind: Mind,
    pub trace: Vec<[f32; TRACE]>,
    pub weeks: Vec<f32>,
    pub month: Counts,
    pub year: Counts,
    pub ever: Counts,
    pub offers: Vec<(FirmId, FirmId, f64, Date)>,
    pub parts: [f64; PARTS],
    pub marks: Vec<Jolt>,
    pub short_ban: i32,
    pub aid: Aid,
    pub sales: Vec<Sale>,
    pub code: Code,
    pub bought: f64,
    pub lost: f64,
    pub alarm: Date,
    pub tidings: Vec<(f64, CauseId)>,
    pub strikes: f64,
    pub abroad: [f64; 3],
    pub next: u32,
    pub kept: BTreeMap<u32, (i32, f64)>,
}
impl Floor {
    pub fn windfall(&mut self, firm: usize, v: f64) { if let Some(n) = self.at(firm) { self.list[n].once += v; } }
    pub fn at(&self, firm: usize) -> Option<usize> { self.list.binary_search_by_key(&(firm as u32), |l| l.firm).ok() }
    pub fn money(&mut self, k: f64) {
        for l in &mut self.list { l.money(k); }
        for t in [&mut self.month, &mut self.year, &mut self.ever] { t.money(k); }
        for v in [&mut self.cap, &mut self.lent, &mut self.bought, &mut self.lost, &mut self.mind.stake, &mut self.mind.rate] { *v *= k; }
        for b in self.books.iter_mut().chain([&mut self.world]) { b.wealth *= k; b.paid *= k; }
        for o in &mut self.offers { o.2 *= k; }
        for s in &mut self.sales { s.got *= k; }
        for v in &mut self.abroad { *v *= k; }
        self.aid.monthly *= k;
        self.aid.spent *= k;
    }
    pub fn rebase(&mut self) {
        while self.index > 1e9 || self.total > 1e12 {
            for v in [&mut self.index, &mut self.total, &mut self.peak] { *v /= 1000.0; }
            for t in &mut self.trace { t[0] /= 1000.0; t[1] /= 1000.0; }
            for v in &mut self.weeks { *v /= 1000.0; }
        }
    }
    pub fn of(&self, firm: usize) -> Option<&Listing> { self.at(firm).map(|i| &self.list[i]) }
    pub fn order(&mut self, firm: usize, mut o: Order) -> Option<u32> {
        let n = self.at(firm)?;
        self.next += 1;
        o.id = self.next;
        self.list[n].orders.push(o);
        Some(self.next)
    }
    pub fn sway(&mut self, k: f64) {
        let v = k.max(0.03).ln();
        self.mind.news += 0.85 * v;
        for h in [Holder::Retail, Holder::Active] { self.books[h.i()].tilt += 0.25 * v.clamp(-1.0, 0.7); }
    }
    pub fn awake(&self, date: Date) -> bool { self.ready && self.beat > 0 && date.0 - self.beat <= 1 }
    pub fn add(&mut self, l: Listing) -> usize { match self.list.binary_search_by_key(&l.firm, |x| x.firm) { Ok(i) => { self.list[i] = l; i } Err(i) => { self.list.insert(i, l); i } } }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Market {
    pub origins: Vec<CountryId>,
    pub fear: f64,
    pub usual: f64,
    pub mid: f64,
    pub index: f64,
    pub total: f64,
    pub trace: Vec<[f32; 3]>,
    pub month: f64,
    pub news: Vec<(FirmId, f64, CauseId)>,
    pub fills: Vec<Fill>,
    #[serde(skip)]
    pub kin: BTreeMap<FirmId, f64>,
}
