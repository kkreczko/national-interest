use super::{Seat, past, state::leader, tidy};
use ni_core::prelude::*;
use ni_llm::{Request, prompts};
use ni_nations::{brain, calls, diplomacy::{demand_cost, grantable, grounds, kind_id, named, trusted, would_comply}};
use ni_nations::orgs::{council, vote};
use ni_military::staff::{self, Theatre};
use ni_people::{attitude::feeling, react};
use ni_politics::pens;

pub enum Post { Bill(u32), War(u32), Act(PersonId), Offer(u32), Threat(u32), Vote(u32) }
pub fn of(field: &str) -> Option<Post> {
    let (what, id) = field.split_once('.')?;
    let id: u32 = id.parse().ok()?;
    match what { "bill" => Some(Post::Bill(id)), "war" => Some(Post::War(id)), "act" => Some(Post::Act(PersonId(id))), "offer" => Some(Post::Offer(id)), "threat" => Some(Post::Threat(id)), "vote" => Some(Post::Vote(id)), _ => None }
}
pub fn private(d: &Decision) -> bool { d.kind == MindKind::Person && d.field.starts_with("act.") }
pub fn title(d: &Decision) -> String { format!("minds.person.{}", d.field.split_once('.').map_or("act", |x| x.0)) }
pub fn most(field: &str, rules: &MindRules) -> usize { if matches!(of(field), Some(Post::War(_))) { rules.person.orders } else { rules.moves[&MindKind::Person] } }

pub fn states(e: &Engine, covers: impl Fn(&Country) -> bool) -> usize { e.world.countries.iter().filter(|c| c.alive() && c.full() && covers(c)).count() }
pub fn seats(e: &Engine, date: Date, covers: impl Fn(&Country) -> bool) -> Vec<(CountryId, String)> {
    let (w, ctx, rules) = (&e.world, e.ctx(), &MindRules::of(&e.data).person);
    w.countries.iter().filter(|c| c.alive() && c.full() && covers(c)).flat_map(|c| {
        let mut v: Vec<String> = pens::choosing(w, &ctx, c.id, date).into_iter().map(|b| format!("bill.{b}")).collect();
        if date == w.date {
            if !c.played() {
                v.extend(w.diplomacy.offers.iter().filter(|o| o.to == c.id).map(|o| format!("offer.{}", o.id)));
                v.extend(w.diplomacy.threats.iter().filter(|t| t.to == c.id && !t.resolved && !t.defied && grantable(w, t)).map(|t| format!("threat.{}", t.id)));
                v.extend(council::awaited(w, c.id).into_iter().map(|i| format!("vote.{i}")));
            }
            v.extend(staff::commanded(w, c.id).into_iter().map(|i| format!("war.{i}")));
            v.extend(react::faces(w, c.id).into_iter().filter(|p| w.minds.stand(*p, w.date).is_none() && react::urges(w, &e.data, *p).0.iter().any(|a| a.0 != "support")).take(rules.actors).map(|p| format!("act.{}", p.0)));
        }
        v.into_iter().map(move |f| (c.id, f))
    }).collect()
}

struct Case { who: PersonId, options: Vec<Candidate>, usual: Vec<bool>, facts: Vec<Value>, report: Value }
impl Case {
    fn new(who: PersonId) -> Self { Case { who, options: vec![], usual: vec![], facts: vec![], report: json!({}) } }
    fn add(&mut self, action: &str, params: Value, key: &str, args: Args, usual: bool, facts: Value) { self.options.push(Candidate { action: action.into(), params, value: Default::default(), key: key.into(), args }); self.usual.push(usual); self.facts.push(facts); }
}
fn round(x: f64) -> f64 { (x * 100.0).round() / 100.0 }

fn case(e: &Engine, seat: &Seat, full: bool) -> Option<Case> {
    let (w, d, lang) = (&e.world, &e.data, e.world.settings.lang.as_str());
    let co = w.country(seat.country);
    match of(&seat.field)? {
        Post::Bill(id) => {
            let (who, x) = pens::case(w, &e.ctx(), seat.country, id)?;
            let b = co.politics.bills.iter().find(|b| b.id == id)?;
            let mut out = Case::new(who);
            for sign in [true, false] { out.add(SIGN, if x.amended { json!({"sign": sign, "ops": x.ops}) } else { json!({"sign": sign}) }, if sign { "minds.person.sign" } else { "minds.person.veto" }, args! {"title" => b.title.clone()}, sign == x.signs, Value::Null); }
            if full {
                out.report["bill"] = json!({"title": b.title, "text": Some(&b.text).filter(|t| !t.is_empty()), "size_0_to_1": round(x.size), "changes": ni_politics::laws::describe_ops_for(w, d, Some(seat.country), lang, &x.ops), "brought_by": if b.government >= 1.0 { "the government".to_string() } else { w.name(d, b.proposer, lang) }, "changes_the_constitution": x.constitutional, "changes_as_the_committee_is_expected_to_soften_them": x.amended});
                out.report["parliament"] = json!({"seats": co.politics.seats_total, "votes_needed": x.needed, "votes_expected_for": x.yes, "votes_needed_to_overrule_you": x.override_needed});
                out.report["a_refusal_would_be_overruled"] = json!(x.yes >= x.override_needed);
                out.report["quarrel_with_the_government_0_to_1"] = json!(round(co.politics.powers.feud));
                out.report["score_of_the_rules"] = json!(round(x.score));
                out.report["sign_from"] = json!(ni_politics::SIGNS_FROM);
                out.report["what_moves_the_score"] = json!(x.reasons.iter().filter(|r| r.1.abs() >= 0.01).map(|r| json!({"why": d.text(lang, &r.0), "worth": round(r.1)})).collect::<Vec<_>>());
                out.report["your_party_governs"] = json!(ni_politics::own_camp(&co.politics));
                out.report["months_to_the_next_presidential_election"] = json!(co.politics.presidency.as_ref().map(|p| p.next.months_since(w.date)));
            }
            Some(out)
        }
        Post::War(i) => {
            let t = staff::theatre(w, d, seat.country, i)?;
            if t.posts.is_empty() { return None; }
            let mut out = Case::new(t.chief);
            out.add(PLAN, json!({}), "minds.person.plan", args! {}, true, Value::Null);
            for p in t.posts.iter().take(MindRules::of(d).person.sectors) {
                for x in p.allowed.iter().filter(|x| **x != p.usual) { out.add(ORDER, json!({"sector": p.sector, "side": t.side, "posture": x}), &format!("minds.person.order.{}", x.id()), args! {"region" => EntityRef::Region(p.theirs), "ours" => EntityRef::Region(p.ours)}, false, json!({"sector": p.sector})); }
            }
            if out.options.len() < 2 { return None; }
            if full { front(e, &mut out, &t); }
            Some(out)
        }
        Post::Offer(id) => {
            let o = w.diplomacy.offers.iter().find(|o| o.id == id && o.to == seat.country)?;
            let a = args! {"from" => EntityRef::Country(o.from), "what" => named(&o.what)};
            let score = brain::appeal(w, &e.ctx(), o.to, o);
            let mut out = Case::new(leader(w, seat.country)?);
            for yes in [true, false] { out.add(REPLY, json!({"offer": id, "accept": yes}), if yes { "minds.person.accept" } else { "minds.person.decline" }, a.clone(), yes == (score > 0.0), Value::Null); }
            if full { proposal(e, &mut out, o, score); }
            Some(out)
        }
        Post::Threat(id) => {
            let t = w.diplomacy.threats.iter().find(|t| t.id == id && t.to == seat.country && !t.resolved && !t.defied)?;
            let field = ni_nations::menace::Field::new(w, d);
            let score = would_comply(w, d, &field, t);
            let a = args! {"from" => EntityRef::Country(t.from), "demand" => format!("#demand.{}", t.demand)};
            let mut out = Case::new(leader(w, seat.country)?);
            if !grantable(w, t) { return None; }
            for yes in [true, false] { out.add(ANSWER, json!({"threat": id, "accept": yes}), if yes { "minds.person.yield" } else { "minds.person.defy" }, a.clone(), yes == (score > 0.0), Value::Null); }
            if full {
                let sure = trusted(w, d, &field, t);
                let mut x = json!({"from": w.name(d, EntityRef::Country(t.from), lang), "demand": d.text(lang, &format!("demand.{}", t.demand)), "what_they_threaten_with": d.text(lang, &format!("means.{}", t.action)), "months_left": t.deadline.months_since(w.date), "chance_they_act_0_to_1": round(sure), "harm_if_they_act": round(ni_nations::harm(w, &field.near, t.from, t.to, &t.action)), "price_of_giving_way": round(demand_cost(w, d, t.from, t.to, &t.demand, &t.params)), "what_they_stand_to_gain": t.why.iter().take(3).map(|k| d.text(lang, &k.0).to_string()).collect::<Vec<_>>()});
                if let Some(r) = t.params["region"].as_str().and_then(|s| s.parse::<EntityRef>().ok()) { x["region"] = json!(w.name(d, r, lang)); }
                if let Some(k) = t.params["third"].as_str().and_then(|k| d.find_country(k)) { x["third_state"] = json!(w.name(d, EntityRef::Country(k), lang)); }
                if let Some(s) = t.params["object"].as_str() { x["object"] = json!(s); }
                out.report["ultimatum"] = x;
                out.report["your_relations_with_them"] = bond(e, t.to, t.from);
                out.report["score_of_the_rules"] = json!(round(score));
            }
            Some(out)
        }
        Post::Vote(id) => {
            if !council::awaited(w, seat.country).contains(&id) { return None; }
            let x = w.orgs.drafts.iter().find(|x| x.id == id)?;
            let b = vote::ballot(w, &e.ctx(), seat.country, x, false);
            let holds = w.orgs.permanent.contains(&seat.country);
            let a = args! {"kind" => council::label(x), "to" => EntityRef::Country(x.target)};
            let mut out = Case::new(leader(w, seat.country)?);
            for (k, v) in [("yes", 1), ("no", -1), ("abstain", 0)] { out.add(VOTE, json!({"draft": id, "vote": k}), if v < 0 && holds { "minds.person.vote_veto".into() } else { format!("minds.person.vote_{k}") }.as_str(), a.clone(), b.vote == v, Value::Null); }
            if full {
                let name = |c: CountryId| w.name(d, EntityRef::Country(c), lang);
                out.report["draft_resolution"] = json!({"what": d.text(lang, council::label(x).trim_start_matches('#')), "against": name(x.target), "matter": d.text(lang, &format!("matter.{}", x.matter)), "gravity_0_to_1": round(x.gravity), "injured_state": x.victim.map(name), "brought_by": x.sponsor.map(name), "votes_needed_of_15": vote::NEEDED, "your_vote_against_is_a_veto": holds, "you_announced_a_veto": x.warned.contains(&seat.country)});
                out.report["your_relations_with_the_state_concerned"] = if x.target == seat.country { json!("it is your own state") } else { bond(e, seat.country, x.target) };
                if let Some(v) = x.victim.filter(|v| *v != seat.country && *v != x.target) { out.report["your_relations_with_the_injured_state"] = bond(e, seat.country, v); }
                out.report["score_of_the_rules"] = json!(round(b.score));
                let mut why = b.why;
                why.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
                out.report["what_moves_the_score"] = json!(why.into_iter().map(|x| json!({"why": d.text(lang, &x.0), "worth": round(x.1)})).collect::<Vec<_>>());
            }
            Some(out)
        }
        Post::Act(p) => {
            if w.people.get(p.i()).is_none_or(|x| x.country != seat.country) { return None; }
            let (can, usual) = react::urges(w, d, p);
            if can.iter().all(|a| a.0 == "support") { return None; }
            let mut out = Case::new(p);
            out.add(QUIET, json!({}), "minds.person.quiet", args! {}, usual.is_none(), Value::Null);
            for (act, mut a) in can { a.insert("who".into(), json!(EntityRef::Person(p))); out.add(ACT, json!({"act": act}), &format!("minds.person.act.{act}"), a, usual == Some(act), if full { background(e, p, act) } else { Value::Null }); }
            if full { out.report["what_you_hold_against_the_government"] = json!(react::grievances(w, p, 4).into_iter().map(|c| { let c = &w.causes[c.i()]; json!({"date": format!("{}-{:02}", c.date.year(), c.date.month()), "what": w.render(d, lang, &c.key, &c.args)}) }).collect::<Vec<_>>()); }
            Some(out)
        }
    }
}

fn front(e: &Engine, out: &mut Case, t: &Theatre) {
    let (w, d, lang) = (&e.world, &e.data, e.world.settings.lang.as_str());
    let x = &w.wars[t.war];
    let name = |c: &CountryId| w.name(d, EntityRef::Country(*c), lang);
    let list = |s: usize| if s == 0 { &x.attackers } else { &x.defenders }.iter().map(name).collect::<Vec<_>>();
    let place = |r: RegionId| w.name(d, EntityRef::Region(r), lang);
    out.report["war"] = json!({"our_side": list(t.side), "enemies": list(1 - t.side), "we_attacked": t.side == 0, "months": w.date.months_since(x.since), "advantage_of_our_side": (if t.side == 0 { x.score } else { -x.score }).round(), "exhaustion_of_our_side": round(x.exhaustion[t.side]), "exhaustion_of_the_enemy": round(x.exhaustion[1 - t.side]), "share_of_ammunition_needed": round(t.ammo), "full_attacks_held_back_for_fear_of_nuclear_war": t.tame});
    out.report["front"] = json!(t.posts.iter().take(MindRules::of(d).person.sectors).map(|p| json!({
        "sector": p.sector, "our_region": place(p.ours), "enemy_region": place(p.theirs), "across_the_sea": p.sea, "our_men": p.men.round(), "supply": round(p.supply), "knowledge_of_the_enemy": round(p.recon), "our_losses_last_month": p.losses.round(),
        "chance_of_an_attack": round(p.odds), "what_decides_it": p.reasons.iter().filter(|r| r.1.abs() >= 0.05).take(4).map(|r| json!({"why": d.text(lang, r.0), "worth": round(r.1)})).collect::<Vec<_>>(),
        "stance_last_month": d.text(lang, &format!("minds.person.stance.{}", p.now.id())), "stance_in_the_staffs_plan": d.text(lang, &format!("minds.person.stance.{}", p.usual.id())),
    })).collect::<Vec<_>>());
}

fn bond(e: &Engine, me: CountryId, them: CountryId) -> Value {
    let (w, d, lang) = (&e.world, &e.data, e.world.settings.lang.as_str());
    let name = |c: CountryId| w.name(d, EntityRef::Country(c), lang);
    let near = ni_nations::power::neighbors(w)[me.i()].contains(&them);
    json!({
        "relations": w.diplomacy.score(me, them).round(), "trust_0_to_1": round(w.diplomacy.trust(me, them)), "danger_you_see_in_them": round(w.diplomacy.threat(me, them)),
        "their_military_strength_against_yours": round(ni_nations::known_strength(w, me, them) / ni_nations::strength(w.country(me)).max(1e-6)), "share_of_your_trade": round(ni_nations::trade_share(w, me, them)),
        "neighbours": near, "at_war_with_each_other": ni_nations::at_war(w, me, them),
        "treaties_in_force": w.diplomacy.treaties.iter().filter(|t| t.members.contains(&me) && t.members.contains(&them)).map(|t| t.name.clone().unwrap_or_else(|| d.text(lang, &format!("treaty.{}", kind_id(t.kind))).to_string())).collect::<std::collections::BTreeSet<_>>(),
        "wars_they_fight": w.wars.iter().filter(|x| x.until.is_none()).filter_map(|x| if x.attackers.contains(&them) { Some(&x.defenders) } else if x.defenders.contains(&them) { Some(&x.attackers) } else { None }).flatten().map(|c| name(*c)).collect::<Vec<_>>(),
    })
}
fn proposal(e: &Engine, out: &mut Case, o: &Offer, score: f64) {
    let (w, d, lang) = (&e.world, &e.data, e.world.settings.lang.as_str());
    let (me, them) = (o.to, o.from);
    let (key, a) = calls::what(w, &e.ctx(), o);
    let name = |c: CountryId| w.name(d, EntityRef::Country(c), lang);
    out.report["proposal"] = json!({"from": name(them), "what": w.render(d, lang, &format!("call.offer.{key}"), &a), "weekly_amount": if let OfferKind::Contract { weekly, .. } = o.what { Some(weekly.round()) } else { None }, "answer_due_in_months": o.until.months_since(w.date)});
    out.report["your_relations_with_them"] = bond(e, me, them);
    out.report["score_of_the_rules"] = json!(round(score));
    let mut why = grounds(w, &e.ctx(), me, o);
    why.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    out.report["what_moves_the_score"] = json!(why.into_iter().filter(|x| x.1.abs() >= 0.01).map(|x| json!({"why": d.text(lang, x.0), "worth": round(x.1)})).collect::<Vec<_>>());
}

fn background(e: &Engine, p: PersonId, act: &str) -> Value {
    let (w, d, lang) = (&e.world, &e.data, e.world.settings.lang.as_str());
    let Some((q, i)) = (if act == "expose" { react::dirt(w, p) } else { None }) else { return Value::Null };
    let x = w.person(q);
    let s = &x.secrets[i];
    json!({"post_of_that_person": x.office.map(|o| d.text(lang, &format!("office.{}", o.id())).to_string()), "what_you_know": w.render(d, lang, &format!("secret.{}", s.key), &s.args), "how_grave_0_to_1": round(s.severity)})
}

fn portrait(e: &Engine, p: PersonId) -> Value {
    let (w, d, lang) = (&e.world, &e.data, e.world.settings.lang.as_str());
    let x = w.person(p);
    let t = &x.traits;
    let mut lean: Vec<(usize, f64)> = x.views.iter().copied().enumerate().filter(|v| v.1.abs() > 0.15).collect();
    lean.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    json!({
        "name": w.name(d, EntityRef::Person(p), lang), "age": x.age(w.date), "post": x.office.map(|o| d.text(lang, &format!("office.{}", o.id())).to_string()),
        "character_0_to_1": {"ambition": round(t.ambition), "loyalty": round(t.loyalty), "courage": round(t.courage), "aggression": round(t.aggression), "integrity": round(t.integrity), "greed": round(t.greed), "cunning": round(t.cunning)},
        "leans_to": lean.into_iter().map(|(i, v)| d.text(lang, &format!("axis.{}.{}", ["econ", "social", "auth", "foreign"][i], if v > 0.0 { "up" } else { "down" })).to_string()).collect::<Vec<_>>(),
        "influence": round(x.influence), "fear": round(x.fear), "opinion_of_the_governments_course": round(feeling(w, p)),
    })
}

pub fn question(e: &Engine, seat: &Seat) -> Option<(EntityRef, Vec<Candidate>, Request)> {
    let x = case(e, seat, true)?;
    let (w, d, lang, rules) = (&e.world, &e.data, e.world.settings.lang.as_str(), MindRules::of(&e.data));
    let co = w.country(seat.country);
    let (p, m) = (&co.politics, &co.econ.m);
    let mut report = x.report;
    report["date"] = json!(format!("{}-{:02}", w.date.year(), w.date.month()));
    report["you"] = portrait(e, x.who);
    report["government"] = json!({"leader": w.name(d, EntityRef::Person(p.leader()), lang), "regime": d.text(lang, &format!("regime.{}", ni_politics::laws::regime_id(p.regime))), "approval": round(p.approval), "stability": round(p.stability), "months_to_the_election": p.next_election.map(|t| t.months_since(w.date))});
    report["economy"] = json!({"growth": round(m.growth), "inflation": round(m.inflation), "unemployment": round(m.unemployment)});
    report["what_you_decided_before"] = past(e, seat);
    report["recent_events"] = json!(ni_cabinet::public_news(w, &e.ctx(), co.id));
    let list: Vec<Value> = x.options.iter().enumerate().map(|(i, o)| { let mut v = json!({"option": i, "move": w.render(d, lang, &o.key, &o.args), "usual": x.usual[i]}); for (k, f) in x.facts[i].as_object().into_iter().flatten() { v[k] = f.clone(); } v }).collect();
    let (who, state) = (w.name(d, EntityRef::Person(x.who), lang), w.name(d, EntityRef::Country(co.id), lang));
    let limit = rules.answer_limit[&MindKind::Person];
    let (report, list) = (tidy(report), json!(list));
    let q = match of(&seat.field)? {
        Post::Bill(_) => prompts::president(lang, &who, &state, &report, &list, limit),
        Post::Vote(_) => prompts::vote(lang, &who, &state, &report, &list, limit),
        Post::Threat(_) => prompts::ultimatum(lang, &who, &state, &report, &list, limit),
        Post::Offer(_) => prompts::answer(lang, &who, &state, &report, &list, limit),
        Post::War(_) => prompts::general(lang, &who, &state, &report, &list, rules.person.orders, limit),
        Post::Act(_) => prompts::person(lang, &who, &state, rules.person.stand, &report, &list, limit),
    };
    Some((EntityRef::Person(x.who), x.options, q))
}
pub fn rules(e: &Engine, seat: &Seat) -> Vec<Candidate> { case(e, seat, false).map(|x| x.options.into_iter().zip(x.usual).filter(|x| x.1).map(|x| x.0).collect()).unwrap_or_default() }
pub fn check(e: &Engine, seat: &Seat, o: &Candidate) -> Result<(), String> { if case(e, seat, false).is_some_and(|x| x.options.iter().any(|y| y.action == o.action && y.params == o.params)) { Ok(()) } else { Err("this move is no longer possible".into()) } }
pub fn carry(e: &mut Engine, seat: &Seat, o: &Candidate, why: &str) -> Result<(), String> {
    check(e, seat, o)?;
    if matches!(of(&seat.field), Some(Post::Offer(_) | Post::Threat(_) | Post::Vote(_))) { super::state::carry(e, seat.country, o, why) } else { Ok(()) }
}
pub fn holder(e: &Engine, seat: &Seat) -> Option<PersonId> {
    let w = &e.world;
    match of(&seat.field)? {
        Post::Bill(_) => ni_politics::president(w, seat.country),
        Post::Offer(_) | Post::Threat(_) | Post::Vote(_) => leader(w, seat.country),
        Post::War(_) => w.country(seat.country).politics.holder(Office::ArmyChief).filter(|p| w.person(*p).active()),
        Post::Act(p) => w.people.get(p.i()).filter(|x| x.active()).map(|x| x.id),
    }
}
pub fn pick<'a>(field: &str, list: Vec<(&'a Candidate, String)>) -> Result<Vec<(&'a Candidate, String)>, String> {
    if list.is_empty() { return Err("the person did not choose".into()); }
    if !matches!(of(field), Some(Post::War(_))) || list.iter().all(|x| x.0.action == PLAN) { return Ok(list); }
    let mut seen = vec![];
    Ok(list.into_iter().filter(|x| x.0.action == ORDER && { let s = x.0.params["sector"].as_u64(); let new = !seen.contains(&s); seen.push(s); new }).collect())
}
