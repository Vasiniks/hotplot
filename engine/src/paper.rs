//! The graph paper: grid, axes, their numbers and names. All of it as marks in pixels of the graph, before the screen's own scaling, so that
//! they can be held against what Desmos tells its canvas (tests/paper.json).
use serde_json::Value as Json;
use std::f64::consts::PI;

pub type P = [f64; 2];
pub type Ink = [f32; 4];

#[derive(Clone, Debug)]
pub enum Mark {
    Line { from: P, to: P, width: f64, ink: Ink },
    Ring { middle: P, radii: P, width: f64, ink: Ink },
    /// the end of an axis: filled, and outlined with round corners
    Head { corners: [P; 3], width: f64, ink: Ink },
    /// the foot of the first letter stands at `at`; `up`: written from below upwards
    /// `math`: in the slanted letters of formulas
    Text { text: String, at: P, size: f64, ink: Ink, up: bool, math: bool },
}

/// what the calculator's own settings (not the graph's) make of the colours and sizes
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub projector: bool,
    pub inverted: bool,
    pub dark: bool,
    pub paper: Ink,
    pub ink: Ink,
    /// labels of points are so many times larger
    pub letters: f64,
}

impl Look {
    pub fn of(options: &Json) -> Look {
        let on = |k: &str| options[k] == true;
        let color = |k: &str| options[k].as_str().and_then(crate::scene::color_of);
        let dark = on("darkMode");
        let (paper, ink) = if dark { ("#1b1b1b", "#e2e2e2") } else { ("#ffffff", "#000000") };
        let own = |c: Option<Ink>, or: &str| c.or_else(|| crate::scene::color_of(or)).unwrap();
        Look {
            projector: on("projectorMode"),
            inverted: on("invertedColors"),
            dark,
            paper: own(color("backgroundColor"), paper),
            ink: own(color("textColor"), ink),
            letters: options["fontSize"].as_f64().filter(|s| *s > 0.0).unwrap_or(16.0) / 16.0,
        }
    }
    /// of angles, and of numbers whose axis is out of sight
    fn grey(&self) -> Ink {
        let mix = |k: usize| self.paper[k] + (self.ink[k] - self.paper[k]) * 0.4;
        [mix(0), mix(1), mix(2), 1.0]
    }
    /// curves are twice as wide in projector mode, points a little larger
    pub fn wide(&self) -> f64 { if self.projector { 2.0 } else { 1.0 } }
    pub fn dots(&self) -> f64 { if self.projector { 1.3 } else { 1.0 } }
    /// a colour of the palette as it is drawn
    pub fn palette(&self, text: &str) -> Option<Ink> {
        let c = if self.dark {
            match text.to_ascii_lowercase().as_str() {
                "#c74440" => "#e25d56",
                "#2d70b3" => "#4e90d6",
                "#388c46" | "#348543" => "#449451",
                "#6042a6" => "#b39cfe",
                "#000000" => "#e2e2e2",
                _ => text,
            }
        } else if text.eq_ignore_ascii_case("#388c46") {
            "#348543"
        } else {
            text
        };
        crate::scene::color_of(c)
    }
}

/// sizes that depend on the projector mode
struct Sizes {
    number: f64,
    name: f64,
    /// the least distance between numbers
    apart: f64,
    axis: f64,
    /// from the axis' middle to its line, and to the ends of the small strokes when there is no grid
    off: f64,
    stroke: P,
    /// from an axis to the foot of its numbers: across, up; in polar mode across; powers of ten hang lower
    foot: P,
    polar_foot: f64,
    power_foot: f64,
    power_up: f64,
    /// feet of numbers stay this far from the edges
    edge: P,
    head: [f64; 3],
}
const PLAIN: Sizes = Sizes { number: 14.0, name: 17.0, apart: 80.0, axis: 1.5, off: -0.25, stroke: [3.0, 2.5], foot: [15.808, 3.808], polar_foot: 13.808, power_foot: 4.8, power_up: 6.3, edge: [13.808, 6.192], head: [1.5, 11.591, 3.106] };
const PROJECTOR: Sizes = Sizes { number: 19.0, name: 23.0, apart: 120.0, axis: 2.0, off: 0.0, stroke: [4.0, 4.0], foot: [19.668, 5.168], polar_foot: 17.668, power_foot: 6.55, power_up: 8.55, edge: [17.668, 7.332], head: [2.0, 15.455, 4.141] };

/// letters small and high behind a power of ten
const SMALL: f64 = 11.0 / 14.0;

struct Axis {
    from: f64,
    to: f64,
    /// how long it is on the screen
    long: f64,
    log: bool,
    shown: bool,
    numbers: bool,
    /// the graph's own distance between numbers, and into how many parts the lines cut it (0: as it comes)
    own: f64,
    parts: usize,
    /// the other axis lies on its zero, so that no line of the grid is needed there
    covered: bool,
    up: bool,
}
impl Axis {
    fn unit(&self) -> f64 {
        self.long / (self.to - self.from)
    }
    fn at(&self, v: f64) -> f64 {
        if self.log {
            let d = (v.log10() - self.from.log10()) / (self.to.log10() - self.from.log10()) * self.long;
            return if self.up { self.long - d } else { d };
        }
        // from the middle of the paper: of a line that falls between two pixels this order decides which one it takes (observed)
        let s = if self.up { -self.unit() } else { self.unit() };
        v * s + (self.long / 2.0 - (self.from + self.to) / 2.0 * s)
    }
    /// all of its numbers as powers of ten
    fn wide(&self) -> bool {
        !self.log && self.to - self.from >= 1e7
    }
    fn tiny(&self) -> bool {
        !self.log && self.to - self.from <= 1e-4
    }
}

/// 3/4 pi is (3, 4)
fn part_of_pi(v: f64) -> Option<(i64, i64)> {
    let r = v / PI;
    if v == 0.0 || !r.is_finite() || r.abs() > 1e6 {
        return None;
    }
    (1..=24).find_map(|q| {
        let p = r * q as f64;
        ((p - p.round()).abs() < 1e-7 * p.abs().max(1.0) && p.round() != 0.0).then_some((p.round() as i64, q))
    })
}
fn pi_text((p, q): (i64, i64)) -> String {
    let top = match p { 1 => "π".into(), -1 => "-π".into(), p => format!("{p}π") };
    if q == 1 { top } else { format!("{top}/{q}") }
}

/// a number as the paper writes it, and the power of ten behind it
fn written(v: f64, a: &Axis) -> (String, Option<String>) {
    let trimmed = |v: f64, places: usize| {
        let t = format!("{v:.places$}");
        let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t };
        if t == "-0" { "0".into() } else { t }
    };
    let size = v.abs();
    if a.log {
        let p = v.log10();
        if (p - p.round()).abs() < 1e-9 && !(-2.0..=3.0).contains(&p.round()) {
            return ("10".into(), Some(format!("{}", p.round())));
        }
    }
    let far = if a.log { size >= 1e4 || size < 1e-3 } else { size >= 1e7 || a.wide() || a.tiny() && size <= 1e-4 };
    if v != 0.0 && far {
        let mut p = size.log10().floor();
        let mut m = v / 10f64.powf(p);
        if m.abs() >= 9.999995 {
            (p, m) = (p + 1.0, m / 10.0);
        }
        return (format!("{}×10", trimmed(m, 5)), Some(format!("{p}")));
    }
    let places = if size > 0.0 { (6.0 - (size.log10() + 1e-6).floor()).clamp(5.0, 15.0) as usize } else { 0 };
    (trimmed(v, places), None)
}

/// distance of the strong lines, into how many parts the faint ones cut it, and whether that is counted in parts of pi
struct Step {
    major: f64,
    parts: usize,
    pi: bool,
}

/// The first of 1, 2, 5, 10 ... times `of` that is at least so many pixels wide.
fn ladder(of: f64, unit: f64, apart: f64) -> (f64, u32) {
    let least = apart / unit / of;
    let e = (least.log10() + 1e-9).floor() as i32;
    let ten = 10f64.powi(e);
    // just wide enough counts, but for some small powers of ten Desmos's rounding goes the other way
    let missed = |n: u32| match n { 1 => matches!(e, -4..=-1 | -9..=-6 | -13 | -12 | -15), 2 => e == -1, _ => false };
    let fits = |k: f64, n: u32| { let more = k * ten / least - 1.0; more >= if missed(n) { 1e-9 } else { -1e-11 } };
    [(1.0, 1), (2.0, 2), (5.0, 5)].into_iter().find(|k| fits(k.0, k.1)).map_or((10.0 * ten, 1), |k| (k.0 * ten, k.1))
}

fn step(a: &Axis, s: &Sizes, enough: impl Fn(f64) -> bool) -> Option<Step> {
    let unit = a.unit();
    if !(unit.is_finite() && unit > 0.0) {
        return None;
    }
    let own = |parts: usize| if (1..=5).contains(&a.parts) { a.parts } else if a.parts > 5 { 5 } else { parts };
    if !(a.own > 0.0) {
        let (major, n) = ladder(1.0, unit, s.apart);
        return Some(Step { major, parts: own(if n == 2 { 4 } else { 5 }), pi: false });
    }
    let pi = part_of_pi(a.own).is_some();
    let itself = (a.own / PI - 1.0).abs() < 1e-7;
    let range = a.to - a.from;
    if !itself && a.own <= range / 2.0 * (1.0 + 1e-9) && enough(a.own) {
        let parts = if a.own == 5.0 { 5 } else if a.own == 3.0 { 3 } else { 4 };
        return Some(Step { major: a.own, parts: own(parts), pi });
    }
    if pi {
        // up from pi as everywhere, below it by the parts one uses
        for (part, n, wide) in [(1.0 / 24.0, 3, s.apart), (1.0 / 12.0, 3, s.apart), (1.0 / 6.0, 3, s.apart), (1.0 / 3.0, 3, s.apart * PI / 3.0), (0.5, 5, s.apart)] {
            if PI * part * unit >= wide * (1.0 - 1e-12) {
                let mut part = part;
                while part <= 1.0 / 24.0 && PI * part / 2.0 * unit >= wide {
                    part /= 2.0;
                }
                return Some(Step { major: PI * part, parts: own(n), pi });
            }
        }
        let (k, n) = ladder(PI, unit, s.apart);
        return Some(Step { major: PI * k.max(1.0), parts: own(if n == 5 { 5 } else { 4 }), pi });
    }
    let (k, n) = ladder(a.own, unit, s.apart);
    Some(Step { major: a.own * k, parts: own(if n == 5 { 5 } else { 4 }), pi: false })
}

/// where lines and numbers of one axis are
#[derive(Default)]
struct Lines {
    /// place and opacity, the faint ones first
    minor: Vec<(f64, f32)>,
    major: Vec<(f64, f32)>,
    /// value and what is written
    numbers: Vec<(f64, String, Option<String>)>,
}

/// the multiples of a step from one end to the other, with (`ends`) or without those right at the ends
fn multiples(from: f64, to: f64, step: f64, ends: bool) -> std::ops::Range<i64> {
    let slack = if ends { 1e-9 } else { -1e-9 };
    let (from, to) = ((from / step - slack).ceil(), (to / step + slack).floor());
    if from.is_finite() && to.is_finite() && to - from < 10_000.0 { from as i64..to as i64 + 1 } else { 0..0 }
}

/// what stands there, read again
fn rounded(v: f64, t: &str, power: Option<&str>) -> f64 {
    match power {
        Some(p) => format!("{}e{p}", t.trim_end_matches("×10")).parse().unwrap_or(v),
        None => t.parse().unwrap_or(v),
    }
}

/// lines and numbers of an axis of the 3D calculator, which is so many pixels long when it is seen from the side
pub struct Mark3 {
    /// from one strong line to the next, from one line to the next (1 and 1: there are none)
    pub steps: [f64; 2],
    pub minor: Vec<f64>,
    pub major: Vec<f64>,
    pub numbers: Vec<(f64, String, Option<String>)>,
}
pub fn marks_of(from: f64, to: f64, long: f64) -> Mark3 {
    let a = Axis { from, to, long, log: false, shown: true, numbers: true, own: 0.0, parts: 0, covered: false, up: false };
    let Some(s) = step(&a, &PLAIN, |_| true) else { return Mark3 { steps: [1.0; 2], minor: vec![], major: vec![], numbers: vec![] } };
    let small = s.major / s.parts as f64;
    let all = |step: f64| multiples(from, to, step, false).map(|k| k as f64 * step).collect();
    Mark3 { steps: [s.major, small], minor: multiples(from, to, small, false).filter(|k| k % s.parts as i64 != 0).map(|k| k as f64 * small).collect(), major: all(s.major), numbers: even(&a, &s).numbers }
}

const FAINT: f32 = 0.12;
const STRONG: f32 = 0.318;

/// zero of a log axis isn't there; otherwise its line is the other axis itself
fn even(a: &Axis, s: &Step) -> Lines {
    let mut out = Lines::default();
    let small = s.major / s.parts as f64;
    let kept = |k: &i64| *k != 0 || !a.covered;
    out.minor = multiples(a.from, a.to, small, false).filter(kept).map(|k| (a.at(k as f64 * small), FAINT)).collect();
    out.major = multiples(a.from, a.to, s.major, false).filter(kept).map(|k| (a.at(k as f64 * s.major), STRONG)).collect();
    out.numbers = multiples(a.from, a.to, s.major, true).map(|k| {
        let v = k as f64 * s.major;
        let (t, p) = if k == 0 { ("0".into(), None) } else if let Some(p) = part_of_pi(v).filter(|_| s.pi) { (pi_text(p), None) } else { written(v, a) };
        // it stands where the rounded number belongs
        (rounded(v, &t, p.as_deref()), t, p)
    }).collect();
    out
}

/// how far the lines between the powers of ten have faded in, by the pixels between two powers
fn faded_in(wide: f64) -> f64 {
    const SEEN: [P; 29] = [[15.0, 0.0], [15.2, 0.033], [15.5, 0.067], [16.0, 0.1], [16.5, 0.133], [17.0, 0.167], [18.0, 0.196], [19.0, 0.225], [20.0, 0.229], [22.0, 0.29], [24.0, 0.33], [26.0, 0.36], [28.0, 0.39], [30.0, 0.425], [32.0, 0.4575],
        [35.0, 0.49], [38.0, 0.52], [45.0, 0.588], [50.0, 0.654], [54.0, 0.686], [60.0, 0.72], [62.0, 0.75], [70.0, 0.817], [75.0, 0.85], [80.0, 0.88], [85.0, 0.915], [90.0, 0.948], [95.0, 0.98], [100.0, 1.0]];
    let k = SEEN.partition_point(|p| p[0] <= wide);
    if k == 0 || k == SEEN.len() {
        return if k == 0 { 0.0 } else { 1.0 };
    }
    let (a, b) = (SEEN[k - 1], SEEN[k]);
    a[1] + (b[1] - a[1]) * (wide - a[0]) / (b[0] - a[0])
}

fn powers(a: &Axis) -> Lines {
    let mut out = Lines::default();
    let (from, to) = (a.from.log10(), a.to.log10());
    let ten = a.long / (to - from);
    if !(ten > 0.0 && ten.is_finite() && from.is_finite()) || to - from > 5000.0 {
        return out;
    }
    let mut each = 1i64;
    while each as f64 * ten <= 56.0 {
        each *= 2;
    }
    let inside = |v: f64| v > a.from * (1.0 + 1e-12) && v <= a.to * (1.0 + 1e-12);
    let seen = |l: &(f64, f32)| l.0 > 1e-6 && l.0 < a.long - 1e-6;
    let decades = from.floor() as i64..=to.ceil() as i64;
    let number = |v: f64, l: &mut Lines| {
        if inside(v) {
            let (t, p) = written(v, a);
            l.numbers.push((v, t, p));
        }
    };
    let t = faded_in(ten);
    for d in decades {
        let power = 10f64.powi(d as i32);
        let place = |v: f64| a.at(v * power);
        if d.rem_euclid(each) == 0 {
            number(power, &mut out);
        }
        if ten < 15.0 {
            if d.rem_euclid(each) == 0 {
                out.major.push((place(1.0), STRONG));
            }
            if d.rem_euclid((each / 4).max(1)) == 0 {
                out.minor.push((place(1.0), FAINT));
            }
            continue;
        }
        out.major.push((place(1.0), if ten < 100.0 { (0.4 - 0.082 * (ten / 15.0).ln() / (100.0f64 / 15.0).ln()) as f32 } else { STRONG }));
        if ten < 500.0 {
            out.minor.extend((2..10).map(|k| (place(k as f64), FAINT * t as f32)));
            continue;
        }
        // so wide that the numbers between have their own
        let gap = |k: i32| ten * ((k + 1) as f64 / k as f64).log10();
        for k in 1..10 {
            if k > 1 {
                out.major.push((place(k as f64), STRONG));
                if match k { 5 | 7 => gap(7) > 56.0, 9 => gap(8) > 56.0, _ => true } {
                    number(k as f64 * power, &mut out);
                }
            }
            // further numbers as far as they have room, then faint lines
            let (cut, n) = if gap(k) >= 160.0 { (1..12).flat_map(|e| [(0.5, 5), (0.2, 4), (0.1, 5)].map(|c| (c.0 * 10f64.powi(1 - e), c.1))).take_while(|c| c.0 * gap(k) >= 80.0 * (1.0 - 1e-9)).last().unwrap() } else { (1.0, 5) };
            let many = (1.0 / cut).round() as i64;
            let part = |j: f64| k as f64 + j * cut;
            let within = |parts: i64, cut: f64| (((a.from / power - k as f64) / cut).floor().max(0.0) as i64)..((((a.to / power - k as f64) / cut).ceil()).max(0.0) as i64).min(parts);
            for j in within(many, cut).filter(|j| *j > 0) {
                let at = place(part(j as f64));
                out.major.push((at, STRONG));
                if part(j as f64) * power < a.to * (1.0 - 1e-12) {
                    number(part(j as f64) * power, &mut out);
                }
            }
            let faint = if many > 1 { n } else if gap(k) >= 80.0 { 5 } else if gap(k) >= 40.0 { 2 } else { 1 };
            // from 5 on only when all of these have room together
            if k < 5 || ten * 2f64.log10() >= 200.0 {
                out.minor.extend(within(many * faint, cut / faint as f64).map(|j| (place(part(j as f64 / faint as f64)), FAINT)));
            }
        }
    }
    out.minor.retain(seen);
    out.major.retain(seen);
    if a.parts > 0 {
        out.minor.clear();
    }
    out
}

/// everything the paper is drawn from
pub struct Paper<'a> {
    pub graph: &'a Json,
    pub view: [f64; 4],
    pub size: (f64, f64),
    pub look: Look,
    /// how wide a text is in Arial
    pub width: &'a dyn Fn(&str, f64, bool) -> f64,
}

impl Paper<'_> {
    fn axes(&self) -> [Axis; 2] {
        let g = self.graph;
        let on = |k: &str| g[k] != false;
        let [left, right, bottom, top] = self.view;
        let shown = [on("showXAxis"), on("showYAxis")];
        let axis = |k: usize, from: f64, to: f64, long: f64| {
            let c = ["x", "y"][k];
            let log = g[format!("{c}AxisScale")] == "logarithmic";
            Axis {
                from, to, long, log, shown: shown[k], numbers: on(&format!("{c}AxisNumbers")),
                own: g[format!("{c}AxisStep")].as_f64().unwrap_or(0.0), parts: g[format!("{c}AxisMinorSubdivisions")].as_f64().unwrap_or(0.0) as usize,
                covered: shown[1 - k], up: k == 1,
            }
        };
        [axis(0, left, right, self.size.0), axis(1, bottom, top, self.size.1)]
    }

    pub fn marks(&self) -> Vec<Mark> {
        let mut out = vec![];
        let s = if self.look.projector { &PROJECTOR } else { &PLAIN };
        let [x, y] = self.axes();
        let (w, h) = self.size;
        // where the axes cross; on a log axis there is no zero
        let zero = [if x.log { f64::NEG_INFINITY } else { x.at(0.0) }, if y.log { f64::INFINITY } else { y.at(0.0) }];
        let polar = self.graph["polarMode"] == true && !x.log && !y.log && self.graph["showGrid"] != false;
        let grid = self.graph["showGrid"] != false;
        let mut lines = [Lines::default(), Lines::default()];
        if polar {
            self.rings(&x, &y, s, zero, &mut out);
        } else {
            let own = |a: &Axis, tall: bool| {
                // numbers of the graph's own steps have to fit between each other
                let enough = |v: f64| {
                    let widest = multiples(a.from, a.to, v, true).filter(|k| *k != 0).map(|k| { let v = k as f64 * v; let (t, _) = part_of_pi(v).map_or_else(|| written(v, a), |p| (pi_text(p), None)); (self.width)(&t, s.number, false) }).fold(0.0, f64::max);
                    let room = if !a.numbers || !a.shown { 0.0 } else if tall { s.number * 1.15 } else { widest * 1.1 };
                    v * a.unit() >= room + 9.2
                };
                step(a, s, enough)
            };
            let mut steps = [own(&x, false), own(&y, true)];
            if x.own > 0.0 && x.own == y.own && (x.unit() / y.unit() - 1.0).abs() < 1e-3 && steps[1].as_ref().is_some_and(|s| s.major == y.own) && x.own <= (x.to - x.from) / 2.0 && part_of_pi(x.own) != Some((1, 1)) {
                // the same on both axes: one that fits is enough
                steps[0] = steps[1].as_ref().map(|s| Step { ..*s });
            }
            for (k, a) in [&x, &y].into_iter().enumerate() {
                lines[k] = if a.log { powers(a) } else { steps[k].as_ref().map(|s| even(a, s)).unwrap_or_default() };
            }
            if grid {
                let line = |out: &mut Vec<Mark>, k: usize, (at, a): (f64, f32)| {
                    let at = at.floor() + 0.5;
                    let (from, to) = if k == 0 { ([at, 0.0], [at, h]) } else { ([0.0, at], [w, at]) };
                    if a > 0.0 {
                        out.push(Mark::Line { from, to, width: 1.0, ink: self.shade(if !self.look.projector { a } else if a == STRONG { 1.0 } else { a * 0.25 / FAINT }) });
                    }
                };
                for part in [|l: &Lines| l.minor.clone(), |l: &Lines| l.major.clone()] {
                    for k in 0..2 {
                        part(&lines[k]).into_iter().for_each(|l| line(&mut out, k, l));
                    }
                }
            }
        }
        self.cross(&x, &y, s, zero, &mut out);
        let mut widest = 0.0f64;
        if polar {
            self.polar_numbers(&x, &y, s, zero, &mut out, &mut widest);
        } else {
            self.numbers(&x, &y, s, zero, &lines, grid, &mut out, &mut widest);
        }
        self.names(&x, &y, s, zero, polar, widest, &mut out);
        out
    }

    fn shade(&self, a: f32) -> Ink {
        let [r, g, b, _] = self.look.ink;
        [r, g, b, a]
    }

    /// the two axes with their arrows
    fn cross(&self, x: &Axis, y: &Axis, s: &Sizes, zero: P, out: &mut Vec<Mark>) {
        let ink = self.shade(0.9);
        for (k, a) in [(1, y), (0, x)] {
            // the y axis stands at the zero of x
            // on a whole pixel
            let at = zero[1 - k].round() + s.off;
            if !a.shown || !at.is_finite() || (if k == 1 { x.log } else { y.log }) {
                continue;
            }
            let mode = self.graph[format!("{}AxisArrowMode", ["x", "y"][k])].as_str().unwrap_or("NONE");
            let (first, last) = (mode == "BOTH", mode == "BOTH" || mode == "POSITIVE");
            // along the axis, from its small end; y grows upwards
            let place = |along: f64, beside: f64| if k == 0 { [along, at + beside] } else { [at + beside, a.long - along] };
            let short = 2.0 * s.head[0];
            let (from, to) = (if first { short } else { 0.0 }, a.long - if last { short } else { 0.0 });
            let (p, q) = (place(from, 0.0), place(to, 0.0));
            out.push(if k == 0 { Mark::Line { from: p, to: q, width: s.axis, ink } } else { Mark::Line { from: q, to: p, width: s.axis, ink } });
            for (on, tip, way) in [(first, s.head[0], 1.0), (last, a.long - s.head[0], -1.0)] {
                if on {
                    let back = tip + way * s.head[1];
                    out.push(Mark::Head { corners: [place(tip, 0.0), place(back, -way * s.head[2]), place(back, way * s.head[2])], width: s.axis, ink });
                }
            }
        }
    }

    /// a number with its power of ten, its middle at `x`; kept away from the sides
    fn number(&self, s: &Sizes, text: &str, power: Option<&str>, middle: f64, foot: f64, ink: Ink, out: &mut Vec<Mark>) {
        let wide = (self.width)(text, s.number, false);
        out.push(Mark::Text { text: text.into(), at: [middle - wide / 2.0, foot], size: s.number, ink, up: false, math: false });
        if let Some(p) = power {
            let small = (self.width)(p, s.number, false);
            out.push(Mark::Text { text: p.into(), at: [middle + wide / 2.0 + SMALL * small / 2.0 - small / 2.0, foot - s.power_up], size: s.number, ink, up: false, math: false });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn numbers(&self, x: &Axis, y: &Axis, s: &Sizes, zero: P, lines: &[Lines; 2], grid: bool, out: &mut Vec<Mark>, widest: &mut f64) {
        let (w, h) = self.size;
        let (black, grey) = (self.look.ink, self.look.grey());
        let wide = |t: &str| (self.width)(t, s.number, false);
        let on = [x.shown && x.numbers, y.shown && y.numbers];
        // zero is written once, in the corner of both axes
        if (x.numbers || y.numbers) && x.shown && y.shown && !x.log && !y.log {
            self.number(s, "0", None, zero[0] - 5.0 - wide("0") / 2.0, zero[1] + s.foot[0], black, out);
        }
        // one that would leave the paper with its axis stays at the edge, in grey
        let ink = |wanted: f64, at: f64, log: bool| if (wanted - at).abs() > 1e-6 && !log { grey } else { black };
        if !grid {
            for (k, a) in [x, y].into_iter().enumerate() {
                let across = [zero[1], zero[0]][k];
                if !on[k] || !across.is_finite() {
                    continue;
                }
                for (v, ..) in lines[k].numbers.iter().filter(|n| n.0 != 0.0) {
                    let at = a.at(*v).round() + s.off;
                    let (p, q) = (across.round() - s.stroke[0], across.round() + s.stroke[1]);
                    out.push(if k == 0 { Mark::Line { from: [at, p], to: [at, q], width: s.axis, ink: self.shade(0.9) } } else { Mark::Line { from: [p, at], to: [q, at], width: s.axis, ink: self.shade(0.9) } });
                }
            }
        }
        for (k, a) in [x, y].into_iter().enumerate() {
            if !on[k] {
                continue;
            }
            for (v, t, power) in &lines[k].numbers {
                if *v == 0.0 && !a.log && if k == 0 { y.shown } else { x.shown } {
                    continue;
                }
                let (at, wide, small) = (a.at(*v), wide(t), power.as_ref().map_or(0.0, |p| SMALL * wide(p)));
                let hang = if t.starts_with('-') { (self.width)("-", s.number, false) / 2.0 } else { 0.0 };
                let low = if power.is_some() { s.power_foot } else { 0.0 };
                if k == 0 {
                    let wanted = zero[1] + s.foot[0] + low;
                    let foot = wanted.clamp(s.edge[0] + low, h - s.edge[1]);
                    let middle = (at - hang).clamp(wide / 2.0 + 3.0, (w - wide / 2.0 - small - 3.0).max(wide / 2.0 + 3.0));
                    self.number(s, t, power.as_deref(), middle, foot, ink(wanted, foot, y.log), out);
                } else {
                    let low = if power.is_some() { 2.8 * s.number / 14.0 } else { 0.0 };
                    let foot = (at + s.foot[1] + low).clamp(s.edge[0] + if power.is_some() { s.power_foot } else { 0.0 }, h - s.edge[1]);
                    let all = wide + small;
                    let wanted = zero[0] - 5.0 - all;
                    let from = wanted.clamp(3.0, (w - 3.0 - all).max(3.0));
                    self.number(s, t, power.as_deref(), from + wide / 2.0, foot, ink(wanted, from, x.log), out);
                    *widest = widest.max(all);
                }
            }
        }
    }

    /// what the user has written beside the axes
    #[allow(clippy::too_many_arguments)]
    fn names(&self, x: &Axis, y: &Axis, s: &Sizes, zero: P, polar: bool, widest: f64, out: &mut Vec<Mark>) {
        let (w, h) = self.size;
        let big = self.look.projector;
                // one or two letters are a variable's name, brackets or not: f(x)
        let math = |t: &str| { let t = t.replace(['(', ')'], ""); let t = t.trim(); (1..=2).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphabetic()) };
        let size = |math: bool| if math { if big { 27.0 } else { 20.0 } } else { s.name };
        let mut name = |k: usize, a: &Axis, at: &dyn Fn(f64, bool) -> P| {
            let t = self.graph[format!("{}AxisLabel", ["x", "y"][k])].as_str().unwrap_or("");
            if a.shown && !t.trim().is_empty() {
                let m = math(t);
                out.push(Mark::Text { text: t.into(), at: at((self.width)(t, size(m), m), m), size: size(m), ink: self.look.ink, up: k == 1 && !m, math: m });
            }
        };
        name(0, x, &|wide, _| {
            let below = if !x.numbers && !polar { if big { 20.0 } else { 15.0 } } else { let d = if big { 43.0 } else { 33.0 }; if polar { d - 2.0 } else { d } };
            let foot = zero[1] + below;
            let (over, cap) = if big { (10.5, 31.5) } else { (8.0, 24.0) };
            let foot = if polar { foot } else if foot <= h - 0.5 { foot.max(if big { 41.0 } else { 31.0 }) } else { (zero[1] - over).min(h - cap) };
            [w - 15.0 - wide, foot]
        });
        name(1, y, &|wide, math| {
            let (gap, beside) = if math { (5.0, 1.0) } else if big { (9.5, 20.0) } else { (7.0, 15.0) };
            let side = if widest == 0.0 { zero[0] - gap - 1.0 } else { (zero[0] - 5.0).min(w - 3.0) - widest - gap };
            // the numbers' left side has to have room for it
            let right = if side >= if math { 3.5 } else { gap } { side } else if polar && !math { zero[0] + beside } else {
                (zero[0] + beside).max(widest + if math { 3.0 } else if big { 22.0 } else { 17.0 }) + if math { 2.0 * wide } else { 0.0 }
            };
            if math { [right - wide, if big { 34.0 } else { 29.0 }] } else { [right, 15.0 + wide] }
        });
    }

    // ---------------------------------------------------------------- polar

    fn ring_step(&self, x: &Axis, y: &Axis, s: &Sizes) -> f64 {
        ladder(1.0, x.unit().min(y.unit()), s.apart).0
    }
    fn rings(&self, x: &Axis, y: &Axis, s: &Sizes, zero: P, out: &mut Vec<Mark>) {
        let (major, n) = ladder(1.0, x.unit().min(y.unit()), s.apart);
        let [near, far] = reach(x, y);
        let middle = zero.map(|z| (z + 1e-9).floor() + 0.5);
        let ring = |r: f64| [zero[0] + r * x.unit() - middle[0], (zero[0] + r * x.unit() - middle[0]) * y.unit() / x.unit()];
        let (faint, strong) = if self.look.projector { (0.25, 1.0) } else { (FAINT, STRONG) };
        let rings = |step: f64, a: f32, out: &mut Vec<Mark>| {
            for k in ((near / step - 1e-9).ceil().max(1.0)) as i64..=(far / step + 1e-9).floor() as i64 {
                out.push(Mark::Ring { middle, radii: ring(k as f64 * step), width: 1.0, ink: self.shade(a) });
            }
        };
        rings(major / if n == 2 { 4.0 } else { 5.0 }, faint, out);
        let seen = near == 0.0;
        let each = if seen { 15 } else { 5 };
        for turn in (0..360).step_by(each) {
            if turn % 180 == 0 && x.shown || turn % 180 == 90 && y.shown {
                continue;
            }
            let (sin, cos) = (turn as f64).to_radians().sin_cos();
            let to = [(zero[0] + far * cos * x.unit()).floor() + 0.5, (zero[1] - far * sin * y.unit()).floor() + 0.5];
            out.push(Mark::Line { from: middle, to, width: 1.0, ink: self.shade(faint) });
        }
        rings(major, strong, out);
    }
    fn polar_numbers(&self, x: &Axis, y: &Axis, s: &Sizes, zero: P, out: &mut Vec<Mark>, widest: &mut f64) {
        let (w, h) = self.size;
        let (black, grey) = (self.look.ink, self.look.grey());
        let wide = |t: &str| (self.width)(t, s.number, false);
        let step = self.ring_step(x, y, s);
        let [near, far] = reach(x, y);
        let all: Vec<f64> = (((near / step - 1e-9).ceil() as i64)..=(far / step + 1e-9).floor() as i64).map(|k| k as f64 * step).collect();
        let on = [x.shown && x.numbers, y.shown && y.numbers];
        let seen = [zero[1] >= 0.0 && zero[1] <= h, zero[0] >= 0.0 && zero[0] <= w];
        let plain = Axis { from: 0.0, to: far, long: 1.0, log: false, shown: true, numbers: true, own: 0.0, parts: 0, covered: false, up: false };
        for &r in &all {
            let (t, p) = written(r, &plain);
            let small = p.as_ref().map_or(0.0, |p| SMALL * wide(p));
            let half = wide(&t) / 2.0;
            if on[0] && seen[0] && r != 0.0 {
                for way in [1.0, -1.0] {
                    let at = zero[0] + way * r * x.unit();
                    if at >= -1e-6 && at <= w + 1e-6 {
                        let foot = (zero[1] + s.polar_foot + if p.is_some() { s.power_foot } else { 0.0 }).clamp(s.edge[0], h - s.edge[1]);
                        self.number(s, &t, p.as_deref(), at.clamp(half + 3.0, w - half - small - 3.0), foot, black, out);
                    }
                }
            }
            if on[1] && seen[1] && (r != 0.0 || !on[0]) {
                for way in if r == 0.0 { &[1.0][..] } else { &[1.0, -1.0] } {
                    let at = zero[1] - way * r * y.unit();
                    if at >= -1e-6 && at <= h + 1e-6 {
                        let foot = (at + s.foot[1]).clamp(s.edge[0], h - s.edge[1]);
                        let from = (zero[0] - 5.0 - 2.0 * half - small).clamp(3.0, w - 3.0 - 2.0 * half - small);
                        self.number(s, &t, p.as_deref(), from + half, foot, black, out);
                        *widest = widest.max(2.0 * half + small);
                    }
                }
            }
        }
        if !seen[0] && !seen[1] && self.graph["polarNumbers"] != false {
            // no axis to stand on: where the rings cross the nearest edge
            let c = [w / 2.0 - zero[0], h / 2.0 - zero[1]];
            for &r in &all {
                let (t, p) = written(r, &plain);
                let half = wide(&t) / 2.0;
                if c[0].abs() > c[1].abs() {
                    let edge = if c[1] > 0.0 { 0.0 } else { h };
                    let d = (edge - zero[1]) / y.unit();
                    let at = zero[0] + c[0].signum() * (r * r - d * d).max(0.0).sqrt() * x.unit();
                    if (0.0..=w).contains(&at) && r > d.abs() {
                        self.number(s, &t, p.as_deref(), at.clamp(half + 3.0, w - half - 3.0), if edge > 0.0 { h - s.edge[1] } else { s.edge[0] }, black, out);
                    }
                } else {
                    let edge = if c[0] > 0.0 { 0.0 } else { w };
                    let d = (edge - zero[0]) / x.unit();
                    let at = zero[1] + c[1].signum() * (r * r - d * d).max(0.0).sqrt() * y.unit();
                    if (0.0..=h).contains(&at) && r > d.abs() {
                        self.number(s, &t, p.as_deref(), if edge > 0.0 { w - half - 3.0 } else { half + 3.0 }, (at + s.foot[1]).clamp(s.edge[0], h - s.edge[1]), black, out);
                    }
                }
            }
        }
        if self.graph["polarNumbers"] == false || all.is_empty() {
            return;
        }
        // the angles stand just inside the middle ring
        let at_origin = near == 0.0;
        let r = all[all.len() / 2] / 1.05;
        let degrees = self.graph["degreeMode"] == true;
        for turn in (0..360).step_by(if at_origin { 30 } else { 15 }) {
            let (sin, cos) = (turn as f64).to_radians().sin_cos();
            let t = if degrees { format!("{turn}°") } else if turn == 0 { "0".into() } else { let g = [12i64, 6, 4, 3, 2, 1].into_iter().find(|g| turn as i64 / 15 % g == 0).unwrap(); pi_text((turn as i64 / 15 / g, 12 / g)) };
            let aside = (self.width)(&t, 14.0, false) * 5.0 / 14.0 + 3.0;
            let mut at = [zero[0] + r * cos * x.unit(), zero[1] - r * sin * y.unit()];
            if !(0.0..=w).contains(&at[0]) || !(0.0..=h).contains(&at[1]) {
                continue;
            }
            if turn % 180 == 0 { at[1] -= s.number }
            if turn % 180 == 90 { at[0] += aside }
            let at = [at[0].clamp(aside, w - aside), at[1].clamp(17.0, h - 17.0)];
            self.number(s, &t, None, at[0], at[1] + s.foot[1], grey, out);
        }
    }
}

/// from zero to the nearest and the furthest place on the paper
fn reach(x: &Axis, y: &Axis) -> P {
    let near = |a: &Axis| if a.from > 0.0 { a.from } else if a.to < 0.0 { -a.to } else { 0.0 };
    let far = |a: &Axis| a.from.abs().max(a.to.abs());
    [near(x).hypot(near(y)), far(x).hypot(far(y))]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// tests/paper.json: graph papers of many kinds, each line, ring and number that Desmos (API v1.13) told its canvas to draw.
    /// PAPER_CASES: another file like it.
    #[test]
    fn paper_as_in_desmos() {
        let text = match std::env::var("PAPER_CASES") {
            Ok(f) => std::fs::read_to_string(f).unwrap(),
            _ => include_str!("../tests/paper.json").into(),
        };
        let words = crate::words::Words::new();
        if words.width("0", 14.0) == 0.0 {
            return; // no font here
        }
        let wide = |t: &str, size: f64, math: bool| words.wide(t, size as f32, math) as f64;
        let all: Json = serde_json::from_str(&text).unwrap();
        let mut bad = vec![];
        for case in all.as_array().unwrap() {
            let f = |j: &Json| j.as_f64().unwrap();
            let v = &case["view"];
            let paper = Paper { graph: &case["graph"], view: [f(&v[0]), f(&v[1]), f(&v[2]), f(&v[3])], size: (f(&case["size"][0]), f(&case["size"][1])), look: Look::of(&case["options"]), width: &wide };
            // (what, its colour and text, its numbers)
            let mut ours: Vec<(String, Vec<f64>)> = vec![];
            let ink = |c: Ink| format!("{:.0},{:.0},{:.0},", c[0] * 255.0, c[1] * 255.0, c[2] * 255.0);
            for m in paper.marks() {
                ours.push(match m {
                    Mark::Line { from, to, width, ink: c } => (format!("line {width} {}", ink(c)), [&from[..], &to, &[c[3] as f64 * 10.0]].concat()),
                    Mark::Ring { middle, radii, width, ink: c } => (format!("ring {width} {}", ink(c)), [&middle[..], &radii, &[c[3] as f64 * 10.0]].concat()),
                    Mark::Head { corners, width, ink: c } => (format!("head {width} {}", ink(c)), corners.concat()),
                    Mark::Text { text, at, size, ink: c, up, math } => (format!("text {text} {size} {} {up} {math}", ink(c)), at.to_vec()),
                });
            }
            let theirs_ink = |c: &Json| format!("{:.0},{:.0},{:.0},", f(&c[0]), f(&c[1]), f(&c[2]));
            let numbers = |j: &Json| j.as_array().unwrap().iter().map(f).collect::<Vec<f64>>();
            let mut theirs: Vec<(String, Vec<f64>)> = vec![];
            for (kind, what) in [("lines", "line"), ("rings", "ring")] {
                for group in case[kind].as_array().unwrap() {
                    let l = group.as_array().unwrap();
                    let name = format!("{what} {} {}", l[0][0], theirs_ink(&l[0][1]));
                    theirs.extend(l[1..].iter().map(|x| (name.replace(".0 ", " "), { let mut n = numbers(x); if n.len() == 3 { n.push(n[2]) } n.push(f(&l[0][1][3]) * 10.0); n })));
                }
            }
            for h in case["heads"].as_array().unwrap() {
                theirs.push((format!("head {} {}", h[0], theirs_ink(&h[1])).replace(".0 ", " "), h[2].as_array().unwrap()[..3].iter().flat_map(|p| numbers(p)).collect()));
            }
            for t in case["texts"].as_array().unwrap() {
                let text = t[0].as_str().unwrap();
                let half = if t[6] == "center" { wide(text, f(&t[3]), false) / 2.0 } else { 0.0 };
                theirs.push((format!("text {text} {} {} {} {}", f(&t[3]), theirs_ink(&t[4]), t[5] == 1, t[7] == 1), vec![f(&t[1]) - half, f(&t[2])]));
            }
            // what can't be seen doesn't matter, nor whether a line right at the edge is still there
            let (w, h) = paper.size;
            let seen = |m: &(String, Vec<f64>)| {
                if m.0.starts_with("line 1 ") && (m.1[0] == m.1[2] && !(1.0..w - 1.0).contains(&m.1[0]) || m.1[1] == m.1[3] && !(1.0..h - 1.0).contains(&m.1[1])) {
                    return false;
                }
                let all = &m.1[..m.1.len() / 2 * 2];
                let xs: Vec<f64> = all.iter().step_by(2).copied().collect();
                let ys: Vec<f64> = all.iter().skip(1).step_by(2).copied().collect();
                m.0.starts_with("ring") || !(xs.iter().all(|x| *x < -30.0) || xs.iter().all(|x| *x > w) || ys.iter().all(|y| *y < 0.0) || ys.iter().all(|y| *y > h + 20.0))
            };
            let (count, mut near) = (theirs.len(), 0);
            theirs.retain(|m| seen(m) && !(m.1.len() == 5 && m.1[4] == 0.0));
            ours.retain(|m| seen(m));
            for m in ours {
                // rounding down to a pixel goes one way or the other when a line lies between two
                let hit = |slack: f64| theirs.iter().position(|t| t.0 == m.0 && t.1.len() == m.1.len() && t.1.iter().zip(&m.1).all(|(a, b)| (a - b).abs() <= slack));
                match hit(0.06).or_else(|| { near += 1; hit(1.001).filter(|_| !m.0.starts_with("text")) }) {
                    Some(i) => { theirs.swap_remove(i); }
                    None => bad.push(format!("{}: here {} {:.2?}", case["name"], m.0, m.1)),
                }
            }
            bad.extend(theirs.iter().map(|t| format!("{}: Desmos {} {:.2?}", case["name"], t.0, t.1)));
            if std::env::var("PAPER_CASES").is_ok() && near > 0 {
                eprintln!("{}: {near} of {count} are a pixel beside", case["name"]);
            }
        }
        assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    }
}
