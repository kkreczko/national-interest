use crate::{rules::{Rules, rules}, steer};
use ni_core::prelude::*;

const SPENDING: [&str; 3] = ["spending", "welfare", "industry"];

pub fn note(w: &mut World, ctx: &Ctx) {
    let rule = rules(ctx.data);
    for i in 0..w.countries.len() {
        let c = CountryId(i as u16);
        if !w.country(c).played() { continue; }
        let miss = rule.purse.blur * (1.0 - steer::skill(w, ctx.data, c, "finance")) * ctx.rng("cabinet.purse", c.0 as u64).normal();
        let co = w.country_mut(c);
        co.politics.cabinet.purse = co.steered("finance").then(|| (co.econ.x.fiscal.clone(), co.econ.x.tax_effort));
        if co.politics.cabinet.purse.is_some() { co.politics.cabinet.blur = miss; co.econ.x.fiscal.now += miss; }
    }
}

pub fn pinned(c: &Country, data: &GameData, domains: &[&str]) -> bool {
    c.politics.cabinet.pins.iter().any(|p| p.lever.strip_prefix("policy:").and_then(|k| data.find_policy(k)).is_some_and(|i| domains.contains(&data.policies[i.i()].domain.as_str())))
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let rule = rules(ctx.data);
    let date = w.date;
    let Some((before, effort)) = w.country_mut(c).politics.cabinet.purse.take() else { return };
    let (spend, tax) = { let co = w.country(c); (pinned(co, ctx.data, &SPENDING), pinned(co, ctx.data, &["tax"])) };
    let cap = w.country(c).politics.cabinet.orders.iter().find(|o| o.lever == "deficit").map(|o| o.value);
    let co = w.country_mut(c);
    let miss = std::mem::take(&mut co.politics.cabinet.blur);
    let f = &mut co.econ.x.fiscal;
    f.now -= miss * rule.purse.taken_back;
    if let Some(cap) = cap.filter(|cap| f.now > *cap && !spend) {
        let base = if f.held.abs() > 1e-6 { f.cut / f.held } else { rule.purse.response };
        f.cut = (f.cut + (rule.purse.tighten * (f.now - cap)).min(rule.purse.tighten_most)).min(rule.purse.held_most * base);
        f.held = f.cut / base;
    }
    if spend {
        let base = if before.held.abs() > 1e-6 { before.cut / before.held } else { 1.0 };
        f.cut = before.cut - before.cut.clamp(rule.purse.pinned[0], rule.purse.pinned[1]);
        f.held = f.cut / base;
    }
    if tax {
        f.relief = before.relief - before.relief.clamp(-rule.purse.relief, rule.purse.relief);
        co.econ.x.tax_effort = if before.relief < rule.purse.relief_all { effort * (1.0 - f.relief) / (1.0 - before.relief) } else { effort };
    }
    let cut = co.econ.x.fiscal.cut;
    let b = &mut co.politics.cabinet;
    if (cut - b.held).abs() > rule.purse.told {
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
}

pub fn needs_pact(rule: &Rules, c: &Country, date: Date) -> bool {
    let (m, x) = (&c.econ.m, &c.econ.x);
    x.cur.pact <= 0 && m.inflation > rule.purse.pact_inflation && x.expected > rule.purse.pact_expected && x.fiscal.now < rule.purse.pact_deficit && !x.quiet.iter().any(|q| q.0 == "stabilisation" && q.1 > date)
}
pub fn pact(rule: &Rules, w: &mut World, c: CountryId) -> Outcome {
    let date = w.date;
    let co = w.country_mut(c);
    co.econ.x.cur.pact = rule.purse.pact_months;
    co.econ.x.quiet.push(("stabilisation".into(), date.plus(rule.purse.pact_rest)));
    let a = args! {"country" => EntityRef::Country(c), "rate" => (co.econ.m.inflation * 100.0).round(), "target" => (co.econ.x.cur.path * 1000.0).round() / 10.0};
    let cause = w.cause(Some(c), "cause.stabilisation", a.clone(), false);
    w.emit(Event::new("stabilisation", rule.purse.news_pact).country(c).cause(cause).args(a));
    Outcome::ok("result.cabinet.pact", cause)
}
