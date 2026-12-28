use ni_core::{model::climate::Weather, prelude::*, rayon::prelude::*};
use serde::Deserialize;

pub const MODES: usize = 48;
const YEARS: usize = 120;
pub const BUCKET: f64 = 150.0;

#[derive(Deserialize)]
struct Raw {
    id: String, t: [f64; 12], ts: [f64; 12], p: [f64; 12], ps: [f64; 12], w: [f64; 12], ws: [f64; 12], s: [f64; 12], ss: [f64; 12],
    warm: f64, elev: f64, low: f64, river: f64, quake: f64, quake_max: f64,
    #[serde(default)] storm: f64, #[serde(default)] storm_kt: f64, #[serde(default)] storm_season: [f64; 12], #[serde(default)] storm_est: bool,
}
#[derive(Deserialize)]
struct Patterns { lag: Vec<f64>, rest: [f64; 2], temp: Vec<Vec<f32>>, rain: Vec<Vec<f32>> }

#[derive(Clone, Debug, Default)]
pub struct Zone {
    pub lat: f64, pub lon: f64, pub area: f64, pub coastal: bool, pub arable: f64,
    pub t: [f64; 12], pub ts: [f64; 12], pub p: [f64; 12], pub sigma: [f64; 12], pub wind: [f64; 12], pub wind_s: [f64; 12], pub sun: [f64; 12], pub sun_s: [f64; 12],
    pub warm: f64, pub long: f64, pub begun: f64, pub best: [f64; 3], pub usual: [[f64; 12]; 3], pub elev: f64, pub low: f64, pub river: f64, pub quake: f64, pub quake_max: f64,
    pub storm: f64, pub storm_kt: f64, pub season: [f64; 12], pub storm_est: bool,
    pub load_t: Vec<f32>, pub load_p: Vec<f32>, pub left: [f64; 2],
    pub grow: [f64; 12], pub fuel: f64,
    pub soil: [f64; 12], pub soil_s: [f64; 12], pub soil_low: [f64; 12], pub flow: [f64; 12], pub thirst: [f64; 12], pub peak: f64, pub peak_s: f64,
    pub hot: f64, pub frost: f64, pub fire: f64, pub hdd: [f64; 12], pub cdd: [f64; 12], pub crop: f64, pub hydro: f64,
    pub near: Vec<(usize, f64)>, pub dir: [f64; 3],
}
pub struct Stat { pub farms: Vec<(IndustryId, Vec<(GoodId, f64)>)>, pub zones: Vec<Zone>, pub lag: Vec<f64>, pub rest: [f64; 2], pub start: Vec<Weather> }

pub struct Push { pub temp: f64, pub rain: f64, pub wind: f64, pub sun: f64, pub storm: f64, pub warming: f64 }

pub fn degrees(t: f64) -> [f64; 2] { [(16.0 - t).max(0.0) * 30.0, (t - 20.0).max(0.0) * 30.0] }
pub fn km(a: &Zone, b: &Zone) -> f64 { (a.dir[0] * b.dir[0] + a.dir[1] * b.dir[1] + a.dir[2] * b.dir[2]).clamp(-1.0, 1.0).acos() * 6371.0 }

impl Zone {
    pub fn shift(&self, warming: f64) -> f64 { self.warm * warming.min(self.begun) + self.long * (warming - self.begun).max(0.0) }
    pub fn rained(&self, m: usize, z: f64) -> f64 { self.p[m] * (self.sigma[m] * z.min(3.2) - 0.5 * self.sigma[m] * self.sigma[m]).exp() }
    fn water(&self, o: &Weather, m: usize, x: &Push) -> Weather {
        let temp = self.t[m] + self.shift(x.warming) + self.ts[m] * x.temp;
        let burst = if x.storm > 0.0 { (60.0 + 3.0 * (x.storm - 64.0)) * (80000.0 / self.area).min(1.0) } else { 0.0 };
        let rain = self.rained(m, x.rain) * (1.0 + 0.03 * x.warming) + burst;
        let sun = (1.0 + self.sun_s[m] * (0.8 * x.sun - 0.6 * x.rain)).clamp(0.3, 1.8);
        let curve = 0.6108 * (17.27 * temp / (temp + 237.3)).exp() * 4098.0 / (temp + 237.3).powi(2);
        let pet = (18.3 * curve / (curve + 0.066) * self.sun[m] * sun / 2.45 - 3.6).max(2.0);
        let frozen = ((1.0 - temp) / 4.0).clamp(0.0, 1.0);
        let snow = o.snow as f64 + rain * frozen;
        let melt = snow.min(45.0 * temp.max(0.0));
        let (mut soil, mut run, mut drunk) = (o.soil as f64 * BUCKET, 0.0, 0.0);
        for _ in 0..2 {
            let water = (rain * (1.0 - frozen) + melt) / 2.0;
            let quick = water * (soil / BUCKET).powi(2) * 0.8;
            soil += water - quick;
            let et = (pet / 2.0 * (soil / BUCKET * 1.7).min(1.0)).min(soil);
            soil -= et;
            drunk += et;
            let over = (soil - BUCKET).max(0.0);
            soil -= over;
            run += quick + over;
        }
        let ground = o.ground as f64 + run;
        let flow = ground * (0.75 - 0.35 * self.river);
        Weather { temp: temp as f32, temp_norm: self.t[m] as f32, rain: rain as f32, rain_norm: self.p[m] as f32, soil: (soil / BUCKET) as f32, snow: (snow - melt) as f32, ground: (ground - flow) as f32, flow: flow as f32,
            wind: (1.0 + self.wind_s[m] * x.wind).clamp(0.4, 1.8) as f32, sun: sun as f32, storm: x.storm as f32, thirst: (drunk / pet) as f32, ..*o }
    }
    fn signs(&self, o: &Weather, w: &mut Weather, m: usize) {
        let gap = self.soil[m] - w.soil as f64;
        let sdi = if gap > 0.0 { gap / self.soil_low[m].max(0.035) } else { gap / self.soil_s[m].max(0.05) }.clamp(-3.0, 3.5);
        w.dry = (0.72 * o.dry as f64 + 0.28 * sdi) as f32;
        w.flood = if self.peak > 8.0 { ((w.flow as f64 - self.peak) / self.peak_s.max(6.0)) as f32 } else { -3.0 };
        w.heat = (w.temp as f64 - self.hot) as f32;
        w.cold = (self.frost - w.temp as f64) as f32;
        w.fire = self.danger(w) as f32;
        let stress = (w.thirst as f64 / self.thirst[m].max(0.02)).min(1.6) - 1.0;
        let warmth = |t: f64| ((t - 4.0) / 16.0).clamp(0.0, 1.0);
        let below = self.t[m] - w.temp as f64;
        let chill = if below > 0.0 && warmth(self.t[m]) > 0.0 { (1.0 - (warmth(w.temp as f64 + 0.3) / warmth(self.t[m])).min(1.0) + 0.04 * (below - 0.3).max(0.0)).clamp(0.0, 0.95) } else { 0.0 };
        let goal = 1.0 - chill + (0.75 * stress).clamp(-0.75, 0.15) - (0.05 * (w.heat as f64 + 1.0)).clamp(0.0, 0.4) - (0.06 * w.flood as f64).clamp(0.0, 0.3);
        let goal = goal.max(0.02);
        w.crop = (o.crop as f64 + (goal - o.crop as f64) * self.grow[m] * 0.4) as f32;
        for k in 0..3 { let over = (w.temp as f64 - self.best[k]).max(0.0) - self.usual[k][m]; w.baked[k] = (o.baked[k] as f64 + (over - o.baked[k] as f64) * self.grow[m] * 0.4) as f32; }
        w.hydro = (o.hydro as f64 * 0.65 + 0.35 * (w.flow as f64 + 4.0) / (self.flow[m] + 4.0)).min(2.0) as f32;
    }
    pub fn danger(&self, w: &Weather) -> f64 { self.fuel * ((w.dry as f64 + 0.6) / 2.0).max(0.0) * ((w.temp as f64 - 12.0) / 12.0).clamp(0.0, 1.8) * (1.15 - w.soil as f64).max(0.1) * (w.wind as f64).powi(2) }
    pub fn step(&self, o: &Weather, m: usize, x: &Push) -> Weather { let mut w = self.water(o, m, x); self.signs(o, &mut w, m); w }

    fn calibrate(&mut self, st: &[Vec<f64>], i: usize, rest: [f64; 2]) -> Weather {
        let mut rng = Rng::derive(0x5EED, 0, "climate.norms", i as u64);
        let mut w = Weather { soil: 0.6, crop: 1.0, hydro: 1.0, ..Default::default() };
        let mut left = [0.0; 2];
        let mut all: Vec<Weather> = Vec::with_capacity(YEARS * 12);
        for (n, modes) in st.iter().enumerate() {
            for k in 0..2 { left[k] = rest[k] * left[k] + (1.0 - rest[k] * rest[k]).sqrt() * rng.normal(); }
            let z = self.pull(modes.iter().map(|x| *x as f32), left);
            w = self.water(&w, n % 12, &Push { temp: z[0], rain: z[1], wind: rng.normal(), sun: rng.normal(), storm: 0.0, warming: 0.0 });
            all.push(w);
        }
        let all = &all[120..];
        let years = (all.len() / 12) as f64;
        let mean = |f: &dyn Fn(&Weather) -> f64| -> [f64; 12] { std::array::from_fn(|m| all.iter().skip(m).step_by(12).map(f).sum::<f64>() / years) };
        self.soil = mean(&|w| w.soil as f64);
        let sq = mean(&|w| (w.soil as f64).powi(2));
        self.soil_s = std::array::from_fn(|m| (sq[m] - self.soil[m] * self.soil[m]).max(0.0).sqrt());
        self.soil_low = std::array::from_fn(|m| { let mut v: Vec<f64> = all.iter().skip(m).step_by(12).map(|w| w.soil as f64).collect(); v.sort_by(f64::total_cmp); (self.soil[m] - v[v.len() / 10]) / 1.28 });
        self.flow = mean(&|w| w.flow as f64);
        self.thirst = mean(&|w| w.thirst as f64);
        self.hdd = mean(&|w| degrees(w.temp as f64)[0]);
        self.cdd = mean(&|w| degrees(w.temp as f64)[1]);
        let tail = |v: Vec<f64>| { let n = v.len() as f64; let a = v.iter().sum::<f64>() / n; (a, (v.iter().map(|x| (x - a).powi(2)).sum::<f64>() / n).sqrt()) };
        let top = |v: &[Weather], f: &dyn Fn(&Weather) -> f64| v.chunks(12).map(|y| y.iter().map(f).fold(f64::MIN, f64::max)).collect::<Vec<f64>>();
        (self.peak, self.peak_s) = tail(top(all, &|w| w.flow as f64));
        let (hot, hot_s) = tail(top(all, &|w| w.temp as f64));
        self.hot = (hot + 1.5 * hot_s).max(21.0);
        let (frost, frost_s) = tail(top(all, &|w| -w.temp as f64));
        self.frost = (-frost - 1.35 * frost_s).min(0.0);
        let mut full = all.to_vec();
        for n in 0..full.len() { let o = if n > 0 { full[n - 1] } else { Weather { crop: 1.0, hydro: 1.0, ..Default::default() } }; let mut x = full[n]; self.signs(&o, &mut x, n % 12); full[n] = x; }
        let (fire, fire_s) = tail(top(&full, &|w| w.fire as f64));
        self.fire = (fire + 1.6 * fire_s).max(0.35);
        let n = full.len() as f64;
        self.crop = full.iter().map(|w| w.crop as f64).sum::<f64>() / n;
        self.hydro = full.iter().map(|w| w.hydro as f64).sum::<f64>() / n;
        *full.last().unwrap_or(&w)
    }
    pub fn pull(&self, modes: impl Iterator<Item = f32>, left: [f64; 2]) -> [f64; 2] {
        let (mut a, mut b) = (0.0f32, 0.0f32);
        for ((m, x), y) in modes.zip(&self.load_t).zip(&self.load_p) { a += m * x; b += m * y; }
        [a as f64 + self.left[0] * left[0], b as f64 + self.left[1] * left[1]]
    }
}

pub fn drift(modes: &mut [f64], lag: &[f64], rng: &mut Rng) { for (x, l) in modes.iter_mut().zip(lag) { *x = l * *x + (1.0 - l * l).sqrt() * rng.normal(); } }

impl Stat {
    pub fn load(d: &GameData) -> Stat {
        let raw: Vec<Raw> = serde_json::from_value(d.extra("climate/regions.json").expect("missing data/climate/regions.json")).expect("bad file data/climate/regions.json");
        let pat: Patterns = serde_json::from_value(d.extra("climate/patterns.json").expect("missing data/climate/patterns.json")).expect("bad file data/climate/patterns.json");
        let raw: std::collections::BTreeMap<String, Raw> = raw.into_iter().map(|r| (r.id.clone(), r)).collect();
        let mut zones: Vec<Zone> = d.regions.iter().enumerate().map(|(i, r)| {
            let x = raw.get(&r.id).unwrap_or_else(|| panic!("no climate for region {}", r.id));
            let c = &d.countries[d.find_country(&r.iso3).expect("country of the region").i()];
            let load = |v: &[Vec<f32>]| v.iter().map(|k| k[i] / 100.0).collect::<Vec<f32>>();
            let (load_t, load_p) = (load(&pat.temp), load(&pat.rain));
            let left = |v: &[f32]| (1.0 - v.iter().map(|a| (a * a) as f64).sum::<f64>()).max(0.02).sqrt();
            let p: [f64; 12] = std::array::from_fn(|m| x.p[m] * 30.4);
            let year: f64 = p.iter().sum();
            let (a, b) = (r.lat.to_radians(), r.lon.to_radians());
            let grow: [f64; 12] = std::array::from_fn(|m| ((x.t[m] - 5.0) / 10.0).clamp(0.0, 1.0));
            Zone { lat: r.lat, lon: r.lon, area: r.area_km2.max(50.0), coastal: r.coastal, arable: r.arable, t: x.t, ts: x.ts, p, sigma: x.ps.map(|v| (1.0 + v * v).ln().sqrt().min(1.2)), wind: x.w, wind_s: x.ws, sun: x.s, sun_s: x.ss,
                warm: x.warm, elev: x.elev, low: x.low, river: x.river, quake: x.quake, quake_max: x.quake_max, storm: x.storm, storm_kt: x.storm_kt, season: x.storm_season, storm_est: x.storm_est,
                left: [left(&load_t), left(&load_p)], load_t, load_p, grow, fuel: ((year - 150.0) / 500.0).clamp(0.0, 1.0) * (0.35 + 1.3 * c.ind("forest")).min(1.0), dir: [a.cos() * b.cos(), a.cos() * b.sin(), a.sin()], ..Default::default() }
        }).collect();
        let near: Vec<Vec<(usize, f64)>> = zones.par_iter().map(|a| { let mut v: Vec<(usize, f64)> = zones.iter().enumerate().map(|(j, b)| (j, km(a, b))).filter(|x| x.1 > 0.1 && x.1 < 2500.0).collect(); v.sort_by(|a, b| a.1.total_cmp(&b.1)); v.truncate(8); v }).collect();
        for (z, n) in zones.iter_mut().zip(near) { z.near = n; }
        let mut rng = Rng::derive(0x5EED, 1, "climate.norms", 0);
        let mut modes = vec![0.0; MODES];
        let series: Vec<Vec<f64>> = (0..YEARS * 12).map(|_| { drift(&mut modes, &pat.lag, &mut rng); modes.clone() }).collect();
        let start = zones.par_iter_mut().enumerate().map(|(i, z)| z.calibrate(&series, i, pat.rest)).collect();
        let farms = crate::disaster::FARMS.iter().filter_map(|k| d.find_industry(k)).map(|i| (i, d.industries[i.i()].outputs.clone())).collect();
        let hot = crate::heat::table(d);
        let begun = crate::weather::table(d).now(d);
        for z in &mut zones {
            (z.long, z.begun, z.best) = (z.warm.max(hot.least), begun, hot.crops.map(|c| c[0]));
            z.usual = z.best.map(|best| std::array::from_fn(|m| crate::heat::above(z.t[m] + z.warm * begun, best, z.ts[m])));
        }
        Stat { farms, zones, lag: pat.lag, rest: pat.rest, start }
    }
}
