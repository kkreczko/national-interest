use crate::{power::*, rules::{Rules, rules}};
use ni_core::{prelude::*, rayon::prelude::*};
use ni_society::{body, plague, scourge};

const KINDS: [&str; 5] = ["influenza", "coronavirus", "filovirus", "bacterial", "paramyxo"];
fn opt(id: &'static str, min: f64, max: f64, unit: &'static str) -> Field { maybe(id, Kind::Number { min, max, unit }) }

pub fn powers() -> Vec<Power> {
    use Scope::*;
    vec![
        power("plague", DISEASE, Regions, vec![pick("disease", &["coronavirus", "influenza", "filovirus", "bacterial", "paramyxo"]), opt("spread", 0.8, 18.0, "times"), opt("lethality", 0.0, 0.95, "share"), opt("incubation", 1.0, 60.0, "days"), opt("illness", 1.0, 90.0, "days"), opt("silent", 0.0, 0.95, "share"), opt("season", 0.0, 0.9, "share"), opt("immunity", 1.0, 600.0, "months"), opt("mutation", 0.0, 10.0, "times"), pick("medicine", &["new", "known", "vaccine"]), num("cases", 1.0, 1_000_000.0, "people", 100.0)], foresee, release),
        power("cure", DISEASE, World, vec![maybe("plague", Kind::Text)], live, cure),
        power("vaccine", DISEASE, World, vec![maybe("plague", Kind::Text), maybe("maker", Kind::State)], unready, vaccine),
        power("outbreak", DISEASE, States, vec![pick("disease", &["measles", "cholera", "plague", "polio"]), share("share", 0.0001, 0.3, 0.02)], known, outbreak),
        power("eradicate", DISEASE, World, vec![pick("disease", &KNOWN)], known, eradicate),
        power("health", DISEASE, States, vec![num("years", -30.0, 25.0, "years", 5.0)], shape, shift),
    ]
}

fn mean(w: &World, lethal: &[f64]) -> f64 {
    let v: Vec<(f64, f64)> = w.countries.par_iter().map(|c| c.regions.iter().fold((0.0, 0.0), |s, r| r.pop.ages.iter().zip(lethal).fold(s, |s, (a, l)| { let n: f64 = a.iter().sum(); (s.0 + n * l, s.1 + n) }))).collect();
    let (a, b) = v.into_iter().fold((0.0, 0.0), |s, x| (s.0 + x.0, s.1 + x.1));
    a / b.max(1e-9)
}
fn foresee(w: &World, a: &Cast) -> Result<Guess, String> {
    if !w.plagues.ready { return Err("the disease model is not running in this world".into()); }
    let Some(k) = plague::kinds(a.ctx.data).0.iter().find(|k| k.id == a.s("disease")) else { return Err("unknown disease".into()) };
    let r0 = a.get("spread").as_f64().unwrap_or(k.r0);
    let lethal = a.get("lethality").as_f64().unwrap_or_else(|| mean(w, &k.lethal));
    let mut hit: f64 = 0.5;
    for _ in 0..60 { hit = 1.0 - (-r0 * hit).exp(); }
    let people: f64 = w.countries.iter().map(Country::population).sum();
    Ok(guess(&[("spread", r0), ("lethality", lethal), ("infected_unchecked", if r0 > 1.0 { hit } else { 0.0 }), ("dead_unchecked", if r0 > 1.0 { hit * lethal * people * 1000.0 } else { 0.0 })]))
}
fn release(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let now = w.date;
    let first = largest(w, &a.aim.regions);
    let i = plague::unleash(w, a.ctx.data, KINDS.iter().find(|k| **k == a.s("disease")).copied().unwrap_or(KINDS[1]), first).ok_or("unknown disease")?;
    let usual = mean(w, &w.plagues.list[i].lethal);
    let sizes: Vec<(RegionId, CountryId, f64)> = a.aim.regions.iter().map(|r| (*r, w.owner(*r), w.region(*r).pop.total().max(1.0))).collect();
    let all: f64 = sizes.iter().map(|x| x.2).sum();
    let g = &mut w.plagues.list[i];
    if let Some(x) = a.get("spread").as_f64() { g.r0 = x; }
    if let Some(x) = a.get("lethality").as_f64() { let k = x / usual.max(1e-12); for v in [&mut g.lethal, &mut g.lethal0] { v.iter_mut().for_each(|l| *l = (*l * k).min(rule.disease.lethal_most)); } }
    if let Some(x) = a.get("incubation").as_f64() { g.latent = x; }
    if let Some(x) = a.get("illness").as_f64() { g.sick = x; }
    if let Some(x) = a.get("silent").as_f64() { g.hidden = x; }
    if let Some(x) = a.get("season").as_f64() { g.season = x; }
    if let Some(x) = a.get("immunity").as_f64() { g.memory = x; }
    if let Some(x) = a.get("mutation").as_f64() { g.mutation = x; }
    for (r, c, n) in sizes { g.spots[r.i()].i = (a.n("cases") / 1000.0 * n / all / n).min(rule.disease.seeded); g.reached.insert(c); }
    let (name, id) = (g.name.clone(), g.id);
    if a.s("medicine") != "new" { g.known = Some(now); }
    if a.s("medicine") == "vaccine" { dose(rule, w, i, None); }
    a.note("plague", name);
    a.note("number", id);
    Ok(())
}
fn matches(w: &World, a: &Cast) -> Vec<usize> { let s = a.s("plague"); (0..w.plagues.list.len()).filter(|i| { let g = &w.plagues.list[*i]; (g.over.is_none() || g.endemic) && (s.is_empty() || g.name == s || g.id.to_string() == s) }).collect() }
fn live(w: &World, a: &Cast) -> Result<Guess, String> { let n = matches(w, a).len(); if n == 0 { Err("no such disease is spreading".into()) } else { Ok(guess(&[("plagues", n as f64)])) } }
fn unready(w: &World, a: &Cast) -> Result<Guess, String> { live(w, a)?; let n = matches(w, a).into_iter().filter(|i| w.plagues.list[*i].vaccine.is_none()).count(); if n == 0 { Err("a vaccine already exists".into()) } else { Ok(guess(&[("plagues", n as f64)])) } }

fn cure(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let now = w.date;
    let mut names = vec![];
    for i in matches(w, a) {
        let g = &mut w.plagues.list[i];
        for s in &mut g.spots { s.r = (s.r + s.e + s.i).min(1.0); (s.e, s.i, s.new) = (0.0, 0.0, 0.0); }
        (g.over, g.endemic, g.new, g.level, g.gone) = (Some(now), false, 0.0, 0.0, Some(now));
        names.push(g.name.clone());
        if g.known.is_none() { continue; }
        let mut e = Event::new("plague.over", rule.disease.news_over).entity(EntityRef::Region(g.origin)).args(args! {"plague" => g.name.clone(), "dead" => (g.dead * 1000.0).round(), "countries" => g.reached.len()});
        e.countries = g.reached.iter().copied().collect();
        w.emit(e);
    }
    a.note("plague", names.join(", "));
    Ok(())
}
fn dose(rule: &Rules, w: &mut World, i: usize, maker: Option<CountryId>) -> Option<String> {
    let now = w.date;
    let best = w.plagues.list[i].progress.iter().max_by(|x, y| x.1.total_cmp(y.1)).map(|x| *x.0);
    let rich = w.countries.iter().filter(|c| c.alive()).max_by(|x, y| { let k = |c: &Country| c.tech.year("biotech") * rule.disease.maker_year + c.econ.m.gdp / c.econ.m.fx.max(1e-9) / 1e6; k(x).total_cmp(&k(y)) }).map(|c| c.id);
    let c = maker.or(best.filter(|c| w.country(*c).alive())).or(rich)?;
    let g = &mut w.plagues.list[i];
    g.known = g.known.or(Some(now));
    (g.vaccine, g.maker) = (Some(now), Some(c));
    (g.genome, g.test, g.trial) = (g.genome.or(Some(now)), g.test.or(Some(now)), g.trial.or(Some(now)));
    let name = g.name.clone();
    for o in &mut w.countries { o.society.response.dosed = 0.0; o.society.response.stock = 0.0; }
    let mut e = Event::new("plague.vaccine", rule.disease.news_vaccine).country(c).entity(EntityRef::Country(c)).args(args! {"plague" => name.clone(), "country" => EntityRef::Country(c)});
    e.countries.extend(w.country_ids().filter(|o| *o != c));
    w.emit(e);
    Some(name)
}
fn vaccine(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let maker = a.state(w, "maker");
    let mut names = vec![];
    for i in matches(w, a) { if w.plagues.list[i].vaccine.is_none() { names.extend(dose(rule, w, i, maker)); } }
    a.note("plague", names.join(", "));
    Ok(())
}

fn disease(a: &Cast) -> Result<usize, String> { KNOWN.iter().position(|k| *k == a.s("disease")).ok_or("unknown disease".into()) }
fn known(w: &World, a: &Cast) -> Result<Guess, String> {
    let d = disease(a)?;
    if !w.plagues.ready { return Err("the disease model is not running in this world".into()); }
    if w.countries.iter().all(|c| c.society.ills.known.is_empty()) { return Err("let the first month pass before touching known diseases".into()); }
    if w.plagues.gone.contains_key(KNOWN[d]) { return Err("this disease no longer exists".into()); }
    let sum = |f: fn(&Scourge) -> f64| w.countries.iter().filter_map(|c| c.society.ills.known.get(d)).map(f).sum::<f64>() * 1000.0;
    Ok(guess(&[("cases_year", sum(|s| s.cases)), ("dead_year", sum(|s| s.dead))]))
}
fn outbreak(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let (d, k) = (disease(a)?, a.n("share"));
    for c in a.aim.states.clone() { scourge::ignite(w.country_mut(c), d, k); }
    a.note("disease", format!("#disease.{}", KNOWN[d]));
    Ok(())
}
fn eradicate(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let d = disease(a)?;
    scourge::wipe(w, d);
    let mut e = Event::new("disease.eradicated", rule.disease.news_gone).args(args! {"disease" => format!("#disease.{}", KNOWN[d])});
    e.countries = w.country_ids().collect();
    w.emit(e);
    a.note("disease", format!("#disease.{}", KNOWN[d]));
    Ok(())
}
fn shape(w: &World, a: &Cast) -> Result<Guess, String> {
    let rule = rules(a.ctx.data);
    let list: Vec<&Country> = a.aim.states.iter().map(|c| w.country(*c)).filter(|c| c.society.ills.body.ready).collect();
    if list.is_empty() { return Err("let the first month pass before changing health".into()); }
    let n: f64 = list.iter().map(|c| c.population()).sum::<f64>().max(1e-9);
    let life = list.iter().map(|c| c.society.ills.body.calm * c.population()).sum::<f64>() / n;
    Ok(guess(&[("life_now", life), ("life_after", (life + a.n("years")).clamp(rule.disease.life[0], rule.disease.life[1]))]))
}
fn shift(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let years = a.n("years");
    let mut moved = 0.0;
    for c in &a.aim.states { moved += body::shift(w.country_mut(*c), years); }
    a.note("years", moved / a.aim.states.len().max(1) as f64);
    Ok(())
}
