//! How deep the compiler may walk into itself. A formula with brackets in brackets in brackets needs a step of the stack for
//! each, and a browser has little of it (and ends the program when it is used up). So the walks count their steps, and stop
//! in time: what they give then is worth nothing, and whoever started the work asks `used_up` and says so in words.
use std::cell::Cell;

pub const TOO_DEEP: &str = "a formula has too many brackets inside each other, or is too long: give its parts names of their own";

/// steps of walks through trees
const STEPS: usize = if cfg!(target_family = "wasm") { 1600 } else { 6000 };

/// steps of a formula of Desmos's that is read, for each pair of brackets: reading takes more of the stack than walking
const BRACKETS: usize = if cfg!(target_family = "wasm") { 4 } else { 1 };

/// the parts of one sum or product, which lie one inside the other
const PARTS: usize = if cfg!(target_family = "wasm") { 5000 } else { usize::MAX };

thread_local! {
    static NOW: Cell<usize> = const { Cell::new(0) };
    static USED_UP: Cell<bool> = const { Cell::new(false) };
}

/// so many steps, for as long as this lives
pub struct Step(usize);

impl Drop for Step {
    fn drop(&mut self) {
        NOW.set(NOW.get() - self.0);
    }
}

/// None: there is no room left
pub fn enter() -> Option<Step> {
    take(1)
}

pub fn enter_brackets() -> Option<Step> {
    take(BRACKETS)
}

fn take(steps: usize) -> Option<Step> {
    if NOW.get() + steps > STEPS {
        USED_UP.set(true);
        return None;
    }
    NOW.set(NOW.get() + steps);
    Some(Step(steps))
}

/// one part more of a sum or product
pub fn has_room_for(parts: &mut usize) -> bool {
    *parts += 1;
    if *parts > PARTS {
        USED_UP.set(true);
    }
    *parts <= PARTS
}

/// was there too little room since the last time this was asked?
pub fn used_up() -> bool {
    USED_UP.replace(false)
}
