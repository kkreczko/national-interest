use crate::names::{Names, names};
use ni_core::prelude::*;
use EntityRef as E;

pub fn clamp01(x: f64) -> f64 { x.clamp(0.0, 1.0) }
pub fn policy(w: &World, d: &GameData, c: CountryId, k: &str) -> f64 { w.country(c).policy(d.policy(k)) }
pub fn income_unit(w: &World, c: CountryId) -> f64 { let co = w.country(c); (co.econ.m.gdp / (co.population() * 1000.0).max(1.0)).max(1e-4) }

pub fn by_country(w: &World) -> Vec<Vec<PersonId>> {
    let mut v = vec![vec![]; w.countries.len()];
    for p in w.people.iter().filter(|p| p.active()) { v[p.country.i()].push(p.id); }
    v
}

#[derive(Clone, Default)]
pub struct Spec { pub party: Option<u8>, pub views: Option<Views>, pub name: Option<String>, pub female: Option<bool>, pub born: Option<i32>, pub employer: Option<E>, pub influence: f64,
    pub wealth: f64, pub office: Option<Office>, pub region: Option<RegionId> }

fn trait_base(r: Role) -> [f64; 9] {
    use Role::*;
    match r {
        Politician | Mp => [0.65, 0.5, 0.5, 0.45, 0.5, 0.55, 0.5, 0.45, 0.5],
        Minister => [0.7, 0.5, 0.5, 0.48, 0.6, 0.6, 0.45, 0.45, 0.6],
        Officer => [0.55, 0.65, 0.4, 0.55, 0.65, 0.45, 0.4, 0.6, 0.6],
        Spy => [0.5, 0.6, 0.45, 0.45, 0.62, 0.72, 0.35, 0.5, 0.65],
        Ceo | Banker => [0.7, 0.5, 0.65, 0.45, 0.5, 0.6, 0.4, 0.5, 0.65],
        Owner => [0.7, 0.55, 0.72, 0.4, 0.4, 0.65, 0.35, 0.5, 0.6],
        Journalist => [0.55, 0.62, 0.4, 0.62, 0.45, 0.55, 0.6, 0.45, 0.6],
        Editor => [0.6, 0.55, 0.48, 0.55, 0.5, 0.6, 0.5, 0.4, 0.62],
        UnionLeader => [0.6, 0.65, 0.42, 0.55, 0.55, 0.5, 0.6, 0.6, 0.5],
        Cleric => [0.45, 0.5, 0.35, 0.6, 0.6, 0.45, 0.65, 0.3, 0.5],
        Judge => [0.5, 0.5, 0.35, 0.7, 0.55, 0.5, 0.45, 0.35, 0.65],
        Activist => [0.55, 0.7, 0.3, 0.68, 0.45, 0.45, 0.7, 0.5, 0.45],
        Scientist => [0.5, 0.45, 0.35, 0.68, 0.5, 0.45, 0.5, 0.3, 0.72],
        Criminal => [0.6, 0.65, 0.8, 0.15, 0.4, 0.65, 0.2, 0.75, 0.55],
        Diplomat => [0.55, 0.45, 0.42, 0.58, 0.62, 0.6, 0.5, 0.3, 0.62],
        Royal => [0.45, 0.45, 0.5, 0.5, 0.6, 0.45, 0.45, 0.35, 0.5],
    }
}
fn role_views(r: Role) -> Views {
    use Role::*;
    match r { Officer => [0.1, 0.25, 0.4, 0.25], Spy => [0.05, 0.1, 0.35, 0.15], Ceo | Banker => [0.5, 0.0, 0.0, -0.3], Owner => [0.6, 0.1, 0.05, -0.15], UnionLeader => [-0.6, 0.0, 0.0, 0.15], Cleric => [-0.05, 0.6, 0.25, 0.2], Activist => [-0.3, -0.5, -0.5, -0.2], Scientist => [-0.1, -0.35, -0.25, -0.35], Journalist | Editor => [-0.05, -0.2, -0.25, -0.2], Royal => [0.3, 0.45, 0.4, 0.1], Judge => [0.05, 0.05, 0.1, -0.1], Diplomat => [0.05, -0.1, 0.0, -0.4], _ => [0.0; 4] }
}
const SECRETS: &[(&str, f64, f64, &[Role])] = {
    use Role::*;
    &[("affair", 0.25, 0.5, &[]), ("gambling", 0.3, 0.6, &[]), ("addiction", 0.3, 0.55, &[]), ("illness", 0.2, 0.45, &[]), ("fatal_crash", 0.55, 0.85, &[]), ("hidden_company", 0.35, 0.65, &[Politician, Mp, Minister, Judge, Spy, Officer, Editor]),
      ("bribe_taken", 0.5, 0.85, &[Politician, Mp, Minister, Judge, Officer, Spy, Diplomat]), ("nepotism", 0.25, 0.5, &[Politician, Mp, Minister, Officer, Cleric, Ceo]), ("plagiarism", 0.25, 0.5, &[Politician, Mp, Minister, Scientist, Journalist]),
      ("tax_fraud", 0.4, 0.7, &[Ceo, Owner, Banker, Royal, Criminal]), ("embezzlement", 0.55, 0.85, &[Ceo, Banker, UnionLeader, Cleric, Minister, Activist]), ("safety_fraud", 0.6, 0.88, &[Ceo, Owner]), ("gang_links", 0.6, 0.9, &[Politician, Mp, Minister, Judge, Owner, Officer, Spy]),
      ("covered_crime", 0.6, 0.92, &[Judge, Officer, Spy, Cleric, Minister]), ("war_crime", 0.75, 0.95, &[Officer]), ("sold_sources", 0.5, 0.8, &[Journalist, Editor]), ("fake_research", 0.45, 0.7, &[Scientist]), ("informer", 0.35, 0.7, &[Politician, Mp, Cleric, Activist, UnionLeader, Journalist])]
};
pub fn secret_keys() -> impl Iterator<Item = &'static str> { SECRETS.iter().map(|s| s.0) }
pub const GOALS: [&str; 10] = ["power", "wealth", "ideology", "justice", "truth", "security", "prestige", "family", "independence", "reform"];

pub fn role_key(p: &Person) -> String { format!("role.{}{}", if p.female { "female." } else { "" }, role_id(p.roles[0])) }
pub fn role_id(r: Role) -> &'static str {
    use Role::*;
    match r { Politician => "politician", Mp => "mp", Minister => "minister", Officer => "officer", Spy => "spy", Ceo => "ceo", Owner => "owner", Journalist => "journalist", Editor => "editor", UnionLeader => "union_leader", Cleric => "cleric", Judge => "judge", Activist => "activist", Scientist => "scientist", Criminal => "criminal", Diplomat => "diplomat", Banker => "banker", Royal => "royal" }
}

pub struct Maker<'a> { pub d: &'a GameData, pub names: &'static Names, pub c: CountryId, pub rng: Rng, pl: bool, women: f64, corrupt: f64, center: Views, unit: f64, regions: Vec<(RegionId, f64)> }
impl<'a> Maker<'a> {
    pub fn new(w: &World, d: &'a GameData, c: CountryId, rng: Rng) -> Self {
        let co = w.country(c);
        let regions = co.regions.iter().map(|r| (r.id, r.pop.total() * if r.id == co.capital { 2.5 } else { 1.0 })).collect();
        Maker { d, names: names(d), c, rng, pl: w.settings.lang == "pl", women: 0.12 + 0.38 * policy(w, d, c, "gender_equality"), corrupt: 1.0 - d.countries[c.i()].ind("corruption"), center: co.politics.center, unit: income_unit(w, c), regions }
    }
    pub fn person(&mut self, w: &mut World, role: Role, s: Spec) -> PersonId {
        let id = PersonId(w.people.len() as u32);
        let def = &self.d.countries[self.c.i()];
        let rng = &mut self.rng;
        let female = s.female.unwrap_or_else(|| rng.chance(match role { Role::Officer | Role::Criminal => self.women * 0.35, Role::Cleric => self.women * 0.15, Role::Activist | Role::Scientist | Role::Journalist => (self.women * 1.3).min(0.6), _ => self.women }));
        let culture = self.names.culture(def, rng).to_string();
        let (mut first, mut last, mut raw) = self.names.person(&culture, female, self.pl, rng);
        if let Some(n) = s.name.filter(|n| !n.trim().is_empty()) {
            let n = n.trim().to_string();
            match n.split_once(' ') { Some((a, b)) => { first = a.into(); last = b.into(); } None => { first = String::new(); last = n; } }
            raw = last.clone();
        }
        let year = w.date.year();
        let (lo, hi) = match role { Role::Activist => (22, 50), Role::Journalist => (26, 60), Role::Officer | Role::Judge | Role::Cleric => (44, 66), Role::Royal => (25, 78), Role::Spy | Role::Criminal => (32, 60), Role::Owner => (38, 76), _ => (34, 68) };
        let born = s.born.filter(|b| *b > 1900).unwrap_or_else(|| year - (rng.range(lo as f64, hi as f64) + rng.range(lo as f64, hi as f64)) as i32 / 2);
        let age = year - born;
        let rv = role_views(role);
        let mut views = s.views.unwrap_or_else(|| std::array::from_fn(|i| self.center[i] * 0.6 + rv[i]));
        views.iter_mut().for_each(|x| *x = (*x + rng.normal() * if s.views.is_some() { 0.14 } else { 0.24 }).clamp(-1.0, 1.0));
        let b = trait_base(role);
        let mut t: [f64; 9] = std::array::from_fn(|i| (b[i] + rng.normal() * 0.17).clamp(0.02, 0.98));
        t[3] = (t[3] - (self.corrupt - 0.4) * 0.35).clamp(0.02, 0.98);
        let traits = Traits { ambition: t[0], courage: t[1], greed: t[2], integrity: t[3], loyalty: t[4], cunning: t[5], empathy: t[6], aggression: t[7], competence: t[8] };
        let mut secrets = vec![];
        for (k, lo, hi, roles) in SECRETS {
            if !roles.is_empty() && !roles.contains(&role) { continue; }
            let p = if roles.is_empty() { 0.05 + 0.05 * (1.0 - t[3]) } else { 0.22 * (1.0 - t[3]).powi(2) * (0.6 + self.corrupt) };
            if secrets.len() < 3 && rng.chance(p) { secrets.push(Secret { key: k.to_string(), args: args! {"year" => year - 1 - rng.below((age - 18).clamp(2, 25) as usize) as i32}, severity: rng.range(*lo, *hi), known_by: vec![], public: false, fake: false }); }
        }
        let mut family = vec![];
        let names = self.names;
        let mut kin = |rng: &mut Rng, rel: &str, female: bool, adult: bool, close: f64| {
            let n = format!("{} {}", names.first(&culture, female, w.settings.lang == "pl", rng), Names::surname(&raw, female, w.settings.lang == "pl"));
            family.push(Relative { name: n, relation: rel.into(), adult, closeness: clamp01(close + rng.normal() * 0.15), alive: true, person: None });
        };
        let family_role = role != Role::Cleric;
        if family_role && age > 29 && rng.chance(0.72) { kin(rng, if female { "husband" } else { "wife" }, !female, true, 0.75); }
        if family_role && age > 27 {
            for _ in 0..rng.below(4) { let child = rng.below((age - 24).clamp(1, 45) as usize); let g = rng.chance(0.5); kin(rng, if g { "daughter" } else { "son" }, g, child >= 18, 0.9); }
        }
        if rng.chance(0.6) { let g = rng.chance(0.5); kin(rng, if g { "sister" } else { "brother" }, g, true, 0.55); }
        if age < 62 && rng.chance(0.6) { let g = rng.chance(0.6); kin(rng, if g { "mother" } else { "father" }, g, true, 0.7); }
        let w_goal = [t[0], t[2], views.iter().map(|x| x.abs()).fold(0.0, f64::max), t[3] * t[6] * 1.3, if matches!(role, Role::Journalist | Role::Scientist) { 1.2 } else { 0.1 }, if matches!(role, Role::Officer | Role::Spy) { 0.9 } else { 0.2 }, t[0] * 0.7, t[6] * 0.6, (1.0 - t[4]) * 0.4, t[3] * t[8]];
        let goal = GOALS[rng.weighted(&w_goal.map(|x| x.powi(3))).unwrap_or(0)].to_string();
        let region = s.region.or_else(|| rng.weighted(&self.regions.iter().map(|r| r.1).collect::<Vec<_>>()).map(|i| self.regions[i].0));
        let mut roles = vec![role];
        if s.office.is_some_and(|o| Office::CABINET.contains(&o)) && role != Role::Minister { roles.push(Role::Minister); }
        w.people.push(Person {
            id, country: self.c, first, last, female, born, face: rng.next_u64() as u32, roles, office: s.office, party: s.party, employer: s.employer, region, status: LifeStatus::Active, views, traits,
            opinion: Default::default(), memories: vec![], secrets, family,
            influence: clamp01(s.influence * (0.75 + 0.5 * (t[0] + t[8]) / 2.0) + rng.normal() * 0.04), wealth: self.unit * s.wealth * (0.4 * rng.normal()).exp(), stress: rng.range(0.05, 0.3), fear: 0.0, health: (1.0 - (age - 40).max(0) as f64 * 0.008 + rng.normal() * 0.05).clamp(0.3, 1.0), goal, last_act: None,
        });
        id
    }
    pub fn tie(&mut self, w: &mut World, from: E, to: E, kind: TieKind, strength: f64, hidden: f64) {
        if from == to || w.ties.of(from).any(|t| t.to == to && t.kind == kind) { return; }
        let hidden = self.rng.chance(hidden);
        let known_to = if hidden && self.rng.chance(w.country(self.c).services.counter * 0.3) { vec![self.c] } else { vec![] };
        w.ties.add(Tie { from, to, kind, strength: strength.clamp(-1.0, 1.0), since: w.date, hidden, known_to });
    }
}

pub fn tie_between(w: &mut World, a: E, b: E, kind: TieKind, strength: f64, hidden: bool, known: Vec<CountryId>) {
    if let Some(i) = w.ties.list.iter().position(|t| t.from == a && t.to == b && t.kind == kind) {
        let t = &mut w.ties.list[i];
        t.strength = if strength < 0.0 { t.strength.min(strength) } else { t.strength.max(strength) };
        t.since = w.date;
        for c in known { if !t.known_to.contains(&c) { t.known_to.push(c); } }
    } else { w.ties.add(Tie { from: a, to: b, kind, strength, since: w.date, hidden, known_to: known }); }
}

fn size(w: &World, c: CountryId) -> f64 { 80.0 + 120.0 * clamp01((w.country(c).population().max(1.0).log10() - 2.5) / 3.5) }

pub fn count(w: &World, people: &[PersonId], r: Role) -> usize { people.iter().filter(|p| w.person(**p).roles[0] == r).count() }

pub fn big_firms(w: &World, c: CountryId, n: usize) -> Vec<FirmId> {
    let mut v: Vec<&Firm> = w.country(c).firms.iter().filter(|f| !f.bankrupt).collect();
    v.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y).then(b.workers.total_cmp(&a.workers)).then(a.id.cmp(&b.id)));
    v.into_iter().take(n).map(|f| f.id).collect()
}

fn media(w: &mut World, m: &mut Maker) {
    let c = m.c;
    let (pf, state) = (policy(w, m.d, c, "press_freedom"), policy(w, m.d, c, "state_media"));
    let co = w.country(c);
    let city = m.d.regions.get(co.capital.i()).map_or(co.iso3.clone(), |r| if m.pl { r.city_pl.clone() } else { r.city_en.clone() });
    let city = if city.is_empty() { m.d.countries[c.i()].name_en.clone() } else { city };
    let list = m.names.media(&m.d.countries[c.i()], &city);
    let n = if co.full() { (3.0 + size(w, c) / 32.0) as usize } else { 1 };
    const VIEWS: [Views; 8] = [[0.0, 0.0, 0.05, 0.0], [0.4, 0.6, 0.3, 0.35], [-0.2, -0.55, -0.35, -0.4], [0.0, 0.25, 0.2, 0.3], [0.65, -0.15, -0.1, -0.4], [-0.1, -0.3, -0.45, -0.1], [0.2, 0.1, 0.1, 0.1], [-0.35, -0.35, -0.2, -0.2]];
    const REACH: [f64; 8] = [0.32, 0.12, 0.12, 0.2, 0.05, 0.05, 0.26, 0.04];
    const QUALITY: [f64; 8] = [0.55, 0.6, 0.7, 0.3, 0.7, 0.88, 0.45, 0.72];
    let gv = crate::attitude::gov(w, c).views;
    for (i, name) in list.into_iter().take(n).enumerate() {
        let state_owned = i == 0 || (pf < 0.3 && i != 5 && m.rng.chance(state));
        let mut v: Views = std::array::from_fn(|k| (VIEWS[i % 8][k] + m.center[k] * 0.4 + m.rng.normal() * 0.08).clamp(-1.0, 1.0));
        if state_owned { v = std::array::from_fn(|k| v[k] * (1.0 - state) + gv[k] * state); }
        let independence = if state_owned { clamp01(pf * 1.1 - state * 0.9) } else { clamp01(0.15 + 0.75 * pf + m.rng.normal() * 0.08) };
        let owner = state_owned.then_some(E::Country(c));
        w.country_mut(c).media.push(MediaOutlet { name, owner, views: v, reach: REACH[i % 8] * m.rng.range(0.85, 1.15), quality: clamp01(QUALITY[i % 8] + m.rng.normal() * 0.05), independence, journalists: vec![], articles: vec![], inquiries: vec![] });
    }
}

pub fn fill(w: &mut World, d: &GameData, c: CountryId, rng: Rng, start: bool) -> Vec<PersonId> {
    let mut m = Maker::new(w, d, c, rng);
    let before = w.people.len();
    let full = w.country(c).full();
    if start { politicians(w, &mut m); if w.country(c).media.is_empty() { media(w, &mut m); } }
    let have: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active()).map(|p| p.id).collect();
    let n = if full { size(w, c) } else { 0.0 };
    let want = |k: f64| (n * k).round() as usize;
    let top = |w: &mut World, m: &mut Maker, r: Role, target: usize, f: &mut dyn FnMut(&mut Maker, usize) -> Spec| {
        let k = count(w, &have, r);
        for i in k..target { let s = f(m, i); m.person(w, r, s); }
    };
    if full {
        let parties: Vec<(u8, Views, f64)> = { let po = &w.country(c).politics; let s = po.seats_total.max(po.parties.iter().map(|p| p.seats).sum()).max(1) as f64; po.parties.iter().enumerate().map(|(i, p)| (i as u8, p.views, if p.seats > 0 { p.seats as f64 / s } else { p.vote * 0.3 })).collect() };
        let total = n * 0.26;
        for (i, views, share) in parties {
            let target = (total * share).round().max(if share > 0.0 { 1.0 } else { 0.0 }) as usize;
            let k = have.iter().filter(|p| { let p = w.person(**p); p.party == Some(i) && p.roles[0] == Role::Mp }).count();
            for _ in k..target { m.person(w, Role::Mp, Spec { party: Some(i), views: Some(views), influence: 0.3, wealth: 15.0, ..Default::default() }); }
        }
        if w.country(c).politics.parties.is_empty() { top(w, &mut m, Role::Mp, total as usize, &mut |_, _| Spec { influence: 0.3, wealth: 15.0, ..Default::default() }); }
    }
    let spies = if full { want(0.075).max(6) } else { 1 };
    top(w, &mut m, Role::Spy, spies, &mut |_, i| { let a = (i % 6) as u8; Spec { employer: Some(E::Agency(c, a)), influence: if i < 6 { 0.5 } else { 0.2 }, wealth: 8.0, office: None, ..Default::default() } });
    top(w, &mut m, Role::Officer, if full { want(0.08) } else { 1 }, &mut |_, i| Spec { employer: Some(E::Agency(c, 6)), influence: if i < 4 { 0.55 } else { 0.25 }, wealth: 9.0, ..Default::default() });
    if full {
        let firms = big_firms(w, c, want(0.1));
        let outlets = w.country(c).media.len();
        for (rank, f) in firms.iter().enumerate() { staff_firm(w, &mut m, *f, rank); }
        for i in 0..outlets {
            let e = E::Media(c, i as u8);
            let v = w.country(c).media[i].views;
            let mine = |w: &World, r: Role| have.iter().any(|p| w.person(*p).employer == Some(e) && w.person(*p).roles[0] == r);
            let q = w.country(c).media[i].reach.sqrt();
            if !mine(w, Role::Editor) { m.person(w, Role::Editor, Spec { employer: Some(e), views: Some(v), influence: 0.25 + 0.5 * q, wealth: 14.0, ..Default::default() }); }
            let k = w.country(c).media[i].journalists.iter().filter(|j| w.person(**j).active()).count();
            for _ in k..if n > 130.0 { 3 } else { 2 } {
                let p = m.person(w, Role::Journalist, Spec { employer: Some(e), views: Some(v), influence: 0.15 + 0.35 * q, wealth: 4.0, ..Default::default() });
                w.country_mut(c).media[i].journalists.push(p);
            }
        }
        let religious = 0.5 + policy(w, d, c, "religion_state");
        for (r, k, inf, wealth) in [(Role::UnionLeader, 0.03, 0.4, 5.0), (Role::Cleric, 0.025 * religious, 0.4, 3.0), (Role::Judge, 0.035, 0.4, 12.0), (Role::Activist, 0.055, 0.25, 2.0), (Role::Scientist, 0.035, 0.25, 7.0), (Role::Criminal, 0.035, 0.25, 40.0), (Role::Diplomat, 0.03, 0.3, 10.0), (Role::Banker, 0.015, 0.5, 60.0)] {
            top(w, &mut m, r, want(k).max(2), &mut |_, _| Spec { influence: inf, wealth, ..Default::default() });
        }
    } else {
        top(w, &mut m, Role::Owner, 1, &mut |_, _| Spec { influence: 0.5, wealth: 2000.0, ..Default::default() });
        let outlet = E::Media(c, 0);
        if count(w, &have, Role::Journalist) == 0 {
            let v = w.country(c).media[0].views;
            let p = m.person(w, Role::Journalist, Spec { employer: Some(outlet), views: Some(v), influence: 0.3, wealth: 4.0, ..Default::default() });
            w.country_mut(c).media[0].journalists.push(p);
        }
    }
    for g in 0..w.gangs.len() {
        if w.gangs[g].home != c || w.gangs[g].boss.is_some_and(|b| w.person(b).active()) { continue; }
        let id = w.gangs[g].id;
        let heir = w.people.iter().filter(|p| p.active() && p.employer == Some(E::Gang(id))).max_by(|a, b| a.influence.total_cmp(&b.influence)).map(|p| p.id);
        let b = heir.unwrap_or_else(|| m.person(w, Role::Criminal, Spec { employer: Some(E::Gang(id)), influence: 0.5, wealth: 900.0, ..Default::default() }));
        w.gangs[g].boss = Some(b);
    }
    let new: Vec<PersonId> = (before..w.people.len()).map(|i| PersonId(i as u32)).collect();
    for i in 0..w.country(c).media.len() {
        if w.country(c).media[i].owner.is_some_and(|o| match o { E::Person(p) => w.person(p).active(), _ => true }) { continue; }
        let firm = w.country(c).firms.iter().find(|f| !f.bankrupt && d.industries[f.industry.i()].id == "media_ind" && !w.country(c).media.iter().any(|x| x.owner == Some(E::Firm(f.id)))).map(|f| E::Firm(f.id));
        let owners: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active() && p.roles[0] == Role::Owner).map(|p| p.id).collect();
        let v = w.country(c).media[i].views;
        let o = firm.or_else(|| owners.iter().min_by(|a, b| view_distance(&w.person(**a).views, &v).total_cmp(&view_distance(&w.person(**b).views, &v))).map(|p| E::Person(*p)))
            .unwrap_or_else(|| E::Person(m.person(w, Role::Owner, Spec { views: Some(v), influence: 0.45, wealth: 500.0, ..Default::default() })));
        w.country_mut(c).media[i].owner = Some(o);
        let owner = if let E::Firm(_) = o { 0.6 } else { 0.7 };
        m.tie(w, E::Media(c, i as u8), o, TieKind::Funds, owner, 0.0);
    }
    let pool: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active()).map(|p| p.id).collect();
    for p in new.iter().copied().chain((new.len() + before..w.people.len()).map(|i| PersonId(i as u32))).collect::<Vec<_>>() { connect(w, &mut m, p, &pool); }
    if start { party_money(w, &mut m); }
    new
}

fn staff_firm(w: &mut World, m: &mut Maker, f: FirmId, rank: usize) {
    let c = m.c;
    let firm = w.firm(f);
    let (hq, rev) = (firm.hq, firm.revenue_y.max(firm.shares * firm.share_price).max(m.unit * 100.0));
    let weight = (0.62 - rank as f64 * 0.018).max(0.25);
    if !firm.ceo.is_some_and(|p| w.person(p).active()) {
        let p = m.person(w, Role::Ceo, Spec { employer: Some(E::Firm(f)), influence: weight, wealth: 60.0, region: Some(hq), ..Default::default() });
        w.person_mut(p).wealth += rev * 0.002;
        w.firm_mut(f).ceo = Some(p);
    }
    let firm = w.firm(f);
    let taken: f64 = firm.owners.iter().map(|o| o.1).sum();
    if !matches!(firm.ownership, Ownership::Private | Ownership::Listed) || firm.owners.iter().any(|o| matches!(o.0, E::Person(_))) || taken > 0.8 { return; }
    let share = (if firm.ownership == Ownership::Private { m.rng.range(0.55, 1.0) } else { m.rng.range(0.12, 0.4) }).min(1.0 - taken);
    let same: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active() && p.roles[0] == Role::Owner).map(|p| p.id).collect();
    let p = if !same.is_empty() && m.rng.chance(0.25) { same[m.rng.below(same.len())] } else { m.person(w, Role::Owner, Spec { employer: Some(E::Firm(f)), influence: weight * 1.05, wealth: 100.0, region: Some(hq), ..Default::default() }) };
    w.person_mut(p).wealth += rev * share * 0.6;
    w.firm_mut(f).owners.push((E::Person(p), share));
}

fn politicians(w: &mut World, m: &mut Maker) {
    let c = m.c;
    let po = w.country(c).politics.clone();
    let mut set: Vec<(Office, PersonId)> = po.offices.clone();
    let mut leaders: Vec<Option<PersonId>> = po.parties.iter().map(|p| p.leader).collect();
    for (i, p) in po.parties.iter().enumerate() {
        if leaders[i].is_some() { continue; }
        let named = !p.leader_name.is_empty();
        leaders[i] = Some(m.person(w, Role::Politician, Spec { party: Some(i as u8), views: Some(p.views), name: Some(p.leader_name.clone()), female: named.then_some(p.leader_female), influence: 0.45 + 0.5 * p.vote.max(p.polls), wealth: 20.0, ..Default::default() }));
    }
    let named = |set: &Vec<(Office, PersonId)>, o: Office| set.iter().find(|x| x.0 == o).map(|x| x.1);
    let gov_party = po.government.coalition.iter().copied().max_by_key(|i| po.parties.get(*i as usize).map_or(0, |p| p.seats)).or_else(|| (0..po.parties.len() as u8).max_by_key(|i| po.parties[*i as usize].seats));
    let gov_views = gov_party.map(|i| po.parties[i as usize].views);
    let mut ruler = po.ruler.as_ref().and_then(|r| r.person);
    let one_man = !po.regime.democratic();
    let royal = matches!(po.regime, Regime::AbsoluteMonarchy | Regime::ConstitutionalMonarchy);
    if ruler.is_none() && (po.ruler.is_some() || one_man || royal) {
        let r = po.ruler.clone().unwrap_or_default();
        let role = match po.regime { Regime::Theocracy => Role::Cleric, Regime::Junta => Role::Officer, _ if royal => Role::Royal, _ => Role::Politician };
        let known = !r.name.is_empty();
        let party = (!royal).then_some(gov_party).flatten();
        ruler = Some(m.person(w, role, Spec { party, views: gov_views, name: Some(r.name), female: known.then_some(r.female), born: (r.born > 0).then_some(r.born), influence: if one_man { 1.0 } else { 0.5 }, wealth: if royal { 20000.0 } else { 300.0 }, ..Default::default() }));
        if let Some(h) = r.heir.filter(|h| h.person.is_none()) {
            let known = !h.name.is_empty();
            let p = m.person(w, role, Spec { views: gov_views, name: Some(h.name), female: known.then_some(h.female), born: (h.born > 0).then_some(h.born), influence: 0.6, wealth: if royal { 5000.0 } else { 80.0 }, ..Default::default() });
            if let Some(x) = w.country_mut(c).politics.ruler.as_mut().and_then(|r| r.heir.as_mut()) { x.person = Some(p); }
        }
    }
    let mut president = po.presidency.as_ref().and_then(|p| p.person);
    if let (None, Some(p)) = (president, &po.presidency) {
        let leader = p.party.and_then(|i| leaders.get(i as usize).copied().flatten()).filter(|l| !p.name.is_empty() && w.person(*l).name() == p.name);
        let known = !p.name.is_empty();
        president = leader.or_else(|| Some(m.person(w, Role::Politician, Spec { party: p.party, views: p.party.and_then(|i| po.parties.get(i as usize)).map(|x| x.views), name: Some(p.name.clone()), female: known.then_some(p.female), influence: 0.55 + 0.4 * p.powers, wealth: 25.0, ..Default::default() })));
    }
    let head = named(&set, Office::HeadOfState).or(ruler).or(president);
    let minister = |w: &mut World, m: &mut Maker, party: Option<u8>, inf: f64| m.person(w, Role::Politician, Spec { party, views: party.and_then(|i| po.parties.get(i as usize)).map(|p| p.views).or(gov_views), influence: inf, wealth: 18.0, ..Default::default() });
    let chief = named(&set, Office::HeadOfGovernment).or(match po.regime {
        Regime::Presidential => president,
        Regime::AbsoluteMonarchy | Regime::Theocracy | Regime::Junta | Regime::Autocracy | Regime::OneParty => ruler,
        _ => gov_party.and_then(|i| leaders[i as usize]),
    }).unwrap_or_else(|| minister(w, m, gov_party, 0.8));
    let head = head.unwrap_or(chief);
    w.person_mut(chief).influence = w.person(chief).influence.max(0.85);
    let put = |set: &mut Vec<(Office, PersonId)>, w: &mut World, o: Office, p: PersonId| {
        if !set.iter().any(|x| x.0 == o) { set.push((o, p)); }
        let x = w.person_mut(p);
        if x.office.is_none() { x.office = Some(o); }
        if Office::CABINET.contains(&o) && !x.roles.contains(&Role::Minister) { x.roles.push(Role::Minister); }
    };
    put(&mut set, w, Office::HeadOfGovernment, chief);
    put(&mut set, w, Office::HeadOfState, head);
    let full = w.country(c).full();
    let cabinet: &[Office] = if full { &Office::CABINET } else { &[Office::Finance, Office::Defense] };
    for o in cabinet {
        if named(&set, *o).is_some() { continue; }
        let party = po.portfolio.iter().find(|x| x.0 == *o).map(|x| x.1).or(gov_party);
        let p = minister(w, m, party, 0.55);
        put(&mut set, w, *o, p);
    }
    for (o, role, e, inf) in [(Office::IntelligenceChief, Role::Spy, Some(E::Agency(c, 0)), 0.65), (Office::ArmyChief, Role::Officer, Some(E::Agency(c, 6)), 0.65)] {
        if named(&set, o).is_none() { let p = m.person(w, role, Spec { employer: e, influence: inf, wealth: 14.0, ..Default::default() }); put(&mut set, w, o, p); }
    }
    if full {
        if named(&set, Office::CentralBankGovernor).is_none() { let p = m.person(w, Role::Banker, Spec { influence: 0.6, wealth: 30.0, ..Default::default() }); put(&mut set, w, Office::CentralBankGovernor, p); }
        if named(&set, Office::Speaker).is_none() { let p = minister(w, m, gov_party, 0.5); put(&mut set, w, Office::Speaker, p); }
    }
    if named(&set, Office::OppositionLeader).is_none() {
        let best = (0..po.parties.len()).filter(|i| !po.government.coalition.contains(&(*i as u8)) && Some(*i as u8) != gov_party).max_by_key(|i| po.parties[*i].seats).and_then(|i| leaders[i]);
        if let Some(p) = best.or_else(|| (!full).then(|| m.person(w, Role::Politician, Spec { influence: 0.4, wealth: 12.0, ..Default::default() }))) { put(&mut set, w, Office::OppositionLeader, p); }
    }
    let q = &mut w.country_mut(c).politics;
    for (p, l) in q.parties.iter_mut().zip(leaders) { p.leader = l; }
    q.offices = set;
    q.government.leader = if one_man || po.regime == Regime::Presidential { if po.regime == Regime::Presidential { head } else { ruler.unwrap_or(chief) } } else { chief };
    if let Some(r) = q.ruler.as_mut() { r.person = ruler; }
    if let Some(p) = q.presidency.as_mut() { p.person = president; }
}

fn party_money(w: &mut World, m: &mut Maker) {
    let c = m.c;
    let firms = big_firms(w, c, 15);
    let n = w.country(c).politics.parties.len();
    if firms.is_empty() { return; }
    let open = policy(w, m.d, c, "lobbying_transparency");
    for i in 0..n {
        for _ in 0..1 + m.rng.below(3) {
            let f = firms[m.rng.below(firms.len())];
            let to = w.firm(f).owners.iter().find(|o| matches!(o.0, E::Person(_))).map_or(E::Firm(f), |o| if m.rng.chance(0.5) { o.0 } else { E::Firm(f) });
            let s = m.rng.range(0.2, 0.5);
            m.tie(w, E::Party(c, i as u8), to, TieKind::Funds, s, 0.8 - 0.5 * open);
        }
    }
}

fn pick_like(w: &World, m: &mut Maker, me: PersonId, pool: &[PersonId], f: impl Fn(&Person) -> f64) -> Option<PersonId> {
    let cand: Vec<PersonId> = (0..14).filter_map(|_| m.rng.pick(pool).copied()).filter(|p| *p != me).collect();
    let ws: Vec<f64> = cand.iter().map(|p| f(w.person(*p))).collect();
    m.rng.weighted(&ws).map(|i| cand[i])
}

pub fn connect(w: &mut World, m: &mut Maker, id: PersonId, pool: &[PersonId]) {
    use Role::*;
    let c = m.c;
    let me = E::Person(id);
    let p = w.person(id).clone();
    let role = p.roles[0];
    let corrupt = m.corrupt;
    let of = |w: &World, r: &[Role]| -> Vec<PersonId> { pool.iter().copied().filter(|x| *x != id && r.contains(&w.person(*x).roles[0])).collect() };
    if let Some(i) = p.party {
        m.tie(w, me, E::Party(c, i), TieKind::Member, 0.45 + 0.3 * p.traits.loyalty, 0.0);
        let boss = w.country(c).politics.parties.get(i as usize).and_then(|x| x.leader).filter(|l| *l != id);
        if let Some(l) = boss { if m.rng.chance(0.35 + 0.4 * p.traits.ambition) { let s = m.rng.range(0.3, 0.7); m.tie(w, me, E::Person(l), TieKind::Patron, s, 0.1); } }
    }
    match p.employer {
        Some(E::Firm(f)) if role == Owner => { let share = w.firm(f).owners.iter().find(|o| o.0 == me).map_or(0.3, |o| o.1); m.tie(w, me, E::Firm(f), TieKind::Owns, 0.45 + 0.55 * share, 0.05); m.tie(w, E::Firm(f), me, TieKind::Influences, 0.35, 0.0); }
        Some(e) => { m.tie(w, me, e, TieKind::WorksFor, match role { Ceo => 0.9, Editor => 0.65, Journalist => 0.5, _ => 0.6 }, 0.0); if role == Ceo { m.tie(w, e, me, TieKind::Influences, 0.3, 0.0); } }
        None => {}
    }
    for f in w.country(c).firms.iter().filter(|f| f.owners.iter().any(|o| o.0 == me)).map(|f| (f.id, f.owners.iter().find(|o| o.0 == me).map_or(0.3, |o| o.1))).collect::<Vec<_>>() { m.tie(w, me, E::Firm(f.0), TieKind::Owns, 0.45 + 0.55 * f.1, 0.1); }
    let firms = big_firms(w, c, 18);
    let any_firm = |m: &mut Maker| -> Option<FirmId> { let ws: Vec<f64> = (0..firms.len()).map(|i| 1.0 / (1.0 + i as f64 * 0.25)).collect(); m.rng.weighted(&ws).map(|i| firms[i]) };
    if matches!(role, Mp | Politician | Minister) {
        if m.rng.chance(0.42 + 0.3 * p.traits.greed) { if let Some(f) = any_firm(m) { let s = m.rng.range(0.35, 0.85); let k = if m.rng.chance(0.75) { TieKind::Funds } else { TieKind::WorksFor }; m.tie(w, me, E::Firm(f), k, s, 0.55); } }
        if m.rng.chance(0.3 * p.traits.greed) { if let Some(o) = pick_like(w, m, id, &of(w, &[Owner, Ceo, Banker]), |x| x.influence) { let s = m.rng.range(0.25, 0.6); m.tie(w, me, E::Person(o), TieKind::Owes, s, 0.8); } }
        if m.rng.chance(0.55) { if let Some(j) = pick_like(w, m, id, &of(w, &[Journalist, Editor]), |x| 1.2 - view_distance(&x.views, &p.views)) { let s = m.rng.range(0.25, 0.6); m.tie(w, me, E::Person(j), TieKind::Friend, s, 0.4); m.tie(w, E::Person(j), me, TieKind::Friend, s * 0.8, 0.4); } }
        if m.rng.chance(0.1 * corrupt) { if let Some(g) = w.gangs.iter().filter(|g| g.home == c).map(|g| g.id).next() { let s = m.rng.range(0.3, 0.7); m.tie(w, me, E::Gang(g), TieKind::Funds, s, 1.0); } }
        let g = m.rng.below(10) as u8;
        m.tie(w, me, E::Group(c, g), TieKind::Member, 0.25, 0.0);
    }
    match role {
        UnionLeader => { let g = [GroupKind::Workers, GroupKind::PublicServants, GroupKind::ServiceWorkers, GroupKind::Farmers][m.rng.below(4)]; m.tie(w, me, E::Group(c, g.i() as u8), TieKind::Member, 0.65, 0.0); if let Some(f) = any_firm(m) { m.tie(w, me, E::Firm(f), TieKind::WorksFor, 0.35, 0.0); } }
        Cleric => { let g = if m.rng.chance(0.5) { GroupKind::Retirees } else { GroupKind::Farmers }; m.tie(w, me, E::Group(c, g.i() as u8), TieKind::Member, 0.4, 0.0); }
        Activist => { let g = [GroupKind::Students, GroupKind::Professionals, GroupKind::Jobless, GroupKind::Farmers][m.rng.below(4)]; m.tie(w, me, E::Group(c, g.i() as u8), TieKind::Member, 0.5, 0.0); }
        Scientist | Judge => m.tie(w, me, E::Group(c, GroupKind::Professionals.i() as u8), TieKind::Member, 0.3, 0.0),
        Criminal => {
            let gangs: Vec<GangId> = w.gangs.iter().filter(|g| g.home == c || g.presence.iter().any(|x| x.0 == c && x.1 > 0.1)).map(|g| g.id).collect();
            if let Some(g) = p.employer.and_then(|e| if let E::Gang(g) = e { Some(g) } else { None }).or_else(|| m.rng.pick(&gangs).copied()) { w.person_mut(id).employer = Some(E::Gang(g)); m.tie(w, me, E::Gang(g), TieKind::Member, 0.75, 0.7); }
        }
        _ => {}
    }
    if matches!(role, Spy | Officer | Judge) && m.rng.chance(0.18 * corrupt) {
        if let Some(b) = pick_like(w, m, id, &of(w, &[Criminal, Owner]), |x| x.influence) { let s = m.rng.range(0.25, 0.65); let k = if m.rng.chance(0.5) { TieKind::Leverage } else { TieKind::Owes }; m.tie(w, me, E::Person(b), k, s, 1.0); }
    }
    for _ in 0..1 + m.rng.below(3) {
        let friend = pick_like(w, m, id, pool, |x| (1.1 - view_distance(&x.views, &p.views)).powi(3) * if x.region == p.region { 2.0 } else { 1.0 } * if x.roles[0] == role { 1.6 } else { 1.0 });
        if let Some(q) = friend { let s = m.rng.range(0.25, 0.75); m.tie(w, me, E::Person(q), TieKind::Friend, s, 0.25); let back = s * m.rng.range(0.7, 1.0); m.tie(w, E::Person(q), me, TieKind::Friend, back, 0.25); }
    }
    if m.rng.chance(0.55) {
        let rival = pick_like(w, m, id, pool, |x| if x.roles[0] == role { 1.5 + x.traits.ambition } else { 0.3 } + view_distance(&x.views, &p.views));
        if let Some(q) = rival { let s = -m.rng.range(0.15, 0.5); m.tie(w, me, E::Person(q), TieKind::Rival, s, 0.3); if m.rng.chance(0.7) { m.tie(w, E::Person(q), me, TieKind::Rival, s, 0.3); } }
    }
    if m.rng.chance(0.13) {
        let kin = pick_like(w, m, id, pool, |x| if x.roles[0] != role && (x.born - p.born).abs() < 18 && x.family.iter().all(|r| r.person.is_none()) { 0.5 + x.influence } else { 0.0 });
        if let Some(q) = kin {
            let s = m.rng.range(0.45, 0.85);
            let (x, y) = (w.person(q).clone(), &p);
            let rel = |f: bool| if f { "sister_in_law" } else { "brother_in_law" };
            w.person_mut(id).family.push(Relative { name: x.name(), relation: rel(x.female).into(), adult: true, closeness: s, alive: true, person: Some(q) });
            w.person_mut(q).family.push(Relative { name: y.name(), relation: rel(y.female).into(), adult: true, closeness: s, alive: true, person: Some(id) });
            m.tie(w, me, E::Person(q), TieKind::Family, s, 0.35);
            m.tie(w, E::Person(q), me, TieKind::Family, s, 0.35);
        }
    }
    let circle: Vec<E> = w.ties.of(me).filter(|t| matches!(t.to, E::Person(_))).map(|t| t.to).collect();
    let counter = w.country(c).services.counter;
    for i in 0..w.person(id).secrets.len() {
        let knows = m.rng.pick(&circle).copied().filter(|_| m.rng.chance(0.4));
        let state = m.rng.chance(counter * 0.25);
        let s = &mut w.person_mut(id).secrets[i];
        s.known_by.extend(knows);
        if state { s.known_by.push(E::Country(c)); }
        if let (Some(E::Person(k)), true) = (knows, s.severity > 0.6) { let sv = s.severity; if m.rng.chance(0.3) { m.tie(w, me, E::Person(k), TieKind::Leverage, sv * 0.7, 1.0); } }
    }
}

pub fn service_target(w: &World, d: &GameData, c: CountryId) -> [f64; 3] {
    let co = w.country(c);
    let def = &d.countries[c.i()];
    let eff = def.ind("gov_eff");
    let size = clamp01((co.econ.m.gdp.max(1.0).log10() - 4.0) / 3.4);
    let money = (policy(w, d, c, "spend_intelligence") / 0.003).clamp(0.0, 3.0).sqrt();
    let nuke = if def.nuclear { 0.12 } else { 0.0 };
    let tech = def.shadow.get("cyber_offense").copied().unwrap_or(0.2);
    [clamp01((0.08 + 0.25 * eff + 0.4 * size) * (0.55 + 0.45 * money) + nuke), clamp01((0.15 + 0.35 * eff + 0.15 * size) * (0.6 + 0.4 * money) + 0.15 * policy(w, d, c, "surveillance")), clamp01(0.08 + 0.45 * tech + 0.2 * co.society.education + 0.15 * size + 0.1 * policy(w, d, c, "cyber_defense"))]
}
pub fn closeness(w: &World, a: CountryId, b: CountryId) -> f64 {
    let (x, y) = (w.country(a), w.country(b));
    let allies = x.blocs.iter().any(|k| matches!(k.as_str(), "EU" | "NATO" | "CSTO" | "GCC" | "EAEU") && y.in_bloc(k));
    let near = match (x.regions.first(), y.regions.first()) { (Some(p), Some(q)) => { let d = (p.lat - q.lat).hypot((p.lon - q.lon) * p.lat.to_radians().cos()); (1.0 - d / 45.0).max(0.0) } _ => 0.0 };
    clamp01(0.25 + 0.35 * near + if allies { 0.35 } else { 0.0 } + 0.25 * clamp01((y.econ.m.gdp.max(1.0).log10() - 5.0) / 2.5))
}
pub fn init_services(w: &mut World, d: &GameData) {
    for c in w.country_ids() {
        let t = service_target(w, d, c);
        let intel: Vec<f32> = w.country_ids().map(|b| if b == c { 1.0 } else { (t[0] * closeness(w, c, b)) as f32 }).collect();
        let s = &mut w.country_mut(c).services;
        (s.foreign, s.counter, s.cyber, s.loyalty) = (t[0], t[1], t[2], 0.65);
        s.intel = intel;
        s.points_gain = 4.0 + 10.0 * (t[0] + t[1]) / 2.0;
        s.points = s.points_gain * 4.0;
    }
}
pub fn init_agents(w: &mut World, ctx: &Ctx) {
    let people = by_country(w);
    for x in w.country_ids() {
        let f = w.country(x).services.foreign;
        if f < 0.45 { continue; }
        let mut rng = ctx.rng("people.agents", x.0 as u64);
        let ws: Vec<f64> = w.country_ids().map(|b| if b == x || !w.country(b).full() { 0.0 } else { let share = w.country(x).blocs.iter().any(|k| (k == "EU" || k == "NATO" || k == "CSTO") && w.country(b).in_bloc(k)); w.country(b).econ.m.gdp.max(1.0).log10().powi(3) * closeness(w, x, b) * if share { 0.15 } else { 1.0 } }).collect();
        for _ in 0..(f * 9.0) as usize {
            let Some(b) = rng.weighted(&ws) else { break };
            let cand: Vec<PersonId> = (0..12).filter_map(|_| rng.pick(&people[b]).copied()).filter(|p| w.person(*p).office != Some(Office::HeadOfGovernment)).collect();
            let fit: Vec<f64> = cand.iter().map(|p| { let t = &w.person(*p).traits; (1.2 - t.loyalty) * (0.3 + t.greed) * (1.1 - t.integrity) }).collect();
            if let Some(i) = rng.weighted(&fit) { let s = rng.range(0.4, 0.8); tie_between(w, E::Person(cand[i]), E::Country(x), TieKind::Agent, s, true, vec![x]); }
        }
    }
}
pub fn init_dossiers(w: &mut World) {
    for c in w.country_ids() {
        let known: Vec<PersonId> = w.country(c).politics.offices.iter().map(|o| o.1).collect();
        for p in known { w.country_mut(c).services.dossiers.insert(p, 0.35); }
    }
}
