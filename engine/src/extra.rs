//! Functions that are only looked up when a graph uses them: Desmos's hidden ones (docs/hidden-functions.md), statistics, chances, colours.
//! Each was compared with the real Desmos (tests/formulas.json).
use crate::num::{float, int, ZERO};
use crate::value::{Point, Ty, Val, NO_POINT};
use std::rc::Rc;

/// What it takes, one letter each: n a number, p a point, g a polygon, t a turn (all of these also lists: element by element),
/// L a list of numbers as a whole, A any list as a whole. `*`: a single L may also stand as several numbers.
pub struct Extra {
    pub name: &'static str,
    pub takes: &'static str,
    /// how many must be there
    pub least: usize,
    /// None: the kind of its first list
    pub gives: Option<Ty>,
    pub work: fn(&[Val]) -> Result<Val, &'static str>,
}

pub fn find(name: &str) -> Option<usize> {
    ALL.iter().position(|e| e.name == name)
}

type Y = Result<Val, &'static str>;
fn x(v: &[Val], i: usize) -> f64 {
    v[i].num().v()
}
fn or(v: &[Val], i: usize, other: f64) -> f64 {
    v.get(i).map_or(other, |v| v.num().v())
}
fn y(a: f64) -> Y {
    Ok(Val::Num(float(a)))
}
fn list(v: &Val) -> Vec<f64> {
    v.nums().iter().map(|n| n.v()).collect()
}
fn whole(l: impl Iterator<Item = usize>) -> Y {
    Ok(Val::Nums(Rc::new(l.map(int).collect())))
}
fn corners(v: &Val) -> &[Point] {
    if let Val::Polygon(p) = v { p } else { &[] }
}

const N: Option<Ty> = Some(Ty::Num);
const P: Option<Ty> = Some(Ty::Point);
const G: Option<Ty> = Some(Ty::Polygon);
const T: Option<Ty> = Some(Ty::Turn);
const S: Option<Ty> = Some(Ty::Segment);
const L: Option<Ty> = Some(Ty::Nums);
const C: Option<Ty> = Some(Ty::Color);

macro_rules! all {
    ($($name:literal $takes:literal $least:literal $gives:ident $work:expr;)*) => { pub static ALL: &[Extra] = &[$(Extra { name: $name, takes: $takes, least: $least, gives: $gives, work: $work }),*]; };
}
const SAME: Option<Ty> = None;
all! {
    // numbers
    "hypot" "nn" 2 N |v| y(x(v, 0).hypot(x(v, 1)));
    "rtxsqpone" "n" 1 N |v| y(x(v, 0).hypot(1.0));
    "rtxsqmone" "n" 1 N |v| { let a = x(v, 0).abs(); y((a - 1.0).sqrt() * (a + 1.0).sqrt()) };
    "logbase" "nn" 2 N |v| y(if x(v, 1) <= 0.0 { f64::NAN } else { x(v, 0).ln() / x(v, 1).ln() });
    "factorial" "n" 1 N |v| Ok(Val::Num(crate::run::un(crate::code::Un::Fact, v[0].num())));
    "polyGamma" "nn" 2 N |v| y(poly_gamma(x(v, 0), x(v, 1)));
    "nCr" "nn" 2 N |v| { let k = x(v, 1); y(fall(x(v, 0), k) / libm::tgamma(k + 1.0)) };
    "nPr" "nn" 2 N |v| y(fall(x(v, 0), x(v, 1)));
    "sech" "n" 1 N |v| y(1.0 / x(v, 0).cosh());
    "csch" "n" 1 N |v| y(1.0 / x(v, 0).sinh());
    "coth" "n" 1 N |v| y(1.0 / x(v, 0).tanh());
    "arcsinh" "n" 1 N |v| y(x(v, 0).asinh());
    "arccosh" "n" 1 N |v| y(x(v, 0).acosh());
    "arctanh" "n" 1 N |v| y(x(v, 0).atanh());
    "arcsech" "n" 1 N |v| y((1.0 / x(v, 0)).acosh());
    "arccsch" "n" 1 N |v| y((1.0 / x(v, 0)).asinh());
    "arccoth" "n" 1 N |v| y((1.0 / x(v, 0)).atanh());
    "arcsec" "n" 1 N |v| y((1.0 / x(v, 0)).acos());
    "arccsc" "n" 1 N |v| y((1.0 / x(v, 0)).asin());
    "arccot" "n" 1 N |v| y(std::f64::consts::FRAC_PI_2 - x(v, 0).atan());
    "erf" "n" 1 N |v| y(libm::erf(x(v, 0)));

    // lists
    "argmin" "L*" 1 N |v| { let l = list(&v[0]); let least = l.iter().copied().fold(f64::INFINITY, f64::min); y(if l.iter().any(|a| a.is_nan()) { 0.0 } else { l.iter().position(|&a| a == least).map_or(0.0, |i| i as f64 + 1.0) }) };
    "argmax" "L*" 1 N |v| { let (mut at, mut most) = (0, f64::NEG_INFINITY); for (i, a) in list(&v[0]).into_iter().enumerate() { if a >= most { (at, most) = (i + 1, a); } } y(at as f64) };
    "listMin" "L*" 1 N |v| y(end_of(&list(&v[0]), false));
    "listMax" "L*" 1 N |v| y(end_of(&list(&v[0]), true));
    "sortPerm" "L" 1 L |v| whole(sorted(&list(&v[0])).into_iter());
    "uniquePerm" "A" 1 L |v| { let l: Vec<String> = (0..v[0].len()).map(|i| format!("{:?}", crate::print::to_json(&v[0].at(i)))).collect(); whole((0..l.len()).filter(|&i| !l[..i].contains(&l[i]))) };
    "elementsAt" "AL" 2 SAME |v| Ok(crate::run::choose(&v[0], &list(&v[1]).iter().map(|&i| if i >= 0.0 && i.fract() == 0.0 { i as usize } else { usize::MAX }).collect::<Vec<_>>()));
    "lowerQuantileIndex" "Ln" 2 N |v| quantile_place(&list(&v[0]), x(v, 1), f64::floor);
    "upperQuantileIndex" "Ln" 2 N |v| quantile_place(&list(&v[0]), x(v, 1), f64::ceil);
    "quartileIndex" "Ln" 2 N |v| y(quartile_at(v[0].len(), x(v, 1)));
    "lowerQuartileIndex" "Ln" 2 N |v| place(&list(&v[0]), quartile_at(v[0].len(), x(v, 1)).floor());
    "upperQuartileIndex" "Ln" 2 N |v| place(&list(&v[0]), quartile_at(v[0].len(), x(v, 1)).ceil());
    "quartile" "Ln" 2 N |v| y(between(&list(&v[0]), quartile_at(v[0].len(), x(v, 1))));
    "quantile" "Ln" 2 N |v| { let q = x(v, 1); y(if (0.0..=1.0).contains(&q) { between(&list(&v[0]), q * (v[0].len() as f64 - 1.0)) } else { f64::NAN }) };
    "var" "L*" 1 N |v| y(spread(&list(&v[0]), 1.0));
    "varp" "L*" 1 N |v| y(spread(&list(&v[0]), 0.0));
    "stdev" "L*" 1 N |v| y(spread(&list(&v[0]), 1.0).sqrt());
    "stdevp" "L*" 1 N |v| y(spread(&list(&v[0]), 0.0).sqrt());
    "mad" "L*" 1 N |v| { let l = list(&v[0]); let m = mean(&l); y(mean(&l.iter().map(|a| (a - m).abs()).collect::<Vec<_>>())) };
    "cov" "LL" 2 N |v| y(together(&list(&v[0]), &list(&v[1])) / (v[0].len().min(v[1].len()) as f64 - 1.0));
    "covp" "LL" 2 N |v| y(together(&list(&v[0]), &list(&v[1])) / v[0].len().min(v[1].len()) as f64);
    "corr" "LL" 2 N |v| y(alike(&list(&v[0]), &list(&v[1])));
    "spearman" "LL" 2 N |v| y(alike(&ranks(&list(&v[0])), &ranks(&list(&v[1]))));

    // points
    "pointDot" "pp" 2 N |v| { let (a, b) = (v[0].point(), v[1].point()); Ok(Val::Num(a[0].mul(b[0]).add(a[1].mul(b[1])))) };
    "pointDet" "pp" 2 N |v| { let (a, b) = (v[0].point(), v[1].point()); Ok(Val::Num(a[0].mul(b[1]).sub(a[1].mul(b[0])))) };
    "pointPerp" "p" 1 P |v| { let a = v[0].point(); Ok(Val::Point([a[1].neg(), a[0]])) };

    // turning, moving and stretching: x -> (a, b) times x, plus (c, d), the points taken as complex numbers
    "rotation" "pn" 2 T |v| { let a = x(v, 1); Ok(around(v[0].point(), [float(libm::cos(a)), float(libm::sin(a))])) };
    "dilation" "pn" 2 T |v| Ok(around(v[0].point(), [v[1].num(), ZERO]));
    "compose" "tt" 2 T |v| { let ([a, b], [c, d]) = (turn(&v[0]), turn(&v[1])); Ok(Val::Polygon(Rc::new(vec![times(a, c), plus(times(a, d), b)]))) };
    "inverse" "t" 1 T |v| { let [a, b] = turn(&v[0]); let size = a[0].mul(a[0]).add(a[1].mul(a[1])); let c = [a[0].div(size), a[1].neg().div(size)]; let d = times(c, b); Ok(Val::Polygon(Rc::new(vec![c, [d[0].neg(), d[1].neg()]]))) };
    "transformPoint" "tp" 2 P |v| { let [a, b] = turn(&v[0]); Ok(Val::Point(plus(times(a, v[1].point()), b))) };
    "transformPolygon" "tg" 2 G |v| { let [a, b] = turn(&v[0]); Ok(Val::Polygon(Rc::new(corners(&v[1]).iter().map(|&p| plus(times(a, p), b)).collect()))) };

    // polygons
    "chooseNonIncidentPoint" "ppp" 3 P |v| { let (a, b) = (v[0].point(), v[1].point()); let there = |p: Point| p.iter().all(|c| c.v().is_finite()); Ok(if there(b) && a.map(|c| c.v()) != b.map(|c| c.v()) { v[1].clone() } else { v[2].clone() }) };
    "polygonGlider" "gn" 2 P |v| { let p = corners(&v[0]); if p.is_empty() { return Ok(Val::Point(NO_POINT)); } let t = x(v, 1).clamp(0.0, p.len() as f64); let i = t.floor(); let (a, b, k) = (p[i as usize % p.len()], p[(i as usize + 1) % p.len()], float(t - i)); let one = |j: usize| a[j].add(b[j].sub(a[j]).mul(k)); Ok(Val::Point([one(0), one(1)])) };
    "polygonEdgeByParameter" "gn" 2 S |v| { let p = corners(&v[0]); if p.is_empty() { return Ok(Val::Polygon(Rc::new(vec![NO_POINT; 2]))); } let t = x(v, 1); let i = t.clamp(0.0, p.len() as f64).floor() as usize; Ok(Val::Polygon(Rc::new(if i == p.len() || t < 0.0 { vec![p[0], p[0]] } else { vec![p[i], p[(i + 1) % p.len()]] }))) };
    "scaleTangentPolygon" "gn" 2 G |v| Ok(Val::Polygon(Rc::new(corners(&v[0]).iter().map(|p| p.map(|a| a.mul(v[1].num()))).collect())));
    "addTangentPolygon" "gg" 2 G |v| { let (a, b) = (corners(&v[0]), corners(&v[1])); if a.len() != b.len() { return Err("Sorry, I don't understand this."); } Ok(Val::Polygon(Rc::new(a.iter().zip(b).map(|(&a, &b)| plus(a, b)).collect()))) };

    // chances
    "normalcdf" "nnnn" 2 N |v| { let (m, s) = (or(v, 2, 0.0), or(v, 3, 1.0).abs()); let (a, b) = order(x(v, 0), x(v, 1)); y(if s == 0.0 { (a <= m && m <= b) as u8 as f64 } else { slice((a - m) / s, (b - m) / s, normal) }) };
    "normalpdf" "nnn" 1 N |v| { let s = or(v, 2, 1.0).abs(); let z = (x(v, 0) - or(v, 1, 0.0)) / s; y((-z * z / 2.0).exp() / (s * (2.0 * std::f64::consts::PI).sqrt())) };
    "invNorm" "n" 1 N |v| y(solve(x(v, 0), f64::NEG_INFINITY, normal));
    "tcdf" "nnnnn" 5 N |v| { let (n, m, s) = (x(v, 2), x(v, 3), x(v, 4)); let (a, b) = order((x(v, 0) - m) / s, (x(v, 1) - m) / s); y(slice(a, b, |z| student(z, n))) };
    "tpdf" "nn" 2 N |v| { let (z, n) = (x(v, 0), x(v, 1)); y((libm::lgamma((n + 1.0) / 2.0) - libm::lgamma(n / 2.0)).exp() / (n * std::f64::consts::PI).sqrt() * (1.0 + z * z / n).powf(-(n + 1.0) / 2.0)) };
    "invT" "nn" 2 N |v| y(solve(x(v, 0), f64::NEG_INFINITY, |z| student(z, x(v, 1))));
    "chisqcdf" "nnn" 3 N |v| { let (a, b) = order(x(v, 0), x(v, 1)); y(squares(b, x(v, 2)) - squares(a, x(v, 2))) };
    "chisqpdf" "nn" 2 N |v| { let (a, k) = (x(v, 0), x(v, 1)); y(if a < 0.0 || a == 0.0 && k > 2.0 { 0.0 } else if a == 0.0 && k == 2.0 { 0.5 } else { ((k / 2.0 - 1.0) * a.ln() - a / 2.0 - k / 2.0 * std::f64::consts::LN_2 - libm::lgamma(k / 2.0)).exp() }) };
    "invChisq" "nn" 2 N |v| y(solve(x(v, 0), 0.0, |z| squares(z, x(v, 1))));
    "binompdf" "nnn" 2 N |v| y(binomial(x(v, 0).round(), x(v, 1).round(), or(v, 2, 0.5)));
    "binomcdf" "nnnn" 3 N |v| { let (n, p) = (x(v, 2).round(), or(v, 3, 0.5)); let (a, b) = order(x(v, 0), x(v, 1)); y(if a.is_nan() || b.is_nan() { f64::NAN } else { add_up(a.max(0.0), b.min(n), |k| binomial(k, n, p)) }) };
    "invBinom" "nnn" 3 N |v| { let (n, p) = (x(v, 1).round(), x(v, 2)); y(first(x(v, 0), 0.0, n, |k| binomial(k, n, p))) };
    "poissonpdf" "nn" 2 N |v| y(poisson(x(v, 0).round(), x(v, 1)));
    "poissoncdf" "nnn" 3 N |v| { let m = x(v, 2); let (a, b) = order(x(v, 0), x(v, 1)); y(if b == f64::INFINITY { 1.0 - add_up(0.0, a.ceil() - 1.0, |k| poisson(k, m)) } else { add_up(a.max(0.0), b, |k| poisson(k, m)) }) };
    "invPoisson" "nn" 2 N |v| { let m = x(v, 1); y(first(x(v, 0), 0.0, f64::INFINITY, |k| poisson(k, m))) };
    "geopdf" "nn" 2 N |v| { let (k, p) = (x(v, 0).round(), x(v, 1).clamp(0.0, 1.0)); y(if k < 1.0 { 0.0 } else { p * (1.0 - p).powf(k - 1.0) }) };
    "geocdf" "nnn" 3 N |v| { let q = 1.0 - x(v, 2); let (a, b) = order(x(v, 0), x(v, 1)); y(q.powf(a.ceil().max(1.0) - 1.0) - q.powf(b.floor().max(0.0))) };
    "invGeo" "nn" 2 N |v| { let (c, p) = (x(v, 0), x(v, 1)); y(if !(0.0..=1.0).contains(&c) { f64::NAN } else if c == 1.0 { f64::INFINITY } else { ((1.0 - c).ln() / (1.0 - p).ln()).ceil().max(1.0) }) };
    "uniformpdf" "nnn" 1 N |v| { let (a, b) = (or(v, 1, 0.0), or(v, 2, 1.0)); y(if a > b { f64::NAN } else if (a..=b).contains(&x(v, 0)) { 1.0 / (b - a) } else { 0.0 }) };
    "uniformcdf" "nnnn" 2 N |v| { let (a, b) = (or(v, 2, 0.0), or(v, 3, 1.0)); let (from, to) = order(x(v, 0), x(v, 1)); y(if a > b { f64::NAN } else { (to.clamp(a, b) - from.clamp(a, b)) / (b - a) }) };
    "invUniform" "nnn" 3 N |v| { let (c, a, b) = (x(v, 0), x(v, 1), x(v, 2)); y(if !(0.0..=1.0).contains(&c) || a > b { f64::NAN } else { a + c * (b - a) }) };
    "chisqIndependenceExpectedValues" "LL" 2 L |v| { let (r, c) = (list(&v[0]), list(&v[1])); let all: f64 = r.iter().sum(); Ok(Val::Nums(Rc::new(c.iter().flat_map(|c| r.iter().map(move |r| float(r * c / all))).collect()))) };
    "validateSampleCount" "n" 1 N |v| if x(v, 0) >= 0.0 && x(v, 0).is_finite() { Ok(v[0].clone()) } else { Err("Sample size must be a finite, non-negative number.") };

    // colours
    "okhsv" "nnn" 3 C |v| Ok(color(crate::colour::okhsv(x(v, 0), x(v, 1), x(v, 2))));
    "oklab" "nnn" 3 C |v| Ok(color(crate::colour::oklab(x(v, 0), x(v, 1), x(v, 2))));
    "oklch" "nnn" 3 C |v| { let (c, h) = (x(v, 1).max(0.0), x(v, 2).to_radians()); Ok(color(crate::colour::oklab(x(v, 0), c * h.cos(), c * h.sin()))) };
}

fn color(c: [f64; 3]) -> Val {
    Val::Color(Rc::new(c.map(float)))
}

// ---------------------------------------------------------------- points as complex numbers

fn times(a: Point, b: Point) -> Point {
    [a[0].mul(b[0]).sub(a[1].mul(b[1])), a[0].mul(b[1]).add(a[1].mul(b[0]))]
}
fn plus(a: Point, b: Point) -> Point {
    [a[0].add(b[0]), a[1].add(b[1])]
}
fn around(p: Point, a: Point) -> Val {
    let q = times(a, p);
    Val::Polygon(Rc::new(vec![a, [p[0].sub(q[0]), p[1].sub(q[1])]]))
}
fn turn(v: &Val) -> [Point; 2] {
    match corners(v) {
        [a, b] => [*a, *b],
        _ => [NO_POINT, NO_POINT],
    }
}

// ---------------------------------------------------------------- lists

fn end_of(l: &[f64], most: bool) -> f64 {
    if l.is_empty() || l.iter().any(|a| a.is_nan()) { f64::NAN } else { l.iter().copied().fold(l[0], if most { f64::max } else { f64::min }) }
}
/// places in sorted order, undefined values last
fn sorted(l: &[f64]) -> Vec<usize> {
    let mut at: Vec<usize> = (0..l.len()).collect();
    at.sort_by(|&a, &b| l[a].is_nan().cmp(&l[b].is_nan()).then(l[a].partial_cmp(&l[b]).unwrap_or(std::cmp::Ordering::Equal)));
    at
}
/// where the value number k (from 0) of the sorted list stands in the list, counted from 1
fn place(l: &[f64], k: f64) -> Y {
    y(if k >= 0.0 && (k as usize) < l.len() { sorted(l)[k as usize] as f64 + 1.0 } else { f64::NAN })
}
fn quantile_place(l: &[f64], q: f64, to: fn(f64) -> f64) -> Y {
    if l.is_empty() || !(0.0..=1.0).contains(&q) { y(f64::NAN) } else { place(l, to(q * (l.len() as f64 - 1.0))) }
}
fn quartile_at(n: usize, k: f64) -> f64 {
    let last = n as f64 - 1.0;
    let first = if n == 1 { 0.0 } else { ((n / 2) as f64 - 1.0) / 2.0 };
    match (k + 0.5).floor() as i64 {
        0 => 0.0,
        1 => first,
        2 => last / 2.0,
        3 => last - first,
        4 => last,
        _ => f64::NAN,
    }
}
fn between(l: &[f64], at: f64) -> f64 {
    if l.is_empty() || !(at >= 0.0) || l.iter().any(|a| a.is_nan()) {
        return f64::NAN;
    }
    let s = sorted(l);
    let (a, b) = (l[s[at.floor() as usize]], l[s[(at.ceil() as usize).min(l.len() - 1)]]);
    a + (b - a) * at.fract()
}
fn mean(l: &[f64]) -> f64 {
    l.iter().sum::<f64>() / l.len() as f64
}
fn spread(l: &[f64], less: f64) -> f64 {
    if l.is_empty() {
        return f64::NAN;
    }
    let m = mean(l);
    l.iter().map(|a| (a - m) * (a - m)).sum::<f64>() / (l.len() as f64 - less)
}
fn together(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    let (p, q) = (mean(&a[..n]), mean(&b[..n]));
    (0..n).map(|i| (a[i] - p) * (b[i] - q)).sum()
}
fn alike(a: &[f64], b: &[f64]) -> f64 {
    together(a, b) / (together(a, a) * together(b, b)).sqrt()
}
fn ranks(l: &[f64]) -> Vec<f64> {
    l.iter().map(|a| l.iter().filter(|b| *b < a).count() as f64 + (l.iter().filter(|b| *b == a).count() as f64 + 1.0) / 2.0).collect()
}

// ---------------------------------------------------------------- chances

fn order(a: f64, b: f64) -> (f64, f64) {
    if a > b { (b, a) } else { (a, b) }
}
/// what lies between two places; both on the right side: from the other side, which keeps small values exact
fn slice(a: f64, b: f64, below: impl Fn(f64) -> f64) -> f64 {
    if a > 0.0 { below(-a) - below(-b) } else { below(b) - below(a) }
}
fn normal(z: f64) -> f64 {
    libm::erfc(-z / std::f64::consts::SQRT_2) / 2.0
}
fn student(z: f64, n: f64) -> f64 {
    if z.is_infinite() {
        return (z > 0.0) as u8 as f64;
    }
    let part = z * z / (n + z * z);
    let tail = if part < 0.5 { 0.5 - beta_part(part, 0.5, n / 2.0) / 2.0 } else { beta_part(n / (n + z * z), n / 2.0, 0.5) / 2.0 };
    if z > 0.0 { 1.0 - tail } else { tail }
}
fn squares(z: f64, k: f64) -> f64 {
    if z <= 0.0 { 0.0 } else if z.is_infinite() { 1.0 } else { gamma_part(k / 2.0, z / 2.0) }
}
/// n (n - 1) (n - 2) ..., k factors; k may be broken
fn fall(n: f64, k: f64) -> f64 {
    if k >= 0.0 && k.fract() == 0.0 && k < 1e6 { (0..k as u64).fold(1.0, |s, i| s * (n - i as f64)) } else { libm::tgamma(n + 1.0) / libm::tgamma(n - k + 1.0) }
}
fn binomial(k: f64, n: f64, p: f64) -> f64 {
    let p = p.clamp(0.0, 1.0);
    if !n.is_finite() || p.is_nan() {
        f64::NAN
    } else if k < 0.0 || k > n {
        0.0
    } else if p == 0.0 || p == 1.0 {
        (k == n * p) as u8 as f64
    } else {
        (libm::lgamma(n + 1.0) - libm::lgamma(k + 1.0) - libm::lgamma(n - k + 1.0) + k * p.ln() + (n - k) * (-p).ln_1p()).exp()
    }
}
fn poisson(k: f64, m: f64) -> f64 {
    if k < 0.0 { 0.0 } else { (k * m.ln() - m - libm::lgamma(k + 1.0)).exp() }
}
fn add_up(from: f64, to: f64, chance: impl Fn(f64) -> f64) -> f64 {
    if from.is_nan() || to.is_nan() {
        return f64::NAN;
    }
    let (mut k, mut s) = (from.ceil(), 0.0);
    while k <= to {
        s += chance(k);
        k += 1.0;
    }
    s
}
/// the first whole number at which the chances have added up to c
fn first(c: f64, from: f64, to: f64, chance: impl Fn(f64) -> f64) -> f64 {
    if !(0.0..=1.0).contains(&c) {
        return f64::NAN;
    }
    if c == 1.0 {
        return to;
    }
    let (mut k, mut s) = (from, chance(from));
    while s < c && k < to && k < 1e7 {
        k += 1.0;
        s += chance(k);
    }
    k
}
/// where `below` reaches c
fn solve(c: f64, least: f64, below: impl Fn(f64) -> f64) -> f64 {
    if !(0.0..=1.0).contains(&c) {
        return f64::NAN;
    }
    if c == 0.0 {
        return least;
    }
    if c == 1.0 {
        return f64::INFINITY;
    }
    let (mut a, mut b) = (if least == 0.0 { 0.0 } else { -1.0 }, 1.0);
    while least < 0.0 && below(a) > c {
        a *= 2.0;
    }
    while below(b) < c && b < 1e300 {
        b *= 2.0;
    }
    for _ in 0..200 {
        let m = (a + b) / 2.0;
        if m == a || m == b {
            break;
        }
        if below(m) < c { a = m } else { b = m }
    }
    if a.abs() < 1e-14 && b.abs() < 1e-14 { 0.0 } else { (a + b) / 2.0 }
}
/// the lower incomplete gamma function as a part of the whole
fn gamma_part(a: f64, z: f64) -> f64 {
    let front = (a * z.ln() - z - libm::lgamma(a)).exp();
    if z < a + 1.0 {
        let (mut s, mut t, mut n) = (1.0 / a, 1.0 / a, a);
        for _ in 0..10000 {
            n += 1.0;
            t *= z / n;
            s += t;
            if t.abs() < s.abs() * 1e-17 {
                break;
            }
        }
        s * front
    } else {
        let mut b = z + 1.0 - a;
        let (mut c, mut d) = (1e300, 1.0 / b);
        let mut h = d;
        for i in 1..10000 {
            let k = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = 1.0 / small(k * d + b);
            c = small(b + k / c);
            h *= d * c;
            if (d * c - 1.0).abs() < 1e-16 {
                break;
            }
        }
        1.0 - h * front
    }
}
fn small(x: f64) -> f64 {
    if x.abs() < 1e-300 { 1e-300 } else { x }
}
/// the incomplete beta function as a part of the whole
fn beta_part(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    let front = (libm::lgamma(a + b) - libm::lgamma(a) - libm::lgamma(b) + a * x.ln() + b * (-x).ln_1p()).exp();
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - front * beta_chain(1.0 - x, b, a) / b;
    }
    front * beta_chain(x, a, b) / a
}
fn beta_chain(x: f64, a: f64, b: f64) -> f64 {
    let (mut c, mut d) = (1.0, 1.0 / small(1.0 - (a + b) * x / (a + 1.0)));
    let mut h = d;
    for m in 1..10000 {
        let m = m as f64;
        for k in [m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m)), -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0))] {
            d = 1.0 / small(1.0 + k * d);
            c = small(1.0 + k / c);
            h *= d * c;
        }
        if (d * c - 1.0).abs() < 1e-16 {
            break;
        }
    }
    h
}

/// derivative number n of ln(gamma)'
fn poly_gamma(n: f64, x: f64) -> f64 {
    if !(n >= 0.0) || n.fract() != 0.0 || x.is_nan() {
        return f64::NAN;
    }
    if x <= 0.0 && x.fract() == 0.0 {
        return if n % 2.0 == 0.0 { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let factorial = libm::tgamma(n + 1.0);
    let sign = if n % 2.0 == 0.0 { -1.0 } else { 1.0 };
    // up to where the series is exact, step by step
    let (mut x, mut s) = (x, 0.0);
    while x < 20.0 + n {
        s += sign * factorial / x.powf(n + 1.0);
        x += 1.0;
    }
    const B: [f64; 8] = [1.0 / 6.0, -1.0 / 30.0, 1.0 / 42.0, -1.0 / 30.0, 5.0 / 66.0, -691.0 / 2730.0, 7.0 / 6.0, -3617.0 / 510.0];
    let series: f64 = B.iter().enumerate().map(|(i, b)| { let k = 2.0 * (i as f64 + 1.0); b * libm::tgamma(k + n) / libm::tgamma(k + 1.0) / x.powf(k + n) }).sum();
    if n == 0.0 { s + x.ln() - 0.5 / x - series } else { s + sign * (libm::tgamma(n) / x.powf(n) + factorial / (2.0 * x.powf(n + 1.0)) + series) }
}

// ---------------------------------------------------------------- integrals

const PLACES: [f64; 8] = [0.991455371120812639206854697526329, 0.949107912342758524526189684047851, 0.864864423359769072789712788640926, 0.741531185599394439863864773280788,
    0.586087235467691130294144691693013, 0.405845151377397166906606412076961, 0.207784955007898467600689403773245, 0.0];
const FINE: [f64; 8] = [0.022935322010529224963732008058970, 0.063092092629978553290700663189204, 0.104790010322250183839876322541518, 0.140653259715525918745189590510238,
    0.169004726639267902826583426598550, 0.190350578064785409913256402421014, 0.204432940075298892414161999234649, 0.209482141084727828012999174891714];
const COARSE: [f64; 4] = [0.129484966168869693270611432679082, 0.279705391489276667901467771423780, 0.381830050505118944950369775488975, 0.417959183673469387755102040816327];

/// The area under f, by Gauss and Kronrod, halving where it isn't exact yet. Desmos has a method of its own: the last digits differ.
pub fn integral(a: f64, b: f64, f: &mut dyn FnMut(f64) -> f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        return 0.0;
    }
    if a > b {
        return -integral(b, a, f);
    }
    if a.is_infinite() && b.is_infinite() {
        return integral(a, 0.0, f) + integral(0.0, b, f);
    }
    if a.is_infinite() {
        return integral(-b, f64::INFINITY, &mut |x| f(-x));
    }
    if b.is_infinite() {
        // x = a + (1 - s) / s: the far end comes to 0, where numbers are finest
        return integral(0.0, 1.0, &mut |s| f(a + (1.0 - s) / s) / s / s);
    }
    let mut piece = |a: f64, b: f64| {
        let (m, h) = ((a + b) / 2.0, (b - a) / 2.0);
        let (mut fine, mut coarse) = (0.0, 0.0);
        for i in 0..8 {
            let y = if i == 7 { f(m) } else { f(m - h * PLACES[i]) + f(m + h * PLACES[i]) };
            fine += FINE[i] * y;
            if i % 2 == 1 {
                coarse += COARSE[i / 2] * y;
            }
        }
        (fine * h, ((fine - coarse) * h).abs())
    };
    let (whole, off) = piece(a, b);
    let mut open = vec![(a, b, whole, off)];
    let (mut sum, mut count) = (0.0, 0);
    let mut size = whole.abs();
    while let Some((a, b, y, off)) = open.pop() {
        if !y.is_finite() {
            return f64::NAN;
        }
        let m = (a + b) / 2.0;
        if (m <= a || m >= b) && off > 1e-9 * size {
            return f64::NAN;
        }
        if off <= 1e-14 * size.max(1e-300) || off <= 1e-15 * y.abs() || m <= a || m >= b {
            sum += y;
            continue;
        }
        count += 1;
        if count > 4000 {
            return if off < 1e-7 * size.max(1.0) { sum + y + open.iter().map(|o| o.2).sum::<f64>() } else { f64::NAN };
        }
        for (a, b) in [(a, m), (m, b)] {
            let (y, off) = piece(a, b);
            size = size.max(y.abs());
            open.push((a, b, y, off));
        }
    }
    sum
}
