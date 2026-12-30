use crate::{power::*, rules::rules};
use ni_core::prelude::*;
use ni_people::{make, ops, press, vitals};
use ni_politics::god;

const REGIMES: [(&str, Regime); 9] = [("parliamentary", Regime::Parliamentary), ("semi_presidential", Regime::SemiPresidential), ("presidential", Regime::Presidential), ("constitutional_monarchy", Regime::ConstitutionalMonarchy), ("absolute_monarchy", Regime::AbsoluteMonarchy), ("one_party", Regime::OneParty), ("theocracy", Regime::Theocracy), ("junta", Regime::Junta), ("autocracy", Regime::Autocracy)];
const PILLARS: [&str; 5] = ["army", "services", "elites", "clergy", "apparatus"];
const AXES: [&str; 4] = ["econ", "social", "auth", "foreign"];
const ILLS: [&str; 13] = ["heart_attack", "stroke", "pneumonia", "fall", "exhaustion", "surgery", "heart_failure", "cancer", "diabetes", "parkinson", "dementia", "liver", "frailty"];

pub fn regime_of(s: &str) -> Option<Regime> { REGIMES.iter().find(|r| r.0 == s).map(|r| r.1) }
pub fn regimes() -> Vec<&'static str> { REGIMES.iter().map(|r| r.0).collect() }

pub fn powers() -> Vec<Power> {
    use Scope::*;
    let secrets: Vec<String> = make::secret_keys().map(String::from).collect();
    vec![
        power("regime", POLITICS, States, vec![pick("regime", &regimes())], |w, a| { let r = regime_of(a.s("regime")); if a.aim.states.iter().all(|c| Some(w.country(*c).politics.regime) == r) { Err("this regime is already in place".into()) } else { Ok(Guess::new()) } }, regime),
        power("ruler", POLITICS, Person, vec![], able, |w, a| { let x = a.who(); let c = w.person(x).country; god::enthrone(w, a.ctx, c, x); Ok(()) }),
        power("party", POLITICS, States, vec![ask("party", Kind::Text), share("support", 0.0, 0.95, 0.5)], |w, a| party(w, a).map(|_| Guess::new()), back),
        power("election", POLITICS, States, vec![], votes, |w, a| { for c in a.aim.states.clone() { god::vote(w, a.ctx, c); } Ok(()) }),
        power("coup", POLITICS, States, vec![pick("pillar", &PILLARS)], plain, |w, a| { let p = PILLARS.iter().position(|x| *x == a.s("pillar")).unwrap_or(0) as u8; for c in a.aim.states.clone() { god::coup(w, a.ctx, c, p); } Ok(()) }),
        power("revolution", POLITICS, States, vec![flag("wins", true)], |w, a| if a.aim.states.iter().all(|c| w.country(*c).population() < rules(a.ctx.data).politics.rising_least) { Err("this state is too small for a revolution".into()) } else { Ok(Guess::new()) }, |w, a| { let wins = a.on("wins"); for c in a.aim.states.clone() { god::uprising(w, a.ctx, c, wins); } Ok(()) }),
        power("scandal", POLITICS, Person, vec![Field { id: "secret", given: json!("embezzlement"), kind: Kind::Choice(secrets), optional: false }, share("weight", 0.1, 1.0, 0.7)], able, scandal),
        power("death", POLITICS, Person, vec![], alive, |w, a| { ops::die(w, a.who(), None, ni_people::rules::rules(a.ctx.data)); Ok(()) }),
        power("illness", POLITICS, Person, vec![pick("illness", &ILLS)], able, |w, a| { let x = a.who(); if let Some(i) = vitals::of(a.ctx.data, a.s("illness")) { let mut rng = a.ctx.rng("god.illness", a.id as u64); vitals::strike(w, a.ctx, x, i, &mut rng); } Ok(()) }),
        power("recovery", POLITICS, Person, vec![], |w, a| { alive(w, a)?; let p = w.person(a.who()); if p.vitals.ills.is_empty() && p.vitals.away.is_none() && p.health > 0.95 { Err("this person is in good health".into()) } else { Ok(Guess::new()) } }, recover),
        power("convert", POLITICS, Person, vec![pick("axis", &AXES), num("shift", -2.0, 2.0, "signed", 0.8)], alive, |w, a| { let i = AXES.iter().position(|x| *x == a.s("axis")).unwrap_or(0); let d = a.n("shift"); let v = &mut w.person_mut(a.who()).views[i]; *v = (*v + d).clamp(-1.0, 1.0); Ok(()) }),
        power("attitude", POLITICS, Person, vec![ask("toward", Kind::Text), num("shift", -2.0, 2.0, "signed", 0.8)], |w, a| { alive(w, a)?; crate::target::subject(w, a.ctx.data, a.s("toward")).map(|_| Guess::new()) }, |w, a| { let e = crate::target::subject(w, a.ctx.data, a.s("toward"))?; let d = a.n("shift"); let v = w.person_mut(a.who()).opinion.entry(e).or_insert(0.0); *v = (*v + d).clamp(-1.0, 1.0); Ok(()) }),
    ]
}

fn alive(w: &World, a: &Cast) -> Result<Guess, String> { if w.person(a.who()).status == LifeStatus::Dead { Err("this person is dead".into()) } else { Ok(Guess::new()) } }
fn able(w: &World, a: &Cast) -> Result<Guess, String> { alive(w, a)?; if w.person(a.who()).active() { Ok(Guess::new()) } else { Err("this person is out of public life".into()) } }
fn votes(w: &World, a: &Cast) -> Result<Guess, String> { if a.aim.states.iter().any(|c| { let p = &w.country(*c).politics; p.regime.democratic() || p.regime == Regime::OneParty }) { Ok(Guess::new()) } else { Err("no elections are held under this regime".into()) } }
pub fn party(w: &World, a: &Cast) -> Result<(CountryId, usize), String> {
    let s = a.s("party").trim().to_lowercase();
    a.aim.states.iter().find_map(|c| w.country(*c).politics.parties.iter().enumerate().find(|(i, p)| p.live() && (i.to_string() == s || [&p.short, &p.name_en, &p.name_pl].iter().any(|n| n.to_lowercase() == s))).map(|(i, _)| (*c, i))).ok_or("no such party there".into())
}
fn back(w: &mut World, a: &mut Cast) -> Result<(), String> { let (c, i) = party(w, a)?; let k = a.n("support"); god::back(w.country_mut(c), i, k); a.note("party", EntityRef::Party(c, i as u8).to_string()); Ok(()) }
fn regime(w: &mut World, a: &mut Cast) -> Result<(), String> { let Some(r) = regime_of(a.s("regime")) else { return Ok(()) }; for c in a.aim.states.clone() { if w.country(c).politics.regime != r { god::regime(w, a.ctx, c, r); } } Ok(()) }
fn scandal(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let (x, key, k) = (a.who(), a.s("secret").to_string(), a.n("weight"));
    let year = w.date.year() - rule.politics.secret_age;
    let p = w.person_mut(x);
    let n = p.secrets.iter().position(|s| s.key == key && !s.public && !s.fake).unwrap_or_else(|| { p.secrets.push(Secret { key, args: args! {"year" => year}, severity: k, known_by: vec![], public: false, fake: false }); p.secrets.len() - 1 });
    p.secrets[n].severity = k;
    press::secret_out(w, a.ctx, x, n, None);
    Ok(())
}
fn recover(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let p = w.person_mut(a.who());
    p.vitals.ills.clear();
    (p.vitals.away, p.vitals.since, p.vitals.hush) = (None, None, false);
    p.health = p.health.max(rule.politics.health);
    p.stress *= rule.politics.stress;
    Ok(())
}
