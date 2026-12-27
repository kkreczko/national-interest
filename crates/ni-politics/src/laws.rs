use crate::reform::{self, Crowd, Reach};
use ni_core::{prelude::*, statute};

const FIELDS: &[(&str, &str)] = &[
    ("policy", "string"), ("value", "number"), ("country", "string"), ("good", "string"), ("industry", "string"), ("rate", "number"), ("on", "boolean"), ("legal", "boolean"), ("max_price", "number"),
    ("firm", "integer"), ("compensation", "number"), ("share", "number"), ("name", "string"), ("kind", "string"), ("target", "string"), ("budget", "number"), ("months", "integer"), ("regime", "string"), ("party", "integer"),
    ("institution", "string"), ("provider", "string"), ("funding", "string"), ("access", "string"), ("scope", "number"), ("rule", "string"), ("subject", "string"), ("label", "string"), ("penalty", "string"), ("enforcement", "number"), ("base", "string"), ("who", "string"), ("amount", "number"), ("above", "number"), ("condition", "string"), ("matter", "string"), ("level", "string"), ("min", "number"), ("max", "number"),
];
pub const OPS: [&str; 23] = ["set_policy", "tariff", "embargo", "export_ban", "border", "subsidy", "good_legality", "price_control", "nationalize", "privatize", "program", "cancel_program", "change_regime", "term_length", "ban_party", "institution", "industry_rule", "ban", "levy", "benefit", "limit", "declaration", "amnesty"];
pub const REGIMES: [Regime; 9] = [Regime::Parliamentary, Regime::SemiPresidential, Regime::Presidential, Regime::ConstitutionalMonarchy, Regime::AbsoluteMonarchy, Regime::OneParty, Regime::Theocracy, Regime::Junta, Regime::Autocracy];

pub fn law_schema(data: &GameData) -> Value {
    let mut props = serde_json::Map::new();
    props.insert("op".into(), json!({"type": "string", "enum": OPS}));
    let with_null = |ids: Vec<Value>| { let mut v = ids; v.push(Value::Null); v };
    for (k, t) in FIELDS {
        let mut f = json!({"type": [t, "null"]});
        let ids: Option<Vec<Value>> = match *k {
            "policy" => Some(data.policies.iter().map(|p| json!(p.id)).collect()),
            "good" => Some(data.goods.iter().map(|g| json!(g.id)).collect()),
            "industry" => Some(data.industries.iter().map(|g| json!(g.id)).collect()),
            "institution" => Some(data.book.institutions.iter().map(|x| json!(x.id)).collect()),
            "provider" => Some(Provider::ALL.iter().map(|x| json!(x.id())).collect()),
            "funding" => Some(Funding::ALL.iter().map(|x| json!(x.id())).collect()),
            "access" => Some(Access::ALL.iter().map(|x| json!(x.id())).collect()),
            "rule" => Some(Rule::ALL.iter().map(|x| json!(x.id())).collect()),
            "penalty" => Some(Penalty::ALL.iter().map(|x| json!(x.id())).collect()),
            "condition" => Some(CONDITIONS.iter().map(|x| json!(x)).collect()),
            "base" => Some(data.book.of("levy").map(|x| json!(x.id)).collect()),
            "matter" => Some(data.book.of("limit").chain(data.book.of("declaration")).map(|x| json!(x.id)).chain(Lane::ALL.iter().map(|x| json!(x.id()))).collect()),
            "level" => Some(Bar::ALL.iter().map(|x| json!(x.id())).collect()),
            "regime" => Some(REGIMES.iter().map(|r| json!(r)).collect()),
            _ => None,
        };
        if let Some(ids) = ids { f["enum"] = Value::Array(with_null(ids)); }
        props.insert(k.to_string(), f);
    }
    let required: Vec<&str> = std::iter::once("op").chain(FIELDS.iter().map(|x| x.0)).collect();
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

pub fn parse_op_in(w: &World, c: CountryId, v: &Value) -> Result<LawOp, String> {
    let unit = w.country(c).currency.per_usd.max(1e-9);
    let mean = Crowd::of(w.country(c)).mean.max(1e-9);
    Ok(match parse_op(v)? {
        LawOp::Levy { base, label, who, rate, amount, above } => LawOp::Levy { base, label, who, rate, amount: amount / unit, above: above / unit },
        LawOp::Benefit { who, label, amount, condition } => LawOp::Benefit { who, label, amount: amount / unit, condition },
        LawOp::Limit { matter, label, who, min, max, on, months } if matter == "cash" => LawOp::Limit { matter, label, who, min: min.map(|x| x / unit / mean), max: max.map(|x| x / unit / mean), on, months },
        op => op,
    })
}
pub fn parse_op(v: &Value) -> Result<LawOp, String> {
    let get = |k: &str| v.get(k).filter(|x| !x.is_null());
    let op = get("op").and_then(Value::as_str).ok_or("missing field “op”")?;
    let text = |k: &str| get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let need_text = |k: &str| text(k).ok_or(format!("{op}: missing field “{k}”"));
    let num = |k: &str| get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
    let need = |k: &str| num(k).ok_or(format!("{op}: missing number “{k}”"));
    let flag = |k: &str, d: bool| get(k).and_then(Value::as_bool).unwrap_or(d);
    let firm = || need("firm").and_then(|x| if x >= 0.0 && x <= u32::MAX as f64 { Ok(FirmId(x as u32)) } else { Err("invalid company number".into()) });
    Ok(match op {
        "set_policy" => LawOp::SetPolicy { policy: need_text("policy")?, value: need("value")? },
        "tariff" => LawOp::Tariff { country: text("country"), good: text("good"), rate: need("rate")? },
        "embargo" => LawOp::Embargo { country: need_text("country")?, good: text("good"), on: flag("on", true) },
        "export_ban" => LawOp::ExportBan { good: need_text("good")?, on: flag("on", true) },
        "border" => LawOp::Border { country: text("country"), matter: need_text("matter")?, level: need_text("level")?, rate: num("rate").unwrap_or(0.0), quota: num("amount").unwrap_or(0.0) },
        "subsidy" => LawOp::Subsidy { industry: need_text("industry")?, rate: need("rate")? },
        "good_legality" => LawOp::Ban { subject: need_text("good")?, label: String::new(), on: !get("legal").and_then(Value::as_bool).ok_or("good_legality: missing field “legal”")?, penalty: Penalty::Fine, enforcement: 0.5, months: 0 },
        "price_control" => LawOp::PriceControl { good: need_text("good")?, max_price: num("max_price") },
        "nationalize" => LawOp::Nationalize { firm: firm()?, compensation: num("compensation").unwrap_or(1.0) },
        "privatize" => LawOp::Privatize { firm: firm()?, share: num("share").unwrap_or(1.0) },
        "program" => LawOp::Program { name: need_text("name")?, kind: text("kind").unwrap_or("poverty".into()), target: text("target").unwrap_or_default(), budget: need("budget")?, months: num("months").unwrap_or(24.0) as i32 },
        "cancel_program" => LawOp::CancelProgram { name: need_text("name")? },
        "change_regime" => LawOp::ChangeRegime { regime: serde_json::from_value(get("regime").cloned().ok_or("change_regime: missing field “regime”")?).map_err(|_| "unknown system of government".to_string())? },
        "term_length" => LawOp::TermLength { months: need("months")? as i32 },
        "ban_party" => { let p = need("party")?; if !(0.0..=255.0).contains(&p) { return Err("invalid party number".into()); } LawOp::BanParty { party: p as u8, on: flag("on", true) } }
        "institution" => LawOp::Institution { institution: need_text("institution")?, provider: text("provider").and_then(|x| Provider::parse(&x)), funding: text("funding").and_then(|x| Funding::parse(&x)), access: text("access").and_then(|x| Access::parse(&x)), scope: num("scope"), months: num("months").unwrap_or(0.0) as i32, compensation: num("compensation").unwrap_or(0.0) },
        "industry_rule" => LawOp::IndustryRule { industry: need_text("industry")?, rule: Rule::parse(&need_text("rule")?).ok_or("unknown rule for the industry")?, compensation: num("compensation").unwrap_or(1.0), months: num("months").unwrap_or(0.0) as i32 },
        "ban" => LawOp::Ban { subject: text("subject").or(text("good")).ok_or("ban: missing field “subject”")?, label: text("label").unwrap_or_default(), on: flag("on", true), penalty: text("penalty").and_then(|x| Penalty::parse(&x)).unwrap_or_default(), enforcement: num("enforcement").unwrap_or(0.5), months: num("months").unwrap_or(0.0) as i32 },
        "levy" => LawOp::Levy { base: need_text("base")?, label: text("label").unwrap_or_default(), who: text("who").unwrap_or_default(), rate: num("rate").unwrap_or(0.0), amount: num("amount").unwrap_or(0.0), above: num("above").unwrap_or(0.0) },
        "benefit" => LawOp::Benefit { who: need_text("who")?, label: text("label").unwrap_or_default(), amount: num("amount").unwrap_or(0.0), condition: text("condition").unwrap_or_default() },
        "limit" => LawOp::Limit { matter: need_text("matter")?, label: text("label").unwrap_or_default(), who: text("who").unwrap_or_default(), min: num("min"), max: num("max"), on: flag("on", true), months: num("months").unwrap_or(0.0) as i32 },
        "declaration" => LawOp::Declaration { matter: need_text("matter")?, label: text("label").unwrap_or_default(), on: flag("on", true) },
        "amnesty" => LawOp::Amnesty { who: text("who").unwrap_or("all".into()), share: num("share").unwrap_or(1.0), months: num("months").unwrap_or(0.0) as i32 },
        o => return Err(format!("unknown operation “{o}”")),
    })
}

pub fn law_catalog(w: &World, data: &GameData, actor: CountryId, lang: &str) -> Value {
    let pl = lang == "pl";
    let c = w.country(actor);
    let named = |id: &str, a: &str, b: &str| json!([id, if pl { a } else { b }]);
    let policies: Vec<Value> = data.policies.iter().enumerate().map(|(i, p)| json!({"id": p.id, "name": if pl { &p.name_pl } else { &p.name_en }, "unit": p.unit, "range": [p.min, p.max], "now": round(c.policies[i], 4)})).collect();
    let bricks = |k: &str| data.book.of(k).map(|m| named(&m.id, &m.name_pl, &m.name_en)).collect::<Vec<_>>();
    let mut firms: Vec<&Firm> = c.firms.iter().filter(|f| !f.bankrupt).collect();
    firms.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y).then(a.id.cmp(&b.id)));
    json!({
        "policies": policies,
        "goods": data.goods.iter().map(|g| named(&g.id, &g.name_pl, &g.name_en)).collect::<Vec<_>>(),
        "industries": data.industries.iter().map(|g| named(&g.id, &g.name_pl, &g.name_en)).collect::<Vec<_>>(),
        "countries": data.countries.iter().map(|g| named(&g.iso3, &g.name_pl, &g.name_en)).collect::<Vec<_>>(),
        "firms": firms.iter().take(40).map(|f| json!([f.id.0, f.name, data.industries[f.industry.i()].id])).collect::<Vec<_>>(),
        "parties": c.politics.parties.iter().enumerate().map(|(i, p)| json!([i, if pl { &p.name_pl } else { &p.name_en }])).collect::<Vec<_>>(),
        "currency": c.currency.code,
        "institutions": data.book.institutions.iter().filter_map(|d| { let i = c.institutions.list.get(&d.id)?.now; Some(json!([d.id, if pl { &d.name_pl } else { &d.name_en }, i.provider, i.funding, i.access])) }).collect::<Vec<_>>(),
        "bans": bricks("ban"), "levies": bricks("levy"), "benefits": bricks("benefit"), "declarations": bricks("declaration"),
        "limits": data.book.of("limit").map(|m| json!([m.id, if pl { &m.name_pl } else { &m.name_en }, m.unit, m.side])).collect::<Vec<_>>(),
        "groups": GroupKind::ALL.iter().map(|g| g.id()).collect::<Vec<_>>(),
        "regime": c.politics.regime, "term_months": c.politics.term_months,
        "measures": c.measures.iter().map(|m| m.op.clone()).collect::<Vec<_>>(),
    })
}

pub fn round(x: f64, digits: i32) -> f64 { let k = 10f64.powi(digits); (x * k).round() / k }
fn trim_num(x: f64, digits: i32) -> String { format!("{}", round(x, digits)) }

pub fn format_value(data: &GameData, lang: &str, p: &PolicyDef, v: f64) -> String {
    let t = |k: &str, s: String| data.text(lang, k).replace("{x}", &if lang == "pl" { s.replace('.', ",") } else { s });
    match p.unit.as_str() {
        "bool" => data.text(lang, if v >= 0.5 { "law.unit.yes" } else { "law.unit.no" }).to_string(),
        "level" => t("law.unit.level", trim_num(v * 100.0, 0)),
        "wage" => t("law.unit.wage", trim_num(v * 100.0, 1)),
        "gdp" => t("law.unit.gdp", trim_num(v * 100.0, 2)),
        "years" => t(if p.id == "working_week" { "law.unit.hours" } else { "law.unit.years" }, trim_num(v, 1)),
        _ => t("law.unit.rate", trim_num(v * 100.0, 2)),
    }
}

fn money(x: f64, code: &str, pl: bool) -> String {
    let digits = if x.abs() < 20.0 { 1 } else if x.abs() < 1000.0 { 0 } else { -((x.abs().log10().floor() as i32) - 2).min(2) };
    let v = round(x, digits);
    let whole = format!("{}", v.trunc().abs());
    let mut out = String::new();
    for (i, ch) in whole.chars().enumerate() { if i > 0 && (whole.len() - i).is_multiple_of(3) { out.push(if pl { '\u{a0}' } else { ',' }); } out.push(ch); }
    if v.fract().abs() > 1e-9 { out.push(if pl { ',' } else { '.' }); out.push_str(&format!("{}", (v.fract().abs() * 10.0).round())); }
    format!("{out} {code}")
}

#[derive(Clone, Debug)]
pub struct Mark { pub op: usize, pub world: Reach, pub economy: Reach }
pub fn marks(w: &World, data: &GameData, c: CountryId, ops: &[LawOp]) -> Vec<Mark> {
    let co = w.country(c);
    let x = Crowd::of(co);
    ops.iter().enumerate().map(|(i, op)| { let (world, economy) = reform::status(co, data, &x, op); Mark { op: i, world, economy } }).collect()
}
pub fn parts(w: &World, data: &GameData, c: CountryId, lang: &str, ops: &[LawOp]) -> Value {
    let co = w.country(c);
    let x = Crowd::of(co);
    let text = describe_ops_for(w, data, Some(c), lang, ops);
    let t = |k: String| data.text(lang, &k).to_string();
    json!(marks(w, data, c, ops).into_iter().map(|m| {
        let op = &ops[m.op];
        let part = if reform::is_brick(op) { reform::outlook(co, data, &x, op) } else { Default::default() };
        let mut effects: Vec<(&String, f64)> = part.effects.iter().map(|(k, v)| (k, *v)).filter(|v| v.1.abs() >= 0.002).collect();
        effects.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(b.0)));
        let mut groups: Vec<(usize, f64)> = part.mood.iter().copied().enumerate().filter(|g| g.1.abs() >= 0.005).collect();
        groups.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(&b.0)));
        let symbolic = m.world == Reach::Nothing && m.economy == Reach::Nothing || matches!(op, LawOp::Declaration { .. });
        json!({"text": text[m.op], "world": m.world.id(), "economy": m.economy.id(), "symbolic": symbolic,
            "note": t(if symbolic { "law.part.symbolic".into() } else if reform::unset(op) { "law.part.generic".into() } else { format!("law.part.economy.{}", m.economy.id()) }),
            "effects": effects.iter().take(5).map(|(k, v)| json!({"id": k, "name": t(format!("effect.{k}")), "value": v})).collect::<Vec<_>>(),
            "groups": groups.iter().take(5).map(|(k, v)| json!({"group": GroupKind::ALL[*k].id(), "name": t(format!("group.{}", GroupKind::ALL[*k].id())), "value": v})).collect::<Vec<_>>(),
            "budget": part.yearly, "black_market": part.black})
    }).collect::<Vec<_>>())
}

pub fn describe_ops(w: &World, data: &GameData, lang: &str, ops: &[LawOp]) -> Vec<String> {
    let me = w.countries.iter().find(|c| matches!(c.controller, Controller::Player { .. })).map(|c| c.id);
    describe_ops_for(w, data, me, lang, ops)
}
pub fn describe_ops_for(w: &World, data: &GameData, c: Option<CountryId>, lang: &str, ops: &[LawOp]) -> Vec<String> {
    let pl = lang == "pl";
    let pick = |a: &String, b: &String| if pl { a.clone() } else { b.clone() };
    let good = |g: &str| data.find_good(g).map_or(g.to_string(), |i| { let d = &data.goods[i.i()]; pick(&d.name_pl, &d.name_en) });
    let country = |g: &str| data.find_country(g).map_or(g.to_string(), |i| { let d = &data.countries[i.i()]; pick(&d.name_pl, &d.name_en) });
    let industry = |g: &str| data.find_industry(g).map_or(g.to_string(), |i| { let d = &data.industries[i.i()]; pick(&d.name_pl, &d.name_en) });
    let pct = |x: f64| { let s = trim_num(x * 100.0, 1); format!("{}%", if pl { s.replace('.', ",") } else { s }) };
    let fill = |key: &str, a: &[(&str, String)]| a.iter().fold(data.text(lang, key).to_string(), |s, (k, v)| s.replace(&format!("{{{k}}}"), v));
    let slow: Vec<(String, i32)> = ops.iter().filter_map(|o| match o { LawOp::Institution { institution, months, .. } if *months > 0 => data.book.institution(institution).map(|d| (statute::linked(d), *months)), _ => None }).flat_map(|(v, m)| v.into_iter().map(move |p| (p, m))).collect();
    let word = |k: String| data.text(lang, &k).to_string();
    let later = |m: i32| if m > 0 { fill("law.op.later", &[("months", m.to_string())]) } else { String::new() };
    let cash = |x: f64| { let (k, code) = c.map_or((1.0, "USD"), |c| { let q = &w.country(c).currency; (q.per_usd, q.code.as_str()) }); money(x * k, code, pl) };
    let mean = c.map_or(1.0, |c| Crowd::of(w.country(c)).mean);
    let what = |op: &LawOp| reform::label(op).map_or_else(|| word(reform::subject_key(data, op)), String::from);
    ops.iter().map(|op| match op {
        LawOp::SetPolicy { policy, value } if slow.iter().any(|s| s.0 == *policy) && c.is_some() => {
            let (Some(i), Some(c)) = (data.find_policy(policy), c) else { return policy.clone() };
            let p = &data.policies[i.i()];
            let m = slow.iter().find(|s| s.0 == *policy).map_or(0, |s| s.1);
            fill("law.op.set_policy_slow", &[("policy", pick(&p.name_pl, &p.name_en)), ("old", format_value(data, lang, p, w.country(c).policy(i))), ("new", format_value(data, lang, p, *value)), ("months", m.to_string())])
        }
        LawOp::SetPolicy { policy, value } => match data.find_policy(policy) {
            None => policy.clone(),
            Some(i) => {
                let p = &data.policies[i.i()];
                let name = pick(&p.name_pl, &p.name_en);
                match c.map(|c| w.country(c).policy(i)) {
                    Some(old) if (old - value).abs() > 1e-9 => fill("law.op.set_policy", &[("policy", name), ("old", format_value(data, lang, p, old)), ("new", format_value(data, lang, p, *value))]),
                    _ => fill("law.op.set_policy_plain", &[("policy", name), ("new", format_value(data, lang, p, *value))]),
                }
            }
        },
        LawOp::Tariff { country: k, good: g, rate } => {
            let key = match (k, g) { (Some(_), Some(_)) => "law.op.tariff_both", (Some(_), None) => "law.op.tariff_country", (None, Some(_)) => "law.op.tariff_good", _ => "law.op.tariff_all" };
            fill(key, &[("country", k.as_deref().map(country).unwrap_or_default()), ("good", g.as_deref().map(good).unwrap_or_default()), ("rate", pct(*rate))])
        }
        LawOp::Embargo { country: k, good: g, on } => fill(match (g, on) { (Some(_), true) => "law.op.embargo_good", (None, true) => "law.op.embargo", (Some(_), false) => "law.op.embargo_good_off", _ => "law.op.embargo_off" }, &[("country", country(k)), ("good", g.as_deref().map(good).unwrap_or_default())]),
        LawOp::Border { country: k, matter, level, rate, quota } => fill(&format!("law.op.border.{matter}.{level}"), &[("country", k.as_deref().map_or_else(|| word("border.everyone".into()), country)), ("rate", pct(*rate)), ("quota", trim_num(*quota, 1))]),
        LawOp::ExportBan { good: g, on } => fill(if *on { "law.op.export_ban" } else { "law.op.export_ban_off" }, &[("good", good(g))]),
        LawOp::Subsidy { industry: i, rate } => fill(if *rate == 0.0 { "law.op.subsidy_off" } else if *rate > 0.0 { "law.op.subsidy" } else { "law.op.subsidy_tax" }, &[("industry", industry(i)), ("rate", pct(rate.abs()))]),
        LawOp::GoodLegality { good: g, legal } => fill(if *legal { "law.op.legalize" } else { "law.op.outlaw" }, &[("good", good(g))]),
        LawOp::PriceControl { good: g, max_price } => match max_price { Some(p) => fill("law.op.price_control", &[("good", good(g)), ("price", pct(*p))]), None => fill("law.op.price_control_off", &[("good", good(g))]) },
        LawOp::Nationalize { firm, compensation } => fill("law.op.nationalize", &[("firm", w.name(data, EntityRef::Firm(*firm), lang)), ("x", pct(*compensation))]),
        LawOp::Privatize { firm, share } => fill("law.op.privatize", &[("firm", w.name(data, EntityRef::Firm(*firm), lang)), ("x", pct(*share))]),
        LawOp::Program { name, target, budget, months, .. } => {
            let key = format!("group.{target}");
            let who = data.text(lang, &key);
            fill(if who == key { "law.op.program_all" } else { "law.op.program" }, &[("name", name.clone()), ("target", who.to_string()), ("budget", pct(*budget)), ("months", months.to_string())])
        }
        LawOp::CancelProgram { name } => fill("law.op.cancel_program", &[("name", name.clone())]),
        LawOp::Institution { provider, funding, access, scope, months, compensation, .. } => {
            let mut v: Vec<String> = vec![];
            if *provider == Some(Provider::Nobody) { v.push(word("law.op.inst.gone".into())); }
            else {
                if let Some(x) = provider { v.push(fill("law.op.inst.provider", &[("x", word(format!("provider.{}", x.id())))])); }
                if let Some(x) = funding { v.push(fill("law.op.inst.funding", &[("x", word(format!("funding.{}", x.id())))])); }
                if let Some(x) = access { v.push(fill("law.op.inst.access", &[("x", word(format!("access.{}", x.id())))])); }
                if let Some(x) = scope.filter(|x| (x - 1.0).abs() > 1e-6) { v.push(fill("law.op.inst.scope", &[("x", pct(x))])); }
            }
            if *months > 0 { v.push(fill("law.op.inst.months", &[("x", months.to_string())])); }
            if *compensation > 0.0 { v.push(fill("law.op.inst.compensation", &[("x", pct(*compensation))])); }
            fill("law.op.inst", &[("name", what(op)), ("changes", v.join(", "))])
        }
        LawOp::IndustryRule { rule, compensation, months, .. } => fill(&format!("law.op.industry.{}", rule.id()), &[("industry", what(op)), ("x", pct(*compensation)), ("later", later(*months))]),
        LawOp::Ban { on, penalty, enforcement, months, .. } => fill(if *on { "law.op.ban" } else { "law.op.ban_off" }, &[("x", what(op)), ("penalty", word(format!("penalty.{}", penalty.id()))), ("force", pct(*enforcement)), ("later", later(*months))]),
        LawOp::Levy { base, who, rate, amount, above, .. } => {
            let whom = if who.is_empty() { String::new() } else { let g = format!("group.{who}"); let t = word(g.clone()); fill("law.op.levy_who", &[("who", if t == g { word(format!("levy.who.{who}")) } else { t })]) };
            let taken = data.book.matter("levy", base).is_some_and(|m| m.count > 0.0);
            fill(if *rate <= 0.0 && *amount <= 0.0 { "law.op.levy_off" } else if *amount > 0.0 { if taken { "law.op.levy_each" } else { "law.op.levy_amount" } } else { "law.op.levy" }, &[("x", what(op)), ("rate", pct(*rate)), ("amount", cash(*amount)), ("who", if *above > 0.0 { format!("{whom}{}", fill("law.op.levy_above", &[("x", cash(*above))])) } else { whom })])
        }
        LawOp::Benefit { who, amount, condition, .. } => {
            let need = if condition.is_empty() { String::new() } else { fill("law.op.benefit_if", &[("x", word(format!("condition.{condition}")))]) };
            fill(if *amount <= 0.0 { "law.op.benefit_off" } else if who == "newborn" { "law.op.benefit_once" } else { "law.op.benefit" }, &[("x", what(op)), ("amount", cash(*amount)), ("need", need)])
        }
        LawOp::Limit { matter, min, max, on, months, .. } => {
            let unit = data.book.matter("limit", matter).map_or("none", |m| m.unit.as_str());
            let show = |v: f64| match unit { "share" => pct(v), "money" => cash(v * mean), "none" => String::new(), u => fill(&format!("law.limit.{u}"), &[("x", trim_num(v, 1))]) };
            let key = if !on { "law.op.limit_off" } else if unit == "none" { "law.op.limit_on" } else if min.is_some() { "law.op.limit_min" } else { "law.op.limit_max" };
            fill(key, &[("x", what(op)), ("v", min.or(*max).map_or(String::new(), show)), ("later", later(*months))])
        }
        LawOp::Declaration { on, .. } => fill(if *on { "law.op.declaration" } else { "law.op.declaration_off" }, &[("x", what(op))]),
        LawOp::Amnesty { who, share, months } => fill(match (*share < 0.995, *months > 0) { (false, false) => "law.op.amnesty", (true, false) => "law.op.amnesty_share", (false, true) => "law.op.amnesty_short", _ => "law.op.amnesty_both" }, &[("who", word(format!("freed.{who}"))), ("share", pct(*share)), ("months", months.to_string())]),
        LawOp::ChangeRegime { regime } => fill("law.op.change_regime", &[("regime", data.text(lang, &format!("regime.{}", regime_id(*regime))).to_string())]),
        LawOp::TermLength { months } => fill("law.op.term_length", &[("months", months.to_string())]),
        LawOp::BanParty { party, on } => fill(if *on { "law.op.ban_party" } else { "law.op.ban_party_off" }, &[("party", c.map_or_else(|| party.to_string(), |c| w.name(data, EntityRef::Party(c, *party), lang)))]),
    }).collect()
}
pub fn regime_id(r: Regime) -> &'static str {
    match r {
        Regime::Parliamentary => "parliamentary", Regime::SemiPresidential => "semi_presidential", Regime::Presidential => "presidential", Regime::ConstitutionalMonarchy => "constitutional_monarchy", Regime::AbsoluteMonarchy => "absolute_monarchy",
        Regime::OneParty => "one_party", Regime::Theocracy => "theocracy", Regime::Junta => "junta", Regime::Autocracy => "autocracy",
    }
}

pub fn changes(c: &Country, data: &GameData, ops: &[LawOp]) -> Vec<(PolicyId, f64, f64, f64)> {
    ops.iter().filter_map(|o| match o {
        LawOp::SetPolicy { policy, value } => { let p = data.find_policy(policy)?; let d = &data.policies[p.i()]; let old = c.enacted(data, p); Some((p, old, *value, (value - old) / span(d))) }
        _ => None,
    }).collect()
}
pub fn span(d: &PolicyDef) -> f64 {
    match d.unit.as_str() { "rate" | "gdp" | "wage" => (d.default * 1.5).max((d.max - d.min) * 0.12).min(d.max - d.min), "years" => (d.max - d.min) * 0.5, _ => d.max - d.min }
}
pub fn size(c: &Country, data: &GameData, ops: &[LawOp]) -> f64 {
    let pol: f64 = changes(c, data, ops).iter().map(|(p, _, _, d)| d.abs() * (0.35 + axis_norm(&data.policies[p.i()].axes))).sum();
    let other: f64 = ops.iter().map(|o| match o {
        LawOp::SetPolicy { .. } => 0.0, LawOp::ChangeRegime { .. } => 1.0, LawOp::BanParty { .. } => 0.6, LawOp::Nationalize { compensation, .. } => 0.35 + 0.3 * (1.0 - compensation), LawOp::Privatize { share, .. } => 0.3 * share,
        LawOp::TermLength { .. } => 0.3, LawOp::Embargo { good, .. } => if good.is_some() { 0.2 } else { 0.5 }, LawOp::Tariff { good, country, rate } => rate.min(1.0) * match (country, good) { (None, None) => 0.8, (Some(_), None) => 0.4, _ => 0.2 },
        LawOp::Program { budget, .. } => (budget * 25.0).min(0.8), LawOp::Subsidy { rate, .. } => rate.abs() * 0.6, LawOp::PriceControl { .. } => 0.25, LawOp::GoodLegality { .. } => 0.3, LawOp::ExportBan { .. } => 0.2, LawOp::Border { level, .. } => 0.08 + 0.3 * Bar::parse(level).map_or(0.0, Bar::weight), LawOp::CancelProgram { .. } => 0.1,
        LawOp::Institution { institution, months, .. } => match (c.institutions.list.get(institution), data.book.institution(institution)) { (Some(i), Some(d)) => { let new = statute::change(i.now, o); (0.6 * d.weight * ((new.market() - i.now.market()).abs() + (new.presence() - i.now.presence()).abs()).min(1.8)) / (1.0 + *months as f64 / 240.0) } _ => 0.0 },
        LawOp::IndustryRule { rule, compensation, .. } => match rule { Rule::State | Rule::Monopoly => 0.5 + 0.5 * (1.0 - compensation), Rule::Closed => 0.6, Rule::Private => 0.35, Rule::Normal => 0.1, _ => 0.2 },
        LawOp::Ban { subject, penalty, .. } => 0.15 + 0.45 * data.book.matter("ban", subject).map_or(0.5, |m| m.demand) + 0.2 * (penalty.weight() - 0.35).max(0.0),
        LawOp::Limit { matter, .. } => data.book.matter("limit", matter).map_or(0.2, |m| 0.08 + 0.35 * axis_norm(&m.axes)),
        LawOp::Levy { .. } | LawOp::Benefit { .. } => 0.1, LawOp::Declaration { .. } => 0.04, LawOp::Amnesty { who, share, months } => { let x = &c.society.prisons; let (held, wait) = x.touched(who, *share, *months); let r = prison_rules(data); r.size[0] + r.size[1] * (held.iter().chain(&wait).sum::<f64>() / x.total().max(1e-9)).min(1.0) }
    }).sum();
    let shock = reform::outlooks(c, data, ops);
    let other = other + reform::chaos(&shock) * 1.2 + (shock.yearly.abs() / c.econ.m.gdp.max(1.0) * 14.0).min(0.9);
    1.0 - (-(pol + other) * 1.4).exp()
}
pub fn axis_norm(a: &Views) -> f64 { a.iter().map(|x| x * x).sum::<f64>().sqrt() }

pub fn fiscal(c: &Country, data: &GameData, ops: &[LawOp]) -> f64 {
    let base = |id: &str| match id { "vat" => 0.4, "vat_food" => 0.06, "income_tax_low" => 0.08, "income_tax_mid" => 0.2, "income_tax_high" => 0.1, "social_contributions" => 0.42, "corporate_tax" => 0.12, "property_tax" => 1.2, "capital_gains_tax" => 0.03, "tariff_general" => 0.12, "carbon_tax" => 0.01, "excise_fuel" => 0.012, "excise_alcohol_tobacco" => 0.008, "bank_levy" => 0.6, "resource_royalty" => 0.03, _ => 0.0 };
    let old = c.regions.iter().map(|r| r.pop.aged(65, 85)).sum::<f64>() / c.population().max(1.0);
    let rich = || { let (t, x) = (ni_core::tail::Tails::of(data), Crowd::of(c)); move |r: f64| r * (1.0 - t.wealth_lost(r)) * t.wealth(x.gdp, x.all, t.wealth_floor(c, x.gdp, x.all)).money / x.gdp.max(1e-9) };
    changes(c, data, ops).iter().map(|(p, a, b, _)| { let d = &data.policies[p.i()]; if d.id == "wealth_tax" { let f = rich(); return f(*a) - f(*b); } match (d.domain.as_str(), d.unit.as_str()) {
        ("tax", _) | ("trade", "rate") => -(b - a) * base(&d.id),
        (_, "gdp") => b - a,
        _ => match d.id.as_str() { "pension_level" => (b - a) * old * 0.55, "retirement_age" => -(b - a) * 0.0025, "child_benefit" => (b - a) * 0.1, "unemployment_benefit" => (b - a) * c.econ.m.unemployment * 0.25, "social_assistance" => (b - a) * 0.05, "public_wages" => (b - a) * 0.09, _ => 0.0 },
    } }).sum::<f64>() + ops.iter().map(|o| match o { LawOp::Program { budget, .. } => *budget, LawOp::Subsidy { rate, .. } => rate * 0.01, _ => 0.0 }).sum::<f64>() - reform::outlooks(c, data, ops).yearly / c.econ.m.gdp.max(1.0)
}

pub fn decree_cost(c: &Country, data: &GameData, date: Date, ops: &[LawOp]) -> Option<f64> {
    let p = &c.politics;
    let exec = c.policy(data.policy("executive_power"));
    let emergency = p.emergency.is_some_and(|e| e >= date);
    let auth = !p.regime.democratic();
    let mut cost = 0.0;
    for op in ops {
        let own = match op {
            LawOp::SetPolicy { policy, .. } => data.find_policy(policy).is_some_and(|i| data.policies[i.i()].basis == "decree"),
            LawOp::Embargo { .. } | LawOp::ExportBan { .. } | LawOp::Border { .. } => true,
            LawOp::Tariff { .. } => exec > 0.6,
            _ => false,
        };
        if own { continue; }
        let s = size(c, data, std::slice::from_ref(op));
        let big = crate::parliament::constitutional(c, data, std::slice::from_ref(op));
        if auth { cost += s * (0.03 + 0.05 * (1.0 - exec)) + if big { 0.05 } else { 0.0 }; }
        else if big { return None; }
        else if emergency { cost += 0.02 + s * 0.12; }
        else if exec > 0.75 { cost += 0.02 + s * 0.15; }
        else { return None; }
    }
    Some(cost)
}

pub fn average_pay(c: &Country) -> f64 { if c.econ.m.wage > 1e-9 { c.econ.m.wage } else { reform::Crowd::of(c).mean } }
