// `common_part` and `own` for any formula: it reads the steps (reader.rs) instead of having them written out. So it is ready before the formula is known.
// (Each takes about 170 nanoseconds, however few pixels there are: reader.rs keeps away what goes through too many of them.)
@group(0) @binding(6) var<uniform> steps: array<vec4u, 1024>;
fn step_at(k: u32) -> u32 { return steps[k >> 2u][k & 3u]; }
var<private> r: array<f32, 64>;

fn whole(x: f32, n: f32) -> f32 {
    var k = u32(abs(n));
    var square = x;
    var y = 1.0;
    var first = true;
    while (k > 0u) {
        if ((k & 1u) == 1u) {
            y = select(y * square, square, first);
            first = false;
        }
        k >>= 1u;
        if (k > 0u) { square *= square; }
    }
    return y;
}
fn rarer(kind: i32, x: f32, y: f32, z: f32) -> f32 {
    switch (kind) {
@RARER@
        default: { return nan(); }
    }
}
fn common_part(x0: f32, x1: f32) -> f32 {
    var at = 0u;
    var z = 0.0;
    r[0] = x0;
    r[1] = x1;
    r[2] = area.element;
    // (always: the program ends with a step that gives the result)
    while (at < 4096u) {
        let word = step_at(at);
        at++;
        let to = (word >> 12u) & 63u;
        let x = r[(word >> 6u) & 63u];
        let y = r[word & 63u];
        var v = 0.0;
        switch (word >> 18u) {
            case 0u: { return x; }
            case 1u: { return select(nan(), x, y == 0.0); }
            // a number: written here, or one that may change
            case 2u: { v = bitcast<f32>(step_at(word & 4095u)); }
            case 3u: { v = number(area.base + i32(word & 4095u)); }
            case 4u: { v = x; }
            case 5u: { v = x + y; }
            case 6u: { v = x - y; }
            case 7u: { v = x * y; }
            case 8u: { v = quotient(x, y); }
            case 9u: { v = -x; }
            case 10u: { v = abs(x); }
            case 11u: { v = floor(x); }
            case 12u: { v = root(x); }
            case 13u: { v = sine(x); }
            case 14u: { v = cosine(x); }
            case 15u: { v = exp(x); }
            case 16u: { v = ln(x); }
            case 17u: { v = whole(x, y); }
            case 18u: { v = quotient(1.0, whole(x, y)); }
            case 19u: { v = long(x, y); }
            case 20u: { v = f32(less(x, y)); }
            case 21u: { v = f32(most(x, y)); }
            case 22u: { v = f32(equal(x, y)); }
            case 23u: { v = x * y; }
            case 24u: { v = max(x, y); }
            // what the next step needs as its third
            case 25u: { z = x; continue; }
            case 26u: { v = select(y, x, z != 0.0); }
            case 27u: { v = power(x, y); }
            case 28u: { v = nothing_of(x); }
            case 29u: { v = nothing_over(x); }
            // rounds of a loop: from a table, or from the place
            case 30u: { v = number(area.base + i32(number(area.base + i32(step_at(at)))) + i32(x)); at++; }
            case 31u: { v = f32(rounds(x)); }
            // on if there is no round (more)
            case 32u: { if (!(x < y)) { at = step_at(at); } else { at++; } continue; }
            case 33u: {
                v = r[to] + 1.0;
                if (v < y) { at = step_at(at); } else { at++; }
            }
            // which round of all this is
            case 34u: { v = x * number(area.base + i32(step_at(at))) + y; at++; }
            // of a table
            case 35u: { v = number(area.base + i32(number(area.base + i32(step_at(at)))) + i32(x)); at++; }
            case 36u: {
                let k = area.base + i32(step_at(at));
                v = nan();
                if (x >= 0.0 && x < number(k + 1)) { v = number(area.base + i32(number(k)) + i32(x)); }
                at++;
            }
            case 37u: { v = select(r[to], nan(), x > @UNTIL@); }
            // certain already: on behind the row of choices
            case 38u: { if (x == 0.0) { at++; continue; } v = y; at = step_at(at); }
            case 39u: { if (x != 0.0) { at++; continue; } v = y; at = step_at(at); }
            case 40u: { if (x == 0.0) { at += 2u; continue; } v = bitcast<f32>(step_at(step_at(at))); at = step_at(at + 1u); }
            case 41u: { if (x != 0.0) { at += 2u; continue; } v = bitcast<f32>(step_at(step_at(at))); at = step_at(at + 1u); }
            // one that is another in each round
            case 42u: { v = number(area.base + i32(step_at(at)) + i32(step_at(at + 1u)) * i32(x)); at += 2u; }
            default: { v = rarer(i32(step_at(at)), x, y, z); at++; }
        }
        r[to] = v;
    }
    return 0.0;
}
// (what an element adds to the number they share: reader.rs)
fn own(x: f32) -> f32 { return x * area.line.x + area.line.y; }
