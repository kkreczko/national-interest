use crate::{laws::{self, REGIMES}, reform::{self, Crowd}};
use ni_core::prelude::*;

pub const PROGRAMMES: [&str; 14] = ["stem", "stem_women", "vocational", "family", "poverty", "integration", "veterans", "health", "anti_drug", "housing", "jobs", "culture", "patriotism", "digital"];
const CHANGES: [&str; 4] = ["to", "by", "times", "money"];

fn percent(unit: &str) -> bool { !matches!(unit, "bool" | "years") }
fn shown(p: &PolicyDef, v: f64) -> f64 { laws::round(if percent(&p.unit) { v * 100.0 } else { v }, 2) }
fn unit(p: &PolicyDef) -> &'static str {
    match p.unit.as_str() { "bool" => "0 no, 1 yes", "level" => "level 0-100", "wage" => "% of average pay", "gdp" => "% of GDP", "years" if p.id == "working_week" => "hours", "years" => "years of age", _ => "%" }
}
fn measure(m: &MatterDef) -> &'static str {
    match m.unit.as_str() { "days" => "days", "count" => "a number", "kmh" => "km/h", "money" => "money, one payment", "times" => "multiple of average pay", "months" => "months", "years" => "years of age", "multiple" => "times the present", "share" => "%", "ha" => "hectares", "people" => "people a year", "hours" => "hours a week", _ => "no number" }
}
fn pay(c: &Country) -> f64 { c.econ.m.wage * c.currency.per_usd }

pub fn schema(data: &GameData, decisions: &[String]) -> Value {
    let ids = |v: Vec<String>| json!({"type": "string", "enum": v});
    let or = |a: &str, mut v: Vec<String>| { v.insert(0, a.into()); ids(v) };
    let list = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let of = |k: &str| data.book.of(k).map(|m| m.id.clone()).collect::<Vec<_>>();
    let goods = || data.goods.iter().map(|g| g.id.clone()).collect::<Vec<_>>();
    let link = |k: &str| json!({"$ref": format!("#/$defs/{k}")});
    let (n, i, s, b) = (json!({"type": "number"}), json!({"type": "integer"}), json!({"type": "string"}), json!({"type": "boolean"}));
    let quote = json!({"type": "string", "description": "the words of the law this change comes from, copied"});
    let names = json!({"type": "string", "description": "the word or words of the text, copied, that name the very thing this change sets: the tax, benefit, group, trade, product, office or person"});
    let op = |id: &str, fields: Vec<(&str, Value)>| {
        let mut props = serde_json::Map::new();
        props.insert("op".into(), json!({"type": "string", "enum": [id]}));
        props.insert("quote".into(), quote.clone());
        props.insert("names".into(), names.clone());
        for (k, v) in fields { props.insert(k.into(), v); }
        let need: Vec<String> = props.keys().cloned().collect();
        json!({"type": "object", "properties": props, "required": need, "additionalProperties": false})
    };
    let mut all = vec![
        op("set_policy", vec![("policy", ids(data.policies.iter().map(|p| p.id.clone()).collect())), ("change", ids(list(&CHANGES))), ("value", n.clone())]),
        op("tariff", vec![("country", s.clone()), ("good", link("good_or_all")), ("rate", n.clone())]),
        op("embargo", vec![("country", s.clone()), ("good", link("good_or_all")), ("on", b.clone())]),
        op("export_ban", vec![("good", link("good")), ("on", b.clone())]),
        op("border", vec![("country", s.clone()), ("matter", ids(Lane::ALL.iter().map(|x| x.id().into()).collect())), ("level", ids(Bar::ALL.iter().map(|x| x.id().into()).collect())), ("value", n.clone())]),
        op("subsidy", vec![("industry", link("industry")), ("rate", n.clone())]),
        op("price_control", vec![("good", link("good")), ("max_price", n.clone()), ("on", b.clone())]),
        op("nationalize", vec![("firm", i.clone()), ("compensation", n.clone())]),
        op("privatize", vec![("firm", i.clone()), ("share", n.clone())]),
        op("program", vec![("name", s.clone()), ("kind", ids(list(&PROGRAMMES))), ("group", or("", GroupKind::ALL.iter().map(|g| g.id().into()).collect())), ("budget", n.clone()), ("months", i.clone())]),
        op("cancel_program", vec![("name", s.clone())]),
        op("change_regime", vec![("regime", ids(REGIMES.iter().map(|r| laws::regime_id(*r).into()).collect()))]),
        op("term_length", vec![("months", i.clone())]),
        op("ban_party", vec![("party", i.clone()), ("on", b.clone())]),
        op("institution", vec![("institution", ids(data.book.institutions.iter().map(|x| x.id.clone()).collect())), ("provider", or("", Provider::ALL.iter().map(|x| x.id().into()).collect())), ("funding", or("", Funding::ALL.iter().map(|x| x.id().into()).collect())), ("access", or("", Access::ALL.iter().map(|x| x.id().into()).collect())), ("size", n.clone()), ("months", i.clone()), ("compensation", n.clone())]),
        op("industry_rule", vec![("industry", link("industry")), ("rule", ids(Rule::ALL.iter().map(|x| x.id().into()).collect())), ("compensation", n.clone()), ("months", i.clone())]),
        op("ban", vec![("subject", ids(of("ban").into_iter().chain(goods()).collect())), ("label", s.clone()), ("on", b.clone()), ("penalty", ids(Penalty::ALL.iter().map(|x| x.id().into()).collect())), ("enforcement", n.clone())]),
        op("levy", vec![("base", ids(of("levy"))), ("label", s.clone()), ("group", or("", GroupKind::ALL.iter().map(|g| g.id().into()).collect())), ("rate", n.clone()), ("amount", n.clone()), ("above", n.clone())]),
        op("benefit", vec![("who", ids(of("benefit"))), ("label", s.clone()), ("amount", n.clone()), ("condition", ids(list(&CONDITIONS)))]),
        op("limit", vec![("matter", ids(of("limit"))), ("label", s.clone()), ("value", n.clone()), ("on", b.clone())]),
        op("declaration", vec![("matter", ids(of("declaration"))), ("label", s.clone()), ("on", b)]),
        op("amnesty", vec![("who", ids(list(&FREED))), ("share", n), ("months", i)]),
    ];
    if !decisions.is_empty() { all.push(op("decision", vec![("action", ids(decisions.to_vec())), ("params", json!({"type": "string", "description": "a JSON object written as text"})), ("refused", json!({"type": "boolean", "description": "true when it is to happen only if the other side refuses"}))])); }
    let title = json!({"type": "string"});
    json!({"type": "object", "$defs": {"good": ids(goods()), "good_or_all": or("", goods()), "industry": ids(data.industries.iter().map(|x| x.id.clone()).collect())},
        "properties": {"title": title, "changes": {"type": "array", "items": {"anyOf": all}}, "unsupported": {"type": "array", "items": {"type": "object", "properties": {"quote": quote, "why": {"type": "string"}}, "required": ["quote", "why"], "additionalProperties": false}}, "explanation": title},
        "required": ["title", "changes", "unsupported", "explanation"], "additionalProperties": false})
}

fn join(v: Vec<String>) -> String { v.join("; ") }
pub fn catalog(data: &GameData, lang: &str) -> String {
    let pl = lang == "pl";
    let pick = |a: &str, b: &str| if pl { a.to_string() } else { b.to_string() };
    let bricks = |k: &str| join(data.book.of(k).map(|m| format!("{} {}", m.id, pick(&m.name_pl, &m.name_en))).collect());
    let mut out = String::from("POLICIES (id, name, unit, lowest..highest)\n");
    for p in &data.policies { out += &format!("{}, {}, {}, {}..{}\n", p.id, pick(&p.name_pl, &p.name_en), unit(p), shown(p, p.min), shown(p, p.max)); }
    out += &format!("\nINSTITUTIONS (id, name)\n{}", join(data.book.institutions.iter().map(|d| format!("{} {}", d.id, pick(&d.name_pl, &d.name_en))).collect()));
    out += &format!("\n\nBANS\n{}\n\nLEVIES\n{}\n\nBENEFITS\n{}\n\nDECLARATIONS\n{}\n\nLIMITS (id, name, least or most, unit, usual value)\n{}\n", bricks("ban"), bricks("levy"), bricks("benefit"), bricks("declaration"),
        join(data.book.of("limit").map(|m| format!("{} {}, {}, {}{}", m.id, pick(&m.name_pl, &m.name_en), match m.side.as_str() { "min" => "at least", "max" => "at most", _ => "on or off" }, measure(m), if m.unit == "none" { String::new() } else { format!(", {}", laws::round(if m.unit == "share" { m.default * 100.0 } else { m.default }, 2)) })).collect()));
    out += &format!("\nGOODS\n{}\n\nINDUSTRIES\n{}\n\nSTATES\n{}\n", join(data.goods.iter().map(|g| format!("{} {}", g.id, pick(&g.name_pl, &g.name_en))).collect()), join(data.industries.iter().map(|g| format!("{} {}", g.id, pick(&g.name_pl, &g.name_en))).collect()), join(data.countries.iter().map(|g| format!("{} {}", g.iso3, pick(&g.name_pl, &g.name_en))).collect()));
    out
}

pub fn present(w: &World, data: &GameData, c: CountryId, lang: &str, firms: usize) -> String {
    let (pl, co) = (lang == "pl", w.country(c));
    let pick = |a: &str, b: &str| if pl { a.to_string() } else { b.to_string() };
    let code = &co.currency.code;
    let whole = |x: f64| laws::round(x, if x >= 1000.0 { -1 } else { 1 });
    let mut out = format!("State: {} ({}). Currency: {code}. System of government: {}. Term of parliament: {} months.\nAverage pay {} {code} a month before tax; average income of an adult {} {code} a month; population {:.1} million; GDP {} billion {code} a year.\n",
        w.name(data, EntityRef::Country(c), lang), co.iso3, laws::regime_id(co.politics.regime), co.politics.term_months, whole(pay(co)), whole(Crowd::of(co).mean * co.currency.per_usd), co.population() / 1000.0, whole(co.econ.m.gdp * co.currency.per_usd / 1000.0));
    out += &format!("\nPOLICIES NOW\n{}\n", join(data.policies.iter().enumerate().map(|(i, p)| format!("{} {}", p.id, shown(p, co.enacted(data, PolicyId(i as u16))))).collect()));
    out += &format!("\nINSTITUTIONS NOW (id, provider, funding, access)\n{}\n", join(data.book.institutions.iter().filter_map(|d| { let i = co.institutions.list.get(&d.id)?.now; Some(format!("{} {}, {}, {}", d.id, i.provider.id(), i.funding.id(), i.access.id())) }).collect()));
    let mut large: Vec<&Firm> = co.firms.iter().filter(|f| !f.bankrupt).collect();
    large.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y).then(a.id.cmp(&b.id)));
    out += &format!("\nLARGEST COMPANIES (number, name, industry, owner)\n{}\n", join(large.iter().take(firms).map(|f| format!("{} {}, {}, {}", f.id.0, f.name, data.industries[f.industry.i()].id, if f.ownership == Ownership::State { "state" } else { "private" })).collect()));
    out += &format!("\nPARTIES (number, name)\n{}\n", join(co.politics.parties.iter().enumerate().filter(|p| p.1.live()).map(|(i, p)| format!("{i} {}{}", pick(&p.name_pl, &p.name_en), if Some(i as u8) == w.people.get(co.politics.leader().i()).and_then(|x| x.party) { " (the leader's own)" } else if p.banned { " (banned)" } else { "" })).collect()));
    let force: Vec<LawOp> = co.measures.iter().map(|m| m.op.clone()).collect();
    out += &format!("\nALREADY IN FORCE\n{}\n", if force.is_empty() { "nothing beyond the policies and institutions above".into() } else { laws::describe_ops_for(w, data, Some(c), lang, &force).join("\n") });
    out
}

fn known(x: f64) -> Result<f64, String> { if x.is_finite() { Ok(x) } else { Err("the value is not a number".into()) } }
fn part(v: f64) -> f64 { v / 100.0 }

pub fn read(w: &World, data: &GameData, c: CountryId, v: &Value) -> Result<LawOp, String> {
    let co = w.country(c);
    let rate = co.currency.per_usd.max(1e-9);
    let op = v["op"].as_str().ok_or("missing field “op”")?;
    let num = |k: &str| v[k].as_f64().ok_or(format!("{op}: missing number “{k}”")).and_then(known);
    let word = |k: &str| v[k].as_str().map(str::trim).unwrap_or_default().to_string();
    let some = |k: &str| Some(word(k)).filter(|x| !x.is_empty());
    let iso = |k: &str| some(k).map(|x| x.to_uppercase());
    let months = || v["months"].as_i64().unwrap_or(0) as i32;
    let on = || v["on"].as_bool().unwrap_or(true);
    let label = |used: bool| if used { word("label") } else { String::new() };
    Ok(match op {
        "set_policy" => {
            let id = word("policy");
            let p = data.find_policy(&id).ok_or(format!("unknown parameter {id}"))?;
            let d = &data.policies[p.i()];
            let (x, now) = (num("value")?, co.enacted(data, p));
            let k = |x: f64| if percent(&d.unit) { part(x) } else { x };
            let value = match v["change"].as_str().unwrap_or("to") {
                "by" => now + k(x),
                "times" => now * x,
                "money" => { if d.unit != "wage" { return Err(format!("{id}: a sum of money does not fit this policy; it is given in {}", unit(d))); } x / pay(co).max(1e-9) }
                _ => k(x),
            };
            if value > d.max * 1.0001 + 1e-9 || value < d.min - 1e-9 { return Err(format!("{id}: {} is outside {}..{} ({})", shown(d, value), shown(d, d.min), shown(d, d.max), unit(d))); }
            LawOp::SetPolicy { policy: id, value: laws::round(value, 5) }
        }
        "tariff" => LawOp::Tariff { country: iso("country"), good: some("good"), rate: part(num("rate")?) },
        "embargo" => LawOp::Embargo { country: iso("country").ok_or("embargo: missing field “country”")?, good: some("good"), on: on() },
        "export_ban" => LawOp::ExportBan { good: word("good"), on: on() },
        "border" => { let (level, x) = (word("level"), num("value")?); LawOp::Border { country: iso("country"), matter: word("matter"), rate: if level == "fee" { part(x) } else { 0.0 }, quota: if level == "quota" { x } else { 0.0 }, level } }
        "subsidy" => LawOp::Subsidy { industry: word("industry"), rate: part(num("rate")?) },
        "price_control" => LawOp::PriceControl { good: word("good"), max_price: if on() { Some(part(num("max_price")?)) } else { None } },
        "nationalize" => LawOp::Nationalize { firm: firm(v)?, compensation: part(num("compensation")?) },
        "privatize" => LawOp::Privatize { firm: firm(v)?, share: part(num("share")?) },
        "program" => LawOp::Program { name: some("name").ok_or("program: missing field “name”")?, kind: word("kind"), target: word("group"), budget: part(num("budget")?), months: months().max(1) },
        "institution" => {
            let id = word("institution");
            let now = co.institutions.list.get(&id).ok_or(format!("unknown institution {id}"))?.now;
            let size = num("size")?;
            let provider = some("provider").and_then(|x| Provider::parse(&x)).filter(|x| *x != now.provider);
            let funding = some("funding").and_then(|x| Funding::parse(&x)).filter(|x| *x != now.funding);
            let access = some("access").and_then(|x| Access::parse(&x)).filter(|x| *x != now.access);
            let scope = ((size - 100.0).abs() > 0.5 && provider != Some(Provider::Nobody)).then_some(now.scope * part(size));
            if provider.is_none() && funding.is_none() && access.is_none() && scope.is_none() { return Err(format!("{id} already works this way, so the law changes nothing in this institution")); }
            LawOp::Institution { institution: id, provider, funding, access, scope, months: months(), compensation: part(num("compensation")?) }
        }
        "industry_rule" => LawOp::IndustryRule { industry: word("industry"), rule: Rule::parse(&word("rule")).ok_or("unknown rule for the industry")?, compensation: part(num("compensation")?), months: months() },
        "ban" => { let x = word("subject"); LawOp::Ban { label: label(["other", "dress", "other_faith"].contains(&x.as_str())), subject: x, on: on(), penalty: Penalty::parse(&word("penalty")).unwrap_or_default(), enforcement: part(num("enforcement")?), months: 0 } }
        "levy" => { let x = word("base"); LawOp::Levy { label: label(x == "other"), base: x, who: word("group"), rate: part(num("rate")?), amount: num("amount")? / rate, above: v["above"].as_f64().filter(|x| x.is_finite()).unwrap_or(0.0).max(0.0) / rate } }
        "benefit" => LawOp::Benefit { who: word("who"), label: String::new(), amount: num("amount")? / rate, condition: word("condition") },
        "limit" => {
            let id = word("matter");
            let m = data.book.matter("limit", &id).ok_or(format!("unknown subject of the law {id}"))?;
            let x = num("value")?;
            let x = match m.unit.as_str() { "share" => part(x), "money" => x / rate / Crowd::of(co).mean.max(1e-9), _ => x };
            let least = m.side == "min";
            let bare = m.unit == "none" || !on();
            LawOp::Limit { label: label(id == "other"), matter: id, who: String::new(), min: (least && !bare).then_some(x), max: (!least && !bare).then_some(x), on: on(), months: 0 }
        }
        "declaration" => LawOp::Declaration { matter: word("matter"), label: word("label"), on: on() },
        "amnesty" => LawOp::Amnesty { who: word("who"), share: part(num("share")?), months: months() },
        "change_regime" => { let id = word("regime"); LawOp::ChangeRegime { regime: REGIMES.into_iter().find(|r| laws::regime_id(*r) == id).ok_or("unknown system of government")? } }
        "cancel_program" | "term_length" | "ban_party" => laws::parse_op(v)?,
        o => return Err(format!("unknown operation “{o}”")),
    })
}
fn firm(v: &Value) -> Result<FirmId, String> { v["firm"].as_u64().filter(|x| *x <= u32::MAX as u64).map(|x| FirmId(x as u32)).ok_or("invalid company number".into()) }

pub fn hollow(op: &LawOp) -> bool { reform::unset(op) }
