use crate::{act, money, stat::*};
use ni_core::prelude::*;

pub(crate) struct Q<'a> { pub(crate) st: &'a Stat, pub(crate) w: &'a World, pub(crate) d: &'a GameData, pub(crate) id: CountryId, sees: bool, pub(crate) all: bool, lang: &'a str, pub(crate) p: &'a Value }

pub fn query(st: &Stat, w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> {
    const METHODS: [&str; 26] = ["goods", "good_flow", "chain", "good_map", "routes", "arms", "housing", "monetary", "overview", "budget", "market", "good", "industries", "industry", "firms", "firm", "trade", "finance", "shadow", "crypto", "projects", "project_kinds", "energy", "regions", "upkeep", "network"];
    if !METHODS.contains(&method) { return None; }
    let d = ctx.data;
    let id = match pick(d, w, &params["country"]) { Ok(Some(c)) => c, Ok(None) => viewer.country.unwrap_or(CountryId(0)), Err(e) => return Some(Err(e)) };
    let q = Q { st, w, d, id, sees: viewer.sees(id), all: viewer.omniscient, lang: params["lang"].as_str().unwrap_or(&w.settings.lang), p: params };
    Some(match method {
        "overview" => Ok(q.overview()), "budget" => Ok(q.budget()), "market" => Ok(q.market()), "good" => q.good(), "industries" => Ok(q.industries()), "industry" => q.industry(),
        "firms" => q.firms(), "firm" => q.firm(viewer), "trade" => q.trade(), "finance" => Ok(q.finance()), "shadow" => Ok(q.shadow()), "crypto" => Ok(q.crypto(viewer)),
        "goods" => Ok(q.goods()), "good_flow" => q.good_flow(), "chain" => q.chain(), "good_map" => q.good_map(),
        "housing" => Ok(q.housing()), "routes" => Ok(q.routes()),
        "arms" => Ok(crate::arms::view(d, w, q.c(), &|k| q.t(k))),
        "monetary" => Ok(q.monetary()), "projects" => Ok(q.projects()), "project_kinds" => q.kinds(), "energy" => Ok(q.energy()), "regions" => Ok(q.regions()), "upkeep" => Ok(q.upkeep()), _ => Ok(q.network()),
    })
}

fn pick(d: &GameData, w: &World, v: &Value) -> Result<Option<CountryId>, String> {
    match v {
        Value::Null => Ok(None),
        Value::Number(n) => n.as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| Some(CountryId(i as u16))).ok_or("unknown country".into()),
        Value::String(s) if s.is_empty() => Ok(None),
        Value::String(s) => d.find_country(s).or(match s.parse() { Ok(EntityRef::Country(c)) if c.i() < w.countries.len() => Some(c), _ => None }).map(Some).ok_or(format!("unknown country {s}")),
        _ => Err("unknown country".into()),
    }
}
pub(crate) fn mode_id(m: Mode) -> &'static str { match m { Mode::Road => "road", Mode::Rail => "rail", Mode::Sea => "sea", Mode::PipelineOil => "pipeline_oil", Mode::PipelineGas => "pipeline_gas", Mode::Power => "power" } }
fn yearly(p: &Pnl) -> Value { Value::Object(p.items().iter().map(|(k, v)| (k.to_string(), json!(v * 12.0))).chain([("profit".to_string(), json!(p.profit() * 12.0))]).collect()) }
pub fn ownership(o: Ownership) -> &'static str { match o { Ownership::Private => "private", Ownership::Listed => "listed", Ownership::State => "state", Ownership::Foreign => "foreign" } }
const SECTORS: [&str; 6] = ["farming", "mining", "industry", "energy", "construction", "services"];
fn ratio(a: f64, b: f64) -> f64 { if b.abs() > 1e-9 { a / b } else { 0.0 } }

impl Q<'_> {
    pub(crate) fn c(&self) -> &Country { self.w.country(self.id) }
    fn l(&self) -> &EconX { &self.w.late().country(self.id).econ.x }
    fn flow(&self, v: f64) -> Value { if self.w.opening.is_some() { Value::Null } else { json!(v) } }
    fn grid(&self) -> f64 { let v = &self.l().grid; v.iter().sum::<f64>() / v.len().max(1) as f64 }
    pub(crate) fn t(&self, k: &str) -> String { self.d.text(self.lang, k).to_string() }
    fn name(&self, e: EntityRef) -> String { self.w.name(self.d, e, self.lang) }
    fn entity(&self, e: EntityRef) -> Value { json!({"id": e, "name": self.name(e)}) }
    pub(crate) fn good_name(&self, g: usize) -> String { let x = &self.d.goods[g]; if self.lang == "pl" { x.name_pl.clone() } else { x.name_en.clone() } }
    pub(crate) fn ind_name(&self, i: usize) -> String { let x = &self.d.industries[i]; if self.lang == "pl" { x.name_pl.clone() } else { x.name_en.clone() } }
    pub(crate) fn find_good(&self) -> Result<usize, String> { let k = self.p["good"].as_str().ok_or("choose a good")?; self.d.find_good(k).map(|g| g.i()).ok_or(format!("unknown good {k}")) }
    pub(crate) fn find_industry(&self, v: &Value) -> Result<usize, String> { let k = v.as_str().ok_or("choose an industry")?; self.d.find_industry(k).or(match k.parse() { Ok(EntityRef::Industry(_, i)) => Some(i), _ => None }).map(|i| i.i()).filter(|i| *i < self.st.ni).ok_or(format!("unknown industry {k}")) }
    pub(crate) fn money(&self) -> Value { let c = self.c(); json!({"code": c.currency.code, "per_unit": c.currency.per_usd, "fx": c.econ.m.fx}) }
    fn secret(&self, g: usize) -> bool { self.st.illegal[g] && !self.all }

    fn tenths(&self) -> Vec<f64> {
        let e = &self.c().econ;
        let inc = crate::state::incomes(self.c().regions.iter().filter(|r| r.occupied_by.is_none()), &e.x, &e.ledger, e.m.cpi);
        tenths(&inc, e.m.gini)
    }
    fn wealth(&self) -> Value {
        let (x, ledger) = (&self.c().econ.x, &self.c().econ.ledger);
        let regions = || self.c().regions.iter().filter(|r| r.occupied_by.is_none());
        let mut list: Vec<(f64, f64)> = regions().flat_map(|r| r.groups.iter().enumerate().filter(|(_, g)| g.size > 0.0).map(move |(k, g)| (crate::housing::fortune(r, k, x, ledger.balance(g.acc)) / g.size, g.size))).collect();
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        let people: f64 = list.iter().map(|v| v.1).sum();
        let all: f64 = list.iter().map(|v| v.0 * v.1).sum();
        let loans: f64 = regions().map(|r| r.groups.iter().zip(&r.econ.home.loans).map(|(g, l)| g.debt + l).sum::<f64>()).sum();
        json!({"tenths": if people > 0.0 && all > 0.0 { spread(&list, 1.0).1 } else { vec![] }, "each": all / people.max(1e-9), "all": all, "homes": regions().map(crate::housing::worth).sum::<f64>() * x.homes.owners, "savings": regions().flat_map(|r| &r.groups).map(|g| ledger.balance(g.acc)).sum::<f64>(), "loans": loans})
    }

    fn overview(&self) -> Value {
        let c = self.c();
        let (m, x) = (&c.econ.m, &c.econ.x);
        let pop = c.population().max(1e-9);
        let sum = |k: usize| x.va_year.iter().map(|v| v[k]).sum::<f64>();
        let total: f64 = (0..6).map(sum).sum::<f64>().max(1e-9);
        let spent = |k: usize| x.final_year.iter().map(|v| v[k]).sum::<f64>();
        let skills = ["low", "mid", "high"];
        let uses: Vec<Value> = ["households", "government", "investment"].iter().enumerate().map(|(k, id)| json!({"id": id, "name": self.t(&format!("use.{id}")), "value": spent(k)})).collect();
        json!({
            "money": self.money(), "gdp": m.gdp, "gdp_usd": m.gdp / m.fx, "gdp_real": m.gdp_real, "per_person_usd": m.gdp / m.fx / pop * 1000.0, "growth": m.growth, "inflation": m.inflation, "expected_inflation": x.expected, "cpi": m.cpi,
            "unemployment": m.unemployment, "natural_unemployment": x.u_natural, "labor_force": x.labor_force, "vacancies": self.flow(x.vacancies), "wage": m.wage, "wages": skills.iter().zip([crate::supply::lowest(x), x.wage[1], x.wage[2]]).map(|(k, v)| json!({"id": k, "name": self.t(&format!("skill.{k}")), "value": v / m.cpi})).collect::<Vec<_>>(),
            "gini": m.gini, "tenths": self.tenths(), "wealth": self.wealth(), "consumer_confidence": m.consumer_confidence, "business_confidence": m.business_confidence, "productivity_growth": self.l().tfp_trend,
            "sectors": SECTORS.iter().enumerate().map(|(k, id)| json!({"id": id, "name": self.t(&format!("why.{id}")), "value": sum(k), "share": sum(k) / total})).collect::<Vec<_>>(),
            "uses": uses,
            "exports": m.exports, "imports": m.imports, "revenue": m.revenue, "spending": m.spending, "balance": m.revenue - m.spending, "debt": m.debt, "debt_gdp": ratio(m.debt, m.gdp),
            "policy_rate": m.policy_rate, "loan_rate": m.loan_rate, "bond_yield": m.bond_yield, "fx": m.fx, "reserves_usd": m.reserves, "stock_index": m.stock_index, "shadow_share": m.shadow_share, "energy_security": m.energy_security,
            "catch_up": self.catch_up(), "curb": x.curb, "coped": x.coped, "shield": x.shield, "war": json!({"taken_usd": x.spoils[0], "lost_usd": x.spoils[1], "grid": self.grid()}),
            "history": {"gdp_real": x.real_years, "cpi": x.cpi_months},
            "shortages": self.shortages(),
        })
    }
    fn catch_up(&self) -> Value { let k = &self.l().chase; json!({"gap": k.gap, "yearly": k.catchup, "rebound": k.rebound, "invest": k.parts[1], "reach": k.parts[2], "schooling": k.parts[3], "institutions": k.parts[4], "farms": k.parts[5]}) }
    fn shortages(&self) -> Vec<Value> {
        let c = self.c();
        let x = &c.econ.x;
        let mut v: Vec<(f64, usize)> = (0..self.st.ng).filter(|g| !self.st.illegal[*g] && x.fill[*g] < 0.96 && x.dem[*g] * c.econ.price[*g] * WEEKS_PER_YEAR > 0.0002 * c.econ.m.gdp).map(|g| ((1.0 - x.fill[g]) * x.dem[g] * c.econ.price[g], g)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.into_iter().take(8).map(|(_, g)| json!({"id": self.d.goods[g].id, "name": self.good_name(g), "missing": 1.0 - x.fill[g]})).collect()
    }

    fn parts(&self, item: &BudgetItem) -> Value {
        let least = 1e-6 * item.year;
        if item.parts.iter().filter(|v| **v > least).count() < 2 { return Value::Null; }
        let last = item.parts.len() - 1;
        let p = &self.st.p;
        let bands = [p.income_tax_low, p.income_tax_mid, p.income_tax_high];
        let row = |k: usize| if k == last { ("other", self.t("budget.part_other")) } else if item.key == "income_tax" { let id = &self.d.policies[bands[k]].id; (id.as_str(), self.t(&format!("budget.{id}"))) } else { let id = GroupKind::ALL[k].id(); (id, self.t(&format!("group.{id}"))) };
        json!(item.parts.iter().enumerate().filter(|v| *v.1 > least).map(|(k, v)| { let (id, name) = row(k); json!({"id": id, "name": name, "year": v}) }).collect::<Vec<_>>())
    }

    fn debt_window(&self) -> Value {
        let e = &self.c().econ;
        let (months, start, m, late) = e.x.owing.window(e.m.debt, e.ledger.balance(e.gov));
        json!({
            "months": months, "since": self.w.date.0 - months as i32, "start": start,
            "deficit": m.deficit, "cash": m.cash, "currency": m.currency, "assets": m.assets, "assumed": m.assumed, "relief": m.relief, "rest": m.rest, "late": late,
        })
    }

    fn budget(&self) -> Value {
        let c = self.c();
        let (m, x) = (&c.econ.m, &c.econ.x);
        let list = |v: &[BudgetItem]| { let mut v: Vec<&BudgetItem> = v.iter().filter(|i| i.year > 1e-7 * m.gdp).collect(); v.sort_by(|a, b| b.year.total_cmp(&a.year)); v.iter().map(|i| json!({"id": i.key, "name": self.t(&format!("budget.{}", i.key)), "month": i.month, "year": i.year, "year_ago": i.year_ago(), "parts": self.parts(i), "share": ratio(i.year, m.gdp)})).collect::<Vec<_>>() };
        json!({
            "money": self.money(), "gdp": m.gdp, "revenue": list(&x.budget.revenue), "spending": list(&x.budget.spending), "revenue_total": m.revenue, "spending_total": m.spending, "balance": m.revenue - m.spending, "balance_gdp": ratio(m.revenue - m.spending, m.gdp),
            "debt": m.debt, "debt_gdp": ratio(m.debt, m.gdp), "yield": m.bond_yield, "average_yield": crate::state::debt_rate(&self.st.debt, x), "interest_year": crate::state::interest(&self.st.debt, x)[0], "indexation_year": crate::state::interest(&self.st.debt, x)[1], "debt_window": self.debt_window(), "funding": x.funding, "cash": if self.sees { json!(c.econ.ledger.balance(c.econ.gov)) } else { Value::Null },
            "collection": x.tax_effort, "restraint": {"cut_gdp": self.l().fiscal.cut, "held": self.l().fiscal.held, "deficit": self.l().fiscal.now, "limit": if self.l().fiscal.by_law || !c.played() { json!(self.l().fiscal.limit) } else { Value::Null }, "by_law": self.l().fiscal.by_law}, "default_months": x.default_months, "procedure": self.procedure(),
        })
    }

    fn procedure(&self) -> Value {
        let c = self.c();
        let Some(p) = &c.econ.x.fiscal.procedure else { return Value::Null };
        let (r, now, y) = (crate::procedure::rules(self.d), self.w.date, c.econ.m.gdp);
        let next = (1..=12).map(|n| now.plus(n)).find(|x| r.months.contains(&(x.month() as i32)) && x.months_since(p.set) >= r.act);
        json!({
            "since": p.since.0, "due": p.due.0, "deficit": crate::procedure::deficit(c), "limit": r.deficit, "asked": crate::procedure::asked(r, p, now), "pace": p.pace, "gap": p.gap, "over": r.over, "strayed": p.gap > r.over,
            "next": next.map(|x| x.0), "notice": p.notice, "failures": p.failures, "fined": p.fined, "euro": crate::procedure::euro(c), "fine": 2.0 * r.fine * y, "funds": crate::procedure::withheld(r, c) * y, "holds": p.holds.map(|x| x.0), "held": p.held * y, "paid": p.paid,
        })
    }

    pub(crate) fn good_row(&self, g: usize) -> Value {
        let c = self.c();
        let (e, x) = (&c.econ, &c.econ.x);
        let made = (e.supply[g] - e.imports[g]).max(0.0);
        let stock: f64 = c.regions.iter().map(|r| r.econ.stock[g]).sum();
        let need = x.dem[g] + x.dem_ex[g];
        json!({
            "id": self.d.goods[g].id, "name": self.good_name(g), "category": self.d.goods[g].category, "price": e.price[g], "price_change": e.price[g] / x.price0[g].max(1e-9) - 1.0, "price_real": e.price[g] / x.price0[g].max(1e-9) / e.m.cpi - 1.0,
            "output": made * WEEKS_PER_YEAR * e.price[g], "demand": x.dem[g] * WEEKS_PER_YEAR * e.price[g], "imports": e.imports[g] * WEEKS_PER_YEAR * e.price[g], "exports": e.exports[g] * WEEKS_PER_YEAR * e.price[g],
            "import_share": ratio(e.imports[g], e.supply[g]).min(1.0), "shortage": 1.0 - x.fill[g], "stock_weeks": if self.st.storable[g] && need > 0.0 { json!(stock / need) } else { Value::Null }, "world_price": self.w.trade.world_price[g] * e.m.fx, "capped": x.capped.get(g).copied().unwrap_or(false),
            "black_market": x.shadow.black_market.get(g).copied().unwrap_or(0.0) * WEEKS_PER_YEAR * e.price[g], "reserve_weeks": if self.sees && x.dem[g] > 0.0 { json!(e.reserves[g] / x.dem[g]) } else { Value::Null },
        })
    }
    fn market(&self) -> Value {
        let c = self.c();
        let search = self.p["search"].as_str().unwrap_or("").to_lowercase();
        let mut v: Vec<usize> = (0..self.st.ng).filter(|g| !self.secret(*g) && self.p["category"].as_str().is_none_or(|k| k == self.d.goods[*g].category) && (search.is_empty() || self.good_name(*g).to_lowercase().contains(&search))).filter(|g| c.econ.x.dem[*g] + c.econ.supply[*g] > 1e-9).collect();
        let key = |g: usize| { let x = &c.econ.x; match self.p["sort"].as_str() { Some("price") => (c.econ.price[g] / x.price0[g].max(1e-9)).ln().abs(), Some("shortage") => 1.0 - x.fill[g], Some("imports") => c.econ.imports[g] * c.econ.price[g], Some("exports") => c.econ.exports[g] * c.econ.price[g], _ => x.dem[g] * c.econ.price[g] } };
        v.sort_by(|a, b| key(*b).total_cmp(&key(*a)));
        let mut cats: Vec<&str> = self.d.goods.iter().filter(|g| self.all || g.category != "illegal").map(|g| g.category.as_str()).collect();
        cats.sort_unstable();
        cats.dedup();
        json!({"money": self.money(), "categories": cats.iter().map(|k| json!({"id": k, "name": self.t(&format!("category.{k}"))})).collect::<Vec<_>>(), "goods": v.into_iter().map(|g| self.good_row(g)).collect::<Vec<_>>()})
    }
    pub(crate) fn good(&self) -> Result<Value, String> {
        let g = self.find_good()?;
        if self.secret(g) { return Err("there is no official data on this market".into()); }
        let (c, st) = (self.c(), self.st);
        let x = &c.econ.x;
        let mut v = self.good_row(g);
        v["money"] = self.money();
        let value = |q: f64| q * WEEKS_PER_YEAR * c.econ.price[g];
        let mut users: Vec<(f64, usize)> = self.d.industries.iter().enumerate().filter_map(|(i, n)| n.inputs.iter().any(|u| u.0.i() == g).then(|| (value(st.recipe(self.d, i, &x.intensity, x.gasless).iter().find(|u| u.0 == g).map_or(0.0, |u| u.1) * x.output[i]), i))).filter(|u| u.0 > 0.0).collect();
        users.sort_by(|a, b| b.0.total_cmp(&a.0));
        let industrial: f64 = users.iter().map(|u| u.0).sum();
        let state = x.gov_plan[g] * WEEKS_PER_YEAR;
        let build = x.capex_plan[g] * WEEKS_PER_YEAR;
        v["makers"] = json!(st.makers[g].iter().filter(|(i, _)| x.output[*i] > 0.0).map(|(i, o)| json!({"id": self.d.industries[*i].id, "name": self.ind_name(*i), "value": value(x.output[*i] * x.mix[*i][*o]), "cost_change": x.cost[*i] - 1.0})).collect::<Vec<_>>());
        v["users"] = json!(users.iter().take(8).map(|(a, i)| json!({"id": self.d.industries[*i].id, "name": self.ind_name(*i), "value": a})).collect::<Vec<_>>());
        let split = [("industry", industrial), ("households", (value(x.dem[g]) - industrial - state - build).max(0.0)), ("government", state), ("investment", build)].iter().map(|(k, a)| json!({"id": k, "name": self.t(&format!("use.{k}")), "value": a})).collect::<Vec<_>>();
        v["use"] = json!(split);
        v["suppliers"] = json!(self.suppliers(g, 10));
        v["buyers"] = json!(self.buyers(g, 10));
        v["regions"] = json!(c.regions.iter().map(|r| json!({"id": EntityRef::Region(r.id), "name": self.name(EntityRef::Region(r.id)), "price": r.econ.price[g], "stock_weeks": if st.storable[g] { json!(ratio(r.econ.stock[g], r.econ.demand[g])) } else { Value::Null }})).collect::<Vec<_>>());
        let mut firms: Vec<(f64, &Firm)> = c.firms.iter().filter(|f| !f.bankrupt && st.makers[g].iter().any(|m| m.0 == f.industry.i())).map(|f| (f.revenue_y, f)).collect();
        firms.sort_by(|a, b| b.0.total_cmp(&a.0));
        v["firms"] = json!(firms.iter().take(6).map(|(_, f)| self.firm_row(f)).collect::<Vec<_>>());
        v["measures"] = json!(self.measures(Some(g)));
        Ok(v)
    }
    fn measures(&self, g: Option<usize>) -> Vec<Value> {
        let k = g.map(|g| self.d.goods[g].id.as_str());
        self.c().measures.iter().filter(|m| match &m.op { LawOp::Tariff { good, .. } | LawOp::Embargo { good, .. } => k.is_none() || good.as_deref() == k, LawOp::ExportBan { good, .. } | LawOp::PriceControl { good, .. } | LawOp::GoodLegality { good, .. } => k.is_none_or(|k| k == good), LawOp::Subsidy { .. } => k.is_none(), _ => false }).take(60).map(|m| json!({"op": m.op, "since": m.since, "until": m.until})).collect()
    }
    pub(crate) fn deal(&self, importer: usize, exporter: usize, g: usize) -> f64 {
        let t = &self.w.trade;
        t.shares[importer][g].iter().position(|s| s.0.i() == exporter).and_then(|k| t.plan[importer][g].get(k)).copied().unwrap_or(0.0) as f64 * WEEKS_PER_YEAR * self.usd_price(exporter, g)
    }
    fn usd_price(&self, e: usize, g: usize) -> f64 { let c = &self.w.countries[e]; c.econ.x.pd[g] / c.econ.m.fx * c.econ.x.ex_fill[g] }
    pub(crate) fn suppliers(&self, g: usize, n: usize) -> Vec<Value> {
        let me = self.id.i();
        let mut v: Vec<(f64, CountryId)> = self.w.trade.shares[me][g].iter().map(|s| (self.deal(me, s.0.i(), g), s.0)).filter(|v| v.0 > 0.0).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let sum: f64 = v.iter().map(|v| v.0).sum::<f64>().max(1e-9);
        v.into_iter().take(n).map(|(a, c)| json!({"id": EntityRef::Country(c), "name": self.name(EntityRef::Country(c)), "usd": a, "share": a / sum, "relation": self.w.diplomacy.score(self.id, c)})).collect()
    }
    fn buyers(&self, g: usize, n: usize) -> Vec<Value> {
        let me = self.id.i();
        let mut v: Vec<(f64, CountryId)> = self.w.country_ids().filter(|c| *c != self.id).map(|c| (self.deal(c.i(), me, g), c)).filter(|v| v.0 > 0.0).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let sum: f64 = v.iter().map(|v| v.0).sum::<f64>().max(1e-9);
        v.into_iter().take(n).map(|(a, c)| json!({"id": EntityRef::Country(c), "name": self.name(EntityRef::Country(c)), "usd": a, "share": a / sum, "relation": self.w.diplomacy.score(self.id, c)})).collect()
    }

    fn industry_row(&self, i: usize) -> Value {
        let c = self.c();
        let x = &c.econ.x;
        let (mut cap, mut used, mut workers) = (0.0, 0.0, 0.0);
        for p in c.econ.plants.iter().filter(|p| p.industry.i() == i) { cap += p.capacity; used += p.capacity * p.utilization; workers += p.workers; }
        let a = &x.ind_avg[i];
        json!({
            "id": self.d.industries[i].id, "ref": EntityRef::Industry(self.id, IndustryId(i as u16)), "name": self.ind_name(i), "sector": self.d.industries[i].sector, "output": a.revenue * 12.0, "output_change": ratio(x.output[i], x.output0[i]) - 1.0, "margin": ratio(a.profit(), a.revenue), "profit": a.profit() * 12.0,
            "workers": workers, "load": ratio(used, cap), "cost_change": x.cost[i] - 1.0, "knowhow": x.knowhow[i], "supplied": x.infeed[i], "firms": c.firms.iter().filter(|f| !f.bankrupt && f.industry.i() == i).count(),
        })
    }
    fn industries(&self) -> Value {
        let c = self.c();
        let mut v: Vec<usize> = (0..self.st.ni).filter(|i| (self.all || self.st.sec[*i] != Sec::Illegal) && c.econ.x.output[*i] > 1e-7 && self.p["sector"].as_str().is_none_or(|s| s == self.d.industries[*i].sector)).collect();
        v.sort_by(|a, b| c.econ.x.ind_avg[*b].revenue.total_cmp(&c.econ.x.ind_avg[*a].revenue));
        let mut sectors: Vec<&str> = self.d.industries.iter().filter(|x| self.all || x.sector != "illegal").map(|x| x.sector.as_str()).collect();
        sectors.sort_unstable();
        sectors.dedup();
        json!({"money": self.money(), "sectors": sectors.iter().map(|k| json!({"id": k, "name": self.t(&format!("branch.{k}"))})).collect::<Vec<_>>(), "industries": v.into_iter().map(|i| self.industry_row(i)).collect::<Vec<_>>()})
    }
    fn industry(&self) -> Result<Value, String> {
        let i = self.find_industry(&self.p["industry"])?;
        if self.st.sec[i] == Sec::Illegal && !self.all { return Err("there is no official data on this industry".into()); }
        let c = self.c();
        let x = &c.econ.x;
        let mut v = self.industry_row(i);
        v["money"] = self.money();
        v["year"] = yearly(&x.ind_avg[i]);
        v["inputs"] = json!(self.st.recipe(self.d, i, &x.intensity, x.gasless).into_iter().map(|(g, a)| { json!({"id": self.d.goods[g].id, "name": self.good_name(g), "share": a, "price_change": c.econ.price[g] / x.price0[g].max(1e-9) - 1.0, "shortage": 1.0 - x.fill[g]}) }).collect::<Vec<_>>());
        v["outputs"] = json!(self.d.industries[i].outputs.iter().enumerate().map(|(o, (g, _))| json!({"id": self.d.goods[g.i()].id, "name": self.good_name(g.i()), "share": x.mix[i][o], "price_change": x.pd[g.i()] - 1.0})).collect::<Vec<_>>());
        let mut by = vec![(0.0, 0.0); c.regions.len()];
        for p in c.econ.plants.iter().filter(|p| p.industry.i() == i) { let b = &mut by[p.region as usize]; b.0 += p.capacity * p.utilization * WEEKS_PER_YEAR; b.1 += p.workers; }
        let mut regions: Vec<(usize, (f64, f64))> = by.into_iter().enumerate().filter(|r| r.1.0 > 0.0).collect();
        regions.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        v["regions"] = json!(regions.into_iter().take(12).map(|(r, (q, n))| { let e = EntityRef::Region(c.regions[r].id); json!({"id": e, "name": self.name(e), "output": q, "workers": n}) }).collect::<Vec<_>>());
        let mut firms: Vec<&Firm> = c.firms.iter().filter(|f| !f.bankrupt && f.industry.i() == i).collect();
        firms.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y));
        v["firm_list"] = json!(firms.iter().take(15).map(|f| self.firm_row(f)).collect::<Vec<_>>());
        v["concentration"] = json!(ratio(firms.iter().take(3).map(|f| f.revenue_y).sum(), x.ind_avg[i].revenue * 12.0).min(1.0));
        Ok(v)
    }

    fn firm_row(&self, f: &Firm) -> Value {
        json!({"id": EntityRef::Firm(f.id), "name": f.name, "industry": self.d.industries[f.industry.i()].id, "industry_name": self.ind_name(f.industry.i()), "sector": self.d.industries[f.industry.i()].sector, "ownership": ownership(f.ownership), "ownership_name": self.t(&format!("ownership.{}", ownership(f.ownership))), "region": self.name(EntityRef::Region(f.hq)), "revenue": f.revenue_y, "profit": f.profit_y, "workers": f.workers, "value": act::value(f), "debt": f.debt, "bankrupt": f.bankrupt, "ceo": f.ceo.map(|p| json!({"id": EntityRef::Person(p), "name": self.name(EntityRef::Person(p))}))})
    }
    fn firms(&self) -> Result<Value, String> {
        let c = self.c();
        let ind = if self.p["industry"].is_string() { Some(self.find_industry(&self.p["industry"])?) } else { None };
        let search = self.p["search"].as_str().unwrap_or("").to_lowercase();
        let region = self.p["region"].as_u64().map(|r| RegionId(r as u16)).or(self.p["region"].as_str().and_then(|s| self.d.find_region(s).or(match s.parse() { Ok(EntityRef::Region(r)) => Some(r), _ => None })));
        let local: Option<Vec<FirmId>> = region.and_then(|r| c.regions.iter().position(|x| x.id == r)).map(|r| { let mut v: Vec<FirmId> = c.econ.plants.iter().filter(|p| p.region as usize == r).filter_map(|p| p.owner).collect(); v.sort(); v.dedup(); v });
        let (dead, services) = (self.p["bankrupt"].as_bool().unwrap_or(false), self.p["services"].as_bool().unwrap_or(true));
        let mut v: Vec<&Firm> = c.firms.iter().filter(|f| f.bankrupt == dead && (services || self.d.industries[f.industry.i()].sector != "public") && ind.is_none_or(|i| f.industry.i() == i) && self.p["ownership"].as_str().is_none_or(|o| o == ownership(f.ownership)) && (search.is_empty() || f.name.to_lowercase().contains(&search)) && local.as_ref().is_none_or(|l| l.binary_search(&f.id).is_ok())).collect();
        let key = |f: &Firm| match self.p["sort"].as_str() { Some("profit") => f.profit_y, Some("loss") => -f.profit_y, Some("workers") => f.workers, Some("debt") => f.debt, Some("value") => act::value(f), _ => f.revenue_y };
        v.sort_by(|a, b| key(b).total_cmp(&key(a)).then(a.id.cmp(&b.id)));
        let (skip, take) = (self.p["offset"].as_u64().unwrap_or(0) as usize, self.p["limit"].as_u64().unwrap_or(60).min(300) as usize);
        Ok(json!({"money": self.money(), "total": v.len(), "firms": v.into_iter().skip(skip).take(take).map(|f| self.firm_row(f)).collect::<Vec<_>>()}))
    }
    fn firm(&self, viewer: Viewer) -> Result<Value, String> {
        let id = match &self.p["firm"] { Value::Number(n) => FirmId(n.as_u64().unwrap_or(u64::MAX) as u32), Value::String(s) => match s.parse()? { EntityRef::Firm(f) => f, _ => return Err("this is not a company".into()) }, _ => return Err("choose a company".into()) };
        let c = self.w.countries.get(id.country().i()).ok_or("unknown company")?;
        let f = c.firms.get(id.idx()).ok_or("unknown company")?;
        let q = Q { st: self.st, w: self.w, d: self.d, id: c.id, sees: viewer.sees(c.id), all: self.all, lang: self.lang, p: self.p };
        let me = EntityRef::Firm(id);
        let mut v = q.firm_row(f);
        let i = f.industry.i();
        let mut plants: Vec<&Plant> = c.econ.plants.iter().filter(|p| p.owner == Some(id)).collect();
        plants.sort_by(|a, b| b.capacity.total_cmp(&a.capacity));
        v["country"] = q.entity(EntityRef::Country(c.id));
        v["money"] = q.money();
        v["hq"] = q.entity(EntityRef::Region(f.hq));
        v["year"] = yearly(&f.pnl_avg);
        v["history"] = json!(f.profit_hist);
        v["share_price"] = json!(f.share_price);
        v["cash"] = if q.sees || f.ownership == Ownership::Listed { json!(c.econ.ledger.balance(f.acc)) } else { Value::Null };
        v["board"] = json!(self.w.minds.board(id, self.w.date).filter(|b| b.pace != 1.0 && (q.sees || f.ownership == Ownership::Listed)).map(|b| json!({"pace": b.pace, "until": b.until})));
        v["hidden"] = if q.all { json!(f.hidden) } else { Value::Null };
        v["market_share"] = json!(ratio(f.revenue_y, c.econ.x.ind_avg[i].revenue * 12.0).min(1.0));
        v["plants"] = json!(plants.iter().map(|p| { let r = EntityRef::Region(c.regions[p.region as usize].id); json!({"region": r, "name": q.name(r), "output": p.capacity * p.utilization * WEEKS_PER_YEAR, "load": p.utilization, "workers": p.workers, "profit": p.profit * WEEKS_PER_YEAR}) }).collect::<Vec<_>>());
        let mut left = 1.0;
        let mut owners: Vec<Value> = f.owners.iter().filter(|o| q.all || !matches!(o.0, EntityRef::Gang(_))).map(|(o, s)| { left -= s; json!({"id": o, "name": q.name(*o), "share": s}) }).collect();
        if left > 0.01 { owners.push(json!({"id": null, "name": q.t(if f.ownership == Ownership::Listed { "owner.market" } else { "owner.private" }), "share": left})); }
        v["owners"] = json!(owners);
        v["owns"] = json!(self.w.countries.iter().flat_map(|c| c.firms.iter()).filter(|x| !x.bankrupt).filter_map(|x| x.owners.iter().find(|o| o.0 == me).map(|o| json!({"id": EntityRef::Firm(x.id), "name": x.name, "country": q.name(EntityRef::Country(x.id.country())), "share": o.1}))).collect::<Vec<_>>());
        v["people"] = json!(self.w.ties.dependents(me).filter(|t| q.all || !t.hidden || viewer.country.is_some_and(|c| t.known_to.contains(&c))).filter(|t| matches!(t.from, EntityRef::Person(_))).take(20).map(|t| json!({"id": t.from, "name": q.name(t.from), "kind": t.kind, "strength": t.strength})).collect::<Vec<_>>());
        v["contracts"] = json!(self.w.network.projects.iter().filter(|p| p.contractor == Some(id)).map(|p| q.project_row(p)).collect::<Vec<_>>());
        v["news"] = json!(self.w.events.iter().rev().filter(|e| e.entities.contains(&me) && (q.all || viewer.country.is_none_or(|c| e.visible_to(c)))).take(8).map(|e| json!({"date": e.date, "title": self.w.render(self.d, self.lang, &format!("event.{}.title", e.key), &e.args)})).collect::<Vec<_>>());
        Ok(v)
    }

    fn trade(&self) -> Result<Value, String> {
        let (me, c, w) = (self.id.i(), self.c(), self.w);
        let partner = pick(self.d, w, &self.p["partner"])?;
        let legal: Vec<usize> = (0..self.st.ng).filter(|g| !self.st.illegal[*g]).collect();
        if let Some(o) = partner {
            let k = o.i();
            let side = |a: usize, b: usize| { let mut v: Vec<(f64, usize)> = legal.iter().map(|g| (self.deal(a, b, *g), *g)).filter(|v| v.0 > 0.01).collect(); v.sort_by(|x, y| y.0.total_cmp(&x.0)); v.into_iter().take(25).map(|(a, g)| json!({"id": self.d.goods[g].id, "name": self.good_name(g), "usd": a})).collect::<Vec<_>>() };
            return Ok(json!({"partner": self.entity(EntityRef::Country(o)), "relation": w.diplomacy.score(self.id, o), "imports_usd": w.trade.flow[me][k], "exports_usd": w.trade.flow[k][me], "imports": side(me, k), "exports": side(k, me), "contracts": self.contracts(Some(o)), "measures": self.against(o)}));
        }
        let mut list: Vec<(f64, usize)> = (0..w.countries.len()).filter(|k| *k != me).map(|k| ((w.trade.flow[me][k] + w.trade.flow[k][me]) as f64, k)).filter(|v| v.0 > 0.0).collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        let goods: Vec<Value> = { let mut v: Vec<(f64, usize)> = legal.iter().map(|g| ((c.econ.imports[*g] + c.econ.exports[*g]) * c.econ.price[*g], *g)).filter(|v| v.0 > 0.0).collect(); v.sort_by(|a, b| b.0.total_cmp(&a.0)); v.into_iter().take(40).map(|(_, g)| json!({"id": self.d.goods[g].id, "name": self.good_name(g), "imports_usd": c.econ.imports[g] * c.econ.price[g] * WEEKS_PER_YEAR / c.econ.m.fx, "exports_usd": c.econ.exports[g] * c.econ.price[g] * WEEKS_PER_YEAR / c.econ.m.fx, "import_share": ratio(c.econ.imports[g], c.econ.supply[g]).min(1.0)})).collect() };
        let mut risk: Vec<(f64, usize, CountryId, f64)> = legal.iter().filter(|g| c.econ.x.mu[**g] > 0.25 && c.econ.x.dem[**g] * c.econ.price[**g] * WEEKS_PER_YEAR > 0.0003 * c.econ.m.gdp).filter_map(|g| { let s = self.w.trade.shares[me][*g].iter().max_by(|a, b| a.1.total_cmp(&b.1))?; let k = c.econ.x.mu[*g] * s.1 as f64; let vital = if self.st.energy[*g] || self.st.food[*g] { 2.0 } else { 1.0 }; Some((k * vital * (1.0 - w.diplomacy.score(self.id, s.0) / 150.0) * (c.econ.x.dem[*g] * c.econ.price[*g] * WEEKS_PER_YEAR / c.econ.m.gdp).sqrt(), *g, s.0, k)) }).collect();
        risk.sort_by(|a, b| b.0.total_cmp(&a.0));
        let sum = |a: bool| (0..w.countries.len()).map(|k| if a { w.trade.flow[k][me] } else { w.trade.flow[me][k] } as f64).sum::<f64>();
        Ok(json!({
            "exports_usd": sum(true), "imports_usd": sum(false), "exports_gdp": ratio(c.econ.m.exports, c.econ.m.gdp), "imports_gdp": ratio(c.econ.m.imports, c.econ.m.gdp),
            "partners": list.into_iter().take(40).map(|(_, k)| { let o = CountryId(k as u16); json!({"id": EntityRef::Country(o), "name": self.name(EntityRef::Country(o)), "imports_usd": w.trade.flow[me][k], "exports_usd": w.trade.flow[k][me], "relation": w.diplomacy.score(self.id, o), "free_trade": c.in_bloc("EU") && w.country(o).in_bloc("EU") || w.diplomacy.treaty(self.id, o, TreatyKind::FreeTrade) || w.diplomacy.treaty(self.id, o, TreatyKind::CustomsUnion), "measures": self.against(o).len()}) }).collect::<Vec<_>>(),
            "goods": goods, "dependencies": risk.into_iter().take(12).map(|(_, g, o, k)| json!({"id": self.d.goods[g].id, "name": self.good_name(g), "supplier": self.entity(EntityRef::Country(o)), "share": k, "relation": w.diplomacy.score(self.id, o)})).collect::<Vec<_>>(),
            "contracts": self.contracts(None), "measures": self.measures(None),
        }))
    }
    fn contracts(&self, o: Option<CountryId>) -> Vec<Value> { self.w.trade.contracts.iter().filter(|k| (k.from == self.id || k.to == self.id) && o.is_none_or(|o| k.from == o || k.to == o)).map(|k| json!({"from": self.entity(EntityRef::Country(k.from)), "to": self.entity(EntityRef::Country(k.to)), "good": self.d.goods[k.good.i()].id, "name": self.good_name(k.good.i()), "usd": k.weekly * k.price * WEEKS_PER_YEAR, "price": k.price, "until": k.until})).collect() }
    fn against(&self, o: CountryId) -> Vec<Value> {
        let hit = |a: CountryId, b: CountryId, ours: bool| -> Vec<Value> { let iso = &self.w.country(b).iso3; self.w.country(a).measures.iter().filter(|m| match &m.op { LawOp::Tariff { country: Some(k), .. } | LawOp::Embargo { country: k, .. } => k == iso, _ => false }).map(|m| json!({"ours": ours, "op": m.op, "since": m.since})).collect() };
        let mut v = hit(self.id, o, true);
        v.extend(hit(o, self.id, false));
        v
    }

    fn finance(&self) -> Value {
        let c = self.c();
        let (e, m, x) = (&c.econ, &c.econ.m, &c.econ.x);
        let assets = e.loans + 0.15 * x.bonds.bank;
        let need = (c.policies[self.st.p.bank_capital].max(0.04) * assets).max(1e-9);
        let firm_debt: f64 = c.firms.iter().filter(|f| !f.bankrupt).map(|f| f.debt).sum();
        let small: f64 = c.regions.iter().map(|r| r.econ.small_debt).sum();
        let deposits: f64 = c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| e.ledger.balance(g.acc)).sum();
        let mut listed: Vec<&Firm> = c.firms.iter().filter(|f| !f.bankrupt && if c.market.list.is_empty() { f.ownership == Ownership::Listed } else { c.market.of(f.id.idx()).is_some() }).collect();
        listed.sort_by(|a, b| act::value(b).total_cmp(&act::value(a)));
        let zone: Vec<Value> = self.w.countries.iter().filter(|o| o.id != c.id && o.currency.code == c.currency.code).map(|o| self.entity(EntityRef::Country(o.id))).collect();
        let (held, paid, sides) = (crate::books::by_holder(&x.bonds, x.books.via), crate::books::by_holder(&crate::books::interest(&x.books), x.books.via), crate::books::by_side(&crate::books::year(&x.books)));
        let span = x.books.years.len();
        json!({
            "money": self.money(),
            "central_bank": {"policy_rate": m.policy_rate, "real_rate": m.policy_rate - x.expected, "neutral_rate": x.neutral + x.lesson, "target": c.policies[self.st.p.inflation_target], "path": crate::money::aim(&self.st, c), "independence": c.policies[self.st.p.cb_independence], "expected_inflation": x.expected, "reserves_usd": m.reserves, "reserve_months": ratio(m.reserves, m.imports / m.fx / 12.0), "printed": x.printed, "zone": zone},
            "currency": {"code": c.currency.code, "name": if self.lang == "pl" { &c.currency.name_pl } else { &c.currency.name_en }, "per_usd": c.currency.per_usd * m.fx, "change": m.fx - 1.0, "capital_inflow_usd": self.l().capital_in / m.fx * 12.0, "foreign_assets_usd": crate::books::claims(&c.econ)},
            "bonds": {"debt": m.debt, "debt_gdp": ratio(m.debt, m.gdp), "yield": m.bond_yield, "average_yield": crate::state::debt_rate(&self.st.debt, x), "spread": self.l().spread, "funding": x.funding, "default_months": x.default_months, "holders": crate::books::HOLDERS.iter().zip(held).zip(paid).map(|((k, v), i)| json!({"id": k, "name": self.t(&format!("holder.{k}")), "value": v, "share": ratio(v, m.debt), "interest": i})).collect::<Vec<_>>(), "returned": x.budget.revenue.iter().find(|i| i.key == "central_bank_profit").map_or(0.0, |i| i.year)},
            "balances": {"months": x.books.past.len(), "since": self.w.date.0 - span as i32 + 1, "sides": crate::books::SIDES.iter().zip(sides).map(|(k, v)| json!({"id": k, "name": self.t(&format!("side.{k}")), "value": v, "share": ratio(v, m.gdp)})).collect::<Vec<_>>(), "history": {"state": x.books.years.iter().map(|y| y[0]).collect::<Vec<_>>(), "private": x.books.years.iter().map(|y| y[1]).collect::<Vec<_>>(), "abroad": x.books.years.iter().map(|y| y[2]).collect::<Vec<_>>()}},
            "banks": {"equity": e.bank_equity, "required": need, "health": e.bank_equity / need, "loans": e.loans, "bad_loans": e.bad_loans, "bad_share": ratio(e.bad_loans, e.loans), "deposits": deposits, "loan_rate": m.loan_rate, "credit": x.credit, "panic": x.panic, "firm_debt": firm_debt, "small_debt": small, "household_debt": x.hh_loans},
            "closed": self.closed(),
            "stocks": {"index": m.stock_index, "value": listed.iter().map(|f| act::value(f)).sum::<f64>(), "top": listed.iter().take(12).map(|f| self.firm_row(f)).collect::<Vec<_>>()},
        })
    }

    fn closed(&self) -> serde_json::Map<String, Value> {
        crate::bank::SOVEREIGN.iter().filter_map(|a| Some((format!("economy.{a}"), json!(self.t(crate::bank::closed(self.st, self.w, self.c(), a)?))))).collect()
    }

    fn monetary(&self) -> Value {
        let c = self.c();
        let (m, x, cur, late, st) = (&c.econ.m, &c.econ.x, &c.econ.x.cur, &self.l().cur, self.st);
        let y = m.gdp.max(1e-9);
        let usd = |v: f64| if self.sees { v } else { let k = 10f64.powf(v.abs().max(1e-9).log10().floor() - 1.0); (v / k).round() * k };
        let reasons: Vec<Value> = late.reasons.iter().filter(|r| r.1.abs() > 2e-4).map(|(k, v)| json!({"text": self.t(k), "value": v})).collect();
        let ways: Vec<Value> = [("float", ""), ("managed", ""), ("peg", "USD"), ("peg", "EUR"), ("board", "USD"), ("board", "EUR"), ("adopted", "USD"), ("adopted", "EUR"), ("union", "EUR")].iter().filter_map(|(k, a)| {
            let w = crate::bank::way(st, self.w, self.id, money::parse_regime(k)?, if a.is_empty() { "USD" } else { a });
            if w.hurdles.contains(&"blocked.regime_same") { return None; }
            let list: Vec<String> = w.hurdles.iter().map(|h| self.t(h)).collect();
            Some(json!({"regime": k, "name": self.t(&format!("regime.{k}")), "about": self.t(&format!("regime.{k}.desc")), "anchor": if a.is_empty() { Value::Null } else { json!(a) }, "months": w.months, "capital": w.capital, "error": list.first(), "hurdles": list}))
        }).collect();
        let series = |k: usize| cur.history.iter().map(|h| h[k]).collect::<Vec<_>>();
        let governor = late.governor.filter(|p| p.i() < self.w.people.len());
        let stance = if late.hawk > 0.2 { "hawk" } else if late.hawk < -0.2 { "dove" } else { "centrist" };
        let members: Vec<Value> = self.w.countries.iter().filter(|o| o.id != c.id && o.currency.code == c.currency.code).map(|o| self.entity(EntityRef::Country(o.id))).collect();
        json!({
            "money": self.money(),
            "closed": self.closed(),
            "regime": {"id": money::regime_id(cur.regime), "name": self.t(&format!("regime.{}", money::regime_id(cur.regime))), "about": self.t(&format!("regime.{}.desc", money::regime_id(cur.regime))), "anchor": if money::fixed(cur.regime) || cur.regime == FxRegime::Adopted { json!(cur.anchor) } else { Value::Null }, "band": cur.band, "parity": if cur.parity > 0.0 { json!(c.currency.per_usd * cur.parity) } else { Value::Null }, "since": cur.since, "pressure": late.threat, "street": late.street, "overvalued": late.gap, "defence": late.cover, "members": members,
                "moving": cur.moving.as_ref().map(|v| json!({"to": money::regime_id(v.to), "name": self.t(&format!("regime.{}", money::regime_id(v.to))), "anchor": v.anchor, "ready": v.ready}))},
            "currency": {"code": c.currency.code, "name": if self.lang == "pl" { &c.currency.name_pl } else { &c.currency.name_en }, "per_usd": c.currency.per_usd * m.fx, "change": m.fx - 1.0},
            "reserves": {"usd": usd(m.reserves), "usable_usd": usd(money::usable(c)), "frozen_usd": usd(cur.frozen), "months": money::months_of_imports(c), "assets": money::ASSETS.iter().enumerate().map(|(k, a)| json!({"id": a, "name": self.t(&format!("asset.{a}")), "usd": usd(cur.assets[k]), "share": ratio(cur.assets[k], m.reserves), "frozen": cur.blocked[k]})).collect::<Vec<_>>(), "intervention_usd": if self.sees && cur.intervene_left > 0 { json!({"monthly": cur.intervene, "months": cur.intervene_left, "quiet": cur.quiet}) } else { Value::Null },
                "swaps": cur.swaps.iter().map(|s| json!({"id": EntityRef::Country(s.from), "name": self.name(EntityRef::Country(s.from)), "usd": s.usd, "until": s.until})).collect::<Vec<_>>(),
                "credits": x.credits.iter().map(|k| json!({"kind": k.kind, "total_usd": k.total, "drawn_usd": k.drawn, "owed_usd": k.owed, "rate": k.rate, "since": k.since, "senior": k.senior, "missed": k.missed, "repay_from": k.since.plus(k.grace)})).collect::<Vec<_>>()},
            "bank": {"policy_rate": m.policy_rate, "next_rate": late.next, "reasons": reasons, "ordered": cur.forced.is_some(), "ordered_months": if cur.forced.is_some() { cur.forced_left } else { 0 }, "target": c.policies[st.p.inflation_target], "inflation": m.inflation, "expected_inflation": x.expected, "independence": c.policies[st.p.cb_independence], "real_independence": money::effective_independence(st, c), "credibility": cur.credibility, "pressure": cur.lean,
                "governor": governor.map(|p| json!({"id": EntityRef::Person(p), "name": self.name(EntityRef::Person(p)), "stance": stance, "stance_name": self.t(&format!("stance.{stance}")), "hawk": late.hawk, "loyalty": if self.sees { json!(late.loyal) } else { Value::Null }})),
                "promise": cur.guide_until.map(|d| json!({"direction": if cur.guide < 0.0 { "lower" } else if cur.guide > 0.0 { "higher" } else { "steady" }, "until": d}))},
            "balance_sheet": {"bonds": x.bonds.central, "bonds_gdp": ratio(x.bonds.central, y), "reserves": m.reserves * m.fx, "printed": x.printed, "program_gdp": if cur.qe_left > 0 { cur.qe } else { cur.auto }, "program_months": cur.qe_left, "reserve_requirement": c.policies[st.p.reserve_requirement]},
            "trust": {"foreign_savings": cur.dollar.max(0.0), "foreign_debt": cur.fx_debt, "debt_change": late.debt_gain, "flight_month": late.flight, "deposit_freeze": cur.freeze, "digital": c.policies[st.p.digital_currency]},
            "regimes": ways,
            "history": {"fx": series(0), "policy_rate": series(1), "inflation": series(2), "reserves_usd": cur.history.iter().map(|h| usd(h[3])).collect::<Vec<_>>()},
        })
    }

    fn housing(&self) -> Value {
        let c = self.c();
        let (m, x, st) = (&c.econ.m, &c.econ.x, self.st);
        let h = &x.homes;
        let sum = |f: &dyn Fn(&Region) -> f64| c.regions.iter().map(f).sum::<f64>();
        let count = sum(&|r| r.econ.home.count).max(1e-9);
        let worth = sum(&crate::housing::worth);
        let loans = crate::housing::mortgages(c);
        let price = crate::housing::price(c);
        let income: f64 = sum(&|r| r.econ.steady.iter().map(|v| v.max(0.0)).sum::<f64>()) * 12.0;
        let change = |n: usize| h.history.len().checked_sub(n + 1).map_or(0.0, |i| price / h.history[i][0].max(1e-9) - 1.0);
        let rent = c.econ.price[st.id.housing] / x.price0[st.id.housing].max(1e-9);
        let tools: Vec<Value> = [st.p.down_payment, st.p.debt_service_limit, st.p.down_payment_guarantee, st.p.mortgage_subsidy, st.p.vacancy_tax, st.p.spend_housing].iter().map(|p| { let d = &self.d.policies[*p]; json!({"id": d.id, "name": if self.lang == "pl" { &d.name_pl } else { &d.name_en }, "value": c.policies[*p], "min": d.min, "max": d.max}) }).collect();
        let regions: Vec<Value> = c.regions.iter().filter(|r| r.econ.home.count > 0.0).map(|r| { let q = &r.econ.home; let new = &self.w.late().region(r.id).econ.home; let n = r.pop.total().max(1e-9); json!({"id": EntityRef::Region(r.id), "name": self.name(EntityRef::Region(r.id)), "flats": q.count, "building": q.pipeline.iter().sum::<f64>(), "finished": new.done, "started": new.started, "price": q.price * q.base, "price_index": q.price, "price_change": (12.0 * q.step).exp_m1(), "expected": q.hope, "price_income": q.price * q.base / (r.econ.steady.iter().map(|v| v.max(0.0)).sum::<f64>() * 12.0 / n * 2.4).max(1e-9), "mortgages": q.loans.iter().sum::<f64>(), "loan_to_value": ratio(q.loans.iter().sum::<f64>(), q.count * q.price * q.base), "default_rate": q.distress, "quality": r.econ.housing, "rent": r.econ.price[st.id.housing] / x.price0[st.id.housing].max(1e-9)}) }).collect();
        json!({
            "money": self.money(),
            "flats": count, "building": sum(&|r| r.econ.home.pipeline.iter().sum::<f64>()), "started_month": sum(&|r| self.w.late().region(r.id).econ.home.started), "finished_month": sum(&|r| self.w.late().region(r.id).econ.home.done), "delay_months": crate::housing::DELAY,
            "price": worth / count, "price_index": price, "month_change": change(1), "year_change": change(12), "real_index": price / m.cpi.max(1e-9), "rent_index": rent, "price_rent": price / rent.max(1e-9), "price_income": worth / count / (income / c.population().max(1e-9) * 2.4).max(1e-9), "value": worth,
            "mortgages": {"debt": loans, "debt_gdp": ratio(loans, m.gdp), "loan_to_value": ratio(loans, worth), "new_month": self.l().homes.lent, "fixed_rate": crate::housing::fixed_rate(c), "variable_rate": m.loan_rate, "average_rate": h.fixed * mean_rate(c) + (1.0 - h.fixed) * m.loan_rate, "fixed_share": h.fixed, "default_rate": ratio(sum(&|r| r.econ.home.distress * r.econ.home.loans.iter().sum::<f64>()), loans), "losses_year": h.lost, "consumer_debt": x.hh_loans - loans},
            "owners": h.owners, "caution": h.fear, "tools": tools, "regions": regions,
            "history": {"price": h.history.iter().map(|v| v[0]).collect::<Vec<_>>(), "real_price": h.history.iter().map(|v| v[1]).collect::<Vec<_>>()},
        })
    }

    fn shadow(&self) -> Value {
        let c = self.c();
        let (x, st) = (&c.econ.x, self.st);
        let s = &x.shadow;
        let blur = |v: f64| if self.all { v } else { let k = 10f64.powf(v.abs().max(1e-12).log10().floor()); (v / k * 2.0).round() * k / 2.0 };
        let mut v = json!({
            "money": self.money(), "share": c.econ.m.shadow_share, "undeclared_work": s.undeclared, "lost_taxes": blur(crate::own::gap(c).iter().sum()), "lost_parts": crate::own::gap(c).map(blur), "informal_work": crate::own::informal(c), "own_farms": crate::own::share(c)[0], "own_trade": crate::own::share(c)[1], "unrecorded": blur(c.econ.m.shadow_share * c.econ.m.gdp), "organized": s.organized, "transit": s.transit, "interdiction": s.interdiction, "estimate": !self.all,
        });
        v["black_market"] = json!((0..st.ng).filter(|g| s.black_market.get(*g).is_some_and(|q| *q > 0.0)).map(|g| json!({"id": self.d.goods[g].id, "name": self.good_name(g), "value": blur(s.black_market[g] * c.econ.price[g] * WEEKS_PER_YEAR)})).collect::<Vec<_>>());
        if self.sees {
            v["markets"] = json!((0..st.ng).filter(|g| st.illegal[*g]).map(|g| json!({"id": self.d.goods[g].id, "name": self.good_name(g), "street_value": blur(x.dem[g] * c.econ.price[g] * (1.0 + s.markup[g]) * WEEKS_PER_YEAR), "exports": blur(c.econ.exports[g] * c.econ.price[g] * WEEKS_PER_YEAR), "imports": blur(c.econ.imports[g] * c.econ.price[g] * WEEKS_PER_YEAR), "markup": s.markup[g], "sources": self.suppliers(g, 4)})).collect::<Vec<_>>());
            v["laundered"] = json!(blur(self.l().shadow.laundered * 12.0));
            v["bribes"] = json!(blur(self.l().shadow.bribes * 12.0));
        }
        let mut gangs: Vec<(f64, &Gang)> = self.w.gangs.iter().filter_map(|g| g.presence.iter().find(|p| p.0 == c.id).map(|p| (p.1 * g.power, g))).collect();
        gangs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
        v["gangs"] = json!(gangs.into_iter().take(if self.sees { 12 } else { 4 }).map(|(k, g)| {
            let mut r = json!({"id": EntityRef::Gang(g.id), "name": self.name(EntityRef::Gang(g.id)), "home": self.entity(EntityRef::Country(g.home)), "influence": (k * 20.0).round() / 20.0, "power": (g.power * 20.0).round() / 20.0, "heat": g.heat, "goods": g.goods.iter().map(|x| json!({"id": self.d.goods[x.i()].id, "name": self.good_name(x.i())})).collect::<Vec<_>>()});
            if self.sees { r["revenue"] = json!(blur(self.w.late().gangs[g.id.0 as usize].revenue * 12.0 / self.w.country(g.home).econ.m.fx)); }
            if self.all { r["fronts"] = json!(g.fronts.iter().map(|f| self.entity(EntityRef::Firm(*f))).collect::<Vec<_>>()); r["presence"] = json!(g.presence.iter().map(|(c, p)| json!({"id": EntityRef::Country(*c), "name": self.name(EntityRef::Country(*c)), "share": p})).collect::<Vec<_>>()); }
            r
        }).collect::<Vec<_>>());
        v
    }

    fn crypto(&self, viewer: Viewer) -> Value {
        let (c, x) = (self.c(), &self.c().econ.x);
        let late = self.w.late();
        let coins: Vec<Value> = self.w.crypto.iter().enumerate().map(|(i, k)| {
            let mine = k.holdings.iter().find(|h| h.0 == EntityRef::Country(self.id)).map_or(0.0, |h| h.1);
            let past = |n: usize| k.history.len().checked_sub(n + 1).map_or(0.0, |i| k.price / (k.history[i] as f64).max(1e-9) - 1.0);
            let holders: Vec<Value> = k.holdings.iter().filter(|h| match h.0 { EntityRef::Country(c) => viewer.sees(c), EntityRef::Gang(_) | EntityRef::Person(_) => viewer.omniscient, _ => true }).map(|h| json!({"id": h.0, "name": self.name(h.0), "amount": h.1, "usd": h.1 * k.price, "share": h.1 / k.supply.max(1e-9)})).collect();
            json!({"code": k.code, "name": k.name, "price": k.price, "month_change": self.flow(past(1)), "year_change": self.flow(past(12)), "supply": k.supply, "market_usd": k.supply * k.price, "trust": k.trust, "privacy": k.privacy, "mined": k.proof_of_work > 0.0, "mining_usd": late.crypto.get(i).map_or(0.0, |k| k.mining) * 12.0, "history": k.history, "ours": if self.sees { json!({"amount": mine, "usd": mine * k.price}) } else { Value::Null }, "holders": holders})
        }).collect();
        let mut miners: Vec<(f64, CountryId)> = late.countries.iter().map(|c| (c.econ.x.mining * c.econ.x.gwh * WEEKS_PER_YEAR / 1000.0, c.id)).filter(|v| v.0 > 0.01).collect();
        miners.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let total: f64 = miners.iter().map(|m| m.0).sum::<f64>().max(1e-9);
        json!({"coins": coins, "policy": c.policies[self.st.p.crypto_policy], "miners": miners.iter().take(12).map(|(q, c)| json!({"id": EntityRef::Country(*c), "name": self.name(EntityRef::Country(*c)), "twh": q, "share": q / total})).collect::<Vec<_>>(), "state_mining": if self.sees { json!({"budget_gdp": x.state_mining, "coin": self.w.crypto.get(x.state_coin as usize).map(|k| k.code.clone())}) } else { Value::Null }})
    }

    fn project_row(&self, p: &Project) -> Value {
        let id = act::kind_id(p.kind);
        let n = self.w.network.projects.iter().position(|x| std::ptr::eq(x, p));
        let left = ((1.0 - p.progress) * p.months as f64).ceil();
        json!({"index": n, "kind": id, "name": self.t(&format!("project.{id}")), "industry": act::kind_industry(p.kind).map(|i| self.ind_name(i.i())), "owner": self.entity(EntityRef::Country(p.owner)), "region": self.entity(EntityRef::Region(p.region)), "to": p.to.map(|t| self.entity(EntityRef::Region(RegionId(t)))), "size": p.size, "unit": self.t(&format!("unit.{}", act::limits(id).3)), "cost": p.cost, "spent": p.spent, "progress": p.progress, "started": p.started, "months_left": if p.done || p.cancelled { 0.0 } else { left }, "contractor": p.contractor.map(|f| self.entity(EntityRef::Firm(f))), "done": p.done, "cancelled": p.cancelled})
    }
    fn projects(&self) -> Value {
        let list = |done: bool| self.w.network.projects.iter().rev().filter(|p| p.owner == self.id && (p.done || p.cancelled) == done).take(60).map(|p| self.project_row(p)).collect::<Vec<_>>();
        json!({"money": self.money(), "active": list(false), "finished": list(true)})
    }
    fn kinds(&self) -> Result<Value, String> {
        let c = self.c();
        let region = match &self.p["region"] { Value::Number(n) => RegionId(n.as_u64().unwrap_or(0) as u16), Value::String(s) if !s.is_empty() => self.d.find_region(s).or(match s.parse() { Ok(EntityRef::Region(r)) => Some(r), _ => None }).ok_or("unknown region")?, _ => c.capital };
        let slot = c.regions.iter().find(|r| r.id == region).ok_or("this is not our region")?;
        let near = self.w.network.edges.iter().filter(|e| matches!(e.mode, Mode::Road | Mode::Rail) && (e.a == region.0 || e.b == region.0)).map(|e| if e.a == region.0 { e.b } else { e.a }).find(|n| *n < self.w.network.regions).map(RegionId);
        let builders = { let mut v: Vec<&Firm> = c.firms.iter().filter(|f| !f.bankrupt && f.industry.i() == self.st.id.i_construction).collect(); v.sort_by(|a, b| b.workers.total_cmp(&a.workers)); v.iter().take(8).map(|f| self.firm_row(f)).collect::<Vec<_>>() };
        let kinds: Vec<Value> = act::KINDS.iter().map(|id| {
            let (lo, hi, std, unit) = act::limits(id);
            let link = matches!(*id, "pipeline_oil" | "pipeline_gas" | "power_line");
            let try_plan = |i: Option<IndustryId>| act::plan(self.st, self.d, self.w, self.id, id, region, if link { near } else { None }, i, None);
            let quote = |r: Result<act::Plan, String>| match r { Ok(p) => json!({"cost": p.cost, "months": p.months}), Err(e) => json!({"error": e}) };
            let options: Vec<Value> = match *id { "power_plant" => self.st.id.power.iter().map(|i| { let mut v = quote(try_plan(Some(IndustryId(*i as u16)))); v["id"] = json!(self.d.industries[*i].id); v["name"] = json!(self.ind_name(*i)); v }).collect(), _ => vec![] };
            let mut v = json!({"id": id, "name": self.t(&format!("project.{id}")), "about": self.t(&format!("project.{id}.desc")), "min": lo, "max": hi, "size": std, "unit": self.t(&format!("unit.{unit}")), "to": if link { "required" } else if matches!(*id, "road" | "rail") { "optional" } else { "none" }, "industry": matches!(*id, "power_plant" | "factory"), "options": options});
            let q = quote(try_plan(if *id == "factory" { self.d.find_industry("machinery_ind") } else { None }));
            for (k, x) in q.as_object().into_iter().flatten() { v[k] = x.clone(); }
            v
        }).collect();
        Ok(json!({"money": self.money(), "region": self.entity(EntityRef::Region(slot.id)), "kinds": kinds, "contractors": builders}))
    }

    fn energy(&self) -> Value {
        let (c, st) = (self.c(), self.st);
        let x = &c.econ.x;
        let twh = |q: f64| q * x.gwh * WEEKS_PER_YEAR / 1000.0;
        let gas = |q: f64| q * crate::calib::gwh_gas(self.d) * WEEKS_PER_YEAR / 1000.0;
        let el = st.id.electricity;
        let total: f64 = st.id.power.iter().map(|i| x.output[*i]).sum::<f64>().max(1e-12);
        json!({
            "security": c.econ.m.energy_security,
            "electricity": {"demand_twh": twh(x.dem[el]), "output_twh": twh(total), "imports_twh": twh(c.econ.imports[el]), "exports_twh": twh(c.econ.exports[el]), "price_change": c.econ.price[el] / x.price0[el].max(1e-9) - 1.0, "shortage": 1.0 - x.fill[el], "crypto_twh": twh(self.l().mining),
                "sources": st.id.power.iter().map(|i| { let cap: f64 = c.econ.plants.iter().filter(|p| p.industry.i() == *i).map(|p| p.capacity).sum(); json!({"id": self.d.industries[*i].id, "name": self.ind_name(*i), "twh": twh(x.output[*i]), "share": x.output[*i] / total, "load": ratio(x.output[*i], cap), "cost_change": x.cost[*i] - 1.0}) }).collect::<Vec<_>>(), "partners": self.suppliers(el, 6)},
            "gas": {"demand_twh": gas(x.dem[st.id.gas]), "import_share": ratio(c.econ.imports[st.id.gas], c.econ.supply[st.id.gas]).min(1.0), "price_change": c.econ.price[st.id.gas] / x.price0[st.id.gas].max(1e-9) - 1.0, "shortage": 1.0 - x.fill[st.id.gas], "lng_need_twh": gas(x.lng_need[0]), "lng_capacity_twh": gas(x.lng_in), "suppliers": self.gas_links()},
            "oil": {"import_share": ratio(c.econ.imports[st.id.crude], c.econ.supply[st.id.crude]).min(1.0), "shortage": 1.0 - x.fill[st.id.crude], "price_change": c.econ.price[st.id.crude] / x.price0[st.id.crude].max(1e-9) - 1.0, "suppliers": self.suppliers(st.id.crude, 8)},
            "reserves": if self.sees { { let list: Vec<Value> = [st.id.crude, st.id.gas, st.id.coal, st.id.motor].iter().map(|g| json!({"id": self.d.goods[*g].id, "name": self.good_name(*g), "weeks": ratio(c.econ.reserves[*g], x.dem[*g]), "planned": x.reserve_plan.iter().find(|r| r.0.i() == *g).map_or(0.0, |r| ratio(r.1, x.dem[*g]))})).collect(); json!(list) } } else { Value::Null },
        })
    }
    fn gas_links(&self) -> Vec<Value> {
        let g = self.st.id.gas;
        self.suppliers(g, 8).into_iter().map(|mut v| {
            if let Some(Ok(EntityRef::Country(from))) = v["id"].as_str().map(str::parse) { let way = crate::trade::way(self.st, self.w, from, self.id, g); v["open"] = json!(way.open); v["lng"] = json!(way.lng); }
            v
        }).collect()
    }

    fn regions(&self) -> Value {
        let c = self.c();
        let total: f64 = c.regions.iter().map(|r| r.econ.gdp_y).sum::<f64>().max(1e-9);
        json!({"money": self.money(), "regions": c.regions.iter().enumerate().map(|(n, r)| {
            let e = &r.econ;
            let mut top: Vec<(f64, usize)> = c.econ.plants.iter().filter(|p| p.region as usize == n && self.st.sec[p.industry.i()] != Sec::Illegal).fold(std::collections::BTreeMap::<usize, f64>::new(), |mut m, p| { *m.entry(p.industry.i()).or_default() += p.workers; m }).into_iter().map(|(i, v)| (v, i)).collect();
            top.sort_by(|a, b| b.0.total_cmp(&a.0));
            json!({"id": EntityRef::Region(r.id), "name": self.name(EntityRef::Region(r.id)), "gdp": e.gdp_y, "share": e.gdp_y / total, "per_person_usd": e.gdp_y / c.econ.m.fx / r.pop.total().max(1e-9) * 1000.0, "unemployment": e.unemployment, "employed": e.employed, "own_farms": e.own.people[0], "own_trade": e.own.people[1], "transport": e.transport, "power": e.power, "digital": e.digital, "housing": e.housing, "damage": r.damage, "occupied_by": r.occupied_by.map(|o| self.entity(EntityRef::Country(o))), "seized": self.seized(r.id, &top), "industries": top.iter().take(5).map(|(v, i)| json!({"id": self.d.industries[*i].id, "name": self.ind_name(*i), "workers": v})).collect::<Vec<_>>()})
        }).collect::<Vec<_>>()})
    }
    fn upkeep(&self) -> Value {
        let c = self.c();
        let u = &c.econ.x.upkeep;
        if !u.ready { return Value::Null; }
        let r = upkeep_rules(self.d);
        let gdp = (c.econ.m.gdp_real / u.unit.max(1e-12)).max(1e-9);
        let b = crate::upkeep::buys(r, bureau_rules(self.d), c);
        let next = crate::upkeep::ahead(self.d, c);
        let row = |a: &Built, k: usize| json!({"id": WORKS[k], "name": self.t(&format!("works.{}", WORKS[k])), "condition": a.condition(), "condition_start": a.start, "good": a.good, "fair": a.fair, "poor": a.poor(), "worth": a.stock / gdp, "backlog": a.backlog(r) / gdp, "broken": a.broken, "ahead": next[k]});
        json!({
            "works": (0..5).map(|k| row(&c.asset(k), k)).collect::<Vec<_>>(),
            "regions": c.regions.iter().map(|z| json!({"id": EntityRef::Region(z.id), "name": self.name(EntityRef::Region(z.id)), "condition": z.econ.assets.iter().map(Built::condition).collect::<Vec<_>>(), "backlog": z.econ.assets.iter().map(|a| a.backlog(r)).sum::<f64>() / gdp, "dark_hours": u.dark(&z.econ.assets[GRID], r) * 8760.0, "damage": z.damage})).collect::<Vec<_>>(),
            "need": u.bill / gdp, "paid": u.bought / gdp, "spent": u.paid / gdp, "built": u.built / gdp, "backlog": c.backlog(r) / gdp, "urgent": u.urgent / gdp, "dark_hours": c.darkness(r) * 8760.0, "dark_hours_start": u.dark0 * 8760.0, "freight": c.haulage(r), "skill": b.skill, "honest": b.honest,
            "share": c.policies[self.d.policy("upkeep_share").i()],
            "breakdowns": u.list.iter().rev().take(12).map(|x| json!({"date": x.date, "region": EntityRef::Region(x.region), "name": self.name(EntityRef::Region(x.region)), "kind": WORKS[x.kind as usize], "kind_name": self.t(&format!("works.{}", WORKS[x.kind as usize])), "dead": x.dead, "hurt": x.hurt, "cost_usd": x.cost})).collect::<Vec<_>>(),
            "breakdowns_year": u.list.iter().filter(|x| self.w.date.months_since(x.date) < 12).count(),
        })
    }
    fn network(&self) -> Value {
        let n = &self.w.network;
        let mode = mode_id;
        let mine = |x: u16| x < n.regions && self.w.region_loc[x as usize].0 == self.id;
        let everything = self.p["world"].as_bool().unwrap_or(false);
        let want = self.p["mode"].as_str();
        if self.p["brief"].as_bool().unwrap_or(false) {
            let r3 = |v: f64| (v * 1000.0).round() / 1000.0;
            let state: Vec<Value> = n.edges.iter().enumerate().filter(|(_, e)| everything || mine(e.a) || mine(e.b)).map(|(i, e)| json!([i, r3(e.load), if e.closed { 1.0 } else { r3(e.damage.clamp(0.0, 0.8)) }])).collect();
            let new: Vec<Value> = n.edges.iter().enumerate().filter(|(_, e)| e.def.is_none()).map(|(i, e)| json!({"i": i, "a": e.a, "b": e.b, "mode": mode(e.mode), "capacity": e.capacity, "load": e.load, "damage": e.damage, "closed": e.closed, "new": true})).collect();
            return json!({"regions": n.regions, "state": state, "new": new});
        }
        json!({"regions": n.regions, "edges": n.edges.iter().enumerate().filter(|(_, e)| (everything || mine(e.a) || mine(e.b)) && want.is_none_or(|m| m == mode(e.mode))).map(|(i, e)| json!({"i": i, "a": e.a, "b": e.b, "mode": mode(e.mode), "capacity": e.capacity, "load": e.load, "damage": e.damage, "closed": e.closed, "new": e.def.is_none(), "ships": self.w.traffic(i as u32).ships, "usual": self.w.traffic(i as u32).usual, "premium": self.w.traffic(i as u32).premium, "queue_days": self.w.lanes.queue.get(i).copied().unwrap_or(0.0)})).collect::<Vec<_>>()})
    }
    fn seized(&self, r: RegionId, top: &[(f64, usize)]) -> Vec<Value> {
        let Some(o) = self.w.warfare.occupations.iter().find(|o| o.region == r) else { return vec![] };
        top.iter().take(8).map(|(_, i)| { let t = crate::havoc::taken(self.st, self.d, self.w, o, *i); json!({"id": self.d.industries[*i].id, "name": self.ind_name(*i), "staff": t.staff, "inputs": t.inputs, "missing": t.scarce.filter(|_| t.inputs < 0.95).map(|g| self.good_name(g))}) }).collect()
    }
    pub(crate) fn place(&self, n: u16) -> Value {
        if n < self.w.network.regions { return self.entity(EntityRef::Region(RegionId(n))); }
        let b = &self.d.network.basins[(n - self.w.network.regions) as usize];
        json!({"id": b.id, "name": if self.lang == "pl" { &b.name_pl } else { &b.name_en }})
    }
    fn routes(&self) -> Value {
        let (n, l) = (&self.w.network, &self.w.lanes);
        let line = |i: u32| { let e = &n.edges[i as usize]; json!({"i": i, "mode": mode_id(e.mode), "a": self.place(e.a), "b": self.place(e.b)}) };
        let mut dangers: Vec<(f64, Value)> = l.dangers.iter().map(|d| {
            let t = match d.spot { LaneSpot::Edge(i) => self.w.traffic(i), LaneSpot::Node(x) => self.w.waters(x) };
            let at = match d.spot { LaneSpot::Edge(i) => line(i), LaneSpot::Node(x) => self.place(x) };
            (t.premium * t.value + t.lost, json!({"kind": d.kind.id(), "name": self.t(&format!("peril.{}", d.kind.id())), "at": at, "attacks": d.hits, "stopped": d.stop, "delay_days": d.days, "goods": d.goods.iter().map(|g| self.good_name(g.i())).collect::<Vec<_>>(), "since": d.since, "ships": t.ships, "usual": t.usual, "avoided": t.shunned, "premium": t.premium, "lost_usd": t.lost * 12.0, "ransom_usd": t.ransom * 12.0}))
        }).collect();
        dangers.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut wounds: Vec<&Wound> = l.wounds.iter().collect();
        wounds.sort_by(|a, b| b.since.cmp(&a.since).then(a.edge.cmp(&b.edge)));
        let mut queues: Vec<(u32, f64)> = l.queue.iter().enumerate().filter(|q| *q.1 > 1.0).map(|q| (q.0 as u32, *q.1)).collect();
        queues.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        json!({
            "queues": queues.iter().take(20).map(|q| json!({"at": line(q.0), "days": q.1, "ships": self.w.traffic(q.0).ships})).collect::<Vec<_>>(),
            "freight": {"general": l.fleets[0].rate, "tankers": l.fleets[1].rate},
            "dangers": dangers.into_iter().take(40).map(|d| d.1).collect::<Vec<_>>(),
            "damaged": wounds.iter().take(40).map(|x| { let (months, _) = crate::lanes::repair(self.w, x.edge); json!({"at": line(x.edge), "kind": x.kind.id(), "name": self.t(&format!("peril.{}", x.kind.id())), "since": x.since, "out": x.left, "months_left": (x.left / x.hit.max(1e-9) * months).ceil(), "cost_usd": x.cost, "paid_usd": x.paid}) }).collect::<Vec<_>>(),
        })
    }
}

pub fn used_texts(d: &GameData) -> Vec<String> {
    let mut v: Vec<String> = SECTORS.iter().map(|k| format!("why.{k}")).collect();
    v.extend(["households", "government", "investment", "industry"].map(|k| format!("use.{k}")));
    v.extend(["low", "mid", "high"].map(|k| format!("skill.{k}")));
    v.extend(["income_tax_low", "income_tax_mid", "income_tax_high", "part_other"].map(|k| format!("budget.{k}")));
    v.extend(["private", "listed", "state", "foreign"].map(|k| format!("ownership.{k}")));
    v.extend(["banks", "central_bank", "foreign", "households"].map(|k| format!("holder.{k}")));
    v.extend(Peril::ALL.map(|k| format!("peril.{}", k.id())));
    v.extend(["owner.market", "owner.private"].map(String::from));
    v.extend(money::REGIMES.iter().flat_map(|k| [format!("regime.{k}"), format!("regime.{k}.desc"), format!("choice.regime.{k}")]));
    v.extend(money::ASSETS.iter().flat_map(|k| [format!("asset.{k}"), format!("choice.asset.{k}")]));
    v.extend(["hawk", "dove", "centrist"].map(|k| format!("stance.{k}")));
    v.extend(d.goods.iter().map(|g| format!("category.{}", g.category)));
    v.extend(d.industries.iter().map(|g| format!("branch.{}", g.sector)));
    for k in act::KINDS { v.push(format!("project.{k}")); v.push(format!("project.{k}.desc")); v.push(format!("unit.{}", act::limits(k).3)); }
    v.sort();
    v.dedup();
    v
}

fn mean_rate(c: &Country) -> f64 {
    let (a, b) = c.regions.iter().fold((0.0, 0.0), |v, r| { let n: f64 = r.econ.home.loans.iter().sum(); (v.0 + n * r.econ.home.contract, v.1 + n) });
    if b > 0.0 { a / b } else { c.econ.m.loan_rate }
}

fn spread(list: &[(f64, f64)], p: f64) -> (f64, Vec<f64>) {
    let people: f64 = list.iter().map(|v| v.1).sum();
    let most = list.last().map_or(0.0, |v| v.0).max(1e-300);
    let all: f64 = list.iter().map(|v| (v.0.max(0.0) / most).powf(p) * v.1).sum();
    let (mut out, mut at, mut taken, mut area) = (vec![0.0; 10], 0.0, 0.0, 0.0);
    for (value, size) in list {
        let (end, share) = (at + size / people, (value.max(0.0) / most).powf(p) * size / all);
        for (k, t) in out.iter_mut().enumerate() { *t += (end.min((k + 1) as f64 / 10.0) - at.max(k as f64 / 10.0)).max(0.0) / (end - at).max(1e-12) * share; }
        area += (2.0 * taken + share) * (end - at);
        (at, taken) = (end, taken + share);
    }
    (1.0 - area, out)
}

pub fn tenths(inc: &[(f64, f64)], gini: f64) -> Vec<f64> {
    let people: f64 = inc.iter().map(|v| v.1).sum();
    let most = inc.last().map_or(0.0, |v| v.0);
    if people <= 0.0 || most <= 0.0 { return vec![]; }
    let (own, plain) = spread(inc, 1.0);
    if own >= gini { return plain.iter().map(|t| 0.1 + (t - 0.1) * gini / own.max(1e-9)).collect(); }
    let (mut low, mut high) = (0.0, 1.0);
    while spread(inc, high).0 < gini && high < 64.0 { high *= 2.0; }
    for _ in 0..40 { let p = (low + high) / 2.0; if spread(inc, p).0 < gini { low = p } else { high = p } }
    spread(inc, high).1
}
