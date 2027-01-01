use crate::{setup, support};
use ni_core::prelude::*;

fn largest(v: &[f64], total: u32) -> Vec<u32> {
    let all: f64 = v.iter().sum();
    if all <= 0.0 { let mut o = vec![0; v.len()]; if let Some(x) = o.first_mut() { *x = total; } return o; }
    let raw: Vec<f64> = v.iter().map(|x| x / all * total as f64).collect();
    let mut out: Vec<u32> = raw.iter().map(|x| x.floor() as u32).collect();
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_by(|a, b| (raw[*b] - raw[*b].floor()).total_cmp(&(raw[*a] - raw[*a].floor())).then(a.cmp(b)));
    let left = total.saturating_sub(out.iter().sum()) as usize;
    for i in order.into_iter().cycle().take(left) { out[i] += 1; }
    out
}
fn votes<'a>(regions: impl Iterator<Item = &'a Region>, n: usize) -> Vec<f64> {
    let mut v = vec![0.0; n];
    for g in regions.flat_map(|r| &r.groups) { for (i, x) in g.party_support.iter().enumerate().take(n) { v[i] += g.size * x; } }
    v
}
fn seats_for(people: f64) -> u32 { (((people * 1000.0).max(1.0).cbrt() * 0.6) as u32).clamp(31, 450) | 1 }

pub fn regime(w: &World, c: CountryId, ch: &Change) -> Regime {
    if let Some(r) = ch.regime { return r; }
    match w.country(c).politics.regime {
        Regime::ConstitutionalMonarchy => Regime::Parliamentary,
        r if r.democratic() => r,
        _ if ch.basis == Basis::Plebiscite && ch.support > 0.6 => Regime::SemiPresidential,
        Regime::AbsoluteMonarchy | Regime::Theocracy => Regime::Autocracy,
        r => r,
    }
}

fn found(w: &mut World, ctx: &Ctx, ch: &Change) {
    let date = ch.date;
    let regime = regime(w, ch.from, ch);
    let old = w.country(ch.from).politics.clone();
    let mine: Vec<RegionId> = ch.moved.iter().map(|m| m.region).collect();
    let n = old.parties.len();
    let c = w.country_mut(ch.to);
    let v = votes(c.regions.iter(), n);
    let all = v.iter().sum::<f64>().max(1e-9);
    let mut pick: Vec<usize> = (0..n).filter(|i| old.parties[*i].live() && v[*i] / all > 0.02).collect();
    pick.sort_by(|a, b| v[*b].total_cmp(&v[*a]).then(a.cmp(b)));
    pick.truncate(8);
    let free = regime.democratic();
    if pick.len() < 2 || !free && old.regime.democratic() {
        let center = old.center;
        setup::fresh(c, ctx, regime, center, date);
    } else {
        let local = |q: &Party| q.strongholds.iter().any(|s| s.1 > 0.0 && mine.contains(&s.0)) && q.strongholds.iter().any(|s| s.1 < 0.0 && !mine.contains(&s.0)) || q.origin.region.is_some_and(|r| mine.contains(&r));
        let boost = if ch.basis == Basis::Plebiscite || ch.basis == Basis::Declaration { 1.5 } else { 1.0 };
        let share: Vec<f64> = pick.iter().map(|i| v[*i] / all * if local(&old.parties[*i]) { boost } else { 1.0 }).collect();
        let sum = share.iter().sum::<f64>().max(1e-9);
        let p = &mut c.politics;
        *p = Politics { regime, term_months: old.term_months.max(36), capital: 45.0, capital_gain: 5.0, approval: 0.55, stability: 0.5, legitimacy: 0.5, fourth: old.fourth.clone(), pillar_power: old.pillar_power, pillars: old.pillars.map(|x| 0.5 * x + 0.3), ..Default::default() };
        p.chamber = Chamber { name_pl: ctx.data.text("pl", "chamber.assembly").into(), name_en: ctx.data.text("en", "chamber.assembly").into(), voting: if old.chamber.voting == Voting::Majoritarian { Voting::Mixed } else { old.chamber.voting }, threshold: old.chamber.threshold.min(0.05), constitutional: 0.667, districts: None, door: None };
        p.seats_total = seats_for(c.regions.iter().map(|r| r.pop.total()).sum());
        let seats = largest(&share, p.seats_total);
        p.parties = pick.iter().zip(&share).zip(&seats).map(|((i, s), k)| {
            let q = &old.parties[*i];
            Party { name_pl: q.name_pl.clone(), name_en: q.name_en.clone(), short: q.short.clone(), color: q.color.clone(), views: q.views, core: q.core, vote: s / sum, polls: s / sum, seats: *k, funds: (q.funds * 0.4).max(0.05), cohesion: q.cohesion, outcast: q.outcast && !local(q), organisation: q.organisation, issues: q.issues.clone(), courted: q.courted,
                strongholds: q.strongholds.iter().filter(|s| mine.contains(&s.0) && s.1.abs() < 1.0 && !local(q)).copied().collect(), origin: Origin { kind: "old".into(), ..Default::default() }, ..Default::default() }
        }).collect();
        let mut co = vec![0u8];
        let home: Vec<usize> = (0..pick.len()).filter(|k| local(&old.parties[pick[*k]])).collect();
        if let Some(k) = home.first() { co = vec![*k as u8]; }
        for k in home.iter().skip(1).copied().chain(0..pick.len()) {
            if co.iter().map(|i| p.parties[*i as usize].seats).sum::<u32>() > p.seats_total / 2 { break; }
            if !co.contains(&(k as u8)) { co.push(k as u8); }
        }
        p.government = Government { since: date, coalition: co.clone(), ..Default::default() };
        p.next_election = Some(date.plus(if free { 9 } else { 24 }));
        if matches!(regime, Regime::Presidential | Regime::SemiPresidential) { p.presidency = Some(Presidency { party: Some(co[0]), next: date.plus(9), term_months: 60, powers: if regime == Regime::Presidential { 0.75 } else { 0.5 }, veto_override: 0.667, ..Default::default() }); }
        if !free { p.ruler = Some(Ruler { born: date.year() - 55, clarity: 0.3, ..Default::default() }); }
    }
    setup::open(c, ctx, date);
    c.politics.legitimacy = (0.35 + 0.4 * ch.support + match ch.basis { Basis::Plebiscite => 0.1, Basis::Treaty | Basis::Consent => 0.05, _ => -0.05 }).clamp(0.2, 0.85);
    c.politics.stability = (0.3 + 0.35 * ch.support).clamp(0.2, 0.7);
}

fn shrink(w: &mut World, ch: &Change) {
    let mine: Vec<RegionId> = ch.moved.iter().map(|m| m.region).collect();
    let n = w.country(ch.from).politics.parties.len();
    let gone = votes(ch.moved.iter().map(|m| &w.country(ch.to).regions[m.now]), n);
    let c = w.country_mut(ch.from);
    let left = votes(c.regions.iter(), n);
    let p = &mut c.politics;
    let cut = ((p.seats_total as f64 * ch.people).round() as u32).min(p.seats_total.saturating_sub(5));
    let hold: Vec<f64> = p.parties.iter().enumerate().map(|(i, q)| q.seats as f64 * gone[i] / (gone[i] + left[i]).max(1e-9)).collect();
    let mut lost = largest(&hold, cut);
    for (q, k) in p.parties.iter().zip(&mut lost) { *k = (*k).min(q.seats); }
    let mut miss = cut - lost.iter().sum::<u32>();
    for (i, q) in p.parties.iter().enumerate() { let k = miss.min(q.seats - lost[i]); lost[i] += k; miss -= k; }
    for (q, k) in p.parties.iter_mut().zip(&lost) { q.seats -= k; }
    p.seats_total = p.parties.iter().map(|q| q.seats).sum();
    p.powers.governors.retain(|g| !mine.contains(&g.region));
    p.pledges.retain(|x| !matches!(x.what, PledgeKind::Region { region, .. } if mine.contains(&region)));
    for q in &mut p.parties { q.strongholds.retain(|s| !mine.contains(&s.0)); q.local.retain(|s| !mine.contains(&s.0)); }
    let hurt = match ch.basis { Basis::Conquest => 0.22, Basis::Declaration => 0.2, Basis::Treaty => 0.14, Basis::Consent => 0.08, Basis::Plebiscite => 0.05 } * (ch.people.sqrt() * 1.6).min(1.0);
    p.legitimacy = (p.legitimacy - hurt).max(0.05);
    let was = p.stability;
    p.stability = (was - 0.7 * hurt).max(0.05);
    p.capital = (p.capital * (1.0 - 1.5 * hurt)).max(0.0);
    p.pillars[0] = (p.pillars[0] - 0.8 * hurt).max(0.05);
    let fall = c.politics.stability - was;
    c.why.strike("stability", "why.land", Some(ch.cause), fall);
    support::update_approval(c);
}
fn wither(w: &mut World, ctx: &Ctx, ch: &Change) {
    let c = w.country(ch.from);
    let n = c.politics.parties.len();
    let left = votes(c.regions.iter(), n);
    let all = left.iter().sum::<f64>().max(1e-9);
    let dead: Vec<u8> = (0..n).filter(|i| { let q = &c.politics.parties[*i]; q.live() && left[*i] / all < 0.004 && q.seats == 0 }).map(|i| i as u8).collect();
    let mut live = c.politics.parties.iter().filter(|q| q.live()).count();
    for i in dead { if live <= 2 { break; } crate::parties::retire(w, ctx.data, ch.from, i, None); live -= 1; }
}

fn receive(w: &mut World, ctx: &Ctx, ch: &Change) {
    let date = ch.date;
    let old = w.country(ch.from).politics.clone();
    let fresh: Vec<usize> = ch.moved.iter().map(|m| m.now).collect();
    let n0 = old.parties.len();
    let brought = votes(ch.moved.iter().map(|m| &w.country(ch.to).regions[m.now]), n0);
    let all = brought.iter().sum::<f64>().max(1e-9);
    let ids: Vec<RegionId> = ch.moved.iter().map(|m| m.region).collect();
    let c = w.country_mut(ch.to);
    let whole = c.regions.iter().map(|r| r.pop.total()).sum::<f64>().max(1e-9);
    let part = fresh.iter().map(|i| c.regions[*i].pop.total()).sum::<f64>() / whole;
    let rest: Vec<RegionId> = c.regions.iter().map(|r| r.id).filter(|r| !ids.contains(r)).collect();
    let open = c.politics.regime.democratic() && part > 0.03;
    let mut order: Vec<usize> = (0..n0).filter(|i| old.parties[*i].live() && brought[*i] / all > 0.15).collect();
    order.sort_by(|a, b| brought[*b].total_cmp(&brought[*a]).then(a.cmp(b)));
    let mut heirs: Vec<(usize, usize)> = vec![];
    for i in order.into_iter().take(if ch.ended { 3 } else { 2 }) {
        if !open || !crate::parties::room(&c.politics, ctx.data) { break; }
        let q = &old.parties[i];
        let mut st: Vec<(RegionId, f64)> = ids.iter().map(|r| (*r, 0.6)).collect();
        st.extend(rest.iter().map(|r| (*r, -3.0)));
        heirs.push((i, c.politics.parties.len()));
        c.politics.parties.push(Party { name_pl: q.name_pl.clone(), name_en: q.name_en.clone(), short: q.short.clone(), color: q.color.clone(), views: q.views, core: q.core, cohesion: q.cohesion, funds: q.funds * 0.5, organisation: q.organisation, issues: q.issues.clone(), strongholds: st, relation: -0.1, founded: Some(date), origin: Origin { kind: "regional".into(), region: Some(ids[0]), cause: Some(ch.cause), ..Default::default() }, ..Default::default() });
    }
    let n = c.politics.parties.len();
    for (i, q) in c.politics.parties.iter_mut().enumerate() {
        if heirs.iter().any(|h| h.1 == i) { continue; }
        let foreign = q.strongholds.iter().filter(|s| s.1 < -1.0).count() * 2 > rest.len().max(1);
        if foreign { for r in &ids { q.strongholds.push((*r, -5.0)); } }
    }
    for r in &mut c.regions { for g in &mut r.groups { g.party_support.resize(n, 0.0); if ids.contains(&r.id) { g.party_support.iter_mut().for_each(|x| *x = 0.0); } } }
    if heirs.is_empty() { support::settle(c); } else {
        let want: Vec<(usize, f64)> = heirs.iter().map(|(i, k)| (*k, (0.7 * part * brought[*i] / all).max(0.002))).collect();
        support::fit(c, &want);
        let pull = support::pulls(&c.politics);
        let Country { politics, regions, .. } = c;
        for i in &fresh { let r = &mut regions[*i]; for (k, g) in r.groups.iter_mut().enumerate() { let mut b = std::mem::take(&mut g.party_support); support::target(politics, &pull, g, k, r.id, &mut b); g.party_support = b; } }
    }
    let v = votes(fresh.iter().map(|i| &c.regions[*i]), n);
    let p = &mut c.politics;
    let extra = (p.seats_total as f64 * part / (1.0 - part).max(0.05)).round().min(700.0) as u32;
    if p.seats_total > 0 && extra > 0 && p.regime != Regime::AbsoluteMonarchy {
        for (q, k) in p.parties.iter_mut().zip(largest(&v, extra)) { q.seats += k; }
        p.seats_total += extra;
    }
    if !p.powers.governors.is_empty() {
        for (k, i) in fresh.iter().enumerate() {
            let r = &c.regions[*i];
            let mine = votes(std::iter::once(r), n);
            let party = (0..n).filter(|x| p.parties[*x].live()).max_by(|a, b| mine[*a].total_cmp(&mine[*b]).then(b.cmp(a))).unwrap_or(0) as u8;
            p.powers.governors.push(Governor { region: r.id, party, person: None, relation: if p.governing(party) { 0.3 } else { -0.2 }, next: date.plus(18 + k as i32), refuses: vec![], forced: None });
        }
    }
    let gain = (part * 2.0).min(0.12);
    p.legitimacy = (p.legitimacy + if ch.basis == Basis::Conquest { 0.5 * gain } else { gain }).min(1.0);
    p.capital = (p.capital + 8.0 * gain / 0.12).min(100.0);
    support::polls(c);
    support::update_approval(c);
    let _ = ctx;
}

fn handed(w: &mut World, ch: &Change) {
    let c = w.country(ch.from);
    let mut list = c.politics.delivery.list.clone();
    let digital = c.politics.delivery.digital;
    let c = w.country_mut(ch.to);
    for r in &mut list {
        let law = r.law;
        r.steps.retain(|s| !matches!(s, RollStep::Measure { .. }) || c.measures.iter().any(|m| m.cause == law));
        (r.envoy, r.stolen, r.theft, r.gossip, r.priority) = (None, 0.0, 0.0, 0.0, false);
    }
    list.retain(|r| !r.steps.is_empty());
    c.politics.delivery = Delivery { list, digital, wound: 0.15, ..Default::default() };
}
fn crises(w: &mut World, ch: &Change) {
    for c in &mut w.countries {
        let me = c.id;
        let book = &mut c.politics.crisis;
        let Some(o) = &mut book.open else { continue };
        if ch.ended && o.foe == Some(ch.from) { o.foe = Some(ch.to); }
        if o.foe == Some(me) || me == ch.from && o.region.is_some_and(|r| ch.has(r)) { book.open = None; }
    }
}

pub fn change(w: &mut World, ctx: &Ctx, ch: &Change) {
    if ch.founded { found(w, ctx, ch); handed(w, ch); } else { receive(w, ctx, ch); }
    crises(w, ch);
    if ch.ended {
        let p = &mut w.country_mut(ch.from).politics;
        p.parties.iter_mut().for_each(|q| q.seats = 0);
        p.seats_total = 0;
        p.next_election = None;
        p.bills.clear();
        p.pledges.clear();
        p.forming = None;
        p.plot = None;
        p.emergency = None;
        p.powers = Powers::default();
        p.delivery = Delivery::default();
        p.succession = Succession::default();
        p.crisis.open = None;
        p.crisis.coup = false;
        return;
    }
    shrink(w, ch);
    wither(w, ctx, ch);
    support::polls(w.country_mut(ch.from));
}
