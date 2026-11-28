# A turn cut off by the provider

**When the model's provider fails mid-turn (at capacity, overloaded, a rate limit, a dropped connection), the board waits
and tries again by itself**: after 1, 2, 4 and 8 minutes, so five tries over fifteen minutes. Only then does it give up
and tell you. Errors that waiting cannot fix go to you at once.

Such a turn is neither finished nor failed: the agent did not stop, its provider did.

## How the board knows

The agent's own saved conversation records the error for the turn, and the board reads it there:

| Program | Where the error is |
|---|---|
| Codex | the `error` on `task_complete` |
| Claude Code | an entry with `isApiErrorMessage` |
| pi | a message with `stopReason` `error` |

The program's own code for the error decides whether it passes (Codex's `codex_error_info`, Claude Code's `error` and HTTP
status). Where there is none, its words do.

## The reviewer

The board closes the review, waits, and starts it again.

- Meanwhile the row says why and when: `Reviewer's model is at capacity, trying again in 2m`.
- **A review that was cut off is not a review.** It uses up none of the task's `rounds`, has no number (the next one that
  runs is still the "1st"), and is not in the list of reviews.
- **If the last try is cut off too**, the task fails with the real reason and the provider's own words:
  `Review failed: the reviewer's model is at capacity, still after 5 tries over 15m. Its error: Selected model is at capacity…`. `Ctrl+L` reviews again.

## The working agent

The same waits. Then the board tells the agent to carry on where it left off, as a turn of the plugin's own: counters and
an approved merge survive it.

- The row stays under `working` and says `Agent's connection dropped, trying again in 2m`.
- **You can skip the wait.** A reply, `Ctrl+R` or `Ctrl+L` does it right away. Stopping the task ends the wait.
- After the last try, the task is "Agent stopped", with the real reason.
- A reply starts the count again.
- An agent whose program exited with the error is started again in the same conversation, and told the same.

## Errors that waiting cannot fix

Never retried, and sent to you at once: a login, a model that does not exist or is not offered, a usage limit with no
reset time to wait for (see below), a request the provider refuses, and any error the board does not recognise. A reviewer that hits one fails the review with "the
reviewer stopped:" and the error; that, too, is not on the list of reviews.

## A usage limit with a reset time

When the working agent is out of allowance and says when it comes back (`resets Nov 28, 3am (America/Sao_Paulo)`,
`resets Monday 9am`, `resets 5pm`, `try again in 2 hours`) and no `worker.fallback` can take over, the task does not fail.
It waits, as the retry does above, but until the reset plus two minutes.

- The row stays under `working` and says `Waiting for allowance · resumes 03:02` (with the date when it is more than a day
  away). It does not count as needing you; the task panel says `Out of allowance`.
- At that time the housekeeping pass (the board, or the keeper after a restart: the wait is saved on the task) tells the agent
  to carry on, with the same words as the retry; a program that exited meanwhile is started again in the same
  conversation, with those words. **One task at a time**: the next one is resumed once the first one's turn
  has ended. A reply, `Ctrl+R` or `Ctrl+L` does it right away.
- A short notice (`board.notify`) says `waiting for allowance` when it pauses and `resumed` when it resumes.
- The time is read as this machine's own: a zone in parentheses is not read. A reset that is already past, or words
  with no reset time, go to you as before. If the resumed turn is out of allowance again, it waits again.

## With a fallback agent

With `worker.fallback` or `reviewer.fallback` set, another agent takes over where the board would otherwise give up or go
to you: after the last try, for an error that passes; at once, for one that waiting cannot fix. So the order is: **the
tries first, then the fallback, then a wait for the reset of an allowance, then you** ([the fallback agent](fallback.md)).

## Details

The waits are fixed. What was seen in real conversation files is in [checked on Herdr](checked-on-herdr.md).

- `provider_error` in `crates/core/src/agents/provider_error.rs`: which errors pass;
- `crates/core/src/store/retries.rs`: the wait; `crates/core/src/store/handovers.rs` (`reset_ms`, `allowance_back`): the reset time;
- `crates/flow/src/finish/turn_ended.rs` and `crates/flow/src/finish/review.rs`: the retries;
- tests: `tests/retry.rs`, `tests/retry_agent.rs`, `tests/retry_agent/allowance.rs` and `tests/endings.rs`, on recorded endings in `tests/fixtures/endings`.
