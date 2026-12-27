//! From what a graph shows to triangles: everything a frame needs, in the order it is drawn. Places are in pixels from the upper left.
use crate::frame::{Corners, Place, What};
use crate::graph::{Graph, Kind};
use crate::pictures::Picture;
use crate::value::Val;
use crate::words::{Text, Words};
use lyon_tessellation::math::point;
use lyon_tessellation::path::{Path, Polygon};
use lyon_tessellation::{BuffersBuilder, FillOptions, FillTessellator, FillVertex, LineCap, LineJoin, StrokeOptions, StrokeTessellator, StrokeVertex, VertexBuffers};

#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub at: [f32; 2],
    pub uv: [f32; 2],
    /// of the whole picture in pixels, for smooth edges (0: a plain shape); which of its smaller copies is drawn
    pub size: [f32; 3],
    pub color: [f32; 4],
}

#[derive(Clone, Copy, PartialEq)]
pub enum Paint {
    Plain,
    Picture(usize),
    Words(usize),
}

#[derive(Default)]
pub struct Sheet {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// what is painted on the triangles up to here
    pub parts: Vec<(Paint, u32)>,
    pub paper: [f64; 3],
    /// words that were not needed before
    pub new_words: Vec<(usize, Picture)>,
}

impl Sheet {
    fn end(&mut self, paint: Paint) {
        let to = self.indices.len() as u32;
        match self.parts.last_mut() {
            Some(l) if l.0 == paint => l.1 = to,
            Some(l) if l.1 == to => {}
            _ => self.parts.push((paint, to)),
        }
    }
    pub fn same(&self, o: &Sheet) -> bool {
        self.vertices == o.vertices && self.indices == o.indices && self.parts == o.parts && self.paper == o.paper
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
    /// for each item its picture
    pictures: Vec<Option<usize>>,
    /// of the pictures themselves
    sizes: Vec<(u32, u32)>,
    order: Vec<usize>,
    words: Words,
    known: Vec<(Text, [f32; 2], [f32; 2], u64)>,
    fill: FillTessellator,
    stroke: StrokeTessellator,
    count: u64,
    /// pixels of the screen for one of the graph's
    pub scale: f64,
}

/// where the graph lies on the screen
#[derive(Clone, Copy)]
pub struct View {
    pub left: f64,
    pub top: f64,
    /// pixels to one unit across and up: rounded sides of the graph make them a little different
    pub unit: f64,
    pub unit_y: f64,
    pub width: f64,
    pub height: f64,
}
impl View {
    pub fn at(&self, x: f64, y: f64) -> [f32; 2] {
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
fn faint(c: [f32; 4], opacity: f64) -> [f32; 4] {
    let a = c[3] * opacity.clamp(0.0, 1.0) as f32;
    [c[0] * a, c[1] * a, c[2] * a, a]
}

impl Scene {
    /// `pictures`: for each item the number of its picture
    pub fn new(g: &Graph, (pictures, sizes): (Vec<Option<usize>>, Vec<(u32, u32)>), scale: f64) -> Scene {
        Scene { pictures, sizes, order: g.order(), words: Words::new(), known: vec![], fill: FillTessellator::new(), stroke: StrokeTessellator::new(), count: 0, scale }
    }

    pub fn draw(&mut self, g: &mut Graph, sheet: &mut Sheet) {
        self.count += 1;
        sheet.vertices.clear();
        sheet.indices.clear();
        sheet.parts.clear();
        let paper = g.graph["backgroundColor"].as_str().and_then(color_of).unwrap_or([1.0; 4]);
        sheet.paper = [paper[0] as f64, paper[1] as f64, paper[2] as f64];
        let [left, right, bottom, top] = g.viewport;
        let view = View { left, top, unit: g.size.0 * self.scale / (right - left), unit_y: g.size.1 * self.scale / (top - bottom), width: g.size.0 * self.scale, height: g.size.1 * self.scale };
        let mut paper_done = false;
        for k in 0..self.order.len() {
            let i = self.order[k];
            if !paper_done && !(g.items[i].kind == Kind::Image && !g.items[i].front) {
                paper_done = true;
                self.paper(g, &view, sheet);
            }
            if g.items[i].hidden {
                continue;
            }
            g.show(i);
            let shown = g.shown[i].take().unwrap();
            match &shown.what {
                What::Nothing => {}
                What::Pictures(places, mask) => {
                    if let Some(p) = self.pictures[i] {
                        for place in places {
                            self.picture(&view, sheet, p, place, mask.of(place.index));
                        }
                    }
                }
                What::Polygons(all) => self.polygons(g, i, &view, sheet, all),
                What::Curves(all) => self.curves(g, i, &view, sheet, all),
                What::Points(all) => {
                    if !g.items[i].label_only {
                        self.points(g, i, &view, sheet, all);
                    }
                }
            }
            g.shown[i] = Some(shown);
        }
        if !paper_done {
            self.paper(g, &view, sheet);
        }
        self.labels(g, &view, sheet);
        // words that were not on the screen for a while make room
        if self.known.len() > 512 {
            for k in &mut self.known {
                if k.3 + 600 < self.count {
                    k.0.text.clear();
                    k.3 = 0;
                }
            }
        }
    }

    fn picture(&mut self, v: &View, sheet: &mut Sheet, picture: usize, p: &Place, mask: Option<&Corners>) {
        let a = p.opacity.clamp(0.0, 1.0) as f32;
        if !(a > 0.0) {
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
        let own = g.items[i].json["color"].as_str().and_then(color_of).unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let v = g.part_value(i, "colorLatex");
        let one = |c: &crate::value::Color| { let [r, g, b] = [0, 1, 2].map(|k| (c[k].v() / 255.0).clamp(0.0, 1.0) as f32); [r, g, b, 1.0] };
        move |k| match &v {
            Some(Val::Color(c)) => one(c),
            Some(Val::Colors(l)) => l.get(k).map_or([0.0; 4], one),
            _ => own,
        }
    }

    fn polygons(&mut self, g: &mut Graph, i: usize, v: &View, sheet: &mut Sheet, all: &[(u32, Corners)]) {
        let color = self.colors(g, i);
        let (fill, lines) = (g.items[i].json["fill"] != false, g.items[i].json["lines"] != false);
        let (inner, outer, width) = (self.number(g, i, "fillOpacity", 0.4), self.number(g, i, "lineOpacity", 1.0), self.number(g, i, "lineWidth", 2.5));
        let how = Dash::of(&g.items[i].json);
        for (k, p) in all {
            let k = *k as usize;
            let at: Vec<[f32; 2]> = p.iter().map(|c| v.at(c[0].v(), c[1].v())).collect();
            if fill {
                self.shape(&at, sheet, faint(color(k), inner.at(k)));
            }
            if lines {
                let w = width.at(k) * self.scale;
                let c = faint(color(k), outer.at(k));
                if how == Dash::Solid {
                    self.line(&[at], true, w as f32, sheet, c);
                } else {
                    let mut round = at.clone();
                    round.push(at[0]);
                    self.dashed(round, how, w, sheet, c);
                }
            }
        }
    }

    fn points(&mut self, g: &mut Graph, i: usize, v: &View, sheet: &mut Sheet, all: &[(u32, [f64; 2])]) {
        let color = self.colors(g, i);
        let e = &g.items[i].json;
        let (dots, lines, fill, how, style) = (e["points"] != false, e["lines"] == true, e["fill"] == true, Dash::of(e), e["pointStyle"].as_str().unwrap_or("POINT").to_string());
        if lines || fill {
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
            if fill {
                let c = faint(color(0), self.number(g, i, "fillOpacity", 0.4).at(0));
                pieces.iter().for_each(|p| self.shape(p, sheet, c));
            }
            if lines {
                // it is one line: of a list for its width or opacity Desmos takes nothing
                let one = |m: Many, or: f64| if matches!(m.0, Val::Num(_)) { m.at(0) } else { or };
                let (w, c) = (one(self.number(g, i, "lineWidth", 2.5), 2.5) * self.scale, faint(color(0), one(self.number(g, i, "lineOpacity", 1.0), 1.0)));
                match how {
                    Dash::Solid => self.line(&pieces, false, w as f32, sheet, c),
                    _ => pieces.into_iter().for_each(|p| self.dashed(p, how, w, sheet, c)),
                }
            }
        }
        if !dots {
            return;
        }
        let (size, opacity) = (self.number(g, i, "pointSize", 8.0), self.number(g, i, "pointOpacity", 1.0));
        for (k, p) in all {
            let k = *k as usize;
            let (r, c) = ((size.at(k) * self.scale / 2.0) as f32, faint(color(k), opacity.at(k)));
            if !(r > 0.0) {
                continue;
            }
            self.dot(&style, v.at(p[0], p[1]), r, sheet, c);
        }
    }

    fn curves(&mut self, g: &mut Graph, i: usize, v: &View, sheet: &mut Sheet, all: &[crate::curves::Drawn]) {
        let color = self.colors(g, i);
        let faintly = if g.items[i].curve.as_ref().is_some_and(|c| c.polar_area) { 0.2 } else { 0.4 };
        let (inner, outer, width) = (self.number(g, i, "fillOpacity", faintly), self.number(g, i, "lineOpacity", 1.0), self.number(g, i, "lineWidth", 2.5));
        let e = &g.items[i].json;
        // an area is always filled; a path only when that was switched on
        let path = g.items[i].curve.as_ref().is_some_and(|c| c.shape == crate::curves::Shape::Path);
        let (fill, lines, how) = (path && e["fill"] == true, e["lines"] != false, Dash::of(e));
        for d in all {
            let k = d.index as usize;
            let c = faint(color(k), inner.at(k));
            if !d.area.is_empty() && c[3] > 0.0 {
                for t in &d.area {
                    let from = sheet.vertices.len() as u32;
                    sheet.vertices.extend(t.iter().map(|p| plain(v.at(p[0], p[1]), c)));
                    sheet.indices.extend([from, from + 1, from + 2]);
                }
                sheet.end(Paint::Plain);
            }
            let pieces: Vec<Vec<[f32; 2]>> = d.lines.iter().map(|l| l.iter().map(|p| v.at(p[0], p[1])).collect()).collect();
            if fill {
                pieces.iter().for_each(|p| self.shape(p, sheet, c));
            }
            if lines {
                let (w, c) = (width.at(k) * self.scale, faint(color(k), outer.at(k)));
                match if d.open { Dash::Dashed } else { how } {
                    Dash::Solid => self.line(&pieces, false, w as f32, sheet, c),
                    how => pieces.into_iter().for_each(|p| self.dashed(p, how, w, sheet, c)),
                }
            }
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
                let (a, b) = (around(r), around(r / 2.0));
                self.shape(&b, sheet, [c[3]; 4]);
                // the ring, piece by piece
                let (n, m, from) = (a.len(), b.len(), sheet.vertices.len() as u32);
                sheet.vertices.extend((0..n).flat_map(|k| [plain(a[k], c), plain(b[k * m / n], c)]));
                sheet.indices.extend((0..n as u32).flat_map(|k| { let (p, q) = (from + 2 * k, from + 2 * ((k + 1) % n as u32)); [p, p + 1, q, q, p + 1, q + 1] }));
                sheet.end(Paint::Plain);
            }
            "SQUARE" => self.shape(&turn(&[(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)]), sheet, c),
            "DIAMOND" => self.shape(&turn(&[(0.0, -1.2), (-1.2, 0.0), (0.0, 1.2), (1.2, 0.0)]), sheet, c),
            "TRIANGLE" => self.shape(&turn(&[(0.0, -1.4), (-1.2124356, 0.7), (1.2124356, 0.7)]), sheet, c),
            "CROSS" | "PLUS" => {
                // two bars with round ends
                let d = if style == "CROSS" { 0.70710678f32 } else { 0.0 };
                let (long, w) = (r, r * 0.7);
                let (p, q) = if d > 0.0 { ((d, d), (d, -d)) } else { ((1.0, 0.0), (0.0, 1.0)) };
                let bar = |p: (f32, f32)| vec![[x - p.0 * long, y - p.1 * long], [x + p.0 * long, y + p.1 * long]];
                self.line(&[bar(p), bar(q)], false, w, sheet, c);
            }
            "STAR" => {
                let star: Vec<(f32, f32)> = (0..10).map(|k| { let (s, c) = (k as f32 * std::f32::consts::PI / 5.0).sin_cos(); let r = if k % 2 == 0 { 1.309 } else { 0.5 }; (s * r, -c * r) }).collect();
                self.shape(&turn(&star), sheet, c)
            }
            _ => self.shape(&around(r), sheet, c),
        }
    }

    /// cut a line into dashes or dots
    fn dashed(&mut self, line: Vec<[f32; 2]>, how: Dash, width: f64, sheet: &mut Sheet, color: [f32; 4]) {
        let width = width as f32;
        let (on, off, w) = match how {
            Dash::Dotted => (0.04 * width, 3.2 * width, 2.0 * width),
            _ => (4.4 * width, 2.8 * width, width),
        };
        if !(width > 0.05) {
            return;
        }
        let mut pieces: Vec<Vec<[f32; 2]>> = vec![];
        // `left`: until the pen changes between on and off
        let (mut pen, mut left) = (true, on);
        let Some(&first) = line.first() else { return };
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
        self.line(&pieces, false, w, sheet, color);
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
        let i = match self.known.iter().position(|k| k.0 == t) {
            Some(i) => i,
            None => {
                let Some((p, corner)) = self.words.picture(&t) else { return };
                let new = (t, corner, [p.width as f32, p.height as f32], 0);
                let i = match self.known.iter().position(|k| k.0.text.is_empty()) {
                    Some(i) => { self.known[i] = new; i }
                    None => { self.known.push(new); self.known.len() - 1 }
                };
                sheet.new_words.push((i, p));
                i
            }
        };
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
    fn paper(&mut self, g: &Graph, v: &View, sheet: &mut Sheet) {
        let on = |k: &str| g.graph[k] != false;
        let s = self.scale;
        let unit = v.unit / s;
        let (major, minor) = steps(unit);
        let (w, h) = (v.width as f32, v.height as f32);
        let (right, bottom) = (v.left + v.width / v.unit, v.top - v.height / v.unit);
        let mut bar = |x: f64, y: f64, w: f64, h: f64, a: f32| {
            let from = sheet.vertices.len() as u32;
            let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
            sheet.vertices.extend([[x, y], [x + w, y], [x + w, y + h], [x, y + h]].map(|p| plain(p, [0.0, 0.0, 0.0, a])));
            sheet.indices.extend([0, 1, 2, 0, 2, 3].map(|k| from + k));
        };
        // a line of one pixel of the graph, on whole pixels
        let whole = |p: f64| (p / s + 1e-6).floor() * s;
        let (axes, grid) = ([on("showYAxis"), on("showXAxis")], on("showGrid"));
        if grid && minor > 0.0 {
            for (step, a) in [(minor, 0.12), (major, 0.318)] {
                for (from, to, across) in [(v.left, right, true), (bottom, v.top, false)] {
                    for k in (from / step).ceil() as i64..=(to / step).floor() as i64 {
                        let at = k as f64 * step;
                        let coarse = (at / major - (at / major).round()).abs() < 1e-6;
                        if k == 0 || coarse != (step == major) {
                            continue;
                        }
                        if across { bar(whole((at - v.left) * v.unit), 0.0, s, h as f64, a) } else { bar(0.0, whole((v.top - at) * v.unit), w as f64, s, a) }
                    }
                }
            }
        }
        let (zx, zy) = (-v.left * v.unit, v.top * v.unit);
        if axes[0] {
            bar(zx - s, 0.0, 1.5 * s, h as f64, 0.9);
        }
        if axes[1] {
            bar(0.0, zy - s, w as f64, 1.5 * s, 0.9);
        }
        sheet.end(Paint::Plain);
        if major <= 0.0 {
            return;
        }
        let size = 14.0 * s as f32;
        let text = |t: String| Text { text: t, size, angle: 0.0, color: [0.0, 0.0, 0.0, 1.0], around: 3.0 * s as f32, part: [0; 2] };
        let edge = |p: f64, half: f64, to: f64| p.clamp(half + 3.0 * s, to - half - 3.0 * s);
        if axes[1] && on("xAxisNumbers") {
            let y = (zy + 15.808 * s).clamp(13.808 * s, v.height - 6.192 * s) as f32;
            for k in (v.left / major).ceil() as i64..=(right / major).floor() as i64 {
                let t = tick_text(k, major);
                let width = self.words.width(&t, size) as f64;
                // a minus sign hangs over; zero stands beside the axis
                let hang = if k < 0 { self.words.width("-", size) as f64 / 2.0 } else { 0.0 };
                let x = if k == 0 { if !axes[0] { continue } zx - width / 2.0 - 5.0 * s } else { edge(k as f64 * major * v.unit - v.left * v.unit - hang, width / 2.0, v.width) };
                self.write(sheet, text(t), (x - width / 2.0) as f32, y);
            }
        }
        if axes[0] && on("yAxisNumbers") {
            for k in (bottom / major).ceil() as i64..=(v.top / major).floor() as i64 {
                if k == 0 {
                    continue;
                }
                let t = tick_text(k, major);
                let width = self.words.width(&t, size) as f64;
                let x = (zx - width - 5.0 * s).clamp(3.0 * s, (v.width - width - 3.0 * s).max(3.0 * s));
                let y = ((v.top - k as f64 * major) * v.unit + 3.808 * s).clamp(13.808 * s, v.height - 6.192 * s);
                self.write(sheet, text(t), x as f32, y as f32);
            }
        }
    }

    /// labels lie on top of everything
    fn labels(&mut self, g: &mut Graph, v: &View, sheet: &mut Sheet) {
        let mut taken: Vec<[f64; 4]> = vec![];
        for i in 0..g.items.len() {
            let e = &g.items[i].json;
            if e["showLabel"] != true || g.items[i].kind == Kind::Image {
                continue;
            }
            let Some(What::Points(at)) = g.shown[i].as_ref().map(|s| &s.what) else { continue };
            let at = at.clone();
            let written = e["label"].as_str().unwrap_or("").to_string();
            let place = e["labelOrientation"].as_str().unwrap_or("default").to_string();
            let around = if e["suppressTextOutline"] == true { 0.0 } else { 3.0 * self.scale as f32 };
            let (size, angle) = (self.number(g, i, "labelSize", 1.0), self.number(g, i, "labelAngle", 0.0));
            let color = self.colors(g, i);
            let (dot, opacity) = (self.number(g, i, "pointSize", 8.0), self.number(g, i, "pointOpacity", 1.0));
            for (k, p) in at {
                let k = k as usize;
                let text = if written.is_empty() { format!("({}, {})", crate::print::shown(p[0]), crate::print::shown(p[1])) } else { g.label(&written, k) };
                // in pixels of the graph; the box is what a browser makes for a line of Arial
                let size = size.at(k) * 17.6;
                if !(size > 0.0) || text.trim().is_empty() {
                    continue;
                }
                let lines: Vec<&str> = text.split('\n').collect();
                let w = lines.iter().map(|l| self.words.width(l, size as f32)).fold(0.0, f32::max).ceil() as f64;
                let foot = (0.9053 * size).round();
                let one = (foot + (0.2119 * size).round() + 0.0327 * size).round();
                let h = one * lines.len() as f64;
                let r = if g.items[i].label_only { -3.0 } else { dot.at(k) / 2.0 };
                // the middle of the text from the point
                let (side, up, near) = (w / 2.0 + r + 6.0, h / 2.0 + r + 3.0, 0.75 * r + 2.0);
                let mut places = vec![(side, 0.0), (-side, 0.0), (0.0, -up), (0.0, up), (w / 2.0 + near, -h / 2.0 - near), (-w / 2.0 - near, -h / 2.0 - near), (w / 2.0 + near, h / 2.0 + near), (-w / 2.0 - near, h / 2.0 + near)];
                let turn = angle.at(k);
                let turn = if turn.is_finite() { turn } else { 0.0 };
                let (sin, cos) = turn.sin_cos();
                let [x, y] = v.at(p[0], p[1]).map(|x| x as f64 / self.scale);
                let box_at = |(dx, dy): (f64, f64)| {
                    let (mx, my) = (x + dx * cos + dy * sin, y - dx * sin + dy * cos);
                    let (bw, bh) = ((w * cos.abs() + h * sin.abs()) / 2.0, (w * sin.abs() + h * cos.abs()) / 2.0);
                    [mx - bw, my - bh, mx + bw, my + bh]
                };
                let only = match place.as_str() {
                    "center" => Some((0.0, 0.0)),
                    "right" => Some(places[0]),
                    "left" => Some(places[1]),
                    "above" => Some(places[2]),
                    "below" => Some(places[3]),
                    "above_right" => Some(places[4]),
                    "above_left" => Some(places[5]),
                    "below_right" => Some(places[6]),
                    "below_left" => Some(places[7]),
                    // the label of a hidden point stands in its place
                    _ if g.items[i].label_only => Some((0.0, 0.0)),
                    _ => None,
                };
                let (dx, dy) = only.unwrap_or_else(|| {
                    // Desmos looks for a free place in a way of its own; here it is the first one that is free
                    let free = |b: [f64; 4]| b[0] >= 0.0 && b[1] >= 0.0 && b[2] <= v.width / self.scale && b[3] <= v.height / self.scale && !taken.iter().any(|t| b[0] < t[2] && t[0] < b[2] && b[1] < t[3] && t[1] < b[3]);
                    let at = places.iter().position(|&p| free(box_at(p))).unwrap_or(0);
                    places.swap_remove(at)
                });
                taken.push(box_at((dx, dy)));
                for (n, l) in lines.iter().enumerate() {
                    let (tx, ty) = (dx - w / 2.0, dy - h / 2.0 + one * n as f64 + foot);
                    let c = faint(color(k), opacity.at(k));
                    let t = Text { text: l.to_string(), size: (size * self.scale) as f32, angle: turn as f32, color: if c[3] > 0.0 { [c[0] / c[3], c[1] / c[3], c[2] / c[3], c[3]] } else { c }, around, part: [0; 2] };
                    self.write(sheet, t, ((x + tx * cos + ty * sin) * self.scale) as f32, ((y - tx * sin + ty * cos) * self.scale) as f32);
                }
            }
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

/// how far apart the strong and the faint lines of the graph paper are
fn steps(unit: f64) -> (f64, f64) {
    if !(unit.is_finite() && unit > 0.0) {
        return (0.0, 0.0);
    }
    let least = 80.0 / unit;
    let ten = 10f64.powf(least.log10().floor());
    for (k, parts) in [(1.0, 5.0), (2.0, 4.0), (5.0, 5.0), (10.0, 5.0)] {
        if k * ten >= least * (1.0 - 1e-9) {
            return (k * ten, k * ten / parts);
        }
    }
    (10.0 * ten, 2.0 * ten)
}
fn tick_text(k: i64, step: f64) -> String {
    if k != 0 && !(1e-6..1e7).contains(&(k as f64 * step).abs()) {
        return crate::print::shown(k as f64 * step).replace(" * ", "\u{d7}");
    }
    let places = (-step.log10().floor()).max(0.0) as usize;
    let t = format!("{:.places$}", k as f64 * step);
    if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }
}
