//! Numbers as Desmos counts: a value is an exact fraction as long as its parts stay below 2^53, otherwise a float.
//! 0.1 + 0.2 is 0.3 and floor(0.7 * 10) is 7. Whole numbers are fractions with denominator 1. What comes out of sin, ln, max
//! ... is a float, but a whole one counts as a fraction again. (All of it observed in the API, v1.13.)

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
        float(self.v() + b.v())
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
        float(self.v() * b.v())
    }
    pub fn div(self, b: Num) -> Num {
        if self.exact(b) && b.n != 0.0 {
            return frac(self.n * b.d, self.d * b.n);
        }
        float(self.v() / b.v())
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
            float(self.n.floor())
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
        float(if self.n - f >= 0.5 { f + 1.0 } else { f })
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
        if b.v().is_infinite() && self.v().is_finite() && (self.v() < 0.0) == (b.v() < 0.0) {
            return self;
        }
        self.sub(b.mul(self.div(b).floor()))
    }
    pub fn sign(self) -> Num {
        if self.n.is_nan() { NAN } else if self.n > 0.0 { ONE } else if self.n < 0.0 { ONE.neg() } else { ZERO }
    }
    pub fn pow(self, b: Num) -> Num {
        let (a, x) = (self.v(), b.v());
        if x.is_infinite() && a.abs() == 1.0 {
            return NAN; // as in JavaScript, not as in C
        }
        if b.d == 1.0 {
            if self.d != 0.0 && x.abs() <= 1100.0 {
                let k = x.abs() as i32;
                let (n, d) = (whole_power(self.n, k), whole_power(self.d, k));
                if fits(n) && fits(d) {
                    return if x >= 0.0 { frac(n, d) } else { frac(d, n) };
                }
            }
            return float(a.powf(x));
        }
        if b.d == 0.0 {
            return float(a.powf(x));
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
        let r = a.abs().powf(x);
        float(if a < 0.0 && b.n % 2.0 != 0.0 { -r } else { r })
    }
    pub fn sqrt(self) -> Num {
        if self.d != 0.0 && self.n >= 0.0 {
            if let (Some(n), Some(d)) = (exact_root(self.n, 2.0), exact_root(self.d, 2.0)) {
                return Num { n, d };
            }
        }
        float(self.v().sqrt())
    }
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
pub fn sin(x: f64) -> f64 {
    if whole(x / PI) { 0.0 } else { libm::sin(x) }
}
pub fn cos(x: f64) -> f64 {
    if whole(x / PI - 0.5) { 0.0 } else { libm::cos(x) }
}
pub fn tan(x: f64) -> f64 {
    if whole(x / PI) {
        0.0
    } else if whole(x / PI - 0.5) {
        f64::INFINITY
    } else {
        libm::tan(x)
    }
}
pub fn log10(x: f64) -> f64 {
    let r = x.log10();
    let w = r.round();
    if (r - w).abs() < 1e-9 && w.abs() < 300.0 && format!("1e{}", w as i32).parse() == Ok(x) { w } else { r }
}
pub fn factorial(x: f64) -> f64 {
    if x < 0.0 && x.trunc() == x {
        f64::INFINITY
    } else if x.trunc() == x && x <= 170.0 {
        (1..=x as u32).fold(1.0, |r, k| r * k as f64)
    } else {
        libm::tgamma(x + 1.0)
    }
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
