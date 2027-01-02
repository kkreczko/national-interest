use crate::{act, rules::AiRules, start, stat::*, theft, venture::*};
use ni_core::prelude::*;
use EntityRef as E;

pub struct Mood { pub war: bool, pub fear: f64, pub rich: f64, pub calm: f64, pub gdp: f64, pub rank: usize }
pub fn mood(w: &World, d: &GameData, me: CountryId) -> Mood {
    let rule = &crate::stat(d).r.ai;
    let c = w.country(me);
    let war = w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&me) || x.defenders.contains(&me)));
    let fear = w.country_ids().filter(|o| *o != me).map(|o| w.diplomacy.threat(me, o)).fold(0.0, f64::max).clamp(0.0, 1.0);
    let gdp = c.econ.m.gdp / c.econ.m.fx.max(1e-9);
    let head = gdp * 1000.0 / c.population().max(1e-9) / dollars(d, d.start);
    let rich = ((head / rule.rich[0]).max(rule.rich[1]).ln() / rule.rich[2].ln()).clamp(0.0, 1.0);
    let calm = if c.econ.x.funding > 0.0 { ((c.econ.x.funding - rule.calm_funding[0]) / rule.calm_funding[1]).clamp(0.0, 1.0) } else { 1.0 } * (1.0 - rule.calm_debt[0] * (c.econ.m.debt / c.econ.m.gdp.max(1e-9) - rule.calm_debt[1]).clamp(0.0, 1.0));
    Mood { war, fear, rich, calm, gdp, rank: w.progress.ranking.iter().position(|r| r.0 == me).unwrap_or(999) }
}
type Add<'a> = dyn FnMut(&str, Value, Args, &[(&str, f64)]) + 'a;

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = vec![];
    if !w.progress.ready { return out; }
    let d = ctx.data;
    let st = crate::stat(d);
    let rule = &st.r.ai;
    let m = mood(w, d, me);
    let mut add = |action: &str, params: Value, a: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("tech.{action}"), params, key: format!("option.tech.{action}"), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    let turn = (w.date.0 + me.0 as i32).rem_euclid(12);
    if turn == rule.plan_turn[0] || turn == rule.plan_turn[1] { plan(w, d, st, me, &m, &mut add); }
    if turn % rule.program_every == 0 { programs(w, d, st, me, &m, &mut add); }
    if turn % rule.program_every == 0 { doubts(w, d, st, me, &m, &mut add); }
    if turn == rule.project_turn { if m.rank < rule.rank_projects { projects(w, d, st, me, &m, &mut add); } deals(w, d, st, me, &m, &mut add); }
    if turn == rule.rival_turn && m.rank < rule.rank_rivals { rivals(w, st, me, &m, &mut add); }
    drop(add);
    out
}

fn plan(w: &World, d: &GameData, st: &Stat, me: CountryId, m: &Mood, add: &mut Add) {
    let rule = &st.r.ai;
    let c = w.country(me);
    let hungry = d.countries[me.i()].ind("va_agr") > rule.hungry;
    let digital = c.tech.pace.is_empty() || w.progress.frontier.get("computing").copied().unwrap_or(0.0) - c.tech.year("computing") < rule.digital_gap;
    let list: [(&str, f64); 7] = [
        ("military", if m.war { rule.plan_military[0] } else { rule.plan_military[1] * m.fear * m.fear }), ("industry", rule.plan_industry * (1.0 - m.rich)), ("digital", if digital { rule.plan_digital[0] * m.rich } else { rule.plan_digital[1] }), ("balanced", rule.plan_balanced),
        ("health", rule.plan_health[0] * m.rich + if hungry { rule.plan_health[1] * (1.0 - m.rich) } else { 0.0 }), ("green", rule.plan_green * m.rich * f64::from(c.politics.regime.democratic())), ("space", if m.rank < rule.rank_space { rule.plan_space } else { 0.0 }),
    ];
    let goals = &c.ai.goals;
    let taste = |k: &str| match k { "military" => goals.get("security").copied().unwrap_or(rule.goal_none) + rule.taste_power * goals.get("power").copied().unwrap_or(rule.goal_none), "industry" | "digital" => rule.taste_growth + goals.get("growth").copied().unwrap_or(rule.goal_none), _ => rule.taste_rest };
    let Some((s, x)) = list.into_iter().map(|(k, x)| (k, x * taste(k))).max_by(|a, b| a.1.total_cmp(&b.1)) else { return };
    let mut want = start::focus(st, d, c);
    for (f, k) in st.r.act.strategies.get(s).map_or(&[][..], |y| &y.0) { if let Some(v) = want.get_mut(TECH_FIELDS[*f]) { *v *= k; } }
    let sum: f64 = want.values().sum();
    let shift = want.iter().map(|(k, v)| (v / sum - c.tech.focus.get(k).copied().unwrap_or(0.0)).abs()).sum::<f64>() / 2.0;
    if shift > rule.plan_shift { add("strategy", json!({"strategy": s}), args! {"strategy" => format!("#choice.strategy.strategy.{s}"), "because" => match s { "military" if m.war => "war", "military" => "security", "digital" if digital && !c.tech.pace.is_empty() => "near", _ => "growth" }}, &[(if s == "military" { "security" } else { "growth" }, rule.plan_worth[0] * x + rule.plan_worth[1] * shift), ("prestige", rule.plan_worth[2])]); }
}

fn programs(w: &World, d: &GameData, st: &Stat, me: CountryId, m: &Mood, add: &mut Add) {
    let rule = &st.r.ai;
    let c = w.country(me);
    let gdp = c.econ.m.gdp_real.max(1e-9);
    let running = c.tech.ventures.iter().filter(|v| !v.mega).count();
    if m.calm < rule.strained && !m.war {
        if let Some(v) = c.tech.ventures.iter().min_by(|a, b| a.progress.total_cmp(&b.progress)).filter(|v| v.progress < rule.stop_before) { add("stop", json!({"venture": v.what}), args! {"what" => title(&v.what, v.mega)}, &[("stability", rule.stop_worth[0]), ("wealth", rule.stop_worth[1])]); }
        return;
    }
    let burden: f64 = c.tech.ventures.iter().map(|v| v.budget).sum();
    let ceiling = (rule.ceiling[0] + rule.ceiling[1] * m.rich + rule.ceiling[2] * m.fear + if m.war { rule.ceiling[3] } else { 0.0 }) * if m.rank < rule.rank_top { rule.ceiling_top } else { 1.0 };
    let room = ceiling - burden;
    if running >= rule.programs[0] + usize::from(m.rank < rule.rank_high) + rule.programs[1] * usize::from(m.rank < rule.rank_top) || room < rule.room_least { return; }
    let mut list: Vec<(f64, &Break, f64, &str)> = st.breaks.iter().filter_map(|b| {
        if c.tech.has(&b.id) || c.tech.ventures.iter().any(|v| v.what == b.id) || !b.after.iter().all(|a| c.tech.has(a)) { return None; }
        let margin = lead(c, &b.needs);
        let open = !w.progress.firsts.contains_key(&b.id);
        let race = st.race_of(&b.id).is_some();
        if margin < if race && open && m.rank < rule.rank_race { rule.margin_race } else { rule.margin_usual } { return None; }
        let arms = b.effects.iter().any(|e| e.0.starts_with("military.") || e.0.starts_with("defense."));
        if b.kind == "civil" && !(open && m.rank < rule.rank_civil && b.prestige >= rule.civil_fame) { return None; }
        if b.kind == "guarded" && m.rank >= rule.rank_guarded && m.fear < rule.guarded_fear { return None; }
        if b.id == "nuclear_submarine" && c.military.nukes == 0 && m.rank >= rule.rank_submarine { return None; }
        if b.id == "atomic_bomb" && !bomb(w, rule, me, m) { return None; }
        if b.id == "hydrogen_bomb" && c.military.nukes == 0 { return None; }
        let (cost, months) = bill(w, d, me, &b.id, false)?;
        let yearly = cost * hurdle(&st.r.venture, margin) / months.max(st.r.venture.least_months) * 12.0 / gdp;
        let room = held(c, m, room, weapon(&b.id, &b.effects));
        if yearly > rule.slow * room || yearly / rule.slow > rule.share_most { return None; }
        let fame = b.prestige * if open { rule.gain_fame[0] } else { rule.gain_fame[1] } * (rule.gain_rich[0] + rule.gain_rich[1] * m.rich);
        let (need, war) = if arms { (rule.gain_arms[0] + rule.gain_arms[1] * m.fear, if m.war { rule.gain_arms[2] } else { 0.0 }) } else { (0.0, 0.0) };
        let race = if race && open { rule.gain_race } else { 0.0 };
        let gain = fame + need + war + race + if b.id == "atomic_bomb" { rule.gain_bomb } else { 0.0 };
        let why = [("fame", fame), ("security", need), ("war", war), ("race", race)].into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or("fame", |x| x.0);
        Some((gain - rule.gain_cost * yearly, b, yearly, if why == "fame" && open { "first" } else { why }))
    }).collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    for (gain, b, yearly, why) in list.into_iter().take(rule.programs_try) {
        if gain < rule.gain_least { continue; }
        let arms = b.effects.iter().any(|e| e.0.starts_with("military.") || e.0.starts_with("defense.")) || b.id.ends_with("_bomb");
        let v = if arms { [("security", rule.worth_arms[0]), ("power", rule.worth_arms[1]), ("prestige", rule.worth_arms[2])] } else { [("prestige", rule.worth_civil[0]), ("growth", rule.worth_civil[1]), ("power", rule.worth_civil[2])] };
        add("program", json!({"breakthrough": b.id, "budget": st.r.forms.held("program", "budget", yearly * rule.budget_spare)}), args! {"what" => title(&b.id, false), "because" => why}, &v.iter().map(|(k, x)| (*k, x * gain.min(rule.gain_most))).collect::<Vec<_>>());
    }
}
fn bomb(w: &World, rule: &AiRules, me: CountryId, m: &Mood) -> bool {
    if w.country(me).military.nukes > 0 { return true; }
    let powers = w.countries.iter().filter(|c| c.military.nukes > 0).count();
    let shield = w.country_ids().any(|o| o != me && w.country(o).military.nukes > 0 && act::allied(w, me, o));
    if w.date.year() < rule.bomb_era { return m.rank < rule.rank_bomb && (powers == 0 || !shield || m.gdp > rule.bomb_size * w.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx.max(1e-9)).sum::<f64>()); }
    m.fear > rule.bomb_fear && !shield && !w.country(me).politics.regime.democratic()
}

fn use_of(rule: &AiRules, c: &Country, m: &Mood, x: &Mega) -> f64 {
    let all: f64 = x.boost.iter().map(|b| b.1).sum();
    let fit = x.boost.iter().map(|(f, y)| y / all.max(1e-9) * c.tech.focus.get(TECH_FIELDS[*f]).copied().unwrap_or(0.0)).sum::<f64>() * N as f64;
    let taste = rule.taste_spread[0] + rule.taste_spread[1] * fit / (1.0 + fit);
    let arms = if x.effects.iter().any(|e| e.0.starts_with("military.")) { rule.project_arms[0] * m.fear - rule.project_arms[1] } else { 0.0 };
    (rule.project_gain[0] + rule.project_gain[1] * x.prestige + rule.project_gain[2] * x.effects.iter().map(|e| e.1.abs()).sum::<f64>().min(rule.project_gain[3]) + arms) * taste
}
fn held(c: &Country, m: &Mood, room: f64, weapon: bool) -> f64 { if m.war { room } else { room.min(c.econ.x.named.projects[usize::from(weapon)]) } }
fn room_of(rule: &AiRules, c: &Country, m: &Mood) -> f64 { (rule.project_room[0] + rule.project_room[1] * m.rich) * saved(c) }

fn doubts(w: &World, d: &GameData, st: &Stat, me: CountryId, m: &Mood, add: &mut Add) {
    let rule = &st.r.ai;
    let c = w.country(me);
    let gdp = c.econ.m.gdp_real.max(1e-9);
    let burden: f64 = c.tech.ventures.iter().map(|v| v.budget).sum();
    let running: Vec<(&Venture, f64, f64)> = c.tech.ventures.iter().filter(|v| v.mega).filter_map(|v| {
        let x = st.mega(&v.what)?;
        let (_, months) = bill(w, d, me, &x.id, true)?;
        let yearly = v.cost * hurdle(&st.r.venture, lead(c, &x.needs)) / months * 12.0 / gdp;
        Some((v, yearly, use_of(rule, c, m, x) - rule.project_cost * yearly * (1.0 - v.progress)))
    }).collect();
    let least = running.iter().min_by(|a, b| a.2.total_cmp(&b.2)).map(|x| x.0.what.clone());
    let crowded = saved(c) < 1.0 && running.iter().map(|x| x.1).sum::<f64>() > room_of(rule, c, m);
    for (v, yearly, rest) in &running {
        if *rest < rule.project_least || crowded && least.as_ref() == Some(&v.what) { add("stop", json!({"venture": v.what}), args! {"what" => title(&v.what, true)}, &[("stability", rule.stop_worth[0]), ("wealth", rule.stop_worth[1])]); }
        else if *yearly > v.budget && yearly * rule.project_spare + burden - v.budget < room_of(rule, c, m) { add("project", json!({"megaproject": v.what, "budget": yearly * rule.project_spare}), args! {"what" => title(&v.what, true)}, &[("growth", rule.project_worth[0] * rest), ("prestige", rule.project_worth[1] * rest)]); }
    }
}

fn projects(w: &World, d: &GameData, st: &Stat, me: CountryId, m: &Mood, add: &mut Add) {
    let rule = &st.r.ai;
    let c = w.country(me);
    if m.war || m.calm < rule.project_calm || c.tech.ventures.iter().filter(|v| v.mega).count() > usize::from(m.rank < rule.rank_second) { return; }
    let gdp = c.econ.m.gdp_real.max(1e-9);
    let burden: f64 = c.tech.ventures.iter().map(|v| v.budget).sum();
    let best = st.megas.iter().filter_map(|x| {
        if blocked(w, d, me, &x.id, true).is_some() || lead(c, &x.needs) < 0.0 { return None; }
        let (cost, months) = bill(w, d, me, &x.id, true)?;
        let yearly = cost / months * 12.0 / gdp;
        if yearly + burden > room_of(rule, c, m) || yearly > held(c, m, yearly, weapon(&x.id, &x.effects)) { return None; }
        let gain = use_of(rule, c, m, x) - rule.project_cost * yearly;
        Some((gain, x, yearly))
    }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.id.cmp(&a.1.id)));
    if let Some((gain, x, yearly)) = best && gain > rule.project_least { add("project", json!({"megaproject": x.id, "budget": yearly * rule.project_spare}), args! {"what" => title(&x.id, true)}, &[("growth", rule.project_worth[0] * gain), ("prestige", rule.project_worth[1] * gain)]); }
}

fn deals(w: &World, d: &GameData, st: &Stat, me: CountryId, m: &Mood, add: &mut Add) {
    let rule = &st.r.ai;
    let c = w.country(me);
    let gap = |o: CountryId, k: &str| w.country(o).tech.year(k) - c.tech.year(k);
    if m.calm > rule.license_calm && c.tech.licences.iter().filter(|l| l.monthly > 0.0).count() < rule.licences_run + usize::from(c.full()) {
        let mut best: Option<(f64, CountryId, usize)> = None;
        for o in w.country_ids().filter(|o| *o != me && w.diplomacy.score(*o, me) > 0.0) {
            for (f, k) in TECH_FIELDS.iter().enumerate() {
                let g = gap(o, k) * c.tech.focus.get(*k).copied().unwrap_or(rule.license_focus) * if MILITARY.contains(&f) { rule.license_arms + m.fear } else { 1.0 };
                if gap(o, k) > rule.license_gap && best.is_none_or(|b| g > b.0) && !c.tech.licences.iter().any(|l| l.field == *k) && act::agrees_license(w, st, o, me, f) { best = Some((g, o, f)); }
            }
        }
        if let Some((g, o, f)) = best { add("license", json!({"country": w.country(o).iso3, "field": TECH_FIELDS[f], "months": rule.deal_months}), args! {"country" => E::Country(o), "field" => format!("#tech.field.{}", TECH_FIELDS[f])}, &[(if MILITARY.contains(&f) { "security" } else { "growth" }, (rule.license_worth[0] + rule.license_worth[1] * g).min(rule.license_worth[2]))]); }
    }
    if m.rank < rule.rank_friend {
        let friend = w.country_ids().filter(|o| *o != me && act::allied(w, me, *o) && w.diplomacy.score(me, *o) > rule.friend_score).filter_map(|o| {
            let need = w.wars.iter().any(|x| x.until.is_none() && x.defenders.contains(&o));
            let (f, g) = MILITARY.filter(|f| *f != 13).map(|f| (f, -gap(o, TECH_FIELDS[f]))).max_by(|a, b| a.1.total_cmp(&b.1))?;
            (need && g > rule.friend_gap && !w.country(o).tech.licences.iter().any(|l| l.from == me)).then_some((g, o, f))
        }).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, o, f)) = friend { add("share", json!({"country": w.country(o).iso3, "field": TECH_FIELDS[f], "months": rule.deal_months}), args! {"country" => E::Country(o), "field" => format!("#tech.field.{}", TECH_FIELDS[f])}, &[("security", rule.friend_worth[0]), ("ideology", rule.friend_worth[1]), ("power", rule.friend_worth[2])]); }
    }
    for v in c.tech.ventures.iter().filter(|v| v.partners.is_empty() && v.progress < rule.partner_before && v.cost / m.gdp.max(1e-9) > rule.partner_size) {
        let mate = w.country_ids().filter(|o| *o != me && act::agrees_partner(w, d, me, *o, v, rule.partner_share)).max_by(|a, b| w.diplomacy.score(me, *a).total_cmp(&w.diplomacy.score(me, *b)).then(b.cmp(a)));
        if let Some(o) = mate { add("partner", json!({"venture": v.what, "country": w.country(o).iso3, "share": rule.partner_share}), args! {"what" => title(&v.what, v.mega), "country" => E::Country(o)}, &[("wealth", rule.partner_worth[0]), ("prestige", rule.partner_worth[1])]); break; }
    }
}

pub struct Wish { pub from: CountryId, pub field: &'static str, pub goal: &'static str, pub worth: f64 }
pub fn theft_wish(w: &World, d: &GameData, me: CountryId, weigh: impl Fn(CountryId) -> (f64, f64)) -> Option<Wish> {
    let st = crate::stat(d);
    let rule = &st.r.ai;
    let c = w.country(me);
    let budget = theft::usual_cost(w, d, me);
    let taken = |k: &str| c.tech.spying.iter().any(|h| h.field == k) || w.ops.iter().any(|o| o.actor == me && o.kind == "steal_tech" && matches!(o.status, OpStatus::Preparing | OpStatus::Running) && o.params["field"] == k);
    let weighed: std::collections::BTreeMap<CountryId, (f64, f64)> = w.country_ids().filter(|o| *o != me).map(|o| (o, weigh(o))).collect();
    let weighed = &weighed;
    let (_, gain, from, f) = (0..N).filter(|f| !taken(TECH_FIELDS[*f])).flat_map(|f| {
        let name = TECH_FIELDS[f];
        let need = c.tech.focus.get(name).copied().unwrap_or(rule.license_focus);
        let (open, shut): (Vec<CountryId>, Vec<CountryId>) = w.country_ids().filter(|o| *o != me).partition(|o| act::agrees_license(w, st, *o, me, f));
        let had = open.iter().map(|o| w.country(*o).tech.year(name)).fold(c.tech.year(name), f64::max);
        shut.into_iter().filter_map(move |o| {
            let beyond = w.country(o).tech.year(name) - had;
            (beyond > 0.0).then(|| { let gain = theft::expected(w, d, me, o, name, budget).min(beyond); let (worth, price) = weighed[&o]; (rule.license_worth[1] * gain * need * worth - price, gain, o, f) })
        })
    }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.2.cmp(&a.2)).then(b.3.cmp(&a.3)))?;
    Some(Wish { from, field: TECH_FIELDS[f], goal: if MILITARY.contains(&f) { "security" } else { "growth" }, worth: (rule.license_worth[1] * gain).min(rule.license_worth[2]) })
}

fn rivals(w: &World, st: &Stat, me: CountryId, m: &Mood, add: &mut Add) {
    let rule = &st.r.ai;
    let c = w.country(me);
    let leads = |o: CountryId| rule.rival_fields.iter().map(|k| (c.tech.year(k) - w.country(o).tech.year(k)).max(0.0)).sum::<f64>() / rule.rival_fields.len() as f64;
    let level = |o: CountryId| c.tech.controls.iter().find(|k| k.country == o).map_or(0.0, |k| k.level);
    let worst = w.country_ids().filter(|o| *o != me && !act::allied(w, me, *o)).filter_map(|o| {
        let (s, t) = (w.diplomacy.score(me, o), w.diplomacy.threat(me, o));
        let big = w.progress.ranking.iter().position(|r| r.0 == o).unwrap_or(999) < rule.rank_rival;
        let want = if act::at_war(w, me, o) { rule.rival_want[0] } else if s < -rule.rival_score { (rule.rival_want[1] + rule.rival_want[2] * t + (-s - rule.rival_score) / rule.rival_want[3]).min(rule.rival_want[4]) } else { 0.0 };
        (big && leads(o) > rule.rival_lead && want > level(o) + rule.rival_step).then_some((want * (1.0 + t), o, want))
    }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
    if let Some((x, o, want)) = worst { add("control", json!({"country": w.country(o).iso3, "level": (want * rule.rival_round).round() / rule.rival_round}), args! {"country" => E::Country(o)}, &[("security", rule.rival_worth[0] * x), ("power", rule.rival_worth[1] * x), ("wealth", rule.rival_worth[2]), ("growth", rule.rival_worth[3] * m.rich)]); }
    if let Some(k) = c.tech.controls.iter().find(|k| w.diplomacy.score(me, k.country) > rule.ease_score && w.date.months_since(k.since) > rule.ease_months) { add("control", json!({"country": w.country(k.country).iso3, "level": 0.0}), args! {"country" => E::Country(k.country)}, &[("wealth", rule.ease_worth[0]), ("growth", rule.ease_worth[1])]); }
}
