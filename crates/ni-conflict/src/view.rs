use crate::{rules::{Rules, rules}, act::knows, book::*, border, ends, facts::*, fight, onset};
use ni_core::prelude::*;
use EntityRef as E;

fn r(x: f64, d: i32) -> f64 { let k = 10f64.powi(d); (x * k).round() / k }
fn tidy(x: f64) -> f64 { if x < 20.0 { x.round() } else { let k = 10f64.powf(x.log10().floor() - 1.0); (x / k).round() * k } }
fn eyes(rule: &Rules, w: &World, v: Viewer, m: &Movement) -> f64 { if v.sees(m.home) || v.sees(m.against()) || v.country.is_some_and(|c| m.backing.iter().any(|b| b.country == c)) { 1.0 } else { v.country.map_or(rule.view.eyes_public, |c| w.country(c).services.intel.get(m.home.i()).copied().unwrap_or(rule.abroad.eyes_none) as f64) } }
fn blur(rule: &Rules, w: &World, m: &Movement, k: f64, salt: u64, x: f64) -> f64 { if k >= 1.0 { return x; } x * (rule.view.blur * (1.0 - k) * Rng::derive(w.seed, (w.date.0 / rule.view.blur_months) as u64, "conflict.blur", (m.id as u64) << 4 | salt).range(-1.0, 1.0)).exp() }

struct Look<'a> { w: &'a World, ctx: &'a Ctx<'a>, v: Viewer, lang: &'a str }
impl Look<'_> {
    fn text(&self, k: &str) -> String { self.ctx.data.text(self.lang, k).to_string() }
    fn why(&self, v: &[(String, f64)]) -> Vec<Value> { v.iter().map(|x| json!({"text": self.text(&x.0), "value": r(x.1, 2)})).collect() }
    fn movement(&self, m: &Movement, full: bool) -> Value {
    let rule = rules(self.ctx.data);
        let w = self.w;
        let k = eyes(rule, w, self.v, m);
        let men = tidy(blur(rule, w, m, k, 1, m.fighters));
        let years: Vec<Value> = m.years.iter().map(|y| json!([y.0, y.1.iter().map(|x| tidy(*x as f64)).sum::<f64>()])).collect();
        let me = self.v.country;
        let backing: Vec<Value> = m.backing.iter().filter(|b| b.state || b.public || me == Some(b.country) || self.v.omniscient || me.is_some_and(|c| b.known.contains(&c)))
            .map(|b| json!({"country": b.country, "state": b.state, "money": r(b.money, 1), "arms": r(b.arms, 1), "training": b.training, "haven": b.haven, "troops": b.troops, "since": b.since.0, "public": b.public || b.state, "dead": tidy(b.dead)})).collect();
        let mut out = json!({
            "id": m.id, "name": spelled(&m.name, self.lang), "band": m.band.id(), "band_text": self.text(&format!("conflict.band.{}", m.band.id())), "home": m.home, "foe": m.foe, "phase": m.phase.id(), "phase_text": self.text(&format!("conflict.phase.{}", m.phase.id())),
            "founded": m.founded.0, "opened": m.opened.map(|d| d.0), "ended": m.ended.map(|d| d.0), "end": m.end.map(|e| self.text(&format!("conflict.end.{}", e.id()))), "fighters": men, "held": r(blur(rule, w, m, k, 2, m.held).min(1.0), 3), "toll": tidy(m.toll()), "dead": m.dead.map(tidy),
            "regions": m.bases.iter().map(|b| json!({"region": b.region, "hold": r(blur(rule, w, m, k, 3, b.hold).min(1.0), 3), "support": r(fight::backing(w.region(b.region), &b.support), 3)})).collect::<Vec<_>>(), "backing": backing, "years": years, "sure": k >= 1.0, "state": m.country,
        });
        if !full { return out; }
        out["leader"] = m.leader.map_or(Value::Null, |p| { let x = w.person(p); json!({"id": E::Person(p), "name": x.called(self.lang), "face": x.face, "female": x.female, "age": x.age(w.date)}) });
        out["arms"] = json!(r(blur(rule, w, m, k, 4, m.arms).min(1.0), 2));
        out["why"] = json!(self.why(&m.why));
        out["atrocities"] = json!(m.atrocities);
        out["accord"] = m.accord.as_ref().map_or(Value::Null, |a| json!({"since": a.since.0, "terms": self.text(&format!("conflict.terms.{}", a.terms)), "kept": r(a.kept.clamp(0.0, 1.0), 2)}));
        if k >= rule.view.eyes_full {
            let fx = w.country(m.home).econ.m.fx.max(1e-9);
            out["income_usd"] = json!(m.income.iter().map(|(a, b)| json!({"key": a, "text": self.text(a), "value": r(b * 12.0 / fx, 2)})).collect::<Vec<_>>());
            out["funded"] = json!(r(m.funded, 2));
            out["unity"] = json!(r(m.unity, 2));
            out["groups"] = json!(GroupKind::ALL.iter().map(|g| { let (mut a, mut n) = (0.0, 0.0); for b in &m.bases { let s = w.region(b.region).groups[g.i()].size; a += s * b.support[g.i()]; n += s; } json!({"group": g.id(), "support": r(a / f64::max(n, 1e-9), 3)}) }).collect::<Vec<_>>());
        }
        if me == Some(m.against()) {
            out["odds"] = json!(r(m.odds, 2));
            if m.phase.armed() || m.phase == Course::Frozen { out["terms"] = json!(ends::TERMS.iter().filter(|t| **t != "independence" || m.band == Band::Separatist).map(|t| { let p = ends::weigh(rule, w, m, t); let s: f64 = p.iter().map(|x| x.1).sum(); json!({"id": t, "text": self.text(&format!("conflict.terms.{t}")), "chance": r(1.0 / (1.0 + (-rule.ends.accept * s).exp()), 2), "why": p.iter().map(|x| json!({"text": self.text(x.0), "value": r(x.1, 2)})).collect::<Vec<_>>()}) }).collect::<Vec<_>>()); }
        }
        out
    }
}

pub fn risk(w: &World, ctx: &Ctx, c: CountryId) -> (Vec<(&'static str, f64)>, [f64; 4]) {
    let near = neighbours(w);
    let f = &learn(w, ctx.data, &near)[c.i()];
    let b = book(ctx.data);
    let pace: [f64; 4] = std::array::from_fn(|k| onset::paces(w, ctx.data, f, c, k).iter().map(|x| x.1 * 12.0).sum());
    let o = b.odds(0);
    let mut v = onset::terms(f, o);
    v.retain(|x| x.0 != "why.conflict.faith");
    v.extend(f.shocks.iter().map(|x| (if x.1 < 0.0 { eased(x.0) } else { x.0 }, x.1)));
    (v, pace)
}
fn eased(k: &'static str) -> &'static str {
    match k { "why.conflict.neighbour" => "why.conflict.neighbour_calmer", "why.conflict.radical" => "why.conflict.radical_less", "why.conflict.unrest" => "why.conflict.unrest_less", "why.conflict.anger" => "why.conflict.anger_less", _ => k }
}

pub fn seen(w: &World, ctx: &Ctx, v: Viewer, m: &Movement) -> Value { Look { w, ctx, v, lang: &w.settings.lang }.movement(m, false) }
pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> {
    let rule = rules(ctx.data);
    let look = Look { w, ctx, v, lang: &w.settings.lang };
    let seen = |m: &&Movement| v.omniscient || v.country.is_none_or(|c| knows(rule, w, c, m));
    Some(match method {
        "world" => {
            let list: Vec<Value> = w.conflict.movements.iter().filter(|m| m.alive() && !matches!(m.band, Band::Mercenary)).filter(seen).map(|m| look.movement(m, false)).collect();
            let past: Vec<Value> = w.conflict.movements.iter().rev().filter(|m| !m.alive() && m.opened.is_some()).take(40).map(|m| look.movement(m, false)).collect();
            let rows: Vec<Value> = w.conflict.disputes.iter().filter(|q| q.kind != "backing" || v.omniscient || v.sees(q.by)).filter(|q| q.heat > 0.02 || q.clashes > 0).map(|q| quarrel(&look, q)).collect();
            Ok(json!({"movements": list, "past": past, "disputes": rows}))
        }
        "country" => {
            let c = p["country"].as_str().and_then(|k| ctx.data.find_country(k)).or_else(|| p["country"].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16))).or(v.country);
            let Some(c) = c else { return Some(Err("choose a country".into())) };
            let s = w.conflict.stances.get(&c).copied().unwrap_or_default();
            let (parts, pace) = risk(w, ctx, c);
            let mine = v.sees(c);
            let abroad: Vec<Value> = w.conflict.movements.iter().filter(|m| m.alive() && m.home != c && m.backing.iter().any(|b| b.country == c && (mine || b.public || b.state))).map(|m| look.movement(m, false)).collect();
            let list: Vec<Value> = w.conflict.of(c).filter(|m| mine || v.omniscient || v.country.is_none_or(|x| knows(rule, w, x, m))).map(|m| look.movement(m, true)).collect();
            let rows: Vec<Value> = w.conflict.disputes.iter().filter(|q| q.by == c || q.holder == c).filter(|q| mine || q.kind != "backing").map(|q| quarrel(&look, q)).collect();
            Ok(json!({"country": E::Country(c), "movements": list, "abroad": abroad, "disputes": rows, "past": w.conflict.movements.iter().rev().filter(|m| !m.alive() && m.opened.is_some() && m.home == c).take(12).map(|m| look.movement(m, false)).collect::<Vec<_>>(),
                "stance": {"approach": s.approach.id(), "hearts": s.hearts, "militias": s.militias, "effort": s.effort, "men": tidy(s.men), "spent": r(s.spent, 2), "amnesty": s.amnesty.filter(|d| *d > w.date).map(|d| d.0)},
                "risk": {"year": r(1.0 - (-pace.iter().sum::<f64>()).exp(), 3), "kinds": onset::KINDS.iter().zip(pace).map(|(k, x)| json!({"id": k.id(), "text": look.text(&format!("conflict.band.{}", k.id())), "year": r(1.0 - (-x).exp(), 3)})).collect::<Vec<_>>(), "why": parts.iter().filter(|x| x.1.abs() > 0.02).map(|x| json!({"text": look.text(x.0), "value": r(x.1, 2)})).collect::<Vec<_>>()}}))
        }
        _ => return None,
    })
}
fn quarrel(l: &Look, q: &Quarrel) -> Value {
    let rule = rules(l.ctx.data);
    let w = l.w;
    let near = neighbours(w);
    let war = l.v.country.filter(|c| *c == q.by || *c == q.holder).and_then(|me| border::motive(rule, w, l.ctx.data, &near, me, if me == q.by { q.holder } else { q.by }, q)).map(|m| json!({"win": r(m.win, 2), "worth": r(m.worth, 2), "goal": m.goal, "why": m.parts.iter().filter(|x| x.1.abs() > 0.02).map(|x| json!({"text": l.text(x.0), "value": r(x.1, 2)})).collect::<Vec<_>>()}));
    json!({"by": q.by, "holder": q.holder, "region": q.region, "kind": q.kind, "kind_text": l.text(&format!("conflict.quarrel.{}", q.kind)), "weight": r(q.weight, 2), "heat": r(q.heat, 2), "clashes": q.clashes, "dead": tidy(q.dead), "year": tidy(q.year), "last": q.last.map(|d| d.0), "crisis": q.crisis.map(|d| d.0), "fighting": border::fighting(w, q.by, q.holder), "war": war})
}

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let c = ask.country;
    match ask.concept {
        "conflict.risk" => {
            let (mut parts, pace) = risk(w, ctx, c);
            parts.retain(|x| x.1.abs() > 0.01);
            let mut card = Card::of(1.0 - (-pace.iter().sum::<f64>()).exp());
            for (k, k2) in onset::KINDS.iter().zip(pace) { card = card.fact(&format!("#conflict.band.{}", k.id()), 1.0 - (-k2).exp(), "percent", ""); }
            for (k, x) in parts { card = card.fact(&format!("#{k}"), x, "score", ""); }
            Some(card)
        }
        "conflict.toll" => {
            let list: Vec<&Movement> = w.conflict.of(c).filter(|m| ask.sees || m.opened.is_some()).collect();
            let mut card = Card::of(list.iter().map(|m| m.toll()).sum());
            for m in list { card = card.parts([CardPart::new(spelled(&m.name, ask.lang), m.toll())]); }
            Some(card)
        }
        "conflict.held" => {
            let list: Vec<&Movement> = w.conflict.movements.iter().filter(|m| m.alive() && m.home == c && m.band != Band::Militia).filter(|m| ask.sees || m.opened.is_some()).collect();
            let k = |m: &Movement| if ask.sees { m.held } else { (m.held * 20.0).round() / 20.0 };
            let mut card = Card::of(list.iter().map(|m| k(m)).sum());
            for m in list { card = card.parts([CardPart::new(spelled(&m.name, ask.lang), k(m))]); }
            Some(card)
        }
        _ => None,
    }
}
