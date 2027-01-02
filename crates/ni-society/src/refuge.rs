use crate::{P, faith::flock, stat::{Flight, Stat, kin, km, stat}};
use ni_core::prelude::*;
use EntityRef as E;

const HOSTS: usize = 8;
const EXODUS: f64 = 0.35;
type Pool = [[f64; 3]; AGE_BANDS];

struct Wave {
    from: CountryId,
    people: f64,
    ages: Pool,
    faith: Flock,
}

fn displaced(w: &mut World, d: &GameData) {
    let Some(x) = d.extra("nations/setup.json") else { return };
    for (home, n) in x["wars"].as_array().into_iter().flatten().filter_map(|war| war["before"]["displaced"].as_object()).flatten() {
        if let (Some(c), Some(n)) = (d.find_country(home), n.as_f64()) { w.country_mut(c).society.refuge.displaced += n; }
    }
}

pub(crate) fn init(w: &mut World, d: &GameData) {
    displaced(w, d);
    let at_war: Vec<bool> = w.slots().map(|c| w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c)))).collect();
    for (i, c) in w.countries.iter_mut().enumerate() {
        c.society.refuge.rot0 = collapse(c);
        c.society.refuge.base = (0..c.regions.len()).map(|k| raw(c, k, at_war[i], 0.0)).collect();
        c.society.refuge.danger = vec![0.0; c.regions.len()];
    }
}

pub(crate) fn lodge(w: &mut World, d: &GameData, at_war: &[bool]) {
    let st = stat(d);
    let year = w.date.year();
    for (host, list) in refuge_book(d).starts.get(&year).into_iter().flatten() {
        for (home, x) in list {
            let (Some(h), Some(o)) = (d.find_country(host), d.find_country(home)) else { continue };
            if h == o || !w.country(h).alive() || !w.country(o).alive() { continue; }
            let n = x.people / 1000.0;
            let r = &mut w.country_mut(h).society.refuge;
            r.hosted.push((o, n));
            r.counted.push((o, n));
            r.known += n;
            r.came_y += (x.came / 1000.0).min(n);
            w.country_mut(o).society.refuge.out.push((h, n));
        }
    }
    let made = worth(w);
    for (c, war) in w.countries.iter_mut().zip(at_war) {
        (c.society.refuge.fought, c.society.refuge.at_war) = (*war, *war);
        if c.society.refuge.known <= 0.0 { continue; }
        let bill = bill(c, &st.flight.keep, made);
        rebook(c, bill);
        pay(c, bill);
    }
}

const AIDS: [&str; 4] = ["pensions", "unemployment", "children", "social"];

fn rebook(c: &mut Country, bill: f64) {
    let (gdp, x) = (c.econ.m.gdp.max(1e-9), &mut c.econ.x);
    let other = x.other_exp * gdp / 12.0;
    let aids: f64 = x.budget.spending.iter().filter(|z| AIDS.contains(&z.key.as_str())).map(|z| z.month).sum();
    let from_other = (bill / other.max(1e-12)).min(1.0);
    let from_aids = ((bill - other).max(0.0) / aids.max(1e-12)).min(1.0);
    x.other_exp *= 1.0 - from_other;
    x.welfare_cov *= 1.0 - from_aids;
    let mut line = BudgetItem { key: "refugees".into(), ..Default::default() };
    for z in &mut x.budget.spending {
        let part = if z.key == "other_transfers" { (from_other * other / z.month.max(1e-12)).min(1.0) } else if AIDS.contains(&z.key.as_str()) { from_aids } else { continue };
        let ceded = z.cede("refugees", part);
        line.month += ceded.month;
        line.year += ceded.year;
    }
    x.budget.spending.push(line);
}

fn pay(c: &mut Country, bill: f64) {
    let (gov, total) = (c.econ.gov, c.population().max(1e-9));
    let mut paid = 0.0;
    for r in &c.regions { if let Some(a) = r.econ.small_acc { paid += c.econ.ledger.pay(gov, a, bill * r.pop.total() / total, Flow::Program); } }
    if paid > 0.0 { c.econ.x.enter("refugees", -paid, Flow::Program); }
    c.society.refuge.cost = paid;
}

fn worth(w: &World) -> f64 { w.countries.iter().map(|c| c.econ.m.gdp / c.econ.m.fx.max(1e-9)).sum::<f64>() / w.countries.iter().map(Country::population).sum::<f64>().max(1e-9) }

fn reception(budget: f64) -> f64 { (budget / 0.006).min(1.0) }
fn bill(c: &Country, k: &Keep, made: f64) -> f64 { bill_at(c, k, made, c.society.refuge.camps) }
fn bill_at(c: &Country, k: &Keep, made: f64, camps: f64) -> f64 {
    let r = &c.society.refuge;
    let head = c.econ.m.gdp / c.population().max(1e-9);
    head * upkeep(k, r.guests(), r.came_y, camps, head / c.econ.m.fx.max(1e-9) / made.max(1e-9)) / 12.0
}

fn collapse(c: &Country) -> f64 {
    let m = &c.econ.m;
    ((m.inflation - 0.45).max(0.0) * 0.5 + (m.unemployment - 0.22).max(0.0) * 1.6 + (-m.growth - 0.08).max(0.0) * 1.2).min(0.45)
}

fn raw(c: &Country, i: usize, war: bool, rot: f64) -> f64 {
    let r = &c.regions[i];
    let f = &c.society.faith;
    let hunt: f64 = (0..SECULAR).map(|k| (f.pressure[k] - f.pressure0[k] - 0.15).max(0.0) * r.pop.faith.share[k]).sum::<f64>() * 1.3;
    let blood = (r.pop.faith.tension - 0.72).max(0.0) * 1.6;
    let fight = if war { 0.22 } else { 0.0 };
    (1.25 * r.damage + 0.55 * f64::from(r.occupied_by.is_some()) + 0.85 * (r.unrest - 0.55).max(0.0) + hunt + blood + rot + fight * f64::from(r.damage > 0.02)).min(1.0)
}

fn danger(c: &mut Country, i: usize, war: bool, rot: f64) -> f64 {
    let now = raw(c, i, war, rot);
    let base = c.society.refuge.base.get(i).copied().unwrap_or(0.0);
    if let Some(x) = c.society.refuge.base.get_mut(i) { *x += (now - base) * if now > base { 1.0 / 14.0 } else { 1.0 / 18.0 }; }
    (now - base).max(0.0)
}

pub(crate) fn month(w: &mut World, ctx: &Ctx, p: &P, at_war: &[bool]) {
    let st = stat(ctx.data);
    let now = w.date;
    let flocks: Vec<Flock> = w.countries.iter().map(flock).collect();
    let place: Vec<(f64, f64)> = w.countries.iter().map(|c| c.regions.iter().find(|r| r.id == c.capital).or(c.regions.first()).map_or((0.0, 0.0), |r| (r.lat, r.lon))).collect();
    let pops: Vec<f64> = w.countries.iter().map(|c| c.population()).collect();
    let mut waves: Vec<Wave> = vec![];
    let mut events: Vec<Event> = vec![];
    let blood = std::mem::take(&mut w.warfare.blood);
    let dry: Vec<f64> = if w.climate.calm { vec![] } else { w.climate.effects.iter().map(|e| (0.9 - f64::from(e.crops)).clamp(0.0, 0.9)).collect() };
    for (i, c) in w.countries.iter_mut().enumerate() {
        let rot = (collapse(c) - c.society.refuge.rot0).max(0.0);
        if c.society.refuge.base.len() != c.regions.len() { c.society.refuge.base = vec![0.0; c.regions.len()]; }
        if c.society.refuge.danger.len() != c.regions.len() { c.society.refuge.danger = vec![0.0; c.regions.len()]; }
        for k in 0..c.regions.len() { let d = danger(c, k, at_war[i], rot); c.society.refuge.danger[k] = d; }
        let hot = c.society.refuge.worst();
        if now.month() == 1 { c.society.refuge.year = 0.0; }
        c.society.refuge.strain *= 0.975;
        c.society.refuge.left_y *= 0.92;
        c.society.refuge.came_y *= 0.92;
        c.society.refuge.back_y *= 0.92;
        let killed: f64 = c.regions.iter().filter_map(|r| blood.get(&r.id)).flatten().sum::<f64>() / 1000.0;
        let rate = killed * 12.0 / pops[i].max(1e-9) * 1e5;
        let ended = std::mem::replace(&mut c.society.refuge.at_war, at_war[i]) && !at_war[i];
        c.society.refuge.blood = if ended { 0.0 } else { c.society.refuge.blood + (rate - c.society.refuge.blood) / 6.0 };
        c.society.refuge.fought |= c.society.refuge.blood > st.flight.calm;
        c.society.refuge.displaced *= 1.0 - if hot > 0.15 || c.society.refuge.blood > st.flight.calm { st.flight.stay } else { st.flight.back };
        let lost: Vec<f64> = c.regions.iter().map(|r| { let n: f64 = r.groups.iter().map(|g| g.size).sum(); dry.get(r.id.i()).copied().unwrap_or(0.0) * r.groups[GroupKind::Farmers.i()].size / n.max(1e-9) }).collect();
        c.society.refuge.dry.resize(lost.len(), 0.0);
        let lost: Vec<f64> = lost.iter().zip(&mut c.society.refuge.dry).map(|(x, usual)| { let worse = (x - *usual).max(0.0); *usual += (x - *usual) / st.flight.memory; worse }).collect();
        if hot < 0.15 && killed <= 0.0 && lost.iter().all(|x| *x <= 0.0) { continue; }
        let far = (0.12 + 0.45 * (c.society.refuge.blood / 100.0).min(1.0)).min(0.6);
        let safe: Vec<(usize, f64)> = (0..c.regions.len()).filter(|k| c.society.refuge.danger[*k] < 0.18 && blood.get(&c.regions[*k].id).map_or(0.0, |b| b[0] + b[1]) < 0.01 * c.regions[*k].pop.total()).map(|k| (k, c.regions[k].pop.total() * (1.0 - c.regions[k].damage))).collect();
        let room: f64 = safe.iter().map(|x| x.1).sum();
        let (mut away, mut inside) = (Pool::default(), Pool::default());
        let (mut gone, mut moved, mut mix) = (0.0, 0.0, Flock::default());
        let abroad = c.society.refuge.abroad();
        let spent = (1.0 - abroad / (pops[i] + abroad).max(1e-9) / EXODUS).clamp(0.03, 1.0) * (1.0 - c.society.refuge.displaced / pops[i].max(1e-9) / 0.6).clamp(0.0, 1.0);
        for k in 0..c.regions.len() {
            let d = c.society.refuge.danger[k];
            let fear = if d < 0.22 { 0.0 } else { (0.04 * d * d).min(0.05) };
            let here = c.regions[k].pop.total().max(1e-9);
            let terror = (blood.get(&c.regions[k].id).map_or(0.0, |b| st.flight.fled[0] * b[0] + st.flight.fled[1] * b[1]) / 1000.0 / here).min(0.08);
            let fields = st.flight.fields * lost[k];
            let flight = fear.max(terror) * spent;
            let rate = flight + fields;
            if rate <= 1e-9 { continue; }
            let share = if terror > fear { far } else if room > 0.0 { (0.28 + 0.6 * d).min(0.92) } else { 1.0 };
            let out = (flight * share + fields * 0.1) / rate;
            let faith = c.regions[k].pop.faith.share;
            let r = &mut c.regions[k];
            for (a, (x, y)) in r.pop.ages.iter_mut().zip(away.iter_mut().zip(inside.iter_mut())) {
                for e in 0..3 {
                    let m = a[e] * rate;
                    a[e] -= if room > 0.0 { m } else { m * out };
                    x[e] += m * out;
                    y[e] += m * (1.0 - out);
                    gone += m * out;
                    moved += m * (1.0 - out);
                    for (s, f) in mix.iter_mut().zip(faith) { *s += m * f; }
                }
            }
        }
        let all: f64 = gone + moved;
        if all <= 1e-9 { continue; }
        let faith: Flock = mix.map(|x| x / all);
        if moved > 0.0 {
            c.society.refuge.displaced += moved;
            for (k, weight) in &safe {
                let share = weight / room.max(1e-9);
                let r = &mut c.regions[*k];
                let here = r.pop.total();
                let add = moved * share;
                for (a, o) in r.pop.ages.iter_mut().zip(&inside) { for e in 0..3 { a[e] += o[e] * share; } }
                blend(&mut r.pop.faith.share, &faith, add, here);
            }
        }
        if gone > 0.0 {
            c.society.refuge.left_y += gone;
            c.society.migration -= gone;
            waves.push(Wave { from: c.id, people: gone, ages: away, faith });
        }
        let share = all * 12.0 / pops[i].max(1e-9);
        if share > 0.004 && told(c, "flight", now, 14) {
            events.push(Event::new("refuge.flight", 54.0).country(c.id).entity(E::Country(c.id)).args(args! {"country" => E::Country(c.id), "people" => (all * 12.0 * 1000.0).round(), "share" => share}));
        }
    }
    let guarded = w.borders.live().any(|o| o.matter == Lane::People);
    for wave in waves {
        let from = wave.from.i();
        let mine = &w.countries[from].society.refuge;
        let known: Vec<(CountryId, f64)> = mine.out.clone();
        let abroad = mine.abroad().max(1e-9);
        let room: Vec<f64> = w.countries.iter().map(|o| free(o, pops[o.id.i()], &st.flight)).collect();
        let mut weight: Vec<(usize, f64)> = w.countries.iter().map(|o| {
            let j = o.id.i();
            if j == from { return (j, 0.0); }
            let far = (1.0 + km(place[from], place[j]) / 420.0).powf(2.3);
            let diaspora = 1.0 + 3.0 * (known.iter().find(|x| x.0 == o.id).map_or(0.0, |x| x.1) / abroad).min(1.0);
            let space = (room[j] / (st.flight.host_most * pops[j]).max(1e-9)).clamp(0.0, 1.0).sqrt();
            let gate = (0.25 + 1.5 * p.get(o, "immigration")) * (1.3 - 0.6 * p.get(o, "border_control")) * (1.0 - 0.9 * o.society.refuge.closed) * if guarded { w.borders.entry(o.id, wave.from) } else { 1.0 };
            let near = 0.35 + kin(&wave.faith, &flocks[j], st);
            (j, (pops[j].powf(0.55) * diaspora * gate.max(0.02) * near * space / far).max(0.0))
        }).collect();
        weight.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        weight.truncate(HOSTS);
        let (share, left) = settle(&weight, &room, wave.people);
        if left > 1e-9 {
            let c = &mut w.countries[from];
            let total = c.population().max(1e-9);
            for r in &mut c.regions {
                let k = r.pop.total() / total * left / wave.people.max(1e-9);
                for (a, x) in r.pop.ages.iter_mut().zip(&wave.ages) { for e in 0..3 { a[e] += x[e] * k; } }
            }
            c.society.refuge.left_y -= left;
            c.society.migration += left;
            c.society.refuge.displaced += left;
        }
        for ((j, _), got) in weight.into_iter().zip(share) {
            if got <= 0.0 { continue; }
            let here = pops[j].max(1e-9);
            let near = kin(&wave.faith, &flocks[j], st);
            let o = &mut w.countries[j];
            let all = o.population().max(1e-9);
            for r in &mut o.regions {
                let folk = r.pop.total();
                let add = got * folk / all;
                for (a, x) in r.pop.ages.iter_mut().zip(&wave.ages) { for e in 0..3 { a[e] += x[e] / wave.people.max(1e-9) * add; } }
                blend(&mut r.pop.faith.share, &wave.faith, add, folk);
            }
            o.society.migration += got;
            o.society.foreign_born += got / here;
            o.society.refuge.came_y += got;
            o.society.refuge.year += got;
            o.society.refuge.strain = (o.society.refuge.strain + got / here * 42.0 * (1.35 - near)).min(1.0);
            match o.society.refuge.hosted.iter_mut().find(|x| x.0 == wave.from) { Some(x) => x.1 += got, None => o.society.refuge.hosted.push((wave.from, got)) }
            let stock = o.society.refuge.hosted.iter().find(|x| x.0 == wave.from).map_or(0.0, |x| x.1);
            if stock / here > 0.004 && told(o, &format!("wave.{}", wave.from.0), now, 18) {
                events.push(Event::new("refuge.wave", 50.0).country(o.id).country(wave.from).entity(E::Country(o.id)).args(args! {"country" => E::Country(o.id), "from" => E::Country(wave.from), "people" => (stock * 1000.0).round()}));
            }
            let mine = &mut w.countries[from].society.refuge;
            match mine.out.iter_mut().find(|x| x.0 == CountryId(j as u16)) { Some(x) => x.1 += got, None => mine.out.push((CountryId(j as u16), got)) }
        }
    }
    home(w, st, &mut events, now, at_war);
    keep(w, st, &pops, &mut events, now);
    for e in events { w.emit(e); }
}

pub(crate) fn free(c: &Country, people: f64, f: &Flight) -> f64 {
    if !c.alive() { return 0.0; }
    let r = &c.society.refuge;
    (f.host_most * people - r.guests() - r.settled).min(f.host_year * people - r.year).max(0.0)
}

pub(crate) fn settle(weight: &[(usize, f64)], room: &[f64], people: f64) -> (Vec<f64>, f64) {
    let mut share = vec![0.0; weight.len()];
    let mut left = people;
    for _ in 0..4 {
        let sum: f64 = weight.iter().zip(&share).filter(|((j, _), s)| room[*j] - **s > 1e-9).map(|(x, _)| x.1).sum();
        if sum <= 0.0 || left < 1e-9 { break; }
        let batch = left;
        for ((j, k), s) in weight.iter().zip(share.iter_mut()) {
            let open = room[*j] - *s;
            if open <= 1e-9 { continue; }
            let add = (batch * k / sum).min(open);
            *s += add;
            left -= add;
        }
    }
    (share, left)
}

fn blend(share: &mut Flock, add: &Flock, people: f64, here: f64) {
    if people <= 0.0 { return; }
    let k = people / (here + people).max(1e-9);
    for (s, x) in share.iter_mut().zip(add) { *s += (x - *s) * k; }
}

fn told(c: &mut Country, key: &str, now: Date, months: i32) -> bool {
    if c.society.refuge.told.get(key).is_some_and(|d| now.months_since(*d) < months) { return false; }
    c.society.refuge.told.insert(key.into(), now);
    true
}

fn home(w: &mut World, st: &Stat, events: &mut Vec<Event>, now: Date, at_war: &[bool]) {
    let calm: Vec<f64> = w.countries.iter().map(|c| { let n = c.population().max(1e-9); c.society.refuge.danger.iter().zip(&c.regions).map(|(d, r)| d * r.pop.total()).sum::<f64>() / n }).collect();
    let pairs: Vec<(usize, usize, f64)> = w.countries.iter().enumerate().flat_map(|(i, c)| c.society.refuge.out.iter().map(move |(o, x)| (i, o.i(), *x))).filter(|x| x.2 > 1e-4).collect();
    for (from, host, stock) in pairs {
        let rate = if at_war[from] || w.countries[from].society.refuge.blood > st.flight.calm { st.flight.amid } else { (st.flight.back * (1.0 - calm[from] / 0.14)).max(st.flight.amid) };
        let early = w.countries[host].society.refuge.early(CountryId(from as u16)).min(stock);
        let slow = early * if w.countries[from].society.refuge.fought { rate } else { st.flight.amid };
        let back = slow + (stock - early) * rate;
        if back < 1e-6 { continue; }
        let mut pool = Pool::default();
        let here = w.countries[host].population();
        if here < 1e-6 || !w.countries[from].alive() { continue; }
        let o = &mut w.countries[host];
        let take = (back / here).min(0.2);
        for r in &mut o.regions {
            for (a, x) in r.pop.ages.iter_mut().zip(pool.iter_mut()) {
                for e in 0..3 { let m = a[e] * take; a[e] -= m; x[e] += m; }
            }
        }
        let moved: f64 = pool.iter().flatten().sum();
        o.society.migration -= moved;
        let known = moved * slow / back;
        o.society.foreign_born = ((o.society.foreign_born * here - moved) / (here - moved).max(1e-9)).clamp(0.0, 0.95);
        for x in o.society.refuge.counted.iter_mut().filter(|x| x.0 == CountryId(from as u16)) { x.1 = (x.1 - known).max(0.0); }
        for x in o.society.folk.kin.iter_mut().filter(|x| x.from == CountryId(from as u16)) { x.people = (x.people - known).max(0.0); }
        if let Some(x) = o.society.refuge.hosted.iter_mut().find(|x| x.0 == CountryId(from as u16)) { x.1 = (x.1 - moved).max(0.0); }
        let safe: Vec<f64> = w.countries[from].society.refuge.danger.iter().map(|d| (0.25 - d).max(0.0)).collect();
        let sum: f64 = safe.iter().zip(&w.countries[from].regions).map(|(s, r)| s * r.pop.total()).sum();
        let c = &mut w.countries[from];
        let all = c.population().max(1e-9);
        for (r, s) in c.regions.iter_mut().zip(&safe) {
            let k = if sum > 0.0 { s * r.pop.total() / sum } else { r.pop.total() / all };
            for (a, x) in r.pop.ages.iter_mut().zip(&pool) { for e in 0..3 { a[e] += x[e] * k; } }
        }
        c.society.migration += moved;
        c.society.refuge.back_y += moved;
        c.society.refuge.displaced = c.society.refuge.displaced.max(0.0);
        if let Some(x) = c.society.refuge.out.iter_mut().find(|x| x.0 == CountryId(host as u16)) { x.1 = (x.1 - moved).max(0.0); }
        let home = c.id;
        let gone = c.society.refuge.abroad();
        if c.society.refuge.back_y > 0.25 * (gone + c.society.refuge.back_y) && c.society.refuge.back_y * 1000.0 > 50.0 && told(c, "return", now, 14) {
            events.push(Event::new("refuge.return", 40.0).country(home).entity(E::Country(home)).args(args! {"country" => E::Country(home), "people" => (c.society.refuge.back_y * 1000.0).round()}));
        }
    }
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Keep { pub first: f64, pub later: f64, pub camps: f64 }
pub fn upkeep(k: &Keep, stock: f64, fresh: f64, camps: f64, means: f64) -> f64 {
    stock * (k.later + k.camps * camps) + fresh.min(stock) * means.min(1.0) * (k.first - k.later)
}

fn keep(w: &mut World, st: &Stat, pops: &[f64], events: &mut Vec<Event>, now: Date) {
    let made = worth(w);
    for (i, c) in w.countries.iter_mut().enumerate() {
        c.society.refuge.settled *= 1.0 - st.flight.settle;
        for x in c.society.refuge.out.iter_mut().chain(c.society.refuge.hosted.iter_mut()).chain(c.society.refuge.counted.iter_mut()) { x.1 *= 1.0 - st.flight.settle; }
        c.society.refuge.out.retain(|x| x.1 > 1e-5);
        c.society.refuge.hosted.retain(|x| x.1 > 1e-5);
        c.society.refuge.counted.retain(|x| x.1 > 1e-5);
        let stock = c.society.refuge.guests();
        if stock <= 0.0 { c.society.refuge.cost = 0.0; continue; }
        let share = c.society.refuge.above() / pops[i].max(1e-9);
        let bill = bill(c, &st.flight.keep, made);
        pay(c, bill);
        let care = 0.35 + 0.65 * c.society.refuge.camps;
        c.society.refuge.strain = (c.society.refuge.strain + share * (1.1 - care) * 2.5 - 0.004).clamp(0.0, 1.0);
        let strain = c.society.refuge.strain;
        if strain > 0.05 {
            let before = c.unrest();
            for r in &mut c.regions {
                r.unrest = r.unrest.max((r.unrest + 0.1 * strain).min(0.55));
                for g in &mut r.groups { g.radicalism = (g.radicalism + 0.004 * strain).min(1.0); }
            }
            c.blame_unrest("why.unrest.refugees", before, None);
        }
        if strain > 0.45 && told(c, "strain", now, 16) {
            events.push(Event::new("refuge.strain", 44.0).country(c.id).entity(E::Country(c.id)).args(args! {"country" => E::Country(c.id), "people" => (stock * 1000.0).round()}));
        }
    }
}

pub fn defs() -> Vec<ActionDef> {
    vec![action("society.refugees", "society", false, vec![
        param("method", ParamKind::Choice { options: ["open", "camps", "close"].map(String::from).to_vec() }),
        param("budget", ParamKind::Number { min: 0.0, max: 0.01, unit: "gdp".into() }),
    ])]
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let c = w.country(cmd.actor);
    let how = cmd.str("method")?;
    let budget = cmd.num("budget").unwrap_or(0.0).clamp(0.0, 0.01);
    let mut p = Preview::default();
    let stock = c.society.refuge.guests();
    match how {
        "close" => {
            if c.society.refuge.closed > 0.8 { return Err("the border is already closed to refugees".into()); }
            p.cost.capital = 4.0;
            p.winners.push((E::Group(cmd.actor, GroupKind::Farmers.i() as u8), 0.3, "why.border_shut".into()));
            p.losers.push((E::Group(cmd.actor, GroupKind::Students.i() as u8), -0.35, "why.border_shut".into()));
            p.warnings.push("warn.border_shut".into());
            p.effects.insert("metric.strain".into(), -0.2 * c.society.refuge.strain);
        }
        "open" => {
            if c.society.refuge.closed < 0.05 { return Err("the border is already open to refugees".into()); }
            p.cost.capital = 3.0;
            p.winners.push((E::Group(cmd.actor, GroupKind::Students.i() as u8), 0.3, "why.refuge_open".into()));
            p.losers.push((E::Group(cmd.actor, GroupKind::Workers.i() as u8), -0.2, "why.refuge_open".into()));
        }
        "camps" => {
            if stock <= 0.0 && budget > 0.0 { return Err("we are not hosting refugees right now".into()); }
            p.cost.capital = 1.0;
            let (k, made) = (&stat(ctx.data).flight.keep, worth(w));
            p.cost.money = (bill_at(c, k, made, reception(budget)) - bill(c, k, made)).max(0.0);
            p.effects.insert("metric.strain".into(), -0.3 * budget / 0.01 * c.society.refuge.strain);
        }
        _ => return Err("unknown method".into()),
    }
    Ok(p)
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let view = preview(w, ctx, cmd)?;
    let how = cmd.str("method")?.to_string();
    let budget = cmd.num("budget").unwrap_or(0.0).clamp(0.0, 0.01);
    let me = E::Country(cmd.actor);
    let cause = w.cause(Some(cmd.actor), &format!("cause.refuge_{how}"), args! {"country" => me}, false);
    let origins: Vec<CountryId> = w.country(cmd.actor).society.refuge.hosted.iter().filter(|x| x.1 > 1e-4).map(|x| x.0).collect();
    {
        let c = w.country_mut(cmd.actor);
        match how.as_str() {
            "close" => { c.society.refuge.closed = 0.9; }
            "open" => { c.society.refuge.closed = 0.0; }
            _ => { c.society.refuge.camps = reception(budget); }
        }
    }
    for e in &origins {
        let by = match how.as_str() { "close" => -9.0, "open" => 7.0, _ => 4.0 };
        let r = w.diplomacy.rel_mut(cmd.actor, *e);
        r.score = (r.score + by).clamp(-100.0, 100.0);
        r.base = (r.base + by * 0.4).clamp(-100.0, 100.0);
    }
    for (e, m, _) in view.winners.iter().chain(&view.losers) { w.impact(*e, *m * 0.5, 0.0, cause); }
    w.emit(Event::new(&format!("refuge.policy_{how}"), if how == "close" { 50.0 } else { 34.0 }).country(cmd.actor).entity(me).cause(cause).args(args! {"country" => me}));
    Ok(Outcome::ok(&format!("result.refuge_{how}"), cause))
}

pub const CAMPS: f64 = 0.003;
pub fn candidates(w: &World, _: &Ctx, actor: CountryId) -> Vec<Candidate> {
    let c = w.country(actor);
    let r = &c.society.refuge;
    let mut out = vec![];
    if r.guests() <= 0.0 { return out; }
    let open = c.politics.regime.democratic();
    let rich = c.econ.m.gdp_real / c.population().max(1e-9);
    let turn = json!((w.date.0 / 2).to_string());
    let make = |params: Value, key: &str, v: &[(&str, f64)]| Candidate { action: "society.refugees".into(), params, key: key.into(), args: args! {"country" => E::Country(actor)}, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() };
    if r.strain > 0.3 && r.closed < 0.5 && (!open || c.econ.m.unemployment > 0.09) {
        out.push(make(json!({"method": "close", "budget": 0.0, "_turn": turn}), "option.refuge_close", &[("stability", 0.45 * r.strain), ("power", if open { -0.05 } else { 0.08 }), ("prestige", -0.15), ("ideology", if open { -0.12 } else { 0.05 })]));
    }
    if r.strain > 0.12 && r.camps < 0.6 && rich > 12.0 {
        out.push(make(json!({"method": "camps", "budget": CAMPS, "_turn": turn}), "option.refuge_camps", &[("stability", 0.3 + 0.5 * r.strain), ("prestige", 0.15), ("wealth", -0.08)]));
    }
    if r.closed > 0.5 && r.strain < 0.12 && open {
        out.push(make(json!({"method": "open", "budget": 0.0, "_turn": turn}), "option.refuge_open", &[("prestige", 0.2), ("ideology", 0.12), ("stability", -0.05)]));
    }
    out
}

pub fn overview(w: &World, ctx: &Ctx, c: &Country) -> Value {
    let lang = &w.settings.lang;
    let name = |o: CountryId| w.name(ctx.data, E::Country(o), lang);
    let r = &c.society.refuge;
    let mut hosted: Vec<&(CountryId, f64)> = r.hosted.iter().filter(|x| x.1 > 1e-4).collect();
    hosted.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut out: Vec<&(CountryId, f64)> = r.out.iter().filter(|x| x.1 > 1e-4).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    let worst: Vec<Value> = {
        let mut v: Vec<(usize, f64)> = r.danger.iter().enumerate().map(|(i, d)| (i, *d)).filter(|x| x.1 > 0.1).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.truncate(8);
        v.into_iter().filter_map(|(i, d)| c.regions.get(i).map(|q| json!({"region": q.id, "name": w.name(ctx.data, E::Region(q.id), lang), "danger": d}))).collect()
    };
    json!({"country": E::Country(c.id), "displaced": r.displaced, "abroad": r.abroad(), "guests": r.guests(), "strain": r.strain, "closed": r.closed, "camps": r.camps, "cost": r.cost,
        "left_year": r.left_y, "came_year": r.came_y, "back_year": r.back_y,
        "hosted": hosted.iter().map(|(o, x)| json!({"country": E::Country(*o), "name": name(*o), "people": x})).collect::<Vec<_>>(),
        "ours": out.iter().map(|(o, x)| json!({"country": E::Country(*o), "name": name(*o), "people": x})).collect::<Vec<_>>(),
        "danger": worst})
}
