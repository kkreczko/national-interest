use crate::{rules::{Rules, rules}, steer};
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;


fn hurt(w: &mut World, c: CountryId, who: PersonId, by: f64) { *w.country_mut(c).politics.cabinet.strain.entry(who).or_default() += by.max(0.0); }
fn sore(rule: &Rules, w: &World, who: PersonId) -> f64 { let t = &w.person(who).traits; rule.minds.sore[0] - rule.minds.sore[1] * t.loyalty + rule.minds.sore[2] * (t.ambition - rule.minds.sore[3]) }

fn protest(rule: &Rules, w: &mut World, c: CountryId, p: Protest, event: Option<(&str, f64, bool)>) {
    let b = &mut w.country_mut(c).politics.cabinet;
    b.protests.push(p.clone());
    if b.protests.len() > rule.minds.kept { b.protests.remove(0); }
    let Some((key, weight, open)) = event else { return };
    let e = Event::new(key, weight).country(c).entity(E::Person(p.who)).args(args! {"country" => E::Country(c), "who" => E::Person(p.who), "field" => format!("#cabinet.field.{}", p.field)});
    w.emit(if open { e } else { e.secret(vec![c]) });
}

fn warn(rule: &Rules, w: &mut World, c: CountryId, who: PersonId, field: &str, lever: &str, expect: BTreeMap<String, f64>) {
    let date = w.date;
    let x = w.person(who);
    let b = &w.country(c).politics.cabinet;
    if b.strain.get(&who).copied().unwrap_or(0.0) < rule.minds.warn || x.traits.courage + x.traits.integrity < rule.minds.outspoken || b.protests.iter().any(|p| p.who == who && p.lever == lever && date.months_since(p.date) < rule.minds.again) { return; }
    w.person_mut(who).memories.push(Memory::new(date, E::Country(c), rule.minds.memory_warned, "memory.overruled"));
    protest(rule, w, c, Protest { date, field: field.into(), who, kind: "warn".into(), lever: lever.into(), expect }, Some(("cabinet.warns", rule.minds.news_warn, false)));
}

pub fn judged(w: &mut World, ctx: &Ctx, c: CountryId, field: &str, cmd: &Command, ops: &[LawOp], keys: &[String]) {
    let rule = rules(ctx.data);
    let Some(who) = steer::holder(w, c, field) else { return };
    let x = w.person(who);
    let mut expect = BTreeMap::new();
    let against = if ops.is_empty() {
        let side = steer::warmth(&cmd.action);
        steer::target(ctx.data, &cmd.params).map_or(0.0, |t| -side * rule.minds.taste * x.opinion_of(t))
    } else {
        let v = ni_politics::ideology(w, ctx.data, c, ops, &x.views, x.party);
        let money = -ni_politics::laws::fiscal(w.country(c), ctx.data, ops) * rule.minds.budget;
        expect.insert("ideology".to_string(), v);
        expect.insert("wealth".to_string(), money);
        -v - if field == "finance" { money.min(0.0) } else { 0.0 }
    };
    if against <= rule.minds.trifle { return; }
    let by = rule.minds.hurt_act * against * sore(rule, w, who);
    hurt(w, c, who, by.min(rule.minds.hurt_most));
    warn(rule, w, c, who, field, &keys[0], expect);
}

pub fn object(w: &mut World, ctx: &Ctx, c: CountryId, cmd: &Command) -> Result<(), String> {
    let rule = rules(ctx.data);
    let who: PersonId = serde_json::from_value(cmd.params["who"].clone()).map_err(|e| e.to_string())?;
    let (field, lever) = (cmd.str("field")?.to_string(), cmd.str("lever")?.to_string());
    let by = rule.minds.hurt_barred * cmd.num("weight")?.min(rule.minds.barred_most) * sore(rule, w, who);
    hurt(w, c, who, by);
    warn(rule, w, c, who, &field, &lever, serde_json::from_value(cmd.params["value"].clone()).unwrap_or_default());
    Ok(())
}

pub fn refusal(rule: &Rules, w: &World, who: PersonId) -> f64 { (rule.minds.hurt_refused * sore(rule, w, who)).max(0.0) }
pub fn refused(w: &mut World, ctx: &Ctx, c: CountryId, m: &Referral) {
    let rule = rules(ctx.data);
    if m.kind != "option" { return; }
    let Some(who) = m.who.filter(|p| w.person(*p).active()) else { return };
    let by = refusal(rule, w, who);
    hurt(w, c, who, by);
    let date = w.date;
    w.person_mut(who).memories.push(Memory::new(date, E::Country(c), rule.minds.memory_refused, "memory.overruled"));
}

pub fn month(w: &mut World, ctx: &Ctx, c: CountryId) {
    let rule = rules(ctx.data);
    let date = w.date;
    let posts: Vec<(&'static str, Office, PersonId)> = FIELDS.iter().filter_map(|(f, o)| steer::holder(w, c, f).map(|p| (*f, *o, p))).collect();
    let b = &mut w.country_mut(c).politics.cabinet;
    b.strain.retain(|p, v| { *v = (*v * rule.minds.calm).min(rule.minds.strain_most); *v > rule.minds.strain_gone && posts.iter().any(|x| x.2 == *p) });
    for (field, office, who) in posts {
        let b = &w.country(c).politics.cabinet;
        let s = b.strain.get(&who).copied().unwrap_or(0.0);
        if s < rule.minds.press { continue; }
        let t = w.person(who).traits;
        let args = args! {"country" => E::Country(c), "who" => E::Person(who), "office" => format!("#office.{}", office.id())};
        let asked = b.matters.iter().any(|m| m.kind == "relief" && m.who == Some(who) && (m.state == ReferralState::Open || m.closed.is_some_and(|d| date.months_since(d) < rule.minds.again)));
        if s > rule.minds.resign && t.courage + t.ambition > rule.minds.leaver {
            ni_politics::step_down(w, c, office);
            w.person_mut(who).memories.push(Memory::new(date, E::Country(c), rule.minds.memory_left, "memory.overruled"));
            protest(rule, w, c, Protest { date, field: field.into(), who, kind: "resign".into(), lever: String::new(), expect: BTreeMap::new() }, None);
            w.emit(Event::new("cabinet.resigned", rule.minds.news_resign).country(c).entity(E::Person(who)).args(args));
            w.country_mut(c).politics.cabinet.strain.remove(&who);
        } else if s > rule.minds.relief && t.integrity >= rule.minds.asks_honest && !asked {
            let b = &mut w.country_mut(c).politics.cabinet;
            let id = b.next;
            b.next += 1;
            b.matters.push(Referral {
                id, kind: "relief".into(), field: field.into(), who: Some(who), made: date, due: date.plus(1 + b.pace.clamp(rule.desk.answer[0], rule.desk.answer[1])), action: "politics.dismiss".into(), params: json!({"office": office.id()}), key: "cabinet.relief".into(), args,
                value: BTreeMap::new(), why: vec!["relief".into()], cost: Cost::default(), grave: false, go: t.loyalty < rule.minds.goes_loyal, levers: vec![format!("office:{}", office.id())], missed: BTreeMap::new(), state: ReferralState::Open, closed: None,
            });
            protest(rule, w, c, Protest { date, field: field.into(), who, kind: "relief".into(), lever: String::new(), expect: BTreeMap::new() }, Some(("cabinet.relief_asked", rule.minds.news_relief, false)));
        } else if t.integrity < rule.minds.leak[0] && t.loyalty < rule.minds.leak[1] && !b.protests.iter().any(|p| p.who == who && p.kind == "press" && date.months_since(p.date) < rule.minds.again) {
            let co = w.country_mut(c);
            co.services.pressure.scandal = (co.services.pressure.scandal + rule.minds.leak_scandal).min(1.0);
            if let Some(v) = co.politics.cabinet.strain.get_mut(&who) { *v -= rule.minds.leak_relief; }
            protest(rule, w, c, Protest { date, field: field.into(), who, kind: "press".into(), lever: String::new(), expect: BTreeMap::new() }, Some(("cabinet.leak", rule.minds.news_leak, true)));
        }
    }
}
