use crate::affairs;
use ni_core::prelude::*;
use EntityRef as E;

pub fn defs() -> Vec<ActionDef> {
    let bodies = || param("body", ParamKind::Choice { options: DESKS.iter().map(|s| s.to_string()).collect() });
    vec![action("state.inquiry", "security", false, vec![bodies()])]
}
pub fn body(cmd: &Command) -> Result<usize, String> { let k = cmd.str("body")?; DESKS.iter().position(|x| *x == k).ok_or("unknown body of the state".into()) }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let r = bureau_rules(ctx.data);
    let k = body(cmd)?;
    let co = w.country(cmd.actor);
    let x = &co.bureaus.desks[k];
    let mut p = Preview::default();
    match cmd.action.as_str() {
        "state.inquiry" => {
            if x.inquiry.is_some_and(|q| q > w.date) { return Err("an inquiry into this body is already under way".into()); }
            p.cost.capital = 6.0;
            p.effects.insert("state_honest_before".into(), x.honest);
            p.effects.insert("state_honest_after".into(), logistic(logit(x.honest) + r.inquiry[0] * (1.0 - (-r.inquiry[1] / r.pace).exp())));
            if affairs::eyes(w, ctx.data, cmd.actor).iter().sum::<f64>() * (1.0 - x.honest) > 0.2 { p.warnings.push("warn.state.scandal".into()); }
        }
        _ => return Err("unknown action on the bodies of the state".into()),
    }
    Ok(p)
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let r = bureau_rules(ctx.data);
    let k = body(cmd)?;
    preview(w, ctx, cmd)?;
    let c = cmd.actor;
    let a = args! {"country" => E::Country(c), "body" => format!("#desk.{}", DESKS[k])};
    let cause = w.cause(Some(c), "cause.state.inquiry", a.clone(), false);
    let until = w.date.plus(r.inquiry[1] as i32);
    w.country_mut(c).bureaus.desks[k].inquiry = Some(until);
    w.impact(E::Group(c, GroupKind::PublicServants.i() as u8), -0.08, 0.0, cause);
    w.emit(Event::new("state.inquiry", 26.0).country(c).args(a.clone()).cause(cause));
    Ok(Outcome { cause: Some(cause), key: "result.state.inquiry".into(), args: a, data: Value::Null })
}

pub fn candidates(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Candidate> {
    let co = w.country(c);
    let b = &co.bureaus;
    let mut out = vec![];
    if b.months <= bureau_rules(ctx.data).settle || (w.date.0 + 3 * c.0 as i32) % 6 != 0 { return out; }
    let hot = co.services.pressure.scandal;
    let ill = (0..7).filter(|k| b.desks[*k].inquiry.is_none_or(|q| w.date.months_since(q) > 12)).min_by(|x, y| b.desks[*x].honest.total_cmp(&b.desks[*y].honest));
    if let Some(k) = ill {
        let need = 0.6 * hot + 1.2 * (logit(b.clean0) - logit(b.clean)).max(0.0) + 0.3 * (0.4 - b.desks[k].honest).max(0.0);
        let free = co.politics.regime.democratic();
        if need > 0.12 { out.push(Candidate { action: "state.inquiry".into(), params: json!({"body": DESKS[k], "_turn": w.date.year()}), key: "option.state.inquiry".into(), args: args! {"body" => format!("#desk.{}", DESKS[k])}, value: [("stability", 0.5 * need), ("prestige", 0.25 * need), ("wealth", -0.2), ("ideology", if free { 0.3 * need } else { 0.0 })].into_iter().map(|(k, v)| (k.to_string(), v)).collect() }); }
    }
    out
}
