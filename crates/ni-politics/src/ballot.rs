use crate::{government, support};
use ni_core::{prelude::*, why::{Ballot, REST, Rival}};
use std::collections::BTreeMap;

const BLOCKS: [&str; 9] = ["why.polls.mood", "why.polls.anger", "why.polls.voters", "why.polls.programme", "why.polls.office", "why.polls.local", "why.polls.people", "why.polls.rivals", "why.party.appeal"];
const APPEAL: &str = BLOCKS[8];
const BEFORE: &str = "why.polls.before";
const MOVED: &str = "why.polls.moved";

fn cells(c: &Country) -> Vec<[f64; 8]> { c.regions.iter().flat_map(|r| &r.groups).map(|g| [g.size, g.approval, g.radicalism, g.fear, g.views[0], g.views[1], g.views[2], g.views[3]]).collect() }
fn sides(c: &Country) -> Vec<Rival> {
    let p = &c.politics;
    p.parties.iter().enumerate().map(|(i, q)| {
        let mut pulls = q.drivers.clone();
        pulls.insert(APPEAL.into(), q.appeal);
        Rival { live: q.live(), views: q.views, blame: support::blame(p, i), pulls, local: c.regions.iter().flat_map(|r| (0..r.groups.len()).map(move |k| support::local(q, r.id, k))).collect() }
    }).collect()
}

#[derive(Clone)]
struct Scene { cells: Vec<[f64; 8]>, sides: Vec<Rival> }
impl Scene {
    fn share(&self, party: usize) -> f64 {
        let pulls: Vec<f64> = self.sides.iter().map(|s| s.pulls.values().sum()).collect();
        let extreme: Vec<f64> = self.sides.iter().map(|s| support::extreme(&s.views)).collect();
        let (mut won, mut all) = (0.0, 0.0);
        for (n, x) in self.cells.iter().enumerate() {
            all += x[0];
            if x[0] <= 0.0 { continue; }
            let views = [x[4], x[5], x[6], x[7]];
            let mut sum = support::idle(x[1]);
            let mut own = 0.0;
            for (i, s) in self.sides.iter().enumerate().filter(|s| s.1.live) {
                let e = support::draw(pulls[i], &s.views, extreme[i], s.blame, s.local.get(n).copied().unwrap_or(0.0), &views, x[1], x[2], x[3]);
                sum += e;
                if i == party { own = e; }
            }
            won += x[0] * own / sum;
        }
        won / all.max(1e-9)
    }
    fn take(&mut self, to: &Scene, block: &str, party: usize) {
        let mut copy = |list: &[usize]| for (a, b) in self.cells.iter_mut().zip(&to.cells) { for k in list { a[*k] = b[*k]; } };
        match block {
            "why.polls.people" => copy(&[0]),
            "why.polls.mood" => copy(&[1]),
            "why.polls.anger" => copy(&[2, 3]),
            "why.polls.voters" => copy(&[4, 5, 6, 7]),
            "why.polls.programme" => for (a, b) in self.sides.iter_mut().zip(&to.sides) { a.views = b.views; },
            "why.polls.office" => for (a, b) in self.sides.iter_mut().zip(&to.sides) { a.blame = b.blame; },
            "why.polls.local" => for (a, b) in self.sides.iter_mut().zip(&to.sides) { a.local.clone_from(&b.local); },
            "why.polls.rivals" => for (i, (a, b)) in self.sides.iter_mut().zip(&to.sides).enumerate() { a.live = b.live; if i != party { a.pulls.clone_from(&b.pulls); } },
            key => match to.sides[party].pulls.get(key) { Some(v) => { self.sides[party].pulls.insert(key.into(), *v); } None => { self.sides[party].pulls.remove(key); } },
        }
    }
}

fn split(old: &Scene, new: &Scene, party: usize) -> BTreeMap<String, f64> {
    let mut keys: Vec<&str> = BLOCKS.to_vec();
    for s in [old, new] { for k in s.sides[party].pulls.keys() { if !keys.contains(&k.as_str()) { keys.push(k); } } }
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for back in [false, true] {
        let mut at = old.clone();
        let mut was = at.share(party);
        let order: Vec<&str> = if back { keys.iter().rev().copied().collect() } else { keys.clone() };
        for k in order { at.take(new, k, party); let now = at.share(party); *out.entry(k.to_string()).or_default() += 0.5 * (now - was); was = now; }
    }
    out
}

pub fn moved(c: &mut Country, cause: CauseId) {
    let Some(mut b) = c.why.ballot.take() else { return };
    let i = b.party as usize;
    if b.known && i < c.politics.parties.len() {
        let all: f64 = c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum::<f64>().max(1e-9);
        let shift = support::totals(c, |_, _| 1.0)[i] / all - b.share.values().sum::<f64>();
        *b.share.entry(MOVED.into()).or_default() += shift;
        c.why.add("polls", MOVED, Some(cause), shift / b.decided.max(1e-9));
    }
    c.why.ballot = Some(b);
}

pub fn trace(c: &mut Country) {
    if !c.why.on() { return; }
    let lead = government::lead(&c.politics).filter(|i| (*i as usize) < c.politics.parties.len());
    let Some(lead) = lead.filter(|_| c.human()) else { if c.why.ballot.take().is_some() { c.why.trails.remove("polls"); } return };
    let mut old = c.why.ballot.take().map(|b| *b).unwrap_or_default();
    let i = lead as usize;
    let new = Scene { cells: cells(c), sides: sides(c) };
    let all: f64 = new.cells.iter().map(|x| x[0]).sum::<f64>().max(1e-9);
    let sums = support::totals(c, |_, _| 1.0);
    let (raw, decided) = (sums[i] / all, sums.iter().sum::<f64>() / all);
    let shape = new.sides[i].pulls.len() > 1;
    if !old.known || old.party != lead || old.cells.len() != new.cells.len() || !shape {
        c.why.trails.remove("polls");
        c.why.trail("polls").value = Some(c.politics.parties[i].polls).filter(|_| shape);
        let goal = BTreeMap::from([(BEFORE.to_string(), new.share(i))]);
        c.why.ballot = Some(Box::new(Ballot { party: lead, known: shape, cells: new.cells, sides: new.sides, goal, share: BTreeMap::from([(BEFORE.to_string(), raw)]), decided }));
        return;
    }
    old.sides.resize(new.sides.len(), Rival::default());
    let was = Scene { cells: std::mem::take(&mut old.cells), sides: std::mem::take(&mut old.sides) };
    for (k, v) in split(&was, &new, i) { *old.goal.entry(k).or_default() += v; }
    let before = old.share.values().sum::<f64>();
    let turn = 0.5 * (1.0 / decided.max(1e-9) + 1.0 / old.decided.max(1e-9));
    for k in old.share.keys() { old.goal.entry(k.clone()).or_default(); }
    for (k, goal) in &old.goal {
        let at = old.share.entry(k.clone()).or_default();
        let step = support::DRIFT * (goal - *at);
        *at += step;
        c.why.add("polls", k, None, step * turn);
    }
    let lost = raw - old.share.values().sum::<f64>();
    *old.share.entry(REST.into()).or_default() += lost;
    c.why.add("polls", "why.polls.undecided", None, 0.5 * (before + raw) * (1.0 / decided.max(1e-9) - 1.0 / old.decided.max(1e-9)));
    c.why.ballot = Some(Box::new(Ballot { party: lead, known: true, cells: new.cells, sides: new.sides, goal: old.goal, share: old.share, decided }));
}
