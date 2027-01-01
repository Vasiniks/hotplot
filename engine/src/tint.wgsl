// Behind solid.wgsl, the functions of formula.wgsl and three formulas: a surface whose colour hangs on the place.
struct Area {
    // where the numbers of the formula begin that is worked out
    base: i32,
    // the third variable
    element: f32,
    odd: vec4f,
    // only for numbers of two parts: x: where the second parts begin; line.w: nothing, which a compiler can't know
    fill: vec4f,
    line: vec4f,
}
var<private> area: Area;
// where the pixel is in the box: with all its bits, also where the numbers beside the axes have too few
var<private> here_now: vec3f;
// the three parts of the colour, if they are worked out together
var<private> three_now: vec3f;
@group(1) @binding(0) var numbers: texture_2d<f32>;
fn number(k: i32) -> f32 {
    return textureLoad(numbers, vec2i(k & 1023, k >> 10u), 0).x;
}
fn undefined(x: f32) -> bool {
    return (bitcast<u32>(x) & 0x7fffffffu) > 0x7f800000u;
}

fn in_steps(x: f32) -> f32 {
    return select(12.92 * x, 1.055 * pow(max(x, 0.0), 1.0 / 2.4) - 0.055, x > 0.0031308);
}
fn from_hue(c: vec3f) -> vec3f {
    let s = clamp(c.y, 0.0, 1.0);
    let v = clamp(c.z, 0.0, 1.0);
    let h = c.x / 60.0;
    let k = vec3f(5.0, 3.0, 1.0) + (h - 6.0 * floor(h / 6.0));
    let m = k - 6.0 * floor(k / 6.0);
    return v - v * s * clamp(min(m, 4.0 - m), vec3f(0.0), vec3f(1.0));
}
// the same as in colour.rs
fn cubed(x: f32) -> f32 { return x * x * x; }
fn cube_root(x: f32) -> f32 { return sign(x) * pow(abs(x), 1.0 / 3.0); }
fn lab_to_light(c: vec3f) -> vec3f {
    let l = cubed(c.x + 0.3963377774 * c.y + 0.2158037573 * c.z);
    let m = cubed(c.x - 0.1055613458 * c.y - 0.0638541728 * c.z);
    let s = cubed(c.x - 0.0894841775 * c.y - 1.2914855480 * c.z);
    return vec3f(4.0767416361 * l - 3.3077115393 * m + 0.2309699032 * s, -1.2684379733 * l + 2.6097573493 * m - 0.3413193760 * s, -0.0041960761 * l - 0.7034186179 * m + 1.7076146941 * s);
}
fn light_to_lab(c: vec3f) -> vec3f {
    let l = cube_root(0.4122214695 * c.x + 0.5363325373 * c.y + 0.0514459933 * c.z);
    let m = cube_root(0.2119034958 * c.x + 0.6806995506 * c.y + 0.1073969535 * c.z);
    let s = cube_root(0.0883024592 * c.x + 0.2817188391 * c.y + 0.6299787017 * c.z);
    return vec3f(0.2104542683 * l + 0.7936177747 * m - 0.0040720430 * s, 1.9779985324 * l - 2.4285922420 * m + 0.4505937096 * s, 0.0259040425 * l + 0.7827717125 * m - 0.8086757549 * s);
}
fn is_inside(c: vec3f) -> bool {
    return all(c >= vec3f(-0.000001)) && all(c <= vec3f(1.000001));
}
fn stepped(c: vec3f) -> vec3f {
    return vec3f(in_steps(c.x), in_steps(c.y), in_steps(c.z));
}
fn from_lab(c: vec3f) -> vec3f {
    let light = lab_to_light(c);
    if (c.x >= 1.0 && !is_inside(light)) { return vec3f(1.0); }
    if (c.x <= 0.0) { return vec3f(0.0); }
    if (is_inside(light)) { return stepped(light); }
    let far = length(c.yz);
    var least = 0.0;
    var most = far;
    var first = true;
    var k = 1.0;
    for (var i = 0; i < 24 && most - least > 0.0001; i++) {
        let m = (least + most) / 2.0;
        k = m / far;
        let now = vec3f(c.x, c.yz * k);
        let shown = lab_to_light(now);
        if (first && is_inside(shown)) {
            least = m;
        } else if (distance(now, light_to_lab(clamp(shown, vec3f(0.0), vec3f(1.0)))) < 0.02) {
            first = false;
            least = m;
        } else {
            most = m;
        }
    }
    return stepped(clamp(lab_to_light(vec3f(c.x, c.yz * k)), vec3f(0.0), vec3f(1.0)));
}
fn most_saturation(a: f32, b: f32) -> f32 {
    var k = array<f32, 5>(1.35733652, -0.00915799, -1.15130210, -0.50559606, 0.00692167);
    var w = vec3f(-0.0041960863, -0.7034186147, 1.7076147010);
    if (-1.88170328 * a - 0.80936493 * b > 1.0) {
        k = array<f32, 5>(1.19086277, 1.76576728, 0.59662641, 0.75515197, 0.56771245);
        w = vec3f(4.0767416621, -3.3077115913, 0.2309699292);
    } else if (1.81444104 * a - 1.19445276 * b > 1.0) {
        k = array<f32, 5>(0.73956515, -0.45954404, 0.08285427, 0.12541070, 0.14503204);
        w = vec3f(-1.2684380046, 2.6097574011, -0.3413193965);
    }
    let s = k[0] + k[1] * a + k[2] * b + k[3] * a * a + k[4] * a * b;
    let c = vec3f(0.3963377774 * a + 0.2158037573 * b, -0.1055613458 * a - 0.0638541728 * b, -0.0894841775 * a - 1.2914855480 * b);
    let x = 1.0 + s * c;
    let f = dot(w, x * x * x);
    let f1 = dot(w, 3.0 * c * x * x);
    let f2 = dot(w, 6.0 * c * c * x);
    return s - f * f1 / (f1 * f1 - 0.5 * f * f2);
}
fn toe_back(x: f32) -> f32 {
    return (x * x + 0.206 * x) / (1.1708737864 * (x + 0.03));
}
fn from_ok_hue(c: vec3f) -> vec3f {
    let s = clamp(c.y, 0.0, 1.0);
    let v = clamp(c.z, 0.0, 1.0);
    if (v == 0.0) { return vec3f(0.0); }
    let a = cosine_deg(c.x);
    let b = sine_deg(c.x);
    let cusp = most_saturation(a, b);
    let top = lab_to_light(vec3f(1.0, cusp * a, cusp * b));
    let l_cusp = pow(1.0 / max(top.x, max(top.y, top.z)), 1.0 / 3.0);
    let t_max = l_cusp * cusp / (1.0 - l_cusp);
    let down = 0.5 + t_max - t_max * (1.0 - 0.5 / cusp) * s;
    let lv = 1.0 - s * 0.5 / down;
    let cv = s * t_max * 0.5 / down;
    let l = toe_back(v * lv);
    let far = v * cv * l / max(v * lv, 1e-9);
    let end = lab_to_light(vec3f(toe_back(lv), a * cv * toe_back(lv) / lv, b * cv * toe_back(lv) / lv));
    let scale = pow(1.0 / max(max(end.x, end.y), max(end.z, 0.0)), 1.0 / 3.0);
    return stepped(clamp(lab_to_light(vec3f(l * scale, far * scale * a, far * scale * b)), vec3f(0.0), vec3f(1.0)));
}

@fragment
fn tinted(c: Corner) -> @location(0) vec4f {
    let turns = turning(c);
    area.odd = eye.odd;
    here_now = c.here;
    let v0 = colour(c.spot.x, c.spot.y, c.spot.z);
    // what has no colour isn't there
    if (beyond(c) || undefined(v0.x) || undefined(v0.y) || undefined(v0.z)) {
        discard;
    }
    let v = clamp(v0, vec3f(-1e30), vec3f(1e30));
    // (`shown` stands behind the formula: only what this kind of colour needs, a driver reads the rest for seconds)
    return lit(c, clamp(shown(v), vec3f(0.0), vec3f(1.0)), turns);
}
