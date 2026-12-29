//! Regressions: y_1~mx_1+b. The names in it that nobody defines are its parameters; they get the values with which both sides are
//! closest (least squares), and are then numbers for every other formula.
use crate::graph::{names_in, Graph};
use crate::num::float;
use crate::parse::{wrong, Ast, Cmp, Error, Name, Op};
use crate::value::{Data, Ty, Val};
use std::collections::HashSet;
use std::rc::Rc;

/// what is known of a regression before anything is worked out
#[derive(Clone, Debug)]
pub struct Plan {
    pub params: Vec<Name>,
    /// the name of what is left over
    pub residual: Option<Name>,
    /// "log mode" is switched on
    pub log: bool,
}

/// a parameter that a condition in the formula keeps between two numbers: {m>0}
#[derive(Clone, Copy, Debug)]
struct Limits(f64, f64);

#[derive(Debug)]
pub struct FitCode {
    left: u32,
    right: u32,
    /// the right side with numbers of ours in place of its only list, to see how it hangs on that list; and the list
    probe: Option<(u32, Name)>,
    /// the right side makes one number of its list
    gathers: bool,
    limits: Vec<Limits>,
    /// parameters that stand in a condition
    asked: Vec<bool>,
    log: bool,
    /// a sum of powers of the list, for which a logarithm is no help
    polynomial: bool,
    /// piecewise, sums and integrals never count as linear
    simple: bool,
    /// the left side is just a list with a name
    named: bool,
    /// a parameter on the left, or one number on each side
    sharp: bool,
}

/// what came out
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub params: Vec<f64>,
    pub residuals: Vec<f64>,
    /// "Rsquared" alone, "r" and "rsquared", or "RMSE"
    pub statistics: Vec<(&'static str, f64)>,
    pub linear: bool,
    /// a switch for log mode is offered
    pub suggests_log: bool,
    /// how many digits the parameters need at least
    pub digits: u8,
    /// the standard error of each parameter, if it is linear, and the degrees of freedom
    errors: Vec<f64>,
    dof: f64,
}

pub const NOWHERE: &str = "We couldn't find any region where this model is defined.";
const PROBE: [f64; 5] = [1.0, 2.0, 3.5, 5.0, 8.0];

impl Graph {
    /// all regressions of the graph, once its formulas are known: their parameters become names with a value
    pub fn find_fits(&mut self) {
        let mut all = vec![];
        for i in 0..self.items.len() {
            let Some(d) = self.items[i].def else { continue };
            let Some(ast) = self.defs[d as usize].ast.clone().filter(|a| matches!(**a, Ast::Regress(..))) else { continue };
            let Ast::Regress(l, r) = (*ast).clone() else { continue };
            if self.items[i].json["latex"].as_str().is_some_and(|l| crate::parse::split_define(l).is_some()) {
                continue;
            }
            let params = self.free_names(&Ast::List(vec![*l, *r]), &[]);
            all.push((i, d, params));
        }
        if all.is_empty() {
            return;
        }
        for (i, d, params) in all {
            let e = &self.items[i].json;
            let residual = e["residualVariable"].as_str().map(String::from);
            let log = e["isLogModeRegression"] == true;
            self.items[i].kind = crate::graph::Kind::Regression;
            let residual = residual.and_then(|r| crate::parse::split_define(&format!("{r}=0")).map(|s| self.names.id(&s.0)));
            self.fits.insert(d, Plan { params: params.clone(), residual, log });
            self.grow();
            for (k, n) in params.into_iter().map(Some).chain([residual]).enumerate() {
                let Some(n) = n.filter(|n| !self.defined.contains(n)) else { continue };
                let k = if Some(n) == residual { usize::MAX } else { k };
                if self.defs[n as usize].ast.is_some() || self.twice.contains(&n) {
                    self.twice.insert(n);
                    self.defs[n as usize].ast = None;
                    self.put(n, None, wrong(self.twice_text(n)), i);
                } else {
                    self.put(n, None, Ok(Ast::Fitted(d, k)), i);
                }
            }
        }
        // whether it can be done at all decides if the parameters are names one can use
        self.connect();
        self.below.clear();
        self.try_fits();
    }
    pub fn try_fits(&mut self) {
        if self.fits.is_empty() {
            return;
        }
        for d in self.fits.keys().copied().collect::<Vec<_>>() {
            self.fresh(d);
            self.draw_fit(d);
            // its parameters became names with a value, or are none any more
            if self.lost.contains(&d) != self.unfitted(d) {
                if !self.lost.remove(&d) {
                    self.lost.insert(d);
                }
                self.kinds_changed += 1;
            }
        }
    }

    /// What a regression found is drawn as y of x if one named list is told by one other, whatever the two are called.
    fn draw_fit(&mut self, d: Name) {
        let (Some(Ast::Regress(l, r)), i) = (self.defs[d as usize].ast.as_deref().cloned(), self.defs[d as usize].item) else { return };
        let Ast::Name(left) = *l else { return };
        let mut seen: HashSet<Name> = self.fits[&d].params.iter().copied().collect();
        let mut lists = HashSet::new();
        self.lists_in(&r, &mut vec![], &mut lists, &mut seen);
        let (1, Some(&list), true) = (lists.len(), lists.iter().next(), !self.fits[&d].params.contains(&left) && i < self.items.len()) else { return };
        let (own, n) = (self.names.id("free variable 0 "), self.names.id(&format!("item {} curve 0 ", self.items[i].id)));
        self.grow();
        self.put(n, Some(vec![own]), Ok(Ast::With(r, vec![(list, Ast::Name(own))])), i);
        self.connect();
        self.below.clear();
        self.items[i].curve = Some(crate::curves::Curve { shape: crate::curves::Shape::Up, parts: vec![(n, Cmp::Eq)], polar_area: false });
    }

    /// did regression d find nothing? Then its parameters are names without a value.
    pub fn unfitted(&self, d: Name) -> bool {
        self.defs[d as usize].error.is_some() || self.defs[d as usize].failed.is_some()
    }

    /// one side as a function of the parameters
    fn side(&mut self, label: String, a: &Ast, params: &[Name]) -> Result<(u32, Ty), Error> {
        let n = self.names.id(&label);
        let own: Vec<Name> = (0..params.len()).map(|k| self.names.id(&format!("free name {k} "))).collect();
        self.grow();
        self.link(n, a);
        let body = if own.is_empty() { a.clone() } else { Ast::With(a.clone().into(), params.iter().zip(&own).map(|(&p, &o)| (p, Ast::Name(o))).collect()) };
        self.defs[n as usize].error = None;
        self.put(n, Some(own.clone()), Ok(body), usize::MAX);
        self.instance(n, &own, &vec![Ty::Num; own.len()], &[])
    }

    pub fn compile_fit(&mut self, d: Name, l: &Ast, r: &Ast) -> Result<FitCode, Error> {
        let plan = self.fits.get(&d).cloned().ok_or(Error { text: "Sorry, I don't understand the way that '~' is used here.".into(), unknown: false })?;
        for &p in &plan.params {
            if ["x", "y"].contains(&self.names.list[p as usize].as_str()) {
                return wrong(format!("'{}' may not be used as a regression parameter. Try using a different variable name.", self.shown_name(p)));
            }
        }
        let label = self.names.list[d as usize].trim().to_string();
        let (left, a) = self.side(format!("{label} left "), l, &plan.params)?;
        let (right, b) = self.side(format!("{label} right "), r, &plan.params)?;
        let mut long = None;
        r.walk(&mut |a| if let Ast::Range(..) = a {
            let below = self.names_below(a);
            long = long.or(plan.params.iter().copied().find(|p| below.contains(p)));
        });
        if let Some(p) = long {
            return wrong(format!("Can't plot a list whose length depends on free variable '{}'.", self.shown_name(p)));
        }
        if ![a, b].iter().all(|t| matches!(t, Ty::Num | Ty::Nums)) {
            for t in [a, b] {
                if t.element() == Ty::Thing(crate::value::Thing::Matrix) {
                    return wrong("A 2\u{d7}2 matrix cannot be used as a number.");
                }
            }
            return wrong(format!("Cannot regress {} against {}.", a.text(), b.text()));
        }
        let mut found = HashSet::new();
        // a list that hangs on the parameters itself is not one the model runs over
        let mut skipped: HashSet<Name> = plan.params.iter().copied().collect();
        for &p in &plan.params {
            let below: Vec<Name> = self.all_below(p).iter().copied().collect();
            skipped.extend(below.into_iter().filter(|&n| self.defs[n as usize].params.is_none()));
        }
        self.lists_in(r, &mut vec![], &mut found, &mut skipped);
        let own = |g: &mut Graph, n: Name| plan.params.iter().any(|&p| g.hangs_on(n, p));
        let left_has = plan.params.iter().any(|p| self.names_below(l).contains(p)) || self.names_below(l).into_iter().any(|n| own(self, n));
        let named = a == Ty::Nums && matches!(l, Ast::Name(_)) && !left_has;
        let mut probe = None;
        if let (true, 1, Some(&list)) = (named, found.len(), found.iter().next()) {
            let numbers = Ast::List(PROBE.iter().map(|&x| Ast::Num(float(x))).collect());
            if let Ok((c, Ty::Nums)) = self.side(format!("{label} probe "), &Ast::With(r.clone().into(), vec![(list, numbers)]), &plan.params) {
                probe = Some((c, list));
            }
        }
        let mut limits = vec![Limits(f64::NEG_INFINITY, f64::INFINITY); plan.params.len()];
        let (mut asked, mut simple) = (HashSet::new(), true);
        r.walk(&mut |a| {
            simple &= !matches!(a, Ast::When(..) | Ast::Big(..));
            let Ast::When(cases, other) = a else { return };
            for (c, _) in cases {
                names_in(c, &mut vec![], &mut asked);
            }
            let ([(c, _)], None) = (&cases[..], other) else { return };
            limit(c, &plan.params, &mut limits);
        });
        Ok(FitCode {
            left, right, probe, gathers: named && found.len() == 1 && b == Ty::Num, limits, log: plan.log, named, simple,
            asked: plan.params.iter().map(|p| asked.contains(p)).collect(),
            polynomial: probe.is_some_and(|(_, list)| polynomial(r, list)),
            sharp: left_has || a == Ty::Num && b == Ty::Num,
        })
    }
    fn names_below(&self, a: &Ast) -> HashSet<Name> {
        let mut found = HashSet::new();
        names_in(a, &mut vec![], &mut found);
        found
    }
    /// the lists a formula reads by name, also in the functions it calls
    fn lists_in(&mut self, a: &Ast, bound: &mut Vec<Name>, out: &mut HashSet<Name>, seen: &mut HashSet<Name>) {
        let mut found = HashSet::new();
        names_in(a, bound, &mut found);
        for n in found {
            if !seen.insert(n) {
                continue;
            }
            match (self.defs[n as usize].params.clone(), self.defs[n as usize].ast.clone()) {
                (Some(mut own), Some(ast)) => self.lists_in(&ast, &mut own, out, seen),
                _ => if self.kind_of(n).is_ok_and(|t| t.is_list()) {
                    out.insert(n);
                }
            }
        }
    }

    /// do it
    pub fn fit(&mut self, c: &FitCode) -> Val {
        let codes = [c.left, c.right].map(|k| self.codes[k as usize].clone());
        let mut m = Model { count: c.limits.len(), calls: 0, sides: Box::new(|g: &mut Graph, p: &[f64]| codes.iter().map(|k| match g.run_with(k, p) {
            Val::Num(n) => (true, vec![n.v()]),
            v => (false, v.nums().iter().map(|n| n.v()).collect()),
        }).collect()), log: false };
        let Some(first) = m.solve(self, c) else {
            self.failed = Some(NOWHERE.into());
            return Val::Thing(Rc::new(Data::None));
        };
        // how the right side hangs on its list, near what was found: a line over it or its logarithm, for the values or their logarithms?
        let left = m.both(self, &first.p).map(|s| s.0).unwrap_or_default();
        let (mut shape, mut data) = (None, vec![]);
        if let Some((code, list)) = c.probe {
            self.fresh(list);
            data = self.defs[list as usize].val.nums().iter().map(|n| n.v()).take(left.len()).collect();
            let code = self.codes[code as usize].clone();
            shape = [(false, false), (false, true), (true, true), (true, false)].into_iter().find_map(|(u, v)| {
                if u && data.iter().any(|&x| x <= 0.0) || v && left.iter().any(|&y| y <= 0.0) || (u || v) && c.polynomial {
                    return None;
                }
                self.line(&code, &first.p, u, v).map(|free| (u, v, free))
            });
        }
        let suggests_log = shape.is_some_and(|s| s.0 || s.1) || c.gathers && left.iter().all(|&y| y > 0.0);
        let mut best = first;
        let mut turned = (false, false);
        if let Some((u, v, _)) = shape.filter(|_| c.log && suggests_log) {
            turned = (u, v);
            if v {
                m.log = true;
                if let Some(b) = m.descend(self, c, best.p.clone(), 400) {
                    best = b;
                }
            }
        }
        // what is only the noise of the last digit counts as nothing
        for k in 0..best.p.len() {
            if best.p[k] != 0.0 && best.p[k].abs() < 1e-10 {
                let mut p = best.p.clone();
                p[k] = 0.0;
                let square = |r: &[f64]| r.iter().map(|r| r * r).sum::<f64>();
                if let Some(r) = m.off(self, &p).filter(|r| square(r) <= square(&best.r) * (1.0 + 1e-13)) {
                    (best.p, best.r) = (p, r);
                }
            }
        }
        let mut statistics = vec![];
        let values: Vec<f64> = if m.log { left.iter().map(|y| y.ln()).collect() } else { left.clone() };
        let largest = left.iter().fold(0.0, |a: f64, y| a.max(y.abs()));
        let sse: f64 = best.r.iter().map(|r| if !m.log && r.abs() < largest * 1e-15 { 0.0 } else { r * r }).sum();
        let count = best.r.len() as f64;
        if !c.named {
            statistics.push(("RMSE", (sse / count).sqrt()));
        } else {
            let ln = |on: bool, l: &[f64]| -> Vec<f64> { l.iter().map(|x| if on { x.ln() } else { *x }).collect() };
            let xs = ln(turned.0, &data);
            let (r, rest) = correlation(&xs, &values);
            // a shorter right side is still measured against all that is on the left
            let whole = (m.sides)(self, &best.p).into_iter().next().map(|s| s.1).filter(|w| w.len() > values.len() && !m.log);
            let values = whole.unwrap_or(values);
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            let all: f64 = values.iter().map(|y| (y - mean) * (y - mean)).sum::<f64>() * count / values.len() as f64;
            // both the slope and the height of the line are free, so it is the best line there is
            let line = shape.is_some_and(|s| s.2 && (s.0, s.1) == turned) && data.len() == left.len() && sse <= rest * (1.0 + 1e-6) + all * 1e-15;
            if line && r.is_finite() {
                statistics = vec![("r", r), ("rsquared", r * r)];
            } else {
                statistics.push(("Rsquared", 1.0 - sse / all));
            }
        }
        m.log = false;
        let residuals = m.both(self, &best.p).map(|(l, r)| l.iter().zip(r).map(|(a, b)| a - b).collect()).unwrap_or_default();
        let linear = best.linear && c.simple;
        let dof = count - c.limits.len() as f64;
        let errors = if linear { m.errors(self, &best.p, sse / dof) } else { vec![] };
        Val::Thing(Rc::new(Data::Fitted(Fitted { params: best.p, residuals, statistics, linear, suggests_log, digits: if c.sharp { 5 } else { 4 }, errors, dof })))
    }
    /// Is the right side a line over the list (u: its logarithm; v: the logarithm of the right side)? Some(true): with a free slope and height.
    fn line(&mut self, code: &Rc<crate::code::Code>, p: &[f64], u: bool, v: bool) -> Option<bool> {
        let xs: Vec<f64> = PROBE.iter().map(|x| if u { x.ln() } else { *x }).collect();
        let mut lines = vec![];
        let mut dice = Dice(3);
        for shift in [0.0, 0.02, 0.02, 0.02, 0.02] {
            let near: Vec<f64> = p.iter().map(|x| x * (1.0 + shift * (dice.next() - 0.5)) + shift * 0.1 * (dice.next() - 0.5)).collect();
            let ys: Vec<f64> = self.run_with(code, &near).nums().iter().map(|y| if v { y.v().ln() } else { y.v() }).collect();
            if ys.len() != xs.len() || ys.iter().any(|y| !y.is_finite()) {
                if shift == 0.0 { return None }
                continue;
            }
            let slope = (ys[4] - ys[0]) / (xs[4] - xs[0]);
            let size = ys.iter().fold(1e-300f64, |m, y| m.max(y.abs()));
            if xs.iter().zip(&ys).any(|(x, y)| (ys[0] + slope * (x - xs[0]) - y).abs() > 1e-9 * size) {
                return None;
            }
            lines.push((slope, ys[0] - slope * xs[0]));
        }
        if lines.iter().all(|l| l.0.abs() < 1e-12) {
            return None;
        }
        // the lines for different parameters don't lie on one path of the plane (slope, height)
        let d: Vec<(f64, f64)> = lines.iter().skip(1).map(|l| (l.0 - lines[0].0, l.1 - lines[0].1)).collect();
        let free = d.windows(2).any(|w| (w[0].0 * w[1].1 - w[0].1 * w[1].0).abs() > 1e-3 * (w[0].0.hypot(w[0].1) * w[1].0.hypot(w[1].1)) + 1e-300);
        Some(free && p.len() > 1)
    }
    /// what a regression has found, if it could
    pub fn fitted(&mut self, d: Name) -> Option<Rc<Data>> {
        self.fresh(d);
        match &self.defs[d as usize].val {
            Val::Thing(t) if matches!(**t, Data::Fitted(_)) && !self.unfitted(d) => Some(t.clone()),
            _ => None,
        }
    }
}

impl Fitted {
    /// what `ttest(m)` knows of parameter i
    pub fn inference(&self, i: usize) -> Option<Val> {
        self.linear.then(|| crate::things::facts(crate::value::Thing::SlopeT, &[self.params[i], self.errors[i], self.dof]))
    }
}

/// {0<b<1}: the numbers a parameter is kept between
fn limit(c: &Ast, params: &[Name], limits: &mut [Limits]) {
    let Ast::Compare(sides, how) = c else { return };
    let plain = |a: &Ast| match a {
        Ast::Num(n) => Some(n.v()),
        Ast::Neg(a) => if let Ast::Num(n) = **a { Some(-n.v()) } else { None },
        _ => None,
    };
    for (two, how) in sides.windows(2).zip(how) {
        let (n, x, how) = match (&two[0], &two[1]) {
            (Ast::Name(n), b) => (n, plain(b), *how),
            (a, Ast::Name(n)) => (n, plain(a), match how { Cmp::Lt => Cmp::Gt, Cmp::Gt => Cmp::Lt, Cmp::Le => Cmp::Ge, Cmp::Ge => Cmp::Le, c => *c }),
            _ => continue,
        };
        let (Some(i), Some(x)) = (params.iter().position(|p| p == n), x) else { continue };
        let l = &mut limits[i];
        match how {
            Cmp::Lt => l.1 = l.1.min(x.next_down()),
            Cmp::Le => l.1 = l.1.min(x),
            Cmp::Gt => l.0 = l.0.max(x.next_up()),
            Cmp::Ge => l.0 = l.0.max(x),
            Cmp::Eq => *l = Limits(x, x),
        }
    }
}

/// a sum of whole powers of `list`
fn polynomial(a: &Ast, list: Name) -> bool {
    let has = |a: &Ast| { let mut found = HashSet::new(); names_in(a, &mut vec![], &mut found); found.contains(&list) };
    match a {
        a if !has(a) => true,
        Ast::Name(_) => true,
        Ast::Neg(a) => polynomial(a, list),
        Ast::Op(Op::Add | Op::Sub | Op::Mul | Op::Cross | Op::Beside, a, b) => polynomial(a, list) && polynomial(b, list),
        Ast::Op(Op::Div, a, b) => polynomial(a, list) && !has(b),
        Ast::Op(Op::Pow, a, b) => polynomial(a, list) && matches!(**b, Ast::Num(n) if n.v() >= 0.0 && n.v().fract() == 0.0),
        _ => false,
    }
}

/// of the best line through (x, y): r, and the sum of the squares it leaves
fn correlation(x: &[f64], y: &[f64]) -> (f64, f64) {
    let n = x.len() as f64;
    let (a, b) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let sum = |f: &dyn Fn(f64, f64) -> f64| x.iter().zip(y).map(|(x, y)| f(x - a, y - b)).sum::<f64>();
    let (xx, yy, xy) = (sum(&|x, _| x * x), sum(&|_, y| y * y), sum(&|x, y| x * y));
    (xy / (xx * yy).sqrt(), yy - xy * xy / xx)
}

type Sides<'a> = Box<dyn FnMut(&mut Graph, &[f64]) -> Vec<(bool, Vec<f64>)> + 'a>;
struct Model<'a> {
    count: usize,
    calls: usize,
    sides: Sides<'a>,
    /// compare the logarithms
    log: bool,
}
struct Found {
    p: Vec<f64>,
    r: Vec<f64>,
    sse: f64,
    linear: bool,
}

/// numbers by chance, but always the same ones
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

impl Model<'_> {
    /// the values of both sides, equally many
    fn both(&mut self, g: &mut Graph, p: &[f64]) -> Option<(Vec<f64>, Vec<f64>)> {
        self.calls += 1;
        let mut s = (self.sides)(g, p);
        let ((one_b, b), (one_a, a)) = (s.pop()?, s.pop()?);
        let n = match (one_a, one_b) { (true, _) => b.len(), (_, true) => a.len(), _ => a.len().min(b.len()) };
        let spread = |one: bool, l: Vec<f64>| if one { vec![l[0]; n] } else { l[..n].to_vec() };
        let (a, b) = (spread(one_a, a), spread(one_b, b));
        (n > 0 && a.iter().chain(&b).all(|x| x.is_finite())).then_some((a, b))
    }
    fn off(&mut self, g: &mut Graph, p: &[f64]) -> Option<Vec<f64>> {
        let (a, b) = self.both(g, p)?;
        let r: Vec<f64> = if self.log { a.iter().zip(&b).map(|(a, b)| a.ln() - b.ln()).collect() } else { a.iter().zip(&b).map(|(a, b)| a - b).collect() };
        r.iter().all(|x| x.is_finite()).then_some(r)
    }

    /// is what is left a straight function of these parameters?
    fn straight(&mut self, g: &mut Graph, set: &[usize]) -> bool {
        let mut dice = Dice(7);
        let mut seen = 0;
        for base in [1.0, 0.61, 1.37, 0.23, -0.8, 2.9] {
            let mut p: Vec<f64> = (0..self.count).map(|i| base * (1.0 + 0.17 * i as f64)).collect();
            let mut at = |s: &mut Self, g: &mut Graph, c: &[f64]| {
                for (&i, &x) in set.iter().zip(c) {
                    p[i] = x;
                }
                s.off(g, &p)
            };
            let (a, b): (Vec<f64>, Vec<f64>) = set.iter().map(|_| (dice.next() * 4.0 - 1.3, dice.next() * 3.0 - 1.7)).unzip();
            let sum: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a * 1.9 + b).collect();
            let none = vec![0.0; set.len()];
            let (Some(o), Some(a), Some(b), Some(c)) = (at(self, g, &none), at(self, g, &a), at(self, g, &b), at(self, g, &sum)) else { continue };
            seen += 1;
            for k in 0..o.len() {
                let size = o[k].abs() + a[k].abs() + b[k].abs() + c[k].abs();
                if ((c[k] - o[k]) - 1.9 * (a[k] - o[k]) - (b[k] - o[k])).abs() > 1e-10 * size {
                    return false;
                }
            }
            if seen == 3 {
                break;
            }
        }
        seen > 0
    }

    fn solve(&mut self, g: &mut Graph, c: &FitCode) -> Option<Found> {
        // the parameters that the others leave only one best choice for
        let mut easy: Vec<usize> = vec![];
        for i in (0..self.count).filter(|&i| !c.asked[i]) {
            easy.push(i);
            if !self.straight(g, &easy) {
                easy.pop();
            }
        }
        let hard: Vec<usize> = (0..self.count).filter(|i| !easy.contains(i)).collect();
        let linear = hard.is_empty();
        let mut ones = vec![1.0; self.count];
        clamp(&mut ones, &c.limits);
        if linear {
            return self.leaning(g, &easy, &ones).map(|(p, r)| Found { sse: squares(&r), p, r, linear });
        }
        // a look at many places, then downhill from the best ones
        let looks = match hard.len() { 1 => 600, 2 => 3000, _ => 6000 };
        let mut dice = Dice(0x5EED);
        let mut starts: Vec<(f64, Vec<f64>)> = vec![];
        for _ in 0..looks {
            let mut p = ones.clone();
            for &i in &hard {
                let size = 10f64.powf(dice.next() * 4.4 - 2.2);
                p[i] = if dice.next() < 0.7 { size } else { -size };
                let Limits(lo, hi) = c.limits[i];
                if p[i] < lo || p[i] > hi {
                    p[i] = if lo.is_finite() && hi.is_finite() { lo + (hi - lo) * dice.next() } else if lo.is_finite() { lo + size } else { hi - size };
                }
            }
            if let Some((q, r)) = self.leaning(g, &easy, &p) {
                starts.push((squares(&r), q));
            }
        }
        starts.sort_by(|a, b| a.0.total_cmp(&b.0));
        // not all from the same valley
        let mut chosen: Vec<Vec<f64>> = vec![ones.clone()];
        for (_, p) in &starts {
            if chosen.len() > 14 {
                break;
            }
            if chosen[1..].iter().all(|c| hard.iter().any(|&i| (c[i] - p[i]).abs() > 0.05 * (c[i].abs() + p[i].abs()))) {
                chosen.push(p.clone());
            }
        }
        let mut best: Option<Found> = None;
        for (k, start) in chosen.into_iter().enumerate() {
            let Some(f) = self.downhill(g, c, &easy, &hard, start, 300) else { continue };
            let still = k == 0 && hard.iter().all(|&i| f.p[i] == ones[i]);
            let better = match &best {
                None => true,
                Some(b) => {
                    let room = 1e-8 * (b.sse + f.sse) + 1e-26;
                    if (f.sse - b.sse).abs() > room { f.sse < b.sse } else { (hard.len() > 1 || !easy.is_empty()) && simpler(&f.p, &b.p, &hard) }
                }
            };
            if better {
                best = Some(f);
            }
            if still && best.as_ref().is_some_and(|b| starts.first().is_none_or(|s| s.0 >= b.sse * (1.0 - 1e-9))) {
                break; // nothing moves it: it stays at 1
            }
        }
        let mut best = best?;
        // as good as nothing is nothing
        for &i in &hard {
            if best.p[i] != 0.0 && best.p[i].abs() < 1e-4 && c.limits[i].0 <= 0.0 && c.limits[i].1 >= 0.0 {
                let mut p = best.p.clone();
                p[i] = 0.0;
                if let Some((p, r)) = self.leaning(g, &easy, &p).filter(|s| squares(&s.1) <= best.sse * (1.0 + 1e-14)) {
                    best = Found { sse: squares(&r), p, r, linear };
                }
            }
        }
        Some(best)
    }

    /// the best values of the easy parameters beside these; those that others make superfluous are 0
    fn leaning(&mut self, g: &mut Graph, easy: &[usize], p: &[f64]) -> Option<(Vec<f64>, Vec<f64>)> {
        let mut p = p.to_vec();
        if easy.is_empty() {
            let r = self.off(g, &p)?;
            return Some((p, r));
        }
        easy.iter().for_each(|&i| p[i] = 0.0);
        let start = self.off(g, &p)?;
        let mut columns = vec![];
        for &i in easy {
            p[i] = 1.0;
            columns.push(self.off(g, &p)?.iter().zip(&start).map(|(a, b)| b - a).collect::<Vec<f64>>());
            p[i] = 0.0;
        }
        let mut found = least(&columns, &start);
        let left = |found: &[f64]| -> Vec<f64> { (0..start.len()).map(|k| start[k] - columns.iter().zip(found).map(|(c, x)| c[k] * x).sum::<f64>()).collect() };
        // once more with what is left: the last digits
        let more = least(&columns, &left(&found));
        found.iter_mut().zip(more).for_each(|(a, b)| *a += b);
        easy.iter().zip(&found).for_each(|(&i, &x)| p[i] = x);
        let r = left(&found);
        r.iter().all(|x| x.is_finite()).then_some((p, r))
    }

    /// from here to the next lowest place (Levenberg and Marquardt), the easy parameters always at their best
    fn downhill(&mut self, g: &mut Graph, c: &FitCode, easy: &[usize], hard: &[usize], start: Vec<f64>, rounds: usize) -> Option<Found> {
        let (mut p, mut r) = self.leaning(g, easy, &start)?;
        let mut sse = squares(&r);
        let mut damp = 1e-3;
        let mut quiet = 0;
        for _ in 0..rounds {
            if sse == 0.0 {
                break;
            }
            let mut slopes = vec![];
            for &i in hard {
                let h = 6e-6 * p[i].abs().max(1e-3);
                let mut side = |h: f64| { let mut q = p.clone(); q[i] += h; clamp(&mut q, &c.limits); let x = q[i]; self.leaning(g, easy, &q).map(|s| (x, s.1)) };
                let (a, b) = (side(h).unwrap_or((p[i], r.clone())), side(-h).unwrap_or((p[i], r.clone())));
                let wide = a.0 - b.0;
                let slope: Vec<f64> = if wide == 0.0 { vec![0.0; r.len()] } else { a.1.iter().zip(&b.1).map(|(a, b)| (a - b) / wide).collect() };
                // less than this is only rounding
                let most = |l: &[f64]| l.iter().fold(0f64, |m, x| m.max(x.abs()));
                slopes.push(if most(&slope) * p[i].abs().max(1e-3) < 1e-8 * most(&r) { vec![0.0; r.len()] } else { slope });
            }
            let pull: Vec<f64> = slopes.iter().map(|s| -s.iter().zip(&r).map(|(a, b)| a * b).sum::<f64>()).collect();
            // one that stands at its limit and is pulled outside stays there
            let free: Vec<usize> = (0..hard.len()).filter(|&k| {
                let (x, Limits(lo, hi)) = (p[hard[k]], c.limits[hard[k]]);
                !(x <= lo && pull[k] < 0.0 || x >= hi && pull[k] > 0.0) && slopes[k].iter().any(|s| *s != 0.0)
            }).collect();
            if free.is_empty() {
                break;
            }
            let mut moved = false;
            for _ in 0..24 {
                let step = damped(&slopes, &free, &pull, damp);
                let mut q = p.clone();
                free.iter().zip(&step).for_each(|(&k, &s)| q[hard[k]] += s);
                clamp(&mut q, &c.limits);
                if let Some((q, s)) = self.leaning(g, easy, &q) {
                    let new = squares(&s);
                    if new < sse {
                        quiet = if sse - new < 1e-13 * sse { quiet + 1 } else { 0 };
                        (p, r, sse) = (q, s, new);
                        damp = (damp * 0.15).max(1e-14);
                        moved = true;
                        break;
                    }
                }
                damp *= 6.0;
                if damp > 1e14 {
                    break;
                }
            }
            if !moved || quiet > 2 {
                break;
            }
        }
        Some(Found { p, r, sse, linear: false })
    }
    /// all parameters at once, from a good place
    fn descend(&mut self, g: &mut Graph, c: &FitCode, p: Vec<f64>, rounds: usize) -> Option<Found> {
        let all: Vec<usize> = (0..self.count).collect();
        self.downhill(g, c, &[], &all, p, rounds)
    }

    /// the standard errors of the parameters of a straight model
    fn errors(&mut self, g: &mut Graph, p: &[f64], each: f64) -> Vec<f64> {
        let mut columns = vec![];
        let Some(here) = self.off(g, p) else { return vec![f64::NAN; p.len()] };
        for i in 0..p.len() {
            let mut q = p.to_vec();
            q[i] += 1.0;
            let Some(there) = self.off(g, &q) else { return vec![f64::NAN; p.len()] };
            columns.push(there.iter().zip(&here).map(|(a, b)| a - b).collect::<Vec<f64>>());
        }
        // what a column has for itself, beside all the others
        (0..p.len()).map(|i| {
            let others: Vec<Vec<f64>> = columns.iter().enumerate().filter(|c| c.0 != i).map(|c| c.1.clone()).collect();
            let mut own = columns[i].clone();
            for _ in 0..2 {
                let x = least(&others, &own);
                own = (0..own.len()).map(|k| own[k] - others.iter().zip(&x).map(|(c, x)| c[k] * x).sum::<f64>()).collect();
            }
            (each / squares(&own)).sqrt()
        }).collect()
    }
}

fn squares(r: &[f64]) -> f64 {
    r.iter().map(|x| x * x).sum()
}
fn clamp(p: &mut [f64], limits: &[Limits]) {
    p.iter_mut().zip(limits).for_each(|(x, l)| *x = x.max(l.0).min(l.1));
}
/// of two equally good answers the one nearer to where the search begins, with 1 for everything
fn simpler(a: &[f64], b: &[f64], hard: &[usize]) -> bool {
    let far = |p: &[f64]| p.iter().map(|x| (x - 1.0) * (x - 1.0)).sum::<f64>().sqrt();
    let (x, y) = (far(a), far(b));
    if (x - y).abs() > 1e-6 * (x + y) {
        return x < y;
    }
    hard.iter().find(|&&i| (a[i] - b[i]).abs() > 1e-6 * (x + y)).is_some_and(|&i| a[i] > b[i])
}
/// the numbers with which the columns come closest to y, the first columns first; 0 for one that brings nothing new
fn least(columns: &[Vec<f64>], y: &[f64]) -> Vec<f64> {
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let n = columns.len();
    let (mut q, mut r): (Vec<Vec<f64>>, Vec<Vec<f64>>) = (vec![], vec![vec![0.0; n]; n]);
    let mut there = vec![false; n];
    for (j, c) in columns.iter().enumerate() {
        let mut v = c.clone();
        let size = squares(&v).sqrt();
        for _ in 0..2 {
            for i in 0..j {
                if there[i] {
                    let x = dot(&q[i], &v);
                    r[i][j] += x;
                    v.iter_mut().zip(&q[i]).for_each(|(v, q)| *v -= x * q);
                }
            }
        }
        let rest = squares(&v).sqrt();
        there[j] = rest > 1e-11 * size && rest > 0.0;
        if there[j] {
            r[j][j] = rest;
            v.iter_mut().for_each(|v| *v /= rest);
        }
        q.push(v);
    }
    let mut left = y.to_vec();
    let mut b = vec![0.0; n];
    for i in (0..n).filter(|&i| there[i]) {
        b[i] = dot(&q[i], &left);
        left.iter_mut().zip(&q[i]).for_each(|(l, q)| *l -= b[i] * q);
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev().filter(|&i| there[i]) {
        x[i] = (b[i] - (i + 1..n).map(|j| r[i][j] * x[j]).sum::<f64>()) / r[i][i];
    }
    x
}
/// a step along `pull`, the shorter the stronger it is damped
fn damped(slopes: &[Vec<f64>], free: &[usize], pull: &[f64], damp: f64) -> Vec<f64> {
    let n = free.len();
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let size: Vec<f64> = free.iter().map(|&k| dot(&slopes[k], &slopes[k]).sqrt()).collect();
    let mut m: Vec<Vec<f64>> = (0..n).map(|i| {
        let mut row: Vec<f64> = (0..n).map(|j| dot(&slopes[free[i]], &slopes[free[j]]) / (size[i] * size[j])).collect();
        row[i] += damp;
        row.push(pull[free[i]] / size[i]);
        row
    }).collect();
    for i in 0..n {
        let k = (i..n).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs())).unwrap();
        m.swap(i, k);
        if m[i][i] == 0.0 {
            continue;
        }
        for k in 0..n {
            if k != i {
                let f = m[k][i] / m[i][i];
                let row = m[i].clone();
                m[k].iter_mut().zip(&row).for_each(|(a, b)| *a -= f * b);
            }
        }
    }
    (0..n).map(|i| if m[i][i] == 0.0 { 0.0 } else { m[i][n] / m[i][i] / size[i] }).collect()
}

#[cfg(test)]
mod tests {
    use crate::graph::Graph;
    use serde_json::{json, Value as Json};

    /// Which regressions Desmos draws, and places its line goes through in a window of 800x500 (tests/fitted.json).
    #[test]
    fn drawn_as_in_desmos() {
        let all: Vec<Json> = serde_json::from_str(include_str!("../tests/fitted.json")).unwrap();
        for c in &all {
            let state = json!({ "graph": { "viewport": { "xmin": -10, "xmax": 10, "ymin": -6.25, "ymax": 6.25 } }, "expressions": { "list": c["list"] } });
            let mut g = Graph::load(&state, (800.0, 500.0)).unwrap();
            let lines: Vec<Vec<[f64; 2]>> = g.curves(c["item"].as_u64().unwrap() as usize, &mut vec![]).unwrap_or_default().iter().flat_map(|d| d.lines.clone()).filter(|l| l.len() > 1).collect();
            let through = c["through"].as_array().unwrap();
            assert_eq!(lines.is_empty(), through.is_empty(), "{}", c["name"]);
            for p in through {
                let (x, y) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
                let pixels = |p: [f64; 2]| [(p[0] + 10.0) * 40.0 - x, (6.25 - p[1]) * 40.0 - y];
                let off = lines.iter().flat_map(|l| l.windows(2)).map(|l| {
                    let (a, b) = (pixels(l[0]), pixels(l[1]));
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let t = (-(a[0] * dx + a[1] * dy) / (dx * dx + dy * dy).max(1e-300)).clamp(0.0, 1.0);
                    (a[0] + t * dx).hypot(a[1] + t * dy)
                }).fold(f64::MAX, f64::min);
                assert!(off < 0.5, "{}: {off} pixels off at {x}, {y}", c["name"]);
            }
        }
    }
}
