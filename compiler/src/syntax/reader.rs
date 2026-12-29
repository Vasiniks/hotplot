//! One line of a source: the formula, option or action in it.
use super::file::flat_group;
use super::lines::looks_defined;
use super::token::{Token, What, colored, marked};
use super::words::*;
use super::write::flat;
use super::{Mistake, Result};
use crate::declaration::{Decl, Field};
use crate::json;
use crate::room::{self, TOO_DEEP};
use crate::tree::{self, Binds, Held, Node, Sign, Str, Tree, builtin, name, num, word};
use Node::*;
use std::cell::RefCell;
use std::rc::Rc;

/// how many steps a formula may go down while it is read; a pair of brackets costs LEVEL of them
const STEPS: usize = if cfg!(target_family = "wasm") { 13 * 330 } else { 19_985 };
const LEVEL: usize = 13;
/// ... and what stands behind ^
const EXPONENT: usize = if cfg!(target_family = "wasm") { 2 } else { 1 };

/// the lines with `for k in list`, the other way to write `for k = list`
pub type OldLoops = Rc<RefCell<Vec<usize>>>;

pub struct Reader {
    file: Str,
    pub t: Vec<Token>,
    pub i: usize,
    /// a condition is being read: a = b compares, too
    asked: bool,
    loops: OldLoops,
    depth: usize,
}

/// y = ..., x = ..., y(t) = ...: Desmos draws it; r = ... with theta in it, too
pub fn is_curve(tokens: &[Token]) -> bool {
    let [first, second, ..] = tokens else { return false };
    if second.is("(") && first.is_any(&["x", "y"]) && looks_defined(tokens) {
        return true;
    }
    second.is("=") && (first.is_any(&["x", "y"]) || first.is("r") && tokens.iter().any(|t| t.is("theta")))
}

/// sell.spot as one word
pub fn dotted(path: &Tree) -> Str {
    flat(path).into()
}

impl Reader {
    pub fn new(mut tokens: Vec<Token>, file: &Str, line: usize, loops: &OldLoops) -> Self {
        let line = tokens.last().map_or(line, |t| t.line);
        tokens.push(Token::new(What::End, "", line));
        Reader { file: file.clone(), t: tokens, i: 0, asked: false, loops: loops.clone(), depth: 0 }
    }

    pub fn fail<T>(&self, message: impl Into<String>) -> Result<T> {
        Err(Mistake { message: message.into(), file: self.file.clone(), line: self.t[self.i].line })
    }

    /// f, so many steps further down
    fn down<T>(&mut self, steps: usize, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.depth += steps;
        if self.depth > STEPS {
            return Err(Mistake::anywhere(TOO_DEEP));
        }
        let out = f(self)?;
        self.depth -= steps;
        Ok(out)
    }

    fn one_more(&self, parts: &mut usize) -> Result<()> {
        if room::has_room_for(parts) { Ok(()) } else { Err(Mistake::anywhere(TOO_DEEP)) }
    }

    fn token(&self, ahead: usize) -> &Token {
        &self.t[(self.i + ahead).min(self.t.len() - 1)]
    }

    pub fn what(&self) -> What {
        self.what_at(0)
    }

    pub fn what_at(&self, ahead: usize) -> What {
        self.token(ahead).what
    }

    /// is the next token this sign or word?
    pub fn sees(&self, text: &str) -> bool {
        self.sees_at(0, text)
    }

    pub fn sees_at(&self, ahead: usize, text: &str) -> bool {
        self.peek_at(ahead) == Some(text)
    }

    pub fn sees_any(&self, texts: &[&str]) -> bool {
        self.peek_at(0).is_some_and(|t| texts.contains(&t))
    }

    /// the text of a sign or word
    pub fn peek_at(&self, ahead: usize) -> Option<&str> {
        let t = self.token(ahead);
        matches!(t.what, What::Sign | What::Name).then_some(&*t.text)
    }

    pub fn here(&self) -> &str {
        let text = &*self.t[self.i].text;
        if text.is_empty() { "the end of the line" } else { text }
    }

    pub fn take(&mut self, text: &str) -> bool {
        let there = self.sees(text);
        self.i += usize::from(there);
        there
    }

    pub fn need(&mut self, text: &str) -> Result<()> {
        if self.take(text) { Ok(()) } else { self.fail(format!("expected '{text}', found '{}'", self.here())) }
    }

    pub fn end(&self) -> Result<()> {
        if self.what() == What::End {
            return Ok(());
        }
        let v = &self.t[self.i].text;
        if &**v == "elif" {
            return self.fail("write `else if` instead of elif");
        }
        if matches!(&**v, "+" | "-" | "*" | "/") && self.sees_at(1, "=") {
            let w = &self.t[self.i.checked_sub(1).unwrap_or(self.t.len() - 1)].text;
            return self.fail(format!("write `{w} -> {w} {v} ...` instead of {v}="));
        }
        self.fail(format!("did not expect '{}' here", self.here()))
    }

    pub fn ident(&mut self, what: &str) -> Result<Str> {
        let v = self.t[self.i].text.clone();
        if self.what() != What::Name {
            return self.fail(format!("expected {what}, found '{}'", self.here()));
        }
        if &*v == "if" {
            return self.fail("an `if` inside a formula needs brackets: (if ... then ... else ...)");
        }
        if is_sum(&v) && what == "a value" {
            let list = if &*v == "sum" { "; to add up a list, write total(list)" } else { "" };
            return self.fail(format!("{v} runs over a loop: {v}(k = 1, 10, k^2){list}"));
        }
        if is_reserved(&v) {
            return self.fail(format!("'{v}' is a word of the language, not {what}"));
        }
        self.i += 1;
        Ok(v)
    }

    /// a name for a loop, a sum or a parameter: theta may be one
    pub fn own(&mut self, what: &str) -> Result<Str> {
        if self.take("theta") { Ok("theta".into()) } else { self.ident(what) }
    }

    pub fn string(&mut self) -> Result<String> {
        if self.what() != What::Text {
            return self.fail("expected a text in quotes");
        }
        let text = self.t[self.i].text.clone();
        self.i += 1;
        Ok(super::token::said(&text))
    }

    pub fn properties_next(&self) -> bool {
        self.sees("(") && self.what_at(1) == What::Name && self.sees_at(2, ":")
    }

    // ---- values
    /// a value with any `for` / `with` behind it
    pub fn value(&mut self) -> Result<Tree> {
        let x = self.choice()?;
        self.bound(x)
    }

    /// x with the `for` / `with` that stand behind it
    fn bound(&mut self, mut x: Tree) -> Result<Tree> {
        while self.sees_any(&["for", "with"]) {
            let (is_for, binds) = self.bindings()?;
            x = bind(is_for, x, binds);
        }
        Ok(x)
    }

    /// for a = [1, 2], b = [3, 4]   with a = 1, b = 2: (is it a `for`, [(name, value)])
    pub fn bindings(&mut self) -> Result<(bool, Binds)> {
        let is_for = self.sees("for");
        self.i += 1;
        let sign = if is_for && self.sees_at(1, "in") { "in" } else { "=" };
        let mut binds = vec![self.binding(is_for)?];
        while self.sees(",") && self.what_at(1) == What::Name && self.sees_at(2, sign) {
            self.i += 1;
            binds.push(self.binding(is_for)?);
        }
        if is_for && self.sees("if") {
            return self.fail("a loop has no `if`: pick from the list, list[list > 2]");
        }
        Ok((is_for, binds))
    }

    pub fn binding(&mut self, is_for: bool) -> Result<(Str, Tree)> {
        let n = self.own("a name")?;
        if is_for && self.take("in") {
            // for k in [1, 2]: read, but Tidy up writes `=`
            self.loops.borrow_mut().push(self.t[self.i - 1].line);
        } else {
            self.need("=")?;
        }
        Ok((n, self.choice()?))
    }

    /// a or b and not c > d
    pub fn logic(&mut self) -> Result<Tree> {
        let mut any = vec![self.all_of()?];
        while self.take("or") {
            any.push(self.all_of()?);
        }
        Ok(if any.len() == 1 { any.remove(0) } else { Tree::new(Or(any)) })
    }

    fn all_of(&mut self) -> Result<Tree> {
        let mut all = vec![self.negated()?];
        while self.take("and") {
            all.push(self.negated()?);
        }
        Ok(if all.len() == 1 { all.remove(0) } else { Tree::new(And(all)) })
    }

    fn negated(&mut self) -> Result<Tree> {
        if self.take("not") { Ok(Tree::new(Not(self.down(1, Self::negated)?))) } else { self.compare(false) }
    }

    /// after `if`: a = b compares, too, and names may follow it: if a = b with a = 1 for b in [1, 2] then ...
    pub fn condition(&mut self) -> Result<Tree> {
        let before = std::mem::replace(&mut self.asked, true);
        let c = self.logic()?;
        self.asked = before;
        Ok(c)
    }

    fn choice(&mut self) -> Result<Tree> {
        if !self.take("if") {
            return self.logic();
        }
        let (mut cases, mut other, mut names) = (vec![], None, vec![]);
        loop {
            let c = self.condition()?;
            while self.sees_any(&["for", "with"]) {
                names.push(self.bindings()?);
            }
            self.need("then")?;
            cases.push((c, self.logic()?));
            if !self.take("else") {
                break;
            }
            if !self.take("if") {
                other = Some(self.logic()?);
                break;
            }
        }
        let choice = Tree::new(When(cases, other));
        Ok(names.into_iter().fold(choice, |x, (is_for, binds)| bind(is_for, x, binds))) // they count for the whole choice
    }

    fn sign_here(&self, equation: bool) -> Option<Sign> {
        match self.peek_at(0)? {
            "==" => Some(Sign::Equal),
            "<" => Some(Sign::Less),
            ">" => Some(Sign::More),
            "<=" => Some(Sign::AtMost),
            ">=" => Some(Sign::AtLeast),
            "=" if equation || self.asked => Some(Sign::Equal),
            _ => None,
        }
    }

    fn compare(&mut self, equation: bool) -> Result<Tree> {
        let a = self.sum()?;
        let mut rest = vec![];
        while let Some(sign) = self.sign_here(equation) {
            self.i += 1;
            rest.push((sign, self.sum()?));
        }
        if !rest.is_empty() {
            return Ok(Tree::new(Compare(a, rest)));
        }
        if self.take("!=") {
            return Ok(Tree::new(Differs(a, self.sum()?)));
        }
        if self.take("in") {
            return Ok(Tree::new(In(a, self.sum()?))); // 3 in owned
        }
        if self.sees("not") && self.sees_at(1, "in") {
            self.i += 2;
            let b = self.sum()?;
            return Ok(Tree::new(Not(Tree::new(In(a, b)))));
        }
        if self.sees("=") {
            let step = if let Name(n) = &*a { format!(". If {n} = ... is meant as a step, it stands on a line above the if, not inside it") } else { String::new() };
            return self.fail(format!("use == to compare{step}"));
        }
        Ok(a)
    }

    fn signed(&mut self) -> Result<Tree> {
        if self.take("-") { Ok(Tree::new(Neg(self.product()?))) } else { self.product() }
    }

    pub fn sum(&mut self) -> Result<Tree> {
        let (mut a, mut parts) = (self.signed()?, 0);
        while self.sees_any(&["+", "-"]) {
            self.one_more(&mut parts)?;
            let sign = if self.sees("+") { '+' } else { '-' };
            self.i += 1;
            a = tree::op(sign, a, self.signed()?);
        }
        Ok(a)
    }

    fn product(&mut self) -> Result<Tree> {
        let first = self.power()?;
        let (mut a, mut parts) = (self.beside(first)?, 0);
        while self.sees_any(&["*", "/"]) {
            self.one_more(&mut parts)?;
            let sign = if self.sees("*") { '*' } else { '/' };
            self.i += 1;
            let b = self.signed_power()?;
            if sign == '/' && self.touches() {
                return self.fail("1 / 2x can be read in two ways: write 1 / (2 * x) or 1 / 2 * x");
            }
            a = self.beside(tree::op(sign, a, b))?;
        }
        Ok(a)
    }

    /// 2(a + b), 2x, a b, (a + b)(c + d): a product without its sign
    fn touches(&self) -> bool {
        let before = &self.t[self.i - 1];
        let ended = before.what == What::Num || before.is_sign(")") || before.is_sign("]");
        if self.what() == What::Name {
            // also: Scale f(x)
            return (ended || before.is_name()) && !is_syntax(&self.t[self.i].text) && !self.sees("elif");
        }
        ended && self.sees("(") && !self.properties_next()
    }

    fn beside(&mut self, mut a: Tree) -> Result<Tree> {
        let mut parts = 0;
        while self.touches() {
            self.one_more(&mut parts)?;
            let power = |x: &Tree| matches!(**x, Op('^', ..));
            if self.t[self.i - 1].what == What::Num
                && self.i > 1
                && self.t[self.i - 2].is_any(&["^", "-"])
                && (power(&a) || matches!(&*a, Op(_, _, b, _) if power(b)))
            {
                return self.fail("a^2b can be read in two ways: write a^2 * b or a^(2 * b)");
            }
            a = tree::op('*', a, self.power()?);
        }
        Ok(a)
    }

    fn signed_power(&mut self) -> Result<Tree> {
        if self.take("-") { Ok(Tree::new(Neg(self.power()?))) } else { self.power() }
    }

    /// 2^3^2 is 2^(3^2), as people write it and as Desmos stacks it
    fn power(&mut self) -> Result<Tree> {
        let a = self.part()?;
        if self.take("^") { Ok(tree::op('^', a, self.down(EXPONENT, Self::signed_power)?)) } else { Ok(a) }
    }

    /// a value with its [ ] and .x: they hold tighter than ^
    fn part(&mut self) -> Result<Tree> {
        let mut a = self.atom()?;
        loop {
            if self.take("[") {
                a = Tree::new(At(a, self.places()?));
            } else if self.take(".") {
                let v = self.t[self.i].text.clone();
                if let (What::Text, Name(table)) = (self.what(), &*a) {
                    a = Tree::new(Row(table.clone(), self.string()?.into())); // jokers."Mime"
                    continue;
                }
                if self.what() != What::Name {
                    return self.fail("expected x, y, length, total ... after the point");
                }
                self.i += 1;
                if self.sees("(") && (is_builtin(&v) || yields(&v)) && !self.properties_next() {
                    self.i += 1; // bell.cdf(0, 1). A part may have a function of that name, too (parts.rs, Dots)
                    a = Tree::new(Dot(a, v, self.items(")")?));
                    continue;
                }
                if self.sees("(") && matches!(*a, Name(_) | Member(..)) && !self.properties_next() {
                    self.i += 1; // sell.size(2): a function of a part
                    a = Tree::new(Call(format!("{}.{v}", flat(&a)).into(), self.items(")")?, Held(false)));
                    continue;
                }
                a = Tree::new(Member(a, v));
            } else {
                return Ok(a);
            }
        }
    }

    pub fn items(&mut self, end: &str) -> Result<Vec<Tree>> {
        self.down(LEVEL, |r| {
            let mut out = vec![];
            if r.take(end) {
                return Ok(out);
            }
            loop {
                out.push(r.item(&[end])?);
                if r.take(end) {
                    return Ok(out);
                }
                r.need(",")?;
            }
        })
    }

    fn item(&mut self, ends: &[&str]) -> Result<Tree> {
        let x = self.value()?;
        if !self.take("...") {
            return Ok(x);
        }
        let last = if self.sees_any(ends) { None } else { Some(self.sum()?) };
        Ok(Tree::new(Range(x, last)))
    }

    /// behind a [: the places in a list, or the rows ; columns of a matrix (none: all of them)
    fn places(&mut self) -> Result<Vec<Tree>> {
        self.down(LEVEL, |r| {
            let (mut found, mut rows) = (vec![], None);
            while !r.take("]") {
                if r.take(";") {
                    if rows.is_some() {
                        return r.fail("a matrix has rows and columns, nothing more: A[row; column]");
                    }
                    rows = Some(std::mem::take(&mut found));
                    continue;
                }
                if !found.is_empty() {
                    r.need(",")?;
                }
                found.push(r.item(&[";", "]"])?);
            }
            Ok(if let Some(rows) = rows { vec![Tree::new(Cell(rows, found))] } else { found })
        })
    }

    /// behind a [: a list 1, 2], a matrix 1, 2; 3, 4] or one that is worked out: i * j for i = [1...3]; j = [1...4]]
    fn square(&mut self) -> Result<Tree> {
        self.down(LEVEL, |r| {
            let (mut rows, mut row, mut is_list) = (vec![], vec![], true); // is_list: no ; yet
            if r.take("]") {
                return Ok(Tree::new(List(row)));
            }
            loop {
                let at = r.i;
                row.push(r.item(&[";", "]"])?);
                if r.sees(";")
                    && rows.is_empty()
                    && let [x] = &row[..]
                    && let For(body, binds) = &**x
                {
                    r.i += 1;
                    let mut binds = binds.clone();
                    binds.push(r.binding(true)?);
                    if binds.len() != 2 || !r.take("]") {
                        return r.fail("a matrix has two loops, one for its rows and one for its columns: [i * j for i = [1...3]; j = [1...4]]");
                    }
                    return Ok(Tree::new(Grid(bind(true, body.clone(), binds))));
                }
                is_list &= !r.sees(";");
                if !is_list && row.iter().any(|y| matches!(**y, Range(..) | For(..) | With(..))) {
                    r.i = at;
                    return r.fail("in a matrix every cell stands by itself: no ... and no loop");
                }
                if r.take(";") {
                    rows.push(std::mem::take(&mut row));
                    if r.take("]") {
                        break; // [1, 2;] has one row
                    }
                } else if r.take("]") {
                    if is_list {
                        return Ok(Tree::new(List(row)));
                    }
                    rows.push(row);
                    break;
                } else {
                    r.need(",")?;
                }
            }
            Ok(Tree::new(Matrix(rows)))
        })
    }

    pub fn atom(&mut self) -> Result<Tree> {
        let v = self.t[self.i].text.clone();
        if self.what() == What::Num {
            self.i += 1;
            return Ok(Tree::new(Num(v)));
        }
        if self.take("(") {
            let mut xs = self.items(")")?;
            return Ok(if xs.len() == 1 { held(xs.remove(0)) } else { Tree::new(Group(xs)) });
        }
        if self.take("[") {
            return self.square();
        }
        if self.what() == What::Name {
            return self.named(v);
        }
        if self.what() == What::Text {
            if let Some(color) = colored(&self.string()?) {
                return Ok(color);
            }
            self.i -= 1;
            return self.fail("a text can only stand in a label, a title, a picture or a color, not in a formula (Desmos has no texts as values). To choose between two texts, write two things, each with its own label and `show: condition`");
        }
        if self.here() == "'" {
            return self.fail("a text stands in double quotes: \"like this\"");
        }
        let before = if self.i > 0 { &*self.t[self.i - 1].text } else { "" };
        match (before, self.here()) {
            ("*", "*") => self.fail("write ^ for a power"),
            ("/", "/") => self.fail("a comment starts with #"),
            _ => self.fail(format!("expected a value, found '{}'", self.here())),
        }
    }

    /// a value that starts with a word
    fn named(&mut self, v: Str) -> Result<Tree> {
        if &*v == "latex" {
            self.i += 1; // a formula in Desmos's own writing
            return Ok(marked(&self.string()?));
        }
        if let Some(word) = value_word(&v) {
            self.i += 1;
            return Ok(tree::word(word));
        }
        if is_builtin(&v) {
            self.i += 1;
            self.need("(")?;
            let mut xs = self.items(")")?;
            if &*v != "abs" {
                return Ok(Tree::new(Builtin(v, xs, Held(false))));
            }
            return if xs.len() == 1 { Ok(Tree::new(Abs(xs.remove(0)))) } else { self.fail("abs takes one value") };
        }
        if is_sum(&v) && self.sees_at(1, "(") && self.what_at(2) == What::Name && self.sees_at(3, "=") {
            self.i += 2; // sum(k = 1, 10, k^2)
            return self.down(LEVEL, |r| {
                let (n, low) = r.first()?;
                r.need(",")?;
                let high = r.value()?;
                r.need(",")?;
                let body = r.value()?;
                r.need(")")?;
                Ok(summed(&v, &n, &low, &high, &body))
            });
        }
        let n = self.ident("a value")?;
        if self.take("'") {
            self.need("(")?; // the slope of a function: curve'(t)
            return Ok(Tree::new(Slope(n, self.items(")")?)));
        }
        if self.sees("(") && !self.properties_next() {
            self.i += 1;
            let xs = self.items(")")?;
            return Ok(Tree::new(if gives_way(&n) { Builtin(n, xs, Held(false)) } else { Call(n, xs, Held(false)) })); // build.rs gives it back to a definition of that name
        }
        Ok(name(n))
    }

    /// k = 1, where a sum starts
    pub fn first(&mut self) -> Result<(Str, Tree)> {
        let n = self.own("a name")?;
        self.need("=")?;
        Ok((n, self.sum()?))
    }

    /// something that is drawn: an equation, or any value
    pub fn drawn(&mut self) -> Result<Tree> {
        let x = if self.sees("if") { self.choice()? } else { self.compare(true)? };
        self.bound(x)
    }

    // ---- properties
    /// word: value
    pub fn property(&mut self, d: &mut Decl, seen: &mut Vec<Str>) -> Result<()> {
        let Token { what, text: option, line } = self.t[self.i].clone();
        if what != What::Name || !self.sees_at(1, ":") {
            return self.fail("expected a property, like `color: red`");
        }
        if seen.contains(&option) {
            return self.fail(format!("{option} is written twice"));
        }
        seen.push(option.clone());
        d.lines.push((option.clone(), line));
        self.i += 2;
        match &*option {
            "slider" => {
                let low = self.sum()?;
                self.need("to")?;
                let ends = [low, self.sum()?];
                let before = d.slider.len().min(2);
                d.slider.splice(..before, ends);
            }
            "step" => {
                if d.slider.is_empty() {
                    d.slider = vec![Tree::new(Neg(word("infinity"))), word("infinity")]; // no ends
                }
                d.slider.push(self.sum()?);
            }
            "click" => {
                if self.what() != What::End {
                    d.fields.insert(option, Field::Tree(self.actions()?)); // else: a block under it
                }
            }
            _ => {
                let value = if self.what() == What::Text {
                    Field::Text(self.string()?.into())
                } else if let Some(json) = self.literal()? {
                    Field::Json(json)
                } else {
                    Field::Tree(self.value()?)
                };
                let value = match value {
                    Field::Tree(from) if RANGES.contains(&&*option) && self.take("to") => Field::Tree(Tree::new(List(vec![from, self.sum()?]))),
                    value => value,
                };
                d.fields.insert(option, value);
            }
        }
        Ok(())
    }

    /// `match x` where a value may start: x
    pub fn matched(&mut self) -> Result<Option<Tree>> {
        if self.take("match") { self.sum().map(Some) } else { Ok(None) }
    }

    /// yes, no, json "...": what isn't a formula
    pub fn literal(&mut self) -> Result<Option<serde_json::Value>> {
        if self.take("json") {
            let text = self.string()?;
            return json::parse(&text).map(Some).or_else(|e| self.fail(format!("not json: {e}")));
        }
        for (word, yes) in [("yes", true), ("no", false)] {
            if self.take(word) {
                return Ok(Some(yes.into()));
            }
        }
        Ok(None)
    }

    // ---- actions in one line: a -> 1, go, if c then b -> 2, c -> 3 else d
    pub fn actions(&mut self) -> Result<Tree> {
        let mut out = vec![self.one_action()?];
        while self.take(",") {
            if self.what() == What::End || self.sees_any(&["else", ")"]) {
                break;
            }
            out.push(self.one_action()?);
        }
        Ok(flat_group(out))
    }

    pub fn one_action(&mut self) -> Result<Tree> {
        if self.take("(") {
            let x = self.down(3, Self::actions)?;
            self.need(")")?;
            return Ok(x);
        }
        if self.sees("wait") && matches!(self.what_at(1), What::Num | What::Name) {
            return self.fail("wait stands on a line of its own right under a sequence: not in an action, and not inside an if");
        }
        if !self.take("if") {
            return self.statement();
        }
        let (mut cases, mut other) = (vec![], None);
        loop {
            let c = self.condition()?;
            self.need("then")?;
            cases.push((c, self.down(2, Self::actions)?));
            if !self.take("else") {
                break;
            }
            if !self.take("if") {
                other = Some(self.down(2, Self::actions)?);
                break;
            }
        }
        Ok(Tree::new(When(cases, other)))
    }

    /// one statement of an action that needs no block
    pub fn statement(&mut self) -> Result<Tree> {
        if self.take("latex") {
            return Ok(marked(&self.string()?));
        }
        let n = self.ident("an action or `name -> value`")?;
        if self.take(".") {
            return self.dotted(n);
        }
        if self.take("->") {
            return Ok(tree::set(n, self.value()?));
        }
        if self.sees("(") && !self.properties_next() {
            self.i += 1;
            return Ok(Tree::new(Call(n, self.items(")")?, Held(false))));
        }
        Ok(name(n))
    }

    /// held.price -> 5, held.add(price: 5), held.keep(held.price > 3)
    fn dotted(&mut self, n: Str) -> Result<Tree> {
        let part = self.t[self.i].text.clone();
        if self.what() != What::Name {
            return self.fail(format!("expected a name after the point, found '{}'", self.here()));
        }
        self.i += 1;
        if self.take("->") {
            return Ok(tree::set(format!("{n}.{part}"), self.value()?));
        }
        if &*part == "keep" && self.take("(") {
            let c = self.value()?;
            self.need(")")?;
            return Ok(Tree::new(Keep(n, c)));
        }
        if &*part == "add" && self.take("(") {
            let mut given = vec![];
            while !self.take(")") {
                let list = self.t[self.i].text.clone();
                if self.what() != What::Name || !self.sees_at(1, ":") {
                    return self.fail(format!("expected a list of the record and its new value, like `{n}.add(price: 5)`"));
                }
                self.i += 2;
                given.push((list, self.value()?));
                if !self.sees(")") {
                    self.need(",")?;
                }
            }
            return Ok(Tree::new(Add(n, given)));
        }
        let mut path = Tree::new(Member(name(n.clone()), part.clone()));
        while self.sees(".") && self.what_at(1) == What::Name {
            path = Tree::new(Member(path, self.t[self.i + 1].text.clone())); // dialog.ok.press
            self.i += 2;
        }
        if self.take("->") {
            return Ok(tree::set(dotted(&path), self.value()?));
        }
        if let Member(record, last) = &*path
            && matches!(&**last, "add" | "keep")
            && matches!(**record, Member(..))
            && self.sees("(")
        {
            self.i -= 1; // sell.held.keep(...)
            return self.dotted(dotted(record));
        }
        if self.take("(") {
            return Ok(Tree::new(Call(dotted(&path), self.items(")")?, Held(false))));
        }
        if self.what() == What::End || self.sees_any(&[",", ")", "else"]) {
            return Ok(path); // an action of a part or a sequence: payCards.stop
        }
        self.fail(format!("expected `{n}.{part} -> value`, `{n}.add(...)` or `{n}.keep(...)`"))
    }
}

/// a call, or a power of one, that stood in brackets
fn held(x: Tree) -> Tree {
    let is_call = |x: &Tree| matches!(**x, Call(..) | Builtin(..));
    match &*x {
        Call(n, xs, _) => Tree::new(Call(n.clone(), xs.clone(), Held(true))),
        Builtin(n, xs, _) => Tree::new(Builtin(n.clone(), xs.clone(), Held(true))),
        Op('^', a, b, _) if is_call(a) => Tree::new(Op('^', a.clone(), b.clone(), Held(true))),
        _ => x,
    }
}

pub fn bind(is_for: bool, x: Tree, binds: Binds) -> Tree {
    Tree::new(if is_for { For(x, binds) } else { With(x, binds) })
}

/// a sum is a call of \sum with a loop in it, so everything that knows loops knows its name. A sum of a list is the list of the sums
pub fn summed(word: &str, n: &Str, low: &Tree, high: &Tree, body: &Tree) -> Tree {
    if let For(inner, binds) = &**body {
        return bind(true, summed(word, n, low, high, inner), binds.clone());
    }
    let range = Tree::new(Range(low.clone(), Some(high.clone())));
    let sign = match word {
        "product" => "prod",
        "integral" => "int",
        _ => "sum",
    };
    builtin(sign, vec![bind(true, body.clone(), vec![(n.clone(), Tree::new(List(vec![range])))])])
}

/// 0.5 in seconds is 500
pub fn thousand_times(number: &str) -> Tree {
    num(&crate::python::ten_digits(number.parse().unwrap_or(0.0) * 1000.0))
}
