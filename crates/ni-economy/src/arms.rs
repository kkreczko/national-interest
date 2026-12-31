use crate::{stat::*, trade};
use ni_core::prelude::*;
use rayon::prelude::*;

pub const ACTIONS: [&str; 5] = ["force_plan", "arms_order", "arms_cancel", "war_economy", "crisis_shield"];
const CIVIL: [(&str, &str); 6] = [("car_ind", "arms_ind"), ("parts_ind", "arms_ind"), ("machinery_ind", "arms_ind"), ("transport_equipment", "arms_ind"), ("appliance_ind", "arms_ind"), ("electronics_ind", "advanced_arms")];
const REACH: f64 = 0.45;
const YIELD: f64 = 0.6;
const WEEKS: f64 = 4.0;
const OPEN: f64 = 0.05;

#[derive(Clone, Debug)]
pub struct Class { pub id: String, pub good: GoodId, pub price: f64, pub months: i32 }

pub fn classes(d: &GameData) -> Vec<Class> {
    let mut v = vec![];
    let mut add = |id: String, good: &str, price: f64, months: i32| if price > 0.0 && let Some(g) = d.find_good(good) { v.push(Class { id, good: g, price, months }) };
    let list = |file: &str, key: &str| d.extra(file).and_then(|x| x[key].as_array().cloned()).unwrap_or_default();
    let name = |x: &Value| x["id"].as_str().unwrap_or_default().to_string();
    let price = |x: &Value| x["price"].as_f64().unwrap_or(0.0);
    for x in list("military/arms.json", "gear") { let p = price(&x); add(name(&x), x["good"].as_str().unwrap_or("military_vehicles"), p, if p > 3.0 { 14 } else { 6 }); }
    for x in list("military/air.json", "roles") { let k = name(&x); add(format!("air.{k}"), if k == "drone" { "drones" } else { "aircraft" }, price(&x), if k == "drone" { 8 } else { 26 }); }
    for x in list("military/navy.json", "ships") { add(format!("navy.{}", name(&x)), "warships", price(&x), x["build"].as_i64().unwrap_or(30) as i32); }
    for x in list("military/strategic.json", "stores") { let k = name(&x); add(format!("store.{k}"), if k == "drones" { "drones" } else { "advanced_weapons" }, price(&x), 10); }
    v
}

fn maker(st: &Stat, g: usize) -> usize { st.makers[g][0].0 }
pub fn able(st: &Stat, c: &Country, g: usize) -> f64 { crate::month::capacity(st, c)[g] }
fn usd(c: &Country, g: usize) -> f64 { c.econ.x.pd[g] / c.econ.m.fx.max(1e-12) }
fn free(orders: &[ArmsOrder], made: f64, k: &Class) -> f64 {
    let busy: f64 = orders.iter().filter(|o| o.good == k.good && o.seller.is_none() && o.state == OrderState::Open).map(|o| (o.count - o.ready) * o.unit / (o.months - o.lead).max(1) as f64 / 4.0).sum();
    (made * 0.8 - busy).max(0.0)
}

pub struct Deal { pub class: Class, pub count: f64, pub seller: Option<CountryId>, pub firm: Option<FirmId>, pub months: i32, pub lead: i32, pub unit: f64, pub cost: f64, pub offset: f64, pub licence: bool }

pub fn deal(st: &Stat, d: &GameData, w: &World, cmd: &Command) -> Result<Deal, String> {
    let me = cmd.actor;
    let c = w.country(me);
    let id = cmd.str("class")?;
    let class = classes(d).into_iter().find(|k| k.id == id).ok_or(format!("unknown equipment class {id}"))?;
    let count = cmd.num("count")?.clamp(1.0, 1e6).round();
    let g = class.good.i();
    let given = |k: &str| cmd.params.get(k).is_some_and(|v| !v.is_null() && v.as_str() != Some(""));
    let seller = if given("seller") { Some(cmd.country(d, "seller")?).filter(|s| *s != me) } else { None };
    let firm = if given("firm") { match cmd.entity("firm")? { EntityRef::Firm(f) => Some(f), _ => return Err("this is not a firm".into()) } } else { None };
    let from = w.country(seller.unwrap_or(me));
    if let Some(f) = firm && (f.country() != from.id || from.firms.get(f.idx()).is_none_or(|x| x.bankrupt || x.industry.i() != maker(st, g))) { return Err("this firm does not make such equipment".into()); }
    let licence = cmd.flag("licence") && seller.is_some();
    let offset = if seller.is_some() { cmd.num("offset").unwrap_or(0.0).clamp(0.0, 0.5) } else { 0.0 };
    if able(st, from, g) <= 1e-9 { return Err(if seller.is_some() { "this country does not make such equipment" } else { "we have no industry able to build it" }.into()); }
    if let Some(s) = seller {
        let bans = trade::Bans::new(d, w);
        if bans.banned(me.i(), s.i(), g) || bans.tech(me.i(), s.i()) { return Err("selling these arms to us is banned".into()); }
        if w.diplomacy.score(me, s) < if licence { 25.0 } else { 0.0 } { return Err("the seller does not trust us enough to sell this".into()); }
        if trade::way(st, w, s, me, g).open < OPEN { return Err("there is no route for the deliveries".into()); }
        if offset > 0.0 && c.econ.plants.iter().all(|p| p.industry.i() != maker(st, g)) { return Err("we have no plants able to take part of the production".into()); }
    }
    let unit = class.price * if licence { 1.12 } else { 1.0 } * (1.0 + 0.25 * offset) * habits(d).fetched(seller.is_some());
    let need = count * class.price;
    let h = habits(d);
    let weekly = h.weekly(&from.econ.x.arms.orders, able(st, from, g), &class, seller.is_some());
    let lead = if licence { class.months + 6 } else { class.months };
    let months = h.months(lead, need, weekly);
    let cost = count * unit * usd(from, g) * c.econ.m.fx;
    Ok(Deal { class, count, seller, firm, months, lead, unit, cost, offset, licence })
}

pub fn defs() -> Vec<ActionDef> {
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    vec![
        action("economy.arms_order", "military", false, vec![param("class", ParamKind::Text), param("count", num(1.0, 1e6, "count")), optional("seller", ParamKind::Country), optional("firm", ParamKind::Entity { kinds: vec!["firm".into()] }), optional("offset", num(0.0, 0.5, "share")), optional("licence", ParamKind::Bool)]),
        action("economy.arms_cancel", "military", false, vec![param("order", num(0.0, 1e9, ""))]),
        action("economy.force_plan", "military", false, vec![param("share", num(0.001, 1.0, "gdp")), param("years", num(1.0, 15.0, "years")), optional("kit", num(1.0, 4.0, "count"))]),
        action("economy.war_economy", "military", false, vec![param("level", num(0.0, 1.0, "share"))]),
        action("economy.crisis_shield", "finance", false, vec![param("furlough", num(0.0, 1.0, "share")), param("grants", num(0.0, 1.0, "share"))]),
    ]
}

fn order_at(w: &World, cmd: &Command) -> Result<usize, String> { let id = cmd.num("order")? as u32; w.country(cmd.actor).econ.x.arms.orders.iter().position(|o| o.id == id && matches!(o.state, OrderState::Open | OrderState::Blocked)).ok_or("we have no such order".into()) }

pub fn preview(st: &Stat, d: &GameData, w: &World, cmd: &Command, kind: &str) -> Result<Preview, String> {
    let me = cmd.actor;
    let c = w.country(me);
    let y = c.econ.m.gdp.max(1e-9);
    let mut p = Preview::default();
    match kind {
        "arms_order" => {
            let q = deal(st, d, w, cmd)?;
            p.cost.money = q.cost;
            p.cost.capital = 1.0 + (q.cost / y * 200.0).min(6.0);
            p.effects.insert("months".into(), q.months as f64);
            p.effects.insert("unit_price".into(), q.cost / q.count);
            p.effects.insert("yearly_cost".into(), q.cost / (q.months as f64 / 12.0).max(1.0));
            if q.months > q.lead + 60 { p.warnings.push("warn.slow_factories".into()); }
            if q.cost / (q.months as f64 / 12.0).max(1.0) > 0.01 * y { p.warnings.push("warn.costly_arms".into()); }
        }
        "arms_cancel" => { let o = &c.econ.x.arms.orders[order_at(w, cmd)?]; p.cost.money = 0.1 * (o.count - o.ready) * o.unit * usd(c, o.good.i()) * c.econ.m.fx; p.warnings.push("warn.cancel_fee".into()); }
        "force_plan" => {
            let now = c.policies[d.policy("spend_military").i()].max(1e-4);
            let (share, years) = (cmd.num("share")?.clamp(0.001, now.max(0.15)), cmd.num("years")?.clamp(1.0, 15.0));
            let kit = cmd.num("kit").unwrap_or(1.0).clamp(1.0, 4.0);
            if (share / now - 1.0).abs() < 0.01 && kit < 1.05 { return Err("the plan changes nothing: the army already gets that much".into()); }
            let men = (share / now).sqrt();
            let value = { let (full, missing) = crate::buildup::worth(d, c); full * (men * kit - 1.0).max(0.0) + missing };
            p.cost.capital = 3.0 + 3.0 * (share / now - 1.0).abs().min(3.0);
            p.effects.insert("share".into(), share);
            p.effects.insert("personnel".into(), (c.military.personnel * men).round());
            p.effects.insert("recruits_most".into(), crate::buildup::recruits(d, c).round());
            p.effects.insert("industry_months".into(), crate::buildup::months(st, d, w, me, value) as f64);
            if men * c.military.personnel > crate::buildup::recruits(d, c).max(c.military.personnel) { p.warnings.push("warn.force_plan_people".into()); }
            if crate::buildup::bounded(st, d, w, me, share, 1.0).spend < 0.95 * share && share > now { p.warnings.push("warn.force_plan_purse".into()); }
            if crate::buildup::months(st, d, w, me, value) as f64 > years * 12.0 + 1.0 { p.warnings.push("warn.force_plan_industry".into()); }
        }
        "war_economy" => {
            let v = cmd.num("level")?.clamp(0.0, 1.0);
            let war = at_war(w, me);
            if v > 0.3 && !war && c.politics.stability < 0.9 { p.warnings.push("warn.war_economy_peace".into()); }
            p.cost.capital = 4.0 + 14.0 * (v - c.econ.x.arms.level).abs() * if war { 0.5 } else { 1.0 };
            p.effects.insert("civil_capacity".into(), -REACH * v);
            for g in [3u8, 0] { p.losers.push((EntityRef::Group(me, g), -0.3 * v, "why.war_economy".into())); }
        }
        _ => {
            let (a, b) = (cmd.num("furlough")?.clamp(0.0, 1.0), cmd.num("grants")?.clamp(0.0, 1.0));
            if c.econ.x.curb.calm() && a + b > 0.0 { return Err("the shield works only while restrictions are in force".into()); }
            p.cost.capital = 2.0;
            p.effects.insert("yearly_cost".into(), shield_cost(st, c, a, b) * 12.0);
        }
    }
    Ok(p)
}

fn shield_cost(st: &Stat, c: &Country, a: f64, b: f64) -> f64 {
    let x = &c.econ.x;
    c.econ.plants.iter().map(|p| { let i = p.industry.i(); let k = crate::week::curbed(st, x, &x.felt(), i); let part = p.capacity * x.run0.get(i).copied().unwrap_or(0.8) * k * 4.0; part * (a * x.crew[i] * x.pay[i] * x.wage[0] + b * x.margin0[i].max(0.0) * c.econ.m.cpi) }).sum::<f64>()
}
pub fn at_war(w: &World, me: CountryId) -> bool { w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&me) || x.defenders.contains(&me))) }

pub fn apply(st: &Stat, d: &GameData, w: &mut World, cmd: &Command, kind: &str) -> Result<Outcome, String> {
    let me = cmd.actor;
    let home = EntityRef::Country(me);
    let date = w.date;
    let done = |cause: CauseId, key: &str, args: Args| Ok(Outcome { cause: Some(cause), key: format!("result.{key}"), args, ..Default::default() });
    match kind {
        "arms_order" => {
            let q = deal(st, d, w, cmd)?;
            let mut a = args! {"country" => home, "class" => format!("#arms.{}", q.class.id), "count" => q.count as i64, "months" => q.months};
            if let Some(s) = q.seller { a.insert("seller".into(), json!(EntityRef::Country(s))); }
            let key = if q.seller.is_some() { "arms_import" } else { "arms_order" };
            let cause = w.cause(Some(me), &format!("cause.{key}"), a.clone(), false);
            let y = w.country(me).econ.m.gdp;
            let book = &mut w.country_mut(me).econ.x.arms;
            book.next += 1;
            book.orders.push(ArmsOrder { id: book.next, class: q.class.id, good: q.class.good, seller: q.seller, firm: q.firm, count: q.count, unit: q.unit, value: q.class.price, placed: date, months: q.months, lead: q.lead, offset: q.offset, licence: q.licence, cause: Some(cause), ..Default::default() });
            if let Some(s) = q.seller { w.diplomacy.rel_mut(me, s).score += 2.0; }
            if let Some(f) = q.firm { w.impact(EntityRef::Firm(f), 0.3, q.cost, cause); }
            w.emit(Event::new(key, 24.0 + (q.cost / y * 1500.0).min(26.0)).country(me).cause(cause).args(a.clone()));
            done(cause, key, a)
        }
        "arms_cancel" => {
            let n = order_at(w, cmd)?;
            let c = w.country_mut(me);
            let o = &mut c.econ.x.arms.orders[n];
            o.state = OrderState::Cancelled;
            let (g, left, class, seller) = (o.good.i(), (o.count - o.ready) * o.unit, o.class.clone(), o.seller);
            let fee = 0.1 * left * c.econ.x.pd[g];
            let to = if seller.is_some() { Some(c.econ.fx_dealer) } else { c.econ.x.merchant };
            if let Some(t) = to { let v = c.econ.ledger.pay(c.econ.gov, t, fee, Flow::Fee); if seller.is_none() { c.econ.x.pool[g] += v; } }
            if let Some(s) = seller { w.diplomacy.rel_mut(me, s).score -= 4.0; }
            let a = args! {"country" => home, "class" => format!("#arms.{class}")};
            let cause = w.cause(Some(me), "cause.arms_cancel", a.clone(), false);
            done(cause, "arms_cancel", a)
        }
        "force_plan" => {
            let years = cmd.num("years")?.clamp(1.0, 15.0);
            let foe = threat(w, d, me).foe.filter(|f| w.diplomacy.threat(me, *f) > habits(d).least);
            let c = w.country(me);
            let now = c.policies[d.policy("spend_military").i()].max(1e-4);
            let share = cmd.num("share")?.clamp(0.001, now.max(0.15));
            let able = (crate::buildup::recruits(d, c) / c.military.personnel.max(1.0)).max(1.0);
            let plan = ForcePlan { since: date, until: date.plus((years * 12.0).round() as i32), men: (share / now).sqrt().min(able), spend: [now, share], line: c.forces.units.iter().map(|u| u.full).sum(), grown: 1.0, kit: cmd.num("kit").unwrap_or(1.0).clamp(1.0, 4.0), kitted: 1.0, foe, cause: None };
            let a = args! {"country" => home, "from" => (now * 1000.0).round() / 10.0, "share" => (share * 1000.0).round() / 10.0, "years" => years.round(), "until" => plan.until.year()};
            let cause = w.cause(Some(me), "cause.force_plan", a.clone(), false);
            w.country_mut(me).forces.plan = Some(ForcePlan { cause: Some(cause), ..plan });
            let mut e = Event::new(if share >= now { "force_plan" } else { "force_cut" }, 34.0 + (20.0 * (share / now - 1.0).abs()).min(24.0)).country(me).cause(cause).args(a.clone());
            if let Some(f) = foe.filter(|_| share > now) { e = e.country(f); }
            w.emit(e);
            done(cause, "force_plan", a)
        }
        "war_economy" => {
            let v = cmd.num("level")?.clamp(0.0, 1.0);
            let was = std::mem::replace(&mut w.country_mut(me).econ.x.arms.level, v);
            let a = args! {"country" => home, "level" => (v * 100.0).round() as i64};
            let cause = w.cause(Some(me), if v >= was { "cause.war_economy" } else { "cause.peace_economy" }, a.clone(), false);
            for g in [3u8, 0] { w.impact(EntityRef::Group(me, g), -0.3 * (v - was), 0.0, cause); }
            if (v - was).abs() > 0.1 { w.emit(Event::new(if v > was { "war_economy" } else { "peace_economy" }, 40.0 + 20.0 * (v - was).abs()).country(me).cause(cause).args(a.clone())); }
            done(cause, if v >= was { "war_economy" } else { "peace_economy" }, a)
        }
        _ => {
            let v = [cmd.num("furlough")?.clamp(0.0, 1.0), cmd.num("grants")?.clamp(0.0, 1.0)];
            w.country_mut(me).econ.x.shield = v;
            let a = args! {"country" => home, "furlough" => (v[0] * 100.0).round() as i64, "grants" => (v[1] * 100.0).round() as i64};
            let cause = w.cause(Some(me), "cause.crisis_shield", a.clone(), false);
            w.emit(Event::new("crisis_shield", 44.0).country(me).cause(cause).args(a.clone()));
            for g in [0u8, 2, 6] { w.impact(EntityRef::Group(me, g), 0.25 * (v[0] + v[1]).min(1.0), 0.0, cause); }
            done(cause, "crisis_shield", a)
        }
    }
}

pub fn month(st: &Stat, d: &GameData, w: &mut World) {
    let date = w.date;
    let n = w.countries.len();
    for c in &mut w.countries { c.econ.x.arms.sold = 0.0; }
    let busy = w.countries.iter().any(|c| c.econ.x.arms.orders.iter().any(|o| matches!(o.state, OrderState::Open | OrderState::Blocked)));
    if busy {
        let bans = trade::Bans::new(d, w);
        let military = |g: GoodId| d.goods[g.i()].category == "military" || d.goods[g.i()].id == "aircraft";
        w.trade.contracts.retain(|k| k.until != date.plus(1) || !military(k.good));
        for ci in 0..n {
            if w.countries[ci].econ.x.arms.orders.is_empty() { continue; }
            let mut orders = std::mem::take(&mut w.countries[ci].econ.x.arms.orders);
            for o in orders.iter_mut().filter(|o| matches!(o.state, OrderState::Open | OrderState::Blocked)) { step(st, w, &bans, ci, o, date, habits(d)); }
            orders.retain(|o| matches!(o.state, OrderState::Open | OrderState::Blocked) || date.months_since(o.placed) < o.months + 24);
            w.countries[ci].econ.x.arms.orders = orders;
        }
    }
    for c in &mut w.countries {
        shift(d, c);
        let x = &mut c.econ.x;
        x.coped += if x.curb.contact > 0.02 { (0.8 - x.coped) * (0.25 + x.curb.contact).min(1.0) / 9.0 } else { -x.coped / 36.0 };
        if x.curb.calm() { x.shield = [0.0; 2]; }
    }
}

fn due(o: &ArmsOrder, age: i32) -> f64 {
    if o.ready >= o.count * 0.9999 && age >= o.months { return o.count; }
    if age < o.lead { return 0.0; }
    let k = ((age - o.lead) as f64 / (o.months - o.lead).max(1) as f64).max(0.05);
    o.ready.min(o.count * k.min(1.0)).floor()
}
fn step(st: &Stat, w: &mut World, bans: &trade::Bans, ci: usize, o: &mut ArmsOrder, date: Date, h: &Habits) {
    let me = CountryId(ci as u16);
    let g = o.good.i();
    let (mut open, mut fill) = (1.0, w.countries[ci].econ.x.fill[g]);
    if let Some(s) = o.seller {
        let fight = w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&me) && x.defenders.contains(&s) || x.attackers.contains(&s) && x.defenders.contains(&me)));
        open = if bans.banned(ci, s.i(), g) || bans.tech(ci, s.i()) || fight { 0.0 } else { trade::way(st, w, s, me, g).open };
        fill = w.country(s).econ.x.ex_fill[g].min(fill.max(0.5));
    }
    if open < OPEN {
        o.stalled += 1;
        if o.state == OrderState::Open {
            o.state = OrderState::Blocked;
            let cause = o.cause.unwrap_or(CauseId(0));
            w.emit(Event::new("arms_blocked", 44.0).country(me).cause(cause).args(args! {"country" => EntityRef::Country(me), "seller" => EntityRef::Country(o.seller.unwrap_or(me)), "class" => format!("#arms.{}", o.class)}));
        }
        if o.stalled > 24 { o.state = OrderState::Cancelled; }
        return;
    }
    o.state = OrderState::Open;
    let age = date.months_since(o.placed);
    let build = h.building(o);
    let made = (o.rate * fill * open * crate::fiscal::paid(&w.countries[ci].econ.x)).max(0.0);
    let left = (o.count - o.ready).max(0.0);
    let made = made.min(left);
    o.ready += made;
    let c = &mut w.countries[ci];
    let price = c.econ.price[g];
    o.paid += made * o.unit * price;
    let due = due(o, age);
    if due > o.handed { *c.econ.x.arms.depot.entry(o.class.clone()).or_default() += due - o.handed; o.handed = due; }
    if o.handed >= o.count {
        o.state = OrderState::Done;
        if o.licence { let i = maker(st, g); c.econ.x.knowhow[i] = (c.econ.x.knowhow[i] * 1.08).min(4.0); if !c.econ.x.arms.licences.contains(&o.class) { c.econ.x.arms.licences.push(o.class.clone()); } }
        let cause = o.cause.unwrap_or(CauseId(0));
        w.emit(Event::new("arms_done", 26.0).country(me).cause(cause).args(args! {"country" => EntityRef::Country(me), "class" => format!("#arms.{}", o.class), "count" => o.count as i64}));
        return;
    }
    let rest = (o.count - o.ready).max(0.0);
    let pace = (o.count / build).max(rest / (o.months - 1 - age).max(3) as f64).min(rest);
    o.rate = pace;
    let value = pace * o.unit;
    c.econ.x.program_goods[g] += value * price;
    c.econ.x.named.arms += value * price * 12.0 / c.econ.x.plan_gdp.max(1e-9);
    if let Some(s) = o.seller {
        let weekly = value * (1.0 - o.offset) / 4.0;
        let cost = usd(w.country(s), g);
        let until = date.plus(2);
        match w.trade.contracts.iter_mut().find(|k| k.from == s && k.to == me && k.good == o.good && k.until == until) { Some(k) => k.weekly += weekly, None => w.trade.contracts.push(Contract { from: s, to: me, good: o.good, weekly, price: cost, until }) }
        if !w.trade.shares[ci][g].iter().any(|x| x.0 == s) {
            let base: f32 = w.trade.pref[ci][g].iter().map(|p| p.1).sum();
            w.trade.shares[ci][g].push((s, 0.0));
            w.trade.pref[ci][g].push((s, (0.02 * base).max(1e-6)));
        }
        w.countries[s.i()].econ.x.arms.sold += value * (1.0 - o.offset) * cost;
    }
}

fn bill(c: &Country, paid: &dyn Fn(usize) -> f64) -> f64 { (0..c.econ.price.len()).map(|g| (c.forces.wearing.get(g).copied().unwrap_or(0.0) * c.econ.price[g] / c.econ.m.fx.max(1e-12)).max(paid(g))).sum() }
fn bought(c: &Country, g: usize) -> f64 { c.econ.x.arms.orders.iter().filter(|o| o.state == OrderState::Open && o.good.i() == g).map(|o| o.rate * o.unit * c.econ.price[g] / c.econ.m.fx.max(1e-12)).sum() }
pub fn spare(d: &GameData, c: &Country) -> f64 {
    if !c.forces.armed || c.forces.asked <= 0.0 { return 0.0; }
    let y = c.econ.m.gdp / c.econ.m.fx.max(1e-12) / 12.0;
    c.policies[d.policy("spend_military").i()] - (c.forces.asked - bill(c, &|g| bought(c, g))) / y.max(1e-12)
}

fn shift(d: &GameData, c: &mut Country) {
    let a = &c.econ.x.arms;
    let (to, now) = (a.level, a.shift);
    if to == 0.0 && now == 0.0 { return; }
    let next = if (to - now).abs() < 0.05 { to } else { now + 0.05 * (to - now).signum() };
    if next == now { return; }
    let Econ { plants, x, .. } = &mut c.econ;
    let mut fresh: Vec<Plant> = vec![];
    for (n, (from, into)) in CIVIL.iter().enumerate() {
        let (from, into) = (d.industry(from), d.industry(into));
        let held = x.arms.taken.iter().position(|t| t.0 as usize == n);
        if next > now {
            let k = REACH * (next - now) / (1.0 - REACH * now);
            let mut sum = 0.0;
            for p in plants.iter_mut().filter(|p| p.industry == from) {
                let v = p.capacity * k;
                sum += v;
                p.capacity -= v;
                let hands = p.workers * k;
                p.workers -= hands;
                fresh.push(Plant { industry: into, capacity: v * YIELD, workers: hands, building: 0.0, fitting: 0.0, broken: 0.0, ..p.clone() });
            }
            match held { Some(h) => x.arms.taken[h].1 += sum, None => x.arms.taken.push((n as u16, sum)) }
        } else if let Some(h) = held {
            let part = (now - next) / now;
            let v = x.arms.taken[h].1 * part;
            x.arms.taken[h].1 -= v;
            let all: f64 = plants.iter().filter(|p| p.industry == into).map(|p| p.capacity).sum::<f64>().max(1e-12);
            let civil: f64 = plants.iter().filter(|p| p.industry == from).map(|p| p.capacity).sum::<f64>().max(1e-12);
            let cut = (v * YIELD / all).min(0.9);
            let mut hands = 0.0;
            for p in plants.iter_mut().filter(|p| p.industry == into) { hands += p.workers * cut; p.workers *= 1.0 - cut; p.capacity *= 1.0 - cut; }
            for p in plants.iter_mut().filter(|p| p.industry == from) { let s = p.capacity / civil; p.capacity += v * s; p.workers += hands * s; }
        }
    }
    x.arms.shift = next;
    plants.extend(fresh);
}

#[derive(Clone, Debug, serde::Deserialize)]
struct Makers { spare: f64, home: f64, abroad: f64, start: i32, least: i32, longest: i32 }
#[derive(Clone, Debug, serde::Deserialize)]
struct Habits { history: i32, funding: f64, least: f64, keep: f64, most: f64, pause: i32, slow: f64, score: f64, power: f64, old: f64, drones: f64, import: f64, makers: Makers }
impl Habits {
    fn months(&self, lead: i32, need: f64, weekly: f64) -> i32 { (lead as f64 + need / (weekly * WEEKS).max(1e-9)).min(self.makers.longest as f64).ceil() as i32 }
    fn fetched(&self, abroad: bool) -> f64 { if abroad { self.import } else { 1.0 } }
    fn weekly(&self, orders: &[ArmsOrder], made: f64, k: &Class, abroad: bool) -> f64 { let m = &self.makers; free(orders, made, k).max(m.spare * made) * if abroad { m.abroad } else { m.home } }
    fn building(&self, o: &ArmsOrder) -> f64 { (o.months - self.makers.start).max(self.makers.least) as f64 }
    fn affordable(&self, k: &Class, monthly: f64, made: f64) -> f64 {
        let (start, longest) = ((k.months - self.makers.start).max(self.makers.least) as f64, (self.makers.longest - self.makers.start) as f64);
        let most = monthly.min(made) * longest;
        if monthly < made { most.min(monthly * start / (1.0 - monthly / made)) } else { most }
    }
}
fn habits(d: &GameData) -> &'static Habits { d.table(|d| serde_json::from_value(d.extra("military/needs.json").expect("missing data/military/needs.json")["orders"].clone()).expect("orders in data/military/needs.json")) }

struct Lives { land: Vec<f64>, air: Vec<f64>, sea: Vec<f64>, ages: f64 }
fn lives(d: &GameData) -> &'static Lives {
    d.table(|d| {
        let v = d.extra("military/needs.json").expect("missing data/military/needs.json");
        let number = |v: &Value, what: &str| v.as_f64().unwrap_or_else(|| panic!("{what} is not a number"));
        let list = |v: &Value, what: &str| v.as_array().unwrap_or_else(|| panic!("{what} is not a list")).iter().map(|x| number(x, what)).collect::<Vec<_>>();
        let arms = d.extra("military/arms.json").expect("missing data/military/arms.json");
        let gear = arms["gear"].as_array().expect("gear in data/military/arms.json");
        Lives {
            land: gear.iter().map(|g| 1.0 / (12.0 * number(&g["wear"], "wear of gear in data/military/arms.json")).max(1e-6)).collect(),
            air: list(&v["air"]["life"], "air.life in data/military/needs.json"), sea: list(&v["sea"]["life"], "sea.life in data/military/needs.json"), ages: number(&v["wear"]["ages"], "wear.ages in data/military/needs.json"),
        }
    })
}

#[derive(Clone, Debug, Default)]
pub struct Threat { pub foe: Option<CountryId>, pub fear: f64, pub mine: f64, pub beside: f64, pub duty: f64, pub against: f64, pub unfilled: f64 }
impl Threat {
    pub fn due(&self) -> f64 { self.duty.max(self.against - self.beside) }
    pub fn short(&self) -> f64 { (1.0 - self.mine / self.due().max(1e-9)).max(0.0) }
    pub fn lacking(&self, equipment: f64) -> f64 { (equipment * (((self.against - self.beside) / self.mine.max(1e-9)).max(1.0).powf(1.0 / ARMS_WEIGHT) - 1.0)).max(self.unfilled) }
}
pub fn borders(w: &World, me: CountryId) -> std::collections::BTreeSet<CountryId> {
    let n = w.network.regions;
    let owner = |r: u16| w.region_loc[r as usize].0;
    w.network.edges.iter().filter(|e| matches!(e.mode, Mode::Road | Mode::Rail) && e.a < n && e.b < n).map(|e| (owner(e.a), owner(e.b))).flat_map(|(a, b)| [(a, b), (b, a)]).filter(|(a, b)| *a == me && *b != me).map(|x| x.1).collect()
}
pub fn threat(w: &World, d: &GameData, me: CountryId) -> Threat {
    let k = &w.diplomacy;
    let Some(foe) = w.country_ids().filter(|x| *x != me).max_by(|a, b| k.threat(me, *a).total_cmp(&k.threat(me, *b)).then(b.cmp(a))) else { return Threat::default() };
    let near = borders(w, me);
    let power = |x: CountryId| w.country(x).military.strength();
    let ally = |x: CountryId| k.treaty(me, x, TreatyKind::Alliance) || k.treaty(me, x, TreatyKind::DefensePact);
    let beside = near.iter().filter(|x| **x != foe && ally(**x)).map(|x| power(*x) * k.trust(me, *x)).sum();
    let against = power(foe) * if near.contains(&foe) { 1.0 } else { w.country(foe).military.projection };
    let (full, good) = establishment(d, w.country(me)).iter().fold((0.0, 0.0), |a, (k, full, good)| (a.0 + full.max(*good) * k.price, a.1 + good * k.price));
    let duty = power(me) * if good > 0.0 { (full / good).powf(ARMS_WEIGHT) } else { 1.0 };
    Threat { foe: Some(foe), fear: k.threat(me, foe), mine: power(me), beside, duty, against, unfilled: full - good }
}

pub fn capacity(st: &Stat, d: &GameData, w: &World, me: CountryId) -> f64 {
    let (h, c) = (habits(d), w.country(me));
    let goods: std::collections::BTreeSet<usize> = classes(d).iter().map(|k| k.good.i()).collect();
    let made = |s: &Country| goods.iter().map(|g| able(st, s, *g) * WEEKS_PER_YEAR * usd(s, *g)).sum::<f64>();
    let size = |s: &Country| s.econ.m.gdp / s.econ.m.fx.max(1e-12);
    let friends: Vec<&Country> = w.countries.iter().filter(|o| o.id != me && w.diplomacy.score(me, o.id) > h.score).collect();
    let all = friends.iter().map(|o| size(o)).sum::<f64>() + size(c);
    made(c) * h.makers.home + friends.iter().map(|o| made(o)).sum::<f64>() * h.makers.abroad * size(c) / all.max(1e-9)
}

pub struct Programme { pub class: String, pub count: f64, pub seller: Option<CountryId>, pub fear: f64, pub short: f64 }
struct Held { class: Class, full: f64, now: f64, life: f64, sets: Vec<(f64, f64)> }
fn held(d: &GameData, c: &Country) -> Vec<Held> {
    let f = &c.forces;
    let h = habits(d);
    let l = lives(d);
    let (land, wet, sky) = (["land", "missiles"].map(|k| c.tech.year(k)), c.tech.year("naval"), c.tech.year("air"));
    let gear: Vec<String> = d.extra("military/arms.json").and_then(|x| x["gear"].as_array().map(|v| v.iter().map(|g| g["id"].as_str().unwrap_or_default().to_string()).collect())).unwrap_or_default();
    classes(d).into_iter().filter_map(|k| {
        let (full, now, life, sets) = match k.id.split_once('.') {
            Some(("air", id)) => { let i = Craft::parse(id)?.i(); let own = || f.wings.iter().filter(move |x| x.craft.i() == i); (own().map(|x| x.full).sum(), sky + if id == "drone" { h.drones } else { 0.0 }, *l.air.get(i)?, own().map(|x| (x.planes, x.year)).collect()) }
            Some(("navy", id)) => { let i = Ship::parse(id)?.i(); (f.fleets.iter().map(|x| x.full[i]).sum(), wet, *l.sea.get(i)?, f.fleets.iter().map(|x| (x.ships[i], x.year)).collect()) }
            Some(_) => return None,
            None => { let i = gear.iter().position(|g| *g == k.id)?; let now = land[usize::from(i == 3 || i == 4)]; if i == 5 { return None; } let kept = f.level.get(i).copied().unwrap_or(1.0); (f.units.iter().map(|u| u.need[i] * kept).sum(), now, *l.land.get(i)?, f.units.iter().map(|u| (u.gear[i], u.year[i] as f64)).chain([(f.stock[i], f.stock_year[i] as f64)]).collect()) }
        };
        Some(Held { class: k, full, now, life, sets })
    }).collect()
}
pub fn establishment(d: &GameData, c: &Country) -> Vec<(Class, f64, f64)> {
    let old = habits(d).old;
    held(d, c).into_iter().map(|x| { let good = x.sets.iter().map(|(n, y)| n * ((y.min(x.now) - x.now) / old).exp()).sum(); (x.class, x.full, good) }).collect()
}
pub fn renewal(d: &GameData, c: &Country, date: Date) -> Vec<(Class, f64)> {
    let (h, ages, year) = (habits(d), lives(d).ages, date.year() as f64);
    held(d, c).into_iter().map(|x| {
        let have: f64 = x.sets.iter().map(|s| s.0).sum();
        let built = x.sets.iter().map(|s| s.0 * s.1).sum::<f64>() / have.max(1e-9);
        let leaves = have / x.life.max(ages * (year - built).max(1.0));
        let n = (x.full - have).max(0.0) + leaves * (x.class.months + h.pause) as f64 / 12.0;
        (x.class, n)
    }).collect()
}
fn missing(kit: &[(Class, f64, f64)], worn: &[(Class, f64)], grows: bool, orders: &[ArmsOrder]) -> Vec<(Class, f64)> {
    kit.iter().zip(worn).filter_map(|((k, full, good), (_, worn))| {
        let due: f64 = orders.iter().filter(|o| o.class == k.id && o.state == OrderState::Open).map(|o| o.count - o.handed).sum();
        let n = if grows { (full - good).max(*worn) } else { *worn } - due;
        (n >= 1.0).then(|| (k.clone(), n))
    }).collect()
}
struct Desk<'a> { orders: &'a [ArmsOrder], date: Date, made: &'a (dyn Fn(CountryId, usize) -> f64 + Sync), threat: &'a Threat, kit: &'a [(Class, f64, f64)], worn: &'a [(Class, f64)], bans: &'a trade::Bans }
fn programme(st: &Stat, d: &GameData, w: &World, me: CountryId) -> Option<Programme> {
    let c = w.country(me);
    let t = threat(w, d, me);
    if !c.forces.armed { return None; }
    choose(st, d, w, me, &Desk { orders: &c.econ.x.arms.orders, date: w.date, made: &|s, g| able(st, w.country(s), g), threat: &t, kit: &establishment(d, c), worn: &renewal(d, c, w.date), bans: &trade::Bans::new(d, w) })
}
fn choose(st: &Stat, d: &GameData, w: &World, me: CountryId, q: &Desk) -> Option<Programme> {
    let c = w.country(me);
    let h = habits(d);
    let t = q.threat;
    let short = t.short();
    let grows = t.fear * short >= h.least;
    if !c.forces.armed { return None; }
    let y = c.econ.m.gdp / c.econ.m.fx.max(1e-12) / 12.0;
    let open = || q.orders.iter().filter(|o| o.state == OrderState::Open);
    let value = |o: &ArmsOrder| o.unit * c.econ.price[o.good.i()] / c.econ.m.fx.max(1e-12);
    let wears = |g: usize| c.forces.wearing.get(g).copied().unwrap_or(0.0) * c.econ.price[g] / c.econ.m.fx.max(1e-12);
    let owed = |g: usize| open().filter(|o| o.good.i() == g).map(|o| o.count * value(o) / h.building(o)).sum::<f64>();
    let spare = y * c.policies[d.policy("spend_military").i()] - (c.forces.asked - bill(c, &|g| bought(c, g)) + bill(c, &owed));
    let room = |g: usize| spare + (wears(g) - owed(g)).max(0.0);
    let coming: f64 = open().map(|o| (o.count - o.handed) * o.unit).sum();
    let worn: f64 = q.worn.iter().map(|(k, n)| k.price * n).sum();
    let lacking = if grows { t.lacking(c.military.equipment).max(worn) } else { worn } - coming;
    if lacking <= 0.0 { return None; }
    let mut list = missing(q.kit, q.worn, grows, q.orders);
    list.retain(|k| !q.orders.iter().any(|o| o.class == k.0.id && (q.date.months_since(o.placed) < h.pause || o.state == OrderState::Open && o.handed <= 0.0)));
    list.sort_by(|a, b| (b.0.price * b.1).total_cmp(&(a.0.price * a.1)).then(a.0.id.cmp(&b.0.id)));
    list.iter().find_map(|(k, n)| {
        let g = k.good.i();
        let room = room(g);
        if room <= 0.0 { return None; }
        let offer = |s: &Country, abroad: bool| {
            let can = (q.made)(s.id, g);
            if can <= 1e-9 { return None; }
            let (made, price) = (h.weekly(if abroad { &s.econ.x.arms.orders } else { q.orders }, can, k, abroad) * WEEKS * usd(s, g), (k.price * usd(s, g)).max(1e-9));
            let count = (h.affordable(k, room.min(h.most * y) / h.fetched(abroad) * usd(s, g) * c.econ.m.fx / c.econ.price[g].max(1e-12), made).min(lacking) / price).min(*n).floor();
            (count >= 1.0).then(|| (count, count * price / made.max(1e-9)))
        };
        let home = offer(c, false);
        let away = || {
            let mut v: Vec<(CountryId, f64, f64)> = w.countries.iter().filter(|o| o.id != me && w.diplomacy.score(me, o.id) > h.score).filter_map(|o| offer(o, true).map(|q| (o.id, q.0, q.1))).filter(|v| home.is_none_or(|x| v.2 < x.1)).collect();
            v.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
            v.into_iter().find(|v| !q.bans.banned(me.i(), v.0.i(), g) && !q.bans.tech(me.i(), v.0.i()) && trade::way(st, w, v.0, me, g).open >= OPEN)
        };
        let (count, seller) = match home { Some((count, time)) if time < h.slow => (count, None), _ => away().map(|q| (q.1, Some(q.0))).or(home.map(|q| (q.0, None)))? };
        Some(Programme { class: k.id.clone(), count, seller, fear: t.fear, short })
    })
}

pub fn running(st: &Stat, d: &GameData, w: &mut World) {
    let h = habits(d);
    let now = w.date;
    let made: Vec<Vec<f64>> = w.countries.par_iter().map(|c| crate::month::capacity(st, c)).collect();
    let bans = trade::Bans::new(d, w);
    let list = classes(d);
    let books: Vec<Vec<ArmsOrder>> = w.countries.par_iter().map(|c| {
        let me = c.id;
        let t = threat(w, d, me);
        if !c.alive() || !c.forces.armed || at_war(w, me) || !c.econ.x.arms.orders.is_empty() { return vec![]; }
        let (kit, worn) = (establishment(d, c), renewal(d, c, now));
        let mut book: Vec<ArmsOrder> = vec![];
        for back in (1..=h.history).rev() {
            let date = now.plus(-back);
            settle(h, &mut book, date);
            let Some(q) = choose(st, d, w, me, &Desk { orders: &book, date, made: &|s, g| made[s.i()][g], threat: &t, kit: &kit, worn: &worn, bans: &bans }) else { continue };
            let Some(k) = list.iter().find(|k| k.id == q.class) else { continue };
            let from = q.seller.unwrap_or(me);
            let weekly = h.weekly(if q.seller.is_some() { &w.country(from).econ.x.arms.orders } else { &book }, made[from.i()][k.good.i()], k, q.seller.is_some());
            let unit = k.price * h.fetched(q.seller.is_some());
            book.push(ArmsOrder { id: book.last().map_or(1, |o| o.id + 1), class: q.class, good: k.good, seller: q.seller, count: q.count, unit, value: k.price, placed: date, months: h.months(k.months, q.count * k.price, weekly), lead: k.months, ..Default::default() });
        }
        settle(h, &mut book, now);
        for o in &mut book { o.rate = (o.count / h.building(o)).min(o.count - o.ready); o.paid = o.ready * o.unit * c.econ.price[o.good.i()]; }
        book
    }).collect();
    for (c, book) in w.countries.iter_mut().zip(books) {
        if let Some(o) = book.last() { c.econ.x.arms.next = o.id; c.econ.x.arms.orders = book; }
    }
}
fn settle(h: &Habits, book: &mut Vec<ArmsOrder>, date: Date) {
    for o in book.iter_mut() {
        let age = date.months_since(o.placed);
        o.ready = (o.count * age as f64 / h.building(o)).min(o.count);
        o.handed = due(o, age);
    }
    book.retain(|o| o.handed < o.count);
}

pub fn candidates(st: &Stat, d: &GameData, w: &World, me: CountryId) -> Vec<Candidate> {
    let c = w.country(me);
    let (x, m) = (&c.econ.x, &c.econ.m);
    let y = m.gdp.max(1e-9);
    let mut out: Vec<Candidate> = crate::buildup::candidate(st, d, w, me).into_iter().collect();
    let mut add = |action: &str, params: Value, key: &str, args: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("economy.{action}"), params, key: format!("option.{key}"), args, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    let war = at_war(w, me);
    if war && x.arms.level < 0.5 { let v = (x.arms.level + 0.25).min(0.6); add("war_economy", json!({"level": v}), "war_economy", args! {}, &[("security", 0.45), ("survival", 0.2), ("growth", -0.15)]); }
    if !war && x.arms.level > 0.0 { add("war_economy", json!({"level": 0.0}), "peace_economy", args! {}, &[("growth", 0.4), ("stability", 0.2)]); }
    if !x.curb.calm() && x.curb.contact > 0.15 && x.shield == [0.0; 2] && x.funding > 0.85 { let rich = (y / m.fx / c.population().max(1e-9) / 30.0).min(1.0); add("crisis_shield", json!({"furlough": 0.3 + 0.5 * rich, "grants": 0.1 + 0.3 * rich}), "crisis_shield", args! {}, &[("stability", 0.5), ("survival", 0.35), ("growth", 0.3)]); }
    if !war && x.funding > habits(d).funding && let Some(q) = programme(st, d, w, me) {
        let mut p = json!({"class": q.class, "count": q.count});
        if let Some(s) = q.seller { p["seller"] = json!(w.country(s).iso3); }
        add("arms_order", p, "arms_order", args! {"class" => format!("#arms.{}", q.class)}, &[("security", (q.fear * q.short).max(habits(d).keep)), ("power", habits(d).power)]);
    }
    if war && x.funding > 0.8 && x.arms.orders.iter().filter(|o| o.state == OrderState::Open).count() < 3 {
        let list = classes(d);
        let pick = ["guns", "sam", "drones"];
        let have = |k: &str| x.arms.orders.iter().any(|o| o.class == k && o.state == OrderState::Open);
        if let Some(k) = pick.iter().filter(|k| !have(k)).find_map(|k| list.iter().find(|q| q.id == *k)) {
            let g = k.good.i();
            let count = (0.0015 * y / m.fx / k.price).floor();
            let own = able(st, c, g) * 48.0 > 0.004 * y / m.fx;
            let seller = if own { None } else { w.countries.iter().filter(|o| o.id != me && w.diplomacy.score(me, o.id) > 30.0 && x.pd.len() == st.ng).max_by(|a, b| able(st, a, g).total_cmp(&able(st, b, g)).then(b.id.cmp(&a.id))).map(|o| o.id) };
            if count >= 1.0 && (own || seller.is_some()) {
                let mut p = json!({"class": k.id, "count": count});
                if let Some(s) = seller { p["seller"] = json!(w.country(s).iso3); }
                add("arms_order", p, "arms_order", args! {"class" => format!("#arms.{}", k.id)}, &[("security", 0.5), ("survival", 0.2)]);
            }
        }
    }
    out
}

pub fn view(d: &GameData, w: &World, c: &Country, name: &dyn Fn(&str) -> String) -> Value {
    let a = &c.econ.x.arms;
    json!({
        "classes": classes(d).iter().map(|k| json!({"id": k.id, "name": name(&format!("arms.{}", k.id)), "good": d.goods[k.good.i()].id, "price_usd": k.price * usd(c, k.good.i()), "months": k.months})).collect::<Vec<_>>(),
        "orders": a.orders.iter().map(|o| json!({"id": o.id, "class": o.class, "name": name(&format!("arms.{}", o.class)), "seller": o.seller.map(|s| w.country(s).iso3.clone()), "firm": o.firm.map(EntityRef::Firm), "count": o.count, "ready": o.ready, "handed": o.handed, "paid": o.paid, "placed": o.placed, "due": o.placed.plus(o.months), "offset": o.offset, "licence": o.licence, "state": o.state})).collect::<Vec<_>>(),
        "depot": a.depot, "licences": a.licences, "war_economy": {"level": a.level, "now": a.shift}, "sold_usd": a.sold, "force_plan": c.forces.plan.as_ref().map(|p| json!({"since": p.since, "until": p.until, "share_from": p.spend[0], "share_to": p.spend[1], "due_now": p.due(w.date), "men": p.men, "grown": p.grown, "kit": p.kit, "kitted": p.kitted, "against": p.foe.map(EntityRef::Country)})),
    })
}

