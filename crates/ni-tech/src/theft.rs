use crate::{drive, stat::*, venture};
use ni_core::prelude::*;

#[derive(Clone, Debug, Default)]
pub struct Theft { pub field: String, pub gap: f64, pub gain: f64, pub plans: Option<String>, pub progress: f64 }
impl Theft { pub fn empty(&self) -> bool { self.gain <= 0.0 && self.plans.is_none() } }

pub fn steal(w: &World, d: &GameData, who: CountryId, from: CountryId, name: &str) -> Theft {
    let (Some(f), true) = (field(name), who != from) else { return Theft::default() };
    let (a, b) = (w.country(who), w.country(from));
    let st = crate::stat(d);
    let rule = &st.r.theft;
    let gap = b.tech.year(name) - a.tech.year(name);
    let skill = rule.skill[0] + rule.skill[1] * a.society.education.clamp(0.0, 1.0);
    let guard = 1.0 - rule.guard * (b.tech.year("cyber") - a.tech.year("cyber")).clamp(rule.guard_lead[0], rule.guard_lead[1]) / rule.guard_full;
    let gain = if gap > 0.0 { (rule.gain * gap.powf(rule.gain_power) * skill * guard).min(rule.gain_most[0] * gap).min(rule.gain_most[1]) } else { 0.0 };
    let plans = { st.breaks.iter().filter(|x| !a.tech.has(&x.id) && b.tech.has(&x.id) && x.needs.iter().any(|n| n.0 == f) && x.after.iter().all(|k| a.tech.has(k)) && venture::lead(a, &x.needs) > -st.r.venture.early).max_by(|x, y| x.prestige.total_cmp(&y.prestige).then(y.id.cmp(&x.id))).map(|x| x.id.clone()) };
    let progress = if plans.is_some() { rule.plans * skill * guard } else { 0.0 };
    Theft { field: name.into(), gap: gap.max(0.0), gain, plans, progress }
}
pub fn receive(w: &mut World, d: &GameData, who: CountryId, t: &Theft) {
    if let Some(x) = w.country_mut(who).tech.level.get_mut(&t.field) { *x += t.gain.max(0.0); }
    if let Some(id) = &t.plans && let Some(v) = w.country_mut(who).tech.ventures.iter_mut().find(|v| !v.mega && v.what == *id) { v.progress = (v.progress + t.progress).min(crate::stat(d).r.venture.keep); }
    drive::survey(w, d);
    drive::effects(w, crate::stat(d));
}
