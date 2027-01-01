use ni_core::prelude::*;
use ni_economy::{money, Economy};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| { let mut e = Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "en"); months(&mut e, 3); e.save().unwrap() }) }
fn engine() -> Engine { Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), start()).unwrap() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn econ<'a>(e: &'a Engine, k: &str) -> &'a Econ { &e.world.country(id(k)).econ }
fn mid(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); v[v.len() / 2] }

#[test]
fn no_bound_keeps_a_worthless_currency_strong() {
    let mut e = engine();
    let k = 400.0;
    for s in ["NGA", "PAK"] {
        money::rescale(&mut e.world, id(s), 1.0 / k);
        let c = &mut e.world.country_mut(id(s)).econ;
        c.m.fx /= k;
        c.x.ext_value /= k;
    }
    let dear = |e: &Engine, s: &str| (econ(e, s).m.cpi / econ(e, s).m.fx).ln();
    let before: Vec<f64> = ["NGA", "PAK"].iter().map(|s| dear(&e, s)).collect();
    months(&mut e, 12);
    for (s, b) in ["NGA", "PAK"].iter().zip(before) {
        println!("{s}: prices abroad {:.2} times the usual, a year later {:.2}", b.exp(), dear(&e, s).exp());
        assert!(b - dear(&e, s) > 3.2, "{s}");
    }
}

#[test]
fn a_closed_door_keeps_reserves_in_a_panic_and_opens_a_street_market() {
    let states = ["POL", "BRA", "MEX", "KOR", "TUR"];
    let play = |to: Option<f64>| {
        let mut e = engine();
        let k = data().policy("capital_controls").i();
        for s in states {
            let c = e.world.country_mut(id(s));
            let x = &mut c.econ.x;
            x.panic = 0.8;
            x.trust_bank = 0.4;
            x.cur.credibility *= 0.4;
            x.spread += 0.08;
            x.expected += 0.06;
            if let Some(v) = to { c.policies[k] = if v < 0.0 { c.policies[k] - v } else { v }; }
        }
        months(&mut e, 3);
        let near: Vec<[f64; 3]> = states.iter().map(|s| { let q = econ(&e, s); [q.m.reserves.ln(), q.m.fx.ln(), q.x.cur.street] }).collect();
        months(&mut e, 9);
        (near, states.map(|s| econ(&e, s).x.cur.shy))
    };
    let (free, shut, tiny) = (play(None), play(Some(1.0)), play(Some(-0.001)));
    let gap = |a: &Vec<[f64; 3]>, k: usize| mid(a.iter().zip(&free.0).map(|(a, b)| a[k] - b[k]).collect());
    println!("three months of controls: reserves {:+.4}, dollar {:+.4}, street {:+.3}; placebo {:+.6} {:+.6}; wary {:?}", gap(&shut.0, 0), gap(&shut.0, 1), gap(&shut.0, 2), gap(&tiny.0, 0), gap(&tiny.0, 1), shut.1);
    assert!(gap(&shut.0, 0) > 3.0 * gap(&tiny.0, 0).abs() && gap(&shut.0, 0) > 0.0);
    assert!(gap(&shut.0, 1) < -3.0 * gap(&tiny.0, 1).abs() && gap(&shut.0, 1) < 0.0);
    assert!(gap(&shut.0, 2) > 0.05);
    assert!(shut.1.iter().all(|v| *v > 0.1));
}

#[test]
fn a_central_bank_rebuilds_reserves_it_has_lost() {
    let states = ["POL", "BRA", "MEX", "IDN", "PHL", "KEN"];
    let play = |usual: bool| {
        let mut e = engine();
        for s in states {
            let c = &mut e.world.country_mut(id(s)).econ;
            if !usual { c.x.cur.cover0 = 0.0; }
            c.m.reserves *= 0.5;
            c.x.cur.assets.iter_mut().for_each(|v| *v *= 0.5);
        }
        let from: Vec<f64> = states.iter().map(|s| econ(&e, s).m.reserves.ln()).collect();
        months(&mut e, 24);
        states.iter().zip(from).map(|(s, b)| econ(&e, s).m.reserves.ln() - b).collect::<Vec<_>>()
    };
    let (keen, idle) = (play(true), play(false));
    println!("half the reserves lost, two years later: {keen:.2?}, without a goal {idle:.2?}");
    let gain = mid(keen.iter().zip(&idle).map(|(a, b)| a - b).collect());
    assert!(gain > 0.1 && gain < 0.6, "{gain}");
}

#[test]
fn reserves_shut_out_of_every_currency_stay_in_gold() {
    let mut e = engine();
    let who = id("IRN");
    let c = e.world.country_mut(who);
    c.econ.x.cur.blocked = [true, true, true, false, false];
    c.politics.capital = 100.0;
    let free = c.econ.m.reserves;
    c.econ.x.cur.assets = [0.0, 0.0, 0.0, free, 0.0];
    e.execute(Command::new(who, Source::Player, "economy.reserve_mix", serde_json::json!({"asset": "gold", "share": 0.6}))).unwrap();
    println!("{:?}", econ(&e, "IRN").x.cur.assets);
    assert!(econ(&e, "IRN").x.cur.assets[4] == 0.0 && econ(&e, "IRN").x.cur.assets[3] > 0.99 * free);
}

#[test]
fn who_uses_the_money_of_another_state_has_its_rate_from_the_first_day() {
    let e = Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    let rate = |k: &str| econ(&e, k).m.policy_rate;
    for (user, issuer) in [("MNE", "DEU"), ("KOS", "DEU"), ("LIE", "CHE"), ("ECU", "USA"), ("PSE", "ISR"), ("KIR", "AUS")] { assert!((rate(user) - rate(issuer)).abs() < 1e-9, "{user} {} {issuer} {}", rate(user), rate(issuer)); }
    for k in ["MNE", "ECU"] { assert!(econ(&e, k).m.bond_yield > rate(k), "{k}"); }
}

fn bought_abroad(pegged: bool) -> (Engine, FirmId, FirmId) {
    let mut e = engine();
    let (host, home) = (id("FRA"), id("HUN"));
    if pegged {
        e.world.country_mut(home).politics.capital = 100.0;
        e.execute(Command::new(home, Source::Player, "economy.currency_regime", serde_json::json!({"regime": "peg", "anchor": "EUR"}))).unwrap();
        months(&mut e, 4);
        assert!(econ(&e, "HUN").x.cur.regime == FxRegime::Peg);
    }
    let worth = |f: &Firm| f.share_price * f.shares;
    let size = 0.1 * econ(&e, "HUN").m.gdp / econ(&e, "HUN").m.fx * econ(&e, "FRA").m.fx;
    let firm = e.world.country(host).firms.iter().filter(|f| !f.bankrupt && f.owners.is_empty()).min_by(|a, b| (worth(a) - size).abs().total_cmp(&(worth(b) - size).abs())).unwrap().id;
    let owner = e.world.country(home).firms.iter().filter(|f| !f.bankrupt && matches!(f.ownership, Ownership::Private | Ownership::Foreign)).max_by(|a, b| worth(a).total_cmp(&worth(b))).unwrap().id;
    let f = e.world.firm_mut(owner);
    (f.ownership, f.owners) = (Ownership::Private, vec![]);
    let f = e.world.firm_mut(firm);
    (f.ownership, f.owners) = (Ownership::Foreign, vec![(EntityRef::Firm(owner), 0.6)]);
    (e, firm, owner)
}
fn seize(e: &mut Engine, firm: FirmId, compensation: f64) {
    let cause = e.world.cause(Some(firm.country()), "cause.law", Default::default(), false);
    e.world.country_mut(firm.country()).pending_ops.push((LawOp::Nationalize { firm, compensation }, cause));
}

#[test]
fn what_a_state_pays_for_a_seized_firm_is_what_its_owner_abroad_gets() {
    for compensation in [0.0, 0.5, 1.0] {
        let (mut e, firm, owner) = bought_abroad(false);
        let before = e.world.clone();
        seize(&mut e, firm, compensation);
        let d = data();
        ni_economy::act::pending(&ni_economy::stat::Stat::new(&d), &mut e.world, &Ctx { data: &d, seed: 7, tick: 0, systems: &[] });
        let worth = { let f = before.firm(firm); f.share_price * f.shares };
        let moved = |c: CountryId, of: &dyn Fn(&Country) -> f64| of(e.world.country(c)) - of(before.country(c));
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-5 + 1e-6 * b.abs();
        let (host, home) = (firm.country(), owner.country());
        let (paid, due) = (-moved(host, &|c| c.econ.ledger.balance(c.econ.gov)), 0.6 * worth * compensation);
        let got = moved(home, &|c| c.econ.ledger.balance(c.firms[owner.idx()].acc));
        println!("compensation {compensation}: worth {worth:.1}, paid abroad {paid:.1}, the owner got {got:.1} of its own money");
        assert!(near(paid, due) && near(moved(host, &|c| c.econ.ledger.balance(c.econ.fx_dealer)), paid));
        assert!(near(got / before.country(home).econ.m.fx, paid / before.country(host).econ.m.fx) && near(moved(home, &|c| c.econ.ledger.balance(c.econ.fx_dealer)), -got));
        assert!(near(moved(host, &|c| c.econ.x.bonds.domestic), 0.4 * worth * compensation));
        for c in &e.world.countries {
            c.econ.ledger.check().unwrap();
            assert!(near(moved(c.id, &|c| c.econ.ledger.issued()), 0.0) && moved(c.id, &|c| c.econ.m.reserves) == 0.0 && moved(c.id, &|c| c.econ.x.foreign_assets) == 0.0, "{}", c.iso3);
        }
        assert_eq!(e.world.firm(firm).owners, vec![(EntityRef::Country(host), 1.0)]);
    }
}

#[test]
fn a_seized_firm_brings_its_home_no_more_reserves_than_were_paid() {
    let (e, firm, owner) = bought_abroad(true);
    let kept = e.save().unwrap();
    let paid = { let f = e.world.firm(firm); 0.6 * f.share_price * f.shares / econ(&e, "FRA").m.fx };
    let play = |compensation: Option<f64>| {
        let mut e = Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), &kept).unwrap();
        if let Some(k) = compensation { seize(&mut e, firm, k); }
        months(&mut e, 6);
        (e.world.country(owner.country()).econ.m.reserves, e.world.country(firm.country()).econ.m.reserves)
    };
    let (quiet, free, full) = (play(None), play(Some(0.0)), play(Some(1.0)));
    println!("paid {paid:.0} m USD; reserves of the owner's home {:.0} left alone, {:.0} without compensation, {:.0} with it; of the state that seized {:.0}, {:.0}, {:.0}", quiet.0, free.0, full.0, quiet.1, free.1, full.1);
    assert!((free.0 - quiet.0).abs() < 0.05 * paid);
    assert!(full.0 - quiet.0 > 0.5 * paid && full.0 - quiet.0 < 1.02 * paid);
    assert!(full.1 < quiet.1);
}

#[test]
fn a_bank_answers_to_output_before_work_and_prices_tell() {
    let states = ["USA", "AUS", "POL"];
    let after = |k: f64| {
        let mut e = engine();
        for s in states { let v = &mut e.world.country_mut(id(s)).econ.x.gdp_real_months; let n = v.len(); for m in &mut v[n - 2..] { *m *= k; } }
        months(&mut e, 1);
        states.map(|s| { let m = econ(&e, s); (m.m.policy_rate, m.x.cur.reasons.iter().find(|r| r.0 == "why.rate_growth").unwrap().1, m.m.unemployment) })
    };
    let (usual, fallen) = (after(1.0), after(0.97));
    for (s, (a, b)) in states.iter().zip(usual.iter().zip(&fallen)) {
        println!("{s}: rate {:.3}% as it was, {:.3}% after output fell by 3% for two months; the wish moved by {:.2} points", 100.0 * a.0, 100.0 * b.0, 100.0 * (b.1 - a.1));
        assert!(b.0 < a.0, "{s}: the bank does not see that output has fallen");
        assert!((a.0 - b.0) < 0.1 * (a.1 - b.1), "{s}: the bank goes the whole way at once");
        assert!((a.2 - b.2).abs() < 0.002, "{s}: unemployment told first");
    }
}
