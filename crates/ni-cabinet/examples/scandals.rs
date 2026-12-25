use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = a.first().and_then(|x| x.parse().ok()).unwrap_or(1);
    let years: i32 = a.get(1).and_then(|x| x.parse().ok()).unwrap_or(8);
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let ids: Vec<CountryId> = a.get(2).map_or("POL,TUR", |x| x.as_str()).split(',').map(|k| data.find_country(k).expect("country")).collect();
    for full in [false, true] {
        let mut e = ni_server::new_engine(data.clone(), seed, "en");
        if full { for c in &ids { for to in [Controller::Player { player: 0 }, Controller::Algorithm] { e.execute(ni_server::game::control(&data, *c, &to)).expect("control"); } } }
        let mut found: Vec<BTreeMap<String, usize>> = vec![BTreeMap::new(); ids.len()];
        let mut pool = vec![[0.0; 4]; ids.len()];
        for _ in 0..years * 12 {
            let from = e.world.events.last().map_or(0, |x| x.id + 1);
            let was: BTreeMap<PersonId, String> = e.world.people.iter().filter(|p| ids.contains(&p.country)).map(|p| {
                let w = &e.world;
                let lead = w.country(p.country).politics.parties.iter().any(|q| q.leader == Some(p.id));
                let rank = if p.office.is_some() { "office" } else if lead { "leader" } else if p.roles.contains(&Role::Mp) { if p.backbench { "backbench" } else { "deputy" } } else if p.roles.contains(&Role::Senator) { "senator" } else if p.roles[0] == Role::Politician { "politician" } else { "other" };
                (p.id, rank.to_string())
            }).collect();
            e.step_month(&[]);
            let w = &e.world;
            for x in w.events.iter().filter(|x| x.id >= from && x.key == "people.scandal") {
                let Some(n) = ids.iter().position(|c| x.countries.first() == Some(c)) else { continue };
                let Some(EntityRef::Person(p)) = x.entities.first() else { continue };
                let op = w.ops.iter().find(|o| o.kind == "disclose" && o.target == EntityRef::Person(*p));
                let way = op.map_or("press".to_string(), |o| if o.actor == ids[n] { "own service".into() } else { "foreign service".into() });
                *found[n].entry(format!("{} by {way}", was.get(p).cloned().unwrap_or("new".into()))).or_default() += 1;
            }
            for (n, c) in ids.iter().enumerate() {
                let seen = |p: &&Person| p.country == *c && p.active() && p.influence > 0.3 && !p.backbench;
                pool[n][0] += w.people.iter().filter(|p| p.country == *c && p.active()).count() as f64;
                pool[n][1] += w.people.iter().filter(seen).count() as f64;
                pool[n][2] += w.people.iter().filter(seen).flat_map(|p| p.secrets.iter().filter(|s| !s.public)).count() as f64;
                pool[n][3] += w.country(*c).media.len() as f64;
            }
        }
        let k = (years * 12) as f64;
        for (n, c) in ids.iter().enumerate() {
            println!("{} seed {seed} {}: {} scandals; on average {:.0} people, {:.0} in the eye of the press with {:.0} secrets, {:.0} outlets", e.world.country(*c).iso3, if full { "full chamber" } else { "sampled" }, found[n].values().sum::<usize>(), pool[n][0] / k, pool[n][1] / k, pool[n][2] / k, pool[n][3] / k);
            println!("    {}", found[n].iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", "));
        }
    }
}
