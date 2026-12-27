use crate::{firms::Note, state::Quiet};
use ni_core::prelude::*;

pub fn catalytic(x: &EconX, now: Date) -> bool { x.credits.iter().any(|c| c.kind == Lender::Fund && c.missed == 0 && c.owed > 0.0 && now.months_since(c.last) < 9) }

pub fn month(w: &mut World) -> Vec<(usize, Note)> {
    let date = w.date;
    let mut back: Vec<(CountryId, f64, f64)> = vec![];
    let mut notes = vec![];
    for c in &mut w.countries {
        if c.econ.x.credits.is_empty() { continue; }
        let id = c.id;
        let Econ { ledger, gov, fx_dealer, m, x, .. } = &mut c.econ;
        let fx = m.fx.max(1e-12);
        let broke = x.default_months > 108 || x.funding < 0.6;
        let (mut interest, mut late, mut sent) = (0.0, 0.0, 0.0);
        for k in &mut x.credits {
            let age = date.months_since(k.since);
            let fee = k.owed * k.rate / 12.0;
            let part = if age > k.grace { (k.drawn / k.months.max(6) as f64).min(k.owed) } else { 0.0 };
            let can = if broke && !k.senior { 0.0 } else if broke { 0.6 } else { 1.0 };
            let paid = ledger.pay(*gov, *fx_dealer, (fee + part) * can * fx, Flow::Interest) / fx;
            interest += paid.min(fee) * fx;
            sent += paid * fx;
            x.owing.run.assumed += (fee - paid).max(0.0) * fx;
            k.owed = (k.owed + fee - paid).max(0.0);
            if paid < 0.95 * (fee + part) { k.missed += 1; if k.missed == 7 { late += k.owed; } } else { k.missed = (k.missed - 1).max(0); }
            for (l, s) in &k.lenders { back.push((*l, paid * s, paid.min(fee) * s)); }
        }
        x.credits.retain(|k| k.owed > 1e-3);
        x.settle(-sent, Flow::Interest);
        if interest > 0.0 { x.month_budget.push(("official_interest".into(), -interest)); }
        m.debt = x.debt(m.fx);
        if late > 0.0 && x.quiet_ok("credit_arrears", date) {
            x.quiet.push(("credit_arrears".into(), date.plus(24)));
            notes.push((id.i(), Note { key: "cause.credit_arrears".into(), own: true, event: Some(Event::new("credit_arrears", 46.0).country(id).args(args! {"country" => EntityRef::Country(id), "usd" => late.round() as i64})), ..Default::default() }));
        }
    }
    for (l, usd, gain) in back {
        let e = &mut w.countries[l.i()].econ;
        let v = usd * e.m.fx;
        let got = e.ledger.pay(e.fx_dealer, e.gov, v, Flow::Interest);
        e.x.settle(got, Flow::Interest);
        e.x.month_budget.push(("loan_income".into(), gain * e.m.fx));
        e.x.owing.run.assets -= got - gain * e.m.fx;
    }
    notes
}

pub fn restructure(x: &mut EconX, cut: f64) {
    for k in x.credits.iter_mut().filter(|k| !k.senior) { k.owed *= 1.0 - cut; k.missed = 0; }
}
