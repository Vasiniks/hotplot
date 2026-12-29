//! The slope of a function, f'(x): its formula differentiated as a tree.
use crate::num::{self, Num, NAN, ONE, ZERO};
use crate::graph::Graph;
use crate::parse::{unknown, Ast, Big, Error, Fun, Name, Op};

type R<T> = Result<T, Error>;
/// names with a slope other than 0, and the name of that slope (None: it is 1)
pub type Known = Vec<(Name, Option<Name>)>;

pub fn k(n: Num) -> Ast {
    Ast::Num(n)
}
fn is(a: &Ast, n: Num) -> bool {
    matches!(a, Ast::Num(m) if *m == n)
}
pub fn add(a: Ast, b: Ast) -> Ast {
    if is(&a, ZERO) { b } else if is(&b, ZERO) { a } else { Ast::Op(Op::Add, a.into(), b.into()) }
}
pub fn mul(a: Ast, b: Ast) -> Ast {
    if is(&a, ZERO) || is(&b, ZERO) { k(ZERO) } else if is(&a, ONE) { b } else if is(&b, ONE) { a } else { Ast::Op(Op::Mul, a.into(), b.into()) }
}
pub fn div(a: Ast, b: Ast) -> Ast {
    if is(&a, ZERO) { a } else { Ast::Op(Op::Div, a.into(), b.into()) }
}
pub fn neg(a: Ast) -> Ast {
    if is(&a, ZERO) { a } else { Ast::Neg(a.into()) }
}
pub fn pow(a: Ast, b: Ast) -> Ast {
    if is(&b, ONE) { a } else { Ast::Op(Op::Pow, a.into(), b.into()) }
}
pub fn f(f: Fun, a: Ast) -> Ast {
    Ast::Fn(f, vec![a], 0)
}

pub fn extra(name: &str, args: Vec<Ast>) -> Ast {
    Ast::Extra(crate::extra::find(name).unwrap(), args)
}
/// nothing in it moves
pub fn is_still(a: &Ast, known: &[(Name, Option<Name>)]) -> bool {
    let mut read = std::collections::HashSet::new();
    crate::graph::names_in(a, &mut vec![], &mut read);
    !known.iter().any(|k| read.contains(&k.0))
}

/// the slope of a function that takes or gives an angle, when angles count in degrees
fn in_degrees(slope: Ast, name: &str, g: &Graph) -> Ast {
    const TAKE: [&str; 6] = ["sin", "cos", "tan", "cot", "sec", "csc"];
    let one = std::f64::consts::PI / 180.0;
    match name {
        _ if !g.degrees => slope,
        n if TAKE.contains(&n) => mul(slope, k(num::float(one))),
        n if n.strip_prefix("arc").is_some_and(|n| TAKE.contains(&n)) => mul(slope, Ast::Degree(k(num::float(1.0 / one)).into())),
        _ => slope,
    }
}

pub fn slope(a: &Ast, known: &mut Known, g: &mut Graph) -> R<Ast> {
    // ln(-1) is undefined, but it stands still
    if matches!(a, Ast::Fn(..) | Ast::Extra(..) | Ast::At(..) | Ast::Op(..) | Ast::Dot(_)) && matches!(g.literal(a), Some(crate::value::Val::Num(_))) {
        return Ok(k(ZERO));
    }
    Ok(match a {
        Ast::Num(n) => k(if n.v().is_nan() { *n } else { ZERO }),
        Ast::Name(n) => match known.iter().rev().find(|x| x.0 == *n) {
            Some((_, None)) => k(ONE),
            Some((_, Some(d))) => Ast::Name(*d),
            None => {
                // a definition that hangs on what moves: its own formula
                if hangs(g, *n, known) {
                    let (ast, _) = g.formula(*n)?;
                    let mut seen: Vec<_> = known.iter().filter(|x| !g.own.contains(&x.0)).copied().collect();
                    return slope(&ast, &mut seen, g);
                }
                Ast::Op(Op::Mul, k(ZERO).into(), Ast::Name(*n).into()) // 0, (0,0) or a list of them
            }
        },
        Ast::Op(op, a, b) => {
            let (da, db) = (slope(a, known, g)?, slope(b, known, g)?);
            let (a, b) = ((**a).clone(), (**b).clone());
            match op {
                Op::Add => add(da, db),
                Op::Sub => add(da, neg(db)),
                Op::Mul | Op::Beside => add(mul(da, b), mul(a, db)),
                Op::Cross => {
                    let cross = |a: Ast, b: Ast| if is(&a, ZERO) || is(&b, ZERO) || is(&a, ONE) || is(&b, ONE) { mul(a, b) } else { Ast::Op(Op::Cross, a.into(), b.into()) };
                    add(cross(da, b), cross(a, db))
                }
                Op::Of => div(add(mul(da, b), mul(a, db)), k(num::int(100))),
                Op::Div => add(div(da, b.clone()), neg(div(mul(a, db), pow(b, k(num::int(2)))))),
                Op::Pow => {
                    let first = match &b {
                        Ast::Num(n) => mul(mul(b.clone(), pow(a.clone(), k(n.sub(ONE)))), da),
                        _ => mul(mul(b.clone(), pow(a.clone(), Ast::Op(Op::Sub, b.clone().into(), k(ONE).into()))), da),
                    };
                    let second = if is(&db, ZERO) { db } else { mul(mul(pow(a.clone(), b), f(Fun::Ln, a)), db) };
                    add(first, second)
                }
            }
        }
        Ast::Neg(a) => neg(slope(a, known, g)?),
        Ast::List(xs) if xs.iter().any(|x| matches!(x, Ast::Range(..))) && is_still(a, known) => Ast::Op(Op::Mul, k(ZERO).into(), a.clone().into()),
        Ast::List(xs) => Ast::List(each(xs, known, g)?),
        Ast::Group(xs) | Ast::Bare(xs) => Ast::Group(each(xs, known, g)?),
        Ast::At(l, i) => Ast::At(slope(l, known, g)?.into(), i.clone()),
        Ast::Matrix(rows) => Ast::Matrix(rows.iter().map(|r| each(r, known, g)).collect::<R<_>>()?),
        Ast::Cell(m, r, c) => Ast::Cell(slope(m, known, g)?.into(), r.clone(), c.clone()),
        Ast::Transposed(m, t) => Ast::Transposed(slope(m, known, g)?.into(), *t),
        Ast::Dot(a) | Ast::Called(_, a) => slope(a, known, g)?,
        Ast::Degree(a) if g.degrees => Ast::Degree(slope(a, known, g)?.into()),
        Ast::Degree(a) => mul(slope(a, known, g)?, k(num::float(std::f64::consts::PI / 180.0))),
        Ast::Diff(a, n) => {
            let inner = along(g, a, *n)?;
            slope(&inner, known, g)?
        }
        Ast::For(body, binds) => {
            // the lists move too: each name has a slope of its own
            if binds.iter().all(|b| is_still(&b.1, known)) {
                let moved = known.iter().filter(|x| !binds.iter().any(|b| b.0 == x.0)).copied().collect::<Vec<_>>();
                return Ok(Ast::For(slope(body, &mut moved.clone(), g)?.into(), binds.clone()));
            }
            return unknown("the slope of a list whose `for` moves");
        }
        Ast::Member(a, y) => Ast::Member(slope(a, known, g)?.into(), *y),
        Ast::When(cases, other) => {
            let mut c = vec![];
            for (q, v) in cases {
                c.push((q.clone(), Some(match v { Some(v) => slope(v, known, g)?, None => k(ZERO) })));
            }
            Ast::When(c, match other { Some(o) => Some(slope(o, known, g)?.into()), None => None })
        }
        Ast::With(body, binds) => {
            let mut all = vec![];
            let mut inner = vec![];
            for (n, v) in binds {
                let d = g.names.id(&format!("{}'", g.names.list[*n as usize]));
                all.push((*n, v.clone()));
                all.push((d, slope(v, known, g)?));
                inner.push((*n, Some(d)));
            }
            let n = known.len();
            known.extend(inner);
            let body = slope(body, known, g);
            known.truncate(n);
            Ast::With(body?.into(), all)
        }
        Ast::Slope(h, args, times) if args.len() == 1 => {
            let d = slope(&args[0], known, g)?;
            mul(Ast::Slope(*h, args.clone(), times + 1), d)
        }
        Ast::Call(h, args) => {
            let mut all = k(ZERO);
            for (i, x) in args.iter().enumerate() {
                let d = slope(x, known, g)?;
                if is(&d, ZERO) || is_still(x, known) && !names_of(x).iter().any(|n| hangs(g, *n, known)) {
                    continue;
                }
                let part = g.part_of(*h, i)?;
                all = add(all, mul(Ast::Call(part, args.clone()), d));
            }
            // what the function reads besides its arguments
            for (n, to) in known.clone() {
                if hangs(g, *h, &[(n, to)]) {
                    let part = g.moved_by(*h, n)?;
                    let d = to.map_or(k(ONE), Ast::Name);
                    all = add(all, mul(Ast::Call(part, args.clone()), d));
                }
            }
            if is(&all, ZERO) { Ast::Op(Op::Mul, k(ZERO).into(), a.clone().into()) } else { all }
        }
        Ast::Big(Big::Sum, body, v) => Ast::Big(Big::Sum, slope(body, known, g)?.into(), v.clone()),
        Ast::Big(Big::Integral, body, v) => {
            // the two ends move, and what is below the curve changes
            let end = |x: &Ast, known: &mut Vec<(Name, Option<Name>)>, g: &mut Graph| -> R<Ast> {
                let d = slope(x, known, g)?;
                Ok(mul(Ast::With(body.clone(), vec![(v.0, x.clone())]), d))
            };
            let (from, to) = (end(&v.1, known, g)?, end(&v.2, known, g)?);
            let ends = add(to, neg(from));
            let mut read = std::collections::HashSet::new();
            crate::graph::names_in(body, &mut vec![v.0], &mut read);
            if !known.iter().any(|k| read.contains(&k.0)) {
                return Ok(ends);
            }
            add(ends, Ast::Big(Big::Integral, slope(body, known, g)?.into(), v.clone()))
        }
        Ast::Big(Big::Product, body, v) => {
            // (the product) times the sum of each factor's share
            let d = slope(body, known, g)?;
            mul(a.clone(), Ast::Big(Big::Sum, div(d, (**body).clone()).into(), v.clone()))
        }
        Ast::Fn(..) | Ast::Extra(..) if is_still(a, known) && !names_of(a).iter().any(|n| hangs(g, *n, known)) => Ast::Op(Op::Mul, k(ZERO).into(), a.clone().into()),
        Ast::Fact(a) => mul(mul(Ast::Fact(a.clone()), extra("polyGamma", vec![k(ZERO), Ast::Op(Op::Add, a.clone(), k(ONE).into())])), slope(a, known, g)?),
        Ast::Fn(..) | Ast::Extra(..) => {
            let (name, args, places) = match a {
                Ast::Fn(h, args, places) => (h.text(), args, *places),
                Ast::Extra(h, args) => (crate::extra::ALL[*h].name, args, 0),
                _ => unreachable!(),
            };
            match crate::longer::longer(name, args, places, known, g)? {
                Some(d) => d,
                None => of_function(a, known, g)?,
            }
        }
        _ => return unknown("the slope of this formula"),
    })
}
fn of_function(a: &Ast, known: &mut Known, g: &mut Graph) -> R<Ast> {
    Ok(match a {
        Ast::Fn(h, args, _) if args.len() == 1 => {
            let x = args[0].clone();
            let d = slope(&x, known, g)?;
            let outer = match h {
                Fun::Sin => f(Fun::Cos, x),
                Fun::Cos => neg(f(Fun::Sin, x)),
                Fun::Tan => pow(f(Fun::Sec, x), k(num::int(2))),
                Fun::Sec => mul(f(Fun::Sec, x.clone()), f(Fun::Tan, x)),
                Fun::Csc => neg(mul(f(Fun::Csc, x.clone()), f(Fun::Cot, x))),
                Fun::Cot => neg(pow(f(Fun::Csc, x), k(num::int(2)))),
                Fun::Sinh => f(Fun::Cosh, x),
                Fun::Cosh => f(Fun::Sinh, x),
                Fun::Tanh => div(k(ONE), pow(f(Fun::Cosh, x), k(num::int(2)))),
                Fun::Arctan => div(k(ONE), add(k(ONE), pow(x, k(num::int(2))))),
                Fun::Arcsin | Fun::Arccos => {
                    let y = div(k(ONE), f(Fun::Sqrt, add(k(ONE), neg(pow(x, k(num::int(2)))))));
                    if *h == Fun::Arcsin { y } else { neg(y) }
                }
                Fun::Exp => f(Fun::Exp, x),
                Fun::Ln if g.names.complex => extra(" z", vec![div(k(ONE), x)]),
                Fun::Ln => div(k(ONE), x),
                Fun::Log => div(k(ONE), mul(x, k(num::float(std::f64::consts::LN_10)))),
                Fun::Sqrt => div(k(ONE), mul(k(num::int(2)), f(Fun::Sqrt, x))),
                Fun::Abs => f(Fun::Sign, x),
                Fun::Floor | Fun::Ceil | Fun::Round | Fun::Sign => k(ZERO),
                Fun::Total | Fun::Mean => return Ok(f(*h, d)),
                _ => return unknown(format!("the slope of {}()", h.text())),
            };
            mul(in_degrees(outer, h.text(), g), d)
        }
        Ast::Extra(h, args) if args.len() == 1 => {
            let x = args[0].clone();
            let d = slope(&x, known, g)?;
            let same = |n: &str| extra(n, vec![x.clone()]);
            let square = pow(x.clone(), k(num::int(2)));
            let outer = match crate::extra::ALL[*h].name {
                "sech" => neg(mul(same("sech"), f(Fun::Tanh, x))),
                "csch" => neg(mul(same("csch"), same("coth"))),
                "coth" => neg(pow(same("csch"), k(num::int(2)))),
                "arcsinh" => div(k(ONE), f(Fun::Sqrt, add(square, k(ONE)))),
                "arccosh" => div(k(ONE), f(Fun::Sqrt, add(square, neg(k(ONE))))),
                // none where the function has no value
                name @ ("arctanh" | "arccoth") => Ast::Op(Op::Add, div(k(ONE), add(k(ONE), neg(square))).into(), Ast::Op(Op::Mul, k(ZERO).into(), same(name).into()).into()),
                "arcsech" => neg(div(k(ONE), mul(x.clone(), f(Fun::Sqrt, add(k(ONE), neg(square)))))),
                "arccsch" => neg(div(k(ONE), mul(f(Fun::Abs, x.clone()), f(Fun::Sqrt, add(k(ONE), square))))),
                "arccot" => neg(div(k(ONE), add(k(ONE), square))),
                "arcsec" | "arccsc" => {
                    let y = div(k(ONE), mul(f(Fun::Abs, x.clone()), f(Fun::Sqrt, add(square, neg(k(ONE))))));
                    if crate::extra::ALL[*h].name == "arcsec" { y } else { neg(y) }
                }
                "var" | "varp" | "stdev" | "stdevp" => {
                    // twice the shared spread of the list and its slope
                    let name = crate::extra::ALL[*h].name;
                    let both = extra(if name.ends_with('p') { "covp" } else { "cov" }, vec![x.clone(), d.clone()]);
                    return Ok(if name.starts_with("var") { mul(k(num::int(2)), both) } else { div(both, a.clone()) });
                }
                "erf" => mul(k(num::float(std::f64::consts::FRAC_2_SQRT_PI)), f(Fun::Exp, neg(square))),
                name => return unknown(format!("the slope of {name}()")),
            };
            mul(in_degrees(outer, crate::extra::ALL[*h].name, g), d)
        }
        Ast::Fn(Fun::Mod, args, _) if args.len() == 2 && is_still(&args[1], known) => slope(&args[0], known, g)?,
        Ast::Fn(Fun::Log, args, _) if args.len() == 2 && is_still(&args[1], known) => div(slope(&args[0], known, g)?, mul(args[0].clone(), f(Fun::Ln, args[1].clone()))),
        Ast::Fn(Fun::Arctan, args, _) if args.len() == 2 => {
            let (y, x) = (args[0].clone(), args[1].clone());
            let (dy, dx) = (slope(&y, known, g)?, slope(&x, known, g)?);
            let two = || k(num::int(2));
            in_degrees(div(add(mul(dy, x.clone()), neg(mul(y.clone(), dx))), add(pow(x, two()), pow(y, two()))), "arctan", g)
        }
        Ast::Fn(Fun::Distance, args, _) if args.len() == 2 => {
            let between = Ast::Op(Op::Sub, args[0].clone().into(), args[1].clone().into());
            let d = slope(&between, known, g)?;
            div(Ast::Op(Op::Mul, between.into(), d.into()), a.clone())
        }
        Ast::Fn(Fun::Midpoint, args, _) if args.len() == 2 => Ast::Fn(Fun::Midpoint, each(args, known, g)?, 0),
        Ast::Fn(Fun::Join | Fun::Polygon, args, w) => {
            let Ast::Fn(h, ..) = a else { unreachable!() };
            Ast::Fn(*h, each(args, known, g)?, *w)
        }
        Ast::Fn(h @ (Fun::Max | Fun::Min), args, _) if args.len() == 2 => {
            let sign = if *h == Fun::Max { crate::parse::Cmp::Ge } else { crate::parse::Cmp::Le };
            Ast::When(vec![(Ast::Compare(args.clone(), vec![sign]), Some(slope(&args[0], known, g)?))], Some(slope(&args[1], known, g)?.into()))
        }
        _ => return unknown("the slope of this formula"),
    })
}
fn each(xs: &[Ast], known: &mut Vec<(Name, Option<Name>)>, g: &mut Graph) -> R<Vec<Ast>> {
    xs.iter().map(|x| slope(x, known, g)).collect()
}
/// everything a formula reads itself
fn names_of(a: &Ast) -> Vec<Name> {
    let mut read = std::collections::HashSet::new();
    crate::graph::names_in(a, &mut vec![], &mut read);
    read.into_iter().collect()
}

/// d/dn of a formula
pub fn along(g: &mut Graph, a: &Ast, n: Name) -> R<Ast> {
    if matches!(g.literal(a), Some(crate::value::Val::Num(v)) if v.v().is_nan()) {
        return Ok(k(NAN));
    }
    slope(a, &mut vec![(n, None)], g)
}
/// does a definition of the graph hang on something that moves? (Parameters of the function at hand are not seen by definitions.)
fn hangs(g: &mut Graph, n: Name, known: &[(Name, Option<Name>)]) -> bool {
    known.iter().any(|x| !g.own.contains(&x.0) && g.hangs_on(n, x.0))
}
