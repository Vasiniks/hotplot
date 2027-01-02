//! Functions that are only looked up when a graph uses them: Desmos's hidden ones (plugin/skills/hotplot/manual/functions.md), statistics, chances, colours.
//! Each was compared with the real Desmos (tests/formulas.json).
use crate::row::Row;
use crate::complex;
use crate::num::{float, int, Num, ZERO};
use crate::shapes;
use crate::things::{self, Chance, Spread};
use crate::value::{Point, Thing, Ty, Val, NO_POINT};
use std::f64::consts::PI;
use std::borrow::Cow;
use std::rc::Rc;

/// What it takes, one letter each: n a number, p a point, g a polygon, t a turn (all of these also lists: element by element),
/// c a colour, d a distribution, m a matrix, a an angle, i anything a test gives (things.rs `tells` which function it has);
/// L a list of numbers as a whole, A any list as a whole, Q a list of matrices. `*`: a single L may also stand as several numbers.
/// Several with one name: the first that fits. A name with a blank before it can't be typed.
pub struct Extra {
    pub name: &'static str,
    pub takes: &'static str,
    /// how many must be there
    pub least: usize,
    /// None: the kind of its first list
    pub gives: Option<Ty>,
    pub work: fn(&[Val]) -> Y,
}

/// what a letter of `takes` stands for
pub fn fits(letter: u8, name: &str, ty: Ty) -> bool {
    let one = ty.element();
    match letter {
        b'L' => matches!(ty, Ty::Nums | Ty::Empty),
        b'A' => ty.is_list() || ty == Ty::Empty,
        b'Q' => ty == Ty::Things(Thing::Matrix),
        _ if ty == Ty::Empty => true,
        b'n' => one == Ty::Num,
        b'p' => one == Ty::Point,
        b'g' => one == Ty::Polygon,
        b't' => one == Ty::Turn,
        b'c' => one == Ty::Color,
        b'd' => one == Ty::Thing(Thing::Spread),
        b'm' => one == Ty::Thing(Thing::Matrix),
        b'z' => one == Ty::Thing(Thing::Complex),
        b'Z' => ty == Ty::Things(Thing::Complex),
        b's' => one == Ty::Thing(Thing::Space),
        // a point of the 3D calculator, also one on its xy plane
        b'w' => matches!(one, Ty::Point | Ty::Thing(Thing::Space)),
        b'S' => ty == Ty::Things(Thing::Space),
        // of the 3D calculator: a segment, a vector, an object
        b'|' => one == Ty::Thing(Thing::Stick),
        b'^' => one == Ty::Thing(Thing::Arrow),
        b'#' => crate::value::is_solid(one),
        b'a' => one == Ty::Thing(Thing::Angle),
        // of the geometry calculator: a line in the wide sense, a vector, a circle or arc, what has a length, a segment, an angle, one with a
        // direction, what can cross, what can be moved; K: a list of points as a whole
        b'l' => shapes::is_line(one),
        b'v' => one == Ty::Thing(Thing::Vector),
        b'e' => shapes::is_round(one),
        b'h' => matches!(one, Ty::Segment | Ty::Thing(Thing::Vector | Thing::Arc)),
        b'q' => one == Ty::Segment,
        b'k' => shapes::is_corner(one),
        b'u' => one == Ty::Thing(Thing::Turning),
        b'x' => shapes::is_line(one) || shapes::is_round(one),
        b'o' => shapes::is_object(one),
        b'K' => ty == Ty::Points,
        _ => matches!(one, Ty::Thing(t) if things::tells(name, t)),
    }
}

pub fn find(name: &str) -> Option<usize> {
    static PLACES: std::sync::OnceLock<std::collections::HashMap<&str, usize>> = std::sync::OnceLock::new();
    // the first of several with one name
    PLACES.get_or_init(|| ALL.iter().enumerate().rev().map(|(i, e)| (e.name, i)).collect()).get(name).copied()
}

type Y = Result<Val, Cow<'static, str>>;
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
/// two lists, the longer one cut
fn pairs(v: &[Val]) -> (Vec<f64>, Vec<f64>) {
    list(&v[0]).into_iter().zip(list(&v[1])).unzip()
}
fn whole(l: impl Iterator<Item = usize>) -> Y {
    Ok(Val::Nums(Row::new(l.map(int).collect())))
}
fn corners(v: &Val) -> &[Point] {
    if let Val::Polygon(p) = v { p } else { &[] }
}

fn beside(v: &[Val], f: impl Fn(Num, Num) -> Num) -> Val {
    let (a, b) = (v[0].space(), v[1].space());
    Val::of_space([0, 1, 2].map(|k| f(a[k], b[k])))
}
/// corners and numbers one after the other
fn solid(what: Thing, v: &[Val]) -> Val {
    let facts = v.iter().flat_map(|v| match v { Val::Point(p) => vec![p[0], p[1], ZERO], Val::Num(n) => vec![*n], v => v.space().to_vec() });
    Val::Thing(std::rc::Rc::new(crate::value::Data::Facts(what, facts.map(crate::value::Fact::One).collect())))
}
/// how long a way in space is: to the last digit what the 3D calculator says (first y with z, then with x; measured)
fn long_in_space(p: [f64; 3]) -> f64 {
    let two = |a: f64, b: f64| { let (a, b) = (a.abs().max(b.abs()), a.abs().min(b.abs())); if a == 0.0 || a.is_infinite() { a } else { a * (1.0 + (b / a) * (b / a)).sqrt() } };
    if p.iter().any(|x| x.is_nan()) { f64::NAN } else { two(p[0], two(p[1], p[2])) }
}
/// made k times as large, seen from (0,0,0), and moved by `to`
fn solid_moved(v: &Val, k: Num, to: [Num; 3]) -> Val {
    let Val::Thing(d) = v else { return Val::None };
    let crate::value::Data::Facts(what, facts) = &**d else { return Val::None };
    let (round, arrow) = (*what == Thing::Globe, *what == Thing::Arrow);
    if arrow {
        // it stays where it starts
        let (a, w) = (solid_end(v, false), way(v));
        return arrow_from(a, w.map(|x| x.mul(k)));
    }
    let facts = (0..facts.len()).map(|i| { let n = d.fact(i).mul(k); if round && i == 3 { n } else { n.add(to[i % 3]) } });
    Val::Thing(std::rc::Rc::new(crate::value::Data::Facts(*what, facts.map(crate::value::Fact::One).collect())))
}
fn arrow_from(a: [Num; 3], way: [Num; 3]) -> Val {
    solid(Thing::Arrow, &[Val::of_space(a), Val::of_space([0, 1, 2].map(|k| a[k].add(way[k])))])
}
/// two vectors: what comes of it starts where the first one does
fn arrows(v: &[Val], f: impl Fn([Num; 3], [Num; 3]) -> [Num; 3]) -> Val {
    arrow_from(solid_end(&v[0], false), f(way(&v[0]), way(&v[1])))
}
/// ... the same on the plane
fn flat_arrows(a: &Val, f: impl Fn(Point) -> Point) -> Val {
    let p = shapes::points(a);
    let w = f([p[1][0].sub(p[0][0]), p[1][1].sub(p[0][1])]);
    shapes::through(Thing::Vector, &[p[0], [p[0][0].add(w[0]), p[0][1].add(w[1])]])
}
fn flat_way(v: &Val) -> Point {
    let p = shapes::points(v);
    [p[1][0].sub(p[0][0]), p[1][1].sub(p[0][1])]
}
/// the way from the first point of a segment or vector to the second
fn way(v: &Val) -> [Num; 3] {
    let Val::Thing(d) = v else { return [ZERO; 3] };
    [0, 1, 2].map(|k| d.fact(k + 3).sub(d.fact(k)))
}
fn solid_end(v: &Val, last: bool) -> [Num; 3] {
    let Val::Thing(d) = v else { return [ZERO; 3] };
    [0, 1, 2].map(|k| d.fact(k + 3 * last as usize))
}
fn inner(a: [Num; 3], b: [Num; 3]) -> Num {
    a[0].mul(b[0]).add(a[1].mul(b[1])).add(a[2].mul(b[2]))
}
fn in_all(l: &Val) -> [Num; 3] {
    (0..l.len()).map(|i| l.at(i).space()).fold([ZERO; 3], |a, b| [0, 1, 2].map(|k| a[k].add(b[k])))
}

/// in the polygon or on its outline
fn holds(p: &[Point], x: f64, y: f64) -> bool {
    let ends = p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| (a[0].v(), a[1].v(), b[0].v(), b[1].v()));
    crate::frame::inside(p, x, y) || ends.into_iter().any(|(a, b, c, d)| {
        let long = (c - a).hypot(d - b);
        ((c - a) * (y - b) - (d - b) * (x - a)).abs() <= 1e-12 * long.max(1.0) && (x - a) * (x - c) + (y - b) * (y - d) <= 0.0
    })
}

const N: Option<Ty> = Some(Ty::Num);
const P: Option<Ty> = Some(Ty::Point);
const G: Option<Ty> = Some(Ty::Polygon);
const T: Option<Ty> = Some(Ty::Turn);
const S: Option<Ty> = Some(Ty::Segment);
const L: Option<Ty> = Some(Ty::Nums);
const C: Option<Ty> = Some(Ty::Color);
const D: Option<Ty> = Some(Ty::Thing(Thing::Spread));
const M: Option<Ty> = Some(Ty::Thing(Thing::Matrix));
const MS: Option<Ty> = Some(Ty::Things(Thing::Matrix));
const A: Option<Ty> = Some(Ty::Thing(Thing::Angle));
const T1: Option<Ty> = Some(Ty::Thing(Thing::MeanT));
const T2: Option<Ty> = Some(Ty::Thing(Thing::MeansT));
const Z1: Option<Ty> = Some(Ty::Thing(Thing::MeanZ));
const Z2: Option<Ty> = Some(Ty::Thing(Thing::MeansZ));
const P1: Option<Ty> = Some(Ty::Thing(Thing::PartZ));
const P2: Option<Ty> = Some(Ty::Thing(Thing::PartsZ));
const FIT: Option<Ty> = Some(Ty::Thing(Thing::Fit));
const INDEP: Option<Ty> = Some(Ty::Thing(Thing::Independence));
const TONE: Option<Ty> = Some(Ty::Thing(Thing::Tone));
const Z: Option<Ty> = Some(Ty::Thing(Thing::Complex));
const SP: Option<Ty> = Some(Ty::Thing(Thing::Space));
const ZS: Option<Ty> = Some(Ty::Things(Thing::Complex));
const LINE: Option<Ty> = Some(Ty::Thing(Thing::Line));
const RAY: Option<Ty> = Some(Ty::Thing(Thing::Ray));
const VECTOR: Option<Ty> = Some(Ty::Thing(Thing::Vector));
const CIRCLE: Option<Ty> = Some(Ty::Thing(Thing::Circle));
const ARC: Option<Ty> = Some(Ty::Thing(Thing::Arc));
const CORNER: Option<Ty> = Some(Ty::Thing(Thing::Corner));
const TURNING: Option<Ty> = Some(Ty::Thing(Thing::Turning));
const PS: Option<Ty> = Some(Ty::Points);
const SS: Option<Ty> = Some(Ty::Segments);
const CORNERS: Option<Ty> = Some(Ty::Things(Thing::Corner));
const TURNINGS: Option<Ty> = Some(Ty::Things(Thing::Turning));
const RANGE: Option<Ty> = Some(Ty::Thing(Thing::Interval));

macro_rules! all {
    ($($name:literal $takes:literal $least:literal $gives:ident $work:expr;)*) => { pub static ALL: &[Extra] = &[$(Extra { name: $name, takes: $takes, least: $least, gives: $gives, work: $work }),*]; };
}
const STICK: Option<Ty> = Some(Ty::Thing(Thing::Stick));
const ARROW: Option<Ty> = Some(Ty::Thing(Thing::Arrow));
const TRIANGLE: Option<Ty> = Some(Ty::Thing(Thing::Triangle));
const GLOBE: Option<Ty> = Some(Ty::Thing(Thing::Globe));
const SAME: Option<Ty> = None;
all! {
    // numbers
    "hypot" "nn" 2 N |v| y(crate::js::hypot(x(v, 0), x(v, 1)));
    "rtxsqpone" "n" 1 N |v| y(crate::js::hypot(x(v, 0), 1.0));
    "rtxsqmone" "n" 1 N |v| { let a = x(v, 0).abs(); y((a - 1.0).sqrt() * (a + 1.0).sqrt()) };
    "logbase" "nn" 2 N |v| y(if x(v, 1) <= 0.0 { f64::NAN } else { crate::js::ln(x(v, 0)) / crate::js::ln(x(v, 1)) });
    "factorial" "n" 1 N |v| Ok(Val::Num(crate::run::un(crate::code::Un::Fact, v[0].num())));
    "polyGamma" "nn" 2 N |v| y(poly_gamma(x(v, 0), x(v, 1)));
    "nCr" "nn" 2 N |v| y(choose(x(v, 0), x(v, 1)));
    "nPr" "nn" 2 N |v| y(fall(x(v, 0), x(v, 1)));
    "sech" "n" 1 N |v| y(1.0 / crate::js::cosh(x(v, 0)));
    "csch" "n" 1 N |v| y(1.0 / crate::js::sinh(x(v, 0)));
    "coth" "n" 1 N |v| y(1.0 / crate::js::tanh(x(v, 0)));
    "arcsinh" "n" 1 N |v| y(crate::js::asinh(x(v, 0)));
    "arccosh" "n" 1 N |v| y(crate::js::acosh(x(v, 0)));
    "arctanh" "n" 1 N |v| y(crate::js::atanh(x(v, 0)));
    "arcsech" "n" 1 N |v| y(crate::js::acosh(1.0 / x(v, 0)));
    "arccsch" "n" 1 N |v| y(crate::js::asinh(1.0 / x(v, 0)));
    "arccoth" "n" 1 N |v| y(crate::js::atanh(1.0 / x(v, 0)));
    "arcsec" "n" 1 N |v| y(crate::js::acos(1.0 / x(v, 0)));
    "arccsc" "n" 1 N |v| y(crate::js::asin(1.0 / x(v, 0)));
    "arccot" "n" 1 N |v| { let a = x(v, 0); y(if a > 0.0 { crate::js::atan(1.0 / a) } else { std::f64::consts::FRAC_PI_2 - crate::js::atan(a) }) };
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
    "corr" "LL" 2 N |v| { let (a, b) = pairs(v); y(alike(&a, &b)) };
    "spearman" "LL" 2 N |v| { let (a, b) = pairs(v); y(alike(&ranks(&a), &ranks(&b))) };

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
    "addTangentPolygon" "gg" 2 G |v| { let (a, b) = (corners(&v[0]), corners(&v[1])); if a.len() != b.len() { return Err("Sorry, I don't understand this.".into()); } Ok(Val::Polygon(Rc::new(a.iter().zip(b).map(|(&a, &b)| plus(a, b)).collect()))) };

    // chances
    "normalcdf" "nnnn" 2 N |v| { let (m, s) = (or(v, 2, 0.0), or(v, 3, 1.0).abs()); let (a, b) = order(x(v, 0), x(v, 1)); y(if s == 0.0 { (a <= m && m <= b) as u8 as f64 } else { slice((a - m) / s, (b - m) / s, normal) }) };
    "normalpdf" "nnn" 1 N |v| { let s = or(v, 2, 1.0).abs(); let z = (x(v, 0) - or(v, 1, 0.0)) / s; y((-z * z / 2.0).exp() / (s * (2.0 * std::f64::consts::PI).sqrt())) };
    "invNorm" "n" 1 N |v| y(solve(x(v, 0), f64::NEG_INFINITY, normal));
    "tcdf" "nnnnn" 5 N |v| { let (n, m, s) = (x(v, 2), x(v, 3), x(v, 4)); let (a, b) = order((x(v, 0) - m) / s, (x(v, 1) - m) / s); y(slice(a, b, |z| student(z, n))) };
    "tpdf" "nn" 2 N |v| y(student_density(x(v, 0), x(v, 1)));
    "invT" "nn" 2 N |v| y(solve(x(v, 0), f64::NEG_INFINITY, |z| student(z, x(v, 1))));
    "chisqcdf" "nnn" 3 N |v| { let (a, b) = order(x(v, 0), x(v, 1)); y(squares(b, x(v, 2)) - squares(a, x(v, 2))) };
    "chisqpdf" "nn" 2 N |v| y(squares_density(x(v, 0), x(v, 1)));
    "invChisq" "nn" 2 N |v| y(solve(x(v, 0), 0.0, |z| squares(z, x(v, 1))));
    "binompdf" "nnn" 2 N |v| y(binomial(nearest(x(v, 0)), x(v, 1).round(), or(v, 2, 0.5)));
    "binomcdf" "nnnn" 3 N |v| { let (n, p) = (x(v, 2).round(), or(v, 3, 0.5)); let (a, b) = order(x(v, 0), x(v, 1)); y(if a.is_nan() || b.is_nan() { f64::NAN } else { add_up(a.max(0.0), b.min(n), |k| binomial(k, n, p)) }) };
    "invBinom" "nnn" 3 N |v| { let (n, p) = (x(v, 1).round(), x(v, 2)); y(first(x(v, 0), 0.0, n, |k| binomial(k, n, p))) };
    "poissonpdf" "nn" 2 N |v| y(poisson(nearest(x(v, 0)), x(v, 1)));
    "poissoncdf" "nnn" 3 N |v| { let m = x(v, 2); let (a, b) = order(x(v, 0), x(v, 1)); y(if b == f64::INFINITY { 1.0 - add_up(0.0, a.ceil() - 1.0, |k| poisson(k, m)) } else { add_up(a.max(0.0), b, |k| poisson(k, m)) }) };
    "invPoisson" "nn" 2 N |v| { let m = x(v, 1); y(first(x(v, 0), 0.0, f64::INFINITY, |k| poisson(k, m))) };
    "geopdf" "nn" 2 N |v| { let (k, p) = (nearest(x(v, 0)), x(v, 1).clamp(0.0, 1.0)); y(if k < 1.0 { 0.0 } else { p * (1.0 - p).powf(k - 1.0) }) };
    "geocdf" "nnn" 3 N |v| { let q = 1.0 - x(v, 2).clamp(0.0, 1.0); let (a, b) = order(x(v, 0), x(v, 1)); y(q.powf(a.ceil().max(1.0) - 1.0) - q.powf(b.floor().max(0.0))) };
    "invGeo" "nn" 2 N |v| { let (c, p) = (x(v, 0), x(v, 1).clamp(0.0, 1.0)); y(if !(0.0..=1.0).contains(&c) { f64::NAN } else if p == 1.0 { 1.0 } else if c == 1.0 { f64::INFINITY } else { ((1.0 - c).ln() / (1.0 - p).ln()).ceil().max(1.0) }) };
    "uniformpdf" "nnn" 1 N |v| { let (a, b) = (or(v, 1, 0.0), or(v, 2, 1.0)); y(if a > b { f64::NAN } else if (a..=b).contains(&x(v, 0)) { 1.0 / (b - a) } else { 0.0 }) };
    "uniformcdf" "nnnn" 2 N |v| { let (a, b) = (or(v, 2, 0.0), or(v, 3, 1.0)); let (from, to) = order(x(v, 0), x(v, 1)); y(if a > b { f64::NAN } else { (to.clamp(a, b) - from.clamp(a, b)) / (b - a) }) };
    "invUniform" "nnn" 3 N |v| { let (c, a, b) = (x(v, 0), x(v, 1), x(v, 2)); y(if !(0.0..=1.0).contains(&c) || a > b { f64::NAN } else { a + c * (b - a) }) };
    "chisqIndependenceExpectedValues" "LL" 2 L |v| { let (r, c) = (list(&v[0]), list(&v[1])); let all: f64 = r.iter().sum(); Ok(Val::Nums(Row::new(c.iter().flat_map(|c| r.iter().map(move |r| float(r * c / all))).collect()))) };
    "validateSampleCount" "n" 1 N |v| if x(v, 0) >= 0.0 && x(v, 0).is_finite() { Ok(v[0].clone()) } else { Err("Sample size must be a finite, non-negative number.".into()) };

    // distributions
    "normaldist" "nn" 0 D |v| dist(Chance::Normal, [or(v, 0, 0.0), or(v, 1, 1.0), 0.0]);
    "tdist" "nnn" 1 D |v| dist(Chance::T, [x(v, 0), or(v, 1, 0.0), or(v, 2, 1.0)]);
    "chisqdist" "n" 1 D |v| dist(Chance::Chi, [x(v, 0), 0.0, 0.0]);
    "uniformdist" "nn" 0 D |v| dist(Chance::Uniform, [or(v, 0, 0.0), or(v, 1, 1.0), 0.0]);
    "binomialdist" "nn" 1 D |v| dist(Chance::Binomial, [x(v, 0), or(v, 1, 0.5), 0.0]);
    "poissondist" "n" 1 D |v| dist(Chance::Poisson, [x(v, 0), 0.0, 0.0]);
    "geodist" "n" 0 D |v| dist(Chance::Geo, [or(v, 0, 0.5), 0.0, 0.0]);
    "discretedist" "LL" 1 D |v| discrete(&list(&v[0]), v.get(1).map(list));
    "pdf" "dn" 2 N |v| of(v, |s| s.pdf(x(v, 1)));
    "cdf" "dn" 2 N |v| of(v, |s| s.cdf(x(v, 1)));
    "cdf" "dnn" 3 N |v| of(v, |s| s.between(x(v, 1), x(v, 2)));
    "mean" "d" 1 N |v| of(v, Spread::mean);
    "median" "d" 1 N |v| of(v, Spread::median);
    "var" "d" 1 N |v| of(v, Spread::var);
    "stdev" "d" 1 N |v| of(v, |s| s.var().sqrt());
    "quantile" "dn" 2 N |v| of(v, |s| s.inverse(x(v, 1)));
    "inversecdf" "dn" 2 N |v| of(v, |s| s.inverse(x(v, 1)));
    "inversecdf" "Ln" 2 N |v| { let q = x(v, 1); y(if (0.0..=1.0).contains(&q) { between(&list(&v[0]), q * (v[0].len() as f64 - 1.0)) } else { f64::NAN }) };

    // tests
    "tscore" "Ln" 1 N |v| if v[0].len() == 0 { y(f64::NAN) } else { y(things::ask("score", &things::null(&things::mean_t_of(&list(&v[0]))?, or(v, 1, 0.0)))) };
    "ttest" "L" 1 T1 |v| things::mean_t_of(&list(&v[0]));
    "ttest" "LL" 2 T2 |v| things::means_t_of(&list(&v[0]), &list(&v[1]));
    "ttest" "nnn" 3 T1 |v| things::mean_t(x(v, 0), x(v, 1), x(v, 2));
    "ttest" "nnnnnn" 6 T2 |v| things::means_t([0, 1, 2, 3, 4, 5].map(|i| x(v, i)));
    "ztest" "Ln" 2 Z1 |v| { let (n, m) = things::mean_of(&list(&v[0])); Ok(things::facts(Thing::MeanZ, &[n, m, x(v, 1)])) };
    "ztest" "LnLn" 4 Z2 |v| { let (a, b) = (things::mean_of(&list(&v[0])), things::mean_of(&list(&v[2]))); Ok(things::facts(Thing::MeansZ, &[a.0, a.1, x(v, 1), b.0, b.1, x(v, 3)])) };
    "ztest" "nnn" 3 Z1 |v| Ok(things::facts(Thing::MeanZ, &[0, 1, 2].map(|i| x(v, i))));
    "ztest" "nnnnnn" 6 Z2 |v| Ok(things::facts(Thing::MeansZ, &[0, 1, 2, 3, 4, 5].map(|i| x(v, i))));
    "zproptest" "nn" 2 P1 |v| Ok(things::facts(Thing::PartZ, &[0, 1].map(|i| x(v, i))));
    "zproptest" "nnnn" 4 P2 |v| Ok(things::facts(Thing::PartsZ, &[0, 1, 2, 3].map(|i| x(v, i))));
    "chisqgof" "LL" 1 FIT |v| things::goodness(&list(&v[0]), v.get(1).map(list).as_deref());
    "chisqtest" "LLLLLLLLLLLLLLLLLLLLLLLL" 2 INDEP |v| things::independence(&v.iter().map(list).collect::<Vec<_>>());
    "score" "i" 1 N |v| y(things::ask("score", &v[0]));
    "p" "i" 1 N |v| y(things::ask("p", &v[0]));
    "pleft" "i" 1 N |v| y(things::ask("pleft", &v[0]));
    "pright" "i" 1 N |v| y(things::ask("pright", &v[0]));
    "dof" "i" 1 N |v| y(things::ask("dof", &v[0]));
    "estimate" "i" 1 N |v| y(things::ask("estimate", &v[0]));
    "stderr" "i" 1 N |v| y(things::ask("stderr", &v[0]));
    "lower" "i" 1 N |v| y(things::ask("lower", &v[0]));
    "upper" "i" 1 N |v| y(things::ask("upper", &v[0]));
    "conf" "in" 2 RANGE |v| things::conf(&v[0], x(v, 1));
    "null" "in" 2 SAME |v| Ok(things::null(&v[0], x(v, 1)));

    // [a,b,c...z] with first values that have to be worked out
    " steps" "Ln" 2 L |v| {
        let (l, to) = (list(&v[0]), x(v, 1));
        let step = l[1] - l[0];
        let count = ((to - l[0]) / step).round() + 1.0;
        if !(1.0..=10_000.0).contains(&count) || l.windows(2).any(|w| (w[1] - w[0] - step).abs() > 1e-9 * step.abs().max(w[1].abs())) {
            return Err("Ranges must be arithmetic sequences.".into());
        }
        Ok(Val::Nums(Row::new((0..count as usize).map(|i| float(l[0] + step * i as f64)).collect())))
    };
    " contains" "gp" 2 N |v| { let (p, at) = (corners(&v[0]), v[1].point()); Ok(Val::Num(int(holds(p, at[0].v(), at[1].v()) as usize))) };
    // [... for i=L;j=K]
    " grid" "Ln" 2 M |v| { let wide = x(v, 1) as usize; if v[0].len() == 0 { Err("Empty matrices are not allowed.".into()) } else { Ok(Val::Thing(Rc::new(crate::value::Data::Matrix { wide, cells: v[0].nums().to_vec() }))) } };
    " gcd" "L" 1 N |v| Ok(fold_all(&v[0], crate::code::Bin::Gcd));
    " lcm" "L" 1 N |v| Ok(fold_all(&v[0], crate::code::Bin::Lcm));
    "nthroot" "nn" 2 N |v| y(root(x(v, 0), x(v, 1)));
    "tone" "nn" 1 TONE |v| Ok(things::facts(Thing::Tone, &[x(v, 0), or(v, 1, 0.5)]));

    // matrices
    "det" "m" 1 N |v| things::matrices("det", v);
    "rank" "m" 1 N |v| things::matrices("rank", v);
    "trace" "m" 1 N |v| things::matrices("trace", v);
    "rref" "m" 1 M |v| things::matrices("rref", v);
    "transpose" "m" 1 M |v| things::matrices("transpose", v);
    "rows" "m" 1 MS |v| things::matrices("rows", v);
    "columns" "m" 1 MS |v| things::matrices("columns", v);
    "total" "Q" 1 M |v| things::sum_of(&v[0], false);
    "mean" "Q" 1 M |v| things::sum_of(&v[0], true);
    " m+m" "mm" 2 M |v| things::matrices("m+m", v);
    " m-m" "mm" 2 M |v| things::matrices("m-m", v);
    " m*m" "mm" 2 M |v| things::matrices("m*m", v);
    " m*n" "mn" 2 M |v| things::matrices("m*n", v);
    " m/n" "mn" 2 M |v| things::matrices("m/n", v);
    " m^n" "mn" 2 M |v| things::matrices("m^n", v);
    " m*p" "mp" 2 P |v| things::matrices("m*p", v);
    " m*s" "ms" 2 SP |v| things::matrices("m*s", v);
    " m*g" "mg" 2 G |v| things::matrices("m*g", v);
    " cell" "mnn" 3 N |v| things::matrices("cell", v);
    " part" "mLL" 3 M |v| things::matrices("part", v);

    // points in space
    " space" "nnn" 3 SP |v| Ok(Val::of_space([0, 1, 2].map(|k| v[k].num())));
    " s+s" "ss" 2 SP |v| Ok(beside(v, |a, b| a.add(b)));
    " s-s" "ss" 2 SP |v| Ok(beside(v, |a, b| a.sub(b)));
    " s*n" "sn" 2 SP |v| Ok(Val::of_space(v[0].space().map(|a| a.mul(v[1].num()))));
    " s/n" "sn" 2 SP |v| Ok(Val::of_space(v[0].space().map(|a| a.div(v[1].num()))));
    " s.s" "ss" 2 N |v| { let (a, b) = (v[0].space(), v[1].space()); Ok(Val::Num(a[0].mul(b[0]).add(a[1].mul(b[1])).add(a[2].mul(b[2])))) };
    " sxs" "ss" 2 SP |v| { let (a, b) = (v[0].space(), v[1].space()); let part = |i: usize, j: usize| a[i].mul(b[j]).sub(a[j].mul(b[i])); Ok(Val::of_space([part(1, 2), part(2, 0), part(0, 1)])) };
    " cr" "c" 1 N |v| Ok(Val::Num(part_of_colour(&v[0], 0)));
    " cg" "c" 1 N |v| Ok(Val::Num(part_of_colour(&v[0], 1)));
    " cb" "c" 1 N |v| Ok(Val::Num(part_of_colour(&v[0], 2)));
    " sx" "s" 1 N |v| Ok(Val::Num(v[0].space()[0]));
    " sy" "s" 1 N |v| Ok(Val::Num(v[0].space()[1]));
    " sz" "s" 1 N |v| Ok(Val::Num(v[0].space()[2]));
    " snorm" "s" 1 N |v| { let p = v[0].space().map(|a| a.v()); y(long_in_space(p)) };
    " stotal" "S" 1 SP |v| Ok(Val::of_space(in_all(&v[0])));
    " smean" "S" 1 SP |v| { let n = int(v[0].len()); Ok(Val::of_space(in_all(&v[0]).map(|a| a.div(n)))) };

    // angles
    " radians" "a" 1 N |v| y(things::degrees(&v[0]).v().to_radians());
    " degrees" "a" 1 N |v| Ok(Val::Num(things::degrees(&v[0])));
    " angle" "n" 1 A |v| Ok(things::angle(v[0].num()));
    " turned" "n" 1 A |v| Ok(things::angle(float(x(v, 0) * (180.0 / PI))));
    // of a number in degrees; at full quarters exactly 0
    " sin" "n" 1 N |v| y(turned(x(v, 0)).0);
    " cos" "n" 1 N |v| y(turned(x(v, 0)).1);
    " tan" "n" 1 N |v| y(turned(x(v, 0)).2);
    " cot" "n" 1 N |v| y({ let (s, c, t) = turned(x(v, 0)); if c == 0.0 { 0.0 } else if s == 0.0 { f64::INFINITY } else { 1.0 / t } });
    " sec" "n" 1 N |v| y({ let c = turned(x(v, 0)).1; if c == 0.0 { f64::INFINITY } else { 1.0 / c } });
    " csc" "n" 1 N |v| y({ let s = turned(x(v, 0)).0; if s == 0.0 { f64::INFINITY } else { 1.0 / s } });

    // complex numbers: each also takes numbers
    " i" "" 0 Z |_| Ok(complex::val(complex::I));
    " z" "z" 1 Z |v| Ok(complex::val(complex::of(&v[0])));
    " number" "z" 1 N |v| Ok(Val::Num(complex::real(complex::of(&v[0]))));
    " zabs" "z" 1 N |v| y(complex::size(complex::of(&v[0])));
    " z=" "zz" 2 N |v| y((complex::of(&v[0]) == complex::of(&v[1])) as u8 as f64);
    "real" "z" 1 N |v| y(complex::of(&v[0]).0);
    "imag" "z" 1 N |v| y(complex::of(&v[0]).1);
    "arg" "z" 1 N |v| y(complex::arg(complex::of(&v[0])));
    "conj" "z" 1 Z |v| { let z = complex::of(&v[0]); Ok(complex::val((z.0, -z.1))) };
    "real" "n" 1 N |v| Ok(v[0].clone());
    "imag" "n" 1 N |v| y(x(v, 0) * 0.0);
    "arg" "n" 1 N |v| y(complex::arg((x(v, 0), 0.0)));
    "conj" "n" 1 N |v| Ok(v[0].clone());
    " ztotal" "Z" 1 Z |v| Ok(complex::val(complex::total(&complex::all(&v[0]))));
    " zmean" "Z" 1 Z |v| Ok(complex::val(complex::mean(&complex::all(&v[0]))));
    " zrank" "Z" 1 L |v| Ok(complex::ranks(&v[0]));
    " z" "n" 1 Z |v| Ok(complex::val(complex::of(&v[0])));
    " zsort" "Z" 1 ZS |v| Ok(complex::sorted(&v[0]));
    "var" "Z" 1 N |v| y(shared(v, 0, 1.0).0);
    "varp" "Z" 1 N |v| y(shared(v, 0, 0.0).0);
    "stdev" "Z" 1 N |v| y(shared(v, 0, 1.0).0.sqrt());
    "stdevp" "Z" 1 N |v| y(shared(v, 0, 0.0).0.sqrt());
    "mad" "Z" 1 N |v| { let l = complex::all(&v[0]); let m = complex::mean(&l); y(l.iter().map(|z| complex::size(complex::sub(*z, m))).sum::<f64>() / l.len() as f64) };
    "cov" "ZZ" 2 Z |v| Ok(complex::val(shared(v, 1, 1.0)));
    "covp" "ZZ" 2 Z |v| Ok(complex::val(shared(v, 1, 0.0)));
    "corr" "ZZ" 2 Z |v| { let l = complex::all(&v[1]); let d = (shared(v, 0, 0.0).0 * complex::spread(&l, &l, 0.0).0).sqrt(); Ok(complex::val(complex::div(shared(v, 1, 0.0), (d, 0.0)))) };
    " zsin" "z" 1 Z |v| Ok(complex::val(complex::sin(complex::of(&v[0]))));
    " zcos" "z" 1 Z |v| Ok(complex::val(complex::cos(complex::of(&v[0]))));
    " ztan" "z" 1 Z |v| Ok(complex::val(complex::tan(complex::of(&v[0]))));
    " zcot" "z" 1 Z |v| Ok(complex::val(complex::cot(complex::of(&v[0]))));
    " zsec" "z" 1 Z |v| Ok(complex::val(complex::sec(complex::of(&v[0]))));
    " zcsc" "z" 1 Z |v| Ok(complex::val(complex::csc(complex::of(&v[0]))));
    " zsinh" "z" 1 Z |v| Ok(complex::val(complex::sinh(complex::of(&v[0]))));
    " zcosh" "z" 1 Z |v| Ok(complex::val(complex::cosh(complex::of(&v[0]))));
    " ztanh" "z" 1 Z |v| Ok(complex::val(complex::tanh(complex::of(&v[0]))));
    " zcoth" "z" 1 Z |v| Ok(complex::val(complex::coth(complex::of(&v[0]))));
    " zsech" "z" 1 Z |v| Ok(complex::val(complex::sech(complex::of(&v[0]))));
    " zcsch" "z" 1 Z |v| Ok(complex::val(complex::csch(complex::of(&v[0]))));
    " zarcsin" "z" 1 Z |v| Ok(complex::val(complex::arcsin(complex::of(&v[0]))));
    " zarccos" "z" 1 Z |v| Ok(complex::val(complex::arccos(complex::of(&v[0]))));
    " zarctan" "z" 1 Z |v| Ok(complex::val(complex::arctan(complex::of(&v[0]))));
    " zarccot" "z" 1 Z |v| Ok(complex::val(complex::arccot(complex::of(&v[0]))));
    " zarcsec" "z" 1 Z |v| Ok(complex::val(complex::arcsec(complex::of(&v[0]))));
    " zarccsc" "z" 1 Z |v| Ok(complex::val(complex::arccsc(complex::of(&v[0]))));
    " zarcsinh" "z" 1 Z |v| Ok(complex::val(complex::arcsinh(complex::of(&v[0]))));
    " zarccosh" "z" 1 Z |v| Ok(complex::val(complex::arccosh(complex::of(&v[0]))));
    " zarctanh" "z" 1 Z |v| Ok(complex::val(complex::arctanh(complex::of(&v[0]))));
    " zarcsech" "z" 1 Z |v| Ok(complex::val(complex::arcsech(complex::of(&v[0]))));
    " zarccsch" "z" 1 Z |v| Ok(complex::val(complex::arccsch(complex::of(&v[0]))));
    " zarccoth" "z" 1 Z |v| Ok(complex::val(complex::arccoth(complex::of(&v[0]))));
    " zsqrt" "z" 1 Z |v| Ok(complex::val(complex::sqrt(complex::of(&v[0]))));
    " zln" "z" 1 Z |v| Ok(complex::val(complex::ln(complex::of(&v[0]))));
    " zlog" "z" 1 Z |v| Ok(complex::val(complex::log(complex::of(&v[0]))));
    " zexp" "z" 1 Z |v| Ok(complex::val(complex::exp(complex::of(&v[0]))));
    " zsign" "z" 1 Z |v| Ok(complex::val(complex::sign(complex::of(&v[0]))));
    " zfloor" "z" 1 Z |v| Ok(complex::val(complex::floor(complex::of(&v[0]))));
    " zceil" "z" 1 Z |v| Ok(complex::val(complex::ceil(complex::of(&v[0]))));
    " zround" "z" 1 Z |v| Ok(complex::val(complex::round(complex::of(&v[0]))));
    " zneg" "z" 1 Z |v| Ok(complex::val(complex::neg(complex::of(&v[0]))));
    " z+" "zz" 2 Z |v| Ok(complex::val(complex::add(complex::of(&v[0]), complex::of(&v[1]))));
    " z-" "zz" 2 Z |v| Ok(complex::val(complex::sub(complex::of(&v[0]), complex::of(&v[1]))));
    " z*" "zz" 2 Z |v| Ok(complex::val(complex::mul(complex::of(&v[0]), complex::of(&v[1]))));
    " z/" "zz" 2 Z |v| Ok(complex::val(complex::div(complex::of(&v[0]), complex::of(&v[1]))));
    " z^" "zz" 2 Z |v| Ok(complex::val(complex::pow(complex::of(&v[0]), complex::of(&v[1]))));
    " zlog2" "zz" 2 Z |v| Ok(complex::val(complex::log_base(complex::of(&v[0]), complex::of(&v[1]))));
    " zround2" "zz" 2 Z |v| Ok(complex::val(complex::round_to(complex::of(&v[0]), complex::of(&v[1]))));
    " zmod" "zz" 2 Z |v| Ok(complex::val(complex::rest(complex::of(&v[0]), complex::of(&v[1]))));
    " zgcd" "zz" 2 Z |v| Ok(complex::val(complex::gcd(complex::of(&v[0]), complex::of(&v[1]))));
    " zlcm" "zz" 2 Z |v| Ok(complex::val(complex::lcm(complex::of(&v[0]), complex::of(&v[1]))));

    // the 3D calculator (space.rs): code.rs finds them by their name with " solid " before it
    " solid segment" "pp" 2 S |v| Ok(shapes::segment(v[0].point(), v[1].point()));
    " solid vector" "pp" 2 VECTOR |v| Ok(shapes::through(Thing::Vector, &[v[0].point(), v[1].point()]));
    " solid vector" "nn" 2 VECTOR |v| Ok(shapes::through(Thing::Vector, &[[ZERO; 2], [v[0].num(), v[1].num()]]));
    " solid vector" "p" 1 VECTOR |v| Ok(shapes::through(Thing::Vector, &[[ZERO; 2], v[0].point()]));
    " solid vector" "nnn" 3 ARROW |v| Ok(solid(Thing::Arrow, &[Val::of_space([ZERO; 3]), Val::of_space([0, 1, 2].map(|k| v[k].num()))]));
    " solid vector" "s" 1 ARROW |v| Ok(solid(Thing::Arrow, &[Val::of_space([ZERO; 3]), v[0].clone()]));
    " solid times" "#n" 2 SAME |v| Ok(solid_moved(&v[0], v[1].num(), [ZERO; 3]));
    " solid plus" "#s" 2 SAME |v| Ok(solid_moved(&v[0], crate::num::ONE, v[1].space()));
    " solid length" "|" 1 N |v| { let w = way(&v[0]).map(|a| a.v()); y(long_in_space(w)) };
    " solid length" "^" 1 N |v| { let w = way(&v[0]).map(|a| a.v()); y(long_in_space(w)) };
    " solid length" "h" 1 N |v| y(shapes::length(&v[0]));
    " solid midpoint" "|" 1 SP |v| { let (a, b) = (solid_end(&v[0], false), solid_end(&v[0], true)); Ok(Val::of_space([0, 1, 2].map(|k| a[k].add(b[k]).mul(float(0.5))))) };
    " solid midpoint" "q" 1 P |v| Ok(Val::Point(shapes::glider(&v[0], float(0.5))));
    " solid start" "^" 1 SP |v| Ok(Val::of_space(solid_end(&v[0], false)));
    " solid start" "v" 1 P |v| Ok(Val::Point(shapes::points(&v[0])[0]));
    " solid end" "^" 1 SP |v| Ok(Val::of_space(solid_end(&v[0], true)));
    " solid end" "v" 1 P |v| Ok(Val::Point(shapes::points(&v[0])[1]));
    " solid v+v" "^^" 2 ARROW |v| Ok(arrows(v, |a, b| [0, 1, 2].map(|k| a[k].add(b[k]))));
    " solid v-v" "^^" 2 ARROW |v| Ok(arrows(v, |a, b| [0, 1, 2].map(|k| a[k].sub(b[k]))));
    " solid vxv" "^^" 2 ARROW |v| Ok(arrows(v, |a, b| [0, 1, 2].map(|k| { let (i, j) = ((k + 1) % 3, (k + 2) % 3); a[i].mul(b[j]).sub(a[j].mul(b[i])) })));
    " solid flat+flat" "vv" 2 VECTOR |v| { let b = flat_way(&v[1]); Ok(flat_arrows(&v[0], |a| [a[0].add(b[0]), a[1].add(b[1])])) };
    " solid flat-flat" "vv" 2 VECTOR |v| { let b = flat_way(&v[1]); Ok(flat_arrows(&v[0], |a| [a[0].sub(b[0]), a[1].sub(b[1])])) };
    " solid flat times" "vn" 2 VECTOR |v| { let k = v[1].num(); Ok(flat_arrows(&v[0], |a| [a[0].mul(k), a[1].mul(k)])) };
    " solid dot" "^^" 2 N |v| Ok(Val::Num(inner(way(&v[0]), way(&v[1]))));
    " solid segment" "ww" 2 STICK |v| Ok(solid(Thing::Stick, v));
    " solid vector" "ww" 2 ARROW |v| Ok(solid(Thing::Arrow, v));
    " solid triangle" "www" 3 TRIANGLE |v| Ok(solid(Thing::Triangle, v));
    " solid sphere" "wn" 2 GLOBE |v| Ok(solid(Thing::Globe, v));
    // the geometry calculator (shapes.rs): code.rs finds them by their name with " geo " before it
    " geo segment" "pp" 2 S |v| Ok(shapes::segment(v[0].point(), v[1].point()));
    " geo line" "pp" 2 LINE |v| Ok(shapes::through(Thing::Line, &[v[0].point(), v[1].point()]));
    " geo ray" "pp" 2 RAY |v| Ok(shapes::through(Thing::Ray, &[v[0].point(), v[1].point()]));
    " geo vector" "pp" 2 VECTOR |v| Ok(shapes::through(Thing::Vector, &[v[0].point(), v[1].point()]));
    " geo vector" "nn" 2 VECTOR |v| Ok(shapes::through(Thing::Vector, &[[ZERO; 2], [v[0].num(), v[1].num()]]));
    " geo dot" "vv" 2 N |v| { let ([a, b], [c, d]) = ([0, 1].map(|i| shapes::points(&v[0])[i]), [0, 1].map(|i| shapes::points(&v[1])[i])); let side = |k: usize| b[k].sub(a[k]).mul(d[k].sub(c[k])); Ok(Val::Num(side(0).add(side(1)))) };
    " geo vector" "p" 1 VECTOR |v| Ok(shapes::through(Thing::Vector, &[[ZERO; 2], v[0].point()]));
    " geo vector" "pv" 2 VECTOR |v| { let (p, w) = (v[0].point(), shapes::points(&v[1])); Ok(shapes::through(Thing::Vector, &[p, plus(p, [w[1][0].sub(w[0][0]), w[1][1].sub(w[0][1])])])) };
    " geo circle" "pn" 2 CIRCLE |v| Ok(shapes::circle(v[0].point(), v[1].num()));
    " geo circle" "pp" 2 CIRCLE |v| Ok(shapes::circle(v[0].point(), float(shapes::length(&shapes::segment(v[0].point(), v[1].point())))));
    " geo circle" "pq" 2 CIRCLE |v| Ok(shapes::circle(v[0].point(), float(shapes::length(&v[1]))));
    " geo arc" "ppp" 3 ARC |v| Ok(shapes::through(Thing::Arc, &[v[0].point(), v[1].point(), v[2].point()]));
    " geo angle" "ppp" 3 CORNER |v| Ok(shapes::corner(Thing::Corner, v[0].point(), v[1].point(), v[2].point()));
    " geo directedangle" "ppp" 3 TURNING |v| Ok(shapes::corner(Thing::Turning, v[0].point(), v[1].point(), v[2].point()));
    " geo start" "v" 1 P |v| Ok(Val::Point(shapes::points(&v[0])[0]));
    " geo end" "v" 1 P |v| Ok(Val::Point(shapes::points(&v[0])[1]));
    " geo center" "e" 1 P |v| Ok(Val::Point(shapes::center(&v[0])));
    " geo radius" "e" 1 N |v| Ok(Val::Num(shapes::radius(&v[0])));
    " geo length" "h" 1 N |v| y(shapes::length(&v[0]));
    " geo midpoint" "q" 1 P |v| Ok(Val::Point(shapes::glider(&v[0], float(0.5))));
    " geo perimeter" "g" 1 N |v| y(shapes::perimeter(corners(&v[0])));
    " geo area" "g" 1 N |v| y(shapes::area(corners(&v[0])));
    " geo vertices" "g" 1 PS |v| Ok(Val::Points(Row::new(corners(&v[0]).to_vec())));
    " geo segments" "g" 1 SS |v| Ok(shapes::sides(corners(&v[0])));
    " geo angles" "g" 1 CORNERS |v| Ok(shapes::angles(corners(&v[0]), Thing::Corner));
    " geo directedangles" "g" 1 TURNINGS |v| Ok(shapes::angles(corners(&v[0]), Thing::Turning));
    " geo coterminal" "k" 1 SAME |v| Ok(shapes::coterminal(&v[0]));
    " geo supplement" "u" 1 SAME |v| Ok(shapes::supplement(&v[0]));
    " geo anglebisector" "k" 1 RAY |v| Ok(shapes::halved(&v[0]));
    " geo measure" "k" 1 A |v| Ok(things::angle(float(shapes::measure(&v[0]))));
    " geo glider" "xn" 2 P |v| Ok(Val::Point(shapes::glider(&v[0], v[1].num())));
    " geo glider" "gn" 2 P |v| { let p = corners(&v[0]); if p.is_empty() { return Ok(Val::Point(NO_POINT)); } let t = x(v, 1).clamp(0.0, p.len() as f64); let i = t.floor(); let (a, b, k) = (p[i as usize % p.len()], p[(i as usize + 1) % p.len()], float(t - i)); let one = |j: usize| a[j].add(b[j].sub(a[j]).mul(k)); Ok(Val::Point([one(0), one(1)])) };
    " geo intersection" "xx" 2 P |v| Ok(Val::Point(shapes::crossing(&v[0], &v[1], &[])));
    " geo intersection" "xxK" 3 P |v| Ok(Val::Point(shapes::crossing(&v[0], &v[1], if let Val::Points(l) = &v[2] { l } else { &[] })));
    " geo strictintersection" "xx" 2 P |v| Ok(Val::Point(shapes::strict_crossing(&v[0], &v[1], &[])));
    " geo strictintersection" "xxK" 3 P |v| Ok(Val::Point(shapes::strict_crossing(&v[0], &v[1], if let Val::Points(l) = &v[2] { l } else { &[] })));
    " geo parallel" "lp" 2 LINE |v| Ok(shapes::beside(&v[0], v[1].point(), false));
    " geo perpendicular" "lp" 2 LINE |v| Ok(shapes::beside(&v[0], v[1].point(), true));
    " geo translate" "opp" 3 SAME |v| Ok(shapes::moved(&v[0], &shapes::shifted(v[1].point(), v[2].point())));
    " geo translate" "ov" 2 SAME |v| { let w = shapes::points(&v[1]); Ok(shapes::moved(&v[0], &shapes::shifted(w[0], w[1]))) };
    " geo rotate" "opa" 3 SAME |v| Ok(shapes::moved(&v[0], &shapes::rotated(v[1].point(), things::degrees(&v[2]).v())));
    " geo dilate" "opn" 3 SAME |v| Ok(shapes::moved(&v[0], &shapes::stretched(v[1].point(), v[2].num())));
    " geo reflect" "ol" 2 SAME |v| Ok(shapes::moved(&v[0], &shapes::mirrored(&v[1])));
    " geo times" "on" 2 SAME |v| Ok(shapes::moved(&v[0], &shapes::stretched([ZERO; 2], v[1].num())));
    " geo plus" "op" 2 SAME |v| Ok(shapes::moved(&v[0], &shapes::shifted([ZERO; 2], v[1].point())));

    // colours
    "okhsv" "nnn" 3 C |v| Ok(color(crate::colour::okhsv(x(v, 0), x(v, 1), x(v, 2))));
    "oklab" "nnn" 3 C |v| Ok(color(crate::colour::oklab(x(v, 0), x(v, 1), x(v, 2))));
    "okhsv" "s" 1 C |v| { let p = v[0].space().map(|a| a.v()); Ok(color(crate::colour::okhsv(p[0], p[1], p[2]))) };
    "oklab" "s" 1 C |v| { let p = v[0].space().map(|a| a.v()); Ok(color(crate::colour::oklab(p[0], p[1], p[2]))) };
    "oklch" "s" 1 C |v| { let p = v[0].space().map(|a| a.v()); let (c, h) = (p[1].max(0.0), p[2].to_radians()); Ok(color(crate::colour::oklab(p[0], c * h.cos(), c * h.sin()))) };
    "oklch" "nnn" 3 C |v| { let (c, h) = (x(v, 1).max(0.0), x(v, 2).to_radians()); Ok(color(crate::colour::oklab(x(v, 0), c * h.cos(), c * h.sin()))) };
}

/// sine and cosine of an angle in degrees
pub fn exactly_turned(x: f64) -> (f64, f64) {
    let (s, c, _) = turned(x);
    (s, c)
}
/// sine, cosine and tangent of an angle in degrees
fn turned(x: f64) -> (f64, f64, f64) {
    let r = x * (PI / 180.0);
    let sin = if x % 180.0 == 0.0 { 0.0 } else { r.sin() };
    let cos = if (x % 180.0).abs() == 90.0 { 0.0 } else { r.cos() };
    (sin, cos, if sin == 0.0 { 0.0 } else if cos == 0.0 { f64::INFINITY } else { r.tan() })
}

/// the shared spread of list 0 and list `other` of complex numbers
fn shared(v: &[Val], other: usize, less: f64) -> complex::Z {
    complex::spread(&complex::all(&v[0]), &complex::all(&v[other]), less)
}

fn dist(kind: Chance, p: [f64; 3]) -> Y {
    Ok(things::spread(kind, p))
}
fn of(v: &[Val], f: impl Fn(&Spread) -> f64) -> Y {
    y(things::spread_in(&v[0]).map_or(f64::NAN, f))
}
fn discrete(values: &[f64], weights: Option<Vec<f64>>) -> Y {
    if let Some(w) = &weights {
        if w.len() != values.len() {
            return Err("Arguments of 'discretedist' must be lists with the same length.".into());
        }
        if w.iter().any(|w| *w < 0.0) {
            return Err("Weights in 'discretedist' cannot be negative.".into());
        }
        if w.iter().sum::<f64>() == 0.0 {
            return Err("Total of weights in 'discretedist' must be positive.".into());
        }
    }
    Ok(Val::Thing(Rc::new(crate::value::Data::Spread(Spread::of_table(values, weights.as_deref())))))
}

fn fold_all(v: &Val, op: crate::code::Bin) -> Val {
    let l = v.nums();
    let Some(&first) = l.first() else { return Val::Num(crate::num::NAN) };
    Val::Num(l.iter().fold(first, |a, &b| crate::run::bin(op, a, b)))
}
fn root(a: f64, n: f64) -> f64 {
    crate::run::bin(crate::code::Bin::Pow, float(a), int(1).div(float(n))).v()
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
pub(crate) fn quartile_at(n: usize, k: f64) -> f64 {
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
/// first quartile, median, third quartile
pub fn quartiles(l: &[f64]) -> [f64; 3] {
    [1.0, 2.0, 3.0].map(|k| between(l, quartile_at(l.len(), k)))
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

pub(crate) fn order(a: f64, b: f64) -> (f64, f64) {
    if a > b { (b, a) } else { (a, b) }
}
/// what lies between two places; both on the right side: from the other side, which keeps small values exact
pub(crate) fn slice(a: f64, b: f64, below: impl Fn(f64) -> f64) -> f64 {
    if a > 0.0 { below(-a) - below(-b) } else { below(b) - below(a) }
}
pub(crate) fn normal(z: f64) -> f64 {
    libm::erfc(-z / std::f64::consts::SQRT_2) / 2.0
}
pub(crate) fn student(z: f64, n: f64) -> f64 {
    if z.is_infinite() {
        return (z > 0.0) as u8 as f64;
    }
    let part = z * z / (n + z * z);
    let tail = if part < 0.5 { 0.5 - beta_part(part, 0.5, n / 2.0) / 2.0 } else { beta_part(n / (n + z * z), n / 2.0, 0.5) / 2.0 };
    if z > 0.0 { 1.0 - tail } else { tail }
}
pub(crate) fn student_density(z: f64, n: f64) -> f64 {
    (libm::lgamma((n + 1.0) / 2.0) - libm::lgamma(n / 2.0)).exp() / (n * std::f64::consts::PI).sqrt() * (1.0 + z * z / n).powf(-(n + 1.0) / 2.0)
}
pub(crate) fn squares_density(a: f64, k: f64) -> f64 {
    if a < 0.0 || a == 0.0 && k > 2.0 { 0.0 } else if a == 0.0 && k == 2.0 { 0.5 } else { ((k / 2.0 - 1.0) * a.ln() - a / 2.0 - k / 2.0 * std::f64::consts::LN_2 - libm::lgamma(k / 2.0)).exp() }
}
pub(crate) fn squares(z: f64, k: f64) -> f64 {
    if z <= 0.0 { 0.0 } else if z.is_infinite() { 1.0 } else { gamma_part(k / 2.0, z / 2.0) }
}
/// n (n - 1) (n - 2) ..., k factors; k may be broken
/// the nearest whole number; -0.5 is 0
pub(crate) fn nearest(x: f64) -> f64 {
    (x + 0.5).floor()
}
/// C.r, C.g, C.b
fn part_of_colour(c: &Val, k: usize) -> Num {
    if let Val::Color(c) = c { c[k] } else { crate::num::NAN }
}
fn choose(n: f64, k: f64) -> f64 {
    if n.is_infinite() {
        return f64::NAN;
    }
    let whole = k.fract() == 0.0;
    if whole && k < 0.0 {
        // as in Pascal's triangle, continued upwards
        return if n.fract() == 0.0 && n < 0.0 && k <= n { (if (n - k) % 2.0 == 0.0 { 1.0 } else { -1.0 }) * choose(-k - 1.0, n - k) } else { 0.0 };
    }
    if whole && n.fract() == 0.0 && n >= k && k.min(n - k) < 1e6 {
        // every step is a whole number, and exact up to 2^53
        let k = k.min(n - k);
        return (1..=k as u64).fold(1.0, |s, i| s * (n - k + i as f64) / i as f64);
    }
    let y = fall(n, k) / libm::tgamma(k + 1.0);
    if whole && k < 1e6 && !y.is_finite() { (0..k as u64).fold(1.0, |s, i| s * (n - i as f64) / (i as f64 + 1.0)) } else { y }
}
fn fall(n: f64, k: f64) -> f64 {
    if n.is_infinite() {
        return f64::NAN;
    }
    if n < 0.0 && n.fract() == 0.0 && k <= n {
        return f64::INFINITY;
    }
    if k >= 0.0 && k.fract() == 0.0 && k < 1e6 { (0..k as u64).fold(1.0, |s, i| s * (n - i as f64)) } else { libm::tgamma(n + 1.0) / libm::tgamma(n - k + 1.0) }
}
pub(crate) fn binomial(k: f64, n: f64, p: f64) -> f64 {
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
pub(crate) fn poisson(k: f64, m: f64) -> f64 {
    if k < 0.0 { 0.0 } else if m == 0.0 { (k == 0.0) as u8 as f64 } else { (k * m.ln() - m - libm::lgamma(k + 1.0)).exp() }
}
pub(crate) fn add_up(from: f64, to: f64, chance: impl Fn(f64) -> f64) -> f64 {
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
pub(crate) fn first(c: f64, from: f64, to: f64, chance: impl Fn(f64) -> f64) -> f64 {
    if !(0.0..=1.0).contains(&c) {
        return f64::NAN;
    }
    if c == 1.0 {
        return to;
    }
    let (mut k, mut s) = (from, chance(from));
    while s < c - 1e-15 && k < to && k < 1e7 {
        k += 1.0;
        s += chance(k);
    }
    k
}
/// where `below` reaches c
pub(crate) fn solve(c: f64, least: f64, below: impl Fn(f64) -> f64) -> f64 {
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

/// from one place to the next, in the t of x = tanh(pi / 2 sinh(t))
const STEP: f64 = 0.09856311095410077;
/// how far a place is from the end of [-1, 1], and its weight
fn places() -> &'static [(f64, f64); 33] {
    static ALL: std::sync::OnceLock<[(f64, f64); 33]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| std::array::from_fn(|k| {
        let t = k as f64 * STEP;
        let u = PI / 2.0 * t.sinh();
        (2.0 / (1.0 + (2.0 * u).exp()), STEP * PI / 2.0 * t.cosh() / u.cosh().powi(2))
    }))
}
/// a part of the way
struct Part {
    a: f64,
    b: f64,
    area: f64,
    /// how far off the area may be, and whether that is near enough
    off: f64,
    good: bool,
    /// the length on which f has no value
    lost: f64,
    /// f grows at an end as fast as 1/x or faster: no area
    endless: bool,
}
/// by how far off they are; of two that are as far the left one is the larger, so that there is one order
impl Ord for Part {
    fn cmp(&self, o: &Part) -> std::cmp::Ordering {
        self.off.total_cmp(&o.off).then(o.a.total_cmp(&self.a))
    }
}
impl PartialOrd for Part {
    fn partial_cmp(&self, o: &Part) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl PartialEq for Part {
    fn eq(&self, o: &Part) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for Part {}

/// The area under f with 65 places that crowd at both ends ("tanh-sinh"), so that an end where f has no value or grows without end does no harm.
/// Sums over each second and each fourth place tell how fast it comes near, and so how far off it still is. Where that is too much the worst
/// part is halved. Found out by asking Desmos for the integrals of small steps: places, weights and limits are the same, also when the answer is
/// "undefined": f without a value on more than 2^-26 of the way, or growing faster than about x^-0.963 at an end. Desmos gives up after 30
/// halvings (the sine from 0 to 1000 is -26.99 there); here it goes on.
pub fn integral(a: f64, b: f64, f: &mut dyn FnMut(f64) -> f64) -> f64 {
    integral_in_rows(a, b, &mut |xs, out| out.extend(xs.iter().map(|&x| f(x))))
}
/// ... where f takes many places in one go
pub fn integral_in_rows(a: f64, b: f64, f: &mut dyn FnMut(&[f64], &mut Vec<f64>)) -> f64 {
    integral_beside(a, b, f, &mut None)
}
/// ... and that is asked for between other ends too: `pole` is a place where f was found to grow as fast as 1/x. Finding it takes a hundred times as long
/// as an integral without one, and a curve asks for hundreds that go across the same.
pub fn integral_beside(a: f64, b: f64, f: &mut dyn FnMut(&[f64], &mut Vec<f64>), pole: &mut Option<f64>) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        return 0.0;
    }
    if a > b {
        return -integral_beside(b, a, f, pole);
    }
    if a.is_infinite() && b.is_infinite() {
        return integral_in_rows(a, 0.0, f) + integral_in_rows(0.0, b, f);
    }
    if a.is_infinite() {
        return integral_in_rows(-b, f64::INFINITY, &mut |xs, out| f(&xs.iter().map(|x| -x).collect::<Vec<_>>(), out));
    }
    if b.is_infinite() {
        // the same height for ever
        let mut far = vec![];
        f(&[1e3, 1e10, 1e100, 1e200], &mut far);
        if far[0].is_finite() && far[0] != 0.0 && far.iter().all(|y| *y == far[0]) {
            return far[0] * f64::INFINITY;
        }
        // x = a + (1 - s) / s: the far end comes to 0, where numbers are finest
        return integral_in_rows(0.0, 1.0, &mut |ss, out| {
            let from = out.len();
            f(&ss.iter().map(|s| a + (1.0 - s) / s).collect::<Vec<_>>(), out);
            out[from..].iter_mut().zip(ss).for_each(|(y, s)| *y = *y / s / s);
        });
    }
    let whole = b - a;
    let (mut xs, mut ys): (Vec<f64>, Vec<f64>) = Default::default();
    // as fast as 1/x beside it?
    let endless_at = |f: &mut dyn FnMut(&[f64], &mut Vec<f64>), m: f64| [-1.0, 1.0].iter().any(|side| {
        let mut y = vec![];
        f(&[20, 30].map(|k| m + side * whole * 2f64.powi(-k)), &mut y);
        let y = [y[0].abs(), y[1].abs()];
        y[0] > 0.0 && (y[1] / y[0]).log2() / 10.0 > 0.9635
    });
    let mut part = |f: &mut dyn FnMut(&[f64], &mut Vec<f64>), a: f64, b: f64| -> Part {
        let (h, m) = ((b - a) / 2.0, (a + b) / 2.0);
        // the middle and what lies around it in turn; the outermost only if anything is there
        let ends = |k: usize| { let away = h * places()[k].0; [a + away, b - away] };
        xs.clear();
        ys.clear();
        xs.push(m);
        xs.extend((1..32).flat_map(ends));
        f(&xs, &mut ys);
        let middle = ys[0];
        let hole = !middle.is_finite();
        let middle = if hole { 0.0 } else { middle };
        let mut lost = 0.0;
        let mut at = |y: f64, weight: f64| {
            if y.is_finite() { y } else { lost += weight * h; 0.0 }
        };
        let mut most = 0f64;
        let mut sums = [1.0, 2.0, 4.0].map(|s| s * places()[0].1 * middle);
        let mut rims = [[0f64; 2]; 2];
        for (k, (_, weight)) in places().iter().enumerate().skip(1) {
            if k == 32 {
                if most == 0.0 && middle == 0.0 {
                    break;
                }
                f(&ends(32), &mut ys);
            }
            let y = [at(ys[2 * k - 1], *weight), at(ys[2 * k], *weight)];
            most = most.max(y[0].abs()).max(y[1].abs());
            if k == 20 || k == 24 {
                rims[k / 4 - 5] = y.map(f64::abs);
            }
            for (i, s) in [1usize, 2, 4].into_iter().enumerate() {
                if k % s == 0 {
                    sums[i] += s as f64 * weight * (y[0] + y[1]);
                }
            }
        }
        let [area, half, quarter] = sums.map(|s| s * h);
        let (last, before) = ((area - half).abs(), (half - quarter).abs());
        let off = if before == 0.0 { last / 4.0 } else { last * (last / before).powi(2) };
        let nearer = (places()[20].0 / places()[24].0).ln();
        let endless = (0..2).any(|i| rims[0][i] > 0.0 && (rims[1][i] / rims[0][i]).ln() / nearer > 0.9635);
        // no value in the middle: only what cancels to nothing (1/x from -1 to 1) may stay whole
        if hole && (area != 0.0 || b - a < whole) {
            return Part { a, b, area, off: f64::INFINITY, good: false, lost: lost + places()[0].1 * h, endless };
        }
        Part { a, b, area, off, good: off <= 2f64.powi(-49) * (1.81708 * most * (b - a)).max(1.0), lost, endless }
    };
    let mut done: Vec<Part> = vec![];
    // the worst comes first
    let mut open = std::collections::BinaryHeap::new();
    let first = part(f, a, b);
    if !first.good && pole.is_some_and(|m| a < m && m < b && endless_at(f, m)) {
        return f64::NAN;
    }
    if first.good { done.push(first) } else { open.push(first) }
    let mut poles = vec![];
    for _ in 0..4000 {
        let Some(p) = open.pop() else { break };
        let m = (p.a + p.b) / 2.0;
        if m <= p.a || m >= p.b || p.b - p.a < whole * 2f64.powi(-60) {
            // a place inside where f grows without end
            poles.push(m);
            done.push(p);
            continue;
        }
        for p in [part(f, p.a, m), part(f, m, p.b)] {
            if p.good { done.push(p) } else { open.push(p) }
        }
    }
    done.extend(open);
    let found = poles.into_iter().find(|m| endless_at(f, *m));
    if found.is_some() {
        *pole = found;
    }
    if found.is_some() || done.iter().any(|p| p.endless) || done.iter().map(|p| p.lost).sum::<f64>() > whole * 2f64.powi(-26) {
        return f64::NAN;
    }
    done.sort_by(|a, b| a.a.total_cmp(&b.a));
    done.iter().map(|p| p.area).sum()
}

#[cfg(test)]
mod poles {
    use super::*;
    /// an integral that knows of a pole gives what it gives without: nothing if it goes across, and what it was if it doesn't or if both sides cancel
    #[test]
    fn a_known_pole_changes_nothing() {
        let all: [(&str, f64, fn(f64) -> f64); 9] = [("1/t", 1.0, |t| 1.0 / t), ("1/t^2", 1.0, |t| 1.0 / t / t), ("1/(t-0.3)", 1.0, |t| 1.0 / (t - 0.3)), ("tan", 0.0, f64::tan), ("1/sqrt|t|", 1.0, |t| t.abs().sqrt().recip()), ("ln|t|", 1.0, |t| t.abs().ln()),
            ("1/sin", 1.0, |t| 1.0 / t.sin()), ("t/(t^2-2)", 0.0, |t| t / (t * t - 2.0)), ("|t|^-0.97", 1.0, |t| t.abs().powf(-0.97))];
        let mut across = 0;
        for (name, from, f) in all {
            let mut rows = |xs: &[f64], out: &mut Vec<f64>| out.extend(xs.iter().map(|&x| f(x)));
            let mut pole = None;
            // (some of them cancel: from -1 to 1)
            for (k, by) in (-96..=96).flat_map(|k| [(k, 0.0137), (k, 0.0)]) {
                let to = k as f64 / 16.0 + by;
                let (a, b) = (integral(from, to, &mut |x| f(x)), integral_beside(from, to, &mut rows, &mut pole));
                assert!(a == b || a.is_nan() && b.is_nan(), "{name} from {from} to {to}: {a}, with {pole:?} {b}");
                across += a.is_nan() as u32;
            }
        }
        assert!(across > 600, "{across}");
        let mut pole = Some(0.0);
        assert_eq!(integral_beside(1.0, -1.0, &mut |xs, out| out.extend(xs.iter().map(|x| 1.0 / x)), &mut pole), 0.0);
    }
}
