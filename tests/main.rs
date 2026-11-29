//! The one test program: every tests/ file is a module, compiled and linked once. A `mod` line goes in the group of its area (tests/main/), the guard checks it.
mod common;
mod far;
mod move_home;
mod review_kit;
mod takeover_kit;

#[macro_use]
#[path = "main/agents.rs"]
mod agents_group;
agents_tests!();
#[macro_use]
#[path = "main/board.rs"]
mod board_group;
board_tests!();
#[macro_use]
#[path = "main/checks.rs"]
mod checks_group;
checks_tests!();
#[macro_use]
#[path = "main/tasks.rs"]
mod tasks_group;
tasks_tests!();
#[macro_use]
#[path = "main/limits.rs"]
mod limits_group;
limits_tests!();
#[macro_use]
#[path = "main/review.rs"]
mod review_group;
review_tests!();
#[macro_use]
#[path = "main/talk.rs"]
mod talk_group;
talk_tests!();
