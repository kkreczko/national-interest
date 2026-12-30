pub mod acts;
pub mod book;
pub mod borders;
pub mod facts;
pub mod minds;
pub mod moves;
pub mod rise;
pub mod spread;
pub mod view;
use crate::rules::rules;
pub use acts::{actions, apply, owns, preview};
use ni_core::prelude::*;

pub fn fit(w: &mut World, d: &GameData) {
    let n = w.countries.len();
    w.info.lands.resize_with(n, InfoLand::default);
    if w.info.near.len() != n { w.info.near = book::near(d); w.info.near.resize_with(n, Vec::new); }
}

fn begin(w: &mut World, ctx: &Ctx, here: &[facts::Here]) {
    w.info.ready = true;
    w.info.seen = w.events.len() as u32;
    rise::seed(w, ctx, here);
    for _ in 0..18 { spread::step(w, ctx, here, &Default::default()); }
}
pub fn opening(w: &mut World, ctx: &Ctx) {
    if w.info.calm { return; }
    fit(w, ctx.data);
    if w.info.ready { return; }
    let here = facts::all(w, ctx.data);
    begin(w, ctx, &here);
    spread::publish(w, ctx, &here, true);
}
pub fn month(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    if w.info.calm { return; }
    fit(w, ctx.data);
    let here = facts::all(w, ctx.data);
    let settle = !w.info.ready;
    if settle { begin(w, ctx, &here); }
    let push = moves::month(w, ctx, &here);
    rise::month(w, ctx, &here);
    rise::travel(w, ctx, &here);
    spread::step(w, ctx, &here, &push);
    moves::hushed(w, ctx, &here);
    rise::tell(w, &here, rs);
    rise::sweep(w, rs);
    spread::publish(w, ctx, &here, settle);
}
