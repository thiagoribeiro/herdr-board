//! The rare rules of a coordinator as topics of `coordinator help` (`coordinator.rulesMode`,
//! docs/coordinator-economy.md#rules-by-operation): with `profile` its rules file holds one line that names them instead
//! of their text; with `full` they are in it as ever. Their text is written once (here and rules_followup.rs).
use super::co::Co;
use crate::json::text;
use crate::store::settings::coord::Coord;
use crate::store::settings::lookup::{lookup, Scope};
use crate::store::settings::places::yours;

/// Starts with the words `help batch` looks a line up by.
pub const BATCH: &str = "Several operations: board batch delegate|approve|stop|retry|review|fix|archive|restore <ids ...> --request-id <this requestId plus an operation suffix> --json. Receipts distinguish accepted work from completion; inspect per-item errors. Reusing the same id reuses the receipt. Do not repeat an uncertain outcome with a new id without inspecting current state. Single-task commands work too.";
/// `coordinator.rulesMode` is `profile` for this coordinator.
pub fn profile(co: &Co) -> bool {
    lookup("coordinator.rulesMode", &Scope::coord(Coord::of(&co.settings_key())), &yours()).map(|f| text(&f.value) == "profile").unwrap_or(false)
}
/// What stands in the rules for the topics that are not in them.
pub fn pointer(co: &Co) -> String {
    format!("Rare rules on demand: board coordinator help batch{me} (several operations at once, receipts) and board coordinator help followup{me} (a request that continues earlier work): read the one you need before acting.", me = co.flag())
}
