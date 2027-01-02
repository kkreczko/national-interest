use super::{briefing::{Reader, full}, turn::middle};
use crate::{game::{Game, Mode}, office};
use ni_core::prelude::*;
use ni_politics::{goals, government, laws::format_value, mandate, tenure};

fn part(from: f64, now: f64, to: f64) -> f64 { if (to - from).abs() < 1e-12 { 1.0 } else { ((now - from) / (to - from)).clamp(0.0, 1.0) + 0.0 } }

struct Table<'a> { r: Reader<'a>, rival: Option<Vec<u8>> }
impl Table<'_> {
    fn pull(&self, to: Option<u8>) -> Value {
        let (e, c) = (self.r.e(), self.r.c);
        let (w, d, p) = (&e.world, &e.data, &e.world.country(c).politics);
        let Some(i) = to.filter(|i| tenure::runs(p) && p.forming.is_none() && p.governing(*i)) else { return Value::Null };
        let k = &tenure::book(d).w;
        let now = tenure::case(w, d, c, i, self.rival.as_deref()).value;
        json!({"now": now, "met": now + tenure::after_word(p, k, i, true, 1), "missed": now + tenure::after_word(p, k, i, false, 1)})
    }
    fn goal(&self, k: usize, x: &Pledge, brief: bool) -> Value {
        let (e, c, lang) = (self.r.e(), self.r.c, self.r.desk.lang);
        let (w, d, co) = (&e.world, &e.data, e.world.country(c));
        let (gone, left) = (w.date.months_since(x.made).max(0), x.due.months_since(w.date).max(0));
        let time = f64::from(gone) / f64::from((gone + left).max(1));
        let mut v = json!({"id": k, "to": x.to.map(|i| json!({"party": EntityRef::Party(c, i), "name": w.name(d, EntityRef::Party(c, i), lang)})), "text": government::pledge_text(w, d, lang, c, &x.what), "made": x.made, "due": x.due, "left": left, "time": time, "kept": x.kept, "pull": if x.kept.is_none() && !brief { self.pull(x.to) } else { Value::Null }});
        let (mut done, mut state, mut heavy, mut topic) = (0.0, "idle", 1.0, String::new());
        match &x.what {
            PledgeKind::Figure { figure, value, from, weight } => {
                let now = office::figure(e, c, figure);
                let pace = now.filter(|_| gone > 0).map(|n| n + (n - from) / f64::from(gone) * f64::from(left));
                done = now.map_or(0.0, |n| part(*from, n, *value));
                state = if now.is_some_and(|n| goals::met(d, figure, n, *value)) { "there" } else if done + 1e-9 >= time { "on" } else { "late" };
                heavy = *weight;
                topic = figure.clone();
                v["figure"] = json!({"topic": figure, "name": self.r.desk.title(figure), "unit": d.concepts.find(figure).map(|k| k.1.unit.clone()), "from": from, "now": now, "target": value, "pace": pace, "median": if brief { None } else { self.median(figure) }});
            }
            PledgeKind::Law { ops } => {
                let steps: Vec<(f64, Value)> = ops.iter().filter_map(|o| {
                    let LawOp::SetPolicy { policy, value } = o else { return None };
                    let i = d.find_policy(policy)?;
                    let (from, now, def) = (goals::start(co, d, x.made, policy)?, co.enacted(d, i), &d.policies[i.i()]);
                    let say = |y: f64| format_value(d, lang, def, y);
                    Some((part(from, now, *value), json!({"topic": format!("policy.{policy}"), "name": self.r.desk.title(&format!("policy.{policy}")), "from": say(from), "now": say(now), "target": say(*value)})))
                }).collect();
                done = if steps.is_empty() { 0.0 } else { steps.iter().map(|s| s.0).sum::<f64>() / steps.len() as f64 };
                topic = steps.first().and_then(|s| s.1["topic"].as_str()).unwrap_or_default().into();
                v["points"] = json!(steps.into_iter().map(|s| s.1).collect::<Vec<_>>());
                let bill = co.politics.bills.iter().find(|b| b.stage == BillStage::Debate && matches!(mandate::bearing(co, d, ops, &b.ops), Some(mandate::Bearing::Keeps)));
                state = if bill.is_some() { "bill" } else if done > 0.0 { "part" } else { "idle" };
                v["bill"] = json!(bill.map(|b| json!({"id": b.id, "title": b.title, "vote_on": b.vote_on})));
                if x.kept.is_none() && bill.is_none() && !brief { v["law"] = self.r.law(ops.clone()); }
            }
            _ => {}
        }
        if x.kept == Some(true) { done = 1.0; }
        v["done"] = json!(done);
        v["state"] = json!(match x.kept { Some(true) => "kept", Some(false) => "broken", None => state });
        v["stake"] = if x.to.is_none() { json!({"met": government::stake(true) * heavy, "missed": government::stake(false) * heavy}) } else { Value::Null };
        if x.kept.is_none() && !topic.is_empty() && !brief {
            v["topic"] = json!(topic);
            v["movers"] = json!(self.r.movers(&topic));
            v["moves"] = json!(self.r.moves(&topic));
        }
        v
    }
    fn median(&self, topic: &str) -> Option<f64> {
        let mut all: Vec<f64> = full(self.r.e()).into_iter().filter_map(|c| office::figure(self.r.e(), c, topic)).collect();
        (!all.is_empty()).then(|| middle(&mut all))
    }
}

pub fn read(g: &Game, v: Viewer, c: CountryId, lang: &str, brief: bool) -> Value {
    if g.meta.mode != Mode::Play { return json!({"goals": [], "figures": [], "programme": []}); }
    let (w, d) = (&g.engine.world, &g.engine.data);
    let p = &w.country(c).politics;
    let t = Table { r: Reader::new(g, v, c, lang), rival: if tenure::runs(p) && p.forming.is_none() { tenure::rival(p, &tenure::book(d).w).map(|x| x.1) } else { None } };
    let mut list: Vec<(usize, &Pledge)> = p.pledges.iter().enumerate().filter(|x| x.1.who.is_none() && matches!(x.1.what, PledgeKind::Law { .. } | PledgeKind::Figure { .. })).collect();
    list.sort_by_key(|(k, x)| (x.kept.is_some(), x.due, *k));
    let goals: Vec<Value> = list.into_iter().map(|(k, x)| t.goal(k, x, brief)).collect();
    let mut out = json!({"date": w.date, "money": t.r.desk.money(c), "goals": goals});
    if brief { return out; }
    let taken = |topic: &str| p.pledges.iter().any(|x| x.kept.is_none() && matches!(&x.what, PledgeKind::Figure { figure, .. } if figure == topic));
    let lead = ni_politics::lead(p);
    out["priorities"] = json!(p.cabinet.priorities);
    out["since"] = json!(p.government.since);
    out["ends"] = json!(goals::ends(p, w.date));
    out["open"] = json!({"voters": goals::waiting(p, None), "most": government::Vow::nation(d).open});
    out["figures"] = json!(goals::FIGURES.iter().filter(|k| !taken(k)).filter_map(|k| { let (now, usual) = (office::figure(&g.engine, c, k)?, goals::spread(w, &g.engine.ctx(), k)); (usual > 0.0).then_some(())?; Some(json!({"topic": k, "name": t.r.desk.title(k)?, "unit": d.concepts.find(k)?.1.unit, "falls": goals::falls(d, k), "now": now, "median": t.median(k), "spread": usual})) }).collect::<Vec<_>>());
    out["programme"] = json!(p.government.coalition.iter().copied().chain(p.tenure.backers.keys().copied()).map(|i| json!({"party": EntityRef::Party(c, i), "name": w.name(d, EntityRef::Party(c, i), lang), "lead": lead == Some(i), "points": goals::offers(w, d, c, i).into_iter().map(|ops| t.r.law(ops)).collect::<Vec<_>>()})).collect::<Vec<_>>());
    out
}
