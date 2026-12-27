use ni_core::prelude::*;

fn fits(e: &Engine, c: CountryId, key: &str, want: &Value, op: &Value) -> bool {
    let rate = if matches!(op["op"].as_str(), Some("benefit" | "levy")) { e.world.country(c).currency.per_usd } else { 1.0 };
    let now = || op["policy"].as_str().and_then(|p| e.data.find_policy(p)).map(|p| e.world.country(c).policies[p.i()]);
    let near = |a: f64, b: f64| (a - b).abs() <= 0.02 * b.abs().max(0.05);
    let have = &op[key];
    match (key, want) {
        ("times", Value::Array(r)) => now().zip(op["value"].as_f64()).is_some_and(|(n, v)| { let t = v / n.max(1e-9); t >= r[0].as_f64().unwrap() - 0.005 && t <= r[1].as_f64().unwrap() + 0.005 }),
        ("plus", Value::Number(d)) => now().zip(op["value"].as_f64()).is_some_and(|(n, v)| (v - n - d.as_f64().unwrap()).abs() < 1e-3),
        (_, Value::Array(r)) if r.iter().all(Value::is_number) => have.as_f64().map(|x| if key == "amount" { x * rate } else { x }).is_some_and(|x| x >= r[0].as_f64().unwrap() - 1e-6 && x <= r[1].as_f64().unwrap() + 1e-6),
        (_, Value::Array(r)) => r.contains(have),
        (_, Value::Number(x)) => have.as_f64().is_some_and(|h| near(if key == "amount" { h * rate } else { h }, x.as_f64().unwrap())),
        (_, w) => have == w,
    }
}
pub fn matches(e: &Engine, c: CountryId, want: &Value, op: &Value) -> bool { want.as_object().is_some_and(|m| m.iter().all(|(k, v)| fits(e, c, k, v, op))) }

pub struct Verdict { pub wanted: usize, pub met: usize, pub wrong: Vec<String> }
impl Verdict { pub fn right(&self) -> bool { self.wrong.is_empty() } }

pub fn law(e: &Engine, c: CountryId, case: &Value, r: &Value) -> Verdict {
    let empty = vec![];
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let ops = r["ops"].as_array().unwrap_or(&empty);
    let mut out = Verdict { wanted: 0, met: 0, wrong: vec![] };
    let mut need = |ok: bool, what: String| { out.wanted += 1; if ok { out.met += 1; } else { out.wrong.push(what); } };
    for w in list(&case["want"]) { need(list(&w).iter().any(|m| ops.iter().any(|o| matches(e, c, m, o))), format!("missing {}", list(&w)[0])); }
    let deeds: Vec<Value> = list(&r["actions"]).iter().map(|a| a["action"].clone()).collect();
    for d in list(&case["deeds"]) { need(deeds.contains(&d), format!("no decision {d}")); }
    for m in list(&case["never"]) { need(!ops.iter().any(|o| matches(e, c, &m, o)), format!("forbidden {m}")); }
    let real = |i: usize| r["parts"][i]["symbolic"] != true && !["ban", "levy", "limit"].iter().any(|k| ops[i]["op"] == *k && ["subject", "base", "matter"].iter().any(|f| ops[i][*f] == "other"));
    let working = (0..ops.len()).filter(|i| real(*i)).count();
    if case["hollow"] == true { need(working == 0, format!("{working} working changes in a text that has none")); need(!list(&r["unsupported"]).is_empty() || !ops.is_empty() || !deeds.is_empty(), "nothing was said about it".into()); }
    if case["only"] == true { need(ops.len() == 1, format!("{} changes instead of one", ops.len())); }
    if let Some(n) = case["lost"].as_u64() { need(list(&r["unsupported"]).len() as u64 >= n, "a lost part was not admitted".into()); }
    out
}
