//! Polityka wewnętrzna: ustroje, partie, parlament, ustawy, wybory, rząd, filary władzy.
pub mod laws;
pub use laws::{describe_ops, law_catalog, law_schema, parse_op};
use ni_core::prelude::*;
pub struct PoliticsSystem;
impl System for PoliticsSystem { fn id(&self) -> &'static str { "politics" } }
