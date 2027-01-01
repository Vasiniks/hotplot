// Numbers of two f32 that are added up: about 47 bits instead of 24. A compiler for the card may bring additions into another order, which would take
// away just what the second part is there for. So each rounding goes through bits that it can't know (`kept`: they are nothing). Written behind formula.wgsl
// by twofold.rs.
fn kept(x: f32) -> f32 { return bitcast<f32>(bitcast<u32>(x) ^ bitcast<u32>(area.line.w)); }
fn beyond(x: f32) -> bool { return (bitcast<u32>(x) & 0x7f800000u) == 0x7f800000u; }
fn single(x: f32) -> vec2f { return vec2f(x, 0.0); }
fn none() -> vec2f { return vec2f(nan(), 0.0); }
// a large one and a small one
fn fit(a: f32, b: f32) -> vec2f {
    let s = kept(a + b);
    if (beyond(s)) { return vec2f(s, 0.0); }
    return vec2f(s, kept(b - kept(s - a)));
}
fn sum(a: f32, b: f32) -> vec2f {
    let s = kept(a + b);
    let v = kept(s - a);
    let w = kept(s - v);
    return vec2f(s, kept(kept(a - w) + kept(b - v)));
}
fn high(x: f32) -> f32 { return bitcast<f32>(bitcast<u32>(x) & 0xfffff000u); }
fn product(a: f32, b: f32) -> vec2f {
    let p = kept(a * b);
    let ah = high(a);
    let al = kept(a - ah);
    let bh = high(b);
    let bl = kept(b - bh);
    let e = kept(kept(kept(kept(ah * bh) - p) + kept(ah * bl)) + kept(al * bh));
    return vec2f(p, kept(e + kept(al * bl)));
}
fn plus(a: vec2f, b: vec2f) -> vec2f {
    let s = sum(a.x, b.x);
    if (beyond(s.x)) { return vec2f(s.x, 0.0); }
    let t = sum(a.y, b.y);
    let u = fit(s.x, kept(s.y + t.x));
    return fit(u.x, kept(u.y + t.y));
}
fn minus(a: vec2f, b: vec2f) -> vec2f { return plus(a, -b); }
fn times(a: vec2f, b: vec2f) -> vec2f {
    let p = product(a.x, b.x);
    if (beyond(p.x)) { return vec2f(p.x, 0.0); }
    return fit(p.x, kept(p.y + kept(kept(a.x * b.y) + kept(a.y * b.x))));
}
fn over(a: vec2f, b: vec2f) -> vec2f {
    if (b.x == 0.0 || beyond(a.x) || beyond(b.x)) { return single(quotient(a.x, b.x)); }
    let q = kept(a.x / b.x);
    if (beyond(q)) { return single(q); }
    let p = product(q, b.x);
    // (a.x and p.x are nearly the same: nothing is lost between them)
    return fit(q, kept(kept(kept(kept(a.x - p.x) - p.y) + kept(a.y - kept(q * b.y))) / b.x));
}
// a sum where the second is smaller: as good as `plus` then
fn add(a: vec2f, b: vec2f) -> vec2f { let s = fit(a.x, b.x); return fit(s.x, kept(s.y + kept(a.y + b.y))); }
// Series: what they are made of, from the last term. Up to the second number in a row one part is enough. (All of them by one loop: written out they
// take a card's driver ten times as long.)
const TERMS = array<vec2f, 34>(vec2f(-7.647163609812713e-13, -1.2200710471178288e-20), vec2f(1.6059044372074283e-10, -5.352526511562726e-18), vec2f(-2.5052107943679403e-08, -4.4176230446483665e-16), vec2f(2.7557318844628753e-06, 3.793571224297229e-14), vec2f(-0.00019841270113829523, 2.725596874933456e-12), vec2f(0.008333333767950535, -4.34617203337595e-10), vec2f(-0.1666666716337204, 4.967053879312289e-09), vec2f(4.7794772561329454e-14, 7.62544404448643e-22), vec2f(-1.147074536050896e-11, -2.372207689231238e-19), vec2f(2.0876755879584152e-09, 1.1082839147459852e-16), vec2f(-2.755731998149713e-07, 7.575112209051195e-15), vec2f(2.4801587642286904e-05, -3.40699609366682e-13), vec2f(-0.0013888889225199819, 3.3631094437103215e-11), vec2f(0.0416666679084301, -1.2417634698280722e-09), vec2f(-0.5, 0.0), vec2f(2.0876755879584152e-09, 1.1082839147459852e-16), vec2f(2.5052107943679403e-08, 4.4176230446483665e-16), vec2f(2.755731998149713e-07, -7.575112209051195e-15), vec2f(2.7557318844628753e-06, 3.793571224297229e-14), vec2f(2.4801587642286904e-05, -3.40699609366682e-13), vec2f(0.00019841270113829523, -2.725596874933456e-12), vec2f(0.0013888889225199819, -3.3631094437103215e-11), vec2f(0.008333333767950535, -4.34617203337595e-10), vec2f(0.0416666679084301, -1.2417634698280722e-09), vec2f(0.1666666716337204, -4.967053879312289e-09), vec2f(0.5, 0.0), vec2f(1.0, 0.0), vec2f(7.647163609812713e-13, 1.2200710471178288e-20), vec2f(1.6059044372074283e-10, -5.352526511562726e-18), vec2f(2.5052107943679403e-08, 4.4176230446483665e-16), vec2f(2.7557318844628753e-06, 3.793571224297229e-14), vec2f(0.00019841270113829523, -2.725596874933456e-12), vec2f(0.008333333767950535, -4.34617203337595e-10), vec2f(0.1666666716337204, -4.967053879312289e-09));
const SIN_ROW = vec3i(0, 4, 7);
const COS_ROW = vec3i(7, 11, 15);
const EXP_ROW = vec3i(15, 21, 27);
const SINH_ROW = vec3i(27, 31, 34);
fn series(x: vec2f, row: vec3i) -> vec2f {
    var low = 0.0;
    var k = row.x;
    for (; k < row.y; k++) { low = TERMS[k].x + x.x * low; }
    var y = single(kept(low));
    for (; k < row.z; k++) { y = add(TERMS[k], times(x, y)); }
    return y;
}
fn less2(a: vec2f, b: vec2f) -> bool { return !undefined(a.x) && !undefined(b.x) && (a.x < b.x || (a.x == b.x && a.y < b.y)); }
fn equal2(a: vec2f, b: vec2f) -> bool { return !undefined(a.x) && !undefined(b.x) && a.x == b.x && a.y == b.y; }
fn most2(a: vec2f, b: vec2f) -> bool { return less2(a, b) || equal2(a, b); }
fn below2(x: vec2f) -> vec2f { let f = floor(x.x); if (f == x.x && !beyond(f)) { return fit(f, floor(x.y)); } return single(f); }
fn above2(x: vec2f) -> vec2f { return -below2(-x); }
fn nearest2(x: vec2f) -> vec2f { let f = below2(x); return select(f, plus(f, single(1.0)), minus(x, f).x >= 0.5); }
fn abs2(x: vec2f) -> vec2f { return select(x, -x, x.x < 0.0); }
fn direction2(x: vec2f) -> vec2f { return single(direction(x.x)); }
fn smaller2(a: vec2f, b: vec2f) -> vec2f { if (undefined(a.x) || undefined(b.x)) { return none(); } return select(b, a, less2(a, b)); }
fn larger2(a: vec2f, b: vec2f) -> vec2f { if (undefined(a.x) || undefined(b.x)) { return none(); } return select(a, b, less2(a, b)); }
// How often it goes in needs not be exact at once: what is left tells whether it was too much or too little. (A division would take the compiler longer
// than all the rest of most formulas.)
fn rest2(a: vec2f, b: vec2f) -> vec2f {
    if (b.x == 0.0 || beyond(b.x) || beyond(a.x)) { return none(); }
    var r = a;
    for (var i = 0; i < 2; i++) {
        let k = floor(r.x / b.x);
        if (k == 0.0) { break; }
        r = minus(r, times(b, single(k)));
    }
    // a hair beside it: on the side of nothing where the other one is
    if (r.x != 0.0 && (r.x < 0.0) != (b.x < 0.0)) { return plus(r, b); }
    return select(r, vec2f(0.0), equal2(r, b));
}
// (as `divisor` in formula.wgsl: counted in whole numbers)
fn whole_number(x: vec2f) -> u32 { return u32(x.x) + bitcast<u32>(i32(x.y)); }
fn of_whole(n: u32) -> vec2f { return fit(f32(n & 0xffff0000u), f32(n & 0xffffu)); }
fn divisor_of(m: u32, n: u32) -> u32 {
    var p = m;
    var q = n;
    while (q != 0u) {
        let r = p % q;
        p = q;
        q = r;
    }
    return p;
}
fn divisor2(a: vec2f, b: vec2f) -> vec2f {
    let m = nearest2(abs2(a));
    let n = nearest2(abs2(b));
    if (!(m.x < 4294967040.0 && n.x < 4294967040.0)) { return none(); }
    return of_whole(divisor_of(whole_number(m), whole_number(n)));
}
fn multiple2(a: vec2f, b: vec2f) -> vec2f {
    let m = nearest2(abs2(a));
    let n = nearest2(abs2(b));
    if (!(m.x < 4294967040.0 && n.x < 4294967040.0)) { return none(); }
    let d = divisor_of(whole_number(m), whole_number(n));
    if (d == 0u) { return vec2f(0.0); }
    return times(of_whole(whole_number(m) / d), n);
}
fn nearest_to2(x: vec2f, places: vec2f) -> vec2f {
    let n = nearest2(places).x;
    if (undefined(n) || abs(n) > 38.0) { return none(); }
    var p = single(1.0);
    for (var i = 0; i < i32(abs(n)); i++) { p = times(p, single(10.0)); }
    if (n < 0.0) { return times(nearest2(over(x, p)), p); }
    return over(nearest2(times(x, p)), p);
}
fn part_of_one2(x: vec2f) -> vec2f { return minus(x, below2(x)); }
fn root2(x: vec2f) -> vec2f {
    if (x.x < 0.0) { return none(); }
    if (x.x == 0.0 || beyond(x.x)) { return single(x.x); }
    let s = kept(sqrt(x.x));
    let e = minus(x, product(s, s));
    return fit(s, kept(e.x / (2.0 * s)));
}
fn long2(a: vec2f, b: vec2f) -> vec2f { return root2(plus(times(a, a), times(b, b))); }
fn nothing_of2(x: vec2f) -> vec2f { return single(nothing_of(x.x)); }
fn nothing_over2(x: vec2f) -> vec2f { return single(nothing_over(x.x)); }
// sine and cosine
fn some_waves2(x: vec2f, which: vec2i) -> vec4f {
    if (undefined(x.x) || abs(x.x) > 1e13) { return vec4f(nan(), 0.0, nan(), 0.0); }
    // how many quarters of a turn: for large numbers that has two parts too
    let k = nearest2(times(x, vec2f(0.6366197466850281, 2.5682552973194106e-08)));
    var r = minus(x, product(k.x, 1.5707963705062866));
    r = minus(r, product(k.x, -4.371138828673793e-08));
    if (k.y != 0.0) { r = minus(r, product(k.y, 1.5707963705062866)); }
    r = minus(r, single(kept(kept(k.x * -1.7151245100058819e-15) + kept(k.y * -4.371138828673793e-08))));
    let s = times(r, r);
    // what is asked for: sine, cosine, or both
    var out = vec4f(0.0);
    for (var n = which.x; n < which.y; n++) {
        let fours = (k.x - 4.0 * floor(k.x / 4.0)) + (k.y - 4.0 * floor(k.y / 4.0)) + f32(n);
        let turn = fours - 4.0 * floor(fours / 4.0);
        let odd = turn == 1.0 || turn == 3.0;
        let far = times(select(times(r, s), s, odd), series(s, select(SIN_ROW, COS_ROW, odd)));
        var y = add(select(r, vec2f(1.0, 0.0), odd), far);
        if (turn >= 2.0) { y = -y; }
        if (n == 0) { out = vec4f(y, out.zw); } else { out = vec4f(out.xy, y); }
    }
    return out;
}
fn waves2(x: vec2f) -> vec4f { return some_waves2(x, vec2i(0, 2)); }
fn sine2(x: vec2f) -> vec2f { return some_waves2(x, vec2i(0, 1)).xy; }
fn cosine2(x: vec2f) -> vec2f { return some_waves2(x, vec2i(1, 2)).zw; }
fn tangent2(x: vec2f) -> vec2f { let w = waves2(x); return over(w.xy, w.zw); }
fn cotangent2(x: vec2f) -> vec2f { let w = waves2(x); return over(w.zw, w.xy); }
fn exp_2(x: vec2f) -> vec2f {
    if (undefined(x.x)) { return x; }
    if (x.x > 88.7) { return single(area.odd.y); }
    if (x.x < -87.0) { return single(0.0); }
    let k = round(x.x * 1.4426950);
    var r = minus(x, product(k, 0.6931471824645996));
    r = minus(r, product(k, -1.9046542121259336e-09));
    r = minus(r, single(kept(k * -8.78318373858934e-17)));
    let y = add(single(1.0), times(r, series(r, EXP_ROW)));
    // (in two steps: 2^128 is no number)
    let half = floor(k / 2.0);
    return y * bitcast<f32>(u32(i32(half) + 127) << 23u) * bitcast<f32>(u32(i32(k - half) + 127) << 23u);
}
fn ln2(x: vec2f) -> vec2f {
    if (undefined(x.x) || x.x <= 0.0 || beyond(x.x)) { return single(ln(x.x)); }
    // out of its power of two, so that nothing in between is too large or too small
    let e = i32((bitcast<u32>(x.x) >> 23u) & 255u) - 127;
    let half = e / 2;
    let m = x * bitcast<f32>(u32(127 - half) << 23u) * bitcast<f32>(u32(127 - (e - half)) << 23u);
    // (a guess goes through `kept` too: a compiler may else work it out more exactly in one place than in another)
    let y = kept(log(m.x));
    let d = minus(times(m, exp_2(single(-y))), single(1.0));
    let near = plus(sum(y, d.x), single(kept(d.y - 0.5 * d.x * d.x)));
    return plus(near, plus(product(f32(e), 0.6931471824645996), product(f32(e), -1.9046542121259336e-09)));
}
fn log2_ten(x: vec2f) -> vec2f { return times(ln2(x), vec2f(0.4342944920063019, -1.0103049952192578e-08)); }
fn sinus_low(x: vec2f) -> vec2f { let s = times(x, x); return add(x, times(times(x, s), series(s, SINH_ROW))); }
fn sinus_h2(x: vec2f) -> vec2f {
    if (abs(x.x) < 0.5) { return sinus_low(x); }
    let e = exp_2(x);
    return minus(e, over(single(1.0), e)) * 0.5;
}
fn cosinus_h2(x: vec2f) -> vec2f { let e = exp_2(x); return plus(e, over(single(1.0), e)) * 0.5; }
fn tangent_h2(x: vec2f) -> vec2f {
    if (abs(x.x) > 40.0) { return single(sign(x.x)); }
    let s = sinus_h2(x);
    return over(s, root2(plus(single(1.0), times(s, s))));
}
// a first guess, and how far that is off by turning back
fn angle_of(y: vec2f, x: vec2f, first: f32) -> vec2f {
    let guess = kept(first);
    let w = waves2(single(guess));
    let d = over(minus(times(y, w.zw), times(x, w.xy)), plus(times(x, w.zw), times(y, w.xy)));
    return plus(single(guess), plus(d, single(-d.x * d.x * d.x / 3.0)));
}
fn angle_2(x: vec2f) -> vec2f {
    if (undefined(x.x)) { return x; }
    if (abs(x.x) > 1e30) { return vec2f(1.5707963705062866, -4.371138828673793e-08) * sign(x.x); }
    return angle_of(x, single(1.0), angle(x.x));
}
fn angle22(y: vec2f, x: vec2f) -> vec2f {
    if (undefined(x.x) || undefined(y.x) || abs(x.x) > 1e18 || abs(y.x) > 1e18) { return none(); }
    if (x.x == 0.0 && y.x == 0.0) { return single(0.0); }
    return angle_of(y, x, angle2(y.x, x.x));
}
fn arcsine2(x: vec2f) -> vec2f { if (less2(single(1.0), abs2(x))) { return none(); } return angle22(x, root2(times(minus(single(1.0), x), plus(single(1.0), x)))); }
fn arccosine2(x: vec2f) -> vec2f { if (less2(single(1.0), abs2(x))) { return none(); } return angle22(root2(times(minus(single(1.0), x), plus(single(1.0), x))), x); }
fn power2(x: vec2f, y: vec2f) -> vec2f {
    if (y.x == 0.0) { return single(1.0); }
    if (undefined(x.x) || undefined(y.x)) { return none(); }
    if (x.x == 0.0) { return single(select(area.odd.y, 0.0, y.x > 0.0)); }
    let p = exp_2(times(y, ln2(abs2(x))));
    if (x.x > 0.0) { return p; }
    if (!equal2(below2(y), y)) { return none(); }
    return select(p, -p, abs(rest2(y, single(2.0)).x) == 1.0);
}
fn odd_root2(x: vec2f, y: vec2f, opposite: bool) -> vec2f {
    let p = power2(abs2(x), y);
    return select(p, -p, opposite && x.x < 0.0);
}
// the second parts of all numbers stand behind the first ones
fn number2(k: i32) -> vec2f { return vec2f(number(k), number(k + i32(area.fill.x))); }
fn picked2(start: i32, long: f32, at: vec2f) -> vec2f {
    let k = below2(at);
    if (at.x >= 0.0 && k.x < long) { return number2(start + i32(k.x) + i32(k.y)); }
    return none();
}
fn own(x: f32) -> f32 { return x; }
// a place between two corners: `t` of the way right and down
fn between2(k: i32, last: i32, t: f32) -> vec2f {
    let a = number2(k);
    if (t == 0.0) { return a; }
    return plus(a, times(minus(number2(min(k + 1, last)), a), single(t)));
}
fn fine_part(c: vec2i, t: vec2f) -> f32 {
    return fine(between2(c.x, area.cells.x - 1, t.x), between2(area.cells.x + c.y, area.cells.x + area.cells.y - 1, t.y));
}
