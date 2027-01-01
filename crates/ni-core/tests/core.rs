use ni_core::prelude::*;
use std::sync::Arc;

struct Pulse;
impl System for Pulse {
    fn id(&self) -> &'static str { "pulse" }
    fn week(&self, w: &mut World, ctx: &Ctx) {
        for c in &mut w.countries {
            let mut rng = ctx.rng("pulse", c.id.0 as u64);
            let g = c.regions[0].groups[rng.below(10)].acc;
            let (gov, bank) = (c.econ.gov, c.econ.bank);
            c.econ.ledger.issue(bank, rng.range(0.0, 5.0), Flow::Loan);
            c.econ.ledger.pay(gov, g, rng.f(), Flow::Pension);
        }
    }
    fn actions(&self, _: &GameData) -> Vec<ActionDef> { vec![action("pulse.law", "test", false, vec![param("ops", ParamKind::Law)])] }
    fn preview(&self, _: &World, _: &Ctx, _: &Command) -> Result<Preview, String> { Ok(Preview { cost: Cost { capital: 30.0, ..Default::default() }, ..Default::default() }) }
    fn apply(&self, w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
        let ops: Vec<LawOp> = serde_json::from_value(cmd.params["ops"].clone()).map_err(|e| e.to_string())?;
        let ops = ni_core::laws::validate(w, ctx.data, cmd.actor, &ops)?;
        let cause = w.cause(Some(cmd.actor), "cause.test", args! {}, false);
        let undo = ni_core::laws::enact(w, ctx.data, cmd.actor, &ops, cause);
        Ok(Outcome { data: json!(undo), ..Outcome::ok("result.test", cause) })
    }
}
fn data() -> Arc<GameData> { Arc::new(GameData::load(&GameData::locate()).unwrap()) }
fn engine(d: &Arc<GameData>, seed: u64) -> Engine { let mut e = Engine::new(d.clone(), vec![Box::new(Pulse)], Box::new(Idle), seed, "pl"); e.paranoid = true; e }

#[test]
fn same_seed_and_commands_give_same_world() {
    let d = data();
    let run = |seed, save: bool| {
        let mut e = engine(&d, seed);
        for i in 0..4 {
            e.step_month(&[]);
            if save && i == 1 { e = Engine::load(d.clone(), vec![Box::new(Pulse)], Box::new(Idle), &e.save().unwrap()).unwrap(); }
        }
        e.fingerprint()
    };
    assert_eq!(run(1, false), run(1, true), "saving halfway must not change the run");
    assert_ne!(run(1, false), run(2, false));
}

#[test]
fn law_enact_and_undo_restore_state() {
    let d = data();
    let mut e = engine(&d, 7);
    let gb = d.find_country("GBR").unwrap();
    let before = (e.world.country(gb).policies.clone(), e.world.country(gb).measures.len());
    let ops = json!([{"op":"set_policy","policy":"audit_large","value":9.0},{"op":"embargo","country":"ARG","good":"natural_gas","on":true},{"op":"tariff","country":null,"good":"steel","rate":0.25}]);
    let out = e.execute(Command::new(gb, Source::Player, "pulse.law", json!({"ops": ops}))).unwrap();
    assert_eq!(e.world.country(gb).policy(d.policy("audit_large")), 1.0, "value clamped to the range");
    assert_eq!(e.world.country(gb).measures.len(), before.1 + 2);
    assert_eq!(e.world.country(gb).politics.capital, 20.0);
    let undo = Command::new(gb, Source::Player, "pulse.law", json!({"ops": out.data}));
    assert!(e.execute(undo.clone()).unwrap_err().contains("capital"));
    e.execute(Command { source: Source::Editor, ..undo }).unwrap();
    assert_eq!((e.world.country(gb).policies.clone(), e.world.country(gb).measures.len()), before);
    assert!(e.world.settings.edited);
    assert!(e.execute(Command::new(gb, Source::Player, "pulse.law", json!({"ops":[{"op":"embargo","country":"XXX","good":null,"on":true}]}))).is_err());
}

#[test]
fn editor_sets_fields_but_never_the_ledger() {
    let d = data();
    let mut e = engine(&d, 3);
    let set = |p: &str, v: Value| Command::new(CountryId(0), Source::Editor, "editor.set", json!({"path": p, "value": v}));
    e.execute(set("countries/0/politics/approval", json!(0.9))).unwrap();
    assert_eq!(e.world.countries[0].politics.approval, 0.9);
    assert!(e.execute(set("countries/0/econ/ledger/issued", json!(1))).is_err());
    assert!(e.execute(set("countries/0/politics/approval", json!("a lot"))).is_err());
    assert!(e.execute(Command { source: Source::Player, ..set("countries/0/politics/approval", json!(1.0)) }).is_err());
    e.execute(Command::new(CountryId(0), Source::Editor, "editor.money", json!({"country": e.world.countries[0].iso3, "account": 0, "amount": 100.0}))).unwrap();
    e.check().unwrap();
}

#[test]
fn genesis_population_matches_data() {
    let d = data();
    let e = engine(&d, 1);
    for (c, def) in e.world.countries.iter().zip(&d.countries) {
        assert!((c.population() * 1000.0 / def.ind("population") - 1.0).abs() < 0.02, "{}", c.iso3);
        for r in &c.regions { assert!(r.groups.iter().all(|g| g.size >= 0.0) && r.pop.ages.iter().flatten().all(|x| *x >= 0.0), "{}", c.iso3); }
    }
    for g in [EntityRef::Party(CountryId(3), 2), EntityRef::Firm(FirmId::new(CountryId(9), 4)), EntityRef::Industry(CountryId(1), IndustryId(70))] { assert_eq!(g.to_string().parse::<EntityRef>().unwrap(), g); }
}

#[test]
fn cutting_ties_keeps_the_index_exact() {
    let mut a = Ties::default();
    let e = |i: u32| EntityRef::Person(PersonId(i));
    let mut rng = Rng::derive(5, 1, "ties", 0);
    for n in 0..3000u32 {
        a.add(Tie { from: e(n % 41), to: e(100 + n % 67), kind: if n % 3 == 0 { TieKind::Friend } else { TieKind::Member }, strength: 0.5, since: Date(0), hidden: false, known_to: vec![] });
        if n % 5 == 0 { let to = 100 + (rng.range(0.0, 67.0) as u32); a.cut(e(rng.range(0.0, 41.0) as u32), |t| t.to == e(to) || t.kind == TieKind::Friend); }
    }
    let mut b = a.clone();
    b.reindex();
    for i in 0..200 {
        assert_eq!(a.indices_of(e(i)), b.indices_of(e(i)));
        assert_eq!(a.dependents(e(i)).count(), b.dependents(e(i)).count());
    }
    assert!(a.list.len() < 3000 && a.list.len() > 100);
}

#[test]
fn figures_in_texts_read_like_writing() {
    let f = |x: f64, lang: &str| ni_core::model::figure(&serde_json::Number::from_f64(x).unwrap(), lang);
    assert_eq!(f(12.0, "pl"), "12");
    assert_eq!(f(2027.0, "en"), "2027");
    assert_eq!(f(130000.0, "en"), "130,000");
    assert_eq!(f(1234567.0, "pl"), "1\u{a0}234\u{a0}567");
    assert_eq!(f(4.25, "pl"), "4,25");
    assert_eq!(f(4.5, "en"), "4.5");
    assert_eq!(f(0.0376, "en"), "0.038");
    assert_eq!(f(-3.0, "en"), "-3");
    assert_eq!(f(-0.0001, "en"), "0");
    assert_eq!(ni_core::model::figure(&serde_json::Number::from(15u64), "pl"), "15");
}
#[test]
fn a_danger_is_renewed_in_place_and_a_strike_leaves_a_wound() {
    let d = GameData::load(&GameData::locate()).expect("data");
    let mut w = ni_core::genesis::new_world(&d, 1, "pl");
    let sea = w.network.edges.iter().position(|e| e.mode == Mode::Sea && e.a >= w.network.regions && e.b >= w.network.regions).expect("sea lane") as u32;
    let node = w.network.edges[sea as usize].a;
    let by = Some(EntityRef::Country(CountryId(0)));
    let first = Danger { hits: 2.0, loss: 0.3, ransom: 4.0, days: 90.0, ..Danger::new(LaneSpot::Node(node), Peril::Piracy, by, w.date) };
    w.endanger(first.clone());
    w.date = w.date.plus(3);
    w.endanger(Danger { hits: 5.0, since: w.date, ..first.clone() });
    assert_eq!(w.dangers(sea).count(), 1);
    let now = w.dangers(sea).next().expect("danger").clone();
    assert_eq!((now.hits, now.since, now.until), (5.0, first.since, Some(w.date.plus(1))));
    let siege = Danger { stop: 0.6, days: 4.0, spare: vec![CountryId(3)], on: Some(CountryId(2)), ..Danger::new(LaneSpot::Edge(sea), Peril::Blockade, by, w.date) };
    assert!(siege.aims(CountryId(2), CountryId(1)) && !siege.aims(CountryId(1), CountryId(4)) && !siege.aims(CountryId(2), CountryId(3)));
    w.endanger(siege);
    assert_eq!(w.dangers(sea).count(), 2);
    w.endanger(Danger { hits: 0.0, ..first });
    assert_eq!(w.dangers(sea).count(), 1);
    let hit = w.strike(Strike { edge: sea, hit: 0.5, kind: Peril::Sabotage, by, cause: None }) + w.strike(Strike { edge: sea, hit: 0.5, kind: Peril::Sabotage, by, cause: None });
    assert!((hit - 0.75).abs() < 1e-9 && (w.network.edges[sea as usize].damage - 0.75).abs() < 1e-9 && w.lanes.wounds.len() == 2);
}

#[test]
fn every_start_has_the_towns_and_the_farmers_of_its_own_year() {
    for start in [2000, 2008, 2014, 2022, 2027] {
        let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
        let e = Engine::new(d.clone(), vec![], Box::new(Idle), 1, "en");
        let (mut off, mut people) = (0.0, 0.0);
        for c in &d.countries {
            let own: Vec<_> = d.regions.iter().filter(|r| r.iso3 == c.iso3).collect();
            let all = own.iter().map(|r| r.population).sum::<f64>().max(1e-9);
            let town = own.iter().map(|r| r.urban * r.population).sum::<f64>() / all;
            assert!((town - c.ind("urban")).abs() < 0.03, "{start} {}: the regions make {town:.2} of townspeople, the state {:.2}", c.iso3, c.ind("urban"));
            let w = e.world.country(d.find_country(&c.iso3).unwrap());
            let idle = [GroupKind::Students, GroupKind::Retirees, GroupKind::Jobless].map(|g| g.i());
            let of = |f: &dyn Fn(usize) -> bool| w.regions.iter().flat_map(|r| r.groups.iter().enumerate()).filter(|(i, _)| f(*i)).map(|(_, g)| g.size).sum::<f64>();
            let farm = of(&|i| i == GroupKind::Farmers.i()) / of(&|i| !idle.contains(&i));
            off += (farm - c.ind("emp_agr")).abs() * all;
            people += all;
            if ["CHN", "IND", "THA", "NPL", "TUR", "POL"].contains(&c.iso3.as_str()) { println!("{start} {}: {:.2} of the working people farm, the record says {:.2}", c.iso3, farm, c.ind("emp_agr")); }
        }
        println!("{start}: farmers off the record by {:.3} on average", off / people);
        assert!(off / people < 0.04, "{start}: farmers off the record by {:.3}", off / people);
    }
}

#[test]
fn money_and_views_go_to_regions_by_their_people() {
    let d = data();
    let mut e = engine(&d, 1);
    let one = d.countries.iter().position(|c| d.regions.iter().filter(|r| r.iso3 == c.iso3).count() == 1).unwrap();
    let c = &e.world.countries[one];
    assert_eq!(portions(&c.regions, |r| r.pop.total()), vec![1.0]);
    assert_eq!(c.group_views(), c.regions[0].groups.iter().map(|g| g.views).collect::<Vec<_>>());
    let c = e.world.country_mut(d.find_country("POL").unwrap());
    let k = GroupKind::PublicServants.i();
    let all: f64 = c.regions.iter().map(|r| r.groups[k].size).sum();
    let before: Vec<f64> = c.regions.iter().map(|r| c.econ.ledger.balance(r.groups[k].acc)).collect();
    let paid = c.give(c.econ.gov, GroupKind::PublicServants, 1000.0, Flow::Program);
    assert!(paid > 0.0);
    for (r, was) in c.regions.iter().zip(before) {
        let got = c.econ.ledger.balance(r.groups[k].acc) - was;
        assert!((got - paid * r.groups[k].size / all).abs() < 1e-3, "{:?} {got}", r.id);
    }
    c.regions[0].occupied_by = Some(CountryId(0));
    let part = portions(&c.regions, |r| r.pop.total());
    assert_eq!(part[0], 0.0);
    assert!((part.iter().sum::<f64>() - 1.0).abs() < 1e-12);
}

#[test]
fn a_save_from_another_division_into_regions_is_refused_in_plain_words() {
    let d = data();
    let bytes = engine(&d, 1).save().unwrap();
    let load = |d: Arc<GameData>, bytes: &[u8]| Engine::load(d, vec![Box::new(Pulse)], Box::new(Idle), bytes).map(|_| ());
    assert!(load(d.clone(), &bytes).is_ok());
    let mut named = GameData::clone(&d);
    named.regions[0].id = "AFG-KB".into();
    assert!(load(Arc::new(named), &bytes).unwrap_err().contains("another map of the world"));
    let mut old: Save = rmp_serde::from_slice(&zstd::decode_all(&bytes[..]).unwrap()).unwrap();
    old.regions.clear();
    let pack = |s: &Save| Engine::pack(&rmp_serde::to_vec_named(s).unwrap()).unwrap();
    assert!(load(d.clone(), &pack(&old)).is_ok());
    old.world.region_loc.pop();
    assert!(load(d, &pack(&old)).unwrap_err().contains("another map of the world"));
}

#[test]
fn a_text_key_is_written_once() {
    let home = GameData::locate();
    for root in [home.join("i18n"), home.join("../client/i18n")] {
        for lang in ["pl", "en"] {
            let mut seen: std::collections::BTreeMap<String, String> = Default::default();
            let mut twice = vec![];
            for f in std::fs::read_dir(root.join(lang)).unwrap().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|x| x == "json")) {
                let name = f.file_name().unwrap().to_string_lossy().into_owned();
                let all: std::collections::BTreeMap<String, serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
                for k in all.into_keys() { if let Some(other) = seen.insert(k.clone(), name.clone()) { twice.push(format!("{lang} {k}: {other}, {name}")); } }
            }
            assert!(twice.is_empty(), "{twice:#?}");
        }
    }
}
