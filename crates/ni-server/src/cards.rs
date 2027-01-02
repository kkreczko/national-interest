use crate::game::{Game, Mode};
use ni_core::{card::Concept, prelude::*};

pub(crate) struct Desk<'a> { pub(crate) g: &'a Game, pub(crate) v: Viewer, pub(crate) lang: &'a str, pub(crate) months: usize }

const REACH: usize = 3;

fn subject_of(w: &World, e: EntityRef) -> Option<CountryId> {
    let c = match e {
        EntityRef::Country(c) | EntityRef::Party(c, _) | EntityRef::Media(c, _) | EntityRef::Agency(c, _) | EntityRef::Group(c, _) | EntityRef::Industry(c, _) => c,
        EntityRef::Region(r) => w.region_loc.get(r.i())?.0,
        EntityRef::Firm(f) => f.country(),
        EntityRef::Person(p) => w.people.get(p.i())?.country,
        EntityRef::Gang(g) => w.gangs.get(g.i())?.home,
    };
    (c.i() < w.countries.len()).then_some(c)
}
fn exists(w: &World, e: EntityRef) -> bool {
    let Some(c) = subject_of(w, e).map(|c| w.country(c)) else { return false };
    match e { EntityRef::Firm(f) => f.idx() < c.firms.len(), EntityRef::Party(_, i) => (i as usize) < c.politics.parties.len(), EntityRef::Media(_, i) => (i as usize) < c.media.len(), EntityRef::Group(_, i) => (i as usize) < GroupKind::ALL.len(), EntityRef::Agency(_, i) => i < 7, _ => true }
}

impl Desk<'_> {
    fn w(&self) -> &World { &self.g.engine.world }
    fn d(&self) -> &GameData { &self.g.engine.data }
    pub(crate) fn t(&self, key: &str) -> String { self.d().text(self.lang, key).to_string() }
    fn has(&self, key: &str) -> bool { self.d().has_text(key) }
    fn show(&self, s: &str) -> String {
        match (s.strip_prefix('#'), s.strip_prefix('@').and_then(|e| e.parse().ok())) { (Some(k), _) => self.t(k), (_, Some(e)) => self.w().name(self.d(), e, self.lang), _ => s.to_string() }
    }
    fn label(&self, item: &str, pattern: &str) -> Option<String> {
        if let Some(kind) = pattern.strip_prefix("entity:") { return format!("{kind}:{item}").parse().ok().filter(|e| exists(self.w(), *e)).map(|e| self.w().name(self.d(), e, self.lang)); }
        let w = self.w();
        match pattern {
            "plain" => return Some(item.to_string()).filter(|s| !s.is_empty()),
            "ref" => return item.parse().ok().filter(|e| exists(w, *e)).map(|e| w.name(self.d(), e, self.lang)),
            "disaster" => { let id: u32 = item.parse().ok()?; return w.climate.disasters.iter().find(|g| g.id == id).map(|g| w.render(self.d(), self.lang, &format!("event.climate.start.{}.title", g.kind.id()), &ni_climate::disaster::facts(g))); }
            "coin" => return w.crypto.iter().find(|c| c.code == item).map(|c| c.name.clone()),
            "project" => return w.network.projects.get(item.parse::<usize>().ok()?).map(|p| self.t(&format!("project.{}", ni_economy::act::kind_id(p.kind)))),
            "law" => { let id: u32 = item.parse().ok()?; return w.countries.iter().flat_map(|c| &c.politics.laws).find(|l| l.cause.0 == id).map(|l| l.title.clone()); }
            "rollout" => { let id: u32 = item.parse().ok()?; return w.countries.iter().flat_map(|c| &c.politics.delivery.list).find(|r| r.law.0 == id).map(|r| r.title.clone()); }
            _ => {}
        }
        let key = pattern.replace("{}", item);
        self.has(&key).then(|| self.t(&key))
    }
    fn name(&self, id: &str, c: &Concept, item: &str) -> Option<String> {
        if !c.name.is_empty() { return if item.is_empty() && c.name.contains("{}") || id.ends_with('*') && item.contains('/') { None } else { self.label(item, &c.name).or_else(|| item.is_empty().then(|| self.t(&format!("concept.{id}")))) }; }
        let own = self.t(&format!("concept.{}", id.trim_end_matches(".*")));
        if item.is_empty() || c.item.is_empty() { return Some(own); }
        let (item, more) = item.split_once(':').unwrap_or((item, ""));
        let (first, second) = c.item.split_once('|').unwrap_or((&c.item, ""));
        let mut out = self.label(item, first)?;
        if !more.is_empty() { out = format!("{out}, {}", self.label(more, second)?); }
        Some(format!("{own}: {out}"))
    }
    fn about(&self, id: &str, c: &Concept, item: &str) -> String {
        let family = id.trim_end_matches(".*");
        let own = format!("concept.{family}.{item}.about");
        let shaped = c.about.replace("{}", item);
        if !item.is_empty() && self.has(&own) { return self.t(&own); }
        if !shaped.is_empty() && self.has(&shaped) { return self.t(&shaped); }
        self.t(&format!("concept.{family}.about"))
    }
    pub(crate) fn title(&self, topic: &str) -> Option<String> {
        if let Ok(e) = topic.parse::<EntityRef>() { return exists(self.w(), e).then(|| self.w().name(self.d(), e, self.lang)); }
        let (id, c, item) = self.d().concepts.find(topic)?;
        self.name(id, c, &item)
    }
    pub(crate) fn told(&self, topic: &str) -> String { self.d().concepts.find(topic).map(|(id, c, item)| self.about(id, c, &item)).unwrap_or_default() }
    pub(crate) fn affects(&self, list: &[String]) -> Vec<Value> {
        list.iter().filter_map(|x| {
            let (sign, id) = match x.chars().next()? { '+' => ("up", &x[1..]), '-' => ("down", &x[1..]), '~' => ("some", &x[1..]), _ => ("some", x.as_str()) };
            Some(json!({"topic": id, "name": self.title(id)?, "how": self.t(&format!("card.how.{sign}")), "sign": match sign { "up" => 1, "down" => -1, _ => 0 }}))
        }).collect()
    }
    pub(crate) fn lever(&self, x: &str, item: &str) -> Option<Value> {
        let (kind, rest) = x.split_once(':')?;
        let rest = rest.replace("{}", item);
        Some(match kind {
            "policy" => { let p = self.d().policies.get(self.d().find_policy(&rest)?.i())?; json!({"text": self.t(&format!("policy.{rest}")), "topic": format!("policy.{rest}"), "panel": "law", "tab": "policies", "params": {"domain": p.domain, "policy": rest}}) }
            "action" => {
                let (id, q) = rest.split_once('?').unwrap_or((&rest, ""));
                let params: serde_json::Map<String, Value> = q.split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_string(), json!(v))).collect();
                if params.values().any(|v| v == "") { return None; }
                if self.v.country.zip(id.strip_prefix("economy.")).is_some_and(|(c, name)| ni_economy::bank::closed(&ni_economy::stat::Stat::new(self.d()), self.w(), self.w().country(c), name).is_some()) { return None; }
                json!({"text": self.t(&format!("action.{id}")), "topic": format!("action.{id}"), "action": id, "params": params})
            }
            "panel" => { let (panel, tab) = rest.split_once('/').unwrap_or((&rest, "")); json!({"text": self.t(&format!("card.panel.{}", rest.replace('/', "."))), "panel": panel, "tab": tab}) }
            _ => return None,
        })
    }
    pub(crate) fn uses(&self, lever: &str) -> Vec<Value> {
        let hit: Vec<String> = self.d().concepts.iter().filter(|(k, c)| !k.ends_with('*') && c.levers.iter().any(|l| l.split('?').next() == Some(lever))).map(|(k, _)| k.clone()).collect();
        self.affects(&hit)
    }
    fn parts(&self, list: &[CardPart], whole: f64) -> Vec<Value> {
        list.iter().map(|p| {
            let mut v = json!({"name": self.show(&p.name), "value": p.value});
            if !p.topic.is_empty() && self.title(&p.topic).is_some() { v["topic"] = json!(p.topic); }
            if !p.unit.is_empty() { v["unit"] = json!(p.unit); }
            if !p.text.is_empty() { v["text"] = json!(self.show(&p.text)); }
            if whole.abs() > 1e-9 && p.unit.is_empty() && p.text.is_empty() { v["share"] = json!(p.value / whole); }
            v
        }).collect()
    }
    fn changes(&self, c: CountryId, metric: &str) -> Vec<Value> {
        let w = self.w();
        w.country(c).explain.sum(metric, self.months).iter().take(8).map(|x| {
            let cause = x.cause.and_then(|c| w.causes.get(c.i())).filter(|c| !c.secret || self.v.omniscient || c.actor == self.v.country);
            json!({"text": self.t(&x.key), "value": x.value, "points": metric == "capital", "cause": cause.map(|c| w.render(self.d(), self.lang, &c.key, &c.args)), "by_model": cause.is_some() && x.cause.is_some_and(|c| w.minds.behind_cause(c).is_some())})
        }).collect()
    }
    pub(crate) fn money(&self, c: CountryId) -> Value { let c = self.w().country(c); json!({"code": c.currency.code, "per_unit": c.currency.per_usd, "fx": c.econ.m.fx}) }

    pub(crate) fn concept(&self, topic: &str, subject: EntityRef) -> Result<Value, String> {
        let (id, c, item) = self.d().concepts.find(topic).ok_or(format!("unknown topic {topic}"))?;
        let (id, item) = (id.to_string(), item);
        let country = subject_of(self.w(), subject).ok_or("unknown subject")?;
        let sees = self.v.sees(country);
        let ctx = self.g.engine.ctx();
        let ask = CardAsk { viewer: self.v, concept: &id, item: &item, subject, country, sees, lang: self.lang };
        let hidden = c.secret && !sees;
        let told = if id == "tally.*" { crate::tally::card(self.g, &item, country, self.lang) } else { None };
        let measure = told.as_ref().map(|x| x.1);
        let mut card = if let Some((x, _)) = told { Some(x) } else if hidden { None } else if id == "policy.*" { self.policy(&item, country) } else { ctx.systems.iter().find_map(|s| s.card(self.w(), &ctx, &ask)) };
        let whole = matches!(subject, EntityRef::Country(_));
        let past: Vec<f64> = if c.history.is_empty() || hidden || !whole { vec![] } else { self.w().country(country).history.get(c.history.as_str()).map(|v| v.iter().map(|x| *x as f64).collect()).unwrap_or_default() };
        if card.is_none() && !hidden && c.kind == "metric" { if let Some(x) = past.last() { card = Some(Card::of(*x)); } }
        let name = self.name(&id, c, &item).ok_or(format!("unknown topic {topic}"))?;
        let mut v = json!({"id": topic, "kind": c.kind, "name": name, "about": self.about(&id, c, &item), "unit": c.unit, "good": c.good, "subject": subject, "subject_name": self.w().name(self.d(), subject, self.lang), "money": self.money(country), "home": EntityRef::Country(country),
            "parts": [], "facts": [], "changes": [], "affects": self.affects(&c.affects), "levers": [], "knowledge": if c.kind == "metric" { if card.is_some() { "exact" } else { "unknown" } } else { "exact" }});
        if let Some(u) = measure { v["unit"] = json!(u); }
        if !c.panel.is_empty() { v["panel"] = json!({"id": c.panel, "tab": c.tab}); }
        if id == "policy.*" { v["affects"] = json!(self.uses(&format!("policy:{item}"))); }
        if self.g.meta.mode == Mode::Play && self.v.country == Some(country) { v["levers"] = json!(c.levers.iter().filter_map(|x| self.lever(x, &item)).collect::<Vec<_>>()); if id == "policy.*" { v["levers"] = json!(self.lever(&format!("policy:{item}"), "").into_iter().collect::<Vec<_>>()); } }
        if hidden {
            let Some(me) = self.v.country.filter(|_| !c.intel.is_empty()) else { return Ok(v) };
            let Some((now, low, high)) = ni_people::card::estimate(self.w(), me, country, &c.intel, ni_people::rules::rules(self.d())) else { return Ok(v) };
            v["value"] = json!({"now": now});
            v["range"] = json!([low, high]);
            v["knowledge"] = json!("estimate");
            return Ok(v);
        }
        if (sees || !c.inside) && c.kind == "metric" && whole {
            let touched = crate::why::touches(self.g, self.v, self.lang, country, topic, self.months);
            let told: std::collections::BTreeSet<&str> = touched["moved"].as_array().into_iter().flatten().filter_map(|x| x["topic"].as_str()).collect();
            if let Some(list) = v["affects"].as_array_mut() { list.retain(|x| x["topic"].as_str().is_none_or(|t| !told.contains(t))); }
            v["touches"] = touched;
        }
        if (sees || !c.inside) && !c.changes.is_empty() && whole { v["changes"] = json!(crate::why::moved(self.g, self.v, self.lang, country, &id, self.months).unwrap_or_else(|| self.changes(country, &c.changes.replace("{}", match item.as_str() { "clergy" | "apparatus" => "fourth", x => x })))); }
        let Some(mut card) = card else { if sees && c.kind == "metric" { v["knowledge"] = json!("exact"); v["note"] = json!(self.t("card.absent")); } return Ok(v) };
        if let Some(p) = card.purse { v["money"] = self.money(p); }
        if c.inside && !sees { card.parts.clear(); card.facts.clear(); card.total = None; }
        if card.series.is_empty() && !past.is_empty() && card.value.is_some() { card = card.past(past); }
        if card.series.len() > 61 { card.series.drain(..card.series.len() - 61); }
        let mut value = json!({});
        if let Some(x) = card.value { value["now"] = json!(x); }
        if !card.text.is_empty() { value["text"] = json!(self.show(&card.text)); }
        if let Some(x) = card.year_ago { value["year_ago"] = json!(x); }
        if card.series.len() > 2 { value["series"] = json!(card.series); }
        if value != json!({}) { v["value"] = value; }
        if !card.parts.is_empty() {
            let target = card.total.as_ref().map_or(card.value.unwrap_or(0.0), |t| t.1);
            let rest = target - card.parts.iter().map(|p| p.value).sum::<f64>();
            if rest.abs() > 2e-3 * target.abs().max(1e-6) { card.parts.push(CardPart::new("#card.rest", rest)); v["residual"] = json!(rest); }
            v["parts"] = json!(self.parts(&card.parts, target));
            if let Some((k, x)) = &card.total { v["total"] = json!({"name": self.t(k), "value": x}); }
        }
        v["facts"] = json!(self.parts(&card.facts, 0.0));
        if !card.note.is_empty() { v["note"] = json!(self.t(&card.note)); }
        if let Some((a, b)) = card.range { v["range"] = json!([a, b]); v["knowledge"] = json!("estimate"); }
        if c.blurred && !self.v.omniscient { v["knowledge"] = json!("estimate"); }
        if id == "policy.*" && self.v.country == Some(country) { v["minds"] = self.minds(country, &item); }
        Ok(v)
    }

    fn policy(&self, id: &str, c: CountryId) -> Option<Card> {
        let d = self.d();
        let p = d.find_policy(id)?;
        let def = &d.policies[p.i()];
        let co = self.w().country(c);
        let shown = |v: f64| ni_politics::laws::format_value(d, self.lang, def, v);
        let (law, now) = (co.enacted(d, p), co.policies[p.i()]);
        let mut card = Card::words(shown(law));
        if shown(law) != shown(now) { card = card.told("#card.in_practice", shown(now), "rollout"); }
        if let Some(x) = co.politics.norms.get(p.i()) { card = card.told("#card.people_used_to", shown(*x), ""); }
        Some(card.told("#card.lowest", shown(def.min), "").told("#card.highest", shown(def.max), ""))
    }
    fn minds(&self, c: CountryId, id: &str) -> Value {
        let d = self.d();
        let Some(p) = d.find_policy(id) else { return json!([]) };
        let def = &d.policies[p.i()];
        let now = self.w().country(c).enacted(d, p);
        let to = now + (def.max - def.min) * 0.1;
        if to > def.max { return json!([]); }
        let mut ex = self.g.engine.ctx().exposure(self.w(), c, &[LawOp::SetPolicy { policy: id.into(), value: to }]);
        ex.retain(|x| x.magnitude.abs() > 0.02);
        ex.sort_by(|a, b| b.magnitude.abs().total_cmp(&a.magnitude.abs()));
        json!(ex.iter().take(5).map(|x| json!({"topic": x.target, "name": self.w().name(self.d(), x.target, self.lang), "value": x.magnitude, "text": self.t(&x.key)})).collect::<Vec<_>>())
    }

    fn action(&self, topic: &str, id: &str, p: &Value) -> Result<Value, String> {
        let e = &self.g.engine;
        let def = e.actions().find(|a| a.id == id).ok_or(format!("unknown topic {topic}"))?;
        let mut v = json!({"id": topic, "kind": "action", "name": self.t(&format!("action.{id}")), "about": self.t(&format!("action.{id}.desc")), "unit": "", "parts": [], "facts": [], "changes": [], "affects": self.uses(&format!("action:{id}")), "levers": [], "knowledge": "exact", "secret": def.secret});
        let mut given = p.get("params").filter(|x| x.is_object()).cloned().unwrap_or(json!({}));
        let Some(me) = self.v.country.filter(|_| self.g.meta.mode == Mode::Play) else { return Ok(v) };
        v["money"] = self.money(me);
        let (mut sample, mut free) = (false, false);
        for x in def.params.iter().filter(|x| !x.optional) {
            if given.get(&x.id).is_some_and(|v| !v.is_null()) { continue; }
            given[&x.id] = match &x.kind {
                ParamKind::Bool => json!(false),
                ParamKind::Number { min, max, unit } => { sample = true; if matches!(unit.as_str(), "money" | "musd") { free = true; json!(min.max(1.0).min(*max)) } else { json!(min + 0.1 * (max - min)) } }
                ParamKind::Choice { options } if !options.is_empty() => { sample |= options.len() > 1; json!(options[0]) }
                _ => return Ok(v),
            };
        }
        if sample { v["sample"] = json!(if free { "money" } else { "start" }); }
        let side = |list: &[(EntityRef, f64, String)], sign: f64| list.iter().take(4).map(|x| json!({"topic": x.0, "name": self.w().name(self.d(), x.0, self.lang), "value": sign * x.1.abs(), "text": self.t(&x.2)})).collect::<Vec<_>>();
        match e.preview(&Command::new(me, Source::Player, id, given)) {
            Ok(x) => {
                v["cost"] = json!(x.cost);
                if free { v["cost"]["money"] = json!(0.0); }
                v["minds"] = json!(side(&x.winners, 1.0).into_iter().chain(side(&x.losers, -1.0)).collect::<Vec<_>>());
                v["success"] = json!(x.success);
                v["warnings"] = json!(x.warnings.iter().map(|k| self.t(k)).collect::<Vec<_>>());
            }
            Err(x) => v["blocked"] = json!(x),
        }
        Ok(v)
    }

    pub(crate) fn ask(&self, method: &str, p: Value) -> Value { let mut p = p; p["lang"] = json!(self.lang); self.g.engine.query(self.v, method, &p).unwrap_or(Value::Null) }

    fn entity(&self, topic: &str, e: EntityRef) -> Result<Value, String> {
        let w = self.w();
        if !exists(w, e) { return Err(format!("unknown topic {topic}")); }
        let c = subject_of(w, e).ok_or("unknown subject")?;
        let kind = topic.split(':').next().unwrap_or_default();
        let home = |x: Card| x.told("#card.country", format!("@{}", EntityRef::Country(c)), &EntityRef::Country(c).to_string());
        let about;
        let mut unit = "";
        let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
        let word = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let num = |v: &Value| v.as_f64().unwrap_or(0.0);
        let card = match e {
            EntityRef::Person(_) => {
                let v = self.ask("people.person", json!({"person": e}));
                about = word(&v["position"]);
                let mut x = Card::default();
                if v["party"].is_string() { x = x.told("#card.party", word(&v["party_name"]), &word(&v["party"])); }
                if v["employer"].is_string() { x = x.told("#card.employer", word(&v["employer_name"]), &word(&v["employer"])); }
                x = home(x).fact("#card.age", num(&v["age"]), "years", "").fact("#concept.influence", num(&v["influence"]), "percent0", "influence").fact("#concept.opinion", num(&v["opinion"]), "opinion", "opinion");
                for s in list(&v["skills"]).iter().take(3) { x = x.fact(&word(&s["name"]), num(&s["value"]), "percent0", &format!("skill.{}", word(&s["id"]))); }
                if num(&v["traits_certainty"]) > 0.3 { for k in ["loyalty", "integrity"] { x = x.fact(&format!("#concept.trait.{k}"), num(&v["traits"][k]), "percent0", &format!("trait.{k}")); } }
                x
            }
            EntityRef::Party(_, i) => {
                let all = self.ask("politics.parties", json!({"country": c, "all": true}));
                let v = list(&all).into_iter().find(|x| x["id"] == i).unwrap_or(Value::Null);
                about = self.t(if v["leads"] == true { "card.party.leads" } else if v["governing"] == true { "card.party.governs" } else if v["live"] == false { "card.party.gone" } else { "card.party.opposes" });
                let leader = &v["leader"];
                let mut x = Card { value: Some(num(&v["polls"])), ..Default::default() }.past(list(&v["trend"]).iter().map(num));
                unit = "percent";
                x = x.told("#card.leader", word(&leader["name"]), &leader["id"].as_u64().map(|p| format!("person:{p}")).unwrap_or_default()).fact("#card.seats", num(&v["seats"]), "number", "coalition").fact("#card.vote", num(&v["vote"]), "percent", "");
                for g in list(&v["voters"]).iter().take(3) { x = x.fact(&word(&g["name"]), num(&g["share"]), "percent", &format!("group.{}", word(&g["group"]))); }
                home(x)
            }
            EntityRef::Firm(_) => {
                let v = self.ask("economy.firm", json!({"country": c, "firm": e}));
                let f = w.country(c).firms.iter().find(|f| EntityRef::Firm(f.id) == e).ok_or("unknown subject")?;
                about = self.t(&format!("industry.{}", self.d().industries[f.industry.i()].id));
                let mut x = Card::default().fact("#concept.firm.revenue", num(&v["revenue"]), "money", "firm.revenue").fact("#concept.firm.profit", num(&v["profit"]), "money", "firm.profit").fact("#concept.firm.workers", num(&v["workers"]), "people", "firm.workers").fact("#concept.firm.debt", num(&v["debt"]), "money", "firm.debt").fact("#concept.firm.market_share", num(&v["market_share"]), "percent", "firm.market_share");
                for o in list(&v["owners"]).iter().take(REACH) { x = x.fact(&word(&o["name"]), num(&o["share"]), "percent", &word(&o["id"])); }
                home(x)
            }
            EntityRef::Region(r) => {
                let x = w.country(c).regions.iter().find(|x| x.id == r).ok_or("unknown subject")?;
                about = self.t(if w.country(c).capital == r { "card.region.capital" } else { "card.region.plain" });
                let mut k = home(Card::default()).fact("#card.population", x.pop.total(), "people", "").fact("#concept.region.gdp", x.econ.gdp_y, "money", "region.gdp").fact("#concept.unemployment", x.econ.unemployment, "percent", "unemployment").fact("#concept.home.price", x.econ.home.price, "homes", "home.price");
                if x.damage > 0.005 { k = k.fact("#concept.region.damage", x.damage, "percent", "region.damage"); }
                if let Some(o) = x.occupied_by { k = k.told("#card.occupied", format!("@{}", EntityRef::Country(o)), &EntityRef::Country(o).to_string()); }
                k
            }
            EntityRef::Country(_) => {
                let co = w.country(c);
                let p = &co.politics;
                let regime = ni_politics::laws::regime_id(p.regime);
                about = self.t(&format!("regime.{regime}"));
                let lead = p.government.leader;
                let known = w.people.get(lead.i()).filter(|x| x.country == c);
                let mut x = Card::default().told("#concept.regime", format!("#regime.{regime}"), &format!("regime.{regime}")).told("#card.leader", known.map_or_else(|| self.t("politics.unnamed"), |x| x.called(self.lang)), &known.map(|x| EntityRef::Person(x.id).to_string()).unwrap_or_default());
                x = x.fact("#card.population", co.population(), "people", "").fact("#concept.gdp", co.econ.m.gdp / co.econ.m.fx, "usd", "gdp").fact("#concept.gdp_pc", co.econ.m.gdp / co.econ.m.fx / co.population().max(1e-9) * 1000.0, "dollars", "gdp_pc");
                for k in ["approval", "stability"] { if let Some(v) = crate::views::known(self.g, self.v, c, k) { x = x.fact(&format!("#concept.{k}"), v, "percent", k); } }
                if let Some(me) = self.v.country.filter(|m| *m != c) { x = x.fact("#concept.relation", w.diplomacy.score(me, c) / 100.0, "opinion", "relation"); }
                x
            }
            EntityRef::Media(_, i) => {
                let m = &w.country(c).media[i as usize];
                about = self.t("card.media");
                let mut x = home(Card::default()).fact("#card.reach", m.reach, "percent0", "").fact("#card.independence", m.independence, "percent0", "");
                if let Some(o) = m.owner { x = x.told("#card.owner", format!("@{o}"), &o.to_string()); }
                x
            }
            EntityRef::Agency(..) => { about = self.t("card.agency"); home(Card::default()) }
            EntityRef::Gang(g) => {
                about = self.t("card.gang");
                let mut x = home(Card::default());
                if self.v.omniscient || self.v.sees(c) { x = x.fact("#concept.gang.power", w.gangs[g.i()].power, "percent0", "gang.power").fact("#concept.gang.heat", w.gangs[g.i()].heat, "percent0", "gang.heat"); }
                x
            }
            EntityRef::Group(_, i) => return self.concept(&format!("group.{}", GroupKind::ALL[i as usize].id()), EntityRef::Country(c)),
            EntityRef::Industry(_, i) => return self.concept(&format!("industry.output/{}", self.d().industries[i.i()].id), EntityRef::Country(c)),
        };
        let mut v = json!({"id": topic, "kind": "entity", "entity": e, "of": kind, "name": w.name(self.d(), e, self.lang), "about": about, "unit": unit, "good": 1, "subject": e, "subject_name": w.name(self.d(), e, self.lang), "money": self.money(c), "home": EntityRef::Country(c), "parts": [], "facts": self.parts(&card.facts, 0.0), "changes": [], "affects": [], "levers": [], "knowledge": "exact"});
        if let Some(now) = card.value { v["value"] = json!({"now": now, "year_ago": card.year_ago, "series": card.series}); }
        Ok(v)
    }
}

pub fn title(g: &Game, topic: &str) -> Option<String> { Desk { g, v: Viewer { country: None, omniscient: false }, lang: &g.meta.lang, months: 12 }.title(topic) }
pub fn card(g: &Game, v: Viewer, p: &Value) -> Result<Value, String> { card_in(g, v, &g.meta.lang, p) }
pub(crate) fn card_in(g: &Game, v: Viewer, lang: &str, p: &Value) -> Result<Value, String> {
    let topic = p["topic"].as_str().ok_or("no topic given")?;
    let desk = Desk { g, v, lang, months: p["months"].as_u64().unwrap_or(12).clamp(1, 24) as usize };
    if let Ok(e) = topic.parse::<EntityRef>() { return desk.entity(topic, e).map(|x| reasoned(g, v, topic, e, x)); }
    if let Some(id) = topic.strip_prefix("action.") { return desk.action(topic, id, p).map(|x| entered(g, topic, x)); }
    let subject = match p["subject"].as_str().filter(|s| !s.is_empty()) {
        Some(s) => s.parse::<EntityRef>().ok().or_else(|| g.engine.data.find_country(s).map(EntityRef::Country)).filter(|e| exists(&g.engine.world, *e)).ok_or(format!("unknown subject {s}"))?,
        None => EntityRef::Country(v.country.ok_or("choose a country")?),
    };
    desk.concept(topic, subject).map(|x| entered(g, topic, reasoned(g, v, topic, subject, x)))
}
fn reasoned(g: &Game, v: Viewer, topic: &str, e: EntityRef, mut x: Value) -> Value {
    if let (EntityRef::Country(c) | EntityRef::Party(c, _), true) = (e, x["value"]["now"].is_number()) { if crate::why::known(g, v, c, topic) { x["why"] = json!(true); } }
    x
}
fn entered(g: &Game, topic: &str, mut x: Value) -> Value {
    if let Some(e) = crate::guide::compendium::door(&g.engine.data, topic) { x["entry"] = e; }
    x
}
