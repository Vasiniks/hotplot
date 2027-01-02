//! Words as pictures: letters from a font file, filled and outlined the way a browser's canvas does it.
use crate::fonts::{self, AnyFont};
use crate::pictures::Picture;
use ab_glyph::{Font, OutlineCurve};
use std::cell::RefCell;
use std::collections::HashMap;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Stroke, Transform};

pub struct Words {
    font: Option<AnyFont>,
    /// for names of variables
    slanted: Option<AnyFont>,
    /// letters that were drawn before: while the paper is zoomed the same digits come again and again
    stamps: RefCell<HashMap<Which, Stamp>>,
    /// their outlines and those of the lines around them, which take longer than to draw them: only moved for another place
    forms: RefCell<HashMap<(u8, u16, u32, u32), Form>>,
}
type Form = Option<(Path, Option<Path>)>;
/// a letter: of which font (0, 1: of the paper; from 2 on: of labels), which one, its size and the width of its line, and how far into its pixel it begins (in STEPS, and quarters)
type Which = (u8, u16, u32, u32, u16, u8);
/// Parts of a pixel at which a letter can begin. Fine ones: a hair more or less can tip an edge by the quarter of a pixel that is counted in. Digits are
/// equally wide, so they stand at few places nevertheless.
const STEPS: f32 = 1024.0;
/// that many letters are kept
const STAMPS: usize = 4000;
/// how much of each pixel a letter covers, with its line and without; where its corner lies from the pixel it begins in
struct Stamp {
    corner: [i32; 2],
    size: [usize; 2],
    around: Vec<u8>,
    inside: Vec<u8>,
}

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
        let font = fonts::ARIAL.font();
        if font.is_none() {
            crate::tell("no font found (Arial or Liberation Sans): labels and numbers on the axes are not drawn");
        }
        Words { font, slanted: fonts::SLANTED.font(), stamps: Default::default(), forms: Default::default() }
    }

    fn line(&self, text: &str, size: f32, math: bool, mut each: impl FnMut(&AnyFont, ab_glyph::GlyphId, f32, f32)) -> f32 {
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
        if t.angle == 0.0 { self.stamped(t) } else { self.drawn(t) }
    }
    /// level writing, put together from its letters
    fn stamped(&self, t: &Text) -> Option<(Picture, [f32; 2])> {
        let mut row = vec![];
        self.line(&t.text, t.size, t.math, |f, g, x, s| {
            let mut draw = |b: &mut PathBuilder| small(f, g, s, b);
            row.push(self.placed((t.math as u8, g.0, t.size), t.around, x + t.part[0] as f32 / 4.0, t.part[1], &mut draw));
        });
        self.together(&row.into_iter().map(|(w, x)| (w, [x, 0])).collect::<Vec<_>>(), t)
    }
    /// a level label, put together from its letters: one that shows a number that changes is another one every time
    pub fn label(&self, t: &Text, scale: f64) -> Option<(Picture, [f32; 2])> {
        let Some(all) = crate::labels::letters(t, scale) else { return crate::labels::picture(t, scale) };
        let row: Vec<_> = all.into_iter().map(|l| {
            let mut draw = |b: &mut PathBuilder| crate::glyphs::trace_own(l.font, l.glyph, l.size, b);
            let (which, x) = self.placed((l.font + 2, l.glyph.0, l.size), t.around, l.at[0], 0, &mut draw);
            (which, [x, l.at[1] as i32])
        }).collect();
        self.together(&row, t)
    }
    /// a letter at a place, drawn if it wasn't there before, and the pixel it begins in
    fn placed(&self, (font, glyph, size): (u8, u16, f32), around: f32, x: f32, down: u8, draw: &mut dyn FnMut(&mut PathBuilder)) -> (Which, i32) {
        let steps = (x * STEPS).round();
        let first = (steps / STEPS).floor();
        let which = (font, glyph, size.to_bits(), around.to_bits(), (steps - first * STEPS) as u16, down);
        self.stamps.borrow_mut().entry(which).or_insert_with(|| {
            let mut forms = self.forms.borrow_mut();
            let form = forms.entry((which.0, which.1, which.2, which.3)).or_insert_with(|| {
                let mut b = PathBuilder::new();
                draw(&mut b);
                let path = b.finish()?;
                let line = if around > 0.0 { Some(path.stroke(&edge(around), 1.0)?) } else { None };
                Some((path, line))
            });
            form.as_ref().and_then(|f| stamp(f, [which.4 as f32 / STEPS, which.5 as f32 / 4.0], around)).unwrap_or(Stamp { corner: [0; 2], size: [0; 2], around: vec![], inside: vec![] })
        });
        (which, first as i32)
    }
    fn together(&self, row: &[(Which, [i32; 2])], t: &Text) -> Option<(Picture, [f32; 2])> {
        let out = self.joined(row, t);
        let mut all = self.stamps.borrow_mut();
        if all.len() > STAMPS {
            all.clear();
            self.forms.borrow_mut().clear();
        }
        out
    }
    fn joined(&self, row: &[(Which, [i32; 2])], t: &Text) -> Option<(Picture, [f32; 2])> {
        let all = self.stamps.borrow();
        let all = &*all;
        let ends = |k: usize, far: usize| row.iter().map(move |(w, at)| (&all[w], at[k])).filter(|(s, _)| s.size[0] > 0).map(move |(s, at)| s.corner[k] + at + (far * s.size[k]) as i32);
        let (left, top, right, bottom) = (ends(0, 0).min()?, ends(1, 0).min()?, ends(0, 1).max()?, ends(1, 1).max()?);
        let [width, height] = [right - left, bottom - top].map(|x| x as usize);
        let (mut around, mut inside) = (vec![0u8; width * height], vec![0u8; width * height]);
        for (which, [x, down]) in row {
            let s = &all[which];
            for y in 0..s.size[1] {
                let to = (y as i32 + down + s.corner[1] - top) as usize * width + (if s.size[0] > 0 { x + s.corner[0] - left } else { 0 }) as usize;
                let from = y * s.size[0]..(y + 1) * s.size[0];
                // where two letters cover a part of a pixel each, as if they lay there by chance; the line of one never lies over another letter
                let both = |(a, b): (&mut u8, &u8)| *a = 255 - ((255 - *a as u32) * (255 - *b as u32) / 255) as u8;
                around[to..].iter_mut().zip(&s.around[from.clone()]).for_each(both);
                inside[to..].iter_mut().zip(&s.inside[from]).for_each(both);
            }
        }
        let a = t.color[3].clamp(0.0, 1.0);
        let mut pixels = Vec::with_capacity(width * height * 4);
        for (around, inside) in around.iter().zip(&inside) {
            let (line, ink) = (*around as f32 / 255.0 * a, *inside as f32 / 255.0 * a);
            for k in 0..3 {
                pixels.push(((t.color[k].clamp(0.0, 1.0) * ink + t.halo[k].clamp(0.0, 1.0) * line * (1.0 - ink)) * 255.0).round() as u8);
            }
            pixels.push(((ink + line * (1.0 - ink)) * 255.0).round() as u8);
        }
        Some((Picture { width: width as u32, height: height as u32, pixels }, [left as f32, top as f32]))
    }
    fn drawn(&self, t: &Text) -> Option<(Picture, [f32; 2])> {
        let mut b = PathBuilder::new();
        self.line(&t.text, t.size, t.math, |f, g, x, s| {
            letter(f, g, |p| (x + p.x * s, -p.y * s), &mut b);
        });
        let (sin, cos) = t.angle.sin_cos();
        let path: Path = b.finish()?.transform(Transform::from_row(cos, -sin, sin, cos, t.part[0] as f32 / 4.0, t.part[1] as f32 / 4.0))?;
        filled(&path, t)
    }
}

fn stamp((path, line): &(Path, Option<Path>), [x, y]: [f32; 2], around: f32) -> Option<Stamp> {
    let r = path.bounds().transform(Transform::from_translate(x, y))?;
    let more = around / 2.0 + 1.0;
    let (left, top) = ((r.left() - more).floor(), (r.top() - more).floor());
    let size = [((r.right() + more).ceil() - left) as usize, ((r.bottom() + more).ceil() - top) as usize];
    let layer = |path: &Path| -> Option<Vec<u8>> {
        let mut pixels = vec![0; size[0] * size[1] * 4];
        let mut map = PixmapMut::from_bytes(&mut pixels, size[0] as u32, size[1] as u32)?;
        map.fill_path(path, &Paint { anti_alias: true, ..Default::default() }, FillRule::Winding, Transform::from_translate(x - left, y - top), None);
        Some(pixels.iter().skip(3).step_by(4).copied().collect())
    };
    Some(Stamp { corner: [left as i32, top as i32], size, around: match line { Some(l) => layer(l)?, None => vec![0; size[0] * size[1]] }, inside: layer(path)? })
}
fn edge(width: f32) -> Stroke {
    Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }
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
        paint.set_color(tiny_skia::Color::from_rgba(r, g, b, t.color[3].clamp(0.0, 1.0))?);          // the edge fades with its text
        map.stroke_path(path, &paint, &edge(t.around), to, None);
    }
    let [r, g, b, a] = t.color.map(|c| c.clamp(0.0, 1.0));
    paint.set_color(tiny_skia::Color::from_rgba(r, g, b, a)?);
    map.fill_path(path, &paint, FillRule::Winding, to, None);
    Some((Picture { width, height, pixels }, [left, top]))
}

/// the outline of one letter, each of its points moved by `to`
pub fn letter(f: &AnyFont, g: ab_glyph::GlyphId, to: impl Fn(ab_glyph::Point) -> (f32, f32), b: &mut PathBuilder) {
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

/// One that is drawn at its size, `s` pixels to a unit. In a page letters are followed from large ones (`traced`): hundreds of lines, and each of their
/// corners would be rounded, where at the size of a number on an axis a few dozen look the same.
fn small(f: &AnyFont, g: ab_glyph::GlyphId, s: f32, b: &mut PathBuilder) {
    let straight = f.outline(g).filter(|o| o.curves.iter().all(|c| matches!(c, OutlineCurve::Line(..))));
    let Some(o) = straight else { return letter(f, g, |p| (p.x * s, -p.y * s), b) };
    let mut line: Vec<[f32; 2]> = vec![];
    let mut end = None;
    let mut done = |line: &mut Vec<[f32; 2]>| {
        for (k, p) in if line.len() > 2 { fewer(line, 0.015) } else { vec![] }.iter().enumerate() {
            if k == 0 { b.move_to(p[0], p[1]) } else { b.line_to(p[0], p[1]) }
        }
        if line.len() > 2 { b.close() }
        line.clear();
    };
    for c in &o.curves {
        let OutlineCurve::Line(from, to) = c else { continue };
        if end != Some(*from) { done(&mut line) }
        line.push([from.x * s, -from.y * s]);
        end = Some(*to);
    }
    done(&mut line);
}
/// the same closed line with as few points as it needs to stay this `near`
pub fn fewer(line: &[[f32; 2]], near: f32) -> Vec<[f32; 2]> {
    let far = |p: [f32; 2]| (p[0] - line[0][0]).hypot(p[1] - line[0][1]);
    let middle = (0..line.len()).max_by(|&a, &b| far(line[a]).total_cmp(&far(line[b]))).unwrap();
    let mut keep = vec![false; line.len()];
    (keep[0], keep[middle]) = (true, true);
    let mut parts = vec![(0, middle), (middle, line.len())];
    while let Some((from, to)) = parts.pop() {
        let (a, b) = (line[from], line[to % line.len()]);
        let long = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
        let off = |p: [f32; 2]| ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])).abs() / long;
        let Some(k) = (from + 1..to).max_by(|&i, &j| off(line[i]).total_cmp(&off(line[j]))) else { continue };
        if off(line[k]) > near {
            keep[k] = true;
            parts.extend([(from, k), (k, to)]);
        }
    }
    line.iter().zip(keep).filter(|p| p.1).map(|p| *p.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_make_the_same_labels() {
        let words = Words::new();
        if words.font.is_none() {
            return;
        }
        for (text, whole) in [("Error X: -12.75", true), ("two\nlines, AVA", true), ("so `x_{1}+2` is", true), ("`\\sqrt{x}`", false), (" ", true)] {
            for (size, around, scale) in [(14.0f32, 3.0f32, 1.0f64), (21.0, 4.5, 1.25), (30.0, 0.0, 2.0)] {
                let t = Text { text: text.into(), size, angle: 0.0, color: [0.1, 0.4, 0.9, 0.8], around, halo: [1.0, 0.95, 0.9], math: false, part: [1, 2] };
                assert_eq!(crate::labels::letters(&t, scale).is_some(), whole, "{text:?}");
                let (a, b) = (words.label(&t, scale), crate::labels::picture(&t, scale));
                let (Some((a, ca)), Some((b, cb))) = (a, b) else { assert_eq!(text, " "); continue };
                let at = |p: &Picture, c: [f32; 2], x: i32, y: i32, k: usize| {
                    let (x, y) = (x - c[0] as i32, y - c[1] as i32);
                    if x < 0 || y < 0 || x >= p.width as i32 || y >= p.height as i32 { 0 } else { p.pixels[(y as usize * p.width as usize + x as usize) * 4 + k] as i32 }
                };
                let (left, top) = (ca[0].min(cb[0]) as i32 - 1, ca[1].min(cb[1]) as i32 - 1);
                let (mut most, mut sum, mut many) = (0, 0, 0);
                for y in top..top + a.height.max(b.height) as i32 + 4 {
                    for x in left..left + a.width.max(b.width) as i32 + 4 {
                        for k in 0..4 {
                            let off = (at(&a, ca, x, y, k) - at(&b, cb, x, y, k)).abs();
                            (most, sum, many) = (most.max(off), sum + off, many + 1);
                        }
                    }
                }
                println!("{text:?} {size} {scale}: {most} {:.3}", sum as f64 / many as f64);
                // (a long text has many places where the lines of two letters meet)
                assert!(most <= if around > 0.0 { 64 } else { 24 } && sum as f64 / many as f64 <= if around > 0.0 { 0.5 } else { 0.1 }, "{text:?} {size} {scale}: off by {most}, {:.2} on average", sum as f64 / many as f64);
            }
        }
    }
    /// put together from letters a text looks as if it were drawn whole
    #[test]
    fn letters_make_the_same_words() {
        let words = Words::new();
        if words.font.is_none() {
            return;
        }
        for (text, math) in [("0", false), ("-0.75", false), ("1234567890", false), ("2.5\u{d7}10", false), ("AVA To. fij", false), ("x", true), (" 7 ", false)] {
            for (size, around, alpha) in [(14.0, 3.0, 1.0), (17.5, 3.75, 0.4), (30.0, 0.0, 0.8)] {
                for part in [[0, 0], [1, 2], [3, 3]] {
                    let t = Text { text: text.into(), size, angle: 0.0, color: [0.1, 0.4, 0.9, alpha], around, halo: [1.0, 0.95, 0.9], math, part };
                    let ((a, ca), (b, cb)) = (words.picture(&t).unwrap(), words.drawn(&t).unwrap());
                    let at = |p: &Picture, c: [f32; 2], x: i32, y: i32, k: usize| {
                        let (x, y) = (x - c[0] as i32, y - c[1] as i32);
                        if x < 0 || y < 0 || x >= p.width as i32 || y >= p.height as i32 { 0 } else { p.pixels[(y as usize * p.width as usize + x as usize) * 4 + k] as i32 }
                    };
                    let (mut most, mut sum, mut many) = (0, 0, 0);
                    for y in ca[1].min(cb[1]) as i32 - 1..size as i32 * 2 {
                        for x in ca[0].min(cb[0]) as i32 - 1..a.width.max(b.width) as i32 + 3 {
                            for k in 0..4 {
                                let off = (at(&a, ca, x, y, k) - at(&b, cb, x, y, k)).abs();
                                (most, sum, many) = (most.max(off), sum + off, many + 1);
                            }
                        }
                    }
                    // single pixels where the lines of two letters meet; the letters themselves are the same
                    assert!(most <= if around > 0.0 { 64 } else { 24 } && sum as f64 / many as f64 <= 0.25, "{text:?} {size} {part:?}: off by {most}, {:.2} on average", sum as f64 / many as f64);
                }
            }
        }
        let many = words.stamps.borrow().len();
        words.picture(&Text { text: "0".into(), size: 14.0, angle: 0.0, color: [1.0; 4], around: 3.0, halo: [0.0; 3], math: false, part: [0; 2] });
        assert_eq!(many, words.stamps.borrow().len(), "drawn again for another colour");
    }
}
