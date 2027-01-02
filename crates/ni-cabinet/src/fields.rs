use ni_core::prelude::*;

pub fn of_ops(data: &GameData, ops: &[LawOp]) -> &'static str { field_of(ni_politics::desk(data, ops)).unwrap_or("justice") }

pub fn ops_in(params: &Value) -> Vec<LawOp> { params["ops"].as_array().into_iter().flatten().filter_map(|v| ni_politics::laws::parse_op(v).ok()).collect() }

fn military(data: &GameData, act: &str, params: &Value) -> bool {
    let what = |k: &str| params[k].as_str().unwrap_or_default();
    let arms = |k: &str, mega: bool| ni_tech::venture::arms(ni_tech::stat(data), what(k), mega);
    match act { "strategy" => what("strategy") == "military", "program" => arms("breakthrough", false), "project" => arms("megaproject", true), "stop" => arms("venture", false) || arms("venture", true), _ => false }
}

pub fn of(data: &GameData, action: &str, params: &Value) -> Option<&'static str> {
    let (sys, act) = action.split_once('.')?;
    let text = |k: &str| params[k].as_str().unwrap_or_default();
    Some(match sys {
        "politics" => match act {
            "bill" | "decree" => of_ops(data, &ops_in(params)),
            "nominate_judge" | "pack_court" | "verdict" | "inquiry_open" | "inquiry_conduct" | "inquiry_bargain" | "inquiry_fall" | "inquiry_testify" | "inquiry_answer" => "justice",
            "purge" | "emergency" | "region_deal" | "force_region" | "expedite" | "envoy" | "rollout_money" | "inspect" | "replace_staff" | "digitize" | "entrust" => "interior",
            "rig" => "services",
            _ => "chamber",
        },
        "nations" => match act {
            "arms" | "war" | "join_war" | "mobilize" | "exercise" | "nuclear_program" | "nuclear_test" | "nuclear_strike" | "peacekeepers" => "defence",
            "referendum" | "release_region" | "autonomy" | "crisis" => "interior",
            "fund_program" | "fund_comply" | "bank_loan" | "dues" => "finance",
            _ => "foreign",
        },
        "economy" => match act {
            "currency_regime" | "intervene" | "swap_line" | "set_rate" | "pressure_bank" | "bond_program" | "rate_promise" | "redenominate" | "deposit_freeze" | "reserve_mix" | "print_money" => "bank",
            "arms_order" | "force_plan" | "arms_cancel" | "war_economy" => "defence",
            "rescue_bank" | "rescue_firm" | "crisis_shield" | "crypto_mine" | "crypto_trade" => "finance",
            "project" => if ["lng", "pipeline_oil", "pipeline_gas", "power_line", "power_plant"].contains(&text("kind")) { "energy" } else { "economy" },
            "reserve" => if ["crude_oil", "natural_gas", "coal", "uranium", "motor_fuels", "aviation_fuel", "nuclear_fuel"].contains(&text("good")) { "energy" } else { "economy" },
            _ => "economy",
        },
        "people" => match act { "arrest" | "release" | "probe" => "justice", "punish" => "interior", "talk" | "health_statement" | "leader_leave" | "take_offer" | "refuse_offer" => return None, _ => "services" },
        "climate" => match act { "army" => "defence", "aid" | "appeal" | "answer" => "foreign", "quarantine" => "health", _ => "interior" },
        "tech" => if military(data, act, params) { "defence" } else { "education" },
        "society" => match act { "health_policy" | "vaccines" | "campaign" | "health_care" | "disease_campaign" | "health_pact" => "health", "sponsor" | "steal_research" => "services", _ => "interior" },
        "military" => match act { "order_planes" | "order_ships" | "stockpile" | "shelters" | "air_defense" | "warheads" | "annex" | "release" | "free_puppet" | "doctrine" => "defence", _ => "staff" },
        "conflict" => match act { "back" | "cut" => "services", "expose" | "calm" => "foreign", "troops" | "clash" | "hire" | "dismiss" => "defence", _ => "interior" },
        "market" => if act == "support" && text("by") == "bank" { "bank" } else { "finance" },
        "cabinet" if act == "pact" => "finance",
        _ => return None,
    })
}
