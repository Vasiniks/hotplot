//! Words as pictures: letters from a font file, filled and outlined the way a browser's canvas does it.
use crate::pictures::Picture;
use ab_glyph::{Font, FontVec, OutlineCurve};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Stroke, Transform};

pub struct Words {
    font: Option<FontVec>,
    /// for names of variables
    slanted: Option<FontVec>,
}

/// Desmos writes in Arial; the others are as wide
pub const FONTS: [&str; 7] = [
    "C:/Windows/Fonts/arial.ttf",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/Library/Fonts/Arial.ttf",
    "/usr/share/fonts/truetype/msttcorefonts/Arial.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
];

const SLANTED: [&str; 5] = [
    "C:/Windows/Fonts/timesi.ttf",
    "/System/Library/Fonts/Supplemental/Times New Roman Italic.ttf",
    "/Library/Fonts/Times New Roman Italic.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSerif-Italic.ttf",
    "/usr/share/fonts/liberation-serif/LiberationSerif-Italic.ttf",
];

/// what to write; sizes in pixels
#[derive(Clone, PartialEq)]
pub struct Text {
    pub text: String,
    pub size: f32,
    pub angle: f32,
    pub color: [f32; 4],
    /// the width of a white line around the letters, or 0
    pub around: f32,
    /// the colour of that line
    pub halo: [f32; 3],
    /// in the letters of formulas
    pub math: bool,
    /// where the first letter's foot stands within its pixel, in quarters
    pub part: [u8; 2],
}

impl Words {
    pub fn new() -> Words {
        let first = |all: &[&str]| all.iter().find_map(|f| FontVec::try_from_vec(std::fs::read(f).ok()?).ok());
        let font = first(&FONTS);
        if font.is_none() {
            eprintln!("no font found (Arial or Liberation Sans): labels and numbers on the axes are not drawn");
        }
        Words { font, slanted: first(&SLANTED) }
    }

    fn line(&self, text: &str, size: f32, math: bool, mut each: impl FnMut(&FontVec, ab_glyph::GlyphId, f32, f32)) -> f32 {
        let Some(f) = self.slanted.as_ref().filter(|_| math).or(self.font.as_ref()) else { return 0.0 };
        let s = size / f.units_per_em().unwrap_or(1000.0);
        let (mut x, mut last) = (0.0, None);
        for c in text.chars() {
            let g = f.glyph_id(c);
            if let Some(l) = last {
                x += f.kern_unscaled(l, g) * s;
            }
            each(f, g, x, s);
            x += f.h_advance_unscaled(g) * s;
            last = Some(g);
        }
        x
    }
    pub fn width(&self, text: &str, size: f32) -> f32 {
        self.wide(text, size, false)
    }
    pub fn wide(&self, text: &str, size: f32, math: bool) -> f32 {
        self.line(text, size, math, |_, _, _, _| {})
    }

    /// the picture, and where its upper left corner lies from the whole pixel the text begins in
    pub fn picture(&self, t: &Text) -> Option<(Picture, [f32; 2])> {
        let mut b = PathBuilder::new();
        self.line(&t.text, t.size, t.math, |f, g, x, s| {
            letter(f, g, |p| (x + p.x * s, -p.y * s), &mut b);
        });
        let (sin, cos) = t.angle.sin_cos();
        let path: Path = b.finish()?.transform(Transform::from_row(cos, -sin, sin, cos, t.part[0] as f32 / 4.0, t.part[1] as f32 / 4.0))?;
        filled(&path, t)
    }
}

/// The picture of outlines in the colours of a text, and where its upper left corner lies.
pub fn filled(path: &Path, t: &Text) -> Option<(Picture, [f32; 2])> {
    let r = path.bounds();
    let more = t.around / 2.0 + 1.0;
    let (left, top) = ((r.left() - more).floor(), (r.top() - more).floor());
    let (width, height) = (((r.right() + more).ceil() - left) as u32, ((r.bottom() + more).ceil() - top) as u32);
    let mut pixels = vec![0; (width * height * 4) as usize];
    let mut map = PixmapMut::from_bytes(&mut pixels, width, height)?;
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    let to = Transform::from_translate(-left, -top);
    if t.around > 0.0 {
        let [r, g, b] = t.halo.map(|c| c.clamp(0.0, 1.0));
        paint.set_color(tiny_skia::Color::from_rgba(r, g, b, 1.0)?);
        map.stroke_path(path, &paint, &Stroke { width: t.around, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }, to, None);
    }
    let [r, g, b, a] = t.color.map(|c| c.clamp(0.0, 1.0));
    paint.set_color(tiny_skia::Color::from_rgba(r, g, b, a)?);
    map.fill_path(path, &paint, FillRule::Winding, to, None);
    Some((Picture { width, height, pixels }, [left, top]))
}

/// lines with round ends in one colour; `corner`: what of them is the picture's upper left
pub fn line_picture(pieces: &[Vec<[f32; 2]>], width: f32, color: [f32; 4], corner: [f32; 2], (w, h): (u32, u32)) -> Option<Picture> {
    let mut b = PathBuilder::new();
    for p in pieces.iter().filter(|p| !p.is_empty()) {
        b.move_to(p[0][0], p[0][1]);
        p[1..].iter().for_each(|q| b.line_to(q[0], q[1]));
        if p.len() == 1 {
            b.line_to(p[0][0], p[0][1]);
        }
    }
    let mut pixels = vec![0; (w * h * 4) as usize];
    let mut map = PixmapMut::from_bytes(&mut pixels, w, h)?;
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    let [r, g, b2, a] = color;
    paint.set_color(tiny_skia::Color::from_rgba((r / a).min(1.0), (g / a).min(1.0), (b2 / a).min(1.0), a.min(1.0))?);
    map.stroke_path(&b.finish()?, &paint, &Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }, Transform::from_translate(-corner[0], -corner[1]), None);
    Some(Picture { width: w, height: h, pixels })
}

/// the outline of one letter, each of its points moved by `to`
pub fn letter(f: &FontVec, g: ab_glyph::GlyphId, to: impl Fn(ab_glyph::Point) -> (f32, f32), b: &mut PathBuilder) {
    let Some(o) = f.outline(g) else { return };
    let p = to;
    let mut end = None;
    for c in &o.curves {
        let from = match c { OutlineCurve::Line(a, _) | OutlineCurve::Quad(a, ..) | OutlineCurve::Cubic(a, ..) => p(*a) };
        if end != Some(from) {
            if end.is_some() {
                b.close();
            }
            b.move_to(from.0, from.1);
        }
        end = Some(match c {
            OutlineCurve::Line(_, q) => { let q = p(*q); b.line_to(q.0, q.1); q }
            OutlineCurve::Quad(_, m, q) => { let (m, q) = (p(*m), p(*q)); b.quad_to(m.0, m.1, q.0, q.1); q }
            OutlineCurve::Cubic(_, m, n, q) => { let (m, n, q) = (p(*m), p(*n), p(*q)); b.cubic_to(m.0, m.1, n.0, n.1, q.0, q.1); q }
        });
    }
    if end.is_some() {
        b.close();
    }
}
