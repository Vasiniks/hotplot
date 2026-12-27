//! Tree -> code: every name looked up, every kind known, lists worked element by element.
//!
//! Desmos knows the kind of every value before it computes anything; so does this. Mistakes ("Cannot add a point and a number") are found
//! here, once, also in branches that are never taken. The code is an array of small nodes; the evaluator (run.rs) walks it by number.
//!
//! What makes it fast is done here:
//! - Work on lists is one loop over the elements: `floor(L/7)+M` makes one list, not three.
//! - What a loop doesn't change is worked out once, before it is first needed (`Lazy`).
//! - A function is compiled once per combination of kinds.
//!
//! Desmos's `with` and `for` replace a name also inside the definitions the formula reads (b=a+1; `b with a=10` is 11). So a definition that
//! hangs on a replaced name is compiled again in place (`global`).
use crate::graph::{Graph, Role};
use crate::num::{self, Num};
use crate::parse::{unknown, wrong, Ast, Big, Cmp, Error, Fun, Name, Op};
use crate::value::{Ty, Val};
use std::rc::Rc;

pub type Id = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Un {
    Neg, Floor, Ceil, Round, Abs, Sign, Sqrt, Exp, Ln, Log, Sin, Cos, Tan, Arcsin, Arccos, Arctan, Sinh, Cosh, Tanh, Csc, Sec, Cot, Fact,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bin {
    Add, Sub, Mul, Div, Pow, Mod, Min, Max, RoundTo, LogBase, Arctan2, Gcd, Lcm,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    Total, Mean, Median, Min, Max,
}

/// `sources`: (slot, list); the body reads element `ix` of the slots. As long as the shortest list.
#[derive(Debug)]
pub struct Map {
    pub sources: Vec<(u32, Id)>,
    pub body: Id,
}
/// the first variable runs fastest; `lazy`: what to forget at every step
#[derive(Debug)]
pub struct For {
    pub vars: Vec<(u32, Id)>,
    pub lazy: Vec<u32>,
    pub body: Id,
}
/// a sum, a product or an integral over the values of one slot
#[derive(Debug)]
pub struct Run {
    pub kind: Big,
    pub slot: u32,
    pub from: Id,
    pub to: Id,
    pub lazy: Vec<u32>,
    pub body: Id,
}
#[derive(Debug)]
pub struct Draw {
    pub place: u32,
    /// how many; None: one number, not a list
    pub count: Option<Id>,
    pub seed: Option<Id>,
    /// draw from this list (random), or shuffle it
    pub from: Option<Id>,
    /// values of the function's parameters, part of the seed
    pub params: Vec<Id>,
}

#[derive(Debug)]
pub enum Node {
    Num(Num),
    Val(Val),
    Undefined,
    Slot(u32),
    Lazy(u32, Id),
    Global(u32),
    Element(u32),
    Un(Un, Id),
    Bin(Bin, Id, Id),
    Compare(Cmp, Id, Id),
    And(Id, Id),
    If(Id, Id, Id),
    MakePoint(Id, Id),
    X(Id),
    Y(Id),
    PointAdd(Id, Id),
    PointSub(Id, Id),
    PointMul(Id, Id),
    PointDiv(Id, Id),
    Dot(Id, Id),
    Norm(Id),
    MakePolygon(Box<[Id]>),
    PolygonOf(Id),
    PolygonMove(Id, Id),
    PolygonScale(Id, Id),
    Rgb(Box<[Id; 3]>),
    Hsv(Box<[Id; 3]>),
    MakeList(Box<[Id]>),
    /// from, second, to
    Range(Id, Option<Id>, Id),
    Map(Box<Map>),
    For(Box<For>),
    Filter(Box<Map>, u32),
    /// list, from, to
    Slice(Id, Id, Option<Id>),
    /// a single value where other branches of an `if` are lists: as long as the last of those
    Fill(Id, Id),
    Join(Box<[Id]>),
    Sort(Id),
    SortBy(Id, Id),
    Unique(Id),
    Repeat(Id, Id),
    Random(Box<Draw>),
    Shuffle(Box<Draw>),
    At(Id, Id),
    Fold(Fold, Id),
    Length(Id),
    Big(Box<Run>),
    Extra(usize, Box<[Id]>),
    Call(u32, Box<[Id]>),
    /// value, least, most, step
    Slider(Box<[Option<Id>; 4]>),
    Set(u32, Id),
    Do(Box<[Id]>),
    Nothing,
}

impl Node {
    /// every node this one is made of
    pub fn parts(&self, f: &mut impl FnMut(Id)) {
        match self {
            Node::Num(_) | Node::Val(_) | Node::Undefined | Node::Slot(_) | Node::Global(_) | Node::Element(_) | Node::Nothing => {}
            Node::Lazy(_, a) | Node::Un(_, a) | Node::X(a) | Node::Y(a) | Node::Norm(a) | Node::PolygonOf(a) | Node::Sort(a) | Node::Unique(a) | Node::Fold(_, a)
            | Node::Length(a) | Node::Set(_, a) => f(*a),
            Node::Bin(_, a, b) | Node::Compare(_, a, b) | Node::And(a, b) | Node::MakePoint(a, b) | Node::PointAdd(a, b) | Node::PointSub(a, b) | Node::PointMul(a, b)
            | Node::PointDiv(a, b) | Node::Dot(a, b) | Node::PolygonMove(a, b) | Node::PolygonScale(a, b) | Node::Fill(a, b) | Node::SortBy(a, b) | Node::Repeat(a, b)
            | Node::At(a, b) => {
                f(*a);
                f(*b);
            }
            Node::If(a, b, c) => [a, b, c].into_iter().for_each(|x| f(*x)),
            Node::MakePolygon(xs) | Node::MakeList(xs) | Node::Join(xs) | Node::Call(_, xs) | Node::Extra(_, xs) | Node::Do(xs) => xs.iter().for_each(|x| f(*x)),
            Node::Rgb(xs) | Node::Hsv(xs) => xs.iter().for_each(|x| f(*x)),
            Node::Range(a, b, c) => [Some(*a), *b, Some(*c)].into_iter().flatten().for_each(f),
            Node::Slice(a, b, c) => [Some(*a), Some(*b), *c].into_iter().flatten().for_each(f),
            Node::Map(m) | Node::Filter(m, _) => {
                m.sources.iter().for_each(|s| f(s.1));
                f(m.body);
            }
            Node::Big(b) => [b.from, b.to, b.body].into_iter().for_each(f),
            Node::For(l) => {
                l.vars.iter().for_each(|s| f(s.1));
                f(l.body);
            }
            Node::Random(d) | Node::Shuffle(d) => [d.count, d.seed, d.from].into_iter().flatten().chain(d.params.iter().copied()).for_each(f),
            Node::Slider(xs) => xs.iter().flatten().for_each(|x| f(*x)),
        }
    }
}

#[derive(Default)]
pub struct Code {
    pub nodes: Vec<Node>,
    pub tys: Vec<Ty>,
    pub root: Id,
    pub slots: u32,
    /// for an action: the names it writes in any case
    pub certain: Vec<Name>,
}

/// a compiled piece: its node, kind, the loops it hangs on (one bit each), and roughly how much work it is
#[derive(Clone, Copy)]
struct C {
    id: Id,
    ty: Ty,
    free: u128,
    cost: u32,
}

struct Binding {
    name: Name,
    c: C,
    /// a parameter is only seen in the body of its function, a `with` or `for` everywhere below it
    body: Option<u32>,
}

struct Loop {
    bit: u128,
    lazy: Vec<u32>,
}

pub struct Compiler<'a> {
    g: &'a mut Graph,
    nodes: Vec<Node>,
    tys: Vec<Ty>,
    slots: u32,
    loops: Vec<Loop>,
    loop_count: u32,
    bindings: Vec<Binding>,
    body: u32,
    bodies: u32,
    /// definitions already compiled in place: (definition, number of the innermost binding it hangs on) -> piece
    in_place: Vec<(Name, usize, C)>,
}

type R<T> = Result<T, Error>;
const CHEAP: u32 = 3;
const OVERFLOW: u128 = 1 << 127;

pub fn compile_function(g: &mut Graph, ast: &Ast, params: &[(Name, Ty)]) -> R<(Rc<Code>, Ty)> {
    let mut c = Compiler { g, nodes: vec![], tys: vec![], slots: params.len() as u32, loops: vec![], loop_count: 0, bindings: vec![], body: 0, bodies: 0,
        in_place: vec![] };
    for (i, &(name, ty)) in params.iter().enumerate() {
        let p = c.node(Node::Slot(i as u32), ty, 0, 0);
        c.bindings.push(Binding { name, c: p, body: Some(0) });
    }
    let root = c.expr(ast)?;
    if matches!(root.ty, Ty::Cond | Ty::Conds) {
        return wrong("Cannot use an inequality here.");
    }
    let certain = if root.ty == Ty::Action { c.certain(root.id) } else { vec![] };
    Ok((Rc::new(Code { certain, nodes: c.nodes, tys: c.tys, root: root.id, slots: c.slots }), root.ty))
}

impl Compiler<'_> {
    fn node(&mut self, n: Node, ty: Ty, free: u128, cost: u32) -> C {
        self.nodes.push(n);
        self.tys.push(ty);
        C { id: self.nodes.len() as Id - 1, ty, free, cost }
    }
    /// a node over the given parts
    fn over(&mut self, n: Node, ty: Ty, parts: &[C], cost: u32) -> C {
        let free = parts.iter().fold(0, |f, c| f | c.free);
        let cost = parts.iter().fold(cost, |s, c| s.saturating_add(c.cost));
        self.node(n, ty, free, cost)
    }
    /// the names an action writes whichever way its conditions go
    fn certain(&self, id: Id) -> Vec<Name> {
        match &self.nodes[id as usize] {
            Node::Set(n, _) => vec![*n],
            Node::Do(xs) => xs.iter().flat_map(|&x| self.certain(x)).collect(),
            Node::If(_, a, b) => {
                let b = self.certain(*b);
                self.certain(*a).into_iter().filter(|n| b.contains(n)).collect()
            }
            Node::Call(code, _) => self.g.codes[*code as usize].certain.clone(),
            Node::Global(d) => self.g.defs[*d as usize].code.as_ref().map_or(vec![], |c| c.certain.clone()),
            _ => vec![],
        }
    }
    fn slot(&mut self) -> u32 {
        self.slots += 1;
        self.slots - 1
    }
    fn constant(&self, c: C) -> Option<Num> {
        if let Node::Num(n) = self.nodes[c.id as usize] { Some(n) } else { None }
    }
    fn num(&mut self, n: Num) -> C {
        self.node(Node::Num(n), Ty::Num, 0, 0)
    }
    fn undefined(&mut self, ty: Ty) -> C {
        self.node(Node::Undefined, ty, 0, 0)
    }
    fn empty(&mut self) -> C {
        self.node(Node::Val(Val::undefined(Ty::Empty)), Ty::Empty, 0, 0)
    }

    /// worked out at most once in each round of the loops it hangs on
    fn lazy(&mut self, c: C) -> C {
        if c.cost <= CHEAP && !c.ty.is_list() || matches!(c.ty, Ty::Action | Ty::Cond | Ty::Conds)
            || matches!(self.nodes[c.id as usize], Node::Slot(_) | Node::Lazy(..) | Node::Global(_) | Node::Num(_) | Node::Val(_) | Node::Element(_)) {
            return c;
        }
        if c.free & OVERFLOW != 0 {
            return c;
        }
        let slot = self.slot();
        if let Some(l) = self.loops.iter_mut().rev().find(|l| l.bit & c.free != 0) {
            l.lazy.push(slot);
        }
        self.node(Node::Lazy(slot, c.id), c.ty, c.free, 1)
    }
    /// inside a loop: what doesn't hang on it is worked out once
    fn hoist(&mut self, c: C) -> C {
        match self.loops.last() {
            Some(l) if l.bit & c.free == 0 && c.cost > CHEAP => self.lazy(c),
            _ => c,
        }
    }

    // ---------------------------------------------------------------- lists, element by element

    /// f over single values; where a part is a list, over its elements, up to the end of the shortest
    fn each(&mut self, parts: &[C], f: impl FnOnce(&mut Self, &[C]) -> R<C>) -> R<C> {
        if parts.iter().any(|c| c.ty == Ty::Empty) {
            return Ok(self.empty());
        }
        if !parts.iter().any(|c| c.ty.is_list()) {
            return f(self, parts);
        }
        let (mut sources, mut singles, mut free, mut cost) = (vec![], vec![], 0, 8);
        for &c in parts {
            free |= c.free;
            if !c.ty.is_list() {
                singles.push(self.lazy(c));
                continue;
            }
            cost += c.cost;
            if let Node::Map(m) = &self.nodes[c.id as usize] {
                sources.extend(m.sources.iter().copied());
                let body = m.body;
                singles.push(C { id: body, ty: c.ty.element(), free: 0, cost: CHEAP });
                continue;
            }
            let known = sources.iter().find(|&&(_, n)| match (&self.nodes[n as usize], &self.nodes[c.id as usize]) {
                (Node::Global(a), Node::Global(b)) => a == b,
                (Node::Lazy(a, _), Node::Lazy(b, _)) | (Node::Slot(a), Node::Slot(b)) => a == b,
                _ => false,
            });
            let slot = match known {
                Some(&(s, _)) => s,
                None => {
                    let s = self.slot();
                    sources.push((s, c.id));
                    s
                }
            };
            singles.push(self.node(Node::Element(slot), c.ty.element(), 0, 1));
        }
        let body = f(self, &singles)?;
        Ok(self.node(Node::Map(Map { sources, body: body.id }.into()), body.ty.list(), free | body.free, cost + body.cost))
    }

    // ---------------------------------------------------------------- arithmetic

    fn bin(&mut self, op: Bin, a: C, b: C) -> C {
        if let (Some(x), Some(y)) = (self.constant(a), self.constant(b)) {
            return self.num(crate::run::bin(op, x, y));
        }
        self.over(Node::Bin(op, a.id, b.id), Ty::Num, &[a, b], if op == Bin::Pow { 5 } else { 1 })
    }
    fn un(&mut self, op: Un, a: C) -> C {
        if let Some(x) = self.constant(a) {
            return self.num(crate::run::un(op, x));
        }
        self.over(Node::Un(op, a.id), Ty::Num, &[a], if (op as u8) < Un::Sqrt as u8 { 1 } else { 5 })
    }

    fn op(&mut self, op: Op, a: C, b: C) -> R<C> {
        self.each(&[a, b], |s, p| {
            let (a, b) = (p[0], p[1]);
            use Ty::*;
            Ok(match (op, a.ty, b.ty) {
                (_, Num, Num) => s.bin(match op { Op::Add => Bin::Add, Op::Sub => Bin::Sub, Op::Mul | Op::Beside => Bin::Mul, Op::Div => Bin::Div, Op::Pow => Bin::Pow }, a, b),
                (Op::Add, Point, Point) => s.over(Node::PointAdd(a.id, b.id), Point, p, 2),
                (Op::Sub, Point, Point) => s.over(Node::PointSub(a.id, b.id), Point, p, 2),
                (Op::Mul | Op::Beside, Point, Num) => s.over(Node::PointMul(a.id, b.id), Point, p, 2),
                (Op::Mul | Op::Beside, Num, Point) => s.over(Node::PointMul(b.id, a.id), Point, p, 2),
                (Op::Div, Point, Num) => s.over(Node::PointDiv(a.id, b.id), Point, p, 2),
                (Op::Mul, Point, Point) => s.over(Node::Dot(a.id, b.id), Num, p, 2),
                (Op::Add, Polygon, Point) => s.over(Node::PolygonMove(a.id, b.id), Polygon, p, 20),
                (Op::Add, Point, Polygon) => s.over(Node::PolygonMove(b.id, a.id), Polygon, p, 20),
                (Op::Sub, Polygon, Point) => {
                    let b = s.negative(b)?;
                    s.over(Node::PolygonMove(a.id, b.id), Polygon, p, 20)
                }
                (Op::Sub, Point, Polygon) => {
                    let b = s.negative(b)?;
                    s.over(Node::PolygonMove(b.id, a.id), Polygon, p, 20)
                }
                (Op::Mul | Op::Beside, Polygon, Num) => s.over(Node::PolygonScale(a.id, b.id), Polygon, p, 20),
                (Op::Mul | Op::Beside, Num, Polygon) => s.over(Node::PolygonScale(b.id, a.id), Polygon, p, 20),
                (Op::Div, Polygon, Num) => {
                    let one = s.num(num::ONE);
                    let b = s.bin(Bin::Div, one, b);
                    s.over(Node::PolygonScale(a.id, b.id), Polygon, p, 20)
                }
                _ => {
                    let (x, y) = (a.ty.text(), b.ty.text());
                    return wrong(match op {
                        Op::Add => format!("Cannot add {x} and {y}."),
                        Op::Sub => format!("Cannot subtract {y} from {x}."),
                        Op::Mul | Op::Beside => format!("Cannot multiply {x} by {y}."),
                        Op::Div => format!("Cannot divide {x} by {y}."),
                        Op::Pow => format!("Cannot raise {x} to {y}."),
                    });
                }
            })
        })
    }
    fn negative(&mut self, a: C) -> R<C> {
        self.each(&[a], |s, p| match p[0].ty {
            Ty::Num => Ok(s.un(Un::Neg, p[0])),
            Ty::Point | Ty::Polygon => {
                let m = s.num(num::ONE.neg());
                let n = if p[0].ty == Ty::Point { Node::PointMul(p[0].id, m.id) } else { Node::PolygonScale(p[0].id, m.id) };
                Ok(s.over(n, p[0].ty, p, 2))
            }
            t => wrong(format!("Cannot negate {}.", t.text())),
        })
    }

    // ---------------------------------------------------------------- conditions

    fn condition(&mut self, a: &Ast) -> R<C> {
        let Ast::Compare(values, signs) = a else { return wrong("A piecewise expression must have at least one condition.") };
        let parts = values.iter().map(|v| self.expr(v)).collect::<R<Vec<C>>>()?;
        self.each(&parts, |s, p| {
            if let Some(q) = p.iter().find(|q| q.ty != Ty::Num) {
                return wrong(format!("Cannot compare a number to {}.", q.ty.text()));
            }
            let mut all: Option<C> = None;
            for (i, &sign) in signs.iter().enumerate() {
                let one = s.over(Node::Compare(sign, p[i].id, p[i + 1].id), Ty::Cond, &p[i..i + 2], 1);
                all = Some(match all {
                    None => one,
                    Some(before) => s.over(Node::And(before.id, one.id), Ty::Cond, &[before, one], 0),
                });
            }
            Ok(all.unwrap())
        })
    }

    fn when(&mut self, cases: &[(Ast, Option<Ast>)], other: Option<&Ast>) -> R<C> {
        let conditions = cases.iter().map(|c| self.condition(&c.0)).collect::<R<Vec<C>>>()?;
        let mut values = vec![];
        for c in cases {
            values.push(match &c.1 { Some(v) => self.expr(v)?, None => self.num(num::ONE) });
        }
        if let Some(o) = other {
            values.push(self.expr(o)?);
        }
        if values.iter().any(|v| matches!(v.ty, Ty::Cond | Ty::Conds)) {
            return wrong("Cannot use an inequality here.");
        }
        let mut kind: Option<Ty> = None;
        for v in &values {
            let e = v.ty.element();
            if e == Ty::Empty {
                continue;
            }
            match kind {
                Some(k) if k != e => return wrong(format!("Cannot use {} and {} as the branches in a piecewise. Every branch must have the same type.", k.text(), e.text())),
                _ => kind = Some(e),
            }
        }
        let Some(kind) = kind else { return Ok(self.empty()) };
        if conditions.iter().any(|c| c.ty == Ty::Empty) {
            return Ok(self.empty());
        }
        let n = conditions.len();
        if conditions.iter().any(|c| c.ty == Ty::Conds) {
            if kind == Ty::Action {
                return wrong("Cannot use a list of conditions to choose an action.");
            }
            let parts: Vec<C> = conditions.iter().chain(&values).copied().collect();
            return self.each(&parts, |s, p| {
                let last = if p.len() > 2 * n { p[2 * n] } else { s.undefined(kind) };
                Ok(s.chain(&p[..n], &p[n..2 * n], last))
            });
        }
        let lists: Vec<usize> = (0..values.len()).filter(|&i| values[i].ty.is_list()).collect();
        if lists.is_empty() {
            if values.iter().any(|v| v.ty == Ty::Empty) {
                return Ok(self.empty());
            }
            let last = if values.len() > n { values[n] } else if kind == Ty::Action { self.node(Node::Nothing, kind, 0, 0) } else { self.undefined(kind) };
            return Ok(self.chain(&conditions, &values[..n], last));
        }
        // one condition for the whole list
        if lists.len() < values.len() || values.len() == n {
            let last = (0..values.len()).rev().find(|&i| values[i].ty.is_list() || values[i].ty == Ty::Empty).unwrap();
            values[last] = self.lazy(values[last]);
            let last = values[last];
            if values.len() == n {
                let u = self.undefined(kind);
                values.push(u);
            }
            for v in &mut values {
                if v.ty == Ty::Empty {
                    *v = self.node(Node::Val(Val::undefined(kind.list())), kind.list(), 0, 0);
                } else if !v.ty.is_list() {
                    *v = self.over(Node::Fill(v.id, last.id), kind.list(), &[*v, last], 8);
                }
            }
        }
        Ok(self.chain(&conditions, &values[..n], values[n]))
    }
    fn chain(&mut self, conditions: &[C], values: &[C], last: C) -> C {
        let mut out = last;
        for (&c, &v) in conditions.iter().zip(values).rev() {
            out = self.over(Node::If(c.id, v.id, out.id), v.ty, &[c, v, out], 1);
        }
        out
    }

    // ---------------------------------------------------------------- names

    fn name(&mut self, n: Name) -> R<C> {
        if n == self.g.index && self.g.role != Role::Click || n == self.g.dt && self.g.role != Role::Tick {
            return wrong(format!("You can't use '{}' in this context.", &self.g.names.list[n as usize][1..]));
        }
        for b in self.bindings.iter().rev() {
            if b.name == n && (b.body.is_none() || b.body == Some(self.body)) {
                return Ok(b.c);
            }
        }
        self.global(n)
    }

    /// the innermost `with` / `for` that replaces something definition n hangs on
    fn replaced(&mut self, n: Name) -> Option<usize> {
        for i in (0..self.bindings.len()).rev() {
            if self.bindings[i].body.is_none() && self.g.hangs_on(n, self.bindings[i].name) {
                return Some(i);
            }
        }
        None
    }

    fn global(&mut self, n: Name) -> R<C> {
        if let Some(i) = self.replaced(n) {
            if let Some(k) = self.in_place.iter().find(|k| k.0 == n && k.1 == i) {
                return Ok(k.2);
            }
            let (ast, params) = self.g.formula(n)?;
            if params.is_some() {
                return wrong(format!("'{}' is a function. Try using parentheses.", self.g.names.list[n as usize]));
            }
            let c = self.inside(|s| s.expr(&ast))?;
            let c = self.lazy(c);
            self.in_place.push((n, i, c));
            return Ok(c);
        }
        let ty = self.g.kind_of(n)?;
        Ok(self.node(Node::Global(n), ty, 0, 1))
    }
    /// compile the body of another definition here
    fn inside<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        self.bodies += 1;
        let before = std::mem::replace(&mut self.body, self.bodies);
        let y = f(self);
        self.body = before;
        y
    }

    fn call(&mut self, f: Name, args: &[Ast]) -> R<C> {
        let (ast, params) = self.g.formula(f)?;
        let params = params.unwrap_or_default();
        let name = self.g.names.list[f as usize].clone();
        let mut values = args.iter().map(|a| self.expr(a)).collect::<R<Vec<C>>>()?;
        if values.len() == 1 && params.len() == 2 && values[0].ty == Ty::Point {
            let p = self.lazy(values[0]);
            values = vec![self.over(Node::X(p.id), Ty::Num, &[p], 1), self.over(Node::Y(p.id), Ty::Num, &[p], 1)];
        }
        if values.len() != params.len() {
            return wrong(format!("Function '{name}' requires {} arguments.", params.len()));
        }
        if values.iter().any(|v| matches!(v.ty, Ty::Cond | Ty::Conds)) {
            return wrong("Cannot use an inequality here.");
        }
        if self.replaced(f).is_some() {
            for v in &mut values {
                *v = self.lazy(*v);
            }
            let from = self.bindings.len();
            return self.inside(|s| {
                let body = Some(s.body);
                s.bindings.extend(params.iter().zip(&values).map(|(&name, &c)| Binding { name, c, body }));
                let y = s.expr(&ast);
                s.bindings.drain(from..);
                s.in_place.retain(|k| k.1 < from);
                y
            });
        }
        let kinds: Vec<Ty> = values.iter().map(|v| v.ty).collect();
        let (code, ty) = self.g.instance(f, &params, &kinds)?;
        Ok(self.over(Node::Call(code, values.iter().map(|v| v.id).collect()), ty, &values, 30))
    }

    // ---------------------------------------------------------------- for, with

    fn with(&mut self, body: &Ast, binds: &[(Name, Ast)]) -> R<C> {
        let mut found = vec![];
        for (i, (n, v)) in binds.iter().enumerate() {
            if binds[..i].iter().any(|b| b.0 == *n) {
                return wrong("You can't define a name more than once on the right-hand side of 'with'.");
            }
            let c = self.expr(v)?;
            if matches!(c.ty, Ty::Action | Ty::Cond | Ty::Conds) {
                return wrong("A value is needed on the right-hand side of 'with'.");
            }
            found.push((*n, self.lazy(c)));
        }
        let from = self.bindings.len();
        self.bindings.extend(found.into_iter().map(|(name, c)| Binding { name, c, body: None }));
        let y = self.expr(body);
        self.bindings.drain(from..);
        self.in_place.retain(|k| k.1 < from);
        y
    }

    fn for_loop(&mut self, body: &Ast, binds: &[(Name, Ast)]) -> R<C> {
        let mut lists = vec![];
        for (i, (n, v)) in binds.iter().enumerate() {
            if self.bindings.iter().any(|b| b.name == *n && b.body.is_none()) || binds[..i].iter().any(|b| b.0 == *n) {
                return wrong(format!("You can't define '{}' more than once on the right-hand side of 'for'.", self.g.names.list[*n as usize]));
            }
            let c = self.expr(v)?;
            if !c.ty.is_list() && c.ty != Ty::Empty || c.ty == Ty::Conds {
                return wrong(format!("A definition on the right-hand side of 'for' must be a list, but {} is {}.", self.g.names.list[*n as usize], c.ty.text()));
            }
            lists.push((*n, c));
        }
        self.loop_count += 1;
        let bit = if self.loop_count < 127 { 1u128 << self.loop_count } else { OVERFLOW };
        self.loops.push(Loop { bit, lazy: vec![] });
        let from = self.bindings.len();
        let mut vars = vec![];
        for &(name, c) in &lists {
            let slot = self.slot();
            vars.push((slot, c.id));
            let ty = if c.ty == Ty::Empty { Ty::Num } else { c.ty.element() };
            let v = self.node(Node::Slot(slot), ty, bit, 0);
            self.bindings.push(Binding { name, c: v, body: None });
        }
        let y = self.expr(body);
        self.bindings.drain(from..);
        self.in_place.retain(|k| k.1 < from);
        let l = self.loops.pop().unwrap();
        let y = y?;
        if !matches!(y.ty, Ty::Num | Ty::Point | Ty::Polygon | Ty::Color) {
            return wrong(format!("Cannot store {} in a list.", y.ty.text()));
        }
        let free = lists.iter().fold(y.free & !(bit & !OVERFLOW), |f, c| f | c.1.free);
        Ok(self.node(Node::For(For { vars, lazy: l.lazy, body: y.id }.into()), y.ty.list(), free, y.cost.saturating_mul(8).saturating_add(20)))
    }

    /// \sum, \prod, \int. Its variable replaces a name like `with` does, also in what the body reads.
    fn big(&mut self, kind: Big, body: &Ast, v: &(Name, Ast, Ast)) -> R<C> {
        let what = match kind { Big::Sum => "sum", Big::Product => "product", Big::Integral => "integral" };
        if self.bindings.iter().any(|b| b.name == v.0 && b.body.is_none_or(|b| b == self.body)) {
            return wrong(format!("You can't use '{}' as an index because it's already defined.", self.g.names.list[v.0 as usize]));
        }
        let ends = [self.expr(&v.1)?, self.expr(&v.2)?];
        self.each(&ends, |s, ends| {
            if let Some(e) = ends.iter().find(|e| e.ty != Ty::Num) {
                return wrong(format!("Cannot use {} as a bound of {} {what}.", e.ty.text(), if kind == Big::Integral { "an" } else { "a" }));
            }
            s.loop_count += 1;
            let bit = if s.loop_count < 127 { 1u128 << s.loop_count } else { OVERFLOW };
            s.loops.push(Loop { bit, lazy: vec![] });
            let from = s.bindings.len();
            let slot = s.slot();
            let c = s.node(Node::Slot(slot), Ty::Num, bit, 0);
            s.bindings.push(Binding { name: v.0, c, body: None });
            let y = s.expr(body);
            s.bindings.drain(from..);
            s.in_place.retain(|k| k.1 < from);
            let l = s.loops.pop().unwrap();
            let y = y?;
            if y.ty == Ty::Empty {
                return Ok(s.empty());
            }
            if !(matches!(y.ty, Ty::Num | Ty::Nums) || kind != Big::Product && matches!(y.ty, Ty::Point | Ty::Points)) {
                return wrong(format!("Cannot take the {what} of {}.", y.ty.text()));
            }
            let free = ends[0].free | ends[1].free | y.free & !(bit & !OVERFLOW);
            Ok(s.node(Node::Big(Run { kind, slot, from: ends[0].id, to: ends[1].id, lazy: l.lazy, body: y.id }.into()), y.ty, free, y.cost.saturating_mul(8).saturating_add(20)))
        })
    }

    /// a function of extra.rs: single values element by element, some lists as a whole
    fn extra(&mut self, k: usize, args: &[Ast]) -> R<C> {
        let e = &crate::extra::ALL[k];
        let mut p = args.iter().map(|a| self.expr(a)).collect::<R<Vec<C>>>()?;
        if p.iter().any(|q| matches!(q.ty, Ty::Cond | Ty::Conds)) {
            return wrong("Cannot use an inequality here.");
        }
        let kinds = p.iter().map(|q| q.ty.text()).collect::<Vec<_>>().join(" and ");
        let cannot = || wrong(format!("Function '{}' cannot be applied to {kinds}.", e.name));
        let takes = e.takes.trim_end_matches('*').as_bytes();
        if e.takes.ends_with('*') && !p.is_empty() && p.iter().all(|q| q.ty == Ty::Num) {
            p = vec![self.over(Node::MakeList(p.iter().map(|q| q.id).collect()), Ty::Nums, &p, 8)];
        }
        if p.len() < e.least || p.len() > takes.len() {
            return wrong(format!("Function '{}' requires {}{} arguments.", e.name, e.least, if takes.len() > e.least { " or more" } else { "" }));
        }
        let mut kept = 0;
        for (q, t) in p.iter_mut().zip(takes) {
            let fits = match t {
                b'L' => matches!(q.ty, Ty::Nums | Ty::Empty),
                b'A' => q.ty.is_list() || q.ty == Ty::Empty,
                _ => q.ty == Ty::Empty || q.ty.element() == match t { b'n' => Ty::Num, b'p' => Ty::Point, b'g' => Ty::Polygon, _ => Ty::Turn },
            };
            if !fits {
                return cannot();
            }
            if t.is_ascii_uppercase() {
                *q = self.lazy(*q);
                kept |= q.free;
            }
        }
        let gives = e.gives.unwrap_or(p[0].ty);
        let singles: Vec<usize> = (0..p.len()).filter(|&i| takes[i].is_ascii_lowercase()).collect();
        let elements: Vec<C> = singles.iter().map(|&i| p[i]).collect();
        let mut y = self.each(&elements, |s, elements| {
            let mut all = p.clone();
            for (&i, &c) in singles.iter().zip(elements) {
                all[i] = c;
            }
            Ok(s.over(Node::Extra(k, all.iter().map(|q| q.id).collect()), gives, &all, 40))
        })?;
        y.free |= kept;
        Ok(y)
    }

    // ---------------------------------------------------------------- lists

    fn list(&mut self, items: &[Ast]) -> R<C> {
        if items.is_empty() {
            return Ok(self.empty());
        }
        if let [first @ .., Ast::Range(a, Some(b))] = items {
            let mut parts = vec![];
            for x in first {
                parts.push(self.expr(x)?);
            }
            let Some(a) = a else { return wrong("Ranges must be arithmetic sequences.") };
            parts.push(self.expr(a)?);
            let to = self.expr(b)?;
            if let Some(p) = parts.iter().chain([&to]).find(|p| p.ty != Ty::Num) {
                return wrong(format!("Cannot store {} in a list.", p.ty.text()));
            }
            if parts.len() > 2 {
                let k: Option<Vec<Num>> = parts.iter().map(|&p| self.constant(p)).collect();
                match k {
                    Some(k) if k.windows(3).all(|w| w[1].sub(w[0]) == w[2].sub(w[1])) => {}
                    Some(_) => return wrong("Ranges must be arithmetic sequences."),
                    None => return unknown("a range with three or more first values that aren't plain numbers"),
                }
            }
            let second = if parts.len() > 1 { Some(parts[1].id) } else { None };
            let from = parts[0].id;
            parts.push(to);
            return Ok(self.over(Node::Range(from, second, to.id), Ty::Nums, &parts, 20));
        }
        if items.iter().any(|x| matches!(x, Ast::Range(..))) {
            return wrong("Ranges must be arithmetic sequences.");
        }
        if let [Ast::For(body, binds)] = items {
            return self.for_loop(body, binds);
        }
        let parts = items.iter().map(|x| self.expr(x)).collect::<R<Vec<C>>>()?;
        let ty = parts[0].ty;
        for p in &parts {
            if !matches!(p.ty, Ty::Num | Ty::Point | Ty::Polygon | Ty::Color) {
                return wrong(format!("Cannot store {} in a list.", p.ty.text()));
            }
            if p.ty != ty {
                return wrong("All elements of a list must have the same type.");
            }
        }
        if ty == Ty::Num {
            let k: Option<Vec<Num>> = parts.iter().map(|&p| self.constant(p)).collect();
            if let Some(k) = k {
                return Ok(self.node(Node::Val(Val::Nums(Rc::new(k))), Ty::Nums, 0, 1));
            }
        }
        Ok(self.over(Node::MakeList(parts.iter().map(|p| p.id).collect()), ty.list(), &parts, 8))
    }

    fn index(&mut self, list: &Ast, index: &[Ast]) -> R<C> {
        let l = self.expr(list)?;
        if !l.ty.is_list() && l.ty != Ty::Empty || l.ty == Ty::Conds {
            return wrong(format!("Cannot index {} with a number.", l.ty.text()));
        }
        match index {
            [Ast::Range(None, Some(to))] => {
                let one = self.num(num::ONE);
                let to = self.expr(to)?;
                return self.slice(l, one, Some(to));
            }
            [Ast::Range(Some(from), None)] => {
                let from = self.expr(from)?;
                return self.slice(l, from, None);
            }
            [first @ .., Ast::Range(Some(a), None)] if !first.is_empty() => {
                // L[2,3...]: on to the end
                if l.ty == Ty::Empty {
                    return Ok(self.empty());
                }
                let l = self.lazy(l);
                let length = self.over(Node::Length(l.id), Ty::Num, &[l], 1);
                let mut parts = first.iter().map(|x| self.expr(x)).collect::<R<Vec<C>>>()?;
                parts.push(self.expr(a)?);
                if parts.len() != 2 || parts.iter().any(|p| p.ty != Ty::Num) {
                    return unknown("an open range with more than two first values");
                }
                let range = self.over(Node::Range(parts[0].id, Some(parts[1].id), length.id), Ty::Nums, &[parts[0], parts[1], length], 20);
                return self.pick(l, range);
            }
            [Ast::Compare(..)] => {
                let c = self.condition(&index[0])?;
                if l.ty == Ty::Empty || c.ty == Ty::Empty {
                    return Ok(self.empty());
                }
                let (mut sources, cond, mut free, cost) = match &self.nodes[c.id as usize] {
                    Node::Map(m) => (m.sources.clone(), m.body, c.free, c.cost),
                    _ => (vec![], c.id, c.free, c.cost),
                };
                free |= l.free;
                let slot = match sources.iter().find(|&&(_, n)| matches!((&self.nodes[n as usize], &self.nodes[l.id as usize]), (Node::Global(a), Node::Global(b)) if a == b)) {
                    Some(&(s, _)) => s,
                    None => {
                        let s = self.slot();
                        sources.push((s, l.id));
                        s
                    }
                };
                return Ok(self.node(Node::Filter(Map { sources, body: cond }.into(), slot), l.ty, free, l.cost + cost + 20));
            }
            [] => return wrong("You need something in the brackets."),
            _ => {}
        }
        let i = if index.len() == 1 && !matches!(index[0], Ast::Range(..)) { self.expr(&index[0])? } else { self.list(index)? };
        self.pick(l, i)
    }
    fn pick(&mut self, l: C, i: C) -> R<C> {
        if !matches!(i.ty, Ty::Num | Ty::Nums | Ty::Empty) {
            return wrong(format!("Cannot index a list with {}.", i.ty.text()));
        }
        if i.ty != Ty::Num && l.ty == Ty::Empty || i.ty == Ty::Empty {
            return Ok(self.empty());
        }
        let element = if l.ty == Ty::Empty { Ty::Num } else { l.ty.element() };
        if i.ty == Ty::Num {
            let l = self.hoist(l);
            return Ok(self.over(Node::At(l.id, i.id), element, &[l, i], 2));
        }
        let l = self.lazy(l);
        let mut y = self.each(&[i], |s, p| Ok(s.over(Node::At(l.id, p[0].id), element, p, 2)))?;
        y.free |= l.free;
        Ok(y)
    }
    fn slice(&mut self, l: C, from: C, to: Option<C>) -> R<C> {
        let mut parts = vec![l, from];
        parts.extend(to);
        if parts[1..].iter().any(|p| p.ty != Ty::Num) {
            return wrong("Cannot index a list with this range.");
        }
        if l.ty == Ty::Empty {
            return Ok(self.empty());
        }
        Ok(self.over(Node::Slice(l.id, from.id, to.map(|t| t.id)), l.ty, &parts, 10))
    }

    // ---------------------------------------------------------------- functions

    fn function(&mut self, f: Fun, args: &[Ast], place: u32) -> R<C> {
        let args = match args {
            [Ast::Group(three)] if three.len() == 3 && matches!(f, Fun::Rgb | Fun::Hsv) => three, // rgb of a point in space
            _ => args,
        };
        let p = args.iter().map(|a| self.expr(a)).collect::<R<Vec<C>>>()?;
        if p.iter().any(|q| matches!(q.ty, Ty::Cond | Ty::Conds)) {
            return wrong("Cannot use an inequality here.");
        }
        let name = f.text();
        let count = |from: usize, to: usize| -> R<()> {
            if p.len() < from || p.len() > to { wrong(format!("Function '{name}' requires {from}{} arguments.", if to > from { " or more" } else { "" })) } else { Ok(()) }
        };
        let cannot = |t: Ty| wrong(format!("Function '{name}' cannot be applied to {}.", t.text()));
        let single = match f {
            Fun::Floor => Some(Un::Floor),
            Fun::Ceil => Some(Un::Ceil),
            Fun::Round if p.len() == 1 => Some(Un::Round),
            Fun::Sign => Some(Un::Sign),
            Fun::Sqrt => Some(Un::Sqrt),
            Fun::Exp => Some(Un::Exp),
            Fun::Ln => Some(Un::Ln),
            Fun::Log if p.len() == 1 => Some(Un::Log),
            Fun::Sin => Some(Un::Sin),
            Fun::Cos => Some(Un::Cos),
            Fun::Tan => Some(Un::Tan),
            Fun::Arcsin => Some(Un::Arcsin),
            Fun::Arccos => Some(Un::Arccos),
            Fun::Arctan if p.len() == 1 => Some(Un::Arctan),
            Fun::Sinh => Some(Un::Sinh),
            Fun::Cosh => Some(Un::Cosh),
            Fun::Tanh => Some(Un::Tanh),
            Fun::Csc => Some(Un::Csc),
            Fun::Sec => Some(Un::Sec),
            Fun::Cot => Some(Un::Cot),
            _ => None,
        };
        if let Some(op) = single {
            count(1, 1)?;
            return self.each(&p, |s, p| if p[0].ty == Ty::Num { Ok(s.un(op, p[0])) } else { cannot(p[0].ty) });
        }
        let double = match f {
            Fun::Mod => Some(Bin::Mod),
            Fun::Round => Some(Bin::RoundTo),
            Fun::Log => Some(Bin::LogBase),
            Fun::Arctan => Some(Bin::Arctan2),
            Fun::Min if p.len() > 1 => Some(Bin::Min),
            Fun::Max if p.len() > 1 => Some(Bin::Max),
            Fun::Total | Fun::Mean if p.len() > 1 => Some(Bin::Add),
            Fun::Gcd if p.len() > 1 => Some(Bin::Gcd),
            Fun::Lcm if p.len() > 1 => Some(Bin::Lcm),
            _ => None,
        };
        if let Some(op) = double {
            if !matches!(f, Fun::Min | Fun::Max | Fun::Total | Fun::Mean | Fun::Gcd | Fun::Lcm) {
                count(2, 2)?;
            }
            return self.each(&p, |s, p| {
                if let Some(q) = p.iter().find(|q| q.ty != Ty::Num) {
                    return cannot(q.ty);
                }
                let mut y = p[0];
                for &q in &p[1..] {
                    y = s.bin(op, y, q);
                }
                if f == Fun::Mean {
                    let n = s.num(num::int(p.len()));
                    y = s.bin(Bin::Div, y, n);
                }
                Ok(y)
            });
        }
        match f {
            Fun::Abs => {
                count(1, 1)?;
                self.each(&p, |s, p| match p[0].ty {
                    Ty::Num => Ok(s.un(Un::Abs, p[0])),
                    Ty::Point => Ok(s.over(Node::Norm(p[0].id), Ty::Num, p, 5)),
                    t => cannot(t),
                })
            }
            Fun::Total | Fun::Mean | Fun::Median | Fun::Min | Fun::Max => {
                count(1, 1)?;
                let l = p[0];
                let fold = match f { Fun::Total => Fold::Total, Fun::Mean => Fold::Mean, Fun::Median => Fold::Median, Fun::Min => Fold::Min, _ => Fold::Max };
                match l.ty {
                    Ty::Num => Ok(l),
                    Ty::Nums | Ty::Empty => Ok(self.over(Node::Fold(fold, l.id), Ty::Num, &p, 8)),
                    Ty::Points if matches!(f, Fun::Total | Fun::Mean) => Ok(self.over(Node::Fold(fold, l.id), Ty::Point, &p, 8)),
                    t => cannot(t),
                }
            }
            Fun::Length | Fun::Count => {
                count(1, 1)?;
                if p[0].ty == Ty::Action {
                    return cannot(p[0].ty);
                }
                Ok(if p[0].ty.is_list() || p[0].ty == Ty::Empty { self.over(Node::Length(p[0].id), Ty::Num, &p, 2) } else { self.num(num::ONE) })
            }
            Fun::Join => {
                count(2, usize::MAX)?;
                let kinds: Vec<Ty> = p.iter().map(|q| q.ty.element()).filter(|&t| t != Ty::Empty).collect();
                let Some(&k) = kinds.first() else { return Ok(self.empty()) };
                if kinds.iter().any(|&t| t != k) || k == Ty::Action {
                    return wrong(format!("Function 'join' cannot be applied to {}.", p.iter().map(|q| q.ty.text()).collect::<Vec<_>>().join(" and ")));
                }
                Ok(self.over(Node::Join(p.iter().map(|q| q.id).collect()), k.list(), &p, 15))
            }
            Fun::Sort => {
                count(1, 2)?;
                if p.iter().any(|q| q.ty == Ty::Empty) {
                    return Ok(self.empty());
                }
                if p.len() == 1 {
                    if p[0].ty != Ty::Nums { cannot(p[0].ty) } else { Ok(self.over(Node::Sort(p[0].id), Ty::Nums, &p, 40)) }
                } else if !p[0].ty.is_list() {
                    cannot(p[0].ty)
                } else if p[1].ty != Ty::Nums {
                    cannot(p[1].ty)
                } else {
                    Ok(self.over(Node::SortBy(p[0].id, p[1].id), p[0].ty, &p, 40))
                }
            }
            Fun::Unique => {
                count(1, 1)?;
                match p[0].ty {
                    Ty::Empty => Ok(self.empty()),
                    t if t.is_list() => Ok(self.over(Node::Unique(p[0].id), t, &p, 40)),
                    t => cannot(t),
                }
            }
            Fun::Repeat => {
                count(2, 2)?;
                if p[1].ty != Ty::Num || !matches!(p[0].ty, Ty::Num | Ty::Point | Ty::Polygon | Ty::Color) {
                    return unknown("repeat() of a list");
                }
                Ok(self.over(Node::Repeat(p[0].id, p[1].id), p[0].ty.list(), &p, 10))
            }
            Fun::Polygon => match p.len() {
                0 => Ok(self.over(Node::MakePolygon(Box::new([])), Ty::Polygon, &p, 1)),
                1 => match p[0].ty {
                    Ty::Points => Ok(self.over(Node::PolygonOf(p[0].id), Ty::Polygon, &p, 5)),
                    Ty::Point => Ok(self.over(Node::MakePolygon(Box::new([p[0].id])), Ty::Polygon, &p, 5)),
                    Ty::Empty => Ok(self.node(Node::Val(Val::undefined(Ty::Polygon)), Ty::Polygon, 0, 0)),
                    _ => wrong("Function 'polygon' requires several points."),
                },
                2 if p.iter().all(|q| matches!(q.ty, Ty::Num | Ty::Nums | Ty::Empty)) => {
                    let l = self.each(&p, |s, p| Ok(s.over(Node::MakePoint(p[0].id, p[1].id), Ty::Point, p, 1)))?;
                    match l.ty {
                        Ty::Empty => Ok(self.node(Node::Val(Val::undefined(Ty::Polygon)), Ty::Polygon, 0, 0)),
                        Ty::Point => Ok(self.over(Node::MakePolygon(Box::new([l.id])), Ty::Polygon, &[l], 5)),
                        _ => Ok(self.over(Node::PolygonOf(l.id), Ty::Polygon, &[l], 5)),
                    }
                }
                _ => self.each(&p, |s, p| {
                    if p.iter().any(|q| q.ty != Ty::Point) {
                        return wrong("Function 'polygon' requires several points.");
                    }
                    Ok(s.over(Node::MakePolygon(p.iter().map(|q| q.id).collect()), Ty::Polygon, p, 10))
                }),
            },
            Fun::Rgb | Fun::Hsv => {
                count(3, 3)?;
                self.each(&p, |s, p| {
                    if let Some(q) = p.iter().find(|q| q.ty != Ty::Num) {
                        return cannot(q.ty);
                    }
                    let ids = Box::new([p[0].id, p[1].id, p[2].id]);
                    Ok(s.over(if f == Fun::Rgb { Node::Rgb(ids) } else { Node::Hsv(ids) }, Ty::Color, p, 5))
                })
            }
            Fun::Distance | Fun::Midpoint => {
                count(2, 2)?;
                let d = if f == Fun::Distance { self.op(Op::Sub, p[0], p[1])? } else { self.op(Op::Add, p[0], p[1])? };
                if d.ty.element() != Ty::Point && d.ty != Ty::Empty {
                    return cannot(p[0].ty);
                }
                if f == Fun::Distance {
                    return self.each(&[d], |s, p| Ok(s.over(Node::Norm(p[0].id), Ty::Num, p, 5)));
                }
                let two = self.num(num::int(2));
                self.op(Op::Div, d, two)
            }
            Fun::Random | Fun::Shuffle => self.draw(f, p, place),
            _ => unknown(format!("{name}() with {} arguments", p.len())),
        }
    }

    fn draw(&mut self, f: Fun, p: Vec<C>, place: u32) -> R<C> {
        let mut free = 0;
        if let Some(l) = self.loops.last() {
            free = l.bit; // drawn again for every element
        }
        let params: Vec<Id> = self.bindings.iter().filter(|b| b.body == Some(self.body)).map(|b| b.c.id).collect();
        let mut d = Draw { place, count: None, seed: None, from: None, params };
        let mut p = p;
        let mut ty = Ty::Num;
        if p.first().is_some_and(|q| q.ty.is_list() || q.ty == Ty::Empty) {
            let l = p.remove(0);
            if l.ty == Ty::Empty {
                return Ok(self.empty());
            }
            d.from = Some(l.id);
            ty = l.ty.element();
            free |= l.free;
        } else if f == Fun::Shuffle {
            return wrong("Function 'shuffle' requires a list.");
        }
        if let Some(q) = p.iter().find(|q| q.ty != Ty::Num) {
            return wrong(format!("Function '{}' cannot be applied to {}.", f.text(), q.ty.text()));
        }
        free = p.iter().fold(free, |s, q| s | q.free);
        if f == Fun::Shuffle {
            d.seed = p.first().map(|q| q.id);
            return Ok(self.node(Node::Shuffle(d.into()), ty.list(), free, 60));
        }
        d.count = p.first().map(|q| q.id);
        d.seed = p.get(1).map(|q| q.id);
        if p.len() > 2 {
            return unknown("random() with more than two values");
        }
        let ty = if d.count.is_some() { ty.list() } else { ty };
        Ok(self.node(Node::Random(d.into()), ty, free, 60))
    }

    // ---------------------------------------------------------------- everything

    fn expr(&mut self, a: &Ast) -> R<C> {
        let c = self.piece(a)?;
        Ok(self.hoist(c))
    }

    fn piece(&mut self, a: &Ast) -> R<C> {
        match a {
            Ast::Num(n) => Ok(self.num(*n)),
            Ast::Name(n) => self.name(*n),
            Ast::Call(f, args) => self.call(*f, args),
            Ast::Slope(f, args) => {
                let f = self.g.slope_of(*f)?;
                self.call(f, args)
            }
            Ast::Fn(f, args, place) => self.function(*f, args, *place),
            Ast::Op(op, a, b) => {
                let (a, b) = (self.expr(a)?, self.expr(b)?);
                self.op(*op, a, b)
            }
            Ast::Neg(a) => {
                let a = self.expr(a)?;
                self.negative(a)
            }
            Ast::Fact(a) => {
                let a = self.expr(a)?;
                self.each(&[a], |s, p| if p[0].ty == Ty::Num { Ok(s.un(Un::Fact, p[0])) } else { wrong(format!("Function 'factorial' cannot be applied to {}.", p[0].ty.text())) })
            }
            Ast::List(items) => self.list(items),
            Ast::Range(..) => wrong("Ranges must be arithmetic sequences."),
            Ast::At(l, i) => self.index(l, i),
            Ast::Member(a, y) => {
                let a = self.expr(a)?;
                self.each(&[a], |s, p| {
                    if p[0].ty != Ty::Point {
                        return wrong(format!("Cannot access coordinate '.{}' of {}.", if *y { "y" } else { "x" }, a.ty.text()));
                    }
                    Ok(s.over(if *y { Node::Y(p[0].id) } else { Node::X(p[0].id) }, Ty::Num, p, 1))
                })
            }
            Ast::Group(items) => {
                let parts = items.iter().map(|x| self.expr(x)).collect::<R<Vec<C>>>()?;
                if parts.iter().any(|p| p.ty == Ty::Action) {
                    if parts.iter().any(|p| p.ty != Ty::Action) {
                        return wrong("Only actions can stand together with an action.");
                    }
                    // writing a name twice is a mistake also where it is never reached, when the two writes always go together
                    let mut all: Vec<Name> = vec![];
                    for p in &parts {
                        let new = self.certain(p.id);
                        if let Some(&n) = new.iter().find(|n| all.contains(n)) {
                            return wrong(format!("An action cannot specify multiple update rules for '{}'.", self.g.names.list[n as usize]));
                        }
                        all.extend(new);
                    }
                    return Ok(self.over(Node::Do(parts.iter().map(|p| p.id).collect()), Ty::Action, &parts, 1));
                }
                if parts.len() == 3 {
                    return unknown("a point in space");
                }
                if parts.len() != 2 {
                    return wrong("A point has two coordinates.");
                }
                self.each(&parts, |s, p| {
                    if let Some(q) = p.iter().find(|q| q.ty != Ty::Num) {
                        return wrong(format!("Cannot use {} as a coordinate of a point.", q.ty.text()));
                    }
                    Ok(s.over(Node::MakePoint(p[0].id, p[1].id), Ty::Point, p, 1))
                })
            }
            Ast::When(cases, other) => self.when(cases, other.as_deref()),
            Ast::Compare(..) => wrong("Cannot use an inequality here."),
            Ast::Set(n, v) => {
                if self.bindings.iter().any(|b| b.name == *n && b.body.is_none()) {
                    return wrong("Cannot update a name that 'with' or 'for' defines.");
                }
                self.g.can_be_written(*n)?;
                let v = self.expr(v)?;
                if matches!(v.ty, Ty::Action | Ty::Cond | Ty::Conds) {
                    return wrong("A name can only be set to a value.");
                }
                Ok(self.over(Node::Set(*n, v.id), Ty::Action, &[v], 1))
            }
            Ast::Slider(p) => {
                let (mut ids, mut parts) = ([None; 4], vec![]);
                for (i, a) in p.iter().enumerate() {
                    let Some(a) = a else { continue };
                    let mut c = self.expr(a)?;
                    if c.ty == Ty::Nums {
                        let one = self.num(num::ONE);
                        c = self.over(Node::At(c.id, one.id), Ty::Num, &[c, one], 1);
                    }
                    if c.ty != Ty::Num {
                        return wrong("Invalid slider limits. Try using any number.");
                    }
                    ids[i] = Some(c.id);
                    parts.push(c);
                }
                Ok(self.over(Node::Slider(ids.into()), Ty::Num, &parts, 5))
            }
            Ast::For(body, binds) => self.for_loop(body, binds),
            Ast::Big(kind, body, v) => self.big(*kind, body, v),
            Ast::Extra(k, args) => self.extra(*k, args),
            Ast::With(body, binds) => self.with(body, binds),
        }
    }
}
