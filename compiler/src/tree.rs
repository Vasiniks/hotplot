//! Formulas as trees, and walking through them. A tree is shared, never changed: a changed one is a new tree.
//!
//! Sums and products of many parts lean to the left, one step deeper for each part. What walks through every formula
//! therefore goes down the left side in a loop: it has to work where there is little stack (in a browser).
use crate::python::repr_into;
use crate::room;
use std::collections::HashSet;
use std::rc::Rc;

pub type Str = Rc<str>;
pub type Tree = Rc<Node>;
pub type Names = HashSet<Str>;
pub type Binds = Vec<(Str, Tree)>;

/// Did a call, or a power of one, stand in brackets: `(size(a + 1))^2`, `4 / (size(a)^2)`? When `size` is a value, that is
/// another product than `size(a + 1)^2` (build.rs, products). Two trees that only differ in this are the same.
#[derive(Clone, Copy, Debug, Default)]
pub struct Held(pub bool);

impl PartialEq for Held {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Held {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sign {
    Equal,
    Less,
    More,
    AtMost,
    AtLeast,
}

impl Sign {
    pub fn text(self) -> &'static str {
        match self {
            Sign::Equal => "=",
            Sign::Less => "<",
            Sign::More => ">",
            Sign::AtMost => "<=",
            Sign::AtLeast => ">=",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(Str),
    /// always a `Node::Name`
    Name(Tree),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Num(Str),
    Name(Str),
    /// pi, dt, yes ...
    Word(&'static str),
    /// a text given to a part
    Text(Str),
    /// `jokers."Mime"`
    Row(Str, Str),
    /// a formula in Desmos's own writing
    Latex(Vec<Piece>),
    /// a function or action of the source
    Call(Str, Vec<Tree>, Held),
    /// a function of Desmos
    Builtin(Str, Vec<Tree>, Held),
    /// `f'(x)`
    Slope(Str, Vec<Tree>),
    /// + - * / ^
    Op(char, Tree, Tree, Held),
    Neg(Tree),
    Abs(Tree),
    List(Vec<Tree>),
    /// a point, or several actions
    Group(Vec<Tree>),
    Range(Tree, Option<Tree>),
    At(Tree, Vec<Tree>),
    Member(Tree, Str),
    /// `a.cdf(0, 1)`: a function behind a point, with more values
    Dot(Tree, Str, Vec<Tree>),
    /// its rows
    Matrix(Vec<Vec<Tree>>),
    /// `[i + j for i = [1...2]; j = [1...3]]`: always a `Node::For` with two names
    Grid(Tree),
    /// the rows and the columns in `A[1; 2]`; none: all of them. Only in `Node::At`
    Cell(Vec<Tree>, Vec<Tree>),
    Not(Tree),
    And(Vec<Tree>),
    Or(Vec<Tree>),
    Differs(Tree, Tree),
    In(Tree, Tree),
    Compare(Tree, Vec<(Sign, Tree)>),
    When(Vec<(Tree, Tree)>, Option<Tree>),
    Match(Tree, Vec<(Vec<Tree>, Tree)>, Option<Tree>),
    For(Tree, Binds),
    With(Tree, Binds),
    Set(Str, Tree),
    Keep(Str, Tree),
    Add(Str, Binds),
}
use Node::*;

thread_local! {
    static NOTHING: Tree = Rc::new(Word(""));
}

/// A sum of many parts goes one by one, from the outside in: each part inside the last would need its own step of the stack
impl Drop for Node {
    fn drop(&mut self) {
        let Op(_, a, ..) = self else { return };
        if !matches!(**a, Op(..)) {
            return;
        }
        let Ok(nothing) = NOTHING.try_with(Rc::clone) else { return };
        let mut next = std::mem::replace(a, nothing.clone());
        while let Some(Op(_, a, ..)) = Rc::get_mut(&mut next) {
            next = std::mem::replace(a, nothing.clone());
        }
    }
}

pub fn num(s: &str) -> Tree {
    Rc::new(Num(s.into()))
}

pub fn name(s: impl Into<Str>) -> Tree {
    Rc::new(Name(s.into()))
}

pub fn word(s: &'static str) -> Tree {
    Rc::new(Word(s))
}

pub fn op(sign: char, a: Tree, b: Tree) -> Tree {
    Rc::new(Op(sign, a, b, Held(false)))
}

pub fn builtin(f: &str, given: Vec<Tree>) -> Tree {
    Rc::new(Builtin(f.into(), given, Held(false)))
}

pub fn compare(a: Tree, sign: Sign, b: Tree) -> Tree {
    Rc::new(Compare(a, vec![(sign, b)]))
}

pub fn set(name: impl Into<Str>, value: Tree) -> Tree {
    Rc::new(Set(name.into(), value))
}

/// one case and what holds otherwise
pub fn when(condition: Tree, value: Tree, other: Option<Tree>) -> Tree {
    Rc::new(When(vec![(condition, value)], other))
}

/// several values in brackets are a point or a group of actions, one is itself
pub fn grouped(mut xs: Vec<Tree>) -> Tree {
    if xs.len() == 1 { xs.remove(0) } else { Rc::new(Group(xs)) }
}

impl Node {
    pub fn is_one(&self) -> bool {
        matches!(self, Num(n) if &**n == "1")
    }

    pub fn is_zero(&self) -> bool {
        matches!(self, Num(n) if &**n == "0")
    }

    /// a name, a call of an own function, or something set: what it is called
    pub fn own_name(&self) -> Option<&Str> {
        match self {
            Name(n) | Call(n, ..) => Some(n),
            _ => None,
        }
    }

    pub fn is_held(&self) -> bool {
        matches!(self, Call(_, _, Held(true)) | Builtin(_, _, Held(true)) | Op(_, _, _, Held(true)))
    }

    pub fn children(&self) -> Vec<&Tree> {
        match self {
            Num(_) | Name(_) | Word(_) | Text(_) | Row(..) => vec![],
            Latex(pieces) => pieces.iter().filter_map(|p| if let Piece::Name(n) = p { Some(n) } else { None }).collect(),
            Call(_, xs, _) | Builtin(_, xs, _) | Slope(_, xs) | List(xs) | Group(xs) | And(xs) | Or(xs) => xs.iter().collect(),
            Op(_, a, b, _) | Differs(a, b) | In(a, b) => vec![a, b],
            Dot(a, _, xs) => std::iter::once(a).chain(xs).collect(),
            Matrix(rows) => rows.iter().flatten().collect(),
            Cell(rows, columns) => rows.iter().chain(columns).collect(),
            Neg(a) | Abs(a) | Member(a, _) | Grid(a) | Not(a) | Set(_, a) | Keep(_, a) => vec![a],
            Range(a, b) => std::iter::once(a).chain(b).collect(),
            At(a, xs) => std::iter::once(a).chain(xs).collect(),
            Compare(a, rest) => std::iter::once(a).chain(rest.iter().map(|(_, b)| b)).collect(),
            When(cases, other) => cases.iter().flat_map(|(c, v)| [c, v]).chain(other).collect(),
            Match(of, cases, other) => std::iter::once(of).chain(cases.iter().flat_map(|(keys, v)| keys.iter().chain([v]))).chain(other).collect(),
            For(a, binds) | With(a, binds) => std::iter::once(a).chain(binds.iter().map(|(_, v)| v)).collect(),
            Add(_, given) => given.iter().map(|(_, v)| v).collect(),
        }
    }
}

/// f for a tree and everything in it, from left to right, what holds first
pub fn each<'a>(x: &'a Tree, mut f: impl FnMut(&'a Tree)) {
    let mut open = vec![x];
    while let Some(x) = open.pop() {
        f(x);
        let from = open.len();
        open.extend(x.children());
        open[from..].reverse();
    }
}

/// does something in a tree fit? (from left to right)
pub fn any(x: &Tree, mut fits: impl FnMut(&Tree) -> bool) -> bool {
    let mut open = vec![x];
    while let Some(x) = open.pop() {
        if fits(x) {
            return true;
        }
        let from = open.len();
        open.extend(x.children());
        open[from..].reverse();
    }
    false
}

/// every name read, called or set in a tree (local ones too), in order
pub fn names_in(x: &Tree) -> Vec<Str> {
    let mut out = vec![];
    each(x, |y| {
        if let Name(n) | Set(n, _) | Slope(n, _) | Call(n, ..) = &**y {
            out.push(n.clone());
        }
    });
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    For,
    With,
    /// may have the name of a definition
    Sum,
    Curve,
}

/// the names `for` / `with`, a sum or a curve bind in a tree
pub fn bound_in(x: &Tree) -> Vec<(Bound, Str)> {
    let (mut out, mut open) = (vec![], vec![x]);
    while let Some(x) = open.pop() {
        out.extend(curve_of(x).into_iter().map(|n| (Bound::Curve, n)));
        let from = open.len();
        match &**x {
            For(_, binds) => out.extend(binds.iter().map(|(n, _)| (Bound::For, n.clone()))),
            With(_, binds) => out.extend(binds.iter().map(|(n, _)| (Bound::With, n.clone()))),
            _ => {}
        }
        if let Some((n, inside)) = sum_of(x) {
            out.push((Bound::Sum, n.clone()));
            open.extend(inside.children());
        } else {
            open.extend(x.children());
        }
        open[from..].reverse();
    }
    out
}

/// the name a sum, product or integral runs over, and the loop it is kept as
pub fn sum_of(x: &Node) -> Option<(&Str, &Tree)> {
    let Builtin(f, xs, _) = x else { return None };
    let (true, [inside]) = (matches!(&**f, "sum" | "prod" | "int"), &xs[..]) else { return None };
    let For(_, binds) = &**inside else { return None };
    binds.first().map(|(n, _)| (n, inside))
}

/// the parameters of a curve y(t) = 2 * t, else none. Desmos draws it, but defines nothing called y by it
pub fn curve_of(x: &Node) -> Vec<Str> {
    let Compare(first, rest) = x else { return vec![] };
    let (Call(y, xs, _), [(Sign::Equal, _)]) = (&**first, &rest[..]) else { return vec![] };
    let own: Vec<Str> = xs.iter().filter_map(|x| if let Name(n) = &**x { Some(n.clone()) } else { None }).collect();
    if matches!(&**y, "x" | "y") && own.len() == xs.len() { own } else { vec![] }
}

/// \theta alone is Desmos's angle, a word; where a loop, a sum or a function calls its own value so, it is a name:
/// θ in the graph, theta in the source
pub fn own_theta(x: &Tree, own: &[Str], called: &str) -> Tree {
    if !own.iter().any(|n| **n == *called) {
        return x.clone();
    }
    if **x == Word("theta") { name(called) } else { over(x, &mut |y| own_theta(y, own, called)) }
}

/// the same in the source, for every loop and curve in a tree
pub fn thetas(x: &Tree) -> Tree {
    let x = over(x, &mut thetas);
    let names = |binds: &Binds| binds.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    match &*x {
        For(a, binds) => Rc::new(For(own_theta(a, &names(binds), "theta"), binds.clone())),
        With(a, binds) => Rc::new(With(own_theta(a, &names(binds), "theta"), binds.clone())),
        Compare(a, rest) if rest.len() == 1 => {
            let head = if a.children().iter().any(|y| ***y == Word("theta")) { own_theta(a, &["theta".into()], "theta") } else { a.clone() }; // y(theta) = ...
            let own = curve_of(&Compare(head.clone(), rest.clone()));
            if own.is_empty() { x } else { Rc::new(Compare(head, vec![(Sign::Equal, own_theta(&rest[0].1, &own, "theta"))])) }
        }
        _ => x,
    }
}

/// the tree with f(y) in place of each child y. Down a sum or product f isn't asked about each step, only about its parts:
/// f must do nothing special with + - *
pub fn over(x: &Tree, f: &mut dyn FnMut(&Tree) -> Tree) -> Tree {
    let result: Result<Tree, std::convert::Infallible> = try_over(x, &mut |y| Ok(f(y)));
    match result {
        Ok(tree) => tree,
    }
}

/// `over` with an f that can fail
pub fn try_over<E>(x: &Tree, f: &mut dyn FnMut(&Tree) -> Result<Tree, E>) -> Result<Tree, E> {
    let Some(_room) = room::enter() else { return Ok(x.clone()) };
    let all = |xs: &[Tree], f: &mut dyn FnMut(&Tree) -> Result<Tree, E>| xs.iter().map(f).collect::<Result<Vec<_>, _>>();
    let maybe = |x: &Option<Tree>, f: &mut dyn FnMut(&Tree) -> Result<Tree, E>| x.as_ref().map(f).transpose();
    let bound = |binds: &Binds, f: &mut dyn FnMut(&Tree) -> Result<Tree, E>| binds.iter().map(|(n, v)| Ok((n.clone(), f(v)?))).collect::<Result<Vec<_>, E>>();
    Ok(Rc::new(match &**x {
        Num(_) | Name(_) | Word(_) | Text(_) | Row(..) | Latex(_) => return Ok(x.clone()),
        Op('+' | '-' | '*', ..) => {
            let (mut parts, mut at) = (vec![], x);
            while let Op(sign @ ('+' | '-' | '*'), a, b, held) = &**at {
                parts.push((*sign, b, *held));
                at = a;
            }
            let mut out = f(at)?;
            for (sign, b, held) in parts.into_iter().rev() {
                out = Rc::new(Op(sign, out, f(b)?, held));
            }
            return Ok(out);
        }
        Op(sign, a, b, held) => Op(*sign, f(a)?, f(b)?, *held),
        Call(n, xs, held) => Call(n.clone(), all(xs, f)?, *held),
        Builtin(n, xs, held) => Builtin(n.clone(), all(xs, f)?, *held),
        Slope(n, xs) => Slope(n.clone(), all(xs, f)?),
        At(a, xs) => At(f(a)?, all(xs, f)?),
        Neg(a) => Neg(f(a)?),
        Abs(a) => Abs(f(a)?),
        Not(a) => Not(f(a)?),
        Member(a, part) => Member(f(a)?, part.clone()),
        Dot(a, part, xs) => Dot(f(a)?, part.clone(), all(xs, f)?),
        Matrix(rows) => Matrix(rows.iter().map(|row| all(row, f)).collect::<Result<_, E>>()?),
        Grid(a) => Grid(f(a)?),
        Cell(rows, columns) => Cell(all(rows, f)?, all(columns, f)?),
        List(xs) => List(all(xs, f)?),
        Group(xs) => Group(all(xs, f)?),
        And(xs) => And(all(xs, f)?),
        Or(xs) => Or(all(xs, f)?),
        Range(a, b) => Range(f(a)?, maybe(b, f)?),
        Differs(a, b) => Differs(f(a)?, f(b)?),
        In(a, b) => In(f(a)?, f(b)?),
        Compare(a, rest) => Compare(f(a)?, rest.iter().map(|(sign, b)| Ok((*sign, f(b)?))).collect::<Result<_, E>>()?),
        When(cases, other) => When(cases.iter().map(|(c, v)| Ok((f(c)?, f(v)?))).collect::<Result<_, E>>()?, maybe(other, f)?),
        Match(of, cases, other) => {
            Match(f(of)?, cases.iter().map(|(keys, v)| Ok((all(keys, f)?, f(v)?))).collect::<Result<_, E>>()?, maybe(other, f)?)
        }
        For(a, binds) => For(f(a)?, bound(binds, f)?),
        With(a, binds) => With(f(a)?, bound(binds, f)?),
        Set(n, v) => Set(n.clone(), f(v)?),
        Keep(n, v) => Keep(n.clone(), f(v)?),
        Add(n, given) => Add(n.clone(), bound(given, f)?),
    }))
}

/// the tree with every name n replaced by f(n)
pub fn rename(x: &Tree, f: &mut dyn FnMut(&Str) -> Str) -> Tree {
    let renamed = |xs: &[Tree], f: &mut dyn FnMut(&Str) -> Str| xs.iter().map(|y| rename(y, f)).collect::<Vec<_>>();
    match &**x {
        Name(n) => name(f(n)),
        Latex(pieces) => Rc::new(Latex(pieces.iter().map(|p| if let Piece::Name(n) = p { Piece::Name(rename(n, f)) } else { p.clone() }).collect())),
        Call(n, xs, held) => {
            let n = f(n);
            Rc::new(Call(n, renamed(xs, f), *held))
        }
        Slope(n, xs) => {
            let n = f(n);
            Rc::new(Slope(n, renamed(xs, f)))
        }
        Set(n, v) => {
            let n = f(n);
            Rc::new(Set(n, rename(v, f)))
        }
        For(a, binds) | With(a, binds) => {
            let a = rename(a, f);
            let binds = binds.iter().map(|(n, v)| (f(n), rename(v, f))).collect();
            Rc::new(if matches!(**x, For(..)) { For(a, binds) } else { With(a, binds) })
        }
        _ => over(x, &mut |y| rename(y, f)),
    }
}

/// `distribution.cdf(1)` as the call it is: `cdf(distribution, 1)`
pub fn called(x: &Tree) -> Tree {
    let Dot(a, f, xs) = &**x else { return x.clone() };
    builtin(f, std::iter::once(a).chain(xs).cloned().collect())
}

/// `A^T` is A turned over, as in Desmos, where nothing is called T: that T is a word then. named: is T defined, or bound around x?
pub fn transposed(x: &Tree, named: bool) -> Tree {
    if named {
        return x.clone();
    }
    if let For(a, binds) | With(a, binds) = &**x {
        let a = transposed(a, binds.iter().any(|(n, _)| &**n == "T"));
        let binds = binds.iter().map(|(n, v)| (n.clone(), transposed(v, false))).collect();
        return Rc::new(if matches!(**x, For(..)) { For(a, binds) } else { With(a, binds) });
    }
    let x = over(x, &mut |y| transposed(y, false));
    match &*x {
        Op('^', a, b, held) if matches!(&**b, Name(n) if &**n == "T") => Rc::new(Op('^', a.clone(), word("T"), *held)),
        _ => x,
    }
}

/// does a tree do something (set names, run actions) rather than have a value?
pub fn is_action(x: &Tree, actions: &Names) -> bool {
    match &**x {
        Set(..) => true,
        Latex(pieces) => pieces.iter().any(|p| matches!(p, Piece::Text(s) if s.contains("\\to"))),
        Name(n) | Call(n, ..) => actions.contains(n),
        Group(xs) => xs.iter().any(|y| is_action(y, actions)),
        When(cases, other) => cases.iter().map(|(_, v)| v).chain(other).any(|v| is_action(v, actions)),
        For(a, _) | With(a, _) => is_action(a, actions),
        _ => false,
    }
}

/// only numbers: no names, nothing random
pub fn is_constant(x: &Tree) -> bool {
    !any(x, |y| match &**y {
        Name(_) | Slope(..) | For(..) | With(..) | Latex(_) => true,
        Word(w) => !matches!(*w, "pi" | "infinity"),
        Builtin(f, ..) => matches!(&**f, "random" | "shuffle"),
        _ => false,
    })
}

/// has a tree more than so many steps inside each other?
pub fn deeper_than(x: &Tree, limit: usize) -> bool {
    let mut open = vec![(x, 0)];
    while let Some((x, depth)) = open.pop() {
        if depth == limit {
            return true;
        }
        open.extend(x.children().into_iter().map(|y| (y, depth + 1)));
    }
    false
}

/// the tree as Python writes the tuples of the reference: what a thing without a name is known by
pub fn repr(x: &Tree) -> String {
    let mut out = String::new();
    write_repr(x, &mut out);
    out
}

fn write_repr(x: &Tree, out: &mut String) {
    let Some(_room) = room::enter() else { return };
    let text = |s: &str, out: &mut String| {
        out.push_str(", ");
        repr_into(s, out);
    };
    let tree = |x: &Tree, out: &mut String| {
        out.push_str(", ");
        write_repr(x, out);
    };
    let maybe = |x: &Option<Tree>, out: &mut String| match x {
        Some(x) => tree(x, out),
        None => out.push_str(", None"),
    };
    let listed = |out: &mut String, many: usize, f: &mut dyn FnMut(usize, &mut String)| {
        out.push('[');
        for n in 0..many {
            out.push_str(if n > 0 { ", " } else { "" });
            f(n, out);
        }
        out.push(']');
    };
    let list = |xs: &[Tree], out: &mut String| {
        out.push_str(", ");
        listed(out, xs.len(), &mut |n, out| write_repr(&xs[n], out));
    };
    let bound = |binds: &Binds, out: &mut String| {
        out.push_str(", ");
        listed(out, binds.len(), &mut |n, out| {
            out.push('(');
            repr_into(&binds[n].0, out);
            tree(&binds[n].1, out);
            out.push(')');
        });
    };
    let kind = match &**x {
        Num(_) => "num",
        Name(_) => "name",
        Word(_) => "word",
        Text(_) => "text",
        Row(..) => "row",
        Latex(_) => "latex",
        Call(..) | Builtin(..) => "call",
        Slope(..) => "slope",
        Op(..) => "op",
        Neg(_) => "neg",
        Abs(_) => "abs",
        List(_) => "list",
        Group(_) => "group",
        Range(..) => "range",
        At(..) => "at",
        Member(..) => "member",
        Dot(..) => "dot",
        Matrix(_) => "matrix",
        Grid(_) => "grid",
        Cell(..) => "cell",
        Not(_) => "not",
        And(_) => "and",
        Or(_) => "or",
        Differs(..) => "differs",
        In(..) => "in",
        Compare(..) => "compare",
        When(..) => "when",
        Match(..) => "match",
        For(..) => "for",
        With(..) => "with",
        Set(..) => "set",
        Keep(..) => "keep",
        Add(..) => "add",
    };
    if let Op('+' | '-' | '*', ..) = &**x {
        let (mut parts, mut at) = (vec![], x);
        while let Op(sign @ ('+' | '-' | '*'), a, b, _) = &**at {
            out.push_str(&format!("('op', '{sign}', "));
            parts.push(b);
            at = a;
        }
        write_repr(at, out);
        for b in parts.into_iter().rev() {
            tree(b, out);
            out.push(')');
        }
        return;
    }
    out.push_str("('");
    out.push_str(kind);
    out.push('\'');
    match &**x {
        Num(s) | Name(s) | Text(s) => text(s, out),
        Word(s) => text(s, out),
        Row(a, b) => {
            text(a, out);
            text(b, out);
        }
        Latex(pieces) => {
            out.push_str(", ");
            listed(out, pieces.len(), &mut |n, out| match &pieces[n] {
                Piece::Text(s) => repr_into(s, out),
                Piece::Name(n) => write_repr(n, out),
            });
        }
        Call(f, xs, _) | Slope(f, xs) => {
            text(f, out);
            list(xs, out);
        }
        Builtin(f, xs, _) => {
            text(&format!("\\{f}"), out);
            list(xs, out);
        }
        Op(sign, a, b, _) => {
            text(&sign.to_string(), out);
            tree(a, out);
            tree(b, out);
        }
        Neg(a) | Abs(a) | Not(a) | Grid(a) => tree(a, out),
        Dot(a, part, xs) => {
            tree(a, out);
            text(part, out);
            list(xs, out);
        }
        Matrix(rows) => {
            out.push_str(", ");
            listed(out, rows.len(), &mut |n, out| listed(out, rows[n].len(), &mut |k, out| write_repr(&rows[n][k], out)));
        }
        Cell(rows, columns) => {
            list(rows, out);
            list(columns, out);
        }
        List(xs) | Group(xs) | And(xs) | Or(xs) => list(xs, out),
        Range(a, b) => {
            tree(a, out);
            maybe(b, out);
        }
        At(a, xs) => {
            tree(a, out);
            list(xs, out);
        }
        Member(a, part) => {
            tree(a, out);
            text(part, out);
        }
        Differs(a, b) | In(a, b) => {
            tree(a, out);
            tree(b, out);
        }
        Compare(a, rest) => {
            out.push_str(", [");
            write_repr(a, out);
            for (sign, b) in rest {
                text(sign.text(), out);
                tree(b, out);
            }
            out.push(']');
        }
        When(cases, other) => {
            out.push_str(", ");
            listed(out, cases.len(), &mut |n, out| {
                out.push('(');
                write_repr(&cases[n].0, out);
                tree(&cases[n].1, out);
                out.push(')');
            });
            maybe(other, out);
        }
        Match(of, cases, other) => {
            tree(of, out);
            out.push_str(", ");
            listed(out, cases.len(), &mut |n, out| {
                out.push('(');
                listed(out, cases[n].0.len(), &mut |k, out| write_repr(&cases[n].0[k], out));
                tree(&cases[n].1, out);
                out.push(')');
            });
            maybe(other, out);
        }
        For(a, binds) | With(a, binds) => {
            tree(a, out);
            bound(binds, out);
        }
        Set(n, v) | Keep(n, v) => {
            text(n, out);
            tree(v, out);
        }
        Add(n, given) => {
            text(n, out);
            bound(given, out);
        }
    }
    out.push(')');
}

/// names with something known about each, the last one of a name counts
pub fn given<'a, T>(names: &'a [(Str, T)], n: &str) -> Option<&'a T> {
    names.iter().rev().find(|(m, _)| **m == *n).map(|(_, v)| v)
}

/// the names of `for` / `with` binds, added to others
pub fn with_bound(own: &[Str], binds: &Binds) -> Vec<Str> {
    own.iter().cloned().chain(binds.iter().map(|(n, _)| n.clone())).collect()
}

/// the names a `for` or `with` gives, if this is one
pub fn bound_names(x: &Node) -> Vec<Str> {
    if let For(_, binds) | With(_, binds) = x { binds.iter().map(|(n, _)| n.clone()).collect() } else { vec![] }
}
