use crate::{government, laws, parties, powers::{self, gate, house, president}, reform, rollout, rules::rules, support};
use ni_core::{prelude::*, statute};

#[derive(Clone, Debug)]
pub struct Reason { pub key: String, pub value: f64, pub who: Option<EntityRef> }
#[derive(Clone, Debug)]
pub struct Stance { pub party: u8,
    pub score: f64,
    pub share: f64, pub yes: u32, pub reasons: Vec<Reason>, pub whip: Option<Whip>, pub turned: bool }
#[derive(Clone, Debug)]
pub struct Rebel { pub person: PersonId, pub yes: bool, pub votes: u32, pub key: String }
#[derive(Clone, Debug, Default)]
pub struct Forecast { pub yes: u32, pub no: u32, pub needed: u32, pub parties: Vec<Stance>, pub rebels: Vec<Rebel>,
    pub veto: bool, pub odds: f64,
    pub override_needed: u32,
    pub upper: Option<house::Tally>,
    pub president: Option<president::Signature>,
    pub loose: (u32, u32) }
impl Forecast {
    pub fn passes(&self) -> bool { self.yes >= self.needed && (!self.veto || self.yes >= self.override_needed) && self.upper.as_ref().is_none_or(|u| u.passes() || !u.final_word && self.yes >= u.overturn) }
    pub fn chance(&self, data: &GameData, total: u32) -> f64 {
        let set = &rules(data).passage;
        let all = total.max(1) as f64;
        let margin = |need: u32| self.yes as f64 * (1.0 - set.absent * 0.5) - need as f64 + 0.5;
        let reach = |need: u32| 1.0 / (1.0 + (-margin(need) / (all * set.doubt)).exp());
        let (free, over) = (self.needed, self.needed.max(self.override_needed));
        let (p, margin) = if self.president.is_some() { (self.odds * reach(free) + (1.0 - self.odds) * reach(over), if self.odds > 0.5 { margin(free) } else { margin(over) }) } else { (reach(free), margin(free)) };
        let p = match &self.upper { Some(u) if !u.passes() && !u.final_word && self.yes >= u.overturn => p * set.overturned, Some(u) => p * u.chance(), None => p };
        if margin.abs() < all * set.close { p.clamp(set.sure[0], set.sure[1]) } else { p }
    }
}
#[derive(Clone, Debug)]
pub struct Sponsor { pub party: Option<u8>,
    pub government: f64, pub promises: Vec<(PersonId, f64)> }
impl Sponsor {
    pub const GOVERNMENT: Sponsor = Sponsor { party: None, government: 1.0, promises: vec![] };
    pub fn of(b: &Bill) -> Sponsor { Sponsor { party: match b.proposer { EntityRef::Party(_, p) => Some(p), _ => None }, government: b.government, promises: b.promises.clone() } }
}

pub fn constitutional(c: &Country, data: &GameData, ops: &[LawOp]) -> bool {
    let set = &rules(data).passage;
    ops.iter().any(|o| match o {
        LawOp::ChangeRegime { .. } | LawOp::TermLength { .. } | LawOp::BanParty { .. } => true,
        LawOp::Institution { institution, months, compensation, .. } => match (c.institutions.list.get(institution), data.book.institution(institution)) { (Some(i), Some(d)) => { let new = statute::change(i.now, o); d.guaranteed && i.vested > set.guarded[0] && new.public() < i.now.public() * set.guarded[1] && !(*months >= set.fair_months && *compensation >= set.fair_paid) } _ => false },
        LawOp::IndustryRule { rule, compensation, .. } => matches!(rule, Rule::State | Rule::Monopoly) && *compensation < set.seized_below,
        LawOp::Ban { subject, on, penalty, .. } => *on && (*penalty == Penalty::Death || data.book.matter("ban", subject).is_some_and(|m| m.constitutional)),
        LawOp::Limit { matter, .. } => data.book.matter("limit", matter).is_some_and(|m| m.constitutional),
        _ => false,
    })
}
pub fn lifts(op: &LawOp) -> bool {
    match op {
        LawOp::Ban { on, .. } | LawOp::Limit { on, .. } | LawOp::Declaration { on, .. } => !on,
        LawOp::Benefit { amount, .. } => *amount == 0.0,
        LawOp::Levy { rate, amount, .. } => *rate == 0.0 && *amount == 0.0,
        _ => false,
    }
}
pub fn near(data: &GameData, p: PolicyId, a: f64, b: f64) -> bool { (a - b).abs() <= laws::span(&data.policies[p.i()]) * rules(data).passage.same }
pub fn in_force(c: &Country, data: &GameData, op: &LawOp) -> bool {
    match op {
        LawOp::SetPolicy { policy, value } => data.find_policy(policy).is_some_and(|p| near(data, p, c.enacted(data, p), *value)),
        LawOp::ChangeRegime { regime } => c.politics.regime == *regime,
        LawOp::TermLength { months } => c.politics.term_months == *months,
        LawOp::BanParty { party, on } => c.politics.parties.get(*party as usize).is_some_and(|p| p.banned == *on),
        LawOp::Nationalize { firm, .. } => c.firms.get(firm.idx()).is_some_and(|f| f.ownership == Ownership::State),
        LawOp::Privatize { firm, .. } => c.firms.get(firm.idx()).is_some_and(|f| f.ownership != Ownership::State),
        LawOp::Institution { institution, .. } => c.institutions.list.get(institution).is_some_and(|i| statute::change(i.now, op) == i.now),
        x if lifts(x) => !c.measures.iter().any(|m| reform::subject_key(data, &m.op) == reform::subject_key(data, op)),
        LawOp::Border { country, matter, level, .. } if level == "open" => !c.measures.iter().any(|m| matches!(&m.op, LawOp::Border { country: a, matter: b, .. } if a == country && b == matter)),
        _ => c.measures.iter().any(|m| m.op == *op || c.politics.delivery.full(m) == *op),
    }
}

pub fn ideology(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], v: &Views, party: Option<u8>) -> f64 {
    let set = &rules(data).liking;
    let co = w.country(c);
    let p = &co.politics;
    let rel: Views = std::array::from_fn(|i| v[i] - p.center[i]);
    let dot = |a: Views, k: f64| a.iter().zip(rel).map(|(a, b)| a * b).sum::<f64>() * k;
    let mut s = 0.0;
    for (pid, old, new, _) in laws::changes(co, data, ops) {
        let d = &data.policies[pid.i()];
        let sp = laws::span(d);
        let id = government::ideal(p, d, pid.i(), v);
        let gain = ((old - id).abs() - (new - id).abs()) / sp;
        s += gain * (set.policy[0] + set.policy[1] * laws::axis_norm(&d.axes)) * if d.unit == "bool" { set.switch } else { set.scale };
    }
    let governs = party.is_some_and(|i| p.governing(i));
    for op in ops {
        s += match op {
            LawOp::SetPolicy { .. } => 0.0,
            LawOp::Tariff { rate, country, good } => {
                let scale = match (country, good) { (None, None) => 1.0, (_, None) | (None, _) => set.scope[0], _ => set.scope[1] };
                let foe = country.as_deref().and_then(|k| data.find_country(k)).map_or(0.0, |k| -w.diplomacy.score(c, k) / 100.0);
                dot(set.tariff_axes, (rate * set.tariff[0]).min(1.0) * scale) + foe * set.tariff[1] * (rate * set.tariff[0]).min(1.0) * scale
            }
            LawOp::Ratify { country } => {
                let foe = data.find_country(country).map_or(0.0, |k| -w.diplomacy.score(c, k) / 100.0);
                -foe * set.tariff[1] - dot(set.tariff_axes, set.treaty)
            }
            LawOp::Embargo { country, on, good } => {
                let foe = data.find_country(country).map_or(0.0, |k| -w.diplomacy.score(c, k) / 100.0);
                (foe * set.embargo[0] + set.embargo[1] + dot(set.embargo_axes, set.embargo[2])) * if *on { 1.0 } else { -1.0 } * if good.is_some() { set.embargo[3] } else { 1.0 }
            }
            LawOp::Border { country, matter, level, .. } => {
                let foe = country.as_ref().and_then(|k| data.find_country(k)).map_or(0.0, |k| -w.diplomacy.score(c, k) / 100.0);
                let k = Bar::parse(level).map_or(0.0, |l| if l == Bar::Open { set.border_open } else { l.weight() });
                (foe * set.border[0] + set.border[1] + if matter == "people" { dot(set.border_people, set.border[2]) } else { dot(set.border_goods, set.border[3]) }) * k
            }
            LawOp::ExportBan { on, .. } => dot(set.export_axes, if *on { set.export } else { -set.export }),
            LawOp::Subsidy { rate, .. } => dot(set.subsidy_axes, rate * set.subsidy),
            LawOp::GoodLegality { legal, .. } => dot(set.legal_axes, if *legal { set.legal } else { -set.legal }),
            LawOp::PriceControl { max_price, .. } => dot(set.price_axes, if max_price.is_some() { set.price } else { -set.price }),
            LawOp::Nationalize { compensation, .. } => dot(set.nationalize_axes, set.nationalize[0]) - set.nationalize[1] * (1.0 - compensation),
            LawOp::Privatize { share, .. } => dot(set.privatize_axes, set.privatize * share),
            LawOp::Program { budget, .. } => set.program[0] + dot(set.program_axes, (budget * set.program[1]).min(1.0)),
            LawOp::CancelProgram { .. } => dot(set.cancel_axes, set.cancel),
            LawOp::ChangeRegime { regime } => match (p.regime.democratic(), regime.democratic()) {
                (true, false) => if governs { rel[2] * set.regime_end[0] + set.regime_end[1] } else { set.regime_end[2] },
                (false, true) => if governs { set.regime_open[0] - rel[2] } else { set.regime_open[1] },
                _ => if governs { set.regime_other[0] } else { set.regime_other[1] },
            },
            LawOp::TermLength { months } => { let longer = (*months - p.term_months) as f64 / set.term[0]; longer * if governs { set.term[1] } else { set.term[2] } }
            _ if reform::is_brick(op) => dot(statute::axes(co, data, op), set.institution),
            LawOp::BanParty { party: q, on } => {
                let k = if *on { 1.0 } else { -1.0 };
                if party == Some(*q) { -set.ban_own * k } else { let far = p.parties.get(*q as usize).map_or(0.0, |q| view_distance(&q.views, v) + if q.outcast { set.ban[3] } else { 0.0 }); k * (far * set.ban[0] + set.ban[1] + v[2] * set.ban[2]) }
            }
            _ => 0.0,
        };
    }
    if ops.iter().any(reform::is_brick) { s -= reform::chaos(&reform::outlooks(co, data, ops)) * (set.chaos[0] - set.chaos[1] * v.iter().map(|x| x.abs()).fold(0.0, f64::max)); }
    s.clamp(-set.most, set.most)
}

pub fn chance(w: &World, ctx: &Ctx, c: CountryId, b: &Bill) -> (bool, u32, u32) {
    let f = forecast(w, ctx.data, c, &b.ops, Sponsor::of(b), &b.support, &ctx.exposure(w, c, &b.ops));
    (f.passes(), f.yes as u32, f.needed as u32)
}
pub struct Count { pub yes: u32, pub needed: u32, pub passes: bool, pub stop: Option<&'static str>, pub over: u32 }
pub fn count(w: &World, ctx: &Ctx, c: CountryId, ops: &[LawOp]) -> Count {
    let f = forecast(w, ctx.data, c, ops, Sponsor::GOVERNMENT, &[], &ctx.exposure(w, c, ops));
    let stop = if f.passes() || f.yes < f.needed { None } else if f.veto && f.yes < f.override_needed { Some("veto") } else { Some("upper") };
    Count { yes: f.yes, needed: f.needed, passes: f.passes(), stop, over: f.override_needed }
}
pub fn forecast(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], who: Sponsor, deals: &[(u8, f64)], exposures: &[Exposure]) -> Forecast {
    let set = &rules(data).votes;
    let co = w.country(c);
    let p = &co.politics;
    let democratic = p.regime.democratic();
    let total = p.seats_total.max(1);
    let needed = if constitutional(co, data, ops) { (total as f64 * p.chamber.constitutional.max(0.5)).ceil() as u32 } else { total / 2 + 1 };
    let cost = laws::fiscal(co, data, ops);
    let strain = ((co.econ.m.debt / co.econ.m.gdp.max(1.0)) - set.strain_debt_from).clamp(0.0, 1.0) + ((co.econ.m.spending - co.econ.m.revenue) / co.econ.m.gdp.max(1.0) * set.strain_deficit[0]).clamp(0.0, set.strain_deficit[1]);
    let gov = who.government.clamp(-1.0, 1.0);
    let head = government::lead(p);
    let mut out = Forecast { needed, ..Default::default() };
    for (i, q) in p.parties.iter().enumerate() {
        let mut r: Vec<Reason> = vec![];
        let mut add = |key: &str, value: f64, who: Option<EntityRef>| if value.abs() > set.shown { r.push(Reason { key: key.into(), value, who }) };
        let me = i as u8;
        add("why.vote.ideology", ideology(w, data, c, ops, &q.views, Some(me)), None);
        add("why.vote.budget", (-cost * set.budget[0] * strain * (set.budget[1] + set.budget[2] * q.views[0]).max(set.budget[3])).clamp(set.budget_bounds[0], set.budget_bounds[1]), None);
        let e = support::electorate(co, i);
        let (mut sum, mut top) = (0.0, (0.0, None));
        for x in exposures { if let EntityRef::Group(k, g) = x.target { if k == c { let v = x.magnitude * e.get(g as usize).copied().unwrap_or(0.0) * set.voters[0]; sum += v; if v.abs() > f64::abs(top.0) { top = (v, Some(x.target)); } } } }
        add("why.vote.voters", sum.clamp(-set.voters[1], set.voters[1]), top.1);
        let local: f64 = exposures.iter().filter_map(|x| match x.target { EntityRef::Region(r) => Some(x.magnitude * support::regional_share(co, i, r) * set.voters[0]), _ => None }).sum();
        add("why.vote.regions", local.clamp(-set.voters[1], set.voters[1]), None);
        for t in w.ties.of(EntityRef::Party(c, me)) {
            let v: f64 = exposures.iter().filter(|x| x.target == t.to).map(|x| x.magnitude).sum::<f64>() * t.strength * set.sponsors[0];
            add("why.vote.sponsors", v.clamp(-set.sponsors[1], set.sponsors[1]), Some(t.to));
        }
        for x in exposures.iter().filter(|x| x.target == EntityRef::Party(c, me) && x.key != "why.vote.ideology") { add(&x.key, x.magnitude * set.touched, None); }
        if p.governing(me) { add("why.vote.coalition", gov * if head == Some(me) { set.lead } else { set.partner[0] + set.partner[1] * (q.relation + set.partner[2]).max(0.0) }, None); }
        else if democratic { if q.relation <= set.friendly { add("why.vote.opposition", -gov * (set.opposition[0] - set.opposition[1] * q.relation), None); } }
        if !democratic && !p.governing(me) { add("why.vote.loyalty", gov * if q.outcast { set.loyalty[1] } else { set.loyalty[0] }, None); }
        else if !democratic { add("why.vote.loyalty", gov * set.loyalty[2], None); }
        if !p.governing(me) && q.relation > set.friendly { add("why.vote.relations", gov * q.relation * set.relations, None); }
        if who.party == Some(me) { add("why.vote.own_bill", set.own_bill, None); }
        for d in deals.iter().filter(|d| d.0 == me) { add("why.vote.deal", d.1 * set.deal, None); }
        let own: f64 = r.iter().map(|x| x.value).sum();
        let whip = w.minds.whip(c, me, ops).map(|x| x.line);
        let score = match whip { Some(Whip::For) => own.abs().max(MindRules::of(data).club.whip), Some(Whip::Against) => -own.abs().max(MindRules::of(data).club.whip), _ => own };
        if score != own { r.push(Reason { key: "why.vote.club".into(), value: score - own, who: None }); }
        r.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs()));
        let x = (set.steep * score).tanh();
        let share = if q.banned { 0.0 } else { 0.5 + 0.5 * x.signum() * x.abs().powf(if whip == Some(Whip::Free) { 1.0 } else { 1.0 - set.discipline * q.cohesion.clamp(0.0, 1.0) }) };
        out.parties.push(Stance { party: me, score, share, yes: (share * q.seats as f64).round() as u32, reasons: r, whip, turned: whip.is_some_and(|x| x != Whip::Free) && (score > 0.0) != (own > 0.0) });
    }
    rebels(w, data, c, ops, &who, exposures, &mut out);
    out.yes = out.parties.iter().map(|s| s.yes).sum();
    let seated: u32 = p.parties.iter().map(|q| q.seats).sum();
    if p.powers.staffed && out.loose.1 > 0 { out.yes += out.loose.0; }
    else if total > seated && seated > 0 { out.yes += ((total - seated) as f64 * out.yes as f64 / seated as f64) as u32; }
    out.yes = out.yes.min(total);
    out.no = total - out.yes;
    if let Some(pr) = p.presidency.as_ref().filter(|x| x.veto_override > 0.0 && p.regime.democratic()) { let share = total as f64 * pr.veto_override; out.override_needed = if pr.veto_override > 0.5 { share.ceil() as u32 } else { share.floor() as u32 + 1 }; }
    let (upper, president) = gate::first(w, data, c, ops, &who, &out, exposures, deals);
    out.veto = president.as_ref().is_some_and(|s| !s.signs);
    out.odds = president.as_ref().map_or(1.0, |s| president::odds(data, s));
    out.upper = upper;
    out.president = president;
    out
}

pub struct Voice { pub person: PersonId, pub party: Option<u8>, pub score: f64, pub key: &'static str }
pub struct Line { pub score: f64, pub belief: f64, pub cohesion: f64, pub relation: f64, pub governing: bool }
impl Line {
    pub fn of(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], party: Option<u8>, stances: &[Stance]) -> Line {
        let p = &w.country(c).politics;
        match party.and_then(|i| p.parties.get(i as usize).map(|q| (i, q))) {
            Some((i, q)) if stances.iter().any(|s| s.party == i && s.whip == Some(Whip::Free)) => Line { score: 0.0, belief: 0.0, cohesion: q.cohesion, relation: q.relation, governing: p.governing(i) },
            Some((i, q)) => Line { score: stances.iter().find(|s| s.party == i).map_or(0.0, |s| s.score), belief: if stances.iter().any(|s| s.party == i && s.turned) { 0.0 } else { ideology(w, data, c, ops, &q.views, None) }, cohesion: q.cohesion, relation: q.relation, governing: p.governing(i) },
            None => Line { score: 0.0, belief: 0.0, cohesion: 0.0, relation: 0.0, governing: false },
        }
    }
}
#[allow(clippy::too_many_arguments)]
pub fn voice(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], who: &Sponsor, exposures: &[Exposure], x: &Person, line: &Line) -> Voice {
    let set = &rules(data).votes;
    let home = EntityRef::Country(c);
    let gov = who.government.clamp(-1.0, 1.0);
    let mut why: Vec<(f64, &'static str)> = vec![(ideology(w, data, c, ops, &x.views, None) - line.belief, "why.vote.conscience")];
    let mut interest = 0.0;
    for t in w.ties.of(EntityRef::Person(x.id)) {
        interest += exposures.iter().filter(|e| e.target == t.to).map(|e| e.magnitude).sum::<f64>() * t.strength;
        if t.to == home { match t.kind { TieKind::Leverage => why.push((gov * t.strength * set.leverage, "why.vote.blackmail")), TieKind::Funds | TieKind::Owes => why.push((gov * t.strength * set.funds, "why.vote.bribe")), _ => {} } }
    }
    why.push(((interest * set.interest[0]).clamp(-set.interest[1], set.interest[1]), "why.vote.interest"));
    why.push((x.fear * gov * set.fear, "why.vote.fear"));
    why.push(((x.opinion_of(home) - if line.governing { set.grudge[0] } else { line.relation * set.grudge[1] }).clamp(-set.grudge[2], set.grudge[2]) * gov * set.grudge[3], "why.vote.grudge"));
    for (_, v) in who.promises.iter().filter(|q| q.0 == x.id) { why.push((*v, "why.vote.promise")); }
    let own: f64 = why.iter().map(|x| x.0).sum();
    let score = line.score.clamp(-set.line_most, set.line_most) * (set.loyal[0] + set.loyal[1] * x.traits.loyalty) * (set.united[0] + set.united[1] * line.cohesion) + own;
    let key = why.iter().filter(|r| (r.0 > 0.0) == (score > 0.0)).max_by(|a, b| a.0.abs().total_cmp(&b.0.abs())).map_or("why.vote.conscience", |r| r.1);
    Voice { person: x.id, party: x.party, score, key }
}
#[allow(clippy::too_many_arguments)]
pub fn roll(w: &World, data: &GameData, c: CountryId, role: Role, ops: &[LawOp], who: &Sponsor, exposures: &[Exposure], stances: &[Stance]) -> Vec<Voice> {
    let n = w.country(c).politics.parties.len();
    let lines: Vec<Line> = (0..n).map(|i| Line::of(w, data, c, ops, Some(i as u8), stances)).collect();
    let free = Line::of(w, data, c, ops, None, stances);
    w.people.iter().filter(|x| x.country == c && x.active() && x.roles.contains(&role)).map(|x| voice(w, data, c, ops, who, exposures, x, x.party.and_then(|i| lines.get(i as usize)).unwrap_or(&free))).collect()
}

fn rebels(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], who: &Sponsor, exposures: &[Exposure], out: &mut Forecast) {
    let p = &w.country(c).politics;
    let voices = roll(w, data, c, Role::Mp, ops, who, exposures, &out.parties);
    if p.powers.staffed {
        for s in &mut out.parties {
            let q = &p.parties[s.party as usize];
            if q.seats == 0 || q.banned { continue; }
            let (mut n, mut yes) = (0u32, 0u32);
            for v in voices.iter().filter(|v| v.party == Some(s.party)) {
                n += 1;
                yes += u32::from(v.score > 0.0);
                if s.whip != Some(Whip::Free) && (v.score > 0.0) != (s.score > 0.0) { out.rebels.push(Rebel { person: v.person, yes: v.score > 0.0, votes: 1, key: v.key.into() }); }
            }
            if n > 0 { s.yes = (yes as f64 / n as f64 * q.seats as f64).round() as u32; s.share = yes as f64 / n as f64; }
        }
        for v in voices.iter().filter(|v| v.party.is_none()) { out.loose.1 += 1; out.loose.0 += u32::from(v.score > 0.0); }
        return;
    }
    let set = &rules(data).votes;
    let mut moved = vec![0u32; p.parties.len()];
    for v in voices {
        let Some((i, q)) = v.party.and_then(|i| p.parties.get(i as usize).map(|q| (i as usize, q))) else { continue };
        if q.seats == 0 || q.banned || out.parties[i].whip == Some(Whip::Free) { continue; }
        let line = out.parties[i].score;
        if (v.score > 0.0) == (line > 0.0) || v.score.abs() < set.rebel_from { continue; }
        let votes = (1 + (w.person(v.person).influence * q.seats as f64 * set.rebel_votes) as u32).min((q.seats * set.rebel_most[0] / set.rebel_most[1]).max(1).saturating_sub(moved[i]));
        if votes == 0 { continue; }
        moved[i] += votes;
        let st = &mut out.parties[i];
        st.yes = if v.score > 0.0 { (st.yes + votes).min(q.seats) } else { st.yes.saturating_sub(votes) };
        out.rebels.push(Rebel { person: v.person, yes: v.score > 0.0, votes, key: v.key.into() });
    }
    for s in &mut out.parties { let n = p.parties[s.party as usize].seats; if n > 0 { s.share = s.yes as f64 / n as f64; } }
}

#[allow(clippy::too_many_arguments)]
pub fn introduce(w: &mut World, data: &GameData, c: CountryId, title: String, text: String, ops: Vec<LawOp>, unsupported: Vec<String>, proposer: EntityRef, government: f64, urgent: bool) -> u32 {
    let date = w.date;
    let p = &mut w.country_mut(c).politics;
    let id = p.next_bill;
    p.next_bill += 1;
    p.bills.push(Bill { id, title, text, ops, unsupported, proposer, stage: BillStage::Debate, introduced: date, vote_on: if urgent { date } else { date.plus(1) }, support: vec![], cause: None, government, result: None, path: Path::default(), promises: vec![] });
    if p.bills.len() > rules(data).passage.bills_kept { let old = p.bills.iter().position(|b| b.stage != BillStage::Debate); if let Some(i) = old { p.bills.remove(i); } }
    id
}

pub fn monthly(w: &mut World, ctx: &Ctx, c: CountryId) {
    let due: Vec<u32> = w.country(c).politics.bills.iter().filter(|b| b.stage == BillStage::Debate && b.vote_on <= w.date).map(|b| b.id).collect();
    for id in due {
        if !w.country(c).politics.bills.iter().any(|b| b.id == id && b.stage == BillStage::Debate) { continue; }
        if !powers::panels::read(w, ctx, c, id) { continue; }
        let from = w.told();
        vote(w, ctx, c, id);
        if !powers::pens::written(w, c, id, from) && !w.minds.clubs.is_empty() { divided(w, c, id, from); }
    }
    if !w.minds.clubs.is_empty() { settled(w, c); }
    if !w.minds.pens.is_empty() { powers::pens::settled(w, c); }
}
fn divided(w: &mut World, c: CountryId, id: u32, from: (u32, u32)) {
    let p = &w.country(c).politics;
    let Some(b) = p.bills.iter().find(|b| b.id == id) else { return };
    let seats = |x: &Club| p.parties.get(x.party as usize).map_or(0, |q| q.seats);
    let mut turned: Vec<(u32, u32)> = w.minds.clubs.iter().filter(|x| x.country == c && x.bill == id && x.used && x.turned).map(|x| (seats(x), x.decision)).collect();
    let margin = b.result.as_ref().map(|r| (r.yes, r.needed)).or(b.path.lower.map(|l| (l.0, p.seats_total / 2 + 1)));
    turned.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    if let (Some(first), Some((yes, needed))) = (turned.first(), margin) { if turned.iter().map(|x| x.0).sum::<u32>() >= yes.abs_diff(needed) { let by = first.1; w.mark(by, from); } }
}
fn settled(w: &mut World, c: CountryId) {
    let bills = &w.country(c).politics.bills;
    let over = |x: &Club| x.country == c && bills.iter().find(|b| b.id == x.bill).is_none_or(|b| b.stage != BillStage::Debate);
    let amended = |x: &Club| bills.iter().find(|b| b.id == x.bill).is_some_and(|b| b.path.reading.as_ref().is_some_and(|r| r.advice == Advice::Amended));
    let lost: Vec<(u32, &str)> = w.minds.clubs.iter().filter(|x| over(x) && !x.used).map(|x| (x.decision, if amended(x) { AMENDED } else { PASSED })).collect();
    let left: Vec<Club> = w.minds.clubs.iter().filter(|x| !over(x)).cloned().collect();
    w.minds.clubs = left;
    for (id, why) in lost { w.minds.refuse(id, why); }
}

pub fn vote(w: &mut World, ctx: &Ctx, c: CountryId, id: u32) {
    let Some(bill) = w.country(c).politics.bills.iter().find(|b| b.id == id).cloned() else { return };
    let set = |w: &mut World, f: &dyn Fn(&mut Bill)| if let Some(b) = w.country_mut(c).politics.bills.iter_mut().find(|b| b.id == id) { f(b) };
    let Ok(ops) = ni_core::laws::validate(w, ctx.data, c, &bill.ops) else { set(w, &|b| b.stage = BillStage::Withdrawn); return };
    let exposures = ctx.exposure(w, c, &ops);
    let who = Sponsor::of(&bill);
    let mut f = forecast(w, ctx.data, c, &ops, who, &bill.support, &exposures);
    for x in w.minds.clubs.iter_mut().filter(|x| x.country == c && x.bill == id && x.ops == ops) { x.used = true; }
    let rule = &rules(ctx.data).passage;
    let mut rng = ctx.rng("politics.vote", (c.0 as u64) << 32 | id as u64);
    let total = w.country(c).politics.seats_total;
    let fresh = bill.path.step == Step::Lower;
    for s in &mut f.parties { let away = (s.yes as f64 * rng.range(0.0, rule.absent)).floor() as u32; s.yes -= away; f.yes -= away; }
    f.no = total.saturating_sub(f.yes);
    let passed = !fresh || f.yes >= f.needed;
    let next = if passed { if fresh { set(w, &|b| b.path.lower = Some((f.yes, f.no))); } gate::pass(w, ctx, c, id, &ops, &f, &exposures) } else { gate::Next::Reject { veto: false } };
    if matches!(next, gate::Next::Hold) { return; }
    let overridden = matches!(next, gate::Next::Enact { overridden: true });
    let veto = overridden || matches!(next, gate::Next::Reject { veto: true });
    let blocked = passed && matches!(next, gate::Next::Reject { veto: false });
    let ok = matches!(next, gate::Next::Enact { .. });
    let had = f.yes >= f.override_needed;
    let (yes, no) = w.country(c).politics.bills.iter().find(|b| b.id == id).and_then(|b| b.path.lower).unwrap_or((f.yes, f.no));
    f.yes = yes;
    f.no = no;
    let result = VoteResult { yes: f.yes, no: f.no, needed: f.needed, by_party: f.parties.iter().map(|s| s.yes).collect(), rebels: f.rebels.iter().take(rule.rebels_kept).map(|r| (r.person, r.yes, r.key.clone())).collect(), veto_overridden: veto.then_some(overridden) };
    let k = government::weight(w.country(c));
    let size = laws::size(w.country(c), ctx.data, &ops);
    let base = args! {"country" => EntityRef::Country(c), "title" => bill.title.clone(), "yes" => f.yes, "no" => f.no, "needed" => f.needed};
    if ok {
        let law = ops.clone();
        let (cause, _) = enact(w, ctx, c, &bill.title, ops, bill.proposer, exposures, false, 0.0);
        set(w, &|b| { b.stage = BillStage::Passed; b.cause = Some(cause); b.result = Some(result.clone()); });
        w.emit(Event::new(if overridden { "politics.veto_overridden" } else { "politics.law_passed" }, (rule.loud_passed[0] + rule.loud_passed[1] * size) * k).country(c).args(base).cause(cause));
        crate::once::settle(w, ctx, c, &law, &bill.title, cause);
    } else {
        set(w, &|b| { b.stage = BillStage::Rejected; b.result = Some(result.clone()); });
        let own = bill.government >= 1.0;
        let against = f.parties.iter().filter(|s| s.share < 0.5).max_by(|a, b| { let n = |s: &Stance| w.country(c).politics.parties[s.party as usize].seats as f64 * (0.5 - s.share); n(a).total_cmp(&n(b)) }).map(|s| s.party);
        let mut a = base;
        a.insert("against".into(), match against { Some(i) => json!(EntityRef::Party(c, i)), None => json!("#why.nobody") });
        w.emit(Event::new(if veto && had { "politics.veto_accepted" } else if veto { "politics.law_vetoed" } else if blocked { "politics.law_blocked" } else { "politics.law_rejected" }, if own { (rule.loud_lost[0] + rule.loud_lost[1] * size) * k } else { rule.loud_other * k }).country(c).args(a));
        if own {
            let p = &mut w.country_mut(c).politics;
            p.capital = (p.capital - rule.lost_capital).max(0.0);
            p.legitimacy = (p.legitimacy - rule.lost_legitimacy).max(0.0);
            for i in p.government.coalition.clone().iter().skip(1) { let s = &f.parties[*i as usize]; p.parties[*i as usize].relation -= if s.share < 0.5 { rule.partner_left[0] } else { rule.partner_left[1] }; }
        }
    }
    if bill.government >= 1.0 {
        let p = &mut w.country_mut(c).politics;
        for s in &f.parties { if !p.governing(s.party) && s.share > 0.5 { let q = &mut p.parties[s.party as usize]; q.relation = (q.relation + rule.helped).min(1.0); } }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn enact(w: &mut World, ctx: &Ctx, c: CountryId, title: &str, ops: Vec<LawOp>, proposer: EntityRef, exposures: Vec<Exposure>, decree: bool, legitimacy_cost: f64) -> (CauseId, f64) {
    let rule = &rules(ctx.data).passage;
    let date = w.date;
    let size = laws::size(w.country(c), ctx.data, &ops);
    let cause = w.cause(Some(c), if decree { "cause.decree" } else { "cause.law" }, args! {"title" => title, "country" => EntityRef::Country(c), "by" => proposer}, false);
    let gains: Vec<f64> = { let p = &w.country(c).politics; p.parties.iter().enumerate().map(|(i, q)| ideology(w, ctx.data, c, &ops, &q.views, Some(i as u8))).collect() };
    let reading = powers::court::read(w, ctx.data, c, &ops, decree && powers::court::reserved(w.country(c), ctx.data, date, &ops));
    let was = w.country(c).politics.regime;
    let before = w.country(c).institutions.list.clone();
    let plan = rollout::draft(w.country(c), ctx.data, &ops, w.date);
    let previous = ni_core::laws::enact(w, ctx.data, c, &ops, cause);
    let co = w.country_mut(c);
    let (mut firms, mut n) = (0.0, 0.0);
    for x in &exposures {
        match x.target {
            EntityRef::Group(k, g) if k == c => {
                let z = &mut co.politics.grievances[(g as usize).min(9)];
                *z = if x.magnitude < 0.0 { (*z - x.magnitude * (rule.grievance[0] + rule.grievance[1] * size)).min(1.0) } else { (*z - x.magnitude * rule.grievance[2]).max(0.0) };
            }
            EntityRef::Firm(_) | EntityRef::Industry(..) => { firms += x.magnitude; n += 1.0; }
            _ => {}
        }
    }
    let p = &mut co.politics;
    if n > 0.0 { let hit: f64 = (firms / n * rule.elites[0]).clamp(rule.elites[1], rule.elites[2]); p.pillars[2] = (p.pillars[2] + hit).clamp(0.0, 1.0); co.explain.add("pillar.elites", "why.law", hit, Some(cause)); }
    let p = &mut co.politics;
    for (q, g) in p.parties.iter_mut().zip(&gains) { q.relation = (q.relation + (g * rule.relation[0]).clamp(rule.relation[1], rule.relation[2])).clamp(-1.0, 1.0); }
    crate::tenure::law(p, crate::tenure::book(ctx.data).w.hurt, &gains);
    if legitimacy_cost > 0.0 { p.legitimacy = (p.legitimacy - legitimacy_cost).max(0.0); co.explain.add("legitimacy", "why.legitimacy.decree", -legitimacy_cost, Some(cause)); }
    let p = &mut co.politics;
    p.laws.push(Law { title: title.into(), ops: ops.clone(), date, cause, previous, decree, repealed: false });
    if p.laws.len() > rule.laws_kept { p.laws.remove(0); }
    for x in exposures.iter().filter(|x| !(x.key == "why.vote.ideology" && matches!(x.target, EntityRef::Party(..)))) { w.impact(x.target, x.magnitude, x.money, cause); }
    reform::enacted(w, ctx, c, &before, &ops, cause);
    rollout::start(w, ctx.data, c, title, &ops, plan, &exposures, cause);
    aftermath(w, ctx, c, was, &ops, cause);
    powers::enacted(w, ctx, c, &ops, reading, &gains, cause, &exposures);
    (cause, size)
}

fn aftermath(w: &mut World, ctx: &Ctx, c: CountryId, was: Regime, ops: &[LawOp], cause: CauseId) {
    let set = &rules(ctx.data).regime;
    let date = w.date;
    for op in ops {
        match op {
            LawOp::BanParty { party, on: true } => {
                let co = w.country_mut(c);
                let p = &mut co.politics;
                let voters = p.parties[*party as usize].polls;
                p.parties[*party as usize].seats = 0;
                p.government.coalition.retain(|x| x != party);
                p.portfolio.retain(|x| x.1 != *party);
                let q = &mut p.parties[*party as usize];
                q.cells = (voters * set.banned[0]).max(set.banned[1]);
                q.pending = None;
                q.list = None;
                q.drivers.clear();
                parties::outcry(w, ctx, c, *party, voters, cause);
                let k = government::weight(w.country(c));
                w.emit(Event::new("politics.party_banned", (set.loud_banned[0] + set.loud_banned[1] * voters).min(set.loud_banned[2]) * k).country(c).entity(EntityRef::Party(c, *party)).cause(cause).args(args! {"country" => EntityRef::Country(c), "party" => EntityRef::Party(c, *party)}));
            }
            LawOp::BanParty { party, on: false } => { let share = w.country(c).politics.parties[*party as usize].cells.max(set.returns); parties::enter(w, ctx, c, *party as usize, share); }
            LawOp::ChangeRegime { regime } if *regime != was => {
                transition(w, ctx, c, was, *regime);
                let k = government::weight(w.country(c));
                w.emit(Event::new("politics.regime_change", set.loud_change * k).country(c).args(args! {"country" => EntityRef::Country(c), "old" => format!("#regime.{}", laws::regime_id(was)), "new" => format!("#regime.{}", laws::regime_id(*regime))}).cause(cause));
            }
            LawOp::TermLength { months } => { let p = &mut w.country_mut(c).politics; if let Some(n) = p.next_election { let last = p.elections.last().map_or(p.government.since, |e| e.date); p.next_election = Some(last.plus(*months).max(date.plus(set.sooner)).max(if n.months_since(date) < set.sooner { n } else { date.plus(set.sooner) })); } }
            _ => {}
        }
    }
}
pub fn transition(w: &mut World, ctx: &Ctx, c: CountryId, was: Regime, now: Regime) {
    let set = &rules(ctx.data).regime;
    let date = w.date;
    let name = government::leader_name(w, c);
    let p = &mut w.country_mut(c).politics;
    p.regime = now;
    let l = government::lead(p);
    let person = Some(p.government.leader);
    let born = date.year() - set.ruler_age;
    if matches!(now, Regime::Presidential | Regime::SemiPresidential) {
        if p.presidency.is_none() { p.presidency = Some(Presidency { person, name: name.clone(), party: l, next: date.plus(p.term_months.max(set.term_least)), term_months: p.term_months.max(set.term_least), veto_override: set.veto_override, ..Default::default() }); }
        if let Some(x) = &mut p.presidency { x.powers = if now == Regime::Presidential { set.powers[0] } else { set.powers[1] }; if x.term_months < set.term_least { x.term_months = set.term; } }
    } else if now != Regime::Autocracy && !(now == Regime::Parliamentary && was == Regime::SemiPresidential) { p.presidency = None; }
    if now.democratic() {
        p.ruler = None;
        if !was.democratic() { p.next_election = Some(date.plus(set.first_vote)); p.legitimacy = (p.legitimacy + set.freed).min(1.0); p.revolt = 0.0; }
        else if p.next_election.is_none() { p.next_election = Some(date.plus(set.next_vote)); }
        parties::revive(w, ctx, c);
    } else {
        if p.ruler.is_none() { p.ruler = Some(Ruler { person, name, female: false, born, heir: None, clarity: match now { Regime::AbsoluteMonarchy => set.clarity[0], Regime::OneParty | Regime::Theocracy => set.clarity[1], _ => set.clarity[2] } }); }
        if was.democratic() { p.legitimacy = (p.legitimacy - set.seized[0]).max(0.0); p.revolt = (p.revolt + set.seized[1]).min(set.seized[2]); }
        if matches!(now, Regime::AbsoluteMonarchy | Regime::Theocracy) { p.fourth = "clergy".into(); } else if now == Regime::OneParty { p.fourth = "apparatus".into(); }
        p.forming = None;
    }
}

#[derive(Clone, Debug)]
pub enum Offer { Law(Vec<LawOp>), Office(Office), Region(RegionId, f64), Bill(u32) }
pub fn appraise(w: &World, data: &GameData, c: CountryId, bill: &Bill, party: u8, offer: &Offer, exposures: &[Exposure]) -> (f64, f64) {
    let set = &rules(data).bargain;
    let co = w.country(c);
    let p = &co.politics;
    let f = forecast(w, data, c, &bill.ops, Sponsor::of(bill), &bill.support, exposures);
    let need = (set.margin - f.parties[party as usize].score).max(0.0);
    let q = &p.parties[party as usize];
    let trust = set.trust[0] + set.trust[1] * government::kept_share(p, false).unwrap_or(set.trust[2]) + set.trust[3] * q.relation;
    let value = match offer {
        Offer::Law(ops) => { let i = ideology(w, data, c, ops, &q.views, Some(party)); i * set.law[0] + if laws::size(co, data, ops) > set.law[1] { set.law[2] } else { 0.0 } }
        Offer::Office(o) => if p.portfolio.iter().any(|x| x.0 == *o && x.1 == party) { 0.0 } else { (match o { Office::Finance | Office::Interior | Office::Foreign | Office::Defense => set.office[0], Office::HeadOfGovernment => set.office[1], _ => set.office[2] }) * if q.outcast { set.office[3] } else { 1.0 } },
        Offer::Region(r, money) => { let gdp = co.econ.m.gdp.max(1.0); (money / gdp * set.region[0]).min(1.0).sqrt() * set.region[1] * (set.region[2] + support::regional_share(co, party as usize, *r) * set.region[3]).min(set.region[4]) }
        Offer::Bill(id) => p.bills.iter().find(|b| b.id == *id && b.stage == BillStage::Debate).map_or(0.0, |b| (ideology(w, data, c, &b.ops, &q.views, Some(party)) * set.bill[0] + set.bill[1]).max(0.0)),
    };
    (value.max(0.0) * trust.clamp(set.trust_bounds[0], set.trust_bounds[1]), need)
}
