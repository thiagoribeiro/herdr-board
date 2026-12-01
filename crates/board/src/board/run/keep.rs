//! The board kept open during the session (`board.keepOpen`, docs/open-at-start.md): a board the keeper has seen
//! running, that crashed or whose tab was closed, is opened again through ensure-open's own step, so it never opens a
//! second one and never takes the keyboard. Closed with its own close key, it stays closed until a board opens again.
//! Repeated failures back off, up to five minutes between tries.
use super::ensure::ensure;
use super::place::{closed_file, running};
use crate::herdr::cli::session_name;
use crate::json::*;
use crate::store::{marks::due, settings::lookup::setting};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// Per herdr: a board was seen running; reopenings tried since it was last up a while; looks in a row it was up.
#[derive(Default)]
struct Seen { seen: bool, tries: u32, up: u32 }
static SEEN: LazyLock<Mutex<HashMap<String, Seen>>> = LazyLock::new(Default::default);
/// Looks in a row a board is up before its failed reopenings are forgotten.
const SETTLED: u32 = 20;

/// The wait before the next reopening, after `tries` of them: 5 s, doubled each time, five minutes at most.
pub fn wait(tries: u32) -> i64 { (5000i64 << tries.min(6)).min(300_000) }

/// One look, from the keeper. A board never seen this session is left to herdr's start (ensure-open), so
/// `board.focusOnStartup` keeps its say there.
pub fn keep(socket: &str) {
    if setting("board.keepOpen", None) != json!(true) || closed_file(socket).exists() { return; }
    let mut all = SEEN.lock().unwrap();
    let k = all.entry(socket.to_string()).or_default();
    if running(socket).is_some() {
        k.seen = true; k.up += 1;
        if k.up >= SETTLED { k.tries = 0; }
        return;
    }
    k.up = 0;
    if !k.seen || !due(&format!("board-keep-{}", session_name(socket)), wait(k.tries)) { return; }
    k.tries = k.tries.saturating_add(1);
    drop(all);
    ensure(socket, false);
}
