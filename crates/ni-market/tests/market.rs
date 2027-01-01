use ni_core::{model::market::*, prelude::*};
use ni_economy::Economy;
use ni_market::MarketSystem;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn systems() -> Vec<Box<dyn System>> { vec![Box::new(Economy), Box::new(MarketSystem)] }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| { let mut e = Engine::new(data(), systems(), Box::new(Idle), 7, "en"); e.paranoid = true; months(&mut e, 2); e.save().unwrap() }) }
fn engine() -> Engine { let mut e = Engine::load(data(), systems(), Box::new(Idle), start()).unwrap(); e.paranoid = true; e }
fn months(e: &mut Engine, n: usize) { for _ in 0..n { e.step_month(&[]); } }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn floor<'a>(e: &'a Engine, k: &str) -> &'a Floor { &e.world.country(id(k)).market }
fn act(e: &mut Engine, who: &str, action: &str, p: Value) -> Result<Outcome, String> { e.world.country_mut(id(who)).politics.capital = 100.0; e.execute(Command::new(id(who), Source::Player, action, p)) }
fn largest(e: &Engine, k: &str) -> FirmId { let c = e.world.country(id(k)); let l = c.market.list.iter().filter(|l| l.lines() > 0.4).max_by(|a, b| a.last.total_cmp(&b.last)).unwrap(); c.firms[l.firm as usize].id }
fn sound(e: &Engine) {
    for c in &e.world.countries {
        for l in &c.market.list {
            let f = &c.firms[l.firm as usize];
            let held: f64 = f.owners.iter().map(|o| o.1).sum::<f64>();
            assert!((held + l.lines() - 1.0).abs() < 0.03, "{} {}: blocks {held}, lines {}", c.iso3, f.name, l.lines());
            assert!((f.share_price * f.shares / l.last - 1.0).abs() < 1e-6, "{} {}: price {} x {} against {}", c.iso3, f.name, f.share_price, f.shares, l.last);
            assert!(l.last > 0.0 && l.last.is_finite());
        }
    }
}

#[test]
fn register_adds_up_and_the_market_has_a_credible_size() {
    let mut e = engine();
    months(&mut e, 4);
    sound(&e);
    let open = e.world.countries.iter().filter(|c| !c.market.list.is_empty()).count();
    assert!(open > 60, "only {open} exchanges");
    for k in ["USA", "GBR", "JPN", "DEU", "IND"] {
        let c = e.world.country(id(k));
        let size = c.market.cap / c.econ.m.gdp;
        assert!((0.1..3.5).contains(&size), "{k}: {size}");
        assert!(c.market.month.traded == 0.0 && c.market.ever.traded > 0.0 && c.market.ever.dividends > 0.0, "{k}: no trade or dividends");
        assert!(c.market.trace.iter().all(|t| t[0] > 0.0));
    }
}

#[test]
fn a_large_order_moves_the_price_and_the_register() {
    let mut e = engine();
    let mut calm = engine();
    let f = largest(&e, "DEU");
    let before = e.world.firm(f).owners.iter().find(|o| o.0 == EntityRef::Country(id("DEU"))).map_or(0.0, |o| o.1);
    let gov = e.world.country(id("DEU")).econ.gov;
    e.world.country_mut(id("DEU")).econ.ledger.issue(gov, 1e6, Flow::Other);
    act(&mut e, "DEU", "market.order", json!({"firm": EntityRef::Firm(f), "side": "buy", "share": 0.1, "weeks": 4, "limit": 3.0})).unwrap();
    months(&mut e, 1);
    months(&mut calm, 1);
    let after = e.world.firm(f).owners.iter().find(|o| o.0 == EntityRef::Country(id("DEU"))).map_or(0.0, |o| o.1);
    assert!(after > before + 0.08, "{before} to {after}");
    let (a, b) = (e.world.firm(f), calm.world.firm(f));
    assert!(a.share_price * a.shares > 1.03 * b.share_price * b.shares, "the price did not move: {} against {}", a.share_price * a.shares, b.share_price * b.shares);
    sound(&e);
}

#[test]
fn an_order_with_a_limit_below_the_market_waits_and_can_be_withdrawn() {
    let mut e = engine();
    let f = largest(&e, "FRA");
    act(&mut e, "FRA", "market.order", json!({"firm": EntityRef::Firm(f), "side": "buy", "share": 0.02, "weeks": 40, "limit": 0.2})).unwrap();
    months(&mut e, 1);
    let l = floor(&e, "FRA").of(f.idx()).unwrap();
    assert_eq!(l.orders.len(), 1);
    assert_eq!(l.orders[0].done, 0.0);
    let n = l.orders[0].id;
    act(&mut e, "FRA", "market.cancel", json!({"order": n})).unwrap();
    assert!(floor(&e, "FRA").of(f.idx()).unwrap().orders.is_empty());
}

#[test]
fn a_crash_hurts_spending_and_leaves_its_causes() {
    let mut e = engine();
    let mut calm = engine();
    e.world.country_mut(id("USA")).market.sway(0.5);
    months(&mut e, 5);
    months(&mut calm, 5);
    let (a, b) = (floor(&e, "USA"), floor(&calm, "USA"));
    assert!(a.index < 0.72 * b.index, "{} against {}", a.index, b.index);
    let c = |e: &Engine| { let c = e.world.country(id("USA")); (c.econ.x.stake, c.econ.m.consumer_confidence, c.econ.m.business_confidence) };
    let (x, y) = (c(&e), c(&calm));
    assert!(x.0 < y.0 && x.1 < y.1 && x.2 < y.2, "{x:?} against {y:?}");
    assert!(!a.marks.is_empty(), "nothing explains the crash");
    assert!(e.world.events.iter().any(|v| v.key == "market.crash"));
    sound(&e);
}

#[test]
fn a_closed_exchange_does_not_trade_and_catches_up() {
    let mut e = engine();
    act(&mut e, "ITA", "market.close", json!({"months": 2})).unwrap();
    let before = floor(&e, "ITA").index;
    e.world.country_mut(id("ITA")).market.mind.news -= 0.4;
    e.step_week();
    assert_eq!(floor(&e, "ITA").index, before);
    act(&mut e, "ITA", "market.close", json!({"months": 0})).unwrap();
    months(&mut e, 3);
    assert!(floor(&e, "ITA").index < 0.92 * before);
}

#[test]
fn state_firms_are_sold_through_the_exchange() {
    let mut e = engine();
    let c = e.world.country(id("FRA"));
    let most = ni_market::corporate::entry(ni_market::rules::rules(&e.data), c.econ.m.gdp, c.market.abroad[2]);
    let best = |public: bool| c.firms.iter().filter(|f| !f.bankrupt && f.ownership == Ownership::State && f.profit_y > 0.0 && (public || 0.3 * f.share_price * f.shares < most) && (e.data.industries[f.industry.i()].sector == "public") == public).max_by(|a, b| a.profit_y.total_cmp(&b.profit_y)).map(|f| f.id).unwrap();
    let (f, service) = (best(false), best(true));
    assert!(act(&mut e, "FRA", "market.float", json!({"firm": EntityRef::Firm(service), "share": 0.3, "months": 2})).is_err());
    let had: f64 = e.world.firm(f).owners.iter().filter(|o| o.0 == EntityRef::Country(id("FRA"))).map(|o| o.1).sum();
    act(&mut e, "FRA", "market.float", json!({"firm": EntityRef::Firm(f), "share": 0.3, "months": 2})).unwrap();
    months(&mut e, 3);
    let left: f64 = e.world.firm(f).owners.iter().filter(|o| o.0 == EntityRef::Country(id("FRA"))).map(|o| o.1).sum();
    assert!((had - left - 0.3).abs() < 0.02, "{had} to {left}");
    assert!(floor(&e, "FRA").of(f.idx()).is_some());
    assert!(e.world.events.iter().any(|v| v.key == "market.floated"));
    sound(&e);
}

#[test]
fn a_golden_share_stops_takeovers_and_a_short_ban_closes_short_positions() {
    let mut e = engine();
    let f = largest(&e, "JPN");
    act(&mut e, "JPN", "market.golden_share", json!({"firm": EntityRef::Firm(f), "on": true})).unwrap();
    assert!(floor(&e, "JPN").of(f.idx()).unwrap().golden);
    act(&mut e, "JPN", "market.short_ban", json!({"months": 12})).unwrap();
    months(&mut e, 3);
    let k = Holder::Hedge.i();
    assert!(floor(&e, "JPN").list.iter().all(|l| l.own[k] > -1e-3), "short positions stay open");
}

#[test]
fn removing_zeros_leaves_the_market_unchanged() {
    let mut e = engine();
    let me = id("POL");
    let c = e.world.country(me);
    let (size, index, pe) = (c.market.cap / c.econ.m.gdp, c.market.index, c.market.trace.last().unwrap()[3]);
    ni_economy::money::redenominate(&mut e.world, me, 2, None);
    let c = e.world.country(me);
    assert!((c.market.cap / c.econ.m.gdp / size - 1.0).abs() < 1e-9);
    assert_eq!(c.market.index, index);
    months(&mut e, 2);
    let c = e.world.country(me);
    assert!((c.market.cap / c.econ.m.gdp / size - 1.0).abs() < 0.3, "{size} to {}", c.market.cap / c.econ.m.gdp);
    assert!((c.market.trace.last().unwrap()[3] / pe - 1.0).abs() < 0.35);
}

#[test]
fn the_same_seed_gives_the_same_prices() {
    let (mut a, mut b) = (engine(), engine());
    months(&mut a, 2);
    months(&mut b, 2);
    for (x, y) in a.world.countries.iter().zip(&b.world.countries) { assert_eq!(x.market.index.to_bits(), y.market.index.to_bits(), "{}", x.iso3); }
}

#[test]
fn a_world_without_a_register_gets_one() {
    let mut e = engine();
    for c in &mut e.world.countries { c.market = Floor::default(); }
    e.world.market = Market::default();
    months(&mut e, 1);
    assert!(floor(&e, "USA").list.len() > 3 && floor(&e, "USA").index > 0.0);
    sound(&e);
}

#[test]
fn a_runaway_index_is_rebased_with_its_history() {
    let mut e = engine();
    months(&mut e, 2);
    let (before, peak) = { let m = floor(&e, "POL"); (m.index, m.peak / m.index) };
    let m = &mut e.world.country_mut(id("POL")).market;
    let k = 5e9 / before;
    for v in [&mut m.index, &mut m.total, &mut m.peak] { *v *= k; }
    for t in &mut m.trace { t[0] *= k as f32; t[1] *= k as f32; }
    for v in &mut m.weeks { *v *= k as f32; }
    let last = m.trace.last().unwrap()[0] as f64 / m.index;
    e.world.market.index = 5e9;
    months(&mut e, 1);
    let m = floor(&e, "POL");
    assert!(m.index < 1e9 && e.world.market.index < 1e9);
    let n = m.trace.len();
    assert!((m.trace[n - 2][0] as f64 / m.index / last - 1.0).abs() < 0.5);
    assert!(m.peak / m.index < 3.0 * peak.max(1.0));
    sound(&e);
}

#[test]
fn a_company_whose_every_share_is_held_keeps_its_price_until_it_leaves_the_exchange() {
    let mut e = engine();
    let f = largest(&e, "USA");
    let c = e.world.country_mut(id("USA"));
    let x = &mut c.firms[f.idx()];
    let held: f64 = x.owners.iter().map(|o| o.1).sum();
    x.owners.push((EntityRef::Country(id("NOR")), 1.0 - held));
    let was = x.share_price * x.shares;
    let index = c.market.index;
    let mut calm = engine();
    for w in [&mut e, &mut calm] { while !w.step(&[]) { if w.world.country(id("USA")).market.at(f.idx()).is_none() { break; } } }
    let firm = e.world.firm(f);
    assert!((firm.share_price * firm.shares / was - 1.0).abs() < 1e-9, "nobody traded, yet {was} became {}", firm.share_price * firm.shares);
    let (now, other) = (e.world.country(id("USA")).market.index / index, calm.world.country(id("USA")).market.index / index);
    assert!((now / other - 1.0).abs() < 0.03, "the index went to {now} against {other}");
}

#[test]
fn money_from_a_sale_adds_its_own_worth_to_the_price_and_no_more() {
    let run = |marked: Option<bool>| {
        let mut e = engine();
        let f = largest(&e, "USA");
        let c = e.world.country_mut(id("USA"));
        let sum = 2.0 * c.firms[f.idx()].profit_y;
        if let Some(marked) = marked {
            c.econ.ledger.issue(c.firms[f.idx()].acc, sum, Flow::AssetSale);
            if marked { c.market.windfall(f.idx(), sum); }
        }
        months(&mut e, 6);
        let firm = e.world.firm(f);
        (firm.share_price * firm.shares, sum)
    };
    let (calm, sum) = run(None);
    let gain = |marked: bool| (run(Some(marked)).0 - calm) / sum;
    let (sale, trade) = (gain(true), gain(false));
    println!("a sale of two years of profit adds {sale:.2} of itself, the same money from trade {trade:.2}");
    assert!((0.0..1.5).contains(&sale), "{sale}");
    assert!(trade > 2.0 * sale.max(0.5), "money from trade is read as a stream: {trade} against {sale}");
}

#[test]
fn a_sale_abroad_brings_home_no_more_than_the_country_can_take_in() {
    let mut e = engine();
    let usd = |c: &Country| c.econ.m.gdp / c.econ.m.fx;
    let mut bare: Vec<&Country> = e.world.countries.iter().filter(|c| c.alive() && c.market.list.is_empty() && c.firms.iter().any(|f| !f.bankrupt)).collect();
    bare.sort_by(|a, b| usd(b).total_cmp(&usd(a)));
    let homes: Vec<FirmId> = bare[..6].iter().map(|c| c.firms.iter().filter(|f| !f.bankrupt).max_by(|a, b| a.revenue_y.total_cmp(&b.revenue_y)).unwrap().id).collect();
    for c in e.world.countries.iter_mut().filter(|c| !c.market.list.is_empty()) {
        for f in c.firms.iter_mut().filter(|f| !f.bankrupt && f.ownership == Ownership::Private) { f.ownership = Ownership::Foreign; f.owners = vec![(EntityRef::Firm(homes[f.id.idx() % homes.len()]), 1.0)]; }
    }
    let (mut worst, mut months_paid) = ((0.0, String::new()), 0);
    for _ in 0..18 {
        let was: Vec<f64> = e.world.countries.iter().map(|c| c.market.abroad[2]).collect();
        months(&mut e, 1);
        for (c, was) in e.world.countries.iter().zip(was).filter(|x| x.0.alive() && x.0.market.list.is_empty()) {
            let came = (was - c.market.abroad[2]) / c.econ.m.gdp;
            if came > 1e-6 { months_paid += 1; }
            if came > worst.0 { worst = (came, c.iso3.clone()); }
        }
    }
    println!("money came home {months_paid} times to {} states without an exchange, the most in a month: {:.4} of output in {}", homes.len(), worst.0, worst.1);
    assert!(worst.0 > 0.0 && worst.0 <= 0.016, "{worst:?}");
}

struct Gate { room: f64, most: Vec<f64> }
impl Gate {
    fn new(e: &Engine) -> Self { Gate { room: data().extra("market/rules.json").unwrap()["corporate"]["room"].as_f64().unwrap(), most: e.world.countries.iter().map(|c| (-c.market.abroad[2]).max(0.0)).collect() } }
    fn month(&mut self, e: &Engine) -> (f64, String) {
        let kept = 11.0 / 12.0;
        let mut worst = (0.0, String::new());
        for (c, most) in e.world.countries.iter().zip(&mut self.most).filter(|x| x.0.alive()) {
            *most = most.max(self.room * c.econ.m.gdp) * kept;
            let came = -c.market.abroad[2];
            assert!(came <= *most * (1.0 + 1e-6), "{} {:?}: {came} came in, {most} may, of output {}", c.iso3, e.world.date, c.econ.m.gdp);
            if came / c.econ.m.gdp > worst.0 { worst = (came / c.econ.m.gdp, c.iso3.clone()); }
        }
        worst
    }
}

#[test]
fn foreigners_buy_no_more_of_new_shares_than_the_country_can_take_in() {
    let mut e = engine();
    let mut gate = Gate::new(&e);
    let mut worst = (0.0, String::new());
    let mut floats = 0.0;
    for _ in 0..24 {
        months(&mut e, 1);
        for c in e.world.countries.iter().filter(|c| c.alive()) { floats = c.market.year.ipos.max(floats); }
        let now = gate.month(&e);
        if now.0 > worst.0 { worst = now; }
    }
    println!("up to {floats} floats in a state in a year, the most net sale of companies abroad in a year: {:.4} of output in {}", worst.0, worst.1);
    assert!(floats > 0.0 && worst.0 > 0.0 && worst.0 <= gate.room, "{worst:?} against {}", gate.room);
}

#[test]
fn new_shares_of_companies_in_need_and_sales_by_the_state_wait_for_the_same_room() {
    let mut e = engine();
    let long = e.world.date.year() - 5;
    for c in e.world.countries.iter_mut().filter(|c| c.alive() && !c.market.list.is_empty()) {
        for l in &mut c.market.list {
            l.moved = Date::new(long, 1);
            let f = &mut c.firms[l.firm as usize];
            let more = c.econ.ledger.issue(f.acc, (2.0 * l.last - f.debt).max(0.0), Flow::Loan);
            f.debt += more;
            c.econ.loans += more;
        }
        let state: Vec<usize> = c.firms.iter().filter(|f| !f.bankrupt && f.ownership == Ownership::State && c.market.at(f.id.idx()).is_none()).map(|f| f.id.idx()).collect();
        for n in state { c.market.sales.push(Sale { firm: n as u32, left: 0.6, pace: 0.6, cause: None, got: 0.0 }); }
    }
    let mut gate = Gate::new(&e);
    let (mut issues, mut sold, mut waits) = (0.0, 0, 0);
    let mut worst = (0.0, String::new());
    for _ in 0..6 {
        months(&mut e, 1);
        let now = gate.month(&e);
        if now.0 > worst.0 { worst = now; }
        issues = e.world.countries.iter().map(|c| c.market.year.issues).sum::<f64>().max(issues);
        sold = e.world.events.iter().filter(|v| v.key == "market.floated").count().max(sold);
        waits = e.world.countries.iter().map(|c| c.market.sales.len()).sum::<usize>().max(waits);
    }
    println!("{issues} issues of listed companies and {sold} finished sales by the state, {waits} sales waited, the most net sale abroad in a year {:.4} of output in {}", worst.0, worst.1);
    assert!(issues > 0.0 && sold > 0 && waits > 0 && worst.0 <= gate.room, "{worst:?} against {}", gate.room);
}

#[test]
fn a_company_goes_public_when_it_has_traded_long_enough_and_something_has_changed() {
    let mut e = Engine::new(data(), systems(), Box::new(Idle), 7, "en");
    let rule = ni_market::rules::rules(&e.data).clone();
    let least = rule.corporate.history_least;
    let date = e.world.date;
    let private: Vec<&Firm> = e.world.countries.iter().flat_map(|c| &c.firms).filter(|f| matches!(f.ownership, Ownership::Private | Ownership::Foreign)).collect();
    let young = private.iter().filter(|f| date.months_since(f.since.unwrap()) < least).count();
    let old = private.iter().filter(|f| date.months_since(f.since.unwrap()) >= 26 * 12).count();
    println!("{} unlisted companies at the start, {young} younger than {least} months, {old} of 26 years and more", private.len());
    assert!(0 < young && young * 5 < private.len() && old * 4 > private.len());
    let wish = |e: &Engine, date: Date| e.world.countries.iter().flat_map(|c| ni_market::corporate::floats(&rule, c, &e.data, date).into_iter().map(|x| (c.id, x.1, x.0))).collect::<Vec<_>>();
    let calm = wish(&e, date);
    assert!(calm.len() > 300 && calm.iter().all(|x| x.2 < 1e-9), "{} may, some already wish", calm.len());
    let (c, n, _) = calm[0];
    let seen = |e: &Engine| wish(e, date).iter().any(|x| (x.0, x.1) == (c, n));
    e.world.country_mut(c).firms[n].since = Some(date.plus(1 - least));
    assert!(!seen(&e));
    e.world.country_mut(c).firms[n].since = Some(date.plus(-least));
    assert!(seen(&e));
    for c in &mut e.world.countries { c.market.mind.news += 0.2; }
    let warm = wish(&e, date).iter().filter(|x| x.2 > 0.0).count();
    println!("{} may go public, {warm} wish it once the exchanges are a fifth dearer", calm.len());
    assert!(warm > 0 && warm < calm.len());
}

#[test]
fn companies_think_again_all_through_the_year() {
    let e = Engine::new(data(), systems(), Box::new(Idle), 7, "en");
    let rule = ni_market::rules::rules(&e.data);
    let firms: Vec<&Firm> = e.world.countries.iter().flat_map(|c| &c.firms).collect();
    let turns: Vec<usize> = (0..12).map(|m| { let at = e.world.date.plus(m); firms.iter().filter(|f| ni_market::corporate::spell(rule, f, at) != ni_market::corporate::spell(rule, f, at.plus(-1))).count() }).collect();
    println!("of {} companies think again, by month: {turns:?}", firms.len());
    assert!(turns.iter().all(|n| *n * 12 < 2 * turns.iter().sum::<usize>()) && turns.iter().all(|n| *n > 0));
}
