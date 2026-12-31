use ni_core::prelude::*;
use ni_politics::PoliticsSystem;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone()
}
fn engine(seed: u64) -> Engine { let mut e = Engine::new(data(), vec![Box::new(PoliticsSystem)], Box::new(Idle), seed, "pl"); e.paranoid = true; e }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }

fn fits(w: &World, c: CountryId, op: &Value, want: &Value) -> bool {
    want.as_object().unwrap().iter().all(|(k, v)| {
        let v = v.as_str().map(str::to_string).unwrap_or(v.to_string());
        let have = if op["action"].is_string() && k != "action" { &op["params"][k] } else { &op[k] };
        let shown = match have { Value::String(s) => s.clone(), Value::Null => String::new(), x => x.to_string() };
        match v.as_str() {
            "*" => !matches!(have, Value::Null),
            "up" | "down" if k == "value" => { let old = w.country(c).policy(data().policy(op["policy"].as_str().unwrap_or("vat"))); let new = have.as_f64().unwrap_or(old); if v == "up" { new > old + 1e-9 } else { new < old - 1e-9 } }
            _ => v.split('|').any(|x| x.eq_ignore_ascii_case(&shown) || matches!((x.parse::<f64>(), shown.parse::<f64>()), (Ok(a), Ok(b)) if (a - b).abs() < 1e-6)),
        }
    })
}

#[derive(Default, Debug)]
struct Score { all: usize, understood: usize, named: usize, moves: usize, symbolic: usize, silent: usize }

fn measure(set: &str, show: bool) -> Score {
    let ideas: Vec<Value> = serde_json::from_str(include_str!("ideas.json")).unwrap();
    let mut e = engine(5);
    e.step_month(&[]);
    let base = e.world.clone();
    e.step_month(&[]);
    let plain = std::mem::replace(&mut e.world, base.clone());
    let trace = |w: &World, c: CountryId| { let c = w.country(c); json!([c.policies, c.institutions.effects, c.institutions.mood, c.institutions.flows, c.institutions.black]).to_string() };
    let mut s = Score::default();
    for x in ideas.iter().filter(|x| x["set"] == set) {
        let c = id(x["country"].as_str().unwrap());
        let text = x["text"].as_str().unwrap();
        s.all += 1;
        let (ops, lost) = ni_politics::draft_from_text(&base, &data(), c, text);
        let list: Vec<Value> = ops.iter().map(|o| serde_json::to_value(o).unwrap()).collect();
        let ok = x["want"].as_array().unwrap().iter().all(|g| g.as_array().unwrap().iter().any(|a| list.iter().any(|o| fits(&base, c, o, a))));
        s.understood += ok as usize;
        s.named += !ops.is_empty() as usize;
        let mut moves = false;
        match ni_core::laws::validate(&base, &data(), c, &ops) {
            Ok(full) if !ops.is_empty() => {
                let parts = ni_politics::parts(&base, &data(), c, "pl", &ops);
                e.world = base.clone();
                let cause = e.world.cause(Some(c), "cause.law", args! {}, false);
                ni_core::laws::enact(&mut e.world, &data(), c, &full, cause);
                e.step_month(&[]);
                let trade = parts.as_array().unwrap().iter().any(|p| p["economy"] == "works" || p["economy"] == "partial");
                let shift = trace(&e.world, c) != trace(&plain, c);
                moves = shift || trade;
                if ok && moves { s.moves += 1; }
                if ok && !moves { if parts.as_array().unwrap().iter().all(|p| p["symbolic"] == true) { s.symbolic += 1; } else { s.silent += 1; } }
            }
            Ok(_) => {}
            Err(m) => if show { println!("  validation error: {m}"); },
        }
        if show && (!ok || !moves) { println!("{} [{}] {text}\n    {} | cannot do {lost:?} | moves: {moves}", if ok { "ok " } else { "NO" }, x["id"], json!(list)); }
    }
    s
}

#[test]
fn everyday_ideas_are_understood() {
    let (work, control) = (measure("work", std::env::var("IDEAS").is_ok()), measure("control", false));
    let pct = |a: usize, b: usize| 100.0 * a as f64 / b as f64;
    for (n, s) in [("working", &work), ("control", &control)] { println!("{n}: {} ideas, understood {:.1}%, change the world {:.1}%, symbolic {:.1}%, without effect {:.1}%, any proposal at all {:.1}%", s.all, pct(s.understood, s.all), pct(s.moves, s.all), pct(s.symbolic, s.all), pct(s.silent, s.all), pct(s.named, s.all)); }
    assert!(work.all + control.all >= 150);
    assert!(work.understood * 100 >= work.all * 95 && control.understood * 100 >= control.all * 85, "{work:?} {control:?}");
    assert!(work.moves * 100 >= work.all * 90 && control.moves * 100 >= control.all * 80, "{work:?} {control:?}");
}

fn play(e: &mut Engine, iso: &str) -> CountryId { let c = id(iso); let w = e.world.country_mut(c); w.controller = Controller::Player { player: 1 }; w.politics.capital = 100.0; c }
fn ask(e: &Engine, c: CountryId, method: &str, params: Value) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, &format!("politics.{method}"), &params).unwrap_or_else(|x| panic!("{method}: {x}")) }
fn draft(e: &Engine, c: CountryId, text: &str) -> Value { ask(e, c, "draft", json!({"text": text})) }
fn pass(e: &mut Engine, c: CountryId, text: &str) -> CauseId {
    let v = draft(e, c, text);
    let ops: Vec<LawOp> = serde_json::from_value(v["ops"].clone()).unwrap();
    assert!(!ops.is_empty(), "{text}: {v}");
    let p = &mut e.world.country_mut(c).politics;
    let l = p.government.coalition.first().copied().unwrap_or(0) as usize;
    let total = p.seats_total;
    for (i, q) in p.parties.iter_mut().enumerate() { q.seats = if i == l { total } else { 0 }; }
    p.capital = 100.0;
    for b in &mut p.bills { b.stage = BillStage::Withdrawn; }
    if let Some(h) = &mut p.presidency { h.party = Some(l as u8); h.veto_override = 0.0; }
    p.powers.house = None;
    let views = p.parties[l].views;
    let bill = e.execute(Command::new(c, Source::Player, "politics.bill", json!({"title": text, "ops": ops}))).unwrap_or_else(|x| panic!("{text}: {x}")).data["bill"].as_u64().unwrap() as u32;
    let b = e.world.country_mut(c).politics.bills.iter_mut().find(|b| b.id == bill).unwrap();
    b.support = vec![(l as u8, 6.0)];
    let _ = views;
    for _ in 0..3 { e.step_month(&[]); }
    let p = &e.world.country(c).politics;
    let b = p.bills.iter().find(|b| b.id == bill).unwrap();
    assert_eq!(b.stage, BillStage::Passed, "{text}: {:?}", b.result);
    p.laws.iter().rev().find(|l| l.title == text).unwrap().cause
}
fn effect(e: &Engine, c: CountryId, k: &str) -> f64 { e.world.country(c).institutions.effects.get(k).copied().unwrap_or(0.0) }

#[test]
fn abolishing_an_institution_has_costs_and_can_be_undone() {
    let mut e = engine(3);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    let level = data().policy("pension_level");
    let dues = data().policy("social_contributions");
    let (old, paid) = (e.world.country(c).policy(level), e.world.country(c).policy(dues));
    let before = e.world.country(c).institutions.list["pensions"].now;
    let v = draft(&e, c, "Likwidujemy ZUS");
    assert_eq!(v["constitutional"], true, "acquired rights: {v}");
    let soft = draft(&e, c, "Zlikwidować ZUS w ciągu 10 lat, a składki oddać ludziom");
    assert_eq!(soft["constitutional"], false, "long transition and contributions refunded: {soft}");
    let law = pass(&mut e, c, "Likwidujemy ZUS");
    let co = e.world.country(c);
    assert_eq!(co.institutions.list["pensions"].now.provider, Provider::Nobody);
    assert!(co.policy(level) < old * 0.1 && co.policy(dues) < paid * 0.7, "pensions {} contributions {}", co.policy(level), co.policy(dues));
    assert!(co.policy(dues) > 0.0, "the health contribution stays");
    let m = co.institutions.mood;
    assert!(m[GroupKind::Retirees.i()] < -0.1 && m[GroupKind::Retirees.i()] < m[GroupKind::Students.i()], "{m:?}");
    assert!(effect(&e, c, "trust") < 0.0);
    e.world.country_mut(c).politics.capital = 100.0;
    e.execute(Command::new(c, Source::Player, "politics.repeal", json!({"law": law.0}))).unwrap();
    let p = &mut e.world.country_mut(c).politics;
    let l = p.government.coalition.first().copied().unwrap_or(0);
    for b in &mut p.bills { if b.stage == BillStage::Debate { b.support = vec![(l, 6.0)]; } }
    for _ in 0..3 { e.step_month(&[]); }
    let co = e.world.country(c);
    assert_eq!(co.institutions.list["pensions"].now, before);
    assert!((co.policy(level) - old).abs() < 1e-3 && (co.policy(dues) - paid).abs() < 1e-3, "reversed: {} {}", co.policy(level), co.policy(dues));
}

#[test]
fn a_long_transition_moves_slowly_and_pays_people_back() {
    let mut e = engine(4);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    let level = data().policy("pension_level");
    let old = e.world.country(c).policy(level);
    pass(&mut e, c, "Zlikwidować ZUS w ciągu 10 lat, a składki oddać ludziom");
    let soon = e.world.country(c).policy(level);
    assert!(soon > old * 0.9, "after three months {soon} of {old}");
    assert!(!e.world.country(c).institutions.payouts.is_empty());
    for _ in 0..60 { for b in &mut e.world.country_mut(c).politics.bills { if b.stage == BillStage::Debate { b.stage = BillStage::Withdrawn; } } e.step_month(&[]); }
    let half = e.world.country(c).policy(level);
    assert!(half < old * 0.7 && half > old * 0.3, "halfway {half} of {old}");
}

#[test]
fn private_police_protects_those_who_can_pay() {
    let mut e = engine(6);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    pass(&mut e, c, "Sprywatyzować policję");
    for _ in 0..12 { e.step_month(&[]); }
    let v = ask(&e, c, "institutions", json!({}));
    let police = v["institutions"].as_array().unwrap().iter().find(|x| x["id"] == "police").unwrap().clone();
    let cover = |g: &str| police["covered"].as_array().unwrap().iter().find(|x| x["group"] == g).unwrap()["value"].as_f64().unwrap();
    assert!(cover("entrepreneurs") > cover("jobless") + 0.3, "{police}");
    assert!(effect(&e, c, "crime") > 0.01, "{:?}", e.world.country(c).institutions.effects);
    let m = e.world.country(c).institutions.mood;
    assert!(m[GroupKind::Jobless.i()] < m[GroupKind::Entrepreneurs.i()], "{m:?}");
}

#[test]
fn weak_police_feeds_the_black_market() {
    let black = |more: Option<&str>| {
        let mut e = engine(7);
        let c = play(&mut e, "POL");
        e.step_month(&[]);
        if let Some(t) = more { pass(&mut e, c, t); }
        pass(&mut e, c, "Zdelegalizować alkohol");
        for _ in 0..6 { e.step_month(&[]); }
        e.world.country(c).institutions.black.get("alcohol").copied().unwrap_or(0.0)
    };
    let (usual, none) = (black(None), black(Some("Likwidacja policji")));
    assert!(usual > 0.0 && none > usual * 1.1, "{usual} {none}");
}

#[test]
fn preview_is_honest() {
    let mut e = engine(8);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    let part = |t: &str| { let v = draft(&e, c, t); v["parts"][0].clone() };
    assert_eq!(part("Dzień świstaka świętem narodowym")["symbolic"], true);
    assert_eq!(part("Zakaz handlu w niedzielę")["economy"], "works");
    assert_eq!(part("Zdelegalizować alkohol")["economy"], "works");
    assert_eq!(part("Zakaz dziedziczenia majątku")["economy"], "works");
    assert_eq!(part("Podatek od robotów")["economy"], "partial");
    let odd = part("Zakaz gwizdania na ulicy");
    assert_eq!(odd["note"], data().text("pl", "law.part.generic"), "{odd}");
    let d = data();
    for lang in ["pl", "en"] {
        for i in &d.book.institutions { assert!(!d.text(lang, &format!("institution.{}", i.id)).starts_with("institution.")); }
        for m in &d.book.matters { assert!(!d.text(lang, &format!("matter.{}.{}", m.kind, m.id)).starts_with("matter.")); }
        for t in ["Likwidujemy ZUS", "Zdelegalizować alkohol", "Dochód podstawowy 2000 zł dla każdego", "Podatek od psów", "Zakaz posiadania więcej niż dwóch mieszkań", "Upaństwowić wszystkich deweloperów"] {
            let v = ask(&e, c, "draft", json!({"text": t, "lang": lang})).to_string();
            for bad in ["law.op", "law.part", "provider.", "funding.", "access.", "penalty.", "effect.", "group.", "law.limit", "{", "matter."] { if bad == "{" { continue; } assert!(!v.contains(&format!("\"{bad}")), "{lang} {t}: {v}"); }
        }
    }
}

#[test]
fn lifting_a_ban_is_not_a_ban() {
    let mut e = engine(9);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    for (t, on) in [("Znieść zakaz handlu w niedzielę", false), ("Zakaz handlu w niedzielę", true), ("Lift the ban on Sunday trading", false)] {
        let v = draft(&e, c, t);
        let op = v["ops"].as_array().unwrap().iter().find(|o| o["op"] == "ban").unwrap_or_else(|| panic!("{t}: {v}")).clone();
        assert_eq!(op["on"], on, "{t}: {v}");
    }
}

#[test]
fn old_saves_get_institutions() {
    let mut e = engine(10);
    e.step_month(&[]);
    let c = id("POL");
    let mut v = serde_json::to_value(e.world.country(c)).unwrap();
    v.as_object_mut().unwrap().remove("institutions");
    let back: Country = serde_json::from_value(v).unwrap();
    assert!(back.institutions.list.is_empty());
    *e.world.country_mut(c) = back;
    e.step_month(&[]);
    assert_eq!(e.world.country(c).institutions.list.len(), data().book.institutions.len());
}

#[test]
fn parties_propose_reforms_they_believe_in() {
    let mut e = engine(11);
    for _ in 0..96 { e.step_month(&[]); }
    let (mut n, mut fit, mut all, mut passed) = (0, 0, 0, 0);
    let mut kinds = std::collections::BTreeMap::new();
    for c in e.world.countries.iter().filter(|c| c.full()) {
        for b in &c.politics.bills {
            all += 1;
            let Some(op) = b.ops.iter().find(|o| matches!(o, LawOp::Institution { .. } | LawOp::IndustryRule { .. } | LawOp::Ban { .. } | LawOp::Levy { .. } | LawOp::Benefit { .. } | LawOp::Limit { .. })) else { continue };
            *kinds.entry(serde_json::to_value(op).unwrap()["op"].as_str().unwrap().to_string()).or_insert(0) += 1;
            n += 1;
            passed += (b.stage == BillStage::Passed) as usize;
            if let (EntityRef::Party(_, i), LawOp::Ban { .. } | LawOp::Levy { .. } | LawOp::Benefit { .. } | LawOp::Limit { .. }) = (b.proposer, op) { let v = c.politics.parties[i as usize].views; let a = ni_core::statute::axes(c, &data(), op); fit += (a.iter().zip(v).map(|(x, y)| x * y).sum::<f64>() > -0.05) as usize; } else { fit += 1; }
        }
    }
    println!("reforms: {n} of {all} bills in memory, passed {passed}, in line with views {fit}, kinds {kinds:?}");
    assert!(n > 0 && n * 2 < all, "{n} z {all}");
    assert!(fit * 10 >= n * 9, "{fit} z {n}");
}

#[test]
fn compulsory_voting_brings_people_to_the_polls() {
    let turnout = |law: bool| {
        let mut e = engine(12);
        let c = play(&mut e, "POL");
        e.step_month(&[]);
        if law { pass(&mut e, c, "Obowiązkowe głosowanie w wyborach"); }
        e.world.country_mut(c).politics.next_election = Some(e.world.date.plus(1));
        for _ in 0..4 { e.step_month(&[]); }
        e.world.country(c).politics.elections.last().unwrap().turnout
    };
    let (free, must) = (turnout(false), turnout(true));
    assert!(must > free + 0.08, "{free} {must}");
}

#[test]
fn the_twelve_requested_ideas() {
    let mut e = engine(13);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    for (t, want) in [("Likwiduję ZUS", "institution"), ("Znieść emerytury i składki społeczne", "institution"), ("Prywatyzacja służby zdrowia", "institution"), ("Prywatyzacja policji", "institution"), ("Upaństwowić wszystkich deweloperów", "industry_rule"), ("Zdelegalizować alkohol", "ban"), ("Czterodniowy tydzień pracy", "set_policy"), ("Dochód podstawowy 2000 zł dla każdego", "benefit"), ("Zakaz posiadania więcej niż dwóch mieszkań", "limit"), ("Podatek od psów", "levy"), ("Zakaz pracy w niedzielę", "ban"), ("Legalizacja kokainy", "ban")] {
        let v = draft(&e, c, t);
        println!("{t}: {} | {}", v["changes"], v["parts"].as_array().unwrap().iter().map(|p| format!("{}/{}", p["world"], p["economy"])).collect::<Vec<_>>().join(", "));
        assert!(v["ops"].as_array().unwrap().iter().any(|o| o["op"] == want), "{t}: {v}");
        assert!(v["unsupported"].as_array().unwrap().is_empty(), "{t}: {v}");
    }
}

fn programs(set: &str, show: bool) -> [usize; 3] {
    let all: Value = serde_json::from_str(include_str!("programs.json")).unwrap();
    let mut e = engine(5);
    e.step_month(&[]);
    let c = id("POL");
    let at = e.world.country(c).regions[0].id;
    for (i, k) in ["hospitality_ind", "retail_ind", "arms_ind"].iter().enumerate() {
        let firm = Firm { id: FirmId::new(c, i), name: format!("Company {i}"), industry: data().find_industry(k).unwrap(), hq: at, ownership: Ownership::State, acc: Acc(0), debt: 0.0, owners: vec![], ceo: None, share_price: 1.0, shares: 1.0, revenue_y: 100.0, profit_y: 1.0, workers: 1.0, bankrupt: false, tax_evasion: 0.0, profit_hist: vec![], pnl: Default::default(), pnl_avg: Default::default(), hidden: 0.0, since: None };
        e.world.country_mut(c).firms.push(firm);
    }
    let mut n = [0; 3];
    for x in all[set].as_array().unwrap() {
        let v = ask(&e, c, "plan", json!({"text": x["text"]}));
        let p = &v["points"][0];
        let list: Vec<&Value> = p["laws"].as_array().into_iter().flatten().chain(p["actions"].as_array().into_iter().flatten()).collect();
        let want = x["want"].as_array().unwrap();
        let hit = want.iter().filter(|g| g.as_array().unwrap().iter().any(|a| list.iter().any(|o| fits(&e.world, c, o, a)))).count();
        let whole = hit == want.len() && p["unsupported"].as_array().is_some_and(Vec::is_empty) && v["points"].as_array().unwrap().len() == 1;
        n[if whole { 0 } else if hit > 0 { 1 } else { 2 }] += 1;
        if show { println!("{} {}\n     {}\n     {} | {}", if whole { "ok " } else if hit > 0 { "PART" } else { "NO" }, x["text"], p["laws"], p["actions"], p["unsupported"]); }
    }
    n
}

#[test]
fn party_programmes_are_understood() {
    let (points, phrases) = (programs("points", std::env::var("PROGRAMS").is_ok()), programs("phrases", std::env::var("PROGRAMS").is_ok()));
    println!("programmes: fully, partly, not at all {points:?}; paraphrases {phrases:?}");
    assert!(points[0] >= 62 && points[2] == 0 && phrases[0] >= 36, "{points:?} {phrases:?}");
}

#[test]
fn a_pasted_programme_becomes_laws_and_actions() {
    let mut e = engine(5);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    let text = "Mój plan na naprawę Polski:\n1. Wyjście z lewackiej ue\n2. Utworzenie międzymoża\n3. Zakaz islamu\n4. Żadnych uchodźców!\n5. Zerwanie stosunków dyplomatycznych z niemcami, rosją i szwecją\n5. Przywrócenie obowiązkowej służby wojskowej\n6. Zakaz noszenia rurek przez męszczyzn\n7. Zażądać od rosji tupolewa, w przypadku odmowy wypowiedzieć jej wojne\n8. Zwiększenie czterokrotnie godzin historii, polskiego i religi w szkołach\n9. Zakaz heteroseksualizmu";
    let v = ask(&e, c, "plan", json!({"text": text}));
    let p = v["points"].as_array().unwrap();
    assert_eq!((v["title"].as_str(), p.len()), (Some("Mój plan na naprawę Polski"), 10), "{v}");
    for x in p { assert!(x["unsupported"].as_array().unwrap().is_empty() && (!x["laws"].as_array().unwrap().is_empty() || !x["actions"].as_array().unwrap().is_empty()), "{x}"); }
    assert_eq!(p[4]["actions"].as_array().unwrap().len(), 3);
    let steps: Vec<_> = p[7]["actions"].as_array().unwrap().iter().map(|a| (a["action"].as_str().unwrap(), a["when"].as_str().unwrap())).collect();
    assert_eq!(steps, [("nations.demand", "now"), ("nations.war", "refused")]);
    assert_eq!(p[7]["condition"], "w razie odmowy");
    assert_eq!(p[2]["constitutional"], true);
    assert!(p[0]["actions"][0]["problem"].is_string(), "without the nations system the action does not exist: {}", p[0]);
    for t in ["", "   ", "1.", "\n\n- \n", "9999999999999999999. x", "Żąść ’ „ 🙂 … в случае"] { let _ = ask(&e, c, "plan", json!({"text": t})); }
}

#[test]
fn slips_of_the_pen_do_not_matter() {
    let mut e = engine(5);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    for (good, bad) in [("Zakaz sprzedaży papierosów", "Zakaz spszedaży papierosuw"), ("Likwidacja abonamentu", "Likwidacja abonametu"), ("Sprywatyzować szpitale", "Sprywatyzowac szpitalle"), ("Zakaz hazardu", "Zakaz chazardu"), ("Podatek od psów", "Podatek od psow")] {
        assert_eq!(draft(&e, c, good)["ops"], draft(&e, c, bad)["ops"], "{bad}");
    }
}

#[test]
fn bans_on_who_people_are_hit_everyone_they_cover() {
    let mut e = engine(5);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    let trust = |text: &str| {
        let mut e = engine(5);
        play(&mut e, "POL");
        e.step_month(&[]);
        let v = draft(&e, c, text);
        assert_eq!(v["constitutional"], true, "{text}: {v}");
        pass(&mut e, c, text);
        (effect(&e, c, "trust"), effect(&e, c, "births"), e)
    };
    let (few, _, islam) = trust("Zakaz islamu");
    let (many, _, _) = trust("Zakaz chrześcijaństwa");
    let (all, births, _) = trust("Zakaz heteroseksualizmu");
    assert!(few < 0.0 && many < few * 5.0 && all <= many * 0.9, "{few} {many} {all}");
    assert!(births < 0.0 && births > -0.1, "a ban that can hardly be enforced: {births}");
    let friend = id("TUR");
    assert!(islam.world.diplomacy.score(c, friend) < e.world.diplomacy.score(c, friend) - 15.0);
    let v = draft(&e, c, "Zakaz islamu");
    let f = ask(&e, c, "forecast", json!({"ops": v["ops"]}));
    assert!(f["forecast"]["chance"].as_f64().unwrap() < 0.9, "{f}");
}

#[test]
fn only_companies_are_put_up_for_sale() {
    let mut e = engine(5);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    let at = e.world.country(c).regions[0].id;
    let kinds = ["public_ind", "healthcare_ind", "education_ind", "research_ind", "retail_ind", "power_coal"];
    for (i, k) in kinds.iter().enumerate() {
        let firm = Firm { id: FirmId::new(c, i), name: k.to_string(), industry: data().find_industry(k).unwrap(), hq: at, ownership: Ownership::State, acc: Acc(0), debt: 0.0, owners: vec![], ceo: None, share_price: 1.0, shares: 1.0, revenue_y: 100.0, profit_y: 1.0, workers: 1.0, bankrupt: false, tax_evasion: 0.0, profit_hist: vec![], pnl: Default::default(), pnl_avg: Default::default(), hidden: 0.0, since: None };
        e.world.country_mut(c).firms.push(firm);
    }
    let sold = |text: &str| -> Vec<String> {
        let ops: Vec<LawOp> = serde_json::from_value(draft(&e, c, text)["ops"].clone()).unwrap();
        ops.iter().filter_map(|o| if let LawOp::Privatize { firm, .. } = o { Some(kinds[firm.idx()].to_string()) } else { None }).collect()
    };
    assert_eq!(sold("Prywatyzacja zbędnych spółek państwowych"), ["retail_ind"]);
    assert_eq!(sold("Sprywatyzować wszystkie państwowe firmy"), ["retail_ind", "power_coal"]);
}

#[test]
fn a_threshold_split_over_two_words_is_one_levy() {
    let mut e = engine(5);
    let c = play(&mut e, "POL");
    e.step_month(&[]);
    for t in ["Podatek od trzeciego i każdego kolejnego mieszkania", "Podatek od trzeciego i czwartego mieszkania"] {
        let v = draft(&e, c, t);
        let ops = v["ops"].as_array().unwrap();
        assert_eq!((ops.len(), &ops[0]["base"]), (1, &json!("third_homes")), "{t}: {v}");
    }
}

#[test]
fn a_contribution_is_cut_once_whatever_the_order() {
    let dues = |laws: &[&str], months: i32| {
        let mut e = engine(5);
        let c = play(&mut e, "POL");
        e.step_month(&[]);
        for t in laws {
            let ops: Vec<LawOp> = serde_json::from_value(draft(&e, c, t)["ops"].clone()).unwrap();
            let full = ni_core::laws::validate(&e.world, &data(), c, &ops).unwrap();
            let cause = e.world.cause(Some(c), "cause.law", args! {}, false);
            ni_core::laws::enact(&mut e.world, &data(), c, &full, cause);
        }
        for _ in 0..months { e.step_month(&[]); }
        e.world.country(c).policy(data().policy("social_contributions"))
    };
    let (slow, sale) = ("Likwidacja emerytur w ciągu 12 miesięcy", "Prywatyzacja służby zdrowia");
    let (start, first, second) = (dues(&[], 13), dues(&[slow], 13), dues(&[sale], 13));
    let (one, two) = (dues(&[slow, sale], 13), dues(&[sale, slow], 13));
    assert!(first < start && second < start, "{start} {first} {second}");
    assert!((one - two).abs() < 0.01 && one < first && one < second && one > 0.0, "{start} {first} {second} {one} {two}");
    let whole = dues(&["Zniesienie przymusowych ubezpieczeń emerytalnych i zdrowotnych"], 13);
    assert!((dues(&["Zniesienie przymusowych ubezpieczeń emerytalnych i zdrowotnych", sale], 13) - whole).abs() < 1e-6);
    let free = "Dobrowolny ZUS dla przedsiębiorców";
    assert!((dues(&[free, free], 1) - dues(&[free], 1)).abs() < 1e-6);
}

#[test]
fn sentences_that_open_or_shut_the_country_to_immigrants_are_read() {
    let mut e = engine(5);
    e.step_month(&[]);
    let d = data();
    let c = id("POL");
    let (top, bottom) = { let p = &d.policies[d.policy("immigration").i()]; (p.max, p.min) };
    let read = |t: &str| ni_politics::draft_from_text(&e.world, &d, c, t);
    let level = |t: &str| match read(t).0.as_slice() { [LawOp::SetPolicy { policy, value }] if policy == "immigration" => Some(*value), _ => None };
    for t in ["Open the borders to all immigrants.", "Open borders for immigrants.", "Let every immigrant in.", "Otwieram granice dla wszystkich imigrantów.", "Otwórz granice dla imigrantów.", "Wpuszczam wszystkich imigrantów."] { assert_eq!(level(t), Some(top), "{t}"); }
    for t in ["Let no immigrant in.", "Nie wpuszczam imigrantów.", "Close the borders to immigrants.", "Zamykam granice dla imigrantów."] { assert_eq!(level(t), Some(bottom), "{t}"); }
    let now = e.world.country(c).policy(d.policy("immigration"));
    for t in ["Admit more refugees.", "Przyjmuję uchodźców."] { assert!(level(t).is_some_and(|x| x > now && x < top), "{t}"); }
    assert!(matches!(read("Open the borders.").0.as_slice(), [LawOp::SetPolicy { policy, .. }] if policy == "border_control"));
    assert!(matches!(read("Open the border with Germany.").0.first(), Some(LawOp::Border { country: Some(k), level, .. }) if k == "DEU" && level == "open"));
}
