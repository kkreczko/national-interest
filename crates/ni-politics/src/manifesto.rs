use crate::{government, laws, support};
use ni_core::prelude::*;

pub const POLICY: &str = "immigration";

#[derive(serde::Deserialize)]
pub struct Rules { pub voters: f64, pub voters_bound: [f64; 2], pub pull: f64 }
pub fn rules(data: &GameData) -> &'static Rules { data.table(|d| serde_json::from_value(d.extra("politics/programme.json").expect("data/politics/programme.json")).expect("data/politics/programme.json")) }

#[derive(Clone, Copy, Debug, Default)]
pub struct Stance { pub own: f64, pub voters: f64, pub worry: f64, pub hands: f64, pub level: f64 }

pub fn owners(c: &Country, data: &GameData, party: u8) -> f64 {
    let k = GroupKind::Entrepreneurs.i();
    let (few, all) = c.regions.iter().flat_map(|r| r.groups.iter().enumerate()).fold((0.0, 0.0), |s, (i, g)| (s.0 + if i == k { g.size } else { 0.0 }, s.1 + g.size));
    let bound = folk_rules(data).hands_owners;
    (support::electorate(c, party as usize)[k] * all / few.max(1e-9)).clamp(bound[0], bound[1])
}

pub fn stance(c: &Country, data: &GameData, policy: usize, views: &Views, party: u8) -> Stance {
    let (p, d, r) = (&c.politics, &data.policies[policy], rules(data));
    let own = government::ideal(p, d, policy, views);
    let now = c.policies[policy];
    let (mut votes, mut wish, mut shut, mut people, mut shut_all) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for g in c.regions.iter().flat_map(|x| &x.groups) {
        let level = government::ideal(p, d, policy, &g.views);
        let against = (now - level).max(0.0);
        let vote = g.size * g.party_support.get(party as usize).copied().unwrap_or(0.0);
        votes += vote;
        wish += vote * level;
        shut += vote * against;
        people += g.size;
        shut_all += g.size * against;
    }
    let voters = if votes > 0.0 { wish / votes } else { own };
    let lean = if votes > 0.0 && shut_all > 0.0 { (shut / votes) / (shut_all / people) } else { 1.0 };
    let worry = c.society.folk.door.worry * lean.clamp(r.voters_bound[0], r.voters_bound[1]);
    let hands = (c.society.folk.door.case * owners(c, data, party)).min(1.0);
    let level = own + r.voters * (voters - own) + r.pull * laws::span(d) * (hands - worry);
    Stance { own, voters, worry, hands, level: level.clamp(d.min, d.max) }
}

pub fn wanted(c: &Country, data: &GameData, policy: usize, views: &Views, party: Option<u8>) -> f64 {
    let d = &data.policies[policy];
    match party.filter(|_| d.id == POLICY && c.politics.regime.democratic()) {
        Some(i) => stance(c, data, policy, views, i).level,
        None => government::ideal(&c.politics, d, policy, views),
    }
}
