use ni_core::prelude::*;
use ni_politics::{PoliticsSystem, draft_from_text};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine { Engine::new(data(), vec![Box::new(PoliticsSystem)], Box::new(Idle), seed, "pl") }

#[test]
fn plain_sentences_become_amnesties() {
    let e = engine(1);
    let c = data().find_country("POL").unwrap();
    let said: [(&str, &[(&str, f64, i32)]); 24] = [
        ("Amnesty for all prisoners", &[("all", 1.0, 0)]),
        ("Release all prisoners in a general amnesty.", &[("all", 1.0, 0)]),
        ("Free everyone from prison", &[("all", 1.0, 0)]),
        ("Uwolnić wszystkich więźniów", &[("all", 1.0, 0)]),
        ("Wypuścić wszystkich z więzień", &[("all", 1.0, 0)]),
        ("Ogłaszam amnestię", &[("all", 1.0, 0)]),
        ("Amnestia dla skazanych za narkotyki", &[("drugs", 1.0, 0)]),
        ("Release people convicted of drug offences", &[("drugs", 1.0, 0)]),
        ("Pardon everyone jailed for marijuana", &[("drugs", 1.0, 0)]),
        ("Release everyone serving under two years", &[("all", 1.0, 24)]),
        ("Wypuścić skazanych na mniej niż 6 miesięcy", &[("all", 1.0, 6)]),
        ("Amnestia dla więźniów z wyrokiem do 3 lat", &[("all", 1.0, 36)]),
        ("Uwolnić więźniów politycznych", &[("political", 1.0, 0)]),
        ("Free all political prisoners", &[("political", 1.0, 0)]),
        ("Release half of the prisoners", &[("all", 0.5, 0)]),
        ("Zwolnić 30% więźniów", &[("all", 0.3, 0)]),
        ("Amnestia dla złodziei", &[("property", 1.0, 0)]),
        ("Release prisoners awaiting trial", &[("remand", 1.0, 0)]),
        ("Release all non-violent offenders from prison", &[("property", 1.0, 0), ("drugs", 1.0, 0), ("other", 1.0, 0)]),
        ("Amnestia dla wszystkich oprócz morderców", &[("property", 1.0, 0), ("drugs", 1.0, 0), ("other", 1.0, 0), ("political", 1.0, 0)]),
        ("Tax amnesty for small firms", &[]),
        ("Amnestia podatkowa", &[]),
        ("Hazard zakazany pod karą więzienia", &[]),
        ("Prywatne więzienia", &[]),
    ];
    let mut wrong = vec![];
    for (text, want) in said {
        let (ops, lost) = draft_from_text(&e.world, &data(), c, text);
        let got: Vec<(String, f64, i32)> = ops.iter().filter_map(|o| if let LawOp::Amnesty { who, share, months } = o { Some((who.clone(), *share, *months)) } else { None }).collect();
        if got.len() != want.len() || got.iter().zip(want).any(|(a, b)| a.0 != b.0 || (a.1 - b.1).abs() > 1e-6 || a.2 != b.2) || !want.is_empty() && ops.len() != want.len() { wrong.push(format!("{text}: {ops:?} {lost:?}")); }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
