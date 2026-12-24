use super::*;

fn hides(c: &Country) -> f64 { if c.military.nukes > 0 { 1.0 } else { c.military.nuke_program } }
pub fn month(w: &mut World, _ctx: &Ctx) {
    let now = w.date;
    let powers = w.orgs.permanent.clone();
    for c in w.country_ids().collect::<Vec<_>>() {
        if powers.contains(&c) || !w.orgs.member("atom", c) { continue; }
        let s = w.orgs.safeguards[c.i()];
        let secret = hides(w.country(c));
        if s.access == Entry::Full && secret == 0.0 && s.doubt < 0.001 { continue; }
        let eye = powers.iter().map(|p| intel(w, *p, c)).fold(0.0, f64::max);
        let (sight, fog) = match s.access { Entry::Full => (1.0, 0.0), Entry::Limited => (0.45, 0.18), Entry::Barred => (0.08, 0.42) };
        let found = if secret > 0.03 { (0.3 + 0.7 * secret) * (sight + 0.75 * eye * (1.0 - sight)) } else { 0.0 };
        let goal = found.max(fog * (1.0 - 0.5 * eye * f64::from(secret <= 0.03)));
        let doubt = s.doubt + (goal - s.doubt) * if goal > s.doubt { 0.06 } else { 0.04 };
        w.orgs.safeguards[c.i()].doubt = doubt;
        if s.access == Entry::Full && w.country(c).military.nukes == 0 && secret > 0.0 { let m = &mut w.country_mut(c).military; m.nuke_program = (m.nuke_program - 0.01).max(0.0); }
        if doubt > 0.45 && s.reported.is_none_or(|r| now.months_since(r) >= 24) {
            w.orgs.safeguards[c.i()].reported = Some(now);
            let cause = w.cause(None, "cause.atom_report", args! {"to" => cref(c)}, false);
            isolate(w, c, 0.1);
            w.impact(cref(c), -0.12, 0.0, cause);
            w.emit(Event::new("atom_report", 58.0).country(c).cause(cause).args(args! {"to" => cref(c), "access" => format!("#access.{}", s.access.id())}));
        } else if doubt < 0.12 && s.reported.is_some() {
            w.orgs.safeguards[c.i()].reported = None;
            isolate(w, c, -0.15);
            let cause = w.cause(None, "cause.atom_report", args! {"to" => cref(c)}, false);
            w.emit(Event::new("atom_cleared", 46.0).country(c).cause(cause).args(args! {"to" => cref(c)}));
        }
    }
}
pub fn preview(w: &World, cmd: &Command) -> Result<Preview, String> {
    let me = cmd.actor;
    if !w.orgs.member("atom", me) { return Err("nie podpisaliśmy układu o nierozprzestrzenianiu broni jądrowej".into()); }
    if w.orgs.permanent.contains(&me) { return Err("inspekcje nie obejmują mocarstw atomowych".into()); }
    let s = w.orgs.safeguards[me.i()];
    let to = parse(cmd.str("access")?)?;
    if to == s.access { return Err("ten stan już obowiązuje".into()); }
    let mut p = Preview::default();
    let better = to < s.access;
    p.cost.capital = if better { 5.0 } else { 6.0 };
    p.effects.insert("isolation".into(), if better { -0.08 } else { 0.1 });
    if better && hides(w.country(me)) > 0.03 { p.warnings.push("warn.inspectors_find".into()); }
    if !better { p.warnings.push("warn.inspectors_out".into()); }
    Ok(p)
}
fn parse(s: &str) -> Result<Entry, String> { match s { "full" => Ok(Entry::Full), "limited" => Ok(Entry::Limited), "expel" => Ok(Entry::Barred), _ => Err("nieznany stan".into()) } }
pub fn apply(w: &mut World, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    let to = parse(cmd.str("access")?)?;
    let since = w.date;
    let s = &mut w.orgs.safeguards[me.i()];
    let better = to < s.access;
    s.access = to;
    s.since = since;
    isolate(w, me, if better { -0.08 } else { 0.1 });
    for p in w.orgs.permanent.clone() { shift(w, me, p, if better { 4.0 } else { -4.0 }, 0.4); }
    let cause = w.cause(Some(me), "cause.inspectors", args! {"country" => cref(me)}, false);
    w.emit(Event::new(if better { "inspectors_in" } else { "inspectors_out" }, if better { 46.0 } else { 56.0 }).country(me).cause(cause).args(args! {"country" => cref(me), "access" => format!("#access.{}", to.id())}));
    done("result.inspectors", cause, args! {"access" => format!("#access.{}", to.id())})
}
