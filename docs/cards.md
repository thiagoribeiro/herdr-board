# Cards

**The board shows the tasks as cards: each task in a box of its own.** `Alt+V` goes to the compact list, and again back
to the cards. The cards are the default; your choice is kept with the board's view. The cards are the same tasks,
grouping, filters, selection, scrolling and clicks as the list, every project in one column.

```
  ╭──────────────────────────────────────────────────────────────────────────────────────────────╮
  │  ◐ #5     Max length for task titles                          60% 11m left                1m │
  │    proj · working · agent claude · opus · updated 14:32, 3m ago (a step it reported)         │
  │    Found the cause; now checking every caller of the resize handler for the same mistake     │
  │    next alt+o open this task's agent                                                         │
  ╰──────────────────────────────────────────────────────────────────────────────────────────────╯
```

**The box is in the colour of where the task stands**: what needs you red, at work amber, under review green, and so
on, as its mark is. The selected card's box is in the accent colour, bold. A click anywhere in the box, its border too,
is a click on the task.

## What a card says

- **Its row's own first line**: the mark, the tag, the title, and on the right the progress, the review tag, the pull
  request and the time, as on the compact list ([the board](board.md#a-row)).
- **Its facts**: the project; the stage, in the words of the task panel's State; who is in its session now, with its role
  (`agent`, `planner` while it plans, `reviewer` while it is under review), its program and its model; and when something
  was last recorded of the task, with what it was. A model that is not known yet says `model unknown`, a reviewer's or a
  planner's set to none `default model`; a reviewer is never given the worker's model. A row with nothing recorded says
  `no update recorded`.
- **What it does or asks**: a live task's second line, any other's sentence. One line; the selected card up to three.
- **What to do next**: the first thing its hint line would offer for that task, with your own chord (`board.keys`).
- On a narrow screen (under 80 columns), the row's third line: the bar, the percent, the minutes left, the review tag,
  the pull request and the time.

The facts wrap between them, as many lines as they need; none is cut or left out (one longer than the line wraps in
it). Nothing on a card is guessed: no
percent or time left the task did not report, and no agent or helper is asked anything to draw it.

### When it was updated

The latest of: a step its agent reported (`report --state working --msg`), the question it asked, what the board saw of
its run in its conversation or the Watcher's look (for the role at work now), its agent's last state in Herdr, its stage
changing, its run starting, a hand-over to another agent. The card says which, beside the clock time and how long ago.

## Room

The list shows cards from 40 columns and 12 lines up; in less it is the compact list, and the cards come back with the
room. A long list says what it does not show, on its last line, as the compact list does.

## The chat

**The cards start with the chat's message hidden.** `Alt+C` shows it, and `Space` on a task talks to its agent and shows
its chat. Back on the compact list, its chat is as you left it there: a chat you closed on the list never opens by
itself. Both are kept when the board closes.

## Going into a task

`Enter` with nothing in the box, a click on any line of a card, or `Alt+O` go into the task's session ([the
board](board.md#going-into-an-agent)). The board in a tab stays as it was; the popup comes back on the same card,
scrolled as it was.
