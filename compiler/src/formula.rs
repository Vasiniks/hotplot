//! Formulas of Desmos <-> trees.
//!
//! `parse` gives a tree, `show` writes it back. `show(parse(x))` is the normal form of a formula. It differs from x only in
//! what carries no meaning:
//!
//! 1. white space (`\ ` included);
//! 2. the sign of a product: none between a number and the name behind it (`2V_{A}`), `\cdot` everywhere else;
//! 3. brackets that change nothing are dropped, missing ones never happen (the tree decides);
//! 4. an action's bare row `a\to 1,b\to 2` gets its brackets, and so does the one name after `\cos a_{1}`;
//! 5. a case without a value (`\{a=1,0\}`) gets the :1 Desmos means by it, an empty cell of a matrix its 0;
//! 6. a group of actions directly inside a group of actions is one group.
//!
//! Everything else, down to how a number is written (.5 or 0.5), is kept. `read` never fails: a formula this file has no words
//! for, or one whose normal form would say anything else than the formula, is kept as it is, with its names marked.
use crate::python::is_space;
use crate::room;
use crate::signs::{is_letter, read_greek};
use crate::tree::{Binds, Held, Names, Node, Piece, Sign, Str, Tree, builtin, grouped, name, num, op, word};
use Node::*;
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Space,
    Name,
    Open,
    Close,
    Operator,
    Command,
    /// \begin{bmatrix}
    Begin,
    /// \end{bmatrix}
    Finish,
    /// `\\` between the rows of a matrix
    Row,
    /// `\sqrt[`
    Root,
    Dots,
    Num,
    Letter,
    Sign,
    End,
}

const BEGIN: &str = "\\begin{bmatrix}";
const FINISH: &str = "\\end{bmatrix}";

/// what stands at a place of a formula, and where that ends; None: nothing that can be read
pub fn scan(text: &str, at: usize) -> Option<(Kind, usize)> {
    let rest = &text[at..];
    let b = rest.as_bytes();
    let first = rest.chars().next()?;
    let run = |from: usize, fits: fn(&u8) -> bool| b[from.min(b.len())..].iter().take_while(|c| fits(c)).count();
    let digits = |from| run(from, u8::is_ascii_digit);
    let (kind, size) = match first {
        c if is_space(c) => (Kind::Space, rest.len() - rest.trim_start_matches(is_space).len()),
        '\\' if b.get(1) == Some(&b' ') => (Kind::Space, 2),
        '\\' if b.get(1) == Some(&b'\\') => (Kind::Row, 2),
        '\\' if rest.starts_with(BEGIN) => (Kind::Begin, BEGIN.len()),
        '\\' if rest.starts_with(FINISH) => (Kind::Finish, FINISH.len()),
        '\\' if rest.starts_with("\\sqrt[") => (Kind::Root, 6),
        '\\' => {
            let letters = run(1, u8::is_ascii_alphabetic);
            let bracket = |signs: [&str; 4]| signs.iter().find(|s| rest[letters + 1..].starts_with(**s)).map(|s| s.len());
            let starts = |word: &str| rest[1..].starts_with(word);
            if let Some(size) = bracket(["(", "[", "\\{", "|"]).filter(|_| letters == 4 && starts("left")) {
                (Kind::Open, 5 + size)
            } else if let Some(size) = bracket([")", "]", "\\}", "|"]).filter(|_| letters == 5 && starts("right")) {
                (Kind::Close, 6 + size)
            } else if letters == 12 && starts("operatorname{") && run(14, u8::is_ascii_alphabetic) > 0 && b.get(14 + run(14, u8::is_ascii_alphabetic)) == Some(&b'}') {
                (Kind::Operator, 15 + run(14, u8::is_ascii_alphabetic))
            } else if letters > 0 {
                (Kind::Command, 1 + letters)
            } else {
                return None;
            }
        }
        '0'..='9' => {
            let whole = digits(0);
            let part = if b.get(whole) == Some(&b'.') { digits(whole + 1) } else { 0 };
            let point = part > 0 || b.get(whole) == Some(&b'.') && b.get(whole + 1) != Some(&b'.');
            (Kind::Num, whole + usize::from(point) + part)
        }
        '.' if rest.starts_with("...") => (Kind::Dots, 3),
        '.' if digits(1) > 0 => (Kind::Num, 1 + digits(1)),
        c if is_letter(c) => {
            let start = c.len_utf8();
            let inside = if rest[start..].starts_with("_{") { run(start + 2, u8::is_ascii_alphanumeric) } else { 0 };
            if inside > 0 && b.get(start + 2 + inside) == Some(&b'}') {
                (Kind::Name, start + 3 + inside)
            } else if b.get(start) == Some(&b'_') && b.get(start + 1).is_some_and(u8::is_ascii_alphanumeric) {
                (Kind::Name, start + 2)
            } else {
                (Kind::Letter, start)
            }
        }
        c if "-+=<>,:;&.^'{}_]".contains(c) => (Kind::Sign, 1),
        _ => return None,
    };
    Some((kind, at + size))
}

/// a_1 is a_{1}
pub fn with_braces(name: &str) -> Cow<'_, str> {
    match name.split_once('_') {
        Some((letter, index)) if !index.starts_with('{') => format!("{letter}_{{{index}}}").into(),
        _ => name.into(),
    }
}

type Token<'a> = (Kind, Cow<'a, str>);

fn tokens(text: &str) -> Option<Vec<Token<'_>>> {
    let (mut out, mut at) = (vec![], 0);
    while at < text.len() {
        let (kind, end) = scan(text, at)?;
        match kind {
            Kind::Space => {}
            Kind::Name => out.push((kind, with_braces(&text[at..end]))),
            _ => out.push((kind, text[at..end].into())),
        }
        at = end;
    }
    out.push((Kind::End, "".into()));
    Some(out)
}

const FUNCTIONS: [&str; 18] =
    ["max", "min", "sin", "cos", "tan", "arctan", "arcsin", "arccos", "log", "ln", "exp", "csc", "sec", "cot", "sinh", "cosh", "tanh", "coth"];
#[rustfmt::skip]
const WORDS: [(&str, &str); 9] = [("pi", "\\pi"), ("tau", "\\tau"), ("theta", "\\theta"), ("infinity", "\\infty"), ("dt", "\\operatorname{dt}"),
    ("index", "\\operatorname{index}"), ("width", "\\operatorname{width}"), ("height", "\\operatorname{height}"), ("T", "T")]; // T: of A^T

/// \max(...), not \operatorname{max}(...)
fn is_function(f: &str) -> bool {
    f == "gcd" || f == "det" || FUNCTIONS.contains(&f)
}

fn sign_of(latex: &str) -> Option<Sign> {
    Some(match latex {
        "=" => Sign::Equal,
        "<" => Sign::Less,
        ">" => Sign::More,
        "\\le" => Sign::AtMost,
        "\\ge" => Sign::AtLeast,
        _ => return None,
    })
}

/// the inside of \operatorname{...}
fn operator(latex: &str) -> &str {
    latex.strip_prefix("\\operatorname{").map_or(latex, |s| s.trim_end_matches('}'))
}

fn group(xs: Vec<Tree>) -> Tree {
    let mut out = vec![];
    for x in xs {
        match &*x {
            Group(ys) => out.extend(ys.iter().cloned()),
            _ => out.push(x),
        }
    }
    Tree::new(Group(out))
}

/// Reads one formula. None from any of its functions: this can't be read
struct Parser<'a> {
    t: Vec<Token<'a>>,
    i: usize,
    functions: &'a Names,
    /// read \sum, too. Its text comes out with brackets, so an import leaves it as it is
    sums: bool,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&str> {
        self.t.get(self.i).map(|(_, v)| &**v)
    }

    fn sees(&self, v: &str) -> bool {
        self.peek() == Some(v)
    }

    fn kind(&self) -> Option<Kind> {
        self.t.get(self.i).map(|(k, _)| *k)
    }

    fn next(&mut self) -> Option<String> {
        self.i += 1;
        self.t.get(self.i - 1).map(|(_, v)| v.to_string())
    }

    fn take(&mut self, v: &str) -> bool {
        let there = self.sees(v);
        self.i += usize::from(there);
        there
    }

    fn need(&mut self, v: &str) -> Option<()> {
        self.take(v).then_some(())
    }

    fn name(&mut self) -> Option<Str> {
        if !matches!(self.kind()?, Kind::Name | Kind::Letter) {
            return None;
        }
        self.next().map(Str::from)
    }

    fn whole(&mut self) -> Option<Tree> {
        let mut x = self.clause()?;
        if self.sees(",") {
            let mut xs = vec![x];
            while self.take(",") {
                xs.push(self.clause()?);
            }
            x = group(xs);
        }
        (self.kind()? == Kind::End).then_some(x)
    }

    /// a value or an action, with any `for` / `with` behind it
    fn clause(&mut self) -> Option<Tree> {
        let mut x = self.compare()?;
        while self.sees("\\operatorname{for}") || self.sees("\\operatorname{with}") {
            let is_for = self.sees("\\operatorname{for}");
            self.i += 1;
            let mut binds = vec![self.binding()?];
            while self.sees(",") && matches!(self.t.get(self.i + 1)?.0, Kind::Name | Kind::Letter) && self.t.get(self.i + 2)?.1 == "=" {
                self.i += 1;
                binds.push(self.binding()?);
            }
            x = crate::syntax::bind(is_for, x, binds);
        }
        Some(x)
    }

    fn binding(&mut self) -> Option<(Str, Tree)> {
        let n = self.name()?;
        self.need("=")?;
        Some((n, self.sum()?))
    }

    fn compare(&mut self) -> Option<Tree> {
        let a = self.sum()?;
        if self.sees("\\to") {
            let Name(n) = &*a else { return None };
            self.i += 1;
            return Some(crate::tree::set(n.clone(), self.sum()?));
        }
        let mut rest = vec![];
        while let Some(sign) = self.peek().and_then(sign_of) {
            self.i += 1;
            rest.push((sign, self.sum()?));
        }
        Some(if rest.is_empty() { a } else { Tree::new(Compare(a, rest)) })
    }

    fn sum(&mut self) -> Option<Tree> {
        let _room = room::enter_brackets()?;
        let (mut a, mut parts) = (self.signed()?, 0);
        while self.sees("+") || self.sees("-") {
            room::has_room_for(&mut parts).then_some(())?;
            let sign = if self.sees("+") { '+' } else { '-' };
            self.i += 1;
            a = op(sign, a, self.signed()?);
        }
        Some(a)
    }

    fn signed(&mut self) -> Option<Tree> {
        if self.take("-") { Some(Tree::new(Neg(self.product()?))) } else { self.product() }
    }

    fn product(&mut self) -> Option<Tree> {
        let (mut a, mut parts) = (self.power()?, 0);
        loop {
            room::has_room_for(&mut parts).then_some(())?;
            if self.take("\\cdot") {
                let b = if self.take("-") { Tree::new(Neg(self.power()?)) } else { self.power()? };
                a = op('*', a, b);
            } else if matches!(self.kind()?, Kind::Name | Kind::Letter | Kind::Num | Kind::Open | Kind::Operator | Kind::Command | Kind::Begin | Kind::Root)
                && !matches!(self.peek()?, "\\operatorname{for}" | "\\operatorname{with}" | "\\to" | "\\le" | "\\ge")
            {
                a = op('*', a, self.power()?);
            } else {
                return Some(a);
            }
        }
    }

    fn power(&mut self) -> Option<Tree> {
        let mut a = self.atom()?;
        loop {
            if self.take("^") {
                a = op('^', a, self.in_braces()?);
            } else if self.take("\\left[") {
                a = Tree::new(At(a, self.places()?));
            } else if self.take(".") {
                let part = self.next()?;
                let part: Str = operator(&part).trim_start_matches('\\').into();
                a = Tree::new(if self.sees("\\left(") && !matches!(&*part, "x" | "y" | "z") { Dot(a, part, self.args()?) } else { Member(a, part) });
            } else {
                return Some(a);
            }
        }
    }

    fn in_braces(&mut self) -> Option<Tree> {
        self.need("{")?;
        let x = self.sum()?;
        self.need("}")?;
        Some(x)
    }

    fn items(&mut self, end: &str) -> Option<Vec<Tree>> {
        let out = self.some(&[end])?;
        self.need(end)?;
        Some(out)
    }

    /// the values before one of these signs
    fn some(&mut self, ends: &[&str]) -> Option<Vec<Tree>> {
        let mut out = vec![];
        while !ends.contains(&self.peek()?) {
            if !out.is_empty() {
                self.need(",")?;
            }
            let mut x = self.clause()?;
            if self.take("...") {
                let last = if ends.contains(&self.peek()?) { None } else { Some(self.sum()?) };
                x = Tree::new(Range(x, last));
            }
            out.push(x);
        }
        Some(out)
    }

    /// what stands in `L[2]` or `A[1;2]`
    fn places(&mut self) -> Option<Vec<Tree>> {
        let mut out = self.some(&[";", "\\right]"])?;
        if self.take(";") {
            out = vec![Tree::new(Cell(out, self.some(&["\\right]"])?))];
        }
        self.need("\\right]")?;
        Some(out)
    }

    /// a list, or a matrix that is worked out: [i+j for i=[1...2];j=[1...3]]
    fn square(&mut self) -> Option<Tree> {
        let out = self.some(&[";", "\\right]"])?;
        let x = if self.take(";") {
            let [x] = &out[..] else { return None };
            let For(body, binds) = &**x else { return None };
            let [rows] = &binds[..] else { return None };
            Grid(Tree::new(For(body.clone(), vec![rows.clone(), self.binding()?])))
        } else {
            List(out)
        };
        self.need("\\right]")?;
        Some(Tree::new(x))
    }

    fn matrix(&mut self) -> Option<Tree> {
        let mut rows = vec![vec![]];
        loop {
            let empty = matches!(self.kind()?, Kind::Row | Kind::Finish) || self.sees("&");
            let cell = if empty { num("0") } else { self.sum()? };
            rows.last_mut()?.push(cell);
            if self.take("&") {
                continue;
            }
            match self.kind()? {
                Kind::Finish => {
                    self.i += 1;
                    return Some(Tree::new(Matrix(rows)));
                }
                Kind::Row => self.i += 1,
                _ => return None,
            }
            rows.push(vec![]);
        }
    }

    fn args(&mut self) -> Option<Vec<Tree>> {
        self.need("\\left(")?;
        self.items("\\right)")
    }

    fn atom(&mut self) -> Option<Tree> {
        let kind = self.kind()?;
        let v = self.next()?;
        if kind == Kind::Num {
            return Some(num(&v));
        }
        if matches!(kind, Kind::Name | Kind::Letter) {
            let v = Str::from(v);
            if self.take("'") {
                return Some(Tree::new(Slope(v, self.args()?)));
            }
            if self.functions.contains(&v) && self.sees("\\left(") {
                return Some(Tree::new(Call(v, self.args()?, Held(false))));
            }
            return Some(name(v));
        }
        match kind {
            Kind::Begin => return self.matrix(),
            Kind::Root => {
                let n = self.sum()?; // \sqrt[3]{x}
                self.need("]")?;
                return Some(builtin("nthroot", vec![self.in_braces()?, n]));
            }
            _ => {}
        }
        match &*v {
            "\\left(" => {
                let xs = self.items("\\right)")?;
                return Some(if xs.len() == 1 { grouped(xs) } else { group(xs) });
            }
            "\\left[" => return self.square(),
            "\\left|" => {
                let a = self.sum()?;
                self.need("\\right|")?;
                return Some(Tree::new(Abs(a)));
            }
            "\\left\\{" => return self.cases(),
            // a slope d/dx, and not d divided by d times x
            "\\frac" if ["{", "d", "}", "{", "d"].iter().enumerate().all(|(n, v)| self.t.get(self.i + n).is_some_and(|t| t.1 == *v)) && self.t.get(self.i + 5)?.1 != "}" => return None,
            "\\frac" => return Some(op('/', self.in_braces()?, self.in_braces()?)),
            "\\sqrt" if self.sees("{") => return Some(builtin("sqrt", vec![self.in_braces()?])),
            "\\log" if self.take("_") => {
                let n = self.in_braces()?; // \log_{2}(8)
                let mut xs = self.args()?;
                xs.push(n);
                return (xs.len() == 2).then(|| builtin("log", xs));
            }
            "\\sum" | "\\prod" if self.sums && self.take("_") => {
                self.need("{")?; // \sum_{k=1}^{10}body: the body goes as far as the product does
                let (n, low) = self.binding()?;
                self.need("}")?;
                self.need("^")?;
                let high = self.in_braces()?;
                let range = Tree::new(List(vec![Tree::new(Range(low, Some(high)))]));
                return Some(builtin(&v[1..], vec![Tree::new(For(self.product()?, vec![(n, range)]))]));
            }
            _ => {}
        }
        if let Some((w, _)) = WORDS.iter().find(|(_, latex)| *latex == v) {
            return Some(word(w));
        }
        let f = match kind {
            Kind::Operator => operator(&v),
            Kind::Command if is_function(&v[1..]) || v == "\\arg" => &v[1..],
            _ => return None,
        };
        if kind == Kind::Command && matches!(self.kind()?, Kind::Name | Kind::Letter) {
            return Some(builtin(f, vec![name(self.next()?)])); // \cos a_{1}: one name
        }
        Some(builtin(f, self.args()?))
    }

    fn cases(&mut self) -> Option<Tree> {
        let (mut cases, mut other) = (vec![], None);
        loop {
            let c = self.clause()?;
            if self.take(":") {
                cases.push((c, self.clause()?));
            } else if matches!(*c, Compare(..)) {
                cases.push((c, num("1")));
            } else {
                other = Some(c);
            }
            if self.take("\\right\\}") {
                return Some(Tree::new(When(cases, other)));
            }
            self.need(",")?;
            if other.is_some() {
                return None;
            }
        }
    }
}

/// functions: the names that are defined with values in brackets; sums: read \sum and \prod, too
pub fn parse(text: &str, functions: &Names, sums: bool) -> Option<Tree> {
    let text = read_greek(text);
    Parser { t: tokens(&text)?, i: 0, functions, sums }.whole()
}

/// how tightly a tree holds together: what needs brackets inside what
fn level(x: &Node) -> u32 {
    match x {
        For(..) | With(..) => 0,
        Compare(..) | Set(..) => 1,
        Neg(_) | Op('+' | '-', ..) => 2,
        Builtin(f, ..) if matches!(&**f, "sum" | "prod" | "int") => 2,
        Op('*', ..) => 3,
        Op('/', ..) => 4, // \frac{}{} is a unit in a product; ^ [ . need it in brackets
        Op(..) => 5,
        _ => 6,
    }
}

pub fn show(x: &Tree) -> String {
    let mut out = String::new();
    put(x, 0, &mut out);
    out
}

fn put(x: &Tree, least: u32, out: &mut String) {
    let paren = level(x) < least;
    if paren {
        out.push_str("\\left(");
    }
    put_bare(x, out);
    if paren {
        out.push_str("\\right)");
    }
}

/// a `for` / `with` may stand bare only when it is alone in its brackets: a comma would end or extend it
fn put_items(open: &str, xs: &[Tree], close: &str, out: &mut String) {
    out.push_str(open);
    for (n, x) in xs.iter().enumerate() {
        out.push_str(if n > 0 { "," } else { "" });
        put(x, u32::from(xs.len() > 1), out);
    }
    out.push_str(close);
}

fn put_between(open: &str, x: &Tree, least: u32, close: &str, out: &mut String) {
    out.push_str(open);
    put(x, least, out);
    out.push_str(close);
}

fn put_binds(word: &str, x: &Tree, binds: &Binds, out: &mut String) {
    put(x, 1, out);
    out.push_str(word);
    for (i, (n, v)) in binds.iter().enumerate() {
        out.push_str(if i > 0 { "," } else { "" });
        out.push_str(n);
        put_between("=", v, 2, "", out);
    }
}

fn put_bare(x: &Tree, out: &mut String) {
    let Some(_room) = room::enter() else { return };
    match &**x {
        Num(s) | Name(s) => out.push_str(s),
        Word(w) => {
            let latex = WORDS.iter().find(|(word, _)| word == w).map_or(*w, |(_, latex)| latex);
            out.push_str(latex);
            out.push_str(if latex.ends_with(['}', 'T']) { "" } else { " " });
        }
        Latex(pieces) => {
            for p in pieces {
                match p {
                    Piece::Text(s) => out.push_str(s),
                    Piece::Name(n) => put_bare(n, out),
                }
            }
        }
        Op('/', a, b, _) => {
            put_between("\\frac{", a, 2, "}", out);
            put_between("{", b, 2, "}", out);
        }
        Op('^', a, b, _) => {
            put(a, 6, out);
            put_between("^{", b, 2, "}", out);
        }
        Op(..) => put_chain(x, out),
        Neg(a) => put_between("-", a, 3, "", out),
        Abs(a) => put_between("\\left|", a, 2, "\\right|", out),
        List(xs) => put_items("\\left[", xs, "\\right]", out),
        Group(xs) => put_items("\\left(", xs, "\\right)", out),
        Range(a, b) => {
            put(a, 2, out);
            out.push_str("...");
            if let Some(b) = b {
                put(b, 2, out);
            }
        }
        At(a, xs) => {
            put(a, 6, out);
            put_items("\\left[", xs, "\\right]", out);
        }
        Member(a, part) => {
            put(a, if matches!(**a, Num(_)) { 7 } else { 6 }, out);
            put_function(part, out);
        }
        Dot(a, part, xs) => {
            put(a, if matches!(**a, Num(_)) { 7 } else { 6 }, out);
            put_function(part, out);
            put_items("\\left(", xs, "\\right)", out);
        }
        Matrix(rows) => {
            out.push_str(BEGIN);
            for (n, row) in rows.iter().enumerate() {
                out.push_str(if n > 0 { "\\\\" } else { "" });
                for (k, x) in row.iter().enumerate() {
                    put_between(if k > 0 { "&" } else { "" }, x, 2, "", out);
                }
            }
            out.push_str(FINISH);
        }
        Grid(x) => {
            let For(body, binds) = &**x else { return };
            put_between("\\left[", body, 1, "\\operatorname{for}", out);
            for (i, (n, v)) in binds.iter().enumerate() {
                out.push_str(if i > 0 { ";" } else { "" });
                out.push_str(n);
                put_between("=", v, 2, "", out);
            }
            out.push_str("\\right]");
        }
        Cell(rows, columns) => {
            put_items("", rows, ";", out);
            put_items("", columns, "", out);
        }
        When(cases, other) => {
            out.push_str("\\left\\{");
            for (n, (c, v)) in cases.iter().enumerate() {
                put_between(if n > 0 { "," } else { "" }, c, 1, ":", out);
                put(v, 1, out);
            }
            if let Some(v) = other {
                put_between(if cases.is_empty() { "" } else { "," }, v, 1, "", out);
            }
            out.push_str("\\right\\}");
        }
        Compare(a, rest) => {
            put(a, 2, out);
            for (sign, b) in rest {
                let sign = match sign {
                    Sign::AtMost => "\\le ",
                    Sign::AtLeast => "\\ge ",
                    sign => sign.text(),
                };
                put_between(sign, b, 2, "", out);
            }
        }
        Set(n, v) => {
            out.push_str(n);
            put_between("\\to ", v, 2, "", out);
        }
        For(a, binds) => put_binds("\\operatorname{for}", a, binds, out),
        With(a, binds) => put_binds("\\operatorname{with}", a, binds, out),
        Slope(f, xs) => {
            out.push_str(f);
            put_items("'\\left(", xs, "\\right)", out);
        }
        Call(f, xs, _) => {
            out.push_str(f);
            put_items("\\left(", xs, "\\right)", out);
        }
        Builtin(f, xs, _) => {
            if put_sum(f, xs, out) {
                return;
            }
            if let ("sqrt", Some(x)) = (&**f, xs.first()) {
                return put_between("\\sqrt{", x, 2, "}", out);
            }
            if let ("nthroot", [x, n]) = (&**f, &xs[..]) {
                put_between("\\sqrt[", n, 2, "]", out);
                return put_between("{", x, 2, "}", out);
            }
            if let ("log", [x, n]) = (&**f, &xs[..]) {
                put_between("\\log_{", n, 2, "}", out);
                return put_between("\\left(", x, 1, "\\right)", out);
            }
            if is_function(f) {
                out.push('\\');
                out.push_str(f);
            } else {
                out.push_str(&format!("\\operatorname{{{f}}}"));
            }
            put_items("\\left(", xs, "\\right)", out);
        }
        // the short forms of the source: short.rs has written them out by now
        Text(_) | Row(..) | Not(_) | And(_) | Or(_) | Differs(..) | In(..) | Match(..) | Keep(..) | Add(..) => {}
    }
}

/// a function behind a point: .x .\max .\operatorname{total}
fn put_function(f: &str, out: &mut String) {
    out.push('.');
    if f.chars().count() == 1 {
        out.push_str(f);
    } else if is_function(f) {
        out.push('\\');
        out.push_str(f);
    } else {
        out.push_str(&format!("\\operatorname{{{f}}}"));
    }
}

/// a + b - c * d: down the left side in a loop
fn put_chain(x: &Tree, out: &mut String) {
    let (mut parts, mut at) = (vec![], x);
    while let Op(sign @ ('+' | '-' | '*'), a, b, _) = &**at {
        let paren = level(a) < level(at);
        out.push_str(if paren { "\\left(" } else { "" });
        parts.push((*sign, b, paren, matches!(**a, Num(_))));
        at = a;
    }
    put_bare(at, out);
    for (sign, b, paren, after_number) in parts.into_iter().rev() {
        out.push_str(if paren { "\\right)" } else { "" });
        if sign != '*' {
            out.push(sign);
            put(b, 3, out);
            continue;
        }
        let mut right = String::new();
        put(b, 4, &mut right);
        if !(after_number && right.starts_with(char::is_alphabetic)) {
            out.push_str(if right.starts_with('\\') { "\\cdot" } else { "\\cdot " });
        }
        out.push_str(&right);
    }
}

/// \sum_{k=1}^{10}..., from the loop it is kept as
fn put_sum(f: &str, xs: &[Tree], out: &mut String) -> bool {
    let Some((sign, n, low, high, body)) = crate::syntax::sum_parts(f, xs) else { return false };
    let integral = sign == "integral";
    out.push_str(&format!("\\{f}_{{"));
    if !integral {
        out.push_str(&format!("{n}="));
    }
    put(low, 2, out);
    put_between("}^{", high, 2, "}", out);
    put(body, 6, out);
    if integral {
        out.push_str(&format!("d{n}"));
    }
    true
}

/// a name at the start of a text: how long it is
fn name_at(text: &str) -> Option<usize> {
    let first = text.chars().next().filter(|&c| is_letter(c))?;
    let start = first.len_utf8();
    let inside = text[start..].strip_prefix("_{").map_or(0, |s| s.bytes().take_while(u8::is_ascii_alphanumeric).count());
    Some(if inside > 0 && text[start + 2 + inside..].starts_with('}') { start + 3 + inside } else { start })
}

/// a definition taken apart: its name, its parameters if it has brackets, its body. No name: the body is all of it
pub struct Defined {
    pub name: Option<Str>,
    pub params: Option<Vec<Str>>,
    pub body: String,
}

pub fn split_define(latex: &str) -> Defined {
    let latex = read_greek(latex);
    match define_at(&latex) {
        Some((name, params, at)) if !matches!(name, "x" | "y" | "r" | "e") => {
            // y=2x is a line to draw, not a definition
            Defined { name: Some(name.into()), params: params.map(|p| p.split(',').map(Str::from).collect()), body: latex[at..].into() }
        }
        _ => Defined { name: None, params: None, body: latex },
    }
}

/// (the name, what stands in the brackets behind it, where the body starts)
fn define_at(latex: &str) -> Option<(&str, Option<&str>, usize)> {
    let mut rest = latex;
    while let Some(next) = rest.strip_prefix("\\ ").or_else(|| rest.strip_prefix(is_space)) {
        rest = next;
    }
    let (name, mut rest) = rest.split_at(name_at(rest)?);
    let mut params = None;
    if let Some(inside) = rest.strip_prefix("\\left(") {
        let mut size = name_at(inside)?;
        while let Some(more) = inside[size..].strip_prefix(',') {
            size += 1 + name_at(more)?;
        }
        params = Some(&inside[..size]);
        rest = inside[size..].strip_prefix("\\right)")?;
    }
    let body = rest.strip_prefix('=').filter(|s| !s.starts_with('='))?;
    Some((name, params, latex.len() - body.len()))
}

/// the tokens of a formula without what the normal form may change
fn bones(text: &str) -> Option<Vec<Token<'_>>> {
    let mut all: Vec<Token> = vec![];
    for (kind, v) in tokens(text)?.into_iter().filter(|(_, v)| !matches!(&**v, "\\left(" | "\\right)" | "\\cdot")) {
        let before = |k: Kind, v: &str| k == Kind::Row || v == "&";
        if all.last().is_some_and(|(k, w)| before(*k, w) || *k == Kind::Begin) && (before(kind, &v) || kind == Kind::Finish) {
            all.push((Kind::Num, "0".into())); // an empty cell of a matrix
        }
        all.push(match &*v {
            "\\arg" => (Kind::Operator, "\\operatorname{arg}".into()),
            "\\operatorname{det}" => (Kind::Command, "\\det".into()),
            _ => (kind, v),
        });
    }
    let mut out = Vec::with_capacity(all.len());
    let mut n = 0;
    while n < all.len() {
        let is = |k: usize, v: &str| all.get(n + k).is_some_and(|(_, w)| w == v);
        if n > 0 && is(0, ":") && is(1, "1") && (is(2, ",") || is(2, "\\right\\}")) {
            n += 2;
            continue;
        }
        out.push(all[n].clone());
        n += 1;
    }
    Some(out)
}

/// a formula kept as it is, with the names in it marked
pub fn raw(text: &str) -> Tree {
    let (mut pieces, mut plain, mut at) = (vec![], 0, 0);
    while at < text.len() {
        let found = scan(text, at);
        let end = found.map_or_else(|| at + text[at..].chars().next().map_or(1, char::len_utf8), |(_, end)| end);
        let own_letter = !text[..at].ends_with(['_', '\\']) || text[..at].ends_with("\\\\");
        if found.is_some_and(|(kind, _)| kind == Kind::Name || kind == Kind::Letter && own_letter) {
            if plain < at {
                pieces.push(Piece::Text(text[plain..at].into()));
            }
            pieces.push(Piece::Name(name(&*with_braces(&text[at..end]))));
            plain = end;
        }
        at = end;
    }
    if plain < text.len() {
        pieces.push(Piece::Text(text[plain..].into()));
    }
    let x = Tree::new(Latex(pieces));
    if show(&x) == text { x } else { Tree::new(Latex(vec![Piece::Text(text.into())])) }
}

pub fn read(text: &str, functions: &Names) -> Tree {
    let said = || {
        let x = parse(text, functions, false)?;
        let s = show(&x);
        (parse(&s, functions, false)? == x && bones(&read_greek(&s))? == bones(&read_greek(text))?).then_some(x)
    };
    said().unwrap_or_else(|| raw(text))
}

pub fn normal(latex: &str, functions: &Names) -> String {
    let d = split_define(latex);
    let body = show(&read(&d.body, functions));
    match (d.name, d.params) {
        (None, _) => body,
        (Some(name), None) => format!("{name}={body}"),
        (Some(name), Some(params)) => format!("{name}\\left({}\\right)={body}", params.join(",")),
    }
}
