use ni_core::prelude::*;

#[derive(Clone, Debug, serde::Serialize)]
pub struct Figure { pub param: String, pub policy: Option<String>, pub unit: String, pub value: f64, pub min: f64, pub max: f64 }

fn law(data: &GameData, params: &Value) -> Option<(usize, PolicyId)> {
    params["ops"].as_array()?.iter().enumerate().find_map(|(i, o)| (o["op"] == "set_policy").then(|| data.find_policy(o["policy"].as_str()?)).flatten().filter(|p| data.policies[p.i()].unit != "bool").map(|p| (i, p)))
}

pub fn of(ctx: &Ctx, action: &str, params: &Value) -> Option<Figure> {
    if params["ops"].is_array() {
        let (i, p) = law(ctx.data, params)?;
        let d = &ctx.data.policies[p.i()];
        return Some(Figure { param: "ops".into(), policy: Some(d.id.clone()), unit: d.unit.clone(), value: params["ops"][i]["value"].as_f64()?, min: d.min, max: d.max });
    }
    let s = ctx.systems.iter().find(|s| action.split('.').next() == Some(s.id()))?;
    s.actions(ctx.data).into_iter().find(|a| a.id == action)?.params.into_iter().find_map(|p| match p.kind {
        ParamKind::Number { min, max, unit } if !matches!(unit.as_str(), "index" | "id") => params[&p.id].as_f64().map(|value| Figure { param: p.id.clone(), policy: None, unit, value, min, max }),
        _ => None,
    })
}

pub fn with(ctx: &Ctx, action: &str, params: &Value, to: f64) -> Result<Value, String> {
    let f = of(ctx, action, params).ok_or("this order holds no figure that could be changed")?;
    if !(f.min..=f.max).contains(&to) { return Err("the figure lies outside what this order allows".into()); }
    let mut out = params.clone();
    match law(ctx.data, params) { Some((i, _)) => out["ops"][i]["value"] = json!(to), None => out[&f.param] = json!(to) }
    Ok(out)
}
