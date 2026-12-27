//! Words as pictures: letters from a font file, filled and outlined the way a browser's canvas does it.
use crate::pictures::Picture;
use ab_glyph::{Font, FontVec, OutlineCurve};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Stroke, Transform};

pub struct Words {
    font: Option<FontVec>,
}

/// Desmos writes in Arial; the others are as wide
const FONTS: [&str; 7] = [
    "C:/Windows/Fonts/arial.ttf",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/Library/Fonts/Arial.ttf",
    "/usr/share/fonts/truetype/msttcorefonts/Arial.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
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
    /// where the first letter's foot stands within its pixel, in quarters
    pub part: [u8; 2],
}

impl Words {
    pub fn new() -> Words {
        let font = FONTS.iter().find_map(|f| FontVec::try_from_vec(std::fs::read(f).ok()?).ok());
        if font.is_none() {
            eprintln!("no font found (Arial or Liberation Sans): labels and numbers on the axes are not drawn");
        }
        Words { font }
    }

    fn line(&self, text: &str, size: f32, mut each: impl FnMut(&FontVec, ab_glyph::GlyphId, f32, f32)) -> f32 {
        let Some(f) = &self.font else { return 0.0 };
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
        self.line(text, size, |_, _, _, _| {})
    }

    /// the picture, and where its upper left corner lies from the whole pixel the text begins in
    pub fn picture(&self, t: &Text) -> Option<(Picture, [f32; 2])> {
        let mut b = PathBuilder::new();
        self.line(&t.text, t.size, |f, g, x, s| {
            let Some(o) = f.outline(g) else { return };
            let p = |p: ab_glyph::Point| (x + p.x * s, -p.y * s);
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
        });
        let (sin, cos) = t.angle.sin_cos();
        let path: Path = b.finish()?.transform(Transform::from_row(cos, -sin, sin, cos, t.part[0] as f32 / 4.0, t.part[1] as f32 / 4.0))?;
        let r = path.bounds();
        let more = t.around / 2.0 + 1.0;
        let (left, top) = ((r.left() - more).floor(), (r.top() - more).floor());
        let (width, height) = (((r.right() + more).ceil() - left) as u32, ((r.bottom() + more).ceil() - top) as u32);
        let mut pixels = vec![0; (width * height * 4) as usize];
        let mut map = PixmapMut::from_bytes(&mut pixels, width, height)?;
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        let to = Transform::from_translate(-left, -top);
        if t.around > 0.0 {
            paint.set_color(tiny_skia::Color::WHITE);
            map.stroke_path(&path, &paint, &Stroke { width: t.around, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }, to, None);
        }
        let [r, g, b, a] = t.color.map(|c| c.clamp(0.0, 1.0));
        paint.set_color(tiny_skia::Color::from_rgba(r, g, b, a)?);
        map.fill_path(&path, &paint, FillRule::Winding, to, None);
        Some((Picture { width, height, pixels }, [left, top]))
    }
}
