use ni_core::prelude::*;
use ni_nations::power;
use std::sync::Arc;

struct Lab { data: Arc<GameData>, spend: usize }

impl Lab {
    fn id(&self, k: &str) -> CountryId { self.data.find_country(k).unwrap_or_else(|| panic!("unknown state {k}")) }
    fn engine(&self, seed: u64) -> Engine { ni_server::new_engine(self.data.clone(), seed, "en") }
}
fn sales(w: &World, from: CountryId, to: CountryId) -> f64 { (0..ni_nations::barter::goods(w)).map(|g| ni_nations::barter::sale(w, to, from, g)).sum::<f64>() / 1000.0 }

fn main() {
    let v: Vec<String> = std::env::args().collect();
    let get = |i: usize, d: &str| v.get(i).cloned().unwrap_or_else(|| d.to_string());
    let data = Arc::new(GameData::load_start(&GameData::locate(), get(4, "2027").parse().expect("a year")).expect("data"));
    let lab = Lab { spend: data.policy("spend_military").i(), data };
    let (seed, years): (u64, usize) = (get(2, "1").parse().expect("a seed"), get(3, "2").parse().expect("years"));
    match get(1, "duties").as_str() {
        "asks" => {
            let mut e = lab.engine(seed);
            for _ in 0..3 { e.step_month(&[]); }
            let f = ni_nations::menace::Field::new(&e.world, &lab.data);
            for pair in get(5, "USA-IRN,ISR-IRN,USA-PRK,RUS-UKR,RUS-GEO,RUS-MDA,CHN-TWN,CHN-PHL,TUR-SYR,USA-CUB,USA-VEN").split(',') {
                let (a, b) = pair.split_once('-').expect("two states");
                let (a, b) = (lab.id(a), lab.id(b));
                for x in ni_nations::diplomacy::DEMANDS { let s = ni_nations::demands::stake(&e.world, &lab.data, &f, a, b, x, &json!({})); if !s.is_empty() { println!("{pair} {x}: {s:?}"); } }
                for z in ni_nations::demands::weigh(&e.world, &lab.data, &f, a, b) { println!("{pair} {} by {}: gain {:.3}, press {:.3}, price {:.3}, odds {:.2}, refused {:.3}, toll {:.3}, worth {:.3}", z.ask.demand, z.ask.means, z.gain, z.press, z.price, z.ask.odds, z.refused, z.toll, z.ask.worth); }
                println!("{pair} relation {:.0}, threat {:.2}, share of trade {:.3}, a war for nothing is worth {:.3}, for 0.1 {:.3}, program {:.2}, risk of war {:.2}, asks {:?}", e.world.diplomacy.score(a, b), e.world.diplomacy.threat(a, b), power::trade_share(&e.world, a, b), ni_nations::demands::war_worth(&e.world, &lab.data, &f, a, b, 0.0), ni_nations::demands::war_worth(&e.world, &lab.data, &f, a, b, 0.1), ni_nations::demands::program(&e.world, a, b), ni_nations::demands::risk(&e.world, &lab.data, &f, a, b), ni_nations::demands::asks(&e.world, &lab.data, &f, a, b).map(|x| (x.demand, x.means, x.odds, x.worth)));
            }
        }
        "wants" => {
            let mut e = lab.engine(seed);
            for _ in 0..12 * years {
                e.step_month(&[]);
                for k in get(5, "USA,RUS,CHN").split(',') {
                    let me = lab.id(k);
                    let (c, live) = (e.world.country(me), e.ctx());
                    let list = e.candidates(me);
                    let all: Vec<_> = ni_nations::pick(&e.world, &live, me, list.clone(), ni_nations::Purse { capital: c.politics.capital, covert: 50.0, most: 40 }).into_iter().map(|x| x.1.key).collect();
                    if list.iter().any(|o| o.action == "nations.demand") { println!("  {}-{:02} {k} ranks {}", e.world.date.year(), e.world.date.month(), all.iter().map(|x| x.trim_start_matches("option.")).collect::<Vec<_>>().join(", ")); }
                    for o in list.iter().filter(|o| o.action == "nations.demand") {
                        let p = e.preview(&Command::new(me, Source::Algorithm, &o.action, o.params.clone()));
                        println!("  {}-{:02} {k} may {} worth {:.3}, {}, capital {:.0}, place {:?} of {}", e.world.date.year(), e.world.date.month(), o.params, ni_nations::worth(c, o), p.map_or_else(|x| x, |p| format!("chance {:?}, costs {:.0}", p.success, p.cost.capital)), c.politics.capital, all.iter().position(|x| *x == o.key), all.len());
                    }
                }
                if e.world.date.month() != 1 { continue; }
                let f = ni_nations::menace::Field::new(&e.world, &lab.data);
                for k in get(5, "USA,RUS,CHN").split(',') {
                    let me = lab.id(k);
                    let mut list: Vec<_> = e.world.country_ids().filter(|x| *x != me && e.world.diplomacy.score(me, *x) < -20.0).flat_map(|x| ni_nations::demands::weigh(&e.world, &lab.data, &f, me, x).into_iter().map(move |z| (x, z))).collect();
                    list.sort_by(|a, b| b.1.ask.worth.total_cmp(&a.1.ask.worth));
                    for (x, z) in list.iter().take(4) { println!("{} {k}>{} {} by {}: gain {:.3}, press {:.3}, price {:.3}, odds {:.2}, refused {:.3}, toll {:.3}, worth {:.3}", e.world.date.year(), e.world.country(*x).iso3, z.ask.demand, z.ask.means, z.gain, z.press, z.price, z.ask.odds, z.refused, z.toll, z.ask.worth); }
                }
            }
        }
        x => panic!("unknown trial {x}"),
    }
}
