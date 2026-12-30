use ni_conflict::{facts, fight, god};
use ni_core::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

struct Raise { iso: String, month: u32, share: f64, men: f64, places: Vec<String>, band: Band }
fn raise(s: &str) -> Raise {
    let v: Vec<&str> = s.split(':').collect();
    let num = |i: usize| v[i].parse::<f64>().expect("iso:month:share:men");
    Raise { iso: v[0].into(), month: num(1) as u32, share: num(2), men: num(3), places: v.get(4).map_or(vec![], |x| x.split('+').map(String::from).collect()), band: if v.get(5) == Some(&"separatist") { Band::Separatist } else { Band::Insurgency } }
}
fn row(w: &World, f: &[facts::Facts], m: &Movement, dead: [f64; 3]) -> String {
    let c = w.country(m.home);
    let x = &f[m.against().i()];
    let s = w.conflict.stances.get(&m.against()).copied().unwrap_or_default();
    let core = m.base(c.capital).map_or(0.0, |b| b.hold);
    let people = m.bases.iter().map(|b| w.region(b.region).pop.total()).sum::<f64>().max(1e-9);
    let guests: f64 = m.backing.iter().filter(|b| b.state).map(|b| b.troops).sum();
    format!("{}\t{}\t{}\t{}\t{}\t{:.0}\t{:.4}\t{:.4}\t{:.3}\t{:.0}\t{:.3}\t{:.3}\t{:.0}\t{:.0}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{:.2}\t{:.2}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.3}\t{:.3}", m.id, c.iso3, m.band.id(), m.phase.id(), u8::from(m.seeded), m.fighters, m.held, core, m.odds, x.men, x.quality, x.will, s.men, guests, dead[0], dead[1], dead[2], c.regions.len(), m.bases.len(), m.arms, m.unity, m.tilt, m.room, m.lean, m.bases.iter().map(|b| fight::backing(w.region(b.region), &b.support) * w.region(b.region).pop.total()).sum::<f64>() / people, m.funded, people / c.population())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years, start): (u64, u32, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"), args[3].parse().expect("start"));
    let plan: Vec<Raise> = args.iter().skip(4).filter(|x| x.contains(':')).map(|x| raise(x)).collect();
    let monthly = args.iter().any(|x| x == "monthly");
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let stay = data.extra("conflict/displacement.json").and_then(|v| v["stay"].as_f64()).expect("stay");
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let mut was: BTreeMap<u32, [f64; 3]> = e.world.conflict.movements.iter().map(|m| (m.id, m.dead)).collect();
    let mut raised: Vec<u32> = vec![];
    let mut fought: Vec<f64> = e.world.wars.iter().map(|x| x.losses.iter().sum::<f64>() + x.civilian).collect();
    let mut moved: BTreeMap<CountryId, [f64; 2]> = BTreeMap::new();
    println!("H\tstart\t{start}\tseed\t{seed}");
    for n in 0..years * 12 {
        let year = e.world.date.year();
        for p in plan.iter().filter(|p| p.month == n) {
            let c = data.find_country(&p.iso).expect("state");
            let cause = e.world.cause(None, "cause.history", args! {}, false);
            let ctx = Ctx { data: &data, seed: e.world.seed, tick: e.tick(), systems: &[] };
            let places: Vec<RegionId> = p.places.iter().map(|x| data.find_region(x).expect("region")).collect();
            raised.push(if places.is_empty() { god::civil_war(&mut e.world, &ctx, c, p.share, Some(p.men), cause) } else { god::plant(&mut e.world, &ctx, p.band, &places, p.men, p.share, cause) }.expect("a war"));
        }
        let before: Vec<f64> = e.world.countries.iter().map(|c| c.society.refuge.displaced).collect();
        e.step_month(&[]);
        let w = &e.world;
        for (c, b) in w.countries.iter().zip(before) { let v = moved.entry(c.id).or_default(); v[0] += (c.society.refuge.displaced - b * (1.0 - stay)).max(0.0); }
        if monthly {
            let f = facts::learn(w, &data, &facts::neighbours(w));
            for m in w.conflict.movements.iter().filter(|m| raised.contains(&m.id) && (m.alive() || m.ended == Some(w.date.plus(-1)))) {
                let c = w.country(m.home);
                let p = c.population();
                let r = w.region(m.bases[0].region);
                for b in &m.bases { println!("B\t{n}\t{}-{:02}\t{}\t{:.3}\t{:.3}", w.date.year(), w.date.month(), data.regions[b.region.i()].id, b.hold, w.region(b.region).damage); }
                println!("T\t{n}\t{}-{:02}\t{}\tlast12\t{:.0}\tdisplaced\t{:.3}%\tabroad\t{:.3}%\tdamage\t{:.3}\tlegitimacy\t{:.2}\tstability\t{:.2}\tunrest\t{:.2}\tstarved\t{:.4}%\tend\t{:?}", w.date.year(), w.date.month(), row(w, &f, m, m.dead), m.toll(), c.society.refuge.displaced / p * 100.0, c.society.refuge.abroad() / p * 100.0, r.damage, c.politics.legitimacy, c.politics.stability, r.unrest, c.society.ills.body.starved / p * 100.0, m.end);
            }
        }
        if w.date.month() != 1 { continue; }
        let f = facts::learn(w, &data, &facts::neighbours(w));
        for m in w.conflict.movements.iter().filter(|m| m.band.rebel()) {
            let old = was.insert(m.id, m.dead).unwrap_or_default();
            let dead: [f64; 3] = std::array::from_fn(|k| m.dead[k] - old[k]);
            if m.alive() || dead.iter().sum::<f64>() > 0.0 { println!("M\t{year}\t{}", row(w, &f, m, dead)); }
        }
        for c in w.countries.iter().filter(|c| c.alive()) {
            let r = &c.society.refuge;
            println!("C\t{year}\t{}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{:.2}", c.iso3, c.population(), r.displaced, r.abroad(), moved.get(&c.id).map_or(0.0, |v| v[0]), r.left_y);
        }
        moved.clear();
        for (i, x) in w.wars.iter().enumerate() {
            let now = x.losses.iter().sum::<f64>() + x.civilian;
            if i >= fought.len() { fought.push(0.0); }
            if now > fought[i] { println!("W\t{year}\t{i}\t{}\t{}\t{:.0}", w.country(x.attackers[0]).iso3, w.country(x.defenders[0]).iso3, now - fought[i]); }
            fought[i] = now;
        }
    }
    let w = &e.world;
    for m in w.conflict.movements.iter().filter(|m| m.band.rebel() && m.opened.is_some()) {
        let day = |d: Option<Date>| d.map_or("-".into(), |d| format!("{:.2}", f64::from(d.year()) + f64::from(d.month() - 1) / 12.0));
        println!("E\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.0}\t{:.0}", m.id, w.country(m.home).iso3, m.band.id(), u8::from(m.seeded), day(m.opened), day(m.ended), m.end.map_or("-", |x| x.id()), m.peak, m.killed());
    }
}
