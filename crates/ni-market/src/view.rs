use crate::{rules::{Rules, rules}, act, belief, exchange};
use ni_core::{model::market::*, prelude::*};
use ni_economy::{shares, stat::Stat};

struct Q<'a> { st: &'a Stat, w: &'a World, d: &'a GameData, id: CountryId, all: bool, lang: &'a str, p: &'a Value }

pub fn query(st: &Stat, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> {
    if !["exchange", "company", "screen", "world", "orders"].contains(&method) { return None; }
    let id = match &params["country"] {
        Value::Null => viewer.country.unwrap_or(CountryId(0)),
        Value::Number(n) if n.as_u64().is_some_and(|i| (i as usize) < w.countries.len()) => CountryId(n.as_u64().unwrap_or(0) as u16),
        Value::String(s) => match ctx.data.find_country(s).or(match s.parse() { Ok(EntityRef::Country(c)) if c.i() < w.countries.len() => Some(c), _ => None }) { Some(c) => c, None => return Some(Err(format!("unknown country {s}"))) },
        _ => return Some(Err("unknown country".into())),
    };
    let q = Q { st, w, d: ctx.data, id, all: viewer.omniscient, lang: params["lang"].as_str().unwrap_or(&w.settings.lang), p: params };
    Some(match method { "exchange" => Ok(q.exchange()), "company" => q.company(), "screen" => q.screen(), "world" => Ok(q.world()), _ => Ok(q.orders(viewer)) })
}

fn ratio(a: f64, b: f64) -> f64 { if b.abs() > 1e-9 { a / b } else { 0.0 } }
fn since(v: &[[f32; TRACE]], k: usize, months: usize) -> f64 { let n = v.len(); if n < 2 { 0.0 } else { ratio(v[n - 1][k] as f64, v[n.saturating_sub(months + 1)][k] as f64) - 1.0 } }
pub fn payout(l: &Listing) -> f64 { if l.paid.is_empty() { return l.dividend; } l.paid.iter().rev().take(12).map(|v| *v as f64).sum::<f64>() * 12.0 / l.paid.len().clamp(1, 12) as f64 }
pub fn step(v: &[f32], months: usize) -> f64 { let n = v.len(); if n < 2 { 0.0 } else { ratio(v[n - 1] as f64, v[n.saturating_sub(months + 1)] as f64) - 1.0 } }
pub fn yearly(v: f64) -> f64 { (v * WEEKS_PER_YEAR).sqrt() }
pub fn rating(w: &World, c: &Country, l: &Listing) -> f64 { w.late().country(c.id).market.list.iter().find(|x| x.firm == l.firm).map_or(l.rating, |x| x.rating) }
pub fn swing(v: &[[f32; TRACE]]) -> Option<f64> {
    let r: Vec<f64> = v.windows(2).rev().take(24).map(|x| (x[1][0] as f64 / (x[0][0] as f64).max(1e-9)).max(1e-9).ln()).collect();
    if r.len() < 3 { return None; }
    let m = r.iter().sum::<f64>() / r.len() as f64;
    Some((r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / r.len() as f64 * 12.0).sqrt())
}
const GRADES: [&str; 7] = ["AAA", "AA", "A", "BBB", "BB", "B", "CCC"];
pub fn grade(rule: &Rules, v: f64) -> &'static str { GRADES.iter().zip(rule.view.grades).find(|g| v >= g.1).map_or("D", |g| *g.0) }

impl Q<'_> {
    fn c(&self) -> &Country { self.w.country(self.id) }
    fn flow(&self, v: f64) -> Value { if self.w.opening.is_some() { Value::Null } else { json!(v) } }
    fn t(&self, k: &str) -> String { self.d.text(self.lang, k).to_string() }
    fn name(&self, e: EntityRef) -> String { self.w.name(self.d, e, self.lang) }
    fn money(&self, c: &Country) -> Value { json!({"code": c.currency.code, "per_unit": c.currency.per_usd, "fx": c.econ.m.fx}) }
    fn sector(&self, f: &Firm) -> &str { &self.d.industries[f.industry.i()].sector }
    fn city(&self, c: &Country) -> String { c.market.city[usize::from(self.lang != "pl")].clone() }

    fn why(&self, m: &Jolt) -> Value {
        let list: Vec<Value> = m.why.iter().map(|(k, v, cause)| {
            let text = cause.and_then(|c| self.w.causes.get(c.0 as usize)).filter(|c| self.all || !c.secret).map(|c| self.w.render_linked(self.d, self.lang, &c.key, &c.args));
            json!({"id": k, "text": text.unwrap_or_else(|| self.t(&format!("why.market.{k}"))), "value": v.exp() - 1.0})
        }).collect();
        json!({"date": m.date, "change": m.change, "why": list})
    }
    fn row(&self, c: &Country, l: &Listing) -> Value {
        let rule = rules(self.d);
        let f = &c.firms[l.firm as usize];
        let e = EntityRef::Firm(f.id);
        json!({
            "id": e, "name": f.name, "country": EntityRef::Country(c.id), "country_name": self.name(EntityRef::Country(c.id)), "industry": self.d.industries[f.industry.i()].id,
            "industry_name": if self.lang == "pl" { &self.d.industries[f.industry.i()].name_pl } else { &self.d.industries[f.industry.i()].name_en }, "sector": self.sector(f), "sector_name": self.t(&format!("market.sector.{}", self.sector(f))),
            "price": f.share_price, "value": l.last, "value_usd": l.last / c.econ.m.fx.max(1e-12), "month": self.flow(step(&l.hist, 1)), "year": self.flow(step(&l.hist, 12)), "pe": if l.earn > 0.0 { json!(l.last / l.earn) } else { Value::Null }, "yield": ratio(payout(l), l.last), "profit": f.profit_y, "revenue": f.revenue_y, "debt": f.debt, "volume": self.flow(l.volume * l.last), "rating": grade(rule, rating(self.w, c, l)), "foreign": l.foreign(), "halted": l.halted > 0,
        })
    }
    fn exchange(&self) -> Value {
        let c = self.c();
        let m = &c.market;
        if m.list.is_empty() && m.city[0].is_empty() { return json!({"open": false, "money": self.money(c)}); }
        let last = self.w.late().country(self.id).market.trace.last().copied().unwrap_or_default();
        let mut sectors: std::collections::BTreeMap<&str, (f64, f64)> = Default::default();
        for l in &m.list { let s = sectors.entry(self.sector(&c.firms[l.firm as usize])).or_default(); s.0 += l.last; s.1 += l.last / (1.0 + step(&l.hist, 1)).max(0.05); }
        let mut rows: Vec<(f64, &Listing)> = m.list.iter().map(|l| (step(&l.hist, 1), l)).collect();
        rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.firm.cmp(&b.1.firm)));
        let mut big: Vec<&Listing> = m.list.iter().collect();
        big.sort_by(|a, b| b.last.total_cmp(&a.last));
        let all = m.cap.max(1e-9);
        let mut holders: Vec<(String, String, f64)> = Holder::ALL.iter().map(|h| (h.id().to_string(), self.t(&format!("market.holder.{}", h.id())), m.list.iter().map(|l| l.own[h.i()] * l.last).sum::<f64>() / all)).collect();
        holders.push(("foreign".into(), self.t("market.holder.foreign"), m.list.iter().map(|l| l.foreign() * l.last).sum::<f64>() / all));
        for (k, pick) in [("state", 0), ("person", 1), ("firm", 2)] {
            let v: f64 = m.list.iter().map(|l| c.firms[l.firm as usize].owners.iter().filter(|o| match o.0 { EntityRef::Country(_) => pick == 0, EntityRef::Firm(_) => pick == 2, _ => pick == 1 }).map(|o| o.1).sum::<f64>() * l.last).sum::<f64>() / all;
            holders.push((k.into(), self.t(&format!("market.holder.{k}")), v));
        }
        holders.sort_by(|a, b| b.2.total_cmp(&a.2));
        let own: Vec<Value> = belief::PART.iter().zip(m.parts).filter(|v| v.1.abs() > 0.001).map(|(k, v)| json!({"id": k, "text": self.t(&format!("why.market.{k}")), "value": v.exp() - 1.0})).collect();
        json!({
            "open": m.closed == 0, "closed": m.closed, "city": self.city(c), "money": self.money(c), "index": m.index, "total": m.total, "month": self.flow(since(&m.trace, 0, 1)), "year": self.flow(since(&m.trace, 0, 12)), "peak": m.peak, "from_peak": ratio(m.index, m.peak) - 1.0, "peaked": m.peaked,
            "value": m.cap, "value_gdp": ratio(m.cap, c.econ.m.gdp), "pe": last[3], "yield": last[4], "margin": m.lent, "margin_value": ratio(m.lent, m.cap), "foreign": last[6], "turnover": self.flow(m.trace.iter().rev().take(12).map(|t| t[7] as f64).sum::<f64>()), "swing": swing(&m.trace),
            "history": m.trace.iter().map(|t| (t[0] * 100.0).round() / 100.0).collect::<Vec<_>>(), "weeks": m.weeks, "why": own, "marks": m.marks.iter().rev().take(40).map(|x| self.why(x)).collect::<Vec<_>>(),
            "sectors": sectors.iter().map(|(k, v)| json!({"id": k, "name": self.t(&format!("market.sector.{k}")), "value": v.0, "share": v.0 / all, "month": self.flow(ratio(v.0, v.1) - 1.0)})).collect::<Vec<_>>(),
            "up": rows.iter().filter(|r| r.0 > 0.0).take(6).map(|r| self.row(c, r.1)).collect::<Vec<_>>(), "down": rows.iter().rev().filter(|r| r.0 < 0.0).take(6).map(|r| self.row(c, r.1)).collect::<Vec<_>>(), "top": big.iter().take(40).map(|l| self.row(c, l)).collect::<Vec<_>>(), "listed": m.list.len(),
            "holders": holders.into_iter().filter(|h| h.2.abs() > 0.0005).map(|(k, n, v)| json!({"id": k, "name": n, "share": v})).collect::<Vec<_>>(),
            "mood": {"outlook": m.mind.news, "trend_followers": m.mind.chart, "risk_premium": m.mind.premium, "usual_premium": m.mind.normal, "real_yield": m.mind.real},
            "year_count": {"debuts": m.year.ipos, "issues": m.year.issues, "takeovers": m.year.takeovers, "delisted": m.year.delisted, "margin_calls": m.year.calls, "raised": m.year.raised, "dividends": m.year.dividends, "buybacks": m.year.buybacks, "foreign_flow": m.year.foreign},
            "rules": act::rules(self.w.late().country(self.id)), "sovereign": m.list.iter().map(|l| l.own[Holder::Sovereign.i()] * l.last).sum::<f64>(),
        })
    }
    fn company(&self) -> Result<Value, String> {
        let rule = rules(self.d);
        let id = match self.p["firm"].as_str().map(str::parse) { Some(Ok(EntityRef::Firm(f))) => f, _ => return Err("choose a company".into()) };
        let c = self.w.countries.get(id.country().i()).ok_or("unknown company")?;
        let f = c.firms.get(id.idx()).ok_or("unknown company")?;
        let Some(l) = c.market.of(id.idx()) else { return Ok(json!({"listed": false, "id": EntityRef::Firm(id), "name": f.name, "bankrupt": f.bankrupt, "money": self.money(c)})) };
        let mut v = self.row(c, l);
        v["listed"] = json!(true);
        v["money"] = self.money(c);
        v["city"] = json!(self.city(c));
        v["since"] = json!(l.since);
        v["shares"] = json!(f.shares);
        v["history"] = json!(l.hist);
        v["dividends"] = json!(l.paid);
        v["dividend_year"] = json!(l.dividend);
        v["golden"] = json!(l.golden);
        v["fair"] = json!(l.fair * belief::shift(rule, c).exp() / f.shares.max(1e-12));
        v["marks"] = json!(l.marks.iter().rev().map(|m| self.why(m)).collect::<Vec<_>>());
        let mut register: Vec<Value> = f.owners.iter().filter(|o| self.all || !matches!(o.0, EntityRef::Gang(_))).map(|(e, s)| json!({"id": e, "name": self.name(*e), "share": s, "kind": "block"})).collect();
        for h in Holder::ALL { let s = l.own[h.i()]; if s.abs() > 0.0005 { register.push(json!({"id": null, "name": self.t(&format!("market.holder.{}", h.id())), "share": s, "kind": h.id()})); } }
        for (o, s) in self.w.market.origins.iter().zip(&l.abroad) { if *s > 0.002 { register.push(json!({"id": EntityRef::Country(*o), "name": self.name(EntityRef::Country(*o)), "share": s, "kind": "foreign"})); } }
        v["register"] = json!(register);
        v["free"] = json!(1.0 - shares::blocks(f));
        v["depth"] = json!(exchange::ladder(c, l).iter().map(|(p, buy, sell)| json!({"price": f.share_price * (1.0 + p), "step": p, "buy": buy * l.last, "sell": sell * l.last})).collect::<Vec<_>>());
        v["impact"] = json!(if l.depth > 0.0 { 0.01 / l.depth } else { 1.0 });
        Ok(v)
    }
    fn screen(&self) -> Result<Value, String> {
        let world = self.p["world"].as_bool().unwrap_or(false);
        let find = self.p["search"].as_str().unwrap_or("").to_lowercase();
        let sector = self.p["sector"].as_str().filter(|s| !s.is_empty());
        let limit = |k: &str| self.p[k].as_f64();
        let mut rows: Vec<(f64, FirmId, &Country, &Listing)> = vec![];
        for c in self.w.countries.iter().filter(|c| c.alive() && (world || c.id == self.id)) {
            for l in &c.market.list {
                let f = &c.firms[l.firm as usize];
                if !find.is_empty() && !f.name.to_lowercase().contains(&find) || sector.is_some_and(|s| s != self.sector(f)) { continue; }
                let pe = if l.earn > 0.0 { l.last / l.earn } else { f64::INFINITY };
                let pays = ratio(l.dividend, l.last);
                if limit("max_pe").is_some_and(|x| pe > x) || limit("min_yield").is_some_and(|x| pays < x) { continue; }
                let usd = l.last / c.econ.m.fx.max(1e-12);
                let key = match self.p["sort"].as_str() { Some("month") => step(&l.hist, 1), Some("fall") => -step(&l.hist, 1), Some("year") => step(&l.hist, 12), Some("pe") => -pe.min(1e12), Some("yield") => pays, Some("volume") => l.volume * usd, Some("foreign") => l.foreign(), Some("rating") => rating(self.w, c, l), _ => usd };
                rows.push((key, f.id, c, l));
            }
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let (skip, take) = (self.p["offset"].as_u64().unwrap_or(0) as usize, self.p["limit"].as_u64().unwrap_or(60).min(200) as usize);
        Ok(json!({"total": rows.len(), "money": self.money(self.c()), "firms": rows.into_iter().skip(skip).take(take).map(|r| self.row(r.2, r.3)).collect::<Vec<_>>()}))
    }
    fn world(&self) -> Value {
        let mut v: Vec<&Country> = self.w.countries.iter().filter(|c| c.alive() && !c.market.list.is_empty()).collect();
        let usd = |c: &Country| c.market.cap / c.econ.m.fx.max(1e-12);
        v.sort_by(|a, b| usd(b).total_cmp(&usd(a)));
        let m = &self.w.market;
        let late = self.w.late();
        json!({
            "index": late.market.index, "history": m.trace.iter().map(|t| t[0]).collect::<Vec<_>>(), "fear": yearly(late.market.fear), "usual_fear": yearly(late.market.usual), "value_usd": v.iter().map(|c| usd(c)).sum::<f64>(),
            "exchanges": v.iter().map(|c| { let m = &c.market; let t = late.country(c.id).market.trace.last().copied().unwrap_or_default(); json!({"id": EntityRef::Country(c.id), "country": c.iso3, "name": self.name(EntityRef::Country(c.id)), "city": self.city(c), "open": m.closed == 0, "index": m.index, "month": self.flow(since(&m.trace, 0, 1)), "year": self.flow(since(&m.trace, 0, 12)), "value_usd": usd(c), "value_gdp": ratio(m.cap, c.econ.m.gdp), "pe": t[3], "yield": t[4], "foreign": t[6], "swing": swing(&m.trace), "listed": m.list.len()}) }).collect::<Vec<_>>(),
        })
    }
    fn orders(&self, viewer: Viewer) -> Value {
        let mine = |e: Option<EntityRef>| match e { Some(EntityRef::Country(c)) => viewer.sees(c), Some(EntityRef::Person(p)) => viewer.omniscient || viewer.country.is_some_and(|c| self.w.country(c).politics.leader() == p), _ => viewer.omniscient };
        let list: Vec<Value> = self.w.countries.iter().flat_map(|c| c.market.list.iter().flat_map(move |l| l.orders.iter().map(move |o| (c, l, o)))).filter(|x| mine(x.2.who)).map(|(c, l, o)| { let f = &c.firms[l.firm as usize]; json!({"id": o.id, "firm": EntityRef::Firm(f.id), "name": f.name, "who": o.who, "who_name": o.who.map(|e| self.name(e)), "buy": o.buy, "share": o.share, "done": o.done, "limit": o.limit, "until": o.until, "paid": o.paid, "price": f.share_price, "money": self.money(c)}) }).collect();
        let _ = self.st;
        json!({"orders": list})
    }
}
