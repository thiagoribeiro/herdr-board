//! Chat, the check script, cleanup, the command line, the coordinator, disk space and the doctor: one `mod` line for each of its test files.
macro_rules! checks {
    () => {
        mod chat_only;
        mod chat_review;
        mod check_again;
        mod check_progress;
        mod check_progress_rest;
        mod check_progress_run;
        mod check_script;
        mod check_script_since;
        mod cleanup_in_use;
        mod cleanup_landed;
        mod cleanup_late;
        mod cleanup_owed;
        mod cleanup_retry;
        mod cleanup_space;
        mod cli;
        mod cli_rest;
        mod closing_note;
        mod context_folder;
        mod coordinator;
        mod coordinator_chat;
        mod coordinator_chat_more;
        mod coordinator_checkpoint;
        mod coordinator_economy;
        mod coordinator_levels;
        mod coordinator_messages;
        mod coordinator_place;
        mod coordinator_restart;
        mod coordinator_rules;
        mod coordinator_rules_profile;
        mod coordinator_sessions;
        mod coordinator_stop;
        mod detached_jobs;
        mod disk_space;
        mod disk_space_kept;
        mod disk_space_sweep;
        mod doctor;
        mod doctor_leftovers;
        mod doctor_settings;
    };
}
