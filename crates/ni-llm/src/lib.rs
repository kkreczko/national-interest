//! Modele językowe: dostawcy, przydział zadań, limit wydatków, prompty.
//! Świat gry nie zna tego modułu: serwer zamienia odpowiedzi w zwykłe polecenia.
pub mod config;
pub mod hub;
pub mod local;
pub mod prompts;
mod providers;
pub use config::*;
pub use hub::*;
