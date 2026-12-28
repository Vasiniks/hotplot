//! Letters in a web page. The browser has the fonts of the system but gives no outlines: it draws a letter large, and here the line around it is
//! followed. From there on letters are filled, turned and outlined as in the program, and come out as sharp.
use ab_glyph::{Font, GlyphId, Outline, OutlineCurve, Point, Rect};
use std::collections::HashMap;
use std::sync::Mutex;
use wasm_bindgen::JsCast;
use web_sys::CanvasRenderingContext2d as Paper;

/// units of a letter's height
const EM: f32 = 2048.0;
/// so many pixels high it is drawn: from 257 on browsers fill the outline itself, without what they do for small letters
const DRAWN: f32 = 384.0;
/// a point this near to the line between its neighbours is left out, in pixels of that drawing
const NEAR: f32 = 0.05;
/// Signs of formulas Times New Roman doesn't have: the browser would take them from anywhere, Symbola has them as Desmos shows them
const LACKS: &str = "∠∥∦≁≅≇≌▱△◯⟂⟨⟩⦣";

pub struct Traced {
    css: &'static str,
    known: Mutex<Known>,
}
#[derive(Default)]
struct Known {
    ids: HashMap<char, u16>,
    /// by their ids, from 1
    letters: Vec<char>,
    wide: HashMap<(u16, u16), f32>,
    outlines: HashMap<u16, Option<Outline>>,
}

thread_local! {
    static PAPER: Paper = paper().expect("a page has a canvas to draw letters on");
}
fn paper() -> Option<Paper> {
    let canvas: web_sys::HtmlCanvasElement = web_sys::window()?.document()?.create_element("canvas").ok()?.dyn_into().ok()?;
    let how = web_sys::ContextAttributes2d::new();
    how.set_will_read_frequently(true);
    canvas.get_context_with_context_options("2d", &how).ok()??.dyn_into().ok()
}

impl Traced {
    pub fn new(css: &'static str) -> Traced {
        Traced { css, known: Mutex::default() }
    }
    fn set(&self, p: &Paper, size: f32) {
        p.set_font(&self.css.replace("SIZE", &format!("{size}px")));
    }
    /// how far the next letter stands behind these
    fn width(&self, text: &str) -> f32 {
        PAPER.with(|p| {
            self.set(p, EM);
            p.measure_text(text).map_or(0.0, |m| m.width() as f32)
        })
    }
    fn letter(&self, id: GlyphId) -> Option<char> {
        self.known.lock().unwrap().letters.get((id.0 as usize).checked_sub(1)?).copied()
    }
    fn trace(&self, c: char) -> Option<Outline> {
        PAPER.with(|p| {
            self.set(p, DRAWN);
            let m = p.measure_text(&c.to_string()).ok()?;
            let (left, up) = (m.actual_bounding_box_left().ceil() + 2.0, m.actual_bounding_box_ascent().ceil() + 2.0);
            let (w, h) = (left + m.actual_bounding_box_right().ceil() + 2.0, up + m.actual_bounding_box_descent().ceil() + 2.0);
            if !(w > 4.0 && h > 4.0) {
                return None;
            }
            let canvas = p.canvas()?;
            // (that empties it, too)
            canvas.set_width(w as u32);
            canvas.set_height(h as u32);
            self.set(p, DRAWN);
            p.fill_text(&c.to_string(), left, up).ok()?;
            let data = p.get_image_data(0.0, 0.0, w, h).ok()?.data();
            let ink: Vec<u8> = data.0.iter().skip(3).step_by(4).copied().collect();
            let k = EM / DRAWN;
            let at = |p: [f32; 2]| Point { x: (p[0] - left as f32) * k, y: (up as f32 - p[1]) * k };
            let mut curves = vec![];
            for line in lines(&ink, w as usize) {
                curves.extend((0..line.len()).map(|i| OutlineCurve::Line(at(line[i]), at(line[(i + 1) % line.len()]))));
            }
            let bounds = Rect { min: at([0.0, h as f32]), max: at([w as f32, 0.0]) };
            (!curves.is_empty()).then_some(Outline { bounds, curves })
        })
    }
}

impl Font for Traced {
    fn units_per_em(&self) -> Option<f32> {
        Some(EM)
    }
    fn ascent_unscaled(&self) -> f32 {
        EM
    }
    fn descent_unscaled(&self) -> f32 {
        0.0
    }
    fn line_gap_unscaled(&self) -> f32 {
        0.0
    }
    fn glyph_id(&self, c: char) -> GlyphId {
        if self.css.contains("Times") && LACKS.contains(c) {
            return GlyphId(0);
        }
        let k = &mut *self.known.lock().unwrap();
        GlyphId(*k.ids.entry(c).or_insert_with(|| {
            if k.letters.len() + 1 == u16::MAX as usize {
                return 0;                                                      // no numbers left
            }
            k.letters.push(c);
            k.letters.len() as u16
        }))
    }
    fn h_advance_unscaled(&self, id: GlyphId) -> f32 {
        let Some(c) = self.letter(id) else { return 0.0 };
        if let Some(w) = self.known.lock().unwrap().wide.get(&(id.0, 0)) {
            return *w;
        }
        let w = self.width(&c.to_string());
        self.known.lock().unwrap().wide.insert((id.0, 0), w);
        w
    }
    fn h_side_bearing_unscaled(&self, _: GlyphId) -> f32 {
        0.0
    }
    fn v_advance_unscaled(&self, _: GlyphId) -> f32 {
        EM
    }
    fn v_side_bearing_unscaled(&self, _: GlyphId) -> f32 {
        0.0
    }
    fn kern_unscaled(&self, a: GlyphId, b: GlyphId) -> f32 {
        let (Some(first), Some(second)) = (self.letter(a), self.letter(b)) else { return 0.0 };
        if let Some(w) = self.known.lock().unwrap().wide.get(&(a.0, b.0)) {
            return *w;
        }
        let w = self.width(&[first, second].iter().collect::<String>()) - self.h_advance_unscaled(a) - self.h_advance_unscaled(b);
        self.known.lock().unwrap().wide.insert((a.0, b.0), w);
        w
    }
    fn outline(&self, id: GlyphId) -> Option<Outline> {
        let c = self.letter(id)?;
        if let Some(o) = self.known.lock().unwrap().outlines.get(&id.0) {
            return o.clone();
        }
        let o = self.trace(c);
        self.known.lock().unwrap().outlines.insert(id.0, o.clone());
        o
    }
    fn glyph_count(&self) -> usize {
        self.known.lock().unwrap().letters.len() + 1
    }
    fn codepoint_ids(&self) -> ab_glyph::CodepointIdIter<'_> {
        unimplemented!("nobody asks which letters there are")
    }
    fn glyph_raster_image2(&self, _: GlyphId, _: u16) -> Option<ab_glyph::v2::GlyphImage<'_>> {
        None
    }
}

/// The lines along which ink is half as dark as it can be, each closed, with the ink on their left. `w`: how wide the picture is; its rim is white.
fn lines(ink: &[u8], w: usize) -> Vec<Vec<[f32; 2]>> {
    const HALF: f32 = 127.5;
    // Between four pixels a piece of line goes from side to side: 0 the upper, 1 the right, 2 the lower, 3 the left one. By which of the four are
    // dark (upper left 1, upper right 2, lower right 4, lower left 8)
    const PIECES: [&[[usize; 2]]; 16] = [&[], &[[3, 0]], &[[0, 1]], &[[3, 1]], &[[1, 2]], &[[3, 0], [1, 2]], &[[0, 2]], &[[3, 2]], &[[2, 3]], &[[2, 0]], &[[0, 1], [2, 3]], &[[2, 1]], &[[1, 3]], &[[1, 0]], &[[0, 3]], &[]];
    // a side by its number: twice the pixel it begins at, and one more if it goes down
    let side = |at: usize, s: usize| match s { 0 => at * 2, 1 => (at + 1) * 2 + 1, 2 => (at + w) * 2, _ => at * 2 + 1 };
    let mut next: HashMap<usize, usize> = HashMap::new();
    let mut starts = vec![];
    for y in 0..ink.len() / w - 1 {
        for x in 0..w - 1 {
            let at = y * w + x;
            let four = [ink[at], ink[at + 1], ink[at + w + 1], ink[at + w]];
            let which = (0..4).filter(|&k| four[k] as f32 > HALF).map(|k| 1 << k).sum::<usize>();
            for &[from, to] in PIECES[which] {
                next.insert(side(at, from), side(at, to));
                starts.push(side(at, from));
            }
        }
    }
    let place = |s: usize| {
        let (a, b) = (s / 2, s / 2 + if s % 2 == 1 { w } else { 1 });
        let part = (HALF - ink[a] as f32) / (ink[b] as f32 - ink[a] as f32);
        let (x, y) = ((a % w) as f32 + 0.5, (a / w) as f32 + 0.5);
        if s % 2 == 1 { [x, y + part] } else { [x + part, y] }
    };
    let mut all = vec![];
    for s in starts {
        let (mut line, mut at) = (vec![], s);
        while let Some(to) = next.remove(&at) {
            line.push(place(at));
            at = to;
        }
        if line.len() > 2 {
            all.push(fewer(&line));
        }
    }
    all
}
/// the same closed line with as few points as it needs
fn fewer(line: &[[f32; 2]]) -> Vec<[f32; 2]> {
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
        if off(line[k]) > NEAR {
            keep[k] = true;
            parts.extend([(from, k), (k, to)]);
        }
    }
    line.iter().zip(keep).filter(|p| p.1).map(|p| *p.0).collect()
}
