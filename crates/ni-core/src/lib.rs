//! Rdzeń National Interest: model świata, księga, kontrakt systemów, silnik.
pub mod data;
pub mod engine;
pub mod explain;
pub mod genesis;
pub mod ids;
pub mod laws;
pub mod ledger;
pub mod model;
pub mod rng;
pub mod system;
pub use rayon;
pub use serde_json;
pub mod prelude {
    pub use crate::{args, data::*, engine::*, ids::*, laws::*, ledger::*, model::*, rng::*, system::*};
    pub use serde_json::{Value, json};
}
