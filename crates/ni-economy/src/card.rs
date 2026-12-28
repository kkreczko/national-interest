use crate::{money, state, stat::*, view};
use ni_core::prelude::*;

const TOP: usize = 9;
const LATE: [&str; 8] = ["productivity", "spread", "policy_rate", "next_rate", "governor_loyalty", "fx_attack", "overvalued", "capital_inflow"];

struct Look<'a> { st: &'a Stat, w: &'a World, ctx: &'a Ctx<'a>, ask: &'a CardAsk<'a>, c: &'a Country }

fn ratio(a: f64, b: f64) -> f64 { if b.abs() > 1e-9 { a / b } else { 0.0 } }
fn num(v: &Value) -> f64 { v.as_f64().unwrap_or(0.0) }
fn floats(v: &[f32]) -> Vec<f64> { v.iter().map(|x| *x as f64).collect() }

fn gather(mut list: Vec<CardPart>, rest: &str) -> Vec<CardPart> {
    list.retain(|p| p.value.abs() > 1e-12);
    list.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs()));
    if list.len() > TOP + 1 { let tail: f64 = list.drain(TOP..).map(|p| p.value).sum(); list.push(CardPart::new(rest, tail)); }
    list
}

impl Look<'_> {
    fn get(&self, method: &str, extra: Value) -> Option<Value> {
        let mut p = extra;
        p["country"] = json!(self.c.id);
        p["lang"] = json!(self.ask.lang);
        view::query(self.st, self.w, self.ctx, self.ask.viewer, method, &p)?.ok()
    }
    fn policy(&self, k: usize) -> f64 { self.c.policies[k] }
    fn home(&self) -> Option<&Region> { self.ask.region().and_then(|r| self.c.regions.iter().find(|x| x.id == r)) }

    fn card(&self) -> Option<Card> {
        let id = self.ask.concept;
        match id.split_once('.') {
            Some(("good", k)) => self.good(k),
            Some(("industry", k)) => self.industry(k),
            Some(("firm", k)) => self.firm(k),
            Some(("home", k)) => self.housing(k),
            Some(("power", k)) => self.power(k),
            Some(("trade", k)) => self.trade(k),
            Some(("gang", k)) => self.gang(k),
            Some(("coin", k)) => self.coin(k),
            Some(("project", k)) => self.project(k),
            Some(("budget", _)) => self.budget_item(),
            Some(("region", k)) => self.region(k),
            Some(("works", k)) => self.works(k),
            _ => self.economy(id).or_else(|| self.state(id)).or_else(|| self.bank(id)).or_else(|| self.shadow(id)),
        }
    }

    fn economy(&self, id: &str) -> Option<Card> {
        let (c, m, x, ask) = (self.c, &self.c.econ.m, &self.c.econ.x, self.ask);
        let spent = |k: usize| x.final_year.iter().map(|v| v[k]).sum::<f64>();
        let shown = |a: f64| a / m.fx;
        let uses = |f: &dyn Fn(f64) -> f64| vec![
            CardPart::new("#use.households", f(spent(0))).topic("use/households"), CardPart::new("#use.government", f(spent(1))).topic("use/government"), CardPart::new("#use.investment", f(spent(2))).topic("use/investment"),
            CardPart::new("#card.net_exports", f(m.exports - m.imports)).topic("trade.balance"),
        ];
        Some(match id {
            "gdp" => { let h = |k: &str| c.history.get(k).map(|v| floats(v)).unwrap_or_default(); Card::of(shown(m.gdp)).parts(uses(&shown)).past(h("gdp").iter().zip(&h("fx")).map(|(a, b)| ratio(*a, *b))) }
            "gdp_real" => Card::of(m.gdp_real).past(x.real_years.iter().copied()).fact("#concept.gdp", m.gdp, "money", "gdp").fact("#card.prices_since_start", m.cpi - 1.0, "percent", "inflation"),
            "gdp_pc" => Card::of(shown(m.gdp) / c.population().max(1e-9) * 1000.0).fact("#concept.gdp", shown(m.gdp), "usd", "gdp").fact("#card.population", c.population(), "people", "").note("card.divide"),
            "growth" => {
                let v = &x.gdp_real_months;
                let n = v.len();
                let before: f64 = if n >= 24 { v[n - 24..n - 12].iter().sum() } else { m.gdp_real / (1.0 + m.growth).max(0.01) };
                Card::of(m.growth).fact("#card.gdp_real_now", m.gdp_real, "money", "gdp_real").fact("#card.gdp_real_before", before, "money", "gdp_real").fact("#card.productivity", x.tfp_trend, "percent", "productivity")
            }
            "productivity" => Card::of(x.tfp_trend).fact("#card.state_quality", state::score(self.st, c), "index", "").fact("#concept.gdp_pc", shown(m.gdp) / c.population().max(1e-9) * 1000.0, "dollars", "gdp_pc"),
            "inflation" => Card::of(m.inflation).fact("#concept.expected_inflation", x.expected, "percent", "expected_inflation").fact("#concept.inflation_target", self.policy(self.st.p.inflation_target), "percent", "inflation_target"),
            "unemployment" => match self.home() {
                Some(r) => Card::of(r.econ.unemployment).fact("#card.country_mean", m.unemployment, "percent", "").fact("#card.employed", r.econ.employed, "people", ""),
                None => Card::of(m.unemployment).fact("#concept.natural_unemployment", x.u_natural, "percent", "natural_unemployment").fact("#card.labor_force", x.labor_force, "people", "").soon("#card.vacancies", self.w.opening.is_none().then_some(x.vacancies), "percent", ""),
            },
            "natural_unemployment" => Card::of(x.u_natural).fact("#concept.unemployment", m.unemployment, "percent", "unemployment"),
            "wage" => Card::of(m.wage).fact("#skill.low", crate::supply::lowest(x) / m.cpi - 1.0, "signed", "real_wage/low").fact("#skill.mid", x.wage[1] / m.cpi - 1.0, "signed", "real_wage/mid").fact("#skill.high", x.wage[2] / m.cpi - 1.0, "signed", "real_wage/high").note("card.wage_since"),
            "real_wage" => { let k = ["low", "mid", "high"].iter().position(|k| *k == ask.item)?; let pay = if k == 0 { crate::supply::lowest(x) } else { x.wage[k] }; Card::of(pay / m.cpi - 1.0).fact("#card.pay_nominal", pay - 1.0, "signed", "wage").fact("#card.prices_since_start", m.cpi - 1.0, "signed", "inflation") }
            "gini" => Card::of(m.gini),
            "consumers" | "business" => {
                let k = usize::from(id == "business");
                let from = 0.5 - x.mood0[k];
                let (g, p) = (m.growth.clamp(-0.1, 0.08), m.inflation.clamp(-0.01, 0.35));
                let parts = if k == 0 { vec![("#card.usual", from, ""), ("#concept.growth", 0.8 * g, "growth"), ("#concept.inflation", -1.2 * p, "inflation"), ("#concept.unemployment", -1.5 * m.unemployment.clamp(0.0, 0.4), "unemployment"), ("#concept.panic", -0.3 * x.panic, "panic")] }
                    else { vec![("#card.usual", from, ""), ("#concept.growth", g, "growth"), ("#concept.stability", 0.12 * c.politics.stability, "stability"), ("#concept.spread", -x.spread.clamp(0.0, 0.2), "spread"), ("#concept.inflation", -0.8 * p, "inflation"), ("#policy.business_regulation", -0.2 * self.policy(self.st.p.business_regulation), "policy.business_regulation"), ("#card.lost_markets", -1.5 * x.access.max(0.0), "")] };
                let sum: f64 = parts.iter().map(|p| p.1).sum();
                Card::of(if k == 0 { m.consumer_confidence } else { m.business_confidence }).parts(parts.into_iter().map(|(n, v, t)| CardPart::new(n, v).topic(t))).total("card.heading_to", sum.clamp(0.05, 0.95))
            }
            "sector" => {
                const IDS: [&str; 6] = ["farming", "mining", "industry", "energy", "construction", "services"];
                let k = IDS.iter().position(|k| *k == ask.item)?;
                let sum = |k: usize| x.va_year.iter().map(|v| v[k]).sum::<f64>();
                let all = (0..6).map(sum).sum::<f64>().max(1e-9);
                let mut big: Vec<CardPart> = (0..self.st.ni).filter(|i| self.st.sec[*i] as usize == k && self.st.sec[*i] != Sec::Illegal).map(|i| { let p = &x.ind_avg[i]; CardPart::new(format!("#industry.{}", self.ctx.data.industries[i].id), p.revenue * 12.0).unit("money").topic(format!("industry.output/{}", self.ctx.data.industries[i].id)) }).filter(|p| p.value > 0.0).collect();
                big.sort_by(|a, b| b.value.total_cmp(&a.value));
                big.truncate(5);
                let mut card = Card::of(sum(k) / all).fact("#card.value_added", sum(k), "money", "gdp").note("card.sector_sales");
                card.facts.extend(big);
                card
            }
            "use" => { let k = ["households", "government", "investment"].iter().position(|k| *k == ask.item)?; Card::of(spent(k)).fact("#card.share_gdp", ratio(spent(k), m.gdp), "percent", "gdp") }
            "energy_security" => {
                let s = &self.st.id;
                let mean = (x.fill[s.electricity] + x.fill[s.gas] + x.fill[s.motor]) / 3.0;
                let lost = |g: usize, k: f64| -0.5 * k * x.mu[g] * mean;
                Card::of(m.energy_security).part("#card.energy_filled", mean, "").part("#card.gas_abroad", lost(s.gas, 0.4), "good.import_share/natural_gas").part("#card.oil_abroad", lost(s.crude, 0.4), "good.import_share/crude_oil").part("#card.coal_abroad", lost(s.coal, 0.2), "good.import_share/coal")
            }
            _ => return None,
        })
    }

    fn state(&self, id: &str) -> Option<Card> {
        let (c, m, x) = (self.c, &self.c.econ.m, &self.c.econ.x);
        let list = |v: &[BudgetItem], sign: f64| v.iter().map(|i| CardPart::new(format!("#budget.{}", i.key), sign * i.year).topic(format!("budget.{}", i.key))).collect::<Vec<_>>();
        let year = |k: &str| c.history.get(k).map(|v| floats(v)).unwrap_or_default();
        let past = |f: &dyn Fn(f64, f64, f64) -> f64| { let (a, b, y) = (year("revenue"), year("spending"), year("gdp")); a.iter().zip(&b).zip(&y).map(|((a, b), y)| f(*a, *b, *y)).collect::<Vec<_>>() };
        Some(match id {
            "treasury" => {
                let v = c.econ.ledger.balance(c.econ.gov);
                let month = |v: &[BudgetItem]| v.iter().map(|i| i.month).sum::<f64>();
                Card::of(v).fact("#card.month_revenue", month(&x.budget.revenue), "money", "revenue").fact("#card.month_spending", month(&x.budget.spending), "money", "spending").fact("#card.treasury_months", ratio(v, m.spending / 12.0), "months", "")
            }
            "balance" => Card::of(m.revenue - m.spending).past(past(&|a, b, _| a - b)).part("#concept.revenue", m.revenue, "revenue").part("#concept.spending", -m.spending, "spending"),
            "balance_gdp" => {
                let y = m.gdp.max(1e-9);
                let interest: f64 = x.budget.spending.iter().filter(|i| i.key.starts_with("bond_interest")).map(|i| i.year).sum();
                Card::of((m.revenue - m.spending) / y).past(past(&|a, b, y| (a - b) / y.max(1e-9))).part("#concept.revenue", m.revenue / y, "revenue").part("#card.spending_other", -(m.spending - interest) / y, "spending").part("#concept.interest", -interest / y, "interest")
            }
            "revenue" => Card::of(m.revenue).parts(gather(list(&x.budget.revenue, 1.0), "#card.others")),
            "spending" => Card::of(m.spending).parts(gather(list(&x.budget.spending, 1.0), "#card.others")),
            "debt" => { let year = x.owing.window(m.debt, c.econ.ledger.balance(c.econ.gov)).2; Card::of(m.debt).parts([("banks", x.bonds.bank), ("central_bank", x.bonds.central), ("foreign", x.bonds.foreign), ("households", x.bonds.domestic)].map(|(k, v)| CardPart::new(format!("#holder.{k}"), v).topic(format!("holder/{k}")))).fact("#card.debt_deficit", year.deficit, "money", "balance").fact("#card.debt_currency", year.currency, "money", "exchange_rate").fact("#card.debt_other", year.debt - year.deficit - year.currency, "money", "") }
            "debt_gdp" => { let (d, y) = (year("debt"), year("gdp")); Card::of(ratio(m.debt, m.gdp)).past(d.iter().zip(&y).map(|(a, b)| ratio(*a, *b))).fact("#concept.debt", m.debt, "money", "debt").fact("#card.gdp_year", m.gdp, "money", "gdp") }
            "holder" => { let b = &x.bonds; let v = match self.ask.item { "banks" => b.bank, "central_bank" => b.central, "foreign" => b.foreign, "households" => b.domestic, _ => return None }; Card::of(ratio(v, m.debt)).fact("#card.held", v, "money", "debt") }
            "interest" => Card::of(state::interest(&self.st.debt, x).iter().sum()).part("#card.interest_paid", state::interest(&self.st.debt, x)[0], "interest").part("#card.interest_added", state::interest(&self.st.debt, x)[1], "interest").fact("#concept.debt", m.debt, "money", "debt").fact("#card.average_yield", state::debt_rate(&self.st.debt, x), "rate", "bond_yield").fact("#concept.bond_yield", m.bond_yield, "rate", "bond_yield").note("card.interest_slow"),
            "bond_yield" => {
                let (term, shift) = (state::term(x.expected, m.policy_rate), money::yield_shift(x, m.gdp.max(1e-6)));
                Card::of(m.bond_yield).part("#concept.policy_rate", m.policy_rate, "policy_rate").part("#card.term_long", term, "expected_inflation").part("#concept.spread", x.spread, "spread").part("#card.bank_buying", shift, "bond_buying").total("card.heading_to", (m.policy_rate + term + x.spread + shift).max(0.002))
            }
            "spread" => {
                let y = m.gdp.max(1e-6);
                let real = x.expected.clamp(0.0, x.avg_yield.max(0.0));
                let burden = (m.debt - x.bonds.central) * (state::debt_rate(&self.st.debt, x) - self.st.debt.real_part * real) / m.revenue.max(1e-6);
                let deficit = (m.spending - m.revenue - m.debt * real) / y;
                let trust = 0.5 * c.politics.stability + 0.5 * c.society.trust;
                let parts = [("#card.spread_base", x.spread_base, ""), ("#card.spread_burden", 0.35 * (burden - 0.1).max(0.0).powf(1.25), "interest"), ("#card.spread_debt", 0.022 * (m.debt / y - x.debt_ref - 0.1).max(0.0), "debt_gdp"), ("#card.spread_deficit", 0.12 * (deficit - 0.05).max(0.0), "balance_gdp"), ("#card.spread_trust", 0.04 * (0.4 - trust).max(0.0), "stability"), ("#card.spread_default", 0.04 * (x.default_months as f64 / 120.0).min(1.0), ""), ("#card.spread_recession", -0.1 * m.growth.clamp(-0.1, 0.0), "growth")];
                let sum: f64 = parts.iter().map(|p| p.1).sum();
                let goal = sum.clamp(0.0005, 0.45);
                let mut card = Card::of(x.spread).parts(parts.map(|(n, v, t)| CardPart::new(n, v).topic(t))).total("card.heading_to", goal);
                if (goal - sum).abs() > 1e-6 { card = card.part("#card.limit", goal - sum, ""); }
                card
            }
            "funding" => { let limit = 0.09 + 0.05 * (1.0 - self.policy(self.st.p.cb_independence)); Card::of(x.funding).fact("#concept.spread", x.spread, "rate", "spread").fact("#card.funding_limit", limit, "rate", "") }
            "collection" => Card::of(x.tax_effort).fact("#concept.undeclared", x.shadow.undeclared, "percent", "undeclared"),
            _ => return None,
        })
    }
    fn budget_item(&self) -> Option<Card> {
        let (m, x) = (&self.c.econ.m, &self.c.econ.x);
        let k = self.ask.concept.strip_prefix("budget.").filter(|k| *k != "*").unwrap_or(self.ask.item);
        let side = |v: &[BudgetItem]| v.iter().find(|i| i.key == k).map(|i| (i.year, i.month));
        let (a, b) = (side(&x.budget.revenue).unwrap_or_default(), side(&x.budget.spending).unwrap_or_default());
        let (v, all, name, topic) = if a.0 >= b.0 { (a, m.revenue, "#card.share_revenue", "revenue") } else { (b, m.spending, "#card.share_spending", "spending") };
        let mut card = Card::of(v.0).fact("#card.last_month", v.1, "money", "").fact("#card.share_gdp", ratio(v.0, m.gdp), "percent", "gdp").fact(name, ratio(v.0, all), "percent", topic);
        if topic == "spending" && x.fiscal.held > 0.001 { card = card.fact("#card.held_back", x.fiscal.held, "percent", ""); }
        if topic == "spending" && x.funding < 0.999 { card = card.fact("#concept.funding", x.funding, "percent", "funding"); }
        Some(card)
    }

    fn bank(&self, id: &str) -> Option<Card> {
        let (c, m, x, st) = (self.c, &self.c.econ.m, &self.c.econ.x, self.st);
        let cur = &x.cur;
        let aim = money::aim(st, c);
        let indep = money::effective_independence(st, c);
        let read = || self.get("monetary", json!({}));
        let finance = || self.get("finance", json!({}));
        Some(match id {
            "policy_rate" | "next_rate" => {
                let v = if id == "policy_rate" { m.policy_rate } else { cur.next };
                let sum: f64 = cur.reasons.iter().map(|r| r.1).sum();
                Card::of(v).parts(cur.reasons.iter().filter(|r| r.1.abs() > 2e-4).map(|(k, v)| CardPart::new(format!("#{k}"), *v).topic(match k.as_str() { "why.rate_neutral" => "neutral_rate", "why.rate_expected" => "expected_inflation", "why.rate_inflation" => "inflation", "why.rate_jobs" => "unemployment", "why.rate_currency" => "fx", "why.rate_governor" => "governor", "why.rate_politics" => "real_independence", "why.rate_promise" => "rate_promise", _ => "" }))).total("card.rate_goal", sum)
            }
            "real_rate" => Card::of(m.policy_rate - x.expected).part("#concept.policy_rate", m.policy_rate, "policy_rate").part("#concept.expected_inflation", -x.expected, "expected_inflation"),
            "neutral_rate" => Card::of(x.neutral + x.lesson),
            "inflation_target" => Card::of(self.policy(st.p.inflation_target)).fact("#card.path_now", aim, "percent", "").fact("#concept.inflation", m.inflation, "percent", "inflation"),
            "expected_inflation" => Card::of(x.expected).fact("#concept.inflation", m.inflation, "percent", "inflation").fact("#concept.inflation_target", aim, "percent", "inflation_target").fact("#policy.cb_independence", self.policy(st.p.cb_independence), "percent", "policy.cb_independence"),
            "real_independence" => Card::of(indep).part("#policy.cb_independence", self.policy(st.p.cb_independence), "policy.cb_independence").part("#card.loyal_governor", indep - self.policy(st.p.cb_independence), "governor_loyalty"),
            "credibility" => {
                let parts = [("#card.credible_base", 0.32, ""), ("#concept.real_independence", 0.55 * indep, "real_independence"), ("#card.credible_miss", -2.0 * (0.5 * (m.inflation + x.expected) - aim - 0.01).max(0.0), "inflation"), ("#concept.bank_pressure", -0.5 * cur.lean, "bank_pressure")];
                let sum: f64 = parts.iter().map(|p| p.1).sum();
                Card::of(cur.credibility).parts(parts.map(|(n, v, t)| CardPart::new(n, v).topic(t))).total("card.heading_to", sum.clamp(0.03, 0.97))
            }
            "governor_loyalty" => Card::of(cur.loyal),
            "bank_pressure" => Card::of(cur.lean),
            "loan_rate" => {
                let p = |k: usize| self.policy(k);
                let locked = (p(st.p.reserve_requirement) - 0.02).max(0.0) + 0.1 * p(st.p.digital_currency);
                let shift = money::yield_shift(x, m.gdp.max(1e-6));
                let parts = [("#concept.policy_rate", m.policy_rate, "policy_rate"), ("#card.bank_margin", 0.02, ""), ("#concept.spread", 0.6 * (x.spread_base + x.risk0) + 0.35 * (x.spread - x.spread_base - x.risk0), "spread"), ("#card.tight_credit", 0.05 * (1.0 - x.credit).max(0.0), "bank_health"), ("#card.bank_buying", 0.6 * shift, "bond_buying"), ("#card.locked_deposits", locked * (0.01 + 0.6 * m.policy_rate.max(0.0)), "policy.reserve_requirement")];
                let sum: f64 = parts.iter().map(|p| p.1).sum();
                Card::of(m.loan_rate).parts(parts.map(|(n, v, t)| CardPart::new(n, v).topic(t))).total("card.heading_to", sum.max(0.004))
            }
            "bank_health" => { let v = finance()?; let b = &v["banks"]; Card::of((num(&b["health"]) / 2.0).clamp(0.0, 1.0)).fact("#card.bank_equity", num(&b["equity"]), "money", "").fact("#card.bank_required", num(&b["required"]), "money", "policy.bank_capital").fact("#card.bank_cover", num(&b["health"]), "percent", "").note("card.bank_scale") }
            "panic" => Card::of(x.panic).fact("#card.bank_cover", num(&finance()?["banks"]["health"]), "percent", "bank_health").fact("#policy.deposit_guarantee", self.policy(st.p.deposit_guarantee), "percent", "policy.deposit_guarantee"),
            "loans" => { let firms: f64 = c.firms.iter().filter(|f| !f.bankrupt).map(|f| f.debt).sum(); let small: f64 = c.regions.iter().map(|r| r.econ.small_debt).sum(); let homes = crate::housing::mortgages(c); Card::of(c.econ.loans).part("#card.loans_firms", firms, "firm.debt").part("#card.loans_small", small, "").part("#concept.home.mortgages", homes, "home.mortgages").part("#card.loans_consumer", x.hh_loans - homes, "") }
            "bad_loans" => Card::of(ratio(c.econ.bad_loans, c.econ.loans)).fact("#card.bad_value", c.econ.bad_loans, "money", "").fact("#concept.loans", c.econ.loans, "money", "loans"),
            "deposits" => Card::of(money::deposits(c)).fact("#concept.loans", c.econ.loans, "money", "loans"),
            "stock_index" if self.c.market.list.is_empty() => Card::of(m.stock_index / 100.0).fact("#concept.business", m.business_confidence, "percent", "business"),
            "stock_value" => { let v = finance()?; let mut card = Card::of(num(&v["stocks"]["value"])); card.parts = gather(v["stocks"]["top"].as_array()?.iter().map(|f| CardPart::new(f["name"].as_str().unwrap_or_default(), num(&f["value"])).topic(f["id"].as_str().unwrap_or_default())).collect(), "#card.others"); let rest = card.value? - card.parts.iter().map(|p| p.value).sum::<f64>(); if rest > 1e-6 { card = card.part("#card.other_firms", rest, ""); } card }
            "fx" => Card::of(c.currency.per_usd * m.fx).past(c.history.get("fx").map(|v| v.iter().map(|x| *x as f64 * c.currency.per_usd).collect::<Vec<_>>()).unwrap_or_default()).told("#concept.fx_regime", format!("#regime.{}", money::regime_id(cur.regime)), format!("fx_regime/{}", money::regime_id(cur.regime)).as_str()).fact("#concept.fx_change", m.fx - 1.0, "signed", "fx_change"),
            "fx_change" => Card::of(m.fx - 1.0).past(c.history.get("fx").map(|v| v.iter().map(|x| *x as f64 - 1.0).collect::<Vec<_>>()).unwrap_or_default()).fact("#concept.fx", c.currency.per_usd * m.fx, "rate_usd", "fx").fact("#card.prices_since_start", m.cpi - 1.0, "signed", "inflation"),
            "fx_regime" => {
                let kind = if self.ask.item.is_empty() { money::regime_id(cur.regime) } else { self.ask.item };
                let mut card = Card::words(format!("#regime.{kind}"));
                if kind == money::regime_id(cur.regime) { card = card.told("#card.now", "#card.regime_ours", ""); }
                if let Some(v) = read()?["regimes"].as_array()?.iter().find(|r| r["regime"] == kind) { card = card.fact("#card.regime_months", num(&v["months"]), "months", "").fact("#concept.capital", num(&v["capital"]), "points", "capital"); for h in v["hurdles"].as_array().into_iter().flatten() { card.facts.push(CardPart::new("#card.obstacle", 0.0).text(h.as_str().unwrap_or_default()).unit("error")); } }
                card
            }
            "fx_attack" => Card::of(cur.threat).fact("#concept.reserves_months", money::months_of_imports(c), "months", "reserves_months").fact("#concept.overvalued", cur.gap, "signed", "overvalued"),
            "overvalued" => Card::of(cur.gap),
            "street_rate" => Card::of(cur.street).fact("#concept.reserves_months", money::months_of_imports(c), "months", "reserves_months").fact("#policy.capital_controls", self.policy(st.p.capital_controls), "percent", "policy.capital_controls"),
            "capital_inflow" => Card::of(x.capital_in / m.fx * 12.0).fact("#concept.real_rate", m.policy_rate - x.expected, "rate", "real_rate").fact("#policy.capital_controls", self.policy(st.p.capital_controls), "percent", "policy.capital_controls"),
            "reserves" => { let v = read()?; let r = &v["reserves"]; let mut card = Card::of(num(&r["usd"])).parts(r["assets"].as_array()?.iter().map(|a| CardPart::new(format!("#asset.{}", a["id"].as_str().unwrap_or_default()), num(&a["usd"])).topic(format!("asset/{}", a["id"].as_str().unwrap_or_default())))).past(c.history.get("reserves").map(|v| floats(v)).unwrap_or_default()); if !self.ask.sees { card.series.clear(); card.year_ago = None; let v = num(&r["usd"]); card.range = Some((v * 0.95, v * 1.05)); } card }
            "asset" => { let v = read()?; let a = v["reserves"]["assets"].as_array()?.iter().find(|a| a["id"] == self.ask.item)?.clone(); let card = Card::of(num(&a["usd"])).fact("#card.share_reserves", num(&a["share"]), "percent", "reserves"); if a["frozen"] == true { card.told("#card.now", "#concept.reserves_frozen", "reserves_frozen") } else { card } }
            "reserves_months" => { let v = read()?; Card::of(num(&v["reserves"]["months"])).fact("#card.usable", num(&v["reserves"]["usable_usd"]), "usd", "reserves").fact("#concept.trade.imports", m.imports / m.fx, "usd", "trade.imports").note("card.divide") }
            "reserves_frozen" => Card::of(num(&read()?["reserves"]["frozen_usd"])),
            "bank_bonds" => Card::of(x.bonds.central).fact("#card.share_gdp", ratio(x.bonds.central, m.gdp), "percent", "bank_bonds_gdp").fact("#concept.debt", m.debt, "money", "debt"),
            "bank_bonds_gdp" => Card::of(ratio(x.bonds.central, m.gdp)).fact("#card.usual_share", cur.central0, "percent", ""),
            "printed" => Card::of(x.printed),
            "reserve_requirement" => Card::of(self.policy(st.p.reserve_requirement)).fact("#concept.deposits", money::deposits(c), "money", "deposits"),
            _ => return None,
        })
    }

    fn shadow(&self, id: &str) -> Option<Card> {
        let (c, m, x) = (self.c, &self.c.econ.m, &self.c.econ.x);
        let read = || self.get("shadow", json!({}));
        Some(match id {
            "shadow_share" => Card::of(m.shadow_share).part("#card.shadow_work", x.shadow.undeclared / 0.9, "undeclared").part("#concept.own_trade", crate::own::traders(c), "own_trade").part("#card.shadow_crime", x.shadow.value_added * 12.0 / m.gdp.max(1e-9) * 0.5, "organized"),
            "unrecorded" => Card::of(num(&read()?["unrecorded"])).fact("#concept.shadow_share", m.shadow_share, "percent", "shadow_share").fact("#concept.own_trade", x.own.year[1], "money", "own_trade"),
            "informal_work" => { let s = crate::own::share(c); let all = crate::own::informal(c); Card::of(all).part("#concept.own_farms", s[0], "own_farms").part("#concept.own_trade", s[1], "own_trade").part("#card.no_contract", all - s[0] - s[1], "undeclared") }
            "own_farms" | "own_trade" => {
                let k = usize::from(id == "own_trade");
                let people: f64 = c.regions.iter().map(|r| r.econ.own.people[k]).sum();
                let pay = c.regions.iter().map(|r| r.econ.own.people[k] * r.econ.own.pay[k]).sum::<f64>() / people.max(1e-9) * m.cpi;
                Card::of(crate::own::share(c)[k]).fact("#card.own_people", people, "people", "").fact("#card.own_pay", pay / m.fx * 1000.0, "dollars", "").fact("#card.firm_pay", x.month_wages / m.fx * 1000.0, "dollars", "wage")
            }
            "undeclared" => Card::of(x.shadow.undeclared).fact("#card.at_start", x.shadow.undeclared0, "percent", "").fact("#concept.trust", c.society.trust, "percent", "trust").fact("#policy.audit_small", self.policy(self.st.p.audit_small), "percent", "policy.audit_small"),
            "lost_taxes" => Card::of(num(&read()?["lost_taxes"])).part("#concept.undeclared", num(&read()?["lost_parts"][0]), "undeclared").part("#concept.own_trade", num(&read()?["lost_parts"][1]), "own_trade").fact("#concept.undeclared", x.shadow.undeclared, "percent", "undeclared"),
            "organized" => Card::of(x.shadow.organized),
            "street_value" | "drug_exports" | "drug_imports" => {
                let v = read()?;
                let k = match id { "street_value" => "street_value", "drug_exports" => "exports", _ => "imports" };
                let r = v["markets"].as_array()?.iter().find(|r| r["id"] == self.ask.item)?.clone();
                let card = Card::of(num(&r[k]));
                if k == "street_value" { card.fact("#card.street_markup", num(&r["markup"]), "signed", "") } else { card }
            }
            _ => return None,
        })
    }

    fn good(&self, k: &str) -> Option<Card> {
        let (id, other) = self.ask.item.split_once(':').unwrap_or((self.ask.item, ""));
        let g = self.ctx.data.find_good(id)?.i();
        let Some(v) = self.get("good", json!({"good": id})) else { return Some(Card::default().note("card.no_data")) };
        let (e, x) = (&self.c.econ, &self.c.econ.x);
        let of = |k: &str| num(&v[k]);
        let link = |k: &str| format!("good.{k}/{id}");
        let with = |k: &str| v[k].as_array()?.iter().find(|s| s["id"] == json!(format!("country:{other}"))).cloned();
        let uses = || v["use"].as_array().into_iter().flatten().map(|u| CardPart::new(u["name"].as_str().unwrap_or_default(), num(&u["value"])).topic(format!("good.use/{id}:{}", u["id"].as_str().unwrap_or_default()))).collect::<Vec<_>>();
        let nations = |k: &str| v[k].as_array().into_iter().flatten().take(6).map(|s| CardPart::new(s["name"].as_str().unwrap_or_default(), num(&s["share"])).unit("percent").topic(s["id"].as_str().unwrap_or_default())).collect::<Vec<_>>();
        Some(match k {
            "price" => {
                let mut card = Card::of(e.price[g]).fact("#concept.good.world_price", of("world_price"), "index", &link("world_price")).fact("#card.made_at", x.pd[g], "index", "").fact("#concept.good.shortage", 1.0 - x.fill[g], "percent", &link("shortage")).fact("#concept.good.import_share", of("import_share"), "percent", &link("import_share"));
                if v["capped"] == true { card = card.told("#card.now", "#concept.price_cap", "price_cap"); }
                card
            }
            "price_year" => Card::of(of("price_change")).fact("#concept.good.price", e.price[g], "index", &link("price")).fact("#card.real_change", of("price_real"), "signed", "inflation"),
            "world_price" => Card::of(of("world_price")).fact("#concept.good.price", e.price[g], "index", &link("price")).fact("#concept.fx_change", e.m.fx - 1.0, "signed", "fx_change"),
            "shortage" => Card::of(1.0 - x.fill[g]).fact("#concept.good.demand", of("demand"), "money", &link("demand")).fact("#concept.good.output", of("output"), "money", &link("output")).fact("#concept.good.imports", of("imports"), "money", &link("imports")),
            "demand" => Card::of(of("demand")).parts(uses()),
            "use" => { let u = v["use"].as_array()?.iter().find(|u| u["id"] == other)?; Card::of(num(&u["value"])).fact("#card.share_demand", ratio(num(&u["value"]), of("demand")), "percent", &link("demand")) }
            "output" => Card { facts: v["makers"].as_array()?.iter().take(5).map(|s| CardPart::new(s["name"].as_str().unwrap_or_default(), num(&s["value"])).unit("money").topic(format!("industry.output/{}", s["id"].as_str().unwrap_or_default()))).collect(), ..Card::of(of("output")) },
            "imports" => Card { facts: nations("suppliers"), ..Card::of(of("imports")) }.note("card.suppliers"),
            "exports" => Card { facts: nations("buyers"), ..Card::of(of("exports")) }.note("card.buyers"),
            "from" | "to" => { let (side, all) = if k == "from" { ("suppliers", "import_share") } else { ("buyers", "exports") }; let s = with(side)?; let mut card = Card::of(num(&s["usd"])).fact(if k == "from" { "#card.share_imports" } else { "#card.share_exports" }, num(&s["share"]), "percent", &link(if k == "from" { "imports" } else { all })); if k == "from" { card = card.fact("#concept.good.import_share", of(all), "percent", &link(all)); } card.fact("#concept.relation", num(&s["relation"]) / 100.0, "opinion", "") }
            "from_share" => { let s = with("suppliers")?; Card::of(num(&s["share"])).fact("#concept.good.imports", num(&s["usd"]), "usd", &link("imports")).fact("#concept.good.import_share", of("import_share"), "percent", &link("import_share")).fact("#concept.relation", num(&s["relation"]) / 100.0, "opinion", "") }
            "import_share" => Card { facts: nations("suppliers"), ..Card::of(of("import_share")) }.note("card.suppliers"),
            "stock" => Card::of(of("stock_weeks")).fact("#concept.good.demand", of("demand"), "money", &link("demand")),
            "reserve" => Card::of(of("reserve_weeks")).fact("#card.reserve_planned", x.reserve_plan.iter().find(|r| r.0.i() == g).map_or(0.0, |r| ratio(r.1, x.dem[g])), "weeks", ""),
            "dependency" => { let t = self.get("trade", json!({}))?; let d = t["dependencies"].as_array()?.iter().find(|d| d["id"] == id)?.clone(); Card::of(num(&d["share"])).fact("#concept.good.import_share", of("import_share"), "percent", &link("import_share")).told("#card.supplier", d["supplier"]["name"].as_str().unwrap_or_default(), d["supplier"]["id"].as_str().unwrap_or_default()).fact("#concept.relation", num(&d["relation"]) / 100.0, "opinion", "relation") }
            _ => return None,
        })
    }

    fn industry(&self, k: &str) -> Option<Card> {
        let (id, extra) = self.ask.item.split_once(':').unwrap_or((self.ask.item, ""));
        let i = self.ctx.data.find_industry(id)?.i();
        let x = &self.c.econ.x;
        if self.st.sec[i] == Sec::Illegal && !self.ask.viewer.omniscient { return None; }
        let a = &x.ind_avg[i];
        let link = |k: &str| format!("industry.{k}/{id}");
        let account = |scale: f64| a.items().into_iter().map(move |(k, v)| CardPart::new(format!("#card.item.{k}"), v * scale).topic(format!("firm.item/{k}"))).filter(|p| p.value.abs() > 1e-9).collect::<Vec<_>>();
        let read = || self.get("industry", json!({"industry": id}));
        Some(match k {
            "output" => Card::of(a.revenue * 12.0).fact("#concept.industry.change", ratio(x.output[i], x.output0[i]) - 1.0, "signed", &link("change")).fact("#concept.industry.load", num(&read()?["load"]), "percent", &link("load")).fact("#card.knowhow", x.knowhow[i], "index", ""),
            "change" => Card::of(ratio(x.output[i], x.output0[i]) - 1.0).fact("#card.cost_change", x.cost[i] - 1.0, "signed", "").fact("#concept.industry.load", num(&read()?["load"]), "percent", &link("load")),
            "profit" => Card::of(a.profit() * 12.0).parts(account(12.0)),
            "margin" => Card::of(ratio(a.profit(), a.revenue)).parts(account(ratio(1.0, a.revenue))),
            "load" => Card::of(num(&read()?["load"])).fact("#concept.industry.supplied", x.infeed[i], "percent", &link("supplied")),
            "supplied" => Card { facts: read()?["inputs"].as_array()?.iter().filter(|g| num(&g["shortage"]) > 0.01).take(5).map(|g| CardPart::new(g["name"].as_str().unwrap_or_default(), num(&g["shortage"])).unit("percent").topic(format!("good.shortage/{}", g["id"].as_str().unwrap_or_default()))).collect(), ..Card::of(x.infeed[i]) }.note("card.missing"),
            "workers" => { let v = read()?; Card { facts: v["regions"].as_array()?.iter().take(5).map(|r| CardPart::new(r["name"].as_str().unwrap_or_default(), num(&r["workers"])).unit("people").topic(r["id"].as_str().unwrap_or_default())).collect(), ..Card::of(num(&v["workers"])) } }
            "concentration" => { let v = read()?; Card { facts: v["firm_list"].as_array()?.iter().take(3).map(|f| CardPart::new(f["name"].as_str().unwrap_or_default(), num(&f["revenue"])).unit("money").topic(f["id"].as_str().unwrap_or_default())).collect(), ..Card::of(num(&v["concentration"])) } }
            "input" => { let v = read()?; let g = v["inputs"].as_array()?.iter().find(|g| g["id"] == extra)?.clone(); Card::of(num(&g["share"])).fact("#concept.good.price_year", num(&g["price_change"]), "signed", &format!("good.price_year/{extra}")).fact("#concept.good.shortage", num(&g["shortage"]), "percent", &format!("good.shortage/{extra}")) }
            "regional" | "regional_workers" => { let v = read()?; let r = v["regions"].as_array()?.iter().find(|r| r["id"] == json!(self.ask.subject))?.clone(); Card::of(num(&r[if k == "regional" { "output" } else { "workers" }])).fact(if k == "regional" { "#card.workers_here" } else { "#card.output_here" }, num(&r[if k == "regional" { "workers" } else { "output" }]), if k == "regional" { "people" } else { "money" }, "") }
            _ => return None,
        })
    }

    fn firm(&self, k: &str) -> Option<Card> {
        let EntityRef::Firm(id) = self.ask.subject else { return Some(Card::default()) };
        let v = self.get("firm", json!({"firm": self.ask.subject}))?;
        let f = self.c.firms.get(id.idx())?;
        let of = |k: &str| num(&v[k]);
        let account = f.pnl_avg.items().into_iter().map(|(k, v)| CardPart::new(format!("#card.item.{k}"), v * 12.0).topic(format!("firm.item/{k}"))).filter(|p| p.value.abs() > 1e-9);
        let link = |k: &str| format!("firm.{k}");
        Some(match k {
            "revenue" => Card::of(of("revenue")).fact("#concept.firm.market_share", of("market_share"), "percent", &link("market_share")),
            "profit" => Card::of(of("profit")).parts(account).total("card.current_pace", f.pnl_avg.profit() * 12.0).past(floats(&f.profit_hist)),
            "value" => Card::of(of("value")).fact("#concept.firm.profit", of("profit"), "money", &link("profit")),
            "debt" => Card::of(of("debt")).fact("#concept.loan_rate", self.c.econ.m.loan_rate, "rate", "loan_rate"),
            "cash" => { if v["cash"].is_null() { return None; } Card::of(of("cash")) }
            "workers" => Card::of(of("workers")),
            "market_share" => Card::of(of("market_share")).fact("#concept.firm.revenue", of("revenue"), "money", &link("revenue")),
            "item" => { let k = self.ask.item; if k == "profit" { Card::of(f.pnl_avg.profit() * 12.0).parts(account) } else { Card::of(f.pnl_avg.items().iter().find(|x| x.0 == k)?.1 * 12.0).fact("#concept.firm.revenue", of("revenue"), "money", &link("revenue")) } }
            "plant" | "plant_load" | "plant_workers" => { let p = v["plants"].as_array()?.iter().find(|p| p["region"] == self.ask.item)?.clone(); Card::of(num(&p[match k { "plant" => "output", "plant_load" => "load", _ => "workers" }])) }
            _ => return None,
        })
    }

    fn trade(&self, k: &str) -> Option<Card> {
        let v = self.get("trade", json!({}))?;
        let list = |k: &str| gather(v["partners"].as_array().into_iter().flatten().map(|p| CardPart::new(p["name"].as_str().unwrap_or_default(), num(&p[k])).topic(p["id"].as_str().unwrap_or_default())).collect(), "#card.other_countries");
        let m = &self.c.econ.m;
        let with = || self.get("trade", json!({"partner": self.ask.item.parse::<u16>().ok()?}));
        let goods = |k: &str, side: &str| { let t = with()?; Some(t[side].as_array()?.iter().take(6).map(|g| CardPart::new(g["name"].as_str().unwrap_or_default(), num(&g["usd"])).unit("usd").topic(format!("good.{k}/{}:{}", g["id"].as_str().unwrap_or_default(), self.ask.item))).collect::<Vec<_>>()) };
        Some(match k {
            "exports" => Card::of(num(&v["exports_usd"])).parts(list("exports_usd")).fact("#card.share_gdp", ratio(m.exports, m.gdp), "percent", "gdp"),
            "imports" => Card::of(num(&v["imports_usd"])).parts(list("imports_usd")).fact("#card.share_gdp", ratio(m.imports, m.gdp), "percent", "gdp"),
            "balance" => Card::of(num(&v["exports_usd"]) - num(&v["imports_usd"])).part("#concept.trade.exports", num(&v["exports_usd"]), "trade.exports").part("#concept.trade.imports", -num(&v["imports_usd"]), "trade.imports"),
            "exports_to" => Card { facts: goods("to", "exports")?, ..Card::of(num(&with()?["exports_usd"])) },
            "imports_from" => Card { facts: goods("from", "imports")?, ..Card::of(num(&with()?["imports_usd"])) },
            "good_exports" | "good_imports" => { let (key, side) = if k == "good_exports" { ("exports", "buyers") } else { ("imports", "suppliers") }; let Some(more) = self.get("good", json!({"good": self.ask.item})) else { return Some(Card::default().note("card.no_data")) }; Card { facts: more[side].as_array()?.iter().take(6).map(|s| CardPart::new(s["name"].as_str().unwrap_or_default(), num(&s["share"])).unit("percent").topic(s["id"].as_str().unwrap_or_default())).collect(), ..Card::of(num(&more[key]) / m.fx) }.note(if side == "buyers" { "card.buyers" } else { "card.suppliers" }) }
            _ => return None,
        })
    }

    fn power(&self, k: &str) -> Option<Card> {
        let v = self.get("energy", json!({}))?;
        let e = &v["electricity"];
        let of = |k: &str| num(&e[k]);
        let name = |s: &Value| s["name"].as_str().unwrap_or_default().to_string();
        Some(match k {
            "demand" => Card::of(of("demand_twh")).fact("#concept.power.output", of("output_twh"), "twh", "power.output").fact("#card.crypto_power", of("crypto_twh"), "twh", ""),
            "output" => Card::of(of("output_twh")).parts(e["sources"].as_array()?.iter().map(|s| CardPart::new(name(s), num(&s["twh"])).topic(format!("power.source/{}", s["id"].as_str().unwrap_or_default())))),
            "imports" => Card { facts: e["partners"].as_array()?.iter().map(|s| CardPart::new(name(s), num(&s["share"])).unit("percent").topic(s["id"].as_str().unwrap_or_default())).collect(), ..Card::of(of("imports_twh")) }.note("card.suppliers"),
            "exports" => Card::of(of("exports_twh")),
            "emissions" => Card::of(num(&v["emissions"]["mt"])).parts(v["emissions"]["sectors"].as_array()?.iter().map(|s| CardPart::new(name(s), num(&s["mt"])))).fact("#card.carbon_person", num(&v["emissions"]["per_person"]), "tonnes", "").fact("#card.carbon_share", num(&v["emissions"]["world_share"]), "percent", "power.world_emissions"),
            "carbon" => { let s = v["emissions"]["sectors"].as_array()?.iter().find(|s| s["id"] == self.ask.item)?.clone(); Card::of(num(&s["mt"])).fact("#card.carbon_part", num(&s["share"]), "percent", "power.emissions") }
            "carbon_person" => Card::of(num(&v["emissions"]["per_person"])).fact("#concept.power.emissions", num(&v["emissions"]["mt"]), "megatonnes", "power.emissions"),
            "cars" | "electric_stock" | "coal_heating" => {
                let f = &v["fleet"];
                if f.is_null() { return Some(Card::default().note("card.no_data")); }
                match k {
                    "cars" => Card::of(num(&f["cars_per_1000"])).fact("#concept.power.electric_stock", num(&f["electric"]), "percent0", "power.electric_stock"),
                    "electric_stock" => Card::of(num(&f["electric"])).fact("#concept.power.electric_cars", num(&f["electric_new"]), "percent0", "power.electric_cars"),
                    _ => Card::of(num(&f["coal"])).fact("#card.homes_gas", num(&f["gas"]), "percent", "").fact("#concept.power.heat_pumps", num(&f["pumps"]), "percent0", "power.heat_pumps"),
                }
            }
            "world_emissions" => Card::of(num(&v["emissions"]["world_gt"])).fact("#concept.power.warming", num(&v["emissions"]["warming_preindustrial"]), "degrees", "power.warming"),
            "warming" => Card::of(num(&v["emissions"]["warming_preindustrial"])).fact("#concept.power.world_emissions", num(&v["emissions"]["world_gt"]), "gigatonnes", "power.world_emissions"),
            "electric_cars" => { let f = &v["fleet"]; if f.is_null() { return Some(Card::default().note("card.no_data")); } Card::of(num(&f["electric_new"])).fact("#card.car_saving", num(&f["saving"]), "signed", "").fact("#card.car_dearer", -num(&f["dearer"]), "signed", "").fact("#card.car_support", num(&f["support"]), "signed", "policy.support_electric_cars").fact("#card.car_other", num(&f["other"]), "signed", "").fact("#card.car_goal", num(&f["goal"]), "percent", "").fact("#card.car_stock", num(&f["electric"]), "percent", "").fact("#card.battery", num(&f["battery"]), "dollars", "").note("card.car_choice") }
            "heat_pumps" => { let f = &v["fleet"]; if f.is_null() { return Some(Card::default().note("card.no_data")); } Card::of(num(&f["pumps"])).fact("#card.pumps_new", num(&f["pumps_new"]), "percent", "").fact("#card.homes_gas", num(&f["gas"]), "percent", "").fact("#card.homes_coal", num(&f["coal"]), "percent", "") }
            "lorries" => { let f = &v["fleet"]; if f.is_null() { return Some(Card::default().note("card.no_data")); } Card::of(num(&f["lorries"])).fact("#card.lorries_new", num(&f["lorries_new"]), "percent", "") }
            "gas_demand" => Card::of(num(&v["gas"]["demand_twh"])).fact("#concept.good.import_share", num(&v["gas"]["import_share"]), "percent", "good.import_share/natural_gas"),
            "source" => { let s = e["sources"].as_array()?.iter().find(|s| s["id"] == self.ask.item)?.clone(); Card::of(num(&s["twh"])).fact("#card.share_power", num(&s["share"]), "percent", "power.output").fact("#card.load", num(&s["load"]), "percent", "").fact("#card.cost_change", num(&s["cost_change"]), "signed", "") }
            _ => return None,
        })
    }

    fn housing(&self, k: &str) -> Option<Card> {
        let v = self.get("housing", json!({}))?;
        let here = self.home().and_then(|r| v["regions"].as_array().into_iter().flatten().find(|x| x["id"] == json!(EntityRef::Region(r.id))).cloned());
        let m = &v["mortgages"];
        let of = |k: &str| num(&v[k]);
        let x = &self.c.econ.x;
        if let Some(r) = here {
            let of = |k: &str| num(&r[k]);
            return Some(match k {
                "price" => Card::of(of("price")).fact("#concept.home.year", of("price_change"), "signed", "home.year").fact("#card.hope", of("expected"), "signed", "").fact("#card.flats", of("flats"), "people", ""),
                "year" => Card::of(of("price_change")).fact("#card.hope", of("expected"), "signed", ""),
                "income" => Card::of(of("price_income")),
                "building" => Card::of(of("building")).fact("#card.started", of("started"), "people1", "").fact("#concept.home.finished", of("finished"), "people1", "home.finished"),
                _ => return None,
            });
        }
        let index: Vec<f64> = v["history"]["price"].as_array()?.iter().map(num).collect();
        Some(match k {
            "price" => { let now = index.last().copied().unwrap_or(1.0).max(1e-9); Card::of(of("price")).past(index.iter().map(|i| i / now * of("price"))).fact("#concept.home.rate", num(&m["average_rate"]), "rate", "home.rate").fact("#concept.home.building", of("building"), "people", "home.building").fact("#card.rent", of("rent_index"), "index", "") }
            "year" => {
                let regions = v["regions"].as_array()?;
                let all: f64 = regions.iter().map(|r| num(&r["flats"])).sum::<f64>().max(1e-9);
                let pace = regions.iter().map(|r| num(&r["price_change"]) * num(&r["flats"])).sum::<f64>() / all;
                Card::of(if index.len() <= 12 { pace } else { of("year_change") }).fact("#card.real_index", of("real_index"), "index", "")
            }
            "income" => Card::of(of("price_income")).fact("#concept.home.price", of("price"), "homes", "home.price"),
            "building" => Card::of(of("building")).fact("#card.started", of("started_month"), "people1", "").fact("#card.delay", of("delay_months"), "months", ""),
            "finished" => Card::of(of("finished_month")).fact("#card.flats", of("flats"), "people", ""),
            "owners" => Card::of(of("owners")),
            "mortgages" => Card::of(num(&m["debt"])).fact("#card.loan_to_value", num(&m["loan_to_value"]), "percent", ""),
            "mortgages_gdp" => Card::of(num(&m["debt_gdp"])),
            "rate" => Card::of(num(&m["average_rate"])).fact("#card.rate_fixed", num(&m["fixed_rate"]), "rate", "bond_yield").fact("#card.rate_variable", num(&m["variable_rate"]), "rate", "loan_rate").fact("#concept.home.fixed", num(&m["fixed_share"]), "percent", "home.fixed"),
            "new" => Card::of(num(&m["new_month"])).fact("#policy.down_payment", self.policy(self.st.p.down_payment), "percent", "policy.down_payment"),
            "default" => Card::of(num(&m["default_rate"])).fact("#card.losses", num(&m["losses_year"]), "money", "").fact("#card.jobless_above", (self.c.econ.m.unemployment - x.homes.calm).max(0.0), "percent", "unemployment"),
            "fixed" => Card::of(num(&m["fixed_share"])),
            _ => return None,
        })
    }

    fn works(&self, k: &str) -> Option<Card> {
        let (c, r) = (self.c, upkeep_rules(self.ctx.data));
        let u = &c.econ.x.upkeep;
        if !u.ready { return None; }
        let gdp = (c.econ.m.gdp_real / u.unit.max(1e-12)).max(1e-9);
        let each = |card: Card, unit: &str, link: bool, f: &dyn Fn(&Built, usize) -> f64| (0..5).fold(card, |card, k| card.fact(&format!("#works.{}", WORKS[k]), f(&c.asset(k), k), unit, &if link { format!("works.condition/{}", WORKS[k]) } else { String::new() }));
        Some(match k {
            "condition" if self.ask.item.is_empty() => each(Card::of((0..5).map(|k| c.asset(k).condition()).sum::<f64>() / 5.0).fact("#card.state_start", (0..5).map(|k| c.asset(k).start).sum::<f64>() / 5.0, "percent", ""), "percent", true, &|a, _| a.condition()),
            "condition" => {
                let k = WORKS.iter().position(|x| *x == self.ask.item)?;
                let a = c.asset(k);
                Card::of(a.condition()).fact("#card.state_start", a.start, "percent", "").fact("#works.good", a.good, "percent", "").fact("#works.fair", a.fair, "percent", "").fact("#works.poor", a.poor(), "percent", &format!("works.poor/{}", WORKS[k])).fact("#card.works_ahead", crate::upkeep::ahead(self.ctx.data, c)[k], "percent", &format!("works.ahead/{}", WORKS[k])).fact("#card.works_strain", u.strain(k, a.stock, r) - 1.0, "signed", "")
            }
            "backlog" if self.ask.item.is_empty() => (0..5).fold(Card::of(c.backlog(r) / gdp), |card, k| card.fact(&format!("#works.{}", WORKS[k]), c.asset(k).backlog(r) / gdp, "percent", &format!("works.backlog/{}", WORKS[k]))),
            "backlog" | "poor" | "ahead" => {
                let i = WORKS.iter().position(|x| *x == self.ask.item)?;
                let a = c.asset(i);
                let at = format!("works.condition/{}", WORKS[i]);
                match k {
                    "backlog" => Card::of(a.backlog(r) / gdp).fact("#works.poor", a.poor(), "percent", &format!("works.poor/{}", WORKS[i])).fact("#works.fair", a.fair, "percent", ""),
                    "poor" => Card::of(a.poor()).fact("#works.good", a.good, "percent", "").fact("#works.fair", a.fair, "percent", "").fact("#card.works_now", a.condition(), "percent", &at),
                    _ => Card::of(crate::upkeep::ahead(self.ctx.data, c)[i]).fact("#card.works_now", a.condition(), "percent", &at).fact("#concept.works.paid", u.bought / u.bill.max(1e-12), "percent", "works.paid"),
                }
            }
            "freight" => Card::of(c.haulage(r)).fact("#works.roads", c.asset(ROADS).condition(), "percent", "works.condition/roads").fact("#works.rail", c.asset(RAIL).condition(), "percent", "works.condition/rail"),
            "paid" => {
                let b = crate::upkeep::buys(r, bureau_rules(self.ctx.data), c);
                let mut card = Card::of(u.bought / u.bill.max(1e-12)).fact("#card.works_need", u.bill / gdp, "percent", "").fact("#card.works_spent", u.paid / gdp, "percent", "policy.upkeep_share");
                if u.timely + u.late > 0.0 { card = card.fact("#card.works_timely", u.timely / gdp, "percent", "").fact("#card.works_late", u.late / gdp, "percent", ""); }
                card.fact("#card.works_skill", b.skill - 1.0, "signed", "office_work/regions").fact("#card.works_graft", b.honest - 1.0, "signed", "bribery/tenders").fact("#card.works_urgent", u.urgent / gdp, "percent", "works.breakdowns")
            }
            "dark" => Card::of(c.darkness(r) * 8760.0).fact("#card.state_start", u.dark0 * 8760.0, "number", "").fact("#works.grid", c.asset(GRID).condition(), "percent", "works.condition/grid"),
            "breakdowns" => {
                let year: Vec<&Breakdown> = u.list.iter().filter(|x| self.w.date.months_since(x.date) < 12).collect();
                let card = Card::of(year.len() as f64).fact("#card.works_dead", year.iter().map(|x| x.dead).sum(), "people", "");
                each(card, "number", false, &|_, k| year.iter().filter(|x| x.kind as usize == k).count() as f64)
            }
            _ => return None,
        })
    }

    fn region(&self, k: &str) -> Option<Card> {
        let r = self.home()?;
        let e = &r.econ;
        if k == "eff" { return Some(Card::of(e.eff).fact("#concept.region.transport", e.transport, "percent", "region.transport").fact("#concept.region.power", e.power, "percent", "region.power").fact("#concept.region.digital", e.digital, "percent", "region.digital").fact("#concept.region.damage", r.damage, "percent", "region.damage")); }
        Some(match k {
            "transport" => Card::of(e.transport).fact("#works.roads", e.assets[ROADS].condition(), "percent", "works.condition/roads").fact("#works.rail", e.assets[RAIL].condition(), "percent", "works.condition/rail"),
            "power" => Card::of(e.power).fact("#works.grid", e.assets[GRID].condition(), "percent", "works.condition/grid"), "digital" => Card::of(e.digital), "housing" => Card::of(e.housing),
            "damage" => Card::of(r.damage),
            "gdp" => Card::of(e.gdp_y).fact("#card.share_gdp", ratio(e.gdp_y, self.c.regions.iter().map(|r| r.econ.gdp_y).sum::<f64>()), "percent", "gdp"),
            _ => return None,
        }.fact("#concept.region.eff", e.eff, "index", ""))
    }

    fn gang(&self, k: &str) -> Option<Card> {
        let at = if self.ask.item.is_empty() { json!(self.c.id) } else { json!(self.ask.item.parse::<u16>().ok()?) };
        let v = view::query(self.st, self.w, self.ctx, self.ask.viewer, "shadow", &json!({"country": at, "lang": self.ask.lang}))?.ok()?;
        let g = v["gangs"].as_array()?.iter().find(|g| g["id"] == json!(self.ask.subject))?.clone();
        Some(match k {
            "influence" => Card::of(num(&g["influence"])).fact("#concept.gang.power", num(&g["power"]), "percent", &format!("gang.power/{}", self.ask.item)),
            "power" => Card::of(num(&g["power"])).fact("#concept.gang.heat", num(&g["heat"]), "percent", &format!("gang.heat/{}", self.ask.item)),
            "heat" => Card::of(num(&g["heat"])),
            _ => return None,
        })
    }

    fn coin(&self, k: &str) -> Option<Card> {
        let v = self.get("crypto", json!({}))?;
        if k == "miner" { let id: u16 = self.ask.item.parse().ok()?; let m = v["miners"].as_array()?.iter().find(|m| m["id"] == json!(EntityRef::Country(CountryId(id))))?.clone(); return Some(Card::of(num(&m["twh"])).fact("#card.share_miners", num(&m["share"]), "percent", "")); }
        let (code, who) = self.ask.item.split_once(':').unwrap_or((self.ask.item, ""));
        let m = v["coins"].as_array()?.iter().find(|m| m["code"] == code)?.clone();
        let link = |k: &str| format!("coin.{k}/{code}");
        let history: Vec<f64> = m["history"].as_array()?.iter().map(num).collect();
        Some(match k {
            "price" => Card::of(num(&m["price"])).past(history).fact("#concept.coin.trust", num(&m["trust"]), "percent", &link("trust")).fact("#concept.coin.market", num(&m["market_usd"]), "usd", &link("market")),
            "change" if m["month_change"].is_null() => Card::words(FIRST_MONTH),
            "change" => Card::of(num(&m["month_change"])).fact("#card.year_change", num(&m["year_change"]), "signed", ""),
            "market" => Card::of(num(&m["market_usd"])).fact("#concept.coin.price", num(&m["price"]), "coin", &link("price")),
            "trust" => Card::of(num(&m["trust"])),
            "privacy" => Card::of(num(&m["privacy"])),
            "ours" => { if m["ours"].is_null() { return None; } Card::of(num(&m["ours"]["usd"])) }
            "holder" => Card::of(num(&m["holders"].as_array()?.iter().find(|h| h["id"] == who)?["usd"])),
            _ => return None,
        })
    }

    fn project(&self, k: &str) -> Option<Card> {
        let n: usize = self.ask.item.parse().ok()?;
        let p = self.w.network.projects.get(n).filter(|p| p.owner == self.c.id)?;
        Some(match k {
            "progress" => Card::of(p.progress).fact("#card.project_months", p.months as f64, "months", "").fact("#card.project_left", ((1.0 - p.progress) * p.months as f64).ceil(), "months", "").fact("#concept.funding", self.c.econ.x.funding, "percent", "funding"),
            "cost" => Card::of(p.cost).fact("#card.spent", p.spent, "money", "").told("#card.contractor", p.contractor.map(|f| self.w.name(self.ctx.data, EntityRef::Firm(f), self.ask.lang)).unwrap_or_default(), &p.contractor.map(|f| EntityRef::Firm(f).to_string()).unwrap_or_default()),
            _ => return None,
        })
    }
}

pub fn card(st: &Stat, w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { Look { st, w, ctx, ask, c: if LATE.contains(&ask.concept) { w.late() } else { w }.country(ask.country) }.card() }
