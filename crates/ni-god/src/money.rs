use crate::{power::*, rules::rules};
use ni_core::prelude::*;

pub fn powers() -> Vec<Power> {
    use Scope::*;
    vec![
        power("currency", MONEY, States, vec![share("change")], |w, a| { if a.aim.states.iter().all(|c| own(w, *c).is_none()) { Err("these states do not have a currency of their own".into()) } else { Ok(Guess::new()) } }, currency),
        power("debt", MONEY, States, vec![pick("way", &["cancel", "impose"]), share("share")], owed, debt),
        power("money", MONEY, States, vec![pick("holder", &["government", "households", "firms"]), share("gdp")], |w, a| Ok(guess(&[("usd_m", a.aim.states.iter().map(|c| usd(w, *c)).sum::<f64>() * a.n("gdp"))])), purse),
        power("bank", MONEY, States, vec![share("loss")], |w, a| Ok(guess(&[("usd_m", a.aim.states.iter().map(|c| { let c = w.country(*c); c.econ.ledger.balance(c.econ.bank).max(0.0) / c.econ.m.fx.max(1e-9) }).sum::<f64>() * a.n("loss"))])), bank),
        power("crash", MONEY, States, vec![share("fall")], |w, a| Ok(guess(&[("usd_m", a.aim.states.iter().map(|c| { let c = w.country(*c); c.firms.iter().filter(|f| !f.bankrupt).map(|f| f.share_price * f.shares).sum::<f64>() / c.econ.m.fx.max(1e-9) }).sum::<f64>() * a.n("fall"))])), crash),
        power("mania", MONEY, States, vec![share("rise")], |w, a| if a.aim.states.iter().all(|c| w.country(*c).market.list.is_empty()) { Err("these states have no stock exchange".into()) } else { Ok(guess(&[("usd_m", a.aim.states.iter().map(|c| { let c = w.country(*c); c.market.cap / c.econ.m.fx.max(1e-9) }).sum::<f64>() * a.n("rise"))])) }, mania),
        power("firm", MONEY, Firm, vec![pick("fate", &["bankrupt", "windfall", "nationalize"])], standing, firm),
    ]
}

fn usd(w: &World, c: CountryId) -> f64 { let m = &w.country(c).econ.m; m.gdp / m.fx.max(1e-9) }
fn own(w: &World, c: CountryId) -> Option<CountryId> { (!matches!(w.country(c).econ.x.cur.regime, FxRegime::Adopted | FxRegime::Union)).then_some(c) }
fn currency(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let jolt = -(1.0 + a.n("change")).ln();
    for c in a.aim.states.clone() { if own(w, c).is_some() { let x = &mut w.country_mut(c).econ.x.cur; x.jolt += jolt; if jolt > 0.0 { x.credibility *= 1.0 - rule.money.credibility * jolt.min(1.0); } } }
    Ok(())
}
fn owed(w: &World, a: &Cast) -> Result<Guess, String> {
    let cancel = a.s("way") == "cancel";
    if cancel && a.n("share") > 1.0 { return Err("no more than the whole debt can be cancelled".into()); }
    let v = a.aim.states.iter().map(|c| { let m = &w.country(*c).econ.m; if cancel { -m.debt / m.fx.max(1e-9) } else { usd(w, *c) } }).sum::<f64>() * a.n("share");
    Ok(guess(&[("usd_m", v)]))
}
fn debt(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let k = a.n("share");
    let cancel = a.s("way") == "cancel";
    for c in a.aim.states.clone() {
        let e = &mut w.country_mut(c).econ;
        let (b, m, fx) = (&mut e.x.bonds, &mut e.m, e.ledger.balance(e.bank));
        let was = b.total();
        if cancel {
            let hit = e.ledger.retire(e.bank, (b.bank * k).min(fx.max(0.0) * rule.money.bank_paid), Flow::Repayment);
            e.x.books.run.decree -= (b.bank + b.central) * k - hit;
            for v in [&mut b.bank, &mut b.central, &mut b.foreign, &mut b.domestic] { *v *= 1.0 - k; }
        } else { b.foreign += m.gdp * k; }
        m.debt = b.total();
        let (now, fx) = (m.debt, m.fx);
        a.add("usd_m", ((now - was) / fx.max(1e-9)).round());
        let cause = natural(w, if cancel { "debt_gone" } else { "debt_new" }, args! {"country" => EntityRef::Country(c)});
        seen(w, if cancel { "debt_gone" } else { "debt_new" }, rule.money.news_debt, Some(c), None, cause, args! {"country" => EntityRef::Country(c), "amount" => (now - was).abs().round()});
    }
    Ok(())
}
fn purse(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let (k, who) = (a.n("gdp"), a.s("holder").to_string());
    for c in a.aim.states.clone() {
        let co = w.country_mut(c);
        let all = co.econ.m.gdp * k;
        let accounts: Vec<(Acc, f64)> = match who.as_str() {
            "government" => vec![(co.econ.gov, 1.0)],
            "households" => co.regions.iter().flat_map(|r| &r.groups).map(|g| (g.acc, if k > 0.0 { g.size } else { co.econ.ledger.balance(g.acc).max(0.0) })).collect(),
            _ => co.firms.iter().filter(|f| !f.bankrupt).map(|f| (f.acc, if k > 0.0 { f.revenue_y } else { co.econ.ledger.balance(f.acc).max(0.0) })).chain(co.regions.iter().filter_map(|r| r.econ.small_acc).map(|s| (s, co.econ.ledger.balance(s).max(0.0)))).collect(),
        };
        let sum: f64 = accounts.iter().map(|x| x.1).sum::<f64>().max(1e-9);
        let fx = co.econ.m.fx.max(1e-9);
        let mut moved = 0.0;
        for (acc, v) in accounts {
            let n = all * v / sum;
            let l = &mut co.econ.ledger;
            moved += if n >= 0.0 { l.issue(acc, n, Flow::Other) } else { let have = l.balance(acc).max(0.0); let n = if who == "government" { -n } else { (-n).min(have * rule.money.purse_taken) }; -l.retire(acc, n, Flow::Other) };
        }
        co.econ.x.books.run.decree -= moved;
        a.add("usd_m", (moved / fx).round());
        let args = args! {"country" => EntityRef::Country(c), "amount" => moved.abs().round(), "holder" => format!("#god.holder.{who}")};
        let key = if k > 0.0 { "money_new" } else { "money_gone" };
        let cause = natural(w, key, args.clone());
        seen(w, key, rule.money.news_purse, Some(c), None, cause, args);
    }
    Ok(())
}
fn bank(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let k = a.n("loss");
    for c in a.aim.states.clone() {
        let e = &mut w.country_mut(c).econ;
        let v = e.ledger.retire(e.bank, e.ledger.balance(e.bank).max(0.0) * k, Flow::Other);
        e.bad_loans += v;
        e.x.books.run.decree += v;
        e.x.panic = (e.x.panic + rule.money.panic * k).min(1.0);
        e.x.trust_bank *= 1.0 - rule.money.trust_bank * k;
        a.add("usd_m", (v / w.country(c).econ.m.fx.max(1e-9)).round());
    }
    Ok(())
}
fn crash(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let k = 1.0 - a.n("fall");
    for c in a.aim.states.clone() {
        let co = w.country_mut(c);
        let date = co.market.beat;
        if co.market.awake(Date(date)) && !co.market.list.is_empty() { co.market.sway(k); } else { co.firms.iter_mut().filter(|f| !f.bankrupt).for_each(|f| f.share_price *= k); co.econ.m.stock_index *= k; }
        let m = &mut co.econ.m;
        m.business_confidence *= 1.0 - rule.money.firms_fear * (1.0 - k);
        m.consumer_confidence *= 1.0 - rule.money.homes_fear * (1.0 - k);
        let args = args! {"country" => EntityRef::Country(c), "fall" => (100.0 * (1.0 - k)).round()};
        let cause = natural(w, "crash", args.clone());
        seen(w, "crash", rule.money.news_crash, Some(c), None, cause, args);
        w.impact(EntityRef::Group(c, GroupKind::Entrepreneurs.i() as u8), rule.money.crash_mood * (1.0 - k), 0.0, cause);
    }
    Ok(())
}
fn mania(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let k = 1.0 + a.n("rise");
    for c in a.aim.states.clone() {
        let co = w.country_mut(c);
        co.market.sway(k);
        let args = args! {"country" => EntityRef::Country(c), "rise" => (100.0 * (k - 1.0)).round()};
        let cause = natural(w, "mania", args.clone());
        seen(w, "mania", rule.money.news_mania, Some(c), None, cause, args);
        w.impact(EntityRef::Group(c, GroupKind::Entrepreneurs.i() as u8), rule.money.mania_mood * (k - 1.0).min(1.0), 0.0, cause);
    }
    Ok(())
}
fn standing(w: &World, a: &Cast) -> Result<Guess, String> {
    let f = w.firm(a.firm());
    if f.bankrupt { return Err("this firm is already bankrupt".into()); }
    if a.s("fate") == "nationalize" && f.ownership == Ownership::State { return Err("this firm already belongs to the state".into()); }
    Ok(guess(&[("people", f.workers * 1000.0)]))
}
fn firm(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let id = a.firm();
    let c = id.country();
    let me = EntityRef::Firm(id);
    let (hq, workers) = { let f = w.firm(id); (f.hq, f.workers) };
    match a.s("fate") {
        "bankrupt" => {
            let co = w.country_mut(c);
            let f = &mut co.firms[id.idx()];
            f.bankrupt = true;
            let bad = std::mem::take(&mut f.debt);
            let e = &mut co.econ;
            let v = e.ledger.retire(e.bank, bad.min(e.ledger.balance(e.bank).max(0.0)), Flow::Repayment);
            let gone = bad.min(e.loans);
            e.loans -= gone;
            e.x.books.run.decree += v - gone;
            e.bad_loans += bad;
            a.note("lost", v.round());
            let cause = natural(w, "ruined", args! {"firm" => me});
            w.emit(Event::new("bankruptcy", rule.money.news_firm).country(c).entity(me).region(hq).cause(cause).args(args! {"firm" => me, "debt" => bad.round(), "workers" => (workers * 1000.0).round() as i64}));
            w.impact(me, -1.0, -bad, cause);
        }
        "windfall" => { let co = w.country_mut(c); let f = &co.firms[id.idx()]; let (acc, n) = (f.acc, rule.money.windfall * f.revenue_y); let n = co.econ.ledger.issue(acc, n, Flow::Other); co.econ.x.books.run.decree -= n; a.note("amount", n.round()); }
        _ => {
            let f = &mut w.country_mut(c).firms[id.idx()];
            f.ownership = Ownership::State;
            f.owners = vec![(EntityRef::Country(c), 1.0)];
            let cause = natural(w, "seized", args! {"firm" => me});
            w.emit(Event::new("nationalized", rule.money.news_firm).country(c).entity(me).cause(cause).args(args! {"firm" => me, "country" => EntityRef::Country(c), "amount" => 0}));
        }
    }
    Ok(())
}
