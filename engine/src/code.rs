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
use crate::row::Row;
use crate::complain::complain;
use crate::graph::{no_use, Graph, Role, NOT_YET, OTHER_KIND, PER_ELEMENT};
use crate::num::{self, Num};
use crate::parse::{wrong, Ast, Big, Cmp, Error, Fun, Name, Op};
use crate::value::{Thing, Ty, Val};
use std::rc::Rc;

pub type Id = u32;

/// what a mistake says until the whole of it is known, which finds the words
const MISFIT: &str = "misfit";
fn misfit<T>() -> R<T> {
    wrong(MISFIT)
}
fn named<T>(y: R<T>, text: impl FnOnce() -> String) -> R<T> {
    y.map_err(|e| if e.text == MISFIT { Error { text: text(), unknown: false } } else { e })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Un {
    Neg, Floor, Ceil, Round, Abs, Sign, Sqrt, Exp, Ln, Log, Sin, Cos, Tan, Arcsin, Arccos, Arctan, Sinh, Cosh, Tanh, Csc, Sec, Cot, Fact,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    /// whether many rounds go at once (abreast.rs), as soon as that is known
    pub abreast: std::cell::Cell<Option<bool>>,
}
/// the first variable runs fastest; `lazy`: what to forget at every step
#[derive(Debug)]
pub struct For {
    pub vars: Vec<(u32, Id)>,
    pub lazy: Vec<u32>,
    pub body: Id,
    pub abreast: std::cell::Cell<Option<bool>>,
}
/// a sum, a product or an integral over the values of one slot
#[derive(Debug)]
pub struct Run {
    pub kind: Big,
    pub name: std::rc::Rc<str>,
    pub slot: u32,
    pub from: Id,
    pub to: Id,
    pub lazy: Vec<u32>,
    pub body: Id,
    /// the body doesn't hang on the index, and draws nothing
    pub still: bool,
    pub abreast: std::cell::Cell<Option<bool>>,
}
#[derive(Debug)]
pub struct Draw {
    pub place: u32,
    /// the loops of its own formula around it, by their number among all that run
    pub loops: (u32, u32),
    /// how many; None: one number, not a list
    pub count: Option<Id>,
    pub seed: Option<Id>,
    /// draw from this list (random), or shuffle it
    pub from: Option<Id>,
    /// values of the function's parameters, if they are part of the seed (Graph::by_params)
    pub params: Vec<Id>,
}

#[derive(Debug)]
pub enum Node {
    Num(Num),
    Val(Val),
    Undefined,
    /// a name nobody has defined
    Missing(Name),
    Slot(u32),
    Lazy(u32, Id),
    Global(u32),
    Element(u32),
    Un(Un, Id),
    Bin(Bin, Id, Id),
    Compare(Cmp, Id, Id),
    And(Id, Id),
    Or(Id, Id),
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
    /// how far two points are apart
    Far(Id, Id),
    MakePolygon(Box<[Id]>),
    PolygonOf(Id),
    PolygonMove(Id, Id),
    PolygonScale(Id, Id),
    Rgb(Box<[Id; 3]>),
    Hsv(Box<[Id; 3]>),
    MakeList(Box<[Id]>),
    /// row by row; how wide
    MakeMatrix(u32, Box<[Id]>),
    /// rows of numbers and matrices
    Blocks(Box<[Box<[Id]>]>),
    /// a matrix of one element as a number; what to say of larger ones
    Only(Id, Rc<str>),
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
    /// a regression, one number or the rest of it, and what is known of one of its parameters
    Fit(Box<crate::fit::FitCode>),
    Fitted(u32, usize, Name),
    Inferred(u32, usize),
    Set(u32, Id),
    Do(Box<[Id]>),
    Nothing,
}

impl Node {
    /// every node this one is made of
    pub fn parts(&self, f: &mut impl FnMut(Id)) {
        match self {
            Node::Num(_) | Node::Val(_) | Node::Undefined | Node::Slot(_) | Node::Global(_) | Node::Element(_) | Node::Fit(_) | Node::Fitted(..) | Node::Missing(_) | Node::Inferred(..) | Node::Nothing => {}
            Node::Lazy(_, a) | Node::Un(_, a) | Node::X(a) | Node::Y(a) | Node::Norm(a) | Node::PolygonOf(a) | Node::Sort(a) | Node::Unique(a) | Node::Fold(_, a)
            | Node::Length(a) | Node::Set(_, a) | Node::Only(a, _) => f(*a),
            Node::Bin(_, a, b) | Node::Compare(_, a, b) | Node::And(a, b) | Node::Or(a, b) | Node::MakePoint(a, b) | Node::PointAdd(a, b) | Node::PointSub(a, b) | Node::Far(a, b) | Node::PointMul(a, b)
            | Node::PointDiv(a, b) | Node::Dot(a, b) | Node::PolygonMove(a, b) | Node::PolygonScale(a, b) | Node::Fill(a, b) | Node::SortBy(a, b) | Node::Repeat(a, b)
            | Node::At(a, b) => {
                f(*a);
                f(*b);
            }
            Node::If(a, b, c) => [a, b, c].into_iter().for_each(|x| f(*x)),
            Node::Blocks(rows) => rows.iter().flat_map(|r| r.iter()).for_each(|x| f(*x)),
            Node::MakePolygon(xs) | Node::MakeMatrix(_, xs) | Node::MakeList(xs) | Node::Join(xs) | Node::Call(_, xs) | Node::Extra(_, xs) | Node::Do(xs) => xs.iter().for_each(|x| f(*x)),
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
    /// a function that calls itself (perhaps through others)
    pub again: bool,
    /// ... in more than one place, so that remembering what it gave pays
    pub remember: bool,
    /// ... in one place only, but reads that several times: remembering pays as long as the next calls come to what the last ones left
    pub once: bool,
    /// ... in one place only, and in no loop: many of them can go side by side (abreast.rs)
    pub line: bool,
    /// ... always as the last thing it does: then it may do so once more
    pub last: bool,
    pub climb: Option<crate::climb::Climb>,
    /// ... always with one less for this argument, and the others as they are (abreast.rs)
    pub rises: Option<u32>,
    /// so many nodes lie on each other that going down all of them at once takes more stack than a browser has (`beneath`)
    pub tall: bool,
}
/// f(f(f(z))) a few hundred times, each f written out where it is called
const TALL: u32 = 150;
fn tall(nodes: &[Node]) -> bool {
    // what a node is made of was there before it
    let mut high = vec![0u32; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        let mut most = 0;
        n.parts(&mut |p| most = most.max(high[p as usize]));
        high[i] = most + 1;
    }
    high.iter().any(|&h| h > TALL)
}
impl Code {
    /// What is worked out once and needed for `id` in any case, the innermost first: taken in this order nothing goes deep. Nothing for a formula
    /// that isn't tall. `known`: is this one, in that slot, there already?
    pub fn beneath(&self, id: Id, known: impl Fn(Id, u32) -> bool) -> Vec<Id> {
        let mut all = vec![];
        if !self.tall {
            return all;
        }
        let (mut todo, mut seen) = (vec![id], std::collections::HashSet::new());
        while let Some(i) = todo.pop() {
            if !seen.insert(i) {
                continue;
            }
            match &self.nodes[i as usize] {
                Node::Lazy(s, _) if known(i, *s) => {}
                n @ Node::Lazy(..) => {
                    all.push(i);
                    n.parts(&mut |p| todo.push(p));
                }
                // only one of its sides may be needed, and which one hangs on this
                Node::If(q, ..) => todo.push(*q),
                // an element of them, or other values in each round
                Node::MakeList(_) | Node::Join(_) | Node::Map(_) | Node::For(_) | Node::Filter(..) | Node::Big(_) | Node::Random(_) | Node::Shuffle(_) | Node::Do(_) | Node::And(..) | Node::Or(..) => {}
                n => n.parts(&mut |p| todo.push(p)),
            }
        }
        all.sort_unstable();
        all
    }
}

/// a compiled piece: its node, kind, the loops it hangs on (one bit each), and roughly how much work it is
#[derive(Clone, Copy)]
struct C {
    id: Id,
    ty: Ty,
    free: u128,
    cost: u32,
}

#[derive(Clone, Copy)]
struct Binding {
    name: Name,
    c: C,
    /// the body it stands in
    body: u32,
    /// is it seen in the definitions read there, too? What a `with` or `for` names is, a parameter only if nothing else has its name.
    reaches: bool,
    param: bool,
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
    /// so many loops are open around the body
    outside: usize,
    /// definitions already compiled in place: (definition, number of the innermost binding it hangs on) -> piece
    in_place: Vec<(Name, usize, C)>,
    /// calls of functions that call themselves, outside of loops: the same one again is the same value
    calls: Vec<Called>,
    /// the next function was called behind a dot; by this other name
    dot: bool,
    alias: Option<&'static str>,
    /// variables of a `for` whose lists are being read
    defining: Vec<Name>,
    /// a name nobody has defined is no mistake inside {...}: only who comes to it fails
    lenient: bool,
    /// so many {...} are open
    cases: u32,
}

struct Called {
    code: u32,
    values: Vec<C>,
    c: C,
    /// there was the same one later; something keeps it to read it again
    again: bool,
    kept: bool,
}

type R<T> = Result<T, Error>;
const CHEAP: u32 = 3;
const OVERFLOW: u128 = 1 << 127;

/// `replaced`: so many of the last parameters are names of the graph, replaced for everything the function reads
pub fn compile_function(g: &mut Graph, ast: &Ast, params: &[(Name, Ty)], replaced: usize) -> R<(Rc<Code>, Ty)> {
    match compile_all(g, ast, params, replaced, false) {
        // perhaps the name it misses stands where nothing is read
        Err(e) if e.text.starts_with("Too many variables. Try defining") => match g.folded(ast) {
            Some(a) => compile_all(g, &a, params, replaced, false).or_else(|_| perhaps(g, ast, params, e)),
            None => perhaps(g, ast, params, e),
        },
        done => done,
    }
}
/// {a=1: 2, q} is 2 as long as a is 1, and an action only fails where it comes to q
fn perhaps(g: &mut Graph, ast: &Ast, params: &[(Name, Ty)], e: Error) -> R<(Rc<Code>, Ty)> {
    let mut could = false;
    ast.walk(&mut |a| could |= matches!(a, Ast::When(..)));
    if !could || !params.is_empty() {
        return Err(e);
    }
    let Ok((code, ty)) = compile_all(g, ast, params, 0, true) else { return Err(e) };
    if ty != Ty::Action {
        let before = g.begin_reading();
        let failed = g.mistake_with(&code, &[]);
        g.end_reading(before, &mut vec![]);
        if failed.is_some_and(|f| f.starts_with("Too many variables")) {
            return Err(e);
        }
    }
    Ok((code, ty))
}
fn compile_all(g: &mut Graph, ast: &Ast, params: &[(Name, Ty)], replaced: usize, lenient: bool) -> R<(Rc<Code>, Ty)> {
    let mut c = Compiler { g, nodes: vec![], tys: vec![], slots: params.len() as u32, loops: vec![], loop_count: 0, bindings: vec![], body: 0, bodies: 0, outside: 0,
        in_place: vec![], calls: vec![], dot: false, alias: None, defining: vec![], lenient, cases: 0 };
    for (i, &(name, ty)) in params.iter().enumerate() {
        let p = c.node(Node::Slot(i as u32), ty, 0, 0);
        let param = i < params.len() - replaced;
        let reaches = !param || c.g.is_free(name);
        c.bindings.push(Binding { name, c: p, body: 0, reaches, param });
    }
    let root = c.expr(ast)?;
    if matches!(root.ty, Ty::Cond | Ty::Conds) {
        return wrong("Cannot use an inequality here.");
    }
    let certain = if root.ty == Ty::Action { c.certain(root.id) } else { vec![] };
    let calls = c.nodes.iter().filter(|n| matches!(n, Node::Call(..))).count();
    let loops = c.nodes.iter().any(|n| matches!(n, Node::Map(_) | Node::For(_) | Node::Filter(..) | Node::Big(_)));
    let shared = c.calls.iter().any(|k| k.again);
    let line = calls == 1 && !loops;
    let once = line && shared;
    let remember = calls > 1 || calls == 1 && (loops || shared);
    // what is read in one place needs no place to be kept in
    for k in c.calls.iter().filter(|k| !k.again && !k.kept) {
        if let Node::Lazy(_, call) = c.nodes[k.c.id as usize] {
            if let Node::Call(f, args) = &c.nodes[call as usize] { c.nodes[k.c.id as usize] = Node::Call(*f, args.clone()) }
        }
    }
    Ok((Rc::new(Code { tall: tall(&c.nodes), certain, nodes: c.nodes, tys: c.tys, root: root.id, slots: c.slots, again: false, remember, once, line, last: false, climb: None, rises: None }), root.ty))
}

/// a regression as a definition
pub fn of_fit(f: crate::fit::FitCode) -> (Rc<Code>, Ty) {
    let ty = Ty::Thing(Thing::Fitted);
    (Rc::new(Code { nodes: vec![Node::Fit(f.into())], tys: vec![ty], ..Code::default() }), ty)
}

/// what a list can hold
fn storable(ty: Ty) -> bool {
    !(ty.is_list() || matches!(ty, Ty::Empty | Ty::Action | Ty::Cond))
}

const COMPLEX: Ty = Ty::Thing(Thing::Complex);
const ANGLE: Ty = Ty::Thing(Thing::Angle);
const VECTOR: Ty = Ty::Thing(Thing::Vector);
const SPACE: Ty = Ty::Thing(Thing::Space);
const ARROW: Ty = Ty::Thing(Thing::Arrow);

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
        if let Some(k) = self.calls.iter_mut().find(|k| k.c.id == c.id) { k.kept = true }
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
        Ok(self.node(Node::Map(Map { sources, body: body.id, abreast: Default::default() }.into()), body.ty.list(), free | body.free, cost + body.cost))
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

    /// a function of extra.rs that can't be typed
    fn hidden(&mut self, name: &str, ty: Ty, p: &[C]) -> C {
        let k = crate::extra::find(name).unwrap();
        self.over(Node::Extra(k, p.iter().map(|q| q.id).collect()), ty, p, 20)
    }
    /// A number where one is needed: an angle counts in radians, a matrix of one element as that. `text`: what to say of a larger matrix.
    fn number(&mut self, c: C, text: &str) -> Option<C> {
        match c.ty {
            Ty::Num => Some(c),
            Ty::Thing(Thing::Corner | Thing::Turning) => {
                let a = self.hidden(" geo measure", ANGLE, &[c]);
                self.number(a, text)
            }
            Ty::Thing(Thing::Angle) => Some(self.hidden(if self.g.degrees { " degrees" } else { " radians" }, Ty::Num, &[c])),
            COMPLEX => Some(self.hidden(" number", Ty::Num, &[c])),
            Ty::Thing(Thing::Matrix) => Some(self.over(Node::Only(c.id, text.into()), Ty::Num, &[c], 5)),
            _ => None,
        }
    }
    /// an angle as a number of degrees, in any mode
    fn in_degrees(&mut self, c: C) -> R<C> {
        self.each(&[c], |s, p| Ok(if p[0].ty == Ty::Num { p[0] } else { s.hidden(" degrees", Ty::Num, p) }))
    }
    /// complex.rs's function of that name; numbers count as complex ones
    fn complex(&mut self, name: &str, p: &[C]) -> C {
        self.hidden(&format!(" z{name}"), COMPLEX, p)
    }
    /// a number as a complex one, also in a list
    fn widened(&mut self, c: C) -> R<C> {
        if c.ty.element() != Ty::Num { Ok(c) } else { self.each(&[c], |s, p| Ok(s.complex("", p))) }
    }
    /// numbers beside complex ones become complex too
    fn alike(&mut self, p: Vec<C>) -> R<Vec<C>> {
        if !p.iter().any(|q| q.ty.element() == COMPLEX) {
            return Ok(p);
        }
        p.into_iter().map(|q| self.widened(q)).collect()
    }
    /// radians as an angle
    fn turned(&mut self, c: C) -> R<C> {
        self.each(&[c], |s, p| Ok(s.hidden(" turned", Ty::Thing(Thing::Angle), p)))
    }
    /// the same for a list, element by element
    fn numbers(&mut self, c: C) -> C {
        if matches!(c.ty.element(), Ty::Thing(Thing::Angle | Thing::Matrix | Thing::Complex | Thing::Corner | Thing::Turning)) {
            return self.each(&[c], |s, p| Ok(s.number(p[0], "").unwrap())).unwrap_or(c);
        }
        c
    }

    /// an angle of the geometry calculator as its measure; everything else as it is
    fn measured(&mut self, c: C) -> R<C> {
        if !crate::shapes::is_corner(c.ty.element()) { Ok(c) } else { self.each(&[c], |s, p| Ok(s.hidden(" geo measure", ANGLE, p))) }
    }
    /// points that both objects of a crossing are made from, as far as they have names
    fn shared_points(&mut self, a: &Ast, b: &Ast) -> Vec<Name> {
        let (a, b) = (self.made_of(a, 0), self.made_of(b, 0));
        a.into_iter().filter(|n| b.contains(n)).collect()
    }
    fn made_of(&mut self, a: &Ast, deep: usize) -> Vec<Name> {
        match a {
            Ast::Name(n) if deep < 20 && !self.bindings.iter().any(|b| b.name == *n) => match self.g.defs[*n as usize].ast.clone().filter(|_| self.g.defs[*n as usize].params.is_none()) {
                Some(a) => self.made_of(&a, deep + 1),
                None => vec![],
            },
            Ast::Foreign(what, args) => {
                let on = match &what[..] {
                    "segment" | "line" | "ray" | "vector" | "arc" => &args[..],
                    "circle" | "parallel" | "perpendicular" if args.len() == 2 => &args[1..],
                    _ => &[],
                };
                on.iter().filter_map(|a| if let Ast::Name(n) = a { Some(self.same_as(*n)) } else { None }).collect()
            }
            _ => vec![],
        }
    }
    /// a name that only stands for another one
    fn same_as(&self, n: Name) -> Name {
        let mut n = n;
        for _ in 0..20 {
            match self.g.defs[n as usize].ast.as_deref() { Some(Ast::Name(m)) => n = *m, _ => break }
        }
        n
    }
    /// a function of the geometry calculator (shapes.rs)
    fn of_shapes(&mut self, name: &str, args: &[Ast], dot: bool) -> R<C> {
        let mut p = args.iter().map(|a| self.expr(a)).collect::<R<Vec<C>>>()?;
        let kinds: Vec<Ty> = p.iter().map(|q| q.ty).collect();
        if dot {
            if let Some(text) = crate::complain::shape_behind_a_dot(name, &kinds) {
                return wrong(text);
            }
        }
        if name == "rotate" && p.len() == 3 {
            p[2] = if kinds[2].element() != Ty::Num { self.measured(p[2])? } else if self.g.degrees { self.each(&p[2..], |s, p| Ok(s.hidden(" angle", ANGLE, p)))? } else { self.turned(p[2])? };
        }
        if matches!(name, "intersection" | "strictintersection") && p.len() == 2 {
            let shared = self.shared_points(&args[0], &args[1]);
            if !shared.is_empty() {
                p.push(self.list(&shared.into_iter().map(Ast::Name).collect::<Vec<_>>())?);
            }
        }
        match self.overload(&format!(" geo {name}"), &p)? {
            Some(y) => Ok(y),
            None => wrong(crate::complain::of_shapes(name, &kinds)),
        }
    }

    fn op(&mut self, op: Op, a: C, b: C) -> R<C> {
        let given = (a.ty, b.ty);
        let (a, b) = (self.measured(a)?, self.measured(b)?);
        if op == Op::Cross && [given.0, given.1].iter().all(|t| t.element() == VECTOR) {
            return wrong("Cannot multiply a vector by a vector.");
        }
        let op = match (op, a.ty.element(), b.ty.element()) {
            (Op::Cross, Ty::Point, Ty::Point) | (Op::Cross, SPACE, Ty::Num) | (Op::Cross, Ty::Num, SPACE) => return wrong(format!("Cannot take the cross product of {} and {}.", a.ty.text(), b.ty.text())),
            (Op::Cross, Ty::Thing(Thing::Matrix), _) | (Op::Cross, _, Ty::Thing(Thing::Matrix)) => return wrong(format!("Cannot multiply {} by {}.", a.ty.text(), b.ty.text())),
            (Op::Cross, SPACE, SPACE) | (Op::Cross, ARROW, ARROW) => op,
            (Op::Cross, ..) => Op::Mul,
            _ => op,
        };
        let text = || {
            let (x, y) = (given.0.text(), given.1.text());
            match op {
                Op::Add => format!("Cannot add {x} and {y}."),
                Op::Sub => format!("Cannot subtract {y} from {x}."),
                Op::Mul | Op::Cross | Op::Beside => format!("Cannot multiply {x} by {y}."),
                Op::Div => format!("Cannot divide {x} by {y}."),
                Op::Pow => format!("Cannot raise {x} to {y}."),
                Op::Of => format!("Cannot take a percentage with {x} and {y}."),
            }
        };
        if a.ty == Ty::Empty || b.ty == Ty::Empty {
            let (x, y) = (a.ty.element(), b.ty.element());
            let moves = |t: Ty| matches!(t, Ty::Empty | Ty::Num | Ty::Point | Ty::Polygon | Ty::Thing(Thing::Matrix | Thing::Angle | Thing::Complex | Thing::Space));
            let counts = |t: Ty| matches!(t, Ty::Empty | Ty::Num | Ty::Thing(Thing::Angle | Thing::Complex));
            let fits = match op {
                Op::Add | Op::Sub => moves(x) && moves(y),
                Op::Mul | Op::Cross | Op::Beside | Op::Of => ![x, y].iter().any(|t| matches!(t, Ty::Action | Ty::Thing(Thing::Spread))),
                Op::Div => moves(x) && counts(y),
                Op::Pow => (counts(x) || x == Ty::Thing(Thing::Matrix)) && counts(y),
            };
            return if fits { Ok(self.empty()) } else { wrong(text()) };
        }
        let y = self.each(&[a, b], |s, p| s.one_op(op, p[0], p[1], &text));
        named(y, text)
    }
    fn one_op(&mut self, op: Op, a: C, b: C, text: &dyn Fn() -> String) -> R<C> {
        use Ty::*;
        const MATRIX: Ty = Thing(self::Thing::Matrix);
        let p = &[a, b];
        let s = self;
        Ok(match (op, a.ty, b.ty) {
            (Op::Of, Num, _) => {
                let part = s.num(num::int(100));
                let part = s.bin(Bin::Div, a, part);
                return s.one_op(Op::Beside, part, b, text);
            }
            (Op::Of, Point, Num) => {
                let part = s.num(num::int(100));
                let part = s.bin(Bin::Div, b, part);
                return s.one_op(Op::Beside, a, part, text);
            }
            (_, Num, Num) => s.bin(match op { Op::Add => Bin::Add, Op::Sub => Bin::Sub, Op::Mul | Op::Cross | Op::Beside | Op::Of => Bin::Mul, Op::Div => Bin::Div, Op::Pow => Bin::Pow }, a, b),
            (Op::Add, Point, Point) => s.over(Node::PointAdd(a.id, b.id), Point, p, 2),
            (Op::Sub, Point, Point) => s.over(Node::PointSub(a.id, b.id), Point, p, 2),
            (Op::Mul | Op::Beside, Point, Num) => s.over(Node::PointMul(a.id, b.id), Point, p, 2),
            (Op::Mul | Op::Beside, Num, Point) => s.over(Node::PointMul(b.id, a.id), Point, p, 2),
            (Op::Div, Point, Num) => s.over(Node::PointDiv(a.id, b.id), Point, p, 2),
            (Op::Mul, Point, Point) => s.over(Node::Dot(a.id, b.id), Num, p, 2),
            (Op::Add, SPACE, SPACE) => s.hidden(" s+s", SPACE, p),
            (Op::Sub, SPACE, SPACE) => s.hidden(" s-s", SPACE, p),
            (Op::Mul | Op::Beside, SPACE, Num) => s.hidden(" s*n", SPACE, p),
            (Op::Mul | Op::Beside, Num, SPACE) => s.hidden(" s*n", SPACE, &[b, a]),
            (Op::Div, SPACE, Num) => s.hidden(" s/n", SPACE, p),
            (Op::Mul, SPACE, SPACE) => s.hidden(" s.s", Num, p),
            (Op::Add, VECTOR, Point) if s.g.names.space => return wrong("Cannot add a vector and a point."),
            (Op::Add, Point, VECTOR) if s.g.names.space => return wrong("Cannot add a point and a vector."),
            (Op::Sub, VECTOR, Point) if s.g.names.space => return wrong("Cannot subtract a point from a vector."),
            (Op::Sub, Point, VECTOR) if s.g.names.space => return wrong("Cannot subtract a vector from a point."),
            (Op::Beside, Point, Point) if s.g.names.space => return wrong("Ambiguous multiplication of a point by a point. Try typing: (1, 2) * (2, 1)."),
            (Op::Beside, SPACE, SPACE) if s.g.names.space => return wrong("Ambiguous multiplication of a 3d point by a 3d point. Try typing: (1, 2, 3) cross (2, 1, 0)."),
            (Op::Cross, SPACE, SPACE) => s.hidden(" sxs", SPACE, p),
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
            (Op::Add, _, SPACE) if crate::value::is_solid(a.ty) && a.ty != ARROW => s.hidden(" solid plus", a.ty, p),
            (Op::Add, SPACE, _) if crate::value::is_solid(b.ty) && b.ty != ARROW => s.hidden(" solid plus", b.ty, &[b, a]),
            (Op::Sub, _, SPACE) if crate::value::is_solid(a.ty) && a.ty != ARROW => {
                let b = s.negative(b)?;
                s.hidden(" solid plus", a.ty, &[a, b])
            }
            (Op::Sub, SPACE, _) if crate::value::is_solid(b.ty) && b.ty != ARROW => {
                let b = s.negative(b)?;
                s.hidden(" solid plus", b.ty, &[b, a])
            }
            (Op::Mul | Op::Beside, _, Num) if crate::value::is_solid(a.ty) => s.hidden(" solid times", a.ty, p),
            (Op::Mul | Op::Beside, Num, _) if crate::value::is_solid(b.ty) => s.hidden(" solid times", b.ty, &[b, a]),
            (Op::Div, _, Num) if crate::value::is_solid(a.ty) => {
                let one = s.num(num::ONE);
                let b = s.bin(Bin::Div, one, b);
                s.hidden(" solid times", a.ty, &[a, b])
            }
            (Op::Add, ARROW, ARROW) => s.hidden(" solid v+v", ARROW, p),
            (Op::Sub, ARROW, ARROW) => s.hidden(" solid v-v", ARROW, p),
            (Op::Cross, ARROW, ARROW) => s.hidden(" solid vxv", ARROW, p),
            (Op::Add, VECTOR, VECTOR) if s.g.names.space => s.hidden(" solid flat+flat", VECTOR, p),
            (Op::Sub, VECTOR, VECTOR) if s.g.names.space => s.hidden(" solid flat-flat", VECTOR, p),
            (Op::Mul | Op::Beside, VECTOR, Num) if s.g.names.space => s.hidden(" solid flat times", VECTOR, p),
            (Op::Mul | Op::Beside, Num, VECTOR) if s.g.names.space => s.hidden(" solid flat times", VECTOR, &[b, a]),
            (Op::Div, VECTOR, Num) if s.g.names.space => {
                let one = s.num(num::ONE);
                let b = s.bin(Bin::Div, one, b);
                s.hidden(" solid flat times", VECTOR, &[a, b])
            }
            (Op::Mul, ARROW, ARROW) => s.hidden(" solid dot", Num, p),
            (Op::Add, _, Point) if crate::shapes::is_line(a.ty) || crate::shapes::is_round(a.ty) => s.hidden(" geo plus", a.ty, p),
            (Op::Add, Point, _) if crate::shapes::is_line(b.ty) || crate::shapes::is_round(b.ty) => s.hidden(" geo plus", b.ty, &[b, a]),
            (Op::Sub, _, Point) if crate::shapes::is_line(a.ty) || crate::shapes::is_round(a.ty) => {
                let b = s.negative(b)?;
                s.hidden(" geo plus", a.ty, &[a, b])
            }
            (Op::Mul | Op::Beside, _, Num) if crate::shapes::is_line(a.ty) || crate::shapes::is_round(a.ty) => s.hidden(" geo times", a.ty, p),
            (Op::Mul | Op::Beside, Num, _) if crate::shapes::is_line(b.ty) || crate::shapes::is_round(b.ty) => s.hidden(" geo times", b.ty, &[b, a]),
            (Op::Div, _, Num) if crate::shapes::is_line(a.ty) || crate::shapes::is_round(a.ty) => {
                let one = s.num(num::ONE);
                let b = s.bin(Bin::Div, one, b);
                s.hidden(" geo times", a.ty, &[a, b])
            }
            (Op::Sub, Point, _) if crate::shapes::is_line(b.ty) || crate::shapes::is_round(b.ty) => {
                let b = s.negative(b)?;
                s.hidden(" geo plus", b.ty, &[b, a])
            }
            (Op::Add | Op::Sub, VECTOR, VECTOR) => s.undefined(VECTOR),
            (Op::Mul, VECTOR, VECTOR) => s.hidden(" geo dot", Num, p),
            (Op::Mul | Op::Beside, Polygon, Num) => s.over(Node::PolygonScale(a.id, b.id), Polygon, p, 20),
            (Op::Mul | Op::Beside, Num, Polygon) => s.over(Node::PolygonScale(b.id, a.id), Polygon, p, 20),
            (Op::Div, Polygon, Num) => {
                let one = s.num(num::ONE);
                let b = s.bin(Bin::Div, one, b);
                s.over(Node::PolygonScale(a.id, b.id), Polygon, p, 20)
            }
            (Op::Add, MATRIX, MATRIX) => s.hidden(" m+m", MATRIX, p),
            (Op::Sub, MATRIX, MATRIX) => s.hidden(" m-m", MATRIX, p),
            (Op::Mul | Op::Beside, MATRIX, MATRIX) => s.hidden(" m*m", MATRIX, p),
            (Op::Mul | Op::Beside, MATRIX, Num) => s.hidden(" m*n", MATRIX, p),
            (Op::Mul | Op::Beside, Num, MATRIX) => s.hidden(" m*n", MATRIX, &[b, a]),
            (Op::Div, MATRIX, Num) => s.hidden(" m/n", MATRIX, p),
            (Op::Pow, MATRIX, Num) => s.hidden(" m^n", MATRIX, p),
            (Op::Mul | Op::Beside, MATRIX, Point) => s.hidden(" m*p", Point, p),
            (Op::Mul | Op::Beside, MATRIX, SPACE) => s.hidden(" m*s", SPACE, p),
            (Op::Mul | Op::Beside, MATRIX, Polygon) => s.hidden(" m*g", Polygon, p),
            (Op::Add | Op::Sub, ANGLE, ANGLE) | (Op::Mul | Op::Beside, ANGLE, Num) | (Op::Mul | Op::Beside, Num, ANGLE) | (Op::Div, ANGLE, Num) => {
                let sides = p.map(|q| if q.ty == ANGLE { s.hidden(" degrees", Num, &[q]) } else { q });
                let y = s.one_op(op, sides[0], sides[1], text)?;
                s.hidden(" angle", ANGLE, &[y])
            }
            (_, COMPLEX, Num | COMPLEX | ANGLE) | (_, Num | ANGLE, COMPLEX) => {
                let p = p.map(|q| if q.ty == ANGLE { s.number(q, "").unwrap() } else { q });
                s.complex(match op { Op::Add => "+", Op::Sub => "-", Op::Mul | Op::Cross | Op::Beside | Op::Of => "*", Op::Div => "/", Op::Pow => "^" }, &p)
            }
            (Op::Pow, MATRIX, COMPLEX) => return wrong("A matrix can only be raised to integer powers."),
            (Op::Mul | Op::Beside | Op::Div, COMPLEX, Point | Polygon | MATRIX) | (Op::Mul | Op::Beside | Op::Div, Point | Polygon | MATRIX, COMPLEX) => {
                let p = p.map(|q| if q.ty == COMPLEX { s.number(q, "").unwrap() } else { q });
                return s.one_op(op, p[0], p[1], text);
            }
            _ if [a.ty, b.ty].contains(&COMPLEX) => return misfit(),
            _ if [a.ty, b.ty].iter().any(|t| matches!(*t, MATRIX | ANGLE)) => {
                let (Some(x), Some(y)) = (if matches!(a.ty, MATRIX | ANGLE) { s.number(a, &text()) } else { Some(a) }, if matches!(b.ty, MATRIX | ANGLE) { s.number(b, &text()) } else { Some(b) }) else { return misfit() };
                return s.one_op(op, x, y, text);
            }
            _ => return misfit(),
        })
    }
    fn negative(&mut self, a: C) -> R<C> {
        let a = self.measured(a)?;
        let y = self.each(&[a], |s, p| match p[0].ty {
            Ty::Num => Ok(s.un(Un::Neg, p[0])),
            VECTOR if s.g.names.space => {
                let m = s.num(num::ONE.neg());
                Ok(s.hidden(" solid flat times", VECTOR, &[p[0], m]))
            }
            t if crate::shapes::is_line(t) || crate::shapes::is_round(t) => {
                let m = s.num(num::ONE.neg());
                Ok(s.hidden(" geo times", t, &[p[0], m]))
            }
            t if crate::value::is_solid(t) => {
                let m = s.num(num::ONE.neg());
                Ok(s.hidden(" solid times", t, &[p[0], m]))
            }
            Ty::Point | Ty::Polygon => {
                let m = s.num(num::ONE.neg());
                let n = if p[0].ty == Ty::Point { Node::PointMul(p[0].id, m.id) } else { Node::PolygonScale(p[0].id, m.id) };
                Ok(s.over(n, p[0].ty, p, 2))
            }
            COMPLEX => Ok(s.complex("neg", p)),
            SPACE => {
                let m = s.num(num::ONE.neg());
                Ok(s.hidden(" s*n", SPACE, &[p[0], m]))
            }
            Ty::Thing(Thing::Matrix | Thing::Angle) => {
                let m = s.num(num::ONE.neg());
                s.one_op(Op::Beside, m, p[0], &String::new)
            }
            _ => misfit(),
        });
        named(y, || format!("Cannot negate {}.", a.ty.text()))
    }

    // ---------------------------------------------------------------- conditions

    fn condition(&mut self, a: &Ast) -> R<C> {
        if let Ast::Logic(and, a, b) = a {
            let sides = [self.condition(a)?, self.condition(b)?];
            return self.each(&sides, |s, p| Ok(s.over(if *and { Node::And(p[0].id, p[1].id) } else { Node::Or(p[0].id, p[1].id) }, Ty::Cond, p, 0)));
        }
        if let Ast::Dot(a) = a {
            return self.condition(a);
        }
        if let Ast::Foreign(_, args) = a {
            // contains(shape, point) or contains(shape, x, y)
            let mut parts = args.iter().map(|v| self.expr(v)).collect::<R<Vec<C>>>()?;
            let kinds: Vec<Ty> = parts.iter().map(|p| p.ty.element()).collect();
            if kinds == [Ty::Polygon, Ty::Num, Ty::Num] {
                let p = self.each(&parts[1..], |s, p| Ok(s.over(Node::MakePoint(p[0].id, p[1].id), Ty::Point, p, 1)))?;
                parts.splice(1.., [p]);
            } else if kinds.len() == 3 {
                return wrong("Function 'contains' cannot be applied to these arguments.");
            } else if kinds != [Ty::Polygon, Ty::Point] {
                return wrong("Function 'contains' requires a polygon, then a point or 2 numbers.");
            }
            let k = crate::extra::find(" contains").unwrap();
            return self.each(&parts, |s, p| Ok(s.over(Node::Extra(k, p.iter().map(|q| q.id).collect()), Ty::Cond, p, 40)));
        }
        let Ast::Compare(values, signs) = a else { return wrong("A piecewise expression must have at least one condition.") };
        if signs.contains(&Cmp::Eq) && signs.iter().any(|s| *s != Cmp::Eq) {
            return wrong("Cannot mix inequalities and equations in a chain of comparisons.");
        }
        let mut parts = values.iter().map(|v| self.expr(v)).collect::<R<Vec<C>>>()?;
        for p in &mut parts {
            *p = self.measured(*p)?;
        }
        for two in parts.windows(2) {
            let counts = |c: &C| matches!(c.ty.element(), Ty::Num | Ty::Empty | Ty::Thing(Thing::Angle | Thing::Complex));
            if !counts(&two[0]) || !counts(&two[1]) {
                return wrong(format!("Cannot compare {} to {}.", two[0].ty.text(), two[1].ty.text()));
            }
        }
        // 1+i=1+i is true, but a list with complex numbers has none that are equal to anything
        if parts.len() == 2 && signs[..] == [Cmp::Eq] && parts.iter().any(|p| p.ty == COMPLEX) && parts.iter().all(|p| matches!(p.ty, Ty::Num | COMPLEX)) {
            let k = crate::extra::find(" z=").unwrap();
            return Ok(self.over(Node::Extra(k, parts.iter().map(|q| q.id).collect()), Ty::Cond, &parts, 5));
        }
        self.each(&parts, |s, p| {
            let p = &p.iter().map(|&q| s.number(q, "").unwrap()).collect::<Vec<C>>()[..];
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
        let (mut conditions, mut values) = (vec![], vec![]);
        let mut not_yet = None;
        for (c, _) in cases {
            let (loops, bindings, body) = (self.loops.len(), self.bindings.len(), (self.body, self.outside));
            match self.condition(c) {
                Ok(c) => conditions.push(c),
                // z(n)={z(n-1)>0:1,0} asks itself before there is any answer
                Err(e) if e.text == NOT_YET && !conditions.is_empty() => {
                    self.loops.truncate(loops);
                    self.bindings.truncate(bindings);
                    self.in_place.retain(|k| k.1 < bindings);
                    (self.body, self.outside) = body;
                    not_yet = Some(e);
                }
                Err(e) => return Err(e),
            }
        }
        for v in cases.iter().map(|c| c.1.as_ref()).chain(other.map(Some)) {
            let Some(v) = v else {
                values.push(self.num(num::ONE));
                continue;
            };
            let (loops, bindings, body) = (self.loops.len(), self.bindings.len(), (self.body, self.outside));
            match self.expr(v) {
                Ok(c) => values.push(c),
                // a call of the function that is being compiled, and nothing says yet what kind it gives (Graph::instance)
                Err(e) if e.text == NOT_YET => {
                    self.loops.truncate(loops);
                    self.bindings.truncate(bindings);
                    self.in_place.retain(|k| k.1 < bindings);
                    (self.body, self.outside) = body;
                    not_yet = Some(e);
                }
                // for a list of conditions it is asked again, one after the other
                Err(e) if e.text.starts_with(OTHER_KIND) && conditions.iter().any(|c| c.ty.is_list()) => return wrong(PER_ELEMENT),
                Err(e) => return Err(e),
            }
        }
        if let Some(e) = not_yet {
            // only the kind matters in this round
            if conditions.iter().any(|c| c.ty.is_list()) {
                return wrong(PER_ELEMENT);
            }
            if values.is_empty() && other.is_none() {
                return Ok(self.undefined(Ty::Num));
            }
            let Some(first) = values.iter().find(|v| v.ty.element() != Ty::Empty).or(values.first()) else { return Err(e) };
            let list = values.iter().any(|v| v.ty.is_list());
            let ty = if list { first.ty.list() } else { first.ty };
            return Ok(self.undefined(ty));
        }
        if values.iter().any(|v| matches!(v.ty, Ty::Cond | Ty::Conds)) {
            return wrong("Cannot use an inequality here.");
        }
        values = self.alike(values)?;
        // angles stay angles only among themselves
        if values.iter().any(|v| v.ty.element() == ANGLE || crate::shapes::is_corner(v.ty.element())) && values.iter().any(|v| v.ty.element() == Ty::Num) {
            values = values.into_iter().map(|v| self.numbers(v)).collect();
        }
        if let (Some(k), true) = (values.iter().find(|v| v.ty == Ty::Action), values.iter().any(|v| v.ty == Ty::Empty)) {
            return wrong(format!("Cannot use {} and {} as the branches in a piecewise. Every branch must have the same type.", k.ty.text(), Ty::Empty.text()));
        }
        let mut kind: Option<Ty> = None;
        for v in &values {
            if v.ty.element() == Ty::Empty {
                continue;
            }
            match kind {
                Some(k) if k.element() != v.ty.element() => return wrong(format!("Cannot use {} and {} as the branches in a piecewise. Every branch must have the same type.", k.text(), v.ty.text())),
                Some(_) => {}
                None => kind = Some(v.ty),
            }
        }
        let Some(kind) = kind.map(Ty::element) else { return Ok(self.empty()) };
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
            return wrong(format!("You can't use '{}' in this context.", self.g.shown_name(n)));
        }
        for b in self.bindings.iter().rev() {
            if b.name == n && (b.reaches || b.body == self.body) {
                return Ok(b.c);
            }
        }
        self.global(n)
    }

    /// the innermost `with` / `for` that replaces something definition n hangs on
    fn replaced(&mut self, n: Name) -> Option<usize> {
        self.replaced_but(n, &[])
    }
    /// `own`: parameters of n, which reach what it reads themselves if nothing else has their name
    fn replaced_but(&mut self, n: Name, own: &[Name]) -> Option<usize> {
        for i in (0..self.bindings.len()).rev() {
            let Binding { name, reaches, .. } = self.bindings[i];
            if reaches && !(own.contains(&name) && self.g.is_free(name)) && self.g.hangs_on(n, name) {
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
                return wrong(format!("'{}' is a function. Try using parentheses.", self.g.shown_name(n)));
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
        let before = (std::mem::replace(&mut self.body, self.bodies), std::mem::replace(&mut self.outside, self.loops.len()));
        let y = f(self);
        (self.body, self.outside) = before;
        y
    }

    fn call(&mut self, f: Name, args: &[Ast]) -> R<C> {
        let (ast, params) = self.g.formula(f)?;
        let params = params.unwrap_or_default();
        let name = self.g.shown_name(f);
        let mut values = args.iter().map(|a| self.expr(a)).collect::<R<Vec<C>>>()?;
        if values.len() != params.len() {
            return wrong(crate::complain::own_function(&name, params.len(), values.len()));
        }
        if values.iter().any(|v| matches!(v.ty, Ty::Cond | Ty::Conds)) {
            return wrong("Cannot use an inequality here.");
        }
        let mut names = vec![];
        let replaced = self.replaced_but(f, &params).is_some();
        if replaced && self.g.calls_itself(f) {
            // it can't be written out here: what is replaced goes along as further values
            for i in (0..self.bindings.len()).rev() {
                let Binding { name, c, reaches, .. } = self.bindings[i];
                if reaches && !(params.contains(&name) && self.g.is_free(name)) && !names.contains(&name) && self.g.hangs_on(f, name) {
                    names.push(name);
                    values.push(c);
                }
            }
        } else if replaced {
            for v in &mut values {
                *v = self.lazy(*v);
            }
            let from = self.bindings.len();
            return self.inside(|s| {
                for (&name, &c) in params.iter().zip(&values) {
                    let reaches = s.g.is_free(name);
                    s.bindings.push(Binding { name, c, body: s.body, reaches, param: true });
                }
                let y = s.expr(&ast);
                s.bindings.drain(from..);
                s.in_place.retain(|k| k.1 < from);
                y
            });
        }
        let mut kinds: Vec<Ty> = values.iter().map(|v| v.ty).collect();
        // it calls itself with a list where it has a number: that is one call for each
        if let Some(own) = self.g.open_with(f, &names) {
            let lists: Vec<usize> = (0..kinds.len()).filter(|&i| own[i] == Ty::Num && matches!(kinds[i], Ty::Nums | Ty::Empty)).collect();
            if !lists.is_empty() {
                lists.iter().for_each(|&i| kinds[i] = Ty::Num);
                let (code, ty) = self.g.instance(f, &params, &kinds, &names)?;
                if ty.is_list() {
                    return wrong(PER_ELEMENT);
                }
                for (k, v) in values.iter_mut().enumerate() {
                    if !lists.contains(&k) {
                        *v = self.lazy(*v);
                    }
                }
                let parts: Vec<C> = lists.iter().map(|&i| values[i]).collect();
                return self.each(&parts, |s, p| {
                    let mut all = values.clone();
                    lists.iter().zip(p).for_each(|(&i, &c)| all[i] = c);
                    Ok(s.over(Node::Call(code, all.iter().map(|v| v.id).collect()), ty, &all, 30))
                });
            }
        }
        let (code, ty) = match self.g.instance(f, &params, &kinds, &names) {
            Err(e) if e.text == PER_ELEMENT => {
                let mut why = e;
                for i in (0..kinds.len()).filter(|&i| kinds[i].is_list()) {
                    let mut one = kinds.clone();
                    one[i] = one[i].element();
                    let (code, ty) = match self.g.instance(f, &params, &one, &names) {
                        Ok(done) => done,
                        Err(e) => {
                            if e.text.starts_with(OTHER_KIND) { why = e } else if e.text == no_use(&name, &one) { why.text = no_use(&name, &kinds) }
                            continue;
                        }
                    };
                    if ty.is_list() || ty == Ty::Empty {
                        continue;
                    }
                    for (k, v) in values.iter_mut().enumerate() {
                        if k != i {
                            *v = self.lazy(*v);
                        }
                    }
                    return self.each(&values[i..i + 1], |s, p| {
                        let mut all = values.clone();
                        all[i] = p[0];
                        Ok(s.over(Node::Call(code, all.iter().map(|v| v.id).collect()), ty, &all, 30))
                    });
                }
                return Err(why);
            }
            done => done?,
        };
        // it draws, and only ever takes the elements of a list one by one: one call for each of them, with its own numbers
        if self.g.by_params && kinds.iter().any(|k| k.is_list() || *k == Ty::Empty) && self.g.draws(code) {
            let lists: Vec<usize> = (0..args.len()).filter(|&i| (kinds[i].is_list() || kinds[i] == Ty::Empty) && self.g.by_elements(code, i as u32, &mut vec![]).is_some()).collect();
            let mut one = kinds.clone();
            lists.iter().for_each(|&i| one[i] = if one[i] == Ty::Empty { Ty::Num } else { one[i].element() });
            if let (false, Ok((code, ty))) = (lists.is_empty(), self.g.instance(f, &params, &one, &names)) {
                if !ty.is_list() && ty != Ty::Empty {
                    for (k, v) in values.iter_mut().enumerate() {
                        if !lists.contains(&k) {
                            *v = self.lazy(*v);
                        }
                    }
                    let parts: Vec<C> = lists.iter().map(|&i| values[i]).collect();
                    return self.each(&parts, |s, p| {
                        let mut all = values.clone();
                        lists.iter().zip(p).for_each(|(&i, &c)| all[i] = c);
                        Ok(s.over(Node::Call(code, all.iter().map(|v| v.id).collect()), ty, &all, 30))
                    });
                }
            }
        }
        // (f(n-1).x and f(n-1).y are one call, if it draws nothing)
        let alone = self.loops.is_empty() && kinds.iter().chain([&ty]).all(|k| matches!(k, Ty::Num | Ty::Point | Ty::Thing(Thing::Space)) || crate::run::is_row(*k)) && self.g.calls_itself(f) && !self.g.draws_itself(f);
        if alone {
            let known = self.calls.iter().position(|k| k.code == code && k.values.len() == values.len() && k.values.iter().zip(&values).all(|(a, b)| self.same(a.id, b.id)));
            if let Some(k) = known {
                self.calls[k].again = true;
                return Ok(self.calls[k].c);
            }
        }
        let c = self.over(Node::Call(code, values.iter().map(|v| v.id).collect()), ty, &values, 30);
        if !alone {
            return Ok(c);
        }
        // (it costs as much as before: what is made of it is kept as well)
        let c = C { cost: c.cost, ..self.lazy(c) };
        self.calls.push(Called { code, values, c, again: false, kept: false });
        Ok(c)
    }
    /// do two nodes outside of loops give the same? (false: perhaps)
    fn same(&self, a: Id, b: Id) -> bool {
        if a == b { return true }
        let all = |a: &[Id], b: &[Id]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| self.same(*a, *b));
        match (&self.nodes[a as usize], &self.nodes[b as usize]) {
            (Node::Num(a), Node::Num(b)) => a.n.to_bits() == b.n.to_bits() && a.d.to_bits() == b.d.to_bits(),
            (Node::Slot(a), Node::Slot(b)) | (Node::Lazy(a, _), Node::Lazy(b, _)) | (Node::Global(a), Node::Global(b)) => a == b,
            (Node::Un(p, a), Node::Un(q, b)) => p == q && self.same(*a, *b),
            (Node::Bin(p, a, c), Node::Bin(q, b, d)) => p == q && all(&[*a, *c], &[*b, *d]),
            (Node::X(a), Node::X(b)) | (Node::Y(a), Node::Y(b)) => self.same(*a, *b),
            (Node::MakePoint(a, c), Node::MakePoint(b, d)) | (Node::PointAdd(a, c), Node::PointAdd(b, d)) | (Node::PointSub(a, c), Node::PointSub(b, d))
                | (Node::PointMul(a, c), Node::PointMul(b, d)) | (Node::PointDiv(a, c), Node::PointDiv(b, d)) => all(&[*a, *c], &[*b, *d]),
            _ => false,
        }
    }

    // ---------------------------------------------------------------- for, with

    fn with(&mut self, body: &Ast, binds: &[(Name, Ast)]) -> R<C> {
        let mut found = vec![];
        for (i, (n, v)) in binds.iter().enumerate() {
            if binds[..i].iter().any(|b| b.0 == *n) {
                return wrong(format!("A 'with' expression cannot make multiple substitutions for '{}'.", self.g.shown_name(*n)));
            }
            if self.bindings.iter().any(|b| b.param && b.name == *n && b.body == self.body) {
                return wrong(format!("Substituting for variable '{}' is not allowed because it is locally defined.", self.g.shown_name(*n)));
            }
            let c = self.expr(v)?;
            found.push((*n, self.lazy(c)));
        }
        let from = self.bindings.len();
        self.bindings.extend(found.into_iter().map(|(name, c)| Binding { name, c, body: self.body, reaches: true, param: false }));
        let y = self.expr(body);
        self.bindings.drain(from..);
        self.in_place.retain(|k| k.1 < from);
        y
    }

    fn for_loop(&mut self, body: &Ast, binds: &[(Name, Ast)]) -> R<C> {
        let mut lists = vec![];
        for (i, (n, v)) in binds.iter().enumerate() {
            if self.bindings.iter().any(|b| b.name == *n && !b.param) || self.defining.contains(n) || binds[..i].iter().any(|b| b.0 == *n) {
                return wrong(format!("You can't define '{}' more than once on the right-hand side of 'for'.", self.g.shown_name(*n)));
            }
            let before = self.defining.len();
            self.defining.extend(binds.iter().map(|b| b.0));
            let c = self.expr(v);
            self.defining.truncate(before);
            let c = c?;
            if !c.ty.is_list() && c.ty != Ty::Empty || c.ty == Ty::Conds {
                let name = self.g.shown_name(*n);
                return wrong(format!("A definition on the right-hand side of 'for' must be a list, but {name} is {}. Try {name}=[{}].", c.ty.text(), crate::print::plain(v, &self.g.names)));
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
            self.bindings.push(Binding { name, c: v, body: self.body, reaches: true, param: false });
        }
        let y = self.expr(body);
        self.bindings.drain(from..);
        self.in_place.retain(|k| k.1 < from);
        let l = self.loops.pop().unwrap();
        let y = y?;
        if y.ty == Ty::Empty || y.ty.is_list() || matches!(y.ty, Ty::Action | Ty::Cond) {
            return wrong(format!("Cannot store {} in a list.", y.ty.text()));
        }
        let free = lists.iter().fold(y.free & !(bit & !OVERFLOW), |f, c| f | c.1.free);
        Ok(self.node(Node::For(For { vars, lazy: l.lazy, body: y.id, abreast: Default::default() }.into()), y.ty.list(), free, y.cost.saturating_mul(8).saturating_add(20)))
    }

    /// \sum, \prod, \int. Its variable replaces a name like `with` does, also in what the body reads.
    fn big(&mut self, kind: Big, body: &Ast, v: &(Name, Ast, Ast)) -> R<C> {
        let what = match kind { Big::Sum => "sum", Big::Product => "product", Big::Integral => "integral" };
        if self.bindings.iter().any(|b| b.name == v.0 && (!b.param || b.body == self.body)) {
            return wrong(format!("You can't use '{}' as an {} because it's already defined.", self.g.shown_name(v.0), if kind == Big::Integral { "integration variable" } else { "index" }));
        }
        let ends = [self.expr(&v.1)?, self.expr(&v.2)?];
        for (e, side) in ends.iter().zip(["Lower", "Upper"]) {
            if !matches!(e.ty.element(), Ty::Num | Ty::Empty | Ty::Thing(Thing::Angle | Thing::Matrix | Thing::Complex)) {
                return wrong(format!("{side} bound of {} {what} cannot be {}.", if kind == Big::Integral { "an" } else { "a" }, e.ty.element().text()));
            }
        }
        let ends = ends.map(|e| self.numbers(e));
        if ends.iter().any(|e| e.ty == Ty::Empty) {
            return Ok(self.node(Node::Val(Val::Nums(Row::new(vec![]))), Ty::Nums, 0, 0));
        }
        self.each(&ends, |s, ends| {
            s.loop_count += 1;
            let bit = if s.loop_count < 127 { 1u128 << s.loop_count } else { OVERFLOW };
            s.loops.push(Loop { bit, lazy: vec![] });
            let from = s.bindings.len();
            let slot = s.slot();
            let c = s.node(Node::Slot(slot), Ty::Num, bit, 0);
            s.bindings.push(Binding { name: v.0, c, body: s.body, reaches: true, param: false });
            let y = s.expr(body);
            s.bindings.drain(from..);
            s.in_place.retain(|k| k.1 < from);
            let l = s.loops.pop().unwrap();
            let mut y = y?;
            if y.ty == Ty::Empty && kind == Big::Integral {
                return Ok(s.empty());
            }
            if y.ty == Ty::Empty {
                return Ok(s.node(Node::Val(Val::Nums(Row::new(vec![]))), Ty::Nums, 0, 0));
            }
            let angle = y.ty.element() == Ty::Thing(Thing::Angle);
            if angle && kind != Big::Sum {
                y = s.numbers(y);
            }
            let fits = match y.ty.element() {
                Ty::Num | Ty::Thing(Thing::Matrix) => true,
                Ty::Point | SPACE => kind != Big::Product,
                Ty::Thing(Thing::Angle | Thing::Complex) => true,
                _ => false,
            };
            if !fits {
                return wrong(format!("Cannot take the {what} of {}.", if kind == Big::Integral { y.ty } else { y.ty.element() }.text()));
            }
            let free = ends[0].free | ends[1].free | y.free & !(bit & !OVERFLOW);
            let y = s.node(Node::Big(Run { kind, name: s.g.shown_name(v.0).into(), slot, from: ends[0].id, to: ends[1].id, lazy: l.lazy, body: y.id, still: y.free & bit == 0, abreast: Default::default() }.into()), y.ty, free, y.cost.saturating_mul(8).saturating_add(20));
            if angle && kind == Big::Integral && s.g.degrees {
                return s.each(&[y], |s, p| Ok(s.hidden(" angle", Ty::Thing(Thing::Angle), p)));
            }
            Ok(y)
        })
    }

    /// a function of extra.rs: single values element by element, some lists as a whole
    fn extra(&mut self, k: usize, args: &[Ast]) -> R<C> {
        let (dot, alias) = (std::mem::take(&mut self.dot), self.alias.take());
        let mut p = args.iter().map(|a| self.expr(a)).collect::<R<Vec<C>>>()?;
        let mut kinds: Vec<Ty> = p.iter().map(|q| q.ty).collect();
        let mut name = crate::extra::ALL[k].name;
        if name == "ttest" && (kinds == [Ty::Num] || kinds == [Ty::Num, Ty::Num]) {
            if let Some(c) = self.inferred(args) {
                if p.len() == 1 {
                    return Ok(c);
                }
                (p[0], kinds[0], name) = (c, c.ty, "null");
            }
        }
        if name == " grid" && p[0].ty != Ty::Nums {
            return wrong(if p[0].ty == Ty::Empty { "Empty matrices are not allowed.".to_string() } else { format!("Cannot use {} as an element of a matrix.", p[0].ty.element().text()) });
        }
        if dot && matches!(name, "conj" | "arg") {
            return wrong(format!("Function '{name}' cannot be called with dot notation."));
        }
        if dot && (!crate::complain::goes_with_a_dot(name) || crate::complain::cannot_have_dots(kinds[0]) || name == "mad" && matches!(kinds[0], Ty::Nums | Ty::Empty)) && !matches!(name, "p" | "pointDot" | "pointDet" | "pointPerp" | "real" | "imag") {
            return wrong(complain(alias.unwrap_or(name), &kinds, dot));
        }
        if name == "discretedist" && kinds.contains(&Ty::Empty) || matches!(name, "rows" | "columns") && kinds == [Ty::Empty] {
            return wrong(complain(alias.unwrap_or(name), &kinds, dot));
        }
        if matches!(name, "real" | "imag" | "conj" | "arg") && !self.g.names.complex {
            return wrong(complain(alias.unwrap_or(name), &kinds, dot));
        }
        if self.g.names.complex {
            const WIDE: [&str; 7] = ["arccosh", "arctanh", "arcsec", "arccsc", "arcsech", "arccoth", "logbase"];
            let any = kinds.iter().any(|k| k.element() == COMPLEX);
            let known = if name == "logbase" { "log2" } else { name };
            if p.len() == 1 && (any || WIDE.contains(&name) && kinds[0].element() == Ty::Num) && crate::extra::find(&format!(" z{known}")).is_some() {
                return self.each(&p, |s, p| Ok(s.complex(known, p)));
            }
            if name == "nthroot" && p.len() == 2 && kinds.iter().all(|k| matches!(k.element(), Ty::Num | COMPLEX)) {
                return self.each(&p, |s, p| {
                    let one = s.num(num::ONE);
                    let part = s.complex("/", &[one, p[1]]);
                    Ok(s.complex("^", &[p[0], part]))
                });
            }
            if any && matches!(name, "cov" | "covp" | "corr") {
                p = self.alike(p)?;
            }
        }
        match self.overload(name, &p)? {
            Some(y) if self.g.degrees && matches!(name, "arcsec" | "arccsc" | "arccot") => self.turned(y),
            Some(y) => Ok(y),
            // nothing given is no mistake
            None if !dot && kinds == [Ty::Empty] && matches!(name, "okhsv" | "oklab" | "oklch") => Ok(self.empty()),
            None => wrong(complain(alias.unwrap_or(name), &kinds, dot)),
        }
    }
    /// the first function of this name in extra.rs that takes these; None if there is none
    fn overload(&mut self, name: &str, given: &[C]) -> R<Option<C>> {
        if given.iter().any(|q| q.ty == COMPLEX.list()) {
            if let Some(k) = crate::extra::ALL.iter().position(|e| e.name == name && e.takes.starts_with('Z')) {
                return self.fitted(k, given.to_vec(), name);
            }
        }
        for k in 0..crate::extra::ALL.len() {
            if crate::extra::ALL[k].name == name {
                if let Some(y) = self.fitted(k, given.to_vec(), name)? {
                    return Ok(Some(y));
                }
            }
        }
        Ok(None)
    }
    fn fitted(&mut self, k: usize, mut p: Vec<C>, name: &str) -> R<Option<C>> {
        let e = &crate::extra::ALL[k];
        let takes = e.takes.trim_end_matches('*').as_bytes();
        let counts = |t: Ty| matches!(t, Ty::Num | Ty::Thing(Thing::Angle | Thing::Complex));
        if e.takes.ends_with('*') && !p.is_empty() && (p.len() > 1 || !p[0].ty.is_list()) && p.iter().all(|q| counts(q.ty.element())) {
            // several numbers; a list among them: once for each of its elements
            let all: Vec<C> = p.iter().map(|&q| self.numbers(q)).collect();
            let gives = e.gives.unwrap_or(Ty::Num);
            return self.each(&all, |s, p| {
                let l = s.over(Node::MakeList(p.iter().map(|q| q.id).collect()), Ty::Nums, p, 8);
                Ok(s.over(Node::Extra(k, Box::new([l.id])), gives, &[l], 40))
            }).map(Some);
        }
        if p.len() < e.least || p.len() > takes.len() {
            return Ok(None);
        }
        for (q, t) in p.iter_mut().zip(takes) {
            if crate::extra::fits(*t, name, q.ty) {
                continue;
            }
            if matches!(name, "okhsv" | "oklch") && q.ty.element() == Ty::Thing(Thing::Angle) {
                *q = self.in_degrees(*q)?;
                continue;
            }
            // an angle or a matrix of one element where a number is wanted
            if *t == b'n' && matches!(q.ty.element(), Ty::Thing(Thing::Angle | Thing::Complex | Thing::Corner | Thing::Turning)) || *t == b'L' && matches!(q.ty, Ty::Things(Thing::Angle | Thing::Complex)) {
                *q = self.numbers(*q);
                continue;
            }
            return Ok(None);
        }
        let mut kept = 0;
        for (q, t) in p.iter_mut().zip(takes) {
            if t.is_ascii_uppercase() {
                *q = self.lazy(*q);
                kept |= q.free;
            }
        }
        let gives = match e.gives {
            Some(ty) => ty,
            None if name == "null" => {
                let t = matches!(p[0].ty.element(), Ty::Thing(Thing::MeanT | Thing::MeansT | Thing::SlopeT));
                Ty::Thing(if t { Thing::TTest } else { Thing::ZTest })
            }
            None if name.starts_with(" geo") => p[0].ty.element(),
            None => p[0].ty,
        };
        let singles: Vec<usize> = (0..p.len()).filter(|&i| !takes[i].is_ascii_uppercase()).collect();
        if gives.is_list() && singles.iter().any(|&i| p[i].ty.is_list()) {
            return Ok(None);
        }
        let elements: Vec<C> = singles.iter().map(|&i| p[i]).collect();
        let mut y = self.each(&elements, |s, elements| {
            let mut all = p.clone();
            for (&i, &c) in singles.iter().zip(elements) {
                all[i] = c;
            }
            Ok(s.over(Node::Extra(k, all.iter().map(|q| q.id).collect()), gives, &all, 40))
        })?;
        y.free |= kept;
        Ok(Some(y))
    }

    // ---------------------------------------------------------------- lists

    /// [1,3...9,11] goes on as it began: [1,3...11]
    fn longer_range(&mut self, items: &[Ast]) -> R<Option<Vec<Ast>>> {
        let Some(i) = items.iter().position(|x| matches!(x, Ast::Range(..))) else { return Ok(None) };
        let (Ast::Range(Some(from), Some(to)), after @ [_, ..]) = (&items[i], &items[i + 1..]) else { return Ok(None) };
        if after.iter().any(|x| matches!(x, Ast::Range(..))) {
            return Ok(None);
        }
        let mut all = vec![];
        for x in items[..i].iter().chain([&**from, &**to]).chain(after) {
            let c = self.expr(x)?;
            if !storable(c.ty) {
                return wrong(format!("Cannot store {} in a list.", c.ty.text()));
            }
            if c.ty != Ty::Num {
                return wrong("All elements of a list must have the same type.");
            }
            all.push(self.constant(c).map(|n| n.v()));
        }
        let Some(k) = all.into_iter().collect::<Option<Vec<f64>>>() else { return Ok(None) };
        let step = if i > 0 { k[1] - k[0] } else if k[1] < k[0] || k[1] == k[0] && k[2] < k[1] { -1.0 } else { 1.0 };
        if k[i + 1..].windows(2).any(|w| w[1] - w[0] != step) {
            return Ok(None);
        }
        let mut l = items[..i].to_vec();
        l.push(Ast::Range(Some(from.clone()), Some(after.last().unwrap().clone().into())));
        Ok(Some(l))
    }

    fn list(&mut self, items: &[Ast]) -> R<C> {
        // [... for 0<a<1] is one curve
        if items.is_empty() {
            return Ok(self.empty());
        }
        if let [first @ .., Ast::Range(a, Some(b))] = items {
            let mut parts = vec![];
            for x in first {
                parts.push(self.expr(x)?);
            }
            let Some(a) = a else { return wrong(if first.is_empty() { "Range must have an upper and lower bound." } else { "Ranges must be arithmetic sequences." }) };
            parts.push(self.expr(a)?);
            let to = self.expr(b)?;
            if let Some(p) = parts.iter().chain([&to]).find(|p| !storable(p.ty)) {
                return wrong(format!("Cannot store {} in a list.", p.ty.text()));
            }
            // what a matrix does here is found out when it is worked out
            if let Some(&m) = parts.iter().chain([&to]).find(|p| p.ty == Ty::Thing(Thing::Matrix)) {
                if parts.iter().chain([&to]).any(|p| !matches!(p.ty, Ty::Num | Ty::Thing(Thing::Angle | Thing::Matrix))) {
                    let m = self.number(m, "").unwrap();
                    return Ok(self.over(Node::Range(m.id, None, m.id), Ty::Nums, &[m], 20));
                }
            }
            let mut to = to;
            for p in parts.iter_mut().chain([&mut to]) {
                match self.number(*p, "") {
                    Some(n) => *p = n,
                    None => return wrong("Ranges must be arithmetic sequences."),
                }
            }
            if parts.len() > 2 {
                let k: Option<Vec<Num>> = parts.iter().map(|&p| self.constant(p)).collect();
                match k {
                    Some(k) if k.windows(3).all(|w| w[1].sub(w[0]) == w[2].sub(w[1])) => {}
                    Some(_) => return wrong("Ranges must be arithmetic sequences."),
                    None => {
                        let first = self.over(Node::MakeList(parts.iter().map(|p| p.id).collect()), Ty::Nums, &parts, 8);
                        let k = crate::extra::find(" steps").unwrap();
                        return Ok(self.over(Node::Extra(k, Box::new([first.id, to.id])), Ty::Nums, &[first, to], 40));
                    }
                }
            }
            let second = if parts.len() > 1 { Some(parts[1].id) } else { None };
            let from = parts[0].id;
            parts.push(to);
            return Ok(self.over(Node::Range(from, second, to.id), Ty::Nums, &parts, 20));
        }
        if let Some(l) = self.longer_range(items)? {
            return self.list(&l);
        }
        if items.iter().filter(|x| matches!(x, Ast::Range(..))).count() > 1 {
            return wrong("Sorry, I don't understand the way that '...' is used here.");
        }
        if let [.., Ast::Range(..)] = items {
            return wrong("Range must have an upper and lower bound.");
        }
        if items.iter().any(|x| matches!(x, Ast::Range(..))) {
            return wrong("Ranges must be arithmetic sequences.");
        }
        if let [Ast::For(body, binds)] = items {
            return self.for_loop(body, binds);
        }
        let mut parts = items.iter().map(|x| self.expr(x)).collect::<R<Vec<C>>>()?;
        if parts.iter().all(|p| matches!(p.ty, Ty::Num | COMPLEX)) {
            parts = self.alike(parts)?;
        }
        if let Some(p) = parts.iter().find(|p| !storable(p.ty)) {
            fn literal(a: &Ast) -> bool {
                match a {
                    Ast::Num(_) => true,
                    Ast::Neg(a) => literal(a),
                    Ast::List(l) | Ast::Group(l) => l.iter().all(literal),
                    Ast::Matrix(rows) => rows.iter().flatten().all(literal),
                    _ => false,
                }
            }
            if items.iter().all(literal) && matches!(parts[0].ty, Ty::Num | Ty::Point | Ty::Thing(Thing::Matrix | Thing::Space)) && matches!(p.ty, Ty::Nums | Ty::Points) {
                return wrong("All elements of a list must have the same type.");
            }
            return wrong(format!("Cannot store {} in a list.", p.ty.text()));
        }
        if parts.iter().any(|p| p.ty != parts[0].ty) && parts.iter().all(|p| matches!(p.ty, Ty::Num | ANGLE | Ty::Thing(Thing::Corner | Thing::Turning))) && parts.iter().any(|p| p.ty == Ty::Num) {
            parts = parts.into_iter().map(|p| self.numbers(p)).collect();
        }
        let ty = parts[0].ty;
        if parts.iter().any(|p| p.ty != ty) {
            return wrong("All elements of a list must have the same type.");
        }
        if ty == Ty::Num {
            let k: Option<Vec<Num>> = parts.iter().map(|&p| self.constant(p)).collect();
            if let Some(k) = k {
                return Ok(self.node(Node::Val(Val::Nums(Row::new(k))), Ty::Nums, 0, 1));
            }
        }
        Ok(self.over(Node::MakeList(parts.iter().map(|p| p.id).collect()), ty.list(), &parts, 8))
    }

    fn index(&mut self, list: &Ast, index: &[Ast]) -> R<C> {
        let l = self.expr(list)?;
        let test = |a: &Ast| matches!(a, Ast::Compare(..) | Ast::Logic(..) | Ast::Foreign(..)) || matches!(a, Ast::Dot(a) if matches!(**a, Ast::Foreign(..)));
        if !l.ty.is_list() && l.ty != Ty::Empty || l.ty == Ty::Conds {
            let by = match index {
                [c @ (Ast::Compare(..) | Ast::Logic(..))] => {
                    self.condition(c)?;
                    "a true/false value"
                }
                [Ast::Range(Some(_), Some(_))] => "a list of numbers",
                [Ast::Range(..)] => "a number",
                [one] => self.expr(one)?.ty.text(),
                [] => return wrong("Square brackets cannot be empty."),
                [.., Ast::Range(_, None)] => "a number",
                _ => {
                    self.list(index)?;
                    "a list of numbers"
                }
            };
            return wrong(format!("Cannot index {} with {by}.", l.ty.text()));
        }
        if let Some(longer) = self.longer_range(index)? {
            return self.index(list, &longer);
        }
        match index {
            [Ast::Range(None, None)] => return Ok(l),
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
                if parts.iter().any(|p| p.ty != Ty::Num) {
                    return wrong("Ranges must be arithmetic sequences.");
                }
                if parts.len() > 2 {
                    let first = self.over(Node::MakeList(parts.iter().map(|p| p.id).collect()), Ty::Nums, &parts, 8);
                    let k = crate::extra::find(" steps").unwrap();
                    let range = self.over(Node::Extra(k, Box::new([first.id, length.id])), Ty::Nums, &[first, length], 40);
                    return self.pick(l, range);
                }
                let range = self.over(Node::Range(parts[0].id, Some(parts[1].id), length.id), Ty::Nums, &[parts[0], parts[1], length], 20);
                return self.pick(l, range);
            }
            [c] if test(c) => {
                let c = self.condition(c)?;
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
                return Ok(self.node(Node::Filter(Map { sources, body: cond, abreast: Default::default() }.into(), slot), l.ty, free, l.cost + cost + 20));
            }
            [] => return wrong("Square brackets cannot be empty."),
            [_, _, ..] if index.iter().any(|x| matches!(x, Ast::List(_))) => return wrong("All elements of a list must have the same type."),
            _ => {}
        }
        let i = if index.len() == 1 && !matches!(index[0], Ast::Range(..)) { self.expr(&index[0])? } else { self.list(index)? };
        self.pick(l, i)
    }
    fn pick(&mut self, l: C, i: C) -> R<C> {
        let i = if matches!(i.ty.element(), Ty::Thing(Thing::Angle | Thing::Complex | Thing::Corner | Thing::Turning)) { self.numbers(i) } else { i };
        if !matches!(i.ty, Ty::Num | Ty::Nums | Ty::Empty) {
            return wrong(format!("Cannot index {} with {}.", l.ty.text(), i.ty.text()));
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
    /// M[rows;columns]
    fn cell(&mut self, matrix: &Ast, rows: &[Ast], columns: &[Ast]) -> R<C> {
        let m = self.expr(matrix)?;
        if m.ty == Ty::Empty {
            return Ok(m);
        }
        if m.ty.element() != Ty::Thing(Thing::Matrix) {
            return wrong(format!("Cannot index {} with ';'.", m.ty.text()));
        }
        let mut side = |at: &[Ast], of: &str| -> R<C> {
            let mut closed = at.to_vec();
            if let ([.., Ast::Range(Some(_), to @ None)], false, Some(k)) = (&mut closed[..], m.ty.is_list(), crate::extra::find(of)) {
                // 2...: to the last one
                *to = Some(Ast::Fn(Fun::Length, vec![Ast::Extra(k, vec![matrix.clone()])], 0).into());
                let l = self.list(&closed)?;
                return Ok(l);
            }
            Ok(match at {
                [] => self.node(Node::Val(Val::Nums(Row::new(vec![num::float(f64::INFINITY)]))), Ty::Nums, 0, 0),
                [one] if !matches!(one, Ast::Range(..)) => self.expr(one)?,
                [Ast::Range(Some(from), None)] => {
                    let (from, end) = (self.expr(from)?, self.num(num::float(f64::INFINITY)));
                    if from.ty != Ty::Num {
                        return wrong("Ranges must be arithmetic sequences.");
                    }
                    self.over(Node::MakeList(Box::new([from.id, end.id])), Ty::Nums, &[from, end], 8)
                }
                _ => self.list(at)?,
            })
        };
        let (r, c) = (side(rows, "rows")?, side(columns, "columns")?);
        let plain = |t: Ty| matches!(t, Ty::Num | Ty::Nums | Ty::Empty);
        if !plain(r.ty) || !plain(c.ty) {
            return wrong(format!("Cannot index {} with {} and {}.", m.ty.text(), r.ty.text(), c.ty.text()));
        }
        if r.ty == Ty::Num && c.ty == Ty::Num {
            return self.each(&[m, r, c], |s, p| Ok(s.hidden(" cell", Ty::Num, p)));
        }
        let mut wide = |q: C| if q.ty == Ty::Num { self.over(Node::MakeList(Box::new([q.id])), Ty::Nums, &[q], 8) } else { q };
        let (r, c) = (wide(r), wide(c));
        let (r, c) = (self.lazy(r), self.lazy(c));
        let mut y = self.each(&[m], |s, p| Ok(s.hidden(" part", Ty::Thing(Thing::Matrix), &[p[0], r, c])))?;
        y.free |= r.free | c.free;
        Ok(y)
    }
    fn matrix(&mut self, rows: &[Vec<Ast>]) -> R<C> {
        let wide = rows[0].len();
        let mut parts = vec![];
        for a in rows.iter().flatten() {
            let c = self.expr(a)?;
            let c = if matches!(c.ty.element(), Ty::Thing(Thing::Angle | Thing::Complex)) { self.numbers(c) } else { c };
            if !matches!(c.ty.element(), Ty::Num | Ty::Empty | Ty::Thing(Thing::Matrix)) {
                return wrong(format!("Cannot use {} as an element of a matrix.", c.ty.text()));
            }
            parts.push(c);
        }
        self.each(&parts, |s, p| {
            let ty = Ty::Thing(Thing::Matrix);
            if p.iter().all(|q| q.ty == Ty::Num) {
                return Ok(s.over(Node::MakeMatrix(wide as u32, p.iter().map(|q| q.id).collect()), ty, p, 20));
            }
            Ok(s.over(Node::Blocks(p.chunks(wide).map(|r| r.iter().map(|q| q.id).collect()).collect()), ty, p, 40))
        })
    }
    fn slice(&mut self, l: C, from: C, to: Option<C>) -> R<C> {
        let mut parts = vec![l, from];
        parts.extend(to);
        if let Some(p) = parts[1..].iter().find(|p| p.ty != Ty::Num) {
            return wrong(if storable(p.ty) { "Ranges must be arithmetic sequences.".to_string() } else { format!("Cannot store {} in a list.", p.ty.text()) });
        }
        if l.ty == Ty::Empty {
            return Ok(self.empty());
        }
        Ok(self.over(Node::Slice(l.id, from.id, to.map(|t| t.id)), l.ty, &parts, 10))
    }

    // ---------------------------------------------------------------- functions

    fn function(&mut self, f: Fun, args: &[Ast], place: u32) -> R<C> {
        let (dot, alias) = (std::mem::take(&mut self.dot), self.alias.take());
        let args = match args {
            _ => args,
        };
        let p = args.iter().map(|a| self.expr(a)).collect::<R<Vec<C>>>()?;
        let kinds: Vec<Ty> = p.iter().map(|q| q.ty).collect();
        let name = alias.unwrap_or(f.text());
        if dot && (!crate::complain::goes_with_a_dot(name) && (name != "polygon" || kinds.len() > 1 || kinds[0].element() == Ty::Point) || (name != "midpoint" || kinds.len() == 1) && crate::complain::cannot_have_dots(kinds[0])) {
            return wrong(complain(name, &kinds, dot));
        }
        if alias == Some("abs") && kinds[..].iter().any(|k| matches!(k.element(), Ty::Point | SPACE)) {
            return wrong(complain(name, &kinds, dot));
        }
        let corners = p.clone();
        let p = if self.g.names.geometry && !matches!(f, Fun::Count | Fun::Join | Fun::Unique | Fun::Repeat | Fun::Random | Fun::Shuffle | Fun::Length | Fun::Polygon) {
            p.into_iter().map(|q| self.measured(q)).collect::<R<Vec<C>>>()?
        } else { p };
        if self.g.names.space && kinds.len() == 1 && alias.is_none() && (f == Fun::Length || f == Fun::Midpoint || f == Fun::Abs && kinds[0].element() != SPACE) {
            if let Some(y) = self.overload(&format!(" solid {}", if f == Fun::Abs { "length" } else { f.text() }), &p)? {
                return Ok(y);
            }
            if f == Fun::Length && crate::value::is_solid(kinds[0]) {
                return wrong("Function 'length' requires a segment.");
            }
        }
        if self.g.names.space && f == Fun::Polygon {
            return wrong("This calculator does not support the 'polygon' function. Try 'triangle' instead.");
        }
        if self.g.names.geometry && f == Fun::Sort && kinds.len() == 1 && kinds[0].is_list() && crate::shapes::is_corner(kinds[0].element()) {
            let by = self.numbers(p[0]);
            return self.applied(f, vec![corners[0], by], place);
        }
        if self.g.names.geometry && f == Fun::Length {
            return match if kinds == [Ty::Empty] { None } else { self.overload(" geo length", &p)? } { Some(y) => Ok(y), None => wrong(crate::complain::no_length(&kinds, dot)) };
        }
        if self.g.names.geometry && f == Fun::Abs && alias.is_none() && kinds.len() == 1 && kinds[0].is_list() && matches!(kinds[0].element(), Ty::Thing(t) if t != Thing::Vector && crate::shapes::is_shape(t)) && corners[0].ty == p[0].ty {
            return wrong(format!("Function 'abs' cannot be applied to {}.", kinds[0].text()));
        }
        if self.g.names.geometry && f == Fun::Abs && kinds.len() == 1 && matches!(kinds[0].element(), Ty::Segment | VECTOR) {
            return Ok(self.overload(" geo length", &p)?.unwrap());
        }
        if self.g.names.geometry && matches!(f, Fun::Midpoint | Fun::Distance) {
            if let Some(y) = self.overload(&format!(" geo {}", f.text()), &p)? {
                return Ok(y);
            }
            if !matches!(kinds[..], [a, b] if matches!(a.element(), Ty::Point | Ty::Empty) && matches!(b.element(), Ty::Point | Ty::Empty)) && kinds != [Ty::Empty] && !dot {
                return wrong(crate::complain::of_shapes(f.text(), &kinds));
            }
        }
        // the colour of a point in space
        let p = if matches!(f, Fun::Rgb | Fun::Hsv) && kinds.len() == 1 && kinds[0].element() == SPACE { self.coordinates(p[0])? } else { p };
        let y = if kinds.iter().any(|k| matches!(k.element(), Ty::Thing(_))) { self.function_of_things(f, p, place, name) } else { self.applied(f, p, place) };
        named(y, || complain(name, &kinds, dot))
    }
    /// x, y and z of a point in space
    fn coordinates(&mut self, p: C) -> R<Vec<C>> {
        [" sx", " sy", " sz"].iter().map(|k| self.each(&[p], |s, p| Ok(s.hidden(k, Ty::Num, p)))).collect()
    }
    /// ... where a distribution, a matrix or an angle is among the values
    fn function_of_things(&mut self, f: Fun, p: Vec<C>, place: u32, name: &str) -> R<C> {
        if let Some(y) = self.overload(f.text(), &p)? {
            return Ok(y);
        }
        let any = |t: Thing| p.iter().any(|q| q.ty.element() == Ty::Thing(t));
        if any(Thing::Complex) {
            return self.function_of_complex(f, p, place);
        }
        if any(Thing::Angle) && !matches!(f, Fun::Length | Fun::Count | Fun::Join | Fun::Unique | Fun::Repeat | Fun::Random | Fun::Shuffle) {
            let stays = matches!(f, Fun::Abs | Fun::Round | Fun::Floor | Fun::Ceil | Fun::Total | Fun::Mean | Fun::Median | Fun::Min | Fun::Max | Fun::Mod | Fun::Sort)
                && p.iter().take(if f == Fun::Round { 1 } else { 9 }).all(|q| q.ty.element() == Ty::Thing(Thing::Angle));
            if stays {
                let mut in_degrees = vec![];
                for q in &p {
                    in_degrees.push(if q.ty.element() == Ty::Num { *q } else { self.each(&[*q], |s, p| Ok(s.hidden(" degrees", Ty::Num, p)))? });
                }
                let y = self.applied(f, in_degrees, place)?;
                return self.each(&[y], |s, p| Ok(s.hidden(" angle", Ty::Thing(Thing::Angle), p)));
            }
            let p = p.iter().map(|&q| if q.ty.element() != Ty::Thing(Thing::Angle) { Ok(q) } else if f == Fun::Hsv { self.in_degrees(q) } else { Ok(self.numbers(q)) }).collect::<R<_>>()?;
            return self.applied(f, p, place);
        }
        let single = matches!(f, Fun::Floor | Fun::Ceil | Fun::Round | Fun::Sign | Fun::Sqrt | Fun::Exp | Fun::Ln | Fun::Log | Fun::Sin | Fun::Cos | Fun::Tan | Fun::Arcsin | Fun::Arccos | Fun::Arctan
            | Fun::Sinh | Fun::Cosh | Fun::Tanh | Fun::Csc | Fun::Sec | Fun::Cot | Fun::Mod | Fun::Abs | Fun::Rgb | Fun::Hsv);
        if any(Thing::Matrix) && single {
            // a matrix of one element counts as that
            let text = complain(name, &p.iter().map(|q| q.ty).collect::<Vec<_>>(), false);
            let mut plain = vec![];
            for q in &p {
                plain.push(if q.ty.element() == Ty::Thing(Thing::Matrix) { self.each(&[*q], |s, p| Ok(s.number(p[0], &text).unwrap()))? } else { *q });
            }
            return self.applied(f, plain, place);
        }
        self.applied(f, p, place)
    }
    fn function_of_complex(&mut self, f: Fun, p: Vec<C>, place: u32) -> R<C> {
        match f {
            Fun::Length | Fun::Count | Fun::Unique | Fun::Shuffle => return self.applied(f, p, place),
            Fun::Repeat | Fun::Random => {
                let mut p = p;
                for q in p.iter_mut().skip(1) {
                    *q = self.numbers(*q);
                }
                if f == Fun::Random && !p[0].ty.is_list() {
                    p[0] = self.numbers(p[0]);
                }
                return self.applied(f, p, place);
            }
            Fun::Join => {
                let p = self.alike(p)?;
                return self.applied(f, p, place);
            }
            Fun::Sort if p.len() == 1 && p[0].ty.is_list() => return Ok(self.hidden(" zsort", COMPLEX.list(), &p)),
            Fun::Sort if p.len() == 2 => {
                let by = if p[1].ty == COMPLEX.list() { self.hidden(" zrank", Ty::Nums, &p[1..]) } else { p[1] };
                return self.applied(f, vec![p[0], by], place);
            }
            Fun::Total | Fun::Mean if p.len() == 1 => {
                let name = if f == Fun::Total { " ztotal" } else { " zmean" };
                return Ok(if p[0].ty.is_list() { self.hidden(name, COMPLEX, &p) } else { p[0] });
            }
            Fun::Total | Fun::Mean | Fun::Gcd | Fun::Lcm if p.len() > 1 => {
                let name = match f { Fun::Gcd => "gcd", Fun::Lcm => "lcm", _ => "+" };
                return self.each(&p, |s, p| {
                    if p.iter().any(|q| !matches!(q.ty, Ty::Num | COMPLEX)) {
                        return misfit();
                    }
                    let mut y = p[0];
                    for &q in &p[1..] {
                        y = s.complex(name, &[y, q]);
                    }
                    let n = s.num(num::int(p.len()));
                    Ok(if f == Fun::Mean { s.complex("/", &[y, n]) } else { y })
                });
            }
            Fun::Abs if p.len() == 1 => return self.each(&p, |s, p| Ok(s.hidden(" zabs", Ty::Num, p))),
            _ => {}
        }
        let name = match (f, p.len()) { (Fun::Log, 2) => "log2", (Fun::Round, 2) => "round2", (Fun::Mod, 2) => "mod", (_, 1) => f.text(), _ => "" };
        if !name.is_empty() && crate::extra::find(&format!(" z{name}")).is_some() && !matches!(f, Fun::Gcd | Fun::Lcm) {
            return self.each(&p, |s, p| if p.iter().all(|q| matches!(q.ty, Ty::Num | COMPLEX)) { Ok(s.complex(name, p)) } else { misfit() });
        }
        let p = p.into_iter().map(|q| if q.ty.element() == COMPLEX { self.numbers(q) } else { q }).collect();
        self.applied(f, p, place)
    }
    fn applied(&mut self, f: Fun, p: Vec<C>, place: u32) -> R<C> {
        let mut p = p;
        if f == Fun::Random && p.len() > 1 && p[0].ty == Ty::Empty {
            p[0].ty = Ty::Nums; // two of nothing are two undefined numbers
        }
        // these are complex even for numbers that don't need it
        if self.g.names.complex && matches!(f, Fun::Sqrt | Fun::Ln | Fun::Log | Fun::Arcsin | Fun::Arccos) && !p.is_empty() && p.iter().all(|q| q.ty.element() == Ty::Num) {
            let p = p.into_iter().map(|q| self.widened(q)).collect::<R<Vec<C>>>()?;
            return self.function_of_complex(f, p, place);
        }
        let count = |from: usize, to: usize| -> R<()> { if p.len() < from || p.len() > to { misfit() } else { Ok(()) } };
        let cannot = |_: Ty| misfit();
        if self.g.degrees && p.first().is_some_and(|q| q.ty.element() == Ty::Num) {
            if let Some(n) = match f { Fun::Sin => Some(" sin"), Fun::Cos => Some(" cos"), Fun::Tan => Some(" tan"), Fun::Cot => Some(" cot"), Fun::Sec => Some(" sec"), Fun::Csc => Some(" csc"), _ => None } {
                count(1, 1)?;
                return self.each(&p, |s, p| Ok(s.hidden(n, Ty::Num, p)));
            }
            if matches!(f, Fun::Arcsin | Fun::Arccos | Fun::Arctan) {
                self.g.degrees = false;
                let y = self.applied(f, p, place);
                self.g.degrees = true;
                return self.turned(y?);
            }
        }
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
        if matches!(f, Fun::Total | Fun::Mean) && !p.is_empty() && (p.len() > 1 || !p[0].ty.is_list()) && p.iter().all(|q| q.ty == p[0].ty) && (matches!(p[0].ty, Ty::Point | SPACE) || p.len() > 1 && p[0].ty == Ty::Thing(Thing::Matrix)) {
            let mut y = p[0];
            for &q in &p[1..] {
                y = self.op(Op::Add, y, q)?;
            }
            let n = self.num(num::int(p.len()));
            return if f == Fun::Mean { self.op(Op::Div, y, n) } else { Ok(y) };
        }
        let one_kind = p.len() > 1 && p.iter().all(|q| q.ty.element() == p[0].ty.element()) && !matches!(p[0].ty.element(), Ty::Empty | Ty::Action);
        if f == Fun::Length && one_kind && p.iter().all(|q| !q.ty.is_list()) {
            return Ok(self.num(num::int(p.len())));
        }
        if f == Fun::Count && one_kind {
            return self.each(&p, |s, p| Ok(s.num(num::int(p.len()))));
        }
        if f == Fun::Median && one_kind {
            return self.each(&p, |s, p| {
                if p[0].ty != Ty::Num {
                    return misfit();
                }
                let l = s.over(Node::MakeList(p.iter().map(|q| q.id).collect()), Ty::Nums, p, 8);
                Ok(s.over(Node::Fold(Fold::Median, l.id), Ty::Num, &[l], 8))
            });
        }
        if matches!(f, Fun::Gcd | Fun::Lcm) && p.len() == 1 {
            return match p[0].ty {
                Ty::Num => Ok(self.bin(if f == Fun::Gcd { Bin::Gcd } else { Bin::Lcm }, p[0], p[0])),
                Ty::Nums | Ty::Empty => Ok(self.overload(if f == Fun::Gcd { " gcd" } else { " lcm" }, &p)?.unwrap()),
                _ => misfit(),
            };
        }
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
                    SPACE => Ok(s.hidden(" snorm", Ty::Num, p)),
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
                    Ty::Things(Thing::Space) if matches!(f, Fun::Total | Fun::Mean) => Ok(self.hidden(if f == Fun::Total { " stotal" } else { " smean" }, SPACE, &p)),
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
                    return misfit();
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
                if p[1].ty == Ty::Empty && p[0].ty.is_list() || p.iter().all(|q| q.ty == Ty::Empty) {
                    return Ok(self.empty());
                }
                if !(p[1].ty == Ty::Num && storable(p[0].ty) || p[1].ty == Ty::Nums && p[0].ty.is_list()) {
                    return misfit();
                }
                Ok(self.over(Node::Repeat(p[0].id, p[1].id), p[0].ty.list(), &p, 10))
            }
            Fun::Polygon => match p.len() {
                0 => Ok(self.over(Node::MakePolygon(Box::new([])), Ty::Polygon, &p, 1)),
                1 => match p[0].ty {
                    Ty::Points => Ok(self.over(Node::PolygonOf(p[0].id), Ty::Polygon, &p, 5)),
                    Ty::Point => Ok(self.over(Node::MakePolygon(Box::new([p[0].id])), Ty::Polygon, &p, 5)),
                    Ty::Empty => Ok(self.node(Node::Val(Val::undefined(Ty::Polygon)), Ty::Polygon, 0, 0)),
                    _ => misfit(),
                },
                2 if p.iter().all(|q| matches!(q.ty, Ty::Num | Ty::Nums | Ty::Empty)) && p.iter().any(|q| q.ty != Ty::Num) => {
                    let l = self.each(&p, |s, p| Ok(s.over(Node::MakePoint(p[0].id, p[1].id), Ty::Point, p, 1)))?;
                    match l.ty {
                        Ty::Empty => Ok(self.node(Node::Val(Val::undefined(Ty::Polygon)), Ty::Polygon, 0, 0)),
                        Ty::Point => Ok(self.over(Node::MakePolygon(Box::new([l.id])), Ty::Polygon, &[l], 5)),
                        _ => Ok(self.over(Node::PolygonOf(l.id), Ty::Polygon, &[l], 5)),
                    }
                }
                _ => self.each(&p, |s, p| {
                    if p.iter().any(|q| q.ty != Ty::Point) {
                        return misfit();
                    }
                    Ok(s.over(Node::MakePolygon(p.iter().map(|q| q.id).collect()), Ty::Polygon, p, 10))
                }),
            },
            Fun::Rgb | Fun::Hsv | Fun::Midpoint if p.len() == 1 && p[0].ty == Ty::Empty => Ok(self.empty()),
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
                let solid = p.iter().all(|q| matches!(q.ty.element(), SPACE | Ty::Empty));
                if !solid && p.iter().any(|q| !matches!(q.ty.element(), Ty::Point | Ty::Empty)) {
                    return misfit();
                }
                if f == Fun::Distance && !solid {
                    return self.each(&p, |s, p| Ok(s.over(Node::Far(p[0].id, p[1].id), Ty::Num, p, 5)));
                }
                let d = if f == Fun::Distance { self.op(Op::Sub, p[0], p[1])? } else { self.op(Op::Add, p[0], p[1])? };
                if f == Fun::Distance {
                    return self.each(&[d], |s, p| Ok(if p[0].ty == SPACE { s.hidden(" snorm", Ty::Num, p) } else { s.over(Node::Norm(p[0].id), Ty::Num, p, 5) }));
                }
                let two = self.num(num::int(2));
                self.op(Op::Div, d, two)
            }
            Fun::Random | Fun::Shuffle => self.draw(f, p, place),
            _ => misfit(),
        }
    }

    fn draw(&mut self, f: Fun, p: Vec<C>, place: u32) -> R<C> {
        // drawn again in every round of each loop, and for other values of the parameters unless the graph is an old one
        let mut free = self.loops[self.outside..].iter().fold(0, |f, l| f | l.bit);
        let own: Vec<C> = self.bindings.iter().filter(|b| self.g.by_params && b.param && b.body == self.body).map(|b| b.c).collect();
        free = own.iter().fold(free, |f, c| f | c.free);
        let params = own.iter().map(|c| c.id).collect();
        let mut d = Draw { place, loops: (self.outside as u32, self.loops.len() as u32), count: None, seed: None, from: None, params };
        let mut p = p;
        let mut ty = Ty::Num;
        if f == Fun::Random && p.len() > 3 {
            return misfit();
        }
        if p.first().is_some_and(|q| q.ty == Ty::Things(Thing::Spread)) {
            return wrong("Cannot sample from a list of distributions");
        }
        if f == Fun::Random && p.first().is_some_and(|q| q.ty == Ty::Thing(Thing::Spread)) {
            let l = p.remove(0);
            d.from = Some(l.id);
            free |= l.free;
        } else if p.first().is_some_and(|q| q.ty.is_list() || q.ty == Ty::Empty) {
            let l = p.remove(0);
            if l.ty == Ty::Empty {
                return Ok(if f == Fun::Random && p.is_empty() { self.undefined(Ty::Num) } else { self.empty() });
            }
            d.from = Some(l.id);
            ty = l.ty.element();
            free |= l.free;
        } else if f == Fun::Shuffle {
            return misfit();
        }
        if p.iter().any(|q| q.ty != Ty::Num) || f == Fun::Shuffle && p.len() > 1 {
            return misfit();
        }
        free = p.iter().fold(free, |s, q| s | q.free);
        if f == Fun::Shuffle {
            d.seed = p.first().map(|q| q.id);
            return Ok(self.node(Node::Shuffle(d.into()), ty.list(), free, 60));
        }
        d.count = p.first().map(|q| q.id);
        d.seed = p.get(1).map(|q| q.id);
        if p.len() > 2 {
            return misfit();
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
            Ast::Name(n) => match self.name(*n) {
                // (x and its like are there to be drawn)
                Err(e) if self.lenient && self.cases > 0 && e.text == self.g.free_text(*n) && !["x", "y", "r", "t", "\\theta"].contains(&self.g.names.list[*n as usize].as_str()) => Ok(self.node(Node::Missing(*n), Ty::Num, 0, 1)),
                done => done,
            },
            Ast::Call(f, args) => self.call(*f, args),
            Ast::Slope(f, args, times) => {
                let (_, params) = self.g.formula(*f).map_err(|e| if e.unknown || e.text.starts_with("Too many variables") { Error { text: format!("Function '{}' is not defined.", self.g.shown_name(*f)), unknown: false } } else { e })?;
                let wanted = params.map_or(0, |p| p.len());
                if wanted > 1 && args.len() == wanted {
                    return wrong("Prime notation can only be used for functions of a single argument.");
                }
                if args.len() != wanted {
                    return wrong(crate::complain::own_function(&self.g.shown_name(*f), wanted, args.len()));
                }
                let x = self.expr(&args[0])?;
                if !matches!(x.ty.element(), Ty::Num | Ty::Empty | Ty::Thing(Thing::Angle | Thing::Complex)) {
                    return wrong(format!("Cannot take derivative of '{}' with respect to {}.", self.g.shown_name(*f), x.ty.element().text()));
                }
                let mut d = *f;
                for _ in 0..*times {
                    d = self.g.slope_of(d)?;
                }
                self.call(d, args)
            }
            // a point in space: one coordinate after the other
            Ast::Diff(body, n) if matches!(&**body, Ast::Group(p) if p.len() == 3) => {
                let Ast::Group(p) = &**body else { unreachable!() };
                self.expr(&Ast::Group(p.iter().map(|x| Ast::Diff(x.clone().into(), *n)).collect()))
            }
            Ast::Diff(body, n) => {
                if self.bindings.iter().any(|b| b.name == *n) {
                    let ty = self.name(*n)?.ty.element();
                    if !matches!(ty, Ty::Num | Ty::Empty | Ty::Thing(Thing::Angle | Thing::Complex)) {
                        return wrong(format!("Cannot take derivative with respect to '{}' because it is {}.", self.g.shown_name(*n), ty.text()));
                    }
                }
                let y = self.expr(body)?;
                if !matches!(y.ty.element(), Ty::Num | Ty::Point | Ty::Empty | Ty::Thing(Thing::Matrix | Thing::Angle | Thing::Complex)) {
                    return wrong(format!("Cannot take the derivative of {}.", y.ty.text()));
                }
                let d = crate::slope::along(self.g, body, *n)?;
                self.expr(&d)
            }
            Ast::Dot(call) => {
                self.dot = true;
                self.piece(call)
            }
            Ast::Called(name, call) => {
                self.alias = Some(name);
                self.piece(call)
            }
            Ast::Fn(f, args, place) => self.function(*f, args, *place),
            Ast::Op(op, a, b) => {
                let name = if let Ast::Name(n) = **a { Some(n) } else { None };
                let whole = matches!(&**b, Ast::Num(n) if n.d == 1.0) || matches!(&**b, Ast::Neg(n) if matches!(**n, Ast::Num(n) if n.d == 1.0));
                let first = self.expr(a)?;
                if let (Op::Pow, Ast::Name(n), Ty::Thing(Thing::Matrix)) = (op, &**b, first.ty.element()) {
                    if self.g.shown_name(*n) == "T" {
                        return self.transposed(first); // whatever T is
                    }
                }
                let (mut a, b) = (first, self.expr(b)?);
                // only a whole number written there keeps a power real
                if *op == Op::Pow && self.g.names.complex && !whole && b.ty.element() == Ty::Num {
                    a = self.widened(a)?;
                }
                if let (Op::Beside, Some(n), Ty::Thing(Thing::Spread)) = (op, name, a.ty) {
                    let name = self.g.shown_name(n);
                    return wrong(format!("Cannot call distribution '{name}' as a function. Try '{name}.pdf(x)'."));
                }
                self.op(*op, a, b)
            }
            Ast::Neg(a) => {
                let a = self.expr(a)?;
                self.negative(a)
            }
            Ast::Fact(a) => {
                let a = self.expr(a)?;
                let text = |t: Ty| format!("Function 'factorial' cannot be applied to {}.", t.element().text());
                self.each(&[a], |s, p| match s.number(p[0], &text(p[0].ty)) {
                    Some(n) => Ok(s.un(Un::Fact, n)),
                    None => wrong(text(p[0].ty)),
                })
            }
            Ast::Degree(a) => {
                let a = self.expr(a)?;
                self.each(&[a], |s, p| if p[0].ty == Ty::Num { Ok(s.hidden(" angle", Ty::Thing(Thing::Angle), p)) } else { wrong(format!("The \u{b0} symbol can only follow a number, not {}.", p[0].ty.text())) })
            }
            Ast::Matrix(rows) => self.matrix(rows),
            Ast::Cell(m, rows, columns) => self.cell(m, rows, columns),
            Ast::List(items) => self.list(items),
            Ast::Range(..) => wrong("Sorry, I don't understand the way that '...' is used here."),
            Ast::At(l, i) => self.index(l, i),
            Ast::Member(a, k) => {
                let a = self.expr(a)?;
                if a.ty.element() == SPACE {
                    return self.each(&[a], |s, p| Ok(s.hidden(match k { 'x' => " sx", 'y' => " sy", _ => " sz" }, Ty::Num, p)));
                }
                if matches!(k, 'r' | 'g' | 'b') && a.ty.element() == Ty::Color {
                    return self.each(&[a], |s, p| Ok(s.hidden(match k { 'r' => " cr", 'g' => " cg", _ => " cb" }, Ty::Num, p)));
                }
                if matches!(k, 'x' | 'y') && a.ty.element() == VECTOR {
                    return self.each(&[a], |s, _| Ok(s.num(num::NAN)));
                }
                let what = match (*k, a.ty) { ('z', Ty::Point) => "a 2d point", ('z', Ty::Points) => "a list of 2d points", (_, t) => t.text() };
                if !matches!(a.ty.element(), Ty::Point | Ty::Empty) || !matches!(k, 'x' | 'y') && a.ty != Ty::Empty {
                    return wrong(format!("Cannot access coordinate '.{k}' of {what}."));
                }
                self.each(&[a], |s, p| Ok(s.over(if *k == 'y' { Node::Y(p[0].id) } else { Node::X(p[0].id) }, Ty::Num, p, 1)))
            }
            Ast::Bare(items) => {
                let parts = items.iter().map(|x| self.expr(x)).collect::<R<Vec<C>>>()?;
                if parts.iter().all(|p| p.ty != Ty::Action) {
                    return wrong("Points are written like this: (1, 2).");
                }
                self.expr(&Ast::Group(items.clone()))
            }
            Ast::Group(items) => {
                let parts = items.iter().map(|x| self.expr(x)).collect::<R<Vec<C>>>()?;
                if parts.iter().any(|p| p.ty == Ty::Action) {
                    if let Some(other) = parts.iter().find(|p| (p.ty == Ty::Action) != (parts[0].ty == Ty::Action)) {
                        return wrong(format!("Cannot combine {} and {}.", parts[0].ty.text(), other.ty.text()));
                    }
                    // writing a name twice is a mistake also where it is never reached, when the two writes always go together
                    let mut all: Vec<Name> = vec![];
                    for p in &parts {
                        let new = self.certain(p.id);
                        if let Some(&n) = new.iter().find(|n| all.contains(n)) {
                            return wrong(format!("An action cannot specify multiple update rules for '{}'.", self.g.shown_name(n)));
                        }
                        all.extend(new);
                    }
                    return Ok(self.over(Node::Do(parts.iter().map(|p| p.id).collect()), Ty::Action, &parts, 1));
                }
                if !matches!(parts.len(), 2 | 3) {
                    return wrong(if self.g.names.space { "Points may only have 3 coordinates." } else { "Points may only have 2 coordinates." });
                }
                if let Some(true) = parts.iter().position(|p| !matches!(p.ty.element(), Ty::Num | Ty::Thing(Thing::Matrix))).map(|bad| parts.iter().position(|p| p.ty.element() == Ty::Thing(Thing::Matrix)).is_some_and(|m| m < bad || parts[bad].ty == Ty::Empty)) {
                    return wrong("Cannot use a matrix as a coordinate of a point.");
                }
                let mut two = vec![];
                for p in parts {
                    let text = format!("Cannot use {} as a coordinate of a point.", p.ty.text());
                    two.push(match p.ty.element() {
                        Ty::Num | Ty::Empty => p,
                        Ty::Thing(Thing::Angle | Thing::Matrix | Thing::Complex | Thing::Corner | Thing::Turning) => self.each(&[p], |s, p| Ok(s.number(p[0], &text).unwrap()))?,
                        _ => return wrong(text),
                    });
                }
                self.each(&two, |s, p| Ok(if p.len() == 3 { s.hidden(" space", SPACE, p) } else { s.over(Node::MakePoint(p[0].id, p[1].id), Ty::Point, p, 1) }))
            }
            Ast::When(cases, other) => {
                self.cases += 1;
                let y = self.when(cases, other.as_deref());
                self.cases -= 1;
                y
            }
            Ast::Compare(sides, how) if self.g.names.space && sides.len() == 2 && sides.iter().any(|s| self.kind_in_space(s)) => {
                let sides = sides.iter().map(|s| self.expr(s)).collect::<R<Vec<C>>>()?;
                wrong(if how[0] == Cmp::Eq { "We only support implicit equations of x and y.".into() } else { format!("Cannot compare {} to {}.", sides[0].ty.text(), sides[1].ty.text()) })
            }
            Ast::Compare(_, how) => wrong(if how.contains(&Cmp::Eq) { "Sorry, I don't understand the way that '=' is used here." } else { "Cannot use an inequality here." }),
            Ast::Logic(and, ..) => wrong(format!("'{}' can only be used as part of a condition.", if *and { "and" } else { "or" })),
            Ast::Fitted(d, k) => self.of_regression(*d, *k),
            Ast::Cells(cells) => self.cells(cells),
            Ast::Regress(..) => wrong("Sorry, I don't understand the way that '~' is used here."),
            Ast::Set(n, v) => {
                if self.bindings.iter().any(|b| b.name == *n && (!b.param || b.body == self.body)) {
                    return wrong(format!("Variable '{}' cannot be updated because it is locally defined.", self.g.shown_name(*n)));
                }
                self.g.can_be_written(*n)?;
                let v = self.expr(v)?;
                if let Err(e) = self.g.column_takes(*n, v.ty) {
                    return wrong(e);
                }
                if v.ty == Ty::Action || matches!(v.ty.element(), Ty::Thing(t) if !matches!(t, Thing::Matrix | Thing::Angle | Thing::Complex | Thing::Space | Thing::Tone)) {
                    return wrong(format!("Cannot update a variable to {}.", v.ty.text()));
                }
                Ok(self.over(Node::Set(*n, v.id), Ty::Action, &[v], 1))
            }
            Ast::Slider(p) => {
                let (mut ids, mut parts) = ([None; 4], vec![]);
                for (i, a) in p.iter().enumerate() {
                    let Some(a) = a else { continue };
                    let c = match self.expr(a) {
                        Ok(c) if c.ty == Ty::Num => c,
                        Ok(c) if c.ty == Ty::Nums => {
                            let one = self.num(num::ONE);
                            self.over(Node::At(c.id, one.id), Ty::Num, &[c, one], 1)
                        }
                        Err(e) if i == 0 || e.text.starts_with(crate::graph::ON_ITSELF) => return Err(e),
                        _ => continue, // an end that is no number counts for nothing
                    };
                    ids[i] = Some(c.id);
                    parts.push(c);
                }
                Ok(self.over(Node::Slider(ids.into()), Ty::Num, &parts, 5))
            }
            Ast::For(body, binds) => self.for_loop(body, binds),
            Ast::Along(..) => wrong("You can't yet use 'for' to introduce a new parameter to an already parameterized point."),
            Ast::Big(kind, body, v) => self.big(*kind, body, v),
            Ast::Extra(k, args) => self.extra(*k, args),
            Ast::With(body, binds) => self.with(body, binds),
            Ast::Foreign(name, args) => {
                let dot = std::mem::take(&mut self.dot);
                if self.g.names.geometry && crate::complain::makes_shapes(name) {
                    return self.of_shapes(name, args, dot);
                }
                if self.g.names.space && crate::complain::makes_solids(name) {
                    let p = args.iter().map(|a| self.expr(a)).collect::<R<Vec<C>>>()?;
                    // a point of the plane goes with its like only, and there are no triangles there
                    let flat = |c: &C| c.ty.element() == Ty::Point;
                    let fits = match &name[..] { "triangle" => !p.iter().any(flat), "segment" | "vector" => p.iter().all(flat) || !p.iter().any(flat), _ => true };
                    return match if fits { self.overload(&format!(" solid {name}"), &p)? } else { None } {
                        Some(y) => Ok(y),
                        None if name == "vector" => wrong("Function 'vector' requires a start point and end point, a point, or coordinates."),
                        None if p.len() > if name == "triangle" { 3 } else { 2 } => wrong(format!("Function '{name}' requires {} arguments. ", if name == "triangle" { 3 } else { 2 })),
                        None => wrong(format!("Function '{name}' requires {}.", crate::complain::wanted(name).unwrap_or_default())),
                    };
                }
                if self.g.names.space && !dot && matches!(&name[..], "histogram" | "dotplot" | "boxplot" | "stats") {
                    return wrong(format!("This calculator does not support the '{name}' function."));
                }
                if self.g.names.space && matches!(&name[..], "start" | "end") && args.len() == 1 {
                    let p = self.expr(&args[0])?;
                    return match self.overload(&format!(" solid {name}"), &[p])? { Some(y) => Ok(y), None => wrong(format!("Function '{name}' requires a vector.")) };
                }
                let kinds = args.iter().map(|a| self.expr(a).map(|c| c.ty)).collect::<R<Vec<Ty>>>()?;
                self.foreign(name, &kinds, dot)
            }
            Ast::Transposed(m, t) => {
                let m = self.expr(m)?;
                if m.ty == Ty::Empty {
                    return Ok(m);
                }
                if m.ty.element() != Ty::Thing(Thing::Matrix) {
                    return wrong(if m.ty.element() == Ty::Num { self.g.free_text(*t) } else { format!("Cannot raise {} to a number.", m.ty.text()) });
                }
                self.transposed(m)
            }
        }
    }
    /// a point or an object of the 3D calculator, which can't stand in an equation
    fn kind_in_space(&mut self, a: &Ast) -> bool {
        self.expr(a).is_ok_and(|c| c.ty.element() == SPACE || crate::value::is_solid(c.ty.element()))
    }
    /// M^T: rows become columns
    fn transposed(&mut self, m: C) -> R<C> {
        match self.overload("transpose", &[m])? {
            Some(y) => Ok(y),
            None => wrong(complain("transpose", &[m.ty], false)),
        }
    }

    fn of_regression(&mut self, d: Name, k: usize) -> R<C> {
        let plan = &self.g.fits[&d];
        let name = plan.params.get(k).copied().or(plan.residual).unwrap_or(0);
        if self.g.kind_of(d).is_err() {
            return wrong(self.g.free_text(name));
        }
        Ok(self.node(Node::Fitted(d, k, name), if k == usize::MAX { Ty::Nums } else { Ty::Num }, 0, 1))
    }
    /// ttest(m): what a regression knows of its parameter
    fn inferred(&mut self, args: &[Ast]) -> Option<C> {
        let Some(Ast::Name(n)) = args.first() else { return None };
        if self.bindings.iter().any(|b| b.name == *n) {
            return None;
        }
        let Some(Ast::Fitted(d, k)) = self.g.defs[*n as usize].ast.as_deref().cloned() else { return None };
        (k != usize::MAX && self.g.kind_of(d).is_ok()).then(|| self.node(Node::Inferred(d, k), Ty::Thing(Thing::SlopeT), 0, 5))
    }
    /// a column of a table: a cell in error has no value, but the others do
    fn cells(&mut self, cells: &[Ast]) -> R<C> {
        if cells.is_empty() {
            return Ok(self.empty());
        }
        if cells.iter().all(|c| matches!(c, Ast::Num(_))) {
            let all = cells.iter().map(|c| if let Ast::Num(n) = c { *n } else { num::NAN }).collect();
            return Ok(self.node(Node::Val(Val::Nums(Row::new(all))), Ty::Nums, 0, 0));
        }
        let mut parts = vec![];
        for c in cells {
            let Ast::Name(d) = c else { parts.push(self.expr(c)?); continue };
            if let Err(e) = self.g.kind_of(*d) {
                if e.text.contains("can't be defined in terms of") {
                    return Err(e);
                }
            }
            if self.g.cell_error(*d).is_some() {
                parts.push(self.num(num::NAN));
                continue;
            }
            let c = self.global(*d)?;
            let text = format!("Table entry cannot be {}.", c.ty.text());
            let c = if c.ty == COMPLEX { c } else { self.number(c, &text).unwrap_or(c) };
            parts.push(c);
        }
        let parts = self.alike(parts)?;
        Ok(self.over(Node::MakeList(parts.iter().map(|p| p.id).collect()), parts[0].ty.list(), &parts, 8))
    }

    /// a function that is no value: a plot or test that stands alone in its row, one of the geometry calculator or of complex numbers
    fn foreign(&mut self, name: &str, kinds: &[Ty], dot: bool) -> R<C> {
        if name == "log" {
            return wrong("Function 'log' requires only 1 argument. For example, try typing: log(x).");
        }
        let alone = matches!(name, "histogram" | "dotplot" | "boxplot" | "stats");
        if alone && !dot && crate::complain::stands_alone(name, kinds) {
            return wrong(format!("Sorry, I don't understand the way that '{name}' is used here."));
        }
        wrong(complain(name, kinds, dot))
    }
}
