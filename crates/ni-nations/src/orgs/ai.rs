use super::*;

fn add(out: &mut Vec<Candidate>, action: &str, params: Value, key: &str, x: Option<CountryId>, v: &[(&str, f64)]) {
    let mut a = args! {};
    if let Some(x) = x { a.insert("country".into(), json!(cref(x))); }
    out.push(Candidate { action: format!("nations.{action}"), params, key: format!("option.{key}"), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
}
fn motive(w: &World, me: CountryId, x: &Issue) -> f64 {
    let d = &w.diplomacy;
    let own = if x.victim == Some(me) { 0.8 } else { x.victim.map_or(0.0, |v| 0.35 * d.score(me, v) / 100.0) };
    own + 0.5 * d.threat(me, x.target) - 0.45 * d.score(me, x.target) / 100.0 + if w.country(me).politics.regime.democratic() { 0.25 * x.gravity } else { 0.0 }
}

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let mut out = vec![];
    if !w.orgs.ready { return out; }
    let o = &w.orgs;
    let c = w.country(me);
    let iso = |x: CountryId| w.country(x).iso3.clone();
    let now = w.date;
    if o.member("un", me) {
        let council = o.council(now);
        let seated = council.contains(&me);
        let mut best: Option<(f64, Candidate)> = None;
        for x in o.agenda.iter().take(14) {
            let host = x.victim.unwrap_or(x.target);
            if x.target == me && x.key != "strife" { continue; }
            let m = motive(w, me, x);
            let mut offer = |score: f64, kind: &str, scope: &str, v: &[(&str, f64)]| {
                let mut p = json!({"country": iso(x.target), "kind": kind, "forum": "council"});
                if kind == "sanctions" { p["scope"] = json!(scope); }
                let mut one = vec![];
                add(&mut one, "resolution", p, &format!("un_{kind}"), Some(x.target), v);
                if best.as_ref().is_none_or(|b| score > b.0) { best = one.pop().map(|c| (score, c)); }
            };
            let calls = host == me && (x.victim.is_some() || agenda::consent(w, me) > 0.0) && x.options.iter().any(|f| f.kind == "peacekeeping") && {
                let d = Draft { kind: "peacekeeping".into(), target: x.target, victim: x.victim, sponsor: Some(me), matter: x.key.clone(), gravity: x.gravity, ..Default::default() };
                vote::tally(&vote::poll(w, ctx, &d, &council, false)).0 >= 6
            };
            if x.key != "strife" && calls || x.options.iter().any(|f| f.kind == "peacekeeping" && f.passes) && (seated || calls) && (x.key != "strife" || x.gravity > 0.3) {
                if x.key != "war" || calls { offer(0.2 * x.gravity + f64::from(host == me) * 0.4, "peacekeeping", "", &[("security", 0.35), ("prestige", 0.25), ("stability", 0.3)]); }
            }
            if !(seated && m > 0.25 || m > 0.6) || matches!(x.key.as_str(), "strife" | "aftermath") { continue; }
            let strong = x.options.iter().filter(|f| f.passes && f.kind != "peacekeeping" && vote::weight(&f.kind, &f.scope) <= 0.2 + m).max_by(|a, b| vote::weight(&a.kind, &a.scope).total_cmp(&vote::weight(&b.kind, &b.scope)));
            if let Some(f) = strong { offer(m * x.gravity + 0.2, &f.kind, &f.scope, &[("security", 0.35 * m), ("prestige", 0.25), ("ideology", 0.35 * m)]); }
            else if m > 0.55 && x.gravity > 0.4 && !o.drafts.iter().any(|d| d.target == x.target && d.stage == Stage::Vetoed && now.months_since(d.tabled) < 30 && d.gravity > x.gravity - 0.12) { offer(0.5 * m * x.gravity, "condemn", "", &[("prestige", 0.4 * m), ("ideology", 1.2 * m)]); }
        }
        out.extend(best.map(|x| x.1));
        for d in o.drafts.iter().filter(|d| d.stage == Stage::Tabled) {
            if o.permanent.contains(&me) && !d.assembly && !d.warned.contains(&me) && d.sponsor.is_some() && vote::ballot(w, ctx, me, d, false).veto { add(&mut out, "veto_threat", json!({"draft": d.id}), "veto_threat", Some(d.target), &[("prestige", 0.3), ("power", 0.2), ("security", 0.1)]); }
            let side = if d.sponsor == Some(me) || d.victim == Some(me) { 1 } else if d.target == me { if d.kind == "lift" { 1 } else { -1 } } else { continue };
            if d.assembly || d.pushes.iter().any(|p| p.by == me) { continue; }
            let polls = vote::poll(w, ctx, d, &council, true);
            if council::passes(d, &polls) == (side > 0) { continue; }
            let swing = polls.iter().filter(|b| b.country != me && b.vote as i32 * side <= 0 && b.score.abs() < 0.45 && vote::openness(w, b.country, me, d) > 0.3).min_by(|a, b| a.score.abs().total_cmp(&b.score.abs()));
            let Some(b) = swing else { continue };
            let rich = gdp_usd(w, me) > 3.0 * gdp_usd(w, b.country);
            let mut p = json!({"draft": d.id, "country": iso(b.country), "side": if side > 0 { "for" } else { "against" }, "means": if rich { "aid" } else { "promise" }});
            if rich { p["share"] = json!((0.004 * gdp_usd(w, b.country) / gdp_usd(w, me)).clamp(0.0001, 0.0006)); }
            add(&mut out, "lobby", p, "un_lobby", Some(b.country), &[("prestige", 0.35), ("security", 0.35), ("survival", 0.1)]);
        }
        if (now.month() == 4 || now.month() == 5) && !o.permanent.contains(&me) && c.full() && !o.running.contains_key(&me) && o.isolated(me) < 0.3 { add(&mut out, "candidacy", json!({}), "candidacy", None, &[("prestige", 0.3), ("power", 0.1)]); }
        for m in o.mandates.iter().filter(|m| m.kind == "force" && m.target != me && !at_war(w, me, m.target)) {
            if !m.backers.contains(&me) || allied(w, me, m.target) || umbrella(w, m.target) { continue; }
            let near = neighbors(w);
            let ratio = strength(c) * reach(w, &near, me, m.target) / known_strength(w, ctx.data, me, m.target).max(1e-6);
            if ratio > 1.8 && w.diplomacy.score(me, m.target) < -20.0 { add(&mut out, "war", json!({"country": iso(m.target), "goal": "punish"}), "un_war", Some(m.target), &[("prestige", 0.5), ("security", 0.5 * w.diplomacy.threat(me, m.target) + 0.1 * ratio.min(4.0)), ("ideology", 0.3), ("growth", -0.35), ("survival", -0.2)]); }
        }
    }
    let n = fund::need(c);
    if n > 0.35 && o.member("fund", me) && fund::current(w, me).is_none() && fund::backing(w, ctx, me, 0.05) > 0.4 { add(&mut out, "fund_program", json!({"share": (0.03 + 0.05 * n).min(0.08)}), "fund_program", None, &[("stability", 0.5 + 0.4 * n), ("survival", 0.2 + 0.3 * n), ("growth", 0.2)]); }
    if let Some(p) = fund::current(w, me).map(|i| &o.programmes[i]).filter(|p| p.phase != LoanPhase::Asked) {
        for x in p.conditions.iter().filter(|x| !fund::met(w, ctx, me, x)) { let soon = 1.0 - (x.due.months_since(now) as f64 / 18.0).clamp(0.0, 1.0); add(&mut out, "fund_comply", json!({"condition": x.key}), &format!("fund_{}", x.key), None, &[("stability", 0.4 + 0.4 * soon), ("growth", 0.3), ("survival", -0.1)]); }
    }
    let poor = gdp_usd(w, me) * 1000.0 / c.population().max(1.0);
    if o.member("fund", me) && poor < 9000.0 && n < 0.15 && c.econ.m.debt < 0.6 * c.econ.m.gdp && !o.loans.iter().any(|l| l.country == me) { let k = fund::SECTORS[(me.i() + now.year() as usize) % 3]; add(&mut out, "bank_loan", json!({"sector": k, "share": 0.015}), "bank_loan", None, &[("growth", 0.22), ("survival", 0.08)]); }
    let s = o.safeguards[me.i()];
    if o.member("atom", me) && !o.permanent.contains(&me) {
        let secret = c.military.nuke_program;
        let iso_now = o.isolated(me);
        if s.access != Entry::Full && (secret < 0.05 && s.doubt > 0.1 && iso_now > 0.25 || iso_now > 0.75) { add(&mut out, "inspectors", json!({"access": "full"}), "inspectors_in", None, &[("growth", 0.4 * iso_now), ("survival", 0.35 * iso_now), ("security", -0.3 * secret)]); }
        else if s.access == Entry::Full && secret > 0.12 { add(&mut out, "inspectors", json!({"access": "limited"}), "inspectors_out", None, &[("security", 0.35), ("power", 0.3)]); }
    }
    for d in o.dossiers.iter().filter(|d| d.stage < Trial::Indicted && d.country != me && d.limit > 0.3) {
        let hostile = -w.diplomacy.score(me, d.country) / 100.0;
        if (d.victim == Some(me) || hostile > 0.5) && intel(w, me, d.country) > 0.35 { add(&mut out, "evidence", json!({"country": iso(d.country)}), "evidence", Some(d.country), &[("ideology", 0.25 * hostile.max(0.2)), ("security", 0.2)]); break; }
    }
    for d in o.dossiers.iter().filter(|d| d.country == me && d.stage == Trial::Indicted) {
        for x in d.suspects.iter().filter(|x| x.fate == Custody::Wanted) {
            if court::protected(w, me, x.person) { continue; }
            let warm = c.politics.regime.democratic();
            add(&mut out, "surrender_suspect", json!({"person": EntityRef::Person(x.person)}), "surrender", None, &[("growth", 0.4 * o.isolated(me)), ("ideology", if warm { 0.35 } else { -0.2 }), ("survival", 0.15 - 0.4 * person(w, Some(x.person)).map_or(0.0, |p| p.influence))]);
        }
        if o.member("court", me) && !c.politics.regime.democratic() { add(&mut out, "org", json!({"body": "court", "step": "leave"}), "court_leave", None, &[("survival", 0.35), ("prestige", 0.1)]); }
    }
    if o.member("trade", me) && c.full() {
        let k = &c.iso3;
        for x in w.countries.iter().filter(|x| x.id != me && x.measures.iter().any(|m| matches!(&m.op, LawOp::Tariff { country: Some(z), rate, .. } if z == k && *rate > 0.02))) {
            add(&mut out, "trade_case", json!({"country": x.iso3}), "trade_case", Some(x.id), &[("growth", 0.1 + 1.2 * trade_share(w, me, x.id).min(0.3)), ("prestige", 0.05)]);
        }
    }
    out
}
