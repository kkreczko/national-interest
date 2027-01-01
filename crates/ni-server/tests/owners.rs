use ni_core::prelude::*;
use ni_economy::{act::value, holdings};
use std::{collections::BTreeMap, path::Path, sync::Arc};

fn load(year: i32) -> Arc<GameData> { Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), year).unwrap()) }

fn worth(w: &World, f: FirmId) -> f64 { value(w.firm(f)) / w.country(f.country()).econ.m.fx.max(1e-12) }

fn loops(w: &World, from: FirmId, at: FirmId, left: usize) -> bool { left > 0 && holdings::abroad(w.firm(at)).any(|(p, _)| p == from || loops(w, from, p, left - 1)) }

#[test]
fn a_parent_can_carry_the_firms_it_holds_abroad_at_every_start() {
    let mut faults = vec![];
    for year in GameData::starts(&load(2027).root) {
        let d = load(year);
        let w = ni_server::new_engine(d.clone(), 1, "en").world;
        let rules = &holdings::book(&d).rules;
        let (mut load, mut count) = (BTreeMap::<FirmId, f64>::new(), 0);
        for f in w.countries.iter().filter(|c| c.alive()).flat_map(|c| &c.firms).filter(|f| !f.bankrupt) {
            let mut sum = 0.0;
            for (p, s) in holdings::abroad(f) {
                let held = s * worth(&w, f.id);
                count += 1;
                sum += s;
                *load.entry(p).or_default() += held;
                if held > worth(&w, p) * (1.0 + 1e-9) { faults.push(format!("{year}: {} holds {held:.3} of {} and is worth {:.3}", w.firm(p).name, f.name, worth(&w, p))); }
            }
            let most = if f.ownership == Ownership::Listed { rules.listed_most } else { 1.0 };
            if sum > most + 1e-9 { faults.push(format!("{year}: {sum:.3} of {} is held abroad", f.name)); }
            if (f.ownership == Ownership::Foreign) != (sum > rules.control && !matches!(f.ownership, Ownership::Listed | Ownership::State)) { faults.push(format!("{year}: {} is {:?} with {sum:.3} held abroad", f.name, f.ownership)); }
            if sum > 0.0 && loops(&w, f.id, f.id, 12) { faults.push(format!("{year}: {} owns itself through others", f.name)); }
        }
        for (p, v) in load { if v > worth(&w, p) * (1.0 + 1e-9) { faults.push(format!("{year}: {} holds {v:.3} in all and is worth {:.3}", w.firm(p).name, worth(&w, p))); } }
        println!("{year}: {count} holdings abroad");
        assert!(count > 500, "{year}: {count} holdings abroad");
    }
    assert!(faults.is_empty(), "{} faults\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn a_state_whose_firms_cannot_hold_its_stock_hands_it_to_its_investors() {
    let mut table = vec![vec![0.0, 100.0, 0.0], vec![0.0, 0.0, 100.0], vec![0.0, 0.0, 0.0]];
    holdings::through(&mut table, &[1000.0, 1000.0, 1000.0], &[1000.0, 10.0, 1000.0], 100);
    assert!((table[0][1] - 10.0).abs() < 1e-6 && (table[0][2] - 90.0).abs() < 1e-6, "{table:?}");
    assert!((table[1][2] - 10.0).abs() < 1e-6, "{table:?}");
}
