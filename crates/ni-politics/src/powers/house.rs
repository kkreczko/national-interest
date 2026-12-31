use crate::{government, parliament::{self, Forecast, Line, Rebel, Sponsor}, powers::{budgetary, rules::rules}};
use ni_core::prelude::*;

#[derive(Clone, Debug)]
pub struct Tally { pub yes: u32, pub needed: u32, pub seats: u32, pub parties: Vec<(u8, u32, u32)>, pub final_word: bool, pub overturn: u32, pub spread: f64, pub rebels: Vec<Rebel> }
impl Tally {
    pub fn passes(&self) -> bool { self.yes >= self.needed }
    pub fn chance(&self) -> f64 { 1.0 / (1.0 + (-(self.yes as f64 - self.needed as f64 + 0.5) / (self.seats.max(1) as f64 * self.spread)).exp()) }
}

pub fn touches_regions(data: &GameData, ops: &[LawOp]) -> bool {
    ops.iter().any(|o| match o {
        LawOp::SetPolicy { policy, .. } => matches!(policy.as_str(), "vat" | "vat_food" | "income_tax_low" | "income_tax_mid" | "income_tax_high" | "corporate_tax" | "property_tax" | "wealth_tax" | "spend_education" | "spend_police" | "spend_administration" | "spend_housing" | "police_powers" | "decentralization" | "tuition_fees" | "education_compulsory" | "environment_regulation" | "integration_programs"),
        LawOp::Institution { institution, provider, .. } => provider.is_some_and(|p| p == Provider::Local) || data.book.institution(institution).is_some_and(|d| matches!(d.office.as_str(), "education" | "justice" | "interior")),
        LawOp::Levy { .. } | LawOp::Limit { .. } => true,
        _ => false,
    })
}

pub fn weights(c: &Country, data: &GameData) -> Vec<f64> {
    let g = &c.politics.powers.governors;
    let v: Vec<f64> = g.iter().map(|g| c.regions.iter().find(|r| r.id == g.region).map_or(0.0, |r| r.pop.total().powf(rules(data).house.region_weight))).collect();
    let s: f64 = v.iter().sum();
    v.into_iter().map(|x| x / s.max(1e-9)).collect()
}
pub fn shares(c: &Country, data: &GameData) -> Vec<f64> {
    let Some(h) = &c.politics.powers.house else { return vec![] };
    let n = c.politics.parties.len();
    if h.basis != HouseBasis::Regions { let mut v = h.shares.clone(); v.resize(n, 0.0); return v; }
    let mut v = vec![0.0; n];
    for (g, w) in c.politics.powers.governors.iter().zip(weights(c, data)) { if let Some(x) = v.get_mut(g.party as usize) { *x += w; } }
    v
}

pub fn tally(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], f: &Forecast, who: &Sponsor, exposures: &[Exposure]) -> Option<Tally> {
    let set = &rules(data).house;
    let co = w.country(c);
    let p = &co.politics;
    let h = p.powers.house.as_ref().filter(|_| p.regime.democratic())?;
    let deep = parliament::constitutional(co, data, ops);
    let money = budgetary(data, ops);
    if !deep && match h.power { HousePower::Equal => h.exempt_budget && money && h.needed <= 0.5, HousePower::Consent => !touches_regions(data, ops), HousePower::Delay => false } { return None; }
    let need = if deep { set.constitutional } else if h.exempt_budget && money { 0.5 } else { h.needed.max(0.5) };
    let seats = h.seats.max(1) as f64;
    let mut parties = vec![];
    let mut rebels = vec![];
    let mut yes = 0.0;
    if h.basis == HouseBasis::Regions {
        let mut by = vec![(0.0, 0.0); p.parties.len()];
        for (g, k) in p.powers.governors.iter().zip(weights(co, data)) {
            let line = Line::of(w, data, c, ops, Some(g.party), &f.parties);
            let s = match g.person.map(|x| w.person(x)).filter(|x| x.active()) { Some(x) => parliament::voice(w, data, c, ops, who, exposures, x, &Line { score: line.score * set.party_line, ..line }).score, None => line.score } + set.relation * g.relation * who.government + exposures.iter().filter(|x| x.target == EntityRef::Region(g.region)).map(|x| x.magnitude).sum::<f64>() * crate::rules::rules(data).votes.voters[0];
            let v = if s > 0.0 { 1.0 } else { 0.0 };
            yes += k * v;
            if let Some(x) = by.get_mut(g.party as usize) { x.0 += k; x.1 += k * v; }
            if let Some(x) = g.person { rebels.push(Rebel { person: x, yes: s > 0.0, votes: (k * seats).round() as u32, key: "why.vote.region".into() }); }
        }
        for (i, x) in by.iter().enumerate().filter(|x| x.1.0 > 0.0) { parties.push((i as u8, (x.0 * seats).round() as u32, (x.1 * seats).round() as u32)); }
    } else {
        let voices = parliament::roll(w, data, c, Role::Senator, ops, who, exposures, &f.parties);
        let count = |i: Option<u8>| { let (mut n, mut y) = (0u32, 0u32); for v in voices.iter().filter(|v| v.party == i) { n += 1; y += u32::from(v.score > 0.0); } (n > 0).then(|| y as f64 / n as f64) };
        let mut filled = 0.0;
        for (i, k) in shares(co, data).iter().enumerate().filter(|x| *x.1 > 0.0) {
            let line = f.parties.iter().find(|s| s.party as usize == i);
            let v = count(Some(i as u8)).or(line.map(|s| s.share)).unwrap_or(0.5);
            filled += k;
            yes += k * v;
            parties.push((i as u8, (k * seats).round() as u32, (k * v * seats).round() as u32));
            let side = line.is_some_and(|s| s.score > 0.0);
            let free = line.is_some_and(|s| s.whip == Some(Whip::Free));
            for v in voices.iter().filter(|v| !free && v.party == Some(i as u8) && (v.score > 0.0) != side) { rebels.push(Rebel { person: v.person, yes: v.score > 0.0, votes: 1, key: v.key.into() }); }
        }
        let calm = parliament::ideology(w, data, c, ops, &p.center, None);
        yes += (1.0 - filled).max(0.0) * count(None).unwrap_or((set.independent[0] + set.independent[1] * calm).clamp(set.independent_bounds[0], set.independent_bounds[1]));
    }
    parties.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let needed = if need > 0.5 { (seats * need).ceil() } else { (seats * 0.5).floor() + 1.0 } as u32;
    Some(Tally { yes: (yes * seats).round() as u32, needed: needed.min(h.seats), seats: h.seats, parties, final_word: deep || h.power != HousePower::Delay, overturn: (p.seats_total as f64 * h.overturn).floor() as u32 + 1, spread: set.chance_spread, rebels })
}

pub fn elected(c: &mut Country, data: &GameData, date: Date) {
    let set = &rules(data).house;
    let votes: Vec<f64> = { let v: Vec<f64> = c.politics.parties.iter().map(|q| if q.live() { q.polls.max(0.0).powf(set.landslide) } else { 0.0 }).collect(); let s: f64 = v.iter().sum(); v.into_iter().map(|x| x / s.max(1e-9)).collect() };
    let n = votes.len();
    let Some(h) = &mut c.politics.powers.house else { return };
    h.shares.resize(n, 0.0);
    let part = h.part.clamp(set.renewed[0], set.renewed[1]);
    for (s, v) in h.shares.iter_mut().zip(&votes) { *s += (v - *s) * part; }
    if h.cycle > 0 { h.next = Some(date.plus(h.cycle)); }
}
pub fn month(w: &mut World, data: &GameData, c: CountryId) {
    let set = &rules(data).house;
    let date = w.date;
    let p = &w.country(c).politics;
    let voted = p.elections.last().is_some_and(|e| e.kind == ElectionKind::Parliament && date.months_since(e.date) == 0);
    let lead = government::lead(p);
    let Some(h) = &p.powers.house else { return };
    let due = match h.next { Some(n) => n <= date, None => voted };
    match h.basis {
        HouseBasis::Popular if due => {
            let had = lead.and_then(|i| h.shares.get(i as usize)).copied().unwrap_or(0.0);
            elected(w.country_mut(c), data, date);
            let co = w.country(c);
            let now = lead.and_then(|i| co.politics.powers.house.as_ref().and_then(|h| h.shares.get(i as usize))).copied().unwrap_or(0.0);
            let best = shares(co, data).iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |x| x.0) as u8;
            w.emit(Event::new(if now >= had { "politics.upper_election_gain" } else { "politics.upper_election_loss" }, set.loud_election).country(c).entity(EntityRef::Party(c, best)).args(args! {"country" => EntityRef::Country(c), "party" => EntityRef::Party(c, best), "chamber" => format!("#{}", "politics.upper")}));
        }
        HouseBasis::Appointed => if let (Some(i), Some(h)) = (lead, &mut w.country_mut(c).politics.powers.house) {
            for (k, s) in h.shares.iter_mut().enumerate() { if k != i as usize { *s *= set.others_leave; } }
            if h.shares.len() <= i as usize { h.shares.resize(i as usize + 1, 0.0); }
            let room = (set.appointed_most - h.shares[i as usize]).max(0.0);
            h.shares[i as usize] += (room * set.appointed_pace).min((1.0 - h.shares.iter().sum::<f64>()).max(0.0));
        },
        _ => {}
    }
}
