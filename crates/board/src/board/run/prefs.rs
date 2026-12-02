//! What the board was like when it last closed: selection, filter (and the filter row's), grouping, draft, side panel,
//! chat, whose board, the words put
//! away, the folded headings, whose herdr sidebar it lists the machines in the order of. The popup has a file of its
//! own: a board may run in a tab at the same time, and each keeps its own. The first popup starts from the tab's view,
//! without its draft.
use crate::board::state::{Away, Mode, State};
use crate::json::*;
use crate::store::files::{data_dir, read_obj, write_json};
use std::path::PathBuf;

pub fn file(popup: bool) -> PathBuf { data_dir().join(if popup { "view-popup.json" } else { "view.json" }) }
pub fn read(popup: bool) -> Obj {
    if !popup { return read_obj(&file(false)).unwrap_or_default(); }
    if let Some(own) = read_obj(&file(true)) { return own; }
    let mut tab = read_obj(&file(false)).unwrap_or_default();
    tab.del("draft"); tab.del("away");
    tab
}
pub fn apply(s: &mut State, p: &Obj) {
    s.by_repo = p.b("byRepo"); s.side = p.b("side"); s.scope = p.t("scope"); s.told = p.i("told");
    s.sel = p.t("sel"); s.filter = p.t("filter");
    s.folded = p.arr("folded").iter().filter_map(|x| x.as_str()).map(String::from).collect();
    if p.b("draft") { s.input.set_text(p.s("draft")); }
    // So do words that were put away: ctrl+z still brings them back after the board closed or reloaded itself.
    if p.at("away").b("text") { let a = p.at("away"); s.draft_away = Some(Away { text: a.t("text"), to: a.t("to"), cwd: if a.b("cwd") { a.t("cwd") } else { p.t("cwd") }, warned: false }); }
    s.chat_open = p.s("chat") != "closed";
    // The cards' view, and the compact list's chat while the cards show (update/shows.rs: cards).
    s.cards = p.at("cards").as_bool().unwrap_or(true); // cards unless you chose the compact list
    s.other_chat = if p.at("listChat").is_boolean() { p.b("listChat") } else { s.chat_open };
    // A first board shows the cards, with the chat's message hidden, as the cards key does (update/shows.rs: cards).
    if !p.at("cards").is_boolean() { s.other_chat = s.chat_open; s.chat_open = false; }
    s.sidebar_from = p.at("sidebarFrom").as_str().map(String::from);
    // The filter shown and the third grouping (update/shows.rs, update/keys.rs).
    s.show = crate::board::update::shows::by_name(p.at("show"));
    s.by_machine = p.b("byMachine") && !s.by_repo;
}
/// The popup closed to go into a task's agent (or another thing it opened): its row and scroll are taken back, once.
/// True when they were; the mark is gone from the file at once, so a board opened later starts as it always does.
pub fn back_to(s: &mut State, p: &Obj) -> bool {
    if !p.b("backTo") || !s.ctx.popup { return false; }
    let mut rest = p.clone(); rest.del("backTo");
    let _ = write_json(&file(true), &Value::Object(rest));
    // Another machine's task is held until its tasks come in (update/list.rs: relist); one of this machine's that is gone
    // gives way to the first row, as always.
    s.top = p.i("top").max(0) as usize; s.all_done = p.b("allDone"); // a done task shown with every done one stays shown
    if s.sel.contains(':') { s.stick = s.sel.clone(); }
    true
}
pub fn save(s: &State) {
    let draft = if s.mode == Mode::New && !s.reply { s.value() } else { String::new() };
    let away = if s.mode == Mode::New && s.reply && !s.value().trim().is_empty() { json!({ "text": s.value(), "to": s.reply_id }) }
        else { s.draft_away.as_ref().map(|d| json!({ "text": d.text, "to": d.to, "cwd": if d.cwd.is_empty() { s.ctx.cwd.clone() } else { d.cwd.clone() } })).unwrap_or(Value::Null) };
    let _ = write_json(&file(s.ctx.popup), &json!({ "byRepo": s.by_repo, "byMachine": s.by_machine, "show": crate::board::update::shows::SHOWS[s.show].0, "side": s.side, "scope": s.scope, "sel": s.sel, "filter": s.filter, "told": s.told, "draft": draft, "chat": if s.chat_open { "open" } else { "closed" }, "cards": s.cards, "top": s.top, "allDone": s.all_done, "backTo": s.back_to, "listChat": if s.cards { s.other_chat } else { s.chat_open }, "cwd": s.ctx.cwd, "away": away, "folded": s.folded, "sidebarFrom": s.sidebar_from }));
}
