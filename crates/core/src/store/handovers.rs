//! Hand-overs: one agent taking over from another that could not go on (`worker.fallback`, `reviewer.fallback`;
//! docs/fallback.md). What is kept on the task, who is next on the list, and the words: why it could not go on, and
//! the one line the row, the task panel and the history say (`codex took over from claude: out of allowance until 17:00`).
//!
//! On the task: `handovers` (every hand-over, oldest first: { at, role, from, to, why }), `on` (the agent on it now,
//! once one took over), `tried` (the agents on it since you last stepped in: none is tried twice), `reviewerOn` (the
//! reviewer that took over, for the later rounds of this task).
use super::settings::values::agent_of;
use super::tasks::{one_line, Task};
use crate::clock::now;
use crate::json::*;
use chrono::{Datelike, Duration, Local, Month, NaiveDate, TimeZone, Weekday};
use std::sync::LazyLock;

pub fn handovers(t: &Task) -> Vec<Value> { t.arr("handovers").to_vec() }
pub fn last_handover(t: &Task, role: &str) -> Option<Value> { t.arr("handovers").iter().rev().find(|h| h.s("role") == role).cloned() }
/// Two agents of one program are told apart by their models; otherwise the program's name says who.
fn names(from: &str, to: &str) -> (String, String) {
    let (a, b) = (agent_of(from).kind, agent_of(to).kind);
    if a == b { (from.into(), to.into()) } else { (a, b) }
}
pub fn handover_line(h: &Value) -> String {
    let (from, to) = names(h.s("from"), h.s("to"));
    format!("{to} took over {}from {from}: {}", if h.s("role") == "reviewer" { "the review " } else { "" }, h.s("why"))
}
pub fn log_handover(t: &mut Task, role: &str, from: &str, to: &str, why: &str) -> Value {
    let h = json!({ "at": now(), "role": role, "from": from, "to": to, "why": one_line(why, 200) });
    let mut all = handovers(t);
    all.push(h.clone());
    t.put("handovers", all);
    h
}
/// The agent that is on a task now: the one that took over, else `worker.agent` as it reads (`setting`) when that is
/// still the program on it, else the program alone.
pub fn on_now(t: &Task, setting: &str) -> String {
    if t.b("on") { return t.t("on"); }
    if agent_of(setting).kind == t.s("agent") { setting.to_string() } else { t.t("agent") }
}
/// You stepped in (a reply, a new start): the list may be gone through again, from its start.
pub fn fresh_list(t: &mut Task) {
    t.put("tried", json!([]));
    t.put("reviewerOn", Value::Null);
    t.del("reviewerEquivalent");
    if !t.b("on") { t.del("workerEquivalent"); }
    if t.at("fallbacks").b("worker") || t.at("fallbacks").b("reviewerLeft") {
        let f = t.obj_mut("fallbacks"); f.del("worker"); f.del("reviewerLeft");
    }
}
/// The next on the list: the first that is not on it now, was not on it since you last stepped in, and can be started
/// here (`usable`: "" or why not). Also why each one before it was passed over.
pub fn next_fallback(list: &[String], on: &str, tried: &[String], usable: impl Fn(&str) -> String) -> (String, Vec<String>) {
    let mut skipped = vec![];
    for agent in list {
        if agent == on || tried.contains(agent) { skipped.push(format!("{agent} was on it already")); continue; }
        let why = usable(agent);
        if !why.is_empty() { skipped.push(why); continue; }
        return (agent.clone(), skipped);
    }
    (String::new(), skipped)
}
pub fn nobody_left(name: &str, skipped: &[String]) -> String { format!("{name}: nobody left to take over ({})", skipped.join("; ")) }

// ---- why it could not go on, in plain words -------------------------------------------------------------------------------
static LIMIT: LazyLock<fancy_regex::Regex> = LazyLock::new(|| fancy_regex::Regex::new(r"(?i)usage limit|usage_limit|(?<!rate.)(?<!rate)limit reached|hit your [\w ]*limit|\bquota\b|billing|credit balance|payment|out of (?:credits?|allowance)").unwrap());
static NO_MODEL: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)not supported|unsupported|does not exist|may not exist|model[^\n]{0,40}not found|unknown (?:provider|model)").unwrap());
/// A moment as the clock reads it here: "03:00" when it is within a day of `now`, else "Nov 28 03:00".
pub fn when(ms: i64, now: i64) -> String {
    Local.timestamp_millis_opt(ms).single().map(|d| d.format(if (0..86400000).contains(&(ms - now)) { "%H:%M" } else { "%b %-d %H:%M" }).to_string()).unwrap_or_default()
}
/// When the allowance comes back, where the provider's words say so, as a moment: "resets 5pm", "resets Nov 28, 3am
/// (America/Sao_Paulo)", "resets Monday 9am", "try again at 5:00 PM", "resets at 17:00", "try again in 3 hours 14 minutes",
/// and the moment itself after a bar ("…|1760367600"). A time with no day is its next one after `now`; a zone in
/// parentheses is not read, the time is taken as this machine's own. None when the words give none.
pub fn reset_ms(words: &str, now: i64) -> Option<i64> {
    static EPOCH: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\|(\d{10})\b").unwrap());
    static AT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)(?:resets?|try again|available again|until)\s+(?:on\s+)?(?:(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\s+(\d{1,2})(?:st|nd|rd|th)?,?\s+|(mon|tue|wed|thu|fri|sat|sun)[a-z]*,?\s+)?(?:at\s+)?(\d{1,2})(?:(?::(\d{2}))?\s*([ap])\.?m\b|:(\d{2})\b)").unwrap());
    static SPAN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)(?:resets?|try again|available again)\s+in\s+(?:(\d+)\s*(?:hours?|hrs?|h)\b)?[\s,]*(?:and\s+)?(?:(\d+)\s*(?:minutes?|mins?|m)\b)?").unwrap());
    if let Some(c) = EPOCH.captures(words) { return Some(c[1].parse::<i64>().unwrap_or(0) * 1000); }
    if let Some(c) = AT.captures(words) {
        let mut h: u32 = c[4].parse().ok()?;
        let m: u32 = c.get(5).or(c.get(7)).map_or(0, |x| x.as_str().parse().unwrap_or(99));
        let half = c.get(6).map(|x| x.as_str().to_lowercase()).unwrap_or_default();
        if half == "p" && h < 12 { h += 12; }
        if half == "a" && h == 12 { h = 0; }
        if h >= 24 || m >= 60 { return None; }
        let today = Local.timestamp_millis_opt(now).single()?.date_naive();
        let at = |d: NaiveDate| Local.from_local_datetime(&d.and_hms_opt(h, m, 0)?).earliest().map(|d| d.timestamp_millis());
        // The day it names (a month and day: this year, next when it is over by more than a day; a weekday: the next
        // one), else today; a time that has gone by moves on a day (a weekday: a week).
        let (day, step) = if let Some(mo) = c.get(1) {
            let (y, mo, d) = (today.year(), mo.as_str().parse::<Month>().ok()?.number_from_month(), c[2].parse().ok()?);
            let this = NaiveDate::from_ymd_opt(y, mo, d)?;
            (if this + Duration::days(1) < today { NaiveDate::from_ymd_opt(y + 1, mo, d)? } else { this }, 0)
        } else if let Some(wd) = c.get(3) {
            let ahead = (wd.as_str().parse::<Weekday>().ok()?.num_days_from_monday() + 7 - today.weekday().num_days_from_monday()) % 7;
            (today + Duration::days(ahead as i64), 7)
        } else { (today, 1) };
        return at(day).filter(|&ms| ms > now || step == 0).or_else(|| at(day + Duration::days(step)));
    }
    let c = SPAN.captures(words)?;
    let n = |i| c.get(i).map(|x| x.as_str().parse::<i64>().unwrap_or(0));
    (n(1).is_some() || n(2).is_some()).then(|| now + (n(1).unwrap_or(0) * 60 + n(2).unwrap_or(0)) * 60000)
}
/// The moment an allowance that ran out comes back, when the provider's words say it will, still ahead of `now`.
pub fn allowance_back(error: &str, now: i64) -> Option<i64> {
    if !LIMIT.is_match(error).unwrap_or(false) { return None; }
    reset_ms(error, now).filter(|&ms| ms > now)
}
/// Why it could not go on. `passing`: an error that passes by itself, which the board already tried `tries` times.
/// Else the provider's own words decide: a login, the allowance, a model that is not there; anything else as it was.
pub fn why_of(error: &str, auth: bool, passing: bool, reason: &str, tries: i64, now: i64) -> String {
    if auth { return "logged out".into(); }
    if passing { return format!("its {}{}", if reason.is_empty() { "provider failed" } else { reason }, if tries > 1 { format!(", still after {tries} tries") } else { String::new() }); }
    if LIMIT.is_match(error).unwrap_or(false) { return format!("out of allowance{}", reset_ms(error, now).map(|ms| format!(" until {}", when(ms, now))).unwrap_or_default()); }
    if NO_MODEL.is_match(error) { return "its model is not available".into(); }
    let said = one_line(error, 120);
    let said = said.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    format!("it stopped ({})", if said.is_empty() { "no reason given" } else { said })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(mo: u32, d: u32, h: u32, m: u32) -> i64 { Local.with_ymd_and_hms(2026, mo, d, h, m, 0).unwrap().timestamp_millis() }
    #[test]
    fn words() {
        let now = at(11, 27, 20, 0); // a Friday evening
        assert_eq!(reset_ms("Your limit resets 5pm (UTC)", now), Some(at(11, 28, 17, 0))); // the zone is not read; 5pm today is past
        assert_eq!(reset_ms("Your limit resets 5pm (UTC)", at(11, 27, 9, 0)), Some(at(11, 27, 17, 0)));
        assert_eq!(reset_ms("try again at 12:30 AM", now), Some(at(11, 28, 0, 30)));
        assert_eq!(reset_ms("resets Nov 28, 3am (America/Sao_Paulo) · out of usage credits", now), Some(at(11, 28, 3, 0)));
        assert_eq!(reset_ms("resets November 3rd 9:15 pm", now), Some(Local.with_ymd_and_hms(2027, 11, 3, 21, 15, 0).unwrap().timestamp_millis())); // over: next year
        assert_eq!(reset_ms("resets Monday 9am", now), Some(at(11, 30, 9, 0)));
        assert_eq!(reset_ms("resets Fri 9pm", now), Some(at(11, 27, 21, 0)));
        assert_eq!(reset_ms("resets Fri 9am", now), Some(at(12, 4, 9, 0))); // today's is past: a week on
        assert_eq!(reset_ms("try again in 2 hours 5 minutes", now), Some(now + 125 * 60000));
        assert_eq!(reset_ms("resets 25:00", now), None);
        assert_eq!(reset_ms("no words about it", now), None);
        assert_eq!(allowance_back("You've hit your weekly limit · resets Nov 28, 3am (America/Sao_Paulo)", now), Some(at(11, 28, 3, 0)));
        assert_eq!(allowance_back("You've hit your weekly limit · resets Nov 28, 3am", at(11, 28, 12, 0)), None); // already over
        assert_eq!(allowance_back("resets 5pm", now), None); // not an allowance error
        assert_eq!(allowance_back("You've hit your usage limit", now), None);
        assert_eq!((when(at(11, 28, 3, 0), now), when(at(11, 28, 21, 0), now)), ("03:00".into(), "Nov 28 21:00".into())); // within a day, or not
        assert_eq!(why_of("You've hit your session limit · resets 5pm", false, false, "", 0, at(11, 27, 9, 0)), "out of allowance until 17:00");
        assert_eq!(why_of("You've hit your usage limit", false, false, "", 0, 0), "out of allowance");
        assert_eq!(why_of("rate limit reached", false, false, "", 0, 0), "it stopped (rate limit reached)");
        assert_eq!(why_of("", true, false, "", 0, 0), "logged out");
        assert_eq!(handover_line(&json!({ "from": "claude", "to": "codex/gpt-5.5", "why": "logged out", "role": "worker" })), "codex took over from claude: logged out");
    }
}
