//! What the reference gets from Python itself: how it writes texts and numbers, and difflib's nearest names.
use serde_json::Value;
use std::collections::HashMap;

/// `str.isspace` of one letter
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}

pub fn rstrip(s: &str) -> &str {
    s.trim_end_matches(is_space)
}

/// how many letters (not bytes)
pub fn len(s: &str) -> usize {
    if s.is_ascii() { s.len() } else { s.chars().count() }
}

/// the first n letters
pub fn head(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(at, _)| &s[..at])
}

/// `str.splitlines`
pub fn split_lines(s: &str) -> Vec<&str> {
    let (mut out, mut start, mut letters) = (vec![], 0, s.char_indices().peekable());
    while let Some((at, c)) = letters.next() {
        if !matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            continue;
        }
        out.push(&s[start..at]);
        start = at + c.len_utf8();
        if c == '\r' && letters.next_if(|&(_, next)| next == '\n').is_some() {
            start += 1;
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// a file as Python reads it: every kind of line end is \n
pub fn plain_line_ends(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

fn is_printable(c: char) -> bool {
    !(c.is_control()
        || c.is_whitespace() && c != ' '
        || matches!(c, '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{e000}'..='\u{f8ff}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e00ff}' | '\u{f0000}'..))
}

/// `repr` of a text
pub fn repr(s: &str) -> String {
    let mut out = String::new();
    repr_into(s, &mut out);
    out
}

pub fn repr_into(s: &str, out: &mut String) {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    out.push(quote);
    for c in s.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\\' => out.push_str("\\\\"),
            c if c == quote => out.extend(['\\', c]),
            c if is_printable(c) => out.push(c),
            c if (c as u32) < 0x100 => out.push_str(&format!("\\x{:02x}", c as u32)),
            c if (c as u32) < 0x10000 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push_str(&format!("\\U{:08x}", c as u32)),
        }
    }
    out.push(quote);
}

/// `str` of what json gave, texts in it in quotes
pub fn value_repr(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => repr(s),
        Value::Array(xs) => format!("[{}]", xs.iter().map(value_repr).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("{}: {}", repr(k), value_repr(v))).collect::<Vec<_>>().join(", ")),
    }
}

/// `f"{v:.10g}"`
pub fn ten_digits(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return if v == 0.0 { "0" } else { "inf" }.into();
    }
    let (digits, power) = scientific(&format!("{v:.9e}"));
    let trim = |s: &str| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() };
    if (-4..10).contains(&power) { trim(&format!("{v:.*}", (9 - power) as usize)) } else { format!("{}e{}{:02}", trim(&digits), sign_of(power), power.abs()) }
}

/// `repr` of a float: the shortest digits that give it back
pub fn float_repr(v: f64) -> String {
    if !v.is_finite() {
        return if v.is_nan() { "NaN" } else if v > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let (digits, power) = scientific(&format!("{v:e}"));
    if (-4..16).contains(&power) {
        let s = format!("{v}");
        if s.contains('.') { s } else { s + ".0" }
    } else {
        format!("{digits}e{}{:02}", sign_of(power), power.abs())
    }
}

/// "1.5e-7" -> ("1.5", -7)
fn scientific(s: &str) -> (String, i32) {
    let (digits, power) = s.split_once('e').unwrap_or((s, "0"));
    (digits.to_string(), power.parse().unwrap_or(0))
}

fn sign_of(power: i32) -> char {
    if power < 0 { '-' } else { '+' }
}

/// `difflib.get_close_matches`: the n names nearest to a word, the nearest first
pub fn close_matches<S: AsRef<str>>(word: &str, names: impl IntoIterator<Item = S>, n: usize, cutoff: f64) -> Vec<String> {
    let nearness = Nearness::to(word);
    let mut found: Vec<(f64, S)> = names.into_iter().filter_map(|name| nearness.of(name.as_ref(), cutoff).map(|r| (r, name))).collect();
    found.sort_by(|(a, x), (b, y)| b.total_cmp(a).then_with(|| y.as_ref().cmp(x.as_ref())));
    found.into_iter().take(n).map(|(_, name)| name.as_ref().to_string()).collect()
}

/// `difflib.SequenceMatcher` for one word and many others
struct Nearness {
    word: Vec<char>,
    places: HashMap<char, Vec<usize>>,
    counts: HashMap<char, usize>,
}

impl Nearness {
    fn to(word: &str) -> Self {
        let word: Vec<char> = word.chars().collect();
        let mut places: HashMap<char, Vec<usize>> = HashMap::new();
        for (n, &c) in word.iter().enumerate() {
            places.entry(c).or_default().push(n);
        }
        let counts = places.iter().map(|(&c, at)| (c, at.len())).collect();
        if word.len() >= 200 {
            places.retain(|_, at| at.len() <= word.len() / 100 + 1);
        }
        Nearness { word, places, counts }
    }

    fn of(&self, other: &str, cutoff: f64) -> Option<f64> {
        let a: Vec<char> = other.chars().collect();
        let whole = a.len() + self.word.len();
        let ratio = |same: usize| if whole == 0 { 1.0 } else { 2.0 * same as f64 / whole as f64 };
        if ratio(a.len().min(self.word.len())) < cutoff {
            return None;
        }
        let mut left = self.counts.clone();
        let common = a.iter().filter(|c| left.get_mut(c).is_some_and(|n| std::mem::replace(n, n.saturating_sub(1)) > 0)).count();
        if ratio(common) < cutoff {
            return None;
        }
        let r = ratio(self.same(&a, (0, a.len()), (0, self.word.len())));
        (r >= cutoff).then_some(r)
    }

    /// how many letters stand in both, in stretches of the same order
    fn same(&self, a: &[char], (a0, a1): (usize, usize), (b0, b1): (usize, usize)) -> usize {
        let (mut i0, mut j0, mut size) = (a0, b0, 0);
        let mut lengths: HashMap<usize, usize> = HashMap::new();
        for (i, c) in a.iter().enumerate().take(a1).skip(a0) {
            let mut now = HashMap::new();
            for &j in self.places.get(c).into_iter().flatten().filter(|&&j| (b0..b1).contains(&j)) {
                let k = 1 + j.checked_sub(1).and_then(|before| lengths.get(&before)).unwrap_or(&0);
                now.insert(j, k);
                if k > size {
                    (i0, j0, size) = (i + 1 - k, j + 1 - k, k);
                }
            }
            lengths = now;
        }
        while i0 > a0 && j0 > b0 && a[i0 - 1] == self.word[j0 - 1] {
            (i0, j0, size) = (i0 - 1, j0 - 1, size + 1);
        }
        while i0 + size < a1 && j0 + size < b1 && a[i0 + size] == self.word[j0 + size] {
            size += 1;
        }
        if size == 0 {
            return 0;
        }
        size + self.same(a, (a0, i0), (b0, j0)) + self.same(a, (i0 + size, a1), (j0 + size, b1))
    }
}

/// `re.sub(r"\\(['\"\\])", r"\1", s)`
pub fn without_backslashes(s: &str) -> String {
    let (mut out, mut letters) = (String::with_capacity(s.len()), s.chars().peekable());
    while let Some(c) = letters.next() {
        let next = if c == '\\' { letters.next_if(|c| matches!(c, '\'' | '"' | '\\')) } else { None };
        out.push(next.unwrap_or(c));
    }
    out
}
