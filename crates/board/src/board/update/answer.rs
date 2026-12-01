//! What the contextual keys do to the selected task, as resolve.rs decides it: yes, send back, stop (or remove),
//! archive (or restore), pin, and keeping one of several attempts. Each records what to do as a job (job.rs); a merge,
//! a removal and a pick ask first.
use super::actions::{act, far, name};
use super::ask::{confirm, merge_mark};
use super::keys::read_only;
use super::resolve::{resolve, Act};
use super::Effect;
use crate::attempts::words::{agent_word, standing_of};
use crate::board::job::Job;
use crate::board::keys::{key_name, K};
use crate::board::state::{State, Valid};
use crate::board::tags::{name_say, number_tag};
use crate::json::*;
use crate::shown::ink::Ink;
use crate::shown::states::failed_review;
use crate::shown::words::{clean, pr_number};

/// "Yes": whatever the selected task waits for.
pub fn yes(s: &mut State, r: &Obj, fx: &mut Vec<Effect>) {
    let id = r.t("id");
    let simple = |s: &mut State, action: &str, local: Job, fx: &mut Vec<Effect>| act(s, r, action, json!({}), local, fx);
    match resolve(s, K::Yes, Some(r)) {
        None if r.b("archivedAt") => s.flash(read_only(), Ink::Yellow),
        None => s.flash("Nothing here waits for a yes.", Ink::Muted),
        Some(Act::Pick(_)) => pick_selected(s, r),
        Some(Act::Behind(why)) => s.flash(format!("Behind main, so it cannot be approved yet: {why}. The board keeps trying to bring it up to date."), Ink::Yellow),
        Some(Act::Merge { anyway, .. }) => merge(s, r, anyway),
        Some(Act::Permission | Act::Plan) => simple(s, "approve", Job::Approve { id, seen: None, anyway: false }, fx),
        // A chat that ends, work stopped at a limit or without a summary, a turn's end missed: taken as it is.
        Some(Act::Finish(_)) => simple(s, "finish", Job::FinishAnyway { id }, fx),
        // Something went wrong: the same step again, as it stands.
        Some(_) => simple(s, "again", Job::Retry { id }, fx),
    }
}
/// The merge, after a yes to the question: a merge cannot be undone.
fn merge(s: &mut State, r: &Obj, anyway: bool) {
    let id = r.t("id");
    let bad_review = failed_review(r);
    let tally = if bad_review { crate::status_words::review_tally(r) } else { String::new() };
    let checks = crate::land::checks::failed_on(r);
    let onto = if r.b("host") { format!("{} on {}", if r.at("snap").b("landsOn") { r.at("snap").t("landsOn") } else { "its main branch".into() }, clean(r.s("host"))) } else if r.at("snap").b("landsOn") { r.at("snap").t("landsOn") } else { "main".into() };
    let tag = number_tag(r, &s.data.keys, &s.scope, true);
    let what = [tag, format!("\"{}\"", clean(if r.b("title") { r.s("title") } else { r.s("id") }))].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
    let pr = pr_number(r);
    let seen = (r.at("pr").clone(), r.at("reviewedHead").clone());
    let job = if r.b("host") { far(s, r, "approve", json!({ "seen": [seen.0, seen.1], "anyway": anyway }), false) } else { Job::Approve { id: id.clone(), seen: Some(seen), anyway } };
    let mark = merge_mark(s, &id);
    let detail = format!("{}{}A merge cannot be undone.", if bad_review { format!("Its last review failed{}. ", if tally.is_empty() { String::new() } else { format!(": {tally}") }) } else { String::new() }, checks.map(|c| format!("{}. ", crate::text::capital(&c))).unwrap_or_default());
    confirm(s, format!("Merge {what}{} into {onto}?", if pr.is_empty() { String::new() } else { format!(" ({pr})") }), job, Valid::Mark(id, mark),
        vec![("sayYes", if anyway { "merge anyway" } else { "merge" }.into()), ("sayNo", "do not merge".into())], detail, true);
}
/// "Send it back": whatever went wrong goes to the task's agent to fix; a task stopped at a limit carries on.
pub fn send_back(s: &mut State, r: &Obj, fx: &mut Vec<Effect>) {
    let id = r.t("id");
    let (action, local) = match resolve(s, K::SendBack, Some(r)) {
        None if r.b("archivedAt") => return s.flash(read_only(), Ink::Yellow),
        None => return s.flash("Nothing to send back here.", Ink::Muted),
        Some(Act::Needs(next)) => return s.flash(format!("This needs you first. {next}"), Ink::Yellow),
        Some(Act::CarryOn { .. }) => ("retry", Job::CarryOn { id }),
        Some(Act::Fix { .. }) => ("fix", Job::SendFailure { id }),
        Some(Act::Review) => ("review", Job::SendReview { id }),
        Some(_) => ("retry", Job::SendError { id }),
    };
    act(s, r, action, json!({}), local, fx);
}
/// Stop the agent while one runs (a task of your own goes back to to do). On a task with none running the same key
/// asks to remove the task; a stop never goes on to that question by itself.
pub fn stop(s: &mut State, r: &Obj, fx: &mut Vec<Effect>) {
    if resolve(s, K::Stop, Some(r)) == Some(Act::Remove) { return remove(s, r); }
    let said = format!("Stopped {}.", name(s, r));
    act(s, r, "stop", json!({}), Job::Stop { id: r.t("id"), said }, fx);
}
/// The question shows the whole title and what is really lost.
pub fn remove(s: &mut State, r: &Obj) {
    let tree = r.at("snap").t("tree");
    let lost = format!("This cannot be undone. The task goes, with its description{} and what its agent said{}. {}{}",
        if r.b("review") || r.b("reviewRound") { ", its reviews" } else { "" }, if super::actions::running(r) { "; its agent is stopped" } else { "" },
        if tree.is_empty() { "It has no worktree.".to_string() } else { format!("Its worktree {tree} goes too; work in it that is not saved or not merged is kept.") },
        if r.b("archivedAt") { String::new() } else { format!(" {} only archives it.", key_name("archive")) });
    let n = name_say(r, &s.data.keys, &s.scope, usize::MAX);
    let job = if r.b("host") { far(s, r, "clear", json!({}), false) } else { Job::Clear { id: r.t("id"), name: name(s, r) } };
    confirm(s, format!("Remove {n}?"), job, Valid::Always, vec![("sayYes", "remove".into()), ("sayNo", "keep".into())], lost, true);
}
pub fn archive_selected(s: &mut State, r: &Obj, fx: &mut Vec<Effect>) {
    let archiving = resolve(s, K::Archive, Some(r)) == Some(Act::Archive);
    s.full = false;
    let n = name(s, r);
    let said = if archiving { format!("Archived {n}. {} undoes it; {} shows the archive.", key_name("undo"), key_name("archiveView")) } else { format!("Restored {n}.") };
    let local = if archiving { Job::Archive { id: r.t("id"), said } } else { Job::Restore { id: r.t("id"), said } };
    act(s, r, if archiving { "archive" } else { "restore" }, json!({}), local, fx);
}
pub fn pin(s: &mut State, r: &Obj, fx: &mut Vec<Effect>) {
    if resolve(s, K::Pin, Some(r)).is_none() { return s.flash(read_only(), Ink::Yellow); }
    let n = name(s, r);
    act(s, r, "pin", json!({}), Job::Pin { id: r.t("id"), name: n, key: key_name("pin") }, fx);
}
/// Your pick. It asks first: the other attempts' tabs close with it.
pub fn pick_selected(s: &mut State, r: &Obj) {
    let Some(c) = super::actions::attempt_now(s, r) else { return s.flash("This task has no attempts.", Ink::Muted) };
    let letter = c.t("letter");
    if standing_of(&c, s.now) != "passed" { return s.flash(format!("Attempt {letter} did not pass the check, so it cannot be kept. Move to one that passed."), Ink::Yellow); }
    let job = if r.b("host") { far(s, r, "pick", json!({ "letter": letter }), false) } else { Job::Pick { id: r.t("id"), letter: letter.clone() } };
    let tag = number_tag(r, &s.data.keys, &s.scope, true);
    confirm(s, format!("Keep attempt {letter} ({}) of {tag} \"{}\"?", agent_word(&c), clean(if r.b("title") { r.s("title") } else { r.s("id") })), job, Valid::Always,
        vec![("sayYes", format!("keep {letter}")), ("sayNo", "not yet".into())], "Only this one is reviewed, pushed and merged. The other attempts' tabs close; their worktrees stay until the task is done.".into(), false);
}
