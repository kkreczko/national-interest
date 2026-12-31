use super::{Seat, past, tidy};
use ni_core::prelude::*;
use ni_economy::{firms, stat::Stat};
use ni_llm::{Request, prompts};
use ni_market::{belief, corporate, rules::rules as market_rules};

pub fn seats(e: &Engine, covers: impl Fn(&Country) -> bool) -> Vec<FirmId> {
    let (w, rules) = (&e.world, &MindRules::of(&e.data).firm);
    let world: f64 = w.countries.iter().filter(|c| c.alive()).map(|c| c.econ.m.gdp / c.econ.m.fx.max(1e-12)).sum();
    let mut out = vec![];
    for c in w.countries.iter().filter(|c| c.alive() && covers(c)) {
        let mut top: Vec<&Firm> = c.firms.iter().filter(|f| asked(e, f) && f.revenue_y / c.econ.m.fx.max(1e-12) >= rules.least * world).collect();
        top.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y).then(a.id.cmp(&b.id)));
        out.extend(top.into_iter().take(rules.most).map(|f| f.id));
    }
    out
}
fn asked(e: &Engine, f: &Firm) -> bool { !f.bankrupt && e.data.industries[f.industry.i()].sector != "public" }
pub fn stands(e: &Engine, seat: &Seat) -> bool { of(seat).is_some_and(|f| e.world.countries.get(f.country().i()).is_some_and(|c| c.alive() && c.firms.get(f.idx()).is_some_and(|x| asked(e, x)))) }
pub fn of(seat: &Seat) -> Option<FirmId> { match seat.field.parse() { Ok(EntityRef::Firm(f)) => Some(f), _ => None } }
pub fn head(w: &World, id: FirmId) -> Option<PersonId> { w.firm(id).ceo.filter(|p| w.person(*p).active()) }

struct Case { options: Vec<Candidate>, usual: Vec<bool>, facts: Vec<Value> }
impl Case {
    fn tell(&mut self, facts: Value) { *self.facts.last_mut().unwrap() = facts; }
    fn add(&mut self, action: &str, params: Value, key: &str, args: Args, usual: bool) { self.options.push(Candidate { action: action.into(), params, value: Default::default(), key: key.into(), args }); self.usual.push(usual); self.facts.push(Value::Null); }
}

fn case(e: &Engine, id: FirmId) -> Case {
    let (w, d) = (&e.world, &e.data);
    let rules = &MindRules::of(d).firm;
    let mut out = Case { options: vec![], usual: vec![], facts: vec![] };
    if !w.country(id.country()).alive() || !asked(e, w.firm(id)) { return out; }
    let st = Stat::new(d);
    let market = market_rules(d);
    let (c, f) = (w.country(id.country()), w.firm(id));
    let (wish, means) = firms::plan(&st, d, c, f);
    for k in rules.paces.iter().filter(|k| wish > 0.0 && (**k < 1.0 || means >= wish * **k)) { out.add(INVEST, json!({"pace": k}), "minds.firm.invest", args! {"pace" => (k * 100.0).round() as i64}, false); out.tell(json!({"investment_in_a_month": (wish * k).round()})); }
    let floats = corporate::floats(market, c, d, w.date);
    if floats.iter().any(|x| x.1 == id.idx()) {
        let room = corporate::rooms(market, w);
        let (value, sold, fresh) = corporate::appraise(market, c, &w.market.kin, &room, id.idx(), w.date);
        if sold >= market.corporate.least {
            out.add(LIST, json!({}), "minds.firm.list", args! {}, corporate::debutant(market, c, &w.market.kin, &room, w.date, &floats) == Some(id.idx()));
            out.tell(json!({"value_of_the_company": value.round(), "part_sold": (sold * 1e3).round() / 1e3, "new_cash_for_the_company": fresh.round(), "cash_for_the_present_owners": (value * market.corporate.opening * sold - fresh).round()}));
        }
    }
    if let Some(l) = c.market.of(id.idx()).filter(|_| c.market.closed == 0) {
        if corporate::may_raise(market, f, l, w.date) {
            let tidy = |q: f64| (q * 1e3).round() / 1e3;
            let fits = |q: f64| corporate::issued(market, c.econ.m.gdp, c.market.abroad[2], l, q).map(tidy);
            let need = corporate::need(market, belief::shift(market, c), f, l).and_then(|n| fits(n.0));
            let mut sizes: Vec<f64> = rules.issues.iter().filter_map(|q| fits(*q)).chain(need).collect();
            sizes.sort_by(f64::total_cmp);
            sizes.dedup();
            for q in sizes { out.add(ISSUE, json!({"share": q}), "minds.firm.issue", args! {"share" => (q * 1e3).round() / 10.0}, need == Some(q)); let (new, back) = corporate::proceeds(market, f, l, q); out.tell(json!({"new_cash": new.round(), "debt_repaid_from_it": back.round()})); }
        }
        let preys = corporate::preys(market, w);
        let mut open = corporate::reach(market, &st, w, id, &preys);
        if !open.is_empty() {
            let usual = corporate::hunted(market, &st, w, id, &preys);
            open.sort_by_key(|p| Some(p.0) != usual);
            for (p, price, hostile) in open.into_iter().take(rules.preys) {
                let it = EntityRef::Firm(p);
                out.add(TAKEOVER, json!({"firm": it}), "minds.firm.bid", args! {"firm" => it}, usual == Some(p));
                let (home, x) = (w.country(p.country()), w.firm(p));
                let k = c.econ.m.fx / home.econ.m.fx.max(1e-12);
                out.tell(json!({"price": (price * c.econ.m.fx).round(), "its_revenue_in_a_year": (x.revenue_y * k).round(), "its_profit_in_a_year": (x.profit_y * k).round(), "its_debt": (x.debt * k).round(), "its_state": w.name(d, EntityRef::Country(home.id), &w.settings.lang), "against_the_will_of_its_owners": hostile}));
            }
        }
    }
    if let Some(p) = head(w, id) {
        let (can, usual) = ni_people::react::company(w, d, p, id);
        for (act, to) in can {
            let mut a = args! {"who" => EntityRef::Person(p)};
            if let Some(to) = to { a.insert(if act == "finance" { "party" } else { "haven" }.into(), json!(to)); }
            out.add(PRESS, json!({"act": act}), &format!("minds.firm.{act}"), a, usual == Some(act));
        }
    }
    out
}

fn briefing(e: &Engine, seat: &Seat, id: FirmId) -> Value {
    let (w, d, lang) = (&e.world, &e.data, e.world.settings.lang.as_str());
    let (c, f, m) = (w.country(id.country()), w.firm(id), &w.country(id.country()).econ.m);
    let round = |x: f64| (x * 1e4).round() / 1e4;
    let name = |x: EntityRef| w.name(d, x, lang);
    let (wish, means) = firms::plan(&Stat::new(d), d, c, f);
    let industry = &d.industries[f.industry.i()];
    let half = |n: usize| (f.profit_hist.len() >= n + 12).then(|| f.profit_hist.iter().rev().skip(n).take(12).map(|v| *v as f64).sum::<f64>().round());
    let head = head(w, id).map(|p| { let x = w.person(p); json!({"name": name(EntityRef::Person(p)), "ambition": round(x.traits.ambition), "greed": round(x.traits.greed), "courage": round(x.traits.courage), "integrity": round(x.traits.integrity), "opinion_of_the_governments_course": round(ni_people::attitude::feeling(w, p, ni_people::rules::rules(&e.data)))}) });
    let shares = c.market.of(id.idx()).map(|l| json!({"on_the_exchange_since": l.since.year(), "market_value": l.last.round(), "value_analysts_find_fair": (l.fair * belief::shift(market_rules(d), c).exp()).round(), "credit_rating_0_to_1": Some(l.rating).filter(|x| *x > 0.0).map(round), "held_abroad": round(l.foreign()), "months_since_last_issue_or_purchase": if l.moved.0 == 0 { json!("never") } else { json!(w.date.months_since(l.moved)) }}));
    let plants = c.econ.plants.iter().filter(|p| p.owner == Some(id)).fold((0.0, 0.0), |s, p| (s.0 + p.capacity, s.1 + p.capacity * p.utilization));
    let mut rivals: Vec<&Firm> = c.firms.iter().filter(|x| !x.bankrupt && x.id != id && x.industry == f.industry).collect();
    rivals.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y).then(a.id.cmp(&b.id)));
    json!({
        "date": format!("{}-{:02}", w.date.year(), w.date.month()), "company": f.name, "industry": if lang == "pl" { &industry.name_pl } else { &industry.name_en }, "ownership": f.ownership, "head": head,
        "owners": f.owners.iter().filter(|o| !matches!(o.0, EntityRef::Gang(_))).map(|(o, s)| json!({"name": name(*o), "share": round(*s)})).collect::<Vec<_>>(),
        "books_in_millions_of_the_currency": {"currency": c.currency.code, "revenue_in_a_year": f.revenue_y.round(), "profit_in_a_year": f.profit_y.round(), "profit_last_12_months": half(0), "profit_12_months_before": half(12), "debt": f.debt.round(), "cash": c.econ.ledger.balance(f.acc).round(), "planned_investment_in_a_month": wish.round(), "cash_and_new_credit_for_investment_in_a_month": means.round()},
        "workers_in_thousands": round(f.workers), "share_of_the_home_market": round((f.revenue_y / (c.econ.x.ind_avg[f.industry.i()].revenue * 12.0).max(1e-9)).min(1.0)), "use_of_capacity": round(plants.1 / plants.0.max(1e-9)), "largest_rivals_at_home": rivals.into_iter().take(MindRules::of(d).named).map(|x| json!({"name": x.name, "revenue_in_a_year": x.revenue_y.round()})).collect::<Vec<_>>(), "shares": shares.unwrap_or_else(|| json!("not on the exchange")),
        "country": {"name": name(EntityRef::Country(c.id)), "growth": round(m.growth), "inflation": round(m.inflation), "unemployment": round(m.unemployment), "loan_rate": round(m.loan_rate), "business_confidence": round(m.business_confidence), "corporate_tax": round(c.policy(d.policy("corporate_tax"))), "business_regulation_0_to_1": round(c.policy(d.policy("business_regulation"))), "demand_in_the_industry_against_usual": c.econ.x.busy.get(f.industry.i()).map(|x| round(*x))},
        "what_the_board_did_before": past(e, seat), "recent_events": ni_cabinet::public_news(w, &e.ctx(), c.id),
    })
}

pub fn question(e: &Engine, seat: &Seat) -> Option<(EntityRef, Vec<Candidate>, Request)> {
    let id = of(seat)?;
    let (w, lang, rules) = (&e.world, e.world.settings.lang.as_str(), MindRules::of(&e.data));
    let Case { options, usual, facts } = case(e, id);
    if options.is_empty() { return None; }
    let list: Vec<Value> = options.iter().enumerate().map(|(i, o)| { let mut v = json!({"option": i, "move": w.render(&e.data, lang, &o.key, &o.args), "usual": usual[i]}); for (k, x) in facts[i].as_object().into_iter().flatten() { v[k] = x.clone(); } v }).collect();
    let q = prompts::firm(lang, &w.firm(id).name, &w.name(&e.data, EntityRef::Country(id.country()), lang), super::months(e, seat), rules.moves[&MindKind::Firm], &tidy(briefing(e, seat, id)), &json!(list), rules.answer_limit[&MindKind::Firm]);
    Some((actor(w, id), options, q))
}
pub fn actor(w: &World, id: FirmId) -> EntityRef { head(w, id).map_or(EntityRef::Firm(id), EntityRef::Person) }

pub fn rules(e: &Engine, seat: &Seat) -> Vec<Candidate> {
    let Some(id) = of(seat) else { return vec![] };
    let x = case(e, id);
    x.options.into_iter().zip(x.usual).filter(|x| x.1).map(|x| x.0).collect()
}
pub fn check(e: &Engine, seat: &Seat, o: &Candidate) -> Result<(), String> {
    if of(seat).is_some_and(|id| case(e, id).options.iter().any(|x| x.action == o.action && x.params == o.params)) { Ok(()) } else { Err("this move is no longer possible".into()) }
}
