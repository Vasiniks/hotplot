//! Desmos LaTeX -> tree. The grammar follows hotplot/formula.py, with more ways to write the same.
use crate::num::{self, Num};
use std::collections::HashMap;

/// names are numbers: `Names` knows which
pub type Name = u32;

#[derive(Default)]
pub struct Names {
    pub list: Vec<String>,
    map: HashMap<String, Name>,
    /// complex mode: i is no free name
    pub complex: bool,
    /// the geometry calculator, with functions of its own (shapes.rs)
    pub geometry: bool,
    /// the 3D calculator: z, rho and phi are coordinates (space.rs)
    pub space: bool,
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
    pub fn is_i(&self, n: Name) -> bool {
        self.complex && self.list[n as usize] == "i"
    }
    /// (function of run.rs, function of extra.rs, its own name); the geometry calculator has two more
    fn function<'w>(&self, w: &'w str) -> Option<(Option<Fun>, Option<usize>, &'w str)> {
        function_of(w).or((self.geometry && crate::complain::makes_shapes(w) || self.space && crate::complain::makes_solids(w)).then_some((None, None, w)))
    }
    /// what a formula defines, if it does
    pub fn head<'a>(&self, latex: &'a str) -> Option<(String, Option<Vec<String>>, &'a str)> {
        split_define(latex).filter(|h| !self.space || h.1.is_some() || !matches!(h.0.as_str(), "x" | "y" | "z" | "r" | "\\rho" | "\\phi" | "\\theta")).filter(|h| !self.complex || h.0 != "i" && !h.1.as_ref().is_some_and(|p| p.iter().any(|p| p == "i")))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    /// \times: of two points in space the cross product, else like Mul
    Cross,
    /// a product without a sign: the same, but for two points
    Beside,
    Div,
    Pow,
    /// 5% of 20
    Of,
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
    /// f'(x), f''(x) ...: how many strokes
    Slope(Name, Vec<Ast>, u32),
    /// d/dx of something
    Diff(Box<Ast>, Name),
    /// a function by one of its other names (stddev), or \operatorname{abs}, which takes no points as the bars do
    Called(&'static str, Box<Ast>),
    /// L.total: a function called behind a dot
    Dot(Box<Ast>),
    Fn(Fun, Vec<Ast>, u32),
    Op(Op, Box<Ast>, Box<Ast>),
    Neg(Box<Ast>),
    Fact(Box<Ast>),
    List(Vec<Ast>),
    Range(Option<Box<Ast>>, Option<Box<Ast>>),
    At(Box<Ast>, Vec<Ast>),
    /// .x, .y, .z
    Member(Box<Ast>, char),
    /// 30\degree
    Degree(Box<Ast>),
    /// row by row, all equally long
    Matrix(Vec<Vec<Ast>>),
    /// M[rows;columns]
    Cell(Box<Ast>, Vec<Ast>, Vec<Ast>),
    /// a point, or several actions
    Group(Vec<Ast>),
    /// several actions without brackets
    Bare(Vec<Ast>),
    When(Vec<(Ast, Option<Ast>)>, Option<Box<Ast>>),
    Compare(Vec<Ast>, Vec<Cmp>),
    /// two conditions with "and" (true) or "or" between them
    Logic(bool, Box<Ast>, Box<Ast>),
    /// y~mx+b
    Regress(Box<Ast>, Box<Ast>),
    /// a parameter of a regression, by its definition and place; usize::MAX: what the regression leaves over
    Fitted(Name, usize),
    /// a column of a table: numbers, and names of the cells that are more than that
    Cells(Vec<Ast>),
    Set(Name, Box<Ast>),
    For(Box<Ast>, Vec<(Name, Ast)>),
    With(Box<Ast>, Vec<(Name, Ast)>),
    /// a point `for` 0<a<1: what moves, from, to
    Along(Box<Ast>, Box<(Name, Ast, Ast)>),
    /// \sum, \prod, \int: the body, its variable with the first value, the last value
    Big(Big, Box<Ast>, Box<(Name, Ast, Ast)>),
    /// a function of extra.rs, by its place there
    Extra(usize, Vec<Ast>),
    /// a function that is no value by itself (histogram, contains) or not of this calculator
    Foreign(String, Vec<Ast>),
    /// A^T
    Transposed(Box<Ast>, Name),
    /// a number with a slider: value, least, most, step
    Slider(Box<[Option<Ast>; 4]>),
}

/// one more name for the same: what is written, what it means
const SAME: [(&str, &str); 22] = [("stddev", "stdev"), ("stdDev", "stdev"), ("stddevp", "stdevp"), ("stdDevP", "stdevp"), ("variance", "var"), ("mcm", "lcm"), ("mcd", "gcd"), ("gcf", "gcd"), ("signum", "sign"),
    ("sgn", "sign"), ("arsinh", "arcsinh"), ("arcosh", "arccosh"), ("artanh", "arctanh"), ("arsech", "arcsech"), ("arcsch", "arccsch"), ("arcoth", "arccoth"), ("inverseCdf", "inversecdf"), ("TScore", "tscore"),
    ("arcsch", "arccsch"), ("arcosech", "arccsch"), ("cosec", "csc"), ("cosech", "csch")];
/// functions that are written with a backslash and stand without brackets too: \sin x
const LOOSE: [&str; 33] = ["sin", "cos", "tan", "csc", "sec", "cot", "arcsin", "arccos", "arctan", "arccsc", "arcsec", "arccot", "sinh", "cosh", "tanh", "csch", "sech", "coth", "arcsinh", "arccosh", "arctanh",
    "arccsch", "arcsech", "arccoth", "arsinh", "arcosh", "artanh", "arsech", "arcsch", "arcoth", "ln", "log", "cosec"];

/// \alpha, as "\\alpha": a letter of its own; other commands are names nobody would add a slider for
pub fn is_letter(n: &str) -> bool {
    n.strip_prefix('\\').is_some_and(|w| GREEK.contains(&w))
}

/// a name the way it is told to people: a_{bc} is a_bc
pub fn shown_name(n: &str) -> String {
    let n = n.trim();
    let (letter, index) = match n.split_once("_{") { Some((a, b)) => (a, format!("_{}", b.trim_end_matches('}'))), None => (n, String::new()) };
    const LETTERS: [(&str, &str); 42] = [("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ε"), ("varepsilon", "ε"), ("zeta", "ζ"), ("eta", "η"), ("theta", "θ"), ("vartheta", "ϑ"),
        ("iota", "ι"), ("kappa", "κ"), ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"), ("pi", "π"), ("varpi", "ϖ"), ("rho", "ρ"), ("varrho", "ϱ"), ("sigma", "σ"), ("varsigma", "ς"), ("tau", "τ"),
        ("upsilon", "υ"), ("phi", "φ"), ("varphi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"), ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"), ("Xi", "Ξ"), ("Pi", "Π"), ("Sigma", "Σ"),
        ("Upsilon", "Υ"), ("Phi", "Φ"), ("Psi", "Ψ"), ("Omega", "Ω"), ("infty", "∞"), ("ell", "ℓ")];
    let letter = match letter.strip_prefix('\\') {
        Some(w) => LETTERS.iter().find(|l| l.0 == w).map_or(w, |l| l.1),
        None => letter,
    };
    format!("{letter}{index}")
}

impl Ast {
    /// is there a piecewise part in it?
    pub fn has_cases(&self) -> bool {
        let mut y = false;
        self.walk(&mut |a| y |= matches!(a, Ast::When(..)));
        y
    }
    pub fn children(&self) -> Vec<&Ast> {
        match self {
            Ast::Num(_) | Ast::Name(_) | Ast::Fitted(..) => vec![],
            Ast::Slider(p) => p.iter().flatten().collect(),
            Ast::Call(_, xs) | Ast::Slope(_, xs, _) | Ast::Fn(_, xs, _) | Ast::List(xs) | Ast::Group(xs) | Ast::Bare(xs) | Ast::Cells(xs) | Ast::Compare(xs, _) => xs.iter().collect(),
            Ast::Op(_, a, b) | Ast::Logic(_, a, b) | Ast::Regress(a, b) => vec![a, b],
            Ast::Matrix(rows) => rows.iter().flatten().collect(),
            Ast::Cell(m, r, c) => std::iter::once(&**m).chain(r).chain(c).collect(),
            Ast::Extra(_, xs) | Ast::Foreign(_, xs) => xs.iter().collect(),
            Ast::Big(_, body, v) | Ast::Along(body, v) => vec![body, &v.1, &v.2],
            Ast::Diff(a, _) | Ast::Transposed(a, _) | Ast::Called(_, a) | Ast::Dot(a) | Ast::Degree(a) | Ast::Neg(a) | Ast::Fact(a) | Ast::Member(a, _) | Ast::Set(_, a) => vec![a],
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

/// A name without a letter, as other programs write them: \mathrm{_{a}}, or \mathrm{ } with nothing at all. The name, and how long it is written
fn bare_name(s: &str) -> Option<(String, usize)> {
    let inner = s.strip_prefix("\\mathrm")?.trim_start().strip_prefix('{')?;
    let before = s.len() - inner.len();
    let from = inner.trim_start();
    if from.starts_with('}') {
        return Some(("\\mathrm{ }".into(), before + inner.len() - from.len() + 1));
    }
    let sub = from.strip_prefix('_')?;
    let (sub, rest) = match sub.strip_prefix('{') {
        Some(sub) => sub.split_once('}')?,
        None => sub.split_at(sub.chars().next()?.len_utf8()),
    };
    let sub: String = sub.split_whitespace().collect();
    let rest = rest.trim_start().strip_prefix('}')?;
    (!sub.is_empty() && sub.chars().all(|c| c.is_ascii_alphanumeric())).then(|| (format!("\\mathrm{{_{{{sub}}}}}"), s.len() - rest.len()))
}

/// the letter a name starts with, "a" or "\phi", and how long it is written
fn first_letter(s: &str) -> Option<(&str, usize)> {
    if let Some(rest) = s.strip_prefix('\\') {
        let n = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let word = &rest[..n];
        let gap = rest[n..].len() - rest[n..].trim_start().len();
        let index = rest[n + gap..].starts_with('_');
        // \token{12}: a name the tools of the geometry calculator give
        if word == "token" && rest[n..].starts_with('{') {
            let end = rest.find('}')?;
            return Some((&s[..end + 2], end + 2));
        }
        return (GREEK.contains(&word) || word == "theta" || index && ALONE.contains(&word)).then_some((&s[..n + 1], n + 1 + if index { gap } else { 0 }));
    }
    s.chars().next().filter(|c| c.is_ascii_alphabetic()).map(|_| (&s[..1], 1))
}

/// words with a meaning that are no functions
const WORDS: [&str; 15] = ["for", "with", "and", "or", "of", "width", "height", "dt", "index", "infinity", "x", "y", "sum", "log2", "ans"];
/// (function of run.rs, function of extra.rs, its own name)
fn function_of(w: &str) -> Option<(Option<Fun>, Option<usize>, &str)> {
    // most of them are found here, without a look through the lists
    if let Some(f) = Fun::find(w).filter(|_| !matches!(w, "stddev" | "variance")) {
        return Some((Some(f), None, w));
    }
    let w = SAME.iter().find(|s| s.0 == w).map_or(w, |s| s.1);
    let f = Fun::find(w);
    let extra = if f.is_none() { crate::extra::find(w) } else { None };
    (f.is_some() || extra.is_some() || crate::complain::is_known(w) || w == "points").then_some((f, extra, w))
}
/// f as it was called
fn called(w: &str, a: Ast) -> Ast {
    match SAME.iter().find(|s| s.0 == w && s.1 != "ttest") {
        Some(s) => Ast::Called(s.0, a.into()),
        None if w == "abs" => Ast::Called("abs", a.into()),
        None => a,
    }
}
const UNCLEAR: &str = "Sorry, I don't understand this.";

/// does `\sum^{3}` stand here?
fn ends_upper(t: &[Tok]) -> bool {
    let mut deep = 0;
    let from = t.iter().rposition(|x| {
        deep += match x { Tok::Sign("}") => 1, Tok::Sign("{") => -1, _ => 0 };
        deep <= 0
    });
    matches!(from, Some(i) if i > 1 && t[i] == Tok::Sign("{") && t[i - 1] == Tok::Sign("^") && matches!(&t[i - 2], Tok::Word(w) if BIG.contains(&w.as_str())))
}

/// where the one argument ends that starts at c[i] without braces: a sign, a word, a whole \frac12 or \left(...\right)
fn one_argument(c: &[char], i: usize) -> usize {
    let word = |i: usize| c[i + 1..].iter().take_while(|x| x.is_ascii_alphabetic()).count();
    let is = |i: usize, w: &str| c[i] == '\\' && word(i) == w.len() && c[i + 1..].iter().zip(w.chars()).all(|(a, b)| *a == b);
    if i >= c.len() {
        return c.len();
    }
    if is(i, "frac") {
        let mut at = i + 5;
        for _ in 0..2 {
            while c.get(at).is_some_and(|x| x.is_whitespace()) {
                at += 1;
            }
            at = if c.get(at) == Some(&'{') {
                let mut deep = 0;
                c[at..].iter().position(|x| {
                    deep += match x { '{' => 1, '}' => -1, _ => 0 };
                    deep == 0
                }).map_or(c.len(), |n| at + n + 1)
            } else {
                one_argument(c, at)
            };
        }
        return at;
    }
    if is(i, "left") {
        let (mut deep, mut at) = (0, i);
        while at < c.len() {
            if is(at, "left") {
                deep += 1;
            } else if is(at, "right") {
                deep -= 1;
                if deep == 0 {
                    let after = at + 6;
                    return if c.get(after) == Some(&'\\') { after + 1 + word(after).max(1) } else { after + 1 }.min(c.len());
                }
            }
            at += 1;
        }
        return c.len();
    }
    if c[i] == '\\' { (i + 1 + word(i).max(1)).min(c.len()) } else { i + 1 }
}

fn tokens(s: &str, names: &mut Names) -> Result<Vec<Tok>, Error> {
    let c: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    // so many arguments follow that can stand without braces: after ^ and _ one, after \frac two
    let mut single = 0;
    let mut braces: Vec<u32> = vec![];
    // the brackets of \sqrt[3]: how deep they stand; and is it their argument that comes?
    let (mut roots, mut rooted): (Vec<usize>, bool) = (vec![], false);
    let mut deep = 0;
    while i < c.len() {
        let ch = c[i];
        if single > 0 && !ch.is_whitespace() {
            single -= 1;
            let rooted = std::mem::take(&mut rooted);
            if ch != '{' {
                out.push(Tok::Sign("{"));
                if ch == '\\' {
                    let end = one_argument(&c, i);
                    let word: String = c[i..end].iter().collect();
                    if word == "\\sqrt" || rooted && word.starts_with("\\frac") {
                        return wrong(UNCLEAR);
                    }
                    let inner = tokens(&word, names)?;
                    out.extend(inner.into_iter().filter(|t| *t != Tok::End));
                    i = end;
                } else {
                    match ch {
                        '-' | '+' => return wrong(format!("You need something after the '{ch}' symbol.")),
                        '^' | '}' | ')' | ']' => return wrong(UNCLEAR),
                        _ => {}
                    }
                    let inner = tokens(&ch.to_string(), names)?;
                    out.extend(inner.into_iter().filter(|t| *t != Tok::End));
                    i += 1;
                }
                out.push(Tok::Sign("}"));
                continue;
            }
            braces.push(single);
            single = 0;
            out.push(Tok::Sign("{"));
            i += 1;
            continue;
        }
        i += 1;
        match ch {
            ' ' | '\t' | '\n' | '\r' => {}
            '{' => {
                braces.push(0);
                out.push(Tok::Sign("{"));
            }
            '}' => {
                single = braces.pop().unwrap_or(0);
                out.push(Tok::Sign("}"));
            }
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
                let follows = |w: &str| w.chars().zip(&c[i..]).filter(|(a, b)| a == *b).count() == w.len();
                if c[i - 1] == '.' && (follows("\\operatorname{real}") || follows("\\operatorname{imag}")) {
                    return wrong("Sorry, I don't understand this use of '.' after a constant number.");
                }
                let mut text: String = c[from..i].iter().collect();
                // "2 3" is 23
                if let (Some(Tok::Num(before)), true) = (out.last(), from > 0 && c[from - 1].is_whitespace()) {
                    text = before.clone() + &text;
                    out.pop();
                }
                out.push(Tok::Num(text));
            }
            '.' => {
                if matches!(out.last(), Some(Tok::Num(n)) if n.ends_with('.')) {
                    return wrong("Sorry, I don't understand this use of '.' after a constant number.");
                }
                if matches!(out.last(), Some(Tok::Num(_))) && c.get(i) == Some(&'.') && c.get(i + 1).is_some_and(|x| x.is_ascii_digit()) {
                    return wrong("Sorry, I don't understand this use of '.' after a constant number.");
                }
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
                        '%' => out.push(Tok::Sign("%")),
                        '\\' => out.push(Tok::Sign("\\\\")),
                        _ => return wrong(format!("Sorry, I don't understand the '{x}' symbol.")),
                    }
                    continue;
                }
                let from = i;
                while i < c.len() && c[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let w: String = c[from..i].iter().collect();
                let named = w != "left" && w != "right" && (GREEK.contains(&w.as_str()) || ALONE.contains(&w.as_str()));
                if named {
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
                if w == "mathrm" {
                    let rest: String = c[from - 1..].iter().collect();
                    if let Some((n, long)) = bare_name(&rest) {
                        i = from - 1 + rest[..long].chars().count();
                        out.push(Tok::Name(names.id(&n)));
                        continue;
                    }
                }
                match w.as_str() {
                    "token" if c.get(i) == Some(&'{') => {
                        let end = c[i..].iter().position(|x| *x == '}').map_or(c.len(), |k| i + k + 1);
                        out.push(Tok::Name(names.id(&format!("\\token{}", c[i..end].iter().collect::<String>()))));
                        i = end;
                    }
                    "ldots" => out.push(Tok::Sign("...")),
                    "left" | "right" => {
                        // the bracket itself says enough, but for |
                        while i < c.len() && c[i] == ' ' {
                            i += 1;
                        }
                        if c.get(i) == Some(&'\\') {
                            let sign: String = c[i..].iter().skip(1).take_while(|x| x.is_ascii_alphabetic()).collect();
                            if matches!(sign.as_str(), "lfloor" | "rfloor" | "lceil" | "rceil") {
                                return wrong(format!("Sorry, I don't understand the '{sign}' symbol."));
                            }
                        }
                        if i < c.len() && c[i] == '|' {
                            i += 1;
                            out.push(Tok::Sign(if w == "left" { "|(" } else { ")|" }));
                        }
                    }
                    "cdot" => out.push(Tok::Sign("\u{22c5}")),
                    "times" => out.push(Tok::Sign("\u{d7}")),
                    "to" => out.push(Tok::Sign("->")),
                    "sim" => out.push(Tok::Sign("~")),
                    "le" | "leq" => out.push(Tok::Sign("<=")),
                    "ge" | "geq" => out.push(Tok::Sign(">=")),
                    "lt" => out.push(Tok::Sign("<")),
                    "gt" => out.push(Tok::Sign(">")),
                    "lbrace" => out.push(Tok::Sign("\\{")),
                    "rbrace" => out.push(Tok::Sign("\\}")),
                    "prime" => out.push(Tok::Sign("'")),
                    "begin" | "end" => {
                        let Some(to) = c[i..].iter().position(|&x| x == '}').map(|p| p + i) else { return wrong(UNCLEAR) };
                        let what: String = c[(i + 1).min(to)..to].iter().collect();
                        if !what.contains("matrix") {
                            return wrong(UNCLEAR);
                        }
                        i = to + 1;
                        out.push(Tok::Sign(if w == "begin" { "\\begin" } else { "\\end" }));
                    }
                    "operatorname" => {
                        let end = c[i..].iter().position(|&x| x == '}').map(|p| p + i);
                        let Some(end) = end else { return wrong(UNCLEAR) };
                        let word: String = c[(i + 1).min(end)..end].iter().collect();
                        i = end + 1;
                        if word == "log" && c.get(i) == Some(&'_') {
                            i += 1;
                            single = 1;
                            out.push(Tok::Word("log_".into()));
                        } else if WORDS.contains(&word.as_str()) || names.function(&word).is_some() && (word != "p" || out.last() == Some(&Tok::Dot)) {
                            out.push(Tok::Word(word));
                        } else if let Some(x) = word.chars().find(|x| !x.is_ascii_alphabetic()).filter(|x| x.is_ascii_digit()) {
                            let _ = x;
                            return wrong(format!("Sorry, I don't understand the '{word}' symbol."));
                        } else {
                            // no function: a long name
                            let mut n = format!("\\{word}");
                            index(&c, &mut i, &mut n)?;
                            out.push(Tok::Name(names.id(&n)));
                        }
                    }
                    "space" | "quad" => {}
                    "frac" => {
                        single = 2;
                        out.push(Tok::Word(w));
                    }
                    "sqrt" => {
                        if c.get(i) == Some(&'[') {
                            roots.push(deep);
                        } else {
                            single = 1;
                        }
                        out.push(Tok::Word(w));
                    }
                    "log" if i < c.len() && c[i] == '_' => {
                        i += 1;
                        single = 1;
                        out.push(Tok::Word("log_".into()));
                    }
                    "backslash" => return wrong(format!("Sorry, I don't understand the '{w}' symbol.")),
                    "text" => return wrong(UNCLEAR),
                    _ if BIG.contains(&w.as_str()) || function_of(&w).is_some() || ["pi", "tau", "infty", "degree"].contains(&w.as_str()) => out.push(Tok::Word(w)),
                    // any other command is a name of its own
                    _ => {
                        let mut n = format!("\\{w}");
                        index(&c, &mut i, &mut n)?;
                        out.push(Tok::Name(names.id(&n)));
                    }
                }
            }
            '^' => {
                single = 1;
                out.push(Tok::Sign("^"));
            }
            // after \sum, \prod, \int; a name takes its own
            '_' if matches!(out.last(), Some(Tok::Word(w)) if BIG.contains(&w.as_str())) => {
                single = 1;
                out.push(Tok::Sign("_"));
            }
            '_' if ends_upper(&out) => {
                single = 1;
                out.push(Tok::Sign("_"));
            }
            '_' => return match out.last() {
                Some(Tok::Word(w)) if names.function(w).is_some() => wrong(format!("'{w}' cannot have a subscript.")),
                Some(Tok::Name(_)) => wrong(UNCLEAR),
                _ => wrong("Only functions and variables may have subscripts."),
            },
            '(' => out.push(Tok::Sign("(")),
            ')' => out.push(Tok::Sign(")")),
            ',' => out.push(Tok::Sign(",")),
            _ => {
                if ch == '[' {
                    deep += 1;
                } else if ch == ']' {
                    deep = usize::saturating_sub(deep, 1);
                    if roots.last() == Some(&deep) {
                        roots.pop();
                        (single, rooted) = (1, true);
                    }
                }
                let all = ["(", ")", "[", "]", "+", "-", "*", "/", "=", "<", ">", ",", ":", "'", "!", "~", ";", "&"];
                match all.iter().find(|x| x.starts_with(ch)) {
                    Some(&x) => out.push(Tok::Sign(x)),
                    None if ch == '#' => return wrong("Use # to make a matrix. Type #22 for a 2\u{d7}2 matrix."),
                    None => return wrong(format!("Sorry, I don't understand the '{ch}' symbol.")),
                }
            }
        }
    }
    out.push(Tok::End);
    Ok(out)
}
/// every bracket needs its other half
fn check_brackets(t: &[Tok]) -> Result<(), Error> {
    const PAIRS: [(&str, &str); 3] = [("(", ")"), ("[", "]"), ("\\{", "\\}")];
    let mut open: Vec<&str> = vec![];
    let missing = |s: &str| {
        let pair = PAIRS.iter().find(|p| p.0 == s || p.1 == s).unwrap();
        wrong(format!("Expected '{}' to match '{}'.", pair.0.trim_start_matches('\\'), pair.1.trim_start_matches('\\')))
    };
    for t in t {
        let Tok::Sign(s) = t else { continue };
        if PAIRS.iter().any(|p| p.0 == *s) {
            open.push(s);
        } else if let Some(pair) = PAIRS.iter().find(|p| p.1 == *s) {
            match open.pop() {
                Some(o) if o == pair.0 => {}
                Some(o) => return missing(o),
                None => return missing(s),
            }
        }
    }
    open.pop().map_or(Ok(()), missing)
}

/// f(n)=f(n-1)+1 with f(0)=5 until graph.rs has put it together: the body, then a call and its value for each start
pub const STARTS: &str = " starts";

const BIG: [&str; 3] = ["sum", "prod", "int"];

/// the index behind a letter: a_{b}, a_1
fn index(c: &[char], i: &mut usize, n: &mut String) -> Result<(), Error> {
    if c.get(*i) != Some(&'_') {
        return Ok(());
    }
    if *i + 1 >= c.len() {
        return wrong(UNCLEAR);
    }
    if c.get(*i + 1) == Some(&'{') {
        let Some(end) = c[*i..].iter().position(|&x| x == '}').map(|p| p + *i) else { return wrong(UNCLEAR) };
        let sub: String = c[*i + 2..end].iter().filter(|x| !x.is_whitespace()).collect();
        if sub.is_empty() {
            return wrong("Subscripts cannot be empty.");
        }
        if let Some(x) = sub.chars().find(|x| !x.is_ascii_alphanumeric()) {
            let word: String = sub.chars().skip_while(|x| *x != '\\').skip(1).take_while(|x| x.is_ascii_alphabetic()).collect();
            let x = if x == '\\' { shown_name(&format!("\\{word}")) } else { x.to_string() };
            return wrong(format!("Subscripts may only contain letters and digits. '{x}' is not allowed."));
        }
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
    /// is the number that comes the second factor of c2\frac12?
    beside: bool,
    is_known: &'a dyn Fn(Name) -> bool,
    draws: &'a mut u32,
    /// inside an integral, which ends at its dx
    integral: bool,
    /// how many brackets are open
    inside: u32,
    /// where the last `for` or `with` ended
    ended: usize,
    /// a mistake that is told only if everything can be read
    later: Option<String>,
}

type R<T> = Result<T, Error>;

fn both_sides<T>(sign: &str) -> R<T> {
    let sign = match sign { "~" => "∼", "<=" => "≤", ">=" => "≥", "->" => "→", s => s };
    wrong(format!("You need something on both sides of the '{sign}' symbol."))
}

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
        if self.take(s) { Ok(()) } else { self.unclear() }
    }
    /// what stands here has no place
    fn unclear<T>(&self) -> R<T> {
        match self.peek() {
            Tok::Sign("=") => wrong("Sorry, I don't understand the way that '=' is used here."),
            Tok::Sign("~") => wrong("Sorry, I don't understand the way that '~' is used here."),
            Tok::Sign("%") => wrong("'%' must be used with 'of'. Try '25% of 12'."),
            Tok::Sign("'") => wrong("Sorry, I don't understand this use of prime notation."),
            Tok::Dot if self.i == 0 => both_sides("."),
            Tok::Sign(s @ ("..." | ";" | ":")) => wrong(format!("Sorry, I don't understand the way that '{s}' is used here.")),
            Tok::Dot => wrong("Sorry, I don't understand the way that '.' is used here."),
            Tok::Word(w) if w == "and" || w == "or" => wrong(format!("'{w}' can only be used as part of a condition.")),
            _ => wrong(UNCLEAR),
        }
    }
    fn is_named(&self, n: Name, s: &str) -> bool {
        self.names.list[n as usize] == s
    }

    fn whole(&mut self) -> R<Ast> {
        let bracketed = self.at("(");
        let mut x = self.clause()?;
        if self.at("~") {
            self.i += 1;
            if *self.peek() == Tok::End {
                return both_sides("~");
            }
            if let Ast::Compare(_, how) = &x {
                if !how.contains(&Cmp::Eq) {
                    return wrong("Cannot use an inequality here.");
                }
                return wrong("Sorry, I don't understand the way that '~' is used here.");
            }
            if matches!(x, Ast::Set(..)) && !bracketed {
                return wrong("Sorry, I don't understand the way that '~' is used here.");
            }
            let right = self.sum()?;
            if *self.peek() != Tok::End {
                return if matches!(self.peek(), Tok::Word(_)) { wrong("Sorry, I don't understand the way that '~' is used here.") } else { self.unclear() };
            }
            return Ok(Ast::Regress(x.into(), right.into()));
        }
        if self.at(",") {
            let mut xs = vec![x];
            while self.take(",") {
                xs.push(self.clause()?);
            }
            if *self.peek() == Tok::End && xs.iter().any(|x| !matches!(x, Ast::Set(..) | Ast::Name(_) | Ast::Call(..) | Ast::When(..) | Ast::Group(_) | Ast::With(..) | Ast::Slope(..))) && !xs.iter().any(|x| matches!(x, Ast::Set(..))) {
                return wrong("Points are written like this: (1, 2).");
            }
            x = Ast::Bare(xs);
        }
        if *self.peek() != Tok::End { self.unclear() } else { Ok(x) }
    }

    /// a value or an action, with any `for` / `with` behind it
    fn clause(&mut self) -> R<Ast> {
        if self.at_word("for") || self.at_word("with") {
            return self.missing_side();
        }
        let mut x = self.compare()?;
        while self.at_word("for") || self.at_word("with") {
            x = match x {
                Ast::Compare(mut sides, how) => {
                    let last = sides.pop().unwrap();
                    sides.push(self.bound(last)?);
                    Ast::Compare(sides, how)
                }
                x => self.bound(x)?,
            };
        }
        Ok(x)
    }
    fn missing_side<T>(&self) -> R<T> {
        if let Tok::Word(w) = self.peek() { both_sides(w) } else { wrong(UNCLEAR) }
    }
    /// a `with` in it that somebody typed
    fn has_with(&self, a: &Ast) -> bool {
        let place = self.names.find(PLACE);
        let mut found = false;
        a.walk(&mut |a| found = found || matches!(a, Ast::With(_, b) if Some(b[0].0) != place));
        found
    }
    fn at_binding(&self, i: usize) -> bool {
        matches!(self.t[i], Tok::Name(_)) && self.t.get(i + 1) == Some(&Tok::Sign("="))
    }
    /// f(0)= here
    fn at_start(&self, i: usize) -> bool {
        if !matches!(self.t[i], Tok::Name(n) if (self.is_function)(n)) || self.t.get(i + 1) != Some(&Tok::Sign("(")) {
            return false;
        }
        let mut deep = 0;
        for k in i + 1..self.t.len() {
            match self.t[k] {
                Tok::Sign("(" | "[" | "{") => deep += 1,
                Tok::Sign(")" | "]" | "}") => deep -= 1,
                _ => {}
            }
            if deep == 0 {
                return self.t.get(k + 1) == Some(&Tok::Sign("="));
            }
        }
        false
    }
    /// e, pi or tau here, which nothing else can be called
    fn constant(&self, i: usize) -> Option<&'static str> {
        match &self.t[i] {
            Tok::Name(n) if self.names.list[*n as usize] == "e" => Some("e"),
            Tok::Word(w) if w == "pi" => Some("π"),
            Tok::Word(w) if w == "tau" => Some("τ"),
            _ => None,
        }
    }
    fn no_constant(&self) -> R<()> {
        match self.constant(self.i).filter(|_| self.t.get(self.i + 1) == Some(&Tok::Sign("="))) {
            Some(c) => wrong(format!("Substituting for '{c}' is not allowed.")),
            None => Ok(()),
        }
    }
    /// a value with any `for` / `with` behind it
    fn full(&mut self) -> R<Ast> {
        let mut a = self.sum()?;
        while self.at_word("for") || self.at_word("with") {
            a = self.bound(a)?;
        }
        Ok(a)
    }
    fn bound(&mut self, x: Ast) -> R<Ast> {
        let is_for = self.at_word("for");
        if matches!(self.t[self.i + 1], Tok::End | Tok::Sign("]" | ")" | "}")) {
            return self.missing_side();
        }
        let y = self.bindings(x, is_for)?;
        if self.inside > 0 && self.at(",") {
            let w = if is_for { "for" } else { "with" };
            self.later.get_or_insert(format!("Ambiguous use of ',' and '{w}'. Add parentheses around the '{w}' expression."));
        }
        if self.inside > 0 && self.at(";") && !is_for {
            return wrong("'with' must be followed by one or more variable definitions.");
        }
        self.ended = self.i;
        Ok(y)
    }
    fn bindings(&mut self, x: Ast, is_for: bool) -> R<Ast> {
        self.i += 1;
        if !is_for {
            if self.has_with(&x) {
                return wrong("Using one 'with' expression inside another 'with' expression is not allowed.");
            }
            const FORM: &str = "'with' must be followed by one or more variable definitions.";
            let mut binds: Vec<(Name, Ast)> = vec![];
            // f(0)=1 among them: where f starts
            let mut starts: Vec<Ast> = vec![];
            loop {
                self.no_constant()?;
                if self.at_start(self.i) {
                    let Tok::Name(f) = *self.peek() else { return wrong(FORM) };
                    self.i += 2;
                    let mut args = vec![self.sum()?];
                    while self.take(",") {
                        args.push(self.sum()?);
                    }
                    if !self.take(")") || !self.take("=") || !self.operand_follows() {
                        return wrong(FORM);
                    }
                    starts.extend([Ast::Call(f, args), self.sum()?]);
                    if !(self.at(",") && (self.at_binding(self.i + 1) || self.at_start(self.i + 1))) {
                        break;
                    }
                    self.i += 1;
                    continue;
                }
                if !self.at_binding(self.i) {
                    return wrong(FORM);
                }
                let b = self.binding()?;
                if self.names.is_i(b.0) {
                    return wrong("Substituting for 'i' is not allowed.");
                }
                if (self.is_function)(b.0) {
                    return wrong(format!("Substituting for '{}' is not allowed because it is a function.", shown_name(&self.names.list[b.0 as usize])));
                }
                if binds.iter().any(|x| x.0 == b.0) {
                    return wrong(format!("A 'with' expression cannot make multiple substitutions for '{}'.", shown_name(&self.names.list[b.0 as usize])));
                }
                if self.has_with(&b.1) {
                    return wrong("Using one 'with' expression inside another 'with' expression is not allowed.");
                }
                binds.push(b);
                if !(self.at(",") && (self.at_binding(self.i + 1) || self.at_start(self.i + 1))) {
                    break;
                }
                self.i += 1;
            }
            if starts.is_empty() {
                return Ok(Ast::With(x.into(), binds));
            }
            // a start takes only what it reads: X=f(n-1).x would never end there
            let held = |a: Ast| {
                let mut read = vec![];
                crate::graph::names_in_order(&a, &mut vec![], &mut |n| read.push(n));
                let own: Vec<(Name, Ast)> = binds.iter().filter(|b| read.contains(&b.0)).cloned().collect();
                if own.is_empty() { a } else { Ast::With(a.into(), own) }
            };
            // graph.rs puts them into the function (with_starts)
            let starts = starts.into_iter().enumerate().map(|(k, a)| if k % 2 == 0 { a } else { held(a) });
            return Ok(Ast::Foreign(STARTS.into(), std::iter::once(held(x)).chain(starts).collect()));
        }
        const FORM: &str = "Definitions on the right-hand side of 'for' must set a variable equal to a list. Try i=[1...10].";
        const BOUNDS: &str = "Parameter bounds on the right-hand side of 'for' must be of the form '0<a<1'.";
        let mut wide = None;
        let (mut binds, mut spans): (Vec<(Name, Ast)>, Vec<(Name, Ast, Ast)>) = (vec![], vec![]);
        loop {
            self.no_constant()?;
            if self.at_binding(self.i) {
                binds.push(self.binding()?);
                let n = binds.last().unwrap().0;
                if (self.is_function)(n) {
                    return wrong(format!("Substituting for '{}' is not allowed because it is a function.", shown_name(&self.names.list[n as usize])));
                }
                if self.names.is_i(binds.last().unwrap().0) {
                    return wrong("Substituting for 'i' is not allowed.");
                }
            } else {
                match self.compare()? {
                    Ast::Compare(v, how) if how.len() == 2 && matches!((how[0], how[1]), (Cmp::Lt | Cmp::Le, Cmp::Lt | Cmp::Le)) => match (&v[0], &v[1], &v[2]) {
                        (a, Ast::Name(n), b) => spans.push((*n, a.clone(), b.clone())),
                        _ => return wrong(BOUNDS),
                    },
                    Ast::Compare(_, how) if !how.contains(&Cmp::Eq) => return wrong(BOUNDS),
                    _ => return wrong(FORM),
                }
            }
            if self.at(";") && wide.is_some() {
                return wrong("Cannot include more than one ';' on the right-hand side of 'for'.");
            }
            if self.at(";") && !self.at_binding(self.i + 1) {
                return wrong(FORM);
            }
            if self.at(";") && spans.is_empty() && wide.is_none() {
                wide = Some(binds.len());
            }
            let more = self.at(",") && (self.at_binding(self.i + 1) || !spans.is_empty() || self.bounds_follow());
            if !(more || self.at(";")) {
                break;
            }
            self.i += 1;
        }
        if spans.is_empty() {
            // a list that depends on another variable of the same `for`
            for b in binds.iter().rev() {
                let mut on = None;
                crate::graph::names_in_order(&b.1, &mut vec![], &mut |n| if binds.iter().any(|o| o.0 == n) { on = Some(n) });
                if let Some(n) = on {
                    return wrong(format!("A definition on the right-hand side of 'for' can't depend on input variable '{}'.", shown_name(&self.names.list[n as usize])));
                }
            }
            if self.at_word("with") || self.at("...") {
                return wrong(FORM);
            }
            if wide.is_some() && binds.len() > 2 {
                return wrong("Cannot mix ';' and ',' on the right-hand side of 'for'.");
            }
            if let Some(k) = wide.filter(|&k| k < binds.len()) {
                // for i=L;j=K: a matrix with a row for each i. The first variable of a `for` runs fastest
                let columns = binds.split_off(k);
                let wide = columns.iter().map(|b| Ast::Fn(Fun::Length, vec![b.1.clone()], 0)).reduce(|a, b| Ast::Op(Op::Mul, a.into(), b.into())).unwrap();
                let all = columns.into_iter().chain(binds).collect();
                return Ok(Ast::Extra(crate::extra::find(" grid").unwrap(), vec![Ast::List(vec![Ast::For(x.into(), all)]), wide]));
            }
            return Ok(Ast::For(x.into(), binds));
        }
        if !binds.is_empty() {
            return wrong(FORM);
        }
        if spans.len() > 1 {
            return wrong(format!("You can't use 'for' to parameterize a point using {} parameters.", spans.len()));
        }
        Ok(Ast::Along(x.into(), spans.pop().unwrap().into()))
    }
    /// 0<b<1 behind the comma
    fn bounds_follow(&self) -> bool {
        let mut signs = 0;
        for t in &self.t[self.i + 1..] {
            match t {
                Tok::Sign("<" | "<=") => signs += 1,
                Tok::Sign("," | ")" | "]" | "\\}") | Tok::End => break,
                _ => {}
            }
        }
        signs == 2
    }
    fn binding(&mut self) -> R<(Name, Ast)> {
        let Tok::Name(n) = *self.peek() else { return self.unclear() };
        self.i += 2;
        if !self.starts_value() && !self.at("-") && !self.at("+") {
            return both_sides("=");
        }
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
        if self.at("->") {
            return self.set(a);
        }
        self.chain(a)
    }
    fn set(&mut self, a: Ast) -> R<Ast> {
            self.i += 1;
            if matches!(a, Ast::Num(n) if n.v() == std::f64::consts::E) {
                return wrong("Variable 'e' cannot be updated.");
            }
            let Ast::Name(n) = a else { return wrong("The left hand side of '→' should be a variable name like 'a'.") };
            if !self.operand_follows() {
                return both_sides("->");
            }
            let mut v = self.sum()?;
            while self.at_word("with") {
                v = self.bound(v)?;
            }
            if self.at("->") {
                return wrong(if matches!(v, Ast::Name(_)) { "Cannot update a variable to an action." } else { "The left hand side of '→' should be a variable name like 'a'." });
            }
            Ok(Ast::Set(n, v.into()))
    }
    fn chain(&mut self, a: Ast) -> R<Ast> {
        if self.comparison().is_none() {
            return Ok(a);
        }
        let (mut values, mut signs) = (vec![a], vec![]);
        while let Some(c) = self.comparison() {
            let long = matches!(c, Cmp::Le | Cmp::Ge) && !self.at("<=") && !self.at(">=");
            self.i += 1 + long as usize;
            if !self.operand_follows() {
                if c == Cmp::Eq && signs.is_empty() && *self.peek() == Tok::End && !matches!(values[0], Ast::Name(_)) {
                    return Ok(values.pop().unwrap()); // "2=" asks for the value
                }
                if let Tok::Sign("*" | "\u{22c5}" | "\u{d7}" | "/" | "=" | "<" | ">" | "<=" | ">=") = self.peek() {
                    self.i -= 1;
                    return self.no_side();
                }
                return both_sides(match c { Cmp::Eq => "=", Cmp::Lt => "<", Cmp::Gt => ">", Cmp::Le => "<=", Cmp::Ge => ">=" });
            }
            signs.push(c);
            let v = self.sum()?;
            values.push(if self.at("->") { self.set(v)? } else { v });
        }
        Ok(Ast::Compare(values, signs))
    }
    fn times(&self) -> bool {
        self.at("*") || self.at("\u{22c5}") || self.at("\u{d7}")
    }
    /// goes past a sign: does something stand on its other side?
    fn next_operand(&mut self) -> bool {
        self.i += 1;
        let y = self.operand_follows();
        self.i -= !y as usize;
        y
    }
    /// At a sign with nothing behind it; if it is another sign, that one is told about.
    fn no_side<T>(&self) -> R<T> {
        for t in [&self.t[self.i + 1], &self.t[self.i]] {
            if let Tok::Sign(s @ ("+" | "-" | "*" | "\u{22c5}" | "\u{d7}" | "/" | "=" | "<" | ">" | "<=" | ">=" | "~" | "->" | ":" | ",")) = t {
                return both_sides(s);
            }
        }
        self.unclear()
    }
    fn operand_follows(&self) -> bool {
        self.starts_value() || self.at("-") || self.at("+")
    }

    fn sum(&mut self) -> R<Ast> {
        let mut a = self.signed()?;
        loop {
            let op = if self.at("+") { Op::Add } else if self.at("-") { Op::Sub } else { return Ok(a) };
            self.i += 1;
            if !self.operand_follows() {
                self.i -= 1;
                return self.no_side();
            }
            a = Ast::Op(op, a.into(), self.signed()?.into());
        }
    }
    fn signed(&mut self) -> R<Ast> {
        for sign in ["-", "+"] {
            if self.at(sign) {
                self.i += 1;
                if !self.operand_follows() {
                    return wrong(format!("You need something after the '{sign}' symbol."));
                }
                let a = self.signed()?;
                return Ok(if sign == "-" { Ast::Neg(a.into()) } else { a });
            }
        }
        self.product()
    }
    /// dx
    fn at_end_of_integral(&self) -> bool {
        matches!((self.peek(), self.t.get(self.i + 1)), (Tok::Name(d), Some(Tok::Name(_))) if self.is_named(*d, "d"))
    }
    /// f within brackets: a dx there doesn't end the integral around them
    fn within<T>(&mut self, integral: bool, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let before = std::mem::replace(&mut self.integral, integral);
        self.inside += 1;
        let y = f(self);
        self.inside -= 1;
        self.integral = before;
        y
    }
    fn starts_value(&self) -> bool {
        match self.peek() {
            Tok::Name(_) if self.integral && self.at_end_of_integral() => false,
            Tok::Num(_) | Tok::Name(_) => true,
            Tok::Sign(s) => ["(", "[", "\\{", "|(", "{", "\\begin"].contains(s),
            Tok::Word(w) => !["for", "with", "and", "or", "of", "degree"].contains(&w.as_str()),
            _ => false,
        }
    }
    fn product(&mut self) -> R<Ast> {
        let mut a = self.power()?;
        loop {
            if self.times() || self.at("/") {
                let op = if self.at("\u{d7}") { Op::Cross } else if self.times() { Op::Mul } else { Op::Div };
                if !self.next_operand() {
                    return self.no_side();
                }
                let b = self.factor()?;
                a = Ast::Op(op, a.into(), b.into());
            } else if self.starts_value() {
                self.check_beside()?;
                self.beside = matches!((self.peek(), self.t.get(self.i + 1)), (Tok::Num(_), Some(Tok::Word(w))) if w == "frac");
                a = Ast::Op(Op::Beside, a.into(), self.power()?.into());
            } else {
                return Ok(a);
            }
        }
    }
    /// what follows a sign of a product: -3 too
    fn factor(&mut self) -> R<Ast> {
        for sign in ["-", "+"] {
            if self.take(sign) {
                if !self.operand_follows() {
                    return wrong(format!("You need something after the '{sign}' symbol."));
                }
                let a = self.factor()?;
                return Ok(if sign == "-" { Ast::Neg(a.into()) } else { a });
            }
        }
        self.power()
    }
    /// two numbers without a sign between them
    fn check_beside(&self) -> R<()> {
        if let (Some(Tok::Num(a)), Tok::Num(b)) = (self.i.checked_sub(1).map(|i| &self.t[i]), self.peek()) {
            return wrong(format!("Sorry, I don't know what to do with adjacent numbers '{a}' and '{b}'. Try using parentheses or a '*' symbol."));
        }
        Ok(())
    }
    /// what stands in braces; `empty`: what to say if nothing does
    fn braced(&mut self, empty: &str) -> R<Ast> {
        self.need("{")?;
        if self.at("}") {
            return wrong(empty);
        }
        let a = self.within(false, |s| s.full())?;
        self.need("}")?;
        Ok(a)
    }
    fn power(&mut self) -> R<Ast> {
        let mut a = self.atom()?;
        loop {
            if self.at("^") {
                self.i += 1;
                if *self.peek() == Tok::Sign("{") && matches!(&self.t[self.i + 1], Tok::Name(n) if self.names.list[*n as usize] == "T" && !(self.is_known)(*n)) && self.t.get(self.i + 2) == Some(&Tok::Sign("}")) {
                    // the other way round: rows become columns
                    let Tok::Name(n) = self.t[self.i + 1] else { unreachable!() };
                    self.i += 3;
                    a = Ast::Transposed(a.into(), n);
                    continue;
                }
                if self.at("{") && self.t.get(self.i + 1) == Some(&Tok::Sign("'")) {
                    if let Ast::Name(n) = a {
                        if (self.is_function)(n) {
                            return wrong(format!("'{}' is a function. Try using parentheses.", shown_name(&self.names.list[n as usize])));
                        }
                    }
                }
                let bracketed = self.at("{") && self.t.get(self.i + 1) == Some(&Tok::Sign("("));
                let mut b = self.braced("Superscripts cannot be empty.")?;
                if matches!(b, Ast::Name(n) if bracketed && self.is_named(n, "T")) {
                    b = Ast::Op(Op::Mul, b.into(), Ast::Num(num::ONE).into()); // M^{(T)} is no turned matrix
                }
                a = Ast::Op(Op::Pow, a.into(), b.into());
                if self.at("^") {
                    return wrong(UNCLEAR);
                }
            } else if self.take("!") {
                a = Ast::Fact(a.into());
            } else if self.at_word("degree") {
                self.i += 1;
                if self.at("^") {
                    return wrong("The ° symbol cannot have a superscript. Use parentheses.");
                }
                a = Ast::Degree(a.into());
            } else if self.at("%") {
                self.i += 1;
                if !self.at_word("of") {
                    return wrong("'%' must be used with 'of'. Try '25% of 12'.");
                }
                self.i += 1;
                if !self.operand_follows() {
                    return both_sides("% of");
                }
                a = Ast::Op(Op::Of, a.into(), self.factor()?.into());
            } else if self.take("[") {
                a = self.index(a)?;

            } else if self.at("'") {
                return wrong("Sorry, I don't understand this use of prime notation.");
            } else if *self.peek() == Tok::Dot {
                if matches!(self.t[self.i - 1], Tok::Num(_)) {
                    return wrong("Sorry, I don't understand this use of '.' after a constant number.");
                }
                self.i += 1;
                a = self.member(a)?;
            } else {
                return Ok(a);
            }
        }
    }
    fn index(&mut self, a: Ast) -> R<Ast> {
        let mut sides = vec![vec![]];
        self.within(false, |s| {
            loop {
                if s.take("]") {
                    return Ok(());
                }
                if s.take(";") {
                    sides.push(vec![]);
                    continue;
                }
                let last = sides.last_mut().unwrap();
                s.item_in(last)?;
                if s.at("]") || s.at(";") {
                    continue;
                }
                s.need(",")?;
                if s.at("]") {
                    return both_sides(",");
                }
            }
        })?;
        sides.iter_mut().for_each(join_range);
        match sides.len() {
            1 => Ok(Ast::At(a.into(), sides.pop().unwrap())),
            2 => {
                let columns = sides.pop().unwrap();
                Ok(Ast::Cell(a.into(), sides.pop().unwrap(), columns))
            }
            _ => wrong("A matrix index must have only one ';'."),
        }
    }
    fn member(&mut self, a: Ast) -> R<Ast> {
        let w = match self.peek().clone() {
            Tok::Word(w) if w == "sum" => return wrong("Sums must have upper and lower bounds."),
            Tok::Word(w) if w == "log2" => {
                self.i += 1;
                let two = self.take("(") && self.items(")")?.len() > 1;
                return wrong(if two { "Use parentheses around the argument of 'log'." } else { "Function 'log' cannot be called with dot notation." });
            }
            Tok::Word(w) => w,
            Tok::Name(n) => {
                let name = &self.names.list[n as usize];
                match name.as_str() {
                    "x" | "y" | "z" | "r" | "g" | "b" => {}
                    "p" if !(self.is_function)(n) => {}
                    _ if (self.is_function)(n) => return wrong(format!("Function '{}' cannot be called with dot notation.", shown_name(name))),
                    _ => return wrong("Sorry, I don't understand the way that '.' is used here."),
                }
                self.i += 1;
                if name == "p" {
                    let mut args = vec![a];
                    if self.take("(") {
                        args.extend(self.items(")")?);
                    }
                    let (_, k, _) = function_of("p").unwrap();
                    return Ok(Ast::Dot(Ast::Extra(k.unwrap(), args).into()));
                }
                return Ok(Ast::Member(a.into(), name.chars().next().unwrap()));
            }
            _ => return wrong("Sorry, I don't understand the way that '.' is used here."),
        };
        self.i += 1;
        if matches!(w.as_str(), "real" | "imag") && self.at("(") {
            return wrong(format!("'.{w}' cannot be followed by parentheses."));
        }
        let of_things = !self.names.geometry && !(self.names.space && matches!(&w[..], "start" | "end")) && matches!(crate::complain::wanted(&w), Some("a polygon" | "a circle or arc" | "a vector"));
        let Some((f, extra, name)) = self.names.function(&w).filter(|f| !of_things && (self.names.complex || !matches!(f.2, "real" | "imag" | "conj" | "arg")) && !w.ends_with("Test") && w != "points" && !(w == "p" && matches!(self.t[self.i - 1], Tok::Word(_)))) else {
            return wrong(format!("Sorry, I don't understand the way that '{}' is used here.", "."));
        };
        let mut args = vec![a];
        if LOOSE.contains(&w.as_str()) && !self.at("(") && self.starts_value() {
            self.loose(&w)?;
            return wrong(format!("Function '{w}' cannot be called with dot notation."));
        }
        if self.take("(") {
            args.extend(self.items(")")?);
            if args.len() == 1 && crate::complain::is_plain(&w) {
                return wrong(format!("Function '{w}' cannot be called with dot notation."));
            }
        }
        let y = match (f, extra) {
            (Some(f), _) => self.function(f, args),
            (None, Some(k)) => Ast::Extra(k, args),
            _ => Ast::Foreign(name.to_string(), args),
        };
        Ok(Ast::Dot(called(&w, y).into()))
    }
    fn big(&mut self, kind: Big) -> R<Ast> {
        let (what, bounds) = match kind {
            Big::Sum => ("sum", "Sums must have upper and lower bounds."),
            Big::Product => ("product", "Products must have upper and lower bounds."),
            Big::Integral => ("integral", "Integrals must have upper and lower bounds."),
        };
        let body_missing = || wrong(format!("What do you want to take the {what} of?"));
        if self.at("^") {
            // the upper end first: put the other way round
            let end = |from: usize| {
                let mut deep = 0;
                (from..self.t.len()).find(|&i| {
                    deep += match &self.t[i] { Tok::Sign("{") => 1, Tok::Sign("}") => -1, _ => 0 };
                    deep == 0
                })
            };
            let Some(middle) = end(self.i + 1).map(|i| i + 1).filter(|&i| self.t.get(i) == Some(&Tok::Sign("_"))) else { return wrong(bounds) };
            let Some(last) = end(middle + 1) else { return self.unclear() };
            let long = middle - self.i;
            self.t[self.i..=last].rotate_left(long);
        }
        if !self.take("_") {
            return wrong(bounds);
        }
        let mut variable = 0;
        let from = if kind == Big::Integral {
            self.braced(bounds)?
        } else {
            self.need("{")?;
            if self.at("}") {
                return wrong(bounds);
            }
            if let Some(c) = self.constant(self.i) {
                return wrong(format!("You can't use '{c}' as an index because it's already defined."));
            }
            let Tok::Name(n) = *self.peek() else { return wrong(format!("Lower bound of a {what} must set a variable equal to a number. Try n=1.")) };
            self.i += 1;
            if !self.take("=") || self.at("}") {
                return wrong(format!("Lower bound of a {what} must set a variable equal to a number. Try n=1."));
            }
            variable = n;
            let from = self.within(false, |s| s.sum())?;
            self.need("}")?;
            from
        };
        if !self.take("^") {
            return wrong(bounds);
        }
        let to = self.braced(bounds)?;
        if kind != Big::Integral {
            if !self.operand_follows() {
                return body_missing();
            }
            // all factors that follow belong to it, but no sum
            let body = self.signed()?;
            return Ok(Ast::Big(kind, body.into(), (variable, from, to).into()));
        }
        if !self.operand_follows() && !self.at_end_of_integral() {
            return body_missing();
        }
        let body = if self.at_end_of_integral() { Ast::Num(num::ONE) } else { self.within(true, |s| s.signed())? };
        if !self.at_end_of_integral() {
            return wrong("Integrand must end with an integration variable, like dx.");
        }
        self.i += 1;
        let Tok::Name(n) = *self.peek() else { return self.unclear() };
        if let Some(c) = self.constant(self.i) {
            return wrong(format!("You can't use '{c}' as an integration variable because it's already defined."));
        }
        self.i += 1;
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
            loop {
                if s.at(",") {
                    return both_sides(",");
                }
                s.item_in(&mut out)?;
                if end == "]" && matches!(out.last(), Some(Ast::Compare(_, how)) if how.contains(&Cmp::Eq)) {
                    return wrong("Sorry, I don't understand the way that '=' is used here.");
                }
                let for_ends = s.ended == s.i && matches!(out.last(), Some(Ast::For(..)));
                if s.take(end) {
                    if for_ends && out.len() > 1 && end == ")" {
                        return wrong("Points are written like this: (1, 2).");
                    }
                    if end == "]" {
                        join_range(&mut out);
                    }
                    return Ok(out);
                }
                s.need(",")?;
                if s.at(end) {
                    return both_sides(",");
                }
            }
        })
    }
    /// a value or a range
    fn item_in(&mut self, out: &mut Vec<Ast>) -> R<()> {
        let from = if self.at("...") { None } else { Some(self.condition()?) };
        if self.take("...") {
            let to = if self.at("]") || self.at(")") || self.at(",") || self.at(";") { None } else { Some(Box::new(self.sum()?)) };
            out.push(Ast::Range(from.map(Box::new), to));
        } else {
            out.push(from.unwrap());
        }
        Ok(())
    }

    fn atom(&mut self) -> R<Ast> {
        let t = self.peek().clone();
        self.i += 1;
        match t {
            Tok::Num(s) => {
                let n = num::literal(s.trim_end_matches('.'));
                if !s.contains('.') && self.at_word("frac") {
                    return self.mixed(&s, n);
                }
                // "2.x" does not exist, "2." does
                Ok(Ast::Num(n))
            }
            Tok::Name(n) => {
                if self.at("'") {
                    let mut strokes = 0;
                    while self.take("'") {
                        strokes += 1;
                    }
                    if !(self.is_function)(n) && !(self.is_known)(n) && self.at("(") {
                        return wrong(format!("Function '{}' is not defined.", shown_name(&self.names.list[n as usize])));
                    }
                    if !(self.is_function)(n) || !self.take("(") {
                        return wrong("Sorry, I don't understand this use of prime notation.");
                    }
                    let args = self.items(")")?;
                    return Ok(Ast::Slope(n, args, strokes));
                }
                if self.at("(") && (self.is_function)(n) {
                    self.i += 1;
                    return Ok(Ast::Call(n, self.items(")")?));
                }
                if self.at("(") && self.t[self.i + 1] == Tok::Sign(")") {
                    let name = &self.names.list[n as usize];
                    let shown = shown_name(name);
                    return wrong(if name.starts_with('\\') && !is_letter(name) { format!("Function '{shown}' is not defined.") } else { format!("'{shown}' is not a function. Try defining it as '{shown}(x) = x^2' instead.") });
                }
                if self.is_named(n, "e") {
                    return Ok(Ast::Num(num::float(std::f64::consts::E)));
                }
                Ok(Ast::Name(n))
            }
            Tok::Sign("(") => {
                let mut xs = self.items(")")?;
                match xs.len() {
                    0 => wrong("Parentheses cannot be empty."),
                    1 => Ok(xs.pop().unwrap()),
                    _ => Ok(Ast::Group(xs)),
                }
            }
            Tok::Sign("[") => {
                let mut items = self.items("]")?;
                Ok(if matches!(&items[..], [Ast::Along(..)]) || matches!(&items[..], [Ast::Extra(k, _)] if crate::extra::ALL[*k].name == " grid") { items.pop().unwrap() } else { Ast::List(items) })
            }
            Tok::Sign("{") => {
                self.i -= 1;
                let from = self.i;
                let y = self.braced(UNCLEAR);
                if y.is_err() && self.comparison().is_some() {
                    self.i = from + 1;
                    let c = self.within(false, |s| s.compare())?;
                    if !self.take("}") {
                        return self.unclear();
                    }
                    return Ok(c);
                }
                y
            }
            Tok::Sign("|(") => {
                if self.at(")|") {
                    return wrong("Absolute value symbol cannot be empty.");
                }
                let a = self.within(false, |s| s.full())?;
                if self.at(",") {
                    return wrong("Points are written like this: (1, 2).");
                }
                self.need(")|")?;
                Ok(Ast::Fn(Fun::Abs, vec![a], 0))
            }
            Tok::Sign("\\{") => self.when(),
            Tok::Sign("\\begin") => self.within(false, |s| s.matrix()),
            Tok::Word(w) if !["for", "with", "and", "or", "of"].contains(&w.as_str()) => self.word(&w),
            Tok::Word(w) => both_sides(&w),
            Tok::Sign("!") => wrong("You need something before the '!' symbol."),
            Tok::Sign("'") => wrong("You need something before the '′' symbol."),
            Tok::Sign(s @ ("*" | "\u{22c5}" | "\u{d7}" | ":" | "/" | "=" | "<" | ">" | "<=" | ">=" | "~" | "->" | ",")) => both_sides(s),
            Tok::Sign("%") => wrong("'%' must be used with 'of'. Try '25% of 12'."),
            _ => {
                self.i -= 1;
                self.unclear()
            }
        }
    }
    /// 1\frac{1}{2}: one and a half, if whole numbers stand there; otherwise a product
    fn mixed(&mut self, text: &str, n: Num) -> R<Ast> {
        let from = self.i;
        self.i += 1;
        let beside = std::mem::take(&mut self.beside);
        let part = self.frac()?;
        self.beside = false;
        let Ast::Op(_, a, b) = &part else {
            self.i = from; // a derivative: 2 times it
            return Ok(Ast::Num(n));
        };
        let whole = |a: &Ast| matches!(a, Ast::Num(n) if n.d == 1.0) && self.i == from + 7; // {1}{2}, no {(1)}
        if !whole(a) || !whole(b) {
            self.i = from;
            return Ok(Ast::Num(n));
        }
        if self.at_word("frac") || beside {
            let say = |a: &Ast| if let Ast::Num(n) = a { format!("{}", n.v()) } else { String::new() };
            return wrong(format!("Sorry, I don't know what to do with mixed number '{text} {}/{}'. Try using a '*' symbol around it.", say(a), say(b)));
        }
        if let Tok::Num(next) = self.peek() {
            let say = |a: &Ast| if let Ast::Num(n) = a { format!("{}", n.v()) } else { String::new() };
            return wrong(format!("Sorry, I don't know what to do with adjacent numbers '{text} {}/{}' and '{next}'. Try using parentheses or a '*' symbol.", say(a), say(b)));
        }
        Ok(Ast::Op(Op::Add, Ast::Num(n).into(), part.into()))
    }
    fn matrix(&mut self) -> R<Ast> {
        let mut rows: Vec<Vec<Ast>> = vec![vec![]];
        loop {
            let row = rows.last_mut().unwrap();
            if self.at("&") || self.at("\\\\") || self.at("\\end") {
                if !self.at("\\end") || !row.is_empty() {
                    row.push(Ast::Num(num::ZERO)); // left empty
                }
            } else {
                row.push(self.clause()?);
            }
            if self.take("&") {
                if self.at("\\end") || self.at("\\\\") {
                    rows.last_mut().unwrap().push(Ast::Num(num::ZERO));
                }
            }
            if self.take("\\\\") {
                rows.push(vec![]);
            } else if self.take("\\end") {
                break;
            } else if !self.t[self.i - 1].eq(&Tok::Sign("&")) {
                return self.unclear();
            }
        }
        if rows.last().is_some_and(|r| r.is_empty()) {
            rows.pop();
        }
        let wide = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        if wide == 0 {
            return wrong("A matrix literal must have at least one element.");
        }
        rows.iter_mut().for_each(|r| r.resize(wide, Ast::Num(num::ZERO)));
        Ok(Ast::Matrix(rows))
    }
    fn when(&mut self) -> R<Ast> {
        self.within(false, |s| s.cases())
    }
    /// also (a and b)
    fn one_condition(&mut self) -> R<Ast> {
        if self.at("(") {
            let mut deep = 0;
            for t in &self.t[self.i..] {
                match t {
                    Tok::Sign("(") => deep += 1,
                    Tok::Sign(")") => deep -= 1,
                    Tok::Word(w) if deep == 1 && matches!(w.as_str(), "and" | "or") => {
                        self.i += 1;
                        let y = self.condition()?;
                        self.need(")")?;
                        return Ok(y);
                    }
                    _ => {}
                }
                if deep == 0 {
                    break;
                }
            }
        }
        self.clause()
    }
    /// a condition with "and" and "or"
    fn condition(&mut self) -> R<Ast> {
        let mut a = self.one_condition()?;
        let mut before = None;
        while self.at_word("and") || self.at_word("or") {
            let and = self.at_word("and");
            if before.is_some_and(|b| b != and) {
                return wrong("Ambiguous use of 'and' and 'or'. Try adding parentheses.");
            }
            before = Some(and);
            self.i += 1;
            if !self.operand_follows() {
                return both_sides(if and { "and" } else { "or" });
            }
            let b = self.one_condition()?;
            if !is_condition(&a) || !is_condition(&b) {
                return wrong(format!("Both sides of '{}' must be conditions.", if and { "and" } else { "or" }));
            }
            a = Ast::Logic(and, a.into(), b.into());
        }
        Ok(a)
    }
    fn cases(&mut self) -> R<Ast> {
        const NONE: &str = "A piecewise expression must have at least one condition.";
        let mut cases: Vec<(Ast, Option<Ast>)> = vec![];
        if self.take("\\}") {
            return Ok(Ast::Num(num::ONE)); // no condition that could fail
        }
        loop {
            if self.at(":") {
                return both_sides(":");
            }
            let c = self.condition()?;
            if self.ended == self.i && cases.is_empty() && (is_condition(&c) || self.comparison().is_some()) {
                return wrong(NONE);
            }
            if matches!(c, Ast::Logic(..)) && cases.last().is_some_and(|c| c.1.is_none()) {
                return wrong("Commas cannot be combined with 'and' or 'or' in the same condition. Replace the comma with 'or'.");
            }
            if self.take(":") {
                if !is_condition(&c) {
                    return wrong("The left side of a ':' must be a condition, like 'x>1'.");
                }
                if !self.operand_follows() {
                    return both_sides(":");
                }
                cases.push((c, Some(self.clause()?)));
            } else if is_condition(&c) {
                cases.push((c, None));
            } else {
                if self.at(",") {
                    return wrong("Every part of a piecewise expression must have a condition except the last.");
                }
                self.need("\\}")?;
                return if cases.is_empty() { wrong(NONE) } else { Ok(Ast::When(cases, Some(c.into()))) };
            }
            if self.take("\\}") {
                return Ok(Ast::When(cases, None));
            }
            self.need(",")?;
            if self.at("\\}") {
                return both_sides(",");
            }
        }
    }
    /// what follows \frac
    fn frac(&mut self) -> R<Ast> {
        self.need("{")?;
        // d/dx
        if let (Tok::Name(d), Tok::Sign("}"), Tok::Sign("{"), Tok::Name(e), Tok::Name(n), Some(Tok::Sign("}"))) =
            (&self.t[self.i], &self.t[(self.i + 1).min(self.t.len() - 1)], &self.t[(self.i + 2).min(self.t.len() - 1)], &self.t[(self.i + 3).min(self.t.len() - 1)], &self.t[(self.i + 4).min(self.t.len() - 1)], self.t.get(self.i + 5)) {
            if self.is_named(*d, "d") && self.is_named(*e, "d") && !(self.is_known)(*d) {
                let n = *n;
                self.i += 6;
                if !self.operand_follows() {
                    return wrong("What do you want to take the derivative of?");
                }
                let body = self.signed()?;
                return Ok(Ast::Diff(body.into(), n));
            }
        }
        let top = if self.at("}") { None } else { Some(self.within(false, |s| s.full())?) };
        self.need("}")?;
        self.need("{")?;
        let below = if self.at("}") { None } else { Some(self.within(false, |s| s.full())?) };
        self.need("}")?;
        match (top, below) {
            (Some(a), Some(b)) => Ok(Ast::Op(Op::Div, a.into(), b.into())),
            (None, None) => wrong("You need a numerator and denominator for your fraction."),
            (None, _) => wrong("You need a numerator for the top of your fraction."),
            _ => wrong("You need a denominator for the bottom of your fraction."),
        }
    }
    /// \sin 2x is clear; with a function, a list, a point, a root in it Desmos wants brackets. `from`: where this factor starts
    fn check_loose(&self, w: &str, from: usize, a: &Ast) -> R<()> {
        let mut deep = 0;
        let clear = self.t[from..self.i].iter().enumerate().all(|(k, t)| {
            let y = deep > 0 || match t {
                Tok::Word(w) => matches!(w.as_str(), "pi" | "tau" | "infty" | "frac" | "infinity" | "width" | "height" | "degree"),
                Tok::Sign(s) => !["[", "|(", "\\{", "!"].contains(s) && !(*s == "(" && k > 0),
                _ => true,
            };
            match t {
                Tok::Sign("{" | "(") => deep += 1,
                Tok::Sign("}" | ")") => deep -= 1,
                _ => {}
            }
            y
        });
        if !clear || matches!(a, Ast::Group(_) | Ast::List(_)) || self.at("(") && matches!(a, Ast::Name(_)) {
            return wrong(format!("Use parentheses around the argument of '{w}'."));
        }
        Ok(())
    }
    /// what a function without brackets is applied to: all factors that follow
    fn loose(&mut self, w: &str) -> R<Ast> {
        for sign in ["-", "+"] {
            if self.take(sign) {
                if !self.operand_follows() {
                    return wrong(format!("You need something after the '{sign}' symbol."));
                }
                let a = self.loose(w)?;
                return Ok(if sign == "-" { Ast::Neg(a.into()) } else { a });
            }
        }
        let first = self.i;
        let mut a = self.power()?;
        self.check_loose(w, first, &a)?;
        loop {
            if self.times() || self.at("/") {
                let op = if self.at("\u{d7}") { Op::Cross } else if self.times() { Op::Mul } else { Op::Div };
                if !self.next_operand() {
                    return self.no_side();
                }
                let from = self.i;
                let b = self.factor()?;
                self.check_loose(w, from, &b)?;
                a = Ast::Op(op, a.into(), b.into());
            } else if self.starts_value() {
                self.check_beside()?;
                let from = self.i;
                let empty = self.at("(") && self.t[self.i + 1] == Tok::Sign(")");
                let next = if empty { Ast::List(vec![]) } else { self.power()? };
                self.check_loose(w, from, &next)?;
                a = Ast::Op(Op::Beside, a.into(), next.into());
            } else {
                return Ok(a);
            }
        }
    }
    fn word(&mut self, w: &str) -> R<Ast> {
        let k = std::f64::consts::PI;
        match w {
            "pi" => return Ok(Ast::Num(num::float(k))),
            "tau" => return Ok(Ast::Num(num::float(2.0 * k))),
            "infty" | "infinity" => return Ok(Ast::Num(num::float(f64::INFINITY))),
            "dt" | "index" | "width" | "height" if self.at("(") && self.t[self.i + 1] == Tok::Sign(")") => return wrong(format!("Variable '{w}' can't be used as a function.")),
            "dt" | "index" | "width" | "height" => return Ok(Ast::Name(self.names.find(&format!("\\{w}")).unwrap())),
            "frac" => return self.frac(),
            "ans" => return wrong("You can't use 'ans' in this context."),
            "degree" => return wrong("You need something before the '°' symbol."),
            // \operatorname{sqrt}(4)
            "sqrt" if self.at("(") => {}
            "sqrt" if *self.peek() == Tok::End && self.i == 1 => return wrong(UNCLEAR),
            "sqrt" if !self.at("[") && !self.at("{") => return wrong("'sqrt' is a function. Try using parentheses."),
            "sqrt" => {
                let root = if self.take("[") {
                    if self.at("]") {
                        return wrong("Radical index cannot be empty.");
                    }
                    let a = self.sum()?;
                    self.need("]")?;
                    Some(a)
                } else {
                    None
                };
                let a = self.braced("Radical cannot be empty.")?;
                return Ok(match root {
                    None => Ast::Fn(Fun::Sqrt, vec![a], 0),
                    Some(r) => Ast::Op(Op::Pow, a.into(), Ast::Op(Op::Div, Ast::Num(num::ONE).into(), r.into()).into()),
                });
            }
            _ => {}
        }
        if let Some(k) = BIG.iter().position(|b| *b == w) {
            return self.big([Big::Sum, Big::Product, Big::Integral][k]);
        }
        let mut base = None;
        let mut w = w;
        if w == "log_" {
            base = Some(self.braced("Subscripts cannot be empty.")?);
            w = "log";
        }
        if w == "log2" {
            return wrong("Use parentheses around the argument of 'log'.");
        }
        let Some((f, extra, name)) = self.names.function(w) else { return wrong(format!("Function '{w}' is not defined.")) };
        if name == "points" {
            return wrong(if self.at("(") { "Sorry, I don't understand the way that 'points' is used here." } else { "This calculator does not support the 'points' function." });
        }
        if !self.at("(") && !self.at("^") && !self.at("'") && (self.names.complex || !matches!(name, "real" | "imag")) && !LOOSE.contains(&w) {
            return wrong(if matches!(name, "conj" | "arg") && !self.names.complex { format!("The '{w}' function is only available in complex mode.") }
                else if !self.names.geometry && !(self.names.space && crate::complain::makes_solids(name)) && crate::complain::of_geometry(name, &[]).is_some() { format!("This calculator does not support the '{w}' function.") }
                else { format!("'{w}' is a function. Try using parentheses.") });
        }
        let mut strokes = 0;
        while self.take("'") {
            strokes += 1;
        }
        let mut power = None;
        if self.at("^") {
            if strokes > 0 {
                return wrong("Superscripts and primes cannot be combined.");
            }
            if !LOOSE.contains(&w) {
                return wrong(format!("Function '{w}' requires an argument. For example, try typing: {w}(x)."));
            }
            self.i += 1;
            let p = self.braced("Superscripts cannot be empty.")?;
            // sin^{-1} is the other way round, not 1/sin
            let back = [("sin", "arcsin"), ("cos", "arccos"), ("tan", "arctan"), ("csc", "arccsc"), ("sec", "arcsec"), ("cot", "arccot"), ("sinh", "arcsinh"), ("cosh", "arccosh"), ("tanh", "arctanh"),
                ("csch", "arccsch"), ("sech", "arcsech"), ("coth", "arccoth")].iter().find(|b| b.0 == w);
            match (&p, back) {
                (Ast::Num(n), _) if n.v() == 2.0 => power = Some(p),
                (Ast::Neg(a), Some(b)) if matches!(**a, Ast::Num(n) if n.v() == 1.0) => {
                    let args = self.arguments(w)?;
                    let (f, extra, _) = function_of(b.1).unwrap();
                    return Ok(match f { Some(f) => self.function(f, args), None => Ast::Extra(extra.unwrap(), args) });
                }
                (_, Some(_)) => return wrong(format!("Only {w}^2 and {w}^-1 are supported. Otherwise, use parens.")),
                _ => return wrong(format!("Only {w}^2 is supported. Otherwise, use parens.")),
            }
        }
        let mut args = self.arguments(w)?;
        if strokes > 0 {
            let [x] = &args[..] else { return wrong("Prime notation can only be used for functions of a single argument.") };
            // the slope of the function at a place: at a name of its own, then put in
            let n = self.names.find(PLACE).unwrap();
            let mut y = match f { Some(f) => Ast::Fn(f, vec![Ast::Name(n)], 0), None => Ast::Extra(extra.unwrap(), vec![Ast::Name(n)]) };
            for _ in 0..strokes {
                y = Ast::Diff(y.into(), n);
            }
            return Ok(Ast::With(y.into(), vec![(n, x.clone())]));
        }
        let based = base.is_some();
        if let Some(b) = base {
            args.push(b);
        }
        let x = match (f, extra) {
            // a base stands as an index, not as a second value
            (Some(Fun::Log), _) if args.len() > 1 && !based => Ast::Foreign("log".into(), args),
            (Some(f), _) => self.function(f, args),
            (_, Some(k)) => Ast::Extra(k, args),
            _ => Ast::Foreign(name.to_string(), args),
        };
        let x = called(w, x);
        Ok(match power {
            Some(p) => Ast::Op(Op::Pow, x.into(), p.into()),
            None => x,
        })
    }
    fn arguments(&mut self, w: &str) -> R<Vec<Ast>> {
        if self.take("(") {
            return self.items(")");
        }
        if LOOSE.contains(&w) && self.operand_follows() {
            return Ok(vec![self.loose(w)?]);
        }
        Ok(vec![]) // too few: whoever compiles it says so
    }
}

/// a name nobody can type, for the place where a slope is taken
pub const PLACE: &str = "place ";

fn is_condition(a: &Ast) -> bool {
    matches!(a, Ast::Compare(..) | Ast::Logic(..)) || matches!(a, Ast::Foreign(n, _) if n == "contains") || matches!(a, Ast::Dot(d) if is_condition(d))
}

/// `is_known`: names the graph defines
pub fn parse(text: &str, names: &mut Names, is_function: &dyn Fn(Name) -> bool, is_known: &dyn Fn(Name) -> bool, draws: &mut u32) -> R<Ast> {
    names.id(PLACE);
    let t = tokens(text, names)?;
    if t.len() == 1 {
        return wrong("You haven't written anything yet.");
    }
    // one that Desmos wrote itself (\left without \right) is no typing mistake
    let brackets = check_brackets(&t).or_else(|e| if text.matches("\\left").count() > text.matches("\\right").count() { wrong(UNCLEAR) } else { Err(e) });
    let mut p = Parser { t, i: 0, names, is_function, beside: false, is_known, draws, integral: false, inside: 0, ended: 0, later: None };
    let y = p.whole();
    let y = match p.later { Some(e) if y.is_ok() => wrong(e), _ => y };
    match (y, brackets) {
        (Err(e), Err(bracket)) if e.text == UNCLEAR => Err(bracket),
        (Ok(_), Err(bracket)) => Err(bracket),
        (y, _) => y,
    }
}

/// "f(0)=1", the start of a function that calls itself -> (f, [0], 1). None for what `split_define` takes.
pub fn split_start(latex: &str) -> Option<(String, Vec<&str>, &str)> {
    let latex = latex.trim_start();
    let (c, long) = first_letter(latex)?;
    let mut at = long;
    let mut name = c.to_string();
    if let Some(sub) = latex[at..].strip_prefix("_{") {
        let end = sub.find('}')?;
        name = format!("{name}_{{{}}}", &sub[..end]);
        at += end + 3;
    } else if let Some(sub) = latex[at..].strip_prefix('_') {
        let d = sub.chars().next()?;
        name = format!("{name}_{{{d}}}");
        at += 1 + d.len_utf8();
    }
    if ["x", "y", "r", "e"].contains(&name.as_str()) {
        return None;
    }
    let rest = &latex[at..];
    let open = ["\\left(", "("].into_iter().find(|p| rest.starts_with(p))?;
    let inner = &rest[open.len()..];
    let (mut deep, mut from, mut args) = (0, 0, vec![]);
    for (i, c) in inner.char_indices() {
        match c {
            '(' | '[' | '{' => deep += 1,
            ')' if deep == 0 => {
                args.push(inner[from..i].trim().trim_end_matches("\\right").trim());
                let body = inner[i + 1..].trim_start().strip_prefix('=')?;
                return (!body.trim().is_empty() && args.iter().all(|a| !a.is_empty())).then_some((name, args, body));
            }
            ')' | ']' | '}' => deep -= 1,
            ',' if deep == 0 => {
                args.push(inner[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    None
}

/// "f(a,b)=body" -> (f, Some([a, b]), body); "a=body" -> (a, None, body); None when it is no definition (y=2x is a line to draw)
pub fn split_define(latex: &str) -> Option<(String, Option<Vec<String>>, &str)> {
    split_any(latex).filter(|h| !["x", "y", "e"].contains(&h.0.as_str()))
}
#[test]
fn names_without_a_letter() {
    for (l, name) in [("\\mathrm{_{a}}=3", "\\mathrm{_{a}}"), ("\\mathrm{_a}=3", "\\mathrm{_{a}}"), ("\\mathrm{ }=4", "\\mathrm{ }"), ("\\mathrm{}=4", "\\mathrm{ }")] {
        assert_eq!(split_define(l).map(|d| (d.0, d.2.len())), Some((name.to_string(), 1)), "{l}");
    }
    // the letters of other words are letters
    assert!(["\\mathrm{a}=3", "\\mathrm{ab}=3", "\\mathrm{a}_{b}=3"].iter().all(|l| split_define(l).is_none()));
}
#[test]
fn blanks_around_a_definition() {
    for l in ["f\\left(x\\right)\\ =\\ x+1", "\\ \\ f\\ \\left(\\ x\\ \\right)=x+1"] {
        let (name, params, _) = split_define(l).unwrap();
        assert_eq!((&*name, params), ("f", Some(vec!["x".to_string()])), "{l}");
    }
    assert!(split_define("a\\quad=3").is_none());
}
/// "y(t)=t^2" -> (y, [t], t^2): only a way to draw a curve. y(3) stays 3y everywhere, and the graph has no name more.
pub fn split_curve(latex: &str) -> Option<(String, Vec<String>, &str)> {
    let (name, params, body) = split_any(latex)?;
    let params = params.filter(|p| !p.is_empty() && !p.contains(&name) && !body.trim().is_empty())?;
    ["x", "y", "e"].contains(&name.as_str()).then_some((name, params, body))
}
fn split_any(latex: &str) -> Option<(String, Option<Vec<String>>, &str)> {
    let skip = |s: &str| {
        let mut r = s.trim_start();
        while let Some(x) = r.strip_prefix("\\ ") {
            r = x.trim_start();
        }
        s.len() - r.len()
    };
    let one_name = |s: &str| -> Option<(String, usize)> {
        if let Some(n) = bare_name(s) {
            return Some(n);
        }
        let (c, long) = first_letter(s)?;
        let rest = &s[long..];
        if rest.starts_with("_{") {
            let end = rest.find('}')?;
            let sub: String = rest[2..end].split_whitespace().collect();
            return (!sub.is_empty() && sub.chars().all(|c| c.is_ascii_alphanumeric())).then(|| (format!("{c}_{{{sub}}}"), long + end + 1));
        }
        if rest.starts_with('_') {
            let d = rest[1..].chars().next()?;
            return Some((format!("{c}_{{{d}}}"), long + 1 + d.len_utf8()));
        }
        Some((c.to_string(), long))
    };
    let mut at = skip(latex);
    let (name, n) = one_name(&latex[at..])?;
    at += n + skip(&latex[at + n..]);
    let mut rest = &latex[at..];
    let mut params = None;
    let open = ["\\left(", "("].into_iter().find(|p| rest.starts_with(p));
    if let Some(open) = open {
        let close = if open == "(" { ")" } else { "\\right)" };
        let end = rest.find(close)?;
        let mut list = vec![];
        for p in rest[open.len()..end].split(',').filter(|p| !rest[open.len()..end].trim().is_empty() || !p.trim().is_empty()) {
            let p = &p[skip(p)..];
            let (n, used) = one_name(p)?;
            if skip(&p[used..]) != p.len() - used {
                return None;
            }
            list.push(n);
        }
        params = Some(list);
        rest = &rest[end + close.len()..];
        rest = &rest[skip(rest)..];
    }
    let body = rest.strip_prefix('=')?;
    Some((name, params, body))
}

/// [1,3,...,9] is [1,3...9]: commas beside the dots mean nothing
fn join_range(l: &mut Vec<Ast>) {
    let mut ranges = (0..l.len()).filter(|&i| matches!(l[i], Ast::Range(..)));
    let (Some(mut i), None) = (ranges.next(), ranges.next()) else { return };
    let can = |a: &Ast| !matches!(a, Ast::For(..));
    if matches!(l[i], Ast::Range(None, _)) && i > 0 && can(&l[i - 1]) {
        let before = l.remove(i - 1);
        i -= 1;
        if let Ast::Range(from, _) = &mut l[i] { *from = Some(before.into()) }
    }
    if matches!(l[i], Ast::Range(_, None)) && i + 1 < l.len() && can(&l[i + 1]) {
        let after = l.remove(i + 1);
        if let Ast::Range(_, to) = &mut l[i] { *to = Some(after.into()) }
    }
}
