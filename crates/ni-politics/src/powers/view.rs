use crate::{government, laws, parliament::{self, Sponsor}, powers::{acts, court, house, president, regions}};
use ni_core::prelude::*;

struct V<'a, 'b> { w: &'a World, ctx: &'a Ctx<'b>, c: CountryId, lang: &'a str, sees: bool }
impl V<'_, '_> {
    fn t(&self, k: &str) -> String { self.ctx.data.text(self.lang, k).to_string() }
    fn co(&self) -> &Country { self.w.country(self.c) }
    fn party(&self, i: Option<u8>) -> Value {
        let Some((i, q)) = i.and_then(|i| self.co().politics.parties.get(i as usize).map(|q| (i, q))) else { return Value::Null };
        json!({"index": i, "ref": EntityRef::Party(self.c, i), "short": q.short, "color": q.color, "views": q.views, "name": if self.lang == "pl" { &q.name_pl } else { &q.name_en }, "governing": self.co().politics.governing(i)})
    }
    fn person(&self, id: Option<PersonId>) -> Value {
        let Some(id) = id.filter(|p| p.i() < self.w.people.len()) else { return Value::Null };
        let x = self.w.person(id);
        json!({"id": EntityRef::Person(id), "name": x.called(self.lang), "female": x.female, "face": x.face, "age": x.age(self.w.date), "influence": x.influence, "opinion": x.opinion_of(EntityRef::Country(self.c)), "views": x.views, "status": x.status, "integrity": if self.sees { json!((x.traits.integrity * 4.0).round() / 4.0) } else { Value::Null }})
    }
    fn secret(&self, key: &str) -> String { if self.sees || !matches!(key, "why.vote.blackmail" | "why.vote.bribe" | "why.court.promise" | "why.court.fear") { self.t(key) } else { self.t("why.vote.conscience") } }
    fn votes(&self, v: &[(PersonId, bool, String)]) -> Value { json!(v.iter().map(|x| json!({"person": self.person(Some(x.0)), "party": self.party(self.w.person(x.0).party), "yes": x.1, "text": self.secret(&x.2)})).collect::<Vec<_>>()) }
    fn title(&self, pl: &str, en: &str) -> String { if self.lang == "pl" { pl.into() } else { en.into() } }

    fn president(&self) -> Value {
        let p = &self.co().politics;
        let Some(x) = &p.presidency else { return Value::Null };
        json!({"person": self.person(president::holder(self.w, self.c)), "party": self.party(x.party), "powers": x.powers, "veto": x.veto_override > 0.0 && p.regime.democratic(), "override": x.veto_override, "next": x.next, "own_camp": president::own_camp(p),
            "leads": p.regime == Regime::Presidential, "trust": president::trust(self.w, self.ctx.data, self.c), "feud": p.powers.feud, "vetoes": p.powers.vetoes, "signed": p.powers.signed})
    }
    fn house(&self) -> Value {
        let co = self.co();
        let Some(h) = &co.politics.powers.house else { return Value::Null };
        let mut v: Vec<(usize, f64)> = house::shares(co, self.ctx.data).into_iter().enumerate().filter(|x| x.1 > 0.0).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let own: f64 = v.iter().filter(|x| co.politics.governing(x.0 as u8)).map(|x| x.1).sum();
        json!({"name": self.title(&h.name_pl, &h.name_en), "seats": h.seats, "power": h.power, "basis": h.basis, "needed": h.needed, "exempt_budget": h.exempt_budget, "overturn": h.overturn, "delay": h.delay, "next": h.next, "coalition": own,
            "parties": v.iter().map(|x| json!({"party": self.party(Some(x.0 as u8)), "seats": (x.1 * h.seats as f64).round()})).collect::<Vec<_>>()})
    }
    fn case(&self, k: &Case) -> Value {
        let ops = court::case_ops(self.w, self.c, k.law);
        let forecast = (k.state == CaseState::Pending && self.sees).then(|| {
            let j: Vec<Value> = self.co().politics.powers.court.iter().flat_map(|t| t.judges.iter()).filter_map(|j| { let o = court::opinion(self.w, self.ctx.data, self.c, k, j)?; Some(json!({"person": self.person(j.person), "strikes": o.strikes > 0.0, "sure": o.strikes.abs() > 0.2, "reasons": o.why.iter().take(4).map(|x| json!({"text": self.secret(x.1), "value": x.0})).collect::<Vec<_>>()})) }).collect();
            json!(j)
        });
        json!({"id": k.id, "title": k.title, "law": k.law, "changes": laws::describe_ops_for(self.w, self.ctx.data, Some(self.c), self.lang, &ops), "by": k.by, "by_name": self.w.name(self.ctx.data, k.by, self.lang), "grounds": k.grounds.iter().map(|g| self.t(&format!("ground.{g}"))).collect::<Vec<_>>(), "merit": k.merit, "filed": k.filed, "due": k.due, "state": k.state, "ruled": k.ruled, "votes": self.votes(&k.votes), "judges": forecast})
    }
    fn court(&self) -> Value {
        let Some(k) = &self.co().politics.powers.court else { return Value::Null };
        let open = k.judges.iter().any(|j| j.vacant.is_some());
        json!({"name": self.title(&k.name_pl, &k.name_en), "size": k.size, "term_months": k.term_months, "appoint": k.appoint, "reach": k.reach, "authority": k.authority, "doctrine": k.doctrine, "paralysed": court::paralysed(k, self.w, self.ctx.data), "packed": k.packed,
            "judges": k.judges.iter().map(|j| json!({"person": self.person(j.person), "party": self.party(j.party), "until": j.until, "vacant": j.vacant})).collect::<Vec<_>>(),
            "cases": k.cases.iter().rev().take(20).map(|x| self.case(x)).collect::<Vec<_>>(),
            "candidates": if open && self.sees { json!(court::candidates(self.w, self.ctx.data, self.c).into_iter().take(12).map(|p| { let s = court::consent(self.w, self.ctx.data, self.c, p); json!({"person": self.person(Some(p)), "competence": self.w.shown_skill(Viewer { country: Some(self.c), omniscient: false }, p, Skill::Law), "consent": s, "accepted": s > -0.05}) }).collect::<Vec<_>>()) } else { json!([]) }})
    }
    fn regions(&self) -> Value {
        let co = self.co();
        let p = &co.politics;
        let all = co.population().max(1e-9);
        json!(p.powers.governors.iter().map(|g| json!({"region": EntityRef::Region(g.region), "name": self.w.name(self.ctx.data, EntityRef::Region(g.region), self.lang), "party": self.party(Some(g.party)), "person": self.person(g.person), "relation": g.relation, "next": g.next, "forced": g.forced,
            "share": co.regions.iter().find(|r| r.id == g.region).map_or(0.0, |r| r.pop.total() / all),
            "refuses": g.refuses.iter().map(|x| json!({"law": x, "title": crate::powers::title_of(self.w, self.c, *x)})).collect::<Vec<_>>()})).collect::<Vec<_>>())
    }
    fn members(&self, chamber: &str, bill: Option<&Bill>) -> Value {
        let (w, c) = (self.w, self.c);
        let role = match chamber { "upper" => Role::Senator, "regions" => Role::Governor, _ => Role::Mp };
        let mut votes: std::collections::BTreeMap<PersonId, (f64, &'static str)> = Default::default();
        if let Some(b) = bill.filter(|b| b.stage == BillStage::Debate && self.sees) {
            let ex = self.ctx.exposure(w, c, &b.ops);
            let who = Sponsor::of(b);
            let f = parliament::forecast(w, self.ctx.data, c, &b.ops, who.clone(), &b.support, &ex);
            for v in parliament::roll(w, self.ctx.data, c, role, &b.ops, &who, &ex, &f.parties) { votes.insert(v.person, (v.score, v.key)); }
        }
        let mut list: Vec<&Person> = w.people.iter().filter(|x| x.country == c && x.active() && x.roles.contains(&role)).collect();
        list.sort_by(|a, b| a.party.cmp(&b.party).then(b.influence.total_cmp(&a.influence)).then(a.id.cmp(&b.id)));
        json!({"complete": self.co().politics.powers.staffed, "members": list.iter().map(|x| {
            let v = votes.get(&x.id);
            json!({"id": EntityRef::Person(x.id), "name": x.called(self.lang), "face": x.face, "female": x.female, "party": x.party, "region": x.region.map(EntityRef::Region), "influence": x.influence, "opinion": x.opinion_of(EntityRef::Country(c)), "vote": v.map(|v| v.0), "why": v.map(|v| self.secret(v.1)), "promised": bill.is_some_and(|b| b.promises.iter().any(|q| q.0 == x.id))})
        }).collect::<Vec<_>>()})
    }
}

pub fn tally(w: &World, ctx: &Ctx, c: CountryId, lang: &str, sees: bool, t: &house::Tally) -> Value {
    let v = V { w, ctx, c, lang, sees };
    let h = w.country(c).politics.powers.house.as_ref();
    json!({"name": h.map(|h| v.title(&h.name_pl, &h.name_en)), "yes": t.yes, "needed": t.needed, "seats": t.seats, "passes": t.passes(), "final": t.final_word, "overturn": t.overturn, "parties": t.parties.iter().map(|p| json!({"party": v.party(Some(p.0)), "seats": p.1, "yes": p.2})).collect::<Vec<_>>(),
        "rebels": t.rebels.iter().take(40).map(|r| json!({"person": v.person(Some(r.person)), "yes": r.yes, "votes": r.votes, "text": v.secret(&r.key)})).collect::<Vec<_>>()})
}
pub fn signature(w: &World, ctx: &Ctx, c: CountryId, lang: &str, s: &president::Signature) -> Value {
    let v = V { w, ctx, c, lang, sees: true };
    json!({"person": v.person(president::holder(w, c)), "signs": s.signs, "score": s.score - president::signs_from(ctx.data), "price": president::price(ctx.data, s), "reasons": s.reasons.iter().take(5).map(|r| json!({"text": v.t(&r.key), "value": r.value})).collect::<Vec<_>>()})
}
pub fn path(w: &World, ctx: &Ctx, c: CountryId, lang: &str, b: &Bill) -> Value {
    let v = V { w, ctx, c, lang, sees: true };
    let p = &b.path;
    json!({"step": p.step, "step_name": v.t(&format!("step.{}", match p.step { Step::Lower => "lower", Step::Upper => "upper", Step::Signature => "signature", Step::Delayed => "delayed" })), "waiting": b.stage == BillStage::Debate && p.step != Step::Lower,
        "lower": p.lower.map(|x| json!({"yes": x.0, "no": x.1})), "upper": p.upper.map(|x| json!({"yes": x.0, "no": x.1, "needed": x.2})), "overturned": p.overturned, "signed": p.signed,
        "reading": p.reading.as_ref().map(|r| json!({"field": r.field, "name": v.t(&format!("panel.{}", r.field)), "chair": v.person(r.chair), "yes": r.yes, "all": r.all, "advice": r.advice, "was": laws::describe_ops_for(w, ctx.data, Some(c), lang, &r.was)}))})
}

pub fn query(w: &World, ctx: &Ctx, viewer: Viewer, method: &str, params: &Value) -> Option<Result<Value, String>> {
    if !["powers", "members", "stand", "committees"].contains(&method) { return None; }
    let c = params["country"].as_str().and_then(|k| ctx.data.find_country(k).or(match k.parse() { Ok(EntityRef::Country(c)) => Some(c), _ => None })).or(params["country"].as_u64().map(|i| CountryId(i as u16))).or(viewer.country).filter(|c| c.i() < w.countries.len());
    let Some(c) = c else { return Some(Err("choose a country".into())) };
    let v = V { w, ctx, c, lang: params["lang"].as_str().unwrap_or(&w.settings.lang), sees: viewer.sees(c) };
    let p = &w.country(c).politics;
    Some(match method {
        "powers" => Ok(json!({"president": v.president(), "house": v.house(), "court": v.court(), "regions": v.regions(), "federal": p.powers.federal, "strain": regions::strain(w.country(c)), "ruler": government::valid(w, c, p.ruler.as_ref().and_then(|r| r.person)).map(|x| v.person(Some(x)))})),
        "committees" => Ok(super::inquiry::query(w, ctx, viewer, c, v.lang)),
        "members" => Ok(v.members(params["chamber"].as_str().unwrap_or("lower"), params["bill"].as_u64().and_then(|i| p.bills.iter().find(|b| b.id as u64 == i)))),
        _ => {
            if !v.sees { return Some(Err("this is not known about a foreign country".into())); }
            let who = params["person"].as_str().and_then(|s| s.parse().ok()).and_then(|e| if let EntityRef::Person(x) = e { Some(x) } else { None }).filter(|x| x.i() < w.people.len());
            match (who, params["matter"].as_str().and_then(Matter::parse)) { (Some(x), Some(m)) => acts::stance(w, ctx, c, x, m).map(|(s, role)| json!({"score": s, "role": role})), _ => Err("unknown person or matter".into()) }
        }
    })
}
