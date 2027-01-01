use crate::{actions, agenda, appeal, government, laws, parliament::{self, Forecast, Sponsor}, parties, power, reform::{self, Crowd}, speech, support};
use ni_core::prelude::*;

pub struct Q<'a> { pub w: &'a World, pub ctx: &'a Ctx<'a>, pub c: CountryId, pub sees: bool, pub knows: bool, pub eye: Viewer, pub lang: &'a str }

impl Q<'_> {
    pub fn t(&self, key: &str) -> String { self.ctx.data.text(self.lang, key).to_string() }
    fn name(&self, e: EntityRef) -> String { self.w.name(self.ctx.data, e, self.lang) }
    fn co(&self) -> &Country { self.w.country(self.c) }
    pub fn pol(&self) -> &Politics { &self.co().politics }
    pub fn late(&self) -> &Country { self.w.late().country(self.c) }
    fn person(&self, id: Option<PersonId>, name: &str) -> Value {
        let id = government::valid(self.w, self.c, id);
        let shown = id.map_or_else(|| if name.is_empty() { self.t("politics.unnamed") } else { spelled(name, self.lang).to_string() }, |p| self.w.person(p).called(self.lang));
        json!({"id": id, "name": shown})
    }
    pub fn party(&self, i: u8) -> Value {
        let q = &self.pol().parties[i as usize];
        json!({"id": i, "ref": EntityRef::Party(self.c, i), "name": self.name(EntityRef::Party(self.c, i)), "short": q.short, "color": q.color, "views": q.views})
    }
    fn describe(&self, ops: &[LawOp]) -> Vec<String> { laws::describe_ops_for(self.w, self.ctx.data, Some(self.c), self.lang, ops) }
    fn pledges(&self) -> Vec<Value> {
        self.pol().pledges.iter().map(|x| json!({
            "to": x.to.map(|i| self.party(i)), "who": x.who.map(|i| json!({"ref": EntityRef::Person(i), "name": self.name(EntityRef::Person(i))})), "made": x.made, "due": x.due, "kept": x.kept,
            "text": government::pledge_text(self.w, self.ctx.data, self.lang, self.c, &x.what),
        })).collect()
    }

    fn government(&self) -> Value {
        let (w, p) = (self.w, self.pol());
        let kind = |o: Office| p.portfolio.iter().find(|x| x.0 == o).map(|x| self.party(x.1));
        let offices: Vec<Value> = Office::ALL.iter().map(|o| {
            let h = government::valid(w, self.c, p.holder(*o));
            let mut v = json!({"id": o.id(), "name": self.t(&format!("office.{}", o.id())), "party": kind(*o), "person": h.map(|h| self.person(Some(h), ""))});
            if self.sees { v["competence"] = json!(government::shown_competence(w, self.ctx.data, self.eye, self.c, *o)); v["opinion"] = json!(h.map(|h| w.person(h).opinion_of(EntityRef::Country(self.c)))); }
            v
        }).collect();
        let last = |x: &Government| json!({"leader": if x.leader_name.is_empty() { self.t("politics.unnamed") } else { spelled(&x.leader_name, self.lang).to_string() }, "since": x.since, "until": x.until, "score": x.score, "grades": self.grades(&x.grades), "fall": x.fall.as_ref().map(|f| self.t(&format!("why.fall.{f}")))});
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
            v["pledges"] = json!(self.pledges());
            v["last_address"] = json!(p.last_address);
        }
        v
    }
    fn pressure(&self) -> Value {
        let (w, co, p) = (self.w, self.co(), self.pol());
        let u = appeal::unmet(w, self.ctx, self.c);
        let group = |k: u8| { let id = GroupKind::ALL[k as usize].id(); (id, self.t(&format!("group.{id}"))) };
        let crowd: Vec<PersonId> = w.people.iter().filter(|x| x.country == self.c && x.active()).map(|x| x.id).collect();
        let s = &co.services;
        let known = |x: PersonId| 0.5 * s.counter + s.dossiers.get(&x).copied().unwrap_or(0.0) as f64 + 0.6 * w.person(x).influence;
        let who: Vec<Value> = parties::founder(w, self.ctx.data, self.c, &crowd, &u).into_iter().take(6).filter(|x| x.0 > 0.3 && known(x.1) > 0.45).take(4).map(|(s, x)| json!({"person": self.person(Some(x), ""), "ready": s > crate::rules::rules(self.ctx.data).founding.resolve, "readiness": (s / crate::rules::rules(self.ctx.data).founding.resolve).min(1.5), "confidence": known(x).min(1.0)})).collect();
        json!({
            "value": p.unmet, "level": u.level, "barrier": u.barrier, "rising": u.level > u.barrier, "room": parties::room(p, self.ctx.data), "threshold": p.chamber.threshold,
            "parts": u.parts.iter().map(|(k, v)| json!({"text": self.t(k), "value": v})).collect::<Vec<_>>(),
            "groups": u.groups.iter().take(5).map(|(k, x, s)| { let g = group(*k); json!({"group": g.0, "name": g.1, "unmet": x, "share": s}) }).collect::<Vec<_>>(),
            "region": u.region.filter(|x| x.1 > 1.1).map(|x| json!({"ref": EntityRef::Region(x.0), "name": self.name(EntityRef::Region(x.0)), "ratio": x.1})),
            "issue": u.issue.as_ref().map(|x| json!({"id": x.0, "name": self.t(&x.0), "weight": x.1})),
            "views": u.views, "founders": who,
            "underground": p.parties.iter().enumerate().filter(|(_, q)| q.banned && q.dissolved.is_none()).map(|(i, q)| { let mut v = self.party(i as u8); v["strength"] = json!(q.cells); v["leader"] = self.person(q.leader, &q.leader_name); v }).collect::<Vec<_>>(),
            "waiting": p.parties.iter().enumerate().filter(|(_, q)| q.pending.is_some() && q.dissolved.is_none()).map(|(i, q)| { let mut v = self.party(i as u8); v["date"] = json!(q.pending); v }).collect::<Vec<_>>(),
        })
    }
    fn parties(&self, all: bool) -> Value {
        let (co, p) = (self.co(), self.pol());
        let me = if self.sees { Some(self.c) } else { None };
        json!(p.parties.iter().enumerate().filter(|x| all || x.1.dissolved.is_none()).map(|(i, q)| {
            let e = support::electorate(co, i);
            let new = self.late().politics.parties.get(i).unwrap_or(q);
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
            let mut owns: Vec<(&String, f64)> = new.issues.iter().map(|(k, x)| (k, *x)).filter(|x| x.1 > 0.4).collect();
            owns.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
            let mut why: Vec<(&String, f64)> = new.drivers.iter().map(|(k, x)| (k, *x)).filter(|x| x.1.abs() > 0.02).collect();
            why.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(b.0)));
            let mut backers: Vec<Value> = self.w.ties.of(EntityRef::Party(self.c, i as u8)).filter(|t| t.kind == TieKind::Funds && (!t.hidden || me.is_some_and(|c| t.known_to.contains(&c)))).map(|t| json!({"ref": t.to, "name": self.name(t.to), "strength": t.strength, "hidden": t.hidden})).collect();
            backers.truncate(6);
            let h = &q.history;
            let o = &q.origin;
            let secret = o.front.filter(|_| self.sees);
            let more = json!({
                "live": q.live(), "founded": q.founded, "dissolved": q.dissolved, "pending": q.pending, "heir": q.heir.map(|h| self.party(h)), "list": q.list.map(|h| self.party(h)),
                "origin": {"kind": o.kind, "name": self.t(&format!("party.kind.{}", o.kind)), "founder": (o.founder.is_some() || !o.founder_name.is_empty()).then(|| self.person(o.founder, &o.founder_name)), "from": o.from.iter().map(|x| self.party(*x)).collect::<Vec<_>>(), "issue": o.issue.as_ref().map(|k| self.t(k)), "region": o.region.map(|r| self.name(EntityRef::Region(r))), "cause": o.cause, "op": secret},
                "former": q.former.iter().map(|f| json!({"until": f.0, "name": if self.lang == "pl" { &f.1 } else { &f.2 }})).collect::<Vec<_>>(),
                "trend": h[h.len().saturating_sub(12)..].to_vec(), "owns": owns.iter().take(3).map(|(k, x)| json!({"issue": k, "name": self.t(&format!("issue.{k}")), "value": x})).collect::<Vec<_>>(),
                "drivers": why.iter().map(|(k, x)| json!({"text": self.t(k), "value": x})).collect::<Vec<_>>(), "backers": backers, "underground": if q.banned { q.cells } else { 0.0 }, "scandal": q.taint, "split_risk": if self.sees { Some(q.rift.min(1.0)) } else { None },
            });
            if let (Some(a), Some(b)) = (v.as_object_mut(), more.as_object()) { a.extend(b.clone()); }
            if self.sees && p.regime.needs_majority() && !p.governing(i as u8) { v["join_will"] = json!(agenda::join_will(self.w, self.ctx.data, self.c, i as u8)); }
            v
        }).collect::<Vec<_>>())
    }
    fn parliament(&self) -> Value {
        let p = self.pol();
        json!({"name": if self.lang == "pl" { &p.chamber.name_pl } else { &p.chamber.name_en }, "seats_total": p.seats_total, "majority": government::majority(p), "constitutional": (p.seats_total as f64 * p.chamber.constitutional.max(0.5)).ceil(),
            "voting": p.chamber.voting, "threshold": p.chamber.threshold, "coalition_seats": p.coalition_seats(), "next_election": p.next_election, "parties": self.parties(false),
            "bills": p.bills.iter().filter(|b| b.stage == BillStage::Debate).map(|b| self.bill(b, false)).collect::<Vec<_>>()})
    }
    pub fn forecast(&self, f: &Forecast) -> Value {
        let p = self.pol();
        json!({"yes": f.yes, "no": f.no, "needed": f.needed, "passes": f.passes(), "chance": f.chance(self.ctx.data, p.seats_total), "veto": f.veto, "override_needed": f.override_needed, "upper": f.upper.as_ref().map(|u| crate::powers::view::tally(self.w, self.ctx, self.c, self.lang, self.sees, u)), "president": f.president.as_ref().map(|s| crate::powers::view::signature(self.w, self.ctx, self.c, self.lang, s)),
            "parties": f.parties.iter().filter(|s| p.parties[s.party as usize].seats > 0).map(|s| json!({"party": self.party(s.party), "seats": p.parties[s.party as usize].seats, "yes": s.yes, "score": s.score, "for": s.share >= 0.5,
                "reasons": s.reasons.iter().take(5).map(|r| json!({"text": match r.who { Some(e) => format!("{}: {}", self.t(&r.key), self.name(e)), None => self.t(&r.key) }, "value": r.value})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "rebels": f.rebels.iter().map(|r| json!({"person": self.person(Some(r.person), ""), "yes": r.yes, "votes": r.votes, "text": if self.sees || !matches!(r.key.as_str(), "why.vote.blackmail" | "why.vote.bribe") { self.t(&r.key) } else { self.t("why.vote.conscience") }})).collect::<Vec<_>>()})
    }
    fn bill(&self, b: &Bill, full: bool) -> Value {
        let (w, data) = (self.w, self.ctx.data);
        let mut v = json!({"id": b.id, "title": b.title, "text": b.text, "changes": self.describe(&b.ops), "unsupported": b.unsupported, "stage": b.stage, "introduced": b.introduced, "vote_on": b.vote_on, "government": b.government,
            "proposer": {"ref": b.proposer, "name": self.name(b.proposer)}, "constitutional": parliament::constitutional(self.co(), data, &b.ops), "path": crate::powers::view::path(self.w, self.ctx, self.c, self.lang, b), "deals": b.support.iter().filter(|x| x.0 != PRESIDENT).map(|x| self.party(x.0)).collect::<Vec<_>>()});
        if let Some(r) = &b.result {
            v["result"] = json!({"yes": r.yes, "no": r.no, "needed": r.needed, "veto_overridden": r.veto_overridden,
                "parties": r.by_party.iter().enumerate().filter(|(i, _)| *i < self.pol().parties.len()).map(|(i, y)| json!({"party": self.party(i as u8), "yes": y})).collect::<Vec<_>>(),
                "rebels": r.rebels.iter().map(|x| json!({"person": self.person(Some(x.0), ""), "yes": x.1, "text": if self.sees || !matches!(x.2.as_str(), "why.vote.blackmail" | "why.vote.bribe") { self.t(&x.2) } else { self.t("why.vote.conscience") }})).collect::<Vec<_>>()});
        }
        if b.stage == BillStage::Debate {
            let ex = self.ctx.exposure(w, self.c, &b.ops);
            let f = parliament::forecast(w, data, self.c, &b.ops, Sponsor::of(b), &b.support, &ex);
            if full { v["ops"] = json!(b.ops); v["parts"] = laws::parts(w, data, self.c, self.lang, &b.ops); v["forecast"] = self.forecast(&f); v["exposure"] = self.exposures(&ex); } else { v["chance"] = json!(f.chance(self.ctx.data, self.pol().seats_total)); v["yes"] = json!(f.yes); v["needed"] = json!(f.needed); }
        }
        v
    }
    fn exposures(&self, ex: &[Exposure]) -> Value { json!(ex.iter().filter(|x| x.magnitude.abs() > 0.02).take(16).map(|x| json!({"ref": x.target, "name": self.name(x.target), "magnitude": x.magnitude, "money": x.money, "text": self.t(&x.key)})).collect::<Vec<_>>()) }
    fn laws(&self) -> Value {
        json!(self.pol().laws.iter().rev().map(|l| json!({"id": l.cause, "title": l.title, "date": l.date, "decree": l.decree, "repealed": l.repealed, "changes": self.describe(&l.ops), "reversible": !l.previous.is_empty() && !l.repealed})).collect::<Vec<_>>())
    }
    fn institutions(&self) -> Value {
        let (co, data) = (self.co(), self.ctx.data);
        let x = Crowd::of(co);
        let pl = self.lang == "pl";
        let i = &co.institutions;
        let setup = |s: &Setup| json!({"provider": s.provider, "provider_name": self.t(&format!("provider.{}", s.provider.id())), "funding": s.funding, "funding_name": self.t(&format!("funding.{}", s.funding.id())), "access": s.access, "access_name": self.t(&format!("access.{}", s.access.id())), "scope": s.scope});
        let title = |cause: Option<CauseId>| cause.and_then(|k| co.politics.laws.iter().find(|l| l.cause == k)).map(|l| l.title.clone());
        let list: Vec<Value> = data.book.institutions.iter().filter_map(|d| {
            let s = i.list.get(&d.id)?;
            let cover = if s.base > 0.0 { s.covered } else { reform::reach(d, &s.now, &x) };
            Some(json!({"id": d.id, "name": if pl { &d.name_pl } else { &d.name_en }, "office": d.office, "now": setup(&s.now), "before": s.before.as_ref().map(setup), "since": s.since, "until": s.until, "law": title(s.cause),
                "service": if s.base > 0.0 { (s.service / s.base).min(1.5) } else { 1.0 }, "quality": s.quality, "disorder": s.disorder, "staff": self.late().institutions.list.get(&d.id).map_or(s.staff, |s| s.staff), "morale": s.morale, "guaranteed": d.guaranteed, "acquired_rights": s.vested,
                "covered": GroupKind::ALL.iter().map(|g| json!({"group": g.id(), "name": self.t(&format!("group.{}", g.id())), "value": cover[g.i()]})).collect::<Vec<_>>()}))
        }).collect();
        let k = co.currency.per_usd;
        json!({"institutions": list, "currency": co.currency.code,
            "rules": co.measures.iter().filter(|m| reform::is_brick(&m.op) && !matches!(m.op, LawOp::Institution { .. })).map(|m| { let (world, economy) = reform::status(co, data, &x, &m.op); json!({"id": reform::subject_key(data, &m.op), "text": self.describe(std::slice::from_ref(&m.op))[0], "since": m.since, "law": title(Some(m.cause)), "world": world.id(), "economy": economy.id(), "symbolic": world == reform::Reach::Nothing && economy == reform::Reach::Nothing}) }).collect::<Vec<_>>(),
            "flows": i.flows.iter().map(|(n, v)| json!({"id": n, "name": self.t(&n.replace("payout.", "institution.")), "month": v * k})).collect::<Vec<_>>(),
            "black_market": i.black.iter().map(|(n, v)| json!({"id": n, "name": self.t(&if data.find_good(n).is_some() { format!("good.{n}") } else { format!("matter.ban.{n}") }), "year": v * k})).collect::<Vec<_>>(),
            "effects": i.effects.iter().filter(|e| e.1.abs() > 0.001).map(|(n, v)| json!({"id": n, "name": self.t(&format!("effect.{n}")), "value": v})).collect::<Vec<_>>(),
            "mood": GroupKind::ALL.iter().map(|g| json!({"group": g.id(), "name": self.t(&format!("group.{}", g.id())), "value": i.mood[g.i()]})).collect::<Vec<_>>(),
            "reasons": i.reasons.iter().map(|(n, v, c)| json!({"id": n, "name": self.t(n), "value": v, "law": title(*c)})).collect::<Vec<_>>(),
            "phases": i.phases.iter().map(|f| json!({"policy": f.policy, "name": data.find_policy(&f.policy).map(|p| { let d = &data.policies[p.i()]; if pl { &d.name_pl } else { &d.name_en } }), "from": f.from, "to": f.to, "since": f.since, "months": f.months})).collect::<Vec<_>>(),
            "payouts": i.payouts.iter().map(|p| json!({"institution": p.institution, "name": self.t(&format!("institution.{}", p.institution)), "month": p.monthly * k, "until": p.until})).collect::<Vec<_>>()})
    }
    fn bricks(&self) -> Value {
        let (co, data) = (self.co(), self.ctx.data);
        let pl = self.lang == "pl";
        let mean = Crowd::of(co).mean;
        let words = |kind: &str, ids: &[&str]| ids.iter().map(|i| json!({"id": i, "name": self.t(&format!("{kind}.{i}"))})).collect::<Vec<_>>();
        let of = |kind: &str| data.book.of(kind).map(|m| json!({"id": m.id, "name": if pl { &m.name_pl } else { &m.name_en }, "unit": m.unit, "side": m.side, "default": if m.unit == "money" { m.default * mean } else { m.default }, "rate": m.rate, "amount": m.amount * mean * if kind == "levy" { 12.0 } else { 1.0 }, "economy": m.economy, "active": co.measures.iter().any(|x| reform::subject_key(data, &x.op) == format!("matter.{kind}.{}", m.id))})).collect::<Vec<_>>();
        json!({"currency": co.currency.code, "per_unit": co.currency.per_usd, "bans": of("ban"), "levies": of("levy"), "benefits": of("benefit"), "limits": of("limit"), "declarations": of("declaration"),
            "providers": words("provider", &Provider::ALL.iter().map(|x| x.id()).collect::<Vec<_>>()), "fundings": words("funding", &Funding::ALL.iter().map(|x| x.id()).collect::<Vec<_>>()), "accesses": words("access", &Access::ALL.iter().map(|x| x.id()).collect::<Vec<_>>()), "rules": words("rule", &Rule::ALL.iter().map(|x| x.id()).collect::<Vec<_>>()), "penalties": words("penalty", &Penalty::ALL.iter().map(|x| x.id()).collect::<Vec<_>>()), "conditions": ni_core::laws::CONDITIONS.iter().filter(|x| !x.is_empty()).map(|i| json!({"id": i, "name": self.t(&format!("condition.{i}"))})).collect::<Vec<_>>()})
    }
    fn elections(&self) -> Value {
        let p = self.pol();
        json!({"next": p.next_election, "president_next": p.presidency.as_ref().map(|x| x.next), "polls": p.parties.iter().enumerate().filter(|x| x.1.live()).map(|(i, q)| json!({"party": self.party(i as u8), "polls": q.polls, "vote": q.vote})).collect::<Vec<_>>(),
            "past": p.elections.iter().rev().map(|e| { let mut v = json!({"date": e.date, "kind": e.kind, "kind_name": self.t(match e.kind { ElectionKind::Parliament => "election.parliament", ElectionKind::President => "election.president", ElectionKind::Congress => "election.congress" }), "turnout": e.turnout, "winner": e.winner.map(|i| self.party(i)), "votes": e.votes, "seats": e.seats, "night": e.night.is_some()}); if let Some(n) = &e.night { v["entries"] = json!(crate::night_view::entries(self, n, &e.seats).into_iter().enumerate().filter(|(i, x)| !x.is_null() && (e.seats.get(*i).is_some_and(|s| *s > 0) || e.votes[*i] >= n.chamber.threshold / 2.0)).map(|(i, x)| json!({"party": self.party(i as u8), "votes": e.votes[i], "seats": e.seats.get(i), "text": x["text"]})).collect::<Vec<_>>()); } if self.sees { v["fraud"] = json!(e.fraud); } v }).collect::<Vec<_>>()})
    }
    fn pillars(&self) -> Value {
        let (co, p) = (self.co(), self.pol());
        let known = p.plot.as_ref().filter(|x| x.exposure >= 0.45);
        let risk = power::threat(co);
        json!({
            "pillars": (0..4).map(|i| { let k = power::pillar_key(p, i); json!({"id": k.trim_start_matches("pillar."), "name": self.t(&k), "loyalty": p.pillars[i], "power": p.pillar_power[i],
                "why": co.explain.sum(&format!("pillar.{}", power::PILLARS[i]), 12).iter().take(5).map(|x| json!({"text": self.t(&x.key), "value": x.value})).collect::<Vec<_>>()}) }).collect::<Vec<_>>(),
            "coup_risk": self.late().politics.coup_risk, "coup_parts": risk.parts.iter().filter(|x| x.1.abs() > 1e-3).map(|(k, v)| json!({"text": self.t(k), "value": v})).collect::<Vec<_>>(), "revolt": p.revolt,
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
            "governments": p.past.iter().map(|g| json!({"leader": if g.leader_name.is_empty() { self.t("politics.unnamed") } else { spelled(&g.leader_name, self.lang).to_string() }, "since": g.since, "until": g.until, "score": g.score, "fall": g.fall.as_ref().map(|f| self.t(&format!("why.fall.{f}")))})).collect::<Vec<_>>()})
    }
    fn policies(&self) -> Value {
        let (co, data) = (self.co(), self.ctx.data);
        json!(data.policies.iter().enumerate().map(|(i, d)| { let v = co.enacted(data, PolicyId(i as u16)); let now = co.politics.delivery.list.iter().rev().find_map(|r| r.steps.iter().find_map(|s| match s { RollStep::Policy { policy, from, to, .. } if *policy == d.id => Some(from + (to - from) * if self.knows || r.done <= 0.0 { r.reach(s.need()) } else { (r.reach(s.need()) * r.told / r.done).min(1.0) }), _ => None })).unwrap_or(co.policies[i]); json!({"id": d.id, "name": if self.lang == "pl" { &d.name_pl } else { &d.name_en }, "domain": d.domain, "domain_name": self.t(&format!("domain.{}", d.domain)), "unit": d.unit, "min": d.min, "max": d.max, "value": v, "shown": laws::format_value(data, self.lang, d, v), "practice": now, "practice_shown": laws::format_value(data, self.lang, d, now), "usual": co.politics.norms.get(i),
            "decree": laws::decree_cost(co, data, self.w.date, &[LawOp::SetPolicy { policy: d.id.clone(), value: if v < d.max { d.max } else { d.min } }])}) }).collect::<Vec<_>>())
    }
}
fn matter_of(q: &Q, o: Office) -> Value { let k = ni_core::model::matter(o); if k.is_empty() { Value::Null } else { json!(q.t(&format!("subject.{k}"))) } }
fn nominee(q: &Q, id: PersonId, o: Office) -> Value {
    let (w, x) = (q.w, q.w.person(id));
    let (a, b) = Skill::of(o);
    let k = x.skills.as_ref();
    let politics = q.pol();
    let refuses = x.opinion_of(EntityRef::Country(q.c)) < -0.35;
    let consent = crate::powers::president::objection(w, q.ctx.data, q.c, o, id).is_some();
    json!({
        "id": EntityRef::Person(id), "name": x.called(q.lang), "female": x.female, "face": x.face, "age": x.age(w.date), "influence": x.influence, "opinion": x.opinion_of(EntityRef::Country(q.c)),
        "party": x.party.filter(|i| (*i as usize) < politics.parties.len()).map(|i| q.party(i)), "office": x.office.filter(|y| *y != o).map(|y| q.t(&format!("office.{}", y.id()))),
        "ability": w.shown_ability(q.eye, id, o), "error": w.error_of(q.eye, id), "marks": [w.shown_skill(q.eye, id, a), w.shown_skill(q.eye, id, b)],
        "school": k.map(|k| q.t(&format!("school.{}", k.school()))), "subject": k.map(|k| q.t(&format!("subject.{}", k.subject()))), "fits": k.map(|k| k.subject() == ni_core::model::matter(o)),
        "months": x.months_in_post(o).round(), "refuses": refuses, "problem": if refuses { Some("this person refuses to work for this government") } else if consent { Some("this nominee will not get consent") } else { None },
    })
}
fn band(x: f64) -> usize { match x { x if x < 30.0 => 0, x if x < 44.0 => 1, x if x < 56.0 => 2, x if x < 70.0 => 3, _ => 4 } }

pub fn query(w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> {
    let country = params["country"].as_str().and_then(|k| ctx.data.find_country(k).or(match k.parse() { Ok(EntityRef::Country(c)) => Some(c), _ => None })).or(params["country"].as_u64().map(|i| CountryId(i as u16))).or(viewer.country);
    let lang = params["lang"].as_str().unwrap_or(&w.settings.lang);
    const METHODS: [&str; 28] = ["trail", "night", "tenure", "mandate", "talks", "ratifying", "candidates", "succession", "rollouts", "plan", "institutions", "bricks", "pressure", "government", "parliament", "parties", "bills", "bill", "forecast", "laws", "elections", "pillars", "assessment", "policies", "draft", "wishes", "offer", "people"];
    if !METHODS.contains(&method) { return None; }
    let Some(c) = country.filter(|c| c.i() < w.countries.len()) else { return Some(Err("choose a country".into())) };
    let q = Q { w, ctx, c, sees: viewer.sees(c), knows: viewer.omniscient, eye: viewer, lang };
    let p = q.pol();
    let private = || if q.sees { Ok(()) } else { Err("this is not known about a foreign country".to_string()) };
    let party = || params["party"].as_u64().or(params["party"].as_str().and_then(|s| match s.parse() { Ok(EntityRef::Party(k, i)) if k == c => Some(i as u64), _ => None })).filter(|i| (*i as usize) < p.parties.len()).map(|i| i as u8).ok_or("unknown party".to_string());
    let bill = || params["bill"].as_u64().and_then(|i| p.bills.iter().find(|b| b.id as u64 == i)).ok_or("there is no such bill".to_string());
    let answer = || -> Result<Value, String> {
        Ok(match method {
            "government" => q.government(),
            "tenure" => crate::standing::view(&q),
            "talks" => crate::formateur::view(&q, params)?,
            "ratifying" => crate::ratify::view(&q),
            "mandate" => { private()?; crate::mandate::view(&q) }
            "parliament" => q.parliament(),
            "parties" => q.parties(params["all"].as_bool().unwrap_or(false)),
            "pressure" => { private()?; q.pressure() }
            "bills" => json!(p.bills.iter().rev().map(|b| q.bill(b, false)).collect::<Vec<_>>()),
            "bill" => q.bill(bill()?, true),
            "forecast" => {
                private()?;
                let ops = actions::parse_ops(w, ctx.data, c, &params["ops"])?;
                let ex = ctx.exposure(w, c, &ops);
                let f = parliament::forecast(w, ctx.data, c, &ops, Sponsor::GOVERNMENT, &[], &ex);
                let court = |bypass: bool| crate::powers::court::risk(q.co(), ctx.data, w.date, &ops, bypass).map(|g| g.iter().map(|x| ctx.data.text(lang, &format!("ground.{x}")).to_string()).collect::<Vec<_>>());
                let decreed = laws::decree_cost(q.co(), ctx.data, w.date, &ops).and_then(|x| court(x > 0.0));
                json!({"court": {"law": court(false), "decree": decreed}, "ops": ops, "changes": q.describe(&ops), "parts": laws::parts(w, ctx.data, c, lang, &ops), "constitutional": parliament::constitutional(q.co(), ctx.data, &ops), "forecast": q.forecast(&f), "exposure": q.exposures(&ex), "felt": crate::mandate::shown(&q, &ops), "budget": -laws::fiscal(q.co(), ctx.data, &ops) * q.co().econ.m.gdp, "size": laws::size(q.co(), ctx.data, &ops), "cost": agenda::bill_cost(q.co(), ctx.data, &ops), "decree": laws::decree_cost(q.co(), ctx.data, w.date, &ops), "decree_capital": laws::decree_capital(q.co(), ctx.data, &ops), "rollout": crate::drive::estimate(w, ctx.data, c, &ops)})
            }
            "laws" => q.laws(),
            "succession" => crate::succession::view(w, ctx, c, q.sees, lang),
            "rollouts" => crate::drive::view(w, ctx, c, q.sees, viewer.omniscient, lang),
            "institutions" => q.institutions(),
            "bricks" => q.bricks(),
            "elections" => q.elections(),
            "night" => crate::night_view::view(&q, params)?,
            "trail" => crate::trail::view(&q),
            "candidates" => {
                private()?;
                let o = params["office"].as_str().and_then(Office::parse).ok_or("unknown office")?;
                let now = government::valid(w, c, p.holder(o));
                let list = government::nominees(w, c, viewer, o);
                json!({"office": o.id(), "name": q.t(&format!("office.{}", o.id())), "skills": <[Skill; 2]>::from(Skill::of(o)).map(|s| json!({"id": s.id(), "name": q.t(&format!("skill.{}", s.id()))})), "subject": matter_of(&q, o), "holder": now.map(|x| nominee(&q, x, o)), "list": list.into_iter().take(params["limit"].as_u64().unwrap_or(24) as usize).map(|x| nominee(&q, x, o)).collect::<Vec<_>>()})
            }
            "pillars" => { private()?; q.pillars() }
            "assessment" => q.assessment(),
            "policies" => q.policies(),
            "plan" => crate::plan::plan(w, ctx, c, lang, params["text"].as_str().ok_or("enter the text")?),
            "draft" => {
                let text = params["text"].as_str().ok_or("enter the text")?;
                let speech::Heard { ops, lost: unsupported, unread } = speech::listen(w, ctx.data, c, text);
                let asked = ops.clone();
                let title = if ops.is_empty() { String::new() } else { agenda::title(w, ctx.data, &ops) };
                let checked = if ops.is_empty() { Ok(vec![]) } else { ni_core::laws::validate(w, ctx.data, c, &ops) };
                let (ops, problem) = match checked { Ok(v) => (v, None), Err(e) => (ops, Some(e)) };
                let same: Vec<usize> = ops.iter().enumerate().filter(|(_, o)| parliament::in_force(q.co(), ctx.data, o)).map(|(i, _)| i).collect();
                let other: Vec<Value> = speech::alternatives(&asked).into_iter().filter_map(|v| ni_core::laws::validate(w, ctx.data, c, &v).ok()).map(|v| json!({"ops": v, "changes": q.describe(&v)})).collect();
                json!({"title": title, "changes": q.describe(&ops), "parts": laws::parts(w, ctx.data, c, lang, &ops), "constitutional": parliament::constitutional(q.co(), ctx.data, &ops), "in_force": same, "problem": problem, "alternatives": other, "ops": ops, "unsupported": unsupported, "unread": unread})
            }
            "wishes" => { let i = party()?; json!(agenda::wishes(w, ctx.data, c, i).iter().map(|x| json!({"ops": x.ops, "changes": q.describe(&x.ops), "value": x.ideology})).collect::<Vec<_>>()) }
            "offer" => { private()?; json!(agenda::best_offer(w, ctx, c, bill()?, party()?).map(|x| json!({"params": x.0, "cost": x.1}))) }
            _ => {
                let mut v: Vec<&Person> = w.people.iter().filter(|x| x.country == c && x.active() && x.roles.iter().any(|r| matches!(r, Role::Politician | Role::Mp | Role::Senator | Role::Governor | Role::Judge | Role::Minister | Role::Officer | Role::Spy | Role::Banker))).collect();
                v.sort_by(|a, b| b.influence.total_cmp(&a.influence).then(a.id.cmp(&b.id)));
                json!(v.iter().take(80).map(|x| json!({"id": x.id, "ref": EntityRef::Person(x.id), "name": x.called(lang), "party": x.party.filter(|i| (*i as usize) < p.parties.len()).map(|i| q.party(i)), "office": x.office.map(|o| o.id()), "roles": x.roles,  "opinion": if q.sees { Some(x.opinion_of(EntityRef::Country(c))) } else { None }})).collect::<Vec<_>>())
            }
        })
    };
    Some(answer())
}
