//! A loop over a list, many rounds abreast: each step of the formula is done for some hundred elements before the next one. What a round
//! gives is the same to the last bit; going through the formula once for all of them is what saves the time. Only formulas made of plain
//! steps go this way (`goes`), all others one round after the other (run.rs).
use crate::code::{Bin, Code, Fold, For, Id, Map, Node, Un};
use crate::graph::Graph;
use crate::num::{self, Num, NAN};
use crate::parse::Cmp;
use crate::row::Row;
use crate::run::{bin, place_in, un, Folding};
use crate::value::{Point, Ty, Val, NO_POINT};
use std::rc::Rc;

/// so many at once: what they need lies close to the processor
const ABREAST: usize = 256;
/// fewer aren't worth it
pub const LEAST: usize = 24;
/// functions in functions
const DEEP: usize = 12;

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
    fn bin(self, op: Bin, b: Col) -> Col {
        let plain = self.is_plain() || b.is_plain();
        match op {
            Bin::Add if plain => self.floats(b, |a, b| a + b),
            Bin::Sub if plain => self.floats(b, |a, b| a - b),
            Bin::Mul if plain => self.floats(b, |a, b| a * b),
            Bin::Div if plain => self.floats(b, |a, b| a / b),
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
    /// a list or the like, the same for all
    Still(Val),
}
impl Cols {
    fn of(v: Val) -> Cols {
        match v { Val::Num(n) => Cols::Num(Col::One(n)), Val::Point(p) => Cols::Point(p.map(Col::One)), v => Cols::Still(v) }
    }
    fn num(self) -> Col {
        if let Cols::Num(c) = self { c } else { Col::One(NAN) }
    }
    fn point(self) -> [Col; 2] {
        if let Cols::Point(p) = self { p } else { NO_POINT.map(Col::One) }
    }
}

/// the loop itself: its lists with their slots, and how many rounds each element stays; what is forgotten after each round
pub struct Around<'a> {
    lists: Vec<(u32, Val, usize)>,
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
            _ => return None,
        })
    }
}

/// Is this made of plain steps only? `vars`: the slots a `for` fills
struct Look<'a> {
    g: &'a Graph,
    /// what the loop forgets after each round
    lazy: &'a [u32],
    seen: Vec<(u32, Id)>,
}
impl Look<'_> {
    fn all(&mut self, &(c, code, over, map, deep): &(&Code, u32, Option<&[(u32, Id)]>, bool, usize), l: &[Id]) -> bool {
        l.iter().all(|&x| self.goes(c, code, x, over, map, deep))
    }
    fn goes(&mut self, c: &Code, code: u32, n: Id, over: Option<&[(u32, Id)]>, map: bool, deep: usize) -> bool {
        if self.seen.contains(&(code, n)) {
            return true;
        }
        let single = matches!(c.tys[n as usize], Ty::Num | Ty::Point | Ty::Cond);
        let here = (c, code, over, map, deep);
        let y = match &c.nodes[n as usize] {
            Node::Num(_) | Node::Val(_) | Node::Global(_) => true,
            Node::Undefined => single,
            Node::Slot(_) => true,
            Node::Element(s) => single && map && over.is_some_and(|o| o.iter().any(|l| l.0 == *s)),
            // (in the loop's own code it is worked out as ever, unless it hangs on the round)
            Node::Lazy(s, x) => over.is_some() && !self.lazy.contains(s) || (single || still(c, *x)) && self.goes(c, code, *x, over, map, deep),
            Node::Un(_, a) | Node::X(a) | Node::Y(a) | Node::Norm(a) => self.all(&here, &[*a]),
            Node::Bin(_, a, b) | Node::Compare(_, a, b) | Node::And(a, b) | Node::Or(a, b) | Node::MakePoint(a, b) | Node::PointAdd(a, b) | Node::PointSub(a, b)
            | Node::PointMul(a, b) | Node::PointDiv(a, b) | Node::Dot(a, b) | Node::Far(a, b) => self.all(&here, &[*a, *b]),
            Node::If(a, b, d) => single && self.all(&here, &[*a, *b, *d]),
            Node::At(l, i) => single && still(c, *l) && self.all(&here, &[*l, *i]),
            Node::Length(l) => still(c, *l) && self.all(&here, &[*l]),
            Node::Fold(f, l) => *f != Fold::Median && c.tys[n as usize] == Ty::Num && still(c, *l) && self.all(&here, &[*l]),
            Node::Call(k, args) => {
                let of = self.g.codes[*k as usize].clone();
                single && !of.again && deep < DEEP && args.iter().all(|&a| matches!(c.tys[a as usize], Ty::Num | Ty::Point) || still(c, a))
                    && args.iter().all(|&a| self.goes(c, code, a, over, map, deep)) && self.goes(&of, *k, of.root, None, false, deep + 1)
            }
            _ => false,
        };
        if y {
            self.seen.push((code, n));
        }
        y
    }
}
/// a list that lies there already
fn still(c: &Code, l: Id) -> bool {
    matches!(c.tys[l as usize], Ty::Nums | Ty::Points) && matches!(c.nodes[l as usize], Node::Global(_) | Node::Slot(_) | Node::Lazy(..) | Node::Val(_))
}

impl Graph {
    /// the body of a loop over lists, if it goes many rounds abreast
    pub fn map_abreast(&mut self, c: &Code, m: &Map, n: usize) -> Option<Around<'static>> {
        if n < LEAST || one_by_one() {
            return None;
        }
        let fits = m.abreast.get().unwrap_or_else(|| {
            let y = Look { g: self, lazy: &[], seen: vec![] }.goes(c, u32::MAX, m.body, Some(&m.sources), true, 0);
            m.abreast.set(Some(y));
            y
        });
        if !fits {
            return None;
        }
        let lists: Vec<_> = m.sources.iter().map(|s| (s.0, self.slots[self.base + s.0 as usize].clone(), 1)).collect();
        lists.iter().all(|l| matches!(l.1, Val::Nums(_) | Val::Points(_))).then_some(Around { lists, lazy: &[], map: true })
    }
    /// ... and of a `for`
    pub fn for_abreast<'a>(&mut self, c: &Code, f: &'a For, lists: &[Val], n: usize) -> Option<Around<'a>> {
        if n < LEAST || one_by_one() || !lists.iter().all(|l| matches!(l, Val::Nums(_) | Val::Points(_))) {
            return None;
        }
        let fits = f.abreast.get().unwrap_or_else(|| {
            let y = Look { g: self, lazy: &f.lazy, seen: vec![] }.goes(c, u32::MAX, f.body, Some(&f.vars), false, 0);
            f.abreast.set(Some(y));
            y
        });
        let mut stay = 1;
        fits.then(|| Around {
            lists: f.vars.iter().zip(lists).map(|(v, l)| { let s = stay; stay *= l.len(); (v.0, l.clone(), s) }).collect(),
            lazy: &f.lazy,
            map: false,
        })
    }
    /// the numbers of all n rounds, some hundred at a time
    pub fn numbers_abreast(&mut self, c: &Code, a: &Around, n: usize, body: Id, mut give: impl FnMut(Num)) {
        self.abreast(c, a, n, |g, f| {
            let y = g.col(f, body);
            (0..f.rows.len()).for_each(|i| give(y.at(i)));
        });
    }
    pub fn points_abreast(&mut self, c: &Code, a: &Around, n: usize, body: Id) -> Val {
        let mut all: Vec<Point> = Vec::with_capacity(n);
        self.abreast(c, a, n, |g, f| {
            let [x, y] = g.pair(f, body);
            all.extend((0..f.rows.len()).map(|i| [x.at(i), y.at(i)]));
        });
        Val::Points(Row::new(all))
    }
    pub fn conds_abreast(&mut self, c: &Code, a: &Around, n: usize, body: Id, mut give: impl FnMut(bool)) {
        self.abreast(c, a, n, |g, f| {
            let y = g.conds(f, body);
            (0..f.rows.len()).for_each(|i| give(match &y { Cond::One(x) => *x, Cond::Many(v) => v[i] }));
        });
    }
    fn abreast(&mut self, c: &Code, a: &Around, n: usize, mut f: impl FnMut(&mut Self, &mut Frame)) {
        #[cfg(test)]
        WENT.set(WENT.get() + 1);
        let mut rows: Vec<usize> = (0..n.min(ABREAST)).collect();
        let mut from = 0;
        while from < n {
            rows.truncate(n - from);
            f(self, &mut Frame { c, around: Some(a), rows: &rows, bound: vec![] });
            from += ABREAST;
            rows.iter_mut().for_each(|r| *r += ABREAST);
        }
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
        if f.around.is_some_and(|a| !a.lazy.contains(&s)) {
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
            _ => match &f.c.nodes[n as usize] {
                Node::Slot(s) => self.slot_abreast(f, *s),
                Node::Lazy(s, x) => self.lazy_abreast(f, *s, *x),
                Node::Global(d) => {
                    self.touch(*d);
                    Cols::Still(self.defs[*d as usize].val.clone())
                }
                Node::Val(v) => Cols::Still(v.clone()),
                _ => unreachable!("only lists that lie there already"),
            },
        }
    }
    fn list(&mut self, f: &mut Frame, n: Id) -> Val {
        if let Cols::Still(v) = self.cols(f, n) { v } else { Val::None }
    }
    /// a function, for all rounds at once
    fn call_abreast(&mut self, f: &mut Frame, code: u32, args: &[Id]) -> Cols {
        let bound = args.iter().enumerate().map(|(i, &a)| (i as u32, self.cols(f, a))).collect();
        let code = self.codes[code as usize].clone();
        self.cols(&mut Frame { c: &code, around: None, rows: f.rows, bound }, code.root)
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
                let bound = f.bound.iter().map(|(s, b)| (*s, match b {
                    Cols::Num(c) => Cols::Num(c.picked(&at)),
                    Cols::Point(p) => Cols::Point([p[0].picked(&at), p[1].picked(&at)]),
                    Cols::Still(v) => Cols::Still(v.clone()),
                })).collect();
                let few = self.cols(&mut Frame { c: f.c, around: f.around, rows: &rows, bound }, way);
                // back to their places
                let wide = |c: &Col| {
                    let mut y = vec![NAN; v.len()];
                    at.iter().enumerate().for_each(|(k, &i)| y[i] = c.at(k));
                    Col::Many(Rc::new(y), false)
                };
                match &few { Cols::Num(c) => Cols::Num(wide(c)), Cols::Point(p) => Cols::Point([wide(&p[0]), wide(&p[1])]), v => v.clone() }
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
                    op => a.each(|n| un(*op, n)),
                }
            }
            Node::Element(s) => f.elements(*s, self.plain).unwrap().num(),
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
                let l = self.list(f, *l);
                let (l, plain) = (l.nums(), self.plain);
                i.each(|i| { let n = l.get(place_in(i)).copied().unwrap_or(NAN); if plain { n.plain() } else { n } })
            }
            Node::Length(l) => Col::One(num::int(self.list(f, *l).len())),
            Node::Fold(k, l) => {
                let l = self.list(f, *l);
                let mut s = Folding::new(*k);
                l.nums().iter().for_each(|&x| s.take(x));
                Col::One(s.done(l.len()))
            }
            Node::Call(code, args) => self.call_abreast(f, *code, args).num(),
            _ => Col::One(NAN),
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
            Node::Element(s) => f.elements(*s, false).unwrap().point(),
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
                let Val::Points(l) = self.list(f, *l) else { return NO_POINT.map(Col::One) };
                let at = |k: usize| i.clone().each(|i| l.get(place_in(i)).copied().unwrap_or(NO_POINT)[k]);
                [at(0), at(1)]
            }
            Node::Call(code, args) => self.call_abreast(f, *code, args).point(),
            Node::Val(v) => v.point().map(Col::One),
            _ => NO_POINT.map(Col::One),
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
thread_local! { static ONE_BY_ONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; static WENT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
#[cfg(test)]
fn one_by_one() -> bool { ONE_BY_ONE.get() }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// names to read: lists of whole numbers, fractions, floats and undefined ones, points, single values, functions
    const NAMES: [&str; 14] = ["A=\\left[1...600\\right]", "B=\\frac{\\left[1...600\\right]-300}{7}", "C=\\sin\\left(A\\right)", "D=\\left\\{B>2:C,A>500:B\\right\\}", "P=\\left(C,B\\right)", "a=3", "b=0.1",
        "q=\\left(2,-1.5\\right)", "f\\left(x,y\\right)=\\left\\{x<y:x^{2}+ay,x>100:\\sqrt{x},yx\\right\\}", "h\\left(x\\right)=f\\left(x,b\\right)+f\\left(b,x\\right)", "F\\left(p,t\\right)=p\\cdot t+\\left(p.y,t\\right)",
        "k\\left(l,i\\right)=l\\left[i\\right]+\\operatorname{total}\\left(l\\right)", "g\\left(n\\right)=\\left\\{n\\le1:C,g\\left(n-1\\right)\\cdot b+g\\left(n-2\\right)\\cdot A-\\left\\{B>0:A,C\\right\\}\\right\\}", "E=\\left[2,4,8\\right]"];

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
        for l in ["A+B", "A\\cdot b-C/B", "\\left|B\\right|^{0.5}", "B^{2}+A^{3}-C^{2}", "\\operatorname{mod}\\left(A,7\\right)", "\\min\\left(A,B\\right)", "h\\left(A\\right)", "h\\left(B\\right)+h\\left(C\\right)", "P+q", "P\\cdot A-q", "F\\left(P,B\\right)", "P.x",
            "\\left|P\\right|", "\\operatorname{distance}\\left(P,q\\right)", "P\\cdot q", "C\\left[A\\right]+C\\left[601-A\\right]", "C\\left[A+300\\right]", "P\\left[A+300\\right]", "\\left\\{B>0:B,A\\right\\}", "\\left\\{A=17:\\sin\\left(B\\right)+h\\left(C\\right),B\\right\\}",
            "\\left\\{A>10:\\left\\{B<3:C\\right\\},P.y\\right\\}", "\\left\\{1<A<5:P,q\\right\\}", "k\\left(C,A\\right)", "C\\left[C>0.5\\right]", "A\\left[B>3\\right]+1", "\\operatorname{total}\\left(A\\cdot C\\right)", "\\max\\left(C+b\\right)", "\\operatorname{mean}\\left(h\\left(B\\right)\\right)",
            "\\left(u,v+u\\right)\\operatorname{for}u=A,v=E", "uv+w^{2}\\operatorname{for}u=E,v=\\left[1...9\\right],w=\\left[0.5,0.25...-2\\right]", "\\left\\{u>v:h\\left(u\\right),C\\left[v\\right]\\right\\}\\operatorname{for}u=B,v=E", "h\\left(z\\right)z\\operatorname{with}z=A+1",
            "h\\left(z\\right)z\\operatorname{with}z=u+1\\operatorname{for}u=A", "\\sum_{n=1}^{5}\\operatorname{total}\\left(C\\cdot n+B\\right)", "\\sum_{n=1}^{5}C\\left[A+n\\right]", "g\\left(6\\right)", "g\\left(6\\right)+g\\left(9\\right)", "D+1", "\\left\\{D>0:1,D<0:2,3\\right\\}", "\\operatorname{round}\\left(B,2\\right)",
            "-A", "\\operatorname{sign}\\left(B\\right)B", "\\operatorname{floor}\\left(B\\right)+\\operatorname{ceil}\\left(C\\right)", "\\frac{1}{A-20}", "\\left(A-20\\right)^{-1}", "\\left(\\frac{B}{3}\\right)^{\\frac{1}{3}}"] {
            both(l);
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
