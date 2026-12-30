use crate::{P, body, program};
use ni_core::{model::institutions::Funding, prelude::*};

fn public(c: &Country, p: &P) -> f64 { let funded = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 }; p.get(c, "spend_health") * funded + program(c, "health").0 }
pub(crate) fn money(c: &Country) -> f64 { let x = &c.society.insurers; if x.ready { x.pocket + x.claims / c.econ.m.gdp.max(1e-9) } else { 0.0 } }
fn market(c: &Country) -> bool { c.institutions.list.get("health").is_some_and(|i| i.now.funding == Funding::Insurance) }

fn parents(c: &Country, money: &[f64; 10]) -> f64 {
    let (size, _) = body::groups(c);
    let own = |g: &usize| *g < GroupKind::Students.i();
    (0..10).filter(own).map(|g| size[g] * money[g]).sum::<f64>() / (0..10).filter(own).map(|g| size[g]).sum::<f64>().max(1e-9)
}
struct Room { state: [f64; 10], cost: [f64; 10] }
fn room(c: &Country, p: &P, r: &InsurerRules, size: &[f64; 10], money: &[f64; 10]) -> Room {
    let x = &c.society.insurers;
    let weight: [f64; 10] = std::array::from_fn(|g| if g == GroupKind::Retirees.i() { r.old } else { 1.0 });
    let all = size.iter().zip(&weight).map(|(s, w)| s * w).sum::<f64>().max(1e-9);
    let mut pot = (public(c, p) / x.bill.max(1e-6)).min(1.0) * all;
    let mut order: Vec<usize> = (0..10).collect();
    order.sort_by(|a, b| (*a != GroupKind::Retirees.i()).cmp(&(*b != GroupKind::Retirees.i())).then(money[*a].total_cmp(&money[*b])));
    let mut state = [0.0; 10];
    for g in order { let need = size[g] * weight[g]; if need > 1e-9 { state[g] = (pot / need).clamp(0.0, 1.0) * r.full; pot = (pot - need).max(0.0); } }
    let head = c.econ.m.gdp * 1000.0 / c.population().max(1e-9) * x.bill * c.population().max(1e-9) / all;
    Room { state, cost: weight.map(|w| w * head) }
}
fn wish(c: &Country, r: &InsurerRules, room: &Room, money: &[f64; 10], price: f64) -> [f64; 10] {
    let must = c.institutions.list.get("health").is_some_and(|i| i.now.access == ni_core::model::institutions::Access::All);
    let mean = room.cost[0].max(1e-9);
    let parents = parents(c, money);
    std::array::from_fn(|g| {
        let burden = price * room.cost[g] / mean / (if g == GroupKind::Students.i() { parents } else { money[g] } * 12.0).max(1e-9);
        let free = r.full / (1.0 + (burden / r.half).powf(r.steep));
        if must { 1.0 - (1.0 - free) * r.mandate } else { free }
    })
}
fn risk(r: &InsurerRules, size: &[f64; 10], room: &Room, holds: &[f64; 10]) -> f64 {
    let (n, k) = (0..10).fold((0.0, 0.0), |a, g| { let s = size[g] * (1.0 - room.state[g]); (a.0 + s, a.1 + s * holds[g]) });
    1.0 + r.sicker * (1.0 - k / n.max(1e-9)).clamp(0.0, 1.0)
}

pub(crate) fn init(c: &mut Country, d: &GameData, p: &P, private: f64) {
    let r = insurer_rules(d);
    let open = market(c);
    let bill = public(c, p).max(r.public_least) / (1.0 - private).max(r.state_least);
    let acc = c.society.insurers.acc;
    c.society.insurers = Insurers { ready: true, open, acc, bill, pocket: bill * private, own: bill * private, first: bill * private, ..Default::default() };
    if !open { return; }
    let (size, money) = body::groups(c);
    let room = room(c, p, r, &size, &money);
    let mut holds = [r.full; 10];
    let mut price = 0.0;
    for _ in 0..40 {
        price = room.cost[0] * (1.0 - r.pocket) * risk(r, &size, &room, &holds) / (1.0 - r.costs);
        let want = wish(c, r, &room, &money, price);
        for g in 0..10 { holds[g] += 0.5 * (want[g] - holds[g]); }
    }
    let sicker = risk(r, &size, &room, &holds);
    let x = &mut c.society.insurers;
    (x.state, x.holds, x.price) = (room.state, holds, price);
    x.claims = (0..10).map(|g| size[g] * (1.0 - room.state[g]) * holds[g] * room.cost[g]).sum::<f64>() / 1000.0 * (1.0 - r.pocket) * sicker;
    x.usual = x.claims / c.econ.m.gdp.max(1e-9);
    x.pocket = x.out_of_pocket(&std::array::from_fn(|g| size[g] * room.cost[g]), r.pocket, sicker);
    x.first = x.pocket;
}

pub(crate) fn month(c: &mut Country, d: &GameData, p: &P) {
    let r = insurer_rules(d);
    if !c.society.insurers.ready || !c.alive() || c.population() < 1.0 { return; }
    let open = market(c);
    if !open && !c.society.insurers.open && c.society.insurers.acc.is_none_or(|a| c.econ.ledger.balance(a) <= 0.0) { return; }
    let acc = match c.society.insurers.acc { Some(a) => a, None => { let a = c.econ.ledger.open(ni_core::ledger::AccKind::Fund, false); c.society.insurers.acc = Some(a); a } };
    c.society.insurers.open = open;
    let (size, money) = body::groups(c);
    if !open {
        c.econ.x.orders.retain(|o| o.payer != acc);
        let left = c.econ.ledger.balance(acc);
        let all: f64 = size.iter().sum();
        let to: Vec<(ni_core::ledger::Acc, f64)> = c.regions.iter().flat_map(|z| z.groups.iter().map(|g| (g.acc, g.size / all.max(1e-9)))).collect();
        for (a, k) in to { c.econ.ledger.pay(acc, a, left * k, Flow::Fee); }
        let x = &mut c.society.insurers;
        (x.holds, x.state, x.claims, x.premiums, x.costs, x.price, x.balance) = ([0.0; 10], [0.0; 10], 0.0, 0.0, 0.0, 0.0, 0.0);
        x.pocket = x.own;
        c.econ.x.care_covered = 1.0 - x.pocket / x.first.max(1e-9);
        return;
    }
    let room = room(c, p, r, &size, &money);
    let ill = { let h = &c.society.hospitals; if h.ready && h.at("load") > 0.0 { (h.load / h.at("load")).clamp(r.ill[0], r.ill[1]) } else { 1.0 } };
    let sicker = risk(r, &size, &room, &c.society.insurers.holds);
    let sick = sicker * ill;
    let bought: f64 = c.econ.x.orders.iter().filter(|o| o.payer == acc).map(|o| o.paid).sum();
    c.econ.x.orders.retain(|o| o.payer != acc);
    let cost = room.cost[0] * (1.0 - r.pocket) * sick;
    let had = c.econ.ledger.balance(acc);
    {
        let x = &mut c.society.insurers;
        let target = x.claims / 12.0 * r.reserve;
        let short = if x.claims > 0.0 { ((target - had) / x.claims * 12.0 / r.mend).clamp(-r.rise, r.rise) } else { r.rise };
        let fair = cost / (1.0 - r.costs) * (1.0 + short);
        x.price = if x.price > 0.0 { x.price * (fair / x.price).clamp(1.0 - r.rise / 12.0, 1.0 + r.catch_up * r.rise / 12.0) } else { fair };
    }
    let price = c.society.insurers.price;
    let want = wish(c, r, &room, &money, price);
    let holds = c.society.insurers.holds;
    let mut paid = 0.0;
    let mut kept = [[0.0; 2]; 10];
    let base = room.cost[0].max(1e-9);
    let kid = GroupKind::Students.i();
    let each: [f64; 10] = std::array::from_fn(|g| holds[g] * (1.0 - room.state[g]) * price * room.cost[g] / base / 12.0 / 1000.0);
    let bills: Vec<(ni_core::ledger::Acc, usize, f64)> = c.regions.iter().flat_map(|z| {
        let wealth = z.groups.iter().take(kid).map(|x| x.size * x.income.max(0.0)).sum::<f64>().max(1e-12);
        let young = z.groups.get(kid).map_or(0.0, |x| x.size) * each[kid];
        z.groups.iter().enumerate().take(10).filter(move |x| x.0 != kid).map(move |(g, x)| (x.acc, g, x.size * each[g] + if g < kid { young * x.size * x.income.max(0.0) / wealth } else { 0.0 }))
    }).collect();
    for (a, g, due) in bills { let got = c.econ.ledger.pay(a, acc, due, Flow::Fee); paid += got; kept[g][0] += due; kept[g][1] += got; }
    let due: f64 = (0..10).map(|g| size[g] * (1.0 - room.state[g]) * holds[g] * room.cost[g]).sum::<f64>() / 1000.0 / 12.0 * (1.0 - r.pocket) * sick;
    let run = paid * r.costs;
    let able = c.econ.ledger.balance(acc);
    let claims = due.min(c.society.insurers.usual * c.econ.m.gdp / 12.0).min((able - run).max(0.0));
    let order = (due - claims).min((able - run - claims).max(0.0));
    for (good, k) in [("healthcare", 1.0 - r.build), ("construction", r.build)] { if order > 1e-12 { c.econ.x.orders.push(PaidOrder { payer: acc, good: d.good(good), weekly: order * k * 12.0 / WEEKS_PER_YEAR, paid: 0.0 }); } }
    let people = c.population().max(1e-9);
    let mut out = 0.0;
    for (a, k) in c.regions.iter().filter_map(|z| Some((z.econ.small_acc?, z.pop.total() / people))).collect::<Vec<_>>() { out += c.econ.ledger.pay(acc, a, claims * k, Flow::Fee); c.econ.ledger.pay(acc, a, run * k, Flow::Fee); }
    let left = c.econ.ledger.balance(acc);
    let x = &mut c.society.insurers;
    for g in 0..10 {
        let able = if kept[g][0] > 1e-12 { kept[g][1] / kept[g][0] } else { 1.0 };
        x.holds[g] = (x.holds[g] * (1.0 - (1.0 - able) / r.lapse) + (want[g] - x.holds[g]) / if want[g] > x.holds[g] { r.join } else { r.lapse }).clamp(0.0, 1.0);
    }
    x.state = room.state;
    for (y, v) in [(&mut x.premiums, paid * 12.0), (&mut x.claims, (out + bought) * 12.0), (&mut x.costs, run * 12.0)] { *y += (v - *y) / r.books; }
    x.unpaid = if due > 1e-12 { 1.0 - (out + order) / due } else { 0.0 };
    x.balance = left;
    x.pocket = x.out_of_pocket(&std::array::from_fn(|g| size[g] * room.cost[g]), r.pocket, sicker);
    c.econ.x.care_covered = 1.0 - x.pocket / x.first.max(1e-9);
}

pub fn view(w: &World, d: &GameData, c: &Country) -> Value {
    let x = &c.society.insurers;
    if !x.ready || !x.open { return Value::Null; }
    let (size, _) = body::groups(c);
    let without = (0..10).map(|g| size[g] * (1.0 - x.covered(g))).sum::<f64>() / size.iter().sum::<f64>().max(1e-9);
    json!({"price": x.price, "premiums": x.premiums, "claims": x.claims, "costs": x.costs, "unpaid": x.unpaid, "balance": x.balance, "months": x.months(), "account": x.acc.map(|a| a.0), "without": without, "groups": (0..10).map(|g| json!({"group": GroupKind::ALL[g].id(), "name": d.text(&w.settings.lang, &format!("group.{}", GroupKind::ALL[g].id())), "state": x.state[g], "insured": x.holds[g] * (1.0 - x.state[g]), "without": 1.0 - x.covered(g)})).collect::<Vec<_>>()})
}

pub fn card(w: &World, ask: &CardAsk) -> Option<Card> {
    let c = w.country(ask.country);
    let x = &c.society.insurers;
    if !x.ready || !x.open { return None; }
    let gdp = c.econ.m.gdp.max(1e-9);
    match ask.concept {
        "health_premium" => Some(Card::of(x.price / 1e6).fact("#card.premiums_gdp", x.premiums / gdp, "percent1", "").fact("#card.claims_gdp", x.claims / gdp, "percent1", "").fact("#card.insurer_costs", x.costs / x.premiums.max(1e-9), "percent0", "").fact("#card.insurer_months", x.months(), "number1", "")),
        "uninsured" => {
            let (size, _) = body::groups(c);
            let all = size.iter().sum::<f64>().max(1e-9);
            let mut list: Vec<(usize, f64)> = (0..10).map(|g| (g, (1.0 - x.covered(g)) * size[g] / all)).filter(|v| v.1 > 0.0005).collect();
            list.sort_by(|a, b| b.1.total_cmp(&a.1));
            Some(list.iter().take(5).fold(Card::of(list.iter().map(|v| v.1).sum()), |card, (g, v)| card.fact(&format!("#group.{}", GroupKind::ALL[*g].id()), *v, "percent1", "")))
        }
        _ => None,
    }
}
