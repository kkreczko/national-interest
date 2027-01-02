use crate::{inbox, orders, rules::rules, steer};
use ni_core::{calls::CLASSES, card::CardPart, prelude::*};
use std::collections::BTreeMap;
use EntityRef as E;

pub struct Q<'a> { pub w: &'a World, pub ctx: &'a Ctx<'a>, pub c: CountryId, pub lang: &'a str, pub all: bool }

pub fn lever_name(w: &World, data: &GameData, lang: &str, lever: &str) -> String {
    let (kind, rest) = lever.split_once(':').unwrap_or((lever, ""));
    if kind == "policy" { if let Some(p) = data.find_policy(rest) { let d = &data.policies[p.i()]; return if lang == "pl" { d.name_pl.clone() } else { d.name_en.clone() }; } }
    let head = data.text(lang, &format!("cabinet.lever.{kind}")).to_string();
    let good = |g: GoodId| { let d = &data.goods[g.i()]; if lang == "pl" { d.name_pl.clone() } else { d.name_en.clone() } };
    let word = |s: &str| -> Option<String> {
        if s.is_empty() || s == "*" { return None; }
        if let Some(c) = data.find_country(s) { return Some(w.name(data, E::Country(c), lang)); }
        if let Some(g) = data.find_good(s) { return Some(good(g)); }
        if kind == "contract" { if let Some(g) = s.parse::<u16>().ok().filter(|g| (*g as usize) < data.goods.len()) { return Some(good(GoodId(g))); } }
        if matches!(kind, "talks" | "backing" | "expedition" | "expose") { return s.parse().ok().and_then(|n| w.conflict.get(n)).map(|m| ni_core::model::spelled(&m.name, lang).to_string()); }
        for k in ["office", "treaty", "health", "level", "tech.field", "info_story", "strait"] { let key = format!("{k}.{s}"); if data.has_text(&key) { return Some(data.text(lang, &key).to_string()); } }
        s.parse::<f64>().is_err().then(|| s.replace('_', " "))
    };
    let tail: Vec<String> = if rest.contains(':') && rest.parse::<E>().is_ok() { rest.parse().ok().map(|e| w.name(data, e, lang)).into_iter().collect() } else if kind == "party" { rest.parse::<u8>().ok().and_then(|i| w.countries.iter().find(|c| c.played()).map(|c| w.name(data, E::Party(c.id, i), lang))).into_iter().collect() } else { rest.split(':').filter_map(word).collect() };
    if tail.is_empty() { head } else { format!("{head}: {}", tail.join(", ")) }
}

const FIGURES: [&str; 5] = ["legitimacy", "approval", "stability", "mood", "court_authority"];
fn aim(k: &str) -> String { format!("goalname.{}", if k == "wealth" { "purse" } else { k }) }

impl Q<'_> {
    fn t(&self, key: &str) -> String { self.ctx.data.text(self.lang, key).to_string() }
    fn b(&self) -> &Cabinet { &self.co().politics.cabinet }
    fn co(&self) -> &Country { self.w.country(self.c) }
    fn line(&self, key: &str, args: &Args) -> String { if key.is_empty() { String::new() } else { self.w.render_linked(self.ctx.data, self.lang, key, args) } }
    fn title(&self, k: &Call, linked: bool) -> String {
        let own = format!("{}.title", k.key);
        let key = if !k.title.is_empty() { k.title.clone() } else if self.ctx.data.has_text(&own) { own } else if k.class == "minister" && self.ctx.data.has_text(&k.key) { k.key.clone() } else { format!("call.class.{}.title", k.class) };
        let args = self.told(k);
        if linked { self.line(&key, &args) } else { self.w.render(self.ctx.data, self.lang, &key, &args) }
    }
    fn told(&self, k: &Call) -> Args {
        let mut a = k.args.clone();
        if !k.ops.is_empty() || !k.name.is_empty() { a.insert("law".into(), json!(ni_politics::laws::gist(self.w, self.ctx.data, self.c, self.lang, &k.name, &k.ops))); }
        a
    }
    fn lines(&self, list: &[(String, Args)]) -> Vec<String> { list.iter().map(|(key, a)| { let s = capital(self.line(key, a).trim_start_matches([':', ' '])); if s.ends_with(['.', '!', '?']) { s } else { format!("{s}.") } }).collect() }
    fn short(&self, x: Option<&(String, Args)>) -> Value {
        x.map_or(Value::Null, |(key, a)| { let own = format!("{key}.brief"); let cut = self.ctx.data.has_text(&own); let s = self.line(if cut { &own } else { key }, a); let s = s.trim_start_matches([':', ' ']); json!(capital(if cut { s } else { s.trim_end_matches('.') })) })
    }
    fn brief(&self, k: &Call, offer: bool) -> Value {
        let hangs = if offer { k.why.iter().find(|x| x.0.starts_with("cabinet.says.for.")) } else { None }.or(k.stakes.first());
        json!({"now": self.short(k.now.first().or(k.why.first())), "hangs": self.short(hangs)})
    }
    fn lapse(&self, x: &inbox::Item) -> String {
        if x.handled { return self.t("lapse.handled"); }
        if !x.call.lapse.is_empty() || !x.call.situation { return self.t(&x.call.lapse); }
        match inbox::lean(self.w, self.ctx, self.c, &x.call, true).filter(|r| !r.action.is_empty()) { Some(r) => self.line("lapse.situation.does", &args! {"answer" => self.t(&r.key)}), None => self.t("lapse.situation.none") }
    }
    fn from(&self, k: &Call) -> Value {
        let post = k.who.and_then(|p| self.co().politics.offices.iter().find(|o| o.1 == p)).map(|o| self.t(&format!("office.{}", o.0.id())));
        match k.asks { Some(e) if !matches!(e, E::Person(_)) && Some(e) != Some(E::Country(self.c)) => json!(self.w.name(self.ctx.data, e, self.lang)), _ => post.map_or(Value::Null, |s| json!(s)) }
    }
    fn proposal(&self, m: &Referral) -> Value {
        let figure = crate::figure::of(self.ctx, &m.action, &m.params).map(|f| {
            let name = f.policy.as_deref().map(|p| lever_name(self.w, self.ctx.data, self.lang, &format!("policy:{p}")));
            let now = f.policy.as_deref().and_then(|p| self.ctx.data.find_policy(p)).map(|p| self.co().enacted(self.ctx.data, p));
            json!({"param": f.param, "policy": f.policy, "name": name, "unit": f.unit, "value": f.value, "now": now, "min": f.min, "max": f.max})
        });
        json!({"matter": m.id, "field": m.field, "action": m.action, "params": m.params, "figure": figure})
    }
    fn calm(&self) -> Vec<Value> {
        let b = self.b();
        if !b.council { return vec![]; }
        FIELDS.iter().filter(|(f, _)| b.rein(f) == Rein::Ask && !b.open().any(|m| m.field == *f)).map(|(f, _)| json!({"field": f, "name": self.t(&format!("cabinet.field.{f}")), "who": self.person(steer::holder(self.w, self.c, f))})).collect()
    }
    pub fn worth(&self, v: &BTreeMap<String, f64>) -> Vec<(String, f64)> {
        let (g, rule) = (&self.co().ai.goals, rules(self.ctx.data));
        let mut out: Vec<(String, f64)> = v.iter().filter(|(k, _)| self.all || k.as_str() != "own_interest").map(|(k, x)| (k.clone(), if matches!(k.as_str(), "priority" | "own_interest") { *x } else { g.get(k).copied().unwrap_or(rule.steer.scale) * x })).filter(|x| x.1.abs() > rule.view.least).collect();
        out.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        out
    }
    fn reasons(&self, v: &BTreeMap<String, f64>) -> Vec<Value> { self.worth(v).into_iter().take(5).map(|(k, x)| json!({"key": k, "text": self.t(&aim(&k)), "value": x})).collect() }
    fn person(&self, p: Option<PersonId>) -> Value {
        p.filter(|p| p.i() < self.w.people.len()).map_or(Value::Null, |p| { let x = self.w.person(p); json!({"id": p, "ref": E::Person(p), "name": x.called(self.lang), "face": x.face, "female": x.female, "born": x.born, "age": x.age(self.w.date), "country": x.country, "role": ni_politics::calling(x)}) })
    }
    fn details(&self, action: &str, params: &Value) -> Vec<String> {
        let ops = crate::fields::ops_in(params);
        if !ops.is_empty() { return ni_politics::describe_ops(self.w, self.ctx.data, self.lang, &ops); }
        let _ = action;
        vec![]
    }
    fn costs(&self, ops: &[LawOp]) -> Vec<Value> {
        let co = self.co();
        let budget = if ops.is_empty() { 0.0 } else { -ni_politics::laws::fiscal(co, self.ctx.data, ops) };
        if budget.abs() <= rules(self.ctx.data).view.budget { return vec![]; }
        vec![json!({"key": "budget", "name": self.t("cabinet.effect.budget"), "value": budget * co.econ.m.gdp, "unit": "money"}), json!({"key": "budget_share", "name": self.t("cabinet.effect.budget_share"), "value": budget, "unit": "gdp"})]
    }
    pub fn effects(&self, params: &Value, live: Option<&Preview>) -> Vec<Value> {
        let rule = rules(self.ctx.data);
        let mut out = self.costs(&crate::fields::ops_in(params));
        for (k, v) in live.iter().flat_map(|p| &p.effects).filter(|(k, v)| FIGURES.contains(&k.as_str()) && v.abs() > rule.view.figure) { out.push(json!({"key": k, "name": self.t(&format!("cabinet.effect.{k}")), "value": v, "unit": "points"})); }
        out
    }
    pub fn deed(&self, d: &Errand) -> Value {
        json!({"id": d.id, "date": d.date, "field": d.field, "field_name": self.t(&format!("cabinet.field.{}", d.field)), "who": self.person(d.who), "action": d.action, "title": self.t(&format!("action.{}", d.action)), "text": self.line(&d.key, &d.args), "details": self.details(&d.action, &d.params), "reasons": self.reasons(&d.value), "cost": d.cost, "by": d.by, "by_name": self.t(&format!("cabinet.by.{}", d.by)), "said": d.params["_reason"]})
    }
    pub fn matter(&self, m: &Referral) -> Value {
        let live = self.ctx.systems.iter().find(|s| m.action.split('.').next() == Some(s.id())).map(|s| s.preview(self.w, self.ctx, &Command::new(self.c, Source::Player, &m.action, m.params.clone())));
        let (cost, odds, bar) = match &live { Some(Ok(p)) => (p.cost, p.success, None), Some(Err(e)) => (m.cost, None, Some(e.clone())), None => (m.cost, None, None) };
        json!({
            "id": m.id, "kind": m.kind, "field": m.field, "field_name": self.t(&format!("cabinet.field.{}", m.field)), "who": self.person(m.who), "made": m.made, "due": m.due, "left": m.due.months_since(self.w.date).max(0),
            "action": m.action, "params": m.params, "said": m.params["_reason"], "title": self.t(&format!("action.{}", m.action)), "text": self.line(&m.key, &m.args), "details": self.details(&m.action, &m.params), "reasons": self.reasons(&m.value), "effects": self.effects(&m.params, live.as_ref().and_then(|p| p.as_ref().ok())),
            "why": m.why.iter().map(|k| json!({"id": k, "text": self.t(&format!("cabinet.why.{k}"))})).collect::<Vec<_>>(), "cost": cost, "success": odds, "blocked": bar, "grave": m.grave,
            "default": if m.go { "go" } else { "drop" }, "default_text": self.t(if m.go { "cabinet.default.go" } else { "cabinet.default.drop" }), "state": m.state, "state_name": self.t(&format!("cabinet.state.{}", serde_json::to_value(m.state).ok().and_then(|x| x.as_str().map(String::from)).unwrap_or_default())), "closed": m.closed,
        })
    }
    pub fn mood(&self, s: f64) -> &'static str { let rule = &rules(self.ctx.data).minds; if s > rule.relief { "breaking" } else if s > rule.press { "angry" } else if s > rule.warn { "uneasy" } else { "calm" } }
    fn setting(&self, p: &Pin) -> String {
        let data = self.ctx.data;
        if let Some(i) = p.lever.strip_prefix("policy:").and_then(|k| data.find_policy(k)) { return ni_politics::laws::format_value(data, self.lang, &data.policies[i.i()], self.co().enacted(data, i)); }
        self.t(&format!("action.{}", p.action))
    }
    pub fn order(&self, o: &StandingOrder) -> Value {
        let text = if o.preset.is_empty() { format!("{}: {}", self.t(&format!("cabinet.bound.{}", o.bound.id())), lever_name(self.w, self.ctx.data, self.lang, &o.lever)) } else { self.t(&format!("cabinet.order.{}", o.preset)) };
        let share = matches!(o.bound, Bound::Floor | Bound::Ceiling);
        json!({"id": o.id, "preset": o.preset, "lever": o.lever, "bound": o.bound, "value": o.value, "text": if share { text.replace("{value}", &pct(o.value, self.lang)) } else { text }, "since": o.since})
    }
    pub fn overview(&self) -> Value {
        let (w, b, data) = (self.w, self.b(), self.ctx.data);
        let rule = rules(data);
        let of = |lever: &str| b.pins.iter().find(|p| p.lever == lever).and_then(|p| crate::fields::of(data, &p.action, &p.params));
        let fields: Vec<Value> = FIELDS.iter().map(|(f, o)| {
            let who = steer::holder(w, self.c, f);
            let strain = who.and_then(|x| b.strain.get(&x)).copied().unwrap_or(0.0);
            let last: Vec<Value> = b.deeds.iter().rev().filter(|d| d.field == *f).take(3).map(|d| self.deed(d)).collect();
            json!({
                "id": f, "name": self.t(&format!("cabinet.field.{f}")), "about": self.t(&format!("cabinet.field.{f}.about")), "office": o.id(), "office_name": self.t(&format!("office.{}", o.id())), "who": self.person(who), "skill": steer::skill(w, data, self.c, f),
                "rein": b.rein(f), "mood": self.mood(strain), "mood_name": self.t(&format!("cabinet.mood.{}", self.mood(strain))), "last": last, "open": b.open().filter(|m| m.field == *f).count(),
                "pins": b.pins.iter().filter(|p| of(&p.lever) == Some(*f)).map(|p| json!({"lever": p.lever, "name": lever_name(w, data, self.lang, &p.lever), "value": self.setting(p), "since": p.since})).collect::<Vec<_>>(),
                "orders": b.orders.iter().filter(|x| orders::PRESETS.iter().any(|p| p.id == x.preset && p.field == *f)).map(|x| self.order(x)).collect::<Vec<_>>(),
            })
        }).collect();
        json!({
            "played": self.co().played(), "fields": fields, "reins": Rein::ALL.iter().map(|r| json!({"id": r.id(), "name": self.t(&format!("cabinet.rein.{}", r.id())), "about": self.t(&format!("cabinet.rein.{}.about", r.id()))})).collect::<Vec<_>>(),
            "priorities": b.priorities, "ranks": steer::PRIORITIES.iter().map(|p| json!({"id": p, "name": self.t(&format!("cabinet.priority.{p}"))})).collect::<Vec<_>>(),
            "orders": b.orders.iter().map(|x| self.order(x)).collect::<Vec<_>>(),
            "presets": orders::PRESETS.iter().map(|p| json!({"id": p.id, "field": p.field, "text": self.t(&format!("cabinet.order.{}", p.id)).replace("{value}", &pct(orders::level(rule, p.id), self.lang)), "value": orders::level(rule, p.id), "scaled": matches!(p.bound, Bound::Floor | Bound::Ceiling), "on": b.orders.iter().any(|o| o.preset == p.id)})).collect::<Vec<_>>(),
            "reserve": b.reserve, "capital": self.co().politics.capital, "open": b.open().count(),
        })
    }
    pub fn matters(&self) -> Value {
        let b = self.b();
        let mut open: Vec<&Referral> = b.open().collect();
        open.sort_by_key(|m| (m.due, m.id));
        json!({"open": open.iter().map(|m| self.matter(m)).collect::<Vec<_>>(), "closed": b.matters.iter().rev().filter(|m| m.state != ReferralState::Open).take(12).map(|m| self.matter(m)).collect::<Vec<_>>()})
    }
    pub fn inbox(&self) -> Value {
        let (w, b, data) = (self.w, self.b(), self.ctx.data);
        let preview = |r: &Answer| -> (Value, Value) {
            match inbox::weigh(w, self.ctx, self.c, Source::Player, r) {
                Ok(p) => { let short = p.cost.capital > self.co().politics.capital; (json!(p), if short { json!(format!("not enough political capital: {:.0} needed, {:.0} available", p.cost.capital, self.co().politics.capital)) } else { Value::Null }) }
                Err(e) => (Value::Null, json!(e)),
            }
        };
        let calls: Vec<Value> = inbox::open(w, self.ctx, self.c).into_iter().map(|x| {
            let k = &x.call;
            let replies: Vec<Value> = k.replies.iter().map(|r| { let (p, bar) = preview(r); json!({"id": r.id, "name": self.line(&r.key, &{ let mut a = self.told(k); a.extend(r.args.clone()); a }), "says": self.lines(&r.says), "orders": r.orders().map(|(a, p)| json!({"action": a, "params": p})).collect::<Vec<_>>(), "action": r.action, "params": r.params, "reasons": self.reasons(&r.value), "preview": p, "blocked": bar}) }).collect();
            let referral = k.id.strip_prefix("matter:").and_then(|n| n.parse::<u32>().ok()).and_then(|n| b.open().find(|m| m.id == n));
            json!({
                "id": k.id, "class": k.class, "class_name": self.t(&format!("call.class.{}", k.class)), "press": x.press, "handled": x.handled, "grave": k.grave, "sole": k.sole, "made": k.made, "due": k.due, "left": k.due.months_since(w.date).max(0),
                "from": self.from(k), "asks": k.asks.map(|e| json!({"ref": e, "name": w.name(data, e, self.lang)})), "who": self.person(k.who),
                "title": self.title(k, true), "brief": self.brief(k, referral.is_some_and(|m| m.kind == "option")), "proposal": referral.filter(|m| m.kind == "option").map(|m| self.proposal(m)),
                "text": if k.title == "call.matter.law" { String::new() } else { self.line(&k.key, &self.told(k)) }, "details": if k.ops.len() > 1 { ni_politics::describe_ops(w, data, self.lang, &k.ops) } else { vec![] }, "effects": self.costs(&k.ops),
                "now": self.lines(if k.now.is_empty() { &k.why[..k.why.len().min(1)] } else { &k.now }), "stakes": self.lines(&k.stakes), "see": k.see.iter().map(|x| json!({"panel": x.0, "args": x.1})).collect::<Vec<_>>(),
                "why": self.lines(if k.now.is_empty() { k.why.get(1..).unwrap_or_default() } else { &k.why }), "room": k.room.as_ref().map(|r| json!({"panel": r.0, "args": r.1})), "replies": replies,
                "lapse": self.lapse(&x), "situation": k.situation,
                "advice": if k.situation { steer::holder(w, self.c, k.field()).and_then(|who| inbox::lean(w, self.ctx, self.c, k, false).map(|r| json!({"who": self.person(Some(who)), "reply": r.id, "reasons": self.reasons(&r.value)}))).unwrap_or_default() } else { json!(x.advice.as_ref().map(|m| { let yes = m.params["accept"].as_bool().or(m.params["act"].as_bool()).unwrap_or(true); json!({"who": self.person(m.who), "reply": if k.id.starts_with("ours:") { if yes { "act" } else { "back" } } else if yes { "yes" } else { "no" }, "reasons": self.reasons(&m.value)}) })) },
            })
        }).collect();
        let classes: Vec<Value> = CLASSES.iter().map(|(id, field, usual)| json!({"id": id, "name": self.t(&format!("call.class.{id}")), "about": self.t(&format!("call.class.{id}.about")), "field": field, "field_name": if field.is_empty() { Value::Null } else { json!(self.t(&format!("cabinet.field.{field}"))) }, "usual": usual, "level": b.press.get(*id), "left": b.left.contains(*id), "rein": if field.is_empty() { Value::Null } else { json!(b.rein(field)) }})).collect();
        json!({"calls": calls, "calm": self.calm(), "council": b.council, "classes": classes, "pace": b.pace, "capital": self.co().politics.capital})
    }
    pub fn report(&self, back: i32) -> Value {
        let b = self.b();
        let latest = self.w.date.plus(-1);
        let month = latest.plus(-back.clamp(0, 36));
        let fields: Vec<Value> = FIELDS.iter().filter_map(|(f, o)| {
            let deeds: Vec<Value> = b.deeds.iter().filter(|d| d.date == month && d.field == *f).map(|d| self.deed(d)).collect();
            let said: Vec<Value> = b.protests.iter().filter(|p| p.date == month && p.field == *f).map(|p| json!({"kind": p.kind, "text": self.t(&format!("cabinet.protest.{}", p.kind)), "who": self.person(Some(p.who)), "lever": if p.lever.is_empty() || p.lever == "order" { String::new() } else { lever_name(self.w, self.ctx.data, self.lang, &p.lever) }, "expect": self.reasons(&p.expect)})).collect();
            (!deeds.is_empty() || !said.is_empty()).then(|| json!({"id": f, "name": self.t(&format!("cabinet.field.{f}")), "office": o.id(), "office_name": self.t(&format!("office.{}", o.id())), "who": self.person(steer::holder(self.w, self.c, f)), "deeds": deeds, "protests": said}))
        }).collect();
        let closed: Vec<Value> = b.matters.iter().filter(|m| m.closed == Some(month) && matches!(m.state, ReferralState::Defaulted | ReferralState::Lapsed)).map(|m| self.matter(m)).collect();
        let busy: Vec<i32> = (0..=36).filter(|k| b.deeds.iter().any(|d| d.date == latest.plus(-k))).collect();
        json!({"month": month, "back": back, "fields": fields, "silent": closed, "months": busy, "quiet": FIELDS.iter().filter(|x| b.rein(x.0) != Rein::Mine && !b.deeds.iter().any(|d| d.date == month && d.field == x.0)).map(|x| self.t(&format!("cabinet.field.{}", x.0))).collect::<Vec<_>>()})
    }
}

fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect()) }
fn pct(v: f64, lang: &str) -> String { let s = format!("{:.1}", v * 100.0); let s = s.trim_end_matches('0').trim_end_matches('.').to_string(); if lang == "pl" { s.replace('.', ",") } else { s } }

pub fn query(w: &World, ctx: &Ctx, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> {
    if !matches!(method, "overview" | "matters" | "report" | "inbox" | "sway") { return None; }
    let c = p["country"].as_str().and_then(|k| ctx.data.find_country(k)).or(v.country);
    let Some(c) = c else { return Some(Err("choose a country".into())) };
    if method == "sway" { return Some(crate::sway::view(w, ctx, v, c, p)); }
    if !v.sees(c) { return Some(Err("you do not see how this government works".into())); }
    let q = Q { w, ctx, c, lang: p["lang"].as_str().unwrap_or(&w.settings.lang), all: v.omniscient && v.country.is_none() };
    Some(Ok(match method { "overview" => q.overview(), "matters" => q.matters(), "inbox" => q.inbox(), _ => q.report(p["back"].as_i64().unwrap_or(0) as i32) }))
}

pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> {
    if let Some(k) = crate::sway_card::card(w, ctx, ask) { return Some(k); }
    if !ask.sees { return None; }
    let c = w.country(ask.country);
    let b = &c.politics.cabinet;
    let q = Q { w, ctx, c: ask.country, lang: ask.lang, all: ask.viewer.omniscient && ask.viewer.country.is_none() };
    let weighed = |text: String, v: &BTreeMap<String, f64>| {
        let all = q.worth(v);
        let sum = all.iter().map(|x| x.1).sum();
        let card = Card::words(text).parts(all.into_iter().map(|(k, x)| CardPart::new(format!("#{}", aim(&k)), x)));
        if card.parts.is_empty() { card } else { card.total("card.balance_of_reasons", sum) }
    };
    let whom = |card: Card, p: Option<PersonId>| match p { Some(p) => card.told("#card.holder", format!("@{}", E::Person(p)), ""), None => card };
    let id: Option<u32> = ask.item.parse().ok();
    Some(match ask.concept {
        "cabinet_field.*" => {
            let f = ask.item;
            let o = holder_of(f)?;
            let who = steer::holder(w, ask.country, f);
            let s = who.and_then(|x| b.strain.get(&x)).copied().unwrap_or(0.0);
            whom(Card::default(), who).told("#concept.delegation", format!("#cabinet.rein.{}", b.rein(f).id()), "delegation").fact("#concept.office_competence", steer::skill(w, ctx.data, ask.country, f), "percent0", &format!("office_competence/{}", o.id())).told("#concept.cabinet_strain", format!("#cabinet.mood.{}", q.mood(s)), "cabinet_strain")
        }
        "delegation" => { let mut card = Card::default(); for (f, _) in FIELDS { card = card.told(&format!("#cabinet.field.{f}"), format!("#cabinet.rein.{}", b.rein(f).id()), &format!("cabinet_field.{f}")); } card }
        "cabinet_deed" => {
            let d = b.deeds.iter().find(|d| Some(d.id) == id)?;
            whom(weighed(w.render(ctx.data, ask.lang, &d.key, &d.args), &d.value), d.who).told("#card.decided", format!("#cabinet.by.{}", d.by), "").fact("#card.capital_cost", d.cost.capital, "number", "capital")
        }
        "cabinet_matter" => {
            let m = b.matters.iter().find(|m| Some(m.id) == id)?;
            let mut card = whom(weighed(w.render(ctx.data, ask.lang, &m.key, &m.args), &m.value), m.who);
            for k in &m.why { card = card.told("#card.asked_because", format!("#cabinet.why.{k}"), ""); }
            card.told("#card.if_ignored", if m.go { "#cabinet.default.go" } else { "#cabinet.default.drop" }, "")
        }
        "cabinet_matters" => Card::of(b.open().count() as f64),
        "cabinet_call" => {
            let all = inbox::open(w, ctx, ask.country);
            let x = all.iter().find(|x| x.call.id == ask.item)?;
            let k = &x.call;
            let mut card = Card::words(q.title(k, false));
            if let Some(e) = k.asks { card = card.told("#card.asks", format!("@{e}"), &e.to_string()); }
            card = card.fact("#card.time_left", k.due.months_since(w.date).max(0) as f64, "months", "").told("#card.if_ignored", format!("#{}", if x.handled { "lapse.handled" } else { &k.lapse }), "");
            if let Some(p) = x.advice.as_ref().and_then(|m| m.who) { card = card.told("#card.advised_by", format!("@{}", E::Person(p)), ""); }
            card.told("#card.comes_as", format!("#card.comes_as.{}", x.press.id()), &format!("cabinet_class.{}", k.class))
        }
        "cabinet_class.*" => {
            let (id, field, usual) = CLASSES.iter().find(|x| x.0 == ask.item)?;
            let all = inbox::open(w, ctx, ask.country);
            let mine = || all.iter().filter(|x| x.call.class == *id);
            let mut card = Card::of(mine().count() as f64).fact("#card.left_to_minister", mine().filter(|x| x.handled).count() as f64, "number", "delegation").told("#card.comes_as", format!("#card.comes_as.{}", b.press.get(*id).unwrap_or(usual).id()), "");
            if let Some(due) = mine().map(|x| x.call.due).min() { card = card.fact("#card.first_deadline", due.months_since(w.date).max(0) as f64, "months", ""); }
            if !field.is_empty() { card = whom(card.told(&format!("#cabinet.field.{field}"), format!("#cabinet.rein.{}", b.rein(field).id()), &format!("cabinet_field.{field}")), steer::holder(w, ask.country, field)); }
            card
        }
        "cabinet_report" => {
            let month = w.date.plus(-1 - ask.item.parse::<i32>().unwrap_or(0).clamp(0, 36));
            let mine = || b.deeds.iter().filter(|d| d.date == month);
            Card::of(mine().count() as f64)
                .fact("#card.capital_spent", mine().map(|d| d.cost.capital).sum(), "number1", "capital")
                .fact("#card.money_spent", mine().map(|d| d.cost.money).sum(), "money", "treasury")
                .fact("#card.objections", b.protests.iter().filter(|p| p.date == month).count() as f64, "number", "cabinet_strain")
                .fact("#card.passed_over", b.matters.iter().filter(|m| m.closed == Some(month) && matches!(m.state, ReferralState::Defaulted | ReferralState::Lapsed)).count() as f64, "number", "cabinet_matters")
        }
        "cabinet_pin" => { if ask.item.is_empty() { Card::of(b.pins.len() as f64) } else { let p = b.pins.iter().find(|p| p.lever == ask.item)?; {
            let mut card = Card::words(q.setting(p));
            if let Some(l) = crate::overrides::beaten(q.co(), p, ctx.data) { card = card.told("#card.overridden_by", l.title.clone(), ""); }
            if let Some(b) = crate::overrides::tabled(q.co(), &p.lever, ctx.data) { card = card.told("#card.bill_against", b.title.clone(), ""); }
            card
        } } }
        "government_priorities" => { let mut card = Card::default(); for (k, p) in b.priorities.iter().enumerate() { card = card.told(&format!("{}.", k + 1), format!("#cabinet.priority.{p}"), ""); } card }
        "cabinet_orders" => Card::of(b.orders.len() as f64),
        "cabinet_reserve" => Card::of(b.reserve),
        "cabinet_strain" => { let all: Vec<(PersonId, f64)> = b.strain.iter().map(|x| (*x.0, *x.1)).collect(); let mut card = Card::default(); for (p, s) in all.into_iter().filter(|x| x.1 > rules(ctx.data).minds.warn) { card = card.told(&format!("@{}", E::Person(p)), format!("#cabinet.mood.{}", q.mood(s)), ""); } card }
        _ => return None,
    })
}
