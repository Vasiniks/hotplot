// The 3D calculator: everything stands in a box whose sides go from -1 to 1, whatever the axes count.
struct Eye {
    // in the box: to the right of the screen, up, and towards the viewer; right.w, up.w: how much of the screen a length of 1 takes
    right: vec4f,
    up: vec4f,
    // near.w: one over the distance of the eye, 0 for one that is infinitely far away
    near: vec4f,
    // depths: from here to there the buffer can tell them apart; z: with light; w: how many pixels a length of 1 takes
    range: vec4f,
    // what the box shows: from, and how much; low.w: the box is shown, and cuts
    low: vec4f,
    wide: vec4f,
    // undefined, infinite
    odd: vec4f,
}
@group(0) @binding(0) var<uniform> eye: Eye;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var how: sampler;

struct Corner {
    @builtin(position) at: vec4f,
    // as the camera sees it
    // (where the middle of a pixel lies beside a shape, one that was carried on past its edge would look away)
    @location(0) @interpolate(perspective, centroid) normal: vec3f,
    @location(1) @interpolate(perspective, centroid) place: vec3f,
    // opacity: 1 with light, 0 as it is
    @location(2) color: vec4f,
    // where it is in the box, and what its colour is worked out from: x, y and z, or u and v
    @location(3) @interpolate(perspective, centroid) here: vec3f,
    @location(4) @interpolate(perspective, centroid) spot: vec3f,
}

fn seen(p: vec3f) -> vec3f {
    return vec3f(dot(eye.right.xyz, p), dot(eye.up.xyz, p), dot(eye.near.xyz, p));
}
fn on_screen(v: vec3f) -> vec4f {
    let w = 1.0 - v.z * eye.near.w;
    return vec4f(v.x * eye.right.w, v.y * eye.up.w, (eye.range.x - v.z) * eye.range.y, w);
}
fn corner_of(p: vec3f, normal: vec3f, color: vec4f) -> Corner {
    let v = seen(p);
    return Corner(on_screen(v), seen(normal), v, color, p, eye.low.xyz + (p + 1.0) / 2.0 * eye.wide.xyz);
}

@vertex
fn sheet(@location(0) at: vec3f, @location(1) normal: vec3f, @location(2) color: vec4f) -> Corner {
    return corner_of(at, normal, color);
}
@vertex
fn named(@location(0) at: vec3f, @location(1) normal: vec3f, @location(2) color: vec4f, @location(3) spot: vec3f) -> Corner {
    var c = corner_of(at, normal, color);
    c.spot = spot;
    return c;
}
@vertex
fn ball(@location(0) unit: vec3f, @location(1) center: vec3f, @location(2) size: vec3f, @location(3) color: vec4f) -> Corner {
    return corner_of(center + unit * size, unit / max(size, vec3f(1e-9)), color);
}
// part.xy: round the rod; part.z: from its beginning (0) to its end (1); part.w: 0 its side, -1 and 1 the discs that close it
@vertex
fn rod(@location(0) part: vec4f, @location(1) from_here: vec3f, @location(2) to_there: vec3f, @location(3) radii: vec2f, @location(4) color: vec4f) -> Corner {
    let way = to_there - from_here;
    let long = max(length(way), 1e-9);
    let along = way / long;
    let aside = normalize(cross(along, select(vec3f(0.0, 0.0, 1.0), vec3f(1.0, 0.0, 0.0), abs(along.z) > 0.9)));
    let out = aside * part.x + cross(along, aside) * part.y;
    let p = from_here + way * part.z + out * mix(radii.x, radii.y, part.z);
    let side = out * long + along * (radii.x - radii.y);
    return corner_of(p, select(along * part.w, side, part.w == 0.0), color);
}

fn linear(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}
fn as_shown(c: vec3f) -> vec3f {
    let v = clamp(c, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(v, vec3f(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3f(0.0031308));
}
// Measured on balls of several colours: a rough plastic under two lamps that go along with the viewer, and a little light from everywhere.
const ROUGH: f32 = 0.4;
const LAMP: f32 = 2.8159;
const AROUND: f32 = 0.05;
fn lamp(n: vec3f, v: vec3f, l: vec3f, color: vec3f, rough: f32) -> vec3f {
    let nl = dot(n, l);
    if (nl <= 0.0) {
        return vec3f(0.0);
    }
    let h = normalize(l + v);
    let nv = max(dot(n, v), 1e-4);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let a = rough * rough * rough * rough;
    // how many of the small faces look the right way, how many are hidden by others, and how much each of them throws back
    let q = nh * nh * (a - 1.0) + 1.0;
    let faces = a / (3.14159265 * q * q);
    let hidden = 0.5 / (nl * sqrt(a + (1.0 - a) * nv * nv) + nv * sqrt(a + (1.0 - a) * nl * nl));
    let back = 0.04 + 0.96 * pow(1.0 - vh, 5.0);
    return LAMP * nl * (color / 3.14159265 + faces * hidden * back);
}
// what turns a lot within a pixel, like a thin line, shines less but over more of it (measured on thin and thick ones)
fn turning(c: Corner) -> f32 {
    let n = normalize(c.normal);
    let turns = max(abs(dpdx(n)), abs(dpdy(n)));
    return max(turns.x, max(turns.y, turns.z));
}
// nothing with light on it is seen outside of the box, if that is shown
fn beyond(c: Corner) -> bool {
    return c.color.a > 0.5 && eye.low.w > 0.5 && any(abs(c.here) > vec3f(1.0001));
}
fn lit(c: Corner, own: vec3f, turns: f32) -> vec4f {
    if (c.color.a < 0.5 || eye.range.z < 0.5) {
        return vec4f(own, 1.0);
    }
    var n = normalize(c.normal);
    var v = vec3f(0.0, 0.0, 1.0);
    if (eye.near.w > 0.0) {
        v = normalize(vec3f(-c.place.xy, 1.0 / eye.near.w - c.place.z));
    }
    // both sides of a sheet look the same
    if (dot(n, v) < 0.0) {
        n = -n;
    }
    let rough = min(ROUGH + turns, 1.0);
    let color = linear(own);
    let light = color * AROUND + lamp(n, v, vec3f(-0.57735027, 0.57735027, 0.57735027), color, rough) + lamp(n, v, vec3f(0.70710678, 0.0, 0.70710678), color, rough);
    return vec4f(as_shown(light), 1.0);
}
@fragment
fn pixel(c: Corner) -> @location(0) vec4f {
    let turns = turning(c);
    if (beyond(c)) {
        discard;
    }
    return lit(c, c.color.rgb, turns);
}

// ---------------------------------------------------------------- the xy plane and what is written

struct Page {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
}
@vertex
fn page(@location(0) at: vec3f, @location(1) uv: vec2f, @location(2) color: vec4f) -> Page {
    return Page(on_screen(seen(at)), uv, color);
}
// a colour with the opacity multiplied in, or a picture
@fragment
fn painted(p: Page) -> @location(0) vec4f {
    return p.color;
}
// words: the page mixes ink and paper as light does, which makes thin strokes paler
@fragment
fn inked(p: Page) -> @location(0) vec4f {
    let c = textureSample(picture, how, p.uv);
    if (c.a < 0.004) {
        discard;
    }
    return vec4f(as_shown(c.rgb / c.a) * c.a, c.a);
}
// The grid. A pixel belongs to the line that covers more of it; a line reaches as far on every screen, in its pixels (measured).
const REACH: f32 = 1.8;
@fragment
fn ruled(p: Page) -> @location(0) vec4f {
    let line = round(p.uv);
    // how far that is along the other lines, not straight across: slanted ones are finer
    let x = dpdx(p.uv);
    let y = dpdy(p.uv);
    let far = abs(p.uv - line) * sqrt(x.yx * x.yx + y.yx * y.yx) / max(abs(x.x * y.y - x.y * y.x), 1e-12);
    let covered = min(pow(max(1.0 - far / REACH, vec2f(0.0)), vec2f(1.6)), vec2f(p.color.z));
    let strong = abs(line - p.color.xy * round(line / p.color.xy)) < vec2f(0.5);
    let ink = covered * select(vec2f(0.5), vec2f(1.0), strong);
    let light = 1.0 - select(ink.y, ink.x, covered.x > covered.y);
    return vec4f(0.0, 0.0, 0.0, 1.0 - as_shown(vec3f(light)).x);
}

// ---------------------------------------------------------------- all of it on the graph

struct Whole {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
}
@vertex
fn whole(@builtin(vertex_index) i: u32) -> Whole {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Whole(vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), p);
}
@fragment
fn laid(w: Whole) -> @location(0) vec4f {
    let c = textureSample(picture, how, w.uv);
    // opposite colours are asked for with the one uniform there is
    return select(c, vec4f(c.a - c.rgb, c.a), eye.range.w < 0.0);
}
