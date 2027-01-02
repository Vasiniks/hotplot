//! Working out values. A definition is only computed when something needs it, and again only when something it READ last time
//! has a new value (`Graph::fresh`): a picture that is hidden never asks for its size, so nothing behind the size runs.
use crate::chance::Dice;
use crate::row::{Part, Row};
use crate::code::{Bin, Code, Draw, Fold, Id, Map, Node, Run, Un};
use crate::graph::Graph;
use crate::num::{self, float, Num, NAN, ONE, ZERO};
use crate::parse::{Big, Cmp};
use crate::things::Rows;
use crate::value::{Data, Fact, Point, Ty, Val, NO_POINT};
use std::collections::HashMap;
use std::rc::Rc;

pub const LONGEST: usize = 10_000;
/// so many calls of functions that call themselves may be open at once, as in Desmos
pub const DEEPEST: usize = 10_000;
/// so many one inside the other at once, with what the stack takes. A browser's is small: what lies deeper is worked out first there (`inner_first`)
pub const STEP: usize = if cfg!(target_arch = "wasm32") { 150 } else { DEEPEST };
/// a call that has to wait for the stack: the function, what it is given, that as a key, and how many calls are open around it
pub struct Waits {
    code: u32,
    args: Vec<Val>,
    key: Vec<u64>,
    around: usize,
}

/// What a function that calls itself gave, and all its calls of others in it: good for everybody who asks as long as `now` is the same,
/// so f(10), f(20) and f(30) in three items go the way once. `reads` are the names it hung on: who takes a value from here hangs on them too.
#[derive(Default)]
pub struct Shared {
    pub now: u64,
    /// it reads under a number of its own
    pub reader: u64,
    reads: Vec<u32>,
    /// who was told of `reads` last
    told: u64,
    gave: HashMap<(u32, Vec<u64>), Val, Quick>,
    /// How far those got that count up (abreast.rs): where each began, where it is, and what it gave there.
    pub stood: HashMap<(u32, Vec<u64>), (f64, f64, Vec<Num>), Quick>,
    /// so many numbers are kept here
    pub size: usize,
    /// the lists that were given, so that no other one comes to lie in their place
    given: Vec<Val>,
}
impl Shared {
    pub fn begun(now: u64, reader: u64) -> Shared { Shared { now, reader, ..Shared::default() } }
}
/// with more than this it begins anew
pub const SHARED: usize = 1 << 22;

/// what is given back where counting in floats only ends (num.rs)
trait Settle: Sized {
    fn settled(self) -> Self { self }
}
impl Settle for () {}
impl Settle for bool {}
impl Settle for Num {
    fn settled(self) -> Self { Num::settled(self) }
}
impl Settle for Point {
    fn settled(self) -> Self { self.map(Num::settled) }
}
/// A quick hash for numbers that nobody chose to be bad for it: the usual one took longer than what it remembers.
#[derive(Clone, Copy, Default)]
pub struct Quick;
pub struct Mixed(u64);
impl std::hash::BuildHasher for Quick {
    type Hasher = Mixed;
    fn build_hasher(&self) -> Mixed { Mixed(0) }
}
impl std::hash::Hasher for Mixed {
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes.chunks(8) {
            let mut all = [0; 8];
            all[..b.len()].copy_from_slice(b);
            self.write_u64(u64::from_le_bytes(all));
        }
    }
    fn write_u64(&mut self, n: u64) {
        // (the numbers of a grid differ in their upper digits only)
        let x = (self.0.rotate_left(26) ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = x ^ x >> 32;
    }
    fn write_u32(&mut self, n: u32) { self.write_u64(n as u64) }
    fn write_usize(&mut self, n: usize) { self.write_u64(n as u64) }
    fn finish(&self) -> u64 { self.0.wrapping_mul(0xd6e8_feb8_6659_fd93) }
}

/// a list of numbers, points or points in space
pub fn is_row(t: Ty) -> bool {
    matches!(t, Ty::Nums | Ty::Points | Ty::Things(crate::value::Thing::Space))
}
/// Stands for the numbers in such a list, 128 bits long: two lists with the same one are the same. (The numbers themselves would fill the memory: a function
/// that calls itself 1000 times with a list of 1000 points remembers them each time.)
fn digest(v: &Val) -> [u64; 3] {
    let mut h = [0x9e37_79b9_7f4a_7c15u64, 0xc2b2_ae3d_27d4_eb4f];
    let mut add = |x: u64| {
        for (h, k) in h.iter_mut().zip([0xa076_1d64_78bd_642fu64, 0xe703_7ed1_a0b4_28db]) {
            let y = (*h ^ x) as u128 * (k ^ x.rotate_left(32)) as u128;
            *h = (y as u64 ^ (y >> 64) as u64).wrapping_add(h.rotate_left(23));
        }
    };
    match v {
        Val::Nums(l) => l.iter().for_each(|n| add(n.v().to_bits())),
        Val::Points(l) => l.iter().flatten().for_each(|n| add(n.v().to_bits())),
        Val::Things(l) => l.iter().flat_map(|d| d.space().unwrap_or([NAN; 3])).for_each(|n| add(n.v().to_bits())),
        _ => {}
    }
    add(v.len() as u64);
    [h[0], h[1], v.len() as u64]
}

impl Settle for Val {
    fn settled(self) -> Self { counted(self, Num::is_plain, Num::settled) }
}
/// a value with its numbers changed; the same one where there is nothing to change
fn counted(v: Val, ask: fn(Num) -> bool, f: fn(Num) -> Num) -> Val {
    match v {
        Val::Num(n) => Val::Num(f(n)),
        Val::Point(p) => Val::Point(p.map(f)),
        Val::Nums(l) if l.iter().any(|&n| ask(n)) => Val::Nums(Row::new(l.iter().map(|&n| f(n)).collect())),
        Val::Points(l) if l.iter().any(|p| p.iter().any(|&n| ask(n))) => Val::Points(Row::new(l.iter().map(|p| p.map(f)).collect())),
        Val::Thing(d) => match &*d {
            Data::Facts(kind, l) if l.iter().any(|n| matches!(n, Fact::One(n) if ask(*n))) => {
                Val::Thing(Rc::new(Data::Facts(*kind, l.iter().map(|n| match n { Fact::One(n) => Fact::One(f(*n)), n => n.clone() }).collect())))
            }
            Data::Matrix { wide, cells } if cells.iter().any(|&n| ask(n)) => Val::Thing(Rc::new(Data::Matrix { wide: *wide, cells: cells.iter().map(|&n| f(n)).collect() })),
            _ => Val::Thing(d),
        },
        v => v,
    }
}

pub fn un(op: Un, a: Num) -> Num {
    match op {
        Un::Neg => a.neg(),
        Un::Floor => a.floor(),
        Un::Ceil => a.ceil(),
        Un::Round => a.round(),
        Un::Abs => a.abs(),
        Un::Sign => a.sign(),
        Un::Sqrt => a.sqrt(),
        _ => {
            let x = a.v();
            a.gives(match op {
                Un::Exp => crate::js::exp(x),
                Un::Ln => crate::js::ln(x),
                Un::Log => num::log10(x),
                Un::Sin => num::sin(x),
                Un::Cos => num::cos(x),
                Un::Tan => num::tan(x),
                Un::Arcsin => crate::js::asin(x),
                Un::Arccos => crate::js::acos(x),
                Un::Arctan => crate::js::atan(x),
                Un::Sinh => crate::js::sinh(x),
                Un::Cosh => crate::js::cosh(x),
                Un::Tanh => crate::js::tanh(x),
                Un::Csc => 1.0 / num::sin(x),
                Un::Sec => 1.0 / num::cos(x),
                Un::Cot => 1.0 / num::tan(x),
                _ => num::factorial(x),
            })
        }
    }
}

pub fn bin(op: Bin, a: Num, b: Num) -> Num {
    match op {
        Bin::Add => a.add(b),
        Bin::Sub => a.sub(b),
        Bin::Mul => a.mul(b),
        Bin::Div => a.div(b),
        Bin::Pow => a.pow(b),
        Bin::Mod => a.modulo(b),
        Bin::Min | Bin::Max => {
            let (x, y) = (a.v(), b.v());
            a.add(b).gives(if x.is_nan() || y.is_nan() { f64::NAN } else if (x < y) == (op == Bin::Min) { x } else { y })
        }
        Bin::RoundTo => a.round_to(b),
        Bin::LogBase => {
            if b.v() == 0.0 {
                return NAN;
            }
            let r = if b.v() == 2.0 { crate::js::log2(a.v()) } else { crate::js::ln(a.v()) / crate::js::ln(b.v()) };
            a.add(b).gives(if (r - r.round()).abs() < 1e-12 && b.v().powi(r.round() as i32) == a.v() { r.round() } else { r })
        }
        Bin::Arctan2 => a.add(b).gives(crate::js::atan2(a.v(), b.v())),
        Bin::Gcd | Bin::Lcm => {
            let (x, y) = (a.v().round().abs(), b.v().round().abs());
            if !(x + y < num::MAX) {
                return NAN;
            }
            // (below 2^53 whole numbers give the same, faster)
            let (mut p, mut q) = (x as u64, y as u64);
            while q != 0 {
                (p, q) = if p >> 32 == 0 && q >> 32 == 0 { (q, (p as u32 % q as u32) as u64) } else { (q, p % q) };
            }
            let p = p as f64;
            float(if op == Bin::Gcd { p } else if p == 0.0 { 0.0 } else { x / p * y })
        }
    }
}

pub fn place_in(i: Num) -> usize {
    let k = i.floor().n;
    if k >= 1.0 && k < 1e9 { k as usize - 1 } else { usize::MAX }
}

/// what an action sets
pub struct Write {
    pub name: u32,
    pub value: Val,
    /// random numbers were drawn for it
    pub drawn: bool,
}

/// a list where it already lies, or one just made
enum Held {
    Slot(usize),
    Global(u32),
    Own(Val),
}

impl Graph {
    // ---------------------------------------------------------------- definitions

    /// `fresh`, but what takes long is left off when the time is over, to go on from there the next time. False: it isn't done, and d has its earlier value.
    pub fn fresh_until(&mut self, d: u32, until: web_time::Instant) -> bool {
        self.until = Some(until);
        self.fresh(d);
        self.until = None;
        let stopped = std::mem::take(&mut self.halt);
        if !stopped { self.halted.clear() }
        !stopped
    }
    /// bring definition d up to date
    pub fn fresh(&mut self, d: u32) {
        let k = d as usize;
        if self.defs[k].checked == self.now {
            return;
        }
        if self.defs[k].fixed {
            self.defs[k].checked = self.now;
            return;
        }
        // (only the value that was asked for, not one that it reads)
        let halts = (self.until.take(), std::mem::take(&mut self.halt));
        self.renew_value(d, halts.0);
        (self.until, self.halt) = (halts.0, self.halt || halts.1);
    }
    fn renew_value(&mut self, d: u32, until: Option<web_time::Instant>) {
        let k = d as usize;
        self.ready(d);
        if !matches!(self.defs[k].val, Val::None) {
            let since = self.defs[k].checked;
            let mut i = 0;
            let mut stale = false;
            while i < self.defs[k].reads.len() {
                let r = self.defs[k].reads[i];
                self.fresh(r);
                if self.defs[r as usize].changed > since {
                    stale = true;
                    break;
                }
                i += 1;
            }
            if !stale {
                self.defs[k].checked = self.now;
                return;
            }
        }
        let Some(code) = self.defs[k].code.clone() else {
            // a mistake found when compiling: whoever reads it was refused too
            self.defs[k].checked = self.now;
            return;
        };
        self.count += 1;
        let before = (self.reader, self.failed.take(), self.reading.len(), self.go_in(), std::mem::take(&mut self.acting), std::mem::take(&mut self.plain));
        let calls = (std::mem::take(&mut self.depth), std::mem::take(&mut self.too_deep), std::mem::take(&mut self.around), self.waits.take());
        self.reader = self.count;
        let start = self.watch.then(|| (web_time::Instant::now(), std::mem::take(&mut self.inside)));
        self.until = until;
        let v = self.run(&code, &[]);
        self.until = None;
        let failed = self.failed.take();
        let def = &mut self.defs[k];
        if let Some((s, before)) = start {
            let all = s.elapsed().as_nanos() as u64;
            def.spent += all.saturating_sub(self.inside);
            def.runs += 1;
            self.inside = before + all;
        }
        if self.halt {
            self.reading.truncate(before.2);
        } else {
            let v = if failed.is_some() { Val::undefined(def.ty) } else { v };
            if def.val != v || def.failed != failed {
                def.val = v;
                def.failed = failed;
                def.changed = self.now;
            }
            def.checked = self.now;
            def.reads.clear();
            def.reads.extend(self.reading.drain(before.2..));
        }
        self.go_out(before.3);
        (self.reader, self.failed, self.acting, self.plain) = (before.0, before.1, before.4, before.5);
        (self.depth, self.too_deep, self.around, self.waits) = calls;
    }

    /// d is read by what is being worked out now
    #[inline]
    pub fn touch(&mut self, d: u32) {
        let k = d as usize;
        if self.defs[k].reader != self.reader {
            self.fresh(d);
            self.defs[k].reader = self.reader;
            self.reading.push(d);
        }
        if let Some(f) = &self.defs[k].failed {
            self.failed = Some(f.clone());
        }
    }

    /// run a piece of code in a frame of its own, starting with `args`
    fn run(&mut self, code: &Rc<Code>, args: &[Val]) -> Val {
        let from = self.slots.len();
        self.slots.extend_from_slice(args);
        self.framed(code, from, |g, c| g.val(c, c.root))
    }
    fn framed<T>(&mut self, code: &Code, from: usize, f: impl FnOnce(&mut Self, &Code) -> T) -> T {
        self.slots.resize(from + code.slots as usize, Val::None);
        let before = (self.base, self.ix);
        self.base = from;
        let v = f(self, code);
        (self.base, self.ix) = before;
        self.slots.truncate(from);
        v
    }
    /// `or`: what stands for a value when a function called itself too often
    #[inline]
    fn call<T: Settle>(&mut self, c: &Code, code: u32, args: &[Id], or: T, f: impl FnOnce(&mut Self, &Code) -> T) -> T {
        if !self.codes[code as usize].again {
            return self.called(c, code, args, f);
        }
        if self.depth == 0 {
            self.too_deep = false;
        }
        // (three times STEP: there are things that can't be kept for later, as actions)
        if self.too_deep || self.around + self.depth >= DEEPEST + self.codes[code as usize].last as usize || self.depth >= self.step.saturating_mul(3) {
            self.too_deep = true;
            return or;
        }
        self.depth += 1;
        let v = self.called(c, code, args, f);
        self.depth -= 1;
        if self.too_deep { or } else if self.plain { v } else { v.settled() }
    }
    /// a function that calls itself in several places: what it gave for the same numbers is remembered, as in Desmos
    fn value_of(&mut self, c: &Code, code: u32, args: &[Id]) -> Option<Val> {
        let of = &self.codes[code as usize];
        if !of.again {
            return None;
        }
        if let Some(place) = of.climb.as_ref().map(|c| c.place) {
            let n = self.num(c, args[place]).v();
            let y = self.climbed_before(code, n).or_else(|| {
                // (short ones call themselves as all others do)
                (n.abs() + 1.0 >= DEEPEST as f64).then(|| {
                    let args = args.iter().map(|&a| self.val(c, a)).collect();
                    self.climb(code, args)
                })?
            });
            if let Some(v) = y {
                return Some(if self.plain { v } else { v.settled() });
            }
        }
        let of = &self.codes[code as usize];
        if !(of.remember || self.step < DEEPEST) {
            return None;
        }
        if self.depth == 0 && !self.acting {
            return self.shared(c, code, args);
        }
        // it calls itself once: then it is enough to remember some of what it gives on the way, the same ones each time
        let some = of.once;
        let deepest = DEEPEST + of.last as usize;
        let ty = of.tys[of.root as usize];
        let mut key = std::mem::take(&mut self.key);
        key.clear();
        for &a in args {
            match c.tys[a as usize] {
                Ty::Num => {
                    let n = self.num(c, a);
                    key.extend([n.v().to_bits(), 0]);
                }
                Ty::Point => key.extend(self.point(c, a).iter().flat_map(|n| [n.v().to_bits(), 0])),
                Ty::Thing(crate::value::Thing::Space) => key.extend(self.val(c, a).space().iter().flat_map(|n| [n.v().to_bits(), 0])),
                t if is_row(t) => key.extend(digest(&self.val(c, a))),
                _ => return None,
            }
        }
        if self.known_for != self.reader {
            self.known.clear();
            self.known_for = self.reader;
        }
        let key = (code, key);
        let kept = !some || std::hash::BuildHasher::hash_one(&Quick, &key) >> 60 == 0;
        // (the first one may be what the last call from outside gave, and the last one what it waited for)
        if kept || self.depth <= 1 || self.depth >= self.step {
            if let Some(v) = self.known.get(&key) {
                let v = if self.plain { v.clone() } else { v.clone().settled() };
                self.key = key.1;
                return Some(v);
            }
        }
        if self.step < DEEPEST && self.depth >= self.step && self.around + self.depth < deepest {
            if !std::mem::replace(&mut self.too_deep, true) {
                let args = args.iter().map(|&a| self.val(c, a)).collect();
                self.waits = Some(Waits { code, args, key: key.1, around: self.around + self.depth });
            }
            return Some(Val::undefined(ty));
        }
        let key = if kept || self.depth == 0 { Some(key) } else { self.key = key.1; None };
        let draws = self.draws;
        let mut v = self.call(c, code, args, Val::undefined(ty), |g, c| g.val(c, c.root));
        if self.depth == 0 && self.waits.is_some() {
            let args = args.iter().map(|&a| self.val(c, a)).collect();
            v = self.inner_first(Waits { code, args, key: key.as_ref().unwrap().1.clone(), around: 0 }, draws);
        }
        if let Some(key) = key.filter(|_| self.draws == draws && self.known_for == self.reader && !self.too_deep) {
            self.note(key, &v);
        }
        Some(v)
    }
    /// ... and the outermost call, which others may have asked for before (`Shared`)
    fn shared(&mut self, c: &Code, code: u32, args: &[Id]) -> Option<Val> {
        let of = self.codes[code as usize].clone();
        let ty = of.tys[of.root as usize];
        if !args.iter().all(|&a| matches!(c.tys[a as usize], Ty::Num | Ty::Point | Ty::Thing(crate::value::Thing::Space)) || is_row(c.tys[a as usize])) {
            return None;
        }
        let (mut given, mut key) = (Vec::with_capacity(args.len()), Vec::with_capacity(args.len() * 2));
        for &a in args {
            let v = self.val(c, a);
            match &v {
                Val::Num(n) => key.extend([n.v().to_bits(), 0]),
                Val::Point(p) => p.iter().for_each(|n| key.extend([n.v().to_bits(), 0])),
                v if is_row(c.tys[a as usize]) => key.extend(digest(v)),
                v => v.space().iter().for_each(|n| key.extend([n.v().to_bits(), 0])),
            }
            given.push(if !self.plain || matches!(v, Val::Num(_) | Val::Point(_)) { counted(v, |n| !n.is_plain(), Num::plain) } else { v });
        }
        let mut s = self.shares.remove(&code).unwrap_or_default();
        if s.now != self.now || s.size > SHARED {
            self.count += 1;
            *s = Shared { now: self.now, reader: self.count, ..Shared::default() };
        }
        let key = (code, key);
        if let Some(v) = s.gave.get(&key) {
            let v = v.clone();
            self.tell(&mut s, &[]);
            self.shares.insert(code, s);
            return Some(if self.plain { v } else { v.settled() });
        }
        // it reads for itself, and remembers in `s`
        let outer = (std::mem::replace(&mut self.reader, s.reader), std::mem::replace(&mut self.known_for, s.reader),
            std::mem::replace(&mut self.known, std::mem::take(&mut s.gave)), std::mem::replace(&mut self.known_size, s.size));
        let (from, failed, draws, plain) = (self.reading.len(), self.failed.take(), self.draws, std::mem::replace(&mut self.plain, true));
        let again = (self.step < DEEPEST).then(|| given.clone());
        (self.depth, self.too_deep) = (1, false);
        let (at, inside) = (self.slots.len(), self.go_in());
        self.slots.extend(given);
        let mut v = self.framed(&of, at, |g, c| g.val(c, c.root));
        self.go_out(inside);
        self.depth = 0;
        if self.too_deep {
            v = Val::undefined(ty);
        }
        if let Some(args) = again.filter(|_| self.waits.is_some()) {
            v = self.inner_first(Waits { code, args, key: key.1.clone(), around: 0 }, draws);
        }
        let fine = self.known_for == s.reader && !self.too_deep && self.failed.is_none();
        if self.draws == draws && fine {
            self.note(key, &v);
        }
        (self.reader, self.known_for, self.plain) = (outer.0, outer.1, plain);
        (s.gave, s.size) = (std::mem::replace(&mut self.known, outer.2), std::mem::replace(&mut self.known_size, outer.3));
        self.failed = self.failed.take().or(failed);
        let new: Vec<u32> = self.reading.drain(from..).collect();
        self.tell(&mut s, &new);
        // (what goes wrong is said by working it out)
        if fine {
            self.shares.insert(code, s);
        }
        let v = if plain { v } else { v.settled() };
        Some(v)
    }
    /// a function that gives a list for a list, and nothing but numbers and points beside it
    fn lists_go_in(&self, c: &Code, code: u32, args: &[Id]) -> bool {
        let tys = || args.iter().map(|&a| c.tys[a as usize]);
        !self.codes[code as usize].again && tys().any(|t| matches!(t, Ty::Nums | Ty::Points)) && tys().all(|t| matches!(t, Ty::Num | Ty::Point | Ty::Nums | Ty::Points))
    }
    /// What it gives for the same lists is worked out once (`Shared`). They are the same if they lie in the same place.
    fn shared_list(&mut self, c: &Code, code: u32, args: &[Id]) -> Val {
        let given: Vec<Val> = args.iter().map(|&a| self.val(c, a)).collect();
        let mut key = vec![self.plain as u64];
        for v in &given {
            match v {
                Val::Nums(l) => key.extend(l.place()),
                Val::Points(l) => key.extend(l.place()),
                Val::Point(p) => key.extend(p.iter().flat_map(|n| [n.n.to_bits(), n.d.to_bits()])),
                v => { let n = v.num(); key.extend([n.n.to_bits(), n.d.to_bits()]) }
            }
        }
        let mut s = self.shares.remove(&code).unwrap_or_default();
        if s.now != self.now || s.size > SHARED {
            self.count += 1;
            *s = Shared { now: self.now, reader: self.count, ..Shared::default() };
        }
        let key = (code, key);
        if let Some(v) = s.gave.get(&key) {
            let v = v.clone();
            self.tell(&mut s, &[]);
            self.shares.insert(code, s);
            return v;
        }
        let (outer, from, failed, draws) = (std::mem::replace(&mut self.reader, s.reader), self.reading.len(), self.failed.take(), self.draws);
        let (of, at, inside) = (self.codes[code as usize].clone(), self.slots.len(), self.go_in());
        self.slots.extend(given.iter().cloned());
        let v = self.framed(&of, at, |g, c| g.val(c, c.root));
        self.go_out(inside);
        self.reader = outer;
        let fine = self.failed.is_none();
        self.failed = self.failed.take().or(failed);
        let new: Vec<u32> = self.reading.drain(from..).collect();
        self.tell(&mut s, &new);
        if fine {
            if self.draws == draws {
                s.size += v.len() + given.iter().map(Val::len).sum::<usize>();
                s.given.extend(given);
                s.gave.insert(key, v.clone());
            }
            self.shares.insert(code, s);
        }
        v
    }
    /// who works something out now hangs on all that `s` hangs on; `new` was read for it just now
    pub fn tell(&mut self, s: &mut Shared, new: &[u32]) {
        let known = s.reads.len();
        for &d in new {
            if !s.reads.contains(&d) {
                s.reads.push(d);
            }
        }
        let told = if s.told == self.reader { known } else { 0 };
        self.reading.extend_from_slice(&s.reads[told..]);
        for &d in new.iter().chain(&s.reads[told..]) {
            self.defs[d as usize].reader = self.reader;
        }
        s.told = self.reader;
    }
    fn note(&mut self, key: (u32, Vec<u64>), v: &Val) {
        self.known_size += v.len().max(1);
        self.known.insert(key, v.clone());
    }
    /// The call `first` met another one too deep in it, which waits: that one is worked out before, or what it waits for, and remembered.
    fn inner_first(&mut self, first: Waits, draws: u64) -> Val {
        let nothing = Val::undefined(self.codes[first.code as usize].tys[self.codes[first.code as usize].root as usize]);
        let mut todo = vec![first];
        todo.extend(self.waits.take());
        while let Some(w) = todo.pop() {
            (self.draws, self.too_deep, self.around, self.depth) = (draws, false, w.around, 1);
            let code = self.codes[w.code as usize].clone();
            let v = self.of_itself(&code, w.args.clone());
            (self.around, self.depth) = (0, 0);
            match self.waits.take() {
                Some(inner) => todo.extend([w, inner]),
                None if self.too_deep => break,
                None if todo.is_empty() => return if self.plain { v } else { v.settled() },
                // what was drawn by chance would be another number the next time
                None if self.draws != draws => break,
                None => {
                    if self.known_for != self.reader {
                        self.known.clear();
                        self.known_for = self.reader;
                    }
                    self.note((w.code, w.key), &v);
                }
            }
        }
        self.too_deep = true;
        nothing
    }
    /// what a function gives for these values: nothing around it plays a part
    pub fn of_itself(&mut self, code: &Rc<Code>, args: Vec<Val>) -> Val {
        let (from, key, plain) = (self.slots.len(), self.go_in(), std::mem::replace(&mut self.plain, true));
        self.slots.extend(args.into_iter().map(|v| counted(v, |n| !n.is_plain(), Num::plain)));
        let v = self.framed(code, from, |g, c| g.val(c, c.root));
        self.go_out(key);
        self.plain = plain;
        v
    }
    /// the value of a definition that is a number
    pub fn number_of(&mut self, d: u32) -> Option<f64> {
        self.defs.get(d as usize)?.code.as_ref()?;
        self.touch(d);
        match &self.defs[d as usize].val { Val::Num(n) => Some(n.v()), _ => None }
    }
    fn called<T>(&mut self, c: &Code, code: u32, args: &[Id], f: impl FnOnce(&mut Self, &Code) -> T) -> T {
        let (from, plain) = (self.slots.len(), self.plain);
        let again = self.codes[code as usize].again;
        for &a in args {
            let mut v = self.val(c, a);
            // (lists from inside stay as they are: they are long, and share their places)
            if again && (!plain || matches!(v, Val::Num(_) | Val::Point(_))) {
                v = counted(v, |n| !n.is_plain(), Num::plain);
            }
            self.slots.push(v);
        }
        let code = self.codes[code as usize].clone();
        let key = self.go_in();
        self.plain = plain || again;
        let v = self.framed(&code, from, f);
        self.go_out(key);
        self.plain = plain;
        v
    }

    /// what an action definition or a click would set, in order
    pub fn act_of(&mut self, d: u32) -> Result<Vec<Write>, Rc<str>> {
        self.ready(d);
        let Some(code) = self.defs[d as usize].code.clone() else {
            let d = &self.defs[d as usize];
            return Err(d.error.as_ref().map_or("it can't be worked out".into(), |e| e.text.as_str().into()));
        };
        self.count += 1;
        let before = (self.reader, self.failed.take(), self.reading.len(), std::mem::replace(&mut self.acting, true));
        self.reader = self.count;
        self.drawn_slots.clear();
        let mut out = vec![];
        let from = self.slots.len();
        self.framed(&code, from, |g, c| g.act(c, c.root, false, &mut out));
        let failed = self.failed.take();
        self.reading.truncate(before.2);
        (self.reader, self.failed, self.acting) = (before.0, before.1, before.3);
        if let Some(f) = failed {
            return Err(f);
        }
        for i in 1..out.len() {
            if out[..i].iter().any(|o| o.name == out[i].name) {
                return Err(format!("An action cannot specify multiple update rules for '{}'.", self.names.list[out[i].name as usize]).into());
            }
        }
        // an undefined value, or a list with one in it, is not written
        out.retain(|o| o.value.is_defined());
        Ok(out)
    }

    /// `drawn`: whether this part is reached, or called with values, by drawing random numbers
    fn act(&mut self, c: &Code, n: Id, drawn: bool, out: &mut Vec<Write>) {
        let draws = self.draws;
        match &c.nodes[n as usize] {
            Node::Set(d, v) => {
                let value = self.val(c, *v);
                out.push(Write { name: *d, value, drawn: drawn || self.draws != draws });
            }
            Node::Do(xs) => {
                for &x in xs.iter() {
                    self.act(c, x, drawn, out);
                }
            }
            Node::If(q, a, b) => {
                let x = if self.cond(c, *q) { *a } else { *b };
                self.act(c, x, drawn || self.draws != draws, out);
            }
            Node::Call(code, args) => self.call(c, *code, args, (), |g, c| g.act(c, c.root, drawn || g.draws != draws, out)),
            Node::Global(d) => {
                self.ready(*d);
                let Some(code) = self.defs[*d as usize].code.clone() else { return };
                let from = self.slots.len();
                self.framed(&code, from, |g, c| g.act(c, c.root, drawn, out));
            }
            _ => {}
        }
    }

    /// Does a click do anything now? That decides whether an item can be clicked at all; what hangs on `index` counts as yes.
    pub fn can_act(&mut self, d: u32) -> bool {
        self.ready(d);
        let Some(code) = self.defs[d as usize].code.clone() else { return false };
        if !(0..code.nodes.len() as Id).any(|n| matches!(code.nodes[n as usize], Node::Global(d) if d == self.index)) {
            return self.act_of(d).is_ok_and(|w| !w.is_empty());
        }
        self.count += 1;
        let before = (self.reader, self.failed.take(), self.reading.len(), self.draws);
        self.reader = self.count;
        let from = self.slots.len();
        let yes = self.framed(&code, from, |g, c| g.may_act(c, c.root, &[]));
        self.reading.truncate(before.2);
        (self.reader, self.failed, self.draws) = (before.0, before.1, before.3);
        yes
    }
    /// `asking`: the slots whose values hang on `index`
    fn may_act(&mut self, c: &Code, n: Id, asking: &[u32]) -> bool {
        match &c.nodes[n as usize] {
            Node::Set(_, v) => self.asks_index(c, *v, asking) || self.val(c, *v).is_defined(),
            Node::Do(xs) => xs.iter().any(|&x| self.may_act(c, x, asking)),
            Node::If(q, a, b) => match self.may_hold(c, *q, asking) {
                None => true,
                Some(true) => self.may_act(c, *a, asking),
                Some(false) => self.may_act(c, *b, asking),
            },
            Node::Call(code, args) => {
                let inside: Vec<u32> = (0..args.len() as u32).filter(|&i| self.asks_index(c, args[i as usize], asking)).collect();
                self.call(c, *code, args, false, |g, c| g.may_act(c, c.root, &inside))
            }
            Node::Global(d) => {
                self.ready(*d);
                let Some(code) = self.defs[*d as usize].code.clone() else { return false };
                let from = self.slots.len();
                self.framed(&code, from, |g, c| g.may_act(c, c.root, &[]))
            }
            _ => false,
        }
    }
    fn may_hold(&mut self, c: &Code, q: Id, asking: &[u32]) -> Option<bool> {
        if let Node::And(a, b) = &c.nodes[q as usize] {
            return match (self.may_hold(c, *a, asking), self.may_hold(c, *b, asking)) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                _ => None,
            };
        }
        if self.asks_index(c, q, asking) { None } else { Some(self.cond(c, q)) }
    }
    fn asks_index(&self, c: &Code, n: Id, asking: &[u32]) -> bool {
        match &c.nodes[n as usize] {
            Node::Global(d) => *d == self.index,
            Node::Slot(s) | Node::Element(s) => asking.contains(s),
            node => {
                let mut found = false;
                node.parts(&mut |p| found = found || self.asks_index(c, p, asking));
                found
            }
        }
    }

    /// the value of a formula that isn't in the graph
    pub fn eval(&mut self, latex: &str) -> Result<(Val, Ty), String> {
        let code = self.compile(latex).map_err(|e| format!("{latex}: {}", e.text))?;
        self.count += 1;
        let before = (self.reader, self.failed.take(), self.reading.len());
        self.reader = self.count;
        let v = self.run(&code.0, &[]);
        self.reading.truncate(before.2);
        let failed = std::mem::replace(&mut self.failed, before.1);
        self.reader = before.0;
        match failed {
            Some(e) => Err(format!("{latex}: {e}")),
            None => Ok((v, code.1)),
        }
    }

    /// from here on it is noted what is read; to be ended with `end_reading`
    pub fn begin_reading(&mut self) -> (u64, Option<Rc<str>>, usize) {
        self.count += 1;
        let before = (self.reader, self.failed.take(), self.reading.len());
        self.reader = self.count;
        before
    }
    pub fn end_reading(&mut self, before: (u64, Option<Rc<str>>, usize), used: &mut Vec<u32>) {
        used.extend(self.reading.drain(before.2..));
        (self.reader, self.failed) = (before.0, before.1);
    }
    /// ... and only what went wrong
    pub fn mistake_with(&mut self, code: &Rc<Code>, args: &[f64]) -> Option<Rc<str>> {
        let from = self.slots.len();
        self.slots.extend(args.iter().map(|&x| Val::Num(crate::num::float(x))));
        self.framed(code, from, |g, c| g.val(c, c.root));
        self.failed.take()
    }
    /// the value of a function's code for plain numbers; undefined where it fails
    pub fn run_with(&mut self, code: &Rc<Code>, args: &[f64]) -> Val {
        let from = self.slots.len();
        self.slots.extend(args.iter().map(|&x| Val::Num(crate::num::float(x))));
        let v = self.framed(code, from, |g, c| g.val(c, c.root));
        if self.failed.take().is_some() { Val::undefined(code.tys[code.root as usize]) } else { v }
    }

    // ---------------------------------------------------------------- single values

    fn slot(&self, s: u32) -> &Val {
        &self.slots[self.base + s as usize]
    }
    pub fn lazy(&mut self, c: &Code, s: u32, n: Id) -> usize {
        let k = self.base + s as usize;
        if matches!(self.slots[k], Val::None) {
            for n in c.beneath(n, |_, s| !matches!(self.slots[self.base + s as usize], Val::None)) {
                self.val(c, n);
            }
            let draws = self.draws;
            let v = self.val(c, n);
            self.slots[k] = v;
            if self.acting {
                self.drawn_slots.retain(|&x| x != k);
                if self.draws != draws {
                    self.drawn_slots.push(k);
                }
            }
        } else if self.acting && self.drawn_slots.contains(&k) {
            self.draws += 1;
        }
        k
    }

    fn now(&self, n: Num) -> Num {
        if self.plain { n.plain() } else { n }
    }

    fn num(&mut self, c: &Code, n: Id) -> Num {
        match &c.nodes[n as usize] {
            Node::Num(k) => *k,
            Node::Bin(op, a, b) => {
                let (a, b) = (self.num(c, *a), self.num(c, *b));
                bin(*op, a, b)
            }
            Node::Un(op, a) => un(*op, self.num(c, *a)),
            Node::Slot(s) => self.slot(*s).num(),
            Node::Element(s) => { let n = self.slot(*s).nums().get(self.ix).copied().unwrap_or(NAN); self.now(n) }
            Node::Lazy(s, x) => {
                let k = self.lazy(c, *s, *x);
                self.slots[k].num()
            }
            Node::Global(d) => {
                self.touch(*d);
                self.defs[*d as usize].val.num()
            }
            Node::If(q, a, b) => {
                let x = if self.cond(c, *q) { *a } else { *b };
                let n = self.num(c, x);
                self.now(n)
            }
            Node::X(p) => self.point(c, *p)[0],
            Node::Y(p) => self.point(c, *p)[1],
            Node::Dot(a, b) => {
                let (a, b) = (self.point(c, *a), self.point(c, *b));
                a[0].mul(b[0]).add(a[1].mul(b[1]))
            }
            Node::Far(a, b) => {
                let (a, b) = (self.point(c, *a), self.point(c, *b));
                a[0].add(b[0]).gives(crate::js::hypot(a[0].v() - b[0].v(), a[1].v() - b[1].v()))
            }
            Node::Norm(a) => {
                let a = self.point(c, *a);
                a[0].add(a[1]).gives(crate::js::hypot(a[0].v(), a[1].v()))
            }
            Node::At(l, i) => {
                let i = place_in(self.num(c, *i));
                if let Node::Map(m) = &c.nodes[*l as usize] {
                    return self.one_of(c, m, i, |g, b| g.num(c, b)).unwrap_or(NAN);
                }
                let h = self.held(c, *l);
                let n = self.look(&h).nums().get(i).copied().unwrap_or(NAN);
                self.now(n)
            }
            Node::Length(l) => {
                if let Node::Map(m) = &c.nodes[*l as usize] {
                    let ix = self.ix;
                    let n = self.open(c, m);
                    self.ix = ix;
                    return num::int(n);
                }
                let h = self.held(c, *l);
                num::int(self.look(&h).len())
            }
            Node::Fold(f, l) => self.fold(c, *f, *l),
            Node::Big(b) => self.big(c, b, n).num(),
            Node::Extra(..) => self.extra(c, n).num(),
            Node::Only(m, text) => {
                let v = self.val(c, *m);
                match crate::things::only(&v, text) {
                    Ok(n) => n,
                    Err(e) => {
                        self.fail(&e);
                        NAN
                    }
                }
            }
            Node::Call(code, args) => match self.value_of(c, *code, args) {
                Some(v) => v.num(),
                None => self.call(c, *code, args, NAN, |g, c| g.num(c, c.root)),
            },
            Node::Random(d) => match self.random(c, d) {
                Val::Num(n) => n,
                _ => NAN,
            },
            Node::Val(v) => v.num(),
            Node::Fitted(d, k, name) => self.fitted_value(*d, *k, *name).num(),
            Node::Missing(name) => {
                let text = self.free_text(*name);
                self.fail(&text);
                NAN
            }
            Node::Slider(p) => {
                let [Some(v), least, most, step] = p.map(|x| x.map(|x| self.num(c, x))) else { return NAN };
                if [least, most, step].iter().flatten().any(|x| x.v().is_nan()) {
                    return v;
                }
                let [least, most, step] = [least, most, step].map(|x| x.filter(|x| x.v().is_finite()));
                Self::slide(v, least, most, step)
            }
            _ => NAN,
        }
    }

    /// what a slider makes of a number: on its steps, between its hard ends
    fn slide(v: Num, least: Option<Num>, most: Option<Num>, step: Option<Num>) -> Num {
        let mut v = v;
        // at an end or past it: the end, though it may be no step
        if least.is_some_and(|a| v.v() < a.v()) || most.is_some_and(|b| v.v() > b.v()) {
        } else if let Some(s) = step.map(|s| if s.v() < 0.0 { s.neg() } else { s }).filter(|s| s.v() > 0.0) {
            let from = least.unwrap_or(ZERO);
            v = v.sub(from).div(s).round().mul(s).add(from);
        }
        match (least, most) {
            // (the wrong way round: the least counts; the list says what is wrong)
            (Some(a), Some(b)) if a.v() > b.v() => a,
            (Some(a), _) if v.v() < a.v() => a,
            (_, Some(b)) if v.v() > b.v() => b,
            _ => v,
        }
    }

    fn point(&mut self, c: &Code, n: Id) -> Point {
        match &c.nodes[n as usize] {
            Node::MakePoint(a, b) => [self.num(c, *a), self.num(c, *b)],
            Node::PointAdd(a, b) => {
                let (a, b) = (self.point(c, *a), self.point(c, *b));
                [a[0].add(b[0]), a[1].add(b[1])]
            }
            Node::PointSub(a, b) => {
                let (a, b) = (self.point(c, *a), self.point(c, *b));
                [a[0].sub(b[0]), a[1].sub(b[1])]
            }
            Node::PointMul(a, k) => {
                let (a, k) = (self.point(c, *a), self.num(c, *k));
                [a[0].mul(k), a[1].mul(k)]
            }
            Node::PointDiv(a, k) => {
                let (a, k) = (self.point(c, *a), self.num(c, *k));
                [a[0].div(k), a[1].div(k)]
            }
            Node::Slot(s) => self.slot(*s).point(),
            Node::Element(s) => match self.slot(*s) {
                Val::Points(l) => l.get(self.ix).copied().unwrap_or(NO_POINT),
                _ => NO_POINT,
            },
            Node::Lazy(s, x) => {
                let k = self.lazy(c, *s, *x);
                self.slots[k].point()
            }
            Node::Global(d) => {
                self.touch(*d);
                self.defs[*d as usize].val.point()
            }
            Node::If(q, a, b) => {
                let x = if self.cond(c, *q) { *a } else { *b };
                let p = self.point(c, x);
                if self.plain { p.map(Num::plain) } else { p }
            }
            Node::At(l, i) => {
                let i = place_in(self.num(c, *i));
                if let Node::Map(m) = &c.nodes[*l as usize] {
                    return self.one_of(c, m, i, |g, b| g.point(c, b)).unwrap_or(NO_POINT);
                }
                let h = self.held(c, *l);
                match self.look(&h) {
                    Val::Points(l) => l.get(i).copied().unwrap_or(NO_POINT),
                    _ => NO_POINT,
                }
            }
            Node::Fold(f, l) => {
                let l = self.val(c, *l);
                let Val::Points(l) = l else { return NO_POINT };
                let mut s = [ZERO, ZERO];
                for p in l.iter() {
                    s = [s[0].add(p[0]), s[1].add(p[1])];
                }
                if *f == Fold::Mean {
                    let n = num::int(l.len());
                    s = [s[0].div(n), s[1].div(n)];
                }
                s
            }
            Node::Call(code, args) => match self.value_of(c, *code, args) {
                Some(v) => v.point(),
                None => self.call(c, *code, args, NO_POINT, |g, c| g.point(c, c.root)),
            },
            Node::Big(b) => self.big(c, b, n).point(),
            Node::Extra(..) => self.extra(c, n).point(),
            Node::Random(d) => self.random(c, d).point(),
            Node::Val(v) => v.point(),
            _ => NO_POINT,
        }
    }

    fn cond(&mut self, c: &Code, n: Id) -> bool {
        match &c.nodes[n as usize] {
            Node::Compare(op, a, b) => {
                let (a, b) = (self.num(c, *a).v(), self.num(c, *b).v());
                match op {
                    Cmp::Eq => a == b,
                    Cmp::Lt => a < b,
                    Cmp::Gt => a > b,
                    Cmp::Le => a <= b,
                    Cmp::Ge => a >= b,
                }
            }
            Node::And(a, b) => self.cond(c, *a) && self.cond(c, *b),
            Node::Or(a, b) => self.cond(c, *a) || self.cond(c, *b),
            Node::Extra(..) => self.val(c, n).num().v() == 1.0, // contains
            _ => false,
        }
    }

    // ---------------------------------------------------------------- lists

    fn held(&mut self, c: &Code, l: Id) -> Held {
        match &c.nodes[l as usize] {
            Node::Global(d) => {
                self.touch(*d);
                Held::Global(*d)
            }
            Node::Slot(s) => Held::Slot(self.base + *s as usize),
            Node::Lazy(s, x) => Held::Slot(self.lazy(c, *s, *x)),
            _ => Held::Own(self.val(c, l)),
        }
    }
    fn look<'a>(&'a self, h: &'a Held) -> &'a Val {
        match h {
            Held::Slot(k) => &self.slots[*k],
            Held::Global(d) => &self.defs[*d as usize].val,
            Held::Own(v) => v,
        }
    }

    /// lay out the lists of a loop; how many rounds it has
    fn open(&mut self, c: &Code, m: &Map) -> usize {
        let mut n = usize::MAX;
        for &(s, l) in &m.sources {
            let v = self.val(c, l);
            n = n.min(v.len());
            let k = self.base + s as usize;
            self.slots[k] = v;
        }
        n
    }
    fn one_of<T>(&mut self, c: &Code, m: &Map, i: usize, f: impl FnOnce(&mut Self, Id) -> T) -> Option<T> {
        let ix = self.ix;
        let n = self.open(c, m);
        let y = if i < n {
            self.ix = i;
            Some(f(self, m.body))
        } else {
            None
        };
        self.ix = ix;
        y
    }

    fn fold(&mut self, c: &Code, f: Fold, l: Id) -> Num {
        if f != Fold::Median {
            if let Node::Map(m) = &c.nodes[l as usize] {
                let ix = self.ix;
                let n = self.open(c, m);
                let mut s = Folding::new(f);
                let all = self.map_abreast(c, m, n).and_then(|a| self.numbers_abreast(c, &a, n, m.body));
                if let Some(all) = all {
                    all.into_iter().for_each(|x| s.take(x));
                    return s.done(n);
                }
                for i in 0..n {
                    self.ix = i;
                    let x = self.num(c, m.body);
                    s.take(x);
                }
                self.ix = ix;
                return s.done(n);
            }
        }
        let h = self.held(c, l);
        let l = self.look(&h).nums();
        if f == Fold::Median {
            let mut v: Vec<f64> = l.iter().map(|x| x.v()).collect();
            if v.is_empty() || v.iter().any(|x| x.is_nan()) {
                return NAN;
            }
            v.sort_by(f64::total_cmp);
            let k = v.len() / 2;
            return float(if v.len() % 2 == 1 { v[k] } else { (v[k - 1] + v[k]) / 2.0 });
        }
        let mut s = Folding::new(f);
        for &x in l {
            s.take(x);
        }
        s.done(l.len())
    }

    fn fail(&mut self, text: &str) -> Val {
        self.failed = Some(text.into());
        Val::Nums(Row::default())
    }

    /// what a regression has found, read by a definition
    fn found(&mut self, d: u32) -> Option<Rc<crate::value::Data>> {
        self.touch(d);
        match &self.defs[d as usize].val {
            Val::Thing(t) if matches!(**t, crate::value::Data::Fitted(_)) => Some(t.clone()),
            _ => None,
        }
    }
    fn fitted_value(&mut self, d: u32, k: usize, name: u32) -> Val {
        let found = self.found(d);
        let Some(crate::value::Data::Fitted(f)) = found.as_deref() else {
            let text = self.free_text(name);
            self.fail(&text);
            return if k == usize::MAX { Val::Nums(Row::default()) } else { Val::Num(NAN) };
        };
        if k == usize::MAX { Val::Nums(Row::new(f.residuals.iter().map(|&r| float(r)).collect())) } else { Val::Num(float(f.params[k])) }
    }

    pub(crate) fn val(&mut self, c: &Code, n: Id) -> Val {
        let ty = c.tys[n as usize];
        match ty {
            Ty::Num => return Val::Num(self.num(c, n)),
            Ty::Point => return Val::Point(self.point(c, n)),
            _ => {}
        }
        match &c.nodes[n as usize] {
            Node::Fit(f) => self.fit(f),
            Node::Fitted(d, k, name) => self.fitted_value(*d, *k, *name),
            Node::Inferred(d, k) => {
                let y = match self.found(*d).as_deref() { Some(crate::value::Data::Fitted(f)) => f.inference(*k), _ => None };
                y.unwrap_or_else(|| {
                    self.fail("Regression parameter inference is only supported for linear regressions.");
                    Val::undefined(ty)
                })
            }
            Node::Val(v) => v.clone(),
            Node::Undefined => Val::undefined(ty),
            Node::Slot(s) => self.slot(*s).clone(),
            Node::Lazy(s, x) => {
                let k = self.lazy(c, *s, *x);
                self.slots[k].clone()
            }
            Node::Global(d) => {
                self.touch(*d);
                self.defs[*d as usize].val.clone()
            }
            Node::Element(s) => self.slot(*s).at(self.ix),
            Node::If(q, a, b) => {
                let x = if self.cond(c, *q) { *a } else { *b };
                self.val(c, x)
            }
            Node::Call(code, args) => match self.value_of(c, *code, args) {
                Some(v) => v,
                None if matches!(ty, Ty::Nums | Ty::Points) && self.depth == 0 && !self.acting && self.lists_go_in(c, *code, args) => self.shared_list(c, *code, args),
                None => self.call(c, *code, args, Val::undefined(c.tys[n as usize]), |g, c| g.val(c, c.root)),
            },
            Node::At(l, i) => {
                let i = place_in(self.num(c, *i));
                if let Node::Map(m) = &c.nodes[*l as usize] {
                    return self.one_of(c, m, i, |g, b| g.val(c, b)).unwrap_or(Val::undefined(ty));
                }
                let h = self.held(c, *l);
                match self.look(&h).at(i) {
                    Val::Polygon(p) if p.is_empty() && ty == Ty::Segment => Val::undefined(ty),
                    v => v,
                }
            }
            Node::MakePolygon(ps) => {
                let mut v = Vec::with_capacity(ps.len());
                for &p in ps.iter() {
                    v.push(self.point(c, p));
                }
                Val::Polygon(Rc::new(v))
            }
            Node::PolygonOf(l) => match self.val(c, *l) {
                Val::Points(p) => Val::Polygon(Rc::new(p.to_vec())),
                _ => Val::undefined(ty),
            },
            Node::PolygonMove(q, p) => {
                let (q, p) = (self.val(c, *q), self.point(c, *p));
                let Val::Polygon(q) = q else { return Val::undefined(ty) };
                Val::Polygon(Rc::new(q.iter().map(|a| [a[0].add(p[0]), a[1].add(p[1])]).collect()))
            }
            Node::PolygonScale(q, k) => {
                let (q, k) = (self.val(c, *q), self.num(c, *k));
                let Val::Polygon(q) = q else { return Val::undefined(ty) };
                Val::Polygon(Rc::new(q.iter().map(|a| [a[0].mul(k), a[1].mul(k)]).collect()))
            }
            Node::Rgb(p) => {
                let p = [self.num(c, p[0]), self.num(c, p[1]), self.num(c, p[2])];
                Val::Color(Rc::new(p.map(|x| if x.v() > 255.0 { num::int(255) } else if x.v() < 0.0 { ZERO } else { x })))
            }
            Node::Hsv(p) => {
                let p = [self.num(c, p[0]), self.num(c, p[1]), self.num(c, p[2])];
                Val::Color(Rc::new(num::hsv(p[0].v(), p[1].v(), p[2].v()).map(float)))
            }
            Node::MakeList(xs) => match ty {
                Ty::Nums => {
                    let mut v = Vec::with_capacity(xs.len());
                    for &x in xs.iter() {
                        v.push(self.num(c, x));
                    }
                    Val::Nums(Row::new(v))
                }
                _ => {
                    let v: Vec<Val> = xs.iter().map(|&x| self.val(c, x)).collect();
                    Val::collect(ty.element(), v.into_iter())
                }
            },
            Node::MakeMatrix(wide, xs) => {
                let cells = xs.iter().map(|&x| self.num(c, x)).collect();
                crate::things::Rows { wide: *wide as usize, cells }.val()
            }
            Node::Blocks(rows) => {
                let rows: Vec<Vec<Val>> = rows.iter().map(|r| r.iter().map(|&x| self.val(c, x)).collect()).collect();
                match crate::things::assembled(&rows) {
                    Ok(v) => v,
                    Err(e) => {
                        self.fail(&e);
                        Val::undefined(ty)
                    }
                }
            }
            Node::Range(a, second, b) => {
                let (a, b) = (self.num(c, *a), self.num(c, *b));
                let step = match second {
                    Some(s) => self.num(c, *s).sub(a),
                    None => if b.v() < a.v() { ONE.neg() } else { ONE },
                };
                if self.failed.is_some() && (a.v().is_nan() || b.v().is_nan()) {
                    return Val::undefined(ty);
                }
                let count = b.sub(a).div(step).round().v() + 1.0;
                if !count.is_finite() || count < 1.0 || second.is_some() && b.sub(a).div(step).v() <= 0.0 {
                    return self.fail("Ranges must be arithmetic sequences.");
                }
                if count > LONGEST as f64 {
                    return self.fail("Lists may not have more than 10,000 elements.");
                }
                Val::Nums(Row::new((0..count as usize).map(|i| a.add(step.mul(num::int(i)))).collect()))
            }
            Node::Map(m) => {
                let ix = self.ix;
                let n = self.open(c, m);
                if matches!(ty, Ty::Nums | Ty::Points | Ty::Things(crate::value::Thing::Space)) {
                    if let Some(v) = self.map_abreast(c, m, n).and_then(|a| self.gather_abreast(c, &a, ty, n, m.body)) {
                        return v;
                    }
                }
                let v = self.gather(c, ty.element(), n, m.body, |g, i| g.ix = i);
                self.ix = ix;
                v
            }
            Node::For(f) => {
                let lists: Vec<Val> = f.vars.iter().map(|v| self.val(c, v.1)).collect();
                let n: usize = lists.iter().map(|l| l.len()).product();
                if n > LONGEST {
                    return self.fail("Lists may not have more than 10,000 elements.");
                }
                if matches!(ty, Ty::Nums | Ty::Points | Ty::Things(crate::value::Thing::Space)) {
                    if let Some(v) = self.for_abreast(c, f, &lists, n).and_then(|a| self.gather_abreast(c, &a, ty, n, f.body)) {
                        return v;
                    }
                }
                let round = self.trail.len();
                self.trail.push((true, 0.0));
                let v = self.gather(c, ty.element(), n, f.body, |g, i| {
                    let mut rest = i;
                    for (k, l) in lists.iter().enumerate() {
                        if k == 0 || rest > 0 || i % lists[..k].iter().map(|l| l.len()).product::<usize>() == 0 {
                            let s = g.base + f.vars[k].0 as usize;
                            g.slots[s] = l.at(rest % l.len());
                        }
                        rest /= l.len();
                    }
                    for &s in &f.lazy {
                        let s = g.base + s as usize;
                        g.slots[s] = Val::None;
                    }
                    g.trail[round].1 = (i + 1) as f64;
                });
                self.trail.truncate(round);
                v
            }
            Node::Filter(m, slot) => {
                let ix = self.ix;
                let n = self.open(c, m);
                let mut keep = vec![];
                let all = self.map_abreast(c, m, n).and_then(|a| self.conds_abreast(c, &a, n, m.body));
                if let Some(all) = all {
                    keep.extend((0..n).filter(|&i| all[i]));
                } else {
                    for i in 0..n {
                        self.ix = i;
                        if self.cond(c, m.body) {
                            keep.push(i);
                        }
                    }
                }
                self.ix = ix;
                let l = self.slot(*slot);
                if keep.len() == l.len() { l.clone() } else { choose(l, &keep) }
            }
            Node::Slice(l, from, to) => {
                let l = self.val(c, *l);
                let from = self.num(c, *from);
                let to = to.map(|t| self.num(c, t));
                self.slice(l, from, to)
            }
            Node::Fill(v, l) => {
                let v = self.val(c, *v);
                let h = self.held(c, *l);
                let n = self.look(&h).len();
                Val::collect(ty.element(), std::iter::repeat_n(v, n))
            }
            Node::Join(parts) => {
                if ty == Ty::Points {
                    let mut all = Vec::with_capacity(parts.len());
                    for &p in parts.iter() {
                        all.push(match self.val(c, p) { Val::Point(p) => Part::One(p), Val::Points(l) => Part::Many(l), _ => continue });
                    }
                    return self.short_enough(Val::Points(Row::joined(&all)));
                }
                if ty == Ty::Nums {
                    let mut all = Vec::with_capacity(parts.len());
                    for &p in parts.iter() {
                        all.push(if c.tys[p as usize] == Ty::Num { Part::One(self.num(c, p)) } else {
                            let h = self.held(c, p);
                            match self.look(&h) { Val::Nums(l) => Part::Many(l.clone()), _ => continue }
                        });
                    }
                    return self.short_enough(Val::Nums(Row::joined(&all)));
                }
                let mut other = vec![];
                for &p in parts.iter() {
                    let v = self.val(c, p);
                    if !c.tys[p as usize].is_list() && c.tys[p as usize] != Ty::Empty {
                        other.push(v);
                    } else {
                        other.extend((0..v.len()).map(|i| v.at(i)));
                    }
                }
                self.short_enough(Val::collect(ty.element(), other.into_iter()))
            }
            Node::Sort(l) => {
                let h = self.held(c, *l);
                let mut v = self.look(&h).nums().to_vec();
                v.sort_by(|a, b| order(a.v(), b.v()));
                Val::Nums(Row::new(v))
            }
            Node::SortBy(l, k) => {
                let l = self.val(c, *l);
                let h = self.held(c, *k);
                let k: Vec<f64> = self.look(&h).nums().iter().map(|x| x.v()).collect();
                let mut by: Vec<usize> = (0..l.len().min(k.len())).collect();
                by.sort_by(|&a, &b| order(k[a], k[b]));
                choose(&l, &by)
            }
            Node::Unique(l) => {
                let l = self.val(c, *l);
                let mut keep: Vec<usize> = vec![];
                for i in 0..l.len() {
                    let x = l.at(i);
                    if !keep.iter().any(|&j| l.at(j) == x) {
                        keep.push(i);
                    }
                }
                choose(&l, &keep)
            }
            Node::Repeat(v, n) if c.tys[*v as usize].is_list() || c.tys[*n as usize] == Ty::Nums => {
                let (lv, ln) = (c.tys[*v as usize].is_list(), c.tys[*n as usize] == Ty::Nums);
                let (v, n) = (self.val(c, *v), self.val(c, *n));
                if lv && ln && v.len() != n.len() {
                    return self.fail("When the arguments of 'repeat' are lists, they must have the same length.");
                }
                let mut out = vec![];
                for i in 0..if lv { v.len() } else { n.len() } {
                    let times = n.at(i).num().v();
                    if !(times >= 0.0 && times.fract() == 0.0) {
                        return self.fail("'repeat' count must be a finite, non-negative integer.");
                    }
                    if out.len() + times as usize > LONGEST {
                        return self.fail("Lists may not have more than 10,000 elements.");
                    }
                    let one = if lv { v.at(i) } else { v.clone() };
                    out.extend(std::iter::repeat_n(one, times as usize));
                }
                Val::collect(ty.element(), out.into_iter())
            }
            Node::Repeat(v, n) => {
                let v = self.val(c, *v);
                let n = self.num(c, *n).v();
                if !(n >= 0.0 && n.fract() == 0.0) {
                    return self.fail("'repeat' count must be a finite, non-negative integer.");
                }
                if !(0.0..=LONGEST as f64).contains(&n) {
                    return self.fail("Lists may not have more than 10,000 elements.");
                }
                Val::collect(ty.element(), std::iter::repeat_n(v, n as usize))
            }
            Node::Random(d) => self.random(c, d),
            Node::Shuffle(d) => {
                let l = self.val(c, d.from.unwrap());
                let mut dice = self.dice(c, d);
                choose(&l, &dice.order(l.len()))
            }
            Node::Big(b) => self.big(c, b, n),
            Node::Extra(..) => self.extra(c, n),
            _ => Val::undefined(ty),
        }
    }

    /// \sum, \prod, \int
    fn big(&mut self, c: &Code, b: &Run, n: Id) -> Val {
        let ty = c.tys[n as usize];
        let (from, to) = (self.num(c, b.from).v(), self.num(c, b.to).v());
        let round = self.trail.len();
        // (an integral is no loop: one number for all of it)
        self.trail.push((false, f64::NAN));
        let set = |g: &mut Self, x: Num, _: u64| {
            let k = g.base + b.slot as usize;
            g.slots[k] = Val::Num(if b.kind == Big::Integral { x } else { x.plain() });
            for &s in &b.lazy {
                let k = g.base + s as usize;
                g.slots[k] = Val::None;
            }
            if b.kind != Big::Integral {
                g.trail[round].1 = x.v();
            }
        };
        let y = if b.kind == Big::Integral {
            // every coordinate, every element on its own
            let one = |g: &mut Self, pick: &dyn Fn(&Val) -> f64| {
                float(crate::extra::integral_in_rows(from, to, &mut |xs, out| {
                    // (all places at once where that can be)
                    let all = if ty == Ty::Num && xs.len() > 8 { g.run_abreast(c, b, xs.iter().map(|&x| float(x)).collect()) } else { None };
                    match all {
                        Some(all) => out.extend(all.iter().map(|y| y.v())),
                        None => out.extend(xs.iter().map(|&x| {
                            set(g, float(x), 0);
                            pick(&g.val(c, b.body))
                        })),
                    }
                }))
            };
            match ty {
                Ty::Num => Val::Num(match self.quick_integral(c, b, from, to) { Some(y) => float(y), None => one(self, &|v| v.num().v()) }),
                Ty::Point => Val::Point([0, 1].map(|k| one(self, &|v| v.point()[k].v()))),
                Ty::Thing(crate::value::Thing::Complex) => {
                    let (a, b) = (one(self, &|v| crate::complex::of(v).0), one(self, &|v| crate::complex::of(v).1));
                    crate::complex::val((a.v(), b.v()))
                }
                Ty::Thing(crate::value::Thing::Space) => Val::of_space([0, 1, 2].map(|k| one(self, &|v| v.space()[k].v()))),
                Ty::Thing(_) => {
                    set(self, float((from + to) / 2.0), 0);
                    let like = Rows::of(&self.val(c, b.body));
                    let cells = (0..like.cells.len()).map(|i| one(self, &|v| Rows::of(v).cells.get(i).map_or(f64::NAN, |n| n.v()))).collect();
                    Rows { wide: like.wide, cells }.val()
                }
                _ => {
                    set(self, float((from + to) / 2.0), 0);
                    let n = self.val(c, b.body).len();
                    if ty == Ty::Things(crate::value::Thing::Space) {
                        Val::collect(ty.element(), (0..n).map(|i| Val::of_space([0, 1, 2].map(|k| one(self, &|v| v.at(i).space()[k].v())))).collect::<Vec<_>>().into_iter())
                    } else if ty == Ty::Nums {
                        Val::Nums(Row::new((0..n).map(|i| one(self, &|v| v.at(i).num().v())).collect()))
                    } else {
                        Val::Points(Row::new((0..n).map(|i| [0, 1].map(|k| one(self, &|v| v.at(i).point()[k].v()))).collect()))
                    }
                }
            }
        } else if (!from.is_finite() || !to.is_finite()) && self.failed.is_some() {
            Val::undefined(ty)
        } else if !from.is_finite() || !to.is_finite() {
            self.fail(if b.kind == Big::Product { "Product bounds must be finite numbers." } else { "Summation bounds must be finite numbers." })
        } else {
            let (from, to) = ((from + 0.5).floor(), (to + 0.5).floor());
            let count = if to < from { 0 } else { (to - from) as u64 + 1 };
            let product = b.kind == Big::Product;
            let join = |a: Num, b: Num| if product { a.mul(b) } else { a.add(b) };
            let plain = self.plain;
            self.plain = plain || !b.still;
            let y = if b.still && ty == Ty::Num && count > 0 {
                // the same number each time
                set(self, float(from), 0);
                let x = self.num(c, b.body);
                let count = float(count as f64);
                Val::Num(if product { x.pow(count) } else { x.mul(count) })
            } else if ty == Ty::Num {
                let mut y = if product { ONE } else { ZERO };
                let all = if (crate::abreast::LEAST as u64..100_000).contains(&count) { self.run_abreast(c, b, (0..count).map(|i| float(from + i as f64).plain()).collect()) } else { None };
                if let Some(all) = all {
                    y = all.into_iter().fold(y, join);
                } else {
                    for i in 0..count {
                        set(self, float(from + i as f64), i);
                        let x = self.num(c, b.body);
                        y = join(y, x);
                    }
                }
                Val::Num(y)
            } else {
                let mut y: Option<Val> = None;
                if count == 0 {
                    // nothing to add, but as many of it as the body has
                    set(self, float(from), 0);
                    let like = self.val(c, b.body);
                    let n = like.len();
                    let one = if product { ONE } else { ZERO };
                    y = Some(match ty {
                        Ty::Nums => Val::Nums(Row::new(vec![one; n])),
                        Ty::Points => Val::Points(Row::new(vec![[ZERO, ZERO]; n])),
                        Ty::Point => Val::Point([ZERO, ZERO]),
                        Ty::Thing(crate::value::Thing::Space) => Val::of_space([ZERO; 3]),
                        Ty::Things(crate::value::Thing::Space) => Val::collect(ty.element(), (0..n).map(|_| Val::of_space([ZERO; 3]))),
                        Ty::Thing(crate::value::Thing::Complex) => crate::complex::val((one.v(), 0.0)),
                        Ty::Thing(crate::value::Thing::Matrix) => {
                            let m = Rows::of(&like);
                            let wide = m.wide.max(1);
                            Rows { wide, cells: (0..m.cells.len()).map(|i| if product && i / wide == i % wide { ONE } else { ZERO }).collect() }.val()
                        }
                        _ => Val::undefined(ty),
                    });
                }
                for i in 0..count {
                    set(self, float(from + i as f64), i);
                    let x = self.val(c, b.body);
                    if y.as_ref().is_some_and(|y| y.len() != x.len()) {
                        self.trail.truncate(round);
                        self.plain = plain;
                        return self.fail(&format!("Can't sum a list whose length depends on summation index '{}'.", b.name));
                    }
                    y = Some(match (y, x) {
                        (None, x) => x,
                        (Some(Val::Point(a)), Val::Point(b)) => Val::Point([a[0].add(b[0]), a[1].add(b[1])]),
                        (Some(Val::Nums(a)), Val::Nums(b)) => Val::Nums(Row::new(a.iter().zip(b.iter()).map(|(&a, &b)| join(a, b)).collect())),
                        (Some(Val::Points(a)), Val::Points(b)) => Val::Points(Row::new(a.iter().zip(b.iter()).map(|(a, b)| [a[0].add(b[0]), a[1].add(b[1])]).collect())),
                        (Some(a @ Val::Thing(_)), x) => match crate::things::joined(&a, &x, product) {
                            Ok(v) => v,
                            Err(e) => {
                                self.trail.truncate(round);
                                self.plain = plain;
                                return self.fail(&e);
                            }
                        },
                        (Some(Val::Things(a)), Val::Things(b)) if ty == Ty::Things(crate::value::Thing::Space) => Val::collect(ty.element(), a.iter().zip(b.iter()).map(|(a, b)| {
                            crate::things::joined(&Val::Thing(a.clone()), &Val::Thing(b.clone()), false).unwrap_or(Val::None)
                        })),
                        (_, x) => x,
                    });
                }
                y.unwrap_or(Val::undefined(ty))
            };
            self.plain = plain;
            if plain { counted(y, |n| !n.is_plain(), Num::plain) } else { y.settled() }
        };
        self.trail.truncate(round);
        y
    }

    fn short_enough(&mut self, l: Val) -> Val {
        if l.len() > LONGEST { self.fail("Lists may not have more than 10,000 elements.") } else { l }
    }

    /// a function of extra.rs
    fn extra(&mut self, c: &Code, n: Id) -> Val {
        let Node::Extra(k, args) = &c.nodes[n as usize] else { return Val::None };
        let values: Vec<Val> = args.iter().map(|&a| self.val(c, a)).collect();
        match (crate::extra::ALL[*k].work)(&values) {
            Ok(v) => v,
            Err(text) => {
                self.fail(&text);
                Val::undefined(c.tys[n as usize])
            }
        }
    }

    fn gather_abreast(&mut self, c: &Code, a: &crate::abreast::Around, ty: Ty, n: usize, body: Id) -> Option<Val> {
        if ty == Ty::Points {
            return Some(Val::Points(Row::new(self.points_abreast(c, a, n, body)?)));
        }
        if matches!(ty, Ty::Things(_)) {
            return Some(Val::collect(ty.element(), self.spaces_abreast(c, a, n, body)?.into_iter().map(Val::of_space)));
        }
        Some(Val::Nums(Row::new(self.numbers_abreast(c, a, n, body)?)))
    }
    /// the body n times as a list
    fn gather(&mut self, c: &Code, ty: Ty, n: usize, body: Id, mut step: impl FnMut(&mut Self, usize)) -> Val {
        match ty {
            Ty::Num => {
                let mut v = Vec::with_capacity(n);
                for i in 0..n {
                    step(self, i);
                    v.push(self.num(c, body));
                }
                Val::Nums(Row::new(v))
            }
            Ty::Point => {
                let mut v = Vec::with_capacity(n);
                for i in 0..n {
                    step(self, i);
                    v.push(self.point(c, body));
                }
                Val::Points(Row::new(v))
            }
            _ => {
                let mut v = Vec::with_capacity(n);
                for i in 0..n {
                    step(self, i);
                    v.push(self.val(c, body));
                }
                Val::collect(ty, v.into_iter())
            }
        }
    }

    fn slice(&mut self, l: Val, from: Num, to: Option<Num>) -> Val {
        // L[a...b] is L at a, a+1 ... b: places outside the list are undefined, but L[a...] ends with the list
        let n = l.len() as f64;
        let b = to.map_or(n, |t| t.v());
        let a = from.v();
        if to.is_none() && a > n {
            return choose(&l, &[]);
        }
        let step = if b < a { -1.0 } else { 1.0 };
        let count = ((b - a) / step + 0.5).floor() + 1.0;
        if !count.is_finite() {
            return self.fail("Ranges must be arithmetic sequences.");
        }
        if count > LONGEST as f64 {
            return self.fail("Lists may not have more than 10,000 elements.");
        }
        let at: Vec<usize> = (0..count as usize).map(|i| place_in(from.add(num::int(i).mul(float(step))))).collect();
        choose(&l, &at)
    }

    // ---------------------------------------------------------------- random

    /// what is worked out from here on has its own loops
    fn go_in(&mut self) -> usize {
        std::mem::replace(&mut self.trail_from, self.trail.len())
    }
    fn go_out(&mut self, before: usize) {
        self.trail.truncate(self.trail_from);
        self.trail_from = before;
    }
    /// all that a random number hangs on, in Desmos's order: the graph, the place, the values of the function's parameters, the rounds of the loops, the click or tick, and the seed that is written there
    fn dice(&mut self, c: &Code, d: &Draw) -> Dice {
        let mut dice = Dice::new(format!("{}::{}", self.seed, self.draw_places[d.place as usize - 1]));
        for &p in &d.params {
            let v = self.val(c, p);
            dice.mix("fc", crate::chance::value(&v, c.tys[p as usize]));
        }
        for k in d.loops.0..d.loops.1 {
            let (list, round) = self.trail[self.trail_from + k as usize];
            if round.is_nan() {
                continue;
            }
            dice.mix(if list { "li" } else { "ro" }, crate::chance::written(round));
        }
        if self.acting {
            self.draws += 1;
            dice.mix("ec", self.event + 1); // (the one that is being done)
        }
        if let Some(s) = d.seed {
            let s = self.num(c, s).v();
            dice.mix("us", crate::chance::written(s));
        }
        dice
    }

    fn random(&mut self, c: &Code, d: &Draw) -> Val {
        let count = d.count.map(|n| self.num(c, n).round().v());
        if count.is_some_and(|n| !(n >= 0.0 && n.is_finite())) {
            return self.fail("Sample size must be a finite, non-negative number.");
        }
        if count.is_some_and(|n| n > LONGEST as f64) {
            return self.fail("Lists may not have more than 10,000 elements.");
        }
        let from = d.from.map(|l| self.val(c, l));
        let mut dice = self.dice(c, d);
        let numbers = |dice: &mut Dice, one: &dyn Fn(&mut Dice) -> f64| match count {
            None => Val::Num(float(one(dice))),
            Some(n) => Val::Nums(Row::new((0..n as usize).map(|k| float(one(&mut dice.of(k)))).collect())),
        };
        let Some(l) = from else { return numbers(&mut dice, &|d| d.number()) };
        if let Some(s) = crate::things::spread_in(&l) {
            return numbers(&mut dice, &|d| s.drawn(d));
        }
        let n = l.len();
        let place = |d: &Dice| if n == 0 { usize::MAX } else { (d.number() * n as f64) as usize };
        match count {
            None => l.at(place(&dice)),
            Some(k) if matches!(l, Val::Nums(_)) && n == 0 => Val::Nums(Row::new(vec![NAN; k as usize])),
            Some(k) => choose(&l, &(0..k as usize).map(|k| place(&dice.of(k))).collect::<Vec<_>>()),
        }
    }
}

#[derive(Clone)]
pub struct Folding(Fold, Num, f64);
impl Folding {
    pub fn new(f: Fold) -> Folding {
        Folding(f, ZERO, if f == Fold::Min { f64::INFINITY } else { f64::NEG_INFINITY })
    }
    #[inline]
    pub fn take(&mut self, x: Num) {
        match self.0 {
            Fold::Min | Fold::Max => {
                let x = x.v();
                if x.is_nan() || self.2.is_nan() {
                    self.2 = f64::NAN;
                } else if (x < self.2) == (self.0 == Fold::Min) {
                    self.2 = x;
                }
            }
            _ => self.1 = self.1.add(x),
        }
    }
    pub fn done(self, n: usize) -> Num {
        match self.0 {
            Fold::Total => self.1,
            Fold::Mean => self.1.div(num::int(n)),
            _ => if n == 0 { NAN } else { float(self.2) },
        }
    }
}

/// undefined goes last
fn order(a: f64, b: f64) -> std::cmp::Ordering {
    a.partial_cmp(&b).unwrap_or_else(|| a.is_nan().cmp(&b.is_nan()))
}

/// the elements at these places; undefined outside the list
pub fn choose(l: &Val, at: &[usize]) -> Val {
    match l {
        Val::Nums(l) => Val::Nums(Row::new(at.iter().map(|&i| l.get(i).copied().unwrap_or(NAN)).collect())),
        Val::Points(l) => Val::Points(Row::new(at.iter().map(|&i| l.get(i).copied().unwrap_or(NO_POINT)).collect())),
        Val::Polygons(l) => Val::Polygons(Rc::new(at.iter().map(|&i| l.get(i).cloned().unwrap_or_default()).collect())),
        Val::Colors(_) => Val::collect(Ty::Color, at.iter().map(|&i| l.at(i))),
        Val::Things(s) if s.first().is_some_and(|d| d.shape().is_some()) => Val::collect(Ty::Thing(s[0].shape().unwrap()), at.iter().map(|&i| l.at(i))),
        Val::Things(s) if s.first().is_some_and(|d| d.space().is_some()) => Val::collect(Ty::Thing(crate::value::Thing::Space), at.iter().map(|&i| l.at(i))),
        Val::Things(l) => Val::Things(Rc::new(at.iter().map(|&i| l.get(i).cloned().unwrap_or(Rc::new(crate::value::Data::None))).collect())),
        v => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use crate::graph::Graph;
    use crate::num::float;
    use crate::value::{Ty, Val};
    use serde_json::json;

    fn load(list: &[&str]) -> Graph {
        let list: Vec<_> = list.iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l, "color": "#c74440" })).collect();
        Graph::load(&json!({ "expressions": { "list": list }, "graph": { "viewport": {} } }), (600.0, 600.0)).unwrap()
    }
    fn value(g: &mut Graph, i: usize) -> Val {
        let d = g.items[i].def.unwrap();
        g.fresh(d);
        g.defs[d as usize].val.clone()
    }
    fn numbers(g: &mut Graph, i: usize) -> Vec<f64> {
        match value(g, i) {
            Val::Nums(l) => l.iter().map(|n| n.v()).collect(),
            v => vec![v.num().v()],
        }
    }
    fn set(g: &mut Graph, i: usize, x: f64) {
        let d = g.items[i].def.unwrap();
        g.now += 1;
        g.set_value(d, Val::Num(float(x)), Ty::Num);
    }

    /// what one item has worked out the next one takes over, and both follow when a name behind it changes
    #[test]
    fn what_a_function_gave_is_shared() {
        for step in [super::DEEPEST, 150] {
            let mut g = load(&["a=1", "b=1", r"f\left(n\right)=\left\{n\le1:b,f\left(n-1\right)+af\left(n-2\right)\right\}", r"P=f\left(200\right)", r"Q=f\left(200\right)+f\left(300\right)",
                r"R=f\left(\left[3,4,5\right]\right)", "S=7b"]);
            g.step = step;
            let slowly = |n: usize, a: f64, b: f64| { let (mut p, mut q) = (b, b); for _ in 1..n { (p, q) = (q, q + a * p) } q };
            for (a, b) in [(1.0, 1.0), (0.5, 1.0), (0.5, 2.0), (0.25, 2.0), (0.25, 3.0), (1.0, 3.0)] {
                set(&mut g, 0, a);
                set(&mut g, 1, b);
                // (the last is only asked for after others have worked it out)
                for i in [4, 3, 5] {
                    let want = match i { 3 => vec![slowly(200, a, b)], 4 => vec![slowly(200, a, b) + slowly(300, a, b)], _ => vec![3, 4, 5].into_iter().map(|n| slowly(n, a, b)).collect() };
                    for (x, y) in numbers(&mut g, i).iter().zip(&want) {
                        assert!((x - y).abs() <= y.abs() * 1e-12, "item {i}, a {a}, b {b}, {step} at once: {x}, not {y}");
                    }
                    let d = g.items[i].def.unwrap() as usize;
                    let (pa, pb) = (g.items[0].def.unwrap(), g.items[1].def.unwrap());
                    for p in [pa, pb] { assert_eq!(g.defs[d].reads.iter().filter(|r| **r == p).count(), 1, "item {i} reads each name once: {:?}", g.defs[d].reads); }
                }
            }
        }
    }
    /// a name that only one way through the function needs isn't read by those who go another one; mistakes are everybody's own
    #[test]
    fn what_is_shared_keeps_its_mistakes() {
        let mut g = load(&["a=1", r"f\left(n\right)=\left\{n\le1:a,f\left(n-1\right)+f\left(n-2\right)+\left[1...m\right]\left[1\right]\right\}", "m=3", r"P=f\left(5\right)", r"Q=f\left(5\right)+1", r"R=f\left(1\right)"]);
        let fine = (numbers(&mut g, 3), numbers(&mut g, 4));
        assert_eq!(fine.1[0], fine.0[0] + 1.0);
        set(&mut g, 2, f64::NAN);
        for i in [3, 4] {
            assert!(numbers(&mut g, i)[0].is_nan());
            let d = g.items[i].def.unwrap() as usize;
            assert!(g.defs[d].failed.is_some(), "item {i} says what is wrong");
        }
        assert_eq!(numbers(&mut g, 5), [1.0]);
        set(&mut g, 2, 3.0);
        assert_eq!((numbers(&mut g, 3), numbers(&mut g, 4)), fine);
    }
    /// functions of lists: once for each list, and again when the list or a name behind the function changes
    #[test]
    fn what_a_function_gave_for_a_list_is_shared() {
        let mut g = load(&["a=1", "b=2", r"f\left(l\right)=al+\operatorname{total}\left(l\right)", r"A=\left[1...40\right]", r"B=bA", r"P=f\left(A\right)+f\left(B\right)", r"Q=f\left(B\right)-f\left(A\right)", r"R=f\left(\left[1,2,b\right]\right)+f\left(\left[1,2,a\right]\right)"]);
        for (a, b) in [(1.0, 2.0), (3.0, 2.0), (3.0, 5.0), (1.0, 5.0), (1.0, 2.0)] {
            set(&mut g, 0, a);
            set(&mut g, 1, b);
            let f = |k: f64, i: usize| a * k * (i + 1) as f64 + k * 820.0;
            assert_eq!(numbers(&mut g, 6), (0..40).map(|i| f(b, i) - f(1.0, i)).collect::<Vec<_>>());
            assert_eq!(numbers(&mut g, 5), (0..40).map(|i| f(b, i) + f(1.0, i)).collect::<Vec<_>>());
            assert_eq!(numbers(&mut g, 7), [1.0, 2.0].map(|k| 2.0 * a * k + 6.0 + a + b).into_iter().chain([a * (a + b) + 6.0 + a + b]).collect::<Vec<_>>());
        }
    }
    /// chance: each place draws its own
    #[test]
    fn what_is_drawn_is_not_shared() {
        let mut g = load(&[r"f\left(n\right)=\left\{n\le1:\operatorname{random}\left(\right),f\left(n-1\right)+f\left(n-2\right)\right\}", r"P=f\left(3\right)", r"Q=f\left(3\right)"]);
        let first = (numbers(&mut g, 1), numbers(&mut g, 2));
        let mut h = load(&[r"f\left(n\right)=\left\{n\le1:\operatorname{random}\left(\right),f\left(n-1\right)+f\left(n-2\right)\right\}", r"P=f\left(3\right)", r"Q=f\left(3\right)"]);
        let second = (numbers(&mut h, 2), numbers(&mut h, 1));
        assert_eq!((first.0, first.1), (second.1, second.0));
    }
}
