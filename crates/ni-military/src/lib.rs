use ni_core::prelude::*;

pub struct MilitarySystem;

impl System for MilitarySystem {
    fn id(&self) -> &'static str { "military" }
}
