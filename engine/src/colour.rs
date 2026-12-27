//! Colours by hue, saturation and brightness as the eye sees them: Oklab and what is built on it, by Björn Ottosson
//! (https://bottosson.github.io/posts/oklab/, /colorpicker/). Colours outside the screen's range are brought in the way CSS Color 4 does.

fn cube(x: f64) -> f64 {
    x * x * x
}
fn to_linear(l: f64, a: f64, b: f64) -> [f64; 3] {
    let l_ = cube(l + 0.3963377773761749 * a + 0.2158037573099136 * b);
    let m = cube(l - 0.1055613458156586 * a - 0.0638541728258133 * b);
    let s = cube(l - 0.0894841775298119 * a - 1.2914855480194092 * b);
    [4.076741636075958 * l_ - 3.307711539258063 * m + 0.2309699031821043 * s, -1.2684379732850315 * l_ + 2.609757349287688 * m - 0.341319376002657 * s, -0.0041960761386756 * l_ - 0.7034186179359362 * m + 1.7076146940746117 * s]
}
fn from_linear(c: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = c;
    let l = (0.412221469470763 * r + 0.5363325372617348 * g + 0.0514459932675022 * b).cbrt();
    let m = (0.2119034958178252 * r + 0.6806995506452344 * g + 0.1073969535369406 * b).cbrt();
    let s = (0.0883024591900564 * r + 0.2817188391361215 * g + 0.6299787016738222 * b).cbrt();
    [0.210454268309314 * l + 0.7936177747023054 * m - 0.0040720430116193 * s, 1.9779985324311684 * l - 2.4285922420485799 * m + 0.450593709617411 * s, 0.0259040424655478 * l + 0.7827717124575296 * m - 0.8086757549230774 * s]
}
fn to_screen(c: [f64; 3]) -> [f64; 3] {
    c.map(|x| 255.0 * if x.abs() > 0.0031308 { x.signum() * (1.055 * x.abs().powf(1.0 / 2.4) - 0.055) } else { 12.92 * x })
}

/// l from 0 to 1
pub fn oklab(l: f64, a: f64, b: f64) -> [f64; 3] {
    if (l + a + b).is_nan() {
        return [f64::NAN; 3];
    }
    let inside = |c: [f64; 3]| c.iter().all(|x| (0.0..=1.0).contains(x));
    let cut = |c: [f64; 3]| c.map(|x| x.clamp(0.0, 1.0));
    let off = |k: f64| {
        let [l2, a2, b2] = from_linear(cut(to_linear(l, a * k, b * k)));
        ((l - l2).powi(2) + (a * k - a2).powi(2) + (b * k - b2).powi(2)).sqrt()
    };
    let c = to_linear(l, a, b);
    if l >= 1.0 && !inside(c) {
        return [255.0; 3];
    }
    if l <= 0.0 {
        return [0.0; 3];
    }
    if inside(c) {
        return to_screen(c);
    }
    let chroma = a.hypot(b);
    let (mut least, mut most, mut least_inside) = (0.0, chroma, true);
    let mut k = 1.0;
    while most - least > 0.0001 {
        let m = (least + most) / 2.0;
        k = m / chroma;
        if least_inside && inside(to_linear(l, a * k, b * k)) {
            least = m;
            continue;
        }
        if off(k) < 0.02 {
            least_inside = false;
            least = m;
        } else {
            most = m;
        }
    }
    to_screen(cut(to_linear(l, a * k, b * k)))
}


/// The largest saturation (chroma / lightness) the screen has at a hue. With the shorter constants of the first publication: Desmos has these
/// here, so that some of the strongest colours fall just outside the range and are brought in.
fn most_saturation(a: f64, b: f64) -> f64 {
    let ([k0, k1, k2, k3, k4], w) = if -1.88170328 * a - 0.80936493 * b > 1.0 {
        ([1.19086277, 1.76576728, 0.59662641, 0.75515197, 0.56771245], [4.0767416621, -3.3077115913, 0.2309699292])
    } else if 1.81444104 * a - 1.19445276 * b > 1.0 {
        ([0.73956515, -0.45954404, 0.08285427, 0.12541070, 0.14503204], [-1.2684380046, 2.6097574011, -0.3413193965])
    } else {
        ([1.35733652, -0.00915799, -1.15130210, -0.50559606, 0.00692167], [-0.0041960863, -0.7034186147, 1.7076147010])
    };
    let s = k0 + k1 * a + k2 * b + k3 * a * a + k4 * a * b;
    let k = [0.3963377774 * a + 0.2158037573 * b, -0.1055613458 * a - 0.0638541728 * b, -0.0894841775 * a - 1.2914855480 * b];
    let (mut f, mut f1, mut f2) = (0.0, 0.0, 0.0);
    for i in 0..3 {
        let x = 1.0 + s * k[i];
        f += w[i] * x * x * x;
        f1 += w[i] * 3.0 * k[i] * x * x;
        f2 += w[i] * 6.0 * k[i] * k[i] * x;
    }
    s - f * f1 / (f1 * f1 - 0.5 * f * f2)
}
const K1: f64 = 0.206;
const K2: f64 = 0.03;
const K3: f64 = (1.0 + K1) / (1.0 + K2);
fn toe_back(x: f64) -> f64 {
    (x * x + K1 * x) / (K3 * (x + K2))
}

/// hue in degrees, saturation and brightness from 0 to 1
pub fn okhsv(hue: f64, s: f64, v: f64) -> [f64; 3] {
    if (hue + s + v).is_nan() {
        return [f64::NAN; 3];
    }
    let (s, v) = (s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    if v == 0.0 {
        return [0.0; 3];
    }
    let (b, a) = hue.to_radians().sin_cos();
    let s_cusp = most_saturation(a, b);
    let l_cusp = (1.0 / to_linear(1.0, s_cusp * a, s_cusp * b).into_iter().fold(f64::MIN, f64::max)).cbrt();
    let (s_max, t_max) = (s_cusp, l_cusp * s_cusp / (1.0 - l_cusp));
    let k = 1.0 - 0.5 / s_max;
    let down = 0.5 + t_max - t_max * k * s;
    let (lv, cv) = (1.0 - s * 0.5 / down, s * t_max * 0.5 / down);
    let (mut l, mut c) = (v * lv, v * cv);
    let (lvt, cvt) = (toe_back(lv), cv * toe_back(lv) / lv);
    let new = toe_back(l);
    c *= new / l;
    l = new;
    let most = to_linear(lvt, a * cvt, b * cvt).into_iter().fold(0.0, f64::max);
    let scale = (1.0 / most).cbrt();
    l *= scale;
    c *= scale;
    let c1 = to_linear(l, c * a, c * b);
    // brightest colours stand exactly at the edge: there the last digit decides in Desmos whether it is brought in (half a step of one colour)
    if c1.iter().all(|x| (-1e-12..=1.0 + 1e-12).contains(x)) {
        return to_screen(c1.map(|x| x.clamp(0.0, 1.0)));
    }
    oklab(l, c * a, c * b)
}
