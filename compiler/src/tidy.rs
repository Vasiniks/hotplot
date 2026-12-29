//! The standard layout (plugin/skills/hotplot/manual/language.md, "Style"): spacing, indentation, one branch a line. Comments and line breaks
//! stay, and the program means the same: it is read again and compared.
use crate::build::{Refused, compile};
use crate::declaration::say_the_same;
use crate::json;
use crate::project::{Files, Project, Texts};
use crate::python::{is_space, len, plain_line_ends, rstrip, strip};
use crate::signs::ALONE;
use crate::syntax::{Line, Mistake, Raw, Result, Token, What, WIDE, heads_part, EMPTY, MARK, indent_of, is_curve, is_syntax, is_type, is_typed, lines_and_groups, lines_of, looks_defined, loops_with_equals, quote, quoted, read, rows_in_texts, said, scan, settled, today, token, unwrap};
use crate::tree::Str;
use indexmap::IndexMap;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// a longer row is broken after a comma
const NARROW: usize = 100;

fn sign(text: &str) -> Token {
    Token::new(What::Sign, text, 0)
}

/// a name that is no word of the language
fn is_own(t: &Token) -> bool {
    t.is_name() && !is_syntax(&t.text)
}

fn is_word_of_ours(t: &Token) -> bool {
    t.is_name() && is_syntax(&t.text)
}

fn is_any_sign(t: &Token, signs: &[&str]) -> bool {
    t.what == What::Sign && t.is_any(signs)
}

/// may brackets behind it belong to it? var(list) is a function, too
fn takes_brackets(t: &Token) -> bool {
    is_own(t) || t.is_word("var")
}

/// 2(a + b), 2x and (a + b)(c + d) with their *
fn signed(tokens: &[Token]) -> Vec<Token> {
    if let [first, .., last] = tokens
        && tokens.len() > 2
        && first.is_name()
        && first.is_any(&["wait", "period"])
        && last.is_name()
        && last.is_any(&["ms", "s"])
    {
        let mut out = signed(&tokens[..tokens.len() - 1]);
        out.push(last.clone()); // wait 350 ms
        return out;
    }
    let mut out: Vec<Token> = vec![];
    let said = is_typed(tokens) || heads_part(tokens); // point P = ..., part button(...)
    for t in tokens {
        if let Some(last) = out.last().filter(|_| !(said && out.len() == 1)) {
            let closed = is_any_sign(last, &[")", "]"]);
            if is_own(t) && (last.what == What::Num || is_own(last) || closed) || t.is_sign("(") && (last.what == What::Num || closed) {
                out.push(sign("*"));
            }
        }
        out.push(t.clone());
    }
    without_brackets(out)
}

/// 2 * (a) is 2 * a: no brackets around one name or number (those of a call stay)
fn without_brackets(mut out: Vec<Token>) -> Vec<Token> {
    let mut n = 0;
    while n + 2 < out.len() {
        let is_needed = n > 0 && (takes_brackets(&out[n - 1]) || is_any_sign(&out[n - 1], &[")", "]", "'"]) || out[n - 1].what == What::Num);
        if out[n].is_sign("(") && out[n + 2].is_sign(")") && matches!(out[n + 1].what, What::Name | What::Num) && !is_needed {
            out.remove(n + 2);
            out.remove(n);
            n = n.saturating_sub(2);
            continue;
        }
        n += 1;
    }
    out
}

/// the tokens as a text with standard spacing
fn spaced(tokens: &[Token]) -> String {
    let (mut out, mut before, mut of_number): (String, Option<Token>, bool) = (String::new(), None, false); // of_number: after the minus of a number
    for t in signed(tokens) {
        let is_tight = |t: &Token| is_any_sign(t, &["^", ".", "...", "'"]);
        let no_gap = before.as_ref().is_none_or(|last| {
            is_any_sign(last, &["(", "["])
                || is_any_sign(&t, &[")", "]", ",", ";", ":"])
                || of_number
                || is_tight(&t)
                || is_tight(last)
                || is_any_sign(&t, &["(", "["]) && (takes_brackets(last) || is_any_sign(last, &[")", "]"]))
        });
        if !no_gap {
            out.push(' ');
        }
        out.push_str(&t.text);
        let starts = before.as_ref().is_none_or(|last| last.what == What::Sign && !last.is_any(&[")", "]"]) || is_word_of_ours(last));
        of_number = t.is_sign("-") && starts;
        before = Some(t);
    }
    out
}

struct Row {
    tokens: Vec<Token>,
    /// or the \ at its end
    comment: String,
}

/// None: a row that is the middle of a text
fn tokens_of(row: &str) -> Option<Row> {
    let (mut tokens, mut at) = (vec![], 0);
    while at < row.len() {
        let (raw, end) = scan(row, at)?;
        let text = &row[at..end];
        if matches!(raw, Raw::Comment | Raw::GoesOn) {
            return Some(Row { tokens, comment: rstrip(text).into() });
        }
        if let Some((what, said)) = token(raw, text).ok()? {
            let stays = ALONE.iter().any(|(letter, _)| *letter == text) || what == What::Name && raw == Raw::Name; // π and U_All stay
            tokens.push(Token::new(what, if stays { text } else { &said }, 0));
        }
        at = end;
    }
    Some(Row { tokens, comment: String::new() })
}

fn padded(columns: usize, text: &str) -> String {
    format!("{}{text}", " ".repeat(columns))
}

/// the rows of a choice, one for each branch; None: there is no choice outside of brackets
fn branches(tokens: &[Token]) -> Option<Vec<Vec<Token>>> {
    let (mut rows, mut depth, mut found) = (vec![vec![]], 0, false);
    for t in tokens {
        depth += t.opens();
        found |= t.is_word("then") && depth == 0;
        if t.is_word("else") && depth == 0 && rows.last().is_some_and(|row| !row.is_empty()) {
            rows.push(vec![]);
        }
        if let Some(row) = rows.last_mut() {
            row.push(t.clone());
        }
    }
    (found && rows.len() > 1).then_some(rows)
}

/// the rows of name = if ... then ... else ..., always laid out; None: no such choice, or one too long for its lines
fn expanded(tokens: &[Token], at: usize) -> Option<Vec<String>> {
    let mut depth = 0;
    let start = tokens.iter().enumerate().position(|(n, t)| {
        let is_it = depth == 0 && t.is_word("if") && (n == 0 || is_any_sign(&tokens[n - 1], &["=", "->"]));
        depth += t.opens();
        is_it
    })?;
    let inner = at + if start > 0 { 4 } else { 0 };
    let (mut rows, mut row): (Vec<(usize, Vec<Token>)>, Vec<Token>) = (vec![], vec![]);
    if start > 0 {
        rows.push((at, tokens[..start].to_vec()));
    }
    let (mut n, mut depth, mut waits) = (start, 0, false); // waits: an `if` whose `then` hasn't come yet
    while n < tokens.len() {
        let t = &tokens[n];
        depth += t.opens();
        match &*t.text {
            "then" if depth == 0 && t.is_name() => {
                if !waits {
                    return None;
                }
                rows.push((inner, std::mem::take(&mut row)));
                waits = false;
            }
            "else" if depth == 0 && t.is_name() => {
                if waits {
                    return None;
                }
                rows.push((inner + 4, std::mem::take(&mut row)));
                if tokens.get(n + 1).is_some_and(|next| !next.is("if")) {
                    rows.push((inner, vec![t.clone()]));
                    n += 1;
                    continue;
                }
            }
            "if" if depth == 0 && t.is_name() => {
                if waits || !row.is_empty() && !matches!(&row[..], [one] if one.is_word("else")) {
                    return None;
                }
                waits = true;
            }
            _ => {}
        }
        row.push(t.clone());
        n += 1;
    }
    if waits {
        return None;
    }
    rows.push((inner + 4, row));
    let laid: Vec<String> = rows.into_iter().map(|(a, r)| padded(a, &spaced(&r))).collect();
    laid.iter().all(|r| len(r) <= WIDE).then_some(laid)
}

/// go = a -> 1, b -> 2: a row for each thing that happens
fn one_each(tokens: &[Token], at: usize) -> Option<Vec<String>> {
    let mut depth = 0;
    let start = tokens.iter().position(|t| {
        depth += t.opens();
        t.is_sign("=") && depth == 0
    })?;
    let (mut depth, mut arrows, mut rows): (isize, usize, Vec<Vec<Token>>) = (0, 0, vec![vec![]]);
    for t in &tokens[start + 1..] {
        depth += t.opens();
        if t.is_name() && depth == 0 && t.is_any(&["if", "with", "for", "match"]) {
            return None;
        }
        arrows += usize::from(t.is_sign("->") && depth == 0);
        if let Some(row) = rows.last_mut() {
            row.push(t.clone());
        }
        if t.is_sign(",") && depth == 0 {
            rows.push(vec![]);
        }
    }
    if arrows < 2 || rows.iter().any(Vec::is_empty) {
        return None;
    }
    let head = padded(at, &spaced(&tokens[..=start]));
    Some(std::iter::once(head).chain(rows.iter().map(|r| padded(at + 4, &spaced(r)))).collect())
}

/// a row that is too long, broken after commas inside of its widest brackets; a matrix after each of its rows
fn filled(tokens: &[Token], at: usize) -> Option<Vec<String>> {
    if at + len(&spaced(tokens)) <= NARROW {
        return None;
    }
    type Ends = HashMap<usize, Vec<usize>>;
    let (mut opened, mut spans, mut commas, mut semis): (Vec<usize>, Vec<(usize, usize)>, Ends, Ends) = Default::default();
    for (n, t) in tokens.iter().enumerate() {
        if t.opens() > 0 {
            opened.push(n);
        } else if t.opens() < 0 {
            spans.extend(opened.pop().map(|a| (n - a, a)));
        } else if let (true, Some(a)) = (t.is_sign(","), opened.last()) {
            commas.entry(*a).or_default().push(n);
        } else if let (true, Some(a)) = (t.is_sign(";"), opened.last()) {
            semis.entry(*a).or_default().push(n);
        }
    }
    let (wide, a) = spans.into_iter().filter(|(_, a)| commas.contains_key(a) || semis.contains_key(a)).max()?;
    if 2 * wide < tokens.len() {
        return None; // it wouldn't get much shorter
    }
    let of_matrix = semis.get(&a);
    let ends = of_matrix.or(commas.get(&a))?;
    let mut cuts = of_matrix.map(|_| a + 1).into_iter().chain(ends.iter().map(|n| n + 1)).chain([tokens.len()]);
    let (mut rows, mut start, mut end): (Vec<&[Token]>, usize, usize) = (vec![], 0, cuts.next()?);
    for cut in cuts {
        if of_matrix.is_some() || at + if rows.is_empty() { 0 } else { 4 } + len(&spaced(&tokens[start..cut])) > NARROW {
            rows.push(&tokens[start..end]);
            start = end;
        }
        end = cut;
    }
    rows.push(&tokens[start..]);
    let laid = rows.iter().enumerate().map(|(n, r)| {
        let is_minus = n > 0 && r.first().is_some_and(|t| t.what == What::Sign && !t.is_any(&["(", "["]));
        padded(at + if n > 0 { 4 } else { 0 }, &if is_minus { behind(&sign("("), r) } else { spaced(r) })
    });
    (rows.len() > 1).then(|| laid.collect())
}

/// the tokens as they are written behind another one
fn behind(before: &Token, tokens: &[Token]) -> String {
    let all: Vec<Token> = std::iter::once(before).chain(tokens).cloned().collect();
    spaced(&all)[before.text.len()..].into()
}

/// a line of words with others under it: folder "Title", when a > 1, Title, part button(...)
fn holds_lines(x: &Line) -> bool {
    let is_name = |t: &Token| matches!(t.what, What::Name | What::Text);
    let first = x.tokens.first();
    first.is_some_and(|t| t.is_any(&["folder", "when"]))
        || heads_part(&x.tokens)
        || !x.under.is_empty() && first.is_some_and(|t| !is_syntax(&t.text) && !t.is("ticker")) && x.tokens.iter().all(is_name)
}

/// types: {line: "point"}. on: writes that in front of the name defined there; not on: takes such words away
fn with_types(text: &str, file: &Str, types: &BTreeMap<usize, String>, on: bool) -> Result<String> {
    let mut rows: Vec<String> = text.split('\n').map(String::from).collect();
    let mut open: Vec<Rc<Line>> = lines_of(text, file)?;
    let is_word = |s: &str| matches!(s, "var" | "fcn" | "action") || is_type(s);
    while let Some(x) = open.pop() {
        if x.starts("sequence") {
            continue;
        }
        if holds_lines(&x) {
            open.extend(x.under.iter().cloned());
            continue;
        }
        let row = &rows[x.number - 1];
        let Some((said, rest)) = types_in_front(row, &is_word) else { continue };
        let mut rest = rest.to_string();
        let bare = if x.starts("action") { bare_action(&rest) } else { None }; // action go   with its steps under it
        let without: Vec<Token> = x.tokens.iter().filter(|t| !is_word(&t.text)).cloned().collect();
        if !looks_defined(&x.tokens) && !looks_defined(&without) && bare.is_none() {
            continue;
        }
        if let Some((name, comment)) = bare {
            rest = format!("{name} ={comment}");
        }
        if said.split(' ').any(|word| word == "var") {
            continue; // that isn't a type: it says that actions change this
        }
        let word = if on { types.get(&x.number).map(String::as_str) } else { Some("") };
        if let Some(word) = word {
            let gap = if word.is_empty() { "" } else { " " };
            rows[x.number - 1] = padded(indent_of(&rows[x.number - 1]), &format!("{word}{gap}{rest}"));
        }
    }
    Ok(rows.join("\n"))
}

/// "point P = ..." -> ("point ", "P = ..."): the types in front of a name; None: no name stands there
fn types_in_front<'a>(row: &'a str, is_word: &dyn Fn(&str) -> bool) -> Option<(&'a str, &'a str)> {
    let row = &row[indent_of(row)..];
    let mut ends = vec![0]; // where the name could start
    let mut at = 0;
    while let Some(size) = row[at..].find(' ').filter(|size| is_word(&row[at..at + size])) {
        at += size;
        at += indent_of(&row[at..]);
        ends.push(at);
    }
    let starts_name = |at: &&usize| row[**at..].starts_with(|c: char| c == '_' || !c.is_ascii() || c.is_ascii_alphabetic());
    ends.iter().rev().find(starts_name).map(|&at| row.split_at(at))
}

/// "go(a)  # comment" -> ("go(a)", "  # comment"); None: more than that stands there
fn bare_action(rest: &str) -> Option<(&str, &str)> {
    let name = rest.len() - rest.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_').len();
    if name == 0 {
        return None;
    }
    let is_end = |s: &str| s.is_empty() || s.trim_start_matches(' ').starts_with('#');
    let mut end = name;
    if let Some(inside) = rest[name..].trim_start_matches(' ').strip_prefix('(') {
        let size = inside.find(['(', ')']).filter(|&size| inside[size..].starts_with(')'))?;
        end = rest.len() - inside.len() + size + 1;
    }
    is_end(&rest[end..]).then(|| rest.split_at(end))
}

/// a program that stands alone, with the pictures of the playground's examples
struct Alone(Texts);

const PICTURES: [&str; 1] = ["pictures/star.png"];

impl Files for Alone {
    fn text(&self, name: &str) -> Option<String> {
        self.0.text(name)
    }

    fn picture(&self, name: &str) -> Option<String> {
        PICTURES.contains(&name).then(String::new)
    }

    fn place(&self, name: &str) -> String {
        self.0.place(name)
    }
}

/// the tidy text with the type in front of every name, or without; the graph stays the same
pub fn tell_types(text: &str, on: bool, file: &str) -> Result<String> {
    let file: Str = file.into();
    let compiled = |text: &str| {
        let files = Alone(Texts::from_iter([("main.plot".to_string(), text.to_string())]));
        let project = Project::new(&files)?;
        let mut done = compile(&project)?;
        Ok((done.graph(&project, false)?, done.words_by_line("main.plot")))
    };
    let (before, types) = compiled(text).map_err(|Refused(said)| {
        let first = said.split('\n').next().unwrap_or("");
        let (line, message) = match first.strip_prefix("main.plot:").and_then(|s| s.split_once(": ")) {
            Some((line, message)) => (line.parse().unwrap_or(1), message.to_string()),
            None => (1, first.replace("main.plot", "the program")),
        };
        Mistake { message, file: file.clone(), line }
    })?;
    let new = tidy(&with_types(text, &file, &types, on)?, &file)?;
    let after: std::result::Result<_, Refused> = compiled(&new);
    if after.is_ok_and(|(after, _)| json::equal(&after.into(), &before.into())) {
        return Ok(new);
    }
    let message = "the types would change what this program means, so it was left alone (please report this)";
    Err(Mistake { message: message.into(), file, line: 1 })
}

/// some files of a project as they will be, and the others as they are
struct Changed<'a> {
    files: &'a dyn Files,
    new: &'a IndexMap<Str, String>,
}

impl Files for Changed<'_> {
    fn text(&self, name: &str) -> Option<String> {
        self.new.get(name).cloned().or_else(|| self.files.text(name))
    }

    fn picture(&self, name: &str) -> Option<String> {
        self.files.picture(name)
    }

    fn place(&self, name: &str) -> String {
        self.files.place(name)
    }
}

/// The files of a project with the missing types (and the words of today, and `for k = list` for `for k in list`), and nothing else changed:
/// [(file, its new text, how many lines are new)]. The graph stays the same
pub fn types_into(files: &dyn Files, folder: &str) -> std::result::Result<Vec<(Str, String, usize)>, Refused> {
    let project = Project::new(files)?;
    let mut done = compile(&project)?;
    let before = done.graph(&project, false)?;
    let mut missing: IndexMap<Str, Vec<(usize, String, bool)>> = done.parts.loops.iter().map(|(file, _)| file).chain(done.parts.words.iter().map(|(file, ..)| file)).map(|file| (file.clone(), vec![])).collect();
    for (d, word) in done.untyped().into_iter().chain(done.changed().into_iter().map(|d| (d, "var".to_string()))) {
        missing.entry(d.at.file.clone()).or_default().push((d.at.line, word, d.type_word.is_some()));
    }
    let mut new: IndexMap<Str, String> = IndexMap::new();
    for (file, those) in missing {
        let text = files.text(&file).unwrap_or_default();
        let mut rows: Vec<String> = text.split('\n').map(String::from).collect();
        for (line, word, instead) in those {
            let row = &mut rows[line - 1];
            let at = indent_of(row);
            let old = if instead { row[at..].find(' ').map_or(0, |n| n + row[at + n..].len() - row[at + n..].trim_start_matches(' ').len()) } else { 0 };
            row.replace_range(at..at + old, &format!("{word} "));
        }
        let text = words_of_today(&texts_of_today(&loops_with_equals(&rows.join("\n")), &file)?, &file)?;
        new.insert(file, text);
    }
    let changed = Changed { files, new: &new };
    let project = Project::new(&changed)?;
    let mut done = compile(&project)?;
    let after = done.graph(&project, false)?;
    if !json::equal(&after.into(), &before.into()) || !done.untyped().is_empty() || !done.changed().is_empty() || !done.parts.loops.is_empty() || done.parts.words.iter().any(|(.., word)| &**word != "#") {
        return Err(Refused(format!("{folder}:1: the types would change the graph, so the files were left alone (please report this)")));
    }
    let many = |file: &Str, new: &str| {
        let old = files.text(file).unwrap_or_default();
        old.split('\n').zip(plain_line_ends(new).split('\n')).filter(|(a, b)| a != b).count()
    };
    Ok(new.iter().map(|(file, text)| (file.clone(), text.clone(), many(file, text))).collect())
}

/// ## a note -> quote "a note"; a text goes on in the next line as it stands, without \n and without a \ at the end
fn texts_of_today(text: &str, file: &Str) -> Result<String> {
    let (mut open, groups) = lines_and_groups(text, file)?;
    let (mut notes, mut bare) = (HashMap::new(), HashSet::new());
    while let Some(x) = open.pop() {
        open.extend(x.under.iter().cloned());
        if x.note.is_some() {
            notes.insert(x.number, x);
        } else if x.said.is_none() && matches!(&x.tokens[..], [one] if one.what == What::Text) && x.under.is_empty() {
            bare.insert(x.number);
        }
    }
    let told = |text: &str, at: usize| quoted(text, at).map(|s| settled(&s)).map_err(|message| Mistake { message, file: file.clone(), line: 1 });
    let mut new: HashMap<usize, Option<String>> = HashMap::new(); // row number -> what stands there now
    let mut k = 0;
    while let Some(group) = groups.get(k) {
        k += 1;
        let (first, mut last, mut goes_on) = (group.first, group.last, group.goes_on);
        if group.old == ["##"] {
            let note = notes.get(&first).and_then(|x| Some((x.note.as_ref()?, x.indent)));
            new.insert(first, note.map(|(note, at)| told(&unwrap(note), at)).transpose()?); // the others have run on in the first one
            continue;
        }
        if !group.old.iter().any(|&sign| sign == "\\" || sign == "\\n") && !bare.contains(&first) {
            continue;
        }
        let mut row = group.row.clone();
        while goes_on && let Some(more) = groups.get(k) {
            row = format!("{} {}", rstrip(&row), more.row.trim_start_matches(' ')); // a line that went on is one line: `filled` breaks it where it is too long
            (last, goes_on) = (more.last, more.goes_on);
            k += 1;
        }
        let (pad, mut now, mut comment, mut at) = (indent_of(&row), String::new(), String::new(), 0);
        while let Some((raw, end)) = scan(&row, at) {
            match raw {
                Raw::Text => now += &quote(&said(&row[at..end])),
                Raw::Comment if bare.contains(&first) => comment = padded(pad, &row[at..end]) + "\n",
                _ => now += &row[at..end],
            }
            at = end;
        }
        let laid = if bare.contains(&first) { told(&said(&strip(&now).replace(MARK, "\n")), pad)? } else { settled(&now) };
        new.extend((first + 1..=last).map(|n| (n, None)));
        new.insert(first, Some(comment + &laid));
    }
    let rows = text.split('\n').enumerate().filter_map(|(n, row)| new.remove(&(n + 1)).unwrap_or_else(|| Some(row.into())));
    Ok(rows.collect::<Vec<_>>().join("\n"))
}

/// number a = 1 -> num a = 1, points p = [...] -> list p = [...]
fn words_of_today(text: &str, file: &Str) -> Result<String> {
    let mut rows: Vec<String> = text.split('\n').map(String::from).collect();
    let mut open = lines_of(text, file)?;
    while let Some(x) = open.pop() {
        open.extend(x.under.iter().cloned());
        let row = &mut rows[x.number - 1];
        let at = indent_of(row);
        if let Some((old, new)) = x.said.as_deref().and_then(|old| Some((old, today(old)?))).filter(|(old, _)| row[at..].starts_with(old)) {
            row.replace_range(at..at + old.len(), new);
        }
    }
    Ok(rows.join("\n"))
}

/// draw p = (1, 2) -> p = (1, 2) with `show: yes` under it; what can only be drawn just loses its `draw`
fn shown(text: &str, file: &Str) -> Result<String> {
    fn flat(lines: &[Rc<Line>], out: &mut Vec<Rc<Line>>) {
        for x in lines {
            out.push(x.clone());
            if !x.tokens.first().is_some_and(|t| t.is_any(&["enum", "record", "table"])) {
                flat(&x.under, out); // there `draw` is a name like any other
            }
        }
    }
    let mut rows: Vec<String> = text.split('\n').map(String::from).collect();
    let mut all = vec![];
    flat(&lines_of(text, file)?, &mut all);
    let (mut more, mut gone): (HashMap<usize, String>, HashSet<usize>) = (HashMap::new(), HashSet::new());
    let says = |y: &Line, words: &[&str]| y.tokens.len() >= words.len() && y.tokens.iter().zip(words).all(|(t, word)| t.is(word));
    for (n, x) in all.iter().enumerate() {
        if x.starts("every") {
            rows[x.number - 1] = as_ticker(&rows[x.number - 1]);
            for y in x.under.iter().filter(|y| says(y, &["minStep", ":"])) {
                rows[y.number - 1] = rows[y.number - 1].replacen("minStep", "period", 1);
            }
        }
        for y in x.under.iter().filter(|y| !x.tokens.is_empty() && !x.starts("folder") && y.tokens.len() == 3 && says(y, &["hidden", ":", "yes"])) {
            rows[y.number - 1] = rows[y.number - 1].replace("hidden", "show").replacen("yes", "no", 1);
        }
        if !x.starts("draw") || x.tokens.get(1).is_some_and(|t| t.what == What::Sign && !t.is_any(&["(", "[", "-"])) {
            continue;
        }
        let row = rows[x.number - 1].clone();
        let (indent, rest) = row.split_at(indent_of(&row));
        if let Some(rest) = rest.strip_prefix("draw").filter(|rest| rest.starts_with(' ')) {
            rows[x.number - 1] = format!("{indent}{}", rest.trim_start_matches(' '));
        }
        let ts: Vec<Token> = x.tokens[1..].iter().filter(|t| !t.is_any(&["var", "fcn"])).cloned().collect();
        if !ts.first().is_some_and(Token::is_name) || is_curve(&ts) || !looks_defined(&ts) {
            continue;
        }
        let not_shown: Vec<usize> = x.under.iter().map(|y| y.number).filter(|&line| strip(&rows[line - 1]) == "show: no").collect();
        if !not_shown.is_empty() && x.under.iter().any(|y| y.starts("label")) {
            gone.extend(not_shown); // only its text is seen
            continue;
        }
        let option = x.under.iter().find(|y| y.tokens.get(1).is_some_and(|t| t.is(":")));
        let next = option.or_else(|| all[n + 1..].iter().find(|y| y.indent <= x.indent));
        let mut end = next.map_or(rows.len(), |y| y.number - 1);
        let says_nothing = |row: &str| strip(row).is_empty() || strip(row).starts_with('#');
        while option.is_none() && says_nothing(&rows[end - 1]) {
            end -= 1;
        }
        more.insert(end, padded(option.map_or(x.indent + 4, |y| y.indent), "show: yes"));
    }
    let kept = rows.into_iter().enumerate().flat_map(|(n, row)| [(!gone.contains(&(n + 1))).then_some(row), more.remove(&(n + 1))]);
    Ok(kept.flatten().collect::<Vec<_>>().join("\n"))
}

/// `every tick` is how a ticker was written once
fn as_ticker(row: &str) -> String {
    let is_letter = |c: char| c.is_alphanumeric() || c == '_';
    for (at, _) in row.match_indices("every") {
        let after = &row[at + 5..];
        let rest = after.trim_start_matches(' ');
        if let Some(rest) = rest.strip_prefix("tick").filter(|rest| after.starts_with(' ') && !rest.starts_with(is_letter) && !row[..at].ends_with(is_letter)) {
            return format!("{}ticker{rest}", &row[..at]);
        }
    }
    row.into()
}

/// the text in the standard layout. types: write them in front of every name (true), take them away (false), or leave them
pub fn retold(text: &str, types: Option<bool>, file: &str) -> Result<String> {
    types.map_or_else(|| tidy(text, file), |on| tell_types(text, on, file))
}

/// the text in the standard layout
pub fn tidy(text: &str, file: &str) -> Result<String> {
    // what can't be told in this layout stays as it is
    let file: Str = file.into();
    laid_out(text, &file, true, true).or_else(|_| laid_out(text, &file, true, false)).or_else(|_| laid_out(text, &file, false, false))
}

/// a definition, drawing, folder ... of the source
struct Stands {
    /// the row of the one before it in its folder
    before: Option<usize>,
    is_note: bool,
    is_folder: bool,
    /// where its rows start in the new text: with the comments above it, and without
    placed: (usize, usize),
}

/// what stands in a row of the source that starts a line
struct Head {
    indent: usize,
    old_indent: usize,
    /// is it a row of a table?
    in_table: bool,
}

#[derive(Default)]
struct Layout {
    heads: BTreeMap<usize, Head>,
    stands: BTreeMap<usize, Stands>,
}

impl Layout {
    /// folder: do definitions stand here?
    fn walk(&mut self, lines: &[Rc<Line>], depth: usize, in_table: bool, folder: bool) {
        let mut before = None;
        for x in lines {
            self.heads.insert(x.number, Head { indent: 4 * depth, old_indent: x.indent, in_table });
            let is_folder = holds_lines(x);
            if folder && !(depth > 0 && x.tokens.len() > 1 && x.tokens[1].is(":") && x.tokens[0].is_name()) {
                self.stands.insert(x.number, Stands { before, is_note: x.is_quote(), is_folder: is_folder && !heads_part(&x.tokens), placed: (0, 0) });
                before = Some(x.number);
            }
            self.walk(&x.under, depth + 1, x.starts("table") && x.tokens.len() == 2, is_folder);
        }
    }

    /// an empty line around what takes several rows, and never two of them. end: where the last comments start
    fn aired(&self, out: Vec<String>, end: usize) -> Vec<String> {
        let after: HashMap<usize, usize> = self.stands.iter().rev().filter_map(|(k, x)| Some((x.before?, *k))).collect();
        let is_large = |x: &Stands, k: &usize| {
            let (_, start) = x.placed;
            let next = after.get(k).map_or_else(
                || {
                    // the last of its folder: up to whatever comes after, less indented or not
                    let indent = |row: &str| len(row) - len(row.trim_start_matches(is_space));
                    let depth = out.get(start).map_or(0, |row| indent(row));
                    (start + 1..end).find(|&n| !strip(&out[n]).is_empty() && indent(&out[n]) <= depth).unwrap_or(end.max(start + 1))
                },
                |next| self.stands[next].placed.0,
            );
            out[start.min(out.len())..next.min(out.len())].iter().filter(|r| !strip(r).is_empty()).count() > 1
        };
        let large: HashSet<usize> = self.stands.iter().filter(|(k, x)| is_large(x, k)).map(|(k, _)| *k).collect();
        let mut air = HashSet::new();
        for (k, x) in &self.stands {
            let Some(before) = x.before.filter(|before| !self.stands[before].is_note || x.is_folder) else { continue }; // the first one; what stands under its note
            let heads_large = x.is_note && after.get(k).is_some_and(|next| large.contains(next));
            if large.contains(&before) && !self.stands[&before].is_note || large.contains(k) && !x.is_note || x.is_folder || heads_large {
                let (from, to) = x.placed;
                if out[from..to].iter().all(|r| !r.is_empty()) {
                    air.insert(from);
                }
            }
        }
        let mut done: Vec<String> = vec![];
        for (n, row) in out.into_iter().enumerate() {
            let after_text = done.last().is_some_and(|r| !r.is_empty());
            if air.contains(&n) && after_text {
                done.push(String::new());
            }
            if !row.is_empty() || done.last().is_some_and(|r| !r.is_empty()) {
                done.push(row);
            }
        }
        done
    }
}

/// choices: every if ... then ... else gets its rows; breaks: long rows are broken, and empty lines stand around what is large
fn laid_out(text: &str, file: &Str, choices: bool, breaks: bool) -> Result<String> {
    let before = read(text, file)?;
    let text = shown(&words_of_today(&texts_of_today(&loops_with_equals(&text.replace("\r\n", "\n")), file)?, file)?, file)?;
    let (lines, groups) = lines_and_groups(&text, file)?;
    let inside = rows_in_texts(&groups);
    let is_whole = |n: usize| inside.contains(&n) || inside.contains(&(n + 1));
    let rows: Vec<&str> = text.split('\n').enumerate().map(|(n, r)| if is_whole(n + 1) { r } else { rstrip(r) }).collect();
    let mut layout = Layout::default();
    layout.walk(&lines, 0, false, true);
    let starts: Vec<usize> = layout.heads.keys().copied().collect();
    let (mut out, mut comments): (Vec<String>, Vec<&str>) = (vec![], vec![]);
    let flush = |out: &mut Vec<String>, comments: &mut Vec<&str>, indent| {
        out.extend(comments.drain(..).map(|c| if c.is_empty() { String::new() } else { padded(indent, c) }));
    };
    let mut number = 0;
    while number < rows.len() {
        number += 1;
        let Some(head) = layout.heads.get(&number) else {
            comments.push(strip(rows[number - 1])); // an empty line or a comment by itself: it belongs to what follows
            continue;
        };
        let new = head.indent;
        let from = out.len();
        flush(&mut out, &mut comments, new);
        let stands = layout.stands.get_mut(&number);
        let is_definition = stands.is_some();
        if let Some(stands) = stands {
            stands.placed = (from, out.len());
        }
        let after = starts[starts.partition_point(|&h| h <= number)..].first().copied().unwrap_or(rows.len() + 1);
        let mut end = after - 1;
        while end > number && !inside.contains(&end) && (strip(rows[end - 1]).is_empty() || strip(rows[end - 1]).starts_with('#')) {
            end -= 1;
        }
        let block = &rows[number - 1..end];
        number = end;
        if head.in_table {
            out.extend(block.iter().map(|r| if strip(r).is_empty() { String::new() } else { padded(new, strip(r)) }));
            continue;
        }
        let Some(parts) = block.iter().map(|r| tokens_of(r)).collect::<Option<Vec<Row>>>() else {
            let far = |r: &&str| if strip(r).is_empty() { format!("{EMPTY}{r}") } else { padded((indent_of(r) + new).saturating_sub(head.old_indent), r.trim_start_matches(' ')) };
            out.push(padded(new, block[0].trim_start_matches(' '))); // a text over several rows
            out.extend(block[1..].iter().map(far));
            continue;
        };
        if parts.iter().all(|p| p.comment.is_empty()) {
            let whole: Vec<Token> = parts.iter().flat_map(|p| p.tokens.iter().cloned()).collect();
            let mut laid = if choices { expanded(&whole, new) } else { None };
            if laid.is_none() && breaks {
                laid = if is_definition { one_each(&whole, new) } else { None };
                if laid.is_none() && (parts.len() == 1 || block.iter().any(|r| len(r) > NARROW)) {
                    laid = filled(&whole, new);
                }
            }
            if laid.is_none() && parts.len() > 1 && !parts[0].tokens.last().is_some_and(|t| t.is("=")) {
                let rows = branches(&whole).into_iter().flatten().enumerate();
                let split: Vec<String> = rows.map(|(k, r)| padded(new + if k > 0 { 4 } else { 0 }, &spaced(&r))).collect();
                laid = Some(split).filter(|split| !split.is_empty() && split.iter().all(|r| len(r) <= WIDE));
            }
            if let Some(laid) = laid {
                out.extend(laid);
                continue;
            }
        }
        for (k, (r, Row { tokens, comment })) in block.iter().zip(&parts).enumerate() {
            let at = if k == 0 { new } else { (new + indent_of(r)).saturating_sub(head.old_indent) };
            let first = tokens.first();
            let said = match first {
                Some(first) if k > 0 && first.what == What::Sign => {
                    // is it the minus of a number, or does it take from the row above?
                    let last = parts[..k].iter().rev().find_map(|p| p.tokens.last());
                    let is_open = last.is_none_or(|t| t.what == What::Sign && !t.is_any(&[")", "]"]) || is_word_of_ours(t));
                    let front = if is_open { sign("(") } else { Token::new(What::Name, "a", 0) };
                    behind(&front, tokens).trim_start_matches(is_space).to_string()
                }
                _ => spaced(tokens),
            };
            let gap = match (comment.is_empty() || tokens.is_empty(), comment.starts_with('#') || k > 0) {
                (true, _) => "",
                (false, true) => "  ",
                (false, false) => " ",
            };
            out.push(padded(at, &format!("{said}{gap}{comment}")));
        }
    }
    let end = out.len();
    flush(&mut out, &mut comments, 0);
    if breaks {
        out = layout.aired(out, end);
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    let done = out.join("\n").replace(EMPTY, "") + "\n";
    if !say_the_same(&read(&done, file)?, &before) {
        let message = "Tidy up would change what this program means, so it left it alone (please report this)";
        return Err(Mistake { message: message.into(), file: file.clone(), line: 1 });
    }
    Ok(done)
}
