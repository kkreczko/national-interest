use ni_core::prelude::*;
use std::{collections::BTreeMap, path::Path, sync::Arc};

fn walk(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => if let Some(x) = s.strip_prefix("order:") { out.push(x.to_string()); },
        Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
        Value::Object(m) => m.values().for_each(|x| walk(x, out)),
        _ => {}
    }
}

#[test]
fn every_order_in_a_crisis_names_a_real_action_and_a_real_choice() {
    let d = Arc::new(GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path()).unwrap());
    let e = ni_server::new_engine(d.clone(), 1, "en");
    let actions: BTreeMap<String, ActionDef> = e.actions().map(|a| (a.id.clone(), a.clone())).collect();
    let mut orders = vec![];
    walk(&d.extra("politics/crises.json").unwrap(), &mut orders);
    assert!(orders.len() > 10, "{}", orders.len());
    let mut bad = vec![];
    for o in &orders {
        let (id, rest) = o.split_once(':').unwrap_or((o, "{}"));
        let Some(a) = actions.get(id) else { bad.push(format!("no action {id}")); continue };
        let given: Value = serde_json::from_str(rest).unwrap();
        for (k, v) in given.as_object().unwrap() {
            let Some(p) = a.params.iter().find(|p| p.id == *k) else { bad.push(format!("{id}: no parameter {k}")); continue };
            if let (ParamKind::Choice { options }, Some(v)) = (&p.kind, v.as_str()) { if !options.iter().any(|x| x == v) { bad.push(format!("{id}: {k} cannot be {v}")); } }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
