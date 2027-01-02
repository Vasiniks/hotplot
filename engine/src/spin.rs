//! The box of the 3D calculator turned by the mouse, turning on by itself, nearer and farther. All of it was measured on the real page
//! (tools/space-turn.mjs, tests/space-turn.json).
use crate::space::Space;
use serde_json::{json, Value as Json};
use std::f64::consts::PI;

type P3 = [f64; 3];

/// a mouse that moved so many pixels and is let go while it moves (its last events are at most so old, in milliseconds) leaves the box turning
const THROWN: f64 = 20.0;
const FRESH: f64 = 100.0;

#[derive(Clone, Debug)]
pub struct Grab {
    at: [f64; 2],
    from: [f64; 2],
    /// -1 on the far side of the axis: there the box goes the other way round
    side: f64,
    /// when it was where: time, angle since the button went down round the axis it turns about most
    way: Vec<(f64, f64)>,
    axis: P3,
}

/// a turn about an axis; to the viewer the box turns, the three directions of the screen the other way
fn turned(v: P3, axis: P3, angle: f64) -> P3 {
    let (s, c) = (-angle).sin_cos();
    let d = axis[0] * v[0] + axis[1] * v[1] + axis[2] * v[2];
    let x = [axis[1] * v[2] - axis[2] * v[1], axis[2] * v[0] - axis[0] * v[2], axis[0] * v[1] - axis[1] * v[0]];
    [0, 1, 2].map(|k| v[k] * c + x[k] * s + axis[k] * d * (1.0 - c))
}

impl Space {
    fn rotate(&mut self, axis: P3, angle: f64) {
        for k in 0..3 {
            let v = turned([self.turn[k], self.turn[k + 3], self.turn[k + 6]], axis, angle);
            for j in 0..3 { self.turn[k + 3 * j] = v[j] }
        }
    }
    /// the button goes down on the paper
    pub fn take(&mut self, at: [f64; 2], size: (f64, f64), now: f64) {
        if self.locked[1] {
            return;
        }
        self.speed = 0.0;
        // the end of the axis that is on this side
        let [_, up, near] = self.sides();
        let tip = self.pixel([0.0, 0.0, near[2].signum()], size).map_or(size.1 / 2.0, |p| p.0[1]);
        let middle = size.1 / 2.0;
        let beyond = (at[1] - tip) * (tip - middle) > 0.0;
        self.grab = Some(Grab { at, from: at, side: if beyond { -1.0 } else { 1.0 } * if up[2] < 0.0 { -1.0 } else { 1.0 }, way: vec![(now, 0.0)], axis: [0.0, 0.0, 1.0] });
    }
    /// ... and goes with the mouse: true if it turned
    pub fn drag(&mut self, at: [f64; 2], size: (f64, f64), now: f64) -> bool {
        let Some(mut g) = self.grab.take() else { return false };
        let (mut x, mut y) = (at[0] - g.at[0], at[1] - g.at[1]);
        g.at = at;
        // a move that goes mostly one way goes only that way
        if y.abs() < 0.5 * x.abs() { y = 0.0 }
        if x.abs() < 0.5 * y.abs() { x = 0.0 }
        let moved = x != 0.0 || y != 0.0;
        if moved {
            let (round, over) = (PI * x / size.0 * g.side, PI * y / size.1);
            let right = self.sides()[0];
            self.rotate(right, over);
            self.rotate([0.0, 0.0, 1.0], round);
            let (axis, angle) = if x.abs() >= y.abs() { ([0.0, 0.0, 1.0], round) } else { (self.sides()[0], over) };
            if (0..3).any(|k| (axis[k] - g.axis[k]).abs() > 1e-6) { g.way = vec![g.way.last().map_or((now, 0.0), |w| (w.0, 0.0))] }
            g.axis = axis;
            let before = g.way.last().map_or(0.0, |w| w.1);
            g.way.push((now, before + angle));
        }
        self.grab = Some(g);
        moved
    }
    /// The button is let go; what was thrown turns on.
    pub fn let_go(&mut self, now: f64) {
        let Some(g) = self.grab.take() else { return };
        let (Some(first), Some(last)) = (g.way.iter().find(|w| w.0 >= now - 3.0 * FRESH).or(g.way.first()), g.way.last()) else { return };
        let long = (g.at[0] - g.from[0]).hypot(g.at[1] - g.from[1]);
        if long > THROWN && now - last.0 < FRESH && last.0 > first.0 && last.1 != first.1 {
            // radians in a second
            let speed = (last.1 - first.1) / (last.0 - first.0) * 1e3;
            (self.speed, self.axis) = (speed.abs(), g.axis.map(|x| x * speed.signum()));
        }
    }
    /// a button turns it at once
    pub fn turn_to(&mut self, turn: [f64; 9]) {
        (self.turn, self.speed, self.grab) = (turn, 0.0, None);
    }
    /// Every side as long as that of x: from its middle, or from 0 if it ends there
    pub fn square(&mut self) {
        let v = &mut self.view;
        let wide = v[1] - v[0];
        for k in 1..3 {
            let (a, b) = (v[2 * k], v[2 * k + 1]);
            if b - a == wide { continue }
            (v[2 * k], v[2 * k + 1]) = if a == 0.0 { (0.0, wide) } else if b == 0.0 { (-wide, 0.0) } else { ((a + b - wide) / 2.0, (a + b + wide) / 2.0) };
        }
    }
    pub fn center(&mut self) {
        for k in 0..3 {
            let half = (self.view[2 * k + 1] - self.view[2 * k]) / 2.0;
            (self.view[2 * k], self.view[2 * k + 1]) = (-half, half);
        }
    }
    /// So many milliseconds have passed: true if the box turned by itself.
    pub fn go_on(&mut self, ms: f64) -> bool {
        if self.speed == 0.0 || self.grab.is_some() || !(ms > 0.0) {
            return false;
        }
        self.rotate(self.axis, self.speed * ms / 1e3);
        true
    }
    /// One step of the wheel, or a click on a button: `by` times as much is seen (less than 1: nearer). Zero stays where it is if it is on a side
    /// of the box, and nearer also if it is in it; farther away the box also comes back towards zero a little.
    pub fn zoom(&mut self, by: f64) -> bool {
        if self.locked[0] || !(by > 0.0) {
            return false;
        }
        let v = self.view;
        let wide = [0, 1, 2].map(|k| v[2 * k + 1] - v[2 * k]);
        let far = [0, 1, 2].map(|k| if v[2 * k] == 0.0 || v[2 * k + 1] == 0.0 { 0.0 } else { (v[2 * k] + v[2 * k + 1]) / 2.0 / wide[k] });
        let most = far.iter().fold(0.0f64, |a, b| a.max(b.abs()));
        let back = if by > 1.0 && most > 0.0 { (0.1 * (by - 1.0).min(0.5) / most).min(1.0) } else { 0.0 };
        // nearer: towards (0,0,0) if that is in the box, else towards its middle
        let holds = (0..3).all(|k| v[2 * k] <= 0.0 && v[2 * k + 1] >= 0.0);
        let mut new = v;
        for k in 0..3 {
            let half = wide[k] * by / 2.0;
            if v[2 * k] == 0.0 || v[2 * k + 1] == 0.0 || by < 1.0 && holds {
                (new[2 * k], new[2 * k + 1]) = (v[2 * k] * by, v[2 * k + 1] * by);
                continue;
            }
            let middle = (v[2 * k] + v[2 * k + 1]) / 2.0 * (1.0 - back);
            (new[2 * k], new[2 * k + 1]) = (middle - half, middle + half);
        }
        let fine = (0..3).all(|k| { let w = new[2 * k + 1] - new[2 * k]; w.is_finite() && w < 1e100 && w > 1e-100 && w > new[2 * k].abs().max(new[2 * k + 1].abs()) * 1e-10 });
        if fine { self.view = new }
        fine
    }
    /// what the state says about it
    pub fn write(&self) -> [(&'static str, Json); 4] {
        let v = self.view;
        [
            ("viewport", json!({ "xmin": v[0], "xmax": v[1], "ymin": v[2], "ymax": v[3], "zmin": v[4], "zmax": v[5] })),
            ("worldRotation3D", json!(self.turn)),
            ("axis3D", json!(self.axis)),
            ("speed3D", if self.speed != 0.0 { json!(self.speed) } else { Json::Null }),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn space(graph: &Json) -> Space {
        let mut g = graph.clone();
        g["product"] = "graphing-3d".into();
        Space::of(&g).unwrap()
    }
    /// what tools/space-turn.mjs saw on the real page
    #[test]
    fn turns_and_zooms_as_in_desmos() {
        let all: Json = serde_json::from_str(include_str!("../tests/space-turn.json")).unwrap();
        let size = (all["size"][0].as_f64().unwrap(), all["size"][1].as_f64().unwrap());
        let mut bad = vec![];
        for c in all["turns"].as_array().unwrap().iter().filter(|c| c["rest"] != 0) {
            let mut s = space(&json!({ "worldRotation3D": c["before"]["turn"], "viewport": c["before"]["view"] }));
            let two = |v: &Json| [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()];
            let (from, by, steps) = (two(&c["from"]), two(&c["by"]), c["steps"].as_f64().unwrap());
            s.take(from, size, 0.0);
            for k in 1..=steps as usize {
                // a mouse is on whole pixels
                let at = [0, 1].map(|j| from[j].floor() + (by[j] * k as f64 / steps + 1e-9).floor());
                s.drag(at, size, 16.0 * k as f64);
            }
            s.let_go(16.0 * steps + 400.0);
            let off = (0..9).map(|k| (s.turn[k] - c["after"]["turn"][k].as_f64().unwrap()).abs()).fold(0.0, f64::max);
            if off > 1e-6 || s.speed != 0.0 { bad.push(format!("{} {} {} steps: off by {off:.5}", c["from"], c["by"], c["steps"])) }
        }
        for c in all["zooms"].as_array().unwrap() {
            let mut s = space(&json!({ "viewport": c["before"] }));
            let name = c["name"].as_str().unwrap();
            let out = name.starts_with("button out") || name.starts_with("button x") || name.starts_with("button z") || name.starts_with("wheel ") && !name.starts_with("wheel -") && !name.starts_with("wheel beside");
            let step = if name.starts_with("button") { 2.0 } else { 1.05 };
            s.zoom(if out { step } else { 1.0 / step });
            let want = ["xmin", "xmax", "ymin", "ymax", "zmin", "zmax"].map(|k| c["after"][k].as_f64().unwrap());
            if (0..6).any(|k| (s.view[k] - want[k]).abs() > 1e-6) { bad.push(format!("{name}: {:?}, Desmos {want:?}", s.view)) }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
    #[test]
    fn thrown_it_turns_on() {
        let mut s = space(&json!({}));
        s.take([500.0, 327.0], (1000.0, 654.0), 0.0);
        for k in 1..=10 { s.drag([500.0 + 10.0 * k as f64, 327.0], (1000.0, 654.0), 32.0 * k as f64); }
        s.let_go(325.0);
        assert!((s.speed - 0.98).abs() < 0.02 && s.axis == [0.0, 0.0, 1.0], "{} {:?}", s.speed, s.axis);
        let before = s.turn;
        assert!(s.go_on(16.0) && s.turn != before);
        s.take([500.0, 327.0], (1000.0, 654.0), 500.0);
        s.let_go(1000.0);
        assert!(!s.go_on(16.0));
    }
}
