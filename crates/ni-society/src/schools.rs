use crate::P;
use ni_core::prelude::*;

pub fn session(now: Date, lat: f64) -> f64 { let m = now.month(); if lat >= 0.0 && (m == 7 || m == 8) || lat < 0.0 && (m == 12 || m == 1) { 0.0 } else { 1.0 } }
fn children(r: &Region) -> f64 { r.pop.aged(5, 20) / r.pop.total().max(1e-9) }
pub(crate) fn damp(c: &Country, x: &Region, r: &SchoolRules, now: Date) -> f64 {
    let shut = c.society.response.schools_in(x.id);
    if shut <= 0.0 { return 1.0; }
    1.0 - (r.contact * children(x) / r.usual_share).min(0.6) * shut * session(now, x.lat)
}
pub(crate) fn lockdown_only(r: &SchoolRules) -> f64 { 1.0 - 0.3 / (1.0 - r.contact) }

pub(crate) fn init(c: &mut Country, d: &GameData, now: Date) {
    let book = closures(d);
    let f = &mut c.society.folk;
    if !f.ready() || f.missed.len() == COHORTS { return; }
    f.missed = vec![0.0; COHORTS];
    if let Some(list) = book.years.get(&c.iso3) {
        let r = school_rules(d);
        let online = c.regions.iter().map(|x| x.econ.digital * x.pop.total()).sum::<f64>() / c.regions.iter().map(|x| x.pop.total()).sum::<f64>().max(1e-9);
        for (year, shut) in list.iter().filter(|y| *y.0 < now.year()) {
            let ago = (now.year() - year) as usize;
            for k in FIRST_CLASS..=LAST_CLASS {
                if k + ago >= COHORTS { continue; }
                let lost = shut * r.recorded * f.enrolled(k) * (1.0 - r.remote * online.clamp(0.0, 1.0));
                f.missed[k + ago] += lost * (1.0 - r.caught_up).powi((LAST_CLASS.saturating_sub(k)).min(ago) as i32);
            }
        }
    }
    let start = f.adults_missed();
    f.start.insert("missed".into(), start);
}

pub(crate) fn month(c: &mut Country, d: &GameData, p: &P, now: Date, alarm: bool) -> Vec<Event> {
    let r = school_rules(d);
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
            let ill = q.load > 0.3;
            if !own && ill && cut && load > r.own_load[0] && q.schools_in(id) < 0.5 && !q.shut.contains_key(&id) {
                q.shut.insert(id, 1.0);
                q.alone.insert(id);
                out.push(Event::new("plague.schools_region", 34.0).country(c.id).entity(EntityRef::Region(id)).args(args! {"country" => me, "region" => EntityRef::Region(id)}));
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
        let level = q.schools_in(x.id) * session(now, x.lat);
        let n = x.pop.total();
        shut += level * n / people;
        lost += level * (1.0 - r.remote * x.econ.digital.clamp(0.0, 1.0)) * n / people;
        kids += level * x.pop.aged(5, 15);
        grown += x.pop.aged(20, 65);
    }
    let q = &mut c.society.response;
    q.shut_share = shut;
    q.home = r.carers * r.stay * (kids / grown.max(1e-9) / r.carers_ratio).min(2.5);
    if shut > 0.0 {
        q.fatigue = (q.fatigue + r.tired * shut).min(1.0);
        let f = &mut c.society.folk;
        if f.missed.len() == COHORTS { for k in FIRST_CLASS..=LAST_CLASS { let e = f.enrolled(k); f.missed[k] += lost * e / r.term; } }
    }
    if now.month() == 12 { let f = &mut c.society.folk; if f.missed.len() == COHORTS { for x in &mut f.missed[FIRST_CLASS..=LAST_CLASS] { *x *= 1.0 - r.caught_up; } } }
    out
}
pub(crate) fn mood(c: &Country, r: &SchoolRules) -> f64 { let q = &c.society.response; -q.shut_share * (r.mood[0] + r.mood[1] * c.society.folk.pupils_missed().min(1.0)) }
pub(crate) fn kept_from_work(c: &Country, d: &GameData) -> f64 { let r = school_rules(d); (c.society.response.home * r.carers_health / r.carers).min(0.5) }
