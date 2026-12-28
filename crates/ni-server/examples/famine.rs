#![recursion_limit = "1024"]
use ni_core::prelude::*;
use std::sync::Arc;

const FOOD: [(&str, f64); 8] = [("cereals", 3.3), ("rice", 3.6), ("processed_food", 2.8), ("meat_dairy", 1.3), ("livestock", 1.5), ("fish", 0.9), ("fruit_veg", 0.5), ("sugar_crops", 0.4)];
const FARMS: [&str; 4] = ["grain_farming", "rice_farming", "horticulture", "livestock_farming"];

fn show(w: &World, d: &GameData, c: CountryId) -> Value {
    let o = w.country(c);
    let (x, m, b) = (&o.econ.x, &o.econ.m, &o.society.ills.body);
    let people = o.population().max(1e-9);
    let eaten = |v: &dyn Fn(usize) -> f64| FOOD.iter().map(|(k, q)| { let g = d.find_good(k).unwrap().i(); v(g) * d.goods[g].tonnes * q }).sum::<f64>() / people;
    let farms: Vec<IndustryId> = FARMS.iter().filter_map(|k| d.find_industry(k)).collect();
    let on = |i: IndustryId| farms.contains(&i);
    let sum = |f: &dyn Fn(&Plant) -> f64| o.econ.plants.iter().filter(|p| on(p.industry)).map(f).sum::<f64>();
    let mean = |f: &dyn Fn(&Region) -> f64| o.regions.iter().map(|r| f(r) * r.pop.total()).sum::<f64>() / people;
    let fed = |k: usize| { let v: Vec<(f64, f64)> = o.regions.iter().filter(|r| r.econ.fed0[k] > 1e-12).map(|r| (r.econ.fed[k] / r.econ.fed0[k] * r.groups[k].size, r.groups[k].size)).collect(); v.iter().map(|x| x.0).sum::<f64>() / v.iter().map(|x| x.1).sum::<f64>().max(1e-9) };
    let i = |k: &str| d.find_industry(k).unwrap().i();
    let cut: Vec<f64> = w.network.edges.iter().filter(|e| o.regions.iter().any(|r| r.id.0 == e.a || r.id.0 == e.b)).map(|e| e.damage).collect();
    let roads = cut.iter().sum::<f64>() / cut.len().max(1) as f64;
    json!({"pop": people, "starved_y": b.starved, "eaten": b.eaten, "kcal0": b.fact("kcal"), "lacking": b.lacking, "relief": b.relief, "life": b.life,
        "fed": (0..10).map(fed).collect::<Vec<_>>(), "size": (0..10).map(|k| o.regions.iter().map(|r| r.groups[k].size).sum::<f64>()).collect::<Vec<_>>(),
        "made": eaten(&|g| (o.econ.supply[g] - o.econ.imports[g]).max(0.0)), "bought": eaten(&|g| x.import_qty.get(g).copied().unwrap_or(0.0)), "sold": eaten(&|g| x.ex_out.get(g).copied().unwrap_or(0.0)), "store": eaten(&|g| o.regions.iter().map(|r| r.econ.stock[g]).sum()),
        "price": d.find_good("cereals").map(|g| x.pd[g.i()] / x.price0[g.i()].max(1e-12) / m.cpi.max(1e-9)), "cpi": m.cpi, "fx": m.fx, "unemployment": m.unemployment, "wage": m.wage / m.cpi.max(1e-9), "real": m.gdp_real,
        "farm_capacity": sum(&|p| p.capacity), "farm_hands": sum(&|p| p.workers), "farm_use": sum(&|p| p.capacity * p.utilization) / sum(&|p| p.capacity).max(1e-9), "infeed": x.infeed[i("grain_farming")], "food_infeed": x.infeed[i("food_processing")],
        "damage": mean(&|r| r.damage), "transport": mean(&|r| r.econ.transport), "eff": mean(&|r| r.econ.eff), "taken": mean(&|r| f64::from(r.occupied_by.is_some())), "gains": mean(&|r| w.warfare.gains.get(&r.id).map_or(0.0, |g| g.share)),
        "roads": roads,
        "plan": o.regions.iter().map(|r| r.econ.plan.iter().sum::<f64>()).sum::<f64>() / m.cpi.max(1e-9), "personnel": o.military.personnel, "labor": x.labor_force, "imports": m.imports / m.fx, "exports": m.exports / m.fx, "reserves": m.reserves,
        "sick": x.sick, "own": mean(&|r| if r.econ.fed0[1] > 1e-12 { r.econ.own.fed / r.econ.fed0[1] } else { 0.0 }), "own_farm": o.regions.iter().map(|r| r.econ.own.people[0]).sum::<f64>(), "own_trade": o.regions.iter().map(|r| r.econ.own.people[1]).sum::<f64>(), "abroad": o.society.refuge.abroad(), "displaced": o.society.refuge.displaced, "deaths": o.regions.iter().map(|r| r.pop.deaths_y).sum::<f64>(), "infect": b.dead.get(4), "wars": w.wars.iter().filter(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c))).count()})
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, months, start): (u64, u32, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("months"), args[3].parse().expect("start year"));
    let (a, b) = args[4].split_once('>').expect("attacker>defender");
    let spare: Vec<&str> = args[5].split(',').collect();
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let (a, b) = (data.find_country(a).expect("attacker"), data.find_country(b).expect("defender"));
    let has = |k: &str| spare.contains(&k);
    for n in 0..months {
        if n == 12 && !has("peace") {
            let cause = e.world.cause(None, "cause.history", args! {}, false);
            ni_nations::war::declare(&mut e.world, &Ctx { data: &data, seed, tick: 0, systems: &[] }, a, b, "regions", vec![], cause);
        }
        for x in e.world.wars.iter_mut().filter(|x| x.until.is_none() && x.attackers.contains(&a) && x.defenders.contains(&b)) { x.exhaustion = [0.0; 2]; x.score = 0.0; }
        for c in [a, b] {
            let list: Vec<RegionId> = e.world.country(c).regions.iter().map(|r| r.id).collect();
            for r in &list { let x = e.world.region_mut(*r); if has("whole") { x.damage = 0.0; } if has("free") { x.occupied_by = None; } }
            if has("roads") { for k in &mut e.world.network.edges { if list.iter().any(|r| r.0 == k.a || r.0 == k.b) { k.damage = 0.0; } } }
        }
        e.step_month(&[]);
        if n % 3 == 2 { println!("{}", json!({"month": n + 1, "a": show(&e.world, &data, a), "b": show(&e.world, &data, b)})); }
    }
}
