use crate::honest::{pay, policy};
use ni_core::prelude::*;
use std::borrow::Cow;
use ni_people::{make::clamp01, ops::public_event};
use EntityRef as E;

pub const STAFFED: usize = 6;
fn raw(r: &BureauRules) -> f64 { let x = (r.leave + r.quit) * r.school / 12.0; x / (1.0 + x) }

pub fn purse(c: &Country, d: &GameData, k: usize) -> f64 { policy(c, d, if matches!(k, POLICE | COURTS) { "spend_police" } else { "spend_administration" }) }
pub fn merit(c: &Country, d: &GameData) -> f64 { policy(c, d, "merit_service") }
fn paid(c: &Country) -> f64 { let f = c.econ.x.funding; if f > 0.0 { f.min(1.0) } else { 1.0 } }

pub fn setup(c: &mut Country, d: &GameData) {
    let r = bureau_rules(d);
    let people = c.population();
    let rows = Bureaus::staff_of(d, &c.iso3) * people;
    let wage = c.econ.m.wage;
    let p = pay(c, d);
    let digital = c.politics.delivery.digital;
    let union = policy(c, d, "union_rights");
    let anchors = [("people", people), ("merit_hire", merit(c, d)), ("wage_pay", p), ("tools", digital), ("education", c.society.education), ("union", union), ("money_office", policy(c, d, "spend_administration").max(1e-4)), ("money_order", policy(c, d, "spend_police").max(1e-4)), ("idle", c.econ.m.unemployment.max(r.idle_least))];
    let b = &mut c.bureaus;
    b.start.extend(anchors.map(|(k, v)| (k.to_string(), v)));
    (b.pay, b.hope, b.wage) = (p, p, wage);
    for k in 0..STAFFED {
        let x = &mut b.desks[k];
        x.staff = rows * r.share[k];
        x.posts = x.staff / (1.0 - r.vacant);
        x.green = raw(r);
        x.talent = 1.0;
        x.work = 1.0;
        x.able = b.able0;
    }
    for k in 0..STAFFED { b.start.insert(format!("posts_{}", DESKS[k]), b.desks[k].posts); }
    b.staffed = true;
}

pub fn shown<'a>(c: &'a Country, d: &GameData) -> Cow<'a, Bureaus> {
    let r = bureau_rules(d);
    let old = (11.0f64 / 12.0).powi(c.bureaus.months.min(600) as i32);
    if c.bureaus.staffed && old < r.shown_rest { return Cow::Borrowed(&c.bureaus); }
    let mut b = if c.bureaus.staffed { c.bureaus.clone() } else {
        let mut x = c.clone();
        setup(&mut x, d);
        let taken = crate::honest::takings(&x.bureaus, r);
        for (x, v) in x.bureaus.desks.iter_mut().zip(taken) { x.taken = v; }
        x.bureaus.graft = taken.iter().sum();
        x.bureaus
    };
    for k in 0..STAFFED {
        let staff = b.at(&format!("posts_{}", DESKS[k])) * (1.0 - r.vacant);
        let away = staff * (r.leave + r.quit) / 12.0;
        let into = ((staff / (1.0 - r.vacant) - staff + away) * (1.0 - (-r.fill / 12.0).exp())).min(staff * r.rush / 12.0);
        b.desks[k].left += 12.0 * away * old;
        b.desks[k].hired += 12.0 * into * old;
    }
    Cow::Owned(b)
}

pub fn parts(c: &Country, d: &GameData, k: usize) -> Vec<(&'static str, f64)> {
    let r = bureau_rules(d);
    let b = &c.bureaus;
    if !b.staffed || k >= STAFFED { return vec![]; }
    let x = &b.desks[k];
    let grown = c.population() / b.at("people").max(1e-9);
    let hands = x.staff / (b.at(&format!("posts_{}", DESKS[k])) * (1.0 - r.vacant) * grown).max(1e-9);
    vec![
        ("hands", r.hands * hands.max(r.least).ln()), ("craft", ((1.0 - r.raw * x.green) / (1.0 - r.raw * raw(r))).max(r.least).ln()), ("talent", x.talent.max(r.least).ln()),
        ("tools", r.tools * (c.politics.delivery.digital - b.at("tools"))), ("chiefs", (1.0 - r.chiefs * x.swap).ln()), ("mood", (1.0 - (r.slow * b.strain.min(1.0) + b.strike).min(r.idle_most)).ln()),
    ]
}

pub fn gap(b: &Bureaus, r: &BureauRules) -> [f64; 2] {
    let usual = (r.gap[0] + r.gap[1] * (1.0 - b.able0)).clamp(r.gap_span[0], r.gap_span[1]);
    let now = logistic(logit(usual) - r.gap[2] * (logit(b.desks[TAX].able.max(r.able_least)) - logit(b.able0)) - r.gap[3] * (logit(b.desks[TAX].honest) - logit(b.desks[TAX].root)));
    [usual, now]
}

pub fn month(w: &mut World, d: &GameData, c: CountryId) {
    let r = bureau_rules(d);
    let now = w.date;
    if !w.country(c).bureaus.staffed { setup(w.country_mut(c), d); }
    let co = w.country_mut(c);
    freeze(co, d, now);
    let (offer, start, idle, good, union) = (pay(co, d), co.bureaus.at("wage_pay").max(r.least), co.econ.m.unemployment.max(r.idle_least), merit(co, d), policy(co, d, "union_rights"));
    let people = co.population() / co.bureaus.at("people").max(1e-9);
    let funded = paid(co);
    let money: [f64; STAFFED] = std::array::from_fn(|k| purse(co, d, k) * funded / co.bureaus.at(if matches!(k, POLICE | COURTS) { "money_order" } else { "money_office" }).max(1e-6));
    let schooled = co.society.education - co.bureaus.at("education");
    let b = &mut co.bureaus;
    let (first, was) = (b.at("idle"), b.at("merit_hire"));
    b.pay = offer;
    b.hope += (offer - b.hope) / r.habit;
    let used = b.start.get("merit_used").copied().unwrap_or(was);
    b.start.insert("merit_used".into(), used + (good - used) / r.habit);
    let behind = (offer / b.hope.max(r.least)).ln();
    let slack = (idle / first).clamp(r.slack_span[0], r.slack_span[1]).powf(r.slack);
    let quit = (r.quit * (-r.quit_pay * behind).exp() / slack + r.quit_sour * b.strain.min(r.sour_most)) / 12.0;
    let reach = r.fill * (r.fill_pay * (offer / start).max(r.pay_least).ln()).exp() * slack / 12.0;
    let fresh = (1.0 + r.talent_pay * (offer / start).max(r.pay_least).ln() + r.talent_merit * (good - was) + r.talent_school * schooled).clamp(r.fresh_span[0], r.fresh_span[1]);
    let mut empty = 0.0;
    for k in 0..STAFFED {
        let x = &mut b.desks[k];
        let goal = b.start.get(&format!("posts_{}", DESKS[k])).copied().unwrap_or(x.posts) * people * money[k].max(r.least).powf(r.posts);
        x.posts += (goal - x.posts) / r.plan;
        let old = x.staff * r.leave / 12.0;
        let away = x.staff * quit;
        let cut = (x.staff - old - away - x.posts).max(0.0) * r.shed / 12.0;
        let open = (x.posts - x.staff + old + away).max(0.0);
        let into = (open * (1.0 - (-reach).exp())).min(x.staff * r.rush / 12.0);
        let left = x.staff - old - away - cut;
        let stay = (x.talent * x.staff - old * x.talent - cut * x.talent - away * (x.talent + r.best * (-behind).max(0.0))) / left.max(1e-9);
        let raw = (x.green * x.staff * (1.0 - 1.0 / r.school) * (1.0 - r.leave / 12.0 - quit)).max(0.0);
        x.staff = left + into;
        x.talent = ((stay * left + fresh * into) / x.staff.max(1e-9)).clamp(r.talent_span[0], r.talent_span[1]);
        x.green = ((raw + into) / x.staff.max(1e-9)).clamp(0.0, 1.0);
        x.swap -= x.swap / r.settle_in;
        x.left += (12.0 * (old + away + cut) - x.left) / 12.0;
        x.hired += (12.0 * into - x.hired) / 12.0;
        empty += (1.0 - x.staff / x.posts.max(1e-9)).max(0.0) / STAFFED as f64;
    }
    let sore = (-behind).max(0.0) * r.grudge + (empty - r.vacant).max(0.0) * r.overwork + (used - good).max(0.0) * r.attack;
    b.strain = (b.strain + (sore - b.strain * r.calm) / 12.0).clamp(0.0, r.strain_most);
    if b.strike > 0.0 { b.strike = if b.strike < r.strike_end { 0.0 } else { b.strike * r.strike[2] }; }
    let walk = b.strain > r.strike[0] && b.strike <= 0.0 && b.told.get("strike").is_none_or(|x| now.months_since(*x) >= r.told_months);
    if walk { b.strike = r.strike[1] * (r.strike_union[0] + r.strike_union[1] * union) * b.strain.min(r.sour_most); b.strikes += 1; b.strain *= r.strike_vent; }
    let struck = b.strike;
    let skill = |k: usize| parts(co, d, k).iter().filter(|x| x.0 != "hands").map(|x| x.1).sum::<f64>();
    let (guard, bench) = (r.guard * skill(POLICE), skill(COURTS));
    let work: [f64; STAFFED] = std::array::from_fn(|k| parts(co, d, k).iter().map(|x| x.1).sum::<f64>());
    let b = &mut co.bureaus;
    (b.guard, b.bench) = (guard, bench);
    for k in 0..STAFFED { let x = &mut b.desks[k]; x.work = work[k].exp(); x.able = logistic(logit(b.able0) + r.craft * work[k]); }
    let all: f64 = r.weight[..STAFFED].iter().sum();
    b.able = (0..STAFFED).map(|k| r.weight[k] * b.desks[k].able).sum::<f64>() / all;
    b.desks[TENDERS].able = b.desks[MINISTRIES].able;
    let [usual, gap] = gap(&co.bureaus, r);
    let k = (1.0 - gap) / (1.0 - usual);
    let b = &mut co.bureaus;
    let step = k / if b.collect > 0.0 { b.collect } else { 1.0 };
    b.collect = k;
    co.econ.x.tax_effort *= step;
    if co.econ.x.fiscal.effort0 > 0.0 { co.econ.x.fiscal.effort0 *= step; }
    if walk && union > r.union_least { tell(w, r, c, "strike", r.loud_strike, struck); }
    turnover(w, d, c);
}

fn freeze(co: &mut Country, d: &GameData, now: Date) {
    let r = bureau_rules(d);
    let wage = co.econ.m.wage;
    let b = &mut co.bureaus;
    let rise = (wage / b.wage.max(1e-12)).clamp(r.wage_span[0], r.wage_span[1]);
    b.wage = wage;
    if b.freeze.is_none_or(|x| x <= now) { b.freeze = None; return; }
    let p = d.policy("public_wages").i();
    co.policies[p] = (co.policies[p] / rise.max(1.0)).max(d.policies[p].min);
}

pub fn tell(w: &mut World, r: &BureauRules, c: CountryId, key: &str, loud: f64, share: f64) {
    let now = w.date;
    w.country_mut(c).bureaus.told.insert(key.into(), now);
    let cause = w.cause(None, &format!("cause.state.{key}"), args! {"country" => E::Country(c)}, false);
    public_event(w, &[c], &format!("state.{key}"), loud, args! {"country" => E::Country(c), "share" => (share * 100.0).round()}, &[E::Country(c)], Some(cause));
    if key == "strike" { w.country_mut(c).society.strikes = clamp01(w.country(c).society.strikes + r.strike_spread * share); }
}

fn turnover(w: &mut World, d: &GameData, c: CountryId) {
    let r = bureau_rules(d);
    let today = w.date;
    let g = &w.country(c).politics.government;
    let now = (g.since, g.coalition.first().copied());
    let co = w.country_mut(c);
    let old = co.bureaus.rule.replace(now);
    let Some(old) = old.filter(|x| x.0 != now.0) else { return };
    let share = (1.0 - merit(co, d)) * if old.1 != now.1 || now.1.is_none() { r.spoils[0] } else { r.spoils[1] };
    for x in &mut co.bureaus.desks { x.swap = (x.swap + share).min(1.0); x.talent -= r.spoils[2] * share; }
    if share > r.spoils_loud && co.bureaus.told.get("spoils").is_none_or(|x| today.months_since(*x) >= r.told_months) { tell(w, r, c, "spoils", r.loud_spoils, share); }
}

pub fn permit(c: &Country, r: &BureauRules) -> [f64; 2] { let usual = r.permit[0] + r.permit[1] * (1.0 - c.bureaus.able0); [usual, usual / c.bureaus.work(REGIONS).max(r.work_least)] }
pub fn wages(c: &Country, d: &GameData) -> f64 { policy(c, d, "public_wages") }
pub fn ability(c: &Country, d: &GameData, k: usize) -> f64 { logistic(logit(c.bureaus.able0) + bureau_rules(d).craft * parts(c, d, k).iter().map(|x| x.1).sum::<f64>()) }

pub fn purge(b: &mut Bureaus, r: &BureauRules, k: usize, share: f64, clean: bool, good: f64, aim: f64) {
    let x = &mut b.desks[k];
    let out = share * x.staff;
    x.staff -= out;
    x.left += out;
    let ease = logistic(aim + if clean { r.fresh * good } else { -r.loyal });
    x.honest += (ease - x.honest) * share;
    x.custom += (ease - x.custom) * share * r.carry;
    if clean { x.talent += r.sift * share * (1.0 - x.talent).max(0.0) } else { x.talent -= r.loyal * r.loyal_loss * share; }
    x.swap = (x.swap + r.purge_swap * share).min(1.0);
    b.strain = (b.strain + r.shock * share / STAFFED as f64 * if clean { r.purge_shock } else { 1.0 }).min(r.strain_most);
}
