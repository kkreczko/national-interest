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
    fn actions(&self) -> Vec<ActionDef> { vec![action("pulse.law", "test", false, vec![param("ops", ParamKind::Law)])] }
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
    let pl = d.find_country("POL").unwrap();
    let before = (e.world.country(pl).policies.clone(), e.world.country(pl).measures.len());
    let ops = json!([{"op":"set_policy","policy":"audit_large","value":9.0},{"op":"embargo","country":"ARG","good":"natural_gas","on":true},{"op":"tariff","country":null,"good":"steel","rate":0.25}]);
    let out = e.execute(Command::new(pl, Source::Player, "pulse.law", json!({"ops": ops}))).unwrap();
    assert_eq!(e.world.country(pl).policy(d.policy("audit_large")), 1.0, "value clamped to the range");
    assert_eq!(e.world.country(pl).measures.len(), before.1 + 2);
    assert_eq!(e.world.country(pl).politics.capital, 20.0);
    let undo = Command::new(pl, Source::Player, "pulse.law", json!({"ops": out.data}));
    assert!(e.execute(undo.clone()).unwrap_err().contains("capital"));
    e.execute(Command { source: Source::Editor, ..undo }).unwrap();
    assert_eq!((e.world.country(pl).policies.clone(), e.world.country(pl).measures.len()), before);
    assert!(e.world.settings.edited);
    assert!(e.execute(Command::new(pl, Source::Player, "pulse.law", json!({"ops":[{"op":"embargo","country":"XXX","good":null,"on":true}]}))).is_err());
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
