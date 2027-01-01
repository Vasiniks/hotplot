//! Numbers as Desmos counts: a value is an exact fraction as long as its parts stay below 2^53, otherwise a float.
//! 0.1 + 0.2 is 0.3 and floor(0.7 * 10) is 7. Whole numbers are fractions with denominator 1. What comes out of sin, ln, max
//! ... is a float, but a whole one counts as a fraction again. (All of it observed in the API, v1.13.)
//! What hangs on the index of a sum or a product, and all that a function calling itself is given, is counted in floats only: there
//! 0.1 + 0.2 is 0.30000000000000004. Such a number is `plain`: d is -0. What is worked out with it is plain again, until `settled`.

pub const MAX: f64 = 9007199254740991.0;

/// `d` = 0: the float `n`; otherwise the fraction n/d, reduced, d >= 1
#[derive(Clone, Copy, Debug)]
pub struct Num {
    pub n: f64,
    pub d: f64,
}

pub const NAN: Num = Num { n: f64::NAN, d: 0.0 };
pub const ZERO: Num = Num { n: 0.0, d: 1.0 };
pub const ONE: Num = Num { n: 1.0, d: 1.0 };

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn fits(x: f64) -> bool {
    x.abs() <= MAX
}

/// n/d with whole n and d; a float if they are too large
fn frac(n: f64, d: f64) -> Num {
    if d == 0.0 || !fits(n) || !fits(d) {
        return float(n / d);
    }
    let (n, d) = if d < 0.0 { (-n, -d) } else { (n, d) };
    if d == 1.0 {
        return Num { n, d };
    }
    let g = gcd(n.abs() as u64, d as u64) as f64;
    if g > 1.0 { Num { n: n / g, d: d / g } } else { Num { n, d } }
}

#[inline]
pub fn float(x: f64) -> Num {
    if x.trunc() == x && fits(x) { Num { n: x + 0.0, d: 1.0 } } else { Num { n: x, d: 0.0 } }
}

#[inline]
pub fn int(x: usize) -> Num {
    Num { n: x as f64, d: 1.0 }
}

/// a number as it is written: 0.57 is 57/100
pub fn literal(s: &str) -> Num {
    let x: f64 = s.parse().unwrap_or(f64::NAN);
    let (whole, part) = s.split_once('.').unwrap_or((s, ""));
    let part = part.trim_end_matches('0');
    match format!("{whole}{part}").parse::<f64>() {
        Ok(n) if fits(n) && part.len() <= 15 => frac(n, 10f64.powi(part.len() as i32)),
        _ => float(x),
    }
}

impl PartialEq for Num {
    /// the same number, written the same way (undefined equals undefined)
    fn eq(&self, o: &Num) -> bool {
        (self.n == o.n || self.n.is_nan() && o.n.is_nan()) && self.d == o.d
    }
}

impl Num {
    #[inline]
    pub fn plain(self) -> Num {
        Num { n: self.v(), d: -0.0 }
    }
    #[inline]
    pub fn is_plain(self) -> bool {
        self.d == 0.0 && self.d.is_sign_negative()
    }
    /// a whole one counts as a fraction again
    #[inline]
    pub fn settled(self) -> Num {
        if self.is_plain() { float(self.n) } else { self }
    }
    /// the float x, worked out from this number
    #[inline]
    pub fn gives(self, x: f64) -> Num {
        if self.is_plain() { Num { n: x, d: -0.0 } } else { float(x) }
    }
    #[inline]
    fn give(self, b: Num, x: f64) -> Num {
        if b.is_plain() { b.gives(x) } else { self.gives(x) }
    }
    #[inline]
    pub fn v(self) -> f64 {
        if self.d <= 1.0 { self.n } else { self.n / self.d }
    }
    #[inline]
    fn both_whole(self, b: Num) -> bool {
        self.d == 1.0 && b.d == 1.0
    }
    #[inline]
    fn exact(self, b: Num) -> bool {
        self.d != 0.0 && b.d != 0.0
    }
    #[inline]
    pub fn add(self, b: Num) -> Num {
        if self.both_whole(b) {
            return float(self.n + b.n);
        }
        if self.exact(b) {
            return frac(self.n * b.d + b.n * self.d, self.d * b.d);
        }
        self.give(b, self.v() + b.v())
    }
    #[inline]
    pub fn sub(self, b: Num) -> Num {
        self.add(b.neg())
    }
    #[inline]
    pub fn mul(self, b: Num) -> Num {
        if self.both_whole(b) {
            return float(self.n * b.n);
        }
        if self.exact(b) {
            return frac(self.n * b.n, self.d * b.d);                         // too large: still one division, as in Desmos
        }
        self.give(b, self.v() * b.v())
    }
    pub fn div(self, b: Num) -> Num {
        if self.exact(b) && b.n != 0.0 {
            return frac(self.n * b.d, self.d * b.n);
        }
        self.give(b, self.v() / b.v())
    }
    #[inline]
    pub fn neg(self) -> Num {
        Num { n: -self.n, d: self.d }
    }
    #[inline]
    pub fn abs(self) -> Num {
        Num { n: self.n.abs(), d: self.d }
    }
    pub fn floor(self) -> Num {
        if self.d == 1.0 {
            self
        } else if self.d > 1.0 {
            Num { n: (self.n as i64).div_euclid(self.d as i64) as f64, d: 1.0 }
        } else {
            self.gives(self.n.floor())
        }
    }
    pub fn ceil(self) -> Num {
        self.neg().floor().neg()
    }
    /// halves go up, also below zero
    pub fn round(self) -> Num {
        if self.d == 1.0 {
            return self;
        }
        if self.d > 1.0 {
            let f = self.floor();
            return if self.sub(f).v() >= 0.5 { f.add(ONE) } else { f };
        }
        let f = self.n.floor();
        self.gives(if self.n - f >= 0.5 { f + 1.0 } else { f })
    }
    pub fn round_to(self, digits: Num) -> Num {
        let p = Num { n: 10.0, d: 1.0 }.pow(digits.round());
        self.mul(p).round().div(p)
    }
    pub fn modulo(self, b: Num) -> Num {
        if self.both_whole(b) && b.n > 0.0 && self.n >= 0.0 {
            return Num { n: self.n % b.n, d: 1.0 };
        }
        if b.n == 0.0 {
            return NAN;
        }
        if b.v().is_infinite() && self.v().is_finite() {
            return if self.v() == 0.0 || (self.v() < 0.0) == (b.v() < 0.0) { self } else { b };
        }
        self.sub(b.mul(self.div(b).floor()))
    }
    pub fn sign(self) -> Num {
        if self.n.is_nan() { NAN } else { self.gives(if self.n > 0.0 { 1.0 } else if self.n < 0.0 { -1.0 } else { 0.0 }) }
    }
    pub fn pow(self, b: Num) -> Num {
        let (a, x) = (self.v(), b.v());
        if x.is_infinite() && a.abs() == 1.0 || a.is_nan() || x.is_nan() {
            return self.give(b, f64::NAN); // as in JavaScript, not as in C; and an undefined number to the power 0 stays undefined
        }
        if b.d == 1.0 {
            if self.d != 0.0 && x.abs() <= 1100.0 {
                let k = x.abs() as i32;
                let (n, d) = (whole_power(self.n, k), whole_power(self.d, k));
                if fits(n) && fits(d) {
                    return if x >= 0.0 { frac(n, d) } else { frac(d, n) };
                }
            }
            return self.give(b, power(a, x));
        }
        if b.d == 0.0 {
            return self.give(b, power(a, x));
        }
        // a fraction p/q as exponent: the q-th root, also of a negative number when q is odd
        if a < 0.0 && b.d % 2.0 == 0.0 {
            return NAN;
        }
        if self.d != 0.0 && b.d <= 64.0 {
            if let (Some(n), Some(d)) = (exact_root(self.n, b.d), exact_root(self.d, b.d)) {
                return Num { n, d }.pow(Num { n: b.n, d: 1.0 });
            }
        }
        let r = power(a.abs(), x);
        self.give(b, if a < 0.0 && b.n % 2.0 != 0.0 { -r } else { r })
    }
    pub fn sqrt(self) -> Num {
        if self.d != 0.0 && self.n >= 0.0 {
            if let (Some(n), Some(d)) = (exact_root(self.n, 2.0), exact_root(self.d, 2.0)) {
                return Num { n, d };
            }
        }
        self.gives(self.v().sqrt())
    }
}

/// e^x is asked as exp(x): the same number, but often another last digit. A square is the browser's to the last digit (tried with 20 million
/// numbers), which isn't so for other powers.
pub fn power(a: f64, x: f64) -> f64 {
    if a == std::f64::consts::E { crate::js::exp(x) } else if x == 2.0 { a * a } else { crate::js::pow(a, x) }
}

fn whole_power(x: f64, k: i32) -> f64 {
    let mut r = 1.0;
    for _ in 0..k {
        if !fits(r) || x == 1.0 {
            break;
        }
        r *= x;
    }
    r
}

/// the whole q-th root of a whole number, if it has one
fn exact_root(x: f64, q: f64) -> Option<f64> {
    if x == 0.0 || x == 1.0 {
        return Some(x);
    }
    if x < 0.0 && q % 2.0 == 0.0 {
        return None;
    }
    let r = x.abs().powf(1.0 / q).round();
    if whole_power(r, q as i32) == x.abs() { Some(r * x.signum()) } else { None }
}

const PI: f64 = std::f64::consts::PI;
fn whole(x: f64) -> bool {
    x == x.trunc() && x.abs() < 1e15
}

/// sin(pi) is 0, cos(pi/2) too, tan(pi/2) infinite
/// The length of (x, y), the number that is nearest to it, as `hypot` gives it in a page. That one works with `fma`, which a browser's processor isn't asked for: it is
/// put together from a hundred steps there.
pub fn long(x: f64, y: f64) -> f64 {
    let (x, y) = (x.abs(), y.abs());
    let (a, b) = if x < y { (y, x) } else { (x, y) };
    // it adds less than half of the last digit
    if b < a * 1e-9 {
        return a;
    }
    if !(a < 1e140 && b > 1e-140) || b < a * 1e-7 {
        return x.hypot(y);
    }
    // what a product loses when it is rounded
    let square = |v: f64| { let (s, t) = (v * v, v * 134217729.0); let h = t - (t - v); let l = v - h; (s, ((h * h - s) + 2.0 * h * l) + l * l) };
    let ((p, p2), (q, q2)) = (square(a), square(b));
    let s = p + q;
    let s2 = (p - s + q) + (p2 + q2);
    let r = s.sqrt();
    let (t, t2) = square(r);
    let more = ((s - t) + (s2 - t2)) / (2.0 * r);
    // so near the middle between two numbers that this isn't enough to tell which is nearer
    let (low, high) = (r + (more - r * 1e-28), r + (more + r * 1e-28));
    if low == high { low } else { x.hypot(y) }
}
pub fn sin(x: f64) -> f64 {
    if whole(x / PI) { 0.0 } else { crate::js::sin(x) }
}
/// one of these four for a whole row, as `sin` and `cos` here and the browser's `exp` and `ln`
pub fn row(f: crate::js::Row, a: &mut [f64]) {
    use crate::js::Row;
    let mut was = [0.0; 256];
    for a in a.chunks_mut(256) {
        let was = &mut was[..a.len()];
        was.copy_from_slice(a);
        crate::js::row(f, a);
        match f {
            Row::Sin => a.iter_mut().zip(was).for_each(|(y, x)| if whole(*x / PI) { *y = 0.0 }),
            Row::Cos => a.iter_mut().zip(was).for_each(|(y, x)| if whole(*x / PI - 0.5) { *y = 0.0 }),
            _ => {}
        }
    }
}
pub fn cos(x: f64) -> f64 {
    if whole(x / PI - 0.5) { 0.0 } else { crate::js::cos(x) }
}
pub fn tan(x: f64) -> f64 {
    if whole(x / PI) {
        0.0
    } else if whole(x / PI - 0.5) {
        f64::INFINITY
    } else {
        crate::js::tan(x)
    }
}
pub fn log10(x: f64) -> f64 {
    let r = crate::js::log10(x);
    let w = r.round();
    if (r - w).abs() < 1e-9 && w.abs() < 300.0 && format!("1e{}", w as i32).parse() == Ok(x) { w } else { r }
}
/// how many steps in the last digit Desmos's 0!, 1!, 2! ... lie from what multiplying one after the other gives (asked of the API, v1.13)
const OFF: [i8; 171] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 2, 0, 0, 1, 0, -1, -1, 1, 0, 2, -1, 0, 0, 1, 0, 1, 1, 0,
    -1, 1, -1, 0, 1, 0, 1, 1, -1, 1, 0, 0, 1, -1, 0, 0, 0, -1, -1, -1, -1, 0, 0, 2, 0, -1, 1, 0, 1, 2, 1, 3, 2, 1, 1, 3, 1, 2, 2, 2,
    3, 1, 1, 4, 3, 0, 1, 3, 3, 5, 4, 3, 2, 5, 4, 4, 3, 2, 4, 3, 4, 4, 2, 6, 5, 3, 4, 3, 2, 3, 6, 3, 4, 4, 3, 3, 4, 2, 3, 3,
    3, 3, 2, 3, 2, 2, 3, 1, 2, 1, 2, 1, 1, 0, 1, 1, 3, 2, 4, 3, 1, 3, 2, 2, 3, 6, 2, 5, 4, 3, 5, 4, 3, 3, 5, 2, 3, 3, 3, 3,
    4, 7, 4, 3, 3, 2, 3, 2, 3, 4, 4,
];
pub fn factorial(x: f64) -> f64 {
    if x < 0.0 && x.trunc() == x {
        f64::INFINITY
    } else if x.trunc() == x && x <= 170.0 {
        let plain = (1..=x as u32).fold(1.0, |r, k| r * k as f64);
        f64::from_bits(plain.to_bits().wrapping_add_signed(OFF[x as usize] as i64))
    } else {
        x * gamma(x)
    }
}

/// The gamma function with the numbers of the Cephes library (Stephen L. Moshier, netlib.org/cephes, gamma.c). `libm`'s is nearer to
/// the truth, but this one makes the same small mistakes as Desmos's: up to two units in the last digit apart, not a hundred.
fn gamma(mut x: f64) -> f64 {
    const P: [f64; 7] = [1.60119522476751861407e-4, 1.19135147006586384913e-3, 1.04213797561761569935e-2, 4.76367800457137231464e-2, 2.07448227648435975150e-1, 4.94214826801497100753e-1, 9.99999999999999996796e-1];
    const Q: [f64; 8] = [-2.31581873324120129819e-5, 5.39605580493303397842e-4, -4.45641913851797240494e-3, 1.18139785222060435552e-2, 3.58236398605498653373e-2, -2.34591795718243348568e-1, 7.14304917030273074085e-2, 1.0];
    const S: [f64; 5] = [7.87311395793093628397e-4, -2.29549961613378126380e-4, -2.68132617805781232825e-3, 3.47222221605458667310e-3, 8.33333333333482257126e-2];
    let row = |x: f64, c: &[f64]| c.iter().fold(0.0, |s, a| s * x + a);
    if x.is_nan() || x > 171.7 {
        return if x.is_nan() { x } else { f64::INFINITY };
    }
    if x < -33.0 {
        return PI / (sin(PI * x) * -x * gamma(-x));
    }
    if x > 33.0 {
        let w = 1.0 + row(1.0 / x, &S) / x;
        // in two steps where the power alone would be too large
        let half = crate::js::pow(x, 0.5 * x - 0.25);
        let y = if x > 143.01608 { half * (half / crate::js::exp(x)) } else { crate::js::pow(x, x - 0.5) / crate::js::exp(x) };
        return 2.50662827463100050242 * y * w;
    }
    let mut z = 1.0;
    while x >= 3.0 {
        x -= 1.0;
        z *= x;
    }
    while x < 2.0 {
        z /= x;
        x += 1.0;
    }
    if x == 2.0 { z } else { z * (row(x - 2.0, &P) / row(x - 2.0, &Q)) }
}

/// red, green, blue from 0 to 255
pub fn hsv(h: f64, s: f64, v: f64) -> [f64; 3] {
    let (h, s, v) = (if !h.is_finite() { 0.0 } else { h.rem_euclid(360.0) }, s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [(r + m) * 255.0, (g + m) * 255.0, (b + m) * 255.0]
}
