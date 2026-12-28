use ni_core::prelude::*;
use ni_nations::power;
use std::sync::Arc;

struct Lab { data: Arc<GameData>, spend: usize }

impl Lab {
    fn id(&self, k: &str) -> CountryId { self.data.find_country(k).unwrap_or_else(|| panic!("unknown state {k}")) }
    fn engine(&self, seed: u64) -> Engine { ni_server::new_engine(self.data.clone(), seed, "en") }
}
fn sales(w: &World, from: CountryId, to: CountryId) -> f64 { (0..ni_nations::barter::goods(w)).map(|g| ni_nations::barter::sale(w, to, from, g)).sum::<f64>() / 1000.0 }

fn duties(lab: &Lab, seed: u64, years: usize, by: &str, on: &str, rate: f64, good: Option<&str>) {
    let (a, all) = (lab.id(by), on == "ALL");
    let targets: Vec<CountryId> = if all { ["CHN", "DEU", "CAN", "MEX", "JPN", "KOR", "IND", "BRA", "GBR", "TUR"].iter().map(|k| lab.id(k)).collect() } else { vec![lab.id(on)] };
    for shock in [false, true] {
        let mut e = lab.engine(seed);
        for _ in 0..3 { e.step_month(&[]); }
        let ops = vec![LawOp::Tariff { country: (!all).then(|| on.to_string()), good: good.map(String::from), rate }];
        let before: Vec<(f64, f64, f64)> = targets.iter().map(|t| (sales(&e.world, *t, a), sales(&e.world, a, *t), e.world.diplomacy.score(a, *t))).collect();
        if shock { let cause = e.world.cause(Some(a), "cause.law", args! {}, false); ni_core::laws::enact(&mut e.world, &lab.data, a, &ops, cause); }
        let seen = e.world.events.len();
        for m in 0..12 * years {
            e.step_month(&[]);
            if !shock || m > 5 { continue; }
            for t in &targets {
                let ctx = Ctx { data: &lab.data, seed, tick: 0, systems: &[] };
                let us = ni_nations::reprisal::team(&e.world, *t);
                let me = ni_nations::reprisal::voice(&e.world, &us);
                if !ni_nations::reprisal::waiting(&e.world, &us).contains(&a) { continue; }
                let near = power::neighbors(&e.world);
                let live = e.ctx();
                let c = e.world.country(me);
                for o in e.candidates(me).iter().filter(|o| o.action.starts_with("nations.trade_")) {
                    let p = live.systems.iter().find(|s| s.id() == "nations").map(|s| s.preview(&e.world, &live, &Command::new(me, Source::Algorithm, &o.action, o.params.clone())));
                    println!("  month {m}: {} may {} {:?}, capital {:.0} of which kept {:.0}, {:?}", c.iso3, o.key, o.value, c.politics.capital, c.politics.cabinet.reserve, p.map(|p| p.map(|p| (p.cost.capital, p.success))));
                }
                let chosen = ni_nations::pick(&e.world, &live, me, e.candidates(me), ni_nations::Purse { capital: c.politics.capital, covert: 0.0, most: 6 });
                println!("  month {m}: {} would do {:?}", c.iso3, chosen.iter().map(|x| x.1.key.clone()).collect::<Vec<_>>());
                for way in ["duties", "controls"] {
                    let p = ni_nations::reprisal::plan(&e.world, &lab.data, &us, a, way);
                    if p.ops.is_empty() { continue; }
                    let goals = &e.world.country(me).ai.goals;
                    let v = ni_nations::reprisal::stake(&e.world, &ctx, &near, me, a, &p, &us);
                    let sum: f64 = v.iter().map(|x| goals.get(x.1).copied().unwrap_or(0.4) * x.2).sum();
                    println!("  month {m}: {} weighs {way} {sum:.3}, votes {:.2}: {}", e.world.country(me).iso3, ni_nations::reprisal::agreed(&e.world, &ctx, &near, &us, a, &p), v.iter().map(|x| format!("{} {:.3}", x.0.trim_start_matches("why.reprisal."), x.2)).collect::<Vec<_>>().join(", "));
                }
            }
        }
        let w = &e.world;
        println!("{} seed {seed}: {by} puts {:.0}% on {} of {on}", if shock { "shock  " } else { "placebo" }, rate * 100.0, good.unwrap_or("everything"));
        for (t, b) in targets.iter().zip(&before) {
            println!("  {}: sells to {by} {:.1} -> {:.1} bn, buys from {by} {:.1} -> {:.1} bn, relation {:.0} -> {:.0}", w.country(*t).iso3, b.0, sales(w, *t, a), b.1, sales(w, a, *t), b.2, w.diplomacy.score(a, *t));
        }
        let ours = |g: &&Grudge| g.by == a || g.on == a;
        for g in w.diplomacy.grudges.iter().filter(ours).filter(|g| !all || targets.contains(&g.on) || targets.contains(&g.by)) {
            println!("  {}-{:02} {} by {} on {}: {:.0}% on {:.2} bn, harm {:.3}% of GDP, {}answer {} {}, over {}", g.since.year(), g.since.month(), g.kind, w.country(g.by).iso3, w.country(g.on).iso3, g.rate * 100.0, g.hit / 1000.0, 100.0 * g.harm / ni_nations::barter::gdp(w, g.on), if g.reply { "itself an answer, " } else { "" }, if g.answer.is_empty() { "none yet" } else { &g.answer }, g.answered.map_or(String::new(), |d| format!("{}-{:02}", d.year(), d.month())), g.until.map_or("no".into(), |d| format!("{}-{:02}", d.year(), d.month())));
        }
        for x in w.events[seen..].iter().filter(|x| x.key.starts_with("trade_") && x.countries.contains(&a)) {
            println!("  {}-{:02} {}", x.date.year(), x.date.month(), w.render(&lab.data, "en", &format!("event.{}.title", x.key), &x.args));
            println!("      {}", w.render(&lab.data, "en", &format!("event.{}.body", x.key), &x.args));
        }
    }
}
fn main() {
    let v: Vec<String> = std::env::args().collect();
    let get = |i: usize, d: &str| v.get(i).cloned().unwrap_or_else(|| d.to_string());
    let data = Arc::new(GameData::load_start(&GameData::locate(), get(4, "2027").parse().expect("a year")).expect("data"));
    let lab = Lab { spend: data.policy("spend_military").i(), data };
    let (seed, years): (u64, usize) = (get(2, "1").parse().expect("a seed"), get(3, "2").parse().expect("years"));
    match get(1, "duties").as_str() {
        "duties" => { let good = get(8, ""); duties(&lab, seed, years, &get(5, "USA"), &get(6, "CHN"), get(7, "0.6").parse().expect("a rate"), (!good.is_empty()).then_some(good.as_str())); }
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
