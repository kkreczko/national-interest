use crate::fields;
use ni_core::prelude::*;

fn land(data: &GameData, k: &str) -> String { data.find_country(k).map_or_else(|| k.to_string(), |c| data.countries[c.i()].iso3.clone()) }
fn any(x: &Option<String>) -> &str { x.as_deref().unwrap_or("*") }

pub fn of_op(data: &GameData, op: &LawOp) -> Vec<String> {
    let whom = |x: &Option<String>| x.as_deref().map_or("*".to_string(), |k| land(data, k));
    vec![match op {
        LawOp::SetPolicy { policy, .. } => format!("policy:{policy}"),
        LawOp::Tariff { country: None, good: None, .. } => return vec!["tariff:*:*".into(), "policy:tariff_general".into()],
        LawOp::Tariff { country, good, .. } => format!("tariff:{}:{}", whom(country), any(good)),
        LawOp::Embargo { country, good, .. } => format!("embargo:{}:{}", land(data, country), any(good)),
        LawOp::ExportBan { good, .. } => format!("export:{good}"),
        LawOp::Border { country, matter, .. } => format!("border:{}:{matter}", whom(country)),
        LawOp::Subsidy { industry, .. } => format!("subsidy:{industry}"),
        LawOp::PriceControl { good, .. } => format!("price:{good}"),
        LawOp::Nationalize { firm, .. } | LawOp::Privatize { firm, .. } => format!("firm:{}", EntityRef::Firm(*firm)),
        LawOp::Program { name, .. } | LawOp::CancelProgram { name } => format!("programme:{name}"),
        LawOp::ChangeRegime { .. } => "regime".into(),
        LawOp::TermLength { .. } => "term".into(),
        LawOp::BanParty { party, .. } => format!("party:{party}"),
        _ => format!("law:{}", ni_politics::subject_key(data, op)),
    }]
}

pub fn offer(w: &World, o: &Offer) -> Vec<String> {
    let k = &w.country(o.from).iso3;
    vec![match &o.what {
        OfferKind::Treaty { treaty, .. } => format!("treaty:{k}:{}", ni_nations::diplomacy::kind_id(*treaty)),
        OfferKind::Contract { good, .. } => format!("contract:{k}:{}", good.0),
        OfferKind::Peace { war, .. } => format!("peace:{war}"),
        OfferKind::CallToArms { war } => format!("call:{war}"),
        OfferKind::Land { regions, .. } => format!("land:{k}:{}", regions.first().map_or(0, |r| r.0)),
        OfferKind::Union { .. } => format!("union:{k}"),
        OfferKind::Truce => format!("trade_talks:{k}"),
    }]
}
pub fn threat(w: &World, t: &Threat) -> Vec<String> { vec![format!("demand:{}:{}", w.country(t.from).iso3, t.demand)] }

pub fn mail(w: &World, c: CountryId) -> Vec<(String, Vec<String>)> {
    let d = &w.diplomacy;
    d.offers.iter().filter(|o| o.to == c).map(|o| (format!("offer:{}", o.id), offer(w, o))).chain(d.threats.iter().filter(|t| t.to == c && !t.resolved).map(|t| (format!("threat:{}", t.id), threat(w, t)))).collect()
}

pub fn of(w: &World, data: &GameData, me: CountryId, action: &str, params: &Value) -> Vec<String> {
    let text = |k: &str| params[k].as_str().unwrap_or_default().to_string();
    let show = |k: &str| match &params[k] { Value::String(s) => s.clone(), Value::Null => "*".into(), v => v.to_string() };
    let id = |k: &str| params[k].as_f64().map_or(0, |x| x as u64);
    let who = |k: &str| land(data, &match text(k).parse() { Ok(EntityRef::Country(c)) => w.country(c).iso3.clone(), _ => text(k) });
    let mailed = |k: String| w.country(me).politics.cabinet.mail.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
    let mut out: Vec<String> = fields::ops_in(params).iter().flat_map(|o| of_op(data, o)).collect();
    let one = match action {
        "politics.hear" => {
            let n = id("petition") as u32;
            if matches!(text("reply").as_str(), "yes" | "part") { if let Some(p) = w.country(me).politics.audience.list.iter().find(|p| p.id == n && !(p.kind == "coalition" && text("reply") == "part")) { out.extend(p.ops.iter().flat_map(|o| of_op(data, o))); } }
            return out;
        }
        "nations.reply" => { let n = id("offer") as u32; out.extend(w.diplomacy.offers.iter().find(|o| o.id == n).map_or_else(|| mailed(format!("offer:{n}")), |o| offer(w, o))); return out; }
        "nations.answer" => { let n = id("threat") as u32; out.extend(w.diplomacy.threats.iter().find(|t| t.id == n).map_or_else(|| mailed(format!("threat:{n}")), |t| threat(w, t))); return out; }
        "nations.treaty" | "nations.end_treaty" => format!("treaty:{}:{}", who("country"), text("kind")),
        "nations.contract" => format!("contract:{}:{}", who("country"), data.find_good(&text("good")).map_or(0, |g| g.0)),
        "nations.sanction" | "nations.lift_sanctions" => format!("sanction:{}", who("country")),
        "nations.trade_answer" | "nations.trade_talks" => format!("trade_talks:{}", who("country")),
        "nations.diplomatic_ties" | "nations.talks" => format!("ties:{}", who("country")),
        "nations.list_person" => format!("listed:{}", text("who")),
        "nations.indict" => format!("charged:{}", text("person")),
        "nations.bloc" => format!("bloc:{}", text("bloc")),
        "nations.bloc_stance" => format!("bloc_stance:{}:{}", text("bloc"), text("topic")),
        "nations.mobilize" => "mobilization".into(),
        "nations.arms" => format!("arms:{}", who("country")),
        "nations.border" => format!("border:{}:{}", who("country"), text("matter")),
        "nations.crossing" => format!("crossing:{}", id("crossing")),
        "nations.transit" => format!("transit:{}", if params["country"].is_null() { "*".into() } else { who("country") }),
        "nations.pipeline" => format!("pipeline:{}", who("country")),
        "nations.closure" => format!("closure:{}:{}", who("country"), text("matter")),
        "nations.recognise" => format!("recognise:{}", who("country")),
        "nations.land_claim" => format!("claim:{}", text("region")),
        "nations.autonomy" => format!("autonomy:{}", text("region")),
        "nations.crisis" => format!("crisis:{}", id("crisis")),
        "nations.dues" => "dues".into(),
        "nations.org" => format!("org:{}", text("body")),
        "nations.regime_policy" => format!("regime_policy:{}", id("regime")),
        "nations.observers" => "observers".into(),
        "nations.inspectors" => "inspectors".into(),
        "nations.peacekeepers" => format!("mission:{}", id("mission")),
        "nations.nuclear_program" => "nuclear".into(),
        "nations.surrender_suspect" => format!("person:{}", text("person")),
        "nations.vote" => format!("vote:{}", id("draft")),
        "economy.set_rate" | "economy.pressure_bank" | "economy.rate_promise" => "rate".into(),
        "economy.currency_regime" | "economy.redenominate" => "currency".into(),
        "economy.intervene" => "intervention".into(),
        "economy.bond_program" => "bonds".into(),
        "economy.reserve" => format!("reserve:{}", text("good")),
        "economy.reserve_mix" => "reserve_mix".into(),
        "economy.war_economy" => "war_economy".into(),
        "economy.crisis_shield" => "crisis_shield".into(),
        "economy.crypto_mine" | "economy.crypto_trade" => format!("crypto:{}", text("coin")),
        "economy.deposit_freeze" => "deposits".into(),
        "economy.arms_cancel" => format!("order:{}", id("order")),
        "economy.cancel_project" => format!("project:{}", id("project")),
        "market.close" => "exchange_hours".into(),
        "market.short_ban" => "short_selling".into(),
        "market.support" => "share_support".into(),
        "market.golden_share" | "market.float" | "market.order" => format!("firm:{}", text("firm")),
        "people.focus" => format!("focus:{}", who("country")),
        "people.arrest" | "people.release" | "people.punish" | "people.probe" => format!("person:{}", text("person")),
        "people.info_censor" => "censorship".into(),
        "people.info_checkers" => "checkers".into(),
        "people.info_campaign" => format!("campaign:{}", text("story")),
        "climate.army" => format!("relief_army:{}", show("disaster")),
        "climate.message" => format!("message:{}", show("disaster")),
        "climate.quarantine" => format!("quarantine:{}", show("disaster")),
        "climate.answer" => format!("help:{}:{}", show("disaster"), who("country")),
        "climate.prepare" => format!("prepare:{}", text("kind")),
        "tech.strategy" | "tech.focus" => "strategy".into(),
        "tech.program" => format!("venture:{}", text("breakthrough")),
        "tech.project" => format!("venture:{}", text("megaproject")),
        "tech.stop" => format!("venture:{}", text("venture")),
        "tech.control" => format!("tech_control:{}", who("country")),
        "tech.share" | "tech.license" => format!("tech_deal:{}:{}", who("country"), text("field")),
        "military.occupation" | "military.annex" | "military.release" => format!("occupation:{}", text("region")),
        "military.strait" => format!("strait:{}", text("strait")),
        "military.escalate" | "military.deescalate" => format!("escalation:{}", who("country")),
        "military.dispersal" => "dispersal".into(),
        "military.doctrine" => "doctrine".into(),
        "military.alert" => "alert".into(),
        "society.refugees" => "refugees".into(),
        "society.clergy" => format!("clergy:{}", text("faith")),
        "society.health_policy" => { out.extend(params.as_object().into_iter().flatten().filter(|(k, v)| !k.starts_with('_') && !v.is_null()).map(|(k, _)| format!("health:{k}"))); return out; }
        "politics.appoint" | "politics.dismiss" => format!("office:{}", text("office")),
        "politics.coalition" => format!("coalition:{}", text("party")),
        "politics.party_leader" => "party_leader".into(),
        "politics.position" | "politics.amend" => return vec![format!("position:{}", id("bill"))],
        "politics.register" | "politics.legalize" => match text("party").parse() { Ok(EntityRef::Party(_, i)) => format!("party:{i}"), _ => format!("party:{}", text("party")) },
        "politics.pack_court" => "court".into(),
        "politics.inquiry_conduct" | "politics.inquiry_testify" | "politics.inquiry_answer" | "politics.inquiry_fall" => format!("inquiry:{}", id("inquiry")),
        "politics.expedite" => format!("rollout:{}", id("law")),
        "politics.repeal" => {
            let n = id("law") as u32;
            if let Some(l) = w.country(me).politics.laws.iter().find(|l| l.cause.0 == n) { out.extend(l.ops.iter().flat_map(|o| of_op(data, o))); }
            return out;
        }
        "conflict.strategy" => "rebels".into(),
        "conflict.militia" => "militias".into(),
        "conflict.amnesty" => "amnesty".into(),
        "conflict.hire" | "conflict.dismiss" => "mercenaries".into(),
        "conflict.offer" => format!("talks:{}", id("movement")),
        "conflict.back" | "conflict.cut" => format!("backing:{}", id("movement")),
        "conflict.troops" => format!("expedition:{}", id("movement")),
        "conflict.expose" => format!("expose:{}", id("movement")),
        "conflict.clash" | "conflict.calm" => format!("quarrel:{}", who("country")),
        "cabinet.pact" => "pact".into(),
        _ => return out,
    };
    out.push(one);
    out
}

pub fn clash(a: &str, b: &str) -> bool {
    if a == b { return true; }
    let (x, y): (Vec<&str>, Vec<&str>) = (a.split(':').collect(), b.split(':').collect());
    x.len() == y.len() && x.len() > 1 && x.iter().zip(&y).all(|(p, q)| p == q || *p == "*" || *q == "*")
}
pub fn touches(keys: &[String], pin: &str) -> bool { keys.iter().any(|k| clash(k, pin)) }
