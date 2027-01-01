use ni_core::prelude::*;
use ni_people::near::{Circle, Near};
use std::collections::BTreeMap;

pub struct Entry<'a> { pub head: &'a Event, pub rest: Vec<&'a Event>, pub near: Near }
impl Entry<'_> {
    pub fn ids(&self) -> Vec<u32> { self.rest.iter().map(|e| e.id).collect() }
}

fn heavier(a: &Event, b: &Event) -> std::cmp::Ordering { b.importance.total_cmp(&a.importance).then(a.id.cmp(&b.id)) }

pub fn same<'a>(d: &GameData, circle: Option<&Circle>, list: impl IntoIterator<Item = &'a Event>) -> Vec<Entry<'a>> { join(circle, list, |e, _| e.about(d)) }
pub fn months<'a>(circle: Option<&Circle>, list: impl IntoIterator<Item = &'a Event>) -> Vec<Entry<'a>> {
    join(circle, list, |e, near| format!("{}|{}|{}", e.date.0, near.id(), e.key))
}
fn join<'a>(circle: Option<&Circle>, list: impl IntoIterator<Item = &'a Event>, key: impl Fn(&Event, Near) -> String) -> Vec<Entry<'a>> {
    let mut groups: BTreeMap<String, (Near, Vec<&Event>)> = BTreeMap::new();
    for e in list {
        let near = circle.map_or(Near::World, |c| c.event(e));
        let g = groups.entry(key(e, near)).or_insert((near, vec![]));
        g.0 = g.0.min(near);
        g.1.push(e);
    }
    let mut out: Vec<Entry> = groups.into_values().map(|(near, mut v)| { v.sort_by(|a, b| heavier(a, b)); Entry { head: v.remove(0), rest: v, near } }).collect();
    out.sort_by(|a, b| b.head.date.cmp(&a.head.date).then((a.near != Near::Own, !a.near.concerns()).cmp(&(b.near != Near::Own, !b.near.concerns()))).then(heavier(a.head, b.head)));
    out
}
