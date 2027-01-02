use crate::{plague, refuge, unrest};
use ni_core::{calls::{seen, worth}, prelude::*};
use EntityRef as E;

fn pct(x: f64) -> f64 { (x * 100.0).round() }
fn text<'a>(o: &'a Candidate, k: &str) -> &'a str { o.params[k].as_str().unwrap_or_default() }

fn protest(w: &World, me: CountryId, r: RegionId, list: &[&Candidate]) -> Call {
    let x = w.region(r);
    let now = pct(x.unrest);
    let next = unrest::WAVES.iter().rev().find(|k| x.unrest < k.0);
    let mut k = Call::situation(format!("protest:{}", r.0), "strike", "call.protest", args! {"region" => E::Region(r)}, w.date, None).now("call.why.protest", args! {"n" => now});
    let mut why: Vec<(&str, f64)> = unrest::UNREST.iter().copied().zip(x.sparks.iter().copied()).filter(|s| s.1 > 0.0).collect();
    why.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (key, v) in why.into_iter().take(2) { k = k.because("call.why.spark", args! {"what" => format!("#{key}"), "n" => pct(v)}); }
    k = match next { Some((from, key)) => k.stake("call.stake.protest", args! {"n" => now, "from" => pct(*from), "what" => format!("#call.wave.{key}")}), None => k.stake("call.stake.protest_most", args! {"n" => now}) };
    let of = |how: &str| list.iter().copied().find(|o| if how == "relief" { o.action == "society.relief" } else { text(o, "method") == how });
    let c = w.country(me);
    let hard = match (of("police"), of("force")) { (Some(a), Some(b)) => Some(if worth(c, &b.value) > worth(c, &a.value) { b } else { a }), (a, b) => a.or(b) };
    for o in [of("dialogue"), of("relief"), hard].into_iter().flatten() {
        let how = if o.action == "society.relief" { "relief" } else { text(o, "method") };
        let mut a = Answer::of(how, &format!("reply.protest.{how}"), o).says("call.says.protest", args! {"old" => now, "new" => pct(x.unrest * unrest::hand(how).left)});
        if how == "force" { let [low, high] = unrest::killed(x, x.unrest); a = a.says("call.says.killed", args! {"low" => low, "high" => high}); }
        k = k.reply(a.says(&format!("call.says.protest_{how}"), Args::new()));
    }
    k.reply(Answer::quiet("none", "reply.protest.none").says("call.says.protest_none", args! {"n" => now}))
}

fn guests(w: &World, ctx: &Ctx, me: CountryId, list: &[&Candidate]) -> Option<Call> {
    let r = &w.country(me).society.refuge;
    let first = list.iter().copied().find(|o| text(o, "method") != "open")?;
    let strain = pct(r.strain);
    let mut k = Call::situation("refugees".into(), "refuge", "call.refugees", args! {"n" => (r.guests() * 1000.0).round()}, w.date, None).now("call.why.refugees", args! {"n" => strain}).stake("call.stake.refugees", args! {"n" => strain});
    if let Some((from, n)) = r.hosted.iter().max_by(|a, b| a.1.total_cmp(&b.1)) { k = k.because("call.why.refugees_from", args! {"country" => E::Country(*from), "n" => (n * 1000.0).round()}); }
    for (how, budget) in [("camps", refuge::CAMPS), ("close", 0.0)] {
        let o = list.iter().copied().find(|o| text(o, "method") == how).cloned().unwrap_or_else(|| Candidate { action: first.action.clone(), params: json!({"method": how, "budget": budget, "_turn": first.params["_turn"]}), value: Default::default(), key: String::new(), args: Args::new() });
        let Some(p) = seen(w, ctx, me, &o) else { continue };
        k = k.reply(Answer::of(how, &format!("reply.refugees.{how}"), &o).says("call.says.refugees", args! {"old" => strain, "new" => pct(r.strain + p.effects.get("metric.strain").copied().unwrap_or(0.0))}).says(&format!("call.says.refugees_{how}"), Args::new()));
    }
    Some(k.reply(Answer::quiet("none", "reply.refugees.none").says("call.says.refugees_none", args! {"n" => strain})))
}

fn epidemic(w: &World, ctx: &Ctx, me: CountryId, all: &[Candidate]) -> Option<Call> {
    let q = &w.country(me).society.response;
    let list: Vec<&Candidate> = all.iter().filter(|o| ["option.health_light", "option.health_medium", "option.health_hard", "option.health_contain", "option.health_hide"].contains(&o.key.as_str())).collect();
    let g = w.plagues.list.iter().filter(|g| g.over.is_none() && (g.known.is_some() || w.region_loc[g.origin.i()].0 == me)).max_by(|a, b| a.new.total_cmp(&b.new))?;
    if list.is_empty() { return None; }
    let named = args! {"plague" => g.name.clone()};
    let many = |x: f64| ((x * 1000.0).round()).max(0.0);
    let mut k = Call::situation(format!("epidemic:{}", g.id), "health", if g.known.is_some() { "call.epidemic" } else { "call.outbreak" }, named, w.date, None).now("call.why.epidemic", args! {"cases" => many(q.cases), "dead" => many(q.dead)}).because("call.why.beds", args! {"n" => pct(q.load)});
    k = if q.before > 0.0 { k.stake("call.stake.epidemic", args! {"n" => pct(q.cases / q.before - 1.0), "cases" => many(q.cases * q.cases / q.before)}) } else { k.stake("call.stake.epidemic_new", Args::new()) };
    for o in list {
        let id = o.key.trim_start_matches("option.health_");
        let [meet, work] = plague::bite(w, ctx, me, g, &o.params);
        k = k.reply(Answer::of(id, &format!("reply.epidemic.{id}"), o).says("call.says.epidemic", args! {"meet" => pct(1.0 - meet), "work" => (work * 1000.0).round() / 10.0}));
    }
    Some(k.reply(Answer::quiet("none", "reply.epidemic.none").says("call.says.epidemic_none", Args::new())))
}

pub fn calls(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Call> {
    if !w.country(me).played() { return vec![]; }
    let mut out = vec![];
    let hot = unrest::candidates(w, me);
    let mut places: Vec<RegionId> = vec![];
    for o in hot.iter().filter(|o| o.action == "society.calm") { if let Ok(E::Region(r)) = text(o, "region").parse::<E>() { if !places.contains(&r) { places.push(r); } } }
    for r in places { out.push(protest(w, me, r, &hot.iter().filter(|o| text(o, "region") == E::Region(r).to_string()).collect::<Vec<_>>())); }
    out.extend(epidemic(w, ctx, me, &plague::candidates(w, ctx, me)));
    let flight = refuge::candidates(w, ctx, me);
    out.extend(guests(w, ctx, me, &flight.iter().collect::<Vec<_>>()));
    out
}
