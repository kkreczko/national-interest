use ni_core::prelude::*;
use ni_politics::PoliticsSystem;
use std::{collections::BTreeMap, sync::Arc};

struct Law { set: String, field: String, text: [String; 2], want: String }

fn corpus() -> Vec<Law> {
    let v: Vec<[String; 5]> = serde_json::from_str(include_str!("meanings.json")).unwrap();
    v.into_iter().map(|[set, field, pl, en, want]| Law { set, field, text: [pl, en], want }).collect()
}

struct Bench { data: Arc<GameData>, engine: Engine, at: CountryId, pay: f64 }

impl Bench {
    fn new() -> Self {
        let data = Arc::new(GameData::load(&GameData::locate()).expect("game data"));
        let mut engine = Engine::new(data.clone(), vec![Box::new(PoliticsSystem)], Box::new(Idle), 5, "pl");
        engine.step_month(&[]);
        let at = data.find_country("POL").unwrap();
        let home = engine.world.country(at).regions[0].id;
        for (i, k) in ["hospitality_ind", "retail_ind", "arms_ind"].iter().enumerate() {
            let firm = Firm { id: FirmId::new(at, i), name: format!("Company {i}"), industry: data.find_industry(k).unwrap(), hq: home, ownership: Ownership::State, acc: Acc(0), debt: 0.0, owners: vec![], ceo: None, share_price: 1.0, shares: 1.0, revenue_y: 100.0, profit_y: 1.0, workers: 1.0, bankrupt: false, tax_evasion: 0.0, profit_hist: vec![], pnl: Default::default(), pnl_avg: Default::default(), hidden: 0.0, since: None };
            engine.world.country_mut(at).firms.push(firm);
        }
        let pay = ni_politics::average_pay(engine.world.country(at));
        Bench { data, engine, at, pay }
    }
    fn local(&self, x: f64) -> f64 { x / self.engine.world.country(self.at).currency.per_usd }
    fn level(&self, id: &str, value: f64, want: &str) -> bool {
        let p = self.data.policy(id);
        let d = &self.data.policies[p.i()];
        let now = self.engine.world.country(self.at).policy(p);
        let num = |s: &str| s.parse::<f64>().unwrap_or_else(|_| panic!("{id} {want}"));
        let near = |x: f64| (value - x.clamp(d.min, d.max)).abs() <= 1e-3 * (1.0 + x.abs()).min(1.5) * (d.max - d.min).max(0.1).min(1.0);
        match want.as_bytes()[0] {
            b'=' => near(num(&want[1..])),
            b'x' => near(now * num(&want[1..])),
            b'+' | b'-' => near(now + num(want)),
            b'p' => near(self.local(num(&want[4..])) / self.pay),
            _ => match want { "up" => value > now + 1e-9 || value >= d.max, "down" => value < now - 1e-9 || value <= d.min, _ => panic!("{id} {want}") },
        }
    }
    fn fits(&self, op: &Value, want: &str) -> bool {
        let w: Vec<&str> = want.split_whitespace().collect();
        let one = |k: &str, v: &str| v == "*" || v.split('|').any(|x| op[k].as_str() == Some(x));
        let money = |k: &str, v: &str, scale: f64| op[k].as_f64().is_some_and(|x| (x / (self.local(v.parse::<f64>().unwrap()) * scale) - 1.0).abs() < 0.01);
        let more = |from: usize| w[from..].iter().all(|x| {
            let (k, v) = x.split_once('=').unwrap_or(("", *x));
            let number = |k: &str| op[k].as_f64().unwrap_or(0.0);
            match k {
                "" => match v { "off" => op["on"] == false || op["op"] == "levy" && number("rate") <= 0.0 && number("amount") <= 0.0 || op["op"] == "benefit" && number("amount") <= 0.0 || op["op"] == "price_control" && op["max_price"].is_null(), _ => panic!("{want}") },
                "above" | "amount" => money(k, v, 1.0),
                "cond" => op["condition"] == v,
                "max" if op["op"] == "price_control" => (number("max_price") - v.parse::<f64>().unwrap()).abs() < 1e-6,
                _ if v == "*" => !op[k].is_null(),
                _ if op[k].is_string() => one(k, v),
                _ => (number(k) - v.parse::<f64>().unwrap_or(f64::NAN)).abs() < 1e-6,
            }
        });
        let on = w.last() != Some(&"off");
        let is = |id: &str| op["op"] == id;
        let place = |k: &str, v: &str| if v == "*" { op[k].is_null() } else { one(k, v) };
        match w[0] {
            "ban" => (is("ban") && one("subject", w[1]) && op["on"] == true || is("good_legality") && one("good", w[1]) && op["legal"] == false) && more(2),
            "allow" => is("ban") && one("subject", w[1]) && op["on"] == false || is("good_legality") && one("good", w[1]) && op["legal"] == true,
            "levy" => is("levy") && one("base", w[1]) && more(2) && (!on || op["rate"].as_f64().unwrap_or(0.0) + op["amount"].as_f64().unwrap_or(0.0) > 0.0) && (want.contains("above") || op["above"].as_f64().unwrap_or(0.0) <= 0.0),
            "benefit" => is("benefit") && one("who", w[1]) && more(2) && (!on || op["amount"].as_f64().unwrap_or(0.0) > 0.0) && (want.contains("cond") || op["condition"] == ""),
            "limit" => is("limit") && one("matter", w[1]) && more(2) && op["on"] == on,
            "inst" => is("institution") && one("institution", w[1]) && more(2) && (want.contains("months") || op["months"] == 0),
            "rule" => is("industry_rule") && one("industry", w[1]) && one("rule", w[2]) && more(3) && (want.contains("months") || op["months"] == 0),
            "tariff" => is("tariff") && place("country", w[1]) && place("good", w[2]) && op["rate"].as_f64().is_some_and(|r| w[3].parse::<f64>().map_or(r > 0.0, |x| (r - x).abs() < 1e-6)),
            "embargo" => is("embargo") && place("country", w[1]) && place("good", w[2]) && op["on"] == on,
            "exportban" => is("export_ban") && one("good", w[1]) && op["on"] == on,
            "border" => is("border") && place("country", w[1]) && one("matter", w[2]) && one("level", w[3]),
            "price" => is("price_control") && one("good", w[1]) && more(2) && op["max_price"].is_null() != on,
            "subsidy" => is("subsidy") && one("industry", w[1]) && op["rate"].as_f64() == w[2].parse().ok(),
            "declare" => is("declaration") && one("matter", w[1]),
            "amnesty" => is("amnesty") && one("who", w[1]) && more(2) && (want.contains("months") || op["months"] == 0),
            "regime" => is("change_regime") && op["regime"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(w[1])),
            "term" => is("term_length") && op["months"] == w[1].parse::<i32>().unwrap(),
            "privatize" => is("privatize"),
            "program" => is("program") && one("kind", w[1]) && more(2),
            "do" => op["action"] == w[1] && w[2..].iter().all(|x| { let (k, v) = x.split_once('=').unwrap(); let p = &op["params"][k]; p.as_str() == Some(v) || p.as_f64().is_some_and(|x| v.parse() == Ok(x)) }),
            id => is("set_policy") && op["policy"] == id && self.level(id, op["value"].as_f64().unwrap(), w[1]),
        }
    }
    fn verdict(&self, text: &str, want: &str) -> (bool, String) {
        let all: Vec<(bool, String)> = want.split(" || ").map(|w| self.judge(text, w)).collect();
        all.iter().find(|x| x.0).or(all.first()).cloned().unwrap()
    }
    fn judge(&self, text: &str, want: &str) -> (bool, String) {
        let p = ni_politics::heard(&self.engine.world, &self.data, self.at, text);
        let ops: Vec<Value> = p.laws.iter().map(|o| serde_json::to_value(o).unwrap()).chain(p.deeds.iter().map(|d| json!({"action": d.action, "params": d.params}))).collect();
        let parts: Vec<&str> = want.split("; ").collect();
        let lost = parts.contains(&"lost") || want == "refuse";
        let asked: Vec<&str> = parts.iter().copied().filter(|x| *x != "lost" && *x != "refuse").collect();
        let any = |x: &str, o: &Value| x.trim_start_matches('?').split(" / ").any(|x| self.fits(o, x));
        let all = asked.iter().filter(|x| !x.starts_with('?')).all(|x| ops.iter().any(|o| any(x, o)));
        let none_else = ops.iter().all(|o| asked.iter().any(|x| any(x, o)));
        (all && none_else && p.lost.is_empty() != lost, format!("{} | lost {:?}", json!(ops), p.lost))
    }
}

#[test]
fn laws_in_plain_words_mean_what_they_say() {
    let b = Bench::new();
    let show = std::env::var("MEANINGS").unwrap_or_default();
    let mut score: BTreeMap<(String, String), [usize; 3]> = BTreeMap::new();
    for l in corpus() {
        let read = [0, 1].map(|i| b.verdict(&l.text[i], &l.want));
        for key in [l.field.as_str(), "all"] { let n = score.entry((l.set.clone(), key.into())).or_default(); n[0] += 1; for i in 0..2 { n[1 + i] += read[i].0 as usize; } }
        if show == l.set || show == "both" { for i in 0..2 { if !read[i].0 { println!("{} [{}] {}\n      want {}\n      read {}", l.field, ["pl", "en"][i], l.text[i], l.want, read[i].1); } } }
    }
    println!("{:<6} {:<14} {:>5} {:>7} {:>7}", "set", "field", "laws", "polish", "english");
    let share = |a: usize, b: usize| 100.0 * a as f64 / b as f64;
    for ((set, field), n) in &score { println!("{set:<6} {field:<14} {:>5} {:>6.1}% {:>6.1}%", n[0], share(n[1], n[0]), share(n[2], n[0])); }
    for (set, least) in [("main", 0.99), ("held", 0.98), ("fresh", 0.95)] {
        let n = score[&(set.to_string(), "all".to_string())];
        for i in 1..3 { assert!(n[i] as f64 >= least * n[0] as f64, "{set}: {} of {} read as meant", n[i], n[0]); }
    }
}

#[test]
fn laws_of_another_hand_are_read_or_refused() {
    let path = std::env::var("ONCE").unwrap_or("tests/once.json".into());
    let Ok(text) = std::fs::read(&path) else { return };
    let b = Bench::new();
    let laws: Vec<[String; 4]> = serde_json::from_slice(&text).unwrap();
    for lang in ["pl", "en"] {
        let mine: Vec<&[String; 4]> = laws.iter().filter(|l| l[0] == lang).collect();
        let mut right = 0;
        for [_, field, law, want] in mine.iter().copied() {
            let (ok, read) = b.verdict(law, want);
            right += ok as usize;
            if !ok { println!("{field} [{lang}] {law}\n      want {want}\n      read {read}"); }
        }
        println!("once {lang} {right} of {}", mine.len());
    }
}
