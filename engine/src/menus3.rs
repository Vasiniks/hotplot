//! The settings of the 3D calculator and the two buttons that turn its box: places and sizes measured on the real page.
use crate::doc::Doc;
use crate::glyphs::Icon;
use crate::graph::Graph;
use crate::panel::Ui;
use crate::pen::*;
use crate::rows::{evaluated, small, SMALL};
use serde_json::{json, Value as Json};

/// what the perspective's track is called among the tracks of the sliders
pub const BEND: &str = "perspective ";
/// the box as it stands: as at first, or seen from above with x to the right
pub const FLAT: [f64; 9] = [0.0, -1.0, 0.0, 0.0, 0.0, 1.0, -1.0, 0.0, 0.0];

/// Where the knob of a perspective stands on its track, 0 to 1, and back
pub fn part_of(bend: f64) -> f64 {
    (bend / 6.25).clamp(0.0, 1.0)
}
pub fn bend_at(part: f64) -> f64 {
    crate::frame::short(part.clamp(0.0, 1.0) * 6.25, 6.25 / 187.73)
}

/// the left button turns the box back, the right one shows it from above; `x`: the left side of the wrench's button
pub fn turners(pen: &mut Pen, ui: &Ui, g: &Graph, x: f32) {
    let Some(s) = &g.space else { return };
    let x = x - 82.0;
    pen.shadow([x, 5.0, 77.0, 37.0], 5.0, 5.0, ink(0.1));
    pen.round([x, 5.0, 77.0, 37.0], 5.0, grey(237));
    pen.rim([x, 5.0, 77.0, 37.0], [5.0; 4], 1.0, ink(0.1));
    pen.rect([x + 37.75, 6.0, 1.0, 35.0], ink(0.1));
    let near = |a: &[f64; 9]| (0..9).all(|k| (a[k] - s.turn[k]).abs() < 1e-6);
    for (k, (icon, size, cx, act, name, there)) in [(Icon::Cube, 21.6, 19.4, Act::Turn(false), "Default Orientation", near(&crate::space::TURN)), (Icon::Net, 17.4, 57.3, Act::Turn(true), "XY Orientation", near(&FLAT))].into_iter().enumerate() {
        let strong = if ui.hover.as_ref() == Some(&act) && !there { 0.85 } else { 0.6 };
        pen.icon(icon, size, x + cx, 23.5, ink(strong * if there { 0.3 } else { 1.0 }));
        if !there {
            pen.hit([x + 1.0 + 37.75 * k as f32, 6.0, 36.0, 35.0], act, name);
            pen.tip(name);
        }
    }
}

pub fn settings(pen: &mut Pen, ui: &mut Ui, g: &Graph, doc: &Doc, window: [f32; 2]) {
    let Some(s) = &g.space else { return };
    let paper = doc.head["graph"].clone();
    let v = s.view;
    // one line for all three as long as they are the same
    let same = (1..3).all(|k| v[2 * k] == v[0] && v[2 * k + 1] == v[1]);
    let axes = paper["showAxis3D"] != false;
    let one = same && !ui.sides;
    // (without "Translucent surfaces", which only the page itself knows)
    let more = if ui.more { 139.0 } else { 0.0 };
    // buttons to mend it if they aren't the same
    let mend = if same { 0.0 } else { 34.8 };
    let high = 312.2 + if one { 0.0 } else { 68.0 + mend } + more - if axes { 0.0 } else { 31.0 } - 39.0;
    let (x0, y0) = (window[0] - 344.0, 5.0);
    pen.popover([x0, y0, 290.0, high], None);
    for k in 0..8 {
        let k = k as f32;
        pen.rect([x0 + 289.0 + k, y0 + 11.0 + k, 1.0, 16.0 - 2.0 * k], WHITE);
        pen.rect([x0 + 290.0 + k, y0 + 11.0 + k, 1.0, 1.0], grey(187));
        pen.rect([x0 + 290.0 + k, y0 + 26.0 - k, 1.0, 1.0], grey(187));
    }
    let me: Id = "".into();
    let x = x0 + 10.0;
    let tick = |pen: &mut Pen, x: f32, y: f32, text: &str, on: bool, act: Act| {
        pen.check(x, y, 16.72, on);
        let to = pen.line(text, 15.2, BLACK, x + 21.72, y - 0.8, 19.0);
        pen.hit([x, y - 1.14, to - x, 19.0], act, text);
    };
    let caret = |pen: &mut Pen, y: f32, open: bool, c: Color| if open { pen.icon(Icon::CaretDown, 13.68, x + 7.0, y, c) } else {
        for k in 0..8 { pen.rect([x + 3.5 + k as f32, y - 7.0 + k as f32 * 0.9, 1.0, 14.0 - k as f32 * 1.8], c) }
    };
    // how strongly what is near looks larger
    let y = y0 + 27.5;
    pen.icon(Icon::Cube, 21.6, x + 10.8, y, grey(102));
    let (from, long) = (x + 36.61, 187.73);
    pen.round([from, y - 3.0, long, 6.0], 3.0, ink(0.1));
    pen.round([from + part_of(1.0) as f32 * long - 1.0, y - 1.0, 2.0, 2.0], 1.0, ink(0.35));
    let knob = from + part_of(s.bend) as f32 * long;
    let id: Id = BEND.into();
    let grown = ui.swell.iter().find(|k| k.0 == id).map_or(0.0, |k| k.1);
    pen.disc(knob, y, 11.0, faint(BLUE, 0.35));
    pen.disc(knob, y, 2.75 + 8.25 * crate::menus::bend(grown as f64, [0.25, 0.1, 0.25, 1.0]) as f32, BLUE);
    pen.hit([from, y - 11.0, long, 22.0], Act::Track(id.clone(), from, from + long), String::new());
    pen.hit([knob - 19.0, y - 19.0, 38.0, 33.0], Act::Knob(id, from, from + long), "Perspective Distortion Ratio");
    pen.icon(Icon::Depth, 32.0, x + 254.67, y - 0.3, grey(102));
    // the sides of the box
    let side = |k: usize| evaluated(crate::menus::short(v[k], v[k / 2 * 2 + 1] - v[k / 2 * 2]), 8);
    let paths = ["graph/viewport/xmin", "graph/viewport/xmax", "graph/viewport/ymin", "graph/viewport/ymax", "graph/viewport/zmin", "graph/viewport/zmax"];
    let y = y0 + 54.0;
    caret(pen, y + 8.8, !one, faint(grey(148), if same { 1.0 } else { 0.5 }));
    if same { pen.hit([x, y - 5.0, if one { 99.58 } else { 70.78 }, 34.2], Act::Sides, "Graph Bounds") }
    if one {
        pen.line("All Bounds:", 15.2, BLACK, x + 17.69, y, 17.0);
        let to = x + 99.58 + small(pen, ui, Place::new("", "graph/viewport/min"), &side(0), "", SMALL, x + 100.58, y, 35.0, 24.2, "Minimum");
        pen.line("to", 15.2, grey(102), to + 1.0, y + 1.4, 17.0);
        small(pen, ui, Place::new("", "graph/viewport/max"), &side(1), "", SMALL, to + 18.7, y, 35.0, 24.2, "Maximum");
    } else {
        pen.rect([x + 6.0, y + 19.6, 1.0, 67.6 + mend], ink(0.2));
        for (k, (name, at, dy, size, letter)) in [("x", 17.69, 0.4, 15.2, 17.48), ("y", 17.0, 29.2, 16.0, 18.4), ("z", 17.0, 59.0, 16.0, 18.4)].into_iter().enumerate() {
            let y = y + dy;
            let l = pen.maths(name, letter, BLACK, x + at, y - 0.4);
            let to = pen.line("-axis:", size, BLACK, x + at + l.set.end, y + 1.0, 17.0) + 5.0;
            let to = to + small(pen, ui, Place::new("", paths[2 * k]), &side(2 * k), "", SMALL, to + 1.0, y, 35.0, 24.2, &format!("{name} Axis Minimum"));
            pen.maths(&format!("\\le {name}\\le"), 18.4, BLACK, to + 3.0, y);
            small(pen, ui, Place::new("", paths[2 * k + 1]), &side(2 * k + 1), "", SMALL, to + if k == 2 { 55.45 } else { 56.45 }, y, 35.0, 24.2, &format!("{name} Axis Maximum"));
        }
        if !same {
            let square = (1..3).all(|k| v[2 * k + 1] - v[2 * k] == v[1] - v[0]);
            let y = y + 89.2;
            pen.round([x + 17.0, y, 99.56, 28.8], 3.0, faint(BLUE, if square { 0.4 } else { 1.0 }));
            pen.middle("Zoom Square", 12.8, WHITE, [x + 17.0, y, 99.56, 28.8]);
            if !square { pen.hit([x + 17.0, y, 99.56, 28.8], Act::Box(true), "Zoom Square") }
            let at = [x + 121.56, y, 98.13, 28.8];
            pen.round(at, 3.0, grey(243));
            pen.rim(at, [3.0; 4], 1.0, grey(208));
            pen.middle("Center Origin", 12.8, BLACK, at);
            pen.hit(at, Act::Box(false), "Center Origin");
        }
    }
    let y = y0 + 75.2 + if one { 0.0 } else { 68.0 + mend };
    caret(pen, y + 13.8, ui.more, grey(if ui.more { 102 } else { 148 }));
    pen.line("More Options", 15.2, BLACK, x + 18.0, y + 2.5, 17.0);
    pen.hit([x, y, 270.0, 22.0], Act::More, "More Options");
    if ui.more {
        pen.rect([x + 6.0, y + 22.0, 1.0, more], ink(0.2));
        let put = |key: &'static str, on: bool, yes: Json| Act::Put(me.clone(), key, if on { Json::Null } else { yes });
        let (still, stiff, dull) = (paper["userLockedViewport"] == true, paper["userLockedRotation"] == true, paper["disableLighting"] == true);
        for (k, (text, on, act)) in [
            ("Disable zoom", still, put("graph/userLockedViewport", still, json!(true))),
            ("Disable rotation", stiff, put("graph/userLockedRotation", stiff, json!(true))),
            ("Disable lighting", dull, put("graph/disableLighting", dull, json!(true))),
            ("Reverse contrast*", ui.contrast, Act::Contrast),
        ].into_iter().enumerate() {
            tick(pen, x + 17.0, y + 32.14 + 24.0 * k as f32, text, on, act);
        }
        for (k, text) in ["* This property won't be saved as part of", "the graph."].into_iter().enumerate() {
            pen.line(text, 13.6, grey(102), x + 17.0, y + 127.0 + 15.0 * k as f32, 15.0);
        }
    }
    let y = y + 32.0 + more;
    let me2 = me.clone();
    let switch = move |pen: &mut Pen, ui: &Ui, y: f32, text: &str, on: bool, key: &'static str, new: Json| {
        pen.rect([x0, y, 290.0, 1.0], grey(226));
        pen.line(text, 16.0, BLACK, x, y + 11.0, 18.0);
        let act = Act::Put(me2.clone(), key, new);
        pen.switch(x + 235.0, y + 7.0, on, ui.hover.as_ref() == Some(&act));
        pen.hit([x + 235.0, y + 7.0, 40.0, 24.0], act, text);
    };
    let flip = |on: bool| if on { json!(false) } else { Json::Null };
    switch(pen, ui, y, "Axes & Grid", axes, "graph/showAxis3D", flip(axes));
    let mut y = y + 39.0;
    if axes {
        for (dx, text, key, path) in [(0.0, "XY plane", "showPlane3D", "graph/showPlane3D"), (101.63, "Numbers", "showNumbers3D", "graph/showNumbers3D"), (203.48, "Labels", "showAxisLabels3D", "graph/showAxisLabels3D")] {
            let on = paper[key] != false;
            tick(pen, x + dx, y + 3.14, text, on, Act::Put(me.clone(), path, flip(on)));
        }
        y += 31.0;
    }
    let complex = paper["complex"] == true;
    switch(pen, ui, y, "Complex Mode", complex, "graph/complex", if complex { Json::Null } else { json!(true) });
    // (Braille has its line here in Desmos)
    let y = y + 39.0;
    pen.rect([x0, y, 290.0, 1.0], grey(226));
    let degrees = paper["degreeMode"] == true;
    crate::menus::pair(pen, ui, x, y + 11.0, [("Radians", 16.0, Act::Put(me.clone(), "graph/degreeMode", Json::Null), !degrees, "Radians"), ("Degrees", 16.0, Act::Put(me, "graph/degreeMode", json!(true)), degrees, "Degrees")]);
}
