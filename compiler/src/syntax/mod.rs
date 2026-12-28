//! The text of a .plot file <-> declarations. `write(read(text))` is the same program again.
//! The language itself: plugin/skills/hotplot.
mod file;
mod lines;
mod reader;
mod token;
mod words;
mod write;

pub use file::{flat_group, read, settle, unwrap};
pub use lines::{Line, heads_part, indent_of, is_typed, lines_and_groups, lines_of, looks_defined, loops_with_equals, rows_in_texts};
pub use reader::{bind, is_curve};
pub use token::{Raw, Token, What, colored, name_in_braces, said, scan, token};
pub use words::*;
pub use write::{flat, is_block, not_a_value, quote, quoted, settled, show, show_in, sum_parts, write, write_one};

use crate::tree::Str;

/// what is wrong with a source, and where; file "": nowhere in particular
#[derive(Clone, Debug)]
pub struct Mistake {
    pub message: String,
    pub file: Str,
    pub line: usize,
}

impl Mistake {
    pub fn anywhere(message: impl Into<String>) -> Self {
        Mistake { message: message.into(), file: "".into(), line: 0 }
    }
}

impl std::fmt::Display for Mistake {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.file.is_empty() { f.write_str(&self.message) } else { write!(f, "{}:{}: {}", self.file, self.line, self.message) }
    }
}

pub type Result<T> = std::result::Result<T, Mistake>;
