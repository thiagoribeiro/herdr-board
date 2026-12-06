//! Limits and linking, the login environment, merge, notifications and plan mode: one `mod` line for each of its test files.
macro_rules! limits {
    () => {
        mod limits;
        mod limits_more;
        mod limits_rest;
        mod limits_review;
        mod limits_tokens;
        mod linking;
        mod login_env;
        mod machine_order;
        mod machine_order_found;
        mod merge;
        mod merge_rest;
        mod model_refused;
        mod notify;
        mod old_names;
        mod old_suggestions;
        mod plan;
        mod plan_handoff;
        mod plan_modes;
        mod plan_more;
        mod plan_rest;
        mod plan_sandbox;
        mod plan_steps;
        mod plan_untouched;
    };
}
