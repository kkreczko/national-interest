use ni_core::prelude::*;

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
    offer(e, id("UKR"), c, OfferKind::Treaty { treaty: TreatyKind::DefensePact, secret: false });
    threat(e, rival, c, "tribute", "sanctions", json!({"share": 0.005}));
    let l = e.world.chief(c).expect("a leader");
    let firm = e.world.country(c).firms[0].id;
    let (since, by) = (e.world.date, minister);
    e.world.interest.offers.push(Approach { id: 990, country: c, to: l, from: EntityRef::Firm(firm), by, what: "contract".into(), matter: String::new(), firm: Some(firm), amount: 2.0, gain: 40.0, since, until: since.plus(2), talk: None });
}
