use ni_core::prelude::*;

pub fn read<T: serde::de::DeserializeOwned>(d: &GameData, module: &str) -> T {
    let file = format!("economy/{module}.json");
    serde_json::from_value(d.extra(&file).unwrap_or_else(|| panic!("data/{file} is missing"))).unwrap_or_else(|e| panic!("data/{file}: {e}"))
}
