//! Distributions, matrices, tests: the kinds that only a few functions make and read (value.rs, `Thing`).
use crate::extra as x;
use crate::num::{float, int, Num, ONE, ZERO};
use crate::value::{Data, Fact, Point, Thing, Ty, Val};
use std::borrow::Cow;
use std::rc::Rc;

type Text = Cow<'static, str>;

// ---------------------------------------------------------------- distributions

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chance {
    Normal,
    T,
    Chi,
    Uniform,
    Binomial,
    Poisson,
    Geo,
    Discrete,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spread {
    pub kind: Chance,
    /// its parameters, in the order they are written
    pub p: [f64; 3],
    /// discretedist: the values in order, each with its share
    pub table: Rc<Vec<(f64, f64)>>,
    /// and all weights together; NAN if one of them is no whole number
    pub weights: f64,
    /// it was given with a width below zero: what is drawn lies on the other side
    turned: bool,
}

impl Spread {
    pub fn new(kind: Chance, p: [f64; 3]) -> Spread {
        let mut p = p;
        let turned = kind == Chance::Normal && p[1] < 0.0;
        // a width below zero counts as its size
        if let Chance::Normal | Chance::T = kind {
            let k = if kind == Chance::Normal { 1 } else { 2 };
            p[k] = p[k].abs();
        }
        Spread { kind, p, table: Rc::default(), weights: f64::NAN, turned }
    }
    pub fn of_table(values: &[f64], weights: Option<&[f64]>) -> Spread {
        let mut table: Vec<(f64, f64)> = vec![];
        for (i, &v) in values.iter().enumerate() {
            let w = weights.map_or(1.0, |w| w[i]);
            match table.iter_mut().find(|t| t.0 == v) {
                Some(t) => t.1 += w,
                None => table.push((v, w)),
            }
        }
        let all: f64 = table.iter().map(|t| t.1).sum();
        table.iter_mut().for_each(|t| t.1 /= all);
        table.sort_by(|a, b| a.0.is_nan().cmp(&b.0.is_nan()).then(a.0.total_cmp(&b.0)));
        Spread { kind: Chance::Discrete, p: [0.0; 3], table: Rc::new(table), weights: if weights.is_some_and(|w| w.iter().any(|w| w.fract() != 0.0)) { f64::NAN } else { all }, turned: false }
    }
    /// the range that is chosen as long as nobody writes one
    pub fn usual_range(&self) -> [f64; 2] {
        match self.kind {
            Chance::Normal => [self.p[0] - self.p[1], self.p[0] + self.p[1]],
            Chance::T => [self.p[1] - self.p[2], self.p[1] + self.p[2]],
            _ if !self.is_defined() => [0.0, 1.0],
            _ => [self.inverse(0.25), self.inverse(0.75)],
        }
    }
    /// takes single values only
    pub fn single(&self) -> bool {
        matches!(self.kind, Chance::Binomial | Chance::Poisson | Chance::Geo | Chance::Discrete)
    }
    pub fn is_defined(&self) -> bool {
        let [a, b, c] = self.p;
        match self.kind {
            Chance::Normal => a.is_finite() && b.is_finite(),
            Chance::T => a > 0.0 && b.is_finite() && c.is_finite(),
            Chance::Chi => a > 0.0,
            Chance::Uniform => a <= b,
            Chance::Binomial => a.is_finite() && !b.is_nan(),
            Chance::Poisson => a >= 0.0 && a.is_finite(),
            Chance::Geo => a > 0.0,
            Chance::Discrete => self.table.iter().all(|t| !t.0.is_nan() && !t.1.is_nan()),
        }
    }
    pub fn pdf(&self, v: f64) -> f64 {
        let [a, b, c] = self.p;
        if v.is_nan() || !self.is_defined() {
            return f64::NAN;
        }
        match self.kind {
            Chance::Normal => {
                let z = (v - a) / b;
                1.0 / (b * (2.0 * std::f64::consts::PI).sqrt()) * crate::js::exp(-z * z / 2.0)
            }
            Chance::T => x::student_density((v - b) / c, a) / c,
            Chance::Chi => x::squares_density(v, a),
            Chance::Uniform => if a == b { f64::NAN } else if (a..=b).contains(&v) { 1.0 / (b - a) } else { 0.0 },
            Chance::Binomial => x::binomial(x::nearest(v), a.round().max(0.0), b.clamp(0.0, 1.0)),
            Chance::Poisson if a == 0.0 => (x::nearest(v) == 0.0) as u8 as f64,
            Chance::Poisson => x::poisson(x::nearest(v), a),
            Chance::Geo => { let k = x::nearest(v); let a = a.min(1.0); if k < 1.0 { 0.0 } else { a * (1.0 - a).powf(k - 1.0) } }
            Chance::Discrete => self.table.iter().find(|t| t.0 == v).map_or(0.0, |t| t.1),
        }
    }
    /// the chance of a value between these two, both counted in
    pub fn between(&self, from: f64, to: f64) -> f64 {
        let [a, b, c] = self.p;
        if from.is_nan() || to.is_nan() || !self.is_defined() {
            return f64::NAN;
        }
        let (from, to) = x::order(from, to);
        match self.kind {
            Chance::Normal if b == 0.0 => (from <= a && a <= to) as u8 as f64,
            Chance::Normal => x::slice((from - a) / b, (to - a) / b, x::normal),
            Chance::T => x::slice((from - b) / c, (to - b) / c, |z| x::student(z, a)),
            Chance::Chi => x::squares(to, a) - x::squares(from, a),
            Chance::Uniform if a == b => (from <= a && a <= to) as u8 as f64,
            Chance::Uniform => (to.clamp(a, b) - from.clamp(a, b)) / (b - a),
            Chance::Binomial => { let (n, p) = (a.round().max(0.0), b.clamp(0.0, 1.0)); x::add_up(from.max(0.0), to.min(n), |k| x::binomial(k, n, p)) }
            Chance::Poisson if to == f64::INFINITY => 1.0 - x::add_up(0.0, from.ceil() - 1.0, |k| x::poisson(k, a)),
            Chance::Poisson => x::add_up(from.max(0.0), to, |k| x::poisson(k, a)),
            Chance::Geo if a > 1.0 => (from <= 1.0 && 1.0 <= to) as u8 as f64,
            Chance::Geo => (1.0 - a).powf(from.ceil().max(1.0) - 1.0) - (1.0 - a).powf(to.floor().max(0.0)),
            Chance::Discrete => self.table.iter().filter(|t| (from..=to).contains(&t.0)).map(|t| t.1).sum(),
        }
    }
    pub fn cdf(&self, v: f64) -> f64 {
        self.between(f64::NEG_INFINITY, v)
    }
    /// by chance, as Desmos does it
    pub fn drawn(&self, dice: &mut crate::chance::Dice) -> f64 {
        let [a, b, c] = self.p;
        match self.kind {
            Chance::Normal => a + if self.turned { -b } else { b } * dice.normal(),
            Chance::T => b + c * dice.student(a),
            // (these need not make sense)
            Chance::Uniform => a + dice.number() * (b - a),
            Chance::Binomial if self.is_defined() => Spread { p: [a, b.clamp(0.0, 1.0), c], ..self.clone() }.inverse(dice.number()),
            _ => self.inverse(dice.number()),
        }
    }
    pub fn inverse(&self, q: f64) -> f64 {
        let [a, b, c] = self.p;
        if !(0.0..=1.0).contains(&q) || !self.is_defined() && self.kind != Chance::Discrete {
            return f64::NAN;
        }
        match self.kind {
            Chance::Normal => a + b * x::solve(q, f64::NEG_INFINITY, x::normal),
            Chance::T => b + c * x::solve(q, f64::NEG_INFINITY, |z| x::student(z, a)),
            Chance::Chi => x::solve(q, 0.0, |z| x::squares(z, a)),
            Chance::Uniform if a == b => f64::NAN,
            Chance::Uniform => a + q * (b - a),
            Chance::Binomial if !(0.0..=1.0).contains(&b) => f64::NAN,
            Chance::Binomial => x::first(q, 0.0, a.round(), |k| x::binomial(k, a.round(), b)),
            Chance::Poisson => x::first(q, 0.0, f64::INFINITY, |k| x::poisson(k, a)),
            Chance::Geo => if q == 1.0 { f64::INFINITY } else { ((1.0 - q).ln() / (1.0 - a).ln()).ceil().max(1.0) },
            Chance::Discrete => {
                let mut s = 0.0;
                self.table.iter().find(|t| { s += t.1; s >= q - 1e-15 }).or(self.table.last()).map_or(f64::NAN, |t| t.0)
            }
        }
    }
    pub fn mean(&self) -> f64 {
        let [a, b, _] = self.p;
        match self.kind {
            Chance::Normal | Chance::Chi | Chance::Poisson => a,
            Chance::T => b, // Desmos says so also for one degree of freedom
            Chance::Uniform => (a + b) / 2.0,
            Chance::Binomial => a.round() * b,
            Chance::Geo => 1.0 / a,
            Chance::Discrete => self.table.iter().map(|t| t.0 * t.1).sum(),
        }
    }
    pub fn var(&self) -> f64 {
        let [a, b, c] = self.p;
        match self.kind {
            Chance::Normal => b * b,
            Chance::T => if a > 2.0 { c * c * a / (a - 2.0) } else if a > 1.0 { f64::INFINITY } else { f64::NAN },
            Chance::Chi => 2.0 * a,
            Chance::Uniform => (b - a) * (b - a) / 12.0,
            Chance::Binomial => a.round() * b * (1.0 - b),
            Chance::Poisson => a,
            Chance::Geo => (1.0 - a) / (a * a),
            Chance::Discrete => {
                let m = self.mean();
                self.table.iter().map(|t| (t.0 - m) * (t.0 - m) * t.1).sum()
            }
        }
    }
    pub fn median(&self) -> f64 {
        match self.kind {
            Chance::Normal => self.p[0],
            Chance::T => self.p[1],
            Chance::Uniform => (self.p[0] + self.p[1]) / 2.0,
            _ => self.inverse(0.5),
        }
    }
}

pub fn spread(kind: Chance, p: [f64; 3]) -> Val {
    Val::Thing(Rc::new(Data::Spread(Spread::new(kind, p))))
}
pub fn spread_in(v: &Val) -> Option<&Spread> {
    match v {
        Val::Thing(d) => match &**d { Data::Spread(s) => Some(s), _ => None },
        _ => None,
    }
}

// ---------------------------------------------------------------- facts

pub fn facts(kind: Thing, l: &[f64]) -> Val {
    Val::Thing(Rc::new(Data::Facts(kind, l.iter().map(|&a| Fact::One(float(a))).collect())))
}
pub fn angle(degrees: Num) -> Val {
    Val::Thing(Rc::new(Data::Facts(Thing::Angle, vec![Fact::One(degrees)])))
}
pub fn degrees(v: &Val) -> Num {
    if let Val::Thing(d) = v { d.fact(0) } else { crate::num::NAN }
}

// ---------------------------------------------------------------- tests

/// which functions a kind answers to
pub fn tells(name: &str, t: Thing) -> bool {
    use Thing::*;
    match name {
        "score" => !matches!(t, Interval | Angle | Matrix | Spread | Complex | Tone | Space),
        "p" => tells("score", t),
        "pleft" | "pright" => tells("score", t) && !matches!(t, Fit | Independence),
        "dof" => matches!(t, MeanT | MeansT | SlopeT | TTest | Fit | Independence),
        "estimate" | "stderr" | "null" | "conf" => matches!(t, MeanT | MeansT | SlopeT | MeanZ | MeansZ | PartZ | PartsZ),
        "lower" | "upper" => t == Interval,
        _ => false,
    }
}

/// what is known of samples: the estimate, its standard error, the degrees of freedom (none: the normal curve)
struct Sampled {
    kind: Thing,
    n: Vec<f64>,
}
impl Sampled {
    fn of(v: &Val) -> Sampled {
        let Val::Thing(d) = v else { return Sampled { kind: Thing::Interval, n: vec![] } };
        let Data::Facts(kind, f) = &**d else { return Sampled { kind: Thing::Interval, n: vec![] } };
        Sampled { kind: *kind, n: f.iter().map(|f| if let Fact::One(n) = f { n.v() } else { f64::NAN }).collect() }
    }
    fn estimate(&self) -> f64 {
        let n = &self.n;
        match self.kind {
            Thing::MeanT | Thing::MeanZ => n[1],
            Thing::MeansT | Thing::MeansZ => n[1] - n[4],
            Thing::PartZ => n[0] / n[1],
            Thing::PartsZ => n[0] / n[1] - n[2] / n[3],
            _ => n[0],
        }
    }
    fn error(&self) -> f64 {
        let n = &self.n;
        let part = |a: f64, b: f64| a / b * (1.0 - a / b) / b;
        match self.kind {
            Thing::MeanT | Thing::MeanZ => n[2] / n[0].sqrt(),
            Thing::MeansT | Thing::MeansZ => (n[2] * n[2] / n[0] + n[5] * n[5] / n[3]).sqrt(),
            Thing::PartZ => part(n[0], n[1]).sqrt(),
            Thing::PartsZ => (part(n[0], n[1]) + part(n[2], n[3])).sqrt(),
            _ => n[1],
        }
    }
    fn dof(&self) -> Option<f64> {
        match self.kind {
            Thing::MeanT => Some(self.n[3]),
            Thing::MeansT => Some(self.n[6]),
            Thing::SlopeT => Some(self.n[2]),
            _ => None,
        }
    }
    fn below(&self, z: f64) -> f64 {
        self.dof().map_or_else(|| x::normal(z), |n| if z.is_nan() { z } else { x::student(z, n) })
    }
    /// against a value it should have: [p, score, that value, chance below, chance above, degrees of freedom]
    fn against(&self, null: Option<f64>) -> Vec<f64> {
        let null = null.unwrap_or(if self.kind == Thing::PartZ { 0.5 } else { 0.0 });
        let n = &self.n;
        let error = match self.kind {
            // as large as it would be if that value were right
            Thing::PartZ => (null * (1.0 - null) / n[1]).sqrt(),
            Thing::PartsZ if null == 0.0 => {
                let all = (n[0] + n[2]) / (n[1] + n[3]);
                (all * (1.0 - all) * (1.0 / n[1] + 1.0 / n[3])).sqrt()
            }
            _ => self.error(),
        };
        let score = (self.estimate() - null) / error;
        let (left, right) = (self.below(score), self.below(-score));
        let mut y = vec![2.0 * left.min(right), score, null, left, right];
        if left.is_nan() {
            y[0] = left;
        }
        y.extend(self.dof());
        y
    }
}

/// one fact of a test: `T.score`, `T.p` ...
pub fn ask(name: &str, v: &Val) -> f64 {
    let s = Sampled::of(v);
    let done = match s.kind {
        _ if s.n.is_empty() => return f64::NAN,
        Thing::TTest | Thing::ZTest => s.n.clone(),
        Thing::Fit | Thing::Independence => vec![s.n[0], s.n[1], f64::NAN, f64::NAN, f64::NAN, s.n[2]],
        Thing::Interval => return s.n[if name == "lower" { 0 } else { 1 }],
        _ => match name {
            "estimate" => return s.estimate(),
            "stderr" => return s.error(),
            _ => s.against(None),
        },
    };
    let at = match name { "p" => 0, "score" => 1, "pleft" => 3, "pright" => 4, _ => 5 };
    done.get(at).copied().unwrap_or(f64::NAN)
}
pub fn null(v: &Val, value: f64) -> Val {
    let s = Sampled::of(v);
    if s.n.is_empty() {
        return Val::Thing(Rc::new(Data::None));
    }
    facts(if s.dof().is_some() { Thing::TTest } else { Thing::ZTest }, &s.against(Some(value)))
}
pub fn conf(v: &Val, level: f64) -> Result<Val, Text> {
    let s = Sampled::of(v);
    if s.n.is_empty() {
        return Ok(Val::Thing(Rc::new(Data::None)));
    }
    if !(0.0..=1.0).contains(&level) {
        return Err("Sorry, I don't understand this.".into());
    }
    let (e, error) = (s.estimate(), s.error());
    let wide = Spread::new(if s.dof().is_some() { Chance::T } else { Chance::Normal }, if let Some(n) = s.dof() { [n, 0.0, 1.0] } else { [0.0, 1.0, 0.0] }).inverse((1.0 + level) / 2.0) * error;
    Ok(facts(Thing::Interval, &[e - wide, e + wide, error, s.dof().unwrap_or(f64::NAN)]))
}

fn middle(l: &[f64]) -> (f64, f64, f64) {
    let n = l.len() as f64;
    let m = l.iter().sum::<f64>() / n;
    (n, m, (l.iter().map(|a| (a - m) * (a - m)).sum::<f64>() / (n - 1.0)).sqrt())
}
const FEW: &str = "Sample for 'ttest' must have at least 2 observations.";
pub fn mean_t(n: f64, m: f64, s: f64) -> Result<Val, Text> {
    if n < 2.0 { Err(FEW.into()) } else { Ok(facts(Thing::MeanT, &[n, m, s, n - 1.0])) }
}
pub fn mean_t_of(l: &[f64]) -> Result<Val, Text> {
    if l.len() < 2 {
        return Err(FEW.into());
    }
    let (n, m, s) = middle(l);
    mean_t(n, m, s)
}
pub fn means_t(p: [f64; 6]) -> Result<Val, Text> {
    let [n, _, s, k, _, t] = p;
    if n < 2.0 || k < 2.0 {
        return Err(FEW.into());
    }
    // Welch
    let (a, b) = (s * s / n, t * t / k);
    let dof = (a + b) * (a + b) / (a * a / (n - 1.0) + b * b / (k - 1.0));
    Ok(facts(Thing::MeansT, &[p[0], p[1], p[2], p[3], p[4], p[5], dof]))
}
pub fn means_t_of(a: &[f64], b: &[f64]) -> Result<Val, Text> {
    if a.len() < 2 || b.len() < 2 {
        return Err(FEW.into());
    }
    let (a, b) = (middle(a), middle(b));
    means_t([a.0, a.1, a.2, b.0, b.1, b.2])
}
pub fn mean_of(l: &[f64]) -> (f64, f64) {
    let (n, m, _) = middle(l);
    (n, m)
}

fn squares_above(chi: f64, dof: f64) -> f64 {
    1.0 - x::squares(chi, dof)
}
pub fn goodness(seen: &[f64], wanted: Option<&[f64]>) -> Result<Val, Text> {
    if seen.len() < 2 || wanted.is_some_and(|w| w.len() < 2) {
        return Err("Each argument of 'chisqgof' must be a list with at least 2 elements.".into());
    }
    if wanted.is_some_and(|w| w.len() != seen.len()) {
        return Err("Arguments of 'chisqgof' must be lists with the same length.".into());
    }
    if seen.iter().any(|a| *a < 0.0) {
        return Err("Observed counts in 'chisqgof' cannot be negative.".into());
    }
    let all: f64 = seen.iter().sum();
    let ones = vec![1.0; seen.len()];
    let wanted = wanted.unwrap_or(&ones);
    if wanted.iter().any(|a| *a < 0.0) {
        return Err("Expected values in 'chisqgof' cannot be negative.".into());
    }
    let sum: f64 = wanted.iter().sum();
    let wanted: Vec<f64> = wanted.iter().map(|w| w / sum * all).collect();
    let parts: Vec<f64> = seen.iter().zip(&wanted).map(|(a, b)| (a - b) * (a - b) / b).collect();
    let (chi, dof) = (parts.iter().sum::<f64>(), seen.len() as f64 - 1.0);
    let one = |a: f64| Fact::One(float(a));
    Ok(Val::Thing(Rc::new(Data::Facts(Thing::Fit, vec![one(squares_above(chi, dof)), one(chi), one(dof), Fact::Many(seen.to_vec()), Fact::Many(wanted), Fact::Many(parts), one(all)]))))
}
pub fn independence(lists: &[Vec<f64>]) -> Result<Val, Text> {
    let long = lists[0].len();
    if lists.iter().any(|l| l.len() != long) {
        return Err("Arguments of 'chisqtest' must be lists with the same length.".into());
    }
    if long < 2 {
        return Err("Each argument of 'chisqtest' must be a list with at least 2 elements.".into());
    }
    if lists.iter().flatten().any(|a| *a < 0.0) {
        return Err("Observed counts in 'chisqtest' cannot be negative.".into());
    }
    let own: Vec<f64> = lists.iter().map(|l| l.iter().sum()).collect();
    let across: Vec<f64> = (0..long).map(|i| lists.iter().map(|l| l[i]).sum()).collect();
    let all: f64 = own.iter().sum();
    let seen: Vec<f64> = lists.concat();
    let wanted: Vec<f64> = own.iter().flat_map(|o| across.iter().map(move |a| o * a / all)).collect();
    let parts: Vec<f64> = seen.iter().zip(&wanted).map(|(a, b)| (a - b) * (a - b) / b).collect();
    let (chi, dof) = (parts.iter().sum::<f64>(), (long as f64 - 1.0) * (lists.len() as f64 - 1.0));
    let one = |a: f64| Fact::One(float(a));
    Ok(Val::Thing(Rc::new(Data::Facts(Thing::Independence, vec![one(squares_above(chi, dof)), one(chi), one(dof), Fact::Many(seen), Fact::Many(wanted), Fact::Many(parts),
        one(long as f64), one(lists.len() as f64), Fact::Many(across), Fact::Many(own), one(all)]))))
}
pub fn fact(v: &Val, i: usize) -> f64 {
    if let Val::Thing(d) = v { d.fact(i).v() } else { f64::NAN }
}

// ---------------------------------------------------------------- matrices

pub const WIDEST: usize = 100;

pub struct Rows {
    pub wide: usize,
    pub cells: Vec<Num>,
}
impl Rows {
    pub fn of(v: &Val) -> Rows {
        match v {
            Val::Thing(d) => match &**d {
                Data::Matrix { wide, cells } => Rows { wide: *wide, cells: cells.clone() },
                _ => Rows { wide: 1, cells: vec![] },
            },
            _ => Rows { wide: 1, cells: vec![] },
        }
    }
    pub fn high(&self) -> usize {
        self.cells.len() / self.wide.max(1)
    }
    pub fn at(&self, r: usize, c: usize) -> Num {
        self.cells[r * self.wide + c]
    }
    pub fn val(self) -> Val {
        Val::Thing(Rc::new(Data::Matrix { wide: self.wide, cells: self.cells }))
    }
    pub fn one(n: usize) -> Rows {
        Rows { wide: n, cells: (0..n * n).map(|i| if i % (n + 1) == 0 { ONE } else { ZERO }).collect() }
    }
    pub fn turned(&self) -> Rows {
        Rows { wide: self.high(), cells: (0..self.wide).flat_map(|c| (0..self.high()).map(move |r| (r, c))).map(|(r, c)| self.at(r, c)).collect() }
    }
    pub fn times(&self, o: &Rows) -> Option<Rows> {
        if self.wide != o.high() {
            return None;
        }
        let mut cells = Vec::with_capacity(self.high() * o.wide);
        for r in 0..self.high() {
            for c in 0..o.wide {
                cells.push((0..self.wide).fold(ZERO, |s, k| s.add(self.at(r, k).mul(o.at(k, c)))));
            }
        }
        Some(Rows { wide: o.wide, cells })
    }
    /// Gauss: brought to steps from the left; gives the product of the pivots with its sign, and how many there are
    pub fn reduce(&mut self) -> (Num, usize) {
        let (high, wide) = (self.high(), self.wide);
        let (mut det, mut done) = (ONE, 0);
        let size = self.cells.iter().map(|c| c.v().abs()).fold(0.0, f64::max);
        for c in 0..wide {
            if done == high {
                break;
            }
            let best = (done..high).max_by(|&a, &b| self.at(a, c).v().abs().total_cmp(&self.at(b, c).v().abs())).unwrap();
            let pivot = self.at(best, c);
            if pivot.v().abs() <= size * 1e-15 {
                for r in done..high {
                    self.cells[r * wide + c] = ZERO;
                }
                continue;
            }
            if best != done {
                (0..wide).for_each(|k| self.cells.swap(best * wide + k, done * wide + k));
                det = det.neg();
            }
            det = det.mul(pivot);
            for k in 0..wide {
                let i = done * wide + k;
                self.cells[i] = self.cells[i].div(pivot);
            }
            for r in (0..high).filter(|&r| r != done) {
                let f = self.at(r, c);
                if f.v() != 0.0 {
                    for k in 0..wide {
                        let less = self.at(done, k).mul(f);
                        self.cells[r * wide + k] = if k == c { ZERO } else { self.at(r, k).sub(less) };
                    }
                }
            }
            done += 1;
        }
        (if done == high && high == wide { det } else { ZERO }, done)
    }
    pub fn inverse(&self) -> Option<Rows> {
        let n = self.wide;
        let mut both = Rows { wide: 2 * n, cells: (0..n).flat_map(|r| (0..2 * n).map(move |c| (r, c))).map(|(r, c)| if c < n { self.at(r, c) } else if c - n == r { ONE } else { ZERO }).collect() };
        both.reduce();
        if (0..n).any(|i| both.at(i, i).v() != 1.0) {
            return None;
        }
        Some(Rows { wide: n, cells: (0..n).flat_map(|r| (n..2 * n).map(move |c| (r, c))).map(|(r, c)| both.at(r, c)).collect() })
    }
    pub fn power(&self, n: f64) -> Result<Rows, Text> {
        if n.fract() != 0.0 || !n.is_finite() {
            return Err("A matrix can only be raised to integer powers.".into());
        }
        if self.wide != self.high() {
            return Err("Only square matrices can be raised to a power.".into());
        }
        let mut base = if n < 0.0 { self.inverse().unwrap_or(Rows { wide: self.wide, cells: vec![crate::num::NAN; self.cells.len()] }) } else { Rows { wide: self.wide, cells: self.cells.clone() } };
        let (mut left, mut y) = (n.abs() as u64, Rows::one(self.wide));
        while left > 0 {
            if left & 1 == 1 {
                y = y.times(&base).unwrap();
            }
            base = base.times(&base).unwrap();
            left >>= 1;
        }
        Ok(y)
    }
}
impl Rows {
    pub fn with(self, f: impl Fn(Num) -> Num) -> Rows {
        Rows { wide: self.wide, cells: self.cells.into_iter().map(f).collect() }
    }
    /// element by element, for matrices of one size
    pub fn beside(self, o: &Rows, f: impl Fn(Num, Num) -> Num) -> Option<Rows> {
        (self.wide == o.wide && self.cells.len() == o.cells.len()).then(|| Rows { wide: self.wide, cells: self.cells.iter().zip(&o.cells).map(|(&a, &b)| f(a, b)).collect() })
    }
    fn undefined(&self) -> bool {
        self.cells.is_empty()
    }
    fn on(&self, p: Point) -> Point {
        [0, 1].map(|r| self.at(r, 0).mul(p[0]).add(self.at(r, 1).mul(p[1])))
    }
    fn for_points(&self, of: usize) -> Result<(), Text> {
        if self.wide == of && self.high() == of {
            return Ok(());
        }
        Err(format!("Cannot multiply a {}\u{d7}{} matrix by a {of}d point. Both matrix dimensions must equal the point's dimension.", self.high(), self.wide).into())
    }
}
/// a matrix of one element as a number
pub fn only(v: &Val, text: &str) -> Result<Num, Text> {
    let m = Rows::of(v);
    match m.cells[..] {
        [n] => Ok(n),
        [] => Ok(crate::num::NAN),
        _ if text.is_empty() => Err(format!("A {}\u{d7}{} matrix cannot be used as a number.", m.high(), m.wide).into()),
        _ => Err(text.to_string().into()),
    }
}
/// the operations of matrices by their hidden names (extra.rs)
pub fn matrices(what: &str, v: &[Val]) -> Result<Val, Text> {
    let a = Rows::of(&v[0]);
    if a.undefined() {
        return Ok(Val::Thing(Rc::new(Data::None)));
    }
    let b = || Rows::of(&v[1]);
    Ok(match what {
        "m+m" => a.beside(&b(), Num::add).ok_or("Cannot add matrices with different dimensions.")?.val(),
        "m-m" => a.beside(&b(), Num::sub).ok_or("Cannot subtract matrices with different dimensions.")?.val(),
        "m*m" => a.times(&b()).ok_or("Cannot multiply matrices with incompatible dimensions.")?.val(),
        "m*n" => { let k = v[1].num(); a.with(|c| c.mul(k)).val() }
        "m/n" => { let k = v[1].num(); a.with(|c| c.div(k)).val() }
        "m^n" => a.power(v[1].num().v())?.val(),
        "m*p" => { a.for_points(2)?; Val::Point(a.on(v[1].point())) }
        "m*s" => {
            a.for_points(3)?;
            let p = v[1].space();
            Val::of_space([0, 1, 2].map(|r| a.at(r, 0).mul(p[0]).add(a.at(r, 1).mul(p[1])).add(a.at(r, 2).mul(p[2]))))
        }
        "m*g" => {
            a.for_points(2)?;
            let Val::Polygon(p) = &v[1] else { return Ok(v[1].clone()) };
            Val::Polygon(Rc::new(p.iter().map(|&p| a.on(p)).collect()))
        }
        "det" | "rref" | "rank" | "trace" => {
            let mut a = a;
            if (what == "det" || what == "trace") && a.wide != a.high() {
                return Err(format!("Only square matrices have a {}.", if what == "det" { "determinant" } else { "trace" }).into());
            }
            if what == "trace" {
                return Ok(Val::Num((0..a.wide).fold(ZERO, |s, i| s.add(a.at(i, i)))));
            }
            let (det, rank) = a.reduce();
            match what { "det" => Val::Num(det), "rank" => Val::Num(int(rank)), _ => a.val() }
        }
        "transpose" => a.turned().val(),
        "rows" => Val::Things(Rc::new(a.cells.chunks(a.wide).map(|r| Rc::new(Data::Matrix { wide: a.wide, cells: r.to_vec() })).collect())),
        "columns" => Val::Things(Rc::new((0..a.wide).map(|c| Rc::new(Data::Matrix { wide: 1, cells: (0..a.high()).map(|r| a.at(r, c)).collect() })).collect())),
        "cell" => {
            let (r, c) = (v[1].num().floor().v(), v[2].num().floor().v());
            Val::Num(if r >= 1.0 && c >= 1.0 && r <= a.high() as f64 && c <= a.wide as f64 { a.at(r as usize - 1, c as usize - 1) } else { crate::num::NAN })
        }
        // rows and columns by their numbers; [infinity] stands for all of them
        "part" => {
            let at = |v: &Val, all: usize| -> Vec<usize> {
                match v.nums() {
                    [n] if n.v() == f64::INFINITY => (0..all).collect(),
                    // 2...
                    [from, n] if n.v() == f64::INFINITY => ((from.floor().v().max(1.0) as usize).saturating_sub(1)..all).collect(),
                    l => l.iter().map(|n| n.floor().v()).map(|n| if n >= 1.0 && n <= all as f64 { n as usize - 1 } else { usize::MAX }).collect(),
                }
            };
            let (rows, cols) = (at(&v[1], a.high()), at(&v[2], a.wide));
            let cells = rows.iter().flat_map(|&r| cols.iter().map(move |&c| (r, c))).map(|(r, c)| if r == usize::MAX || c == usize::MAX { crate::num::NAN } else { a.at(r, c) }).collect();
            Rows { wide: cols.len(), cells }.val()
        }
        _ => v[0].clone(),
    })
}
/// a matrix written down: numbers and matrices beside and below each other
pub fn assembled(rows: &[Vec<Val>]) -> Result<Val, Text> {
    let mut all: Option<Rows> = None;
    for row in rows {
        let mut line: Option<Rows> = None;
        for v in row {
            let next = match v { Val::Num(n) => Rows { wide: 1, cells: vec![*n] }, v => Rows::of(v) };
            line = Some(match line {
                None => next,
                Some(l) if l.high() == next.high() => {
                    let cells = (0..l.high()).flat_map(|r| l.cells[r * l.wide..(r + 1) * l.wide].iter().chain(&next.cells[r * next.wide..(r + 1) * next.wide]).copied().collect::<Vec<_>>()).collect();
                    Rows { wide: l.wide + next.wide, cells }
                }
                Some(_) => return Err("Every column of a matrix must have the same number of elements.".into()),
            });
        }
        let Some(line) = line else { continue };
        all = Some(match all {
            None => line,
            Some(a) if a.wide == line.wide => Rows { wide: a.wide, cells: [a.cells, line.cells].concat() },
            Some(_) => return Err("Every row of a matrix must have the same number of elements.".into()),
        });
    }
    Ok(all.map_or(Val::Thing(Rc::new(Data::None)), |a| a.val()))
}
pub fn sum_of(v: &Val, mean: bool) -> Result<Val, Text> {
    let Val::Things(l) = v else { return Ok(v.clone()) };
    let mut y: Option<Rows> = None;
    for d in l.iter() {
        let one = Rows::of(&Val::Thing(d.clone()));
        y = Some(match y { None => one, Some(y) => y.beside(&one, Num::add).ok_or("Cannot add matrices with different dimensions.")? });
    }
    let n = int(l.len());
    Ok(y.map_or(Val::undefined(Ty::Thing(Thing::Matrix)), |y| if mean { y.with(|c| c.div(n)).val() } else { y.val() }))
}
/// the next term of a sum or a product of matrices, or of a sum of angles
pub fn joined(a: &Val, b: &Val, product: bool) -> Result<Val, Text> {
    if let Val::Thing(d) = a {
        if let Data::Facts(Thing::Angle, _) = &**d {
            return Ok(angle(degrees(a).add(degrees(b))));
        }
        if d.space().is_some() {
            let (a, b) = (a.space(), b.space());
            return Ok(Val::of_space([0, 1, 2].map(|k| a[k].add(b[k]))));
        }
        if d.is_complex() {
            use crate::complex::{add, mul, of, val};
            return Ok(val(if product { mul(of(a), of(b)) } else { add(of(a), of(b)) }));
        }
    }
    let (a, b) = (Rows::of(a), Rows::of(b));
    if product {
        const UNEVEN: &str = "You can only take the product of square matrices with the same dimensions.";
        return if a.wide != a.high() || a.wide != b.wide { Err(UNEVEN.into()) } else { Ok(a.times(&b).ok_or(UNEVEN)?.val()) };
    }
    Ok(a.beside(&b, Num::add).ok_or("Cannot add matrices with different dimensions.")?.val())
}
