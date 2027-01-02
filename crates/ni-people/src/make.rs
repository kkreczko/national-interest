use crate::rules::{Rules, rules};
use crate::names::{Names, names};
use ni_core::prelude::*;
use EntityRef as E;

pub fn clamp01(x: f64) -> f64 { x.clamp(0.0, 1.0) }
pub fn policy(w: &World, d: &GameData, c: CountryId, k: &str) -> f64 { w.country(c).policy(d.policy(k)) }
pub fn income_unit(w: &World, c: CountryId) -> f64 { let co = w.country(c); (co.econ.m.gdp / (co.population() * 1000.0).max(1.0)).max(1e-4) }

pub fn usual(d: &GameData, r: Role) -> Traits { traits(rules(d).make.traits[role_id(r)]) }
fn traits(t: [f64; 9]) -> Traits { Traits { ambition: t[0], courage: t[1], greed: t[2], integrity: t[3], loyalty: t[4], cunning: t[5], empathy: t[6], aggression: t[7], competence: t[8] } }

pub fn by_country(w: &World) -> Vec<Vec<PersonId>> {
    let mut v = vec![vec![]; w.countries.len()];
    for p in w.people.iter().filter(|p| p.active()) { v[p.country.i()].push(p.id); }
    v
}

#[derive(Clone, Default)]
pub struct Spec { pub party: Option<u8>, pub views: Option<Views>, pub name: Option<String>, pub female: Option<bool>, pub born: Option<i32>, pub employer: Option<E>, pub influence: f64,
    pub wealth: f64, pub office: Option<Office>, pub region: Option<RegionId> }

pub const ROLES: [Role; 20] = [Role::Politician, Role::Mp, Role::Minister, Role::Officer, Role::Spy, Role::Ceo, Role::Owner, Role::Journalist, Role::Editor, Role::UnionLeader, Role::Cleric, Role::Judge, Role::Activist, Role::Scientist, Role::Criminal, Role::Diplomat, Role::Banker, Role::Royal, Role::Senator, Role::Governor];
const SECRETS: &[(&str, &[Role])] = {
    use Role::*;
    &[("affair", &[]), ("gambling", &[]), ("addiction", &[]), ("illness", &[]), ("fatal_crash", &[]), ("hidden_company", &[Politician, Mp, Senator, Governor, Minister, Judge, Spy, Officer, Editor]),
      ("bribe_taken", &[Politician, Mp, Senator, Governor, Minister, Judge, Officer, Spy, Diplomat]), ("nepotism", &[Politician, Mp, Senator, Governor, Minister, Officer, Cleric, Ceo]), ("plagiarism", &[Politician, Mp, Senator, Governor, Minister, Scientist, Journalist]),
      ("tax_fraud", &[Ceo, Owner, Banker, Royal, Criminal]), ("embezzlement", &[Ceo, Banker, UnionLeader, Cleric, Minister, Activist]), ("safety_fraud", &[Ceo, Owner]), ("gang_links", &[Politician, Mp, Senator, Governor, Minister, Judge, Owner, Officer, Spy]),
      ("covered_crime", &[Judge, Officer, Spy, Cleric, Minister]), ("war_crime", &[Officer]), ("sold_sources", &[Journalist, Editor]), ("fake_research", &[Scientist]), ("informer", &[Politician, Mp, Cleric, Activist, UnionLeader, Journalist])]
};
pub fn secret_keys() -> impl Iterator<Item = &'static str> { SECRETS.iter().map(|s| s.0) }
pub const GOALS: [&str; 10] = ["power", "wealth", "ideology", "justice", "truth", "security", "prestige", "family", "independence", "reform"];

pub fn role_key(p: &Person) -> String { format!("role.{}{}", if p.female { "female." } else { "" }, role_id(p.roles[0])) }
pub fn role_id(r: Role) -> &'static str {
    use Role::*;
    match r { Politician => "politician", Mp => "mp", Minister => "minister", Officer => "officer", Spy => "spy", Ceo => "ceo", Owner => "owner", Journalist => "journalist", Editor => "editor", UnionLeader => "union_leader", Cleric => "cleric", Judge => "judge", Activist => "activist", Scientist => "scientist", Criminal => "criminal", Diplomat => "diplomat", Banker => "banker", Royal => "royal", Senator => "senator", Governor => "governor" }
}

pub struct Maker<'a> { pub d: &'a GameData, pub names: &'static Names, pub c: CountryId, pub rng: Rng, women: f64, corrupt: f64, center: Views, unit: f64, regions: Vec<(RegionId, f64)> }
impl<'a> Maker<'a> {
    pub fn new(w: &World, d: &'a GameData, c: CountryId, rng: Rng) -> Self {
        let rule = &rules(d).make;
        let co = w.country(c);
        let regions = co.regions.iter().map(|r| (r.id, r.pop.total() * if r.id == co.capital { rule.capital_pull } else { 1.0 })).collect();
        Maker { d, names: names(d), c, rng, women: rule.women[0] + rule.women[1] * policy(w, d, c, "gender_equality"), corrupt: 1.0 - co.clean(), center: co.politics.center, unit: income_unit(w, c), regions }
    }
    pub fn person(&mut self, w: &mut World, role: Role, s: Spec) -> PersonId {
        let rule = &rules(self.d).make;
        let id = PersonId(w.people.len() as u32);
        let def = &self.d.countries[self.c.i()];
        let rng = &mut self.rng;
        let female = s.female.unwrap_or_else(|| rng.chance(match role { Role::Officer | Role::Criminal => self.women * rule.women_armed, Role::Cleric => self.women * rule.women_clergy, Role::Activist | Role::Scientist | Role::Journalist => (self.women * rule.women_civic[0]).min(rule.women_civic[1]), _ => self.women }));
        let culture = self.names.culture(def, rng).to_string();
        let (mut first, mut last, mut raw) = self.names.person(&culture, female, rng);
        if let Some(n) = s.name.filter(|n| !n.trim().is_empty()) {
            let n = n.trim().to_string();
            let part = |k: usize| both(|l| { let n = spelled(&n, l); let (a, b) = n.split_once(' ').unwrap_or(("", n)); [a, b][k].to_string() });
            (first, last) = (part(0), part(1));
            raw = last.clone();
        }
        let year = w.date.year();
        let [lo, hi] = match role { Role::Activist => rule.age_activist, Role::Journalist => rule.age_journalist, Role::Officer | Role::Judge | Role::Cleric | Role::Governor => rule.age_senior, Role::Royal => rule.age_royal, Role::Spy | Role::Criminal => rule.age_hard, Role::Owner => rule.age_owner, _ => rule.age_other };
        let born = s.born.filter(|b| *b > 1900).unwrap_or_else(|| year - (rng.range(lo, hi) + rng.range(lo, hi)) as i32 / 2);
        let age = year - born;
        let rv = rule.views[role_id(role)];
        let mut views = s.views.unwrap_or_else(|| std::array::from_fn(|i| self.center[i] * rule.views_center + rv[i]));
        views.iter_mut().for_each(|x| *x = (*x + rng.normal() * if s.views.is_some() { rule.views_spread[0] } else { rule.views_spread[1] }).clamp(-1.0, 1.0));
        let b = rule.traits[role_id(role)];
        let mut t: [f64; 9] = std::array::from_fn(|i| (b[i] + rng.normal() * rule.trait_spread).clamp(rule.trait_range[0], rule.trait_range[1]));
        t[3] = (t[3] - (self.corrupt - rule.corrupt_usual) * rule.corrupt_integrity).clamp(rule.trait_range[0], rule.trait_range[1]);
        let traits = traits(t);
        let mut secrets = vec![];
        for (k, roles) in SECRETS {
            if !roles.is_empty() && !roles.contains(&role) { continue; }
            let r = &rule.secret_rates[*k];
            let p = r.rate * ((1.0 - t[3]) / (1.0 - rule.secret_integrity)).powi(r.bent) * (self.corrupt / rule.secret_corrupt).powi(r.corrupt);
            if secrets.len() < rule.secrets_most && rng.chance(p) { secrets.push(Secret { key: k.to_string(), args: args! {"year" => year - 1 - rng.below((age - rule.adult_from).clamp(rule.secret_years[0], rule.secret_years[1]) as usize) as i32}, severity: rng.range(rule.secrets[*k][0], rule.secrets[*k][1]), known_by: vec![], public: false, fake: false }); }
        }
        let mut family = vec![];
        let names = self.names;
        let mut kin = |rng: &mut Rng, rel: &str, female: bool, adult: bool, close: f64| {
            let (a, b) = names.kin(&culture, &raw, female, rng);
            let n = both(|l| format!("{} {}", spelled(&a, l), spelled(&b, l)));
            family.push(Relative { name: n, relation: rel.into(), adult, closeness: clamp01(close + rng.normal() * rule.kin_spread), alive: true, person: None });
        };
        let family_role = role != Role::Cleric;
        if family_role && age > rule.married_from && rng.chance(rule.married) { kin(rng, if female { "husband" } else { "wife" }, !female, true, rule.close_spouse); }
        if family_role && age > rule.parent_from {
            for _ in 0..rng.below(rule.children) { let child = rng.below((age - rule.child_after).clamp(1, rule.child_oldest) as usize); let g = rng.chance(rule.girl); kin(rng, if g { "daughter" } else { "son" }, g, child >= rule.child_adult, rule.close_child); }
        }
        if rng.chance(rule.sibling) { let g = rng.chance(rule.girl); kin(rng, if g { "sister" } else { "brother" }, g, true, rule.close_sibling); }
        if age < rule.parent_until && rng.chance(rule.parent) { let g = rng.chance(rule.mother); kin(rng, if g { "mother" } else { "father" }, g, true, rule.close_parent); }
        let w_goal = [t[0], t[2], views.iter().map(|x| x.abs()).fold(0.0, f64::max), t[3] * t[6] * rule.goal_justice, if matches!(role, Role::Journalist | Role::Scientist) { rule.goal_truth[0] } else { rule.goal_truth[1] }, if matches!(role, Role::Officer | Role::Spy) { rule.goal_security[0] } else { rule.goal_security[1] }, t[0] * rule.goal_prestige, t[6] * rule.goal_family, (1.0 - t[4]) * rule.goal_independence, t[3] * t[8]];
        let goal = GOALS[rng.weighted(&w_goal.map(|x| x.powi(rule.goal_power))).unwrap_or(0)].to_string();
        let region = s.region.or_else(|| rng.weighted(&self.regions.iter().map(|r| r.1).collect::<Vec<_>>()).map(|i| self.regions[i].0));
        let mut roles = vec![role];
        if s.office.is_some_and(|o| Office::CABINET.contains(&o)) && role != Role::Minister { roles.push(Role::Minister); }
        w.people.push(Person {
            id, country: self.c, first, last, female, born, face: rng.next_u64() as u32, roles, office: s.office, party: s.party, employer: s.employer, region, status: LifeStatus::Active, views, traits,
            opinion: Default::default(), memories: vec![], secrets, family,
            influence: clamp01(s.influence * (rule.influence_talent[0] + rule.influence_talent[1] * (t[0] + t[8]) / 2.0) + rng.normal() * rule.influence_spread), wealth: self.unit * s.wealth * (rule.wealth_spread * rng.normal()).exp(), stress: rng.range(rule.stress_start[0], rule.stress_start[1]), fear: 0.0, health: (1.0 - (age - rule.health_from).max(0) as f64 * rule.health_age + rng.normal() * rule.health_spread).clamp(rule.health_least, 1.0), goal, last_act: None, vitals: Default::default(), fortune: Default::default(), backbench: false, served: false, skills: None,
        });
        let now = w.date;
        w.person_mut(id).settle_skills(now);
        id
    }
    pub fn tie(&mut self, w: &mut World, from: E, to: E, kind: TieKind, strength: f64, hidden: f64) {
        if from == to || w.ties.of(from).any(|t| t.to == to && t.kind == kind) { return; }
        let hidden = self.rng.chance(hidden);
        w.ties.add(Tie { from, to, kind, strength: strength.clamp(-1.0, 1.0), since: w.date, hidden, known_to: vec![] });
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

pub fn size(w: &World, c: CountryId, rs: &'static Rules) -> f64 { let rule = &rs.make; rule.size[0] + rule.size[1] * clamp01((w.country(c).population().max(1.0).log10() - rule.size_from) / rule.size_span) }

pub fn count(w: &World, people: &[PersonId], r: Role) -> usize { people.iter().filter(|p| w.person(**p).roles[0] == r).count() }

pub fn big_firms(w: &World, c: CountryId, n: usize) -> Vec<FirmId> {
    let mut v: Vec<&Firm> = w.country(c).firms.iter().filter(|f| !f.bankrupt).collect();
    v.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y).then(b.workers.total_cmp(&a.workers)).then(a.id.cmp(&b.id)));
    v.into_iter().take(n).map(|f| f.id).collect()
}

fn media(w: &mut World, m: &mut Maker) {
    let rs = rules(m.d);
    let rule = &rs.make;
    let c = m.c;
    let (pf, state) = (policy(w, m.d, c, "press_freedom"), policy(w, m.d, c, "state_media"));
    let co = w.country(c);
    let city = m.d.regions.get(co.capital.i()).map_or(co.iso3.clone(), |r| if w.settings.lang == "pl" { r.city_pl.clone() } else { r.city_en.clone() });
    let city = if city.is_empty() { m.d.countries[c.i()].name_en.clone() } else { city };
    let list = m.names.media(&m.d.countries[c.i()], &city);
    let n = if co.full() { (rule.media_count[0] + size(w, c, rs) / rule.media_count[1]) as usize } else { 1 };

    let gv = crate::attitude::gov(w, c, rs).views;
    for (i, name) in list.into_iter().take(n).enumerate() {
        let state_owned = i == 0 || (pf < rule.state_media_free && i != rule.state_media_spared && m.rng.chance(state));
        let mut v: Views = std::array::from_fn(|k| (rule.media_views[i % 8][k] + m.center[k] * rule.media_center + m.rng.normal() * rule.media_views_spread).clamp(-1.0, 1.0));
        if state_owned { v = std::array::from_fn(|k| v[k] * (1.0 - state) + gv[k] * state); }
        let independence = if state_owned { clamp01(pf * rule.state_independence[0] - state * rule.state_independence[1]) } else { clamp01(rule.independence[0] + rule.independence[1] * pf + m.rng.normal() * rule.independence[2]) };
        let owner = state_owned.then_some(E::Country(c));
        w.country_mut(c).media.push(MediaOutlet { name, owner, views: v, reach: rule.media_reach[i % 8] * m.rng.range(rule.reach_spread[0], rule.reach_spread[1]), quality: clamp01(rule.media_quality[i % 8] + m.rng.normal() * rule.quality_spread), independence, journalists: vec![], articles: vec![], inquiries: vec![] });
    }
}

pub fn fill(w: &mut World, d: &GameData, c: CountryId, rng: Rng, start: bool) -> Vec<PersonId> {
    let rs = rules(d);
    let rule = &rs.make;
    let mut m = Maker::new(w, d, c, rng);
    let before = w.people.len();
    let full = w.country(c).full();
    if start { politicians(w, &mut m); if w.country(c).media.is_empty() { media(w, &mut m); } }
    let have: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active()).map(|p| p.id).collect();
    let n = if full { size(w, c, rs) } else { 0.0 };
    let want = |k: f64| (n * k).round() as usize;
    let top = |w: &mut World, m: &mut Maker, r: Role, target: usize, f: &mut dyn FnMut(&mut Maker, usize) -> Spec| {
        let k = count(w, &have, r);
        for i in k..target { let s = f(m, i); m.person(w, r, s); }
    };
    if full {
        if w.country(c).politics.parties.is_empty() { top(w, &mut m, Role::Mp, (n * rule.mp_share) as usize, &mut |_, _| Spec { influence: rule.mp[0], wealth: rule.mp[1], ..Default::default() }); }
        crate::seats::settle(w, &mut m);
    }
    let spies = if full { want(rule.spies_share).max(rule.spies_least) } else { 1 };
    top(w, &mut m, Role::Spy, spies, &mut |_, i| { let a = (i % 6) as u8; Spec { employer: Some(E::Agency(c, a)), influence: if i < 6 { rule.spy_head[0] } else { rule.spy_head[1] }, wealth: rule.spy_wealth, office: None, ..Default::default() } });
    top(w, &mut m, Role::Officer, if full { want(rule.officers_share) } else { 1 }, &mut |_, i| Spec { employer: Some(E::Agency(c, 6)), influence: if i < rule.officer_top { rule.officer_rank[0] } else { rule.officer_rank[1] }, wealth: rule.officer_wealth, ..Default::default() });
    if full {
        let firms = big_firms(w, c, want(rule.firms_share));
        let outlets = w.country(c).media.len();
        for (rank, f) in firms.iter().enumerate() { staff_firm(w, &mut m, *f, rank); }
        for i in 0..outlets {
            let e = E::Media(c, i as u8);
            let v = w.country(c).media[i].views;
            let mine = |w: &World, r: Role| have.iter().any(|p| w.person(*p).employer == Some(e) && w.person(*p).roles[0] == r);
            let q = w.country(c).media[i].reach.sqrt();
            if !mine(w, Role::Editor) { m.person(w, Role::Editor, Spec { employer: Some(e), views: Some(v), influence: rule.editor[0] + rule.editor[1] * q, wealth: rule.editor[2], ..Default::default() }); }
            let k = w.country(c).media[i].journalists.iter().filter(|j| w.person(**j).active()).count();
            for _ in k..if n > rule.newsroom_from { rule.newsroom[0] } else { rule.newsroom[1] } {
                let p = m.person(w, Role::Journalist, Spec { employer: Some(e), views: Some(v), influence: rule.journalist[0] + rule.journalist[1] * q, wealth: rule.journalist[2], ..Default::default() });
                w.country_mut(c).media[i].journalists.push(p);
            }
        }
        let religious = rule.clergy_base + policy(w, d, c, "religion_state");
        for (r, k, inf, wealth) in [(Role::UnionLeader, rule.union_leader[0], rule.union_leader[1], rule.union_leader[2]), (Role::Cleric, rule.cleric[0] * religious, rule.cleric[1], rule.cleric[2]), (Role::Activist, rule.activist[0], rule.activist[1], rule.activist[2]), (Role::Scientist, rule.scientist[0], rule.scientist[1], rule.scientist[2]), (Role::Criminal, rule.criminal[0], rule.criminal[1], rule.criminal[2]), (Role::Diplomat, rule.diplomat[0], rule.diplomat[1], rule.diplomat[2]), (Role::Banker, rule.banker[0], rule.banker[1], rule.banker[2])] {
            top(w, &mut m, r, want(k).max(rule.profession_least), &mut |_, _| Spec { influence: inf, wealth, ..Default::default() });
        }
    } else {
        top(w, &mut m, Role::Owner, 1, &mut |_, _| Spec { influence: rule.small_owner[0], wealth: rule.small_owner[1], ..Default::default() });
        let outlet = E::Media(c, 0);
        if count(w, &have, Role::Journalist) == 0 {
            let v = w.country(c).media[0].views;
            let p = m.person(w, Role::Journalist, Spec { employer: Some(outlet), views: Some(v), influence: rule.small_journalist[0], wealth: rule.small_journalist[1], ..Default::default() });
            w.country_mut(c).media[0].journalists.push(p);
        }
    }
    for g in 0..w.gangs.len() {
        if w.gangs[g].home != c || w.gangs[g].boss.is_some_and(|b| w.person(b).active()) { continue; }
        let id = w.gangs[g].id;
        let heir = w.people.iter().filter(|p| p.active() && p.employer == Some(E::Gang(id))).max_by(|a, b| a.influence.total_cmp(&b.influence)).map(|p| p.id);
        let b = heir.unwrap_or_else(|| m.person(w, Role::Criminal, Spec { employer: Some(E::Gang(id)), influence: rule.boss[0], wealth: rule.boss[1], ..Default::default() }));
        w.gangs[g].boss = Some(b);
    }
    let new: Vec<PersonId> = (before..w.people.len()).map(|i| PersonId(i as u32)).collect();
    for i in 0..w.country(c).media.len() {
        if w.country(c).media[i].owner.is_some_and(|o| match o { E::Person(p) => w.person(p).active(), _ => true }) { continue; }
        let firm = w.country(c).firms.iter().find(|f| !f.bankrupt && d.industries[f.industry.i()].id == "media_ind" && !w.country(c).media.iter().any(|x| x.owner == Some(E::Firm(f.id)))).map(|f| E::Firm(f.id));
        let owners: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active() && p.roles[0] == Role::Owner).map(|p| p.id).collect();
        let v = w.country(c).media[i].views;
        let o = firm.or_else(|| owners.iter().min_by(|a, b| view_distance(&w.person(**a).views, &v).total_cmp(&view_distance(&w.person(**b).views, &v))).map(|p| E::Person(*p)))
            .unwrap_or_else(|| E::Person(m.person(w, Role::Owner, Spec { views: Some(v), influence: rule.media_owner[0], wealth: rule.media_owner[1], ..Default::default() })));
        w.country_mut(c).media[i].owner = Some(o);
        let owner = if let E::Firm(_) = o { rule.media_hold[0] } else { rule.media_hold[1] };
        m.tie(w, E::Media(c, i as u8), o, TieKind::Funds, owner, 0.0);
    }
    let pool: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active()).map(|p| p.id).collect();
    for p in new.iter().copied().chain((new.len() + before..w.people.len()).map(|i| PersonId(i as u32))).collect::<Vec<_>>() { connect(w, &mut m, p, &pool); }
    if start { party_money(w, &mut m); }
    new
}

fn staff_firm(w: &mut World, m: &mut Maker, f: FirmId, rank: usize) {
    let rule = &rules(m.d).make;
    let c = m.c;
    let firm = w.firm(f);
    let (hq, rev) = (firm.hq, firm.revenue_y.max(firm.shares * firm.share_price).max(m.unit * rule.firm_least));
    let weight = (rule.firm_weight[0] - rank as f64 * rule.firm_weight[1]).max(rule.firm_weight[2]);
    if !firm.ceo.is_some_and(|p| w.person(p).active()) {
        let p = m.person(w, Role::Ceo, Spec { employer: Some(E::Firm(f)), influence: weight, wealth: rule.ceo_wealth, region: Some(hq), ..Default::default() });
        w.person_mut(p).wealth += rev * rule.ceo_revenue;
        w.firm_mut(f).ceo = Some(p);
    }
    let firm = w.firm(f);
    let taken: f64 = firm.owners.iter().map(|o| o.1).sum();
    if !matches!(firm.ownership, Ownership::Private | Ownership::Listed) || firm.owners.iter().any(|o| matches!(o.0, E::Person(_))) || taken > rule.owned_most { return; }
    let share = if firm.ownership == Ownership::Private { m.rng.range(rule.stake_private[0], 1.0).min(1.0 - taken) } else { m.rng.range(rule.stake_listed[0], rule.stake_listed[1]) * (1.0 - taken) };
    let same: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active() && p.roles[0] == Role::Owner).map(|p| p.id).collect();
    let p = if !same.is_empty() && m.rng.chance(rule.same_owner) { same[m.rng.below(same.len())] } else { m.person(w, Role::Owner, Spec { employer: Some(E::Firm(f)), influence: weight * rule.owner_weight, wealth: rule.owner_wealth, region: Some(hq), ..Default::default() }) };
    w.person_mut(p).wealth += rev * share * rule.stake_worth;
    w.firm_mut(f).owners.push((E::Person(p), share));
}

fn politicians(w: &mut World, m: &mut Maker) {
    let rule = &rules(m.d).make;
    let c = m.c;
    let po = w.country(c).politics.clone();
    let mut set: Vec<(Office, PersonId)> = po.offices.clone();
    let mut leaders: Vec<Option<PersonId>> = po.parties.iter().map(|p| p.leader).collect();
    for (i, p) in po.parties.iter().enumerate() {
        if leaders[i].is_some() { continue; }
        let named = !p.leader_name.is_empty();
        leaders[i] = Some(m.person(w, Role::Politician, Spec { party: Some(i as u8), views: Some(p.views), name: Some(p.leader_name.clone()), female: named.then_some(p.leader_female), influence: rule.party_leader[0] + rule.party_leader[1] * p.vote.max(p.polls), wealth: rule.party_leader[2], ..Default::default() }));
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
        ruler = Some(m.person(w, role, Spec { party, views: gov_views, name: Some(r.name), female: known.then_some(r.female), born: (r.born > 0).then_some(r.born), influence: if one_man { 1.0 } else { rule.ruler_influence }, wealth: if royal { rule.ruler_wealth[0] } else { rule.ruler_wealth[1] }, ..Default::default() }));
        if let Some(h) = r.heir.filter(|h| h.person.is_none()) {
            let known = !h.name.is_empty();
            let p = m.person(w, role, Spec { views: gov_views, name: Some(h.name), female: known.then_some(h.female), born: (h.born > 0).then_some(h.born), influence: rule.heir_influence, wealth: if royal { rule.heir_wealth[0] } else { rule.heir_wealth[1] }, ..Default::default() });
            if let Some(x) = w.country_mut(c).politics.ruler.as_mut().and_then(|r| r.heir.as_mut()) { x.person = Some(p); }
        }
    }
    let mut president = po.presidency.as_ref().and_then(|p| p.person);
    if let (None, Some(p)) = (president, &po.presidency) {
        let leader = p.party.and_then(|i| leaders.get(i as usize).copied().flatten()).filter(|l| !p.name.is_empty() && w.person(*l).name() == p.name);
        let known = !p.name.is_empty();
        president = leader.or_else(|| Some(m.person(w, Role::Politician, Spec { party: p.party, views: p.party.and_then(|i| po.parties.get(i as usize)).map(|x| x.views), name: Some(p.name.clone()), female: known.then_some(p.female), influence: rule.president[0] + rule.president[1] * p.powers, wealth: rule.president[2], ..Default::default() })));
    }
    let head = named(&set, Office::HeadOfState).or(ruler).or(president);
    let minister = |w: &mut World, m: &mut Maker, party: Option<u8>, inf: f64| m.person(w, Role::Politician, Spec { party, views: party.and_then(|i| po.parties.get(i as usize)).map(|p| p.views).or(gov_views), influence: inf, wealth: rule.minister_wealth, ..Default::default() });
    let chief = named(&set, Office::HeadOfGovernment).or(match po.regime {
        Regime::Presidential => president,
        Regime::AbsoluteMonarchy | Regime::Theocracy | Regime::Junta | Regime::Autocracy | Regime::OneParty => ruler,
        _ => gov_party.and_then(|i| leaders[i as usize]),
    }).unwrap_or_else(|| minister(w, m, gov_party, rule.chief_new));
    let head = head.unwrap_or(chief);
    w.person_mut(chief).influence = w.person(chief).influence.max(rule.chief_least);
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
        let p = minister(w, m, party, rule.minister);
        put(&mut set, w, *o, p);
    }
    for (o, role, e, inf) in [(Office::IntelligenceChief, Role::Spy, Some(E::Agency(c, 0)), rule.chief_service[0]), (Office::ArmyChief, Role::Officer, Some(E::Agency(c, 6)), rule.chief_service[1])] {
        if named(&set, o).is_none() { let p = m.person(w, role, Spec { employer: e, influence: inf, wealth: rule.chief_service_wealth, ..Default::default() }); put(&mut set, w, o, p); }
    }
    if full {
        if named(&set, Office::CentralBankGovernor).is_none() { let p = m.person(w, Role::Banker, Spec { influence: rule.bank_governor[0], wealth: rule.bank_governor[1], ..Default::default() }); put(&mut set, w, Office::CentralBankGovernor, p); }
        if named(&set, Office::Speaker).is_none() { let p = minister(w, m, gov_party, rule.speaker); put(&mut set, w, Office::Speaker, p); }
    }
    if named(&set, Office::OppositionLeader).is_none() {
        let best = (0..po.parties.len()).filter(|i| !po.government.coalition.contains(&(*i as u8)) && Some(*i as u8) != gov_party).max_by_key(|i| po.parties[*i].seats).and_then(|i| leaders[i]);
        if let Some(p) = best.or_else(|| (!full).then(|| m.person(w, Role::Politician, Spec { influence: rule.opposition[0], wealth: rule.opposition[1], ..Default::default() }))) { put(&mut set, w, Office::OppositionLeader, p); }
    }
    let first = if po.regime == Regime::Presidential { head } else if one_man { ruler.unwrap_or(chief) } else { chief };
    let called = |x: PersonId| { let x = w.person(x); (x.name(), x.female, x.born) };
    let known: Vec<Option<(String, bool, i32)>> = leaders.iter().map(|l| l.map(called)).collect();
    let (top, throne, office) = (called(first), ruler.map(called), president.map(called));
    let line = w.country(c).politics.ruler.as_ref().and_then(|r| r.heir.as_ref()).and_then(|h| h.person).map(called);
    let q = &mut w.country_mut(c).politics;
    for (p, (l, x)) in q.parties.iter_mut().zip(leaders.into_iter().zip(known)) { p.leader = l; if let Some((name, female, _)) = x { (p.leader_name, p.leader_female) = (name, female); } }
    q.offices = set;
    (q.government.leader, q.government.leader_name) = (first, top.0);
    if let Some(r) = q.ruler.as_mut() {
        r.person = ruler;
        if let Some(x) = throne { (r.name, r.female, r.born) = x; }
        if let (Some(h), Some(x)) = (r.heir.as_mut(), line) { (h.name, h.female, h.born) = x; }
    }
    if let Some(p) = q.presidency.as_mut() { p.person = president; if let Some(x) = office { (p.name, p.female) = (x.0, x.1); } }
}

fn party_money(w: &mut World, m: &mut Maker) {
    let rule = &rules(m.d).make;
    let c = m.c;
    let firms = big_firms(w, c, rule.donor_firms);
    let n = w.country(c).politics.parties.len();
    if firms.is_empty() { return; }
    let open = policy(w, m.d, c, "lobbying_transparency");
    for i in 0..n {
        for _ in 0..1 + m.rng.below(rule.donors) {
            let f = firms[m.rng.below(firms.len())];
            let to = w.firm(f).owners.iter().find(|o| matches!(o.0, E::Person(_))).map_or(E::Firm(f), |o| if m.rng.chance(rule.donor_person) { o.0 } else { E::Firm(f) });
            let s = m.rng.range(rule.donor_tie[0], rule.donor_tie[1]);
            m.tie(w, E::Party(c, i as u8), to, TieKind::Funds, s, rule.donor_hidden[0] - rule.donor_hidden[1] * open);
        }
    }
}

fn pick_like(w: &World, m: &mut Maker, me: PersonId, pool: &[PersonId], f: impl Fn(&Person) -> f64) -> Option<PersonId> {
    let rule = &rules(m.d).make;
    let cand: Vec<PersonId> = (0..rule.meets).filter_map(|_| m.rng.pick(pool).copied()).filter(|p| *p != me).collect();
    let ws: Vec<f64> = cand.iter().map(|p| f(w.person(*p))).collect();
    m.rng.weighted(&ws).map(|i| cand[i])
}

pub fn connect(w: &mut World, m: &mut Maker, id: PersonId, pool: &[PersonId]) {
    let rule = &rules(m.d).make;
    use Role::*;
    let c = m.c;
    let me = E::Person(id);
    let p = w.person(id).clone();
    let role = p.roles[0];
    let corrupt = m.corrupt;
    let of = |w: &World, r: &[Role]| -> Vec<PersonId> { pool.iter().copied().filter(|x| *x != id && r.contains(&w.person(*x).roles[0])).collect() };
    if let Some(i) = p.party {
        m.tie(w, me, E::Party(c, i), TieKind::Member, rule.party_tie[0] + rule.party_tie[1] * p.traits.loyalty, 0.0);
        let boss = w.country(c).politics.parties.get(i as usize).and_then(|x| x.leader).filter(|l| *l != id);
        if let Some(l) = boss { if m.rng.chance(rule.patron[0] + rule.patron[1] * p.traits.ambition) { let s = m.rng.range(rule.patron_tie[0], rule.patron_tie[1]); m.tie(w, me, E::Person(l), TieKind::Patron, s, rule.patron_tie[2]); } }
    }
    match p.employer {
        Some(E::Firm(f)) if role == Owner => { let share = w.firm(f).owners.iter().find(|o| o.0 == me).map_or(rule.stake_unknown, |o| o.1); m.tie(w, me, E::Firm(f), TieKind::Owns, rule.stake_tie[0] + rule.stake_tie[1] * share, rule.owner_hidden[0]); m.tie(w, E::Firm(f), me, TieKind::Influences, rule.firm_owner_tie, 0.0); }
        Some(e) => { m.tie(w, me, e, TieKind::WorksFor, match role { Ceo => rule.work_tie[0], Editor => rule.work_tie[1], Journalist => rule.work_tie[2], _ => rule.work_tie[3] }, 0.0); if role == Ceo { m.tie(w, e, me, TieKind::Influences, rule.firm_ceo_tie, 0.0); } }
        None => {}
    }
    for f in w.country(c).firms.iter().filter(|f| f.owners.iter().any(|o| o.0 == me)).map(|f| (f.id, f.owners.iter().find(|o| o.0 == me).map_or(rule.stake_unknown, |o| o.1))).collect::<Vec<_>>() { m.tie(w, me, E::Firm(f.0), TieKind::Owns, rule.stake_tie[0] + rule.stake_tie[1] * f.1, rule.owner_hidden[1]); }
    let firms = big_firms(w, c, rule.known_firms);
    let any_firm = |m: &mut Maker| -> Option<FirmId> { let ws: Vec<f64> = (0..firms.len()).map(|i| 1.0 / (1.0 + i as f64 * rule.firm_rank)).collect(); m.rng.weighted(&ws).map(|i| firms[i]) };
    if matches!(role, Mp | Politician | Minister | Senator | Governor) {
        if m.rng.chance(rule.funded[0] + rule.funded[1] * p.traits.greed) { if let Some(f) = any_firm(m) { let s = m.rng.range(rule.funded_tie[0], rule.funded_tie[1]); let k = if m.rng.chance(rule.funded_gift) { TieKind::Funds } else { TieKind::WorksFor }; m.tie(w, me, E::Firm(f), k, s, rule.funded_hidden); } }
        if m.rng.chance(rule.owes * p.traits.greed) { if let Some(o) = pick_like(w, m, id, &of(w, &[Owner, Ceo, Banker]), |x| x.influence) { let s = m.rng.range(rule.owes_tie[0], rule.owes_tie[1]); m.tie(w, me, E::Person(o), TieKind::Owes, s, rule.owes_tie[2]); } }
        if m.rng.chance(rule.press_friend) { if let Some(j) = pick_like(w, m, id, &of(w, &[Journalist, Editor]), |x| rule.press_near - view_distance(&x.views, &p.views)) { let s = m.rng.range(rule.press_tie[0], rule.press_tie[1]); m.tie(w, me, E::Person(j), TieKind::Friend, s, rule.press_tie[3]); m.tie(w, E::Person(j), me, TieKind::Friend, s * rule.press_tie[2], rule.press_tie[3]); } }
        if m.rng.chance(rule.gang_paid * corrupt) { if let Some(g) = w.gangs.iter().filter(|g| g.home == c).map(|g| g.id).next() { let s = m.rng.range(rule.gang_tie[0], rule.gang_tie[1]); m.tie(w, me, E::Gang(g), TieKind::Funds, s, 1.0); } }
        let g = m.rng.below(10) as u8;
        m.tie(w, me, E::Group(c, g), TieKind::Member, rule.constituency, 0.0);
    }
    match role {
        UnionLeader => { let g = [GroupKind::Workers, GroupKind::PublicServants, GroupKind::ServiceWorkers, GroupKind::Farmers][m.rng.below(4)]; m.tie(w, me, E::Group(c, g.i() as u8), TieKind::Member, rule.group_union, 0.0); if let Some(f) = any_firm(m) { m.tie(w, me, E::Firm(f), TieKind::WorksFor, rule.union_firm, 0.0); } }
        Cleric => { let g = if m.rng.chance(rule.cleric_retired) { GroupKind::Retirees } else { GroupKind::Farmers }; m.tie(w, me, E::Group(c, g.i() as u8), TieKind::Member, rule.group_cleric, 0.0); }
        Activist => { let g = [GroupKind::Students, GroupKind::Professionals, GroupKind::Jobless, GroupKind::Farmers][m.rng.below(4)]; m.tie(w, me, E::Group(c, g.i() as u8), TieKind::Member, rule.group_activist, 0.0); }
        Scientist | Judge => m.tie(w, me, E::Group(c, GroupKind::Professionals.i() as u8), TieKind::Member, rule.group_learned, 0.0),
        Criminal => {
            let gangs: Vec<GangId> = w.gangs.iter().filter(|g| g.home == c || g.presence.iter().any(|x| x.0 == c && x.1 > rule.gang_present)).map(|g| g.id).collect();
            if let Some(g) = p.employer.and_then(|e| if let E::Gang(g) = e { Some(g) } else { None }).or_else(|| m.rng.pick(&gangs).copied()) { w.person_mut(id).employer = Some(E::Gang(g)); m.tie(w, me, E::Gang(g), TieKind::Member, rule.gang_member[0], rule.gang_member[1]); }
        }
        _ => {}
    }
    if matches!(role, Spy | Officer | Judge) && m.rng.chance(rule.turned * corrupt) {
        if let Some(b) = pick_like(w, m, id, &of(w, &[Criminal, Owner]), |x| x.influence) { let s = m.rng.range(rule.turned_tie[0], rule.turned_tie[1]); let k = if m.rng.chance(rule.turned_leverage) { TieKind::Leverage } else { TieKind::Owes }; m.tie(w, me, E::Person(b), k, s, 1.0); }
    }
    for _ in 0..1 + m.rng.below(rule.friends) {
        let friend = pick_like(w, m, id, pool, |x| (rule.friend_near - view_distance(&x.views, &p.views)).powi(rule.friend_power) * if x.region == p.region { rule.friend_region } else { 1.0 } * if x.roles[0] == role { rule.friend_role } else { 1.0 });
        if let Some(q) = friend { let s = m.rng.range(rule.friend_tie[0], rule.friend_tie[1]); m.tie(w, me, E::Person(q), TieKind::Friend, s, rule.friend_tie[2]); let back = s * m.rng.range(rule.friend_back[0], rule.friend_back[1]); m.tie(w, E::Person(q), me, TieKind::Friend, back, rule.friend_tie[2]); }
    }
    if m.rng.chance(rule.rival) {
        let rival = pick_like(w, m, id, pool, |x| if x.roles[0] == role { rule.rival_role[0] + x.traits.ambition } else { rule.rival_role[1] } + view_distance(&x.views, &p.views));
        if let Some(q) = rival { let s = -m.rng.range(rule.rival_tie[0], rule.rival_tie[1]); m.tie(w, me, E::Person(q), TieKind::Rival, s, rule.rival_tie[2]); if m.rng.chance(rule.rival_back) { m.tie(w, E::Person(q), me, TieKind::Rival, s, rule.rival_tie[2]); } }
    }
    if m.rng.chance(rule.in_law) {
        let kin = pick_like(w, m, id, pool, |x| if x.roles[0] != role && (x.born - p.born).abs() < rule.in_law_years && x.family.iter().all(|r| r.person.is_none()) { rule.in_law_pull + x.influence } else { 0.0 });
        if let Some(q) = kin {
            let s = m.rng.range(rule.in_law_close[0], rule.in_law_close[1]);
            let (x, y) = (w.person(q).clone(), &p);
            let rel = |f: bool| if f { "sister_in_law" } else { "brother_in_law" };
            w.person_mut(id).family.push(Relative { name: x.name(), relation: rel(x.female).into(), adult: true, closeness: s, alive: true, person: Some(q) });
            w.person_mut(q).family.push(Relative { name: y.name(), relation: rel(y.female).into(), adult: true, closeness: s, alive: true, person: Some(id) });
            m.tie(w, me, E::Person(q), TieKind::Family, s, rule.in_law_hidden);
            m.tie(w, E::Person(q), me, TieKind::Family, s, rule.in_law_hidden);
        }
    }
    let circle: Vec<E> = w.ties.of(me).filter(|t| matches!(t.to, E::Person(_))).map(|t| t.to).collect();
    for i in 0..w.person(id).secrets.len() {
        let knows = m.rng.pick(&circle).copied().filter(|_| m.rng.chance(rule.secret_friend));
        let s = &mut w.person_mut(id).secrets[i];
        s.known_by.extend(knows);
        if let (Some(E::Person(k)), true) = (knows, s.severity > rule.hold_from) { let sv = s.severity; if m.rng.chance(rule.hold) { m.tie(w, me, E::Person(k), TieKind::Leverage, sv * rule.hold_part, 1.0); } }
    }
}

pub fn service_target(w: &World, d: &GameData, c: CountryId) -> [f64; 3] {
    let rule = &rules(d).make;
    let co = w.country(c);
    let def = &d.countries[c.i()];
    let eff = co.able();
    let size = clamp01((co.econ.m.gdp.max(1.0).log10() - rule.service_size[0]) / rule.service_size[1]);
    let money = (policy(w, d, c, "spend_intelligence") / rule.service_money).clamp(0.0, rule.service_money_most).sqrt();
    let nuke = if def.nuclear { rule.service_nuclear } else { 0.0 };
    let tech = def.shadow.get("cyber_offense").copied().unwrap_or(rule.service_tech_none);
    [clamp01((rule.foreign_level[0] + rule.foreign_level[1] * eff + rule.foreign_level[2] * size) * (rule.foreign_level[3] + rule.foreign_level[4] * money) + nuke), clamp01((rule.counter_level[0] + rule.counter_level[1] * eff + rule.counter_level[2] * size) * (rule.counter_level[3] + rule.counter_level[4] * money) + rule.counter_level[5] * policy(w, d, c, "surveillance")), clamp01(rule.cyber_level[0] + rule.cyber_level[1] * tech + rule.cyber_level[2] * co.society.education + rule.cyber_level[3] * size + rule.cyber_level[4] * policy(w, d, c, "cyber_defense"))]
}
pub fn closeness(w: &World, a: CountryId, b: CountryId, rs: &'static Rules) -> f64 {
    let rule = &rs.make;
    let (x, y) = (w.country(a), w.country(b));
    let allies = x.blocs.iter().any(|k| matches!(k.as_str(), "EU" | "NATO" | "CSTO" | "GCC" | "EAEU") && y.in_bloc(k));
    let seat = |c: &Country| c.regions.iter().find(|r| r.id == c.capital).or(c.regions.first()).map(|r| (r.lat, r.lon));
    let near = match (seat(x), seat(y)) { (Some(p), Some(q)) => { let d = (p.0 - q.0).hypot((p.1 - q.1) * p.0.to_radians().cos()); (1.0 - d / rule.near_degrees).max(0.0) } _ => 0.0 };
    clamp01(rule.near_level[0] + rule.near_level[1] * near + if allies { rule.near_level[2] } else { 0.0 } + rule.near_level[3] * clamp01((y.econ.m.gdp.max(1.0).log10() - rule.near_size[0]) / rule.near_size[1]))
}
pub fn init_services(w: &mut World, d: &GameData) {
    let rs = rules(d);
    let rule = &rs.make;
    for c in w.country_ids() {
        let t = service_target(w, d, c);
        let crews = crate::crew::gain(w, d, c);
        let intel: Vec<f32> = w.slots().map(|b| if b == c { 1.0 } else { (t[0] * closeness(w, c, b, rs)) as f32 }).collect();
        let s = &mut w.country_mut(c).services;
        (s.foreign, s.counter, s.cyber, s.loyalty) = (t[0], t[1], t[2], rule.service_loyalty);
        s.intel = intel;
        s.points_gain = rule.points[0] + rule.points[1] * (t[0] + t[1]) / 2.0 + crews;
        s.points = s.points_gain * rule.points_start;
    }
}
pub fn init_agents(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let rule = &rs.make;
    let people = by_country(w);
    for x in w.country_ids() {
        let f = w.country(x).services.foreign;
        if f < rule.agents_from { continue; }
        let mut rng = ctx.rng("people.agents", x.0 as u64);
        let ws: Vec<f64> = w.slots().map(|b| if b == x || !w.country(b).full() { 0.0 } else { let share = w.country(x).blocs.iter().any(|k| (k == "EU" || k == "NATO" || k == "CSTO") && w.country(b).in_bloc(k)); w.country(b).econ.m.gdp.max(1.0).log10().powi(rule.agents_power) * closeness(w, x, b, rs) * if share { rule.agents_ally } else { 1.0 } }).collect();
        for _ in 0..(f * rule.agents) as usize {
            let Some(b) = rng.weighted(&ws) else { break };
            let cand: Vec<PersonId> = (0..rule.agents_met).filter_map(|_| rng.pick(&people[b]).copied()).filter(|p| !crate::intel::leads(w, *p)).collect();
            let fit: Vec<f64> = cand.iter().map(|p| { let t = &w.person(*p).traits; (rule.agent_fit[0] - t.loyalty) * (rule.agent_fit[1] + t.greed) * (rule.agent_fit[2] - t.integrity) }).collect();
            if let Some(i) = rng.weighted(&fit) { let s = rng.range(rule.agent_tie[0], rule.agent_tie[1]); tie_between(w, E::Person(cand[i]), E::Country(x), TieKind::Agent, s, true, vec![x]); }
        }
    }
}
pub fn init_watch(w: &mut World, ctx: &Ctx) {
    let rs = rules(ctx.data);
    let months = crate::ops::kind("gather", rs).map_or(1, |k| k.months.max(1));
    for c in w.country_ids() {
        let free = 1.0 - crate::oversight::courts(w, ctx.data, c);
        let q = &w.country(c).politics;
        let boss = q.leader();
        let why = |p: &Person| if p.id == boss { 0.0 } else if p.roles.iter().any(|r| matches!(r, Role::Officer | Role::Spy | Role::Diplomat)) { 1.0 } else if p.party.is_some_and(|i| !q.governing(i)) || p.roles.iter().any(|r| matches!(r, Role::Activist | Role::Journalist | Role::Editor)) { free } else { 0.0 };
        let mut v: Vec<(f64, PersonId)> = w.people.iter().filter(|p| p.country == c && p.active()).map(|p| (why(p) * p.influence, p.id)).filter(|x| x.0 > 0.0).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let able = crate::crew::share(w, ctx.data, c) * rs.make.watch_years * 12.0 / f64::from(months);
        let looks = v.iter().map(|x| x.0).sum::<f64>().min(able).round() as usize;
        let mut rng = ctx.rng("people.watched_before", u64::from(c.0));
        let counter = w.country(c).services.counter;
        for (_, p) in v.into_iter().take(looks) {
            if !rng.chance(counter) { continue; }
            if let Some(i) = crate::intel::pick(w, c, p, &mut rng, rs) { w.person_mut(p).secrets[i].known_by.push(E::Country(c)); }
            if let Some(i) = crate::intel::strongest(w, c, p) { w.ties.list[i].known_to.push(c); }
        }
    }
}
pub fn init_dossiers(w: &mut World, rs: &'static Rules) {
    let rule = &rs.make;
    for c in w.country_ids() {
        let known: Vec<PersonId> = w.country(c).politics.offices.iter().map(|o| o.1).collect();
        for p in known { w.country_mut(c).services.dossiers.insert(p, rule.dossier as f32); }
    }
}
