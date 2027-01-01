//! Runs Desmos graphs without Desmos: as a program (command.rs, window.rs) or in a web page (web.rs). See docs/engine.md
#![cfg_attr(target_arch = "wasm32", allow(dead_code))] // comparing runs, printing values and the like is for the program only
pub mod chance;
mod areas;
mod below;
mod boxes;
mod check;
mod climb;
mod code;
mod colour;
#[cfg(not(target_arch = "wasm32"))]
pub mod command;
mod complain;
mod crew;
mod curves;
mod desk;
mod doc;
mod edit;
mod extra;
mod field;
mod formula;
mod complex;
mod film;
mod fit;
mod flat;
mod frame;
mod glyphs;
mod gpu;
mod graph;
mod grips;
mod icons;
mod js;
mod interest;
#[allow(dead_code)] // the window has to show it
mod keypad;
mod labels;
mod live;
mod look;
mod maths;
mod menus;
mod menus3;
mod models;
mod mouse;
mod num;
mod numbers;
mod panel;
mod paper;
mod parse;
mod pen;
mod pictures;
mod play;
mod plots;
mod pool;
mod print;
#[cfg(not(target_arch = "wasm32"))]
mod reel;
mod row;
mod rows;
mod run;
mod reader;
mod scene;
mod rolled;
mod abreast;
mod carry;
mod cube;
mod solid;
mod spell;
mod space;
mod tint;
mod tokens;
mod spin;
mod verdict;
mod shapes;
mod shade;
mod twofold;
mod shown;
mod fold;
mod fonts;
mod longer;
mod slope;
mod sound;
mod stage;
mod versions;
mod waves;
mod table;
mod things;
mod tiles;
#[cfg(target_arch = "wasm32")]
mod traced;
mod value;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(not(target_arch = "wasm32"))]
mod window;
mod words;

#[global_allocator]
static POOL: pool::Pool = pool::Pool;

/// something the person should know, though everything goes on
fn tell(text: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{text}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::warn_1(&text.into());
}
/// what can't go on: the program ends, the page says it
fn give_up(why: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        eprintln!("hotplot-engine: {why}");
        std::process::exit(1);
    }
    #[cfg(target_arch = "wasm32")]
    web::give_up(why);
}
