use crate::{rules::rules, belief, exchange, view};
use ni_core::{card::*, model::market::*, prelude::*};
use ni_economy::{shares, stat::Stat};

fn column(c: &Country, k: usize) -> Vec<f64> { c.market.trace.iter().rev().take(240).rev().map(|t| t[k] as f64).collect() }
fn split(parts: &[f64; PARTS], whole: f64) -> Vec<CardPart> {
    let sum: f64 = parts.iter().sum();
    let k = if sum.abs() > 1e-6 { whole / sum } else { 0.0 };
    if !(0.0..4.0).contains(&k) { return vec![]; }
    belief::PART.iter().zip(parts).filter(|v| v.1.abs() > 1e-4).map(|(id, v)| CardPart::new(format!("#why.market.{id}"), v * k).topic("stock.reason")).collect()
}

pub fn card(st: &Stat, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    let c = w.country(ask.country);
    match ask.concept.split_once('.') {
        Some(("stock", k)) => stock(w, c, k, ask.item),
        Some(("share", k)) => {
            let id = match ask.subject { EntityRef::Firm(f) => f, _ => { let l = c.market.list.iter().max_by(|a, b| a.last.total_cmp(&b.last))?; c.firms[l.firm as usize].id } };
            share(st, w, ctx, id, k, ask)
        }
        _ => if ask.concept == "stock_index" && !c.market.list.is_empty() { stock(w, c, "index", ask.item) } else { None },
    }
}

fn stock(w: &World, c: &Country, k: &str, item: &str) -> Option<Card> {
    let m = &c.market;
    if k == "world_value" { return Some(Card::of(w.countries.iter().filter(|c| c.alive()).map(|c| c.market.cap / c.econ.m.fx.max(1e-12)).sum()).fact("#concept.stock.world", w.late().market.index / 100.0, "index100", "stock.world")); }
    if k == "fear" { let m = &w.late().market; return Some(Card::of(view::yearly(m.fear)).fact("#card.usual_fear", view::yearly(m.usual), "percent0", "")); }
    if k == "world" { return Some(Card::of(w.late().market.index / 100.0).past(w.market.trace.iter().rev().take(240).rev().map(|t| t[0] as f64 / 100.0))); }
    if m.list.is_empty() { return Some(Card::words("#market.no_exchange")); }
    let t = w.late().country(c.id).market.trace.last().copied().unwrap_or_default();
    let at = |k: usize| t[k] as f64;
    let n = m.trace.len();
    let past = |months: usize| if n > months { m.trace[n - 1 - months][0] as f64 } else { m.trace.first().map_or(100.0, |t| t[0] as f64) };
    let month = at(0) / past(1).max(1e-9) - 1.0;
    let all = m.cap.max(1e-9);
    if w.opening.is_some() && matches!(k, "change" | "year" | "turnover") { return Some(Card::words(FIRST_MONTH)); }
    Some(match k {
        "index" => Card::of(at(0) / 100.0).past(column(c, 0).iter().map(|v| v / 100.0)).soon("#concept.stock.change", w.opening.is_none().then_some(month), "signed", "stock.change").fact("#concept.stock.pe", at(3), "number1", "stock.pe").fact("#concept.stock.fall", m.index / m.peak.max(1e-9) - 1.0, "signed", "stock.fall"),
        "change" => Card::of(month).parts(split(&m.parts, month)),
        "year" => Card::of(at(0) / past(12).max(1e-9) - 1.0).soon("#concept.stock.change", w.opening.is_none().then_some(month), "signed", "stock.change"),
        "fall" => Card::of(m.index / m.peak.max(1e-9) - 1.0),
        "size" => Card::of(at(2)).past(column(c, 2)).fact("#concept.gdp", c.econ.m.gdp / c.econ.m.fx, "usd", "gdp").fact("#concept.stock_value", m.cap, "money", "stock_value"),
        "value_usd" => Card::of(m.cap / c.econ.m.fx.max(1e-12)).fact("#concept.stock_value", m.cap, "money", "stock_value").fact("#concept.gdp", c.econ.m.gdp / c.econ.m.fx, "usd", "gdp"),
        "pe" => Card::of(at(3)).past(column(c, 3)).fact("#concept.stock.real_yield", m.mind.real, "rate", "stock.real_yield").fact("#concept.stock.premium", m.mind.premium, "rate", "stock.premium"),
        "yield" => Card::of(at(4)).past(column(c, 4)).fact("#concept.bond_yield", c.econ.m.bond_yield, "rate", "bond_yield"),
        "margin" => Card::of(m.lent).past(column(c, 5).iter().map(|v| v * c.econ.m.gdp)).fact("#concept.loan_rate", c.econ.m.loan_rate, "rate", "loan_rate"),
        "foreign" => Card::of(at(6)).past(column(c, 6)),
        "turnover" => Card::of(m.trace.iter().rev().take(12).map(|t| t[7] as f64).sum()),
        "swing" => view::swing(&m.trace).map_or_else(|| Card::words("#card.first_season"), Card::of),
        "outlook" => Card::of(m.mind.news.exp() - 1.0).past(column(c, 8).iter().map(|v| v.exp() - 1.0)),
        "followers" => Card::of(m.mind.chart).past(column(c, 9)),
        "premium" => { let k = Card::of(m.mind.premium).fact("#concept.stock.usual_premium", m.mind.normal, "rate", "stock.usual_premium"); match view::swing(&m.trace) { Some(v) => k.fact("#concept.stock.swing", v, "percent0", "stock.swing"), None => k.told("#concept.stock.swing", "#card.first_season", "stock.swing") } }
        "usual_premium" => Card::of(m.mind.normal),
        "real_yield" => Card::of(m.mind.real).fact("#concept.bond_yield", c.econ.m.bond_yield, "rate", "bond_yield").fact("#concept.expected_inflation", c.econ.x.expected, "rate", "expected_inflation"),
        "portfolio" => Card::of(m.list.iter().map(|l| l.own[Holder::Sovereign.i()] * l.last).sum()),
        "holder" => {
            let v = if let Some(h) = Holder::ALL.iter().find(|h| h.id() == item) { m.list.iter().map(|l| l.own[h.i()] * l.last).sum::<f64>() / all }
                else if item == "foreign" { m.list.iter().map(|l| l.foreign() * l.last).sum::<f64>() / all }
                else { m.list.iter().map(|l| c.firms[l.firm as usize].owners.iter().filter(|o| match o.0 { EntityRef::Country(_) => item == "state", EntityRef::Firm(_) => item == "firm", _ => item == "person" }).map(|o| o.1).sum::<f64>() * l.last).sum::<f64>() / all };
            Card::of(v)
        }
        "sector" => return None,
        "reason" | "order" | "rules" => Card::default(),
        _ => return None,
    })
}

fn share(st: &Stat, w: &World, ctx: &Ctx, id: FirmId, k: &str, ask: &CardAsk) -> Option<Card> {
    let rule = rules(ctx.data);
    let _ = (st, ctx, ask);
    let c = w.countries.get(id.country().i())?;
    let f = c.firms.get(id.idx())?;
    let Some(l) = c.market.of(id.idx()) else { return Some(Card::words("#market.not_listed")) };
    let n = l.hist.len();
    let month = if n > 1 { l.hist[n - 1] as f64 / (l.hist[n - 2] as f64).max(1e-12) - 1.0 } else { 0.0 };
    if w.opening.is_some() && matches!(k, "change" | "year" | "volume") { return Some(Card::words(FIRST_MONTH)); }
    Some(match k {
        "price" => Card::of(f.share_price).past(l.hist.iter().rev().take(240).rev().map(|v| *v as f64)).soon("#concept.share.change", w.opening.is_none().then_some(month), "signed", "share.change").fact("#concept.share.fair", l.fair * belief::shift(rule, c).exp() / f.shares.max(1e-12), "price", "share.fair"),
        "change" => {
            let mut card = Card::of(month);
            if let Some(m) = l.marks.last().filter(|m| m.date.0 >= w.date.0 - 1) {
                let sum: f64 = m.why.iter().map(|x| x.1).sum();
                if sum.abs() > 1e-6 && (0.2..5.0).contains(&(month / sum)) {
                    card = card.parts(m.why.iter().map(|(k, v, cause)| {
                        let name = cause.and_then(|c| w.causes.get(c.0 as usize)).filter(|x| ask.viewer.omniscient || !x.secret).map_or_else(|| format!("#why.market.{k}"), |x| w.render(ctx.data, ask.lang, &x.key, &x.args));
                        CardPart::new(name, v * month / sum).topic("stock.reason")
                    }));
                }
            }
            card
        }
        "year" => Card::of(view::step(&l.hist, 12)).soon("#concept.share.change", w.opening.is_none().then_some(month), "signed", "share.change"),
        "value" => Card::of(l.last / c.econ.m.fx.max(1e-12)).fact("#concept.share.price", f.share_price, "price", "share.price").fact("#concept.share.pe", if l.earn > 0.0 { l.last / l.earn } else { 0.0 }, "number1", "share.pe"),
        "pe" => Card::of(if l.earn > 0.0 { l.last / l.earn } else { 0.0 }).fact("#concept.firm.profit", f.profit_y, "money", "firm.profit"),
        "yield" => Card::of(if l.last > 0.0 { view::payout(l) / l.last } else { 0.0 }).fact("#concept.share.dividend", l.dividend, "money", "share.dividend"),
        "dividend" => Card::of(l.dividend).past(l.paid.iter().map(|v| *v as f64 * 12.0)).fact("#concept.firm.profit", f.profit_y, "money", "firm.profit"),
        "fair" => Card::of(l.fair * belief::shift(rule, c).exp() / f.shares.max(1e-12)).fact("#concept.share.price", f.share_price, "price", "share.price"),
        "rating" => { let x = view::rating(w, c, l); Card::of(x).told("#concept.share.rating", view::grade(rule, x), "") }.fact("#concept.firm.debt", f.debt, "money", "firm.debt"),
        "volume" => Card::of(l.volume * l.last),
        "depth" => { let at = ask.item.parse::<f64>().unwrap_or(5.0); Card::of(exchange::ladder(c, l).iter().find(|x| (x.0 * 100.0 - at).abs() < 0.5).map_or(0.0, |x| x.1 + x.2) * l.last) }
        "free" => Card::of(1.0 - shares::blocks(f)),
        "holder" => Card::default(),
        "golden" => Card::default(),
        _ => return None,
    })
}
