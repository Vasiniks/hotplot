//! A row of a source, taken apart into numbers, names, texts and signs.
use super::words::{BUILTINS, WORDS, is_builtin, yields};
use crate::python::close_matches;
use crate::signs::{ALONE, GREEK, SIGNS, TYPED, is_letter};
use crate::tree::{Node, Str, Tree, builtin, num};

/// what stands at a place of a row, before anything is made of it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raw {
    Space,
    Comment,
    /// a \ at the end of the row
    GoesOn,
    Text,
    Num,
    Name,
    /// \phi, \le ...
    Latex,
    /// ≤, → ...
    Typed,
    Sign,
}

/// what stands at a place of a row, and where that ends; None: nothing that can be read
pub fn scan(row: &str, at: usize) -> Option<(Raw, usize)> {
    let rest = &row[at..];
    let b = rest.as_bytes();
    let run = |from: usize, fits: fn(&u8) -> bool| b[from.min(b.len())..].iter().take_while(|c| fits(c)).count();
    let digits = |from| run(from, u8::is_ascii_digit);
    let first = rest.chars().next()?;
    let (kind, size) = match first {
        ' ' | '\t' => (Raw::Space, run(0, |c| matches!(c, b' ' | b'\t'))),
        '#' => (Raw::Comment, b.len()),
        '\\' => {
            let after = rest[1..].trim_start_matches([' ', '\t']);
            if after.is_empty() || after.starts_with('#') {
                (Raw::GoesOn, b.len())
            } else {
                (Raw::Latex, Some(run(1, u8::is_ascii_alphabetic)).filter(|&n| n > 0)? + 1)
            }
        }
        '"' => (Raw::Text, closed_text(rest)?),
        '0'..='9' => {
            let whole = digits(0);
            let part = if b.get(whole) == Some(&b'.') { digits(whole + 1) } else { 0 };
            let point = part > 0 || b.get(whole) == Some(&b'.') && b.get(whole + 1) != Some(&b'.');
            (Raw::Num, whole + usize::from(point) + part)
        }
        '.' if digits(1) > 0 => (Raw::Num, 1 + digits(1)),
        c if is_letter(c) => {
            let start = c.len_utf8();
            let index = if b.get(start) == Some(&b'_') { run(start + 1, u8::is_ascii_alphanumeric) } else { 0 };
            (Raw::Name, start + if index > 0 { 1 + index } else { run(start, u8::is_ascii_alphanumeric) })
        }
        c if TYPED.iter().any(|&(t, _)| t == c) => (Raw::Typed, c.len_utf8()),
        _ => (Raw::Sign, ["...", "..", "->", "==", "!=", "<=", ">="].iter().find(|s| rest.starts_with(**s)).map_or_else(
            || "-+*/^=<>(),;.:[]'".contains(first).then_some(1),
            |s| Some(s.len()),
        )?),
    };
    Some((kind, at + size))
}

/// what stands in the quotes
pub fn said(text: &str) -> String {
    let (mut out, mut letters) = (String::new(), text[1..text.len() - 1].chars());
    while let Some(c) = letters.next() {
        out.push(match c {
            '\\' => letters.next().map_or('\\', |c| if c == 'n' { '\n' } else { c }),
            c => c,
        });
    }
    out
}

/// does a \n stand in this text?
pub fn has_break(text: &str) -> bool {
    let mut letters = text.chars();
    while let Some(c) = letters.next() {
        if c == '\\' && letters.next() == Some('n') {
            return true;
        }
    }
    false
}

/// how long a text in quotes is that starts here
fn closed_text(s: &str) -> Option<usize> {
    let size = open_text(s);
    s[size..].starts_with('"').then_some(size + 1)
}

/// the same without its closing quote: up to that, or up to a \ with nothing behind it
pub fn open_text(s: &str) -> usize {
    let mut letters = s.char_indices().skip(1);
    while let Some((at, c)) = letters.next() {
        if c == '"' || c == '\\' && letters.next().is_none() {
            return at;
        }
    }
    s.len()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Num,
    Text,
    Name,
    Sign,
    End,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub what: What,
    pub text: Str,
    pub line: usize,
}

impl Token {
    pub fn new(what: What, text: &str, line: usize) -> Self {
        Token { what, text: text.into(), line }
    }

    pub fn is(&self, text: &str) -> bool {
        &*self.text == text
    }

    pub fn is_any(&self, texts: &[&str]) -> bool {
        texts.contains(&&*self.text)
    }

    pub fn is_name(&self) -> bool {
        self.what == What::Name
    }

    pub fn is_word(&self, text: &str) -> bool {
        self.is_name() && self.is(text)
    }

    pub fn is_sign(&self, text: &str) -> bool {
        self.what == What::Sign && self.is(text)
    }

    /// what it does to the number of open brackets
    pub fn opens(&self) -> isize {
        match (self.what, &*self.text) {
            (What::Sign, "(" | "[") => 1,
            (What::Sign, ")" | "]") => -1,
            _ => 0,
        }
    }
}

/// (kind, text) of what `scan` found; None for what says nothing; Err: what is wrong with it
pub fn token(raw: Raw, text: &str) -> Result<Option<(What, Str)>, String> {
    if matches!(raw, Raw::Space | Raw::Comment) || matches!(text, "\\left" | "\\right") {
        return Ok(None);
    }
    let said: Str = match raw {
        Raw::Typed => TYPED.iter().find(|(t, _)| text.starts_with(*t)).map_or(text, |(_, s)| s).into(),
        Raw::Latex => {
            let word = &text[1..];
            let greek = || GREEK.iter().find(|(w, _)| *w == word).map(|(_, letter)| Str::from(letter.to_string()));
            let own = || (is_builtin(word) || yields(word) || WORDS.contains(&word)).then(|| word.into());
            match SIGNS.iter().find(|(w, _)| *w == word).map(|(_, s)| Str::from(*s)).or_else(greek).or_else(own) {
                Some(said) => said,
                None => {
                    let known = GREEK.iter().map(|(w, _)| *w).chain(SIGNS.iter().map(|(w, _)| *w)).chain(BUILTINS);
                    let near = close_matches(word, known, 1, 0.7);
                    return Err(format!("there is no \\{word} here") + &near.first().map_or_else(
                        || ": \\ writes a Greek letter such as \\phi, or goes on in the next line".into(),
                        |near| format!(" (did you mean \\{near}?)"),
                    ));
                }
            }
        }
        Raw::Sign if text == ".." => "...".into(), // [1..5] is [1...5], as Desmos writes it
        Raw::Name if text.contains('_') => text.replace('_', "").into(), // U_All is UAll
        _ => text.into(),
    };
    let what = match raw {
        Raw::Num => What::Num,
        Raw::Text => What::Text,
        _ if said.starts_with(char::is_alphabetic) => What::Name,
        _ => What::Sign,
    };
    let said = ALONE.iter().find(|(letter, _)| **letter == *said).map_or(said, |(_, word)| (*word).into());
    Ok(Some((what, said)))
}

/// `"#ff8800"` in a formula is rgb(255, 136, 0); None: no color
pub fn colored(text: &str) -> Option<Tree> {
    let digits = text.strip_prefix('#').filter(|d| matches!(d.len(), 3 | 6) && d.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let part = |k: usize| {
        let two = if digits.len() == 6 { digits[2 * k..2 * k + 2].to_string() } else { digits[k..k + 1].repeat(2) };
        num(&u8::from_str_radix(&two, 16).unwrap_or(0).to_string())
    };
    Some(builtin("rgb", (0..3).map(part).collect()))
}

/// the inside of latex "...": `${name}` is a name of the source
pub fn marked(text: &str) -> Tree {
    use crate::tree::{Piece, name};
    let (mut pieces, mut plain, mut at) = (vec![], 0, 0);
    while let Some(start) = text[at..].find("${").map(|n| n + at) {
        match name_in_braces(&text[start..]) {
            Some((size, n)) => {
                if start > plain {
                    pieces.push(Piece::Text(text[plain..start].into()));
                }
                pieces.push(Piece::Name(name(n.replace('_', ""))));
                at = start + size;
                plain = at;
            }
            None => at = start + 1,
        }
    }
    if plain < text.len() {
        pieces.push(Piece::Text(text[plain..].into()));
    }
    Tree::new(Node::Latex(pieces))
}

/// `${name}` or `${n_ame}` at the start of a text: (how long that is, the name as it is written)
pub fn name_in_braces(s: &str) -> Option<(usize, &str)> {
    let inside = s.strip_prefix("${")?;
    let (kind, size) = scan(inside, 0)?;
    (kind == Raw::Name && inside[size..].starts_with('}')).then(|| (size + 3, &inside[..size]))
}
