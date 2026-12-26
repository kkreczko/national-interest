use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaneSpot { Edge(u32), Node(u16) }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Peril { Piracy, Raid, Mines, War, Sabotage, Blockade }
impl Peril {
    pub const ALL: [Peril; 6] = [Peril::Piracy, Peril::Raid, Peril::Mines, Peril::War, Peril::Sabotage, Peril::Blockade];
    pub fn id(self) -> &'static str { match self { Peril::Piracy => "piracy", Peril::Raid => "raid", Peril::Mines => "mines", Peril::War => "war", Peril::Sabotage => "sabotage", Peril::Blockade => "blockade" } }
    pub fn parse(s: &str) -> Option<Self> { Self::ALL.into_iter().find(|m| m.id() == s) }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Danger {
    pub spot: LaneSpot,
    pub kind: Peril,
    pub by: Option<EntityRef>,
    #[serde(default)]
    pub on: Option<CountryId>,
    #[serde(default)]
    pub spare: Vec<CountryId>,
    #[serde(default)]
    pub goods: Vec<GoodId>,
    #[serde(default)]
    pub hits: f64,
    #[serde(default)]
    pub loss: f64,
    #[serde(default)]
    pub ransom: f64,
    #[serde(default)]
    pub stop: f64,
    #[serde(default)]
    pub days: f64,
    pub since: Date,
    #[serde(default)]
    pub until: Option<Date>,
    #[serde(default)]
    pub cause: Option<CauseId>,
}
impl Danger {
    pub fn new(spot: LaneSpot, kind: Peril, by: Option<EntityRef>, since: Date) -> Self { Danger { spot, kind, by, on: None, spare: vec![], goods: vec![], hits: 0.0, loss: 0.0, ransom: 0.0, stop: 0.0, days: 0.0, since, until: None, cause: None } }
    pub fn same(&self, o: &Danger) -> bool { self.spot == o.spot && self.kind == o.kind && self.by == o.by && self.on == o.on && self.goods == o.goods }
    pub fn idle(&self) -> bool { self.hits <= 0.0 && self.stop <= 0.0 }
    pub fn aims(&self, from: CountryId, to: CountryId) -> bool { self.on.is_none_or(|c| c == from || c == to) && !self.spare.iter().any(|c| *c == from || *c == to) }
    pub fn whole(&self) -> bool { self.on.is_none() && self.spare.is_empty() }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strike { pub edge: u32, pub hit: f64, pub kind: Peril, pub by: Option<EntityRef>, pub cause: Option<CauseId> }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wound { pub edge: u32, pub kind: Peril, pub by: Option<EntityRef>, pub cause: Option<CauseId>, pub since: Date, pub hit: f64, pub left: f64, pub cost: f64, pub paid: f64 }

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Traffic { pub ships: f64, pub usual: f64, pub kt: f64, pub value: f64, pub premium: f64, pub shunned: f64, pub lost: f64, pub ransom: f64 }
impl Traffic {
    fn join(self, o: &Traffic) -> Traffic {
        let ships = self.ships + o.ships;
        let mean = |a: f64, b: f64| if ships > 0.0 { (a * self.ships + b * o.ships) / ships } else { a.max(b) };
        Traffic { ships, usual: self.usual + o.usual, kt: self.kt + o.kt, value: self.value + o.value, premium: mean(self.premium, o.premium), shunned: mean(self.shunned, o.shunned), lost: self.lost + o.lost, ransom: self.ransom + o.ransom }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lanes {
    #[serde(default)]
    pub dangers: Vec<Danger>,
    #[serde(default)]
    pub wounds: Vec<Wound>,
    #[serde(default)]
    pub traffic: Vec<Traffic>,
    #[serde(default)]
    pub fleets: [Fleetage; 2],
    #[serde(default)]
    pub sky: Vec<f64>,
    #[serde(default)]
    pub dark: Vec<bool>,
    #[serde(default)]
    pub mended: f64,
    #[serde(default)]
    pub scale: f64,
    #[serde(default)]
    pub queue: Vec<f64>,
    #[serde(default)]
    pub stamp: u64,
    #[serde(default)]
    pub tank: Vec<f64>,
    #[serde(default)]
    pub dues: Vec<Dues>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Dues { pub to: CountryId, pub now: f64, pub usual: f64, pub gdp: f64 }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fleetage { pub room: f64, pub work: f64, pub trend: f64, pub rate: f64 }
impl Default for Fleetage { fn default() -> Self { Fleetage { room: 0.0, work: 0.0, trend: 0.0, rate: 1.0 } } }

impl World {
    pub fn endanger(&mut self, t: Danger) {
        let old = self.lanes.dangers.iter().position(|x| x.same(&t));
        if t.idle() { if let Some(i) = old { self.lanes.dangers.remove(i); } return; }
        let t = Danger { hits: t.hits.max(0.0), loss: t.loss.clamp(0.0, 1.0), ransom: t.ransom.max(0.0), stop: t.stop.clamp(0.0, 1.0), days: t.days.max(0.0), until: Some(t.until.unwrap_or(self.date.plus(1))), ..t };
        match old { Some(i) => { let since = self.lanes.dangers[i].since; self.lanes.dangers[i] = Danger { since, ..t }; } None => self.lanes.dangers.push(t) }
    }
    pub fn strike(&mut self, s: Strike) -> f64 {
        let today = self.date;
        let Some(e) = self.network.edges.get_mut(s.edge as usize) else { return 0.0 };
        let hit = s.hit.clamp(0.0, 1.0) * (1.0 - e.damage.clamp(0.0, 1.0));
        if hit <= 0.0 { return 0.0; }
        e.damage += hit;
        self.lanes.wounds.push(Wound { edge: s.edge, kind: s.kind, by: s.by, cause: s.cause, since: today, hit, left: hit, cost: 0.0, paid: 0.0 });
        hit
    }
    pub fn covers(&self, s: LaneSpot, edge: u32) -> bool {
        match s { LaneSpot::Edge(i) => i == edge, LaneSpot::Node(n) => self.network.edges.get(edge as usize).is_some_and(|e| (e.a == n || e.b == n) && (n < self.network.regions || e.mode == Mode::Sea)) }
    }
    pub fn dangers(&self, edge: u32) -> impl Iterator<Item = &Danger> { self.lanes.dangers.iter().filter(move |t| self.covers(t.spot, edge)) }
    pub fn traffic(&self, edge: u32) -> Traffic { self.lanes.traffic.get(edge as usize).copied().unwrap_or_default() }
    pub fn waters(&self, node: u16) -> Traffic {
        self.network.edges.iter().enumerate().filter(|(_, e)| e.mode == Mode::Sea && (e.a == node || e.b == node)).fold(Traffic::default(), |s, (i, _)| s.join(&self.traffic(i as u32)))
    }
}
