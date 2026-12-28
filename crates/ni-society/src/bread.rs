use ni_core::prelude::*;

#[derive(serde::Deserialize)]
pub struct Table { pub plate: Vec<String>, pub habit: f64, pub anger: f64, pub told: f64, pub pause: f64 }
pub fn table(d: &GameData) -> &'static Table { d.table(|d| serde_json::from_value(d.extra("society/bread.json").expect("missing data/society/bread.json")).expect("bad file data/society/bread.json")) }

pub fn plate(d: &GameData, c: &Country) -> f64 {
    let food: f64 = cost(d, c).0 * WEEKS_PER_YEAR;
    (food * c.population() / c.econ.m.gdp.max(1e-9)).clamp(0.0, 0.8)
}

fn cost(d: &GameData, c: &Country) -> (f64, f64) {
    let x = &c.econ.x;
    d.goods.iter().enumerate().filter(|(_, g)| table(d).plate.contains(&g.id)).fold((0.0, 0.0), |s, (g, _)| {
        let need = x.gamma.get(g).copied().unwrap_or(0.0);
        (s.0 + need * c.econ.price[g], s.1 + need * x.price0.get(g).copied().unwrap_or(0.0))
    })
}

pub fn month(c: &mut Country, d: &GameData, now: Date) -> Option<Event> {
    let t = table(d);
    let (price, start) = cost(d, c);
    if price <= 0.0 || start <= 0.0 { return None; }
    let dear = (price / start / c.econ.m.cpi.max(1e-9)).ln();
    let part = plate(d, c);
    let (id, full) = (c.id, c.full());
    let b = &mut c.society.bread;
    if !b.known { *b = Bread { known: true, habit: dear, ..Default::default() }; }
    let rise = dear - b.habit;
    b.habit += rise / t.habit;
    b.bite = part * rise.max(0.0);
    if b.bite < t.told || b.told > 0.0 && now.0 as f64 - b.told < t.pause { return None; }
    b.told = now.0 as f64;
    Some(Event::new("bread.dear", if full { 48.0 } else { 34.0 }).country(id).entity(EntityRef::Country(id)).args(args! {"country" => EntityRef::Country(id), "rise" => (100.0 * (rise.exp() - 1.0)).round(), "part" => (100.0 * part).round()}))
}
