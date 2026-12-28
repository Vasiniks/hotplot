//! How deep the compiler may walk into itself. A formula with brackets in brackets in brackets needs a step of the stack for
//! each, and a browser has little of it (and ends the program when it is used up). So the walks count their steps, and stop
//! in time: what they give then is worth nothing, and whoever started the work asks `used_up` and says so in words.
use std::cell::Cell;

pub const TOO_DEEP: &str = "a formula has too many brackets inside each other, or is too long: give its parts names of their own";

/// steps of walks through trees
const STEPS: usize = if cfg!(target_family = "wasm") { 1_000_000 } else { 6000 };

thread_local! {
    static NOW: Cell<usize> = const { Cell::new(0) };
    static USED_UP: Cell<bool> = const { Cell::new(false) };
}

/// one step, for as long as this lives
pub struct Step;

impl Drop for Step {
    fn drop(&mut self) {
        NOW.set(NOW.get() - 1);
    }
}

/// None: there is no room left
pub fn enter() -> Option<Step> {
    if NOW.get() >= STEPS {
        USED_UP.set(true);
        return None;
    }
    NOW.set(NOW.get() + 1);
    Some(Step)
}

/// was there too little room since the last time this was asked?
pub fn used_up() -> bool {
    USED_UP.replace(false)
}
