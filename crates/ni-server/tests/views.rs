use ni_core::prelude::*;
use ni_server::{game::Shared, views::handle};
use std::{path::Path, sync::Arc};

fn game(name: &str) -> (Arc<GameData>, Arc<Shared>) {
    let data = Arc::new(GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap());
    let dir = std::env::temp_dir().join(format!("ni-{name}-{}", std::process::id()));
    let s = Shared::new(data.clone(), dir.join("saves"), dir.join("config"));
    s.new_game(&json!({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": name})).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    (data, s)
}

#[test]
fn views_with_amounts_say_in_what_money() {
    let (data, s) = game("money");
    let me = data.find_country("POL").unwrap();
    let ask = |m: &str, more: Value| {
        let mut p = more;
        p["country"] = json!(me);
        handle(&s, 0, m, &p).unwrap_or_else(|e| panic!("{m}: {e}"))
    };
    for (m, p) in [("economy.overview", json!({})), ("economy.industries", json!({})), ("economy.industry", json!({"industry": "steelmaking"})), ("economy.good", json!({"good": "steel"})), ("economy.budget", json!({}))] {
        let v = ask(m, p);
        assert_eq!(v["money"]["code"], "PLN", "{m} does not say its money");
        assert!(v["money"]["per_unit"].as_f64().is_some_and(|x| x > 1.0), "{m}: {}", v["money"]);
    }
}

#[test]
fn two_treaties_of_one_bloc_have_two_names() {
    let data = GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).unwrap();
    let e = ni_server::new_engine(Arc::new(data), 7, "en");
    for lang in ["en", "pl"] {
        for bloc in ["EU", "GCC"] {
            let mut names: Vec<String> = e.world.diplomacy.treaties.iter().filter(|t| t.name.as_deref() == Some(bloc)).map(|t| ni_nations::diplomacy::title(&e.data, lang, t)).collect();
            let all = names.len();
            names.sort();
            names.dedup();
            assert_eq!((all, names.len()), (2, 2), "{bloc} in {lang}: {names:?}");
        }
    }
}

#[test]
fn histories_give_one_row_for_each_state_and_keep_the_secrets_of_others() {
    let (data, s) = game("histories");
    let id = |k: &str| data.find_country(k).unwrap();
    let ask = |m: &str, p: Value| handle(&s, 0, m, &p);
    let all = ask("world.histories", json!({"metrics": ["gdp_real", "inflation", "no_such_figure"]})).unwrap();
    let states = all["states"].as_array().unwrap();
    let months = all["months"].as_u64().unwrap() as usize;
    assert!(states.len() > 150 && months > 0, "{} states, {months} months", states.len());
    for k in ["gdp_real", "inflation", "no_such_figure"] {
        let rows = all["series"][k].as_array().unwrap();
        assert_eq!(rows.len(), states.len(), "{k}");
        assert!(rows.iter().all(|r| r.as_array().is_some_and(|r| r.len() == months && r.iter().all(|x| x.is_number() == (k != "no_such_figure")))), "{k}");
    }
    let two = ask("world.histories", json!({"countries": ["DEU", id("POL")], "metrics": ["gdp_real"]})).unwrap();
    assert_eq!(two["states"], json!([id("DEU"), id("POL")]));
    let one = ask("world.history", json!({"country": "DEU", "metrics": ["gdp_real"]})).unwrap();
    let (whole, short) = (one["series"]["gdp_real"][0].as_f64().unwrap(), two["series"]["gdp_real"][0][0].as_f64().unwrap());
    assert!((whole / short - 1.0).abs() <= 5e-6 && one["start"] == two["start"], "{whole} against {short}");
    let later = ask("world.histories", json!({"countries": ["DEU"], "metrics": ["gdp_real"], "from": two["start"].as_i64().unwrap() + months as i64})).unwrap();
    assert_eq!((later["months"].as_u64(), later["series"]["gdp_real"][0].as_array().map(Vec::len)), (Some(0), Some(0)));
    for k in ["approval", "stability", "legitimacy", "coup_risk"] {
        for (m, p) in [("world.history", json!({"country": "DEU", "metrics": ["gdp_real", k]})), ("world.histories", json!({"metrics": [k]})), ("world.histories", json!({"countries": ["POL", "DEU"], "metrics": [k]}))] {
            assert_eq!(ask(m, p).unwrap_err(), format!("“{k}” of another state is known only as an estimate"), "{m}");
        }
        assert!(ask("world.history", json!({"country": "POL", "metrics": [k]})).unwrap()["series"][k][0].is_number(), "{k}");
        assert!(ask("world.histories", json!({"countries": ["POL"], "metrics": [k]})).unwrap()["series"][k][0][0].is_number(), "{k}");
    }
    s.new_game(&json!({"mode": "observer", "lang": "en", "seed": 7, "name": "histories"})).unwrap();
    assert!(ask("world.histories", json!({"metrics": ["coup_risk"]})).unwrap()["series"]["coup_risk"][0][0].is_number());
    assert!(ask("world.history", json!({"country": "DEU", "metrics": ["approval"]})).unwrap()["series"]["approval"][0].is_number());
}

#[test]
fn approval_and_stability_of_other_states_are_what_the_services_make_of_them() {
    let (data, s) = game("rows");
    let rows = |s: &Arc<Shared>| handle(s, 0, "world.countries", &json!({})).unwrap();
    let row = |v: &Value, k: &str| v.as_array().unwrap().iter().find(|x| x["iso3"] == k).unwrap().clone();
    let exact = |s: &Arc<Shared>, k: &str| s.with(|g| { let p = &g.engine.world.country(data.find_country(k).unwrap()).politics; Ok([p.approval, p.stability]) }).unwrap();
    let told = |x: &Value| [x["approval"].as_f64().unwrap(), x["stability"].as_f64().unwrap()];
    let all = rows(&s);
    let (ours, theirs) = (row(&all, "POL"), row(&all, "DEU"));
    assert_eq!((&ours["estimated"], &theirs["estimated"]), (&json!(false), &json!(true)));
    assert_eq!(told(&ours), exact(&s, "POL"));
    assert_ne!(told(&theirs), exact(&s, "DEU"));
    let one = handle(&s, 0, "world.country", &json!({"country": "DEU"})).unwrap();
    assert_eq!(told(&theirs), told(&one["politics"]));
    s.new_game(&json!({"mode": "observer", "lang": "en", "seed": 7, "name": "rows"})).unwrap();
    let seen = row(&rows(&s), "DEU");
    assert_eq!((&seen["estimated"], told(&seen)), (&json!(false), exact(&s, "DEU")));
}

#[test]
fn flows_agree_with_the_trade_page_and_wealth_adds_up() {
    let (data, s) = game("flows");
    let ask = |m: &str, p: Value| handle(&s, 0, m, &p);
    let (trade, f) = (ask("economy.trade", json!({})).unwrap(), ask("world.flows", json!({"kind": "trade"})).unwrap());
    let near = |a: &Value, b: &Value| (a.as_f64().unwrap() / b.as_f64().unwrap() - 1.0).abs() < 1e-3;
    assert!(near(&f["out"], &trade["exports_usd"]) && near(&f["in"], &trade["imports_usd"]) && f["unit"] == "usd");
    s.with_idle(|g| {
        let [me, home, haven] = ["POL", "UKR", "CZE"].map(|k| data.find_country(k).unwrap());
        let refuge = &mut g.engine.world.country_mut(me).society.refuge;
        (refuge.hosted, refuge.out) = (vec![(home, 40.0)], vec![(haven, 3.0)]);
        Ok(())
    }).unwrap();
    let fled = ask("world.flows", json!({"kind": "refugees"})).unwrap();
    assert_eq!((fled["in"].as_f64(), fled["out"].as_f64(), fled["list"].as_array().unwrap().len()), (Some(40.0), Some(3.0), 2));
    for kind in ["people", "refugees"] {
        let f = ask("world.flows", json!({"kind": kind})).unwrap();
        let sum = |k: &str| f["list"].as_array().unwrap().iter().map(|x| x[k].as_f64().unwrap()).sum::<f64>();
        assert!(f["unit"] == "people" && sum("in") > 0.0 && (sum("out") - f["out"].as_f64().unwrap()).abs() < 1e-6, "{kind}");
    }
    assert!(ask("world.flows", json!({"kind": "trade", "country": data.find_country("DEU")})).is_err() && ask("world.flows", json!({"kind": "water"})).is_err());
    let w = &ask("economy.overview", json!({})).unwrap()["wealth"];
    let t: Vec<f64> = w["tenths"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    assert!(t.len() == 10 && (t.iter().sum::<f64>() - 1.0).abs() < 1e-6 && t.windows(2).all(|x| x[0] <= x[1] + 1e-9) && t[0] >= 0.0, "{t:?}");
    let v = |k: &str| w[k].as_f64().unwrap();
    assert!(v("all") >= v("homes") + v("savings") - v("loans") - 1e-6 && v("loans") > 0.0);
}
