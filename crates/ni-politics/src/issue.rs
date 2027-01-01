use crate::{agenda, parliament, reform};
use ni_core::{model::faith_index, prelude::*};
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
struct Book { answers: BTreeMap<String, String>, against: BTreeMap<String, Vec<String>>, eases: BTreeMap<String, (String, f64)> }

#[derive(Clone, Debug, PartialEq)]
pub struct Live { pub issue: Option<String>, pub share: f64, pub weight: f64 }

fn book(data: &GameData) -> &'static Book {
    data.table(|d| serde_json::from_value::<Book>(d.extra("politics/issues.json").expect("data/politics/issues.json is missing")).expect("data/politics/issues.json does not hold every rule"))
}
pub fn answered(data: &GameData) -> impl Iterator<Item = (&'static str, &'static str)> { book(data).answers.iter().map(|(k, v)| (k.as_str(), v.as_str())) }

fn own_faith(c: &Country, faiths: &[String]) -> bool {
    let list: Vec<usize> = faiths.iter().filter_map(|f| faith_index(f)).collect();
    let (theirs, all) = c.regions.iter().fold((0.0, 0.0), |a, r| { let n = r.pop.total(); (a.0 + n * list.iter().map(|i| r.pop.faith.share[*i]).sum::<f64>(), a.1 + n) });
    theirs > all / 2.0
}

pub fn live(w: &World, data: &GameData, c: CountryId, op: &LawOp) -> Option<Live> {
    if parliament::lifts(op) || !matches!(op, LawOp::Ban { .. } | LawOp::Limit { .. } | LawOp::Levy { .. } | LawOp::Benefit { .. }) { return None; }
    let (k, list) = (book(data), &w.country(c).society.issues);
    let top = list.iter().map(|i| i.1).fold(0.0, f64::max);
    let weight = |k: &str| list.iter().find(|i| i.0.trim_start_matches("issue.") == k).map_or(0.0, |i| i.1);
    let key = reform::subject_key(data, op);
    let id = key.strip_prefix("matter.").unwrap_or(&key);
    if k.against.get(id).is_some_and(|f| own_faith(w.country(c), f)) { return Some(Live { issue: None, share: 0.0, weight: 0.0 }); }
    let answer = k.answers.get(id).map(String::as_str);
    if top <= 0.0 && !matches!(answer, Some("meddling" | "threat")) { return None; }
    if let Some(a) = answer {
        let (share, weight) = match a {
            "meddling" => (w.info.unmasked.iter().filter(|u| u.against == c && u.by != c).map(|u| u.weight).fold(0.0, f64::max).clamp(0.0, 1.0), 0.0),
            "threat" => (agenda::threat(data, w, c), 0.0),
            a => (weight(a) / top, weight(a)),
        };
        return Some(Live { issue: Some(format!("issue.{a}")), share, weight });
    }
    let eased = id.split_once('.').and_then(|(kind, id)| data.book.matter(kind, id)).into_iter().flat_map(|m| &m.effects).filter_map(|(e, by)| k.eases.get(e).filter(|x| x.1 * by > 0.0)).map(|x| weight(&x.0) / top).reduce(f64::max);
    Some(Live { issue: None, share: eased.unwrap_or_else(|| list.iter().map(|i| i.1 / top).sum::<f64>() / list.len() as f64), weight: 0.0 })
}
