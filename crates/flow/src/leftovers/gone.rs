//! Drops from a shown task what its line says still runs but no longer does: the "Still running, end it yourself"
//! sentence (and `stillRunning`) names processes as they were when the clean-up or archive looked, and they end by
//! themselves later. Checked each time the line is shown, so nothing new is saved.
use super::ends::Ended;
use crate::json::*;

/// The pid in a process in words (`node …/x.js (pid 812), in /srv`). None: the words name no pid, so it stays.
fn pid_of(w: &str) -> Option<i64> {
    let from = w.find("(pid ")? + 5;
    w[from..].split(')').next()?.parse().ok()
}

/// Keep, of what `stillRunning` names, only what still runs; the sentence in `msg` follows, and goes when none is left.
pub fn drop_gone(t: &mut Obj) {
    let left = strings(t.at("stillRunning"));
    let alive: Vec<String> = left.iter().filter(|w| pid_of(w).map_or(true, crate::herdr::procs::running)).cloned().collect();
    if alive.len() == left.len() { return; }
    let said = |v: &[String]| Ended { ended: vec![], left: v.to_vec() }.said();
    let (old, new) = (said(&left), said(&alive));
    let msg = t.t("msg");
    t.put("msg", if new.is_empty() { msg.replace(&format!(" {old}"), "").replace(&old, "").trim().to_string() } else { msg.replace(&old, &new) });
    if alive.is_empty() { t.del("stillRunning"); } else { t.put("stillRunning", alive); }
}
