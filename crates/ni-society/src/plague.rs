use crate::{P, stat::km};
use ni_core::{prelude::*, rayon::prelude::*};
use EntityRef as E;

const STEPS: usize = 5;
const DAYS: f64 = 3.0;
const MONTH: f64 = 2.0 * STEPS as f64 * DAYS;
const BAR: f64 = 0.94;
const MOST: f64 = 0.9;
pub(crate) const LEVELS: [&str; 7] = ["borders", "lockdown", "testing", "masks", "mandate", "secrecy", "schools"];

pub struct Kind { pub id: String, code: String, weight: f64, pub r0: f64, hidden: f64, latent: f64, sick: f64, season: f64, memory: f64, mutation: f64, pub lethal: Vec<f64>, tropic: f64, farm: f64, lab: f64, wide: f64 }
pub fn kinds(d: &GameData) -> &'static (Vec<Kind>, f64) {
    d.table(|d| {
        let v = d.extra("society/plagues.json").unwrap_or_default();
        let list = v["templates"].as_object().into_iter().flatten().map(|(id, x)| {
            let n = |k: &str| x[k].as_f64().unwrap_or(0.0);
            Kind { id: id.clone(), code: x["code"].as_str().unwrap_or("X").into(), weight: n("weight"), r0: n("r0"), hidden: n("hidden"), wide: x["wide"].as_f64().unwrap_or(0.55), latent: n("latent").max(1.0), sick: n("sick").max(1.0), season: n("season"), memory: n("memory").max(1.0), mutation: n("mutation"), lethal: x["lethal"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect(), tropic: n("tropic"), farm: n("farm"), lab: n("lab") }
        }).collect();
        (list, v["years_between"].as_f64().unwrap_or(5.0))
    })
}
#[derive(serde::Deserialize)]
struct Gauge { full: f64, #[serde(default)] most: f64, weight: f64 }
#[derive(serde::Deserialize)]
struct Door { borders: f64, testing: f64, stability: f64, survival: f64, growth: f64 }
#[derive(serde::Deserialize)]
struct Order { months: i32, budget: f64, dosed: f64, stability: f64, survival: f64, growth: f64, wealth: f64 }
#[derive(serde::Deserialize)]
struct Alarm { ahead: f64, deaths: Gauge, cases: Gauge, beds: Gauge, most: f64, door: Door, vaccine: Order }
fn alarm(d: &GameData) -> &'static Alarm { d.table(|d| serde_json::from_value(d.extra("society/alarm_rules.json").expect("data/society/alarm_rules.json is missing")).expect("data/society/alarm_rules.json does not hold every rule of the alarm")) }
fn harsh(g: &Plague) -> f64 { (g.lethal.iter().sum::<f64>() / g.lethal.len().max(1) as f64 * 20.0).min(1.0).sqrt() }
fn growth(g: &Plague, c: &Country) -> f64 {
    let open = c.regions.iter().map(|r| { let s = &g.spots[r.id.i()]; (1.0 - s.r - s.v).max(0.0) * r.pop.total() }).sum::<f64>() / c.population().max(1e-9);
    let (both, sum) = (g.latent * g.sick, g.latent + g.sick);
    let day = ((sum * sum + 4.0 * both * (g.r0 * open - 1.0)).max(0.0).sqrt() - sum) / (2.0 * both);
    let own = (day * MONTH).exp();
    let q = &c.society.response;
    if q.before > 0.0 { own.min(q.cases / q.before) } else { own }.max(1.0)
}
fn danger(g: &Plague, c: &Country, a: &Alarm) -> f64 {
    let (q, people, more) = (&c.society.response, c.population().max(1e-9), growth(g, c).powf(a.ahead));
    let deaths = (q.dead * more / people * 1e6 / a.deaths.full).min(a.deaths.most);
    let cases = (q.cases * more / people / a.cases.full).min(1.0);
    (a.deaths.weight * deaths + a.cases.weight * cases * harsh(g) + a.beds.weight * (q.load * more - a.beds.full).clamp(0.0, 1.0)).min(a.most)
}
fn kept_out(list: &[&Plague], c: &Country, a: &Alarm) -> f64 {
    let caught = |g: &Plague, bar: f64| 1.0 - (-g.knocks.get(c.id.i()).copied().unwrap_or(0.0) * a.ahead * (1.0 - BAR * bar)).exp();
    list.iter().map(|g| harsh(g) * (caught(g, 0.0) - caught(g, a.door.borders))).fold(0.0, f64::max)
}
fn wave(g: &Plague, c: &Country, p: &P, d: &GameData) -> [f64; 2] {
    let (homes, people) = (ni_core::model::towns::town_rules(d), c.population().max(1e-9));
    let over = |f: &dyn Fn(&Region) -> f64| c.regions.iter().map(|r| f(r) * r.pop.total()).sum::<f64>() / people;
    let open = over(&|r| { let s = &g.spots[r.id.i()]; (1.0 - s.r - s.v).max(0.0) });
    let each = g.r0 * over(&|r| crowd(r, homes)) * caution(c, &c.society.response, p, g, 0.0);
    if each * open <= 1.0 { return [0.0; 2]; }
    let ill = (0..60).fold(open, |z, _| open * (1.0 - (-each * z).exp()));
    let kill = c.regions.iter().map(|r| { let k = 1.0 - 0.96 * g.spots[r.id.i()].primed; r.pop.ages.iter().zip(&g.lethal).map(|(a, l)| a.iter().sum::<f64>() * l * k).sum::<f64>() }).sum::<f64>() / people;
    [ill, ill * kill]
}
fn at_stake(g: &Plague, c: &Country, p: &P, d: &GameData, a: &Alarm) -> f64 {
    let year = f64::from(a.vaccine.months);
    let here = c.regions.iter().any(|r| { let s = &g.spots[r.id.i()]; s.e + s.i > 0.0 });
    let comes = if here { 1.0 } else { 1.0 - (-g.knocks.get(c.id.i()).copied().unwrap_or(0.0) * year).exp() };
    if comes <= 0.0 { return 0.0; }
    let [ill, dead] = wave(g, c, p, d);
    comes * (a.deaths.weight * (dead * 1e6 / year / a.deaths.full).min(a.deaths.most) + a.cases.weight * (ill / year / a.cases.full).min(1.0) * harsh(g))
}
fn draw(rng: &mut Rng) -> f64 { -(1.0 - rng.f()).ln() }
fn income(c: &Country) -> f64 { (c.econ.m.gdp / c.econ.m.fx.max(1e-9) / c.population().max(1e-9) * 1000.0).max(300.0) }
pub(crate) fn fatal(usual: f64, care: f64) -> f64 { (usual * care).min(MOST.max(usual)) }
pub(crate) fn ready(c: &Country) -> f64 { (0.25 + 0.75 * c.society.health) * (0.55 + 0.45 * ((income(c) / 1000.0).ln() / 4.2).clamp(0.0, 1.0)) }
fn law(c: &Country, id: &str) -> bool { c.measures.iter().any(|m| matches!(&m.op, LawOp::Limit { matter, on: true, .. } if matter == id)) }
fn told(c: &mut Country, key: &str, now: Date, months: i32) -> bool {
    let t = &mut c.society.response.told;
    if t.get(key).is_some_and(|d| now.months_since(*d) < months) { return false; }
    t.insert(key.into(), now);
    true
}
fn build(k: &Kind, w: &World, name: String, origin: RegionId, rng: &mut Rng) -> Plague {
    let (spread, harm) = ((rng.normal() * 0.17).exp(), (rng.normal() * k.wide).exp());
    Plague {
        id: w.plagues.list.len() as u32, kind: k.id.clone(), name, since: w.date, origin, r0: k.r0 * spread, lethal: k.lethal.iter().map(|x| (x * harm).min(MOST)).collect(), lethal0: k.lethal.clone(), hidden: k.hidden, latent: k.latent, sick: k.sick, season: k.season, memory: k.memory,
        mutation: k.mutation, strain: 1, limit: draw(rng), luck: rng.range(0.8, 1.7), spots: vec![Outbreak::default(); w.region_loc.len()], ..Default::default()
    }
}

pub fn init(w: &mut World, d: &GameData) {
    let (list, years) = kinds(d);
    let mut rng = Rng::derive(w.seed, 0, "plague.start", 0);
    let calm = w.plagues.calm;
    w.plagues = Plagues { calm, ready: true, limit: draw(&mut rng), ..Default::default() };
    crate::pact::init(w);
    w.plagues.norm = birth(w, d).iter().map(|x| x.0).sum::<f64>() * years * 12.0;
    let v = d.extra("society/plagues.json").unwrap_or_default();
    for x in v["active"].as_array().into_iter().flatten() {
        let (Some(k), Some(origin)) = (list.iter().find(|k| x["template"] == k.id.as_str()), x["origin"].as_str().and_then(|r| d.find_region(r).or_else(|| d.find_country(r).map(|c| w.country(c).capital)))) else { continue };
        let n = |key: &str, or: f64| x[key].as_f64().unwrap_or(or);
        let date = |key: &str| x[key].as_array().map(|a| Date::new(a[0].as_i64().unwrap_or(2020) as i32, a[1].as_i64().unwrap_or(1) as u32));
        let mut g = build(k, w, x["name"].as_str().unwrap_or(&k.code).into(), origin, &mut rng);
        g.r0 = n("r0", k.r0);
        g.lethal = k.lethal.iter().map(|y| (y * n("lethal", 1.0)).min(MOST)).collect();
        g.lethal0 = k.lethal.clone();
        g.since = date("since").unwrap_or(w.date);
        g.known = date("known");
        g.vaccine = date("vaccine");
        g.strain = n("strain", 1.0) as u32;
        if let Some(k) = g.known {
            let months = w.date.months_since(k).max(0) as f64;
            g.lore = (0.15 + 0.04 * months).min(0.95);
            if months > 1.0 { g.genome = Some(k); }
            if months > 3.0 { g.test = Some(k.plus(2)); }
            if g.vaccine.is_some() { g.trial = g.vaccine.map(|v| v.plus(-8)); g.drug = g.vaccine; g.relief = n("relief", 0.25); g.cure = 1.0; }
        }
        g.maker = x["maker"].as_str().and_then(|m| d.find_country(m));
        (g.cases, g.dead) = (n("cases", 0.0), n("dead", 0.0));
        for c in &mut w.countries {
            let own = |table: &str, or: f64| x[table][&c.iso3].as_f64().unwrap_or(or);
            let wealth = ((income(c) / 1500.0).ln() / 3.2).clamp(0.0, 1.0);
            let dosed = own("dosed_by", n("dosed_poor", 0.0) + (n("dosed_rich", 0.0) - n("dosed_poor", 0.0)) * wealth);
            let immune = own("immune_by", n("immune", 0.0));
            c.society.response.dosed = dosed;
            let m = if x["measures_by"][&c.iso3].is_object() { &x["measures_by"][&c.iso3] } else { &x["measures"] };
            if m.is_object() {
                let q = &mut c.society.response;
                let l = |key: &str| m[key].as_f64().unwrap_or(0.0);
                (q.borders, q.lockdown, q.testing, q.masks, q.mandate, q.secrecy) = (l("borders"), l("lockdown"), l("testing"), l("masks"), l("mandate"), l("secrecy"));
                if d.start == 2022 { q.schools = closures(d).open_2022.get(&c.iso3).copied().unwrap_or(0.0) * school_rules(d).recorded; }
                q.fatigue = 0.3;
                q.since = g.known;
            }
            for r in &c.regions {
                let s = &mut g.spots[r.id.i()];
                s.i = n("infected", 0.0) * (0.3 + immune / n("immune", 1.0).max(0.01)).min(1.2);
                s.e = s.i * 0.6;
                s.r = immune * 0.45;
                s.v = dosed * 0.4 * (1.0 - s.r);
                s.primed = 1.0 - (1.0 - immune) * (1.0 - dosed);
            }
            if n("infected", 0.0) > 0.0 { g.reached.insert(c.id); }
        }
        if let Some(p) = x["infected_people"].as_f64() { let pop = w.region(origin).pop.total(); g.spots[origin.i()].i = p / 1000.0 / pop.max(1.0); g.reached.insert(w.region_loc[origin.i()].0); }
        w.plagues.list.push(g);
    }
    if w.plagues.list.iter().any(|g| g.known.is_some()) { for c in &mut w.countries { c.society.response.base = effort(&c.society.response); } }
}

fn birth(w: &World, d: &GameData) -> Vec<(f64, RegionId, bool)> {
    let mut out = vec![];
    for c in &w.countries {
        let farm = c.regions.iter().map(|r| r.groups[GroupKind::Farmers.i()].size).sum::<f64>() / c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum::<f64>().max(1e-9);
        for r in &c.regions {
            let n = r.pop.total();
            let dense = (n * 1000.0 / r.area.max(50.0)).max(0.1);
            let warm = (1.0 - (r.lat.abs() / 38.0).powi(2)).max(0.08);
            let prevent = 0.5 * c.policy(d.policy("public_health"));
            out.push((n.powf(0.75) * dense.powf(0.3) * (0.12 + farm) * (0.35 + warm) * (1.25 - r.pop.health - 0.5 * prevent + 0.25 * r.damage).max(0.08), r.id, false));
        }
        let bio = c.tech.year("biotech");
        if bio >= 2016.0 { out.push((0.012 * (bio - 2014.0).min(12.0) * c.population().sqrt() * (1.3 - ready(c)).max(0.15), c.capital, true)); }
    }
    out
}
fn spawn(w: &mut World, ctx: &Ctx) {
    if w.plagues.calm || w.plagues.norm <= 0.0 { return; }
    let odds = birth(w, ctx.data);
    w.plagues.built += odds.iter().map(|x| x.0).sum::<f64>() / w.plagues.norm;
    if w.plagues.built < w.plagues.limit { return; }
    let mut rng = ctx.rng("plague.spawn", 0);
    w.plagues.built = 0.0;
    w.plagues.limit = draw(&mut rng);
    let Some(i) = rng.weighted(&odds.iter().map(|x| x.0).collect::<Vec<_>>()) else { return };
    let (_, region, lab) = odds[i];
    let (list, _) = kinds(ctx.data);
    let warm = w.region(region).lat.abs() < 24.0;
    let resist = w.countries.iter().map(|c| c.society.ills.resistance * c.population()).sum::<f64>() / w.countries.iter().map(Country::population).sum::<f64>().max(1e-9);
    let c = w.country(w.region_loc[region.i()].0);
    let farm = c.regions.iter().map(|r| r.groups[GroupKind::Farmers.i()].size).sum::<f64>() / c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum::<f64>().max(1e-9);
    let weights: Vec<f64> = list.iter().map(|k| k.weight * if lab { k.lab } else { (if k.id == "bacterial" { (resist / 0.2).clamp(0.3, 4.0) } else { 1.0 }) * (if warm { k.tropic } else { 0.4 + 0.2 / k.tropic.max(0.1) }) * (0.5 + k.farm * (farm * 2.0).min(1.0)) }).collect();
    let Some(k) = rng.weighted(&weights) else { return };
    start(w, ctx.data, k, region, lab, &mut rng);
}
fn start(w: &mut World, d: &GameData, k: usize, region: RegionId, lab: bool, rng: &mut Rng) -> usize {
    let kind = &kinds(d).0[k];
    let mut name = format!("{}-{:02}", kind.code, w.date.year().rem_euclid(100));
    let same = w.plagues.list.iter().filter(|g| g.name.starts_with(&name)).count();
    if same > 0 { name = format!("{name}{}", (b'B' + (same as u8 - 1).min(20)) as char); }
    let mut g = build(kind, w, name.clone(), region, rng);
    g.lab = lab;
    let (c, n) = (w.region_loc[region.i()].0, w.region(region).pop.total());
    g.spots[region.i()].i = rng.range(20.0, 90.0) / 1000.0 / n.max(1.0);
    g.spots[region.i()].first = g.spots[region.i()].i;
    g.reached.insert(c);
    w.plagues.list.push(g);
    w.emit(Event::new(if lab { "plague.leak" } else { "plague.alarm" }, 50.0).country(c).region(region).secret(vec![c]).args(args! {"region" => E::Region(region), "plague" => name, "country" => E::Country(c)}));
    w.plagues.list.len() - 1
}
pub fn unleash(w: &mut World, d: &GameData, kind: &str, region: RegionId) -> Option<usize> {
    let k = kinds(d).0.iter().position(|x| x.id == kind)?;
    let mut rng = Rng::derive(w.seed, w.date.0 as u64, "plague.unleash", region.0 as u64);
    Some(start(w, d, k, region, false, &mut rng))
}

fn trips(w: &World) -> Vec<Vec<f32>> {
    let place: Vec<(f64, f64)> = w.countries.iter().map(|c| c.regions.iter().find(|r| r.id == c.capital).or(c.regions.first()).map_or((0.0, 0.0), |r| (r.lat, r.lon))).collect();
    let pull: Vec<f64> = w.countries.iter().map(|c| (income(c) * c.population()).powf(0.62)).collect();
    let trade: Vec<f64> = w.trade.flow.iter().map(|v| v.iter().map(|x| *x as f64).sum::<f64>().max(1e-9)).collect();
    w.countries.par_iter().map(|a| {
        let i = a.id.i();
        let leave = a.population() * (0.0008 + 0.02 * (income(a) / 40_000.0).min(1.5));
        let mut v: Vec<f64> = w.countries.iter().map(|b| { let j = b.id.i(); if i == j { return 0.0; } let bond = w.trade.flow.get(i).and_then(|f| f.get(j)).map_or(0.0, |x| *x as f64 / trade[i]); pull[j] / (1.0 + km(place[i], place[j]) / 900.0).powf(1.6) * (1.0 + 6.0 * bond) }).collect();
        let sum: f64 = v.iter().sum::<f64>().max(1e-12);
        v.iter_mut().for_each(|x| *x *= leave / sum);
        v.into_iter().map(|x| x as f32).collect()
    }).collect()
}

fn effort(q: &Response) -> f64 { 1.0 - 0.27 * q.lockdown * (0.4 + 0.6 * q.compliance) - 0.03 * q.borders - 0.1 * q.fear * (1.0 - q.lockdown) }
pub fn severity(g: &Plague) -> f64 { (g.lethal.iter().sum::<f64>() / g.lethal.len().max(1) as f64 * 12.0).min(1.0) }
fn crowd(r: &Region, homes: &ni_core::model::towns::TownRules) -> f64 { (1.0 + 0.06 * (r.pop.total() * 1000.0 / r.area.max(50.0) / 100.0).max(0.02).ln()).clamp(0.8, 1.25) * crate::towns::contacts(r, homes) }
fn caution(c: &Country, q: &Response, p: &P, g: &Plague, new: f64) -> f64 {
    let good = ready(c);
    let trace = (0.3 * p.get(c, "public_health") + 0.65 * q.testing * if g.test.is_some() { 1.0 } else { 0.4 }).min(0.85) * good * (1.0 - g.hidden) / (1.0 + new * 900.0);
    let shun = 1.0 - 0.7 * severity(g) * (1.0 - g.hidden) * (0.45 + 0.55 * good);
    (1.0 - trace) * shun
}
fn contact(c: &Country, q: &Response, p: &P, g: &Plague, new: f64, lock: f64) -> f64 {
    (1.0 - lock * q.lockdown * q.compliance) * (1.0 - 0.2 * q.masks * q.compliance) * (1.0 - 0.4 * q.fear * (1.0 - q.lockdown)) * caution(c, q, p, g, new)
}

pub fn bite(w: &World, ctx: &Ctx, me: CountryId, g: &Plague, params: &Value) -> [f64; 2] {
    let (c, p) = (w.country(me), P::new(ctx.data));
    let (old, v) = (&c.society.response, wanted(c, &Command::new(me, Source::Player, "society.health_policy", params.clone())));
    let mut q = old.clone();
    (q.borders, q.lockdown, q.testing, q.masks) = (v[0], v[1], v[2], v[3]);
    let lock = crate::schools::lockdown_only(school_rules(ctx.data));
    let of = |q: &Response| contact(c, q, &p, g, old.cases / c.population().max(1e-9), lock);
    [of(&q) / of(old).max(1e-9), effort(&q) - effort(old)]
}

pub(crate) fn month(w: &mut World, ctx: &Ctx, p: &P) {
    if !w.plagues.ready { return; }
    spawn(w, ctx);
    let mut list = std::mem::take(&mut w.plagues.list);
    let live: Vec<usize> = (0..list.len()).filter(|i| list[*i].over.is_none()).collect();
    let mut toll = vec![[0.0f64; 5]; w.countries.len()];
    if !live.is_empty() {
        let guarded = w.borders.active();
        let mut roads = trips(w);
        if guarded { for (a, b) in w.borders.pairs() { let k = w.borders.contact(a, b) as f32; roads[a.i()][b.i()] *= k; roads[b.i()][a.i()] *= k; } }
        let mut near: Vec<Vec<u16>> = vec![vec![]; w.region_loc.len()];
        for e in &w.network.edges { let (a, b) = (e.a as usize, e.b as usize); if a < near.len() && b < near.len() && (!e.closed || guarded && e.capacity > 0.0) && matches!(e.mode, Mode::Road | Mode::Rail | Mode::Sea) { near[a].push(b as u16); near[b].push(a as u16); } }
        for i in &live { spread(w, ctx, p, &mut list[*i], &roads, &near, &mut toll); }
    }
    for g in list.iter_mut().filter(|g| g.endemic) {
        let mut rng = ctx.rng("plague.simmer", g.id as u64);
        if crate::remedy::simmer(w, g, &mut rng) {
            let mut e = Event::new("plague.back", 62.0).entity(E::Region(g.origin)).args(args! {"plague" => g.name.clone(), "strain" => g.strain});
            e.countries = w.country_ids().collect();
            w.emit(e);
        }
    }
    w.plagues.list = list;
    cope(w, ctx.data, p, &toll, !live.is_empty());
    blame(w, ctx.data);
}

fn blame(w: &mut World, d: &GameData) {
    let now = w.date;
    let Some(i) = w.plagues.list.iter().position(|g| g.over.is_none() && g.known.is_some_and(|d| now.months_since(d) >= 12) && g.reached.len() > 8) else { return };
    let g = &w.plagues.list[i];
    let classes = d.income_classes();
    let band = |c: &Country| classes.iter().filter(|k| income(c) > **k).count();
    let per = |c: &Country| c.regions.iter().map(|r| g.spots[r.id.i()].dead).sum::<f64>() / c.population().max(1e-9) * 1e6;
    let mut peers: Vec<Vec<f64>> = vec![vec![]; 4];
    for c in w.countries.iter().filter(|c| c.alive() && c.population() > 3000.0 && g.reached.contains(&c.id)) { peers[band(c)].push(per(c)); }
    for v in &mut peers { v.sort_by(f64::total_cmp); }
    let middle: Vec<f64> = peers.iter().map(|v| if v.len() < 5 { f64::MAX } else { v[v.len() / 2] }).collect();
    let known = g.known.unwrap_or(now);
    let blamed: Vec<(CountryId, f64, f64, i32)> = w.countries.iter().filter(|c| c.alive() && c.population() > 3000.0 && g.reached.contains(&c.id)).filter_map(|c| {
        let (mine, usual) = (per(c), middle[band(c)]);
        let late = c.society.response.since.map_or(now, |d| d.max(known)).months_since(known).max(0);
        let q = &c.society.response;
        if q.dead_total <= 0.0 || q.dead > 0.08 * q.dead_total { return None; }
        (usual > 100.0 && mine > 500.0 && mine > 2.0 * usual && late >= 4).then_some((c.id, mine, usual, late))
    }).collect();
    let name = g.name.clone();
    for (c, mine, usual, late) in blamed {
        if !told(w.country_mut(c), "blamed", now, 48) { continue; }
        let me = E::Country(c);
        let cause = w.cause(Some(c), "cause.health_mishandled", args! {"country" => me}, false);
        w.impact(me, -0.25, 0.0, cause);
        w.emit(Event::new("plague.toll_blamed", 66.0).country(c).entity(me).cause(cause).args(args! {"country" => me, "plague" => name.clone(), "dead" => (mine / 10.0).round(), "usual" => (usual / 10.0).round(), "months" => late}));
    }
}

fn spread(w: &mut World, ctx: &Ctx, p: &P, g: &mut Plague, roads: &[Vec<f32>], near: &[Vec<u16>], toll: &mut [[f64; 5]]) {
    let (now, month) = (w.date, w.date.month() as f64);
    let nr = w.region_loc.len();
    let pops: Vec<f64> = (0..nr).map(|r| w.region(RegionId(r as u16)).pop.total()).collect();
    let owner: Vec<usize> = w.region_loc.iter().map(|x| x.0.i()).collect();
    let nc = w.countries.len();
    let shares: Vec<Vec<f64>> = w.countries.iter().map(|c| { let s: Vec<f64> = c.regions.iter().map(|r| r.pop.total() * (r.econ.gdp_y / r.pop.total().max(1e-9)).max(1e-6).sqrt() * if r.id == c.capital { 1.6 } else { 1.0 }).collect(); let n: f64 = s.iter().sum(); s.into_iter().map(|x| x / n.max(1e-12)).collect() }).collect();
    let before: Vec<f64> = g.spots.iter().map(|s| s.new).collect();
    let guarded = w.borders.active();
    let bars: Vec<f64> = w.countries.iter().map(|c| c.society.response.borders).collect();
    let mut news: Vec<f64> = g.spots.iter_mut().map(|s| std::mem::take(&mut s.first)).collect();
    let homes = ni_core::model::towns::town_rules(ctx.data);
    let rules = school_rules(ctx.data);
    let locked = crate::schools::lockdown_only(rules);
    let mut rng = ctx.rng("plague.travel", g.id as u64);
    let beta: Vec<f64> = w.countries.iter().flat_map(|c| c.regions.iter().map(move |r| (c, r))).map(|(c, r)| {
        let i = r.id.i();
        let tilt = (r.lat / 40.0).clamp(-1.0, 1.0);
        let season = 1.0 + g.season * tilt * ((month - 0.5) / 12.0 * std::f64::consts::TAU).cos();
        (i, g.r0 / g.sick * season * crowd(r, homes) * contact(c, &c.society.response, p, g, before[i] / pops[i].max(1e-9), locked) * crate::schools::damp(c, r, rules, now))
    }).fold(vec![0.0; nr], |mut v, (i, x)| { v[i] = x; v });
    let (wake, heal) = (1.0 - (-DAYS / g.latent).exp(), 1.0 - (-DAYS / g.sick).exp());
    let mut knocks = vec![0.0; nc];
    for _ in 0..2 {
        let mut ill = vec![0.0; nc];
        for r in 0..nr { ill[owner[r]] += (g.spots[r].i + 0.5 * g.spots[r].e) * pops[r]; }
        let total: Vec<f64> = w.countries.iter().map(|c| c.population().max(1e-9)).collect();
        for c in 0..nc {
            let mut x = 0.0;
            for s in 0..nc { if ill[s] > 0.0 && s != c { x += 0.5 * (roads[s][c] + roads[c][s]) as f64 * ill[s] / total[s] * (1.0 - 0.5 * bars[s]); } }
            knocks[c] += x * 1000.0;
            x *= 1.0 - BAR * bars[c];
            if x <= 0.0 { continue; }
            for (r, k) in w.countries[c].regions.iter().zip(&shares[c]) {
                let people = x * k * 1000.0;
                let s = &mut g.spots[r.id.i()];
                let add = if people < 3.0 { if rng.chance(people * 0.35) { 3.0 } else { 0.0 } } else { people };
                if add > 0.0 { s.e += add / 1000.0 / r.pop.total().max(1e-9) * (1.0 - s.r).max(0.0); g.reached.insert(CountryId(c as u16)); }
            }
        }
        for r in 0..nr {
            if g.spots[r].e + g.spots[r].i > 0.0 { continue; }
            let (mut push, mut across) = (0.0, 0.0);
            for n in near[r].iter().map(|n| *n as usize) {
                let k = g.spots[n].i * pops[n].min(pops[r]) * 1000.0 * 0.004;
                if owner[n] == owner[r] { push += k; continue; }
                let k = k * 0.35 * (1.0 - 0.4 * bars[owner[n]]) * if guarded { w.borders.contact(CountryId(owner[r] as u16), CountryId(owner[n] as u16)) } else { 1.0 };
                across += k;
                push += k * (1.0 - 0.85 * bars[owner[r]]);
            }
            knocks[owner[r]] += across;
            if push > 0.0 && rng.chance(1.0 - (-push).exp()) { g.spots[r].e = 3.0 / 1000.0 / pops[r].max(1e-9); g.reached.insert(CountryId(owner[r] as u16)); }
        }
        for _ in 0..STEPS {
            let mut mean = vec![0.0; nc];
            for r in 0..nr { mean[owner[r]] += g.spots[r].i * pops[r]; }
            for r in 0..nr {
                let c = owner[r];
                let s = &mut g.spots[r];
                if s.e + s.i <= 0.0 { continue; }
                let lock = 1.0 - 0.7 * w.countries[c].society.response.lockdown;
                let mix = s.i * (1.0 - 0.1 * lock) + mean[c] / total[c] * 0.1 * lock;
                let free = (1.0 - s.e - s.i - s.r - s.v).max(0.0);
                let force = 1.0 - (-beta[r] * mix * DAYS).exp();
                let (fresh, broke) = (free * force, s.v * force * 0.25);
                let (up, out) = (s.e * wake, s.i * heal);
                let fade = DAYS / 30.0 / g.memory;
                s.v = (s.v - broke) * (1.0 - fade * 0.8);
                s.e += fresh + broke - up;
                s.i += up - out;
                s.r = (s.r + out) * (1.0 - fade);
                news[r] += fresh + broke;
                if (s.e + s.i) * pops[r] * 1000.0 < 0.7 { s.e = 0.0; s.i = 0.0; }
            }
        }
    }
    g.knocks = knocks;
    let (mut cases, mut dead) = (0.0, 0.0);
    for c in &mut w.countries {
        let ci = c.id.i();
        let fraction: f64 = c.regions.iter().map(|r| news[r.id.i()] * pops[r.id.i()]).sum::<f64>() / c.population().max(1e-9);
        let harsh = g.lethal.iter().sum::<f64>() / g.lethal.len().max(1) as f64;
        let ill = (harsh * 5.0).min(0.35) * 0.45;
        let load = if c.society.hospitals.ready { let free: f64 = c.regions.iter().map(|r| crate::hospital::epidemic_beds(r, ctx.data) * r.pop.total()).sum::<f64>() / c.population().max(1e-9); let bad: f64 = c.regions.iter().map(|r| { let i = r.id.i(); news[i] * pops[i] * (1.0 - 0.96 * g.spots[i].primed) }).sum::<f64>() / c.population().max(1e-9); bad * ill / free.max(1e-6) } else { fraction * ill / (0.0009 + 0.006 * ready(c).powi(2)) };
        toll[ci][2] += load;
        let care = (1.6 - 0.95 * ready(c)).max(0.55) * crate::remedy::soothe(g, c, now);
        let known = c.society.hospitals.ready;
        let mut by = [0.0; AGE_BANDS];
        for r in &mut c.regions {
            let i = r.id.i();
            let s = &mut g.spots[i];
            s.new = news[i] * pops[i];
            if news[i] <= 0.0 { continue; }
            let shield = 1.0 - 0.96 * s.primed;
            let mut gone = 0.0;
            let near = if known { news[i] * ill * shield / crate::hospital::epidemic_beds(r, ctx.data).max(1e-6) } else { load };
            let care = care * (1.0 + 0.7 * (near - 1.0).clamp(0.0, 1.2));
            r.ward.admit(3, news[i] * pops[i] * 1000.0 * ill * shield);
            for ((a, l), b) in r.pop.ages.iter_mut().zip(&g.lethal).zip(&mut by) { let k = (news[i] * fatal(*l, care) * shield).min(0.5); for x in a.iter_mut() { let d = *x * k; *x -= d; gone += d; *b += d; } }
            s.primed += (1.0 - s.primed) * news[i];
            s.cases += s.new;
            s.dead += gone;
            r.pop.bury(gone);
            cases += s.new;
            dead += gone;
            toll[ci][0] += s.new;
            toll[ci][1] += gone;
            toll[ci][3] += s.i * r.pop.total();
        }
        for (k, d) in c.society.ills.body.killed.iter_mut().zip(by) { *k += d; }
    }
    g.new = cases;
    g.killed = dead;
    g.cases += cases;
    g.dead += dead;
    g.peak = g.peak.max(dead);
    let world: f64 = pops.iter().sum();
    discover(w, ctx, g, now);
    crate::remedy::race(w, g, now);
    dose(w, g, now, world);
    mutate(w, ctx, g, cases / world.max(1e-9));
    let ill: f64 = g.spots.iter().zip(&pops).map(|(s, n)| (s.i + s.e) * n).sum();
    let age = now.months_since(g.since);
    let faded = age >= 22 && dead / world.max(1e-9) < 8e-6 && g.peak > dead * 3.0;
    if ill <= 0.0 || age >= 3 && ill < 0.02 && cases < 0.1 || faded {
        g.over = Some(now);
        g.endemic = faded && ill > 1.0;
        if g.endemic { g.level = (cases / world.max(1e-9)).max(1e-4); g.limit = draw(&mut ctx.rng("plague.rest", g.id as u64)) + 0.5; g.built = 0.0; }
        if g.known.is_some() {
            let mut e = Event::new(if g.endemic { "plague.endemic" } else { "plague.over" }, 58.0).entity(E::Region(g.origin)).args(args! {"plague" => g.name.clone(), "dead" => (g.dead * 1000.0).round(), "countries" => g.reached.len()});
            e.countries = g.reached.iter().copied().collect();
            w.emit(e);
        }
    }
}

fn discover(w: &mut World, ctx: &Ctx, g: &mut Plague, now: Date) {
    let home = w.region_loc[g.origin.i()].0;
    let me = w.country(home);
    let (secrecy, press, good) = (me.society.response.secrecy, me.policy(ctx.data.policy("press_freedom")), ready(me));
    let watched = if w.plagues.accord.members.contains(&home) { w.plagues.accord.teeth } else { 0.0 };
    let hush = 1.0 + 25.0 * secrecy * (1.0 - 0.8 * watched);
    if g.known.is_none() {
        let (seen, abroad) = (g.dead * 1000.0 > 25.0 * hush || g.cases * (1.0 - g.hidden) * 1000.0 * good > 900.0 * hush, g.reached.len() > 4 && g.cases * 1000.0 > 5000.0);
        if !seen && !abroad { return; }
        g.known = Some(now);
        let mut e = Event::new("plague.known", 72.0).region(g.origin).entity(E::Region(g.origin)).country(home).args(args! {"plague" => g.name.clone(), "region" => E::Region(g.origin), "country" => E::Country(home), "dead" => (g.dead * 1000.0).round(), "kind" => format!("#plague.{}", g.kind)});
        e.countries = w.country_ids().collect();
        w.emit(e);
    }
    let since = now.months_since(g.known.unwrap_or(now));
    let mut rng = ctx.rng("plague.leak", g.id as u64);
    if (secrecy > 0.2 || g.lab && !g.traced) && rng.chance((0.05 + 0.12 * press + 0.15 * watched) * (1.0 + since as f64 * 0.05).min(2.0)) {
        let lab = g.lab && !g.traced;
        g.traced |= lab;
        let hid = secrecy > 0.2;
        let c = w.country_mut(home);
        c.society.response.secrecy = 0.0;
        if hid { let faith = c.society.trust; c.society.trust = (faith - 0.05).max(0.0); c.blame_trust("why.trust.hidden_epidemic", faith, None); c.society.response.doubt = (c.society.response.doubt + 0.12).min(1.0); }
        for r in c.regions.iter_mut().flat_map(|r| &mut r.groups) { r.shock = (r.shock - 0.05).max(-0.6); }
        for o in g.reached.iter().filter(|o| **o != home) { let r = w.diplomacy.rel_mut(home, *o); r.score = (r.score - 7.0).max(-100.0); r.base = (r.base - 2.5).max(-100.0); }
        w.emit(Event::new(if lab { "plague.lab_exposed" } else { "plague.hidden_exposed" }, 68.0).country(home).region(g.origin).entity(E::Country(home)).args(args! {"country" => E::Country(home), "plague" => g.name.clone(), "region" => E::Region(g.origin)}));
    }
}

pub fn race_months(c: &Country) -> f64 { (60.0 * (-(c.tech.year("biotech") - 1995.0) / 16.0).exp()).clamp(8.0, 140.0) * if c.tech.has("mrna_vaccine") { 0.55 } else { 1.0 } * if c.tech.built.contains_key("vaccine_hub") { 0.75 } else { 1.0 } }
pub(crate) fn appetite(c: &Country) -> f64 { let q = &c.society.response; (0.38 + 0.6 * c.society.trust - 0.5 * q.doubt + 0.22 * q.mandate + if law(c, "vaccination") { 0.1 } else { 0.0 } + 0.08 * q.fear).clamp(0.05, 0.97) }
fn dose(w: &mut World, g: &mut Plague, now: Date, world: f64) {
    let Some(ready_at) = g.vaccine else { return };
    let age = now.months_since(ready_at).max(0) as f64;
    let more: f64 = crate::remedy::makers(w).iter().zip(&w.countries).map(|(x, c)| x * c.society.response.plant).sum();
    let made = world * (0.003 + 0.0085 * age).min(0.075) * (1.0 + more);
    let room: Vec<f64> = w.countries.iter().map(|c| ((appetite(c) - c.society.response.dosed).max(0.0) * c.population() - c.society.response.stock).max(0.0)).collect();
    let cash: Vec<f64> = w.countries.iter().map(|c| ((income(c) / 15_000.0).powf(0.7).clamp(0.08, 2.5) + 40.0 * (c.society.response.orders * 12.0).sqrt() * (income(c) / 30_000.0).powf(0.5).min(1.0)) * if Some(c.id) == g.maker { 4.0 } else { 1.0 }).collect();
    let got = crate::remedy::split(w, &room, &cash, made);
    for (c, k) in w.countries.iter_mut().zip(got) {
        let n = c.population().max(1e-9);
        let give = 0.24 * ready(c).powf(1.6) * n;
        let room = (appetite(c) - c.society.response.dosed).max(0.0) * n;
        let q = &mut c.society.response;
        q.stock += k;
        let done = q.stock.min(give).min(room);
        q.stock -= done;
        let part = done / n;
        if part <= 0.0 { continue; }
        let left = (1.0 - q.dosed).max(0.02);
        q.dosed = (q.dosed + part).min(1.0);
        for r in &c.regions {
            let s = &mut g.spots[r.id.i()];
            let free = (1.0 - s.e - s.i - s.r - s.v).max(0.0);
            s.v += free * (part / left).min(1.0) * 0.88;
            s.primed += (1.0 - s.primed) * (part / left).min(1.0);
        }
    }
    g.world_dosed = w.countries.iter().map(|c| c.society.response.dosed * c.population()).sum::<f64>() / world.max(1e-9);
    if g.half.is_none() && g.world_dosed >= 0.5 { g.half = Some(now); }
}

fn mutate(w: &mut World, ctx: &Ctx, g: &mut Plague, rate: f64) {
    g.built += g.mutation * rate * 1.1;
    if g.built < g.limit { return; }
    let mut rng = ctx.rng("plague.strain", g.id as u64);
    g.built = 0.0;
    g.limit = draw(&mut rng) + 0.25;
    g.strain += 1;
    let faster = 1.0 + rng.range(0.08, 0.4) * (3.0 / g.r0).min(1.0);
    let dodge = rng.range(0.12, 0.5);
    let harm = (rng.normal() * 0.2 - 0.07).exp();
    g.r0 = (g.r0 * faster).min(12.0);
    let base = g.lethal0.clone();
    for (l, b) in g.lethal.iter_mut().zip(&base) { *l = (*l * harm).clamp(b * 0.25, (b * 2.2).min(MOST)); }
    for s in &mut g.spots { s.r *= 1.0 - dodge; s.v *= 1.0 - dodge * 0.8; }
    let key = if harm > 1.05 { "plague.variant_worse" } else { "plague.variant" };
    let mut e = Event::new(key, 52.0).entity(E::Region(g.origin)).args(args! {"plague" => g.name.clone(), "strain" => g.strain});
    e.countries = g.reached.iter().copied().collect();
    if g.known.is_some() { w.emit(e); }
}

fn abroad(w: &World, me: CountryId) -> f64 {
    let toll = |c: &Country| c.society.response.dead * (1.0 - 0.85 * c.society.response.secrecy) / c.population().max(1e-9) * 1e6;
    w.countries.iter().filter(|c| c.id != me && c.population() > 3000.0).map(toll).fold(0.0, f64::max)
}
fn novelty(g: &Plague, c: &Country) -> f64 {
    let own = c.regions.iter().map(|r| g.spots[r.id.i()].dead).sum::<f64>() / c.population().max(1e-9) * 1e6;
    (1.0 - c.society.response.dosed).powi(2) / (1.0 + own / 300.0)
}
fn omen(w: &World, g: &Plague, c: &Country) -> f64 { abroad(w, c.id) * novelty(g, c) * if g.reached.contains(&c.id) { 1.0 } else { 0.5 } }

fn cope(w: &mut World, d: &GameData, p: &P, toll: &[[f64; 5]], live: bool) {
    let worst = w.plagues.list.iter().filter(|g| g.over.is_none() && g.known.is_some()).max_by(|a, b| a.new.total_cmp(&b.new));
    let news: Vec<f64> = w.countries.iter().map(|c| worst.map_or(0.0, |g| omen(w, g, c))).collect();
    let now = w.date;
    let known: Vec<&Plague> = w.plagues.list.iter().filter(|g| g.over.is_none() && g.known.is_some()).collect();
    let alarm = !known.is_empty();
    let events: Vec<Vec<Event>> = w.countries.par_iter_mut().map(|c| {
        let mut out = vec![];
        let t = toll[c.id.i()];
        let pop = c.population().max(1e-9);
        let q = &c.society.response;
        let quiet = q.fatigue < 0.01 && q.fear < 0.001 && (q.activity - 1.0).abs() < 1e-3;
        if !live && !alarm && quiet && q.borders + q.lockdown + q.testing + q.masks + q.schools == 0.0 && q.shut.is_empty() && q.home <= 0.0 { c.society.response.cases = 0.0; c.society.response.before = 0.0; c.society.response.dead = 0.0; c.society.response.load = 0.0; return out; }
        out.extend(crate::schools::month(c, d, p, now, alarm));
        let trust = c.society.trust;
        let rumour = w.info.sway(c.id).map_or(0.0, |s| -0.7 * s.all(Feel::Vaccine));
        let (police, press) = (p.get(c, "police_powers"), p.get(c, "press_freedom"));
        let (gdp, id, full) = (c.econ.m.gdp, c.id, c.full());
        let me = E::Country(id);
        let q = &mut c.society.response;
        if !alarm {
            if q.borders + q.lockdown + q.testing + q.masks + q.schools > 0.0 { out.push(Event::new("plague.lifted", 34.0).country(id).entity(me).args(args! {"country" => me})); }
            (q.borders, q.lockdown, q.testing, q.masks, q.mandate, q.secrecy, q.research, q.orders) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            q.hoard = 0.0;
            q.dosed *= 0.97;
        }
        if q.orders_until <= now { q.orders = 0.0; }
        if q.plant_until <= now { q.plant_budget = 0.0; }
        q.plant = (q.plant + (q.plant_budget / 0.001).sqrt() * 0.12 - 0.008 * q.plant).clamp(0.0, 2.0);
        let open = 1.0 - 0.85 * q.secrecy;
        q.before = q.cases;
        (q.cases, q.dead, q.load) = (t[0], t[1], t[2]);
        q.dead_total += t[1];
        let seen = (t[1] * open / pop * 1e6).max(0.3 * news[id.i()]).min(90.0) / 90.0;
        q.fear += (seen.sqrt() - q.fear) * if seen.sqrt() > q.fear { 0.55 } else { 0.25 };
        q.fatigue = (q.fatigue + 0.075 * q.lockdown + 0.012 * q.masks - 0.045 * (1.0 - q.lockdown)).clamp(0.0, 1.0);
        let doubt = (0.75 * (0.62 - trust) + 0.35 * q.mandate * (1.0 - trust) + 0.2 * q.fatigue * press + 0.15 * q.secrecy + rumour).clamp(0.0, 0.9);
        q.doubt += (doubt - q.doubt) / 9.0;
        q.compliance = (0.42 + 0.5 * trust + 0.25 * police * (1.0 - press) - 0.45 * q.fatigue - 0.25 * q.doubt + 0.3 * q.fear).clamp(0.12, 0.97);
        let target = ((effort(q) - (t[3] / pop * 0.35).min(0.08)) / q.base.max(0.5)).clamp(0.5, 1.04);
        q.activity += (target - q.activity) * 0.7;
        let (lock, tired, load, doubted, activity, q_borders) = (q.lockdown, q.fatigue, q.load, q.doubt, q.activity, q.borders);
        let bill = (0.00035 * q.testing + 0.0011 * q.lockdown + 0.0001 * q.borders + 0.00004 * q.masks) * gdp + (q.research + q.orders + q.plant_budget) * gdp / 12.0;
        c.society.trust = (c.society.trust - 0.011 * lock * (tired - 0.3).max(0.0) - 0.004 * (load - 1.0).clamp(0.0, 1.0)).clamp(0.02, 1.0);
        c.blame_trust("why.trust.epidemic", trust, None);
        if bill > 0.0 {
            let gov = c.econ.gov;
            let mut paid = 0.0;
            for r in &c.regions { if let Some(a) = r.econ.small_acc { paid += c.econ.ledger.pay(gov, a, bill * r.pop.total() / pop, Flow::Program); } }
            c.econ.x.enter("health_crisis", -paid, Flow::Program);
            c.society.response.cost = paid;
        } else { c.society.response.cost = 0.0; }
        let (sick, shut, home) = ((t[3] / pop * 0.35).min(0.08), q_borders, c.society.response.home);
        c.econ.x.curb = if activity < 0.999 || shut > 0.01 || home > 1e-4 { Curb::lockdown((activity + sick).min(1.0), sick + home, shut) } else { Curb::default() };
        if activity < 0.999 {
            c.econ.m.consumer_confidence = (c.econ.m.consumer_confidence - 0.25 * (1.0 - activity)).max(0.05);
        }
        let args = || args! {"country" => me, "dead" => (t[1] * 1000.0).round()};
        if full && tired > 0.4 && lock > 0.3 && told(c, "protest", now, 6) {
            let k = (tired - 0.2) * lock * (0.6 + doubted);
            let before = c.unrest();
            for r in &mut c.regions { r.unrest = (r.unrest + 0.35 * k).min(1.0); for g in &mut r.groups { g.radicalism = (g.radicalism + 0.03 * k).min(1.0); } }
            c.blame_unrest("why.unrest.lockdown", before, None);
            out.push(Event::new("plague.protest", 50.0).country(id).entity(me).args(args()));
        }
        if full && load > 1.0 && told(c, "overload", now, 8) { out.push(Event::new("plague.overload", 60.0 + 6.0 * load.min(3.0)).country(id).entity(me).args(args())); }
        if full && doubted > 0.32 && alarm && told(c, "doubt", now, 24) { out.push(Event::new("plague.doubt", 38.0).country(id).entity(me).args(args())); }
        out
    }).collect();
    for e in events.into_iter().flatten() { w.emit(e); }
}
pub fn mood(c: &Country) -> f64 {
    let q = &c.society.response;
    let action = (q.lockdown + 0.5 * q.testing + 0.3 * q.borders + 0.2 * q.masks).min(1.0);
    (-0.19 * q.lockdown * (0.1 + q.fatigue) - 0.09 * (q.load - 0.7).clamp(0.0, 1.0) - 0.05 * q.mandate * q.doubt + q.fear * (0.07 * action - 0.06 * (1.0 - action))).clamp(-0.25, 0.06)
}

pub fn defs() -> Vec<ActionDef> {
    let level = || ParamKind::Number { min: 0.0, max: 1.0, unit: "level".into() };
    vec![
        action("society.health_policy", "society", false, LEVELS.iter().map(|k| optional(k, level())).chain([optional("region", ParamKind::Region)]).collect()),
        action("society.vaccines", "society", false, vec![param("method", ParamKind::Choice { options: ["research", "buy", "share", "factories", "hoard", "release"].map(String::from).to_vec() }), param("budget", ParamKind::Number { min: 0.0, max: 0.01, unit: "gdp".into() }), optional("country", ParamKind::Country)]),
    ]
}
pub(crate) fn levels(c: &Country) -> [f64; 7] { let q = &c.society.response; [q.borders, q.lockdown, q.testing, q.masks, q.mandate, q.secrecy, q.schools] }
fn place(ctx: &Ctx, w: &World, cmd: &Command) -> Result<Option<RegionId>, String> {
    if cmd.params.get("region").is_none_or(|x| x.is_null()) { return Ok(None); }
    let r = match cmd.entity("region") { Ok(E::Region(r)) => r, _ => ctx.data.find_region(cmd.str("region")?).ok_or("unknown region")? };
    if w.region_loc.get(r.i()).is_none_or(|x| x.0 != cmd.actor) { return Err("the region is not ours".into()); }
    cmd.num("schools")?;
    if LEVELS.iter().any(|k| *k != "schools" && cmd.num(k).is_ok()) { return Err("only schools can be closed in one region".into()); }
    Ok(Some(r))
}
fn wanted(c: &Country, cmd: &Command) -> [f64; 7] { let mut v = levels(c); for (x, k) in v.iter_mut().zip(LEVELS) { if let Ok(n) = cmd.num(k) { *x = if n.is_finite() { n.clamp(0.0, 1.0) } else { *x }; } } v }
fn threat(w: &World, c: CountryId) -> bool { w.plagues.list.iter().any(|g| g.over.is_none() && (g.known.is_some() || w.region_loc[g.origin.i()].0 == c)) }
pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = w.country(cmd.actor);
    let mut p = Preview::default();
    if cmd.action == "society.vaccines" {
        let b = cmd.num("budget")?.clamp(0.0, 0.01);
        p.cost = Cost { capital: 3.0, money: b * c.econ.m.gdp / 12.0, covert: 0.0 };
        match cmd.str("method")? {
            "research" => if !w.plagues.list.iter().any(|g| g.over.is_none() && g.known.is_some() && g.vaccine.is_none()) { return Err("there is no disease that needs a vaccine".into()); },
            "buy" => if !w.plagues.list.iter().any(|g| g.over.is_none() && g.vaccine.is_some()) { return Err("there is no vaccine yet".into()); },
            "share" => { let to = aid(ctx, cmd)?; if to == cmd.actor { return Err("choose another country".into()); } if c.society.response.stock + c.society.response.dosed * c.population() * 0.05 <= 0.0 { return Err("we have no doses to give away".into()); } p.cost.money = b * c.econ.m.gdp; p.winners.push((E::Country(to), 0.4, "why.vaccine_aid".into())); }
            "factories" => {}
            "hoard" => { if c.society.response.hoard > 0.0 { return Err("we already keep our doses at home".into()); } p.cost.money = 0.0; p.warnings.push("warn.hoard".into()); }
            "release" => { if c.society.response.hoard <= 0.0 { return Err("we do not hold back any doses".into()); } p.cost.money = 0.0; }
            _ => return Err("unknown method".into()),
        }
        return Ok(p);
    }
    let order = &school_rules(ctx.data).order;
    let (mut old, new) = (levels(c), wanted(c, cmd));
    let area = place(ctx, w, cmd)?;
    if let Some(r) = area { old[6] = c.society.response.schools_in(r); }
    let part = area.map_or(1.0, |r| w.region(r).pop.total() / c.population().max(1e-9));
    if new[..4].iter().sum::<f64>() + new[6] > old[..4].iter().sum::<f64>() + old[6] && !threat(w, cmd.actor) { return Err("there is no epidemic to justify restrictions".into()); }
    p.cost.capital = 1.0 + 7.0 * (new[1] - old[1]).max(0.0) + 4.0 * (new[4] - old[4]).max(0.0) + 2.0 * (new[0] - old[0]).max(0.0) + 3.0 * (new[5] - old[5]).max(0.0) + order.capital * part.sqrt() * (new[6] - old[6]).max(0.0);
    p.cost.money = (0.00035 * new[2] + 0.0011 * new[1] + 0.0001 * new[0] + 0.00004 * new[3]) * c.econ.m.gdp;
    if new[1] > old[1] + 0.05 { p.losers.push((E::Group(cmd.actor, GroupKind::Entrepreneurs.i() as u8), -0.4 * new[1], "why.lockdown".into())); p.losers.push((E::Group(cmd.actor, GroupKind::ServiceWorkers.i() as u8), -0.35 * new[1], "why.lockdown".into())); p.winners.push((E::Group(cmd.actor, GroupKind::Retirees.i() as u8), 0.25 * new[1], "why.safety".into())); p.warnings.push("warn.lockdown".into()); }
    if new[6] > old[6] + order.step { for g in [GroupKind::Workers, GroupKind::ServiceWorkers] { p.losers.push((E::Group(cmd.actor, g.i() as u8), -order.anger * part * new[6], "why.schools_shut".into())); } p.warnings.push("warn.schools".into()); }
    if new[4] > 0.3 { p.warnings.push("warn.mandate".into()); }
    if new[5] > 0.2 { p.warnings.push("warn.secrecy".into()); }
    let mut after = c.society.response.clone();
    (after.borders, after.lockdown, after.testing, after.masks) = (new[0], new[1], new[2], new[3]);
    p.effects.insert("metric.activity".into(), effort(&after) - effort(&c.society.response));
    Ok(p)
}
fn aid(ctx: &Ctx, cmd: &Command) -> Result<CountryId, String> { match cmd.entity("country") { Ok(E::Country(c)) => Ok(c), _ => ctx.data.find_country(cmd.str("country")?).ok_or("unknown country".into()) } }
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let view = preview(w, ctx, cmd)?;
    let me = E::Country(cmd.actor);
    let now = w.date;
    if cmd.action == "society.vaccines" {
        let how = cmd.str("method")?.to_string();
        let b = cmd.num("budget")?.clamp(0.0, 0.01);
        let other = if how == "share" { Some(aid(ctx, cmd)?) } else { None };
        let cause = w.cause(Some(cmd.actor), &format!("cause.vaccines_{how}"), args! {"country" => E::Country(other.unwrap_or(cmd.actor))}, false);
        match other {
            Some(to) => {
                let c = w.country_mut(cmd.actor);
                let spare = (c.society.response.stock + 0.05 * c.population()).min(view.cost.money / c.econ.m.fx.max(1e-9) / 0.02);
                c.society.response.stock = (c.society.response.stock - spare).max(0.0);
                crate::unrest::pay_media(c, view.cost.money);
                let n = w.country(to).population();
                let o = w.country_mut(to);
                o.society.response.stock += spare.min(0.5 * n);
                let by = (12.0 * (spare / n.max(1e-9) * 6.0).min(1.0)).max(1.0);
                let r = w.diplomacy.rel_mut(cmd.actor, to);
                r.score = (r.score + by).min(100.0);
                r.base = (r.base + by * 0.4).min(100.0);
                w.emit(Event::new("plague.shared", 40.0).country(cmd.actor).country(to).entity(E::Country(to)).cause(cause).args(args! {"country" => me, "to" => E::Country(to), "doses" => spare.round()}));
            }
            None => {
                let q = &mut w.country_mut(cmd.actor).society.response;
                match how.as_str() { "buy" => { q.orders = b; q.orders_until = now.plus(alarm(ctx.data).vaccine.months); } "factories" => { q.plant_budget = b; q.plant_until = now.plus(24); } "hoard" => q.hoard = 1.0, "release" => q.hoard = 0.0, _ => q.research = b }
                if how == "hoard" {
                    let mine = crate::remedy::makers(w)[cmd.actor.i()];
                    for o in w.country_ids().filter(|o| *o != cmd.actor).collect::<Vec<_>>() { let k = (25.0 * mine).min(9.0) * if w.plagues.accord.members.contains(&o) { 1.0 } else { 0.6 }; let r = w.diplomacy.rel_mut(cmd.actor, o); r.score = (r.score - k).max(-100.0); }
                }
                w.emit(Event::new(&format!("plague.vaccines_{how}"), 30.0).country(cmd.actor).entity(me).cause(cause).args(args! {"country" => me}));
            }
        }
        return Ok(Outcome::ok(&format!("result.vaccines_{how}"), cause));
    }
    let area = place(ctx, w, cmd)?;
    let (mut old, new) = (levels(w.country(cmd.actor)), wanted(w.country(cmd.actor), cmd));
    if let Some(r) = area { old[6] = w.country(cmd.actor).society.response.schools_in(r); }
    let hard: f64 = new[..5].iter().sum::<f64>() - old[..5].iter().sum::<f64>();
    let order = &school_rules(ctx.data).order;
    let class = new[6] - old[6];
    let key = if new[5] > old[5] + 0.1 { "hide" } else if new[1] > old[1] + 0.05 { "lockdown" } else if class > order.step && hard.abs() < order.quiet { "schools_shut" } else if class < -order.step && hard.abs() < order.quiet { "schools_open" } else if hard >= 0.0 { "tighten" } else { "ease" };
    let secret = key == "hide";
    let cause = w.cause(Some(cmd.actor), &format!("cause.health_{key}"), args! {"country" => me}, secret);
    let q = &mut w.country_mut(cmd.actor).society.response;
    if let Some(r) = area { q.shut.insert(r, new[6]); q.alone.remove(&r); } else {
        if class.abs() > 1e-6 { q.shut.clear(); q.alone.clear(); }
        [q.borders, q.lockdown, q.testing, q.masks, q.mandate, q.secrecy, q.schools] = new;
    }
    if q.since.is_none() { q.since = Some(now); }
    for (e, m, _) in view.winners.iter().chain(&view.losers) { w.impact(*e, *m * 0.5, 0.0, cause); }
    let mut e = Event::new(&format!("plague.policy_{key}"), if key == "lockdown" { 56.0 } else if key == "schools_shut" { order.loud } else { 32.0 }).country(cmd.actor).entity(me).cause(cause).args(args! {"country" => me});
    if secret { e = e.secret(vec![cmd.actor]); }
    w.emit(e);
    Ok(Outcome::ok(&format!("result.health_{key}"), cause))
}

pub fn candidates(w: &World, ctx: &Ctx, actor: CountryId) -> Vec<Candidate> {
    let c = w.country(actor);
    let mut out = vec![];
    let list: Vec<&Plague> = w.plagues.list.iter().filter(|g| g.over.is_none() && (g.known.is_some() || w.region_loc[g.origin.i()].0 == actor)).collect();
    let Some(g) = list.iter().max_by(|a, b| a.new.total_cmp(&b.new)) else { return out };
    let q = &c.society.response;
    let open = c.politics.regime.democratic();
    let rule = alarm(ctx.data);
    let (harsh, danger) = (harsh(g), danger(g, c, rule));
    let known: Vec<&Plague> = list.iter().copied().filter(|g| g.known.is_some()).collect();
    let spared = kept_out(&known, c, rule);
    let door = &rule.door;
    let guard = (door.stability + door.survival) * spared > door.growth * door.borders;
    let home = w.region_loc[g.origin.i()].0 == actor;
    let turn = json!((w.date.0 / 2).to_string());
    let make = |params: Value, action: &str, key: &str, v: &[(&str, f64)]| Candidate { action: action.into(), params, key: key.into(), args: args! {"plague" => g.name.clone()}, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() };
    let now = [q.borders, q.lockdown, q.testing, q.masks];
    let sum: f64 = now.iter().sum();
    if home && g.known.is_none() {
        if !open { out.push(make(json!({"secrecy": 0.8, "testing": 0.4, "_turn": turn}), "society.health_policy", "option.health_hide", &[("power", 0.3), ("prestige", 0.25), ("survival", 0.1), ("stability", 0.05)])); }
        out.push(make(json!({"testing": 0.8, "borders": 0.3, "lockdown": 0.3, "secrecy": 0.0, "_turn": turn}), "society.health_policy", "option.health_contain", &[("stability", 0.35 * harsh + 0.1), ("prestige", 0.1), ("survival", 0.15), ("growth", -0.05)]));
        return out;
    }
    let plans: [(&str, [f64; 4], f64); 3] = [("option.health_light", [0.3, 0.1, 0.5, 0.4], 0.12), ("option.health_medium", [0.5, 0.4, 0.7, 0.7], 0.4), ("option.health_hard", [0.8, 0.75, 0.8, 0.8], 0.8)];
    let rich = ready(c);
    let rules = school_rules(ctx.data);
    for (key, l, need) in plans {
        let miss: f64 = (0..4).map(|i| (l[i] - now[i]).max(0.0)).sum();
        if l.iter().sum::<f64>() < sum + 0.3 || miss < 0.3 || danger < need * 0.55 { continue; }
        let fit = 1.0 - (danger - need).abs();
        out.push(make(json!({"borders": l[0], "lockdown": l[1], "testing": l[2] * (0.4 + 0.6 * rich), "masks": l[3], "schools": q.schools.max(if l[1] > rules.hard_lockdown { 1.0 } else { 0.0 }), "_turn": turn}), "society.health_policy", key, &[("stability", 0.6 * danger * fit), ("survival", 0.55 * danger * fit), ("growth", -0.22 * l[1]), ("power", if open { -0.05 } else { 0.1 * l[1] }), ("ideology", if open { -0.08 * l[1] } else { 0.0 })]));
    }
    if guard && q.borders < door.borders {
        out.push(make(json!({"borders": door.borders, "testing": q.testing.max(door.testing), "_turn": turn}), "society.health_policy", "option.health_borders", &[("stability", door.stability * spared), ("survival", door.survival * spared), ("growth", -door.growth * door.borders)]));
    }
    let learnt = c.society.folk.pupils_missed(rules);
    let (shut, reopen) = (&rules.shut, &rules.open);
    if q.schools < shut.level && danger > shut.danger && g.known.is_some() {
        let worth = danger * (1.0 - learnt / shut.lost).max(0.0);
        out.push(make(json!({"schools": 1.0, "_turn": turn}), "society.health_policy", "option.schools_shut", &[("stability", shut.stability * worth), ("survival", shut.survival * worth), ("growth", shut.growth[0] + shut.growth[1] * learnt.min(1.0)), ("power", shut.power)]));
    }
    if q.schools > reopen.level && (danger < reopen.danger || learnt > reopen.lost) {
        let calm = (1.0 - danger).max(0.0);
        out.push(make(json!({"schools": 0.0, "_turn": turn}), "society.health_policy", "option.schools_open", &[("growth", reopen.growth[0] + reopen.growth[1] * learnt.min(1.0)), ("stability", reopen.stability * calm), ("survival", reopen.survival * calm), ("power", reopen.power)]));
    }
    let sum = sum - if guard { q.borders.min(door.borders) + q.testing.min(door.testing) } else { 0.0 };
    let relief = q.fatigue * q.lockdown + 0.4 * (1.0 - danger).max(0.0) * sum / 4.0;
    if sum > 0.3 && (danger < 0.25 || q.fatigue > 0.35 && danger < 0.7) {
        let k = if danger < 0.12 { 0.0 } else { 0.4 };
        let stay = if guard { [door.borders, door.testing] } else { [0.0; 2] };
        out.push(make(json!({"borders": (q.borders * k).max(stay[0].min(q.borders)), "lockdown": q.lockdown * k * 0.6, "testing": (q.testing * (0.3 + k)).max(stay[1].min(q.testing)), "masks": q.masks * k, "schools": if k == 0.0 || learnt > rules.ease_lost { 0.0 } else { q.schools }, "_turn": turn}), "society.health_policy", "option.health_ease", &[("growth", 0.35 * q.lockdown + 0.05), ("survival", 0.45 * relief), ("stability", 0.35 * relief), ("ideology", if open { 0.08 } else { 0.0 })]));
    }
    if g.known.is_some() && g.vaccine.is_none() && q.research <= 0.0 && c.tech.year("biotech") > 2005.0 && c.population() > 5000.0 { out.push(make(json!({"method": "research", "budget": 0.0008}), "society.vaccines", "option.vaccines_research", &[("prestige", 0.25 * harsh + 0.1), ("stability", 0.3 * danger), ("security", 0.15), ("wealth", -0.05)])); }
    let deal = &rule.vaccine;
    if q.orders <= 0.0 && q.dosed < deal.dosed {
        let p = P::new(ctx.data);
        let best = known.iter().filter(|g| g.vaccine.is_some()).map(|g| (*g, self::danger(g, c, rule).max(at_stake(g, c, &p, ctx.data, rule)))).max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((g, worth)) = best && (deal.stability + deal.survival) * worth > deal.wealth {
            let mut o = make(json!({"method": "buy", "budget": deal.budget, "_turn": turn}), "society.vaccines", "option.vaccines_buy", &[("stability", deal.stability * worth), ("survival", deal.survival * worth), ("growth", deal.growth * worth), ("wealth", -deal.wealth)]);
            o.args = args! {"plague" => g.name.clone()};
            out.push(o);
        }
    }
    let mine = crate::remedy::makers(w)[actor.i()];
    if mine > 0.015 && c.full() {
        if q.plant_budget <= 0.0 && g.known.is_some() { out.push(make(json!({"method": "factories", "budget": 0.0006, "_turn": turn}), "society.vaccines", "option.vaccines_factories", &[("stability", 0.25 * danger), ("growth", 0.08), ("prestige", 0.1), ("wealth", -0.07)])); }
        let grim = danger.max(0.3 * harsh);
        let nation = crate::care::nation(c);
        if q.hoard <= 0.0 && g.vaccine.is_some() && q.dosed < 0.5 { out.push(make(json!({"method": "hoard", "budget": 0.0, "_turn": turn}), "society.vaccines", "option.vaccines_hoard", &[("survival", 0.4 * grim), ("stability", 0.3 * grim), ("ideology", 0.3 * nation), ("prestige", -0.2), ("power", -0.12)])); }
    }
    if q.hoard > 0.0 && (q.dosed > 0.6 || g.vaccine.is_none()) { out.push(make(json!({"method": "release", "budget": 0.0, "_turn": turn}), "society.vaccines", "option.vaccines_release", &[("prestige", 0.3), ("power", 0.15)])); }
    if g.known.is_some() && g.vaccine.is_none() && !crate::remedy::sharing(w, c) && c.services.points > 14.0 {
        let me = g.progress.get(&actor).copied().unwrap_or(0.0);
        if let Some((to, x)) = g.progress.iter().filter(|(o, _)| **o != actor && w.diplomacy.score(actor, **o) < 10.0).max_by(|a, b| a.1.total_cmp(b.1)) && x - me > 0.1 { let mut o = make(json!({"country": E::Country(*to), "_turn": turn}), "society.steal_research", "option.steal_research", &[("security", 0.25 * danger + 0.1), ("prestige", 0.1), ("power", 0.12)]); o.args = args! {"country" => E::Country(*to)}; out.push(o); }
    }
    if g.vaccine.is_some() && q.dosed > 0.45 && q.dosed < appetite(c) - 0.02 && q.mandate < 0.2 && danger > 0.4 { out.push(make(json!({"mandate": 0.6, "_turn": turn}), "society.health_policy", "option.health_mandate", &[("stability", 0.15 * danger), ("security", 0.1), ("ideology", if open { -0.12 } else { 0.03 }), ("power", 0.03)])); }
    if g.vaccine.is_some() && q.dosed > 0.55 && c.full() {
        let needy = w.countries.iter().filter(|o| o.id != actor && o.society.response.dosed < 0.25 && w.diplomacy.score(actor, o.id) > -20.0 && o.population() > 3000.0).max_by(|a, b| w.diplomacy.score(actor, a.id).total_cmp(&w.diplomacy.score(actor, b.id)));
        if let Some(o) = needy { let mut x = make(json!({"method": "share", "budget": 0.0002, "country": E::Country(o.id)}), "society.vaccines", "option.vaccines_share", &[("prestige", 0.2), ("power", 0.08), ("wealth", -0.03)]); x.args = args! {"country" => E::Country(o.id)}; out.push(x); }
    }
    out
}

pub fn overview(w: &World, ctx: &Ctx, c: &Country, v: Viewer) -> Value {
    let lang = &w.settings.lang;
    let q = &c.society.response;
    let own = v.sees(c.id);
    let open = if own { 1.0 } else { 1.0 - 0.85 * q.secrecy };
    let name = |e: E| w.name(ctx.data, e, lang);
    let list: Vec<Value> = w.plagues.list.iter().filter(|g| g.known.is_some() || v.omniscient || v.country == Some(w.region_loc[g.origin.i()].0)).map(|g| {
        let told = |o: CountryId, x: f64| if v.sees(o) { x } else { x * (1.0 - 0.85 * w.country(o).society.response.secrecy) };
        let (err, doubt, deadly) = (if v.omniscient { 0.0 } else { crate::remedy::bias(g) }, if v.omniscient { 0.0 } else { 0.75 * (1.0 - g.lore) }, lethality(w, g));
        let mut spots: Vec<(f64, usize)> = g.spots.iter().enumerate().filter(|(_, s)| s.cases > 0.0 || s.i > 0.0).map(|(i, s)| (told(w.region_loc[i].0, s.new) / w.region(RegionId(i as u16)).pop.total().max(1e-9), i)).collect();
        spots.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut lands: Vec<[f64; 3]> = vec![[0.0; 3]; w.countries.len()];
        for (i, s) in g.spots.iter().enumerate() { let o = w.region_loc[i].0; let l = &mut lands[o.i()]; l[0] += told(o, s.new); l[1] += told(o, s.dead); l[2] += s.v * w.region(RegionId(i as u16)).pop.total(); }
        let mut worst: Vec<usize> = (0..lands.len()).filter(|i| lands[*i][1] > 0.0005 || lands[*i][0] > 0.01).collect();
        worst.sort_by(|a, b| lands[*b][0].total_cmp(&lands[*a][0]));
        let mut race: Vec<(&CountryId, &f64)> = g.progress.iter().collect();
        race.sort_by(|a, b| b.1.total_cmp(a.1).then(a.0.cmp(b.0)));
        json!({"id": g.id, "name": g.name, "kind": g.kind, "kind_name": ctx.data.text(lang, &format!("plague.{}", g.kind)), "since": g.since, "known": g.known, "over": g.over, "endemic": g.endemic, "origin": E::Region(g.origin), "origin_name": name(E::Region(g.origin)), "lab": g.lab && (g.traced || v.sees(w.region_loc[g.origin.i()].0)),
            "r0": g.r0 * (1.0 + err), "r0_range": [g.r0 * (1.0 + err) * (1.0 - doubt), g.r0 * (1.0 + err) * (1.0 + doubt)], "lethality": deadly * (1.0 - 1.4 * err), "lethality_range": [deadly * (1.0 - 1.4 * err) * (1.0 - doubt), deadly * (1.0 - 1.4 * err) * (1.0 + 2.0 * doubt)], "lore": g.lore, "genome": g.genome, "test": g.test, "trial": g.trial, "drug": g.drug, "relief": if g.drug.is_some() { g.relief } else { 0.0 }, "cure": g.cure.min(1.0), "half": g.half, "world_dosed": g.world_dosed, "level": g.level, "back": g.back, "gone": g.gone, "team": g.progress.keys().filter(|o| crate::remedy::sharing(w, w.country(**o))).count(), "hidden": g.hidden * if v.omniscient { 1.0 } else { g.lore }, "strain": g.strain, "cases": g.cases, "dead": g.dead, "new": g.new, "killed": g.killed, "countries": g.reached.len(), "vaccine": g.vaccine, "maker": g.maker.map(|m| name(E::Country(m))),
            "race": race.into_iter().take(5).map(|(o, x)| json!({"country": E::Country(*o), "name": name(E::Country(*o)), "progress": x})).collect::<Vec<_>>(),
            "worst": worst.into_iter().take(12).map(|i| json!({"country": E::Country(CountryId(i as u16)), "name": name(E::Country(CountryId(i as u16))), "new": lands[i][0], "dead": lands[i][1], "per_million": lands[i][1] / w.countries[i].population().max(1e-9) * 1e6})).collect::<Vec<_>>(),
            "regions": spots.into_iter().take(700).map(|(x, i)| json!([i, (x * 1e5).round() / 1e5])).collect::<Vec<_>>()})
    }).collect();
    json!({"country": E::Country(c.id), "plagues": list, "levels": LEVELS.iter().zip(levels(c)).filter(|(k, _)| **k != "secrecy" || own).map(|(k, x)| (k.to_string(), json!(x))).collect::<serde_json::Map<_, _>>(),
        "cases": q.cases * open, "dead": q.dead * open, "dead_total": q.dead_total * open, "load": q.load, "dosed": q.dosed, "stock": q.stock, "appetite": appetite(c), "fatigue": q.fatigue, "doubt": q.doubt, "fear": q.fear, "compliance": q.compliance, "activity": q.activity, "cost": q.cost, "schools": {"shut": q.shut_share, "at_home": q.home, "missed": c.society.folk.pupils_missed(school_rules(ctx.data)), "missed_adults": c.society.folk.adults_missed(school_rules(ctx.data)), "regions": q.shut.iter().map(|(r, x)| json!({"region": E::Region(*r), "level": x, "alone": q.alone.contains(r)})).collect::<Vec<_>>()},
        "research": q.research, "orders": q.orders, "race_months": race_months(c), "readiness": ready(c), "ills": crate::ills::view(w.late().country(c.id)), "hoard": q.hoard, "plant": q.plant, "body": crate::care::view(w, ctx, c, v)})
}
fn lethality(w: &World, g: &Plague) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for r in w.countries.iter().flat_map(|c| &c.regions) { for (a, l) in r.pop.ages.iter().zip(&g.lethal) { let x: f64 = a.iter().sum(); s += x * l; n += x; } }
    s / f64::max(n, 1e-9)
}
