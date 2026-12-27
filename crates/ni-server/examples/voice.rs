use ni_core::prelude::*;
use ni_server::game::Shared;
use std::{path::{Path, PathBuf}, sync::Arc, time::Instant};

#[path = "../tests/voice/judge.rs"]
mod judge;

fn read(name: &str) -> Vec<Value> { let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/voice").join(name); std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| { eprintln!("{}: not a list of cases", p.display()); std::process::exit(1) }) }
fn game(data: &Arc<GameData>, iso: &str, lang: &str, months: usize) -> Arc<Shared> {
    let s = Shared::new(data.clone(), PathBuf::from("target/out/voice-saves"), ni_llm::config_dir());
    s.new_game(&json!({"country": iso, "lang": lang, "seed": 7, "name": "voice"})).unwrap_or_else(|e| { eprintln!("{iso}: {e}"); std::process::exit(1) });
    s.with_idle(|g| { for _ in 0..months { g.engine.step_month(&[]); } Ok(()) }).unwrap();
    s
}
fn four<T: Sync, R: Send>(list: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop { let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst); let Some(x) = list.get(i) else { break }; let r = f(x); out.lock().unwrap().push((i, r)); }); });
    let mut v = out.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

fn laws(data: &Arc<GameData>, only: Option<&str>) {
    let cases = read("laws.json");
    let (mut asked, mut answered, mut right, mut wanted, mut met) = (0, 0, 0, 0, 0);
    for (iso, lang) in [("POL", "pl"), ("USA", "en")] {
        let s = game(data, iso, lang, 1);
        let mine: Vec<&Value> = cases.iter().filter(|c| c["country"] == iso && only.is_none_or(|o| c["id"] == o)).collect();
        let c = data.find_country(iso).unwrap();
        for (case, (r, took)) in mine.iter().zip(four(&mine, |case| { let t = Instant::now(); (s.translate_law(c, case["text"].as_str().unwrap()), t.elapsed().as_secs_f64()) })) {
            asked += 1;
            println!("\n## {} ({took:.1} s): {}", case["id"].as_str().unwrap(), case["text"].as_str().unwrap().replace('\n', " / "));
            let r = match r { Ok(r) => r, Err(e) => { println!("  no answer: {e}"); continue } };
            answered += 1;
            println!("  title: {}\n  explanation: {}", r["title"].as_str().unwrap_or_default(), r["explanation"].as_str().unwrap_or_default());
            for (o, d) in r["ops"].as_array().into_iter().flatten().zip(r["described"].as_array().into_iter().flatten()) { println!("  + {}   {o}", d.as_str().unwrap_or_default()); }
            for a in r["actions"].as_array().into_iter().flatten() { println!("  > {} {}", a["action"].as_str().unwrap_or_default(), a["params"]); }
            for u in r["unsupported"].as_array().into_iter().flatten() { println!("  - {}", u.as_str().unwrap_or_default()); }
            let v = s.with(|g| Ok(judge::law(&g.engine, c, case, &r))).unwrap();
            wanted += v.wanted; met += v.met; right += usize::from(v.right());
            println!("  {} of {}{}", v.met, v.wanted, if v.right() { ": right".into() } else { format!(": {}", v.wrong.join("; ")) });
        }
    }
    println!("\nlaws: {asked} asked, {answered} answered, {right} right in full, {met} of {wanted} points met");
}

fn person(w: &World, c: CountryId, who: &str) -> Option<PersonId> {
    let free = |p: &&Person| p.active() && w.country(p.country).politics.leader() != p.id;
    if let Some(o) = who.strip_prefix("office:").and_then(Office::parse) { return w.people.iter().filter(free).find(|p| p.country == c && p.office == Some(o)).map(|p| p.id); }
    if let Some(iso) = who.strip_prefix("leader:") { return w.countries.iter().find(|x| x.iso3 == iso).map(|x| x.politics.leader()); }
    let r: Role = serde_json::from_value(json!(who)).ok()?;
    w.people.iter().filter(free).filter(|p| p.country == c && p.roles.contains(&r)).max_by(|a, b| a.influence.total_cmp(&b.influence).then(b.id.cmp(&a.id))).map(|p| p.id)
}
fn talks(data: &Arc<GameData>, only: Option<&str>) {
    for (iso, lang) in [("POL", "pl"), ("USA", "en")] {
        let cases: Vec<Value> = read("talks.json").into_iter().filter(|c| c["country"] == iso && only.is_none_or(|o| c["id"] == o)).collect();
        if cases.is_empty() { continue; }
        let s = game(data, iso, lang, 4);
        let c = data.find_country(iso).unwrap();
        let shown = four(&cases, |case| {
            let mut out = String::new();
            let Some(p) = s.with(|g| Ok(person(&g.engine.world, c, case["with"].as_str().unwrap()))).unwrap() else { return format!("\n## {}: nobody of this kind", case["id"]) };
            let feel = || s.with(|g| Ok(g.engine.world.person(p).opinion_of(EntityRef::Country(c)))).unwrap();
            out += &format!("\n## {} with {} (opinion {:.3})\n", case["id"].as_str().unwrap(), s.with(|g| Ok(g.engine.world.person(p).called(lang))).unwrap(), feel());
            for t in case["says"].as_array().unwrap() {
                let at = Instant::now();
                let r = s.talk(c, &json!({"person": EntityRef::Person(p), "text": t}));
                out += &format!("  leader: {}\n", t.as_str().unwrap());
                match r {
                    Err(e) => out += &format!("  refused: {e}\n"),
                    Ok(r) => out += &format!("  {:.1} s: {}\n    added {}  refused {}  note {}  opinion {:.3}\n", at.elapsed().as_secs_f64(), r["outcome"]["data"]["reply"].as_str().unwrap_or_default(), r["outcome"]["data"]["pending"], json!(r["refused"]), r["note"], feel()),
                }
            }
            let kept = s.with(|g| Ok(g.engine.world.talks.iter().filter(|t| t.with == p && t.country == c).flat_map(|t| t.pending.iter().map(|q| format!("    waits: {} {}\n", q.action, json!(q.params)))).collect::<String>())).unwrap();
            out + &kept
        });
        shown.iter().for_each(|x| print!("{x}"));
    }
}

fn press(data: &Arc<GameData>, only: Option<&str>) {
    for (iso, lang) in [("POL", "pl"), ("USA", "en")] {
        if only.is_some_and(|o| o != iso) { continue; }
        let s = game(data, iso, lang, 3);
        let c = data.find_country(iso).unwrap();
        for back in [1, 2] {
            let (v, date) = s.with(|g| Ok((Viewer { country: Some(c), omniscient: false }, g.engine.world.date.plus(-back)))).unwrap();
            let t = Instant::now();
            let raw = s.newspaper(v, date).unwrap();
            let key = format!("{}-{}", c.0, date.0);
            let mut now = raw.clone();
            let mut last = Instant::now();
            let mut first = None;
            while last.elapsed().as_secs() < 20 && t.elapsed().as_secs() < 120 {
                std::thread::sleep(std::time::Duration::from_millis(200));
                let next = s.press.lock().unwrap()[&key].clone();
                if next != now { now = next; last = Instant::now(); first = first.or(Some(t.elapsed().as_secs_f64())); }
            }
            let count = |k: &str| now["articles"].as_array().unwrap().iter().filter(|a| !a[k].is_null()).count();
            println!("\n## {iso} {}: first part after {:.1} s, last after {:.1} s, {} of {} written anew, {} held back for unfounded words, note {}", date.0, first.unwrap_or(0.0), t.elapsed().as_secs_f64() - last.elapsed().as_secs_f64(), count("written_by"), raw["articles"].as_array().unwrap().len(), count("unfounded"), now["note"]);
            for (a, b) in raw["articles"].as_array().unwrap().iter().zip(now["articles"].as_array().unwrap()) {
                println!("[{} {} {}]\n  rules: {} | {}\n  model: {} | {}  {}", a["outlet"], a["slant"], a["section"], a["title"], a["body"], if a["title"] == b["title"] && a["body"] == b["body"] { &Value::Null } else { &b["title"] }, b["body"], b["unfounded"]);
            }
        }
    }
}

fn cabinet(data: &Arc<GameData>, only: Option<&str>) {
    let hub = ni_llm::Hub::open(ni_llm::config_dir());
    for (iso, lang) in [("POL", "pl"), ("USA", "en")] {
        if only.is_some_and(|o| o != iso) { continue; }
        let mut e = ni_server::new_engine(data.clone(), 7, lang);
        let c = data.find_country(iso).unwrap();
        e.execute(ni_server::game::control(data, c, &Controller::Player { player: 0 })).unwrap();
        e.execute(Command::new(c, Source::System, "cabinet.all", json!({"rein": "run"}))).unwrap();
        ni_server::minds::adopt(&mut e, &MindSettings { on: true, kinds: [MindKind::Cabinet].into(), reach: Reach::None, every: [(MindKind::Cabinet, 1)].into(), ..Default::default() }).unwrap();
        for m in 0..2 {
            let t = Instant::now();
            ni_server::minds::month(&mut e, &hub, &[]);
            println!("\n## {iso} month {m}: {:.1} s", t.elapsed().as_secs_f64());
            e.step_month(&[]);
        }
        for d in &e.world.minds.record {
            println!("[{}] {} by {:?} {}\n  line: {}", d.field, e.world.name(data, d.actor, lang), d.by, d.note, d.line);
            for (k, l) in [("chose", &d.chosen), ("rules", &d.rules)] { for x in l.iter() { println!("  {k}: {} {}  {}  refused {:?}", x.action, x.params, x.reason, x.refused); } }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let data = Arc::new(GameData::load(&GameData::locate()).unwrap_or_else(|e| { eprintln!("game data: {e}"); std::process::exit(1) }));
    let only = args.get(1).map(String::as_str);
    match args.first().map(String::as_str) {
        Some("laws") => laws(&data, only),
        Some("talks") => talks(&data, only),
        Some("press") => press(&data, only),
        Some("cabinet") => cabinet(&data, only),
        _ => { eprintln!("voice laws|talks|press|cabinet [one case]"); std::process::exit(2) }
    }
}
