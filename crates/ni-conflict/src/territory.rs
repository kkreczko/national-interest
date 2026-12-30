use crate::{rules::rules, ends, facts};
use ni_core::prelude::*;

pub fn change(w: &mut World, ctx: &Ctx, ch: &Change) {
    let rule = rules(ctx.data);
    let (a, b) = (ch.from, ch.to);
    if ch.founded {
        if let Some(v) = w.conflict.excluded.get(&a).copied() { w.conflict.excluded.insert(b, v * rule.territory.excluded); }
        let near = facts::neighbours(w);
        w.conflict.origin.remove(&b);
        facts::remember(rule, w, &near);
        ends::founded(w, ctx, ch);
    }
    for i in 0..w.conflict.movements.len() {
        let m = w.conflict.movements[i].clone();
        if !m.alive() || m.phase == Course::State { continue; }
        if ch.ended && m.foe == Some(a) { w.conflict.movements[i].foe = Some(b); }
        if m.home != a { continue; }
        let (gone, stay): (Vec<Base>, Vec<Base>) = m.bases.iter().cloned().partition(|x| ch.has(x.region));
        if gone.is_empty() && !ch.ended { continue; }
        if !stay.is_empty() && !ch.ended { w.conflict.movements[i].bases = stay; continue; }
        let old = w.country_mut(a);
        let left = old.econ.ledger.balance(m.acc);
        let gov = old.econ.gov;
        old.econ.ledger.pay(m.acc, gov, left, Flow::Other);
        let acc = w.country_mut(b).econ.ledger.open(AccKind::Gang, false);
        let x = &mut w.conflict.movements[i];
        x.home = b;
        x.acc = acc;
        x.backing.retain(|k| k.country != b);
        if x.foe == Some(b) { x.foe = None; }
        if m.band == Band::Separatist && !ch.basis.lawful() { x.fighters *= rule.territory.fighters; }
    }
    if ch.ended { w.conflict.stances.remove(&a); }
    let moved: Vec<RegionId> = ch.moved.iter().map(|m| m.region).collect();
    for q in &mut w.conflict.disputes {
        if q.region.is_some_and(|r| moved.contains(&r)) && q.holder == a { q.holder = b; }
        if ch.ended { if q.by == a { q.by = b; } if q.holder == a { q.holder = b; } }
    }
    w.conflict.disputes.retain(|q| q.by != q.holder);
}
