use crate::{attitude::*, make::*, ops::*};
use ni_core::prelude::*;
use rayon::prelude::*;
use EntityRef as E;

pub fn finding(w: &mut World, c: CountryId, about: E, key: &str, args: Args, confidence: f64, truth: bool) {
    let date = w.date;
    let f = &mut w.country_mut(c).services.findings;
    if let Some(x) = f.iter_mut().find(|x| x.about == about && x.key == key && x.args == args) { x.date = date; x.confidence = x.confidence.max(confidence); return; }
    f.push(Finding { date, about, key: key.into(), args, confidence: clamp01(confidence), truth });
    if f.len() > 240 { let i = (0..f.len()).min_by(|a, b| (f[*a].confidence - date.months_since(f[*a].date) as f64 * 0.01).total_cmp(&(f[*b].confidence - date.months_since(f[*b].date) as f64 * 0.01))).unwrap_or(0); f.remove(i); }
}

pub fn learn(w: &mut World, a: CountryId, p: PersonId, amount: f64) {
    let d = w.country_mut(a).services.dossiers.entry(p).or_insert(0.0);
    *d = (*d + amount as f32).min(1.0);
    let best = w.ties.indices_of(E::Person(p)).iter().map(|i| *i as usize).filter(|i| { let t = &w.ties.list[*i]; t.hidden && !t.known_to.contains(&a) }).max_by(|x, y| w.ties.list[*x].strength.abs().total_cmp(&w.ties.list[*y].strength.abs()));
    if let Some(i) = best { reveal(w, a, i, 0.9); }
}
fn reveal(w: &mut World, a: CountryId, i: usize, conf: f64) {
    w.ties.list[i].known_to.push(a);
    let t = &w.ties.list[i];
    let (from, to, k) = (t.from, t.to, tie_id(t.kind));
    finding(w, a, from, "finding.people.tie", args! {"who" => from, "other" => to, "kind" => format!("#tie.{k}")}, conf, true);
}
pub fn dig(w: &mut World, a: CountryId, p: PersonId, rng: &mut Rng) -> bool {
    let me = E::Country(a);
    let ws: Vec<f64> = w.person(p).secrets.iter().map(|s| if s.known_by.contains(&me) || s.public { 0.0 } else { 0.3 + s.severity }).collect();
    let Some(i) = rng.weighted(&ws) else { return false };
    let s = &mut w.person_mut(p).secrets[i];
    s.known_by.push(me);
    let (key, sev) = (s.key.clone(), s.severity);
    finding(w, a, E::Person(p), "finding.people.secret", args! {"who" => E::Person(p), "secret" => format!("#secret.{key}"), "severity" => (sev * 100.0).round()}, 0.9, true);
    true
}
pub fn tell(w: &mut World, a: CountryId, x: PersonId) -> usize {
    let mut n = 0;
    let me = E::Person(x);
    let mine: Vec<usize> = w.ties.indices_of(me).iter().map(|i| *i as usize).filter(|i| { let t = &w.ties.list[*i]; t.hidden && !t.known_to.contains(&a) && t.to != E::Country(a) }).take(3).collect();
    for i in mine { reveal(w, a, i, 0.85); n += 1; }
    let c = w.person(x).country;
    let others: Vec<(PersonId, usize)> = w.people.iter().filter(|p| p.country == c).flat_map(|p| p.secrets.iter().enumerate().filter(|(_, s)| s.known_by.contains(&me) && !s.known_by.contains(&E::Country(a)) && !s.public).map(move |(i, _)| (p.id, i))).take(3).collect();
    for (p, i) in others {
        let s = &mut w.person_mut(p).secrets[i];
        s.known_by.push(E::Country(a));
        let (key, sev) = (s.key.clone(), s.severity);
        finding(w, a, E::Person(p), "finding.people.secret", args! {"who" => E::Person(p), "secret" => format!("#secret.{key}"), "severity" => (sev * 100.0).round()}, 0.8, true);
        n += 1;
    }
    let plot = w.country(c).services.pressure.conspirators.clone();
    if plot.contains(&x) { for q in plot { finding(w, a, E::Person(q), "finding.people.conspirator", args! {"who" => E::Person(q), "country" => E::Country(c)}, 0.9, true); n += 1; } }
    n
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let people = by_country(w);
    let upd: Vec<([f64; 3], f64, Vec<f32>)> = (0..w.countries.len()).into_par_iter().map(|i| {
        let c = CountryId(i as u16);
        let s = &w.country(c).services;
        let own = E::Country(c);
        let (sum, n) = people[i].iter().filter(|p| w.person(**p).roles[0] == Role::Spy).fold((0.0, 0.0), |(a, n), p| (a + w.person(*p).opinion_of(own), n + 1.0));
        let intel = w.slots().map(|b| {
            if b == c { return 1.0; }
            let cur = s.intel.get(b.i()).copied().unwrap_or(0.0) as f64;
            let shared = w.diplomacy.treaty(c, b, TreatyKind::IntelSharing);
            let t = clamp01(s.foreign * closeness(w, c, b) * if s.focus.contains(&b) { 1.5 } else if s.focus.is_empty() { 1.0 } else { 0.8 } - 0.25 * w.country(b).services.counter + 0.12 + if shared { 0.2 } else { 0.0 });
            (cur + (t - cur) * 0.08) as f32
        }).collect();
        (service_target(w, ctx.data, c), if n > 0.0 { 0.5 + 0.5 * sum / n } else { 0.6 }, intel)
    }).collect();
    let now = w.date;
    for (co, (t, loyal, intel)) in w.countries.iter_mut().zip(upd) {
        let s = &mut co.services;
        s.foreign += (t[0] - s.foreign) * 0.03;
        s.counter += (t[1] - s.counter) * 0.03;
        s.cyber += (t[2] - s.cyber) * 0.03;
        s.loyalty += (loyal - s.loyalty) * 0.15;
        s.intel = intel;
        s.points_gain = 4.0 + 5.0 * (s.foreign + s.counter);
        s.points = (s.points + s.points_gain * (0.5 + 0.5 * s.loyalty)).min(s.points_gain * 14.0);
        s.watched.retain(|x| x.1 >= now);
        s.dossiers.retain(|_, v| { *v *= 0.995; *v > 0.03 });
        s.findings.retain(|f| now.months_since(f.date) < 120);
    }
    for c in w.country_ids() {
        for (p, _) in w.country(c).services.watched.clone() {
            learn(w, c, p, 0.06);
            let mut rng = ctx.rng("people.watch", (c.0 as u64) << 32 | p.0 as u64);
            if rng.chance(0.12 + 0.2 * w.country(c).services.counter) { dig(w, c, p, &mut rng); }
        }
    }
    for c in w.country_ids() {
        let f = w.country(c).services.foreign;
        if !w.country(c).full() || f < 0.3 { continue; }
        let mut rng = ctx.rng("people.recon", c.0 as u64);
        if !rng.chance(f * 0.5) { continue; }
        let s = &w.country(c).services;
        let ws: Vec<f64> = w.slots().map(|b| if b == c || people[b.i()].is_empty() { 0.0 } else { (s.intel[b.i()] as f64).powi(2) * if s.focus.contains(&b) { 6.0 } else { 1.0 } * (1.5 - w.diplomacy.score(c, b) / 100.0) }).collect();
        let Some(b) = rng.weighted(&ws) else { continue };
        let top: Vec<f64> = people[b].iter().map(|p| w.person(*p).influence.powi(2)).collect();
        let Some(p) = rng.weighted(&top).map(|i| people[b][i]) else { continue };
        let quality = clamp01(w.country(c).services.intel[b] as f64 * 0.7 + 0.3 * f);
        if quality < 0.45 && rng.chance(0.5 - quality * 0.6) {
            let (k, q) = (secret_keys().nth(rng.below(8)).unwrap_or("affair"), rng.range(0.35, 0.6));
            finding(w, c, E::Person(p), "finding.people.rumor", args! {"who" => E::Person(p), "secret" => format!("#secret.{k}")}, q, false);
        } else if !dig(w, c, p, &mut rng) { learn(w, c, p, 0.12); }
    }
    let agents: Vec<usize> = (0..w.ties.list.len()).filter(|i| { let t = &w.ties.list[*i]; t.kind == TieKind::Agent && t.hidden && matches!((t.from, t.to), (E::Person(p), E::Country(x)) if w.person(p).country != x && w.person(p).active() && !t.known_to.contains(&w.person(p).country)) }).collect();
    for i in agents {
        let (E::Person(p), E::Country(x)) = (w.ties.list[i].from, w.ties.list[i].to) else { continue };
        let c = w.person(p).country;
        let s = &w.country(c).services;
        let watched = s.watched.iter().any(|y| y.0 == p);
        let trail = 0.012 * s.counter * (1.2 - w.person(p).traits.cunning) + if watched { 0.2 * s.counter } else { 0.0 };
        if ctx.rng("people.spyhunt", p.0 as u64).chance(trail) {
            reveal(w, c, i, 0.9);
            secret_event(w, c, "people.spy_found", 45.0 + 20.0 * w.person(p).influence, args! {"who" => E::Person(p), "country" => E::Country(x)}, &[E::Person(p), E::Country(x)]);
        }
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Estimate { pub value: f64, pub low: f64, pub high: f64, pub confidence: f64 }

fn truth(w: &World, c: CountryId, metric: &str) -> Option<(f64, f64, f64)> {
    let co = w.country(c);
    let m = &co.military;
    let part = |x: f64, prior: f64| Some((x, prior, 1.0));
    let sized = |x: f64| Some((x, x, x.abs().max(1.0)));
    match metric {
        "nuke_reliability" => if m.nukes == 0 { part(0.0, 0.0) } else { part(m.nuke_reliability, 0.85) },
        "nukes" => sized(m.nukes as f64),
        "military" => sized(m.strength()),
        "personnel" => sized(m.personnel),
        "equipment" => sized(m.equipment), "readiness" => part(m.readiness, 0.5), "morale" => part(m.morale, 0.6), "supplies" => part(m.supplies, 0.6), "training" => part(m.training, 0.5),
        "stability" => part(co.politics.stability, 0.6), "approval" => part(co.politics.approval, 0.5), "coup_risk" => part(w.late().country(c).politics.coup_risk.max(co.services.pressure.conspiracy), 0.05), "legitimacy" => part(co.politics.legitimacy, 0.6),
        "gdp" => sized(co.econ.m.gdp), "reserves" => sized(co.econ.m.reserves), "debt" => sized(co.econ.m.debt),
        "counter" => part(co.services.counter, 0.4), "cyber" => part(co.services.cyber, 0.3), "foreign" => part(co.services.foreign, 0.4),
        _ => None,
    }
}
fn swing(conf: f64, guessed: bool) -> f64 { (1.0 - conf) * 0.45 * if guessed { (2.0 * conf).min(1.0) } else { 1.0 } }
pub fn doubt(conf: f64, scale: f64, spread: f64) -> f64 { ((swing(conf, spread > 0.0) * scale).powi(2) / 3.0 + ((1.0 - conf) * spread).powi(2)).sqrt() }
pub fn blurred(w: &World, viewer: CountryId, subject: CountryId, metric: &str, [x, prior, scale]: [f64; 3], conf: f64) -> Estimate {
    if viewer == subject { return Estimate { value: x, low: x, high: x, confidence: 1.0 }; }
    let mut rng = Rng::derive(w.seed, (w.date.0 / 3) as u64, metric, (viewer.0 as u64) << 16 | subject.0 as u64);
    let noise = rng.range(-1.0, 1.0) * swing(conf, scale == 1.0 && prior != x) * scale;
    let value = prior * (1.0 - conf) + x * conf + noise;
    let spread = (1.0 - conf) * 0.5 * scale;
    Estimate { value, low: value - spread, high: value + spread, confidence: conf }
}
pub fn estimate(w: &World, viewer: CountryId, subject: CountryId, metric: &str) -> Option<Estimate> {
    let (x, prior, scale) = truth(w, subject, metric)?;
    let s = &w.country(viewer).services;
    let public = matches!(metric, "gdp" | "approval" | "stability" | "debt" | "reserves");
    let conf = clamp01(s.intel.get(subject.i()).copied().unwrap_or(0.0) as f64 * if public { 0.5 } else { 1.0 } + if public { 0.5 } else { 0.0 }).min(0.97);
    let seen = blurred(w, viewer, subject, metric, [x, prior, scale], conf);
    if viewer == subject { return Some(seen); }
    let (mut value, mut spread) = (seen.value, (1.0 - conf) * 0.5 * scale);
    for f in s.findings.iter().filter(|f| f.key == "finding.people.metric" && f.about == E::Country(subject) && f.args.get("id").and_then(Value::as_str) == Some(metric)) {
        let level = f.args.get("value").and_then(Value::as_f64).unwrap_or(0.5);
        let claimed = if scale == 1.0 { level } else { x.abs().max(1.0) * (0.3 + 1.7 * level) };
        let k = f.confidence * 0.5f64.powf(w.date.months_since(f.date) as f64 / 12.0) * (1.0 - 0.85 * conf);
        value += (claimed - value) * k;
        spread += 0.05 * scale;
    }
    let (lo, hi) = if scale == 1.0 && !matches!(metric, "nukes" | "military" | "equipment" | "personnel" | "gdp" | "reserves" | "debt") { (0.0, 1.0) } else { (0.0, f64::MAX) };
    let value = value.clamp(lo, hi);
    Some(Estimate { value, low: (value - spread).max(lo), high: (value + spread).min(hi), confidence: conf })
}
