use ni_core::prelude::*;
use ni_military::{book::book, front};
use std::sync::Arc;

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).filter_map(|x| x.parse().ok()).collect();
    let (months, seeds) = (a.first().copied().unwrap_or(12), if a.len() > 1 { a[1..].to_vec() } else { vec![4, 5, 6] });
    let root = std::env::var("NI_DATA").unwrap_or_else(|_| "data".into());
    let d = Arc::new(GameData::load_start(std::path::Path::new(&root), 2027).unwrap());
    let ua = d.find_country("UKR").unwrap();
    for seed in seeds {
        let mut e = ni_server::new_engine(d.clone(), seed, "en");
        let harm = &book(&d).field.harm;
        let people = e.world.country(ua).population() * 1000.0;
        let (mut all, mut whole, mut bare, mut aim, mut stood) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let of = |w: &World| (w.wars[0].civilian, w.warfare.campaigns.iter().filter(|q| q.foe == ua).map(|q| (q.id, q.civilian)).collect::<std::collections::BTreeMap<u32, f64>>());
        let (first, mut old, mut struck) = (of(&e.world).0, of(&e.world).1, 0.0);
        let mut fought = std::collections::BTreeMap::<u32, f64>::new();
        for _ in 0..months {
            e.step_month(&[]);
            let w = &e.world;
            for s in w.warfare.sectors.iter().filter(|s| s.war == 0 && !front::beach(w, s)) {
                for side in 0..2 {
                    let r = front::stand(w, s, 1 - side);
                    if w.region_loc[r.i()].0 != ua { continue; }
                    let x = w.region(r);
                    let fall = s.fired[side] * x.pop.total() / x.area * harm.kill / 1000.0;
                    all += fall;
                    whole += fall * (1.0 - x.damage);
                }
            }
            for q in w.warfare.battles.iter().filter(|q| q.war == 0 && w.region_loc[q.region.i()].0 == ua) {
                let fell = q.civilian - fought.insert(q.id, q.civilian).unwrap_or(0.0);
                all += fell;
                whole += fell * (1.0 - w.region(q.region).damage);
            }
            let now = of(w).1;
            let dead: f64 = now.iter().map(|(id, n)| n - old.get(id).copied().unwrap_or(0.0)).sum();
            struck += dead;
            bare += dead / (1.0 - 0.7 * w.country(ua).forces.shelter);
            let mut v: Vec<(f64, f64)> = w.country(ua).regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| (r.pop.total(), r.damage)).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            aim += v.iter().take(6).map(|x| x.0).sum::<f64>();
            stood += v.iter().take(6).map(|x| x.0 * (1.0 - x.1)).sum::<f64>();
            old = now;
        }
        let years = months as f64 / 12.0;
        let line = (e.world.wars[0].civilian - first - struck) / years;
        println!("seed {seed}: people {people:.0}, killed a year by fire along the line {line:.0}, by strikes {:.0} ({:.0} without shelters), still whole where rounds fall {:.3}, where strikes fall {:.3}", struck / years, bare / years, whole / all, stood / aim);
        println!("  kill {:.3} and strike {:.3} in data", harm.kill, harm.strike);
    }
}
