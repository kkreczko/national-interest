use crate::{government, power, rollout, succession, tenure};
use ni_core::prelude::*;

struct Look<'a> { w: &'a World, ctx: &'a Ctx<'a>, ask: &'a CardAsk<'a>, c: &'a Country, p: &'a Politics }

const GROUPS: usize = 10;

impl Look<'_> {
    fn t(&self, key: &str) -> String { self.ctx.data.text(self.ask.lang, key).to_string() }
    fn who(&self, p: Option<PersonId>, name: &str) -> (String, String) {
        match government::valid(self.w, self.c.id, p) { Some(x) => (self.w.person(x).called(self.ask.lang), EntityRef::Person(x).to_string()), None => (if name.is_empty() { self.t("politics.unnamed") } else { spelled(name, self.ask.lang).to_string() }, String::new()) }
    }
    fn group(&self, f: impl Fn(&Region, &Group) -> f64, k: usize) -> (f64, f64) {
        self.c.regions.iter().filter_map(|r| r.groups.get(k).map(|g| (f(r, g) * g.size, g.size))).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1))
    }
    fn blended(&self, metric: &str) -> Vec<CardPart> {
        let a = &self.p.anchors;
        let own = |k: &str| a.get(&format!("{metric}/{k}")).copied();
        let Some(base) = own("base") else { return vec![] };
        let mut v = vec![CardPart::new("#card.usual", base)];
        let head = format!("{metric}/why.");
        let mut parts: Vec<CardPart> = a.range(head.clone()..).take_while(|x| x.0.starts_with(&head)).filter(|x| x.1.abs() > 5e-4).map(|(k, x)| { let k = &k[metric.len() + 1..]; CardPart::new(format!("#{k}"), *x).topic(link(k)) }).collect();
        parts.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs()));
        v.extend(parts);
        if let Some(x) = own("shock").filter(|x| x.abs() > 5e-4) { v.push(CardPart::new("#card.shocks", x)); }
        v
    }
    fn pillar(&self) -> Option<usize> { power::parse_pillar(self.ask.item) }
    fn rollout(&self) -> Option<&Rollout> { let id: u32 = self.ask.item.parse().ok()?; self.p.delivery.list.iter().find(|r| r.law.0 == id) }

    fn open(&self, r: &Rollout) -> bool { self.ask.viewer.omniscient || r.audited.is_some_and(|a| self.w.date.months_since(a) < 6) || r.told - r.done < 0.1 }

    fn card(&self) -> Option<Card> {
        let (c, p, w, data, item) = (self.c, self.p, self.w, self.ctx.data, self.ask.item);
        let level = Card::of;
        Some(match self.ask.concept {
            "approval" => {
                if let EntityRef::Group(_, k) = self.ask.subject { let (a, n) = self.group(|_, g| g.approval, k as usize); return Some(Card::of(a / n.max(1e-9))); }
                if let Some(r) = self.ask.region().and_then(|r| c.regions.iter().find(|x| x.id == r)) {
                    let n = r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9);
                    return Some(Card::of(r.groups.iter().map(|g| g.approval * g.size).sum::<f64>() / n).parts(r.groups.iter().enumerate().filter(|g| g.1.size > 0.0).map(|(k, g)| CardPart::new(format!("#group.{}", GroupKind::ALL[k].id()), g.approval * g.size / n).topic(format!("group.{}", GroupKind::ALL[k].id())))));
                }
                let all: Vec<(f64, f64)> = (0..GROUPS).map(|k| self.group(|_, g| g.approval, k)).collect();
                let n = all.iter().map(|x| x.1).sum::<f64>().max(1e-9);
                Card::of(p.approval).parts(all.iter().enumerate().filter(|x| x.1.1 > 0.0).map(|(k, x)| CardPart::new(format!("#group.{}", GroupKind::ALL[k].id()), x.0 / n).topic(format!("group.{}", GroupKind::ALL[k].id())))).note("card.approval_groups")
            }
            "institution_disorder" => { let s = c.institutions.list.get(item)?; Card::of(s.disorder).fact("#card.staff_morale", s.morale, "percent0", "") }
            "institution.*" => {
                let s = c.institutions.list.get(item)?;
                let d = data.book.institutions.iter().find(|d| d.id == item)?;
                let cover = if s.base > 0.0 { s.covered } else { crate::reform::reach(d, &s.now, &crate::reform::Crowd::of(c)) };
                let mut card = Card::of(if s.base > 0.0 { (s.service / s.base).min(1.5) } else { 1.0 }).told("#card.run_by", format!("#provider.{}", s.now.provider.id()), "").told("#card.paid_by", format!("#funding.{}", s.now.funding.id()), "").told("#card.open_to", format!("#access.{}", s.now.access.id()), "");
                if s.disorder > 0.02 { card = card.fact("#card.disorder", s.disorder, "percent0", ""); }
                for (k, x) in cover.iter().enumerate().filter(|x| *x.1 < 0.7) { card = card.fact(&format!("#group.{}", GroupKind::ALL[k].id()), *x, "percent0", &format!("group.{}", GroupKind::ALL[k].id())); }
                card
            }
            "group.*" => {
                let k = GroupKind::ALL.iter().position(|g| g.id() == item)?;
                let (a, n) = self.group(|_, g| g.approval, k);
                let sizes: f64 = c.regions.iter().flat_map(|r| &r.groups).map(|g| g.size).sum::<f64>().max(1e-9);
                Card::default().fact("#card.share_people", n / sizes, "percent", "").fact("#concept.approval", a / n.max(1e-9), "percent", "approval").fact("#card.radical", self.group(|_, g| g.radicalism, k).0 / n.max(1e-9), "percent", "radicalism")
            }
            "radicalism" => { let all: Vec<(f64, f64)> = (0..GROUPS).map(|k| self.group(|_, g| g.radicalism, k)).collect(); let n = all.iter().map(|x| x.1).sum::<f64>().max(1e-9); Card::of(all.iter().map(|x| x.0).sum::<f64>() / n).parts(all.iter().enumerate().filter(|x| x.1.1 > 0.0).map(|(k, x)| CardPart::new(format!("#group.{}", GroupKind::ALL[k].id()), x.0 / n).topic(format!("group.{}", GroupKind::ALL[k].id())))) }
            "stability" => level(p.stability).parts(self.blended("stability")),
            "legitimacy" => level(p.legitimacy).parts(self.blended("legitimacy")),
            "pillar_loyalty" => { let i = self.pillar()?; level(p.pillars[i]).parts(self.blended(&format!("pillar.{}", power::PILLARS[i]))) }
            "pillar_power" => { let i = self.pillar()?; let x = p.anchors.get(&format!("power/{i}")).copied().unwrap_or(p.pillar_power[i]); level(p.pillar_power[i]).fact("#card.usual", x, "percent", "") }
            "pillar.*" => { let i = self.pillar()?; Card::default().fact("#concept.pillar_loyalty", p.pillars[i], "percent", &format!("pillar_loyalty/{item}")).fact("#concept.pillar_power", p.pillar_power[i], "percent", &format!("pillar_power/{item}")) }
            "coup_risk" => { let t = power::threat(c); level(p.coup_risk).total("card.coup_balance", t.balance()).parts(t.parts.iter().map(|(k, v)| CardPart::new(format!("#{k}"), *v).topic(link(k)))).note("card.coup_curve") }
            "revolt" => {
                let parts = power::pressure(c, w.date);
                let sum = 1.25 * parts.iter().map(|x| x.1).sum::<f64>();
                let target = power::boiling(c, w.date);
                let mut card = level(p.revolt).total("card.revolt_target", target).parts(parts.map(|(n, v, t)| CardPart::new(format!("#{n}"), 1.25 * v).topic(t)));
                if (target - sum).abs() > 1e-6 { card = card.part("#card.limit", target - sum, ""); }
                card
            }
            "plot" => { let x = p.plot.as_ref().filter(|x| x.exposure >= 0.45)?; level(x.exposure.min(1.0)).told("#card.led_by", format!("#{}", power::pillar_key(p, x.pillar as usize)), &format!("pillar.{}", power::pillar_key(p, x.pillar as usize).trim_start_matches("pillar."))) }
            "grievance" => match GroupKind::ALL.iter().position(|g| g.id() == item) { Some(k) => level(p.grievances[k]), None => level(p.grievances.iter().sum::<f64>() / 10.0) },
            "capital" => level(p.capital).fact("#concept.capital_gain", p.capital_gain, "gain", "capital_gain").fact("#card.capital_leak", -(p.capital - 60.0).max(0.0) * 0.04, "gain", ""),
            "capital_gain" => { let parts = power::capital_parts(w, data, c.id); let sum: f64 = parts.iter().map(|x| x.1).sum(); level(sum.clamp(0.5, 12.0)).total("card.sum_of_parts", sum).parts(parts.iter().filter(|x| x.1.abs() > 5e-3).map(|(k, v)| CardPart::new(format!("#{k}"), *v).topic(link(k)))) }
            "regime.*" => {
                let mut card = Card::default();
                if crate::laws::regime_id(p.regime) == item {
                    card = card.told("#card.now", "#card.regime_ours", "");
                    let (n, t) = self.who(Some(p.government.leader), &p.government.leader_name);
                    card = card.told("#office.head_of_government", n, &t);
                    if let Some(x) = &p.presidency { let (n, t) = self.who(x.person, &x.name); card = card.told("#office.head_of_state", n, &t); }
                    if let Some(x) = &p.ruler { let (n, t) = self.who(x.person, &x.name); card = card.told("#office.head_of_state", n, &t); }
                }
                card
            }
            "next_election" => { let d = p.next_election?; Card::words(format!("{:02}.{}", d.month(), d.year())).fact("#card.months_left", d.months_since(w.date) as f64, "months", "").fact("#card.term", p.term_months as f64, "months", "").fact("#card.threshold", p.chamber.threshold, "percent", "") }
            "emergency" => { let d = p.emergency.filter(|e| *e >= w.date); Card::words(if d.is_some() { "#card.in_force" } else { "#card.not_in_force" }).fact("#card.months_left", d.map_or(0.0, |d| d.months_since(w.date) as f64), "months", "") }
            "majority" => Card::of(government::majority(p) as f64).fact("#concept.coalition", p.coalition_seats() as f64, "number", "coalition").fact("#card.seats_all", p.seats_total as f64, "number", ""),
            "coalition" => {
                let need = government::majority(p) as f64;
                let card = Card::of(p.coalition_seats() as f64).fact("#concept.majority", need, "number", "majority").fact("#card.seats_all", p.seats_total as f64, "number", "");
                card.parts(p.government.coalition.iter().filter_map(|i| p.parties.get(*i as usize).map(|q| CardPart::new(format!("@{}", EntityRef::Party(c.id, *i)), q.seats as f64).topic(EntityRef::Party(c.id, *i).to_string()))))
            }
            "tenure" => { if !tenure::runs(p) { return None; } Card::words(format!("#cabinet_type.{}", crate::standing::kind(p))).fact("#card.seats_all", p.seats_total as f64, "number", "").fact("#concept.majority", government::majority(p) as f64, "number", "majority") }
            "partner_case" => {
                let i: u8 = item.parse().ok()?;
                if !self.ask.sees || !tenure::runs(p) || !p.governing(i) || government::lead(p) == Some(i) { return None; }
                let x = tenure::case(w, data, c.id, i, tenure::rival(p, &tenure::book(data).w).map(|r| r.1).as_deref());
                Card::of(0.5 + 0.5 * x.value).parts([CardPart::new("#why.tenure.even", 0.5)].into_iter().chain(x.parts.iter().filter(|y| y.1.abs() > 5e-3).map(|y| CardPart::new(format!("#why.tenure.{}", y.0), 0.5 * y.1))))
            }
            "censure" => {
                if !(self.ask.sees || p.tenure.bench.is_some()) || !tenure::runs(p) || p.forming.is_some() { return None; }
                let t = tenure::tally(w, data, c.id, MotionKind::Censure, None);
                match item.parse::<u8>() {
                    Ok(i) => { let v = t.voters.iter().find(|v| v.party == i)?; Card::of(v.seats as f64).fact("#card.lean", v.lean, "signed", "").parts(vec![]).told("#card.tenure_vote", format!("#card.side_{}", match v.side { -1 => "against", 1 => "for", _ => "away" }), "") }
                    Err(_) => Card::of(t.against as f64).fact("#concept.majority", t.needed as f64, "number", "majority").parts(t.voters.iter().filter(|v| v.side < 0).map(|v| CardPart::new(format!("@{}", EntityRef::Party(c.id, v.party)), v.seats as f64).topic(EntityRef::Party(c.id, v.party).to_string()))),
                }
            }
            "rolled_budget" => Card::words(if p.tenure.rolled { "#card.in_force" } else { "#card.not_in_force" }),
            "opposition_voice" => Card::of(p.tenure.voice),
            "office.*" => {
                let o = Office::parse(item)?;
                let h = government::valid(w, c.id, p.holder(o));
                let mut card = Card::default();
                card = match h { Some(h) => card.told("#card.holder", w.person(h).called(self.ask.lang), &EntityRef::Person(h).to_string()), None => card.told("#card.holder", "#card.vacant", "") };
                if self.ask.sees { card = card.fact("#concept.office_competence", government::competence(w, data, c.id, o), "percent", &format!("office_competence/{item}")); }
                card
            }
            "office_competence" => {
                let o = Office::parse(item)?;
                let base = 0.25 + 0.5 * c.able();
                match government::valid(w, c.id, p.holder(o)) {
                    Some(h) => level(government::competence(w, data, c.id, o)).part(&format!("@{}", EntityRef::Person(h)), w.person(h).ability(o) * 0.65, &EntityRef::Person(h).to_string()).part("#card.office_staff", base * 0.35, "capacity"),
                    None => level(base).part("#card.office_staff", base, "capacity"),
                }
            }
            "cabinet_competence" => level(government::cabinet_competence(w, data, c.id)).parts(Office::CABINET.iter().map(|o| CardPart::new(format!("#office.{}", o.id()), government::competence(w, data, c.id, *o) / Office::CABINET.len() as f64).topic(format!("office_competence/{}", o.id())))),
            "domain.*" => { let mut card = Card::default(); if crate::actions::DOMAINS.contains(&item) { let o = crate::agenda::office_for(item); card = card.told("#card.in_charge", format!("#office.{}", o.id()), &format!("office.{}", o.id())); if self.ask.sees { card = card.told("#concept.delegation", format!("#cabinet.rein.{}", field_of(o).map_or(Rein::Mine, |f| p.cabinet.rein(f)).id()), "delegation"); } } card }
            "pledge" => { let n = |k: Option<bool>| p.pledges.iter().filter(|x| x.kept == k).count() as f64; let card = Card::default().fact("#card.pledges_open", n(None), "number", "").fact("#card.pledges_kept", n(Some(true)), "number", "").fact("#card.pledges_broken", n(Some(false)), "number", ""); let door = data.find_policy(crate::manifesto::POLICY).zip(government::lead(p)).filter(|_| self.ask.sees && p.regime.democratic()); match door { None => card, Some((i, l)) => { let x = crate::manifesto::stance(c, data, i.i(), &p.parties[l as usize].views, l); let unit = data.policies[i.i()].unit.as_str(); let shown = if unit == "level" { "percent" } else { "number" }; card.fact("#card.door_now", c.policies[i.i()], shown, "").fact("#card.door_party", x.own, shown, "").fact("#card.door_voters", x.voters, shown, "").fact("#card.door_worry", x.worry, "percent", "").fact("#card.door_hands", x.hands, "percent", "").fact("#card.door_wanted", x.level, shown, "") } } }
            "past_score" => { let n: usize = item.parse().ok()?; let g = p.past.len().checked_sub(n + 1).and_then(|i| p.past.get(i))?; level(g.score?).parts(weights(&g.grades)) }
            "assessment" | "grade" => {
                let first = p.past.first().unwrap_or(&p.government);
                let trend = data.countries[c.id.i()].ind("growth");
                let grades = government::grades(c, &first.start, w.date.months_since(first.since).max(1), trend, None);
                if self.ask.concept == "assessment" { return Some(level(government::total(&grades)).parts(weights(&grades))); }
                let v = grades.iter().find(|g| g.0 == item)?.1;
                let now = government::metrics(c);
                let of: &[(&str, &str, &str)] = match item { "economy" => &[("gdp_pc", "change", "gdp_pc"), ("unemployment", "points", "unemployment")], "finance" => &[("debt", "points", "debt_gdp"), ("inflation", "points", "inflation")], "people" => &[("mood", "points", "mood"), ("health", "points", "health"), ("education", "points", "education")], "security" => &[("crime", "points", "crime"), ("stability", "points", "stability"), ("shadow", "points", "shadow_share")], "state" => &[("legitimacy", "points", "legitimacy"), ("trust", "points", "trust")], "support" => &[("approval", "points", "approval")], _ => return None };
                let mut card = level(v).note("card.grade_since");
                for (k, how, topic) in of { if let (Some(a), Some(b)) = (now.get(*k), first.start.get(*k)) { card = card.fact(&format!("#concept.{topic}"), if *how == "change" { a / b.max(1e-9) - 1.0 } else { a - b }, "signed", topic); } }
                card
            }
            "crisis_reputation" => level((0.5 - 0.5 * p.crisis.precedent(w.date)).clamp(0.0, 1.0)),
            "capacity" => { let (to, parts) = rollout::capacity(c); level(p.delivery.capacity).total("card.heading_to", to).parts(parts.into_iter().filter(|x| x.1.abs() > 5e-4).map(|(k, v)| CardPart::new(format!("#delivery.part.{k}"), v).topic(match k.as_str() { "tradition" => "effectiveness", "honesty" => "corruption", "network" | "built" => "digital", "hands" => "office_work/ministries", "trust" => "legitimacy", "ruin" => "unrest", _ => "" }))) }
            "digital" => level(p.delivery.digital).fact("#card.technology", rollout::digital(c, w.date), "percent", ""),
            "rollout" => Card::of(p.delivery.list.iter().filter(|r| r.done < 1.0).count() as f64),
            "rollout_done" => {
                let r = self.rollout()?;
                let knows = self.ask.viewer.omniscient;
                let shown = if knows { r.done } else { r.told };
                let fresh = r.audited.is_some_and(|a| w.date.months_since(a) < 6);
                let mut card = level(shown).told("#card.how_known", if fresh || knows { "#card.checked" } else { "#card.reported" }, "rollout_audit");
                if self.open(r) { card = card.fact("#concept.rollout_ceiling", r.ceiling, "percent", &format!("rollout_ceiling/{item}")).fact("#concept.rollout_speed", r.speed, "signed", &format!("rollout_speed/{item}")); }
                card
            }
            "rollout_ceiling" => level(self.rollout().filter(|r| self.open(r))?.ceiling).fact("#concept.capacity", p.delivery.capacity, "percent", "capacity"),
            "rollout_speed" => {
                let r = self.rollout()?;
                let base = 0.12 + 1.3 * p.delivery.capacity.powf(1.15);
                let open = self.open(r);
                let parts: Vec<CardPart> = std::iter::once(CardPart::new("#concept.capacity", base).topic("capacity")).chain(r.drags.iter().filter(|x| open || x.value > 0.0).map(|x| CardPart::new(format!("#{}", x.key), x.value * base).topic(match x.who { Some(EntityRef::Person(p)) => EntityRef::Person(p).to_string(), Some(EntityRef::Group(..)) => "group.public_servants".into(), _ => String::new() }))).collect();
                let sum: f64 = parts.iter().map(|x| x.value).sum();
                level(if open { r.speed } else { sum }).total("card.sum_of_parts", sum).parts(parts)
            }
            "law" => {
                let id: u32 = item.parse().ok()?;
                let l = p.laws.iter().find(|l| l.cause.0 == id)?;
                let mut card = Card::default().told("#card.law_kind", if l.decree { "#card.law_decree" } else { "#card.law_act" }, "").told("#card.law_date", format!("{:02}.{}", l.date.month(), l.date.year()), "");
                if l.repealed { card = card.told("#card.now", "#card.law_repealed", ""); }
                if self.ask.sees && p.delivery.list.iter().any(|r| r.law == l.cause) { let r = p.delivery.list.iter().find(|r| r.law == l.cause)?; card = card.fact("#concept.rollout_done", if self.ask.viewer.omniscient { r.done } else { r.told }, "percent", &format!("rollout_done/{item}")); }
                for text in l.ops.iter().take(6).flat_map(|o| crate::laws::describe_ops_for(w, data, Some(c.id), self.ask.lang, std::slice::from_ref(o))) { card = card.told("#card.law_change", text, ""); }
                card
            }
            "rollout_drag" => Card::default(),
            "rollout_audit" | "rollout_envoy" | "rollout_priority" | "rollout_local" => Card::default(),
            "rollout_stolen" => { let r = self.rollout()?; if !self.ask.viewer.omniscient { return None; } level(r.stolen).fact("#card.theft_rate", rollout::pilfer(w, data, c.id, r), "percent", "") }
            _ => return self.succession(),
        })
    }

    fn succession(&self) -> Option<Card> {
        let (c, p, w, data, item) = (self.c, self.p, self.w, self.ctx.data, self.ask.item);
        let boss = succession::chief(w, c.id);
        let vitals = || boss.map(|b| w.person(b)).filter(|q| self.ask.sees || q.vitals.open || !q.vitals.hush && q.vitals.away.is_some());
        Some(match self.ask.concept {
            "leader_health" => { let q = vitals()?; let bad = 0.75 * q.burden() + 0.25 * (1.0 - q.health); Card::words(format!("#health.grade.{}", match bad { x if x < 0.12 => "good", x if x < 0.28 => "fair", x if x < 0.5 => "poor", _ => "grave" })).told("#card.person", q.called(self.ask.lang), &EntityRef::Person(q.id).to_string()).fact("#card.age", q.age(w.date) as f64, "years", "") }
            "illness.*" => match vitals().and_then(|q| q.vitals.ills.iter().find(|i| i.kind == item)) { Some(i) => Card::default().fact("#card.illness_grade", i.grade, "percent", ""), None => Card::default() },
            "leader_stress" => Card::of(vitals()?.stress),
            "gossip" => Card::of(vitals()?.vitals.gossip.clamp(0.0, 1.0)),
            "succession_rule" => { let k = if item.is_empty() { succession::rule(data, c) } else { item }; let mut card = Card::words(format!("#succession.rule.{k}")); if k == succession::rule(data, c) { let (d, title) = succession::deputy(w, data, c.id); if let Some(d) = d { card = card.told(&format!("#acting.{title}"), w.person(d).called(self.ask.lang), &EntityRef::Person(d).to_string()); } } card }
            "succession_clarity" => {
                if !succession::personal(p) { return None; }
                let (base, s) = (p.ruler.as_ref().map_or(0.0, |r| r.clarity), &p.succession);
                Card::of(succession::clarity(p)).part("#card.clarity_law", base, "succession_rule").part("#concept.succession_backing", 0.55 * s.backing * (1.0 - base), "succession_backing").part("#concept.testament", if s.testament.is_some() { 0.12 } else { 0.0 }, "testament")
            }
            "succession_backing" => Card::of(p.succession.backing.clamp(0.0, 1.0)),
            "rival_force" => {
                let id: u32 = item.parse().ok()?;
                let list = succession::rivals(w, data, c.id);
                let r = p.succession.contest.as_ref().and_then(|x| x.rivals.iter().find(|r| r.person.0 == id)).or(list.iter().find(|r| r.person.0 == id).filter(|_| self.ask.sees))?;
                let q = w.person(r.person);
                Card::of(r.force.clamp(0.0, 1.0)).told("#card.rests_on", format!("#rival.{}", r.base), &format!("rival.{}", r.base)).fact("#concept.influence", q.influence, "percent", "influence").fact("#concept.trait.ambition", q.traits.ambition, "percent", "trait.ambition")
            }
            "contest" | "testament" | "heir" | "rival.*" | "acting.*" | "regency" => Card::default(),
            _ => return None,
        })
    }
}

fn weights(grades: &[(String, f64)]) -> Vec<CardPart> {
    let one = |k: &str| government::total(&grades.iter().map(|g| (g.0.clone(), if g.0 == k { g.1 } else { 0.0 })).collect::<Vec<_>>());
    grades.iter().map(|g| CardPart::new(format!("#grade.{}", g.0), one(&g.0)).topic(if g.0 == "promises" { "pledge".to_string() } else { format!("grade/{}", g.0) })).collect()
}

fn link(why: &str) -> &'static str {
    let tail = why.rsplit('.').next().unwrap_or(why);
    match tail {
        "approval" => "approval", "legitimacy" => "legitimacy", "trust" => "trust", "unrest" => "unrest", "radicalism" => "radicalism", "revolt" => "revolt", "pillars" => "pillar_loyalty", "caretaker" => "majority", "majority" => "majority", "competence" => "cabinet_competence",
        "delegation" => "delegation", "leader_health" => "leader_health", "elections" => "policy.election_fairness", "courts" => "policy.judicial_independence", "propaganda" => "policy.propaganda", "emergency" => "emergency", "growth" | "results" => "growth",
        "military_budget" => "policy.spend_military", "intelligence_budget" => "policy.spend_intelligence", "pay" => "policy.public_wages", "audits" => "policy.anticorruption", "taxes" => "policy.corporate_tax", "control" => "policy.business_regulation", "powers" => "policy.police_powers", "draft" => "policy.conscription", "party_rules" => "policy.party_restrictions", "offices" => "policy.spend_administration", "faith" => "policy.religion_state",
        "army" => "pillar_loyalty/army", "services" | "watch" => "pillar_loyalty/services", "elites" => "pillar_loyalty/elites", _ => "",
    }
}

const LATE: [&str; 3] = ["coup_risk", "capacity", "digital"];
pub fn card(w: &World, ctx: &Ctx, ask: &CardAsk) -> Option<Card> { let c = if LATE.contains(&ask.concept) { w.late() } else { w }.country(ask.country); Look { w, ctx, ask, c, p: &c.politics }.card() }
