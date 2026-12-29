use crate::{body, folk, plague, remedy};
use ni_core::prelude::*;

fn made(whole: f64, by: impl Iterator<Item = (String, f64)>, told: &[Told], rest: &str) -> Card {
    let mut parts: Vec<(String, f64)> = by.collect();
    for t in told { match parts.iter_mut().find(|p| p.0 == t.key) { Some(p) => p.1 += t.value, None => parts.push((t.key.clone(), t.value)) } }
    let left = whole - parts.iter().map(|p| p.1).sum::<f64>();
    parts.retain(|p| p.1.abs() >= 5e-4);
    parts.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    let mut out: Vec<CardPart> = parts.into_iter().map(|(k, x)| CardPart::new(format!("#{k}"), x).topic(match k.rsplit('.').next().unwrap_or("") { "approval" | "disapproval" => "approval", "mood" => "mood", "crime" => "crime", "radicalism" => "radicalism", "revolt" => "revolt", _ => "" })).collect();
    if left.abs() >= 5e-4 { out.push(CardPart::new(rest.to_string(), left)); }
    Card::of(whole).parts(out)
}

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let c = w.country(ask.country);
    let b = &c.society.ills.body;
    if ask.concept == "trust" {
        let (t, m) = (c.society.trust, &c.society.causes);
        if m.trust_by.is_empty() { return None; }
        let by = crate::opinion::TRUST.iter().zip(&m.trust_by).map(|(k, x)| (k.to_string(), *x));
        return Some(made(t, by, &m.trust_told, "#card.usual"));
    }
    if ask.concept == "unrest" {
        let m = &c.society.causes;
        let key = |v: &[f64]| crate::unrest::UNREST.iter().zip(v).map(|(k, x)| (k.to_string(), *x)).collect::<Vec<_>>();
        if let EntityRef::Region(r) = ask.subject { let r = c.regions.iter().find(|x| x.id == r)?; return Some(if r.sparks.is_empty() { Card::of(r.unrest) } else { made(r.unrest, key(&r.sparks).into_iter(), &[], "#why.unrest.events") }); }
        return (!m.unrest_by.is_empty()).then(|| made(c.unrest(), key(&m.unrest_by).into_iter(), &m.unrest_told, "#why.unrest.events"));
    }
    if ask.concept == "pathogen" {
        let g = w.plagues.list.iter().find(|g| g.id.to_string() == ask.item || g.name == ask.item)?;
        if g.known.is_none() && !ask.viewer.omniscient { return None; }
        let step = |d: Option<Date>| d.map_or("#pathogen.not_yet".to_string(), |d| format!("{}-{:02}", d.year(), d.month()));
        return Some(Card::words(format!("{} ({})", g.name, ctx.data.text(ask.lang, &format!("plague.{}", g.kind)))).fact("#concept.pathogen_knowledge", g.lore, "percent0", "pathogen_knowledge").fact("#pathogen.dead", g.dead, "people", "").fact("#pathogen.dosed", g.world_dosed, "percent0", "").told("#pathogen.genome", step(g.genome), "").told("#pathogen.test", step(g.test), "").told("#pathogen.trial", step(g.trial), "").told("#pathogen.vaccine", step(g.vaccine), "").told("#pathogen.drug", step(g.drug), ""));
    }
    if ask.concept == "pathogen_knowledge" { return w.plagues.list.iter().filter(|g| g.known.is_some() && g.over.is_none()).max_by(|x, y| x.new.total_cmp(&y.new)).map(|g| Card::of(g.lore).fact("#card.pathogen_error", 0.75 * (1.0 - g.lore), "percent0", "")); }
    if ask.concept == "health_accord" { let a = &w.plagues.accord; return Some(Card::of(a.teeth).fact("#card.pact_members", a.members.len() as f64, "number", "").fact("#card.pact_fund", a.fund, "usd", "").fact("#card.pact_doses", crate::pact::doses(w), "percent0", "")); }
    if !b.ready || b.load.len() < 10 { return None; }
    let people = c.population().max(1e-9);
    let per = |x: f64| x / people * 1e5;
    let at = |k: &str, list: &[&str]| list.iter().position(|x| *x == k);
    Some(match ask.concept {
        "life_expectancy" => {
            let mut causes: Vec<(usize, f64)> = (0..9).map(|q| (q, -0.095 * b.dead[q] / people * 1000.0 * (1.0 - 1.0 / b.risk[q].max(0.05)) * if q == 7 || q == 6 { 3.0 } else { 1.2 })).filter(|x| x.1.abs() > 0.05).collect();
            causes.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
            let card = Card::of(b.life).fact("#card.life_start", b.life0, "number1", "").fact("#concept.healthy_life", b.healthy, "number1", "healthy_life").fact("#card.life_calm", b.calm, "number1", "");
            causes.into_iter().fold(card, |card, (q, x)| card.fact(&format!("#cause_of_death.{}", CAUSES[q]), x, "life", &format!("death_cause.{}", CAUSES[q])))
        }
        "births_per_woman" => {
            let f = &c.society.folk;
            if !f.ready() { return None; }
            let r = folk_rules(ctx.data);
            Card::of(f.period).fact("#card.children_lasting", f.children, "number2", "").fact("#card.mothers_age", folk::age(f), "number1", "").fact("#card.mothers_schooled", folk::mothers(f, r), "percent0", "").fact("#card.planned", f.planned, "percent0", "").fact("#card.under5", folk::under5(f), "percent", "").parts(f.why.iter().filter(|x| x.1.abs() > 0.004).map(|(k, x)| CardPart::new(format!("#births_why.{k}"), x.exp() - 1.0).unit("signed")))
        }
        "median_age" | "old_burden" => {
            let f = &c.society.folk;
            if !f.ready() { return None; }
            let now = f.passed(w.date);
            let part = |lo, hi| f.aged(lo, hi, now).iter().sum::<f64>();
            let work = part(15, 65).max(1e-9);
            let (median, old) = (f.median(now), part(65, 200) / work);
            let card = if ask.concept == "median_age" { Card::of(median).fact("#concept.old_burden", old, "percent0", "old_burden") } else { Card::of(old).fact("#concept.median_age", median, "number1", "median_age") };
            card.fact("#card.young_burden", part(0, 15) / work, "percent0", "").fact("#card.men_army", f.aged(18, 27, now)[0], "people", "")
        }
        "population" => Card::of(people).fact("#concept.births", c.regions.iter().map(|r| r.pop.births_y).sum(), "people", "births").fact("#concept.deaths", c.regions.iter().map(|r| r.pop.deaths_y).sum(), "people", "deaths").fact("#concept.net_migration", c.society.migration, "people", "net_migration"),
        "life_men" | "life_women" => Card::of(folk::life_of(&c.society.folk, usize::from(ask.concept == "life_women"))).fact("#concept.life_expectancy", b.life, "number1", "life_expectancy"),
        "town_share" => {
            let t = &c.society.towns;
            let card = Card::of(crate::towns::urban(c)).fact("#card.moved_to_towns", t.moved, "people", "").fact("#concept.slum_share", crate::towns::poor(c), "percent", "slum_share");
            crate::towns::WHY.iter().map(|k| (k, t.why.get(*k).copied().unwrap_or(0.0))).filter(|x| x.1.abs() > 0.0005).fold(card, |a, (k, x)| a.fact(&format!("#town_why.{k}"), x, "signed", ""))
        }
        "slum_share" => Card::of(crate::towns::poor(c)).fact("#card.slum_people", crate::towns::slums(c) * people, "people", "").fact("#concept.town_share", crate::towns::urban(c), "percent", "town_share"),
        "births" => Card::of(c.regions.iter().map(|r| r.pop.births_y).sum()).fact("#concept.births_per_woman", c.society.folk.period, "number2", "births_per_woman"),
        "deaths" => Card::of(c.regions.iter().map(|r| r.pop.deaths_y).sum()).fact("#concept.life_expectancy", b.life, "number1", "life_expectancy").parts((0..9).map(|q| CardPart::new(format!("#cause_of_death.{}", CAUSES[q]), b.dead[q]).topic(format!("death_cause.{}", CAUSES[q])).unit("people"))),
        "school_age" => Card::of(c.society.folk.aged(6, 19, c.society.folk.passed(w.date)).iter().sum()),
        "army_age" => Card::of(c.society.folk.aged(18, 27, c.society.folk.passed(w.date))[0]).fact("#concept.population", people, "people", "population"),
        "net_migration" => Card::of(c.society.migration).fact("#card.came", c.society.folk.came, "people", "").fact("#card.left", c.society.folk.left, "people", "").fact("#card.born_abroad", c.society.foreign_born, "percent", ""),
        "healthy_life" => Card::of(b.healthy).fact("#concept.life_expectancy", b.life, "number1", "life_expectancy"),
        "death_cause.*" => {
            let q = at(ask.item, &CAUSES)?;
            let mut why: Vec<(usize, f64)> = b.why.get(q)?.iter().copied().enumerate().filter(|x| x.1.abs() > 0.004).collect();
            why.sort_by(|x, y| y.1.abs().total_cmp(&x.1.abs()));
            why.into_iter().take(6).fold(Card::of(per(b.dead[q])).fact("#card.deaths_year", b.dead[q], "people", ""), |card, (r, x)| card.fact(&format!("#health_risk.{}", RISKS[r]), x.exp() - 1.0, "signed", &format!("health_risk.{}", RISKS[r])))
        }
        "health_risk.*" => {
            let r = at(ask.item, &RISKS)?;
            let card = Card::of(b.now[r] - 1.0);
            match r { 0 => card.fact("#card.smokers", b.fact("smoke") * b.now[0], "percent", ""), 1 => card.fact("#card.litres", b.fact("alcohol") * b.now[1], "number1", ""), 2 => card.fact("#card.diabetics", b.fact("diabetes") * b.now[2], "percent", ""), 3 => card.fact("#card.dust", b.fact("pm25") * b.now[3], "number1", ""), 5 => card.fact("#concept.medics", b.medics - 1.0, "signed", "medics"), 7 => card.fact("#concept.suicides", per(b.suicides), "number1", "suicides"), _ => card }
        }
        "mental_illness" => {
            let sizes: Vec<f64> = (0..10).map(|k| c.regions.iter().map(|r| r.groups[k].size).sum()).collect();
            let all = sizes.iter().sum::<f64>().max(1e-9);
            let mut card = Card::of(b.mind.iter().zip(&sizes).map(|(m, s)| m * s).sum::<f64>() / all).fact("#card.long_jobless", b.long, "percent", "unemployment").fact("#concept.suicides", per(b.suicides), "number1", "suicides");
            for (k, m) in b.mind.iter().enumerate() { if sizes[k] / all > 0.02 { card = card.fact(&format!("#group.{}", GroupKind::ALL[k].id()), *m, "percent", ""); } }
            card
        }
        "suicides" => Card::of(per(b.suicides)).fact("#card.deaths_year", b.suicides, "people", "").fact("#concept.unemployment", c.econ.m.unemployment, "percent", "unemployment").fact("#card.long_jobless", b.long, "percent", ""),
        "hunger" => Card::of(b.lacking).fact("#card.hungry_start", b.lacking0, "percent", "").fact("#card.kcal", b.eaten, "number", "").fact("#card.kcal_start", b.fact("kcal"), "number", "").fact("#card.starved", b.starved, "people", ""),
        "food_eaten" => Card::of(b.eaten).fact("#card.kcal_start", b.fact("kcal"), "number", "").fact("#concept.food_aid", b.relief * b.fact("kcal"), "number", "food_aid").fact("#concept.hunger", b.lacking, "percent", "hunger"),
        "food_aid" => Card::of(b.relief * b.fact("kcal")).fact("#concept.food_eaten", b.eaten, "number", "food_eaten"),
        "starved" => Card::of(b.starved).fact("#concept.hunger", b.lacking, "percent", "hunger"),
        "medics" => Card::of(b.medics - 1.0).fact("#card.trainees", b.trainees - 1.0, "signed", "").fact("#card.need", b.need - 1.0, "signed", ""),
        "unfit" => Card::of(b.unfit).fact("#card.sick_days", b.sick, "percent", "").fact("#card.recruits", body::fitness(c) - 1.0, "signed", ""),
        "health_tool.*" => { let i = at(ask.item, &CARE)?; Card::of(b.tools[i]).fact("#card.level_start", b.tools0[i], "percent0", "").fact("#card.tool_cost", body::cost(i) * b.tools[i], "rate", "") }
        "known_disease.*" => {
            let s = c.society.ills.known.get(at(ask.item, &KNOWN)?)?;
            Card::of(s.cases / people * 1e5).fact("#card.cases_year", s.cases, "people", "").fact("#card.deaths_year", s.dead, "people", "").fact("#card.cover", s.cover, "percent0", "").fact("#card.campaign", if s.until > w.date { s.effort } else { 0.0 }, "percent0", "")
        }
        "vaccine_share" => Card::of(remedy::makers(w)[c.id.i()]).fact("#card.plant", c.society.response.plant, "signed", "").fact("#card.race_months", plague::race_months(c), "months", ""),
        _ => return None,
    })
}
