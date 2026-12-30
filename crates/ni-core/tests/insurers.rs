use ni_core::model::*;

#[test]
fn people_who_are_insured_or_covered_by_the_state_stop_paying_the_whole_bill_themselves() {
    let cost = [1.0; 10];
    let market = |state: f64, holds: f64, sicker: f64| Insurers { ready: true, open: true, bill: 0.10, own: 0.055, state: [state; 10], holds: [holds; 10], ..Default::default() }.out_of_pocket(&cost, 0.25, sicker);
    assert!((market(0.45, 0.0, 1.0) - 0.055).abs() < 1e-12, "on the first day people pay what they paid");
    assert!((market(0.20, 0.0, 1.0) - 0.055).abs() < 1e-12, "without a policy they have no more to spend than before");
    assert!((market(0.20, 1.0, 1.0) - 0.02).abs() < 1e-12, "with a policy a quarter of their own bill is left");
    for state in [0.0, 0.2, 0.45, 0.8] { for holds in [0.0, 0.3, 0.7, 1.0] {
        let sicker = 1.0 + 0.3 * (1.0 - holds);
        let insurers = 0.75 * 0.10 * (1.0 - state) * holds * sicker;
        assert!(market(state, holds, sicker) + insurers + 0.10 * state <= 0.10 + 1e-12, "care is paid for twice: {state} {holds}");
    } }
}
