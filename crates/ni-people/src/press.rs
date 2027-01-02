use crate::near::{Circle, Near};
use crate::rules::{Rules, rules};
use crate::{attitude::*, leak, make::*, ops, ops::*};
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

#[allow(clippy::too_many_arguments)]
pub fn open(w: &mut World, c: CountryId, m: u8, journalist: PersonId, about: E, secret: Option<u16>, op: Option<OpId>, evidence: f64, source: Option<PersonId>, rs: &'static Rules) {
    let rule = &rs.press;
    let since = w.date;
    let media = &mut w.country_mut(c).media[m as usize];
    if let Some(q) = media.inquiries.iter_mut().find(|q| q.about == about && q.secret == secret && q.op == op) { q.evidence = q.evidence.max(evidence); q.source = q.source.or(source); return; }
    media.inquiries.push(Inquiry { journalist, about, secret, op, evidence, source, since, killed: false });
    if let Some(o) = op.and_then(|o| w.ops.get(o.0 as usize)) {
        let (a, k) = (o.actor, format!("#op.{}", o.kind));
        secret_event(w, a, "people.press_inquiry", rule.loud_inquiry, args! {"outlet" => E::Media(c, m), "journalist" => E::Person(journalist), "kind" => k}, &[E::Media(c, m), E::Person(journalist)]);
    }
}

pub fn knows_inquiry(w: &World, a: CountryId, c: CountryId, q: &Inquiry, rs: &'static Rules) -> bool {
    let rule = &rs.press;
    if q.op.and_then(|o| w.ops.get(o.0 as usize)).is_some_and(|o| o.actor == a) { return true; }
    let s = &w.country(a).services;
    (c == a && q.evidence > 1.0 - rule.hear * s.counter) || s.watched.iter().any(|x| x.0 == q.journalist)
}

#[allow(clippy::too_many_arguments)]
pub fn kill(w: &mut World, ctx: &Ctx, a: CountryId, c: CountryId, m: usize, story: usize, method: &str, budget: f64, op: usize) -> (bool, bool) {
    let rs = rules(ctx.data);
    let rule = &rs.press;
    let Some(q) = w.country(c).media[m].inquiries.get(story).cloned() else { return (false, false) };
    let j = q.journalist;
    let t = w.person(j).traits;
    let owned = w.country(c).media[m].owner == Some(E::Country(a));
    let pf = policy(w, ctx.data, c, "press_freedom");
    let margin = match method {
        "money" => bribe_margin(w, a, j, &t, budget, rs),
        "pressure" => (if c == a { rule.press_down[0] + rule.press_down[1] * (1.0 - pf) } else { rule.press_down[2] }) + if owned { rule.press_down[3] } else { 0.0 } - rule.press_down[4] * t.courage - rule.press_down[5] * t.integrity,
        _ => rule.press_favour[0] * w.person(j).opinion_of(E::Country(a)) + rule.press_favour[1] * t.ambition - rule.press_favour[2] * t.integrity + rule.press_favour[3],
    };
    let cause = w.ops[op].cause;
    let date = w.date;
    if margin > 0.0 {
        w.country_mut(c).media[m].inquiries[story].killed = true;
        if method == "money" { let got = give(w, a, c, budget, GroupKind::MiddleClass, Flow::Bribe); crate::interest::purse::bribe(w, ctx.data, j, got); tie_between(w, E::Person(j), E::Country(a), TieKind::Funds, rule.bought_tie, true, vec![a]); }
        remember(w.person_mut(j), Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), if method == "pressure" { rule.feel_silenced[0] } else { rule.feel_silenced[1] }, "memory.silenced") }, rs);
        return (true, false);
    }
    remember(w.person_mut(j), Memory { cause: Some(cause), ..Memory::new(date, E::Country(a), rule.feel_censor, "memory.censor_attempt") }, rs);
    if t.integrity * t.courage < rule.censor_speaks { return (false, false); }
    w.country_mut(c).media[m].inquiries[story].evidence = rule.censor_proof;
    let pr = &mut w.country_mut(a).services.pressure;
    pr.scandal = clamp01(pr.scandal + rule.censor_scandal);
    public_event(w, &[a, c], "people.censorship_attempt", rule.loud_censor, args! {"outlet" => E::Media(c, m as u8), "journalist" => E::Person(j), "actor" => E::Country(a)}, &[E::Media(c, m as u8), E::Person(j)], None);
    (false, true)
}

pub fn secret_out(w: &mut World, ctx: &Ctx, x: PersonId, n: usize, by_op: Option<usize>) {
    let rs = rules(ctx.data);
    let rule = &rs.press;
    let (c, infl, date) = (w.person(x).country, w.person(x).influence, w.date);
    let s = w.person(x).secrets[n].clone();
    if s.public { return; }
    if s.fake {
        let check = w.country(c).media.iter().map(|m| m.quality * m.independence).fold(0.0, f64::max);
        let quality = s.args.get("quality").and_then(Value::as_f64).unwrap_or(rule.fake_none);
        if ctx.rng("people.fake", (x.0 as u64) << 8 | n as u64).chance(chance((check - quality) * rule.fake_scale, rs)) {
            forged(w, ctx, x, n, by_op);
            return;
        }
    }
    let cause = w.cause(None, "cause.people.scandal", args! {"who" => E::Person(x), "secret" => format!("#secret.{}", s.key)}, false);
    let sev = s.severity;
    if let Some(e) = s.args.get("with").and_then(Value::as_str).and_then(|e| e.parse::<E>().ok()) { for t in w.ties.list.iter_mut().filter(|t| t.from == E::Person(x) && t.to == e) { t.hidden = false; } }
    let p = w.person_mut(x);
    p.secrets[n].public = true;
    p.influence *= 1.0 - rule.shame_influence * sev;
    p.stress = clamp01(p.stress + rule.shame_stress * sev);
    remember(p, Memory { cause: Some(cause), ..Memory::new(date, E::Person(x), -rule.feel_shame[0] * sev - rule.feel_shame[1], "memory.disgraced") }, rs);
    for r in p.family.iter_mut().filter(|r| r.adult) { r.closeness = clamp01(r.closeness - rule.shame_family * sev); }
    let (party, office) = (p.party, p.office);
    let left: Vec<E> = p.secrets.iter().filter(|s| !s.public && s.severity > rule.follow_from).flat_map(|s| s.known_by.clone()).collect();
    w.ties.cut(E::Person(x), |t| t.kind == TieKind::Leverage && !left.contains(&t.to));
    if let Some(i) = party { w.impact(E::Party(c, i), -rule.shame_party * sev * infl, 0.0, cause); }
    if let Some(e) = w.person(x).employer { if !matches!(e, E::Agency(..)) { w.impact(e, -rule.shame_employer * sev * infl, 0.0, cause); } }
    let ruling = office.is_some_and(|o| o != Office::OppositionLeader) || party.is_some_and(|i| w.country(c).politics.governing(i));
    if ruling { let pr = &mut w.country_mut(c).services.pressure; pr.scandal = clamp01(pr.scandal + rule.shame_scandal * sev * infl); }
    public_event(w, &[c], "people.scandal", rule.loud_scandal[0] + rule.loud_scandal[1] * sev * (rule.loud_scandal[2] + infl).min(1.0), args! {"who" => E::Person(x), "secret" => format!("#secret.{}", s.key), "a_story" => format!("#story.{}", s.key), "year" => s.args.get("year").cloned().unwrap_or(json!(date.year()))}, &[E::Person(x)], Some(cause));
    let shame = sev * policy(w, ctx.data, c, "press_freedom") - rule.shame[0] * w.person(x).traits.cunning - rule.shame[1] * w.person(x).traits.aggression;
    if office.is_some() && w.country(c).politics.leader() != x && shame > rule.resign_from { resign(w, x, Some(cause), false, rs); }
}

pub fn forged(w: &mut World, ctx: &Ctx, x: PersonId, n: usize, by_op: Option<usize>) {
    let rule = &rules(ctx.data).press;
    let p = w.person_mut(x);
    let (c, infl) = (p.country, p.influence);
    p.secrets[n].public = true;
    p.secrets[n].severity *= rule.fake_left;
    p.influence = clamp01(p.influence + rule.fake_influence);
    let key = p.secrets[n].key.clone();
    public_event(w, &[c], "people.fake_exposed", rule.loud_fake[0] + rule.loud_fake[1] * infl, args! {"who" => E::Person(x), "secret" => format!("#secret.{key}")}, &[E::Person(x)], None);
    if let Some(i) = by_op { ops::expose(w, ctx, i, "fake"); }
}

pub fn slant(w: &World, m: &MediaOutlet, g: &Gov, rs: &'static Rules) -> i8 {
    let rule = &rs.press;
    let own = E::Country(g.country);
    let bend = 1.0 - rule.bend * m.independence;
    let owner = match m.owner {
        Some(x) if x == own => 1.0,
        Some(E::Person(p)) => w.person(p).opinion_of(own),
        Some(E::Firm(f)) => { let f = w.firm(f); f.owners.iter().find_map(|o| if let E::Person(p) = o.0 { Some(p) } else { None }).or(f.ceo).map_or(0.0, |p| w.person(p).opinion_of(own)) }
        _ => 0.0,
    };
    let staff = m.journalists.iter().map(|j| w.person(*j).opinion_of(own)).sum::<f64>() / m.journalists.len().max(1) as f64;
    let s = owner * bend * rule.slant[0] + staff * rule.slant[1] + (rule.slant[3] - view_distance(&m.views, &g.views)) * rule.slant[2];
    if s > rule.slant_from[0] { 1 } else if s < -rule.slant_from[1] { -1 } else { 0 }
}
pub fn slant_id(s: i8) -> &'static str { match s { 1 => "friendly", -1 => "hostile", _ => "neutral" } }

pub fn investigate(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.press;
    let now = w.date;
    for c in w.country_ids() {
        for m in 0..w.country(c).media.len() {
            let (ind, q) = { let x = &w.country(c).media[m]; (x.independence, x.quality) };
            let idle = !w.country(c).media[m].inquiries.iter().any(|q| q.op.is_none() && !q.killed);
            if idle && ind > rule.inquiry_free[0] && q > rule.inquiry_free[1] && w.country(c).full() && (now.0 as usize + m * rule.inquiry_step + c.i()).is_multiple_of(rule.inquiry_months) { start(w, ctx, c, m); }
            let mut ready = vec![];
            for i in 0..w.country(c).media[m].inquiries.len() {
                let x = w.country(c).media[m].inquiries[i].clone();
                let j = w.person(x.journalist);
                if !j.active() || x.killed { continue; }
                let sources = match (x.about, x.secret) { (E::Person(p), Some(n)) => w.person(p).secrets.get(n as usize).map_or(0, |s| s.known_by.len()), _ => 1 };
                let step = if x.source.is_some() { rule.inquiry[0] + rule.inquiry[1] * q } else { (rule.inquiry[2] + rule.inquiry[3] * q * j.skill(Skill::Expertise)) * ind * (1.0 + rule.inquiry[4] * sources as f64) };
                let ev = x.evidence + step;
                w.country_mut(c).media[m].inquiries[i].evidence = ev;
                if ev >= 1.0 { ready.push(i); }
            }
            let mut gone = vec![];
            for i in ready {
                let x = w.country(c).media[m].inquiries[i].clone();
                let own = x.op.map_or(matches!(x.about, E::Person(p) if w.person(p).country == c && w.person(p).office.is_some()), |o| w.ops[o.0 as usize].actor == c);
                if own && ind < rule.own_free {
                    if let Some((fc, fm, fj)) = leak::any_journalist(w, x.journalist, rs).filter(|z| z.0 != c) { gone.push(i); open(w, fc, fm, fj, x.about, x.secret, x.op, rule.handed, x.source, rs); }
                    continue;
                }
                gone.push(i);
                publish(w, ctx, c, m, &x);
            }
            let list = &mut w.country_mut(c).media[m].inquiries;
            let mut i = 0;
            list.retain(|x| { i += 1; !gone.contains(&(i - 1)) && now.months_since(x.since) < rule.inquiry_most });
        }
    }
}

fn start(w: &mut World, ctx: &Ctx, c: CountryId, m: usize) {
    let rs = rules(ctx.data);
    let rule = &rs.press;
    let own = E::Country(c);
    let media = &w.country(c).media[m];
    let drive = |p: &PersonId| { let t = &w.person(*p).traits; w.person(*p).skill(Skill::Expertise) + t.courage };
    let Some(j) = media.journalists.iter().copied().filter(|j| w.person(*j).active()).max_by(|a, b| drive(a).total_cmp(&drive(b)).then(b.cmp(a))) else { return };
    let mut rng = ctx.rng("people.topic", (c.0 as u64) << 8 | m as u64);
    let hostile = -(slant(w, media, &gov(w, c, rs), rs) as f64);
    let views = media.views;
    let mut list: Vec<(E, usize, f64)> = w.people.iter().filter(|p| p.country == c && p.active() && !p.backbench && p.influence > rule.topic_influence && Some(E::Person(p.id)) != media.owner).flat_map(|p| {
        let side = if p.opinion_of(own) > rule.topic_side[0] { 1.0 + rule.topic_side[1] * hostile } else { 1.0 - rule.topic_side[2] * hostile };
        let far = rule.topic_far + view_distance(&views, &p.views);
        p.secrets.iter().enumerate().filter(|(_, s)| !s.public && !s.fake).map(move |(i, s)| (E::Person(p.id), i, s.severity * p.influence * side * far))
    }).collect();
    list.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    list.truncate(rule.topics);
    let ws: Vec<f64> = list.iter().map(|x| x.2 * x.2).collect();
    if let Some(i) = rng.weighted(&ws) { open(w, c, m as u8, j, list[i].0, Some(list[i].1 as u16), None, rule.topic_proof, None, rs); }
}

fn publish(w: &mut World, ctx: &Ctx, c: CountryId, m: usize, x: &Inquiry) {
    let rs = rules(ctx.data);
    let rule = &rs.press;
    let first = w.events.len();
    match (x.op, x.about, x.secret) {
        (Some(o), ..) => {
            let i = o.0 as usize;
            if w.ops[i].published.is_some() { return; }
            let victim = w.ops[i].params.get("victim_spoke").is_some() && w.ops[i].leak.is_none();
            expose(w, ctx, i, if victim { "victim" } else { "leak" });
            let a = w.ops[i].actor;
            let kind = format!("#op.{}", w.ops[i].kind);
            match leak::source(w, i) {
                leak::Source::Certain(p) => {
                    crate::intel::finding(w, a, E::Person(p), "finding.people.leaker", args! {"who" => E::Person(p), "op" => i}, 1.0, true, rs);
                    secret_event(w, a, "people.leak_source_certain", rule.loud_source[0], args! {"who" => E::Person(p), "kind" => kind}, &[E::Person(p)]);
                }
                leak::Source::Suspects(v) if !v.is_empty() => { let es: Vec<E> = v.iter().map(|p| E::Person(*p)).collect(); secret_event(w, a, "people.leak_suspects", rule.loud_source[1], args! {"n" => v.len(), "kind" => kind}, &es); }
                _ => {}
            }
        }
        (None, E::Person(p), Some(n)) if w.person(p).secrets.get(n as usize).is_some_and(|s| !s.public) => { let by = crate::files::behind(w, p, n as usize); secret_out(w, ctx, p, n as usize, by) }
        _ => return,
    }
    if let Some(e) = w.events[first..].iter().find(|e| e.visibility == Visibility::Public).cloned() {
        let date = w.date;
        let s = slant(w, &w.country(c).media[m], &gov(w, c, rs), rs).min(0);
        w.country_mut(c).media[m].articles.push(Article { date, section: "front".into(), key: format!("event.{}", e.key), args: e.args, slant: s, variant: e.id, author: Some(x.journalist), importance: e.importance + rule.front, event: Some(e.id), alike: vec![] });
        let j = w.person_mut(x.journalist);
        j.influence = clamp01(j.influence + rule.fame);
    }
}

fn section(e: &Event) -> &'static str {
    let k = e.key.as_str();
    let has = |v: &[&str]| v.iter().any(|x| k.contains(x));
    if has(&["murder", "crime", "gang", "crypto_theft", "kidnap", "arrest", "beaten", "arson", "sabotag", "disappear", "drug", "smuggl"]) { "crime" }
    else if k.starts_with("economy") || has(&["firm", "bank", "price", "strike", "capital", "budget", "market"]) { "economy" }
    else if k.starts_with("nations") || has(&["war", "treaty", "sanction"]) { "world" }
    else { "politics" }
}

pub fn issue(w: &mut World, ctx: &Ctx, govs: &[Gov]) {
    let rule = &rules(ctx.data).press;
    let now = w.date;
    let from = w.events.iter().rposition(|e| now.months_since(e.date) > 1).map_or(0, |i| i + 1);
    let new: Vec<Vec<(usize, Article)>> = (0..w.countries.len()).into_par_iter().map(|i| if w.countries[i].full() && !w.countries[i].media.is_empty() { compose(w, ctx, &govs[i], from) } else { vec![] }).collect();
    for (co, v) in w.countries.iter_mut().zip(new) {
        for (m, a) in v { co.media[m].articles.push(a); }
        for m in &mut co.media { m.articles.retain(|a| now.months_since(a.date) < rule.article_months); }
    }
}

fn compose(w: &World, ctx: &Ctx, g: &Gov, from: usize) -> Vec<(usize, Article)> {
    let rs = rules(ctx.data);
    let rule = &rs.press;
    let c = g.country;
    let co = w.country(c);
    let now = w.date;
    let mut rng = ctx.rng("people.issue", c.0 as u64);
    let slants: Vec<i8> = co.media.iter().map(|m| slant(w, m, g, rs)).collect();
    let free = co.policy(ctx.data.policy("press_freedom"));
    let bold = co.media.iter().any(|m| m.independence > rule.bold);
    let done: Vec<u32> = co.media.iter().flat_map(|m| m.articles.iter()).filter(|a| now.months_since(a.date) <= rule.again).flat_map(|a| a.event.into_iter().chain(a.alike.iter().copied())).collect();
    let largest = w.countries.iter().map(|x| x.econ.m.gdp).fold(1e-9, f64::max);
    let near = w.neighbours(c);
    let sources = w.trade.shares.get(c.i());
    let goods = |x: CountryId| sources.map_or(0.0, |v| v.iter().map(|g| g.iter().find(|s| s.0 == x).map_or(0.0, |s| s.1 as f64)).sum::<f64>() / v.len().max(1) as f64);
    let tie = |x: &Country| {
        let size = (x.econ.m.gdp / largest).max(0.0).sqrt();
        let feeling = rule.near[0] * w.diplomacy.score(c, x.id).abs() / 100.0;
        let border = if near.contains(&x.id) { rule.near[1] } else { 0.0 };
        let ally = if w.diplomacy.treaties.iter().any(|t| matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact) && t.until.is_none_or(|u| u > now) && t.members.contains(&c) && t.members.contains(&x.id)) { rule.near[2] } else { 0.0 };
        size.max(feeling).max(border).max(ally).max((rule.near[3] * goods(x.id)).min(rule.near[4]))
    };
    let distant = |e: &Event| 1.0 - e.countries.iter().filter_map(|x| w.countries.get(x.i())).map(tie).fold(0.0, f64::max).min(1.0);
    let circle = Circle::of(w, c);
    let mut news: Vec<(&Event, f64, Near)> = w.events[from..].iter().filter(|e| e.visibility == Visibility::Public && !done.contains(&e.id)).filter_map(|e| {
        let home = e.countries.contains(&c);
        if home && e.countries.first() == Some(&c) && rule.routine.contains(&e.key) { return None; }
        if !home && e.importance < if e.key == "people.scandal" || e.key == "people.died" { rule.world_from[0] } else { rule.world_from[1] } { return None; }
        let awkward = home && ["exposed", "leaked", "intercepted", "scandal", "act_"].iter().any(|k| e.key.contains(k));
        if awkward && free < rule.free_from && !bold { return None; }
        Some((e, e.importance + if home { rule.home[0] } else { -rule.home[1] * distant(e) }, circle.event(e)))
    }).collect();
    news.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.id.cmp(&b.0.id)));
    let mut told: Vec<(&Event, f64, Near, Vec<u32>)> = vec![];
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (e, score, near) in news {
        match seen.get(&e.about(ctx.data)) {
            Some(i) => told[*i].3.push(e.id),
            None => { seen.insert(e.about(ctx.data), told.len()); told.push((e, score, near, vec![])); }
        }
    }
    let close = rule.world_most - told.iter().filter(|x| !x.2.concerns()).count().min(rule.world_far);
    let (mine, others): (Vec<_>, Vec<_>) = told.into_iter().partition(|x| x.2 == Near::Own);
    let home_n = mine.len();
    let (near, far): (Vec<_>, Vec<_>) = others.into_iter().partition(|x| x.2.concerns());
    let room = rule.world_most - near.len().min(close);
    let mut chosen: Vec<_> = mine.into_iter().take(rule.home_most).chain(near.into_iter().take(close)).collect();
    chosen.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.id.cmp(&b.0.id)));
    chosen.extend(far.into_iter().take(room));
    let mut out: Vec<(usize, Article)> = vec![];
    let mut used = vec![0usize; co.media.len()];
    let shut: Vec<u8> = w.info.land(c).map(|l| l.revoked.iter().map(|x| x.0).collect()).unwrap_or_default();
    let mut put = |rng: &mut Rng, sec: &str, key: String, args: Args, imp: f64, ev: Option<(u32, Vec<u32>)>, want: Option<i8>| {
        let load = |i: usize| used[i] as f64 - co.media[i].reach - if sec == "economy" && co.media[i].views[0] > rule.business_from { rule.business } else { 0.0 };
        let Some(m) = (0..co.media.len()).filter(|i| want.is_none_or(|s| slants[*i] == s) && !co.media[*i].journalists.is_empty() && !shut.contains(&(*i as u8))).min_by(|a, b| load(*a).total_cmp(&load(*b))) else { return };
        used[m] += 1;
        let author = rng.pick(&co.media[m].journalists).copied();
        let (event, alike) = ev.map_or((None, vec![]), |x| (Some(x.0), x.1));
        out.push((m, Article { date: now, section: sec.into(), key, args, slant: slants[m], variant: rng.next_u64() as u32, author, importance: imp, event, alike }));
    };
    let mut lead = false;
    for (e, score, place, alike) in chosen {
        let home = place == Near::Own;
        let first = !lead && (home || score > rule.lead_world);
        lead |= first;
        let sec = if first { "front" } else if home { section(e) } else { "world" };
        put(&mut rng, sec, format!("event.{}", e.key), e.args.clone(), score, Some((e.id, alike.clone())), None);
        if let (true, Some(s)) = (first && home, other_side(&slants)) { put(&mut rng, "front", format!("event.{}", e.key), e.args.clone(), score - 1.0, Some((e.id, alike)), Some(s)); }
    }
    for (key, args, size) in economy(co, rs) { put(&mut rng, "economy", key, args, rule.weight_economy + size, None, None); }
    for (key, sec, args, reach, want) in crate::info::view::headlines(w, ctx.data, c, free, &slants, &mut rng) { put(&mut rng, sec, key, args, rule.weight_claim[0] + rule.weight_claim[1] * reach, None, want); }
    let turn = rng.below(rule.voices);
    for k in 0..if home_n < rule.voice_few[0] { rule.voice_few[1] } else { 1 } { if let Some((key, args, want)) = voice(w, g, &mut rng, free, (turn + k) % rule.voices, rs) { put(&mut rng, "politics", key, args, rule.weight_voice, None, want.filter(|s| slants.contains(s))); } }
    if now.0.rem_euclid(rule.gang_turn) == (c.0 % 3) as i32 {
        let hot = w.gangs.iter().filter(|x| x.heat > rule.gang_from[0] && (x.home == c || x.presence.iter().any(|p| p.0 == c && p.1 > rule.gang_from[1]))).max_by(|a, b| a.heat.total_cmp(&b.heat));
        match hot {
            Some(x) => put(&mut rng, "crime", "press.crime.gang".into(), args! {"gang" => E::Gang(x.id)}, rule.weight_gang, None, None),
            None => put(&mut rng, "crime", if co.society.crime > rule.crime_high { "press.crime.high" } else { "press.crime.low" }.into(), args! {}, rule.weight_crime, None, None),
        }
    }
    for s in [-1, 1, 0] {
        if s == -1 && free < rule.attack_free { continue; }
        let mood = if co.politics.approval > rule.approval_high { "high" } else { "low" };
        let n = rng.below(rule.opinions);
        let kind = if s == 0 { mood } else { slant_id(s) };
        put(&mut rng, "opinion", format!("press.opinion.{kind}.{n}"), args! {"leader" => g.leader.map_or(E::Country(c), E::Person), "country" => E::Country(c)}, rule.weight_opinion, None, Some(s));
    }
    out
}
fn voice(w: &World, g: &Gov, rng: &mut Rng, free: f64, n: usize, rs: &'static Rules) -> Option<(String, Args, Option<i8>)> {
    let rule = &rs.press;
    let own = E::Country(g.country);
    let pool: Vec<(&Person, f64)> = w.people.iter().filter(|p| p.country == g.country && p.active() && p.influence > rule.voice[0] && g.leader != Some(p.id) && !matches!(p.roles[0], Role::Criminal | Role::Spy | Role::Officer)).map(|p| (p, p.opinion_of(own))).filter(|(p, o)| o.abs() > rule.voice[1] && (*o > 0.0 || free + p.traits.courage > rule.voice[2])).collect();
    let i = rng.weighted(&pool.iter().map(|(p, o)| p.influence * o.abs()).collect::<Vec<_>>())?;
    let (p, o) = pool[i];
    let side = if o > 0.0 { "good" } else { "bad" };
    let why = p.memories.iter().filter(|m| m.about == own && (m.weight > 0.0) == (o > 0.0) && m.weight.abs() > rule.voice_cause).filter_map(|m| Some((w.causes.get(m.cause?.i())?, strength(m, w.date, rs).abs()))).filter(|(c, _)| !c.secret).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
    let mut args = args! {"person" => E::Person(p.id), "goal" => format!("#goal.{}", p.goal)};
    let key = match why {
        Some(c) if c.args.keys().all(|k| k != "person" && k != "goal") => { args.extend(c.args.clone()); args.insert("a_why".into(), json!(format!("#{}", c.key))); format!("press.voice.{side}.{n}") }
        _ => format!("press.voice.view_{side}.{n}"),
    };
    Some((key, args, (o < 0.0).then_some(-1)))
}
fn other_side(s: &[i8]) -> Option<i8> { [-1, 1].into_iter().find(|x| s.contains(x) && s.iter().any(|y| y != x)) }

fn economy(co: &Country, rs: &'static Rules) -> Vec<(String, Args, f64)> {
    let rule = &rs.press;
    let mut v = vec![];
    for (id, unit) in [("inflation", 100.0), ("unemployment", 100.0), ("growth", 100.0), ("bond_yield", 100.0), ("stock_index", 0.0), ("fx", 0.0)] {
        let k = rule.moves[id];
        let Some(h) = co.history.get(id).filter(|h| h.len() > 3) else { continue };
        let (now, old) = (h[h.len() - 1] as f64, h[h.len().saturating_sub(13)] as f64);
        let d = if unit > 0.0 { now - old } else if old.abs() > 1e-9 { now / old - 1.0 } else { 0.0 };
        let size = (d * k).abs().min(rule.size_most);
        if size < rule.size_least || !d.is_finite() { continue; }
        let round = |x: f64| (x * 10.0).round() / 10.0;
        let args = if unit > 0.0 { args! {"now" => round(now * unit), "before" => round(old * unit)} } else { args! {"now" => round(d.abs() * 100.0)} };
        v.push((format!("press.econ.{id}_{}", if d > 0.0 { "up" } else { "down" }), args, size));
    }
    v.sort_by(|a, b| b.2.total_cmp(&a.2));
    v.truncate(rule.figures);
    v
}

pub fn say(w: &World, d: &GameData, lang: &str, key: &str, args: &Args) -> String { tell(w, d, lang, key, args, false) }
fn tell(w: &World, d: &GameData, lang: &str, key: &str, args: &Args, linked: bool) -> String {
    let a: Args = args.iter().map(|(k, v)| (k.clone(), match v { Value::Number(n) => { let s = n.as_f64().filter(|x| x.fract() == 0.0 && x.abs() < 1e15).map_or(n.to_string(), |x| format!("{x:.0}")); json!(if lang == "pl" { s.replace('.', ",") } else { s }) } v => v.clone() })).collect();
    if linked { w.render_linked(d, lang, key, &a) } else { w.render(d, lang, key, &a) }
}

pub fn article_text(w: &World, d: &GameData, lang: &str, c: CountryId, m: usize, a: &Article) -> (String, String) { let (t, b, _) = article(w, d, lang, c, m, a, false); (t, b) }
pub fn article(w: &World, d: &GameData, lang: &str, c: CountryId, m: usize, a: &Article, linked: bool) -> (String, String, Option<CountryId>) {
    let rs = rules(d);
    let rule = &rs.press;
    let outlet = &w.country(c).media[m];
    let (mut title, body) = (say(w, d, lang, &format!("{}.title", a.key), &a.args), tell(w, d, lang, &format!("{}.body", a.key), &a.args, linked));
    if !a.key.starts_with("event.") { return (title, body, None); }
    let abroad = a.event.and_then(|i| w.events.get(i as usize)).filter(|e| !e.countries.is_empty() && !e.countries.contains(&c)).map(|e| e.countries[0]);
    let foreign = abroad.map(|x| w.name(d, E::Country(x), lang));
    if let Some(k) = foreign.as_ref().filter(|k| !title.contains(k.as_str())) { title = format!("{k}. {title}"); }
    let s = slant_id(a.slant);
    let n = a.variant % 4;
    let more = args! {"title" => title, "outlet" => outlet.name, "leader" => gov(w, c, rs).leader.map_or(E::Country(c), E::Person)};
    let head = if outlet.quality < rule.tabloid { format!("press.head.tabloid.{n}") } else if a.importance < rule.plain || a.slant == 0 { "press.head.plain".into() } else { format!("press.head.{s}.{n}") };
    let group = if foreign.is_some() { "world" } else if a.section == "front" { "politics" } else { a.section.as_str() };
    let comment = tell(w, d, lang, &format!("press.comment.{group}.{s}.{}", (a.variant / 7) % 3), &more, linked);
    (say(w, d, lang, &head, &more), format!("{body} {comment}"), abroad)
}

fn mentions(s: &str) -> Vec<(E, &str)> {
    let mut out: Vec<(E, &str)> = vec![];
    let mut rest = s;
    while let Some(i) = rest.find("[[") {
        let Some(j) = rest[i..].find("]]") else { break };
        if let Some((id, name)) = rest[i + 2..i + j].split_once('|') { if let Ok(e) = id.parse::<E>() { if out.iter().all(|x| x.0 != e) { out.push((e, name)); } } }
        rest = &rest[i + j + 2..];
    }
    out
}
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("[[") {
        let Some(j) = rest[i..].find("]]") else { break };
        out.push_str(&rest[..i]);
        out.push_str(rest[i + 2..i + j].split_once('|').map_or(&rest[i + 2..i + j], |x| x.1));
        rest = &rest[i + j + 2..];
    }
    out.push_str(rest);
    out
}
fn who(w: &World, d: &GameData, lang: &str, c: CountryId, rich: &str) -> Vec<Value> {
    let rule = &rules(d).press;
    let from = |x: CountryId| if x == c { String::new() } else { format!(", {}", w.name(d, E::Country(x), lang)) };
    let word = |k: &str| d.text(lang, k).to_string();
    mentions(rich).into_iter().filter_map(|(e, name)| {
        let line = match e {
            E::Person(p) => { let x = w.people.get(p.i())?; format!("{}{}", x.office.map(|o| word(&format!("office.{}", o.id()))).unwrap_or_else(|| word(&role_key(x))), from(x.country)) }
            E::Firm(f) => { let x = w.countries.get(f.country().i())?.firms.get(f.idx())?; format!("{}{}", w.name(d, E::Industry(f.country(), x.industry), lang), from(f.country())) }
            E::Party(x, _) => format!("{}{}", word("who.party"), from(x)),
            E::Media(x, _) => format!("{}{}", word("who.media"), from(x)),
            E::Gang(g) => format!("{}{}", word("who.gang"), from(w.gangs.get(g.i())?.home)),
            _ => return None,
        };
        Some(json!({"id": e, "name": name, "line": line}))
    }).take(rule.people_shown).collect()
}

pub fn first_full(w: &World) -> CountryId { w.countries.iter().find(|c| c.full()).map_or(CountryId(0), |c| c.id) }
pub fn newspaper(w: &World, ctx: &Ctx, viewer: Viewer, date: Date, lang: &str) -> Value {
    let c = viewer.country.filter(|c| c.i() < w.countries.len()).unwrap_or_else(|| first_full(w));
    paper(w, ctx.data, c, date, lang)
}
fn photo(w: &World, a: &Article, date: Date, lang: &str) -> Value {
    let e = a.event.and_then(|e| w.events.get(e as usize));
    let inside = |v: &Value| v.as_str().and_then(|s| s.parse::<E>().ok());
    let refs = e.into_iter().flat_map(|e| e.entities.iter().copied().chain(e.args.values().filter_map(inside))).chain(a.args.values().filter_map(inside));
    let who = refs.filter_map(|r| if let E::Person(p) = r { Some(p) } else { None }).find(|p| Some(*p) != a.author);
    json!(who.map(|p| face(w, p, date, lang)))
}
pub fn face(w: &World, p: PersonId, date: Date, lang: &str) -> Value {
    let x = w.person(p);
    json!({"id": E::Person(p), "name": x.called(lang), "female": x.female, "face": x.face, "age": x.age(date), "country": x.country, "role": role_id(x.roles[0])})
}
pub fn paper(w: &World, d: &GameData, c: CountryId, date: Date, lang: &str) -> Value {
    let order = |s: &str| ["front", "politics", "economy", "world", "crime", "opinion"].iter().position(|x| *x == s).unwrap_or(9);
    let mut v: Vec<(usize, &Article)> = w.country(c).media.iter().enumerate().flat_map(|(i, m)| m.articles.iter().filter(|a| a.date == date).map(move |a| (i, a))).collect();
    v.sort_by(|a, b| order(&a.1.section).cmp(&order(&b.1.section)).then(b.1.importance.total_cmp(&a.1.importance)).then(a.0.cmp(&b.0)));
    let articles: Vec<Value> = v.into_iter().map(|(i, a)| {
        let (title, rich, abroad) = article(w, d, lang, c, i, a, true);
        let body = plain(&rich);
        let who = who(w, d, lang, c, &format!("{} {rich}", tell(w, d, lang, &format!("{}.title", a.key), &a.args, true)));
        json!({"outlet": w.country(c).media[i].name, "media": E::Media(c, i as u8), "kind": a.key, "slant": slant_id(a.slant), "section": a.section, "title": title, "body": body, "author": a.author.map(|p| w.person(p).called(lang)), "journalist": a.author.map(E::Person), "importance": a.importance, "event": a.event, "photo": photo(w, a, date, lang), "place": a.event.and_then(|e| w.events.get(e as usize)).and_then(|e| e.countries.first()), "by_model": a.event.and_then(|e| w.events.get(e as usize)).is_some_and(|e| w.minds.behind_event(e).is_some()), "rich": rich, "who": who, "abroad": abroad.map(E::Country), "alike": a.alike.iter().filter_map(|e| w.events.get(*e as usize)).map(|e| json!({"event": e.id, "body": tell(w, d, lang, &format!("event.{}.body", e.key), &e.args, true)})).collect::<Vec<_>>()})
    }).collect();
    json!({"date": date.0, "year": date.year(), "month": date.month(), "country": E::Country(c), "name": d.text(lang, "press.review"), "articles": articles})
}
