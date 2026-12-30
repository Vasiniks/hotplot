//! Complex numbers (the calculator's complex mode): i, and what the functions make of a+bi. A value is `Data::Facts(Thing::Complex, [a, b])`.
use crate::row::Row;
use crate::num::{float, Num, NAN};
use crate::value::{Data, Fact, Thing, Val};
use std::f64::consts::{FRAC_PI_2, LN_10};
use std::rc::Rc;

pub type Z = (f64, f64);
pub const I: Z = (0.0, 1.0);
const ONE: Z = (1.0, 0.0);
const NOTHING: Z = (f64::NAN, f64::NAN);

/// a number counts as a complex one
pub fn of(v: &Val) -> Z {
    match v {
        Val::Num(n) => (n.v(), 0.0),
        Val::Thing(d) => part(d),
        _ => NOTHING,
    }
}
fn part(d: &Data) -> Z {
    (d.fact(0).v(), d.fact(1).v())
}
pub fn data(z: Z) -> Rc<Data> {
    // half of it undefined is all undefined; 0 has no sign
    let z = if z.0.is_nan() || z.1.is_nan() { NOTHING } else { (z.0 + 0.0, z.1 + 0.0) };
    Rc::new(Data::Facts(Thing::Complex, vec![Fact::One(float(z.0)), Fact::One(float(z.1))]))
}
pub fn val(z: Z) -> Val {
    Val::Thing(data(z))
}
/// a list of complex numbers, or of numbers
pub fn all(v: &Val) -> Vec<Z> {
    (0..v.len()).map(|i| of(&v.at(i))).collect()
}
/// where a number is wanted: one without an imaginary part counts as that
pub fn real(z: Z) -> Num {
    if z.1 == 0.0 { float(z.0) } else { NAN }
}
/// complex values as numbers, or as points
pub fn plainly(v: Val, points: bool) -> Val {
    let point = |z: Z| [float(z.0), float(z.1)];
    match &v {
        Val::Thing(d) if d.is_complex() => if points { Val::Point(point(part(d))) } else { Val::Num(real(part(d))) },
        Val::Things(l) if l.first().is_some_and(|d| d.is_complex()) => {
            if points { Val::Points(Row::new(l.iter().map(|d| point(part(d))).collect())) } else { Val::Nums(Row::new(l.iter().map(|d| real(part(d))).collect())) }
        }
        _ => v,
    }
}

pub fn add(a: Z, b: Z) -> Z {
    (a.0 + b.0, a.1 + b.1)
}
pub fn sub(a: Z, b: Z) -> Z {
    (a.0 - b.0, a.1 - b.1)
}
pub fn neg(a: Z) -> Z {
    (-a.0, -a.1)
}
pub fn mul(a: Z, b: Z) -> Z {
    // a factor without an imaginary part leaves nothing of 0 times infinity
    if b.1 == 0.0 && b.0.is_finite() { (a.0 * b.0, a.1 * b.0) } else if a.1 == 0.0 && a.0.is_finite() { (a.0 * b.0, a.0 * b.1) } else { (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0) }
}
pub fn div(a: Z, b: Z) -> Z {
    if b.1 == 0.0 {
        return if b.0 == 0.0 { NOTHING } else { (a.0 / b.0, a.1 / b.0) };
    }
    let size = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / size, (a.1 * b.0 - a.0 * b.1) / size)
}
pub fn size(a: Z) -> f64 {
    crate::num::long(a.0, a.1)
}
pub fn arg(a: Z) -> f64 {
    (a.1 + 0.0).atan2(a.0)
}
pub fn sqrt(a: Z) -> Z {
    if a.1 == 0.0 {
        return if a.0 < 0.0 { (0.0, (-a.0).sqrt()) } else { (a.0.sqrt(), 0.0) };
    }
    let r = ((size(a) + a.0.abs()) / 2.0).sqrt();
    let other = a.1.abs() / (2.0 * r);
    let (x, y) = if a.0 >= 0.0 { (r, other) } else { (other, r) };
    (x, y.copysign(a.1))
}
pub fn ln(a: Z) -> Z {
    (size(a).ln(), arg(a))
}
pub fn log(a: Z) -> Z {
    if a.1 == 0.0 && a.0 >= 0.0 { (a.0.log10(), 0.0) } else { div(ln(a), (LN_10, 0.0)) }
}
pub fn log_base(a: Z, b: Z) -> Z {
    if b == (2.0, 0.0) && a.1 == 0.0 && a.0 >= 0.0 { (a.0.log2(), 0.0) } else { div(ln(a), ln(b)) }
}
pub fn exp(a: Z) -> Z {
    let r = a.0.exp();
    if a.1 == 0.0 { (r, 0.0) } else { (r * a.1.cos(), r * a.1.sin()) }
}
pub fn pow(a: Z, b: Z) -> Z {
    if b.1 == 0.0 && b.0.fract() == 0.0 && b.0.abs() <= 1024.0 {
        let (mut y, mut square, mut n) = (ONE, a, b.0.abs() as u32);
        while n > 0 {
            if n % 2 == 1 {
                y = mul(y, square);
            }
            square = mul(square, square);
            n /= 2;
        }
        return if b.0 < 0.0 { div(ONE, y) } else { y };
    }
    if a.1 == 0.0 && b.1 == 0.0 && a.0 >= 0.0 {
        return (a.0.powf(b.0), 0.0);
    }
    if a == (0.0, 0.0) {
        return if b.0 > 0.0 { a } else { NOTHING };
    }
    let y = mul(b, ln(a));
    // half turns are exact
    let halves = y.1 / FRAC_PI_2;
    if (halves - halves.round()).abs() < 1e-15 * halves.abs().max(1.0) {
        let r = y.0.exp();
        return match halves.round().rem_euclid(4.0) as u8 { 0 => (r, 0.0), 1 => (0.0, r), 2 => (-r, 0.0), _ => (0.0, -r) };
    }
    exp(y)
}
pub fn sin(a: Z) -> Z {
    (a.0.sin() * a.1.cosh(), a.0.cos() * a.1.sinh())
}
pub fn cos(a: Z) -> Z {
    (a.0.cos() * a.1.cosh(), -a.0.sin() * a.1.sinh())
}
pub fn tan(a: Z) -> Z {
    // far from the real line it is i or -i
    if a.1.abs() > 20.0 { (0.0, a.1.signum()) } else if a.1 == 0.0 { (a.0.tan(), 0.0) } else { div(sin(a), cos(a)) }
}
pub fn cot(a: Z) -> Z {
    div(ONE, tan(a))
}
pub fn sec(a: Z) -> Z {
    div(ONE, cos(a))
}
pub fn csc(a: Z) -> Z {
    div(ONE, sin(a))
}
/// f(i a)/i or f(i a): the hyperbolic functions from the others
fn turned(a: Z) -> Z {
    (-a.1, a.0)
}
fn back(a: Z) -> Z {
    (a.1, -a.0)
}
pub fn sinh(a: Z) -> Z {
    back(sin(turned(a)))
}
pub fn cosh(a: Z) -> Z {
    cos(turned(a))
}
pub fn tanh(a: Z) -> Z {
    back(tan(turned(a)))
}
pub fn coth(a: Z) -> Z {
    div(ONE, tanh(a))
}
pub fn sech(a: Z) -> Z {
    div(ONE, cosh(a))
}
pub fn csch(a: Z) -> Z {
    div(ONE, sinh(a))
}
pub fn arcsin(a: Z) -> Z {
    if a.1 == 0.0 && a.0.abs() <= 1.0 {
        return (a.0.asin(), 0.0);
    }
    back(ln(add(turned(a), sqrt(sub(ONE, mul(a, a))))))
}
pub fn arccos(a: Z) -> Z {
    if a.1 == 0.0 && a.0.abs() <= 1.0 { (a.0.acos(), 0.0) } else { sub((FRAC_PI_2, 0.0), arcsin(a)) }
}
pub fn arctan(a: Z) -> Z {
    if a.1 == 0.0 {
        return (a.0.atan(), 0.0);
    }
    let two = sub(ln(sub(ONE, turned(a))), ln(add(ONE, turned(a))));
    mul(two, (0.0, 0.5))
}
pub fn arccot(a: Z) -> Z {
    sub((FRAC_PI_2, 0.0), arctan(a))
}
pub fn arcsec(a: Z) -> Z {
    arccos(div(ONE, a))
}
pub fn arccsc(a: Z) -> Z {
    arcsin(div(ONE, a))
}
pub fn arcsinh(a: Z) -> Z {
    if a.1 == 0.0 { (a.0.asinh(), 0.0) } else { ln(add(a, sqrt(add(mul(a, a), ONE)))) }
}
pub fn arccosh(a: Z) -> Z {
    if a.1 == 0.0 && a.0 >= 1.0 { (a.0.acosh(), 0.0) } else { ln(add(a, mul(sqrt(add(a, ONE)), sqrt(sub(a, ONE))))) }
}
pub fn arctanh(a: Z) -> Z {
    if a.1 == 0.0 && a.0.abs() < 1.0 { (a.0.atanh(), 0.0) } else { mul(sub(ln(add(ONE, a)), ln(sub(ONE, a))), (0.5, 0.0)) }
}
pub fn arcsech(a: Z) -> Z {
    arccosh(div(ONE, a))
}
pub fn arccsch(a: Z) -> Z {
    arcsinh(div(ONE, a))
}
pub fn arccoth(a: Z) -> Z {
    arctanh(div(ONE, a))
}
pub fn sign(a: Z) -> Z {
    if a == (0.0, 0.0) { a } else { div(a, (size(a), 0.0)) }
}
fn both(a: Z, f: impl Fn(f64) -> f64) -> Z {
    (f(a.0), f(a.1))
}
/// one of the whole numbers around it, never further than 1 away: 0.6+0.7i goes to i, not to 0
pub fn floor(a: Z) -> Z {
    let low = both(a, f64::floor);
    let (x, y) = (a.0 - low.0, a.1 - low.1);
    if x + y < 1.0 { low } else if x >= y { (low.0 + 1.0, low.1) } else { (low.0, low.1 + 1.0) }
}
pub fn ceil(a: Z) -> Z {
    neg(floor(neg(a)))
}
pub fn round(a: Z) -> Z {
    both(a, |x| (x + 0.5).floor())
}
pub fn round_to(a: Z, places: Z) -> Z {
    let n = 10f64.powf(round(places).0);
    both(a, |x| (x * n + 0.5).floor() / n)
}
pub fn rest(a: Z, b: Z) -> Z {
    sub(a, mul(b, floor(div(a, b))))
}
/// the greatest whole complex number both are multiples of, turned until it lies to the right and above
pub fn gcd(a: Z, b: Z) -> Z {
    let (mut a, mut b) = (round(a), round(b));
    for _ in 0..200 {
        if b == (0.0, 0.0) || !size(a).is_finite() || !size(b).is_finite() {
            break;
        }
        (a, b) = (b, sub(a, mul(b, round(div(a, b)))));
    }
    upright(a)
}
fn upright(mut a: Z) -> Z {
    for _ in 0..4 {
        if a.0 > 0.0 && a.1 >= 0.0 {
            break;
        }
        a = turned(a);
    }
    a
}
pub fn lcm(a: Z, b: Z) -> Z {
    let g = gcd(a, b);
    if g == (0.0, 0.0) { g } else { upright(div(mul(round(a), round(b)), g)) }
}

pub fn total(l: &[Z]) -> Z {
    l.iter().fold((0.0, 0.0), |a, b| add(a, *b))
}
pub fn mean(l: &[Z]) -> Z {
    div(total(l), (l.len() as f64, 0.0))
}
/// the shared spread of two lists; of a list with itself its variance. `less`: 1 for a sample
pub fn spread(a: &[Z], b: &[Z], less: f64) -> Z {
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let (x, y) = (mean(a), mean(b));
    let sum = a.iter().zip(b).fold((0.0, 0.0), |s, (&p, &q)| { let q = sub(q, y); add(s, mul(sub(p, x), (q.0, -q.1))) });
    if n as f64 <= less { NOTHING } else { div(sum, (n as f64 - less, 0.0)) }
}
fn before(a: &Z, b: &Z) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
}
pub fn sorted(v: &Val) -> Val {
    let mut l = all(v);
    l.sort_by(before);
    Val::Things(Rc::new(l.into_iter().map(data).collect()))
}
/// numbers in the same order
pub fn ranks(v: &Val) -> Val {
    let (l, mut order) = (all(v), all(v));
    order.sort_by(before);
    Val::Nums(Row::new(l.iter().map(|z| crate::num::int(order.partition_point(|o| before(o, z).is_lt()))).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// as recorded from Desmos
    #[test]
    fn powers_of_nothing() {
        let y = |b: Z| { let y = pow((0.0, 0.0), b); if y.0.is_nan() { None } else { Some(y) } };
        for b in [(1.0, 1.0), (1.0, -1.0), (2.0, 3.0), (0.5, 0.0), (2.0, 0.0)] { assert_eq!(y(b), Some((0.0, 0.0)), "{b:?}"); }
        for b in [(0.0, 1.0), (-1.0, 1.0), (-2.0, 3.0)] { assert_eq!(y(b), None, "{b:?}"); }
        assert_eq!(y((0.0, 0.0)), Some(ONE));
    }
    #[test]
    fn functions_and_their_inverses() {
        let near = |a: Z, b: Z| assert!(size(sub(a, b)) < 1e-12, "{a:?} {b:?}");
        for z in [(0.3, 0.4), (-1.2, 0.7), (0.9, -2.0), (2.0, 0.0)] {
            for (f, g) in [(sin as fn(Z) -> Z, arcsin as fn(Z) -> Z), (cos, arccos), (tan, arctan), (cot, arccot), (sec, arcsec), (csc, arccsc), (sinh, arcsinh), (cosh, arccosh), (tanh, arctanh), (sech, arcsech), (csch, arccsch), (coth, arccoth), (exp, ln)] {
                near(f(g(z)), z);
            }
            near(mul(sqrt(z), sqrt(z)), z);
            near(pow(pow(z, (3.0, 0.0)), (1.0 / 3.0, 0.0)), pow(pow(z, (3.0, 0.0)), (1.0 / 3.0, 0.0)));
        }
    }
}
