use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Lane { pub hands: usize, pub flying: Vec<f64>, pub mean: f64, pub slow: f64 }
impl Lane {
    pub fn done(&self, n: usize) -> f64 {
        if n == 0 { return 0.0; }
        let mut free: Vec<f64> = self.flying.iter().copied().chain(std::iter::repeat(0.0)).take(self.hands.max(self.flying.len()).max(1)).collect();
        let next = |v: &[f64]| (0..v.len()).min_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap_or(0);
        for _ in 1..n { let k = next(&free); free[k] += self.mean; }
        free[next(&free)] + self.slow
    }
    pub fn left(&self, age: f64) -> f64 { if age < self.mean { self.mean - age } else if age < self.slow { self.slow - age } else { self.mean } }
    pub fn a_month(&self, seconds: f64) -> f64 { seconds * self.hands as f64 / self.mean.max(1e-3) }
}

#[derive(Clone, Debug, Default)]
pub struct Time { pub quiet: Vec<f64>, pub wait: f64 }
impl Time {
    pub fn fits(&self, lane: &Lane, by_month: &[usize]) -> bool {
        let (mut now, mut sum) = (0.0, 0);
        for (quiet, n) in self.quiet.iter().zip(by_month) {
            sum += n;
            let (due, need) = (now + quiet, lane.done(sum));
            if *n > 0 && need > due + self.wait { return false; }
            now = due.max(need.min(due + self.wait));
        }
        true
    }
    pub fn until(&self, month: usize) -> f64 {
        let last = self.quiet.last().copied().unwrap_or_default();
        (0..=month).map(|m| self.quiet.get(m).copied().unwrap_or(last)).sum()
    }
}

pub struct Wish { pub lane: Option<String>, pub month: usize, pub late: Option<usize> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place { InTime, Late, None }

pub fn admit(lanes: &BTreeMap<String, Lane>, time: Option<&Time>, ranked: &[Wish]) -> Vec<Place> {
    let Some(time) = time else { return vec![Place::InTime; ranked.len()] };
    let mut taken: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut out: Vec<Place> = ranked.iter().map(|x| {
        let Some((id, lane)) = x.lane.as_deref().and_then(|l| lanes.get(l).map(|y| (l, y))) else { return Place::InTime };
        let n = taken.entry(id).or_insert_with(|| vec![0; time.quiet.len()]);
        n[x.month] += 1;
        if time.fits(lane, n) { Place::InTime } else { n[x.month] -= 1; Place::None }
    }).collect();
    for (id, lane) in lanes {
        if !lane.flying.is_empty() || taken.get(id.as_str()).is_some_and(|n| n.iter().any(|k| *k > 0)) { continue; }
        let mut n = 0;
        for (x, place) in ranked.iter().zip(&mut out).filter(|x| x.0.lane.as_ref() == Some(id)) {
            let Some(late) = x.late.filter(|_| n < lane.hands) else { continue };
            if lane.done(n + 1) <= time.until(x.month + late) { n += 1; *place = Place::Late; }
        }
    }
    out
}
