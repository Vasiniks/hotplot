//! The rows of a file as a tree of lines: those indented below a line belong to it, and rows that go on are joined.
use super::Mistake;
use super::token::{Raw, Token, What, has_break, open_text, scan, token};
use super::words::{NOT_HERE, STEP, is_sum, is_syntax, is_type};
use crate::python::{head, repr, strip};
use crate::tree::Str;
use std::rc::Rc;

pub type Lines = Vec<Rc<Line>>;

#[derive(Clone, Debug)]
pub struct Line {
    pub indent: usize,
    pub number: usize,
    pub tokens: Vec<Token>,
    /// the rows of a `##` note
    pub note: Option<Vec<Str>>,
    pub under: Lines,
    /// name =  with actions under it
    pub does: bool,
    /// the type written in front of the name: point P = ...
    pub said: Option<Str>,
}

impl Line {
    fn new(indent: usize, number: usize, tokens: Vec<Token>) -> Self {
        Line { indent, number, tokens, note: None, under: vec![], does: false, said: None }
    }

    /// quote "a text", or the text by itself
    pub fn is_quote(&self) -> bool {
        self.note.is_some() || self.said.as_deref() == Some("quote")
    }

    /// is its first word this one?
    pub fn starts(&self, word: &str) -> bool {
        self.tokens.first().is_some_and(|t| t.is(word))
    }

    /// is its second word a colon?
    pub fn is_option_by_sign(&self) -> bool {
        self.tokens.get(1).is_some_and(|t| t.is(":"))
    }

    /// `word: ...`
    pub fn is_option(&self) -> bool {
        self.tokens.len() > 1 && self.tokens[0].is_name() && self.tokens[1].is_sign(":")
    }
}

pub const SIGNS_ON: [&str; 18] = ["+", "-", "*", "/", "^", ",", "==", "!=", "<", ">", "<=", ">=", ".", "...", "->", "=", ")", "]"];
const WORDS_ON: [&str; 7] = ["then", "else", "for", "with", "in", "and", "or"];
#[rustfmt::skip]
const ENDS_ON: [&str; 23] = ["and", "or", "not", "+", "-", "*", "/", "^", ",", "==", "!=", "<", ">", "<=", ">=", "=", "->", "then", "else", "in", "with", "for", "if"];

/// how many spaces a row starts with
pub fn indent_of(row: &str) -> usize {
    row.len() - row.trim_start_matches(' ').len()
}

/// what is read in one piece
pub struct Group {
    pub first: usize,
    pub last: usize,
    /// its rows as one, without a \ at the end
    pub row: String,
    /// the old signs in it
    pub old: Vec<&'static str>,
    /// does it end with \ ?
    pub goes_on: bool,
}

/// the rows that start in a text: nothing in them may change
pub fn rows_in_texts(groups: &[Group]) -> std::collections::HashSet<usize> {
    groups.iter().flat_map(|g| g.first + 1..=g.last).collect()
}

pub fn lines_of(text: &str, file: &Str) -> Result<Lines, Mistake> {
    Ok(lines_and_groups(text, file)?.0)
}

pub fn lines_and_groups(text: &str, file: &Str) -> Result<(Lines, Vec<Group>), Mistake> {
    let mut groups = vec![];
    let fail = |message: String, line: usize| Err(Mistake { message, file: file.clone(), line });
    let text = text.replace("\r\n", "\n");
    let rows: Vec<&str> = text.split('\n').collect();
    let mut opened: Vec<(usize, String)> = vec![]; // (line, "random(") the brackets that are open
    let mut out: Vec<Line> = vec![];
    let (mut depth, mut blank, mut more) = (0isize, true, false); // more: the line above ended with \ (it goes on here)
    let mut next = 0;
    while next < rows.len() {
        let mut row = std::borrow::Cow::from(rows[next]);
        next += 1;
        let first_row = next;
        let bare = strip(rows[next - 1]);
        if more && (bare.is_empty() || bare.starts_with('#')) {
            return fail("the line above ends with \\, so it must go on here".into(), next);
        }
        if bare.is_empty() {
            blank = true;
            continue;
        }
        let indent = indent_of(&row);
        if depth == 0 && row[indent..].starts_with('\t') {
            return fail("a tab: indent with spaces".into(), next);
        }
        if depth == 0 && bare.starts_with("##") {
            let note: Str = row[indent + 2..].into();
            match out.last_mut() {
                Some(Line { note: Some(notes), indent: before, .. }) if !blank && *before == indent => notes.push(note),
                _ => out.push(Line { note: Some(vec![note]), ..Line::new(indent, next, vec![]) }),
            }
            blank = false;
            groups.push(Group { first: next, last: next, row: row.into(), old: vec!["##"], goes_on: false });
            continue;
        }
        let (mut tokens, mut at, mut old) = (vec![], indent, vec![]);
        while at < row.len() {
            let Some((raw, end)) = scan(&row, at) else {
                if !row[at..].starts_with('"') {
                    let say = NOT_HERE.iter().find(|(sign, _)| row[at..].starts_with(sign)).map(|(_, say)| say.to_string());
                    return fail(say.unwrap_or_else(|| format!("cannot read {}", repr(head(&row[at..], 20)))), next);
                }
                let end = at + open_text(&row[at..]);
                if strip(&row[end..]) == "\\" && next < rows.len() {
                    row = format!("{}{}", &row[..end], rows[next].trim_start_matches(' ')).into(); // "a text \  goes on in the next line, without its indentation
                    next += 1;
                    old.push("\\");
                    continue;
                }
                let step = indent + if at > indent { STEP } else { 0 }; // a text goes on under its first line, one step further in than the row it starts in
                if end < row.len() || next == rows.len() || !strip(rows[next]).is_empty() && indent_of(rows[next]) < step {
                    let place = if at > indent { "four spaces further in" } else { "under its first one" };
                    return fail(format!("this text has no closing \" (it may go on in the next line, {place})"), next);
                }
                row = format!("{row}\n{}", after(rows[next], step)).into();
                next += 1;
                continue;
            };
            match raw {
                Raw::GoesOn => {
                    old.push("\\");
                    break;
                }
                Raw::Comment => old.push("#"),
                Raw::Text if has_break(&row[at..end]) => old.push("\\n"),
                _ => {}
            }
            match token(raw, &row[at..end]) {
                Ok(Some((what, text))) => tokens.push(Token { what, text, line: next }),
                Ok(None) => {}
                Err(wrong) => return fail(wrong, next),
            }
            at = end;
        }
        let goes_on = at < row.len();
        groups.push(Group { first: first_row, last: next, row: row[..at].into(), old, goes_on });
        if tokens.is_empty() && !goes_on {
            continue;
        }
        blank = false;
        let mut said = None;
        if depth == 0 && !more && tokens.last().is_some_and(|t| t.what == What::Text) {
            if tokens.len() == 2 && tokens[0].is_word("quote") {
                said = Some(tokens.remove(0).text);
            } else if tokens.len() == 1
                && !goes_on
                && let Some(last) = out.last_mut().filter(|last| matches!(&last.tokens[..], [one] if one.is_word("quote")) && indent > last.indent)
            {
                (last.tokens, last.said) = (tokens, Some("quote".into())); // quote  with its text under it
                continue;
            }
        }
        if depth == 0 && !more && is_typed(&tokens) {
            said = Some(tokens.remove(0).text); // everything below reads the line as if it weren't there
        }
        let mut on = depth > 0 || more;
        more = goes_on;
        if !on && !tokens.is_empty() && out.last().is_some_and(|last| !last.tokens.is_empty()) {
            on = belongs_to_last(&mut out, &tokens, indent, &row, &rows[next..]);
        }
        for (n, t) in tokens.iter().enumerate() {
            if t.is_sign(";") && !opened.last().is_some_and(|(_, what)| what.ends_with('[')) {
                return fail("no ; is needed: one statement a line".into(), t.line);
            }
            depth += t.opens();
            if t.opens() > 0 {
                let what = if n > 0 && tokens[n - 1].is_name() { tokens[n - 1].text.to_string() } else { String::new() };
                opened.push((t.line, what + &t.text));
            } else if t.opens() < 0 {
                opened.pop();
            }
        }
        match out.last_mut().filter(|_| on) {
            Some(last) => last.tokens.append(&mut tokens),
            None => out.push(Line { said, ..Line::new(indent, first_row, tokens) }),
        }
        if depth < 0 {
            return fail("a bracket closes that was never opened".into(), next);
        }
    }
    if more {
        return fail("the last line ends with \\, but nothing follows".into(), rows.len());
    }
    if depth > 0 {
        let (line, what) = &opened[0];
        return fail(format!("{what} is never closed: there is a {} missing", if what.ends_with('(') { ')' } else { ']' }), *line);
    }
    Ok((nested(out, file)?, groups))
}

/// a row without its first letters
fn after(row: &str, size: usize) -> &str {
    row.char_indices().nth(size).map_or("", |(at, _)| &row[at..])
}

/// does a row go on with the line above it, by how that ends or by how this starts? row, rest: this row and those after it
fn belongs_to_last(out: &mut [Line], tokens: &[Token], indent: usize, row: &str, rest: &[&str]) -> bool {
    let Some(last) = out.last_mut() else { return false };
    let first = &tokens[0];
    if last.tokens.last().is_some_and(|t| t.is(","))
        && first.is_any(&["if", "match"])
        && indent == last.indent
        && heads_block(tokens)
        && last.tokens.iter().any(|t| t.is("->"))
    {
        last.tokens.pop(); // a -> 1,  and then an `if` with lines under it: the comma says nothing
    }
    let last = &out[out.len() - 1];
    let end = &last.tokens[last.tokens.len() - 1];
    let block = heads_block(&last.tokens) && !(last.starts("if") && (declares(out) || among_steps(out)));
    let words = outside(&last.tokens);
    let case = words.contains(&"match") || tokens.len() > 1 && first.is("else") && tokens[1].is(":");
    let mut on = !case && indent > last.indent && (first.what == What::Sign && first.is_any(&SIGNS_ON) || first.is_name() && first.is_any(&WORDS_ON) && !block);
    on |= !case && indent == last.indent && first.is("else") && words.first() == Some(&"if") && !block;
    on |= indent == last.indent && first.is_word("for"); // no line can start with it: the loop of the value above
    let is = end.is("=");
    let mut step = is && tokens.len() > 1 && first.is_name() && tokens[1].is_sign("=");
    step |= is && tokens.len() == 1 && is_sum(&first.text); // sum by itself: its parts and loops stand around it
    let does = is && indent > last.indent && writes_below(std::iter::once(row).chain(rest.iter().copied()), last.indent);
    step |= does;
    on |= matches!(end.what, What::Sign | What::Name) && end.is_any(&ENDS_ON) && !(block && end.is_any(&["else", ":"])) && !step;
    if does && let Some(last) = out.last_mut() {
        last.does = true;
    }
    on
}

/// the lines, each under the one it belongs to
fn nested(flat: Vec<Line>, file: &Str) -> Result<Lines, Mistake> {
    let (mut top, mut open): (Lines, Vec<Line>) = (vec![], vec![]);
    let close = |open: &mut Vec<Line>, top: &mut Lines| {
        if let Some(line) = open.pop() {
            open.last_mut().map_or(top, |above| &mut above.under).push(Rc::new(line));
        }
    };
    for x in flat {
        while open.last().is_some_and(|last| last.indent >= x.indent) {
            close(&mut open, &mut top);
        }
        let level = open.last().map_or(&top, |above| &above.under);
        let fail = |message: &str| Err(Mistake { message: message.into(), file: file.clone(), line: x.number });
        if level.first().is_some_and(|y| y.indent != x.indent) {
            return fail("this line is indented differently from the lines it belongs to");
        }
        if open.is_empty() && x.indent > 0 {
            return fail("this line is indented, but nothing stands above it");
        }
        open.push(x);
    }
    while !open.is_empty() {
        close(&mut open, &mut top);
    }
    Ok(top)
}

/// does a -> stand in the lines that belong to a line indented by `indent`? (a click under a drawing is its option)
fn writes_below<'a>(rows: impl Iterator<Item = &'a str>, indent: usize) -> bool {
    let mut in_text = false; // a text that goes on from the row above
    for row in rows {
        let mut row = std::borrow::Cow::from(row);
        if in_text {
            let whole = format!("\"{row}");
            let end = open_text(&whole);
            let Some(rest) = whole[end..].strip_prefix('"') else { continue };
            row = format!("{}{rest}", " ".repeat(indent + 1)).into();
        }
        let bare = strip(&row);
        in_text = ends_in_text(bare);
        if bare.is_empty() || bare.starts_with('#') {
            continue;
        }
        if indent_of(&row) <= indent || bare.strip_prefix("click").is_some_and(|rest| rest.trim_start_matches(crate::python::is_space).starts_with(':')) {
            return false;
        }
        if arrow_outside_texts(bare) {
            return true;
        }
    }
    false
}

/// is there a text in this row that isn't closed in it?
fn ends_in_text(mut row: &str) -> bool {
    while let Some(at) = row.find(['"', '#']) {
        row = &row[at..];
        if row.starts_with('#') {
            return false;
        }
        match row[open_text(row)..].strip_prefix('"') {
            Some(rest) => row = rest,
            None => return true,
        }
    }
    false
}

fn arrow_outside_texts(mut row: &str) -> bool {
    let mut plain = String::new();
    while let Some(at) = row.find(['"', '#']) {
        plain.push_str(&row[..at]);
        row = &row[at..];
        if row.starts_with('#') {
            return plain.contains("->");
        }
        let end = open_text(row);
        row = row[end..].strip_prefix('"').unwrap_or(&row[end..]);
    }
    (plain + row).contains("->")
}

/// the words of a line that stand outside of brackets
pub fn outside(tokens: &[Token]) -> Vec<&str> {
    let (mut depth, mut words) = (0, vec![]);
    for t in tokens {
        depth += t.opens();
        if t.is_name() && depth == 0 {
            words.push(&*t.text);
        }
    }
    words
}

/// does the last line stand where definitions stand (so its `if` is a value, not a step of an action)?
fn declares(out: &[Line]) -> bool {
    let mut at = out[out.len() - 1].indent;
    for x in out.iter().rev() {
        if x.indent < at && !x.tokens.is_empty() {
            if !x.starts("folder") && !x.starts("when") && !is_title(&x.tokens) && !heads_part(&x.tokens) {
                return false;
            }
            at = x.indent;
        }
    }
    true
}

/// does the last line stand under `name =`, with names for parts above it? Then its `if` is the value, not a step of an action
fn among_steps(out: &[Line]) -> bool {
    let at = out[out.len() - 1].indent;
    out.iter().rev().find(|x| x.indent < at && !x.tokens.is_empty()).is_some_and(|head| head.tokens[head.tokens.len() - 1].is("=") && !head.does)
}

/// a line of words alone, or one text: with things under it, it is a folder
pub fn is_title(tokens: &[Token]) -> bool {
    match tokens {
        [] => false,
        [one] if one.what == What::Text => true,
        all => all.iter().all(|t| t.is_name() && !is_syntax(&t.text) && !t.is("ticker")),
    }
}

/// does a type stand in front of a definition? point P = ..., action go = ...
pub fn is_typed(tokens: &[Token]) -> bool {
    tokens.len() > 2 && tokens[0].is_name() && tokens[1].is_name() && is_type(&tokens[0].text) && looks_defined(&tokens[1..])
}

/// name = ... or name(a, b) = ...
pub fn looks_defined(tokens: &[Token]) -> bool {
    let [first, second, ..] = tokens else { return false };
    let mut k = 1;
    if second.is("(") {
        k = tokens.iter().skip(1).position(|t| t.is(")")).map_or(tokens.len(), |n| n + 1) + 1;
    }
    first.is_name() && tokens.get(k).is_some_and(|t| t.is("="))
}

/// part button(text, place):   with what it is made of under it
pub fn heads_part(tokens: &[Token]) -> bool {
    tokens.len() > 2 && tokens[0].is_word("part") && tokens[1].is_name() && tokens[2].is("(")
}

/// does this line open a block of statements?
fn heads_block(tokens: &[Token]) -> bool {
    let words = outside(tokens);
    let (first, last) = (&tokens[0], &tokens[tokens.len() - 1]);
    let named = tokens.len() > 1 && tokens[1].is_name();
    if heads_part(tokens) || first.is_word("sequence") && named || words.contains(&"match") {
        return true;
    }
    if last.is_sign(":") || first.is("else") && tokens.len() == 1 {
        return true;
    }
    if first.is_name() && first.is_any(&["enum", "table", "record"]) && named {
        return tokens.len() == 2;
    }
    first.is_name()
        && (first.is("ticker") && tokens.len() == 1
            || first.is_any(&["action", "every", "with", "folder", "when"])
            || first.is_any(&["if", "else"]) && !words.contains(&"then"))
}

/// for k in list -> for k = list, in the text itself: everything else stays as it is
pub fn loops_with_equals(text: &str) -> String {
    let mut rows: Vec<String> = text.split('\n').map(String::from).collect();
    let mut spots: Vec<(String, usize, usize)> = vec![];
    let mut in_text = false; // a text that goes on from the row above
    for (n, row) in rows.iter().enumerate() {
        let mut at = 0;
        if in_text {
            let whole = format!("\"{row}");
            let end = open_text(&whole);
            if !whole[end..].starts_with('"') {
                continue;
            }
            (at, in_text) = (end, false);
        }
        while at < row.len() {
            let Some((raw, end)) = scan(row, at) else {
                in_text = row[at..].starts_with('"');
                break;
            };
            if !matches!(raw, Raw::Space | Raw::Comment | Raw::GoesOn) {
                spots.push((row[at..end].into(), n, at));
            }
            at = end;
        }
    }
    let (mut found, mut now, mut depth) = (vec![], vec![], 0); // now: the brackets that are open around each loop whose names go on here
    for (i, (v, _, _)) in spots.iter().enumerate() {
        let has_in = spots.get(i + 2).is_some_and(|(v, _, _)| v == "in");
        match v.as_str() {
            "(" | "[" => depth += 1,
            ")" | "]" => {
                depth -= 1;
                while now.last().is_some_and(|&open| open > depth) {
                    now.pop();
                }
            }
            "for" if has_in => {
                found.push(i + 2);
                now.push(depth);
            }
            "for" | "with" | "then" | "else" if now.last() == Some(&depth) => {
                now.pop();
            }
            "," | ";" if now.last() == Some(&depth) && has_in => found.push(i + 2),
            _ => {}
        }
    }
    for i in found.into_iter().rev() {
        let (_, n, at) = spots[i];
        rows[n].replace_range(at..at + 2, "=");
    }
    rows.join("\n")
}
