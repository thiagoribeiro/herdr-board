//! The rare rules of a coordinator as topics of `coordinator help` (`coordinator.rulesMode`,
//! docs/coordinator-economy.md#rules-by-operation): with `profile` its rules file holds one line that names them instead
//! of their text; with `full` they are in it as ever. Their text is written once (here and rules_followup.rs).
use super::co::Co;
use crate::json::text;

/// Starts with the words `help batch` looks a line up by.
pub const BATCH: &str = "Several operations: board batch delegate|approve|stop|retry|review|fix|archive|restore <ids ...> --request-id <this requestId plus an operation suffix> --json. Receipts distinguish accepted work from completion; inspect per-item errors. Reusing the same id reuses the receipt. Do not repeat an uncertain outcome with a new id without inspecting current state. Single-task commands work too.";
/// Each topic of `coordinator help`: its name, the start of the reference line it is, and when it is wanted.
pub static TOPICS: [(&str, &str, &str); 2] = [
    ("batch", "- Several operations:", "several operations at once, receipts"),
    ("followup", "A request that continues", "a request that continues earlier work"),
];
/// `coordinator.rulesMode` is `profile` for this coordinator.
pub fn profile(co: &Co) -> bool { super::context::setting(co, "coordinator.rulesMode").is_some_and(|v| text(&v) == "profile") }
/// What stands in the rules for the topics that are not in them.
pub fn pointer(co: &Co) -> String {
    let list = TOPICS.iter().map(|(n, _, why)| format!("board coordinator help {n}{} ({why})", co.flag())).collect::<Vec<_>>().join(" and ");
    format!("Rare rules on demand: {list}: read the one you need before acting.")
}
