//! Desmos LaTeX -> tree. The grammar follows hotplot/formula.py, with more ways to write the same.
use crate::num::{self, Num};
use std::collections::HashMap;

/// names are numbers: `Names` knows which
pub type Name = u32;

#[derive(Default)]
pub struct Names {
    pub list: Vec<String>,
    map: HashMap<String, Name>,
}

impl Names {
    pub fn id(&mut self, s: &str) -> Name {
        if let Some(&i) = self.map.get(s) {
            return i;
        }
        self.list.push(s.to_string());
        self.map.insert(s.to_string(), self.list.len() as u32 - 1);
        self.list.len() as u32 - 1
    }
    pub fn find(&self, s: &str) -> Option<Name> {
        self.map.get(s).copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Eq,
    Lt,
    Gt,
    Le,
    Ge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    /// a product without a sign: the same, but for two points
    Beside,
    Div,
    Pow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Big {
    Sum,
    Product,
    Integral,
}

/// `where` a random draw is written is part of what it draws
#[derive(Clone, Debug)]
pub enum Ast {
    Num(Num),
    Name(Name),
    Call(Name, Vec<Ast>),
    /// f'(x)
    Slope(Name, Vec<Ast>),
    Fn(Fun, Vec<Ast>, u32),
    Op(Op, Box<Ast>, Box<Ast>),
    Neg(Box<Ast>),
    Fact(Box<Ast>),
    List(Vec<Ast>),
    Range(Option<Box<Ast>>, Option<Box<Ast>>),
    At(Box<Ast>, Vec<Ast>),
    Member(Box<Ast>, bool),
    /// a point, or several actions
    Group(Vec<Ast>),
    When(Vec<(Ast, Option<Ast>)>, Option<Box<Ast>>),
    Compare(Vec<Ast>, Vec<Cmp>),
    Set(Name, Box<Ast>),
    For(Box<Ast>, Vec<(Name, Ast)>),
    With(Box<Ast>, Vec<(Name, Ast)>),
    /// \sum, \prod, \int: the body, its variable with the first value, the last value
    Big(Big, Box<Ast>, Box<(Name, Ast, Ast)>),
    /// a function of extra.rs, by its place there
    Extra(usize, Vec<Ast>),
    /// a number with a slider: value, least, most, step
    Slider(Box<[Option<Ast>; 4]>),
}

impl Ast {
    pub fn children(&self) -> Vec<&Ast> {
        match self {
            Ast::Num(_) | Ast::Name(_) => vec![],
            Ast::Slider(p) => p.iter().flatten().collect(),
            Ast::Call(_, xs) | Ast::Slope(_, xs) | Ast::Fn(_, xs, _) | Ast::List(xs) | Ast::Group(xs) | Ast::Compare(xs, _) => xs.iter().collect(),
            Ast::Op(_, a, b) => vec![a, b],
            Ast::Extra(_, xs) => xs.iter().collect(),
            Ast::Big(_, body, v) => vec![body, &v.1, &v.2],
            Ast::Neg(a) | Ast::Fact(a) | Ast::Member(a, _) | Ast::Set(_, a) => vec![a],
            Ast::Range(a, b) => a.iter().chain(b).map(|x| &**x).collect(),
            Ast::At(a, xs) => std::iter::once(&**a).chain(xs).collect(),
            Ast::When(cases, other) => cases.iter().flat_map(|(c, v)| std::iter::once(c).chain(v)).chain(other.iter().map(|x| &**x)).collect(),
            Ast::For(a, binds) | Ast::With(a, binds) => std::iter::once(&**a).chain(binds.iter().map(|b| &b.1)).collect(),
        }
    }
    /// f for this and everything in it
    pub fn walk(&self, f: &mut dyn FnMut(&Ast)) {
        f(self);
        for c in self.children() {
            c.walk(f);
        }
    }
}

macro_rules! functions {
    ($($id:ident $text:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Fun { $($id),* }
        impl Fun {
            pub fn find(s: &str) -> Option<Fun> { match s { $($text => Some(Fun::$id),)* _ => None } }
            pub fn text(self) -> &'static str { match self { $(Fun::$id => $text),* } }
        }
    };
}
functions! {
    Floor "floor", Ceil "ceil", Round "round", Abs "abs", Sign "sign", Mod "mod", Min "min", Max "max", Sqrt "sqrt", Exp "exp", Ln "ln",
    Log "log", Sin "sin", Cos "cos", Tan "tan", Arcsin "arcsin", Arccos "arccos", Arctan "arctan", Sinh "sinh", Cosh "cosh", Tanh "tanh",
    Csc "csc", Sec "sec", Cot "cot", Total "total", Mean "mean", Median "median", Count "count", Length "length", Join "join", Sort "sort",
    Shuffle "shuffle", Unique "unique", Repeat "repeat", Random "random", Polygon "polygon", Rgb "rgb", Hsv "hsv", Distance "distance",
    Midpoint "midpoint", Gcd "gcd", Lcm "lcm",
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(String),
    Name(Name),
    /// a sign, an opening or closing bracket, "to", "<=", ".." ...
    Sign(&'static str),
    Word(String),
    Dot,
    End,
}

/// unknown: a part of Desmos this engine has no words for; otherwise a mistake Desmos reports too
#[derive(Clone, Debug)]
pub struct Error {
    pub text: String,
    pub unknown: bool,
}
pub fn wrong<T>(text: impl Into<String>) -> Result<T, Error> {
    Err(Error { text: text.into(), unknown: false })
}
pub fn unknown<T>(text: impl Into<String>) -> Result<T, Error> {
    Err(Error { text: text.into(), unknown: true })
}

/// Greek letters are letters like others; these alone mean something: with an index (\pi_{a}) they are names too
const GREEK: [&str; 37] = ["alpha", "beta", "gamma", "delta", "epsilon", "varepsilon", "zeta", "eta", "vartheta", "iota", "kappa", "lambda", "mu", "nu", "xi", "varpi", "rho",
    "varrho", "sigma", "varsigma", "upsilon", "phi", "varphi", "chi", "psi", "omega", "Gamma", "Delta", "Theta", "Lambda", "Xi", "Pi", "Sigma", "Upsilon", "Phi", "Psi", "Omega"];
const ALONE: [&str; 4] = ["pi", "tau", "theta", "infty"];

/// the letter a name starts with, "a" or "\phi", and how long it is written
fn first_letter(s: &str) -> Option<(&str, usize)> {
    if let Some(rest) = s.strip_prefix('\\') {
        let n = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let word = &rest[..n];
        let gap = rest[n..].len() - rest[n..].trim_start().len();
        let index = rest[n + gap..].starts_with('_');
        return (GREEK.contains(&word) || word == "theta" || index && ALONE.contains(&word)).then_some((&s[..n + 1], n + 1 + if index { gap } else { 0 }));
    }
    s.chars().next().filter(|c| c.is_ascii_alphabetic()).map(|_| (&s[..1], 1))
}

fn tokens(s: &str, names: &mut Names) -> Result<Vec<Tok>, Error> {
    let c: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    let mut single = false; // after ^ or _ without braces: one sign
    while i < c.len() {
        let ch = c[i];
        if single && !ch.is_whitespace() {
            single = false;
            if ch != '{' {
                if ch == '\\' {
                    return unknown("a command as exponent without braces");
                }
                out.push(Tok::Sign("{"));
                out.push(if ch.is_ascii_digit() { Tok::Num(ch.to_string()) } else if ch.is_ascii_alphabetic() { Tok::Name(names.id(&ch.to_string())) } else {
                    return wrong(format!("did not expect {ch:?} after ^"));
                });
                out.push(Tok::Sign("}"));
                i += 1;
                continue;
            }
        }
        i += 1;
        match ch {
            ' ' | '\t' | '\n' | '\r' => {}
            '0'..='9' => {
                let from = i - 1;
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
                // "1...3" is a range, "1.5" and "1." are numbers, "2.x" no
                if i < c.len() && c[i] == '.' && !(i + 1 < c.len() && c[i + 1] == '.') {
                    i += 1;
                    while i < c.len() && c[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                out.push(Tok::Num(c[from..i].iter().collect()));
            }
            '.' => {
                if c[i..].starts_with(&['.', '.']) {
                    i += 2;
                    out.push(Tok::Sign("..."));
                } else if i < c.len() && c[i].is_ascii_digit() {
                    let from = i - 1;
                    while i < c.len() && c[i].is_ascii_digit() {
                        i += 1;
                    }
                    out.push(Tok::Num(c[from..i].iter().collect()));
                } else {
                    out.push(Tok::Dot);
                }
            }
            'A'..='Z' | 'a'..='z' => {
                let mut n = ch.to_string();
                index(&c, &mut i, &mut n)?;
                out.push(Tok::Name(names.id(&n)));
            }
            '\\' => {
                if i < c.len() && !c[i].is_ascii_alphabetic() {
                    let x = c[i];
                    i += 1;
                    match x {
                        ' ' | ',' | ';' | ':' | '!' => {}
                        '{' => out.push(Tok::Sign("\\{")),
                        '}' => out.push(Tok::Sign("\\}")),
                        _ => return unknown(format!("\\{x}")),
                    }
                    continue;
                }
                let from = i;
                while i < c.len() && c[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let w: String = c[from..i].iter().collect();
                if GREEK.contains(&w.as_str()) || ALONE.contains(&w.as_str()) {
                    let gap = c[i..].iter().take_while(|x| **x == ' ').count();
                    let indexed = c.get(i + gap) == Some(&'_');
                    if indexed || w == "theta" || GREEK.contains(&w.as_str()) {
                        i += if indexed { gap } else { 0 };
                        let mut n = format!("\\{w}");
                        index(&c, &mut i, &mut n)?;
                        out.push(Tok::Name(names.id(&n)));
                        continue;
                    }
                }
                match w.as_str() {
                    "left" | "right" => {
                        // the bracket itself says enough, but for |
                        while i < c.len() && c[i] == ' ' {
                            i += 1;
                        }
                        if i < c.len() && c[i] == '|' {
                            i += 1;
                            out.push(Tok::Sign(if w == "left" { "|(" } else { ")|" }));
                        }
                    }
                    "cdot" | "times" => out.push(Tok::Sign("*")),
                    "to" => out.push(Tok::Sign("->")),
                    "le" | "leq" => out.push(Tok::Sign("<=")),
                    "ge" | "geq" => out.push(Tok::Sign(">=")),
                    "lt" => out.push(Tok::Sign("<")),
                    "gt" => out.push(Tok::Sign(">")),
                    "lbrace" => out.push(Tok::Sign("\\{")),
                    "rbrace" => out.push(Tok::Sign("\\}")),
                    "operatorname" => {
                        let end = c[i..].iter().position(|&x| x == '}').map(|p| p + i);
                        let Some(end) = end else { return wrong("\\operatorname without its }") };
                        out.push(Tok::Word(c[i + 1..end].iter().collect()));
                        i = end + 1;
                    }
                    "space" | "quad" => {}
                    _ => {
                        if w == "log" && i < c.len() && c[i] == '_' {
                            i += 1;
                            single = true;
                            out.push(Tok::Word("log_".into()));
                        } else {
                            out.push(Tok::Word(w));
                        }
                    }
                }
            }
            '^' => {
                single = true;
                out.push(Tok::Sign("^"));
            }
            // after \sum, \prod, \int; a name takes its own
            '_' if matches!(out.last(), Some(Tok::Word(w)) if BIG.contains(&w.as_str())) => {
                single = true;
                out.push(Tok::Sign("_"));
            }
            _ => {
                let all = ["(", ")", "[", "]", "{", "}", "+", "-", "*", "/", "=", "<", ">", ",", ":", "'", "!", "|", "~", "%"];
                match all.iter().find(|x| x.starts_with(ch)) {
                    Some(&"~") => return unknown("a regression (~)"),
                    Some(&x) if x != "|" && x != "%" => out.push(Tok::Sign(x)),
                    _ => return wrong(format!("Sorry, I don't understand the {ch:?} symbol.")),
                }
            }
        }
    }
    out.push(Tok::End);
    Ok(out)
}

const BIG: [&str; 3] = ["sum", "prod", "int"];

/// the index behind a letter: a_{b}, a_1
fn index(c: &[char], i: &mut usize, n: &mut String) -> Result<(), Error> {
    if c.get(*i) != Some(&'_') {
        return Ok(());
    }
    if c.get(*i + 1) == Some(&'{') {
        let Some(end) = c[*i..].iter().position(|&x| x == '}').map(|p| p + *i) else { return wrong("a name without its }") };
        let sub: String = c[*i + 2..end].iter().filter(|x| !x.is_whitespace()).collect();
        *n = format!("{n}_{{{sub}}}");
        *i = end + 1;
    } else if let Some(x) = c.get(*i + 1) {
        *n = format!("{n}_{{{x}}}");
        *i += 2;
    }
    Ok(())
}

pub struct Parser<'a> {
    t: Vec<Tok>,
    i: usize,
    names: &'a Names,
    is_function: &'a dyn Fn(Name) -> bool,
    draws: &'a mut u32,
    /// inside an integral, which ends at its dx
    integral: bool,
}

type R<T> = Result<T, Error>;

impl Parser<'_> {
    fn peek(&self) -> &Tok {
        &self.t[self.i]
    }
    fn at(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Sign(x) if *x == s)
    }
    fn at_word(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Word(x) if x == s)
    }
    fn take(&mut self, s: &str) -> bool {
        let y = self.at(s);
        self.i += y as usize;
        y
    }
    fn need(&mut self, s: &str) -> R<()> {
        if self.take(s) { Ok(()) } else { wrong(format!("expected {s:?}, found {}", self.show())) }
    }
    fn show(&self) -> String {
        match self.peek() {
            Tok::Num(s) => s.clone(),
            Tok::Name(n) => self.names.list[*n as usize].clone(),
            Tok::Sign(s) => s.to_string(),
            Tok::Word(s) => format!("\\{s}"),
            Tok::Dot => ".".into(),
            Tok::End => "the end".into(),
        }
    }
    fn name(&mut self) -> R<Name> {
        if let Tok::Name(n) = *self.peek() {
            self.i += 1;
            return Ok(n);
        }
        wrong(format!("expected a name, found {}", self.show()))
    }

    fn whole(&mut self) -> R<Ast> {
        let mut x = self.clause()?;
        if self.at(",") {
            let mut xs = vec![x];
            while self.take(",") {
                xs.push(self.clause()?);
            }
            x = Ast::Group(xs);
        }
        if *self.peek() != Tok::End { wrong(format!("left over: {}", self.show())) } else { Ok(x) }
    }

    /// a value or an action, with any `for` / `with` behind it
    fn clause(&mut self) -> R<Ast> {
        let mut x = self.compare()?;
        while self.at_word("for") || self.at_word("with") {
            x = self.bound(x)?;
        }
        Ok(x)
    }
    fn bound(&mut self, x: Ast) -> R<Ast> {
        let is_for = self.at_word("for");
        self.i += 1;
        let mut binds = vec![self.binding()?];
        while self.at(",") && matches!(self.t[self.i + 1], Tok::Name(_)) && self.t.get(self.i + 2) == Some(&Tok::Sign("=")) {
            self.i += 1;
            binds.push(self.binding()?);
        }
        Ok(if is_for { Ast::For(x.into(), binds) } else { Ast::With(x.into(), binds) })
    }
    fn binding(&mut self) -> R<(Name, Ast)> {
        let n = self.name()?;
        self.need("=")?;
        Ok((n, self.sum()?))
    }

    fn comparison(&self) -> Option<Cmp> {
        match self.peek() {
            Tok::Sign("=") => Some(Cmp::Eq),
            Tok::Sign("<") if self.t[self.i + 1] == Tok::Sign("=") => Some(Cmp::Le),
            Tok::Sign(">") if self.t[self.i + 1] == Tok::Sign("=") => Some(Cmp::Ge),
            Tok::Sign("<") => Some(Cmp::Lt),
            Tok::Sign(">") => Some(Cmp::Gt),
            Tok::Sign("<=") => Some(Cmp::Le),
            Tok::Sign(">=") => Some(Cmp::Ge),
            _ => None,
        }
    }
    fn compare(&mut self) -> R<Ast> {
        let a = self.sum()?;
        if self.take("->") {
            let Ast::Name(n) = a else { return wrong("only a name can be assigned") };
            let mut v = self.sum()?;
            while self.at_word("with") {
                v = self.bound(v)?;
            }
            return Ok(Ast::Set(n, v.into()));
        }
        if self.comparison().is_none() {
            return Ok(a);
        }
        let (mut values, mut signs) = (vec![a], vec![]);
        while let Some(c) = self.comparison() {
            self.i += 1 + (matches!(c, Cmp::Le | Cmp::Ge) && !self.at("<=") && !self.at(">=")) as usize;
            signs.push(c);
            values.push(self.sum()?);
        }
        Ok(Ast::Compare(values, signs))
    }

    fn sum(&mut self) -> R<Ast> {
        self.take("+");
        let mut a = self.signed()?;
        loop {
            let op = if self.take("+") { Op::Add } else if self.take("-") { Op::Sub } else { return Ok(a) };
            a = Ast::Op(op, a.into(), self.signed()?.into());
        }
    }
    fn signed(&mut self) -> R<Ast> {
        if self.take("-") { Ok(Ast::Neg(self.signed()?.into())) } else { self.product() }
    }
    /// dx
    fn at_end_of_integral(&self) -> bool {
        matches!((self.peek(), self.t.get(self.i + 1)), (Tok::Name(d), Some(Tok::Name(_))) if self.names.list[*d as usize] == "d")
    }
    /// f within brackets: a dx there doesn't end the integral around them
    fn within<T>(&mut self, integral: bool, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let before = std::mem::replace(&mut self.integral, integral);
        let y = f(self);
        self.integral = before;
        y
    }
    fn starts_value(&self) -> bool {
        match self.peek() {
            Tok::Name(_) if self.integral && self.at_end_of_integral() => false,
            Tok::Num(_) | Tok::Name(_) => true,
            Tok::Sign(s) => ["(", "[", "\\{", "|("].contains(s),
            Tok::Word(w) => w != "for" && w != "with",
            _ => false,
        }
    }
    fn product(&mut self) -> R<Ast> {
        let mut a = self.power()?;
        loop {
            if self.take("*") {
                let b = if self.take("-") { Ast::Neg(self.power()?.into()) } else { self.power()? };
                a = Ast::Op(Op::Mul, a.into(), b.into());
            } else if self.take("/") {
                let b = if self.take("-") { Ast::Neg(self.power()?.into()) } else { self.power()? };
                a = Ast::Op(Op::Div, a.into(), b.into());
            } else if self.starts_value() {
                a = Ast::Op(Op::Beside, a.into(), self.power()?.into());
            } else {
                return Ok(a);
            }
        }
    }
    fn braced(&mut self) -> R<Ast> {
        self.need("{")?;
        let a = self.within(false, |s| s.sum())?;
        self.need("}")?;
        Ok(a)
    }
    fn power(&mut self) -> R<Ast> {
        let mut a = self.atom()?;
        loop {
            if self.take("^") {
                a = Ast::Op(Op::Pow, a.into(), self.braced()?.into());
            } else if self.take("!") {
                a = Ast::Fact(a.into());
            } else if self.take("[") {
                a = Ast::At(a.into(), self.items("]")?);
            } else if *self.peek() == Tok::Dot {
                self.i += 1;
                a = self.member(a)?;
            } else {
                return Ok(a);
            }
        }
    }
    fn member(&mut self, a: Ast) -> R<Ast> {
        let w = match self.peek().clone() {
            Tok::Word(w) => w,
            Tok::Name(n) => self.names.list[n as usize].clone(),
            _ => return wrong("Sorry, I don't understand the way that '.' is used here."),
        };
        self.i += 1;
        match w.as_str() {
            "x" => Ok(Ast::Member(a.into(), false)),
            "y" => Ok(Ast::Member(a.into(), true)),
            "z" => wrong("Cannot access coordinate '.z' of a 2d point."),
            _ => {
                let f = Fun::find(&w);
                let extra = if f.is_none() { crate::extra::find(&w) } else { None };
                if f.is_none() && extra.is_none() {
                    return unknown(format!(".{w}"));
                }
                let mut args = vec![a];
                if self.take("(") {
                    args.extend(self.items(")")?);
                    if f == Some(Fun::Length) && args.len() > 1 {
                        return wrong("Function 'length' requires only 1 argument.");
                    }
                }
                Ok(match f {
                    Some(f) => self.function(f, args),
                    None => Ast::Extra(extra.unwrap(), args),
                })
            }
        }
    }
    /// factors without a sign between them
    fn beside(&mut self) -> R<Ast> {
        let mut a = self.power()?;
        while matches!(self.peek(), Tok::Num(_) | Tok::Name(_)) || self.at_word("pi") || self.at_word("tau") {
            a = Ast::Op(Op::Beside, a.into(), self.power()?.into());
        }
        Ok(a)
    }
    fn big(&mut self, kind: Big) -> R<Ast> {
        self.need("_")?;
        if kind != Big::Integral {
            self.need("{")?;
            let n = self.name()?;
            self.need("=")?;
            let from = self.within(false, |s| s.sum())?;
            self.need("}")?;
            self.need("^")?;
            let to = self.braced()?;
            // all factors that follow belong to it, but no sum
            let body = self.signed()?;
            return Ok(Ast::Big(kind, body.into(), (n, from, to).into()));
        }
        let from = self.braced()?;
        self.need("^")?;
        let to = self.braced()?;
        let body = if self.at_end_of_integral() { Ast::Num(num::ONE) } else { self.within(true, |s| s.signed())? };
        if !self.at_end_of_integral() {
            return wrong("Integrand must end with an integration variable, like dx.");
        }
        self.i += 1;
        let n = self.name()?;
        if self.at("^") {
            return wrong("Integration variable cannot have a superscript.");
        }
        Ok(Ast::Big(kind, body.into(), (n, from, to).into()))
    }
    fn function(&mut self, f: Fun, args: Vec<Ast>) -> Ast {
        *self.draws += matches!(f, Fun::Random | Fun::Shuffle) as u32;
        Ast::Fn(f, args, *self.draws)
    }

    /// what stands in brackets, up to `end`
    fn items(&mut self, end: &str) -> R<Vec<Ast>> {
        let mut out = vec![];
        if self.take(end) {
            return Ok(out);
        }
        self.within(false, |s| {
            s.items_in(end, &mut out)?;
            Ok(out)
        })
    }
    fn items_in(&mut self, end: &str, out: &mut Vec<Ast>) -> R<()> {
        loop {
            let from = if self.at("...") { None } else { Some(self.clause()?) };
            if self.take("...") {
                let to = if self.at(end) || self.at(",") { None } else { Some(Box::new(self.sum()?)) };
                out.push(Ast::Range(from.map(Box::new), to));
            } else {
                out.push(from.unwrap());
            }
            if self.take(end) {
                return Ok(());
            }
            self.need(",")?;
        }
    }

    fn atom(&mut self) -> R<Ast> {
        let t = self.peek().clone();
        self.i += 1;
        match t {
            Tok::Num(s) => {
                // "2.x" does not exist, "2." does
                Ok(Ast::Num(num::literal(s.trim_end_matches('.'))))
            }
            Tok::Name(n) => {
                if self.take("'") {
                    self.need("(")?;
                    let args = self.items(")")?;
                    return Ok(Ast::Slope(n, args));
                }
                if self.at("(") && (self.is_function)(n) {
                    self.i += 1;
                    return Ok(Ast::Call(n, self.items(")")?));
                }
                if self.names.list[n as usize] == "e" {
                    return Ok(Ast::Num(num::float(std::f64::consts::E)));
                }
                Ok(Ast::Name(n))
            }
            Tok::Sign("(") => {
                let mut xs = self.items(")")?;
                match xs.len() {
                    0 => wrong("You need something in the parentheses."),
                    1 => Ok(xs.pop().unwrap()),
                    _ => Ok(Ast::Group(xs)),
                }
            }
            Tok::Sign("[") => Ok(Ast::List(self.items("]")?)),
            Tok::Sign("|(") => {
                let a = self.sum()?;
                self.need(")|")?;
                Ok(Ast::Fn(Fun::Abs, vec![a], 0))
            }
            Tok::Sign("\\{") => self.when(),
            Tok::Word(w) => self.word(&w),
            _ => {
                self.i -= 1;
                wrong(format!("did not expect {}", self.show()))
            }
        }
    }
    fn when(&mut self) -> R<Ast> {
        self.within(false, |s| s.cases())
    }
    fn cases(&mut self) -> R<Ast> {
        let mut cases = vec![];
        loop {
            let c = self.clause()?;
            if self.take(":") {
                cases.push((c, Some(self.clause()?)));
            } else if matches!(c, Ast::Compare(..)) {
                cases.push((c, None));
            } else {
                self.need("\\}")?;
                return Ok(Ast::When(cases, Some(c.into())));
            }
            if self.take("\\}") {
                return Ok(Ast::When(cases, None));
            }
            self.need(",")?;
        }
    }
    fn word(&mut self, w: &str) -> R<Ast> {
        let k = std::f64::consts::PI;
        match w {
            "pi" => return Ok(Ast::Num(num::float(k))),
            "tau" => return Ok(Ast::Num(num::float(2.0 * k))),
            "infty" => return Ok(Ast::Num(num::float(f64::INFINITY))),
            "dt" | "index" | "width" | "height" => return Ok(Ast::Name(self.names.find(&format!("\\{w}")).unwrap())),
            "frac" => {
                let a = self.braced()?;
                return Ok(Ast::Op(Op::Div, a.into(), self.braced()?.into()));
            }
            "sqrt" => {
                let root = if self.take("[") {
                    let a = self.sum()?;
                    self.need("]")?;
                    Some(a)
                } else {
                    None
                };
                let a = self.braced()?;
                return Ok(match root {
                    None => Ast::Fn(Fun::Sqrt, vec![a], 0),
                    Some(r) => Ast::Op(Op::Pow, a.into(), Ast::Op(Op::Div, Ast::Num(num::ONE).into(), r.into()).into()),
                });
            }
            "log_" => {
                let base = self.braced()?;
                self.need("(")?;
                let mut x = self.items(")")?;
                x.push(base);
                return Ok(self.function(Fun::Log, x));
            }
            _ => {}
        }
        if let Some(k) = BIG.iter().position(|b| *b == w) {
            return self.big([Big::Sum, Big::Product, Big::Integral][k]);
        }
        let mut f = Fun::find(w);
        let extra = if f.is_none() { crate::extra::find(w) } else { None };
        if f.is_none() && extra.is_none() {
            return unknown(format!("\\{w}"));
        }
        let mut power = None;
        if self.take("^") {
            let p = self.braced()?;
            // sin^{-1} is the other way round, not 1/sin
            let back = [(Fun::Sin, Fun::Arcsin), (Fun::Cos, Fun::Arccos), (Fun::Tan, Fun::Arctan)];
            match (&p, back.iter().find(|b| Some(b.0) == f)) {
                (Ast::Num(n), _) if n.v() == 2.0 => power = Some(p),
                (Ast::Neg(a), Some(b)) if matches!(**a, Ast::Num(n) if n.v() == 1.0) => f = Some(b.1),
                (Ast::Neg(_), _) => return unknown(format!("\\{w} to this power")),
                _ => return wrong(format!("Only {w}^2 and {w}^-1 are supported. Otherwise, use parens.")),
            }
        }
        let args = if self.take("(") {
            self.items(")")?
        } else if let (Tok::Num(_), true) = (self.peek(), f.is_some()) {
            vec![self.beside()?] // \sin 2\pi
        } else if let Tok::Name(n) = *self.peek() {
            self.i += 1; // \cos a_{1}: one name
            vec![Ast::Name(n)]
        } else {
            return unknown(format!("\\{w} without parentheses"));
        };
        let x = match f {
            Some(f) => self.function(f, args),
            None => Ast::Extra(extra.unwrap(), args),
        };
        Ok(match power {
            Some(p) => Ast::Op(Op::Pow, x.into(), p.into()),
            None => x,
        })
    }
}

pub fn parse(text: &str, names: &mut Names, is_function: &dyn Fn(Name) -> bool, draws: &mut u32) -> R<Ast> {
    let t = tokens(text, names)?;
    if t.len() == 1 {
        return wrong("nothing is written here");
    }
    Parser { t, i: 0, names, is_function, draws, integral: false }.whole()
}

/// "f(a,b)=body" -> (f, Some([a, b]), body); "a=body" -> (a, None, body); None when it is no definition (y=2x is a line to draw)
pub fn split_define(latex: &str) -> Option<(String, Option<Vec<String>>, &str)> {
    let skip = |s: &str| {
        let mut r = s.trim_start();
        while let Some(x) = r.strip_prefix("\\ ") {
            r = x.trim_start();
        }
        s.len() - r.len()
    };
    let one_name = |s: &str| -> Option<(String, usize)> {
        let (c, long) = first_letter(s)?;
        let rest = &s[long..];
        if rest.starts_with("_{") {
            let end = rest.find('}')?;
            let sub: String = rest[2..end].split_whitespace().collect();
            return sub.chars().all(|c| c.is_ascii_alphanumeric()).then(|| (format!("{c}_{{{sub}}}"), long + end + 1));
        }
        if rest.starts_with('_') {
            let d = rest[1..].chars().next()?;
            return Some((format!("{c}_{{{d}}}"), long + 1 + d.len_utf8()));
        }
        Some((c.to_string(), long))
    };
    let mut at = skip(latex);
    let (name, n) = one_name(&latex[at..])?;
    if ["x", "y", "r", "e"].contains(&name.as_str()) {
        return None;
    }
    at += n + skip(&latex[at + n..]);
    let mut rest = &latex[at..];
    let mut params = None;
    let open = ["\\left(", "("].into_iter().find(|p| rest.starts_with(p));
    if let Some(open) = open {
        let close = if open == "(" { ")" } else { "\\right)" };
        let end = rest.find(close)?;
        let mut list = vec![];
        for p in rest[open.len()..end].split(',') {
            let p = p.trim();
            let (n, used) = one_name(p)?;
            if used != p.len() {
                return None;
            }
            list.push(n);
        }
        params = Some(list);
        rest = rest[end + close.len()..].trim_start();
    }
    let body = rest.strip_prefix('=')?;
    Some((name, params, body))
}
