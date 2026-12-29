//! Sequences: functions that call themselves with n-1, n-2 ... and begin at given numbers, {n=0:1,n f(n-1)}. Desmos counts them up from
//! where they begin, so they may be as long as they like; all other functions end at 10,000 calls one inside the other.
use crate::graph::Graph;
use crate::parse::{Ast, Cmp, Name, Op};
use crate::value::Val;

/// n may be so far from the beginning (Desmos has no end here, but takes a while)
const FARTHEST: f64 = 1e7;
/// so many values are kept, for the next call
const KEPT: usize = 1 << 20;

/// a number that is written there, or has a name
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Known {
    Is(f64),
    Called(Name),
}
/// how a sequence is written
#[derive(Clone, PartialEq, Debug)]
pub struct Climb {
    /// which argument counts
    pub place: usize,
    pub starts: Vec<Known>,
    pub steps: Vec<Known>,
}
/// a sequence as far as it is worked out
pub struct Climbed {
    code: u32,
    /// for what: the round, and all arguments (the counting one doesn't matter)
    reader: u64,
    args: Vec<Val>,
    first: f64,
    values: Vec<Val>,
    /// its own formula is being worked out: what it asks for is in `values`
    works: bool,
}

struct Look<'a> {
    f: Name,
    params: &'a [Name],
    /// the calls of itself, and how many of them are what the function gives, with nothing done to it
    calls: usize,
    last: usize,
}
impl Look<'_> {
    fn is_own(&self, a: &Ast) -> bool {
        matches!(a, Ast::Call(g, _) if *g == self.f)
    }
    fn count(&self, a: &Ast) -> usize {
        let mut n = 0;
        a.walk(&mut |a| n += self.is_own(a) as usize);
        n
    }
    fn ends(&mut self, a: &Ast) {
        match a {
            Ast::When(cases, other) => cases.iter().filter_map(|c| c.1.as_ref()).chain(other.as_deref()).for_each(|a| self.ends(a)),
            Ast::Group(l) if l.len() == 1 => self.ends(&l[0]),
            a => self.last += self.is_own(a) as usize,
        }
    }
    fn known(&self, a: &Ast) -> Option<Known> {
        match a {
            Ast::Num(n) => Some(Known::Is(n.v())),
            Ast::Neg(a) => match **a { Ast::Num(n) => Some(Known::Is(-n.v())), _ => None },
            Ast::Name(n) if !self.params.contains(n) => Some(Known::Called(*n)),
            _ => None,
        }
    }
    /// n=0
    fn start(&self, a: &Ast) -> Option<(Name, Known)> {
        let Ast::Compare(l, how) = a else { return None };
        if how[..] != [Cmp::Eq] {
            return None;
        }
        match (&l[0], &l[1]) {
            (Ast::Name(p), k) | (k, Ast::Name(p)) if self.params.contains(p) => Some((*p, self.known(k)?)),
            _ => None,
        }
    }
    /// does every branch hold a call of itself?
    fn everywhere(&self, a: &Ast) -> bool {
        match a {
            Ast::When(cases, other) => cases.iter().all(|(when, then)| self.count(when) == 0 && then.as_ref().is_some_and(|a| self.everywhere(a))) && other.as_ref().is_some_and(|a| self.everywhere(a)),
            a => self.count(a) > 0,
        }
    }
    fn climb(&self, a: &Ast) -> Option<Climb> {
        let Ast::When(cases, Some(other)) = a else { return None };
        let own: Vec<(Name, Known)> = cases.iter().map_while(|c| self.start(&c.0)).collect();
        let n = own.first()?.0;
        let len = own.iter().take_while(|s| s.0 == n).count();
        if cases[..len].iter().any(|c| c.1.as_ref().is_none_or(|a| self.count(a) > 0)) {
            return None;
        }
        let rest = if len == cases.len() { (**other).clone() } else { Ast::When(cases[len..].to_vec(), Some(other.clone())) };
        if !self.everywhere(&rest) {
            return None;
        }
        let place = self.params.iter().position(|p| *p == n)?;
        let mut steps = Some(vec![]);
        rest.walk(&mut |a| {
            let Ast::Call(g, args) = a else { return };
            if *g != self.f {
                return;
            }
            let step = match args.get(place) {
                Some(Ast::Op(Op::Sub, a, k)) if matches!(**a, Ast::Name(p) if p == n) => self.known(k),
                _ => None,
            };
            let same = args.len() == self.params.len() && args.iter().zip(self.params).enumerate().all(|(i, (a, p))| i == place || matches!(a, Ast::Name(q) if q == p));
            match (&mut steps, step.filter(|_| same)) {
                (Some(l), Some(k)) => if !l.contains(&k) { l.push(k) },
                (s, _) => *s = None,
            }
        });
        Some(Climb { place, starts: own[..len].iter().map(|s| s.1).collect(), steps: steps? })
    }
}

/// How f calls itself: is a call of itself always the last thing it does, and is it a sequence?
pub fn way_of(g: &mut Graph, f: Name, params: &[Name], a: &Ast) -> (bool, Option<Climb>) {
    // through others: neither
    let mut others = vec![];
    a.walk(&mut |a| if let Ast::Call(h, _) = a { if *h != f && !others.contains(h) { others.push(*h) } });
    if others.into_iter().any(|h| g.hangs_on(h, f)) {
        return (false, None);
    }
    let mut look = Look { f, params, calls: 0, last: 0 };
    look.calls = look.count(a);
    look.ends(a);
    if look.calls == 0 || look.last == look.calls {
        return (look.calls > 0, None);
    }
    // names in it that a loop or a `with` gives another meaning
    let mut bound = false;
    a.walk(&mut |a| bound |= matches!(a, Ast::With(..) | Ast::For(..) | Ast::Big(..) | Ast::Along(..)));
    (false, if bound { None } else { look.climb(a) })
}

impl Graph {
    /// What the sequence that is being worked out gave before. (Its other arguments are the same.)
    pub fn climbed_before(&mut self, code: u32, n: f64) -> Option<Val> {
        let c = self.climbed.as_ref().filter(|c| c.works && c.code == code)?;
        let i = n - c.first;
        (i >= 0.0 && i.fract() == 0.0).then(|| c.values.get(i as usize).cloned()).flatten()
    }
    /// The value of a sequence too long to call itself; None: it isn't one here.
    pub fn climb(&mut self, code: u32, args: Vec<Val>) -> Option<Val> {
        let of = self.codes[code as usize].clone();
        let way = of.climb.as_ref()?;
        let Val::Num(n) = args[way.place] else { return None };
        let n = n.v();
        if !n.is_finite() {
            return None;
        }
        let mut now = |k: &Known| match *k {
            Known::Is(v) => Some(v),
            Known::Called(d) => self.number_of(d),
        };
        let mut starts = way.starts.iter().map(&mut now).collect::<Option<Vec<f64>>>()?;
        let steps = way.steps.iter().map(&mut now).collect::<Option<Vec<f64>>>()?;
        starts.sort_by(f64::total_cmp);
        starts.dedup();
        let reach = steps.iter().copied().fold(0.0, f64::max);
        let first = starts[0];
        let far = n - first;
        if far.fract() != 0.0 || !(crate::run::DEEPEST as f64 - 1.0..=FARTHEST).contains(&far)
            || starts.windows(2).any(|w| w[1] - w[0] != 1.0) || (starts.len() as f64) < reach || steps.iter().any(|s| *s < 1.0 || s.fract() != 0.0) {
            return None;
        }
        let (c, outer) = match self.climbed.take() {
            Some(b) if !b.works && b.code == code && b.reader == self.reader && b.first <= n && b.args.iter().zip(&args).enumerate().all(|(i, (a, b))| i == way.place || a == b) => (b, None),
            b => (Climbed { code, reader: self.reader, args, first, values: vec![], works: false }, b.filter(|b| b.works)),
        };
        let (c, v) = self.climb_on(code, &of, way.place, reach, n, c).unzip();
        self.climbed = outer.or(c);
        Some(v.unwrap_or_else(|| Val::undefined(of.tys[of.root as usize])))
    }
    /// goes on from what is there up to n; None: too deep in something else
    fn climb_on(&mut self, code: u32, of: &std::rc::Rc<crate::code::Code>, place: usize, reach: f64, n: f64, mut c: Climbed) -> Option<(Climbed, Val)> {
        let draws = self.draws;
        let calls = (self.depth, self.too_deep, self.around, self.waits.take());
        let mut fine = true;
        while fine && c.first + (c.values.len() as f64) <= n {
            if c.values.len() >= KEPT + reach as usize {
                c.values.drain(..KEPT / 2);
                c.first += (KEPT / 2) as f64;
            }
            let mut args = c.args.clone();
            args[place] = Val::Num(crate::print::literal_or_float(c.first + c.values.len() as f64));
            c.works = true;
            self.climbed = Some(c);
            (self.depth, self.too_deep, self.around) = (1, false, 0);
            let v = self.of_itself(of, args);
            fine = !self.too_deep && self.waits.take().is_none();
            c = self.climbed.take().filter(|c| c.works && c.code == code)?;
            c.values.push(v);
        }
        (self.depth, self.too_deep, self.around, self.waits) = calls;
        if !fine {
            return None;
        }
        c.works = false;
        let v = c.values[(n - c.first) as usize].clone();
        // by chance it would be another one the next time
        if self.draws != draws {
            c.reader = u64::MAX;
        }
        Some((c, v))
    }
}
