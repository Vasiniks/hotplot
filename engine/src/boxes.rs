//! Boxes with round corners, their shadows and small round pictures, for the atlas of glyphs.rs.
use crate::glyphs::{quad, Glyphs, Key, CORNERS, SHADOWS};
use crate::icons::Drawn;
use crate::scene::Vertex;
use tiny_skia::{BlendMode, FillRule, FilterQuality, Paint, PathBuilder, Pixmap, Transform};

/// a quarter of a round corner, the upper left one: filled, or its rim so wide
pub fn corner(r: f32, line: f32) -> Option<Drawn> {
    let side = r.ceil() as u32;
    let mut map = Pixmap::new(side, side)?;
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color_rgba8(255, 255, 255, 255);
    map.fill_path(&PathBuilder::from_circle(r, r, r)?, &p, FillRule::Winding, Transform::identity(), None);
    if line > 0.0 && r > line {
        p.blend_mode = BlendMode::DestinationOut;
        map.fill_path(&PathBuilder::from_circle(r, r, r - line)?, &p, FillRule::Winding, Transform::identity(), None);
    }
    Some(([0.0; 2], [side, side], map.take()))
}

/// The shadow of a box with round corners, as a browser blurs it: a small box of which only the corners are used, and the edges stretched.
/// Its side is 2 * (blur + r + blur) + 1.
pub fn shadow(r: f32, blur: f32) -> Option<Drawn> {
    let far = blur.ceil() as usize;
    let core = r.ceil() as usize + far;
    let side = 2 * (far + core) + 1;
    let mut map = Pixmap::new(side as u32, side as u32)?;
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color_rgba8(255, 255, 255, 255);
    let (a, b) = (far as f32, (far + 2 * core + 1) as f32);
    let mut path = PathBuilder::new();
    let k = r * 0.4477;
    path.move_to(a + r, a);
    path.line_to(b - r, a);
    path.cubic_to(b - k, a, b, a + k, b, a + r);
    path.line_to(b, b - r);
    path.cubic_to(b, b - k, b - k, b, b - r, b);
    path.line_to(a + r, b);
    path.cubic_to(a + k, b, a, b - k, a, b - r);
    path.line_to(a, a + r);
    path.cubic_to(a, a + k, a + k, a, a + r, a);
    path.close();
    map.fill_path(&path.finish()?, &p, FillRule::Winding, Transform::identity(), None);
    let from: Vec<f32> = map.data().chunks(4).map(|p| p[3] as f32).collect();
    // a blur of so many pixels in CSS is a normal distribution half as wide
    let sigma = (blur / 2.0).max(0.3);
    let weights: Vec<f32> = (0..=far).map(|d| (-((d * d) as f32) / (2.0 * sigma * sigma)).exp()).collect();
    let all = weights[0] + 2.0 * weights[1..].iter().sum::<f32>();
    let pass = |from: &[f32], step: usize| -> Vec<f32> {
        (0..side * side).map(|i| {
            let (at, end) = (if step == 1 { i % side } else { i / side }, side);
            let mut sum = from[i] * weights[0];
            for (d, w) in weights.iter().enumerate().skip(1) {
                if at >= d { sum += from[i - d * step] * w }
                if at + d < end { sum += from[i + d * step] * w }
            }
            sum / all
        }).collect()
    };
    let done = pass(&pass(&from, 1), side);
    Some(([0.0; 2], [side as u32; 2], done.iter().flat_map(|v| [v.round() as u8; 4]).collect()))
}

/// a picture in a circle so many pixels wide, drawn as wide as high; or in a square with corners so round, which it covers from its upper left corner on
pub fn thumb(w: u32, h: u32, pixels: &[u8], s: f32, round: f32) -> Option<Drawn> {
    let side = s.ceil() as u32;
    let from = tiny_skia::PixmapRef::from_bytes(pixels, w, h)?;
    let mut map = Pixmap::new(side, side)?;
    let k = s / w.min(h) as f32;
    let (kx, ky) = if round > 0.0 { (k, k) } else { (s / w as f32, s / h as f32) };
    let paint = Paint {
        shader: tiny_skia::Pattern::new(from, tiny_skia::SpreadMode::Pad, FilterQuality::Bilinear, 1.0, Transform::from_scale(kx, ky)),
        anti_alias: true, ..Default::default()
    };
    let shape = if round > 0.0 { let mut b = PathBuilder::new(); crate::icons::rounded(&mut b, 0.0, 0.0, s, s, round); b.finish()? } else { PathBuilder::from_circle(s / 2.0, s / 2.0, s / 2.0)? };
    map.fill_path(&shape, &paint, FillRule::Winding, Transform::identity(), None);
    Some(([0.0; 2], [side, side], map.take()))
}

impl Glyphs {
    /// a box with round corners, put together from quarters of a circle and plain boxes
    pub(crate) fn round(&mut self, s: f32, at: [f32; 4], r: [f32; 4], line: f32, color: [f32; 4], out: &mut Vec<Vertex>) {
        let [x0, y0, x1, y1] = at.map(f32::round);
        let most = ((x1 - x0).min(y1 - y0) / 2.0).max(0.5);
        // a rim is as wide as a browser makes it: whole pixels, never more than asked for
        let rim = if line > 0.0 { (line * s).floor().max(1.0) } else { 0.0 };
        let r = r.map(|r| ((r * s * 4.0).round() / 4.0).min(most));
        let c = r.map(f32::ceil);
        let white = [1.0, 1.0, 2.0, 2.0];
        let plain = |out: &mut Vec<Vertex>, a: f32, b: f32, c: f32, d: f32| if c > a && d > b { quad(out, [a, b, c, d], white, color) };
        if rim == 0.0 {
            let (top, foot) = (c[0].max(c[1]), c[2].max(c[3]));
            plain(out, x0, y0 + top, x1, y1 - foot);
            plain(out, x0 + c[0], y0, x1 - c[1], y0 + top);
            // (where an odd height makes the corners meet, the upper ones have the row in the middle)
            plain(out, x0 + c[3], (y1 - foot).max(y0 + top), x1 - c[2], y1);
            // corners that are less round than their neighbours
            plain(out, x0, y0 + c[0], x0 + c[0], y0 + top);
            plain(out, x1 - c[1], y0 + c[1], x1, y0 + top);
            plain(out, x0, y1 - foot, x0 + c[3], y1 - c[3]);
            plain(out, x1 - c[2], y1 - foot, x1, y1 - c[2]);
        } else {
            let own = |k: usize| if r[k] > 0.0 { c[k] } else { 0.0 };
            plain(out, x0 + own(0), y0, x1 - own(1), y0 + rim);
            plain(out, x0 + own(3), y1 - rim, x1 - own(2), y1);
            plain(out, x0, y0 + if r[0] > 0.0 { c[0] } else { rim }, x0 + rim, y1 - if r[3] > 0.0 { c[3] } else { rim });
            plain(out, x1 - rim, y0 + if r[1] > 0.0 { c[1] } else { rim }, x1, y1 - if r[2] > 0.0 { c[2] } else { rim });
        }
        for k in 0..4 {
            if r[k] <= 0.0 {
                continue;
            }
            let Some(cell) = self.cell(Key { font: CORNERS, glyph: 0, size: (r[k] * 4.0) as u16, part: 0, tall: (rim * 4.0) as u16 }) else { continue };
            let [u, v] = cell.at.map(|v| v as f32);
            let side = cell.size[0] as f32;
            let (left, top) = (k == 0 || k == 3, k < 2);
            // where two of them would meet on the same pixel, the first has it
            let over = |left: bool, other: usize, room: f32| if left || r[other] <= 0.0 { 0.0 } else { (side + c[other] - room).clamp(0.0, side) };
            let (ox, oy) = (over(left, [1, 0, 3, 2][k], x1 - x0), over(top, [3, 2, 1, 0][k], y1 - y0));
            let (px, py) = (if left { x0 } else { x1 - side + ox }, if top { y0 } else { y1 - side + oy });
            let (u0, u1) = if left { (u, u + side) } else { (u + side - ox, u) };
            let (v0, v1) = if top { (v, v + side) } else { (v + side - oy, v) };
            quad(out, [px, py, px + side - ox, py + side - oy], [u0, v0, u1, v1], color);
        }
    }
    pub(crate) fn shadow(&mut self, [x0, y0, x1, y1]: [f32; 4], r: f32, blur: f32, color: [f32; 4], out: &mut Vec<Vertex>) {
        let (r, blur) = ((r * 4.0).round() / 4.0, (blur * 4.0).round() / 4.0);
        let Some(cell) = self.cell(Key { font: SHADOWS, glyph: 0, size: (r * 4.0) as u16, part: 0, tall: (blur * 4.0) as u16 }) else { return };
        let (far, half) = (blur.ceil(), (cell.size[0] / 2) as f32);
        let [u, v] = cell.at.map(|v| v as f32);
        let (w, h) = (half.min((x1 - x0) / 2.0 + far), half.min((y1 - y0) / 2.0 + far));
        // from the outside to the corner's end, then its one middle pixel stretched, then back out
        let xs = [(x0 - far, u), (x0 - far + w, u + w), (x1 + far - w, u + 2.0 * half + 1.0 - w), (x1 + far, u + 2.0 * half + 1.0)];
        let ys = [(y0 - far, v), (y0 - far + h, v + h), (y1 + far - h, v + 2.0 * half + 1.0 - h), (y1 + far, v + 2.0 * half + 1.0)];
        for j in 0..3 {
            for i in 0..3 {
                if xs[i + 1].0 > xs[i].0 && ys[j + 1].0 > ys[j].0 {
                    // between the corners always the middle of the one pixel
                    let (u0, u1) = if i == 1 { (u + half + 0.5, u + half + 0.5) } else { (xs[i].1, xs[i + 1].1) };
                    let (v0, v1) = if j == 1 { (v + half + 0.5, v + half + 0.5) } else { (ys[j].1, ys[j + 1].1) };
                    quad(out, [xs[i].0, ys[j].0, xs[i + 1].0, ys[j + 1].0], [u0, v0, u1, v1], color);
                }
            }
        }
    }
}

/// what of these boxes lies within a frame; the others go
pub fn clip(all: &mut Vec<Vertex>, from: usize, [x0, y0, x1, y1]: [f32; 4]) {
    let mut to = from;
    for q in (from..all.len()).step_by(4) {
        let mut c = [all[q], all[q + 1], all[q + 2], all[q + 3]];
        let ([ax, ay], [bx, by]) = (c[0].at, c[2].at);
        if ax >= x1 || bx <= x0 || ay >= y1 || by <= y0 {
            continue;
        }
        if ax < x0 || bx > x1 || ay < y0 || by > y1 {
            let (nx, ny) = ([ax.max(x0), bx.min(x1)], [ay.max(y0), by.min(y1)]);
            let (ua, ub, va, vb) = (c[0].uv[0], c[2].uv[0], c[0].uv[1], c[2].uv[1]);
            let u = nx.map(|x| ua + (ub - ua) * (x - ax) / (bx - ax));
            let v = ny.map(|y| va + (vb - va) * (y - ay) / (by - ay));
            for (k, (i, j)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
                (c[k].at, c[k].uv) = ([nx[i], ny[j]], [u[i], v[j]]);
            }
        }
        all[to..to + 4].copy_from_slice(&c);
        to += 4;
    }
    all.truncate(to);
}
