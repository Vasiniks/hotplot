//! Formulas set as the list of Desmos sets them. Desmos lets a browser do it: boxes in boxes that stand on lines, with sizes in parts of the letters' size.
//! This does the same sums in the browser's own unit, 1/64 of a pixel, so that everything comes out at the same place.
use crate::formula::{self, letters_only, look, names_in, shown, Kind, Look, Name, Node, Row, Side};
use crate::glyphs::{kern, wide, Face, Glyphs, Ink, Mark, Shape};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// how high letters are in the list
pub const SIZE: f32 = 20.24;
/// how much of a formula fades out where it goes on beyond the edge
pub const FADE: f32 = 7.0;
/// `m_{oney}` is shown as money (`--names joined`)
pub static JOINED: AtomicBool = AtomicBool::new(false);
thread_local! {
    /// numbers and signs in the letters of the window, as at the ends of a slider
    pub static PLAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Pixels of the screen for one of ours, while the list is set: a browser makes how far letters go up and down whole pixels of the screen, and lines too
    pub static SCREEN: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}
/// as long as it is there everything is set for a screen with so many pixels for one of ours
pub struct Screen;
impl Screen {
    pub fn new(s: f32) -> Screen {
        SCREEN.set(s);
        Screen
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        SCREEN.set(1.0);
    }
}
/// a length as a browser counts it: in 64ths of a pixel of the screen, the rest is cut off
pub fn cut(v: f32) -> f32 {
    let s = SCREEN.get() * 64.0;
    (v * s + 0.01).floor() / s
}
/// how wide a line of so many pixels is: whole pixels of the screen, never more than asked for
pub fn line(w: f32) -> f32 {
    let s = SCREEN.get();
    (w * s).floor().max(1.0) / s
}
pub fn thin() -> f32 {
    line(1.0)
}

type U = i32;
fn em(k: f32, size: f32) -> U {
    (k * size * 64.0) as U
}
const PX: U = 64;
fn px(u: U) -> f32 {
    u as f32 / 64.0
}

/// Something set. Its own zero is the left end of the line it stands on.
#[derive(Clone, Default, Debug)]
pub struct Span {
    /// from the zero of what it is in
    pub x: U,
    pub y: U,
    /// how far the next one stands
    pub wide: U,
    /// how much room it needs above and below its line
    up: U,
    down: U,
    /// the box it covers: left, top, right, bottom
    pub area: [U; 4],
    pub size: f32,
    /// an empty place that is shown grey
    pub slot: bool,
    ink: Vec<Drawn>,
    /// of a row: its nodes. Of a node: its rows, in the order of `Node::parts`
    pub inside: Vec<Span>,
}
#[derive(Clone, Copy, Debug)]
struct Drawn {
    x: U,
    y: U,
    what: What,
    faint: f32,
}
#[derive(Clone, Copy, Debug)]
enum What {
    Letter(Face, char, f32),
    Stretched(Shape, U, U),
    /// a letter so many times as wide
    Wide(char, f32, f32),
    /// a line, one pixel high
    Bar(U),
    /// the square of an object of Desmos Geometry
    Token(u32),
}

/// how far a font goes up and down, and what a line of it takes
fn font(times: bool, high: f32, size: f32) -> (U, U, U, U) {
    let (a, d) = if times { (0.89111, 0.21631) } else if PLAIN.get() { (0.90527, 0.21191) } else { (0.78418, 0.21582) };
    let s = SCREEN.get();
    let size = size * s;
    let (a, d) = ((a * size).round() as U * PX, (d * size).round() as U * PX);
    let line = (high * size * 64.0).round() as U;
    let up = a + ((line - a - d) / 2).div_euclid(PX) * PX;
    let up = if (line - a - d) < 0 { a + (line - a - d).div_euclid(2 * PX) * PX } else { up };
    let ours = |u: U| if s == 1.0 { u } else { (u as f32 / s).round() as U };
    (ours(a), ours(d), ours(up), ours(line) - ours(up))
}

/// How wide a letter of this width is at a size: the browser cuts the size to hundredths before.
fn room(wide: f32, size: f32) -> U {
    (wide * (size * 100.0 + 0.01).floor() * 0.64).ceil() as U
}

#[derive(Clone, Copy)]
struct At {
    size: f32,
    /// in an index or a power everything is closer together
    small: bool,
    /// letters of a style of their own
    face: Option<Face>,
    /// in an index: no functions' names
    letters: bool,
    /// somewhere in a sum or a product
    summed: bool,
    /// what is narrower than its place stands in the middle of it
    centred: bool,
}

struct Setter<'a> {
    names: &'a [String],
}

/// what stands beside a sign, and what it has to do with it
#[derive(Clone, Copy, PartialEq)]
enum Beside {
    Nothing,
    Value,
    /// a sign with room around it
    Between,
    /// a sign without
    Sign,
    Big,
}

impl Setter<'_> {
    /// a letter with room before and behind it
    fn letter(&self, face: Face, c: char, size: f32, line: f32, before: U, behind: U) -> Span {
        let times = matches!(face, Face::Slanted | Face::Upright);
        let mut w = room(wide(face, c), size);
        let (a, d, up, down) = font(times, line, size);
        let mut face = face;
        if face == Face::Maths && PLAIN.get() {
            face = Face::Plain;
            w = room(wide(face, c), size);
        }
        Span { wide: before + w + behind, up, down, area: [0, -a, before + w + behind, d], size, ink: vec![Drawn { x: before, y: 0, what: What::Letter(face, c, size), faint: 1.0 }], ..Default::default() }
    }

    fn row(&self, row: &[Node], at: At) -> Span {
        let (a, d, up, down) = font(false, 1.0, at.size);
        let mut out = Span { up, down, size: at.size, ..Default::default() };
        let names = if at.face.is_some() || at.letters { vec![] } else { names_in(row, self.names) };
        let digits = groups(row);
        let kinds = signs(row, &names);
        // whether what stands at a place keeps away from the end of a name before it
        let at = At { letters: false, ..at };
        let after = |k: usize, m: &Name| k < row.len() && match &row[k].kind {
            Kind::Brackets { .. } => m.infix,
            Kind::Scripts { .. } => false,
            _ => !matches!(kinds[k], Beside::Between | Beside::Big) && digits[k] != Some(DOTS.0),
        };
        let mut next = 0;
        // the last letter, for how close the next one comes
        let mut last: Option<(Face, char)> = None;
        for (k, n) in row.iter().enumerate() {
            while names.get(next).is_some_and(|n| n.to <= k) {
                next += 1;
            }
            let name = names.get(next).filter(|n| n.from <= k).copied();
            let mut s = match n.kind {
                Kind::Char(c) => match name {
                    Some(m) => {
                        let first = k == m.from && k > 0 && !(matches!(kinds[k - 1], Beside::Between | Beside::Big) || row[k - 1].sign() == Some('.'));
                        let last = k + 1 == m.to && after(m.to, &m);
                        let apart = |yes| if yes { em(0.2, at.size) } else { 0 };
                        self.letter(Face::Maths, c, at.size, 0.9, apart(first), apart(last))
                    }
                    None => self.char(c, at, digits[k], kinds[k]),
                },
                Kind::Scripts { .. } if k > 0 && grows(&row[k - 1]) => self.beside(n, at, &out.inside[k - 1]),
                _ => self.node(n, at, names.iter().any(|m| m.to == k && after(k + 1, m)), letters_only(row, &names, k), k + 1 == row.len()),
            };
            let this = match s.ink[..] {
                [Drawn { x: 0, what: What::Letter(f, c, _), .. }] if s.inside.is_empty() => Some((f, c)),
                _ => None,
            };
            if let (Some(a), Some(b)) = (last, this) {
                let near = if a.0 == b.0 { kern(a.0, a.1, b.1) } else { 0.0 };
                if near != 0.0 {
                    let l = out.inside.last_mut().unwrap();
                    let w = room(wide(a.0, a.1) + near, at.size);
                    out.wide += w - l.wide;
                    l.wide = w;
                    l.area[2] = w;
                }
            }
            last = this.filter(|t| s.wide <= room(wide(t.0, t.1), at.size));
            s.x = out.wide;
            out.wide += s.wide;
            out.up = out.up.max(s.up);
            out.down = out.down.max(s.down);
            out.inside.push(s);
        }
        if row.is_empty() {
            out.wide = room(wide(Face::Upright, 'c'), at.size);
        }
        out.area = [0, -a, out.wide, d];
        out
    }

    fn char(&self, c: char, at: At, apart: Option<(f32, f32)>, kind: Beside) -> Span {
        let size = at.size;
        if let Some((l, r)) = apart {
            let mut s = self.letter(Face::Maths, c, size, 1.0, em(l, size), em(r, size));
            s.area = [em(l, size), -s.up, s.wide - em(r, size), s.down];
            return s;
        }
        let show = shown(c);
        if let Some(face) = at.face.filter(|_| c.is_alphabetic() || c == ' ') {
            return self.letter(face, show, size, 0.9, 0, 0);
        }
        match look(c) {
            Look::Letter if c == 'f' => {
                let mut s = self.letter(Face::Slanted, c, size, 0.9, em(0.1, size), em(0.2, size));
                (s.area[0], s.area[2]) = (em(0.1, size), s.wide - em(0.2, size));
                s
            }
            Look::Letter => self.letter(Face::Slanted, show, size, 0.9, 0, 0),
            Look::Upright => self.letter(Face::Upright, show, size, 0.9, 0, 0),
            _ if kind == Beside::Between => {
                let apart = em(if at.small { 0.1 } else { 0.2 }, size);
                let mut s = self.letter(Face::Maths, show, size, 1.0, apart, apart);
                (s.area[1], s.area[3]) = (-s.up, s.down);
                s
            }
            _ => self.letter(Face::Maths, show, size, 1.0, 0, 0),
        }
    }

    /// a row as a block of its own: its line, and its foot at y = 0
    fn part(&self, row: &Row, at: At) -> Span {
        let mut s = self.row(row, at);
        s.slot = row.is_empty();
        s.area = [0, -s.up, s.wide, s.down];
        s
    }

    fn node(&self, n: &Node, at: At, behind_name: bool, letters: bool, last: bool) -> Span {
        let size = at.size;
        let mut out = Span { size, ..Default::default() };
        // the line's own room, which every box stands on
        let strut = |size: f32| { let f = font(false, 1.0, size); (f.2, f.3) };
        match &n.kind {
            Kind::Char(_) => unreachable!(),
            Kind::PercentOf => {
                let mut x = 0.0;
                let (a, d, up, down) = font(false, 0.9, size);
                // the blank behind it falls away at the end
                for c in if last { "% of" } else { "% of " }.chars() {
                    out.ink.push(Drawn { x: (x * 64.0) as U, y: 0, what: What::Letter(Face::Upright, c, size), faint: 1.0 });
                    x += wide(Face::Upright, c) * size;
                }
                (out.wide, out.up, out.down) = (room(x / size, size), up, down);
                out.area = [0, -a, out.wide, d];
            }
            Kind::Token(t) => {
                // it stands in the middle of a line, with room for itself above and below
                let (up, down) = strut(size);
                let top = -up + (((up + down) as f32 / 64.0 - 26.0) / 2.0 * 64.0).round() as U;
                out.ink.push(Drawn { x: 3 * PX, y: top, what: What::Token(*t), faint: 1.0 });
                (out.wide, out.up, out.down) = (31 * PX, up.max(-top), down.max(top + 28 * PX));
                out.area = [0, -up, out.wide, down];
            }
            Kind::Frac => {
                let small = size * if at.small { 0.7 } else { 0.9 };
                let inner = At { size: small, centred: true, ..at };
                let (mut up, mut down) = (self.part(&n.parts[0], inner), self.part(&n.parts[1], inner));
                let (edge, side, more) = (em(0.2, small), em(0.1, small), em(0.1, small));
                let w = (up.wide + 2 * side).max(down.wide + 2 * side);
                let (line, _) = strut(small);
                // the foot of the box is the foot of a line right under the upper part
                let foot = up.up + up.down + line;
                let thin = (thin() * 64.0).round() as U;
                let low = em(0.4, small);
                let top = low - foot;
                let bar = top + up.up + up.down;
                (up.x, up.y) = (edge + side + (w - 2 * side - up.wide) / 2, top + up.up);
                (down.x, down.y) = (edge + side + (w - 2 * side - down.wide) / 2, bar + thin + more + down.up);
                let high = up.up + up.down + (thin + 2 * more + down.up + down.down).max(small as U);
                up.area = [edge - up.x, top - up.y, edge + w - up.x, bar - up.y];
                down.area = [edge - down.x, bar - down.y, edge + w - down.x, top + high - down.y];
                out.ink.push(Drawn { x: edge, y: bar, what: What::Bar(w), faint: 1.0 });
                (out.wide, out.up, out.down) = (w + 2 * edge, -top, top + high);
                out.area = [0, top, out.wide, top + high];
                out.inside = vec![up, down];
            }
            Kind::Binom => {
                let at = At { centred: true, ..at };
                let (mut up, mut down) = (self.part(&n.parts[0], at), self.part(&n.parts[1], at));
                let (wide, high) = (up.wide.max(down.wide), up.up + up.down + down.up + down.down);
                let top = -(high / 2 + middle(size));
                let (s_up, s_down) = strut(size);
                let (w, more) = (em(0.55, size), em(0.1, size));
                (up.x, up.y) = (w + (wide - up.wide) / 2, top + up.up);
                (down.x, down.y) = (w + (wide - down.wide) / 2, top + up.up + up.down + down.up);
                (out.up, out.down) = (s_up.max(-top) + more, s_down.max(top + high) + more);
                out.wide = wide + 2 * w;
                out.area = [0, -out.up, out.wide, out.down];
                for (x, shape) in [(0, Shape::RoundL), (w + wide, Shape::RoundR)] {
                    out.ink.push(Drawn { x, y: -out.up, what: What::Stretched(shape, w, out.up + out.down - 2 * PX), faint: 1.0 });
                }
                out.inside = vec![up, down];
            }
            Kind::Scripts { sub, sup } => {
                let small = size * 0.9;
                let (foot_up, foot_down) = strut(small);
                let gap = em(0.2, small);
                let after = if behind_name { em(0.2, small) } else { 0 };
                if !sub {
                    let mut p = self.part(&n.parts[0], At { size: small, small: true, centred: false, ..at });
                    let d = font(false, 1.0, small).1;
                    let foot = -em(0.5, small);
                    p.y = foot + d - p.down;
                    let up = (p.up - (p.y - foot)).max(foot_up);
                    let down = d.max(foot_down);
                    out.wide = p.wide + after;
                    (out.up, out.down) = (up - foot, foot + down - gap);
                    out.area = [0, foot - up, out.wide, foot + down];
                    out.inside = vec![p];
                } else {
                    let mut below = self.part(&n.parts[0], At { size: small * 0.8, small: true, centred: false, letters, ..at });
                    let above = sup.then(|| self.part(&n.parts[1], At { size: small, small: true, centred: false, ..at }));
                    let high = above.as_ref().map_or(0, |a| a.up + a.down);
                    let foot = em(0.5, small);
                    let top = foot - foot_up - high;
                    below.y = top + high + below.up;
                    out.wide = below.wide.max(above.as_ref().map_or(0, |a| a.wide)) + after;
                    let bottom = top + high + (foot_up + foot_down).max(below.up + below.down);
                    (out.up, out.down) = (-top, bottom - gap);
                    out.area = [0, top, out.wide, bottom];
                    out.inside = vec![below];
                    if let Some(mut a) = above {
                        a.y = top + a.up;
                        a.area[2] = out.wide - after;
                        out.inside.push(a);
                    }
                }
            }
            Kind::Root | Kind::NthRoot => {
                let mut x = 0;
                if n.kind == Kind::NthRoot {
                    let small = size * 0.8;
                    let mut which = self.part(&n.parts[0], At { size: small, ..at });
                    let w = which.wide.max(em(0.5, small));
                    (which.x, which.y) = (em(0.2, small), -em(0.8, small));
                    if at.centred {
                        let by = (w - which.wide) / 2;
                        which.x += by;
                        which.area = [-by, which.area[1], w - by, which.area[3]];
                    } else {
                        which.area[2] = w;
                    }
                    x = em(0.2, small) + w + em(-0.6, small);
                    (out.up, out.down) = (which.up - which.y, which.down + which.y);
                    out.inside.push(which);
                }
                let mut p = self.part(n.parts.last().unwrap(), at);
                let (l, r) = (em(0.15, size), em(0.2, size));
                let stem = x + em(0.9, size);
                p.x = stem + l;
                let w = p.wide + l + r;
                p.area = [-l, -p.up - 2 * PX, p.wide + r, p.down];
                let (up, down) = (p.up + 3 * PX, p.down);
                let end = stem + w + em(0.1, size);
                let (left, high) = (x, up + down - PX - em(0.15, size));
                out.ink.push(Drawn { x: left, y: PX - up, what: What::Stretched(Shape::Root, em(0.95, size), high), faint: 1.0 });
                out.ink.push(Drawn { x: stem, y: PX - up, what: What::Bar(w), faint: 1.0 });
                out.area = [left, -up, end, down];
                (out.wide, out.up, out.down) = (end, out.up.max(up), out.down.max(down));
                out.inside.push(p);
            }
            Kind::Big('∫') => {
                let sign = 2.0 * size;
                let (_, _, up, down) = font(false, 1.0, sign);
                let full = room(wide(Face::Maths, '∫'), sign);
                let small = size * 0.8;
                let inner = At { size: small, small: true, centred: false, ..at };
                let (mut from, mut to) = (self.part(&n.parts[0], inner), self.part(&n.parts[1], inner));
                let (s_up, s_down) = strut(small);
                let raised = em(1.3, small);
                let to_up = (to.up + raised).max(s_up);
                let to_high = to_up + (to.down - raised).max(s_down);
                let foot = em(1.1, small);
                let top = foot - s_up - to_high;
                let back = em(-0.35, small);
                let bottom = top + to_high + (s_up + s_down).max(from.up + from.down);
                let w = to.wide.max(from.wide + back) + em(0.2, small);
                // the sign's foot, and where it and its limits begin
                let (mut low, mut signs, mut limits) = (em(0.16, sign), 0, full);
                (out.up, out.down) = ((up - low).max(-top), (down + low).max(bottom - em(0.2, small)));
                out.wide = full + w;
                if at.summed {
                    // in a sum the limits stand on a line of their own below the sign
                    out.wide = full.max(w);
                    (signs, limits) = if at.centred { ((out.wide - full) / 2, (out.wide - w) / 2) } else { (0, 0) };
                    let line = strut(size);
                    (out.up, out.down) = (line.0.max(-top), line.1.max(bottom - em(0.2, small)));
                    low = -out.up - down;
                    out.up += up + down;
                }
                (to.x, to.y) = (limits, top + to_up - raised);
                (from.x, from.y) = (limits + back, top + to_high + from.up);
                let thin = (0.7 * full as f32).round() as U;
                let about = if at.summed { out.wide / 2 } else { full / 2 };
                let left = about + ((signs - about) as f32 * 0.7).round() as U;
                out.ink.push(Drawn { x: left, y: low, what: What::Stretched(Shape::Integral, thin, (sign * 64.0) as U), faint: 1.0 });
                out.area = [0, -out.up, out.wide, out.down];
                // an empty upper place is only as high as a letter
                let f = font(false, 1.0, small);
                (to.area[1], to.area[3]) = (-f.0, f.1);
                out.inside = vec![from, to];
            }
            Kind::Big(c) => {
                let sign = 2.0 * size;
                let (_, _, up, down) = font(false, 1.0, sign);
                let edge = em(0.2, size);
                let w = room(wide(Face::Maths, *c), sign);
                let inner = At { size: size * 0.8, summed: true, centred: true, ..at };
                let (mut from, mut to) = (self.part(&n.parts[0], inner), self.part(&n.parts[1], inner));
                let all = w.max(from.wide).max(to.wide);
                let low = em(0.2, size);
                (from.x, to.x) = (edge + (all - from.wide) / 2, edge + (all - to.wide) / 2);
                (from.y, to.y) = (low + down + from.up, low - up - to.down);
                out.ink.push(Drawn { x: edge + (all - w) / 2, y: low, what: What::Letter(Face::Maths, *c, sign), faint: 1.0 });
                out.wide = all + 2 * edge;
                (out.up, out.down) = (up - low + to.up + to.down + edge, low + down + from.up + from.down + edge);
                out.area = [0, -out.up, out.wide, out.down];
                let f = font(false, 1.0, inner.size);
                (from.area[1], from.area[3], to.area[1], to.area[3]) = (-f.0, f.1, -f.0, f.1);
                out.inside = vec![from, to];
            }
            Kind::Brackets { left, right, ghost } => {
                let p = self.part(&n.parts[0], at);
                self.bracket(&mut out, p, *left, *right, *ghost);
                out.inside[0].slot &= !matches!(left, '(' | '[');
            }
            Kind::Matrix { columns } => self.matrix(&mut out, n, *columns, at),
            Kind::Style(name) => self.style(&mut out, &n.parts[0], name, at),
            Kind::Word => self.style(&mut out, &n.parts[0], "", At { face: Some(Face::Slanted), ..at }),
        }
        out
    }

    /// an index or a power at the corners of something high
    fn beside(&self, n: &Node, at: At, base: &Span) -> Span {
        let small = at.size * 0.9;
        let Kind::Scripts { sub, sup } = n.kind else { unreachable!() };
        let (_, _, s_up, s_down) = font(false, 1.0, at.size);
        let (b_up, b_down) = (base.up.max(s_up), base.down.max(s_down));
        let mut out = Span { size: at.size, up: b_up, down: b_down, ..Default::default() };
        if sub {
            let size = small * 0.8;
            let mut p = self.part(&n.parts[0], At { size, small: true, centred: false, letters: true, ..at });
            p.y = b_down - em(0.6, size) + p.up;
            out.down = b_down.max(p.y + p.down);
            out.inside.push(p);
        }
        if sup {
            let mut p = self.part(n.parts.last().unwrap(), At { size: small, small: true, centred: false, ..at });
            p.y = -b_up + em(0.6, small) - p.down;
            out.up = b_up.max(p.up - p.y);
            out.inside.push(p);
        }
        out.wide = out.inside.iter().map(|p| p.wide).max().unwrap_or(0);
        for p in &mut out.inside {
            p.area[2] = out.wide;
        }
        out.area = [0, -out.up, out.wide, out.down];
        out
    }

    fn bracket(&self, out: &mut Span, mut p: Span, left: char, right: char, ghost: Option<Side>) {
        let size = out.size;
        let more = em(0.1, size);
        let w = |c: char| em(match c { '{' | '}' => 0.7, '|' => 0.4, _ => 0.55 }, size);
        p.x = w(left);
        (out.up, out.down) = (p.up + more, p.down + more);
        out.wide = p.x + p.wide + w(right);
        out.area = [0, -out.up, out.wide, out.down];
        let high = out.up + out.down - 2 * PX;
        for (c, x, side) in [(left, 0, Side::Left), (right, p.x + p.wide, Side::Right)] {
            out.ink.push(Drawn { x, y: -out.up, what: What::Stretched(Shape::of(c, side == Side::Left), w(c), high), faint: if ghost == Some(side) { 0.2 } else { 1.0 } });
        }
        out.inside.push(p);
    }

    fn matrix(&self, out: &mut Span, n: &Node, columns: usize, at: At) {
        let size = at.size * 0.85;
        let mut cells: Vec<Span> = n.parts.iter().map(|p| self.part(p, At { size, centred: true, ..at })).collect();
        // an empty cell shows a 0
        for c in cells.iter_mut().filter(|c| c.slot) {
            let mut zero = self.letter(Face::Maths, '0', size, 1.0, 0, 0);
            zero.ink[0].faint = 0.47 * 0.8;
            c.ink = zero.ink;
            (c.wide, c.slot) = (zero.wide, false);
        }
        let (side, least, apart) = (em(0.1, size), em(1.0, size), em(0.15, size));
        let (above, under) = (em(0.25, size), em(0.1, size) + 2 * PX);
        let wide = |c: &Span| (c.wide + 2 * side).max(least);
        let columns_wide: Vec<U> = (0..columns).map(|k| cells.iter().skip(k).step_by(columns).map(wide).max().unwrap_or(0)).collect();
        let (edge, top) = (em(0.5, size), em(0.2, size));
        let mut y = top;
        for r in cells.chunks_mut(columns) {
            let up = r.iter().map(|c| c.up).max().unwrap_or(0) + above;
            let down = r.iter().map(|c| c.down).max().unwrap_or(0) + under;
            let mut x = edge;
            for (c, w) in r.iter_mut().zip(&columns_wide) {
                let own = wide(c);
                let from = x + apart + (w - own) / 2;
                (c.x, c.y) = (from + side + (own - 2 * side - c.wide) / 2, y + up);
                c.area = [from - c.x, -c.up - above, from + own - c.x, c.down + under];
                x += w + 2 * apart;
            }
            y += up + down;
        }
        let high = y + top;
        out.wide = columns_wide.iter().map(|w| w + 2 * apart).sum::<U>() + 2 * edge;
        // its middle stands on the middle of a small letter
        let up = high / 2 + middle(at.size);
        for c in &mut cells {
            c.y -= up;
        }
        (out.up, out.down) = (up, high - up);
        out.area = [0, -up, out.wide, high - up];
        let w = em(0.55, at.size);
        for (x, left) in [(0, true), (out.wide - w, false)] {
            out.ink.push(Drawn { x, y: -up, what: What::Stretched(if left { Shape::WallL } else { Shape::WallR }, w, high - 2 * PX), faint: 1.0 });
        }
        out.inside = cells;
    }

    fn style(&self, out: &mut Span, row: &Row, name: &str, at: At) {
        let face = match name { "mathrm" | "mathbf" | "text" => Some(Face::Upright), "mathit" => Some(Face::Slanted), _ => at.face };
        let mut p = self.part(row, At { face, ..at });
        let size = at.size;
        let mut ink = vec![];
        (out.up, out.down, out.wide) = (p.up, p.down, p.wide);
        match name {
            "mathrm" | "mathbf" | "mathit" => {
                // a line of Times as it is
                let (a, d) = ((0.89111 * size).round() as U * PX, (0.21631 * size).round() as U * PX);
                (out.up, out.down) = (p.up.max(a), p.down.max(d + (0.0425 * size).round() as U * PX));
            }
            "overline" => { out.up += 2 * PX; ink.push((0, -p.up - PX, What::Bar(p.wide))); }
            "underline" => { out.down += 2 * PX; ink.push((0, p.down, What::Bar(p.wide))); }
            "hat" | "vec" | "dot" | "tilde" => {
                let c = match name { "hat" => '^', "vec" => '→', "dot" => '˙', _ => '~' };
                let w = room(wide(Face::Maths, c), size);
                out.wide = p.wide.max(w);
                // how high the sign's own line is, and where its foot is in it
                let (high, foot) = match name {
                    "hat" => { let f = font(false, 0.95, size); (f.2 + f.3 - em(0.7, size), f.2) }
                    "dot" => (em(0.3, size), font(false, 1.0, size).2),
                    _ => { let f = font(false, 0.4, size); (f.2 + f.3, f.2) }
                };
                out.up += high;
                if name == "hat" {
                    ink.push((-out.wide / 4, -out.up + foot, What::Wide(c, size, 1.5)));
                } else {
                    p.x = (out.wide - p.wide) / 2;
                    ink.push(((out.wide - w) / 2, -out.up + foot, What::Letter(Face::Maths, c, size)));
                }
            }
            "overarc" => {
                out.up += 2 * PX + em(0.15, size);
                ink.push((0, -out.up + PX, What::Stretched(Shape::Arc, p.wide, em(0.3, size))));
            }
            "" | "text" => {}
            _ => {
                out.up += 2 * PX + em(0.2, size);
                out.wide = p.wide.max(em(0.5, size));
                p.x = (out.wide - p.wide) / 2;
                ink.push((0, -out.up + PX, What::Bar(out.wide)));
                let head = size / 2.0;
                let w = head as U * PX + ((head.fract()) * 64.0).ceil() as U;
                let y = -out.up + 2 * PX - em(0.48, head);
                if name != "overrightarrow" {
                    ink.push((-em(0.1, head), y, What::Stretched(Shape::ArrowL, w, w)));
                }
                if name != "overleftarrow" {
                    ink.push((out.wide + em(0.1, head) - w, y, What::Stretched(Shape::ArrowR, w, w)));
                }
            }
        }
        out.ink = ink.into_iter().map(|(x, y, what)| Drawn { x, y, what, faint: 1.0 }).collect();
        out.area = [0, -out.up, out.wide, out.down];
        out.inside.push(p);
    }
}
/// half as high as a small letter
fn middle(size: f32) -> U {
    (0.5 * size * 64.0).round() as U / 2
}
/// an index or a power behind it stands at its corner, however high it is
fn grows(n: &Node) -> bool {
    !matches!(n.kind, Kind::Char(_) | Kind::Scripts { .. } | Kind::Big(_) | Kind::PercentOf | Kind::Word | Kind::Token(_))
}

/// What each sign of a row is beside the others: whether + and - stand between two values
fn signs(row: &[Node], names: &[Name]) -> Vec<Beside> {
    let mut out: Vec<Beside> = Vec::with_capacity(row.len());
    let mut next = 0;
    for (k, n) in row.iter().enumerate() {
        while names.get(next).is_some_and(|n| n.to <= k) {
            next += 1;
        }
        out.push(match n.kind {
            Kind::Big(_) => Beside::Big,
            Kind::Char(c) => match look(c) {
                _ if names.get(next).is_some_and(|n| n.from <= k) => if names[next].infix || names[next].prefix { Beside::Sign } else { Beside::Value },
                Look::Between => Beside::Between,
                Look::Maybe => if k > 0 && out[k - 1] == Beside::Value { Beside::Between } else { Beside::Sign },
                _ if matches!(c, '(' | '[' | ',' | ':' | ';' | ' ') => Beside::Sign,
                _ => Beside::Value,
            },
            _ => Beside::Value,
        });
    }
    let _ = Beside::Nothing;
    out
}

/// around the first and the last of three dots
const DOTS: ((f32, f32), (f32, f32)) = ((0.14, 0.009), (0.009, 0.14));
/// Room around digits and dots: long numbers stand in groups of three, `...` apart. None: it isn't one
fn groups(row: &[Node]) -> Vec<Option<(f32, f32)>> {
    let mut out = vec![None; row.len()];
    let is = |k: usize, f: fn(char) -> bool| row.get(k).and_then(|n| n.sign()).is_some_and(f);
    let mut k = 0;
    let mut fraction = false;
    while k < row.len() {
        let from = k;
        if is(k, |c| c == '.') {
            while is(k, |c| c == '.') {
                out[k] = Some((0.009, 0.009));
                k += 1;
            }
            fraction = (k - from) % 3 != 0;
            if !fraction {
                for j in (from..k).step_by(3) {
                    out[j] = Some(DOTS.0);
                    out[j + 2] = Some(DOTS.1);
                }
            }
        } else if is(k, |c| c.is_ascii_digit()) {
            while is(k, |c| c.is_ascii_digit()) {
                out[k] = Some((0.009, 0.009));
                k += 1;
            }
            let n = k - from;
            if n > 3 && !fraction {
                for (j, o) in out[from..k].iter_mut().enumerate() {
                    *o = Some(if j == 0 { (if n % 3 == 0 { 0.036 } else { 0.0 }, -0.01) } else if (n - j) % 3 == 0 { (0.11, -0.01) } else { (-0.01, -0.01) });
                }
            }
            fraction = false;
        } else {
            fraction = false;
            k += 1;
        }
    }
    out
}

/// A formula set, with every row's place. `names`: functions besides Desmos's own.
pub fn span(row: &[Node], size: f32, names: &[String]) -> Span {
    let mut s = Setter { names }.row(row, At { size, small: false, face: None, letters: false, summed: false, centred: false });
    // 2 pixels around it
    (s.x, s.y) = (2 * PX, 2 * PX + s.up);
    s
}
impl Span {
    /// the whole field's height and width
    pub fn high(&self) -> f32 {
        px(self.up + self.down + 4 * PX)
    }
    pub fn whole(&self) -> f32 {
        px(self.wide + 4 * PX)
    }
    pub fn foot(&self) -> f32 {
        px(self.y)
    }
    /// the middle of a letter, without the room beside it
    pub fn middle(&self) -> i32 {
        match self.ink[..] {
            [Drawn { x, what: What::Letter(face, c, size), .. }] => x + (wide(face, c) * size * 32.0) as i32,
            _ => self.wide / 2,
        }
    }
    /// how far the line of a row goes up from its foot, and how high it is: the cursor's place
    pub fn line(&self) -> (i32, i32) {
        let (_, _, up, down) = font(false, 1.0, self.size);
        (up, up + down)
    }
    /// this and everything inside, each with the place of its zero
    pub fn walk(&self, x: U, y: U, each: &mut dyn FnMut(&Span, U, U)) {
        let (x, y) = (x + self.x, y + self.y);
        each(self, x, y);
        for s in &self.inside {
            s.walk(x, y, each);
        }
    }
    pub fn marks(&self, color: [f32; 4]) -> Vec<Mark> {
        let mut out = vec![];
        self.walk(0, 0, &mut |s, x, y| {
            if s.slot {
                let [l, t, r, b] = s.area;
                out.push(Mark { x: px(x + l), y: px(y + t), ink: Ink::Box { w: px(r - l), h: px(b - t) }, color: [color[0], color[1], color[2], color[3] * 0.2] });
            }
            for d in &s.ink {
                let ink = match d.what {
                    What::Letter(face, c, size) => Ink::Letter { face, c, size, tall: 1.0 },
                    What::Stretched(shape, w, h) => Ink::Stretched { shape, w: px(w), h: px(h) },
                    What::Bar(w) => Ink::Box { w: px(w), h: 1.0 },
                    What::Token(t) => {
                        crate::tokens::known(t).marks(px(x + d.x), px(y + d.y), color[3], &mut |x, y, ink, color| out.push(Mark { x, y, ink, color }));
                        continue;
                    }
                    What::Wide(c, size, by) => Ink::Letter { face: Face::Maths, c, size: size * by, tall: 1.0 / by },
                };
                out.push(Mark { x: px(x + d.x), y: px(y + d.y), ink, color: [color[0], color[1], color[2], color[3] * d.faint] });
            }
        });
        out
    }
}

/// What lies behind the nodes `from..to` of a row when they are chosen: x, y, w, h
pub fn chosen((row, x, y): (&Span, i32, i32), from: usize, to: usize, out: &mut Vec<[f32; 4]>) {
    let (a, d, ..) = font(false, 1.0, row.size);
    let (l, r) = (row.inside[from].x, row.inside[to - 1].x + row.inside[to - 1].wide);
    out.push([px(x + l), px(y - a), px(r - l), px(a + d)]);
    for n in row.inside[from..to].iter().filter(|n| !n.inside.is_empty()) {
        n.walk(x, y, &mut |s, x, y| {
            let [l, t, r, b] = s.area;
            // (letters have none of their own)
            if !s.inside.is_empty() || s.ink.is_empty() {
                out.push([px(x + l), px(y + t), px(r - l), px(b - t)]);
            }
        });
    }
}

// ---------------------------------------------------------------- for the list

/// Any text can be read: what Desmos doesn't take is shown sign by sign
pub fn read(latex: &str) -> Row {
    formula::read(latex).unwrap_or_else(|| formula::read_somehow(latex))
}
/// the same as one line of plain letters, without blanks: for the search
pub fn plain(all: &[Node]) -> String {
    let mut out = String::new();
    formula::plain(all, &mut out);
    out
}

/// a formula set
#[derive(Default)]
pub struct Set {
    pub marks: Vec<Mark>,
    pub height: f32,
    /// where it ends, and how far below the top its foot is
    pub end: f32,
    pub foot: f32,
    /// it is wider than its room: the rest fades out at the right
    pub cut: bool,
}

/// Never broken into lines, as in Desmos.
pub fn set(_g: &mut Glyphs, all: &[Node], size: f32, color: [f32; 4], width: f32, _most: usize) -> Set {
    let joined = joined(all);
    let all = joined.as_deref().unwrap_or(all);
    let s = span(all, size, &[]);
    let mut out = Set { marks: s.marks(color), height: s.high(), end: s.whole(), foot: s.foot(), cut: s.whole() > width };
    if out.cut {
        out.marks.insert(0, Mark { x: 0.0, y: 0.0, ink: Ink::Within { w: width, left: 0.0, right: FADE }, color });
        out.marks.push(Mark { x: 0.0, y: 0.0, ink: Ink::Free, color });
        out.end = width;
    }
    out
}

/// with `--names joined`: the formula with its names as words
pub fn joined(all: &[Node]) -> Option<Row> {
    JOINED.load(Relaxed).then(|| join(all))
}
/// `m_{oney}` is how Hotplot writes money, `x_{Min}` xMin: one word. A short index, or one behind a capital, stays an index.
fn join(row: &[Node]) -> Row {
    let mut out: Row = vec![];
    for n in row {
        let n = Node::new(n.kind.clone(), n.parts.iter().map(|p| join(p)).collect());
        if let Kind::Scripts { sub: true, sup } = n.kind {
            let first = out.last().and_then(|l| l.sign()).filter(|c| c.is_ascii_alphabetic());
            let index = &n.parts[0];
            let start = index.first().and_then(|l| l.sign());
            let word = first.is_some_and(|f| index.len() > 1 && index.iter().all(|c| c.sign().is_some()) && start.is_some_and(|s| s.is_ascii_lowercase() || s.is_ascii_uppercase() && f.is_ascii_lowercase()));
            if word {
                let mut all = vec![out.pop().unwrap()];
                all.extend(index.iter().cloned());
                out.push(Node::new(Kind::Word, vec![all]));
                if sup {
                    out.push(Node::new(Kind::Scripts { sub: false, sup: true }, vec![n.parts[1].clone()]));
                }
                continue;
            }
        }
        out.push(n);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value as Json;

    #[test]
    fn formulas_as_text() {
        for (latex, want) in [
            ("m_{oney}=4", "money=4"), ("x_{Min}+x_{1}", "xMin+x1"), ("A_{PlayHand}", "APlayHand"), ("\\theta_{1}=\\frac{\\pi}{4}", "θ1=(π)/(4)"), ("a_1b", "a1b"),
            ("f\\left(x\\right)=\\left|x\\right|", "f(x)=|x|"), ("\\left\\{a>3:1,a\\le 2:-b,0\\right\\}", "{a>3:1,a<=2:-b,0}"), ("a\\to a+1", "a->a+1"), ("L=\\left[1...40\\right]^{2}", "L=[1...40]^2"),
            ("L.\\operatorname{length}", "L.length"), ("P.x", "P.x"), ("\\left[i\\cdot 2\\operatorname{for}i=L\\right]", "[i*2fori=L]"), ("\\sum_{n=1}^{10}n", "sumn=1^10n"), ("\\sqrt[3]{8}", "sqrt3(8)"), ("1.5.2", "1.5.2"),
            ("\\log_{2}\\left(8\\right)", "log2(8)"), ("a<=b", "a<=b"), ("f'\\left(x\\right)!", "f'(x)!"), ("\\alpha_{speed}", "αspeed"),
        ] {
            assert_eq!(plain(&read(latex)), want, "{latex}");
        }
    }

    /// `--names joined`
    #[test]
    fn names_as_words() {
        let words = |l: &str| join(&read(l)).iter().map(|n| if n.kind == Kind::Word { plain(&n.parts[0]) } else { plain(&[n.clone()]) }).collect::<Vec<_>>().join(" ");
        for (latex, want) in [("m_{oney}", "money"), ("x_{Min}y", "xMin y"), ("x_{1}", "x 1"), ("v_{x}", "v x"), ("A_{Play}", "A Play"), ("m_{oney}^{2}", "money ^2"), ("\\frac{m_{oney}}{2}", "(money)/(2)")] {
            assert_eq!(words(latex).trim(), want, "{latex}");
        }
    }

    /// nothing somebody can write into a graph stops it
    #[test]
    fn broken_formulas_are_read_too() {
        let whole = "\\frac{a_{b}}{\\sqrt[3]{x}}\\left\\{\\sum_{n=1}^{\\operatorname{length}\\left(L\\right)}\\left|x\\right|...\\right\\}'!\\";
        let mut g = Glyphs::new();
        let deep = "\\frac{".repeat(3000) + &"{".repeat(3000) + &"\\sqrt{(".repeat(3000);
        let odd = ["}}}{{{", "^^__", "\\", "\\frac", "\\sqrt[", "a_", "a_{", "\\operatorname{", "\\left", "((((", "))))", "|||", "é漢\u{1f4d6}", "", &deep];
        for l in (0..whole.len()).flat_map(|k| [&whole[..k], &whole[k..]]).chain(odd) {
            let all = read(l);
            set(&mut g, &all, 17.0, [0.0; 4], 200.0, 3);
            join(&all);
            plain(&all);
        }
    }

    /// Every letter, bracket and line of the formulas in tests/looks.json stands where the real calculator puts it.
    #[test]
    fn as_desmos_sets_them() {
        let all: Vec<Json> = serde_json::from_str(&std::fs::read_to_string(std::env::var("LOOKS").unwrap_or("tests/looks.json".into())).unwrap()).unwrap();
        let num = |v: &Json| v.as_f64().unwrap() as f32;
        let (mut bad, mut worst) = (vec![], 0f32);
        for f in &all {
            let latex = f["latex"].as_str().unwrap();
            let s = span(&formula::read(latex).unwrap_or_default(), SIZE, &[]);
            let mut mine: Vec<(String, Vec<f32>)> = vec![];
            let mut theirs = vec![];
            for m in s.marks([0.0, 0.0, 0.0, 1.0]) {
                mine.push(match m.ink {
                    Ink::Letter { face, c, size, .. } => {
                        if c == ' ' || c == '0' && m.color[3] < 1.0 { continue }
                        (format!("{c}{}", if face == Face::Slanted { "/" } else { "" }), if c == '^' { vec![m.x, m.y] } else { vec![m.x, m.y, size] })
                    }
                    Ink::Stretched { shape: Shape::Integral, w, h } => ("∫".into(), vec![m.x, m.y, h, w]),
                    Ink::Stretched { shape: Shape::ArrowL | Shape::ArrowR, .. } => ("➤".into(), vec![m.x]),
                    Ink::Stretched { shape: Shape::Arc, w, .. } => ("bar".into(), vec![m.x, m.y, w]),
                    Ink::Stretched { shape: Shape::WallL | Shape::WallR, w, h } => ("Square".into(), vec![m.x, m.y, w, h, m.color[3]]),
                    Ink::Stretched { shape, w, h } => (format!("{shape:?}"), vec![m.x, m.y, w, h, m.color[3]]),
                    Ink::Box { w, .. } if m.color[3] == 1.0 => ("bar".into(), vec![m.x, m.y, w]),
                    Ink::Box { w, h } => ("slot".into(), vec![m.x, m.y, w, h]),
                    _ => continue,
                });
            }
            for l in f["letters"].as_array().unwrap() {
                let slanted = l[4] == 1;
                theirs.push((format!("{}{}", l[0].as_str().unwrap(), if slanted { "/" } else { "" }), vec![num(&l[1]), num(&l[2]), num(&l[3])]));
            }
            for l in f["shapes"].as_array().unwrap() {
                theirs.push((l[0].as_str().unwrap().into(), (1..6).map(|k| num(&l[k])).collect()));
            }
            for l in f["bars"].as_array().unwrap() {
                theirs.push(("bar".into(), (0..3).map(|k| num(&l[k])).collect()));
            }
            for l in f["slots"].as_array().unwrap() {
                theirs.push(("slot".into(), (0..4).map(|k| num(&l[k])).collect()));
            }
            let mut far = (s.high() - num(&f["high"])).abs();
            let mut words = if far > 0.05 { format!(" high {} not {}", s.high(), f["high"]) } else { String::new() };
            for (what, at) in &theirs {
                // the nearest one of the same kind
                let kind = |w: &str| match w { "3 0 106 186" => "Round", "0 0 11 24" => "Square", "10 0 210 350" => "Curly", "0 0 10 54" if latex.contains("angle") => "Angle", "0 0 10 54" => "Pipe", "angle" => "Angle", "root" => "Root", _ => "" }.to_string();
                let k = kind(what);
                let best = mine.iter().enumerate().filter(|(_, m)| if k.is_empty() { m.0 == *what } else { m.0.starts_with(&k) })
                    .map(|(i, m)| (m.1.iter().zip(at).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max), i)).min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((d, i)) = best else { far = 99.0; words += &format!(" no {what} at {at:?}"); continue };
                far = far.max(d);
                if d > 0.05 && words.len() < 300 {
                    words += &format!(" {what} {:?} not {at:?}", mine[i].1);
                }
                mine.remove(i);
            }
            if !mine.is_empty() {
                far = 99.0;
                words += &format!(" too many: {mine:?}");
            }
            worst = worst.max(far);
            if far > 0.05 {
                bad.push(format!("{latex}\n   {words}"));
            }
        }
        println!("{} of {} formulas as Desmos has them, the worst place is {worst} pixels off", all.len() - bad.len(), all.len());
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
