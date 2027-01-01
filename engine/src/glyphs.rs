//! Letters and small signs for the panel, all on one picture for the graphics card: a letter is drawn once and then only put in its place.
pub use crate::icons::Icon;
use crate::icons::{self, Drawn};
use crate::boxes;
use crate::scene::Vertex;
use crate::fonts::{self, AnyFont};
use crate::words::letter;
use ab_glyph::{Font, GlyphId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;
use tiny_skia::{FillRule, Paint, PathBuilder, PixmapMut, Transform};

/// how wide and high the picture is
pub const SIDE: u32 = 2048;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    /// notes, titles, numbers beside the rows
    Plain,
    Bold,
    /// numbers and functions in formulas
    Upright,
    /// names in formulas
    Slanted,
    /// numbers and signs in formulas
    Maths,
    /// what a row says instead of what it can't show; behind the second file of Symbola
    Leaning = 6,
}
const FACES: [fonts::Source; 4] = [fonts::ARIAL, fonts::BOLD, fonts::TIMES, fonts::SLANTED];
/// Symbola, as Desmos uses it (fonts/README.txt)
const SYMBOLA: [&[u8]; 2] = [include_bytes!("../fonts/Symbola-basic.ttf"), include_bytes!("../fonts/Symbola-more.ttf")];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ink {
    /// `tall`: how many times as high as it is wide (large brackets)
    Letter { face: Face, c: char, size: f32, tall: f32 },
    /// its middle is the place
    Sign { icon: Icon, size: f32 },
    /// the same, turned by so many degrees to the right
    Turned { icon: Icon, size: f32, by: u16 },
    /// parts written while the program runs (tokens.rs), in a square so wide; its upper left corner is the place
    Drawing { which: u16, round: u16, size: f32 },
    /// the same, cut to the coloured circle it stands in
    InCircle { icon: Icon },
    Box { w: f32, h: f32 },
    /// a box with round corners (upper left, upper right, lower right, lower left), or only its rim, so wide
    Round { w: f32, h: f32, r: [f32; 4], line: f32 },
    /// what a box throws on the paper behind it
    Shadow { w: f32, h: f32, r: f32, blur: f32 },
    /// a small picture in a circle, by its number in `thumbs`; its middle is the place
    Thumb { which: u16, size: f32 },
    /// the same in a square with round corners, by its upper left one
    Tile { which: u16, size: f32 },
    /// drawn as wide and high as asked for; its upper left corner is the place (that of an integral: its foot)
    Stretched { shape: Shape, w: f32, h: f32 },
    /// What comes after it is cut to this width from the place on, and fades out over so much at its sides.
    Within { w: f32, left: f32, right: f32 },
    /// ends that
    Free,
}
/// what grows with what it holds
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    RoundL,
    RoundR,
    SquareL,
    SquareR,
    CurlyL,
    CurlyR,
    AngleL,
    AngleR,
    Pipe,
    Root,
    Integral,
    ArrowL,
    ArrowR,
    Arc,
    /// the brackets of a matrix
    WallL,
    WallR,
}
impl Shape {
    pub const ALL: [Shape; 16] = [Shape::RoundL, Shape::RoundR, Shape::SquareL, Shape::SquareR, Shape::CurlyL, Shape::CurlyR, Shape::AngleL, Shape::AngleR, Shape::Pipe, Shape::Root, Shape::Integral, Shape::ArrowL, Shape::ArrowR, Shape::Arc, Shape::WallL, Shape::WallR];
    /// of a bracket
    pub fn of(c: char, left: bool) -> Shape {
        let pair = match c {
            '(' | ')' => (Shape::RoundL, Shape::RoundR),
            '[' | ']' => (Shape::SquareL, Shape::SquareR),
            '{' | '}' => (Shape::CurlyL, Shape::CurlyR),
            '⟨' | '⟩' => (Shape::AngleL, Shape::AngleR),
            _ => (Shape::Pipe, Shape::Pipe),
        };
        if left { pair.0 } else { pair.1 }
    }
    fn draw(self, w: f32, h: f32, (x, y): (f32, f32)) -> Option<tiny_skia::Path> {
        let mut b = PathBuilder::new();
        let mirrored = matches!(self, Shape::RoundR | Shape::SquareR | Shape::CurlyR | Shape::AngleR | Shape::ArrowL | Shape::WallR);
        // in parts of the width and the height
        let at = |px: f32, py: f32| (x + w * if mirrored { 1.0 - px } else { px }, y + h * py);
        let mut line = |points: &[(f32, f32)]| {
            for (k, p) in points.iter().enumerate() {
                let (x, y) = at(p.0, p.1);
                if k == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
            }
            b.close();
        };
        // a piece of an ellipse from one angle to another, in quarters of a turn
        let bow = |out: &mut Vec<(f32, f32)>, cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32| {
            for k in 0..=16 {
                let (sin, cos) = ((from + (to - from) * k as f32 / 16.0) * std::f32::consts::FRAC_PI_2).sin_cos();
                out.push((cx + rx * cos, cy + ry * sin));
            }
        };
        match self {
            Shape::RoundL | Shape::RoundR => {
                let mut p = vec![];
                // thin at the ends, twice as thick in the middle
                let reach = (0.5f32 / 0.543).asin() / std::f32::consts::FRAC_PI_2;
                bow(&mut p, 0.9985, 0.5, 0.5755, 0.543, 2.0 + reach, 2.0 - reach);
                bow(&mut p, 0.955, 0.5, 0.7075, 0.543, 2.0 - reach, 2.0 + reach);
                line(&p);
            }
            Shape::SquareL | Shape::SquareR | Shape::WallL | Shape::WallR => {
                // one pixel thick, two for a matrix, however large it is
                let wall = matches!(self, Shape::WallL | Shape::WallR);
                let half = w * if wall { 0.091 } else { 0.0455 };
                let (tx, ty) = (half / w, half / h);
                let (l, r, t, u) = if wall { (0.318, 0.864, 0.0, 1.0) } else { (0.318, 0.727, 0.021, 0.979) };
                line(&[(r, t - ty), (l - tx, t - ty), (l - tx, u + ty), (r, u + ty), (r, u - ty), (l + tx, u - ty), (l + tx, t + ty), (r, t + ty)]);
            }
            Shape::CurlyL | Shape::CurlyR => {
                let mut p = vec![];
                bow(&mut p, 0.72, 0.14, 0.276, 0.14, 3.0, 2.0);
                bow(&mut p, 0.228, 0.371, 0.215, 0.115, 0.0, 1.0);
                bow(&mut p, 0.228, 0.629, 0.215, 0.115, 3.0, 4.0);
                bow(&mut p, 0.72, 0.86, 0.276, 0.14, 2.0, 1.0);
                p.push((0.762, 1.0));
                p.push((0.762, 0.983));
                bow(&mut p, 0.762, 0.829, 0.224, 0.154, 1.0, 2.0);
                bow(&mut p, 0.371, 0.637, 0.167, 0.137, 4.0, 3.0);
                bow(&mut p, 0.371, 0.363, 0.167, 0.137, 1.0, 0.0);
                bow(&mut p, 0.762, 0.171, 0.224, 0.154, 2.0, 3.0);
                p.push((0.762, 0.0));
                line(&p);
            }
            Shape::AngleL | Shape::AngleR => line(&[(0.68, 0.0), (0.32, 0.5), (0.68, 1.0), (0.78, 1.0), (0.42, 0.5), (0.78, 0.0)]),
            Shape::Pipe => line(&[(0.44, 0.0), (0.44, 1.0), (0.56, 1.0), (0.56, 0.0)]),
            Shape::Root => line(&[(0.0, 0.611), (0.219, 0.5), (0.39, 0.87), (0.406, 0.87), (0.9375, 0.0), (1.0, 0.0), (0.406, 1.0), (0.344, 1.0), (0.141, 0.574)]),
            Shape::ArrowL | Shape::ArrowR => line(&[(0.0, 0.0), (1.0, 0.5), (0.0, 1.0), (0.3, 0.5)]),
            Shape::Arc => {
                // one pixel thick in the middle, nothing at its ends
                let mut p = vec![];
                bow(&mut p, 0.5, 1.0, 0.5, 1.0, 2.0, 4.0);
                bow(&mut p, 0.5, 1.0, 0.5, 1.0 - 1.0 / h, 4.0, 2.0);
                line(&p);
            }
            Shape::Integral => {
                let f = fonts()[Face::Maths as usize].as_ref()?;
                let g = f.glyph_id('∫');
                let em = f.units_per_em().unwrap_or(1000.0);
                let sx = w / f.h_advance_unscaled(g);
                letter(f, g, |p| (x + p.x * sx, y - p.y * h / em), &mut b);
            }
        }
        b.finish()
    }
}
/// something to draw; a letter stands with its foot on the place, a box has its upper left corner there
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark {
    pub x: f32,
    pub y: f32,
    pub ink: Ink,
    pub color: [f32; 4],
}

#[derive(PartialEq, Eq, Hash)]
pub(crate) struct Key {
    pub font: u8,
    pub glyph: u16,
    /// in quarters of a pixel, and how far the foot is into its pixel
    pub size: u16,
    pub part: u8,
    pub tall: u16,
}
#[derive(Clone, Copy)]
pub(crate) struct Cell {
    pub at: [u32; 2],
    pub size: [u32; 2],
    pub off: [f32; 2],
}

/// a piece of the picture the card doesn't have yet
pub struct Patch {
    pub at: [u32; 2],
    pub size: [u32; 2],
    pub pixels: Vec<u8>,
}

pub struct Glyphs {
    /// from the foot up and down, for a size of 1
    reach: HashMap<(Face, char), (f32, f32)>,
    cells: HashMap<Key, Option<Cell>>,
    /// the row that is being filled: its top, its height, how far it is full
    row: [u32; 3],
    pub patches: Vec<Patch>,
    /// goes up when the picture was full and began anew: everything has to be put in place again
    pub epoch: u32,
    /// long formulas as they were set last, by their text, size, room and colour (pen.rs)
    pub sets: HashMap<(String, [u32; 6]), std::rc::Rc<crate::maths::Set>>,
    /// small pictures for the list: how wide and high, and their pixels
    pub thumbs: Vec<(u32, u32, Vec<u8>)>,
}

const ICONS: u8 = 255;
const SHAPES: u8 = 254;
pub(crate) const CORNERS: u8 = 253;
pub(crate) const SHADOWS: u8 = 252;
const THUMBS: u8 = 251;
const DRAWINGS: u8 = 250;

type Fonts = Vec<Option<AnyFont>>;
fn fonts() -> &'static Fonts {
    static ALL: OnceLock<Fonts> = OnceLock::new();
    ALL.get_or_init(|| FACES.iter().map(|f| f.font()).chain(SYMBOLA.iter().map(|f| fonts::stored(f))).chain([fonts::LEANING.font()]).collect())
}
/// read when the first sign is met that the others don't have
fn spare() -> &'static Fonts {
    static ALL: OnceLock<Fonts> = OnceLock::new();
    ALL.get_or_init(|| fonts::SPARE.iter().map(|f| fonts::file(f)).collect())
}
fn font(k: u8) -> Option<&'static AnyFont> {
    let own = fonts();
    let f = if (k as usize) < own.len() { &own[k as usize] } else { &spare()[k as usize - own.len()] };
    f.as_ref()
}
/// which font has a letter, and how wide it is for a size of 1
fn find(face: Face, c: char) -> (u8, GlyphId, f32) {
    thread_local!(static FOUND: RefCell<HashMap<(Face, char), (u8, GlyphId, f32)>> = RefCell::default());
    if let Some(f) = FOUND.with_borrow(|m| m.get(&(face, c)).copied()) {
        return f;
    }
    let own = face as u8;
    let has = |k: &u8| font(*k).is_some_and(|f| f.glyph_id(c).0 != 0);
    let order: &[u8] = match face {
        Face::Plain | Face::Bold | Face::Leaning => &[own, 2, 0],
        _ => &[own, 4, 5, 2, 0],
    };
    let own_fonts = fonts().len() as u8;
    let more = own_fonts..own_fonts + fonts::SPARE.len() as u8;
    let at = order.iter().copied().find(has).or_else(|| more.into_iter().find(has)).unwrap_or(if font(own).is_some() { own } else { 0 });
    let y = match font(at) {
        // joiners and the like take no room
        Some(_) if matches!(c, '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}') => (at, GlyphId(u16::MAX), 0.0),
        Some(f) => { let g = f.glyph_id(c); (at, g, f.h_advance_unscaled(g) / f.units_per_em().unwrap_or(1000.0)) }
        None => (at, GlyphId(u16::MAX), 0.5),
    };
    FOUND.with_borrow_mut(|m| m.insert((face, c), y));
    y
}
/// how much closer two letters stand, for a size of 1
pub fn kern(face: Face, a: char, b: char) -> f32 {
    let (a, b) = (find(face, a), find(face, b));
    font(a.0).filter(|_| a.0 == b.0 && a.1.0 != u16::MAX && b.1.0 != u16::MAX).map_or(0.0, |f| f.kern_unscaled(a.1, b.1) / f.units_per_em().unwrap_or(1000.0))
}
/// how wide a letter is, for a size of 1
pub fn wide(face: Face, c: char) -> f32 {
    find(face, c).2
}

/// a line of plain words: each letter and where it stands; gives its width
pub fn words(text: &str, size: f32, mut each: impl FnMut(char, f32)) -> f32 {
    let (mut x, mut last) = (0.0, None);
    for c in text.chars() {
        x += last.map_or(0.0, |l| kern(Face::Plain, l, c) * size);
        each(c, x);
        x += wide(Face::Plain, c) * size;
        last = Some(c);
    }
    x
}
/// the outline of a letter whose foot stands at (x, y)
pub fn trace_letter(face: Face, c: char, size: f32, tall: f32, x: f32, y: f32, b: &mut PathBuilder) {
    let (k, g, _) = find(face, c);
    if let Some(f) = font(k).filter(|_| g.0 != u16::MAX) {
        let s = size / f.units_per_em().unwrap_or(1000.0);
        letter(f, g, |p| (x + p.x * s, y - p.y * s * tall), b);
    }
}
/// a letter with its foot at nothing, by its place in a font
pub fn trace_own(font_: u8, g: GlyphId, size: f32, b: &mut PathBuilder) {
    if let Some(f) = font(font_) {
        let s = size / f.units_per_em().unwrap_or(1000.0);
        letter(f, g, |p| (p.x * s, -p.y * s), b);
    }
}
/// which font has it, if any
pub fn which(face: Face, c: char) -> Option<(u8, GlyphId)> {
    let (k, g, _) = find(face, c);
    (g.0 != u16::MAX && font(k).is_some()).then_some((k, g))
}
/// The outlines of marks, `s` times as large. `level`: letters stand on whole pixels.
pub fn trace(marks: &[Mark], s: f32, at: [f32; 2], level: bool, b: &mut PathBuilder) {
    for m in marks {
        let (x, y) = (at[0] + m.x * s, at[1] + m.y * s);
        match m.ink {
            Ink::Letter { face, c, size, tall } => trace_letter(face, c, size * s, tall, x, if level { (y - 0.01).round() } else { y }, b),
            Ink::Box { w, h } => { tiny_skia::Rect::from_xywh(x, y, w * s, h * s).map(|r| b.push_rect(r)); }
            Ink::Stretched { shape, w, h } => { shape.draw(w * s, h * s, (x, y)).map(|p| b.push_path(&p)); }
            _ => {}
        }
    }
}

impl Glyphs {
    pub fn new() -> Glyphs {
        let mut g = Glyphs { reach: HashMap::new(), cells: HashMap::new(), row: [0; 3], patches: vec![], epoch: 0, thumbs: vec![], sets: HashMap::new() };
        g.begin();
        g
    }
    /// an empty picture: this one is full, or lies on a graphics card that is gone
    pub fn anew(&mut self) {
        self.epoch += 1;
        self.begin();
        self.row = [5, 0, 0];
    }
    fn begin(&mut self) {
        self.cells.clear();
        self.patches.clear();
        // the first corner is white, for plain shapes
        self.row = [0, 4, 4];
        self.patches.push(Patch { at: [0, 0], size: [4, 4], pixels: vec![255; 64] });
    }

    pub fn wide(&mut self, face: Face, c: char, size: f32) -> f32 {
        wide(face, c) * size
    }
    pub fn width(&mut self, face: Face, text: &str, size: f32) -> f32 {
        text.chars().map(|c| self.wide(face, c, size)).sum()
    }
    /// how far a letter goes up and down from its foot, for a size of 1
    pub fn reach(&mut self, face: Face, c: char) -> (f32, f32) {
        if let Some(&r) = self.reach.get(&(face, c)) {
            return r;
        }
        let (k, g, _) = find(face, c);
        let mut r = (0.7, 0.2);
        if let Some(f) = font(k).filter(|_| g.0 != u16::MAX) {
            let mut b = PathBuilder::new();
            let s = 1.0 / f.units_per_em().unwrap_or(1000.0);
            letter(f, g, |p| (p.x * s, -p.y * s), &mut b);
            if let Some(p) = b.finish() {
                r = (-p.bounds().top(), p.bounds().bottom());
            }
        }
        self.reach.insert((face, c), r);
        r
    }

    pub(crate) fn cell(&mut self, key: Key) -> Option<Cell> {
        if let Some(c) = self.cells.get(&key) {
            return *c;
        }
        let (size, part, tall) = (key.size as f32 / 4.0, key.part as f32 / 4.0, key.tall as f32 / 64.0);
        let drawn = if key.font == ICONS {
            // (a part of a pixel to the right and lower)
            let by = if key.part >= 2 { [(key.part - 2) % 4, (key.part - 2) / 4].map(|v| v as f32 / 4.0) } else { [0.0; 2] };
            let mut d = icons::draw(key.glyph, size, key.tall - 64, by);
            if let (1, Some((off, wide, pixels))) = (key.part, &mut d) {
                let (r, middle) = (size * 14.5 / 35.0, size / 2.0);
                for (k, p) in pixels.chunks_exact_mut(4).enumerate() {
                    let (x, y) = ((k as u32 % wide[0]) as f32 + off[0] + 0.5, (k as u32 / wide[0]) as f32 + off[1] + 0.5);
                    let part = (r + 0.5 - (x - middle).hypot(y - middle)).clamp(0.0, 1.0);
                    p.iter_mut().for_each(|v| *v = (*v as f32 * part) as u8);
                }
            }
            d
        } else if key.font == SHAPES {
            Shape::ALL[(key.glyph & 63) as usize].draw(size, key.tall as f32 / 4.0, (part, (key.glyph >> 6) as f32 / 4.0)).and_then(|p| paint(&p))
        } else if key.font == CORNERS {
            boxes::corner(size, key.tall as f32 / 4.0)
        } else if key.font == SHADOWS {
            boxes::shadow(size, key.tall as f32 / 4.0)
        } else if key.font == DRAWINGS {
            crate::tokens::drawn(key.glyph, key.tall).and_then(|p| icons::draw_text(&p, size, [(key.part % 4) as f32 / 4.0, (key.part / 4) as f32 / 4.0]))
        } else if key.font == THUMBS {
            self.thumbs.get(key.glyph as usize).and_then(|(w, h, p)| boxes::thumb(*w, *h, p, size, part * 4.0))
        } else {
            let f = font(key.font)?;
            let s = size / f.units_per_em().unwrap_or(1000.0);
            let mut b = PathBuilder::new();
            letter(f, GlyphId(key.glyph), |p| (part + p.x * s, -p.y * s * tall), &mut b);
            b.finish().and_then(|p| paint(&p)).map(|(at, size, mut pixels)| {
                // the browser draws the edges of letters darker than what they cover
                for v in &mut pixels {
                    let a = *v as f32 / 255.0;
                    *v = ((a + DARKER * a * (1.0 - a)) * 255.0).round() as u8;
                }
                (at, size, pixels)
            })
        };
        let cell = drawn.map(|(off, size, pixels)| {
            if self.row[2] + size[0] + 1 > SIDE {
                self.row = [self.row[0] + self.row[1] + 1, 0, 0];
            }
            if self.row[0] + size[1] + 1 > SIDE {
                self.anew();
            }
            let at = [self.row[2], self.row[0]];
            self.row = [self.row[0], self.row[1].max(size[1]), self.row[2] + size[0] + 1];
            self.patches.push(Patch { at, size, pixels });
            Cell { at, size, off }
        });
        self.cells.insert(key, cell);
        cell
    }

    /// Four corners for each mark. `s`: pixels of the screen for one of ours; (x, y): where the marks' zero lies, in pixels of the screen.
    pub fn put(&mut self, marks: &[Mark], s: f32, x: f32, y: f32, out: &mut Vec<Vertex>) {
        let quarter = |v: f32| { let q = (v * 4.0).round(); ((q / 4.0).floor(), q.rem_euclid(4.0) as u16) };
        let mut within: Option<Within> = None;
        for m in marks {
            let from = out.len();
            let (mx, my) = (m.x * s + x, m.y * s + y);
            let (key, px, py) = match m.ink {
                Ink::Within { w, left, right } => {
                    within = Some(Within { from: mx.round(), to: (mx + w * s).round(), left: left * s, right: right * s });
                    continue;
                }
                Ink::Free => {
                    within = None;
                    continue;
                }
                Ink::Stretched { shape, w, h } => {
                    // (a browser draws such a picture from the nearest pixel on)
                    let ((px, part), (py, down)) = if shape == Shape::Integral { (quarter(mx), (my.round(), 0)) } else { ((mx.round(), 0), (my.round(), 0)) };
                    (Key { font: SHAPES, glyph: shape as u16 | down << 6, size: (w * s * 4.0).round() as u16, part: part as u8, tall: (h * s * 4.0).round() as u16 }, px, py)
                }
                Ink::Box { w, h } => {
                    // a line of one pixel is whole pixels of the screen, never more than asked for
                    let side = |a: f32, l: f32| if l == s { let from = a.round(); (from, from + s.floor().max(1.0)) } else { let from = a.round(); (from, (a + l).round().max(from + 1.0)) };
                    let ((x0, x1), (y0, y1)) = (side(mx, w * s), side(my, h * s));
                    quad(out, [x0, y0, x1, y1], [1.0, 1.0, 2.0, 2.0], m.color);
                    if let Some(i) = &within {
                        i.cut(out, from);
                    }
                    continue;
                }
                Ink::Round { w, h, r, line } => {
                    self.round(s, [mx, my, mx + w * s, my + h * s], r, line, m.color, out);
                    continue;
                }
                Ink::Shadow { w, h, r, blur } => {
                    self.shadow([mx.round(), my.round(), (mx + w * s).round(), (my + h * s).round()], r * s, blur * s, m.color, out);
                    continue;
                }
                Ink::Thumb { which, size } => {
                    let size = (size * s).round();
                    (Key { font: THUMBS, glyph: which, size: (size * 4.0) as u16, part: 0, tall: 64 }, (mx - size / 2.0).round(), (my - size / 2.0).round())
                }
                Ink::Tile { which, size } => {
                    let side = (size * s).round();
                    (Key { font: THUMBS, glyph: which, size: (side * 4.0) as u16, part: (10.0 * s) as u8, tall: 64 }, mx.round(), my.round())
                }
                Ink::Letter { face, c, size, tall } => {
                    let (font, glyph, _) = find(face, c);
                    if glyph.0 == u16::MAX || c == ' ' {
                        continue;
                    }
                    let (mut px, mut part) = (mx.floor(), ((mx - mx.floor()) * 4.0).round() as u8);
                    if part == 4 {
                        (px, part) = (px + 1.0, 0);
                    }
                    (Key { font, glyph: glyph.0, size: (size * s * 4.0).round() as u16, part, tall: (tall * 64.0).round() as u16 }, px, my.round())
                }
                Ink::Drawing { which, round, size } => {
                    let ((px, right), (py, lower)) = (quarter(mx), quarter(my));
                    (Key { font: DRAWINGS, glyph: which, size: (size * s * 4.0).round() as u16, part: (right + 4 * lower) as u8, tall: round }, px, py)
                }
                Ink::InCircle { icon } => {
                    let size = (35.0 * s).round();
                    (Key { font: ICONS, glyph: icon as u16, size: (size * 4.0) as u16, part: 1, tall: 64 }, (mx - size / 2.0).round(), (my - size / 2.0).round())
                }
                Ink::Turned { icon, size, by } => {
                    let size = (size * s).round();
                    (Key { font: ICONS, glyph: icon as u16, size: (size * 4.0) as u16, part: 0, tall: 64 + by % 360 }, (mx - size / 2.0).round(), (my - size / 2.0).round())
                }
                Ink::Sign { icon, size } => {
                    // in Desmos signs are the letters of a font that goes up 15/16 of its size: a browser puts the foot of a line on a whole pixel, and across to a quarter of one
                    let size = size * s;
                    let (up, down) = ((0.9375 * size).round(), (0.0625 * size).round());
                    // (one that stands alone has a line as high as its size around it, which begins at a whole pixel above; the others stand in a line of letters)
                    let above = (size - up - down) / 2.0;
                    let foot = (my - size / 2.0 + if icon.in_a_line() { above } else { above.floor() } + up + 0.001).round();
                    let ((px, right), (py, lower)) = (quarter(mx - size / 2.0), quarter(foot - 0.9375 * size));
                    (Key { font: ICONS, glyph: icon as u16, size: (size * 4.0).round() as u16, part: 2 + (right + 4 * lower) as u8, tall: 64 }, px, py)
                }
            };
            let Some(c) = self.cell(key) else { continue };
            let (x0, y0) = (px + c.off[0], py + c.off[1]);
            let (w, h) = (c.size[0] as f32, c.size[1] as f32);
            let at = c.at.map(|v| v as f32);
            quad(out, [x0, y0, x0 + w, y0 + h], [at[0], at[1], at[0] + w, at[1] + h], m.color);
            if let Some(i) = &within {
                i.cut(out, from);
            }
        }
    }
}

/// what is cut to a width, in pixels of the screen
struct Within {
    from: f32,
    to: f32,
    left: f32,
    right: f32,
}
impl Within {
    /// The last four corners from `at` on: cut, and in pieces where it fades
    fn cut(&self, out: &mut Vec<Vertex>, at: usize) {
        let (a, b, d) = (out[at], out[at + 1], out[at + 3]);
        let (x0, x1) = (a.at[0], b.at[0]);
        let stops = [self.from, self.from + self.left, self.to - self.right, self.to];
        if x0 >= stops[1] && x1 <= stops[2] {
            return;
        }
        out.truncate(at);
        let strong = |x: f32| {
            let l = if self.left > 0.0 { (x - self.from) / self.left } else { 1.0 };
            let r = if self.right > 0.0 { (self.to - x) / self.right } else { 1.0 };
            l.min(r).clamp(0.0, 1.0)
        };
        for k in 0..3 {
            let (l, r) = (x0.max(stops[k]), x1.min(stops[k + 1]));
            if l >= r {
                continue;
            }
            let corner = |x: f32, v: &Vertex| Vertex { at: [x, v.at[1]], uv: [a.uv[0] + (b.uv[0] - a.uv[0]) * (x - x0) / (x1 - x0), v.uv[1]], color: v.color.map(|c| c * strong(x)), ..*v };
            out.extend([corner(l, &a), corner(r, &a), corner(r, &d), corner(l, &d)]);
        }
    }
}

/// All boxes from the corner `from` on are cut to this one.
pub fn cut(out: &mut Vec<Vertex>, from: usize, [x0, y0, x1, y1]: [f32; 4]) {
    let all = out.split_off(from);
    for q in all.chunks_exact(4) {
        let (a, c) = (q[0], q[2]);
        let (l, t, r, b) = (a.at[0].max(x0), a.at[1].max(y0), c.at[0].min(x1), c.at[1].min(y1));
        if l >= r || t >= b {
            continue;
        }
        let u = |x: f32| a.uv[0] + (c.uv[0] - a.uv[0]) * (x - a.at[0]) / (c.at[0] - a.at[0]);
        let v = |y: f32| a.uv[1] + (c.uv[1] - a.uv[1]) * (y - a.at[1]) / (c.at[1] - a.at[1]);
        out.extend([(l, t), (r, t), (r, b), (l, b)].map(|(x, y)| Vertex { at: [x, y], uv: [u(x), v(y)], ..a }));
    }
}

pub(crate) fn quad(out: &mut Vec<Vertex>, [x0, y0, x1, y1]: [f32; 4], uv: [f32; 4], c: [f32; 4]) {
    let [u0, v0, u1, v1] = uv.map(|v| v / SIDE as f32);
    let color = [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]];
    out.extend([([x0, y0], [u0, v0]), ([x1, y0], [u1, v0]), ([x1, y1], [u1, v1]), ([x0, y1], [u0, v1])].map(|(at, uv)| Vertex { at, uv, size: [0.0; 3], color }));
}

/// by which the ink of a text is as much as in Desmos (0.0: as it covers)
const DARKER: f32 = 0.35;

/// an outline filled with white, cut to what it covers
fn paint(p: &tiny_skia::Path) -> Option<Drawn> {
    let b = p.bounds();
    let (left, top) = (b.left().floor(), b.top().floor());
    let (w, h) = (((b.right().ceil() - left) as u32).max(1), ((b.bottom().ceil() - top) as u32).max(1));
    if w >= SIDE / 2 || h >= SIDE / 2 {
        return None;
    }
    let mut pixels = vec![0; (w * h * 4) as usize];
    let mut map = PixmapMut::from_bytes(&mut pixels, w, h)?;
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    paint.set_color(tiny_skia::Color::WHITE);
    map.fill_path(p, &paint, FillRule::Winding, Transform::from_translate(-left, -top), None);
    Some(([left, top], [w, h], pixels))
}
