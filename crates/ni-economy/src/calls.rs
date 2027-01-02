use crate::{act, stat::Stat, state};
use ni_core::{calls::{choices, seen}, prelude::*};
use EntityRef as E;

fn pct(x: f64) -> f64 { (x * 100.0).round() }
fn tenth(x: f64) -> f64 { (x * 10.0).round() / 10.0 }
fn num(o: &Candidate, k: &str) -> f64 { o.params[k].as_f64().unwrap_or(0.0) }
fn sized(o: &Candidate, k: &str, part: f64) -> Candidate {
    let mut o = o.clone();
    o.params[k] = json!(num(&o, k) * part);
    for v in o.value.values_mut() { *v *= part; }
    o
}

fn bank(st: &Stat, w: &World, ctx: &Ctx, me: CountryId, o: &Candidate, freeze: Option<&Candidate>) -> Option<Call> {
    let c = w.country(me);
    let x = &c.econ.x;
    let hole = act::bank_hole(st, c);
    let panic = pct(x.panic);
    let mut k = Call::situation("bank".into(), "business", "call.bank", args! {"sum" => hole.round()}, w.date, None)
        .now("call.why.bank", args! {"n" => pct(c.econ.bank_equity / act::bank_need(st, c)), "sum" => hole.round()}).because("call.why.panic", args! {"n" => panic})
        .stake("call.stake.bank", args! {"n" => (state::WEAK - x.weak_bank).max(1)}).stake("call.stake.credit", args! {"n" => pct(x.credit)});
    for (id, part) in [("full", 1.0), ("part", choices(ctx.data).less)] {
        let o = sized(o, "amount", part);
        let Some(p) = seen(w, ctx, me, &o) else { continue };
        k = k.reply(Answer::of(id, &format!("reply.bank.{id}"), &o).says("call.says.bank", args! {"old" => hole.round(), "new" => (hole - p.cost.money).max(0.0).round(), "panic" => panic, "calm" => pct(x.panic * act::soothed(p.cost.money / hole.max(1e-9)))}));
    }
    if let Some(o) = freeze { k = k.reply(Answer::of("freeze", "reply.bank.freeze", o).says("call.says.freeze", args! {"n" => num(o, "months"), "panic" => panic, "calm" => pct(x.panic * crate::bank::FROZEN)})); }
    Some(k.reply(Answer::quiet("none", "reply.bank.none").says("call.says.bank_none", args! {"n" => (state::WEAK - x.weak_bank).max(1), "sum" => hole.round()})))
}

fn firm(w: &World, ctx: &Ctx, me: CountryId, o: &Candidate) -> Option<Call> {
    let Ok(E::Firm(id)) = o.params["firm"].as_str()?.parse::<E>() else { return None };
    let (c, f) = (w.country(me), w.firm(id));
    let (loss, cash) = ((-f.profit_y / 12.0).max(1e-9), c.econ.ledger.balance(f.acc).max(0.0));
    let (jobs, left) = ((f.workers * 1000.0).round(), tenth(cash / loss));
    let mut k = Call::situation(format!("firm:{}", id.0), "business", "call.firm", args! {"firm" => E::Firm(id), "n" => jobs}, w.date, None).from(E::Firm(id), None)
        .now("call.why.firm", args! {"sum" => (loss * 12.0).round(), "n" => left}).stake("call.stake.firm", args! {"n" => jobs, "share" => tenth(f.workers / c.econ.x.labor_force.max(1e-9) * 100.0)});
    for (id, shares) in [("shares", true), ("gift", false)] {
        let mut o = o.clone();
        if o.params["shares"] != json!(shares) { o.value.clear(); }
        o.params["shares"] = json!(shares);
        let Some(p) = seen(w, ctx, me, &o) else { continue };
        let mut a = Answer::of(id, &format!("reply.firm.{id}"), &o).says("call.says.firm", args! {"old" => left, "new" => tenth((cash + p.cost.money) / loss)});
        if let Some(s) = p.effects.get("state_share") { a = a.says("call.says.firm_share", args! {"n" => pct(*s)}); }
        k = k.reply(a);
    }
    Some(k.reply(Answer::quiet("none", "reply.firm.none").says("call.says.firm_none", args! {"n" => left, "jobs" => jobs})))
}

fn shortage(w: &World, ctx: &Ctx, me: CountryId, o: &Candidate) -> Option<Call> {
    let (d, c) = (ctx.data, w.country(me));
    let name = o.params["good"].as_str()?.to_string();
    let g = d.find_good(&name)?.i();
    let x = &c.econ.x;
    let lack = (1.0 - x.fill[g]).max(1e-6);
    let have = c.econ.reserves[g] / x.dem[g].max(1e-9);
    let good = args! {"good" => format!("#good.{name}")};
    let mut k = Call::situation(format!("shortage:{name}"), "supply", "call.shortage", good.clone(), w.date, None)
        .now("call.why.shortage", args! {"n" => pct(lack)}).because("call.why.stock", args! {"n" => tenth(have)}).stake("call.stake.shortage", args! {"n" => tenth(have / lack)});
    k = k.see("economy", json!({"tab": "goods", "good": name}));
    for (id, part) in [("all", 1.0), ("part", choices(d).less)] {
        let o = sized(o, "weeks", part);
        let Some(p) = seen(w, ctx, me, &o) else { continue };
        k = k.reply(Answer::of(id, &format!("reply.shortage.{id}"), &o).says("call.says.shortage", args! {"n" => tenth(-num(&o, "weeks") / lack), "old" => tenth(have), "new" => tenth(p.effects["weeks_after"])}));
    }
    let ban = LawOp::ExportBan { good: name.clone(), on: true };
    let on = c.measures.iter().any(|m| matches!(&m.op, LawOp::ExportBan { good, on: true } if *good == name));
    let sold = c.econ.exports.get(g).copied().unwrap_or(0.0) / x.dem[g].max(1e-9);
    if !on && sold > 0.0 && c.full() && !ni_core::treaty::barred(w, d, me, &[ban.clone()]) {
        k = k.reply(Answer::new("ban", "reply.shortage.ban", "politics.bill", json!({"title": w.render(d, &w.settings.lang, "call.law.export_ban", &good), "text": "", "ops": [ban]})).says("call.says.shortage_ban", args! {"n" => pct(sold), "lack" => pct(lack)}));
    }
    Some(k.reply(Answer::quiet("none", "reply.shortage.none").says("call.says.shortage_none", args! {"n" => pct(lack)})))
}

fn currency(w: &World, ctx: &Ctx, me: CountryId, all: &[Candidate]) -> Option<Call> {
    let cur = &w.country(me).econ.x.cur;
    let of = |k: &str| all.iter().find(|o| o.key == format!("option.{k}"));
    let list = [("buy", of("intervene_buy")), ("swap", of("swap_line")), ("float", of("let_go"))];
    if list.iter().all(|x| x.1.is_none()) { return None; }
    let past = cur.history.len().checked_sub(7).map(|i| cur.history[i][0]).unwrap_or(w.country(me).econ.m.fx);
    let mut k = Call::situation("currency".into(), "business", "call.currency", Args::new(), w.date, None)
        .now("call.why.currency", args! {"n" => tenth((w.country(me).econ.m.fx / past.max(1e-12) - 1.0) * 100.0)}).because("call.why.cover", args! {"n" => pct(cur.cover)}).stake("call.stake.currency", args! {"n" => pct(cur.threat)});
    for (id, o) in list {
        let Some(o) = o else { continue };
        let Some(p) = seen(w, ctx, me, o) else { continue };
        let a = Answer::of(id, &format!("reply.currency.{id}"), o);
        k = k.reply(match p.effects.get("reserves_after") { Some(x) => a.says("call.says.currency", args! {"n" => pct(x / crate::money::usable(w.country(me)).max(1e-9))}), None => a.says("call.says.float", Args::new()) });
    }
    Some(k.reply(Answer::quiet("none", "reply.currency.none").says("call.says.currency_none", args! {"n" => pct(cur.threat)})))
}

pub fn calls(st: &Stat, w: &World, ctx: &Ctx, me: CountryId) -> Vec<Call> {
    if !w.country(me).played() { return vec![]; }
    let all = act::candidates(st, w, ctx, me);
    let of = |k: &str| all.iter().filter(|o| o.key == format!("option.{k}")).collect::<Vec<_>>();
    let mut out = vec![];
    if let Some(o) = of("rescue_bank").first() { out.extend(bank(st, w, ctx, me, o, of("deposit_freeze").first().copied())); }
    out.extend(of("rescue_firm").into_iter().filter_map(|o| firm(w, ctx, me, o)));
    out.extend(of("reserve_release").into_iter().filter_map(|o| shortage(w, ctx, me, o)));
    out.extend(currency(w, ctx, me, &all));
    out
}
