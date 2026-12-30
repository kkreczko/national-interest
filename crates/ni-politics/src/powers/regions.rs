use crate::{government, powers::{rules::rules, title_of}, support};
use ni_core::prelude::*;

fn local(c: &Country, data: &GameData, spread: &[Vec<f64>], at: usize, incumbent: Option<u8>) -> u8 {
    let set = &rules(data).regions;
    let p = &c.politics;
    let n = c.regions.get(at).map_or(1.0, |r| r.groups.iter().map(|g| g.size).sum::<f64>()).max(1e-9);
    let own = |i: usize| c.regions.get(at).map_or(0.0, |r| r.groups.iter().map(|g| g.size * g.party_support.get(i).copied().unwrap_or(0.0)).sum::<f64>()) / n;
    (0..p.parties.len()).filter(|i| p.parties[*i].live()).map(|i| (own(i) * if incumbent == Some(i as u8) { set.incumbent } else { 1.0 } * if p.governing(i as u8) { set.ruling } else { 1.0 } + spread.get(i).and_then(|v| v.get(at)).copied().unwrap_or(0.0) * 1e-6, i as u8)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map_or(0, |x| x.1)
}
fn base(p: &Politics, data: &GameData, party: u8) -> f64 {
    let set = &rules(data).regions;
    let v = government::lead_views(p);
    let q = &p.parties[party as usize];
    if government::lead(p) == Some(party) { set.goodwill[0] } else if p.governing(party) { set.goodwill[1] } else { set.goodwill[2] - set.goodwill[3] * view_distance(&q.views, &v) }
}
pub fn init(w: &mut World, ctx: &Ctx, c: CountryId) {
    let set = &rules(ctx.data).regions;
    let mut rng = ctx.rng("powers.regions", c.0 as u64);
    let co = w.country(c);
    let spread = support::spread(co);
    let list: Vec<Governor> = co.regions.iter().enumerate().map(|(i, r)| {
        let party = local(co, ctx.data, &spread, i, None);
        Governor { region: r.id, party, person: None, relation: base(&co.politics, ctx.data, party), next: w.date.plus(set.first_vote[0] + rng.below(set.first_vote[1] as usize) as i32), refuses: vec![], forced: None }
    }).collect();
    w.country_mut(c).politics.powers.governors = list;
}

pub fn month(w: &mut World, data: &GameData, c: CountryId) {
    let set = &rules(data).regions;
    let date = w.date;
    let co = w.country(c);
    let spread = support::spread(co);
    let mut news = vec![];
    let mut list = co.politics.powers.governors.clone();
    let alive: Vec<CauseId> = co.politics.laws.iter().filter(|l| !l.repealed).map(|l| l.cause).collect();
    for g in &mut list {
        if co.politics.parties.get(g.party as usize).is_none_or(|q| !q.live()) || g.next <= date {
            let at = co.regions.iter().position(|r| r.id == g.region).unwrap_or(0);
            let won = local(co, data, &spread, at, Some(g.party));
            if won != g.party {
                g.person = None;
                news.push((g.region, won, g.party));
                g.party = won;
                g.relation = base(&co.politics, data, won);
                g.refuses.clear();
            }
            g.next = date.plus(set.term);
        }
        let mind = g.person.map_or(0.0, |x| w.person(x).opinion_of(EntityRef::Country(c)));
        g.relation += (set.relation[0] * base(&co.politics, data, g.party) + set.relation[1] * mind - g.relation) * set.relation[2];
        g.refuses.retain(|x| alive.contains(x));
        if g.relation > set.calm_from { g.refuses.clear(); }
        if g.forced.is_some_and(|d| d <= date) { g.forced = None; }
    }
    let lost: f64 = strain(co) * set.strain_capital;
    let p = &mut w.country_mut(c).politics;
    p.powers.governors = list;
    p.capital = (p.capital - lost).max(0.0);
    news.sort_by(|a, b| b.0.cmp(&a.0));
    for (r, won, _) in news.into_iter().take(set.news_most) { w.emit(Event::new("politics.region_election", set.loud_election).country(c).entity(EntityRef::Region(r)).entity(EntityRef::Party(c, won)).args(args! {"country" => EntityRef::Country(c), "region" => EntityRef::Region(r), "party" => EntityRef::Party(c, won)})); }
}
pub fn able(w: &World, data: &GameData, c: CountryId) -> f64 {
    let set = &rules(data).regions;
    let co = w.country(c);
    let (mut sum, mut all) = (0.0, 0.0);
    for g in &co.politics.powers.governors {
        let Some(p) = g.person else { continue };
        let n = co.regions.iter().find(|r| r.id == g.region).map_or(0.0, |r| r.pop.total());
        let x = w.person(p);
        sum += n * (set.skill[0] * x.skill(Skill::Organisation) + set.skill[1] * x.skill(Skill::Law));
        all += n;
    }
    if all > 0.0 { sum / all } else { 0.5 }
}
fn defying(g: &Governor) -> bool { g.forced.is_none() && !g.refuses.is_empty() }
fn part(c: &Country, f: impl Fn(&Governor) -> bool) -> f64 {
    let all = c.population().max(1e-9);
    c.politics.powers.governors.iter().filter(|g| f(g)).filter_map(|g| c.regions.iter().find(|r| r.id == g.region)).map(|r| r.pop.total()).sum::<f64>() / all
}
pub fn strain(c: &Country) -> f64 { part(c, defying) * c.politics.powers.federal }
pub fn resistance(c: &Country, data: &GameData, law: CauseId) -> f64 { part(c, |g| defying(g) && g.refuses.contains(&law)) * c.politics.powers.federal * rules(data).regions.resistance }

fn enforced(data: &GameData, ops: &[LawOp]) -> bool {
    ops.iter().any(|o| match o {
        LawOp::Ban { .. } | LawOp::Limit { .. } | LawOp::GoodLegality { .. } | LawOp::Institution { .. } => true,
        LawOp::SetPolicy { policy, .. } => data.find_policy(policy).is_some_and(|p| matches!(data.policies[p.i()].domain.as_str(), "rights" | "society" | "security" | "education")),
        _ => false,
    })
}
pub fn enacted(w: &mut World, ctx: &Ctx, c: CountryId, ops: &[LawOp], mood: &[f64], cause: CauseId) {
    let set = &rules(ctx.data).regions;
    let co = w.country(c);
    let p = &co.politics;
    if p.powers.federal < set.federal_least || !p.regime.democratic() || !enforced(ctx.data, ops) { return; }
    let angry: Vec<RegionId> = p.powers.governors.iter().filter(|g| !p.governing(g.party) && g.forced.is_none() && mood.get(g.party as usize).copied().unwrap_or(0.0) + set.refuses[0] * g.relation < set.refuses[1] - set.refuses[2] * (1.0 - p.powers.federal)).map(|g| g.region).collect();
    let Some(first) = angry.first().copied() else { return };
    let title = title_of(w, c, cause);
    for g in &mut w.country_mut(c).politics.powers.governors { if angry.contains(&g.region) { g.refuses.push(cause); if g.refuses.len() > set.refusals_kept { g.refuses.remove(0); } } }
    let share = part(w.country(c), |g| angry.contains(&g.region));
    w.emit(Event::new("politics.region_refuses", (set.loud_refuses[0] + set.loud_refuses[1] * share).min(set.loud_refuses[2])).country(c).entity(EntityRef::Region(first)).cause(cause).args(args! {"country" => EntityRef::Country(c), "region" => EntityRef::Region(first), "count" => angry.len(), "title" => title}));
}
