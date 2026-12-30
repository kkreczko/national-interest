use crate::{government, laws, parliament::{Forecast, Sponsor}, powers::{budgetary, house, president, rules::rules}};
use ni_core::prelude::*;

pub fn favour(data: &GameData, price: f64) -> f64 { price * rules(data).desk.favour }

pub enum Next { Enact { overridden: bool }, Hold, Reject { veto: bool } }

fn bill(w: &mut World, c: CountryId, id: u32) -> &mut Bill { w.country_mut(c).politics.bills.iter_mut().find(|b| b.id == id).expect("bill") }
fn haggles(w: &World, c: CountryId) -> bool { w.country(c).steered("justice") }

pub fn pass(w: &mut World, ctx: &Ctx, c: CountryId, id: u32, ops: &[LawOp], f: &Forecast, exposures: &[Exposure]) -> Next {
    let set = &rules(ctx.data).desk;
    let date = w.date;
    let k = government::weight(w.country(c));
    let b = bill(w, c, id).clone();
    let who = Sponsor::of(&b);
    let base = args! {"country" => EntityRef::Country(c), "title" => b.title.clone()};
    let size = laws::size(w.country(c), ctx.data, ops);
    if matches!(b.path.step, Step::Lower | Step::Upper) {
        if let Some(t) = house::tally(w, ctx.data, c, ops, f, &who, exposures) {
            bill(w, c, id).path.upper = Some((t.yes, t.seats.saturating_sub(t.yes), t.needed));
            bill(w, c, id).path.upper_votes = t.rebels.iter().map(|r| (r.person, r.yes, r.key.clone())).collect();
            if !t.passes() {
                if !b.path.waited {
                    let b = bill(w, c, id);
                    b.path.step = Step::Upper;
                    b.path.waited = true;
                    b.vote_on = date.plus(1);
                    if who.government > 0.5 { w.emit(Event::new("politics.upper_blocks", (set.loud_upper[0] + set.loud_upper[1] * size) * k).country(c).args(args! {"country" => EntityRef::Country(c), "title" => b_title(&base), "yes" => t.yes, "needed" => t.needed})); }
                    return Next::Hold;
                }
                let h = w.country(c).politics.powers.house.clone().unwrap_or_default();
                let total = w.country(c).politics.seats_total.max(1) as f64;
                if t.final_word || (f.yes as f64) < (total * h.overturn).floor() + 1.0 { return Next::Reject { veto: false }; }
                let b = bill(w, c, id);
                b.path.overturned = true;
                b.path.waited = false;
                b.path.step = if h.delay > 0 { Step::Delayed } else { Step::Signature };
                if h.delay > 0 { b.vote_on = date.plus(if budgetary(ctx.data, ops) { h.delay.min(1) } else { h.delay }); return Next::Hold; }
            }
        }
        let b = bill(w, c, id);
        b.path.step = Step::Signature;
        b.path.waited = false;
    }
    if b.path.step == Step::Delayed { let b = bill(w, c, id); b.path.step = Step::Signature; b.path.waited = false; }
    let b = bill(w, c, id).clone();
    let Some(s) = president::signature(w, ctx.data, c, ops, &who, &b.support, exposures, f) else { return Next::Enact { overridden: false } };
    for x in w.minds.pens.iter_mut().filter(|x| x.country == c && x.bill == id && x.ops == ops) { x.used = true; }
    if s.signs { let b = bill(w, c, id); b.path.signed = Some(true); w.country_mut(c).politics.powers.signed += 1; return Next::Enact { overridden: false }; }
    let over = f.yes >= f.override_needed && !(who.government > 0.5 && haggles(w, c) && president::yields(w, ctx.data, c, &s, f));
    if !b.path.waited {
        let cost = favour(ctx.data, president::price(ctx.data, &s));
        if !over && who.government > 0.5 && haggles(w, c) && w.country(c).politics.capital > cost + set.reserve && cost < set.dearest {
            w.country_mut(c).politics.capital -= cost;
            let b = bill(w, c, id);
            b.support.push((PRESIDENT, president::price(ctx.data, &s) + set.bought));
            b.path.signed = Some(true);
            return Next::Enact { overridden: false };
        }
        let b = bill(w, c, id);
        b.path.waited = true;
        b.vote_on = date.plus(1);
        if who.government > 0.5 { let why = s.reasons.iter().find(|r| r.value < 0.0).map_or("why.president.ideology".to_string(), |r| r.key.clone()); w.emit(Event::new("politics.veto_threat", (set.loud_threat[0] + set.loud_threat[1] * size) * k).country(c).args(args! {"country" => EntityRef::Country(c), "title" => b_title(&base), "why" => format!("#{why}")})); }
        return Next::Hold;
    }
    bill(w, c, id).path.signed = Some(false);
    president::vetoed(w, ctx.data, c, exposures);
    if over { Next::Enact { overridden: true } } else { Next::Reject { veto: true } }
}
fn b_title(a: &Args) -> String { a.get("title").and_then(|v| v.as_str()).unwrap_or_default().to_string() }
pub fn first(w: &World, data: &GameData, c: CountryId, ops: &[LawOp], who: &Sponsor, f: &Forecast, exposures: &[Exposure], deals: &[(u8, f64)]) -> (Option<house::Tally>, Option<president::Signature>) {
    if !w.country(c).full() { return (None, None); }
    (house::tally(w, data, c, ops, f, who, exposures), president::signature(w, data, c, ops, who, deals, exposures, f))
}
