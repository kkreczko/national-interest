use crate::{rules::{self, Rules}, belief, month::note};
use ni_core::{model::market::*, prelude::*};
use ni_economy::{shares, stat::Stat};

pub const ACTIONS: [&str; 7] = ["close", "short_ban", "support", "golden_share", "float", "order", "cancel"];

pub fn defs() -> Vec<ActionDef> {
    let num = ParamKind::number;
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|s| s.to_string()).collect() };
    let firm = || ParamKind::Entity { kinds: vec!["firm".into()] };
    vec![
        action("market.close", "finance", false, vec![param("months", num("months"))]),
        action("market.short_ban", "finance", false, vec![param("months", num("months"))]),
        action("market.support", "finance", false, vec![param("side", choice(&["buy", "sell"])), param("amount", num("gdp")), param("months", num("months")), optional("by", choice(&["treasury", "bank"]))]),
        action("market.golden_share", "finance", false, vec![param("firm", firm()), param("on", ParamKind::Bool)]),
        action("market.float", "finance", false, vec![param("firm", firm()), param("share", num("share")), optional("months", num("months"))]),
        action("market.order", "finance", false, vec![param("firm", firm()), param("side", choice(&["buy", "sell"])), param("share", num("share")), optional("limit", num("")), optional("weeks", num("weeks"))]),
        action("market.cancel", "finance", false, vec![param("order", ParamKind::index(""))]),
    ]
}

fn ours(w: &World, me: CountryId, by: Source, who: Option<EntityRef>) -> bool {
    who == Some(EntityRef::Country(me)) || by == Source::Player && who == Some(EntityRef::Person(w.country(me).politics.leader()))
}

pub fn rules(c: &Country) -> Value {
    let m = &c.market;
    json!({"shorts": !m.code.shorts && m.short_ban <= 0, "short_ban": m.short_ban, "insiders": m.code.insiders, "levy": m.code.levy, "gains": m.code.gains, "foreign": m.code.foreign, "closed": m.closed, "support": {"monthly": m.aid.monthly, "left": m.aid.left, "bank": m.aid.bank}, "bought": m.bought,
        "sales": m.sales.iter().map(|s| json!({"firm": EntityRef::Firm(c.firms[s.firm as usize].id), "name": c.firms[s.firm as usize].name, "left": s.left, "got": s.got})).collect::<Vec<_>>()})
}

pub fn law(rule: &Rules, st: &Stat, c: &mut Country) {
    let mut r = Code { gains: c.policies[st.p.capital_gains_tax], foreign: c.policies[st.p.foreign_ownership], ..Default::default() };
    r.insiders = ni_economy::laws::grip(st, c, rule.act.insiders[0], rule.act.insiders[1]);
    for m in &c.measures {
        match &m.op {
            LawOp::Ban { subject, on: true, .. } if subject == "short_selling" => r.shorts = true,
            LawOp::Ban { subject, on, enforcement, penalty, .. } if subject == "insider_trading" => r.insiders = if *on { ni_economy::laws::grip(st, c, *enforcement, penalty.weight()) } else { 0.0 },
            LawOp::Levy { base, rate, .. } if base == "transactions" => r.levy = r.levy.max(*rate),
            _ => {}
        }
    }
    c.market.code = r;
}

fn say(w: &World, d: &GameData, key: &str) -> String { d.text(&w.settings.lang, key).to_string() }
fn state_share(c: &Country, f: &Firm) -> f64 { f.owners.iter().filter(|o| o.0 == EntityRef::Country(c.id)).map(|o| o.1).sum::<f64>().min(1.0) }
fn target(w: &World, cmd: &Command) -> Result<FirmId, String> {
    let EntityRef::Firm(f) = cmd.entity("firm")? else { return Err("this is not a company".into()) };
    let x = w.countries.get(f.country().i()).and_then(|c| c.firms.get(f.idx())).ok_or("unknown company")?;
    if x.bankrupt { return Err("this company is bankrupt".into()); }
    if f.country() != cmd.actor { return Err("this company is not on our exchange".into()); }
    Ok(f)
}

pub fn preview(st: &Stat, d: &GameData, w: &World, cmd: &Command) -> Result<Preview, String> {
    let rule = rules::rules(d);
    let me = cmd.actor;
    let c = w.country(me);
    let m = &c.market;
    let y = c.econ.m.gdp.max(1e-9);
    let mut p = Preview::default();
    let name = cmd.action.trim_start_matches("market.");
    if m.list.is_empty() && name != "float" { return Err("this country has no stock exchange".into()); }
    let group = |k: u8| EntityRef::Group(me, k);
    match name {
        "close" => {
            let months = cmd.num("months")?.round();
            if months < 1.0 { if m.closed <= 0 { return Err("the exchange is open".into()); } p.cost.capital = rule.act.price_reopen; return Ok(p); }
            p.cost.capital = rule.act.price_close;
            p.warnings.push("warn.market.closed".into());
            p.effects.insert("foreign_capital".into(), -m.list.iter().map(|l| l.foreign() * l.last).sum::<f64>() * rule.act.close_flight / y);
            for (k, v) in [(6u8, rule.act.close_feel[0]), (3, rule.act.close_feel[1]), (8, rule.act.close_feel[2])] { p.losers.push((group(k), v, "why.market.locked".into())); }
        }
        "short_ban" => {
            let months = cmd.num("months")?.round();
            if months < 1.0 && m.short_ban <= 0 { return Err("short selling is not banned by decree".into()); }
            p.cost.capital = if months < 1.0 { rule.act.price_ban[0] } else { rule.act.price_ban[1] };
            if months >= 1.0 { p.warnings.push("warn.market.short_ban".into()); }
        }
        "support" => {
            let bank = cmd.str("by").is_ok_and(|b| b == "bank");
            let buy = cmd.str("side")? == "buy";
            let v = rule.forms.held("support", "amount", cmd.num("amount")?) * y;
            let e = ni_economy::money::effective_independence(st, c);
            let held = m.list.iter().map(|l| l.own[Holder::Sovereign.i()] * l.last).sum::<f64>();
            if !buy && held < 1e-6 * y { return Err("the state holds no portfolio of shares".into()); }
            if bank && matches!(c.econ.x.cur.regime, FxRegime::Union | FxRegime::Adopted) { return Err(say(w, d, "blocked.shared_bank")); }
            if bank && buy && e > rule.act.bank_refuses[0] && m.index > rule.act.bank_refuses[1] * m.peak { return Err("the central bank sees no emergency that would justify buying shares".into()); }
            p.cost.capital = if bank { rule.act.price_support[0] + rule.act.price_support[1] * e } else { rule.act.price_support[0] };
            if !bank && buy { p.cost.money = v; }
            let k = if buy { 1.0 } else { -1.0 };
            p.effects.insert("stock_index".into(), k * rule.act.support_shown * v / m.cap.max(1e-9));
            p.effects.insert("held_after".into(), (held + k * v).max(0.0));
            for (g, x) in [(6u8, rule.act.support_feel[0]), (3, rule.act.support_feel[1]), (0, rule.act.support_feel[2])] { let x = x * k; if x > 0.0 { p.winners.push((group(g), x, "why.market.support".into())); } else { p.losers.push((group(g), x, "why.market.support".into())); } }
            if bank && buy && c.econ.m.inflation > rule.act.support_inflation { p.warnings.push("warn.inflation".into()); }
        }
        "golden_share" => {
            let f = target(w, cmd)?;
            let l = m.of(f.idx()).ok_or("this company is not listed")?;
            if l.golden == cmd.flag("on") { return Err(if l.golden { "the state already holds a golden share in this company" } else { "the state holds no golden share in this company" }.into()); }
            p.cost.capital = rule.act.price_golden;
            if cmd.flag("on") { p.losers.push((EntityRef::Firm(f), rule.act.golden_feel[0], "why.market.golden".into())); p.warnings.push("warn.market.golden".into()); } else { p.winners.push((EntityRef::Firm(f), rule.act.golden_feel[1], "why.market.golden".into())); }
        }
        "float" => {
            let f = target(w, cmd)?;
            if m.city[0].is_empty() { return Err("this country has no stock exchange".into()); }
            let x = &c.firms[f.idx()];
            let had = state_share(c, x);
            if had < rule.act.float_least { return Err("the state holds no shares of this company".into()); }
            if d.industries[x.industry.i()].sector == "public" { return Err("public services cannot be sold on the exchange".into()); }
            if m.sales.iter().any(|s| s.firm as usize == f.idx()) { return Err("shares of this company are already being sold".into()); }
            let q = cmd.num("share")?.min(had);
            p.cost.capital = rule.act.price_float[0] + rule.act.price_float[1] * if had > 0.5 && had - q < 0.5 { 1.0 } else { rule.act.price_float[2] };
            let v = m.of(f.idx()).map_or_else(|| guess(rule, st, c, x), |l| l.last);
            p.effects.insert("income".into(), q * v * rule.act.float_income);
            p.winners.push((group(6), rule.act.float_feel[0], "why.market.float".into()));
            p.losers.push((group(5), rule.act.float_feel[1], "why.market.float".into()));
            if c.market.index < rule.act.low * c.market.peak { p.warnings.push("warn.market.cheap".into()); }
        }
        "order" => {
            let f = target(w, cmd)?;
            let l = m.of(f.idx()).ok_or("this company is not listed")?;
            let q = cmd.num("share")?;
            if q <= 0.0 { return Err("choose how many shares".into()); }
            let buy = cmd.str("side")? == "buy";
            let had = state_share(c, &c.firms[f.idx()]);
            if !buy && had <= 0.0 { return Err("the state holds no shares of this company".into()); }
            if buy && q > l.lines() { return Err("there are not that many shares in free circulation".into()); }
            let q = if buy { q } else { q.min(had) };
            p.cost.capital = rule.act.price_order;
            if buy { p.cost.money = q * l.last; }
            p.effects.insert("price".into(), if buy { 1.0 } else { -1.0 } * (q / l.depth.max(1e-6) / cmd.opt_num("weeks", rule.act.order_weeks).max(1.0)).min(rule.exchange.band));
            p.effects.insert("share_after".into(), if buy { had + q } else { had - q });
        }
        "cancel" => { let id = cmd.num("order")? as u32; if !m.list.iter().flat_map(|l| &l.orders).any(|o| o.id == id && ours(w, me, cmd.source, o.who)) { return Err("there is no such order".into()); } }
        a => return Err(format!("unknown action {a}")),
    }
    Ok(p)
}

fn guess(rule: &Rules, _st: &Stat, c: &Country, f: &Firm) -> f64 { (rule.act.guess[0] * f.profit_y.max(0.0) / belief::normal_yield(rule, c) * belief::shift(rule, c).exp()).max(rule.act.guess[1] * f.revenue_y) }

pub fn apply(st: &Stat, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let rule = rules::rules(ctx.data);
    preview(st, ctx.data, w, cmd)?;
    let me = cmd.actor;
    let home = EntityRef::Country(me);
    let date = w.date;
    let y = w.country(me).econ.m.gdp.max(1e-9);
    let name = cmd.action.trim_start_matches("market.");
    let done = |cause: CauseId, key: &str, args: Args| Ok(Outcome { cause: Some(cause), key: format!("result.market.{key}"), args, ..Default::default() });
    match name {
        "close" => {
            let months = rule.forms.held("close", "months", cmd.num("months")?.round()) as i32;
            let key = if months > 0 { "close" } else { "reopen" };
            let a = args! {"country" => home, "months" => months};
            let cause = w.cause(Some(me), &format!("cause.market.{key}"), a.clone(), false);
            let m = &mut w.country_mut(me).market;
            m.closed = months;
            if months > 0 { m.mind.news -= rule.act.close_news; for (g, v) in [(6u8, rule.act.close_feel[0]), (3, rule.act.close_feel[1]), (8, rule.act.close_feel[2])] { w.impact(EntityRef::Group(me, g), v, 0.0, cause); } }
            w.emit(Event::new(&format!("market.{key}"), if months > 0 { rule.act.loud_close[0] } else { rule.act.loud_close[1] }).country(me).cause(cause).args(a.clone()));
            done(cause, key, a)
        }
        "short_ban" => {
            let months = rule.forms.held("short_ban", "months", cmd.num("months")?.round()) as i32;
            let key = if months > 0 { "short_ban" } else { "short_free" };
            let a = args! {"country" => home, "months" => months};
            let cause = w.cause(Some(me), &format!("cause.market.{key}"), a.clone(), false);
            w.country_mut(me).market.short_ban = months;
            w.emit(Event::new(&format!("market.{key}"), rule.act.loud_ban).country(me).cause(cause).args(a.clone()));
            done(cause, key, a)
        }
        "support" => {
            let bank = cmd.str("by").is_ok_and(|b| b == "bank");
            let buy = cmd.str("side")? == "buy";
            let months = rule.forms.held("support", "months", cmd.num("months")?.round()) as i32;
            let v = rule.forms.held("support", "amount", cmd.num("amount")?) * y;
            let key = match (buy, bank) { (true, false) => "support", (true, true) => "bank_buys", _ => "support_sells" };
            let a = args! {"country" => home, "amount" => v.round(), "months" => months};
            let cause = w.cause(Some(me), &format!("cause.market.{key}"), a.clone(), false);
            let m = &mut w.country_mut(me).market;
            m.aid = Aid { monthly: if buy { v } else { -v } / months as f64, left: months, bank, cause: Some(cause), spent: 0.0 };
            if buy { m.mind.news += (rule.act.support_news[0] * v / m.cap.max(1e-9)).min(rule.act.support_news[1]); }
            w.emit(Event::new(&format!("market.{key}"), rule.act.loud_support[0] + (v / y * rule.act.loud_support[1]).min(rule.act.loud_support[2])).country(me).cause(cause).args(a.clone()));
            done(cause, key, a)
        }
        "golden_share" => {
            let f = target(w, cmd)?;
            let on = cmd.flag("on");
            let key = if on { "golden" } else { "golden_end" };
            let a = args! {"country" => home, "firm" => EntityRef::Firm(f)};
            let cause = w.cause(Some(me), &format!("cause.market.{key}"), a.clone(), false);
            let m = &mut w.country_mut(me).market;
            if let Some(n) = m.at(f.idx()) { m.list[n].golden = on; }
            w.impact(EntityRef::Firm(f), if on { rule.act.golden_feel[0] } else { rule.act.golden_feel[1] }, 0.0, cause);
            w.emit(Event::new(&format!("market.{key}"), rule.act.loud_golden).country(me).entity(EntityRef::Firm(f)).cause(cause).args(a.clone()));
            done(cause, key, a)
        }
        "float" => {
            let f = target(w, cmd)?;
            let c = w.country(me);
            let q = cmd.num("share")?.min(state_share(c, &c.firms[f.idx()]));
            let months = rule.forms.held("float", "months", cmd.opt_num("months", rule.act.float_months).round());
            let a = args! {"country" => home, "firm" => EntityRef::Firm(f), "share" => (q * 100.0).round() as i64, "months" => months as i64};
            let cause = w.cause(Some(me), "cause.market.float", a.clone(), false);
            w.country_mut(me).market.sales.push(Sale { firm: f.idx() as u32, left: q, pace: q / months, cause: Some(cause), got: 0.0 });
            w.emit(Event::new("market.float", rule.act.loud_float).country(me).entity(EntityRef::Firm(f)).cause(cause).args(a.clone()));
            done(cause, "float", a)
        }
        "order" => {
            let f = target(w, cmd)?;
            let buy = cmd.str("side")? == "buy";
            let q = cmd.num("share")?;
            let a = args! {"country" => home, "firm" => EntityRef::Firm(f), "share" => (q * 1000.0).round() / 10.0};
            let cause = w.cause(Some(me), if buy { "cause.market.state_buys" } else { "cause.market.state_sells" }, a.clone(), false);
            let price = w.firm(f).share_price;
            let limit = cmd.num("limit").ok().filter(|v| *v > 0.0).map_or(price * if buy { rule.act.order_limit[0] } else { rule.act.order_limit[1] }, |k| k * price);
            let weeks = rule.forms.held("order", "weeks", cmd.opt_num("weeks", rule.act.order_weeks).round()) as i32;
            w.country_mut(me).market.order(f.idx(), Order { who: Some(home), buy, share: q, limit, until: date.plus((weeks + 3) / 4), weeks, cause: Some(cause), ..Default::default() });
            if q > rule.act.order_news { w.emit(Event::new(if buy { "market.state_buys" } else { "market.state_sells" }, rule.act.loud_order).country(me).entity(EntityRef::Firm(f)).cause(cause).args(a.clone())); }
            done(cause, if buy { "state_buys" } else { "state_sells" }, a)
        }
        _ => {
            let id = cmd.num("order")? as u32;
            let a = args! {"country" => home};
            let cause = w.cause(Some(me), "cause.market.cancel", a.clone(), false);
            for l in &mut w.country_mut(me).market.list { l.orders.retain(|o| o.id != id || o.who.is_none()); }
            done(cause, "cancel", a)
        }
    }
}

pub fn candidates(st: &Stat, d: &GameData, w: &World, me: CountryId) -> Vec<Candidate> {
    let rule = rules::rules(d);
    let c = w.country(me);
    let m = &c.market;
    let mut out: Vec<Candidate> = vec![];
    if m.list.is_empty() || m.trace.len() < rule.act.history_least { return out; }
    let mut add = |action: &str, params: Value, key: &str, args: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("market.{action}"), params, key: format!("option.market.{key}"), args, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    let y = c.econ.m.gdp.max(1e-9);
    let back = |n: usize| (m.index / (m.trace[m.trace.len() - n.min(m.trace.len())][0] as f64).max(1e-9)).max(1e-3).ln();
    let (fall, half) = (-back(rule.act.fall_months[0]), -back(rule.act.fall_months[1]));
    let size = (m.cap / y).min(rule.month.size_most);
    let views = if c.politics.leader().i() < w.people.len() { w.person(c.politics.leader()).views } else { Default::default() };
    let market_minded = views[0];
    let harm = (fall.max(rule.act.harm[0] * half) - rule.act.harm[1]).max(0.0) * size;
    if harm > rule.act.ban_from && m.short_ban <= 0 && !m.code.shorts { add("short_ban", json!({"months": rule.act.ban_months}), "short_ban", args! {}, &[("stability", rule.act.ban[0] + harm), ("ideology", rule.act.ban[1] * market_minded)]); }
    if fall > rule.act.close_from && m.closed <= 0 && (!c.politics.regime.democratic() || w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&me) || x.defenders.contains(&me)))) { add("close", json!({"months": rule.act.close_months}), "close", args! {}, &[("stability", rule.act.close[0] + harm), ("growth", rule.act.close[1])]); }
    if m.closed > 0 && fall < rule.act.reopen_from { add("close", json!({"months": 0}), "reopen", args! {}, &[("growth", rule.act.reopen[0]), ("stability", rule.act.reopen[1])]); }
    if harm > rule.act.support_from[0] && m.aid.left <= 0 && c.econ.x.funding > rule.act.support_from[1] { add("support", json!({"side": "buy", "amount": (rule.act.support_size[0] * size).min(rule.act.support_size[1]), "months": rule.act.support_months, "by": if ni_economy::money::effective_independence(st, c) < rule.act.bank_free { "bank" } else { "treasury" }}), "support", args! {}, &[("stability", rule.act.support[0] + harm), ("survival", rule.act.support[1]), ("ideology", rule.act.support[2] * market_minded)]); }
    let held = m.list.iter().map(|l| l.own[Holder::Sovereign.i()] * l.last).sum::<f64>();
    if held > rule.act.sell_from[0] * y && m.aid.left <= 0 && m.index > rule.act.sell_from[1] * m.peak { add("support", json!({"side": "sell", "amount": (held / y).min(rule.forms.most("support", "amount")), "months": rule.act.sell_months}), "support_sells", args! {}, &[("growth", rule.act.sell[0]), ("ideology", rule.act.sell[1] * market_minded), ("stability", rule.act.sell[2])]); }
    let short = ((c.econ.m.debt / y - c.econ.x.debt_ref).max(0.0) + (1.0 - c.econ.x.funding).max(0.0) * rule.act.strapped[0]).min(rule.act.strapped[1]);
    if m.sales.is_empty() && m.index > rule.act.low * m.peak && !m.city[0].is_empty() && rule.act.float_from[0] * market_minded + short > rule.act.float_from[1] {
        let best = c.firms.iter().filter(|f| !f.bankrupt && f.ownership == Ownership::State && f.profit_y > 0.0 && d.industries[f.industry.i()].sector != "public" && state_share(c, f) > rule.act.float_held).max_by(|a, b| a.profit_y.total_cmp(&b.profit_y).then(b.id.cmp(&a.id)));
        if let Some(f) = best { add("float", json!({"firm": EntityRef::Firm(f.id), "share": rule.act.float_share, "months": rule.act.float_over}), "float", args! {"firm" => EntityRef::Firm(f.id)}, &[("growth", rule.act.float[0]), ("ideology", rule.act.float[1] * market_minded), ("stability", rule.act.float[2] * short)]); }
    }
    out
}

pub fn aid(c: &mut Country) {
    let Country { econ, market, .. } = c;
    let k = Holder::Sovereign.i();
    let Some(acc) = market.books[k].acc else { return };
    let total: f64 = market.list.iter().map(|l| l.last * (1.0 - l.own[k].max(0.0))).sum::<f64>().max(1e-9);
    if market.aid.left > 0 && market.closed <= 0 {
        let v = market.aid.monthly;
        if v > 0.0 {
            if market.aid.bank { let q = econ.ledger.issue(acc, v, Flow::Other); econ.x.printed += q; econ.x.books.shares += q; } else { econ.ledger.pay(econ.gov, acc, v, Flow::AssetSale); econ.x.enter("shares", -v, Flow::AssetSale); }
            for l in &mut market.list { l.base[k] += v / total; }
            market.bought += v;
        } else {
            let held: f64 = market.list.iter().map(|l| l.own[k] * l.last).sum::<f64>().max(1e-9);
            let s = (1.0 + v / held).max(0.0);
            for l in &mut market.list { l.base[k] *= s; }
            market.bought = (market.bought + v).max(0.0);
        }
        market.aid.left -= 1;
        market.aid.spent += v;
    }
}

pub fn sales(rule: &Rules, st: &Stat, w: &mut World, n: usize, away: &[f64], out: &mut ni_economy::firms::Out) -> Vec<(usize, f64)> {
    let date = w.date;
    let c = &mut w.countries[n];
    if c.market.sales.is_empty() || c.market.closed > 0 { return vec![]; }
    let home = shares::holders(c, date.year());
    let mut due = vec![];
    let me = EntityRef::Country(c.id);
    for mut s in std::mem::take(&mut c.market.sales) {
        let i = s.firm as usize;
        let had = c.firms.get(i).filter(|f| !f.bankrupt).map_or(0.0, |f| state_share(c, f));
        let q = s.pace.min(s.left).min(had);
        if q <= 1e-6 { finish(rule, c, &s, out); continue; }
        let (at, gone) = (c.market.at(i), away.iter().sum::<f64>());
        let first = at.is_none();
        let value = at.map_or_else(|| guess(rule, st, c, &c.firms[i]), |k| c.market.list[k].last);
        let price = if first { rule.act.float_price[0] } else { rule.act.float_price[1] };
        let q = q.min(crate::corporate::part(crate::corporate::entry(rule, c.econ.m.gdp, c.market.abroad[2]), value * price * gone));
        if q <= 1e-6 { c.market.sales.push(s); continue; }
        if first {
            let f = &c.firms[i];
            let mut l = Listing { firm: s.firm, since: date, moved: date, capital: rule.act.debut[0] * f.revenue_y, flow: rule.act.debut[1] * f.profit_y.max(0.0), var: rule.act.debut[2], rating: rule.act.debut[3], ..Default::default() };
            l.earn = f.profit_y - rule.month.wear * l.capital;
            l.dividend = rule.act.debut[4] * l.flow;
            l.abroad = vec![0.0; away.len()];
            l.abase = l.abroad.clone();
            l.fair = value;
            let f = &mut c.firms[i];
            crate::setup::units(f, value);
            crate::setup::price(f, &mut l, value);
            c.market.add(l);
            c.market.month.ipos += 1.0;
        }
        let at = c.market.at(i).unwrap_or(0);
        let Country { firms, econ, market, .. } = &mut *c;
        let l = &mut market.list[at];
        let gone = gone.min(rule.act.away_most);
        let mine: [f64; BOOKS] = home.map(|v| v * (1.0 - gone) * q);
        let theirs: Vec<f64> = away.iter().map(|v| v * q).collect();
        let hub = market.hub.unwrap_or(econ.bank);
        let before = econ.ledger.balance(econ.fx_dealer);
        let mut till = crate::corporate::Till { ledger: &mut econ.ledger, books: &market.books, dealer: econ.fx_dealer, fx: econ.m.fx.max(1e-12), bills: vec![] };
        let got = till.collect(&mine, &theirs, l.last * price, hub);
        due.extend(till.bills);
        market.abroad[2] += econ.ledger.balance(econ.fx_dealer) - before;
        econ.ledger.pay(hub, econ.gov, got, Flow::AssetSale);
        econ.x.enter("privatization", got, Flow::AssetSale);
        crate::corporate::add(l, &mine, &theirs);
        let f = &mut firms[i];
        for o in &mut f.owners { if o.0 == me { o.1 -= q; } }
        f.owners.retain(|o| o.1 > 1e-6);
        if had - q < 0.5 && f.ownership == Ownership::State { f.ownership = Ownership::Listed; }
        market.month.raised += got;
        s.left -= q;
        s.got += got;
        if s.left > 1e-6 && had - q > 1e-6 { c.market.sales.push(s); } else { finish(rule, c, &s, out); }
    }
    due
}
fn finish(rule: &Rules, c: &Country, s: &Sale, out: &mut ni_economy::firms::Out) {
    if s.got <= 0.0 { return; }
    let who = EntityRef::Firm(c.firms[s.firm as usize].id);
    out.notes.push(note("cause.market.float", args! {"country" => EntityRef::Country(c.id), "firm" => who, "share" => 0, "months" => 0}, Event::new("market.floated", rule.act.loud_floated[0] + (s.got / c.econ.m.gdp.max(1e-9) * rule.act.loud_floated[1]).min(rule.act.loud_floated[2])).country(c.id).entity(who).args(args! {"firm" => who, "amount" => s.got.round()})));
}
