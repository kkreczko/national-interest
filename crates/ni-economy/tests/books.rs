use ni_core::prelude::*;
use ni_economy::{books, stat::Stat, Economy};
use std::sync::Arc;

const TOLERANCE: f64 = 1e-9;
const LENDER: &str = "DEU";

fn game() -> (Arc<GameData>, Engine) {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    (d, e)
}

#[test]
fn a_dearer_loan_in_foreign_currency_is_owed_abroad_by_the_bank_that_gave_it() {
    let (d, mut e) = game();
    let st = Stat::new(&d);
    let c = e.world.country_mut(d.find_country("TUR").unwrap());
    let (loans, owed, debts, y) = (c.econ.loans, c.econ.x.books.owed, books::debts(c), c.econ.m.gdp);
    assert!(owed > 0.01 * y && owed < debts);
    let more = books::dearer(c, 0.5);
    assert!((more - 0.5 * owed).abs() < 1e-9 * y);
    for (now, was) in [(c.econ.loans, loans), (c.econ.x.books.owed, owed), (books::debts(c), debts)] { assert!((now - was - more).abs() < 1e-9 * y); }
    let (dealer, owed) = (c.econ.ledger.balance(c.econ.fx_dealer), c.econ.x.books.owed);
    let back: f64 = c.firms.iter_mut().filter(|f| !f.bankrupt).map(|f| { let v = 0.1 * f.debt; f.debt -= v; v }).sum();
    books::lend(&st, c);
    let sent = c.econ.ledger.balance(c.econ.fx_dealer) - dealer;
    assert!((sent - back * owed / (debts + more)).abs() < 1e-6 * y);
    assert!((owed - c.econ.x.books.owed - sent).abs() < 1e-6 * y);
    let italy = e.world.country_mut(d.find_country("ITA").unwrap());
    let loans = italy.econ.loans;
    assert_eq!((italy.econ.x.books.owed, books::dearer(italy, 0.5), italy.econ.loans), (0.0, 0.0, loans));
}

#[test]
fn what_firms_owe_abroad_at_the_start_comes_from_the_statistics_and_arrears_send_nothing() {
    let (d, mut e) = game();
    let st = Stat::new(&d);
    let table = books::ForeignLoans::table(&d);
    let usd = |c: &Country| c.econ.x.books.owed / c.econ.m.fx;
    let at = |iso: &str| table.at(e.world.date.year(), iso);
    let (iran, turkey, late) = (at("IRN").0, at("TUR").0, at("VEN").1);
    assert!(at("IRN").0 < 0.01 * at("TUR").0 && late > 0.5);
    for (iso, v) in [("IRN", iran), ("TUR", turkey)] { let c = e.world.country(d.find_country(iso).unwrap()); assert!((usd(c) - v.min(books::debts(c) / c.econ.m.fx)).abs() < 1e-6 * v, "{iso} {} {v}", usd(c)); }
    let c = e.world.country_mut(d.find_country("VEN").unwrap());
    let (owed, seen, dealer) = (c.econ.x.books.owed, c.econ.x.books.seen, c.econ.ledger.balance(c.econ.fx_dealer));
    let before = books::debts(c);
    assert!(owed > 0.0 && (seen - before).abs() < 1e-6 * seen);
    for f in c.firms.iter_mut().filter(|f| !f.bankrupt) { f.debt *= 0.9; }
    let back = before - books::debts(c);
    books::lend(&st, c);
    let sent = c.econ.ledger.balance(c.econ.fx_dealer) - dealer;
    assert!((sent - back * owed / seen * (1.0 - late)).abs() < 1e-9 * owed && sent < 0.5 * back);
    assert!((owed - c.econ.x.books.owed - sent).abs() < 1e-9 * owed);
}

#[test]
fn reserves_shared_inside_a_union_of_currencies_leave_a_claim_behind() {
    let (d, mut e) = game();
    let ids: Vec<CountryId> = e.world.countries.iter().filter(|c| c.currency.code == "XAF").map(|c| c.id).collect();
    for _ in 0..24 { e.step_month(&[]); }
    let claims: Vec<f64> = ids.iter().map(|c| e.world.country(*c).econ.x.books.union).collect();
    let moved: f64 = claims.iter().map(|v| v.abs()).sum();
    println!("{:?}", ids.iter().zip(&claims).map(|(c, v)| format!("{} {v:.0}", d.countries[c.i()].iso3)).collect::<Vec<_>>());
    assert!(moved > 1.0);
    assert!(claims.iter().sum::<f64>().abs() < 1e-6 * moved);
}

#[test]
fn the_balances_of_the_state_the_private_sector_and_abroad_sum_to_nought_every_month_in_every_state() {
    let (_, mut e) = game();
    let mut worst = (0.0, String::new());
    let mut faults = vec![];
    for month in 1..=24 {
        e.step_month(&[]);
        for c in e.world.countries.iter().filter(|c| c.alive()) {
            let (b, y) = (&c.econ.x.books, c.econ.m.gdp.max(1e-9));
            let (gap, turned) = ((b.balance.sum() / y).abs().max((b.rest / y).abs()), (b.revalued.sum() / y).abs());
            if gap > worst.0 { worst = (gap, format!("{} month {month}", c.iso3)); }
            let m = c.econ.x.owing.month;
            let budget = b.balance.state + m.deficit + m.assumed - m.relief + m.rest;
            if month > 1 && (budget / y).abs() > TOLERANCE { faults.push(format!("{} month {month}: the balance of the state is {budget:e} away from its budget", c.iso3)); }
            let p = b.balance;
            if ((p.homes + p.firms + p.banks - p.private) / y).abs() > TOLERANCE || (b.traded.sum() / y).abs() > TOLERANCE { faults.push(format!("{} month {month}: the parts of the private sector {p:?}, shares {:?}", c.iso3, b.traded)); }
            let paid: f64 = c.econ.x.budget.spending.iter().filter(|i| ["bond_interest", "bond_interest_home", "bond_indexation"].contains(&i.key.as_str())).map(|i| i.month).sum();
            if ((b.coupon.total() - paid) / y).abs() > TOLERANCE { faults.push(format!("{} month {month}: interest of {paid} was received as {:?}", c.iso3, b.coupon)); }
            if gap > TOLERANCE || turned > TOLERANCE { faults.push(format!("{} month {month}: {:?} revalued {:?} rest {:e} of {y}", c.iso3, b.balance, b.revalued, b.rest)); }
        }
    }
    println!("largest gap {:e} of yearly output, {}", worst.0, worst.1);
    assert!(faults.is_empty(), "{} faults, first {:#?}", faults.len(), &faults[..faults.len().min(8)]);
}

#[test]
fn money_from_nowhere_shows_as_the_rest_and_a_swap_line_does_not() {
    let (d, mut e) = game();
    let (me, from) = (d.find_country("TUR").unwrap(), d.find_country(LENDER).unwrap());
    e.step_month(&[]);
    let x = &mut e.world.country_mut(me).econ;
    let made = x.ledger.issue(x.bank, 0.001 * x.m.gdp, Flow::Other);
    e.step_month(&[]);
    let b = &e.world.country(me).econ.x.books;
    assert!((b.rest + made).abs() < 1e-3 * made, "{} against {made}", b.rest);
    e.world.country_mut(me).politics.capital = 100.0;
    e.world.diplomacy.rel_mut(me, from).score = 100.0;
    e.execute(Command::new(me, Source::Player, "economy.swap_line", json!({"country": LENDER, "amount": 0.001}))).unwrap();
    assert!(e.world.country(from).econ.x.books.swaps > 0.0);
    let mut paid = 0.0;
    for _ in 0..14 {
        e.step_month(&[]);
        for c in [me, from] { let k = &e.world.country(c).econ; assert!((k.x.books.rest / k.m.gdp).abs() < TOLERANCE, "{}", k.x.books.rest); }
        paid += e.world.country(from).econ.x.books.month.swaps;
    }
    assert!(paid > 0.0 && e.world.country(from).econ.x.books.swaps.abs() < 1e-6);
}

#[test]
fn the_debt_of_the_first_day_is_held_by_those_the_record_names() {
    let table = |d: &GameData| books::Holders::table(d).starts[&d.start.to_string()].clone();
    for start in [2008, 2027] {
        let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
        let e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
        let record = table(&d);
        for iso in ["POL", "DEU", "JPN", "USA", "ITA", "GRC"] {
            let c = e.world.country(d.find_country(iso).unwrap());
            let (x, h) = (&c.econ.x, &record[iso]);
            let has = books::by_holder(&x.bonds, x.books.via).map(|v| v / x.bonds.total());
            for (k, (now, was)) in books::HOLDERS.iter().zip(has.into_iter().zip([h.0, h.1, h.2, h.3, h.4])) { assert!((now - was).abs() < 0.01, "{start} {iso} {k}: {now:.3}, on record {was:.3}"); }
            let of_groups: f64 = c.regions.iter().flat_map(|r| r.econ.bonds).sum();
            assert!((of_groups - x.bonds.domestic).abs() < 1e-9 * x.bonds.total(), "{start} {iso}: {of_groups} of {}", x.bonds.domestic);
        }
    }
}

#[test]
fn a_central_bank_that_buys_bonds_changes_who_is_owed_and_not_what_is_owed() {
    let (d, mut e) = game();
    let id = d.find_country("POL").unwrap();
    e.step_month(&[]);
    let c = e.world.country_mut(id);
    (c.econ.x.cur.qe, c.econ.x.cur.qe_left) = (0.12, 3);
    let (before, y) = (c.econ.x.bonds, c.econ.m.gdp);
    let mut moved = 0.0;
    for _ in 0..3 {
        let was = e.world.country(id).econ.x.owing.debt;
        e.step_month(&[]);
        let x = &e.world.country(id).econ.x;
        let m = x.owing.month;
        assert!((x.owing.debt - was - m.deficit - m.cash - m.currency - m.assets - m.assumed + m.relief).abs() < TOLERANCE * y && (m.rest / y).abs() < TOLERANCE, "{m:?}");
        assert!((x.books.rest / y).abs() < TOLERANCE, "{}", x.books.rest);
        moved += x.books.coupon.central;
    }
    let after = e.world.country(id).econ.x.bonds;
    assert!(after.central - before.central > 0.025 * y && after.bank < before.bank && after.foreign < before.foreign && moved > 0.0, "{before:?} {after:?}");
}

#[test]
fn remittances_and_interest_that_leave_one_state_reach_another() {
    let (d, mut e) = game();
    for books in [books::lenders(&d, &e.world), books::senders(&d, &e.world)] { assert!((books.iter().sum::<f64>() - 1.0).abs() < 1e-9); }
    for month in 0..4 {
        let fx: Vec<f64> = e.world.countries.iter().map(|c| c.econ.m.fx).collect();
        e.step_month(&[]);
        if month == 0 { continue; }
        for flow in [Flow::Remittance, Flow::Interest] {
            let v: Vec<f64> = e.world.countries.iter().zip(&fx).map(|(c, fx)| c.econ.ledger.side_last(flow, Purse::Abroad) / fx).collect();
            let (left, moved) = (v.iter().sum::<f64>(), v.iter().map(|v| v.abs()).sum::<f64>());
            assert!(moved > 0.0 && left.abs() < 0.1 * moved, "month {month}, {}: {left} of {moved} reaches no state", flow.name());
        }
    }
}

#[test]
fn people_whose_bonds_become_deposits_are_no_richer() {
    let (d, mut e) = game();
    let id = d.find_country("ITA").unwrap();
    e.step_month(&[]);
    let kept = e.save().unwrap();
    let plan = |part: f64, given: bool| -> f64 {
        let mut e = Engine::load(d.clone(), vec![Box::new(Economy)], Box::new(Idle), &kept).unwrap();
        let Country { regions, econ, .. } = e.world.country_mut(id);
        for r in regions.iter_mut() {
            for k in 0..10 {
                let v = econ.ledger.issue(r.groups[k].acc, r.econ.bonds[k] * part, Flow::AssetSale);
                if given { continue; }
                r.econ.bonds[k] -= v;
                econ.x.bonds.domestic -= v;
                econ.x.bonds.central += v;
            }
        }
        e.step_month(&[]);
        e.world.country(id).regions.iter().flat_map(|r| r.econ.plan).sum()
    };
    let (usual, swapped, given) = (plan(0.0, false), plan(0.05, false), plan(0.05, true));
    assert!((swapped / usual - 1.0).abs() < 0.25 * (given / usual - 1.0), "plans {usual}, after a swap {swapped}, after a gift {given}");
}

#[test]
fn banks_send_abroad_a_windfall_and_not_the_profit_their_owners_live_on() {
    let sent = |gift: f64| {
        let (d, mut e) = game();
        let id = d.find_country("IND").unwrap();
        {
            let c = &mut e.world.country_mut(id).econ;
            let (bank, dealer, y) = (c.bank, c.fx_dealer, c.m.gdp);
            c.ledger.issue(bank, gift * y, Flow::AssetSale);
            c.ledger.retire(dealer, 0.01 * y, Flow::AssetSale);
        }
        e.step_month(&[]);
        let c = &e.world.country(id).econ;
        c.x.books.abroad * c.m.fx / c.m.gdp
    };
    let (usual, windfall) = (sent(0.0), sent(0.02));
    println!("sent abroad by the banks of India in a month, share of yearly output: {usual:.5}, {windfall:.5} after a windfall of .02");
    assert!(usual < 2e-4 && windfall > 2e-3, "{usual} {windfall}");
}
