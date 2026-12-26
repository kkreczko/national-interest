use ni_core::prelude::*;
use std::{collections::BTreeSet, fs, os::unix::fs::symlink, path::Path, process::Command as Process, sync::Arc};

const ASK: &str = "NI_TABLES_START";

fn data(start: i32) -> Arc<GameData> { Arc::new(GameData::load_start(&GameData::locate(), start).unwrap()) }
fn world(start: i32) -> String {
    let mut e = ni_server::new_engine(data(start), 1, "en");
    e.step_month(&[]);
    format!("{start} is {:016x}", e.fingerprint())
}
fn owners(d: &GameData, id: &str) -> BTreeSet<String> { ni_tech::stat(d).find(id).unwrap().holders.iter().map(|(c, _)| d.countries[c.i()].iso3.clone()).collect() }

#[test]
fn tables_of_one_start_do_not_leak_into_another() {
    let book: Value = serde_json::from_str(&fs::read_to_string(GameData::locate().join("tech/breakthroughs.json")).unwrap()).unwrap();
    let entry = |id: &str| book.as_array().unwrap().iter().find(|x| x["id"] == id).unwrap().clone();
    let starts: Vec<Arc<GameData>> = [2000, 2027, 2008].map(data).into();
    for d in &starts { ni_tech::stat(d); ni_climate::stat(d); }
    for d in &starts {
        let written = |id: &str| -> BTreeSet<String> { entry(id)["holders"].as_object().unwrap().keys().filter(|k| d.find_country(k).is_some()).cloned().collect() };
        for id in ["atomic_bomb", "hydrogen_bomb"] { assert_eq!(owners(d, id), written(id), "{} {id}", d.start); }
        let first = ni_tech::stat(d).find("moon_landing").unwrap().first.map(|c| d.countries[c.i()].iso3.as_str());
        assert_eq!(first, entry("moon_landing")["first"].as_str(), "{}: first on the Moon", d.start);
        for (r, z) in d.regions.iter().zip(&ni_climate::stat(d).zones) { assert_eq!(z.arable, r.arable, "{}: farmland of {}", d.start, r.id); }
    }
    let land = |d: &GameData| ni_climate::stat(d).zones[d.find_region("SRB-VO").unwrap().i()].arable;
    assert_ne!(land(&starts[0]), land(&starts[1]), "the test needs a region that differs between the starts");
    assert!(std::ptr::eq(ni_tech::stat(&starts[0]), ni_tech::stat(&data(2000))), "the same data are read once");
}

#[test]
fn a_scenario_folder_with_its_own_plagues_gets_them() {
    let (base, root) = (GameData::locate().canonicalize().unwrap(), Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tables-{}", std::process::id())));
    let era = root.join("scenarios/2014");
    fs::create_dir_all(era.join("society")).unwrap();
    let link = |from: &Path, to: &Path, not: &str| for x in fs::read_dir(from).unwrap().flatten().filter(|x| x.file_name() != not) { symlink(x.path(), to.join(x.file_name())).unwrap(); };
    link(&base, &root, "scenarios");
    link(&base.join("scenarios/2014"), &era, "society");
    let all: Value = serde_json::from_str(&fs::read_to_string(base.join("society/plagues.json")).unwrap()).unwrap();
    fs::write(era.join("society/plagues.json"), json!({"templates": {"influenza": all["templates"]["influenza"]}}).to_string()).unwrap();
    let kinds = |root: &Path| -> Vec<String> { ni_society::plague::kinds(&GameData::load_start(root, 2014).unwrap()).0.iter().map(|k| k.id.clone()).collect() };
    let (plain, own) = (kinds(&base), kinds(&root));
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(plain.len(), all["templates"].as_object().unwrap().len());
    assert_eq!(own, ["influenza"]);
}

#[test]
fn a_world_after_another_start_is_the_world_of_a_clean_process() {
    if let Ok(start) = std::env::var(ASK) { println!("{}", world(start.parse().unwrap())); return; }
    let first = world(2000);
    let second = world(2027);
    let clean = Process::new(std::env::current_exe().unwrap()).args(["--exact", "a_world_after_another_start_is_the_world_of_a_clean_process", "--nocapture"]).env(ASK, "2027").output().unwrap();
    let said = String::from_utf8_lossy(&clean.stdout);
    println!("{first}, {second}");
    assert!(said.contains(&second), "a clean process gives another world than {second}:\n{said}");
}
