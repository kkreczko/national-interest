use crate::{government, parliament::{self, Stance}, powers::budgetary};
use ni_core::prelude::*;

#[derive(Clone, Debug)]
pub struct Tally { pub yes: u32, pub needed: u32, pub seats: u32, pub parties: Vec<(u8, u32, u32)>, pub final_word: bool }
impl Tally {
    pub fn passes(&self) -> bool { self.yes >= self.needed }
    pub fn chance(&self) -> f64 { 1.0 / (1.0 + (-(self.yes as f64 - self.needed as f64 + 0.5) / (self.seats.max(1) as f64 * 0.02)).exp()) }
}

pub fn touches_regions(data: &GameData, ops: &[LawOp]) -> bool {
    ops.iter().any(|o| match o {
        LawOp::SetPolicy { policy, .. } => matches!(policy.as_str(), "vat" | "vat_food" | "income_tax_low" | "income_tax_mid" | "income_tax_high" | "corporate_tax" | "property_tax" | "wealth_tax" | "spend_education" | "spend_police" | "spend_administration" | "spend_housing" | "police_powers" | "decentralization" | "tuition_fees" | "education_compulsory" | "environment_regulation" | "integration_programs"),
        LawOp::Institution { institution, provider, .. } => provider.is_some_and(|p| p == Provider::Local) || data.book.institution(institution).is_some_and(|d| matches!(d.office.as_str(), "education" | "justice" | "interior")),
        LawOp::Levy { .. } | LawOp::Limit { .. } => true,
        _ => false,
    })
}

pub fn weights(c: &Country) -> Vec<f64> {
    let g = &c.politics.powers.governors;
    let v: Vec<f64> = g.iter().map(|g| c.regions.iter().find(|r| r.id == g.region).map_or(0.0, |r| r.pop.total().powf(0.4))).collect();
    let s: f64 = v.iter().sum();
    v.into_iter().map(|x| x / s.max(1e-9)).collect()
}
pub fn shares(c: &Country) -> Vec<f64> {
    let Some(h) = &c.politics.powers.house else { return vec![] };
    let n = c.politics.parties.len();
    if h.basis != HouseBasis::Regions { let mut v = h.shares.clone(); v.resize(n, 0.0); return v; }
    let mut v = vec![0.0; n];
    for (g, w) in c.politics.powers.governors.iter().zip(weights(c)) { if let Some(x) = v.get_mut(g.party as usize) { *x += w; } }
    v
}

pub fn tally(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], stances: &[Stance], gov: f64) -> Option<Tally> {
    let co = w.country(c);
    let p = &co.politics;
    let h = p.powers.house.as_ref().filter(|_| p.regime.democratic())?;
    let deep = parliament::constitutional(co, data, ops);
    let money = budgetary(data, ops);
    if !deep && match h.power { HousePower::Equal => h.exempt_budget && money && h.needed <= 0.5, HousePower::Consent => !touches_regions(data, ops), HousePower::Delay => false } { return None; }
    let need = if deep { 0.667 } else if h.exempt_budget && money { 0.5 } else { h.needed.max(0.5) };
    let seats = h.seats.max(1) as f64;
    let mut parties = vec![];
    let mut yes = 0.0;
    let mut filled = 0.0;
    if h.basis == HouseBasis::Regions {
        let mut by = vec![(0.0, 0.0); p.parties.len()];
        for (g, k) in p.powers.governors.iter().zip(weights(co)) {
            let s = stances.iter().find(|s| s.party == g.party).map_or(0.0, |s| s.share - 0.5);
            let v = (0.5 + s + 0.45 * g.relation * gov).clamp(0.0, 1.0);
            let v = if v > 0.5 { 1.0 } else { 0.0 };
            filled += k;
            yes += k * v;
            if let Some(x) = by.get_mut(g.party as usize) { x.0 += k; x.1 += k * v; }
        }
        for (i, x) in by.iter().enumerate().filter(|x| x.1.0 > 0.0) { parties.push((i as u8, (x.0 * seats).round() as u32, (x.1 * seats).round() as u32)); }
    } else {
        for (i, k) in shares(co).iter().enumerate().filter(|x| *x.1 > 0.0) {
            let v = stances.iter().find(|s| s.party as usize == i).map_or(0.5, |s| s.share);
            filled += k;
            yes += k * v;
            parties.push((i as u8, (k * seats).round() as u32, (k * v * seats).round() as u32));
        }
        let calm = parliament::ideology(w, data, c, ops, &p.center, None);
        yes += (1.0 - filled).max(0.0) * (0.54 + 0.6 * calm).clamp(0.05, 0.95);
    }
    parties.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let needed = (seats * need).floor() as u32 + if need == 0.5 || deep { 1 } else { 0 };
    Some(Tally { yes: (yes * seats).round() as u32, needed: needed.min(h.seats), seats: h.seats, parties, final_word: deep || h.power != HousePower::Delay })
}

pub fn elected(c: &mut Country, date: Date) {
    let votes: Vec<f64> = { let v: Vec<f64> = c.politics.parties.iter().map(|q| if q.live() { q.polls.max(0.0).powf(1.25) } else { 0.0 }).collect(); let s: f64 = v.iter().sum(); v.into_iter().map(|x| x / s.max(1e-9)).collect() };
    let n = votes.len();
    let Some(h) = &mut c.politics.powers.house else { return };
    h.shares.resize(n, 0.0);
    let part = h.part.clamp(0.05, 1.0);
    for (s, v) in h.shares.iter_mut().zip(&votes) { *s += (v - *s) * part; }
    if h.cycle > 0 { h.next = Some(date.plus(h.cycle)); }
}
pub fn month(w: &mut World, c: CountryId) {
    let date = w.date;
    let p = &w.country(c).politics;
    let voted = p.elections.last().is_some_and(|e| e.kind == ElectionKind::Parliament && date.months_since(e.date) == 0);
    let lead = government::lead(p);
    let Some(h) = &p.powers.house else { return };
    let due = match h.next { Some(n) => n <= date, None => voted };
    match h.basis {
        HouseBasis::Popular if due => {
            let had = lead.and_then(|i| h.shares.get(i as usize)).copied().unwrap_or(0.0);
            elected(w.country_mut(c), date);
            let co = w.country(c);
            let now = lead.and_then(|i| co.politics.powers.house.as_ref().and_then(|h| h.shares.get(i as usize))).copied().unwrap_or(0.0);
            let best = shares(co).iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |x| x.0) as u8;
            w.emit(Event::new(if now >= had { "politics.upper_election_gain" } else { "politics.upper_election_loss" }, 36.0).country(c).entity(EntityRef::Party(c, best)).args(args! {"country" => EntityRef::Country(c), "party" => EntityRef::Party(c, best), "chamber" => format!("#{}", "politics.upper")}));
        }
        HouseBasis::Appointed => if let (Some(i), Some(h)) = (lead, &mut w.country_mut(c).politics.powers.house) {
            for (k, s) in h.shares.iter_mut().enumerate() { if k != i as usize { *s *= 0.9985; } }
            if h.shares.len() <= i as usize { h.shares.resize(i as usize + 1, 0.0); }
            let room = (0.62 - h.shares[i as usize]).max(0.0);
            h.shares[i as usize] += (room * 0.006).min((1.0 - h.shares.iter().sum::<f64>()).max(0.0));
        },
        _ => {}
    }
}
