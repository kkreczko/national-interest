use crate::{arsenal, book::*, front, nuclear, raise, staff, upkeep};
use ni_core::prelude::*;

fn loyal(w: &World, a: CountryId, u: &Unit, corps: Option<PersonId>) -> f64 {
    u.commander.or(corps).and_then(|p| w.people.get(p.i())).map_or(0.15, |p| if p.country != a { -0.8 } else { p.opinion_of(cref(a)) + 0.3 * (p.traits.loyalty - 0.5) })
}
fn enroll(c: &mut Country, mut u: Unit, home: RegionId) {
    u.id = raise::unit_id(c);
    u.number = 1 + c.forces.units.iter().filter(|x| x.arm == u.arm).map(|x| x.number).max().unwrap_or(0);
    u.sector = None;
    u.battle = None;
    u.goal = None;
    u.travel = 0.0;
    u.corps = u16::MAX;
    if u.duty != Duty::Forming { u.duty = Duty::Reserve; }
    if !c.regions.iter().any(|r| r.id == u.region) { u.region = home; }
    c.forces.units.push(u);
}
fn pour(to: &mut Forces, from: &mut Forces, k: f64) {
    for i in 0..8 {
        let n = from.stock[i] * k;
        let sum = to.stock[i] + n;
        if sum > 0.0 { to.stock_year[i] = (to.stock_year[i] * to.stock[i] + from.stock_year[i] * n) / sum; }
        to.stock[i] = sum;
        from.stock[i] -= n;
    }
    for (a, b) in [(&mut to.other, &mut from.other), (&mut to.other_gear, &mut from.other_gear), (&mut to.pool, &mut from.pool), (&mut to.reservists, &mut from.reservists), (&mut to.ammo, &mut from.ammo), (&mut to.wounded, &mut from.wounded), (&mut to.raw[0], &mut from.raw[0])] { let n = *b * k; *a += n; *b -= n; }
    to.school.resize(4, 0.0);
    for (a, b) in to.school.iter_mut().zip(from.school.iter_mut()) { let n = *b * k; *a += n; *b -= n; }
}

fn planes(w: &mut World, ch: &Change, old: &mut Forces, seat: RegionId, home: Option<RegionId>, merged: bool, k: f64) {
    let coast = |w: &World, c: CountryId| w.country(c).regions.iter().filter(|r| r.coastal && r.occupied_by.is_none()).max_by(|x, y| x.pop.total().total_cmp(&y.pop.total()).then(y.id.cmp(&x.id))).map(|r| r.id);
    let (mine, theirs) = (coast(w, ch.to), coast(w, ch.from));
    let all: f64 = old.wings.iter().map(|x| x.planes).sum();
    let hulls: f64 = old.fleets.iter().map(|f| f.ships.iter().sum::<f64>()).sum();
    let (mut got, mut sunk) = (0.0, 0.0);
    let mut keep = vec![];
    for mut x in std::mem::take(&mut old.wings) {
        let here = ch.has(x.base);
        if merged || ch.founded && here && got + 0.5 * x.planes <= all * k {
            got += x.planes;
            let c = w.country_mut(ch.to);
            x.id = raise::unit_id(c);
            x.number = 1 + c.forces.wings.iter().filter(|y| y.craft == x.craft).map(|y| y.number).max().unwrap_or(0);
            if !here { x.base = seat; }
            if !merged { x.ready *= 0.6; }
            (x.task, x.war, x.manual) = (Sortie::Rest, None, false);
            c.forces.wings.push(x);
        } else { if here { x.base = home.unwrap_or(seat); x.manual = false; } keep.push(x); }
    }
    old.wings = keep;
    let mut keep = vec![];
    for mut f in std::mem::take(&mut old.fleets) {
        let (here, size) = (ch.has(f.port), f.ships.iter().sum::<f64>());
        let stuck = here && theirs.is_none();
        if let Some(port) = mine.filter(|_| merged || ch.founded && here && (stuck || sunk + 0.5 * size <= hulls * k)) {
            sunk += size;
            let c = w.country_mut(ch.to);
            f.id = raise::unit_id(c);
            f.number = 1 + c.forces.fleets.iter().map(|y| y.number).max().unwrap_or(0);
            if !here { f.port = port; }
            (f.mission, f.war, f.manual, f.sea) = (SeaTask::Port, None, false, None);
            c.forces.fleets.push(f);
        } else if !merged { if here { match theirs { Some(p) => { f.port = p; f.manual = false; f.sea = None; } None => continue } } keep.push(f); }
    }
    old.fleets = keep;
    let c = w.country_mut(ch.to);
    for i in 0..5 { let q = old.stores[i] * k; c.forces.stores[i] += q; old.stores[i] -= q; }
    if merged {
        c.forces.yard.append(&mut old.yard);
        let (a, b) = (&mut c.forces.arsenal, &old.arsenal);
        if b.material > a.material { *a = b.clone(); } else { a.work = a.work.max(b.work); }
    }
}

pub fn change(w: &mut World, ctx: &Ctx, ch: &Change) {
    let b = book(ctx.data);
    let (a, to) = (ch.from, ch.to);
    let (home, seat) = (w.country(a).capital, w.country(to).capital);
    let merged = ch.ended && !matches!(ch.basis, Basis::Conquest);
    let k = if merged { 1.0 } else if ch.founded { (ch.army * ch.people).clamp(0.0, 0.9) } else { 0.0 };
    let (mut leave, stay): (Vec<Unit>, Vec<Unit>) = if merged { (std::mem::take(&mut w.country_mut(a).forces.units), vec![]) } else if ch.founded {
        let c = w.country(a);
        let men: f64 = c.forces.units.iter().map(|u| u.men).sum();
        let chief = |u: &Unit| c.forces.corps.iter().find(|q| q.id == u.corps).and_then(|q| q.commander);
        let mut order: Vec<(f64, usize)> = c.forces.units.iter().enumerate().map(|(i, u)| (loyal(w, a, u, chief(u)) - if ch.has(u.region) { 0.9 } else { 0.0 } + if matches!(u.duty, Duty::Front) { 0.8 } else { 0.0 }, i)).collect();
        order.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        let (mut got, mut pick) = (0.0, vec![]);
        for (s, i) in order { let u = &c.forces.units[i]; if got + 0.5 * u.men > men * k || s > 0.6 { continue; } got += u.men; pick.push(i); }
        let all = std::mem::take(&mut w.country_mut(a).forces.units);
        let (x, y): (Vec<_>, Vec<_>) = all.into_iter().enumerate().partition(|(i, _)| pick.contains(i));
        (x.into_iter().map(|x| x.1).collect(), y.into_iter().map(|x| x.1).collect())
    } else { (vec![], std::mem::take(&mut w.country_mut(a).forces.units)) };
    w.country_mut(a).forces.units = stay;
    let mut old = std::mem::take(&mut w.country_mut(a).forces);
    let (ma, share) = (w.country(a).military.clone(), k);
    if ch.founded {
        let f = &mut w.country_mut(to).forces;
        *f = Forces { ready: true, armed: true, scale: old.scale, fuel: old.fuel, norm: 1.0, arsenal: Arsenal { legs: old.arsenal.legs, growth: old.arsenal.growth, doctrine: Doctrine::NoFirstUse, ..Default::default() }, shelter: old.shelter, ..Default::default() };
        let m = &mut w.country_mut(to).military;
        *m = Military { training: ma.training, morale: (ma.morale + 0.25 * (ch.support - 0.4)).clamp(0.2, 0.95), readiness: 0.6 * ma.readiness, supplies: ma.supplies, regular: ma.regular * share, spend0: ma.spend0, ..Default::default() };
    }
    if share > 0.0 {
        let f = &mut w.country_mut(to).forces;
        pour(f, &mut old, share);
        for mut u in leave.drain(..) { if ch.founded { u.org *= 0.6; u.morale = (u.morale + 0.2 * (ch.support - 0.4)).clamp(0.15, 1.0); if u.commander.is_some_and(|p| w.people.get(p.i()).is_none_or(|p| p.country != to)) { u.commander = None; } } enroll(w.country_mut(to), u, seat); }
        let m = &mut w.country_mut(to).military;
        if merged { m.regular += ma.regular; m.nukes += ma.nukes; m.nuke_reliability = m.nuke_reliability.max(ma.nuke_reliability); m.nuke_program = m.nuke_program.max(ma.nuke_program); m.tested = m.tested.max(ma.tested); }
    }
    let left = w.country(a).regions.iter().find(|r| r.id == home).or(w.country(a).regions.first()).map(|r| r.id);
    planes(w, ch, &mut old, seat, left, merged, share);
    let source = w.country_mut(a);
    if ch.ended {
        source.forces = Forces { ready: true, armed: true, ..Default::default() };
        source.military = Military { spend0: ma.spend0, ..Default::default() };
    } else {
        source.forces = old;
        source.military.regular *= 1.0 - share;
        for u in &mut source.forces.units {
            if ch.has(u.region) { u.region = home; u.goal = None; u.travel = 0.0; if u.duty == Duty::Moving { u.duty = Duty::Reserve; } }
            if u.goal.is_some_and(|g| ch.has(g)) { u.goal = None; u.travel = 0.0; u.duty = Duty::Reserve; }
        }
        raise::organize(source);
    }
    let c = w.country_mut(to);
    raise::organize(c);
    if ch.founded && c.forces.units.iter().map(|u| u.men).sum::<f64>() < 400.0 {
        let n = (c.population() * 0.6).clamp(200.0, 40_000.0);
        c.forces.other += n;
        c.military.regular = c.military.regular.max(n);
        for _ in 0..((n / 6000.0).round() as usize).clamp(1, 4) { upkeep::raise_new(c, &b, Arm::Infantry, seat, false, ch.date.year()); }
    }
    let gone: Vec<RegionId> = ch.moved.iter().filter(|m| w.region(m.region).occupied_by.is_none()).map(|m| m.region).collect();
    w.warfare.occupations.retain(|o| !gone.contains(&o.region));
    for r in &gone { w.warfare.gains.remove(r); }
    if ch.ended {
        w.warfare.puppets.retain(|p| p.country != a);
        for p in &mut w.warfare.puppets { if p.master == a { p.master = to; } }
        w.warfare.puppets.retain(|p| p.country != p.master);
        w.warfare.occupations.iter_mut().filter(|o| o.by == a).for_each(|o| o.by = to);
        w.warfare.lines.values_mut().filter(|l| l.by == a).for_each(|l| l.by = to);
        for c in &mut w.countries { for r in &mut c.regions { if r.occupied_by == Some(a) { r.occupied_by = Some(to); } } }
        let own: Vec<RegionId> = w.country(to).regions.iter().filter(|r| r.occupied_by == Some(to)).map(|r| r.id).collect();
        for r in own { w.region_mut(r).occupied_by = None; w.warfare.occupations.retain(|o| o.region != r); }
    }
    if ch.ended {
        w.warfare.campaigns.retain(|x| x.by != a && x.foe != a);
        w.warfare.sieges.retain(|x| x.by != a && x.country != a);
        w.warfare.ladders.retain(|x| x.who != a && x.foe != a);
        for g in &mut w.warfare.gates { if g.by == a { g.by = to; } }
    }
    front::rebuild(w, &b);
    front::measure(w, &b);
    staff::appoint(w);
    for c in [a, to] { w.country_mut(c).forces.seen.clear(); nuclear::publish(w.country_mut(c)); if w.country(c).alive() { let n = w.diplomacy.treaties.iter().filter(|t| t.kind == TreatyKind::BasingRights && t.members.contains(&c)).count() as f64; let v = arsenal::projection(w.country(c), n); w.country_mut(c).military.projection = v; } upkeep::publish(w.country_mut(c), &b, 0.0); }
}
