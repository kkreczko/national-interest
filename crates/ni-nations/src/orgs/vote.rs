use super::*;

pub const NEEDED: u32 = 9;
pub fn weight(kind: &str, scope: &str) -> f64 {
    match (kind, scope) {
        ("condemn", _) => 0.12, ("peacekeeping", _) => 0.1, ("inspections", _) => 0.12, ("arms", _) => 0.24, ("referral", _) => 0.3, ("no_fly", _) => 0.42,
        ("sanctions", "everything") => 0.58, ("sanctions", "energy") => 0.45, ("sanctions", _) => 0.36, ("suspend", _) => 0.5, ("force", _) => 0.75, ("expel", _) => 0.8, _ => 0.2,
    }
}
fn master(w: &World, c: CountryId) -> Option<CountryId> { w.warfare.puppets.iter().find(|p| p.country == c).map(|p| p.master) }
fn sins(w: &World, c: CountryId) -> f64 {
    let wars = w.wars.iter().filter(|x| x.attackers.first() == Some(&c) && x.until.is_none_or(|u| w.date.months_since(u) < 60)).count();
    let held = w.countries.iter().flat_map(|x| &x.regions).filter(|r| r.occupied_by == Some(c)).count();
    let seized = w.territory.contests.iter().filter(|x| x.settled.is_none() && x.holder == c && x.basis == Basis::Conquest).count();
    (0.12 * wars as f64 + 0.03 * held as f64 + 0.08 * seized as f64).min(0.3)
}
fn line(w: &World, c: CountryId, t: CountryId) -> f64 {
    let co = w.country(c);
    let Some(b) = ["EU", "NATO", "CSTO", "GCC"].iter().find(|b| co.in_bloc(b)) else { return 0.0 };
    let (mut s, mut n) = (0.0, 0.0);
    for m in w.countries.iter().filter(|m| m.id != c && m.in_bloc(b)) { let g = m.econ.m.gdp / m.econ.m.fx.max(1e-9); s += w.diplomacy.score(m.id, t) * g; n += g; }
    if n > 0.0 { s / n / 100.0 } else { 0.0 }
}

pub fn reasons(w: &World, ctx: &Ctx, me: CountryId, d: &Draft) -> Why {
    let dip = &w.diplomacy;
    let c = w.country(me);
    let free = c.politics.regime.democratic();
    let t = d.target;
    let k = weight(&d.kind, &d.scope);
    let mut v: Vec<(&str, f64)> = vec![];
    let s = dip.score(me, t) / 100.0;
    let peace = d.kind == "peacekeeping";
    if d.kind == "lift" {
        v.push(("changed", 0.4 - 1.3 * d.gravity));
        v.push(("friend", 0.55 * s));
        v.push(("trade", 1.6 * trade_share(w, me, t).min(0.25)));
        v.push(("threat", -0.5 * dip.threat(me, t)));
        if let Some(x) = d.victim { v.push(("victim", -0.3 * dip.score(me, x) / 100.0)); }
    } else {
        v.push(("crime", d.gravity * if free { 0.9 } else { 0.55 }));
        if me != t && !peace { let bond = d.victim.map_or(0.5, |x| if x == me { 1.0 } else { dip.score(me, x).max(0.0) / 45.0 }).max(dip.score(me, t).abs() / 60.0).min(1.0); v.push(("distance", -0.32 * (1.0 - bond))); }
        v.push(("severity", -0.85 * k));
        if me == t { v.push(("self", if peace { if agenda::consent(w, t) > 0.0 { 0.4 } else { -0.4 } } else { -2.5 })); } else {
            v.push(("friend", if peace { 0.25 * s } else if s > 0.0 { -0.8 * s } else { -0.5 * s }));
            if allied(w, me, t) && !peace { v.push(("ally", -0.6)); }
        }
        if let Some(x) = d.victim {
            if x == me { v.push(("own_case", 0.9)); } else {
                v.push(("victim", 0.35 * dip.score(me, x) / 100.0));
                if allied(w, me, x) { v.push(("ally_hurt", 0.25)); }
            }
        }
        if peace {
            v.push(("calm", 0.35));
            if d.victim.is_none() && d.sponsor != Some(t) { let x = agenda::consent(w, t); if x < 0.0 || answers_himself(w, t) { v.push(("consent", -0.55)); } }
            let busy = w.orgs.missions.iter().filter(|m| m.ended.is_none()).count() as f64;
            v.push(("burden", -(0.06 * (busy - 6.0).max(0.0) + if w.orgs.treasury < 100.0 { 0.2 } else { 0.0 }).min(0.8) * if d.victim.is_some() { 0.4 } else { 1.0 }));
        } else {
            v.push(("threat", 0.45 * dip.threat(me, t)));
            v.push(("bloc_line", -0.35 * line(w, me, t)));
            v.push(("isolated", 0.12 * w.orgs.isolated(t)));
            if matches!(d.kind.as_str(), "sanctions" | "arms") { v.push(("trade", -(1.8 * k * trade_share(w, me, t)).min(0.4))); if crate::embargo::holds(&d.scope) { v.push(("holdings", -(1.8 * k * crate::bond::share(w, ctx.data, me, t)).min(0.4))); } let list = crate::embargo::basket(w, ctx.data, &d.scope); v.push(("supplies", -(1.8 * k * crate::bond::lacks(w, ctx.data, me, t, |g| list.contains(&g))).min(0.4))); }
        }
        let again = w.orgs.drafts.iter().filter(|x| x.target == t && x.id != d.id && x.assembly == d.assembly && x.kind == d.kind && x.closed.is_some_and(|c| w.date.months_since(c) < 36)).count();
        v.push(("fatigue", -(0.09 * again as f64).min(0.3)));
        if !free { v.push(("sovereignty", -if matches!(d.matter.as_str(), "repression" | "strife") { 0.3 } else { 0.12 } - 0.2 * k)); }
        if matches!(d.kind.as_str(), "referral" | "force" | "condemn") { v.push(("precedent", -sins(w, me))); }
        if d.kind == "referral" && w.orgs.bodies.get("court").is_some_and(|b| b.standing.contains(&Standing::Member)) && !w.orgs.member("court", me) { v.push(("no_court", -0.15)); }
    }
    if let Some(m) = master(w, me) { if m == t { v.push(("master", if d.kind == "lift" { 0.8 } else { -1.2 })); } else { let x = dip.score(m, t) / 100.0; v.push(("master", if d.kind == "lift" { 0.5 * x } else { -0.5 * x })); } }
    if let Some(x) = d.sponsor.filter(|x| *x != me) { v.push(("sponsor", 0.2 * dip.score(me, x) / 100.0)); }
    let mut sum: Why = v.into_iter().filter(|x| x.1.abs() > 0.015).map(|(k, x)| (format!("why.vote.{k}"), x)).collect();
    let push = pushed(w, me, d);
    if push.abs() > 0.01 { sum.push(("why.vote.lobbied".into(), push)); }
    if d.warned.contains(&me) { sum.push(("why.vote.word_given".into(), -0.35)); }
    let _ = ctx;
    sum
}
pub fn openness(w: &World, on: CountryId, by: CountryId, d: &Draft) -> f64 {
    let own = if on == d.target || d.victim == Some(on) { 0.1 } else if allied(w, on, d.target) { 0.4 } else { 1.0 };
    ((w.diplomacy.score(on, by) + 45.0) / 80.0).clamp(0.0, 1.0) * own * (1.0 - 0.6 * w.orgs.isolated(by))
}
fn pushed(w: &World, me: CountryId, d: &Draft) -> f64 { d.pushes.iter().filter(|p| p.on == me).map(|p| p.weight * openness(w, me, p.by, d)).sum::<f64>().clamp(-0.35, 0.35) }
pub fn total(v: &Why) -> f64 { v.iter().map(|x| x.1).sum() }

pub fn ballot(w: &World, ctx: &Ctx, me: CountryId, d: &Draft, real: bool) -> Ballot {
    let why = reasons(w, ctx, me, d);
    let score = total(&why);
    let permanent = w.orgs.permanent.contains(&me) && !d.assembly;
    let mut vote = if score > 0.1 { 1 } else if score < -0.12 { -1 } else { 0 };
    let mut veto = false;
    if permanent && vote < 0 { veto = score < -(0.18 + 0.25 * d.gravity + if d.kind == "peacekeeping" { 0.35 } else { 0.0 }); if !veto { vote = 0; } }
    if real {
        let cast = d.cast.iter().find(|x| x.0 == me).map(|x| x.1);
        if let Some(x) = cast { vote = x; veto = permanent && x < 0; } else if w.country(me).played() { vote = 0; veto = false; }
    }
    Ballot { country: me, vote, veto, score, why }
}
pub fn readable(w: &World, me: CountryId, b: &Ballot) -> bool { b.score.abs() > 0.45 * (1.0 - intel(w, me, b.country)) }
pub fn poll(w: &World, ctx: &Ctx, d: &Draft, voters: &[CountryId], real: bool) -> Vec<Ballot> { voters.iter().map(|c| ballot(w, ctx, *c, d, real)).collect() }
pub fn tally(b: &[Ballot]) -> (u32, u32, Vec<CountryId>) { (b.iter().filter(|x| x.vote > 0).count() as u32, b.iter().filter(|x| x.vote < 0).count() as u32, b.iter().filter(|x| x.veto).map(|x| x.country).collect()) }
pub fn electors(w: &World) -> Vec<CountryId> { w.country_ids().filter(|c| w.orgs.member("un", *c) && w.orgs.arrears[c.i()] < 2.0).collect() }
