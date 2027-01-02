use crate::{audience, drive, government, tenure};
use ni_core::{bargain::Bargain, prelude::*};
use EntityRef as E;

fn points(x: f64) -> f64 { (x * 100.0).round() }

pub fn seats(p: &Politics, i: u8) -> (u32, u32) {
    let own = p.parties.get(i as usize).map_or(0, |q| q.seats);
    (own, if p.governing(i) { p.coalition_seats() - own } else { p.coalition_seats() + own })
}

pub fn on(w: &World, ctx: &Ctx, c: CountryId, x: &Petition, k: Call) -> Call {
    let co = w.country(c);
    let p = &co.politics;
    match (x.kind.as_str(), x.by) {
        ("coalition", E::Party(_, i)) => {
            let need = government::majority(p);
            let (own, left) = seats(p, i);
            let k = if x.ops.is_empty() { k } else { k.see("law", json!({"tab": "policies"})) };
            if audience::walks(w, ctx, c, x) { return k.stake("call.stake.partner_leaves", args! {"n" => own, "left" => left, "need" => need}); }
            let old = p.parties[i as usize].relation;
            k.stake("call.stake.partner_sours", args! {"old" => points(old), "new" => points((old + audience::cooled("no")).max(-1.0)), "n" => own, "left" => left, "need" => need})
        }
        ("enter", E::Party(_, i)) => k.stake("call.stake.enter", args! {"with" => seats(p, i).1, "have" => p.coalition_seats(), "need" => government::majority(p)}),
        ("motion", _) => {
            let Some(m) = &p.tenure.motion else { return k };
            let t = tenure::tally(w, ctx.data, c, m.kind, (!m.next.is_empty()).then_some(m.next.as_slice()));
            let mut k = k;
            k.args.extend(args! {"votes" => t.against, "needed" => t.needed, "support" => t.support});
            for x in k.why.iter_mut().filter(|x| matches!(x.0.as_str(), "call.why.motion_lost" | "call.why.motion_safe")) { x.0 = if t.falls { "call.why.motion_lost" } else { "call.why.motion_safe" }.into(); }
            k.stake(if t.falls { "call.stake.motion_falls" } else { "call.stake.motion_holds" }, args! {"n" => t.against, "needed" => t.needed, "spare" => t.needed.abs_diff(t.against)})
        }
        ("money", _) => {
            let mut k = k;
            k.args.insert("amount".into(), json!(x.amount));
            let Some(r) = p.delivery.list.iter().find(|r| r.law.0 == x.number) else { return k };
            let left = drive::months_left(r, r.speed, r.ceiling);
            k.stake(if left > 120.0 { "call.stake.money_never" } else { "call.stake.money" }, args! {"n" => left.round(), "done" => points(r.done)}).see("cabinet", json!({"tab": "delivery"}))
        }
        ("resign", _) => {
            let post = x.who.and_then(|h| p.offices.iter().find(|o| o.1 == h).map(|o| (h, o.0)));
            let Some((h, o)) = post else { return k };
            k.stake("call.stake.resign", args! {"n" => points(audience::persuade(w, c, x)), "able" => points(w.first_impression(Viewer { country: Some(c), omniscient: false }, h, o))}).see("cabinet", json!({"tab": "government"}))
        }
        ("congress", E::Party(_, l)) => {
            let rift = p.parties[l as usize].rift;
            let k = if rift > 0.005 { k.now("call.why.rift", args! {"n" => points(rift)}) } else { k };
            k.stake("call.stake.congress", args! {"n" => points(audience::odds(w, c, x, true))}).see("law", json!({"tab": "parties"}))
        }
        ("strike", _) => {
            let (now, b) = (co.society.strikes, Bargain::of(ctx.data));
            let next = audience::spread(now, "no");
            let loss = |s: f64| (b.lost(s) * co.econ.m.gdp).max(0.0);
            k.stake("call.stake.strike", args! {"old" => points(now), "new" => points(next), "loss" => loss(now), "more" => loss(next)}).see("society", json!({"tab": "groups"}))
        }
        ("guard", _) => {
            let Some(E::Country(r)) = x.about else { return k };
            k.stake("call.stake.guard", args! {"rival" => E::Country(r), "n" => points(w.diplomacy.threat(c, r))}).see("foreign", json!({"tab": "relations"}))
        }
        ("front", _) => {
            let Some(s) = w.warfare.sector(x.number) else { return k };
            let side = usize::from(!w.wars[s.war as usize].attackers.contains(&c));
            let round = |m: f64| (m / 500.0).round() * 500.0;
            k.stake("call.stake.front", args! {"ours" => round(s.men[side]), "theirs" => round(s.men[1 - side])})
        }
        ("press", _) => {
            if audience::story_in(co, x).is_none() { return k; }
            let weight = x.about.and_then(|e| if let E::Person(y) = e { w.person(y).secrets.get(x.number as usize).map(|s| s.severity) } else { None }).unwrap_or(0.0);
            k.stake("call.stake.press", args! {"n" => points(weight)}).see("people", json!({"tab": "media"}))
        }
        _ => k,
    }
}
