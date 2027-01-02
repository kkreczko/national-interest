use crate::{cards::Desk, game::{Game, Mode}, office};
use ni_core::prelude::*;
use ni_politics::{elections, goals, government, mandate, tenure};
use serde::Deserialize;

#[derive(Clone, Deserialize)]
pub struct Rules { standing: f64, election: i32, pledge: i32, known: i32, shown: usize }
impl Rules { pub fn of(d: &GameData) -> &Rules { d.table(|d| d.extra("guide/alerts.json").and_then(|v| serde_json::from_value(v).ok()).expect("data/guide/alerts.json does not hold the rules of alerts")) } }

pub const KINDS: [&str; 15] = ["deficit_over", "deficit_path", "deficit_new", "office", "bill_sign", "bill_lost", "motion", "partner", "election", "pledge", "war", "war_near", "ultimatum", "ours", "warning"];

struct Alert { id: String, kind: &'static str, weight: f64, args: Args, page: &'static str, item: String }

fn nears(months: i32, horizon: i32) -> f64 { 1.0 - f64::from(months.max(0)) / f64::from(horizon.max(1) + 1) }

fn find(g: &Game, c: CountryId, since: Option<Date>, lang: &str) -> Vec<Alert> {
    let (w, d) = (&g.engine.world, &g.engine.data);
    let rule = Rules::of(d);
    let co = w.country(c);
    let p = &co.politics;
    let mut out: Vec<Alert> = vec![];
    let mut put = |id: String, kind: &'static str, weight: f64, args: Args, page: &'static str, item: String| out.push(Alert { id, kind, weight: weight.clamp(0.0, 1.0), args, page, item });
    let ahead = |x: Date| x.months_since(w.date).max(0);
    let percent = |x: f64| format!("{:.1}%", 100.0 * x).replace('.', if lang == "pl" { "," } else { "." });

    let law = ni_economy::procedure::rules(d);
    let deficit = ni_economy::procedure::deficit(co);
    if let Some(x) = co.econ.x.fiscal.procedure.as_ref() {
        let months = ahead(x.due);
        let args = args! {"gap" => percent(x.gap), "room" => percent(law.over), "deficit" => percent(deficit), "limit" => percent(law.deficit), "months" => months};
        if x.gap > law.over { put("deficit".into(), "deficit_over", 1.0, args, "budget/revenue", "procedure_gap".into()); }
        else if x.gap > 0.0 { put("deficit".into(), "deficit_path", x.gap / law.over, args, "budget/revenue", "procedure_gap".into()); }
    } else if ni_economy::procedure::member(co) && deficit > law.deficit {
        put("deficit".into(), "deficit_new", rule.standing, args! {"deficit" => percent(deficit), "limit" => percent(law.deficit)}, "budget/revenue", "balance_gdp".into());
    }

    for o in Office::CABINET.into_iter().filter(|o| government::valid(w, c, p.holder(*o)).is_none()) {
        if p.forming.is_some() { break; }
        put(format!("office:{}", o.id()), "office", rule.standing, args! {"office" => format!("#office.{}", o.id())}, "cabinet/government", format!("office:{}", o.id()));
    }

    for b in p.bills.iter().filter(|b| b.stage == BillStage::Debate && b.government > 0.5) {
        let months = ahead(b.vote_on);
        let args = args! {"title" => b.title.clone(), "months" => months};
        if b.path.waited && b.path.step == Step::Signature { put(format!("bill:{}", b.id), "bill_sign", nears(months, rule.pledge), args, "law/bills", format!("bill:{}", b.id)); continue; }
        let ctx = g.engine.ctx();
        let f = ni_politics::chance(w, &ctx, c, b);
        if !f.0 { let mut args = args; args.insert("yes".into(), json!(f.1)); args.insert("needed".into(), json!(f.2)); put(format!("bill:{}", b.id), "bill_lost", nears(months, rule.pledge), args, "law/bills", format!("bill:{}", b.id)); }
    }

    if let Some(m) = &p.tenure.motion { let months = ahead(m.due); put("motion".into(), "motion", nears(months, rule.pledge), args! {"what" => format!("#motion.{}", m.kind.id()), "months" => months}, "cabinet/majority", "motion".into()); }
    if tenure::runs(p) && p.forming.is_none() {
        let rival = tenure::rival(p, &tenure::book(d).w).map(|x| x.1);
        for i in p.government.coalition.iter().skip(1).copied() {
            let x = tenure::case(w, d, c, i, rival.as_deref());
            if x.value > 0.0 { put(format!("partner:{i}"), "partner", rule.standing, args! {"party" => EntityRef::Party(c, i), "why" => format!("#{}", x.main())}, "cabinet/majority", EntityRef::Party(c, i).to_string()); }
        }
    }
    if let Some(n) = p.next_election.map(ahead).filter(|n| *n <= rule.election && p.regime.democratic() && !elections::held_back(w, d, c)) { put("election".into(), "election", nears(n, rule.election), args! {"months" => n}, "law/elections", "next_election".into()); }
    let under_way = |x: &PledgeKind| match x {
        PledgeKind::Law { ops } => p.bills.iter().any(|b| b.stage == BillStage::Debate && matches!(mandate::bearing(co, d, ops, &b.ops), Some(mandate::Bearing::Keeps))),
        PledgeKind::Figure { figure, value, .. } => office::figure(&g.engine, c, figure).is_some_and(|now| goals::met(d, figure, now, *value)),
        _ => false,
    };
    for (k, x) in p.pledges.iter().enumerate().filter(|x| x.1.kept.is_none() && ahead(x.1.due) <= rule.pledge && !under_way(&x.1.what)) {
        let to = match (x.to, x.who) { (_, Some(q)) => json!(EntityRef::Person(q)), (Some(i), _) => json!(EntityRef::Party(c, i)), _ => json!("#why.voters") };
        put(format!("pledge:{k}"), "pledge", nears(ahead(x.due), rule.pledge), args! {"what" => ni_politics::pledge_text(w, d, lang, c, &x.what).trim_end_matches('.'), "to" => to, "months" => ahead(x.due)}, if x.who.is_some() { "cabinet/pledges" } else { "guide/goals" }, format!("pledge:{k}"));
    }

    let sides = |x: &War, c: CountryId| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c));
    for (k, x) in w.wars.iter().enumerate().filter(|x| sides(x.1, c)) {
        let foe = if x.attackers.contains(&c) { x.defenders.first() } else { x.attackers.first() };
        put(format!("war:{k}"), "war", 1.0, args! {"country" => foe.map(|f| EntityRef::Country(*f))}, "military/wars", format!("war:{k}"));
    }
    let near = w.neighbours(c);
    for (k, x) in w.wars.iter().enumerate().filter(|x| !sides(x.1, c)) {
        let (Some(next), Some(one), Some(other)) = (near.iter().find(|n| sides(x, **n)), x.attackers.first(), x.defenders.first()) else { continue };
        let old = w.date.months_since(since.map_or(x.since, |s| s.max(x.since)));
        if old > rule.known { continue; }
        put(format!("war_near:{k}"), "war_near", rule.standing * nears(old, rule.known), args! {"country" => EntityRef::Country(*one), "other" => EntityRef::Country(*other)}, "foreign/relations", EntityRef::Country(*next).to_string());
    }
    for t in w.diplomacy.threats.iter().filter(|t| !t.resolved && (t.to == c || t.from == c)) {
        let (kind, other): (&'static str, CountryId) = if t.to == c { ("ultimatum", t.from) } else { ("ours", t.to) };
        let months = ahead(t.deadline);
        put(format!("threat:{}", t.id), kind, nears(months, rule.pledge), args! {"country" => EntityRef::Country(other), "months" => months}, "foreign/offers", format!("threat:{}", t.id));
    }

    for x in w.late().diplomacy.warnings.iter().filter(|x| x.by == c && x.band > 0 && w.date.months_since(x.fresh) <= 1) {
        put(format!("warning:{}:{}", x.about.0, x.kind.id()), "warning", x.level * x.sure, args! {"country" => EntityRef::Country(x.about), "what" => ni_nations::warn::say(w, d, x, lang)}, "intel/warnings", EntityRef::Country(x.about).to_string());
    }
    out.sort_by(|a, b| b.weight.total_cmp(&a.weight).then(a.id.cmp(&b.id)));
    let mut seen: std::collections::BTreeMap<&str, usize> = Default::default();
    out.retain(|a| { let n = seen.entry(a.kind).or_default(); *n += 1; *n <= rule.shown });
    out
}

pub fn read(g: &Game, v: Viewer, c: CountryId, since: Option<Date>, lang: &str) -> Value {
    if g.meta.mode != Mode::Play { return json!({"alerts": []}); }
    let (w, d) = (&g.engine.world, &g.engine.data);
    let desk = Desk { g, v, lang, months: 12 };
    let say = |a: &Alert, part: &str| { let k = format!("guide.alert.{}{part}", a.kind); if d.has_text(&k) { w.render(d, lang, &k, &a.args) } else { desk.t(&k) } };
    let mut list = find(g, c, since, lang);
    for a in &mut list {
        let Some(n) = a.args.get("months").and_then(Value::as_i64) else { continue };
        let when = d.text(lang, match n { 0 => "guide.when.now", 1 => "guide.when.next", _ => "guide.when.later" }).replace("{n}", &n.to_string());
        a.args.insert("when".into(), json!(when));
    }
    json!({"alerts": list.iter().map(|a| json!({"id": a.id, "kind": a.kind, "weight": a.weight, "title": say(a, ""), "text": say(a, ".about"), "open": {"page": a.page, "item": a.item}})).collect::<Vec<_>>()})
}
