use ni_core::model::forces::{Grip, Occupation};
use ni_core::prelude::*;
use ni_economy::{havoc, ruin, stat::Stat, Economy};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn fresh() -> Engine { Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "pl") }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| fresh().save().unwrap()) }
fn load(v: &[u8]) -> Engine { Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), v).unwrap() }
fn calm() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| { let mut e = load(start()); for _ in 0..4 { e.step_month(&[]); } e.save().unwrap() }) }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn node(e: &Engine, s: &str) -> u16 { e.world.network.regions + data().network.basins.iter().position(|b| b.id == s).unwrap() as u16 }
fn gate(e: &Engine, a: &str, b: &str) -> usize { let (a, b) = (node(e, a), node(e, b)); e.world.network.edges.iter().position(|x| x.mode == Mode::Sea && ((x.a, x.b) == (a, b) || (x.a, x.b) == (b, a))).unwrap() }
fn price(e: &Engine, k: &str, g: &str) -> f64 { let x = &e.world.country(id(k)).econ; let g = data().good(g).i(); x.price[g] / x.x.price0[g] / x.m.cpi }

fn closed() -> [f64; 5] {
    static S: OnceLock<[f64; 5]> = OnceLock::new();
    *S.get_or_init(|| {
        let mut e = load(start());
        let i = gate(&e, "gulf", "arabian");
        e.world.network.edges[i].damage = 0.96;
        for _ in 0..4 { e.step_month(&[]); }
        let a = load(calm());
        assert!(e.world.traffic(i as u32).ships < 0.2 * a.world.traffic(i as u32).ships);
        let rise = ["JPN", "DEU", "USA", "SAU", "KWT"].map(|k| price(&e, k, "crude_oil") / price(&a, k, "crude_oil") - 1.0);
        println!("oil after four months, JPN DEU USA SAU KWT: {rise:.2?}");
        rise
    })
}

#[test]
fn a_closed_strait_makes_oil_dear_for_all_who_buy_it() {
    let [jpn, deu, usa, _, kwt] = closed();
    assert!(jpn > 0.03 && deu > 0.03 && usa > 0.03);
    assert!(kwt < 0.0);
}

#[test]
#[ignore = "prices do not yet anticipate the end of stocks, see docs/PLAN.md"]
fn a_closed_strait_moves_oil_as_in_2026() { let [jpn, deu, _, _, _] = closed(); assert!(jpn > 0.35 && deu > 0.35); }

#[test]
fn dangerous_waters_raise_the_premium_and_send_ships_the_long_way() {
    let mut e = load(start());
    let (sea, cape) = (node(&e, "redsea"), gate(&e, "satl", "swindian") as u32);
    for _ in 0..4 {
        let since = e.world.date;
        e.world.endanger(Danger { hits: 11.0, loss: 0.05, days: 30.0, ..Danger::new(LaneSpot::Node(sea), Peril::Raid, None, since) });
        e.step_month(&[]);
    }
    let a = load(calm());
    let (t, usual) = (e.world.waters(sea), a.world.waters(sea));
    println!("ships {:.0} against {:.0}, premium {:.4}, round the Cape {:.0} against {:.0}", t.ships, usual.ships, t.premium, e.world.traffic(cape).ships, a.world.traffic(cape).ships);
    assert!(t.premium > 0.001 && t.ships < 0.9 * usual.ships);
    assert!(e.world.traffic(cape).ships > 1.05 * a.world.traffic(cape).ships);
    for _ in 0..2 { e.step_month(&[]); }
    assert!(e.world.lanes.dangers.is_empty());
}

#[test]
fn a_controlled_good_stops_only_what_is_made_of_it() {
    let d = data();
    let run = |bans: &[(&str, &str)]| {
        let mut e = load(start());
        let since = e.world.date;
        let cause = e.world.cause(None, "cause.test", Default::default(), false);
        for (on, good) in bans {
            for c in e.world.countries.iter_mut().filter(|c| c.id != id(on)) { c.measures.push(Measure { op: LawOp::Embargo { country: (*on).into(), good: Some((*good).into()), on: true }, since, until: None, cause }); }
        }
        for _ in 0..12 { e.step_month(&[]); }
        e
    };
    let (a, b) = (run(&[]), run(&[("KOR", "chip_equipment"), ("MEX", "semiconductors")]));
    let bought = |e: &Engine, c: &str, g: &str| e.world.country(id(c)).econ.x.import_qty[d.good(g).i()];
    let made = |e: &Engine, c: &str, i: &str| e.world.country(id(c)).econ.x.output[d.industry(i).i()];
    let now = |f: &dyn Fn(&Engine) -> f64| f(&b) / f(&a).max(1e-9);
    let (fabs, sets, cars) = (now(&|e| made(e, "KOR", "chip_ind")), now(&|e| made(e, "MEX", "electronics_ind")), now(&|e| made(e, "KOR", "car_ind")));
    let bread = now(&|e| made(e, "MEX", "food_processing"));
    println!("Korea: equipment bought {:.2}, chips made {fabs:.2}, cars made {cars:.2}; Mexico: chips bought {:.2}, electronics made {sets:.2}, food made {bread:.2}, steel bought {:.2}", now(&|e| bought(e, "KOR", "chip_equipment")), now(&|e| bought(e, "MEX", "semiconductors")), now(&|e| bought(e, "MEX", "steel")));
    assert!(now(&|e| bought(e, "KOR", "chip_equipment")) < 0.02 && now(&|e| bought(e, "MEX", "semiconductors")) < 0.02);
    assert!(fabs < 0.95 && sets < 0.6);
    assert!(cars > 0.9 && bread > 0.9 && now(&|e| bought(e, "MEX", "steel")) > 0.8);
}

#[test]
fn a_cut_line_is_mended_for_money() {
    let mut e = load(start());
    let n = e.world.network.regions;
    let i = e.world.network.edges.iter().position(|x| x.mode == Mode::PipelineGas && x.a < n && x.b < n && x.capacity > 50.0 && x.damage == 0.0).unwrap() as u32;
    e.world.strike(Strike { edge: i, hit: 0.8, kind: Peril::Sabotage, by: None, cause: None });
    e.step_month(&[]);
    let after = e.world.network.edges[i as usize].damage;
    let paid = e.world.lanes.mended;
    for _ in 0..8 { e.step_month(&[]); }
    println!("damage 0.80 > {after:.2} > {:.2}, paid {paid:.1} m USD in the first month", e.world.network.edges[i as usize].damage);
    assert!(after < 0.8 && paid > 0.0);
    assert!(e.world.network.edges[i as usize].damage < 0.05 && !e.world.lanes.wounds.iter().any(|x| x.edge == i));
    for c in &e.world.countries { c.econ.ledger.check().unwrap(); }
}

#[test]
fn a_cut_line_to_a_neighbour_leaves_the_light_on_at_home_and_a_cut_line_inside_does_not() {
    let light = |k: &str, own: bool, cut: f64| {
        let mut e = load(calm());
        let mine: Vec<u16> = e.world.country(id(k)).regions.iter().map(|r| r.id.0).collect();
        let mut hit = 0;
        for x in e.world.network.edges.iter_mut().filter(|x| x.mode == Mode::Power) {
            let (a, b) = (mine.contains(&x.a), mine.contains(&x.b));
            if if own { a && b } else { a != b } { hit += 1; x.damage = cut; }
        }
        for _ in 0..2 { e.step_month(&[]); }
        let g = data().good("electricity").i();
        (hit, e.world.country(id(k)).econ.x.fill[g])
    };
    for k in ["KEN", "UGA"] {
        let ((n, dark), (_, usual)) = (light(k, false, 0.9), light(k, false, 0.0));
        println!("{k}: {n} lines abroad cut, share of the wanted power delivered {dark:.3} against {usual:.3}");
        assert!(n > 0 && dark > usual - 0.03);
    }
    let ((n, dark), (_, usual)) = (light("POL", true, 0.9), light("POL", true, 0.0));
    println!("POL: {n} lines at home cut, share of the wanted power delivered {dark:.3} against {usual:.3}");
    assert!(n > 0 && dark < usual - 0.05);
}

#[test]
fn a_wrecked_plant_comes_back_slowly_and_a_seized_one_needs_its_suppliers() {
    let d = data();
    let st = Stat::new(&d);
    let mut e = load(start());
    let chips = d.industry("advanced_chip_ind").i();
    let me = id("TWN");
    let k = e.world.country(me).econ.plants.iter().filter(|p| p.industry.i() == chips).max_by(|a, b| a.capacity.total_cmp(&b.capacity)).unwrap().region as usize;
    let r = e.world.country(me).regions[k].id;
    let size = |e: &Engine| e.world.country(me).econ.plants.iter().filter(|p| p.industry.i() == chips && p.region as usize == k).map(|p| p.capacity).sum::<f64>();
    let was = size(&e);
    let o = Occupation { region: r, by: id("CHN"), rule: Grip::Firm, since: e.world.date.plus(-12), ..Default::default() };
    let t = havoc::taken(&st, &d, &e.world, &o, chips);
    let farm = havoc::taken(&st, &d, &e.world, &o, d.industry("grain_farming").i());
    println!("a seized chip plant: inputs {:.2}, staff {:.2}, short of {:?}; a farm: staff {:.2}", t.inputs, t.staff, t.scarce.map(|g| &d.goods[g].id), farm.staff);
    assert!(t.staff < farm.staff && t.inputs < 1.0);
    let v = ruin::weigh(&st, &d, &e.world, &[r], &[chips], 0.9);
    assert!(v.world > 0.1 && v.cost > 1000.0 && v.months > 36.0);
    ruin::wreck(&mut e.world, &[r], &[chips], 0.9);
    assert!((size(&e) / was - 0.1).abs() < 0.02);
    for _ in 0..12 { e.step_month(&[]); }
    let year = size(&e) / was;
    println!("after a year {year:.2} of the old capacity, world share {:.2}, cost {:.0} m USD, {:.0} months", v.world, v.cost, v.months);
    assert!(year < 0.5);
}
