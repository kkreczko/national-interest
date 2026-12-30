use crate::P;
use ni_core::prelude::*;

pub fn session(now: Date, lat: f64, r: &SchoolRules) -> f64 { if r.holidays[usize::from(lat < 0.0)].contains(&(now.month() as i32)) { 0.0 } else { 1.0 } }
fn children(x: &Region, r: &SchoolRules) -> f64 { x.pop.aged(r.mixing_ages[0], r.mixing_ages[1]) / x.pop.total().max(1e-9) }
pub(crate) fn damp(c: &Country, x: &Region, r: &SchoolRules, now: Date) -> f64 {
    let shut = c.society.response.schools_in(x.id);
    if shut <= 0.0 { return 1.0; }
    1.0 - (r.contact * children(x, r) / r.usual_share).min(r.contact_most) * shut * session(now, x.lat, r)
}
pub(crate) fn lockdown_only(r: &SchoolRules) -> f64 { 1.0 - r.lockdown_left / (1.0 - r.contact) }

pub(crate) fn init(c: &mut Country, d: &GameData, now: Date) {
    let book = closures(d);
    let r = school_rules(d);
    let [first, _, last] = r.classes;
    let f = &mut c.society.folk;
    if !f.ready() || f.missed.len() == COHORTS { return; }
    f.missed = vec![0.0; COHORTS];
    if let Some(list) = book.years.get(&c.iso3) {
        let online = c.regions.iter().map(|x| x.econ.digital * x.pop.total()).sum::<f64>() / c.regions.iter().map(|x| x.pop.total()).sum::<f64>().max(1e-9);
        for (year, shut) in list.iter().filter(|y| *y.0 < now.year()) {
            let ago = (now.year() - year) as usize;
            for k in first..=last {
                if k + ago >= COHORTS { continue; }
                let lost = shut * r.recorded * f.enrolled(k, r) * (1.0 - r.remote * online.clamp(0.0, 1.0));
                f.missed[k + ago] += lost * (1.0 - r.caught_up).powi((last - k).min(ago) as i32);
            }
        }
    }
    let start = f.adults_missed(r);
    f.start.insert("missed".into(), start);
}

pub(crate) fn month(c: &mut Country, d: &GameData, p: &P, now: Date, alarm: bool) -> Vec<Event> {
    let r = school_rules(d);
    let [first, _, last] = r.classes;
    init(c, d, now);
    let mut out = vec![];
    if !alarm { let q = &mut c.society.response; q.schools = 0.0; q.shut.clear(); q.alone.clear(); }
    if alarm && c.full() && c.regions.len() > 1 && p.get(c, "decentralization") >= r.own_way && c.society.hospitals.ready {
        let me = EntityRef::Country(c.id);
        for i in 0..c.regions.len() {
            let x = &c.regions[i];
            let (id, load, cut) = (x.id, x.ward.load, x.ward.share[1] < 1.0);
            let q = &mut c.society.response;
            let own = q.alone.contains(&id);
            let ill = q.load > r.own_ill;
            if !own && ill && cut && load > r.own_load[0] && q.schools_in(id) < r.own_open && !q.shut.contains_key(&id) {
                q.shut.insert(id, 1.0);
                q.alone.insert(id);
                out.push(Event::new("plague.schools_region", r.order.loud_region).country(c.id).entity(EntityRef::Region(id)).args(args! {"country" => me, "region" => EntityRef::Region(id)}));
            } else if own && (load < r.own_load[1] || !ill) {
                q.shut.remove(&id);
                q.alone.remove(&id);
            }
        }
    }
    let people = c.population().max(1e-9);
    let q = &c.society.response;
    let (mut shut, mut lost, mut kids, mut grown) = (0.0, 0.0, 0.0, 0.0);
    for x in &c.regions {
        let level = q.schools_in(x.id) * session(now, x.lat, r);
        let n = x.pop.total();
        shut += level * n / people;
        lost += level * (1.0 - r.remote * x.econ.digital.clamp(0.0, 1.0)) * n / people;
        kids += level * x.pop.aged(r.home_ages[0], r.home_ages[1]);
        grown += x.pop.aged(r.adult_ages[0], r.adult_ages[1]);
    }
    let q = &mut c.society.response;
    q.shut_share = shut;
    q.home = r.carers * r.stay * (kids / grown.max(1e-9) / r.carers_ratio).min(r.home_most);
    if shut > 0.0 {
        q.fatigue = (q.fatigue + r.tired * shut).min(1.0);
        let f = &mut c.society.folk;
        if f.missed.len() == COHORTS { for k in first..=last { let e = f.enrolled(k, r); f.missed[k] += lost * e / r.term; } }
    }
    if now.month() == 12 { let f = &mut c.society.folk; if f.missed.len() == COHORTS { for x in &mut f.missed[first..=last] { *x *= 1.0 - r.caught_up; } } }
    out
}
pub(crate) fn mood(c: &Country, r: &SchoolRules) -> f64 { let q = &c.society.response; -q.shut_share * (r.mood[0] + r.mood[1] * c.society.folk.pupils_missed(r).min(1.0)) }
pub(crate) fn kept_from_work(c: &Country, d: &GameData) -> f64 { let r = school_rules(d); (c.society.response.home * r.carers_health / r.carers).min(r.away_most) }
