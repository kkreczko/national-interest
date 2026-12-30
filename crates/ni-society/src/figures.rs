use crate::{cohorts, faith, opinion, plague};
use ni_core::prelude::*;

fn root(c: &Country, key: &str) -> Option<(&'static str, f64, &'static str)> {
    let (m, s) = (&c.econ.m, &c.society);
    Some(match key {
        "prices" => ("inflation", m.inflation, "percent"),
        "jobs" => ("unemployment", m.unemployment, "percent"),
        "health_care" | "health" => ("health", s.health, "percent0"),
        "schools" => ("education", s.education, "percent0"),
        "crime" => ("crime", s.crime, "percent0"),
        "inequality" => ("gini", m.gini, "percent"),
        "faith" => ("faith_tension", s.faith.sectarian, "percent0"),
        "pandemic" => ("epidemic_activity", s.response.activity, "percent0"),
        "refugees" => ("refuge_strain", s.refuge.strain, "percent0"),
        "ills" => ("addiction", s.ills.addiction, "percent0"),
        "prisons" => ("prison_crowding", s.prisons.crowd(), "percent0"),
        _ => return None,
    })
}
fn rooted(card: Card, c: &Country, key: &str) -> Card { match root(c, key) { Some((topic, x, unit)) => card.fact(&format!("#concept.{topic}"), x, unit, topic), None => card } }
fn crowd(c: &Country, k: usize, f: impl Fn(&Group) -> f64) -> f64 {
    let (s, n) = c.regions.iter().filter_map(|r| r.groups.get(k)).fold((0.0, 0.0), |a, g| (a.0 + f(g) * g.size, a.1 + g.size));
    s / f64::max(n, 1e-9)
}
fn born(c: &Country, item: &str) -> Option<usize> { let year: i32 = item.parse().ok()?; c.society.generations.list.iter().position(|g| g.born == year) }

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let c = w.country(ask.country);
    let late = &w.late().country(ask.country).society;
    let (s, m, q) = (&c.society, &c.econ.m, &c.society.response);
    let policy = |k: &str| c.policy(ctx.data.policy(k));
    let share = |card: Card, k: &str| card.fact(&format!("#policy.{k}"), policy(k), "percent0", &format!("policy.{k}"));
    let people = c.population().max(1e-9);
    let group = || GroupKind::ALL.iter().position(|k| k.id() == ask.item);
    let creed = || FAITHS.iter().position(|k| *k == ask.item);
    let clergy = || creed().and_then(|i| s.faith.churches.iter().find(|h| h.faith as usize == i));
    let area = ask.region().map(|r| w.region(r));
    let told = if ask.sees { 1.0 } else { 1.0 - 0.85 * q.secrecy };
    let known = |f: fn(&Scourge) -> f64| KNOWN.iter().position(|k| *k == ask.item).and_then(|i| s.ills.known.get(i)).map(f);
    Some(match ask.concept {
        "cohesion" => Card::of(s.cohesion).fact("#concept.gini", m.gini, "percent", "gini").fact("#concept.radicalism", opinion::average(c, |g| g.radicalism), "percent", "radicalism").fact("#card.divided", opinion::polarization(c), "percent0", ""),
        "strikes" => share(Card::of(s.strikes).fact("#concept.unemployment", m.unemployment, "percent", "unemployment"), "union_rights").fact("#concept.approval", crowd(c, GroupKind::Workers.i(), |g| g.approval), "percent0", "group_approval/workers").fact("#concept.radicalism", crowd(c, GroupKind::Workers.i(), |g| g.radicalism), "percent", "group_radicalism/workers"),
        "public_issue" => rooted(Card::of(s.issues.iter().find(|x| x.0.strip_prefix("issue.") == Some(ask.item))?.1), c, ask.item),
        "approval_driver.*" => rooted(Card::of(*s.drivers.get(&format!("why.{}", ask.item))?), c, ask.item).fact("#concept.approval", c.politics.approval, "percent0", "approval"),
        "group_approval" => { let k = group()?; Card::of(crowd(c, k, |g| g.approval)).fact("#card.country_mean", opinion::average(c, |g| g.approval), "percent0", "approval").fact("#card.recent_shock", crowd(c, k, |g| g.shock), "signed", "") }
        "group_mood" => { let k = group()?; Card::of(crowd(c, k, |g| g.mood)).fact("#card.country_mean", s.mood, "percent0", "mood") }
        "group_radicalism" => { let k = group()?; Card::of(crowd(c, k, |g| g.radicalism)).fact("#card.country_mean", opinion::average(c, |g| g.radicalism), "percent", "radicalism").fact("#card.group_fear", crowd(c, k, |g| g.fear), "percent0", "") }
        "view.*" => {
            let a = ["econ", "social", "auth", "foreign"].iter().position(|x| *x == ask.item)?;
            Card::default().fact("#card.view_people", opinion::average(c, |g| g.views[a]), "signed", "").fact("#card.view_state", crate::stance(ctx.data, &c.policies)[a], "signed", "")
        }
        "graduates" => { let i = ["technical", "medical", "other", "vocational"].iter().position(|x| *x == ask.item)?; share(share(Card::of(late.graduates[i]).fact("#concept.education", s.education, "percent0", "education"), "engineering_focus"), "vocational_focus") }
        "displaced" => Card::of(s.refuge.displaced).fact("#card.share_people", s.refuge.displaced / people, "percent", ""),
        "refugees_abroad" => Card::of(s.refuge.abroad()).fact("#card.left_twelve", s.refuge.left_y, "people", "").fact("#card.came_home", s.refuge.back_y, "people", ""),
        "refugees_to" | "refugees_from" => {
            let list = if ask.concept == "refugees_to" { &s.refuge.out } else { &s.refuge.hosted };
            let other: usize = ask.item.parse().ok()?;
            let (all, topic) = if ask.concept == "refugees_to" { (s.refuge.abroad(), "refugees_abroad") } else { (s.refuge.guests(), "refugees_here") };
            Card::of(list.iter().find(|x| x.0.i() == other)?.1).fact(&format!("#concept.{topic}"), all, "people", topic)
        }
        "refugees_here" => share(Card::of(s.refuge.guests()).fact("#card.share_people", s.refuge.guests() / people, "percent", "").fact("#card.came_twelve", s.refuge.came_y, "people", ""), "integration_programs"),
        "refuge_strain" => Card::of(s.refuge.strain).fact("#concept.refugees_here", s.refuge.guests(), "people", "refugees_here").fact("#card.border_shut", s.refuge.closed, "percent0", ""),
        "refuge_cost" => Card::of(s.refuge.cost).fact("#concept.refugees_here", s.refuge.guests(), "people", "refugees_here").fact("#card.camps_budget", s.refuge.camps, "rate", ""),
        "region.danger" => { let r = area?; Card::of(*s.refuge.danger.get(c.regions.iter().position(|x| x.id == r.id)?)?).fact("#card.damage", r.damage, "percent0", "").fact("#concept.unrest", r.unrest, "percent0", "unrest") }
        "faith.*" => { let i = creed()?; let f = &s.faith; let first: f64 = c.regions.iter().map(|r| r.pop.faith.start[i] * r.pop.total()).sum::<f64>() / people; Card::of(faith::flock(c)[i]).fact("#card.at_start", first, "percent", "").fact("#concept.extremism", f.zeal[i], "percent0", &format!("extremism/{}", ask.item)).fact("#concept.faith_policy", -f.pressure[i], "signed", &format!("faith_policy/{}", ask.item)) }
        "religious_practice" => { let (x, first) = area.map_or_else(|| (faith::practice(c), faith::weigh(c, |x| x.practice0)), |r| (r.pop.faith.practice, r.pop.faith.practice0)); Card::of(x).fact("#card.usual_practice", first, "percent0", "").fact("#concept.education", s.education, "percent0", "education") }
        "faith_tension" => { let (x, first) = area.map_or((s.faith.sectarian, s.faith.sectarian0), |r| (r.pop.faith.tension, r.pop.faith.tension0)); share(Card::of(x).fact("#card.at_start", first, "percent0", ""), "minority_rights") }
        "faith_attacks" => Card::of(s.faith.attacks as f64).fact("#card.victims", s.faith.victims, "number", ""),
        "faith_policy" => { let i = creed()?; share(share(Card::of(-s.faith.pressure[i]).fact("#card.at_start", -s.faith.pressure0[i], "signed", ""), "religion_state"), "minority_rights") }
        "extremism" => { let i = creed()?; Card::of(s.faith.zeal[i]).fact("#card.at_start", s.faith.zeal0[i], "percent0", "").fact("#concept.faith_policy", -s.faith.pressure[i], "signed", &format!("faith_policy/{}", ask.item)).fact("#concept.grievance", s.faith.grievance[i], "percent0", "") }
        "clergy_influence" => { let h = clergy()?; Card::of(faith::influence(c, ctx.data, h)).fact("#card.believers", faith::flock(c)[h.faith as usize], "percent", &format!("faith.{}", ask.item)).fact("#concept.religious_practice", faith::practice(c), "percent0", "religious_practice").fact("#card.church_wealth", h.wealth, "percent0", "") }
        "clergy_stance" => { let h = clergy()?; let card = Card::of((h.stance + 1.0) / 2.0).fact("#card.at_start", (h.stance0 + 1.0) / 2.0, "percent0", "").fact("#card.church_funding", h.funding, "rate", "budget.churches"); if ask.sees { card.fact("#concept.clergy_captured", h.captured, "percent0", &format!("clergy_captured/{}", ask.item)) } else { card } }
        "clergy_stance_change" => { let h = clergy()?; Card::of(0.5 * (h.stance - h.stance0)).fact("#card.church_funding", h.funding, "rate", "budget.churches").fact("#concept.faith_policy", -s.faith.pressure[h.faith as usize], "signed", &format!("faith_policy/{}", ask.item)) }
        "clergy_captured" => { let h = clergy()?; Card::of(h.captured).fact("#card.church_funding", h.funding, "rate", "budget.churches") }
        "epidemic_cases" => Card::of(q.cases * told).fact("#concept.epidemic_deaths", q.dead * told, "people", "epidemic_deaths"),
        "epidemic_deaths" => Card::of(q.dead * told).fact("#card.dead_so_far", q.dead_total * told, "people", "").fact("#concept.epidemic_beds", q.load, "percent0", "epidemic_beds"),
        "epidemic_beds" => Card::of(q.load).fact("#concept.epidemic_cases", q.cases * told, "people", "epidemic_cases").fact("#concept.medics", s.ills.body.medics - 1.0, "signed", "medics"),
        "vaccinated" => Card::of(q.dosed).fact("#card.dose_will", plague::appetite(c), "percent0", "").fact("#card.dose_stock", q.stock, "people", "").fact("#concept.vaccine_doubt", q.doubt, "percent0", "vaccine_doubt"),
        "epidemic_activity" => Card::of(q.activity).fact("#epidemic_rule.lockdown", q.lockdown, "percent0", "epidemic_rule.lockdown").fact("#concept.epidemic_cases", q.cases * told, "people", "epidemic_cases"),
        "epidemic_rule.*" => { let i = plague::LEVELS.iter().position(|k| *k == ask.item).filter(|i| ask.sees || *i != 5)?; Card::of(plague::levels(c)[i]).fact("#concept.compliance", q.compliance, "percent0", "compliance") }
        "lessons_lost" => { if !s.folk.ready() { return None; } Card::of(10.0 * s.folk.pupils_missed(school_rules(ctx.data))).fact("#epidemic_rule.schools", q.shut_share, "percent0", "epidemic_rule.schools").fact("#card.lessons_adults", 10.0 * s.folk.adults_missed(school_rules(ctx.data)), "number1", "").fact("#card.parents_home", q.home, "percent", "") }
        "compliance" => Card::of(q.compliance).fact("#concept.trust", s.trust, "percent0", "trust").fact("#concept.restriction_fatigue", q.fatigue, "percent0", "restriction_fatigue").fact("#concept.vaccine_doubt", q.doubt, "percent0", "vaccine_doubt").fact("#card.fear_of_illness", q.fear, "percent0", ""),
        "restriction_fatigue" => Card::of(q.fatigue).fact("#epidemic_rule.lockdown", q.lockdown, "percent0", "epidemic_rule.lockdown").fact("#epidemic_rule.masks", q.masks, "percent0", "epidemic_rule.masks"),
        "vaccine_doubt" => Card::of(q.doubt).fact("#concept.trust", s.trust, "percent0", "trust").fact("#epidemic_rule.mandate", q.mandate, "percent0", "epidemic_rule.mandate").fact("#concept.restriction_fatigue", q.fatigue, "percent0", "restriction_fatigue"),
        "epidemic_cost" => Card::of(q.cost).fact("#card.share_gdp", q.cost * 12.0 / m.gdp.max(1e-9), "rate", ""),
        "addiction" => share(Card::of(late.ills.addiction).fact("#concept.overdoses", late.ills.overdoses, "people", "overdoses").fact("#card.long_jobless", s.ills.body.long, "percent", ""), "drug_policy"),
        "overdoses" => Card::of(late.ills.overdoses).fact("#concept.addiction", late.ills.addiction, "percent0", "addiction"),
        "antibiotic_resistance" => Card::of(late.ills.resistance).fact("#card.at_start", late.ills.resistance0, "percent0", "").fact("#param.society.health_care.antibiotics", s.ills.body.tools[5], "percent0", "health_tool.antibiotics"),
        "elder_care" => Card::of(s.ills.elder.clamp(0.0, 1.0)).fact("#card.old_per_worker", crate::ills::age(c, crate::rules::ills_rules(ctx.data)), "percent", "").fact("#card.nurses", s.graduates[1], "percent", "graduates/medical"),
        "group_burden" => { let k = group()?; let b = &s.ills.body; Card::of(b.load.get(k)?.iter().sum::<f64>() * 1000.0).fact("#concept.mental_illness", b.mind[k], "percent", "mental_illness").fact("#concept.hunger", b.hungry[k], "percent", "hunger") }
        "disease_cases" => Card::of(known(|x| x.cases)?).fact("#card.at_start", known(|x| x.usual)?, "people", ""),
        "disease_deaths" => Card::of(known(|x| x.dead)?),
        "disease_cover" => Card::of(known(|x| x.cover)?).fact("#param.society.health_care.vaccination", s.ills.body.tools[1], "percent0", "health_tool.vaccination"),
        "accord_doses" => Card::of(crate::pact::doses(w)).fact("#card.pact_members", w.plagues.accord.members.len() as f64, "number", "health_accord"),
        "generation" => { let g = &late.generations.list[born(c, ask.item)?]; let year = w.date.year(); Card::of(g.size).told("#card.age", format!("{}–{}", year - g.born - cohorts::SPAN + 1, year - g.born), "").fact("#card.share_people", g.size / people, "percent", "").fact("#concept.generation_trust", g.trust, "signed", &format!("generation_trust/{}", g.born)).fact("#concept.generation_protest", g.protest, "signed", &format!("generation_protest/{}", g.born)) }
        "generation_trust" => Card::of(late.generations.list[born(c, ask.item)?].trust).fact("#concept.trust", s.trust, "percent0", "trust"),
        "generation_protest" => Card::of(late.generations.list[born(c, ask.item)?].protest).fact("#concept.unrest", c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / people, "percent0", "unrest"),
        _ => return None,
    })
}
