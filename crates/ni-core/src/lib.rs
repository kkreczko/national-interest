pub mod bargain;
pub mod calls;
pub mod card;
pub mod data;
pub mod engine;
pub mod explain;
pub mod forms;
pub mod genesis;
pub mod ids;
pub mod laws;
pub mod ledger;
pub mod model;
pub mod rng;
pub mod statute;
pub mod system;
pub mod tail;
pub mod territory;
pub mod treaty;
pub mod why;
pub use rayon;
pub use serde_json;
pub mod prelude {
    pub use crate::{args, calls::{Call, Press, Answer}, card::{FIRST_MONTH, Card, CardAsk, CardPart}, data::*, engine::*, forms::*, ids::*, laws::*, ledger::*, model::*, rng::*, system::*};
    pub use serde_json::{Value, json};
}
