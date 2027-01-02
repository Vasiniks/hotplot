//! Declarations and formulas -> the text of a source.
use super::lines::{SIGNS_ON, indent_of, lines_of, looks_defined};
use super::reader::is_curve;
use super::token::open_text;
use super::words::{MARK, RANGES, STEP, WIDE, is_syntax};
use crate::declaration::{Decl, Field, Kind, Var};
use crate::json;
use crate::python::{head, len, repr, rstrip};
use crate::room;
use crate::tree::{self, Binds, Node, Piece, Sign, Str, Tree, compare, each, names_in};
use Node::*;
use serde_json::Value;

/// how tightly the parts of a condition hold together: see level()
const LOGIC: u32 = 12;
/// what stands in a comparison, or between the dots of a range
const SUM: u32 = 30;
const PART: u32 = 70;

/// names given one after the other, as the `with`s they become: one for all that don't read each other
pub fn runs(binds: &Binds) -> Vec<Binds> {
    let mut out: Vec<Binds> = vec![vec![]];
    for (n, v) in binds {
        let last = &out[out.len() - 1];
        let read = names_in(v);
        if last.iter().any(|(m, _)| m == n || read.contains(m)) {
            out.push(vec![]);
        }
        let at = out.len() - 1;
        out[at].push((n.clone(), v.clone()));
    }
    out
}

/// how tightly a value holds together: what needs brackets inside what
fn level(x: &Node) -> u32 {
    match x {
        For(..) | With(..) => 0,
        When(..) => 10,
        Or(_) => 12,
        And(_) => 14,
        Not(_) => 16,
        Compare(..) | Differs(..) | In(..) => 20,
        Neg(_) | Op('+' | '-', ..) => 30,
        Op('*' | '/', ..) => 40,
        Op(..) => 60,
        _ => PART,
    }
}

/// what stands before the brackets, the brackets, and the items in them
fn in_brackets(x: &Node) -> Option<(String, char, &[Tree], char)> {
    Some(match x {
        Builtin(f, xs, _) if let Some((word, ..)) = sum_parts(f, xs) => (word.into(), '(', xs, ')'),
        Call(f, xs, _) | Builtin(f, xs, _) => (f.to_string(), '(', xs, ')'),
        Slope(f, xs) => (format!("{f}'"), '(', xs, ')'),
        Abs(a) => ("abs".into(), '(', std::slice::from_ref(a), ')'),
        List(xs) => (String::new(), '[', xs, ']'),
        Group(xs) => (String::new(), '(', xs, ')'),
        _ => return None,
    })
}

/// the text of a value, in one line
pub fn show(x: &Tree) -> String {
    show_in(x, 0)
}

/// the same with brackets around it if it holds together less than that
pub fn show_in(x: &Tree, least: u32) -> String {
    let mut out = String::new();
    put_in(x, least, &mut out);
    out
}

fn put_in(x: &Tree, least: u32, out: &mut String) {
    let paren = level(x) < least;
    if paren {
        out.push('(');
    }
    put(x, out);
    if paren {
        out.push(')');
    }
}

/// a value that starts in column `col` of a line indented by `base`; one that is too long for the line is laid out over several
pub fn show_at(x: &Tree, least: u32, base: usize, col: usize) -> String {
    let paren = level(x) < least;
    let mut s = flat(x);
    if col + len(&s) + 2 * usize::from(paren) > WIDE
        && let Some(_room) = room::enter()
    {
        s = tall(x, base, col + usize::from(paren));
    }
    if paren { format!("({s})") } else { s }
}

/// what holds back a value among others: brackets around a `for`, but not around the only one
fn put_items(xs: &[Tree], out: &mut String) {
    for (n, x) in xs.iter().enumerate() {
        out.push_str(if n > 0 { ", " } else { "" });
        put_in(x, if xs.len() == 1 || matches!(**x, Range(..)) { 0 } else { 10 }, out);
    }
}

/// a drawn equation or inequality: with = in place of ==
pub fn equation(x: &Tree) -> Option<String> {
    if let For(a, binds) | With(a, binds) = &**x {
        let mut out = equation(a)? + " " + bind_word(x);
        for (n, (name, v)) in binds.iter().enumerate() {
            out += &format!("{} {name} = {}", if n > 0 { "," } else { "" }, show_in(v, 10));
        }
        return Some(out).filter(|s| len(s) <= WIDE);
    }
    let Compare(first, rest) = &**x else { return None };
    let mut out = show_in(first, SUM);
    for (sign, b) in rest {
        out += &format!(" {} ", sign.text());
        put_in(b, SUM, &mut out);
    }
    Some(out)
}

pub fn flat(x: &Tree) -> String {
    let mut out = String::new();
    put(x, &mut out);
    out
}

/// the parts of sum(k = 1, 10, k^2): its name and those, if this is a sum
pub fn sum_parts<'a>(f: &str, xs: &'a [Tree]) -> Option<(&'static str, &'a Str, &'a Tree, &'a Tree, &'a Tree)> {
    let word = match f {
        "sum" => "sum",
        "prod" => "product",
        "int" => "integral",
        _ => return None,
    };
    let [x] = xs else { return None };
    let For(body, binds) = &**x else { return None };
    let [(n, list)] = &binds[..] else { return None };
    let List(ranges) = &**list else { return None };
    let [range] = &ranges[..] else { return None };
    let Range(low, Some(high)) = &**range else { return None };
    Some((word, n, low, high, body))
}

fn put(x: &Tree, out: &mut String) {
    let Some(_room) = room::enter() else { return };
    let between = |a: &Tree, sign: &str, b: &Tree, out: &mut String| {
        put_in(a, SUM, out);
        out.push_str(sign);
        put_in(b, SUM, out);
    };
    match &**x {
        Num(s) | Name(s) => out.push_str(s),
        Word(s) => out.push_str(s),
        Text(s) => out.push_str(&quote(s)),
        Row(table, row) => {
            out.push_str(table);
            out.push('.');
            out.push_str(&quote(row));
        }
        Latex(pieces) => {
            let text: String = pieces.iter().map(|p| match p {
                Piece::Text(s) => s.to_string(),
                Piece::Name(n) => format!("${{{}}}", flat(n)),
            }).collect();
            out.push_str("latex ");
            out.push_str(&quote(&text));
        }
        Op('^', a, b, _) => {
            put_in(a, PART, out);
            out.push('^');
            put_in(b, PART, out);
        }
        Op(..) => {
            let (mut parts, mut at) = (vec![], x);
            while let Op(sign @ ('+' | '-' | '*' | '/'), a, b, _) = &**at {
                let (paren, tight) = (level(a) < level(at), matches!(sign, '*' | '/') && level(a) < SUM);
                out.push_str(if paren { "(" } else { "" });
                parts.push((*sign, b, level(at), paren, tight));
                at = a;
            }
            put(at, out);
            for (sign, b, level, paren, tight) in parts.into_iter().rev() {
                out.push_str(if paren { ")" } else { "" });
                out.push_str(&if tight { sign.to_string() } else { format!(" {sign} ") });
                put_in(b, level + 10, out);
            }
        }
        Neg(a) => {
            out.push('-');
            put_in(a, 40, out);
        }
        At(a, xs) => {
            put_in(a, PART, out);
            out.push('[');
            put_items(xs, out);
            out.push(']');
        }
        Member(a, part) => {
            put_in(a, before_point(a), out);
            out.push('.');
            out.push_str(part);
        }
        Dot(a, part, xs) => {
            put_in(a, before_point(a), out);
            out.push_str(&format!(".{part}("));
            put_items(xs, out);
            out.push(')');
        }
        Matrix(rows) => {
            for (n, row) in rows.iter().enumerate() {
                out.push_str(if n > 0 { "; " } else { "[" });
                for (k, y) in row.iter().enumerate() {
                    out.push_str(if k > 0 { ", " } else { "" });
                    put_in(y, 10, out);
                }
            }
            out.push_str(if rows.len() == 1 { ";]" } else { "]" });
        }
        Grid(a) => {
            let For(body, binds) = &**a else { return };
            out.push('[');
            put_in(&unmatched(body), LOGIC, out);
            for (n, (name, v)) in binds.iter().enumerate() {
                out.push_str(if n > 0 { "; " } else { " for " });
                out.push_str(&format!("{name} = "));
                put_in(v, 10, out);
            }
            out.push(']');
        }
        Cell(rows, columns) => {
            put_items(rows, out);
            out.push_str(if columns.is_empty() { ";" } else { "; " });
            put_items(columns, out);
        }
        Range(a, b) => {
            put_in(a, SUM, out);
            out.push_str("...");
            if let Some(b) = b {
                put_in(b, SUM, out);
            }
        }
        Compare(a, rest) => {
            put_in(a, SUM, out);
            for (sign, b) in rest {
                out.push_str(&format!(" {} ", if *sign == Sign::Equal { "==" } else { sign.text() }));
                put_in(b, SUM, out);
            }
        }
        And(xs) | Or(xs) => {
            for (n, y) in xs.iter().enumerate() {
                out.push_str(if n == 0 { "" } else { logic_word(x) });
                put_in(y, level(x) + 2, out);
            }
        }
        Not(a) => {
            out.push_str("not ");
            put_in(a, 16, out);
        }
        In(a, b) => between(a, " in ", b, out),
        Differs(a, b) => between(a, " != ", b, out),
        When(cases, other) => {
            for (n, (c, v)) in cases.iter().enumerate() {
                out.push_str(if n > 0 { " else if " } else { "if " });
                put_in(c, LOGIC, out);
                out.push_str(" then ");
                put_in(v, LOGIC, out);
            }
            if let Some(v) = other {
                out.push_str(" else ");
                put_in(v, LOGIC, out);
            }
        }
        For(a, binds) | With(a, binds) => {
            put_in(&unmatched(a), LOGIC, out);
            out.push(' ');
            out.push_str(bind_word(x));
            for (n, (name, v)) in binds.iter().enumerate() {
                out.push_str(if n > 0 { ", " } else { " " });
                out.push_str(name);
                out.push_str(" = ");
                put_in(v, 10, out);
            }
        }
        Match(..) | Set(..) | Keep(..) | Add(..) => out.push_str(&show_statement(x)),
        Builtin(f, xs, _) if let Some((word, n, low, high, body)) = sum_parts(f, xs) => {
            out.push_str(&format!("{word}({n} = "));
            put_in(low, SUM, out);
            out.push_str(", ");
            put_in(high, 10, out);
            out.push_str(", ");
            put_in(body, 10, out);
            out.push(')');
        }
        Call(..) | Builtin(..) | Slope(..) | Abs(_) | List(_) | Group(_) => {
            if let Some((name, open, xs, close)) = in_brackets(x) {
                out.push_str(&name);
                out.push(open);
                put_items(xs, out);
                out.push(close);
            }
        }
    }
}

/// (10).x, for 10. is a number
fn before_point(a: &Tree) -> u32 {
    if matches!(**a, Num(_)) { PART + 10 } else { PART }
}

fn logic_word(x: &Tree) -> &'static str {
    if matches!(**x, And(_)) { " and " } else { " or " }
}

fn bind_word(x: &Tree) -> &'static str {
    if matches!(**x, For(..)) { "for" } else { "with" }
}

/// the column behind s, which started in column `col`
fn end(s: &str, col: usize) -> usize {
    s.rfind('\n').map_or_else(|| col + len(s), |at| len(&s[at + 1..]))
}

fn line(indent: usize) -> String {
    format!("\n{}", " ".repeat(indent))
}

fn tall(x: &Tree, base: usize, col: usize) -> String {
    let inner = base + STEP;
    let pad = line(inner);
    let bracketed = match &**x {
        At(a, xs) => Some((show_at(a, PART, base, col), '[', &xs[..], ']')),
        _ => in_brackets(x),
    };
    if let Some((name, open, xs, close)) = bracketed {
        let parts: Vec<String>;
        if let Builtin(f, ..) = &**x
            && let Some((_, n, low, high, body)) = sum_parts(f, xs)
        {
            parts = vec![format!("{n} = {}", show_in(low, SUM)), show_at(high, 10, inner, inner), show_at(body, 10, inner, inner)];
        } else if let [one] = xs {
            // one long value in brackets goes on in the line
            let before = format!("{name}{open}");
            let inside = if matches!(**one, Range(..)) { flat(one) } else { show_at(one, 0, base, end(&before, col)) };
            return format!("{before}{inside}{close}");
        } else {
            parts = xs.iter().map(|v| if matches!(**v, Range(..)) { flat(v) } else { show_at(v, 10, inner, inner) }).collect();
        }
        let short = parts.iter().all(|p| !p.contains('\n') && len(p) < 40);
        let inside = if short { fill(parts, inner) } else { parts.join(&format!(",{pad}")) };
        return format!("{name}{open}{pad}{inside}{close}");
    }
    match &**x {
        Op(sign, ..) if *sign != '^' => {
            let (this, mut chain, mut at) = (level(x), vec![], x);
            while let Op(sign, a, b, _) = &**at
                && *sign != '^'
                && level(at) == this
            {
                chain.push((sign, b));
                at = a;
            }
            let mut out = show_at(at, this, base, col);
            for (sign, v) in chain.into_iter().rev() {
                out += &format!("{pad}{sign} {}", show_at(v, this + 10, inner, inner + 2));
            }
            out
        }
        And(xs) | Or(xs) => {
            let sign = logic_word(x).trim_start();
            let mut out = show_at(&xs[0], level(x) + 2, base, col);
            for y in &xs[1..] {
                out += &format!("{pad}{sign}{}", show_at(y, level(x) + 2, inner, inner + sign.len()));
            }
            out
        }
        Neg(a) => format!("-{}", show_at(a, 40, base, col + 1)),
        Matrix(rows) => {
            // a line for each row
            let rows: Vec<String> = rows.iter().map(|row| {
                let parts: Vec<String> = row.iter().map(|y| show_at(y, 10, inner, inner)).collect();
                let short = parts.iter().all(|p| !p.contains('\n') && len(p) < 40);
                if short { fill(parts, inner) } else { parts.join(&format!(",{pad}")) }
            }).collect();
            format!("[{pad}{}{}]", rows.join(&format!(";{pad}")), if rows.len() == 1 { ";" } else { "" })
        }
        Member(a, part) => format!("{}.{part}", show_at(a, before_point(a), base, col)),
        When(cases, other) => {
            let here = if col == base { base } else { inner }; // where its other lines start
            let branches = cases.iter().map(|(c, v)| (Some(c), v)).chain(other.iter().map(|v| (None, v)));
            let rows: Vec<String> = branches.enumerate().map(|(n, (c, v))| {
                let col = if n > 0 { here } else { col };
                let mut s = String::from(if n > 0 { "else " } else { "" });
                if let Some(c) = c {
                    s += &format!("if {} then ", show_at(c, LOGIC, here + STEP, col + 8));
                }
                let one = show_in(v, LOGIC);
                if end(&s, col) + len(&one) <= WIDE { s + &one } else { format!("{}{}{}", rstrip(&s), line(here + 4), show_at(v, LOGIC, here + STEP, here + STEP)) }
            }).collect();
            rows.join(&line(here))
        }
        For(a, binds) | With(a, binds) => {
            let word = bind_word(x);
            let far = inner + word.len() + 1;
            let binds: Vec<String> = binds.iter().map(|(n, v)| format!("{n} = {}", show_at(v, 10, far, far + len(n) + 3))).collect();
            format!("{}{pad}{word} {}", show_at(&unmatched(a), LOGIC, base, col), binds.join(&format!(",{}", line(far))))
        }
        _ => flat(x),
    }
}

/// parts beside each other, as many as a line holds
fn fill(parts: Vec<String>, at: usize) -> String {
    let (mut rows, mut row, last) = (vec![], String::new(), parts.len().saturating_sub(1));
    for (n, mut p) in parts.into_iter().enumerate() {
        p += if n < last { "," } else { "" };
        if !row.is_empty() && at + len(&row) + 1 + len(&p) > WIDE {
            rows.push(std::mem::take(&mut row));
        }
        row += if row.is_empty() { "" } else { " " };
        row += &p;
    }
    rows.push(row);
    rows.join(&line(at))
}

/// what stands in front of a case: `1, 2:` or `else:`
fn case_head(keys: Option<&Vec<Tree>>) -> String {
    let keys = keys.map(|keys| keys.iter().map(|y| show_in(y, SUM)).collect::<Vec<_>>().join(", "));
    keys.unwrap_or_else(|| "else".into()) + ":"
}

type Cases<'a> = Vec<(Option<&'a Vec<Tree>>, &'a Tree)>;

fn all_cases<'a>(cases: &'a [(Vec<Tree>, Tree)], other: &'a Option<Tree>) -> Cases<'a> {
    cases.iter().map(|(keys, v)| (Some(keys), v)).chain(other.iter().map(|v| (None, v))).collect()
}

/// the lines of a match behind its first one, in column `at`: values
fn matched(cases: Cases, at: usize) -> Vec<String> {
    let (mut out, pad) = (vec![], " ".repeat(at));
    for (keys, v) in cases {
        let s = pad.clone() + &case_head(keys);
        if let Match(of, inner, other) = &**v {
            out.push(format!("{s} match {}", show_in(of, SUM)));
            out.extend(matched(all_cases(inner, other), at + STEP));
            continue;
        }
        let one = show(v);
        if len(&s) + 1 + len(&one) <= WIDE {
            out.push(format!("{s} {one}"));
        } else {
            out.extend([s, format!("{pad}    {}", show_at(v, 0, at + STEP, at + STEP))]);
        }
    }
    out
}

/// head = value, the value on lines of its own when it's too long for this one
fn after(head: &str, x: &Tree, at: usize, sign: &str) -> String {
    if let Match(of, cases, other) = &**x {
        let first = format!("{head} {sign} match {}", show_in(of, SUM));
        return std::iter::once(first).chain(matched(all_cases(cases, other), at + STEP)).collect::<Vec<_>>().join("\n");
    }
    let one = show(x);
    if at + len(head) + len(sign) + 2 + len(&one) <= WIDE {
        return format!("{head} {sign} {one}");
    }
    format!("{head} {sign}{}{}", line(at + STEP), show_at(x, 0, at + STEP, at + STEP))
}

fn actions_of(x: &Tree) -> &[Tree] {
    if let Group(xs) = &**x { xs } else { std::slice::from_ref(x) }
}

/// does it fit behind the : of a case or a click?
fn is_short(v: &Tree) -> bool {
    match &**v {
        Name(_) | Call(..) | Builtin(..) | Latex(_) | Add(..) | Keep(..) => true,
        Set(_, value) => !matches!(**value, Match(..)),
        _ => false,
    }
}

/// the lines of an action, each starting in column `at`
fn statements(x: &Tree, at: usize) -> Vec<String> {
    let (rows, pad, mut out) = (actions_of(x), " ".repeat(at), vec![]);
    let Some(_room) = room::enter() else { return out };
    for (n, s) in rows.iter().enumerate() {
        match &**s {
            Set(name, v) => out.push(pad.clone() + &after(name, v, at, "->")),
            Keep(name, c) => {
                let head = format!("{pad}{name}.keep(");
                let c = show_at(c, 0, at, len(&head));
                out.push(format!("{head}{c})"));
            }
            Add(name, given) => {
                let one = pad.clone() + &show_statement(s);
                out.push(if len(&one) <= WIDE {
                    one
                } else {
                    let inside = " ".repeat(at + STEP); // one list to a line
                    let rows: Vec<String> = given.iter().map(|(n, y)| format!("{inside}{n}: {}", show_at(y, 10, at + STEP, at + STEP + len(n) + 2))).collect();
                    format!("{pad}{name}.add(\n{})", rows.join(",\n"))
                });
            }
            When(cases, other) => {
                for (m, (c, v)) in cases.iter().enumerate() {
                    let c = show_at(c, LOGIC, at + STEP, at + 8);
                    out.push(format!("{pad}{}{}", if m > 0 { "else if " } else { "if " }, over_rows(c)));
                    out.extend(statements(v, at + STEP));
                }
                if let Some(other) = other {
                    out.push(format!("{pad}else"));
                    out.extend(statements(other, at + STEP));
                }
            }
            Match(of, cases, other) => {
                out.push(format!("{pad}match {}", show_in(of, SUM)));
                for (keys, v) in all_cases(cases, other) {
                    let a = format!("{pad}    {}", case_head(keys));
                    let one = Some(v).filter(|v| is_short(v)).map(show_statement).filter(|one| len(&a) + 1 + len(one) <= WIDE);
                    match one {
                        Some(one) => out.push(format!("{a} {one}")),
                        None => {
                            out.push(a);
                            out.extend(statements(v, at + 2 * STEP));
                        }
                    }
                }
            }
            With(body, binds) => {
                let (mut chain, mut inside) = (vec![binds.clone()], body);
                while let With(next, more) = &**inside {
                    let longer: Vec<Binds> = chain.iter().chain([more]).cloned().collect();
                    if runs(&longer.concat()) != longer {
                        break;
                    }
                    chain = longer;
                    inside = next;
                }
                let first = actions_of(inside).first();
                if n == rows.len() - 1 && runs(&chain.concat()) == chain && !first.is_some_and(|x| matches!(**x, With(..))) {
                    out.extend(chain.iter().flatten().map(|(a, v)| pad.clone() + &after(a, v, at, "=")));
                    out.extend(statements(inside, at));
                    continue;
                }
                let mut said = binds.iter().map(|(a, v)| format!("{a} = {}", show_in(v, 10))).collect::<Vec<_>>().join(", ");
                if at + len(&said) > WIDE {
                    let rows: Vec<String> = binds.iter().map(|(a, v)| format!("{a} = {}", over_rows(show_at(v, 10, at + STEP, at + 8 + len(a))))).collect();
                    said = rows.join(&format!(",\n{pad}     "));
                }
                out.push(format!("{pad}with {said}"));
                out.extend(statements(body, at + STEP));
            }
            _ => out.push(pad.clone() + &show_at(s, 0, at, at)),
        }
    }
    out
}

/// with brackets, if it takes more than one row
fn over_rows(s: String) -> String {
    if s.contains('\n') { format!("({s})") } else { s }
}

/// can this tree be told as the statements of an action?
pub fn is_block(x: &Tree) -> bool {
    let is_value = |x: &Tree| !crate::tree::any(x, |y| matches!(**y, Set(..) | Keep(..) | Add(..) | Match(..)));
    actions_of(x).iter().all(|s| match &**s {
        Set(_, v) => matches!(**v, Match(..)) || is_value(v),
        Keep(_, v) => is_value(v),
        Add(_, given) => given.iter().all(|(_, v)| is_value(v)),
        Name(_) | Call(..) | Builtin(..) | Latex(_) | Member(..) => is_value(s),
        When(cases, other) => cases.iter().all(|(c, v)| is_value(c) && is_block(v)) && other.iter().all(is_block),
        Match(_, cases, other) => cases.iter().map(|(_, v)| v).chain(other).all(is_block),
        With(body, binds) => binds.iter().all(|(_, v)| is_value(v)) && is_block(body),
        _ => false,
    })
}

/// yes, no or json "..."
fn literal(v: &Value) -> String {
    match v {
        Value::Bool(yes) => if *yes { "yes" } else { "no" }.into(),
        v => format!("json {}", quote(&json::dump(v))),
    }
}

pub fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', MARK.encode_utf8(&mut [0; 4])))
}

/// the text of a declaration, with the line breaks of its texts: they go on one step further in than the row they start in, or right under their beginning
pub fn settled(text: &str) -> String {
    if !text.contains(MARK) {
        return text.into();
    }
    let far = |s: &str, step: usize| {
        let mut parts = s.split(MARK).peekable();
        let mut out = String::from(parts.next().unwrap_or(""));
        while let Some(part) = parts.next() {
            let is_blank = part.is_empty() && parts.peek().is_some();
            out += &format!("\n{}{part}", " ".repeat(if is_blank { 0 } else { step }));
        }
        out
    };
    let rows = text.split('\n').map(|row| {
        let at = indent_of(row);
        let n = at + if row[at..].starts_with('"') { open_text(&row[at..]) } else { 0 };
        far(&row[..n], at) + &far(&row[n..], at + STEP)
    });
    rows.collect::<Vec<_>>().join("\n")
}

/// quote "a text", or under the word if it has several lines; Err: the source can't hold it
pub fn quoted(text: &str, at: usize) -> Result<String, String> {
    if text.contains('\r') {
        return Err(format!("a text the source can't hold: {}", repr(head(text, 80))));
    }
    let pad = " ".repeat(at);
    Ok(if text.contains('\n') { format!("{pad}quote\n{pad}    {}", quote(text)) } else { format!("{pad}quote {}", quote(text)) })
}

/// an option as it is written
enum Said<'a> {
    Text(String),
    Value(&'a Tree),
    /// a click with its actions in lines of their own
    Block(&'a Tree),
}

/// the options of a declaration
fn options(d: &Decl) -> Vec<(&str, Said<'_>)> {
    let mut out = vec![];
    if let [low, high, step @ ..] = &d.slider[..] {
        let (low, high) = (show(low), show(high));
        if step.is_empty() || (&*low, &*high) != ("-infinity", "infinity") {
            out.push(("slider", Said::Text(format!("{low} to {high}"))));
        }
        out.extend(step.first().map(|x| ("step", Said::Text(show(x)))));
    }
    for (k, v) in &d.fields {
        out.push(match v {
            Field::Tree(v) if &**k == "click" => {
                let one = Some(v).filter(|v| is_short(v)).map(show_statement).filter(|one| len(one) <= 60);
                ("click", one.map_or(Said::Block(v), Said::Text))
            }
            Field::Tree(v) if RANGES.contains(&&**k) && matches!(&**v, List(ends) if ends.len() == 2) => {
                let List(ends) = &**v else { unreachable!("it is a list") };
                (k, Said::Text(ends.iter().map(show).collect::<Vec<_>>().join(" to ")))
            }
            Field::Tree(v) => (if &**k == "minStep" && d.is(Kind::Every) { "period" } else { k }, Said::Value(v)),
            Field::Text(s) => (k, Said::Text(quote(s))),
            Field::Json(v) => (k, Said::Text(literal(v))),
        });
    }
    out
}

/// a match as the if ... else if ... it stands for
fn unmatched(x: &Tree) -> Tree {
    let Match(of, cases, other) = &**x else { return x.clone() };
    let cases = cases.iter().flat_map(|(keys, v)| keys.iter().map(|y| (compare(of.clone(), Sign::Equal, y.clone()), unmatched(v))));
    Tree::new(When(cases.collect(), other.as_ref().map(unmatched)))
}

fn show_statement(v: &Tree) -> String {
    match &**v {
        Keep(n, c) => format!("{n}.keep({})", show(c)),
        Add(n, given) => format!("{n}.add({})", given.iter().map(|(n, y)| format!("{n}: {}", show_in(y, 10))).collect::<Vec<_>>().join(", ")),
        Set(n, v) => format!("{n} -> {}", show(v)),
        Match(..) => show(&unmatched(v)),
        _ => show(v),
    }
}

fn write_group(d: &Decl, at: usize) -> Result<String, String> {
    let (pad, more) = (" ".repeat(at), " ".repeat(at + STEP));
    let name = d.name();
    if d.is(Kind::When) {
        let cond = d.cond.as_ref().map_or(String::new(), |c| show_at(c, LOGIC, at, at + 5));
        return Ok(format!("{pad}when {cond}\n{}", write_items(d, at)?));
    }
    if d.is(Kind::Table) {
        let cell = |v: &Tree| match &**v {
            Num(_) | Word(_) => flat(v),
            Neg(a) if matches!(**a, Num(_)) => flat(v),
            _ => format!("({})", flat(v)),
        };
        let mut columns: Vec<Vec<String>> = vec![];
        if let Some(rows) = d.rows.as_ref().filter(|rows| !rows.is_empty()) {
            let title = d.title.as_deref().unwrap_or("name").to_string();
            columns.push(std::iter::once(title).chain(rows.iter().map(|n| quote(n))).collect());
        }
        for y in &d.items {
            let cells = if let Some(List(xs)) = y.body.as_deref() { &xs[..] } else { &[] };
            columns.push(std::iter::once(y.name().to_string()).chain(cells.iter().map(cell)).collect());
        }
        let mut out = format!("{pad}table {name}");
        for n in 0..columns.iter().map(Vec::len).min().unwrap_or(0) {
            let mut row = more.clone();
            for column in &columns {
                let wide = column.iter().map(|c| len(c)).max().unwrap_or(0) + 2;
                row += &column[n];
                row += &" ".repeat(wide - len(&column[n]));
            }
            out += &format!("\n{}", rstrip(&row));
        }
        return Ok(out);
    }
    let (mut rows, mut before): (Vec<Option<String>>, Option<&str>) = (vec![], None);
    for y in &d.items {
        let name = y.name();
        rows.push(match y.body.as_ref() {
            _ if y.is(Kind::Note) => None,
            Some(body) if d.is(Kind::Record) => Some(if matches!(&**body, List(xs) if xs.is_empty()) { name.to_string() } else { after(name, body, at + STEP, "=") }),
            body => {
                let v = if let Some(Num(v)) = body.map(|b| &**b) { &**v } else { "1" };
                let plain = v.trim_start_matches('0');
                let expected = before.map_or("1".into(), super::file::one_more);
                before = Some(v);
                Some(if expected == plain { name.to_string() } else { format!("{name} = {}", if plain.is_empty() { "0" } else { plain }) })
            }
        });
    }
    let word = d.kind.word();
    if let Some(all) = rows.iter().cloned().collect::<Option<Vec<_>>>() {
        let one = format!("{pad}{word} {name}: {}", all.join(", "));
        if !one.contains('\n') && len(&one) <= WIDE {
            return Ok(one);
        }
    }
    let mut out = format!("{pad}{word} {name}");
    for (n, (y, r)) in d.items.iter().zip(rows).enumerate() {
        out += "\n";
        out += &match r {
            Some(r) => more.clone() + &r,
            None => format!("{}{}", if n > 0 { "\n" } else { "" }, quoted(&y.text, at + STEP)?),
        };
    }
    Ok(out)
}

fn write_part(d: &Decl, at: usize) -> Result<String, String> {
    let pad = " ".repeat(at);
    let given = |v: &Tree| match &**v {
        Set(..) | Add(..) | Keep(..) => show_statement(v),
        Group(xs) if xs.iter().any(|y| matches!(**y, Set(..))) => format!("({})", xs.iter().map(show_statement).collect::<Vec<_>>().join(", ")),
        _ => show_in(v, 10),
    };
    if d.is(Kind::Part) {
        let takes: Vec<String> = d.takes.iter().map(|(n, v)| v.as_ref().map_or(n.to_string(), |v| format!("{n} = {}", given(v)))).collect();
        return Ok(format!("{pad}part {}({})\n{}", d.name(), takes.join(", "), write_items(d, at)?));
    }
    if d.is(Kind::Use) {
        let named = d.name.as_ref().map_or(String::new(), |n| format!("part {n} = "));
        let args: Vec<String> = d.args.iter().map(|(n, v)| n.as_ref().map_or(String::new(), |n| format!("{n}: ")) + &given(v)).collect();
        return Ok(format!("{pad}{named}{}({})", d.of, args.join(", ")));
    }
    let mut rows = vec![format!("{pad}sequence {}", d.name())];
    rows.extend(d.repeat.as_ref().map(|x| format!("{pad}    repeat: {}", show(x))));
    for (wait, does) in &d.steps {
        rows.extend(wait.as_ref().map(|x| format!("{pad}    wait {} ms", show_in(x, PART))));
        rows.extend(does.iter().flat_map(|does| statements(does, at + STEP)));
    }
    Ok(rows.join("\n"))
}

/// what stands in a declaration, under its line
fn write_items(d: &Decl, at: usize) -> Result<String, String> {
    Ok(write_from(&d.items, at + STEP)?.trim_end_matches('\n').into())
}

/// can a drawing without a title stand as it is, or would it be read as something else?
fn stands_alone(text: &str) -> bool {
    let lines = lines_of(text, &"".into()).unwrap_or_default();
    let Some(tokens) = lines.first().map(|x| &x.tokens[..]).filter(|ts| !ts.is_empty()) else { return false };
    let first = &tokens[0];
    !first.is_any(&SIGNS_ON) && !(is_syntax(&first.text) && !first.is_any(&["if", "latex"])) && (is_curve(tokens) || !looks_defined(tokens))
}

/// something that isn't a value where one has to stand: {a -> 1: 2} out of a graph, for one. whole: a `match` may stand here
fn no_value(x: &Tree, whole: bool) -> Option<&Tree> {
    if let Match(of, cases, other) = &**x
        && whole
    {
        let keys = cases.iter().flat_map(|(keys, _)| keys).chain([of]).find_map(|y| no_value(y, false));
        return keys.or_else(|| cases.iter().map(|(_, v)| v).chain(other).find_map(|v| no_value(v, true)));
    }
    if let With(a, binds) = &**x
        && whole
    {
        return no_value(a, true).or_else(|| binds.iter().find_map(|(_, v)| no_value(v, false)));
    }
    let mut found = None;
    each(x, |y| if found.is_none() && matches!(**y, Set(..) | Keep(..) | Add(..) | Match(..)) { found = Some(y) });
    found
}

/// the same in an action
fn no_value_in(x: &Tree) -> Option<&Tree> {
    match &**x {
        Group(xs) => xs.iter().find_map(no_value_in),
        Set(_, v) => no_value(v, true),
        Keep(_, v) => no_value(v, false),
        Add(_, given) => given.iter().find_map(|(_, v)| no_value(v, false)),
        When(cases, other) => cases.iter().find_map(|(c, v)| no_value(c, false).or_else(|| no_value_in(v))).or_else(|| other.as_ref().and_then(no_value_in)),
        Match(of, cases, other) => {
            let keys = cases.iter().flat_map(|(keys, _)| keys).chain([of]).find_map(|y| no_value(y, false));
            keys.or_else(|| cases.iter().map(|(_, v)| v).chain(other).find_map(no_value_in))
        }
        With(a, binds) => no_value_in(a).or_else(|| binds.iter().find_map(|(_, v)| no_value(v, true))),
        _ => no_value(x, false),
    }
}

/// what is wrong with a value that has an action in it
pub fn not_a_value(x: &Tree) -> Option<String> {
    no_value(x, false).map(|y| format!("not a value: {}", tree::repr(y)).chars().take(200).collect())
}

/// the text of a declaration that starts in column `at`
pub fn write_one(d: &Decl, at: usize) -> Result<String, String> {
    Ok(settled(&written_one(d, at)?))
}

fn written_one(d: &Decl, at: usize) -> Result<String, String> {
    let does = matches!(d.kind, Kind::Action | Kind::Every);
    let mut strange = d.body.as_ref().and_then(|x| if does { no_value_in(x) } else { no_value(x, true) });
    let mut fields = d.fields.iter().filter_map(|(k, v)| Some((k, v.tree()?)));
    strange = strange.or_else(|| d.slider.iter().chain(&d.cond).find_map(|x| no_value(x, false)));
    strange = strange.or_else(|| fields.find_map(|(k, x)| if &**k == "click" { no_value_in(x) } else { no_value(x, true) }));
    if let Some(x) = strange {
        return Err(not_a_value(x).unwrap_or_default());
    }
    let pad = " ".repeat(at);
    let hidden = matches!(d.kind, Kind::Define | Kind::Draw | Kind::Image) && d.fields.get("hidden").is_some_and(Field::is_yes);
    let mut changed;
    let mut d = d;
    if hidden || d.is(Kind::Define) && d.shown {
        changed = d.clone();
        changed.fields.shift_remove("hidden");
        if !(hidden && d.is(Kind::Define) && d.shown) {
            let given = changed.fields.shift_remove("show");
            changed.fields.shift_insert(0, "show".into(), given.unwrap_or(Field::yes(!hidden)));
        }
        d = &changed;
    }
    if d.is_construction() {
        return Ok(format!("{pad}construction{}", if d.items.is_empty() { String::new() } else { format!("\n{}", write_items(d, at)?) }));
    }
    let mut seen;
    if d.object && d.is(Kind::Define) && !d.has_params() {
        // seen goes without saying there
        let said = d.fields.get("show").is_some_and(Field::is_yes);
        if said || !d.shown || hidden {
            seen = d.clone();
            seen.fields.shift_remove("show");
            if !said {
                seen.fields.shift_insert(0, "show".into(), Field::yes(false));
            }
            d = &seen;
        }
    }
    let params = d.params.as_ref().map_or(String::new(), |ps| format!("({})", ps.join(", ")));
    let mut unmatched_body;
    let s = match d.kind {
        Kind::Note => return quoted(&d.text, at),
        Kind::Enum | Kind::Record | Kind::Table | Kind::When => return write_group(d, at),
        Kind::Part | Kind::Use | Kind::Sequence => return write_part(d, at),
        Kind::Include => return Ok(format!("{pad}include {}", quote(d.name()))),
        Kind::Raw => {
            let names = if d.defines.is_empty() { String::new() } else { format!("({})", d.defines.join(", ")) };
            return Ok(format!("{pad}raw {}{names} = {}", quote(d.name()), literal(&Value::Object(d.json.clone()))));
        }
        Kind::Folder | Kind::Image => format!("{} {}", d.kind.word(), quote(d.name())),
        Kind::Every => "ticker".into(),
        Kind::Action => format!("action {}{params}", if d.nameless { quote(d.name()) } else { d.name().to_string() }),
        Kind::Draw => {
            let body = d.body.as_ref().ok_or("a drawing without a value")?;
            let equation = equation(body);
            let title = d.name.is_some() || !d.surface && !stands_alone(&equation.clone().unwrap_or_else(|| flat(body)));
            let head = if title { quote(d.name.as_deref().unwrap_or("")) + ": " } else { String::new() };
            let value = equation.unwrap_or_else(|| show_at(body, 0, at, at + len(&head)));
            head + &value
        }
        Kind::Define => {
            if matches!(d.body.as_deref(), Some(Match(..))) && !options(d).is_empty() {
                unmatched_body = d.clone(); // its cases stand where the options would
                unmatched_body.body = d.body.as_ref().map(unmatched);
                d = &unmatched_body;
            }
            let body = d.body.as_ref().ok_or("a definition without a value")?;
            let words = format!("{}{}", if d.var == Var::No { "" } else { "var " }, if d.fcn { "fcn " } else { "" });
            after(&format!("{words}{}{params}", d.name()), body, at, "=")
        }
    };
    let mut rows = vec![pad.clone() + &s];
    for (option, said) in options(d) {
        let head = format!("{pad}    {option}:");
        match said {
            Said::Block(v) => {
                rows.push(head);
                rows.extend(statements(v, at + 2 * STEP));
            }
            Said::Value(v) if let Match(of, cases, other) = &**v => {
                rows.push(format!("{head} match {}", show_in(of, SUM)));
                rows.extend(matched(all_cases(cases, other), at + 2 * STEP));
            }
            Said::Value(v) => rows.push(format!("{head} {}", show_at(v, 0, at + STEP, at + STEP + len(option) + 2))),
            Said::Text(s) => rows.push(format!("{head} {s}")),
        }
    }
    if matches!(d.kind, Kind::Action | Kind::Every) {
        rows.extend(d.body.iter().flat_map(|body| statements(body, at + STEP)));
    }
    if d.is(Kind::Folder) && !d.items.is_empty() {
        rows.push(write_items(d, at)?);
    }
    Ok(rows.join("\n"))
}

/// the text of a source; Err: a note in it can't be told
pub fn write(ds: &[Decl]) -> Result<String, String> {
    write_from(ds, 0)
}

fn write_from(ds: &[Decl], at: usize) -> Result<String, String> {
    let (mut out, mut before): (String, Option<(Kind, bool)>) = (String::new(), None);
    for d in ds {
        let s = write_one(d, at)?;
        let one = !s.contains('\n');
        if let Some((kind, was_one)) = before {
            let tight = kind == d.kind && matches!(kind, Kind::Define | Kind::Include) && one && was_one;
            out += if tight || kind == Kind::Note && !d.is(Kind::Note) { "\n" } else { "\n\n" };
        }
        out += &s;
        before = Some((d.kind, one));
    }
    Ok(out + "\n")
}

