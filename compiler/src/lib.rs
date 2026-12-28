//! Hotplot's compiler: the text of .plot files <-> a graph of Desmos. All in memory: who calls it reads and writes the files.
mod arrange;
mod back;
mod build;
mod bytes;
mod check;
mod declaration;
mod differ;
mod formula;
mod fragile;
mod functions;
mod graphs;
mod groups;
mod importer;
mod json;
mod load;
mod names;
mod parts;
mod project;
mod python;
mod rename;
mod room;
mod short;
mod shorten;
mod signs;
mod steps;
mod syntax;
mod texts;
mod tidy;
mod tree;
mod types;
pub mod service;

/// what a web page calls: a request of `service` and its answer, both JSON
#[cfg(feature = "web")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn call(request: &str) -> String {
    service::call(request)
}
