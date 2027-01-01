use ni_core::prelude::*;
use std::collections::BTreeMap;

pub struct Family { pub id: String, pub hierarchy: f64, pub zeal: f64 }
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Flight { pub fled: [f64; 2], pub back: f64, pub stay: f64, pub amid: f64, pub calm: f64, pub settle: f64, pub fields: f64, pub memory: f64, pub host_most: f64, pub host_year: f64, pub keep: crate::refuge::Keep }
pub struct Stat { pub faiths: Vec<Family>, pub laws: BTreeMap<String, Vec<(usize, f64)>>, pub school: f64, pub flight: Flight }

pub fn stat(d: &GameData) -> &'static Stat {
    d.table(|d| load(d))
}
fn load(d: &GameData) -> Stat {
    let v = d.extra("society/faith.json").unwrap_or_default();
    let faiths: Vec<Family> = FAITHS.iter().map(|k| { let x = &v["faiths"][*k]; Family { id: x["family"].as_str().unwrap_or("none").into(), hierarchy: x["hierarchy"].as_f64().unwrap_or(0.3), zeal: x["zeal"].as_f64().unwrap_or(0.4) } }).collect();
    let laws = v["laws"].as_object().into_iter().flatten().map(|(law, m)| {
        let hit = (0..FAITHS.len()).filter_map(|i| m.get(FAITHS[i]).or(m.get(&faiths[i].id)).or(m.get("all").filter(|_| i != SECULAR)).and_then(Value::as_f64).map(|x| (i, x))).collect();
        (law.clone(), hit)
    }).collect();
    Stat { faiths, laws, school: v["laws"]["religion_school"]["main"].as_f64().unwrap_or(0.14), flight: serde_json::from_value(d.extra("conflict/displacement.json").unwrap_or_default()).unwrap_or_else(|e| panic!("data/conflict/displacement.json: {e}")) }
}
pub fn kin(a: &Flock, b: &Flock, st: &Stat) -> f64 {
    let same: f64 = (0..SECULAR).map(|i| a[i].min(b[i])).sum();
    let mut wide = 0.0;
    for (i, f) in st.faiths.iter().enumerate().take(SECULAR) {
        if st.faiths[..i].iter().any(|x| x.id == f.id) { continue; }
        let all = |v: &Flock| (i..SECULAR).filter(|j| st.faiths[*j].id == f.id).map(|j| v[j]).sum::<f64>();
        wide += all(a).min(all(b));
    }
    same + 0.3 * (wide - same)
}
pub fn km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (p, q, l) = (a.0.to_radians(), b.0.to_radians(), (b.1 - a.1).to_radians());
    6371.0 * (p.sin() * q.sin() + p.cos() * q.cos() * l.cos()).clamp(-1.0, 1.0).acos()
}
