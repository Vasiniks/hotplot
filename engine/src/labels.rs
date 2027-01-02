//! Labels of points: what they say, how that is set, and where a label stands when nobody said where.
use crate::curves::Drawn;
use crate::formula::Row;
use crate::glyphs::{self, Face};
use crate::graph::Graph;
use crate::maths;
use crate::pictures::Picture;
use crate::scene::{Paint, Sheet};
use crate::words::{filled, Text};
use tiny_skia::PathBuilder;

/// formulas are set this much larger than the words beside them
const FORMULA: f64 = 1.15;

/// a label's line: words, and formulas between back quotes
enum Part {
    Words(String),
    Formula(Row),
}
fn parts(line: &str) -> Vec<Part> {
    let mut out = vec![];
    let mut rest = line;
    while let Some((from, to)) = rest.find('`').and_then(|a| rest[a + 1..].find('`').map(|b| (a, a + 1 + b))) {
        if from > 0 {
            out.push(Part::Words(rest[..from].into()));
        }
        out.push(Part::Formula(maths::read(&rest[from + 1..to])));
        rest = &rest[to + 1..];
    }
    if !rest.is_empty() {
        out.push(Part::Words(rest.into()));
    }
    out
}

/// the box a browser makes for a line of Arial: how high it is, and how far its foot is below the top
fn arial(size: f64) -> (f64, f64) {
    let high = ((0.9053 * size).round() + (0.2119 * size).round() + 0.0327 * size).round();
    let s = size / 17.6;
    (high, high - 4.0 * s - if s > 0.85 { 1.0 } else { 0.0 } - 0.00073 * size)
}

struct Line {
    parts: Vec<(f64, Part)>,
    wide: f64,
    /// whole pixels, and as it is
    high: f64,
    exact: f64,
    foot: f64,
}
fn lines(text: &str, size: f64) -> Vec<Line> {
    text.split('\n').map(|l| {
        let (high, foot) = arial(size);
        let all = parts(l);
        let mut line = Line { parts: vec![], wide: 0.0, high: 0.0, exact: 0.0, foot: 0.0 };
        let mut below = 0f64;
        if all.is_empty() || all.iter().any(|p| matches!(p, Part::Words(_))) {
            (line.foot, below) = (foot, high - foot);
        }
        for p in all {
            let wide = match &p {
                Part::Words(t) => glyphs::words(t, size as f32, |_, _| {}) as f64,
                Part::Formula(row) => {
                    let s = maths::span(row, (size * FORMULA) as f32, &[]);
                    line.foot = line.foot.max(s.foot() as f64);
                    below = below.max((s.high() - s.foot()) as f64);
                    s.whole() as f64
                }
            };
            line.parts.push((line.wide, p));
            line.wide += wide;
        }
        line.exact = line.foot + below;
        line.high = line.exact.ceil();
        line
    }).collect()
}

/// width and height of a label
pub fn size_of(text: &str, size: f64) -> [f64; 2] {
    let all = lines(text, size);
    [all.iter().map(|l| l.wide).fold(0.0, f64::max).ceil(), all.iter().map(|l| l.high).sum()]
}

/// the same to the nearest pixel, as the geometry calculator takes it for its objects
pub fn round_size_of(text: &str, size: f64) -> [f64; 2] {
    let all = lines(text, size);
    [all.iter().map(|l| l.wide).fold(0.0, f64::max).round(), all.iter().map(|l| l.high).sum()]
}

/// The picture of a label, and where its upper left corner lies from the whole pixel the label's own corner is in. `t.size`: in pixels of the graph.
/// a letter of a level label: its font and its place there, its size, and where its foot stands (down: on a whole pixel)
pub struct Letter { pub font: u8, pub glyph: ab_glyph::GlyphId, pub size: f32, pub at: [f32; 2] }
/// The letters of a label, if it is level and nothing but letters, and not so large that keeping them would take much room.
pub fn letters(t: &Text, scale: f64) -> Option<Vec<Letter>> {
    if t.angle != 0.0 || t.size as f64 * scale > 64.0 {
        return None;
    }
    // (as in `picture`)
    let part = t.part.map(|p| p as f32 / 4.0);
    let (mut out, mut top, mut fine) = (vec![], 0.0, true);
    for l in lines(&t.text, t.size as f64) {
        for (x, p) in l.parts {
            let at = [(x * scale) as f32 + part[0], ((top + l.foot) * scale) as f32 + part[1]];
            let mut add = |face, c, size: f32, x: f32, y: f32| if let Some((font, glyph)) = glyphs::which(face, c) { out.push(Letter { font, glyph, size, at: [x, (y - 0.01).round()] }) };
            match p {
                Part::Words(w) => {
                    let size = (t.size as f64 * scale) as f32;
                    glyphs::words(&w, size, |c, dx| add(Face::Plain, c, size, at[0] + dx, at[1]));
                }
                Part::Formula(row) => {
                    let s = maths::span(&row, (t.size as f64 * FORMULA) as f32, &[]);
                    let (by, y) = (scale as f32, at[1] - s.foot() * scale as f32);
                    for m in s.marks([1.0; 4]) {
                        match m.ink {
                            glyphs::Ink::Letter { face, c, size, tall } if tall == 1.0 => add(face, c, size * by, at[0] + m.x * by, y + m.y * by),
                            glyphs::Ink::Box { .. } | glyphs::Ink::Stretched { .. } | glyphs::Ink::Letter { .. } => fine = false,
                            _ => {}
                        }
                    }
                }
            }
        }
        top += l.high;
    }
    fine.then_some(out)
}
pub fn picture(t: &Text, scale: f64) -> Option<(Picture, [f32; 2])> {
    let mut b = PathBuilder::new();
    let part = t.part.map(|p| p as f32 / 4.0);
    // turned as a whole; level letters stand with their feet on whole pixels
    let level = t.angle == 0.0;
    let mut top = 0.0;
    for l in lines(&t.text, t.size as f64) {
        for (x, p) in l.parts {
            let at = [(x * scale) as f32 + part[0], ((top + l.foot) * scale) as f32 + part[1]];
            match p {
                Part::Words(w) => {
                    let y = if level { (at[1] - 0.01).round() } else { at[1] };
                    glyphs::words(&w, (t.size as f64 * scale) as f32, |c, dx| glyphs::trace_letter(Face::Plain, c, (t.size as f64 * scale) as f32, 1.0, at[0] + dx, y, &mut b));
                }
                Part::Formula(row) => {
                    let s = maths::span(&row, (t.size as f64 * FORMULA) as f32, &[]);
                    glyphs::trace(&s.marks([1.0; 4]), scale as f32, [at[0], at[1] - s.foot() * scale as f32], level, &mut b);
                }
            }
        }
        top += l.high;
    }
    let path = b.finish()?;
    let (sin, cos) = t.angle.sin_cos();
    let turned = if level { path } else {
        // around the label's corner, which stands at `part`
        let turn = tiny_skia::Transform::from_translate(-part[0], -part[1]).post_concat(tiny_skia::Transform::from_row(cos, -sin, sin, cos, part[0], part[1]));
        path.transform(turn)?
    };
    filled(&turned, t)
}

/// a box of the page over the paper: coordinates, a label that can be changed
#[derive(Clone, Copy, PartialEq)]
pub struct Frame {
    /// between the box and what stands in it: left, above, right, below
    pub room: [f64; 4],
    pub round: f64,
    pub border: [f32; 3],
    pub fill: [f32; 4],
    /// how dark its shadow is, 5 pixels wide
    pub shadow: f32,
}
pub const NOTE: Frame = Frame { room: [5.0, 8.0, 5.0, 6.0], round: 5.0, border: [0.8863; 3], fill: [1.0; 4], shadow: 0.2 };
pub const FIELD: Frame = Frame { room: [12.0, 7.0, 12.0, 7.0], round: 4.0, border: [0.7333; 3], fill: [1.0, 1.0, 1.0, 0.75], shadow: 0.0 };

impl Frame {
    pub fn size_of(&self, text: &str, size: f64) -> [f64; 2] {
        let all = lines(text, size);
        let r = self.room;
        [all.iter().map(|l| l.wide).fold(0.0, f64::max) + r[0] + r[2], all.iter().map(|l| l.exact).sum::<f64>() + r[1] + r[3]]
    }
    /// the box with its text; its upper left corner is a whole pixel of the graph
    pub fn picture(&self, t: &Text, [w, h]: [f64; 2], scale: f64) -> Option<(Picture, [f32; 2])> {
        const AROUND: f64 = 8.0;
        let more = (AROUND * scale).ceil();
        let (width, height) = ((w * scale + 2.0 * more).ceil() as usize, (h * scale + 2.0 * more).ceil() as usize);
        let mut out = vec![[0f32; 4]; width * height];
        // how much of a blurred side covers a place (a shadow 5 wide is blurred by 2.5)
        let blur = |x: f64, long: f64| { let s = |x: f64| 0.5 * (1.0 + (x / 2.5 * 1.7).tanh() * (1.0 - 0.02 * (x / 2.5).abs().min(1.0))); s(x) - s(x - long) };
        for (k, p) in out.iter_mut().enumerate() {
            let (x, y) = (((k % width) as f64 + 0.5 - more) / scale, ((k / width) as f64 + 0.5 - more) / scale);
            // how much of the pixel is within the box, made smaller by `less`
            let within = |less: f64| {
                let r = self.round - less;
                let (dx, dy) = ((x - w / 2.0).abs() - (w / 2.0 - less - r), (y - h / 2.0).abs() - (h / 2.0 - less - r));
                let off = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
                (0.5 - off * scale).clamp(0.0, 1.0) as f32
            };
            let (outer, inner) = (within(0.0), within(1.0));
            let line = outer - inner;
            let dark = (1.0 - outer) * self.shadow * (blur(x, w) * blur(y, h)) as f32;
            let a = self.fill[3] * inner;
            *p = [0, 1, 2].map(|k| self.border[k] * line + self.fill[k] * a).into_iter().chain([dark + line + a]).collect::<Vec<_>>().try_into().unwrap();
        }
        if let Some((p, corner)) = picture(t, scale) {
            let at = [(self.room[0] * scale) + more + corner[0] as f64, (self.room[1] * scale) + more + corner[1] as f64].map(|v| v.round() as i64);
            for (k, c) in p.pixels.chunks_exact(4).enumerate() {
                let (x, y) = (at[0] + (k as u32 % p.width) as i64, at[1] + (k as u32 / p.width) as i64);
                if c[3] > 0 && x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height {
                    let o = &mut out[y as usize * width + x as usize];
                    let rest = 1.0 - c[3] as f32 / 255.0;
                    *o = [0, 1, 2, 3].map(|k| c[k] as f32 / 255.0 + o[k] * rest);
                }
            }
        }
        let pixels = out.iter().flatten().map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8).collect();
        Some((Picture { width: width as u32, height: height as u32, pixels }, [-more as f32, -more as f32]))
    }
}

/// A place as Desmos writes it beside a point. `latex`: what the point is given by; `unit`: how much of the graph a pixel shows.
pub fn coordinates(p: [f64; 2], latex: &str, unit: [f64; 2], wide: [f64; 2]) -> String {
    let one = |k: usize| number(p[k], latex.contains("\\pi"), unit[k], wide[k]);
    format!("`\\left({},\\ {}\\right)`", one(0), one(1))
}
/// a number as Desmos writes it beside a point
pub fn number(v: f64, pi: bool, unit: f64, wide: f64) -> String {
    if !v.is_finite() {
        return "\\operatorname{undefined}".into();
    }
    if pi && v != 0.0 {
        for n in 1..=12 {
            let k = v / std::f64::consts::PI * n as f64;
            if (k - k.round()).abs() < 1e-11 * k.abs().max(1.0) && k.round() != 0.0 && k.abs() < 1000.0 {
                let (k, sign) = (k.round().abs() as i64, if v < 0.0 { "-" } else { "" });
                let top = if k == 1 { "\\pi".to_string() } else { format!("{k}\\pi") };
                return if n == 1 { format!("{sign}{top}") } else { format!("{sign}\\frac{{{top}}}{{{n}}}") };
            }
        }
    }
    let trimmed = |t: String| { let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }; if t == "-0" { "0".into() } else { t } };
    if v != 0.0 && (wide >= 1e7 || v.abs() >= 1e7) {
        let t = format!("{v:.5e}");
        let (m, e) = t.split_once('e').unwrap();
        return format!("{}\\times10^{{{e}}}", trimmed(m.into()));
    }
    let places = (2.0 - unit.log10()).ceil().clamp(5.0, 15.0) as usize;
    trimmed(format!("{v:.places$}"))
}

impl Graph {
    /// a label with its `${names}` filled in, numbers within back quotes as formulas; `k`: which element of the item it stands at
    pub fn label_text(&mut self, written: &str, k: usize) -> String {
        if !written.contains('`') {
            return self.label(written, k);
        }
        let mut out = String::new();
        for (n, part) in written.split('`').enumerate() {
            if n > 0 {
                out.push('`');
            }
            let text = self.label(part, k);
            // 1.5 * 10^-12 as a formula
            out += &if n % 2 == 1 && text != part { powers(&text) } else { text };
        }
        out
    }
}
fn powers(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(" * 10^") {
        out += &rest[..at];
        rest = &rest[at + 6..];
        let end = rest.char_indices().find(|&(i, c)| !(c.is_ascii_digit() || i == 0 && c == '-')).map_or(rest.len(), |c| c.0);
        out += &format!("\\times10^{{{}}}", &rest[..end]);
        rest = &rest[end..];
    }
    out + rest
}

// ---------------------------------------------------------------- where it stands

/// right, left, above, below, and the corners: the middle of a label `w` wide and `h` high from the middle of a point with radius `r`
pub fn places(w: f64, h: f64, r: f64) -> [(f64, f64); 8] {
    let (side, up, near) = (w / 2.0 + r + 6.0, h / 2.0 + r + 3.0, 0.75 * r + 2.0);
    let (x, y) = (w / 2.0 + near, h / 2.0 + near);
    [(side, 0.0), (-side, 0.0), (0.0, -up), (0.0, up), (-x, -y), (x, -y), (-x, y), (x, y)]
}

/// How much is drawn everywhere, in squares of two pixels: a label goes where the least is. Desmos does the same with the picture of the graph
/// (watched: it reads a copy half as large, and of places with as much on them takes the first).
pub struct Inked {
    /// the squares that are looked at: from which on, how many, and how many there are on the screen
    from: [i64; 2],
    w: usize,
    h: usize,
    screen: [i64; 2],
    /// of everything above and to the left
    sums: Vec<f32>,
    own: Vec<f32>,
}
impl Inked {
    /// `words`: of a picture made by the engine, if it is writing: how much of what is behind it it covers
    #[cfg(test)]
    pub fn new(sheet: &Sheet, scale: f64, size: (f64, f64), words: impl Fn(usize) -> Option<f32>) -> Inked {
        Inked::around(sheet, scale, size, &[[0.0, 0.0, size.0, size.1]], words)
    }
    /// ... only where one of these boxes is
    pub fn around(sheet: &Sheet, scale: f64, size: (f64, f64), boxes: &[[f64; 4]], words: impl Fn(usize) -> Option<f32>) -> Inked {
        let screen = [size.0, size.1].map(|s| s.ceil().max(1.0) as usize);
        // on whole squares, and one more around them
        let end = |k: usize, least: bool| {
            let v = boxes.iter().map(|b| b[k + if least { 0 } else { 2 }]).fold(if least { f64::MAX } else { f64::MIN }, if least { f64::min } else { f64::max });
            (if least { ((v / 2.0).floor() - 2.0) * 2.0 } else { ((v / 2.0).ceil() + 2.0) * 2.0 }).clamp(0.0, screen[k] as f64) as usize
        };
        let (left, top) = (end(0, true) & !1, end(1, true) & !1);
        let (w, h) = (end(0, false).saturating_sub(left).max(1), end(1, false).saturating_sub(top).max(1));
        let mut full = vec![0f32; w * h];
        let mut from = 0;
        for &(paint, to) in &sheet.parts {
            let (moved, made, dots);
            let (vertices, indices) = match paint {
                Paint::Area(k) => {
                    // for the first of an item all of it
                    let Some((_, all, style, view)) = sheet.forms.iter().find(|f| f.0 == k) else { from = to; continue };
                    // of an area with very many pieces most are elsewhere
                    let wide = style.each.iter().map(|e| e.2).fold(0.0, f64::max) * 2.0 + 4.0;
                    let ([l, t], [r, b]) = (view.under((left as f64 - wide) * scale, (top as f64 - wide) * scale), view.under(((left + w) as f64 + wide) * scale, ((top + h) as f64 + wide) * scale));
                    let here = |p: &[[f64; 2]]| {
                        let side = |k: usize| p.iter().fold([f64::MAX, f64::MIN], |m, p| [m[0].min(p[k]), m[1].max(p[k])]);
                        let (x, y) = (side(0), side(1));
                        x[0] <= r && x[1] >= l && y[0] <= t && y[1] >= b
                    };
                    let all: Vec<Drawn> = all.iter().map(|d| Drawn { index: d.index, lines: d.lines.iter().filter(|l| here(l)).cloned().collect(), area: d.area.iter().filter(|t| here(&t[..])).copied().collect(), open: d.open }).collect();
                    made = crate::scene::Mesh::new(&all, style, view, 0.0);
                    (&made.vertices, &made.indices[..])
                }
                Paint::Dots(a, b) => {
                    let [l, t, r, b2] = [left, top, left + w, top + h].map(|x| (x as f64 * scale) as f32);
                    dots = sheet.dots_there((a, b), [l, t, r, b2]);
                    (&dots.vertices, &dots.indices[..])
                }
                Paint::Mesh(k) => {
                    let (m, [x, y, right, down]) = &sheet.meshes[k];
                    moved = m.vertices.iter().map(|v| crate::scene::Vertex { at: [v.at[0] * x + right, v.at[1] * y + down], ..*v }).collect::<Vec<_>>();
                    (&moved, &m.indices[..])
                }
                _ => (&sheet.vertices, &sheet.indices[from as usize..to as usize]),
            };
            let (solid, covers) = match paint { Paint::Plain | Paint::Dots(..) | Paint::Mesh(_) | Paint::Area(_) => (false, 1.0), Paint::Picture(_) => (true, 1.0), Paint::Cover(_) => { from = to; continue } Paint::Words(i) => match words(i) { Some(part) => (true, part), None => { from = to; continue } } };
            for t in indices.chunks_exact(3) {
                let v = [0, 1, 2].map(|k| &vertices[t[k] as usize]);
                let p = v.map(|v| [v.at[0] / scale as f32 - left as f32, v.at[1] / scale as f32 - top as f32]);
                let twice = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
                if twice == 0.0 {
                    continue;
                }
                let side = |k: usize, most: usize| { let a = p.map(|p| p[k]); (a.iter().fold(f32::MAX, |m, &x| m.min(x)).max(0.0) as usize, (a.iter().fold(f32::MIN, |m, &x| m.max(x)).ceil().max(0.0) as usize).min(most)) };
                let ((x0, x1), (y0, y1)) = (side(0, w), side(1, h));
                let (size, alpha) = (v[0].size, v[0].color[3]);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let q = [x as f32 + 0.5, y as f32 + 0.5];
                        let part = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) / twice;
                        let (a, b, c) = (part(p[1], p[2]), part(p[2], p[0]), part(p[0], p[1]));
                        if a < 0.0 || b < 0.0 || c < 0.0 {
                            continue;
                        }
                        let mut alpha = alpha * covers;
                        if !solid && size[0] > 0.0 {
                            let uv = [0, 1].map(|k| a * v[0].uv[k] + b * v[1].uv[k] + c * v[2].uv[k]);
                            let inside = |u: f32, s: f32| (u.min(1.0 - u) * s + 0.5).clamp(0.0, 1.0);
                            alpha *= inside(uv[0], size[0]) * inside(uv[1], size[1]);
                        }
                        let i = &mut full[y * w + x];
                        *i += alpha * (1.0 - *i);
                    }
                }
            }
            from = to;
        }
        let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
        let own = (0..hw * hh).map(|i| {
            let (x, y) = (i % hw * 2, i / hw * 2);
            [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| full.get((y + b).min(h - 1) * w + (x + a).min(w - 1)).copied().unwrap_or(0.0)).sum::<f32>() / 4.0
        }).collect();
        let mut all = Inked { from: [left as i64 / 2, top as i64 / 2], screen: screen.map(|s| s.div_ceil(2) as i64), w: hw, h: hh, sums: vec![], own };
        all.sum();
        all
    }
    fn sum(&mut self) {
        let w = self.w + 1;
        self.sums = vec![0.0; w * (self.h + 1)];
        for y in 0..self.h {
            let mut row = 0.0;
            for x in 0..self.w {
                row += self.own[y * self.w + x];
                self.sums[(y + 1) * w + x + 1] = self.sums[y * w + x + 1] + row;
            }
        }
    }
    #[cfg(test)]
    pub fn all(&self) -> f32 {
        self.own.iter().sum()
    }
    /// boxes of the same size are as many squares wide and high, wherever they lie
    fn cells([l, t, r, b]: [f64; 4]) -> [i64; 4] {
        let (x, y) = ((l / 2.0).floor() as i64, (t / 2.0 + 0.25).floor() as i64);
        [x, y, x + (((r - l) / 2.0 + 1e-9).floor() as i64).max(1), y + ((b - t) / 2.0 + 0.5 + 1e-9).floor() as i64]
    }
    /// how much there is; None: a part of it is outside
    fn within(&self, b: [f64; 4]) -> Option<f32> {
        let [l, t, r, d] = Inked::cells(b);
        if l < 0 || t < 0 || r > self.screen[0] || d > self.screen[1] {
            return None;
        }
        let at = |x: i64, y: i64| { let (x, y) = ((x - self.from[0]).clamp(0, self.w as i64), (y - self.from[1]).clamp(0, self.h as i64)); self.sums[y as usize * (self.w + 1) + x as usize] };
        Some(at(r, d) - at(l, d) - at(r, t) + at(l, t))
    }
    /// a label stands there now
    pub fn cover(&mut self, b: [f64; 4]) {
        let [l, t, r, d] = Inked::cells(b);
        let ([l, t], [r, d]) = ([l - self.from[0], t - self.from[1]], [r - self.from[0], d - self.from[1]]);
        for y in t.max(0)..d.min(self.h as i64) {
            for x in l.max(0)..r.min(self.w as i64) {
                self.own[y as usize * self.w + x as usize] = 1.0;
            }
        }
        self.sum();
    }
    /// which of the boxes is the emptiest
    pub fn emptiest(&self, boxes: &[[f64; 4]]) -> usize {
        let much = |k: usize| self.within(boxes[k]).map_or(f32::MAX, |m| (m * 20.0).round());
        (0..boxes.len()).fold(0, |best, k| if much(k) < much(best) { k } else { best })
    }
}
