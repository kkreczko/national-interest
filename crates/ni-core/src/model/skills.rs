use super::{Date, Office, Person, Role, World};
use crate::system::Viewer;
use crate::ids::*;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Skill { Economy, Law, Diplomacy, Command, Intelligence, Speech, Organisation, Expertise }
use Skill::*;

impl Skill {
    pub const ALL: [Skill; 8] = [Economy, Law, Diplomacy, Command, Intelligence, Speech, Organisation, Expertise];
    pub fn id(self) -> &'static str {
        match self { Economy => "economy", Law => "law", Diplomacy => "diplomacy", Command => "command", Intelligence => "intelligence", Speech => "speech", Organisation => "organisation", Expertise => "expertise" }
    }
    pub fn parse(s: &str) -> Option<Skill> { Self::ALL.into_iter().find(|k| k.id() == s) }
    pub fn trade(r: Role) -> Skill {
        match r {
            Role::Officer => Command,
            Role::Spy | Role::Criminal => Intelligence,
            Role::Judge => Law,
            Role::Banker | Role::Ceo | Role::Owner => Economy,
            Role::Diplomat | Role::Royal => Diplomacy,
            Role::Scientist => Expertise,
            Role::Journalist | Role::Editor | Role::Activist | Role::Cleric => Speech,
            _ => Organisation,
        }
    }
    pub fn of(o: Office) -> (Skill, Skill) {
        match o {
            Office::HeadOfGovernment => (Organisation, Speech),
            Office::HeadOfState => (Speech, Diplomacy),
            Office::Finance | Office::CentralBankGovernor => (Economy, Expertise),
            Office::Economy | Office::Energy => (Economy, Organisation),
            Office::Foreign => (Diplomacy, Speech),
            Office::Defense => (Organisation, Command),
            Office::ArmyChief => (Command, Organisation),
            Office::Interior => (Organisation, Intelligence),
            Office::Justice => (Law, Organisation),
            Office::Health | Office::Education => (Expertise, Organisation),
            Office::IntelligenceChief => (Intelligence, Organisation),
            Office::Speaker => (Law, Speech),
            _ => (Speech, Organisation),
        }
    }
}

pub const SCHOOLS: [&str; 8] = ["economics", "law", "politics", "military", "engineering", "medicine", "humanities", "practice"];
pub const SUBJECTS: [&str; 8] = ["finance", "industry", "energy", "health", "education", "defence", "justice", "environment"];
const GROWTH: f64 = 0.03;
const POST: f64 = 0.12;
const SETTLE: f64 = 24.0;
const DOUBT: f64 = 0.17;
const USUAL: f64 = 0.52;
const SPREAD: f64 = 0.18;

fn trust(miss: f64) -> f64 { SPREAD.powi(2) / (SPREAD.powi(2) + miss.powi(2)) }

const FADE: f64 = 0.983;
const REVERT: f64 = 0.12;
const RIPE: f64 = 0.07;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Skills {
    pub marks: [f32; 8],
    pub school: u8,
    pub subject: u8,
    #[serde(default)] pub posts: Vec<(Office, f32)>,
}

fn craft(r: Role) -> [f64; 8] {
    use Role::*;
    match r {
        Politician | Mp | Senator | Governor => [0.42, 0.45, 0.42, 0.2, 0.25, 0.55, 0.55, 0.42],
        Minister => [0.5, 0.52, 0.48, 0.24, 0.3, 0.55, 0.6, 0.52],
        Officer => [0.3, 0.32, 0.35, 0.62, 0.45, 0.35, 0.55, 0.5],
        Spy => [0.32, 0.38, 0.5, 0.42, 0.66, 0.32, 0.48, 0.42],
        Ceo => [0.62, 0.4, 0.45, 0.12, 0.3, 0.48, 0.64, 0.55],
        Banker => [0.68, 0.45, 0.45, 0.1, 0.25, 0.42, 0.52, 0.62],
        Owner => [0.6, 0.38, 0.45, 0.12, 0.32, 0.45, 0.6, 0.45],
        Journalist => [0.38, 0.4, 0.42, 0.14, 0.45, 0.6, 0.38, 0.5],
        Editor => [0.42, 0.42, 0.45, 0.14, 0.42, 0.6, 0.58, 0.48],
        UnionLeader => [0.42, 0.45, 0.48, 0.14, 0.22, 0.58, 0.6, 0.42],
        Cleric => [0.28, 0.42, 0.5, 0.1, 0.25, 0.6, 0.5, 0.45],
        Judge => [0.4, 0.7, 0.42, 0.12, 0.3, 0.42, 0.45, 0.52],
        Activist => [0.32, 0.42, 0.38, 0.12, 0.22, 0.58, 0.48, 0.42],
        Scientist => [0.42, 0.32, 0.38, 0.12, 0.25, 0.42, 0.42, 0.74],
        Criminal => [0.45, 0.35, 0.42, 0.3, 0.5, 0.35, 0.55, 0.3],
        Diplomat => [0.42, 0.5, 0.66, 0.2, 0.42, 0.52, 0.45, 0.5],
        Royal => [0.38, 0.38, 0.52, 0.35, 0.28, 0.48, 0.4, 0.35],
    }
}
fn general(r: Role) -> f64 {
    use Role::*;
    match r { Politician | Mp | Senator | Governor | Cleric | UnionLeader | Royal => 0.5, Activist => 0.45, Criminal => 0.55, Minister | Officer | Owner | Journalist => 0.6, Editor | Diplomat => 0.62, Spy | Ceo | Banker | Judge => 0.65, Scientist => 0.72 }
}
fn schooled(school: &str) -> [f64; 8] {
    match school {
        "economics" => [0.16, 0.02, 0.02, 0.0, 0.0, 0.0, 0.02, 0.04],
        "law" => [0.0, 0.17, 0.05, 0.0, 0.03, 0.05, 0.0, 0.02],
        "politics" => [0.03, 0.05, 0.1, 0.0, 0.03, 0.05, 0.05, 0.0],
        "military" => [-0.03, 0.0, 0.0, 0.12, 0.06, -0.03, 0.06, 0.04],
        "engineering" => [0.05, -0.03, -0.03, 0.03, 0.02, -0.04, 0.05, 0.14],
        "medicine" => [-0.03, 0.0, 0.0, 0.0, 0.0, 0.0, 0.02, 0.18],
        "humanities" => [-0.05, 0.0, 0.06, 0.0, 0.0, 0.09, 0.0, 0.05],
        _ => [0.0, -0.05, -0.05, 0.0, 0.0, 0.04, 0.08, -0.06],
    }
}
fn likely(r: Role) -> [f64; 8] {
    use Role::*;
    match r {
        Politician | Mp | Minister | Senator | Governor => [0.2, 0.25, 0.2, 0.02, 0.1, 0.05, 0.12, 0.06],
        Officer => [0.0, 0.01, 0.02, 0.9, 0.06, 0.01, 0.0, 0.0],
        Spy => [0.05, 0.15, 0.2, 0.4, 0.1, 0.0, 0.1, 0.0],
        Ceo | Owner => [0.4, 0.12, 0.02, 0.01, 0.28, 0.02, 0.05, 0.1],
        Banker => [0.8, 0.12, 0.03, 0.0, 0.05, 0.0, 0.0, 0.0],
        Judge => [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Diplomat => [0.15, 0.25, 0.4, 0.02, 0.02, 0.0, 0.16, 0.0],
        Scientist => [0.12, 0.02, 0.05, 0.0, 0.45, 0.22, 0.14, 0.0],
        Journalist | Editor | Cleric | Activist => [0.08, 0.1, 0.2, 0.0, 0.05, 0.02, 0.45, 0.1],
        UnionLeader | Criminal => [0.05, 0.05, 0.08, 0.02, 0.15, 0.02, 0.08, 0.55],
        Royal => [0.1, 0.12, 0.25, 0.25, 0.03, 0.0, 0.25, 0.0],
    }
}
fn subject(school: &str, r: Role, rng: &mut Rng) -> u8 {
    let w: [f64; 8] = match school {
        "economics" => [0.6, 0.25, 0.08, 0.0, 0.05, 0.0, 0.0, 0.02],
        "law" => [0.1, 0.05, 0.02, 0.0, 0.05, 0.03, 0.72, 0.03],
        "military" => [0.0, 0.02, 0.0, 0.0, 0.02, 0.96, 0.0, 0.0],
        "engineering" => [0.0, 0.42, 0.33, 0.0, 0.05, 0.08, 0.0, 0.12],
        "medicine" => [0.0, 0.0, 0.0, 0.97, 0.03, 0.0, 0.0, 0.0],
        "politics" => [0.15, 0.1, 0.08, 0.1, 0.17, 0.2, 0.1, 0.1],
        "humanities" => [0.03, 0.05, 0.02, 0.08, 0.67, 0.05, 0.05, 0.05],
        _ => [0.05, 0.4, 0.15, 0.1, 0.05, 0.05, 0.05, 0.15],
    };
    let k = rng.weighted(&w).unwrap_or(1) as u8;
    if r == Role::Banker { 0 } else { k }
}
pub fn matter(o: Office) -> &'static str {
    match o {
        Office::Finance | Office::CentralBankGovernor => "finance",
        Office::Economy => "industry",
        Office::Energy => "energy",
        Office::Health => "health",
        Office::Education => "education",
        Office::Defense | Office::ArmyChief => "defence",
        Office::Interior | Office::Justice | Office::Speaker => "justice",
        _ => "",
    }
}

impl Skills {
    pub fn school(&self) -> &'static str { SCHOOLS[self.school as usize % 8] }
    pub fn subject(&self) -> &'static str { SUBJECTS[self.subject as usize % 8] }
    fn made(seed: u64, role: Role, age: i32, talent: f64, taught: Option<(u8, u8)>) -> Skills {
        let mut rng = Rng::derive(seed, 0, "person.skills", 0);
        let mut school = rng.weighted(&likely(role)).unwrap_or(2) as u8;
        let mut field = subject(SCHOOLS[school as usize], role, &mut rng);
        if let Some(t) = taught { (school, field) = t; }
        let (base, learnt) = (craft(role), schooled(SCHOOLS[school as usize % 8]));
        let years = RIPE + ((age - 45) as f64 / 100.0).clamp(-0.15, 0.0);
        let gift = 0.75 * (talent - general(role));
        Skills { marks: std::array::from_fn(|i| (base[i] + learnt[i] + gift + years + rng.normal() * 0.09).clamp(0.03, 0.98) as f32), school, subject: field, posts: vec![] }
    }
}

impl Person {
    fn nature(&self, age: i32) -> Skills {
        let seed = self.face as u64 ^ (self.id.0 as u64) << 32 ^ (self.born as u64) << 17;
        Skills::made(seed, self.roles.first().copied().unwrap_or(Role::Politician), age, self.traits.competence, self.skills.as_ref().map(|s| (s.school, s.subject)))
    }
    pub fn settle_skills(&mut self, now: Date) {
        if self.skills.is_some() { return; }
        let mut s = self.nature(self.age(now));
        if let Some(o) = self.office { s.posts.push((o, 6.0 + (self.face % 31) as f32)); }
        self.skills = Some(Box::new(s));
    }
    pub fn skill(&self, s: Skill) -> f64 { self.skills.as_ref().map_or_else(|| self.nature(50).marks[s as usize], |k| k.marks[s as usize]) as f64 }
    pub fn set_skill(&mut self, s: Skill, v: f64) {
        if self.skills.is_none() { self.skills = Some(Box::new(self.nature(50))); }
        if let Some(k) = &mut self.skills { k.marks[s as usize] = v.clamp(0.02, 0.99) as f32; }
    }
    pub fn set_skills(&mut self, v: f64) { for s in Skill::ALL { self.set_skill(s, v); } }
    pub fn dim(&mut self, by: f64) { for s in Skill::ALL { let x = self.skill(s); self.set_skill(s, x + (if by > 0.0 { 0.03 } else { 0.99 } - x) * by.abs().min(1.0)); } }
    pub fn knows(&self, subject: &str) -> f64 {
        let k = self.skill(Expertise);
        if subject.is_empty() || self.skills.as_ref().is_none_or(|s| s.subject() == subject) { k } else { 0.3 + 0.35 * k }
    }
    pub fn months_in_post(&self, o: Office) -> f64 { self.skills.as_ref().and_then(|s| s.posts.iter().find(|p| p.0 == o)).map_or(0.0, |p| p.1 as f64) }
    pub fn mark(&self, s: Skill, o: Office) -> f64 { if s == Expertise { self.knows(matter(o)) } else { self.skill(s) } }
    pub fn fitness(&self, o: Office) -> f64 { let (a, b) = Skill::of(o); 0.7 * self.mark(a, o) + 0.3 * self.mark(b, o) }
    pub fn calling(&self) -> f64 { self.office.map_or_else(|| self.skill(Skill::trade(self.roles.first().copied().unwrap_or(Role::Politician))), |o| self.ability(o)) }
    pub fn practice(&self, o: Office) -> f64 { POST * (1.0 - (-self.months_in_post(o) / SETTLE).exp()) - POST / 3.0 }
    pub fn ability(&self, o: Office) -> f64 { (self.fitness(o) + self.practice(o)).clamp(0.02, 1.0) }
    pub fn misjudges(&self, skill: f64, topic: u64) -> f64 { Rng::derive(self.face as u64, self.id.0 as u64, "person.error", topic).normal().clamp(-2.0, 2.0) * (1.0 - skill).clamp(0.0, 1.0) }
    pub fn learn(&mut self, now: Date) {
        self.settle_skills(now);
        let office = self.office;
        let fresh = ((now.0 + self.id.0 as i32) % 12 == 0).then(|| self.nature(self.age(now)));
        let Some(k) = &mut self.skills else { return };
        for p in &mut k.posts { p.1 = if Some(p.0) == office { (p.1 + 1.0).min(240.0) } else { p.1 * FADE as f32 }; }
        k.posts.retain(|p| p.1 >= 1.0 || Some(p.0) == office);
        let used = office.map(Skill::of);
        if let Some(o) = office {
            if !k.posts.iter().any(|p| p.0 == o) { k.posts.push((o, 1.0)); }
            let (a, b) = Skill::of(o);
            for (s, share) in [(a, 1.0), (b, 0.5)] { let x = &mut k.marks[s as usize]; *x += (GROWTH / 12.0 * share) as f32 * (1.0 - *x); }
        }
        if let Some(t) = fresh { for s in Skill::ALL { if used.is_none_or(|u| u.0 != s && u.1 != s) { let x = &mut k.marks[s as usize]; *x += (t.marks[s as usize] - *x) * REVERT as f32; } } }
    }
}

impl World {
    pub fn doubt(&self, v: Viewer, p: PersonId) -> f64 {
        if v.omniscient { return 0.0; }
        let x = self.person(p);
        let file = v.country.and_then(|c| self.country(c).services.dossiers.get(&p).copied()).unwrap_or(0.0) as f64;
        let tried = x.office.map_or(0.0, |o| 1.0 - (-x.months_in_post(o) / 18.0).exp());
        let seen = if v.country == Some(x.country) { tried } else { 0.6 * tried };
        (1.0 - seen) * (1.0 - file).max(0.0) * (1.0 - 0.4 * x.influence)
    }
    fn hunch(&self, k: f64, p: PersonId, salt: u64, truth: f64) -> f64 {
        if k <= 0.0 { return truth; }
        truth + DOUBT * k * Rng::derive(self.person(p).face as u64, p.0 as u64, "person.shown", salt).normal().clamp(-2.0, 2.0)
    }
    fn shaded(&self, v: Viewer, p: PersonId, salt: u64, truth: f64) -> f64 {
        let k = self.doubt(v, p);
        if k <= 0.0 { return truth; }
        (USUAL + (self.hunch(k, p, salt, truth) - USUAL) * trust(DOUBT * k)).clamp(0.02, 0.99)
    }
    pub fn shown_skill(&self, v: Viewer, p: PersonId, s: Skill) -> f64 { self.shaded(v, p, s as u64, self.person(p).skill(s)) }
    pub fn shown_ability(&self, v: Viewer, p: PersonId, o: Office) -> f64 { self.shaded(v, p, Skill::of(o).0 as u64, self.person(p).ability(o)) }
    pub fn first_impression(&self, v: Viewer, p: PersonId, o: Office) -> f64 { self.hunch(self.doubt(v, p), p, Skill::of(o).0 as u64, self.person(p).ability(o)).clamp(0.02, 0.99) }
    pub fn error_of(&self, v: Viewer, p: PersonId) -> f64 { let miss = DOUBT * self.doubt(v, p); miss * trust(miss).sqrt() }
}
