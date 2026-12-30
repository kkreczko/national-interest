use crate::{politics::regime_of, power::*, rules::{Rules, rules}};
use ni_core::prelude::*;
use ni_nations::god as nations;
use ni_people::make::{self, Maker, Spec};
use ni_politics::god;

const PERSONAL: [&str; 6] = ["constitutional_monarchy", "absolute_monarchy", "one_party", "theocracy", "junta", "autocracy"];
const HEIRS: [&str; 3] = ["clear", "disputed", "none"];
const SCOPES: [&str; 4] = ["everything", "technology", "energy", "finance"];

pub fn powers() -> Vec<Power> {
    use Scope::*;
    let view = |id| num(id, -1.0, 1.0, "signed", 0.0);
    vec![
        power("throne", POLITICS, States, vec![pick("regime", &PERSONAL), pick("ruler", &["new", "present"]), maybe("name", Kind::Text), num("age", 21.0, 95.0, "years", 55.0), flag("female", false), pick("heir", &HEIRS)], thrones, throne),
        power("party_new", POLITICS, States, vec![maybe("name_pl", Kind::Text), ask("name_en", Kind::Text), pick("kind", god::kinds()), view("econ"), view("social"), view("auth"), view("foreign"), share("support", 0.0, 0.95, 0.1), maybe("leader", Kind::Text), flag("governs", false)], new_party, make_party),
        power("party_ban", POLITICS, States, vec![ask("party", Kind::Text), flag("on", true)], |w, a| { let (c, i) = named(w, a)?; let p = &w.country(c).politics; let on = a.on("on"); if p.parties[i].banned == on { return Err(if on { "this party is already banned" } else { "this party is legal" }.into()); } if on && p.governing(i as u8) { return Err("the governing party cannot be banned; change the government first".into()); } Ok(Guess::new()) }, |w, a| { let (c, i) = named(w, a)?; let on = a.on("on"); god::outlaw(w, a.ctx, c, i as u8, on); a.note("party", EntityRef::Party(c, i as u8).to_string()); Ok(()) }),
        power("ballot", POLITICS, States, vec![num("after", 1.0, 120.0, "months", 6.0)], |w, a| if a.aim.states.iter().any(|c| votes(w, *c)) { Ok(Guess::new()) } else { Err("no elections are held under this regime".into()) }, |w, a| { let m = a.n("after").round() as i32; for c in a.aim.states.clone() { if votes(w, c) { god::call(w, c, m); } } Ok(()) }),
        power("policy", POLITICS, States, vec![ask("policy", Kind::Policy), num("value", -1000.0, 1000.0, "level", 0.5)], |w, a| { let d = &a.ctx.data.policies[a.policy("policy").i()]; let v = a.n("value"); if v < d.min - 1e-9 || v > d.max + 1e-9 { return Err(format!("“value” must lie between {} and {}", d.min, d.max)); } let p = a.policy("policy"); if a.aim.states.iter().all(|c| (w.country(*c).policy(p) - v).abs() < 1e-9) { Err("nothing would change in these states".into()) } else { Ok(Guess::new()) } }, |w, a| { let ops = vec![LawOp::SetPolicy { policy: a.s("policy").into(), value: a.n("value") }]; for c in a.aim.states.clone() { law(w, a, c, &ops)?; } Ok(()) }),
        power("ownership", MONEY, States, vec![pick("owner", &["private", "state"]), pick("what", &["everything", "firms", "services"]), share("paid", 0.0, 1.0, 1.0)], |w, a| if a.aim.states.iter().any(|c| !swaps(w, a, *c).is_empty()) { Ok(Guess::new()) } else { Err("nothing would change in these states".into()) }, |w, a| { let mut n = 0; for c in a.aim.states.clone() { let ops = swaps(w, a, c); n += ops.len(); law(w, a, c, &ops)?; } a.note("changes", n); Ok(()) }),
        power("control", POLITICS, States, vec![pick("who", &["algorithm", "model"])], |w, a| if a.aim.states.iter().any(|c| !matches!(w.country(*c).controller, Controller::Player { .. })) { Ok(Guess::new()) } else { Err("a player leads this state".into()) }, |w, a| { let model = a.s("who") == "model"; for c in a.aim.states.clone() { let c = w.country_mut(c); if !matches!(c.controller, Controller::Player { .. }) { c.controller = if model { Controller::Llm { profile: String::new() } } else { Controller::Algorithm }; } } Ok(()) }),
        power("bloc_found", WAR, States, vec![ask("name", Kind::Text), pick("kind", &["alliance", "union"]), maybe("led_by", Kind::State)], |w, a| { let name = title(a)?; if nations::blocs(w).iter().any(|b| b.eq_ignore_ascii_case(&name)) { return Err("a bloc of this name already exists".into()); } let n = club(w, a).len(); if n < 2 { Err("a bloc needs at least two states".into()) } else { Ok(guess(&[("states", n as f64)])) } }, |w, a| { let list = club(w, a); let name = title(a)?; nations::found(w, &list, &name, a.s("kind") == "union"); Ok(()) }),
        power("bloc_join", WAR, States, vec![ask("bloc", Kind::Bloc)], |w, a| moving(w, a, false), |w, a| { let b = bloc(w, a)?; for c in a.aim.states.clone() { nations::join(w, c, &b); } Ok(()) }),
        power("bloc_leave", WAR, States, vec![ask("bloc", Kind::Bloc)], |w, a| moving(w, a, true), |w, a| { let b = bloc(w, a)?; for c in a.aim.states.clone() { if w.country(c).in_bloc(&b) { nations::leave(w, c, &b); } } Ok(()) }),
        power("bloc_end", WAR, World, vec![ask("bloc", Kind::Bloc)], |w, a| { let b = bloc(w, a)?; let n = w.countries.iter().filter(|c| c.alive() && c.in_bloc(&b)).count(); if n == 0 { Err("this bloc has no members".into()) } else { Ok(guess(&[("states", n as f64)])) } }, |w, a| { let b = bloc(w, a)?; let n = nations::dissolve(w, &b); let args = args! {"bloc" => b, "count" => n}; let cause = natural(w, "dissolved", args.clone()); seen(w, "dissolved", rules(a.ctx.data).order.news, None, None, cause, args); Ok(()) }),
        power("sanctions", WAR, States, vec![ask("by", Kind::Place), pick("scope", &SCOPES), flag("on", true)], |w, a| { let n = bans(w, a).len(); if n == 0 { Err("nothing would change between these states".into()) } else { Ok(guess(&[("states", a.aim.states.len() as f64)])) } }, |w, a| { let (on, scope) = (a.on("on"), a.s("scope").to_string()); for (x, y) in bans(w, a) { if on { nations::sanction(w, a.ctx, x, y, &scope); } else { nations::lift(w, x, y); } } Ok(()) }),
        power("join_war", WAR, States, vec![ask("side", Kind::State)], |w, a| { let side = a.state(w, "side").ok_or("name the states")?; if !w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&side) || x.defenders.contains(&side))) { return Err("these states are not at war".into()); } if a.aim.states.iter().all(|c| *c == side) { Err("choose another country".into()) } else { Ok(Guess::new()) } }, |w, a| { let side = a.state(w, "side").unwrap_or_default(); let mut n = 0; for c in a.aim.states.clone() { if c != side { n += nations::enlist(w, c, side); } } let stands = |c: &CountryId| *c != side && w.wars.iter().any(|x| x.until.is_none() && [&x.attackers, &x.defenders].iter().any(|s| s.contains(c) && s.contains(&side))); if n == 0 && !a.aim.states.iter().any(stands) { return Err("these states are already at war".into()); } Ok(()) }),
        power("occupy", WAR, Regions, vec![ask("by", Kind::State)], |w, a| { let by = a.state(w, "by").ok_or("name the states")?; taken(w, a, by).map(|v| guess(&[("living_there", v.iter().map(|r| w.region(*r).pop.total()).sum::<f64>() * 1000.0)])) }, |w, a| { let by = a.state(w, "by").unwrap_or_default(); let list = taken(w, a, by)?; a.note("regions", list.len()); for r in list { hold(w, r, Some(by)); } Ok(()) }),
        power("withdraw", WAR, States, vec![maybe("from", Kind::Place)], |w, a| { let n = held(w, a).len(); if n == 0 { Err("these states occupy no land there".into()) } else { Ok(guess(&[("regions", n as f64)])) } }, |w, a| { let list = held(w, a); a.note("regions", list.len()); for r in list { hold(w, r, None); } Ok(()) }),
        power("puppet", WAR, States, vec![ask("master", Kind::State), flag("on", true)], |w, a| { let m = a.state(w, "master").ok_or("name the states")?; let on = a.on("on"); let tied = |c: CountryId| w.warfare.puppets.iter().any(|p| p.country == c && p.master == m); if a.aim.states.iter().all(|c| *c == m) { return Err("choose another country".into()); } if a.aim.states.iter().filter(|c| **c != m).all(|c| tied(*c) == on || on && crate::war::fighting(w, *c, m)) { Err("nothing would change between these states".into()) } else { Ok(Guess::new()) } }, |w, a| { let m = a.state(w, "master").unwrap_or_default(); let on = a.on("on"); for c in a.aim.states.clone() { if c != m && w.warfare.puppets.iter().any(|p| p.country == c && p.master == m) != on && !(on && crate::war::fighting(w, c, m)) { nations::puppet(w, c, m, on); } } Ok(()) }),
        power("walls", WAR, States, vec![pick("lane", &["people", "everything"]), num("months", 0.0, 240.0, "months", 0.0)], plain, |w, a| { let (all, m) = (a.s("lane") == "everything", a.n("months").round() as i32); let mut n = 0; for c in a.aim.states.clone() { n += nations::wall(w, a.ctx, c, all, m); if m == 0 { let d = a.ctx.data; let ops: Vec<LawOp> = [("immigration", 0.0), ("border_control", 1.0)].into_iter().filter(|(k, v)| (w.country(c).policy(d.policy(k)) - v).abs() > 1e-9).map(|(k, v)| LawOp::SetPolicy { policy: k.into(), value: v }).collect(); n += ops.len(); law(w, a, c, &ops)?; } } a.note("borders", n); a.until = a.last(w); if n == 0 { Err("nothing would change in these states".into()) } else { Ok(()) } }),
        power("trust", NEWS, States, vec![share("level", 0.02, 1.0, 0.1)], plain, |w, a| { let k = a.n("level"); for c in a.aim.states.clone() { let s = &mut w.country_mut(c).society; s.trust = k; s.anchor_trust = None; } Ok(()) }),
        power("patron", POLITICS, Person, vec![ask("by", Kind::State), Field { id: "secret", given: json!("bribe_taken"), kind: Kind::Choice(make::secret_keys().map(String::from).collect()), optional: false }, share("weight", 0.1, 1.0, 0.8)], |w, a| { let x = w.person(a.who()); if !x.active() { return Err("this person is out of public life".into()); } if a.state(w, "by") == Some(x.country) { Err("choose another country".into()) } else { Ok(Guess::new()) } }, owe),
    ]
}

fn votes(w: &World, c: CountryId) -> bool { let r = w.country(c).politics.regime; r.democratic() || r == Regime::OneParty }
fn named(w: &World, a: &Cast) -> Result<(CountryId, usize), String> {
    let s = a.s("party").trim().to_lowercase();
    a.aim.states.iter().find_map(|c| w.country(*c).politics.parties.iter().enumerate().find(|(i, p)| p.dissolved.is_none() && p.pending.is_none() && (i.to_string() == s || [&p.short, &p.name_en, &p.name_pl].iter().any(|n| n.to_lowercase() == s))).map(|(i, _)| (*c, i))).ok_or("no such party there".into())
}
fn law(w: &mut World, a: &Cast, c: CountryId, ops: &[LawOp]) -> Result<(), String> {
    if ops.is_empty() { return Ok(()); }
    let ops = ni_core::laws::validate(w, a.ctx.data, c, ops)?;
    ni_core::laws::enact(w, a.ctx.data, c, &ops, a.cause);
    Ok(())
}
fn swaps(w: &World, a: &Cast, c: CountryId) -> Vec<LawOp> {
    let (state, what, paid) = (a.s("owner") == "state", a.s("what"), a.n("paid"));
    let co = w.country(c);
    let mut v = vec![];
    if what != "services" { v.extend(co.firms.iter().filter(|f| !f.bankrupt && (f.ownership == Ownership::State) != state).map(|f| if state { LawOp::Nationalize { firm: f.id, compensation: paid } } else { LawOp::Privatize { firm: f.id, share: 1.0 } })); }
    if what != "firms" {
        let to = if state { Provider::State } else { Provider::Firms };
        v.extend(co.institutions.list.iter().filter(|(_, i)| i.now.provider != to && i.now.provider != Provider::Nobody).map(|(k, _)| LawOp::Institution { institution: k.clone(), provider: Some(to), funding: None, access: None, scope: None, months: 0, compensation: paid }));
    }
    v
}

fn thrones(w: &World, a: &Cast) -> Result<Guess, String> {
    let r = regime_of(a.s("regime"));
    let same = |c: &CountryId| { let p = &w.country(*c).politics; Some(p.regime) == r && a.s("ruler") == "present" && p.ruler.as_ref().is_some_and(|x| (x.clarity - clarity(a)).abs() < 1e-9) };
    if a.aim.states.iter().all(same) { return Err("this regime is already in place".into()); }
    if !a.s("name").trim().is_empty() && a.aim.states.len() > 1 { return Err("one name fits one state only".into()); }
    Ok(guess(&[("states", a.aim.states.len() as f64)]))
}
fn clarity(a: &Cast) -> f64 { HEIRS.iter().position(|x| *x == a.s("heir")).map_or(0.0, |i| rules(a.ctx.data).order.clarity[i]) }
fn role(r: Regime) -> Role { match r { Regime::AbsoluteMonarchy | Regime::ConstitutionalMonarchy => Role::Royal, Regime::Theocracy => Role::Cleric, Regime::Junta => Role::Officer, _ => Role::Politician } }
fn throne(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let Some(now) = regime_of(a.s("regime")) else { return Ok(()) };
    let (fresh, age, female) = (a.s("ruler") == "new", a.n("age").round() as i32, a.params.get("female").and_then(Value::as_bool));
    let name = a.s("name").trim().to_string();
    let year = w.date.year();
    for c in a.aim.states.clone() {
        if w.country(c).politics.regime != now { god::regime(w, a.ctx, c, now); }
        let p = &w.country(c).politics;
        let party = p.government.coalition.first().copied().filter(|_| !matches!(now, Regime::AbsoluteMonarchy | Regime::ConstitutionalMonarchy | Regime::Theocracy));
        let present = p.ruler.as_ref().and_then(|r| r.person).filter(|x| w.people.get(x.i()).is_some_and(|x| x.country == c && x.active()));
        let role = role(now);
        let mut m = Maker::new(w, a.ctx.data, c, a.ctx.rng("god.throne", (a.id as u64) << 16 | c.0 as u64));
        let who = match present.filter(|_| !fresh) {
            Some(x) => x,
            None => {
                let old = if a.aim.states.len() > 1 { None } else { Some(year - age) };
                let who = m.person(w, role, Spec { party, name: Some(name.clone()), female, born: old, influence: rule.order.ruler_influence, wealth: rule.order.ruler_wealth, ..Default::default() });
                a.note("ruler", EntityRef::Person(who).to_string());
                who
            }
        };
        let clarity = clarity(a);
        let heir = (a.s("heir") != "none").then(|| follow(rule, w, &mut m, who, role, party));
        if a.s("heir") == "disputed" && matches!(now, Regime::AbsoluteMonarchy) { follow(rule, w, &mut m, who, role, party); }
        god::crown(w, a.ctx, c, who, heir, clarity);
        if let Some(h) = heir { a.note("heir", EntityRef::Person(h).to_string()); }
    }
    Ok(())
}
fn follow(rule: &Rules, w: &mut World, m: &mut Maker, who: PersonId, role: Role, party: Option<u8>) -> PersonId {
    let q = w.person(who).clone();
    let kin = matches!(role, Role::Royal | Role::Politician);
    let child = q.family.iter().position(|r| kin && r.alive && r.person.is_none() && matches!(r.relation.as_str(), "son" | "daughter"));
    let side = q.family.iter().position(|r| kin && r.alive && r.person.is_none() && matches!(r.relation.as_str(), "brother" | "sister"));
    let year = w.date.year();
    let adult = child.is_some_and(|i| q.family[i].adult);
    let (i, born) = match (child, side) {
        (Some(i), _) if adult || year - q.born < rule.order.child_from || side.is_none() => (Some(i), q.born + (year - q.born - rule.order.child_now).clamp(rule.order.child_gap[0], rule.order.child_gap[1])),
        (_, Some(i)) => (Some(i), q.born + rule.order.sibling_gap),
        _ => (None, if kin { q.born + rule.order.heir_gap } else { (q.born + rule.order.successor_gap).min(year - rule.order.successor_age) }),
    };
    let sex = i.map(|i| matches!(q.family[i].relation.as_str(), "daughter" | "sister")).or(kin.then_some(q.female));
    let h = m.person(w, role, Spec { party, name: i.map(|i| q.family[i].name.clone()), female: sex, born: Some(born), influence: rule.order.heir_influence, wealth: rule.order.heir_wealth, ..Default::default() });
    if i.is_none() && role == Role::Royal { w.person_mut(h).last = q.last.clone(); }
    if let Some(i) = i {
        let r = &mut w.person_mut(who).family[i];
        r.person = Some(h);
        r.adult = year - born >= rule.order.adult;
        let back = match r.relation.as_str() { "son" | "daughter" => if q.female { "mother" } else { "father" }, _ => if q.female { "sister" } else { "brother" } };
        let near = r.closeness;
        let f = &mut w.person_mut(h).family;
        f.retain(|x| x.relation != back);
        f.push(Relative { name: q.name(), relation: back.into(), adult: true, closeness: near, alive: true, person: Some(who) });
        for (x, y) in [(who, h), (h, who)] { m.tie(w, EntityRef::Person(x), EntityRef::Person(y), TieKind::Family, near, 0.0); }
    }
    h
}

fn party_names(a: &Cast) -> [String; 2] { let en = a.s("name_en").trim().to_string(); let pl = a.s("name_pl").trim().to_string(); [if pl.is_empty() { en.clone() } else { pl }, en] }
fn new_party(w: &World, a: &Cast) -> Result<Guess, String> {
    let names = party_names(a);
    if names.iter().any(|n| n.chars().count() < 3 || n.chars().count() > 60 || n.contains('|')) { return Err("a name needs between 3 and 60 characters".into()); }
    for c in &a.aim.states {
        let co = w.country(*c);
        if !god::has_room(co) { return Err("there is no room for another party in this country".into()); }
        if names.iter().any(|n| !god::free_name(a.ctx.data, co, n)) { return Err("choose another name for the party".into()); }
    }
    Ok(guess(&[("states", a.aim.states.len() as f64)]))
}
fn make_party(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let views = ["econ", "social", "auth", "foreign"].map(|k| a.n(k));
    let (kind, share, governs) = (a.s("kind").to_string(), a.n("support").max(rule.order.support_least), a.on("governs"));
    for c in a.aim.states.clone() {
        let mut m = Maker::new(w, a.ctx.data, c, a.ctx.rng("god.party", (a.id as u64) << 16 | c.0 as u64));
        let founder = m.person(w, Role::Politician, Spec { views: Some(views), name: Some(a.s("leader").to_string()), influence: rule.order.leader_influence, wealth: rule.order.leader_wealth, ..Default::default() });
        let i = god::party(w, a.ctx, c, &god::Club { kind: kind.clone(), views, founder, names: party_names(a), share });
        if governs { god::govern(w, a.ctx, c, i as u8); }
        a.note("party", EntityRef::Party(c, i as u8).to_string());
    }
    Ok(())
}

fn title(a: &Cast) -> Result<String, String> { let s = a.s("name").trim(); let n = s.chars().count(); if (2..=60).contains(&n) && !s.contains('|') { Ok(s.into()) } else { Err("a name needs between 2 and 60 characters".into()) } }
fn club(w: &World, a: &Cast) -> Vec<CountryId> { let mut v = a.aim.states.clone(); if let Some(c) = a.state(w, "led_by") { v.retain(|x| *x != c); v.insert(0, c); } v }
fn bloc(w: &World, a: &Cast) -> Result<String, String> { let s = a.s("bloc").trim(); nations::blocs(w).into_iter().find(|b| b.eq_ignore_ascii_case(s)).ok_or("unknown bloc".into()) }
fn moving(w: &World, a: &Cast, inside: bool) -> Result<Guess, String> {
    let b = bloc(w, a)?;
    let n = a.aim.states.iter().filter(|c| w.country(**c).in_bloc(&b) == inside).count();
    if n == 0 { Err(if inside { "these states do not belong to this bloc" } else { "these states already belong to this bloc" }.into()) } else { Ok(guess(&[("states", n as f64)])) }
}
fn bans(w: &World, a: &Cast) -> Vec<(CountryId, CountryId)> {
    let on = a.on("on");
    let by = a.place(w, "by").states;
    a.aim.states.iter().flat_map(|y| by.iter().map(move |x| (*x, *y))).filter(|(x, y)| x != y && (on || nations::sanctioned(w, *x, *y))).collect()
}
fn taken(w: &World, a: &Cast, by: CountryId) -> Result<Vec<RegionId>, String> {
    let list: Vec<RegionId> = a.aim.regions.iter().copied().filter(|r| w.owner(*r) != by && w.region(*r).occupied_by != Some(by)).collect();
    if list.is_empty() { return Err("this state already holds these regions".into()); }
    for (c, v) in by_state(w, &list) {
        if !crate::war::fighting(w, by, c) { return Err("a state can occupy only the land of a state it is at war with; start the war first".into()); }
        if w.country(c).regions.iter().filter(|r| r.occupied_by.is_none() && !v.contains(&r.id)).count() == 0 { return Err("at least one region must stay free; to end the state, merge it".into()); }
    }
    Ok(list)
}
fn held(w: &World, a: &Cast) -> Vec<RegionId> {
    let from = (!a.get("from").is_null()).then(|| a.place(w, "from").regions);
    w.countries.iter().flat_map(|c| &c.regions).filter(|r| r.occupied_by.is_some_and(|x| a.aim.states.contains(&x)) && from.as_ref().is_none_or(|v| v.contains(&r.id))).map(|r| r.id).collect()
}
fn hold(w: &mut World, r: RegionId, by: Option<CountryId>) {
    w.region_mut(r).occupied_by = by;
    w.warfare.gains.remove(&r);
    w.warfare.occupations.retain(|o| o.region != r);
}
fn owe(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let (x, key, k) = (a.who(), a.s("secret").to_string(), a.n("weight"));
    let Some(by) = a.state(w, "by") else { return Ok(()) };
    let me = EntityRef::Country(by);
    let year = w.date.year() - 3;
    let p = w.person_mut(x);
    match p.secrets.iter_mut().find(|s| s.key == key && !s.public && !s.fake) {
        Some(s) => { s.severity = s.severity.max(k); if !s.known_by.contains(&me) { s.known_by.push(me); } }
        None => p.secrets.push(Secret { key, args: args! {"year" => year}, severity: k, known_by: vec![me], public: false, fake: false }),
    }
    for kind in [TieKind::Leverage, TieKind::Funds] { make::tie_between(w, EntityRef::Person(x), me, kind, k, true, vec![by]); }
    a.note("weight", k);
    Ok(())
}
