// reader.wgsl for numbers of two parts (twofold.wgsl): the same steps, but behind each number that is written there stands its second part. What takes
// long to be made ready for the card stands only once in here: waves, powers of e and logarithms, which other functions are made of.
@group(0) @binding(6) var<uniform> steps: array<vec4u, 1024>;
fn step_at(k: u32) -> u32 { return steps[k >> 2u][k & 3u]; }
fn written_at(k: u32) -> vec2f { return vec2f(bitcast<f32>(step_at(k)), bitcast<f32>(step_at(k + 1u))); }
var<private> r: array<vec2f, 64>;

fn whole2(x: vec2f, n: f32) -> vec2f {
    var k = u32(abs(n));
    var square = x;
    var y = vec2f(1.0, 0.0);
    // (one multiplication in here, not two)
    var now = false;
    while (k > 0u) {
        if (!now && (k & 1u) == 0u) { now = true; k >>= 1u; continue; }
        let p = times(square, select(y, square, now));
        if (now) { square = p; now = false; } else { y = p; k -= 1u; }
    }
    return y;
}
// functions by their place among the rarer ones of reader.rs, behind the frequent ones
const SIN = 13u; const COS = 14u; const EXP = 15u; const LN = 16u; const POWER = 27u;
const CEIL = 64u; const NEAREST = 65u; const DIRECTION = 66u; const LOG = 67u; const TAN = 68u; const ARCSIN = 69u; const ARCCOS = 70u; const ARCTAN = 71u;
const SINH = 72u; const COSH = 73u; const TANH = 74u; const CSC = 75u; const SEC = 76u; const COT = 77u; const LOG_BASE = 79u; const MIN = 80u; const MAX = 81u;
const MOD = 82u; const ARCTAN2 = 83u; const GCD = 84u; const LCM = 85u; const ROUND_TO = 86u; const ROOT = 87u; const ROOT_OPPOSITE = 88u;
fn arc(what: u32, x: vec2f, y: vec2f) -> vec2f {
    var a = x;
    var b = y;
    if (what == ARCTAN) {
        if (undefined(x.x)) { return x; }
        if (abs(x.x) > 1e30) { return vec2f(1.5707963705062866, -4.371138828673793e-8) * sign(x.x); }
        b = single(1.0);
    } else if (what != ARCTAN2) {
        if (undefined(x.x) || less2(single(1.0), abs2(x))) { return none(); }
        let other = root2(times(minus(single(1.0), x), plus(single(1.0), x)));
        a = select(other, x, what == ARCSIN);
        b = select(x, other, what == ARCSIN);
    }
    return angle22(a, b);
}
fn powers(what: u32, x: vec2f, y: vec2f) -> vec2f {
    let raised = what == POWER || what == ROOT || what == ROOT_OPPOSITE;
    let base = select(x, abs2(x), raised);
    if (raised) {
        if (y.x == 0.0) { return single(1.0); }
        if (undefined(x.x) || undefined(y.x)) { return none(); }
        if (x.x == 0.0) { return single(select(area.odd.y, 0.0, y.x > 0.0)); }
    }
    var l = vec2f(0.0);
    if (raised || what == LN || what == LOG || what == LOG_BASE) {
        // (of two numbers for a logarithm to any base)
        var below = single(1.0);
        for (var k = select(1, 0, what == LOG_BASE); k < 2; k++) {
            l = ln2(select(base, y, k == 0));
            if (k == 0) { below = l; }
        }
        if (what == LN) { return l; }
        if (what == LOG) { below = vec2f(2.3025851249694824, -3.1975153584742236e-8); }
        if (!raised) { return over(l, below); }
        l = times(y, l);
    } else {
        l = x;
        if (what == TANH && abs(x.x) > 40.0) { return single(sign(x.x)); }
        if ((what == SINH || what == TANH) && abs(x.x) < 0.5) {
            let s = sinus_low(x);
            if (what == SINH) { return s; }
            return over(s, root2(plus(single(1.0), times(s, s))));
        }
    }
    let e = exp_2(l);
    if (raised) {
        if (x.x > 0.0) { return e; }
        if (what == ROOT) { return e; }
        if (what == ROOT_OPPOSITE) { return -e; }
        if (!equal2(below2(y), y)) { return none(); }
        return select(e, -e, abs(rest2(y, single(2.0)).x) == 1.0);
    }
    if (what == EXP) { return e; }
    let f = over(single(1.0), e);
    let s = minus(e, f);
    let c = plus(e, f);
    if (what == TANH) { return over(s, c); }
    return select(c, s, what == SINH) * 0.5;
}
fn longer(what: u32, x: vec2f, y: vec2f) -> vec2f {
    switch (what) {
        case CEIL: { return above2(x); }
        case NEAREST: { return nearest2(x); }
        case DIRECTION: { return direction2(x); }
        case MIN: { return smaller2(x, y); }
        case MAX: { return larger2(x, y); }
        case MOD: { return rest2(x, y); }
        case GCD: { return divisor2(x, y); }
        case LCM: { return multiple2(x, y); }
        case ROUND_TO: { return nearest_to2(x, y); }
        case SIN, COS, TAN, CSC, SEC, COT: {
            let w = waves2(x);
            if (what == SIN) { return w.xy; }
            if (what == COS) { return w.zw; }
            let up = select(select(w.xy, w.zw, what == COT), single(1.0), what == CSC || what == SEC);
            return over(up, select(w.zw, w.xy, what == CSC || what == COT));
        }
        case ARCSIN, ARCCOS, ARCTAN, ARCTAN2: { return arc(what, x, y); }
        case EXP, LN, POWER, LOG, SINH, COSH, TANH, LOG_BASE, ROOT, ROOT_OPPOSITE: { return powers(what, x, y); }
        default: { return none(); }
    }
}
fn fine(x0: vec2f, x1: vec2f) -> f32 {
    var at = 0u;
    var z = 0.0;
    r[0] = x0;
    r[1] = x1;
    r[2] = single(area.element);
    while (at < 4096u) {
        let word = step_at(at);
        at++;
        let to = (word >> 12u) & 63u;
        let x = r[(word >> 6u) & 63u];
        let y = r[word & 63u];
        var v = vec2f(0.0);
        let what = word >> 18u;
        switch (what) {
            case 0u: { return x.x; }
            case 1u: { return select(nan(), x.x, y.x == 0.0); }
            case 2u: { v = written_at(word & 4095u); }
            case 3u: { v = number2(area.base + i32(word & 4095u)); }
            case 4u: { v = x; }
            case 5u, 6u: { v = plus(x, select(y, -y, what == 6u)); }
            case 7u: { v = times(x, y); }
            case 8u: { v = over(x, y); }
            case 9u: { v = -x; }
            case 10u: { v = abs2(x); }
            case 11u: { v = below2(x); }
            case 12u: { v = root2(x); }
            case 17u, 18u: {
                v = whole2(x, y.x);
                if (what == 18u) { v = over(single(1.0), v); }
            }
            case 19u: { v = long2(x, y); }
            case 20u: { v.x = f32(less2(x, y)); }
            case 21u: { v.x = f32(most2(x, y)); }
            case 22u: { v.x = f32(equal2(x, y)); }
            case 23u: { v.x = x.x * y.x; }
            case 24u: { v.x = max(x.x, y.x); }
            case 25u: { z = x.x; continue; }
            case 26u: { v = select(y, x, z != 0.0); }
            case 28u: { v = nothing_of2(x); }
            case 29u: { v = nothing_over2(x); }
            case 30u: { v.x = number(area.base + i32(number(area.base + i32(step_at(at)))) + i32(x.x)); at++; }
            case 31u: { v.x = f32(rounds(above2(x).x)); }
            case 32u: { if (!(x.x < y.x)) { at = step_at(at); } else { at++; } continue; }
            case 33u: {
                v.x = r[to].x + 1.0;
                if (v.x < y.x) { at = step_at(at); } else { at++; }
            }
            case 34u: { v.x = x.x * number(area.base + i32(step_at(at))) + y.x; at++; }
            case 35u: { v = number2(area.base + i32(number(area.base + i32(step_at(at)))) + i32(x.x)); at++; }
            case 36u: {
                let k = area.base + i32(step_at(at));
                v = picked2(area.base + i32(number(k)), number(k + 1), x);
                at++;
            }
            case 37u: { v = select(r[to], none(), x.x > @UNTIL@); }
            case 38u: { if (x.x == 0.0) { at++; continue; } v = y; at = step_at(at); }
            case 39u: { if (x.x != 0.0) { at++; continue; } v = y; at = step_at(at); }
            case 40u, 41u: {
                if ((x.x == 0.0) == (what == 40u)) { at += 2u; continue; }
                v = written_at(step_at(at));
                at = step_at(at + 1u);
            }
            case 42u: { v = number2(area.base + i32(step_at(at)) + i32(step_at(at + 1u)) * i32(x.x)); at += 2u; }
            default: {
                var which = what;
                if (what == 63u) { which = 64u + step_at(at); at++; }
                v = longer(which, x, y);
            }
        }
        r[to] = v;
    }
    return 0.0;
}
