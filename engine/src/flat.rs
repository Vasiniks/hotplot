//! The formula of a curve or an area as one flat list of small steps, for thousands of places at once.
//!
//! The evaluator (run.rs) walks a tree and counts in fractions, place by place. A curve asks for the same formula at every place, and only x
//! (and y) differ. So the tree is walked once: whatever doesn't hang on x is worked out by the evaluator then and there (`Known`), and only the
//! rest is written down, with calls written out and lists taken apart. Those steps run over many places side by side (`Plan`), in several
//! threads, or as a program of the graphics card (shade.rs). What has no such form is refused (`None`), and goes the old way.
use crate::code::{Bin, Code, Fold, Id, Node, Run, Un};
use crate::complex::Z;
use crate::graph::Graph;
use crate::num::{self, float};
use crate::parse::{Big, Cmp};
use crate::value::{Ty, Val};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

mod more;
mod split;
pub mod within;

/// a step, by its number; also what it gives
pub type Ref = u32;

/// what happens to a negative number under a power that isn't whole
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Root {
    /// it is undefined
    Even,
    /// as for its opposite: x^(2/3)
    Same,
    /// the opposite of that: x^(1/3)
    Opposite,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Op {
    /// a number that is written in the formula, by its bits
    Const(u64),
    /// a number that was worked out before: `Flat::given`
    Given(u32),
    /// the place: x, y
    Var(u32),
    /// a number for each round of the loops around it: the table, and how many of these loops it hangs on
    Row(u32, u32),
    /// an element of a list, counted from 0; undefined outside
    Pick(u32, Ref),
    Un(Un, Ref),
    Bin(Bin, Ref, Ref),
    /// the length of (a, b)
    Long(Ref, Ref),
    Whole(Ref, i32),
    Power(Ref, Ref, Root),
    /// one of the functions of extra.rs that take and give numbers; so many
    Extra(u32, u32, [Ref; 3]),
    Test(Cmp, Ref, Ref),
    And(Ref, Ref),
    Or(Ref, Ref),
    Choose(Ref, Ref, Ref),
    /// a loop, and what it carries from round to round (afterwards: what is left)
    Begin(u32),
    Held(u32, u32),
    End(u32),
    /// which round of a loop this is, from 0
    Round(u32),
}
impl Op {
    pub fn parts(&self, f: &mut impl FnMut(Ref)) {
        match *self {
            Op::Pick(_, a) | Op::Un(_, a) | Op::Whole(a, _) => f(a),
            Op::Bin(_, a, b) | Op::Long(a, b) | Op::Power(a, b, _) | Op::Test(_, a, b) | Op::And(a, b) | Op::Or(a, b) => [a, b].into_iter().for_each(f),
            Op::Choose(a, b, c) => [a, b, c].into_iter().for_each(f),
            Op::Extra(_, n, all) => all[..n as usize].iter().for_each(|&a| f(a)),
            _ => {}
        }
    }
    pub fn renamed(self, f: impl Fn(Ref) -> Ref) -> Op {
        match self {
            Op::Pick(t, a) => Op::Pick(t, f(a)),
            Op::Un(o, a) => Op::Un(o, f(a)),
            Op::Whole(a, n) => Op::Whole(f(a), n),
            Op::Bin(o, a, b) => Op::Bin(o, f(a), f(b)),
            Op::Long(a, b) => Op::Long(f(a), f(b)),
            Op::Power(a, b, k) => Op::Power(f(a), f(b), k),
            Op::Test(c, a, b) => Op::Test(c, f(a), f(b)),
            Op::And(a, b) => Op::And(f(a), f(b)),
            Op::Or(a, b) => Op::Or(f(a), f(b)),
            Op::Choose(a, b, c) => Op::Choose(f(a), f(b), f(c)),
            Op::Extra(k, n, all) => Op::Extra(k, n, std::array::from_fn(|i| if i < n as usize { f(all[i]) } else { 0 })),
            o => o,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    /// how many loops there are around it
    pub depth: u32,
    /// rounds, for each round of those around it; the most of them is how wide its tables are
    pub counts: Vec<u32>,
    pub width: u32,
    /// the number of rounds is only known at the place: what a step before the loop gives, and the most of `UNTIL` on the card. The counts then
    /// say nothing.
    pub until: Option<Ref>,
    /// where a carried number begins, and what it is after a round
    pub held: Vec<(Ref, Ref)>,
}

/// numbers `from..from+long` of `rows`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Table {
    pub from: u32,
    pub long: u32,
}

#[derive(Clone, Default, Debug)]
pub struct Flat {
    pub ops: Vec<Op>,
    pub given: Vec<f64>,
    pub rows: Vec<f64>,
    pub tables: Vec<Table>,
    pub loops: Vec<Loop>,
    pub outs: Vec<Ref>,
    /// There are integrals in it, which are only as good as a picture needs, and not everywhere: curves.rs asks the evaluator at some places
    /// before it takes them.
    pub rough: bool,
    /// integrals between two numbers: those that end at x go on from one x to the next (split.rs)
    pub areas: Vec<Between>,
}
/// Steps of an integral that nothing else reads: how long it is (its end - its beginning), the middle of one of its parts (its beginning + ...), and
/// what comes out.
#[derive(Clone, Copy, Debug)]
pub struct Between {
    pub whole: Ref,
    pub middle: Ref,
    pub out: Ref,
    /// a place on the way, and how high it is there
    pub height: (Ref, Ref),
    /// It is only there for what lies between two places, and nobody reads it: the integral itself (this step) comes from beyond all numbers, on
    /// this side; or it goes there (true).
    pub far: Option<(Ref, i32, bool)>,
}

/// so many steps are written down at most, and so deep functions call each other
const MOST: usize = 200_000;
const DEEPEST: usize = if cfg!(target_arch = "wasm32") { 120 } else { 400 };
const ROUNDS: usize = 200_000;
/// calls that follow one another without being inside each other
const MOST_CALLS: usize = 10_000;
const MOST_WAYS: usize = 400;
/// the card goes through a loop whose end hangs on the place at most so many times; beyond that it says that it doesn't know
pub const UNTIL: f64 = 10_000.0;
/// numbers that a loop carries at most
const CARRIED: usize = 5;

// ---------------------------------------------------------------- from the tree

/// what has no flat form
struct Refused;
type R<T> = Result<T, Refused>;

/// a value while the tree is walked
#[derive(Clone)]
enum V {
    /// doesn't hang on the place: worked out, for each round of the loops it hangs on
    Known(Known),
    One(Ref),
    /// a point or a complex number
    Pair(Ref, Ref),
    /// a point in space
    Three([Ref; 3]),
    /// a condition
    Test(Ref),
    /// a list that hangs on the place: a frame, the node that makes it, and the element that was meant there
    Later(usize, Id, Ix),
    /// ... one that a filter takes elements of, with all of them
    All(usize, Id, Ix),
}
#[derive(Clone)]
struct Known {
    of: Rc<Vec<Val>>,
    /// so many loops, and the innermost of them (0: none)
    level: usize,
    within: u32,
    /// it is written in the formula
    literal: bool,
}
/// which element a loop over a list is at
#[derive(Clone)]
enum Ix {
    Known(Rc<Vec<usize>>, usize, u32),
    Moving(Ref, Option<Span>),
}
/// what is known about a number that is any of a stretch of elements: from which to before which, and what has to be added for its place in the
/// list that was asked for
#[derive(Clone, Copy)]
struct Span {
    from: usize,
    to: usize,
    shift: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Exact {
    Whole,
    /// a float, never a fraction with other parts than 1
    Float,
    Fraction,
}

struct Frame {
    code: Rc<Code>,
    slots: Vec<Option<V>>,
    params: usize,
    ix: Ix,
    /// nodes that hang on the place; the same if the element does
    moving: Rc<Vec<bool>>,
    moving_ix: Option<Rc<Vec<bool>>>,
    /// in a `for` whose element isn't known: everything there moves
    loose: u32,
    moving_loose: Option<Rc<Vec<bool>>>,
    /// draws random numbers somewhere
    chance: bool,
    /// another one whenever the variable of a loop gets another value: lists that were laid out before are laid out again. After the loop, when its
    /// variables are gone, it is what it was.
    epoch: u32,
    laid: HashMap<u32, u32>,
}
struct Around {
    id: u32,
    width: usize,
    /// the steps before it
    known: Vec<(Op, Option<Ref>)>,
    from: usize,
}

struct Walk<'a> {
    g: &'a mut Graph,
    out: Flat,
    seen: HashMap<Op, Ref>,
    /// steps in loops that are over
    gone: Vec<bool>,
    frames: Vec<Frame>,
    around: Vec<Around>,
    ids: u32,
    deep: usize,
    /// calls that were written out: the function and what it was given
    called: HashMap<(u32, Vec<(u8, u64, u64)>), usize>,
    /// what the frame of such a call gave: a function that calls itself twice would otherwise be gone through 2^n times
    gave: HashMap<usize, V>,
    /// calls so far of functions that draw random numbers: each of them may give another one
    drew: u32,
    /// Elements of lists that hang on the place: the frame and its epoch, the node, which element of which. A function that reads its list
    /// twice, called by itself n times, would otherwise go through the innermost one 2^n times.
    elements: HashMap<(usize, u32, Id, usize, usize), V>,
    epochs: u32,
    lifted: HashMap<(usize, u8), Ref>,
    /// so that their addresses stay their own
    kept: Vec<Rc<Vec<Val>>>,
    /// where a stretch of elements has to be cut, because they are made in different ways
    cuts: Vec<usize>,
    /// the element that a loop over a list is at (more.rs)
    now: Option<Ix>,
    zero: Ref,
}

/// one coordinate of a value
fn coordinate(v: &Val, k: usize) -> f64 {
    match v {
        Val::Num(n) => if k == 0 { n.v() } else { 0.0 },
        Val::Point(p) => p[k].v(),
        Val::Thing(d) if d.space().is_some() => d.fact(k).v(),
        v => { let z: Z = crate::complex::of(v); if k == 0 { z.0 } else { z.1 } }
    }
}
fn is_pair(ty: Ty) -> bool {
    matches!(ty, Ty::Point | Ty::Thing(crate::value::Thing::Complex))
}
fn is_space(ty: Ty) -> bool {
    ty == Ty::Thing(crate::value::Thing::Space)
}

/// which nodes hang on something that moves: parameters, the element if `ix`, and the variables of `for` if `each`
pub(crate) fn moving(code: &Code, params: &[bool], ix: bool, each: bool) -> Vec<bool> {
    let mut of: HashMap<u32, Id> = HashMap::new();
    for n in &code.nodes {
        match n {
            Node::Map(m) | Node::Filter(m, _) => of.extend(m.sources.iter().copied()),
            Node::For(l) => of.extend(l.vars.iter().copied()),
            _ => {}
        }
    }
    let vars: Vec<u32> = code.nodes.iter().filter_map(|n| match n { Node::For(l) if each => Some(l.vars.iter().map(|v| v.0).collect()), Node::Big(b) if each => Some(vec![b.slot]), _ => None }).flatten().collect();
    let mut out = vec![false; code.nodes.len()];
    for (i, n) in code.nodes.iter().enumerate() {
        let slot = |out: &[bool], s: u32| params.get(s as usize).copied().unwrap_or(false) || vars.contains(&s) || of.get(&s).is_some_and(|&l| out[l as usize]);
        out[i] = match n {
            Node::Slot(s) => slot(&out, *s),
            Node::Element(s) => ix || slot(&out, *s),
            n => {
                let mut any = false;
                n.parts(&mut |p| any |= out[p as usize]);
                any
            }
        };
    }
    out
}

/// steps for stretches of the elements of a list, each from the element at which it begins; the variable behind the function's own is the
/// number of the element, from 0
pub struct Stretches {
    pub flat: Flat,
    pub from: Vec<usize>,
}

impl Graph {
    /// Functions of the same variables in flat form: their values, one after the other. For each function (and element) one number, or two for
    /// a point or a complex number. To be asked between `begin_reading` and `end_reading`.
    #[cfg(test)]
    pub fn flat(&mut self, codes: &[Rc<Code>], vars: usize) -> Option<Flat> {
        self.walked(|w| codes.iter().try_for_each(|c| { let f = w.asked(c, vars)?; w.whole(f) })).map(|f| f.0)
    }
    /// ... of the first `many` elements where a function gives a list: as few programs as there are ways in which they are made
    pub fn stretches(&mut self, codes: &[Rc<Code>], vars: usize, many: usize) -> Option<Stretches> {
        if many == 0 {
            return None;
        }
        self.walked(|w| {
            let all = codes.iter().map(|c| w.asked(c, vars)).collect::<R<Vec<_>>>()?;
            let (mut todo, mut from) = (vec![(0, many)], vec![]);
            while let Some((a, b)) = todo.pop() {
                let before = w.out.outs.len();
                w.cuts.clear();
                if all.iter().try_for_each(|&f| w.stretch(f, vars as u32, a, b)).is_ok() {
                    from.push(a);
                    continue;
                }
                w.out.outs.truncate(before);
                let mut cuts: Vec<usize> = w.cuts.drain(..).filter(|c| a < *c && *c < b).collect();
                cuts.sort();
                cuts.dedup();
                if cuts.is_empty() {
                    // nothing says where: a function that calls itself so many times as the element says. Each by itself then; what one has worked
                    // out the next ones find again.
                    cuts.extend(a + 1..b);
                }
                if cuts.is_empty() || w.g.failed.is_some() || from.len() + todo.len() + cuts.len() > MOST_WAYS {
                    return Err(Refused);
                }
                cuts.push(b);
                let mut parts = vec![];
                let mut at = a;
                for c in cuts {
                    parts.push((at, c));
                    at = c;
                }
                todo.extend(parts.into_iter().rev());
            }
            Ok(from)
        }).map(|(flat, from)| Stretches { flat, from })
    }
    fn walked<T>(&mut self, act: impl FnOnce(&mut Walk) -> R<T>) -> Option<(Flat, T)> {
        let (failed, base, ix, key) = (self.failed.take(), self.base, self.ix, (self.trail.len(), self.trail_from));
        let mut w = Walk { g: self, out: Flat::default(), seen: HashMap::new(), gone: vec![], frames: vec![], around: vec![], ids: 0, deep: 0, called: HashMap::new(), gave: HashMap::new(), drew: 0, elements: HashMap::new(), epochs: 0, lifted: HashMap::new(), kept: vec![], cuts: vec![], now: None, zero: 0 };
        let y = w.op(Op::Const(0)).and_then(|zero| { w.zero = zero; act(&mut w) });
        let out = std::mem::take(&mut w.out);
        let fine = self.failed.is_none();
        (self.failed, self.base, self.ix, self.trail_from) = (failed, base, ix, key.1);
        self.trail.truncate(key.0);
        y.ok().filter(|_| fine).map(|y| (out, y))
    }
}

impl Walk<'_> {
    /// a function with the places as its arguments
    fn asked(&mut self, code: &Rc<Code>, vars: usize) -> R<usize> {
        let args = (0..vars as u32).map(|v| self.op(Op::Var(v)).map(V::One)).collect::<R<Vec<V>>>()?;
        self.frame(code, args)
    }
    #[cfg(test)]
    fn whole(&mut self, f: usize) -> R<()> {
        let code = self.frames[f].code.clone();
        let ty = code.tys[code.root as usize];
        let v = self.value(f, code.root)?;
        if !ty.is_list() {
            return self.give(&v, ty);
        }
        let (counts, level, _) = self.length(&v)?;
        if level != 0 {
            return Err(Refused);
        }
        for k in 0..counts[0] {
            let one = self.element(&v, &Ix::Known(Rc::new(vec![k]), 0, 0))?;
            self.give(&one, ty.element())?;
        }
        Ok(())
    }
    /// elements `from..to`, which has to be made in one way
    fn stretch(&mut self, f: usize, next: u32, from: usize, to: usize) -> R<()> {
        let code = self.frames[f].code.clone();
        let ty = code.tys[code.root as usize];
        let v = self.value(f, code.root)?;
        if !ty.is_list() {
            return self.give(&v, ty);
        }
        let ix = if to == from + 1 { Ix::Known(Rc::new(vec![from]), 0, 0) } else { Ix::Moving(self.op(Op::Var(next))?, Some(Span { from, to, shift: 0 })) };
        let one = self.element(&v, &ix)?;
        self.give(&one, ty.element())
    }
    fn give(&mut self, v: &V, ty: Ty) -> R<()> {
        if is_pair(ty) {
            let (a, b) = self.pair(v)?;
            self.out.outs.extend([a, b]);
        } else if is_space(ty) {
            let p = self.three(v)?;
            self.out.outs.extend(p);
        } else if ty == Ty::Num {
            let a = self.one(v)?;
            self.out.outs.push(a);
        } else {
            return Err(Refused);
        }
        Ok(())
    }

    fn op(&mut self, op: Op) -> R<Ref> {
        if let Some(&r) = self.seen.get(&op) {
            return Ok(r);
        }
        if self.out.ops.len() >= MOST {
            return Err(Refused);
        }
        let r = self.out.ops.len() as Ref;
        self.out.ops.push(op);
        self.gone.push(false);
        let before = self.seen.insert(op, r);
        if let Some(a) = self.around.last_mut() {
            a.known.push((op, before));
        }
        Ok(r)
    }
    /// a step of its own, also if there is the same one already
    fn fresh(&mut self, op: Op) -> R<Ref> {
        if self.out.ops.len() >= MOST {
            return Err(Refused);
        }
        self.out.ops.push(op);
        self.gone.push(false);
        Ok(self.out.ops.len() as Ref - 1)
    }
    fn number(&mut self, x: f64) -> R<Ref> {
        self.op(Op::Const(x.to_bits()))
    }
    /// a number that may be another one the next time
    fn fact(&mut self, x: f64) -> R<Ref> {
        self.out.given.push(x);
        self.op(Op::Given(self.out.given.len() as u32 - 1))
    }
    fn un(&mut self, op: Un, a: Ref) -> R<Ref> {
        self.op(Op::Un(op, a))
    }
    /// What doesn't hang on the place is worked out here: a point may count its rounds in one of its parts, and by that number an element is taken, or
    /// the last round known.
    fn bin(&mut self, op: Bin, a: Ref, b: Ref) -> R<Ref> {
        if let (true, Some(x), Some(y)) = (matches!(op, Bin::Add | Bin::Sub | Bin::Mul | Bin::Div | Bin::Mod), self.constant(a), self.constant(b)) {
            let v = crate::run::bin(op, float(x), float(y)).v();
            let fixed = [a, b].iter().all(|r| matches!(self.out.ops[*r as usize], Op::Const(_)));
            return if fixed { self.number(v) } else { self.fact(v) };
        }
        self.op(Op::Bin(op, a, b))
    }
    /// what a step gives, if that doesn't hang on the place
    fn constant(&self, r: Ref) -> Option<f64> {
        match self.out.ops[r as usize] { Op::Const(b) => Some(f64::from_bits(b)), Op::Given(k) => Some(self.out.given[k as usize]), _ => None }
    }

    // ---------------------------------------------------------------- frames

    fn frame(&mut self, code: &Rc<Code>, args: Vec<V>) -> R<usize> {
        let params: Vec<bool> = args.iter().map(|a| !matches!(a, V::Known(_))).collect();
        let mut slots: Vec<Option<V>> = args.into_iter().map(Some).collect();
        slots.resize(code.slots.max(slots.len() as u32) as usize, None);
        let chance = code.nodes.iter().any(|n| matches!(n, Node::Random(_) | Node::Shuffle(_)));
        self.frames.push(Frame { code: code.clone(), slots, params: params.len(), ix: Ix::Known(Rc::new(vec![0]), 0, 0), moving: Rc::new(moving(code, &params, false, false)), moving_ix: None, loose: 0, moving_loose: None, chance, epoch: 0, laid: HashMap::new() });
        Ok(self.frames.len() - 1)
    }
    fn moves(&mut self, f: usize, id: Id) -> bool {
        let f = &mut self.frames[f];
        let loose = f.loose > 0;
        if !loose && matches!(f.ix, Ix::Known(..)) {
            return f.moving[id as usize];
        }
        let known = if loose { &mut f.moving_loose } else { &mut f.moving_ix };
        known.get_or_insert_with(|| {
            let params: Vec<bool> = f.slots[..f.params].iter().map(|s| s.as_ref().is_some_and(|v| !matches!(v, V::Known(_)))).collect();
            Rc::new(moving(&f.code, &params, true, loose))
        })[id as usize]
    }
    /// gives the one before
    fn new_epoch(&mut self, f: usize) -> u32 {
        self.epochs += 1;
        std::mem::replace(&mut self.frames[f].epoch, self.epochs)
    }
    fn rounds(&self, level: usize) -> usize {
        self.around[..level].iter().map(|a| a.width).product()
    }
    /// is what was kept still there: made in a loop that isn't over
    fn holds(&self, v: &V) -> bool {
        let within = |level: usize, id: u32| level == 0 || self.around.get(level - 1).is_some_and(|a| a.id == id);
        match v {
            V::Known(k) => within(k.level, k.within),
            V::One(a) | V::Test(a) => !self.gone[*a as usize],
            V::Pair(a, b) => !self.gone[*a as usize] && !self.gone[*b as usize],
            V::Three(p) => p.iter().all(|a| !self.gone[*a as usize]),
            V::Later(_, _, Ix::Known(_, level, id)) | V::All(_, _, Ix::Known(_, level, id)) => within(*level, *id),
            V::Later(_, _, Ix::Moving(r, _)) | V::All(_, _, Ix::Moving(r, _)) => !self.gone[*r as usize],
        }
    }

    // ---------------------------------------------------------------- what doesn't hang on the place

    /// the loops a part hangs on
    fn level_of(&self, f: usize, id: Id, best: &mut (usize, u32)) {
        let frame = &self.frames[f];
        let mut take = |level: usize, id: u32| if level > best.0 { *best = (level, id) };
        let of = |v: &Option<V>| match v { Some(V::Known(k)) => (k.level, k.within), _ => (0, 0) };
        match &frame.code.nodes[id as usize] {
            Node::Slot(s) => { let (l, i) = of(&frame.slots[*s as usize]); take(l, i) }
            Node::Element(s) => {
                let (l, i) = of(&frame.slots[*s as usize]);
                take(l, i);
                if let Ix::Known(_, l, i) = &frame.ix { take(*l, *i) }
            }
            Node::Lazy(s, x) => match &frame.slots[*s as usize] {
                Some(V::Known(k)) if self.holds(&V::Known(k.clone())) => take(k.level, k.within),
                _ => self.level_of(f, *x, best),
            },
            n => n.parts(&mut |p| self.level_of(f, p, best)),
        }
    }
    /// worked out by the evaluator, for every round of the loops it hangs on
    fn known(&mut self, f: usize, id: Id) -> R<V> {
        let code = self.frames[f].code.clone();
        if let Node::Num(n) = code.nodes[id as usize] {
            return Ok(V::Known(Known { of: Rc::new(vec![Val::Num(n)]), level: 0, within: 0, literal: true }));
        }
        let mut at = (0, 0);
        self.level_of(f, id, &mut at);
        let (level, within) = at;
        // numbers drawn in a loop hang on its round in a way that is run.rs's own
        if level > 0 && self.frames[f].chance {
            return Err(Refused);
        }
        let rounds = self.rounds(level);
        let mut all = Vec::with_capacity(rounds);
        let g = &mut *self.g;
        let (base, ix, from) = (g.base, g.ix, g.slots.len());
        for r in 0..rounds {
            g.slots.truncate(from);
            for (s, v) in self.frames[f].slots.iter().enumerate() {
                let v = match v {
                    Some(V::Known(k)) if k.level <= level && (k.level == 0 || self.around[k.level - 1].id == k.within) => {
                        let inner: usize = self.around[k.level..level].iter().map(|a| a.width).product();
                        k.of[r / inner].clone()
                    }
                    _ => Val::None,
                };
                debug_assert_eq!(g.slots.len(), from + s);
                g.slots.push(v);
            }
            g.base = from;
            g.ix = match &self.frames[f].ix {
                Ix::Known(k, l, _) if *l <= level => k[r / self.around[*l..level].iter().map(|a| a.width).product::<usize>()],
                _ => 0,
            };
            all.push(g.val(&code, id));
            if g.failed.is_some() {
                break;
            }
        }
        if level == 0 && self.around.is_empty() {
            // what it needed on the way is needed again
            for (s, v) in self.frames[f].slots.iter_mut().enumerate() {
                if v.is_none() && !matches!(g.slots[from + s], Val::None) {
                    let lazy = code.nodes.iter().any(|n| matches!(n, Node::Lazy(k, _) if *k as usize == s));
                    if lazy {
                        *v = Some(V::Known(Known { of: Rc::new(vec![g.slots[from + s].clone()]), level: 0, within: 0, literal: false }));
                    }
                }
            }
        }
        g.slots.truncate(from);
        (g.base, g.ix) = (base, ix);
        if g.failed.is_some() {
            return Err(Refused);
        }
        Ok(V::Known(Known { of: Rc::new(all), level, within, literal: false }))
    }
    /// a known number as a step: `k`: which of its coordinates
    fn lift(&mut self, v: &Known, k: usize) -> R<Ref> {
        if v.literal && k == 0 {
            return self.number(coordinate(&v.of[0], 0));
        }
        let key = (Rc::as_ptr(&v.of) as usize, k as u8);
        if v.level == 0 {
            if let Some(&r) = self.lifted.get(&key) {
                return Ok(r);
            }
            // the same number in every round and in all loops: it can stand anywhere
            let r = self.fact(coordinate(&v.of[0], k))?;
            if self.around.is_empty() {
                self.lifted.insert(key, r);
                self.kept.push(v.of.clone());
            }
            return Ok(r);
        }
        if let Some(r) = self.counted(v, k)? {
            return Ok(r);
        }
        let t = match self.lifted.get(&(key.0, k as u8 | 16)) {
            Some(&t) => t,
            None => {
                let t = self.table(v.of.iter().map(|v| coordinate(v, k)));
                self.lifted.insert((key.0, k as u8 | 16), t);
                self.kept.push(v.of.clone());
                t
            }
        };
        self.op(Op::Row(t, v.level as u32))
    }
    fn table(&mut self, all: impl Iterator<Item = f64>) -> u32 {
        let from = self.out.rows.len();
        self.out.rows.extend(all);
        self.out.tables.push(Table { from: from as u32, long: (self.out.rows.len() - from) as u32 });
        self.out.tables.len() as u32 - 1
    }
    fn one(&mut self, v: &V) -> R<Ref> {
        match v {
            V::Known(k) if matches!(&k.of[0], Val::Thing(d) if d.space().is_some()) => Err(Refused),
            V::Known(k) => self.lift(k, 0),
            V::One(r) => Ok(*r),
            _ => Err(Refused),
        }
    }
    fn pair(&mut self, v: &V) -> R<(Ref, Ref)> {
        match v {
            V::Known(k) => Ok((self.lift(k, 0)?, self.lift(k, 1)?)),
            V::Pair(a, b) => Ok((*a, *b)),
            V::One(a) => Ok((*a, self.zero)),
            _ => Err(Refused),
        }
    }
    fn three(&mut self, v: &V) -> R<[Ref; 3]> {
        match v {
            V::Known(k) if k.of.iter().all(|v| matches!(v, Val::Thing(d) if d.space().is_some())) => Ok([self.lift(k, 0)?, self.lift(k, 1)?, self.lift(k, 2)?]),
            V::Three(p) => Ok(*p),
            _ => Err(Refused),
        }
    }
    fn num(&mut self, f: usize, id: Id) -> R<Ref> {
        let v = self.value(f, id)?;
        self.one(&v)
    }
    fn two(&mut self, f: usize, id: Id) -> R<(Ref, Ref)> {
        let v = self.value(f, id)?;
        self.pair(&v)
    }

    // ---------------------------------------------------------------- values

    fn value(&mut self, f: usize, id: Id) -> R<V> {
        let code = self.frames[f].code.clone();
        let ty = code.tys[id as usize];
        if ty == Ty::Cond {
            return self.test(f, id);
        }
        let node = &code.nodes[id as usize];
        // a number among complex ones: its other half is nothing, whatever the number is
        if let Node::Extra(k, args) = node {
            if crate::extra::ALL[*k].name == " z" && code.tys[args[0] as usize] == Ty::Num {
                return Ok(V::Pair(self.num(f, args[0])?, self.zero));
            }
        }
        if let Node::Lazy(s, x) = node {
            if let Some(v) = self.frames[f].slots[*s as usize].clone().filter(|v| self.holds(v)) {
                return Ok(v);
            }
            for n in code.beneath(*x, |_, s| self.frames[f].slots[s as usize].as_ref().is_some_and(|v| self.holds(v))) {
                self.value(f, n)?;
            }
            let v = self.value(f, *x)?;
            self.frames[f].slots[*s as usize] = Some(v.clone());
            return Ok(v);
        }
        if !self.moves(f, id) {
            return self.known(f, id);
        }
        Ok(match node {
            Node::Slot(s) => self.frames[f].slots[*s as usize].clone().ok_or(Refused)?,
            Node::Element(s) => {
                let (l, ix) = (self.frames[f].slots[*s as usize].clone().ok_or(Refused)?, self.frames[f].ix.clone());
                self.element(&l, &ix)?
            }
            Node::Un(op, a) => {
                let a = self.num(f, *a)?;
                V::One(self.un(*op, a)?)
            }
            Node::Bin(op, a, b) => V::One(self.two_numbers(f, *op, *a, *b)?),
            Node::If(q, a, b) => {
                let q = self.test(f, *q)?;
                if let V::Known(k) = &q {
                    let yes = |v: &Val| v.num().v() == 1.0;
                    if k.of.iter().all(|v| yes(v) == yes(&k.of[0])) {
                        return self.value(f, if yes(&k.of[0]) { *a } else { *b });
                    }
                }
                if ty.is_list() {
                    return Ok(self.later(f, id));
                }
                if self.leads_on(&code, *a) || self.leads_on(&code, *b) {
                    return self.followed(f, id);
                }
                let q = self.sure(&q)?;
                let (a, b) = (self.value(f, *a)?, self.value(f, *b)?);
                self.choose(q, &a, &b, ty)?
            }
            Node::Call(..) => self.followed(f, id)?,
            Node::MakePoint(a, b) => V::Pair(self.num(f, *a)?, self.num(f, *b)?),
            Node::X(p) => V::One(self.two(f, *p)?.0),
            Node::Y(p) => V::One(self.two(f, *p)?.1),
            Node::PointAdd(a, b) | Node::PointSub(a, b) => {
                let (a, b) = (self.two(f, *a)?, self.two(f, *b)?);
                let op = if matches!(node, Node::PointAdd(..)) { Bin::Add } else { Bin::Sub };
                V::Pair(self.bin(op, a.0, b.0)?, self.bin(op, a.1, b.1)?)
            }
            Node::PointMul(a, k) | Node::PointDiv(a, k) => {
                let (a, k) = (self.two(f, *a)?, self.num(f, *k)?);
                let op = if matches!(node, Node::PointMul(..)) { Bin::Mul } else { Bin::Div };
                V::Pair(self.bin(op, a.0, k)?, self.bin(op, a.1, k)?)
            }
            Node::Dot(a, b) => {
                let (a, b) = (self.two(f, *a)?, self.two(f, *b)?);
                let (x, y) = (self.bin(Bin::Mul, a.0, b.0)?, self.bin(Bin::Mul, a.1, b.1)?);
                V::One(self.bin(Bin::Add, x, y)?)
            }
            Node::Far(a, b) => {
                let (a, b) = (self.two(f, *a)?, self.two(f, *b)?);
                let (x, y) = (self.bin(Bin::Sub, a.0, b.0)?, self.bin(Bin::Sub, a.1, b.1)?);
                V::One(self.op(Op::Long(x, y))?)
            }
            Node::Norm(a) => {
                let a = self.two(f, *a)?;
                V::One(self.op(Op::Long(a.0, a.1))?)
            }
            Node::At(l, i) => {
                let i = self.value(f, *i)?;
                let l = self.value(f, *l)?;
                let ix = match &i {
                    V::Known(k) => Ix::Known(Rc::new(k.of.iter().map(|v| { let x = (v.num().v()).floor(); if (1.0..1e9).contains(&x) { x as usize - 1 } else { usize::MAX } }).collect()), k.level, k.within),
                    v => {
                        let (i, one) = (self.one(v)?, self.number(1.0)?);
                        if let Some(x) = self.constant(i).map(f64::floor) {
                            Ix::Known(Rc::new(vec![if (1.0..1e9).contains(&x) { x as usize - 1 } else { usize::MAX }]), 0, 0)
                        } else {
                            let i = self.un(Un::Floor, i)?;
                            Ix::Moving(self.bin(Bin::Sub, i, one)?, None)
                        }
                    }
                };
                self.element(&l, &ix)?
            }
            Node::Length(l) => {
                let l = self.value(f, *l)?;
                if let Some(n) = self.moving_length(&l)? {
                    return Ok(V::One(n));
                }
                let (n, level, within) = self.length(&l)?;
                V::Known(Known { of: Rc::new(n.iter().map(|&n| Val::Num(num::int(n))).collect()), level, within, literal: false })
            }
            Node::Fold(how, l) => {
                let l = self.value(f, *l)?;
                self.fold(*how, &l, ty)?
            }
            Node::Big(b) if !ty.is_list() => self.big(f, b, ty, None)?,
            Node::Extra(k, args) => self.extra(f, *k, args, ty)?,
            Node::Undefined if !ty.is_list() => self.undefined(ty)?,
            _ if ty.is_list() => self.later(f, id),
            _ => return Err(Refused),
        })
    }
    fn later(&self, f: usize, id: Id) -> V {
        V::Later(f, id, self.frames[f].ix.clone())
    }
    fn undefined(&mut self, ty: Ty) -> R<V> {
        let n = self.number(f64::NAN)?;
        Ok(if is_space(ty) { V::Three([n; 3]) } else if is_pair(ty) { V::Pair(n, n) } else { V::One(n) })
    }
    fn choose(&mut self, q: Ref, a: &V, b: &V, ty: Ty) -> R<V> {
        if is_pair(ty) {
            let (a, b) = (self.pair(a)?, self.pair(b)?);
            return Ok(V::Pair(self.op(Op::Choose(q, a.0, b.0))?, self.op(Op::Choose(q, a.1, b.1))?));
        }
        if is_space(ty) {
            let (a, b) = (self.three(a)?, self.three(b)?);
            return self.sides(|w, k| w.op(Op::Choose(q, a[k], b[k])));
        }
        let (a, b) = (self.one(a)?, self.one(b)?);
        Ok(V::One(self.op(Op::Choose(q, a, b))?))
    }
    /// a point in space, side by side
    fn sides(&mut self, mut of: impl FnMut(&mut Self, usize) -> R<Ref>) -> R<V> {
        Ok(V::Three([of(self, 0)?, of(self, 1)?, of(self, 2)?]))
    }
    /// what is done with points in space
    fn in_space(&mut self, f: usize, name: &str, args: &[Id]) -> R<Option<V>> {
        let op = match name { " s+s" => Bin::Add, " s-s" => Bin::Sub, " s*n" | " s.s" | " sxs" => Bin::Mul, " s/n" => Bin::Div, _ => Bin::Pow };
        Ok(Some(match name {
            " space" => { let p = [self.num(f, args[0])?, self.num(f, args[1])?, self.num(f, args[2])?]; V::Three(p) }
            " sx" | " sy" | " sz" => { let v = self.value(f, args[0])?; V::One(self.three(&v)?[(name.as_bytes()[2] - b'x') as usize]) }
            " s*n" | " s/n" => {
                let v = self.value(f, args[0])?;
                let (a, n) = (self.three(&v)?, self.num(f, args[1])?);
                self.sides(|w, k| w.bin(op, a[k], n))?
            }
            " s+s" | " s-s" | " s.s" | " sxs" => {
                let (a, b) = (self.value(f, args[0])?, self.value(f, args[1])?);
                let (a, b) = (self.three(&a)?, self.three(&b)?);
                match name {
                    " s.s" => {
                        let (x, y, z) = (self.bin(op, a[0], b[0])?, self.bin(op, a[1], b[1])?, self.bin(op, a[2], b[2])?);
                        let y = self.bin(Bin::Add, x, y)?;
                        V::One(self.bin(Bin::Add, y, z)?)
                    }
                    " sxs" => self.sides(|w, k| {
                        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
                        let (p, q) = (w.bin(op, a[i], b[j])?, w.bin(op, a[j], b[i])?);
                        w.bin(Bin::Sub, p, q)
                    })?,
                    _ => self.sides(|w, k| w.bin(op, a[k], b[k]))?,
                }
            }
            _ => return Ok(None),
        }))
    }
    /// is this a call, or one after some conditions?
    fn leads_on(&self, code: &Code, id: Id) -> bool {
        match &code.nodes[id as usize] {
            Node::Call(..) => true,
            Node::If(_, a, b) if !code.tys[id as usize].is_list() => self.leads_on(code, *b) || self.leads_on(code, *a),
            _ => false,
        }
    }
    /// A call, or conditions with one behind them. Where a function gives just what its next call gives, as most that repeat something do, that
    /// goes on in a loop: in a page there is no room for hundreds of calls inside each other.
    fn followed(&mut self, mut f: usize, mut id: Id) -> R<V> {
        enum Then {
            /// the other side of a condition: which it is
            Choose(Ref, V, bool, Ty),
            /// what this call gives is remembered
            Gave(usize, u32),
        }
        let mut then = vec![];
        let mut calls = 0;
        let mut last = loop {
            let code = self.frames[f].code.clone();
            let ty = code.tys[id as usize];
            match &code.nodes[id as usize] {
                Node::If(q, a, b) if !ty.is_list() && self.moves(f, id) => {
                    let q = self.test(f, *q)?;
                    if let V::Known(k) = &q {
                        let yes = |v: &Val| v.num().v() == 1.0;
                        if k.of.iter().all(|v| yes(v) == yes(&k.of[0])) {
                            id = if yes(&k.of[0]) { *a } else { *b };
                            continue;
                        }
                    }
                    let q = self.sure(&q)?;
                    let first = !self.leads_on(&code, *b) && self.leads_on(&code, *a);
                    let (now, on) = if first { (*b, *a) } else { (*a, *b) };
                    let other = self.value(f, now)?;
                    then.push(Then::Choose(q, other, first, ty));
                    id = on;
                }
                Node::Call(c, args) if self.moves(f, id) => {
                    let args = args.iter().map(|&a| self.value(f, a)).collect::<R<Vec<V>>>()?;
                    let (to, again) = match self.enter(*c, args)? {
                        Ok(v) => break v,
                        Err(to) => to,
                    };
                    calls += 1;
                    if calls > MOST_CALLS {
                        return Err(Refused);
                    }
                    self.drew += self.frames[to].chance as u32;
                    if again {
                        then.push(Then::Gave(to, self.drew - self.frames[to].chance as u32));
                    }
                    (f, id) = (to, self.frames[to].code.root);
                }
                _ => {
                    if self.deep >= DEEPEST {
                        return Err(Refused);
                    }
                    self.deep += 1;
                    let v = self.value(f, id);
                    self.deep -= 1;
                    break v?;
                }
            }
        };
        while let Some(t) = then.pop() {
            match t {
                Then::Choose(q, v, first, ty) => last = if first { self.choose(q, &last, &v, ty)? } else { self.choose(q, &v, &last, ty)? },
                Then::Gave(f, drew) => if self.drew == drew { self.gave.insert(f, last.clone()); },
            }
        }
        Ok(last)
    }
    /// what a call gives if it is known already, or the frame it runs in and whether to remember it
    fn enter(&mut self, code: u32, args: Vec<V>) -> R<Result<V, (usize, bool)>> {
        // the same call again: what it worked out on the way is still there
        let mut key = Some(vec![]);
        for a in &args {
            let one = match a {
                // a list that is made the same way
                V::Later(f, id, Ix::Known(k, 0, _)) if !self.frames[*f].chance => (4, (*f as u64) << 32 | *id as u64, (self.frames[*f].epoch as u64) << 32 | k[0] as u32 as u64),
                V::One(r) => (0, *r as u64, 0),
                V::Pair(a, b) => (1, *a as u64, *b as u64),
                V::Three([a, b, c]) => (5, (*a as u64) << 32 | *b as u64, *c as u64),
                V::Known(k) if k.level == 0 => match &k.of[0] {
                    Val::Num(n) => (2, n.n.to_bits(), n.d.to_bits()),
                    Val::Point(p) => (3, p[0].v().to_bits(), p[1].v().to_bits()),
                    _ => { key = None; break }
                },
                _ => { key = None; break }
            };
            key.as_mut().unwrap().push(one);
        }
        let again = key.is_some();
        let known = key.as_ref().and_then(|k| self.called.get(&(code, k.clone()))).copied();
        if let Some(v) = known.and_then(|f| self.gave.get(&f)).filter(|v| self.holds(v)) {
            return Ok(Ok(v.clone()));
        }
        let f = match known {
            Some(f) => f,
            None => {
                let c = self.g.codes[code as usize].clone();
                let f = self.frame(&c, args)?;
                if let Some(k) = key {
                    self.called.insert((code, k), f);
                }
                f
            }
        };
        Ok(Err((f, again)))
    }

    fn two_numbers(&mut self, f: usize, op: Bin, a: Id, b: Id) -> R<Ref> {
        let x = self.num(f, a)?;
        let y = self.value(f, b)?;
        if op == Bin::Pow {
            if let V::Known(k) = &y {
                let kind = |n: num::Num| if n.d == 1.0 { 0 } else if n.d == 0.0 || n.d % 2.0 == 0.0 { 1 } else if n.n % 2.0 == 0.0 { 2 } else { 3 };
                let n = k.of[0].num();
                if k.literal && n.d == 1.0 && n.n.abs() <= 1024.0 {
                    return self.op(Op::Whole(x, n.n as i32));
                }
                let root = if k.of.iter().all(|v| matches!(kind(v.num()), 0 | 1)) { Root::Even } else if k.of.iter().all(|v| kind(v.num()) == 2) { Root::Same } else if k.of.iter().all(|v| kind(v.num()) == 3) { Root::Opposite } else { return Err(Refused) };
                let y = self.one(&y)?;
                return self.op(Op::Power(x, y, root));
            }
            let y = self.one(&y)?;
            // as a fraction, 1/3 has roots of negative numbers that 0.333 has not
            if self.kind(y, 0) == Exact::Fraction {
                // each by itself then
                if let Ix::Moving(_, Some(s)) = &self.frames[f].ix {
                    self.cuts.extend(s.from + s.shift + 1..s.to + s.shift);
                }
                return Err(Refused);
            }
            return self.op(Op::Power(x, y, Root::Even));
        }
        let y = self.one(&y)?;
        self.bin(op, x, y)
    }

    /// what the evaluator would count a step's numbers as
    fn kind(&self, r: Ref, deep: u32) -> Exact {
        if deep > 20 {
            return Exact::Fraction;
        }
        let of = |x: f64| if x.fract() == 0.0 { Exact::Whole } else { Exact::Fraction };
        match self.out.ops[r as usize] {
            Op::Const(b) => of(f64::from_bits(b)),
            Op::Given(k) => of(self.out.given[k as usize]),
            Op::Row(t, _) | Op::Pick(t, _) => {
                let t = self.out.tables[t as usize];
                self.out.rows[t.from as usize..(t.from + t.long) as usize].iter().map(|x| of(*x)).max().unwrap_or(Exact::Whole)
            }
            Op::Var(_) | Op::Extra(..) | Op::Long(..) | Op::Power(..) => Exact::Float,
            Op::Un(Un::Neg | Un::Abs, a) | Op::Whole(a, _) => self.kind(a, deep + 1),
            Op::Un(Un::Floor | Un::Ceil | Un::Round | Un::Sign, _) | Op::Round(_) => Exact::Whole,
            Op::Un(..) | Op::Bin(Bin::Arctan2, ..) => Exact::Float,
            Op::Bin(op, a, b) => match (self.kind(a, deep + 1), self.kind(b, deep + 1)) {
                (Exact::Float, _) | (_, Exact::Float) if matches!(op, Bin::Add | Bin::Sub | Bin::Mul | Bin::Div) => Exact::Float,
                (Exact::Whole, Exact::Whole) if op != Bin::Div => Exact::Whole,
                _ => Exact::Fraction,
            },
            Op::Choose(_, a, b) => match (self.kind(a, deep + 1), self.kind(b, deep + 1)) { (a, b) if a == b => a, _ => Exact::Fraction },
            _ => Exact::Fraction,
        }
    }

    // ---------------------------------------------------------------- conditions

    fn sure(&mut self, v: &V) -> R<Ref> {
        match v {
            V::Test(r) => Ok(*r),
            V::Known(k) => {
                let (x, one) = (self.lift(k, 0)?, self.number(1.0)?);
                self.op(Op::Test(Cmp::Eq, x, one))
            }
            _ => Err(Refused),
        }
    }
    /// known: 1 or 0 for each round
    fn test(&mut self, f: usize, id: Id) -> R<V> {
        let code = self.frames[f].code.clone();
        // both sides for the rounds of the one that hangs on more loops
        let together = |w: &Self, a: &Known, b: &Known, how: &dyn Fn(f64, f64) -> bool| {
            let (level, within) = if a.level >= b.level { (a.level, a.within) } else { (b.level, b.within) };
            let at = |k: &Known, r: usize| k.of[r / w.around[k.level..level].iter().map(|a| a.width).product::<usize>()].num().v();
            let of = (0..w.rounds(level)).map(|r| Val::Num(num::int(how(at(a, r), at(b, r)) as usize))).collect();
            V::Known(Known { of: Rc::new(of), level, within, literal: false })
        };
        Ok(match &code.nodes[id as usize] {
            Node::Compare(op, a, b) => {
                let (a, b) = (self.value(f, *a)?, self.value(f, *b)?);
                if let (V::Known(a), V::Known(b)) = (&a, &b) {
                    return Ok(together(self, a, b, &|a, b| compare(*op, a, b)));
                }
                let (a, b) = (self.one(&a)?, self.one(&b)?);
                if let (Some(a), Some(b)) = (self.constant(a), self.constant(b)) {
                    return Ok(V::Known(Known { of: Rc::new(vec![Val::Num(num::int(compare(*op, a, b) as usize))]), level: 0, within: 0, literal: false }));
                }
                V::Test(self.op(Op::Test(*op, a, b))?)
            }
            Node::And(a, b) | Node::Or(a, b) => {
                let and = matches!(code.nodes[id as usize], Node::And(..));
                let a = self.test(f, *a)?;
                // one side can settle it
                if let V::Known(k) = &a {
                    if k.of.iter().all(|v| (v.num().v() == 1.0) != and) {
                        return Ok(a);
                    }
                }
                let b = self.test(f, *b)?;
                if let (V::Known(a), V::Known(b)) = (&a, &b) {
                    return Ok(together(self, a, b, &|a, b| if and { a == 1.0 && b == 1.0 } else { a == 1.0 || b == 1.0 }));
                }
                let (a, b) = (self.sure(&a)?, self.sure(&b)?);
                V::Test(self.op(if and { Op::And(a, b) } else { Op::Or(a, b) })?)
            }
            Node::Extra(k, args) if crate::extra::ALL[*k].name == " z=" => {
                let (a, b) = (self.two(f, args[0])?, self.two(f, args[1])?);
                let (x, y) = (self.op(Op::Test(Cmp::Eq, a.0, b.0))?, self.op(Op::Test(Cmp::Eq, a.1, b.1))?);
                V::Test(self.op(Op::And(x, y))?)
            }
            Node::Extra(..) if !self.moves(f, id) => self.known(f, id)?,
            _ => return Err(Refused),
        })
    }

    // ---------------------------------------------------------------- lists

    /// how long a list is, for each round of so many loops
    fn length(&mut self, l: &V) -> R<(Vec<usize>, usize, u32)> {
        let (f, id, ix) = match l {
            V::Known(k) => return Ok((k.of.iter().map(|v| v.len()).collect(), k.level, k.within)),
            V::Later(f, id, ix) => (*f, *id, ix.clone()),
            V::All(f, id, ix) => return self.all_length(*f, *id, ix),
            _ => return Err(Refused),
        };
        let code = self.frames[f].code.clone();
        let join = |w: &Self, all: Vec<(Vec<usize>, usize, u32)>, how: &dyn Fn(usize, usize) -> usize| -> R<(Vec<usize>, usize, u32)> {
            let Some(most) = all.iter().max_by_key(|a| a.1).cloned() else { return Ok((vec![0], 0, 0)) };
            let of = (0..w.rounds(most.1)).map(|r| all.iter().map(|a| a.0[r / w.around[a.1..most.1].iter().map(|a| a.width).product::<usize>()]).reduce(how).unwrap()).collect();
            Ok((of, most.1, most.2))
        };
        match &code.nodes[id as usize] {
            Node::Map(m) => {
                self.lay(f, &m.sources, &ix)?;
                let all = m.sources.iter().map(|s| { let v = self.frames[f].slots[s.0 as usize].clone().ok_or(Refused)?; self.length(&v) }).collect::<R<Vec<_>>>()?;
                join(self, all, &usize::min)
            }
            Node::For(l) => {
                let all = l.vars.iter().map(|v| { let v = self.value(f, v.1)?; self.length(&v) }).collect::<R<Vec<_>>>()?;
                join(self, all, &|a, b| a * b)
            }
            Node::MakeList(xs) => Ok((vec![xs.len()], 0, 0)),
            Node::Join(xs) => {
                let mut all = vec![];
                for &x in xs.iter() {
                    let ty = code.tys[x as usize];
                    all.push(if ty.is_list() || ty == Ty::Empty { let v = self.value(f, x)?; self.length(&v)? } else { (vec![1], 0, 0) });
                }
                join(self, all, &|a, b| a + b)
            }
            Node::Fill(_, l) => { let v = self.value(f, *l)?; self.length(&v) }
            Node::Big(b) => self.big_length(f, b, &ix),
            Node::Sort(l) | Node::SortBy(l, _) => { let v = self.with_ix(f, ix, |w| w.value(f, *l))?; self.length(&v) }
            Node::If(_, a, b) => {
                let (a, b) = (self.value(f, *a)?, self.value(f, *b)?);
                let (a, b) = (self.length(&a)?, self.length(&b)?);
                if a.0 == b.0 && a.1 == b.1 { Ok(a) } else { Err(Refused) }
            }
            _ => Err(Refused),
        }
    }
    /// the lists a loop runs over, into their slots
    fn lay(&mut self, f: usize, sources: &[(u32, Id)], ix: &Ix) -> R<()> {
        for &(s, l) in sources {
            let epoch = self.frames[f].epoch;
            if self.frames[f].laid.get(&s) == Some(&epoch) && self.frames[f].slots[s as usize].as_ref().is_some_and(|v| self.holds(v)) {
                continue;
            }
            let before = std::mem::replace(&mut self.frames[f].ix, ix.clone());
            let v = self.value(f, l);
            self.frames[f].ix = before;
            self.frames[f].slots[s as usize] = Some(v?);
            self.frames[f].laid.insert(s, epoch);
        }
        Ok(())
    }
    /// The element of each round, all of one place in the list: which
    fn same(ix: &Ix) -> Option<usize> {
        match ix { Ix::Known(k, _, _) if k.iter().all(|i| *i == k[0]) => Some(k[0]), _ => None }
    }
    fn element(&mut self, l: &V, ix: &Ix) -> R<V> {
        let key = match (l, ix) {
            (V::Later(f, id, Ix::Known(own, 0, _)), Ix::Known(at, 0, _)) => (*f, self.frames[*f].epoch, *id, own[0], at[0]),
            _ => return self.new_element(l, ix),
        };
        if let Some(v) = self.elements.get(&key).filter(|v| self.holds(v)) {
            return Ok(v.clone());
        }
        let drew = self.drew;
        let v = self.new_element(l, ix)?;
        if self.drew == drew && !self.frames[key.0].chance {
            self.elements.insert(key, v.clone());
        }
        Ok(v)
    }
    fn new_element(&mut self, l: &V, ix: &Ix) -> R<V> {
        let (f, id, own) = match l {
            V::Known(k) => {
                let Ix::Known(at, level, within) = ix else {
                    let Ix::Moving(i, _) = ix else { return Err(Refused) };
                    if k.level > 0 {
                        return Err(Refused);
                    }
                    return self.pick(&k.of, *i);
                };
                let (most, id) = if k.level >= *level { (k.level, k.within) } else { (*level, *within) };
                let inner = |w: &Self, l: usize| w.around[l..most].iter().map(|a| a.width).product::<usize>();
                let (a, b) = (inner(self, k.level), inner(self, *level));
                let of = (0..self.rounds(most)).map(|r| k.of[r / a].at(at[r / b])).collect();
                return Ok(V::Known(Known { of: Rc::new(of), level: most, within: id, literal: false }));
            }
            V::Later(f, id, own) => (*f, *id, own.clone()),
            V::All(f, id, own) => return self.all_element(*f, *id, own, ix),
            _ => return Err(Refused),
        };
        let code = self.frames[f].code.clone();
        let ty = code.tys[id as usize].element();
        match &code.nodes[id as usize] {
            Node::Map(m) => {
                self.lay(f, &m.sources, &own)?;
                let mut edge = None;
                match ix {
                    Ix::Known(at, level, _) => {
                        let (n, l, _) = self.length(l)?;
                        if *level == 0 && l == 0 && at[0] >= n[0] {
                            return self.undefined(ty);
                        }
                        // (loops never go beyond the end)
                    }
                    Ix::Moving(_, Some(_)) => {}
                    Ix::Moving(i, None) => {
                        let (n, level, _) = self.length(l)?;
                        if level > 0 {
                            return Err(Refused);
                        }
                        let n = self.fact(n[0] as f64)?;
                        let (a, b) = (self.op(Op::Test(Cmp::Ge, *i, self.zero))?, self.op(Op::Test(Cmp::Lt, *i, n))?);
                        edge = Some(self.op(Op::And(a, b))?);
                    }
                }
                let before = std::mem::replace(&mut self.frames[f].ix, ix.clone());
                let v = self.value(f, m.body);
                self.frames[f].ix = before;
                let v = v?;
                match edge {
                    Some(q) => { let u = self.undefined(ty)?; self.choose(q, &v, &u, ty) }
                    None => Ok(v),
                }
            }
            Node::For(l) => {
                if self.frames[f].chance {
                    return Err(Refused);
                }
                let lists = l.vars.iter().map(|v| self.value(f, v.1)).collect::<R<Vec<V>>>()?;
                let mut rest = ix.clone();
                let mut now = vec![];
                for (nth, list) in lists.iter().enumerate() {
                    let (n, deep, _) = self.length(list)?;
                    let own = match &rest {
                        Ix::Known(at, level, within) => {
                            if deep > *level {
                                return Err(Refused);
                            }
                            let inner: usize = self.around[deep..*level].iter().map(|a| a.width).product();
                            let part = |how: &dyn Fn(usize, usize) -> usize| Ix::Known(Rc::new(at.iter().enumerate().map(|(r, i)| how(*i, n[r / inner].max(1))).collect()), *level, *within);
                            let own = part(&|i, n| i % n);
                            rest = part(&|i, n| i / n);
                            own
                        }
                        // the last takes what is left, and finds nothing beyond its end
                        Ix::Moving(i, _) if nth + 1 == lists.len() => Ix::Moving(*i, None),
                        Ix::Moving(i, _) => {
                            if deep > 0 {
                                return Err(Refused);
                            }
                            let (i, n) = (*i, self.fact(n[0].max(1) as f64)?);
                            let (own, by) = (self.bin(Bin::Mod, i, n)?, self.bin(Bin::Div, i, n)?);
                            rest = Ix::Moving(self.un(Un::Floor, by)?, None);
                            Ix::Moving(own, None)
                        }
                    };
                    now.push(self.element(list, &own)?);
                }
                let epoch = self.new_epoch(f);
                for &s in &l.lazy {
                    self.frames[f].slots[s as usize] = None;
                }
                for (v, x) in l.vars.iter().zip(now) {
                    self.frames[f].slots[v.0 as usize] = Some(x);
                }
                let loose = matches!(ix, Ix::Moving(..)) as u32;
                self.frames[f].loose += loose;
                let v = self.value(f, l.body);
                self.frames[f].loose -= loose;
                self.frames[f].epoch = epoch;
                for &s in l.lazy.iter().chain(l.vars.iter().map(|v| &v.0)) {
                    self.frames[f].slots[s as usize] = None;
                }
                v
            }
            Node::MakeList(xs) => {
                if let Ix::Moving(_, Some(s)) = ix {
                    self.cuts.extend(s.from + s.shift + 1..s.to + s.shift);
                }
                let k = Self::same(ix).ok_or(Refused)?;
                match xs.get(k) { Some(&x) => self.with_ix(f, own, |w| w.value(f, x)), None => self.undefined(ty) }
            }
            Node::Join(xs) => {
                if let Ix::Moving(i, Some(s)) = ix {
                    if s.to == 0 {
                        return Err(Refused);
                    }
                    let mut at = 0;
                    for &x in xs.iter() {
                        let v = self.with_ix(f, own.clone(), |w| w.value(f, x))?;
                        let t = code.tys[x as usize];
                        let n = if t.is_list() || t == Ty::Empty { let (n, level, _) = self.length(&v)?; if level > 0 { return Err(Refused) } n[0] } else { 1 };
                        if s.from >= at && s.to <= at + n {
                            if s.to == s.from + 1 {
                                return if t.is_list() { self.element(&v, &Ix::Known(Rc::new(vec![s.from - at]), 0, 0)) } else { Ok(v) };
                            }
                            let by = self.fact(at as f64)?;
                            let i = self.bin(Bin::Sub, *i, by)?;
                            return self.element(&v, &Ix::Moving(i, Some(Span { from: s.from - at, to: s.to - at, shift: s.shift + at })));
                        }
                        at += n;
                        if s.from < at && at < s.to {
                            self.cuts.push(at + s.shift);
                        }
                    }
                    return Err(Refused);
                }
                let mut k = Self::same(ix).ok_or(Refused)?;
                for &x in xs.iter() {
                    let v = self.with_ix(f, own.clone(), |w| w.value(f, x))?;
                    let t = code.tys[x as usize];
                    let n = if t.is_list() || t == Ty::Empty { let (n, level, _) = self.length(&v)?; if level > 0 { return Err(Refused) } n[0] } else { 1 };
                    if k < n {
                        return if t.is_list() { self.element(&v, &Ix::Known(Rc::new(vec![k]), 0, 0)) } else { Ok(v) };
                    }
                    k -= n;
                }
                self.undefined(ty)
            }
            Node::Fill(v, _) => self.with_ix(f, own, |w| w.value(f, *v)),
            Node::Big(b) => self.with_ix(f, own, |w| w.big(f, b, ty, Some(ix))),
            Node::Range(..) => self.range_element(l, ix),
            Node::Sort(_) | Node::SortBy(..) => self.sorted_element(l, ix),
            Node::Filter(..) => self.kept_element(l, ix, ty),
            Node::If(q, a, b) => {
                let (q, a, b) = self.with_ix(f, own, |w| Ok((w.test(f, *q)?, w.value(f, *a)?, w.value(f, *b)?)))?;
                let q = self.sure(&q)?;
                let (a, b) = (self.element(&a, ix)?, self.element(&b, ix)?);
                self.choose(q, &a, &b, ty)
            }
            _ => Err(Refused),
        }
    }
    fn with_ix<T>(&mut self, f: usize, ix: Ix, act: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let before = std::mem::replace(&mut self.frames[f].ix, ix);
        let y = act(self);
        self.frames[f].ix = before;
        y
    }
    /// an element of a known list, by a number that hangs on the place
    fn pick(&mut self, of: &Rc<Vec<Val>>, i: Ref) -> R<V> {
        let list = of[0].clone();
        let two = match &list { Val::Nums(_) => false, Val::Points(_) => true, Val::Things(l) if l.first().is_some_and(|d| d.is_complex()) => true, _ => return Err(Refused) };
        let mut at = |k: usize| -> R<Ref> {
            let key = (Rc::as_ptr(of) as usize, k as u8 | 32);
            let t = match self.lifted.get(&key) {
                Some(&t) => t,
                None => {
                    let t = self.table((0..list.len()).map(|n| coordinate(&list.at(n), k)));
                    self.lifted.insert(key, t);
                    self.kept.push(of.clone());
                    t
                }
            };
            self.op(Op::Pick(t, i))
        };
        Ok(if two { V::Pair(at(0)?, at(1)?) } else { V::One(at(0)?) })
    }
    /// can it be gone through by a loop, the same steps for every element?
    fn even(&mut self, l: &V) -> R<bool> {
        let (V::Later(f, id, own) | V::All(f, id, own)) = l else { return Ok(true) };
        let (f, code) = (*f, self.frames[*f].code.clone());
        let sources: Vec<V> = match &code.nodes[*id as usize] {
            Node::Map(m) => {
                self.lay(f, &m.sources, own)?;
                m.sources.iter().filter_map(|s| self.frames[f].slots[s.0 as usize].clone()).collect()
            }
            Node::For(l) => l.vars.iter().map(|v| self.value(f, v.1)).collect::<R<Vec<V>>>()?,
            Node::Filter(m, _) => {
                self.lay(f, &m.sources, own)?;
                m.sources.iter().filter_map(|s| self.frames[f].slots[s.0 as usize].clone()).collect()
            }
            Node::Fill(..) | Node::Big(..) | Node::Range(..) => vec![],
            _ => return Ok(false),
        };
        for s in sources {
            if !self.even(&s)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // ---------------------------------------------------------------- loops

    /// the next one and what there was so far
    fn joined(&mut self, op: Bin, x: &V, y: &V, ty: Ty) -> R<V> {
        if !is_pair(ty) {
            let (x, y) = (self.one(x)?, self.one(y)?);
            return Ok(V::One(if matches!(op, Bin::Min | Bin::Max) { self.bin(op, x, y)? } else { self.bin(op, y, x)? }));
        }
        let (x, y) = (self.pair(x)?, self.pair(y)?);
        Ok(match op {
            Bin::Add => V::Pair(self.bin(op, y.0, x.0)?, self.bin(op, y.1, x.1)?),
            Bin::Mul => { let (a, b) = self.z_mul(y, x)?; V::Pair(a, b) }
            _ => return Err(Refused),
        })
    }
    // ---------------------------------------------------------------- functions of extra.rs

    fn z_mul(&mut self, a: (Ref, Ref), b: (Ref, Ref)) -> R<(Ref, Ref)> {
        for (a, b) in [(a, b), (b, a)] {
            if b.1 == self.zero {
                return Ok((self.bin(Bin::Mul, a.0, b.0)?, self.bin(Bin::Mul, a.1, b.0)?));
            }
        }
        let (x, y) = (self.bin(Bin::Mul, a.0, b.0)?, self.bin(Bin::Mul, a.1, b.1)?);
        let (p, q) = (self.bin(Bin::Mul, a.0, b.1)?, self.bin(Bin::Mul, a.1, b.0)?);
        Ok((self.bin(Bin::Sub, x, y)?, self.bin(Bin::Add, p, q)?))
    }
    fn z_ln(&mut self, a: (Ref, Ref)) -> R<(Ref, Ref)> {
        let l = self.op(Op::Long(a.0, a.1))?;
        Ok((self.un(Un::Ln, l)?, self.bin(Bin::Arctan2, a.1, a.0)?))
    }
    fn z_exp(&mut self, a: (Ref, Ref)) -> R<(Ref, Ref)> {
        let r = self.un(Un::Exp, a.0)?;
        if a.1 == self.zero {
            return Ok((r, a.1));
        }
        let (c, s) = (self.un(Un::Cos, a.1)?, self.un(Un::Sin, a.1)?);
        Ok((self.bin(Bin::Mul, r, c)?, self.bin(Bin::Mul, r, s)?))
    }
    fn z_div(&mut self, a: (Ref, Ref), b: (Ref, Ref)) -> R<(Ref, Ref)> {
        if b.1 == self.zero {
            return Ok((self.bin(Bin::Div, a.0, b.0)?, self.bin(Bin::Div, a.1, b.0)?));
        }
        let (x, y) = (self.bin(Bin::Mul, b.0, b.0)?, self.bin(Bin::Mul, b.1, b.1)?);
        let size = self.bin(Bin::Add, x, y)?;
        let minus = self.un(Un::Neg, b.1)?;
        let (p, q) = self.z_mul(a, (b.0, minus))?;
        Ok((self.bin(Bin::Div, p, size)?, self.bin(Bin::Div, q, size)?))
    }
    fn extra(&mut self, f: usize, k: usize, args: &[Id], ty: Ty) -> R<V> {
        let of = &crate::extra::ALL[k];
        let tys: Vec<Ty> = args.iter().map(|&a| self.frames[f].code.tys[a as usize]).collect();
        if let Some(v) = self.of_lists(f, of.name, args, &tys)? {
            return Ok(v);
        }
        if let Some(v) = self.in_space(f, of.name, args)? {
            return Ok(v);
        }
        // numbers in, a number out: its own code can do it
        if ty == Ty::Num && args.len() <= 3 && tys.iter().all(|t| *t == Ty::Num) {
            let mut all = [0; 3];
            for (to, &a) in all.iter_mut().zip(args) {
                *to = self.num(f, a)?;
            }
            if of.name == "hypot" {
                return Ok(V::One(self.op(Op::Long(all[0], all[1]))?));
            }
            return Ok(V::One(self.op(Op::Extra(k as u32, args.len() as u32, all))?));
        }
        if !tys.iter().all(|t| *t == Ty::Num || *t == Ty::Thing(crate::value::Thing::Complex)) {
            return Err(Refused);
        }
        let z = args.iter().map(|&a| self.two(f, a)).collect::<R<Vec<_>>>()?;
        let two = |v: (Ref, Ref)| Ok(V::Pair(v.0, v.1));
        match (of.name, &z[..]) {
            (" z", [a]) => two(*a),
            (" number", [a]) => {
                if a.1 == self.zero {
                    return Ok(V::One(a.0));
                }
                let (q, u) = (self.op(Op::Test(Cmp::Eq, a.1, self.zero))?, self.number(f64::NAN)?);
                Ok(V::One(self.op(Op::Choose(q, a.0, u))?))
            }
            ("real", [a]) => Ok(V::One(a.0)),
            ("imag", [a]) => Ok(V::One(a.1)),
            ("conj", [a]) => { let b = self.un(Un::Neg, a.1)?; two((a.0, b)) }
            (" zabs", [a]) => Ok(V::One(self.op(Op::Long(a.0, a.1))?)),
            (" zneg", [a]) => { let v = (self.un(Un::Neg, a.0)?, self.un(Un::Neg, a.1)?); two(v) }
            (" z+", [a, b]) => { let v = (self.bin(Bin::Add, a.0, b.0)?, self.bin(Bin::Add, a.1, b.1)?); two(v) }
            (" z-", [a, b]) => { let v = (self.bin(Bin::Sub, a.0, b.0)?, self.bin(Bin::Sub, a.1, b.1)?); two(v) }
            (" z*", [a, b]) => { let v = self.z_mul(*a, *b)?; two(v) }
            (" z/", [a, b]) => { let v = self.z_div(*a, *b)?; two(v) }
            (" zexp", [a]) => { let v = self.z_exp(*a)?; two(v) }
            (" zln", [a]) => { let v = self.z_ln(*a)?; two(v) }
            (" z^", [a, b]) => {
                let whole = self.constant(b.0).filter(|n| b.1 == self.zero && n.fract() == 0.0 && n.abs() <= 64.0 && matches!(self.out.ops[b.0 as usize], Op::Const(_)));
                if let Some(n) = whole {
                    let one = self.number(1.0)?;
                    let (mut y, mut square, mut k) = (None, *a, n.abs() as u32);
                    while k > 0 {
                        if k % 2 == 1 {
                            y = Some(match y { None => square, Some(y) => self.z_mul(y, square)? });
                        }
                        k /= 2;
                        if k > 0 {
                            square = self.z_mul(square, square)?;
                        }
                    }
                    let y = y.unwrap_or((one, self.zero));
                    let y = if n < 0.0 { self.z_div((one, self.zero), y)? } else { y };
                    return two(y);
                }
                // nothing to a power is nothing if its real part is above that, also with an imaginary one
                let l = self.z_ln(*a)?;
                let y = self.z_mul(*b, l)?;
                let y = self.z_exp(y)?;
                let size = self.op(Op::Long(a.0, a.1))?;
                let none = self.op(Op::Test(Cmp::Eq, size, self.zero))?;
                let nan = self.number(f64::NAN)?;
                let up = self.op(Op::Test(Cmp::Gt, b.0, self.zero))?;
                let low = self.op(Op::Choose(up, self.zero, nan))?;
                let v = (self.op(Op::Choose(none, low, y.0))?, self.op(Op::Choose(none, low, y.1))?);
                two(v)
            }
            (name, z) => self.complex(name, z),
        }
    }
}

pub fn compare(op: Cmp, a: f64, b: f64) -> bool {
    match op {
        Cmp::Eq => a == b,
        Cmp::Lt => a < b,
        Cmp::Gt => a > b,
        Cmp::Le => a <= b,
        Cmp::Ge => a >= b,
    }
}

impl Flat {
    /// the same steps, whatever the numbers they were given
    pub fn alike(&self, o: &Flat) -> bool {
        self.ops == o.ops && self.outs == o.outs && self.loops == o.loops && self.tables == o.tables
    }
    /// ... and the same numbers
    pub fn same(&self, o: &Flat) -> bool {
        let bits = |a: &[f64], b: &[f64]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits());
        self.alike(o) && bits(&self.given, &o.given) && bits(&self.rows, &o.rows)
    }
    /// without the steps that are only there to go on from place to place
    pub fn read(&self) -> Flat {
        Flat { areas: vec![], ..self.clone() }.only(&(0..self.outs.len()).collect::<Vec<_>>())
    }
    /// What a step inside of loops comes to if another one had this value (x), as steps without the loops; None if it hangs on the loops otherwise.
    pub fn given(&self, place: Ref, value: Ref) -> Option<Flat> {
        let mut needed = vec![false; self.ops.len()];
        let mut todo = vec![value];
        while let Some(r) = todo.pop() {
            if std::mem::replace(&mut needed[r as usize], true) || r == place {
                continue;
            }
            match self.ops[r as usize] {
                Op::Begin(_) | Op::End(_) | Op::Held(..) | Op::Round(_) | Op::Row(..) | Op::Var(_) => return None,
                op => op.parts(&mut |p| todo.push(p)),
            }
        }
        let mut new = vec![0; self.ops.len()];
        let mut ops = vec![];
        for i in (0..self.ops.len()).filter(|i| needed[*i]) {
            ops.push(if i == place as usize { Op::Var(0) } else { self.ops[i].renamed(|r| new[r as usize]) });
            new[i] = ops.len() as Ref - 1;
        }
        Some(Flat { ops, outs: vec![new[value as usize]], given: self.given.clone(), rows: self.rows.clone(), tables: self.tables.clone(), ..Flat::default() })
    }
    /// Steps that come to the same are one. Numbers of the formula count as the same if they are now: each place that reads one has its own, also where
    /// it is the same formula again, as in the three parts of a colour. (Not with loops: they are left as they are.)
    pub fn merged(&self) -> Flat {
        if !self.loops.is_empty() || !self.areas.is_empty() { return self.clone() }
        let (mut ops, mut to, mut seen, mut numbers) = (vec![], Vec::with_capacity(self.ops.len()), HashMap::new(), HashMap::new());
        for op in &self.ops {
            let op = match op.renamed(|r| to[r as usize]) {
                Op::Given(k) => Op::Given(*numbers.entry(self.given[k as usize].to_bits()).or_insert(k)),
                op => op,
            };
            to.push(*seen.entry(op).or_insert_with(|| { ops.push(op); ops.len() as Ref - 1 }));
        }
        Flat { ops, outs: self.outs.iter().map(|o| to[*o as usize]).collect(), ..self.clone() }
    }
    /// only what some of the values need
    pub fn only(&self, outs: &[usize]) -> Flat {
        let mut needed = vec![false; self.ops.len()];
        let mut todo: Vec<Ref> = outs.iter().map(|&k| self.outs[k]).collect();
        let mut loops = vec![false; self.loops.len()];
        // in which loops each step stands
        let mut inside: Vec<u32> = vec![u32::MAX; self.ops.len()];
        let mut open: Vec<u32> = vec![];
        for (i, op) in self.ops.iter().enumerate() {
            if let Op::Begin(l) = op { open.push(*l) }
            if let Some(&l) = open.last() { inside[i] = l }
            if let Op::End(_) = op { open.pop(); }
        }
        let mut open = self.areas.clone();
        loop {
            let Some(r) = todo.pop() else {
                // what is needed to go on from place to place
                open.retain(|a| { let own = a.far.is_some_and(|f| needed[f.0 as usize]); if own { todo.push(a.out) } !own });
                if todo.is_empty() { break }
                continue;
            };
            if std::mem::replace(&mut needed[r as usize], true) {
                continue;
            }
            self.ops[r as usize].parts(&mut |p| todo.push(p));
            let l = inside[r as usize];
            if l != u32::MAX && !std::mem::replace(&mut loops[l as usize], true) {
                todo.extend(self.loops[l as usize].held.iter().flat_map(|h| [h.0, h.1]).chain(self.loops[l as usize].until));
                for (i, op) in self.ops.iter().enumerate() {
                    if matches!(op, Op::Begin(k) | Op::Held(k, _) | Op::End(k) if *k == l) {
                        todo.push(i as Ref);
                    }
                }
            }
        }
        let mut new = vec![0; self.ops.len()];
        let mut out = Flat { rows: self.rows.clone(), tables: self.tables.clone(), rough: self.rough, ..Flat::default() };
        let mut names = vec![0; self.loops.len()];
        for (i, op) in self.ops.iter().enumerate().filter(|(i, _)| needed[*i]) {
            let op = match op.renamed(|r| new[r as usize]) {
                Op::Given(k) => {
                    out.given.push(self.given[k as usize]);
                    Op::Given(out.given.len() as u32 - 1)
                }
                Op::Begin(l) => {
                    names[l as usize] = out.loops.len() as u32;
                    out.loops.push(self.loops[l as usize].clone());
                    Op::Begin(names[l as usize])
                }
                Op::Held(l, k) => Op::Held(names[l as usize], k),
                Op::End(l) => Op::End(names[l as usize]),
                Op::Round(l) => Op::Round(names[l as usize]),
                o => o,
            };
            new[i] = out.ops.len() as Ref;
            out.ops.push(op);
        }
        for l in &mut out.loops {
            l.held.iter_mut().for_each(|h| *h = (new[h.0 as usize], new[h.1 as usize]));
            l.until = l.until.map(|u| new[u as usize]);
        }
        out.outs = outs.iter().map(|&k| new[self.outs[k] as usize]).collect();
        let there = |r: Ref| needed[r as usize].then(|| new[r as usize]);
        out.areas = self.areas.iter().filter_map(|a| Some(Between { whole: there(a.whole)?, middle: there(a.middle)?, out: there(a.out)?, height: (there(a.height.0)?, there(a.height.1)?), far: match a.far { Some((r, side, to)) => Some((there(r)?, side, to)), None => None } })).collect();
        out
    }
    /// how many steps one place takes
    pub fn work(&self) -> f64 {
        let mut times = vec![1.0];
        let mut sum = 0.0;
        for op in &self.ops {
            match op {
                Op::Begin(l) => { let l = &self.loops[*l as usize]; times.push(times[times.len() - 1] * l.counts.iter().map(|c| *c as f64).sum::<f64>() / l.counts.len().max(1) as f64) }
                Op::End(_) => { times.pop(); }
                // these go around in a loop of their own
                Op::Bin(Bin::Gcd | Bin::Lcm, ..) => sum += 60.0 * times[times.len() - 1],
                Op::Un(Un::Fact, _) | Op::Extra(..) => sum += 30.0 * times[times.len() - 1],
                _ => sum += times[times.len() - 1],
            }
        }
        sum
    }
}

// ---------------------------------------------------------------- what is certain early

/// A row of choices, as a recursion ends in: \{a: 1, \{b: 2, \{c: 3, ...\}\}\}. As soon as one is certain nothing else has to be worked out.
#[derive(Debug, PartialEq)]
pub struct Leaves {
    /// the outermost choice
    pub root: usize,
    /// Behind which step it is certain, by what, whether that has to be false, and what it is then
    pub ways: Vec<(usize, Ref, bool, Ref)>,
    /// ... the choices themselves
    pub choices: Vec<Ref>,
    /// if none of them is
    pub rest: Ref,
    /// numbers of the formula that stand between the choices but are read behind them too
    pub early: Vec<usize>,
}
/// a shorter row isn't worth it
const ROW: usize = 4;
impl Leaves {
    /// one of its choices
    pub fn is_way(&self, r: Ref) -> bool {
        self.choices.contains(&r)
    }
}
impl Flat {
    /// the same choices, but what they give is after how many steps they are certain
    fn counted(&self, l: &Leaves) -> Flat {
        let many = l.ways.len() as u32;
        let numbers = l.ways.iter().map(|w| w.0).chain([l.root]).map(|n| Op::Const((n as f64).to_bits()));
        let mut ops: Vec<Op> = numbers.chain(self.ops[..=l.root].iter().map(|o| o.renamed(|r| r + many + 1))).collect();
        for (k, &c) in l.choices.iter().enumerate() {
            let next = l.choices.get(k + 1).map_or(many, |n| n + many + 1);
            let (_, q, not, _) = l.ways[k];
            let at = (c + many + 1) as usize;
            ops[at] = if not { Op::Choose(q + many + 1, next, k as u32) } else { Op::Choose(q + many + 1, k as u32, next) };
        }
        let mut f = Flat { ops, outs: vec![l.root as u32 + many + 1], areas: vec![], ..self.clone() };
        for l in &mut f.loops {
            l.held.iter_mut().for_each(|h| *h = (h.0 + many + 1, h.1 + many + 1));
        }
        f
    }
    /// a number that doesn't hang on the place
    pub fn is_leaf(&self, r: Ref) -> bool {
        matches!(self.ops[r as usize], Op::Const(_) | Op::Given(_) | Op::Row(_, 0))
    }
    pub fn leaves(&self) -> Option<Leaves> {
        let many = self.ops.len();
        let mut used = vec![0u32; many];
        let mut deep = vec![0u32; many];
        let mut now = 0;
        for (i, op) in self.ops.iter().enumerate() {
            match op { Op::Begin(_) => now += 1, Op::End(_) => now -= 1, _ => {} }
            deep[i] = now;
            op.parts(&mut |p| used[p as usize] += 1);
        }
        let read = |used: &mut Vec<u32>, r: Ref| used[r as usize] += 1;
        self.outs.iter().for_each(|o| read(&mut used, *o));
        for l in &self.loops {
            l.held.iter().for_each(|h| { read(&mut used, h.0); read(&mut used, h.1) });
            l.until.iter().for_each(|u| read(&mut used, *u));
        }
        let choice = |r: Ref| matches!(self.ops[r as usize], Op::Choose(..)) && deep[r as usize] == 0;
        let root = (0..many).rev().find(|&i| choice(i as u32))?;
        let (mut at, mut ways, mut choices, mut from) = (root as u32, vec![], vec![], 0);
        while let Op::Choose(q, a, b) = self.ops[at as usize] {
            let on = |r: Ref| choice(r) && used[r as usize] == 1;
            // the other one is what is certain
            let (not, sure, next) = if !on(b) && on(a) { (true, b, a) } else { (false, a, b) };
            // (a number of the formula is there anywhere)
            from = [from, q as usize, if self.is_leaf(sure) { 0 } else { sure as usize }].into_iter().max().unwrap();
            ways.push((from, q, not, sure));
            choices.push(at);
            at = next;
            if !on(next) { break }
        }
        // (one that is certain only at the end is none)
        ways.iter().rposition(|w| w.0 < root).filter(|&k| k + 1 == ways.len() && ways.len() >= ROW)?;
        let first = ways[0].0;
        // behind the row only what was there before it can be read, or numbers
        let (mut early, mut fine) = (vec![], deep[first] == 0);
        let mut look = |r: Ref| {
            let r = r as usize;
            if r > first && r < root {
                if self.is_leaf(r as u32) { if !early.contains(&r) { early.push(r) } } else { fine = false }
            }
        };
        self.ops[root + 1..].iter().for_each(|op| op.parts(&mut look));
        self.outs.iter().for_each(|o| look(*o));
        for (k, op) in self.ops.iter().enumerate() {
            if let Op::Begin(l) = op {
                let l = &self.loops[*l as usize];
                if k > root {
                    l.held.iter().for_each(|h| { look(h.0); look(h.1) });
                    l.until.iter().for_each(|u| look(*u));
                }
            }
        }
        // none of them inside of a loop: it would have to be left too
        fine &= ways.iter().all(|w| deep[w.0] == 0 && !matches!(self.ops[w.0], Op::End(_)));
        fine.then_some(Leaves { root, ways, choices, rest: at, early })
    }
}

// ---------------------------------------------------------------- many places at once

/// so many places side by side
pub const WIDE: usize = 64;

/// What a function gave lately. Places stand in rows and columns: \sin(2x) is asked for the same few numbers over and over, and in a page every
/// sine is a call of the browser's. `wait`: so many lanes are worked out without a look, as the last numbers were all new.
struct Lately { known: [(u64, f64); LATELY], wait: u8 }
const LATELY: usize = 512;
/// kinds of functions that are remembered
const ASKED: usize = 8;
thread_local! {
    static KNOWN: std::cell::RefCell<Vec<Lately>> = const { std::cell::RefCell::new(vec![]) };
}
fn lately(kind: usize, a: &[f64], o: &mut [f64], f: impl Fn(f64) -> f64) {
    KNOWN.with_borrow_mut(|all| {
        // (these bits are no number, and nothing is what every function gives for that)
        if all.is_empty() { all.extend((0..ASKED).map(|_| Lately { known: [(u64::MAX, f64::NAN); LATELY], wait: 0 })) }
        let own = &mut all[kind];
        if own.wait > 0 {
            own.wait -= 1;
            return a.iter().zip(o).for_each(|(x, o)| *o = f(*x));
        }
        let mut new = 0;
        for (x, o) in a.iter().zip(o) {
            let bits = x.to_bits();
            let at = &mut own.known[(bits.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 55) as usize];
            if at.0 != bits {
                *at = (bits, f(*x));
                new += 1;
            }
            *o = at.1;
        }
        if new * 4 > a.len() * 3 { own.wait = 16 }
    })
}
type Lane = [f64; WIDE];

/// the steps with a place for what each of them gives; the places are used again
#[derive(Clone)]
pub struct Plan {
    pub flat: Flat,
    at: Vec<u32>,
    lanes: usize,
    ends: Vec<usize>,
    /// the same in parts, where that is less
    split: Option<Arc<split::Split>>,
}
/// what one thread writes into
pub struct Desk {
    lanes: Vec<Lane>,
    /// round and table row of each open loop
    rounds: Vec<(usize, usize, usize)>,
    /// steps done, each for WIDE places, and after how many it gives up: then everything is undefined
    pub did: f64,
    pub most: f64,
    /// for what is left when parts were worked out before
    rest: Option<Box<Desk>>,
}

impl Plan {
    pub fn new(flat: Flat) -> Plan {
        let split = split::Split::of(&flat).map(Arc::new);
        let flat = if flat.areas.iter().any(|a| a.far.is_some()) { flat.read() } else { flat };
        Plan { split, ..Plan::whole(flat) }
    }
    /// what it gave for an x is known afterwards
    pub fn keeps(&self) -> bool {
        self.split.is_some()
    }
    fn whole(flat: Flat) -> Plan {
        let n = flat.ops.len();
        // the last step that reads each, counting that a loop comes round again
        let (mut last, mut open, mut begins, mut ends) = (vec![0usize; n], vec![], vec![0; flat.loops.len()], vec![0; flat.loops.len()]);
        for (i, op) in flat.ops.iter().enumerate() {
            match op { Op::Begin(l) => begins[*l as usize] = i, Op::End(l) => ends[*l as usize] = i, _ => {} }
        }
        let mut read = |r: Ref, by: usize, open: &[u32]| {
            let r = r as usize;
            // carried numbers live as long as their loop
            let from = match flat.ops[r] { Op::Held(l, _) => begins[l as usize], _ => r };
            let until = open.iter().find(|&&l| from < begins[l as usize]).map_or(by, |&l| ends[l as usize]);
            last[r] = last[r].max(until);
        };
        for (i, op) in flat.ops.iter().enumerate() {
            match op {
                Op::Begin(l) => {
                    flat.loops[*l as usize].held.iter().for_each(|h| read(h.0, i, &open));
                    open.push(*l);
                }
                Op::End(l) => {
                    flat.loops[*l as usize].held.iter().for_each(|h| read(h.1, i, &open));
                    flat.loops[*l as usize].until.iter().for_each(|u| read(*u, i, &open));
                    open.pop();
                }
                op => op.parts(&mut |p| read(p, i, &open)),
            }
        }
        for o in &flat.outs {
            last[*o as usize] = usize::MAX;
        }
        let mut at = vec![0u32; n];
        let (mut free, mut lanes) = (vec![], 0u32);
        let mut leave: Vec<Vec<u32>> = vec![vec![]; n + 1];
        let mut take = |free: &mut Vec<u32>| free.pop().unwrap_or_else(|| { lanes += 1; lanes - 1 });
        for (i, op) in flat.ops.iter().enumerate() {
            match op {
                // they stay as they are
                Op::Const(_) | Op::Given(_) => {}
                Op::End(_) => {}
                Op::Begin(l) => {
                    // carried numbers begin before the first round
                    for (k, o) in flat.ops.iter().enumerate().skip(i).take_while(|(k, _)| *k <= ends[*l as usize]) {
                        if matches!(o, Op::Held(m, _) if m == l) {
                            at[k] = take(&mut free);
                            let until = last[k].max(ends[*l as usize]);
                            if until < n { leave[until].push(at[k]) }
                        }
                    }
                }
                Op::Held(..) => {}
                _ => {
                    at[i] = take(&mut free);
                    let until = last[i].max(i);
                    if until < n { leave[until].push(at[i]) }
                }
            }
            free.append(&mut leave[i]);
        }
        // numbers that stay stand behind the others, each once
        for (i, op) in flat.ops.iter().enumerate() {
            if matches!(op, Op::Const(_) | Op::Given(_)) {
                at[i] = lanes;
                lanes += 1;
            }
        }
        Plan { at, lanes: lanes as usize, ends, flat, split: None }
    }
    /// for the same formula with other numbers most of it stays
    pub fn with(self: &Arc<Plan>, flat: Flat) -> Arc<Plan> {
        if self.flat.same(&flat) {
            return self.clone();
        }
        Arc::new(if self.flat.alike(&flat) { Plan { split: split::Split::of(&flat).map(Arc::new), flat, at: self.at.clone(), ends: self.ends.clone(), lanes: self.lanes } } else { Plan::new(flat) })
    }
    pub fn desk(&self) -> Desk {
        let mut lanes = vec![[0.0; WIDE]; self.lanes.max(1)];
        for (op, &at) in self.flat.ops.iter().zip(&self.at) {
            match op {
                Op::Const(b) => lanes[at as usize] = [f64::from_bits(*b); WIDE],
                Op::Given(k) => lanes[at as usize] = [self.flat.given[*k as usize]; WIDE],
                _ => {}
            }
        }
        Desk { lanes, rounds: vec![], did: 0.0, most: f64::INFINITY, rest: None }
    }
    /// The values for up to WIDE places: `give` gets each output's number and its lane.
    pub fn run(&self, d: &mut Desk, vars: &[&[f64]], give: impl FnMut(usize, &[f64])) {
        self.steps::<0>(d, vars, give);
    }
    /// the values as the graphics card would work them out: every step is rounded to its 24 bits, or as twofold.rs does it
    pub fn as_card(&self, vars: &[&[f64]], fine: bool, out: &mut Vec<f64>) {
        let (n, wide, from) = (vars[0].len(), self.flat.outs.len(), out.len());
        out.resize(from + n * wide, 0.0);
        let mut d = self.desk();
        d.lanes.iter_mut().flatten().for_each(|x| *x = if fine { crate::twofold::rounded(*x, false) } else { *x as f32 as f64 });
        for start in (0..n).step_by(WIDE) {
            let part: Vec<&[f64]> = vars.iter().map(|v| &v[start..(start + WIDE).min(n)]).collect();
            let give = |k: usize, lane: &[f64]| lane.iter().enumerate().for_each(|(i, x)| out[from + (start + i) * wide + k] = *x);
            if fine { self.steps::<2>(&mut d, &part, give) } else { self.steps::<1>(&mut d, &part, give) }
        }
    }
    /// `CARD`: 0 in full, 1 as the card does it, 2 as it does it with two numbers for each
    fn steps<const CARD: u8>(&self, d: &mut Desk, vars: &[&[f64]], mut give: impl FnMut(usize, &[f64])) {
        let n = vars[0].len();
        debug_assert!(n <= WIDE);
        let f = &self.flat;
        let at = |r: Ref| self.at[r as usize] as usize;
        let mut i = 0;
        d.rounds.clear();
        while i < f.ops.len() {
            d.did += 1.0;
            if d.did > d.most {
                (0..f.outs.len()).for_each(|k| give(k, &[f64::NAN; WIDE][..n]));
                return;
            }
            let op = f.ops[i];
            let to = self.at[i] as usize;
            macro_rules! each {
                ($a:expr, |$x:ident| $y:expr) => {{ let a = d.lanes[at($a)]; let o = &mut d.lanes[to]; for k in 0..n { let $x = a[k]; o[k] = $y; } }};
                ($a:expr, $b:expr, |$x:ident, $z:ident| $y:expr) => {{ let (a, b) = (d.lanes[at($a)], d.lanes[at($b)]); let o = &mut d.lanes[to]; for k in 0..n { let ($x, $z) = (a[k], b[k]); o[k] = $y; } }};
            }
            macro_rules! recent {
                ($a:expr, $kind:expr, $f:expr) => {{ let a = d.lanes[at($a)]; lately($kind, &a[..n], &mut d.lanes[to][..n], $f) }};
            }
            match op {
                Op::Const(_) | Op::Given(_) | Op::Held(..) => {}
                Op::Var(k) => d.lanes[to][..n].copy_from_slice(&vars[k as usize][..n]),
                Op::Row(t, level) => {
                    let row = if level == 0 { 0 } else { d.rounds[level as usize - 1].1 };
                    d.lanes[to] = [f.rows[f.tables[t as usize].from as usize + row]; WIDE];
                }
                Op::Pick(t, a) => {
                    let t = f.tables[t as usize];
                    let rows = &f.rows[t.from as usize..(t.from + t.long) as usize];
                    each!(a, |x| if x >= 0.0 && x < rows.len() as f64 { rows[x as usize] } else { f64::NAN });
                }
                Op::Un(op, a) => match op {
                    Un::Neg => each!(a, |x| 0.0 - x),
                    Un::Floor => each!(a, |x| x.floor()),
                    Un::Ceil => each!(a, |x| x.ceil() + 0.0),
                    Un::Round => each!(a, |x| { let f = x.floor(); if x - f >= 0.5 { f + 1.0 } else { f } }),
                    Un::Abs => each!(a, |x| x.abs()),
                    Un::Sign => each!(a, |x| if x.is_nan() { x } else { (x > 0.0) as u8 as f64 - (x < 0.0) as u8 as f64 }),
                    Un::Sqrt => each!(a, |x| x.sqrt()),
                    Un::Exp => recent!(a, 0, libm::exp),
                    Un::Ln => recent!(a, 1, libm::log),
                    Un::Sin => { let a = d.lanes[at(a)]; crate::waves::sines(&a[..n], &mut d.lanes[to][..n]) }
                    Un::Cos => { let a = d.lanes[at(a)]; crate::waves::cosines(&a[..n], &mut d.lanes[to][..n]) }
                    Un::Tan => recent!(a, 4, num::tan),
                    Un::Sinh => recent!(a, 5, |x| crate::run::un(op, float(x)).v()),
                    Un::Cosh => recent!(a, 6, |x| crate::run::un(op, float(x)).v()),
                    Un::Tanh => recent!(a, 7, |x| crate::run::un(op, float(x)).v()),
                    op => each!(a, |x| crate::run::un(op, float(x)).v()),
                },
                Op::Bin(op, a, b) => match op {
                    Bin::Add => each!(a, b, |x, y| x + y),
                    Bin::Sub => each!(a, b, |x, y| x - y),
                    Bin::Mul => each!(a, b, |x, y| x * y + 0.0),
                    Bin::Div => each!(a, b, |x, y| x / y + 0.0),
                    Bin::Min => each!(a, b, |x, y| if x.is_nan() || y.is_nan() { f64::NAN } else if x < y { x } else { y }),
                    Bin::Max => each!(a, b, |x, y| if x.is_nan() || y.is_nan() { f64::NAN } else if x < y { y } else { x }),
                    Bin::Mod => each!(a, b, |x, y| if y == 0.0 { f64::NAN } else if y.is_infinite() { float(x).modulo(float(y)).v() } else { x - y * (x / y).floor() }),
                    Bin::Arctan2 => each!(a, b, |x, y| libm::atan2(x + 0.0, y + 0.0)),
                    // (counted in 32 bits there)
                    Bin::Gcd | Bin::Lcm if CARD > 0 => each!(a, b, |x, y| if x.abs().round() < 4294967040.0 && y.abs().round() < 4294967040.0 { crate::run::bin(op, float(x), float(y)).v() } else { f64::NAN }),
                    op => each!(a, b, |x, y| crate::run::bin(op, float(x), float(y)).v()),
                },
                Op::Long(a, b) => each!(a, b, |x, y| num::long(x, y)),
                Op::Whole(a, p) => {
                    let a = d.lanes[at(a)];
                    let o = &mut d.lanes[to];
                    let (mut y, mut s, mut k) = ([1.0; WIDE], a, p.unsigned_abs());
                    while k > 0 {
                        if k % 2 == 1 {
                            for i in 0..n { y[i] *= s[i] }
                        }
                        k /= 2;
                        if k > 0 {
                            for i in 0..n { s[i] *= s[i] }
                        }
                    }
                    for i in 0..n { o[i] = if p < 0 { 1.0 / y[i] } else { y[i] } + 0.0 }
                }
                Op::Power(a, b, Root::Even) => each!(a, b, |x, y| x.powf(y)),
                Op::Power(a, b, Root::Same) => each!(a, b, |x, y| x.abs().powf(y)),
                Op::Power(a, b, Root::Opposite) => each!(a, b, |x, y| { let r = x.abs().powf(y); if x < 0.0 { -r } else { r } }),
                Op::Extra(which, count, all) => {
                    let from = all.map(|r| at(r));
                    let mut y = [0.0; WIDE];
                    for (k, y) in y[..n].iter_mut().enumerate() {
                        let v = from.map(|a| Val::Num(float(d.lanes[a][k])));
                        *y = (crate::extra::ALL[which as usize].work)(&v[..count as usize]).map_or(f64::NAN, |v| v.num().v());
                    }
                    d.lanes[to] = y;
                }
                Op::Test(op, a, b) => match op {
                    Cmp::Eq => each!(a, b, |x, y| (x == y) as u8 as f64),
                    Cmp::Lt => each!(a, b, |x, y| (x < y) as u8 as f64),
                    Cmp::Gt => each!(a, b, |x, y| (x > y) as u8 as f64),
                    Cmp::Le => each!(a, b, |x, y| (x <= y) as u8 as f64),
                    Cmp::Ge => each!(a, b, |x, y| (x >= y) as u8 as f64),
                },
                Op::Round(l) => d.lanes[to] = [d.rounds[f.loops[l as usize].depth as usize].0 as f64; WIDE],
                Op::And(a, b) => each!(a, b, |x, y| x * y),
                Op::Or(a, b) => each!(a, b, |x, y| x.max(y)),
                Op::Choose(q, a, b) => {
                    let (q, a, b) = (d.lanes[at(q)], d.lanes[at(a)], d.lanes[at(b)]);
                    let o = &mut d.lanes[to];
                    for k in 0..n { o[k] = if q[k] != 0.0 { a[k] } else { b[k] } }
                }
                Op::Begin(l) => {
                    let own = &f.loops[l as usize];
                    let outer = d.rounds.last().map_or(0, |r| r.1);
                    // the first carried number stands right behind
                    for (k, h) in own.held.iter().enumerate() {
                        d.lanes[self.at[i + 1 + k] as usize] = d.lanes[at(h.0)];
                    }
                    let most = match own.until {
                        None => own.counts[outer] as f64,
                        Some(u) => {
                            let u = &d.lanes[at(u)][..n];
                            if CARD > 0 && u.iter().any(|u| *u > UNTIL) {
                                let all = u.iter().map(|u| *u > UNTIL).collect::<Vec<_>>();
                                for h in 0..own.held.len() {
                                    let to = self.at[i + 1 + h] as usize;
                                    all.iter().enumerate().filter(|a| *a.1).for_each(|(k, _)| d.lanes[to][k] = f64::NAN);
                                }
                            }
                            d.lanes[at(own.until.unwrap())][..n].iter().copied().filter(|u| CARD == 0 || *u <= UNTIL).fold(0.0, f64::max)
                        }
                    };
                    if !(most > 0.0) {
                        i = self.ends[l as usize] + 1;
                        continue;
                    }
                    d.rounds.push((0, outer * own.width as usize, i));
                }
                Op::End(l) => {
                    let own = &f.loops[l as usize];
                    let begin = d.rounds.last().unwrap().2;
                    let next: [Lane; CARRIED] = std::array::from_fn(|k| own.held.get(k).map_or([0.0; WIDE], |h| d.lanes[at(h.1)]));
                    let until = own.until.map(|u| d.lanes[at(u)]);
                    let round = d.rounds.last().unwrap().0;
                    for (k, next) in next.iter().enumerate().take(own.held.len()) {
                        let to = &mut d.lanes[self.at[begin + 1 + k] as usize];
                        match &until {
                            None => *to = *next,
                            // each place has its own number of rounds
                            Some(u) => (0..n).filter(|&k| u[k] > round as f64 && !(CARD > 0 && u[k] > UNTIL)).for_each(|k| to[k] = next[k]),
                        }
                    }
                    let outer = d.rounds.len().checked_sub(2).map_or(0, |k| d.rounds[k].1);
                    let r = d.rounds.last_mut().unwrap();
                    r.0 += 1;
                    let more = match &until {
                        None => { r.1 += 1; r.0 < own.counts[outer] as usize }
                        Some(u) => u[..n].iter().any(|u| *u > r.0 as f64 && !(CARD > 0 && *u > UNTIL)),
                    };
                    if more {
                        i = begin + 1;
                        continue;
                    }
                    d.rounds.pop();
                }
            }
            if CARD == 1 && !matches!(op, Op::Begin(_) | Op::End(_)) {
                d.lanes[to].iter_mut().for_each(|x| *x = *x as f32 as f64);
            }
            if CARD == 2 && !matches!(op, Op::Begin(_) | Op::End(_)) {
                // (waves of numbers that large aren't worked out there)
                if let Op::Un(Un::Sin | Un::Cos | Un::Tan | Un::Csc | Un::Sec | Un::Cot, a) = op {
                    let a = d.lanes[at(a)];
                    d.lanes[to].iter_mut().zip(a).for_each(|(x, a)| if a.abs() > 1e13 { *x = f64::NAN });
                }
                let rough = crate::twofold::rough(&op);
                d.lanes[to].iter_mut().for_each(|x| *x = crate::twofold::rounded(*x, rough));
            }
            i += 1;
        }
        for (k, &o) in f.outs.iter().enumerate() {
            give(k, &d.lanes[at(o)][..n]);
        }
    }
    /// How many steps a place takes, by a look at some if there are loops whose ends hang on the place. More than `most` is not counted further.
    pub fn work(&self, vars: &[&[f64]], most: f64) -> f64 {
        if self.flat.loops.iter().all(|l| l.until.is_none()) {
            let all = self.flat.work();
            // how many a place needs before it is certain
            let Some(f) = self.flat.leaves().filter(|_| all > 200.0).map(|l| self.flat.counted(&l)) else { return all };
            let mut out = vec![];
            let p = Plan::whole(f);
            p.all(&mut p.desk(), vars, &mut out);
            return out.iter().sum::<f64>() / out.len() as f64 * all / self.flat.ops.len() as f64;
        }
        let n = vars[0].len().min(WIDE);
        let mut d = self.desk();
        d.most = most + 1.0;
        self.run(&mut d, &vars.iter().map(|v| &v[..n]).collect::<Vec<_>>(), |_, _| {});
        d.did
    }
    /// ... for any number of places, all values of a place beside each other
    pub fn all(&self, d: &mut Desk, vars: &[&[f64]], out: &mut Vec<f64>) {
        if let Some(s) = &self.split {
            return s.all(d, vars, out);
        }
        let (n, wide) = (vars[0].len(), self.flat.outs.len());
        let from = out.len();
        out.resize(from + n * wide, 0.0);
        for start in (0..n).step_by(WIDE) {
            let end = (start + WIDE).min(n);
            let part: Vec<&[f64]> = vars.iter().map(|v| &v[start..end]).collect();
            self.run(d, &part, |k, lane| {
                for (i, x) in lane.iter().enumerate() {
                    out[from + (start + i) * wide + k] = *x;
                }
            });
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn some(seed: &mut u64) -> u64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *seed ^ *seed >> 29
    }
    /// the length is the number that is nearest to it: looked at with whole numbers, which lose nothing
    #[test]
    fn lengths_are_right() {
        let mut seed = 7;
        for k in 0..12_000_000u64 {
            // 53 digits each, one of them up to 64 times as large
            let mut own = |more: u64| (some(&mut seed) >> 11 | 1 << 52) >> (k % 5 * 9) << more;
            let (x, y) = (own(k % 7), own(0));
            let r = num::long(x as f64, y as f64);
            let (s, r2) = (4 * (x as u128 * x as u128 + y as u128 * y as u128), 2 * r as u128);
            // half of the way to the next numbers
            let half = (r.to_bits() + 1) as i128;
            let step = (f64::from_bits(half as u64) - r).max(2f64.powi(-1));
            if step < 1.0 { continue }
            let step = step as u128;
            assert!((r2 - step).pow(2) <= s && s <= (r2 + step).pow(2), "{x} {y}: {r}");
        }
        for (x, y) in [(3.0, 4.0), (0.0, -0.0), (1e300, 1e300), (3e-300, 4e-300), (f64::INFINITY, 1.0), (1.0, 1e-20), (-5.0, 0.0), (1.0, 0.9e-9), (1.9999999999999998, 1.9e-9), (1.0, 1.1e-9), (1.0, 2e-8), (0.0, 5e-324), (f64::MAX, 1.0)] {
            assert_eq!(num::long(x, y).to_bits(), f64::hypot(x, y).to_bits(), "{x} {y}");
        }
        assert!(num::long(f64::NAN, 1.0).is_nan());
    }
    /// what is remembered is what the function gives, whether places come back or not
    #[test]
    fn remembered_is_the_same() {
        let mut seed = 3;
        let odd = [0.0, -0.0, f64::NAN, f64::from_bits(u64::MAX), f64::INFINITY, 1e300, std::f64::consts::PI];
        for few in [40, 700, u64::MAX] {
            for (kind, f) in [libm::exp as fn(f64) -> f64, libm::log, num::sin, num::cos, num::tan].into_iter().enumerate() {
                for _ in 0..3000 {
                    let a: Vec<f64> = (0..WIDE).map(|k| if k % 13 == 0 { odd[(some(&mut seed) >> 20) as usize % odd.len()] } else { ((some(&mut seed) >> 20) % few) as f64 * 0.0137 - 9.0 }).collect();
                    let mut o = vec![0.0; WIDE];
                    lately(kind, &a, &mut o, f);
                    a.iter().zip(&o).for_each(|(x, o)| assert!(o.to_bits() == f(*x).to_bits() || o.is_nan() && f(*x).is_nan(), "{kind} of {x:e}: {o:e}"));
                }
            }
        }
    }
    use serde_json::json;

    pub fn graph(lines: &[&str]) -> Graph {
        let list: Vec<_> = lines.iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l })).collect();
        Graph::load(&json!({ "expressions": { "list": list }, "graph": { "complex": lines[0] == "c_{omplex}=1", "viewport": { "xmin": -10, "xmax": 10, "ymin": -6, "ymax": 6 } } }), (1000.0, 600.0)).unwrap()
    }

    /// A function that calls itself more than once is gone through once for each value and not 4^n times; inside a loop, too, and one with
    /// random numbers still draws them each time.
    #[test]
    fn repeated_calls_are_remembered() {
        let f = "f(a,n)=\\arctan(f(a,n-1).y,f(a,n-1).x)(\\cos(\\left|f(a,n-1)\\right|),\\sin(\\left|f(a,n-1)\\right|))+a";
        let flat = |lines: &[&str]| {
            let mut g = graph(lines);
            let c = g.items[lines.len() - 1].curve.clone().unwrap();
            let params = g.defs[c.parts[0].0 as usize].params.clone().unwrap();
            let (code, _) = g.instance(c.parts[0].0, &params, &vec![Ty::Num; params.len()], &[]).unwrap_or_else(|e| panic!("{}", e.text));
            let code = g.codes[code as usize].clone();
            g.begin_reading();
            g.flat(&[code], params.len()).unwrap_or_else(|| panic!("{lines:?}"))
        };
        let steps = |n: u32| flat(&[f, "f(a,1)=a", &format!("\\left|f((x,y),{n})\\right|\\le1")]).ops.len();
        let (some, more) = (steps(10), steps(40));
        assert!(some < 120 && more < 4 * some + 20, "{some} and {more} steps");
        // the list it is given is read four times
        for f in ["f(l)=[l[1]^2-l[2]^2+x,2l[1]l[2]+y]", "f(l)=[l[1]\\cos(kl[2])-l[2]\\sin(kl[1])\\operatorname{for}k=[1,2]]", "f(l)=g(l)+[g(l)[2],1]"] {
            let steps = |n: usize| flat(&[f, "g(l)=[l[1]+xl[2],l[1]y-l[2]]", &format!("{}[x,y]{}[1]<2", "f(".repeat(n), ")".repeat(n))]).ops.len();
            let (some, more) = (steps(6), steps(30));
            assert!(some < 150 && more < 6 * some, "{f}: {some} and {more} steps");
        }
        let looped = flat(&[f, "f(a,1)=a", "\\sum_{k=1}^{3}\\left|f((x+k,y),20)\\right|<9"]).ops.len();
        assert!(looped < 500, "{looped} steps in a loop");
        // one call after the other needs no room for calls inside each other: in a page there is little (z-escape-deep was empty there)
        let small = std::thread::Builder::new().stack_size(1 << 20);
        let steps = small.spawn(|| {
            let mut g = graph(&["g(u,v,a,b,n)=\\{u^2+v^2>4:n,n=0:0,g(u^2-v^2+a,2uv+b,a,b,n-1)\\}", "g(0,0,x,y,1000)>50"]);
            let c = g.items[1].curve.clone().unwrap();
            let params = g.defs[c.parts[0].0 as usize].params.clone().unwrap();
            let (code, _) = g.instance(c.parts[0].0, &params, &vec![Ty::Num; params.len()], &[]).unwrap_or_else(|e| panic!("{}", e.text));
            let code = g.codes[code as usize].clone();
            g.begin_reading();
            g.flat(&[code], params.len()).map(|f| f.ops.len())
        }).unwrap().join().unwrap();
        assert!(steps.is_some_and(|n| n < 12_000), "{steps:?}");
    }

    /// A function of a function, 625 times, each written out where it is called: nothing may go down all of them at once, a browser has no stack for that.
    #[test]
    fn tall_formulas_need_little_stack() {
        let small = std::thread::Builder::new().stack_size(1 << 20);
        let (own, steps, spelled) = small.spawn(|| {
            let five = |f: &str, g: &str| format!("{f}(z)={g}({g}({g}({g}({g}(z)))))");
            let lines = ["f(A)=(A.x^2-A.y^2+x,2A.xA.y+y)".to_string(), five("g", "f"), five("h", "g"), five("p", "h"), five("q", "p"), "b=\\left|q((x,y))\\right|\\operatorname{with}x=0.1,y=0.2".into(), "\\left|q((x,y))\\right|<2".into()];
            let mut g = graph(&lines.iter().map(|l| l.as_str()).collect::<Vec<_>>());
            let b = g.items[5].def.unwrap();
            g.fresh(b);
            let own = g.defs[b as usize].val.num().v();
            let c = g.items[6].curve.clone().unwrap();
            let params = g.defs[c.parts[0].0 as usize].params.clone().unwrap();
            let (code, _) = g.instance(c.parts[0].0, &params, &vec![Ty::Num; params.len()], &[]).unwrap_or_else(|e| panic!("{}", e.text));
            let rc = g.codes[code as usize].clone();
            assert!(rc.tall);
            g.begin_reading();
            let steps = g.flat(&[rc], params.len()).map(|f| f.ops.len());
            (own, steps, crate::spell::three(&mut g, [code; 3], &mut vec![]).is_some())
        }).unwrap().join().unwrap();
        let (mut x, mut y) = (0.1f64, 0.2);
        for _ in 0..625 { (x, y) = (x * x - y * y + 0.1, 2.0 * x * y + 0.2) }
        assert!((own - x.hypot(y)).abs() < 1e-9, "{own}, not {}", x.hypot(y));
        assert!(steps.is_some_and(|n| n < 6000), "{steps:?}");
        assert!(spelled);
    }

    /// the flat form gives what the evaluator gives; the lines before the last are definitions
    #[test]
    fn flat_is_the_same() {
        let cases: &[&[&str]] = &[
            &["x^2+y^2<9"],
            &["g(u,v,a,b,n)=\\{u^2+v^2>4:n,n=0:0,g(u^2-v^2+a,2uv+b,a,b,n-1)\\}", "g(0,0,x/5,y/5,30)>5"],
            &["g(u,n)=\\{n>0:g(u^2/9-1,n-1),u\\}", "g(x,7)>y"],
            &["g(u,n)=\\{n>0:\\{u>0:g(u-y,n-1),1-g(u+x,n-1)\\},u\\}", "g(x,5)>y"],
            &["\\operatorname{gcd}(x,y)<2"],
            &["\\operatorname{lcm}(3x,2y)>\\operatorname{gcd}(5x,12)"],
            &["c_{omplex}=1", "f(l)=[\\left|\\operatorname{real}(l[1]^{i+1})\\right|+i\\left|\\operatorname{imag}(l[1]^{i+1})\\right|+l[2],l[2]]", "\\left|f(f(f([0,x-yi])))[1]\\right|<2"],
            &["f(l)=[l[1]\\cos(kl[2])-l[2]\\sin(kl[1])\\operatorname{for}k=[1,2]]", "\\sum_{n=1}^{3}f(f([x+n,y]))[2]<1"],
            &["f(x,y)=\\frac{\\cos(x)}{\\sin(y)}+\\frac{\\sin(x)}{\\cos(x)}", "a=2.2", "af(x,y)<\\sin(x)"],
            &["\\sum_{n=1}^{7}\\frac{\\sin(nx)}{n}>y+x"],
            &["k=5", "\\sum_{n=1}^{k}\\sum_{m=1}^{n}\\frac{\\cos(nx+my)}{nm}>0.1"],
            &["\\prod_{n=1}^{4}(x-n)(y+n)>1"],
            &["L=[1,3,2.5,-4]", "\\operatorname{total}(L\\sin(xL+y))>0"],
            &["L=[1,3,2.5,-4]", "\\operatorname{mean}(L\\sin(xL+y))>\\max(L\\cos(xy))"],
            &["L=[1,3,2.5,-4]", "L[\\operatorname{mod}(\\operatorname{floor}(x+y),4)+1]>y"],
            &["P=[(1,2),(-3,1),(4,-2)]", "\\min(\\left|P-(x,y)\\right|)<1"],
            &["P=[(1,2),(-3,1),(4,-2)]", "\\left|P-(x,y)\\right|<[1,2,3]"],
            &["m(x,y,n)=\\left\\{n=0:(0,0),s(m(x,y,n-1),x,y)\\right\\}", "s(p,x,y)=(p.x^2-p.y^2+x,2p.xp.y+y)", "m(x,y,8).x^2+m(x,y,8).y^2<4"],
            &["g(a,n)=\\left\\{n\\le 0:a,\\left|a\\right|>4:a,g(a^2+x,n-1)\\right\\}", "g(y,12)<2"],
            &["f(a,n)=\\arctan(f(a,n-1).y,f(a,n-1).x)(\\cos(\\left|f(a,n-1)\\right|),\\sin(\\left|f(a,n-1)\\right|))+a", "f(a,1)=a", "\\left|f((x,y),4)\\right|\\le1"],
            &["f(a,n)=\\left\\{n=0:a,\\sin(f(a,n-1))+f(a,n-1)\\right\\}", "\\sum_{k=1}^{3}(f(x+k,4)+f(y,4)+f(x+k,4))>y"],
            &["f(a,n)=\\left\\{n=0:a,\\operatorname{total}([1,2]f(a,n-1))-f(a,n-1)\\right\\}", "\\sum_{k=1}^{3}\\sum_{j=1}^{k}f(jx+k,3)f(jx+k,3)>y"],
            &["x^{\\frac{1}{3}}+y^{\\frac{2}{3}}<2"],
            &["x^{1.5}+\\sqrt{y}<4"],
            &["x^y>1"],
            &["\\left|x\\right|^{y}+2^{x}>\\ln(y)\\log_{3}(x+20)"],
            &["\\left\\{x>0:y,x<-3:xy,\\sin(x)\\right\\}>0.5"],
            &["y\\left\\{x>1\\right\\}+x>0"],
            &["\\operatorname{mod}(x,3)>\\operatorname{mod}(y,-2)"],
            &["\\operatorname{round}(x)+\\operatorname{ceil}(y)>\\operatorname{sign}(x-y)"],
            &["\\operatorname{round}(x,1)>\\operatorname{gcd}(x,6)"],
            &["\\arctan(y,x)>\\arcsin(x/11)+\\tanh(y)"],
            &["\\csc(x)+\\sec(y)+\\cot(xy)>1"],
            &["r<2+\\sin(5\\theta)"],
            &["r>\\theta"],
            &["\\operatorname{total}([x,y,xy])>\\min([x^2,y,3])"],
            &["\\operatorname{total}([nx+m\\operatorname{for}n=[1,2,3],m=[4,5]])>y"],
            &["[nx+m\\operatorname{for}n=[1,2,3],m=[4,5]]>y^2"],
            &["\\operatorname{join}(x\\cdot[1,2],y,[3,4])>xy"],
            &["K(t)=\\operatorname{join}(t\\cdot[1,2,3],[1,2]t^2,t)", "\\operatorname{join}(K(x),-K(y))>xy"],
            &["L=[1...5]", "h(a)=\\operatorname{total}(a^2)", "h(xL-y)>40"],
            &["x!>y+3"],
            &["1<x-y^2", "2y<3"],
            &["x^{[1,2,3]}>y"],
            &["x^{\\operatorname{floor}(y)}>\\operatorname{mod}(x,1)"],
            &["y+x^{[\\frac{1}{3},2]}>1"],
            &["c_{omplex}=1", "\\left|(x+iy)^2-1\\right|<1.5"],
            &["c_{omplex}=1", "c=\\frac{2\\pi i}{\\ln(16)+2\\pi i}", "\\operatorname{real}(e^{c\\ln(x+iy)})>0.3"],
            &["c_{omplex}=1", "\\operatorname{imag}(\\sin(x+iy)+\\frac{1}{x+iy})>0.3"],
            &["\\operatorname{median}([x,y,xy,\\sin(x),2])>0.5"],
            &["L=[1,3,2.5,-4]", "\\operatorname{median}(L\\sin(xL+y))>0.3"],
            &["\\operatorname{stdev}([x,y,xy,\\sin(x),2])>0.5"],
            &["L=[1,3,2.5,-4]", "\\operatorname{stdev}(L\\sin(xL+y))>0.3"],
            &["\\operatorname{stdevp}([x,y,xy,\\sin(x),2])>0.5"],
            &["L=[1,3,2.5,-4]", "\\operatorname{stdevp}(L\\sin(xL+y))>0.3"],
            &["\\operatorname{var}([x,y,xy,\\sin(x),2])>0.5"],
            &["L=[1,3,2.5,-4]", "\\operatorname{var}(L\\sin(xL+y))>0.3"],
            &["\\operatorname{varp}([x,y,xy,\\sin(x),2])>0.5"],
            &["L=[1,3,2.5,-4]", "\\operatorname{varp}(L\\sin(xL+y))>0.3"],
            &["\\operatorname{mad}([x,y,xy,\\sin(x),2])>0.5"],
            &["L=[1,3,2.5,-4]", "\\operatorname{mad}(L\\sin(xL+y))>0.3"],
            &["L=[1,3,2.5,-4]", "\\operatorname{quantile}(L\\sin(xL+y),0.3)>0"],
            &["q=0.7", "L=[1,3,2.5,-4]", "\\operatorname{quantile}(L\\sin(xL+y),q)>0"],
            &["L=[1...9]", "\\operatorname{quantile}(L\\sin(xL+y),\\left|\\sin(y)\\right|)>0"],
            &["L=[1...9]", "\\operatorname{quartile}(L\\sin(xL+y),1)>0"],
            &["L=[1,3,2.5,-4]", "\\operatorname{sort}(L\\sin(xL+y))[2]>0"],
            &["L=[1,3,2.5,-4]", "\\operatorname{sort}(\\sqrt{xL+y})[3]>0"],
            &["L=[1,3,2.5,-4]", "\\operatorname{sort}(\\ln(xL+y))[\\operatorname{floor}(\\left|y\\right|)]>0"],
            &["L=[1...7]", "\\operatorname{total}(\\operatorname{sort}(\\sin(xL+y))L)>1"],
            &["L=[1...7]", "\\operatorname{sort}(L,\\sin(xL+y))[2]>3"],
            &["L=[1...7]", "\\operatorname{sort}(L,\\operatorname{floor}(xL/3+y))[2]>3"],
            &["L=[1...50]", "\\operatorname{total}(L[L<\\left|x\\right|])>\\left|y\\right|"],
            &["L=[1...50]", "\\operatorname{length}(L[L<\\left|x\\right|])>\\left|y\\right|"],
            &["L=[1...20]", "\\operatorname{mean}(L[L<x]^2+1)>y"],
            &["L=[1...20]", "\\min(\\sin(L[L>x]))>y/9"],
            &["L=[1...20]", "\\operatorname{stdev}(\\sin(L[L>x]y))>0.5"],
            &["L=[1...20]", "\\operatorname{total}((\\sin(L[L>x]y)+1)^2)>5+x"],
            &["L=[1...20]", "L[L>x][2]>y"],
            &["P=[(1,2),(-3,1),(4,-4)]", "\\operatorname{total}(P[\\left|P-(x,y)\\right|<4]).x>0"],
            &["L=[1...20]", "\\sum_{n=1}^{3}\\operatorname{total}(L[L<x+n])>y"],
            &["P=[(1,2),(-3,1),(4,-4)]", "D=[1...3]", "\\sin(5\\min(\\operatorname{distance}((x,y),P)))>0"],
            &["\\operatorname{distance}((x,y),(1,2))<3"],
            &["\\sum_{n=1}^{\\operatorname{floor}(\\left|x\\right|)}\\cos(ny)>0"],
            &["\\sum_{n=1}^{x}n>y"],
            &["\\prod_{n=\\operatorname{floor}(y)}^{x}(n+0.5)>y"],
            &["\\sum_{n=1}^{x}\\sum_{m=n}^{3+y}\\sin(nm)>0.4"],
            &["\\sum_{k=1}^{3}\\sum_{n=1}^{x+k}\\cos(ny)k>1"],
            &["\\sum_{n=1}^{x}\\operatorname{total}(\\sin([1...4]n+y))>0"],
            &["\\operatorname{total}([1...x])>y"],
            &["\\operatorname{total}(\\sin([1,3...x]y))>0.2"],
            &["\\operatorname{mean}([1...\\operatorname{floor}(\\left|x\\right|)]^2)>\\left|y\\right|"],
            &["\\operatorname{length}([y...x])>4"],
            &["[y...x][3]>2"],
            &["\\sum_{n=1}^{9}\\sin(nx+[1...4]y)>1"],
            &["\\operatorname{total}(\\sum_{n=1}^{5}\\sin(nx+[1...4]y))>1"],
            &["L=[1,3,2.5,-4]", "M=[2,1,-1,5]", "\\operatorname{corr}(\\sin(Lx),M+y)>0.2"],
            &["L=[1,3,2.5,-4]", "M=[2,1,-1,5]", "\\operatorname{cov}(\\sin(Lx),M\\cos(Ly))>0.2"],
            &["f(l)=\\operatorname{sort}(l)", "f(\\sin([1...5]x+y))[1]>-0.5"],
            &["\\{x<0:[1...4]x,[2...5]y\\}[\\operatorname{floor}(\\left|y\\right|)]>1"],
            &["\\operatorname{normaldist}(1,2).\\operatorname{pdf}(xy/3)>0.1"],
            &["\\operatorname{normaldist}(1,2).\\operatorname{cdf}(xy/3)>0.5"],
            &["\\operatorname{normaldist}(1,2).\\operatorname{cdf}(x,y)>0.5"],
            &["\\operatorname{tdist}(3).\\operatorname{pdf}(xy/3)>0.1"],
            &["\\operatorname{tdist}(3).\\operatorname{cdf}(xy/3)>0.5"],
            &["\\operatorname{tdist}(3).\\operatorname{cdf}(x,y)>0.5"],
            &["\\operatorname{tdist}(4,1,2).\\operatorname{pdf}(xy/3)>0.1"],
            &["\\operatorname{tdist}(4,1,2).\\operatorname{cdf}(xy/3)>0.5"],
            &["\\operatorname{tdist}(4,1,2).\\operatorname{cdf}(x,y)>0.5"],
            &["\\operatorname{tdist}(1).\\operatorname{pdf}(xy/3)>0.1"],
            &["\\operatorname{tdist}(1).\\operatorname{cdf}(xy/3)>0.5"],
            &["\\operatorname{tdist}(1).\\operatorname{cdf}(x,y)>0.5"],
            &["\\operatorname{uniformdist}(-1,3).\\operatorname{pdf}(xy/3)>0.1"],
            &["\\operatorname{uniformdist}(-1,3).\\operatorname{cdf}(xy/3)>0.5"],
            &["\\operatorname{uniformdist}(-1,3).\\operatorname{cdf}(x,y)>0.5"],
            &["\\operatorname{binomialdist}(9,0.4).\\operatorname{pdf}(xy/3)>0.1"],
            &["\\operatorname{binomialdist}(9,0.4).\\operatorname{cdf}(xy/3)>0.5"],
            &["\\operatorname{binomialdist}(9,0.4).\\operatorname{cdf}(x,y)>0.5"],
            &["\\operatorname{poissondist}(4).\\operatorname{pdf}(xy/3)>0.1"],
            &["\\operatorname{poissondist}(4).\\operatorname{cdf}(xy/3)>0.5"],
            &["\\operatorname{poissondist}(4).\\operatorname{cdf}(x,y)>0.5"],
            &["\\operatorname{geodist}(0.3).\\operatorname{pdf}(xy/3)>0.1"],
            &["\\operatorname{geodist}(0.3).\\operatorname{cdf}(xy/3)>0.5"],
            &["\\operatorname{geodist}(0.3).\\operatorname{cdf}(x,y)>0.5"],
            &["\\operatorname{nCr}(x,3)>y"],
            &["\\operatorname{nPr}(x,y)>1"],
            &["c_{omplex}=1", "\\operatorname{real}(\\sin(x+iy))+2\\operatorname{imag}(\\sin((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\cos(x+iy))+2\\operatorname{imag}(\\cos((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\tan(x+iy))+2\\operatorname{imag}(\\tan((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\cot(x+iy))+2\\operatorname{imag}(\\cot((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\sec(x+iy))+2\\operatorname{imag}(\\sec((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\csc(x+iy))+2\\operatorname{imag}(\\csc((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\sinh(x+iy))+2\\operatorname{imag}(\\sinh((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\cosh(x+iy))+2\\operatorname{imag}(\\cosh((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\tanh(x+iy))+2\\operatorname{imag}(\\tanh((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\coth(x+iy))+2\\operatorname{imag}(\\coth((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{sech}(x+iy))+2\\operatorname{imag}(\\operatorname{sech}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{csch}(x+iy))+2\\operatorname{imag}(\\operatorname{csch}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\arcsin(x+iy))+2\\operatorname{imag}(\\arcsin((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\arccos(x+iy))+2\\operatorname{imag}(\\arccos((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\arctan(x+iy))+2\\operatorname{imag}(\\arctan((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{arccot}(x+iy))+2\\operatorname{imag}(\\operatorname{arccot}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{arcsec}(x+iy))+2\\operatorname{imag}(\\operatorname{arcsec}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{arccsc}(x+iy))+2\\operatorname{imag}(\\operatorname{arccsc}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{arcsinh}(x+iy))+2\\operatorname{imag}(\\operatorname{arcsinh}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{arccosh}(x+iy))+2\\operatorname{imag}(\\operatorname{arccosh}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{arctanh}(x+iy))+2\\operatorname{imag}(\\operatorname{arctanh}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{arcsech}(x+iy))+2\\operatorname{imag}(\\operatorname{arcsech}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{arccsch}(x+iy))+2\\operatorname{imag}(\\operatorname{arccsch}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{arccoth}(x+iy))+2\\operatorname{imag}(\\operatorname{arccoth}((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\ln(x+iy))+2\\operatorname{imag}(\\ln((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\log(x+iy))+2\\operatorname{imag}(\\log((x+iy)/3))>0.3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\sqrt{x+iy})>1.5"],
            &["c_{omplex}=1", "\\operatorname{imag}(\\sqrt{x+iy})>1"],
            &["c_{omplex}=1", "\\operatorname{arg}(x+iy)>1"],
            &["c_{omplex}=1", "\\operatorname{real}(\\operatorname{sign}(x+iy))>0.3"],
            &["c_{omplex}=1", "\\left|\\operatorname{floor}(x+iy)+\\operatorname{ceil}(y+ix)-\\operatorname{round}(x-iy)\\right|>3"],
            &["c_{omplex}=1", "\\operatorname{real}(\\log_{1+i}(x+iy))>0.3"],
        ];
        let mut by_number = vec![];
        for lines in cases {
            let mut g = graph(lines);
            let i = lines.len() - 1;
            let c = g.items[i].curve.clone().unwrap_or_else(|| panic!("{lines:?} is no area: {:?}", g.says(i).error));
            for (n, _) in &c.parts {
                let params = g.defs[*n as usize].params.clone().unwrap();
                let (code, ty) = g.instance(*n, &params, &vec![Ty::Num; params.len()], &[]).unwrap_or_else(|e| panic!("{lines:?}: {}", e.text));
                let code = g.codes[code as usize].clone();
                g.begin_reading();
                let flat = g.flat(&[code.clone()], params.len()).unwrap_or_else(|| panic!("{lines:?} was refused"));
                let plan = Plan::new(flat);
                let mut d = plan.desk();
                let places: Vec<[f64; 2]> = (0..300).map(|k| [((k * 7919) % 2003) as f64 / 100.0 - 10.0 + (k % 3) as f64 * 0.0037, ((k * 104729) % 1201) as f64 / 100.0 - 6.0 + (k % 5) as f64 * 0.0011]).collect();
                let (x, y): (Vec<f64>, Vec<f64>) = places.iter().map(|p| (p[0], p[1])).unzip();
                let mut out = vec![];
                plan.all(&mut d, &[&x[..], &y[..]][..params.len()], &mut out);
                let wide = plan.flat.outs.len();
                assert!(out.iter().any(|v| v.is_finite()), "{lines:?} is undefined everywhere");
                for (k, p) in places.iter().enumerate() {
                    let v = g.run_with(&code, &p[..params.len()]);
                    let v = crate::complex::plainly(v, false);
                    let all: Vec<f64> = if ty.is_list() { v.nums().iter().map(|n| n.v()).collect() } else { vec![v.num().v()] };
                    for (e, a) in all.iter().enumerate() {
                        let b = if is_pair(ty.element()) { let (a, b) = (out[k * wide + 2 * e], out[k * wide + 2 * e + 1]); if b == 0.0 { a } else { f64::NAN } } else { out[k * wide + e] };
                        let near = a == &b || a.is_nan() && b.is_nan() || (a - b).abs() <= 1e-9 * a.abs().max(1.0);
                        assert!(near, "{lines:?} at {p:?}, element {e}: {a} and {b}");
                    }
                }
                // each element by its number
                if ty.is_list() {
                    let parts = if is_pair(ty.element()) { 2 } else { 1 };
                    let ways = g.stretches(&[code.clone()], params.len(), wide / parts).unwrap_or_else(|| panic!("{lines:?}: no stretches"));
                    by_number.push(ways.from.len());
                    for (n, &from) in ways.from.iter().enumerate() {
                        let any = Plan::new(ways.flat.only(&(n * parts..(n + 1) * parts).collect::<Vec<_>>()));
                        for e in from..ways.from.get(n + 1).copied().unwrap_or(wide / parts) {
                            let mut own = vec![];
                            let k = vec![e as f64; x.len()];
                            any.all(&mut any.desk(), &[&x[..], if params.len() == 2 { &y[..] } else { &k[..] }, &k[..]][..params.len() + 1], &mut own);
                            for (a, b) in own.chunks(parts).zip(out.chunks(wide)) {
                                for p in 0..parts {
                                    let b = b[e * parts + p];
                                    assert!((a[p] - b).abs() <= 1e-9 * b.abs().max(1.0) || a[p].is_nan() && b.is_nan(), "{lines:?}, element {e}: {} {b}", a[p]);
                                }
                            }
                        }
                    }
                }
                // the same for a part of it
                if wide > 1 {
                    let part = Plan::new(plan.flat.only(&[wide - 1]));
                    let mut few = vec![];
                    part.all(&mut part.desk(), &[&x[..], &y[..]][..params.len()], &mut few);
                    for k in 0..places.len() {
                        let (a, b) = (few[k], out[k * wide + wide - 1]);
                        assert!(a == b || a.is_nan() && b.is_nan(), "{lines:?}: {a} {b}");
                    }
                }
            }
        }
        // in how many ways the elements of these lists are made
        assert_eq!(by_number, [1, 1, 3, 6, 1, 2, 1]);
    }
    /// integrals are as near as a picture needs, and say so
    #[test]
    fn integrals_are_near() {
        for (line, most) in [("\\int_{0}^{x}t^{2}dt>y", 0), ("\\int_{0}^{x}\\sin(yt^{2})dt>0.5", 0), ("\\int_{y}^{x}e^{-t^{2}}dt>0.1", 0), ("\\int_{-\\infty}^{x}e^{-t^{2}}dt>y", 0), ("\\int_{x}^{\\infty}\\frac{1}{t^{2}+1}dt>y", 0),
            ("\\int_{0}^{1}\\cos(xt+y)dt>0", 0), ("\\int_{0}^{x}\\ln(t+7)dt>y", 3), ("\\int_{0}^{x}\\frac{1}{t}dt>y", 0), ("\\int_{0}^{1}\\int_{0}^{x}\\cos(ts+y)dtds>0.2", 0), ("\\sum_{n=1}^{3}\\int_{0}^{x}\\cos(nt)dt>y", 0), ("\\int_{0}^{x}\\left|\\sin(t)\\right|dt>y", 64), ("\\int_{1}^{x}\\frac{1}{t}dt>y", 0), ("\\int_{1}^{x}\\frac{1}{t-0.3}dt>y", 0), ("\\int_{0}^{x^{2}+1}\\frac{1}{\\sqrt{t}}dt>y", 64)] {
            let mut g = graph(&[line]);
            let c = g.items[0].curve.clone().unwrap_or_else(|| panic!("{line}: {:?}", g.says(0).error));
            let (code, _) = g.instance(c.parts[0].0, &g.defs[c.parts[0].0 as usize].params.clone().unwrap(), &[Ty::Num; 2], &[]).unwrap_or_else(|e| panic!("{}", e.text));
            let code = g.codes[code as usize].clone();
            g.begin_reading();
            let plan = Plan::new(g.flat(&[code.clone()], 2).unwrap_or_else(|| panic!("{line} was refused")));
            assert!(plan.flat.rough);
            let places: Vec<[f64; 2]> = (0..64).map(|k| [((k * 7919) % 2003) as f64 / 100.0 - 10.0, ((k * 104729) % 1201) as f64 / 100.0 - 6.0]).collect();
            let (x, y): (Vec<f64>, Vec<f64>) = places.iter().map(|p| (p[0], p[1])).unzip();
            let mut out = vec![];
            plan.all(&mut plan.desk(), &[&x[..], &y[..]], &mut out);
            let mut bad = vec![];
            for (p, b) in places.iter().zip(&out) {
                let a = g.run_with(&code, p).num().v();
                assert!(!line.contains("\\left|") || (a - b).abs() < 2e-3, "{line} at {p:?}: {a} and {b}");
                if !(a.is_nan() && b.is_nan() || (a - b).abs() <= 1e-6 * a.abs().max(1.0)) { bad.push((*p, a, *b)); }
            }
            assert!(bad.len() <= most, "{line}: {} differ, such as {:?}", bad.len(), &bad[..bad.len().min(4)]);
        }
    }
    /// what hangs on x or on y alone is worked out once for each of them, and gives the same to the last bit
    #[test]
    fn parts_are_the_same() {
        for (line, split) in [("\\int_{1}^{x}\\frac{1}{t}dt>y", true), ("\\sum_{n=1}^{200}\\sin(nx)/n+\\sum_{n=1}^{100}\\cos(ny)/n>xy/9", true), ("\\sum_{n=1}^{90}\\sin(nx)\\cdot y^{n}>\\sum_{k=1}^{99}\\cos(ky)", true),
            ("\\int_{0}^{y}\\sin(t^{2})dt\\cdot\\sum_{n=1}^{40}\\sin(nx+y\\sum_{k=1}^{50}\\cos(kx))>0.1", true), ("\\sum_{n=1}^{200}\\sin(nx+y)>0", false), ("x^{2}+y^{2}<9", false)] {
            let mut g = graph(&[line]);
            let c = g.items[0].curve.clone().unwrap_or_else(|| panic!("{line}: {:?}", g.says(0).error));
            let (code, _) = g.instance(c.parts[0].0, &g.defs[c.parts[0].0 as usize].params.clone().unwrap(), &[Ty::Num; 2], &[]).unwrap_or_else(|e| panic!("{}", e.text));
            let code = g.codes[code as usize].clone();
            g.begin_reading();
            let plan = Plan::new(g.flat(&[code], 2).unwrap_or_else(|| panic!("{line} was refused")));
            assert_eq!(plan.split.is_some(), split, "{line}");
            let (x, y): (Vec<f64>, Vec<f64>) = (0..900).map(|k| ((k % 30) as f64 * 0.37 - 5.0, (k / 30) as f64 * 0.41 - 6.0)).unzip();
            let whole = Plan::whole(plan.flat.clone());
            let (mut a, mut b) = (vec![], vec![]);
            // twice: the second time all of it is known
            for _ in 0..2 {
                (a, b) = (vec![], vec![]);
                plan.all(&mut plan.desk(), &[&x, &y], &mut a);
                whole.all(&mut whole.desk(), &[&x, &y], &mut b);
                // (an integral goes on from the last x: as near, but not the same)
                let same = |a: f64, b: f64| a.to_bits() == b.to_bits() || a.is_nan() && b.is_nan() || line.contains("int") && (a - b).abs() < 1e-5 * b.abs().max(1.0);
                assert!(a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| same(*a, *b)), "{line}");
            }
        }
    }
    /// Integrals up to x go on from the last x, and are as near as those from the beginning; also in another order, back and forth, beyond a pole,
    /// with both signs, and where they can't.
    #[test]
    fn integrals_go_on() {
        for (line, goes_on) in [("\\int_{0}^{x}\\sin(t^{2})dt>y", 1), ("\\int_{0.01}^{x}\\frac{1}{t}dt>y", 1), ("\\int_{-0.03}^{x}\\frac{1}{t}dt>y", 1), ("\\int_{1}^{x}\\tan(t)dt>y", 1), ("\\int_{0}^{x}\\frac{1}{(t-0.3)^{2}}dt>y", 1),
            ("\\int_{1}^{x}\\left(\\frac{1}{t-2}+\\sin(t)\\right)dt>y", 1), ("\\int_{x}^{5}\\frac{t}{t^{2}-2}dt>y", 1), ("\\int_{1}^{x}\\sum_{n=1}^{3}\\frac{1}{t+n}dt>y", 1), ("\\int_{x}^{1}\\sin(t^{2})dt>y", 1), ("\\int_{1}^{x}\\frac{1}{t}dt>y", 1), ("\\int_{1}^{x}\\frac{x-1}{t}dt>y", 0), ("\\int_{0}^{x}xt\\,dt>y", 0), ("\\int_{0}^{x^{2}}\\cos(t)dt\\cdot x>y", 1),
            ("\\int_{0}^{x}\\left|\\sin(3t)\\right|dt+\\int_{1}^{\\sin(x)}e^{t}dt>y", 2), ("\\int_{0}^{x}\\left\\{t>2:t,1\\right\\}dt>y", 1), ("\\int_{-1}^{x}\\sqrt{t+3}dt>y", 1), ("\\int_{0}^{x}\\frac{1}{\\sqrt{\\left|t\\right|}}dt>y", 1), ("\\int_{x}^{x+1}t^{3}dt>y", 0), ("\\int_{-\\infty}^{x}e^{-t^{2}}dt>y", 1), ("\\int_{x}^{\\infty}e^{-\\left|t\\right|}dt>y", 1),
            ("\\int_{\\infty}^{x}e^{-t^{2}}dt>y", 1), ("\\int_{x}^{-\\infty}e^{-t^{2}}dt>y", 1), ("\\int_{-\\infty}^{x}\\frac{1}{t^{2}}dt>y", 1), ("\\int_{-\\infty}^{x}e^{-xt^{2}}dt>y", 0)] {
            let mut g = graph(&[line]);
            let c = g.items[0].curve.clone().unwrap_or_else(|| panic!("{line}: {:?}", g.says(0).error));
            let (code, _) = g.instance(c.parts[0].0, &g.defs[c.parts[0].0 as usize].params.clone().unwrap(), &[Ty::Num; 2], &[]).unwrap_or_else(|e| panic!("{}", e.text));
            let code = g.codes[code as usize].clone();
            g.begin_reading();
            let plan = Plan::new(g.flat(&[code.clone()], 2).unwrap_or_else(|| panic!("{line} was refused")));
            assert_eq!(plan.split.as_ref().map_or(0, |s| s.goes_on()), goes_on, "{line}");
            let whole = Plan::whole(plan.flat.clone());
            for (from, step, many) in [(-8.0, 0.25, 64), (7.9, -0.31, 50), (0.0, 1.0, 1), (-3.0, 0.0625, 100), (2.03, 0.001, 200), (-8.0, 0.25, 64)] {
                let x: Vec<f64> = (0..many).map(|k| from + step * k as f64).collect();
                let y = vec![0.5; x.len()];
                let (mut a, mut b) = (vec![], vec![]);
                plan.all(&mut plan.desk(), &[&x, &y], &mut a);
                whole.all(&mut whole.desk(), &[&x, &y], &mut b);
                for ((x, a), b) in x.iter().zip(&a).zip(&b) {
                    // what the evaluator says; from the beginning it may miss a corner or a jump
                    let right = g.run_with(&code, &[*x, 0.5]).num().v();
                    let off = |v: f64| if v.is_nan() && right.is_nan() { 0.0 } else if v.is_nan() || right.is_nan() { f64::INFINITY } else { (v - right).abs() / right.abs().max(1.0) };
                    assert!(off(*a) <= off(*b).max(1e-3), "{line} at {x}: {a}, not {right}; from the beginning {b}");
                }
            }
        }
    }
    /// what can't be flat is said to be so, and other values aren't disturbed
    #[test]
    fn some_are_refused() {
        for lines in [&["\\operatorname{unique}([x,y,1])[1]>0.5"][..], &["\\operatorname{tdist}(2.5).\\operatorname{cdf}(x)>y"], &["x^{\\frac{\\operatorname{floor}(y)}{3}}>1"], &["f(n)=\\left\\{n<0:1,f(n-x^2-1)\\right\\}", "f(y)>0"]] {
            let mut g = graph(lines);
            let c = g.items[lines.len() - 1].curve.clone().unwrap();
            let (code, _) = g.instance(c.parts[0].0, &g.defs[c.parts[0].0 as usize].params.clone().unwrap(), &[Ty::Num; 2], &[]).unwrap_or_else(|e| panic!("{}", e.text));
            let code = g.codes[code as usize].clone();
            g.begin_reading();
            assert!(g.flat(&[code], 2).is_none(), "{lines:?}");
            assert!(g.failed.is_none());
        }
    }
}
