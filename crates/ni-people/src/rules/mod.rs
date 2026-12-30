mod person;
pub use person::*;
use ni_core::prelude::*;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Rules {
    pub make: MakeRules,
    pub seats: SeatsRules,
    pub territory: TerritoryRules,
}

pub fn rules(d: &GameData) -> &'static Rules { d.table(Rules::load) }

fn read<T: DeserializeOwned>(d: &GameData, file: &str) -> T {
    let path = format!("people/rules/{file}.json");
    let mut v = d.extra(&path).unwrap_or_else(|| panic!("missing or broken file data/{path}"));
    if let Some(o) = v.as_object_mut() { o.remove("sources"); }
    serde_json::from_value(v).unwrap_or_else(|e| panic!("data/{path} does not hold every rule: {e}"))
}

fn exact<'a, T>(what: &str, table: &BTreeMap<String, T>, keys: impl IntoIterator<Item = &'a str>) {
    let (have, want): (Vec<&str>, Vec<&str>) = (table.keys().map(String::as_str).collect(), keys.into_iter().collect::<std::collections::BTreeSet<_>>().into_iter().collect());
    assert!(have == want, "data/people/rules: {what} holds {have:?} and the game asks for {want:?}");
}

impl Rules {
    pub fn load(d: &GameData) -> Rules {
        let person: PersonFile = read(d, "person");
        let r = Rules { make: person.make, seats: person.seats, territory: person.territory };
        r.check();
        r
    }
    fn check(&self) {
        exact("make.traits", &self.make.traits, crate::make::ROLES.map(crate::make::role_id));
        exact("make.views", &self.make.views, crate::make::ROLES.map(crate::make::role_id));
        exact("make.secrets", &self.make.secrets, crate::make::secret_keys());
    }
}
