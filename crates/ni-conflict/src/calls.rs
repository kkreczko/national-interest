use crate::{act::stance, facts::{Facts, learn, neighbours}, fight::{Look, look, pardoned}, mind, rules::rules};
use ni_core::{calls::{choices, seen, worth}, model::conflict::*, prelude::*};
use EntityRef as E;

fn pct(x: f64) -> f64 { (x * 100.0).round() }

fn rebels(w: &World, ctx: &Ctx, me: CountryId, facts: &[Facts], m: &Movement, all: &[Candidate]) -> Option<Call> {
    let c = w.country(me);
    let offers: Vec<&Candidate> = all.iter().filter(|o| o.action == "conflict.offer" && o.params["movement"] == json!(m.id)).collect();
    let mut list: Vec<(String, &Candidate)> = offers.iter().filter_map(|o| Some((o.params["terms"].as_str()?.to_string(), *o))).collect();
    for (id, o) in all.iter().filter_map(|o| match o.action.as_str() { "conflict.strategy" => o.params["approach"].as_str().map(|a| (a.to_string(), o)), "conflict.amnesty" => Some(("amnesty".to_string(), o)), _ => None }) { if id != "contain" { list.push((id, o)); } }
    if list.is_empty() { return None; }
    list.sort_by(|a, b| worth(c, &b.1.value).total_cmp(&worth(c, &a.1.value)).then(a.0.cmp(&b.0)));
    list.truncate(choices(ctx.data).most);
    let held = (m.held * 1000.0).round() / 10.0;
    let old = w.conflict.stances.get(&me).copied().unwrap_or_default();
    let now = look(w, ctx.data, facts, m, &old)?;
    let ratio = |x: f64| (x * 100.0).round() / 100.0;
    let told = |x: &Look| args! {"odds" => ratio(x.odds), "dead" => x.dead.round(), "aim" => pct(x.aim)};
    let mut k = Call::situation(format!("rebels:{}", m.id), "conflict", "call.rebels", args! {"name" => m.name.clone()}, w.date, None)
        .now("call.why.rebels", args! {"n" => m.fighters.round(), "held" => held}).because("call.why.rebels_toll", args! {"n" => m.killed().round()}).stake("call.stake.rebels", args! {"n" => ratio(now.odds), "dead" => now.dead.round()});
    for (id, o) in list {
        let p = seen(w, ctx, me, o)?;
        let mut a = Answer::of(&id, &format!("reply.rebels.{id}"), o);
        if let Some(x) = p.success { a = a.says("call.says.rebels_offer", args! {"n" => pct(x)}); }
        if o.action == "conflict.strategy" { a = a.says("call.says.rebels_way", told(&look(w, ctx.data, facts, m, &stance(rules(ctx.data), &o.params, old))?)); }
        if o.action == "conflict.amnesty" { a = a.says("call.says.rebels_home", args! {"n" => (m.fighters * pardoned(rules(ctx.data), m, now.faith)).max(0.0).round()}); }
        k = k.reply(a.says(&format!("call.says.rebels_{id}"), Args::new()));
    }
    Some(k.reply(Answer::quiet("none", "reply.rebels.none").says("call.says.rebels_none", told(&now))))
}

fn border(w: &World, ctx: &Ctx, me: CountryId, o: &Candidate) -> Option<Call> {
    let rule = rules(ctx.data);
    let iso = o.params["country"].as_str()?;
    let foe = w.countries.iter().find(|c| c.iso3 == iso)?.id;
    let q = w.conflict.disputes.iter().filter(|q| (q.by, q.holder) == (me, foe) || (q.holder, q.by) == (me, foe)).max_by(|a, b| a.year.total_cmp(&b.year).then(a.strain.total_cmp(&b.strain)))?;
    let (ours, theirs) = (w.country(me).military.strength(), w.country(foe).military.strength());
    let share = (theirs / (ours + theirs).max(1e-9)).clamp(rule.border.side[0], rule.border.side[1]);
    let named = args! {"country" => E::Country(foe)};
    let mut k = Call::situation(format!("border:{iso}"), "conflict", if q.clashes > 0 { "call.border" } else { "call.border_tense" }, named, w.date, None).from(E::Country(foe), None)
        .now("call.why.border", args! {"n" => q.clashes, "dead" => q.year.round()}).because("call.why.border_score", args! {"n" => w.diplomacy.score(me, foe).round()}).stake("call.stake.border", args! {"n" => pct(q.strain)});
    k = k.reply(Answer::of("calm", "reply.border.calm", o).says("call.says.border_calm", args! {"n" => pct(seen(w, ctx, me, o)?.success?), "score" => rule.act.calm_shift[0]}));
    for (id, scale) in [("probe", 1.0), ("strike", rule.act.strike)] {
        let hit = Candidate { action: "conflict.clash".into(), params: json!({"country": iso, "scale": id}), value: Default::default(), key: String::new(), args: Args::new() };
        let dead = rule.border.dead[0] * scale;
        k = k.reply(Answer::of(id, &format!("reply.border.{id}"), &hit).says("call.says.border_hit", args! {"n" => dead.round(), "ours" => (dead * share).round(), "score" => (rule.border.shift[0] + rule.border.shift[1] * dead.max(1.0).log10()).round()}));
    }
    Some(k.reply(Answer::quiet("none", "reply.border.none").says("call.says.border_none", args! {"n" => pct(q.strain)})))
}

pub fn calls(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Call> {
    if !w.country(me).played() { return vec![]; }
    let all = mind::candidates(w, ctx, me);
    let mut own: Vec<&Movement> = w.conflict.of(me).filter(|m| m.against() == me && m.alive() && m.band.rebel() && !matches!(m.phase, Course::Frozen | Course::State)).collect();
    own.sort_by(|a, b| b.held.total_cmp(&a.held).then(b.fighters.total_cmp(&a.fighters)).then(a.id.cmp(&b.id)));
    let facts = if own.is_empty() { vec![] } else { learn(w, ctx.data, &neighbours(w)) };
    let wide: Vec<Candidate> = all.iter().filter(|o| matches!(o.action.as_str(), "conflict.strategy" | "conflict.amnesty")).cloned().collect();
    let mut out = vec![];
    for (i, m) in own.iter().enumerate() {
        let mine: Vec<Candidate> = all.iter().filter(|o| o.action == "conflict.offer").cloned().chain(if i == 0 { wide.clone() } else { vec![] }).collect();
        out.extend(rebels(w, ctx, me, &facts, m, &mine));
    }
    out.extend(all.iter().filter(|o| o.action == "conflict.calm").filter_map(|o| border(w, ctx, me, o)));
    out
}
