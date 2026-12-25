use crate::steer;
use ni_core::prelude::*;
use ni_economy::firms::Out;

const SPENDING: [&str; 3] = ["spending", "welfare", "industry"];
const BLUR: f64 = 0.012;
const TOLD: f64 = 0.0025;

pub fn note(w: &mut World) {
    for c in w.countries.iter_mut().filter(|c| c.played()) { c.politics.cabinet.purse = c.steered("finance").then(|| (c.econ.x.fiscal.clone(), c.econ.x.tax_effort)); }
}

pub fn pinned(c: &Country, data: &GameData, domains: &[&str]) -> bool {
    c.politics.cabinet.pins.iter().any(|p| p.lever.strip_prefix("policy:").and_then(|k| data.find_policy(k)).is_some_and(|i| domains.contains(&data.policies[i.i()].domain.as_str())))
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let date = w.date;
    let Some((before, effort)) = w.country_mut(c).politics.cabinet.purse.take() else { return };
    let skill = steer::skill(w, ctx.data, c, "finance");
    let miss = BLUR * (1.0 - skill) * ctx.rng("cabinet.purse", c.0 as u64).normal();
    let (spend, tax) = { let co = w.country(c); (pinned(co, ctx.data, &SPENDING), pinned(co, ctx.data, &["tax"])) };
    let cap = w.country(c).politics.cabinet.orders.iter().find(|o| o.lever == "deficit").map(|o| o.value);
    let co = w.country_mut(c);
    let (idle, idle_effort) = (co.econ.x.fiscal.clone(), co.econ.x.tax_effort);
    co.econ.x.fiscal = before;
    co.econ.x.tax_effort = effort;
    co.econ.x.fiscal.now += miss;
    let hand = std::mem::replace(&mut co.controller, Controller::Algorithm);
    let mut out = Out::default();
    ni_economy::fiscal::month(co, date, &mut out);
    co.controller = hand;
    let f = &mut co.econ.x.fiscal;
    f.now -= miss * 0.75;
    if let Some(cap) = cap.filter(|cap| f.now > *cap && !spend) {
        let base = if f.held.abs() > 1e-6 { f.cut / f.held } else { 0.35 };
        f.cut = (f.cut + (0.3 * (f.now - cap)).min(0.008)).min(0.32 * base);
        f.held = f.cut / base;
    }
    if spend { (f.cut, f.held) = (idle.cut, idle.held); }
    if tax { f.relief = idle.relief; co.econ.x.tax_effort = idle_effort; }
    let cut = co.econ.x.fiscal.cut;
    let b = &mut co.politics.cabinet;
    if (cut - b.held).abs() > TOLD {
        let key = if cut > b.held { "cabinet.deed.tighter" } else { "cabinet.deed.looser" };
        b.held = cut;
        let id = b.next;
        b.next += 1;
        let (now, limit) = (co.econ.x.fiscal.now, co.econ.x.fiscal.limit);
        let who = steer::holder(w, c, "finance");
        w.country_mut(c).politics.cabinet.deeds.push(Errand {
            id, date, field: "finance".into(), who, action: "cabinet.purse".into(), params: Value::Null, key: key.into(), args: args! {"part" => (cut.abs() * 1000.0).round() / 10.0, "deficit" => (now * 1000.0).round() / 10.0, "limit" => (limit * 1000.0).round() / 10.0},
            value: [("wealth".to_string(), now - limit)].into(), cost: Cost::default(), by: "holder".into(),
        });
    }
    let outs = (0..w.countries.len()).map(|i| if i == c.i() { std::mem::take(&mut out) } else { Out::default() }).collect();
    ni_economy::effects::publish(w, outs);
}


pub fn needs_pact(c: &Country, date: Date) -> bool {
    let (m, x) = (&c.econ.m, &c.econ.x);
    x.cur.pact <= 0 && m.inflation > 0.35 && x.expected > 0.25 && x.fiscal.now < 0.08 && !x.quiet.iter().any(|q| q.0 == "stabilisation" && q.1 > date)
}
pub fn pact(w: &mut World, c: CountryId) -> Outcome {
    let date = w.date;
    let co = w.country_mut(c);
    co.econ.x.cur.pact = 24;
    co.econ.x.quiet.push(("stabilisation".into(), date.plus(48)));
    let a = args! {"country" => EntityRef::Country(c), "rate" => (co.econ.m.inflation * 100.0).round(), "target" => (co.econ.x.cur.path * 1000.0).round() / 10.0};
    let cause = w.cause(Some(c), "cause.stabilisation", a.clone(), false);
    w.emit(Event::new("stabilisation", 58.0).country(c).cause(cause).args(a));
    Outcome::ok("result.cabinet.pact", cause)
}
