use crate::{diplomacy::*, power::*};
use ni_core::prelude::*;
use ni_people::files::{proof, share};

#[derive(serde::Deserialize)]
pub struct Rules { pub rivals: f64, pub friends: f64, pub lasting: f64, pub review: i32, pub warm: f64 }
const WANTED: [TreatyKind; 2] = [TreatyKind::NonAggression, TreatyKind::FreeTrade];
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/proof.json").expect("nations/proof.json")).expect("nations/proof.json")) }

pub fn asked(cmd: &Command, k: TreatyKind) -> Result<Option<Sharing>, String> {
    if k != TreatyKind::IntelSharing { return Ok(None); }
    match cmd.str("scope") { Ok(s) => Sharing::parse(s).map(Some).ok_or("unknown scope".into()), Err(_) => Ok(Some(Sharing::Threats)) }
}
fn pact(t: &Treaty, a: CountryId, b: CountryId) -> bool { t.kind == TreatyKind::IntelSharing && t.members.len() == 2 && t.members.contains(&a) && t.members.contains(&b) }
pub fn bilateral(w: &World, a: CountryId, b: CountryId) -> Option<Sharing> { w.diplomacy.treaties.iter().find(|t| pact(t, a, b)).map(|t| t.scope.unwrap_or(Sharing::Threats)) }
fn depth(k: Sharing) -> f64 { (1.0 + f64::from(k as u8)) / Sharing::ALL.len() as f64 }
pub fn echo(w: &World, d: &GameData, a: CountryId, b: CountryId, k: Sharing) -> Vec<(CountryId, CountryId, f64)> {
    let r = rules(d);
    let mut v = vec![];
    for z in w.country_ids().filter(|z| *z != a && *z != b && w.country(*z).alive()) {
        for (one, two) in [(a, b), (b, a)] {
            let cold = (-w.diplomacy.score(z, two) / 100.0).max(0.0);
            if cold > 0.0 { v.push((z, one, -r.rivals * cold * depth(k))); }
        }
        if allied(w, z, a) && allied(w, z, b) { v.extend([(z, a, r.friends * depth(k)), (z, b, r.friends * depth(k))]); }
    }
    v
}
pub fn article(w: &mut World, d: &GameData, a: CountryId, b: CountryId, k: Sharing, secret: bool) {
    let old = w.diplomacy.treaties.iter().find(|t| pact(t, a, b)).and_then(|t| t.scope);
    if old == Some(k) { return; }
    if let Some(t) = w.diplomacy.treaties.iter_mut().find(|t| pact(t, a, b)) { t.scope = Some(k); } else { return; }
    if !secret && old.is_none_or(|o| k > o) { for (z, x, n) in echo(w, d, a, b, k) { shift(w, z, x, n, rules(d).lasting); } }
}
pub fn spent(w: &mut World, o: &Offer) { w.diplomacy.tabled.retain(|x| !(x.own && x.by == o.from && x.to == o.to)); }
pub fn publish(w: &mut World, ctx: &Ctx, a: CountryId, t: CountryId) -> Result<(), String> {
    let g = proof::grip(w, ctx.data, a, t).ok_or("we hold nothing this state would fear to see published")?;
    proof::publish(w, ctx, a, &g);
    Ok(())
}

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let d = ctx.data;
    let (c, r) = (w.country(me), rules(d));
    let mut out = vec![];
    if !c.full() || (w.date.0 + i32::from(me.0)) % r.review != 0 { return out; }
    let mut add = |action: &str, params: Value, key: &str, x: CountryId, v: f64| out.push(Candidate { action: action.into(), params, key: format!("option.{key}"), args: args! {"country" => cref(x)}, value: [("security".to_string(), v)].into() });
    let iso = |x: CountryId| w.country(x).iso3.clone();
    for x in w.country_ids().filter(|x| *x != me && w.country(*x).full() && !at_war(w, me, *x)) {
        let have = bilateral(w, me, x);
        let worth = |k: Sharing| sum(&share::terms(w, d, me, x, k));
        if let Some(k) = have.filter(|k| sum(&willing(w, me, x, TreatyKind::IntelSharing)) + worth(*k) < 0.0 && w.diplomacy.score(me, x) < r.warm) { add("nations.end_treaty", json!({"country": iso(x), "kind": "intel_sharing"}), "end_sharing", x, -worth(k).min(0.0) - w.diplomacy.score(me, x).min(0.0) / 100.0); }
        if w.diplomacy.score(me, x) > r.warm && common_threat(w, me, x) > FEAR && (have.is_some() || !w.diplomacy.treaty(me, x, TreatyKind::IntelSharing)) && !waiting(w, me, x, &OfferKind::Treaty { treaty: TreatyKind::IntelSharing, secret: false, scope: None }) {
            let warm = sum(&willing(w, me, x, TreatyKind::IntelSharing));
            let best = Sharing::ALL.into_iter().filter(|k| have.is_none_or(|h| *k > h)).map(|k| (k, worth(k))).filter(|z| z.1 > 0.0 && warm + z.1 > 0.0).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
            if let Some((k, v)) = best { add("nations.treaty", json!({"country": iso(x), "kind": "intel_sharing", "scope": k.id()}), "intel_sharing", x, v); }
        }
        let laid = w.diplomacy.tabled.iter().any(|z| z.own && z.by == me && z.to == x);
        let Some(g) = proof::grip(w, d, me, x) else { continue };
        let net = g.fear - pride(w, d, x);
        if !laid && net <= 0.0 { continue; }
        for k in WANTED {
            let mine = sum(&willing(w, me, x, k));
            if mine <= 0.0 || w.diplomacy.treaty(me, x, k) { continue; }
            let order = json!({"country": iso(x), "kind": kind_id(k)});
            if !ctx.systems.iter().find(|s| s.id() == "nations").is_some_and(|s| s.preview(w, ctx, &Command::new(me, Source::Algorithm, "nations.treaty", order.clone())).is_ok()) { continue; }
            let now = sum(&willing(w, x, me, k));
            if laid && now > 0.0 && !waiting(w, me, x, &OfferKind::Treaty { treaty: k, secret: false, scope: None }) { add("nations.treaty", order, kind_id(k), x, mine); }
            if !laid && now <= 0.0 && now + net > 0.0 { add("people.give_file", json!({"file": g.file, "way": "table", "to": cref(x)}), "lay_evidence", x, mine); }
        }
    }
    out
}
