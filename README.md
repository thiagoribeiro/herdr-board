<p align="center"><img src="https://img.shields.io/badge/Herdr%20Board-work%20board%20for%20Herdr%20agents-2ea44f?style=flat-square&labelColor=24292f" alt="Herdr Board | work board for Herdr agents" /></p>

<h3 align="center">One list for the work your coding agents do in parallel, and the decisions only you can make</h3>

Herdr Board is a terminal work board for [Herdr](https://herdr.dev). You type what needs doing; it starts a coding agent
for each task in its own worktree and branch, has a second agent review the result, and waits for your yes before
anything merges. Your checkout is never touched.

<p align="center"><a href="docs/get-started.md"><img src="assets/buttons/install-herdr-board.svg" alt="Install herdr-board" /></a></p>

<p align="center"><sub>✓&nbsp;Free,&nbsp;MIT&nbsp;licensed &nbsp; ✓&nbsp;Runs&nbsp;on&nbsp;your&nbsp;machines,&nbsp;no&nbsp;hosted&nbsp;service &nbsp; ✓&nbsp;Linux&nbsp;and&nbsp;macOS,&nbsp;Herdr&nbsp;0.9.3+</sub></p>

## The problem

Running several agents at once in Herdr works until the bookkeeping takes over. Each agent needs its own brief and
branch, someone has to notice when one is stuck or waiting for an answer, every finished change needs checking before
it lands, and you end up re-reading a dozen panes to remember what is where. Herdr Board keeps that bookkeeping in one
place, so your attention goes to the decisions.

## What it looks like

The board is a full-screen Herdr tab. Its list has five groups, in the order they need you: `needs you`,
`ready to approve`, `working`, `to do` and `done`, and each row shows the task's agent, its review round, its pull
request and how far it has got. Herdr's sidebar shows a copy of each live agent's row, so you see the same state from
any space.

Here is a short run, from request to merge (simplified):

```
you      Add CSV export to the reports page                   Enter   → the Coordinator makes task 12
board    12  working   claude · worker   work/12-csv-export
board    12  working   finished · checks running · review #1
board    12  ready to approve   review passed · draft PR #41   Ctrl+L → you say yes
board    12  done      merged at the reviewed commit · branch and worktree removed
```

The sequence is always the same: the agent commits its work, the board merges `main` into the branch, the repo's own
check runs, a draft pull request opens and a second agent reviews it. A failed check or review goes straight back to the
working agent. A task that needs an answer, a permission or a sign-in shows under `needs you` until you reply.

## What sets it apart

- **Routing per task.** With `route.mode coordinator` the Coordinator picks a model for each task from your own catalog
  (`models.toml`) and records why. You can also set it by hand: every role picks its own program and model, and the
  setting can be yours, one repo's or one task's, with the nearest value winning:
  `herdr-board delegate 12 --worker.agent codex/gpt-6.1-sol` for one task, `herdr-board set reviewer.agent claude/opus --repo my-app` for a repo.
  [Models and effort](docs/models.md) and
  [agent programs](docs/agents.md) list what each program accepts.
- **Continuity across agents.** When a working agent cannot go on (out of allowance, logged out, its provider down),
  the next agent in `worker.fallback` takes the task over with a brief built from what the board recorded: where the
  task stands, what the review said, what is left. Nothing runs until that moment. [Fallback](docs/fallback.md) and
  [handing over](docs/handing-over.md) describe it.
- **Notes per project.** `worker.notes` gives an agent the few Markdown notes that bear on its one task, from a repo's
  entry or from a single task, and a repo's `.herdr-board.json` holds its setup and check command. The Coordinator reads
  a folder of your own notes separately ([the Coordinator's notes](docs/coordinator-notes.md)). See [task notes](docs/task-notes.md).
- **Plans, attempts and limits.** Ask for [a plan first](docs/plan.md), [several attempts with one kept](docs/attempts.md),
  or a cap on [time and tokens](docs/limits.md); [automations](docs/automations.md) add tasks on a schedule or when
  something happens on the board.

## Install

You need:

- [Herdr](https://herdr.dev) 0.9.3 or newer, on Linux (x86_64 or aarch64) or macOS
- Git, and `curl` or `wget`
- An agent CLI the board can start: Claude Code, Codex, pi, or another agent [Herdr supports](docs/agents.md)
- Optional: `gh` for pull requests, `tailscale` for private review links
- On macOS, [Rust and Cargo](https://rustup.rs): releases ship Linux programs only, so the plugin builds the board from source there

Install the plugin, then open the board:

```bash
herdr plugin install thiagoribeiro/herdr-board
herdr plugin action invoke open --plugin herdr-board   # or run the plugin's action "Open the work board"
```

On Linux the plugin downloads one prebuilt program; on macOS the install step builds the same program with Cargo (a few minutes). There is no Node and no npm. In the board, `Enter` sends
what you type to the Coordinator, `Ctrl+S` puts an agent on the selected task, and `?` lists every key.
[Getting started](docs/get-started.md) and [installing](docs/install.md) cover the first run and removing the plugin.

Check the setup at any time:

```bash
herdr-board doctor
```

It checks the program, the plugin in Herdr, your agent programs and their settings, free disk space and leftover
worktrees, and exits non-zero when something needs fixing. [Troubleshooting](docs/troubleshooting.md#the-health-check)
lists every check.

To update:

```bash
herdr-board update           # the newest release
herdr-board update 1.5.1     # a given version
```

## Questions

### Which permissions do the agents get?

By default they run with full access, so a task never waits on a prompt nobody sees: `claude --dangerously-skip-permissions`
and `codex --dangerously-bypass-approvals-and-sandbox`. Their rules and the review are guidance, not a sandbox. Set
`worker.access ask` (and `reviewer.access`, `coordinator.access`) to have them ask before they act. See
[how work gets done](docs/how-work-gets-done.md).

### Does it send my work to a hosted service?

No. The board keeps its files on your machine, talks to your local Herdr session and reaches your other machines over
your own SSH. Review evidence gets a private link on your tailnet or on `127.0.0.1`. Your agent CLI still uses its own
service as usual.

### Will it touch my branches or worktrees on its own?

Only the ones it made. Each task works on its own branch `work/<n>-<title>` in its own worktree. It merges only on your
yes, at the commit that was reviewed, unless you set `merge.by itself`. When a task is done its worktree and branch are
removed, unless they hold unsaved or unmerged work; `workspace.cleanup false` keeps everything.

### Where do tasks live?

In `~/.herdr-board/` by default: settings, one folder per task with its closing note and review evidence, the
Coordinator's chat, automations and reports. [The home folder](docs/home-folder.md) lists every file.

### Can I run several boards?

One board per machine holds every repo, each task tagged with its repo. Each machine has its own board, and the
other machines' tasks can be shown beside yours. [Several boards](docs/several-boards.md) has the details.

### Can I use it in the browser or on my phone?

Yes, with the web UI [Ovis](https://github.com/devswha/ovis) installed in Herdr beside this plugin: the board then
appears as a section of that web UI. Without Ovis, the board is terminal-only. [The board in the web UI](docs/web-ui.md)
explains the setup.

### What does it cost?

The board is free and [MIT licensed](LICENSE). Your agent CLI's usual usage charges apply: each task is a full agent
session plus a review, and the Coordinator and the Watcher make small model calls as they work.

### What if the safety settings aren't enough?

They are soft guards, not a sandbox. By default nothing merges without your yes, and a review that failed is never
merged by a plain yes. But agents have a shell and full access, a review is a second agent's judgement and not a
proof, and an automation runs with nobody watching. Use `worker.access ask`, [a plan first](docs/plan.md) and
[limits](docs/limits.md) to tighten it.

## Documentation

- [Get started](docs/get-started.md) · [Installing](docs/install.md) · [Troubleshooting](docs/troubleshooting.md)
- [The board](docs/board.md) · [Keys](docs/keys.md) · [Settings](docs/settings.md)
- [The Coordinator](docs/coordinator.md) · [How work gets done](docs/how-work-gets-done.md)
- [Agents](docs/agents.md) · [Models and effort](docs/models.md) · [Fallback](docs/fallback.md)
- [Other machines](docs/other-machines.md) · [The web UI](docs/web-ui.md) · [The home folder](docs/home-folder.md)

## License

Herdr Board is released under the [MIT License](LICENSE). Copyright (c) 2026 Elias Stravik.

## Acknowledgments

Herdr Board grew out of [herdr-projects](https://github.com/eliasstravik/shepherdr/tree/legacy-herdr-projects) by
Elias Stravik, the terminal-only board for Herdr this project started from. Thank you for the original design.
