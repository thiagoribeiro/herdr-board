# Metrics: a local journal of what tasks cost

**The board writes a small journal of its own events, and `herdr-cooker metrics` turns it into numbers.** Nothing leaves
the machine, no model is called, and the journal holds no prompt, no code and no secret: only what happened, to which
task, by which role and model, and how many tokens.

```
herdr-cooker metrics                      # the last 7 days
herdr-cooker metrics --since 30d --repo herdr-cooker
herdr-cooker metrics --task HSW-12 --json
herdr-cooker metrics --delete             # delete the journal
```

## What it says

- **Tokens per task and per role** (worker, reviewer, Coordinator, Watcher, summarizer): new input, cache written,
  cache read and output. The total adds those four; `requests` is kept apart.
- **Review rounds** of each task. `--repo` takes a repo's name or its short key (`HSW`). A project Coordinator's tokens belong to its repo; the others' to no repo, so `--repo` and `--task` leave them out.
- **Lead time**, from creation to merge, split into time **working** (the agent, the check, the review, the merge),
  **waiting for you** (needs you, ready to approve, a plan to approve, stopped, failed) and **in line** (to do,
  queued, waiting for other tasks).

- **The Watcher's calls per agent-hour** (`watcher` in `--json`; the whole journal only, as its events belong to no task
  or repo): `calls` (model calls), `looks` (agents those calls covered), `skipped` (looks answered from the agents' own
  conversations instead of a call: [the Watcher](watcher.md#read-from-the-conversation-first)), `agentHours` and
  `callsPerAgentHour` / `looksPerAgentHour`. The hours are the tasks' time **working**, which also holds the board's
  own check and merge, so they are more than the agents' own and the per-hour figures a little low. With no working
  time they are `null`.

**Unknown is unknown, never zero.** A task with no tokens counted shows `-`; a task not merged, or whose creation is
before `--since`, has no lead time. The Watcher's calls are journaled with no tokens (its answer carries none), so its
row shows its number of calls and `-` for tokens, not 0. Tokens counted before the journal began are written the first time the board next reads
them, on that day, not on the days they were used.

## The journal

One JSON line per event in `journal/events.jsonl` in the data folder: `schemaVersion`, `eventId`, `occurredAt` (ms),
`eventType`, `taskId`, `repo`, `role`, `model`, and `usage` for `usage.observed`. Types: `task.created`,
`task.delegated`, `task.state_changed`, `agent.started`, `agent.turn_ended`, `check.completed`, `review.completed`,
`human.approved`, `task.merged`, `usage.observed`, `watcher.called`, `watcher.skipped`.

- Events are read off each change to a task, under the task's own lock, so one is written once whichever process made
  the change. Tokens are the growth of the totals the board already keeps (`limit.tokens`'s), so a total read twice
  adds nothing. A conversation's tokens (its subagents' too) belong to the role it was started for, worker or
  reviewer, whoever asks for the count. The reviewer's model is not recorded.
- Every writer takes one lock and appends whole lines; a line a crash left half-written is ended first and skipped by the
  reader, which says how many lines it could not read.
- At 8 MB the file is put aside (`events-<time>.jsonl`); the 8 newest put aside are kept.
- `board.journal` turned off (`herdr-cooker set board.journal false`) writes nothing more; `metrics --delete` deletes
  every file of it.
