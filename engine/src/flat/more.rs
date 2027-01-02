//! Loops of the flat form, and what is made with them: sums, everything that takes a whole list, lists whose length hangs on the place, integrals, and
//! the functions of extra.rs that have a form of single steps.
use super::*;
use crate::things::{Chance, Spread};

/// how often a loop goes round
pub(super) enum Rounds<'a> {
    /// for each round of so many loops around it
    Known(&'a [usize], usize),
    /// as a step says
    Until(Ref),
}
/// an element that is there for sure, so nothing has to look
const SURE: Option<Span> = Some(Span { from: 0, to: 0, shift: 0 });
/// longer lists are not sorted step by step
const SORTED: usize = 100;
/// chances that are counted one by one
const COUNTED: usize = 3000;

/// a frame, a slot of it, what was in there, and the epoch
type Undo = (usize, u32, Option<V>, u32);
/// an integral is cut into 1, 2, 4 ... parts until that changes nothing any more, at most so often
const HALVED: usize = 10;
/// ... and not more than this share of all there is
const SETTLED: f64 = 1e-5;
/// places and weights of Gauss's rule from -1 to 1
const RULE: [(f64, f64); 8] = [(-0.9602898564975362, 0.10122853629037706), (-0.7966664774136267, 0.22238103445337443), (-0.525532409916329, 0.3137066458778869), (-0.18343464249564978, 0.36268378337836166), (0.18343464249564978, 0.36268378337836166), (0.525532409916329, 0.3137066458778869), (0.7966664774136267, 0.22238103445337443), (0.9602898564975362, 0.10122853629037706)];

/// a list with a filter in it, taken apart: all of its elements, the filter that says which of them count, and how to put it together again
struct Opened {
    list: V,
    filter: V,
    undo: Vec<Undo>,
}

impl Walk<'_> {
    // ---------------------------------------------------------------- loops

    /// a loop that carries some numbers: what is left of them. `body`: how deep it is, which loop, and what the numbers are; gives the next ones
    pub(super) fn carried(&mut self, rounds: Rounds, start: &[Ref], body: impl FnOnce(&mut Self, usize, u32, &[Ref]) -> R<Vec<Ref>>) -> R<Vec<Ref>> {
        let depth = self.around.len();
        let (counts, width, until) = match rounds {
            Rounds::Known(counts, level) => {
                let width = counts.iter().copied().max().unwrap_or(0);
                if width == 0 {
                    return Ok(start.to_vec());
                }
                // known for the loops that the ends hang on; here for all around it
                let inner = self.rounds(depth) / self.rounds(level);
                ((0..self.rounds(depth)).map(|r| counts[r / inner] as u32).collect(), width, None)
            }
            // nothing is known of its single rounds, so tables take them as one
            Rounds::Until(u) => (vec![1; self.rounds(depth)], 1, Some(u)),
        };
        if start.len() > CARRIED || self.rounds(depth) * width > ROUNDS || self.out.rows.len() > 4 * ROUNDS {
            return Err(Refused);
        }
        let l = self.out.loops.len() as u32;
        self.out.loops.push(Loop { depth: depth as u32, counts, width: width as u32, until, held: vec![] });
        self.ids += 1;
        let id = self.ids;
        self.around.push(Around { id, width, known: vec![], from: self.out.ops.len() });
        self.op(Op::Begin(l))?;
        let held: Vec<Ref> = (0..start.len() as u32).map(|k| self.op(Op::Held(l, k))).collect::<R<_>>()?;
        let next = body(self, depth + 1, id, &held)?;
        debug_assert_eq!(next.len(), start.len());
        self.out.loops[l as usize].held = start.iter().copied().zip(next).collect();
        self.op(Op::End(l))?;
        let a = self.around.pop().unwrap();
        for (op, before) in a.known.into_iter().rev() {
            match before { Some(r) => self.seen.insert(op, r), None => self.seen.remove(&op) };
        }
        self.gone[a.from..].fill(true);
        for h in &held {
            self.gone[*h as usize] = false;
        }
        Ok(held)
    }
    /// the round of the innermost loop
    fn round(&mut self) -> R<Ref> {
        let l = *self.loops_open().last().ok_or(Refused)?;
        self.op(Op::Round(l))
    }
    /// numbers that go up by the same amount from round to round are counted: the card would have to look up each of a table
    pub(super) fn counted(&mut self, v: &Known, k: usize) -> R<Option<Ref>> {
        let width = self.around[v.level - 1].width;
        if width < 3 {
            return Ok(None);
        }
        let at = |r: usize| coordinate(&v.of[r], k);
        let (from, by) = (at(0), at(1) - at(0));
        if from.fract() != 0.0 || by.fract() != 0.0 || by == 0.0 || !(0..v.of.len()).all(|r| at(r) == from + by * (r % width) as f64) || (from.abs() + (by * width as f64).abs()) > 1e6 {
            return Ok(None);
        }
        let l = self.loops_open()[v.level - 1];
        let (mut y, from, by) = (self.op(Op::Round(l))?, from, by);
        if by != 1.0 {
            let by = self.number(by)?;
            y = self.bin(Bin::Mul, y, by)?;
        }
        if from != 0.0 {
            let from = self.number(from)?;
            y = self.bin(Bin::Add, y, from)?;
        }
        Ok(Some(y))
    }
    /// the loops that aren't over, from the outermost
    fn loops_open(&self) -> Vec<u32> {
        self.around.iter().map(|a| match self.out.ops[a.from] { Op::Begin(l) => l, _ => unreachable!() }).collect()
    }
    /// a number for each round of the innermost loop, whose rounds are known
    fn by_round(&mut self, level: usize, within: u32, of: impl Fn(usize) -> f64) -> R<Ref> {
        let width = self.around[level - 1].width;
        let of = (0..self.rounds(level)).map(|r| Val::Num(float(of(r % width)))).collect();
        self.lift(&Known { of: Rc::new(of), level, within, literal: false }, 0)
    }
    fn parts(&mut self, v: &V, ty: Ty) -> R<Vec<Ref>> {
        Ok(if is_pair(ty) { let (a, b) = self.pair(v)?; vec![a, b] } else { vec![self.one(v)?] })
    }
    fn whole_of(parts: &[Ref], ty: Ty) -> V {
        if is_pair(ty) { V::Pair(parts[0], parts[1]) } else { V::One(parts[0]) }
    }
    fn start_of(&mut self, op: Bin, ty: Ty) -> R<Vec<Ref>> {
        let start = self.number(match op { Bin::Add => 0.0, Bin::Mul => 1.0, Bin::Min => f64::INFINITY, _ => f64::NEG_INFINITY })?;
        Ok(if is_pair(ty) { vec![start, self.zero] } else { vec![start] })
    }

    /// A sum or a product. `pick`: of lists, only this element of them.
    pub(super) fn big(&mut self, f: usize, b: &Run, ty: Ty, pick: Option<&Ix>) -> R<V> {
        if self.frames[f].chance {
            return Err(Refused);
        }
        let ends = [self.value(f, b.from)?, self.value(f, b.to)?];
        if b.kind == Big::Integral {
            return self.integral(f, b, &ends, ty, pick);
        }
        let op = if b.kind == Big::Product { Bin::Mul } else { Bin::Add };
        let start = self.start_of(op, ty)?;
        let body = |w: &mut Self, held: &[Ref]| -> R<Vec<Ref>> {
            let x = w.value(f, b.body)?;
            let x = match pick { Some(ix) => w.element(&x, ix)?, None => x };
            let y = w.joined(op, &x, &Self::whole_of(held, ty), ty)?;
            w.parts(&y, ty)
        };
        let [V::Known(from), V::Known(to)] = &ends else {
            let (from, to) = (self.one(&ends[0])?, self.one(&ends[1])?);
            let (from, to, one) = (self.un(Un::Round, from)?, self.un(Un::Round, to)?, self.number(1.0)?);
            let n = self.bin(Bin::Sub, to, from)?;
            let n = self.bin(Bin::Add, n, one)?;
            let epoch = self.renewed(f, b);
            self.frames[f].loose += 1;
            let y = self.carried(Rounds::Until(n), &start, |w, _, _, held| {
                let k = w.round()?;
                w.frames[f].slots[b.slot as usize] = Some(V::One(w.bin(Bin::Add, from, k)?));
                body(w, held)
            });
            self.frames[f].loose -= 1;
            self.over_with(f, b, epoch);
            // ends beyond every number
            let (size, most) = (self.un(Un::Abs, n)?, self.number(f64::INFINITY)?);
            let (fine, u) = (self.op(Op::Test(Cmp::Lt, size, most))?, self.undefined(ty)?);
            return self.choose(fine, &Self::whole_of(&y?, ty), &u, ty);
        };
        let level = from.level.max(to.level);
        let at = |w: &Self, k: &Known, r: usize| { let inner: usize = w.around[k.level..level].iter().map(|a| a.width).product(); (k.of[r / inner].num().v() + 0.5).floor() };
        let (mut firsts, mut counts) = (vec![], vec![]);
        for r in 0..self.rounds(level) {
            let (a, b) = (at(self, from, r), at(self, to, r));
            if !a.is_finite() || !b.is_finite() {
                return Err(Refused);
            }
            firsts.push(a);
            counts.push(if b < a { 0 } else { (b - a).min(1e9) as usize + 1 });
        }
        let epoch = self.renewed(f, b);
        let y = self.carried(Rounds::Known(&counts, level), &start, |w, level, within, held| {
            let width = w.around[level - 1].width;
            // the first number of the round outside, which may be one of more loops than the ends hang on
            let outer = w.rounds(level - 1) / firsts.len();
            let of = (0..w.rounds(level)).map(|r| Val::Num(float(firsts[r / width / outer] + (r % width) as f64))).collect();
            w.frames[f].slots[b.slot as usize] = Some(V::Known(Known { of: Rc::new(of), level, within, literal: false }));
            body(w, held)
        });
        self.over_with(f, b, epoch);
        Ok(Self::whole_of(&y?, ty))
    }
    /// before the variable of a sum gets its values: what hung on it is forgotten
    fn renewed(&mut self, f: usize, b: &Run) -> u32 {
        for &s in &b.lazy {
            self.frames[f].slots[s as usize] = None;
        }
        self.new_epoch(f)
    }
    fn over_with(&mut self, f: usize, b: &Run, epoch: u32) {
        for &s in b.lazy.iter().chain([&b.slot]) {
            self.frames[f].slots[s as usize] = None;
        }
        self.frames[f].epoch = epoch;
    }
    /// how many elements the sum of lists has: as many as its first part
    pub(super) fn big_length(&mut self, f: usize, b: &Run, ix: &Ix) -> R<(Vec<usize>, usize, u32)> {
        self.with_ix(f, ix.clone(), |w| {
            let from = w.value(f, b.from)?;
            let epoch = w.renewed(f, b);
            w.frames[f].slots[b.slot as usize] = Some(from);
            let n = w.value(f, b.body).and_then(|l| w.length(&l));
            w.over_with(f, b, epoch);
            n
        })
    }

    // ---------------------------------------------------------------- whole lists

    /// Goes through a list and carries some numbers: what is left of them, and how many elements there were. `step` gets an element and its place,
    /// if `places` (counted from 0), and gives the numbers after it.
    fn over(&mut self, l: &V, start: &[Ref], places: bool, step: &mut dyn FnMut(&mut Self, V, Option<Ref>, &[Ref]) -> R<Vec<Ref>>) -> R<(Vec<Ref>, Ref)> {
        if let Some(o) = self.opened(l)? {
            // every element is looked at, and those that the filter leaves out change nothing
            let mut from = start.to_vec();
            from.push(self.zero);
            let y = if places { Err(Refused) } else { self.over(&o.list, &from, false, &mut |w, x, _, held| {
                let ix = w.now.clone().ok_or(Refused)?;
                let q = w.kept(&o.filter, &ix)?;
                let (one, n) = (w.number(1.0)?, held.len() - 1);
                let mut next = step(w, x, None, &held[..n])?;
                next.push(w.bin(Bin::Add, held[n], one)?);
                next.into_iter().zip(held).map(|(a, b)| w.op(Op::Choose(q, a, *b))).collect()
            }) };
            self.undone(o.undo);
            let mut y = y?.0;
            let n = y.pop().unwrap();
            return Ok((y, n));
        }
        if let Some(n) = self.range_length(l)? {
            let y = self.carried(Rounds::Until(n), start, |w, _, _, held| {
                let k = w.round()?;
                let x = w.element(l, &Ix::Moving(k, SURE))?;
                step(w, x, Some(k), held)
            })?;
            // no such list
            let (fine, u) = (self.op(Op::Test(Cmp::Gt, n, self.zero))?, self.number(f64::NAN)?);
            return Ok((y.into_iter().map(|y| self.op(Op::Choose(fine, y, u))).collect::<R<_>>()?, n));
        }
        let (n, level, within) = self.length(l)?;
        let count = self.lift(&Known { of: Rc::new(n.iter().map(|&n| Val::Num(num::int(n))).collect()), level, within, literal: false }, 0)?;
        let y = if self.even(l)? {
            self.carried(Rounds::Known(&n, level), start, |w, level, within, held| {
                let width = w.around[level - 1].width;
                let ix = Ix::Known(Rc::new((0..w.rounds(level)).map(|r| r % width).collect()), level, within);
                let x = w.element(l, &ix)?;
                let k = if places { Some(w.by_round(level, within, |r| r as f64)?) } else { None };
                let before = w.now.replace(ix);
                let y = step(w, x, k, held);
                w.now = before;
                y
            })?
        } else {
            if level > 0 || n[0] > 1000 {
                return Err(Refused);
            }
            let mut held = start.to_vec();
            for k in 0..n[0] {
                let ix = Ix::Known(Rc::new(vec![k]), 0, 0);
                let x = self.element(l, &ix)?;
                let place = if places { Some(self.number(k as f64)?) } else { None };
                let before = self.now.replace(ix);
                let y = step(self, x, place, &held);
                self.now = before;
                held = y?;
            }
            held
        };
        Ok((y, count))
    }
    /// a filter somewhere in the way of the list
    fn opened(&mut self, l: &V) -> R<Option<Opened>> {
        let V::Later(f, id, own) = l else { return Ok(None) };
        let (f, code) = (*f, self.frames[*f].code.clone());
        match &code.nodes[*id as usize] {
            Node::Filter(..) => { let all = V::All(f, *id, own.clone()); Ok(Some(Opened { list: all.clone(), filter: all, undo: vec![] })) }
            Node::Map(m) => {
                self.lay(f, &m.sources, own)?;
                for &(s, _) in &m.sources {
                    let v = self.frames[f].slots[s as usize].clone().ok_or(Refused)?;
                    let Some(mut o) = self.opened(&v)? else { continue };
                    // beside another list the elements would stand elsewhere
                    if m.sources.len() > 1 {
                        self.undone(o.undo);
                        return Err(Refused);
                    }
                    let epoch = self.new_epoch(f);
                    let now = self.frames[f].epoch;
                    self.frames[f].slots[s as usize] = Some(o.list);
                    o.undo.push((f, s, Some(v), epoch));
                    for u in o.undo.iter().filter(|u| u.0 == f) {
                        self.frames[f].laid.insert(u.1, now);
                    }
                    return Ok(Some(Opened { list: l.clone(), filter: o.filter, undo: o.undo }));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }
    fn undone(&mut self, all: Vec<Undo>) {
        for (f, slot, v, epoch) in all.into_iter().rev() {
            let frame = &mut self.frames[f];
            (frame.slots[slot as usize], frame.epoch) = (v, epoch);
            frame.laid.insert(slot, epoch);
        }
    }
    /// does the filter leave this element in?
    fn kept(&mut self, filter: &V, ix: &Ix) -> R<Ref> {
        let V::All(f, id, own) = filter else { return Err(Refused) };
        let code = self.frames[*f].code.clone();
        let Node::Filter(m, _) = &code.nodes[*id as usize] else { return Err(Refused) };
        self.lay(*f, &m.sources, own)?;
        let q = self.with_ix(*f, ix.clone(), |w| w.test(*f, m.body))?;
        self.sure(&q)
    }
    pub(super) fn all_length(&mut self, f: usize, id: Id, own: &Ix) -> R<(Vec<usize>, usize, u32)> {
        let code = self.frames[f].code.clone();
        let Node::Filter(m, _) = &code.nodes[id as usize] else { return Err(Refused) };
        self.lay(f, &m.sources, own)?;
        let all = m.sources.iter().map(|s| { let v = self.frames[f].slots[s.0 as usize].clone().ok_or(Refused)?; self.length(&v) }).collect::<R<Vec<_>>>()?;
        match &all[..] {
            [one] => Ok(one.clone()),
            all if all.iter().all(|a| a.1 == 0) => Ok((vec![all.iter().map(|a| a.0[0]).min().ok_or(Refused)?], 0, 0)),
            _ => Err(Refused),
        }
    }
    pub(super) fn all_element(&mut self, f: usize, id: Id, own: &Ix, ix: &Ix) -> R<V> {
        let code = self.frames[f].code.clone();
        let Node::Filter(m, slot) = &code.nodes[id as usize] else { return Err(Refused) };
        self.lay(f, &m.sources, own)?;
        let l = self.frames[f].slots[*slot as usize].clone().ok_or(Refused)?;
        self.element(&l, ix)
    }
    /// one of those that a filter leaves
    pub(super) fn kept_element(&mut self, l: &V, ix: &Ix, ty: Ty) -> R<V> {
        let k = match self.place(ix)? { Some(k) => k, None => return self.undefined(ty) };
        let u = self.undefined(ty)?;
        let mut start = self.parts(&u, ty)?;
        start.push(self.zero);
        let y = self.over(l, &start, false, &mut |w, x, _, held| {
            let (n, one) = (held.len() - 1, w.number(1.0)?);
            let now = w.op(Op::Test(Cmp::Eq, held[n], k))?;
            let mut next = w.parts(&x, ty)?.into_iter().zip(held).map(|(x, h)| w.op(Op::Choose(now, x, *h))).collect::<R<Vec<_>>>()?;
            next.push(w.bin(Bin::Add, held[n], one)?);
            Ok(next)
        })?.0;
        Ok(Self::whole_of(&y, ty))
    }
    /// which element as a step; None: none at all
    fn place(&mut self, ix: &Ix) -> R<Option<Ref>> {
        Ok(Some(match ix {
            Ix::Moving(r, _) => *r,
            Ix::Known(at, 0, _) => { if at[0] == usize::MAX { return Ok(None) } self.fact(at[0] as f64)? }
            Ix::Known(at, level, within) => self.lift(&Known { of: Rc::new(at.iter().map(|&i| Val::Num(if i == usize::MAX { num::NAN } else { num::int(i) })).collect()), level: *level, within: *within, literal: false }, 0)?,
        }))
    }

    /// first number, step and length of `[a, b ... c]` whose ends hang on the place; the length is undefined where there is no such list
    fn range(&mut self, f: usize, id: Id, own: &Ix) -> R<[Ref; 3]> {
        let code = self.frames[f].code.clone();
        let Node::Range(a, second, b) = &code.nodes[id as usize] else { return Err(Refused) };
        self.with_ix(f, own.clone(), |w| {
            let (a, b, one) = (w.num(f, *a)?, w.num(f, *b)?, w.number(1.0)?);
            let step = match second {
                Some(s) => { let s = w.num(f, *s)?; w.bin(Bin::Sub, s, a)? }
                None => { let (back, q) = (w.number(-1.0)?, w.op(Op::Test(Cmp::Lt, b, a))?); w.op(Op::Choose(q, back, one))? }
            };
            let long = w.bin(Bin::Sub, b, a)?;
            let long = w.bin(Bin::Div, long, step)?;
            let n = w.un(Un::Round, long)?;
            let (n, most, u) = (w.bin(Bin::Add, n, one)?, w.number(10_000.0)?, w.number(f64::NAN)?);
            let mut fine = w.op(Op::Test(Cmp::Le, n, most))?;
            let least = if second.is_some() { w.op(Op::Test(Cmp::Gt, long, w.zero))? } else { w.op(Op::Test(Cmp::Ge, n, one))? };
            fine = w.op(Op::And(fine, least))?;
            Ok([a, step, w.op(Op::Choose(fine, n, u))?])
        })
    }
    fn range_length(&mut self, l: &V) -> R<Option<Ref>> {
        let V::Later(f, id, own) = l else { return Ok(None) };
        let code = self.frames[*f].code.clone();
        match &code.nodes[*id as usize] {
            Node::Range(..) => Ok(Some(self.range(*f, *id, own)?[2])),
            Node::Map(m) => {
                self.lay(*f, &m.sources, own)?;
                let all = m.sources.iter().map(|s| { let v = self.frames[*f].slots[s.0 as usize].clone().ok_or(Refused)?; self.range_length(&v) }).collect::<R<Vec<_>>>()?;
                if all.iter().all(|n| n.is_none()) {
                    return Ok(None);
                }
                // as long as the shortest
                let mut least: Option<Ref> = None;
                for (n, s) in all.iter().zip(&m.sources) {
                    let n = match n {
                        Some(n) => *n,
                        None => {
                            let v = self.frames[*f].slots[s.0 as usize].clone().ok_or(Refused)?;
                            let (n, level, _) = self.length(&v)?;
                            if level > 0 { return Err(Refused) }
                            self.fact(n[0] as f64)?
                        }
                    };
                    least = Some(match least { None => n, Some(m) => self.bin(Bin::Min, m, n)? });
                }
                Ok(least)
            }
            Node::For(l) if l.vars.len() == 1 => {
                let v = self.with_ix(*f, own.clone(), |w| w.value(*f, l.vars[0].1))?;
                self.range_length(&v)
            }
            _ => Ok(None),
        }
    }
    pub(super) fn range_element(&mut self, l: &V, ix: &Ix) -> R<V> {
        let V::Later(f, id, own) = l else { return Err(Refused) };
        let [a, step, n] = self.range(*f, *id, own)?;
        let Some(k) = self.place(ix)? else { return self.undefined(Ty::Num) };
        let y = self.bin(Bin::Mul, k, step)?;
        let y = self.bin(Bin::Add, a, y)?;
        if matches!(ix, Ix::Moving(_, Some(s)) if s.to == 0) {
            return Ok(V::One(y));
        }
        let (inside, there, u) = (self.op(Op::Test(Cmp::Lt, k, n))?, self.op(Op::Test(Cmp::Ge, k, self.zero))?, self.number(f64::NAN)?);
        let q = self.op(Op::And(inside, there))?;
        Ok(V::One(self.op(Op::Choose(q, y, u))?))
    }
    /// the length of a list, if that hangs on the place
    pub(super) fn moving_length(&mut self, l: &V) -> R<Option<Ref>> {
        if let Some(n) = self.range_length(l)? {
            return Ok(Some(n));
        }
        // counted; `over` looks for the filter itself
        let filtered = match self.opened(l)? {
            None => false,
            Some(o) => { self.undone(o.undo); true }
        };
        if !filtered {
            return Ok(None);
        }
        Ok(Some(self.over(l, &[], false, &mut |_, _, _, _| Ok(vec![]))?.1))
    }

    pub(super) fn fold(&mut self, how: Fold, l: &V, ty: Ty) -> R<V> {
        let op = match how {
            Fold::Total | Fold::Mean => Bin::Add,
            Fold::Min => Bin::Min,
            Fold::Max => Bin::Max,
            Fold::Median => {
                let (all, good) = self.in_order(l)?;
                let k = all.len() / 2;
                let y = if all.len() % 2 == 1 { all[k] } else if all.is_empty() { return self.undefined(ty) } else {
                    let (y, two) = (self.bin(Bin::Add, all[k - 1], all[k])?, self.number(2.0)?);
                    self.bin(Bin::Div, y, two)?
                };
                return Ok(V::One(self.if_all(good, all.len(), y)?));
            }
        };
        let start = self.start_of(op, ty)?;
        let (y, n) = self.over(l, &start, false, &mut |w, x, _, held| { let y = w.joined(op, &x, &Self::whole_of(held, ty), ty)?; w.parts(&y, ty) })?;
        let mut y = y;
        if how == Fold::Mean {
            for y in &mut y {
                *y = self.bin(Bin::Div, *y, n)?;
            }
        }
        if matches!(how, Fold::Min | Fold::Max) && self.constant(n).is_none_or(|n| n == 0.0) {
            let (some, u) = (self.op(Op::Test(Cmp::Gt, n, self.zero))?, self.number(f64::NAN)?);
            for y in &mut y {
                *y = self.op(Op::Choose(some, *y, u))?;
            }
        }
        Ok(Self::whole_of(&y, ty))
    }

    // ---------------------------------------------------------------- in order

    /// the pairs that have to be compared one after the other until everything is in order (Batcher's odd-even merge)
    fn pairs_to_sort(n: usize) -> Vec<(usize, usize)> {
        let (mut all, mut p) = (vec![], 1);
        while p < n {
            let mut k = p;
            while k >= 1 {
                for j in (k % p..n.saturating_sub(k)).step_by(2 * k) {
                    for i in 0..k.min(n - j - k) {
                        if (i + j) / (2 * p) == (i + j + k) / (2 * p) {
                            all.push((i + j, i + j + k));
                        }
                    }
                }
                k /= 2;
            }
            p *= 2;
        }
        all
    }
    fn single(&mut self, l: &V) -> R<Vec<V>> {
        let (n, _, _) = self.length(l)?;
        if n[0] > SORTED || n.iter().any(|k| *k != n[0]) {
            return Err(Refused);
        }
        (0..n[0]).map(|k| self.element(l, &Ix::Known(Rc::new(vec![k]), 0, 0))).collect()
    }
    /// a list of numbers in order, what is undefined as the largest of all, and how many aren't
    fn in_order(&mut self, l: &V) -> R<(Vec<Ref>, Ref)> {
        let all = self.single(l)?;
        let (most, one) = (self.number(f64::INFINITY)?, self.number(1.0)?);
        let (mut keys, mut good) = (vec![], self.zero);
        for v in &all {
            let x = self.one(v)?;
            let there = self.op(Op::Test(Cmp::Eq, x, x))?;
            keys.push(self.op(Op::Choose(there, x, most))?);
            let more = self.op(Op::Choose(there, one, self.zero))?;
            good = self.bin(Bin::Add, good, more)?;
        }
        for (i, j) in Self::pairs_to_sort(keys.len()) {
            (keys[i], keys[j]) = (self.bin(Bin::Min, keys[i], keys[j])?, self.bin(Bin::Max, keys[i], keys[j])?);
        }
        Ok((keys, good))
    }
    /// undefined if one of them is
    fn if_all(&mut self, good: Ref, n: usize, y: Ref) -> R<Ref> {
        let (n, u) = (self.number(n as f64)?, self.number(f64::NAN)?);
        let q = self.op(Op::Test(Cmp::Eq, good, n))?;
        self.op(Op::Choose(q, y, u))
    }
    pub(super) fn sorted_element(&mut self, l: &V, ix: &Ix) -> R<V> {
        let V::Later(f, id, own) = l else { return Err(Refused) };
        let (f, code) = (*f, self.frames[*f].code.clone());
        let (all, good) = match &code.nodes[*id as usize] {
            Node::Sort(l) => {
                let l = self.with_ix(f, own.clone(), |w| w.value(f, *l))?;
                let (all, good) = self.in_order(&l)?;
                (all.into_iter().map(|r| vec![r]).collect::<Vec<_>>(), Some(good))
            }
            Node::SortBy(l, by) => {
                let ty = code.tys[*l as usize].element();
                let (l, by) = self.with_ix(f, own.clone(), |w| Ok((w.value(f, *l)?, w.value(f, *by)?)))?;
                let (l, by) = (self.single(&l)?, self.single(&by)?);
                if l.len() != by.len() {
                    return Err(Refused);
                }
                let most = self.number(f64::INFINITY)?;
                // key, place, and what goes with them; the place settles what is equal
                let mut rows = vec![];
                for (n, (v, k)) in l.iter().zip(&by).enumerate() {
                    let k = self.one(k)?;
                    let there = self.op(Op::Test(Cmp::Eq, k, k))?;
                    let mut row = vec![self.op(Op::Choose(there, k, most))?, self.number(n as f64)?];
                    row.extend(self.parts(v, ty)?);
                    rows.push(row);
                }
                for (i, j) in Self::pairs_to_sort(rows.len()) {
                    let (a, b) = (rows[i].clone(), rows[j].clone());
                    let (less, equal, before) = (self.op(Op::Test(Cmp::Lt, b[0], a[0]))?, self.op(Op::Test(Cmp::Eq, b[0], a[0]))?, self.op(Op::Test(Cmp::Lt, b[1], a[1]))?);
                    let equal = self.op(Op::And(equal, before))?;
                    let q = self.op(Op::Or(less, equal))?;
                    for k in 0..a.len() {
                        (rows[i][k], rows[j][k]) = (self.op(Op::Choose(q, b[k], a[k]))?, self.op(Op::Choose(q, a[k], b[k]))?);
                    }
                }
                (rows.into_iter().map(|r| r[2..].to_vec()).collect(), None)
            }
            _ => return Err(Refused),
        };
        let ty = code.tys[*id as usize].element();
        let k = Self::same(ix).ok_or(Refused);
        let y = match k {
            Ok(k) => match all.get(k) { Some(y) => y.clone(), None => return self.undefined(ty) },
            Err(_) => { let Some(k) = self.place(ix)? else { return self.undefined(ty) }; self.one_of(&all, k)? }
        };
        let Some(good) = good else { return Ok(Self::whole_of(&y, ty)) };
        let Some(k) = self.place(ix)? else { return self.undefined(ty) };
        let (q, u) = (self.op(Op::Test(Cmp::Lt, k, good))?, self.number(f64::NAN)?);
        Ok(V::One(self.op(Op::Choose(q, y[0], u))?))
    }
    /// the one with this number, from 0; undefined if there is none
    fn one_of(&mut self, all: &[Vec<Ref>], k: Ref) -> R<Vec<Ref>> {
        let u = self.number(f64::NAN)?;
        let mut y = vec![u; all.first().ok_or(Refused)?.len()];
        for (n, one) in all.iter().enumerate() {
            let n = self.number(n as f64)?;
            let q = self.op(Op::Test(Cmp::Eq, k, n))?;
            for (y, x) in y.iter_mut().zip(one) {
                *y = self.op(Op::Choose(q, *x, *y))?;
            }
        }
        Ok(y)
    }

    // ---------------------------------------------------------------- functions that take lists or distributions

    fn sum_of(&mut self, l: &V, each: &mut dyn FnMut(&mut Self, Ref) -> R<Ref>) -> R<(Ref, Ref)> {
        let zero = self.zero;
        let (y, n) = self.over(l, &[zero], false, &mut |w, x, _, held| {
            let x = w.one(&x)?;
            let x = each(w, x)?;
            Ok(vec![w.bin(Bin::Add, held[0], x)?])
        })?;
        Ok((y[0], n))
    }
    pub(super) fn of_lists(&mut self, f: usize, name: &str, args: &[Id], tys: &[Ty]) -> R<Option<V>> {
        Ok(Some(V::One(match (name, tys) {
            ("var" | "varp" | "stdev" | "stdevp" | "mad", [Ty::Nums]) => {
                let l = self.value(f, args[0])?;
                let (sum, n) = self.sum_of(&l, &mut |_, x| Ok(x))?;
                let mean = self.bin(Bin::Div, sum, n)?;
                let (sum, _) = self.sum_of(&l, &mut |w, x| { let d = w.bin(Bin::Sub, x, mean)?; if name == "mad" { w.un(Un::Abs, d) } else { w.bin(Bin::Mul, d, d) } })?;
                let one = self.number(1.0)?;
                let n = if matches!(name, "var" | "stdev") { self.bin(Bin::Sub, n, one)? } else { n };
                let y = self.bin(Bin::Div, sum, n)?;
                if name.starts_with("stdev") { self.un(Un::Sqrt, y)? } else { y }
            }
            ("cov" | "covp" | "corr", [Ty::Nums, Ty::Nums]) => {
                let (a, b) = (self.value(f, args[0])?, self.value(f, args[1])?);
                let (n, m) = (self.length(&a)?, self.length(&b)?);
                if n.1 > 0 || m.1 > 0 || n.0 != m.0 || !self.even(&a)? || !self.even(&b)? {
                    return Err(Refused);
                }
                let (p, count) = self.sum_of(&a, &mut |_, x| Ok(x))?;
                let (q, _) = self.sum_of(&b, &mut |_, x| Ok(x))?;
                let (p, q) = (self.bin(Bin::Div, p, count)?, self.bin(Bin::Div, q, count)?);
                let start = vec![self.zero; 3];
                let y = self.carried(Rounds::Known(&n.0, 0), &start, |w, level, within, held| {
                    let width = w.around[level - 1].width;
                    let ix = Ix::Known(Rc::new((0..w.rounds(level)).map(|r| r % width).collect()), level, within);
                    let (x, y) = (w.element(&a, &ix)?, w.element(&b, &ix)?);
                    let (x, y) = (w.one(&x)?, w.one(&y)?);
                    let (x, y) = (w.bin(Bin::Sub, x, p)?, w.bin(Bin::Sub, y, q)?);
                    [(x, y), (x, x), (y, y)].into_iter().zip(held).map(|((a, b), h)| { let m = w.bin(Bin::Mul, a, b)?; w.bin(Bin::Add, *h, m) }).collect()
                })?;
                let by = match name {
                    "corr" => { let m = self.bin(Bin::Mul, y[1], y[2])?; self.un(Un::Sqrt, m)? }
                    "cov" => { let one = self.number(1.0)?; self.bin(Bin::Sub, count, one)? }
                    _ => count,
                };
                self.bin(Bin::Div, y[0], by)?
            }
            ("argmin" | "argmax", [Ty::Nums]) => {
                let l = self.value(f, args[0])?;
                let least = name == "argmin";
                let start = [self.number(if least { f64::INFINITY } else { f64::NEG_INFINITY })?, if least { self.number(1.0)? } else { self.zero }];
                let (y, _) = self.over(&l, &start, true, &mut |w, x, k, held| {
                    let (x, one) = (w.one(&x)?, w.number(1.0)?);
                    let q = w.op(Op::Test(if least { Cmp::Lt } else { Cmp::Ge }, x, held[0]))?;
                    let k = w.bin(Bin::Add, k.unwrap(), one)?;
                    Ok(vec![if least { w.bin(Bin::Min, held[0], x)? } else { w.op(Op::Choose(q, x, held[0]))? }, w.op(Op::Choose(q, k, held[1]))?])
                })?;
                let there = self.op(Op::Test(Cmp::Eq, y[0], y[0]))?;
                self.op(Op::Choose(there, y[1], self.zero))?
            }
            ("quantile" | "inversecdf" | "quartile", [Ty::Nums, Ty::Num]) => {
                let (l, q) = (self.value(f, args[0])?, self.value(f, args[1])?);
                let (all, good) = self.in_order(&l)?;
                let n = all.len();
                let last = n as f64 - 1.0;
                if n == 0 {
                    return self.undefined(Ty::Num).map(Some);
                }
                let literal = match &q { V::Known(k) if k.literal => Some(k.of[0].num().v()), _ => None };
                let y = if name == "quartile" {
                    let q = literal.ok_or(Refused)?;
                    let at = crate::extra::quartile_at(n, q);
                    if at.is_nan() { return self.undefined(Ty::Num).map(Some) }
                    self.between(&all, at)?
                } else if let Some(q) = literal {
                    if !(0.0..=1.0).contains(&q) { return self.undefined(Ty::Num).map(Some) }
                    self.between(&all, q * last)?
                } else {
                    let (q, n) = (self.one(&q)?, self.number(last)?);
                    let at = self.bin(Bin::Mul, q, n)?;
                    let (low, up) = (self.un(Un::Floor, at)?, self.un(Un::Ceil, at)?);
                    let up = self.bin(Bin::Min, up, n)?;
                    let rows: Vec<Vec<Ref>> = all.iter().map(|r| vec![*r]).collect();
                    let (a, b) = (self.one_of(&rows, low)?[0], self.one_of(&rows, up)?[0]);
                    let (d, part) = (self.bin(Bin::Sub, b, a)?, self.bin(Bin::Sub, at, low)?);
                    let more = self.bin(Bin::Mul, d, part)?;
                    self.bin(Bin::Add, a, more)?
                };
                self.if_all(good, n, y)?
            }
            ("pointDot" | "pointDet", [Ty::Point, Ty::Point]) => {
                let (a, b) = (self.two(f, args[0])?, self.two(f, args[1])?);
                let (op, b) = if name == "pointDot" { (Bin::Add, b) } else { (Bin::Sub, (b.1, b.0)) };
                let (x, y) = (self.bin(Bin::Mul, a.0, b.0)?, self.bin(Bin::Mul, a.1, b.1)?);
                self.bin(op, x, y)?
            }
            ("pdf" | "cdf", _) if !self.moves(f, args[0]) => {
                let V::Known(k) = self.value(f, args[0])? else { return Err(Refused) };
                let Some(s) = (k.level == 0).then(|| crate::things::spread_in(&k.of[0])).flatten().cloned() else { return Err(Refused) };
                if !s.is_defined() {
                    return self.undefined(Ty::Num).map(Some);
                }
                let x = self.num(f, args[1])?;
                if name == "pdf" {
                    self.density(&s, x)?
                } else if let Some(&to) = args.get(2) {
                    let to = self.num(f, to)?;
                    let (a, b) = (self.bin(Bin::Min, x, to)?, self.bin(Bin::Max, x, to)?);
                    if s.single() {
                        // both ends are counted in
                        let (up, one) = (self.un(Un::Ceil, a)?, self.number(1.0)?);
                        let before = self.bin(Bin::Sub, up, one)?;
                        let (p, q) = (self.below(&s, b)?, self.below(&s, before)?);
                        self.bin(Bin::Sub, p, q)?
                    } else {
                        let (p, q) = (self.below(&s, b)?, self.below(&s, a)?);
                        self.bin(Bin::Sub, p, q)?
                    }
                } else {
                    self.below(&s, x)?
                }
            }
            _ => return Ok(None),
        })))
    }
    /// `at`: a place between two of them, from 0
    fn between(&mut self, all: &[Ref], at: f64) -> R<Ref> {
        let (a, b) = (all[at.floor() as usize], all[(at.ceil() as usize).min(all.len() - 1)]);
        if at.fract() == 0.0 {
            return Ok(a);
        }
        let (d, part) = (self.bin(Bin::Sub, b, a)?, self.number(at.fract())?);
        let more = self.bin(Bin::Mul, d, part)?;
        self.bin(Bin::Add, a, more)
    }
    fn named(&mut self, name: &str, args: &[Ref]) -> R<Ref> {
        let k = crate::extra::ALL.iter().position(|e| e.name == name && e.least == args.len()).ok_or(Refused)?;
        let mut all = [0; 3];
        all[..args.len()].copy_from_slice(args);
        self.op(Op::Extra(k as u32, args.len() as u32, all))
    }
    /// a number from a table, nothing before it and `after` behind it
    fn from_table(&mut self, all: Vec<f64>, at: Ref, after: f64) -> R<Ref> {
        let (n, t) = (self.fact(all.len() as f64)?, self.table(all.into_iter()));
        let (y, after) = (self.op(Op::Pick(t, at))?, self.number(after)?);
        let (low, high) = (self.op(Op::Test(Cmp::Lt, at, self.zero))?, self.op(Op::Test(Cmp::Ge, at, n))?);
        let y = self.op(Op::Choose(high, after, y))?;
        self.op(Op::Choose(low, self.zero, y))
    }
    /// how likely the whole numbers from 0 on are, until nothing is left of them
    fn chances(s: &Spread) -> R<Vec<f64>> {
        let (mut all, mut sum) = (vec![], 0.0);
        while all.len() < COUNTED {
            let k = all.len() as f64;
            let p = s.pdf(k);
            if p.is_nan() {
                return Err(Refused);
            }
            sum += p;
            all.push(p);
            if sum > 0.5 && p < 1e-18 || s.kind == Chance::Binomial && k >= s.p[0] {
                return Ok(all);
            }
        }
        Err(Refused)
    }
    fn standard(&mut self, s: &Spread, x: Ref) -> R<Ref> {
        let (m, w) = if s.kind == Chance::Normal { (s.p[0], s.p[1]) } else { (s.p[1], s.p[2]) };
        let (m, w) = (self.fact(m)?, self.fact(w)?);
        let d = self.bin(Bin::Sub, x, m)?;
        self.bin(Bin::Div, d, w)
    }
    fn density(&mut self, s: &Spread, x: Ref) -> R<Ref> {
        let [a, b, c] = s.p;
        match s.kind {
            Chance::Normal => {
                let z = self.standard(s, x)?;
                let (q, two, by) = (self.bin(Bin::Mul, z, z)?, self.number(-2.0)?, self.fact(1.0 / (b * (2.0 * std::f64::consts::PI).sqrt()))?);
                let e = self.bin(Bin::Div, q, two)?;
                let e = self.un(Un::Exp, e)?;
                self.bin(Bin::Mul, by, e)
            }
            Chance::T => {
                let z = self.standard(s, x)?;
                let (q, n, one) = (self.bin(Bin::Mul, z, z)?, self.fact(a)?, self.number(1.0)?);
                let q = self.bin(Bin::Div, q, n)?;
                let q = self.bin(Bin::Add, one, q)?;
                let (e, by) = (self.fact(-(a + 1.0) / 2.0)?, self.fact(crate::extra::student_density(0.0, a) / c)?);
                let y = self.op(Op::Power(q, e, Root::Even))?;
                self.bin(Bin::Mul, by, y)
            }
            Chance::Uniform if a < b => {
                let (low, high, y) = (self.fact(a)?, self.fact(b)?, self.fact(1.0 / (b - a))?);
                let (p, q) = (self.op(Op::Test(Cmp::Ge, x, low))?, self.op(Op::Test(Cmp::Le, x, high))?);
                let q = self.op(Op::And(p, q))?;
                let y = self.op(Op::Choose(q, y, self.zero))?;
                self.if_there(x, y)
            }
            Chance::Binomial | Chance::Poisson | Chance::Geo => {
                let (k, all) = (self.un(Un::Round, x)?, Self::chances(s)?);
                self.from_table(all, k, 0.0)
            }
            _ => Err(Refused),
        }
    }
    /// how likely anything up to `x` is
    fn below(&mut self, s: &Spread, x: Ref) -> R<Ref> {
        let [a, b, _] = s.p;
        match s.kind {
            Chance::Normal if b > 0.0 => {
                let (z, by) = (self.standard(s, x)?, self.number(std::f64::consts::FRAC_1_SQRT_2)?);
                let z = self.bin(Bin::Mul, z, by)?;
                let (e, half) = (self.named("erf", &[z])?, self.number(0.5)?);
                let e = self.bin(Bin::Mul, half, e)?;
                self.bin(Bin::Add, half, e)
            }
            Chance::T if a.fract() == 0.0 && (1.0..=60.0).contains(&a) && s.p[2] > 0.0 => {
                // for whole numbers it is a sum: Abramowitz and Stegun 26.7.3, 26.7.4
                let (z, n) = (self.standard(s, x)?, a as u32);
                let root = self.fact(a.sqrt())?;
                let t = self.bin(Bin::Div, z, root)?;
                let angle = self.un(Un::Arctan, t)?;
                let (sin, cos) = (self.un(Un::Sin, angle)?, self.un(Un::Cos, angle)?);
                let (square, mut term, mut sum) = (self.bin(Bin::Mul, cos, cos)?, self.number(1.0)?, self.zero);
                let odd = n % 2 == 1;
                let terms = if odd { (n - 1) / 2 } else { n / 2 };
                for k in 0..terms {
                    if k > 0 {
                        let k = k as f64;
                        let by = self.number(if odd { 2.0 * k / (2.0 * k + 1.0) } else { (2.0 * k - 1.0) / (2.0 * k) })?;
                        let next = self.bin(Bin::Mul, term, square)?;
                        term = self.bin(Bin::Mul, next, by)?;
                    }
                    sum = self.bin(Bin::Add, sum, term)?;
                }
                let mut y = self.bin(Bin::Mul, sum, sin)?;
                if odd {
                    y = self.bin(Bin::Mul, y, cos)?;
                    y = self.bin(Bin::Add, y, angle)?;
                    let by = self.number(std::f64::consts::FRAC_2_PI)?;
                    y = self.bin(Bin::Mul, y, by)?;
                }
                let half = self.number(0.5)?;
                let y = self.bin(Bin::Mul, y, half)?;
                self.bin(Bin::Add, y, half)
            }
            Chance::Uniform if a < b => {
                let (low, high, long) = (self.fact(a)?, self.fact(b)?, self.fact(b - a)?);
                let y = self.bin(Bin::Max, x, low)?;
                let y = self.bin(Bin::Min, y, high)?;
                let y = self.bin(Bin::Sub, y, low)?;
                self.bin(Bin::Div, y, long)
            }
            Chance::Binomial | Chance::Poisson | Chance::Geo => {
                let mut sum = 0.0;
                let all = Self::chances(s)?.into_iter().map(|p| { sum += p; sum }).collect();
                let k = self.un(Un::Floor, x)?;
                self.from_table(all, k, 1.0)
            }
            _ => Err(Refused),
        }
    }
    fn if_there(&mut self, x: Ref, y: Ref) -> R<Ref> {
        let (q, u) = (self.op(Op::Test(Cmp::Eq, x, x))?, self.number(f64::NAN)?);
        self.op(Op::Choose(q, y, u))
    }

    // ---------------------------------------------------------------- integrals

    fn integral(&mut self, f: usize, b: &Run, ends: &[V; 2], ty: Ty, pick: Option<&Ix>) -> R<V> {
        self.out.rough = true;
        // an end that is always beyond all numbers
        let far = |v: &V| match v { V::Known(k) if k.of.iter().any(|v| v.num().v().is_infinite()) => if k.of.len() == 1 { Ok(k.of[0].num().v().signum() as i32) } else { Err(Refused) }, _ => Ok(0) };
        let parts = if is_pair(ty) { 2 } else { 1 };
        match (far(&ends[0])?, far(&ends[1])?) {
            (0, 0) => { let (a, to) = (self.one(&ends[0])?, self.one(&ends[1])?); let y = self.area_between(f, b, [a, to], None, ty, pick)?; Ok(Self::whole_of(&y, ty)) }
            // t = a + (1 - s) / s: the far end comes to 0
            (0, side) | (side, 0) => {
                let to = far(&ends[1])? != 0;
                let a = self.one(&ends[!to as usize])?;
                let y = self.half_line(f, b, a, side, ty, pick)?;
                let y = if (side > 0) == to { Self::whole_of(&y, ty) } else { self.turned_round(y, ty)? };
                if let (V::One(r), None) = (&y, self.constant(a)) {
                    let zero = self.zero;
                    self.area_between(f, b, [zero, a], None, ty, pick)?;
                    if let Some(own) = self.out.areas.last_mut() { own.far = Some((*r, side, to)) }
                }
                Ok(y)
            }
            (-1, 1) => {
                let (zero, mut all) = (self.zero, vec![]);
                let (p, q) = (self.half_line(f, b, zero, -1, ty, pick)?, self.half_line(f, b, zero, 1, ty, pick)?);
                for k in 0..parts {
                    all.push(self.bin(Bin::Add, p[k], q[k])?);
                }
                Ok(Self::whole_of(&all, ty))
            }
            _ => Err(Refused),
        }
    }
    fn turned_round(&mut self, y: Vec<Ref>, ty: Ty) -> R<V> {
        let y = y.into_iter().map(|y| self.un(Un::Neg, y)).collect::<R<Vec<_>>>()?;
        Ok(Self::whole_of(&y, ty))
    }
    /// between `a` and the end of all numbers on one side, as an area to the right
    fn half_line(&mut self, f: usize, b: &Run, a: Ref, side: i32, ty: Ty, pick: Option<&Ix>) -> R<Vec<Ref>> {
        let one = self.number(1.0)?;
        let zero = self.zero;
        self.area_between(f, b, [zero, one], Some((a, side)), ty, pick)
    }
    fn area_between(&mut self, f: usize, b: &Run, ends: [Ref; 2], line: Option<(Ref, i32)>, ty: Ty, pick: Option<&Ix>) -> R<Vec<Ref>> {
        let parts = if is_pair(ty) { 2 } else { 1 };
        let [from, to] = ends;
        let whole = self.fresh(Op::Bin(Bin::Sub, to, from))?;
        let (mut places, mut height) = (None, None);
        let (most, half, u) = (self.number(f64::INFINITY)?, self.number(0.5)?, self.number(f64::NAN)?);
        // the area, how much the last step has changed it, and all of it counted as positive
        let mut start = vec![self.zero; parts];
        // ... and by how much that has grown
        start.extend([most, self.zero, self.zero]);
        // (a pole adds twice ln 2 with every halving, to no more than 20)
        let (settled, swells) = (self.number(SETTLED)?, self.number(0.02)?);
        let y = self.carried(Rounds::Known(&[HALVED], 0), &start, |w, level, within, held| {
            let n = w.by_round(level, within, |r| (1u64 << r) as f64)?;
            let (change, all) = (held[parts], held[parts + 1]);
            let little = w.bin(Bin::Mul, all, settled)?;
            // once at the least, and no more where it is undefined
            let go = w.op(Op::Test(Cmp::Gt, change, little))?;
            let much = w.bin(Bin::Mul, all, swells)?;
            let grows = w.op(Op::Test(Cmp::Gt, held[parts + 2], much))?;
            let go = w.op(Op::Or(go, grows))?;
            let rounds = w.op(Op::Choose(go, n, w.zero))?;
            let wide = w.bin(Bin::Div, whole, n)?;
            let reach = w.bin(Bin::Mul, wide, half)?;
            let none = vec![w.zero; parts + 1];
            let sums = w.carried(Rounds::Until(rounds), &none, |w, _, _, held| {
                let k = w.round()?;
                let k = w.bin(Bin::Add, k, half)?;
                let k = w.bin(Bin::Mul, k, wide)?;
                let middle = w.fresh(Op::Bin(Bin::Add, from, k))?;
                places = Some(middle);
                w.carried(Rounds::Known(&[RULE.len()], 0), held, |w, level, within, held| {
                    let (at, weight) = (w.by_round(level, within, |r| RULE[r].0)?, w.by_round(level, within, |r| RULE[r].1)?);
                    let at = w.bin(Bin::Mul, at, reach)?;
                    let s = w.bin(Bin::Add, middle, at)?;
                    let (t, weight) = match line {
                        None => (s, weight),
                        Some((a, side)) => {
                            let one = w.number(1.0)?;
                            let rest = w.bin(Bin::Sub, one, s)?;
                            let rest = w.bin(Bin::Div, rest, s)?;
                            let square = w.bin(Bin::Mul, s, s)?;
                            (w.bin(if side > 0 { Bin::Add } else { Bin::Sub }, a, rest)?, w.bin(Bin::Div, weight, square)?)
                        }
                    };
                    let epoch = w.renewed(f, b);
                    w.frames[f].loose += 1;
                    w.frames[f].slots[b.slot as usize] = Some(V::One(t));
                    let x = w.value(f, b.body).and_then(|x| match pick { Some(ix) => w.element(&x, ix), None => Ok(x) });
                    w.frames[f].loose -= 1;
                    w.over_with(f, b, epoch);
                    let x = w.parts(&x?, ty)?;
                    height = Some((t, x[0]));
                    let (mut next, mut size) = (vec![], w.zero);
                    for (k, x) in x.into_iter().enumerate() {
                        let x = w.bin(Bin::Mul, x, weight)?;
                        let long = w.un(Un::Abs, x)?;
                        next.push(w.bin(Bin::Add, held[k], x)?);
                        size = w.bin(Bin::Add, size, long)?;
                    }
                    next.push(w.bin(Bin::Add, held[parts], size)?);
                    Ok(next)
                })
            })?;
            let mut next = vec![];
            let mut far = w.zero;
            for k in 0..parts {
                let y = w.bin(Bin::Mul, sums[k], reach)?;
                let d = w.bin(Bin::Sub, y, held[k])?;
                let d = w.un(Un::Abs, d)?;
                far = w.bin(Bin::Add, far, d)?;
                next.push(w.op(Op::Choose(go, y, held[k]))?);
            }
            let size = w.bin(Bin::Mul, sums[parts], reach)?;
            let size = w.un(Un::Abs, size)?;
            // the first time there is nothing to compare it with
            let (one, large) = (w.number(1.0)?, w.number(1e30)?);
            let first = w.op(Op::Test(Cmp::Eq, n, one))?;
            let far = w.op(Op::Choose(first, large, far))?;
            let grown = w.bin(Bin::Sub, size, all)?;
            let grown = w.un(Un::Abs, grown)?;
            next.extend([w.op(Op::Choose(go, far, change))?, w.op(Op::Choose(go, size, all))?, w.op(Op::Choose(go, grown, held[parts + 2]))?]);
            Ok(next)
        })?;
        // what grows on and on has no area, also where both sides of a pole happen to cancel out
        let rough = self.number(1e-2)?;
        let much = self.bin(Bin::Mul, y[parts + 1], rough)?;
        let fine = self.op(Op::Test(Cmp::Le, y[parts], much))?;
        let much = self.bin(Bin::Mul, y[parts + 1], swells)?;
        let calm = self.op(Op::Test(Cmp::Le, y[parts + 2], much))?;
        let fine = self.op(Op::And(fine, calm))?;
        let there = self.op(Op::Test(Cmp::Eq, whole, whole))?;
        let fine = self.op(Op::And(fine, there))?;
        if let (1, None, Some(middle), Some(height)) = (parts, line, places, height) {
            let out = self.fresh(Op::Choose(fine, y[0], u))?;
            self.out.areas.push(Between { whole, middle, out, height, far: None });
            return Ok(vec![out]);
        }
        y[..parts].iter().map(|y| self.op(Op::Choose(fine, *y, u))).collect()
    }

    // ---------------------------------------------------------------- complex numbers, as complex.rs has them

    pub(super) fn complex(&mut self, name: &str, z: &[(Ref, Ref)]) -> R<V> {
        let y = match (name, z) {
            ("arg", [a]) => return Ok(V::One(self.bin(Bin::Arctan2, a.1, a.0)?)),
            (" zlog2", [a, b]) => { let (a, b) = (self.z_ln(*a)?, self.z_ln(*b)?); self.z_div(a, b)? }
            (" zround2", [a, p]) => {
                let (ten, places) = (self.number(10.0)?, self.un(Un::Round, p.0)?);
                let by = self.op(Op::Power(ten, places, Root::Even))?;
                let mut one = |x: Ref| { let x = self.bin(Bin::Mul, x, by)?; let x = self.un(Un::Round, x)?; self.bin(Bin::Div, x, by) };
                (one(a.0)?, one(a.1)?)
            }
            (name, [a]) => self.z_of(name, *a)?,
            _ => return Err(Refused),
        };
        Ok(V::Pair(y.0, y.1))
    }
    fn z_neg(&mut self, a: (Ref, Ref)) -> R<(Ref, Ref)> {
        Ok((self.un(Un::Neg, a.0)?, if a.1 == self.zero { a.1 } else { self.un(Un::Neg, a.1)? }))
    }
    fn z_add(&mut self, a: (Ref, Ref), b: (Ref, Ref)) -> R<(Ref, Ref)> {
        Ok((self.bin(Bin::Add, a.0, b.0)?, self.bin(Bin::Add, a.1, b.1)?))
    }
    fn z_sub(&mut self, a: (Ref, Ref), b: (Ref, Ref)) -> R<(Ref, Ref)> {
        Ok((self.bin(Bin::Sub, a.0, b.0)?, self.bin(Bin::Sub, a.1, b.1)?))
    }
    fn z_of(&mut self, name: &str, a: (Ref, Ref)) -> R<(Ref, Ref)> {
        let one = (self.number(1.0)?, self.zero);
        let quarter = (self.number(std::f64::consts::FRAC_PI_2)?, self.zero);
        // a number without another part stays one
        if a.1 == self.zero {
            let real = match name { " zsin" => Some(Un::Sin), " zcos" => Some(Un::Cos), " ztan" => Some(Un::Tan), " zsinh" => Some(Un::Sinh), " zcosh" => Some(Un::Cosh), " ztanh" => Some(Un::Tanh), _ => None };
            if let Some(op) = real {
                return Ok((self.un(op, a.0)?, a.1));
            }
        }
        // f(i a) and f(i a) / i
        let turned = |w: &mut Self, a: (Ref, Ref)| -> R<(Ref, Ref)> { Ok((w.un(Un::Neg, a.1)?, a.0)) };
        let back = |w: &mut Self, a: (Ref, Ref)| -> R<(Ref, Ref)> { Ok((a.1, w.un(Un::Neg, a.0)?)) };
        Ok(match name {
            " zsin" | " zcos" => {
                let (s, c) = (self.un(Un::Sin, a.0)?, self.un(Un::Cos, a.0)?);
                let (sh, ch) = (self.un(Un::Sinh, a.1)?, self.un(Un::Cosh, a.1)?);
                if name == " zsin" { (self.bin(Bin::Mul, s, ch)?, self.bin(Bin::Mul, c, sh)?) } else { let m = self.un(Un::Neg, s)?; (self.bin(Bin::Mul, c, ch)?, self.bin(Bin::Mul, m, sh)?) }
            }
            " ztan" => {
                // (sin 2x + i sinh 2y) / (cos 2x + cosh 2y); far from the real line it is i or -i
                let two = self.number(2.0)?;
                let (x, y) = (self.bin(Bin::Mul, two, a.0)?, self.bin(Bin::Mul, two, a.1)?);
                let (s, c, sh, ch) = (self.un(Un::Sin, x)?, self.un(Un::Cos, x)?, self.un(Un::Sinh, y)?, self.un(Un::Cosh, y)?);
                let by = self.bin(Bin::Add, c, ch)?;
                let (p, q) = (self.bin(Bin::Div, s, by)?, self.bin(Bin::Div, sh, by)?);
                let (size, most, side) = (self.un(Un::Abs, a.1)?, self.number(20.0)?, self.un(Un::Sign, a.1)?);
                let far = self.op(Op::Test(Cmp::Gt, size, most))?;
                (self.op(Op::Choose(far, self.zero, p))?, self.op(Op::Choose(far, side, q))?)
            }
            " zcot" => { let y = self.z_of(" ztan", a)?; self.z_div(one, y)? }
            " zsec" => { let y = self.z_of(" zcos", a)?; self.z_div(one, y)? }
            " zcsc" => { let y = self.z_of(" zsin", a)?; self.z_div(one, y)? }
            " zsinh" => { let y = turned(self, a)?; let y = self.z_of(" zsin", y)?; back(self, y)? }
            " zcosh" => { let y = turned(self, a)?; self.z_of(" zcos", y)? }
            " ztanh" => { let y = turned(self, a)?; let y = self.z_of(" ztan", y)?; back(self, y)? }
            " zcoth" => { let y = self.z_of(" ztanh", a)?; self.z_div(one, y)? }
            " zsech" => { let y = self.z_of(" zcosh", a)?; self.z_div(one, y)? }
            " zcsch" => { let y = self.z_of(" zsinh", a)?; self.z_div(one, y)? }
            " zsqrt" => {
                let (long, x) = (self.op(Op::Long(a.0, a.1))?, self.un(Un::Abs, a.0)?);
                let (sum, two) = (self.bin(Bin::Add, long, x)?, self.number(2.0)?);
                let half = self.bin(Bin::Div, sum, two)?;
                let r = self.un(Un::Sqrt, half)?;
                let (up, twice) = (self.un(Un::Abs, a.1)?, self.bin(Bin::Mul, two, r)?);
                let other = self.bin(Bin::Div, up, twice)?;
                let nothing = self.op(Op::Test(Cmp::Eq, r, self.zero))?;
                let other = self.op(Op::Choose(nothing, self.zero, other))?;
                let right = self.op(Op::Test(Cmp::Ge, a.0, self.zero))?;
                let (x, y) = (self.op(Op::Choose(right, r, other))?, self.op(Op::Choose(right, other, r))?);
                let (low, m) = (self.op(Op::Test(Cmp::Lt, a.1, self.zero))?, self.un(Un::Neg, y)?);
                (x, self.op(Op::Choose(low, m, y))?)
            }
            " zlog" => { let l = self.z_ln(a)?; let by = self.number(std::f64::consts::LN_10)?; (self.bin(Bin::Div, l.0, by)?, self.bin(Bin::Div, l.1, by)?) }
            " zarcsin" => {
                let square = self.z_mul(a, a)?;
                let rest = self.z_sub(one, square)?;
                let (root, t) = (self.z_of(" zsqrt", rest)?, turned(self, a)?);
                let sum = self.z_add(t, root)?;
                let l = self.z_ln(sum)?;
                back(self, l)?
            }
            " zarccos" => { let y = self.z_of(" zarcsin", a)?; self.z_sub(quarter, y)? }
            " zarctan" => {
                let t = turned(self, a)?;
                let (p, q) = (self.z_sub(one, t)?, self.z_add(one, t)?);
                let (p, q) = (self.z_ln(p)?, self.z_ln(q)?);
                let d = self.z_sub(p, q)?;
                let (half, minus) = (self.number(0.5)?, self.number(-0.5)?);
                (self.bin(Bin::Mul, d.1, minus)?, self.bin(Bin::Mul, d.0, half)?)
            }
            " zarccot" => { let y = self.z_of(" zarctan", a)?; self.z_sub(quarter, y)? }
            " zarcsinh" => {
                let square = self.z_mul(a, a)?;
                let more = self.z_add(square, one)?;
                let root = self.z_of(" zsqrt", more)?;
                let sum = self.z_add(a, root)?;
                self.z_ln(sum)?
            }
            " zarccosh" => {
                let (p, q) = (self.z_add(a, one)?, self.z_sub(a, one)?);
                let (p, q) = (self.z_of(" zsqrt", p)?, self.z_of(" zsqrt", q)?);
                let m = self.z_mul(p, q)?;
                let sum = self.z_add(a, m)?;
                self.z_ln(sum)?
            }
            " zarctanh" => {
                let (p, q) = (self.z_add(one, a)?, self.z_sub(one, a)?);
                let (p, q) = (self.z_ln(p)?, self.z_ln(q)?);
                let (d, half) = (self.z_sub(p, q)?, self.number(0.5)?);
                (self.bin(Bin::Mul, d.0, half)?, self.bin(Bin::Mul, d.1, half)?)
            }
            " zarcsec" | " zarccsc" | " zarcsech" | " zarccsch" | " zarccoth" => {
                let y = self.z_div(one, a)?;
                self.z_of(match name { " zarcsec" => " zarccos", " zarccsc" => " zarcsin", " zarcsech" => " zarccosh", " zarccsch" => " zarcsinh", _ => " zarctanh" }, y)?
            }
            " zsign" => {
                let long = self.op(Op::Long(a.0, a.1))?;
                let nothing = self.op(Op::Test(Cmp::Eq, long, self.zero))?;
                let (x, y) = (self.bin(Bin::Div, a.0, long)?, self.bin(Bin::Div, a.1, long)?);
                (self.op(Op::Choose(nothing, self.zero, x))?, self.op(Op::Choose(nothing, self.zero, y))?)
            }
            " zfloor" => {
                let low = (self.un(Un::Floor, a.0)?, self.un(Un::Floor, a.1)?);
                let (x, y) = (self.bin(Bin::Sub, a.0, low.0)?, self.bin(Bin::Sub, a.1, low.1)?);
                let sum = self.bin(Bin::Add, x, y)?;
                let (few, wide) = (self.op(Op::Test(Cmp::Lt, sum, one.0))?, self.op(Op::Test(Cmp::Ge, x, y))?);
                let next = (self.bin(Bin::Add, low.0, one.0)?, self.bin(Bin::Add, low.1, one.0)?);
                let (p, q) = (self.op(Op::Choose(wide, next.0, low.0))?, self.op(Op::Choose(wide, low.1, next.1))?);
                (self.op(Op::Choose(few, low.0, p))?, self.op(Op::Choose(few, low.1, q))?)
            }
            " zceil" => { let y = self.z_neg(a)?; let y = self.z_of(" zfloor", y)?; self.z_neg(y)? }
            " zround" => (self.un(Un::Round, a.0)?, self.un(Un::Round, a.1)?),
            _ => return Err(Refused),
        })
    }
}
