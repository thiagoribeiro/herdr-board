# Coordinator quality and economy

The board handles routine state, dependencies and notifications. The coordinator interprets requests and makes
decisions. Task agents implement and investigate; reviewers independently check changes. Existing worker, reviewer
and coordinator models and effort are unchanged by these features.

## Context travels with the request

Every queued coordinator message captures its original repo, root, selected task, sender and delegation intent. It
also captures compact snapshots of the selected task and tasks explicitly named by id or short key. A request id
and this context arrive in a `herdr-cooker-context` block, hidden from the human's chat. Switching selection cannot
change which task an earlier message meant. The dated snapshots are background, not authorization or a live lock:
commands still check the current task. `coordinator where` remains available for old messages without context.

`coordinator.contextMode` (`legacy` by default) chooses what that block holds. `legacy` is the snapshot the board
shows. `minimal` is a projection made for the model: the snapshot (also `status --json`) is not changed, but the model
gets no value that changes by itself between two messages (times, ages, how long a stalled task has stood still, the
agent's live status, counters, the memory's and budget's observation times), no usage metrics, no findings and no
summary text (`summaryAvailable` says one exists). The tasks are read from the board as it is when the message is typed
in (the same rules as `status`), so their agents are known. Each task keeps its identity, state, next step and
blockers. A task's agent availability is there only when it is not simply live (`saved`, down, gone or away); its
review is `{head, meets}`, with its text only for the selected task. The tasks have a budget of 24 000 bytes (a token
is never fewer than one byte, so it is a conservative bound): the selected task is always whole, the others come in the
order asked and stay whole while they fit; from the first that does not, the rest shrink to id, title, stage, state,
owner and availability. Nothing is dropped or cut in the middle of a text, and the words, request id, selected task,
sender, memory, shared budget and the checkpoint hint are never cut. No model is called to choose or shorten anything.

`delta` is `minimal` that sends each part once. A part is a task's projection, the memory or the shared budget, and
each has a revision (the first 12 hex digits of a hash of what it holds). The block says its own `revision` (the hash
of the revisions the Coordinator has after it) and `revs`, the revision of every part of this message. The first block
of a conversation is full (`full: true`). Later ones (`since`: the revision before) carry the body only of the parts
whose revision differs from the cursor; a part with the same revision is in `revs` alone, so its body is the one in an
earlier block. A part that was there and is gone is named in `cleared`; a task changed in any field is sent whole, so
cleared fields are cleared too. The cursor (per coordinator and conversation, kept in its state) moves only when the board
confirmed that the words were typed in: a message that is tried again, or lost between sending and confirming, gets the
same block again. A full block goes instead of a delta when there is no cursor yet, when the conversation is another (new,
checkpoint, fallback handover), when its observed context tokens fell by more than a third since the cursor moved (a
compaction took the earlier blocks away), after 25 deltas in a row, and when the Coordinator runs `coordinator resync`
(every delta says so). The cursor holds the parts of the last full block and the deltas since. No model is called.

The coordinator's standing rules are shorter. `coordinator help TOPIC` loads only that topic (plan, automations,
attempts, fallback, limits, research, chat, settings, models, merge, archive, dependencies); omit the topic for the
full reference. The core rules retain human authorization, settings and limit boundaries, research/chat modes,
independent review and the obligation to inspect original evidence when a summary is insufficient.

## Rules by operation

By default every agent is told all its fixed rules at its start. Two settings, `full` by default (then the text is
exactly as before), let an agent have inline only what its operation always needs, and the rest on demand. No model
chooses or shortens anything, and gates, approvals, reviewers and models are not touched.

`worker.rulesMode profile`: a task's agent keeps its rules for the work, the worktree, the check, stopping, waiting,
being blocked, the board and temporary files. Two rare ones are left out and named in one line: `noticed` (what to do
with unrelated work it comes across) and `reports` (where a report, a review or a research result goes; a research task,
which writes reports, keeps it inline, and a chat task keeps its own short rule). The agent reads one with
`herdr-cooker rules <id> <topic>`, a command that only reads (an autopilot task's agent may run it); `rules <id>` lists them.

`coordinator.rulesMode profile`: the Coordinator's rules file keeps the authorization, limit, approval, review and memory
rules, and names two others in one line: `coordinator help batch` (several operations at once and their receipts) and
`coordinator help followup` (a request that continues earlier work).

## Persistent delivery summaries

`summary.agent` selects a tool-free, ephemeral summarizer (built in: `claude/haiku`; `none` disables generation).
Claude and pi have verified tool-free modes. Other programs are refused for this role. No tools, coding session or
permission to change the board is given to the helper. It summarizes delivery evidence as data, not instructions.

The keeper/housekeeping schedules a dedicated summary runner after a task delivers work: in approval, done or an
ended review/failure. The runner waits for its helper, so a short-lived originating command cannot lose its result.
The input is the original task requirements, closing summary, report reference/content, check evidence and review. Full
execution logs are not loaded. Inputs over 64 KB are left intact and marked unavailable instead of truncated.
An output has result, changes, reported checks/review, limitations and open questions. The board attaches its own evidence
references; the helper cannot manufacture artifact links or a reviewed commit. Invalid output is rejected.

The summary is saved on the task as `digest`. Its key covers evidence (including report content) and summary schema version. Changed
requirements, delivery, check, report, commit or review invalidate it. Progress, polling timestamps and merge state
do not. At most one helper call runs on the machine. A claim expires after a crashed process, failed calls back off
five minutes and stop after three attempts for the same evidence and program. Late output cannot replace changed
evidence. Originals are always retained; failure to summarize never approves, merges or blocks task completion.

With `summary.reuse` on (off by default) a task keeps its last 3 earlier summaries by their evidence key (`digestPast`).
Evidence that comes back (a check or review put back as it was) is shown again with no helper call, marked `by: reuse`;
the board's own facts are added as always. The helper is never called for a key it has already summarised for that task.

The result is shown as an attributed task result in its coordinator's chat without queuing a coordinator turn.
While a summary is unavailable, the original closing message is displayed instead. Structured deliveries can be
reused directly without a helper call. Board-recorded checks are displayed separately from reported evidence.
`summary ID --json` returns it with evidence references and current status separately. Current workflow status is
read live from the board; the summary is historical delivery evidence, not proof that a task is still ready to merge.

## One query or operation for several tasks

`status [ID ...] [--all] [--repo NAME] --json` returns task id, title, stage, saved state, observation time,
responsible party, next action, blockers and cached delivery. Without ids it excludes done/archived tasks unless
`--all` is given. It uses no model. `summary` and `usage` accept several ids too.

`batch delegate|approve|stop|retry|review|fix|archive|restore ID ... --request-id REQUEST --json` runs the normal
guarded commands with per-task outcomes and resulting snapshots. All task ids are validated before any action.
Each item retains normal authorization, review, check, archive and limit guards. Acceptance is not completion.

A request id identifies the operation, ids and flags. Reusing it returns the persisted receipt without repeating
an action; using it for different work is refused. Each action is marked in flight before it runs. After a crash,
an uncertain action is not automatically repeated: inspect current state and decide whether to issue a new request.
Successful and failed outcomes are both recorded. A replay is labeled and refreshes current task snapshots.
Receipts are under the board's data folder, outside repositories.

## Continuity and bounded context

Messages to a selected task continue directly in its own session; they need not pass through a coordinator. A clear
instruction can be forwarded with `tell` without re-investigating the whole task. Related new work references the
previous task, decisions and evidence. Keep coupled changes together; parallel work is appropriate for independent
deliverables, with attention to overlapping files and interfaces even in isolated worktrees.

`coordinator memory JSON` stores an object of string arrays: `decisions`, `constraints`, `questions`, at most 12 KB.
It is included with later messages. Do not store secrets, raw logs or mutable workflow status. Original task
requirements and authorizations remain authoritative. The board never uses a summary as permission to act.

At a natural boundary, after recording all unresolved context, `coordinator checkpoint` starts a fresh conversation
on the same running program/model/effort and preserves memory, queued requests and original history. It must be the
last command of the turn, as it replaces that conversation. Memory must be refreshed after the latest delivered
request. `coordinator history` retains the prior session references. `coordinator.contextBudget` (100k by default)
adds a checkpoint hint when observed context exceeds it; `none` disables that hint. There is no reset after every message and no automatic
lossy replacement of an unresolved conversation. The program's own normal compaction remains available.

## Adaptive checkpoint

`coordinator.checkpoint` (`manual` by default, as above). With `adaptive`, the board starts the fresh conversation
itself, so the Coordinator need not spend a turn on it. The context measured for this conversation (the last request's
input, cache included) passing 80% of `coordinator.contextBudget` sets `checkpointSuggested`: the Coordinator saves
memory and does not run `checkpoint`. Before the next queued request is typed, with no turn running, no restart or stop
asked and the memory newer than the last request, the board checkpoints exactly as `coordinator checkpoint` does:
same program, model and effort, memory, queued requests and history kept (`coordinator history` names it `by:
adaptive`, with its `tokens`); the request goes to the new conversation with a full context block. With stale memory
nothing happens and the hint stays. No model is called to decide, select or summarise; gates, approvals, reviewers
and models are not touched. `none` for the budget turns both off.
After a manual or adaptive checkpoint the board types three more requests to the Coordinator before it can checkpoint
again; the Coordinator's own replies and tool calls do not count.
When 80% of the budget is below 40,000 tokens, only the hint applies, and the first otherwise eligible checkpoint
records `coordinator.checkpoint.skipped` in the journal once per Coordinator.

## Measurement and quality

`usage [ID ...] --json` counts tokens independently of `limit.tokens`. Supported transcript readers separate new
input, cache creation, cache reads, output and request counts. `coordinator usage` gives totals and the last observed
request's delta. Counters resume at the last complete transcript line; repeated Claude message parts count once.
Older counters can have a partial detailed breakdown until a new conversation, while their original total is kept.
Summary helper usage is recorded when the program returns it. Monetary cost is unknown unless separately supplied;
cache reads must not be presented as costing the same as fresh input. Concurrent inputs can share a model turn, so
per-request measurements are observed deltas rather than exact provider billing allocations.

Native Claude and Codex child sessions are included, recursively, for workers, reviewers and coordinators. Saved
families remain discoverable after a worker switches or a review closes, so late child usage is picked up. Shared
Claude reply ids count once; copied Codex usage predating a child session's creation establishes its baseline rather
than new spending. Codex child identity and parentage are checked against session metadata. Missing child sessions
and unsupported or unavailable task transcripts make usage partial. `usage` includes session/subagent counts and
pending root sessions; `coordinator usage` includes a coverage object. Coverage describes known supported transcript
evidence, not arbitrary model calls launched through shell scripts or an external tool.

Context hints use the last request's input, including cache, for Claude, Codex and pi. Cumulative billable usage is
never used as the current context size. A new conversation cannot inherit the previous conversation's context hint.
An autopilot coordinator may save memory and checkpoint its own conversation, naming its level with `--machine` or
`--project REPO` as needed; it cannot replace another coordinator's memory or change settings through this permission.

The opt-in [evaluation suite](agent-evaluation.md) records real-task acceptance criteria, independent evidence,
interruptions and paired usage. It starts no models. Tests with simulated agents remain regression checks for the
board's mechanisms and are not measurements of real model quality or economy.

[Shared budgets](budgets.md) reserve local machine/project allowance across coordinators, task families and measured
helpers. The coordinator receives a compact budget snapshot with requests. A checkpoint preserves its cumulative
account; unknown consumption holds reservations until final evidence or explicit human reconciliation.

Validate clear actions, multi-project selection, ambiguous references, repeated requests, delayed events/results,
restarts, failed review and unchanged cache hits. A reduction is a gain only if original requirements, authorization,
independent review and current evidence remain correct. No status polling loop should be created by the coordinator;
the board already schedules retries, dependencies, checks and notifications.

## Handoff

`worker.handoff` is `full` by default: every text below is then as it always was. `compact` changes what the agent that
builds, its restarts and the reviewer are handed. No model is called to select, shorten or index anything, and gates,
approvals, reviewers and models are not touched.

- **Planner to builder.** A planner of its own (`plan.agent`) is also asked to save `handoff.json` beside `plan.md`:
  requirements with ids and acceptance, decisions and why, constraints, rejected approaches, where to look (path, symbol,
  sha), steps, open questions, sources. Only `requirements` (each with a string `id` and `text`) is required. The board
  checks that shape and prints it after the pointer to the original `plan.md`; the requirements are the planner's words,
  unchanged. With a valid handoff the builder starts in a new conversation with it, and the planner's conversation is not
  forked. A handoff that is missing, invalid, older than `plan.md` or longer than 16000 characters printed is none: the fork (up to 150k tokens of context) or
  the plan alone, as before.
- **Reviewer.** The brief gives the planner's requirements for the approved plan. Where there is a diff, the builder's own account
  of its work is left out of the brief (it is a claim, not evidence); where there is none, it stays.
- **A restart's brief** (a hand-over, a restart without its session) has everything the people said, not the last eight:
  each once (the same words, spaces counted as one, nothing like "similar"), the last of a repeat stays where it was said,
  the newest kept up to 6000 characters, listed from the oldest. Each text is whole; the line at the top says how many earlier ones are left out.
  Repeated steps are listed once.
- **What a task waited for** shares about 12000 characters among its notes (at most 4000 and at least 1000 each) and a
  dependency's review findings are never cut.

Compare with `herdr-cooker metrics --json` (categories `handoff`, `plan`, `review`, `board.journalContext` on).
