use crate::{government, laws, parliament::{self, Sponsor}, powers::president};
use ni_core::prelude::*;

#[derive(serde::Deserialize)]
struct Rules { capital: f64, backing: f64, trust: f64, part: f64, loud: f64 }
fn rules(d: &GameData) -> &'static Rules {
    d.table(|d| {
        let mut v = d.extra("politics/amend_rules.json").expect("data/politics/amend_rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/politics/amend_rules.json does not hold every rule of an amendment")
    })
}
pub fn price(d: &GameData) -> f64 { rules(d).capital }

pub struct Odds { pub yes: u32, pub needed: u32, pub signs: Option<bool> }
pub fn odds(w: &World, ctx: &Ctx, c: CountryId, b: &Bill) -> Odds {
    let touched = ctx.exposure(w, c, &b.ops);
    let f = parliament::forecast(w, ctx.data, c, &b.ops, Sponsor::of(b), &b.support, &touched);
    let against = Sponsor { government: -rules(ctx.data).backing, ..Sponsor::of(b) };
    let signs = president::signature(w, ctx.data, c, &b.ops, &against, &b.support, &touched, &f).map(|s| s.signs);
    Odds { yes: f.yes, needed: f.needed, signs }
}

fn partly(c: &Country, data: &GameData, op: &LawOp, part: f64) -> Option<LawOp> {
    let LawOp::SetPolicy { policy, value } = op else { return None };
    let old = c.enacted(data, data.find_policy(policy)?);
    Some(LawOp::SetPolicy { policy: policy.clone(), value: old + (value - old) * part })
}
pub fn softened(c: &Country, data: &GameData, ops: &[LawOp], struck: &[usize]) -> Vec<LawOp> {
    let part = rules(data).part;
    ops.iter().enumerate().filter_map(|(i, op)| if struck.contains(&i) { partly(c, data, op, part) } else { Some(op.clone()) }).collect()
}
pub fn milder(w: &World, ctx: &Ctx, c: CountryId, b: &Bill) -> Option<(Vec<LawOp>, f64)> {
    let (co, data) = (w.country(c), ctx.data);
    let part = |percent: u32| percent as f64 / 100.0;
    let accepted = |percent: u32| {
        let ops: Vec<LawOp> = b.ops.iter().map(|op| partly(co, data, op, part(percent)).unwrap_or_else(|| op.clone())).collect();
        let ops = ni_core::laws::validate(w, data, c, &ops).ok()?;
        if !laws::changes(co, data, &ops).iter().any(|x| x.1 != x.2) { return None; }
        let f = parliament::forecast(w, data, c, &ops, Sponsor::of(b), &b.support, &ctx.exposure(w, c, &ops));
        (!f.veto && f.passes()).then_some(ops)
    };
    if accepted(100).is_some() { return None; }
    let (mut least, mut most, mut best) = (0, 100, None);
    while most - least > 1 {
        let middle = (least + most) / 2;
        match accepted(middle) { Some(ops) => { best = Some((ops, part(middle))); least = middle; } None => most = middle }
    }
    best
}

pub fn agrees(w: &World, ctx: &Ctx, c: CountryId, b: &Bill, ops: &[LawOp]) -> Result<(), String> {
    let data = ctx.data;
    let EntityRef::Party(_, i) = b.proposer else { return Err("only a bill of a party can be amended in talks".into()) };
    let p = &w.country(c).politics;
    let q = p.parties.get(i as usize).ok_or("this party is not from this country")?;
    if parliament::ideology(w, data, c, ops, &q.views, Some(i)) <= 0.0 { return Err("the party would rather have nothing than this version of its bill".into()); }
    let passes = |ops: &[LawOp], government: f64| parliament::forecast(w, data, c, ops, Sponsor { party: Some(i), government, promises: vec![] }, &b.support, &ctx.exposure(w, c, ops)).passes();
    let r = rules(data);
    if q.relation < r.trust && (passes(&b.ops, -r.backing) || !passes(ops, r.backing)) { return Err("the party does not need the votes of the government for its bill".into()); }
    Ok(())
}

fn wording(w: &World, ctx: &Ctx, c: CountryId, ops: &[LawOp]) -> String { laws::describe_ops_for(w, ctx.data, Some(c), &w.settings.lang, ops).join(" ") }
pub fn resubmit(w: &mut World, ctx: &Ctx, c: CountryId, id: u32, ops: Vec<LawOp>) {
    let next = w.date.plus(1);
    let text = wording(w, ctx, c, &ops);
    let Some(b) = w.country_mut(c).politics.bills.iter_mut().find(|b| b.id == id) else { return };
    (b.ops, b.text, b.vote_on) = (ops, text, next);
    b.path = Path { reading: b.path.reading.take(), ..Default::default() };
}
pub fn change(w: &mut World, ctx: &Ctx, c: CountryId, id: u32, ops: Vec<LawOp>) {
    let date = w.date;
    let Rules { backing, loud, .. } = *rules(ctx.data);
    let text = wording(w, ctx, c, &ops);
    let k = government::weight(w.country(c));
    let Some(b) = w.country_mut(c).politics.bills.iter_mut().find(|b| b.id == id) else { return };
    (b.ops, b.text, b.government) = (ops, text, backing);
    b.vote_on = b.vote_on.max(date.plus(1));
    let (from, title) = (b.proposer, b.title.clone());
    w.emit(Event::new("politics.bill_softened", loud * k).country(c).entity(from).args(args! {"country" => EntityRef::Country(c), "party" => from, "title" => title}));
}
