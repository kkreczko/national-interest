use crate::{act, drive, stat::*, venture::*};
use ni_core::prelude::*;
use EntityRef as E;

struct Q<'a> { w: &'a World, d: &'a GameData, st: &'static Stat, v: Viewer }
fn r1(x: f64) -> f64 { (x * 10.0).round() / 10.0 }
fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }
fn r3(x: f64) -> f64 { (x * 1000.0).round() / 1000.0 }

pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> {
    if !matches!(method, "overview" | "breakthroughs" | "projects" | "races" | "ranking" | "partners") { return None; }
    if w.progress.frontier.is_empty() { return Some(Err("no technology data".into())); }
    let q = Q { w, d: ctx.data, st: crate::stat(ctx.data), v };
    let c = p["country"].as_str().and_then(|k| ctx.data.find_country(k)).or_else(|| p["country"].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16))).or(v.country);
    if method == "races" { return Some(Ok(q.races(c))); }
    if method == "ranking" { return Some(Ok(q.ranking(c, p["limit"].as_u64().unwrap_or(q.st.r.query.ranking_shown) as usize))); }
    let Some(c) = c else { return Some(Err("choose a country".into())) };
    Some(match method {
        "overview" => Ok(q.overview(c)),
        "breakthroughs" => Ok(q.breakthroughs(c)),
        "projects" => Ok(q.projects(c)),
        _ => p["field"].as_str().and_then(field).map(|f| q.partners(c, f)).ok_or("choose a field".into()),
    })
}

impl Q<'_> {
    fn t(&self, k: &str) -> String { self.d.text(&self.w.settings.lang, k).to_string() }
    fn name(&self, c: CountryId) -> String { self.w.name(self.d, E::Country(c), &self.w.settings.lang) }
    fn country(&self, c: CountryId) -> Value { json!({"id": c.0, "iso3": self.w.country(c).iso3, "name": self.name(c)}) }
    fn intel(&self, c: CountryId) -> f64 { if self.v.sees(c) { 1.0 } else { self.v.country.and_then(|m| self.w.country(m).services.intel.get(c.i()).copied()).unwrap_or(self.st.r.query.intel_none) as f64 } }
    fn knows(&self, c: CountryId, secret: bool) -> bool { !secret || self.intel(c) > self.st.r.query.knows }
    fn lock(&self, c: CountryId, id: &str, mega: bool) -> Option<String> {
        let (k, what, n) = obstacle(self.w, self.d, c, id, mega)?;
        Some(self.w.render(self.d, &self.w.settings.lang, &format!("why.tech.lock_{k}"), &args! {"what" => format!("#{what}"), "n" => n as i64}))
    }
    fn holds(&self, c: CountryId, b: &Break) -> bool { self.w.country(c).tech.done.get(&b.id).is_some_and(|when| self.v.sees(c) || !b.secret || b.id.ends_with("_bomb") || *when < self.w.settings.start || self.intel(c) > self.st.r.query.holds) }
    fn year(&self, c: CountryId, f: usize) -> f64 {
        let x = self.w.country(c).tech.year(TECH_FIELDS[f]);
        if self.v.sees(c) || !MILITARY.contains(&f) { return r1(x); }
        let k = if self.intel(c) > self.st.r.query.knows { 1.0 } else { self.st.r.query.year_blur };
        (x / k).round() * k
    }
    fn venture(&self, c: CountryId, v: &Venture) -> Value {
        let k = drive::deflator(self.w.country(c));
        let own = self.v.sees(c);
        let left = terms(self.st, &v.what, v.mega).zip(bill(self.w, self.d, c, &v.what, v.mega)).map_or(0.0, |(t, (_, months))| {
            let full = v.cost * hurdle(&self.st.r.venture, lead(self.w.country(c), &t.3));
            let helped = 1.0 - v.partners.iter().map(|p| p.1).sum::<f64>().min(self.st.r.venture.help_most);
            (1.0 - v.progress) * (full * helped / (v.budget * self.w.country(c).econ.m.gdp_real / 12.0).max(1e-9)).max(months)
        });
        let blur = |x: f64| if own { r3(x) } else { (x * self.st.r.query.blur).round() / self.st.r.query.blur };
        json!({
            "id": v.what, "kind": if v.mega { "project" } else { "program" }, "name": self.t(&format!("tech.{}.{}", if v.mega { "mega" } else { "break" }, v.what)), "about": self.t(&format!("tech.{}.{}.about", if v.mega { "mega" } else { "break" }, v.what)),
            "since": v.since.0, "progress": blur(v.progress), "budget": if own { json!(v.budget) } else { Value::Null }, "monthly": if own { json!(v.monthly) } else { Value::Null }, "spent": if own { json!(v.spent * k) } else { Value::Null }, "cost": if own { json!(v.cost * k) } else { Value::Null },
            "months_left": if own { json!(left.ceil()) } else { Value::Null }, "setbacks": v.setbacks, "secret": v.secret,
            "chance": if own { json!(r2(odds(self.w, self.d, c, &v.what, v.mega, v.setbacks))) } else { Value::Null }, "margin": terms(self.st, &v.what, v.mega).map(|t| r1(lead(self.w.country(c), &t.3))),
            "partners": v.partners.iter().map(|p| json!({"country": self.country(p.0), "share": r2(p.1)})).collect::<Vec<_>>(),
        })
    }
    fn overview(&self, c: CountryId) -> Value {
        let (w, x, t) = (self.w, self.w.country(c), &self.w.country(c).tech);
        let labs = drive::labs(self.st, self.d, x);
        let own = self.v.sees(c);
        let sum: f64 = labs.field.iter().sum::<f64>().max(1e-9);
        let ways = drive::Ways::build(w, self.d);
        let all = drive::table(w);
        let fields: Vec<Value> = TECH_FIELDS.iter().enumerate().map(|(f, k)| {
            let p = w.late().country(c).tech.pace.get(*k).copied().unwrap_or([0.0; 3]);
            let front = w.progress.frontier.get(*k).copied().unwrap_or(0.0);
            let source = if own { ways.source(w, &all, c, f).1 } else { None };
            json!({
                "id": k, "name": self.t(&format!("tech.field.{k}")), "about": self.t(&format!("tech.field.{k}.about")), "military": MILITARY.contains(&f),
                "year": self.year(c, f), "frontier": r1(front), "gap": r1(front - self.year(c, f)).max(0.0), "leader": w.progress.leader.get(*k).map(|l| self.country(*l)),
                "focus": if own { json!(r3(t.focus.get(*k).copied().unwrap_or(0.0))) } else { Value::Null }, "funds": if own { json!(r3(labs.field[f] / sum)) } else { Value::Null },
                "pace": if own { json!({"public": r2(p[0]), "firms": r2(p[1]), "abroad": r2(p[2]), "all": r2(p.iter().sum())}) } else { Value::Null },
                "source": source.map(|s| self.country(s)),
            })
        }).collect();
        let place = w.progress.ranking.iter().position(|r| r.0 == c);
        let price = crate::start::price(self.st, &self.d.countries[c.i()]) * drive::deflator(x);
        let effects: Vec<Value> = t.effects.iter().filter(|(k, v)| (**v - 1.0).abs() > self.st.r.query.effect_shown && (own || !k.starts_with("military."))).map(|(k, v)| json!({"id": k, "name": self.label(k), "value": r3(*v)})).collect();
        json!({
            "country": self.country(c), "fields": fields, "rank": place.map(|p| p + 1), "score": place.map(|p| r1(w.progress.ranking[p].1)), "prestige": r2(t.prestige), "average": r1(crate::start::average(x)),
            "world": r1(w.progress.frontier.values().sum::<f64>() / N as f64),
            "funding": if own { json!({"public": labs.public * price, "firms": labs.firms * price, "army": labs.army * price, "policy": x.policy(self.st.p.research), "gdp": x.econ.m.gdp}) } else { Value::Null },
            "talent": r2(labs.minds), "institutions": r2(labs.state), "openness": r2(labs.open), "effects": effects, "strategies": act::STRATEGIES,
            "licences": if own { json!(t.licences.iter().map(|l| json!({"from": self.country(l.from), "field": l.field, "name": self.t(&format!("tech.field.{}", l.field)), "until": l.until.0, "monthly": l.monthly * x.econ.m.fx})).collect::<Vec<_>>()) } else { json!([]) },
            "given": if own { json!(w.countries.iter().flat_map(|o| o.tech.licences.iter().filter(|l| l.from == c).map(|l| json!({"to": self.country(o.id), "field": l.field, "name": self.t(&format!("tech.field.{}", l.field)), "until": l.until.0, "monthly": l.monthly * x.econ.m.fx}))).collect::<Vec<_>>()) } else { json!([]) },
            "stolen": if own { json!(t.spying.iter().map(|h| json!({"from": self.country(h.from), "field": h.field, "name": self.t(&format!("tech.field.{}", h.field)), "until": h.until.0, "months": r1(h.gained * 12.0)})).collect::<Vec<_>>()) } else { json!([]) },
            "controls": t.controls.iter().map(|k| json!({"country": self.country(k.country), "level": r2(k.level)})).collect::<Vec<_>>(),
            "controlled_by": w.countries.iter().flat_map(|o| o.tech.controls.iter().filter(|k| k.country == c).map(|k| json!({"country": self.country(o.id), "level": r2(k.level)}))).collect::<Vec<_>>(),
            "ventures": t.ventures.iter().filter(|v| self.knows(c, v.secret)).map(|v| self.venture(c, v)).collect::<Vec<_>>(),
        })
    }
    fn label(&self, k: &str) -> String { match k.strip_prefix("industry.") { Some(i) => self.t(&format!("industry.{i}")), None => self.t(&format!("tech.effect.{k}")) } }
    fn effects(&self, e: &[(String, f64)]) -> Vec<Value> { e.iter().map(|(k, v)| json!({"id": k, "name": self.label(k), "change": v})).collect() }
    fn needs(&self, c: CountryId, needs: &[(usize, f64)]) -> Vec<Value> { needs.iter().map(|(f, y)| json!({"field": TECH_FIELDS[*f], "name": self.t(&format!("tech.field.{}", TECH_FIELDS[*f])), "year": y, "have": self.year(c, *f)})).collect() }
    fn breakthroughs(&self, c: CountryId) -> Value {
        let (w, t) = (self.w, &self.w.country(c).tech);
        let k = drive::deflator(w.country(c));
        let list: Vec<Value> = self.st.breaks.iter().filter_map(|b| {
            let first = w.progress.firsts.get(&b.id);
            let mine = t.done.get(&b.id).filter(|_| self.holds(c, b));
            let run = t.ventures.iter().find(|v| !v.mega && v.what == b.id && self.knows(c, v.secret));
            let margin = lead(w.country(c), &b.needs);
            let stage = if mine.is_some() { "done" } else if run.is_some() { "running" } else if obstacle(w, self.d, c, &b.id, false).is_none() { "ready" } else { "locked" };
            if stage == "locked" && first.is_none() && margin < self.st.r.query.locked_far { return None; }
            let (cost, months) = bill(w, self.d, c, &b.id, false)?;
            Some(json!({
                "id": b.id, "name": self.t(&format!("tech.break.{}", b.id)), "about": self.t(&format!("tech.break.{}.about", b.id)), "year": b.year, "stage": stage, "date": mine.map(|d| d.0), "kind": b.kind, "secret": b.secret,
                "first": first.map(|f| json!({"country": self.country(f.country), "date": f.date.0})), "holders": w.countries.iter().filter(|o| self.holds(o.id, b)).count(),
                "needs": self.needs(c, &b.needs), "after": b.after.iter().map(|a| json!({"id": a, "name": self.t(&format!("tech.break.{a}")), "done": t.has(a)})).collect::<Vec<_>>(),
                "margin": r1(margin), "cost": cost * hurdle(&self.st.r.venture, margin) * k, "months": months, "chance": r2(odds(w, self.d, c, &b.id, false, 0)), "suggested": (cost * hurdle(&self.st.r.venture, margin) / months * 12.0 / w.country(c).econ.m.gdp_real.max(1e-9)).max(self.st.r.forms.bounds("program", "budget")[0]),
                "effects": self.effects(&b.effects), "prestige": b.prestige, "race": self.st.race_of(&b.id).map(|r| r.id.clone()), "why": if stage == "locked" { json!(self.lock(c, &b.id, false)) } else { Value::Null },
            }))
        }).collect();
        json!({"country": self.country(c), "list": list, "early": self.st.r.venture.early, "max_budget": self.st.r.forms.most("program", "budget")})
    }
    fn projects(&self, c: CountryId) -> Value {
        let (w, t) = (self.w, &self.w.country(c).tech);
        let k = drive::deflator(w.country(c));
        let list: Vec<Value> = self.st.megas.iter().filter_map(|m| {
            let margin = lead(w.country(c), &m.needs);
            let stage = if t.built.contains_key(&m.id) { "done" } else if t.ventures.iter().any(|v| v.mega && v.what == m.id) { "running" } else if obstacle(w, self.d, c, &m.id, true).is_none() { "ready" } else { "locked" };
            let (cost, months) = bill(w, self.d, c, &m.id, true)?;
            Some(json!({
                "id": m.id, "name": self.t(&format!("tech.mega.{}", m.id)), "about": self.t(&format!("tech.mega.{}.about", m.id)), "stage": stage, "date": t.built.get(&m.id).map(|d| d.0), "needs": self.needs(c, &m.needs), "margin": r1(margin),
                "cost": cost * hurdle(&self.st.r.venture, margin) * k, "months": months, "risk": m.risk, "suggested": (cost * hurdle(&self.st.r.venture, margin) / months * 12.0 / w.country(c).econ.m.gdp_real.max(1e-9)).max(self.st.r.forms.bounds("program", "budget")[0]),
                "boost": m.boost.iter().map(|(f, x)| json!({"field": TECH_FIELDS[*f], "name": self.t(&format!("tech.field.{}", TECH_FIELDS[*f])), "years": x})).collect::<Vec<_>>(), "effects": self.effects(&m.effects), "prestige": m.prestige,
                "why": if stage == "locked" { json!(self.lock(c, &m.id, true)) } else { Value::Null },
            }))
        }).collect();
        json!({"country": self.country(c), "list": list, "running": t.ventures.iter().filter(|v| self.knows(c, v.secret)).map(|v| self.venture(c, v)).collect::<Vec<_>>(), "limit": self.st.r.act.ventures_most})
    }
    fn races(&self, me: Option<CountryId>) -> Value {
        let w = self.w;
        let list: Vec<Value> = self.st.races.iter().filter(|r| r.opens <= w.date.year()).map(|r| {
            let won = w.progress.races.get(&r.id);
            let goal = r.stages.iter().find(|s| !w.progress.firsts.contains_key(*s));
            let mut runners: Vec<(f64, Value)> = vec![];
            for c in &w.countries {
                let done = r.stages.iter().filter(|s| self.st.find(s).is_some_and(|b| self.holds(c.id, b))).count();
                let Some(b) = goal.and_then(|g| self.st.find(g)) else { if done == r.stages.len() { runners.push((done as f64, json!({"country": self.country(c.id), "done": done, "firsts": self.firsts(r, c.id)}))); } continue };
                let run = c.tech.ventures.iter().find(|v| !v.mega && v.what == b.id && self.knows(c.id, v.secret));
                let margin = lead(c, &b.needs);
                if run.is_none() && margin < self.st.r.query.runner_far && Some(c.id) != me { continue; }
                let own = b.needs.iter().map(|(f, _)| c.tech.pace.get(TECH_FIELDS[*f]).map_or(0.0, |p| p[0] + p[1])).sum::<f64>() / b.needs.len().max(1) as f64;
                let near = 1.0 + (margin / self.st.r.query.near[0]).clamp(self.st.r.query.near[1], self.st.r.query.near[2]) + self.st.r.query.near[3] * own;
                let p = run.map_or(0.0, |v| v.progress);
                let shown = if self.v.sees(c.id) { r2(p) } else { (p * self.st.r.query.blur).round() / self.st.r.query.blur };
                runners.push((done as f64 * self.st.r.query.place[0] + p * self.st.r.query.place[1] + near, json!({"country": self.country(c.id), "done": done, "firsts": self.firsts(r, c.id), "running": run.is_some(), "progress": shown, "margin": if self.v.sees(c.id) || !b.secret { json!(r1(margin)) } else { json!(margin.round()) }})));
            }
            runners.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mine = me.and_then(|m| runners.iter().position(|x| x.1["country"]["id"] == json!(m.0))).filter(|i| *i >= self.st.r.query.runners).map(|i| runners[i].clone());
            runners.truncate(self.st.r.query.runners);
            runners.extend(mine);
            let bar = me.zip(goal).map(|(m, g)| if w.country(m).tech.ventures.iter().any(|v| !v.mega && v.what == *g) { Some(String::new()) } else { self.lock(m, g, false) });
            json!({
                "id": r.id, "name": self.t(&format!("tech.race.{}", r.id)), "goal": goal, "goal_name": goal.map(|g| self.t(&format!("tech.break.{g}"))), "winner": won.map(|x| json!({"country": self.country(x.country), "date": x.date.0})),
                "stages": r.stages.iter().map(|s| json!({"id": s, "name": self.t(&format!("tech.break.{s}")), "first": w.progress.firsts.get(s).map(|x| json!({"country": self.country(x.country), "date": x.date.0}))})).collect::<Vec<_>>(),
                "can_join": matches!(bar, Some(None)), "why": bar.flatten().filter(|b| !b.is_empty()), "runners": runners.into_iter().map(|x| x.1).collect::<Vec<_>>(), "prestige": r.stages.iter().filter_map(|s| self.st.find(s)).map(|b| b.prestige).sum::<f64>(),
            })
        }).collect();
        json!({"list": list})
    }
    fn firsts(&self, r: &Race, c: CountryId) -> usize { r.stages.iter().filter(|s| self.w.progress.firsts.get(*s).is_some_and(|f| f.country == c)).count() }
    fn ranking(&self, me: Option<CountryId>, limit: usize) -> Value {
        let list: Vec<Value> = self.w.progress.ranking.iter().enumerate().filter(|(i, r)| *i < limit || Some(r.0) == me).map(|(i, r)| {
            let leads: Vec<&str> = TECH_FIELDS.into_iter().filter(|k| self.w.progress.leader.get(*k) == Some(&r.0)).collect();
            json!({"place": i + 1, "country": self.country(r.0), "score": r1(r.1), "average": r1(crate::start::average(self.w.country(r.0))), "leads": leads, "firsts": self.w.progress.firsts.values().filter(|f| f.country == r.0).count()})
        }).collect();
        json!({"list": list})
    }
    fn partners(&self, c: CountryId, f: usize) -> Value {
        let (w, k) = (self.w, TECH_FIELDS[f]);
        let ways = drive::Ways::build(w, self.d);
        let mine = w.country(c).tech.year(k);
        let mut list: Vec<(f64, Value)> = w.country_ids().filter(|o| *o != c).map(|o| {
            let gap = w.country(o).tech.year(k) - mine;
            (gap, json!({"country": self.country(o), "year": self.year(o, f), "gap": r1(self.year(o, f) - mine), "access": r2(ways.channel(f, c, o)), "sells": gap > self.st.r.act.gap_least && act::agrees_license(w, self.st, o, c, f), "fee": act::fee(w, self.st, o, c, f) * w.country(c).econ.m.fx}))
        }).collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        json!({"field": k, "list": list.into_iter().take(self.st.r.query.partners_shown).map(|x| x.1).collect::<Vec<_>>()})
    }
}
