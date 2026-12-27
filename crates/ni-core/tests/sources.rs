use std::{path::Path, process::Command};

#[test]
fn every_data_file_names_its_source() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new("python3").arg("-I").arg(root.join("tools/sources_check.py")).output().expect("python3 is needed to check data/SOURCES.md");
    let (said, wrong) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    println!("{said}");
    assert!(out.status.success(), "data/SOURCES.md does not cover the data files:\n{said}{wrong}");
}
