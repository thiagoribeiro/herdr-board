//! One decision per contextual key: what yes, send back, stop, archive, pin, the call key and autopilot do for the
//! selected row right now, as an `Act`. The key itself (answer.rs), the hint line, the ? menu and the web board all read
//! it, with its words and the command that does the same (`fill`, from the key's `cli` in keys.rs).
use super::actions::{attempt_sel, running};
use super::coords::Target;
use crate::board::keys::{cli, K};
use crate::board::state::State;
use crate::json::*;
use crate::shown::states::{failed_review, failure_for, in_review, is_agent, stuck_finishing};

/// How yes takes the work as it is: stopped at a limit or without a summary (`reviewer`: its reviewer stopped), a chat
/// that ends, or a turn the board missed the end of.
#[derive(Clone, Debug, PartialEq)]
pub enum Fin { AsIs { reviewer: bool }, Chat, Stuck }
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Pick(String), Merge { anyway: bool, again: bool }, Behind(String), Permission, Finish(Fin), Again { asks: bool }, Plan,
    CarryOn { reviewer: bool }, Continue, Fix { sent: bool }, Retry, Review, Needs(String),
    PutBack, Stop, Remove, CoordStop(Target), Archive, Restore, ArchiveProject, RestoreProject,
    Pin, Unpin, PinPlace(&'static str), UnpinPlace(&'static str), HangUp, CallOff, Call, PilotOn(Target), PilotOff(Target),
}

/// What key `k` does for the row `r` (None: a heading or nothing) right now; None where it does nothing of its own.
pub fn resolve(s: &State, k: K, r: Option<&Obj>) -> Option<Act> {
    match (k, r) {
        (K::Yes, Some(r)) => yes(s, r),
        (K::SendBack, Some(r)) => send_back(r),
        (K::Stop, Some(r)) => Some(if !running(r) { Act::Remove } else if r.s("stage") == "progress" { Act::PutBack } else { Act::Stop }),
        (K::Stop, None) => super::pilot::keyed(s).map(Act::CoordStop),
        (K::Archive, Some(r)) => Some(if r.b("archivedAt") { Act::Restore } else { Act::Archive }),
        (K::Archive, None) => match super::archive_project::says(s) { "" => None, "archive" => Some(Act::ArchiveProject), _ => Some(Act::RestoreProject) },
        (K::Pin, Some(r)) => (!r.b("archivedAt")).then(|| if r.b("pinned") { Act::Unpin } else { Act::Pin }),
        (K::Pin, None) => super::pinned::place(&s.sel).filter(|_| !s.archive_view).map(|(_, repo)| {
            let what = if repo.is_empty() { "machine" } else { "project" };
            if super::pinned::head_pinned(s, &s.sel) { Act::UnpinPlace(what) } else { Act::PinPlace(what) }
        }),
        (K::Call, _) => Some(if s.data.call.is_some() { Act::HangUp } else if !crate::voice::calls_on() { Act::CallOff } else { Act::Call }),
        (K::Pilot, None) => super::pilot::keyed(s).map(|t| { let v = super::pilot::view(s, &t); if v.b("on") && !["needs you", "could not start"].contains(&v.s("state")) { Act::PilotOff(t) } else { Act::PilotOn(t) } }),
        _ => None,
    }
}
/// Yes: whatever the task waits for. A merge cannot be undone, so that one asks first (answer.rs).
fn yes(s: &State, r: &Obj) -> Option<Act> {
    let st = |x: &str| r.s("stage") == x;
    if r.b("archivedAt") { return None; }
    if st("pick") { return Some(Act::Pick(attempt_sel(s, r))); }
    if st("approval") && r.s("state") == "blocked" {
        if r.b("syncBlocked") { return Some(Act::Behind(r.at("syncBlocked").t("why"))); }
        // GitHub's checks failed on what would merge (land/checks.rs): a yes is a merge anyway.
        return Some(Act::Merge { anyway: failed_review(r) || crate::land::checks::failed_on(r).is_some(), again: !in_review(r) && !failed_review(r) });
    }
    // A plan that waits for your yes (it asks as a permission too): the build starts.
    if st("plan") && r.s("state") == "blocked" { return Some(Act::Plan); }
    if is_agent(r) && r.s("state") == "blocked" && r.s("kind") == "permission" { return Some(Act::Permission); }
    if st("asks") && r.s("kind") != "auth" && crate::chat_only::is_chat(r) { return Some(Act::Finish(Fin::Chat)); }
    if st("stopped") && r.b("limitStop") { return Some(Act::Finish(Fin::AsIs { reviewer: r.at("limitStop").s("role") == "reviewer" })); }
    if st("nosummary") { return Some(Act::Finish(Fin::AsIs { reviewer: false })); }
    if stuck_finishing(r) { return Some(Act::Finish(Fin::Stuck)); }
    if st("failed") || (st("asks") && r.s("kind") == "auth") { return Some(Act::Again { asks: !st("failed") }); }
    None
}
/// Send back: whatever went wrong (a failed step, a conflict, an error, the review) goes to the task's agent to fix.
fn send_back(r: &Obj) -> Option<Act> {
    if r.b("archivedAt") { return None; }
    if r.s("stage") == "stopped" && r.b("limitStop") { return Some(Act::CarryOn { reviewer: r.at("limitStop").s("role") == "reviewer" }); }
    let failure = failure_for(r);
    if let Some(f) = &failure { if !f.b("agentCanFix") && !(r.s("stage") == "failed" && r.at("failure").b("auth")) { return Some(Act::Needs(f.t("next"))); } }
    let review = r.at("review");
    if failure.is_none() && r.s("state") != "error" && !(review.b("text") && crate::gate::sendable(review)) { return None; }
    Some(match &failure {
        Some(f) if f.b("agentCanFix") => Act::Fix { sent: f.b("sentAt") && r.s("state") == "working" },
        _ if r.s("state") == "error" => if r.s("stage") == "nosummary" { Act::Continue } else { Act::Retry },
        _ => Act::Review,
    })
}
impl Act {
    /// Its key, and its case among the key's `cli` pairs (None: no command does it, or it is no action).
    pub fn case(&self) -> (K, Option<&'static str>) {
        use Act::*;
        match self {
            Pick(_) => (K::Yes, Some("pick")), Merge { anyway, .. } => (K::Yes, Some(if *anyway { "mergeAnyway" } else { "merge" })), Behind(_) | Again { .. } => (K::Yes, None),
            Permission => (K::Yes, Some("permission")), Finish(_) => (K::Yes, Some("finish")), Plan => (K::Yes, Some("plan")),
            CarryOn { .. } => (K::SendBack, Some("carryOn")), Continue | Retry => (K::SendBack, Some("retry")), Fix { .. } => (K::SendBack, Some("fix")), Review => (K::SendBack, Some("review")), Needs(_) => (K::SendBack, None),
            PutBack => (K::Stop, Some("putBack")), Stop => (K::Stop, Some("stop")), Remove => (K::Stop, Some("remove")), CoordStop(_) => (K::Stop, Some("coordinator")),
            Archive => (K::Archive, Some("archive")), Restore => (K::Archive, Some("restore")), ArchiveProject => (K::Archive, Some("project")), RestoreProject => (K::Archive, Some("projectRestore")),
            Pin => (K::Pin, Some("pin")), Unpin => (K::Pin, Some("unpin")), PinPlace(_) => (K::Pin, Some("place")), UnpinPlace(_) => (K::Pin, Some("unplace")),
            HangUp => (K::Call, Some("hangUp")), CallOff | Call => (K::Call, None), PilotOn(_) => (K::Pilot, Some("on")), PilotOff(_) => (K::Pilot, Some("off")),
        }
    }
    /// It does something here: a line in the ? menu. Behind main and "needs you first" only say why not (the key does).
    pub fn listed(&self) -> bool { !matches!(self, Act::Behind(_) | Act::Needs(_)) }
    /// On the hint line too: not a failure already sent while its agent works on it, nor a reviewer's work as it is.
    pub fn shown(&self) -> bool { self.listed() && !matches!(self, Act::Fix { sent: true } | Act::Finish(Fin::AsIs { reviewer: true })) }
    /// Its words on the hint line ("this task's agent" becomes "the agent" after the first hint that names it).
    pub fn hint(&self) -> String {
        use Act::*;
        match self {
            Pick(l) => format!("keep attempt {l}"),
            Merge { again: true, .. } => "retry the merge".into(), Merge { anyway: true, .. } => "merge this task anyway".into(), Merge { .. } => "approve and merge this task".into(),
            Permission => "say yes to this task's agent".into(),
            Finish(Fin::AsIs { .. }) => "use its work as it is".into(), Finish(Fin::Chat) => "end the chat, as it is".into(), Finish(Fin::Stuck) => "finish with what its agent said last".into(),
            Again { asks: true } => "tell this task's agent to try again".into(), Again { .. } => crate::board::keys::hint(K::Yes, None).1,
            Plan => "approve this task's plan".into(),
            CarryOn { reviewer: true } => "carry on with this task".into(), CarryOn { .. } | Continue => "tell this task's agent to continue".into(),
            Fix { .. } | Retry => crate::board::keys::hint(K::SendBack, None).1, Review => "send the review to this task's agent".into(),
            Behind(why) => format!("behind main: {why}"), Needs(why) => why.clone(),
            PutBack => "put it back in to do".into(), _ => self.words(),
        }
    }
    /// Shorter words for a narrow window ("" the same).
    pub fn short(&self) -> String {
        match self { Act::Pick(l) => format!("keep {l}"), Act::Merge { again: false, anyway: true } => "merge anyway".into(), Act::Merge { again: false, .. } => "merge this task".into(), Act::Plan => "approve the plan".into(), Act::Finish(Fin::Chat) => "end the chat".into(), _ => String::new() }
    }
    /// Its line in the ? menu.
    pub fn words(&self) -> String {
        use Act::*;
        match self {
            PutBack => "put this task back in to do".into(), Stop => "stop this task's agent".into(), Remove => "remove this task".into(), CoordStop(t) => format!("stop {}", t.name),
            Archive => "archive this task".into(), Restore => "restore this task".into(),
            ArchiveProject => "archive this project with its tasks (after a yes when one works, waits or is to do)".into(), RestoreProject => "restore this project, with its tasks as they were".into(),
            Pin => "pin this task: a mark on its row, and under Pinned".into(), Unpin => "unpin this task".into(),
            PinPlace(w) => format!("pin this {w}: a mark on its row, and under Pinned"), UnpinPlace(w) => format!("unpin this {w}"),
            HangUp => "hang up the call".into(), CallOff => "voice calls are off (voice.calls)".into(), Call => "a voice call with whoever the chat talks to".into(),
            PilotOn(t) => format!("turn on {}'s autopilot", t.name), PilotOff(t) => format!("turn off {}'s autopilot", t.name),
            _ if self.case().0 == K::Yes => format!("yes: {}", self.hint()),
            _ => format!("send it back: {}", self.hint()),
        }
    }
}

/// The command that does what key `k` does in `case`, filled from the selected row, or None where none does it from
/// here: another machine's task only through the verbs its door takes (remote/act.rs) and pin; a coordinator, a call
/// and a listing only here.
pub fn fill(s: &State, k: K, case: &str, r: Option<&Obj>) -> Option<String> {
    let t = cli(k, case)?;
    let verb = t.split(' ').next().unwrap_or_default();
    let head = super::pinned::place(&s.sel);
    let host = r.map(|r| r.t("host")).or_else(|| head.as_ref().map(|h| h.0.clone())).unwrap_or_default();
    let on = |h: &str| if h.is_empty() { String::new() } else { format!(" --on {h}") };
    if ["voice", "list"].contains(&verb) && !host.is_empty() { return None; }
    let mut out = t.to_string();
    if out.contains("<id>") {
        let r = r?;
        let far = crate::remote::act::ACTIONS.iter().any(|(c, _)| *c == verb) || ["pin", "unpin"].contains(&verb);
        out = out.replace("<id>", &if host.is_empty() { r.t("id") } else if far { format!("{host}:{}", r.s("rid")) } else { return None });
    }
    if out.contains("<letter>") { out = out.replace("<letter>", &attempt_sel(s, r?)); }
    if out.contains("<repo>") { let (h, repo) = super::archive_project::heading_repo(s)?; out = out.replace("<repo>", &format!("{repo}{}", on(&h))); }
    if out.contains("<place>") {
        let (h, repo) = head?;
        out = out.replace("<place>", &if !repo.is_empty() { format!("{repo}{}", on(&h)) } else if h.is_empty() { crate::remote::check::hostname() } else { h });
    }
    if out.contains("<coord>") {
        let c = super::pilot::keyed(s).filter(|c| c.host.is_empty())?;
        let flag = match c.to.as_str() { "" => String::new(), "machine" => "--machine".into(), p => format!("--project {}", p.strip_prefix("project:")?) };
        out = out.replace("<coord>", &flag);
    }
    Some(format!("herdr-cooker {}", out.split_whitespace().collect::<Vec<_>>().join(" ")))
}
