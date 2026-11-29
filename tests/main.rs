//! The one test program: every tests/ file is a module, compiled and linked once. A `mod` line goes in the group of its area (tests/main/), the guard checks it.
mod common;
mod far;
mod move_home;
mod review_kit;
mod takeover_kit;

/// Each group is tests/main/<group>.rs, a `macro_rules! <group>` of its area's `mod` lines, run here at the root so the
/// modules keep their names. A new group is one more name in the `groups!(…)` line below (the guard reads that line).
macro_rules! groups {
    ($($g:ident),*) => {
        #[macro_use]
        mod main { $( #[macro_use] mod $g; )* }
        $( $g!(); )*
    };
}
groups!(agents, board, checks, tasks, limits, review, talk);
