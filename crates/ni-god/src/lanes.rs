use crate::{power::*, rules::rules};
use ni_core::prelude::*;
use std::collections::BTreeSet;

const LINES: [&str; 5] = ["pipeline", "port", "rail", "road", "power"];

pub fn powers() -> Vec<Power> {
    use Scope::*;
    let perils = Peril::ALL.map(Peril::id);
    vec![
        power("sever", WAR, Regions, vec![pick("line", &LINES), share("share", 0.05, 1.0, 0.8)], |w, a| { let v = lines(w, a); if v.is_empty() { return Err("there is no such line in these regions".into()); } let k = a.n("share"); let (mut cost, mut months) = (0.0, 0.0f64); for i in &v { let (m, c) = ni_economy::lanes::repair(w, *i); cost += c * k; months = months.max(m); } Ok(guess(&[("lines", v.len() as f64), ("repair_cost", cost), ("repair_months", months)])) }, sever),
        power("peril", WAR, Regions, vec![pick("kind", &perils), num("hits", 0.0, 500.0, "attacks", 8.0), share("loss", 0.0, 1.0, 0.1), share("stop", 0.0, 1.0, 0.0), num("days", 0.0, 90.0, "days", 5.0), num("months", 1.0, 240.0, "months", 12.0), maybe("whose", Kind::State)], |w, a| { if a.n("hits") <= 0.0 && a.n("stop") <= 0.0 { return Err("give the number of attacks or the share turned back".into()); } let v = seas(w, a); if v.is_empty() { return Err("these regions have no sea next to them".into()); } Ok(guess(&[("ships", v.iter().map(|n| w.waters(*n).ships).sum())])) }, haunt),
        power("ruin", RESOURCES, Regions, vec![ask("good", Kind::Good), share("share", 0.05, 1.0, 1.0)], |w, a| { let ids = makers(a); let v = ni_economy::ruin::weigh(&ni_economy::stat::Stat::new(a.ctx.data), a.ctx.data, w, &a.aim.regions, &ids, a.n("share")); if v.here <= 0.0 { return Err("nothing of this kind is produced there".into()); } Ok(guess(&[("output_share", v.world), ("repair_cost", v.cost), ("repair_months", v.months)])) }, ruin),
    ]
}

fn makers(a: &Cast) -> Vec<usize> { let rule = rules(a.ctx.data); let g = a.good("good"); a.ctx.data.industries.iter().enumerate().filter(|(_, i)| i.outputs.iter().any(|(o, k)| o.i() == g && *k > rule.goods.trace)).map(|x| x.0).collect() }

fn lines(w: &World, a: &Cast) -> Vec<u32> {
    let modes: &[Mode] = match a.s("line") { "rail" => &[Mode::Rail], "road" => &[Mode::Road], "power" => &[Mode::Power], "port" => &[Mode::Sea], _ => &[Mode::PipelineOil, Mode::PipelineGas] };
    let here: BTreeSet<u16> = a.aim.regions.iter().map(|r| r.0).collect();
    w.network.edges.iter().enumerate().filter(|(_, e)| modes.contains(&e.mode) && (here.contains(&e.a) || here.contains(&e.b))).map(|x| x.0 as u32).collect()
}
fn sever(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let (hit, cause) = (a.n("share"), a.cause);
    let list = lines(w, a);
    a.note("lines", list.len());
    for edge in list { w.strike(Strike { edge, hit, kind: Peril::Sabotage, by: None, cause: Some(cause) }); }
    Ok(())
}

fn seas(w: &World, a: &Cast) -> BTreeSet<u16> {
    let here: BTreeSet<u16> = a.aim.regions.iter().map(|r| r.0).collect();
    let n = w.network.regions;
    w.network.edges.iter().filter(|e| e.mode == Mode::Sea).filter_map(|e| if here.contains(&e.a) && e.b >= n { Some(e.b) } else if here.contains(&e.b) && e.a >= n { Some(e.a) } else { None }).collect()
}
fn haunt(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let kind = Peril::parse(a.s("kind")).unwrap_or(Peril::Piracy);
    let until = w.date.plus(a.n("months").round() as i32);
    let (since, cause, on) = (w.date, a.cause, a.state(w, "whose"));
    let (hits, loss, stop, days) = (a.n("hits"), a.n("loss"), a.n("stop"), a.n("days"));
    for n in seas(w, a) { w.endanger(Danger { hits, loss, stop, days, until: Some(until), cause: Some(cause), on, ..Danger::new(LaneSpot::Node(n), kind, None, since) }); }
    Ok(())
}
fn ruin(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let ids = makers(a);
    let list = a.aim.regions.clone();
    let lost = ni_economy::ruin::wreck(w, &list, &ids, a.n("share"));
    a.note("lost", lost.round());
    Ok(())
}
