use crate::{rules::rules, ends, facts::*, fight, onset};
use ni_core::prelude::*;
use EntityRef as E;

pub enum Help { Rebels { money: f64, arms: f64, training: bool, haven: bool }, State { men: f64 }, Nothing }

pub const OUTCOMES: [&str; 6] = ["victory", "defeat", "ceasefire", "autonomy", "power_sharing", "independence"];

pub fn index(w: &World, id: u32) -> Result<usize, String> { w.conflict.movements.iter().position(|m| m.id == id && m.alive()).ok_or("no such movement".into()) }

pub fn raise(w: &mut World, ctx: &Ctx, band: Band, regions: &[RegionId], men: f64, backer: Option<CountryId>, cause: CauseId) -> Result<u32, String> {
    let rule = rules(ctx.data);
    let id = plant(w, ctx, band, regions, men, 0.0, cause)?;
    if let Some(b) = backer { support(w, ctx, id, b, Help::Rebels { money: men * rule.start.help_money[0], arms: men * rule.start.help_arms[0], training: true, haven: false }, cause)?; }
    Ok(id)
}

pub fn civil_war(w: &mut World, ctx: &Ctx, c: CountryId, share: f64, men: Option<f64>, cause: CauseId) -> Result<u32, String> {
    let rule = rules(ctx.data);
    if !w.country(c).alive() { return Err("this state does not exist".into()); }
    let share = share.clamp(rule.god.share[0], rule.god.share[1]);
    let mut list: Vec<(f64, RegionId)> = w.country(c).regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| (onset::pull(w, ctx.data, w.country(c), r, 0) / r.pop.total().max(1.0), r.id)).collect();
    let capital = w.country(c).capital;
    if list.len() > 1 { list.retain(|x| x.1 != capital); }
    list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let all = w.country(c).population().max(1e-9);
    let (mut regions, mut sum) = (vec![], 0.0);
    for (_, r) in list { if sum >= share * all && !regions.is_empty() { break; } sum += w.region(r).pop.total(); regions.push(r); }
    let hold = (share * all / sum.max(1e-9)).min(rule.god.hold_most);
    let men = men.unwrap_or((rule.god.men[0] * share * w.country(c).military.personnel).max(rule.god.men[1]));
    plant(w, ctx, Band::Insurgency, &regions, men, hold, cause)
}

pub fn plant(w: &mut World, ctx: &Ctx, band: Band, regions: &[RegionId], men: f64, hold: f64, cause: CauseId) -> Result<u32, String> {
    let rule = rules(ctx.data);
    let c = w.owner(*regions.first().ok_or("name at least one region")?);
    if !matches!(band, Band::Insurgency | Band::Separatist | Band::Jihadist | Band::Cartel) { return Err("only movements that fight the state can be raised".into()); }
    if !w.country(c).alive() || regions.iter().any(|r| w.owner(*r) != c) { return Err("all regions must belong to one state".into()); }
    if !w.conflict.ready { return Err("the conflicts of this world are not set up yet".into()); }
    let men = men.clamp(rule.god.men_range[0], rule.god.men_range[1]);
    let mut rng = ctx.rng("conflict.god", (c.0 as u64) << 32 | w.conflict.next as u64);
    let id = onset::found(w, ctx, band, c, regions.to_vec(), men, rule.start.arms + rule.god.arms * hold, cause, &mut rng);
    let i = index(w, id)?;
    let people = regions.iter().map(|r| w.region(*r).pop.total()).sum::<f64>().max(1.0);
    let faith = (rule.start.faith[0] * (men / (people * 1000.0) / rule.start.faith[1]).sqrt() + rule.start.faith[2] * hold).clamp(rule.start.faith_range[0], rule.start.faith_range[1]);
    let (today, appeal) = (w.date, onset::appeal(rule, band));
    let m = &mut w.conflict.movements[i];
    m.phase = Course::Insurgency;
    m.opened = Some(today);
    for b in &mut m.bases { b.hold = hold; b.support = appeal.map(|a| (a * faith).min(rule.start.faith_most)); }
    let near = neighbours(w);
    let f = learn(w, ctx.data, &near);
    if let Some(a) = fight::deployed(rule, w, &f).get(&id).copied() { fight::anchor(w, ctx, &f, i, &a); }
    let m = &mut w.conflict.movements[i];
    if m.phase == Course::Cells { m.phase = Course::Insurgency; }
    (m.recent, m.toll0) = ([0.0; 3], 0.0);
    let m = m.clone();
    w.emit(ends::told(w, &m, "conflict.began", rule.god.loud_began, cause));
    Ok(id)
}

pub fn support(w: &mut World, ctx: &Ctx, id: u32, by: CountryId, help: Help, cause: CauseId) -> Result<(), String> {
    let rule = rules(ctx.data);
    let i = index(w, id)?;
    let host = w.conflict.movements[i].against();
    if by == host || by == w.conflict.movements[i].home { return Err("a state cannot be its own outside supporter".into()); }
    if !w.country(by).alive() { return Err("this state does not exist".into()); }
    let since = w.date;
    let list = &mut w.conflict.movements[i].backing;
    list.retain(|b| b.country != by);
    match help {
        Help::Nothing => {}
        Help::Rebels { money, arms, training, haven } => list.push(Backing { country: by, money: money.max(0.0), arms: arms.max(0.0), training, haven, since, cause, chosen: true, ..Default::default() }),
        Help::State { men } => {
            list.push(Backing { country: by, state: true, troops: men.max(0.0).round(), public: true, since, cause, chosen: true, ..Default::default() });
            let m = w.conflict.movements[i].clone();
            w.emit(Event::new("conflict.intervention", rule.act.loud_troops[0]).country(by).country(host).entity(E::Region(m.bases[0].region)).cause(cause).args(args! {"from" => cref(by), "to" => cref(host), "name" => m.name, "men" => men.round()}));
        }
    }
    Ok(())
}

pub fn stop(w: &mut World, ctx: &Ctx, id: u32, outcome: &str, cause: CauseId) -> Result<(), String> {
    let rule = rules(ctx.data);
    let i = index(w, id)?;
    let m = w.conflict.movements[i].clone();
    if m.phase == Course::State { return Err("this movement already has its own state, end their war instead".into()); }
    match outcome {
        "victory" if m.band == Band::Separatist => ends::agree(rule, w, i, "independence", cause),
        "victory" => ends::victory(w, ctx, i),
        "defeat" => { w.emit(ends::told(w, &m, "conflict.crushed", rule.ends.loud_crushed[0], cause)); ends::close(w, i, End::Defeat); }
        "ceasefire" | "autonomy" | "power_sharing" | "independence" => ends::agree(rule, w, i, outcome, cause),
        _ => return Err("unknown outcome".into()),
    }
    Ok(())
}
pub fn pacify(w: &mut World, ctx: &Ctx, c: CountryId, outcome: &str, cause: CauseId) -> usize {
    let ids: Vec<u32> = w.conflict.movements.iter().filter(|m| m.home == c && m.phase.armed() && m.band.rebel()).map(|m| m.id).collect();
    ids.into_iter().filter(|x| stop(w, ctx, *x, outcome, cause).is_ok()).count()
}
