use crate::{money::{self, *}, stat::*};
use ni_core::prelude::*;

pub const ACTIONS: [&str; 11] = ["currency_regime", "intervene", "swap_line", "imf_loan", "set_rate", "pressure_bank", "bond_program", "rate_promise", "redenominate", "deposit_freeze", "reserve_mix"];

pub fn defs() -> Vec<ActionDef> {
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|s| s.to_string()).collect() };
    let act = |id: &str, p: Vec<ParamDef>| action(&format!("economy.{id}"), "monetary", false, p);
    vec![
        act("currency_regime", vec![param("regime", choice(&REGIMES)), optional("anchor", choice(&CODES)), optional("band", num(0.01, 0.3, "share"))]),
        act("intervene", vec![param("side", choice(&["buy", "sell"])), param("amount", num(0.01, 0.6, "share")), optional("months", num(1.0, 12.0, "months")), optional("quiet", ParamKind::Bool)]),
        act("swap_line", vec![param("country", ParamKind::Country), param("amount", num(0.001, 0.05, "gdp"))]),
        act("imf_loan", vec![param("amount", num(0.005, 0.12, "gdp"))]),
        act("set_rate", vec![param("rate", num(-0.005, 1.0, "share")), optional("free", ParamKind::Bool)]),
        act("pressure_bank", vec![param("direction", choice(&["lower", "higher"])), optional("public", ParamKind::Bool)]),
        act("bond_program", vec![param("side", choice(&["buy", "sell"])), param("amount", num(0.002, 0.2, "gdp")), param("months", num(1.0, 24.0, "months"))]),
        act("rate_promise", vec![param("direction", choice(&["lower", "steady", "higher"])), param("months", num(3.0, 24.0, "months"))]),
        act("redenominate", vec![param("zeros", num(1.0, 9.0, "zeros"))]),
        act("deposit_freeze", vec![param("months", num(0.0, 12.0, "months"))]),
        act("reserve_mix", vec![param("asset", choice(&ASSETS)), param("share", num(0.0, 1.0, "share"))]),
    ]
}

fn mean_zone(w: &World, code: &str, f: impl Fn(&Country) -> f64) -> f64 {
    let (mut a, mut b) = (0.0, 0.0);
    for c in w.countries.iter().filter(|c| c.currency.code == code && c.econ.x.cur.regime != FxRegime::Adopted) { let y = c.econ.m.gdp / c.econ.m.fx; a += f(c) * y; b += y; }
    if b > 0.0 { a / b } else { 0.0 }
}
fn deficit(c: &Country) -> f64 { (c.econ.m.spending - c.econ.m.revenue) / c.econ.m.gdp.max(1e-9) }
fn swing(c: &Country) -> f64 {
    let h = &c.econ.x.cur.history;
    let v: Vec<f64> = h.iter().rev().take(12).map(|r| r[0].max(1e-12).ln()).collect();
    if v.len() < 3 { return 0.0; }
    v.iter().copied().fold(f64::MIN, f64::max) - v.iter().copied().fold(f64::MAX, f64::min)
}

pub struct Way { pub to: FxRegime, pub anchor: String, pub months: i32, pub capital: f64, pub hurdles: Vec<&'static str> }

pub fn way(st: &Stat, w: &World, me: CountryId, to: FxRegime, anchor: &str) -> Way {
    let c = w.country(me);
    let cur = &c.econ.x.cur;
    let own = c.currency.code.as_str();
    let leaving = matches!(cur.regime, FxRegime::Union | FxRegime::Adopted) && !matches!(to, FxRegime::Union | FxRegime::Adopted);
    let anchor = if to == FxRegime::Union { "EUR" } else { anchor };
    let mut hurdles = vec![];
    if cur.moving.is_some() { hurdles.push("blocked.regime_moving"); }
    if cur.regime == to && (matches!(to, FxRegime::Float | FxRegime::Union) || cur.anchor == anchor && to != FxRegime::Managed) { hurdles.push("blocked.regime_same"); }
    let tied = matches!(to, FxRegime::Peg | FxRegime::Board | FxRegime::Adopted | FxRegime::Union);
    if tied && (anchor == own && !leaving) { hurdles.push("blocked.anchor_own"); }
    if tied && leader(w, anchor).is_none() { hurdles.push("blocked.anchor_gone"); }
    if matches!(own, "USD") && !leaving && tied { hurdles.push("blocked.reserve_currency"); }
    let cover = coverage(c);
    match to {
        FxRegime::Peg if months_of_imports(c) < 2.0 => hurdles.push("blocked.thin_reserves"),
        FxRegime::Board if cover < 0.7 => hurdles.push("blocked.thin_reserves"),
        FxRegime::Adopted if cover < 0.35 => hurdles.push("blocked.thin_reserves"),
        FxRegime::Union => {
            if !c.in_bloc("EU") { hurdles.push("blocked.not_in_union"); }
            if c.econ.m.inflation > mean_zone(w, "EUR", |c| c.econ.m.inflation) + 0.015 { hurdles.push("blocked.euro_inflation"); }
            if deficit(c) > 0.03 { hurdles.push("blocked.euro_deficit"); }
            if c.econ.m.debt / c.econ.m.gdp.max(1e-9) > 0.6 && c.econ.m.debt / c.econ.m.gdp > c.econ.x.debt_ref - 0.02 { hurdles.push("blocked.euro_debt"); }
            if c.econ.m.bond_yield > mean_zone(w, "EUR", |c| c.econ.m.bond_yield) + 0.025 { hurdles.push("blocked.euro_rates"); }
            if swing(c) > 0.12 { hurdles.push("blocked.euro_currency"); }
        }
        _ => {}
    }
    let (months, capital) = match to { FxRegime::Float => (1, 4.0), FxRegime::Managed => (2, 5.0), FxRegime::Peg => (3, 8.0), FxRegime::Board => (6, 12.0), FxRegime::Adopted => (12, 22.0), FxRegime::Union => (24, 16.0) };
    let _ = st;
    Way { to, anchor: anchor.into(), months: if leaving { 8 } else { months }, capital: capital + if leaving { 26.0 } else { 0.0 }, hurdles }
}

fn say(w: &World, d: &GameData, key: &str) -> String { d.text(&w.settings.lang, key).to_string() }
fn sovereign(w: &World, c: &Country) -> Result<(), &'static str> {
    match c.econ.x.cur.regime {
        FxRegime::Union => Err("blocked.shared_bank"),
        FxRegime::Adopted => Err("blocked.no_own_currency"),
        _ if w.countries.iter().any(|o| o.id != c.id && o.currency.code == c.currency.code && o.econ.x.cur.regime == FxRegime::Union) => Err("blocked.shared_bank"),
        _ => Ok(()),
    }
}

pub fn preview(st: &Stat, d: &GameData, w: &World, cmd: &Command) -> Result<Preview, String> {
    let me = cmd.actor;
    let c = w.country(me);
    let cur = &c.econ.x.cur;
    let y = c.econ.m.gdp.max(1e-9);
    let e = effective_independence(st, c);
    let stop = |k: &str| say(w, d, k);
    let own = || sovereign(w, c).map_err(stop);
    let mut p = Preview::default();
    let name = cmd.action.trim_start_matches("economy.");
    match name {
        "currency_regime" => {
            let to = parse_regime(cmd.str("regime")?).ok_or_else(|| stop("blocked.unknown_regime"))?;
            let anchor = cmd.str("anchor").ok().filter(|s| !s.is_empty()).unwrap_or("USD");
            let v = way(st, w, me, to, anchor);
            if let Some(k) = v.hurdles.first() { return Err(stop(k)); }
            p.cost.capital = v.capital;
            p.effects.insert("months".into(), v.months as f64);
            if fixed(to) { p.effects.insert("cover".into(), coverage(c)); if coverage(c) < 0.8 { p.warnings.push("warn.peg_weak".into()); } p.warnings.push("warn.rate_lost".into()); }
            if matches!(to, FxRegime::Union | FxRegime::Adopted) { p.warnings.push("warn.bank_lost".into()); }
            if matches!(cur.regime, FxRegime::Union | FxRegime::Adopted) && !matches!(to, FxRegime::Union | FxRegime::Adopted) {
                for k in ["warn.currency_exit", "warn.capital_flight", "warn.debt_heavier"] { p.warnings.push(k.into()); }
                p.effects.insert("fx".into(), 0.28);
                for (e, m, k) in touched(st, c, 0.25, 6) { if m > 0.0 { p.winners.push((e, m, k.into())); } else { p.losers.push((e, m, k.into())); } }
            }
        }
        "intervene" => {
            own()?;
            let share = cmd.num("amount")?.clamp(0.0, 0.6);
            let buy = cmd.str("side")? == "buy";
            if buy && usable(c) * c.econ.m.fx < 0.0005 * y { return Err(stop("blocked.no_reserves")); }
            if cur.regime == FxRegime::Board { return Err(stop("blocked.board")); }
            let usd = share * usable(c).max(0.01 * y / c.econ.m.fx);
            p.cost.capital = 1.0 + 7.0 * e * e;
            p.effects.insert("reserves_after".into(), usable(c) + if buy { -usd } else { usd });
            p.effects.insert("fx".into(), if buy { -0.9 } else { 0.9 } * usd * c.econ.m.fx / (y / 12.0) * 0.6);
            if buy && share > 0.3 { p.warnings.push("warn.reserves_gone".into()); }
            if !buy { p.warnings.push("warn.imports_dearer".into()); }
            for (e, m, k) in touched(st, c, if buy { -0.06 } else { 0.06 }, 4) { if m > 0.0 { p.winners.push((e, m, k.into())); } else { p.losers.push((e, m, k.into())); } }
        }
        "swap_line" => {
            own()?;
            let from = cmd.country(d, "country")?;
            let giver = w.country(from);
            if from == me || !CODES.contains(&giver.currency.code.as_str()) || leader(w, &giver.currency.code) != Some(from) { return Err(stop("blocked.swap_partner")); }
            let share = cmd.num("amount")?.clamp(0.0, 0.05);
            let usd = share * y / c.econ.m.fx;
            let need = 25.0 + 60.0 * (usd / (0.02 * giver.econ.m.gdp / giver.econ.m.fx).max(1e-9)).min(1.0) + 40.0 * (0.4 - cur.credibility).max(0.0);
            if cur.swaps.iter().any(|s| s.from == from) { return Err(stop("blocked.swap_open")); }
            if w.diplomacy.score(me, from) < need || usd > 0.35 * usable(giver) { return Err(stop("blocked.swap_refused")); }
            p.cost.capital = 3.0;
            p.effects.insert("reserves_after".into(), usable(c) + usd);
            p.warnings.push("warn.swap_returns".into());
        }
        "imf_loan" => {
            let share = cmd.num("amount")?.clamp(0.0, 0.12);
            if cur.imf.is_some() { return Err(stop("blocked.loan_open")); }
            let trouble = coverage(c) < 0.6 || months_of_imports(c) < 3.0 || c.econ.x.funding < 0.88 || c.econ.x.panic > 0.45 || cur.threat > 0.25;
            if !trouble { return Err(stop("blocked.loan_not_needed")); }
            if leader(w, "USD").is_some_and(|u| u != me && w.diplomacy.score(me, u) < -45.0) { return Err(stop("blocked.loan_veto")); }
            p.cost.capital = 9.0;
            p.effects.insert("reserves_after".into(), c.econ.m.reserves + share * y / c.econ.m.fx * 0.25);
            p.effects.insert("deficit_limit".into(), (deficit(c) - 0.02).max(0.025));
            p.warnings.push("warn.loan_terms".into());
            for g in [0u8, 2, 8] { p.losers.push((EntityRef::Group(me, g), -0.2, "why.foreign_terms".into())); }
        }
        "set_rate" => {
            own()?;
            if fixed(cur.regime) { return Err(stop("blocked.rate_follows")); }
            if e > 0.45 { return Err(stop("blocked.bank_independent")); }
            let rate = cmd.num("rate")?.clamp(-0.005, 1.0);
            p.cost.capital = if cmd.flag("free") { 1.0 } else { 3.0 + 20.0 * e };
            p.effects.insert("policy_rate".into(), if cmd.flag("free") { cur.next } else { rate });
            if !cmd.flag("free") && rate < c.econ.x.expected - 0.02 { p.warnings.push("warn.inflation".into()); p.warnings.push("warn.currency_falls".into()); }
            if !cmd.flag("free") && rate > c.econ.m.policy_rate + 0.03 { p.warnings.push("warn.dear_credit".into()); }
        }
        "pressure_bank" => {
            own()?;
            if cur.forced.is_some() { return Err(stop("blocked.bank_obeys")); }
            let public = cmd.flag("public");
            p.cost.capital = if public { 5.0 } else { 3.0 };
            let k = push_size(cur, public) * if cmd.str("direction")? == "lower" { -0.03 } else { 0.03 };
            p.effects.insert("policy_rate_change".into(), k);
            p.warnings.push(if public { "warn.markets_watch" } else { "warn.may_leak" }.into());
            if let Some(g) = cur.governor { p.losers.push((EntityRef::Person(g), -0.35, "why.pressure".into())); }
        }
        "bond_program" => {
            own()?;
            let v = cmd.num("amount")?.clamp(0.0, 0.2);
            let buy = cmd.str("side")? == "buy";
            if !buy && c.econ.x.bonds.central < 0.002 * y { return Err(stop("blocked.no_bonds")); }
            let clash = if buy { cur.hawk.max(0.0) } else { (-cur.hawk).max(0.0) };
            if e > 0.55 && clash > 0.35 && c.econ.m.inflation > c.policies[st.p.inflation_target] + 0.01 { return Err(stop("blocked.governor_refuses")); }
            p.cost.capital = 2.0 + 8.0 * e * (0.5 + clash);
            let months = cmd.num("months")?.clamp(1.0, 24.0);
            p.effects.insert("bond_yield".into(), (if buy { -0.045 } else { 0.045 } * v * months / 12.0).clamp(-0.02, 0.03));
            if buy && c.econ.m.inflation > 0.03 { p.warnings.push("warn.inflation".into()); }
            let s = if buy { 1.0 } else { -1.0 };
            p.winners.push((EntityRef::Group(me, if buy { 6 } else { 8 }), 0.2, if buy { "why.dearer_assets" } else { "why.savers" }.into()));
            if buy { p.effects.insert("money".into(), s * v * y * months / 12.0); }
        }
        "rate_promise" => {
            own()?;
            if fixed(cur.regime) { return Err(stop("blocked.rate_follows")); }
            cmd.str("direction")?;
            p.cost.capital = 1.0 + 3.0 * e;
            p.effects.insert("credibility".into(), cur.credibility);
            p.effects.insert("bond_yield".into(), promise(cmd) * 0.4 * cur.credibility);
            p.warnings.push("warn.promise_binds".into());
        }
        "redenominate" => {
            own()?;
            let zeros = cmd.num("zeros")?.round().clamp(1.0, 9.0);
            if w.countries.iter().any(|o| o.id != me && o.currency.code == c.currency.code) { return Err(stop("blocked.shared_currency")); }
            let level = c.currency.per_usd * c.econ.m.fx;
            if level < 0.5 * 10f64.powf(zeros) { return Err(stop("blocked.too_many_zeros")); }
            p.cost = Cost { capital: 5.0, money: 0.0003 * y, covert: 0.0 };
            p.effects.insert("per_usd_after".into(), level / 10f64.powf(zeros));
            if c.econ.m.inflation > 0.3 { p.warnings.push("warn.zeros_return".into()); }
        }
        "deposit_freeze" => {
            let months = cmd.num("months")?.round();
            if months < 1.0 { if cur.freeze <= 0 { return Err(stop("blocked.not_frozen")); } p.cost.capital = 2.0; return Ok(p); }
            p.cost.capital = 14.0;
            for (g, m) in [(3u8, -0.6), (6, -0.5), (8, -0.6), (0, -0.4), (4, -0.7)] { p.losers.push((EntityRef::Group(me, g), m, "why.frozen_savings".into())); }
            p.warnings.push("warn.deposit_freeze".into());
        }
        "reserve_mix" => {
            let k = ASSETS.iter().position(|a| *a == cmd.str("asset").unwrap_or("")).ok_or_else(|| stop("blocked.unknown_asset"))?;
            if cur.blocked[k] { return Err(stop("blocked.asset_sanctioned")); }
            if usable(c) <= 0.0 { return Err(stop("blocked.no_reserves")); }
            let s = cmd.num("share")?.clamp(0.0, 1.0);
            p.cost.capital = 1.0 + 2.0 * e;
            p.effects.insert("share_before".into(), cur.assets[k] / c.econ.m.reserves.max(1e-9));
            p.effects.insert("share_after".into(), s);
            if k == 4 && s > 0.05 { p.warnings.push("warn.volatile".into()); }
        }
        a => return Err(format!("nieznana akcja {a}")),
    }
    Ok(p)
}

fn push_size(cur: &Monetary, public: bool) -> f64 { (0.3 + 0.7 * cur.loyal) * if public { 0.8 } else { 0.5 } }
fn promise(cmd: &Command) -> f64 { match cmd.str("direction") { Ok("lower") => -0.01, Ok("higher") => 0.01, _ => 0.0 } }

pub fn apply(st: &Stat, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let d = ctx.data;
    let plan = preview(st, d, w, cmd)?;
    let me = cmd.actor;
    let home = EntityRef::Country(me);
    let date = w.date;
    let y = w.country(me).econ.m.gdp.max(1e-9);
    let fx = w.country(me).econ.m.fx.max(1e-12);
    let done = |cause: CauseId, key: &str, args: Args| Ok(Outcome { cause: Some(cause), key: format!("result.{key}"), args, ..Default::default() });
    let name = cmd.action.trim_start_matches("economy.");
    match name {
        "currency_regime" => {
            let to = parse_regime(cmd.str("regime")?).unwrap_or_default();
            let v = way(st, w, me, to, cmd.str("anchor").ok().filter(|s| !s.is_empty()).unwrap_or("USD"));
            let band = cmd.num("band").ok().filter(|b| *b > 0.0).unwrap_or(0.1).clamp(0.01, 0.3);
            let ready = date.plus(v.months);
            let a = args! {"country" => home, "regime" => format!("#regime.{}", regime_id(to)), "currency" => v.anchor.clone(), "months" => v.months};
            let cause = w.cause(Some(me), "cause.regime_change", a.clone(), false);
            let c = w.country_mut(me);
            let leaving = matches!(c.econ.x.cur.regime, FxRegime::Union | FxRegime::Adopted) && !matches!(to, FxRegime::Union | FxRegime::Adopted);
            c.econ.x.cur.moving = Some(Move { to, anchor: v.anchor, band: if to == FxRegime::Managed { band } else if to == FxRegime::Peg { 0.01 } else { 0.0 }, ready, cause });
            if leaving { c.econ.x.panic = (c.econ.x.panic + 0.2).min(1.0); c.econ.x.cur.foreign_flow -= 0.02 * y / fx; }
            w.emit(Event::new("regime_plan", if leaving { 64.0 } else { 34.0 }).country(me).cause(cause).args(a.clone()));
            done(cause, "currency_regime", a)
        }
        "intervene" => {
            let buy = cmd.str("side")? == "buy";
            let months = cmd.num("months").unwrap_or(1.0).round().clamp(1.0, 12.0) as i32;
            let quiet = cmd.flag("quiet");
            let c = w.country_mut(me);
            let usd = cmd.num("amount")?.clamp(0.0, 0.6) * usable(c).max(0.01 * y / fx);
            c.econ.x.cur.intervene = if buy { usd } else { -usd } / months as f64;
            c.econ.x.cur.intervene_left = months;
            c.econ.x.cur.quiet = quiet;
            let a = args! {"country" => home, "amount_usd" => usd.round() as i64, "side" => format!("#intervention.{}", if buy { "buy" } else { "sell" })};
            let cause = w.cause(Some(me), if buy { "cause.intervention_buy" } else { "cause.intervention_sell" }, a.clone(), quiet);
            w.country_mut(me).econ.x.cur.cause = Some(cause);
            w.country_mut(me).econ.x.cur.since = Some(date);
            let e = Event::new("intervention", 30.0).country(me).cause(cause).args(a.clone());
            w.emit(if quiet { e.secret(vec![me]) } else { e });
            done(cause, "intervene", a)
        }
        "swap_line" => {
            let from = cmd.country(d, "country")?;
            let usd = cmd.num("amount")?.clamp(0.0, 0.05) * y / fx;
            let a = args! {"country" => home, "partner" => EntityRef::Country(from), "amount_usd" => usd.round() as i64};
            let cause = w.cause(Some(me), "cause.swap_line", a.clone(), false);
            change_reserves(w.country_mut(from), -usd);
            let c = w.country_mut(me);
            change_reserves(c, usd);
            c.econ.x.cur.swaps.push(Swap { from, usd, until: date.plus(12) });
            c.econ.x.cur.credibility = (c.econ.x.cur.credibility + 0.04).min(0.97);
            w.diplomacy.rel_mut(me, from).score += 3.0;
            w.emit(Event::new("swap_line", 32.0).country(me).country(from).cause(cause).args(a.clone()));
            done(cause, "swap_line", a)
        }
        "imf_loan" => {
            let total = cmd.num("amount")?.clamp(0.0, 0.12) * y / fx;
            let a = args! {"country" => home, "amount_usd" => total.round() as i64};
            let cause = w.cause(Some(me), "cause.imf_loan", a.clone(), false);
            let c = w.country_mut(me);
            let first = total * 0.25;
            change_reserves(c, first);
            let limit = (deficit(c) - 0.02).max(0.025);
            c.econ.x.cur.imf = Some(Rescue { total, drawn: first, owed: first, since: date, deficit: limit, ok: true });
            c.econ.x.panic *= 0.7;
            for g in [0u8, 2, 8] { w.impact(EntityRef::Group(me, g), -0.2, 0.0, cause); }
            w.emit(Event::new("imf_loan", 52.0).country(me).cause(cause).args(a.clone()));
            done(cause, "imf_loan", a)
        }
        "set_rate" => {
            let free = cmd.flag("free");
            let rate = cmd.num("rate")?.clamp(-0.005, 1.0);
            let a = args! {"country" => home, "rate" => (rate * 1000.0).round() / 10.0};
            let cause = w.cause(Some(me), if free { "cause.rate_free" } else { "cause.rate_order" }, a.clone(), false);
            let gap = w.country(me).econ.x.expected - rate;
            let c = &mut w.country_mut(me).econ.x.cur;
            c.forced = if free { None } else { Some(rate) };
            c.forced_left = 12;
            c.cause = Some(cause);
            c.since = Some(date);
            if free { c.credibility += 0.03; } else { c.credibility *= 0.93; c.jolt += (0.5 * gap).clamp(0.0, 0.05); }
            if !free { w.emit(Event::new("rate_order", 36.0).country(me).cause(cause).args(a.clone())); }
            done(cause, if free { "rate_free" } else { "set_rate" }, a)
        }
        "pressure_bank" => {
            let public = cmd.flag("public");
            let lower = cmd.str("direction")? == "lower";
            let a = args! {"country" => home, "direction" => format!("#rate.{}", if lower { "lower" } else { "higher" })};
            let cause = w.cause(Some(me), "cause.bank_pressure", a.clone(), !public);
            let leak = !public && ctx.rng("economy.pressure", me.0 as u64).chance(0.35 * (1.0 - w.country(me).econ.x.cur.loyal));
            let c = &mut w.country_mut(me).econ.x.cur;
            c.lean = (c.lean + push_size(c, public) * if lower { 1.0 } else { -1.0 }).clamp(-1.5, 1.5);
            if public || leak { c.credibility *= 0.94; c.jolt += if lower { 0.025 } else { 0.0 }; }
            c.cause = Some(cause);
            c.since = Some(date);
            let boss = c.governor;
            if let Some(g) = boss { w.impact(EntityRef::Person(g), -0.35, 0.0, cause); }
            if public || leak { let mut e = Event::new(if public { "bank_pressure" } else { "bank_pressure_leak" }, if public { 36.0 } else { 42.0 }).country(me).cause(cause).args(a.clone()); if let Some(g) = boss { e = e.entity(EntityRef::Person(g)); } w.emit(e); }
            done(cause, "pressure_bank", a)
        }
        "bond_program" => {
            let buy = cmd.str("side")? == "buy";
            let months = cmd.num("months")?.round().clamp(1.0, 24.0) as i32;
            let v = cmd.num("amount")?.clamp(0.0, 0.2);
            let a = args! {"country" => home, "amount" => (v * y * months as f64 / 12.0).round(), "months" => months};
            let cause = w.cause(Some(me), if buy { "cause.bond_buying" } else { "cause.bond_selling" }, a.clone(), false);
            let c = &mut w.country_mut(me).econ.x.cur;
            c.qe = if buy { v } else { -v };
            c.qe_left = months;
            w.emit(Event::new(if buy { "bond_buying" } else { "bond_selling" }, 34.0).country(me).cause(cause).args(a.clone()));
            done(cause, if buy { "bond_buying" } else { "bond_selling" }, a)
        }
        "rate_promise" => {
            let months = cmd.num("months")?.round().clamp(3.0, 24.0) as i32;
            let k = promise(cmd);
            let a = args! {"country" => home, "direction" => format!("#rate.{}", if k < 0.0 { "lower" } else if k > 0.0 { "higher" } else { "steady" }), "months" => months};
            let cause = w.cause(Some(me), "cause.rate_promise", a.clone(), false);
            let e = &mut w.country_mut(me).econ;
            let trust = e.x.cur.credibility;
            e.x.cur.guide = k;
            e.x.cur.guide_from = e.m.policy_rate;
            e.x.cur.guide_until = Some(date.plus(months));
            e.m.bond_yield = (e.m.bond_yield + 0.4 * k * trust).max(0.0);
            e.m.loan_rate = (e.m.loan_rate + 0.25 * k * trust).max(0.0);
            e.x.expected -= 0.25 * k * trust;
            w.emit(Event::new("rate_promise", 28.0).country(me).cause(cause).args(a.clone()));
            done(cause, "rate_promise", a)
        }
        "redenominate" => {
            let zeros = cmd.num("zeros")?.round().clamp(1.0, 9.0) as i32;
            let c = w.country_mut(me);
            let (gov, small) = (c.econ.gov, c.regions.first().and_then(|r| r.econ.small_acc));
            if let Some(a) = small { c.econ.ledger.pay(gov, a, plan.cost.money, Flow::Fee); }
            let calm = c.econ.m.inflation < 0.3;
            c.econ.x.cur.credibility = (c.econ.x.cur.credibility + if calm { 0.04 } else { -0.03 }).clamp(0.03, 0.97);
            let a = args! {"country" => home, "zeros" => zeros};
            let cause = w.cause(Some(me), "cause.redenomination", a.clone(), false);
            money::redenominate(w, me, zeros, Some(cause));
            done(cause, "redenominate", a)
        }
        "deposit_freeze" => {
            let months = cmd.num("months")?.round().clamp(0.0, 12.0) as i32;
            let a = args! {"country" => home, "months" => months};
            let cause = w.cause(Some(me), if months > 0 { "cause.deposit_freeze" } else { "cause.deposits_free" }, a.clone(), false);
            let x = &mut w.country_mut(me).econ.x;
            x.cur.freeze = months;
            if months > 0 {
                x.panic *= 0.35;
                x.trust_bank *= 0.6;
                x.cur.credibility *= 0.85;
                for (g, m) in [(3u8, -0.6), (6, -0.5), (8, -0.6), (0, -0.4), (4, -0.7)] { w.impact(EntityRef::Group(me, g), m, 0.0, cause); }
                w.emit(Event::new("deposit_freeze", 66.0).country(me).cause(cause).args(a.clone()));
            }
            done(cause, if months > 0 { "deposit_freeze" } else { "deposits_free" }, a)
        }
        _ => {
            let asset = cmd.str("asset")?.to_string();
            let k = ASSETS.iter().position(|a| *a == asset).unwrap_or(0);
            let s = cmd.num("share")?.clamp(0.0, 1.0);
            let a = args! {"country" => home, "asset" => format!("#asset.{asset}"), "share" => (s * 100.0).round() as i64};
            let cause = w.cause(Some(me), "cause.reserve_mix", a.clone(), false);
            let cur = &mut w.country_mut(me).econ.x.cur;
            let stop = cur.blocked;
            let free: f64 = (0..5).filter(|i| !stop[*i]).map(|i| cur.assets[i]).sum();
            let to = (s * free).min(free);
            let rest = free - cur.assets[k];
            let left = free - to;
            for i in 0..5 { if i != k && !stop[i] { cur.assets[i] = if rest > 1e-9 { cur.assets[i] / rest * left } else { 0.0 }; } }
            cur.assets[k] = to;
            if rest <= 1e-9 && left > 0.0 { let o = (0..5).find(|i| *i != k && !stop[*i]).unwrap_or(k); if o == k { cur.assets[k] = free; } else { cur.assets[o] = left; } }
            done(cause, "reserve_mix", a)
        }
    }
}

pub fn candidates(st: &Stat, w: &World, me: CountryId) -> Vec<Candidate> {
    let c = w.country(me);
    let (x, m, cur) = (&c.econ.x, &c.econ.m, &c.econ.x.cur);
    let y = m.gdp.max(1e-9);
    let mut out: Vec<Candidate> = vec![];
    if x.pd.is_empty() { return out; }
    let mut add = |action: &str, params: Value, key: &str, args: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("economy.{action}"), params, key: format!("option.{key}"), args, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    let own = sovereign(w, c).is_ok();
    let e = effective_independence(st, c);
    let target = crate::money::aim(st, c);
    let stress = cur.threat.max((0.6 - cur.cover).max(0.0) * f64::from(u8::from(cur.gap > 0.03)));
    let falling = cur.history.len() > 6 && (m.fx / cur.history[cur.history.len() - 7][0].max(1e-12)).ln() > 0.12 + 0.5 * (crate::state::yearly(x.expected) - 0.03).max(0.0);
    if own && cur.intervene_left == 0 && cur.regime != FxRegime::Board && (stress > 0.15 || falling) && months_of_imports(c) > 3.0 { add("intervene", json!({"side": "buy", "amount": 0.12, "months": 3, "quiet": e < 0.4}), "intervene_buy", args! {}, &[("stability", 0.25 + 0.6 * stress), ("prestige", 0.15), ("growth", -0.05)]); }
    if fixed(cur.regime) && cur.moving.is_none() && cur.threat > 0.3 && cur.cover < 0.5 { add("currency_regime", json!({"regime": "float"}), "let_go", args! {}, &[("growth", 0.35 + 0.3 * cur.threat), ("stability", -0.1), ("prestige", -0.25)]); }
    if own && (stress > 0.25 || falling && cur.cover < 0.6) {
        let share = 0.02;
        let friend = CODES.iter().filter_map(|k| leader(w, k)).filter(|k| *k != me && !cur.swaps.iter().any(|s| s.from == *k)).filter(|k| { let g = w.country(*k); let usd = share * y / m.fx; w.diplomacy.score(me, *k) >= 25.0 + 60.0 * (usd / (0.02 * g.econ.m.gdp / g.econ.m.fx).max(1e-9)).min(1.0) + 40.0 * (0.4 - cur.credibility).max(0.0) && usd <= 0.35 * usable(g) }).max_by(|a, b| w.diplomacy.score(me, *a).total_cmp(&w.diplomacy.score(me, *b)).then(b.cmp(a)));
        if let Some(k) = friend { add("swap_line", json!({"country": w.country(k).iso3, "amount": share}), "swap_line", args! {"partner" => EntityRef::Country(k)}, &[("stability", 0.45), ("security", 0.1)]); }
    }
    if cur.imf.is_none() && (months_of_imports(c) < 1.8 && cur.gap > 0.03 || x.funding < 0.7 || cur.threat > 0.5) { add("imf_loan", json!({"amount": 0.05}), "imf_loan", args! {}, &[("stability", 0.5), ("survival", 0.3), ("prestige", -0.2), ("ideology", -0.1)]); }
    let slump = m.unemployment - x.u_natural;
    if own && !fixed(cur.regime) && cur.forced.is_none() {
        if e > 0.45 && slump > 0.015 && m.policy_rate > 0.01 && cur.lean < 0.3 { add("pressure_bank", json!({"direction": "lower", "public": false}), "press_lower", args! {}, &[("growth", 0.12 + 2.0 * slump), ("survival", 0.15), ("stability", -0.05)]); }
        if e <= 0.45 && slump > 0.02 && m.inflation < target + 0.05 && m.policy_rate > 0.02 { let to = ((m.policy_rate - 0.015).max(0.0) * 1000.0).round() / 1000.0; add("set_rate", json!({"rate": to}), "cut_rate", args! {"rate" => (to * 1000.0).round() / 10.0}, &[("growth", 0.2 + 2.0 * slump), ("survival", 0.15), ("stability", -0.1)]); }
    }
    if cur.forced.is_some_and(|r| m.inflation > target + 0.06 && r < m.inflation) { add("set_rate", json!({"rate": 0.0, "free": true}), "free_rate", args! {}, &[("stability", 0.45), ("growth", 0.05)]); }
    if x.panic > 0.75 && cur.freeze <= 0 { add("deposit_freeze", json!({"months": 3}), "deposit_freeze", args! {}, &[("survival", 0.4), ("stability", 0.35), ("ideology", -0.2)]); }
    let level = c.currency.per_usd * m.fx;
    if own && m.inflation < 0.15 && level > 20000.0 && m.cpi > 20.0 { let zeros = level.log10().floor() - 1.0; add("redenominate", json!({"zeros": zeros}), "redenominate", args! {}, &[("prestige", 0.3), ("stability", 0.1)]); }
    let sanctioned = cur.blocked.iter().any(|b| *b) || leader(w, "USD").is_some_and(|u| u != me && w.diplomacy.score(me, u) < -40.0);
    if sanctioned && !cur.blocked[3] && usable(c) > 0.0 && cur.assets[0] + cur.assets[1] > 0.25 * m.reserves { add("reserve_mix", json!({"asset": "gold", "share": 0.6}), "gold_reserves", args! {}, &[("security", 0.45), ("prestige", 0.05)]); }
    if cur.regime == FxRegime::Float && own && cur.moving.is_none() && c.in_bloc("EU") && way(st, w, me, FxRegime::Union, "EUR").hurdles.is_empty() { add("currency_regime", json!({"regime": "union", "anchor": "EUR"}), "join_euro", args! {}, &[("growth", 0.12), ("stability", 0.15), ("ideology", if c.politics.leader().i() < w.people.len() { -0.25 * w.person(c.politics.leader()).views[3] } else { 0.0 })]); }
    out
}
