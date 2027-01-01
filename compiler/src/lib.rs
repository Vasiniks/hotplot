//! Hotplot's compiler: the text of .plot files <-> a graph of Desmos. All in memory: who calls it reads and writes the files.
mod arrange;
mod back;
pub mod build;
pub mod bytes;
mod check;
mod declaration;
pub mod differ;
mod formula;
mod fragile;
mod functions;
pub mod graphs;
mod groups;
pub mod importer;
pub mod json;
mod load;
mod names;
pub mod notebook;
mod parts;
pub mod project;
pub mod python;
mod rename;
mod room;
mod short;
mod shorten;
pub mod service;
pub mod settings;
mod signs;
mod steps;
mod syntax;
mod texts;
pub mod tidy;
mod tree;
mod types;

/// what a web page calls: a request of `service` and its answer, both JSON
#[cfg(feature = "web")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn call(request: &str) -> String {
    service::call(request)
}
