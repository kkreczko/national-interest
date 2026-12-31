use ni_core::prelude::*;
use ni_tech::{TechSystem, levels, stat, theft, venture};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine { let mut e = ni_server::new_engine(data(), seed, "pl"); e.paranoid = true; e }
fn world() -> World { static W: OnceLock<World> = OnceLock::new(); W.get_or_init(|| engine(1).world).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn turn(w: &mut World, seed: u64) {
    let d = data();
    TechSystem.month(w, &Ctx { data: &d, seed, tick: w.date.0 as u64 * 4 + 4, systems: &[] });
    w.date = w.date.plus(1);
    w.impacts.clear();
    for c in &mut w.countries { c.econ.x.month_budget.clear(); }
}
fn run(w: &mut World, years: i32) { for _ in 0..years * 12 { turn(w, 1); } }
fn act(w: &mut World, c: &str, action: &str, params: Value) -> Result<Outcome, String> { order(w, 1, c, action, params) }
fn order(w: &mut World, seed: u64, c: &str, action: &str, params: Value) -> Result<Outcome, String> {
    let d = data();
    let cmd = Command::new(id(c), Source::System, action, params);
    let ctx = Ctx { data: &d, seed, tick: w.date.0 as u64 * 4, systems: &[] };
    TechSystem.preview(w, &ctx, &cmd)?;
    TechSystem.apply(w, &ctx, &cmd)
}
fn year(w: &World, c: &str, f: &str) -> f64 { w.country(id(c)).tech.year(f) }
fn gap(w: &World, c: &str, f: &str) -> f64 { w.progress.frontier[f] - year(w, c, f) }
fn mean(w: &World, c: &str) -> f64 { ni_tech::start::average(w.country(id(c))) }

#[test]
fn picture_of_2027_is_believable() {
    let w = world();
    for f in ["computing", "biotech", "land", "naval"] { assert!(gap(&w, "USA", f) <= 1.0, "{f}"); }
    assert!(gap(&w, "CHN", "computing") < 2.0 && gap(&w, "CHN", "energy") < 1.0);
    for c in ["DEU", "JPN"] { assert!(gap(&w, c, "machinery") <= 1.0); }
    for c in ["TWN", "KOR"] { assert!(gap(&w, c, "electronics") <= 1.0 && year(&w, c, "electronics") > year(&w, "USA", "electronics")); }
    assert!(gap(&w, "RUS", "missiles") < 1.0 && gap(&w, "RUS", "nuclear") < 2.0 && gap(&w, "RUS", "electronics") > 12.0);
    assert!(year(&w, "DEU", "machinery") > year(&w, "USA", "machinery") && year(&w, "POL", "machinery") > year(&w, "UKR", "machinery"));
    for (a, b) in [("DEU", "POL"), ("POL", "EGY"), ("EGY", "ETH"), ("ESP", "MAR"), ("KOR", "VNM"), ("CHN", "IND"), ("IND", "BGD"), ("CZE", "ROU"), ("USA", "MEX")] { assert!(mean(&w, a) > mean(&w, b), "{a} {b} {:.1} {:.1}", mean(&w, a), mean(&w, b)); }
    assert_eq!(w.progress.ranking[0].0, id("USA"));
    let place = |c: &str| w.progress.ranking.iter().position(|r| r.0 == id(c)).unwrap();
    assert!(place("CHN") < 6 && place("DEU") < 9 && place("JPN") < 9 && place("POL") < 45 && place("TCD") > 120);
    for c in &w.countries { for f in TECH_FIELDS { let x = c.tech.year(f); assert!((1930.0..=2027.01).contains(&x), "{} {f} {x}", c.iso3); } }
    for (c, k, has) in [("USA", "moon_landing", true), ("RUS", "moon_landing", false), ("CHN", "space_station", true), ("DEU", "atomic_bomb", false), ("PAK", "atomic_bomb", true), ("POL", "microprocessor", true), ("POL", "high_speed_rail", true), ("NLD", "satellite_navigation", false), ("USA", "robotics", false), ("USA", "generative_ai", true), ("ETH", "generative_ai", false), ("ETH", "antibiotics", true)] { assert_eq!(w.country(id(c)).tech.has(k), has, "{c} {k}"); }
    for c in &w.countries { assert_eq!(c.military.nukes > 0, c.tech.has("atomic_bomb"), "{}", c.iso3); for (k, v) in &c.tech.effects { assert!((v - 1.0).abs() < 1e-9 || k.starts_with("military.") || k.starts_with("defense."), "{} {k} {v}", c.iso3); } }
}

#[test]
fn earlier_starts_keep_the_order() {
    let d = data();
    let (now, then) = (levels(&d, 2027.0), levels(&d, 2000.0));
    let mean = |v: &Vec<[f64; stat::N]>| v.iter().flatten().sum::<f64>() / (v.len() * stat::N) as f64;
    let drop = mean(&now) - mean(&then);
    println!("levels of 2000 lower by {drop:.1} years on average");
    assert!((24.0..30.0).contains(&drop));
    let f = |v: &Vec<[f64; stat::N]>, c: &str, k: &str| v[id(c).i()][stat::field(k).unwrap()];
    for k in ["electronics", "machinery", "computing", "biotech"] { for (a, b) in [("USA", "POL"), ("DEU", "POL"), ("JPN", "TUR"), ("POL", "EGY"), ("KOR", "IND")] { assert!(f(&then, a, k) > f(&then, b, k), "{a} {b} {k}"); } }
    assert!(2000.0 - f(&then, "CHN", "electronics") > 10.0 + 2027.0 - f(&now, "CHN", "electronics"));
    for y in [1936.0, 1950.0, 1962.0, 1989.0, 2000.0, 2008.0, 2014.0, 2022.0] { let v = levels(&d, y); for k in 0..stat::N { assert!((v.iter().map(|l| l[k]).fold(0.0, f64::max) - y).abs() < 1e-9); } }
    let v = levels(&d, 1936.0);
    assert!(f(&v, "DEU", "materials") >= f(&v, "USA", "materials") && f(&v, "GBR", "electronics") > f(&v, "KOR", "electronics") + 20.0);
}

#[test]
fn historical_start_leaves_breakthroughs_waiting() {
    let d = data();
    let mut w = world();
    w.settings.start = Date::new(1950, 1);
    w.date = w.settings.start;
    for c in &mut w.countries { if !["USA", "RUS"].contains(&c.iso3.as_str()) { c.military.nukes = 0; } }
    ni_tech::start::setup(&mut w, &d);
    let has = |c: &str, k: &str| w.country(id(c)).tech.has(k);
    assert!(has("USA", "atomic_bomb") && has("RUS", "atomic_bomb") && !has("GBR", "atomic_bomb") && has("GBR", "jet_engine") && has("DEU", "ballistic_missile"));
    for k in ["satellite", "hydrogen_bomb", "integrated_circuit", "moon_landing", "genome"] { assert!(!w.progress.firsts.contains_key(k) && w.countries.iter().all(|c| !c.tech.has(k)), "{k}"); }
    assert!(w.progress.races.contains_key("jet") && !w.progress.races.contains_key("space") && !w.progress.races.contains_key("nuclear"));
}

#[test]
fn frontier_moves_about_a_year_per_year() {
    let mut w = world();
    let before = w.progress.frontier.clone();
    let t = std::time::Instant::now();
    run(&mut w, 20);
    println!("20 years of the module alone: {:.2} s", t.elapsed().as_secs_f64());
    for f in TECH_FIELDS { let x = (w.progress.frontier[f] - before[f]) / 20.0; println!("{f} {x:.2}"); assert!((0.7..1.3).contains(&x), "{f} {x}"); }
    let mean = TECH_FIELDS.iter().map(|f| w.progress.frontier[*f] - before[*f]).sum::<f64>() / 320.0;
    assert!((0.85..1.2).contains(&mean), "{mean}");
    for c in &w.countries { for (k, v) in &c.tech.effects { assert!(v.is_finite() && (0.4..=4.0).contains(v), "{} {k} {v}", c.iso3); } }
}

#[test]
fn schooling_decides_who_catches_up() {
    let grow = |change: f64| {
        let mut w = world();
        turn(&mut w, 1);
        let (own, front) = (mean(&w, "VNM"), w.progress.frontier.values().sum::<f64>() / 16.0);
        w.country_mut(id("VNM")).society.education += change;
        run(&mut w, 10);
        (mean(&w, "VNM") - own, w.progress.frontier.values().sum::<f64>() / 16.0 - front)
    };
    let ((good, front), (same, _), (bad, _)) = (grow(0.2), grow(0.0), grow(-0.25));
    println!("Vietnam 10 years: good education {good:.1}, no change {same:.1}, bad {bad:.1}, frontier {front:.1}");
    assert!(good > same + 0.5 && same > bad + 0.5 && good > front && bad < front);
}

#[test]
fn technology_embargo_slows_diffusion() {
    let grow = |cut: bool| {
        let mut w = world();
        turn(&mut w, 1);
        if cut { for c in ["USA", "DEU", "JPN", "KOR", "TWN", "NLD", "GBR", "FRA", "CHN", "ITA"] { act(&mut w, c, "tech.control", json!({"country": "TUR", "level": 1.0})).unwrap(); } }
        let s = mean(&w, "TUR");
        run(&mut w, 8);
        (mean(&w, "TUR") - s, w.country(id("TUR")).tech.pace.values().map(|p| p[2]).sum::<f64>())
    };
    let ((free, _), (cut, _)) = (grow(false), grow(true));
    println!("Turkey 8 years: without an embargo {free:.1}, with an embargo {cut:.1}");
    assert!(cut < free - 0.8);
}

#[test]
fn money_moves_the_chosen_field_at_the_expense_of_others() {
    let grow = |focus: bool| {
        let mut w = world();
        turn(&mut w, 1);
        if focus { act(&mut w, "POL", "tech.focus", json!({"field": "biotech", "share": 0.6})).unwrap(); }
        run(&mut w, 8);
        (year(&w, "POL", "biotech"), year(&w, "POL", "materials"))
    };
    let ((a, x), (b, y)) = (grow(false), grow(true));
    println!("Poland: biotechnology {a:.1} -> {b:.1}, materials {x:.1} -> {y:.1}");
    assert!(b > a + 0.6 && y < x);
}

#[test]
fn all_in_makes_a_middle_country_a_pioneer() {
    let d = data();
    for seed in 1..=5 {
        let mut w = world();
        let ahead = |w: &World| w.country_ids().filter(|c| w.country(*c).tech.year("biotech") > year(w, "POL", "biotech")).map(|c| w.country(c).iso3.clone()).collect::<Vec<_>>();
        turn(&mut w, seed);
        let (before, first) = (gap(&w, "POL", "biotech"), ahead(&w).len());
        order(&mut w, seed, "POL", "tech.focus", json!({"field": "biotech", "share": 0.7})).unwrap();
        let c = w.country_mut(id("POL"));
        c.policies[d.policy("spend_research").i()] = 0.035;
        c.policies[d.policy("subsidy_hightech").i()] += 0.01;
        c.society.education = 0.95;
        for x in ["genome_bank", "vaccine_hub"] { order(&mut w, seed, "POL", "tech.project", json!({"megaproject": x, "budget": 0.004})).unwrap(); }
        order(&mut w, seed, "POL", "tech.license", json!({"country": "GBR", "field": "biotech", "months": 120})).unwrap();
        for _ in 0..240 { turn(&mut w, seed); }
        let last = ahead(&w);
        println!("game {seed}: Poland bets everything on biotechnology: lag {before:.1} -> {:.2} years after 20 years, states ahead of it {first} -> {last:?}", gap(&w, "POL", "biotech"));
        assert!(last.len() <= 1, "game {seed}: {last:?} are still ahead");
    }
}

#[test]
fn breakthrough_needs_knowledge_and_pays_off() {
    let mut w = world();
    turn(&mut w, 1);
    let e = act(&mut w, "POL", "tech.program", json!({"breakthrough": "fusion_power", "budget": 0.01})).unwrap_err();
    println!("{e}");
    assert!(act(&mut w, "USA", "tech.program", json!({"breakthrough": "mars_landing", "budget": 0.01})).is_err());
    act(&mut w, "USA", "tech.program", json!({"breakthrough": "drone_swarm", "budget": 0.003})).unwrap();
    let before = w.country(id("USA")).tech.effect("military.land");
    for _ in 0..180 { turn(&mut w, 1); if w.country(id("USA")).tech.has("drone_swarm") { break; } }
    let c = w.country(id("USA"));
    println!("drone swarm after {} months", w.date.months_since(w.settings.start));
    assert!(c.tech.has("drone_swarm") && w.date.months_since(w.settings.start) >= 30);
    assert!(venture::lead(c, &stat(&data()).find("drone_swarm").unwrap().needs) >= 0.0);
    assert!((c.tech.effect("military.land") / before - 1.08).abs() < 0.001);
}

#[test]
fn only_one_country_is_first() {
    let mut w = world();
    turn(&mut w, 1);
    for c in ["USA", "CHN"] {
        for f in ["space", "materials", "computing"] { w.country_mut(id(c)).tech.level.insert(f.into(), 2040.0); }
        let now = w.date;
        w.country_mut(id(c)).tech.done.insert("reusable_rocket".into(), now);
        act(&mut w, c, "tech.program", json!({"breakthrough": "moon_return", "budget": 0.02})).unwrap();
        let v = &mut w.country_mut(id(c)).tech.ventures[0];
        v.progress = 0.9999;
        v.setbacks = 30;
    }
    let glory = w.country(id("USA")).tech.prestige + w.country(id("CHN")).tech.prestige;
    for _ in 0..6 { turn(&mut w, 1); }
    let first = w.progress.firsts["moon_return"].clone();
    let n = w.events.iter().filter(|e| e.key == "tech.race_step" && e.args["what"] == json!("#tech.break.moon_return")).count();
    assert_eq!(n, 1);
    assert!([id("USA"), id("CHN")].contains(&first.country));
    assert!(["USA", "CHN"].iter().all(|c| w.country(id(c)).tech.has("moon_return")));
    assert!(w.country(id("USA")).tech.prestige + w.country(id("CHN")).tech.prestige > glory + 1.0);
    assert!(w.events.iter().any(|e| e.key == "tech.beaten" || e.key == "tech.follow"));
}

#[test]
fn projects_cost_money_and_can_be_stopped() {
    let mut w = world();
    turn(&mut w, 1);
    act(&mut w, "DEU", "tech.project", json!({"megaproject": "science_city", "budget": 0.004})).unwrap();
    act(&mut w, "DEU", "tech.project", json!({"megaproject": "supergrid", "budget": 0.004})).unwrap();
    let gov = w.country(id("DEU")).econ.gov;
    let money = w.country(id("DEU")).econ.ledger.balance(gov);
    turn(&mut w, 1);
    assert!(w.country(id("DEU")).econ.ledger.balance(gov) < money);
    act(&mut w, "DEU", "tech.stop", json!({"venture": "supergrid"})).unwrap();
    for _ in 0..240 { turn(&mut w, 1); if w.country(id("DEU")).tech.built.contains_key("science_city") { break; } }
    let t = &w.country(id("DEU")).tech;
    assert!(t.built.contains_key("science_city") && !t.built.contains_key("supergrid") && t.ventures.is_empty());
    assert!(t.effect("research.speed") > 1.03);
    for c in &w.countries { c.econ.ledger.check().unwrap(); }
}

fn shown(w: &World, c: &str, action: &str, params: Value) -> Preview {
    let d = data();
    TechSystem.preview(w, &Ctx { data: &d, seed: 1, tick: w.date.0 as u64 * 4, systems: &[] }, &Command::new(id(c), Source::System, action, params)).unwrap()
}
fn told(p: &Preview, who: EntityRef) -> f64 { p.losers.iter().filter(|x| x.0 == who).map(|x| x.1).sum() }

#[test]
fn a_preview_shows_what_is_taken() {
    let mut w = world();
    turn(&mut w, 1);
    let (own, staff) = (id("DEU"), EntityRef::Group(id("DEU"), GroupKind::Professionals.i() as u8));
    act(&mut w, "DEU", "tech.project", json!({"megaproject": "supergrid", "budget": 0.004})).unwrap();
    w.country_mut(own).tech.ventures[0].partners.push((id("FRA"), 0.2));
    for reached in [0.0, 0.4, 0.9] {
        let mut x = w.clone();
        x.country_mut(own).tech.ventures[0].progress = reached;
        x.impacts.clear();
        let p = shown(&x, "DEU", "tech.stop", json!({"venture": "supergrid"}));
        let before = x.diplomacy.score(own, id("FRA"));
        act(&mut x, "DEU", "tech.stop", json!({"venture": "supergrid"})).unwrap();
        let taken: f64 = x.impacts.iter().filter(|i| i.target == staff).map(|i| i.magnitude).sum();
        assert!(taken < 0.0 && (told(&p, staff) - taken).abs() < 1e-9, "{reached}: shown {} taken {taken}", told(&p, staff));
        assert!((told(&p, EntityRef::Country(id("FRA"))) - (x.diplomacy.score(own, id("FRA")) - before)).abs() < 1e-9);
    }
    for level in [0.3, 1.0] {
        let mut x = w.clone();
        let p = shown(&x, "DEU", "tech.control", json!({"country": "TUR", "level": level}));
        let before = x.diplomacy.score(own, id("TUR"));
        act(&mut x, "DEU", "tech.control", json!({"country": "TUR", "level": level})).unwrap();
        assert!((told(&p, EntityRef::Country(id("TUR"))) - (x.diplomacy.score(own, id("TUR")) - before)).abs() < 1e-9);
    }
}

#[test]
fn a_secret_is_copied_only_by_those_who_were_shown_it() {
    let (mut w, d) = (world(), data());
    let (me, holder) = (id("POL"), id("USA"));
    let st = stat(&d);
    let secret = st.breaks.iter().find(|b| b.secret && w.country(holder).tech.has(&b.id) && !w.country(me).tech.has(&b.id)).unwrap();
    let open = st.breaks.iter().find(|b| !b.secret && b.kind != "civil" || !b.secret && w.countries.iter().any(|c| c.id != me && c.tech.has(&b.id))).unwrap();
    assert!(venture::known(&w, st, me, &open.id));
    assert!(!venture::known(&w, st, me, &secret.id), "friendship alone gives no plans of {}", secret.id);
    let (cost, months) = venture::bill(&w, &d, me, &secret.id, false).unwrap();
    let until = w.date.plus(24);
    w.country_mut(me).tech.licences.push(Licence { from: holder, field: TECH_FIELDS[secret.needs[0].0].into(), until, monthly: 0.0 });
    let (cheaper, sooner) = venture::bill(&w, &d, me, &secret.id, false).unwrap();
    println!("{}: {cost:.0} and {months:.0} months alone, {cheaper:.0} and {sooner:.0} when shown", secret.id);
    assert!(cheaper < cost && sooner < months);
}

#[test]
fn costs_run_over_as_often_as_the_record_says() {
    let d = data();
    let st = stat(&d);
    let sizes = [("aerospace", 97), ("building", 186), ("dam", 300), ("defence", 115), ("it", 5360), ("nuclear_power", 196), ("oil_and_gas", 116), ("rail", 372), ("transmission", 50)];
    assert_eq!(st.r.act.overrun.len(), sizes.len());
    for (class, n) in sizes {
        let [mean, far] = st.r.act.overrun[class];
        let spread = ni_tech::overrun::Spread::fit([mean, far]);
        let mut rng = Rng::derive(7, 0, "record", n);
        let list: Vec<f64> = (0..10_000).map(|_| spread.at(rng.normal()) - 1.0).collect();
        let part = |f: &dyn Fn(f64) -> bool| list.iter().filter(|x| f(**x)).count() as f64 / list.len() as f64;
        let (average, on, over) = (list.iter().sum::<f64>() / list.len() as f64, part(&|x| x <= 0.0), part(&|x| x > 0.5));
        let error = |p: f64| 2.0 * (p * (1.0 - p) / n as f64).sqrt();
        let scatter = 2.0 * (list.iter().map(|x| (x - average).powi(2)).sum::<f64>() / list.len() as f64 / n as f64).sqrt();
        println!("{class}: mean {average:.2} against {mean:.2} (± {scatter:.2}), on budget {on:.2}, over by half {over:.2} against {far:.2}");
        assert!((average - mean).abs() < scatter && (over - far).abs() < error(far), "{class}");
        assert!((spread.mean(0.0) - 1.0 - mean).abs() < 1e-6 && (spread.half_over(0.0) - far).abs() < 1e-6);
        assert!(spread.least >= 0.0 && ((spread.middle - spread.width.powi(2)).exp() + spread.least - 1.0).abs() < 1e-6, "the estimate is the most common outcome");
    }
}

#[test]
fn a_wasteful_state_runs_further_over() {
    let d = data();
    let st = stat(&d);
    let rail = st.overrun("rail_network", true).unwrap();
    let rule = &st.r.act;
    let at = |waste: f64| rail.mean(rule.overrun_waste * (waste - rule.overrun_usual)) - rail.least;
    let part = [0.0, 0.25, 0.5, 0.75, 1.0].map(at);
    println!("mean above the least cost by waste {part:.2?}");
    assert!(part.windows(2).all(|p| p[1] > p[0]) && part[0] > 0.0);
    let mut w = world();
    turn(&mut w, 1);
    let order = json!({"megaproject": "rail_network", "budget": 0.004});
    let good = shown(&w, "DEU", "tech.project", order.clone()).effects["overrun_usual"];
    w.country_mut(id("DEU")).politics.stability = 0.0;
    assert!(shown(&w, "DEU", "tech.project", order).effects["overrun_usual"] > good);
}

#[test]
fn a_spent_estimate_shows_the_true_cost() {
    let mut w = world();
    turn(&mut w, 1);
    let me = id("DEU");
    act(&mut w, "DEU", "tech.project", json!({"megaproject": "genome_bank", "budget": 0.001})).unwrap();
    let first = { let v = &mut w.country_mut(me).tech.ventures[0]; v.hidden = 20.0 * v.cost; v.cost };
    let see = |w: &World| w.country(me).tech.ventures.first().map(|v| (v.cost, v.hidden, v.spent, v.progress));
    let mut last = see(&w).unwrap();
    for _ in 0..240 {
        turn(&mut w, 1);
        let now = see(&w).expect("the work goes on");
        if now.0 > first { last = now; break; }
        assert!(now.2 <= first, "the estimate is spent and still believed");
        last = now;
    }
    println!("true cost {:.0} times the estimate comes out at {:.1}% of the work, spent {:.2} of the estimate", last.0 / first, last.3 * 100.0, last.2 / first);
    assert!((last.0 - last.1).abs() < 1e-9 && last.3 < 0.25);
}

#[test]
fn a_state_that_saves_gives_up_the_least_of_its_projects() {
    let (mut w, d) = (world(), data());
    turn(&mut w, 1);
    let me = id("DEU");
    for x in ["genome_bank", "supergrid"] { act(&mut w, "DEU", "tech.project", json!({"megaproject": x, "budget": 0.002})).unwrap(); }
    let paid = |held: f64| { let mut x = w.clone(); let c = x.country_mut(me); c.econ.x.fiscal.held = held; for v in &mut c.tech.ventures { v.budget = 0.0001; } turn(&mut x, 1); x.country(me).tech.ventures.iter().map(|v| v.spent).sum::<f64>() };
    let start = w.country(me).tech.ventures.iter().map(|v| v.spent).sum::<f64>();
    let part = (paid(0.25) - start) / (paid(0.0) - start);
    println!("a quarter of spending held back leaves {part:.3} of the money for projects");
    assert!((part - 0.75).abs() < 0.01);
    let stops = |held: f64, times: f64| -> Vec<String> {
        let mut out = vec![];
        for later in 0..12 {
            let mut x = w.clone();
            x.date = x.date.plus(later);
            let c = x.country_mut(me);
            c.econ.x.fiscal.held = held;
            for v in &mut c.tech.ventures { v.cost *= times; v.progress = 0.5; }
            let ctx = Ctx { data: &d, seed: 1, tick: x.date.0 as u64 * 4, systems: &[] };
            out.extend(TechSystem.candidates(&x, &ctx, me).into_iter().filter(|c| c.action == "tech.stop").map(|c| c.params["venture"].as_str().unwrap().to_string()));
        }
        out.sort();
        out.dedup();
        out
    };
    println!("dropped: calm {:?}, saving {:?}, saving with dearer projects {:?}", stops(0.0, 2.0), stops(0.3, 1.0), stops(0.3, 2.0));
    assert!(stops(0.0, 2.0).is_empty(), "a state that does not save carries on");
    assert_eq!(stops(0.3, 2.0).len(), 1, "one at a time");
}

#[test]
fn a_state_drops_a_project_that_is_no_longer_worth_its_cost() {
    let (mut w, d) = (world(), data());
    turn(&mut w, 1);
    let me = id("NOR");
    act(&mut w, "NOR", "tech.project", json!({"megaproject": "genome_bank", "budget": 0.001})).unwrap();
    let v = w.country(me).tech.ventures[0].clone();
    let wishes = |w: &World, times: f64, reached: f64| {
        let mut out = vec![];
        for later in 0..12 {
            let mut x = w.clone();
            x.date = x.date.plus(later);
            let mine = &mut x.country_mut(me).tech.ventures[0];
            (mine.cost, mine.progress) = (v.cost * times, reached);
            let ctx = Ctx { data: &d, seed: 1, tick: x.date.0 as u64 * 4, systems: &[] };
            out.extend(TechSystem.candidates(&x, &ctx, me).into_iter().filter(|c| c.params["venture"] == "genome_bank" || c.params["megaproject"] == "genome_bank").map(|c| (c.action, c.params["budget"].as_f64().unwrap_or(0.0))));
        }
        out
    };
    let stops = |times: f64, reached: f64| wishes(&w, times, reached).iter().any(|x| x.0 == "tech.stop");
    assert!(!stops(1.0, 0.25) && stops(40.0, 0.25), "an estimate forty times higher ends the work");
    assert!(!stops(40.0, 0.99), "what is nearly built is finished");
    let mut poor = w.clone();
    poor.country_mut(me).tech.ventures[0].budget = 0.00001;
    assert!(wishes(&poor, 1.0, 0.25).iter().any(|x| x.0 == "tech.project" && x.1 > 0.00001), "a state pays for the new estimate when it can");
}

fn behind(gap: f64) -> World {
    let mut w = world();
    let (me, them) = (id("POL"), id("DEU"));
    for f in TECH_FIELDS { let x = w.country(them).tech.year(f) - gap; w.country_mut(me).tech.level.insert(f.into(), x); }
    w.progress.ready = false;
    turn(&mut w, 1);
    w
}
fn distance(w: &World) -> f64 { TECH_FIELDS.iter().map(|f| year(w, "DEU", f) - year(w, "POL", f)).sum::<f64>() / 16.0 }
fn spy(w: &mut World, deviations: f64) {
    let d = data();
    let me = id("POL");
    let rule = &stat(&d).r.theft;
    let budget = theft::cost(rule, theft::output(w, me), rule.inflow[1] * deviations);
    for f in TECH_FIELDS { theft::send(w, &d, me, id("DEU"), f, budget, None); }
}

#[test]
fn stolen_knowledge_closes_the_share_of_the_gap_that_was_measured() {
    let closed = |gap: f64| {
        let start = behind(gap);
        let after = |deviations: f64| { let mut w = start.clone(); spy(&mut w, deviations); run(&mut w, 3); distance(&w) };
        let (without, with) = (after(0.0), after(1.0));
        println!("gap {gap}: {without:.2} years after three years without spies, {with:.2} with one deviation more: {:.1}% of the gap, {:.2} years", (without - with) / gap * 100.0, without - with);
        without - with
    };
    let share = closed(10.7) / 10.7;
    assert!((0.026..0.071).contains(&share), "{share}");
    let list: Vec<f64> = [3.0, 6.0, 10.7, 16.0, 22.0].into_iter().map(closed).collect();
    assert!(list.windows(2).all(|x| x[0] > x[1]), "the nearer to the frontier the more it brings: {list:?}");
}

#[test]
fn eighteen_years_of_spies_leave_a_modest_gain() {
    let d = data();
    let rule = &stat(&d).r.theft;
    let start = behind(10.7);
    let after = |spies: bool| {
        let mut w = start.clone();
        for _ in 0..6 { if spies { spy(&mut w, rule.inflow[0] / rule.inflow[1]); } run(&mut w, 3); }
        distance(&w)
    };
    let (without, with) = (after(false), after(true));
    let share = (without - with) / 10.7;
    println!("after 18 years: {without:.2} years behind without spies, {with:.2} with them, {:.1}% of the average gap; the study has 9.6%", share * 100.0);
    assert!((0.052..0.14).contains(&share), "{share}");
}

#[test]
fn licences_and_sharing_work() {
    let mut w = world();
    turn(&mut w, 1);
    act(&mut w, "USA", "tech.share", json!({"country": "POL", "field": "land", "months": 60})).unwrap();
    let (a, b) = (gap(&w, "POL", "land"), w.country(id("POL")).tech.pace["land"][2]);
    run(&mut w, 1);
    assert!(w.country(id("POL")).tech.pace["land"][2] > b);
    assert!(gap(&w, "POL", "land") < a);
}

#[test]
fn same_seed_gives_the_same_history_and_save_survives() {
    let go = |seed: u64| { let mut e = engine(seed); for _ in 0..14 { e.step_month(&[]); } e };
    let (a, b) = (go(5), go(5));
    assert_eq!(a.fingerprint(), b.fingerprint());
    a.check().unwrap();
    let c = Engine::load(data(), ni_server::systems(), ni_server::brain(), &a.save().unwrap()).unwrap();
    assert_eq!(c.fingerprint(), a.fingerprint());
    assert_eq!(c.world.country(id("USA")).tech.level, a.world.country(id("USA")).tech.level);
}

#[test]
fn queries_answer_and_hide_secrets() {
    let mut e = engine(1);
    e.step_month(&[]);
    let me = Viewer { country: Some(id("POL")), omniscient: false };
    for m in ["overview", "breakthroughs", "projects", "races", "ranking"] { let v = e.query(me, &format!("tech.{m}"), &json!({})).unwrap(); assert!(v.to_string().len() > 300, "{m}"); }
    assert!(e.query(me, "tech.partners", &json!({"field": "electronics"})).unwrap()["list"].as_array().unwrap().len() > 5);
    let v = e.query(me, "tech.overview", &json!({"country": "RUS"})).unwrap();
    assert!(v["funding"].is_null() && v["fields"][0]["focus"].is_null());
}

#[test]
fn every_text_exists_in_both_languages() {
    let d = data();
    let mut keys: Vec<String> = vec![];
    for f in ["act", "ai", "drive", "query", "venture", "lib"] {
        let s = std::fs::read_to_string(format!("{}/src/{f}.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
        for p in s.split('"').skip(1).step_by(2) { if ["cause.tech.", "why.tech.", "warn.tech."].iter().any(|x| p.starts_with(x)) && !p.contains('{') { keys.push(p.into()); } if s.contains(&format!("Event::new(\"{p}\"")) { keys.push(format!("event.{p}.title")); keys.push(format!("event.{p}.body")); } }
        if f == "ai" { for (i, _) in s.match_indices("add(\"") { keys.push(format!("option.tech.{}", s[i + 5..].split('"').next().unwrap())); }}
        for (i, _) in s.match_indices("done(\"") { keys.push(format!("result.tech.{}", s[i + 6..].split('"').next().unwrap())); }
        if f == "act" { for (i, _) in s.match_indices("fx(\"") { keys.push(format!("effect.{}", s[i + 4..].split('"').next().unwrap())); } }
    }
    for k in ["first", "race_won", "race_step", "control", "control_eased", "project", "program", "share", "license"] { keys.push(format!("event.tech.{k}.title")); keys.push(format!("event.tech.{k}.body")); }
    for k in ["program", "project", "stop", "partner", "share", "license", "control", "control_eased"] { keys.push(format!("result.tech.{k}")); keys.push(format!("cause.tech.{k}")); }
    for a in TechSystem.actions(&data()) {
        keys.push(format!("action.{}", a.id));
        keys.push(format!("action.{}.desc", a.id));
        for p in &a.params { if let ParamKind::Choice { options } = &p.kind { for o in options { keys.push(format!("choice.{}.{}.{o}", a.id.trim_start_matches("tech."), p.id)); } } }
    }
    let st = stat(&d);
    for b in &st.breaks { keys.push(format!("tech.break.{}", b.id)); keys.push(format!("tech.break.{}.about", b.id)); for (k, _) in &b.effects { if !k.starts_with("industry.") { keys.push(format!("tech.effect.{k}")); } } }
    for b in &st.megas { keys.push(format!("tech.mega.{}", b.id)); keys.push(format!("tech.mega.{}.about", b.id)); }
    for r in &st.races { keys.push(format!("tech.race.{}", r.id)); }
    for f in TECH_FIELDS { keys.push(format!("tech.field.{f}")); keys.push(format!("tech.field.{f}.about")); }
    for k in world().country(id("USA")).tech.effects.keys().filter(|k| !k.starts_with("industry.")) { keys.push(format!("tech.effect.{k}")); }
    keys.push("budget.technology".into());
    for k in ["after", "weak", "owned", "unknown"] { keys.push(format!("why.tech.lock_{k}")); }
    let missing: Vec<&String> = keys.iter().filter(|k| !d.has_text(k)).collect();
    assert!(missing.is_empty(), "{missing:?}");
    assert!(keys.len() > 300);
}

#[test]
fn computer_players_use_technology() {
    let mut e = engine(3);
    for _ in 0..30 { e.step_month(&[]); }
    let w = &e.world;
    let n = w.countries.iter().map(|c| c.tech.ventures.len()).sum::<usize>();
    let big = ["USA", "CHN", "DEU", "JPN", "GBR", "FRA", "IND", "KOR"].iter().filter(|c| !w.country(id(c)).tech.ventures.is_empty()).count();
    println!("programmes: {n}, large countries with a programme: {big}, controls: {}, licences: {}", w.countries.iter().map(|c| c.tech.controls.len()).sum::<usize>(), w.countries.iter().map(|c| c.tech.licences.len()).sum::<usize>());
    assert!(n >= 8 && big >= 4);
    for c in &w.countries { let sum: f64 = c.tech.ventures.iter().map(|v| v.budget).sum(); assert!(sum < 0.03, "{} {sum}", c.iso3); }
    e.check().unwrap();
}

#[test]
fn firms_reach_a_breakthrough_when_their_work_is_done() {
    let d = data();
    let start = world();
    let day = |seed: u64| {
        let mut w = start.clone();
        for c in &mut w.countries { c.tech.ventures.clear(); }
        let known: Vec<String> = w.progress.firsts.keys().cloned().collect();
        let mut found = vec![];
        let mut most: f64 = 0.0;
        for _ in 0..96 {
            let ctx = Ctx { data: &d, seed, tick: w.date.0 as u64 * 4, systems: &[] };
            ni_tech::drive::advance(&mut w, &ctx);
            let before = w.progress.work.clone();
            venture::month(&mut w, &ctx);
            for (id, first) in &w.progress.firsts {
                if known.contains(id) || found.iter().any(|x: &(String, CountryId, Date)| &x.0 == id) { continue; }
                if let Some(list) = before.get(id) { let own = list.iter().find(|x| x.0 == first.country).map_or(0.0, |x| x.1); assert!(list.iter().all(|x| x.1 <= own + 0.1), "{id}: the state that did most of the work is first"); }
                found.push((id.clone(), first.country, first.date));
            }
            for list in w.progress.work.values() { most = most.max(list.iter().map(|x| x.1).sum()); }
            w.date = w.date.plus(1);
        }
        assert!(most < 1.0, "{most}");
        found
    };
    let (one, other) = (day(1), day(2));
    println!("civil breakthroughs of firms in eight years: {:?}", one.iter().map(|x| format!("{} {} {}", x.0, d.countries[x.1.i()].iso3, x.2.year())).collect::<Vec<_>>());
    assert!(!one.is_empty() && one == other, "no die decides it");
}

#[test]
fn a_failed_attempt_falls_back_to_the_last_proven_stage() {
    let d = data();
    let mut w = world();
    turn(&mut w, 1);
    let needs = stat(&d).find("moon_return").unwrap().needs.clone();
    let now = w.date;
    for (c, progress) in [("USA", 0.998), ("CHN", 0.9999)] {
        let t = &mut w.country_mut(id(c)).tech;
        for (f, year) in &needs { t.level.insert(TECH_FIELDS[*f].into(), *year); }
        t.done.insert("reusable_rocket".into(), now);
        act(&mut w, c, "tech.program", json!({"breakthrough": "moon_return", "budget": 0.02})).unwrap();
        let v = w.country_mut(id(c)).tech.ventures.iter_mut().find(|v| v.what == "moon_return").unwrap();
        v.progress = progress;
    }
    let (mut back, mut both) = (0, 0);
    for seed in 0..60 {
        let mut x = w.clone();
        let ctx = Ctx { data: &d, seed, tick: x.date.0 as u64 * 4, systems: &[] };
        let had = |x: &World, c: &str| x.country(id(c)).tech.ventures.iter().find(|v| v.what == "moon_return").map(|v| v.progress);
        venture::month(&mut x, &ctx);
        for c in ["USA", "CHN"] { if let Some(p) = had(&x, c) { if p < 0.96 { back += 1; assert_eq!(p, 0.75, "{c}"); } } }
        if ["USA", "CHN"].iter().all(|c| x.country(id(c)).tech.has("moon_return")) { both += 1; assert_eq!(x.progress.firsts["moon_return"].country, id("CHN"), "who had less left to do is first"); }
    }
    println!("sixty months: {back} attempts fell back, {both} times both finished");
    assert!(back > 0 && both > 0);
}
