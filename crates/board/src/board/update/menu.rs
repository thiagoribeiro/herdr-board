//! The ? menu: every ctrl and alt key as it stands for the selected row right now, each line pickable, which does what
//! its key does, with the command that does the same. A key that does nothing right now has no line (applies.rs).
//! Typing finds: only the lines that hold every word typed, in their words, their key or their command, and nothing
//! fires while you type. It opens with no line picked, and a word typed unpicks, so enter right after ? or after a word
//! does nothing (it once approved a merge).
use super::applies::{line, MINE};
use super::Effect;
use crate::board::keys::{built_in, is, name, pair, say, Press, KEYS, K};
use crate::board::state::{State, Whose};

/// One line of the menu: the key, its group, what it does now and the command that does the same. `mine`: the line,
/// under a task's settings, that opens your own settings instead (it has no key of its own there).
#[derive(Clone, Debug)]
pub struct Item { pub id: K, pub group: &'static str, pub key: String, pub label: String, pub cli: Option<String>, pub mine: bool }
/// The words typed in the menu ("" none, or no menu).
pub fn words(s: &State) -> String { s.menu.as_ref().map(|m| m.words.text()).unwrap_or_default() }
/// Every typed word, in any case, is in one of these.
pub fn hit(words: &str, of: &[&str]) -> bool { let hay = of.join(" ").to_lowercase(); words.to_lowercase().split_whitespace().all(|w| hay.contains(w)) }
fn finish(s: &State, list: Vec<Item>) -> Vec<Item> { let w = words(s); list.into_iter().filter(|i| hit(&w, &[&i.label, &i.key, i.cli.as_deref().unwrap_or("")])).collect() }
/// The pickable lines: the ctrl and alt keys that do something now.
pub fn items(s: &State) -> Vec<Item> {
    if let Some(a) = s.auto().cloned() { return finish(s, super::autos::menu_items(s, &a)); }
    let r = s.current().cloned();
    let mut list: Vec<Item> = KEYS.iter().filter(|k| k.group == Some("ctrl") || k.group == Some("alt"))
        .filter_map(|k| line(s, k.id, r.as_ref()).map(|l| Item { id: k.id, group: k.group.unwrap(), key: name(k.id), label: l.words, cli: l.cli, mine: false })).collect();
    if r.is_some() && s.editing.is_none() { if let Some(n) = list.iter().position(|i| i.id == K::Settings) { list.insert(n + 1, Item { id: K::Settings, group: "ctrl", key: String::new(), label: MINE.into(), cli: None, mine: true }); } }
    finish(s, list)
}
/// The plain keys' lines, pressed and not picked (on an automation's row in its words), and the skill list's.
pub fn plain(s: &State) -> Vec<(String, String)> {
    let auto = s.auto().is_some();
    let mut v: Vec<(String, String)> = KEYS.iter().filter(|k| k.group == Some("plain") && k.help.is_some()).map(|k| (pair(k.id), say(auto.then(|| super::autos::auto_help(k.id)).flatten().unwrap_or(k.help.unwrap())))).collect();
    // Not a key of the board: typed first in the text box, it lists the skills of whom the chat talks to (skills.rs).
    v.push(("/".into(), "typed first: pick a skill of whom you talk to".into()));
    let w = words(s);
    v.into_iter().filter(|(k, d)| hit(&w, &[k, d])).collect()
}
pub fn key(s: &mut State, p: &Press, fx: &mut Vec<Effect>) {
    if is(p, K::Close) { s.menu = None; return; }
    let m = s.menu.as_mut().unwrap();
    let empty = m.words.is_empty();
    if is(p, K::Back) { if empty { s.menu = None; } else { m.words.set_text(""); found(m); } return; }
    // Moving and picking first, by your chord or the built-in one, so no letter you moved them to is typed.
    let nav = |k: K| is(p, k) || built_in(p, k);
    if nav(K::PageUp) || nav(K::PageDown) { m.top = (m.top as i64 + if nav(K::PageUp) { -8 } else { 8 }).clamp(0, m.max_top as i64) as usize; m.over = 0; m.follow = false; return; }
    if nav(K::Up) || nav(K::Down) { let n = items(s).len(); return step(s, if nav(K::Up) { -1 } else { 1 }, n); }
    if nav(K::Enter) {
        let Some(pick) = usize::try_from(m.at).ok().and_then(|n| items(s).get(n).cloned()) else { return };
        s.menu = None;
        if s.auto().is_some() { return super::autos::run_menu(s, pick.id, fx); }
        if pick.mine { return super::edit::open_mine(s, Whose::You, fx); }
        let r = s.current().cloned();
        return super::keys::run(s, pick.id, r.as_ref(), fx);
    }
    // ? with nothing typed closes it; any other character, and the editing keys but a new line, go into the words.
    let typed = p.ch.is_some() && !p.chord.starts_with("ctrl+") && !p.chord.starts_with("alt+");
    if typed && empty && is(p, K::Menu) { s.menu = None; return; }
    if is(p, K::Newline) { return; } // the words are one line
    if m.words.handle(p) { found(m); }
}
/// The words changed: no line picked, from the top.
fn found(m: &mut crate::board::state::Menu) { m.at = -1; m.top = 0; m.over = 0; m.follow = false; }
/// One line up (-1) or down (1): the pick moves and stays in view; past the last line, or above the first, what is
/// cut there scrolls into view a line at a time, and scrolls back the way it came before the pick moves again.
pub fn step(s: &mut State, d: i64, count: usize) {
    let last = count as i64 - 1;
    let m = s.menu.as_mut().unwrap();
    let over = m.over;
    let scroll = |m: &mut crate::board::state::Menu| { let to = m.top as i64 + d; if to < 0 || to > m.max_top as i64 { return; } m.top = to as usize; m.over = over + d; m.follow = false; };
    if d > 0 { if over < 0 { scroll(m) } else if m.at < last { m.at += 1; m.follow = true; } else { scroll(m) } }
    else if over > 0 { scroll(m) } else if m.at > 0 { m.at -= 1; m.follow = true; } else { scroll(m) }
}
