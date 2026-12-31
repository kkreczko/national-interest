use EntityRef as E;
use ni_core::prelude::*;
use ni_people::interest::{self, chest};
use std::{collections::BTreeMap, sync::Arc};

const KEYS: [&str; 4] = ["people.campaign_accounts", "people.campaign_out", "people.campaign_front", "people.campaign_quiet"];
struct Row { iso: String, party: u8, sum: f64 }
struct End { votes: f64, seats: u32, all: u32, told: Option<([f64; 3], [i32; 3])>, found: Option<(i32, &'static str)> }

fn play(data: &Arc<GameData>, seed: u64, size: Option<f64>, way: &str, lead: i32, after: i32) -> BTreeMap<u16, (Row, End)> {
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    e.step_month(&[]);
    let start = e.world.date;
    let vote = start.plus(lead);
    let mut rows: BTreeMap<u16, Row> = BTreeMap::new();
    let ids: Vec<CountryId> = e.world.countries.iter().filter(|c| c.full() && c.politics.regime.democratic() && c.politics.parties.len() > 1).map(|c| c.id).collect();
    for c in ids {
        let Some(me) = interest::leader(&e.world, c) else { continue };
        let co = e.world.country(c);
        let own = campaign_money(data, co);
        let Some(party) = (0..own.len()).filter(|i| co.politics.parties[*i].live() && !co.politics.governing(*i as u8) && chest::head(&e.world, c, *i as u8, None).is_some()).max_by(|a, b| co.politics.parties[*a].polls.total_cmp(&co.politics.parties[*b].polls)) else { continue };
        let sum = size.unwrap_or(0.0) * own[party];
        let (iso, rich) = (co.iso3.clone(), 20.0 * own[party]);
        e.world.country_mut(c).politics.next_election = Some(vote);
        let p = e.world.person_mut(me);
        p.fortune.assets.push(Asset { kind: AssetKind::Cash, place: c, value: rich, declared: true, trace: 0.2, dirty: 0.0, frozen: None });
        p.wealth += rich;
        p.fortune.seen += rich;
        if size.is_some() {
            let via = if way == "between" { chest::go_between(&e.world, c, me, chest::head(&e.world, c, party as u8, Some(me))) } else { None };
            let mut ask = json!({"amount": sum, "party": E::Party(c, party as u8), "way": way});
            if let Some(v) = via { ask["via"] = json!(E::Person(v)); }
            match e.execute(Command::new(c, Source::System, "people.fund_campaign", ask)) { Ok(o) if o.key == "result.people.fund_campaign" => {}, _ => continue }
        }
        rows.insert(c.0, Row { iso, party: party as u8, sum });
    }
    let mut found: BTreeMap<u16, (i32, &'static str)> = BTreeMap::new();
    for _ in 0..lead + after {
        e.step_month(&[]);
        let date = e.world.date;
        for x in e.world.events.iter().rev().take_while(|x| x.date >= date.plus(-1)) { for (c, r) in &rows { let id = CountryId(*c); if let Some(k) = KEYS.iter().find(|k| x.key == **k && x.entities.contains(&E::Party(id, r.party))) { found.entry(*c).or_insert((date.months_since(start), k)); } } }
    }
    rows.into_iter().filter_map(|(c, r)| {
        let p = &e.world.country(CountryId(c)).politics;
        let v = p.elections.iter().find(|x| x.kind == ElectionKind::Parliament && x.date > start)?;
        let told = v.chests.iter().find(|k| k.party == r.party).map(|k| (k.votes, k.seats));
        let end = End { votes: v.votes.get(r.party as usize).copied()?, seats: v.seats.get(r.party as usize).copied()?, all: v.seats.iter().sum(), told, found: found.get(&c).copied() };
        Some((c, (r, end)))
    }).collect()
}
fn mid(mut v: Vec<f64>) -> [f64; 3] { v.sort_by(f64::total_cmp); if v.is_empty() { return [f64::NAN; 3]; } let q = |k: f64| v[((v.len() - 1) as f64 * k).round() as usize]; [q(0.1), q(0.5), q(0.9)] }

fn main() {
    let arg = |i: usize| std::env::args().nth(i);
    let seeds: Vec<u64> = arg(1).unwrap_or("74,75,76".into()).split(',').filter_map(|s| s.parse().ok()).collect();
    let (lead, after) = (arg(2).and_then(|s| s.parse().ok()).unwrap_or(4), arg(3).and_then(|s| s.parse().ok()).unwrap_or(11));
    let runs: Vec<(String, f64)> = arg(4).unwrap_or("quiet:0.000001,quiet:0.02,quiet:0.2,quiet:1,quiet:4,between:1".into()).split(',').map(|s| { let (a, b) = s.split_once(':').expect("way:size"); (a.into(), b.parse().expect("size")) }).collect();
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    for seed in seeds {
        let base = play(&data, seed, None, "quiet", lead, after);
        println!("seed {seed}: {} states vote with no gift", base.len());
        for (way, size) in &runs {
            let x = play(&data, seed, Some(*size), way, lead, after);
            let (mut told, mut real, mut seats, mut moved, mut when) = (vec![], vec![], vec![], vec![], vec![]);
            let mut how: BTreeMap<&str, usize> = BTreeMap::new();
            let mut n = 0;
            for (c, (r, y)) in &x {
                let Some((q, z)) = base.get(c) else { continue };
                if q.party != r.party { continue; }
                n += 1;
                if let Some(k) = y.told { told.push(100.0 * k.0[0]); seats.push(k.1[0] as f64); }
                real.push(100.0 * (y.votes - z.votes));
                moved.push(100.0 * (y.seats as f64 / y.all.max(1) as f64 - z.seats as f64 / z.all.max(1) as f64));
                if let Some((m, k)) = y.found { when.push((m - lead) as f64); *how.entry(k).or_default() += 1; }
                if y.found.is_none() && *size >= 1.0 { println!("    not found: {} sum {:.2}", r.iso, r.sum); }
            }
            let ups = real.iter().filter(|v| **v > 0.0).count();
            let still = seats.iter().filter(|v| **v == 0.0).count();
            println!("  {way} x{size}: {n} states; counted effect in points {:.3?}; seats {:?}, none moved in {still} of {}; against the run with no gift: votes {:.3?}, up in {ups} of {n}, part of the chamber {:.3?}; found {} of {n}, months after the vote {:?}, by {how:?}", mid(told), mid(seats.clone()), seats.len(), mid(real), mid(moved), when.len(), mid(when.clone()));
        }
    }
}
