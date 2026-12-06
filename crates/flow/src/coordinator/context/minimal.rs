//! The context block made for the model (`coordinator.contextMode` minimal and delta): the tasks as the board shows them
//! now, as `task_status::projection`, with nothing that changes by itself between two messages, within a size budget.
use crate::json::*;
/// Bytes the task snapshots may take in the model's context; a conservative bound for tokens (a token is never under a byte).
const TASKS_BYTES: usize = 24000;
/// What a task keeps when the budget is spent: who it is, where it stands and whether its agent is reachable.
const IDENTITY: [&str; 7] = ["id", "title", "stage", "state", "owner", "availability", "missing"];
/// The tasks are read once, from what the board shows of them now (the ids kept at enqueue, or the snapshots an older
/// version kept: saved tasks know nothing of their agents; one that is gone is marked `missing`), the memory's content and the budget stay as they are. The
/// selected task is whole wherever it stands; the others stay whole while they fit `TASKS_BYTES`, then shrink to
/// `IDENTITY`: none is dropped, no text is cut.
pub fn view(ctx: &mut Value) {
    let selected = ctx.t("selectedTask");
    let o = ctx.as_object_mut().unwrap();
    for k in ["capturedAt", "contextTokens"] { o.remove(k); }
    if let Some(m) = o.get_mut("memory") { let content = m["content"].take(); if content.is_object() { *m = content; } }
    if let Some(b) = o.get_mut("sharedBudget").and_then(Value::as_object_mut) { b.remove("observedAt"); }
    let Some(tasks) = o.get_mut("tasks").and_then(Value::as_array_mut) else { return };
    let ids: Vec<String> = tasks.iter().map(|t| t.t("id")).filter(|id| crate::store::tasks::find(id).is_ok()).collect();
    let mut live = if ids.is_empty() { vec![] } else { crate::task_status::status(&ids, true, "").unwrap_or_default() };
    // A task that is gone by now stays in its place, said to be missing, and whatever was kept of it.
    for t in tasks.iter_mut() {
        match live.iter_mut().find(|l| l.s("id") == t.s("id")) { Some(l) => *t = l.take(), None => t["missing"] = json!(true) }
    }
    let (mut used, mut over) = (0, false);
    for t in tasks {
        let chosen = t.s("id") == selected;
        *t = Value::Object(crate::task_status::projection(t.as_object_mut().map(std::mem::take).unwrap_or_default(), chosen));
        let mut size = t.to_string().len();
        over |= !chosen && used + size > TASKS_BYTES;
        if over && !chosen { t.as_object_mut().unwrap().retain(|k, _| IDENTITY.contains(&k.as_str())); size = t.to_string().len(); }
        used += size;
    }
}
