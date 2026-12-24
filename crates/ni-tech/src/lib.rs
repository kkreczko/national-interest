use ni_core::prelude::*;

pub struct TechSystem;

impl System for TechSystem {
    fn id(&self) -> &'static str { "tech" }
}
