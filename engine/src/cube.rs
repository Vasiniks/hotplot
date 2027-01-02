//! What stands around a graph of the 3D calculator: the box, the xy plane with its grid, the axes with their numbers and letters.
use crate::paper::{Look, Mark3};
use crate::pictures::Picture;
use crate::solid::{Body, Corner, On, Page, Paper, Rod, Solid};
use crate::space::Space;
use crate::words::{Text, Words};
use std::collections::HashMap;
use std::sync::Arc;

type P3 = [f64; 3];
type Shade = [f32; 4];

/// sizes in pixels: of numbers, of the line round them, from an axis to the foot of its numbers below it, beside the other axis and the z axis
const NUMBER: f64 = 14.0;
const AROUND: f64 = 3.5;
const BELOW: f64 = 15.8;
const BESIDE: f64 = 4.8;
const DIGIT: f64 = 10.0;
/// sizes in halves of the box: the axes' radius, that of their heads and how long these are, the letters and where they stand
const BEHIND: f64 = 0.0005;
const AXIS: f64 = 0.0082;
const HEAD: [f64; 2] = [0.0185, 0.065];
const LETTER: f64 = 0.153;
const LETTER_AT: [f64; 3] = [1.06, 1.06, 1.05];
/// lines of the box, in pixels of the screen however fine it is
const LINE: f64 = 1.4;
const GREY: f32 = 170.0 / 255.0;

/// words that were drawn before: the picture, where it begins from the foot of the first letter, how long the words are; in pixels of the picture
type Written = (Arc<Picture>, [f64; 2], f64);
pub struct Cube {
    words: Words,
    /// letters as triangles, their middle at 0, for a size of 1
    letters: [(Vec<[f64; 2]>, Vec<u32>); 3],
    /// ... and how they stood last
    stood: Option<([P3; 9], u64, Arc<Body>)>,
    known: HashMap<(String, u32), Option<Written>>,
    axes: Option<(u64, Arc<Body>)>,
    shown: Option<([f64; 6], [u8; 4])>,
}
impl Default for Cube {
    fn default() -> Cube {
        Cube { words: Words::new(), letters: letters(), stood: None, known: HashMap::new(), axes: None, shown: None }
    }
}

fn plus(a: P3, b: P3, k: f64) -> P3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn small(p: P3) -> [f32; 3] {
    p.map(|x| x as f32)
}
fn paint(c: Shade) -> Shade {
    [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]]
}

struct Sight<'a> {
    space: &'a Space,
    size: (f64, f64),
    sides: [P3; 3],
    eye: Option<f64>,
    half: f64,
}
impl Sight<'_> {
    /// where the eye is seen from a place
    fn towards(&self, p: P3) -> P3 {
        let v = self.eye.map_or(self.sides[2], |d| plus(self.sides[2].map(|x| x * d), p, -1.0));
        let l = dot(v, v).sqrt();
        v.map(|x| x / l)
    }
    /// a line that is so many pixels wide, however far away it is
    fn line(&self, a: P3, b: P3, wide: f64, color: Shade, out: &mut Vec<Page>) {
        let (Some((p, _)), Some((q, _))) = (self.space.pixel(a, self.size), self.space.pixel(b, self.size)) else { return };
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let l = dx.hypot(dy);
        if l < 1e-6 {
            return;
        }
        // to the side on the screen
        let (x, y) = (-dy / l, dx / l);
        let aside = plus(self.sides[0].map(|v| v * x), self.sides[1], -y);
        let at = |c: P3, s: f64| {
            let w = 1.0 - self.eye.map_or(0.0, |d| dot(self.sides[2], c) / d);
            Page { at: small(plus(c, aside, s * wide / 2.0 / self.half * w)), uv: [0.5; 2], color: paint(color) }
        };
        let c = [at(a, -1.0), at(b, -1.0), at(a, 1.0), at(b, 1.0)];
        out.extend([c[0], c[1], c[2], c[2], c[1], c[3]]);
    }
}

fn letters() -> [(Vec<[f64; 2]>, Vec<u32>); 3] {
    use ab_glyph::{Font, OutlineCurve};
    use lyon_tessellation::{path::Path, geom::point, BuffersBuilder, FillOptions, FillTessellator, FillVertex, VertexBuffers};
    let font = crate::fonts::BOLD.font().or_else(|| crate::fonts::ARIAL.font());
    ['x', 'y', 'z'].map(|c| {
        let made = font.as_ref().and_then(|f| {
            let em = f.units_per_em()?;
            let o = f.outline(f.glyph_id(c))?;
            let p = |p: &ab_glyph::Point| point(p.x / em, p.y / em);
            let mut b = Path::builder();
            let mut end = None;
            for c in &o.curves {
                let from = match c { OutlineCurve::Line(a, _) | OutlineCurve::Quad(a, ..) | OutlineCurve::Cubic(a, ..) => p(a) };
                if end != Some(from) {
                    if end.is_some() { b.end(true) }
                    b.begin(from);
                }
                end = Some(match c {
                    OutlineCurve::Line(_, q) => { b.line_to(p(q)); p(q) }
                    OutlineCurve::Quad(_, m, q) => { b.quadratic_bezier_to(p(m), p(q)); p(q) }
                    OutlineCurve::Cubic(_, m, n, q) => { b.cubic_bezier_to(p(m), p(n), p(q)); p(q) }
                });
            }
            if end.is_some() { b.end(true) }
            let mut all: VertexBuffers<[f64; 2], u32> = VertexBuffers::new();
            FillTessellator::new().tessellate_path(&b.build(), &FillOptions::non_zero().with_tolerance(0.002), &mut BuffersBuilder::new(&mut all, |v: FillVertex| [v.position().x as f64, v.position().y as f64])).ok()?;
            Some((all.vertices, all.indices))
        });
        let (mut p, t) = made.unwrap_or_default();
        for k in 0..2 {
            let (low, high) = p.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q[k]), b.max(q[k])));
            p.iter_mut().for_each(|q| q[k] -= (low + high) / 2.0);
        }
        (p, t)
    })
}

fn padded(p: Picture) -> Picture {
    const BY: usize = 4;
    let (w, h) = (p.width as usize, p.height as usize);
    let (wide, high) = (w + 2 * BY, h + 2 * BY);
    let mut pixels = vec![0; wide * high * 4];
    for y in 0..h {
        let to = ((y + BY) * wide + BY) * 4;
        pixels[to..to + w * 4].copy_from_slice(&p.pixels[y * w * 4..(y + 1) * w * 4]);
    }
    Picture { width: wide as u32, height: high as u32, pixels }
}

/// Seen from low above the plane the grid gets faint, or it would be nothing but lines: so strong is a line at the most, at 0, 1, 2 ... degrees (measured).
const FAINTER: [f64; 25] = [0.11, 0.115, 0.12, 0.129, 0.145, 0.153, 0.161, 0.177, 0.193, 0.209, 0.224, 0.247, 0.27, 0.292, 0.328, 0.362, 0.403, 0.448, 0.503, 0.566, 0.639, 0.717, 0.805, 0.895, 1.0];
fn strength(up: f64) -> f64 {
    let at = up.abs().min(1.0).asin().to_degrees();
    let k = at as usize;
    if k + 1 >= FAINTER.len() { 1.0 } else { FAINTER[k] + (FAINTER[k + 1] - FAINTER[k]) * (at - k as f64) }
}

impl Cube {
    /// `scale`: how many times as fine as pixels a picture of these words is
    fn written(&mut self, text: &str, size: f64, look: &Look) -> Option<Written> {
        let key = (text.to_string(), (size * 16.0) as u32);
        if self.known.len() > 400 {
            self.known.clear();
        }
        if let Some(w) = self.known.get(&key) {
            return w.clone();
        }
        let paper = [look.paper[0], look.paper[1], look.paper[2]];
        let [r, g, b] = [look.ink[0], look.ink[1], look.ink[2]];
        let t = Text { text: text.into(), size: size as f32, angle: 0.0, color: [r, g, b, 1.0], around: (AROUND * size / NUMBER) as f32, halo: paper, math: false, part: [0; 2] };
        let made = self.words.picture(&t).map(|(p, at)| (Arc::new(padded(p)), [at[0] as f64 - 4.0, at[1] as f64 - 4.0], self.words.width(text, size as f32) as f64));
        self.known.insert(key, made.clone());
        made
    }

    /// All of it into a picture of the box. `scale`: pixels of the screen for one of the page.
    pub fn draw(&mut self, space: &Space, size: (f64, f64), scale: f64, look: &Look, out: &mut Solid) {
        let half = space.half(size);
        let s = Sight { space, size, sides: space.sides(), eye: space.eye(), half };
        let v = space.view;
        // the axes stand on 0, or on the side of the box that is nearest to it
        let zero = space.place([0, 1, 2].map(|k| 0.0f64.clamp(v[2 * k], v[2 * k + 1])));
        let shows = space.shows;
        let look_at = [look.paper[0], look.paper[1], look.paper[2]].map(|c| (c * 255.0).round() as u8);
        if shows.axes {
            let key = (v, [look_at[0], look_at[1], look_at[2], 0]);
            if self.shown != Some(key) {
                let grey = (GREY * 255.0).round() as u8;
                let ink = [grey, grey, grey, 0];
                let mut body = Body::default();
                for k in 0..3 {
                    let at = |x: f64| { let mut p = zero; p[k] = x; small(p) };
                    body.rods.push(Rod { from: at(-1.0), to: at(1.0 - HEAD[1]), radii: [AXIS as f32; 2], ink });
                    body.rods.push(Rod { from: at(1.0 - HEAD[1]), to: at(1.0), radii: [HEAD[0] as f32, 0.0], ink });
                }
                self.axes = Some((crate::space::number(), Arc::new(body)));
                self.shown = Some(key);
            }
            out.bodies.extend(self.axes.clone());
        }
        let grey: Shade = [GREY, GREY, GREY, 1.0];
        // which side of the plane is seen
        let above = s.towards([0.0, 0.0, zero[2]])[2] >= 0.0;
        // behind the plane, on it, before it
        let level = |v: P3| { let l = v[0].hypot(v[1]); if l > 1e-6 { [v[0] / l, v[1] / l, 0.0] } else { v } };
        let mut layers: [Vec<Paper>; 3] = Default::default();
        let layer = |z: f64| if (z >= zero[2]) == above { 2 } else { 0 };
        if shows.cube {
            let mut lines: [Vec<Page>; 2] = Default::default();
            for a in [-1.0, 1.0] {
                for b in [-1.0, 1.0] {
                    s.line([-1.0, a, b], [1.0, a, b], LINE / scale, grey, &mut lines[layer(b) / 2]);
                    s.line([a, -1.0, b], [a, 1.0, b], LINE / scale, grey, &mut lines[layer(b) / 2]);
                    s.line([a, b, -1.0], [a, b, zero[2]], LINE / scale, grey, &mut lines[layer(-2.0) / 2]);
                    s.line([a, b, zero[2]], [a, b, 1.0], LINE / scale, grey, &mut lines[layer(2.0) / 2]);
                }
            }
            let [behind, before] = lines;
            layers[0].push(Paper { pages: behind, on: On::Colour });
            layers[2].push(Paper { pages: before, on: On::Colour });
        }
        let marks: [Mark3; 3] = std::array::from_fn(|k| crate::paper::marks_of(v[2 * k], v[2 * k + 1], 2.0 * half));
        let on = |k: usize, value: f64| 2.0 * (value - v[2 * k]) / (v[2 * k + 1] - v[2 * k]) - 1.0;
        // (without the axes the page shows neither grid nor plane)
        if shows.plane && shows.axes {
            // behind what lies in it: a surface z=0 hides it (measured)
            let z = zero[2] + if above { -BEHIND } else { BEHIND };
            let c = paint([look.paper[0], look.paper[1], look.paper[2], 0.5]);
            let at = |x: f32, y: f32| Page { at: [x, y, z as f32], uv: [0.5; 2], color: c };
            let c = [at(-1.0, -1.0), at(1.0, -1.0), at(-1.0, 1.0), at(1.0, 1.0)];
            let c = vec![c[0], c[1], c[2], c[2], c[1], c[3]];
            layers[1].push(Paper { pages: c.clone(), on: On::Colour });
            // the lines are worked out for each pixel: how many small steps it is from a strong line, and which of them are strong
            let [across, up] = [0, 1].map(|k| {
                let [large, small] = marks[k].steps;
                let start = (v[2 * k] / large).floor() * large;
                move |p: f32| ((v[2 * k] + (p as f64 + 1.0) / 2.0 * (v[2 * k + 1] - v[2 * k]) - start) / small) as f32
            });
            let every = [0, 1].map(|k| (marks[k].steps[0] / marks[k].steps[1]).round() as f32);
            layers[1].push(Paper { pages: c.iter().map(|c| Page { at: c.at, uv: [across(c.at[0]), up(c.at[1])], color: [every[0], every[1], strength(s.sides[2][2]) as f32, 1.0] }).collect(), on: On::Grid });
            let mut lines = vec![];
            for a in [-1.0, 1.0] {
                s.line([-1.0, a, z], [1.0, a, z], LINE / scale, grey, &mut lines);
                s.line([a, -1.0, z], [a, 1.0, z], LINE / scale, grey, &mut lines);
            }
            layers[1].push(Paper { pages: lines, on: On::Colour });
        }
        if shows.axes && shows.numbers {
            let fine = 2.0 * scale;
            // from the foot of the words: so far along `right` and `up`, in pixels
            let write = |cube: &mut Cube, text: &str, power: Option<&str>, p: P3, right: P3, up: P3, place: &dyn Fn(f64) -> [f64; 2], to: &mut Vec<Paper>| {
                let small_text = power.and_then(|t| cube.written(t, NUMBER * 11.0 / 14.0 * fine, look));
                let Some(w) = cube.written(text, NUMBER * fine, look) else { return };
                let wide = (w.2 + small_text.as_ref().map_or(0.0, |p| p.2)) / fine;
                let at = place(wide);
                let mut put = |w: &Written, at: [f64; 2]| {
                    let (l, t) = (at[0] + w.1[0] / fine, at[1] - w.1[1] / fine);
                    let (r, b) = (l + w.0.width as f64 / fine, t - w.0.height as f64 / fine);
                    let c = |x: f64, y: f64, uv: [f32; 2]| Page { at: small(plus(plus(p, right, x / half), up, y / half)), uv, color: [1.0; 4] };
                    let c = [c(l, t, [0.0, 0.0]), c(r, t, [1.0, 0.0]), c(l, b, [0.0, 1.0]), c(r, b, [1.0, 1.0])];
                    to.push(Paper { pages: vec![c[0], c[1], c[2], c[2], c[1], c[3]], on: On::Words(w.0.clone()) });
                };
                put(&w, at);
                if let Some(p) = &small_text { put(p, [at[0] + w.2 / fine, at[1] + 5.0]) }
            };
            let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
            let inside = |p: f64, wide: f64| { let most = half - wide / 2.0 - 2.0; (p * half).clamp(-most, most) - p * half };
            let mut ticks: [Vec<Page>; 3] = Default::default();
            let dark = [look.ink[0], look.ink[1], look.ink[2], 0.6];
            for (k, value, text, power) in (0..3).flat_map(|k| marks[k].numbers.iter().map(move |n| (k, n.0, &n.1, n.2.as_deref()))) {
                let mut p = zero;
                p[k] = on(k, value);
                let to = s.towards(p);
                if value != 0.0 {
                    // a stroke across the axis, on the side that is seen
                    let axis = [x, y, z][k];
                    let across = { let c = [axis[1] * to[2] - axis[2] * to[1], axis[2] * to[0] - axis[0] * to[2], axis[0] * to[1] - axis[1] * to[0]]; let l = dot(c, c).sqrt().max(1e-9); c.map(|v| v / l) };
                    // it goes half round the axis
                    let (up, thin) = { let along = dot(to, axis); let u = plus(to, axis, -along); let l = dot(u, u).sqrt().max(1e-9); (u.map(|v| v / l), l.max(0.45)) };
                    let round = |n: usize| { let (sin, cos) = (n as f64 * std::f64::consts::PI / 8.0).sin_cos(); plus(plus(p, across, cos * AXIS * 1.04), up, sin * AXIS * 1.04) };
                    for n in 0..8 { s.line(round(n), round(n + 1), 0.9 * thin, dark, &mut ticks[if k < 2 { 2 } else { layer(p[2]) }]) }
                }
                match k {
                    // 0 is written once, left of the y axis
                    0 if value == 0.0 => write(self, text, power, p, x, y, &|w| [-BESIDE - w, -BELOW], &mut layers[1]),
                    0 => write(self, text, power, p, x, y, &|w| [inside(p[0], w) - w / 2.0, -BELOW], &mut layers[1]),
                    1 if value == 0.0 && v[0] < 0.0 && v[1] > 0.0 => {}
                    1 => write(self, text, power, p, x, y, &|w| [-BESIDE - w, inside(p[1], DIGIT) - DIGIT / 2.0], &mut layers[1]),
                    _ if value == 0.0 => {}
                    _ => {
                        // it turns round the axis with the viewer
                        let right = level(s.sides[0]);
                        let n = layer(p[2]);
                        write(self, text, power, p, right, z, &|w| [-BESIDE - w, inside(p[2], DIGIT) - DIGIT / 2.0 + 1.0], &mut layers[n]);
                    }
                }
            }
            for (l, t) in layers.iter_mut().zip(ticks) {
                l.push(Paper { pages: t, on: On::Colour });
            }
        }
        if shows.axes && shows.letters {
            let mut stand = [[0.0; 3]; 9];
            // x and y stand upright along their axes; only seen from right above or below they lie flat
            let flat = s.sides[2][0].hypot(s.sides[2][1]) < 1e-3;
            for k in 0..3 {
                let mut p = zero;
                p[k] = LETTER_AT[k];
                let mut along = [0.0; 3];
                along[k] = if s.sides[0][k] < 0.0 { -1.0 } else { 1.0 };
                let (right, up) = if k == 2 { (level(s.sides[0]), [0.0, 0.0, 1.0]) } else if flat { ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]) } else { (along, [0.0, 0.0, 1.0]) };
                (stand[3 * k], stand[3 * k + 1], stand[3 * k + 2]) = (p, right, up);
            }
            if self.stood.as_ref().is_none_or(|b| b.0 != stand) {
                let grey = (GREY * 255.0).round() as u8;
                let mut body = Body::default();
                for (k, (corners, triangles)) in self.letters.iter().enumerate() {
                    let from = body.corners.len() as u32;
                    body.corners.extend(corners.iter().map(|c| Corner { at: small(plus(plus(stand[3 * k], stand[3 * k + 1], c[0] * LETTER), stand[3 * k + 2], c[1] * LETTER)), normal: [0.0, 0.0, 1.0], ink: [grey, grey, grey, 0] }));
                    body.triangles.extend(triangles.iter().map(|t| t + from));
                }
                self.stood = Some((stand, crate::space::number(), Arc::new(body)));
            }
            out.bodies.extend(self.stood.as_ref().map(|b| (b.1, b.2.clone())));
        }
        out.papers.extend(layers.into_iter().flatten().filter(|p| !p.pages.is_empty()));
    }
}
