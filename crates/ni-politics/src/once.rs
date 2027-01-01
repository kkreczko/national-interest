use crate::{government, reform, rollout, rules::rules};
use ni_core::{prelude::*, statute};

pub fn same(data: &GameData, a: &LawOp, b: &LawOp) -> bool {
    match (a, b) {
        (LawOp::SetPolicy { policy: x, .. }, LawOp::SetPolicy { policy: y, .. }) => x == y,
        (LawOp::Tariff { country: x, good: g, .. }, LawOp::Tariff { country: y, good: h, .. }) => x == y && g == h,
        (LawOp::Embargo { country: x, good: g, .. }, LawOp::Embargo { country: y, good: h, .. }) => x == y && g == h,
        _ => { let key = reform::subject_key(data, a); if key.is_empty() { a == b || rollout::alike(a, b) } else { key == reform::subject_key(data, b) } }
    }
}
fn follows(data: &GameData, ops: &[LawOp], policy: &str) -> bool {
    ops.iter().any(|o| match o {
        LawOp::Institution { institution, .. } => data.book.institution(institution).is_some_and(|d| statute::linked(d).iter().any(|k| k == policy)),
        LawOp::Ban { .. } | LawOp::Limit { .. } | LawOp::Levy { .. } | LawOp::Benefit { .. } | LawOp::Declaration { .. } => {
            let (kind, id) = match o { LawOp::Ban { subject, .. } => ("ban", subject), LawOp::Limit { matter, .. } => ("limit", matter), LawOp::Levy { base, .. } => ("levy", base), LawOp::Benefit { who, .. } => ("benefit", who), LawOp::Declaration { matter, .. } => ("declaration", matter), _ => return false };
            kind == "levy" && id == "wealth" && policy == "wealth_tax" || data.book.matter(kind, id).is_some_and(|m| m.links.keys().any(|k| k.trim_start_matches('~') == policy))
        }
        _ => false,
    })
}
pub fn subjects<'a>(data: &GameData, ops: &'a [LawOp]) -> Vec<&'a LawOp> { ops.iter().filter(|o| !matches!(o, LawOp::SetPolicy { policy, .. } if follows(data, ops, policy))).collect() }
pub fn decides(data: &GameData, law: &[LawOp], ops: &[LawOp]) -> bool {
    let (law, ops) = (subjects(data, law), subjects(data, ops));
    !ops.is_empty() && ops.iter().all(|o| law.iter().any(|l| same(data, l, o)))
}
pub fn pending(c: &Country, data: &GameData, ops: &[LawOp]) -> bool { c.politics.bills.iter().any(|b| b.stage == BillStage::Debate && decides(data, &b.ops, ops)) }

pub fn settle(w: &mut World, ctx: &Ctx, c: CountryId, law: &[LawOp], title: &str, cause: CauseId) {
    let over: Vec<(u32, String, EntityRef, bool)> = w.country(c).politics.bills.iter().filter(|b| b.stage == BillStage::Debate && decides(ctx.data, law, &b.ops)).map(|b| (b.id, b.title.clone(), b.proposer, b.government >= 1.0)).collect();
    let (rule, k) = (&rules(ctx.data).passage, government::weight(w.country(c)));
    for (id, name, by, own) in over {
        if let Some(b) = w.country_mut(c).politics.bills.iter_mut().find(|b| b.id == id) { b.stage = BillStage::Withdrawn; }
        w.emit(Event::new("politics.bill_settled", if own { rule.loud_lost[0] * k } else { rule.loud_other * k }).country(c).entity(by).args(args! {"country" => EntityRef::Country(c), "title" => name, "law" => title, "by" => by}).cause(cause));
    }
}
