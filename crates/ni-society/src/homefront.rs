use ni_core::prelude::*;

pub struct Fight { pub war: u32, pub months: f64, pub attacked: bool, pub leads: bool, pub hurt: f64, pub winning: f64 }

pub fn fights(w: &World) -> Vec<Vec<Fight>> {
    let mut out: Vec<Vec<Fight>> = w.countries.iter().map(|_| vec![]).collect();
    for (i, x) in w.wars.iter().enumerate().filter(|(_, x)| x.until.is_none()) {
        let toll = |c: CountryId| w.country(c).forces.toll.iter().find(|t| t.0 == i as u32).map_or(0.0, |t| t.1);
        for (s, side) in [&x.attackers, &x.defenders].into_iter().enumerate() {
            let foes = if s == 0 { &x.defenders } else { &x.attackers };
            let unnamed = (x.losses[s] - side.iter().map(|c| toll(*c)).sum::<f64>()).max(0.0);
            for (n, c) in side.iter().enumerate() {
                let hit = |r: &Region| r.occupied_by.is_some_and(|o| foes.contains(&o)) || w.warfare.gains.get(&r.id).is_some_and(|g| g.war == i as u32 && g.side as usize != s);
                out[c.i()].push(Fight {
                    war: i as u32,
                    months: w.date.months_since(x.since).max(0) as f64, attacked: s == 1 && (n == 0 || w.country(*c).regions.iter().any(hit)), leads: n == 0,
                    hurt: (toll(*c) + if n == 0 { unnamed } else { 0.0 }) / w.country(*c).population().max(1e-9) * 1000.0, winning: (x.score / 100.0 * if s == 0 { 1.0 } else { -1.0 }).clamp(-1.0, 1.0),
                });
            }
        }
    }
    out
}

pub fn backing(f: &Fight, press: f64, h: &HomeRules) -> f64 {
    let fresh = (-f.months / h.fade).exp();
    let rally = if f.attacked { h.rally.attacked * fresh + h.hold } else { (if f.leads { h.rally.attacker } else { h.rally.ally }) * (press * fresh + 1.0 - press) };
    let weary = h.per_decade * h.pass * (1.0 + f.hurt / h.few).log10() * (1.0 - h.success * f.winning) * if f.attacked { h.just } else { press };
    rally - weary
}
pub fn lift(c: &mut Country, fights: &[Fight], press: f64, h: &HomeRules) -> f64 {
    for x in &mut c.society.wars { x.1 *= (-1.0 / h.after).exp(); }
    for f in fights {
        let v = backing(f, press.clamp(0.0, 1.0), h);
        match c.society.wars.iter_mut().find(|x| x.0 == f.war) { Some(x) => x.1 = v, None => c.society.wars.push((f.war, v)) }
    }
    c.society.wars.retain(|x| x.1.abs() > 0.002 || fights.iter().any(|f| f.war == x.0));
    c.society.wars.iter().map(|x| x.1).sum::<f64>().clamp(-0.45, 0.5)
}

pub fn loss(r: &Region, h: &HomeRules) -> f64 { (1.0 + r.pop.grief / r.pop.total().max(1e-9) * 1e5 / h.grief.few).log10() }

pub fn apart(c: &Country, h: &HomeRules) -> f64 {
    let men = c.regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.pop.aged(20, 45)).sum::<f64>() * 0.5;
    let away = (c.military.personnel - c.military.regular).max(0.0) / 1000.0 / men.max(1e-9);
    (1.0 - h.away * away).clamp(0.3, 1.0)
}

pub fn month(c: &mut Country, h: &HomeRules, rates: &[f64]) {
    for r in &mut c.regions {
        r.pop.grief *= 1.0 - 1.0 / h.grief.fade;
        if r.pop.maimed.is_empty() { continue; }
        for i in (0..r.pop.maimed.len()).rev() {
            let x = r.pop.maimed[i];
            let up = if i + 1 < r.pop.maimed.len() { x / 60.0 } else { 0.0 };
            r.pop.maimed[i] = (x - up - x * rates.get(i).copied().unwrap_or(0.0) / 12.0).max(0.0);
            if up > 0.0 { r.pop.maimed[i + 1] += up; }
        }
    }
}
