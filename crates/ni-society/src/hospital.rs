use crate::{P, body, program, stat::km};
use ni_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use EntityRef as E;

const REF: f64 = 1e5;
struct Table { starts: BTreeMap<i32, BTreeMap<String, Vec<f64>>>, net: BTreeMap<i32, [BTreeSet<String>; 2]>, weight: [f64; 10], usual: [f64; 9], days: f64, leave: f64 }
fn table(d: &GameData) -> &'static Table {
    d.table(|d| {
        let v = d.extra("society/hospitals.json").unwrap_or_default();
        let r = hospital_rules(d);
        let starts = v["starts"].as_object().into_iter().flatten().filter_map(|(y, t)| Some((y.parse().ok()?, serde_json::from_value(t.clone()).ok()?))).collect();
        let net = v["filled"].as_object().into_iter().flatten().filter_map(|(y, t)| Some((y.parse().ok()?, ["new_doctors", "new_nurses"].map(|k| serde_json::from_value(t[k].clone()).unwrap_or_default())))).collect();
        let of = |k: &str, f: &str| v["need"][k][f].as_f64().unwrap_or(0.0);
        let names = CAUSES.iter().copied().chain(["births"]);
        let days: Vec<f64> = names.map(|k| of(k, "cases") * of(k, "stay")).collect();
        let all = days.iter().sum::<f64>().max(1e-9);
        let usual = std::array::from_fn(|q| { let k = CAUSES[q]; of(k, "cases") / of(k, "per_death").max(1e-9) / REF / (1.0 - r.effect[q] * r.reference[0]) });
        Table { starts, net, weight: std::array::from_fn(|q| days[q] / all), usual, days: all / REF, leave: v["leave"].as_f64().unwrap_or(0.0245) }
    })
}
fn facts(d: &GameData, iso: &str, year: i32) -> ([f64; 8], [bool; 2]) {
    let t = table(d);
    let Some((y, row)) = t.starts.iter().filter_map(|(y, x)| Some((*y, x.get(iso)?))).min_by_key(|x| (x.0 - year).abs()) else { return (hospital_rules(d).usual, [true; 2]) };
    (std::array::from_fn(|i| row.get(i).copied().unwrap_or(0.0)), std::array::from_fn(|k| t.net.get(&y).is_some_and(|x| x[k].contains(iso))))
}

struct State { money: f64, pay: f64, work: f64, quality: f64 }
fn state(c: &Country, d: &GameData, p: &P) -> State {
    let people = c.population().max(1e-9);
    let funded = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
    let i = d.find_industry("healthcare_ind");
    let b = &c.society.ills.body;
    State {
        money: (p.get(c, "spend_health") * funded + program(c, "health").0 + crate::insurers::money(c)).max(0.0005) * c.econ.m.gdp_real / people,
        pay: c.econ.m.wage / c.econ.m.cpi.max(1e-9) * p.get(c, "public_wages") * funded * (1.0 + hospital_rules(d).raise * (b.tools[4] - b.tools0[4])),
        work: c.econ.plants.iter().filter(|x| Some(x.industry) == i).map(|x| x.workers).sum::<f64>() / people,
        quality: c.institutions.list.get("health").map_or(1.0, |i| if i.quality > 0.0 { i.quality } else { 1.0 }),
    }
}
fn medicines(c: &Country, d: &GameData) -> f64 { d.find_good("pharmaceuticals").map_or(0.0, |g| c.econ.x.dem.get(g.i()).copied().unwrap_or(0.0) * c.econ.x.fill.get(g.i()).copied().unwrap_or(1.0).clamp(0.0, 1.0)) / c.population().max(1e-9) }
fn up(now: f64, start: f64, lo: f64, hi: f64) -> f64 { if start > 1e-12 && now.is_finite() { (now / start).clamp(lo, hi) } else { 1.0 } }

fn minutes(r: &HospitalRules, x: &Region, level: f64, need: f64, load: f64) -> f64 {
    let people = x.pop.total().max(1e-3);
    let crews = (r.crews * level.max(0.0) * x.ward.staff[1] / 100.0).max(0.05);
    let stations = (crews / r.crews_station).max(0.2);
    let way = |land: f64, share: f64, speed: f64| 0.5 * (x.area.max(1.0) * land / (stations * share).max(0.05)).sqrt() * r.detour / speed * 60.0;
    let road = x.econ.transport.clamp(0.3, 2.0).sqrt() * (1.0 - 0.5 * x.damage.clamp(0.0, 1.0));
    let go = (r.city[1] * way(r.city[0], r.city[1], r.speed[1]) + (1.0 - r.city[1]) * way(1.0 - r.city[0], 1.0 - r.city[1], r.speed[0])) / road;
    let duty = (crews * r.on_duty).max(0.05);
    let job = r.job * load.clamp(1.0, 2.0);
    let busy = (r.calls * need * people * 10.0 / 8766.0 * job / duty).clamp(0.0, r.busiest);
    let held = job * 60.0 * busy.powf((2.0 * (duty + 1.0)).sqrt() - 1.0) / (duty * (1.0 - busy));
    (r.dispatch + go + held).min(180.0)
}

struct Demand { need: Vec<f64>, without: Vec<[f64; 9]>, ages: Vec<[[f64; 9]; 2]> }
pub(crate) fn old_band(r: &HospitalRules) -> usize { r.old_age / 5 }
fn demand(c: &Country, t: &Table, r: &HospitalRules, served: &[[f64; 9]; 2]) -> Demand {
    let b = &c.society.ills.body;
    let raise: [[f64; 9]; 2] = std::array::from_fn(|k| std::array::from_fn(|q| c.society.death_k / (1.0 - r.effect[q] * served[k][q])));
    let (size, _) = body::groups(c);
    let mind = b.mind.iter().zip(&size).map(|(a, s)| a * s).sum::<f64>() / size.iter().sum::<f64>().max(1e-9) / body::DOWN;
    let first_old = old_band(r);
    let ages: Vec<[[f64; 9]; 2]> = c.regions.iter().map(|x| {
        let mut out = [[0.0; 9]; 2];
        for (i, (a, m)) in x.pop.ages.iter().zip(if b.toll.len() == b.rates.len() { &b.toll } else { &b.rates }).enumerate() { let (n, k): (f64, usize) = (a.iter().sum(), (i >= first_old) as usize); for q in 0..9 { out[k][q] += n * m[q].max(1e-9) * raise[k][q]; } }
        out
    }).collect();
    let without: Vec<[f64; 9]> = ages.iter().map(|v| std::array::from_fn(|q| v[0][q] + v[1][q])).collect();
    let need = c.regions.iter().zip(&without).map(|(x, u)| {
        let people = x.pop.total().max(1e-9);
        let own: f64 = (0..9).map(|q| t.weight[q] * if q == 5 { if mind > 0.0 { mind } else { 1.0 } } else { (u[q] / people / t.usual[q].max(1e-12)).max(0.0).powf(r.burden) }).sum();
        own + t.weight[9] * (x.pop.births_y / people / r.reference[1]).clamp(0.0, 6.0)
    }).collect();
    Demand { need, without, ages }
}

fn covered(c: &Country) -> Option<[f64; 10]> { c.institutions.list.get("health").filter(|i| i.base > 0.0 || i.covered.iter().any(|x| *x > 0.0)).map(|i| i.covered.map(|x| x.clamp(0.0, 1.0))) }
fn access(c: &Country, r: &HospitalRules, private: f64) -> ([f64; 10], [f64; 10], [f64; 2]) {
    let (size, money) = body::groups(c);
    let all = size.iter().sum::<f64>().max(1e-9);
    let mean = (money.iter().zip(&size).map(|(m, s)| m * s).sum::<f64>() / all).max(1e-12);
    let mut lean = private;
    let mut pays = [0.0; 10];
    for _ in 0..6 {
        pays = std::array::from_fn(|g| (lean * (money[g] / mean).max(0.0)).min(r.affordable));
        let got = pays.iter().zip(&size).map(|(a, s)| a * s).sum::<f64>() / all;
        if got > 1e-9 { lean *= (private / got).min(4.0); }
    }
    let covered = covered(c).unwrap_or([r.insured; 10]);
    let old = GroupKind::Retirees.i();
    let reach = [false, true].map(|late| { let (n, v) = (0..10).filter(|g| (*g == old) == late).fold((0.0, 0.0), |a, g| (a.0 + size[g], a.1 + size[g] * (1.0 - (1.0 - covered[g]) * (1.0 - pays[g])))); if n > 1e-12 { (v / n).clamp(r.reach_least, 1.0) } else { 1.0 } });
    (covered, pays, reach)
}

fn init(c: &mut Country, ctx: &Ctx, p: &P, now: Date, luck: f64, level: f64) {
    let (d, r, t) = (ctx.data, hospital_rules(ctx.data), table(ctx.data));
    let (f, net) = facts(d, &c.iso3, now.year());
    let people = c.population().max(1e-9);
    let rich: Vec<f64> = { let mean = c.regions.iter().map(|x| x.econ.gdp_y).sum::<f64>() / people; c.regions.iter().map(|x| (x.econ.gdp_y / x.pop.total().max(1e-9) / mean.max(1e-12)).clamp(0.2, 5.0)).collect() };
    let sum = |k: f64| c.regions.iter().zip(&rich).map(|(x, y)| x.pop.total() * y.powf(k)).sum::<f64>().max(1e-9);
    let sums = [sum(r.tilt[0]), sum(r.tilt[1])];
    let mut h = Hospitals { ready: true, drugs: 1.0, work: 1.0, pay: 1.0, hope: 1.0, strain: 0.3 * luck, served: [r.reference[0]; 9], served_age: [[r.reference[0]; 9]; 2], ..Default::default() };
    for k in 0..2 { h.pool[k] = f[1 + k] * people; h.working[k] = h.pool[k]; h.posts[k] = h.pool[k] / (1.0 - r.vacant); h.study[k] = f[6 + k] * people; }
    h.private = (1.0 - f[4]).clamp(0.02, 0.95);
    crate::insurers::init(c, d, p, h.private);
    let s = state(c, d, p);
    for (k, v) in [("medicines", medicines(c, d)), ("money", s.money), ("money_now", s.money), ("quality_now", s.quality), ("pay", s.pay), ("work", s.work), ("quality", s.quality), ("doctors", h.pool[0] / people), ("nurses", h.pool[1] / people), ("posts_0", h.posts[0] / people), ("posts_1", h.posts[1] / people), ("study_0", f[6]), ("study_1", f[7]), ("net_0", f64::from(net[0])), ("net_1", f64::from(net[1])), ("private", h.private), ("policy", p.get(c, "private_healthcare")), ("graduates", c.society.graduates[1]), ("beds", f[0])] { h.start.insert(k.into(), v); }
    for (x, y) in c.regions.iter_mut().zip(&rich) {
        let n = x.pop.total();
        let (staff, bed) = (n * y.powf(r.tilt[0]) / sums[0], n * y.powf(r.tilt[1]) / sums[1]);
        let beds = f[0] * people * bed;
        x.ward = Ward { beds, plan: beds / n.max(1e-9), staff: h.pool.map(|v| v * staff), seat: h.pool.map(|v| v * staff / beds.max(1e-9)), harmed: x.ward.harmed, help: 1.0, toll: 1.0, load: r.stay_beds, ..Default::default() };
    }
    c.society.hospitals = h;
    for _ in 0..6 { let w = work(c, d, t, r, level, true); let h = &mut c.society.hospitals; (h.served, h.first, h.served_age, h.first_age) = (w.served, w.served, w.ages, w.ages); if w.days > 0.0 { h.start.insert("stay".into(), r.stay_beds / w.days); } }
    let w = work(c, d, t, r, level, true);
    for x in &mut c.regions { x.ward.minutes0 = x.ward.minutes; x.ward.help = 1.0; }
    let h = &mut c.society.hospitals;
    (h.served, h.first, h.served_age, h.first_age) = (w.served, w.served, w.ages, w.ages);
    for (k, v) in [("wait", h.wait), ("queue", h.queue / people), ("lost", h.lost() / people), ("load", h.load), ("minutes", h.minutes)] { h.start.insert(k.into(), v); }
}

struct Work { served: [f64; 9], ages: [[f64; 9]; 2], days: f64 }
fn work(c: &mut Country, d: &GameData, t: &Table, r: &HospitalRules, level: f64, fresh: bool) -> Work {
    let h = &c.society.hospitals;
    let need = demand(c, t, r, &h.served_age);
    let (covered, pays, now_open) = access(c, r, h.private);
    let away = crate::schools::kept_from_work(c, d);
    let reaches: [f64; 2] = if fresh || h.open <= 0.0 { now_open } else { std::array::from_fn(|k| h.reach[k] + (now_open[k] - h.reach[k]) / insurer_rules(d).reach_pace) };
    let reach = { let (size, _) = body::groups(c); let old = size[GroupKind::Retirees.i()] / size.iter().sum::<f64>().max(1e-9); reaches[0] * (1.0 - old) + reaches[1] * old };
    let kit = up(h.at("money_now"), h.at("money"), r.money_bounds[0], r.money_bounds[1]).powf(r.money) * up(h.at("quality_now"), h.at("quality"), r.service_bounds[0], r.service_bounds[1]).powf(r.service) * (1.0 - h.strike) * (1.0 - away) * (1.0 - h.upset);
    let stay = if h.start.contains_key("stay") { h.at("stay") } else { 0.0 };
    let n = c.regions.len();
    let mut hands = vec![0.0; n];
    let (mut wish, mut bed, mut out, mut full) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![[0.0; 2]; n]);
    let mut more = vec![0.0; n];
    let deal = |have: f64, load: f64| { let s = (have / load.max(1e-9)).min(1.0); let u = r.urgent(s); [u, if s >= 1.0 { 1.0 } else { ((s - r.urgent_hands * u) / (1.0 - r.urgent_hands)).clamp(0.0, 1.0) }] };
    let (mut days, mut beds) = (0.0, 0.0);
    for (i, x) in c.regions.iter().enumerate() {
        let (w, people) = (&x.ward, x.pop.total().max(1e-9));
        let lying: f64 = (0..4).map(|k| w.harmed[k] * r.harmed_stay[k] / 30.0).sum();
        more[i] = lying * 365.0 / (people * 1000.0) / t.days.max(1e-9);
        hands[i] = r.hands(w.staff[0], w.staff[1], people) * kit;
        full[i] = deal(hands[i], need.need[i] * reach + more[i]);
        let part = r.urgent_beds + (1.0 - r.urgent_beds) * full[i][1];
        let own = need.need[i] * reach * part * people;
        wish[i] = own * stay + lying;
        bed[i] = (w.beds * (1.0 - r.damage * x.damage).clamp(0.0, 1.0)).max(1e-6);
        days += own;
        beds += bed[i];
    }
    let mut taken = vec![0.0; n];
    for i in 0..n {
        let over = (wish[i] - r.surge * bed[i]).max(0.0) * r.transfer;
        if over <= 1e-9 { continue; }
        let at = (c.regions[i].lat, c.regions[i].lon);
        let pull: Vec<f64> = (0..n).map(|j| if j == i { 0.0 } else { (bed[j] - wish[j] - taken[j]).max(0.0) * (-km(at, (c.regions[j].lat, c.regions[j].lon)) / r.transfer_km).exp() }).collect();
        let sum: f64 = pull.iter().sum();
        if sum <= 1e-9 { continue; }
        let go = over.min(sum);
        out[i] = go;
        for (v, k) in taken.iter_mut().zip(&pull) { *v += go * k / sum; }
    }
    let (mut served, mut dead, mut avoidable) = ([[0.0; 9]; 2], [[0.0; 9]; 2], [0.0; 9]);
    let mut each = vec![[0.0; 9]; n];
    let (mut load, mut queue, mut wait, mut flow_all, mut mins, mut all) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let drugs = h.drugs.clamp(0.0, 1.0);
    for i in 0..n {
        let x = &mut c.regions[i];
        let people = x.pop.total().max(1e-9);
        let now = wish[i] - out[i] + taken[i];
        let extra = if stay > 0.0 { (taken[i] - out[i]) / stay / people } else { 0.0 };
        let mut s = if extra.abs() > 1e-9 { deal(hands[i], (need.need[i] * reach + more[i] + extra).max(0.2 * need.need[i] * reach)) } else { full[i] };
        let lost = ((now - r.surge * bed[i]).max(0.0) / now.max(1e-9)).min(1.0);
        let light = (1.0 - r.urgent_beds) * s[1] / (r.urgent_beds + (1.0 - r.urgent_beds) * s[1]);
        if lost > 0.0 { s[1] *= 1.0 - (lost / light.max(1e-9)).min(1.0); s[0] *= 1.0 - (lost - light).max(0.0) / (1.0 - light).max(1e-9); }
        let w = &mut x.ward;
        let ask = r.referred / 12000.0 * people * need.need[i] * reach;
        let can = (ask * s[1]).max(1e-9);
        if fresh { w.queue = can * (r.patience * (1.0 / s[1].max(0.02)).ln()).max(r.quickest); }
        else { let long = w.queue / can; let join = ask * (-(long - r.quickest).max(0.0) / r.patience).exp(); let gone = can.min(w.queue / r.quickest); w.queue = (w.queue + join - gone).max(0.0); }
        let long = (w.queue / can).min(r.longest);
        let treated = if fresh { s[1] } else { s[1].min(w.queue / r.quickest / ask.max(1e-12)) };
        w.need = need.need[i];
        w.load = now / bed[i];
        w.share = s;
        w.wait = 0.5 * long * 4.35;
        (w.sent, w.taken) = (out[i], taken[i]);
        w.inside = w.harmed;
        let (need_here, busy) = (w.need, w.load);
        let m = minutes(r, x, level, need_here, busy);
        let w = &mut x.ward;
        w.minutes = m;
        if w.minutes0 > 0.0 { w.help = ((w.minutes0 - m) / r.golden).exp().clamp(r.rescue_bound[0], r.rescue_bound[1]); }
        let (a, b) = (r.worth(s[0]), r.worth(treated));
        let late = 1.0 - (-m / r.golden).exp();
        w.lost = 0.0;
        for q in 0..9 {
            let v = (r.urgent_part[q] * a + (1.0 - r.urgent_part[q]) * b) * (1.0 - r.drugs[q] * (1.0 - drugs)) * (1.0 - r.timed[q] * late);
            let u = need.without[i][q];
            each[i][q] = (0..2).map(|k| need.ages[i][k][q] * v * reaches[k]).sum::<f64>() / u.max(1e-15);
            for k in 0..2 { served[k][q] += v * reaches[k] * need.ages[i][k][q]; dead[k][q] += need.ages[i][k][q]; }
            avoidable[q] += u * r.effect[q] * (1.0 - each[i][q]);
            w.lost += u * r.effect[q] * (1.0 - each[i][q]);
        }
        load += now;
        queue += w.queue;
        wait += w.wait * can;
        flow_all += can;
        mins += m * people;
        all += people;
    }
    let by_age: [[f64; 9]; 2] = std::array::from_fn(|k| std::array::from_fn(|q| served[k][q] / dead[k][q].max(1e-12)));
    let served: [f64; 9] = std::array::from_fn(|q| (served[0][q] + served[1][q]) / (dead[0][q] + dead[1][q]).max(1e-12));
    let slow = if fresh { 1.0 } else { r.smooth };
    for (x, (v, u)) in c.regions.iter_mut().zip(each.iter().zip(&need.without)) {
        let (mut a, mut b) = (0.0, 0.0);
        for q in 0..9 { a += u[q] * (1.0 - r.effect[q] * v[q]); b += u[q] * (1.0 - r.effect[q] * served[q]); }
        let toll = (a / b.max(1e-12)).clamp(0.5, 2.0);
        x.ward.toll = if fresh || x.ward.toll <= 0.0 { toll } else { x.ward.toll + (toll - x.ward.toll) / slow };
    }
    let h = &mut c.society.hospitals;
    h.avoidable = avoidable;
    h.load = load / beds.max(1e-9);
    (h.queue, h.wait, h.minutes) = (queue, wait / flow_all.max(1e-12), mins / all.max(1e-9));
    (h.covered, h.pays, h.open, h.reach) = (covered, pays, reach, reaches);
    let public = 1.0 - h.private;
    let (size, _) = body::groups(c);
    let total = size.iter().sum::<f64>().max(1e-9);
    let mean = |v: &[f64; 10]| v.iter().zip(&size).map(|(a, s)| a * s).sum::<f64>() / total;
    let supply = c.regions.iter().zip(&hands).map(|(x, v)| x.pop.total() * v).sum::<f64>() / all.max(1e-9) / (c.regions.iter().map(|x| x.pop.total() * x.ward.need).sum::<f64>() / all.max(1e-9)).max(1e-9);
    let paid = (supply * c.society.hospitals.private / mean(&pays).max(1e-6)).min(1.0);
    let rest: [f64; 10] = std::array::from_fn(|g| covered[g] * (1.0 - pays[g] * paid));
    let common = ((supply * public + (supply * c.society.hospitals.private - paid * mean(&pays)).max(0.0)) / mean(&rest).max(1e-6)).min(1.0);
    let care: [f64; 10] = std::array::from_fn(|g| pays[g] * r.worth(paid) + (1.0 - pays[g] * paid) * covered[g] * r.worth(common));
    let usual = mean(&care).max(1e-9);
    c.society.hospitals.care = care.map(|v| (v / usual).clamp(r.care_bound[0], r.care_bound[1]));
    Work { served, ages: by_age, days: days / beds.max(1e-9) }
}

pub(crate) fn month(c: &mut Country, ctx: &Ctx, p: &P, now: Date, sky: &ni_core::model::climate::Climate) -> Vec<Event> {
    let (d, r, t) = (ctx.data, hospital_rules(ctx.data), table(ctx.data));
    let level = sky.care.get(c.id.i()).map_or(1.0, |x| x.rescue.level / x.rescue.base.max(1e-3));
    if c.society.ills.body.rates.is_empty() || c.regions.is_empty() { return vec![]; }
    if !c.society.hospitals.ready && covered(c).is_none() && now.months_since(c.society.ills.body.since) < 2 { return vec![]; }
    if !c.society.hospitals.ready { let luck = ctx.rng("society.hospital", c.id.0 as u64).f(); init(c, ctx, p, now, luck, level); }
    let s = state(c, d, p);
    let people = c.population().max(1e-9);
    let union = p.get(c, "union_rights");
    let policy = p.get(c, "private_healthcare");
    let sold = medicines(c, d);
    let tools = { let b = &c.society.ills.body; b.tools[3] - b.tools0[3] };
    let graduates = c.society.graduates[1];
    let front = c.forces.wounded * r.wounded / 1.0f64.max(c.regions.iter().map(|x| x.ward.beds).sum());
    for x in &mut c.regions { let v = front * x.ward.beds; x.ward.harmed[0] *= r.civil_hurt; x.ward.admit(0, v); }

    let turned = c.institutions.list.get("health").map_or(0.0, |i| i.turned);
    let h = &mut c.society.hospitals;
    let felt = h.at("money_now");
    h.start.insert("money_now".into(), if felt > 0.0 { felt + (s.money - felt) / insurer_rules(d).stocks } else { s.money });
    h.start.insert("quality_now".into(), s.quality);
    h.upset = reform_rules(d).hospital_loss(h.upset, turned);
    let stocked = (up(sold, h.at("medicines"), 0.0, 9.0) / (1.0 - r.thrift)).min(1.0);
    h.drugs += (stocked - h.drugs) / 2.0;
    h.private = (h.at("private") + r.private_policy * (policy - h.at("policy"))).clamp(0.02, 0.98);
    h.work += (up(s.work, h.at("work"), 0.2, 4.0) - h.work) / r.work_pace;
    h.pay = up(s.pay, h.at("pay"), 0.05, 10.0);
    h.hope += (h.pay - h.hope) / r.habit;
    let behind = (1.0 - h.pay / h.hope.max(1e-9)).clamp(-0.5, 0.9);
    let before = h.working;
    for k in 0..2 {
        let trained = h.pool[k] / people / h.at(["doctors", "nurses"][k]).max(1e-9);
        h.posts[k] = h.at(["posts_0", "posts_1"][k]) * people * h.work * trained.max(0.05).powf(r.follow);
        let goal = h.at(["study_0", "study_1"][k]) * people * (1.0 + r.study_training[0] * tools).clamp(0.1, 3.0) * up(s.money, h.at("money"), 0.2, 5.0).powf(r.study_training[1]) * up(graduates, h.at("graduates"), 0.3, 2.5).powf(0.4);
        h.study[k] += (goal - h.study[k]) / r.study[k];
        let quits = r.quit * behind.max(0.0);
        h.pool[k] = (h.pool[k] + (h.study[k] + h.came[k] - h.left[k] - h.pool[k] * (t.leave + quits)) / 12.0).max(0.0);
        h.working[k] = h.pool[k].min(h.posts[k]);
    }
    let empty = (0.5 * (h.vacant(0) + h.vacant(1)) - r.vacant).max(0.0);
    let anger = r.grudge[1] * (behind - r.grudge[0]).max(0.0) + r.overwork * (empty + 0.5 * (h.load - 1.0).clamp(0.0, 1.0));
    h.strain = if anger > 0.0 { h.strain + r.strain_pace * anger * (0.4 + 1.2 * union) } else { h.strain * r.calm };
    let struck = h.strain > 1.0;
    let again = h.strike > 0.0;
    h.strike = if struck { r.strike[0] + (r.strike[1] - r.strike[0]) * union } else { 0.0 };
    if struck { h.strain *= r.strike_ease + 0.4; if !again { h.strikes += 1; } }
    let working = h.working;
    let scale: [f64; 2] = std::array::from_fn(|k| if before[k] > 1e-9 { working[k] / before[k] } else { 1.0 });
    let rich = up(s.money, h.at("money"), 0.3, 3.0);
    let seats: [f64; 2] = std::array::from_fn(|k| c.regions.iter().map(|x| x.ward.seat[k] * x.ward.beds * (1.0 - r.damage * x.damage).clamp(0.0, 1.0)).sum::<f64>().max(1e-9));
    for x in &mut c.regions {
        let whole = (1.0 - r.damage * x.damage).clamp(0.0, 1.0);
        let n = x.pop.total();
        let w = &mut x.ward;
        w.beds += (w.plan * n * rich.powf(0.5) - w.beds) / 120.0;
        for k in 0..2 { let goal = working[k] * w.seat[k] * w.beds * whole / seats[k]; w.staff[k] = (w.staff[k] * scale[k] + (goal - w.staff[k]) / r.moving).max(0.0); }
    }
    let w = work(c, d, t, r, level, false);
    let h = &mut c.society.hospitals;
    for q in 0..9 { h.served[q] += (w.served[q] - h.served[q]) / r.smooth; for k in 0..2 { h.served_age[k][q] += (w.ages[k][q] - h.served_age[k][q]) / r.smooth; } }
    let b = &mut c.society.ills.body;
    b.medics = (working[0] / h.at("doctors").max(1e-9) * working[1] / h.at("nurses").max(1e-9)).max(0.0).sqrt() / people;
    b.trainees = (h.study[0] / people / h.at("study_0").max(1e-9)).clamp(0.0, 9.0);
    c.society.hospitals.idle = (r.idle * (c.society.hospitals.queue - c.society.hospitals.at("queue") * people) / people).clamp(-0.02, 0.05);
    for x in &mut c.regions { x.ward.harmed = [0.0; 4]; }
    if c.full() { news(c, d, now, struck && !again) } else { vec![] }
}

fn news(c: &mut Country, d: &GameData, now: Date, struck: bool) -> Vec<Event> {
    let r = hospital_rules(d);
    let (id, mut out) = (c.id, vec![]);
    if let Some(x) = c.regions.iter_mut().filter(|x| x.ward.load > r.news_full[0] && x.ward.told.is_none_or(|t| now.months_since(t) >= r.news_full[1] as i32)).max_by(|a, b| (a.ward.load * a.pop.total()).total_cmp(&(b.ward.load * b.pop.total()))) {
        x.ward.told = Some(now);
        out.push(Event::new("hospital.full", r.news_full[2]).country(id).region(x.id).entity(E::Region(x.id)).args(args! {"country" => E::Country(id), "region" => E::Region(x.id), "load" => (x.ward.load * 100.0).round()}));
    }
    let people = c.population().max(1e-9);
    let h = &mut c.society.hospitals;
    let gone = h.left[0] / h.pool[0].max(1e-9);
    let to = h.gone.first().map(|x| x.0);
    let facts = args! {"country" => E::Country(id), "wait" => h.wait.round(), "queue" => (h.queue * 1000.0).round(), "drugs" => (h.drugs * 100.0).round(), "left" => h.left[0].round(), "to" => E::Country(to.unwrap_or(id)), "doctors" => (h.pool[0] / people * 10.0).round() / 10.0};
    let long = h.wait > r.news_wait[0] * h.at("wait").max(2.0);
    let low = h.drugs < r.news_drugs[0];
    let mut say = |key: &str, on: bool, months: f64, weight: f64| if on && h.told.get(key).is_none_or(|t| now.months_since(*t) >= months as i32) { h.told.insert(key.into(), now); out.push(Event::new(key, weight).country(id).entity(E::Country(id)).args(facts.clone())); };
    say("hospital.strike", struck, r.news_strike[0], r.news_strike[1]);
    say("hospital.flight", gone > r.news_flight[0] && to.is_some(), r.news_flight[1], r.news_flight[2]);
    say("hospital.drugs", low, r.news_drugs[1], r.news_drugs[2]);
    say("hospital.wait", long, r.news_wait[1], r.news_wait[2]);
    out
}

pub(crate) fn flight(w: &mut World, d: &GameData, p: &P) {
    let r = hospital_rules(d);
    struct Side { pay: f64, blocs: Vec<bool>, room: [f64; 2], open: f64, on: bool, ruin: f64 }
    let sides: Vec<Side> = w.countries.iter().map(|c| {
        let (h, b) = (&c.society.hospitals, &c.society.ills.body);
        let funded = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
        let people = c.population().max(1e-9);
        let pay = (c.econ.m.gdp / c.econ.m.fx.max(1e-9) / people * 1000.0).max(200.0) * p.get(c, "public_wages") * funded.max(0.2) * (1.0 + r.raise * (b.tools[4] - b.tools0[4]));
        let ruin = c.regions.iter().map(|x| x.damage * x.pop.total()).sum::<f64>() / people + 0.5 * h.strike;
        Side { pay: pay.ln(), blocs: r.free.iter().map(|k| c.in_bloc(k)).collect(), room: std::array::from_fn(|k| h.posts[k] * (h.vacant(k) / r.vacant).clamp(r.lure[0], r.lure[1])), open: 0.4 + 1.5 * p.get(c, "immigration"), on: h.ready && c.alive() && people > 1.0, ruin }
    }).collect();
    let world: [f64; 2] = std::array::from_fn(|k| sides.iter().filter(|s| s.on).map(|s| s.room[k] * f64::from(s.pay > 9.5)).sum::<f64>().max(1.0));
    let n = sides.len();
    let mut came = vec![[0.0; 2]; n];
    let mut left: Vec<([f64; 2], Vec<(CountryId, f64)>)> = Vec::with_capacity(n);
    for (i, a) in sides.iter().enumerate() {
        let mut go = ([0.0; 2], vec![]);
        if a.on {
            let pool = w.countries[i].society.hospitals.pool;
            for (j, z) in sides.iter().enumerate() {
                let gain = z.pay - a.pay + a.ruin - z.ruin;
                if i == j || !z.on || z.pay <= 9.5 || gain <= 0.1 { continue; }
                let free = a.blocs.iter().zip(&z.blocs).any(|(x, y)| *x && *y);
                let open = if free { 1.0 } else { r.barrier * z.open } * w.borders.entry(CountryId(j as u16), CountryId(i as u16));
                for k in 0..2 {
                    let v = pool[k] * r.flight[k] * gain * open * z.room[k] / world[k];
                    go.0[k] += v;
                    came[j][k] += v;
                    if k == 0 { go.1.push((CountryId(j as u16), v)); }
                }
            }
            go.1.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
            go.1.truncate(4);
        }
        left.push(go);
    }
    for ((c, (gone, to)), new) in w.countries.iter_mut().zip(left).zip(came) {
        let people = c.population().max(1e-9);
        let h = &mut c.society.hospitals;
        if !h.ready { continue; }
        if !h.start.contains_key("flight") {
            h.start.insert("flight".into(), gone[0] / h.pool[0].max(1e-9));
            for k in 0..2 { if h.at(["net_0", "net_1"][k]) > 0.0 { let key = ["study_0", "study_1"][k]; let v = (h.at(key) + (gone[k] - new[k]) / people).max(0.3 * h.at(key)); h.study[k] = v * people; h.start.insert(key.into(), v); } }
        }
        (h.left, h.came, h.gone) = (gone, new, to);
    }
}

pub fn care_change(c: &Country, d: &GameData) -> [f64; 9] {
    let (h, r) = (&c.society.hospitals, hospital_rules(d));
    if !h.ready { return [0.0; 9]; }
    std::array::from_fn(|q| ((1.0 - r.effect[q] * h.served[q]) / (1.0 - r.effect[q] * h.first[q])).ln())
}
pub fn care_tilt(c: &Country, d: &GameData) -> [[f64; 9]; AGE_BANDS] {
    let (h, r) = (&c.society.hospitals, hospital_rules(d));
    if !h.ready { return [[0.0; 9]; AGE_BANDS]; }
    let mean = care_change(c, d);
    let ages: [[f64; 9]; 2] = std::array::from_fn(|k| std::array::from_fn(|q| ((1.0 - r.effect[q] * h.served_age[k][q]) / (1.0 - r.effect[q] * h.first_age[k][q])).ln() - mean[q]));
    std::array::from_fn(|band| ages[(band >= old_band(r)) as usize])
}
fn longer(h: &Hospitals) -> f64 { (h.wait.max(1.0) / h.at("wait").max(1.0)).ln() }
pub fn felt(c: &Country, d: &GameData, k: usize) -> f64 {
    let (h, r) = (&c.society.hospitals, hospital_rules(d));
    if !h.ready { return 0.0; }
    let own = 1.0 - h.pays[k];
    -(r.felt[0] * longer(h).clamp(-1.0, 2.0) + r.felt[1] * h.strike) * own
}
pub fn issue(c: &Country, d: &GameData) -> f64 {
    let (h, r) = (&c.society.hospitals, hospital_rules(d));
    if !h.ready { return 0.0; }
    r.issue[0] * longer(h).clamp(0.0, 2.0) + r.issue[1] * h.strike
}
pub fn epidemic_beds(x: &Region, d: &GameData) -> f64 { x.ward.beds * (1.0 - hospital_rules(d).damage * x.damage).clamp(0.05, 1.0) * hospital_rules(d).germ_beds / (x.pop.total() * 1000.0).max(1e-9) }

fn place(d: &GameData, lang: &str, x: &Region) -> String { let r = &d.regions[x.id.i()]; if lang == "pl" { r.name_pl.clone() } else { r.name_en.clone() } }
pub fn view(w: &World, d: &GameData, c: &Country) -> Value {
    let h = &c.society.hospitals;
    if !h.ready { return Value::Null; }
    let people = c.population().max(1e-9);
    let per = |x: f64| x / people;
    let staff: Vec<Value> = (0..2).map(|k| json!({"kind": MEDICAL[k], "number": h.pool[k], "per_1000": per(h.pool[k]), "per_1000_start": h.at(MEDICAL[k]), "posts": h.posts[k], "vacant": h.vacant(k), "new": h.study[k], "left": h.left[k], "came": h.came[k]})).collect();
    let beds: f64 = c.regions.iter().map(|x| x.ward.beds).sum();
    json!({"beds": beds, "beds_per_1000": per(beds), "beds_per_1000_start": h.at("beds"), "load": h.load, "load_start": h.at("load"), "queue": h.queue, "queue_start": h.at("queue") * people, "wait": h.wait, "wait_start": h.at("wait"), "minutes": h.minutes, "minutes_start": h.at("minutes"),
        "avoidable": h.lost(), "avoidable_per_100k": per(h.lost()) * 1e5, "avoidable_per_100k_start": h.at("lost") * 1e5, "causes": CAUSES.iter().zip(h.avoidable).map(|(k, v)| json!({"cause": k, "dead": v, "per_100k": per(v) * 1e5})).collect::<Vec<_>>(),
        "staff": staff, "gone_to": h.gone.iter().map(|(i, v)| json!({"country": i.0, "people": v})).collect::<Vec<_>>(), "pay": h.pay, "pay_expected": h.hope, "anger": h.strain.min(1.0), "strike": h.strike, "upset": h.upset, "strikes": h.strikes,
        "medicines": h.drugs, "private": h.private, "idle": h.idle, "groups": (0..10).map(|g| json!({"group": GroupKind::ALL[g].id(), "name": d.text(&w.settings.lang, &format!("group.{}", GroupKind::ALL[g].id())), "insured": h.covered[g], "pays": h.pays[g], "without": (1.0 - h.covered[g]) * (1.0 - h.pays[g]), "care": h.care[g]})).collect::<Vec<_>>(),
        "tools": {"training": c.society.ills.body.tools[3], "pay": c.society.ills.body.tools[4]}, "regions": c.regions.iter().map(|x| { let name = place(d, &w.settings.lang, x); let w = &x.ward; let n = x.pop.total().max(1e-9); json!({"id": x.id, "name": name, "beds": w.beds / n, "doctors": w.staff[0] / n, "nurses": w.staff[1] / n, "load": w.load, "wait": w.wait, "minutes": w.minutes, "sent": w.sent, "taken": w.taken, "avoidable_per_100k": w.lost / n * 1e5, "treated": w.share, "harmed": w.inside.iter().sum::<f64>()}) }).collect::<Vec<_>>()})
}

pub fn card(w: &World, d: &GameData, ask: &CardAsk) -> Option<Card> {
    let c = w.country(ask.country);
    let h = &c.society.hospitals;
    if !h.ready { return None; }
    let people = c.population().max(1e-9);
    let sum = |f: fn(&Ward) -> f64| c.regions.iter().map(|x| f(&x.ward)).sum::<f64>();
    Some(match ask.concept {
        "hospital_load" => {
            let mut card = Card::of(h.load).fact("#card.care_start", h.at("load"), "percent0", "").fact("#card.beds_1000", sum(|w| w.beds) / people, "number1", "");
            if let Some(x) = c.regions.iter().max_by(|a, b| a.ward.load.total_cmp(&b.ward.load)) { card = card.told("#card.fullest_region", format!("{} ({:.0}%)", place(d, ask.lang, x), x.ward.load * 100.0), ""); }
            card
        }
        "hospital_wait" => Card::of(h.wait).fact("#card.care_start", h.at("wait"), "number1", "").fact("#card.on_list", h.queue, "people", "").fact("#card.work_lost", h.upset, "percent0", ""),
        "avoidable_deaths" => { let mut parts: Vec<(usize, f64)> = h.avoidable.iter().map(|v| v / people * 1e5).enumerate().collect(); parts.sort_by(|a, b| b.1.total_cmp(&a.1)); Card::of(h.lost() / people * 1e5).fact("#card.care_start", h.at("lost") * 1e5, "number", "").fact("#card.lost_year", h.lost(), "people", "").parts(parts.into_iter().take(6).map(|(q, v)| CardPart::new(format!("#cause_of_death.{}", CAUSES[q]), v).topic(format!("death_cause.{}", CAUSES[q])))) }
        "medical_staff" => Card::of(h.pool[0] / people).fact("#card.care_start", h.at("doctors"), "number1", "").fact("#card.nurses_1000", h.pool[1] / people, "number1", "").fact("#card.empty_posts", h.vacant(0).max(0.0), "percent0", "").fact("#card.new_doctors", h.study[0] / 1000.0, "people", "").fact("#card.doctors_left", h.left[0] / 1000.0, "people", "").fact("#card.doctors_came", h.came[0] / 1000.0, "people", "").fact("#card.staff_anger", h.strain.min(1.0), "percent0", ""),
        "medicine_supply" => Card::of(h.drugs),
        "hospital_beds" => Card::of(sum(|w| w.beds) / people).fact("#card.care_start", h.at("beds"), "number1", "").fact("#concept.hospital_load", h.load, "percent0", "hospital_load"),
        "waiting_list" => Card::of(h.queue).fact("#card.care_start", h.at("queue") * people, "people", "").fact("#concept.hospital_wait", h.wait, "number1", "hospital_wait"),
        "medical_pay" => Card::of((h.pay / h.hope.max(0.01)).clamp(0.0, 1.0)).fact("#concept.medical_anger", h.strain.min(1.0), "percent0", "medical_anger"),
        "medical_anger" => Card::of(h.strain.min(1.0)).fact("#concept.medical_pay", (h.pay / h.hope.max(0.01)).clamp(0.0, 1.0), "percent0", "medical_pay"),
        "rescue_minutes" => Card::of(h.minutes).fact("#card.care_start", h.at("minutes"), "number1", "").fact("#concept.hospital_load", h.load, "percent0", "hospital_load"),
        "private_care" => { let (size, _) = body::groups(c); let without = (0..10).map(|g| size[g] * (1.0 - h.covered[g]) * (1.0 - h.pays[g])).sum::<f64>() / size.iter().sum::<f64>().max(1e-9); Card::of(h.private).fact("#card.care_start", h.at("private"), "percent0", "").fact("#card.no_care", without, "percent0", "") }
        _ => return None,
    })
}
