use crate::rules::{Rules, rules};
use super::book::{COUNT, Facts, fact};
use crate::make::{by_country, clamp01, policy};
use ni_core::prelude::*;
use rayon::prelude::*;
use EntityRef as E;



pub struct Voice { pub index: u8, pub reach: f64, pub quality: f64, pub independence: f64, pub views: Views, pub slant: f64, pub state: bool, pub paid: Vec<(CountryId, f64)>, pub muted: f64 }
pub struct Here {
    pub size: Tally, pub views: [Views; 10], pub approval: Tally, pub radical: Tally,
    pub trust: f64, pub education: f64, pub split: f64, pub digital: f64, pub press: f64, pub state: f64, pub propaganda: f64, pub control: f64, pub assembly: f64, pub courts: f64,
    pub voices: Vec<Voice>, pub check: f64, pub literacy: f64, pub facts: Facts,
    pub foe: Option<CountryId>, pub enemy: Option<CountryId>, pub traitor: Option<CountryId>, pub patron: Option<CountryId>, pub rival: Option<CountryId>, pub guests: Option<CountryId>, pub meddler: Option<CountryId>,
    pub suspect: Option<PersonId>, pub leader: Option<PersonId>, pub opposition: Option<u8>, pub region: Option<RegionId>, pub faith: Option<u8>, pub war: bool,
}
fn up(x: f64, from: f64, to: f64) -> f64 { clamp01((x - from) / (to - from)) }

pub fn internet(w: &World, d: &GameData, c: CountryId) -> f64 {
    let rule = &rules(d).facts;
    let co = w.country(c);
    let wired = co.regions.iter().map(|r| r.econ.digital * r.pop.total()).sum::<f64>() / co.population().max(1e-9);
    let era = clamp01((w.date.0 as f64 / 12.0 - rule.net_from[0]) / rule.net_from[1]);
    clamp01(rule.net[0] * d.countries[c.i()].ind("internet") + rule.net[1] * wired) * era
}
pub fn literacy(w: &World, c: CountryId, rs: &'static Rules) -> f64 {
    let rule = &rs.facts;
    let spent: f64 = w.country(c).measures.iter().filter(|m| m.until.is_none_or(|u| u > w.date)).filter_map(|m| if let LawOp::Program { kind, budget, .. } = &m.op { (kind == "digital").then_some(budget.max(0.0)) } else { None }).sum();
    (spent * rule.literacy[0]).sqrt().min(1.0) * rule.literacy[1]
}
pub fn banned(w: &World, c: CountryId, rs: &'static Rules) -> f64 {
    let rule = &rs.facts;
    w.country(c).measures.iter().filter(|m| m.until.is_none_or(|u| u > w.date)).filter_map(|m| if let LawOp::Ban { subject, on: true, enforcement, .. } = &m.op { (subject == "social_media").then_some(rule.ban[0] + rule.ban[1] * enforcement) } else { None }).fold(0.0, f64::max)
}
fn corrupt(w: &World, c: CountryId, rs: &'static Rules) -> f64 { let rule = &rs.facts; clamp01(1.0 - (rule.corrupt[0] + rule.corrupt[1] * USUAL) * w.country(c).clean() + w.country(c).institutions.effect("corruption")) }

pub fn all(w: &World, d: &GameData) -> Vec<Here> {
    let rs = rules(d);
    let people = by_country(w);
    let mass = mass(w, rs);
    w.countries.par_iter().map(|c| here(w, d, c.id, &people[c.id.i()], &mass)).collect()
}

fn mass(w: &World, rs: &'static Rules) -> Vec<f64> { let rule = &rs.facts; w.countries.iter().map(|c| (c.econ.m.gdp / c.econ.m.fx.max(1e-9)).max(1.0).ln() / rule.mass).collect() }

fn here(w: &World, d: &GameData, c: CountryId, people: &[PersonId], mass: &[f64]) -> Here {
    let rs = rules(d);
    let rule = &rs.facts;
    let co = w.country(c);
    let get = |k: &str| policy(w, d, c, k);
    let now = w.date;
    let mut size = [0.0; 10];
    let mut views = [[0.0; 4]; 10];
    let (mut approval, mut radical) = ([0.0; 10], [0.0; 10]);
    for r in &co.regions { for (k, g) in r.groups.iter().enumerate().take(10) {
        size[k] += g.size;
        approval[k] += g.approval * g.size;
        radical[k] += g.radicalism * g.size;
        for a in 0..4 { views[k][a] += g.views[a] * g.size; }
    } }
    let total: f64 = size.iter().sum::<f64>().max(1e-9);
    for k in 0..10 { let n = size[k].max(1e-9); approval[k] /= n; radical[k] /= n; views[k].iter_mut().for_each(|x| *x /= n); }
    size.iter_mut().for_each(|x| *x /= total);
    let mean: Views = std::array::from_fn(|a| (0..10).map(|k| views[k][a] * size[k]).sum());
    let split = clamp01((0..10).map(|k| view_distance(&views[k], &mean) * size[k]).sum::<f64>() * rule.split[0] + (1.0 - co.society.cohesion) * rule.split[1]);
    let (press, state) = (get("press_freedom"), get("state_media"));
    let open = get("media_transparency");
    let land = w.info.land(c);
    let g = crate::attitude::gov(w, c, rs);
    let dark = crate::hold::silent(d, co);
    let voices: Vec<Voice> = co.media.iter().enumerate().map(|(i, m)| {
        let mine = m.owner == Some(E::Country(c));
        let slant = f64::from(crate::press::slant(w, m, &g, rs));
        let free = clamp01(m.independence * rule.free[0] + press * rule.free[1]);
        Voice {
            index: i as u8, reach: m.reach, quality: m.quality, independence: m.independence, views: m.views, state: mine,
            slant: if mine { slant * (1.0 - state) + state } else { slant * free + (1.0 - free) * rule.tame },
            paid: w.ties.of(E::Media(c, i as u8)).filter_map(|t| match (t.kind, t.to) { (TieKind::Funds, E::Country(x)) => Some((x, t.strength * (1.0 - rule.open * open))), _ => None }).collect(),
            muted: land.and_then(|l| l.revoked.iter().find(|x| x.0 == i as u8)).map_or(0.0, |x| x.1).max(dark),
        }
    }).collect();
    let reach: f64 = voices.iter().map(|v| v.reach).sum::<f64>().max(1e-9);
    let sound: f64 = voices.iter().map(|v| v.reach * v.quality * (rule.sound[0] + rule.sound[1] * v.independence) * (1.0 - v.muted)).sum::<f64>() / reach;
    let literacy = literacy(w, c, rs);
    let trust = co.society.trust;
    let check = clamp01(sound * (rule.check[0] + rule.check[1] * press) * (rule.check[2] + rule.check[3] * trust) + rule.check[4] * land.map_or(0.0, |l| l.checkers) * (rule.check[5] + rule.check[6] * trust) + rule.check[7] * literacy + rule.check[8] * open);
    let leader = g.leader.filter(|p| w.person(*p).active());
    let shut = land.map_or(0.0, |l| l.shutdowns.iter().filter_map(|s| co.regions.iter().find(|r| r.id == s.0).map(|r| s.1 * r.pop.total())).sum::<f64>()) / co.population().max(1e-9);
    let mut out = Here {
        size, views, approval, radical, trust, education: co.society.education, split, press, state, propaganda: get("propaganda"), control: get("internet_control"), assembly: get("assembly_rights"), courts: get("judicial_independence"),
        digital: internet(w, d, c) * (1.0 - clamp01(shut)), voices, check, literacy, facts: [0.0; COUNT],
        foe: None, enemy: None, traitor: None, patron: None, rival: None, guests: None, meddler: None, suspect: None, leader, opposition: None, region: None, faith: None, war: false,
    };
    let m = &co.econ.m;
    let x = &co.econ.x;
    let mut f = [0.0; COUNT];
    let mut set = |k: &str, v: f64| f[fact(k)] = clamp01(v);
    set("inflation", up(m.inflation, rule.inflation[0], rule.inflation[1]));
    set("unemployment", rule.unemployment[0] * up(m.unemployment, x.u_natural + rule.unemployment[1], x.u_natural + rule.unemployment[2]) + rule.unemployment[3] * up(m.unemployment, rule.unemployment[4], rule.unemployment[5]));
    set("slump", up(-m.growth, rule.slump[0], rule.slump[1]));
    set("boom", up(m.growth, rule.boom[0], rule.boom[1]) * (1.0 - up(m.inflation, rule.boom[2], rule.boom[3])) * (1.0 - up(m.unemployment, rule.boom[4], rule.boom[5])));
    set("inequality", up(m.gini, rule.inequality[0], rule.inequality[1]));
    set("crime", up(co.society.crime, rule.crime[0], rule.crime[1]));
    let rot = corrupt(w, c, rs);
    set("corruption", up(rot, rule.corruption[0], rule.corruption[1]));
    set("scandal", co.services.pressure.scandal);
    set("fraud", co.politics.elections.iter().rev().take(rule.fraud_elections).map(|e| up(e.fraud, rule.fraud[0], rule.fraud[1]) * (1.0 - now.months_since(e.date).max(0) as f64 / rule.fraud[2]).max(0.0)).fold(0.0, f64::max));
    let (mut war, mut tired, mut behind, mut ahead, mut hurt, mut enemy, mut worst) = (false, 0.0f64, 0.0f64, 0.0f64, 0.0f64, None, None);
    for z in &w.wars {
        let side = if z.attackers.contains(&c) { 0 } else if z.defenders.contains(&c) { 1 } else { continue };
        let fade = z.until.map_or(1.0, |u| (1.0 - now.months_since(u).max(0) as f64 / rule.war_fade).max(0.0));
        if fade <= 0.0 { continue; }
        let them = if side == 0 { z.defenders.first() } else { z.attackers.first() }.copied();
        let score = z.score / 100.0 * if side == 0 { 1.0 } else { -1.0 };
        let toll = up((z.civilian / (co.population() * 1000.0).max(1.0)).max(z.civilian / rule.toll[0]).sqrt(), rule.toll[1], rule.toll[2]) * if side == 1 { 1.0 } else { rule.toll[3] };
        if toll * fade > hurt { hurt = toll * fade; worst = them; }
        if z.until.is_none() {
            war = true;
            enemy = enemy.or(them);
            tired = tired.max(z.exhaustion[side] + rule.war_tired[0] * (now.months_since(z.since) as f64 / rule.war_tired[1]).min(1.0));
            behind = behind.max(-score * rule.war_score);
            ahead = ahead.max(score * rule.war_score);
        }
    }
    set("exhaustion", tired); set("losing", behind); set("winning", ahead); set("atrocity", hurt);
    let mut threat = (0.0, None);
    let (mut mate, mut foe) = ((0.0, None), (rule.foe_none, None));
    for b in w.country_ids().filter(|b| *b != c) {
        let (s, t) = (w.diplomacy.score(c, b), w.diplomacy.threat(c, b));
        if t > threat.0 { threat = (t, Some(b)); }
        let weight = mass[b.i()];
        if s > rule.friend[0] && weight > 0.0 && s / 100.0 * weight + rule.friend[1] > mate.0 {
            let x = s / 100.0 * weight + rule.friend[1] * crate::make::closeness(w, c, b, rs);
            if x > mate.0 { mate = (x, Some(b)); }
        }
        if s - rule.foe_weight * weight < foe.0 { foe = (s - rule.foe_weight * weight, Some(b)); }
    }
    set("threat", if war { rule.threat[0].max(threat.0) } else { up(threat.0, rule.threat[1], rule.threat[2]) });
    let wrong = w.diplomacy.broken.iter().filter(|b| b.0 == c || b.1 == c).map(|b| (now.months_since(b.2), if b.0 == c { b.1 } else { b.0 })).filter(|b| (0..30).contains(&b.0)).min_by_key(|b| b.0);
    set("betrayal", wrong.map_or(0.0, |b| 1.0 - b.0 as f64 / rule.betrayal));
    let (mut harm, mut hidden) = (0.0f64, 0.0f64);
    for z in w.climate.disasters.iter().filter(|z| z.country == c) {
        let fade = z.ended.map_or(1.0, |u| (1.0 - now.months_since(u) as f64 / rule.harm_fade).max(0.0));
        if fade <= 0.0 { continue; }
        let size = up((z.dead / rule.harm[0]).sqrt() + z.loss / m.gdp.max(1e-9) * rule.harm[1] + z.displaced / (co.population() * 1000.0).max(1.0) * rule.harm[2], rule.harm[3], rule.harm[4]);
        harm = harm.max(size * (rule.harm_help[0] - rule.harm_help[1] * z.grade).max(0.0) * fade);
        if z.dead > rule.hidden[0] && z.official() < rule.hidden[1] * z.dead { hidden = hidden.max(size.max(rule.hidden[2]) * (1.0 - z.official() / z.dead) * fade * rule.hidden[3]); }
        if z.revealed { hidden = hidden.max(size.max(rule.revealed) * fade); }
    }
    let ill = &co.society.response;
    let plague = w.plagues.list.iter().any(|p| p.known.is_some() && p.over.is_none() && p.reached.contains(&c));
    set("disaster", harm);
    set("coverup", hidden.max(if plague { rule.secrecy * ill.secrecy } else { 0.0 }));
    set("epidemic", if plague { ill.fear.max(rule.epidemic) } else { 0.0 });
    set("doubt", up(ill.doubt, rule.health_doubt[0], rule.health_doubt[1]));
    set("banks", x.panic.max(up(1.0 - x.trust_bank, rule.banks[0], rule.banks[1])));
    let guests = co.society.refuge.above();
    set("refugees", co.society.refuge.strain.max(up(guests / co.population().max(1e-9), rule.refugees[0], rule.refugees[1])));
    let faith = &co.society.faith;
    set("sectarian", up(faith.sectarian, rule.sectarian[0], rule.sectarian[1]) + rule.sectarian[2] * (faith.sectarian - faith.sectarian0).max(0.0));
    let main = GroupKind::ALL.len();
    let mood = |r: &Region| r.groups.iter().take(main).map(|g| g.approval * g.size).sum::<f64>() / r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9);
    let nation: f64 = (0..10).map(|k| approval[k] * size[k]).sum();
    let edge = co.regions.iter().filter(|r| r.id != co.capital && co.regions.len() > 2).map(|r| (r.id, (nation - mood(r)).max(0.0) * rule.edge[0] + rule.edge[1] * r.unrest + rule.edge[2] * (r.pop.faith.tension - rule.edge[3]).max(0.0))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
    let edge = edge.map(|(r, x)| (r, x * (rule.edge_ease[0] - rule.edge_ease[1] * get("decentralization")) * (rule.edge_ease[2] - rule.edge_ease[3] * get("minority_rights"))));
    set("separatism", edge.map_or(0.0, |e| up(e.1, rule.separatism[0], rule.separatism[1])));
    set("illness", leader.map_or(0.0, |l| { let v = &w.person(l).vitals; if v.open { rule.illness[0] * w.person(l).burden() } else if v.hush { (rule.illness[1] + rule.illness[2] * v.gossip) * w.person(l).burden().max(rule.illness[3]) } else if v.away.is_some_and(|a| a > now) { rule.illness[4] } else { 0.0 } }));
    let regime = co.politics.regime;
    set("cult", if regime.democratic() { 0.0 } else { rule.cult[0] * out.propaganda + rule.cult[1] * state } * (1.0 - rule.cult[2] * press));
    let small = up(mate.1.map_or(0.0, |b| (w.country(b).econ.m.gdp / w.country(b).econ.m.fx.max(1e-9)) / (m.gdp / m.fx.max(1e-9)).max(1.0)), rule.small[0], rule.small[1]);
    let mean_view = mean[3];
    set("puppet", up(mate.0, rule.puppet[0], rule.puppet[1]) * small * (rule.puppet[2] + rule.puppet[3] * mean_view.max(0.0)));
    let culprit = w.info.unmasked.iter().filter(|u| u.against == c && now.months_since(u.date) < rule.meddled).max_by(|a, b| a.weight.total_cmp(&b.weight).then(a.date.cmp(&b.date)));
    set("meddling", culprit.map_or(0.0, |u| u.weight * (1.0 - now.months_since(u.date) as f64 / rule.meddled_fade)));
    let level = |k: CountryId| { let i = w.country(k); i.econ.m.gdp / i.econ.m.fx.max(1e-9) / i.population().max(1e-9) };
    set("shabby", foe.1.map_or(0.0, |b| up((level(b) / level(c).max(1e-9)).ln(), rule.shabby[0], rule.shabby[1])));
    out.facts = f;
    out.war = war;
    out.enemy = worst.or(enemy);
    out.foe = enemy.or(threat.1);
    out.traitor = wrong.map(|b| b.1);
    out.patron = mate.1;
    out.rival = foe.1;
    out.meddler = culprit.map(|u| u.by);
    out.guests = co.society.refuge.hosted.iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0);
    out.region = edge.map(|e| e.0);
    let flock: Vec<f64> = (0..SECULAR).map(|i| share(co, i)).collect();
    out.faith = (0..SECULAR).filter(|i| faith.grievance[*i] + rule.faith[0] * faith.crackdown[*i] > 0.0 || flock[*i] > rule.faith[1]).filter(|i| flock[*i] < rule.faith[2]).max_by(|a, b| (flock[*a].sqrt() + faith.zeal[*a]).total_cmp(&(flock[*b].sqrt() + faith.zeal[*b]))).map(|i| i as u8);
    out.suspect = people.iter().map(|p| w.person(*p)).filter(|p| p.office.is_some_and(|o| o != Office::OppositionLeader) || p.party.is_some_and(|i| co.politics.governing(i))).filter_map(|p| {
        let s = p.secrets.iter().filter(|s| matches!(s.key.as_str(), "bribe_taken" | "embezzlement" | "hidden_company" | "nepotism" | "gang_links" | "tax_fraud")).map(|s| s.severity * if s.public { 1.0 } else { rule.suspect[0] }).fold(0.0, f64::max);
        (s > 0.0).then_some((s * (rule.suspect[1] + p.influence), p.id))
    }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|x| x.1);
    out.opposition = co.politics.parties.iter().enumerate().filter(|(i, p)| p.live() && !co.politics.governing(*i as u8)).max_by(|a, b| a.1.polls.total_cmp(&b.1.polls).then(b.0.cmp(&a.0))).map(|x| x.0 as u8);
    out
}
fn share(c: &Country, i: usize) -> f64 { c.regions.iter().map(|r| r.pop.faith.share[i] * r.pop.total()).sum::<f64>() / c.population().max(1e-9) }
pub fn one(w: &World, d: &GameData, c: CountryId) -> Here {
    let rs = rules(d);
    let people: Vec<PersonId> = w.people.iter().filter(|p| p.country == c && p.active()).map(|p| p.id).collect();
    here(w, d, c, &people, &mass(w, rs))
}
