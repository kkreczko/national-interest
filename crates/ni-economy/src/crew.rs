const HIRE: f64 = 0.03;
const STRETCH: f64 = 1.12;

pub fn stand(room: f64, may: f64, fed: f64, usual: f64) -> f64 { room * (may * fed.clamp(0.0, 1.0) * usual) }

pub fn need(made: f64, stand: f64, crew: f64, tfp: f64) -> f64 { made.max(stand) * crew / tfp.max(1e-6) }

pub fn turn(workers: f64, need: f64, hire: f64, leave: f64) -> f64 {
    if need > workers { workers + (need - workers).min(workers * HIRE + need * HIRE) * hire } else { workers - (workers - need) * leave }
}

pub fn able(workers: f64, most: f64, stand: f64, crew: f64, tfp: f64) -> f64 {
    let hands = workers * tfp / crew.max(1e-12);
    let manned = if stand > 0.0 { most * (hands / stand).min(1.0) } else { 0.0 };
    (hands * STRETCH).max(manned)
}
