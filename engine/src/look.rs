//! Which part of the plane is seen: made square, moved, zoomed; also on axes with equal steps for equal factors.
//! A view is [left, right, bottom, top] in the units of the graph.
pub type Area = [f64; 4];

/// A power of ten counts as so many units of the other axis where axes are made equally long (measured).
pub const DECADE: f64 = 10.0 / 3.0;

/// the same on a ruler: an axis of powers is told by its exponents
pub fn ruler(v: Area, log: [bool; 2]) -> Area {
    let one = |x: f64, log: bool| if log { x.max(1e-300).log10() } else { x };
    [one(v[0], log[0]), one(v[1], log[0]), one(v[2], log[1]), one(v[3], log[1])]
}
pub fn off_ruler(v: Area, log: [bool; 2]) -> Area {
    let one = |x: f64, log: bool| if log { 10f64.powf(x) } else { x };
    [one(v[0], log[0]), one(v[1], log[0]), one(v[2], log[1]), one(v[3], log[1])]
}

/// what a saved graph shows on paper of this size
pub fn saved(paper: &serde_json::Value, size: (f64, f64)) -> Area {
    let view = &paper["viewport"];
    let side = |k: &str, or: f64| view[k].as_f64().unwrap_or(or);
    let (mut x, mut y) = ([side("xmin", -10.0), side("xmax", 10.0)], [side("ymin", -10.0), side("ymax", 10.0)]);
    let log = ["xAxisScale", "yAxisScale"].map(|k| paper[k] == "logarithmic");
    // what a log axis can't show gives way to the paper a new graph has
    for (v, log, half) in [(&mut x, log[0], 10.0), (&mut y, log[1], 10.0 * size.1 / size.0)] {
        if log && !(v[0] > 0.0 && v[1] > v[0]) {
            *v = [-half, half].map(|v| 10f64.powf(v / DECADE));
        }
    }
    let v = [x[0], x[1], y[0], y[1]];
    if paper["squareAxes"] != false { square(v, size, log) } else { v }
}

/// The width stays, the height is made so that both axes have equal units. Sides saved with rounded numbers stay as they are.
pub fn square(v: Area, size: (f64, f64), log: [bool; 2]) -> Area {
    let r = ruler(v, log);
    let long = |log: bool| if log { DECADE } else { 1.0 };
    let half = (r[1] - r[0]) * long(log[0]) / long(log[1]) / 2.0 * size.1 / size.0;
    if (half * 2.0 / (r[3] - r[2]) - 1.0).abs() <= 0.005 {
        return v;
    }
    let middle = (r[2] + r[3]) / 2.0;
    let [_, _, bottom, top] = off_ruler([r[0], r[1], middle - half, middle + half], log);
    [v[0], v[1], bottom, top]
}

/// in pixels: where zero is; on an axis of powers nowhere
fn origin(v: Area, size: (f64, f64), log: [bool; 2]) -> [f64; 2] {
    [if log[0] { f64::NEG_INFINITY } else { -v[0] / (v[1] - v[0]) * size.0 }, if log[1] { f64::INFINITY } else { v[3] / (v[3] - v[2]) * size.1 }]
}
/// as much again of each axis, around a pixel that stays where it is
pub fn scaled(v: Area, size: (f64, f64), log: [bool; 2], [x, y]: [f64; 2], by: [f64; 2]) -> Area {
    let r = ruler(v, log);
    let (cx, cy) = (r[0] + (r[1] - r[0]) * x / size.0, r[3] - (r[3] - r[2]) * y / size.1);
    off_ruler([cx + (r[0] - cx) * by[0], cx + (r[1] - cx) * by[0], cy + (r[2] - cy) * by[1], cy + (r[3] - cy) * by[1]], log)
}
/// so near to an axis, in pixels, a zoom takes hold of it
const NEAR_AXIS: f64 = 40.0;

/// One step of the wheel at a pixel, whatever its size: 17/16 of what was seen, or the other way. Near zero, zero stays where it is.
pub fn wheel(v: Area, size: (f64, f64), log: [bool; 2], at: [f64; 2], out: bool) -> Area {
    let zero = origin(v, size, log);
    let still = if (zero[0] - at[0]).hypot(zero[1] - at[1]) <= NEAR_AXIS { zero } else { at };
    let by = if out { 17.0 / 16.0 } else { 16.0 / 17.0 };
    scaled(v, size, log, still, [by, by])
}
/// what the buttons go to
pub fn button(v: Area, size: (f64, f64), log: [bool; 2], out: bool) -> Area {
    let by = if out { 2.0 } else { 0.5 };
    scaled(v, size, log, [size.0 / 2.0, size.1 / 2.0], [by, by])
}
/// the paper moved by so many pixels
pub fn pan(v: Area, size: (f64, f64), log: [bool; 2], [dx, dy]: [f64; 2]) -> Area {
    let r = ruler(v, log);
    let (x, y) = (dx / size.0 * (r[1] - r[0]), dy / size.1 * (r[3] - r[2]));
    off_ruler([r[0] - x, r[1] - x, r[2] + y, r[3] + y], log)
}
/// zero, or the nearest place to it on the paper
fn held(v: Area, size: (f64, f64), log: [bool; 2]) -> [f64; 2] {
    let zero = origin(v, size, log);
    [zero[0].clamp(0.0, size.0), zero[1].clamp(0.0, size.1)]
}
/// which axes a drag with Shift held stretches when it begins at a pixel
pub fn stretches(v: Area, size: (f64, f64), log: [bool; 2], at: [f64; 2]) -> [bool; 2] {
    let zero = held(v, size, log);
    if (at[0] - zero[0]).abs() < NEAR_AXIS {
        [false, true]
    } else if (at[1] - zero[1]).abs() < NEAR_AXIS {
        [true, false]
    } else {
        [true, true]
    }
}
/// that drag, from one pixel to another; `v`: as it was when the drag began
pub fn stretch(v: Area, size: (f64, f64), log: [bool; 2], axes: [bool; 2], from: [f64; 2], to: [f64; 2]) -> Area {
    let zero = held(v, size, log);
    let far = |p: [f64; 2]| (p[0] - zero[0]).hypot(p[1] - zero[1]).max(1.0);
    let by = far(from) / far(to);
    scaled(v, size, log, zero, axes.map(|a| if a { by } else { 1.0 }))
}
/// between two views, `part` of the way
pub fn between(a: Area, b: Area, log: [bool; 2], part: f64) -> Area {
    if part >= 1.0 {
        return b;
    }
    let (p, q) = (ruler(a, log), ruler(b, log));
    off_ruler([0, 1, 2, 3].map(|k| p[k] + (q[k] - p[k]) * part), log)
}
