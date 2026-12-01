//! Who is in a task's active session (flow/pane_owner.rs: active_role), as its card says it: the role (agent, planner,
//! reviewer), the program and its model, worked out once when the task is read (flow/live.rs), never while drawing.
//! Kept on the row as `onIt`: `{ role, program, model }`, the model "" where none is known.
use crate::flow::pane_owner::active_role;
use crate::json::*;
use crate::plan;
use crate::store::settings::values::agent_of;

/// `reviewer_agent`: the reviewer's agent as its setting reads (`codex/gpt-6.1`), asked only for a review with no
/// reviewer that took over. The worker's model is the one its current run said; a reviewer's is never the worker's.
pub fn on_it(t: &Obj, reviewer_agent: impl FnOnce() -> String) -> Value {
    if active_role(t) == "reviewer" {
        let who = agent_of(&if t.b("reviewerOn") { t.t("reviewerOn") } else { reviewer_agent() });
        let program = if t.at("link").at("reviewer").b("kind") { t.at("link").at("reviewer").t("kind") } else { who.kind.clone() };
        let model = if program == who.kind { who.model } else { String::new() };
        return json!({ "role": "reviewer", "program": program, "model": model });
    }
    if plan::planner(t) { let w = t.at("plan").at("writer"); return json!({ "role": "planner", "program": w.t("kind"), "model": w.t("model") }); }
    let on = agent_of(t.s("on"));
    let program = if on.kind.is_empty() { t.t("agent") } else { on.kind.clone() };
    let model = if t.b("model") { t.t("model") } else if on.kind == program { on.model } else { String::new() };
    json!({ "role": "agent", "program": program, "model": model })
}
/// The same on a row, with the reviewer's setting read for the task where it is needed.
pub fn put_on_it(out: &mut Obj, t: &Obj) {
    if !crate::shown::states::is_agent(t) { out.del("onIt"); return; }
    out.put("onIt", on_it(t, || crate::store::settings::lookup::setting_text("reviewer.agent", Some(t))));
}
