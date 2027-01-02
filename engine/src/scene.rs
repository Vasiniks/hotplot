//! From what a graph shows to triangles: everything a frame needs, in the order it is drawn. Places are in pixels from the upper left.
use crate::areas::{Area, Looks, Numbers, Part, Programs};
use crate::live::{MORE, STILL};
use web_time::Instant;
use crate::curves::{Drawn, Shape};
use crate::frame::{Corners, Place, What};
use crate::graph::{Graph, Kind};
use crate::labels::{self, Inked};
use crate::paper::{Look, Mark, Paper};
use crate::pictures::Picture;
use crate::mouse::{Marks, Of};
use crate::plots::Plot;
use crate::shade;
use crate::tiles::{log10, power10, Grid};
use crate::flat::Plan;
use crate::areas::Program;
use crate::value::Val;
use crate::words::{Text, Words};
#[path = "objects.rs"]
pub mod objects;
use lyon_tessellation::math::point;
use lyon_tessellation::path::{Path, Polygon};
use lyon_tessellation::{BuffersBuilder, FillOptions, FillTessellator, FillVertex, LineCap, LineJoin, StrokeOptions, StrokeTessellator, StrokeVertex, VertexBuffers};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// how much wider a box with a button is, in pixels
const EXPORT: f64 = 21.6;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub at: [f32; 2],
    pub uv: [f32; 2],
    /// of the whole picture in pixels, for smooth edges (0: a plain shape); which of its smaller copies is drawn
    pub size: [f32; 3],
    pub color: [f32; 4],
}

/// A disc or a square, whole on the card: triangles for a hundred thousand of them would be sixty times as much.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Dot {
    pub at: [f32; 2],
    pub r: f32,
    /// 1.0 or 0.0
    pub round: f32,
    pub color: [f32; 4],
}

#[derive(Clone, Copy, PartialEq)]
pub enum Paint {
    Plain,
    /// from which of `Sheet::dots` up to which
    Dots(u32, u32),
    Picture(usize),
    Words(usize),
    /// one of `Sheet::meshes`, between the triangles before and after it
    Mesh(usize),
    /// one of `Sheet::areas`
    Area(usize),
    /// one of `Sheet::covers`: how much of each pixel the lines on it cover
    Cover(usize),
}

/// See-through lines that may lie on themselves: they are first drawn solid beside each other, and then each is laid on the graph. All of them in
/// one go: a graph can have hundreds, and a picture of its own for each would take the card far longer than the lines.
#[derive(Clone, PartialEq, Default)]
pub struct Cover {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// up to which index, and outside of which box (left, top, width, height) nothing is drawn: for lines that go on where the graph ends
    pub cuts: Vec<(u32, Option<[u32; 4]>)>,
    pub size: [u32; 2],
    /// where the next line goes: beside the last one, or below the highest of its row
    next: [u32; 3],
}
impl Cover {
    fn place(&mut self, w: u32, h: u32) -> Option<[u32; 2]> {
        let [mut x, mut y, mut high] = self.next;
        if x + w > self.size[0] {
            (x, y, high) = (0, y + high, 0);
        }
        if x + w > self.size[0] || y + h > self.size[1] {
            return None;
        }
        self.next = [x + w + 1, y, high.max(h + 1)];
        Some([x, y])
    }
}

/// triangles that stay on the card for as long as they are drawn, in the pixels of the view they were made for
pub struct Mesh {
    pub id: u64,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// ... there
    pub card: Option<crate::gpu::Rooms>,
}
impl Drop for Mesh {
    fn drop(&mut self) {
        crate::crew::away((std::mem::take(&mut self.vertices), std::mem::take(&mut self.indices)));
    }
}
/// what decides how a curve looks but its form
#[derive(Clone, PartialEq)]
pub struct Style {
    shape: Shape,
    area: bool,
    lines: bool,
    how: Dash,
    scale: f64,
    /// for each element the colour of the area, that of the line and its width
    pub each: Vec<([f32; 4], [f32; 4], f64)>,
}
impl Style {
    /// the border of an area says whether it belongs to it, whatever style was chosen
    fn of(&self, d: &Drawn) -> Dash {
        if d.open { Dash::Dashed } else if self.area { Dash::Solid } else { self.how }
    }
}
impl Mesh {
    /// `more`: so many pixels of the graph around it are wanted too
    pub fn new(all: &[Drawn], s: &Style, v: &View, more: f64) -> Mesh {
        static MANY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        // one for the area of each element, and some for its line: as few places as a thread is worth its while for
        type Pieces = Vec<Vec<[f32; 2]>>;
        let look = |d: &Drawn| s.each.get(d.index as usize).copied();
        let lines: Vec<(usize, Pieces)> = crate::crew::all(all.len(), |n| {
            let d = &all[n];
            let mut pieces: Pieces = if s.lines && look(d).is_some() { d.lines.iter().map(|l| l.iter().map(|p| v.at(p[0], p[1])).collect()).collect() } else { vec![] };
            if s.of(d) == Dash::Solid {
                if look(d).is_some_and(|l| l.2 == 1.0) { on_pixels(&mut pieces, s.scale) }
            } else if s.shape == Shape::Plane {
                pieces = rightwards(pieces);
            }
            let mut out: Vec<Pieces> = vec![];
            let mut places = usize::MAX;
            for p in pieces {
                if places > 20_000 {
                    out.push(vec![]);
                    places = 0;
                }
                places += p.len();
                out.last_mut().unwrap().push(p);
            }
            out.into_iter().map(|p| (n, p)).collect::<Vec<_>>()
        }).into_iter().flatten().collect();
        let mut todo: Vec<(usize, Option<&Pieces>)> = (0..all.len()).map(|n| (n, None)).chain(lines.iter().map(|(n, p)| (*n, Some(p)))).collect();
        // an area lies under its own line
        todo.sort_by_key(|t| (t.0, t.1.is_some()));
        let parts = crate::crew::all(todo.len(), |k| {
            let (n, pieces) = todo[k];
            let (d, mut sheet) = (&all[n], Sheet::default());
            let Some((inner, outer, wide)) = look(d) else { return sheet };
            let Some(pieces) = pieces else {
                sheet.triangles(&d.area, v, inner);
                return sheet;
            };
            let (mut pieces, w) = match s.of(d) {
                Dash::Solid => (pieces.clone(), (wide * s.scale) as f32),
                how => dash(pieces, how, wide * s.scale, s.shape, v, s.scale, more * s.scale),
            };
            pieces.iter_mut().for_each(|p| fewer(p, if more > 0.0 { 0.1 } else { 0.02 }));
            stroke(&pieces, false, true, w, &mut sheet, outer);
            sheet
        });
        let mut m = Mesh { id: MANY.fetch_add(1, std::sync::atomic::Ordering::Relaxed), vertices: vec![], indices: vec![], card: None };
        for p in parts {
            if m.vertices.is_empty() {
                (m.vertices, m.indices) = (p.vertices, p.indices);
                continue;
            }
            let from = m.vertices.len() as u32;
            m.vertices.extend(p.vertices);
            m.indices.extend(p.indices.iter().map(|i| i + from));
        }
        m
    }
}

#[derive(Default)]
pub struct Sheet {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// what is painted on the triangles up to here
    pub parts: Vec<(Paint, u32)>,
    /// how each is scaled and then moved, across and down
    pub meshes: Vec<(Arc<Mesh>, [f32; 4])>,
    pub areas: Vec<Arc<Area>>,
    pub covers: Vec<Cover>,
    pub dots: Vec<Dot>,
    /// what the areas of an item look like, from the first of them on: only for labels that look for a free place
    pub forms: Vec<(usize, Arc<Vec<Drawn>>, Style, View)>,
    /// pixels of the screen for one of the graph's
    pub scale: f64,
    /// a graph of the 3D calculator: only this is drawn
    pub solid: Option<crate::solid::Solid>,
    pub paper: [f64; 3],
    /// everything comes out in the opposite colours
    pub inverted: bool,
    /// words that were not needed before
    pub new_words: Vec<(usize, Picture)>,
}

impl Sheet {
    fn triangles(&mut self, all: &[[[f64; 2]; 3]], v: &View, c: [f32; 4]) {
        if all.is_empty() || !(c[3] > 0.0) {
            return;
        }
        let mut last: Option<(&[[f64; 2]; 3], u32)> = None;
        for t in all {
            let from = self.vertices.len() as u32;
            // it goes on around the same corner as the one before
            let first = match last {
                Some((l, first)) if l[0] == t[0] && l[2] == t[1] => {
                    self.vertices.push(plain(v.at(t[2][0], t[2][1]), c));
                    self.indices.extend([first, from - 1, from]);
                    first
                }
                _ => {
                    self.vertices.extend(t.iter().map(|p| plain(v.at(p[0], p[1]), c)));
                    self.indices.extend([from, from + 1, from + 2]);
                    from
                }
            };
            last = Some((t, first));
        }
        self.end(Paint::Plain);
    }
    /// a mesh that was made for another view
    fn mesh(&mut self, m: Arc<Mesh>, made: &View, now: &View) {
        let by = [now.unit / made.unit, now.unit_y / made.unit_y];
        self.meshes.push((m, [by[0], by[1], (made.left - now.left) * now.unit, (now.top - made.top) * now.unit_y].map(|x| x as f32)));
        self.parts.push((Paint::Mesh(self.meshes.len() - 1), self.indices.len() as u32));
    }
    fn dot(&mut self, d: Dot) {
        self.dots.push(d);
        let (n, to) = (self.dots.len() as u32, self.indices.len() as u32);
        match self.parts.last_mut() {
            Some((Paint::Dots(_, end), t)) if *t == to => *end = n,
            _ => self.parts.push((Paint::Dots(n - 1, n), to)),
        }
    }
    /// those of some dots that touch a box, as triangles
    pub fn dots_there(&self, (from, to): (u32, u32), [l, t, r, b]: [f32; 4]) -> Sheet {
        let mut s = Sheet::default();
        for d in &self.dots[from as usize..to as usize] {
            let ([x, y], a) = (d.at, d.r + 1.0);
            if x + a < l || x - a > r || y + a < t || y - a > b {
                continue;
            }
            if d.round == 1.0 {
                stroke(&[vec![d.at]], false, true, d.r * 2.0, &mut s, d.color);
            } else {
                let n = s.vertices.len() as u32;
                s.vertices.extend([(-d.r, -d.r), (d.r, -d.r), (d.r, d.r), (-d.r, d.r)].map(|q| plain([x + q.0, y + q.1], d.color)));
                s.indices.extend([0, 1, 2, 0, 2, 3].map(|k| n + k));
            }
        }
        s
    }
    fn end(&mut self, paint: Paint) {
        let to = self.indices.len() as u32;
        match self.parts.last_mut() {
            Some(l) if l.0 == paint => l.1 = to,
            Some(l) if l.1 == to => {}
            _ => self.parts.push((paint, to)),
        }
    }
    pub fn same(&self, o: &Sheet) -> bool {
        self.vertices == o.vertices && self.indices == o.indices && self.parts == o.parts && self.meshes.len() == o.meshes.len() && self.meshes.iter().zip(&o.meshes).all(|(a, b)| a.0.id == b.0.id && a.1 == b.1) && self.areas.len() == o.areas.len() && self.areas.iter().zip(&o.areas).all(|(a, b)| a.same(b)) && self.covers == o.covers && self.dots == o.dots && self.scale == o.scale && self.paper == o.paper && self.inverted == o.inverted
            && match (&self.solid, &o.solid) { (None, None) => true, (Some(a), Some(b)) => a.same(b), _ => false }
    }
}

/// a number, or one for each element
struct Many(Val);
impl Many {
    fn at(&self, k: usize) -> f64 {
        match &self.0 {
            Val::Nums(l) => l.get(k).map_or(f64::NAN, |n| n.v()),
            v => v.num().v(),
        }
    }
}

pub struct Scene {
    /// for each item its picture, and those for the mouse over it and the button held on it
    pictures: Vec<[Option<usize>; 3]>,
    /// of the pictures themselves
    sizes: Vec<(u32, u32)>,
    order: Vec<usize>,
    words: Words,
    known: Vec<(Known, [f32; 2], [f32; 2], u64)>,
    /// how much of what is behind them they cover
    dark: HashMap<usize, f32>,
    look: Look,
    /// the graph paper, as long as nothing about it changes
    sheet: Option<(PaperKey, serde_json::Value, Vec<Mark>)>,
    /// where the labels stand that chose their place, by item and element, and when they were last drawn
    placed: HashMap<(usize, u64), (usize, u64)>,
    fill: FillTessellator,
    stroke: StrokeTessellator,
    count: u64,
    /// pixels of the screen for one of the graph's
    pub scale: f64,
    /// what the mouse does: set before every picture
    pub marks: Marks,
    /// where the boxes with coordinates lie now, in pixels of the graph
    pub noted: Vec<[f64; 4]>,
    /// with a button that puts the point into the list; then these are where such boxes lie, and what the button writes
    pub exports: bool,
    /// a picture doesn't wait for curves that take long
    pub live: bool,
    curves: HashMap<String, crate::live::Item>,
    /// where their triangles go
    pub card: Option<wgpu::Device>,
    /// it draws areas itself
    pub programs: Option<Arc<Programs>>,
    /// ... also where the processor's picture is there already and nothing has moved
    pub card_first: bool,
    /// bytes that are left on it for areas of this picture, and what is taken of them for what one needs on the way
    room: [u64; 2],
    /// where the corners of pixels are for areas on the card, the last ones that were worked out
    corners: Option<(Grid, Part, Vec<f32>)>,
    /// milliseconds that went into looking whether the card's numbers are good enough, in this picture
    checked: f64,
    /// the paper in the last picture, and when it came to be there
    moved: Option<(View, Instant)>,
    /// a shape in the box is still coarse (space.rs)
    coarse: bool,
    /// steps of formulas for areas on the card, of this picture and the last one
    work: [f64; 2],
    pub exported: Vec<([f64; 4], String)>,
    /// for the 3D calculator
    cube: Option<crate::cube::Cube>,
}

/// view, size and look
type PaperKey = ([f64; 4], (f64, f64), Look);

/// what a picture made here shows
#[derive(Clone, PartialEq)]
enum Known {
    /// free
    Nothing,
    Text(Text),
    /// of a point
    Label(Text),
    /// a box with coordinates
    /// and whether it has room for a button
    Note(Text, bool),
    /// a label in its field
    Field(Text),
}

/// a label that still needs its place
struct Label {
    who: (usize, u64),
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    /// where its middle may be, from the point
    some: Vec<(f64, f64)>,
    text: Text,
    /// it can be changed: it stands in a white field
    field: bool,
}
impl Label {
    fn middle(&self, (dx, dy): (f64, f64)) -> (f64, f64) {
        let (sin, cos) = (self.text.angle as f64).sin_cos();
        (self.x + dx * cos + dy * sin, self.y - dx * sin + dy * cos)
    }
    /// the box it covers
    fn covers(&self, place: (f64, f64)) -> [f64; 4] {
        let ((x, y), (sin, cos)) = (self.middle(place), (self.text.angle as f64).sin_cos());
        let (w, h) = ((self.w * cos.abs() + self.h * sin.abs()) / 2.0, (self.w * sin.abs() + self.h * cos.abs()) / 2.0);
        [x - w, y - h, x + w, y + h]
    }
}

/// where the graph lies on the screen
#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub left: f64,
    pub top: f64,
    /// pixels to one unit across and up: rounded sides of the graph make them a little different
    pub unit: f64,
    pub unit_y: f64,
    pub width: f64,
    pub height: f64,
    /// on an axis with equal steps for equal factors `left`, `top` and the units count powers of ten
    pub log: [bool; 2],
}
impl View {
    pub fn new(g: &Graph, scale: f64) -> View {
        let log = g.log_axes();
        let [left, right, bottom, top] = g.viewport;
        let of = |v: f64, log: bool| if log { v.log10() } else { v };
        let ([left, right], [bottom, top]) = ([left, right].map(|v| of(v, log[0])), [bottom, top].map(|v| of(v, log[1])));
        View { left, top, unit: g.size.0 * scale / (right - left), unit_y: g.size.1 * scale / (top - bottom), width: g.size.0 * scale, height: g.size.1 * scale, log }
    }
    /// the place on the graph under a pixel
    pub fn under(&self, x: f64, y: f64) -> [f64; 2] {
        let (x, y) = (self.left + x / self.unit, self.top - y / self.unit_y);
        [if self.log[0] { power10(x) } else { x }, if self.log[1] { power10(y) } else { y }]
    }
    /// the pixel of a place, exactly
    pub fn pixel(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let on = |v: f64, log: bool| if log { log10(v) } else { v };
        [(on(x, self.log[0]) - self.left) * self.unit, (self.top - on(y, self.log[1])) * self.unit_y]
    }
    pub fn at(&self, mut x: f64, mut y: f64) -> [f32; 2] {
        if self.log[0] {
            x = log10(x.max(1e-300));
        }
        if self.log[1] {
            y = log10(y.max(1e-300));
        }
        // far away is as good as anywhere outside, and stays exact enough
        let far = |v: f64| v.clamp(-1e6, 1e6) as f32;
        [far((x - self.left) * self.unit), far((self.top - y) * self.unit_y)]
    }
}

pub fn color_of(text: &str) -> Option<[f32; 4]> {
    // Desmos draws the green of its older palette a little darker
    let h = if text == "#388c46" { "348543" } else { text.strip_prefix('#')? };
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(match h.len() {
        3 => [(v >> 8 & 15) as f32 / 15.0, (v >> 4 & 15) as f32 / 15.0, (v & 15) as f32 / 15.0, 1.0],
        6 => [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, 1.0],
        _ => return None,
    })
}
/// with the opacity multiplied in
/// the same colour a fifth darker
fn darker([r, g, b, a]: [f32; 4]) -> [f32; 4] {
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let light = (high + low) / 2.0;
    let new = (light - 0.2).max(0.0);
    // as much colour for its lightness as before
    let room = |l: f32| 1.0 - (2.0 * l - 1.0).abs();
    let part = if room(light) > 0.0 { room(new) / room(light) } else { 0.0 };
    let one = |c: f32| (new + (c - light) * part).clamp(0.0, 1.0);
    [one(r), one(g), one(b), a]
}
/// how much more an area is filled with the mouse over it, with the button held
fn lighter(lit: Option<bool>) -> f64 {
    match lit { Some(true) => 0.05, Some(false) => 0.1, None => 0.0 }
}
fn faint(c: [f32; 4], opacity: f64) -> [f32; 4] {
    let a = c[3] * opacity.clamp(0.0, 1.0) as f32;
    [c[0] * a, c[1] * a, c[2] * a, a]
}

/// milliseconds in a picture after which no more is looked at of what the card draws well enough, as far as is known
const CHECKS: f64 = 1.0;
/// a formula of so many steps is looked at in every picture
const QUICK: f64 = 100.0;
impl Scene {
    /// `pictures`: for each item the numbers of its pictures
    pub fn new(g: &Graph, (pictures, sizes): (Vec<[Option<usize>; 3]>, Vec<(u32, u32)>), scale: f64) -> Scene {
        Scene { coarse: false, pictures, sizes, order: g.order(), words: Words::new(), known: vec![], dark: HashMap::new(), look: Look::of(&g.options), sheet: None, placed: HashMap::new(), fill: FillTessellator::new(), stroke: StrokeTessellator::new(), count: 0, scale, marks: Marks::default(), noted: vec![], exports: false, live: false, card: None, programs: None, card_first: false, room: [0; 2], corners: None, checked: 0.0, moved: None, work: [0.0; 2], curves: HashMap::new(), exported: vec![], cube: None }
    }

    /// pictures for a window: they don't wait for curves, and the card draws areas itself
    pub fn for_window(&mut self, gpu: &crate::gpu::Gpu) {
        (self.live, self.card) = (true, Some(gpu.device.clone()));
        self.card_first = crate::areas::FIRST.load(std::sync::atomic::Ordering::Relaxed);
        self.programs = crate::areas::ON.load(std::sync::atomic::Ordering::Relaxed).then(|| gpu.areas.programs.clone());
    }
    /// the graph has other items: letters that are ready are kept
    pub fn renew(&mut self, g: &Graph, (pictures, sizes): (Vec<[Option<usize>; 3]>, Vec<(u32, u32)>)) {
        (self.pictures, self.sizes, self.order) = (pictures, sizes, g.order());
    }
    /// what is in the box of the 3D calculator, and what stands around it
    fn solid(&mut self, g: &mut Graph) -> crate::solid::Solid {
        // (while it turns most of a picture's time is for the turning)
        let s = g.space.as_mut().unwrap();
        let moves = s.grab.is_some() || s.speed != 0.0;
        s.left = if moves { 8.0 } else { 13.0 };
        let (bodies, waits) = if self.live { g.bodies(if moves { 10.0 } else { 30.0 }) } else { ((0..g.items.len()).filter_map(|i| g.body(i)).collect(), false) };
        let mut out = crate::solid::Solid { bodies, ..Default::default() };
        self.coarse = waits || g.coarse();
        let space = g.space.as_ref().unwrap();
        let [w, h] = [g.size.0.max(1.0), g.size.1.max(1.0)];
        out.eye = space.look((w, h));
        self.cube.get_or_insert_with(Default::default).draw(space, (w, h), self.scale, &self.look, &mut out);
        out
    }
    pub fn draw(&mut self, g: &mut Graph, sheet: &mut Sheet) {
        self.count += 1;
        sheet.vertices.clear();
        sheet.indices.clear();
        sheet.parts.clear();
        sheet.meshes.clear();
        sheet.areas.clear();
        sheet.covers.clear();
        sheet.dots.clear();
        sheet.forms.clear();
        sheet.scale = self.scale;
        self.room = [crate::areas::ROOM[0].max((g.size.0 * g.size.1 * self.scale * self.scale) as u64 * crate::areas::ROOM[1]), 0];
        self.work = [0.0, self.work[0]];
        self.checked = 0.0;
        g.live = self.live;
        // milliseconds for curves in this picture
        let mut left = 8.0;
        self.look = Look::of(&g.options);
        let paper = self.look.paper;
        sheet.inverted = self.look.inverted;
        sheet.paper = [paper[0] as f64, paper[1] as f64, paper[2] as f64];
        sheet.solid = None;
        if g.space.is_some() {
            sheet.solid = Some(self.solid(g));
            return;
        }
        let view = View::new(g, self.scale);
        if self.moved.as_ref().is_none_or(|m| m.0 != view) {
            // (the first picture isn't a movement)
            let before = self.moved.replace((view, Instant::now()));
            g.moving = self.live && before.is_some();
        } else if self.moved.as_ref().unwrap().1.elapsed() >= STILL {
            g.moving = false;
        }
        if g.names.geometry {
            self.order = objects::order(g);
        }
        let mut paper_done = false;
        // points that can be moved lie over everything else, also those of a table
        let mut above = vec![];
        for k in 0..self.order.len() {
            let i = self.order[k];
            if !paper_done && !(g.items[i].kind == Kind::Image && !g.items[i].front) {
                paper_done = true;
                self.paper(g, sheet);
            }
            if g.items[i].hidden {
                continue;
            }
            if self.live && g.items[i].curve.is_some() && self.live_curve(g, i, &view, sheet, &mut left) {
                continue;
            }
            g.show(i);
            let shown = g.shown[i].take().unwrap();
            match &shown.what {
                What::Nothing => {
                    for (k, p) in g.plots(i).into_iter().enumerate() {
                        self.plot(g, i, k, &p, false, &view, sheet);
                        if p.holds(&g.items[i].json) && above.last() != Some(&i) {
                            above.push(i);
                        }
                    }
                }
                What::Pictures(places, mask) => {
                    if let [Some(p), hovered, pressed] = self.pictures[i] {
                        for place in places {
                            let p = match self.lit(i, place.index) { Some(true) => pressed.or(hovered).unwrap_or(p), Some(false) => hovered.unwrap_or(p), None => p };
                            self.picture(&view, sheet, p, place, mask.of(place.index));
                        }
                    }
                }
                // Desmos has none on an axis with equal steps for equal factors
                What::Polygons(_) if view.log != [false; 2] => {}
                What::Polygons(all) => self.polygons(g, i, &view, sheet, all),
                What::Curves(all) => self.curves(g, i, &view, sheet, all),
                What::Objects(all) => self.objects(g, i, &view, sheet, all),
                What::Points(all) => {
                    if g.holds(i).is_some() {
                        above.push(i);
                    } else if !g.items[i].label_only {
                        self.points(g, i, &view, sheet, all);
                    }
                }
            }
            g.shown[i] = Some(shown);
            if self.marks.chosen == Some(i) && g.items[i].kind == Kind::Image && self.pictures[i][0].is_some() {
                self.grips(g, i, &view, sheet);
            }
        }
        let now = self.count;
        self.curves.retain(|_, c| c.seen + 60 > now || c.busy());
        if !paper_done {
            self.paper(g, sheet);
        }
        for i in above {
            let shown = g.shown[i].take().unwrap();
            if let What::Points(all) = &shown.what {
                self.points(g, i, &view, sheet, all);
            } else {
                for (k, p) in g.plots(i).into_iter().enumerate().filter(|p| p.1.holds(&g.items[i].json)).collect::<Vec<_>>() {
                    self.plot(g, i, k, &p, true, &view, sheet);
                }
            }
            g.shown[i] = Some(shown);
        }
        for p in std::mem::take(&mut self.marks.grey) {
            self.disc(view.at(p[0], p[1]), (4.0 * self.look.dots() * self.scale) as f32, sheet, faint([0.6667, 0.6667, 0.6667, 1.0], 0.9));
        }
        self.labels(g, &view, sheet);
        self.noted.clear();
        self.exported.clear();
        if self.marks != Marks::default() {
            self.mouse(g, &view, sheet);
        }
        // words that were not on the screen for a while make room
        if self.known.len() > 512 {
            for k in &mut self.known {
                if k.3 + 600 < self.count {
                    k.0 = Known::Nothing;
                    k.3 = 0;
                }
            }
        }
    }

    /// around a chosen picture: its frame, and what it can be moved and stretched by
    fn grips(&mut self, g: &mut Graph, i: usize, v: &View, sheet: &mut Sheet) {
        let Some(What::Pictures(places, _)) = g.shown[i].as_ref().map(|s| &s.what) else { return };
        for p in places {
            let (s, c) = p.angle.sin_cos();
            let corners = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(a, b)| { let (a, b) = (a * p.width, b * p.height); v.at(p.x + a * c - b * s, p.y + a * s + b * c) });
            self.line(&[corners.to_vec()], true, (3.0 * self.scale) as f32, sheet, [0x69 as f32 / 255.0, 0x93 as f32 / 255.0, 0xc7 as f32 / 255.0, 1.0]);
        }
        let blue = [0x2d as f32 / 255.0, 0x70 as f32 / 255.0, 0xb3 as f32 / 255.0, 1.0];
        for (h, p) in g.grips(i) {
            let [dot, around] = self.marks.grip(h).map(|r| (r * self.look.dots() * self.scale) as f32);
            self.disc(v.at(p[0], p[1]), around, sheet, faint(blue, 0.35));
            self.disc(v.at(p[0], p[1]), dot, sheet, blue);
        }
    }

    /// the mouse is over this clickable element; true: the button is held
    fn lit(&self, i: usize, k: u32) -> Option<bool> {
        self.marks.over.filter(|o| (o.0, o.1) == (i, k)).map(|o| o.2)
    }

    /// what the mouse put on the paper: dots and boxes with coordinates
    fn mouse(&mut self, g: &mut Graph, v: &View, sheet: &mut Sheet) {
        let scale = self.scale;
        let marks = self.marks.clone();
        // these stand on whole pixels
        let whole = |p: [f64; 2]| v.at(p[0], p[1]).map(|x| (x as f64 / scale).round());
        let on = |p: [f64; 2]| p.map(|x| (x * scale) as f32);
        for p in marks.black {
            self.disc(on(whole(p)), (5.0 * scale) as f32, sheet, [0.0, 0.0, 0.0, 1.0]);
        }
        if let (Some(p), Some(i)) = (marks.trace, marks.chosen) {
            let c = self.colors(g, i)(0);
            self.disc(on(whole(p)), (4.0 * scale) as f32, sheet, c);
        }
        for n in marks.notes {
            let who = match n.of { Of::Point(i, k) => (i, k as u64 | 1 << 40), Of::Grey(_) => (usize::MAX, (n.at[0].to_bits() ^ n.at[1].to_bits().rotate_left(17))), Of::Trace => (usize::MAX - 1, 0) };
            const SIZE: f64 = 17.6;
            let [mut w, h] = labels::NOTE.size_of(&n.text, SIZE);
            let export = self.exports && matches!(n.of, Of::Grey(_));
            if export { w += EXPORT }
            let at = v.at(n.at[0], n.at[1]).map(|x| x as f64 / scale);
            // beside it or at a corner, never right above or below
            let boxes: Vec<[f64; 4]> = [0, 1, 4, 5, 6, 7].map(|k| labels::places(w, h, 4.0)[k]).iter().map(|&(dx, dy)| { let (x, y) = ((at[0] + dx - w / 2.0).round(), (at[1] + dy - h / 2.0).round()); [x, y, x + w, y + h] }).collect();
            let place = self.placed.get(&who).filter(|p| p.1 + 1 >= self.count).map(|p| p.0).unwrap_or_else(|| {
                let known = &self.known;
                Inked::around(sheet, scale, g.size, &boxes, |i| match known[i].0 { Known::Nothing => None, Known::Text(_) => Some(self.dark[&i]), _ => Some(1.0) }).emptiest(&boxes)
            });
            self.placed.insert(who, (place, self.count));
            let b = boxes[place];
            self.noted.push(b);
            if export { self.exported.push((b, n.text.replace('`', ""))) }
            let t = Text { text: n.text, size: SIZE as f32, angle: 0.0, color: [0.1333, 0.1333, 0.1333, 1.0], around: 0.0, halo: [1.0; 3], math: false, part: [0; 2] };
            let i = match self.known.iter().position(|k| matches!(&k.0, Known::Note(k, more) if *k == t && *more == export)) {
                Some(i) => i,
                None => {
                    let Some((p, corner)) = labels::NOTE.picture(&t, [w, h], scale) else { continue };
                    self.keep(sheet, Known::Note(t, export), p, corner)
                }
            };
            self.pasted(sheet, i, [(b[0] * scale).round() as f32, (b[1] * scale).round() as f32]);
        }
    }

    fn picture(&mut self, v: &View, sheet: &mut Sheet, picture: usize, p: &Place, mask: Option<&Corners>) {
        let a = p.opacity.clamp(0.0, 1.0) as f32;
        if !(a > 0.0) || p.width == 0.0 || p.height == 0.0 {
            return;
        }
        let ([x, y], w, h) = (v.at(p.x, p.y), p.width, p.height);
        let (sin, cos) = p.angle.sin_cos();
        let (sw, sh) = ((w.abs() * v.unit) as f32, (h.abs() * v.unit_y) as f32);
        // as browsers do it: the smallest copy (halved again and again) that is still at least as large as what is drawn
        let (own, mut level) = (self.sizes[picture], 0);
        while level < 15 && (own.0 >> level + 1).max(1) as f32 >= sw && (own.1 >> level + 1).max(1) as f32 >= sh && (own.0 >> level).max(own.1 >> level) > 1 {
            level += 1;
        }
        let size = [sw, sh, level as f32];
        let far = (size[0] + 1.0).hypot(size[1] + 1.0) / 2.0;
        if x + far < 0.0 || y + far < 0.0 || x - far > v.width as f32 || y - far > v.height as f32 {
            return;
        }
        let from = sheet.vertices.len() as u32;
        match mask {
            None => {
                // half a pixel more on each side, for the edges
                let (ew, eh) = (0.5 + 0.5 / size[0] as f64, 0.5 + 0.5 / size[1] as f64);
                for (s, t) in [(-ew, eh), (ew, eh), (ew, -eh), (-ew, -eh)] {
                    let (dx, dy) = (s * w, t * h);
                    sheet.vertices.push(Vertex { at: v.at(p.x + dx * cos - dy * sin, p.y + dx * sin + dy * cos), uv: [(s + 0.5) as f32, (0.5 - t) as f32], size, color: [a; 4] });
                }
                sheet.indices.extend([0, 1, 2, 0, 2, 3].map(|k| from + k));
            }
            Some(m) => {
                let corner = |at: [f32; 2]| {
                    let (dx, dy) = (v.left + at[0] as f64 / v.unit - p.x, v.top - at[1] as f64 / v.unit_y - p.y);
                    Vertex { at, uv: [((dx * cos + dy * sin) / w + 0.5) as f32, (0.5 - (dy * cos - dx * sin) / h) as f32], size, color: [a; 4] }
                };
                let at: Vec<[f32; 2]> = m.iter().map(|c| v.at(c[0].v(), c[1].v())).collect();
                self.area(&at, sheet, corner);
            }
        }
        sheet.end(Paint::Picture(picture));
    }

    /// the triangles of a filled outline
    fn area(&mut self, at: &[[f32; 2]], sheet: &mut Sheet, corner: impl Fn([f32; 2]) -> Vertex) {
        if at.len() < 3 {
            return;
        }
        if convex(at) {
            let from = sheet.vertices.len() as u32;
            sheet.vertices.extend(at.iter().map(|&p| corner(p)));
            sheet.indices.extend((1..at.len() as u32 - 1).flat_map(|k| [from, from + k, from + k + 1]));
            return;
        }
        let points: Vec<_> = at.iter().map(|p| point(p[0], p[1])).collect();
        let mut out: VertexBuffers<Vertex, u32> = VertexBuffers::new();
        let done = self.fill.tessellate_polygon(Polygon { points: &points, closed: true }, &FillOptions::non_zero().with_tolerance(0.05), &mut BuffersBuilder::new(&mut out, |x: FillVertex| corner(x.position().to_array())));
        if done.is_ok() {
            add(sheet, out);
        }
    }

    /// a line through points, each piece of it on its own
    fn line(&mut self, pieces: &[Vec<[f32; 2]>], closed: bool, width: f32, sheet: &mut Sheet, color: [f32; 4]) {
        if !(width > 0.0) || color[3] <= 0.0 {
            return;
        }
        let mut b = Path::builder();
        for p in pieces.iter().filter(|p| !p.is_empty()) {
            b.begin(point(p[0][0], p[0][1]));
            p[1..].iter().for_each(|q| { b.line_to(point(q[0], q[1])); });
            if p.len() == 1 {
                b.line_to(point(p[0][0] + 1e-3, p[0][1]));
            }
            b.end(closed);
        }
        let how = StrokeOptions::default().with_line_width(width).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round).with_tolerance(0.05);
        let mut out: VertexBuffers<Vertex, u32> = VertexBuffers::new();
        if self.stroke.tessellate_path(&b.build(), &how, &mut BuffersBuilder::new(&mut out, |x: StrokeVertex| plain(x.position().to_array(), color))).is_ok() {
            add(sheet, out);
        }
        sheet.end(Paint::Plain);
    }
    fn stroke(&mut self, pieces: &[Vec<[f32; 2]>], closed: bool, round: bool, width: f32, sheet: &mut Sheet, color: [f32; 4]) {
        stroke(pieces, closed, round, width, sheet, color);
    }
    /// A see-through line that may cross itself is no darker there. One that is no wider than a pixel is: browsers draw each of its parts alone.
    fn see_through(&mut self, pieces: &[Vec<[f32; 2]>], v: &View, width: f32, sheet: &mut Sheet, color: [f32; 4]) {
        if !(width > 0.0) || color[3] <= 0.0 {
            return;
        }
        if width <= 1.0 {
            return self.stroke(pieces, false, true, width, sheet, color);
        }
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for q in pieces.iter().flatten() {
            for k in 0..2 {
                (low[k], high[k]) = (low[k].min(q[k]), high[k].max(q[k]));
            }
        }
        let more = width / 2.0 + 1.0;
        let side = |k: usize, most: f64| ((low[k] - more).floor().max(0.0), (high[k] + more).ceil().min(most.ceil() as f32));
        let ((left, right), (top, bottom)) = (side(0, v.width), side(1, v.height));
        if !(right > left && bottom > top) {
            return;
        }
        let mut own = Sheet::default();
        stroke(pieces, false, true, width, &mut own, [1.0; 4]);
        if own.indices.is_empty() {
            return;
        }
        let size = [v.width, v.height].map(|s| (s.ceil() as u32).next_multiple_of(256));
        let (w, h) = ((right - left) as u32, (bottom - top) as u32);
        let place = sheet.covers.last_mut().and_then(|c| c.place(w, h));
        let at = place.unwrap_or_else(|| {
            sheet.covers.push(Cover { size, ..Default::default() });
            sheet.covers.last_mut().unwrap().place(w, h).unwrap_or_default()
        });
        let c = sheet.covers.last_mut().unwrap();
        let (dx, dy, first) = (at[0] as f32 - left, at[1] as f32 - top, c.vertices.len() as u32);
        c.vertices.extend(own.vertices.iter().map(|v| Vertex { at: [v.at[0] + dx, v.at[1] + dy], ..*v }));
        c.indices.extend(own.indices.iter().map(|i| i + first));
        let inside = (0..2).all(|k| low[k] - more >= 0.0 && high[k] + more <= [v.width, v.height][k] as f32);
        let (to, cut) = (c.indices.len() as u32, (!inside).then_some([at[0], at[1], w, h]));
        match c.cuts.last_mut() {
            Some(l) if l.1.is_none() && cut.is_none() => l.0 = to,
            _ => c.cuts.push((to, cut)),
        }
        let from = sheet.vertices.len() as u32;
        for (x, y) in [(left, top), (right, top), (right, bottom), (left, bottom)] {
            sheet.vertices.push(Vertex { at: [x, y], uv: [(x + dx) / size[0] as f32, (y + dy) / size[1] as f32], size: [0.0; 3], color });
        }
        sheet.indices.extend([0, 1, 2, 0, 2, 3].map(|k| from + k));
        sheet.end(Paint::Cover(sheet.covers.len() - 1));
    }
    /// a line that ends round, solid or not
    fn drawn(&mut self, pieces: &[Vec<[f32; 2]>], v: &View, width: f32, sheet: &mut Sheet, color: [f32; 4]) {
        // a straight line needs its two ends only, however many places of it were asked for
        let few: Vec<Vec<[f32; 2]>>;
        let mut pieces = pieces;
        if pieces.iter().any(|p| p.len() > 2) {
            few = pieces.iter().map(|p| { let mut p = p.clone(); fewer(&mut p, 0.02); p }).collect();
            pieces = &few;
        }
        if color[3] < 0.999 && pieces.iter().map(|p| p.len()).max() > Some(2) {
            self.see_through(pieces, v, width, sheet, color);
        } else {
            self.stroke(pieces, false, true, width, sheet, color);
        }
    }
    fn shape(&mut self, at: &[[f32; 2]], sheet: &mut Sheet, color: [f32; 4]) {
        if color[3] > 0.0 {
            self.area(at, sheet, |p| plain(p, color));
            sheet.end(Paint::Plain);
        }
    }

    fn number(&self, g: &mut Graph, i: usize, part: &str, or: f64) -> Many {
        Many(g.part_value(i, part).unwrap_or_else(|| Val::Num(crate::num::float(or))))
    }
    /// the colours of an item's elements
    fn colors(&self, g: &mut Graph, i: usize) -> impl Fn(usize) -> [f32; 4] {
        let own = g.items[i].json["color"].as_str().and_then(|c| self.look.palette(c)).unwrap_or(self.look.ink);
        let v = g.part_value(i, "colorLatex");
        let one = |c: &crate::value::Color| { let [r, g, b] = [0, 1, 2].map(|k| (c[k].v() / 255.0).clamp(0.0, 1.0) as f32); [r, g, b, 1.0] };
        move |k| match &v {
            Some(Val::Color(c)) => one(c),
            Some(Val::Colors(l)) => l.get(k).map_or([0.0; 4], one),
            _ => own,
        }
    }

    /// beneath the line of a clickable thing with the mouse over it
    fn under(&mut self, pieces: &[Vec<[f32; 2]>], v: &View, w: f64, held: bool, sheet: &mut Sheet, c: [f32; 4]) {
        let part = if held { 0.3 } else { 0.5 };
        self.see_through(pieces, v, (w + 4.5 * self.scale) as f32, sheet, c.map(|x| x * part));
    }

    fn polygons(&mut self, g: &mut Graph, i: usize, v: &View, sheet: &mut Sheet, all: &[(u32, Corners)]) {
        let color = self.colors(g, i);
        let (fill, lines) = (g.items[i].json["fill"] != false, g.items[i].json["lines"] != false);
        let (inner, outer, width) = (self.number(g, i, "fillOpacity", 0.4), self.number(g, i, "lineOpacity", 1.0), self.number(g, i, "lineWidth", 2.5));
        let how = Dash::of(&g.items[i].json);
        for (k, p) in all {
            let k = *k as usize;
            let at: Vec<[f32; 2]> = p.iter().map(|c| v.at(c[0].v(), c[1].v())).collect();
            let lit = self.lit(i, k as u32);
            if fill {
                self.shape(&at, sheet, faint(color(k), inner.at(k) + lighter(lit)));
            }
            if lines {
                let w = width.at(k) * self.look.wide() * self.scale;
                let c = faint(color(k), outer.at(k));
                if let Some(held) = lit {
                    let mut round = at.clone();
                    round.push(at[0]);
                    self.under(&[round], v, w, held, sheet, faint(color(k), outer.at(k)));
                }
                if how != Dash::Solid {
                    let mut round = at.clone();
                    round.push(at[0]);
                    self.dashed(vec![round], how, w, Shape::Path, v, sheet, c);
                } else if c[3] < 0.999 {
                    self.line(&[at], true, w as f32, sheet, c);
                } else {
                    self.stroke(&[at], true, true, w as f32, sheet, c);
                }
            }
        }
    }

    fn points(&mut self, g: &mut Graph, i: usize, v: &View, sheet: &mut Sheet, all: &[(u32, [f64; 2])]) {
        let color = self.colors(g, i);
        let e = &g.items[i].json;
        let (dots, lines, how, style) = (e["points"] != false, e["lines"] == true, Dash::of(e), crate::menus::point_style(e).to_string());
        if lines {
            // through the points in order; one that isn't there breaks the line
            let mut pieces: Vec<Vec<[f32; 2]>> = vec![];
            let mut last = None;
            for (k, p) in all {
                if last.is_none_or(|l: u32| l + 1 != *k) {
                    pieces.push(vec![]);
                }
                pieces.last_mut().unwrap().push(v.at(p[0], p[1]));
                last = Some(*k);
            }
            // it is one line: of a list for its width or opacity Desmos takes nothing
            let one = |m: Many, or: f64| if matches!(m.0, Val::Num(_)) { m.at(0) } else { or };
            let (w, c) = (one(self.number(g, i, "lineWidth", 2.5), 2.5) * self.look.wide() * self.scale, faint(color(0), one(self.number(g, i, "lineOpacity", 1.0), 1.0)));
            match how {
                Dash::Solid => self.drawn(&pieces, v, w as f32, sheet, c),
                _ => self.dashed(pieces, how, w, Shape::Path, v, sheet, c),
            }
        }
        if !dots {
            return;
        }
        let (size, opacity) = (self.number(g, i, "pointSize", 8.0), self.number(g, i, "pointOpacity", 1.0));
        let holds = g.holds(i).is_some();
        let lit = self.marks.over.filter(|o| o.0 == i).map(|o| (o.1, o.2));
        let grown = self.marks.grown((i, None));
        self.spots(all, holds, &style, (lit, grown), color, size, opacity, v, sheet);
    }
    fn spots(&mut self, all: &[(u32, [f64; 2])], holds: bool, style: &str, (lit, grown): (Option<(u32, bool)>, f64), color: impl Fn(usize) -> [f32; 4], size: Many, opacity: Many, v: &View, sheet: &mut Sheet) {
        for (k, p) in all {
            let k = *k as usize;
            let (r, c) = ((size.at(k) * self.look.dots() * self.scale / 2.0) as f32, faint(color(k), opacity.at(k)));
            // (three times as large in the hand, and a little more)
            let ([x, y], far) = (v.at(p[0], p[1]), r * 4.5 + 2.0);
            if !(r > 0.0) || x < -far || y < -far || x > v.width as f32 + far || y > v.height as f32 + far {
                continue;
            }
            if holds {
                // it can be taken hold of
                self.disc(v.at(p[0], p[1]), r * 3.0, sheet, faint(color(k), opacity.at(k) * 0.35));
            }
            if let Some((_, held)) = lit.filter(|l| l.0 as usize == k) {
                self.dot(style, v.at(p[0], p[1]), r * 1.5, sheet, faint(color(k), opacity.at(k) * if held { 0.5 } else { 0.3 }));
            }
            self.dot(style, v.at(p[0], p[1]), r * (1.0 + 2.0 * grown as f32), sheet, c);
        }
    }

    /// tables, histograms, dot plots, box plots, distributions; `k`: which of the item's; `above`: only the points of
    /// a table that can be moved, which lie over everything (their lines don't)
    fn plot(&mut self, g: &mut Graph, i: usize, k: usize, plot: &Plot, above: bool, v: &View, sheet: &mut Sheet) {
        let wide = self.look.wide() * self.scale;
        let line = (2.5 * wide) as f32;
        let one = |m: &Many, or: f64| Some(m.at(k)).filter(|v| !v.is_nan()).unwrap_or(or);
        let color = if let Plot::Column { .. } = plot { [0.0; 4] } else { self.colors(g, i)(k) };
        // Desmos draws these a little fainter
        let small = |s: &mut Scene, at: [f64; 2], hollow: bool, sheet: &mut Sheet| s.dot(if hollow { "OPEN" } else { "POINT" }, v.at(at[0], at[1]), (4.0 * s.look.dots() * s.scale) as f32, sheet, faint(color, 0.9));
        // only a box plot stands up on the paper, whatever the data say
        let lies = g.items[i].json["vizProps"]["alignedAxis"] == "y";
        let flat = |p: [f64; 2]| if lies { [p[1], p[0]] } else { p };
        match plot {
            Plot::Column { column, points } => {
                let e = g.items[i].json["columns"][*column].clone();
                let part = |name: &str, or: f64| e[name].as_f64().or_else(|| e[name].as_str().and_then(|t| t.trim().parse().ok())).unwrap_or(or);
                let color = e["color"].as_str().and_then(|c| self.look.palette(c)).unwrap_or(self.look.ink);
                let there: Vec<(u32, [f64; 2])> = points.iter().enumerate().filter(|(_, p)| p[0].is_finite() && p[1].is_finite()).map(|(k, p)| (k as u32, *p)).collect();
                let holds = plot.holds(&g.items[i].json);
                if e["lines"] == true && !above {
                    let pieces: Vec<Vec<[f32; 2]>> = there.chunk_by(|a, b| a.0 + 1 == b.0).map(|l| l.iter().map(|(_, p)| v.at(p[0], p[1])).collect()).collect();
                    let (w, c) = (part("lineWidth", 2.5) * wide, faint(color, part("lineOpacity", 1.0)));
                    match Dash::of(&e) {
                        Dash::Solid => self.drawn(&pieces, v, w as f32, sheet, c),
                        how => self.dashed(pieces, how, w, Shape::Path, v, sheet, c),
                    }
                }
                if e["points"] != false && holds == above {
                    let number = |v: f64| Many(Val::Num(crate::num::float(v)));
                    self.spots(&there, holds, crate::menus::point_style(&e), (None, 0.0), move |_| color, number(part("pointSize", 8.0)), number(part("pointOpacity", 1.0)), v, sheet);
                }
            }
            Plot::Bars(bars) => {
                let boxes: Vec<[[f32; 2]; 2]> = bars.iter().map(|[a, b]| [flat(*a), flat(*b)].map(|p| v.at(p[0], p[1]))).collect();
                for [a, b] in &boxes {
                    self.shape(&[*a, [a[0], b[1]], *b, [b[0], a[1]]], sheet, faint(color, 0.4));
                }
                // The line of a bar goes up, across and down again: only to the top of the next one, and not at all where that is higher.
                let of = |b: &[[f32; 2]; 2]| (b[0][0].min(b[1][0]), b[0][0].max(b[1][0]), b[0][1], b[1][1]);
                for (n, b) in boxes.iter().enumerate() {
                    let (from, to, foot, top) = of(b);
                    let mut l = vec![[from, foot], [from, top], [to, top]];
                    let next = boxes.get(n + 1).map(of).filter(|n| (n.0 - to).abs() < 0.5).map_or(foot, |n| n.3);
                    if (next - foot).abs() < (top - foot).abs() {
                        l.push([to, next]);
                    }
                    self.drawn(&[l], v, line, sheet, color);
                }
            }
            Plot::Dots(middles) => {
                let middles: Vec<[f64; 2]> = middles.iter().map(|p| flat(*p)).collect();
                let (size, opacity, style) = (self.number(g, i, "pointSize", 14.0), self.number(g, i, "pointOpacity", 1.0), crate::menus::point_style(&g.items[i].json).to_string());
                // no wider than a bin
                let mut at: Vec<f64> = middles.iter().map(|p| p[0]).collect();
                at.sort_by(f64::total_cmp);
                let bin = at.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 1e-9).fold(f64::MAX, f64::min) * v.unit;
                let r = (one(&size, 14.0) * self.look.dots() * self.scale).min(bin) / 2.0;
                for p in &middles {
                    self.dot(&style, v.at(p[0], p[1]), r as f32, sheet, faint(color, one(&opacity, 1.0)));
                }
            }
            Plot::Box { marks: [least, low, middle, high, most], outliers, offset, breadth, upright } => {
                let at = |along: f64, across: f64| if *upright { v.at(offset + across, along) } else { v.at(along, offset + across) };
                let (b, end) = (breadth / 2.0, breadth / 10.0);
                self.stroke(&[vec![at(*low, -b), at(*high, -b), at(*high, b), at(*low, b)]], true, true, line, sheet, color);
                let bar = |x: f64, b: f64| vec![at(x, -b), at(x, b)];
                self.drawn(&[bar(*middle, b), vec![at(*low, 0.0), at(*least, 0.0)], vec![at(*high, 0.0), at(*most, 0.0)], bar(*least, end), bar(*most, end)], v, line, sheet, color);
                for &x in outliers {
                    small(self, if *upright { [*offset, x] } else { [x, *offset] }, true, sheet);
                }
            }
            Plot::Density { line, shaded } => {
                let pieces: Vec<Vec<[f32; 2]>> = line.split(|p| p[0].is_nan() || p[1].is_nan()).filter(|l| !l.is_empty()).map(|l| l.iter().map(|p| v.at(p[0], p[1])).collect()).collect();
                let (w, a) = (self.number(g, i, "lineWidth", 2.5), self.number(g, i, "lineOpacity", 1.0));
                let (w, c) = (one(&w, 2.5) * wide, faint(color, one(&a, 1.0)));
                match Dash::of(&g.items[i].json) {
                    Dash::Solid => self.drawn(&pieces, v, w as f32, sheet, c),
                    how => self.dashed(pieces, how, w, Shape::Up, v, sheet, c),
                }
                for s in shaded {
                    // where the curve runs along the axis there is nothing to fill
                    let low = |k: usize| s[k % s.len()][1] == 0.0;
                    let s: Vec<[f64; 2]> = (0..s.len()).filter(|&k| !(low(k) && low(k + 1) && low(k + s.len() - 1))).map(|k| s[k]).collect();
                    self.shape(&s.iter().map(|p| v.at(p[0], p[1])).collect::<Vec<_>>(), sheet, faint(color, 0.4));
                }
            }
            Plot::Chances { dots, chosen } => {
                let inside = |k: usize| chosen.as_ref().is_some_and(|c| c.get(k) == Some(&true));
                for (_, p) in dots.iter().enumerate().filter(|(k, _)| inside(*k)) {
                    self.drawn(&[vec![v.at(p[0], 0.0), v.at(p[0], p[1])]], v, line, sheet, color);
                }
                dots.iter().for_each(|p| small(self, *p, chosen.is_some(), sheet));
                if chosen.is_some() {
                    dots.iter().enumerate().filter(|(k, _)| inside(*k)).for_each(|(_, p)| small(self, *p, false, sheet));
                }
            }
        }
    }

    /// how the elements of a curve look, if a mesh can show that: lines that aren't see-through, no mouse over them
    /// `any`: see-through lines too
    fn style(&self, g: &mut Graph, i: usize, many: usize, any: bool) -> Option<Style> {
        if self.marks.over.is_some_and(|o| o.0 == i) {
            return None;
        }
        let color = self.colors(g, i);
        let faintly = if g.items[i].curve.as_ref()?.polar_area { 0.2 } else { 0.4 };
        let (inner, outer, width) = (self.number(g, i, "fillOpacity", faintly), self.number(g, i, "lineOpacity", 1.0), self.number(g, i, "lineWidth", 2.5));
        let e = &g.items[i].json;
        let c = g.items[i].curve.as_ref()?;
        if c.shape == Shape::Path && e["fill"] == true {
            return None;
        }
        let lines = e["lines"] != false;
        let chosen = if self.marks.chosen == Some(i) { 1.4 } else { 1.0 };
        let each = (0..many).map(|k| (faint(color(k), inner.at(k)), faint(color(k), outer.at(k)), width.at(k) * self.look.wide() * chosen)).collect::<Vec<_>>();
        let solid = any || !lines || each.iter().all(|e| e.1[3] >= 0.999 || e.1[3] <= 0.0);
        solid.then(|| Style { shape: c.shape, area: c.parts.iter().any(|p| p.1 != crate::parse::Cmp::Eq), lines, how: Dash::of(e), scale: self.scale, each })
    }
    /// false: it has to be drawn as in a picture that waits
    fn live_curve(&mut self, g: &mut Graph, i: usize, view: &View, sheet: &mut Sheet, left: &mut f64) -> bool {
        let id = g.items[i].id.clone();
        let mut item = self.curves.remove(&id).unwrap_or_default();
        item.seen = self.count;
        item.belongs(g, i);
        let start = Instant::now();
        let on_card = self.on_card(g, i, view, sheet, &mut item);
        // what went into finding out how to do it is missing for doing it: that keeps for the next picture
        *left -= start.elapsed().as_secs_f64() * 1e3;
        if let Some((areas, wrong)) = on_card.as_ref().filter(|(_, wrong)| wrong[1] <= shade::MOST_OFF) {
            // not quite right: until the processor's picture of this view is whole
            let rough = wrong[0] > shade::MOST_WRONG;
            let many = areas.len();
            let look = if rough || !item.card.as_ref().is_some_and(|c| c.draws) { self.style(g, i, many, false) } else { None };
            if !(rough && item.is_whole(g, view, &look) || !self.card_first && item.stays(g, view, &look, areas.iter().any(|a| a.program.fine))) {
                let look = look.filter(|_| rough);
                self.areas(g, i, view, sheet, areas);
                item.on_card(g, i, *view, areas.clone(), left, rough, &self.card, look);
                self.curves.insert(id, item);
                return true;
            }
        }
        let drew = item.card.as_mut().is_some_and(|c| std::mem::take(&mut c.draws));
        let m = item.picture(g, i, *view, left, &self.card, |g, many| self.style(g, i, many, false));
        if let Some(p) = self.programs.as_ref().filter(|_| item.takes_long() && item.card.as_ref().is_some_and(|c| c.waits)) {
            p.hurry.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if let (None, Some((areas, _)), true) = (&m, &on_card, g.busy.contains(&i)) {
            // the card's numbers aren't good enough anymore: only until there is something better
            self.areas(g, i, view, sheet, areas);
            if let Some(c) = &mut item.card { c.draws = drew }
            self.curves.insert(id, item);
            return true;
        }
        self.curves.insert(id, item);
        match m {
            Some((m, made)) => sheet.mesh(m, &made, view),
            // see-through lines, the mouse over it, or nothing is known yet: as much as there is, in the way of a picture that waits
            None => return false,
        }
        true
    }
    fn areas(&mut self, g: &mut Graph, i: usize, view: &View, sheet: &mut Sheet, areas: &[Arc<Area>]) {
        if let (Some(d), Some(s)) = (g.drawn.get(&i).cloned(), self.style(g, i, areas.len(), true)) {
            sheet.forms.push((sheet.areas.len(), d, s, *view));
        }
        for a in areas {
            sheet.areas.push(a.clone());
            sheet.parts.push((Paint::Area(sheet.areas.len() - 1), sheet.indices.len() as u32));
        }
    }
    /// What the card has to draw for an area or an equation, and how much of that would be wrong (`shade::wrong`). None: it can't draw it, or not yet.
    fn on_card(&mut self, g: &mut Graph, i: usize, view: &View, sheet: &Sheet, item: &mut crate::live::Item) -> Option<(Vec<Arc<Area>>, [f64; 2])> {
        let programs = self.programs.clone()?;
        let mut card = item.card.take().unwrap_or_default();
        (card.waits, card.unsure) = (false, false);
        let room = self.room;
        let mut out = self.card_areas(g, i, view, sheet, &mut card, &programs);
        if self.room[0] == 0 {
            // (`card_areas` says it that way)
            self.room = room;
            if card.wide {
                (card.tight, card.part) = (Some((g.size, self.scale)), None);
                out = self.card_areas(g, i, view, sheet, &mut card, &programs);
                if self.room[0] == 0 { self.room = room }
            }
        }
        item.card = Some(card);
        out
    }
    fn card_areas(&mut self, g: &mut Graph, i: usize, view: &View, sheet: &Sheet, card: &mut crate::live::Card, programs: &Arc<Programs>) -> Option<(Vec<Arc<Area>>, [f64; 2])> {
        if self.marks.over.is_some_and(|o| o.0 == i) || programs.ready() == Some(false) {
            return None;
        }
        let start = Instant::now();
        let made = g.steps(i, card.steps.as_ref());
        self.checked += start.elapsed().as_secs_f64() * 1e3;
        let made = made?;
        let (steps, many) = (made.maker.clone(), made.many);
        if many > crate::areas::MOST {
            return None;
        }
        let style = self.style(g, i, many, true)?;
        let how = g.items[i].curve.as_ref()?.parts[0].1;
        // one program for elements that are made in the same way
        let mut own: Vec<(Arc<Plan>, Option<Arc<Program>>)> = vec![];
        for k in 0..many {
            let p = steps.plan(k);
            if !own.iter().any(|o| o.0.flat.alike(&p.flat)) {
                let known = card.programs.iter().find(|o| o.0.flat.alike(&p.flat)).map(|o| o.1.clone());
                own.push((p.clone(), known.unwrap_or_else(|| shade::source(&p.flat).map(|s| programs.of(s, &p.flat)))));
            }
        }
        card.programs = own;
        let program = |k: usize| card.programs.iter().find(|o| o.0.flat.alike(&steps.plan(k).flat)).and_then(|o| o.1.clone());
        for k in 0..many {
            let p = program(k)?;
            match p.ready() {
                Some(true) => card.waits |= p.is_read() && !programs.reads(),
                Some(false) => return None,
                // until it is there another one reads the formula
                None if p.is_read() && programs.reads() && !self.card_first => {}
                None => card.waits = true,
            }
        }
        card.waits |= programs.ready().is_none();
        if card.waits {
            card.steps = Some(made);
            return None;
        }
        let unit = [view.unit / self.scale, view.unit_y / self.scale];
        let under = view.under(0.0, 0.0);
        let whole = |op: &crate::flat::Op| matches!(op, crate::flat::Op::Bin(crate::code::Bin::Gcd | crate::code::Bin::Lcm, ..));
        let shaken = unit.iter().all(|u| *u < 1.0) && !card.programs.is_empty() && steps.plan(0).flat.ops.iter().any(whole);
        let moved = card.at.is_some_and(|a| a.0 != *view);
        if moved || card.at.is_none() {
            card.at = Some((*view, Instant::now()));
        }
        // while the paper is dragged more than can be seen is worked out, and only moved then
        // (what the card can do in one picture is worked out as it is, every time: then nothing is left to be put right when it stops)
        let light = self.work[1] * if card.wide { 0.8 } else { 1.25 } < programs.budget();
        let tight = card.tight == Some((g.size, self.scale));
        card.loose = (moved || card.loose) && !light && !tight && card.at.unwrap().1.elapsed() < STILL;
        let heavy = card.grid != Grid::default() && self.work[1] > programs.budget();
        let away = card.grid.away(under, unit, view.log).unwrap_or_else(|| {
            card.grid = Grid { from: under, unit, log: view.log, shaken };
            // what takes the card more than one picture is moved until it is done: then more than can be seen has to be there
            (card.part, card.loose, card.heads) = (None, heavy && !tight, ([0.0; 2], [0.0; 2]));
            [0.0; 2]
        });
        if moved {
            let (last, to) = card.heads;
            card.heads = (away, [0, 1].map(|k| to[k] * 0.7 + (away[k] - last[k]) * 0.3));
        }
        let part = match card.part {
            // (it stays when the paper stops: made anew its dashes would begin elsewhere)
            // (while it moves a new one is begun before the edge of this one comes into sight)
            Some(p) if card.wide && p.holds(away, g.size, if card.loose { card.more / 2.0 } else { 0.0 }) => p,
            _ => {
                card.sights.clear();
                card.wide = card.loose;
                // it is needed a few pictures later: more of it lies where the paper is going
                let to = card.heads.1;
                let fast = to[0].abs().max(to[1].abs());
                // (and more on all sides of what takes long; after a zoom that is only more to wait for)
                card.more = if self.work[1] < programs.budget() * 4.0 { MORE } else if fast > 1.0 { MORE * if programs.slow() { 1.0 } else { 1.75 } } else { MORE * 0.25 };
                let ahead = if card.loose && fast > 1.0 { to.map(|t| (t / fast * card.more * 0.45).round()) } else { [0.0; 2] };
                Part::new([away[0] + ahead[0], away[1] + ahead[1]], g.size, if card.loose { card.more as i32 } else { 0 })
            }
        };
        card.part = Some(part);
        if part.cells.iter().any(|&c| c as f64 * self.scale.max(1.0) > programs.widest() as f64) {
            return None;
        }
        let (mut areas, mut numbers): (Vec<Arc<Area>>, Vec<Numbers>) = (vec![], vec![]);
        let moving = card.at.unwrap().1.elapsed() < STILL;
        for k in 0..many {
            let (fill, line, wide) = style.each[k];
            let d = Drawn { open: matches!(how, crate::parse::Cmp::Lt | crate::parse::Cmp::Gt), ..Drawn::default() };
            // as in `dash`
            let (dash, width) = match style.of(&d) { Dash::Solid => ([0.0; 2], wide), Dash::Dashed => ([4.4 * wide, 2.8 * wide], wide), Dash::Dotted => ([0.04 * wide, 3.2 * wide], 2.0 * wide) };
            let drawn = style.lines && line[3] > 0.0 && wide * self.scale > 0.05;
            if drawn && width > crate::areas::WIDEST {
                return None;
            }
            let beyond = [if wide > 3.0 { wide } else { 0.0 }, width + 3.0];
            let seen = [away[0] - beyond[0], away[1] - beyond[1], away[0] + g.size.0 + beyond[0], away[1] + g.size.1 + beyond[1]];
            let more = if card.wide { card.more } else { 0.0 };
            if card.sights.len() <= k {
                let ahead = [0, 1].map(|k| if card.wide { (part.from[k] + crate::areas::AROUND) as f64 + card.more - (away[k] + 1e-6).floor() } else { 0.0 });
                card.sights.push([seen[0] + ahead[0] - more, seen[1] + ahead[1] - more, seen[2] + ahead[0] + more, seen[3] + ahead[1] + more]);
            }
            let looks = Looks {
                fill: if how != crate::parse::Cmp::Eq && fill[3] > 0.0 { fill } else { [0.0; 4] },
                line: if drawn { line } else { [0.0; 4] },
                width: if drawn { width } else { 0.0 },
                dash,
                sight: card.sights[k],
            };
            let mut id = std::hash::DefaultHasher::new();
            (&g.items[i].id, k).hash(&mut id);
            let (plan, own) = (steps.plan(k), program(k)?);
            if !numbers.last().is_some_and(|n| n.are_of(plan, &card.grid, part)) {
                numbers.push(card.numbers.iter().find(|n| n.are_of(plan, &card.grid, part)).cloned().unwrap_or_else(|| Numbers::new(plan, &card.grid, part, &mut self.corners, card.numbers.iter().filter(|_| moving).find_map(|n| n.work_like(plan, &card.grid)), &own)));
            }
            // too long to be read: it waits for its program
            if own.ready() != Some(true) && numbers.last().unwrap().work > crate::reader::LONG {
                (card.numbers, card.steps, card.waits) = (numbers, Some(made), true);
                return None;
            }
            let a = Area::new(id.finish(), own, numbers.last().unwrap(), (k, many), matches!(how, crate::parse::Cmp::Lt | crate::parse::Cmp::Le), away, looks);
            self.work[0] += a.cost(self.scale);
            // those that lie on each other are one picture
            if areas.is_empty() && !matches!(sheet.parts.last(), Some((Paint::Area(_), _))) {
                let [own, way] = a.room(self.scale);
                let way = way.max(self.room[1]);
                let Some(left) = (self.room[0] + self.room[1]).checked_sub(own + way) else {
                    self.room[0] = 0;
                    return None;
                };
                self.room = [left, way];
            }
            areas.push(Arc::new(a));
        }
        let numbers_work = numbers.iter().map(|n| n.work).fold(0.0, f64::max);
        card.numbers = numbers;
        let size = g.size;
        let here = Grid { from: under, unit, log: view.log, shaken };
        let below = (how != crate::parse::Cmp::Eq).then_some(matches!(how, crate::parse::Cmp::Lt | crate::parse::Cmp::Le));
        // as long as the paper moves, what was found out near here will do
        let moves = card.at.unwrap().1.elapsed() < STILL;
        // (what takes long to find out will do anywhere, and what takes next to nothing is found out each time: when the paper stops nothing changes then)
        let light = numbers_work * many as f64 <= QUICK;
        let near = |v: &View, heavy: bool| {
            let by = v.unit / view.unit;
            moves && !light && v.log == view.log && (heavy || (0.67..1.5).contains(&by) && ((v.left - view.left) * view.unit).abs() < view.width / 2.0 && ((v.top - view.top) * view.unit_y).abs() < view.height / 2.0)
        };
        // Many of them at the same time would be felt: some of them keep for a few pictures what is known of them.
        let start = Instant::now();
        let unsure = std::sync::atomic::AtomicBool::new(false);
        let late = || { let late = self.checked + start.elapsed().as_secs_f64() * 1e3 > CHECKS; if late { unsure.store(true, std::sync::atomic::Ordering::Relaxed) } late };
        // elements that differ only in what they add are looked at once
        let one = std::sync::OnceLock::new();
        let look = |k: usize| {
            let p = steps.plan(k);
            let l = (many > 2 && Arc::ptr_eq(p, steps.plan(0))).then(|| one.get_or_init(|| shade::Look::new(p, &here, [size.0, size.1])).as_ref()).flatten();
            l.map_or_else(|| shade::wrong(p, k, below, &here, [size.0, size.1], false), |l| l.wrong(k, below))
        };
        let wrong = crate::crew::all(many, |k| match card.wrong.get(k) {
            Some((p, v, w)) if Arc::ptr_eq(p, steps.plan(k)) && (v == view || near(v, numbers_work > crate::curves::HEAVY) || late()) => (*v, *w),
            _ => (*view, look(k)),
        });
        card.unsure = unsure.into_inner();
        self.checked += start.elapsed().as_secs_f64() * 1e3;
        card.wrong = wrong.iter().enumerate().map(|(k, (v, w))| (steps.plan(k).clone(), *v, *w)).collect();
        let most = |all: &[(View, [f64; 2])]| all.iter().fold([0.0f64; 2], |a, (_, w)| [a[0].max(w[0]), a[1].max(w[1])]);
        let much = most(&wrong);
        // (at the edge it stays with the numbers it has: with others the dashes begin elsewhere)
        let enough = much[0] <= shade::MOST_WRONG * if card.fine_numbers.is_empty() { 1.0 } else { 0.25 };
        if enough { card.fine_numbers.clear() }
        if enough && !shade::soon(&here, [size.0, size.1]) {
            card.steps = Some(made);
            return Some((areas, much));
        }
        // 24 bits aren't enough here: numbers of two parts, as soon as there is a program for them and if that is any better
        let mut fine: Vec<(Arc<Plan>, Option<Arc<Program>>)> = vec![];
        for (p, _) in &card.programs {
            let known = card.fine.iter().find(|o| o.0.flat.alike(&p.flat)).map(|o| o.1.clone());
            fine.push((p.clone(), known.unwrap_or_else(|| crate::twofold::source(&p.flat).map(|s| programs.of(s, &p.flat)))));
        }
        card.fine = fine;
        if enough {
            card.steps = Some(made);
            return Some((areas, much));
        }
        let program = |k: usize| card.fine.iter().find(|o| o.0.flat.alike(&steps.plan(k).flat)).and_then(|o| o.1.clone());
        // (asked once: a program may be there a moment later)
        let reads: Vec<bool> = (0..many).map(|k| program(k).is_some_and(|p| programs.reads_twofold(&p, numbers_work))).collect();
        let ready = (0..many).map(|k| program(k).map_or(Some(false), |p| if reads[k] { Some(true) } else { programs.own_twofold(&p) })).fold(Some(true), |all, r| if all == Some(false) || r == Some(false) { Some(false) } else { all.and(r) });
        if ready != Some(true) {
            card.unsure |= ready.is_none();
            card.steps = Some(made);
            return Some((areas, much));
        }
        let start = Instant::now();
        let better = crate::crew::all(many, |k| match card.fine_wrong.get(k) {
            Some((p, v, w)) if Arc::ptr_eq(p, steps.plan(k)) && (v == view || near(v, numbers_work > crate::curves::HEAVY)) => (*v, *w),
            _ => (*view, shade::wrong(steps.plan(k), k, below, &here, [size.0, size.1], true)),
        });
        self.checked += start.elapsed().as_secs_f64() * 1e3;
        card.fine_wrong = better.iter().enumerate().map(|(k, (v, w))| (steps.plan(k).clone(), *v, *w)).collect();
        let rest = most(&better);
        card.steps = Some(made);
        if rest[0] >= much[0] {
            return Some((areas, much));
        }
        let mut numbers: Vec<(Numbers, Numbers)> = vec![];
        for (k, a) in areas.iter_mut().enumerate() {
            let of = card.numbers.iter().find(|n| n.are_of(steps.plan(k), &card.grid, part))?;
            if !numbers.last().is_some_and(|n| n.0.same(of)) {
                numbers.push(card.fine_numbers.iter().find(|n| n.0.same(of)).cloned().unwrap_or_else(|| (of.clone(), of.twofold())));
            }
            let own = program(k)?;
            let read = reads[k];
            let new = a.with(own, &numbers.last().unwrap().1, many, read);
            self.work[0] += new.cost(self.scale) - a.cost(self.scale);
            *a = Arc::new(new);
        }
        card.fine_numbers = numbers;
        Some((areas, rest))
    }
    /// a picture of something that is still being worked out
    pub fn behind(&self) -> bool {
        self.coarse || self.curves.values().any(|c| c.behind() || c.card.as_ref().is_some_and(|c| c.unsure))
    }
    /// milliseconds until a curve has to be looked at again, if any
    pub fn due(&self) -> Option<f64> {
        if self.coarse { return Some(1.0) }
        self.curves.values().filter_map(|c| if c.busy() || c.card.as_ref().is_some_and(|c| c.waits || c.unsure) { Some(1.0) } else { c.rough().map(|d| d.as_secs_f64() * 1e3) }).min_by(f64::total_cmp)
    }
    /// something that was worked out beside the pictures is there, or has to be begun
    pub fn arrived(&mut self) -> bool {
        // all of them are asked
        self.curves.values_mut().fold(false, |any, c| c.arrived() | c.card.as_ref().is_some_and(|c| c.waits || c.unsure) | c.rough().is_some_and(|d| d.is_zero()) | any) | self.coarse
    }

    fn curves(&mut self, g: &mut Graph, i: usize, v: &View, sheet: &mut Sheet, all: &[Drawn]) {
        let color = self.colors(g, i);
        let faintly = if g.items[i].curve.as_ref().is_some_and(|c| c.polar_area) { 0.2 } else { 0.4 };
        let (inner, outer, width) = (self.number(g, i, "fillOpacity", faintly), self.number(g, i, "lineOpacity", 1.0), self.number(g, i, "lineWidth", 2.5));
        let e = &g.items[i].json;
        // an area is always filled; a path only when that was switched on
        let shape = g.items[i].curve.as_ref().map_or(Shape::Path, |c| c.shape);
        let path = shape == Shape::Path;
        let area = g.items[i].curve.as_ref().is_some_and(|c| c.parts.iter().any(|p| p.1 != crate::parse::Cmp::Eq));
        let (fill, lines, how) = (path && e["fill"] == true, e["lines"] != false, Dash::of(e));
        for d in all {
            let k = d.index as usize;
            let lit = self.lit(i, d.index);
            let c = faint(color(k), inner.at(k) + lighter(lit));
            sheet.triangles(&d.area, v, c);
            let mut pieces: Vec<Vec<[f32; 2]>> = d.lines.iter().map(|l| l.iter().map(|p| v.at(p[0], p[1])).collect()).collect();
            if lines {
                // the chosen one is wider
                let wide = width.at(k) * self.look.wide() * if self.marks.chosen == Some(i) { 1.4 } else { 1.0 };
                let (w, c) = (wide * self.scale, faint(color(k), outer.at(k)));
                if let Some(held) = lit {
                    if d.open || !area && !matches!(how, Dash::Solid) {
                        let c = c.map(|x| x * if held { 0.3 } else { 0.5 });
                        let (cut, line) = dashes(pieces.clone(), if d.open { Dash::Dashed } else { how }, w, shape, v, self.scale, 0.0);
                        self.drawn(&cut, v, line + (4.5 * self.scale) as f32, sheet, c);
                    } else {
                        self.under(&pieces, v, w, held, sheet, c);
                    }
                }
                // the border of an area says whether it belongs to it, whatever style was chosen
                match if d.open { Dash::Dashed } else if area { Dash::Solid } else { how } {
                    Dash::Solid => {
                        if wide == 1.0 {
                            on_pixels(&mut pieces, self.scale);
                        }
                        self.drawn(&pieces, v, w as f32, sheet, c)
                    }
                    how => self.dashed(pieces.clone(), how, w, shape, v, sheet, c),
                }
            }
            if fill {
                pieces.iter().for_each(|p| self.shape(p, sheet, c));
            }
        }
    }

    fn disc(&mut self, at: [f32; 2], r: f32, sheet: &mut Sheet, c: [f32; 4]) {
        if r > 0.0 && c[3] > 0.0 && at[0].is_finite() && at[1].is_finite() {
            // thinner than a pixel is fainter instead
            let (r, color) = if r < 0.5 { (0.5, c.map(|c| c * r * 2.0)) } else { (r, c) };
            sheet.dot(Dot { at, r, round: 1.0, color });
        }
    }
    fn dot(&mut self, style: &str, [x, y]: [f32; 2], r: f32, sheet: &mut Sheet, c: [f32; 4]) {
        let around = |r: f32| -> Vec<[f32; 2]> {
            let n = ((r.sqrt() * 8.0) as usize).clamp(16, 256);
            (0..n).map(|k| { let (s, c) = (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos(); [x + r * c, y + r * s] }).collect()
        };
        let turn = |points: &[(f32, f32)]| points.iter().map(|p| [x + p.0 * r, y + p.1 * r]).collect::<Vec<_>>();
        match style {
            "OPEN" => {
                let p = self.look.paper;
                self.disc([x, y], r / 2.0, sheet, [p[0] * c[3], p[1] * c[3], p[2] * c[3], c[3]]);
                self.stroke(&[around(r * 0.75)], true, false, r / 2.0, sheet, c);
            }
            "SQUARE" => if r > 0.0 && c[3] > 0.0 { sheet.dot(Dot { at: [x, y], r, round: 0.0, color: c }) },
            "DIAMOND" => self.shape(&turn(&[(0.0, -1.2), (-1.2, 0.0), (0.0, 1.2), (1.2, 0.0)]), sheet, c),
            "TRIANGLE" => self.shape(&turn(&[(0.0, -1.4), (-1.2124356, 0.7), (1.2124356, 0.7)]), sheet, c),
            "CROSS" | "PLUS" => {
                // two bars with round ends
                let d = if style == "CROSS" { 0.70710678f32 } else { 0.0 };
                let (long, w) = (r, r * 0.7);
                let (p, q) = if d > 0.0 { ((d, d), (d, -d)) } else { ((1.0, 0.0), (0.0, 1.0)) };
                let bar = |p: (f32, f32)| vec![[x - p.0 * long, y - p.1 * long], [x + p.0 * long, y + p.1 * long]];
                if c[3] < 0.999 { self.line(&[bar(p), bar(q)], false, w, sheet, c) } else { self.stroke(&[bar(p), bar(q)], false, true, w, sheet, c) }
            }
            "STAR" => {
                let star: Vec<(f32, f32)> = (0..10).map(|k| { let (s, c) = (k as f32 * std::f32::consts::PI / 5.0).sin_cos(); let r = if k % 2 == 0 { 1.309 } else { 0.5 }; (s * r, -c * r) }).collect();
                self.shape(&turn(&star), sheet, c)
            }
            _ => self.disc([x, y], r, sheet, c),
        }
    }

    /// cut lines into dashes or dots; each of them begins with a dash
    fn dashed(&mut self, lines: Vec<Vec<[f32; 2]>>, how: Dash, width: f64, shape: Shape, v: &View, sheet: &mut Sheet, color: [f32; 4]) {
        let (pieces, w) = dashes(lines, how, width, shape, v, self.scale, 0.0);
        self.drawn(&pieces, v, w, sheet, color);
    }
    /// text with its foot beginning at a place
    fn write(&mut self, sheet: &mut Sheet, mut t: Text, x: f32, y: f32) {
        // the foot of level writing stands on a whole pixel, as in a browser
        let y = if t.angle == 0.0 { (y - 0.01).round() } else { y };
        let (mut px, mut py) = (x.floor(), y.floor());
        t.part = [((x - px) * 4.0).round() as u8, ((y - py) * 4.0).round() as u8];
        for (part, p) in t.part.iter_mut().zip([&mut px, &mut py]) {
            if *part == 4 {
                (*part, *p) = (0, *p + 1.0);
            }
        }
        let i = match self.known.iter().position(|k| matches!(&k.0, Known::Text(k) if *k == t)) {
            Some(i) => i,
            None => {
                let Some((p, corner)) = self.words.picture(&t) else { return };
                self.keep(sheet, Known::Text(t), p, corner)
            }
        };
        self.pasted(sheet, i, [px, py]);
    }
    /// a new picture gets a place among those that are known
    fn keep(&mut self, sheet: &mut Sheet, what: Known, p: Picture, corner: [f32; 2]) -> usize {
        let new = (what, corner, [p.width as f32, p.height as f32], self.count);
        let i = match self.known.iter().position(|k| k.0 == Known::Nothing) {
            Some(i) => { self.known[i] = new; i }
            None => { self.known.push(new); self.known.len() - 1 }
        };
        self.dark.insert(i, p.pixels.iter().skip(3).step_by(4).map(|&a| a as f32).sum::<f32>() / 255.0 / (p.width * p.height).max(1) as f32);
        sheet.new_words.push((i, p));
        i
    }
    fn pasted(&mut self, sheet: &mut Sheet, i: usize, [px, py]: [f32; 2]) {
        let k = &mut self.known[i];
        k.3 = self.count;
        let ([ox, oy], [w, h]) = (k.1, k.2);
        let from = sheet.vertices.len() as u32;
        for (s, t) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            sheet.vertices.push(Vertex { at: [px + ox + s * w, py + oy + t * h], uv: [s, t], size: [0.0; 3], color: [1.0; 4] });
        }
        sheet.indices.extend([0, 1, 2, 0, 2, 3].map(|k| from + k));
        sheet.end(Paint::Words(i));
    }

    /// the lines and numbers of the graph paper
    fn paper(&mut self, g: &Graph, sheet: &mut Sheet) {
        let key = (g.viewport, g.size, self.look);
        if self.sheet.as_ref().is_none_or(|s| s.0 != key || s.1 != g.graph) {
            let words = &self.words;
            let p = Paper { graph: &g.graph, view: g.viewport, size: g.size, look: self.look, width: &|t, size, math| words.wide(t, size as f32, math) as f64 };
            self.sheet = Some((key, g.graph.clone(), p.marks()));
        }
        let (_, set, marks) = self.sheet.take().unwrap();
        let s = self.scale;
        let at = |p: &[f64; 2]| [(p[0] * s).clamp(-1e6, 1e6) as f32, (p[1] * s).clamp(-1e6, 1e6) as f32];
        for m in &marks {
            match m {
                Mark::Line { from, to, width, ink } => self.stroke(&[vec![at(from), at(to)]], false, false, (width * s) as f32, sheet, faint(*ink, 1.0)),
                Mark::Ring { middle, radii, width, ink } => {
                    let n = (radii[0].max(radii[1]) * s).sqrt().clamp(4.0, 200.0) as usize * 8;
                    let round = (0..n).map(|k| { let (sin, cos) = (k as f64 / n as f64 * std::f64::consts::TAU).sin_cos(); at(&[middle[0] + radii[0] * cos, middle[1] + radii[1] * sin]) }).collect();
                    self.stroke(&[round], true, false, (width * s) as f32, sheet, faint(*ink, 1.0));
                }
                Mark::Head { corners, width, ink } => {
                    let c: Vec<[f32; 2]> = corners.iter().map(at).collect();
                    self.shape(&c, sheet, faint(*ink, 1.0));
                    self.line(&[c], true, (width * s) as f32, sheet, faint(*ink, 1.0));
                }
                Mark::Text { text, at, size, ink, up, math } => {
                    let halo = [self.look.paper[0], self.look.paper[1], self.look.paper[2]];
                    let t = Text { text: text.clone(), size: (size * s) as f32, angle: if *up { std::f32::consts::FRAC_PI_2 } else { 0.0 }, color: *ink, around: 3.0 * s as f32, halo, math: *math, part: [0; 2] };
                    if at[0] < g.size.0 && at[1] > 0.0 && (*up || at[1] < g.size.1 + size) {
                        self.write(sheet, t, (at[0] * s) as f32, (at[1] * s) as f32);
                    }
                }
            }
        }
        self.sheet = Some((key, set, marks));
    }

    /// labels lie on top of everything
    fn labels(&mut self, g: &mut Graph, v: &View, sheet: &mut Sheet) {
        let scale = self.scale;
        let mut todo = vec![];
        for i in 0..g.items.len() {
            if matches!(g.shown[i].as_ref().map(|s| &s.what), Some(What::Objects(_))) {
                todo.extend(self.object_labels(g, i, v));
                continue;
            }
            let e = &g.items[i].json;
            if e["showLabel"] != true || g.items[i].kind == Kind::Image {
                continue;
            }
            let Some(What::Points(at)) = g.shown[i].as_ref().map(|s| &s.what) else { continue };
            let at = at.clone();
            let written = e["label"].as_str().unwrap_or("").to_string();
            let mode = e["editableLabelMode"].as_str().unwrap_or("NONE");
            let (field, math) = (matches!(mode, "TEXT" | "MATH"), mode == "MATH");
            let latex = e["latex"].as_str().unwrap_or("").to_string();
            let place = e["labelOrientation"].as_str().unwrap_or("default").to_string();
            let around = if e["suppressTextOutline"] == true { 0.0 } else { (3.0 * scale) as f32 };
            let (size, angle) = (self.number(g, i, "labelSize", 1.0), self.number(g, i, "labelAngle", 0.0));
            let holds = g.holds(i).is_some();
            let color = self.colors(g, i);
            let (dot, opacity) = (self.number(g, i, "pointSize", 8.0), self.number(g, i, "pointOpacity", 1.0));
            for (k, p) in at {
                let k = k as usize;
                let [x, y] = v.at(p[0], p[1]).map(|x| x as f64 / scale);
                if !(-20.0..=g.size.0 + 20.0).contains(&x) || !(-20.0..=g.size.1 + 20.0).contains(&y) {
                    continue;
                }
                let [left, right, bottom, top] = g.viewport;
                let text = if written.is_empty() && !field { labels::coordinates(p, &latex, [scale / v.unit, scale / v.unit_y], [right - left, top - bottom]) } else { g.label_text(&written, k) };
                // "small" and other words for a size count for nothing
                let size = Some(size.at(k)).filter(|s| !s.is_nan()).unwrap_or(1.0) * 17.6 * self.look.letters * if self.look.projector { 1.2 } else { 1.0 };
                if !(size > 0.0) || opacity.at(k) <= 0.0 || text.trim().is_empty() && !field {
                    continue;
                }
                let text = if math && !text.contains('`') { format!("`{text}`") } else { text };
                let [w, h] = if field { labels::FIELD.size_of(&text, size) } else { labels::size_of(&text, size) };
                let r = if g.items[i].label_only { -3.0 } else { dot.at(k) * self.look.dots() / 2.0 * if holds { 3.0 } else { 1.0 } };
                let places = labels::places(w, h, r);
                let turn = Some(angle.at(k)).filter(|a| a.is_finite()).unwrap_or(0.0);
                let c = faint(color(k), opacity.at(k));
                let color = if c[3] > 0.0 { [c[0] / c[3], c[1] / c[3], c[2] / c[3], c[3]] } else { c };
                let color = if self.lit(i, k as u32).is_some() { darker(color) } else { color };
                // one place, or those among which the emptiest is taken
                let some: Vec<(f64, f64)> = match place.as_str() {
                    "center" => vec![(0.0, 0.0)],
                    "right" => vec![places[0]],
                    "left" => vec![places[1]],
                    "above" => vec![places[2]],
                    "below" => vec![places[3]],
                    "above_left" => vec![places[4]],
                    "above_right" => vec![places[5]],
                    "below_left" => vec![places[6]],
                    "below_right" => vec![places[7]],
                    "center_auto" => vec![places[0], places[1], (0.0, 0.0)],
                    "auto_center" => vec![places[2], places[3], (0.0, 0.0)],
                    // the label of a hidden point stands in its place
                    _ if g.items[i].label_only => vec![(0.0, 0.0)],
                    _ => places.to_vec(),
                };
                todo.push(Label { who: (i, k as u64), x, y, w, h, some, text: Text { text, size: size as f32, angle: turn as f32, color, around, halo: [self.look.paper[0], self.look.paper[1], self.look.paper[2]], math: false, part: [0; 2] }, field });
            }
        }
        // a label keeps the place it has got for as long as it is on the screen; only new ones look for one
        let chosen: Vec<Option<usize>> = todo.iter().map(|l| match l.some.len() { 1 => Some(0), n => self.placed.get(&l.who).filter(|p| p.1 + 1 >= self.count && p.0 < n).map(|p| p.0) }).collect();
        let mut inked = None;
        if chosen.contains(&None) {
            let known = &self.known;
            let boxes: Vec<_> = todo.iter().zip(&chosen).filter(|(_, c)| c.is_none()).flat_map(|(l, _)| l.some.iter().map(|&p| l.covers(p))).collect();
            let mut all = Inked::around(sheet, scale, g.size, &boxes, |i| match known[i].0 { Known::Text(_) => Some(self.dark[&i]), Known::Label(_) => Some(1.0), _ => None });
            todo.iter().zip(&chosen).filter_map(|(l, c)| Some(l.covers(l.some[(*c)?]))).for_each(|b| all.cover(b));
            inked = Some(all);
        }
        self.placed.retain(|_, p| p.1 + 1 >= self.count);
        for (l, k) in todo.into_iter().zip(chosen) {
            let k = k.unwrap_or_else(|| {
                let inked = inked.as_mut().unwrap();
                let boxes: Vec<_> = l.some.iter().map(|&p| l.covers(p)).collect();
                let k = inked.emptiest(&boxes);
                inked.cover(boxes[k]);
                k
            });
            if l.some.len() > 1 {
                self.placed.insert(l.who, (k, self.count));
            }
            let (mx, my) = l.middle(l.some[k]);
            let (sin, cos) = (l.text.angle as f64).sin_cos();
            // the upper left corner
            let (tx, ty) = (-l.w / 2.0, -l.h / 2.0);
            let (px, py) = ((mx + tx * cos + ty * sin) * scale, (my - tx * sin + ty * cos) * scale);
            if l.field {
                let t = Text { angle: 0.0, around: 0.0, ..l.text };
                let i = match self.known.iter().position(|k| matches!(&k.0, Known::Field(k) if *k == t)) {
                    Some(i) => i,
                    None => {
                        let Some((p, corner)) = labels::FIELD.picture(&t, [l.w, l.h], scale) else { continue };
                        self.keep(sheet, Known::Field(t), p, corner)
                    }
                };
                self.pasted(sheet, i, [((mx - l.w / 2.0) * scale).round() as f32, ((my - l.h / 2.0) * scale).round() as f32]);
                continue;
            }
            let (mut t, mut at) = (l.text, [px.floor() as f32, py.floor() as f32]);
            for (k, p) in [px, py].into_iter().enumerate() {
                t.part[k] = ((p - p.floor()) * 4.0).round() as u8;
                if t.part[k] == 4 {
                    (t.part[k], at[k]) = (0, at[k] + 1.0);
                }
            }
            let i = match self.known.iter().position(|k| matches!(&k.0, Known::Label(k) if *k == t)) {
                Some(i) => i,
                None => {
                    let Some((p, corner)) = self.words.label(&t, scale) else { continue };
                    self.keep(sheet, Known::Label(t), p, corner)
                }
            };
            self.pasted(sheet, i, at);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Dash {
    Solid,
    Dashed,
    Dotted,
}
impl Dash {
    fn of(e: &serde_json::Value) -> Dash {
        match e["lineStyle"].as_str() {
            Some("DASHED") => Dash::Dashed,
            Some("DOTTED") => Dash::Dotted,
            _ => Dash::Solid,
        }
    }
}

fn plain(at: [f32; 2], color: [f32; 4]) -> Vertex {
    Vertex { at, uv: [0.5; 2], size: [0.0; 3], color }
}
fn add(sheet: &mut Sheet, out: VertexBuffers<Vertex, u32>) {
    let from = sheet.vertices.len() as u32;
    sheet.vertices.extend(out.vertices);
    sheet.indices.extend(out.indices.iter().map(|k| from + k));
}

/// does the outline turn the same way at every corner, and only once around?
fn convex(p: &[[f32; 2]]) -> bool {
    let n = p.len();
    let (mut way, mut turns) = (0.0f32, 0);
    let mut last_down = p[0][1] - p[n - 1][1];
    for i in 0..n {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if cross.abs() > 1e-3 {
            if way * cross < 0.0 {
                return false;
            }
            way = cross;
        }
        let down = b[1] - a[1];
        if down != 0.0 {
            if down * last_down < 0.0 {
                turns += 1;
            }
            last_down = down;
        }
    }
    turns <= 2
}

/// A line whose edges are as smooth as a browser makes them: beyond them it fades out over one pixel. Not for see-through colours when it
/// lies on itself (`see_through`).
fn stroke(pieces: &[Vec<[f32; 2]>], closed: bool, round: bool, width: f32, sheet: &mut Sheet, color: [f32; 4]) {
    if !(width > 0.0) || color[3] <= 0.0 {
        return;
    }
    // thinner than a pixel is fainter instead
    let (w, color) = if width < 1.0 { (1.0, color.map(|c| c * width)) } else { (width, color) };
    let half = w / 2.0 + 0.5;
    let out = -0.5 / w;
    let corner = |at: [f32; 2], across: f32| Vertex { at, uv: [across, 0.5], size: [w, 1e6, 0.0], color };
    // so many corners make a circle
    let arc = (1.0 - 0.06 / half).acos() * 2.0;
    // a part of a circle from one direction to another, the way that `turn` goes
    let fan = |sheet: &mut Sheet, c: [f32; 2], from: f32, turn: f32| {
        let n = (turn.abs() / arc).ceil().max(1.0) as u32;
        let first = sheet.vertices.len() as u32;
        sheet.vertices.push(corner(c, 0.5));
        for k in 0..=n {
            let (sin, cos) = (from + turn * k as f32 / n as f32).sin_cos();
            sheet.vertices.push(corner([c[0] + half * cos, c[1] + half * sin], out));
        }
        sheet.indices.extend((1..=n).flat_map(|k| [first, first + k, first + k + 1]));
    };
    let pair = |sheet: &mut Sheet, c: [f32; 2], n: [f32; 2]| {
        sheet.vertices.push(corner([c[0] + n[0] * half, c[1] + n[1] * half], out));
        sheet.vertices.push(corner([c[0] - n[0] * half, c[1] - n[1] * half], 1.0 - out));
    };
    let quad = |sheet: &mut Sheet| {
        let l = sheet.vertices.len() as u32;
        sheet.indices.extend([l - 4, l - 3, l - 2, l - 2, l - 3, l - 1]);
    };
    let mut p: Vec<[f32; 2]> = vec![];
    for piece in pieces {
        p.clear();
        for &q in piece {
            if p.last().is_none_or(|l| (l[0] - q[0]).abs() + (l[1] - q[1]).abs() > 1e-3) {
                p.push(q);
            }
        }
        if closed && p.len() > 2 && (p[0][0] - p[p.len() - 1][0]).abs() + (p[0][1] - p[p.len() - 1][1]).abs() <= 1e-3 {
            p.pop();
        }
        if p.len() < 2 {
            if let Some(&c) = p.first().filter(|_| round) {
                fan(sheet, c, 0.0, std::f32::consts::TAU);
            }
            continue;
        }
        let closed = closed && p.len() > 2;
        let n = p.len();
        let way = |i: usize| { let (a, b) = (p[i % n], p[(i + 1) % n]); let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let l = dx.hypot(dy); ([dx / l, dy / l], l) };
        let across = |d: [f32; 2]| [d[1], -d[0]];
        let angle = |d: [f32; 2]| d[1].atan2(d[0]);
        let pieces = if closed { n } else { n - 1 };
        let (mut d, mut long) = way(0);
        if round && !closed {
            fan(sheet, p[0], angle(d) + std::f32::consts::FRAC_PI_2, std::f32::consts::PI);
        }
        pair(sheet, p[0], across(d));
        for i in 0..pieces {
            let end = p[(i + 1) % n];
            if i + 1 == pieces && !closed {
                pair(sheet, end, across(d));
                quad(sheet);
                if round {
                    fan(sheet, end, angle(d) - std::f32::consts::FRAC_PI_2, std::f32::consts::PI);
                }
                break;
            }
            let (e, next) = way(i + 1);
            let cos = d[0] * e[0] + d[1] * e[1];
            let sin = d[0] * e[1] - d[1] * e[0];
            let last = i + 1 == pieces;
            // a gentle bend: both parts share their corners
            if cos > 0.9 && half * sin.abs() < long.min(next) && !last {
                let (a, b) = (across(d), across(e));
                pair(sheet, end, [(a[0] + b[0]) / (1.0 + cos), (a[1] + b[1]) / (1.0 + cos)]);
                quad(sheet);
            } else {
                pair(sheet, end, across(d));
                quad(sheet);
                if sin != 0.0 || cos < 0.0 {
                    let turn = sin.atan2(cos);
                    let from = angle(d) - std::f32::consts::FRAC_PI_2.copysign(turn);
                    fan(sheet, end, from, turn);
                }
                if !last {
                    pair(sheet, end, across(e));
                }
            }
            (d, long) = (e, next);
        }
    }
    sheet.end(Paint::Plain);
}
/// the dashes of lines, and how wide they are; `more`: so many pixels around the screen are wanted too
fn dashes(lines: Vec<Vec<[f32; 2]>>, how: Dash, width: f64, shape: Shape, v: &View, scale: f64, more: f64) -> (Vec<Vec<[f32; 2]>>, f32) {
    // an equation is drawn as Desmos solves it: from left to right, the lower part first
    dash(&if shape == Shape::Plane { rightwards(lines) } else { lines }, how, width, shape, v, scale, more)
}
fn dash(lines: &[Vec<[f32; 2]>], how: Dash, width: f64, shape: Shape, v: &View, scale: f64, more: f64) -> (Vec<Vec<[f32; 2]>>, f32) {
    let width = width as f32;
    let (on, off, w) = match how {
        Dash::Dotted => (0.04 * width, 3.2 * width, 2.0 * width),
        _ => (4.4 * width, 2.8 * width, width),
    };
    let mut pieces: Vec<Vec<[f32; 2]>> = vec![];
    if !(width > 0.05) {
        return (pieces, w);
    }
    // the box that Desmos cuts them to: the first dash begins there
    let s = scale as f32;
    let (along, out) = (if width > 3.0 * s { width } else { 0.0 }, w + 3.0 * s);
    let beside = if matches!(shape, Shape::Up | Shape::Plane) { along } else { out };
    let over = if shape == Shape::Across { along } else { out };
    let (beside, over) = (beside + more as f32, over + more as f32);
    let sight = [-beside, -over, v.width as f32 + beside, v.height as f32 + over];
    for line in lines.iter().flat_map(|l| seen(l, sight, match shape { Shape::Up => Some(1), Shape::Across => Some(0), _ => None })) {
        // `left`: until the pen changes between on and off
        let (mut pen, mut left) = (true, on);
        let Some(&first) = line.first() else { continue };
        pieces.push(vec![first]);
        for p in line.windows(2) {
            let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
            let length = dx.hypot(dy);
            let mut done = 0.0;
            while length - done > left {
                done += left;
                let at = [p[0][0] + dx * done / length, p[0][1] + dy * done / length];
                if pen { pieces.last_mut().unwrap().push(at) } else { pieces.push(vec![at]) }
                pen = !pen;
                left = if pen { on } else { off };
            }
            left -= length - done;
            if pen {
                pieces.last_mut().unwrap().push(p[1]);
            }
        }
    }
    (pieces, w)
}

/// Takes out the places of a line that lie on it without being there, to so much of a pixel: crossings of pixels stand less than one apart.
fn fewer(p: &mut Vec<[f32; 2]>, off: f32) {
    if p.len() < 3 {
        return;
    }
    let mut kept = 1;
    let mut from = p[0];
    // the directions from there in which everything since then lies near enough, around the first
    let (mut first, mut low, mut high, mut far) = ([0f32; 2], -1f32, 1f32, 0f32);
    for k in 1..p.len() {
        let d = [p[k][0] - from[0], p[k][1] - from[1]];
        let long = d[0].hypot(d[1]);
        if far == 0.0 {
            if long > 0.0 {
                (first, far) = ([d[0] / long, d[1] / long], long);
                (low, high) = (-off / long, off / long);
            }
            continue;
        }
        let (along, across) = (d[0] * first[0] + d[1] * first[1], d[1] * first[0] - d[0] * first[1]);
        let slope = across / along;
        if along > 0.0 && long >= far && slope >= low && slope <= high {
            far = long;
            (low, high) = (low.max(slope - off / long), high.min(slope + off / long));
            continue;
        }
        // the one before is the last that could be left out
        from = p[k - 1];
        p[kept] = from;
        kept += 1;
        let d = [p[k][0] - from[0], p[k][1] - from[1]];
        let long = d[0].hypot(d[1]);
        far = long;
        if long > 0.0 {
            first = [d[0] / long, d[1] / long];
            (low, high) = (-off / long, off / long);
        }
    }
    p[kept] = p[p.len() - 1];
    p.truncate(kept + 1);
}
/// a level line one pixel wide fills a row of them
fn on_pixels(pieces: &mut [Vec<[f32; 2]>], scale: f64) {
    let half = (scale / 2.0) as f32;
    pieces.iter_mut().flatten().for_each(|p| *p = [p[0] + half, p[1] + half]);
}

/// Lines cut where they turn back, each from left to right. A line straight up goes to and fro by a little: that is no turn.
fn rightwards(lines: Vec<Vec<[f32; 2]>>) -> Vec<Vec<[f32; 2]>> {
    const NOTHING: f32 = 0.05;
    let mut out: Vec<Vec<[f32; 2]>> = vec![];
    for l in lines {
        let from = out.len();
        // where this piece begins, how far it has come, and which way it goes
        let (mut start, mut far, mut way) = (0, 0, 0.0);
        for (k, p) in l.iter().enumerate() {
            let on = p[0] - l[far][0];
            if way == 0.0 && on.abs() > NOTHING {
                (way, far) = (on.signum(), k);
            } else if on * way > 0.0 {
                far = k;
            } else if on * way < -NOTHING {
                out.push(l[start..=far].to_vec());
                (start, far, way) = (far, k, -way);
            }
        }
        if l.len() > start + 1 {
            out.push(l[start..].to_vec());
        }
        // a round line can begin anywhere
        if l.len() > 2 && l[0] == l[l.len() - 1] && out.len() - from > 2 {
            let mut last = out.pop().unwrap();
            last.extend_from_slice(&out[from][1..]);
            out[from] = last;
        }
        for piece in &mut out[from..] {
            if piece[0][0] > piece[piece.len() - 1][0] {
                piece.reverse();
            }
        }
    }
    let middle = |l: &Vec<[f32; 2]>| l[l.len() / 2][1];
    out.sort_by(|a, b| middle(b).total_cmp(&middle(a)));
    out
}

/// The parts of a line within a box: left, top, right, bottom. A line that leaves over a side of this axis and comes back there goes along that side.
fn seen(line: &[[f32; 2]], b: [f32; 4], axis: Option<usize>) -> Vec<Vec<[f32; 2]>> {
    let mut out: Vec<Vec<[f32; 2]>> = vec![];
    let mut inside = false;
    for p in line.windows(2) {
        let (from, to) = (p[0], p[1]);
        let d = [to[0] - from[0], to[1] - from[1]];
        let (mut enter, mut leave) = (0f32, 1f32);
        for k in 0..2 {
            let (a, z) = ((b[k] - from[k]) / d[k], (b[k + 2] - from[k]) / d[k]);
            if d[k] == 0.0 {
                if from[k] < b[k] || from[k] > b[k + 2] {
                    leave = -1.0;
                }
            } else {
                (enter, leave) = (enter.max(a.min(z)), leave.min(a.max(z)));
            }
        }
        if enter > leave {
            inside = false;
            continue;
        }
        let at = |t: f32| if t <= 0.0 { from } else if t >= 1.0 { to } else { [from[0] + d[0] * t, from[1] + d[1] * t] };
        if !inside || enter > 0.0 {
            let p = at(enter);
            let back = axis.is_some_and(|k| out.last().and_then(|l| l.last()).is_some_and(|q| (q[k] - p[k]).abs() < 0.01 && ((p[k] - b[k]).abs() < 0.01 || (p[k] - b[k + 2]).abs() < 0.01)));
            if back { out.last_mut().unwrap().push(p) } else { out.push(vec![p]) }
        }
        out.last_mut().unwrap().push(at(leave));
        inside = leave >= 1.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// what one formula puts on the paper
    fn sheet_of(latex: &str, view: f64) -> (Sheet, Vec<Drawn>) {
        let mut g = Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": latex, "color": "#c74440" }] },
            "graph": { "viewport": { "xmin": -view, "xmax": view, "ymin": -view, "ymax": view } } }), (1000.0, 600.0)).unwrap();
        let mut scene = Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0);
        let mut sheet = Sheet::default();
        scene.draw(&mut g, &mut sheet);
        let What::Curves(all) = &g.shown[0].as_ref().unwrap().what else { panic!() };
        (sheet, all.to_vec())
    }

    /// In a window curves are worked out beside the pictures; when that is done the window shows what a picture that waits does.
    #[test]
    fn a_window_shows_the_same() {
        for (latex, look) in [("x^2+y^2<9", json!({})), ("x^2+y^2<9", json!({ "lineOpacity": "0.5" })), ("y=\\sin(x)", json!({})), ("y=\\sin(x)", json!({ "lineOpacity": "0.5", "lineStyle": "DASHED" })), ("\\sin(xy)=\\frac{1}{2}", json!({}))] {
            let mut e = json!({ "type": "expression", "id": "1", "latex": latex, "color": "#c74440" });
            look.as_object().unwrap().iter().for_each(|(k, v)| e[k] = v.clone());
            let covered = |live: bool| {
                let mut g = Graph::load(&json!({ "expressions": { "list": [e] }, "graph": { "viewport": {} } }), (400.0, 240.0)).unwrap();
                let mut scene = Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0);
                scene.live = live;
                let mut sheet = Sheet::default();
                scene.draw(&mut g, &mut sheet);
                while let Some(ms) = scene.due() {
                    std::thread::sleep(std::time::Duration::from_secs_f64(ms / 1e3));
                    scene.draw(&mut g, &mut sheet);
                }
                Inked::new(&sheet, 1.0, (400.0, 240.0), |_| Some(1.0)).all()
            };
            let (waits, window) = (covered(false), covered(true));
            assert!(waits > 100.0 && (waits / window - 1.0).abs() < 0.01, "{latex} {look}: {waits} and {window}");
        }
    }
    /// A see-through line of many points is drawn alone and then laid on the graph once; one no wider than a pixel adds up where it lies on
    /// itself, as in a browser (compared with desmos.com on a usual screen and on one with twice the pixels).
    #[test]
    fn see_through_lines_through_points() {
        for (width, covers) in [("1", 0), ("2", 1), ("6", 1)] {
            let mut g = Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": "(\\cos([1...50]),\\sin(3\\cdot[1...50]))", "color": "#c74440", "lines": true, "points": false, "lineOpacity": "0.5", "lineWidth": width }] }, "graph": { "viewport": {} } }), (400.0, 240.0)).unwrap();
            let (mut scene, mut sheet) = (Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0), Sheet::default());
            scene.draw(&mut g, &mut sheet);
            assert_eq!(sheet.covers.len(), covers, "{width}");
            let c = sheet.covers.first();
            assert!(c.is_none_or(|c| c.vertices.iter().all(|v| v.color == [1.0; 4]) && c.cuts.len() == 1), "{width}");
            let mut again = Sheet::default();
            scene.draw(&mut g, &mut again);
            assert!(sheet.same(&again), "{width}");
        }
    }
    /// hundreds of them share one picture and are laid on the graph together; those that reach over the edge are cut there
    #[test]
    fn see_through_lines_share_a_picture() {
        let list = json!([{ "type": "expression", "id": "1", "latex": "(a+t/2,b+t^2/9)\\operatorname{for}a=[-9...9],b=[-5...4]", "color": "#c74440", "lineOpacity": "0.9" }]);
        let mut g = Graph::load(&json!({ "expressions": { "list": list }, "graph": { "viewport": { "xmin": -10, "xmax": 10, "ymin": -5, "ymax": 5 } } }), (1000.0, 500.0)).unwrap();
        let (mut scene, mut sheet) = (Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0), Sheet::default());
        scene.draw(&mut g, &mut sheet);
        assert_eq!(sheet.covers.len(), 1);
        assert_eq!(sheet.parts.iter().filter(|p| matches!(p.0, Paint::Cover(_))).count(), 1);
        let c = &sheet.covers[0];
        assert!(c.cuts.iter().any(|c| c.1.is_some()) && c.cuts.iter().any(|c| c.1.is_none()));
        // no two in one place
        let mut full = Cover { size: [256, 256], ..Default::default() };
        let mut seen: Vec<[u32; 4]> = vec![];
        for k in 0.. {
            let (w, h) = (20 + k * 7 % 90, 10 + k * 13 % 60);
            let Some([x, y]) = full.place(w, h) else { break };
            assert!(x + w <= 256 && y + h <= 256 && seen.iter().all(|s| x >= s[0] + s[2] || s[0] >= x + w || y >= s[1] + s[3] || s[1] >= y + h), "{k}");
            seen.push([x, y, w, h]);
        }
        assert!(seen.len() > 10);
    }
    /// the grid switched off and on, a step, a label: the paper is another one though nobody moved it
    #[test]
    fn the_settings_of_the_paper_show_at_once() {
        let mut g = Graph::load(&json!({ "expressions": { "list": [] }, "graph": { "viewport": {} } }), (400.0, 240.0)).unwrap();
        let (mut scene, mut before) = (Scene::new(&g, (vec![], vec![]), 1.0), Sheet::default());
        scene.draw(&mut g, &mut before);
        for (name, value) in [("showGrid", json!(false)), ("showGrid", json!(true)), ("xAxisStep", json!(4)), ("xAxisNumbers", json!(false)), ("polarMode", json!(true)), ("yAxisArrowMode", json!("BOTH"))] {
            g.graph[name] = value;
            let (mut now, mut fresh) = (Sheet::default(), Sheet::default());
            scene.draw(&mut g, &mut now);
            assert!(!now.same(&before), "{name}");
            Scene::new(&g, (vec![], vec![]), 1.0).draw(&mut g, &mut fresh);
            assert_eq!(now.vertices.len(), fresh.vertices.len(), "{name}");
            before = now;
        }
    }
    /// a page has no other threads: what is worked out in parts is the same as at once
    #[test]
    fn in_parts_it_is_the_same() {
        for latex in ["\\sin(xy)<\\cos(x)", "y=\\sin(9x)+[1,2]", "x^3-y^2=[1,2]", "y>\\int_{0}^{x}\\sin(t^2)dt", "\\sum_{n=1}^{400}\\frac{\\sin(nx)}{n}>y+x"] {
            let load = || { let mut g = Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": latex }] }, "graph": { "viewport": {} } }), (300.0, 200.0)).unwrap(); g.live = true; g.show(0); g.tasks.remove(&0).unwrap() };
            let (mut parts, mut whole, mut n) = (load(), load(), 0);
            whole.go(None);
            // the time is always over
            while !parts.go(Some(Instant::now())) { n += 1; assert!(n < 1_000_000) }
            assert!(n > 3, "{latex}: {n}");
            let (a, b) = (parts.done().0, whole.done().0);
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b.iter()) {
                // (an integral goes on from the places that were asked for before: the last digits hang on which they were)
                let near = |p: &[Vec<[f64; 2]>], q: &[Vec<[f64; 2]>]| p.len() == q.len() && p.iter().zip(q).all(|(p, q)| p.len() == q.len() && p.iter().zip(q).all(|(p, q)| p[0] == q[0] && (p[1] - q[1]).abs() < 1e-6));
                assert!((a.lines == b.lines || latex.contains("int") && near(&a.lines, &b.lines)) && a.area.len() == b.area.len() && !(b.lines.is_empty() && b.area.is_empty()), "{latex}");
            }
        }
    }
    /// What only the evaluator can do is asked for a few milliseconds in every picture, and looks the same in the end
    #[test]
    fn the_evaluator_never_holds_a_picture() {
        let size = (300.0, 200.0);
        for (latex, plane) in [("\\operatorname{unique}([x,y,1])[1]\\sin(y)>x-2", true), ("y=\\operatorname{tdist}(2.5).\\operatorname{cdf}(x)\\cdot3", false), ("y=\\operatorname{tdist}([2.5,a]).\\operatorname{cdf}(x)\\cdot3", false)] {
            let load = || Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": latex, "color": "#c74440" }, { "type": "expression", "id": "2", "latex": "a=1.5" }] }, "graph": { "viewport": {} } }), size).unwrap();
            let (mut g, mut at_once) = (load(), load());
            let (mut scene, mut sheet, mut right) = (Scene::new(&g, (vec![[None; 3]; 2], vec![]), 1.0), Sheet::default(), Sheet::default());
            scene.live = true;
            let mut slices = 0;
            let mut finish = |scene: &mut Scene, g: &mut Graph, sheet: &mut Sheet| loop {
                scene.draw(g, sheet);
                if !scene.curves.values().any(|c| c.behind()) { break }
                std::thread::sleep(std::time::Duration::from_millis(2));
                slices += 1;
                assert!(slices < 20_000, "{latex}: it never ends");
            };
            finish(&mut scene, &mut g, &mut sheet);
            Scene::new(&at_once, (vec![[None; 3]; 2], vec![]), 1.0).draw(&mut at_once, &mut right);
            let ink = |s: &Sheet| Inked::new(s, 1.0, size, |_| Some(1.0)).all();
            let (a, b) = (ink(&sheet), ink(&right));
            assert!(b > 100.0 && (a - b).abs() < 1e-3 * b, "{latex}: {a} and {b}");
            // a value it hangs on changes on the way
            if !plane {
                for g in [&mut g, &mut at_once] {
                    let d = g.items[1].def.unwrap();
                    g.now += 1;
                    g.set_value(d, crate::value::Val::Num(crate::num::float(4.0)), crate::value::Ty::Num);
                }
                finish(&mut scene, &mut g, &mut sheet);
                right = Sheet::default();
                Scene::new(&at_once, (vec![[None; 3]; 2], vec![]), 1.0).draw(&mut at_once, &mut right);
                let (a, b) = (ink(&sheet), ink(&right));
                assert!((a - b).abs() < 1e-3 * b, "{latex}, another value: {a} and {b}");
            }
        }
    }
    /// dragged: the last curves moved, and new ones before their edge comes into sight
    #[test]
    fn a_dragged_paper_is_covered() {
        for latex in ["y=\\sin(3x)", "\\sin(3x)<y", "x^2+y^2=144", "\\cos(x)\\cos(y)>0"] {
            let size = (400.0, 240.0);
            let load = || Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": latex, "color": "#c74440" }] }, "graph": { "viewport": {} } }), size).unwrap();
            let (mut g, mut waits) = (load(), load());
            let (mut scene, mut sheet, home) = (Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0), Sheet::default(), g.viewport);
            scene.live = true;
            let ink = |s: &Sheet| Inked::new(s, 1.0, size, |_| Some(1.0)).all();
            // what was begun beside a picture is there before the next one, however slow the machine is
            let ready = |s: &mut Scene| while s.curves.values().any(|c| c.busy()) && !s.arrived() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            };
            scene.draw(&mut g, &mut sheet);
            ready(&mut scene);
            let mut again = 0;
            for k in 0..60 {
                // 20 pixels for one; 12 pixels in every picture
                let by = k as f64 * 0.6;
                let v = [home[0] + by, home[1] + by, home[2] + by / 3.0, home[3] + by / 3.0];
                g.see(v, size);
                let last = sheet.meshes.first().map(|m| m.0.id);
                sheet = Sheet::default();
                scene.draw(&mut g, &mut sheet);
                again += (sheet.meshes.first().map(|m| m.0.id) != last) as usize;
                waits.see(v, size);
                let mut right = Sheet::default();
                Scene::new(&waits, (vec![[None; 3]; 1], vec![]), 1.0).draw(&mut waits, &mut right);
                let (a, b) = (ink(&sheet), ink(&right));
                // (on a slow machine the first step shows what was there: the 12 pixels that came in are missing)
                assert!((a - b).abs() <= b.max(100.0) * if k == 1 { 0.05 } else { 0.03 }, "{latex}, picture {k}: {a} and {b}");
                std::thread::sleep(std::time::Duration::from_millis(4));
                ready(&mut scene);
            }
            assert!(again < 30, "{latex}: worked out {again} times");
        }
    }
    /// what is shown in a window may be behind, or the card's alone: a click goes by what is there now
    #[test]
    fn a_click_hits_what_moves() {
        for latex in ["(x-a)^2+y^2<1", "y>(x-a)^2", "(a+\\cos(t),\\sin(t))", "\\sin(a)x^2+y^2=1"] {
            let mut g = Graph::load(&json!({ "expressions": { "list": [
                { "type": "expression", "id": "0", "latex": "a=-5", "slider": { "hardMin": true, "hardMax": true, "min": "-9", "max": "9" } },
                { "type": "expression", "id": "1", "latex": latex, "color": "#c74440", "clickableInfo": { "enabled": true, "latex": "b\\to b+1" } },
                { "type": "expression", "id": "2", "latex": "b=0" }] }, "graph": { "viewport": {} } }), (1000.0, 600.0)).unwrap();
            let waits = |g: &mut Graph, live: bool| { g.live = live; g.now += 1; g.shown[1] = None; [(-5.0, 1.0), (4.0, 1.0), (1.0, 0.0)].map(|p| g.hit(p.0, p.1)) };
            let mut scene = Scene::new(&g, (vec![[None; 3]; 3], vec![]), 1.0);
            scene.live = true;
            scene.draw(&mut g, &mut Sheet::default());
            while scene.behind() {
                std::thread::sleep(std::time::Duration::from_millis(1));
                scene.draw(&mut g, &mut Sheet::default());
            }
            let def = g.slider(0).unwrap().def;
            for a in [4.0, -5.0, 0.5] {
                g.now += 1;
                g.set_value(def, crate::value::Val::Num(crate::num::float(a)), crate::value::Ty::Num);
                let right = waits(&mut g, false);
                g.tasks.clear();
                // (the mouse waits ten milliseconds at most: a machine that has much to do may need more once)
                let window = (0..20).map(|_| { let w = waits(&mut g, true); g.tasks.clear(); w }).find(|w| *w == right);
                assert!(window.is_some(), "{latex}, a={a}: {right:?} isn't found");
            }
        }
    }
    /// no place that is left out lies further off
    #[test]
    fn fewer_places_same_line() {
        let all: Vec<[f32; 2]> = (0..4000).map(|k| { let t = k as f32 * 0.002; [(400.0 + t * 20.0) * t.cos(), (400.0 + t * 20.0) * t.sin()] }).chain([[0.0, 0.0], [5.0, 0.0], [2.0, 0.0], [9.0, 0.0]]).collect();
        let mut few = all.clone();
        fewer(&mut few, 0.02);
        assert!(few.len() * 4 < all.len(), "{}", few.len());
        assert_eq!((few[0], few[few.len() - 1]), (all[0], all[all.len() - 1]));
        for p in &all {
            let off = few.windows(2).map(|s| {
                let d = [s[1][0] - s[0][0], s[1][1] - s[0][1]];
                let t = (((p[0] - s[0][0]) * d[0] + (p[1] - s[0][1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9)).clamp(0.0, 1.0);
                (p[0] - s[0][0] - d[0] * t).hypot(p[1] - s[0][1] - d[1] * t)
            }).fold(f32::MAX, f32::min);
            assert!(off < 0.03, "{p:?} is {off} off");
        }
    }

    /// Its borders stand straight up and down: rounding made them turn back at every other step, and each turn began a dash with two round ends
    #[test]
    fn upright_borders_are_dashed_like_others() {
        let (sheet, all) = sheet_of("\\sin\\left(20x\\right)\\sin\\left(20y\\right)>0", 10.0);
        let long: f64 = all[0].lines.iter().flat_map(|l| l.windows(2)).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]) * 50.0).sum();
        // 127 lines up and 76 across, and what is just out of sight
        assert!((140_000.0..200_000.0).contains(&long), "{long} pixels long");
        let border = sheet.vertices.iter().filter(|v| v.size[1] == 1e6).count();
        assert!((border as f64) < long * 6.0, "{border} corners for a border of {long:.0} pixels");
        // straight: no place is off its line by more than a tenth of a pixel, but beside the corners
        let step = std::f64::consts::PI / 20.0;
        let off = |v: f64| ((v / step).round() * step - v).abs() * 50.0;
        let far = all[0].lines.iter().flatten().filter(|p| off(p[0]).min(off(p[1])) > 0.1).count();
        assert!(far * 100 < all[0].lines.iter().flatten().count(), "{far} places beside the line");
    }
}
