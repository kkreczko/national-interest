use crate::{disaster::*, loss::*, stat::*, weather::*};
use ni_core::{model::climate::*, prelude::*};
use ni_people::{leak, make, ops, press};
use EntityRef as E;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Levees, Reservoirs, Rescue, Warning, Insurance }
pub const KINDS: [(&str, Kind); 5] = [("levees", Kind::Levees), ("reservoirs", Kind::Reservoirs), ("rescue", Kind::Rescue), ("warning", Kind::Warning), ("insurance", Kind::Insurance)];
pub fn kind(id: &str) -> Option<Kind> { KINDS.iter().find(|k| k.0 == id).map(|k| k.1) }
impl Kind {
    pub fn local(self) -> bool { matches!(self, Kind::Levees | Kind::Reservoirs) }
    pub fn build(self, z: Option<&Zone>) -> f64 { match self { Kind::Levees => z.map_or(0.03, |z| 0.012 + 0.022 * z.river + 0.05 * z.low), Kind::Reservoirs => 0.02, Kind::Rescue => 0.004, Kind::Warning => 0.0005, Kind::Insurance => 0.0002 } }
    pub fn upkeep(self) -> f64 { match self { Kind::Levees => 0.0006, Kind::Reservoirs => 0.0005, Kind::Rescue => 0.0022, Kind::Warning => 0.0002, Kind::Insurance => 0.0002 } }
    pub fn pace(self) -> f64 { match self { Kind::Levees => 0.012, Kind::Reservoirs => 0.01, Kind::Rescue => 0.015, Kind::Warning => 0.025, Kind::Insurance => 0.05 } }
}
pub fn level(w: &World, c: CountryId, k: Kind, r: Option<RegionId>) -> Level {
    let care = &w.climate.care[c.i()];
    match k { Kind::Rescue => care.rescue, Kind::Warning => care.warning, Kind::Insurance => care.insurance, _ => { let r = r.unwrap_or(w.country(c).capital); let x = &w.climate.works[r.i()]; if k == Kind::Levees { x.levees } else { x.reservoirs } } }
}
pub fn level_mut(w: &mut World, c: CountryId, k: Kind, r: Option<RegionId>) -> &mut Level {
    let r = r.unwrap_or(w.country(c).capital);
    match k { Kind::Rescue => &mut w.climate.care[c.i()].rescue, Kind::Warning => &mut w.climate.care[c.i()].warning, Kind::Insurance => &mut w.climate.care[c.i()].insurance, Kind::Levees => &mut w.climate.works[r.i()].levees, Kind::Reservoirs => &mut w.climate.works[r.i()].reservoirs }
}
pub fn bill(l: &Level, k: Kind, z: Option<&Zone>, gdp: f64) -> (f64, f64) {
    let step = (l.goal - l.level).clamp(-0.004, k.pace());
    ((step.max(0.0) * k.build(z) + (l.level - l.base).max(0.0) * k.upkeep() / 12.0) * gdp, step)
}

pub fn programs(w: &mut World, st: &Stat) {
    for c in w.country_ids() {
        let gdp = w.country(c).econ.m.gdp;
        let mut paid = 0.0;
        for k in [Kind::Rescue, Kind::Warning, Kind::Insurance] {
            let (cost, step) = bill(&level(w, c, k, None), k, None, gdp);
            paid += public(w, c, w.country(c).capital, cost, Flow::Program);
            level_mut(w, c, k, None).level += step;
        }
        for n in 0..w.country(c).regions.len() {
            let x = &w.country(c).regions[n];
            let (r, y) = (x.id, x.econ.gdp_y);
            for k in [Kind::Levees, Kind::Reservoirs] {
                let z = &st.zones[r.i()];
                let (cost, step) = bill(&level(w, c, k, Some(r)), k, Some(z), y);
                if cost > 0.0 { paid += public(w, c, r, cost, Flow::GovInvestment); }
                level_mut(w, c, k, Some(r)).level += step;
            }
        }
        let care = &mut w.climate.care[c.i()];
        care.spent += (paid * 12.0 - care.spent) / 12.0;
    }
}
fn public(w: &mut World, c: CountryId, r: RegionId, amount: f64, flow: Flow) -> f64 {
    if amount <= 0.0 { return 0.0; }
    let co = w.country_mut(c);
    let Some(acc) = co.regions.iter().find(|x| x.id == r).or(co.regions.first()).and_then(|x| x.econ.small_acc) else { return 0.0 };
    let paid = co.econ.ledger.pay(co.econ.gov, acc, amount, flow);
    note(w, c, flow, paid);
    paid
}
pub fn book(co: &mut Country, x: f64) { if x != 0.0 { co.econ.x.month_budget.push(("climate".into(), x)); } }
pub fn note(w: &mut World, c: CountryId, flow: Flow, paid: f64) {
    let seen = matches!(flow, Flow::Subsidy | Flow::MilitarySpend | Flow::Program | Flow::GovInvestment) && w.week < WEEKS_PER_MONTH;
    if !seen && flow != Flow::ForeignAid { book(w.country_mut(c), -paid); }
}

pub const TEMPTED: f64 = 0.62;
pub fn temptation(w: &World, d: &GameData, c: CountryId, p: &Person) -> f64 { p.traits.greed + 0.25 * (1.0 - p.traits.loyalty) + 0.2 * p.stress - 0.95 * p.traits.integrity - 0.55 * make::policy(w, d, c, "anticorruption") - 0.35 * p.fear }
pub fn handler(w: &World, d: &GameData, c: CountryId, r: RegionId) -> Option<(PersonId, f64)> {
    let near = |p: &Person| matches!(p.office, Some(Office::Interior | Office::Finance | Office::Economy | Office::Defense | Office::Health)) || (p.region == Some(r) && p.influence > 0.15 && matches!(p.roles[0], Role::Politician | Role::Mp | Role::Officer | Role::Ceo | Role::Owner));
    w.people.iter().filter(|p| p.country == c && p.active() && near(p)).map(|p| (p.id, temptation(w, d, c, p))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
}
pub fn spend(w: &mut World, d: &GameData, i: Option<usize>, c: CountryId, r: RegionId, amount: f64, flow: Flow) -> (f64, f64) {
    let mut share = 0.0;
    let thief = i.and_then(|i| w.climate.disasters[i].thief.map(|t| (t.0, temptation(w, d, c, w.person(t.0))))).or_else(|| i.and_then(|_| handler(w, d, c, r)));
    if let Some((_, t)) = thief && t > TEMPTED { share = (0.8 * (t - TEMPTED) + 0.03).min(0.3); }
    let taken = amount * share;
    let got = public(w, c, r, amount - taken, flow);
    if share <= 0.0 { return (got, 0.0); }
    let (Some(i), Some((p, _))) = (i, thief) else { return (got, 0.0) };
    let co = w.country_mut(c);
    let Some(acc) = co.regions.iter().find(|x| x.id == r).map(|x| x.groups[GroupKind::Entrepreneurs.i()].acc) else { return (got, 0.0) };
    let took = co.econ.ledger.pay(co.econ.gov, acc, taken, flow);
    note(w, c, flow, took);
    w.person_mut(p).wealth += took;
    steal(w, i, p, took);
    (got, took)
}
fn steal(w: &mut World, i: usize, p: PersonId, took: f64) {
    let year = w.date.year();
    let g = &mut w.climate.disasters[i];
    g.stolen += took;
    let (sum, kind, c) = (g.stolen, g.kind, g.country);
    if let Some((_, n)) = g.thief { if let Some(s) = w.person_mut(p).secrets.get_mut(n as usize) { s.args.insert("amount".into(), whole(tidy(sum))); } return; }
    let witness = w.ties.of(E::Person(p)).chain(w.ties.dependents(E::Person(p))).flat_map(|t| [t.from, t.to]).filter_map(|e| if let E::Person(q) = e { (q != p && w.person(q).active() && w.person(q).country == c).then_some(q) } else { None }).max_by(|a, b| { let f = |x: &PersonId| { let t = &w.person(*x).traits; t.integrity * t.courage }; f(a).total_cmp(&f(b)).then(b.cmp(a)) });
    let known = witness.map(E::Person).into_iter().collect();
    let n = w.person(p).secrets.len() as u16;
    w.person_mut(p).secrets.push(Secret { key: "disaster_aid".into(), args: args! {"year" => year, "amount" => whole(tidy(sum)), "disaster" => format!("#disaster.{}", kind.id())}, severity: 0.68, known_by: known, public: false, fake: false });
    w.climate.disasters[i].thief = Some((p, n));
    let Some(q) = witness else { return };
    let t = w.person(q).traits;
    if t.integrity * t.courage < 0.48 { return; }
    if let Some((mc, m, j)) = leak::journalist_for(w, q).or_else(|| leak::any_journalist(w, q)) { press::open(w, mc, m, j, E::Person(p), Some(n), None, 0.25, Some(q)); }
}

pub fn insurance(w: &mut World, st: &Stat, i: usize) {
    let g = &w.climate.disasters[i];
    let c = g.country;
    let cover = 0.75 * w.climate.care[c.i()].insurance.level;
    let list: Vec<(RegionId, f64)> = g.sites.iter().map(|s| (s.region, farm(w, st, s.region) / 12.0 * (1.0 - w.climate.effects[s.region.i()].crops as f64).max(0.0) * cover)).collect();
    let mut sum = 0.0;
    for (r, x) in list {
        let co = w.country_mut(c);
        let Some(acc) = co.regions.iter().find(|y| y.id == r).map(|y| y.groups[GroupKind::Farmers.i()].acc) else { continue };
        sum += co.econ.ledger.pay(co.econ.gov, acc, x, Flow::Subsidy);
    }
    if sum <= 0.0 { return; }
    book(w.country_mut(c), -sum);
    w.climate.care[c.i()].paid_out += sum;
    let cause = w.climate.care[c.i()].insurance.cause.unwrap_or(w.climate.disasters[i].cause);
    let y = w.country(c).econ.m.gdp.max(1e-9);
    w.impact(E::Group(c, GroupKind::Farmers as u8), (sum / y * 400.0).min(0.12), sum, cause);
}

pub fn repairs(w: &mut World, d: &GameData) {
    let list = std::mem::take(&mut w.climate.repairs);
    let mut keep = vec![];
    for mut x in list {
        let c = w.region_loc[x.region.i()].0;
        let r = w.region(x.region);
        if r.occupied_by.is_some() { keep.push(x); continue; }
        let worth = 2.8 * r.econ.gdp_y.max(1e-9);
        let pay = x.monthly.min(x.left).min(r.damage * worth * 1.1);
        let i = x.disaster.and_then(|id| w.climate.disasters.iter().position(|g| g.id == id));
        let (got, took) = if pay > 1e-9 { spend(w, d, i, c, x.region, pay, Flow::GovInvestment) } else { (0.0, 0.0) };
        x.left -= pay;
        x.stolen += took;
        let r = w.region_mut(x.region);
        r.damage = (r.damage - got / worth).max(0.0);
        let clean = r.damage < 0.002;
        for e in w.network.edges.iter_mut().filter(|e| e.a == x.region.0 || e.b == x.region.0) { e.damage = (e.damage - 0.05).max(0.0); }
        if x.left > 1e-6 && !clean { keep.push(x); continue; }
        w.emit(Event::new("climate.rebuilt", 24.0).country(c).region(x.region).cause(x.cause).args(args! {"region" => E::Region(x.region), "amount" => whole(tidy(x.total - x.left))}));
        for k in 0..10 { let share = w.region(x.region).pop.total() / w.country(c).population().max(1e-9); w.impact(E::Group(c, k), 0.08 * share, 0.0, x.cause); }
    }
    w.climate.repairs = keep;
}

pub fn abroad(w: &mut World, d: &GameData, i: usize, from: CountryId, amount: f64) -> f64 {
    let g = &w.climate.disasters[i];
    let (to, r) = (g.country, worst(g).map_or(w.country(g.country).capital, |s| s.region));
    let a = w.country_mut(from);
    let sent = a.econ.ledger.pay(a.econ.gov, a.econ.fx_dealer, amount, Flow::ForeignAid);
    book(a, -sent);
    let there = ops::fx(w, from, to, sent);
    let b = w.country_mut(to);
    let there = b.econ.ledger.pay(b.econ.fx_dealer, b.econ.gov, there, Flow::ForeignAid);
    let (got, _) = spend(w, d, Some(i), to, r, there, Flow::ForeignAid);
    let g = &mut w.climate.disasters[i];
    g.stock += got;
    g.foreign += got;
    sent
}
pub fn warm_up(w: &mut World, a: CountryId, b: CountryId, by: f64) { if a != b { let r = w.diplomacy.rel_mut(a, b); r.score = (r.score + by).clamp(-100.0, 100.0); r.base = (r.base + by * 0.4).clamp(-100.0, 100.0); } }
pub fn offers(w: &mut World, d: &GameData) {
    let now = w.date;
    let usd = |w: &World, c: CountryId| w.country(c).econ.m.gdp / w.country(c).econ.m.fx.max(1e-9);
    for i in 0..w.climate.disasters.len() {
        let g = &w.climate.disasters[i];
        if !g.active() || g.appeal != Some(now) { continue; }
        let to = g.country;
        let short = (need(w, g) * 5.0 + 0.04 * g.loss - g.stock).max(0.0) / w.country(to).econ.m.fx.max(1e-9);
        let mut able: Vec<(CountryId, f64)> = w.country_ids().filter(|c| *c != to && w.country(*c).controller == Controller::Algorithm).map(|c| (c, usd(w, c) * (dev(w.country(c), d, &w.climate.care[c.i()]) - 0.3).max(0.0) * ((w.diplomacy.score(c, to) + 25.0) / 60.0).clamp(0.0, 1.5))).filter(|x| x.1 > 0.0).collect();
        able.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        able.truncate(12);
        let sum: f64 = able.iter().map(|x| x.1).sum::<f64>().max(1e-9);
        for (c, x) in able {
            let usd_amount = (short * x / sum).min(usd(w, c) * 0.0004);
            if usd_amount < 0.05 { continue; }
            let amount = tidy(usd_amount * w.country(c).econ.m.fx);
            let g = &mut w.climate.disasters[i];
            if g.offers.iter().any(|o| o.from == c && o.accepted.is_none()) { continue; }
            g.offers.push(AidOffer { from: c, amount, accepted: None, date: now });
        }
        let n = w.climate.disasters[i].offers.iter().filter(|o| o.accepted.is_none()).count();
        if n > 0 { report(w, i, "climate.offers", 26.0, args! {"n" => n}); }
    }
}

pub fn secrets(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    for i in 0..w.climate.disasters.len() {
        let g = &w.climate.disasters[i];
        let c = g.country;
        if !g.revealed && g.op.and_then(|o| w.ops.get(o.0 as usize)).is_some_and(|o| o.published.is_some()) {
            let hidden = 1.0 - g.tone.map_or(1.0, Tone::share);
            let how = (importance(w, g) + 22.0).clamp(40.0, 82.0);
            let told = whole(tidy(g.official()));
            w.climate.disasters[i].revealed = true;
            w.climate.care[c.i()].trust = (w.climate.care[c.i()].trust - 0.35 * hidden).max(0.05);
            let real = whole(tidy(w.climate.disasters[i].dead));
            let kind = format!("#disaster.{}", w.climate.disasters[i].kind.id());
            let by = responsible(w, c).map_or(E::Country(c), E::Person);
            let cause = w.cause(Some(c), "cause.climate.cover_up", args! {"disaster" => kind.clone(), "by" => by}, false);
            for k in 0..10 { w.impact(E::Group(c, k), -0.35 * hidden, 0.0, cause); }
            let p = &mut w.country_mut(c).services.pressure;
            p.scandal = (p.scandal + 0.35 * hidden).min(1.0);
            report(w, i, "climate.cover_up", how, args! {"told" => told, "real" => real, "disaster" => kind});
        }
        let g = &w.climate.disasters[i];
        let Some(probed) = g.probed else { continue };
        if probed != now { continue; }
        let thief = g.thief;
        let co = w.country(c);
        let force = 0.25 + 0.45 * make::policy(w, ctx.data, c, "judicial_independence") + 0.3 * make::policy(w, ctx.data, c, "anticorruption") + 0.2 * co.services.counter;
        let found = thief.filter(|t| force > 0.25 + 0.6 * w.person(t.0).traits.cunning && !w.person(t.0).secrets[t.1 as usize].public);
        if let Some((p, n)) = found {
            press::secret_out(w, ctx, p, n as usize, None);
            let (back, r) = { let g = &w.climate.disasters[i]; (0.6 * g.stolen, worst(g).map_or(w.country(c).capital, |s| s.region)) };
            let co = w.country_mut(c);
            if let Some(acc) = co.regions.iter().find(|x| x.id == r).map(|x| x.groups[GroupKind::Entrepreneurs.i()].acc) {
                let got = co.econ.ledger.pay(acc, co.econ.gov, back, Flow::Seizure);
                w.person_mut(p).wealth = (w.person(p).wealth - got).max(0.0);
                let kind = format!("#disaster.{}", w.climate.disasters[i].kind.id());
                report(w, i, "climate.probe_found", 48.0, args! {"who" => E::Person(p), "amount" => whole(tidy(got)), "disaster" => kind});
            }
        } else {
            let g = &w.climate.disasters[i];
            let key = if g.grade < 0.45 { "climate.probe_neglect" } else { "climate.probe_clean" };
            let kind = format!("#disaster.{}", g.kind.id());
            report(w, i, key, 30.0, args! {"disaster" => kind, "who" => responsible(w, c).map_or(E::Country(c), E::Person)});
        }
    }
}
