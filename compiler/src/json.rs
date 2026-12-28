//! JSON as Python reads and writes it: its words for what is wrong, its way to write numbers, and 1 == 1.0.
use crate::python::{float_repr, len};
use serde_json::{Map, Number, Value};

pub type Object = Map<String, Value>;
const DEEPEST: usize = 300;

/// `json.loads`; the error is the text of Python's own one
pub fn parse(text: &str) -> Result<Value, String> {
    let mut p = Parser { text, at: 0, depth: 0 };
    p.space();
    let value = p.value()?;
    p.space();
    if p.at < text.len() { Err(p.wrong("Extra data", p.at)) } else { Ok(value) }
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn wrong(&self, message: &str, at: usize) -> String {
        let before = &self.text[..at];
        let row = before.rfind('\n').map_or(before, |n| &before[n + 1..]);
        format!("{message}: line {} column {} (char {})", before.matches('\n').count() + 1, len(row) + 1, len(before))
    }

    fn next(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.next(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn value(&mut self) -> Result<Value, String> {
        let rest = &self.text[self.at..];
        match self.next() {
            Some(b'"') => return Ok(Value::String(self.string()?)),
            Some(open @ (b'{' | b'[')) => {
                if self.depth == DEEPEST {
                    return Err(self.wrong("Too many brackets inside each other", self.at));
                }
                self.depth += 1;
                let value = if open == b'{' { self.object() } else { self.list() };
                self.depth -= 1;
                return value;
            }
            _ => {}
        }
        for (word, value) in [("null", Value::Null), ("true", Value::Bool(true)), ("false", Value::Bool(false))] {
            if rest.starts_with(word) {
                self.at += word.len();
                return Ok(value);
            }
        }
        let size = number_at(rest).ok_or_else(|| self.wrong("Expecting value", self.at))?;
        let number = plain_number(&rest[..size]).ok_or_else(|| self.wrong("Expecting value", self.at))?;
        self.at += size;
        Ok(Value::Number(number))
    }

    fn object(&mut self) -> Result<Value, String> {
        let mut out = Object::new();
        self.at += 1;
        self.space();
        if self.next() == Some(b'}') {
            self.at += 1;
            return Ok(Value::Object(out));
        }
        loop {
            if self.next() != Some(b'"') {
                return Err(self.wrong("Expecting property name enclosed in double quotes", self.at));
            }
            let key = self.string()?;
            self.space();
            if self.next() != Some(b':') {
                return Err(self.wrong("Expecting ':' delimiter", self.at));
            }
            self.at += 1;
            self.space();
            out.insert(key, self.value()?);
            if self.closes(b'}')? {
                return Ok(Value::Object(out));
            }
        }
    }

    fn list(&mut self) -> Result<Value, String> {
        let mut out = vec![];
        self.at += 1;
        self.space();
        if self.next() == Some(b']') {
            self.at += 1;
            return Ok(Value::Array(out));
        }
        loop {
            out.push(self.value()?);
            if self.closes(b']')? {
                return Ok(Value::Array(out));
            }
        }
    }

    /// behind an entry: the end, or a comma and the next one
    fn closes(&mut self, end: u8) -> Result<bool, String> {
        self.space();
        let next = self.next();
        if next != Some(end) && next != Some(b',') {
            return Err(self.wrong("Expecting ',' delimiter", self.at));
        }
        self.at += 1;
        if next != Some(end) {
            self.space();
        }
        Ok(next == Some(end))
    }

    fn string(&mut self) -> Result<String, String> {
        let begin = self.at;
        let mut out = String::new();
        let mut letters = self.text[begin + 1..].char_indices().map(|(n, c)| (n + begin + 1, c));
        while let Some((at, c)) = letters.next() {
            match c {
                '"' => {
                    self.at = at + 1;
                    return Ok(out);
                }
                '\\' => {}
                c if c < ' ' => return Err(self.wrong("Invalid control character at", at)),
                c => {
                    out.push(c);
                    continue;
                }
            }
            let Some((_, escaped)) = letters.next() else { break };
            out.push(match escaped {
                '"' | '\\' | '/' => escaped,
                'b' => '\x08',
                'f' => '\x0c',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'u' => {
                    let first = self.hex(at + 2).ok_or_else(|| self.wrong("Invalid \\uXXXX escape", at + 1))?;
                    letters.nth(3);
                    let second = if (0xd800..0xdc00).contains(&first) && self.text[at + 6..].starts_with("\\u") { self.hex(at + 8) } else { None };
                    match second {
                        Some(low @ 0xdc00..0xe000) => {
                            letters.nth(5);
                            char::from_u32(0x10000 + ((first - 0xd800) << 10) + (low - 0xdc00)).unwrap_or(char::REPLACEMENT_CHARACTER)
                        }
                        _ => char::from_u32(first).unwrap_or(char::REPLACEMENT_CHARACTER),
                    }
                }
                _ => return Err(self.wrong("Invalid \\escape", at)),
            });
        }
        Err(self.wrong("Unterminated string starting at", begin))
    }

    fn hex(&self, at: usize) -> Option<u32> {
        let digits = self.text.get(at..at + 4)?;
        if digits.bytes().all(|b| b.is_ascii_hexdigit()) { u32::from_str_radix(digits, 16).ok() } else { None }
    }
}

/// how long the number at the start of a text is
fn number_at(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let digits = |from: usize| b[from.min(b.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut at = usize::from(b.first() == Some(&b'-'));
    at += match b.get(at)? {
        b'0' => 1,
        b'1'..=b'9' => digits(at),
        _ => return None,
    };
    if b.get(at) == Some(&b'.') && digits(at + 1) > 0 {
        at += 1 + digits(at + 1);
    }
    if matches!(b.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(b.get(at + 1), Some(b'+' | b'-')));
        if digits(at + 1 + sign) > 0 {
            at += 1 + sign + digits(at + 1 + sign);
        }
    }
    Some(at)
}

/// a number the way Python would write it again
/// None: it is too large
fn plain_number(s: &str) -> Option<Number> {
    let text = if s.contains(['.', 'e', 'E']) { s.parse().map_or_else(|_| s.to_string(), float_repr) } else if s == "-0" { "0".into() } else { s.into() };
    text.parse().ok()
}

/// a value that came from another reader, with its numbers as Python writes them
pub fn plain(value: Value) -> Value {
    match value {
        Value::Number(n) => Value::Number(plain_number(n.as_str()).unwrap_or(n)),
        Value::Array(xs) => Value::Array(xs.into_iter().map(plain).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, plain(v))).collect()),
        other => other,
    }
}

/// `a == b` as Python sees it: 1, 1.0 and True are the same, and the order of keys says nothing
pub fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal(x, y)),
        (Value::Object(a), Value::Object(b)) => equal_objects(a, b),
        _ => a == b || matches!((number(a), number(b)), (Some(x), Some(y)) if x == y),
    }
}

pub fn equal_objects(a: &Object, b: &Object) -> bool {
    a.len() == b.len() && a.iter().all(|(k, x)| b.get(k).is_some_and(|y| equal(x, y)))
}

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::Number(n) => n.to_string().parse().ok(),
        _ => None,
    }
}

/// `json.dumps(v, ensure_ascii=False)`
pub fn dump(v: &Value) -> String {
    let mut out = String::new();
    write(v, &mut out, None, false);
    out
}

/// `json.dumps(v)`: only ASCII
pub fn dump_ascii(v: &Value) -> String {
    let mut out = String::new();
    write(v, &mut out, None, true);
    out
}

/// `json.dumps(v, indent=by, ensure_ascii=False)`
pub fn dump_indented(v: &Value, by: usize) -> String {
    let mut out = String::new();
    write(v, &mut out, Some((by, 0)), false);
    out
}

/// indent: (columns for each step, columns now)
fn write(v: &Value, out: &mut String, indent: Option<(usize, usize)>, ascii: bool) {
    let (open, close, many) = match v {
        Value::Null => return out.push_str("null"),
        Value::Bool(b) => return out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => return out.push_str(&n.to_string()),
        Value::String(s) => return write_text(s, out, ascii),
        Value::Array(xs) => ('[', ']', xs.len()),
        Value::Object(o) => ('{', '}', o.len()),
    };
    out.push(open);
    let inner = indent.map(|(by, now)| (by, now + by));
    let new_row = |out: &mut String, columns: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', columns));
    };
    let next = |out: &mut String, n: usize| match inner {
        Some((_, columns)) => {
            out.push_str(if n > 0 { "," } else { "" });
            new_row(out, columns);
        }
        None => out.push_str(if n > 0 { ", " } else { "" }),
    };
    match v {
        Value::Array(xs) => {
            for (n, x) in xs.iter().enumerate() {
                next(out, n);
                write(x, out, inner, ascii);
            }
        }
        Value::Object(o) => {
            for (n, (k, x)) in o.iter().enumerate() {
                next(out, n);
                write_text(k, out, ascii);
                out.push_str(": ");
                write(x, out, inner, ascii);
            }
        }
        _ => {}
    }
    if let (Some((_, columns)), true) = (indent, many > 0) {
        new_row(out, columns);
    }
    out.push(close);
}

fn write_text(s: &str, out: &mut String, ascii: bool) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            c if c < ' ' || ascii && !(' '..='~').contains(&c) => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
