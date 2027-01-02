//! A loop over a list, many rounds abreast: each step of the formula is done for some hundred elements before the next one. What a round
//! gives is the same to the last bit; going through the formula once for all of them is what saves the time. Only formulas made of plain
//! steps go this way (`goes`), all others one round after the other (run.rs).
use crate::code::{Bin, Code, Fold, For, Id, Map, Node, Run, Un};
use crate::graph::Graph;
use crate::js;
use crate::num::{self, Num, NAN};
use crate::parse::{Big, Cmp};
use crate::row::Row;
use crate::run::{bin, place_in, un, Folding};
use crate::run::{Quick, Shared, SHARED};
use crate::value::{Point, Thing, Ty, Val, NO_POINT};
use std::rc::Rc;

/// so many at once: what they need lies close to the processor
const ABREAST: usize = 256;
/// fewer aren't worth it
pub const LEAST: usize = 24;
/// functions in functions
const DEEP: usize = 12;
const SPACE: Ty = Ty::Thing(Thing::Space);

/// one number for all, or one for each; `plain`: all of them count in floats only (num.rs)
#[derive(Clone)]
enum Col {
    One(Num),
    Many(Rc<Vec<Num>>, bool),
}
impl Col {
    fn of(v: Vec<Num>) -> Col {
        let plain = v.iter().all(|n| n.is_plain());
        Col::Many(Rc::new(v), plain)
    }
    #[inline]
    fn at(&self, i: usize) -> Num {
        match self { Col::One(n) => *n, Col::Many(v, _) => v[i] }
    }
    fn is_plain(&self) -> bool {
        match self { Col::One(n) => n.is_plain(), Col::Many(_, p) => *p }
    }
    fn plain(self) -> Col {
        if self.is_plain() { self } else { self.each(Num::plain) }
    }
    fn picked(&self, at: &[usize]) -> Col {
        match self { Col::One(n) => Col::One(*n), Col::Many(v, p) => Col::Many(Rc::new(at.iter().map(|&i| v[i]).collect()), *p) }
    }
    #[inline]
    fn each(self, f: impl Fn(Num) -> Num) -> Col {
        match self {
            Col::One(n) => Col::One(f(n)),
            Col::Many(mut v, _) => {
                let mut plain = true;
                let mut f = |n: Num| { let y = f(n); plain &= y.is_plain(); y };
                if let Some(v) = Rc::get_mut(&mut v) {
                    v.iter_mut().for_each(|n| *n = f(*n));
                } else {
                    v = Rc::new(v.iter().map(|&n| f(n)).collect());
                }
                Col::Many(v, plain)
            }
        }
    }
    #[inline]
    fn with(self, b: Col, f: impl Fn(Num, Num) -> Num) -> Col {
        match (self, b) {
            (Col::One(a), b) => b.each(|b| f(a, b)),
            (a, Col::One(b)) => a.each(|a| f(a, b)),
            (Col::Many(mut a, _), Col::Many(mut b, _)) => {
                let mut plain = true;
                let mut f = |a: Num, b: Num| { let y = f(a, b); plain &= y.is_plain(); y };
                let y = if let Some(l) = Rc::get_mut(&mut a) {
                    l.iter_mut().zip(b.iter()).for_each(|(a, b)| *a = f(*a, *b));
                    a
                } else if let Some(l) = Rc::get_mut(&mut b) {
                    a.iter().zip(l).for_each(|(a, b)| *b = f(*a, *b));
                    b
                } else {
                    Rc::new(a.iter().zip(b.iter()).map(|(a, b)| f(*a, *b)).collect())
                };
                Col::Many(y, plain)
            }
        }
    }
    /// ... where one of them counts in floats only, so the result does too
    #[inline]
    fn floats(self, b: Col, f: impl Fn(f64, f64) -> f64) -> Col {
        self.plain().with(b.plain(), |a, b| Num { n: f(a.n, b.n), d: -0.0 })
    }
    fn un(self, op: Un) -> Col {
        let f = match op { Un::Sin => js::Row::Sin, Un::Cos => js::Row::Cos, Un::Exp => js::Row::Exp, Un::Ln => js::Row::Ln, _ => return self.each(|n| un(op, n)) };
        let Col::Many(v, _) = &self else { return self.each(|n| un(op, n)) };
        let mut y: Vec<f64> = v.iter().map(|n| n.v()).collect();
        num::row(f, &mut y);
        Col::of(v.iter().zip(y).map(|(n, y)| n.gives(y)).collect())
    }
    fn bin(self, op: Bin, b: Col) -> Col {
        let plain = self.is_plain() || b.is_plain();
        match op {
            Bin::Add if plain => self.floats(b, |a, b| a + b),
            Bin::Sub if plain => self.floats(b, |a, b| a - b),
            Bin::Mul if plain => self.floats(b, |a, b| a * b),
            Bin::Div if plain => self.floats(b, |a, b| a / b),
            Bin::Pow if plain && matches!(b, Col::One(n) if n.v() == 2.0) => self.floats(b, num::power),
            Bin::Add => self.with(b, Num::add),
            Bin::Sub => self.with(b, Num::sub),
            Bin::Mul => self.with(b, Num::mul),
            Bin::Div => self.with(b, Num::div),
            _ => self.with(b, |a, b| bin(op, a, b)),
        }
    }
}

enum Cond {
    One(bool),
    Many(Vec<bool>),
}
impl Cond {
    fn any(&self, x: bool) -> bool {
        match self { Cond::One(y) => *y == x, Cond::Many(v) => v.contains(&x) }
    }
}

#[derive(Clone)]
enum Cols {
    Num(Col),
    Point([Col; 2]),
    /// a point in space
    Space([Col; 3]),
    /// a list, the same for all
    Still(Val),
    /// a list for each, element by element; all are equally long
    Lists(Rc<Vec<Cols>>),
}
/// longer ones would fill the memory: then it goes round by round
const LONG: usize = 1000;
impl Cols {
    fn of(v: Val) -> Cols {
        match v { Val::Num(n) => Cols::Num(Col::One(n)), Val::Point(p) => Cols::Point(p.map(Col::One)), Val::Thing(d) if d.space().is_some() => Cols::Space(d.space().unwrap().map(Col::One)), v => Cols::Still(v) }
    }
    fn len(&self) -> usize {
        match self { Cols::Still(l) => l.len(), Cols::Lists(l) => l.len(), _ => 0 }
    }
    /// element i, as `Element` reads it
    fn element(&self, i: usize, plain: bool) -> Cols {
        match match self { Cols::Lists(l) => l[i].clone(), Cols::Still(l) => Cols::of(l.at(i)), _ => unreachable!("a list") } {
            Cols::Num(c) if plain => Cols::Num(c.plain()),
            c => c,
        }
    }
    fn picked(&self, at: &[usize]) -> Cols {
        match self {
            Cols::Num(c) => Cols::Num(c.picked(at)),
            Cols::Point(p) => Cols::Point([p[0].picked(at), p[1].picked(at)]),
            Cols::Space(p) => Cols::Space([0, 1, 2].map(|k| p[k].picked(at))),
            Cols::Still(v) => Cols::Still(v.clone()),
            Cols::Lists(l) => Cols::Lists(Rc::new(l.iter().map(|c| c.picked(at)).collect())),
        }
    }
    fn num(self) -> Col {
        if let Cols::Num(c) = self { c } else { Col::One(NAN) }
    }
    fn point(self) -> [Col; 2] {
        if let Cols::Point(p) = self { p } else { NO_POINT.map(Col::One) }
    }
    fn space(self) -> [Col; 3] {
        if let Cols::Space(p) = self { p } else { [NAN; 3].map(Col::One) }
    }
    /// each of its numbers
    fn each(self, f: impl Fn(Num) -> Num + Copy) -> Cols {
        match self { Cols::Num(c) => Cols::Num(c.each(f)), Cols::Point(p) => Cols::Point(p.map(|c| c.each(f))), Cols::Space(p) => Cols::Space(p.map(|c| c.each(f))), v => v }
    }
    fn undefined(ty: Ty) -> Cols {
        match ty { Ty::Point => Cols::Point(NO_POINT.map(Col::One)), SPACE => Cols::Space([NAN; 3].map(Col::One)), _ => Cols::Num(Col::One(NAN)) }
    }
    /// the same numbers to the last bit
    fn same(&self, o: &Cols) -> bool {
        let (a, b) = match (self, o) { (Cols::Num(_), Cols::Num(_)) | (Cols::Point(_), Cols::Point(_)) | (Cols::Space(_), Cols::Space(_)) => (self.parts(), o.parts()), _ => return false };
        let bits = |n: &Num| (n.v().to_bits(), n.is_plain());
        a.iter().zip(b).all(|x| match x { (Col::One(a), Col::One(b)) => bits(a) == bits(b), (Col::Many(a, _), Col::Many(b, _)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| bits(a) == bits(b)), _ => false })
    }
    /// its numbers, side by side
    fn parts(&self) -> &[Col] {
        match self { Cols::Num(c) => std::slice::from_ref(c), Cols::Point(p) => p, Cols::Space(p) => p, _ => &[] }
    }
    fn of_parts(ty: Ty, mut p: impl Iterator<Item = Col>) -> Cols {
        let mut next = || p.next().unwrap();
        match ty { Ty::Point => Cols::Point([next(), next()]), SPACE => Cols::Space([next(), next(), next()]), _ => Cols::Num(next()) }
    }
}

/// the loop itself: its lists with their slots, and how many rounds each element stays; what is forgotten after each round
pub struct Around<'a> {
    lists: Vec<(u32, Val, usize)>,
    fits: &'a std::cell::Cell<Option<bool>>,
    lazy: &'a [u32],
    /// over the elements of lists, which it reads as `Element`; otherwise a `for`, whose variables lie in slots
    map: bool,
}
struct Frame<'a> {
    c: &'a Code,
    around: Option<&'a Around<'a>>,
    /// which rounds
    rows: &'a [usize],
    bound: Vec<(u32, Cols)>,
    /// what the sums around forget after each step
    steps: Vec<u32>,
}
impl Frame<'_> {
    fn known(&self, s: u32) -> Option<Cols> {
        self.bound.iter().find(|b| b.0 == s).map(|b| b.1.clone())
    }
    /// the element of this loop's list for each round
    fn elements(&self, s: u32, plain: bool) -> Option<Cols> {
        let (_, l, stay) = self.around?.lists.iter().find(|l| l.0 == s)?;
        let as_is = |n: Num| if plain { n.plain() } else { n };
        Some(match l {
            Val::Nums(l) => Cols::Num(Col::of(self.rows.iter().map(|&i| as_is(l[i / stay % l.len()])).collect())),
            Val::Points(l) => Cols::Point([0, 1].map(|k| Col::of(self.rows.iter().map(|&i| l[i / stay % l.len()][k]).collect()))),
            Val::Things(l) => {
                let all: Vec<[Num; 3]> = self.rows.iter().map(|&i| l[i / stay % l.len()].space().unwrap_or([NAN; 3])).collect();
                Cols::Space([0, 1, 2].map(|k| Col::of(all.iter().map(|p| p[k]).collect())))
            }
            _ => return None,
        })
    }
}

/// a function on its way up (`rise`): it asks for what it gave one n before, and gets that
pub struct Rising {
    code: u32,
    was: Option<Cols>,
    asked: bool,
}
/// A function on its way up that was stopped because the time of a picture was over: everything that is needed to go on from there.
pub struct Halted {
    now: u64,
    code: u32,
    bound: Vec<(u32, Cols)>,
    begin: f64,
    n: f64,
    y: Cols,
    all: Vec<Vec<Num>>,
    /// the places by the n they ask for, and how many of them have it
    order: Vec<usize>,
    at: usize,
}
impl Rising {
    fn last(&mut self, rows: &[usize]) -> Cols {
        match &self.was {
            Some(y) => if y.parts().iter().all(|c| match c { Col::One(_) => true, Col::Many(v, _) => v.len() == rows.len() }) { y.clone() } else { y.picked(rows) },
            None => { self.asked = true; Cols::Num(Col::One(NAN)) }
        }
    }
}
/// Which argument of this function counts down by one each time it calls itself, all others staying as they are; None: that isn't how it goes.
pub fn rises(c: &Code, own: u32) -> Option<u32> {
    let mut place = None;
    for x in &c.nodes {
        let Node::Call(k, args) = x else { continue };
        if *k != own { continue }
        let slot = |x: Id, s: usize| matches!(c.nodes[x as usize], Node::Slot(y) if y as usize == s);
        let moves: Vec<usize> = (0..args.len()).filter(|&i| !slot(args[i], i)).collect();
        let [i] = moves[..] else { return None };
        let Node::Bin(Bin::Sub, a, b) = &c.nodes[args[i] as usize] else { return None };
        if !slot(*a, i) || !matches!(c.nodes[*b as usize], Node::Num(n) if n.v() == 1.0) || place.is_some_and(|p| p != i) { return None }
        place = Some(i);
    }
    place.map(|p| p as u32)
}

/// stands for the code the loop is written in
const ROOT: u32 = u32::MAX;
/// Is this made of plain steps only?
struct Look<'a> {
    g: &'a Graph,
    /// what the loop forgets after each round, and the sums in it after each step
    lazy: Vec<u32>,
    /// the lists whose elements may stand here, each with the code it belongs to
    elements: Vec<(u32, u32)>,
    seen: Vec<(u32, Id)>,
    /// functions that call themselves and are being looked at
    within: Vec<u32>,
}
impl Look<'_> {
    fn all(&mut self, &(c, code, deep): &(&Code, u32, usize), l: &[Id]) -> bool {
        l.iter().all(|&x| self.goes(c, code, x, deep))
    }
    /// what a round gives: that
    fn round(&mut self, c: &Code, n: Id) -> bool {
        (c.tys[n as usize] == SPACE || !matches!(c.tys[n as usize], Ty::Thing(_))) && self.goes(c, ROOT, n, 0)
    }
    fn goes(&mut self, c: &Code, code: u32, n: Id, deep: usize) -> bool {
        if c.tall {
            return false;
        }
        if self.seen.contains(&(code, n)) {
            return true;
        }
        let single = matches!(c.tys[n as usize], Ty::Num | Ty::Point | Ty::Cond | SPACE);
        let here = (c, code, deep);
        let y = match &c.nodes[n as usize] {
            Node::Num(_) | Node::Val(_) | Node::Global(_) => true,
            Node::Undefined => single,
            Node::Slot(_) => true,
            Node::Element(s) => single && self.elements.contains(&(code, *s)),
            // (in the loop's own code it is worked out as ever, unless it hangs on the round)
            Node::Lazy(s, x) => code == ROOT && !self.lazy.contains(s) || self.goes(c, code, *x, deep),
            Node::Un(_, a) | Node::X(a) | Node::Y(a) | Node::Norm(a) => self.all(&here, &[*a]),
            Node::Bin(_, a, b) | Node::Compare(_, a, b) | Node::And(a, b) | Node::Or(a, b) | Node::MakePoint(a, b) | Node::PointAdd(a, b) | Node::PointSub(a, b)
            | Node::PointMul(a, b) | Node::PointDiv(a, b) | Node::Dot(a, b) | Node::Far(a, b) => self.all(&here, &[*a, *b]),
            Node::If(a, b, d) => single && self.all(&here, &[*a, *b, *d]),
            Node::At(l, i) => single && list(c, *l) && self.all(&here, &[*l, *i]),
            Node::Length(l) => list(c, *l) && self.goes(c, code, *l, deep),
            Node::Fold(f, l) => *f != Fold::Median && c.tys[n as usize] == Ty::Num && list(c, *l) && self.goes(c, code, *l, deep),
            // a list for each round: its elements are as many in all of them, and each is worked out for all rounds at once
            Node::Map(m) => {
                let lists: Vec<Id> = m.sources.iter().map(|s| s.1).collect();
                let ok = list(c, n) && lists.iter().all(|&l| list(c, l)) && self.all(&here, &lists);
                let from = self.elements.len();
                self.elements.extend(m.sources.iter().map(|s| (code, s.0)));
                let ok = ok && self.goes(c, code, m.body, deep);
                self.elements.truncate(from);
                ok
            }
            Node::MakeList(l) => list(c, n) && self.all(&here, l),
            Node::Big(b) => c.tys[n as usize] == Ty::Num && b.kind != Big::Integral && self.all(&here, &[b.from, b.to]) && {
                let from = self.lazy.len();
                if code == ROOT { self.lazy.extend(&b.lazy) }
                let ok = self.goes(c, code, b.body, deep);
                self.lazy.truncate(from);
                ok
            },
            Node::Call(k, args) => {
                let of = self.g.codes[*k as usize].clone();
                let fine = (single || list(c, n)) && deep < DEEP && args.iter().all(|&a| matches!(c.tys[a as usize], Ty::Num | Ty::Point | SPACE) || list(c, a)) && self.all(&here, args);
                // one that calls itself: as long as some of the places need it
                if of.again && self.within.contains(k) {
                    return fine && single;
                }
                if of.again { self.within.push(*k) }
                let y = fine && (!of.again || (of.line || of.rises.is_some()) && single) && self.goes(&of, *k, of.root, deep + 1);
                if of.again { self.within.pop(); }
                y
            }
            Node::Extra(..) => in_space(c, n).is_some_and(|(_, args)| self.all(&here, args)),
            _ => false,
        };
        if y {
            self.seen.push((code, n));
        }
        y
    }
}
/// a step with points in space: which, and with what
fn in_space(c: &Code, n: Id) -> Option<(&'static str, &[Id])> {
    let Node::Extra(k, args) = &c.nodes[n as usize] else { return None };
    let name = crate::extra::ALL[*k].name;
    matches!(name, " space" | " s+s" | " s-s" | " s*n" | " s/n" | " s.s" | " sxs" | " sx" | " sy" | " sz").then_some((name, args))
}
/// So many calls of a function that calls itself may be open for many places: a browser has little room on its stack.
const INSIDE: usize = 130;
/// a list whose elements are numbers, points, or points in space
fn columns(l: &Val) -> bool {
    match l { Val::Nums(_) | Val::Points(_) => true, Val::Things(l) => l.first().is_some_and(|d| d.space().is_some()), _ => false }
}
fn list(c: &Code, l: Id) -> bool {
    matches!(c.tys[l as usize], Ty::Nums | Ty::Points)
}

impl Graph {
    /// the body of a loop over lists, if it goes many rounds abreast
    pub fn map_abreast<'a>(&mut self, c: &Code, m: &'a Map, n: usize) -> Option<Around<'a>> {
        if n < LEAST || one_by_one() {
            return None;
        }
        let fits = m.abreast.get().unwrap_or_else(|| {
            let y = Look { g: self, lazy: vec![], elements: m.sources.iter().map(|s| (ROOT, s.0)).collect(), seen: vec![], within: vec![] }.round(c, m.body);
            m.abreast.set(Some(y));
            y
        });
        if !fits {
            return None;
        }
        let lists: Vec<_> = m.sources.iter().map(|s| (s.0, self.slots[self.base + s.0 as usize].clone(), 1)).collect();
        lists.iter().all(|l| columns(&l.1)).then_some(Around { lists, fits: &m.abreast, lazy: &[], map: true })
    }
    /// ... and of a `for`
    pub fn for_abreast<'a>(&mut self, c: &Code, f: &'a For, lists: &[Val], n: usize) -> Option<Around<'a>> {
        if n < LEAST || one_by_one() || !lists.iter().all(columns) {
            return None;
        }
        let fits = f.abreast.get().unwrap_or_else(|| {
            let y = Look { g: self, lazy: f.lazy.clone(), elements: vec![], seen: vec![], within: vec![] }.round(c, f.body);
            f.abreast.set(Some(y));
            y
        });
        let mut stay = 1;
        fits.then(|| Around {
            lists: f.vars.iter().zip(lists).map(|(v, l)| { let s = stay; stay *= l.len(); (v.0, l.clone(), s) }).collect(),
            fits: &f.abreast,
            lazy: &f.lazy,
            map: false,
        })
    }
    /// The numbers of all n rounds, some hundred at a time. None: the lists in it are too long for that, and always were (it isn't tried again).
    pub fn numbers_abreast(&mut self, c: &Code, a: &Around, n: usize, body: Id) -> Option<Vec<Num>> {
        let mut all = Vec::with_capacity(n);
        self.abreast(c, a, n, |g, f| {
            let y = g.col(f, body);
            all.extend((0..f.rows.len()).map(|i| y.at(i)));
        }).then_some(all)
    }
    pub fn points_abreast(&mut self, c: &Code, a: &Around, n: usize, body: Id) -> Option<Vec<Point>> {
        let mut all = Vec::with_capacity(n);
        self.abreast(c, a, n, |g, f| {
            let [x, y] = g.pair(f, body);
            all.extend((0..f.rows.len()).map(|i| [x.at(i), y.at(i)]));
        }).then_some(all)
    }
    pub fn spaces_abreast(&mut self, c: &Code, a: &Around, n: usize, body: Id) -> Option<Vec<[Num; 3]>> {
        let mut all = Vec::with_capacity(n);
        self.abreast(c, a, n, |g, f| {
            let y = g.trio(f, body);
            all.extend((0..f.rows.len()).map(|i| [y[0].at(i), y[1].at(i), y[2].at(i)]));
        }).then_some(all)
    }
    pub fn conds_abreast(&mut self, c: &Code, a: &Around, n: usize, body: Id) -> Option<Vec<bool>> {
        let mut all = Vec::with_capacity(n);
        self.abreast(c, a, n, |g, f| match g.conds(f, body) {
            Cond::One(x) => all.resize(all.len() + f.rows.len(), x),
            Cond::Many(v) => all.extend(v),
        }).then_some(all)
    }
    fn abreast(&mut self, c: &Code, a: &Around, n: usize, mut f: impl FnMut(&mut Self, &mut Frame)) -> bool {
        #[cfg(test)]
        WENT.set(WENT.get() + 1);
        let mut rows: Vec<usize> = (0..n.min(ABREAST)).collect();
        let mut from = 0;
        let before = std::mem::take(&mut self.too_long);
        while from < n && !self.too_long {
            rows.truncate(n - from);
            f(self, &mut Frame { c, around: Some(a), rows: &rows, bound: vec![], steps: vec![] });
            from += ABREAST;
            rows.iter_mut().for_each(|r| *r += ABREAST);
        }
        if self.too_long {
            a.fits.set(Some(false));
        }
        !std::mem::replace(&mut self.too_long, before)
    }

    /// the body of a sum or an integral for these values of its variable
    pub fn run_abreast(&mut self, c: &Code, b: &Run, at: Vec<Num>) -> Option<Vec<Num>> {
        let fits = !one_by_one() && b.abreast.get().unwrap_or_else(|| {
            let y = Look { g: self, lazy: b.lazy.clone(), elements: vec![], seen: vec![], within: vec![] }.goes(c, ROOT, b.body, 0);
            b.abreast.set(Some(y));
            y
        });
        let n = at.len();
        let a = fits.then(|| Around { lists: vec![(b.slot, Val::Nums(Row::new(at)), 1)], fits: &b.abreast, lazy: &b.lazy, map: false })?;
        self.numbers_abreast(c, &a, n, b.body)
    }
    /// a sum or a product in each round: all of them have as many steps
    fn sum_abreast(&mut self, f: &mut Frame, b: &Run) -> Col {
        let (Col::One(from), Col::One(to)) = (self.col(f, b.from), self.col(f, b.to)) else {
            self.too_long = true;
            return Col::One(NAN);
        };
        let (from, to) = (from.v(), to.v());
        if !from.is_finite() || !to.is_finite() {
            // (what is wrong is said one by one)
            self.too_long = true;
            return Col::One(NAN);
        }
        let (from, to) = ((from + 0.5).floor(), (to + 0.5).floor());
        let count = if to < from { 0 } else { (to - from) as u64 + 1 };
        let op = if b.kind == Big::Product { Bin::Mul } else { Bin::Add };
        let plain = self.plain;
        self.plain = plain || !b.still;
        let (bound, steps) = (f.bound.len(), f.steps.len());
        f.bound.push((b.slot, Cols::Still(Val::None)));
        f.steps.extend(&b.lazy);
        let mut y = Col::One(if op == Bin::Mul { num::ONE } else { num::ZERO });
        for i in 0..if b.still { count.min(1) } else { count } {
            f.bound[bound].1 = Cols::Num(Col::One(num::float(from + i as f64).plain()));
            let x = self.col(f, b.body);
            y = if b.still { x.bin(if op == Bin::Mul { Bin::Pow } else { Bin::Mul }, Col::One(num::float(count as f64))) } else { y.bin(op, x) };
            f.bound.retain(|k| !b.lazy.contains(&k.0));
            if self.too_long { break }
        }
        f.bound.retain(|k| k.0 != b.slot);
        f.steps.truncate(steps);
        self.plain = plain;
        if plain { y.plain() } else { y.each(Num::settled) }
    }

    fn slot_abreast(&mut self, f: &Frame, s: u32) -> Cols {
        if let Some(v) = f.known(s) {
            return v;
        }
        match f.around {
            Some(a) if !a.map && a.lists.iter().any(|l| l.0 == s) => f.elements(s, false).unwrap(),
            _ => Cols::of(self.slots[self.base + s as usize].clone()),
        }
    }
    fn lazy_abreast(&mut self, f: &mut Frame, s: u32, x: Id) -> Cols {
        if let Some(v) = f.known(s) {
            return v;
        }
        if f.around.is_some_and(|a| !a.lazy.contains(&s)) && !f.steps.contains(&s) {
            let k = self.lazy(f.c, s, x);
            return Cols::of(self.slots[k].clone());
        }
        let v = self.cols(f, x);
        f.bound.push((s, v.clone()));
        v
    }
    fn cols(&mut self, f: &mut Frame, n: Id) -> Cols {
        match f.c.tys[n as usize] {
            Ty::Num => Cols::Num(self.col(f, n)),
            Ty::Point => Cols::Point(self.pair(f, n)),
            SPACE => Cols::Space(self.trio(f, n)),
            _ => match &f.c.nodes[n as usize] {
                Node::Slot(s) => self.slot_abreast(f, *s),
                Node::Lazy(s, x) => self.lazy_abreast(f, *s, *x),
                Node::Global(d) => {
                    self.touch(*d);
                    Cols::Still(self.defs[*d as usize].val.clone())
                }
                Node::Val(v) => Cols::Still(v.clone()),
                Node::Call(code, args) => self.call_abreast(f, *code, args),
                Node::MakeList(l) => Cols::Lists(Rc::new(l.iter().map(|&x| self.cols(f, x)).collect())),
                Node::Map(m) => {
                    let mut all = vec![];
                    self.elements_abreast(f, m, true, |g, f| { let y = g.cols(f, m.body); all.push(y) });
                    Cols::Lists(Rc::new(all))
                }
                n => unreachable!("{n:?} isn't such a list"),
            },
        }
    }
    /// the elements of a list one after the other, each for all rounds
    fn elements_abreast(&mut self, f: &mut Frame, m: &Map, kept: bool, mut each: impl FnMut(&mut Self, &mut Frame)) -> usize {
        let lists: Vec<Cols> = m.sources.iter().map(|s| self.cols(f, s.1)).collect();
        let mut n = lists.iter().map(Cols::len).min().unwrap_or(0);
        if kept && n > LONG {
            self.too_long = true;
            n = 0;
        }
        let from = f.bound.len();
        f.bound.extend(m.sources.iter().map(|s| (s.0, Cols::Still(Val::None))));
        for i in 0..n {
            for (j, l) in lists.iter().enumerate() {
                f.bound[from + j].1 = l.element(i, self.plain);
            }
            each(self, f);
        }
        // (what was remembered meanwhile hangs on the round only and may stay)
        f.bound.drain(from..from + lists.len());
        n
    }
    /// a function, for all rounds at once
    fn call_abreast(&mut self, f: &mut Frame, code: u32, args: &[Id]) -> Cols {
        if let Some(r) = self.rising.as_mut().filter(|r| r.code == code) {
            return r.last(f.rows);
        }
        let mut bound: Vec<(u32, Cols)> = args.iter().enumerate().map(|(i, &a)| (i as u32, self.cols(f, a))).collect();
        let (k, code) = (code, self.codes[code as usize].clone());
        if !code.again {
            return self.cols(&mut Frame { c: &code, around: None, rows: f.rows, bound, steps: vec![] }, code.root);
        }
        // (as `called` in run.rs: inside it counts in floats only)
        let plain = std::mem::replace(&mut self.plain, true);
        bound.iter_mut().for_each(|b| b.1 = match std::mem::replace(&mut b.1, Cols::Still(Val::None)) { Cols::Num(c) => Cols::Num(c.plain()), Cols::Point(p) => Cols::Point(p.map(Col::plain)), Cols::Space(p) if !plain => Cols::Space(p.map(Col::plain)), v => v });
        if self.side == 0 && self.depth == 0 && !self.too_long {
            if let Some(y) = self.rise(k, &code, &bound, f.rows.len()) {
                self.plain = plain;
                return if plain { y } else { y.each(Num::settled) };
            }
        }
        if self.too_long || self.side + self.depth >= INSIDE || !code.line {
            (self.too_long, self.plain) = (true, plain);
            return Cols::undefined(code.tys[code.root as usize]);
        }
        self.side += 1;
        let y = self.cols(&mut Frame { c: &code, around: None, rows: f.rows, bound, steps: vec![] }, code.root);
        self.side -= 1;
        self.plain = plain;
        if plain { return y }
        y.each(Num::settled)
    }
    /// f(n,p) made from f(n-1,p), for many n and p at once: each p goes up from where f begins, once, and n by n all of them together. Going down from each
    /// n would take all the steps below it again. What was reached last is kept, and the next list goes on from there. None: f isn't of this kind.
    fn rise(&mut self, k: u32, code: &Rc<Code>, bound: &[(u32, Cols)], many: usize) -> Option<Cols> {
        let place = code.rises? as usize;
        // (this value isn't wanted anymore: it is worked out again in the next picture)
        if self.halt {
            return Some(Cols::undefined(code.tys[code.root as usize]));
        }
        // (through another one it could ask for something else than the last n)
        if code.nodes.iter().any(|x| matches!(x, Node::Call(j, _) if *j != k && self.codes[*j as usize].again)) {
            return None;
        }
        let (Cols::Num(n), ty) = (&bound[place].1, code.tys[code.root as usize]) else { return None };
        if many == 0 || !bound.iter().all(|b| matches!(b.1, Cols::Num(_) | Cols::Point(_) | Cols::Space(_))) {
            return None;
        }
        let whole = |x: Num| x.v().fract() == 0.0 && x.v().abs() < 1e15 && (x.v() != 0.0 || x.v().is_sign_positive());
        if !(0..many).all(|i| whole(n.at(i))) {
            return None;
        }
        let ends = (0..many).fold((f64::INFINITY, f64::NEG_INFINITY), |e, i| (e.0.min(n.at(i).v()), e.1.max(n.at(i).v())));
        // where it may begin: beside the numbers that n is compared with
        let mut begins = vec![];
        for x in &code.nodes {
            let Node::Compare(_, a, b) = x else { continue };
            let own = |x: &Id| matches!(code.nodes[*x as usize], Node::Slot(s) if s as usize == place);
            let other = if own(a) { b } else if own(b) { a } else { continue };
            let v = match &code.nodes[*other as usize] { Node::Num(v) => v.v(), Node::Global(d) => self.number_of(*d)?, _ => continue };
            begins.extend([1.0, 0.0, -1.0].map(|d| v.floor() + d + 0.0));
        }
        begins.retain(|b| b.is_finite() && *b <= ends.0);
        begins.sort_by(|a, b| b.total_cmp(a));
        begins.dedup();
        // (few steps are as quick the other way, if it calls itself once)
        if code.line && ends.1 - begins.first()? < 12.0 {
            return None;
        }
        // which of the others are the same
        let parts: Vec<&Col> = bound.iter().filter(|b| b.0 as usize != place).flat_map(|b| b.1.parts()).collect();
        let (mut firsts, mut keys, mut of) = (vec![], vec![], Vec::with_capacity(many));
        let mut known: std::collections::HashMap<Vec<u64>, usize, Quick> = Default::default();
        for i in 0..many {
            let key: Vec<u64> = parts.iter().map(|c| c.at(i).v().to_bits()).collect();
            let next = firsts.len();
            of.push(*known.entry(key).or_insert_with_key(|key| { firsts.push(i); keys.push(key.clone()); next }));
        }
        let mut s = self.shares.remove(&k).unwrap_or_default();
        if s.now != self.now || s.size > SHARED {
            self.count += 1;
            *s = Shared::begun(self.now, self.count);
        }
        // does all of it stand at the same n already?
        let at: Option<Vec<&(f64, f64, Vec<Num>)>> = keys.iter().map(|key| s.stood.get(&(k, key.clone()))).collect();
        let stood = at.filter(|l| l.iter().all(|x| x.1 == l[0].1 && x.1 <= ends.0)).map(|l| {
            (l[0].0, l[0].1, Cols::of_parts(ty, (0..l[0].2.len()).map(|p| Col::of(l.iter().map(|x| x.2[p]).collect()))))
        });
        let outer = (std::mem::replace(&mut self.reader, s.reader), self.reading.len(), self.failed.take(), self.draws);
        let (rows, args): (Vec<usize>, Vec<(u32, Cols)>) = ((0..firsts.len()).collect(), bound.iter().map(|b| (b.0, b.1.picked(&firsts))).collect());
        let before = self.rising.replace(Box::new(Rising { code: k, was: None, asked: false }));
        let go = |g: &mut Graph, n: f64, was: Option<Cols>| {
            **g.rising.as_mut().unwrap() = Rising { code: k, was, asked: false };
            let mut bound = args.clone();
            bound[place].1 = Cols::Num(Col::One(num::float(n).plain()));
            let y = g.cols(&mut Frame { c: code, around: None, rows: &rows, bound, steps: vec![] }, code.root);
            (!g.too_long && !g.rising.as_ref().unwrap().asked).then_some(y)
        };
        let want = match &bound[place].1 { Cols::Num(c) => c, _ => unreachable!() };
        self.halted.retain(|h| h.now == self.now);
        let halted = self.halted.iter().position(|h| h.code == k && h.bound.len() == bound.len() && h.bound.iter().zip(bound).all(|(a, b)| a.0 == b.0 && a.1.same(&b.1))).map(|i| self.halted.swap_remove(i));
        let begun = halted.or_else(|| {
            let (begin, n, y) = stood.or_else(|| begins.iter().take(6).find_map(|&b| go(self, b, None).map(|y| (b, b, y))))?;
            let mut order: Vec<usize> = (0..many).collect();
            order.sort_by(|&a, &b| want.at(a).v().total_cmp(&want.at(b).v()));
            let all = vec![vec![NAN; many]; y.parts().len()];
            Some(Halted { now: self.now, code: k, bound: vec![], begin, n, y, all, order, at: 0 })
        });
        let done = begun.filter(|b| !self.too_long && ends.1 - b.begin < crate::run::DEEPEST as f64 - 2.0).and_then(|mut h| {
            loop {
                while let Some(&i) = h.order.get(h.at).filter(|&&i| want.at(i).v() == h.n) {
                    for (to, from) in h.all.iter_mut().zip(h.y.parts()) { to[i] = from.at(of[i]) }
                    h.at += 1;
                }
                if h.n >= ends.1 { break }
                h.n += 1.0;
                h.y = go(self, h.n, Some(h.y))?;
                if h.n < ends.1 && self.until.is_some_and(|t| web_time::Instant::now() >= t) && self.failed.is_none() && self.draws == outer.3 {
                    h.bound = bound.to_vec();
                    // (as if numbers were drawn: nobody remembers what comes of it)
                    (self.halt, self.draws) = (true, self.draws + 1);
                    self.halted.push(h);
                    return None;
                }
            }
            let y = (h.begin, h.n, h.y.clone(), Cols::of_parts(ty, h.all.iter().map(|l| Col::of(l.clone()))));
            if self.until.is_some() {
                h.bound = bound.to_vec();
                self.halted.push(h);
            }
            Some(y)
        });
        self.rising = before;
        #[cfg(test)]
        ROSE.set(ROSE.get() + done.is_some() as usize);
        let fine = self.failed.is_none() && (self.draws == outer.3 || self.halt);
        if let Some((begin, n, y, _)) = done.as_ref().filter(|_| fine) {
            for (i, key) in keys.into_iter().enumerate() {
                let size = key.len() + 5;
                if s.stood.insert((k, key), (*begin, *n, y.parts().iter().map(|c| c.at(i)).collect())).is_none() { s.size += size }
            }
        }
        self.reader = outer.0;
        self.failed = self.failed.take().or(outer.2);
        let new: Vec<u32> = self.reading.drain(outer.1..).collect();
        self.tell(&mut s, &new);
        if fine {
            self.shares.insert(k, s);
        }
        if self.halt {
            return Some(Cols::undefined(ty));
        }
        done.map(|d| d.3)
    }
    /// One of two ways for each round. Where few go a way that takes some steps, only they go it.
    fn either(&mut self, f: &mut Frame, q: Id, ways: [Id; 2]) -> (Option<Cond>, [Option<Cols>; 2]) {
        let q = self.conds(f, q);
        let Cond::Many(v) = &q else {
            let k = usize::from(!q.any(true));
            let y = self.cols(f, ways[k]);
            return (None, if k == 0 { [Some(y), None] } else { [None, Some(y)] });
        };
        let mut y = [None, None];
        for (k, way) in ways.into_iter().enumerate() {
            let many = v.iter().filter(|x| **x == (k == 0)).count();
            if many == 0 {
                continue;
            }
            y[k] = Some(if many * 4 > v.len() || matches!(f.c.nodes[way as usize], Node::Num(_) | Node::Undefined | Node::Slot(_) | Node::Global(_) | Node::Element(_)) {
                self.cols(f, way)
            } else {
                let at: Vec<usize> = (0..v.len()).filter(|&i| v[i] == (k == 0)).collect();
                let rows: Vec<usize> = at.iter().map(|&i| f.rows[i]).collect();
                let bound = f.bound.iter().map(|(s, b)| (*s, b.picked(&at))).collect();
                let few = self.cols(&mut Frame { c: f.c, around: f.around, rows: &rows, bound, steps: f.steps.clone() }, way);
                // back to their places
                let wide = |c: &Col| {
                    let mut y = vec![NAN; v.len()];
                    at.iter().enumerate().for_each(|(k, &i)| y[i] = c.at(k));
                    Col::Many(Rc::new(y), false)
                };
                match &few { Cols::Num(c) => Cols::Num(wide(c)), Cols::Point(p) => Cols::Point([wide(&p[0]), wide(&p[1])]), Cols::Space(p) => Cols::Space([0, 1, 2].map(|k| wide(&p[k]))), v => v.clone() }
            });
        }
        (Some(q), y)
    }
    fn choose(&self, q: &Option<Cond>, a: Option<Col>, b: Option<Col>) -> Col {
        let y = match (q, a, b) {
            (Some(Cond::Many(q)), Some(a), Some(b)) => Col::of(q.iter().enumerate().map(|(i, &q)| if q { a.at(i) } else { b.at(i) }).collect()),
            (_, a, b) => a.or(b).unwrap(),
        };
        if self.plain { y.plain() } else { y }
    }

    fn col(&mut self, f: &mut Frame, n: Id) -> Col {
        let c = f.c;
        match &c.nodes[n as usize] {
            Node::Num(k) => Col::One(*k),
            Node::Val(v) => Col::One(v.num()),
            Node::Bin(op, a, b) => {
                let a = self.col(f, *a);
                let b = self.col(f, *b);
                a.bin(*op, b)
            }
            Node::Un(op, a) => {
                let a = self.col(f, *a);
                match op {
                    Un::Neg => a.each(Num::neg),
                    op => a.un(*op),
                }
            }
            Node::Element(s) => f.known(*s).or_else(|| f.elements(*s, self.plain)).unwrap().num(),
            Node::Slot(s) => self.slot_abreast(f, *s).num(),
            Node::Lazy(s, x) => self.lazy_abreast(f, *s, *x).num(),
            Node::Global(d) => {
                self.touch(*d);
                Col::One(self.defs[*d as usize].val.num())
            }
            Node::If(q, a, b) => {
                let (q, [a, b]) = self.either(f, *q, [*a, *b]);
                self.choose(&q, a.map(Cols::num), b.map(Cols::num))
            }
            Node::X(p) => { let [x, _] = self.pair(f, *p); x }
            Node::Y(p) => { let [_, y] = self.pair(f, *p); y }
            Node::Dot(a, b) => {
                let ([a, c], [b, d]) = (self.pair(f, *a), self.pair(f, *b));
                a.bin(Bin::Mul, b).bin(Bin::Add, c.bin(Bin::Mul, d))
            }
            Node::Far(a, b) => {
                let ([a, c], [b, d]) = (self.pair(f, *a), self.pair(f, *b));
                // (as run.rs: the first two say how it counts)
                let long = a.clone().with(b.clone(), |a, b| num::float(a.v() - b.v())).with(c.with(d, |c, d| num::float(c.v() - d.v())), |x, y| num::float(crate::js::hypot(x.v(), y.v())));
                a.with(b, Num::add).with(long, |way, n| way.gives(n.v()))
            }
            Node::Norm(a) => {
                let [x, y] = self.pair(f, *a);
                x.with(y, |x, y| x.add(y).gives(crate::js::hypot(x.v(), y.v())))
            }
            Node::At(l, i) => {
                let i = self.col(f, *i);
                let y = match self.cols(f, *l) {
                    Cols::Lists(l) => one_of(f.rows.len(), &i, |r, i| match l.get(i) { Some(Cols::Num(c)) => c.at(r), _ => NAN }),
                    Cols::Still(l) => { let l = l.nums(); i.each(|i| l.get(place_in(i)).copied().unwrap_or(NAN)) }
                    _ => Col::One(NAN),
                };
                if self.plain { y.plain() } else { y }
            }
            Node::Length(l) => Col::One(num::int(self.cols(f, *l).len())),
            Node::Fold(k, l) => self.fold_abreast(f, *k, *l),
            Node::Big(b) => self.sum_abreast(f, b),
            Node::Call(code, args) => self.call_abreast(f, *code, args).num(),
            Node::Extra(..) => match in_space(c, n) {
                Some((" s.s", args)) => {
                    let ([a, b, c], [x, y, z]) = (self.trio(f, args[0]), self.trio(f, args[1]));
                    a.bin(Bin::Mul, x).bin(Bin::Add, b.bin(Bin::Mul, y)).bin(Bin::Add, c.bin(Bin::Mul, z))
                }
                Some((name, args)) => {
                    let [x, y, z] = self.trio(f, args[0]);
                    match name { " sx" => x, " sy" => y, _ => z }
                }
                None => Col::One(NAN),
            },
            _ => Col::One(NAN),
        }
    }

    /// the total of a list, or what else is made of its elements
    fn fold_abreast(&mut self, f: &mut Frame, k: Fold, l: Id) -> Col {
        let ends = matches!(k, Fold::Min | Fold::Max);
        let (mut sum, mut ends) = (Col::One(num::ZERO), vec![Folding::new(k); if ends { f.rows.len() } else { 0 }]);
        let mut take = |y: Col| if ends.is_empty() {
            sum = std::mem::replace(&mut sum, Col::One(NAN)).bin(Bin::Add, y);
        } else {
            ends.iter_mut().enumerate().for_each(|(i, e)| e.take(y.at(i)));
        };
        let n = match &f.c.nodes[l as usize] {
            Node::Map(m) => self.elements_abreast(f, m, false, |g, f| take(g.col(f, m.body))),
            _ => match self.cols(f, l) {
                Cols::Still(l) => {
                    let mut s = Folding::new(k);
                    l.nums().iter().for_each(|&x| s.take(x));
                    return Col::One(s.done(l.len()));
                }
                l => {
                    (0..l.len()).for_each(|i| take(l.element(i, false).num()));
                    l.len()
                }
            },
        };
        match k {
            Fold::Min | Fold::Max => Col::of(ends.into_iter().map(|e| e.done(n)).collect()),
            Fold::Mean => sum.bin(Bin::Div, Col::One(num::int(n))),
            _ => sum,
        }
    }

    fn pair(&mut self, f: &mut Frame, n: Id) -> [Col; 2] {
        let c = f.c;
        match &c.nodes[n as usize] {
            Node::MakePoint(a, b) => {
                let a = self.col(f, *a);
                [a, self.col(f, *b)]
            }
            Node::PointAdd(a, b) | Node::PointSub(a, b) => {
                let op = if matches!(c.nodes[n as usize], Node::PointAdd(..)) { Bin::Add } else { Bin::Sub };
                let ([a, c], [b, d]) = (self.pair(f, *a), self.pair(f, *b));
                [a.bin(op, b), c.bin(op, d)]
            }
            Node::PointMul(a, k) | Node::PointDiv(a, k) => {
                let op = if matches!(c.nodes[n as usize], Node::PointMul(..)) { Bin::Mul } else { Bin::Div };
                let ([x, y], k) = (self.pair(f, *a), self.col(f, *k));
                [x.bin(op, k.clone()), y.bin(op, k)]
            }
            Node::Slot(s) => self.slot_abreast(f, *s).point(),
            Node::Element(s) => f.known(*s).or_else(|| f.elements(*s, false)).unwrap().point(),
            Node::Lazy(s, x) => self.lazy_abreast(f, *s, *x).point(),
            Node::Global(d) => {
                self.touch(*d);
                self.defs[*d as usize].val.point().map(Col::One)
            }
            Node::If(q, a, b) => {
                let (q, [a, b]) = self.either(f, *q, [*a, *b]);
                let ([a0, a1], [b0, b1]) = (split(a), split(b));
                [self.choose(&q, a0, b0), self.choose(&q, a1, b1)]
            }
            Node::At(l, i) => {
                let i = self.col(f, *i);
                match self.cols(f, *l) {
                    Cols::Lists(l) => [0, 1].map(|k| one_of(f.rows.len(), &i, |r, i| match l.get(i) { Some(Cols::Point(p)) => p[k].at(r), _ => NAN })),
                    Cols::Still(Val::Points(l)) => [0, 1].map(|k| i.clone().each(|i| l.get(place_in(i)).copied().unwrap_or(NO_POINT)[k])),
                    _ => NO_POINT.map(Col::One),
                }
            }
            Node::Call(code, args) => self.call_abreast(f, *code, args).point(),
            Node::Val(v) => v.point().map(Col::One),
            _ => NO_POINT.map(Col::One),
        }
    }

    /// a point in space
    fn trio(&mut self, f: &mut Frame, n: Id) -> [Col; 3] {
        let c = f.c;
        match &c.nodes[n as usize] {
            Node::Slot(s) => self.slot_abreast(f, *s).space(),
            Node::Element(s) => f.known(*s).or_else(|| f.elements(*s, false)).unwrap().space(),
            Node::Lazy(s, x) => self.lazy_abreast(f, *s, *x).space(),
            Node::Global(d) => {
                self.touch(*d);
                self.defs[*d as usize].val.space().map(Col::One)
            }
            Node::If(q, a, b) => {
                let (q, [a, b]) = self.either(f, *q, [*a, *b]);
                let split = |p: Option<Cols>| p.map_or([None, None, None], |p| p.space().map(Some));
                let ([a0, a1, a2], [b0, b1, b2]) = (split(a), split(b));
                // (as in run.rs: only numbers and points are made floats here)
                let plain = std::mem::replace(&mut self.plain, false);
                let y = [self.choose(&q, a0, b0), self.choose(&q, a1, b1), self.choose(&q, a2, b2)];
                self.plain = plain;
                y
            }
            Node::Call(code, args) => self.call_abreast(f, *code, args).space(),
            Node::Val(v) => v.space().map(Col::One),
            _ => {
                let Some((name, args)) = in_space(c, n) else { return [NAN; 3].map(Col::One) };
                match name {
                    " space" => [0, 1, 2].map(|k| self.col(f, args[k])),
                    " s*n" | " s/n" => {
                        let op = if name == " s*n" { Bin::Mul } else { Bin::Div };
                        let (p, k) = (self.trio(f, args[0]), self.col(f, args[1]));
                        p.map(|x| x.bin(op, k.clone()))
                    }
                    _ => {
                        let (a, b) = (self.trio(f, args[0]), self.trio(f, args[1]));
                        if name == " sxs" {
                            let part = |i: usize, j: usize| a[i].clone().bin(Bin::Mul, b[j].clone()).bin(Bin::Sub, a[j].clone().bin(Bin::Mul, b[i].clone()));
                            return [part(1, 2), part(2, 0), part(0, 1)];
                        }
                        let op = if name == " s+s" { Bin::Add } else { Bin::Sub };
                        let ([a, b, c], [x, y, z]) = (a, b);
                        [a.bin(op, x), b.bin(op, y), c.bin(op, z)]
                    }
                }
            }
        }
    }

    fn conds(&mut self, f: &mut Frame, n: Id) -> Cond {
        match &f.c.nodes[n as usize] {
            Node::Compare(op, a, b) => {
                let (a, b) = (self.col(f, *a), self.col(f, *b));
                let many = f.rows.len();
                match op {
                    Cmp::Eq => compared(&a, &b, many, |a, b| a == b),
                    Cmp::Lt => compared(&a, &b, many, |a, b| a < b),
                    Cmp::Gt => compared(&a, &b, many, |a, b| a > b),
                    Cmp::Le => compared(&a, &b, many, |a, b| a <= b),
                    Cmp::Ge => compared(&a, &b, many, |a, b| a >= b),
                }
            }
            Node::And(a, b) => self.both(f, *a, *b, true),
            Node::Or(a, b) => self.both(f, *a, *b, false),
            _ => Cond::One(false),
        }
    }
    /// `goes`: what the first must be for the second to count
    fn both(&mut self, f: &mut Frame, a: Id, b: Id, goes: bool) -> Cond {
        let a = self.conds(f, a);
        if !a.any(goes) {
            return a;
        }
        match (a, self.conds(f, b)) {
            (Cond::One(_), b) => b,
            (Cond::Many(a), Cond::One(b)) => if b == goes { Cond::Many(a) } else { Cond::One(b) },
            (Cond::Many(a), Cond::Many(b)) => Cond::Many(a.iter().zip(&b).map(|(&a, &b)| if a == goes { b } else { a }).collect()),
        }
    }
}
/// in each round the element with its own index
fn one_of(rounds: usize, i: &Col, f: impl Fn(usize, usize) -> Num) -> Col {
    Col::of((0..rounds).map(|r| f(r, place_in(i.at(r)))).collect())
}
fn split(p: Option<Cols>) -> [Option<Col>; 2] {
    p.map_or([None, None], |p| p.point().map(Some))
}
#[inline]
fn compared(a: &Col, b: &Col, many: usize, f: impl Fn(f64, f64) -> bool) -> Cond {
    match (a, b) {
        (Col::One(a), Col::One(b)) => Cond::One(f(a.v(), b.v())),
        _ => Cond::Many((0..many).map(|i| f(a.at(i).v(), b.at(i).v())).collect()),
    }
}

#[cfg(not(test))]
fn one_by_one() -> bool { false }
#[cfg(test)]
thread_local! { static ONE_BY_ONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; static WENT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; static ROSE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
#[cfg(test)]
fn one_by_one() -> bool { ONE_BY_ONE.get() }
/// as it was before loops went abreast
#[cfg(test)]
pub fn slowly<T>(f: impl FnOnce() -> T) -> T {
    ONE_BY_ONE.set(true);
    let y = f();
    ONE_BY_ONE.set(false);
    y
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// names to read: lists of whole numbers, fractions, floats and undefined ones, points, single values, functions
    const NAMES: [&str; 16] = ["S\\left(x\\right)=\\operatorname{mod}\\left(x+E,9\\right)", "A=\\left[1...600\\right]", "B=\\frac{\\left[1...600\\right]-300}{7}", "C=\\sin\\left(A\\right)", "D=\\left\\{B>2:C,A>500:B\\right\\}", "P=\\left(C,B\\right)", "a=3", "b=0.1",
        "q=\\left(2,-1.5\\right)", "f\\left(x,y\\right)=\\left\\{x<y:x^{2}+ay,x>100:\\sqrt{x},yx\\right\\}", "h\\left(x\\right)=f\\left(x,b\\right)+f\\left(b,x\\right)", "F\\left(p,t\\right)=p\\cdot t+\\left(p.y,t\\right)",
        "k\\left(l,i\\right)=l\\left[i\\right]+\\operatorname{total}\\left(l\\right)", "g\\left(n\\right)=\\left\\{n\\le1:C,g\\left(n-1\\right)\\cdot b+g\\left(n-2\\right)\\cdot A-\\left\\{B>0:A,C\\right\\}\\right\\}", "E=\\left[2,4,8\\right]", "t\\left(i,k,p\\right)=\\operatorname{total}\\left(k\\cdot p\\left[\\min\\left(\\operatorname{mod}\\left(i,20\\right)+k,300\\right)\\right]\\right)"];

    fn numbers(v: &Val) -> Vec<Num> {
        match v { Val::Nums(l) => l.to_vec(), Val::Points(l) => l.iter().flatten().copied().collect(), Val::Num(n) => vec![*n], Val::Point(p) => p.to_vec(), v => panic!("{v:?}") }
    }
    /// both ways, and whether the last digit and the way of counting are the same
    fn both(latex: &str) -> usize {
        let y = [true, false].map(|one| {
            ONE_BY_ONE.set(one);
            let list: Vec<_> = NAMES.iter().chain([&&*format!("L={latex}")]).enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l, "color": "#c74440" })).collect();
            let mut g = Graph::load(&json!({ "expressions": { "list": list }, "graph": { "viewport": {} } }), (600.0, 600.0)).unwrap();
            let i = g.items.len() - 1;
            let d = g.items[i].def.unwrap_or_else(|| panic!("{latex}"));
            g.fresh(d);
            let d = &g.defs[d as usize];
            assert!(d.failed.is_none() && d.error.is_none(), "{latex}: {:?} {:?}", d.failed, d.error.as_ref().map(|e| &e.text));
            let mut reads = d.reads.clone();
            reads.sort();
            (numbers(&d.val), reads)
        });
        ONE_BY_ONE.set(false);
        assert_eq!(y[0].0.len(), y[1].0.len(), "{latex}");
        for (i, (a, b)) in y[0].0.iter().zip(&y[1].0).enumerate() {
            let same = (a.n.to_bits() == b.n.to_bits() || a.n.is_nan() && b.n.is_nan()) && a.d.to_bits() == b.d.to_bits();
            assert!(same, "{latex} [{i}]: {a:?} one by one, {b:?} abreast");
        }
        assert_eq!(y[0].1, y[1].1, "{latex}: the names it hangs on");
        WENT.replace(0)
    }

    #[test]
    fn abreast_is_the_same_as_one_by_one() {
        let mut not = vec![];
        for l in ["\\sum_{n=1}^{40}\\frac{\\sin\\left(nA\\right)}{n}", "\\sum_{n=1}^{5}\\left(nu+h\\left(u+n\\right)h\\left(u+n\\right)\\right)\\operatorname{for}u=B", "\\prod_{n=1}^{3}\\left(u+n\\right)\\operatorname{for}u=A", "\\sum_{n=1}^{4}\\prod_{m=1}^{n}\\left(u+mb\\right)\\operatorname{for}u=B", "\\prod_{n=1}^{3}u+\\sum_{n=1}^{3}b\\operatorname{for}u=B", "\\sum_{n=3}^{1}u\\operatorname{for}u=A",
            "\\left[\\sum_{n=1}^{60}h\\left(nb\\right),\\prod_{n=1}^{30}\\left(1+\\frac{1}{n}\\right)\\right]", "\\left[\\int_{0}^{2}\\left(h\\left(t\\right)+\\left\\{t>1:t^{0.5},3\\right\\}\\right)dt,\\int_{0}^{1}\\sum_{n=1}^{5}t^{n}dt\\right]", "\\sum_{n=1}^{\\operatorname{mod}\\left(u,7\\right)}n\\operatorname{for}u=A",
            "A+B", "A\\cdot b-C/B", "\\left|B\\right|^{0.5}", "B^{2}+A^{3}-C^{2}", "\\operatorname{mod}\\left(A,7\\right)", "\\min\\left(A,B\\right)", "h\\left(A\\right)", "h\\left(B\\right)+h\\left(C\\right)", "P+q", "P\\cdot A-q", "F\\left(P,B\\right)", "P.x",
            "\\left|P\\right|", "\\operatorname{distance}\\left(P,q\\right)", "P\\cdot q", "C\\left[A\\right]+C\\left[601-A\\right]", "C\\left[A+300\\right]", "P\\left[A+300\\right]", "\\left\\{B>0:B,A\\right\\}", "\\left\\{A=17:\\sin\\left(B\\right)+h\\left(C\\right),B\\right\\}",
            "\\left\\{A>10:\\left\\{B<3:C\\right\\},P.y\\right\\}", "\\left\\{1<A<5:P,q\\right\\}", "k\\left(C,A\\right)", "C\\left[C>0.5\\right]", "A\\left[B>3\\right]+1", "\\operatorname{total}\\left(A\\cdot C\\right)", "\\max\\left(C+b\\right)", "\\operatorname{mean}\\left(h\\left(B\\right)\\right)",
            "\\left(u,v+u\\right)\\operatorname{for}u=A,v=E", "uv+w^{2}\\operatorname{for}u=E,v=\\left[1...9\\right],w=\\left[0.5,0.25...-2\\right]", "\\left\\{u>v:h\\left(u\\right),C\\left[v\\right]\\right\\}\\operatorname{for}u=B,v=E", "h\\left(z\\right)z\\operatorname{with}z=A+1",
            "h\\left(z\\right)z\\operatorname{with}z=u+1\\operatorname{for}u=A", "\\sum_{n=1}^{5}\\operatorname{total}\\left(C\\cdot n+B\\right)", "\\sum_{n=1}^{5}C\\left[A+n\\right]", "g\\left(6\\right)", "g\\left(6\\right)+g\\left(9\\right)", "D+1", "\\left\\{D>0:1,D<0:2,3\\right\\}", "\\operatorname{round}\\left(B,2\\right)",
            "-A", "\\operatorname{total}\\left(E\\cdot C\\left[u+E\\right]\\right)\\operatorname{for}u=A", "\\max\\left(h\\left(u+E\\right)-E\\right)\\operatorname{for}u=B", "\\operatorname{mean}\\left(E^{u}-E\\right)\\operatorname{for}u=C", "t\\left(A,E,B\\right)", "t\\left(u,E\\cdot b,C\\right)^{2}-u\\operatorname{for}u=A",
            "\\operatorname{total}\\left(\\frac{A-u}{\\left|A-u\\right|^{3}+1}\\right)\\operatorname{for}u=B", "\\min\\left(\\operatorname{distance}\\left(P,\\left(u,1\\right)\\right)\\right)\\operatorname{for}u=B", "\\operatorname{total}\\left(\\left\\{E>u:P.y\\left[E\\right]+u,C\\left[u\\right]\\right\\}\\right)\\operatorname{for}u=A",
            "S\\left(A\\right)", "\\operatorname{total}\\left(S\\left(u\\right)\\right)+S\\left(u\\right)\\left[2\\right]\\operatorname{for}u=B", "\\max\\left(S\\left(u\\right)^{2}-C\\left[S\\left(u\\right)\\right]\\right)\\operatorname{for}u=A", "S\\left(u\\right)\\left[\\operatorname{mod}\\left(u,5\\right)\\right]\\operatorname{for}u=A", "\\operatorname{total}\\left(\\left(S\\left(u\\right),u\\right).x\\right)\\operatorname{for}u=A", "\\operatorname{total}\\left(\\left[u,u^{2},3\\right]\\right)+\\left[u,u^{2},3\\right]\\left[2\\right]\\operatorname{for}u=B", "\\operatorname{total}\\left(h\\left(C\\right)\\cdot u\\right)\\operatorname{for}u=A", "\\left(u+A^{2}+\\left[1...1200\\right]\\left[A\\right]\\right)\\left[u\\right]\\operatorname{for}u=A", "k\\left(C+u,u\\right)\\operatorname{for}u=A",
            "-A", "\\operatorname{sign}\\left(B\\right)B", "\\operatorname{floor}\\left(B\\right)+\\operatorname{ceil}\\left(C\\right)", "\\frac{1}{A-20}", "\\left(A-20\\right)^{-1}", "\\left(\\frac{B}{3}\\right)^{\\frac{1}{3}}"] {
            if both(l) == 0 {
                not.push(l);
            }
        }
        // (only three numbers long)
        assert_eq!(not, ["S\\left(A\\right)"], "one by one");
    }
    /// functions that call themselves, for many places at once: the same as one after the other, also where a browser's stack is short
    #[test]
    fn what_calls_itself_goes_abreast() {
        let names = ["f(c,n)=(X^2-Y^2,2XY)+c\\operatorname{with}X=f(c,n-1).x,Y=f(c,n-1).y", "f(c,0)=(0,0)", "g(x,n)=\\left\\{n\\le 0:x,0.5g(x+\\frac{1}{n},n-1)+1\\right\\}", "h(p,q,a,b,n)=\\left\\{p^2+q^2>4:n,n=0:0,h(p^2-q^2+a,2pq+b,a,b,n-1)\\right\\}",
            "F(n)=\\left\\{n<2:n,F(n-1)+F(n-2)\\right\\}", "w(n)=\\left\\{n<1:0.3,w(n-1)+0.001w(n-1)^2\\right\\}", "A=[1...60]"];
        // and whether they are tried (some are too deep, which is found out then)
        let cases = [("f((t/40,0.3),20)\\operatorname{for}t=A", true), ("f((t/40,a/9),30).x\\operatorname{for}t=A,a=[1...9]", true), ("(a/40,b/9,f((a/40,b/9),12).x)\\operatorname{for}a=A,b=[1...9]", true), ("g(A,7)", true), ("g(t/7,t)\\operatorname{for}t=A", true),
            ("h(0,0,t/30-1,0.2,50)\\operatorname{for}t=A", true), ("h(0,0,t/30-1,0.2,700)\\operatorname{for}t=A", true), ("F(A/4)", false), ("w(A)", true), ("w(200-A)", true), ("w(A+500)", true), ("a+f((a/50,0.1),50).y\\operatorname{for}a=A", true)];
        // (`step`: as in a browser. There the same calls take less of the stack than here: 1200 inside each other are no trouble, INSIDE left out)
        let with = move |one: bool, step: usize| cases.map(|(case, goes)| {
            ONE_BY_ONE.set(one);
            WENT.set(0);
            let list: Vec<_> = names.iter().copied().chain([&*format!("L={case}")]).enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l, "color": "#c74440" })).collect();
            let mut g = Graph::load(&json!({ "expressions": { "list": list }, "graph": { "viewport": {}, "product": "graphing-3d" } }), (600.0, 600.0)).unwrap();
            g.step = step;
            let d = g.items.last().unwrap().def.unwrap_or_else(|| panic!("{case}"));
            g.fresh(d);
            let d = &g.defs[d as usize];
            assert!(d.failed.is_none() && d.error.is_none(), "{case}: {:?} {:?}", d.failed, d.error.as_ref().map(|e| &e.text));
            let v: Vec<Num> = match &d.val { Val::Things(l) => l.iter().flat_map(|d| d.space().unwrap()).collect(), v => numbers(v) };
            assert!(v.len() > 50, "{case}: {}", v.len());
            assert_eq!(WENT.get() > 0, goes && !one, "{case} with {step}");
            (case, v)
        });
        let on = |room: usize, one: bool, step: usize| std::thread::Builder::new().stack_size(room).spawn(move || with(one, step)).unwrap().join().unwrap();
        for (a, b) in [(on(1 << 26, true, 10_000), on(1 << 26, false, 10_000)), (on(1 << 21, true, 150), on(1 << 21, false, 150))] {
            for ((case, a), (_, b)) in a.iter().zip(&b) {
                assert_eq!(a.len(), b.len(), "{case}");
                for (i, (a, b)) in a.iter().zip(b).enumerate() {
                    assert!((a.n.to_bits() == b.n.to_bits() || a.n.is_nan() && b.n.is_nan()) && a.d.to_bits() == b.d.to_bits(), "{case} [{i}]: {a:?} one by one, {b:?} abreast");
                }
            }
        }
    }
    /// f(n,p) for many n and p goes up from where f begins: the same as going down from each n, also after what it hangs on changed
    #[test]
    fn stopped_and_gone_on() {
        let lines = ["a=0.3", "T=\\left[1...40\\right]", "f\\left(n,x\\right)=f\\left(n-1,x\\right)+a\\sin\\left(f\\left(n-1,x\\right)\\right)", "f\\left(1,x\\right)=x", "q=\\operatorname{total}\\left(f\\left(300,T\\right)\\right)",
            "A=f\\left(n,x\\right)\\operatorname{for}n=\\left[20,300,170\\right],x=T", "B=\\left[f\\left(200,x\\right)+q+f\\left(90,x+1\\right)\\operatorname{for}x=T\\right]", "C=f\\left(400,a\\right)+q"];
        let list: Vec<serde_json::Value> = lines.iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l })).collect();
        let load = || Graph::load(&json!({ "version": 11, "expressions": { "list": list }, "graph": { "viewport": { "xmin": -10, "xmax": 10, "ymin": -10, "ymax": 10 } } }), (800.0, 600.0)).unwrap();
        let (mut whole, mut bit) = (load(), load());
        (whole.step, bit.step) = (150, 150);
        let bits = |v: &Val| -> Vec<u64> { match v { Val::Num(n) => vec![n.v().to_bits()], v => v.nums().iter().map(|n| n.v().to_bits()).collect() } };
        let mut stops = 0;
        for a in [0.3, 0.7, 0.3] {
            for g in [&mut whole, &mut bit] { let d = g.items[0].def.unwrap(); g.write(vec![(d, Val::Num(num::float(a)))]) }
            for i in [5, 6, 7, 4] {
                let d = whole.items[i].def.unwrap();
                whole.fresh(d);
                while !bit.fresh_until(d, web_time::Instant::now()) { stops += 1; assert!(stops < 100_000) }
                let (x, y) = (&whole.defs[d as usize], &bit.defs[d as usize]);
                assert!(x.failed.is_none() && x.error.is_none() && y.failed.is_none(), "{i} {:?}", x.error);
                assert!(!bits(&x.val).is_empty() && bits(&x.val) == bits(&y.val), "a={a}, {}", lines[i]);
            }
        }
        assert!(stops > 1000, "{stops}");
    }
    #[test]
    fn counting_down_goes_up() {
        let names = ["a=0.3", "b=1", "j=0", "T=\\left[1...40\\right]", "Q=\\left(T,1-T,\\sin\\left(T\\right)\\right)", "R=\\left(\\frac{T}{40},0.2\\right)",
            "f\\left(n,p\\right)=\\left(X+0.01\\left(-aX+\\sin Y\\right),Y+0.01\\left(-aY+\\sin Z\\right),Z+0.01\\left(-aZ+\\sin X\\right)\\right)\\operatorname{with}X=f\\left(n-1,p\\right).x,Y=f\\left(n-1,p\\right).y,Z=f\\left(n-1,p\\right).z", "f\\left(1,p\\right)=p",
            "g\\left(n,p\\right)=\\left\\{n\\le j:bp,0.9g\\left(n-1,p\\right)+\\left(a,\\frac{1}{n}\\right)\\right\\}", "h\\left(x,n\\right)=\\left\\{n<1:x,\\cos\\left(h\\left(x,n-1\\right)+n\\right)\\right\\}",
            "k\\left(p,n\\right)=\\left\\{K.x^{2}+K.y^{2}>4:K,\\left(K.x^{2}-K.y^{2},2K.x\\cdot K.y\\right)+p\\right\\}\\operatorname{with}K=k\\left(p,n-1\\right)", "k\\left(p,1\\right)=-p", "k\\left(p,2\\right)=p",
            "u\\left(n,p\\right)=\\left\\{n=0:p,\\left\\{u\\left(n-1,p\\right).x>2:p-u\\left(n-1,p\\right),u\\left(n-1,p\\right)\\cdot 1.01+\\left(a,0,0\\right)\\right\\}\\right\\}", "m\\left(n\\right)=\\left\\{n=0:b,m\\left(n-1\\right)+\\frac{1}{n}\\right\\}",
            "v\\left(n,x\\right)=\\left\\{n<5.5:x,v\\left(n-1,x\\right)/2+m\\left(3\\right)\\right\\}", "z\\left(n,x\\right)=\\left\\{n=0:x,\\left\\{x>20:z\\left(n-1,x\\right)+1,2\\right\\}\\right\\}"];
        // (the later ones of a function go on where the ones before stopped, or not)
        let cases = ["f\\left(n,p\\right)\\operatorname{for}n=20\\cdot\\left[1...4\\right],p=Q", "f\\left(n,p\\right)\\operatorname{for}n=20\\cdot\\left[5...8\\right],p=Q", "f\\left(n,p\\right).y\\operatorname{for}p=Q,n=\\left[170,161,300\\right]",
            "f\\left(n,p\\right)+f\\left(n+1,p\\right)\\operatorname{for}n=\\left[1...30\\right],p=Q", "f\\left(90,Q\\right)", "g\\left(n,p\\right)\\operatorname{for}n=\\left[0...50\\right],p=R", "g\\left(T\\left[i\\right],R\\left[i\\right]\\right)\\operatorname{for}i=T", "g\\left(60,R\\right)", "h\\left(T,30\\right)", "h\\left(\\frac{i}{7},T\\left[i\\right]\\right)\\operatorname{for}i=T",
            "h\\left(0.5,T\\right)", "h\\left(T\\left[i\\right],i-3\\right)\\operatorname{for}i=T", "h\\left(T\\left[i\\right],\\frac{i}{2}\\right)\\operatorname{for}i=T", "h\\left(i,-i\\right)\\operatorname{for}i=T", "k\\left(\\left(x,y\\right),n\\right)\\operatorname{for}x=\\frac{T}{20}-1.5,y=\\frac{T}{40},n=\\left[1,30\\right]", "u\\left(i+20,Q\\left[i\\right]\\right)\\operatorname{for}i=T", "u\\left(i+70,Q\\left[i\\right]\\right)\\operatorname{for}i=T", "u\\left(i+20,Q\\left[i\\right]\\right)\\operatorname{for}i=T",
            "m\\left(T+20\\right)", "m\\left(T+90\\right)", "v\\left(i+30,T\\left[i\\right]\\right)\\operatorname{for}i=T", "v\\left(i+5,T\\left[i\\right]\\right)\\operatorname{for}i=T", "z\\left(30,T\\right)", "z\\left(i,T\\left[i\\right]\\right)\\operatorname{for}i=T", "h\\left(T\\left[i\\right],1400+i\\right)\\operatorname{for}i=T", "f\\left(700,Q\\right)", "g\\left(700,R\\right)", "k\\left(R,700\\right)", "h\\left(T,700\\right)"];
        let all = |one: bool, step: usize| {
            ONE_BY_ONE.set(one);
            let list: Vec<_> = names.iter().map(|s| s.to_string()).chain(cases.iter().enumerate().map(|(i, c)| format!("L_{{{i}}}={c}"))).enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l, "color": "#c74440" })).collect();
            let mut g = Graph::load(&json!({ "expressions": { "list": list }, "graph": { "viewport": {}, "product": "graphing-3d" } }), (600.0, 600.0)).unwrap();
            g.step = step;
            let mut y = vec![];
            // a, where g begins, what m begins with, and back
            for (name, value) in [("a", 0.3), ("a", 0.25), ("j", 3.0), ("b", 2.0), ("a", 0.3), ("b", 1.0)] {
                let d = g.items.iter().find(|i| i.json["latex"].as_str().is_some_and(|l| l.starts_with(&format!("{name}=")))).unwrap().def.unwrap();
                g.write(vec![(d, Val::Num(num::float(value)))]);
                for i in names.len()..g.items.len() {
                    let d = g.items[i].def.unwrap_or_else(|| panic!("{}", cases[i - names.len()]));
                    g.fresh(d);
                    let d = &g.defs[d as usize];
                    assert!(d.failed.is_none() && d.error.is_none(), "{}: {:?} {:?}", cases[i - names.len()], d.failed, d.error.as_ref().map(|e| &e.text));
                    y.push((format!("{} with {name}={value}", cases[i - names.len()]), match &d.val { Val::Things(l) => l.iter().flat_map(|d| d.space().unwrap()).collect(), v => numbers(v) }));
                }
            }
            (y, ROSE.replace(0))
        };
        let on = |room: usize, one: bool, step: usize| std::thread::scope(|s| std::thread::Builder::new().stack_size(room).spawn_scoped(s, || all(one, step)).unwrap().join().unwrap());
        for (a, b) in [(on(1 << 26, true, 10_000), on(1 << 26, false, 10_000)), (on(1 << 21, true, 150), on(1 << 21, false, 150))] {
            assert!(a.1 == 0 && b.1 > 60, "{} {}", a.1, b.1);
            for ((case, a), (_, b)) in a.0.iter().zip(&b.0) {
                assert_eq!(a.len(), b.len(), "{case}");
                for (i, (a, b)) in a.iter().zip(b).enumerate() {
                    assert!((a.n.to_bits() == b.n.to_bits() || a.n.is_nan() && b.n.is_nan()) && a.d.to_bits() == b.d.to_bits(), "{case} [{i}]: {a:?} one by one, {b:?} abreast");
                }
            }
        }
    }
    /// formulas made by chance
    #[test]
    fn many_formulas_abreast() {
        let mut seed = 20261231u64;
        let mut next = move |n: usize| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize % n };
        fn number(next: &mut dyn FnMut(usize) -> usize, deep: usize) -> String {
            if deep == 0 { return ["A", "B", "C", "D", "a", "b", "2", "0.5", "P.x", "q.y", "A", "B", "\\frac{1}{3}", "0"][next(14)].into() }
            let (a, b) = (number(next, deep - 1), number(next, next_deep(deep)));
            match next(17) {
                0 | 1 => format!("\\left({a}+{b}\\right)"), 2 => format!("\\left({a}-{b}\\right)"), 3 | 4 => format!("\\left({a}\\right)\\cdot\\left({b}\\right)"), 5 => format!("\\frac{{{a}}}{{{b}}}"),
                6 => format!("\\left({a}\\right)^{{2}}"), 7 => format!("\\sin\\left({a}\\right)"), 8 => format!("\\operatorname{{mod}}\\left({a},{b}\\right)"), 9 => format!("\\min\\left({a},{b}\\right)"),
                10 | 11 => format!("\\left\\{{{a}<{b}:{},{}\\right\\}}", number(next, 0), number(next, deep - 1)), 12 => format!("\\left\\{{{a}>{b}:{}\\right\\}}", number(next, deep - 1)),
                13 => format!("f\\left({a},{b}\\right)"), 14 => format!("C\\left[{a}\\right]"), 15 => format!("\\operatorname{{floor}}\\left({a}\\right)"), _ => format!("h\\left({a}\\right)"),
            }
        }
        fn next_deep(d: usize) -> usize { d / 2 }
        let mut went = 0;
        for k in 0..400 {
            let l = number(&mut next, 1 + k % 4);
            went += usize::from(both(&match k % 5 { 0 => format!("\\left({l},A\\right)"), 1 => format!("\\operatorname{{total}}\\left({l}+A\\right)"), _ => format!("{l}+A") }) > 0);
        }
        assert!(went > 350, "only {went} of 400 go abreast");
    }
}
