//! A formula as a tree, as the field for typing knows it: read from LaTeX and written as LaTeX the way Desmos does both.

pub type Row = Vec<Node>;

#[derive(Clone, PartialEq, Debug)]
pub struct Node {
    pub kind: Kind,
    /// the rows inside, in the order of their names in `Kind`
    pub parts: Vec<Row>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Right,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    /// a letter, digit or sign; `\theta` and the like as the letters of SIGNS
    Char(char),
    /// index below, power above: at least one of them
    Scripts { sub: bool, sup: bool },
    /// above, below
    Frac,
    Binom,
    Root,
    /// which root, of what
    NthRoot,
    /// ∑ ∏ ∐ ∫: from, to
    Big(char),
    /// "% of"
    PercentOf,
    /// `ghost`: this one is only there because the other is
    Brackets { left: char, right: char, ghost: Option<Side> },
    /// cells row after row
    Matrix { columns: usize },
    /// `\overline` and the like, with their name
    Style(&'static str),
    /// a name of several letters, for `--names joined`
    Word,
    /// an object that a tool of Desmos Geometry made, by its number
    Token(u32),
}

/// how a sign is shown and how much room it takes
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    /// a slanted letter
    Letter,
    /// an upright letter of the same font
    Upright,
    Plain,
    /// room on both sides
    Between,
    /// + - ±: room on both sides behind a value
    Maybe,
}
use Look::*;

/// LaTeX, the sign here, what is shown, how. The first of a sign is how it is written.
const SIGNS: &[(&str, char, char, Look)] = &[
    ("alpha", 'α', 'α', Letter), ("beta", 'β', 'β', Letter), ("gamma", 'γ', 'γ', Letter), ("delta", 'δ', 'δ', Letter), ("epsilon", 'ϵ', 'ϵ', Letter), ("varepsilon", 'ε', 'ε', Letter), ("zeta", 'ζ', 'ζ', Letter),
    ("eta", 'η', 'η', Letter), ("theta", 'θ', 'θ', Letter), ("vartheta", 'ϑ', 'ϑ', Letter), ("iota", 'ι', 'ι', Letter), ("kappa", 'κ', 'κ', Letter), ("varkappa", 'ϰ', 'ϰ', Letter), ("lambda", 'λ', 'λ', Upright),
    ("mu", 'μ', 'μ', Letter), ("nu", 'ν', 'ν', Letter), ("xi", 'ξ', 'ξ', Letter), ("pi", 'π', 'π', Upright), ("varpi", 'ϖ', 'ϖ', Letter), ("rho", 'ρ', 'ρ', Letter), ("varrho", 'ϱ', 'ϱ', Letter), ("sigma", 'σ', 'σ', Letter),
    ("varsigma", 'ς', 'ς', Letter), ("tau", 'τ', 'τ', Letter), ("upsilon", 'υ', 'υ', Letter), ("phi", 'ϕ', 'ϕ', Letter), ("varphi", 'φ', 'φ', Letter), ("chi", 'χ', 'χ', Letter), ("psi", 'ψ', 'ψ', Letter), ("omega", 'ω', 'ω', Letter),
    ("digamma", 'ϝ', 'ϝ', Letter), ("Gamma", 'Γ', 'Γ', Plain), ("Delta", 'Δ', 'Δ', Plain), ("Theta", 'Θ', 'Θ', Plain), ("Lambda", 'Λ', 'Λ', Plain), ("Xi", 'Ξ', 'Ξ', Plain), ("Pi", 'Π', 'Π', Plain), ("Sigma", 'Σ', 'Σ', Plain),
    ("Upsilon", 'ϒ', 'ϒ', Letter), ("Phi", 'Φ', 'Φ', Plain), ("Psi", 'Ψ', 'Ψ', Plain), ("Omega", 'Ω', 'Ω', Plain), ("infty", '∞', '∞', Plain), ("infinity", '∞', '∞', Plain), ("degree", '°', '°', Plain), ("degrees", '°', '°', Plain),
    ("to", '→', '→', Between), ("cdot", '⋅', '·', Between), ("times", '×', '×', Between), ("cross", '×', '×', Between), ("div", '÷', '÷', Between), ("pm", '±', '±', Maybe), ("mp", '∓', '∓', Maybe),
    ("le", '≤', '≤', Between), ("leq", '≤', '≤', Between), ("ge", '≥', '≥', Between), ("geq", '≥', '≥', Between), ("ne", '≠', '≠', Between), ("neq", '≠', '≠', Between), ("sim", '~', '~', Between), ("approx", '≈', '≈', Between),
    ("cong", '≅', '≅', Between), ("angle", '∠', '∠', Plain), ("parallel", '∥', '∥', Plain), ("perp", '⟂', '⟂', Plain), ("triangle", '△', '△', Plain), ("square", '□', '□', Plain), ("mid", '∣', '∣', Plain), ("forall", '∀', '∀', Plain),
    ("backslash", '\\', '\\', Plain),
];
/// written with a backslash and themselves
const ESCAPED: &str = " %$&";
/// the names LaTeX has a command for; the others are written `\operatorname{...}`
const COMMANDS: &[&str] = &["exp", "ln", "log", "tan", "tanh", "cos", "cosh", "cot", "coth", "csc", "max", "min", "sin", "sinh", "sec", "gcd", "arcsin", "arccos", "arctan", "arg", "det"];
/// read as letters only
const LETTERS: &[&str] = &["lim", "deg", "dim", "hom", "ker", "sup", "inf"];
const STYLES: &[&str] = &["mathrm", "mathbf", "mathit", "overline", "underline", "hat", "vec", "dot", "tilde", "overarc", "overleftarrow", "overrightarrow", "overleftrightarrow"];

/// letters in a row that spell one of these are a function's name
pub const NAMES: &str = "exp erf estimate ln log lower length lcm total tone tan tanh ttest tscore tdist transpose trace count cov covp corr cos cosh cot coth contains conj conf columns ceil csc csch chisqdist chisqtest chisqgof cdf \
mean median mad max mcm mcd mod min midpoint quantile quartile nCr nPr normaldist null stats stdev stdevp stderr stddev stddevp stdDev stdDevP spearman sign signum sin sinh sgn sec sech sort shuffle score var varp variance gcd gcf geodist \
floor for round rows random rank rgb repeat real rref abs arcsin arcsinh arcsec arcsech arcsch arccos arccosh arccot arccoth arccsc arccsch arctan arctanh arcosh arcoth arsinh arsech artanh arg and polygon poissondist pdf pleft pright \
distance discretedist dotplot dof det join unique uniformdist upper TScore binomialdist boxplot inv inverseCdf inversecdf imag histogram hsv height okhsv oklab oklch or width with ztest zproptest";
/// stand between two things
const INFIX: &[&str] = &["for", "with", "and", "or"];
/// a sign behind them belongs to what follows
const PREFIX: &[&str] = &["ln", "log", "sin", "sinh", "arcsin", "arcsinh", "arsinh", "cos", "cosh", "arccos", "arccosh", "arcosh", "tan", "tanh", "arctan", "arctanh", "artanh", "cot", "coth", "arccot", "arccoth", "arcoth", "sec", "sech", "arcsec", "arcsech", "arsech", "csc", "csch",
    "arccsc", "arccsch", "arcsch"];

fn names() -> &'static std::collections::HashSet<&'static str> {
    static ALL: std::sync::OnceLock<std::collections::HashSet<&'static str>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| NAMES.split_whitespace().collect())
}
/// the longest name
const LONGEST: usize = 12;
pub const DEEPEST: usize = 100;

impl Node {
    pub fn char(c: char) -> Node {
        Node { kind: Kind::Char(c), parts: vec![] }
    }
    pub fn new(kind: Kind, parts: Vec<Row>) -> Node {
        Node { kind, parts }
    }
    pub fn sign(&self) -> Option<char> {
        if let Kind::Char(c) = self.kind { Some(c) } else { None }
    }
    /// a letter that may be part of a name: a to z only
    fn plain_letter(&self) -> Option<char> {
        self.sign().filter(|c| c.is_ascii_alphabetic())
    }
    /// rows within rows
    pub fn depth(&self) -> usize {
        self.parts.iter().flatten().map(|n| n.depth()).max().unwrap_or(0) + usize::from(!self.parts.is_empty())
    }
}
pub fn look(c: char) -> Look {
    match c {
        'a'..='z' | 'A'..='Z' => Letter,
        '=' | '<' | '>' | '~' => Between,
        '+' | '-' => Maybe,
        '%' | '&' => Upright,
        _ if c.is_ascii() => Plain,
        _ => SIGNS.iter().find(|s| s.1 == c).map_or(Plain, |s| s.3),
    }
}
/// a letter that can have an index: a digit typed behind it goes there
pub fn takes_index(c: char) -> bool {
    c.is_ascii_alphabetic() || !c.is_ascii() && SIGNS.iter().any(|s| s.1 == c && (matches!(s.3, Letter | Upright) || s.2.is_alphabetic()))
}
pub fn shown(c: char) -> char {
    match c {
        '⋅' => '·',
        '-' => '−',
        '\'' => '′',
        c => c,
    }
}

/// a function's name in a row: from here to there
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Name {
    pub from: usize,
    pub to: usize,
    pub infix: bool,
    pub prefix: bool,
}
/// The names in a row: from left to right, always the longest that fits. `more`: names besides Desmos's own.
pub fn names_in(row: &[Node], more: &[String]) -> Vec<Name> {
    let (mut out, mut k) = (vec![], 0);
    let mut word = String::new();
    let longest = more.iter().map(|m| m.len()).max().unwrap_or(0).max(LONGEST);
    while k < row.len() {
        word.clear();
        let mut best = 0;
        for n in row[k..].iter().take(longest) {
            let Some(c) = n.plain_letter() else { break };
            word.push(c);
            if word.len() > 1 && (names().contains(word.as_str()) || more.contains(&word)) {
                best = word.len();
            }
        }
        if best > 0 {
            word.truncate(best);
            out.push(Name { from: k, to: k + best, infix: INFIX.contains(&word.as_str()), prefix: PREFIX.contains(&word.as_str()) });
            k += best;
        } else {
            k += 1;
        }
    }
    out
}

/// An index holds letters, not names (`x_{max}`), but for that of `log`. `names`: those of the row it is in, `k`: its place there.
pub fn letters_only(row: &[Node], names: &[Name], k: usize) -> bool {
    !names.iter().any(|n| n.to == k && row[n.from..k].iter().filter_map(|n| n.sign()).eq("log".chars()))
}

// ---------------------------------------------------------------- writing

pub fn latex(row: &[Node], more: &[String]) -> String {
    let mut out = String::new();
    write(row, more, false, &mut out);
    out
}
/// a command that ends in a letter needs a blank before a letter
fn put(out: &mut String, text: &str) {
    if text.starts_with(|c: char| c.is_ascii_alphabetic()) {
        let tail = out.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        if tail.len() < out.len() && tail.ends_with('\\') {
            out.push(' ');
        }
    }
    out.push_str(text);
}
fn write(row: &[Node], more: &[String], letters: bool, out: &mut String) {
    let names = if letters { vec![] } else { names_in(row, more) };
    let mut next = 0;
    let mut k = 0;
    while k < row.len() {
        if names.get(next).is_some_and(|n| n.from == k) {
            let n = names[next];
            next += 1;
            let word: String = row[n.from..n.to].iter().filter_map(|n| n.sign()).collect();
            if COMMANDS.contains(&word.as_str()) {
                out.push('\\');
                out.push_str(&word);
            } else {
                out.push_str("\\operatorname{");
                out.push_str(&word);
                out.push('}');
            }
            k = n.to;
            continue;
        }
        // (what stands above and below the sign of a sum is not its power)
        if k > 0 && matches!(row[k].kind, Kind::Scripts { .. }) && matches!(row[k - 1].kind, Kind::Big(_)) {
            out.push_str("{}");
        }
        node(&row[k], more, letters_only(row, &names, k), out);
        k += 1;
    }
}
fn node(n: &Node, more: &[String], letters: bool, out: &mut String) {
    // an empty place is written as a blank
    let part = |k: usize, open: &str, close: &str, blank: &str, out: &mut String| {
        out.push_str(open);
        if n.parts[k].is_empty() { out.push_str(blank) } else { write(&n.parts[k], more, letters && k == 0 && matches!(n.kind, Kind::Scripts { sub: true, .. }), out) }
        out.push_str(close);
    };
    match &n.kind {
        Kind::Char(c) => {
            if !c.is_ascii() || matches!(c, '~' | '\\') {
                if let Some(s) = SIGNS.iter().find(|s| s.1 == *c) {
                    out.push('\\');
                    out.push_str(s.0);
                    return;
                }
            }
            if ESCAPED.contains(*c) {
                out.push('\\');
                out.push(*c);
                return;
            }
            put(out, c.encode_utf8(&mut [0; 4]));
        }
        Kind::Scripts { sub, sup } => {
            if *sub {
                part(0, "_{", "}", " ", out);
            }
            if *sup {
                part(n.parts.len() - 1, "^{", "}", " ", out);
            }
        }
        Kind::Frac => { part(0, "\\frac{", "}", " ", out); part(1, "{", "}", " ", out); }
        Kind::Binom => { part(0, "\\binom{", "}", " ", out); part(1, "{", "}", " ", out); }
        Kind::Root => part(0, "\\sqrt{", "}", " ", out),
        Kind::NthRoot => { part(0, "\\sqrt[", "]", "", out); part(1, "{", "}", "", out); }
        Kind::Big(c) => {
            out.push_str(match c { '∑' => "\\sum", '∏' => "\\prod", '∐' => "\\coprod", _ => "\\int" });
            part(0, "_{", "}", " ", out);
            part(1, "^{", "}", " ", out);
        }
        Kind::PercentOf => out.push_str("\\%\\operatorname{of}"),
        Kind::Brackets { left, right, .. } => {
            out.push_str("\\left");
            bracket(*left, out);
            write(&n.parts[0], more, false, out);
            out.push_str("\\right");
            bracket(*right, out);
        }
        Kind::Matrix { columns } => {
            out.push_str("\\begin{bmatrix}");
            for (k, cell) in n.parts.iter().enumerate() {
                if k > 0 {
                    out.push_str(if k % columns == 0 { "\\\\" } else { "&" });
                }
                write(cell, more, false, out);
            }
            if n.parts.len() == 1 && n.parts[0].is_empty() {
                out.push_str("{}");
            }
            out.push_str("\\end{bmatrix}");
        }
        Kind::Word => write(&n.parts[0], more, true, out),
        Kind::Token(t) => out.push_str(&format!("\\token{{{t}}}")),
        Kind::Style(s) => { out.push('\\'); out.push_str(s); part(0, "{", "}", " ", out); }
    }
}
fn bracket(c: char, out: &mut String) {
    match c {
        '{' | '}' => { out.push('\\'); out.push(c); }
        '⟨' => out.push_str("\\langle "),
        '⟩' => out.push_str("\\rangle "),
        c => out.push(c),
    }
}

// ---------------------------------------------------------------- reading

/// None: Desmos doesn't take it, and shows nothing
pub fn read(latex: &str) -> Option<Row> {
    let mut r = Reader { c: latex.chars().collect(), i: 0 };
    let row = r.row(0, &[])?;
    (r.i == r.c.len()).then_some(row)
}
struct Reader {
    c: Vec<char>,
    i: usize,
}
impl Reader {
    fn blanks(&mut self) {
        while self.c.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }
    fn at(&self, text: &str) -> bool {
        text.chars().enumerate().all(|(k, c)| self.c.get(self.i + k) == Some(&c))
    }
    fn eat(&mut self, text: &str) -> bool {
        let is = self.at(text);
        if is {
            self.i += text.chars().count();
        }
        is
    }
    /// up to one of `ends`, a closing brace or the end
    fn row(&mut self, deep: usize, ends: &[&str]) -> Option<Row> {
        let mut out = vec![];
        if deep > DEEPEST {
            return None;
        }
        loop {
            self.blanks();
            if self.i >= self.c.len() || self.c[self.i] == '}' || ends.iter().any(|e| self.at(e)) {
                return Some(out);
            }
            self.one(deep, &mut out)?;
        }
    }
    /// `{...}` or the next thing alone
    fn group(&mut self, deep: usize) -> Option<Row> {
        self.blanks();
        if self.eat("{") {
            let row = self.row(deep + 1, &[])?;
            return self.eat("}").then_some(row);
        }
        if self.i >= self.c.len() || self.c[self.i] == '}' {
            return None;
        }
        let mut out = vec![];
        self.one(deep + 1, &mut out)?;
        Some(out)
    }
    fn one(&mut self, deep: usize, out: &mut Row) -> Option<()> {
        if deep > DEEPEST {
            return None;
        }
        let c = self.c[self.i];
        match c {
            '{' => out.extend(self.group(deep)?),
            '_' | '^' => {
                self.i += 1;
                let inner = self.group(deep)?;
                script(out, c == '_', inner);
            }
            '\\' => self.command(deep, out)?,
            _ => {
                self.i += 1;
                out.extend(typed_sign(c));
            }
        }
        Some(())
    }
    fn command(&mut self, deep: usize, out: &mut Row) -> Option<()> {
        self.i += 1;
        let c = *self.c.get(self.i)?;
        if !c.is_ascii_alphabetic() {
            self.i += 1;
            match c {
                ',' => out.push(Node::char(',')),
                c if ESCAPED.contains(c) => {
                    out.push(Node::char(c));
                    if c == '%' && self.eat("\\operatorname{of}") {
                        *out.last_mut().unwrap() = Node::new(Kind::PercentOf, vec![]);
                    }
                }
                _ => return None,
            }
            return Some(());
        }
        let from = self.i;
        while self.c.get(self.i).is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        let word: String = self.c[from..self.i].iter().collect();
        if let Some(s) = SIGNS.iter().find(|s| s.0 == word) {
            out.push(Node::char(s.1));
            return Some(());
        }
        if COMMANDS.contains(&word.as_str()) || LETTERS.contains(&word.as_str()) {
            out.extend(word.chars().map(Node::char));
            return Some(());
        }
        match word.as_str() {
            "lt" => out.push(Node::char('<')),
            "gt" => out.push(Node::char('>')),
            "prime" => out.push(Node::char('\'')),
            "space" => out.push(Node::char(' ')),
            "sum" | "prod" | "coprod" | "int" | "integral" => {
                let mut parts = vec![vec![], vec![]];
                loop {
                    self.blanks();
                    let k = if self.eat("_") { 0 } else if self.eat("^") { 1 } else { break };
                    parts[k] = self.group(deep)?;
                }
                out.push(Node::new(Kind::Big(match word.as_str() { "sum" => '∑', "prod" => '∏', "coprod" => '∐', _ => '∫' }), parts));
            }
            "frac" | "dfrac" | "cfrac" | "binom" => {
                let parts = vec![self.group(deep)?, self.group(deep)?];
                out.push(Node::new(if word == "binom" { Kind::Binom } else { Kind::Frac }, parts));
            }
            "sqrt" | "nthroot" => {
                self.blanks();
                // (with a blank before the `]` Desmos takes it for a bracket alone)
                let from = self.i;
                let which = if self.eat("[") { self.row(deep + 1, &["]"]).filter(|_| self.at("]") && !self.c[self.i - 1].is_whitespace()) } else { None };
                if which.is_none() {
                    self.i = from;
                }
                if let Some(which) = which {
                    self.i += 1;
                    let parts = vec![which, self.group(deep)?];
                    out.push(Node::new(Kind::NthRoot, parts));
                } else {
                    let parts = vec![self.group(deep)?];
                    out.push(Node::new(Kind::Root, parts));
                }
            }
            "operatorname" => out.extend(self.group(deep)?),
            "token" => {
                self.blanks();
                if !self.eat("{") {
                    return None;
                }
                let from = self.i;
                while self.c.get(self.i).is_some_and(|c| c.is_ascii_digit()) {
                    self.i += 1;
                }
                let n = self.c[from..self.i].iter().collect::<String>().parse().ok()?;
                if !self.eat("}") {
                    return None;
                }
                out.push(Node::new(Kind::Token(n), vec![]));
            }
            // (not in Desmos: words of the list itself, upright and with blanks)
            "text" => {
                self.eat("{");
                let from = self.i;
                while *self.c.get(self.i)? != '}' {
                    self.i += 1;
                }
                let row = self.c[from..self.i].iter().map(|c| Node::char(*c)).collect();
                self.i += 1;
                out.push(Node::new(Kind::Style("text"), vec![row]));
            }
            "bar" => { let parts = vec![self.group(deep)?]; out.push(Node::new(Kind::Style("overline"), parts)); }
            "left" => {
                let left = self.bracket("([{|⟨")?;
                let row = self.row(deep + 1, &["\\right"])?;
                // `\right` and not the beginning of a longer word
                if !self.eat("\\right") {
                    return None;
                }
                let right = self.bracket(")]}|⟩")?;
                out.push(Node::new(Kind::Brackets { left, right, ghost: None }, vec![row]));
            }
            "begin" => {
                if !self.eat("{bmatrix}") {
                    return None;
                }
                let mut rows: Vec<Vec<Row>> = vec![vec![]];
                loop {
                    let cell = self.row(deep + 1, &["&", "\\\\", "\\end"])?;
                    rows.last_mut().unwrap().push(cell);
                    if self.eat("\\\\") {
                        rows.push(vec![]);
                    } else if !self.eat("&") {
                        break;
                    }
                }
                if !self.eat("\\end{bmatrix}") {
                    return None;
                }
                let columns = rows.iter().map(|r| r.len()).max().unwrap_or(1);
                let parts = rows.into_iter().flat_map(|mut r| { r.resize(columns, vec![]); r }).collect();
                out.push(Node::new(Kind::Matrix { columns }, parts));
            }
            w => {
                let style = STYLES.iter().find(|s| **s == w)?;
                let parts = vec![self.group(deep)?];
                out.push(Node::new(Kind::Style(style), parts));
            }
        }
        Some(())
    }
    fn bracket(&mut self, which: &str) -> Option<char> {
        self.blanks();
        let c = if self.eat("\\{") || self.eat("\\lbrace") { '{' } else if self.eat("\\}") || self.eat("\\rbrace") { '}' } else if self.eat("\\langle") { '⟨' } else if self.eat("\\rangle") { '⟩' } else {
            self.i += 1;
            *self.c.get(self.i - 1)?
        };
        which.contains(c).then_some(c)
    }
}
/// an index or a power behind what is there: it joins one that is there already
pub fn script(out: &mut Row, below: bool, inner: Row) {
    if let Some(Node { kind: Kind::Scripts { sub, sup }, parts }) = out.last_mut() {
        match (below, *sub, *sup) {
            (true, true, _) => parts[0].extend(inner),
            (false, _, true) => parts.last_mut().unwrap().extend(inner),
            (true, false, _) => { *sub = true; parts.insert(0, inner); }
            (false, _, false) => { *sup = true; parts.push(inner); }
        }
        return;
    }
    out.push(Node::new(Kind::Scripts { sub: below, sup: !below }, vec![inner]));
}
/// a sign as it is typed or stands in a text
pub fn typed_sign(c: char) -> Row {
    let one = |c: char| vec![Node::char(c)];
    let power = |c: char| vec![Node::new(Kind::Scripts { sub: false, sup: true }, vec![one(c)])];
    let part = |a: char, b: char| vec![Node::new(Kind::Frac, vec![one(a), one(b)])];
    match c {
        '−' | '–' | '—' => one('-'),
        '²' => power('2'),
        '³' => power('3'),
        '¹' => power('1'),
        '½' => part('1', '2'),
        '¼' => part('1', '4'),
        '¾' => part('3', '4'),
        '′' | '’' => one('\''),
        c => one(c),
    }
}

/// A row that Desmos wouldn't take, so that something can be shown: sign by sign, commands by their name
pub fn read_somehow(latex: &str) -> Row {
    let c: Vec<char> = latex.chars().filter(|c| !matches!(c, '{' | '}' | '\\')).collect();
    c.into_iter().filter(|c| !c.is_whitespace()).map(Node::char).collect()
}

/// The same as one line of plain letters, without blanks: for the search
pub fn plain(row: &[Node], out: &mut String) {
    let inner = |k: usize, n: &Node, out: &mut String| plain(&n.parts[k], out);
    for n in row {
        match &n.kind {
            Kind::Char(c) => match c {
                ' ' => {}
                '⋅' => out.push('*'),
                '→' => out.push_str("->"),
                '≤' => out.push_str("<="),
                '≥' => out.push_str(">="),
                c => out.push(*c),
            },
            Kind::Scripts { sub, sup } => {
                if *sub {
                    inner(0, n, out);
                }
                if *sup {
                    out.push('^');
                    inner(n.parts.len() - 1, n, out);
                }
            }
            Kind::Frac | Kind::Binom => { out.push('('); inner(0, n, out); out.push_str(")/("); inner(1, n, out); out.push(')'); }
            Kind::Root => { out.push_str("sqrt("); inner(0, n, out); out.push(')'); }
            Kind::NthRoot => { out.push_str("sqrt"); inner(0, n, out); out.push('('); inner(1, n, out); out.push(')'); }
            Kind::Big(c) => {
                out.push_str(match c { '∑' => "sum", '∏' => "prod", '∐' => "coprod", _ => "int" });
                inner(0, n, out);
                out.push('^');
                inner(1, n, out);
            }
            Kind::PercentOf => out.push_str("%of"),
            Kind::Brackets { left, right, .. } => { out.push(*left); inner(0, n, out); out.push(*right); }
            Kind::Matrix { columns } => {
                out.push('[');
                for k in 0..n.parts.len() {
                    if k > 0 {
                        out.push(if k % columns == 0 { ';' } else { ',' });
                    }
                    inner(k, n, out);
                }
                out.push(']');
            }
            Kind::Style("text") => out.extend(n.parts[0].iter().filter_map(|n| n.sign())),
            Kind::Style(_) | Kind::Word => inner(0, n, out),
            Kind::Token(t) => out.push_str(&format!("token {t}")),
        }
    }
}
