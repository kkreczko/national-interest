use crate::{rules::{Rules, rules}, abroad, border, ends, facts::*, mind::asks, onset};
use ni_core::prelude::*;
use EntityRef as E;

pub fn defs() -> Vec<ActionDef> {
    let choice = |o: &[&str]| ParamKind::Choice { options: o.iter().map(|s| s.to_string()).collect() };
    let num = ParamKind::number;
    let which = || param("movement", ParamKind::index("index"));
    let act = |id: &str, domain: &str, secret: bool, p: Vec<ParamDef>| action(&format!("conflict.{id}"), domain, secret, p);
    vec![
        act("strategy", "security", false, vec![param("approach", choice(&["contain", "force", "hearts"])), optional("hearts", num("level")), optional("effort", num("level"))]),
        act("militia", "security", false, vec![param("level", num("level"))]),
        act("amnesty", "security", false, vec![param("months", num("months"))]),
        act("offer", "security", false, vec![which(), param("terms", choice(&ends::TERMS))]),
        act("hire", "security", false, vec![param("men", num("people"))]),
        act("dismiss", "security", false, vec![which()]),
        act("back", "people", true, vec![which(), optional("money", num("musd")), optional("arms", num("musd")), optional("training", ParamKind::Bool), optional("haven", ParamKind::Bool)]),
        act("cut", "people", true, vec![which()]),
        act("troops", "defense", false, vec![which(), param("men", num("people"))]),
        act("expose", "foreign", false, vec![which(), param("country", ParamKind::Country)]),
        act("clash", "defense", false, vec![param("country", ParamKind::Country), param("scale", choice(&["probe", "strike"]))]),
        act("calm", "foreign", false, vec![param("country", ParamKind::Country)]),
    ]
}
fn index(w: &World, cmd: &Command) -> Result<usize, String> {
    let id = cmd.num("movement")? as u32;
    w.conflict.movements.iter().position(|m| m.id == id && m.alive()).ok_or("there is no such movement any more".into())
}
fn quarrel(w: &World, a: CountryId, b: CountryId) -> Option<usize> {
    let n = |q: &Quarrel| q.by == a && q.holder == b || q.by == b && q.holder == a;
    (0..w.conflict.disputes.len()).filter(|i| n(&w.conflict.disputes[*i])).max_by(|x, y| w.conflict.disputes[*x].weight.total_cmp(&w.conflict.disputes[*y].weight).then(y.cmp(x)))
}
pub fn knows(rule: &Rules, w: &World, me: CountryId, m: &Movement) -> bool { m.opened.is_some() || m.home == me || w.country(me).services.intel.get(m.home.i()).copied().unwrap_or(0.0) > rule.act.knows }

pub fn stance(rule: &Rules, params: &Value, old: Counter) -> Counter {
    let a = params["approach"].as_str().and_then(Strategy::parse).unwrap_or_default();
    Counter { approach: a, hearts: params["hearts"].as_f64().unwrap_or(if a == Strategy::Hearts { rule.act.hearts } else { 0.0 }).clamp(0.0, 1.0), effort: params["effort"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0), ..old }
}
pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let rule = rules(ctx.data);
    let me = cmd.actor;
    let c = w.country(me);
    let gdp = c.econ.m.gdp;
    let mut p = Preview::default();
    match cmd.action.as_str() {
        "conflict.strategy" => {
            let a = Strategy::parse(cmd.str("approach")?).ok_or("unknown approach")?;
            p.cost.capital = rule.act.price_strategy;
            p.cost.money = cmd.opt_num("hearts", if a == Strategy::Hearts { rule.act.hearts } else { 0.0 }).clamp(0.0, 1.0) * rule.fight.hearts_cost * gdp / 12.0;
            if a == Strategy::Force { p.warnings.push("warn.conflict.abuse".into()); }
            if a == Strategy::Hearts { p.warnings.push("warn.conflict.slow".into()); }
        }
        "conflict.militia" => { let x = cmd.num("level")?.clamp(0.0, 1.0); p.cost.capital = rule.act.price_militia; p.warnings.push(if x > 0.0 { "warn.conflict.militia" } else { "warn.conflict.unpaid" }.into()); }
        "conflict.amnesty" => { if !w.conflict.of(me).any(|m| m.band.rebel()) { return Err("nobody is fighting this government".into()); } p.cost.capital = rule.act.price_amnesty; p.warnings.push("warn.conflict.victims".into()); }
        "conflict.offer" => {
            let m = &w.conflict.movements[index(w, cmd)?];
            let t = cmd.str("terms")?;
            if !ends::TERMS.contains(&t) { return Err("unknown terms".into()); }
            if m.against() != me || matches!(m.band, Band::Militia | Band::Mercenary) && m.foe.is_none() { return Err("this movement is not fighting us".into()); }
            if t == "independence" && m.band != Band::Separatist { return Err("this movement does not want its own state".into()); }
            if m.accord.is_some() || m.phase == Course::State || m.phase == Course::Frozen && t == "ceasefire" { return Err("the fighting has already stopped".into()); }
            let parts = ends::weigh(rule, w, m, t);
            let sum: f64 = parts.iter().map(|x| x.1).sum();
            for (k, v) in parts { p.effects.insert(k.into(), v); }
            p.success = Some(1.0 / (1.0 + (-rule.ends.accept * sum).exp()));
            p.cost.capital = match t { "ceasefire" => rule.act.price_offer[0], "independence" => rule.act.price_offer[1], _ => rule.act.price_offer[2] };
            if t == "independence" { p.warnings.push("warn.conflict.partition".into()); }
        }
        "conflict.hire" => { let men = rule.forms.held("hire", "men", cmd.num("men")?); p.cost.capital = rule.act.price_hire; p.cost.money = men * rule.fight.hired_pay * gdp / (c.population() * 1000.0).max(1.0) / 12.0; if c.politics.regime.democratic() { p.warnings.push("warn.conflict.hired".into()); } }
        "conflict.dismiss" => { let m = &w.conflict.movements[index(w, cmd)?]; if m.home != me || !matches!(m.band, Band::Mercenary | Band::Militia) || m.foe.is_some() { return Err("this force does not serve us".into()); } p.cost.capital = rule.act.price_dismiss; }
        "conflict.back" => {
            let m = &w.conflict.movements[index(w, cmd)?];
            if m.home == me || m.against() == me { return Err("this movement is fighting us".into()); }
            if m.band == Band::Cartel { return Err("no state can openly work with a cartel".into()); }
            if !knows(rule, w, me, m) { return Err("our services know nothing about this movement".into()); }
            let (a, b) = (cmd.opt_num("money", 0.0).max(0.0), cmd.opt_num("arms", 0.0).max(0.0));
            if a + b <= 0.0 && !cmd.flag("training") && !cmd.flag("haven") { return Err("choose at least one kind of help".into()); }
            if cmd.flag("haven") && !crate::facts::neighbours(w)[me.i()].contains(&m.home) { return Err("only a neighbour can offer a safe haven".into()); }
            let usd = c.econ.m.fx;
            p.cost = Cost { capital: rule.act.price_back, money: (a + b) * usd / 12.0, covert: rule.act.price_covert };
            p.losers.push((cref(m.against()), -(rule.act.shown_back[0] + rule.act.shown_back[1] * (1.0 + a + b).log10()).min(rule.act.shown_back[2]), "why.conflict.backing".into()));
            p.warnings.push("warn.conflict.exposure".into());
        }
        "conflict.cut" => { let m = &w.conflict.movements[index(w, cmd)?]; if !m.backing.iter().any(|b| b.country == me) { return Err("we do not support this movement or its enemy".into()); } p.cost.capital = rule.act.price_cut; }
        "conflict.troops" => {
            let m = &w.conflict.movements[index(w, cmd)?];
            let men = cmd.num("men")?.max(0.0);
            let host = m.against();
            if host == me { return Err("this is our own war; set the strategy instead".into()); }
            let have = m.backing.iter().any(|b| b.country == me && b.state && b.troops > 0.0);
            if men < 1.0 && !have { return Err("we have no troops there".into()); }
            if men >= 1.0 && w.diplomacy.score(host, me) < rule.act.troops_score { return Err("that government does not want our troops".into()); }
            if men >= 1.0 && !have && !asks(rule, m) { return Err("that government holds its own and asks for no troops".into()); }
            if men > rule.act.troops_most * c.military.personnel { return Err("we cannot spare that many troops".into()); }
            p.cost = Cost { capital: if have { rule.act.price_troops[0] } else if c.politics.regime.democratic() { rule.act.price_troops[1] } else { rule.act.price_troops[2] }, money: men * (rule.abroad.field_kit * c.econ.m.fx + rule.abroad.field_pay * gdp / (c.population() * 1000.0).max(1.0)) / 12.0, covert: 0.0 };
            if men >= 1.0 { p.warnings.push("warn.conflict.quagmire".into()); }
        }
        "conflict.expose" => {
            let m = &w.conflict.movements[index(w, cmd)?];
            let x = country(w, cmd)?;
            if m.against() != me { return Err("this movement is not fighting us".into()); }
            if !m.backing.iter().any(|b| b.country == x && !b.state && b.known.contains(&me) && !b.public) { return Err("we have no fresh proof against this country".into()); }
            p.cost.capital = rule.act.price_expose;
            p.losers.push((cref(x), rule.act.shown_expose, "why.conflict.backing".into()));
        }
        "conflict.clash" => {
            let x = country(w, cmd)?;
            let i = quarrel(w, me, x).ok_or("we have no dispute with this country")?;
            if !matches!(cmd.str("scale")?, "probe" | "strike") { return Err("unknown scale".into()); }
            if border::fighting(w, me, x) { return Err("we are already at war".into()); }
            p.cost.capital = if cmd.str("scale")? == "strike" { rule.act.price_clash[0] } else { rule.act.price_clash[1] };
            p.effects.insert("tension".into(), w.conflict.disputes[i].heat);
            p.warnings.push("warn.conflict.escalation".into());
        }
        "conflict.calm" => {
            let x = country(w, cmd)?;
            let i = quarrel(w, me, x).ok_or("we have no dispute with this country")?;
            p.success = Some((rule.act.calm[0] + w.diplomacy.score(me, x) / rule.act.calm[1] - rule.act.calm[2] * ni_nations::aggression(w, x) + rule.act.calm[3] * f64::from(w.conflict.disputes[i].dead > rule.act.calm_dead)).clamp(rule.act.calm_range[0], rule.act.calm_range[1]));
            p.cost.capital = rule.act.price_calm;
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(p)
}
fn country(w: &World, cmd: &Command) -> Result<CountryId, String> {
    let s = cmd.str("country")?;
    let c = w.countries.iter().find(|c| c.iso3 == s).map(|c| c.id).or_else(|| match s.parse() { Ok(E::Country(c)) if c.i() < w.countries.len() => Some(c), _ => None }).ok_or(format!("unknown country {s}"))?;
    if c == cmd.actor || !w.country(c).alive() { return Err("choose another country".into()); }
    Ok(c)
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let rule = rules(ctx.data);
    let me = cmd.actor;
    let p = preview(w, ctx, cmd)?;
    let today = w.date;
    let mine = cmd.source != Source::Algorithm;
    let secret = matches!(cmd.action.as_str(), "conflict.back" | "conflict.cut");
    let mut rng = ctx.rng("conflict.act", (me.0 as u64) << 8 | w.causes.len() as u64 % 251);
    let key = cmd.action.trim_start_matches("conflict.");
    let cause = w.cause(Some(me), &format!("cause.conflict.act.{key}"), args! {"country" => cref(me)}, secret);
    let mut out = Outcome::ok(&format!("result.conflict.{key}"), cause);
    match key {
        "strategy" => {
            let a = Strategy::parse(cmd.str("approach")?).unwrap_or_default();
            let old = w.conflict.stances.get(&me).copied().unwrap_or_default();
            let s = Counter { since: today, chosen: mine, ..stance(rule, &cmd.params, old) };
            w.conflict.stances.insert(me, s);
            if a != old.approach && w.conflict.of(me).any(|m| m.phase.armed() && m.opened.is_some()) { w.emit(Event::new("conflict.strategy", rule.act.loud_strategy).country(me).cause(cause).args(args! {"country" => cref(me), "approach" => format!("#choice.approach.{}", a.id())})); }
        }
        "militia" => {
            let x = cmd.num("level")?.clamp(0.0, 1.0);
            let s = w.conflict.stances.entry(me).or_default();
            s.militias = x;
            s.chosen |= mine;
            if x > 0.0 && !w.conflict.movements.iter().any(|m| m.alive() && m.home == me && m.band == Band::Militia && m.foe.is_none()) {
                let r = w.conflict.of(me).filter(|m| m.home == me).max_by(|a, b| a.toll().total_cmp(&b.toll()).then(b.id.cmp(&a.id))).map_or(w.country(me).capital, |m| m.bases[0].region);
                let id = onset::found(w, ctx, Band::Militia, me, vec![r], rule.act.militia_men, rule.start.arms, cause, &mut rng);
                let name = w.conflict.get(id).unwrap().name.clone();
                w.emit(Event::new("conflict.militia_formed", rule.act.loud_militia).country(me).entity(E::Region(r)).cause(cause).args(args! {"name" => name, "country" => cref(me), "region" => E::Region(r)}));
            }
        }
        "amnesty" => { let m = rule.forms.held("amnesty", "months", cmd.num("months")?) as i32; w.conflict.stances.entry(me).or_default().amnesty = Some(today.plus(m)); w.emit(Event::new("conflict.amnesty", rule.act.loud_amnesty).country(me).cause(cause).args(args! {"country" => cref(me), "months" => m})); }
        "offer" => {
            let i = index(w, cmd)?;
            let t = cmd.str("terms")?.to_string();
            let sure = p.success.unwrap_or(0.5);
            let yes = rng.f() < sure;
            let name = w.conflict.movements[i].name.clone();
            if yes { ends::agree(rule, w, i, &t, cause); } else { w.emit(Event::new("conflict.refused", rule.act.loud_refused).country(me).cause(cause).args(args! {"country" => cref(me), "name" => name.clone(), "terms" => format!("#conflict.terms.{t}")})); }
            out.key = if yes { "result.conflict.offer" } else { "result.conflict.offer_refused" }.into();
            out.args = args! {"name" => name, "terms" => format!("#conflict.terms.{t}")};
        }
        "hire" => {
            let men = rule.forms.held("hire", "men", cmd.num("men")?);
            let home = w.country(me).capital;
            let id = onset::found(w, ctx, Band::Mercenary, me, vec![home], men, rule.act.hire_arms, cause, &mut rng);
            let (acc, name) = { let m = w.conflict.get(id).unwrap(); (m.acc, m.name.clone()) };
            let c = w.country_mut(me);
            let gov = c.econ.gov;
            let v = c.econ.ledger.pay(gov, acc, p.cost.money, Flow::MilitarySpend);
            c.econ.x.enter("conflict", -v, Flow::MilitarySpend);
            out.args = args! {"name" => name.clone()};
            w.emit(Event::new("conflict.hired", rule.act.loud_hired).country(me).cause(cause).args(args! {"country" => cref(me), "name" => name, "men" => men.round()}));
        }
        "dismiss" => { let i = index(w, cmd)?; if w.conflict.movements[i].band == Band::Militia { w.conflict.stances.entry(me).or_default().militias = 0.0; } else { ends::close(w, i, End::Disbanded); } }
        "back" => {
            let i = index(w, cmd)?;
            let (money, arms, training, haven) = (cmd.opt_num("money", 0.0).max(0.0), cmd.opt_num("arms", 0.0).max(0.0), cmd.flag("training"), cmd.flag("haven"));
            let list = &mut w.conflict.movements[i].backing;
            let b = match list.iter().position(|b| b.country == me) { Some(k) => &mut list[k], None => { list.push(Backing { country: me, since: today, cause, ..Default::default() }); list.last_mut().unwrap() } };
            (b.state, b.troops, b.money, b.arms, b.training, b.haven, b.chosen) = (false, 0.0, money, arms, training, haven, mine);
            out.args = args! {"name" => w.conflict.movements[i].name.clone()};
        }
        "cut" => { let i = index(w, cmd)?; w.conflict.movements[i].backing.retain(|b| b.country != me); out.args = args! {"name" => w.conflict.movements[i].name.clone()}; }
        "troops" => {
            let i = index(w, cmd)?;
            let men = cmd.num("men")?.max(0.0).round();
            let (host, name, region) = { let m = &w.conflict.movements[i]; (m.against(), m.name.clone(), m.bases[0].region) };
            let list = &mut w.conflict.movements[i].backing;
            let had = list.iter().find(|b| b.country == me && b.state).map_or(0.0, |b| b.troops);
            if men < 1.0 { list.retain(|b| b.country != me); } else {
                let b = match list.iter().position(|b| b.country == me) { Some(k) => &mut list[k], None => { list.push(Backing { country: me, since: today, cause, ..Default::default() }); list.last_mut().unwrap() } };
                *b = Backing { country: me, state: true, troops: men, since: b.since, public: true, dead: b.dead, cause, chosen: mine, ..Default::default() };
            }
            ni_nations::shift(w, me, host, if men > had { rule.act.troops_shift[0] } else { rule.act.troops_shift[1] }, rule.act.troops_shift[2]);
            let key = if men < 1.0 { "conflict.withdrawn" } else if had < 1.0 { "conflict.intervention" } else { "conflict.reinforced" };
            if (men - had).abs() > rule.act.troops_news * had.max(1.0) { w.emit(Event::new(key, if had < 1.0 { rule.act.loud_troops[0] } else { rule.act.loud_troops[1] }).country(me).country(host).entity(E::Region(region)).cause(cause).args(args! {"from" => cref(me), "to" => cref(host), "name" => name, "men" => men})); }
        }
        "expose" => { let i = index(w, cmd)?; let x = country(w, cmd)?; abroad::reveal(rule, w, i, x, true); for o in w.country_ids().collect::<Vec<_>>() { if o != me && o != x { let v = rule.act.expose_shift[0] - rule.act.expose_shift[1] * (w.diplomacy.score(me, o) / 100.0).max(0.0); ni_nations::shift(w, o, x, v, rule.act.expose_shift[2]); } } out.args = args! {"country" => cref(x)}; }
        "clash" => {
            let x = country(w, cmd)?;
            let i = quarrel(w, me, x).unwrap();
            let scale = if cmd.str("scale")? == "strike" { rule.act.strike } else { 1.0 };
            let dead = border::incident(rule, w, home_rules(ctx.data), i, scale, Some(cause), &mut rng);
            w.conflict.disputes[i].strain = rule.act.clash_strain;
            out.args = args! {"country" => cref(x), "dead" => dead.round()};
        }
        "calm" => {
            let x = country(w, cmd)?;
            let i = quarrel(w, me, x).unwrap();
            let yes = rng.f() < p.success.unwrap_or(0.5);
            if yes { let q = &mut w.conflict.disputes[i]; q.strain = 0.0; q.heat *= rule.act.calm_left[0]; q.crisis = None; if q.kind != "backing" { q.weight *= rule.act.calm_left[1]; } ni_nations::shift(w, me, x, rule.act.calm_shift[0], rule.act.calm_shift[1]); w.emit(Event::new("conflict.calmed", rule.act.loud_calm).country(me).country(x).cause(cause).args(args! {"from" => cref(me), "to" => cref(x)})); }
            out.key = if yes { "result.conflict.calm" } else { "result.conflict.calm_refused" }.into();
            out.args = args! {"country" => cref(x)};
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(out)
}
