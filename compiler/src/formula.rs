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
//! 6. a group of actions directly inside a group of actions is one group;
//! 7. braces around a single sign are written out, `x^2` is `x^{2}` and `x^23` is `x^{2}3`, as Desmos reads them;
//! 8. `\sin 2b` is `\sin(2b)` (`loose`), `\sin^{2}x` is `\sin(x)^{2}`, `\sin^{-1}x` is `\arcsin(x)`, `5!` is `factorial(5)`.
//!
//! Everything else, down to how a number is written (.5 or 0.5), is kept. `read` never fails: a formula this file has no words
//! for, or one whose normal form would say anything else than the formula, is kept as it is, with its names marked.
use crate::python::is_space;
use crate::room;
use crate::signs::{is_in_graph, read_greek, read_objects};
use crate::tree::{Binds, Held, Names, Node, Piece, Sign, Str, Tree, builtin, grouped, name, num, op, own_theta, word};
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
        c if is_in_graph(c) => {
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
        c if "-+=<>,:;&.^'{}_]!".contains(c) => (Kind::Sign, 1),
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
    let (mut out, mut at): (Vec<Token>, _) = (vec![], 0);
    while at < text.len() {
        let (kind, end) = scan(text, at)?;
        match kind {
            Kind::Space => {}
            // the + of +3 says nothing
            Kind::Sign if &text[at..end] == "+" && out.last().is_none_or(|(k, v)| matches!(k, Kind::Open | Kind::Begin | Kind::Row) || NO_VALUE.contains(&&**v)) => {}
            Kind::Name => out.push((kind, with_braces(&text[at..end]))),
            _ => out.push((kind, text[at..end].into())),
        }
        at = end;
    }
    out.push((Kind::End, "".into()));
    mixed(braced(out)?)
}

/// behind these a value starts
const NO_VALUE: [&str; 15] = ["{", "...", ",", ":", ";", "&", "=", "<", ">", "+", "-", "\\cdot", "\\to", "\\le", "\\ge"];

/// `2\frac{1}{2}` is two and a half, if whole numbers stand there. Between other factors Desmos doesn't take it
fn mixed(mut ts: Vec<Token>) -> Option<Vec<Token>> {
    let whole = |t: &Token| t.0 == Kind::Num && !t.1.contains('.');
    let mut n = 0;
    while n + 8 < ts.len() {
        let braces = [(2, "{"), (4, "}"), (5, "{"), (7, "}")].iter().all(|(k, v)| ts[n + k].1 == *v);
        if ts[n + 1].1 == "\\frac" && braces && whole(&ts[n]) && whole(&ts[n + 3]) && whole(&ts[n + 6]) {
            let is_factor = |(kind, v): &Token| match kind {
                Kind::Name | Kind::Letter | Kind::Num | Kind::Close => true,
                Kind::Command | Kind::Operator => !matches!(&**v, "\\cdot" | "\\to" | "\\le" | "\\ge" | "\\operatorname{for}" | "\\operatorname{with}"),
                _ => v == "}",
            };
            if n > 0 && is_factor(&ts[n - 1]) || ts[n + 8].0 == Kind::Num || ts[n + 8].1 == "\\frac" {
                return None;
            }
            ts.insert(n + 8, (Kind::Close, "\\right)".into()));
            ts.insert(n + 1, (Kind::Sign, "+".into()));
            ts.insert(n, (Kind::Open, "\\left(".into()));
            n += 9;
        }
        n += 1;
    }
    Some(ts)
}

/// x^2 is x^{2} and `\frac12` is `\frac{1}{2}`, as Desmos reads it: of a number the first digit alone counts
fn braced(mut ts: Vec<Token>) -> Option<Vec<Token>> {
    if !ts.iter().any(|(k, v)| *k == Kind::Root || matches!(&**v, "^" | "_" | "\\sqrt" | "\\frac")) {
        return Some(ts);
    }
    ts.reverse(); // the next one stands at the end
    let mut b = Braces { out: Vec::with_capacity(ts.len()), ts };
    while !b.ts.is_empty() {
        b.one()?;
    }
    Some(b.out)
}

struct Braces<'a> {
    ts: Vec<Token<'a>>,
    out: Vec<Token<'a>>,
}

impl Braces<'_> {
    fn sees(&self, v: &str) -> bool {
        self.ts.last().is_none_or(|t| t.1 == v || t.0 == Kind::End)
    }

    fn one(&mut self) -> Option<()> {
        let _room = room::enter()?;
        let (kind, v) = self.ts.pop()?;
        let wants = match &*v {
            "^" | "_" | "\\sqrt" => 1,
            "\\frac" => 2,
            _ => 0,
        };
        let end = if kind == Kind::Root { Some("]") } else if v == "{" { Some("}") } else { None };
        self.out.push((kind, v));
        if let Some(end) = end {
            while !self.sees(end) {
                self.one()?;
            }
            if self.ts.last().is_some_and(|t| t.0 != Kind::End) {
                self.out.extend(self.ts.pop());
                if kind == Kind::Root {
                    self.wanted()?;
                }
            }
        }
        for _ in 0..wants {
            self.wanted()?;
        }
        Some(())
    }

    fn wanted(&mut self) -> Option<()> {
        let (kind, v) = self.ts.last()?.clone();
        if v == "{" {
            return self.one();
        }
        if kind == Kind::Num && !v.starts_with('.') || kind == Kind::Letter || matches!(&*v, "\\pi" | "\\tau" | "\\theta" | "\\infty" | "\\frac") {
            self.out.push((Kind::Sign, "{".into()));
            if kind == Kind::Num && v.len() > 1 {
                self.ts.pop();
                self.ts.push((kind, v[1..].to_string().into()));
                self.ts.push((kind, v[..1].to_string().into()));
            }
            self.one()?;
            self.out.push((Kind::Sign, "}".into()));
        }
        Some(())
    }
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

/// `\sin^{-1}` is `\arcsin`, and `\arcsin^{-1}` is `\sin`
#[rustfmt::skip]
const ARC: [(&str, &str); 12] = [("sin", "arcsin"), ("cos", "arccos"), ("tan", "arctan"), ("csc", "arccsc"), ("sec", "arcsec"), ("cot", "arccot"),
    ("sinh", "arcsinh"), ("cosh", "arccosh"), ("tanh", "arctanh"), ("csch", "arccsch"), ("sech", "arcsech"), ("coth", "arccoth")];

fn arc(f: &str) -> Option<&'static str> {
    ARC.iter().find_map(|(a, b)| if *a == f { Some(*b) } else if *b == f { Some(*a) } else { None })
}

/// may it stand without brackets, like `\sin x`?
fn is_loose(f: &str) -> bool {
    f == "ln" || f == "log" || arc(f).is_some()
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

/// sin of `\sin` and of `\operatorname{sin}`
fn function_in(latex: &str) -> &str {
    if latex.starts_with("\\operatorname{") { operator(latex) } else { latex.strip_prefix('\\').unwrap_or("") }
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
    /// where the dx of the integral stands that is being read
    ends: Option<usize>,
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

    fn is_name(&self, at: usize) -> bool {
        self.t.get(at).is_some_and(|(k, v)| matches!(k, Kind::Name | Kind::Letter) || v == "\\theta")
    }

    fn name(&mut self) -> Option<Str> {
        if self.take("\\theta") {
            return Some("θ".into()); // as a name of its own: own_theta
        }
        if !matches!(self.kind()?, Kind::Name | Kind::Letter) {
            return None;
        }
        self.next().map(Str::from)
    }

    /// y(t)=2t, a whole formula: Desmos draws it as a curve of its own t, but y(3) is y times 3 everywhere. Some(None): there is none
    fn curve(&mut self) -> Option<Option<Tree>> {
        if !(self.sees("x") || self.sees("y")) || self.t.get(self.i + 1)?.1 != "\\left(" {
            return Some(None);
        }
        let start = self.i;
        let (y, mut own) = (Str::from(self.next()?), vec![]);
        while self.take(if own.is_empty() { "\\left(" } else { "," }) && self.is_name(self.i) {
            own.push(self.name()?);
        }
        if own.is_empty() || !self.take("\\right)") || !self.take("=") {
            self.i = start;
            return Some(None);
        }
        if own.contains(&y) {
            return None; // x(x)=2 is a mistake in Desmos
        }
        let body = self.sum()?;
        if self.peek().and_then(sign_of).is_some() {
            self.i = start;
            return Some(None);
        }
        let head = Tree::new(Call(y, own.iter().cloned().map(name).collect(), Held(false)));
        Some(Some(Tree::new(Compare(head, vec![(Sign::Equal, own_theta(&body, &own, "θ"))]))))
    }

    fn whole(&mut self) -> Option<Tree> {
        let first = self.curve()?;
        let mut x = self.clause(first)?;
        if self.sees(",") {
            let mut xs = vec![x];
            while self.take(",") {
                xs.push(self.clause(None)?);
            }
            if xs.iter().any(|y| matches!(**y, Num(_) | Word(_) | Op(..) | Neg(_) | Abs(_) | List(_) | Compare(..) | Builtin(..))) {
                return None; // only actions stand beside each other without brackets
            }
            x = group(xs);
        }
        (self.kind()? == Kind::End).then_some(x)
    }

    /// a value or an action, with any `for` / `with` behind it. x: it is read already
    fn clause(&mut self, x: Option<Tree>) -> Option<Tree> {
        let mut x = if x.is_some() { x? } else { self.compare()? };
        while self.sees("\\operatorname{for}") || self.sees("\\operatorname{with}") {
            let is_for = self.sees("\\operatorname{for}");
            self.i += 1;
            let mut binds = vec![self.binding()?];
            while self.sees(",") && self.is_name(self.i + 1) && self.t.get(self.i + 2)?.1 == "=" {
                self.i += 1;
                binds.push(self.binding()?);
            }
            let own: Vec<Str> = binds.iter().map(|(n, _)| n.clone()).collect();
            x = crate::syntax::bind(is_for, own_theta(&x, &own, "θ"), binds);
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
        while self.ends != Some(self.i) {
            room::has_room_for(&mut parts).then_some(())?;
            if self.kind()? == Kind::Num && self.t.get(self.i - 1)?.0 == Kind::Num {
                return None; // Desmos reads 2 3 as 23
            }
            if self.take("\\cdot") {
                let b = if self.take("-") { Tree::new(Neg(self.power()?)) } else { self.power()? };
                a = op('*', a, b);
            } else if self.factor_follows()? {
                a = op('*', a, self.power()?);
            } else {
                break;
            }
        }
        Some(a)
    }

    fn factor_follows(&self) -> Option<bool> {
        Some(matches!(self.kind()?, Kind::Name | Kind::Letter | Kind::Num | Kind::Open | Kind::Operator | Kind::Command | Kind::Begin | Kind::Root)
            && !matches!(self.peek()?, "\\operatorname{for}" | "\\operatorname{with}" | "\\to" | "\\le" | "\\ge" | "\\cdot"))
    }

    /// What `\sin` without brackets is taken of: all factors that follow, `\sin 2bc` is `\sin(2bc)`. With anything but numbers, names
    /// and sums and fractions of them in it Desmos wants brackets: `\sin b\cos b` is a mistake there
    fn loose(&mut self) -> Option<Tree> {
        let (first, mut a) = (self.i, None);
        while self.ends != Some(self.i) {
            a = match a {
                Some(a) if self.take("\\cdot") => Some(op('*', a, self.power()?)),
                Some(a) if self.factor_follows()? => Some(op('*', a, self.power()?)),
                None if self.factor_follows()? => Some(self.power()?),
                _ => {
                    a.as_ref()?;
                    break;
                }
            };
        }
        if self.sees("\\left(") {
            return None;
        }
        let mut before: (Kind, &str) = (Kind::Command, "");
        for (n, (kind, v)) in self.t.iter().enumerate().take(self.i).skip(first) {
            let v = &**v;
            let plain = match kind {
                Kind::Num | Kind::Name | Kind::Letter | Kind::Close => true,
                Kind::Sign => !matches!(v, "!" | "." | "'" | ","),
                _ => matches!(v, "\\frac" | "\\cdot" | "\\left(") || WORDS.iter().any(|(_, latex)| *latex == v),
            };
            let minus = v == "-" && matches!(before.1, "{" | "\\left(") && !(self.t[n - 2].1 == "^" && self.t.get(n + 2)?.1 == "}");
            let called = v == "\\left(" && (n == first || matches!(before.0, Kind::Name | Kind::Letter));
            if !plain || minus || called || *kind == Kind::Num && before.0 == Kind::Num {
                return None;
            }
            before = (*kind, v);
        }
        a
    }

    fn power(&mut self) -> Option<Tree> {
        let mut a = self.atom()?;
        loop {
            if self.take("^") {
                a = op('^', a, self.in_braces()?);
                if self.sees("^") {
                    return None; // two powers on top of each other
                }
            } else if self.take("!") {
                a = builtin("factorial", vec![a]);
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
            let mut x = self.clause(None)?;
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

    /// the body behind `\int_{0}^{1}`, up to its own dx, which is the first one that doesn't belong to an integral inside
    fn integral(&mut self) -> Option<(Tree, Str)> {
        let (mut at, mut deep, mut inside, before) = (self.i, 0, 0, self.ends);
        while deep != 0 || inside != 0 || self.t.get(at)?.1 != "d" || !self.is_name(at + 1) {
            let (kind, v) = self.t.get(at)?;
            if *kind == Kind::End || deep < 0 {
                return None;
            }
            deep += i32::from(matches!(kind, Kind::Open | Kind::Begin | Kind::Root) || v == "{");
            deep -= i32::from(matches!(kind, Kind::Close | Kind::Finish) || v == "}" || v == "]");
            if deep == 0 {
                inside += i32::from(v == "\\int") - i32::from(v == "d" && matches!(self.t.get(at + 1)?.0, Kind::Name | Kind::Letter));
            }
            at += 1;
        }
        self.ends = Some(at);
        let body = self.signed()?;
        if self.i != at {
            return None; // an integral is of a product
        }
        (self.i, self.ends) = (at + 1, before);
        let n = self.name()?;
        Some((own_theta(&body, std::slice::from_ref(&n), "θ"), n))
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
            // \frac{d}{dx}x^{2}, whether or not something is called d
            "\\frac" if ["{", "d", "}", "{", "d"].iter().enumerate().all(|(n, v)| self.t.get(self.i + n).is_some_and(|t| t.1 == *v)) && self.t.get(self.i + 5)?.1 != "}" => {
                self.i += 5;
                let n = if self.take("\\theta") { word("theta") } else { name(self.name()?) };
                self.need("}")?;
                return Some(builtin("derivative", vec![self.signed()?, n]));
            }
            "\\frac" => return Some(op('/', self.in_braces()?, self.in_braces()?)),
            "\\sqrt" if self.sees("{") => return Some(builtin("sqrt", vec![self.in_braces()?])),
            "\\sum" | "\\prod" | "\\int" if self.take("_") => {
                // \sum_{k=1}^{10}body: the body goes as far as the product does
                let (low, high, body, n);
                if v == "\\int" {
                    low = self.in_braces()?;
                    self.need("^")?;
                    high = self.in_braces()?;
                    (body, n) = self.integral()?;
                } else {
                    self.need("{")?;
                    (n, low) = self.binding()?;
                    self.need("}")?;
                    self.need("^")?;
                    high = self.in_braces()?;
                    body = own_theta(&self.signed()?, std::slice::from_ref(&n), "θ");
                }
                let range = Tree::new(List(vec![Tree::new(Range(low, Some(high)))]));
                return Some(builtin(&v[1..], vec![Tree::new(For(body, vec![(n, range)]))]));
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
        let mut f = if f == "sgn" { "sign" } else { f };
        let base = if v == "\\log" && self.take("_") { Some(self.in_braces()?) } else { None }; // \log_{2}(8)
        let mut power = None;
        if is_loose(f) && self.take("^") {
            let to = self.in_braces()?; // \sin^{2}x is \sin(x)^{2}, but \sin^{-1}x is \arcsin(x)
            match (&*to, arc(f)) {
                (Neg(one), Some(other)) if one.is_one() => f = other,
                (Num(n), _) if &**n == "2" => power = Some(to),
                _ => return None,
            }
        }
        let mut xs = if self.sees("\\left(") {
            self.args()?
        } else if is_loose(f) {
            vec![self.loose()?]
        } else {
            return None;
        };
        if base.is_some() && xs.len() != 1 {
            return None;
        }
        xs.extend(base);
        let x = builtin(f, xs);
        Some(if let Some(power) = power { op('^', x, power) } else { x })
    }

    fn cases(&mut self) -> Option<Tree> {
        let (mut cases, mut other) = (vec![], None);
        loop {
            let c = self.clause(None)?;
            if self.take(":") {
                cases.push((c, self.clause(None)?));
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

/// functions: the names that are defined with values in brackets
pub fn parse(text: &str, functions: &Names) -> Option<Tree> {
    let text = read_greek(text);
    Parser { t: tokens(&text)?, i: 0, functions, ends: None }.whole()
}

/// how tightly a tree holds together: what needs brackets inside what
fn level(x: &Node) -> u32 {
    match x {
        For(..) | With(..) => 0,
        Compare(..) | Set(..) => 1,
        Neg(_) | Op('+' | '-', ..) => 2,
        Builtin(f, ..) if matches!(&**f, "sum" | "prod" | "int" | "derivative") => 2,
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
            if let ("derivative", [x, n]) = (&**f, &xs[..]) {
                out.push_str(&format!("\\frac{{d}}{{d{}}}", show(n).trim()));
                return put(x, 6, out);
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
    let first = text.chars().next().filter(|&c| is_in_graph(c))?;
    let start = first.len_utf8();
    let inside = text[start..].strip_prefix("_{").map_or(0, |s| s.bytes().take_while(u8::is_ascii_alphanumeric).count());
    Some(if inside > 0 && text[start + 2 + inside..].starts_with('}') { start + 3 + inside } else { start })
}

/// ... or \theta, as a parameter
fn param_at(text: &str) -> Option<usize> {
    let Some(rest) = text.strip_prefix("\\theta") else { return name_at(text) };
    Some(text.len() - rest.trim_start_matches(is_space).len())
}

/// \theta as the name it is in a function of theta
fn with_theta(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find("\\theta") {
        let after = &rest[at + 6..];
        out += &rest[..at];
        if after.starts_with(|c: char| c.is_ascii_alphabetic()) {
            out += "\\theta";
            rest = after;
        } else {
            out += "θ";
            rest = after.trim_start_matches(is_space);
        }
    }
    out + rest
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
        // y=2x is a line to draw, not a definition
        Some((name, params, at)) if !matches!(name, "x" | "y" | "e") && (name != "r" || params.is_some()) => {
            let params: Option<Vec<Str>> = params.map(|p| with_theta(p).split(',').map(Str::from).collect());
            let own_theta = params.iter().flatten().any(|p| &**p == "θ");
            Defined { name: Some(name.into()), params, body: if own_theta { with_theta(&latex[at..]) } else { latex[at..].into() } }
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
        let mut size = param_at(inside)?;
        while let Some(more) = inside[size..].strip_prefix(',') {
            size += 1 + param_at(more)?;
        }
        params = Some(&inside[..size]);
        rest = inside[size..].strip_prefix("\\right)")?;
    }
    let body = rest.strip_prefix('=').filter(|s| !s.starts_with('='))?;
    Some((name, params, latex.len() - body.len()))
}

/// the tokens of a formula without what the normal form may change
fn bones(ts: &[Token]) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for (kind, v) in ts {
        let v = &**v;
        if matches!(v, "\\left(" | "\\right)" | "\\cdot") {
            continue;
        }
        if all.last().is_some_and(|w| w == BEGIN || w == "&" || w == "\\\\") && (matches!(kind, Kind::Row | Kind::Finish) || v == "&") {
            all.push("0".into()); // an empty cell of a matrix
        }
        all.push(match v {
            _ if is_function(function_in(v)) => format!("\\{}", function_in(v)),
            "\\arg" => "\\operatorname{arg}".into(),
            "\\operatorname{sgn}" => "\\operatorname{sign}".into(),
            "\\theta" => "θ".into(),
            "!" => "\\operatorname{factorial}".into(),
            _ => v.into(),
        });
        if all.len() > 5
            && all.ends_with(&["^", "{", "-", "1", "}"].map(String::from))
            && let Some(other) = arc(function_in(&all[all.len() - 6]))
        {
            all.truncate(all.len() - 6);
            all.push(if is_function(other) { format!("\\{other}") } else { format!("\\operatorname{{{other}}}") });
        }
    }
    let mut out = Vec::with_capacity(all.len());
    let mut n = 0;
    while n < all.len() {
        let is = |k: usize, v: &str| all.get(n + k).is_some_and(|w| w == v);
        if n > 0 && is(0, ":") && is(1, "1") && (is(2, ",") || is(2, "\\right\\}")) {
            n += 2;
            continue;
        }
        out.push(std::mem::take(&mut all[n]));
        n += 1;
    }
    out
}

/// does the normal form put a sign elsewhere: the ! of 5!, the power of `\sin^{2}x`?
fn moves(ts: &[Token]) -> bool {
    let is_powered = |mut n: usize| {
        if ts[n].1 == "}" {
            while n > 0 && ts[n].1 != "{" {
                n -= 1; // \log_{2}^{2}
            }
            if n < 2 {
                return false;
            }
            n -= 2;
        }
        is_loose(function_in(&ts[n].1))
    };
    ts.iter().enumerate().any(|(n, (_, v))| v == "!" || v == "^" && n > 0 && is_powered(n - 1))
}

fn same_bones(new: &str, old: &str) -> Option<bool> {
    let (new, old) = (read_greek(new), read_greek(old));
    let old = tokens(&old)?;
    let (mut a, mut b) = (bones(&tokens(&new)?), bones(&old));
    if a != b && moves(&old) {
        a.sort_unstable();
        b.sort_unstable();
    }
    Some(a == b)
}

/// a formula kept as it is, with the names in it marked
pub fn raw(text: &str) -> Tree {
    let text = &*read_objects(text);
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

/// (1,2), a_1 and 2*3 as Desmos itself writes them, which takes both. None: nothing to change, or it can't be read then either
pub fn proper(text: &str) -> Option<String> {
    #[derive(PartialEq)]
    enum Wait { Left, Root, For(&'static str) }
    let (mut waits, mut out, mut rest) = (vec![], String::new(), text);
    let word = |s: &str| s.bytes().take_while(u8::is_ascii_alphabetic).count();
    while let Some(first) = rest.chars().next() {
        let mut take = first.len_utf8();
        let mut say = None;
        match first {
            '\\' => {
                let after = &rest[1..];
                let long = word(after);
                let trimmed = after[long..].trim_start_matches(is_space);
                let space = after.len() - long - trimmed.len();
                match &after[..long] {
                    side @ ("left" | "right") if !trimmed.is_empty() => {
                        let mark = if ["\\{", "\\}", "\\|"].iter().any(|m| trimmed.starts_with(m)) { 2 } else { trimmed.chars().next()?.len_utf8() };
                        take = 1 + long + space + mark;
                        if side == "left" {
                            waits.push(Wait::Left);
                        } else if waits.pop() != Some(Wait::Left) {
                            return None;
                        }
                    }
                    "sqrt" if trimmed.starts_with('[') => {
                        take = 1 + long + space + 1;
                        waits.push(Wait::Root);
                    }
                    "" if after.starts_with('{') => {
                        (take, say) = (2, Some("\\left\\{".to_string()));
                        waits.push(Wait::For("\\}"));
                    }
                    "" if after.starts_with('}') => {
                        (take, say) = (2, Some("\\right\\}".to_string()));
                        if waits.pop() != Some(Wait::For("\\}")) {
                            return None;
                        }
                    }
                    "" => take = 1 + after.chars().next().map_or(0, char::len_utf8),
                    _ => take = 1 + long,
                }
            }
            '(' | '[' => {
                say = Some(format!("\\left{first}"));
                waits.push(Wait::For(if first == '(' { ")" } else { "]" }));
            }
            ')' | ']' => match waits.pop() {
                Some(Wait::Root) if first == ']' => {}
                Some(Wait::For(it)) if it.starts_with(first) => say = Some(format!("\\right{first}")),
                _ => return None,
            },
            '*' => say = Some("\\cdot ".into()),
            '<' | '>' if rest[1..].starts_with('=') => (take, say) = (2, Some(if first == '<' { "\\le " } else { "\\ge " }.into())),
            '_' => {
                if let Some(c) = rest[1..].chars().next().filter(char::is_ascii_alphanumeric) {
                    (take, say) = (2, Some(format!("_{{{c}}}")));
                }
            }
            _ => {}
        }
        out += say.as_deref().unwrap_or(&rest[..take]);
        rest = &rest[take..];
    }
    if out == text || !waits.is_empty() {
        return None;
    }
    let d = split_define(&out);
    let is_read = match *read(&d.body, &Names::new()) {
        Latex(_) => false,
        Compare(..) => d.name.is_none(), // f(x)=x=2 is half typed
        _ => true,
    };
    is_read.then_some(out)
}

pub fn read(text: &str, functions: &Names) -> Tree {
    let said = || {
        let x = parse(text, functions)?;
        let s = show(&x);
        (parse(&s, functions)? == x && same_bones(&s, text)?).then_some(x)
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
