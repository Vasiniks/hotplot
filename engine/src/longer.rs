//! Slopes of functions that are first written out in simpler ones: statistics, distributions, `mod`, `nCr`, `hypot` ...
use crate::graph::Graph;
use crate::num::{self, NAN, ONE, ZERO};
use crate::parse::{Ast, Cmp, Error, Fun, Name, Op};
use crate::slope::{add, div, extra, f, is_still, k, mul, neg, pow, slope, Known};

type R<T> = Result<T, Error>;

fn int(n: i64) -> Ast {
    k(num::int(n as usize))
}
fn sub(a: Ast, b: Ast) -> Ast {
    add(a, neg(b))
}
fn at(l: &Ast, places: Ast) -> Ast {
    Ast::At(l.clone().into(), vec![places])
}
fn when(a: Ast, how: Cmp, b: Ast, yes: Ast, no: Ast) -> Ast {
    Ast::When(vec![(Ast::Compare(vec![a, b], vec![how]), Some(yes))], Some(no.into()))
}
fn exp(a: Ast) -> Ast {
    f(Fun::Exp, a)
}
fn floor(a: Ast) -> Ast {
    f(Fun::Floor, a)
}
fn fact(a: Ast) -> Ast {
    Ast::Fact(a.into())
}
fn length(l: &Ast) -> Ast {
    f(Fun::Length, l.clone())
}
fn total(l: Ast) -> Ast {
    f(Fun::Total, l)
}

/// a distribution that is written out: its function and what it is given
struct Dist {
    name: &'static str,
    p: Vec<Ast>,
}
fn dist(name: &'static str, p: &[Ast]) -> Dist {
    let mut p = p.to_vec();
    let usual: &[f64] = match name { "normaldist" | "uniformdist" => &[0.0, 1.0], "tdist" => &[1.0, 0.0, 1.0], "binomialdist" => &[1.0, 0.5], "geodist" => &[0.5], _ => &[] };
    p.extend(usual.iter().skip(p.len()).map(|&x| k(num::float(x))));
    Dist { name, p }
}
/// D, or what D stands for
fn written_out(g: &Graph, a: &Ast) -> Option<Dist> {
    match a {
        Ast::Dot(a) | Ast::Called(_, a) => written_out(g, a),
        Ast::Extra(e, args) if crate::extra::ALL[*e].name.ends_with("dist") => Some(dist(crate::extra::ALL[*e].name, args)),
        Ast::Name(n) if !g.own.contains(n) => written_out(g, &g.formula(*n).ok()?.0),
        Ast::Call(n, args) => {
            let (body, params) = g.formula(*n).ok()?;
            let binds: Vec<(Name, Ast)> = params?.into_iter().zip(args.iter().cloned()).collect();
            let mut d = written_out(g, &body)?;
            d.p.iter_mut().for_each(|p| *p = Ast::With(p.clone().into(), binds.clone()));
            Some(d)
        }
        _ => None,
    }
}

impl Dist {
    fn itself(&self) -> Ast {
        extra(self.name, self.p.clone())
    }
    fn is_even(&self) -> bool {
        matches!(self.name, "normaldist" | "tdist" | "uniformdist" | "chisqdist")
    }
    /// what each value weighs
    fn weights(&self) -> Ast {
        self.p.get(1).cloned().unwrap_or_else(|| Ast::Op(Op::Add, Ast::Op(Op::Mul, k(ZERO).into(), self.p[0].clone().into()).into(), k(ONE).into()))
    }
    fn share(&self, of: Ast) -> Ast {
        div(total(mul(self.weights(), of)), total(self.weights()))
    }
    fn mean(&self) -> Ast {
        let p = |i: usize| self.p[i].clone();
        match self.name {
            "tdist" => p(1),
            "uniformdist" => div(add(p(0), p(1)), int(2)),
            "binomialdist" => mul(p(0), p(1)),
            "geodist" => div(k(ONE), p(0)),
            "discretedist" => self.share(p(0)),
            _ => p(0),
        }
    }
    fn var(&self) -> Ast {
        let p = |i: usize| self.p[i].clone();
        match self.name {
            "normaldist" => pow(p(1), int(2)),
            "tdist" => when(p(0), Cmp::Gt, int(2), mul(pow(p(2), int(2)), div(p(0), sub(p(0), int(2)))), k(NAN)),
            "uniformdist" => div(pow(sub(p(1), p(0)), int(2)), int(12)),
            "binomialdist" => mul(mul(p(0), p(1)), sub(k(ONE), p(1))),
            "geodist" => div(sub(k(ONE), p(0)), pow(p(0), int(2))),
            "chisqdist" => mul(int(2), p(0)),
            "discretedist" => self.share(pow(sub(p(0), self.mean()), int(2))),
            _ => p(0),
        }
    }
    fn pdf(&self, x: Ast, known: &Known) -> Ast {
        let p = |i: usize| self.p[i].clone();
        let still = is_still(&p(0), known);
        match self.name {
            "normaldist" => {
                let z = div(sub(x, p(0)), p(1));
                div(exp(neg(div(pow(z, int(2)), int(2)))), mul(p(1), k(num::float((2.0 * std::f64::consts::PI).sqrt()))))
            }
            "tdist" => {
                let z = div(sub(x, p(1)), p(2));
                let half = |by: i64| div(sub(p(0), int(by)), int(2));
                // the factorials of a large number are too much; still, they aren't needed
                let top = if still { extra("pdf", vec![extra("tdist", vec![p(0)]), k(ZERO)]) } else { div(div(fact(half(1)), fact(half(2))), f(Fun::Sqrt, mul(k(num::float(std::f64::consts::PI)), p(0)))) };
                div(mul(top, pow(add(k(ONE), div(pow(z, int(2)), p(0))), neg(div(add(p(0), k(ONE)), int(2))))), p(2))
            }
            "chisqdist" => {
                let half = div(p(0), int(2));
                let top = if still { mul(extra("pdf", vec![self.itself(), k(ONE)]), exp(k(num::float(0.5)))) } else { div(k(ONE), mul(pow(int(2), half.clone()), fact(sub(half.clone(), k(ONE))))) };
                when(x.clone(), Cmp::Lt, k(ZERO), k(ZERO), mul(mul(top, pow(x.clone(), sub(half, k(ONE)))), exp(neg(div(x, int(2))))))
            }
            "uniformdist" => when(p(0), Cmp::Le, x.clone(), when(x, Cmp::Le, p(1), div(k(ONE), sub(p(1), p(0))), k(ZERO)), k(ZERO)),
            "poissondist" => div(mul(pow(p(0), x.clone()), exp(neg(p(0)))), fact(x)),
            "binomialdist" => mul(mul(extra("nCr", vec![p(0), x.clone()]), pow(p(1), x.clone())), pow(sub(k(ONE), p(1)), sub(p(0), x))),
            "geodist" => mul(p(0), pow(sub(k(ONE), p(0)), sub(x, k(ONE)))),
            _ => self.share(when(p(0), Cmp::Eq, x, k(ONE), k(ZERO))),
        }
    }
    /// The slope of the sum up to x. Undefined where Desmos has none: along single values, and along what shapes t and chi-square.
    fn cdf_slope(&self, x: &Ast, known: &mut Known, g: &mut Graph) -> R<Ast> {
        let p = |i: usize| self.p[i].clone();
        let shape_moves = !is_still(&p(0), known);
        let x_moves = !is_still(x, known);
        let up = floor(x.clone());
        let mut along = |a: Ast| slope(&a, known, g);
        Ok(match self.name {
            "normaldist" => {
                let z = div(sub(x.clone(), p(0)), p(1));
                mul(along(z.clone())?, extra("pdf", vec![extra("normaldist", vec![]), z]))
            }
            "tdist" if shape_moves => k(NAN),
            "tdist" => {
                let z = div(sub(x.clone(), p(1)), p(2));
                mul(along(z.clone())?, extra("pdf", vec![extra("tdist", vec![p(0)]), z]))
            }
            "chisqdist" if shape_moves => k(NAN),
            "chisqdist" => mul(along(x.clone())?, extra("pdf", vec![self.itself(), x.clone()])),
            "uniformdist" => {
                let share = div(sub(x.clone(), p(0)), sub(p(1), p(0)));
                along(when(x.clone(), Cmp::Le, p(0), k(ZERO), when(x.clone(), Cmp::Ge, p(1), k(ONE), share)))?
            }
            "discretedist" => along(self.share(when(p(0), Cmp::Le, x.clone(), k(ONE), k(ZERO))))?,
            _ if x_moves => k(NAN),
            "poissondist" => neg(mul(along(p(0))?, extra("pdf", vec![self.itself(), up]))),
            "binomialdist" if shape_moves => k(NAN),
            "binomialdist" => neg(mul(mul(p(0), along(p(1))?), extra("pdf", vec![extra("binomialdist", vec![sub(p(0), k(ONE)), p(1)]), up]))),
            _ => along(when(up.clone(), Cmp::Lt, k(ONE), k(ZERO), neg(pow(sub(k(ONE), p(0)), up))))?,
        })
    }
    /// the slope of the place where the sum reaches q
    fn inverse_slope(&self, q: &Ast, known: &mut Known, g: &mut Graph) -> R<Option<Ast>> {
        let p = |i: usize| self.p[i].clone();
        let shape_moves = !is_still(&p(0), known);
        let inverse = |d: Ast| extra("inversecdf", vec![d, q.clone()]);
        let straight = |d: Ast, dq: Ast| div(dq, extra("pdf", vec![d.clone(), inverse(d)]));
        let dq = slope(q, known, g)?;
        let (from, by, plain) = match self.name {
            "normaldist" => (p(0), p(1), extra("normaldist", vec![])),
            "tdist" if !shape_moves => (p(1), p(2), extra("tdist", vec![p(0)])),
            "chisqdist" if !shape_moves => return Ok(Some(straight(self.itself(), dq))),
            "uniformdist" => return slope(&add(p(0), mul(q.clone(), sub(p(1), p(0)))), known, g).map(Some),
            // all the same weight: the values in order
            "discretedist" if self.p.len() == 1 && !shape_moves => return Ok(Some(k(ZERO))),
            "discretedist" if self.p.len() == 1 => {
                let place = Ast::Fn(Fun::Max, vec![f(Fun::Ceil, mul(q.clone(), length(&p(0)))), k(ONE)], 0);
                return slope(&at(&f(Fun::Sort, p(0)), place), known, g).map(Some);
            }
            "discretedist" => return Ok(if shape_moves { None } else { Some(k(ZERO)) }),
            _ => return Ok(Some(k(NAN))),
        };
        let (dfrom, dby) = (slope(&from, known, g)?, slope(&by, known, g)?);
        Ok(Some(add(add(dfrom, mul(dby, inverse(plain.clone()))), mul(by, straight(plain, dq)))))
    }
}

/// None: this function is none of these
pub fn longer(name: &str, args: &[Ast], places: u32, known: &mut Known, g: &mut Graph) -> R<Option<Ast>> {
    let two = || int(2);
    let arg = |i: usize| args[i].clone();
    // min(a,b,c) is min([a,b,c])
    let many = matches!(name, "min" | "max" | "median" | "mad" | "total" | "mean" | "stdev" | "stdevp" | "var" | "varp" | "count" | "length" | "gcd" | "lcm") && args.len() > 1;
    let list = if many { Ast::List(args.to_vec()) } else { args.first().cloned().unwrap_or(Ast::List(vec![])) };
    let on_dist = match name { "pdf" | "cdf" | "inversecdf" | "quantile" | "mean" | "median" | "stdev" | "var" => args.first().and_then(|a| written_out(g, a)), _ => None };
    if let Some(d) = on_dist {
        let long = match (name, args.len()) {
            ("pdf", 2) if !d.is_even() && d.name != "discretedist" && !is_still(&args[1], known) => k(NAN),
            ("pdf", 2) => return slope(&d.pdf(arg(1), known), known, g).map(Some),
            ("cdf", 2) => d.cdf_slope(&args[1], known, g)?,
            ("cdf", 3) => {
                // the smaller end first
                let (a, b) = (arg(1), arg(2));
                let (mut da, db) = (d.cdf_slope(&a, known, g)?, d.cdf_slope(&b, known, g)?);
                let mut turned = (db.clone(), da.clone());
                if !d.is_even() {
                    // the first value counts as well
                    let mut whole = |a: &Ast| -> R<Ast> { longer("pdf", &[args[0].clone(), a.clone()], 0, known, g).map(|x| x.unwrap()) };
                    let (pa, pb) = (whole(&f(Fun::Ceil, a.clone()))?, whole(&f(Fun::Ceil, b.clone()))?);
                    let before = |da: Ast, a: &Ast, pa: Ast| when(a.clone(), Cmp::Eq, floor(a.clone()), sub(da.clone(), pa), da);
                    da = before(da, &a, pa);
                    turned.0 = before(turned.0, &b, pb);
                }
                when(a, Cmp::Le, b, sub(db, da), sub(turned.1, turned.0))
            }
            ("inversecdf" | "quantile", 2) => return d.inverse_slope(&args[1], known, g),
            ("median", 1) => match d.name {
                "normaldist" | "tdist" | "uniformdist" => return slope(&d.mean(), known, g).map(Some),
                _ => return d.inverse_slope(&k(num::float(0.5)), known, g),
            },
            ("mean", 1) => return slope(&d.mean(), known, g).map(Some),
            ("var", 1) => return slope(&d.var(), known, g).map(Some),
            ("stdev", 1) => return slope(&if d.name == "normaldist" { d.p[1].clone() } else { f(Fun::Sqrt, d.var()) }, known, g).map(Some),
            _ => return Ok(None),
        };
        return Ok(Some(long));
    }
    let of = |d: Dist, what: &str, more: &[Ast]| extra(what, [&[d.itself()], more].concat());
    let long = match (name, args.len()) {
        ("hypot", 2) => f(Fun::Sqrt, add(pow(arg(0), two()), pow(arg(1), two()))),
        ("rtxsqpone", 1) => f(Fun::Sqrt, add(pow(arg(0), two()), k(ONE))),
        ("rtxsqmone", 1) => f(Fun::Sqrt, sub(pow(arg(0), two()), k(ONE))),
        ("factorial", 1) => fact(arg(0)),
        ("nthroot", 2) => pow(arg(0), div(k(ONE), arg(1))),
        ("logbase", 2) => div(f(Fun::Ln, arg(0)), f(Fun::Ln, arg(1))),
        ("log", 2) => div(f(Fun::Ln, arg(0)), f(Fun::Ln, arg(1))),
        ("mod", 2) => sub(arg(0), mul(arg(1), floor(div(arg(0), arg(1))))),
        ("round", 2) | ("count" | "length", _) => return Ok(Some(k(ZERO))),
        ("gcd" | "lcm", _) | ("spearman", 2) | ("invT", 2) => return Ok(Some(k(NAN))),
        ("nCr" | "nPr", 2) => {
            let (n, r) = (arg(0), arg(1));
            let psi = |x: Ast| extra("polyGamma", vec![k(ZERO), x]);
            let (dn, dr) = (slope(&n, known, g)?, slope(&r, known, g)?);
            let rest = psi(add(sub(n.clone(), r.clone()), k(ONE)));
            let along_r = if name == "nCr" { sub(rest.clone(), psi(add(r.clone(), k(ONE)))) } else { rest.clone() };
            let shares = add(mul(dn, sub(psi(add(n.clone(), k(ONE))), rest)), mul(dr, along_r));
            return Ok(Some(mul(extra(name, vec![n, r]), shares)));
        }
        ("polyGamma", 2) if !is_still(&args[0], known) => return Ok(Some(k(NAN))),
        ("polyGamma", 2) => return Ok(Some(mul(slope(&args[1], known, g)?, extra("polyGamma", vec![add(arg(0), k(ONE)), arg(1)])))),
        ("total" | "mean" | "stdev" | "stdevp" | "var" | "varp", _) if many => match Fun::find(name) {
            Some(h) => f(h, list),
            None => extra(name, vec![list]),
        },
        // of a sorted list the place in the unsorted one
        ("min", _) if many || args.len() == 1 => at(&list, extra("argmin", vec![list.clone()])),
        ("max", _) if many || args.len() == 1 => at(&list, extra("argmax", vec![list.clone()])),
        ("sort", n) => at(&args[0], add(extra("sortPerm", vec![arg(n - 1)]), k(ONE))),
        ("unique", 1) => at(&args[0], add(extra("uniquePerm", vec![arg(0)]), k(ONE))),
        ("shuffle", 1) => return Ok(Some(Ast::Fn(Fun::Shuffle, vec![slope(&args[0], known, g)?], places))),
        ("repeat", 2) => return Ok(Some(Ast::Fn(Fun::Repeat, vec![slope(&args[0], known, g)?, arg(1)], places))),
        ("quartile", 2) if !is_still(&args[1], known) => return Ok(Some(k(NAN))),
        ("median", _) | ("quartile", 2) => {
            let q = if name == "median" { two() } else { arg(1) };
            let one = |which: &str| at(&list, extra(which, vec![list.clone(), q.clone()]));
            div(add(one("lowerQuartileIndex"), one("upperQuartileIndex")), two())
        }
        ("quantile" | "inversecdf", 2) => {
            let one = |which: &str| at(&list, extra(which, vec![list.clone(), arg(1)]));
            let (a, b) = (one("lowerQuantileIndex"), one("upperQuantileIndex"));
            let place = mul(arg(1), sub(length(&list), k(ONE)));
            add(a.clone(), mul(sub(b, a), sub(place.clone(), floor(place))))
        }
        ("mad", _) => f(Fun::Mean, f(Fun::Abs, sub(list.clone(), f(Fun::Mean, list)))),
        ("cov" | "covp", 2) => {
            let of = |a: Ast, b: Ast| extra(name, vec![a, b]);
            let mut one = |i: usize| -> R<Option<Ast>> { if is_still(&args[i], known) { Ok(None) } else { slope(&args[i], known, g).map(Some) } };
            let (da, db) = (one(0)?, one(1)?);
            return Ok(Some(add(da.map_or(k(ZERO), |d| of(d, arg(1))), db.map_or(k(ZERO), |d| of(arg(0), d)))));
        }
        // Desmos divides by the spreads of whole populations here, though the value itself has the others: 1.5 times too much for 3 values
        ("corr", 2) => div(extra("cov", vec![arg(0), arg(1)]), mul(extra("stdevp", vec![arg(0)]), extra("stdevp", vec![arg(1)]))),
        ("invNorm", 1) => of(dist("normaldist", &[]), "inversecdf", args),
        ("invChisq", 2) => of(dist("chisqdist", &args[1..]), "inversecdf", &args[..1]),
        ("normalpdf", _) => of(dist("normaldist", &args[1..]), "pdf", &args[..1]),
        ("tpdf", 2) => of(dist("tdist", &args[1..]), "pdf", &args[..1]),
        ("chisqpdf", 2) => of(dist("chisqdist", &args[1..]), "pdf", &args[..1]),
        ("poissonpdf", 2) => of(dist("poissondist", &args[1..]), "pdf", &args[..1]),
        ("geopdf", 2) => of(dist("geodist", &args[1..]), "pdf", &args[..1]),
        ("binompdf", 2..) => return Ok(Some(k(NAN))),
        ("uniformpdf", _) => of(dist("uniformdist", &args[1..]), "pdf", &args[..1]),
        ("normalcdf", 2..) => of(dist("normaldist", &args[2..]), "cdf", &args[..2]),
        ("tcdf", 5) => of(dist("tdist", &args[2..]), "cdf", &args[..2]),
        ("chisqcdf", 3) => of(dist("chisqdist", &args[2..]), "cdf", &args[..2]),
        ("poissoncdf", 3) => of(dist("poissondist", &args[2..]), "cdf", &args[..2]),
        ("geocdf", 3) => of(dist("geodist", &args[2..]), "cdf", &args[..2]),
        ("binomcdf", 3..) => of(dist("binomialdist", &args[2..]), "cdf", &args[..2]),
        ("uniformcdf", 4) => when(arg(2), Cmp::Le, arg(3), of(dist("uniformdist", &args[2..]), "cdf", &args[..2]), k(NAN)),
        ("uniformcdf", 3) => when(arg(2), Cmp::Le, k(ONE), of(dist("uniformdist", &args[2..]), "cdf", &args[..2]), k(NAN)),
        ("uniformcdf", 2) => of(dist("uniformdist", &args[2..]), "cdf", &args[..2]),
        _ => return Ok(None),
    };
    slope(&long, known, g).map(Some)
}
