<p align="center"><img src="https://img.shields.io/badge/Herdr%20Cooker-efficiency--first%20orchestration%20for%20Herdr-2ea44f?style=flat-square&labelColor=24292f" alt="Herdr Cooker | efficiency-first orchestration plugin for Herdr" /></p>

<p align="center"><b>Let your agents cook. Less context. Less waste. More software.</b></p>

<p align="center"><a href="docs/get-started.md"><img src="assets/buttons/install-herdr-cooker.svg" alt="Install herdr-cooker" /></a></p>

<p align="center"><sub>✓&nbsp;Free,&nbsp;MIT&nbsp;licensed &nbsp; ✓&nbsp;Runs&nbsp;on&nbsp;your&nbsp;machines,&nbsp;no&nbsp;hosted&nbsp;service &nbsp; ✓&nbsp;Linux&nbsp;and&nbsp;macOS,&nbsp;Herdr&nbsp;0.9.3+</sub></p>

You get back from the coffee machine. In the board's list, one task sits under `needs you`: Claude hit its usage
limit halfway through the work. Another sits there too: the reviewer found a problem in a change. You want to know
what each one needs from you, and you don't want to walk through four panes to find out.

That is the whole job of Herdr Cooker, the efficiency-first orchestration plugin for Herdr. It runs your coding agents
in [Herdr](https://herdr.dev), one task per worktree and branch, keeps track of where each one stands on its work
board, and holds the merge until you say yes. Your own checkout is never touched.

Herdr Cooker was called herdr-board up to 1.x. An older install moves over by itself:
[older installs](docs/old-installs.md).

## A task from start to merge

You type the request in the board and press `Enter`. The Coordinator, a small agent that turns requests into tasks,
makes it task 12. An illustrative run, shortened:

```
12  Add CSV export to the reports page      claude · worker     work/12-csv-export
12  working       claude hit its usage limit after 3 commits
12  working       codex took over in the same worktree · brief: 3 commits, review finding #1 open
12  working       finished · checks running · review #2
12  ready to approve   review passed · draft PR #41              Ctrl+L → you say yes
12  done          merged at the reviewed commit · branch and worktree removed
```

The codex agent did not start from scratch. The board gave it the task as you wrote it, your replies so far, the
commits already on the branch, whether anything was left uncommitted, and the review finding that was still open.
Codex then worked on top of that, in the same pane and the same branch.

The handover only happens because a fallback is set. Without one, task 12 waits under `needs you` with the limit
message until you decide what to do. Nothing extra runs in the meantime.

Every finished change goes through the same steps: the agent commits, the board merges `main` into the branch, the
repo's own check runs, a draft pull request opens, and a second agent reviews it. A failed check or review goes back to
the working agent. Anything that needs you — an answer, a permission, a sign-in — stays under `needs you` until you
reply.

## What sets it apart

- **Routing per task.** Set `route.mode coordinator` and the Coordinator picks a model for each task from your own
  catalog (`~/.herdr-cooker/models.toml`) and records the reason. The default is `none`: every task runs on the agent
  you set. You can also name a program and model per role, for every task, one repo or one task, and the nearest
  setting wins: `herdr-cooker delegate 12 --worker.agent codex/gpt-6.1-sol` for one task, or
  `herdr-cooker set reviewer.agent claude/opus --repo my-app` for a repo. [Models and effort](docs/models.md) and
  [agent programs](docs/agents.md) list what each program accepts.
- **Fallback when an agent cannot go on.** `worker.fallback` is a list of agents tried in order, and it is `none` by
  default, so nothing changes until you set one. The next agent takes over only when the working agent's provider is
  down after the board's own retries, when it is out of allowance or logged out, or when its work still fails the
  review or the check after `review.rounds` tries. A review you have set up with `reviewer.fallback` is handled the same
  way. Nothing is promised beyond that: a takeover does not fix a bad plan, and when the list runs out the task waits
  for you. [Fallback](docs/fallback.md) and [handing over](docs/handing-over.md) describe the details.
- **Notes per project.** `worker.notes` gives an agent only the Markdown notes that bear on its task, from a repo's
  entry or from one task. A repo's `.herdr-cooker.json` names its setup and check commands. The Coordinator reads a
  folder of your own notes separately ([the Coordinator's notes](docs/coordinator-notes.md)); see
  [task notes](docs/task-notes.md).
- **Plans, attempts and limits.** Ask for [a plan first](docs/plan.md), [several attempts with one kept](docs/attempts.md),
  or a cap on [time and tokens](docs/limits.md). [Automations](docs/automations.md) add tasks on a schedule or when
  something happens on the board.

## Try it

You need:

- [Herdr](https://herdr.dev) 0.9.3 or newer, on Linux (x86_64 or aarch64) or macOS
- Git, and `curl` or `wget`
- An agent CLI the board can start: Claude Code, Codex, pi, or another [agent Herdr supports](docs/agents.md)
- Optional: `gh` for pull requests, `tailscale` for private review links
- On macOS, [Rust and Cargo](https://rustup.rs). Releases ship Linux programs only, so the plugin builds the board from
  source there.

Install the plugin and open the board:

```bash
herdr plugin install thiagoribeiro/herdr-cooker
herdr plugin action invoke open --plugin herdr-cooker   # or run the action "Open the work board" in Herdr
```

On Linux the plugin downloads one prebuilt program. On macOS the install builds the same program with Cargo, which
takes a few minutes. There is no Node and no npm. Then:

- Type a small task and press `Enter`: the Coordinator turns it into a task.
- Press `Ctrl+S` to put an agent on the selected task right away.
- Press `?` to see every key.

[Getting started](docs/get-started.md) covers the first run and [installing](docs/install.md) covers removing the plugin.
Check the setup at any time with `herdr-cooker doctor`: it checks the program, the plugin, your agent programs, free
disk space and leftover worktrees, and exits non-zero when something needs fixing.
[Troubleshooting](docs/troubleshooting.md#the-health-check) lists every check.

To update:

```bash
herdr-cooker update           # the newest release
herdr-cooker update 1.5.1     # a given version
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
removed, unless they hold unsaved or unmerged work. `workspace.cleanup false` keeps everything.

### Where do tasks live?

In `~/.herdr-cooker/` by default: settings, one folder per task with its closing note and review evidence, the
Coordinator's chat, automations and reports. [The home folder](docs/home-folder.md) lists every file.

### Can I run several boards?

One board per machine holds every repo, with each task tagged by its repo. The other machines' tasks can be shown
beside yours. [Several boards](docs/several-boards.md) has the details.

### Can I use it in the browser or on my phone?

Yes, with the web UI [Ovis](https://github.com/devswha/ovis) installed in Herdr beside this plugin: the board then
appears as a section of that web UI. Without Ovis, the board is terminal-only. [The board in the web UI](docs/web-ui.md)
explains the setup.

### What does it cost?

The board is free and [MIT licensed](LICENSE). Your agent CLI's usual usage charges apply: each task is a full agent
session plus a review, and the Coordinator and the Watcher make small model calls as they work.

### Are the safety settings enough?

They are soft guards, not a sandbox. By default nothing merges without your yes, and a review that failed is not merged
by a plain yes. But agents have a shell and full access, a review is a second agent's judgement and not a proof, and
an automation runs with nobody watching. Use `worker.access ask`, [a plan first](docs/plan.md) and
[limits](docs/limits.md) to tighten it.

## Documentation

- [Get started](docs/get-started.md) · [Installing](docs/install.md) · [Troubleshooting](docs/troubleshooting.md)
- [The board](docs/board.md) · [Keys](docs/keys.md) · [Settings](docs/settings.md)
- [The Coordinator](docs/coordinator.md) · [How work gets done](docs/how-work-gets-done.md)
- [Agents](docs/agents.md) · [Models and effort](docs/models.md) · [Fallback](docs/fallback.md)
- [Other machines](docs/other-machines.md) · [The web UI](docs/web-ui.md) · [The home folder](docs/home-folder.md)

## License

Herdr Cooker is released under the [MIT License](LICENSE). Copyright (c) 2026 Elias Stravik.

## Acknowledgments

Herdr Cooker started from [herdr-projects](https://github.com/eliasstravik/shepherdr/tree/legacy-herdr-projects) by
Elias Stravik, the terminal board for Herdr that this project grew out of. Thank you for the original design.
