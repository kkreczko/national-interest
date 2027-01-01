use crate::{elections::{self, Entry}, parties, support, trail};
use ni_core::{prelude::*, rng::Rng};

pub const KINDS: [&str; 3] = ["village", "town", "city"];

fn bell(x: f64) -> f64 {
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * z);
    let tail = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429)))) * (-z * z).exp();
    if x >= 0.0 { 1.0 - 0.5 * tail } else { 0.5 * tail }
}

pub struct Cell { pub region: usize, pub kind: u8, pub voters: f64, pub votes: Vec<f64> }
fn aged(p: &Population, lo: usize, hi: usize) -> f64 {
    let (n, t) = p.ages.iter().zip(&p.town).take(hi).skip(lo).fold((0.0, 0.0), |s, (a, t)| { let n: f64 = a.iter().sum(); (s.0 + n, s.1 + n * t) });
    if n > 0.0 { t / n } else { p.urban() }
}
fn villages(r: &Region) -> [f64; 10] {
    let size = |k: usize| r.groups[k].size;
    let adults: f64 = (0..10).map(size).sum();
    let land = adults * (1.0 - aged(&r.pop, 4, AGE_BANDS));
    let farm = GroupKind::Farmers.i();
    let mut out = [f64::NAN; 10];
    out[farm] = if size(farm) > 0.0 { (land / size(farm)).min(1.0) } else { 0.0 };
    out[GroupKind::Retirees.i()] = 1.0 - aged(&r.pop, 13, AGE_BANDS);
    out[GroupKind::Students.i()] = 1.0 - aged(&r.pop, 3, 5);
    let (held, free) = (0..10).fold((0.0, 0.0), |s, k| if out[k].is_nan() { (s.0, s.1 + size(k)) } else { (s.0 + out[k] * size(k), s.1) });
    let rest = if free > 0.0 { ((land - held) / free).clamp(0.0, 1.0) } else { 0.0 };
    out.map(|x| if x.is_nan() { rest } else { x })
}
pub fn cells(co: &Country, data: &GameData) -> Vec<Cell> {
    let lifts = trail::lifts(co, data);
    let n = co.politics.parties.len();
    let mut out = vec![];
    for (i, r) in co.regions.iter().enumerate().filter(|(_, r)| r.groups.len() >= 10) {
        let land = villages(r);
        let d = &data.regions[r.id.i()];
        let centre = if r.pop.urban() > 0.0 { (d.city_pop / d.population.max(1.0) / r.pop.urban()).min(1.0) } else { 0.0 };
        for kind in 0..3u8 {
            let mut x = Cell { region: i, kind, voters: 0.0, votes: vec![0.0; n] };
            for (k, g) in r.groups.iter().enumerate().take(10) {
                let size = g.size * match kind { 0 => land[k], 1 => (1.0 - land[k]) * (1.0 - centre), _ => (1.0 - land[k]) * centre };
                x.voters += size;
                let came = size * elections::turnout(co, g, k);
                for (v, s) in x.votes.iter_mut().zip(support::cast(co, g, i, k, lifts.as_deref())) { *v += came * s; }
            }
            if x.votes.iter().sum::<f64>() > 0.0 { out.push(x); }
        }
    }
    out
}

fn spread_out(total: u32, w: &[f64]) -> Vec<u32> { elections::largest_remainder(w, total) }

pub fn record(ctx: &Ctx, co: &Country, kind: ElectionKind, first: Vec<f64>, result: &[f64], seats: u32, turn: &dyn Fn(usize, &[f64]) -> (Vec<f64>, Vec<f64>)) -> Box<Night> {
    let r = night_rules(ctx.data);
    let p = &co.politics;
    let n = p.parties.len();
    let cells = cells(co, ctx.data);
    let mut rng = ctx.rng("election_night", (co.id.0 as u64) << 2 | kind as u64);
    let many = r.zones.contains(&co.iso3);
    let zone = |c: &Cell| if many { -(ctx.data.regions[co.regions[c.region].id.i()].lon / 15.0).round() } else { 0.0 };
    let first_close = cells.iter().map(&zone).fold(f64::INFINITY, f64::min);
    let turned: Vec<(Vec<f64>, Vec<f64>)> = cells.iter().map(|c| turn(c.region, &c.votes)).collect();
    let cast: Vec<f64> = turned.iter().map(|x| x.0.iter().sum()).collect();
    let stations: f64 = cells.iter().map(|c| { let [m, s] = r.stations[c.kind as usize]; c.voters * 1000.0 / (m + s * s / 2.0).exp() }).sum();
    let asked = if p.regime.democratic() { spread_out((r.sample[0] as f64).min(stations).round() as u32, &cast) } else { vec![0; cells.len()] };
    let all: f64 = cast.iter().sum::<f64>().max(1e-12);
    let even: Vec<f64> = (0..n).map(|i| { let s: f64 = turned.iter().map(|x| x.1[i]).sum(); if s > 0.0 { result[i] * all / s } else { 0.0 } }).collect();
    let shares: Vec<f64> = (0..n).map(|i| turned.iter().map(|x| x.0[i]).sum::<f64>() / all).collect();
    let tone: Vec<f64> = p.parties.iter().map(|q| q.drivers.get("why.party.media").copied().unwrap_or(0.0)).collect();
    let usual: f64 = tone.iter().zip(&shares).map(|(t, s)| t * s).sum();
    let base = (r.answers / (1.0 - r.answers)).ln();
    let answers: Vec<f64> = tone.iter().map(|t| 1.0 / (1.0 + (-(base + r.refusal * (t - usual))).exp())).collect();
    let places = cells.iter().zip(&turned).zip(&asked).map(|((c, (truth, told)), k)| {
        let exit = if *k == 0 { vec![] } else {
            let said: Vec<f64> = truth.iter().zip(&answers).map(|(v, a)| v * a).collect();
            let s: f64 = said.iter().sum::<f64>().max(1e-12);
            let noise = (r.cluster + (1.0 - r.cluster) / r.sample[1] as f64) / *k as f64;
            let drawn: Vec<f64> = said.iter().map(|v| { let q = v / s; let z = rng.normal(); if q > 0.0 { (q + z * (q * (1.0 - q) * noise).sqrt()).max(0.0) } else { 0.0 } }).collect();
            let s: f64 = drawn.iter().sum::<f64>().max(1e-12);
            drawn.iter().map(|x| (x / s) as f32).collect()
        };
        Booth { region: co.regions[c.region].id, kind: c.kind, voters: c.voters, votes: told.iter().zip(&even).map(|(x, k)| x * k).collect(), asked: *k, exit, closes: zone(c) - first_close }
    }).collect();
    Box::new(Night { places, chamber: p.chamber.clone(), seats, lists: p.parties.iter().map(|q| q.list).collect(), ruled: p.government.coalition.clone(), seed: rng.next_u64(), answers: answers.iter().zip(&shares).map(|(a, s)| a * s).sum(), first })
}
pub fn keep(p: &mut Politics, data: &GameData) { for e in p.elections.iter_mut().rev().filter(|e| e.night.is_some()).skip(night_rules(data).kept) { e.night = None; } }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claim { First(u8), Majority(u8), Hung, Keeps, Loses, Enters(u8), Elected(u8) }
impl Claim {
    pub fn id(self) -> &'static str { match self { Claim::First(_) => "first", Claim::Majority(_) => "majority", Claim::Hung => "hung", Claim::Keeps => "keeps", Claim::Loses => "loses", Claim::Enters(_) => "enters", Claim::Elected(_) => "elected" } }
    pub fn party(self) -> Option<u8> { match self { Claim::First(i) | Claim::Majority(i) | Claim::Enters(i) | Claim::Elected(i) => Some(i), _ => None } }
}
pub struct Projection { pub votes: Vec<[f64; 3]>, pub seats: Vec<[u32; 3]>, pub lead: Vec<f64>, pub majority: Vec<f64>, pub stays: f64 }
pub struct Frame { pub hour: f64, pub done: Vec<f64>, pub counted: f64, pub stations: f64, pub votes: Vec<f64>, pub ahead: Option<Projection> }

fn leans(n: &Night, r: &NightRules, region: &[usize]) -> Vec<Vec<f64>> {
    let m = n.places[region[0]].votes.len();
    let share = |town: bool| {
        let mut v = vec![0.0; m];
        for p in region.iter().map(|i| &n.places[*i]).filter(|p| (p.kind > 0) == town) { for (a, b) in v.iter_mut().zip(&p.votes) { *a += b; } }
        let s: f64 = v.iter().sum();
        (s > 0.0).then(|| v.iter().map(|x| x / s).collect::<Vec<f64>>())
    };
    let (Some(land), Some(town)) = (share(false), share(true)) else { return vec![vec![0.0; m]; region.len()] };
    region.iter().map(|i| {
        let p = &n.places[*i];
        let cast = p.cast();
        let raw: Vec<f64> = town.iter().zip(&land).map(|(t, l)| cast * r.lean[p.kind as usize] * (t - l)).collect();
        let fit = raw.iter().zip(&p.votes).filter(|(l, _)| **l != 0.0).map(|(l, v)| 2.0 * v / l.abs()).fold(1.0, f64::min);
        raw.iter().map(|l| l * fit).collect()
    }).collect()
}

struct Guess { mean: Vec<f64>, var: f64 }
pub struct Count<'a> { n: &'a Night, r: &'a NightRules, pooled: f64, m: usize, cast: Vec<f64>, all: f64, regions: Vec<Vec<usize>>, guess: Vec<Guess>, nation: Vec<f64>, draws: Vec<Vec<f64>>, end: Vec<u32>, pub lean: Vec<Vec<f64>> }

impl<'a> Count<'a> {
    pub fn new(n: &'a Night, data: &'a GameData, end: &[u32]) -> Count<'a> {
        let r = night_rules(data);
        let m = n.places.first().map_or(0, |p| p.votes.len());
        let cast: Vec<f64> = n.places.iter().map(Booth::cast).collect();
        let mut regions: Vec<Vec<usize>> = vec![];
        for (i, p) in n.places.iter().enumerate() { match regions.last_mut().filter(|l| n.places[l[0]].region == p.region) { Some(l) => l.push(i), None => regions.push(vec![i]) } }
        let known: Vec<usize> = (0..n.places.len()).filter(|i| !n.places[*i].exit.is_empty()).collect();
        let weight: f64 = known.iter().map(|i| cast[*i]).sum::<f64>().max(1e-12);
        let nation: Vec<f64> = (0..m).map(|j| known.iter().map(|i| cast[*i] * n.places[*i].exit[j] as f64).sum::<f64>() / weight).collect();
        let noise = |k: u32| (r.cluster + (1.0 - r.cluster) / r.sample[1] as f64) / k.max(1) as f64;
        let seen: f64 = known.iter().map(|i| { let p = &n.places[*i]; cast[*i] * (0..m).map(|j| (p.exit[j] as f64 - nation[j]).powi(2)).sum::<f64>() }).sum::<f64>() / weight / nation.iter().map(|x| x * (1.0 - x)).sum::<f64>().max(1e-9);
        let heard = known.iter().map(|i| cast[*i] * noise(n.places[*i].asked)).sum::<f64>() / weight;
        let apart = (seen - heard).max(noise(r.sample[0]));
        let guess = n.places.iter().map(|p| {
            if p.exit.is_empty() { return Guess { mean: nation.clone(), var: apart }; }
            let (a, b) = (1.0 / noise(p.asked), 1.0 / apart);
            Guess { mean: (0..m).map(|j| (p.exit[j] as f64 * a + nation[j] * b) / (a + b)).collect(), var: 1.0 / (a + b) }
        }).collect();
        let mut rng = Rng::new(n.seed);
        let draws = if known.is_empty() { vec![] } else { (0..r.draws).map(|_| (0..m * (n.places.len() + 1 + KINDS.len())).map(|_| rng.normal()).collect()).collect() };
        let all = cast.iter().sum();
        let lean = regions.iter().flat_map(|l| leans(n, r, l)).collect();
        Count { n, r, lean, pooled: crate::rules::rules(data).parties.pooled, m, all, cast, regions, guess, nation, draws, end: end.to_vec() }
    }
    fn part(&self, i: usize, hour: f64) -> (f64, f64) {
        let p = &self.n.places[i];
        let [mean, sd] = self.r.stations[p.kind as usize];
        let size = (hour - p.closes - self.r.open) / (self.r.ballot * (self.cast[i] / p.voters.max(1e-12)).max(1e-6));
        if size >= self.r.most { return (1.0, 1.0); }
        if size <= 1.0 { return (0.0, 0.0); }
        let of = |x: f64, by: f64| bell((x.ln() - mean) / sd - by);
        (of(size, sd) / of(self.r.most, sd), of(size, 0.0) / of(self.r.most, 0.0))
    }
    fn share(&self, hour: f64) -> f64 { (0..self.cast.len()).map(|i| self.part(i, hour).0 * self.cast[i]).sum::<f64>() / self.all.max(1e-12) }
    fn last(&self) -> f64 { (0..self.cast.len()).map(|i| { let p = &self.n.places[i]; p.closes + self.r.open + self.r.ballot * self.r.most * self.cast[i] / p.voters.max(1e-12) }).fold(0.0, f64::max) }
    fn when(&self, reached: &dyn Fn(f64) -> bool, mut lo: f64, mut hi: f64) -> f64 { for _ in 0..40 { let mid = (lo + hi) / 2.0; if reached(mid) { hi = mid; } else { lo = mid; } } hi }
    pub fn hours(&self) -> Vec<f64> {
        let closed = self.n.places.iter().map(|p| p.closes).fold(0.0, f64::max);
        let end = self.last();
        let mut out: Vec<f64> = self.n.places.iter().map(|p| p.closes).collect();
        for k in 1..self.r.steps { let q = k as f64 / self.r.steps as f64; out.push(self.when(&|h| self.share(h) >= q, 0.0, end)); }
        out.push(end);
        out.retain(|h| *h <= closed || self.share(*h) > 0.0);
        out.sort_by(f64::total_cmp);
        out.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        out
    }
    fn got(&self, i: usize, f: f64) -> impl Iterator<Item = f64> + '_ { self.n.places[i].votes.iter().zip(&self.lean[i]).map(move |(v, l)| (v * f - l * f * (1.0 - f) / 2.0).max(0.0)) }
    fn done(&self, hour: f64) -> Vec<f64> { (0..self.cast.len()).map(|i| self.part(i, hour).0).collect() }
    fn told(&self, done: &[f64]) -> Vec<f64> { let mut v = vec![0.0; self.m]; for (i, f) in done.iter().enumerate() { for (a, b) in v.iter_mut().zip(self.got(i, *f)) { *a += b; } } v }
    fn pool(&self, table: &[Vec<f64>]) -> Vec<Vec<f64>> { parties::pooled_by(&self.n.lists, self.pooled, table) }
    fn seats(&self, table: &[Vec<f64>], votes: &[f64]) -> Vec<u32> {
        let mut s = elections::allocate(&self.n.chamber, &self.pool(table), self.n.seats);
        parties::share_out_by(&self.n.lists, votes, &mut s);
        s
    }
    pub fn frame(&self, hour: f64) -> Frame {
        let done = self.done(hour);
        let votes = self.told(&done);
        let counted = votes.iter().sum::<f64>() / self.all.max(1e-12);
        let size = |i: usize| { let p = &self.n.places[i]; let [m, s] = self.r.stations[p.kind as usize]; p.voters / (m + s * s / 2.0).exp() };
        let every: f64 = (0..done.len()).map(size).sum::<f64>().max(1e-12);
        let stations = (0..done.len()).map(|i| self.part(i, hour).1 * size(i)).sum::<f64>() / every;
        let closed = self.n.places.iter().all(|p| p.closes <= hour + 1e-6);
        let ahead = (closed && !self.draws.is_empty()).then(|| self.project(&done));
        Frame { hour, done, counted, stations, votes, ahead }
    }
    fn project(&self, done: &[f64]) -> Projection {
        let (m, places) = (self.m, &self.n.places);
        let bend: Vec<(f64, f64)> = (0..m).map(|j| {
            let q = self.nation[j].clamp(1e-4, 1.0 - 1e-4);
            let prior = self.r.record.powi(2) / (q * (1.0 - q));
            let (mut real, mut said, mut noise, mut drift) = (0.0, 0.0, 0.0, 0.0);
            for (i, f) in done.iter().enumerate().filter(|x| *x.1 > 0.0) {
                let (g, v) = (&self.guess[i], self.cast[i] * f);
                real += self.got(i, *f).nth(j).unwrap_or(0.0);
                drift += v * (1.0 - f) * self.r.drift[places[i].kind as usize] * (g.mean[j] * (1.0 - g.mean[j])).sqrt();
                said += v * g.mean[j];
                noise += v * v * g.mean[j] * (1.0 - g.mean[j]) * g.var;
            }
            if real <= 0.0 || said <= 0.0 { return (0.0, prior.sqrt()); }
            let var = ((noise + drift * drift) / (said * said)).max(1e-9);
            ((real / said).ln() * prior / (prior + var), (prior * var / (prior + var)).sqrt())
        }).collect();
        let runs = self.draws.len();
        let (mut votes, mut seats) = (vec![Vec::with_capacity(runs); m], vec![Vec::with_capacity(runs); m]);
        let (mut lead, mut majority, mut stays) = (vec![0.0; m], vec![0.0; m], 0.0);
        let one = 1.0 / runs as f64;
        let whole = done.iter().all(|f| *f >= 1.0);
        let over = self.n.seats / 2 + 1;
        for z in &self.draws {
            let mut table = vec![vec![0.0; m]; self.regions.len()];
            for (row, list) in table.iter_mut().zip(&self.regions) {
                for &i in list {
                    let (f, p, g) = (done[i], &places[i], &self.guess[i]);
                    let got: Vec<f64> = self.got(i, f).collect();
                    for (a, b) in row.iter_mut().zip(&got) { *a += b; }
                    let left = self.cast[i] * (1.0 - f);
                    if left <= 0.0 { continue; }
                    let [mean, sd] = self.r.stations[p.kind as usize];
                    let heard = p.voters * 1000.0 * f / (mean + sd * sd / 2.0).exp() / self.r.cluster;
                    let slide = self.r.drift[p.kind as usize];
                    let (own, seen) = (1.0 / g.var, if heard > 0.0 { 1.0 / (1.0 / heard + slide * slide) } else { 0.0 });
                    let k = seen / (seen + own);
                    let (off, slide) = (((1.0 - k).powi(2) * g.var + if heard > 0.0 { k * k / heard } else { 0.0 }).sqrt(), k * slide);
                    let here = self.cast[i] * f;
                    let shared = m * (places.len() + 1 + p.kind as usize);
                    let mut rest: Vec<f64> = (0..m).map(|j| {
                        let q = g.mean[j] * (bend[j].0 + bend[j].1 * z[j]).exp();
                        let q = q * (1.0 - k) + if here > 0.0 { got[j] / here * k } else { 0.0 };
                        if q <= 0.0 { 0.0 } else { (q + (z[m * (i + 1) + j] * off + z[shared + j] * slide) * (q * (1.0 - q).max(0.0)).sqrt()).max(0.0) }
                    }).collect();
                    let s: f64 = rest.iter().sum::<f64>().max(1e-12);
                    rest.iter_mut().for_each(|x| *x *= left / s);
                    for (a, b) in row.iter_mut().zip(&rest) { *a += b; }
                }
            }
            let v: Vec<f64> = (0..m).map(|j| table.iter().map(|r| r[j]).sum::<f64>() / self.all).collect();
            if let Some(i) = (0..m).max_by(|a, b| v[*a].total_cmp(&v[*b])) { lead[i] += one; }
            if self.n.seats > 0 {
                let s = if whole && !self.end.is_empty() { self.end.clone() } else { self.seats(&table, &v) };
                for j in 0..m { if s[j] >= over { majority[j] += one; } seats[j].push(s[j]); }
                if self.n.ruled.iter().filter_map(|i| s.get(*i as usize)).sum::<u32>() >= over { stays += one; }
            }
            for j in 0..m { votes[j].push(v[j]); }
        }
        let (lo, hi) = ((1.0 - self.r.band) / 2.0, (1.0 + self.r.band) / 2.0);
        let at = |q: f64| ((runs as f64 * q).floor() as usize).min(runs - 1);
        let votes = votes.into_iter().map(|mut v| { v.sort_by(f64::total_cmp); [v[at(lo)], v[at(0.5)], v[at(hi)]] }).collect();
        let seats = if self.n.seats == 0 { vec![] } else { seats.into_iter().map(|mut v: Vec<u32>| { v.sort_unstable(); [v[at(lo)], v[at(0.5)], v[at(hi)]] }).collect() };
        Projection { votes, seats, lead, majority, stays }
    }
    fn least(&self, done: &[f64], ours: &dyn Fn(usize) -> bool) -> u32 {
        let (n, m, total) = (self.n, self.m, self.n.seats);
        let head = |i: usize| n.lists.get(i).copied().flatten().map_or(i, |h| h as usize);
        let clean: Vec<bool> = (0..m).map(|h| (0..m).filter(|i| head(*i) == h).all(ours)).collect();
        let joint = n.lists.iter().any(Option::is_some);
        let table: Vec<Vec<f64>> = self.regions.iter().map(|l| { let mut v = vec![0.0; m]; for &i in l { for (a, b) in v.iter_mut().zip(self.got(i, done[i])) { *a += b; } } v }).collect();
        let pooled = self.pool(&table);
        let sizes: Vec<f64> = self.regions.iter().map(|l| l.iter().map(|i| self.cast[*i]).sum()).collect();
        let local = total - (total as f64 * (1.0 - n.chamber.district_part())).floor() as u32;
        let mut out = 0;
        if total > local {
            let mut v: Vec<f64> = (0..m).map(|h| if clean[h] { pooled.iter().map(|r| r[h]).sum::<f64>() } else { 0.0 }).map(|x| if x / self.all >= n.chamber.threshold { x } else { 0.0 }).collect();
            v.push(self.all - (0..m).filter(|h| clean[*h]).map(|h| pooled.iter().map(|r| r[h]).sum::<f64>()).sum::<f64>());
            out += elections::dhondt(&v, total - local)[..m].iter().sum::<u32>();
        }
        if local > 0 {
            for ((row, k), (list, size)) in pooled.iter().zip(elections::largest_remainder(&sizes, local)).zip(self.regions.iter().zip(&sizes)) {
                let share: Vec<f64> = row.iter().map(|x| x / size.max(1e-12)).collect();
                if !joint && list.iter().all(|i| done[*i] >= 1.0) {
                    let s = elections::largest_remainder(&share.iter().map(|x| x.powf(elections::BIAS)).collect::<Vec<_>>(), k);
                    out += (0..m).filter(|h| clean[*h]).map(|h| s[h]).sum::<u32>();
                    continue;
                }
                let k = if joint { k.saturating_sub(1) } else { k };
                let mine: Vec<f64> = (0..m).filter(|h| clean[*h]).map(|h| share[h].powf(elections::BIAS)).collect();
                let other = (1.0 - (0..m).filter(|h| clean[*h]).map(|h| share[h]).sum::<f64>()).max(0.0).powf(elections::BIAS);
                let sum = (mine.iter().sum::<f64>() + other).max(1e-300);
                out += mine.iter().map(|x| (x / sum * k as f64 - 1e-9).max(0.0).floor() as u32).sum::<u32>();
            }
        }
        out
    }
    pub fn sure(&self, hour: f64) -> Vec<Claim> {
        let done = self.done(hour);
        let v = self.told(&done);
        let left = (self.all - v.iter().sum::<f64>()).max(0.0);
        let mut out = vec![];
        let Some(top) = (0..self.m).max_by(|a, b| v[*a].total_cmp(&v[*b])) else { return out };
        let next = (0..self.m).filter(|i| *i != top).map(|i| v[i]).fold(0.0, f64::max);
        if v[top] > next + left { out.push(if self.n.seats == 0 { Claim::Elected(top as u8) } else { Claim::First(top as u8) }); }
        if self.n.seats == 0 { return out; }
        let over = self.n.seats / 2 + 1;
        let full = done.iter().all(|x| *x >= 1.0) && !self.end.is_empty();
        let least = |ours: &dyn Fn(usize) -> bool| if full { (0..self.m).filter(|i| ours(*i)).map(|i| self.end[i]).sum() } else { self.least(&done, ours) };
        if let Some(i) = (0..self.m).find(|i| least(&|x| x == *i) >= over) { out.push(Claim::Majority(i as u8)); }
        else if (0..self.m).all(|i| least(&|x| x != i) >= self.n.seats - over + 1) { out.push(Claim::Hung); }
        let ruled = |x: usize| self.n.ruled.contains(&(x as u8));
        if !self.n.ruled.is_empty() { if least(&ruled) >= over { out.push(Claim::Keeps); } else if least(&|x| !ruled(x)) >= self.n.seats - over + 1 { out.push(Claim::Loses); } }
        if self.n.chamber.threshold > 0.0 && self.n.chamber.district_part() < 1.0 { for (i, x) in v.iter().enumerate() { if self.n.lists.get(i).copied().flatten().is_none() && x / self.all >= self.n.chamber.threshold { out.push(Claim::Enters(i as u8)); } } }
        out
    }
    pub fn moments(&self, hours: &[f64]) -> Vec<(f64, Claim)> {
        let mut out: Vec<(f64, Claim)> = vec![];
        let mut before = 0.0;
        for h in hours {
            for c in self.sure(*h) {
                if out.iter().any(|x| x.1 == c) { continue; }
                out.push((self.when(&|t| self.sure(t).contains(&c), before, *h), c));
            }
            before = *h;
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
    pub fn poll(&self) -> Vec<f64> { self.nation.clone() }
}

pub struct Reason { pub rule: &'static str, pub with: Vec<u8>, pub region: Option<RegionId>, pub share: f64 }
pub fn reasons(n: &Night, kept: f64, seats: &[u32]) -> Vec<Option<Reason>> {
    let m = n.places.first().map_or(0, |p| p.votes.len());
    if n.seats == 0 || n.chamber.threshold <= 0.0 || n.chamber.district_part() >= 1.0 { return (0..m).map(|_| None).collect(); }
    let mut table: Vec<(RegionId, Vec<f64>)> = vec![];
    for p in &n.places { if table.last().is_none_or(|l| l.0 != p.region) { table.push((p.region, vec![0.0; m])); } for (a, b) in table.last_mut().unwrap().1.iter_mut().zip(&p.votes) { *a += b; } }
    let raw: Vec<Vec<f64>> = table.iter().map(|x| x.1.clone()).collect();
    let lists = parties::pooled_by(&n.lists, kept, &raw);
    let part = |rows: &[Vec<f64>], i: usize| rows.iter().map(|r| r[i]).sum::<f64>() / rows.iter().flatten().sum::<f64>().max(1e-12);
    let nobody = (0..m).all(|i| elections::entry(&n.chamber, &lists, i) == Entry::Below);
    (0..m).map(|i| {
        let own = part(&raw, i);
        let sits = seats.get(i).is_some_and(|s| *s > 0);
        if own >= n.chamber.threshold && sits || own <= 0.0 { return None; }
        let head = n.lists.get(i).copied().flatten().map_or(i, |h| h as usize);
        let with: Vec<u8> = std::iter::once(head).chain((0..m).filter(|j| *j != head && n.lists.get(*j).copied().flatten() == Some(head as u8))).map(|j| j as u8).collect();
        let (share, joint) = (part(&lists, head), with.len() > 1);
        Some(match elections::entry(&n.chamber, &lists, head) {
            Entry::Region(r) if sits => Reason { rule: "region", with, region: Some(table[r].0), share: lists[r][head] / lists[r].iter().sum::<f64>().max(1e-12) },
            Entry::Over if joint => Reason { rule: "list", with, region: None, share },
            _ if sits && n.chamber.district_part() > 0.0 => Reason { rule: "district", with, region: None, share },
            _ if sits && nobody => Reason { rule: "nobody", with, region: None, share },
            _ => Reason { rule: if joint { "list_below" } else { "below" }, with, region: None, share },
        })
    }).collect()
}
