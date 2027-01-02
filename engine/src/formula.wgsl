// The value of a formula at the corners of pixels (mode 0), then the crossings of each pixel from them (mode 1). Behind it stand `common_part` and
// `own`: mode 0 keeps what the first gives, which may be the same for several layers.

// Whether a comparison or a function may see undefined numbers as something else is up to the card: here they are looked at first.
fn less(a: f32, b: f32) -> bool { return !undefined(a) && !undefined(b) && a < b; }
fn most(a: f32, b: f32) -> bool { return !undefined(a) && !undefined(b) && a <= b; }
fn equal(a: f32, b: f32) -> bool { return !undefined(a) && !undefined(b) && a == b; }
fn nan() -> f32 { return area.odd.x; }
fn root(x: f32) -> f32 { if (x < 0.0) { return nan(); } return sqrt(x); }
fn ln(x: f32) -> f32 { if (x < 0.0) { return nan(); } if (x == 0.0) { return -area.odd.y; } return log(x); }
fn quotient(a: f32, b: f32) -> f32 {
    if (b == 0.0) {
        if (a == 0.0 || undefined(a)) { return nan(); }
        return area.odd.y * sign(a);
    }
    return a / b;
}
fn smaller(a: f32, b: f32) -> f32 { if (undefined(a) || undefined(b)) { return nan(); } return min(a, b); }
fn larger(a: f32, b: f32) -> f32 { if (undefined(a) || undefined(b)) { return nan(); } return max(a, b); }
fn direction(x: f32) -> f32 { if (undefined(x)) { return x; } return sign(x); }
fn nearest(x: f32) -> f32 { let f = floor(x); return select(f, f + 1.0, x - f >= 0.5); }
fn rest(a: f32, b: f32) -> f32 { if (b == 0.0) { return nan(); } return a - b * floor(a / b); }
// counted in whole numbers, so nothing is lost. What is too large for them is undefined (`as_card` knows that)
fn divisor(a: f32, b: f32) -> f32 {
    let m = nearest(abs(a));
    let n = nearest(abs(b));
    if (!(m < 4294967040.0 && n < 4294967040.0)) { return nan(); }
    var p = u32(m);
    var q = u32(n);
    while (q != 0u) {
        let r = p % q;
        p = q;
        q = r;
    }
    return f32(p);
}
fn multiple(a: f32, b: f32) -> f32 {
    let d = divisor(a, b);
    if (d == 0.0) { return 0.0; }
    return nearest(abs(a)) / d * nearest(abs(b));
}
fn long(a: f32, b: f32) -> f32 {
    let m = max(abs(a), abs(b));
    if (m == 0.0 || m > 1e30 || undefined(a) || undefined(b)) { return abs(a) + abs(b); }
    let q = min(abs(a), abs(b)) / m;
    return m * sqrt(1.0 + q * q);
}
// Those of the card are only right to a few thousandths. The turn is taken off in three parts, so that little is lost.
fn turned(x: f32) -> vec2f {
    let k = round(x * 0.63661977);
    let r = ((x - k * 1.5703125) - k * 4.837512969970703e-4) - k * 7.54978995489188e-8;
    return vec2f(r, k - 4.0 * floor(k / 4.0));
}
fn low_sin(r: f32) -> f32 { let s = r * r; return r + r * s * (-1.6666654611e-1 + s * (8.3321608736e-3 - s * 1.9515295891e-4)); }
fn low_cos(r: f32) -> f32 { let s = r * r; return 1.0 - 0.5 * s + s * s * (4.166664568298827e-2 + s * (-1.388731625493765e-3 + s * 2.443315711809948e-5)); }
fn sine(x: f32) -> f32 {
    if (undefined(x) || abs(x) > 1e30) { return nan(); }
    let t = turned(x);
    let y = select(low_cos(t.x), low_sin(t.x), t.y == 0.0 || t.y == 2.0);
    return select(y, -y, t.y >= 2.0);
}
fn cosine(x: f32) -> f32 {
    if (undefined(x) || abs(x) > 1e30) { return nan(); }
    let t = turned(x);
    let y = select(low_sin(t.x), low_cos(t.x), t.y == 0.0 || t.y == 2.0);
    return select(y, -y, t.y == 1.0 || t.y == 2.0);
}
fn tangent(x: f32) -> f32 { return quotient(sine(x), cosine(x)); }
fn atan_low(x: f32) -> f32 {
    // up to 0.414
    let s = x * x;
    return x + x * s * (-3.33329491539e-1 + s * (1.99777106478e-1 + s * (-1.38776856032e-1 + s * 8.05374449538e-2)));
}
fn angle(x: f32) -> f32 {
    if (undefined(x)) { return x; }
    let a = abs(x);
    var y: f32;
    if (a > 2.414213562373095) { y = 1.5707963267948966 - atan_low(1.0 / a); }
    else if (a > 0.4142135623730950) { y = 0.7853981633974483 + atan_low((a - 1.0) / (a + 1.0)); }
    else { y = atan_low(a); }
    return select(y, -y, x < 0.0);
}
fn angle2(y: f32, x: f32) -> f32 {
    if (undefined(x) || undefined(y)) { return nan(); }
    if (x == 0.0) { return 1.5707963267948966 * sign(y); }
    let a = angle(y / x);
    if (x > 0.0) { return a; }
    return select(a + 3.141592653589793, a - 3.141592653589793, y < 0.0);
}
fn arcsine(x: f32) -> f32 { if (abs(x) > 1.0) { return nan(); } return angle2(x, sqrt((1.0 - x) * (1.0 + x))); }
fn arccosine(x: f32) -> f32 { if (abs(x) > 1.0) { return nan(); } return angle2(sqrt((1.0 - x) * (1.0 + x)), x); }
fn sinus_h(x: f32) -> f32 {
    if (abs(x) < 0.5) { let s = x * x; return x + x * s * (1.66667160211e-1 + s * (8.33028376239e-3 + s * 2.03721912945e-4)); }
    let e = exp(abs(x) - 0.6931471805599453);
    return sign(x) * (e - 0.25 / e);
}
fn cosinus_h(x: f32) -> f32 { let e = exp(abs(x) - 0.6931471805599453); return e + 0.25 / e; }
fn tangent_h(x: f32) -> f32 { if (abs(x) > 12.0) { return sign(x); } return sinus_h(x) / cosinus_h(x); }
fn power(x: f32, y: f32) -> f32 {
    if (y == 0.0) { return 1.0; }
    if (undefined(x) || undefined(y)) { return nan(); }
    if (x == 0.0) { return select(area.odd.y, 0.0, y > 0.0); }
    let p = exp2(y * log2(abs(x)));
    if (x > 0.0) { return p; }
    if (floor(y) != y) { return nan(); }
    return select(p, -p, y - 2.0 * floor(y / 2.0) == 1.0);
}
// x^(p/q) with an odd q
fn odd_root(x: f32, y: f32, opposite: bool) -> f32 {
    let p = power(abs(x), y);
    return select(p, -p, opposite && x < 0.0);
}

// how often a loop goes round whose end hangs on the place
fn rounds(x: f32) -> i32 { if (undefined(x) || x > 10000.0) { return 0; } return i32(ceil(x)); }
// Rounded to so many places. The power of ten is made by multiplying, so that it is exact and 2.3 comes out as the number that 2.3 is.
fn nearest_to(x: f32, places: f32) -> f32 {
    let n = nearest(places);
    if (undefined(n) || abs(n) > 38.0) { return nan(); }
    var p = 1.0;
    for (var i = 0; i < i32(abs(n)); i++) { p *= 10.0; }
    if (n < 0.0) { return nearest(x / p) * p; }
    return nearest(x * p) / p;
}
fn same(x: f32) -> f32 { return x; }
fn nothing_of(x: f32) -> f32 { return select(0.0, nan(), endless(x)); }
fn nothing_over(x: f32) -> f32 { return select(0.0, nan(), undefined(x) || x == 0.0); }
fn endless(x: f32) -> bool { return (bitcast<u32>(x) & 0x7f800000u) == 0x7f800000u; }
fn turn_of(x: f32) -> f32 { if (undefined(x)) { return x; } return select(0.0, 3.141592653589793, x < 0.0); }
fn secant_h(x: f32) -> f32 { return 1.0 / cosinus_h(x); }
fn cosecant_h(x: f32) -> f32 { return quotient(1.0, sinus_h(x)); }
fn cotangent_h(x: f32) -> f32 { return quotient(1.0, tangent_h(x)); }
fn arcsinus_h(x: f32) -> f32 {
    let a = abs(x);
    var y: f32;
    if (a < 0.5) { let s = a * a; y = a + a * s * (-1.6666288134e-1 + s * (7.4847586088e-2 + s * (-4.2699340972e-2 + s * 2.0122003309e-2))); }
    else if (a > 1e15) { y = log(a) + 0.6931471805599453; }
    else { y = log(a + sqrt(a * a + 1.0)); }
    return select(y, -y, x < 0.0);
}
// ln(1 + x), also for a small one
fn ln_and_one(x: f32) -> f32 {
    if (abs(x) < 0.3) { let t = x / (2.0 + x); let s = t * t; return 2.0 * t * (1.0 + s * (0.33333333333 + s * (0.2 + s * (0.14285714286 + s * 0.11111111111)))); }
    return ln(1.0 + x);
}
fn arccosinus_h(x: f32) -> f32 {
    if (!(x >= 1.0)) { return nan(); }
    if (x > 1e15) { return log(x) + 0.6931471805599453; }
    let t = x - 1.0;
    return ln_and_one(t + sqrt(t * (x + 1.0)));
}
fn arctangent_h(x: f32) -> f32 {
    if (!(abs(x) <= 1.0)) { return nan(); }
    if (abs(x) == 1.0) { return area.odd.y * x; }
    let a = abs(x);
    let y = 0.5 * ln_and_one(2.0 * a / (1.0 - a));
    return select(y, -y, x < 0.0);
}
fn arcsecant_h(x: f32) -> f32 { return arccosinus_h(quotient(1.0, x)); }
fn arccosecant_h(x: f32) -> f32 { return arcsinus_h(quotient(1.0, x)); }
fn arccotangent_h(x: f32) -> f32 { return arctangent_h(quotient(1.0, x)); }
fn arcsecant(x: f32) -> f32 { return arccosine(quotient(1.0, x)); }
fn arccosecant(x: f32) -> f32 { return arcsine(quotient(1.0, x)); }
fn arccotangent(x: f32) -> f32 { if (x > 0.0) { return angle(1.0 / x); } return 1.5707963267948966 - angle(x); }
fn root_and_one(x: f32) -> f32 { return long(x, 1.0); }
fn root_less_one(x: f32) -> f32 { let a = abs(x); return root(a - 1.0) * root(a + 1.0); }
fn ln_to(x: f32, b: f32) -> f32 { if (b <= 0.0) { return nan(); } return quotient(ln(x), ln(b)); }
fn nth_root(x: f32, n: f32) -> f32 {
    if (x < 0.0 && floor(n) == n && rest(n, 2.0) == 1.0) { return -power(-x, 1.0 / n); }
    return power(x, quotient(1.0, n));
}
// in degrees; nothing is left where it is a whole number of quarters
fn sine_deg(x: f32) -> f32 { let r = rest(x, 360.0); if (r == 0.0 || r == 180.0) { return 0.0; } return sine(r * 0.017453292519943295); }
fn cosine_deg(x: f32) -> f32 { let r = rest(x, 360.0); if (r == 90.0 || r == 270.0) { return 0.0; } return cosine(r * 0.017453292519943295); }
fn tangent_deg(x: f32) -> f32 { return over_nothing(sine_deg(x), cosine_deg(x)); }
fn cotangent_deg(x: f32) -> f32 { return over_nothing(cosine_deg(x), sine_deg(x)); }
fn secant_deg(x: f32) -> f32 { return over_nothing(1.0, cosine_deg(x)); }
fn cosecant_deg(x: f32) -> f32 { return over_nothing(1.0, sine_deg(x)); }
fn over_nothing(a: f32, b: f32) -> f32 { if (b == 0.0) { return area.odd.y; } return a / b; }
fn error(x: f32) -> f32 {
    if (undefined(x)) { return x; }
    let a = abs(x);
    if (a > 4.0) { return sign(x); }
    if (a < 1.0) {
        // its series
        let s = a * a;
        return x * 1.1283791670955126 * (1.0 + s * (-0.3333333333 + s * (0.1 + s * (-0.02380952381 + s * (4.62962963e-3 + s * (-7.57575758e-4 + s * (1.06837607e-4 + s * (-1.32275132e-5 + s * 1.45891690e-6))))))));
    }
    // Abramowitz and Stegun 7.1.26 is too rough here: a continued fraction, from the far end
    var t = 0.0;
    for (var k = 40; k > 0; k--) { t = f32(k) * 0.5 / (a + t); }
    let y = 1.0 - exp(-a * a) * 0.5641895835477563 / (a + t);
    return select(y, -y, x < 0.0);
}
// the logarithm of the gamma function of a number above nothing (Stirling)
fn ln_gamma(x0: f32) -> f32 {
    var x = x0;
    var p = 1.0;
    for (var i = 0; i < 8 && x < 8.0; i++) { p *= x; x += 1.0; }
    let s = 1.0 / (x * x);
    return (x - 0.5) * log(x) - x + 0.9189385332046727 + (0.08333333333333333 - s * (2.777777777777778e-3 - s * 7.936507936507937e-4)) / x - log(p);
}
fn factorial(x: f32) -> f32 {
    if (undefined(x)) { return x; }
    if (x < 0.0 && floor(x) == x) { return area.odd.y; }
    if (x > 35.0) { return area.odd.y; }
    if (x < -38.0) { return 0.0; }
    // gamma(x + 1), from where it is between 2 and 3
    var z = x + 1.0;
    var p = 1.0;
    for (var i = 0; i < 40 && z >= 3.0; i++) { z -= 1.0; p *= z; }
    var q = 1.0;
    for (var i = 0; i < 44 && z < 2.0; i++) { q *= z; z += 1.0; }
    let t = z - 2.0;
    return p * gamma_low(t) / q;
}
// between 0 and 1: gamma(2 + t), fitted
fn gamma_low(t: f32) -> f32 { return (0.999999999898 + t * (0.422784356856 + t * (0.411839564388 + t * (0.0815873761527 + t * (0.0741762723815 + t * (2.63574391479e-05 + t * (0.0104196477262 + t * (-0.00166841840701 + t * (0.000846401735378 + t * -1.15583505267e-05))))))))); }
// n (n - 1) (n - 2) ..., k of them
fn falling(n: f32, k: f32) -> f32 {
    if (undefined(n) || undefined(k) || abs(n) > 1e38) { return nan(); }
    if (n < 0.0 && floor(n) == n && k <= n) { return area.odd.y; }
    if (k >= 0.0 && floor(k) == k && k < 200.0) {
        var y = 1.0;
        for (var i = 0; i < i32(k); i++) { y *= n - f32(i); }
        return y;
    }
    return quotient(factorial(n), factorial(n - k));
}
fn choices(n0: f32, k0: f32) -> f32 {
    var n = n0;
    var k = k0;
    if (undefined(n) || undefined(k) || abs(n) > 1e38) { return nan(); }
    var side = 1.0;
    let whole = floor(k) == k;
    let both = whole && floor(n) == n;
    if (whole && k < 0.0) {
        if (!(both && n < 0.0 && k <= n)) { return 0.0; }
        side = select(-1.0, 1.0, rest(n - k, 2.0) == 0.0);
        let m = -k - 1.0;
        k = n - k;
        n = m;
    }
    if (both && n >= k) { k = min(k, n - k); }
    if (whole && k < 200.0) {
        var y = side;
        for (var i = 0; i < i32(k); i++) { y = y * (n - f32(i)) / (f32(i) + 1.0); }
        return y;
    }
    return side * quotient(falling(n, k), factorial(k));
}
fn bell(x: f32) -> f32 { return exp(-0.5 * x * x) * 0.3989422804014327; }
fn student_density(z: f32, n: f32) -> f32 {
    if (!(n > 0.0)) { return nan(); }
    return exp(ln_gamma((n + 1.0) * 0.5) - ln_gamma(n * 0.5)) / sqrt(n * 3.141592653589793) * power(1.0 + z * z / n, -(n + 1.0) * 0.5);
}
fn squares_density(a: f32, k: f32) -> f32 {
    if (undefined(a) || !(k > 0.0)) { return nan(); }
    if (a < 0.0 || (a == 0.0 && k > 2.0)) { return 0.0; }
    if (a == 0.0) { return select(area.odd.y, 0.5, k == 2.0); }
    return exp((k * 0.5 - 1.0) * log(a) - a * 0.5 - k * 0.34657359027997264 - ln_gamma(k * 0.5));
}
fn poisson(x: f32, m: f32) -> f32 {
    if (undefined(x) || !(m >= 0.0)) { return nan(); }
    let k = nearest(x);
    if (k < 0.0) { return 0.0; }
    if (m == 0.0) { return select(0.0, 1.0, k == 0.0); }
    return exp(k * log(m) - m - ln_gamma(k + 1.0));
}
fn binomial(x: f32, count: f32, chance: f32) -> f32 {
    let k = nearest(x);
    let n = nearest(count);
    let p = clamp(chance, 0.0, 1.0);
    if (undefined(k) || undefined(chance) || !(abs(n) < 1e30)) { return nan(); }
    if (k < 0.0 || k > n) { return 0.0; }
    if (p == 0.0 || p == 1.0) { return select(0.0, 1.0, k == n * p); }
    return exp(ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0) + k * log(p) + (n - k) * ln_and_one(-p));
}
fn geometric(x: f32, chance: f32) -> f32 {
    let k = nearest(x);
    let p = clamp(chance, 0.0, 1.0);
    if (undefined(k) || undefined(chance)) { return nan(); }
    if (k < 1.0) { return 0.0; }
    return p * power(1.0 - p, k - 1.0);
}

fn state(x: f32) -> u32 {
    if (undefined(x)) { return 2u; }
    return select(1u, 0u, x >= 0.0);
}
fn corner(p: vec2i) -> f32 {
    if (any(p >= area.cells)) { return nan(); }
    return own(bitcast<f32>(textureLoad(first, p, 0).x)) * area.turn;
}
fn guess(s: vec2f, v: vec2f) -> f32 {
    let m = s.x + (s.y - s.x) * (v.x / (v.x - v.y));
    // also when it is undefined
    if (m >= s.x && m <= s.y) { return m; }
    return (s.x + s.y) / 2.0;
}
@fragment
fn formula(@builtin(position) position: vec4f) -> @location(0) u32 {
    let c = vec2i(position.xy);
    let a = vec2f(number(c.x), number(area.cells.x + c.y));
    var b = a;
    var v0 = 0.0;
    var out = 0u;
    var others: array<f32, 3>;
    var way = -1;
    var step = 7;
    var s = vec2f(0.0);
    var v = vec2f(0.0);
    var whole = 0.0;
    var least = 0.0;
    if (area.mode == 1) {
        v0 = corner(c);
        out = state(v0);
        others = array<f32, 3>(corner(c + vec2i(1, 0)), corner(c + vec2i(0, 1)), corner(c + vec2i(1, 1)));
        let right = state(others[0]);
        let below = state(others[1]);
        let across = state(others[2]);
        if (out == 2u) { return out; }
        out |= ((right | below | across) & 2u) | ((right & 1u) << 29u) | ((below & 1u) << 30u) | ((across & 1u) << 31u);
        b = vec2f(number(min(c.x + 1, area.cells.x - 1)), number(area.cells.x + min(c.y + 1, area.cells.y - 1)));
    }
    // `common_part` stands only once in here: a long formula takes long to be made ready for the card
    for (var n = 0; n < 22; n++) {
        var at = a;
        var t = 0.0;
        if (area.mode == 1) {
            if (step == 7) {
                // the next side whose ends differ
                loop {
                    way++;
                    if (way > 2) { return out; }
                    let o = state(others[way]);
                    if (o != 2u && o != (out & 1u)) { break; }
                }
                step = 0;
                s = vec2f(0.0, 1.0);
                v = vec2f(v0, others[way]);
                whole = abs(v.x - v.y);
                least = min(abs(v.x), abs(v.y));
                if (area.line.z == 1.0) {
                    // only guessed
                    out |= u32(round(clamp(guess(s, v), 0.0, 1.0) * 255.0)) << (2u + u32(way) * 9u);
                    step = 7;
                    continue;
                }
            }
            // as `settle` in tiles.rs
            t = select((s.x + s.y) / 2.0, guess(s, v), step < 2);
            at = mix(a, b, t * vec2f(f32(way != 1), f32(way != 0)));
        }
        let raw = common_part(at.x, at.y);
        if (area.mode == 0) { return bitcast<u32>(raw); }
        let x = own(raw) * area.turn;
        var jump = undefined(x);
        if (!jump) {
            if ((x >= 0.0) == (v0 >= 0.0)) { s.x = t; v.x = x; } else { s.y = t; v.y = x; }
            let little = step == 1 && abs(x) <= whole * 0.02 && abs(x) <= least * 0.25 && whole < 1e38;
            if (step == 6) {
                // (more than in tiles.rs: values are a few hundredths of a pixel off here, and dashes begin anew behind a jump)
                jump = !(abs(v.x - v.y) <= whole * max(8.0 * (s.y - s.x), 0.05)) || !(whole < 1e38);
            }
            t = guess(s, v);
            step = select(step + 1, 7, little);
        }
        if (jump) { step = 7; }
        if (step == 7) {
            out |= (u32(round(clamp(t, 0.0, 1.0) * 255.0)) | select(0u, 256u, jump)) << (2u + u32(way) * 9u);
        }
    }
    return out;
}
