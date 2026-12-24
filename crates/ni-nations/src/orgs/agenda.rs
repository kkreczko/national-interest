use super::*;
use rayon::prelude::*;

pub fn occupied(w: &World, by: CountryId) -> Vec<(CountryId, usize, bool)> {
    let mut out: std::collections::BTreeMap<CountryId, (usize, bool)> = Default::default();
    for c in &w.countries { if c.id != by { for r in &c.regions { if r.occupied_by == Some(by) {
        let e = out.entry(c.id).or_default();
        e.0 += 1;
        e.1 |= w.warfare.occupations.iter().any(|o| o.region == r.id && o.by == by && (o.rule == Grip::Harsh || o.annexed.is_some()));
    } } } }
    out.into_iter().map(|(c, (n, h))| (c, n, h)).collect()
}
pub fn unrest(c: &Country) -> f64 {
    let n: f64 = c.population().max(1e-9);
    c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / n
}
pub fn strife(c: &Country) -> f64 { ((unrest(c) - 0.45).max(0.0) * 1.2 + (0.3 - c.politics.stability).max(0.0) + 0.5 * (c.politics.revolt - 0.4).max(0.0)).min(0.8) }

pub fn fire(w: &World, c: CountryId) -> f64 { let (toll, held) = w.conflict.of(c).filter(|m| m.home == c && m.phase.armed()).fold((0.0, 0.0), |a, m| (a.0 + m.toll(), a.1 + m.held)); (((1.0 + toll).log10() / 4.5 - 0.67).max(0.0) * 0.8 + 0.5 * held).min(0.8) }

pub fn issues(w: &World) -> Vec<Issue> {
    let mut out: Vec<Issue> = vec![];
    let mut add = |key: &str, t: CountryId, v: Option<CountryId>, g: f64| {
        if g < 0.12 { return; }
        match out.iter_mut().find(|x| x.target == t && x.victim == v) {
            Some(x) => { if g > x.gravity { x.key = key.into(); } x.gravity = (x.gravity.max(g) + 0.25 * x.gravity.min(g)).min(1.0); }
            None => out.push(Issue { key: key.into(), target: t, victim: v, gravity: g.min(1.0), options: vec![] }),
        }
    };
    let now = w.date;
    for x in w.wars.iter().filter(|x| x.until.is_none()) {
        let (a, b) = (x.attackers[0], x.defenders[0]);
        if w.orgs.mandated(b, "force", now).is_some() { continue; }
        let toll = x.civilian / (x.civilian + 60_000.0);
        let guarded = w.orgs.missions.iter().any(|m| m.ended.is_none() && m.host == b);
        add("war", a, Some(b), 0.42 + 0.35 * toll + if x.goal == "regions" { 0.12 } else { 0.0 } + if guarded { 0.12 } else { 0.0 });
    }
    for x in w.wars.iter().filter(|x| x.until.is_some_and(|u| now.months_since(u) < 18)) { add("aftermath", x.attackers[0], Some(x.defenders[0]), 0.2); }
    for c in w.country_ids() { for (v, n, harsh) in occupied(w, c) { if !at_war(w, c, v) { add("occupation", c, Some(v), 0.12 + 0.03 * n.min(8) as f64 + if harsh { 0.25 } else { 0.0 }); } } }
    for e in w.events.iter().rev().take_while(|e| now.months_since(e.date) <= 18) {
        let Some(&by) = e.countries.first() else { continue };
        let age = 1.0 - now.months_since(e.date) as f64 / 24.0;
        match e.key.as_str() {
            "nuke_strike" => add("nuclear_strike", by, e.countries.get(1).copied(), 1.0),
            "nuke_test" => add("nuclear_test", by, None, 0.5 * age),
            "military.repression" => add("repression", by, None, 0.42 * age),
            "conflict.massacre_state" => add("repression", by, None, 0.3 * age),
            "military.annexed" => add("annexation", by, e.countries.get(1).copied(), 0.6 * age),
            _ => {}
        }
    }
    for x in w.territory.contests.iter().filter(|x| x.settled.is_none() && x.basis == Basis::Conquest) { add("annexation", x.holder, Some(x.loser).filter(|c| w.country(*c).alive()), 0.62 - 0.35 * (now.months_since(x.since) as f64 / 96.0).min(1.0)); }
    for (i, s) in w.orgs.safeguards.iter().enumerate() {
        let c = CountryId(i as u16);
        if !w.orgs.member("atom", c) && s.access == Entry::Barred && w.country(c).military.nukes > 0 { add("safeguards", c, None, 0.5); }
        if s.reported.is_some() && s.doubt > 0.35 && w.country(c).military.nukes == 0 { add("safeguards", c, None, 0.15 + 0.5 * s.doubt); }
    }
    for c in &w.countries { let s = strife(c).max(fire(w, c.id)); if s > 0.12 { add("strife", c.id, None, 0.15 + 0.6 * s); } }
    out.sort_by(|a, b| b.gravity.total_cmp(&a.gravity).then(a.target.cmp(&b.target)));
    out
}
pub fn consent(w: &World, c: CountryId) -> f64 {
    let x = w.country(c);
    let m = &x.military;
    0.2 * fire(w, c) + 1.4 * (0.32 - x.politics.stability) + 0.7 * (unrest(x) - 0.45) + 0.3 * (x.politics.revolt - 0.4) - 0.3 * (m.personnel / 200_000.0).min(1.0) - if m.nukes > 0 { 0.6 } else { 0.0 } - if x.politics.regime.democratic() { 0.0 } else { 0.08 }
}
pub fn turmoil(c: &Country) -> f64 { ((0.55 - c.politics.stability).max(0.0) * 1.2 + 0.5 * unrest(c)).min(1.0) }
pub fn about(w: &World, t: CountryId) -> Option<&Issue> { w.orgs.agenda.iter().filter(|x| x.target == t).max_by(|a, b| a.gravity.total_cmp(&b.gravity)) }

pub fn fitting(key: &str) -> &'static [(&'static str, &'static str)] {
    match key {
        "war" | "annexation" | "occupation" => &[("condemn", ""), ("arms", "arms"), ("sanctions", "technology"), ("sanctions", "everything"), ("force", ""), ("no_fly", ""), ("peacekeeping", ""), ("referral", ""), ("suspend", "")],
        "aftermath" | "strife" => &[("peacekeeping", ""), ("arms", "arms")],
        "repression" => &[("condemn", ""), ("arms", "arms"), ("sanctions", "finance"), ("referral", "")],
        "nuclear_test" => &[("condemn", ""), ("sanctions", "technology"), ("sanctions", "everything")],
        "safeguards" => &[("inspections", ""), ("condemn", ""), ("sanctions", "technology")],
        _ => &[("condemn", ""), ("sanctions", "everything"), ("force", ""), ("referral", ""), ("suspend", ""), ("expel", "")],
    }
}
pub fn refresh(w: &mut World, ctx: &Ctx) {
    let mut list = issues(w);
    let council = w.orgs.council(w.date);
    let world: &World = w;
    list.par_iter_mut().take(14).for_each(|x| {
        x.options = fitting(&x.key).iter().map(|(kind, scope)| {
            let d = Draft { kind: kind.to_string(), scope: scope.to_string(), target: x.target, victim: x.victim, matter: x.key.clone(), gravity: x.gravity, ..Default::default() };
            let b = vote::poll(world, ctx, &d, &council, false);
            let (yes, _, vetoes) = vote::tally(&b);
            Forecast { kind: d.kind, scope: d.scope, yes, passes: yes >= vote::NEEDED && vetoes.is_empty(), vetoes }
        }).collect();
    });
    w.orgs.agenda = list;
}
