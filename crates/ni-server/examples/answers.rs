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
fn arms(lab: &Lab, seed: u64, years: usize, strong: &str, near: &[&str], far: &[&str]) {
    let run = |shock: bool, seed: u64| -> Vec<(f64, f64, f64, usize, f64)> {
        let mut e = lab.engine(seed);
        for _ in 0..2 { e.step_month(&[]); }
        if shock { e.execute(Command::new(lab.id(strong), Source::Editor, "god.army", json!({"target": strong, "factor": 3.0}))).expect("a larger army"); }
        let a = lab.id(strong);
        let mut sum = vec![(0.0, 0.0, 0.0, 0usize, 0.0); near.len() + far.len()];
        for m in 0..12 * years {
            e.step_month(&[]);
            for (k, x) in near.iter().chain(far).zip(&mut sum) {
                let c = lab.id(k);
                x.4 = e.world.diplomacy.guards.get(c.i()).map_or(0.0, |g| g.want / g.usual.max(1e-9));
                x.0 = 100.0 * e.world.country(c).policies[lab.spend];
                x.1 += e.world.diplomacy.threat(c, a) / (12 * years) as f64;
                if m + 1 == 12 * years { x.2 = power::strength(e.world.country(c)); x.3 = e.world.diplomacy.treaties.iter().filter(|t| t.members.contains(&c) && matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact | TreatyKind::NonAggression | TreatyKind::ArmsControl)).count(); }
            }
        }
        sum
    };
    let (calm, armed) = (run(false, seed), run(true, seed));
    println!("seed {seed}: the army of {strong} three times as large, after {years} years");
    for (i, k) in near.iter().chain(far).enumerate() {
        let (p, q) = (calm[i], armed[i]);
        println!("  {} {k}: threat {:.3} -> {:.3}, defence {:.2}% -> {:.2}% of GDP ({:+.1}%), strength {:.2} -> {:.2}, pacts {} -> {}, wanted against usual {:.3} -> {:.3}", if i < near.len() { "rival  " } else { "distant" }, p.1, q.1, p.0, q.0, 100.0 * (q.0 / p.0 - 1.0), p.2, q.2, p.3, q.3, p.4, q.4);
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
        "arms" => {
            let (near, far) = (get(6, "PAK,CHN"), get(7, "BRA,NOR,ZAF"));
            arms(&lab, seed, years, &get(5, "IND"), &near.split(',').collect::<Vec<_>>(), &far.split(',').collect::<Vec<_>>());
        }
        "asks" => {
            let mut e = lab.engine(seed);
            for _ in 0..3 { e.step_month(&[]); }
            let f = ni_nations::menace::Field::new(&e.world, &lab.data);
            for pair in get(5, "USA-IRN,ISR-IRN,USA-PRK,RUS-UKR,RUS-GEO,RUS-MDA,CHN-TWN,CHN-PHL,TUR-SYR,USA-CUB,USA-VEN").split(',') {
                let (a, b) = pair.split_once('-').expect("two states");
                let (a, b) = (lab.id(a), lab.id(b));
                for x in ni_nations::diplomacy::DEMANDS { let s = ni_nations::demands::stake(&e.world, &lab.data, &f, a, b, x, &json!({})); if !s.is_empty() { println!("{pair} {x}: {s:?}"); } }
                for z in ni_nations::demands::weigh(&e.world, &lab.data, &f, a, b) { println!("{pair} {} by {}: gain {:.3}, press {:.3}, price {:.3}, odds {:.2}, refused {:.3}, toll {:.3}, worth {:.3}", z.ask.demand, z.ask.means, z.gain, z.press, z.price, z.ask.odds, z.refused, z.toll, z.ask.worth); }
                println!("{pair} relation {:.0}, threat {:.2}, share of trade {:.3}, a war for nothing is worth {:.3}, for 0.1 {:.3}, program {:.2}, risk of war {:.2}, asks {:?}", e.world.diplomacy.score(a, b), e.world.diplomacy.threat(a, b), power::trade_share(&e.world, a, b), ni_nations::demands::war_worth(&e.world, &lab.data, &f, a, b, 0.0, 0.0), ni_nations::demands::war_worth(&e.world, &lab.data, &f, a, b, 0.1, 0.0), ni_nations::demands::program(&e.world, a, b), ni_nations::demands::risk(&e.world, &lab.data, &f, a, b), ni_nations::demands::asks(&e.world, &lab.data, &f, a, b).map(|x| (x.demand, x.means, x.odds, x.worth)));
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
        "budget" => {
            let mut e = lab.engine(seed);
            for _ in 0..2 { e.step_month(&[]); }
            e.execute(Command::new(lab.id("IND"), Source::Editor, "god.army", json!({"target": "IND", "factor": 3.0}))).expect("a larger army");
            for _ in 0..12 * years {
                e.step_month(&[]);
                if e.world.date.month() > 4 { continue; }
                for k in get(5, "PAK,CHN,BGD").split(',') {
                    let me = lab.id(k);
                    let c = e.world.country(me);
                    let g = &e.world.diplomacy.guards[me.i()];
                    let live = e.ctx();
                    let list = e.candidates(me);
                    let ours: Vec<_> = list.iter().filter(|o| o.params.to_string().contains("spend_military")).map(|o| (o.params["ops"].to_string(), ni_nations::worth(c, o), o.value.clone())).collect();
                    let picked = ni_nations::pick(&e.world, &live, me, e.candidates(me), ni_nations::Purse { capital: c.politics.capital, covert: 0.0, most: 40 });
                    println!("{}-{:02} {k} full {} now {:.4} wanted {:.4} usual {:.4}, capital {:.0}, picked at {:?} of {}: {ours:?}", e.world.date.year(), e.world.date.month(), c.full(), c.policies[lab.spend], g.want, g.usual, c.politics.capital, picked.iter().position(|x| x.0.params.to_string().contains("spend_military")), picked.len());
                }
            }
        }
        x => panic!("unknown trial {x}"),
    }
}
