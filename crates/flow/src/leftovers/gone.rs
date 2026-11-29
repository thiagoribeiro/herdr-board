//! Drops from a shown task what its line says still runs but no longer does: each "Still running, end it yourself"
//! sentence in `msg` (and `stillRunning`) names processes as they were when the clean-up or archive looked, and they end
//! by themselves later. Checked each time the line is shown, so nothing new is saved.
use super::ends::STILL;
use crate::json::*;

/// Does a process in words (`node …/x.js (pid 812), in /srv`) still run? Words that name no pid stay.
fn runs(w: &str) -> bool {
    let pid = w.find("(pid ").and_then(|i| w[i + 5..].split(')').next()?.parse().ok());
    pid.map_or(true, crate::herdr::procs::running)
}

/// `msg` with every "Still running" sentence naming only what still runs, and gone when none is left. None: no change.
fn said_now(msg: &str) -> Option<String> {
    let (mut out, mut rest, mut changed) = (String::new(), msg, false);
    while let Some(at) = rest.find(STILL) {
        let tail = &rest[at + STILL.len()..];
        let end = tail.find(". ").map_or(tail.len(), |i| i + 1);
        let named: Vec<&str> = tail[..end].trim_end_matches('.').split("; ").collect();
        let left: Vec<&str> = named.iter().copied().filter(|w| runs(w)).collect();
        out.push_str(&rest[..at]);
        if left.len() == named.len() { out.push_str(&rest[at..at + STILL.len() + end]); }
        else if left.is_empty() { out.truncate(out.trim_end().len()); changed = true; }
        else { out.push_str(&format!("{STILL}{}.", left.join("; "))); changed = true; }
        rest = &tail[end..];
    }
    out.push_str(rest);
    changed.then(|| out.trim().to_string())
}

/// Keep, of what `stillRunning` and the sentences in `msg` name, only what still runs.
pub fn drop_gone(t: &mut Obj) {
    if !t.s("msg").contains(STILL) && !t.b("stillRunning") { return; }
    let named = strings(t.at("stillRunning"));
    let left: Vec<String> = named.iter().filter(|w| runs(w)).cloned().collect();
    if left.is_empty() { t.del("stillRunning"); } else if left.len() < named.len() { t.put("stillRunning", left); }
    if let Some(m) = said_now(t.s("msg")) { t.put("msg", m); }
}
