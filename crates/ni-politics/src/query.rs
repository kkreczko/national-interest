use crate::{actions, agenda, government, laws, parliament::{self, Forecast, Sponsor}, power, support};
use ni_core::prelude::*;

pub struct Q<'a> { pub w: &'a World, pub ctx: &'a Ctx<'a>, pub c: CountryId, pub sees: bool, pub lang: &'a str }

impl Q<'_> {
    fn t(&self, key: &str) -> String { self.ctx.data.text(self.lang, key).to_string() }
    fn name(&self, e: EntityRef) -> String { self.w.name(self.ctx.data, e, self.lang) }
    fn co(&self) -> &Country { self.w.country(self.c) }
    fn pol(&self) -> &Politics { &self.co().politics }
    fn person(&self, id: Option<PersonId>, name: &str) -> Value {
        let id = government::valid(self.w, self.c, id);
        let shown = id.map_or_else(|| if name.is_empty() { self.t("politics.unnamed") } else { name.to_string() }, |p| self.w.person(p).name());
        json!({"id": id, "name": shown})
    }
    fn party(&self, i: u8) -> Value {
        let q = &self.pol().parties[i as usize];
        json!({"id": i, "ref": EntityRef::Party(self.c, i), "name": self.name(EntityRef::Party(self.c, i)), "short": q.short, "color": q.color})
    }
    fn describe(&self, ops: &[LawOp]) -> Vec<String> { laws::describe_ops_for(self.w, self.ctx.data, Some(self.c), self.lang, ops) }
    fn pledges(&self) -> Vec<Value> {
        self.pol().pledges.iter().map(|x| json!({
            "to": x.to.map(|i| self.party(i)), "made": x.made, "due": x.due, "kept": x.kept,
            "text": match &x.what {
                PledgeKind::Law { ops } => self.describe(ops).join(" "),
                PledgeKind::Office { office } => self.t("pledge.office").replace("{office}", &self.t(&format!("office.{}", office.id()))),
                PledgeKind::Region { region, money } => self.t("pledge.region").replace("{region}", &self.name(EntityRef::Region(*region))).replace("{money}", &format!("{money:.0}")),
                PledgeKind::Bill { bill } => self.t("pledge.bill").replace("{title}", self.pol().bills.iter().find(|b| b.id == *bill).map_or("", |b| &b.title)),
            }
        })).collect()
    }

    fn government(&self) -> Value {
        let (w, p) = (self.w, self.pol());
        let kind = |o: Office| p.portfolio.iter().find(|x| x.0 == o).map(|x| self.party(x.1));
        let offices: Vec<Value> = Office::ALL.iter().map(|o| {
            let h = government::valid(w, self.c, p.holder(*o));
            let mut v = json!({"id": o.id(), "name": self.t(&format!("office.{}", o.id())), "party": kind(*o), "person": h.map(|h| self.person(Some(h), ""))});
            if self.sees { v["competence"] = json!(government::competence(w, self.ctx.data, self.c, *o)); v["opinion"] = json!(h.map(|h| w.person(h).opinion_of(EntityRef::Country(self.c)))); }
            v
        }).collect();
        let last = |x: &Government| json!({"leader": if x.leader_name.is_empty() { self.t("politics.unnamed") } else { x.leader_name.clone() }, "since": x.since, "until": x.until, "score": x.score, "grades": self.grades(&x.grades), "fall": x.fall.as_ref().map(|f| self.t(&format!("why.fall.{f}")))});
        let mut v = json!({
            "regime": laws::regime_id(p.regime), "regime_name": self.t(&format!("regime.{}", laws::regime_id(p.regime))), "democratic": p.regime.democratic(),
            "leader": self.person(Some(p.government.leader), &p.government.leader_name), "since": p.government.since,
            "coalition": p.government.coalition.iter().map(|i| self.party(*i)).collect::<Vec<_>>(), "seats": p.coalition_seats(), "majority": government::majority(p), "seats_total": p.seats_total,
            "president": p.presidency.as_ref().map(|x| json!({"person": self.person(x.person, &x.name), "party": x.party.map(|i| self.party(i)), "next": x.next, "powers": x.powers, "veto_override": x.veto_override})),
            "ruler": p.ruler.as_ref().map(|x| json!({"person": self.person(x.person, &x.name), "born": x.born, "heir": x.heir.as_ref().map(|h| self.person(h.person, &h.name)), "clarity": x.clarity})),
            "offices": offices, "next_election": p.next_election, "term_months": p.term_months, "emergency": p.emergency, "forming": p.forming,
            "approval": p.approval, "stability": p.stability, "legitimacy": p.legitimacy, "past": p.past.iter().rev().map(last).collect::<Vec<_>>(),
        });
        if self.sees {
            v["capital"] = json!(p.capital);
            v["capital_gain"] = json!(p.capital_gain);
            v["delegated"] = json!(p.delegated);
            v["domains"] = json!(actions::DOMAINS.iter().map(|d| json!({"id": d, "name": self.t(&format!("domain.{d}")), "office": agenda::office_for(d).id(), "delegated": p.delegated.iter().any(|x| x == d)})).collect::<Vec<_>>());
            v["pledges"] = json!(self.pledges());
            v["last_address"] = json!(p.last_address);
        }
        v
    }
    fn parties(&self) -> Value {
        let (co, p) = (self.co(), self.pol());
        json!(p.parties.iter().enumerate().map(|(i, q)| {
            let e = support::electorate(co, i);
            let mut voters: Vec<(usize, f64)> = e.iter().copied().enumerate().collect();
            voters.sort_by(|a, b| b.1.total_cmp(&a.1));
            let mut v = self.party(i as u8);
            let more = json!({
                "views": q.views, "seats": q.seats, "vote": q.vote, "polls": q.polls, "relation": q.relation, "cohesion": q.cohesion, "banned": q.banned, "outcast": q.outcast, "governing": p.governing(i as u8), "leads": government::lead(p) == Some(i as u8),
                "leader": self.person(q.leader, &q.leader_name),
                "voters": voters.iter().take(4).map(|(k, s)| json!({"group": GroupKind::ALL[*k].id(), "name": self.t(&format!("group.{}", GroupKind::ALL[*k].id())), "share": s})).collect::<Vec<_>>(),
                "strongholds": q.strongholds.iter().filter(|s| s.1 > 0.0).map(|s| self.name(EntityRef::Region(s.0))).collect::<Vec<_>>(),
            });
            if let (Some(a), Some(b)) = (v.as_object_mut(), more.as_object()) { a.extend(b.clone()); }
            if self.sees && p.regime.needs_majority() && !p.governing(i as u8) { v["join_will"] = json!(agenda::join_will(p, i as u8)); }
            v
        }).collect::<Vec<_>>())
    }
    fn parliament(&self) -> Value {
        let p = self.pol();
        json!({"name": if self.lang == "pl" { &p.chamber.name_pl } else { &p.chamber.name_en }, "seats_total": p.seats_total, "majority": government::majority(p), "constitutional": (p.seats_total as f64 * p.chamber.constitutional.max(0.5)).ceil(),
            "voting": p.chamber.voting, "threshold": p.chamber.threshold, "coalition_seats": p.coalition_seats(), "next_election": p.next_election, "parties": self.parties(),
            "bills": p.bills.iter().filter(|b| b.stage == BillStage::Debate).map(|b| self.bill(b, false)).collect::<Vec<_>>()})
    }
    pub fn forecast(&self, f: &Forecast) -> Value {
        let p = self.pol();
        json!({"yes": f.yes, "no": f.no, "needed": f.needed, "passes": f.passes(), "chance": f.chance(p.seats_total), "veto": f.veto, "override_needed": f.override_needed,
            "parties": f.parties.iter().filter(|s| p.parties[s.party as usize].seats > 0).map(|s| json!({"party": self.party(s.party), "seats": p.parties[s.party as usize].seats, "yes": s.yes, "score": s.score, "for": s.share >= 0.5,
                "reasons": s.reasons.iter().take(5).map(|r| json!({"text": match r.who { Some(e) => format!("{}: {}", self.t(&r.key), self.name(e)), None => self.t(&r.key) }, "value": r.value})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "rebels": f.rebels.iter().map(|r| json!({"person": self.person(Some(r.person), ""), "yes": r.yes, "votes": r.votes, "text": if self.sees || !matches!(r.key.as_str(), "why.vote.blackmail" | "why.vote.bribe") { self.t(&r.key) } else { self.t("why.vote.conscience") }})).collect::<Vec<_>>()})
    }
    fn bill(&self, b: &Bill, full: bool) -> Value {
        let (w, data) = (self.w, self.ctx.data);
        let mut v = json!({"id": b.id, "title": b.title, "text": b.text, "changes": self.describe(&b.ops), "unsupported": b.unsupported, "stage": b.stage, "introduced": b.introduced, "vote_on": b.vote_on, "government": b.government,
            "proposer": {"ref": b.proposer, "name": self.name(b.proposer)}, "constitutional": parliament::constitutional(&b.ops), "deals": b.support.iter().map(|x| self.party(x.0)).collect::<Vec<_>>()});
        if let Some(r) = &b.result {
            v["result"] = json!({"yes": r.yes, "no": r.no, "needed": r.needed, "veto_overridden": r.veto_overridden,
                "parties": r.by_party.iter().enumerate().filter(|(i, _)| *i < self.pol().parties.len()).map(|(i, y)| json!({"party": self.party(i as u8), "yes": y})).collect::<Vec<_>>(),
                "rebels": r.rebels.iter().map(|x| json!({"person": self.person(Some(x.0), ""), "yes": x.1, "text": if self.sees || !matches!(x.2.as_str(), "why.vote.blackmail" | "why.vote.bribe") { self.t(&x.2) } else { self.t("why.vote.conscience") }})).collect::<Vec<_>>()});
        }
        if b.stage == BillStage::Debate {
            let ex = if full { self.ctx.exposure(w, self.c, &b.ops) } else { vec![] };
            let f = parliament::forecast(w, data, self.c, &b.ops, Sponsor::of(b), &b.support, &ex);
            if full { v["ops"] = json!(b.ops); v["forecast"] = self.forecast(&f); v["exposure"] = self.exposures(&ex); } else { v["chance"] = json!(f.chance(self.pol().seats_total)); v["yes"] = json!(f.yes); v["needed"] = json!(f.needed); }
        }
        v
    }
    fn exposures(&self, ex: &[Exposure]) -> Value { json!(ex.iter().filter(|x| x.magnitude.abs() > 0.02).take(16).map(|x| json!({"ref": x.target, "name": self.name(x.target), "magnitude": x.magnitude, "money": x.money, "text": self.t(&x.key)})).collect::<Vec<_>>()) }
    fn laws(&self) -> Value {
        json!(self.pol().laws.iter().rev().map(|l| json!({"id": l.cause, "title": l.title, "date": l.date, "decree": l.decree, "repealed": l.repealed, "changes": self.describe(&l.ops), "reversible": !l.previous.is_empty() && !l.repealed})).collect::<Vec<_>>())
    }
    fn elections(&self) -> Value {
        let p = self.pol();
        json!({"next": p.next_election, "president_next": p.presidency.as_ref().map(|x| x.next), "polls": p.parties.iter().enumerate().map(|(i, q)| json!({"party": self.party(i as u8), "polls": q.polls, "vote": q.vote})).collect::<Vec<_>>(),
            "past": p.elections.iter().rev().map(|e| { let mut v = json!({"date": e.date, "kind": e.kind, "kind_name": self.t(match e.kind { ElectionKind::Parliament => "election.parliament", ElectionKind::President => "election.president", ElectionKind::Congress => "election.congress" }), "turnout": e.turnout, "winner": e.winner.map(|i| self.party(i)), "votes": e.votes, "seats": e.seats}); if self.sees { v["fraud"] = json!(e.fraud); } v }).collect::<Vec<_>>()})
    }
    fn pillars(&self) -> Value {
        let (co, p) = (self.co(), self.pol());
        let known = p.plot.as_ref().filter(|x| x.exposure >= 0.45);
        let risk = power::threat(co);
        json!({
            "pillars": (0..4).map(|i| { let k = power::pillar_key(p, i); json!({"id": k.trim_start_matches("pillar."), "name": self.t(&k), "loyalty": p.pillars[i], "power": p.pillar_power[i],
                "why": co.explain.sum(&format!("pillar.{}", power::PILLARS[i]), 12).iter().take(5).map(|x| json!({"text": self.t(&x.key), "value": x.value})).collect::<Vec<_>>()}) }).collect::<Vec<_>>(),
            "coup_risk": p.coup_risk, "coup_parts": risk.parts.iter().filter(|x| x.1.abs() > 1e-3).map(|(k, v)| json!({"text": self.t(k), "value": v})).collect::<Vec<_>>(), "revolt": p.revolt,
            "plot": known.map(|x| json!({"pillar": power::pillar_key(p, x.pillar as usize).trim_start_matches("pillar."), "since": x.since, "known": x.exposure.min(1.0)})),
            "grievances": GroupKind::ALL.iter().map(|g| json!({"group": g.id(), "name": self.t(&format!("group.{}", g.id())), "value": p.grievances[g.i()]})).collect::<Vec<_>>(),
        })
    }
    fn grades(&self, g: &[(String, f64)]) -> Value { json!(g.iter().map(|(k, v)| json!({"id": k, "name": self.t(&format!("grade.{k}")), "value": v, "text": self.t(&format!("grade.{k}.{}", band(*v)))})).collect::<Vec<_>>()) }
    fn assessment(&self) -> Value {
        let (w, co, p) = (self.w, self.co(), self.pol());
        let first = p.past.first().unwrap_or(&p.government);
        let trend = self.ctx.data.countries[self.c.i()].ind("growth");
        let months = w.date.months_since(first.since).max(1);
        let grades = government::grades(co, &first.start, months, trend, None);
        let total = government::total(&grades);
        let now = government::grades(co, &p.government.start, w.date.months_since(p.government.since).max(1), trend, government::kept_share(p, false));
        let mut sorted = grades.clone();
        sorted.sort_by(|a, b| b.1.total_cmp(&a.1));
        let label = |x: Option<&(String, f64)>| x.map_or(String::new(), |x| self.t(&format!("grade.{}", x.0)).to_lowercase());
        let falls = p.past.iter().filter(|g| !matches!(g.fall.as_deref(), Some("election" | "succession" | "term"))).count();
        let mut verdict = vec![self.t(&format!("assessment.{}", band(total))).replace("{country}", &self.name(EntityRef::Country(self.c))).replace("{years}", &format!("{}", (months + 6) / 12))];
        verdict.push(self.t("assessment.best").replace("{best}", &label(sorted.first())).replace("{worst}", &label(sorted.last())));
        verdict.extend(sorted.iter().map(|(k, v)| self.t(&format!("grade.{k}.{}", band(*v)))));
        verdict.push(self.t(if falls == 0 { "assessment.calm" } else { "assessment.falls" }).replace("{n}", &falls.to_string()).replace("{all}", &(p.past.len() + 1).to_string()));
        json!({"score": total, "months": months, "edited": w.settings.edited, "grades": self.grades(&grades), "verdict": verdict.join(" "), "current_government": {"score": government::total(&now), "grades": self.grades(&now)},
            "governments": p.past.iter().map(|g| json!({"leader": if g.leader_name.is_empty() { self.t("politics.unnamed") } else { g.leader_name.clone() }, "since": g.since, "until": g.until, "score": g.score, "fall": g.fall.as_ref().map(|f| self.t(&format!("why.fall.{f}")))})).collect::<Vec<_>>()})
    }
    fn policies(&self) -> Value {
        let (co, data) = (self.co(), self.ctx.data);
        json!(data.policies.iter().enumerate().map(|(i, d)| { let v = co.policies[i]; json!({"id": d.id, "name": if self.lang == "pl" { &d.name_pl } else { &d.name_en }, "domain": d.domain, "domain_name": self.t(&format!("domain.{}", d.domain)), "unit": d.unit, "min": d.min, "max": d.max, "value": v, "shown": laws::format_value(data, self.lang, d, v), "usual": co.politics.norms.get(i),
            "decree": laws::decree_cost(co, data, self.w.date, &[LawOp::SetPolicy { policy: d.id.clone(), value: if v < d.max { d.max } else { d.min } }])}) }).collect::<Vec<_>>())
    }
}
fn band(x: f64) -> usize { match x { x if x < 30.0 => 0, x if x < 44.0 => 1, x if x < 56.0 => 2, x if x < 70.0 => 3, _ => 4 } }

pub fn query(w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> {
    let country = params["country"].as_str().and_then(|k| ctx.data.find_country(k).or(match k.parse() { Ok(EntityRef::Country(c)) => Some(c), _ => None })).or(params["country"].as_u64().map(|i| CountryId(i as u16))).or(viewer.country);
    let lang = params["lang"].as_str().unwrap_or(&w.settings.lang);
    const METHODS: [&str; 15] = ["government", "parliament", "parties", "bills", "bill", "forecast", "laws", "elections", "pillars", "assessment", "policies", "draft", "wishes", "offer", "people"];
    if !METHODS.contains(&method) { return None; }
    let Some(c) = country.filter(|c| c.i() < w.countries.len()) else { return Some(Err("podaj państwo".into())) };
    let q = Q { w, ctx, c, sees: viewer.sees(c), lang };
    let p = q.pol();
    let private = || if q.sees { Ok(()) } else { Err("tego o obcym państwie nie wiadomo".to_string()) };
    let party = || params["party"].as_u64().or(params["party"].as_str().and_then(|s| match s.parse() { Ok(EntityRef::Party(k, i)) if k == c => Some(i as u64), _ => None })).filter(|i| (*i as usize) < p.parties.len()).map(|i| i as u8).ok_or("nieznana partia".to_string());
    let bill = || params["bill"].as_u64().and_then(|i| p.bills.iter().find(|b| b.id as u64 == i)).ok_or("nie ma takiego projektu".to_string());
    let answer = || -> Result<Value, String> {
        Ok(match method {
            "government" => q.government(),
            "parliament" => q.parliament(),
            "parties" => q.parties(),
            "bills" => json!(p.bills.iter().rev().map(|b| q.bill(b, false)).collect::<Vec<_>>()),
            "bill" => q.bill(bill()?, true),
            "forecast" => {
                private()?;
                let ops = actions::parse_ops(w, ctx.data, c, &params["ops"])?;
                let ex = ctx.exposure(w, c, &ops);
                let f = parliament::forecast(w, ctx.data, c, &ops, Sponsor::GOVERNMENT, &[], &ex);
                json!({"ops": ops, "changes": q.describe(&ops), "forecast": q.forecast(&f), "exposure": q.exposures(&ex), "budget": -laws::fiscal(q.co(), ctx.data, &ops) * q.co().econ.m.gdp, "size": laws::size(q.co(), ctx.data, &ops), "cost": agenda::bill_cost(q.co(), ctx.data, &ops), "decree": laws::decree_cost(q.co(), ctx.data, w.date, &ops)})
            }
            "laws" => q.laws(),
            "elections" => q.elections(),
            "pillars" => { private()?; q.pillars() }
            "assessment" => q.assessment(),
            "policies" => q.policies(),
            "draft" => {
                let text = params["text"].as_str().ok_or("podaj tekst")?;
                let (ops, unsupported) = laws::draft_from_text(w, ctx.data, c, text);
                let title = if ops.is_empty() { String::new() } else { agenda::title(w, ctx.data, &ops) };
                json!({"title": title, "changes": q.describe(&ops), "ops": ops, "unsupported": unsupported})
            }
            "wishes" => { let i = party()?; json!(agenda::wishes(w, ctx.data, c, i).iter().map(|x| json!({"ops": x.ops, "changes": q.describe(&x.ops), "value": x.ideology})).collect::<Vec<_>>()) }
            "offer" => { private()?; json!(agenda::best_offer(w, ctx.data, c, bill()?, party()?).map(|x| json!({"params": x.0, "cost": x.1}))) }
            _ => {
                let mut v: Vec<&Person> = w.people.iter().filter(|x| x.country == c && x.active() && x.roles.iter().any(|r| matches!(r, Role::Politician | Role::Mp | Role::Minister | Role::Officer | Role::Spy | Role::Banker))).collect();
                v.sort_by(|a, b| b.influence.total_cmp(&a.influence).then(a.id.cmp(&b.id)));
                json!(v.iter().take(80).map(|x| json!({"id": x.id, "ref": EntityRef::Person(x.id), "name": x.name(), "party": x.party.filter(|i| (*i as usize) < p.parties.len()).map(|i| q.party(i)), "office": x.office.map(|o| o.id()), "roles": x.roles, "competence": if q.sees { Some(x.traits.competence) } else { None }, "opinion": if q.sees { Some(x.opinion_of(EntityRef::Country(c))) } else { None }})).collect::<Vec<_>>())
            }
        })
    };
    Some(answer())
}
