use crate::steer;
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

pub const WARN: f64 = 0.15;
pub const PRESS: f64 = 0.5;
pub const RELIEF: f64 = 0.75;
pub const RESIGN: f64 = 1.05;
const CALM: f64 = 0.93;
const KEPT: usize = 80;

fn hurt(w: &mut World, c: CountryId, who: PersonId, by: f64) { *w.country_mut(c).politics.cabinet.strain.entry(who).or_default() += by.max(0.0); }
fn sore(w: &World, who: PersonId) -> f64 { let t = &w.person(who).traits; 1.25 - 0.7 * t.loyalty + 0.3 * (t.ambition - 0.5) }

fn protest(w: &mut World, c: CountryId, p: Protest, event: Option<(&str, f64, bool)>) {
    let b = &mut w.country_mut(c).politics.cabinet;
    b.protests.push(p.clone());
    if b.protests.len() > KEPT { b.protests.remove(0); }
    let Some((key, weight, open)) = event else { return };
    let e = Event::new(key, weight).country(c).entity(E::Person(p.who)).args(args! {"country" => E::Country(c), "who" => E::Person(p.who), "field" => format!("#cabinet.field.{}", p.field)});
    w.emit(if open { e } else { e.secret(vec![c]) });
}

fn warn(w: &mut World, c: CountryId, who: PersonId, field: &str, lever: &str, expect: BTreeMap<String, f64>) {
    let date = w.date;
    let x = w.person(who);
    let b = &w.country(c).politics.cabinet;
    if b.strain.get(&who).copied().unwrap_or(0.0) < WARN || x.traits.courage + x.traits.integrity < 0.7 || b.protests.iter().any(|p| p.who == who && p.lever == lever && date.months_since(p.date) < 12) { return; }
    w.person_mut(who).memories.push(Memory::new(date, E::Country(c), -0.08, "memory.overruled"));
    protest(w, c, Protest { date, field: field.into(), who, kind: "warn".into(), lever: lever.into(), expect }, Some(("cabinet.warns", 24.0, false)));
}

pub fn judged(w: &mut World, ctx: &Ctx, c: CountryId, field: &str, cmd: &Command, ops: &[LawOp], keys: &[String]) {
    let Some(who) = steer::holder(w, c, field) else { return };
    let x = w.person(who);
    let mut expect = BTreeMap::new();
    let against = if ops.is_empty() {
        let side = steer::warmth(&cmd.action);
        steer::target(ctx.data, &cmd.params).map_or(0.0, |t| -side * 0.6 * x.opinion_of(t))
    } else {
        let v = ni_politics::ideology(w, ctx.data, c, ops, &x.views, x.party);
        let money = -ni_politics::laws::fiscal(w.country(c), ctx.data, ops) * 12.0;
        expect.insert("ideology".to_string(), v);
        expect.insert("wealth".to_string(), money);
        -v - if field == "finance" { money.min(0.0) } else { 0.0 }
    };
    if against <= 0.02 { return; }
    let by = 0.9 * against * sore(w, who);
    hurt(w, c, who, by.min(0.35));
    warn(w, c, who, field, &keys[0], expect);
}

pub fn object(w: &mut World, _: &Ctx, c: CountryId, cmd: &Command) -> Result<(), String> {
    let who: PersonId = serde_json::from_value(cmd.params["who"].clone()).map_err(|e| e.to_string())?;
    let (field, lever) = (cmd.str("field")?.to_string(), cmd.str("lever")?.to_string());
    let by = 0.12 * cmd.num("weight")?.min(1.5) * sore(w, who);
    hurt(w, c, who, by);
    warn(w, c, who, &field, &lever, serde_json::from_value(cmd.params["value"].clone()).unwrap_or_default());
    Ok(())
}

pub fn refused(w: &mut World, _: &Ctx, c: CountryId, m: &Referral) {
    if m.kind != "option" { return; }
    let Some(who) = m.who.filter(|p| w.person(*p).active()) else { return };
    let by = 0.14 * sore(w, who);
    hurt(w, c, who, by);
    let date = w.date;
    w.person_mut(who).memories.push(Memory::new(date, E::Country(c), -0.05, "memory.overruled"));
}

pub fn month(w: &mut World, _: &Ctx, c: CountryId) {
    let date = w.date;
    let posts: Vec<(&'static str, Office, PersonId)> = FIELDS.iter().filter_map(|(f, o)| steer::holder(w, c, f).map(|p| (*f, *o, p))).collect();
    let b = &mut w.country_mut(c).politics.cabinet;
    b.strain.retain(|p, v| { *v = (*v * CALM).min(1.6); *v > 0.01 && posts.iter().any(|x| x.2 == *p) });
    for (field, office, who) in posts {
        let b = &w.country(c).politics.cabinet;
        let s = b.strain.get(&who).copied().unwrap_or(0.0);
        if s < PRESS { continue; }
        let t = w.person(who).traits;
        let args = args! {"country" => E::Country(c), "who" => E::Person(who), "office" => format!("#office.{}", office.id())};
        let asked = b.matters.iter().any(|m| m.kind == "relief" && m.who == Some(who) && (m.state == ReferralState::Open || m.closed.is_some_and(|d| date.months_since(d) < 12)));
        if s > RESIGN && t.courage + t.ambition > 0.9 {
            ni_politics::step_down(w, c, office);
            w.person_mut(who).memories.push(Memory::new(date, E::Country(c), -0.3, "memory.overruled"));
            protest(w, c, Protest { date, field: field.into(), who, kind: "resign".into(), lever: String::new(), expect: BTreeMap::new() }, None);
            w.emit(Event::new("cabinet.resigned", 46.0).country(c).entity(E::Person(who)).args(args));
            w.country_mut(c).politics.cabinet.strain.remove(&who);
        } else if s > RELIEF && t.integrity >= 0.45 && !asked {
            let b = &mut w.country_mut(c).politics.cabinet;
            let id = b.next;
            b.next += 1;
            b.matters.push(Referral {
                id, kind: "relief".into(), field: field.into(), who: Some(who), made: date, due: date.plus(1 + b.pace.clamp(2, 12)), action: "politics.dismiss".into(), params: json!({"office": office.id()}), key: "cabinet.relief".into(), args,
                value: BTreeMap::new(), why: vec!["relief".into()], cost: Cost::default(), grave: false, go: t.loyalty < 0.5, levers: vec![format!("office:{}", office.id())], state: ReferralState::Open, closed: None,
            });
            protest(w, c, Protest { date, field: field.into(), who, kind: "relief".into(), lever: String::new(), expect: BTreeMap::new() }, Some(("cabinet.relief_asked", 40.0, false)));
        } else if t.integrity < 0.5 && t.loyalty < 0.6 && !b.protests.iter().any(|p| p.who == who && p.kind == "press" && date.months_since(p.date) < 12) {
            let co = w.country_mut(c);
            co.services.pressure.scandal = (co.services.pressure.scandal + 0.03).min(1.0);
            if let Some(v) = co.politics.cabinet.strain.get_mut(&who) { *v -= 0.2; }
            protest(w, c, Protest { date, field: field.into(), who, kind: "press".into(), lever: String::new(), expect: BTreeMap::new() }, Some(("cabinet.leak", 36.0, true)));
        }
    }
}
