// An area of the paper from the values of its formula at the corners of all pixels (as tiles.rs does it): where the border runs through each
// pixel, how far along the line that is if it is dashed, and the picture. Written behind the formula's own function (shade.rs) or alone.
struct Area {
    // corners across and down
    cells: vec2i,
    mode: i32,
    // where the formula's numbers begin
    base: i32,
    element: f32,
    // -1: inside is below zero
    turn: f32,
    // pixels of the screen for one of the graph
    scale: f32,
    // of the line, in pixels of the graph as everything here
    width: f32,
    // where the left upper corner of the paper is among the corners
    offset: vec2f,
    // on and off; nothing: solid
    dash: vec2f,
    // lines are dashed from where they come into this
    sight: vec4f,
    fill: vec4f,
    line: vec4f,
    // undefined, infinite, whether everything comes out in the opposite colours, and where the graph begins on the screen
    odd: vec4f,
}
@group(0) @binding(0) var<uniform> area: Area;
@group(0) @binding(1) var numbers: texture_2d<f32>;
@group(0) @binding(2) var first: texture_2d<u32>;
@group(0) @binding(3) var second: texture_2d<u32>;
@group(0) @binding(4) var third: texture_2d<u32>;

@vertex
fn everything(@builtin(vertex_index) k: u32) -> @builtin(position) vec4f {
    return vec4f(f32(k & 1u) * 4.0 - 1.0, f32(k >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
fn number(k: i32) -> f32 {
    return textureLoad(numbers, vec2i(k & 1023, k >> 10u), 0).x;
}
fn undefined(x: f32) -> bool {
    return (bitcast<u32>(x) & 0x7fffffffu) > 0x7f800000u;
}

// ---------------------------------------------------------------- a pixel's crossings
// In 32 bits: whether its left upper corner is below zero, and whether any corner is undefined; then for the sides to the right, down and across
// where the value is zero, in 255 steps, and whether it jumps there; then whether the other corners are below zero: right, below, across.
// So a pixel without a border is known from one number.

struct Cell {
    // the corners in the order of a circle: left upper, right upper, right lower, left lower
    a: u32, b: u32, c: u32, d: u32,
    whole: bool,
}
fn bordered(a: u32) -> bool {
    return (a & 2u) == 0u && (a >> 29u) != (a & 1u) * 7u;
}
fn cell(p: vec2i) -> Cell {
    if (any(p < vec2i(0)) || any(p >= area.cells - 1)) {
        return Cell(2u, 0u, 0u, 0u, false);
    }
    let a = textureLoad(first, p, 0).x;
    var out = Cell(a, (a >> 29u) & 1u, a >> 31u, (a >> 30u) & 1u, (a & 2u) == 0u);
    if (bordered(a)) {
        // where the sides to the right and below are met their own pixels say
        out.b |= textureLoad(first, p + vec2i(1, 0), 0).x & ~3u;
        out.d |= textureLoad(first, p + vec2i(0, 1), 0).x & ~3u;
    }
    return out;
}
fn part(x: u32, way: u32) -> f32 {
    return f32((x >> (2u + way * 9u)) & 255u) / 255.0;
}
fn jumps(x: u32, way: u32) -> bool {
    return ((x >> (10u + way * 9u)) & 1u) == 1u;
}
// The border in half a cell: 0 is the right upper one with its sides above, right and across, 1 the left lower one with those below, left and
// across. Which sides it runs between (3: none), and where it meets them.
struct Bit {
    sides: vec2u,
    p: vec2f,
    q: vec2f,
    // going from p to q what is above zero lies on the same hand, everywhere along a line
    forward: bool,
}
fn bit(c: Cell, at: vec2f, half: u32) -> Bit {
    let none = Bit(vec2u(3u), vec2f(0.0), vec2f(0.0), false);
    if (!c.whole) { return none; }
    let a = (c.a & 1u) == 1u;
    let z = (c.c & 1u) == 1u;
    let m = select((c.d & 1u) == 1u, (c.b & 1u) == 1u, half == 0u);
    if (a == z && a == m) { return none; }
    let across = at + part(c.a, 2u);
    var level: vec2f;
    var upright: vec2f;
    var j: vec3<bool>;
    if (half == 0u) {
        level = at + vec2f(part(c.a, 0u), 0.0);
        upright = at + vec2f(1.0, part(c.b, 1u));
        j = vec3<bool>(jumps(c.a, 0u), jumps(c.b, 1u), jumps(c.a, 2u));
    } else {
        level = at + vec2f(part(c.d, 0u), 1.0);
        upright = at + vec2f(0.0, part(c.a, 1u));
        j = vec3<bool>(jumps(c.d, 0u), jumps(c.a, 1u), jumps(c.a, 2u));
    }
    // the corner that is alone on its side
    if (a == z) {
        if (j.x || j.y) { return none; }
        return Bit(vec2u(0u, 1u), level, upright, m);
    }
    // between the corner of `level` and across, or that of `upright` and across
    if ((m == z) == (half == 0u)) {
        if (j.x || j.z) { return none; }
        return Bit(vec2u(0u, 2u), level, across, select(!z, !a, half == 0u));
    }
    if (j.y || j.z) { return none; }
    return Bit(vec2u(1u, 2u), upright, across, select(a, z, half == 0u));
}

// ---------------------------------------------------------------- how far along the line
// Dashes are counted from left to right, on each part of a line up to where it turns back. Whether a bit goes left or right it says itself, but
// one straight up goes on as those before it do (`ways`). Then each leads to the one on its left (`links`), and every time that is followed the
// way is so many times as long.

struct Links {
    @location(0) both: vec4u,
}
const NOWHERE = 0u;
// beside a name: the left end of the bit itself is p
const FROM_P = 0x80000000u;
fn name(p: vec2i, half: u32) -> u32 {
    return 1u | (half << 1u) | (u32(p.x) << 2u) | (u32(p.y) << 15u);
}
fn spot(name: u32) -> vec2i {
    return vec2i(i32((name >> 2u) & 8191u), i32((name >> 15u) & 8191u));
}
// the part of a bit that is in sight: from, to; to < from: none
fn sighted(p: vec2f, q: vec2f) -> vec2f {
    let d = q - p;
    var s = vec2f(0.0, 1.0);
    for (var k = 0; k < 2; k++) {
        if (d[k] == 0.0) {
            if (p[k] < area.sight[k] || p[k] > area.sight[k + 2]) { return vec2f(1.0, 0.0); }
        } else {
            let a = (area.sight[k] - p[k]) / d[k];
            let b = (area.sight[k + 2] - p[k]) / d[k];
            s = vec2f(max(s.x, min(a, b)), min(s.y, max(a, b)));
        }
    }
    return s;
}
// beside a side of a bit lies another one
fn beside(p: vec2i, half: u32, side: u32) -> vec2i {
    if (side == 0u) { return p + vec2i(0, select(1, -1, half == 0u)); }
    if (side == 1u) { return p + vec2i(select(-1, 1, half == 0u), 0); }
    return p;
}
fn way(p: vec2i, half: u32) -> vec2u {
    let at = vec2f(p);
    let b = bit(cell(p), at, half);
    if (b.sides.x == 3u) { return vec2u(NOWHERE, 0u); }
    let d = select(b.p - b.q, b.q - b.p, b.forward);
    if (abs(d.x) > 0.009) { return vec2u(NOWHERE, select(LEFT, RIGHT, d.x > 0.0)); }
    let other = beside(p, half, select(b.sides.y, b.sides.x, b.forward));
    let o = bit(cell(other), vec2f(other), 1u - half);
    // it begins straight up: either is right
    let own = select(UP | LEFT, UP | RIGHT, d.y <= 0.0);
    return vec2u(select(name(other, 1u - half), NOWHERE, o.sides.x == 3u), own);
}
@fragment
fn ways(@builtin(position) p: vec4f) -> Links {
    let c = vec2i(p.xy);
    // there is no line in most pixels: they stay empty
    if (!bordered(textureLoad(first, c, 0).x)) { discard; }
    return Links(vec4u(way(c, 0u), way(c, 1u)));
}
const LEFT = 1u;
const RIGHT = 2u;
const UP = 4u;
fn known_way(begin: vec2u) -> vec2u {
    var now = begin;
    for (var k = 0; k < 63 && now.x != NOWHERE; k++) {
        let t = textureLoad(second, spot(now.x), 0);
        now = select(t.zw, t.xy, (now.x & 2u) == 0u);
    }
    return now;
}
@fragment
fn follow_ways(@builtin(position) p: vec4f) -> Links {
    if (!bordered(textureLoad(first, vec2i(p.xy), 0).x)) { discard; }
    let t = textureLoad(second, vec2i(p.xy), 0);
    if ((t.x | t.z) == NOWHERE) { return Links(t); }
    return Links(vec4u(known_way(t.xy), known_way(t.zw)));
}
fn goes_right(p: vec2i, half: u32) -> bool {
    let t = textureLoad(second, p, 0);
    return (select(t.w, t.y, half == 0u) & RIGHT) != 0u;
}
fn link(p: vec2i, half: u32) -> vec2u {
    let at = vec2f(p);
    let b = bit(cell(p), at, half);
    if (b.sides.x == 3u) { return vec2u(NOWHERE, 0u); }
    let rightwards = goes_right(p, half);
    let from_p = b.forward == rightwards;
    let own = select(0u, FROM_P, from_p);
    let left = select(b.q, b.p, from_p);
    let right = select(b.p, b.q, from_p);
    let s = sighted(left, right);
    if (s.x > 0.0) {
        // it begins in here
        return vec2u(own, bitcast<u32>(-s.x * length(right - left)));
    }
    let other = beside(p, half, select(b.sides.y, b.sides.x, from_p));
    let o = bit(cell(other), vec2f(other), 1u - half);
    // where the line turns back both begin
    if (o.sides.x == 3u || goes_right(other, 1u - half) != rightwards) { return vec2u(own, 0u); }
    let r = sighted(o.p, o.q);
    if (r.y < r.x) { return vec2u(own, 0u); }
    return vec2u(own | name(other, 1u - half), bitcast<u32>(length(o.p - o.q)));
}
// `second` holds the ways
@fragment
fn links(@builtin(position) p: vec4f) -> Links {
    let c = vec2i(p.xy);
    if (!bordered(textureLoad(first, c, 0).x)) { discard; }
    return Links(vec4u(link(c, 0u), link(c, 1u)));
}
fn further(begin: vec2u) -> vec2u {
    var now = begin.x & ~FROM_P;
    var far = bitcast<f32>(begin.y);
    for (var k = 0; k < 21 && now != NOWHERE; k++) {
        let t = textureLoad(second, spot(now), 0);
        let n = select(t.zw, t.xy, (now & 2u) == 0u);
        far += bitcast<f32>(n.y);
        now = n.x & ~FROM_P;
    }
    return vec2u(now | (begin.x & FROM_P), bitcast<u32>(far));
}
@fragment
fn follow(@builtin(position) p: vec4f) -> Links {
    if (!bordered(textureLoad(first, vec2i(p.xy), 0).x)) { discard; }
    let t = textureLoad(second, vec2i(p.xy), 0);
    if (((t.x | t.z) & ~FROM_P) == NOWHERE) { return Links(t); }
    return Links(vec4u(further(t.xy), further(t.zw)));
}

// ---------------------------------------------------------------- in how many of 8 by 8 pixels there is a line, and how many specks begin there

fn filled(p: vec2i) -> bool {
    return (textureLoad(first, clamp(p, vec2i(0), area.cells - 1), 0).x & 3u) == 0u;
}
// the left upper corner of something, filled or not, that is up to three pixels wide and high
fn speck(p: vec2i) -> bool {
    let own = filled(p);
    if (filled(p - vec2i(1, 0)) == own || filled(p - vec2i(0, 1)) == own) { return false; }
    return (filled(p + vec2i(1, 0)) != own || filled(p + vec2i(2, 0)) != own || filled(p + vec2i(3, 0)) != own)
        && (filled(p + vec2i(0, 1)) != own || filled(p + vec2i(0, 2)) != own || filled(p + vec2i(0, 3)) != own);
}
@fragment
fn somewhere(@builtin(position) p: vec4f) -> @location(0) u32 {
    let begin = vec2i(p.xy) * 8;
    var many = 0u;
    var specks = 0u;
    for (var y = 0; y < 8; y++) {
        for (var x = 0; x < 8; x++) {
            let p = begin + vec2i(x, y);
            if (any(p >= area.cells - 1)) { continue; }
            if (bordered(textureLoad(first, p, 0).x)) { many++; }
            if (speck(p)) { specks++; }
        }
    }
    return min(many, 63u) | (min(specks, 3u) << 6u);
}
// 1 where the value changes sides from pixel to pixel, as in gcd(x, y) < 2 from far away: lines as wide as they are would hide everything there.
// A small dot by itself keeps its line.
// One line through 8 by 8 pixels meets up to 15 of them, two that cross up to 23.
fn dense(p: vec2f) -> f32 {
    let g = p / 8.0 - 0.5;
    let corner = floor(g);
    let part = g - corner;
    let last = vec2i(textureDimensions(third)) - 1;
    var n = vec2f(0.0);
    for (var k = 0; k < 4; k++) {
        let o = vec2i(k & 1, k >> 1u);
        let share = select(1.0 - part, part, vec2<bool>(o.x == 1, o.y == 1));
        let t = textureLoad(third, clamp(vec2i(corner) + o, vec2i(0), last), 0).x;
        n += share.x * share.y * vec2f(f32(t & 63u), f32(t >> 6u));
    }
    let own = max(smoothstep(24.0, 36.0, n.x), smoothstep(1.0, 2.0, n.y));
    if (own >= 1.0) { return own; }
    // a quiet place in the middle of such a pattern belongs to it
    var all = 0.0;
    var many = 0.0;
    for (var k = 0; k < 16; k++) {
        let o = vec2i(k & 3, k >> 2u) - 1;
        let far = max(2.0 - abs(vec2f(o) - part), vec2f(0.0));
        let at = vec2i(corner) + o;
        if (any(at < vec2i(0)) || any(at > last)) { continue; }
        let t = textureLoad(third, at, 0).x;
        many += far.x * far.y;
        if ((t & 63u) >= 30u || (t >> 6u) >= 2u) { all += far.x * far.y; }
    }
    return max(own, smoothstep(0.45, 0.7, all / max(many, 1e-6)));
}

// ---------------------------------------------------------------- the picture

// from a place to a piece of a line
fn off(r: vec2f, p: vec2f, q: vec2f) -> f32 {
    let d = q - p;
    let t = clamp(dot(r - p, d) / max(dot(d, d), 1e-12), 0.0, 1.0);
    return length(r - p - d * t);
}
fn inside(p: vec2f) -> bool {
    let at = floor(p);
    let c = cell(vec2i(at));
    if (!c.whole) { return false; }
    let r = p - at;
    let half = select(1u, 0u, r.x > r.y);
    let a = (c.a & 1u) == 0u;
    let z = (c.c & 1u) == 0u;
    let m = select((c.d & 1u) == 0u, (c.b & 1u) == 0u, half == 0u);
    if (a == z && a == m) { return a; }
    let across = vec2f(part(c.a, 2u));
    let level = select(vec2f(part(c.d, 0u), 1.0), vec2f(part(c.a, 0u), 0.0), half == 0u);
    let upright = select(vec2f(0.0, part(c.a, 1u)), vec2f(1.0, part(c.b, 1u)), half == 0u);
    // two crossings, and the corner that they cut off
    var s = level;
    var t = upright;
    var alone = select(vec2f(0.0, 1.0), vec2f(1.0, 0.0), half == 0u);
    var above = m;
    if (a != z) {
        t = across;
        if ((m == z) == (half == 0u)) {
            s = level;
        } else {
            s = upright;
        }
        if (m == z) { alone = vec2f(0.0); above = a; } else { alone = vec2f(1.0); above = z; }
    }
    let d = t - s;
    let side = d.x * (r.y - s.y) - d.y * (r.x - s.x);
    let same = d.x * (alone.y - s.y) - d.y * (alone.x - s.x);
    return select(!above, above, side * same > 0.0);
}

// A finished picture once more: moved by whole pixels (mode 0), or, until the next one is ready, to wherever the paper is now. `offset` is where the
// graph begins on it, and `dash` how many of its pixels one of the screen is.
@group(0) @binding(5) var finished: texture_2d<f32>;
fn there(p: vec2i) -> vec4f {
    // a little beyond its edge that goes on, until there is more
    return textureLoad(finished, clamp(p, vec2i(0), vec2i(textureDimensions(finished)) - 1), 0);
}
@fragment
fn again(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let p = (position.xy - vec2f(area.odd.w, 0.0)) * area.dash + area.offset;
    if (area.mode == 0) { return there(vec2i(floor(p))); }
    let corner = floor(p - 0.5);
    let part = p - 0.5 - corner;
    let c = vec2i(corner);
    return mix(mix(there(c), there(c + vec2i(1, 0)), part.x), mix(there(c + vec2i(0, 1)), there(c + vec2i(1, 1)), part.x), part.y);
}

@fragment
fn picture(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let p = (position.xy - vec2f(area.odd.w, 0.0)) / area.scale + area.offset;
    var color = vec4f(0.0);
    let reach = area.width / 2.0 + 0.5 / area.scale;
    let low = vec2i(floor((p - reach - 1.0) / 8.0));
    let high = vec2i(floor((p + reach + 1.0) / 8.0));
    var near = false;
    for (var y = max(low.y, 0); y <= high.y; y++) {
        for (var x = max(low.x, 0); x <= high.x; x++) {
            near = near || textureLoad(third, vec2i(x, y), 0).x != 0u;
        }
    }
    var noise = 0.0;
    // (without a filled area nothing would be left)
    if (near && area.fill.a > 0.0) { noise = dense(p); }
    if (area.fill.a > 0.0) {
        if (near) {
            // the places in a pixel at which the card looks for the edges of triangles
            var all = 0.0;
            for (var k = 0; k < 4; k++) {
                let o = vec2f(vec2i((0x3715 >> (12u - u32(k) * 4u)) & 15, (0x1357 >> (12u - u32(k) * 4u)) & 15)) / 8.0;
                all += select(0.0, 0.25, inside(p + (o - 0.5) / area.scale));
            }
            if (noise > 0.0) {
                let c = cell(vec2i(floor(p)));
                all = mix(all, select(0.0, 1.0, c.whole && (c.a & 1u) == 0u), noise);
            }
            color = area.fill * all;
        } else if (inside(p)) {
            color = area.fill;
        }
    }
    if (near && noise < 1.0 && area.line.a > 0.0 && area.width > 0.0) {
        // so that a level solid line one pixel wide fills a row of them
        let solid = area.dash.x == 0.0;
        let q = p - select(0.0, 0.5, solid && area.width == 1.0);
        var least = 1e6;
        let begin = vec2i(floor(q - reach));
        let to = vec2i(floor(q + reach));
        for (var y = begin.y; y <= to.y; y++) {
            for (var x = begin.x; x <= to.x; x++) {
                let at = vec2i(x, y);
                let c = cell(at);
                if (!bordered(c.a)) { continue; }
                for (var half = 0u; half < 2u; half++) {
                    let b = bit(c, vec2f(at), half);
                    if (b.sides.x == 3u) { continue; }
                    if (solid) {
                        least = min(least, off(q, b.p, b.q));
                        continue;
                    }
                    let l = textureLoad(second, at, 0);
                    let from_p = (select(l.z, l.x, half == 0u) & FROM_P) != 0u;
                    let left = select(b.q, b.p, from_p);
                    let right = select(b.p, b.q, from_p);
                    let s = sighted(left, right);
                    if (s.y < s.x) { continue; }
                    let start = bitcast<f32>(select(l.w, l.y, half == 0u));
                    let long = length(right - left);
                    let every = area.dash.x + area.dash.y;
                    let nth = max(floor(start / every), 0.0);
                    // it may end one dash and begin the next
                    for (var k = 0.0; k < 2.0; k += 1.0) {
                        let on = max(start + s.x * long, (nth + k) * every);
                        let end = min(start + s.y * long, (nth + k) * every + area.dash.x);
                        if (end >= on) {
                            let d = (right - left) / max(long, 1e-9);
                            least = min(least, off(q, left + d * (on - start), left + d * (end - start)));
                        }
                    }
                }
            }
        }
        // as the lines of shapes: fainter instead of thinner than a pixel, and it fades out over one
        let wide = area.width * area.scale;
        let c = area.line * clamp(max(wide, 1.0) / 2.0 + 0.5 - least * area.scale, 0.0, 1.0) * min(wide, 1.0) * (1.0 - noise);
        color = c + color * (1.0 - c.a);
    }
    if (area.odd.z > 0.0) {
        color = vec4f(color.a - color.rgb, color.a);
    }
    return color;
}
