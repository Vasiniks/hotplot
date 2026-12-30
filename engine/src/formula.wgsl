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
                jump = !(abs(v.x - v.y) <= whole * max(8.0 * (s.y - s.x), 1e-3)) || !(whole < 1e38);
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
