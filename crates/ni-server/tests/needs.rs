use ni_core::prelude::*;
use ni_economy::needs;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn engine() -> Engine { let mut e = ni_server::new_engine(data(), 202, "en"); e.step_month(&[]); e }
fn name(c: CountryId) -> String { data().countries[c.i()].iso3.clone() }

#[test]
fn a_supplier_nobody_can_replace_is_told_from_a_large_one() {
    let e = engine();
    let (d, w) = (data(), &e.world);
    let mut all: Vec<(f64, CountryId, Need)> = w.trade.needs.iter().enumerate().flat_map(|(c, v)| v.iter().map(move |n| (n.loss as f64, CountryId(c as u16), n.clone()))).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (loss, c, n) in all.iter().take(45) { println!("{} on {} for {}: share {:.2}, not replaced {:.2}, stock {:.1} weeks, loss {:.4}, bare {:.4}, next {:?}", name(*c), name(n.from), d.goods[n.good.i()].id, n.share, n.gap, n.weeks, loss, n.bare, n.next.map(|x| (name(x.0), x.1))); }
    for g in ["crude_oil", "natural_gas", "electricity", "motor_fuels", "coal"] {
        let g = d.good(g);
        let mut v: Vec<f64> = all.iter().filter(|x| x.2.good == g).map(|x| x.0).collect();
        v.sort_by(f64::total_cmp);
        println!("{}: {} pairs, median loss {:.5}, ninth tenth {:.5}, with a gap {}", d.goods[g.i()].id, v.len(), v[v.len() / 2], v[v.len() * 9 / 10], all.iter().filter(|x| x.2.good == g && x.2.gap > 0.01).count());
    }
    for (a, b) in [("DEU", "NOR"), ("HUN", "RUS"), ("SVK", "RUS"), ("BLR", "RUS"), ("ARM", "RUS"), ("MDA", "ROU"), ("TUR", "RUS"), ("POL", "USA"), ("JPN", "AUS"), ("IRL", "GBR"), ("MEX", "USA"), ("CHN", "RUS"), ("BGR", "TUR"), ("LTU", "USA"), ("KGZ", "RUS")] { println!("{a} on {b}: {:.4}", needs::loss(w, id(a), id(b))); }
    for (a, b) in [("BLR", "RUS"), ("ARM", "RUS"), ("HUN", "RUS"), ("TUR", "RUS"), ("SRB", "RUS"), ("MDA", "ROU"), ("DEU", "NOR")] { for n in needs::of(w, id(a), id(b)) { println!("  {a} on {b}, {}: share {:.2} gap {:.2} bare {:.3} next {:?}", d.goods[n.good.i()].id, n.share, n.gap, n.bare, n.next.map(|x| (name(x.0), x.1))); } }
    assert!(w.trade.needs.iter().flatten().all(|n| n.loss.is_finite() && n.gap <= n.share + 1e-6 && n.loss <= 1.0 && n.bare >= 0.0));
}

#[test]
fn a_dependent_state_breaks_later_and_bows_sooner() {
    let mut e = engine();
    let d = data();
    let pick = |w: &World| w.trade.needs.iter().enumerate().flat_map(|(c, v)| v.iter().filter(|n| n.gap > 0.0).map(move |n| (n.loss, CountryId(c as u16), n.from))).filter(|x| ["crude_oil", "natural_gas"].iter().any(|g| needs::of(w, x.1, x.2).any(|n| n.good == d.good(g)))).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    let (loss, buyer, seller) = pick(&e.world);
    let near = ni_nations::menace::Field::new(&e.world, &d);
    let see = |w: &World| {
        let bite = ni_nations::embargo::bites(w, &d, seller, buyer).into_iter().find(|b| b.scope == "energy").unwrap();
        [ni_nations::harm(w, &d, &near.near, seller, buyer, "sanctions"), bite.harm, -ni_nations::demands::act_worth(w, &d, &near, buyer, seller, "break_relations", 0.0, 0.0)]
    };
    let with = see(&e.world);
    e.world.trade.needs.iter_mut().for_each(Vec::clear);
    let bare = see(&e.world);
    println!("{} on {}, loss {loss:.3}: harm of their sanctions {:.3} against {:.3}, of energy alone {:.3} against {:.3}, our price of a break {:.3} against {:.3}", name(buyer), name(seller), with[0], bare[0], with[1], bare[1], with[2], bare[2]);
    assert!(with[0] >= bare[0] && with[1] > bare[1] && with[2] > bare[2]);
}

#[test]
fn a_state_that_distrusts_its_supplier_stores_builds_and_looks_for_another() {
    let mut e = engine();
    let d = data();
    let gas = d.good("natural_gas");
    let count = |e: &Engine, me: CountryId| { let ctx = e.ctx(); let v = ctx.systems.iter().flat_map(|s| s.candidates(&e.world, &ctx, me)).collect::<Vec<_>>(); ["option.reserve", "option.build_lng", "option.second_supplier"].map(|k| v.iter().filter(|c| c.key == k).map(|c| c.value.iter().map(|x| x.1).sum::<f64>()).fold(0.0, f64::max)) };
    let list: Vec<(CountryId, CountryId)> = e.world.trade.needs.iter().enumerate().flat_map(|(c, v)| v.iter().filter(|n| n.good == gas && n.gap > 0.12).map(move |n| (CountryId(c as u16), n.from))).collect();
    let mut moved = [0; 3];
    for (me, from) in &list {
        for s in [40.0, -60.0] { let r = e.world.diplomacy.rel_mut(*me, *from); (r.score, r.base) = (s, s); let v = count(&e, *me); println!("{} on {} at {s}: reserve {:.2}, gas port {:.2}, second supplier {:.2}", name(*me), name(*from), v[0], v[1], v[2]); for k in 0..3 { if s < 0.0 { moved[k] += usize::from(v[k] > 0.0); } else { moved[k] -= usize::from(v[k] > 0.0).min(moved[k]); } } }
    }
    println!("of {} pairs more reach for: {moved:?}", list.len());
    assert!(2 * moved[0] > list.len() && moved[1] > 0, "{moved:?}");
}

#[test]
#[ignore]
fn what_a_cut_costs_in_play() {
    let d = data();
    let e = engine();
    let mut list: Vec<(f32, CountryId, CountryId)> = e.world.trade.needs.iter().enumerate().flat_map(|(c, v)| v.iter().filter(|n| n.gap > 0.03).map(move |n| (n.gap, CountryId(c as u16), n.from))).collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut seen = std::collections::BTreeSet::new();
    list.retain(|x| seen.insert(x.1) && !e.world.countries[x.1.i()].in_bloc("EU"));
    list.truncate(24);
    let play = |cut: bool| {
        let mut e = engine();
        if cut { for (_, me, from) in &list { let on = name(*from); let ops: Vec<LawOp> = ["crude_oil", "natural_gas", "motor_fuels", "aviation_fuel", "electricity", "coal"].iter().map(|g| LawOp::Embargo { country: on.clone(), good: Some(g.to_string()), on: true }).collect(); let cause = e.world.cause(Some(*me), "cause.sanctions_lifted", args! {"from" => EntityRef::Country(*me), "to" => EntityRef::Country(*from)}, false); ni_core::laws::enact(&mut e.world, &d, *me, &ops, cause); } }
        let mut sum = vec![0.0; list.len()];
        for _ in 0..12 { e.step_month(&[]); for (s, x) in sum.iter_mut().zip(&list) { *s += e.world.country(x.1).econ.m.gdp_real; } }
        sum
    };
    let st = ni_economy::stat::Stat::new(&d);
    let (base, cut) = (play(false), play(true));
    let (mut xy, mut xx) = (0.0, 0.0);
    for (k, (_, me, from)) in list.iter().enumerate() {
        let (c, lost) = (e.world.country(*me), 1.0 - cut[k] / base[k]);
        let straight: f64 = needs::of(&e.world, *me, *from).map(|n| needs::harm(&st, c, n.good.i(), (n.gap as f64 - n.weeks as f64 / 52.0).max(0.0))).sum();
        (xy, xx) = (xy + straight * lost, xx + straight * straight);
        let v: Vec<String> = needs::of(&e.world, *me, *from).filter(|n| n.gap > 0.005 || n.loss > 0.001).map(|n| { let (c, g) = (e.world.country(*me), n.good.i()); let year = (n.gap as f64 - n.weeks as f64 / 52.0).max(0.0); let straight = needs::harm(&st, c, g, year); format!("{} share {:.2} gap {:.2} weeks {:.0} loss {:.3} straight {:.4}", d.goods[g].id, n.share, n.gap, n.weeks, n.loss, straight) }).collect();
        println!("{} cut from {}: output over a year {:+.4}; {}", name(*me), name(*from), cut[k] / base[k] - 1.0, v.join(", "));
    }
    let felt = xy / xx;
    println!("part of the straight loss that is felt: {felt:.3}");
    assert!((felt / needs::rules(&d).felt - 1.0).abs() < 0.5);
}
