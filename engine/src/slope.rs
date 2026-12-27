//! The slope of a function, f'(x): its formula differentiated as a tree.
use crate::num::{self, Num, ONE, ZERO};
use crate::parse::{unknown, Ast, Big, Error, Fun, Name, Names, Op};

type R<T> = Result<T, Error>;

fn k(n: Num) -> Ast {
    Ast::Num(n)
}
fn is(a: &Ast, n: Num) -> bool {
    matches!(a, Ast::Num(m) if *m == n)
}
fn add(a: Ast, b: Ast) -> Ast {
    if is(&a, ZERO) { b } else if is(&b, ZERO) { a } else { Ast::Op(Op::Add, a.into(), b.into()) }
}
fn mul(a: Ast, b: Ast) -> Ast {
    if is(&a, ZERO) || is(&b, ZERO) { k(ZERO) } else if is(&a, ONE) { b } else if is(&b, ONE) { a } else { Ast::Op(Op::Mul, a.into(), b.into()) }
}
fn div(a: Ast, b: Ast) -> Ast {
    if is(&a, ZERO) { a } else { Ast::Op(Op::Div, a.into(), b.into()) }
}
fn neg(a: Ast) -> Ast {
    if is(&a, ZERO) { a } else { Ast::Neg(a.into()) }
}
fn pow(a: Ast, b: Ast) -> Ast {
    if is(&b, ONE) { a } else { Ast::Op(Op::Pow, a.into(), b.into()) }
}
fn f(f: Fun, a: Ast) -> Ast {
    Ast::Fn(f, vec![a], 0)
}

fn extra(name: &str, args: Vec<Ast>) -> Ast {
    Ast::Extra(crate::extra::find(name).unwrap(), args)
}
/// nothing in it moves
fn is_still(a: &Ast, known: &[(Name, Option<Name>)]) -> bool {
    let mut read = std::collections::HashSet::new();
    crate::graph::names_in(a, &mut vec![], &mut read);
    !known.iter().any(|k| read.contains(&k.0))
}

/// `known`: names with a slope other than 0, and the name of that slope (None: it is 1)
pub fn slope(a: &Ast, known: &mut Vec<(Name, Option<Name>)>, names: &mut Names) -> R<Ast> {
    Ok(match a {
        Ast::Num(_) => k(ZERO),
        Ast::Name(n) => match known.iter().rev().find(|x| x.0 == *n) {
            Some((_, None)) => k(ONE),
            Some((_, Some(d))) => Ast::Name(*d),
            None => Ast::Op(Op::Mul, k(ZERO).into(), Ast::Name(*n).into()), // 0, (0,0) or a list of them
        },
        Ast::Op(op, a, b) => {
            let (da, db) = (slope(a, known, names)?, slope(b, known, names)?);
            let (a, b) = ((**a).clone(), (**b).clone());
            match op {
                Op::Add => add(da, db),
                Op::Sub => add(da, neg(db)),
                Op::Mul | Op::Beside => add(mul(da, b), mul(a, db)),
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
        Ast::Neg(a) => neg(slope(a, known, names)?),
        Ast::List(xs) => Ast::List(each(xs, known, names)?),
        Ast::Group(xs) => Ast::Group(each(xs, known, names)?),
        Ast::At(l, i) => Ast::At(slope(l, known, names)?.into(), i.clone()),
        Ast::Member(a, y) => Ast::Member(slope(a, known, names)?.into(), *y),
        Ast::When(cases, other) => {
            let mut c = vec![];
            for (q, v) in cases {
                c.push((q.clone(), Some(match v { Some(v) => slope(v, known, names)?, None => k(ZERO) })));
            }
            Ast::When(c, match other { Some(o) => Some(slope(o, known, names)?.into()), None => None })
        }
        Ast::With(body, binds) => {
            let mut all = vec![];
            let mut inner = vec![];
            for (n, v) in binds {
                let d = names.id(&format!("{}'", names.list[*n as usize]));
                all.push((*n, v.clone()));
                all.push((d, slope(v, known, names)?));
                inner.push((*n, Some(d)));
            }
            let n = known.len();
            known.extend(inner);
            let body = slope(body, known, names);
            known.truncate(n);
            Ast::With(body?.into(), all)
        }
        Ast::Call(g, args) | Ast::Slope(g, args) if args.len() == 1 => {
            if matches!(a, Ast::Slope(..)) {
                return unknown("the slope of a slope");
            }
            mul(Ast::Slope(*g, args.clone()), slope(&args[0], known, names)?)
        }
        Ast::Big(Big::Sum, body, v) => Ast::Big(Big::Sum, slope(body, known, names)?.into(), v.clone()),
        Ast::Big(Big::Integral, body, v) => {
            // the two ends move, and what is below the curve changes
            let end = |x: &Ast, known: &mut Vec<(Name, Option<Name>)>, names: &mut Names| -> R<Ast> {
                let d = slope(x, known, names)?;
                Ok(mul(Ast::With(body.clone(), vec![(v.0, x.clone())]), d))
            };
            let (from, to) = (end(&v.1, known, names)?, end(&v.2, known, names)?);
            let ends = add(to, neg(from));
            let mut read = std::collections::HashSet::new();
            crate::graph::names_in(body, &mut vec![v.0], &mut read);
            if !known.iter().any(|k| read.contains(&k.0)) {
                return Ok(ends);
            }
            add(ends, Ast::Big(Big::Integral, slope(body, known, names)?.into(), v.clone()))
        }
        Ast::Fn(g, args, _) if args.len() == 1 => {
            let x = args[0].clone();
            let d = slope(&x, known, names)?;
            let outer = match g {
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
                    if *g == Fun::Arcsin { y } else { neg(y) }
                }
                Fun::Exp => f(Fun::Exp, x),
                Fun::Ln => div(k(ONE), x),
                Fun::Log => div(k(ONE), mul(x, k(num::float(std::f64::consts::LN_10)))),
                Fun::Sqrt => div(k(ONE), mul(k(num::int(2)), f(Fun::Sqrt, x))),
                Fun::Abs => f(Fun::Sign, x),
                Fun::Floor | Fun::Ceil | Fun::Round | Fun::Sign => k(ZERO),
                Fun::Total | Fun::Mean => return Ok(f(*g, d)),
                _ => return unknown(format!("the slope of {}()", g.text())),
            };
            mul(outer, d)
        }
        Ast::Fact(a) => mul(mul(Ast::Fact(a.clone()), extra("polyGamma", vec![k(ZERO), Ast::Op(Op::Add, a.clone(), k(ONE).into())])), slope(a, known, names)?),
        Ast::Extra(g, args) if args.len() == 1 => {
            let x = args[0].clone();
            let d = slope(&x, known, names)?;
            let same = |n: &str| extra(n, vec![x.clone()]);
            let square = pow(x.clone(), k(num::int(2)));
            let outer = match crate::extra::ALL[*g].name {
                "sech" => neg(mul(same("sech"), f(Fun::Tanh, x))),
                "csch" => neg(mul(same("csch"), same("coth"))),
                "coth" => neg(pow(same("csch"), k(num::int(2)))),
                "arcsinh" => div(k(ONE), f(Fun::Sqrt, add(square, k(ONE)))),
                "arccosh" => div(k(ONE), f(Fun::Sqrt, add(square, neg(k(ONE))))),
                "arctanh" => div(k(ONE), add(k(ONE), neg(square))),
                "erf" => mul(k(num::float(std::f64::consts::FRAC_2_SQRT_PI)), f(Fun::Exp, neg(square))),
                name => return unknown(format!("the slope of {name}()")),
            };
            mul(outer, d)
        }
        Ast::Fn(Fun::Mod, args, _) if args.len() == 2 && is_still(&args[1], known) => slope(&args[0], known, names)?,
        Ast::Fn(Fun::Log, args, _) if args.len() == 2 && is_still(&args[1], known) => div(slope(&args[0], known, names)?, mul(args[0].clone(), f(Fun::Ln, args[1].clone()))),
        Ast::Fn(g @ (Fun::Max | Fun::Min), args, _) if args.len() == 2 => {
            let sign = if *g == Fun::Max { crate::parse::Cmp::Ge } else { crate::parse::Cmp::Le };
            Ast::When(vec![(Ast::Compare(args.clone(), vec![sign]), Some(slope(&args[0], known, names)?))], Some(slope(&args[1], known, names)?.into()))
        }
        _ => return unknown("the slope of this formula"),
    })
}
fn each(xs: &[Ast], known: &mut Vec<(Name, Option<Name>)>, names: &mut Names) -> R<Vec<Ast>> {
    xs.iter().map(|x| slope(x, known, names)).collect()
}
