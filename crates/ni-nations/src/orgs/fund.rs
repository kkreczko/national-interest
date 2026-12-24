use super::*;

pub const CONDITIONS: [&str; 9] = ["deficit", "vat", "public_wages", "pension_level", "subsidy_energy", "privatize", "float", "cb_independence", "anticorruption"];
pub const SECTORS: [&str; 3] = ["infrastructure", "education", "health"];
const PARTS: u32 = 8;

pub fn weigh(w: &mut World) {
    let q: Vec<f64> = w.country_ids().map(|c| if w.orgs.member("fund", c) { gdp_usd(w, c).max(0.0).powf(0.8) } else { 0.0 }).collect();
    let sum = q.iter().sum::<f64>().max(1e-9);
    w.orgs.quota = q.into_iter().map(|x| x / sum).collect();
}
fn deficit(c: &Country) -> f64 { (c.econ.m.spending - c.econ.m.revenue) / c.econ.m.gdp.max(1e-9) }
fn cover(c: &Country) -> f64 { c.econ.m.reserves / (c.econ.m.imports / 12.0 / c.econ.m.fx.max(1e-9)).max(1e-9) }
pub fn trouble(c: &Country) -> Why {
    let (m, x) = (&c.econ.m, &c.econ.x);
    let floating = matches!(x.cur.regime, FxRegime::Float | FxRegime::Union | FxRegime::Adopted);
    let mut v = vec![("funding", if x.funding > 0.0 { ((0.9 - x.funding) * 2.5).clamp(0.0, 0.9) } else { 0.0 }), ("default", if x.default_months > 0 { 0.5 } else { 0.0 }), ("inflation", ((m.inflation - 0.2) * 0.8).clamp(0.0, 0.5)), ("panic", (x.panic - 0.35).max(0.0)), ("currency", (0.8 * x.cur.threat).clamp(0.0, 0.5))];
    if m.imports > 0.0 && m.reserves > 0.0 { v.push(("reserves", ((2.5 - cover(c)) / 2.5).clamp(0.0, 1.0) * if floating { 0.2 } else { 0.55 })); }
    v.into_iter().filter(|x| x.1 > 0.01).map(|(k, x)| (format!("why.fund.{k}"), x)).collect()
}
pub fn need(c: &Country) -> f64 { vote::total(&trouble(c)) }
pub fn current(w: &World, c: CountryId) -> Option<usize> { w.orgs.programmes.iter().position(|p| p.country == c && matches!(p.phase, LoanPhase::Asked | LoanPhase::Active | LoanPhase::Held)) }
fn owing(w: &World, c: CountryId) -> bool { w.orgs.programmes.iter().any(|p| p.country == c && p.phase == LoanPhase::Repaying && p.owed > 0.3 * p.total) }

fn state_firm(c: &Country) -> Option<&Firm> { c.firms.iter().filter(|f| f.ownership == Ownership::State && !f.bankrupt).max_by(|a, b| a.workers.total_cmp(&b.workers).then(b.id.cmp(&a.id))) }
pub fn terms(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Condition> {
    let c = w.country(me);
    let p = |k: &str| c.policy(ctx.data.policy(k));
    let strict = 0.7 + 0.6 * head_trait(w, "fund", |t| t.competence);
    let gap = deficit(c);
    let mut v: Vec<(f64, &str, f64, f64, i32)> = vec![];
    if gap > 0.03 { v.push((2.0, "deficit", gap, (gap - 0.02 * strict).max(0.028), 6)); }
    if gap > 0.035 && p("vat") < 0.24 { v.push((1.0 + gap, "vat", p("vat"), (p("vat") + 0.02 * strict).min(0.25), 9)); }
    if p("subsidy_energy") > 0.004 { v.push((0.8 + 20.0 * p("subsidy_energy"), "subsidy_energy", p("subsidy_energy"), p("subsidy_energy") * 0.5, 9)); }
    if p("public_wages") > 0.85 && gap > 0.02 { v.push((0.9, "public_wages", p("public_wages"), p("public_wages") - 0.06 * strict, 12)); }
    if p("pension_level") > 0.4 && gap > 0.04 { v.push((0.7, "pension_level", p("pension_level"), p("pension_level") * 0.94, 15)); }
    if c.econ.m.inflation > 0.08 && p("cb_independence") < 0.75 { v.push((1.5, "cb_independence", p("cb_independence"), (p("cb_independence") + 0.25).min(0.8), 9)); }
    if p("anticorruption") < 0.55 { v.push((0.75, "anticorruption", p("anticorruption"), p("anticorruption") + 0.12, 12)); }
    if matches!(c.econ.x.cur.regime, FxRegime::Peg | FxRegime::Managed) && c.econ.x.cur.threat > 0.1 { v.push((1.8, "float", 0.0, 1.0, 6)); }
    let firm = state_firm(c);
    if let Some(f) = firm { if gap > 0.03 { v.push((0.65, "privatize", 1.0, 0.0, 18)); let _ = f; } }
    if v.is_empty() { v.push((1.0, "deficit", gap, (gap - 0.01).max(0.0), 9)); }
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.into_iter().take(5).map(|(_, k, from, target, m)| Condition { key: k.into(), from, target, due: w.date.plus(m), firm: if k == "privatize" { firm.map(|f| f.id) } else { None }, met: false }).collect()
}
pub fn met(w: &World, ctx: &Ctx, me: CountryId, x: &Condition) -> bool {
    let c = w.country(me);
    match x.key.as_str() {
        "deficit" => deficit(c) <= x.target + 0.003 || c.measures.iter().any(|m| matches!(&m.op, LawOp::Limit { matter, max: Some(v), on: true, .. } if matter == "deficit" && *v <= x.target + 0.002)),
        "float" => matches!(c.econ.x.cur.regime, FxRegime::Float) || c.econ.x.cur.moving.as_ref().is_some_and(|m| m.to == FxRegime::Float),
        "privatize" => x.firm.and_then(|f| c.firms.get(f.idx())).is_none_or(|f| f.ownership != Ownership::State || f.bankrupt) || c.pending_ops.iter().any(|(o, _)| matches!(o, LawOp::Privatize { firm, .. } if Some(*firm) == x.firm)),
        k => { let v = c.policy(ctx.data.policy(k)); if x.target >= x.from { v >= x.target - 0.004 } else { v <= x.target + 0.004 } }
    }
}
fn ops(w: &World, me: CountryId, x: &Condition) -> Vec<LawOp> {
    let _ = (w, me);
    match x.key.as_str() {
        "deficit" => vec![LawOp::Limit { matter: "deficit".into(), label: String::new(), who: String::new(), min: None, max: Some(x.target), on: true, months: 12 }],
        "privatize" => x.firm.map(|firm| vec![LawOp::Privatize { firm, share: 0.6 }]).unwrap_or_default(),
        k => vec![LawOp::SetPolicy { policy: k.into(), value: x.target }],
    }
}
fn route(w: &World, ctx: &Ctx, me: CountryId, x: &Condition, source: Source) -> Option<(usize, Command, Preview)> {
    let sys = |id: &str| ctx.systems.iter().position(|s| s.id() == id);
    if x.key == "float" { let cmd = Command::new(me, source, "economy.currency_regime", json!({"regime": "float"})); let i = sys("economy")?; let p = ctx.systems[i].preview(w, ctx, &cmd).ok()?; return Some((i, cmd, p)); }
    let i = sys("politics")?;
    let title = ctx.data.text(&w.settings.lang, &format!("fund.law.{}", x.key)).to_string();
    let list = json!(ops(w, me, x));
    ["politics.bill", "politics.decree"].iter().find_map(|a| { let cmd = Command::new(me, source, a, json!({"title": title, "ops": list})); ctx.systems[i].preview(w, ctx, &cmd).ok().map(|p| (i, cmd, p)) })
}

fn creditors(w: &World, ctx: &Ctx, p: &Programme) -> (Vec<Ballot>, f64) {
    let me = p.country;
    let c = w.country(me);
    let hurt = need(c);
    let broke = w.orgs.programmes.iter().filter(|q| q.country == me && q.phase == LoanPhase::Broken).count() as f64;
    let size = (gdp_usd(w, me) / 2.0e6).min(0.12);
    let clean = c.policy(ctx.data.policy("anticorruption"));
    let mut order: Vec<CountryId> = w.country_ids().filter(|x| *x != me && w.orgs.quota[x.i()] > 0.0).collect();
    order.sort_by(|a, b| w.orgs.quota[b.i()].total_cmp(&w.orgs.quota[a.i()]).then(a.cmp(b)));
    let mut list: Vec<Ballot> = vec![];
    let (mut yes, mut all) = (0.0, 0.0);
    for v in order {
        let q = w.orgs.quota[v.i()];
        let mut why: Why = vec![("need".into(), (0.6 * hurt).min(0.35)), ("friend".into(), 0.8 * w.diplomacy.score(v, me) / 100.0), ("trade".into(), (2.0 * trade_share(w, v, me)).min(0.3)), ("contagion".into(), size), ("corruption".into(), -0.3 * (0.5 - clean).max(0.0)), ("past".into(), -0.3 * broke), ("isolated".into(), -0.45 * w.orgs.isolated(me)), ("asked".into(), -(p.total / gdp_usd(w, me).max(1.0) - 0.04).max(0.0) * 2.5)];
        if at_war(w, v, me) { why.push(("war".into(), -1.0)); }
        why.retain(|x| x.1.abs() > 0.015);
        for x in &mut why { x.0 = format!("why.vote.{}", x.0); }
        let score = vote::total(&why);
        let vote = if score > 0.02 { 1 } else if score < -0.08 { -1 } else { 0 };
        if vote != 0 { all += q; if vote > 0 { yes += q; } }
        if list.len() < 24 { list.push(Ballot { country: v, vote, veto: false, score, why }); }
    }
    (list, if all > 0.0 { yes / all } else { 0.0 })
}
pub fn backing(w: &World, ctx: &Ctx, me: CountryId, share: f64) -> f64 { creditors(w, ctx, &proposal(w, ctx, me, share)).1 }
fn proposal(w: &World, ctx: &Ctx, me: CountryId, share: f64) -> Programme { Programme { country: me, asked: w.date, total: share * gdp_usd(w, me), conditions: terms(w, ctx, me), ..Default::default() } }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let me = cmd.actor;
    let c = w.country(me);
    let mut p = Preview::default();
    match cmd.action.trim_start_matches("nations.") {
        "fund_program" => {
            if !w.orgs.member("fund", me) { return Err("we do not belong to the International Monetary Fund".into()); }
            if current(w, me).is_some() { return Err("we already have a Fund programme".into()); }
            if owing(w, me) { return Err("we must repay the previous programme first".into()); }
            if c.econ.x.cur.imf.is_some() { return Err("a Fund loan for currency reserves is already running".into()); }
            if w.orgs.programmes.iter().any(|q| q.country == me && matches!(q.phase, LoanPhase::Refused | LoanPhase::Broken) && w.date.months_since(q.asked) < 12) { return Err("the Fund refused recently; we must wait a year".into()); }
            if need(c) < 0.2 { return Err("the Fund rescues only states in crisis".into()); }
            let share = cmd.num("share")?.clamp(0.005, 0.15);
            let plan = proposal(w, ctx, me, share);
            let (list, support) = creditors(w, ctx, &plan);
            p.cost.capital = 8.0;
            p.success = Some(if support > 0.5 { 1.0 } else { 0.0 });
            p.effects.insert("support".into(), support);
            p.effects.insert("tranche".into(), share * c.econ.m.gdp / PARTS as f64);
            p.effects.insert("conditions".into(), plan.conditions.len() as f64);
            for b in list.iter().take(6) { if b.vote >= 0 { p.winners.push((cref(b.country), b.score.min(1.0), "why.vote.creditor".into())); } else { p.losers.push((cref(b.country), b.score.max(-1.0), "why.vote.creditor".into())); } }
            for g in [0u8, 2, 8] { p.losers.push((EntityRef::Group(me, g), -0.2, "why.fund.austerity".into())); }
            p.warnings.push("warn.fund_terms".into());
        }
        "fund_comply" => {
            let i = current(w, me).filter(|i| w.orgs.programmes[*i].phase != LoanPhase::Asked).ok_or("we have no Fund programme")?;
            let k = cmd.str("condition")?;
            let x = w.orgs.programmes[i].conditions.iter().find(|x| x.key == k).ok_or("the Fund does not require this of us")?;
            if met(w, ctx, me, x) { return Err("this condition has already been met".into()); }
            if let Some((_, _, q)) = route(w, ctx, me, x, cmd.source) { p = q; } else if ctx.systems.iter().any(|s| s.id() == "politics") && x.key != "float" { return Err("parliament and the government cannot pass this law now".into()); } else {
                p.cost.capital = 6.0;
                for e in ctx.exposure(w, me, &ops(w, me, x)).into_iter().take(10) { if e.magnitude > 0.0 { p.winners.push((e.target, e.magnitude, e.key)); } else { p.losers.push((e.target, e.magnitude, e.key)); } }
            }
            p.effects.insert("target".into(), x.target);
        }
        _ => {
            let k = cmd.str("sector")?;
            if !SECTORS.contains(&k) { return Err("unknown step".into()); }
            if !w.orgs.member("fund", me) { return Err("we do not belong to the World Bank".into()); }
            let rich = gdp_usd(w, me) * 1000.0 / c.population().max(1.0);
            if rich > 15_000.0 { return Err("the World Bank lends only to poorer states".into()); }
            if w.orgs.loans.iter().any(|l| l.country == me && !l.closed && l.drawn < l.total) { return Err("the previous Bank loan is still running".into()); }
            if w.orgs.isolated(me) > 0.45 { return Err("the World Bank does not deal with an isolated state".into()); }
            if c.econ.x.default_months > 0 { return Err("a state in default cannot get such a loan".into()); }
            let share = cmd.num("share")?.clamp(0.002, 0.04);
            p.cost.capital = 3.0;
            p.effects.insert("yearly_spending".into(), share / 3.0);
            p.effects.insert("owed".into(), share * c.econ.m.gdp);
            if c.policy(ctx.data.policy("anticorruption")) < 0.3 { p.warnings.push("warn.loan_theft".into()); }
        }
    }
    Ok(p)
}
pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    match cmd.action.trim_start_matches("nations.") {
        "fund_program" => {
            let mut p = proposal(w, ctx, me, cmd.num("share")?.clamp(0.005, 0.15));
            p.id = fresh(w);
            let cause = w.cause(Some(me), "cause.fund", args! {"country" => cref(me)}, false);
            p.cause = Some(cause);
            w.emit(Event::new("fund_asked", 56.0).country(me).cause(cause).args(args! {"country" => cref(me), "usd" => p.total.round() as i64}));
            w.orgs.programmes.push(p);
            done("result.fund_asked", cause, args! {})
        }
        "fund_comply" => {
            let i = current(w, me).ok_or("we have no Fund programme")?;
            let k = cmd.str("condition")?;
            let x = w.orgs.programmes[i].conditions.iter().find(|x| x.key == k).cloned().ok_or("the Fund does not require this of us")?;
            if let Some((s, order, _)) = route(w, ctx, me, &x, cmd.source) { return ctx.systems[s].apply(w, ctx, &order); }
            let cause = w.cause(Some(me), "cause.fund_reform", args! {"country" => cref(me), "what" => format!("#fund.condition.{k}")}, false);
            let list = ops(w, me, &x);
            for e in ctx.exposure(w, me, &list) { w.impact(e.target, e.magnitude, e.money, cause); }
            ni_core::laws::enact(w, ctx.data, me, &list, cause);
            done("result.fund_reform", cause, args! {"what" => format!("#fund.condition.{k}")})
        }
        _ => {
            let (sector, share) = (cmd.str("sector")?.to_string(), cmd.num("share")?.clamp(0.002, 0.04));
            let cause = w.cause(Some(me), "cause.bank_loan", args! {"country" => cref(me)}, false);
            let id = fresh(w);
            let total = share * gdp_usd(w, me);
            let since = w.date;
            let policy = format!("spend_{sector}");
            let old = w.country(me).policy(ctx.data.policy(&policy));
            ni_core::laws::enact(w, ctx.data, me, &[LawOp::SetPolicy { policy, value: old + share / 3.0 }], cause);
            w.orgs.loans.push(DevLoan { id, country: me, sector: sector.clone(), total, drawn: 0.0, owed: 0.0, since, halted: false, closed: false, cause });
            w.emit(Event::new("bank_loan", 44.0).country(me).cause(cause).args(args! {"country" => cref(me), "usd" => total.round() as i64, "sector" => format!("#sector.{sector}")}));
            done("result.bank_loan", cause, args! {})
        }
    }
}

fn collect(w: &mut World, me: CountryId, usd: f64, lenders: &[(CountryId, f64)]) -> f64 {
    let mut got = 0.0;
    for (l, k) in lenders { let local = usd * k * w.country(me).econ.m.fx; let sent = transfer(w, me, *l, local); got += sent / w.country(me).econ.m.fx.max(1e-9); }
    got
}
pub fn month(w: &mut World, ctx: &Ctx) {
    let now = w.date;
    if now.month() == 1 && now.year() % 5 == 0 { weigh(w); }
    for i in 0..w.orgs.programmes.len() {
        let p = w.orgs.programmes[i].clone();
        let me = p.country;
        let cause = p.cause.unwrap_or(CauseId(0));
        match p.phase {
            LoanPhase::Asked if now > p.asked => {
                let (ballots, support) = creditors(w, ctx, &p);
                let ok = support > 0.5;
                let mut lenders: Vec<(CountryId, f64)> = w.country_ids().filter(|c| *c != me && w.orgs.quota[c.i()] > 0.0 && w.country(*c).econ.x.default_months == 0 && need(w.country(*c)) < 0.2).map(|c| (c, w.orgs.quota[c.i()])).collect();
                lenders.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
                lenders.truncate(25);
                let sum: f64 = lenders.iter().map(|x| x.1).sum::<f64>().max(1e-9);
                for x in &mut lenders { x.1 /= sum; }
                let q = &mut w.orgs.programmes[i];
                q.ballots = ballots;
                q.support = support;
                q.phase = if ok { LoanPhase::Active } else { LoanPhase::Refused };
                q.since = now;
                q.next = now;
                q.lenders = lenders;
                for x in &mut q.conditions { x.due = x.due.plus(now.months_since(p.asked)); }
                w.impact(cref(me), if ok { 0.1 } else { -0.3 }, 0.0, cause);
                w.emit(Event::new(if ok { "fund_agreed" } else { "fund_refused" }, 62.0).country(me).cause(cause).args(args! {"country" => cref(me), "percent" => (support * 100.0).round() as i64, "n" => p.conditions.len()}));
                if ok { pay(w, i); }
            }
            LoanPhase::Active | LoanPhase::Held => {
                let mut late = vec![];
                for k in 0..p.conditions.len() { let x = &p.conditions[k]; let yes = met(w, ctx, me, x); w.orgs.programmes[i].conditions[k].met = yes; if !yes && x.due <= now { late.push(x.key.clone()); } }
                if now < p.next.plus(3) { continue; }
                w.orgs.programmes[i].next = now;
                if late.is_empty() {
                    w.orgs.programmes[i].phase = LoanPhase::Active;
                    w.orgs.programmes[i].strikes = 0;
                    pay(w, i);
                    if w.orgs.programmes[i].paid >= PARTS {
                        w.orgs.programmes[i].phase = LoanPhase::Repaying;
                        w.emit(Event::new("fund_finished", 54.0).country(me).cause(cause).args(args! {"country" => cref(me)}));
                        w.impact(cref(me), 0.2, 0.0, cause);
                    }
                } else {
                    let q = &mut w.orgs.programmes[i];
                    q.strikes += 1;
                    q.phase = LoanPhase::Held;
                    let broken = q.strikes >= 4;
                    if broken { q.phase = LoanPhase::Broken; }
                    let first = q.strikes == 1;
                    let what = format!("#fund.condition.{}", late[0]);
                    if broken { w.impact(cref(me), -0.35, 0.0, cause); isolate(w, me, 0.05); for (l, k) in p.lenders.iter().filter(|x| x.1 > 0.03) { shift(w, me, *l, -20.0 * k.min(0.3), 0.4); } }
                    if first || broken { w.emit(Event::new(if broken { "fund_broken" } else { "fund_held" }, if broken { 66.0 } else { 60.0 }).country(me).cause(cause).args(args! {"country" => cref(me), "what" => what})); }
                }
            }
            LoanPhase::Repaying | LoanPhase::Broken if p.owed > 0.01 => {
                w.orgs.programmes[i].owed *= 1.0 + 0.035 / 12.0;
                if now.months_since(p.since) >= 40 {
                    let got = collect(w, me, (p.total / 60.0).min(p.owed), &p.lenders);
                    let q = &mut w.orgs.programmes[i];
                    q.owed = (q.owed - got).max(0.0);
                    if q.owed <= 0.01 { if q.phase == LoanPhase::Repaying { q.phase = LoanPhase::Closed; } q.owed = 0.0; w.emit(Event::new("fund_repaid", 40.0).country(me).cause(cause).args(args! {"country" => cref(me)})); }
                }
            }
            _ => {}
        }
    }
    w.orgs.programmes.retain(|p| p.owed > 0.0 || now.months_since(p.asked) < 120);
    let ac = ctx.data.policy("anticorruption");
    for i in 0..w.orgs.loans.len() {
        let l = w.orgs.loans[i].clone();
        if l.closed { continue; }
        let age = now.months_since(l.since);
        if age < 36 && !l.halted {
            let part = l.total / 36.0;
            mission::receive(w, l.country, part);
            let q = &mut w.orgs.loans[i];
            q.drawn += part;
            q.owed += part;
            if age == 12 && w.country(l.country).policy(ac) < 0.25 && w.country(l.country).econ.m.shadow_share > 0.2 {
                w.orgs.loans[i].halted = true;
                standing_loss(w, l.country, 0.03);
                w.impact(cref(l.country), -0.15, 0.0, l.cause);
                w.emit(Event::new("bank_theft", 52.0).country(l.country).cause(l.cause).args(args! {"country" => cref(l.country)}));
            }
        } else if age > 60 {
            let usd = (l.drawn / 180.0).min(l.owed) * 1.01;
            let c = w.country_mut(l.country);
            let (gov, fx, rate) = (c.econ.gov, c.econ.fx_dealer, c.econ.m.fx.max(1e-9));
            let got = c.econ.ledger.pay(gov, fx, usd * rate, Flow::ForeignAid) / rate;
            let q = &mut w.orgs.loans[i];
            q.owed = (q.owed - got).max(0.0);
            q.closed = q.owed <= 0.001;
        }
    }
    w.orgs.loans.retain(|l| !l.closed);
}
fn pay(w: &mut World, i: usize) {
    let p = w.orgs.programmes[i].clone();
    let usd = p.total / PARTS as f64;
    let mut got = 0.0;
    for (l, k) in &p.lenders { let rate = w.country(*l).econ.m.fx.max(1e-9); got += transfer(w, *l, p.country, usd * k * rate) / rate; }
    let q = &mut w.orgs.programmes[i];
    q.paid += 1;
    q.drawn += got;
    q.owed += got;
    let n = q.paid;
    let cause = p.cause.unwrap_or(CauseId(0));
    w.impact(cref(p.country), 0.06, 0.0, cause);
    w.emit(Event::new("fund_tranche", 47.0).country(p.country).cause(cause).args(args! {"country" => cref(p.country), "n" => n, "of" => PARTS, "usd" => got.round() as i64}));
}
