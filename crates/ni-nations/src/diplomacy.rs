use crate::{power::*, war};
use ni_core::prelude::*;

pub const DEMANDS: [&str; 11] = ["yield_dispute", "end_atom", "lift_sanctions", "stop_support", "withdraw", "leave_alliance", "tribute", "cede_region", "open_market", "drop_recognition", "return_object"];
pub const MEANS: [&str; 6] = ["sanctions", "end_aid", "war", "nuclear", "break_relations", "evidence"];
pub const SCOPES: [&str; 4] = ["technology", "energy", "finance", "everything"];
const OPEN: i32 = 3;
const TECH: [&str; 14] = ["semiconductors", "advanced_chips", "chip_equipment", "computers", "telecom_equipment", "instruments", "robots", "machinery", "aircraft", "electrical_equipment", "small_arms", "military_vehicles", "advanced_weapons", "drones"];
const ENERGY: [&str; 4] = ["crude_oil", "natural_gas", "coal", "motor_fuels"];
pub const BLOCS: [&str; 7] = ["EU", "NATO", "EFTA", "BRICS", "SCO", "CSTO", "EAEU"];

pub fn cref(c: CountryId) -> EntityRef { EntityRef::Country(c) }
pub fn title(d: &GameData, lang: &str, t: &Treaty) -> String {
    let kind = format!("treaty.{}", kind_id(t.kind));
    let Some(name) = &t.name else { return d.text(lang, &kind).to_string() };
    let own = format!("{kind}.{name}");
    if d.has_text(&own) { d.text(lang, &own).to_string() } else { name.clone() }
}
pub fn kind_id(k: TreatyKind) -> &'static str {
    match k { TreatyKind::Alliance => "alliance", TreatyKind::DefensePact => "defense_pact", TreatyKind::NonAggression => "non_aggression", TreatyKind::FreeTrade => "free_trade", TreatyKind::CustomsUnion => "customs_union", TreatyKind::IntelSharing => "intel_sharing", TreatyKind::Aid => "aid", TreatyKind::Transit => "transit", TreatyKind::BasingRights => "basing_rights", TreatyKind::ArmsControl => "arms_control" }
}
pub const KINDS: [TreatyKind; 9] = [TreatyKind::Alliance, TreatyKind::DefensePact, TreatyKind::NonAggression, TreatyKind::FreeTrade, TreatyKind::CustomsUnion, TreatyKind::IntelSharing, TreatyKind::Transit, TreatyKind::BasingRights, TreatyKind::ArmsControl];
pub fn parse_kind(s: &str) -> Option<TreatyKind> { KINDS.into_iter().find(|k| kind_id(*k) == s) }
pub fn in_force(s: &str) -> Option<TreatyKind> { parse_kind(s).or_else(|| (s == kind_id(TreatyKind::Aid)).then_some(TreatyKind::Aid)) }

pub fn answers_himself(w: &World, c: CountryId) -> bool { w.country(c).played() }
pub fn by_model(w: &World, c: CountryId) -> bool {
    let (s, x) = (&w.settings.minds, w.country(c));
    if !s.asks(MindKind::Person) || x.played() || !x.alive() || !x.full() || crate::orgs::leader(w, c).is_none() { return false; }
    match s.reach { Reach::None => false, Reach::Named => s.states.contains(&x.iso3), Reach::Powers | Reach::All => true, Reach::Neighbours => neighbors(w)[c.i()].iter().any(|n| w.country(*n).played()) }
}
pub fn foreseen(w: &World, cmd: &Command, by: CountryId) -> bool { matches!(cmd.source, Source::Algorithm | Source::Llm) || !answers_himself(w, by) }
pub fn chance(x: f64) -> f64 { 1.0 / (1.0 + (-9.0 * x).exp()) }
use ni_people::files::proof::foreign_view;
pub fn common_threat(w: &World, a: CountryId, b: CountryId) -> f64 { w.country_ids().filter(|x| *x != a && *x != b).map(|x| w.diplomacy.threat(a, x).min(w.diplomacy.threat(b, x))).fold(0.0, f64::max) }

pub fn willing(w: &World, t: CountryId, f: CountryId, k: TreatyKind) -> Vec<(&'static str, f64)> {
    let d = &w.diplomacy;
    let (threat, afraid) = (common_threat(w, t, f), d.threat(t, f));
    let mut v = vec![("why.relations", d.score(t, f) / 100.0), ("why.trust", 0.5 * (d.trust(t, f) - 0.5))];
    let burden = if wars_of(w, f).next().is_some() && !at_war(w, t, f) { -0.35 } else { 0.0 };
    v.extend(match k {
        TreatyKind::NonAggression => vec![("why.fear", 0.4 * afraid), ("why.commitment", -0.05)],
        TreatyKind::ArmsControl => vec![("why.fear", 0.5 * afraid), ("why.commitment", -0.1)],
        TreatyKind::FreeTrade => vec![("why.trade_gain", 0.6 * trade_share(w, t, f).min(0.5)), ("why.sovereignty", -0.3 * foreign_view(w.country(t))), ("why.commitment", -0.2)],
        TreatyKind::CustomsUnion => vec![("why.trade_gain", 0.8 * trade_share(w, t, f).min(0.5)), ("why.sovereignty", -0.5 * foreign_view(w.country(t))), ("why.commitment", -0.55)],
        TreatyKind::IntelSharing => vec![("why.common_threat", 0.4 * threat), ("why.commitment", -0.5)],
        TreatyKind::Transit => vec![("why.commitment", -0.1)],
        TreatyKind::BasingRights => vec![("why.common_threat", 0.7 * threat), ("why.sovereignty", -0.4 * foreign_view(w.country(t))), ("why.commitment", -0.6)],
        TreatyKind::Alliance | TreatyKind::DefensePact => {
            let near = neighbors(w);
            vec![("why.common_threat", 0.8 * threat * cover(w, &near, t, f)), ("why.their_enemies", -0.8 * drawn(w, &near, t, f)), ("why.their_war", burden), ("why.neutrality", -f64::from(u8::from(neutral(w, &near, t)))), ("why.commitment", if k == TreatyKind::Alliance { -0.65 } else { -0.5 })]
        }
        TreatyKind::Aid => {
            let help = (strength(w.country(f)) / strength(w.country(t)).max(1e-6)).ln().clamp(-1.0, 1.0) * 0.15;
            vec![("why.common_threat", 0.8 * threat), ("why.their_strength", help), ("why.their_war", burden), ("why.commitment", -0.5)]
        }
    });
    v.extend(shown(w, t, f, matches!(k, TreatyKind::Alliance | TreatyKind::DefensePact | TreatyKind::IntelSharing | TreatyKind::BasingRights | TreatyKind::Aid)));
    v.push(("why.isolated", crate::orgs::standing_reason(w, t, f)));
    v.retain(|x| x.1.abs() > 0.005);
    v
}
pub fn shown(w: &World, t: CountryId, f: CountryId, rivals: bool) -> Vec<(&'static str, f64)> {
    w.diplomacy.tabled.iter().filter(|x| x.by == f && x.to == t && (x.own || rivals)).flat_map(|x| if x.own { vec![("why.proof_on_us", x.weight), ("why.proof_pride", -x.pride)] } else { vec![("why.proof_on_rival", x.weight)] }).collect()
}
pub fn terms(w: &World, d: &GameData, t: CountryId, f: CountryId, k: TreatyKind, scope: Option<Sharing>) -> Vec<(&'static str, f64)> {
    let mut v = willing(w, t, f, k);
    if k == TreatyKind::IntelSharing { v.extend(ni_people::files::share::terms(w, d, t, f, scope.unwrap_or(Sharing::Threats)).into_iter().filter(|x| x.1.abs() > 0.005)); }
    v
}
pub fn sum(v: &[(&str, f64)]) -> f64 { v.iter().map(|x| x.1).sum() }

pub fn harm(w: &World, data: &GameData, near: &[std::collections::BTreeSet<CountryId>], from: CountryId, to: CountryId, means: &str) -> f64 {
    let k = &crate::demands::rules(data).harm;
    match means {
        "sanctions" => (k.trade[0] * crate::bond::tie(w, data, to, from)).min(k.trade[1]),
        "break_relations" => (k.ties[0] + k.ties[1] * crate::bond::tie(w, data, to, from)).min(k.ties[2]),
        "end_aid" => {
            let flat = if wars_of(w, to).next().is_some() && arms(w, from, to) { k.aid[0] } else if allied(w, from, to) { k.aid[1] } else { k.aid[2] };
            (flat + k.trade[0] * crate::bond::worth(w, data, to, given(w, from, to))).min(k.trade[1].max(flat))
        }
        "nuclear" => k.nuclear,
        "evidence" => ni_people::files::proof::grip(w, data, from, to).map_or(0.0, |g| g.fear),
        _ => { let r = known_strength(w, data, to, from) * reach(w, near, from, to) / (strength(w.country(to)) * k.war[0]).max(1e-6); k.war[2] * r / (k.war[1] + r) }
    }
}
pub fn belief(w: &World, data: &GameData, field: &crate::menace::Field, from: CountryId, to: CountryId, means: &str, gain: f64, face: &crate::demands::Face) -> [f64; 3] {
    let (near, k) = (&field.near, &crate::demands::rules(data).belief);
    let will = |g: f64| crate::demands::credence(w, data, field, from, to, means, g, face);
    let resolve = w.diplomacy.resolve[from.i()];
    let hot = aggression(w, from);
    let hostile = (-w.diplomacy.score(from, to) / 100.0).clamp(0.0, 1.0);
    match means {
        "nuclear" => {
            let losing = wars_of(w, from).any(|x| (x.attackers.contains(&to) || x.defenders.contains(&to)) && (x.exhaustion[usize::from(x.defenders.contains(&from))] > k.tired));
            let will = (k.nuclear[0] + k.nuclear[1] * hot * resolve + k.nuclear[2] * hostile + if losing { k.nuclear[3] } else { 0.0 }).min(k.nuclear[4]);
            [nuke_belief(w, data, to, from), will, if umbrella(w, to) { k.roof_nuclear } else { 1.0 }]
        }
        "war" => {
            let r = known_strength(w, data, to, from) * reach(w, near, from, to) / (strength(w.country(to)) * k.war[0]).max(1e-6);
            [r / (k.war[1] + r), will(gain), if umbrella(w, to) { k.roof_war } else { 1.0 }]
        }
        _ => [1.0, will(gain), 1.0],
    }
}
pub use ni_people::files::proof::pride;
pub fn demand_cost(w: &World, data: &GameData, from: CountryId, to: CountryId, demand: &str, p: &Value) -> f64 { pride(w, data, to) + object_cost(w, data, from, to, demand, p) }
pub fn object_cost(w: &World, data: &GameData, from: CountryId, to: CountryId, demand: &str, p: &Value) -> f64 {
    let rules = crate::demands::rules(data);
    let k = &rules.price;
    match demand {
        "lift_sanctions" => if embargoed(w, to, from) > 0 { k.embargo } else { 0.0 },
        "return_object" => k.object + if w.country(to).military.nukes > 0 { k.object_nuclear } else { 0.0 },
        "stop_support" if !crate::demands::backs_rebels(w, from, to, p) => k.supplies,
        "stop_support" => { let wish = |g: &str| crate::demands::wish(data, w.country(to), g); crate::demands::patronage(w, data, to, from) * (wish("security") + crate::demands::patron_power(data) * wish("power")) }
        "open_market" => k.market, "tribute" => k.tribute, "leave_alliance" => k.alliance, "withdraw" => k.withdraw,
        "cede_region" => { let r = p["region"].as_str().and_then(|s| s.parse::<EntityRef>().ok()); let share = match r { Some(EntityRef::Region(r)) if w.region_loc.get(r.i()).is_some_and(|x| x.0 == to) => w.region(r).pop.total() / w.country(to).population().max(1e-9), _ => k.region[2] }; k.region[0] + k.region[1] * share }
        "yield_dispute" => { (rules.claim[0] + rules.claim[1]) * crate::demands::dispute(w, from, to) }
        "end_atom" => w.country(to).military.nuke_program * (1.0 + w.country_ids().map(|x| w.diplomacy.threat(to, x)).fold(0.0, f64::max)),
        _ => k.other,
    }
}
pub fn trusted(w: &World, data: &GameData, field: &crate::menace::Field, t: &Threat) -> f64 { belief(w, data, field, t.from, t.to, &t.action, crate::demands::gain(w, data, field, t.from, t.to, &t.demand, &t.params), &crate::demands::Face::of(w, t)).iter().product() }
pub fn would_comply(w: &World, data: &GameData, field: &crate::menace::Field, t: &Threat) -> f64 {
    trusted(w, data, field, t) * harm(w, data, &field.near, t.from, t.to, &t.action) - crate::demands::yielding(w, data, field, t.from, t.to, &t.demand, &t.params)
}
pub fn grant(w: &mut World, data: &GameData, from: CountryId, to: CountryId, demand: &str, p: &Value, cause: CauseId) {
    let (me, now) = (w.country(from).iso3.clone(), w.date);
    match demand {
        "lift_sanctions" => { w.country_mut(to).measures.retain(|m| !matches!(&m.op, LawOp::Embargo { country, .. } if *country == me)); }
        "stop_support" => if let Some(x) = p["third"].as_str().and_then(|k| w.countries.iter().find(|c| c.iso3 == k).map(|c| c.id)) {
            w.diplomacy.treaties.retain(|a| !(matches!(a.kind, TreatyKind::Aid | TreatyKind::BasingRights | TreatyKind::IntelSharing) && a.members.len() == 2 && a.members.contains(&x) && a.members.contains(&to)));
            w.country_mut(to).ai.recent.push((now.plus(24), format!("no_aid:{}", x.0)));
            for m in w.conflict.movements.iter_mut().filter(|m| m.home == x || m.foe == Some(x)) { m.backing.retain(|b| b.country != to || b.state); }
        },
        "withdraw" => war::withdraw(w, data, to, from, cause),
        "leave_alliance" => {
            let worst = (0..w.diplomacy.treaties.len()).filter(|k| { let a = &w.diplomacy.treaties[*k]; matches!(a.kind, TreatyKind::Alliance | TreatyKind::DefensePact) && a.members.contains(&to) && !a.members.contains(&from) })
                .max_by(|a, b| { let f = |k: &usize| w.diplomacy.treaties[*k].members.iter().map(|m| w.diplomacy.threat(from, *m)).sum::<f64>(); f(a).total_cmp(&f(b)) });
            let joining = crate::demands::entering(w, from, to);
            w.diplomacy.accessions.retain(|a| a.country != to || !joining.contains(&a.bloc));
            if let Some(k) = worst { let name = w.diplomacy.treaties[k].name.clone(); w.diplomacy.treaties[k].members.retain(|m| *m != to); if let Some(n) = name { w.country_mut(to).blocs.retain(|b| *b != n); } }
        }
        "drop_recognition" => crate::territory::unrecognise(w, to, from),
        "yield_dispute" => { w.conflict.disputes.retain(|q| !crate::demands::between(q, from, to)); }
        "end_atom" => {
            let c = w.country_mut(to);
            c.forces.arsenal.material = 0.0;
            ni_military::nuclear::publish(c);
            if let Some(s) = w.orgs.safeguards.get_mut(to.i()) { s.access = ni_core::model::orgs::Entry::Full; s.since = now; }
        }
        "return_object" => {
            let what = p["object"].as_str().unwrap_or_default().to_string();
            w.diplomacy.returned.push((what.clone(), to, from, now));
            let q = &mut w.country_mut(from).politics;
            q.capital = (q.capital + 12.0).min(100.0);
            q.legitimacy = (q.legitimacy + 0.02).min(1.0);
            w.impact(cref(from), 0.3, 0.0, cause);
            w.emit(Event::new("object_returned", 60.0).country(from).country(to).cause(cause).args(args! {"from" => cref(to), "to" => cref(from), "object" => what}));
        }
        "tribute" => { let c = w.country(to); let sum = p["share"].as_f64().unwrap_or(0.0) * c.econ.m.gdp; transfer(w, to, from, sum); }
        "cede_region" => if let Some(EntityRef::Region(r)) = p["region"].as_str().and_then(|s| s.parse().ok()) { if w.region_loc[r.i()].0 == to { crate::territory::ceded(w, vec![r], from, cause); } },
        "open_market" => {
            w.country_mut(to).measures.retain(|m| !matches!(&m.op, LawOp::Tariff { country: Some(k), .. } if *k == me));
            if crate::blocs::trades_alone(w, from, to) { sign(w, from, to, TreatyKind::FreeTrade, false, Some(120)); }
        }
        _ => {}
    }
}
pub fn grantable(w: &World, t: &Threat) -> bool {
    let (from, to) = (t.from, t.to);
    match t.demand.as_str() {
        "lift_sanctions" => embargoed(w, to, from) > 0,
        "stop_support" => t.params["third"].as_str().is_some_and(|k| w.countries.iter().any(|c| c.iso3 == k && c.alive())),
        "withdraw" => w.country(from).regions.iter().any(|r| w.under(r, |o| o == to) > 0.0) || w.wars.iter().any(|x| x.until.is_none() && x.attackers.first() == Some(&to) && (x.defenders.contains(&from) || w.diplomacy.score(from, x.defenders[0]) > 20.0)),
        "leave_alliance" => !crate::demands::entering(w, from, to).is_empty() || w.diplomacy.treaties.iter().any(|a| matches!(a.kind, TreatyKind::Alliance | TreatyKind::DefensePact) && a.members.contains(&to) && !a.members.contains(&from)),
        "yield_dispute" => crate::demands::dispute(w, from, to) > 0.0,
        "drop_recognition" => crate::territory::recogniser(w, from, to, true),
        "end_atom" => crate::demands::program(w, from, to) > 0.0,
        "cede_region" => matches!(t.params["region"].as_str().and_then(|s| s.parse().ok()), Some(EntityRef::Region(r)) if w.region_loc.get(r.i()).is_some_and(|x| x.0 == to) && w.country(to).capital != r),
        _ => true,
    }
}
pub fn comply(w: &mut World, data: &GameData, i: usize) {
    let k = crate::demands::rules(data);
    let t = w.diplomacy.threats[i].clone();
    w.diplomacy.threats[i].resolved = true;
    let cause = w.cause(Some(t.from), "cause.threat", args! {"from" => cref(t.from), "to" => cref(t.to), "demand" => format!("#demand.{}", t.demand)}, false);
    grant(w, data, t.from, t.to, &t.demand, &t.params, cause);
    stand_down(w, &t);
    let d = &mut w.diplomacy;
    d.resolve[t.from.i()] = (d.resolve[t.from.i()] + k.obeyed[0]).min(1.0);
    d.resolve[t.to.i()] = (d.resolve[t.to.i()] + k.obeyed[1]).max(k.word_least[1]);
    shift(w, t.from, t.to, k.feeling.obeyed[0], k.feeling.obeyed[1]);
    w.impact(cref(t.to), k.feeling.yielded, 0.0, cause);
    w.emit(Event::new("threat_obeyed", k.news.obeyed).country(t.from).country(t.to).cause(cause).args(args! {"from" => cref(t.from), "to" => cref(t.to), "demand" => format!("#demand.{}", t.demand)}));
}
pub fn carry_out(w: &mut World, ctx: &Ctx, i: usize, scope: &str) -> Result<CauseId, String> {
    let t = w.diplomacy.threats[i].clone();
    w.diplomacy.threats[i].resolved = true;
    let k = crate::demands::rules(ctx.data);
    w.diplomacy.resolve[t.from.i()] = (w.diplomacy.resolve[t.from.i()] + k.kept).min(1.0);
    let cause = w.cause(Some(t.from), "cause.threat_done", args! {"from" => cref(t.from), "to" => cref(t.to)}, false);
    match t.action.as_str() {
        "sanctions" => sanction(w, ctx, t.from, t.to, scope, Grounds::Demand { demand: t.demand.clone(), params: t.params.clone() }, cause),
        "evidence" => { crate::proof::publish(w, ctx, t.from, t.to)?; }
        "end_aid" => { w.diplomacy.treaties.retain(|a| !(a.members.len() == 2 && a.members.contains(&t.from) && a.members.contains(&t.to))); shift(w, t.from, t.to, k.feeling.aid_ended[0], k.feeling.aid_ended[1]); }
        "war" => { let price = demand_cost(w, ctx.data, t.from, t.to, &t.demand, &t.params); let goal = if t.demand == "cede_region" { "regions" } else if t.demand == "yield_dispute" && crate::demands::claims_all(w, t.from, t.to) { "regime" } else { "punish" }; let r = t.params["region"].as_str().and_then(|s| s.parse().ok()); war::declare(w, ctx, t.from, t.to, goal, r.and_then(|e| if let EntityRef::Region(r) = e { Some(vec![r]) } else { None }).unwrap_or_default(), cause);
            if let Some(x) = w.wars.iter_mut().rev().find(|x| x.until.is_none() && x.attackers[0] == t.from && x.defenders[0] == t.to) { x.ask = Some(Claimed { demand: t.demand.clone(), params: t.params.clone(), price }); }
            crate::orgs::judge_war(w, t.from, t.to);
        }
        "nuclear" => { let r = w.country(t.to).capital; war::strike(w, ctx, t.from, r, "tactical", cause)?; }
        _ => if !crate::pacts::broken(w, t.from, t.to) { crate::pacts::sever(w, t.from, t.to); },
    }
    Ok(cause)
}
fn stand_down(w: &mut World, t: &Threat) {
    let busy = wars_of(w, t.from).next().is_some() || w.diplomacy.threats.iter().any(|x| x.id != t.id && x.from == t.from && !x.resolved && x.raised);
    if t.raised && !busy && w.country(t.from).military.mobilization == 1 { crate::actions::posture(w, t.from, 0); }
}
pub fn back_down(w: &mut World, data: &GameData, i: usize) {
    let k = crate::demands::rules(data);
    let t = w.diplomacy.threats[i].clone();
    w.diplomacy.threats[i].resolved = true;
    let loss = k.shame.of(&t.action);
    stand_down(w, &t);
    let r = &mut w.diplomacy.resolve[t.from.i()];
    *r = (*r - loss).max(k.word_least[0]);
    let cause = w.cause(Some(t.from), "cause.bluff", args! {"from" => cref(t.from), "to" => cref(t.to)}, false);
    w.impact(cref(t.from), -loss, 0.0, cause);
    w.emit(Event::new("bluff_called", if t.nuclear { k.news.nuclear_bluff } else { k.news.bluff }).country(t.from).country(t.to).cause(cause).args(args! {"from" => cref(t.from), "to" => cref(t.to), "demand" => format!("#demand.{}", t.demand)}));
}

pub fn shift(w: &mut World, a: CountryId, b: CountryId, d: f64, lasting: f64) {
    if a == b { return; }
    let r = w.diplomacy.rel_mut(a, b);
    r.score = (r.score + d).clamp(-100.0, 100.0);
    r.base = (r.base + d * lasting).clamp(-100.0, 100.0);
}
pub fn transfer(w: &mut World, from: CountryId, to: CountryId, amount: f64) -> f64 {
    let a = w.country_mut(from);
    let (gov, fx, rate) = (a.econ.gov, a.econ.fx_dealer, a.econ.m.fx.max(1e-9));
    let sent = a.econ.ledger.pay(gov, fx, amount.max(0.0), Flow::ForeignAid);
    let b = w.country_mut(to);
    let (gov, fx, back) = (b.econ.gov, b.econ.fx_dealer, b.econ.m.fx);
    b.econ.ledger.pay(fx, gov, sent / rate * back, Flow::ForeignAid);
    sent
}
pub fn sign(w: &mut World, a: CountryId, b: CountryId, kind: TreatyKind, secret: bool, months: Option<i32>) { conclude(w, a, b, kind, secret, months, "treaty_signed") }
pub fn conclude(w: &mut World, a: CountryId, b: CountryId, kind: TreatyKind, secret: bool, months: Option<i32>, news: &str) {
    if w.diplomacy.treaty(a, b, kind) { return; }
    let since = w.date;
    w.diplomacy.treaties.push(Treaty { kind, members: vec![a, b], since, until: months.map(|m| since.plus(m)), name: None, secret, pays: None, scope: None });
    if matches!(kind, TreatyKind::Alliance | TreatyKind::DefensePact) { w.diplomacy.neutral.retain(|c| *c != a && *c != b); }
    shift(w, a, b, 6.0, 0.7);
    let cause = w.cause(Some(a), "cause.treaty", args! {"kind" => format!("#treaty.{}", kind_id(kind)), "a" => cref(a), "b" => cref(b)}, secret);
    let weight = match kind { TreatyKind::Alliance => 60.0, TreatyKind::DefensePact => 55.0, TreatyKind::CustomsUnion => 48.0, _ => 32.0 };
    let e = Event::new(news, weight).country(a).country(b).cause(cause).args(args! {"a" => cref(a), "b" => cref(b), "kind" => format!("#treaty.{}", kind_id(kind))});
    w.emit(if secret { e.secret(vec![a, b]) } else { e });
}
pub fn scope_goods(scope: &str) -> Vec<Option<String>> { match scope { "technology" => TECH.iter().map(|g| Some(g.to_string())).collect(), "energy" => ENERGY.iter().map(|g| Some(g.to_string())).collect(), "finance" => vec![Some("finance".into())], _ => vec![None] } }
pub fn sanction(w: &mut World, ctx: &Ctx, a: CountryId, b: CountryId, scope: &str, grounds: Grounds, cause: CauseId) {
    let ops = crate::embargo::ops(w, b, scope, true);
    ni_core::laws::enact(w, ctx.data, a, &ops, cause);
    shift(w, a, b, -crate::embargo::strain(scope), 0.4);
    let weight = 40.0 + 40.0 * trade_share(w, b, a).max(trade_share(w, a, b));
    w.emit(Event::new("sanctions", weight.min(75.0)).country(a).country(b).cause(cause).args(args! {"from" => cref(a), "to" => cref(b), "scope" => format!("#scope.{scope}"), "why" => format!("#sanction.why.{}", grounds.id())}));
    w.diplomacy.sanctions.push(Sanction { by: a, on: b, scope: scope.into(), since: w.date, grounds, cause });
    let (ta, tb) = (trade_share(w, a, b), trade_share(w, b, a));
    w.impact(cref(b), -(1.5 * tb).min(0.6), 0.0, cause);
    w.impact(cref(a), -(0.8 * ta).min(0.4), 0.0, cause);
}
pub fn accept(w: &mut World, ctx: &Ctx, o: &Offer) {
    crate::proof::spent(w, o);
    match &o.what {
        OfferKind::Treaty { treaty, secret, .. } if crate::deals::covers(*treaty) => crate::deals::open(w, ctx.data, o.from, o.to, *treaty, *secret),
        OfferKind::Treaty { treaty, secret, scope } => { sign(w, o.from, o.to, *treaty, *secret, None); if let Some(k) = scope { crate::proof::article(w, ctx.data, o.from, o.to, *k, *secret); } }
        OfferKind::Contract { good, weekly, price, months, sell } => {
            let (from, to) = if *sell { (o.from, o.to) } else { (o.to, o.from) };
            let until = w.date.plus(*months);
            w.trade.contracts.push(Contract { from, to, good: *good, weekly: *weekly, price: *price, until });
            shift(w, o.from, o.to, 4.0, 0.5);
            let cause = w.cause(Some(o.from), "cause.contract", args! {"from" => cref(from), "to" => cref(to), "good" => format!("#good.{}", ctx.data.goods[good.i()].id)}, false);
            w.emit(Event::new("contract", 30.0).country(from).country(to).cause(cause).args(args! {"from" => cref(from), "to" => cref(to), "good" => format!("#good.{}", ctx.data.goods[good.i()].id), "months" => *months}));
        }
        OfferKind::Peace { war, terms, reparations, held } => {
            let i = *war as usize;
            let Some(x) = w.wars.get(i) else { return };
            let led = |c: CountryId| x.attackers[0] == c || x.defenders[0] == c;
            if !led(o.from) { war::leave(w, ctx.data, i, o.from, terms); } else if !led(o.to) { war::leave(w, ctx.data, i, o.to, terms); } else { war::close(w, ctx.data, i, terms, o.from, war::Bill { share: *reparations, held: *held }); }
        }
        OfferKind::CallToArms { war } => war::join(w, *war as usize, o.to, o.from),
        OfferKind::Truce => crate::reprisal::settle(w, ctx, o.from, o.to),
        OfferKind::Land { .. } | OfferKind::Union { .. } => crate::territory::acts::agree(w, ctx, o),
    }
}
pub fn waiting(w: &World, from: CountryId, to: CountryId, what: &OfferKind) -> bool {
    w.diplomacy.offers.iter().any(|o| o.from == from && o.to == to && match (&o.what, what) { (OfferKind::Treaty { treaty: a, .. }, OfferKind::Treaty { treaty: b, .. }) => a == b, (OfferKind::Contract { good: a, sell: x, .. }, OfferKind::Contract { good: b, sell: y, .. }) => a == b && x == y, (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b) })
}
pub fn made(o: &Offer) -> Date { o.until.plus(-OPEN) }
fn by_rule(w: &mut World, ctx: &Ctx) {
    let today = w.date;
    let due: Vec<u32> = w.diplomacy.offers.iter().filter(|o| !answers_himself(w, o.to) && (made(o) < today || !by_model(w, o.to))).map(|o| o.id).collect();
    for id in due {
        let Some(k) = w.diplomacy.offers.iter().position(|o| o.id == id) else { continue };
        let o = w.diplomacy.offers.remove(k);
        if crate::brain::appeal(w, ctx, o.to, &o) > 0.0 { accept(w, ctx, &o); continue; }
        let why = grounds(w, ctx, o.to, &o).into_iter().filter(|x| x.1 < 0.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| format!("#{}", x.0));
        snub(w, ctx, &o);
        turned_down(w, &o, why, None);
    }
}
pub fn snub(w: &mut World, ctx: &Ctx, o: &Offer) {
    let (d, lasting) = match o.what { OfferKind::CallToArms { .. } => (-20.0, 0.5), OfferKind::Truce => { let r = crate::reprisal::rules(ctx.data); (-r.rebuff, r.lasting) } _ => (-1.0, 0.2) };
    shift(w, o.from, o.to, d, lasting);
}
pub fn grounds(w: &World, ctx: &Ctx, me: CountryId, o: &Offer) -> Vec<(&'static str, f64)> {
    match &o.what {
        OfferKind::Treaty { treaty, scope, .. } => terms(w, ctx.data, me, o.from, *treaty, *scope),
        OfferKind::Peace { war, terms, reparations, held } if w.wars.get(*war as usize).is_some_and(|x| x.until.is_none()) => crate::war::verdict(w, ctx.data, *war as usize, me, terms, crate::war::Bill { share: *reparations, held: *held }),
        OfferKind::Truce => crate::reprisal::truce(w, ctx.data, me, o.from),
        OfferKind::CallToArms { war } if w.wars.get(*war as usize).is_some_and(|x| x.until.is_none()) => war::apart(w, ctx.data, &neighbors(w), *war as usize, me, o.from, "white").into_iter().map(|(k, x)| (k, -x)).collect(),
        OfferKind::Land { .. } | OfferKind::Union { .. } => crate::territory::acts::grounds(w, ctx, me, o),
        _ => vec![],
    }
}
pub fn turned_down(w: &mut World, o: &Offer, why: Option<String>, cause: Option<CauseId>) {
    let mut x = Event::new("offer_refused", 52.0).country(o.from).country(o.to).args(args! {"from" => cref(o.from), "to" => cref(o.to), "what" => named(&o.what), "why" => why.unwrap_or_else(|| "#offer.no_reason".into())}).secret(vec![o.from, o.to]);
    if let Some(c) = cause { x = x.cause(c); }
    w.emit(x);
}
pub fn named(what: &OfferKind) -> String {
    match what { OfferKind::Treaty { treaty, .. } => format!("#treaty.{}", kind_id(*treaty)), OfferKind::Contract { .. } => "#offer.trade".into(), OfferKind::Peace { terms, .. } => format!("#peace.{terms}"), OfferKind::CallToArms { .. } => "#offer.call_to_arms".into(), OfferKind::Land { .. } => "#offer.land".into(), OfferKind::Union { .. } => "#offer.union".into(), OfferKind::Truce => "#offer.truce".into() }
}
pub fn offer(w: &mut World, from: CountryId, to: CountryId, what: OfferKind) {
    let id = w.diplomacy.next_id;
    w.diplomacy.next_id += 1;
    let until = w.date.plus(OPEN);
    let what_key = named(&what);
    w.diplomacy.offers.push(Offer { id, from, to, what, until });
    w.emit(Event::new("offer", 62.0).country(to).country(from).args(args! {"from" => cref(from), "to" => cref(to), "what" => what_key, "offer" => id}).secret(vec![from, to]));
}
pub fn contract_value(w: &World, me: CountryId, with: CountryId, good: GoodId, price: f64, i_sell: bool) -> f64 {
    let c = w.country(me);
    let market = w.trade.world_price.get(good.i()).copied().unwrap_or(1.0).max(0.01);
    let gain = if i_sell { price / market - 1.0 } else { 1.0 - price / market };
    let fill = c.econ.x.fill.get(good.i()).copied().unwrap_or(1.0);
    gain * 2.0 + w.diplomacy.score(me, with) / 150.0 + if i_sell { (fill - 0.95).min(0.0) * 3.0 } else { (1.0 - fill) * 1.5 + 0.05 }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let field = crate::menace::Field::new(w, ctx.data);
    let views: Vec<f64> = w.countries.iter().map(|c| if c.politics.regime.democratic() { 1.0 } else { 0.0 }).collect();
    let feel = |a: CountryId, b: CountryId| w.info.sway(a).map_or(0.0, |s| s.toward(b)) * (0.4 + 0.6 * views[a.i()]);
    let n = w.countries.len();
    for i in 0..n {
        for j in 0..i {
            let (a, b) = (CountryId(j as u16), CountryId(i as u16));
            let trade = trade_share(w, a, b) + trade_share(w, b, a);
            let bloc = w.country(a).blocs.iter().any(|x| w.country(b).in_bloc(x) && (matches!(x.as_str(), "EU" | "NATO" | "GCC" | "CSTO" | "EAEU" | "EFTA") || w.diplomacy.founded.iter().any(|f| f.name == *x)));
            let r = w.diplomacy.rel(a, b);
            let pull = r.base + 14.0 * trade.min(0.6) + if bloc { 4.0 } else { 0.0 } - 5.0 * (views[i] - views[j]).abs() + 16.0 * (feel(a, b) + feel(b, a));
            let (ta, tb) = (field.menace(w, ctx.data, a, b).total, field.menace(w, ctx.data, b, a).total);
            let r = w.diplomacy.rel_mut(a, b);
            r.score = (r.score + (pull - r.score) * 0.03).clamp(-100.0, 100.0);
            r.base += (r.score - r.base) * 0.006;
            r.threat[0] += (ta - r.threat[0]) * 0.25;
            r.threat[1] += (tb - r.threat[1]) * 0.25;
            let calm = 0.5 + r.score / 220.0;
            r.trust.iter_mut().for_each(|t| *t += (calm - *t) * 0.01);
        }
    }
    let word = crate::demands::rules(ctx.data).word;
    for r in &mut w.diplomacy.resolve { *r += (word[0] - *r) * word[1]; }
    let today = w.date;
    for c in &mut w.countries { c.ai.recent.retain(|x| today.months_since(x.0) < 36); }
    w.trade.contracts.retain(|c| c.until > today);
    crate::brain::pledges(w, ctx.data);
    let ended: Vec<Treaty> = { let (keep, gone) = std::mem::take(&mut *w.diplomacy.treaties).into_iter().partition(|t: &Treaty| t.members.len() > 1 && t.until.is_none_or(|u| u > today)); w.diplomacy.treaties = Treaties::from(keep); gone };
    for t in ended.iter().filter(|t| t.members.len() == 2) { w.emit(Event::new("treaty_expired", 24.0).country(t.members[0]).country(t.members[1]).args(args! {"a" => cref(t.members[0]), "b" => cref(t.members[1]), "kind" => format!("#treaty.{}", kind_id(t.kind))})); }
    let late: Vec<Offer> = w.diplomacy.offers.iter().filter(|o| o.until <= today).cloned().collect();
    w.diplomacy.offers.retain(|o| o.until > today);
    for o in late { refuse(w, &o); }
    by_rule(w, ctx);
    threats(w, ctx, &field);
    crate::embargo::month(w, ctx, &field);
    accessions(w, ctx);
    unmasked(w, ctx.data);
    crate::designs::settle(w, ctx.data);
    crate::pacts::month(w, ctx);
}
fn unmasked(w: &mut World, d: &GameData) {
    let k = crate::designs::rules(d);
    let today = w.date;
    for u in w.info.unmasked.iter().filter(|u| u.date == today).copied().collect::<Vec<_>>() {
        shift(w, u.against, u.by, -(5.0 + 18.0 * u.weight), 0.5);
        let t = w.diplomacy.trust_mut(u.against, u.by);
        *t = (*t - 0.2 * u.weight).max(0.0);
        if u.weight <= k.grave { continue; }
        for y in w.country_ids().filter(|y| *y != u.by && *y != u.against && allied(w, *y, u.against)).collect::<Vec<_>>() { shift(w, y, u.by, -k.ally * (5.0 + 18.0 * u.weight), 0.5); }
    }
}
pub fn chill(what: &OfferKind) -> [f64; 3] { if let OfferKind::CallToArms { .. } = what { [-35.0, 0.6, 0.4] } else { [-2.0, 0.2, 1.0] } }
pub fn refuse(w: &mut World, o: &Offer) {
    let [cold, lasting, trust] = chill(&o.what);
    shift(w, o.from, o.to, cold, lasting);
    if let OfferKind::CallToArms { .. } = o.what {
        *w.diplomacy.trust_mut(o.from, o.to) *= trust;
        let cause = w.cause(Some(o.to), "cause.betrayal", args! {"from" => cref(o.to), "to" => cref(o.from)}, false);
        w.emit(Event::new("ally_betrayed", 64.0).country(o.to).country(o.from).cause(cause).args(args! {"from" => cref(o.to), "to" => cref(o.from)}));
    }
}
fn threats(w: &mut World, ctx: &Ctx, field: &crate::menace::Field) {
    for i in 0..w.diplomacy.threats.len() {
        let t = w.diplomacy.threats[i].clone();
        if t.resolved { continue; }
        if at_war(w, t.from, t.to) {
            w.diplomacy.threats[i].resolved = true;
            if t.action == "war" && w.wars.iter().any(|x| x.until.is_none() && x.attackers.contains(&t.from) && x.defenders.contains(&t.to)) { w.diplomacy.resolve[t.from.i()] = (w.diplomacy.resolve[t.from.i()] + crate::demands::rules(ctx.data).kept).min(1.0); }
            continue;
        }
        let b = trusted(w, ctx.data, field, &t);
        w.diplomacy.threats[i].believed = b;
        if !answers_himself(w, t.to) && !t.defied && (t.made < w.date || !by_model(w, t.to)) && would_comply(w, ctx.data, field, &t) > 0.0 { comply(w, ctx.data, i); continue; }
        let grace = i32::from(answers_himself(w, t.from));
        if w.date >= t.deadline.plus(grace) {
            let own = !answers_himself(w, t.from) && !t.nuclear;
            let (scope, worth) = if own && t.action == "sanctions" { crate::embargo::choose(w, ctx, field, &t) } else { ("everything", 0.0) };
            let act = own && if t.action == "sanctions" { worth > crate::demands::shame(w, ctx.data, t.from, &t.action) } else { crate::demands::meant(w, ctx.data, field, &t) };
            let bill = if t.action == "war" { (war::bill(w, t.from, t.to) - t.shown).max(0.0) } else { 0.0 };
            if act && w.country(t.from).politics.capital >= bill && carry_out(w, ctx, i, scope).is_ok() { w.country_mut(t.from).politics.capital -= bill; } else { back_down(w, ctx.data, i); }
        } else if w.date == t.deadline { w.emit(Event::new("threat_due", 66.0).country(t.from).country(t.to).args(args! {"from" => cref(t.from), "to" => cref(t.to), "threat" => t.id}).secret(vec![t.from])); }
    }
    let today = w.date;
    w.diplomacy.threats.retain(|t| !t.resolved || today.months_since(t.made) < 60);
}

pub fn bloc_terms(w: &World, ctx: &Ctx, c: CountryId, bloc: &str) -> Vec<(&'static str, f64)> {
    let x = w.country(c);
    let p = |k: &str| x.policies[ctx.data.policy(k).i()];
    let members: Vec<CountryId> = w.countries.iter().filter(|m| m.id != c && m.in_bloc(bloc)).map(|m| m.id).collect();
    let coldest = members.iter().map(|m| w.diplomacy.score(*m, c)).fold(100.0, f64::min);
    let mut v = vec![("why.members_agree", ((coldest + 5.0) / 40.0).clamp(0.0, 1.0))];
    v.extend(crate::blocs::refusal(w, c, bloc).and_then(|r| crate::blocs::support(w, ctx.data, r)).map(|x| ("why.peoples_vote", x)));
    if matches!(bloc, "EU" | "NATO" | "EFTA") {
        v.push(("why.democracy", if x.politics.regime.democratic() { ((p("press_freedom") + p("judicial_independence") + p("election_fairness")) / 2.0).min(1.0) } else { 0.0 }));
        v.push(("why.no_war", if wars_of(w, c).next().is_some() || x.regions.iter().any(|r| r.occupied_by.is_some()) { if bloc == "NATO" { 0.0 } else { 0.5 } } else { 1.0 }));
    }
    if bloc == "EU" { v.push(("why.clean_state", (x.honesty() / 0.55).min(1.0))); v.push(("why.reforms", ((p("business_regulation") + p("environment_regulation")) / 0.8).min(1.0))); }
    v
}
fn accessions(w: &mut World, ctx: &Ctx) {
    let mut list = std::mem::take(&mut w.diplomacy.accessions);
    list.retain_mut(|a| {
        let ready = bloc_terms(w, ctx, a.country, &a.bloc).iter().map(|x| x.1).fold(1.0, f64::min);
        let months = match a.bloc.as_str() { "EU" => 72.0, "NATO" => 18.0, _ => 12.0 };
        a.progress += if ready > 0.55 { ready / months } else { -0.2 / months };
        if a.progress < 1.0 { return a.progress > -0.3; }
        enter(w, a.country, &a.bloc);
        false
    });
    w.diplomacy.accessions = list;
}
pub fn enter(w: &mut World, c: CountryId, bloc: &str) {
    w.country_mut(c).blocs.push(bloc.into());
    w.diplomacy.refusals.retain(|r| r.country != c || r.bloc != bloc);
    for t in &mut w.diplomacy.treaties { if t.name.as_deref() == Some(bloc) && !t.members.contains(&c) { t.members.push(c); if matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact) { w.diplomacy.neutral.retain(|x| *x != c); } } }
    let cause = w.cause(Some(c), "cause.bloc_join", args! {"country" => cref(c), "bloc" => bloc}, false);
    w.emit(Event::new("bloc_joined", 68.0).country(c).cause(cause).args(args! {"country" => cref(c), "bloc" => bloc}));
}
pub fn leave(w: &mut World, c: CountryId, bloc: &str) -> CauseId {
    w.country_mut(c).blocs.retain(|b| b != bloc);
    crate::blocs::left(w, c, bloc);
    for t in &mut w.diplomacy.treaties { if t.name.as_deref() == Some(bloc) { t.members.retain(|m| *m != c); } }
    let members: Vec<CountryId> = w.countries.iter().filter(|m| m.in_bloc(bloc)).map(|m| m.id).collect();
    for m in members { shift(w, c, m, -18.0, 0.7); }
    let cause = w.cause(Some(c), "cause.bloc_leave", args! {"country" => cref(c), "bloc" => bloc}, false);
    w.impact(cref(c), -0.3, 0.0, cause);
    w.emit(Event::new("bloc_left", 74.0).country(c).cause(cause).args(args! {"country" => cref(c), "bloc" => bloc}));
    cause
}
