use crate::rules::{IntelRules, Rules, rules};
use crate::{attitude::*, make::*, ops::*};
use ni_core::prelude::*;
use rayon::prelude::*;
use EntityRef as E;

pub fn finding(w: &mut World, c: CountryId, about: E, key: &str, args: Args, confidence: f64, truth: bool, rs: &'static Rules) {
    let rule = &rs.intel;
    let date = w.date;
    let f = &mut w.country_mut(c).services.findings;
    if let Some(x) = f.iter_mut().find(|x| x.about == about && x.key == key && x.args == args) { x.date = date; x.confidence = x.confidence.max(confidence); return; }
    f.push(Finding { date, about, key: key.into(), args, confidence: clamp01(confidence), truth });
    if f.len() > rule.findings { let i = (0..f.len()).min_by(|a, b| (f[*a].confidence - date.months_since(f[*a].date) as f64 * rule.finding_age).total_cmp(&(f[*b].confidence - date.months_since(f[*b].date) as f64 * rule.finding_age))).unwrap_or(0); f.remove(i); }
}

pub fn learn(w: &mut World, a: CountryId, p: PersonId, amount: f64, rs: &'static Rules) {
    let rule = &rs.intel;
    let d = w.country_mut(a).services.dossiers.entry(p).or_insert(0.0);
    *d = (*d + amount as f32).min(1.0);
    let guess = w.ties.indices_of(E::Person(p)).iter().map(|i| *i as usize).find(|i| { let t = &w.ties.list[*i]; t.hidden && t.to != E::Country(a) && t.known_to.contains(&a) && !sure_of(w, a, p, t) });
    if let Some(i) = guess.or_else(|| strongest(w, a, p)) { reveal(w, a, i, rule.sure[0], rs); }
}
pub fn strongest(w: &World, a: CountryId, p: PersonId) -> Option<usize> { w.ties.indices_of(E::Person(p)).iter().map(|i| *i as usize).filter(|i| { let t = &w.ties.list[*i]; t.hidden && !t.known_to.contains(&a) }).max_by(|x, y| w.ties.list[*x].strength.abs().total_cmp(&w.ties.list[*y].strength.abs())) }
pub fn sure_of(w: &World, a: CountryId, p: PersonId, t: &Tie) -> bool {
    let (to, kind) = (json!(t.to), json!(format!("#tie.{}", tie_id(t.kind))));
    w.country(a).services.findings.iter().any(|f| f.about == E::Person(p) && f.key == "finding.people.tie" && f.args.get("other") == Some(&to) && f.args.get("kind") == Some(&kind))
}
fn reveal(w: &mut World, a: CountryId, i: usize, conf: f64, rs: &'static Rules) {
    if !w.ties.list[i].known_to.contains(&a) { w.ties.list[i].known_to.push(a); }
    let t = &w.ties.list[i];
    let (from, to, k) = (t.from, t.to, tie_id(t.kind));
    finding(w, a, from, "finding.people.tie", args! {"who" => from, "other" => to, "kind" => format!("#tie.{k}")}, conf, true, rs);
}
pub fn firm(w: &World, a: CountryId, p: PersonId, key: &str) -> bool {
    let (who, word) = (E::Person(p), format!("#secret.{key}"));
    w.country(a).services.findings.iter().any(|f| f.about == who && f.key == "finding.people.secret" && f.args.get("secret").and_then(Value::as_str) == Some(&word))
}
fn lead(w: &World, a: CountryId, p: PersonId) -> Option<usize> {
    let s = &w.person(p).secrets;
    (0..s.len()).filter(|i| !s[*i].public && !s[*i].fake && s[*i].known_by.contains(&E::Country(a)) && !firm(w, a, p, &s[*i].key)).max_by(|x, y| s[*x].severity.total_cmp(&s[*y].severity).then(y.cmp(x)))
}
pub fn pick(w: &World, a: CountryId, p: PersonId, rng: &mut Rng, rs: &'static Rules) -> Option<usize> {
    let rule = &rs.intel;
    let me = E::Country(a);
    let ws: Vec<f64> = w.person(p).secrets.iter().map(|s| if s.known_by.contains(&me) || s.public { 0.0 } else { rule.dig_pull + s.severity }).collect();
    let talk = w.person(p).secrets.iter().enumerate().filter(|(i, _)| ws[*i] > 0.0).map(|(i, s)| (i, crate::vitals::loose(w, rs, p, s))).filter(|x| x.1 > 0.0).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
    talk.map(|x| x.0).or_else(|| rng.weighted(&ws))
}
pub fn dig(w: &mut World, a: CountryId, p: PersonId, rng: &mut Rng, rs: &'static Rules) -> bool {
    let rule = &rs.intel;
    let me = E::Country(a);
    let Some(i) = lead(w, a, p).or_else(|| pick(w, a, p, rng, rs)) else { return false };
    let s = &mut w.person_mut(p).secrets[i];
    if !s.known_by.contains(&me) { s.known_by.push(me); }
    let (key, sev) = (s.key.clone(), s.severity);
    finding(w, a, E::Person(p), "finding.people.secret", args! {"who" => E::Person(p), "secret" => format!("#secret.{key}"), "severity" => (sev * 100.0).round()}, rule.sure[1], true, rs);
    true
}
pub fn tell(w: &mut World, a: CountryId, x: PersonId, rs: &'static Rules) -> usize {
    let rule = &rs.intel;
    let mut n = 0;
    let me = E::Person(x);
    let mine: Vec<usize> = w.ties.indices_of(me).iter().map(|i| *i as usize).filter(|i| { let t = &w.ties.list[*i]; t.hidden && !t.known_to.contains(&a) && t.to != E::Country(a) }).take(rule.told).collect();
    for i in mine { reveal(w, a, i, rule.sure[2], rs); n += 1; }
    let c = w.person(x).country;
    let others: Vec<(PersonId, usize)> = w.people.iter().filter(|p| p.country == c).flat_map(|p| p.secrets.iter().enumerate().filter(|(_, s)| s.known_by.contains(&me) && !s.known_by.contains(&E::Country(a)) && !s.public).map(move |(i, _)| (p.id, i))).take(rule.told).collect();
    for (p, i) in others {
        let s = &mut w.person_mut(p).secrets[i];
        s.known_by.push(E::Country(a));
        let (key, sev) = (s.key.clone(), s.severity);
        finding(w, a, E::Person(p), "finding.people.secret", args! {"who" => E::Person(p), "secret" => format!("#secret.{key}"), "severity" => (sev * 100.0).round()}, rule.sure[3], true, rs);
        n += 1;
    }
    let plot = w.country(c).services.pressure.conspirators.clone();
    if plot.contains(&x) { for q in plot { finding(w, a, E::Person(q), "finding.people.conspirator", args! {"who" => E::Person(q), "country" => E::Country(c)}, rule.sure[4], true, rs); n += 1; } }
    n
}

pub fn leads(w: &World, p: PersonId) -> bool {
    let x = w.person(p);
    let q = &w.country(x.country).politics;
    q.leader() == p || matches!(x.office, Some(Office::HeadOfState | Office::HeadOfGovernment)) || [Office::HeadOfState, Office::HeadOfGovernment].iter().any(|o| q.holder(*o) == Some(p))
}
pub fn spies(w: &World, c: CountryId) -> impl Iterator<Item = (PersonId, &Finding)> { w.country(c).services.findings.iter().filter(|f| f.key == "finding.people.tie" && f.args.get("kind").is_some_and(|k| k == "#tie.agent")).filter_map(|f| if let E::Person(p) = f.about { Some((p, f)) } else { None }) }
pub fn risen(w: &mut World, rule: &IntelRules) {
    let up: Vec<(usize, PersonId, CountryId)> = w.ties.list.iter().enumerate().filter_map(|(i, t)| match (t.kind, t.from, t.to) { (TieKind::Agent, E::Person(p), E::Country(x)) if w.person(p).country != x && w.person(p).active() && leads(w, p) => Some((i, p, x)), _ => None }).collect();
    for (i, p, x) in up {
        let at = E::Country(w.person(p).country);
        let t = &mut w.ties.list[i];
        t.kind = TieKind::Leverage;
        let (strength, year, known) = (t.strength, t.since.year(), t.known_to.iter().map(|c| E::Country(*c)).collect());
        w.person_mut(p).secrets.push(Secret { key: "foreign_contacts".into(), args: args! {"year" => year}, severity: strength, known_by: known, public: false, fake: false });
        secret_event(w, x, "people.agent_risen", rule.loud_spy[0] + rule.loud_spy[1] * w.person(p).influence, args! {"who" => E::Person(p), "country" => at}, &[E::Person(p), at]);
    }
}

pub fn trail(rule: &IntelRules, counter: f64, craft: f64) -> f64 { rule.trail[0] * counter * (rule.trail[1] - craft) }
fn hunt_thieves(w: &mut World, ctx: &Ctx, rule: &IntelRules) {
    let nets: Vec<(CountryId, CountryId, usize)> = w.countries.iter().flat_map(|c| c.tech.spying.iter().filter_map(|h| Some((c.id, h.from, h.op?.0 as usize)))).filter(|x| !w.ops[x.2].detected_by.contains(&x.1)).collect();
    for (thief, victim, op) in nets {
        let odds = trail(rule, w.country(victim).services.counter, w.country(thief).services.foreign);
        if ctx.rng("people.thiefhunt", op as u64).chance(odds) { uncover(w, ctx, op, victim); }
    }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.intel;
    crate::files::share::month(w, ctx);
    crate::files::proof::month(w, ctx.data);
    hunt_thieves(w, ctx, rule);
    let people = by_country(w);
    let upd: Vec<([f64; 3], f64, Vec<f32>, f64)> = (0..w.countries.len()).into_par_iter().map(|i| {
        let c = CountryId(i as u16);
        let s = &w.country(c).services;
        let own = E::Country(c);
        let (sum, n) = people[i].iter().filter(|p| w.person(**p).roles[0] == Role::Spy).fold((0.0, 0.0), |(a, n), p| (a + w.person(*p).opinion_of(own), n + 1.0));
        let intel = w.slots().map(|b| {
            if b == c { return 1.0; }
            let cur = s.intel.get(b.i()).copied().unwrap_or(0.0) as f64;
            let shared = w.diplomacy.treaty(c, b, TreatyKind::IntelSharing);
            let t = clamp01(s.foreign * closeness(w, c, b, rs) * crate::station::eyes(w, ctx.data, c, b) * if s.focus.contains(&b) { rule.focus[0] } else if s.focus.is_empty() { 1.0 } else { rule.focus[1] } - rule.known[0] * w.country(b).services.counter + rule.known[1] + if shared { rule.known[2] } else { 0.0 });
            (cur + (t - cur) * rule.known_speed) as f32
        }).collect();
        (service_target(w, ctx.data, c), if n > 0.0 { rule.loyal[0] + rule.loyal[1] * sum / n } else { rule.loyal[2] }, intel, crate::crew::gain(w, ctx.data, c))
    }).collect();
    let now = w.date;
    for (co, (t, loyal, intel, crews)) in w.countries.iter_mut().zip(upd) {
        let s = &mut co.services;
        s.foreign += (t[0] - s.foreign) * rule.level_speed;
        s.counter += (t[1] - s.counter) * rule.level_speed;
        s.cyber += (t[2] - s.cyber) * rule.level_speed;
        s.loyalty += (loyal - s.loyalty) * rule.loyal_speed;
        s.intel = intel;
        s.points_gain = rule.points[0] + rule.points[1] * (s.foreign + s.counter) + crews;
        s.points = (s.points + s.points_gain * (rule.points_loyal[0] + rule.points_loyal[1] * s.loyalty)).min(s.points_gain * rule.points_months);
        s.watched.retain(|x| x.1 >= now);
        s.dossiers.retain(|_, v| { *v *= rule.dossier_keep as f32; *v > rule.dossier_least as f32 });
        s.findings.retain(|f| now.months_since(f.date) < rule.finding_months);
    }
    for c in w.country_ids() {
        for (p, _) in w.country(c).services.watched.clone() {
            learn(w, c, p, rule.watch_learn, rs);
            let mut rng = ctx.rng("people.watch", (c.0 as u64) << 32 | p.0 as u64);
            if rng.chance(rule.watch_dig[0] + rule.watch_dig[1] * w.country(c).services.counter) { dig(w, c, p, &mut rng, rs); }
            crate::files::note(w, ctx.data, c, p, None);
        }
    }
    for c in w.country_ids() {
        let f = w.country(c).services.foreign;
        if !w.country(c).full() || f < rule.spy_from { continue; }
        let mut rng = ctx.rng("people.recon", c.0 as u64);
        if !rng.chance(f * rule.spy_chance) { continue; }
        let s = &w.country(c).services;
        let ws: Vec<f64> = w.slots().map(|b| if b == c || people[b.i()].is_empty() { 0.0 } else { (s.intel[b.i()] as f64).powi(rule.spy_power) * if s.focus.contains(&b) { rule.spy_focus } else { 1.0 } * (rule.spy_foe - w.diplomacy.score(c, b) / 100.0) }).collect();
        let Some(b) = rng.weighted(&ws) else { continue };
        let top: Vec<f64> = people[b].iter().map(|p| w.person(*p).influence.powi(rule.spy_influence)).collect();
        let Some(p) = rng.weighted(&top).map(|i| people[b][i]) else { continue };
        let quality = clamp01(w.country(c).services.intel[b] as f64 * rule.spy_quality[0] + rule.spy_quality[1] * f);
        if quality < rule.false_from && rng.chance(rule.false_chance[0] - quality * rule.false_chance[1]) {
            let (k, q) = (secret_keys().nth(rng.below(rule.false_kinds)).unwrap_or("affair"), rng.range(rule.false_sure[0], rule.false_sure[1]));
            finding(w, c, E::Person(p), "finding.people.rumor", args! {"who" => E::Person(p), "secret" => format!("#secret.{k}")}, q, false, rs);
        } else if !dig(w, c, p, &mut rng, rs) { learn(w, c, p, rule.spy_learn, rs); }
        crate::files::note(w, ctx.data, c, p, None);
    }
    risen(w, rule);
    let agents: Vec<usize> = (0..w.ties.list.len()).filter(|i| { let t = &w.ties.list[*i]; t.kind == TieKind::Agent && t.hidden && matches!((t.from, t.to), (E::Person(p), E::Country(x)) if w.person(p).country != x && w.person(p).active() && !t.known_to.contains(&w.person(p).country)) }).collect();
    for i in agents {
        let (E::Person(p), E::Country(x)) = (w.ties.list[i].from, w.ties.list[i].to) else { continue };
        let c = w.person(p).country;
        let s = &w.country(c).services;
        let watched = s.watched.iter().any(|y| y.0 == p);
        let trail = trail(rule, s.counter, w.person(p).traits.cunning) + if watched { rule.trail[2] * s.counter } else { 0.0 };
        if ctx.rng("people.spyhunt", p.0 as u64).chance(trail) {
            reveal(w, c, i, rule.sure[0], rs);
            crate::files::note(w, ctx.data, c, p, None);
            secret_event(w, c, "people.spy_found", rule.loud_spy[0] + rule.loud_spy[1] * w.person(p).influence, args! {"who" => E::Person(p), "country" => E::Country(x)}, &[E::Person(p), E::Country(x)]);
        }
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Estimate { pub value: f64, pub low: f64, pub high: f64, pub confidence: f64 }

fn truth(w: &World, c: CountryId, metric: &str, rs: &'static Rules) -> Option<(f64, f64, f64)> {
    let rule = &rs.intel;
    let co = w.country(c);
    let m = &co.military;
    let part = |x: f64, prior: f64| Some((x, prior, 1.0));
    let sized = |x: f64| Some((x, x, x.abs().max(1.0)));
    match metric {
        "nuke_reliability" => if m.nukes == 0 { part(0.0, 0.0) } else { part(m.nuke_reliability, rule.prior[0]) },
        "nukes" => sized(m.nukes as f64),
        "military" => sized(m.strength()),
        "personnel" => sized(m.personnel),
        "equipment" => sized(m.equipment), "readiness" => part(m.readiness, rule.prior[1]), "morale" => part(m.morale, rule.prior[2]), "supplies" => part(m.supplies, rule.prior[3]), "training" => part(m.training, rule.prior[4]),
        "stability" => part(co.politics.stability, rule.prior[5]), "approval" => part(co.politics.approval, rule.prior[6]), "coup_risk" => part(w.late().country(c).politics.coup_risk.max(co.services.pressure.conspiracy), rule.prior[7]), "legitimacy" => part(co.politics.legitimacy, rule.prior[8]),
        "gdp" => sized(co.econ.m.gdp), "reserves" => sized(co.econ.m.reserves), "debt" => sized(co.econ.m.debt),
        "counter" => part(co.services.counter, rule.prior[9]), "cyber" => part(co.services.cyber, rule.prior[10]), "foreign" => part(co.services.foreign, rule.prior[11]),
        "exhaustion" => w.wars.iter().filter(|x| x.until.is_none()).filter_map(|x| { let s = if x.attackers.contains(&c) { 0 } else if x.defenders.contains(&c) { 1 } else { return None }; Some((x.exhaustion[s], x.exhaustion[1 - s])) }).max_by(|a, b| a.0.total_cmp(&b.0)).and_then(|x| part(x.0, x.1)),
        _ => None,
    }
}
fn swing(conf: f64, guessed: bool, rs: &Rules) -> f64 { (1.0 - conf) * rs.intel.noise * if guessed { (rs.intel.blur * conf).min(1.0) } else { 1.0 } }
pub fn doubt(conf: f64, scale: f64, spread: f64, rs: &Rules) -> f64 { ((swing(conf, spread > 0.0, rs) * scale).powi(2) / 3.0 + ((1.0 - conf) * spread).powi(2)).sqrt() }
pub fn blurred(w: &World, viewer: CountryId, subject: CountryId, metric: &str, [x, prior, scale]: [f64; 3], conf: f64, rs: &Rules) -> Estimate {
    if viewer == subject { return Estimate { value: x, low: x, high: x, confidence: 1.0 }; }
    let rule = &rs.intel;
    let mut rng = Rng::derive(w.seed, (w.date.0 / rule.estimate_months) as u64, metric, (viewer.0 as u64) << 16 | subject.0 as u64);
    let noise = rng.range(-1.0, 1.0) * swing(conf, scale == 1.0 && prior != x, rs) * scale;
    let value = prior * (1.0 - conf) + x * conf + noise;
    let spread = (1.0 - conf) * rule.spread * scale;
    Estimate { value, low: value - spread, high: value + spread, confidence: conf }
}
pub fn estimate(w: &World, viewer: CountryId, subject: CountryId, metric: &str, rs: &'static Rules) -> Option<Estimate> {
    let rule = &rs.intel;
    let (x, prior, scale) = truth(w, subject, metric, rs)?;
    let s = &w.country(viewer).services;
    let public = matches!(metric, "gdp" | "approval" | "stability" | "debt" | "reserves");
    let conf = clamp01(s.intel.get(subject.i()).copied().unwrap_or(0.0) as f64 * if public { rule.public[0] } else { 1.0 } + if public { rule.public[1] } else { 0.0 }).min(rule.sure_most);
    let seen = blurred(w, viewer, subject, metric, [x, prior, scale], conf, rs);
    if viewer == subject { return Some(seen); }
    let (mut value, mut spread) = (seen.value, (1.0 - conf) * rule.spread * scale);
    for f in s.findings.iter().filter(|f| f.key == "finding.people.metric" && f.about == E::Country(subject) && f.args.get("id").and_then(Value::as_str) == Some(metric)) {
        let level = f.args.get("value").and_then(Value::as_f64).unwrap_or(rule.claim_none);
        let claimed = if scale == 1.0 { level } else { x.abs().max(1.0) * (rule.claim[0] + rule.claim[1] * level) };
        let k = f.confidence * 0.5f64.powf(w.date.months_since(f.date) as f64 / rule.lie_half) * (1.0 - rule.lie_known * conf);
        value += (claimed - value) * k;
        spread += rule.lie_spread * scale;
    }
    let (lo, hi) = if scale == 1.0 && !matches!(metric, "nukes" | "military" | "equipment" | "personnel" | "gdp" | "reserves" | "debt") { (0.0, 1.0) } else { (0.0, f64::MAX) };
    let value = value.clamp(lo, hi);
    Some(Estimate { value, low: (value - spread).max(lo), high: (value + spread).min(hi), confidence: conf })
}
