use crate::rules::{Rules, rules};
use crate::{attitude, make};
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

fn party_map(w: &World, a: CountryId, b: CountryId) -> BTreeMap<u8, u8> {
    let (x, y) = (&w.country(a).politics.parties, &w.country(b).politics.parties);
    x.iter().enumerate().filter_map(|(i, p)| y.iter().position(|q| q.short == p.short && q.name_en == p.name_en && q.dissolved.is_none()).map(|k| (i as u8, k as u8))).collect()
}
fn bound(x: &Person, a: CountryId, kept: &[FirmId]) -> bool {
    match x.employer { Some(E::Firm(f)) => f.country() == a && kept.contains(&f), Some(E::Agency(..)) | Some(E::Media(..)) => true, _ => false }
}
fn stays_with_state(x: &Person, a: CountryId, ch: &Change, rs: &'static Rules) -> bool {
    let rule = &rs.territory;
    let tie = x.opinion_of(E::Country(a)) + rule.stay[0] * x.traits.loyalty + rule.stay[1] * x.views[3].max(0.0);
    let need = match ch.basis { Basis::Conquest => rule.stay_from[0], Basis::Declaration => rule.stay_from[1], _ => rule.stay_from[2] };
    tie - rule.stay_fear[0] * x.fear.min(rule.stay_fear[1]) > need && x.influence > rule.stay_influence
}
fn national(x: &Person) -> bool { x.office.is_some_and(|o| o != Office::OppositionLeader) || x.roles.first().is_some_and(|r| matches!(r, Role::Spy | Role::Diplomat | Role::Royal | Role::Senator)) }

fn move_media(w: &mut World, a: CountryId, b: CountryId, rs: &'static Rules) {
    let rule = &rs.territory;
    let list = std::mem::take(&mut w.country_mut(a).media);
    let base = w.country(b).media.len();
    let room = rule.outlets.saturating_sub(base);
    let map: BTreeMap<u8, u8> = (0..list.len().min(room)).map(|i| (i as u8, (base + i) as u8)).collect();
    for mut m in list.into_iter().take(room) { m.reach *= rule.moved_reach; w.country_mut(b).media.push(m); }
    let fix = |e: &mut E| match *e { E::Media(c, i) if c == a => { *e = map.get(&i).map_or(E::Country(b), |k| E::Media(b, *k)); } _ => {} };
    for t in &mut w.ties.list { fix(&mut t.from); fix(&mut t.to); }
    w.ties.reindex();
    for p in &mut w.people { if let Some(e) = &mut p.employer { fix(e); } }
}

pub fn change(w: &mut World, ctx: &Ctx, ch: &Change) {
    let rs = rules(ctx.data);
    let rule = &rs.territory;
    let (a, b, date) = (ch.from, ch.to, ch.date);
    let map = party_map(w, a, b);
    let new_firms: Vec<FirmId> = w.country(b).firms.iter().map(|f| f.id).collect();
    let old_firms: Vec<FirmId> = w.country(a).firms.iter().filter(|f| !f.bankrupt).map(|f| f.id).collect();
    let forced = matches!(ch.basis, Basis::Conquest | Basis::Declaration);
    if ch.ended { move_media(w, a, b, rs); }
    let (mut go, mut flee, mut exile) = (vec![], vec![], vec![]);
    let office = |x: &Person| x.office.is_some_and(|o| matches!(o, Office::HeadOfState | Office::HeadOfGovernment | Office::Foreign | Office::Defense));
    for x in w.people.iter().filter(|x| x.country == a && x.status != LifeStatus::Dead) {
        if ch.ended { if forced && (office(x) || x.id == w.country(a).politics.government.leader) { exile.push(x.id); } else { go.push(x.id); } continue; }
        let works = matches!(x.employer, Some(E::Firm(f)) if new_firms.contains(&f));
        let lives = x.region.is_some_and(|r| ch.has(r));
        if works && !x.region.is_some_and(|r| !ch.has(r)) { go.push(x.id); continue; }
        if !lives { continue; }
        if national(x) || bound(x, a, &old_firms) && !works || forced && stays_with_state(x, a, ch, rs) { flee.push(x.id); } else { go.push(x.id); }
    }
    let home = w.country(a).capital;
    let gone_office: Vec<PersonId> = go.iter().copied().filter(|p| w.person(*p).office.is_some()).collect();
    w.country_mut(a).politics.offices.retain(|o| !gone_office.contains(&o.1));
    for p in &flee {
        let x = w.person_mut(*p);
        x.region = Some(home);
        x.stress = (x.stress + if forced { rule.moved_stress[0] } else { rule.moved_stress[1] }).min(1.0);
        if forced { x.wealth *= rule.driven_wealth; attitude::remember(x, Memory { args: args! {"country" => E::Country(b)}, cause: Some(ch.cause), ..Memory::new(date, E::Country(b), rule.driven_feel, "memory.lost_home") }, rs); }
    }
    for p in &go {
        let party = w.person(*p).party.and_then(|i| map.get(&i).copied());
        let was = w.person(*p).party;
        if let Some(i) = was {
            match party { Some(k) => { w.ties.retarget(E::Person(*p), E::Party(b, k), |t| t.kind == TieKind::Member && t.to == E::Party(a, i)); } None => { w.ties.cut(E::Person(*p), |t| t.kind == TieKind::Member && t.to == E::Party(a, i)); } }
        }
        let foreign = w.person(*p).opinion_of(E::Country(b));
        let x = w.person_mut(*p);
        x.country = b;
        x.office = None;
        x.party = party;
        x.roles.retain(|r| !matches!(r, Role::Mp | Role::Minister | Role::Senator | Role::Governor));
        if x.roles.is_empty() { x.roles.push(Role::Politician); }
        if let Some(E::Agency(c, i)) = x.employer && c == a { x.employer = Some(E::Agency(b, i)); }
        if let Some(E::Media(c, _)) = x.employer && c == a && !ch.ended { x.employer = None; }
        let glad = match ch.basis { Basis::Plebiscite => rule.glad[0], Basis::Consent => rule.glad[1], Basis::Treaty => rule.glad[2], Basis::Declaration => rule.glad[3], Basis::Conquest => rule.glad[4] } + if ch.founded { rule.glad[5] } else { 0.0 } + rule.glad[6] * foreign - rule.glad[7] * x.views[3] * if ch.founded { -1.0 } else { 1.0 };
        let key = if ch.founded { if glad > 0.0 { "memory.new_state" } else { "memory.torn_away" } } else if glad > 0.0 { "memory.liberated" } else { "memory.annexed" };
        attitude::remember(x, Memory { args: args! {"country" => E::Country(b), "from" => E::Country(a)}, cause: Some(ch.cause), ..Memory::new(date, E::Country(b), glad.clamp(rule.glad_most[0], rule.glad_most[1]), key) }, rs);
        let roster = &mut w.country_mut(a).politics.roster;
        roster.remove(p);
        if let Some(k) = party { w.country_mut(b).politics.roster.insert(*p, k); }
    }
    for p in &exile { let x = w.person_mut(*p); x.status = LifeStatus::Exiled; x.region = None; x.office = None; }
    let politics = &mut w.country_mut(a).politics;
    let missing = |p: &Option<PersonId>| p.is_some_and(|p| go.contains(&p));
    for q in &mut politics.parties { if missing(&q.leader) { q.leader = None; q.leader_name.clear(); } }
    if let Some(p) = &mut politics.presidency && missing(&p.person) { p.person = None; }
    if let Some(p) = &mut politics.ruler && missing(&p.person) { p.person = None; }
    let next = &mut politics.succession;
    if missing(&next.blessed) { next.blessed = None; next.backing *= rule.backing; }
    if missing(&next.testament) { next.testament = None; }
    if next.acting.as_ref().is_some_and(|x| missing(&x.who)) { next.acting = None; }
    if let Some(r) = &mut next.regency { r.council.retain(|x| !go.contains(x)); }
    if let Some(t) = &mut next.contest { t.rivals.retain(|x| !go.contains(&x.person)); }
    if let Some(r) = &mut politics.ruler && r.heir.as_ref().is_some_and(|h| missing(&h.person)) { r.heir = None; }
    for r in &mut politics.delivery.list { if missing(&r.envoy) { r.envoy = None; } }
    if let Some(k) = &mut politics.powers.court { for j in &mut k.judges { if missing(&j.person) { j.person = None; } } }
    for g in &mut politics.powers.governors { if missing(&g.person) { g.person = None; } }
    if let Some(p) = &mut politics.plot { p.members.retain(|x| !go.contains(x)); }
    for c in [a, b] { for m in &mut w.country_mut(c).media { m.journalists.retain(|j| c == b || !go.contains(j)); } }
    if ch.founded {
        let mut used: Vec<PersonId> = vec![];
        for i in 0..w.country(b).politics.parties.len() {
            let v = w.country(b).politics.parties[i].views;
            let best = go.iter().copied().filter(|p| { let x = w.person(*p); !used.contains(p) && x.active() && x.party == Some(i as u8) && x.age(date) < rule.minister_age && x.roles.contains(&Role::Politician) }).max_by(|p, q| { let f = |p: &PersonId| { let x = w.person(*p); x.influence - view_distance(&x.views, &v) }; f(p).total_cmp(&f(q)).then(q.cmp(p)) });
            if let Some(p) = best { used.push(p); let (n, f) = { let x = w.person(p); (x.name(), x.female) }; let q = &mut w.country_mut(b).politics.parties[i]; (q.leader, q.leader_name, q.leader_female) = (Some(p), n, f); }
        }
        let t = make::service_target(w, ctx.data, b);
        let s = &mut w.country_mut(b).services;
        (s.foreign, s.counter, s.cyber, s.loyalty) = (rule.service[0] * t[0], rule.service[1] * t[1], rule.service[2] * t[2], rule.service[3]);
        s.points_gain = rule.service_gain;
        s.points = rule.service_points;
    }
    for g in &mut w.gangs { if g.home == a && ch.ended { g.home = b; } for x in &mut g.presence { if x.0 == a && ch.ended { x.0 = b; } } let mut seen = vec![]; g.presence.retain(|x| { let ok = !seen.contains(&x.0); seen.push(x.0); ok }); if ch.founded && let Some(v) = g.presence.iter().find(|x| x.0 == a).map(|x| x.1) { g.presence.push((b, v)); } }
    if ch.ended {
        let s = w.country(a).services.clone();
        let y = &mut w.country_mut(b).services;
        y.points += rule.merged[0] * s.points;
        y.foreign = y.foreign.max(rule.merged[1] * s.foreign);
        for (v, u) in y.intel.iter_mut().zip(&s.intel) { *v = v.max(rule.merged_intel * u); }
        for o in &mut w.ops { if (o.actor == a || o.target == E::Country(a)) && matches!(o.status, OpStatus::Preparing | OpStatus::Running) { o.status = OpStatus::Aborted; } }
        for t in &mut w.talks { if t.country == a { t.closed = true; } }
        w.country_mut(a).services.pressure = Default::default();
    }
    w.ties.retain(|t| !(matches!(t.to, E::Party(c, _) if c == a) && t.kind == TieKind::Member && matches!(t.from, E::Person(p) if go.contains(&p))));
    if ch.founded { let rng = ctx.rng("people.found", b.0 as u64); make::fill(w, ctx.data, b, rng, true); }
    let sour = rule.sour[0] * (ch.people.sqrt() * rule.sour[1]).min(1.0) * match ch.basis { Basis::Conquest | Basis::Declaration => 1.0, Basis::Treaty => rule.sour[2], Basis::Consent => rule.sour[3], Basis::Plebiscite => rule.sour[4] };
    let leader = w.country(a).politics.government.leader;
    if !ch.ended && sour > rule.sour_least {
        let elite: Vec<PersonId> = w.people.iter().filter(|x| x.country == a && x.active() && x.influence > rule.sour_influence).map(|x| x.id).collect();
        for p in elite {
            let x = w.person_mut(p);
            let k = sour * (rule.sour_by[0] + rule.sour_by[1] * x.views[3].max(0.0) + rule.sour_by[2] * x.views[2].max(0.0));
            attitude::remember(x, Memory { args: args! {"country" => E::Country(b), "region" => E::Region(ch.moved[0].region)}, cause: Some(ch.cause), ..Memory::new(date, E::Country(b), -k.min(rule.sour_most), "memory.territory_lost") }, rs);
            if p != leader && ch.basis != Basis::Conquest { attitude::remember(x, Memory { args: args! {"region" => E::Region(ch.moved[0].region)}, cause: Some(ch.cause), ..Memory::new(date, E::Person(leader), -rule.gave * k, "memory.gave_land") }, rs); }
        }
    }
    if !ch.founded {
        let elite: Vec<PersonId> = w.people.iter().filter(|x| x.country == b && x.active() && x.influence > rule.won_influence && !go.contains(&x.id)).map(|x| x.id).collect();
        let lead = w.country(b).politics.government.leader;
        for p in elite { if p == lead { continue; } let x = w.person_mut(p); let k = rule.won[0] + rule.won[1] * x.views[3]; if k > rule.won[2] { attitude::remember(x, Memory { args: args! {"region" => E::Region(ch.moved[0].region)}, cause: Some(ch.cause), ..Memory::new(date, E::Person(lead), k.min(rule.won[3]), "memory.won_land") }, rs); } }
    }
    let govs: Vec<_> = w.slots().map(|c| attitude::gov(w, c, rs)).collect();
    attitude::refresh_all(w, &govs, rs);
}
