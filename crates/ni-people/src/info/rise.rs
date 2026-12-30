use crate::rules::{Rules, rules};
use super::{book::*, facts::*, spread};
use crate::{make::clamp01, ops::public_event};
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

pub struct Theme { pub subject: E, pub other: Option<E>, pub faith: Option<u8> }
pub fn theme(w: &World, d: &GameData, k: &Kind, h: &Here, c: CountryId) -> Option<Theme> {
    let land = |x: Option<CountryId>| x.filter(|x| *x != c).map(E::Country);
    let one = |e: E| Some(Theme { subject: e, other: None, faith: None });
    match k.subject.as_str() {
        "government" | "institution" => one(E::Country(c)),
        "elites" => one(E::Group(c, GroupKind::Entrepreneurs.i() as u8)),
        "suspect" => one(h.suspect.or(h.leader).map_or(E::Country(c), E::Person)),
        "leader" => one(E::Person(h.leader?)),
        "opposition" => one(E::Party(c, h.opposition?)),
        "foe" => one(land(if k.id == "war_guilt" { h.enemy.or(h.foe) } else { h.foe })?),
        "ally" => one(land(h.traitor.or(h.patron))?),
        "patron" => one(land(h.patron)?),
        "rival" => one(land(h.rival)?),
        "newcomers" => one(land(h.guests).unwrap_or(E::Country(c))),
        "culprit" => one(land(h.meddler.or(h.rival))?),
        "region" => one(E::Region(h.region?)),
        "faith" => Some(Theme { subject: E::Country(c), other: w.country(c).society.faith.churches.iter().find(|x| Some(x.faith) == h.faith).and_then(|x| x.leader).map(E::Person), faith: Some(h.faith?) }),
        "banks" => one(E::Industry(c, d.find_industry("finance_ind")?)),
        _ => None,
    }
}

pub fn truth(w: &World, k: &Kind, h: &Here, t: &Theme, rs: &'static Rules) -> f64 {
    let rule = &rs.rise;
    let base = whole(&h.facts, &k.truth);
    let proof = if let (E::Person(p), "corruption") = (t.subject, k.id.as_str()) { w.person(p).secrets.iter().filter(|s| !s.fake && matches!(s.key.as_str(), "bribe_taken" | "embezzlement" | "hidden_company" | "nepotism" | "gang_links" | "tax_fraud")).map(|s| if s.public { rule.proof[0] } else { rule.proof[1] }).fold(0.0, f64::max) } else { 0.0 };
    base.max(proof).clamp(rule.truth_range[0], rule.truth_range[1])
}

pub struct Birth { pub kind: String, pub home: CountryId, pub theme: Theme, pub truth: f64, pub origin: E, pub hidden: bool, pub claim: f64, pub event: Option<(u32, Option<CauseId>)>, pub against: Option<u32>, pub denial: bool }
pub fn born(w: &mut World, b: Birth, rs: &'static Rules) -> u32 {
    let rule = &rs.rise;
    let same = w.info.list.iter().find(|n| n.kind == b.kind && n.home == b.home && n.subject == b.theme.subject && n.faith == b.theme.faith && n.against == b.against).map(|n| n.id);
    if let Some(id) = same {
        if let Some(n) = w.info.find_mut(id) {
            n.claim = (n.claim + rule.again_claim).min(1.0).max(b.claim);
            n.truth = n.truth.max(b.truth);
            if let Some(s) = n.spot_mut(b.home) { s.tired.iter_mut().for_each(|x| *x *= rule.again_tired); }
            if b.event.is_some() { n.event = b.event.map(|e| e.0); }
        }
        return id;
    }
    let actor = match b.origin { E::Country(c) if !b.hidden => Some(c), _ => None };
    let mut args = args! {"story" => format!("#story.info.{}", b.kind), "country" => E::Country(b.home), "subject" => b.theme.subject};
    if let Some(f) = b.theme.faith { args.insert("faith".into(), json!(format!("#faith.{}", FAITHS[f as usize]))); }
    let cause = b.event.and_then(|e| e.1).unwrap_or_else(|| w.cause(actor, "cause.people.story", args, false));
    let id = w.info.next.max(1);
    w.info.next = id + 1;
    let born = w.date;
    let mut first = Spot { country: b.home, since: born, belief: [rule.first; 10], reach: rule.first, ..Default::default() };
    for n in &mut w.info.list {
        if n.kind != b.kind || n.subject != b.theme.subject || n.against != b.against || w.info.campaigns.iter().any(|c| c.story == n.id && c.target == b.home) { continue; }
        let Some(i) = n.spots.iter().position(|s| s.country == b.home) else { continue };
        let s = n.spots.remove(i);
        for (x, y) in first.belief.iter_mut().zip(s.belief) { *x += y; }
        first.reach += s.reach;
        first.tired = s.tired;
    }
    w.info.list.push(Narrative { id, fed: w.date, kind: b.kind, home: b.home, subject: b.theme.subject, other: b.theme.other, faith: b.theme.faith, against: b.against, claim: b.claim, truth: b.truth, ground: b.truth, origin: b.origin, hidden: b.hidden, known_to: vec![], denial: b.denial, doubt: 0.0, cause, event: b.event.map(|e| e.0), born, spots: vec![first] });
    id
}

fn motive(w: &World, d: &GameData, k: &Kind, h: &Here, c: CountryId) -> Option<(E, f64)> {
    let rule = &rules(d).rise;
    let co = w.country(c);
    let approval: f64 = (0..10).map(|g| h.approval[g] * h.size[g]).sum();
    let anger = 1.0 - approval;
    let mut best: Option<(E, f64)> = None;
    let mut put = |e: E, x: f64| if x > rule.motive_least && best.as_ref().is_none_or(|b| x > b.1) { best = Some((e, x)); };
    let ruler = co.politics.regime;
    for a in &k.actors {
        match a.as_str() {
            "opposition" => if let Some(i) = h.opposition { put(E::Party(c, i), (rule.opposition[0] + rule.opposition[1] * h.assembly.min(h.press + rule.opposition[2])) * (rule.opposition[3] + rule.opposition[4] * anger)); },
            "media" => for v in &h.voices {
                let s = if k.side == 0.0 { rule.slant_none } else { k.side * v.slant };
                let bound = if k.side < 0.0 { 1.0 - (1.0 - v.independence) * (1.0 - h.press) } else { 1.0 };
                put(E::Media(c, v.index), (rule.outlet[0] + rule.outlet[1] * s + rule.outlet[2] * k.heat * (rule.outlet[3] - v.quality) + rule.outlet[4] * v.quality * (1.0 - k.heat)) * bound * (1.0 - v.muted) * (rule.outlet[5] + rule.outlet[6] * v.reach.min(1.0)));
            },
            "union" => if let Some(p) = w.people.iter().find(|p| p.country == c && p.active() && p.roles.contains(&Role::UnionLeader)) { put(E::Person(p.id), (rule.union[0] + rule.union[1] * crate::make::policy(w, d, c, "union_rights")) * (rule.union[2] + rule.union[3] * anger)); },
            "movement" => { let g = (0..10).max_by(|x, y| (h.radical[*x] * h.size[*x].sqrt()).total_cmp(&(h.radical[*y] * h.size[*y].sqrt()))).unwrap_or(0); put(E::Group(c, g as u8), rule.movement[0] + rule.movement[1] * h.radical[g] + rule.movement[2] * h.split); }
            "church" => for x in &co.society.faith.churches { if let Some(p) = x.leader { let s = if k.side == 0.0 { rule.church_none } else { k.side * x.stance }; put(E::Person(p), (rule.church[0] + rule.church[1] * s) * (rule.church[2] + share(co, x.faith as usize))); } },
            "government" => put(E::Country(c), if k.id == "leader_cult" && ruler.democratic() { 0.0 } else { rule.government[0] + rule.government[1] * h.propaganda + if h.war { rule.government[2] } else { 0.0 } }),
            _ => {}
        }
    }
    best
}
fn share(c: &Country, i: usize) -> f64 { c.regions.iter().map(|r| r.pop.faith.share[i] * r.pop.total()).sum::<f64>() / c.population().max(1e-9) }

pub fn seed(w: &mut World, ctx: &Ctx, here: &[Here]) {
    let rs = rules(ctx.data);
    let rule = &rs.rise;
    let b = book(ctx.data);
    for (i, h) in here.iter().enumerate() {
        let c = CountryId(i as u16);
        for k in b.kinds.iter().filter(|k| !k.when.is_empty()) {
            let x = whole(&h.facts, &k.when);
            if x < rule.seed_from[0] { continue; }
            let Some((origin, m)) = motive(w, ctx.data, k, h, c).filter(|m| m.1 > rule.seed_from[1]) else { continue };
            let Some(theme) = theme(w, ctx.data, k, h, c) else { continue };
            let truth = truth(w, k, h, &theme, rs);
            let id = born(w, Birth { kind: k.id.clone(), home: c, theme, truth, origin, hidden: false, claim: rule.seed_claim, event: None, against: None, denial: false }, rs);
            if let Some(s) = w.info.find_mut(id).and_then(|n| n.spot_mut(c)) { s.belief = [rule.seed * x * m; 10]; s.tired = [rule.seed_tired; 10]; s.reach = rule.seed * x * m; s.told = 1; }
        }
    }
}

pub fn month(w: &mut World, ctx: &Ctx, here: &[Here]) {
    let rs = rules(ctx.data);
    let rule = &rs.rise;
    let b = book(ctx.data);
    let from = (w.info.seen as usize).min(w.events.len());
    let mut fresh: BTreeMap<(CountryId, usize), (f64, u32, Option<CauseId>)> = BTreeMap::new();
    for e in &w.events[from..] {
        let Some(list) = b.events.get(&e.key) else { continue };
        if e.visibility != Visibility::Public { continue; }
        let size = (e.importance / rule.event[0]).clamp(rule.event[1], rule.event[2]);
        for c in e.countries.iter().take(rule.event_states) { for (k, x) in list {
            let z = fresh.entry((*c, *k)).or_insert((0.0, e.id, e.cause));
            z.0 += x * size;
        } }
    }
    w.info.seen = w.events.len() as u32;
    let today = w.date;
    let live: BTreeMap<(CountryId, &str), u32> = w.info.list.iter().map(|n| ((n.home, n.kind.as_str()), n.id)).collect();
    let world: &World = w;
    let plan: Vec<Vec<(usize, f64, Option<(E, f64)>, Option<u32>)>> = here.par_iter().enumerate().map(|(i, h)| {
        let c = CountryId(i as u16);
        if !world.country(c).alive() { return vec![]; }
        b.kinds.iter().enumerate().filter(|(_, k)| !k.when.is_empty()).map(|(j, k)| {
            let x = whole(&h.facts, &k.when);
            let shock = fresh.get(&(c, j)).map_or(0.0, |z| z.0);
            let old = live.get(&(c, k.id.as_str())).copied();
            let m = if x > rule.brew_from || shock > 0.0 { motive(world, ctx.data, k, h, c) } else { None };
            (j, (rule.brew[0] * x * x + rule.brew[1] * shock.min(rule.brew[2]) * (rule.brew[3] + rule.brew[4] * x)) * m.map_or(0.0, |m| m.1), m, old)
        }).collect()
    }).collect();
    let mut rngs: Vec<Rng> = here.iter().enumerate().map(|(i, _)| ctx.rng("people.info.rise", i as u64)).collect();
    for (i, list) in plan.into_iter().enumerate() {
        let c = CountryId(i as u16);
        for (j, gain, m, old) in list {
            let k = &b.kinds[j];
            let shock = fresh.get(&(c, j)).copied();
            if let Some(id) = old {
                if let (Some(z), Some(n)) = (shock, w.info.find_mut(id)) {
                    if z.0 > rule.feed_from {
                        n.claim = (n.claim + rule.feed_claim).min(1.0);
                        n.event = Some(z.1);
                        n.fed = today;
                        if let Some(s) = n.spot_mut(c) { s.tired.iter_mut().for_each(|x| *x *= 1.0 - (rule.feed_tired[0] * z.0).min(rule.feed_tired[1])); }
                    }
                }
            }
            let l = &mut w.info.lands[i];
            if gain < rule.brew_least[0] && l.brew.get(&k.id).is_none_or(|x| *x < rule.brew_least[1]) { l.brew.remove(&k.id); continue; }
            let limit = *l.limit.entry(k.id.clone()).or_insert_with(|| rule.limit[0] - rule.limit[1] * (1.0 - rngs[i].f()).ln());
            let brew = l.brew.entry(k.id.clone()).or_default();
            *brew = *brew * rule.brew_keep + gain;
            if *brew < limit || old.is_some() { if old.is_some() { *brew = brew.min(limit * rule.brew_told); } continue; }
            *brew = 0.0;
            l.limit.remove(&k.id);
            let (Some((origin, _)), Some(theme)) = (m, theme(w, ctx.data, k, &here[i], c)) else { continue };
            let truth = truth(w, k, &here[i], &theme, rs);
            let claim = rule.claim[0] + rule.claim[1] * k.heat * rngs[i].f();
            born(w, Birth { kind: k.id.clone(), home: c, theme, truth, origin, hidden: false, claim, event: shock.map(|z| (z.1, z.2)), against: None, denial: false }, rs);
        }
    }
    for n in &mut w.info.list {
        let k = b.kind(&n.kind);
        if k.truth.is_empty() || k.tell { continue; }
        let now = whole(&here[n.home.i()].facts, &k.truth).clamp(rule.truth_range[0], rule.truth_range[1]);
        n.ground = whole(&here[n.home.i()].facts, &k.when);
        n.truth = if now > n.truth { n.truth + (now - n.truth) * rule.truth_speed[0] } else { n.truth + (now - n.truth) * rule.truth_speed[1] };
    }
}

pub fn travel(w: &mut World, ctx: &Ctx, here: &[Here]) {
    let rs = rules(ctx.data);
    let rule = &rs.rise;
    let b = book(ctx.data);
    let since = w.date;
    let mut out: Vec<(usize, CountryId)> = vec![];
    let mut told: std::collections::BTreeSet<(&str, E, CountryId)> = Default::default();
    for n in &w.info.list { for s in &n.spots { told.insert((n.kind.as_str(), n.subject, s.country)); } }
    for (i, n) in w.info.list.iter().enumerate() {
        let k = b.kind(&n.kind);
        if k.travels <= 0.0 || n.spots.len() > rule.travel_most[0] { continue; }
        for s in n.spots.iter().filter(|s| s.reach > rule.travel_from) {
            for (x, near) in w.info.near.get(s.country.i()).into_iter().flatten() {
                if !w.country(*x).alive() || told.contains(&(n.kind.as_str(), n.subject, *x)) || x.i() >= here.len() || n.subject == E::Country(*x) { continue; }
                let fit = spread::lived(w, k, n, *x, &here[x.i()], rs);
                if s.reach * near * k.travels * (rule.travel[0] + fit) > rule.travel[1] { out.push((i, *x)); told.insert((n.kind.as_str(), n.subject, *x)); }
            }
        }
    }
    for (i, c) in out { if w.info.list[i].spots.len() < rule.travel_most[1] { w.info.list[i].spots.push(Spot { country: c, since, belief: [rule.travel_start; 10], reach: rule.travel_start, ..Default::default() }); } }
}

pub fn tell(w: &mut World, here: &[Here], rs: &'static Rules) {
    let rule = &rs.rise;
    let now = w.date;
    let mut out = vec![];
    for n in &mut w.info.list {
        let home = n.home;
        let Some(s) = n.spot_mut(home) else { continue };
        if s.told == 0 && s.reach > rule.news_reach { s.told = 1; out.push((home, n.id)); }
    }
    for (c, id) in out {
        if !w.country(c).full() { continue; }
        let key = w.info.find(id).map(|n| n.kind.clone()).unwrap_or_default();
        if w.info.lands[c.i()].told.get(&key).is_some_and(|d| now.months_since(*d) < rule.news_months) { continue; }
        w.info.lands[c.i()].told.insert(key, now);
        let Some(n) = w.info.find(id) else { continue };
        let mut args = args(n);
        args.insert("reach".into(), json!((n.spot(c).map_or(0.0, |s| s.reach) * 100.0).round()));
        let (subject, cause) = (n.subject, n.cause);
        let size: f64 = here[c.i()].facts.iter().fold(0.0, |a: f64, b| a.max(*b));
        public_event(w, &[c], "people.info_rise", rule.loud_rise[0] + rule.loud_rise[1] * clamp01(size), args, &[subject], Some(cause));
    }
}
pub fn args(n: &Narrative) -> Args {
    let mut a = args! {"story" => format!("#story.info.{}", n.kind), "country" => E::Country(n.home), "subject" => n.subject};
    if let Some(f) = n.faith { a.insert("faith".into(), json!(format!("#faith.{}", FAITHS[f as usize]))); }
    a
}
pub fn sweep(w: &mut World, rs: &'static Rules) {
    let rule = &rs.rise;
    let now = w.date;
    let busy: Vec<(u32, CountryId)> = w.info.campaigns.iter().filter(|c| c.until > now).map(|c| (c.story, c.target)).collect();
    for n in &mut w.info.list { let (id, open) = (n.id, n.denial && now.months_since(n.born) < rule.denial_months); n.spots.retain(|s| s.reach > rule.gone || open || now.months_since(s.since) < rule.gone_months || busy.contains(&(id, s.country))); }
    let ids: Vec<u32> = w.info.list.iter().filter(|n| !n.spots.is_empty()).map(|n| n.id).collect();
    w.info.list.retain(|n| !n.spots.is_empty() && n.against.is_none_or(|a| ids.binary_search(&a).is_ok()));
    w.info.unmasked.retain(|u| now.months_since(u.date) < rule.unmasked_months);
}
