#![allow(dead_code)]
use ni_core::{model::{climate::*, conflict::*}, prelude::*};

fn raise(e: &mut Engine, c: CountryId, kind: &str, by: EntityRef, who: Option<PersonId>, args: Args, change: impl Fn(&mut Petition)) {
    let now = e.world.date;
    let mut p = Petition::new(kind, by, who, args);
    change(&mut p);
    e.world.country_mut(c).politics.audience.raise(now, 3, p);
}
fn offer(e: &mut Engine, from: CountryId, to: CountryId, what: OfferKind) {
    let d = &mut e.world.diplomacy;
    let id = d.next_id;
    d.next_id += 1;
    let until = e.world.date.plus(3);
    d.offers.push(Offer { id, from, to, what, until });
}
fn threat(e: &mut Engine, from: CountryId, to: CountryId, demand: &str, action: &str, params: Value) {
    let d = &mut e.world.diplomacy;
    let id = d.next_id;
    d.next_id += 1;
    let now = e.world.date;
    d.threats.push(Threat { id, from, to, demand: demand.into(), action: action.into(), params, made: now, deadline: now.plus(3), nuclear: false, believed: 0.5, resolved: false, shown: 0.0, raised: false, why: vec![("why.demand.money".into(), 0.4)], defied: false });
}

pub fn full(e: &mut Engine, c: CountryId) {
    let data = e.data.clone();
    let id = |k: &str| data.find_country(k).expect("country");
    let p = &e.world.country(c).politics;
    let lead = p.government.coalition[0];
    let i = (0..p.parties.len() as u8).filter(|i| *i != lead && p.parties[*i as usize].seats > 0).max_by_key(|i| p.parties[*i as usize].seats).expect("a partner");
    let head = p.parties[i as usize].leader;
    let (chief, home) = (p.holder(Office::ArmyChief).expect("a commander"), EntityRef::Country(c));
    let minister = p.holder(Office::Finance).expect("a minister");
    let leader = p.leader();
    if !p.government.coalition.contains(&i) { e.world.country_mut(c).politics.government.coalition.push(i); }
    let wage = e.world.country(c).policy(data.policy("minimum_wage"));
    let ops = vec![LawOp::SetPolicy { policy: "minimum_wage".into(), value: wage + 0.05 }];
    let party = EntityRef::Party(c, i);
    let two = vec![ops[0].clone(), LawOp::SetPolicy { policy: "corporate_tax".into(), value: 0.25 }];
    raise(e, c, "coalition", party, head, args! {"party" => party, "title" => "x"}, |p| { p.ops = two.clone(); p.why.push(("call.why.sour".into(), args! {"n" => 12})); });
    let group = EntityRef::Group(c, GroupKind::Workers.i() as u8);
    e.world.country_mut(c).society.strikes = 0.3;
    raise(e, c, "strike", group, None, args! {"group" => group, "title" => "x"}, |p| { p.ops = ops.clone(); p.why.push(("call.why.strikes".into(), args! {"n" => 30})); });
    raise(e, c, "congress", EntityRef::Party(c, lead), Some(minister), args! {"party" => EntityRef::Party(c, lead), "who" => EntityRef::Person(minister), "course" => "#call.course.0.up"}, |p| { p.amount = 0.3; p.why.push(("call.why.faction".into(), args! {"n" => 30})); });
    e.world.person_mut(minister).party = Some(lead);
    raise(e, c, "resign", EntityRef::Person(minister), Some(minister), args! {"who" => EntityRef::Person(minister), "office" => "#office.finance"}, |p| p.why.push(("call.why.no_trust".into(), args! {"who" => EntityRef::Person(leader)})));
    let rival = id("RUS");
    raise(e, c, "guard", EntityRef::Person(chief), Some(chief), args! {"who" => EntityRef::Person(chief), "rival" => EntityRef::Country(rival)}, |p| { p.about = Some(EntityRef::Country(rival)); p.why.push(("call.why.ready".into(), args! {"n" => 40})); });
    let _ = home;
    offer(e, id("DEU"), c, OfferKind::Contract { good: data.find_good("copper").unwrap_or(GoodId(0)), weekly: 20.0, price: 0.9, months: 24, sell: true });
    offer(e, id("UKR"), c, OfferKind::Treaty { treaty: TreatyKind::DefensePact, secret: false, scope: None });
    threat(e, rival, c, "tribute", "sanctions", json!({"share": 0.005}));
    let l = e.world.chief(c).expect("a leader");
    let firm = e.world.country(c).firms[0].id;
    let (since, by) = (e.world.date, minister);
    e.world.interest.offers.push(Approach { id: 990, country: c, to: l, from: EntityRef::Firm(firm), by, what: "contract".into(), matter: String::new(), firm: Some(firm), amount: 2.0, gain: 40.0, since, until: since.plus(2), talk: None });
}

pub fn flood(e: &mut Engine, c: CountryId, force: f64) -> u32 {
    let d = e.data.clone();
    let r = e.world.country(c).regions[0].id;
    let now = e.world.date;
    let st = ni_climate::stat(&d);
    let toll = ni_climate::loss::toll(DisasterKind::Flood, force, 1.0, &st.zones[r.i()], &ni_climate::disaster::place(&e.world, &d, r, 0.0));
    let i = ni_climate::disaster::open(&mut e.world, c, DisasterKind::Flood, r, now, None);
    ni_climate::disaster::strike(&mut e.world, i, r, force, toll, 0.0);
    let n = ni_climate::disaster::need(&e.world, &e.world.climate.disasters[i]);
    e.world.climate.disasters[i].need = n;
    e.world.climate.disasters[i].id
}
pub fn heat(e: &mut Engine, c: CountryId, v: f64) { let g = &mut e.world.country_mut(c).regions[1]; g.unrest = v; g.sparks = vec![0.1, 0.05, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]; }

pub fn all(e: &mut Engine, c: CountryId) {
    let data = e.data.clone();
    let id = |k: &str| data.find_country(k).expect("country");
    let g = flood(e, c, 3.5);
    let (de, cz, ru) = (id("DEU"), id("CZE"), id("RUS"));
    let now = e.world.date;
    let x = e.world.climate.disasters.iter_mut().find(|x| x.id == g).unwrap();
    x.dead = x.dead.max(240.0);
    for (from, amount) in [(de, 30.0), (cz, 400.0), (ru, 900.0)] { x.offers.push(AidOffer { from, amount, date: now, accepted: None }); }
    heat(e, c, 0.5);
    e.world.country_mut(c).society.refuge.hosted.push((id("UKR"), 900.0));
    e.world.country_mut(c).society.refuge.strain = 0.5;
    e.world.country_mut(c).regions[2].damage = 0.2;
    let r = e.world.country(c).regions.iter().max_by(|a, b| a.pop.total().total_cmp(&b.pop.total())).unwrap().id;
    e.world.climate.warnings.push(Warning { region: r, kind: DisasterKind::Flood, chance: 0.6, force: 3.5, date: now });
    let co = e.world.country_mut(c);
    let (bank, gov) = (co.econ.bank, co.econ.gov);
    let held = co.econ.ledger.balance(bank);
    co.econ.ledger.pay(bank, gov, held, Flow::CorporateTax);
    co.econ.bank_equity = 0.0;
    co.econ.x.panic = 0.5;
    co.econ.x.weak_bank = 1;
    let g = data.find_good("natural_gas").or(data.find_good("gas")).expect("a good").i();
    co.econ.x.fill[g] = 0.7;
    co.econ.reserves[g] = co.econ.x.dem[g] * 4.0;
    co.econ.x.cur.threat = 0.4;
    let y = co.econ.m.gdp;
    let (i, acc) = co.firms.iter().enumerate().filter(|(_, f)| f.revenue_y > 0.002 * y && data.industries[f.industry.i()].sector != "public").max_by(|a, b| a.1.workers.total_cmp(&b.1.workers)).map(|(i, f)| (i, f.acc)).expect("a large firm");
    let cash = co.econ.ledger.balance(acc);
    let spare = (cash - co.firms[i].revenue_y / 100.0).max(0.0);
    co.econ.ledger.pay(acc, gov, spare, Flow::CorporateTax);
    co.firms[i].profit_y = -0.05 * co.firms[i].revenue_y;
    let m = co.politics.holder(Office::Finance).expect("a minister");
    e.world.person_mut(m).secrets.push(Secret { key: "embezzlement".into(), args: Args::new(), severity: 0.6, known_by: vec![], public: true, fake: false });
    let places: Vec<RegionId> = e.world.country(c).regions.iter().skip(4).take(2).map(|r| r.id).collect();
    let cause = e.world.cause(None, "cause.conflict.border", args! {"from" => EntityRef::Country(c), "to" => EntityRef::Country(ru)}, false);
    let systems = ni_server::systems();
    let ctx = Ctx { data: &data, systems: &systems, seed: 1, tick: 1 };
    ni_conflict::god::raise(&mut e.world, &ctx, Band::Insurgency, &places, 9000.0, None, cause).expect("rebels");
    for m in &mut e.world.conflict.movements { m.recent = [300.0, 400.0, 100.0]; m.dead = [3000.0, 2000.0, 100.0]; m.held = m.held.max(0.05); }
    let quarrel = Quarrel { by: c, holder: ru, region: Some(r), kind: "land".into(), heat: 0.5, strain: 0.5, clashes: 3, dead: 40.0, year: 40.0, last: Some(now), opened: Some(now), ..Default::default() };
    e.world.conflict.disputes.push(quarrel);
}

pub fn inquiries(e: &mut Engine, c: CountryId) {
    let now = e.world.date;
    let p = &e.world.country(c).politics;
    let (chief, suspect, other) = (e.world.chief(c).expect("a leader"), p.holder(Office::Finance).expect("a minister"), p.holder(Office::Economy).expect("a minister"));
    let sitting = |id: u32, subject: PersonId, phase: &str, heard: Value, demand: Option<Date>| -> Commission {
        serde_json::from_value(json!({"id": id, "kind": "corruption", "forum": "parliament", "phase": phase, "subject": subject, "cause": null, "event": null, "by": null, "minority": false, "votes": [240, 200], "chair": null, "members": [], "seats": [],
            "opened": now.plus(-4), "due": now.plus(4), "ended": null, "gravity": 0.6, "truth": 0.8, "proof": 0.4, "smear": 0.0, "hearings": heard, "demand": demand})).expect("a commission")
    };
    let called = sitting(900, suspect, "hearings", json!([{"person": chief, "date": now, "reply": "called"}]), None);
    let judged = sitting(901, other, "reported", json!([]), Some(now.plus(2)));
    e.world.country_mut(c).politics.powers.commissions.extend([called, judged]);
}

pub fn plague(e: &mut Engine, c: CountryId) {
    let data = e.data.clone();
    let r = e.world.country(c).regions[0].id;
    let i = ni_society::plague::unleash(&mut e.world, &data, "influenza", r).expect("a plague");
    let now = e.world.date;
    let g = &mut e.world.plagues.list[i];
    g.known = Some(now);
    g.lethal = g.lethal.iter().map(|x| x.max(0.02)).collect();
    let q = &mut e.world.country_mut(c).society.response;
    (q.before, q.cases, q.dead, q.load) = (20.0, 60.0, 0.9, 0.7);
}
