use crate::{crisis, government, parliament, support};
use ni_core::prelude::*;

pub const PILLARS: [&str; 4] = ["army", "services", "elites", "fourth"];
pub fn pillar_key(p: &Politics, i: usize) -> String { format!("pillar.{}", if i == 3 { if p.fourth == "clergy" { "clergy" } else { "apparatus" } } else { PILLARS[i] }) }
pub fn parse_pillar(s: &str) -> Option<usize> { match s { "clergy" | "apparatus" => Some(3), _ => PILLARS.iter().position(|x| *x == s) } }

fn blend(c: &mut Country, metric: &str, current: f64, parts: &[(&str, f64)], pace: f64) -> f64 {
    let a = &mut c.politics.anchors;
    let key = |k: &str| format!("{metric}/{k}");
    if !a.contains_key(&key("base")) {
        a.insert(key("base"), current - parts.iter().map(|p| p.1).sum::<f64>());
        for (k, v) in parts { a.insert(key(k), *v); }
        a.insert(key("last"), current);
        c.why.struck(metric);
        return current;
    }
    for (k, v) in parts { if !a.contains_key(&key(k)) { a.insert(key(k), *v); *a.get_mut(&key("base")).expect("checked above") -= v; } }
    let shock = a.get(&key("shock")).copied().unwrap_or(0.0) + current - a[&key("last")];
    let struck = current - a[&key("last")];
    let mut value = a[&key("base")] + shock * 0.965;
    let mut before = a[&key("base")] + a.get(&key("shock")).copied().unwrap_or(0.0);
    a.insert(key("shock"), shock * 0.965);
    let mut why = vec![("why.time", -shock * 0.035)];
    for (k, v) in parts {
        let old = a.get(&key(k)).copied().unwrap_or(0.0);
        let new = old + (v - old) * pace;
        a.insert(key(k), new);
        value += new;
        before += old;
        why.push((k, new - old));
    }
    let free = value;
    let value = free.clamp(0.0, 1.0);
    let held = (value - free) - (a[&key("last")] - before);
    a.insert(key("last"), value);
    if metric == "stability" {
        let known = c.why.struck(metric);
        c.why.add(metric, "why.stability.shock", None, struck - known);
        for (k, v) in &why { c.why.add(metric, k, None, *v); }
        c.why.add(metric, "why.bound", None, held);
    }
    for (k, v) in why { c.explain.add(metric, k, v, None); }
    value
}
fn rebase(p: &mut Politics, prefix: &str) { p.anchors.retain(|k, _| !k.starts_with(prefix)); }

fn average(c: &Country, f: impl Fn(&Region, &Group) -> f64) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for r in &c.regions { for g in &r.groups { s += f(r, g) * g.size; n += g.size; } }
    s / f64::max(n, 1e-9)
}

fn habit(c: &mut Country, k: &str, now: f64) -> f64 {
    let old = *c.politics.anchors.entry(format!("habit/{k}")).or_insert(now);
    c.politics.anchors.insert(format!("habit/{k}"), old + (now - old) / 48.0);
    now - old
}

pub fn pillars(w: &mut World, ctx: &Ctx, c: CountryId) {
    let d = ctx.data;
    let home = EntityRef::Country(c);
    let chief = |o: Office| government::valid(w, c, w.country(c).politics.holder(o)).map_or(0.0, |p| w.person(p).opinion_of(home));
    let (army, spy) = (chief(Office::ArmyChief), chief(Office::IntelligenceChief));
    let war = w.wars.iter().find(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c))).map_or(0.0, |x| { let side = usize::from(!x.attackers.contains(&c)); -0.25 * x.exhaustion[side].min(1.0) + 0.0008 * if side == 0 { x.score } else { -x.score } });
    let mut circle = [(0.0, 0.0); 2];
    for p in w.people.iter().filter(|p| p.country == c && p.active()) {
        let k = if p.roles.iter().any(|r| matches!(r, Role::Owner | Role::Ceo | Role::Banker)) { 0 } else if p.roles.contains(&Role::Cleric) { 1 } else { continue };
        circle[k].0 += p.opinion_of(home) * p.influence; circle[k].1 += p.influence;
    }
    let circle = circle.map(|(a, b)| if b > 0.0 { a / b } else { 0.0 });
    let flight = w.country(c).services.pressure.capital_flight;
    let rebels = w.conflict.of(c).filter(|m| m.against() == c && m.phase.armed()).map(|m| 1.2 * m.held + 0.12 * (1.0 + m.toll() / 500.0).ln()).sum::<f64>().min(1.5);
    let co = w.country_mut(c);
    let v = |k: &str| co.policy(d.policy(k));
    let ratio = |k: &str| (v(k).max(1e-4)).ln();
    let clergy = co.politics.fourth == "clergy";
    let (mil, intel) = (ratio("spend_military"), ratio("spend_intelligence"));
    let powers = v("surveillance") * 0.5 + v("police_powers") * 0.5;
    let burden = v("corporate_tax") * 1.6 + v("capital_gains_tax") * 0.5 + v("wealth_tax") * 12.0 + v("windfall_tax") * 0.8 + v("bank_levy") * 5.0;
    let control = v("audit_large") * 0.5 + v("business_regulation") * 0.4 + v("antitrust") * 0.15 + v("labor_protection") * 0.15 - v("foreign_ownership") * 0.1;
    let pay = ratio("public_wages");
    let staff = ratio("spend_administration") * 0.5;
    let faith = v("religion_state") * 0.8 - v("abortion_access") * 0.35 - v("same_sex_rights") * 0.35 - v("cannabis_legal") * 0.08 + v("subsidy_farming");
    let control4 = v("party_restrictions") * 0.4 - v("anticorruption") * 0.45 - v("election_fairness") * 0.25;
    let honest = v("anticorruption");
    let conscription = v("conscription");
    let growth = co.econ.m.growth;
    let disorder = co.regions.iter().map(|r| (r.unrest + 0.5 * r.damage) * r.pop.total()).sum::<f64>() / co.population().max(1e-9);
    let (h_mil, h_int, h_pow) = (habit(co, "military", mil), habit(co, "intelligence", intel), habit(co, "powers", powers));
    let (h_bur, h_con, h_pay, h_staff) = (habit(co, "burden", burden), habit(co, "control", control), habit(co, "pay", pay), habit(co, "staff", staff));
    let (h_faith, h_party, h_honest, h_draft) = (habit(co, "faith", faith), habit(co, "party", control4), habit(co, "honest", honest), habit(co, "draft", conscription));
    let h_rebels = habit(co, "rebels", rebels);
    let p = &co.politics;
    let calm = if p.regime.democratic() { 0.45 + 0.35 * (1.0 - p.legitimacy) } else { 1.0 };
    let (leg, app) = (p.legitimacy, p.approval);
    let favor = |i: usize| p.anchors.get(&format!("favor/{i}")).copied().unwrap_or(0.0);
    let sets: [Vec<(&str, f64)>; 4] = [
        vec![("why.pillar.military_budget", 0.55 * calm * h_mil.clamp(-1.2, 0.6)), ("why.pillar.pay", 0.25 * calm * h_pay), ("why.pillar.legitimacy", 0.3 * leg), ("why.pillar.war", war), ("why.pillar.chief", 0.18 * army), ("why.pillar.favor", favor(0)), ("why.pillar.draft", 0.08 * h_draft), ("why.pillar.disorder", -0.3 * disorder), ("why.pillar.rebels", -0.3 * h_rebels)],
        vec![("why.pillar.intelligence_budget", 0.35 * calm * h_int.clamp(-1.2, 0.7)), ("why.pillar.powers", 0.5 * calm * h_pow), ("why.pillar.pay", 0.25 * calm * h_pay), ("why.pillar.legitimacy", 0.2 * leg), ("why.pillar.chief", 0.18 * spy), ("why.pillar.favor", favor(1)), ("why.pillar.audits", -0.1 * h_honest)],
        vec![("why.pillar.taxes", -0.9 * h_bur), ("why.pillar.control", -0.8 * h_con), ("why.pillar.growth", 2.0 * growth.clamp(-0.08, 0.08)), ("why.pillar.circle", 0.25 * circle[0]), ("why.pillar.flight", -0.15 * flight), ("why.pillar.favor", favor(2)), ("why.pillar.audits", -0.12 * h_honest)],
        if clergy { vec![("why.pillar.faith", 0.9 * h_faith), ("why.pillar.legitimacy", 0.15 * leg), ("why.pillar.circle", 0.25 * circle[1]), ("why.pillar.favor", favor(3))] }
        else { vec![("why.pillar.pay", 0.45 * h_pay), ("why.pillar.offices", 0.4 * h_staff), ("why.pillar.party_rules", 0.7 * h_party), ("why.pillar.approval", 0.25 * app), ("why.pillar.favor", favor(3))] },
    ];
    let mut force = [1.0f64; 4];
    for d in &ctx.data.book.institutions { if let (Some(k), Some(i)) = (d.pillar, co.institutions.list.get(&d.id)) { if d.weight > 0.0 { force[k] *= 1.0 - 0.6 * (1.0 - i.now.presence()).clamp(0.0, 1.0) * d.weight.min(1.0); } } }
    for (i, parts) in sets.iter().enumerate() {
        let now = co.politics.pillars[i];
        co.politics.pillars[i] = blend(co, &format!("pillar.{}", PILLARS[i]), now, parts, 0.16);
        let k = format!("favor/{i}");
        if let Some(x) = co.politics.anchors.get_mut(&k) { *x *= 0.96; if x.abs() < 0.004 { co.politics.anchors.remove(&k); } }
        let full = *co.politics.anchors.entry(format!("power/{i}")).or_insert(co.politics.pillar_power[i]) * force[i];
        let x = &mut co.politics.pillar_power[i];
        *x += (full - *x) * 0.03;
    }
}

pub fn legitimacy(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let need = need_for_emergency(w, c);
    let co = w.country_mut(c);
    let v = |k: &str| co.policy(ctx.data.policy(k));
    let p = &co.politics;
    let scandal = co.services.pressure.scandal;
    let emergency = p.emergency.is_some_and(|e| e >= date);
    let parts: Vec<(&str, f64)> = if p.regime.democratic() {
        vec![("why.legitimacy.approval", 0.35 * p.approval), ("why.legitimacy.elections", 0.3 * v("election_fairness")), ("why.legitimacy.courts", 0.14 * v("judicial_independence") + 0.1 * v("press_freedom")), ("why.legitimacy.trust", 0.3 * co.society.trust), ("why.legitimacy.scandal", -0.14 * scandal), ("why.legitimacy.caretaker", if p.forming.is_some() { -0.05 } else { 0.0 }), ("why.legitimacy.emergency", if emergency { -0.08 * (1.0 - need) } else { 0.0 })]
    } else {
        vec![("why.legitimacy.approval", 0.35 * p.approval), ("why.legitimacy.results", 1.6 * co.econ.m.growth.clamp(-0.1, 0.1) - 0.5 * (co.econ.m.inflation - 0.05).clamp(0.0, 0.4)), ("why.legitimacy.propaganda", 0.12 * v("propaganda") + 0.05 * v("state_media")), ("why.legitimacy.trust", 0.25 * co.society.trust), ("why.legitimacy.scandal", -0.1 * scandal), ("why.legitimacy.fourth", 0.1 * p.pillars[3])]
    };
    let now = p.legitimacy;
    co.politics.legitimacy = blend(co, "legitimacy", now, &parts, 0.14);
}

pub fn war_toll(w: &World, c: CountryId) -> [f64; 2] {
    let head = (w.country(c).population() / 1000.0).max(1e-9);
    let home: f64 = w.conflict.of(c).filter(|m| m.against() == c && m.phase.armed()).map(|m| m.toll()).sum();
    let away: f64 = w.wars.iter().enumerate().filter(|(_, x)| x.until.is_none()).filter_map(|(i, _)| fight(w, i, c)).map(|f| f.hurt * 1000.0 * KILLED * 12.0 / f.months.max(1.0)).sum();
    [home / head, away]
}

pub fn stability(w: &mut World, d: &GameData, c: CountryId) {
    let k = &crate::rules::rules(d).stability;
    let burden: f64 = war_toll(w, c).iter().zip(k.war).map(|(n, k)| k * n.ln_1p()).sum();
    let co = w.country(c);
    let p = &co.politics;
    let unrest = average(co, |r, _| r.unrest);
    let anger = average(co, |_, g| g.radicalism);
    let damage = average(co, |r, _| r.damage);
    let pr = &co.services.pressure;
    let weak = p.regime.needs_majority() && p.forming.is_none() && p.coalition_seats() < government::majority(p);
    let hold: f64 = (0..4).map(|i| p.pillar_power[i] * p.pillars[i]).sum::<f64>() / p.pillar_power.iter().sum::<f64>().max(1e-9);
    let rift = if p.regime.democratic() { p.government.coalition.iter().skip(1).map(|i| (0.2 - p.parties[*i as usize].relation).max(0.0)).fold(0.0, f64::max) } else { 0.0 };
    let (steady, swing, tension) = if p.regime.democratic() { (0.58, 0.14, 0.34) } else { (0.32, 0.22, 0.45) };
    let parts = [
        ("why.stability.legitimacy", steady * p.legitimacy), ("why.stability.approval", swing * p.approval), ("why.stability.unrest", -tension * unrest), ("why.stability.radicalism", -0.35 * anger), ("why.stability.pillars", 0.25 * hold),
        ("why.stability.government", if p.forming.is_some() { -0.08 } else if weak { -0.04 } else { 0.0 } - 0.12 * rift), ("why.stability.strikes", -0.1 * co.society.strikes.clamp(0.0, 1.0) - 0.05 * pr.strike), ("why.stability.damage", -0.4 * damage), ("why.stability.war", -(burden - 0.4 * damage).max(0.0)), ("why.stability.revolt", -0.25 * p.revolt),
    ];
    let co = w.country_mut(c);
    let now = co.politics.stability;
    co.politics.stability = blend(co, "stability", now, &parts, 0.25);
}

#[derive(Clone, Debug)]
pub struct Threat { pub parts: Vec<(&'static str, f64)> }
impl Threat {
    pub fn balance(&self) -> f64 { self.parts.iter().map(|x| x.1).sum() }
    pub fn risk(&self) -> f64 { risk(self.balance()) }
}
fn risk(b: f64) -> f64 { 1.0 / (1.0 + (-(b - 0.22) * 9.0).exp()) }
fn grievance(p: &Politics, i: usize) -> f64 { ((0.55 - p.pillars[i]) / 0.55).max(0.0) * p.pillar_power[i] }
pub fn threat(c: &Country) -> Threat {
    let p = &c.politics;
    let (army, spies) = (grievance(p, 0), grievance(p, 1) * 0.7);
    let helpers = 0.35 * (grievance(p, 2) + grievance(p, 3)) * ((army + spies) * 3.0).min(1.0);
    let pr = &c.services.pressure;
    let free = p.regime.democratic();
    Threat { parts: vec![
        ("why.coup.army", army), ("why.coup.services", spies), ("why.coup.elites", helpers), ("why.coup.conspirators", 0.3 * pr.conspiracy), ("why.coup.foreign", if pr.backer.is_some() { 0.08 } else { 0.0 }),
        ("why.coup.legitimacy", -p.legitimacy * if free { 0.75 } else { 0.42 }), ("why.coup.approval", -0.3 * p.approval), ("why.coup.watch", -0.25 * p.pillars[1] * (0.4 + 0.6 * c.services.counter)),
    ] }
}

pub fn plots(w: &mut World, ctx: &Ctx, c: CountryId) {
    let t = threat(w.country(c));
    let co = w.country_mut(c);
    let old: Vec<f64> = t.parts.iter().map(|(k, v)| co.politics.anchors.insert(format!("risk/{k}"), *v).unwrap_or(*v)).collect();
    let mut b: f64 = old.iter().sum();
    for ((k, v), o) in t.parts.iter().zip(&old) { let r = risk(b); b += v - o; let d = risk(b) - r; co.explain.add("coup_risk", k, d, None); }
    co.politics.coup_risk = t.risk();
    let motive = t.balance();
    let p = &co.politics;
    let (conspiracy, backer) = (co.services.pressure.conspiracy, co.services.pressure.backer);
    let Some(mut plot) = p.plot.clone() else {
        if motive > 0.04 {
            let pillar = if grievance(p, 0) >= grievance(p, 1) { 0 } else { 1 };
            let since = w.date;
            let members = recruits(w, c, pillar);
            w.country_mut(c).politics.plot = Some(Plot { since, strength: 0.05 + 0.3 * conspiracy, exposure: 0.0, pillar, members, foreign: backer });
        }
        return;
    };
    plot.strength = (plot.strength + if motive > 0.0 { 0.03 + motive * 0.28 } else { motive * 0.3 - 0.03 }).max(0.0);
    plot.foreign = plot.foreign.or(backer);
    let was = plot.exposure;
    plot.exposure += p.pillars[1] * (0.12 + 0.5 * co.services.counter) * (0.1 + 0.2 * plot.strength.min(1.0));
    if w.date.months_since(plot.since) % 6 == 5 { plot.members = recruits(w, c, plot.pillar); }
    let k = government::weight(w.country(c));
    if plot.strength <= 0.0 { w.country_mut(c).politics.plot = None; return; }
    if was < 0.45 && plot.exposure >= 0.45 {
        let e = Event::new("politics.plot_rumors", 58.0 * k).country(c).args(args! {"country" => EntityRef::Country(c), "pillar" => format!("#{}", pillar_key(&w.country(c).politics, plot.pillar as usize))}).secret(vec![c]);
        w.emit(e);
    }
    let (strength, exposure) = (plot.strength, plot.exposure);
    w.country_mut(c).politics.plot = Some(plot);
    if exposure >= 1.0 { foil(w, c, "plot_foiled"); } else if strength >= 1.0 && !crisis::hand_over(w, ctx, c) { coup(w, ctx, c); }
}
pub(crate) fn recruits(w: &World, c: CountryId, pillar: u8) -> Vec<PersonId> {
    let home = EntityRef::Country(c);
    let mut v: Vec<PersonId> = w.country(c).services.pressure.conspirators.iter().copied().filter(|p| government::valid(w, c, Some(*p)).is_some()).collect();
    let mut more: Vec<(f64, PersonId)> = w.people.iter().filter(|p| p.country == c && p.active() && p.id != w.country(c).politics.government.leader && p.roles.iter().any(|r| matches!((pillar, r), (0, Role::Officer) | (1, Role::Spy) | (_, Role::Politician)))).filter_map(|p| {
        let s = -p.opinion_of(home) + 0.5 * p.traits.ambition + 0.3 * p.traits.courage - 0.5 * p.traits.loyalty - 0.6 * p.fear;
        (s > 0.25).then_some((s, p.id))
    }).collect();
    more.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, p) in more { if v.len() >= 6 { break; } if !v.contains(&p) { v.push(p); } }
    v
}
pub fn foil(w: &mut World, c: CountryId, key: &str) {
    let Some(plot) = w.country_mut(c).politics.plot.take() else { return };
    let cause = w.cause(Some(c), "cause.plot_foiled", args! {"country" => EntityRef::Country(c)}, false);
    for m in &plot.members {
        w.impact(EntityRef::Person(*m), -0.7, 0.0, cause);
        if m.i() < w.people.len() { w.person_mut(*m).office = None; }
    }
    let k = government::weight(w.country(c));
    let p = &mut w.country_mut(c).politics;
    p.offices.retain(|o| !plot.members.contains(&o.1));
    let i = plot.pillar as usize;
    p.pillar_power[i] *= 0.8;
    *p.anchors.entry(format!("favor/{i}")).or_insert(0.0) += 0.12;
    let key_p = format!("#{}", pillar_key(p, i));
    let mut e = Event::new(&format!("politics.{key}"), 72.0 * k).country(c).cause(cause).args(args! {"country" => EntityRef::Country(c), "pillar" => key_p, "count" => plot.members.len()});
    for m in plot.members.iter().take(4) { e = e.entity(EntityRef::Person(*m)); }
    w.emit(e);
}

fn coup(w: &mut World, ctx: &Ctx, c: CountryId) {
    let co = w.country(c);
    let p = &co.politics;
    let plot = p.plot.clone().unwrap_or_default();
    let side = |i: usize| p.pillar_power[i] * (p.pillars[i] - 0.5) * if i < 2 { 1.6 } else { 0.7 };
    let defenders: f64 = (0..4).map(side).sum::<f64>() + 0.5 * p.legitimacy * if p.regime.democratic() { 1.4 } else { 0.7 } + 0.4 * (p.approval - 0.3);
    let attackers = 0.25 + 0.2 * (plot.members.len() as f64 / 6.0) + if plot.foreign.is_some() { 0.1 } else { 0.0 };
    let fog = ctx.rng("politics.coup", c.0 as u64).range(-0.06, 0.06);
    if attackers + fog <= defenders { foil(w, c, "coup_failed"); let p = &mut w.country_mut(c).politics; p.revolt = (p.revolt + 0.05).min(1.0); return; }
    topple(w, ctx, c);
}
pub fn topple(w: &mut World, ctx: &Ctx, c: CountryId) {
    let co = w.country(c);
    let p = &co.politics;
    let plot = p.plot.clone().unwrap_or_default();
    let lead = plot.pillar as usize;
    let k = government::weight(co);
    let pillar = format!("#{}", pillar_key(p, lead));
    let boss = plot.members.iter().copied().max_by(|a, b| { let f = |x: PersonId| { let x = w.person(x); x.influence + 0.6 * x.traits.ambition }; f(*a).total_cmp(&f(*b)).then(b.cmp(a)) });
    let was = p.regime;
    let palace = matches!(was, Regime::AbsoluteMonarchy | Regime::OneParty | Regime::Theocracy) && lead != 0;
    let now = if palace { was } else if lead == 0 { Regime::Junta } else { Regime::Autocracy };
    let old = government::leader_name(w, c);
    let cause = w.cause(Some(c), "cause.coup", args! {"country" => EntityRef::Country(c), "pillar" => pillar.clone()}, false);
    let mut e = Event::new("politics.coup", 88.0 * k).country(c).cause(cause).args(args! {"country" => EntityRef::Country(c), "leader" => old, "pillar" => pillar});
    if let Some(b) = boss { e = e.entity(EntityRef::Person(b)); }
    w.emit(e);
    if now != was { regime(w, ctx, c, now, "law.title.coup"); }
    seize(w, ctx, c, boss, "coup", lead, cause);
}
pub fn takeover(w: &mut World, ctx: &Ctx, c: CountryId, boss: Option<PersonId>, now: Regime, reason: &str, cause: CauseId) {
    if w.country(c).politics.regime != now { regime(w, ctx, c, now, "law.title.coup"); }
    seize(w, ctx, c, boss, reason, 0, cause);
}
pub(crate) fn regime(w: &mut World, ctx: &Ctx, c: CountryId, now: Regime, title: &str) {
    let mut ops = vec![LawOp::ChangeRegime { regime: now }];
    let mut set = |k: &str, v: f64| ops.push(LawOp::SetPolicy { policy: k.into(), value: v });
    let co = w.country(c);
    let v = |k: &str| co.policy(ctx.data.policy(k));
    if now.democratic() { set("election_fairness", v("election_fairness").max(0.65)); set("party_restrictions", v("party_restrictions").min(0.15)); set("press_freedom", v("press_freedom").max(0.6)); set("assembly_rights", v("assembly_rights").max(0.6)); }
    else { set("election_fairness", v("election_fairness").min(0.2)); set("press_freedom", v("press_freedom") * 0.6); set("assembly_rights", v("assembly_rights") * 0.5); set("executive_power", v("executive_power").max(0.85)); }
    let title = ctx.data.text(&w.settings.lang, title).to_string();
    let exposures = ctx.exposure(w, c, &ops);
    parliament::enact(w, ctx, c, &title, ops, EntityRef::Country(c), exposures, true, 0.0);
}
pub fn seize(w: &mut World, ctx: &Ctx, c: CountryId, boss: Option<PersonId>, reason: &str, lead: usize, cause: CauseId) {
    let date = w.date;
    let who = boss.map(|b| { let x = w.person(b); (x.name(), x.female, x.born, x.party) });
    let p = &mut w.country_mut(c).politics;
    p.plot = None;
    p.revolt *= 0.5;
    p.emergency = (!p.regime.democratic()).then(|| date.plus(12));
    p.presidency = None;
    let (name, female, born) = who.clone().map_or((String::new(), false, date.year() - 55), |x| (x.0, x.1, x.2));
    if let Some(r) = &mut p.ruler { r.person = boss; r.name = name.clone(); r.female = female; r.born = born; if p.regime != Regime::AbsoluteMonarchy { r.heir = None; } r.clarity = r.clarity.min(0.3); }
    let party = who.and_then(|x| x.3).or_else(|| if p.regime == Regime::OneParty { government::lead(p) } else { (0..p.parties.len()).filter(|i| p.parties[*i].live()).max_by(|a, b| p.parties[*a].views[2].total_cmp(&p.parties[*b].views[2]).then(b.cmp(a))).map(|i| i as u8) });
    p.next_election = Some(date.plus(if p.regime == Regime::Junta { 24 } else { p.term_months.max(48) }));
    rebase(p, "pillar.");
    rebase(p, "legitimacy/");
    rebase(p, "stability/");
    for i in 0..4 { p.pillars[i] = if i == lead { 0.78 } else { p.pillars[i].max(0.46) }; }
    p.legitimacy = (p.legitimacy * 0.5).clamp(0.12, 0.3);
    let was = p.stability;
    p.stability = (was - 0.12).max(0.08);
    let step = p.stability - was;
    w.country_mut(c).why.strike("stability", "why.toppled", Some(cause), step);
    let pr = &mut w.country_mut(c).services.pressure;
    pr.conspiracy = 0.0;
    pr.conspirators.clear();
    pr.backer = None;
    government::change(w, ctx, c, party.into_iter().collect(), Some((boss, name)), reason, Some(cause));
}

pub fn pressure(c: &Country, date: Date) -> [(&'static str, f64, &'static str); 9] {
    let p = &c.politics;
    let blame = if p.past.is_empty() { 1.0 } else { (0.25 + 0.75 * date.months_since(p.government.since) as f64 / 30.0).clamp(0.25, 1.0) };
    let angry = 2.2 * average(c, |_, g| (0.36 - g.approval).max(0.0));
    let surge = 1.5 * (angry - p.anchors.get("habit/revolt").copied().unwrap_or(angry)).max(0.0);
    let outlet = if p.regime.democratic() && p.next_election.is_some_and(|n| n.months_since(date) < 24) { 0.14 } else { 0.04 };
    [
        ("card.revolt.angry", blame * angry, "approval"), ("card.revolt.surge", blame * surge, "approval"), ("card.revolt.radical", blame * 0.35 * average(c, |_, g| g.radicalism), "radicalism"), ("card.revolt.unrest", blame * 0.35 * average(c, |r, _| r.unrest), "unrest"),
        ("card.revolt.grievances", blame * 0.25 * p.grievances.iter().sum::<f64>() / 10.0, "grievance"), ("card.revolt.underground", blame * (0.08 * c.services.pressure.protest + 0.35 * p.parties.iter().map(|q| q.cells).sum::<f64>()), ""),
        ("card.revolt.fear", -0.6 * average(c, |_, g| g.fear), ""), ("concept.legitimacy", -0.2 * p.legitimacy, "legitimacy"), ("card.revolt.outlet", -outlet, "next_election"),
    ]
}
pub fn boiling(c: &Country, date: Date) -> f64 { (1.25 * pressure(c, date).iter().map(|x| x.1).sum::<f64>()).clamp(0.0, 1.5) }

pub fn revolt(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let co = w.country(c);
    if co.population() < 30.0 { return; }
    let target = boiling(co, date);
    let angry = 2.2 * average(co, |_, g| (0.36 - g.approval).max(0.0));
    let was = co.politics.revolt;
    let k = government::weight(co);
    habit(w.country_mut(c), "revolt", angry);
    let p = &mut w.country_mut(c).politics;
    p.revolt = (was + (target - was) * 0.15).clamp(0.0, 1.0);
    p.grievances.iter_mut().for_each(|g| *g *= 0.95);
    let now = p.revolt;
    if was < 0.6 && now >= 0.6 { w.emit(Event::new("politics.revolt_brewing", 56.0 * k).country(c).args(args! {"country" => EntityRef::Country(c)})); }
    if now < 1.0 { return; }
    let cause = w.cause(None, "cause.revolution", args! {"country" => EntityRef::Country(c)}, false);
    let p = &w.country(c).politics;
    if p.regime.democratic() {
        let presidential = p.regime == Regime::Presidential;
        w.country_mut(c).politics.revolt = 0.35;
        if presidential { government::replace_leader(w, ctx, c, "protests"); } else { government::fall(w, c, "protests", Some(cause)); }
        let p = &mut w.country_mut(c).politics;
        let soon = date.plus(3);
        p.next_election = Some(p.next_election.map_or(soon, |n| n.min(soon)));
        if let (true, Some(x)) = (presidential, &mut p.presidency) { x.next = x.next.min(soon); }
        return;
    }
    let force = (p.pillar_power[0] * p.pillars[0] + p.pillar_power[1] * p.pillars[1]) / (p.pillar_power[0] + p.pillar_power[1]).max(1e-9);
    if force > 0.52 {
        let p = &mut w.country_mut(c).politics;
        p.revolt = 0.4;
        p.legitimacy = (p.legitimacy - 0.12).max(0.0);
        p.pillars[0] = (p.pillars[0] - 0.06).max(0.0);
        p.emergency = Some(date.plus(6));
        for r in &mut w.country_mut(c).regions { for g in &mut r.groups { g.fear = (g.fear + 0.2).min(0.9); } }
        w.country_mut(c).explain.add("legitimacy", "why.legitimacy.crackdown", -0.12, Some(cause));
        for g in 0..10 { w.impact(EntityRef::Group(c, g), -0.25, 0.0, cause); }
        w.emit(Event::new("politics.crackdown", 80.0 * k).country(c).cause(cause).args(args! {"country" => EntityRef::Country(c), "leader" => government::leader_name(w, c)}));
        return;
    }
    let p = &w.country(c).politics;
    let mass = |i: usize| p.parties[i].polls.max(1.5 * p.parties[i].cells);
    let next = (0..p.parties.len()).filter(|i| !p.governing(*i as u8) && p.parties[*i].dissolved.is_none()).max_by(|a, b| mass(*a).total_cmp(&mass(*b)).then(b.cmp(a))).or(if p.parties.is_empty() { None } else { Some(0) });
    let street = next.map_or(0.0, mass);
    let army = p.pillar_power[0] * (0.9 - p.pillars[0]);
    if army + ctx.rng("politics.revolt", c.0 as u64).range(-0.05, 0.05) > 0.45 * street + 0.1 {
        let (members, since, foreign) = (recruits(w, c, 0), date, w.country(c).services.pressure.backer);
        w.country_mut(c).politics.plot = Some(Plot { since, strength: 1.0, exposure: 0.0, pillar: 0, members, foreign });
        topple(w, ctx, c);
        return;
    }
    let v = next.map_or([0.0; 4], |i| p.parties[i].views);
    let now = if v[2] > 0.55 && v[1] > 0.6 { Regime::Theocracy } else if v[2] > 0.6 { Regime::OneParty } else if p.regime == Regime::AbsoluteMonarchy { Regime::Parliamentary } else { Regime::Presidential };
    let old = government::leader_name(w, c);
    w.emit(Event::new("politics.revolution", 90.0 * k).country(c).cause(cause).args(args! {"country" => EntityRef::Country(c), "leader" => old}));
    w.country_mut(c).politics.government.coalition = next.iter().map(|i| *i as u8).collect();
    regime(w, ctx, c, now, "law.title.revolution");
    if let Some(i) = next.filter(|i| !w.country(c).politics.parties[*i].live()) { let share = w.country(c).politics.parties[i].cells.max(0.15); crate::parties::enter(w, ctx, c, i, share); }
    support::settle(w.country_mut(c));
    support::polls(w.country_mut(c));
    let p = &mut w.country_mut(c).politics;
    let total = p.seats_total;
    let polls: Vec<f64> = p.parties.iter().map(|q| q.polls).collect();
    let seats = crate::elections::allocate(&Chamber::default(), &[polls], total);
    for (q, s) in p.parties.iter_mut().zip(seats) { q.seats = s; }
    p.revolt = 0.0;
    p.plot = None;
    p.emergency = None;
    p.grievances = [0.0; 10];
    rebase(p, "pillar.");
    rebase(p, "legitimacy/");
    rebase(p, "stability/");
    for i in 0..4 { p.pillars[i] = p.pillars[i].clamp(0.45, 0.6); }
    p.legitimacy = 0.55;
    let who = next.map(|i| (p.parties[i].leader, p.parties[i].leader_name.clone()));
    if let (Some(x), Some(n)) = (&mut p.presidency, &who) { x.person = n.0; x.name = n.1.clone(); x.party = next.map(|i| i as u8); x.next = date.plus(6); }
    if let (Some(x), Some(n)) = (&mut p.ruler, &who) { x.person = n.0; x.name = n.1.clone(); }
    government::change(w, ctx, c, next.map(|i| i as u8).into_iter().collect(), who, "revolution", Some(cause));
}

pub fn inner_ouster(w: &mut World, ctx: &Ctx, c: CountryId) {
    let old = w.country(c).politics.government.leader;
    let l = government::lead(&w.country(c).politics);
    let boss = w.people.iter().filter(|x| x.country == c && x.active() && x.id != old && x.party == l && x.roles.iter().any(|r| matches!(r, Role::Politician | Role::Minister | Role::Mp))).max_by(|a, b| (a.influence + 0.5 * a.traits.ambition).total_cmp(&(b.influence + 0.5 * b.traits.ambition)).then(b.id.cmp(&a.id))).map(|x| x.id);
    let k = government::weight(w.country(c));
    let cause = w.cause(Some(c), "cause.ouster", args! {"country" => EntityRef::Country(c)}, false);
    w.emit(Event::new("politics.inner_ouster", 78.0 * k).country(c).cause(cause).args(args! {"country" => EntityRef::Country(c), "leader" => government::leader_name(w, c)}));
    seize(w, ctx, c, boss, "party_ouster", 3, cause);
    w.country_mut(c).politics.emergency = None;
}
pub fn junta_deadline(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let p = &w.country(c).politics;
    let tired = p.revolt > 0.35 || p.legitimacy < 0.25 || p.pillars[0] < 0.5;
    if tired {
        regime(w, ctx, c, Regime::Presidential, "law.title.transition");
    } else {
        let p = &mut w.country_mut(c).politics;
        p.next_election = Some(date.plus(24));
        p.legitimacy = (p.legitimacy - 0.05).max(0.0);
        let next = date.plus(24);
        let k = government::weight(w.country(c));
        w.emit(Event::new("politics.election_postponed", 50.0 * k).country(c).args(args! {"country" => EntityRef::Country(c), "year" => next.year(), "month" => next.month()}));
    }
}

pub fn capital_parts(w: &World, data: &GameData, c: CountryId) -> [(&'static str, f64); 7] {
    let skill = government::cabinet_competence(w, data, c);
    let absent = crate::succession::chief(w, c).map_or(0.0, |x| { let q = w.person(x); if q.fit(w.date) { (3.0 * (q.burden() - 0.25)).max(0.0) } else { 1.2 + 2.0 * (1.0 - w.country(c).politics.succession.acting.as_ref().and_then(|a| government::valid(w, c, a.who)).map_or(0.2, |a| w.person(a).skill(Skill::Organisation))) } }) + if w.country(c).politics.succession.contest.is_some() { 2.0 } else if w.country(c).politics.succession.regency.is_some() { 0.8 } else { 0.0 };
    let p = &w.country(c).politics;
    let seats = p.coalition_seats() as f64 / government::majority(p).max(1) as f64;
    let hold: f64 = (0..4).map(|i| p.pillar_power[i] * p.pillars[i]).sum::<f64>() / p.pillar_power.iter().sum::<f64>().max(1e-9);
    [
        ("why.capital.base", 2.0), ("why.capital.approval", 7.0 * (p.approval - 0.25)), ("why.capital.legitimacy", 3.0 * (p.legitimacy - 0.3)), ("why.capital.competence", 3.0 * (skill - 0.3)),
        if p.regime.democratic() { ("why.capital.majority", (2.5 * (seats - 0.8)).clamp(-1.5, 1.5)) } else { ("why.capital.pillars", 4.0 * (hold - 0.5)) },
        ("why.capital.caretaker", if p.forming.is_some() { -3.0 } else { 0.0 }), ("why.capital.leader_health", -absent),
    ]
}
pub fn capital(w: &mut World, ctx: &Ctx, c: CountryId) {
    let parts = capital_parts(w, ctx.data, c);
    let co = w.country_mut(c);
    let p = &co.politics;
    let gain = parts.iter().map(|x| x.1).sum::<f64>().clamp(0.5, 12.0);
    let room = (100.0 - p.capital).max(0.0);
    let spread = -(p.capital - 60.0).max(0.0) * 0.04;
    for (k, v) in parts { co.explain.add("capital", k, v, None); }
    co.explain.add("capital", "why.time", spread, None);
    let p = &mut co.politics;
    p.capital_gain = gain;
    p.capital = (p.capital + gain.min(room) + spread).clamp(0.0, 100.0);
}
pub fn after_war(w: &mut World, d: &GameData) {
    let i = d.policy("spend_military").i();
    let World { countries, diplomacy, .. } = w;
    for c in countries.iter_mut() { if let (Some(g), Some(n)) = (diplomacy.guards.get(c.id.i()).filter(|g| g.falling), c.politics.norms.get_mut(i)) { *n = g.want; } }
}
pub fn norms(c: &mut Country) { let Country { politics, policies, .. } = c; for (n, v) in politics.norms.iter_mut().zip(policies.iter()) { *n += (v - *n) / 140.0; } }
pub fn at_war(w: &World, c: CountryId) -> bool { w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c))) }
pub fn need_for_emergency(w: &World, c: CountryId) -> f64 {
    let (c, war) = (w.country(c), at_war(w, c));
    let n = c.regions.len().max(1) as f64;
    let unrest = c.regions.iter().map(|r| r.unrest).sum::<f64>() / n;
    let damage = c.regions.iter().map(|r| r.damage).sum::<f64>() / n;
    (if war { 0.7 } else { 0.0 } + unrest * 1.6 + damage * 2.0 + c.politics.revolt * 0.5).min(1.0)
}
pub fn invaded(w: &World, c: CountryId, attacked: bool) -> bool {
    w.wars.iter().enumerate().filter(|(_, x)| x.until.is_none()).any(|(i, x)| {
        let defends = x.defenders.contains(&c);
        if !defends && (attacked || !x.attackers.contains(&c)) { return false; }
        let (foes, side) = if defends { (&x.attackers, 0) } else { (&x.defenders, 1) };
        let lost = |r: &Region| r.occupied_by.is_some_and(|o| foes.contains(&o)) || w.warfare.gains.get(&r.id).is_some_and(|h| h.war == i as u32 && h.side == side && h.share > 0.0);
        w.country(c).regions.iter().any(lost) || defends && w.warfare.sectors.iter().any(|q| q.war == i as u32 && w.region_loc[q.ends[1].i()].0 == c)
    })
}
pub fn declare(w: &mut World, c: CountryId, months: i32, cause: CauseId) {
    let need = need_for_emergency(w, c);
    let until = w.date.plus(months);
    let k = government::weight(w.country(c));
    let co = w.country_mut(c);
    let hit = 0.12 * (1.0 - need) * if co.politics.regime.democratic() { 1.0 } else { 0.5 };
    let p = &mut co.politics;
    p.emergency = Some(until);
    p.legitimacy = (p.legitimacy - hit).max(0.0);
    p.revolt = (p.revolt - 0.2 * p.pillars[1]).max(0.0);
    co.explain.add("legitimacy", "why.legitimacy.emergency", -hit, Some(cause));
    for g in 0..10 { w.impact(EntityRef::Group(c, g), -0.12 * (1.0 - need), 0.0, cause); }
    w.emit(Event::new("politics.emergency", (55.0 + 15.0 * (1.0 - need)) * k).country(c).cause(cause).args(args! {"country" => EntityRef::Country(c), "months" => months}));
}
fn relieve(w: &mut World, c: CountryId) {
    let k = government::weight(w.country(c));
    let p = &mut w.country_mut(c).politics;
    (p.emergency, p.martial) = (None, false);
    w.emit(Event::new("politics.emergency_over", 42.0 * k).country(c).args(args! {"country" => EntityRef::Country(c)}));
}
pub fn demobilise(w: &mut World, ctx: &Ctx, c: CountryId) {
    let p = &w.country(c).politics;
    if !p.martial || w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c))) { return; }
    if p.emergency.is_some() { relieve(w, c); }
    let due = w.date.plus(crate::tenure::book(ctx.data).w.campaign);
    let p = &mut w.country_mut(c).politics;
    p.martial = false;
    let [parliament, president] = std::mem::take(&mut p.waiting);
    if parliament { p.next_election = Some(due); }
    if let Some(x) = p.presidency.as_mut().filter(|_| president) { x.next = due; }
}
pub fn emergency(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    if w.country(c).politics.emergency.is_some_and(|e| e <= date) && invaded(w, c, false) {
        w.country_mut(c).politics.emergency = Some(date.plus(crate::tenure::book(ctx.data).w.martial));
    } else if w.country(c).politics.emergency.is_none() && w.country(c).steered("interior") && invaded(w, c, true) {
        let months = crate::tenure::book(ctx.data).w.martial;
        let cause = w.cause(Some(c), "cause.politics", args! {"country" => EntityRef::Country(c)}, false);
        declare(w, c, months, cause);
    }
    let (need, fought) = (need_for_emergency(w, c), invaded(w, c, false));
    let p = &mut w.country_mut(c).politics;
    let Some(until) = p.emergency else { p.martial = false; return };
    p.martial |= fought;
    if p.regime.democratic() { p.legitimacy = (p.legitimacy - 0.008 * (1.0 - need)).max(0.0); }
    if until <= date { relieve(w, c); }
}
