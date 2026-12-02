//! A task's row as a card, in the cards' view (the cards key, update/shows.rs): the row's own first line (row.rs), then
//! its facts (project, stage, who is on it, when something was last recorded), what it does or asks, the next thing to
//! do, and on a narrow screen the row's third line (row_tall.rs: progress, review, pull request, time). The same task
//! record, list, selection, scrolling and clicks as the compact list, each in a box of its own; measured and drawn by one
//! recipe.
use super::fields::{identity, is_auto, says_card, stand, updated};
use super::hints::actions;
use super::panel::kit::Kit;
use super::row::{row, Layout};
use super::row_tall::tall_line;
use crate::board::state::State;
use crate::board::theme::Theme;
use crate::json::*;
use crate::shown::ink::{Ink, Inked};
use crate::shown::states::status_ink;
use crate::shown::words::age;

/// The fewest columns and lines the list has for cards: in less it is the compact list.
pub const MIN_WIDE: usize = 40;
pub const MIN_HIGH: usize = 12;
/// A card's lines under its first stand this far in: right of the mark, the same on every card.
const LEAD: usize = 3;
/// What it does or asks takes one line, the selected card's up to SAID_SEL. Its facts wrap between them (one longer than
/// the line wraps in it): none is ever cut or left out.
const SAID_SEL: usize = 3;

/// The cards' view is on and the list has room for it (list.rs measured it): a task's row is a card.
pub fn is_card(s: &State, r: &Obj) -> bool { s.list_cards && !is_auto(r) }
/// Whether the list draws cards at this size.
pub fn fits(s: &State, width: usize, high: usize) -> bool { s.cards && width >= MIN_WIDE && high >= MIN_HIGH }
/// The project a task is in, with its machine's name for another machine's.
fn project(r: &Obj) -> String {
    let repo = (if r.b("rid") { r.s("rid") } else { r.s("id") }).split('/').next().unwrap_or("").to_string();
    if r.b("host") { format!("{}: {repo}", r.s("host")) } else { repo }
}
/// When something was last recorded of it, and what: `updated 14:32, 3m ago (a step it reported)`.
fn when(r: &Obj, now: i64) -> String {
    match updated(r) {
        Some((at, what)) => format!("updated {}, {} ago ({what})", crate::after::far::clock(at), age(now - at)),
        None => "no update recorded".into(),
    }
}
/// The lines under the first, without their lead, in `room` cells.
fn body(s: &State, r: &Obj, room: usize) -> Vec<Inked> {
    let room = room.max(1);
    let facts = vec![Inked::of(project(r), Ink::Soft), Inked::of(stand(r), status_ink(r)), Inked::of(identity(r), Ink::Muted), Inked::of(when(r, s.now), Ink::Muted)];
    let mut out: Vec<Inked> = Kit::flow_in(facts, room, " · ").into_iter().flat_map(|l| l.wrap(room)).collect();
    let said = says_card(s, r);
    if !said.is_empty() { out.extend(super::row_wrap::up_to(said.wrap(room), if r.s("id") == s.sel { SAID_SEL } else { 1 }, room)); }
    if let Some(h) = actions(s, r).next() { out.push(Inked::of("next ", Ink::Muted).add(Inked::of(h.key, Ink::Accent)).add(Inked::of(format!(" {}", h.words), Ink::Soft)).cut(room)); }
    out
}
/// A card is a box: its border and a cell of room on each side take this many columns, and two lines.
const FRAME: usize = 4;
/// The lines a card takes at `width`, as `lines` draws it: its box's top and bottom, and what is in it.
pub fn height(s: &State, r: &Obj, width: usize, tall: bool) -> usize { 2 + 1 + body(s, r, inner(width).saturating_sub(LEAD)).len() + usize::from(tall) }
fn inner(width: usize) -> usize { width.saturating_sub(FRAME).max(1) }
/// The card as drawn: a box in the colour of where it stands (what needs you red, at work amber, …), the selected
/// one's in the accent and bold, with the row's first line, its facts, what it does or asks and what to do next in it.
pub fn lines(s: &State, t: &Theme, r: &Obj, width: usize, lay: &Layout) -> Vec<Inked> {
    let w = inner(width);
    let mut inside = vec![row(s, t, r, w, lay)];
    inside.extend(body(s, r, w.saturating_sub(LEAD)).into_iter().map(|l| Inked::spaces(LEAD.min(w)).add(l)));
    if lay.tall { inside.push(tall_line(s, t, r, w, lay)); }
    if width < FRAME + 1 { return inside; }
    let sel = r.s("id") == s.sel;
    let ink = if sel { Ink::Accent } else { status_ink(r) };
    let edge = |t: String| if sel { Inked::of(t, ink).bold() } else { Inked::of(t, ink) };
    let bar = "─".repeat(width - 2);
    let mut out = vec![edge(format!("╭{bar}╮"))];
    out.extend(inside.into_iter().map(|l| edge("│ ".into()).add(l.fit(w)).add(edge(" │".into()))));
    out.push(edge(format!("╰{bar}╯")));
    out
}
