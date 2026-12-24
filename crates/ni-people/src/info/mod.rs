pub mod acts;
pub mod book;
pub mod borders;
pub mod facts;
pub mod minds;
pub mod moves;
pub mod rise;
pub mod spread;
pub mod view;
pub use acts::{actions, apply, owns, preview};
use ni_core::prelude::*;

pub fn fit(w: &mut World, d: &GameData) {
    let n = w.countries.len();
    w.info.lands.resize_with(n, InfoLand::default);
    if w.info.near.len() != n { w.info.near = book::near(d); w.info.near.resize_with(n, Vec::new); }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    if w.info.calm { return; }
    fit(w, ctx.data);
    let here = facts::all(w, ctx.data);
    let settle = !w.info.ready;
    if settle {
        w.info.ready = true;
        w.info.seen = w.events.len() as u32;
        rise::seed(w, ctx, &here);
        for _ in 0..18 { spread::step(w, ctx, &here, &Default::default()); }
    }
    let push = moves::month(w, ctx, &here);
    rise::month(w, ctx, &here);
    rise::travel(w, ctx, &here);
    spread::step(w, ctx, &here, &push);
    moves::hushed(w, ctx, &here);
    rise::tell(w, &here);
    rise::sweep(w);
    spread::publish(w, ctx, &here, settle);
}
