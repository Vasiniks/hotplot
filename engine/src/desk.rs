//! The window without the window: the list and the graph side by side, and what mouse and keys do there. Places are in pixels of the screen, from
//! the upper left; `scale` of them are one of the graph's (Windows display scaling).
use crate::doc::Doc;
use crate::edit::Line;
use crate::field::{Field, Key, Mods, Said};
use crate::graph::Graph;
use crate::keypad;
use crate::look;
use crate::mouse::{self, Did, Hand, Touch};
use crate::panel::{Edit, Focus, Menu, Panel, Side};
use crate::pen::{Act, Cursor, Id, Place};
use crate::play::Done;
use crate::plots::Fit;
use crate::rows::{cell, table_of, Tabled};
use crate::value::Val;
use serde_json::{json, Value as Json};
use std::collections::HashMap;
use web_time::Instant;

/// a sign held down so long opens its menu, a mouse that rests so long gets a word; the cursor goes on and off (milliseconds)
const LONG: f64 = 500.0;
const REST: f64 = 500.0;
const BLINK: f64 = 500.0;

/// what the button went down on
#[derive(Clone, PartialEq, Debug)]
enum Held {
    Nothing,
    /// something of the paper: `Hand` knows what
    Paper,
    /// the edge of the list: how far beside the mouse
    Edge(f64),
    /// a thing of the list, since when
    List(Act, f64),
    Track(Id, f32, f32),
    /// letters are chosen in what is typed
    Words,
    /// an item, where the mouse took it, and how far below its top
    Item(Id, f64, f32),
    /// the handle of a matrix: its rows and columns now
    Matrix(usize, usize),
}

/// what only the window itself can do
#[derive(Clone, PartialEq, Debug)]
pub enum Want {
    Close,
    /// true: under another name
    Save(bool),
    Open,
    New,
    Copy(String),
    Link(String),
    Picture(Id),
}
/// what waits for the answer to "save the changes?"
#[derive(Clone, Copy, PartialEq, Debug)]
enum Then {
    Close,
    Open,
    New,
}

pub struct Desk {
    pub panel: Panel,
    pub doc: Doc,
    pub scale: f64,
    pub window: (u32, u32),
    /// left, right, the middle of the height, and how much longer a unit is upwards than to the side: at first and now. The graph keeps its width,
    /// the window decides how much of its height is seen. On axes of powers these are the powers
    first: [f64; 4],
    /// of the 3D calculator: what the box showed and how it was turned at first; when it was turned on last
    first_box: Option<([f64; 6], [f64; 9])>,
    spun: f64,
    view: [f64; 4],
    mouse: (f64, f64),
    /// where the button went down
    from: (f64, f64),
    held: Held,
    /// the picture has to be made again
    pub again: bool,
    /// the graph is another one: what is kept beside it by the places of its items is no longer true
    pub other: bool,
    /// how long clicks took, in milliseconds
    pub clicks: Vec<f64>,
    pub wants: Vec<Want>,
    then: Option<Then>,
    pub hand: Hand,
    shift: bool,
    /// when the view last changed
    viewed: f64,
    /// a point is being dragged
    dragged: bool,
    /// nothing is typed into, but a key would go to the chosen item
    ready: bool,
    /// something of the paper moves by itself
    glides: bool,
    /// milliseconds since the window was opened; when the cursor last changed, since when the mouse rests
    pub time: f64,
    /// the matrix whose handle is held: where, and as it was
    pulled: Option<(Place, Field)>,
    blinked: f64,
    rests: f64,
    /// sliders on their way: where they are, before their steps round it
    plays: HashMap<Id, f64>,
    ran: f64,
    /// when the metronome began to swing
    swings: Option<f64>,
    /// the slider that is held was moved: a step to take back
    slid: bool,
    /// the picture that is chosen is for this state of an item: "hoveredImage"
    state_of_picture: Option<&'static str>,
}

/// where the cursor goes
#[derive(Clone, Copy, PartialEq)]
enum At {
    Start,
    End,
    All,
    Spot(f32, f32),
}

/// values that change how something looks and not what it is: no formula has to be read again for them
fn looks(path: &str) -> bool {
    let key = path.rsplit('/').next().unwrap_or("");
    let first = path.split('/').next().unwrap_or("");
    !path.starts_with("columns/") && !path.starts_with("regression/") && (matches!(key, "color" | "lineStyle" | "pointStyle" | "__stashed_V12PointStyle" | "title" | "text" | "name" | "collapsed" | "labelOrientation" | "label" | "lines" | "points" | "fill" | "loopMode" | "animationPeriod" | "isPlaying" | "playDirection"
        | "suppressTextOutline" | "pointOutline" | "displayEvaluationAsFraction" | "dragMode" | "description" | "draggable") || first == "slider" && matches!(key, "min" | "max" | "step" | "hardMin" | "hardMax"))
}

impl Desk {
    pub fn new(state: &Json, g: &mut Graph, panel: bool) -> Desk {
        let doc = Doc::new(state);
        let mut d = Desk { panel: Panel::new(&doc, panel), doc, scale: 1.0, window: (0, 0), first: [0.0; 4], first_box: g.space.as_ref().map(|s| (s.view, s.turn)), spun: 0.0, view: [0.0; 4], mouse: (-1.0, -1.0), from: (0.0, 0.0), held: Held::Nothing, again: true, other: false, clicks: vec![], wants: vec![], then: None, hand: Hand::default(), shift: false, viewed: f64::NEG_INFINITY, dragged: false, ready: false, glides: false,
            pulled: None, time: 0.0, blinked: 0.0, rests: 0.0, plays: HashMap::new(), ran: 0.0, swings: None, slid: false, state_of_picture: None };
        d.first = d.saved_view();
        d.view = d.first;
        d.around(g);
        d.panel.ui.playing = state["expressions"]["ticker"]["playing"] == true;
        d.panel.ui.swing = crate::menus::LEANS;
        d.doc.loaded(g);
        d
    }
    /// another graph in this window
    pub fn open(&mut self, g: &mut Graph, state: &Json) -> Result<(), String> {
        let doc = Doc::new(state);
        let list: Vec<&Json> = doc.list.iter().map(|e| &**e).collect();
        let new = Graph::of(&doc.head, &list, g.size)?;
        let (options, watch) = (std::mem::take(&mut g.options), g.watch);
        *g = new;
        (g.options, g.watch) = (options, watch);
        self.doc = doc;
        self.doc.loaded(g);
        let ui = &mut self.panel.ui;
        (ui.focus, ui.chosen, ui.menu, ui.edit, ui.search, ui.limits) = (None, None, None, false, None, None);
        (ui.whole, ui.sideways, ui.errors, ui.failed) = Default::default();
        ui.playing = state["expressions"]["ticker"]["playing"] == true;
        (ui.idle, ui.ticker_at) = (None, None);
        self.first = self.saved_view();
        self.first_box = g.space.as_ref().map(|s| (s.view, s.turn));
        self.view = self.first;
        self.hand.clear();
        self.plays.clear();
        self.panel.renew(&self.doc);
        (self.other, self.again) = (true, true);
        self.fit(g);
        Ok(())
    }

    /// Items take the places of those with the same ids, others come behind the last one; everything else keeps the value it has now.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn replace(&mut self, g: &mut Graph, items: Vec<Json>) {
        self.begin(g, "");
        self.leave(g);
        for mut e in items {
            if let Some(i) = e["id"].as_str().and_then(|id| self.doc.find(id)) {
                self.doc.put(i, &[], e);
                continue;
            }
            if !e["id"].is_string() {
                e["id"] = json!(self.doc.new_id());
            }
            self.doc.insert(self.doc.list.len(), e);
        }
        self.load(g);
    }
    /// with the list, or without it: then the buttons at the right edge stay (as with a folded list), or go too
    pub fn shows(&mut self, g: &mut Graph, list: bool, buttons: bool) {
        self.leave(g);
        self.choose(None);
        self.panel.ui.menu = None;
        self.hand.clear();
        (self.panel.open, self.panel.gone, self.panel.tab) = (list, !list, list || buttons);
        (g.options["trace"], g.options["pointsOfInterest"]) = (true.into(), true.into());
        self.around(g);
        self.panel.touch();
        self.fit(g);
    }

    // ---------------------------------------------------------------- what of the graph is seen

    fn saved_view(&self) -> [f64; 4] {
        self.view_of(look::saved(&self.doc.head["graph"], self.sizes()))
    }
    fn log(&self) -> [bool; 2] {
        ["xAxisScale", "yAxisScale"].map(|k| self.doc.head["graph"][k] == "logarithmic")
    }
    /// one unit up as long as one to the side
    fn even(&self) -> f64 {
        let long = |log: bool| if log { look::DECADE } else { 1.0 };
        let log = self.log();
        let (w, h) = self.sizes();
        h / w * long(log[0]) / long(log[1])
    }
    fn view_of(&self, v: look::Area) -> [f64; 4] {
        let r = look::ruler(v, self.log());
        [r[0], r[1], (r[2] + r[3]) / 2.0, (r[3] - r[2]) / (r[1] - r[0]) / self.even()]
    }
    fn area(&self) -> look::Area {
        let [left, right, middle, stretch] = self.view;
        let half = (right - left) / 2.0 * self.even() * stretch;
        look::off_ruler([left, right, middle - half, middle + half], self.log())
    }
    pub fn locked(&self) -> bool {
        self.doc.head["graph"]["userLockedViewport"] == true
    }
    /// the size of the graph alone, in pixels of the screen
    pub fn paper(&self) -> (u32, u32) {
        let (_, w, h) = self.panel.paper(self.window, self.scale);
        (w.max(1), h.max(1))
    }
    fn sizes(&self) -> (f64, f64) {
        let (w, h) = self.paper();
        (w as f64 / self.scale, h as f64 / self.scale)
    }
    pub fn resize(&mut self, g: &mut Graph, window: (u32, u32), scale: f64) {
        let first = self.window.0 == 0;
        (self.window, self.scale) = (window, scale);
        if first {
            // now it is known how long a unit is in both directions
            self.first = self.saved_view();
            self.view = self.first;
        }
        self.fit(g);
    }
    /// the graph as large as its part of the window
    fn fit(&mut self, g: &mut Graph) {
        self.hand.stop();
        g.see(self.area(), self.sizes());
        self.again = true;
    }
    pub fn moved(&self) -> bool {
        !self.locked() && self.view != self.first
    }
    /// this part of the plane is seen now, if numbers can tell its places from each other
    fn show(&mut self, g: &mut Graph, v: look::Area) -> bool {
        let r = look::ruler(v, self.log());
        let far = r.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let wide = (r[1] - r[0]).min(r[3] - r[2]);
        if self.locked() || !(wide > far * 1e-10 && wide > 1e-100 && r[1] - r[0] < 1e100 && r[3] - r[2] < 1e100) {
            return false;
        }
        self.view = self.view_of(v);
        g.see(v, g.size);
        self.again = true;
        self.panel.touch();
        true
    }
    /// The view goes into the document. Changes soon after each other are one step (measured: until it rested for a quarter of a second)
    fn keep_view(&mut self, g: &Graph) {
        self.doc.note(g);
        if self.time - self.viewed >= 250.0 { self.doc.end() }
        self.viewed = self.time;
        self.doc.begin("view");
        self.write_view();
    }
    /// the same for the box of the 3D calculator
    fn keep_box(&mut self, g: &Graph) {
        let Some(s) = &g.space else { return };
        let all = s.write();
        self.doc.note(g);
        if self.time - self.viewed >= 250.0 { self.doc.end() }
        self.viewed = self.time;
        self.doc.begin("view");
        for (k, v) in all { self.doc.put_head(&["graph", k], v) }
        self.doc.put_head(&["graph", "__v12ViewportLatexStash"], Json::Null);
        self.panel.touch();
        self.again = true;
    }
    fn write_view(&mut self) {
        let v = self.area();
        self.doc.put_head(&["graph", "viewport"], json!({ "xmin": v[0], "ymin": v[2], "xmax": v[1], "ymax": v[3] }));
        self.doc.put_head(&["graph", "squareAxes"], if (self.view[3] - 1.0).abs() < 1e-9 { Json::Null } else { json!(false) });
        self.doc.put_head(&["graph", "__v12ViewportLatexStash"], Json::Null);
    }
    /// the paper is on its way to another view: in the document it is there already
    fn send(&mut self, g: &mut Graph) {
        let Some(to) = self.hand.goal() else { return };
        self.view = self.view_of(to);
        self.keep_view(g);
        self.panel.touch();
        self.again = true;
    }
    pub fn home(&mut self, g: &mut Graph) {
        if let (Some(s), Some((view, turn))) = (&mut g.space, self.first_box) {
            (s.view, s.turn, s.speed) = (view, turn, 0.0);
            return self.keep_box(g);
        }
        if self.view != self.first {
            self.view = self.first;
            self.hand.go(g, self.area());
            self.send(g);
            self.view = self.first;
        }
    }
    /// all of these numbers seen, with room around them (measured: half as much again on both sides, and 0 where it is near)
    fn fit_to(&mut self, g: &mut Graph, x: [f64; 2], y: [f64; 2]) {
        let around = |[mut a, mut b]: [f64; 2]| {
            if a > 0.0 && b > a && a / b < 0.57 { a = 0.0 }
            if b < 0.0 && b > a && b / a < 0.57 { b = 0.0 }
            let room = if b > a { (b - a) / 2.0 } else { 1.0 };
            [a - room, b + room]
        };
        let (x, y) = (around(x), around(y));
        self.view = self.view_of([x[0], x[1], y[0], y[1]]);
        self.fit(g);
        self.keep_view(g);
    }

    /// the list brought up to date, after everything else; true if there is something new to draw
    pub fn update(&mut self, g: &mut Graph) -> bool {
        let home = if let (Some(s), Some(f)) = (&g.space, &self.first_box) { !s.locked[0] && s.view != f.0 } else { self.moved() };
        let ui = &self.panel.ui;
        self.doc.after(|| ui.chosen.as_ref().map(|c| c.to_string()));
        self.panel.update(g, &self.doc, self.window, self.scale, home)
    }
    pub fn side(&mut self) -> &mut Side {
        &mut self.panel.side
    }
    /// a place of the window in the graph; a mouse is on whole pixels of the graph
    pub fn place(&self, g: &Graph, (x, y): (f64, f64)) -> (f64, f64) {
        let v = g.viewport;
        let left = self.panel.paper(self.window, self.scale).0 as f64;
        (v[0] + ((x - left) / self.scale).floor() * (v[1] - v[0]) / g.size.0, v[3] - (y / self.scale).floor() * (v[3] - v[2]) / g.size.1)
    }

    // ---------------------------------------------------------------- changes of the document

    /// before a change: what the engine knows is written down, and the step can be taken back
    fn begin(&mut self, g: &Graph, mark: &str) {
        self.doc.sync(g);
        // several changes can come between two pictures
        let ui = &self.panel.ui;
        self.doc.after(|| ui.chosen.as_ref().map(|c| c.to_string()));
        self.doc.begin(mark);
    }
    /// the engine loads the document as it is now
    fn load(&mut self, g: &mut Graph) {
        let list: Vec<&Json> = self.doc.list.iter().map(|e| &**e).collect();
        match Graph::of(&self.doc.head, &list, g.size) {
            Ok(mut new) => {
                (new.watch, new.slow) = (g.watch, g.slow);
                // the document knows how a turning box stood when it was let go
                if let (Some(n), Some(o)) = (&mut new.space, &g.space) { if n.speed != 0.0 && n.speed == o.speed { n.turn = o.turn } }
                new.options = std::mem::take(&mut g.options);
                *g = new;
            }
            Err(e) => {
                self.doc.back(false);
                self.say(&e);
                return self.load(g);
            }
        }
        self.doc.loaded(g);
        self.panel.renew(&self.doc);
        (self.other, self.again) = (true, true);
        self.fit(g);
    }
    /// what is set for the window, not the graph
    fn around(&mut self, g: &mut Graph) {
        if !g.options.is_object() { g.options = json!({}) }
        g.options["projectorMode"] = self.panel.ui.large.into();
        g.options["invertedColors"] = self.panel.ui.contrast.into();
        g.options["lockViewport"] = self.locked().into();
        if !self.panel.tab {
            // a graph alone, as a game
            (g.options["trace"], g.options["pointsOfInterest"]) = (false.into(), false.into());
        }
        (self.other, self.again) = (true, true);
    }
    /// a value of an item or of the graph became another one: the engine learns as little as it needs
    fn learn(&mut self, g: &mut Graph, id: &str, path: &str) {
        self.again = true;
        if id.is_empty() {
            let paper = path.starts_with("graph/") && !matches!(path, "graph/degreeMode" | "graph/complex" | "graph/xAxisScale" | "graph/yAxisScale");
            if !paper {
                return self.load(g);
            }
            g.graph = self.doc.head["graph"].clone();
            g.options["lockViewport"] = self.locked().into();
            return self.panel.touch();
        }
        let Some(i) = self.doc.find(id) else { return };
        if !looks(path) || g.listed != self.doc.list.len() {
            return self.load(g);
        }
        g.items[i].json = (*self.doc.list[i]).clone();
        g.shown[i] = None;
        if path == "collapsed" { self.panel.renew(&self.doc) } else { self.panel.again(i) }
    }
    fn say(&mut self, text: &str) {
        self.panel.ui.toast = Some((text.into(), self.time + 5000.0));
        self.panel.touch();
        self.again = true;
    }

    /// what a field shows when it is opened
    fn text_of(&self, g: &Graph, p: &Place) -> String {
        if p.id.is_empty() {
            let v = g.space.as_ref().map_or(g.viewport, |s| [s.view[0], s.view[1], s.view[2], s.view[3]]);
            let side = |v: f64| crate::rows::evaluated(v, 8);
            match &*p.path {
                "graph/viewport/xmin" | "graph/viewport/min" => return side(v[0]),
                "graph/viewport/max" => return side(v[1]),
                "graph/viewport/xmax" => return side(v[1]),
                "graph/viewport/ymin" => return side(v[2]),
                "graph/viewport/ymax" => return side(v[3]),
                "graph/viewport/zmin" | "graph/viewport/zmax" => return self.doc.head["graph"]["viewport"][&p.path[15..]].as_f64().map_or(String::new(), |v| crate::rows::evaluated(v, 8)),
                "search" => return self.panel.ui.search.clone().unwrap_or_default(),
                _ => {}
            }
        }
        let mut at = if p.id.is_empty() { &*self.doc.head } else { match self.doc.find(&p.id) { Some(i) => &*self.doc.list[i], None => return String::new() } };
        for k in p.path.split('/') {
            at = k.parse::<usize>().ok().and_then(|n| at.get(n)).unwrap_or(&at[k]);
        }
        if let Some(n) = at.as_f64() { return crate::rows::evaluated(n, 8) }
        // what a picture doesn't say is there to be changed
        if at.is_null() && self.doc.find(&p.id).is_some_and(|i| self.doc.list[i]["type"] == "image") {
            match &*p.path {
                "center" => return "\\left(0,0\\right)".into(),
                "angle" => return "0".into(),
                "opacity" => return "1".into(),
                _ => {}
            }
        }
        at.as_str().unwrap_or("").to_string()
    }
    /// what is typed goes where it belongs
    fn write(&mut self, g: &mut Graph, p: &Place, text: String) {
        let path = p.path.clone();
        if &*path == "search" {
            self.panel.ui.search = Some(text);
            self.panel.renew(&self.doc);
            return;
        }
        let v = if text.is_empty() { Json::Null } else { json!(text) };
        self.begin(g, "");
        if p.id.is_empty() {
            let side = ["graph/viewport/xmin", "graph/viewport/xmax", "graph/viewport/ymin", "graph/viewport/ymax"].iter().position(|k| *k == &*path);
            let whole = ["graph/viewport/min", "graph/viewport/max"].iter().position(|k| *k == &*path);
            let number = || Graph::load(&json!({ "graph": {}, "expressions": { "list": [] } }), (100.0, 100.0)).ok()?.eval(&text).ok().map(|v| v.0.num().v()).filter(|v| v.is_finite());
            if let Some(k) = side.filter(|_| g.space.is_some()).or(whole).or(["graph/viewport/zmin", "graph/viewport/zmax"].iter().position(|k| *k == &*path).map(|k| k + 4)) {
                if let (Some(v), Some(s)) = (number(), &mut g.space) {
                    let mut all = s.view;
                    if whole.is_some() { for j in 0..3 { all[2 * j + k] = v } } else { all[k] = v }
                    if (0..3).all(|j| all[2 * j + 1] > all[2 * j]) {
                        s.view = all;
                        self.keep_box(g);
                    }
                }
                self.panel.touch();
                return;
            }
            if let Some(k) = side {
                let mut all = g.viewport;
                if let Some(v) = number() {
                    all[k] = v;
                    if all[1] > all[0] && all[3] > all[2] {
                        self.view = self.view_of(all);
                        self.fit(g);
                        self.write_view();
                    }
                }
                self.panel.touch();
                return;
            }
            let v = if path.ends_with("Step") { number().map_or(Json::Null, |n| json!(n)) } else { v };
            self.doc.put_head(&path.split('/').collect::<Vec<_>>(), v);
            return self.learn(g, "", &path);
        }
        let Some(i) = self.doc.find(&p.id) else { return };
        if let Some((c, r)) = cell(&path) {
            self.write_cell(i, c, r, &text);
        } else if let Some(key) = path.strip_prefix("slider/") {
            if let Some(hard) = match key { "min" => Some("hardMin"), "max" => Some("hardMax"), _ => None } {
                self.doc.put(i, &["slider", hard], if text.is_empty() { Json::Null } else { json!(true) });
            }
            self.doc.put(i, &["slider", key], v);
        } else if let Some((domain, key)) = path.split_once('/').filter(|d| d.0.contains("Domain")) {
            // both ends are written, the other as it is
            let other = if key == "min" { "max" } else { "min" };
            let kept = self.doc.list[i][domain][other].as_str().unwrap_or("").to_string();
            self.doc.put(i, &[domain, other], json!(kept));
            self.doc.put(i, &[domain, key], json!(text));
        } else {
            self.doc.put(i, &path.split('/').collect::<Vec<_>>(), v);
        }
        self.learn(g, &p.id, &path);
    }
    fn columns(&self, i: usize) -> usize {
        self.doc.list[i]["columns"].as_array().map_or(0, |c| c.len())
    }
    /// how many rows of a table have something in them
    fn lines(&self, i: usize) -> usize {
        self.doc.list[i]["columns"].as_array().into_iter().flatten().map(|c| c["values"].as_array().map_or(0, |v| v.len())).max().unwrap_or(0)
    }
    fn write_cell(&mut self, i: usize, c: usize, r: usize, text: &str) {
        if c >= self.columns(i) {
            if text.is_empty() {
                return;
            }
            let (id, color) = (self.doc.new_id(), self.doc.column_color(i, true));
            let mut all = self.doc.list[i]["columns"].clone();
            all.as_array_mut().unwrap().push(json!({ "id": id, "color": color, "latex": "" }));
            self.doc.put(i, &["columns"], all);
        }
        let k = c.to_string();
        if r == 0 {
            return self.doc.put(i, &["columns", &k, "latex"], json!(text));
        }
        let mut v: Vec<Json> = self.doc.list[i]["columns"][c]["values"].as_array().cloned().unwrap_or_default();
        if v.len() < r {
            v.resize(r, json!(""));
        }
        v[r - 1] = json!(text);
        while v.last().is_some_and(|l| l == "") {
            v.pop();
        }
        self.doc.put(i, &["columns", &k, "values"], if v.is_empty() { Json::Null } else { v.into() });
    }

    // ---------------------------------------------------------------- what is typed into

    fn focus(&mut self, g: &mut Graph, p: Place, at: At) {
        let same = self.panel.ui.focus.as_ref().is_some_and(|f| f.place == p);
        if !same {
            self.leave(g);
            let text = self.text_of(g, &p);
            let edit = if p.plain() { Edit::Plain(Line::new(&if &*p.path == "label" { text.replace('\n', "") } else { text.clone() })) } else {
                let mut f = Field::new(&text);
                f.words(&[self.words(g), p.words()].concat());
                Edit::Maths(f)
            };
            self.panel.ui.focus = Some(Focus { place: p.clone(), edit, scroll: 0.0 });
        }
        if !p.id.is_empty() && !matches!(&self.panel.ui.menu, Some(Menu::Style(..))) {
            self.panel.ui.menu = None;
            self.choose(Some(p.id.clone()));
        }
        let size = self.panel.field(&p).map_or(crate::rows::MATHS, |h| if let Act::Field(_, _, s) = h.act { s } else { 20.24 });
        let Some(mut f) = self.panel.ui.focus.take() else { return };
        match (&mut f.edit, at) {
            (Edit::Maths(m), At::Start) => { m.choose_all(); m.key(Key::Left, Mods::default()); }
            (Edit::Maths(m), At::End) => m.cursor_to_end(),
            (Edit::Maths(m), At::All) => m.choose_all(),
            (Edit::Maths(m), At::Spot(x, y)) => {
                // else it was set when it was drawn, moved as far as it is
                if !same {
                    m.lay(self.panel.glyphs(), size, [0.0; 4], f32::MAX, true);
                }
                m.press(x, y, false);
            }
            (Edit::Plain(l), At::Start) => (l.at, l.from) = (0, 0),
            (Edit::Plain(l), At::End) => (l.at, l.from) = (l.text.len(), l.text.len()),
            (Edit::Plain(l), At::All) => l.choose_all(),
            (Edit::Plain(l), At::Spot(x, y)) => l.press(self.panel.glyphs(), x, y, false),
        }
        self.panel.ui.focus = Some(f);
        self.wake();
        if let Some(i) = self.doc.find(&p.id) {
            self.panel.again(i);
            self.panel.reveal(g, &self.doc, i);
        }
        self.panel.touch();
    }
    /// names of functions of this graph: typed, they become one word
    fn words(&self, g: &Graph) -> Vec<String> {
        g.names.list.iter().zip(&g.defs).filter(|(n, d)| d.params.is_some() && !n.ends_with(' ')).map(|(n, _)| n.clone()).chain(crate::complain::words_of(g)).collect()
    }
    /// nothing is typed any more
    fn leave(&mut self, _g: &mut Graph) {
        if let Some(f) = self.panel.ui.focus.take() {
            if let Some(i) = self.doc.find(&f.place.id) {
                self.panel.again(i);
            }
            self.doc.end();
        }
        self.panel.ui.thumb = None;
        self.panel.ui.ring = None;
        self.panel.touch();
        self.again = true;
    }
    fn choose(&mut self, id: Option<Id>) {
        if self.panel.ui.chosen == id {
            return;
        }
        for i in [self.panel.ui.chosen.take(), id.clone()].into_iter().flatten().filter_map(|c| self.doc.find(&c)) {
            self.panel.again(i);
        }
        self.panel.ui.chosen = id;
        self.panel.touch();
    }
    /// the cursor is seen from now on
    fn wake(&mut self) {
        self.panel.ui.blink = true;
        self.blinked = self.time;
        self.again = true;
    }
    /// the field an item is typed into first
    fn door(&self, i: usize) -> Place {
        let path = match self.doc.kind(i) { "folder" => "title", "text" => "text", "table" => "columns/0/values/0", "image" => "name", _ => "latex" };
        Place::new(&self.doc.id(i), path)
    }
    /// into the item `by` rows further; behind the last a new one is made
    fn go(&mut self, g: &mut Graph, from: usize, by: isize, at: At) {
        let rows = &self.panel.rows;
        let Some(k) = rows.iter().position(|&r| r == from) else { return };
        let k = k as isize + by;
        if k < 0 {
            return;
        }
        match rows.get(k as usize) {
            Some(&i) if i < self.doc.list.len() => {
                let p = self.door(i);
                self.focus(g, p, at);
            }
            _ => self.new_item(g, "expression", Some(self.doc.list.len()), None),
        }
    }

    // ---------------------------------------------------------------- items

    fn made(&mut self, kind: &str) -> Json {
        let mut e = match kind {
            "table" => {
                let (a, b) = (self.doc.new_id(), self.doc.new_id());
                let n = self.free_number("x");
                let (c, d) = (self.doc.next_color(), self.doc.next_color());
                json!({ "type": "table", "columns": [{ "id": a, "color": c, "hidden": true, "latex": format!("x_{{{n}}}") }, { "id": b, "color": d, "latex": format!("y_{{{n}}}") }] })
            }
            "folder" => json!({ "type": "folder" }),
            "note" => json!({ "type": "text" }),
            _ => json!({ "type": "expression", "color": self.doc.next_color() }),
        };
        e["id"] = json!(self.doc.new_id());
        e
    }
    /// the first number no table of the graph has behind this letter
    fn free_number(&self, letter: &str) -> usize {
        let has = |n: usize| { let l = format!("{letter}_{{{n}}}"); self.doc.list.iter().any(|e| e["columns"].as_array().into_iter().flatten().any(|c| c["latex"] == *l) || e["residualVariable"] == *l || e["regression"]["residualVariable"] == *l || e["latex"].as_str().is_some_and(|t| t.starts_with(&l))) };
        (1..).find(|&n| !has(n)).unwrap()
    }
    /// a new item, at this place in this folder; without a place behind the chosen one, or at the top
    fn new_item(&mut self, g: &mut Graph, kind: &str, at: Option<usize>, folder: Option<Id>) {
        self.begin(g, "");
        let menu = at.is_none();
        let mut e = self.made(kind);
        let (at, folder) = match (at, self.panel.ui.chosen.as_ref().and_then(|c| self.doc.find(c))) {
            (Some(at), _) => (at, folder),
            // (out of a folder it goes to the very top)
            (None, Some(i)) if kind == "folder" => (if self.doc.folder(i).is_some() { 0 } else { self.doc.end_of(i) }, None),
            (None, Some(i)) if self.doc.kind(i) == "folder" && self.doc.list[i]["collapsed"] != true => (i + 1, Some(self.doc.id(i).as_str().into())),
            (None, Some(i)) => (self.doc.end_of(i), self.doc.list[i]["folderId"].as_str().map(Id::from)),
            (None, None) => (0, None),
        };
        // an empty line gives its place
        let (at, folder) = match self.panel.ui.chosen.as_ref().and_then(|c| self.doc.find(c)) {
            Some(i) if menu && kind != "expression" && self.doc.kind(i) == "expression" && self.doc.list[i]["latex"].as_str().unwrap_or("").is_empty() => {
                let folder = self.doc.list[i]["folderId"].as_str().filter(|_| kind != "folder").map(Id::from);
                self.doc.remove(i, i + 1);
                (i, folder)
            }
            _ => (at, folder),
        };
        if let Some(f) = folder {
            e["folderId"] = json!(&*f);
        }
        self.doc.insert(at, e);
        self.load(g);
        let p = self.door(at);
        self.focus(g, p, At::End);
    }
    /// this item becomes one of another kind
    fn turn_into(&mut self, g: &mut Graph, i: usize, kind: &str, title: Option<String>) {
        let mut e = self.made(kind);
        if let Some(f) = self.doc.list[i]["folderId"].as_str().filter(|_| kind != "folder") {
            e["folderId"] = json!(f);
        }
        if let Some(t) = title.filter(|t| !t.is_empty()) {
            e["text"] = json!(t);
        }
        self.doc.remove(i, i + 1);
        self.doc.insert(i, e);
        self.load(g);
        let p = self.door(i);
        self.focus(g, p, At::End);
    }
    fn delete(&mut self, g: &mut Graph, i: usize, on: bool) {
        self.begin(g, "");
        let chosen = self.panel.ui.chosen.as_ref().and_then(|c| self.doc.find(c));
        let end = self.doc.end_of(i);
        let back = self.panel.rows.iter().position(|&r| r == i).and_then(|k| k.checked_sub(1)).map(|k| self.panel.rows[k]);
        let gone = chosen.is_some_and(|c| (i..end).contains(&c));
        // typing goes on in the item before it
        let on = on || gone && self.typing();
        if gone {
            self.leave(g);
            self.panel.ui.chosen = None;
        }
        self.panel.ui.menu = None;
        self.doc.remove(i, end);
        if self.doc.list.is_empty() {
            let e = self.made("expression");
            self.doc.insert(0, e);
        }
        self.load(g);
        if on {
            let p = self.door(back.unwrap_or(0).min(self.doc.list.len() - 1));
            self.focus(g, p, At::End);
        }
    }
    fn make_table(&mut self, g: &mut Graph, i: usize) {
        let Some(what) = table_of(g, i) else { return };
        self.begin(g, "");
        let mut e = self.made("table");
        e["columns"][1]["color"] = self.doc.list[i]["color"].clone();
        let mut at = i + 1;
        let (x, y) = match what {
            Tabled::Curve(y) => {
                e["columns"][0]["values"] = json!(["-2", "-1", "0", "1", "2"]);
                ("x".to_string(), y)
            }
            Tabled::Named(name) => (format!("{name}.x"), format!("{name}.y")),
            // the table stands in the place of the points
            Tabled::Points(all) => {
                for k in 0..2 {
                    e["columns"][k]["values"] = all.iter().map(|p| json!(p[k])).collect();
                }
                if self.doc.list[i]["lines"] == true {
                    e["columns"][1]["lines"] = json!(true);
                }
                at = i;
                ("x".into(), "y".into())
            }
        };
        (e["columns"][0]["latex"], e["columns"][1]["latex"]) = (json!(x), json!(y));
        let named = x.ends_with(".x");
        if let Some(f) = self.doc.list[i]["folderId"].as_str() {
            e["folderId"] = json!(f);
        }
        // it is there to be written in: the list is no longer edited
        self.panel.ui.edit = false;
        self.doc.insert(at, e);
        if at == i {
            self.doc.remove(i + 1, i + 2);
        }
        self.load(g);
        self.panel.all_again();
        if named {
            let id: Id = self.doc.id(at).as_str().into();
            self.choose(Some(id));
        } else {
            let p = self.door(at);
            self.focus(g, p, At::End);
        }
    }
    fn add_sliders(&mut self, g: &mut Graph, i: usize, names: Vec<String>) {
        self.begin(g, "");
        for (k, n) in names.iter().enumerate() {
            let mut e = self.made("expression");
            (e["latex"], e["hidden"]) = (json!(format!("{n}=1")), json!(true));
            if let Some(f) = self.doc.list[i]["folderId"].as_str() {
                e["folderId"] = json!(f);
            }
            self.doc.insert(i + 1 + k, e);
        }
        self.load(g);
    }

    /// values that belong together, as one step
    fn put(&mut self, g: &mut Graph, id: &str, all: Vec<(&'static str, Json)>) {
        self.begin(g, "");
        for (path, v) in &all {
            let parts: Vec<&str> = path.split('/').collect();
            if id.is_empty() {
                self.doc.put_head(&parts, v.clone());
                continue;
            }
            let Some(i) = self.doc.find(id) else { return };
            // kinds of points that older graphs don't know stand under another name
            if parts.last() == Some(&"pointStyle") {
                let old = matches!(v.as_str(), Some("POINT" | "OPEN" | "CROSS"));
                let base = &parts[..parts.len() - 1];
                let at = |k| { let mut p = base.to_vec(); p.push(k); p };
                self.doc.put(i, &at("pointStyle"), if old && v != "POINT" { v.clone() } else { Json::Null });
                self.doc.put(i, &at("__stashed_V12PointStyle"), if old { Json::Null } else { v.clone() });
                continue;
            }
            self.doc.put(i, &parts, if v == "SOLID" { Json::Null } else { v.clone() });
            // points of a table that aren't there can't be dragged
            if parts.len() > 1 && parts[0] == "columns" && parts.last() == Some(&"points") && v == false {
                self.doc.put(i, &[parts[0], parts[1], "dragMode"], Json::Null);
            }
            // without an end there are none in it
            if *path == "slider/loopMode" && v == "PLAY_INDEFINITELY" {
                for (k, v) in [("min", json!("")), ("max", json!("")), ("hardMin", Json::Null), ("hardMax", Json::Null)] { self.doc.put(i, &["slider", k], v) }
            }
            // an item none of whose parts is drawn is hidden
            if matches!(*parts.last().unwrap(), "lines" | "points" | "fill") && v.is_boolean() {
                self.settle_parts(g, i, &parts, v == true);
            }
        }
        for (path, _) in &all {
            self.learn(g, id, path);
        }
        if all.iter().any(|p| p.0.ends_with("lines") || p.0.ends_with("points") || p.0.ends_with("fill") || p.0 == "hidden") {
            self.load(g);
        }
    }
    fn settle_parts(&mut self, g: &mut Graph, i: usize, parts: &[&str], on: bool) {
        let base = &parts[..parts.len() - 1];
        let mut e = &*self.doc.list[i];
        for k in base {
            e = k.parse::<usize>().ok().and_then(|n| e.get(n)).unwrap_or(&e[*k]);
        }
        let drawn = crate::menus::parts(g, &self.doc, i);
        let some = drawn.iter().any(|&(p, usual)| e[p].as_bool().unwrap_or(usual));
        let mut path = base.to_vec();
        path.push("hidden");
        if on || !some {
            self.doc.put(i, &path, if some { Json::Null } else { json!(true) });
        }
    }
    fn hide(&mut self, g: &mut Graph, i: usize, column: usize) {
        self.begin(g, "");
        let to = |hidden: bool| if hidden { Json::Null } else { json!(true) };
        if self.doc.kind(i) == "table" {
            let c = column.to_string();
            self.doc.put(i, &["columns", &c, "hidden"], to(self.doc.list[i]["columns"][column]["hidden"] == true));
            return self.load(g);
        }
        // an item none of whose parts is drawn gets them back
        let parts = crate::menus::parts(g, &self.doc, i);
        let none = !parts.is_empty() && !parts.iter().any(|&(p, usual)| self.doc.list[i][p].as_bool().unwrap_or(usual));
        let hidden = self.doc.list[i]["hidden"] == true || none;
        self.doc.put(i, &["hidden"], to(hidden));
        if none {
            for (p, _) in parts { self.doc.put(i, &[p], Json::Null) }
            return self.load(g);
        }
        g.items[i].json = (*self.doc.list[i]).clone();
        g.hide(i, !hidden);
        g.items[i].json = (*self.doc.list[i]).clone();
        self.panel.again(i);
        self.again = true;
    }

    // ---------------------------------------------------------------- sliders

    fn slide(&mut self, g: &mut Graph, id: &str, from: f32, to: f32) {
        let part = (self.mouse.0 / self.scale - from as f64) / (to - from) as f64;
        if id == crate::menus3::BEND {
            let bend = crate::menus3::bend_at(part);
            if let Some(s) = g.space.as_mut().filter(|s| s.bend != bend) {
                s.bend = bend;
                if !self.slid {
                    self.begin(g, "");
                    self.slid = true;
                }
                // (the usual one isn't written down)
                self.doc.put_head(&["graph", "perspectiveDistortion"], if bend == 1.0 { Json::Null } else { json!(bend) });
                self.panel.touch();
                self.again = true;
            }
            self.doc.open = self.slid;
            return;
        }
        let Some(i) = self.doc.find(id) else { return };
        self.slide_to(g, i, part, (to - from) as f64);
        self.doc.open = self.slid;
    }
    fn slide_to(&mut self, g: &mut Graph, i: usize, part: f64, pixels: f64) {
        let Some(s) = g.slider(i) else { return };
        let v = s.at(part, pixels);
        if !self.slid && v.v() != s.now {
            self.begin(g, "");
            self.slid = true;
        }
        self.give(g, i, &s, v);
    }
    /// a slider's number becomes another one
    fn give(&mut self, g: &mut Graph, i: usize, s: &crate::frame::Slider, v: crate::num::Num) {
        if v.v() == s.now {
            return;
        }
        if s.def == u32::MAX {
            // y=2: a line, no name
            let name = self.doc.list[i]["latex"].as_str().unwrap_or("y").trim()[..1].to_string();
            self.doc.put(i, &["latex"], json!(format!("{name}={}", crate::print::latex(&Val::Num(v)))));
            self.load(g);
        } else {
            g.write(vec![(s.def, Val::Num(v))]);
        }
        self.again = true;
    }
    /// The sliders that move on their own, so many milliseconds further. Measured: once along in 4 s at speed 1; the ones that go on for ever by one step
    /// (or by 1) a second.
    fn run_sliders(&mut self, g: &mut Graph, dt: f64) {
        for i in 0..self.doc.list.len() {
            let e = self.doc.list[i].clone();
            if e["slider"]["isPlaying"] != true {
                continue;
            }
            let Some(s) = g.slider(i) else { continue };
            let id: Id = self.doc.id(i).as_str().into();
            let speed = 4000.0 / e["slider"]["animationPeriod"].as_f64().filter(|p| *p > 0.0).unwrap_or(4000.0);
            // somebody else gave it another value
            let was = self.plays.get(&id).copied().filter(|p| (s.fit(*p).v() - s.now).abs() <= (s.to - s.from).abs() * 0.01 + 1e-9).unwrap_or(s.now);
            let wide = s.to - s.from;
            let back = e["slider"]["playDirection"] == -1;
            let mut p = was;
            match e["slider"]["loopMode"].as_str() {
                Some("PLAY_INDEFINITELY") => p += s.step.unwrap_or(1.0) * speed * dt / 1000.0,
                Some("LOOP_FORWARD") => {
                    p += wide * speed * dt / 4000.0;
                    if p > s.to && wide > 0.0 { p = s.from + (p - s.to) % wide }
                }
                Some("PLAY_ONCE") => p = (p + wide * speed * dt / 4000.0).min(s.to),
                _ => {
                    p += wide * speed * dt / 4000.0 * if back { -1.0 } else { 1.0 };
                    let turned = if back { p < s.from } else { p > s.to };
                    if turned && wide > 0.0 {
                        p = if back { 2.0 * s.from - p } else { 2.0 * s.to - p }.clamp(s.from, s.to);
                        self.doc.put(i, &["slider", "playDirection"], if back { Json::Null } else { json!(-1) });
                        g.items[i].json = (*self.doc.list[i]).clone();
                    }
                }
            }
            self.plays.insert(id, p);
            let endless = e["slider"]["loopMode"] == "PLAY_INDEFINITELY";
            let v = if endless && s.step.is_none() || s.step.is_some() { s.fit(p) } else { s.at((p - s.from) / wide, 240.0) };
            let v = if endless && s.step.is_none() { crate::print::literal_or_float((p * 1000.0).round() / 1000.0) } else { v };
            self.give(g, i, &s, v);
        }
    }
    fn plays(&self, i: usize) -> bool {
        self.doc.list[i]["slider"]["isPlaying"] == true
    }
    fn play(&mut self, g: &mut Graph, i: usize) {
        let on = self.plays(i);
        let id = self.doc.id(i);
        // at the end of a way that is gone once it begins anew
        if on && self.doc.list[i]["slider"]["loopMode"] == "PLAY_ONCE" {
            if let Some(s) = g.slider(i).filter(|s| s.now >= s.to) {
                self.plays.remove(id.as_str());
                return self.give(g, i, &s, s.fit(s.from));
            }
        }
        self.plays.remove(id.as_str());
        self.put(g, &id, vec![("slider/isPlaying", if on { Json::Null } else { json!(true) })]);
        self.ran = self.time;
        self.panel.ui.thumb = None;
    }

    // ---------------------------------------------------------------- the mouse

    pub fn press(&mut self, g: &mut Graph) {
        let at = self.mouse;
        self.from = at;
        let (x, y) = ((at.0 / self.scale) as f32, (at.1 / self.scale) as f32);
        self.again = true;
        self.panel.ui.tip = None;
        self.panel.ui.mouse = (x, y, true);
        if self.on_keypad(g, x, y) {
            self.held = Held::Nothing;
            return;
        }
        let hit = self.panel.hit(at.0, at.1).cloned();
        let Some(h) = hit else {
            // the graph: whatever was open closes
            if self.panel.tab {
                self.leave(g);
                self.panel.ui.menu = None;
            }
            self.doc.note(g);
            self.held = Held::Paper;
            if g.space.is_some() {
                let (at, size) = (self.on_paper(at), g.size);
                g.space.as_mut().unwrap().take(at, size, self.time);
                return self.choose(None);
            }
            self.know_chosen();
            let did = self.hand.press(g, self.on_paper(at), self.shift);
            if self.panel.tab {
                let id = |d: &Desk, i: Option<usize>| i.map(|i| Id::from(d.doc.id(i).as_str()));
                match self.hand.held() {
                    // nothing there
                    Touch::Paper => self.choose(None),
                    Touch::Item => {
                        let chosen = id(self, self.hand.chosen().map(|i| if i < g.listed { i } else { g.items[i].json["table"].as_u64().unwrap_or(0) as usize }));
                        if let Some(i) = chosen.as_ref().and_then(|c| self.doc.find(c)).filter(|_| chosen != self.panel.ui.chosen) { self.panel.show(i) }
                        self.choose(chosen);
                    }
                    Touch::Thing => {}
                }
            }
            self.ready = true;
            self.follow(g, did);
            return;
        };
        // a press outside of a menu closes it
        let floats = matches!(self.panel.ui.menu, Some(Menu::Keys | Menu::Ask));
        if let (Some(m), false) = (self.panel.ui.menu.clone(), floats) {
            if !self.panel.in_menu(x, y) {
                let own = match &m { Menu::Plus => h.act == Act::Plus, Menu::Settings => h.act == Act::Wrench, Menu::Modes(id) => h.act == Act::Modes(id.clone()) || h.act == Act::Play(id.clone()), Menu::Style(id, c) => h.act == Act::Icon(id.clone(), *c), Menu::Numbers(id, n) => h.act == Act::Numbers(id.clone(), *n), Menu::Fitting(id, n) => h.act == Act::Fitting(id.clone(), *n), _ => false };
                if !own {
                    self.panel.ui.menu = None;
                    self.panel.touch();
                }
            }
        }
        if self.panel.in_menu(x, y) {
            self.panel.ui.stop = (h.act != Act::Nothing).then(|| (h.name.clone(), false));
            // a field is left for whatever is pressed
            if self.sign_of().is_some() && !matches!(h.act, Act::Nothing | Act::Field(..) | Act::Index(_)) { self.leave(g) }
        }
        let knob = matches!(h.act, Act::Knob(..));
        self.held = match h.act {
            Act::Field(p, o, _) => {
                self.focus(g, p, At::Spot(x - o[0], y - o[1]));
                Held::Words
            }
            Act::Track(id, from, to) | Act::Knob(id, from, to) => {
                self.leave(g);
                // (its row is chosen when the mouse lets go)
                self.choose(None);
                self.slid = false;
                if let Some(i) = self.doc.find(&id).filter(|&i| self.plays(i)) {
                    self.begin(g, "");
                    self.slid = true;
                    self.doc.put(i, &["slider", "isPlaying"], Json::Null);
                    g.items[i].json = (*self.doc.list[i]).clone();
                }
                self.panel.ui.thumb = Some((id.clone(), true));
                // the knob keeps its place under the mouse
                let (mut from, mut to) = (from, to);
                if let Some(s) = g.space.as_ref().filter(|_| knob && &*id == crate::menus3::BEND) {
                    let off = x - (from + (to - from) * crate::menus3::part_of(s.bend) as f32);
                    (from, to) = (from + off, to + off);
                } else if let Some(s) = self.doc.find(&id).and_then(|i| g.slider(i)).filter(|_| knob) {
                    let part = if s.to > s.from { ((s.now - s.from) / (s.to - s.from)).clamp(0.0, 1.0) as f32 } else { 0.0 };
                    let off = x - (from + (to - from) * part);
                    (from, to) = (from + off, to + off);
                } else {
                    self.slide(g, &id, from, to);
                }
                if let Some(i) = self.doc.find(&id) {
                    self.panel.again(i);
                }
                Held::Track(id, from, to)
            }
            Act::Matrix(p, rows, columns) => {
                if let Some(Focus { edit: Edit::Maths(m), .. }) = &mut self.panel.ui.focus {
                    // the cursor goes into the last cell
                    m.resize(rows, columns);
                    self.pulled = Some((p, m.clone()));
                }
                self.panel.ui.pulled = true;
                self.see_focus();
                Held::Matrix(rows, columns)
            }
            Act::Edge => Held::Edge(self.panel.pixels(self.window.0, self.scale) as f64 - at.0),
            Act::Grip(id) => {
                let top = self.doc.find(&id).and_then(|i| self.panel.row_at(&self.doc, i)).map_or(y, |r| r[0]);
                Held::Item(id, at.1, y - top)
            }
            act => Held::List(act, self.time),
        };
    }

    /// the keypad was brought up or put away
    fn keypad_turned(&mut self, g: &mut Graph) {
        self.panel.ui.menu = None;
        if self.panel.ui.keypad.open && !self.panel.ui.keys() {
            // the item that is chosen, else the first one with a formula
            let formula = |d: &Doc, i: &usize| d.kind(*i) == "expression";
            let chosen = self.panel.ui.chosen.as_ref().and_then(|c| self.doc.find(c)).filter(|i| formula(&self.doc, i));
            if let Some(i) = chosen.or_else(|| self.panel.rows.iter().copied().find(|i| *i < self.doc.list.len() && formula(&self.doc, i))) {
                let id = Id::from(self.doc.id(i).as_str());
                self.focus(g, Place::new(&id, "latex"), At::End);
            }
        }
        self.reveal_focus(g);
    }
    /// a press on the keypad, if it was one
    fn on_keypad(&mut self, g: &mut Graph, x: f32, y: f32) -> bool {
        let Some((w, h, shown)) = self.panel.keypad() else { return false };
        // menus lie over it
        if self.panel.in_menu(x, y) {
            return false;
        }
        let was = self.panel.ui.keypad.functions;
        let hit = self.panel.ui.keypad.press(x, y, w, h, shown);
        if hit.is_some() || was != self.panel.ui.keypad.functions {
            self.panel.touch();
        }
        match hit {
            None => return false,
            Some(keypad::Hit::Kept) => {}
            Some(keypad::Hit::Turned) => {
                self.keypad_turned(g);
            }
            Some(keypad::Hit::Types(t)) => {
                let Some(mut f) = self.panel.ui.focus.take() else { return true };
                let place = f.place.clone();
                let (said, text) = match &mut f.edit { Edit::Maths(x) => { let said = t.into(x); (said, x.latex()) } Edit::Plain(_) => return true };
                self.panel.ui.focus = Some(f);
                self.wake();
                self.see_focus();
                // as with the arrow keys: no way out of a formula to the side
                if !(matches!(said, Said::Left | Said::Right) && cell(&place.path).is_none()) {
                    self.said(g, place, said, text, Mods::default());
                }
            }
        }
        true
    }
    fn reveal_focus(&mut self, g: &mut Graph) {
        if let Some(i) = self.panel.ui.focus.as_ref().and_then(|f| self.doc.find(&f.place.id)) {
            self.panel.reveal(g, &self.doc, i);
        }
    }

    /// the button came up; what a click did, if there was one
    pub fn release(&mut self, g: &mut Graph) -> Option<Done> {
        let at = self.mouse;
        self.again = true;
        if self.panel.ui.mouse.2 {
            self.panel.ui.mouse.2 = false;
            if let Some((w, h, shown)) = self.panel.keypad() {
                let (x, y, _) = self.panel.ui.mouse;
                if self.panel.ui.keypad.has(x, y, w, h, shown) { self.panel.touch() }
            }
        }
        if self.panel.ui.pulled {
            self.panel.ui.pulled = false;
            self.pulled = None;
            if let Some(Focus { edit: Edit::Maths(m), .. }) = &mut self.panel.ui.focus {
                m.behind_matrix();
            }
            self.see_focus();
        }
        match std::mem::replace(&mut self.held, Held::Nothing) {
            Held::Paper if g.space.is_some() => {
                g.space.as_mut().unwrap().let_go(self.time);
                self.keep_box(g);
                None
            }
            Held::Paper => {
                let did = self.hand.release(g, self.on_paper(at), self.shift);
                if std::mem::replace(&mut self.dragged, false) {
                    // who asked to be told of changes hears where it stands now
                    self.doc.version += 1;
                }
                self.again = true;
                self.follow(g, did).1
            }
            Held::Track(id, ..) => {
                self.doc.open = false;
                if &*id == crate::menus3::BEND { return None }
                self.choose(Some(id.clone()));
                self.panel.ui.thumb = Some((id.clone(), false));
                if let Some(i) = self.doc.find(&id) {
                    self.panel.again(i);
                }
                None
            }
            Held::Item(id, ..) => {
                        self.drop_item(g, &id);
                None
            }
            Held::List(act, _) if self.panel.hit(at.0, at.1).is_some_and(|h| h.act == act) => self.act(g, act),
            _ => None,
        }
    }
    /// a click at a place of the graph
    pub fn click(&mut self, g: &mut Graph, x: f64, y: f64) -> Done {
        self.clicked(g, |g| g.click(x, y).1)
    }
    fn clicked(&mut self, g: &mut Graph, act: impl FnOnce(&mut Graph) -> Done) -> Done {
        let start = Instant::now();
        self.doc.note(g);
        let done = act(g);
        if !done.writes.is_empty() {
            self.doc.begin("");
        }
        self.clicks.push(start.elapsed().as_secs_f64() * 1e3);
        self.again = true;
        done
    }
    /// a place of the window on the paper; a mouse is on whole pixels of it
    fn on_paper(&self, (x, y): (f64, f64)) -> [f64; 2] {
        let left = self.panel.paper(self.window, self.scale).0 as f64;
        [((x - left) / self.scale).floor(), (y / self.scale).floor()]
    }
    /// formulas that the mouse wrote in the graph are in the document too
    fn typed(&mut self, g: &Graph, all: Vec<crate::grips::Rewritten>) {
        for (i, key, text) in all {
            if key == "latex" {
                // an older value of that name would be written over it
                self.doc.sync(g);
            }
            self.doc.put(i, &[key], text.into());
            self.panel.again(i);
        }
        self.again = true;
    }
    /// what `Hand` says is to be done
    fn follow(&mut self, g: &mut Graph, did: Did) -> (Cursor, Option<Done>) {
        if let Some(v) = did.view {
            if self.show(g, v) { self.keep_view(g) }
        }
        if let Some((i, to)) = did.drag {
            if !std::mem::replace(&mut self.dragged, true) {
                self.doc.begin("");
            }
            let typed = g.drag(i, to);
            self.typed(g, typed);
        }
        if let Some((grip, to)) = did.pull {
            if !std::mem::replace(&mut self.dragged, true) {
                self.doc.begin("");
            }
            let typed = g.pull(grip, to);
            self.typed(g, typed);
        }
        let done = did.act.map(|(i, k)| self.clicked(g, |g| g.click_on(i, k)));
        let cursor = match did.cursor {
            mouse::Cursor::Plain => Cursor::Plain,
            mouse::Cursor::Hand => Cursor::Hand,
            mouse::Cursor::Move => Cursor::Move,
            mouse::Cursor::Across => Cursor::Edge,
            mouse::Cursor::Up => Cursor::Up,
            mouse::Cursor::Both => Cursor::Both,
        };
        (cursor, done)
    }
    /// the paper shows the points of the chosen item
    fn know_chosen(&mut self) {
        if self.panel.tab {
            self.hand.choose(self.panel.ui.chosen.as_ref().and_then(|c| self.doc.find(c)));
        }
    }
    /// before the graph is drawn: what the mouse shows on it
    pub fn marks(&mut self, g: &mut Graph, scene: &mut crate::scene::Scene) {
        self.know_chosen();
        let failed = &self.panel.ui.failed;
        self.hand.missing = if failed.is_empty() { vec![] } else { (0..g.items.len()).filter(|&i| g.items[i].kind == crate::graph::Kind::Image && g.items[i].json["image_url"].as_str().is_some_and(|u| failed.contains(u))).collect() };
        scene.marks = self.hand.marks(g);
        scene.exports = self.panel.tab;
    }
    /// after it was drawn
    pub fn drawn(&mut self, scene: &crate::scene::Scene) {
        self.hand.boxes.clone_from(&scene.noted);
        let left = self.panel.paper(self.window, self.scale).0 as f32 / self.scale as f32;
        let now: Vec<_> = scene.exported.iter().map(|(b, l)| ([left + b[2] as f32 - 15.8, b[1] as f32 + 19.6], l.as_str().into())).collect();
        if now != self.panel.ui.exports {
            self.panel.ui.exports = now;
            self.panel.touch();
            self.again = true;
        }
    }
    /// a finger is less exact than a mouse
    #[cfg(target_arch = "wasm32")]
    pub fn finger(&mut self, on: bool) {
        self.hand.finger = on;
    }
    /// the shift key goes down or up
    pub fn shift(&mut self, g: &mut Graph, down: bool) {
        if std::mem::replace(&mut self.shift, down) != down {
            self.move_to(g, self.mouse.0, self.mouse.1);
        }
    }
    fn drop_item(&mut self, g: &mut Graph, id: &Id) {
        let Some((_, _, _, before, folder)) = self.panel.ui.moving.take() else {
            // it wasn't moved: a press on the edge ends the typing and leaves the choice as it was
            return self.leave(g);
        };
        self.choose(None);
        self.panel.touch();
        let Some(i) = self.doc.find(id) else { return };
        let end = self.doc.end_of(i);
        let own = self.doc.list[i]["folderId"].as_str().map(Id::from);
        if (i..=end).contains(&before) && (own == folder || self.doc.kind(i) == "folder") {
            return;
        }
        self.begin(g, "");
        self.doc.shift(i, end, before, folder.map(|f| f.to_string()));
        self.load(g);
    }

    /// what a press on something of the list or its menus does
    pub(crate) fn act(&mut self, g: &mut Graph, act: Act) -> Option<Done> {
        let toggle = |m: &mut Option<Menu>, to: Menu| *m = if *m == Some(to.clone()) { None } else { Some(to) };
        self.panel.touch();
        // Shift, or the list being arranged: a sign shows its menu (a second press closes it, and nothing more)
        if matches!(act, Act::Icon(..) | Act::Play(_)) && (self.shift || self.panel.ui.edit) && self.sign_of().as_ref() != Some(&act) && self.open_menu(g, &act) {
            return None;
        }
        let ui = &mut self.panel.ui;
        let of = |d: &Doc, id: &Id| d.find(id);
        match act {
            Act::Matrix(..) | Act::Nothing | Act::Warning(_) | Act::Scroll | Act::Edge | Act::Grip(_) | Act::Field(..) | Act::Track(..) | Act::Knob(..) => {}
            Act::Plus => {
                toggle(&mut ui.menu, Menu::Plus);
            }
            Act::Wrench => toggle(&mut ui.menu, Menu::Settings),
            Act::Modes(id) => {
                ui.stop = Some((crate::panel::FIRST.into(), false));
                toggle(&mut ui.menu, Menu::Modes(id));
            }
            Act::Index(id) => {
                let p = Place::new(&id, "clickableInfo/latex");
                if ui.focus.as_ref().is_none_or(|f| f.place != p) { self.focus(g, p, At::End) }
                for c in "index".chars() { self.key(g, Key::Text(c.into()), Mods::default()) }
            }
            Act::State(id, key) => {
                self.state_of_picture = Some(key);
                self.wants.push(Want::Picture(id));
            }
            Act::Numbers(id, which) => toggle(&mut ui.menu, Menu::Numbers(id, which)),
            Act::Fitting(id, which) => {
                toggle(&mut ui.menu, Menu::Fitting(id.clone(), which));
                self.leave(g);
                self.choose(Some(id));
            }
            Act::Fitted(id, own) => {
                let i = of(&self.doc, &id)?;
                self.export_fit(g, i, own);
            }
            Act::Edit(id) => {
                let i = of(&self.doc, &id)?;
                self.style(g, i, 0);
            }
            Act::Wrong(..) => {}
            Act::Point(latex) => {
                self.begin(g, "");
                let mut e = self.made("expression");
                e["latex"] = json!(*latex);
                if let Some(c) = self.hand.chosen().and_then(|i| g.items[i].json["color"].as_str()) { e["color"] = json!(c) }
                self.hand.clear();
                let at = self.doc.list.len();
                self.doc.insert(at, e);
                self.load(g);
                if !self.panel.gone {
                    let p = self.door(at);
                    self.focus(g, p, At::End);
                }
            }
            Act::Diagram(id) => {
                let i = of(&self.doc, &id)?;
                self.export_diagram(g, i);
            }
            Act::Export(id, latex) => {
                let i = of(&self.doc, &id)?;
                self.export(g, i, &latex);
            }
            Act::Keys => toggle(&mut ui.menu, Menu::Keys),
            Act::CloseMenu => ui.menu = None,
            Act::More => ui.more = !ui.more,
            Act::Sides => ui.sides = !ui.sides,
            Act::Box(square) => {
                if let Some(s) = &mut g.space {
                    if square { s.square() } else { s.center() }
                    self.keep_box(g);
                }
            }
            Act::Turn(flat) => {
                if let Some(s) = &mut g.space {
                    s.turn_to(if flat { crate::menus3::FLAT } else { crate::space::TURN });
                    self.keep_box(g);
                }
            }
            Act::Undo => self.back(g, false),
            Act::Redo => self.back(g, true),
            Act::Gear => {
                ui.edit = true;
                self.leave(g);
                self.panel.all_again();
            }
            Act::Done => {
                ui.edit = false;
                ui.menu = None;
                self.panel.all_again();
            }
            Act::DeleteAll => {
                ui.edit = false;
                self.leave(g);
                self.begin(g, "");
                self.doc.clear();
                let e = self.made("expression");
                self.doc.insert(0, e);
                self.panel.ui.chosen = None;
                self.load(g);
                let p = self.door(0);
                self.focus(g, p, At::End);
            }
            Act::Objects => {
                self.panel.ui.objects = !self.panel.ui.objects;
                self.panel.renew(&self.doc);
                if self.panel.ui.objects { self.panel.top_again() }
            }
            Act::Mute => {
                ui.muted = !ui.muted;
                self.panel.all_again();
            }
            Act::Randomize => {
                use std::hash::{BuildHasher, RandomState};
                self.begin(g, "");
                let some = || RandomState::new().hash_one(Instant::now());
                self.doc.put_head(&["randomSeed"], json!(format!("{:016x}{:016x}", some(), some())));
                self.load(g);
            }
            Act::Keypad => {
                ui.keypad.open = !ui.keys();
                ui.keypad.functions = false;
                self.keypad_turned(g);
            }
            Act::FoldAway | Act::BringBack => self.turn(g),
            Act::New("image") => {
                ui.menu = None;
                self.wants.push(Want::Picture("".into()));
            }
            Act::New("ticker") => {
                ui.menu = None;
                self.begin(g, "");
                self.doc.put_head(&["expressions", "ticker"], json!({ "open": true }));
                self.load(g);
                self.focus(g, Place::new("", "expressions/ticker/handlerLatex"), At::End);
            }
            Act::New(kind) => {
                ui.menu = None;
                self.new_item(g, kind, None, None);
            }
            Act::After => {
                let n = self.doc.list.len();
                self.new_item(g, "expression", Some(n), None);
            }
            Act::Row(id) => {
                let i = of(&self.doc, &id)?;
                if matches!(self.doc.kind(i), "expression" | "text" | "folder") {
                    let p = self.door(i);
                    self.focus(g, p, At::End);
                } else {
                    self.leave(g);
                    self.choose(Some(id));
                }
            }
            Act::Icon(id, c) if ui.menu == Some(Menu::Style(id.clone(), c)) => ui.menu = None,
            Act::Play(id) if ui.menu == Some(Menu::Modes(id.clone())) => ui.menu = None,
            Act::Icon(id, c) => {
                let i = of(&self.doc, &id)?;
                if c == crate::below::FITTED && !self.panel.ui.edit {
                    let hidden = self.doc.list[i]["regression"]["hidden"] == true;
                    self.put(g, &id, vec![("regression/hidden", json!(!hidden))]);
                    self.choose(Some(id));
                } else {
                    self.hide(g, i, c);
                    if self.doc.kind(i) == "image" { self.choose(Some(id)) }
                }
            }
            Act::Caret(id) => {
                let i = of(&self.doc, &id)?;
                let closed = self.doc.list[i]["collapsed"] == true;
                self.put(g, &id, vec![("collapsed", if closed { Json::Null } else { json!(true) })]);
            }
            Act::Delete(id) => {
                let i = of(&self.doc, &id)?;
                self.delete(g, i, false);
            }
            Act::Duplicate(id) => {
                let i = of(&self.doc, &id)?;
                self.begin(g, "");
                self.doc.double(i);
                self.load(g);
            }
            Act::MakeTable(id) => {
                let i = of(&self.doc, &id)?;
                self.make_table(g, i);
            }
            Act::Picture(id) => {
                self.state_of_picture = None;
                self.wants.push(Want::Picture(id));
            }
            Act::Retry(id) => {
                let i = of(&self.doc, &id)?;
                if let Some(url) = self.doc.list[i]["image_url"].as_str() { self.panel.ui.failed.remove(url); }
                self.panel.all_again();
                self.other = true;
            }
            Act::Play(id) => {
                let i = of(&self.doc, &id)?;
                self.play(g, i);
            }
            Act::Faster(id, up) => {
                let i = of(&self.doc, &id)?;
                let now = 4000.0 / self.doc.list[i]["slider"]["animationPeriod"].as_f64().unwrap_or(4000.0);
                let all = crate::menus::SPEEDS;
                let to = if up { all.iter().copied().find(|s| *s > now * 1.001) } else { all.iter().copied().rfind(|s| *s < now * 0.999) }?;
                self.put(g, &id, vec![("slider/animationPeriod", if to == 1.0 { Json::Null } else { json!(4000.0 / to) })]);
            }
            Act::Limits(id) => {
                let i = of(&self.doc, &id)?;
                self.panel.ui.limits = Some(id.clone());
                self.panel.again(i);
                let maximum = self.mouse.0 / self.scale > self.panel.pixels(self.window.0, self.scale) as f64 / self.scale / 2.0;
                self.focus(g, Place::new(&id, if maximum { "slider/max" } else { "slider/min" }), At::All);
            }
            Act::AddSlider(id, name) if id.is_empty() => {
                // for the ticker: at the top of the list. What only its time needs begins at 0 and doesn't go below
                let says = self.panel.ui.ticker.clone();
                self.begin(g, "");
                let mut k = 0;
                for (n, name_) in says.names.iter().enumerate().filter(|n| name.as_ref().is_none_or(|w| **w == **n.1)) {
                    let mut e = self.made("expression");
                    (e["latex"], e["hidden"]) = (json!(format!("{name_}={}", (n < says.first) as u8)), json!(true));
                    if n >= says.first { e["slider"] = json!({ "hardMin": true, "min": "0" }) }
                    self.doc.insert(k, e);
                    k += 1;
                }
                self.load(g);
            }
            Act::AddSlider(id, name) => {
                let i = of(&self.doc, &id)?;
                let names = match name {
                    Some(n) => vec![n.to_string()],
                    None => crate::rows::trouble(g, i, &mut vec![]).map_or(vec![], |t| t.names),
                };
                self.add_sliders(g, i, names);
            }
            Act::Run(id) => {
                let d = g.items[of(&self.doc, &id)?].def?;
                self.doc.note(g);
                let done = g.run_action(d);
                if !done.writes.is_empty() {
                    self.doc.begin("");
                }
                return Some(done);
            }
            Act::Link(url) => self.wants.push(Want::Link(url.to_string())),
            Act::Put(id, path, v) => {
                let on = v == true;
                let mut all = vec![(path, v)];
                // one or the other
                if path == "graph/complex" && on { all.push(("graph/degreeMode", Json::Null)) }
                self.put(g, &id, all);
                if path == "clickableInfo/enabled" && on {
                    self.update(g);
                    self.focus(g, Place::new(&id, "clickableInfo/latex"), At::End);
                    return None;
                }
                if path.starts_with("clickableInfo/enabled") {
                    self.leave(g);
                }
                if path == "showLabel" && self.panel.ui.menu.is_none() {
                    self.leave(g);
                    self.choose(Some(id));
                }
            }
            Act::PutAll(id, all) => self.put(g, &id, all),
            Act::ZoomFit(id) => {
                let i = of(&self.doc, &id)?;
                self.zoom_fit(g, i);
            }
            Act::MoreValues(id) => {
                let i = of(&self.doc, &id)?;
                if !self.panel.ui.whole.remove(&id) {
                    self.panel.ui.whole.insert(id.clone());
                }
                self.choose(Some(id));
                self.panel.again(i);
            }
            Act::Zoom(near) if g.space.is_some() => {
                if g.space.as_mut().unwrap().zoom(if near { 0.5 } else { 2.0 }) { self.keep_box(g) }
            }
            Act::Zoom(near) => {
                if !self.locked() {
                    self.hand.zoom(g, !near);
                    self.send(g);
                }
            }
            Act::Home => self.home(g),
            Act::Large(yes) => {
                ui.large = yes;
                self.panel.all_again();
                self.around(g);
            }
            Act::Contrast => {
                ui.contrast = !ui.contrast;
                self.around(g);
            }
            Act::TickerPlay => self.pause(g),
            Act::TickerGone => {
                ui.playing = false;
                self.leave(g);
                self.begin(g, "");
                self.doc.put_head(&["expressions", "ticker"], Json::Null);
                self.load(g);
            }
            Act::Save => {
                ui.menu = None;
                self.wants.push(Want::Save(false));
            }
            Act::Drop => {
                ui.menu = None;
                self.go_on();
            }
            Act::Stay => {
                ui.menu = None;
                self.then = None;
            }
            Act::Draggable(id) => {
                let i = of(&self.doc, &id)?;
                self.draggable(g, i);
            }
            Act::Regression(id) => {
                let i = of(&self.doc, &id)?;
                self.regression(g, i);
            }
            Act::PlotResiduals(id) => {
                let i = of(&self.doc, &id)?;
                self.plot_residuals(g, i);
            }
            Act::FitResiduals(id) => {
                let i = of(&self.doc, &id)?;
                self.fit_residuals(g, i);
            }
            Act::Column(..) => {}
            Act::Found(id) => {
                let i = of(&self.doc, &id)?;
                self.panel.ui.search = None;
                self.panel.renew(&self.doc);
                let p = self.door(i);
                self.focus(g, p, At::End);
                self.panel.show(i);
            }
            Act::CloseSearch => {
                self.leave(g);
                self.panel.ui.search = None;
                self.panel.renew(&self.doc);
            }
        }
        None
    }
    /// A picture is dragged by a point that its middle is called after; one is made if there is none.
    fn draggable(&mut self, g: &mut Graph, i: usize) {
        let middle = crate::menus::middle_of(g, i);
        self.begin(g, "");
        match middle {
            Some(_) if self.doc.list[i]["draggable"] == true => self.doc.put(i, &["draggable"], Json::Null),
            Some(name) => {
                self.doc.put(i, &["draggable"], json!(true));
                let at = g.items[..].iter().position(|t| t.def == Some(name));
                if let Some(p) = at { self.doc.put(p, &["dragMode"], json!("XY")) }
            }
            None => {
                let name = format!("C_{{{}}}", self.free_number("C"));
                let at = self.doc.list[i]["center"].as_str().filter(|c| !c.is_empty()).unwrap_or("\\left(0,0\\right)").to_string();
                for (k, v) in [("center", json!(name)), ("draggable", json!(true)), ("foreground", json!(true))] { self.doc.put(i, &[k], v) }
                let mut e = json!({ "type": "expression", "id": self.doc.new_id(), "color": self.doc.next_color(), "latex": format!("{name}={at}"), "hidden": true, "dragMode": "XY" });
                if let Some(f) = self.doc.list[i]["folderId"].as_str() { e["folderId"] = json!(f) }
                self.doc.insert(i + 1, e);
            }
        }
        self.load(g);
    }
    fn regression(&mut self, g: &mut Graph, i: usize) {
        if self.columns(i) < 2 || self.doc.list[i]["regression"].is_object() {
            return;
        }
        self.begin(g, "");
        let c = &self.doc.list[i]["columns"];
        let (x, y, color) = (c[0]["id"].clone(), c[1]["id"].clone(), c[1]["color"].clone());
        let n = self.free_number("e");
        let id = self.doc.new_id();
        self.doc.put(i, &["regression"], json!({ "type": "linear", "columnIds": { "x": x, "y": y }, "id": id, "color": color, "lineStyle": "SOLID", "hidden": false, "isLogMode": false, "residualVariable": format!("e_{{{n}}}") }));
        self.choose(Some(self.doc.id(i).as_str().into()));
        self.load(g);
    }
    /// how far the numbers of a table reach
    fn spread(&self, i: usize) -> Option<[[f64; 2]; 2]> {
        let mut sides = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
        let all = self.doc.list[i]["columns"].as_array().cloned().unwrap_or_default();
        let number = |v: &Json| v.as_str().and_then(|s| s.parse::<f64>().ok());
        for (c, col) in all.iter().enumerate().filter(|(c, col)| *c == 0 || col["hidden"] != true) {
            for v in col["values"].as_array().into_iter().flatten().filter_map(number) {
                let s = &mut sides[(c > 0) as usize];
                *s = [s[0].min(v), s[1].max(v)];
            }
        }
        sides.iter().all(|s| s[0].is_finite()).then_some(sides)
    }
    fn zoom_fit(&mut self, g: &mut Graph, i: usize) {
        if self.doc.kind(i) == "table" {
            if let Some(s) = self.spread(i) {
                self.fit_to(g, s[0], s[1]);
            }
        } else if let Some((x, y, how)) = g.reach(i) {
            match how {
                Fit::Free => self.fit_to(g, x, y),
                Fit::Even(room) => self.fit_even(g, x, y, room),
            }
        }
    }
    /// the same with units as long upwards as across, `room` of the width around it
    fn fit_even(&mut self, g: &mut Graph, x: [f64; 2], y: [f64; 2], room: f64) {
        let near = |[a, b]: [f64; 2]| [if a > 0.0 && b > a && a / b < 0.57 { 0.0 } else { a }, if b < 0.0 && b > a && b / a < 0.57 { 0.0 } else { b }];
        let ([a, b], [c, d]) = (near(x), near(y));
        let k = g.size.1 / g.size.0;
        let wide = ((b - a) * (1.0 + 2.0 * room)).max((d - c) * (1.0 + 2.0 * room) / k).max(1e-9);
        let (mx, my) = ((a + b) / 2.0, (c + d) / 2.0);
        self.view = self.view_of([mx - wide / 2.0, mx + wide / 2.0, my - wide * k / 2.0, my + wide * k / 2.0]);
        self.fit(g);
        self.keep_view(g);
    }
    /// a formula that tells something about an item goes into the list behind it
    fn export(&mut self, g: &mut Graph, i: usize, latex: &str) {
        self.begin(g, "");
        let mut text = latex.to_string();
        if latex.contains('@') {
            text = text.replace('@', &self.name_for(i));
        }
        let mut e = self.made("expression");
        e["latex"] = json!(text);
        if let Some(f) = self.doc.list[i]["folderId"].as_str() {
            e["folderId"] = json!(f);
        }
        self.panel.ui.menu = None;
        self.doc.insert(i + 1, e);
        self.load(g);
        let p = self.door(i + 1);
        self.focus(g, p, At::End);
    }
    /// the name of an item that has a value: a new one if it has none
    fn name_for(&mut self, i: usize) -> String {
        let own = self.doc.list[i]["latex"].as_str().unwrap_or("").to_string();
        if let Some((n, None, _)) = crate::parse::split_define(&own) {
            return n.to_string();
        }
        let letter = if own.trim_start_matches("\\operatorname{").split(['}', '(']).next().is_some_and(|f| f.ends_with("dist")) { "D" } else { "T" };
        let n = format!("{letter}_{{{}}}", self.free_number(letter));
        self.doc.put(i, &["latex"], json!(format!("{n}={own}")));
        n
    }
    /// the score of a test and its distribution with the same part filled become items, and the paper shows them
    fn export_diagram(&mut self, g: &mut Graph, i: usize) {
        let numbers = g.numbers(i, 1);
        let Some(score) = numbers.iter().rfind(|n| n[2].ends_with("score}")) else { return };
        self.begin(g, "");
        let how = self.doc.list[i]["inference"]["significance"]["tails"].as_str().unwrap_or("outer").to_string();
        let (letter, kind, tails) = match &score[0][..] { "$t$-score" => ("t", "\\operatorname{tdist}\\left(@.\\operatorname{dof}\\right)", &how[..]), "$z$-score" => ("z", "\\operatorname{normaldist}\\left(0,1\\right)", &how[..]), _ => ("X", "\\operatorname{chisqdist}\\left(@.\\operatorname{dof}\\right)", "right") };
        let name = self.name_for(i);
        let own = format!("{letter}_{{{}}}", self.free_number(letter));
        let folder = self.doc.list[i]["folderId"].clone();
        let mut a = self.made("expression");
        a["latex"] = json!(format!("{own}={}", score[2].replace('@', &name)));
        let mut b = self.made("expression");
        b["color"] = self.doc.list[i]["color"].clone();
        b["latex"] = json!(kind.replace('@', &name));
        b["cdf"] = json!({ "show": true, "tails": tails, "min": own, "max": format!("-{own}") });
        for (k, mut e) in [a, b].into_iter().enumerate() {
            if folder.is_string() {
                e["folderId"] = folder.clone();
            }
            self.doc.insert(i + 1 + k, e);
        }
        self.panel.ui.menu = None;
        self.load(g);
        self.zoom_fit(g, i + 2);
    }
    /// what a table fitted goes into the list behind it
    fn export_fit(&mut self, g: &mut Graph, i: usize, own: bool) {
        let table = self.doc.list[i].clone();
        let (Some(m), Some(found)) = (crate::models::of(&table), crate::below::fit_of(g, i)) else { return };
        self.begin(g, "");
        let mut e = self.made("expression");
        e["color"] = table["regression"]["color"].clone();
        if own {
            let free = |c: char| -> String {
                let taken = |n: &str| g.names.find(n).is_some_and(|n| g.defined.contains(&n));
                std::iter::once(c.to_string()).chain((0..).map(|k| format!("{c}_{{{k}}}"))).find(|n| !taken(n)).unwrap()
            };
            let [x, y] = crate::models::heads(&table);
            e["latex"] = json!(crate::models::sim(y, &m.write(x, free)));
            e["residualVariable"] = json!(format!("e_{{{}}}", self.free_number("e")));
            e["regressionParameters"] = m.letters().zip(&found.exact).map(|(c, v)| (free(c), json!(v))).collect::<serde_json::Map<_, _>>().into();
        } else {
            e["latex"] = json!(found.equation);
        }
        if table["folderId"].is_string() {
            e["folderId"] = table["folderId"].clone();
        }
        self.panel.ui.menu = None;
        self.doc.insert(i + 1, e);
        self.load(g);
        let p = self.door(i + 1);
        self.focus(g, p, At::End);
    }
    /// what a regression leaves over becomes a column of its table
    fn plot_residuals(&mut self, g: &mut Graph, i: usize) {
        let Some(t) = crate::below::table_of_fit(&self.doc, i) else { return };
        let name = self.doc.list[i]["regression"]["residualVariable"].as_str().or(self.doc.list[i]["residualVariable"].as_str()).map(String::from);
        let name = name.or_else(|| if let crate::shown::Below::Fit { residuals, .. } = g.below(i, 1) { residuals } else { None });
        let Some(name) = name else { return };
        let y = self.doc.list[i]["latex"].as_str().and_then(|l| l.split_once("\\sim").or(l.split_once('~'))).map(|l| l.0.trim().to_string());
        self.begin(g, "");
        let mut columns = self.doc.list[t]["columns"].as_array().cloned().unwrap_or_default();
        let color = columns.iter().skip(1).find(|c| y.is_none() || c["latex"].as_str() == y.as_deref()).map_or(json!("#2d70b3"), |c| c["color"].clone());
        if self.doc.kind(i) != "table" {
            self.doc.put(i, &["residualVariable"], json!(name));
        }
        let id = self.doc.new_id();
        columns.push(json!({ "id": id, "color": color, "latex": name }));
        self.doc.put(t, &["columns"], json!(columns));
        self.load(g);
        self.choose(Some(self.doc.id(i).as_str().into()));
    }
    fn fit_residuals(&mut self, g: &mut Graph, i: usize) {
        let Some(t) = crate::below::table_of_fit(&self.doc, i) else { return };
        let name = self.doc.list[i]["regression"]["residualVariable"].as_str().or(self.doc.list[i]["residualVariable"].as_str()).unwrap_or("").to_string();
        let Some(k) = self.doc.list[t]["columns"].as_array().and_then(|c| c.iter().position(|c| c["latex"] == *name)) else { return };
        let numbers = |v: Option<Val>| -> Vec<f64> { if let Some(Val::Nums(l)) = v { l.iter().map(|n| n.v()).filter(|v| v.is_finite()).collect() } else { vec![] } };
        let (x, y) = (numbers(g.column(t, 0)), numbers(g.column(t, k)));
        if x.is_empty() || y.is_empty() {
            return;
        }
        let ends = |l: &[f64]| [l.iter().copied().fold(f64::INFINITY, f64::min), l.iter().copied().fold(f64::NEG_INFINITY, f64::max)];
        self.fit_to(g, ends(&x), ends(&y));
    }

    /// one step back, or forth again
    fn back(&mut self, g: &mut Graph, forth: bool) {
        self.doc.sync(g);
        if self.doc.back(forth).is_none() { return }
        let began = !self.doc.can().0;
        // what is typed into stays open; at the beginning nothing was chosen
        let doc = &self.doc;
        let there = |c: &Id| !began && doc.find(c).is_some();
        let ui = &mut self.panel.ui;
        ui.chosen = ui.chosen.take().filter(there);
        if began { (ui.menu, ui.stop) = (None, None) }
        let open = ui.focus.take().map(|f| f.place).filter(|p| if p.id.is_empty() { p.path != "search".into() } else { there(&p.id) });
        ui.thumb = ui.thumb.take().filter(|t| there(&t.0));
        self.panel.ui.playing &= self.doc.head["expressions"]["ticker"].is_object();
        self.view = self.saved_view();
        self.hand.stop();
        self.load(g);
        if let Some(p) = open {
            self.focus(g, p, At::End);
        }
    }
    /// is this the round sign at the left of an item (or of a column)? Held down it opens a menu, or does nothing
    fn is_sign(&self, act: &Act) -> bool {
        matches!(act, Act::Icon(..) | Act::Play(_) | Act::Run(_) | Act::Put(_, "displayEvaluationAsFraction", _)) && self.panel.ui.menu.as_ref().is_none_or(|_| !self.panel.in_menu(self.panel.ui.mouse.0, self.panel.ui.mouse.1))
    }
    /// the menu behind a sign, if it has one
    fn open_menu(&mut self, g: &mut Graph, act: &Act) -> bool {
        match act {
            Act::Icon(id, c) => {
                let Some(i) = self.doc.find(id) else { return false };
                self.doc.kind(i) != "folder" && self.style(g, i, *c)
            }
            Act::Play(id) => {
                self.leave(g);
                self.menu(Menu::Modes(id.clone()));
                true
            }
            _ => false,
        }
    }
    /// the menu of an item's style
    fn style(&mut self, g: &mut Graph, i: usize, column: usize) -> bool {
        if column == crate::below::FITTED {
            self.leave(g);
            self.menu(Menu::Fitting(self.doc.id(i).as_str().into(), 3));
            return true;
        }
        if !crate::menus::has_style(g, &self.doc, i) {
            return false;
        }
        let id: Id = self.doc.id(i).as_str().into();
        self.leave(g);
        self.menu(Menu::Style(id, column));
        true
    }
    fn menu(&mut self, menu: Menu) {
        let ui = &mut self.panel.ui;
        (ui.menu, ui.menu_off, ui.stop) = (Some(menu), 0.0, Some((crate::panel::FIRST.into(), false)));
        self.panel.touch();
        self.again = true;
    }
    /// the sign a menu belongs to
    fn sign_of(&self) -> Option<Act> {
        match self.panel.ui.menu.clone()? {
            Menu::Style(id, c) => Some(Act::Icon(id, c)),
            Menu::Modes(id) => Some(Act::Play(id)),
            _ => None,
        }
    }
    /// A key while the menu of an item is open: Tab goes round in it, over its sign; of buttons of which one is chosen it meets that one, the arrows go
    /// to the others. True if that was all.
    fn key_in_menu(&mut self, g: &mut Graph, key: &Key, m: Mods) -> bool {
        let Some(sign) = self.sign_of().filter(|_| !m.ctrl && !m.alt) else { return false };
        self.update(g);
        let Some(id) = sign.item().cloned() else { return false };
        let all: Vec<crate::pen::Hit> = self.panel.menu_hits().iter().filter(|h| h.act != Act::Nothing).cloned().collect();
        let place = self.panel.ui.focus.as_ref().map(|f| f.place.clone());
        let now = match &place {
            Some(p) => all.iter().position(|h| matches!(&h.act, Act::Field(q, ..) if q == p)),
            None => self.panel.ui.stop.as_ref().and_then(|s| if &*s.0 == crate::panel::FIRST { Some(0) } else { all.iter().position(|h| h.name == s.0) }),
        };
        let on_sign = place.is_none() && self.panel.ui.stop.as_ref().is_some_and(|s| s.0.is_empty());
        if *key == Key::Tab {
            // one of each group, and the sign behind all
            let (mut stops, mut k) = (vec![], 0);
            while k < all.len() {
                let n = all[k].one.map_or(1, |o| o.0).min(all.len() - k);
                stops.push((k..k + n).find(|&i| all[i].one.is_some_and(|o| o.2)).unwrap_or(k));
                k += n;
            }
            let count = stops.len() as isize + 1;
            let from = if on_sign { count - 1 } else { now.and_then(|n| stops.iter().rposition(|&s| s <= n)).map_or(-1, |s| s as isize) };
            let to = if m.shift { (from.max(0) + count - 1) % count } else { (from + 1) % count };
            self.leave(g);
            match stops.get(to as usize).map(|&k| all[k].clone()) {
                Some(h) => {
                    let field = if let Act::Field(p, ..) = &h.act { Some(p.clone()) } else { None };
                    self.panel.ui.stop = Some((h.name, field.is_none()));
                    if let Some(p) = field { self.focus(g, p, At::All) }
                }
                None => {
                    self.choose(Some(id));
                    self.panel.ui.stop = Some(("".into(), false));
                    self.panel.ui.ring = Some(sign);
                }
            }
            return true;
        }
        if let Some(p) = place {
            // a line more only where there are several
            if *key == Key::Enter && !m.shift && &*p.path == "description" {
                self.key(g, Key::Enter, Mods { shift: true, ..m });
                return true;
            }
            return *key == Key::Enter && !m.shift;
        }
        let enter = *key == Key::Enter || matches!(key, Key::Text(t) if t == " ");
        if on_sign {
            if enter { (self.panel.ui.menu, self.panel.ui.stop) = (None, None) }
            return true;
        }
        let Some(k) = now else { return true };
        let mut to = k;
        if let Some((n, line, _)) = all[k].one {
            // the first of these buttons
            let mut first = k;
            let same = |h: &crate::pen::Hit| h.one.is_some_and(|o| (o.0, o.1) == (n, line));
            while first > 0 && same(&all[first - 1]) { first -= 1 }
            let at = (k - first) as isize;
            let n = n as isize;
            let colors = matches!(&all[k].act, Act::PutAll(..) | Act::Put(_, _, _)) && line == crate::menus::PALETTE.len();
            let by = match key { Key::Left => -1, Key::Right => 1, Key::Up | Key::Down if colors && n == line as isize => 0, Key::Up if line as isize == n => -1, Key::Down if line as isize == n => 1, Key::Up => -(line as isize), Key::Down => line as isize, _ => 0 };
            let there = at + by;
            let there = if (0..n).contains(&there) { there } else if colors || by.abs() > 1 { at } else { there.rem_euclid(n) };
            to = first + there as usize;
        }
        let h = all[to].clone();
        self.panel.ui.stop = Some((h.name.clone(), true));
        if enter || to != k {
            self.act(g, h.act);
        }
        true
    }
    /// the ticker begins or stops
    pub fn pause(&mut self, g: &mut Graph) {
        if g.ticker.is_none() {
            return;
        }
        let on = !self.panel.ui.playing;
        self.panel.ui.playing = on;
        self.panel.ui.idle = None;
        self.panel.ui.ticker_at = None;
        self.doc.put_head(&["expressions", "ticker", "playing"], if on { json!(true) } else { Json::Null });
        self.panel.touch();
        self.again = true;
    }

    pub fn move_to(&mut self, g: &mut Graph, x: f64, y: f64) -> Cursor {
        self.mouse = (x, y);
        self.rests = self.time;
        let near = |v: f64| (v / self.scale) as f32;
        let (px, py) = (near(x), near(y));
        if let Some((w, h, shown)) = self.panel.keypad() {
            let was = self.panel.ui.mouse;
            self.panel.ui.mouse = (px, py, was.2);
            let pad = &self.panel.ui.keypad;
            let on = pad.has(px, py, w, h, shown) && self.held == Held::Nothing && !self.panel.in_menu(px, py);
            if (on || pad.has(was.0, was.1, w, h, shown)) && (px, py) != (was.0, was.1) {
                self.panel.touch();
                self.again = true;
            }
            if on {
                self.panel.ui.hover = None;
                self.panel.ui.tip = None;
                return Cursor::Plain;
            }
        }
        match self.held.clone() {
            Held::Track(id, from, to) => {
                self.slide(g, &id, from, to);
                Cursor::Hand
            }
            Held::Matrix(rows, columns) => {
                let Some((place, was)) = self.pulled.clone() else { return Cursor::Move };
                let Some(Act::Field(_, o, size)) = self.panel.field(&place).map(|h| h.act.clone()) else { return Cursor::Move };
                let (x, y) = (px - o[0], py - o[1]);
                let (mut rows, mut columns) = (rows, columns);
                let mut m = was.clone();
                for _ in 0..100 {
                    m = was.clone();
                    m.resize(rows, columns);
                    let Some(b) = m.lay(self.panel.glyphs(), size, [0.0; 4], f32::MAX, true).matrix else { break };
                    let before = (rows, columns);
                    // a little beyond its box another one is added; the last one goes when its middle is passed (measured)
                    if x > b.at[0] + b.at[2] + size * 0.247 { columns += 1 } else if x < b.last[0] && columns > 1 { columns -= 1 }
                    if y > b.at[1] + b.at[3] + size * 0.511 { rows += 1 } else if y < b.last[1] && rows > 1 { rows -= 1 }
                    if (rows, columns) == before { break }
                }
                self.held = Held::Matrix(rows, columns);
                let text = m.latex();
                if self.panel.ui.focus.as_ref().is_some_and(|f| matches!(&f.edit, Edit::Maths(now) if now.latex() != text)) {
                    if let Some(f) = &mut self.panel.ui.focus { f.edit = Edit::Maths(m) }
                    self.see_focus();
                    self.write(g, &place, text);
                }
                Cursor::Move
            }
            Held::Words => {
                let Some(place) = self.panel.ui.focus.as_ref().map(|f| f.place.clone()) else { return Cursor::Text };
                if let Some(Act::Field(_, o, _)) = self.panel.field(&place).map(|h| h.act.clone()) {
                    let mut f = self.panel.ui.focus.take().unwrap();
                    match &mut f.edit {
                        Edit::Maths(m) => m.press(px - o[0], py - o[1], true),
                        Edit::Plain(l) => l.press(self.panel.glyphs(), px - o[0], py - o[1], true),
                    }
                    self.panel.ui.focus = Some(f);
                    self.see_focus();
                }
                Cursor::Text
            }
            Held::Edge(off) => {
                let most = self.window.0 as f64 / self.scale - 200.0;
                self.panel.wide = Some(((x + off) / self.scale).min(most) as f32);
                self.panel.wide = Some(self.panel.pixels(self.window.0, self.scale) as f32 / self.scale as f32);
                self.fit(g);
                Cursor::Edge
            }
            Held::Item(id, from, off) => {
                if self.panel.ui.moving.is_some() || (y - from).abs() / self.scale > 5.0 {
                    let Some(i) = self.doc.find(&id) else { return Cursor::Plain };
                    if self.panel.ui.moving.is_none() {
                        self.leave(g);
                        self.choose(Some(id.clone()));
                    }
                    let (before, folder) = self.panel.slot(&self.doc, i, py - off);
                    self.panel.ui.moving = Some((id, off, py, before, folder));
                    self.panel.touch();
                    self.again = true;
                }
                Cursor::Grabbing
            }
            Held::Paper if g.space.is_some() => {
                let (at, size) = (self.on_paper((x, y)), g.size);
                if g.space.as_mut().unwrap().drag(at, size, self.time) { self.again = true }
                Cursor::Plain
            }
            Held::Paper => {
                let did = self.hand.moved(g, self.on_paper((x, y)), self.shift);
                self.again = true;
                self.follow(g, did).0
            }
            // by its sign an item can be moved as well
            Held::List(act, _) if act.item().is_some_and(|id| self.panel.tab && matches!(act, Act::Icon(..) | Act::Play(_) | Act::Run(_) | Act::Modes(_) | Act::Warning(_) | Act::Regression(_) | Act::ZoomFit(_) | Act::Put(..)) && self.from.0 / self.scale < 38.0 && (y - self.from.1).abs() / self.scale > 5.0 && self.doc.find(id).is_some()) => {
                let id = act.item().unwrap().clone();
                let from = self.from.1;
                let top = self.doc.find(&id).and_then(|i| self.panel.row_at(&self.doc, i)).map_or(py, |r| r[0]);
                self.held = Held::Item(id, from, (from / self.scale) as f32 - top);
                self.move_to(g, x, y)
            }
            Held::List(..) | Held::Nothing => {
                let hit = self.panel.hit(x, y).cloned();
                let act = hit.as_ref().map(|h| h.act.clone());
                if self.panel.ui.hover != act {
                    // rows show it: only the two it left and came to
                    for a in [&self.panel.ui.hover.clone(), &act].into_iter().flatten() {
                        if let Some(i) = a.item().and_then(|id| self.doc.find(id)) {
                            self.panel.again(i);
                        }
                    }
                    self.panel.ui.hover = act;
                    self.panel.ui.tip = None;
                    self.panel.touch();
                    self.again = true;
                    self.show_error(hit.as_ref());
                }
                match hit {
                    Some(h) => {
                        self.hand.left();
                        h.cursor
                    }
                    None => {
                        self.know_chosen();
                        let did = self.hand.moved(g, self.on_paper((x, y)), self.shift);
                        self.again = true;
                        self.follow(g, did).0
                    }
                }
            }
        }
    }
    /// what is wrong is said as soon as the mouse is on the triangle
    fn show_error(&mut self, hit: Option<&crate::pen::Hit>) {
        let Some(h) = hit.filter(|h| &*h.name == "Error") else { return };
        let text = match &h.act { Act::Warning(id) => self.panel.ui.errors.get(id).cloned(), Act::Wrong(_, t) => Some(t.to_string()), _ => None };
        if let Some(t) = text {
            self.panel.ui.tip = Some((t, h.at, crate::panel::Tip::Error));
        }
    }

    /// The wheel: steps away from the hand are above zero. Over the list it moves that, over the graph it comes nearer.
    pub fn wheel(&mut self, g: &mut Graph, steps: f64) {
        if let Some((w, h, shown)) = self.panel.keypad() {
            let (x, y, _) = self.panel.ui.mouse;
            if self.panel.ui.keypad.has(x, y, w, h, shown) && !self.panel.in_menu(x, y) {
                self.panel.ui.keypad.wheel(x, y, -steps as f32 * 100.0, w, h, shown);
                self.panel.touch();
                self.again = true;
                return;
            }
        }
        // a menu that is higher than the window
        if self.panel.ui.menu_room > 0.0 && matches!(self.panel.ui.menu, Some(Menu::Style(..))) && self.panel.in_menu(self.panel.ui.mouse.0, self.panel.ui.mouse.1) {
            self.panel.ui.menu_off = (self.panel.ui.menu_off - steps as f32 * 100.0).clamp(0.0, self.panel.ui.menu_room);
            self.panel.touch();
            self.again = true;
            return;
        }
        let left = self.panel.paper(self.window, self.scale);
        let graph = self.mouse.0 >= left.0 as f64 && self.mouse.1 < left.2 as f64;
        if !graph || self.panel.ui.menu.is_some() && self.panel.hit(self.mouse.0, self.mouse.1).is_some() {
            if self.panel.open && !graph {
                self.panel.scroll((-steps * 100.0 * self.scale) as f32);
                self.again = true;
            }
        } else if !self.locked() && self.held == Held::Nothing {
            if let Some(s) = &mut g.space {
                if s.zoom(if steps < 0.0 { 1.05 } else { 1.0 / 1.05 }) { self.keep_box(g) }
                return;
            }
            let did = self.hand.wheel(g, self.on_paper(self.mouse), steps < 0.0);
            self.follow(g, did);
        }
    }

    /// two fingers on the paper: they were around the first place and are around the second now, `by` times as far apart
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn pinch(&mut self, g: &mut Graph, from: (f64, f64), to: (f64, f64), by: f64) {
        let left = self.panel.paper(self.window, self.scale).0 as f64;
        let place = |p: (f64, f64)| [(p.0 - left) / self.scale, p.1 / self.scale];
        // (not looked up on the real page: fingers make the box larger or smaller, without turning it)
        if let Some(s) = &mut g.space {
            if s.zoom(1.0 / by) { self.keep_box(g) }
            return;
        }
        let did = self.hand.pinch(g, place(from), place(to), by);
        self.follow(g, did);
    }
    /// does the list lie under the mouse, where a finger moves it?
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn on_list(&self) -> bool {
        let (x, y) = ((self.mouse.0 / self.scale) as f32, (self.mouse.1 / self.scale) as f32);
        let paper = self.panel.paper(self.window, self.scale);
        let keys = self.panel.keypad().is_some_and(|(w, h, shown)| self.panel.ui.keypad.has(x, y, w, h, shown));
        self.panel.open && (self.mouse.0 < paper.0 as f64 || self.mouse.1 >= paper.2 as f64) && !keys && !self.panel.in_menu(x, y)
    }
    /// what is held is let go where nothing is: that is no click
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn drop_held(&mut self, g: &mut Graph) {
        self.mouse = (-1e6, -1e6);
        self.release(g);
    }

    /// fold the list away, or bring it back
    pub fn turn(&mut self, g: &mut Graph) {
        self.leave(g);
        self.panel.open = !self.panel.open;
        self.panel.touch();
        self.held = Held::Nothing;
        self.fit(g);
    }

    // ---------------------------------------------------------------- time

    /// So much time has passed since the window was opened: what blinks, plays, rests or is held down long enough. The ticker is the window's.
    pub fn at(&mut self, g: &mut Graph, time: f64) {
        self.time = time;
        if self.panel.ui.focus.is_some() && time - self.blinked >= BLINK {
            self.blinked = time;
            self.panel.ui.blink = !self.panel.ui.blink;
            self.see_focus();
        }
        if let Held::List(act, since) = &self.held {
            if self.is_sign(act) && time - since >= LONG {
                let act = act.clone();
                // (a sign without a menu does nothing after that time)
                self.held = Held::Nothing;
                self.open_menu(g, &act);
            }
        }
        if self.held == Held::Nothing && self.panel.ui.tip.is_none() && self.rests > 0.0 && time - self.rests >= REST {
            self.rests = 0.0;
            if let Some(h) = self.panel.hit(self.mouse.0, self.mouse.1).filter(|h| !h.tip.is_empty()).cloned() {
                let beside = h.at[0] > self.panel.pixels(self.window.0, self.scale) as f32 / self.scale as f32;
                self.panel.ui.tip = Some((h.tip.into(), h.at, if beside { crate::panel::Tip::Left } else { crate::panel::Tip::Below }));
                self.panel.touch();
                self.again = true;
            }
        }
        if self.panel.ui.toast.as_ref().is_some_and(|t| time >= t.1) {
            self.panel.ui.toast = None;
            self.panel.touch();
            self.again = true;
        }
        if let Some(s) = &mut g.space {
            let passed = time - self.spun;
            self.again |= s.go_on(passed.min(100.0));
        }
        self.spun = time;
        let (moves, did) = self.hand.step(g, time / 1000.0);
        if let Some(v) = did.view {
            // the document knows already where this leads
            g.see(v, g.size);
            self.viewed = time;
        }
        self.again |= moves || did.view.is_some();
        self.glides = moves || g.space.as_ref().is_some_and(|s| s.speed != 0.0);
        let dt = time - self.ran;
        // the keypad comes in and goes in 0.3 s
        let to = if self.panel.ui.keys() { 1.0 } else { 0.0 };
        if self.panel.ui.risen != to {
            let by = (dt.clamp(0.0, 34.0) / 300.0) as f32;
            self.panel.ui.risen = if to > 0.0 { (self.panel.ui.risen + by).min(1.0) } else { (self.panel.ui.risen - by).max(0.0) };
            self.panel.touch();
            self.again = true;
        }
        if !self.panel.ui.swell.is_empty() || self.on_knob().is_some() {
            self.swell_knobs((dt.max(0.0) / 200.0) as f32);
        }
        if self.moves() && dt > 0.0 {
            self.run_sliders(g, dt.min(250.0));
        }
        self.ran = time;
        // the metronome
        let by = if self.ticks(g) { crate::menus::swing(time - *self.swings.get_or_insert(time)).round() } else { self.swings = None; crate::menus::LEANS };
        if self.panel.ui.swing != by {
            self.panel.ui.swing = by;
            self.panel.touch();
            self.again = true;
        }
    }
    /// the slider whose knob the mouse is on or holds
    fn on_knob(&self) -> Option<Id> {
        match (&self.held, &self.panel.ui.hover) {
            (Held::Track(id, ..), _) => Some(id.clone()),
            (_, Some(Act::Knob(id, ..))) => Some(id.clone()),
            _ => None,
        }
    }
    /// the middle of that knob grows, the others' shrink
    fn swell_knobs(&mut self, by: f32) {
        let on = self.on_knob();
        let mut all = std::mem::take(&mut self.panel.ui.swell);
        if let Some(id) = on.clone().filter(|id| all.iter().all(|k| k.0 != *id)) { all.push((id, 0.0)) }
        for (id, grown) in &mut all {
            let to = if on.as_ref() == Some(id) { (*grown + by).min(1.0) } else { (*grown - by).max(0.0) };
            if to != *grown {
                *grown = to;
                if let Some(i) = self.doc.find(id) { self.panel.again(i) }
                self.panel.touch();
                self.again = true;
            }
        }
        all.retain(|(id, grown)| *grown > 0.0 || on.as_ref() == Some(id));
        self.panel.ui.swell = all;
    }
    /// is some knob on its way to another size?
    fn swells(&self) -> bool {
        let (on, all) = (self.on_knob(), &self.panel.ui.swell);
        all.iter().any(|(id, grown)| *grown < 1.0 || on.as_ref() != Some(id)) || on.is_some_and(|id| all.iter().all(|k| k.0 != id))
    }
    /// a metronome is seen that swings
    fn ticks(&self, g: &Graph) -> bool {
        self.panel.open && self.panel.ui.playing && g.ticker.is_some() && !self.panel.ui.ticker.off()
    }
    /// is there a slider that plays?
    pub fn moves(&self) -> bool {
        self.doc.list.iter().any(|e| e["slider"]["isPlaying"] == true)
    }
    /// how long until `at` has something to do, in milliseconds
    pub fn due(&self) -> f64 {
        let mut t = f64::INFINITY;
        if self.panel.ui.focus.is_some() { t = t.min(self.blinked + BLINK - self.time) }
        if let Held::List(act, since) = &self.held { if self.is_sign(act) { t = t.min(since + LONG - self.time) } }
        if self.rests > 0.0 && self.panel.tab { t = t.min(self.rests + REST - self.time) }
        if let Some(b) = &self.panel.ui.toast { t = t.min(b.1 - self.time) }
        if self.glides || self.moves() || self.swells() || self.swings.is_some() || self.panel.ui.risen != if self.panel.ui.keys() { 1.0 } else { 0.0 } { t = 0.0 }
        t.max(0.0)
    }
    /// the row (or the menu) with what is typed is written again
    fn see_focus(&mut self) {
        if let Some(i) = self.panel.ui.focus.as_ref().and_then(|f| self.doc.find(&f.place.id)) {
            self.panel.again(i);
        }
        self.panel.touch();
        self.again = true;
    }

    // ---------------------------------------------------------------- keys

    pub fn typing(&self) -> bool {
        self.panel.ui.focus.is_some()
    }
    /// Would this key do something here? A web page leaves all others to the browser.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn takes(&self, key: &Key, m: Mods) -> bool {
        let one_of = |all: &str| matches!(key, Key::Text(t) if all.contains(&t.to_lowercase()));
        if !self.panel.tab {
            return one_of(" ") && !m.ctrl && !m.alt;
        }
        // whoever shows the list elsewhere has the keys for it
        if self.panel.gone && !self.typing() {
            return m.ctrl && !m.alt && one_of("zy") || *key == Key::Escape && self.panel.ui.menu.is_some();
        }
        match (m.ctrl, m.alt) {
            (false, false) => true,
            // signs are written with Alt on some keyboards; with the arrows the browser goes back and forth
            (false, true) => self.typing() && matches!(key, Key::Text(t) if !t.is_ascii()),
            (true, true) => one_of("xtfondpg=+-0"),
            (true, false) if m.shift => one_of("zs/") || self.typing() && !matches!(key, Key::Text(_)),
            (true, false) => one_of("zyso/") || one_of("f") && self.panel.open || self.typing() && (one_of("a") || !matches!(key, Key::Text(_))),
        }
    }
    /// a key while an item is chosen and nothing is typed into: after a click on the paper
    fn key_to_chosen(&mut self, g: &mut Graph, key: Key) {
        let Some((id, i)) = self.panel.ui.chosen.clone().and_then(|c| Some((c.clone(), self.doc.find(&c)?))) else { return };
        match key {
            Key::Back | Key::Delete => {
                self.choose(None);
                self.act(g, Act::Delete(id));
            }
            Key::Up | Key::Down => {
                let rows = &self.panel.rows;
                let Some(k) = rows.iter().position(|&r| r == i) else { return };
                let to = if key == Key::Up { k.saturating_sub(1) } else { (k + 1).min(rows.len() - 1) };
                let to = rows[to];
                self.choose(Some(self.doc.id(to).as_str().into()));
                self.panel.show(to);
            }
            _ => {
                self.doc.sync(g);
                let door = self.door(i);
                self.focus(g, door, At::End);
                if matches!(key, Key::Text(_) | Key::Enter) { self.key(g, key, Mods::default()) }
            }
        }
    }
    pub fn key(&mut self, g: &mut Graph, key: Key, m: Mods) {
        self.again = true;
        self.panel.ui.tip = None;
        self.panel.touch();
        if !self.panel.tab {
            // a graph alone, as a game: nothing to type into
            match &key {
                Key::Escape => self.wants.push(Want::Close),
                Key::Text(t) if t == " " => self.pause(g),
                _ => {}
            }
            return;
        }
        if self.shortcut(g, &key, m) || m.ctrl && !m.alt && matches!(key, Key::Text(_)) {
            return;
        }
        if key == Key::Escape {
            let sign = self.sign_of();
            // (a sign or a button that the keys are on keeps them, the knob of a slider only lets go of them)
            let quiet = self.panel.ui.menu.is_none() && self.panel.ui.search.is_none() && !self.panel.ui.edit;
            if quiet && self.panel.ui.ring.is_some() { return }
            if self.panel.ui.edit && self.panel.ui.menu.is_none() { self.act(g, Act::Done); }
            else if self.panel.ui.focus.is_none() && self.panel.ui.menu.is_none() && self.panel.ui.thumb.is_none() { self.choose(None) }
            if self.panel.ui.menu.is_some() {
                if self.panel.ui.menu == Some(Menu::Ask) { self.then = None }
                self.panel.ui.menu = None;
            }
            if self.panel.ui.search.is_some() {
                self.act(g, Act::CloseSearch);
            }
            self.ready = false;
            self.panel.ui.stop = None;
            self.leave(g);
            if let Some(id) = sign.as_ref().and_then(|s| s.item()) { self.choose(Some(id.clone())) }
            self.panel.ui.ring = sign;
            return;
        }
        if self.panel.ui.menu == Some(Menu::Ask) {
            if key == Key::Enter {
                self.act(g, Act::Save);
            }
            return;
        }
        if self.key_in_menu(g, &key, m) {
            return;
        }
        if let Some((id, _)) = self.panel.ui.thumb.clone() {
            return self.push_thumb(g, &id, &key, m);
        }
        if let Some(act) = self.panel.ui.ring.clone() {
            match key {
                Key::Tab => self.tab(g, m.shift),
                Key::Enter | Key::Text(_) if m.shift && (key == Key::Enter || matches!(&key, Key::Text(t) if t == " ")) && matches!(act, Act::Icon(..) | Act::Play(_)) => {
                    let id = self.panel.ui.chosen.clone();
                    if self.open_menu(g, &act) {
                        self.choose(id);
                        if let Some(s) = &mut self.panel.ui.stop { s.1 = true }
                    }
                }
                Key::Enter if matches!(act, Act::Icon(..) | Act::Play(_)) => { self.act(g, act.clone()); self.panel.ui.ring = Some(act); }
                Key::Enter => { self.panel.ui.ring = None; self.act(g, act); }
                Key::Text(t) if t == " " => { self.act(g, act); }
                _ => {}
            }
            return;
        }
        if key == Key::Tab && self.panel.ui.focus.is_none() && !(self.ready && self.panel.ui.chosen.is_some()) && self.panel.ui.menu.is_none() {
            return self.tab(g, m.shift);
        }
        // no item is reached this way
        if m.alt && !m.ctrl && matches!(key, Key::Up | Key::Down) {
            return;
        }
        if self.panel.ui.focus.is_none() && self.panel.ui.menu.is_none() && self.ready && !m.ctrl {
            return self.key_to_chosen(g, key);
        }
        let Some(mut f) = self.panel.ui.focus.take() else { return };
        let place = f.place.clone();
        let said = match &mut f.edit {
            Edit::Maths(x) => {
                // a note begins with a quotation mark, some words make another item
                if let (Key::Text(t), "latex") = (&key, &*place.path) {
                    if t == "\"" && x.latex().is_empty() {
                        if let Some(i) = self.doc.find(&place.id) {
                            self.begin(g, "");
                            return self.turn_into(g, i, "note", None);
                        }
                    }
                }
                x.key(key.clone(), m)
            }
            Edit::Plain(l) => l.key(self.panel.glyphs(), key.clone(), m),
        };
        let text = match &f.edit { Edit::Maths(x) => x.latex(), Edit::Plain(l) => l.text.clone() };
        self.panel.ui.focus = Some(f);
        self.wake();
        self.see_focus();
        // out of a formula leads only Tab; out of a cell the arrows, too
        if matches!(said, Said::Left | Said::Right) && key != Key::Tab && cell(&place.path).is_none() {
            return;
        }
        if key == Key::Tab && matches!(said, Said::Left | Said::Right) && cell(&place.path).is_none() && self.doc.find(&place.id).is_some() && self.panel.ui.menu.is_none() {
            return self.tab(g, m.shift);
        }
        self.said(g, place, said, text, m);
    }
    /// What Tab goes through in an item, in this order: its formula, the cross, its other fields, the knob, the sign.
    fn stops(&self, id: &str) -> Vec<Act> {
        let table = self.doc.find(id).is_some_and(|i| self.doc.kind(i) == "table");
        let mut all: Vec<(u8, [f32; 2], Act)> = self.panel.hits.iter().filter_map(|h| {
            let own = match &h.act { Act::Field(p, ..) => *p.id == *id, a => a.item().is_some_and(|i| **i == *id) };
            let rank = match &h.act {
                _ if !own => return None,
                Act::Caret(_) => 0,
                Act::Field(p, ..) if matches!(&*p.path, "latex" | "title" | "text" | "name") || table => 1,
                Act::Delete(_) => 2,
                Act::Field(..) => 3,
                Act::Knob(..) => 4,
                Act::Put(..) | Act::ZoomFit(_) | Act::MoreValues(_) | Act::AddSlider(..) | Act::Run(_) => 5,
                Act::Icon(_, 0) | Act::Play(_) if !table => 6,
                _ => return None,
            };
            Some((rank, [h.at[1].round(), h.at[0]], h.act.clone()))
        }).collect();
        all.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap());
        all.into_iter().map(|a| a.2).collect()
    }
    /// to the next thing keys can work, or the one before
    fn tab(&mut self, g: &mut Graph, back: bool) {
        let ui = &self.panel.ui;
        let same = |a: &Act| match a {
            Act::Field(p, ..) => ui.focus.as_ref().is_some_and(|f| f.place == *p),
            Act::Knob(id, ..) => ui.thumb.as_ref().is_some_and(|t| t.0 == *id),
            a => ui.ring.as_ref() == Some(a),
        };
        let rows: Vec<usize> = self.panel.rows.iter().copied().filter(|&r| r < self.doc.list.len()).collect();
        if rows.is_empty() { return }
        let at = ui.chosen.as_ref().and_then(|c| self.doc.find(c)).and_then(|i| rows.iter().position(|&r| r == i));
        let to = match at {
            None => (rows[0], None),
            Some(k) => {
                let all = self.stops(&self.doc.id(rows[k]));
                let next = all.iter().position(same).map_or(0, |n| if back { n as isize - 1 } else { n as isize + 1 });
                match all.get(next as usize).filter(|_| next >= 0) {
                    // (its limits go when nobody types there)
                    Some(Act::Field(p, ..)) => {
                        let at = if matches!(&*p.path, "latex" | "title" | "text") { At::End } else { At::All };
                        return self.focus(g, p.clone(), at);
                    }
                    Some(a) => (rows[k], Some(a.clone())),
                    None => match rows.get((k as isize + if back { -1 } else { 1 }) as usize) { Some(&r) => (r, None), None => return self.leave(g) },
                }
            }
        };
        let (row, act) = to;
        self.leave(g);
        let id: Id = self.doc.id(row).as_str().into();
        self.choose(Some(id.clone()));
        self.panel.show(row);
        self.update(g);
        let all = self.stops(&id);
        // (an item changes a little when it is chosen)
        let kind = |a: &Act| match a { Act::Field(p, ..) => p.path.to_string(), a => format!("{:?}", std::mem::discriminant(a)) };
        let act = match act { Some(a) => all.iter().find(|b| kind(b) == kind(&a)).cloned(), None => if back { all.last().cloned() } else { all.first().cloned() } };
        match act {
            Some(Act::Field(p, ..)) => { let at = if matches!(&*p.path, "latex" | "title" | "text") { At::End } else { At::All }; self.focus(g, p, at) }
            Some(Act::Knob(id, ..)) => self.panel.ui.thumb = Some((id, false)),
            Some(a) => self.panel.ui.ring = Some(a),
            None => {}
        }
        self.panel.again(row);
        self.panel.touch();
        self.again = true;
    }
    fn said(&mut self, g: &mut Graph, place: Place, said: Said, text: String, m: Mods) {
        let i = self.doc.find(&place.id);
        match said {
            Said::Nothing => {}
            Said::Changed => {
                if let (Some(i), "latex") = (i, &*place.path) {
                    let word = text.replace("\\operatorname{", "").replace(['}', '\\', ' '], "");
                    if matches!(word.as_str(), "table" | "folder" | "note") {
                        self.begin(g, "");
                        return self.turn_into(g, i, &word, None);
                    }
                }
                self.write(g, &place, text);
                if let Some(i) = self.doc.find(&place.id) {
                    self.panel.reveal(g, &self.doc, i);
                }
            }
            Said::Escape => self.leave(g),
            _ if &*place.path == "search" => {
                let first = self.panel.rows.iter().copied().find(|&r| r < self.doc.list.len() && self.doc.kind(r) != "folder");
                if let (Said::Enter, Some(i)) = (said, first) {
                    let id: Id = self.doc.id(i).as_str().into();
                    self.act(g, Act::Found(id));
                }
            }
            // fields of menus: Enter and Tab go to the next of them
            _ if i.is_none() || matches!(self.panel.ui.menu, Some(Menu::Style(..))) => {
                if matches!(said, Said::Right) && (m.shift || text.is_empty()) || said == Said::Enter { self.next_field(g, &place, m.shift) }
                else if matches!(said, Said::Right | Said::Left) { self.next_field(g, &place, said == Said::Left) }
            }
            _ => {
                let i = i.unwrap();
                if let Some((c, r)) = cell(&place.path) {
                    return self.in_table(g, i, c, r, said);
                }
                match said {
                    Said::Up => self.go(g, i, -1, At::End),
                    Said::Down => self.go(g, i, 1, At::End),
                    Said::Right => { if !self.beside(g, i, &place, 1) { self.go(g, i, 1, At::Start) } }
                    Said::Left => { if !self.beside(g, i, &place, -1) { self.go(g, i, -1, At::End) } }
                    Said::Enter if place.path.starts_with("slider/") => {
                        self.leave(g);
                        self.panel.ui.limits = None;
                        self.panel.ui.thumb = Some((place.id.clone(), false));
                        self.panel.again(i);
                    }
                    Said::Enter if self.doc.kind(i) == "folder" && self.doc.list[i]["collapsed"] == true => {
                        let to = self.doc.end_of(i);
                        self.new_item(g, "expression", Some(to), None);
                    }
                    Said::Enter if self.doc.kind(i) == "folder" => {
                        self.new_item(g, "expression", Some(i + 1), Some(place.id.clone()));
                    }
                    Said::Enter => {
                        let folder = self.doc.list[i]["folderId"].as_str().map(Id::from);
                        self.new_item(g, "expression", Some(i + 1), folder);
                    }
                    // the last one in a folder first comes out of it
                    Said::Gone if self.doc.folder(i).is_some_and(|f| self.doc.end_of(f) == i + 1) && matches!(&*place.path, "latex" | "text") => {
                        self.begin(g, "");
                        self.doc.put(i, &["folderId"], Json::Null);
                        self.load(g);
                    }
                    Said::Gone if matches!(&*place.path, "latex" | "text" | "title") => {
                        if self.doc.list.len() > 1 { self.delete(g, i, true) }
                    }
                    _ => {}
                }
            }
        }
    }
    /// the fields that are seen of an item (or a menu), in reading order
    fn fields(&self, id: &str) -> Vec<Place> {
        let mut all: Vec<([f32; 2], Place)> = self.panel.hits.iter().filter_map(|h| match &h.act { Act::Field(p, ..) if *p.id == *id => Some(([h.at[1], h.at[0]], p.clone())), _ => None }).collect();
        all.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        all.into_iter().map(|a| a.1).collect()
    }
    /// from the formula into its limits, and on
    fn beside(&mut self, g: &mut Graph, i: usize, place: &Place, by: isize) -> bool {
        self.update(g);
        let all = self.fields(&self.doc.id(i));
        let Some(k) = all.iter().position(|p| p == place) else { return false };
        match all.get((k as isize + by) as usize).filter(|_| k as isize + by >= 0).cloned() {
            Some(p) => { self.focus(g, p, At::All); true }
            None => false,
        }
    }
    fn next_field(&mut self, g: &mut Graph, place: &Place, back: bool) {
        self.update(g);
        let mut all = self.fields(&place.id);
        let menu = all.iter().any(|p| p == place && p.path.starts_with("graph/"));
        all.retain(|p| p.path.starts_with("graph/") == menu);
        if let Some(k) = all.iter().position(|p| p == place) {
            let n = all.len();
            let p = all[(k + if back { n - 1 } else { 1 }) % n].clone();
            self.focus(g, p, At::All);
        }
    }
    /// from cell to cell; row 0 has the names, one more row than are filled can be typed in
    fn in_table(&mut self, g: &mut Graph, i: usize, c: usize, r: usize, said: Said) {
        let (columns, last) = (self.columns(i), self.lines(i) + 1);
        let to = |c: usize, r: usize| if r == 0 { format!("columns/{c}/latex") } else { format!("columns/{c}/values/{}", r - 1) };
        let id = self.doc.id(i);
        let place = |c: usize, r: usize| Place::new(&id, &to(c, r));
        let last = last.max(r.min(last + 1));
        match said {
            Said::Up if r > 0 => self.focus(g, place(c, r - 1), At::All),
            Said::Up => self.go(g, i, -1, At::End),
            Said::Down | Said::Enter if r < last => self.focus(g, place(c, r + 1), At::All),
            Said::Down | Said::Enter => {
                let folder = self.doc.list[i]["folderId"].as_str().map(Id::from);
                if said == Said::Down { self.go(g, i, 1, At::End) } else { self.new_item(g, "expression", Some(i + 1), folder) }
            }
            Said::Right if c + 1 < columns || r == 0 && c < columns => self.focus(g, place(c + 1, r), if r == 0 { At::End } else { At::All }),
            Said::Right if r < last => self.focus(g, place(0, r + 1), At::All),
            Said::Right => self.go(g, i, 1, At::Start),
            Said::Left if c > 0 => self.focus(g, place(c - 1, r), At::All),
            Said::Left if r > 0 => self.focus(g, place(columns - 1, r - 1), At::All),
            Said::Left => self.go(g, i, -1, At::End),
            Said::Gone if r > 0 => {
                // its row goes with it
                if r <= self.lines(i) {
                    self.begin(g, "");
                    for c in 0..columns {
                        let mut v = self.doc.list[i]["columns"][c]["values"].as_array().cloned().unwrap_or_default();
                        if r <= v.len() {
                            v.remove(r - 1);
                            self.doc.put(i, &["columns", &c.to_string(), "values"], if v.is_empty() { Json::Null } else { v.into() });
                        }
                    }
                    self.load(g);
                }
                self.focus(g, place(c, r - 1), At::All);
            }
            Said::Gone if c > 0 => self.focus(g, place(c - 1, 0), At::All),
            Said::Gone if (0..columns).all(|c| self.doc.list[i]["columns"][c]["latex"] == "") => self.delete(g, i, true),
            _ => {}
        }
    }
    /// the keys on a slider's knob: to the next twentieth (or step), five of them, or an end
    fn push_thumb(&mut self, g: &mut Graph, id: &str, key: &Key, m: Mods) {
        let Some(i) = self.doc.find(id) else { return };
        let Some(s) = g.slider(i) else { return };
        if *key == Key::Tab {
            return self.tab(g, m.shift);
        }
        let one = s.step.unwrap_or((s.to - s.from) / 20.0);
        let near = |d: f64| { let k = (s.now - s.from) / one; let k = if d > 0.0 { (k + 1e-6).floor() + 1.0 } else { (k - 1e-6).ceil() - 1.0 }; s.from + k * one };
        let to = match key {
            Key::Right => near(1.0),
            Key::Left => near(-1.0),
            Key::Home => s.from,
            Key::End => s.to,
            Key::Enter => {
                self.panel.ui.thumb = None;
                return;
            }
            _ => return,
        };
        self.begin(g, "");
        let v = crate::print::literal_or_float(format!("{:.10}", to.clamp(s.from, s.to)).parse().unwrap_or(to));
        self.give(g, i, &s, v);
    }
    pub fn page(&mut self, g: &mut Graph, up: bool) {
        if let Some(i) = self.panel.ui.thumb.as_ref().and_then(|t| self.doc.find(&t.0)) {
            // five steps of its slider
            for _ in 0..5 {
                let id = self.doc.id(i);
                self.push_thumb(g, &id, if up { &Key::Right } else { &Key::Left }, Mods::default());
            }
            return;
        }
        if self.panel.open {
            let page = (self.window.1 as f64 * 0.8) as f32;
            self.panel.scroll(if up { -page } else { page });
            self.again = true;
        }
    }

    fn shortcut(&mut self, g: &mut Graph, key: &Key, m: Mods) -> bool {
        if !m.ctrl {
            return false;
        }
        let Key::Text(t) = key else { return false };
        let t = t.to_lowercase();
        if m.alt {
            match t.as_str() {
                "x" => self.new_item(g, "expression", None, None),
                "t" => self.new_item(g, "table", None, None),
                "f" => self.new_item(g, "folder", None, None),
                "o" => self.new_item(g, "note", None, None),
                "n" => self.ask(g, Then::New),
                "d" => { let a = if self.panel.ui.edit { Act::Done } else { Act::Gear }; self.act(g, a); }
                "p" => self.turn(g),
                "g" => { self.act(g, Act::Wrench); }
                "=" | "+" => { self.act(g, Act::Zoom(true)); }
                "-" => { self.act(g, Act::Zoom(false)); }
                "0" => self.home(g),
                _ => return false,
            }
            return true;
        }
        match t.as_str() {
            "z" => self.back(g, m.shift),
            "y" => self.back(g, true),
            "s" => self.wants.push(Want::Save(m.shift)),
            "o" => self.ask(g, Then::Open),
            "/" => { self.act(g, Act::Keys); }
            "f" if self.panel.open => {
                self.panel.ui.menu = None;
                self.panel.ui.search.get_or_insert_with(String::new);
                self.focus(g, Place::new("", "search"), At::All);
            }
            "a" => match self.panel.ui.focus.as_mut().map(|f| &mut f.edit) {
                Some(Edit::Maths(f)) => f.choose_all(),
                Some(Edit::Plain(l)) => l.choose_all(),
                None => return false,
            },
            "c" | "x" => {
                let Some(mut f) = self.panel.ui.focus.take() else { return false };
                let (out, cut) = (match &mut f.edit {
                    Edit::Maths(e) => if t == "c" { e.copy() } else { e.cut() },
                    Edit::Plain(l) => if t == "c" { l.copy() } else { l.cut() },
                }, t == "x");
                let text = match &f.edit { Edit::Maths(x) => x.latex(), Edit::Plain(l) => l.text.clone() };
                let place = f.place.clone();
                self.panel.ui.focus = Some(f);
                if let Some(c) = out {
                    self.wants.push(Want::Copy(c));
                    if cut {
                        self.said(g, place, Said::Changed, text, m);
                    }
                }
            }
            _ => return false,
        }
        self.see_focus();
        true
    }
    pub fn paste(&mut self, g: &mut Graph, text: &str) {
        let Some(f) = &self.panel.ui.focus else { return };
        let place = f.place.clone();
        // rows and columns of a spreadsheet make a table
        let rows: Vec<Vec<&str>> = text.trim_end_matches(['\n', '\r']).lines().map(|l| l.split('\t').map(str::trim).collect()).collect();
        let numbers = rows.iter().flatten().all(|c| c.is_empty() || c.parse::<f64>().is_ok());
        if !place.plain() && !place.id.is_empty() && (text.contains('\t') || rows.len() > 1 && numbers) {
            return self.paste_table(g, &place, &rows);
        }
        let Some(mut f) = self.panel.ui.focus.take() else { return };
        let said = match &mut f.edit {
            Edit::Maths(x) => x.paste(text.trim()),
            Edit::Plain(l) => { l.paste(text, &*place.path == "text"); Said::Changed }
        };
        let text = match &f.edit { Edit::Maths(x) => x.latex(), Edit::Plain(l) => l.text.clone() };
        self.panel.ui.focus = Some(f);
        self.wake();
        self.see_focus();
        self.said(g, place, said, text, Mods::default());
    }
    /// into a table's place if the item is empty, else into a new one behind it
    fn paste_table(&mut self, g: &mut Graph, place: &Place, rows: &[Vec<&str>]) {
        let Some(i) = self.doc.find(&place.id) else { return };
        self.begin(g, "");
        let mut e = self.made("table");
        let wide = rows.iter().map(|r| r.len()).max().unwrap_or(1);
        while e["columns"].as_array().unwrap().len() < wide {
            let n = e["columns"].as_array().unwrap().len();
            let (id, color) = (self.doc.new_id(), self.doc.next_color());
            let mut k = self.free_number("y") + n - 1;
            if self.doc.list.iter().any(|t| t["columns"].as_array().into_iter().flatten().any(|c| c["latex"] == format!("y_{{{k}}}"))) { k += 1 }
            e["columns"].as_array_mut().unwrap().push(json!({ "id": id, "color": color, "latex": format!("y_{{{k}}}") }));
        }
        e["columns"].as_array_mut().unwrap().truncate(wide.max(1));
        // words in the first line are names
        let names = rows[0].iter().any(|c| c.parse::<f64>().is_err() && !c.is_empty());
        for c in 0..wide {
            e["columns"][c]["values"] = rows[names as usize..].iter().map(|r| json!(r.get(c).copied().unwrap_or(""))).collect();
        }
        let empty = self.doc.kind(i) == "expression" && self.doc.list[i]["latex"].as_str().unwrap_or("").is_empty();
        if let Some(f) = self.doc.list[i]["folderId"].as_str() {
            e["folderId"] = json!(f);
        }
        let at = if empty { self.doc.remove(i, i + 1); i } else { i + 1 };
        self.doc.insert(at, e);
        self.load(g);
        let p = self.door(at);
        self.focus(g, p, At::End);
        // seen if it isn't
        if let Some(s) = self.spread(at) {
            let v = g.viewport;
            if s[0][0] < v[0] || s[0][1] > v[1] || s[1][0] < v[2] || s[1][1] > v[3] {
                self.zoom_fit(g, at);
            }
        }
    }

    // ---------------------------------------------------------------- files

    /// somebody wants to close the window
    pub fn close(&mut self, g: &mut Graph) {
        self.ask(g, Then::Close);
    }
    fn ask(&mut self, g: &mut Graph, then: Then) {
        self.then = Some(then);
        self.again = true;
        if self.doc.unsaved() && self.panel.tab {
            self.leave(g);
            self.panel.ui.menu = Some(Menu::Ask);
            self.panel.touch();
        } else {
            self.go_on();
        }
    }
    /// what waited for the answer
    fn go_on(&mut self) {
        if let Some(t) = self.then.take() {
            self.wants.push(match t { Then::Close => Want::Close, Then::Open => Want::Open, Then::New => Want::New });
        }
    }
    /// the whole graph, as a file has it
    pub fn state(&mut self, g: &Graph) -> Json {
        self.doc.sync(g);
        self.doc.json()
    }
    /// it was written to a file (or not)
    pub fn saved(&mut self, how: Result<String, String>) {
        match how {
            Ok(name) => {
                self.doc.keep();
                self.say(&format!("Saved as {name}"));
                self.go_on();
            }
            Err(e) => {
                self.then = None;
                self.say(&e);
            }
        }
    }
    /// a picture was chosen, for a new item or in place of an old one
    pub fn picture(&mut self, g: &mut Graph, id: &Id, name: &str, url: String, (w, h): (u32, u32)) {
        self.begin(g, "");
        if let (Some(i), Some(key)) = (self.doc.find(id), self.state_of_picture.take()) {
            self.doc.put(i, &["clickableInfo", key], json!(url));
            return self.load(g);
        }
        if let Some(i) = self.doc.find(id) {
            self.doc.put(i, &["image_url"], json!(url));
            self.doc.put(i, &["name"], json!(name));
            return self.load(g);
        }
        // half as large as the view, in its middle
        let v = g.viewport;
        let short = |x: f64| crate::rows::evaluated(format!("{x:.3e}").parse().unwrap_or(x), 8);
        let wide = ((v[1] - v[0]) / 2.0).min((v[3] - v[2]) / 2.0 * w as f64 / h.max(1) as f64);
        let mut e = json!({ "type": "image", "image_url": url, "name": name, "width": short(wide), "height": short(wide * h as f64 / w.max(1) as f64), "center": format!("\\left({},{}\\right)", short((v[0] + v[1]) / 2.0), short((v[2] + v[3]) / 2.0)) });
        e["id"] = json!(self.doc.new_id());
        let at = self.panel.ui.chosen.as_ref().and_then(|c| self.doc.find(c)).map_or(0, |i| self.doc.end_of(i));
        if let Some(f) = at.checked_sub(1).and_then(|k| self.doc.list[k]["folderId"].as_str()) {
            e["folderId"] = json!(f);
        }
        let id: Id = e["id"].as_str().unwrap().into();
        self.doc.insert(at, e);
        self.load(g);
        self.choose(Some(id));
    }

    // ---------------------------------------------------------------- scripts

    /// A step of a script that is meant for the window (docs/engine.md); None if it is none of those. Some(Some(..)): what a click in it did.
    /// Those that work the list have the same names in tools/window.mjs, which does them in the real Desmos.
    pub fn step(&mut self, g: &mut Graph, step: &Json) -> Result<Option<Option<Done>>, String> {
        let item = |g: &Graph, j: &Json| -> Result<usize, String> {
            let t = j.as_str().map(String::from).unwrap_or_else(|| j.to_string());
            let named = |i: &crate::graph::Item| ["id", "title", "name"].iter().any(|k| i.json[k] == *t) || i.def.is_some_and(|d| g.names.list[d as usize] == t);
            g.items.iter().position(named).ok_or(format!("no item {t}"))
        };
        let two = |j: &Json| (j[0].as_f64().unwrap_or(0.0), j[1].as_f64().unwrap_or(0.0));
        let mut done = None;
        self.update(g);
        let s = self.scale;
        // a place in pixels of the graph, or the name of something
        let spot = |d: &Desk, j: &Json| -> Result<(f64, f64), String> {
            match j.as_str() {
                Some(name) => {
                    let key = || d.panel.keypad().and_then(|(w, h, shown)| d.panel.ui.keypad.place(name, w, h, shown));
                    // "key x" is that of the keypad
                    let at = match name.strip_prefix("key ") {
                        Some(k) => d.panel.keypad().and_then(|(w, h, shown)| d.panel.ui.keypad.place(k, w, h, shown)),
                        None => d.panel.named(name).map(|h| h.at).or_else(key),
                    };
                    at.map(|at| ((at[0] + at[2] / 2.0) as f64 * s, (at[1] + at[3] / 2.0) as f64 * s)).ok_or(format!("nothing is called {name}"))
                }
                None => Ok((two(j).0 * s, two(j).1 * s)),
            }
        };
        if let Some(open) = step["panel"].as_bool() {
            if open != self.panel.open {
                self.turn(g);
            }
        } else if let Some(w) = step["width"].as_f64() {
            self.panel.wide = Some(w as f32);
            self.fit(g);
        } else if let Some(y) = step["scroll"].as_f64() {
            self.panel.scroll((y * self.scale) as f32);
        } else if let Some(t) = step["search"].as_str() {
            self.panel.ui.search = (!t.is_empty()).then(|| t.to_string());
            self.panel.renew(&self.doc);
        } else if step["fold"] == "all" || step["unfold"] == "all" {
            let to = if step["fold"] == "all" { json!(true) } else { Json::Null };
            for i in 0..self.doc.list.len() {
                if self.doc.kind(i) == "folder" {
                    self.doc.put(i, &["collapsed"], to.clone());
                }
            }
            self.panel.renew(&self.doc);
        } else if !step["fold"].is_null() {
            let i = item(g, &step["fold"])?;
            self.act(g, Act::Caret(self.doc.id(i).as_str().into()));
        } else if !step["show"].is_null() {
            let i = item(g, &step["show"])?;
            if let Some(f) = self.doc.folder(i).filter(|&f| self.doc.list[f]["collapsed"] == true) {
                self.doc.put(f, &["collapsed"], Json::Null);
                self.panel.renew(&self.doc);
            }
            self.panel.show(i);
        } else if !step["whole"].is_null() {
            let i = item(g, &step["whole"])?;
            self.act(g, Act::MoreValues(self.doc.id(i).as_str().into()));
        } else if !step["hide"].is_null() {
            let i = item(g, &step["hide"])?;
            self.hide(g, i, 0);
        } else if !step["slide"].is_null() {
            let i = item(g, &step["slide"])?;
            self.slid = false;
            self.slide_to(g, i, step["to"].as_f64().unwrap_or(0.5), 300.0);
        } else if !step["press"].is_null() {
            let (x, y) = spot(self, &step["press"])?;
            // Desmos has a line more above it
            let y = y - step["less"].as_f64().unwrap_or(0.0) * s;
            self.move_to(g, x, y);
            self.shift(g, step["shift"] == true);
            self.press(g);
            done = self.release(g);
            self.shift(g, false);
        } else if !step["hold"].is_null() {
            let (x, y) = spot(self, &step["hold"])?;
            self.move_to(g, x, y);
            self.press(g);
            self.wait(g, step["for"].as_f64().unwrap_or(1000.0));
            done = self.release(g);
        } else if !step["move"].is_null() {
            let (x, y) = spot(self, &step["move"])?;
            self.move_to(g, x, y);
        } else if step["mouse"].is_array() {
            // from place to place in the window; the button goes down at the first and up at the last
            let all = step["mouse"].as_array().unwrap().clone();
            let count = step["steps"].as_u64().unwrap_or(1);
            let mut from = (0.0, 0.0);
            for (k, p) in all.iter().enumerate() {
                let to = if step["steps"].is_null() { two(p) } else { spot(self, p)? };
                if k == 0 {
                    self.move_to(g, to.0, to.1);
                    self.press(g);
                } else {
                    for n in 1..=count {
                        let t = n as f64 / count as f64;
                        self.move_to(g, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                    }
                }
                from = to;
            }
            if step["held"] != true {
                done = self.release(g);
            }
        } else if step["up"] == true {
            done = self.release(g);
        } else if let Some(k) = step["key"].as_str() {
            for _ in 0..step["times"].as_u64().unwrap_or(1) {
                self.update(g);
                self.key_named(g, k)?;
            }
        } else if let Some(t) = step["type"].as_str() {
            for c in t.chars() {
                self.key(g, Key::Text(c.to_string()), Mods::default());
            }
        } else if let Some(t) = step["paste"].as_str() {
            self.paste(g, t);
        } else if let Some(ms) = step["wait"].as_f64() {
            self.wait(g, ms);
        } else if step["size"].is_array() {
            let (w, h) = two(&step["size"]);
            self.resize(g, ((w * s).round() as u32, (h * s).round() as u32), s);
        } else if step["wheel"].is_array() {
            let (x, y) = two(&step["wheel"]);
            self.move_to(g, x, y);
            self.wheel(g, step["wheel"][2].as_f64().unwrap_or(1.0));
        } else if step["home"] == true {
            self.home(g);
        } else {
            return Ok(None);
        }
        self.again = true;
        Ok(Some(done))
    }
    fn wait(&mut self, g: &mut Graph, ms: f64) {
        let end = self.time + ms;
        while self.time < end - 1e-6 {
            self.update(g);
            self.at(g, (self.time + 1000.0 / 60.0).min(end));
        }
    }
    /// "ctrl+alt+x", "left", "enter"
    fn key_named(&mut self, g: &mut Graph, all: &str) -> Result<(), String> {
        let (mut m, mut key) = (Mods::default(), None);
        for k in all.split('+') {
            key = Some(match k.to_lowercase().as_str() {
                "ctrl" => { m.ctrl = true; continue }
                "alt" => { m.alt = true; continue }
                "shift" => { m.shift = true; continue }
                "left" => Key::Left, "right" => Key::Right, "up" => Key::Up, "down" => Key::Down, "home" => Key::Home, "end" => Key::End, "back" => Key::Back, "delete" => Key::Delete, "tab" => Key::Tab,
                "enter" => Key::Enter, "esc" | "escape" => Key::Escape, "space" => Key::Text(" ".into()),
                "pageup" | "pagedown" => { self.page(g, k == "pageup"); return Ok(()) }
                _ => Key::Text(k.into()),
            });
        }
        self.key(g, key.ok_or("a key without a name")?, m);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::What;
    use serde_json::json;

    fn graph(list: Json, paper: Json) -> Graph {
        let mut paper = paper;
        if paper["viewport"].is_null() {
            paper["viewport"] = json!({ "xmin": -10, "xmax": 10, "ymin": -6, "ymax": 6 });
        }
        Graph::load(&json!({ "graph": paper, "expressions": { "list": list } }), (1000.0, 600.0)).unwrap()
    }
    fn formulas(all: &[&str]) -> Json {
        all.iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l })).collect()
    }
    fn state_of(g: &Graph) -> Json {
        json!({ "graph": g.graph, "expressions": { "list": g.items.iter().map(|i| i.json.clone()).collect::<Vec<_>>() } })
    }
    /// a window whose graph has 1000 x 600 pixels, whatever stands beside it
    fn desk(g: &mut Graph, panel: bool, scale: f64) -> Desk {
        let state = state_of(g);
        let mut d = Desk::new(&state, g, panel);
        d.panel.wide = Some(380.0);
        let wide = if panel { 380.0 } else { 0.0 };
        d.resize(g, (((1000.0 + wide) * scale).round() as u32, (600.0 * scale).round() as u32), scale);
        d.update(g);
        d
    }
    /// where a place of the graph is on the screen
    fn seen(d: &Desk, g: &Graph, x: f64, y: f64) -> (f64, f64) {
        let v = g.viewport;
        let left = d.panel.paper(d.window, d.scale).0 as f64;
        (left + (x - v[0]) / (v[1] - v[0]) * d.paper().0 as f64 + 0.3 * d.scale, (v[3] - y) / (v[3] - v[2]) * d.paper().1 as f64 + 0.3 * d.scale)
    }
    fn value(g: &mut Graph, name: &str) -> f64 {
        let n = g.names.find(name).unwrap();
        g.fresh(n);
        g.defs[n as usize].val.num().v()
    }
    fn drag(d: &mut Desk, g: &mut Graph, from: (f64, f64), by: (f64, f64)) -> Option<Done> {
        d.update(g);
        d.move_to(g, from.0, from.1);
        d.press(g);
        for k in 1..=4 {
            d.move_to(g, from.0 + by.0 * k as f64 / 4.0, from.1 + by.1 * k as f64 / 4.0);
        }
        d.release(g)
    }

    /// tests/clicks.json again, with a mouse in the window: the list folded away, open, narrow and wide, on screens with other scalings
    #[test]
    fn clicks_land_where_they_did() {
        let all: Json = serde_json::from_str(include_str!("../tests/clicks.json")).unwrap();
        let mut count = 0;
        for (panel, wide, scale) in [(false, 380.0, 1.0), (true, 380.0, 1.0), (true, 333.0, 1.0), (true, 700.0, 1.0), (false, 380.0, 1.25), (true, 380.0, 1.25), (true, 321.0, 1.25), (true, 380.0, 1.5), (true, 555.0, 1.5), (false, 380.0, 1.5)] {
            for case in all.as_array().unwrap() {
                let mut g = graph(case["list"].clone(), json!({}));
                let mut d = Desk::new(&state_of(&g), &mut g, panel);
                d.panel.wide = Some(wide);
                let beside = if panel { wide as f64 } else { 0.0 };
                d.resize(&mut g, (((1000.0 + beside) * scale).round() as u32, (600.0 * scale) as u32), scale);
                d.update(&mut g);
                assert!((g.size.0 - 1000.0).abs() < 1.0 && g.size.1 == 600.0, "{:?}", g.size);
                for step in case["steps"].as_array().unwrap() {
                    let (x, y) = seen(&d, &g, step["click"][0].as_f64().unwrap(), step["click"][1].as_f64().unwrap());
                    // the button that brings the list back, and the tab, lie on the graph
                    if d.panel.hit(x, y).is_some() {
                        continue;
                    }
                    d.move_to(&mut g, x, y);
                    d.press(&mut g);
                    let done = d.release(&mut g);
                    let writes: serde_json::Map<String, Json> = done.iter().flat_map(|d| &d.writes).map(|w| (g.names.list[w.0 as usize].clone(), json!(crate::print::latex(&w.1)))).collect();
                    assert_eq!(done.is_some(), step["hit"].is_object(), "{} at {} (list {panel} {wide}, scaling {scale})", case["name"], step["click"]);
                    assert_eq!(json!(writes), step["writes"], "{} at {} (list {panel} {wide}, scaling {scale})", case["name"], step["click"]);
                    count += 1;
                }
            }
        }
        assert!(count > 1000, "{count}");
    }

    #[test]
    fn the_wheel_zooms_around_the_mouse_and_home_goes_back() {
        // (Desmos v1.13: one step at (5,3) of a view from -10 to 10 gives -9.1176 to 9.7059, back 17/16)
        for scale in [1.0, 1.5] {
            let mut g = graph(formulas(&["y=x"]), json!({}));
            let mut d = desk(&mut g, true, scale);
            let first = g.viewport;
            let at = seen(&d, &g, 5.0, 3.0);
            d.move_to(&mut g, at.0, at.1);
            assert!(!d.moved());
            d.wheel(&mut g, 1.0);
            let want = [-9.117647058823529, 9.705882352941174, -5.470588235294117, 5.823529411764706];
            assert!(g.viewport.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{:?}", g.viewport);
            assert!(d.moved());
            // what lay under the mouse still does
            assert!((d.place(&g, at).0 - 5.0).abs() < 1e-9);
            // the line reaches over the whole new view
            g.show(0);
            let What::Curves(c) = &g.shown[0].as_ref().unwrap().what else { panic!() };
            let end = c[0].lines[0].last().copied();
            let v = g.viewport;
            let mut same = graph(formulas(&["y=x"]), json!({ "viewport": { "xmin": v[0], "xmax": v[1], "ymin": v[2], "ymax": v[3] } }));
            same.show(0);
            let What::Curves(c) = &same.shown[0].as_ref().unwrap().what else { panic!() };
            assert_eq!(end, c[0].lines[0].last().copied());
            // the button in the corner, there as long as it has something to do
            d.update(&mut g);
            assert!(d.step(&mut g, &json!({ "press": "Default Viewport" })).is_ok());
            d.wait(&mut g, 400.0);
            assert_eq!(g.viewport, first);
            assert!(d.step(&mut g, &json!({ "press": "Default Viewport" })).is_err());
        }
    }

    #[test]
    fn empty_paper_can_be_dragged() {
        let mut g = graph(formulas(&["a=1", "\\operatorname{polygon}((-2,-2),(2,-2),(2,2),(-2,2))"]), json!({}));
        g.items[1].json["clickableInfo"] = json!({});
        let mut d = desk(&mut g, true, 1.25);
        let at = seen(&d, &g, 5.0, 1.0);
        drag(&mut d, &mut g, at, (125.0, 62.5));
        assert!(g.viewport.iter().zip([-12.0, 8.0, -5.0, 7.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{:?}", g.viewport);
        d.home(&mut g);
        // every pixel counts, as in Desmos
        d.wait(&mut g, 400.0);
        drag(&mut d, &mut g, at, (2.5, 2.5));
        assert!((g.viewport[0] + 10.04).abs() < 1e-9, "{:?}", g.viewport);
    }

    fn tap(d: &mut Desk, g: &mut Graph, x: f64, y: f64) {
        let at = seen(d, g, x, y);
        d.move_to(g, at.0, at.1);
        d.press(g);
        d.release(g);
    }
    /// a picture of 4 x 3 at (1,2), and one of a list
    fn pictures(more: &[&str]) -> Json {
        let mut list = json!([{ "type": "image", "id": "p", "image_url": "data:,", "center": "\\left(1,2\\right)", "width": "4", "height": "3" }, { "type": "image", "id": "l", "image_url": "data:,", "center": "[(-5,2),(-5,-3)]", "width": "c", "height": "2" }]);
        list.as_array_mut().unwrap().extend(formulas(more).as_array().unwrap().clone());
        list
    }
    /// what is done to a picture with the mouse stands in the document, one step back for each time
    #[test]
    fn a_picture_is_chosen_moved_and_stretched() {
        for (panel, scale) in [(true, 1.0), (true, 1.5), (false, 1.25)] {
            let mut g = graph(pictures(&["c=2"]), json!({}));
            let mut d = desk(&mut g, panel, scale);
            let field = |d: &Desk, key: &str| d.doc.json()["expressions"]["list"][0][key].as_str().unwrap().to_string();
            let chosen = |d: &mut Desk, g: &mut Graph| { let _ = d.hand.marks(g); d.hand.chosen() };
            tap(&mut d, &mut g, 2.0, 2.5);
            assert_eq!(chosen(&mut d, &mut g), Some(0));
            if panel { assert_eq!(d.panel.ui.chosen.as_deref(), Some("p")) }
            assert_eq!(d.doc.can(), (false, false), "choosing changes nothing");
            let seen_first = d.doc.version;
            let at = seen(&d, &g, 1.0, 2.0);
            drag(&mut d, &mut g, at, (50.0 * scale, 100.0 * scale));
            assert_eq!(field(&d, "center"), "\\left(2,0\\right)");
            assert!(d.doc.version > seen_first, "whoever listens is told");
            let at = seen(&d, &g, 4.0, 0.0);
            drag(&mut d, &mut g, at, (50.0 * scale, 30.0 * scale));
            assert_eq!([field(&d, "width"), field(&d, "height")], ["6", "3"]);
            let at = seen(&d, &g, 5.0, 1.5);
            drag(&mut d, &mut g, at, (-100.0 * scale, 50.0 * scale));
            assert_eq!([field(&d, "width"), field(&d, "height")], ["2", "1"]);
            for (center, width, height) in [("\\left(2,0\\right)", "6", "3"), ("\\left(2,0\\right)", "4", "3"), ("\\left(1,2\\right)", "4", "3")] {
                d.act(&mut g, Act::Undo);
                assert_eq!([field(&d, "center"), field(&d, "width"), field(&d, "height")], [center, width, height]);
            }
            assert_eq!(d.doc.can(), (false, true));
            d.act(&mut g, Act::Redo);
            assert_eq!(field(&d, "center"), "\\left(2,0\\right)");
            // one of a list has no handles, and on its middle the paper is taken hold of; that begins with the third event
            tap(&mut d, &mut g, -5.0, 2.0);
            assert_eq!(chosen(&mut d, &mut g), Some(1));
            let at = seen(&d, &g, -5.0, 2.0);
            drag(&mut d, &mut g, at, (40.0 * scale, 0.0));
            assert!((g.viewport[0] + 10.4).abs() < 1e-9 && value(&mut g, "c") == 2.0, "{:?}", g.viewport);
            tap(&mut d, &mut g, 8.0, 5.0);
            assert_eq!(chosen(&mut d, &mut g), None);
        }
    }
    #[test]
    fn keys_for_a_chosen_picture() {
        for (key, left, chosen) in [(Key::Delete, 1, None), (Key::Back, 1, None), (Key::Escape, 2, None)] {
            let mut g = graph(pictures(&[]), json!({}));
            let mut d = desk(&mut g, true, 1.0);
            tap(&mut d, &mut g, 2.0, 2.5);
            assert_eq!(d.panel.ui.chosen.as_deref(), Some("p"));
            d.key(&mut g, key, Mods::default());
            assert_eq!((d.doc.list.len(), d.panel.ui.chosen.as_deref()), (left, chosen));
        }
    }
    /// a name that is written and a number beside it that was typed; a click action takes the picture instead
    #[test]
    fn what_a_picture_hangs_on() {
        let mut list = pictures(&["a=1", "c=2"]);
        list[0]["center"] = json!("\\left(2a-1,2\\right)");
        let mut g = graph(list, json!({ "userLockedViewport": true }));
        let mut d = desk(&mut g, true, 1.0);
        tap(&mut d, &mut g, 2.0, 2.5);
        let at = seen(&d, &g, 1.0, 2.0);
        drag(&mut d, &mut g, at, (100.0, 100.0));
        d.doc.sync(&g);
        let list = d.doc.json()["expressions"]["list"].clone();
        assert_eq!((list[0]["center"].as_str(), list[2]["latex"].as_str()), (Some("\\left(2a-1,0\\right)"), Some("a=2")));
        // one that can't be had is not there for the mouse
        d.choose(None);
        d.panel.ui.failed.insert("data:,".into());
        let scene = &mut crate::scene::Scene::new(&g, (vec![[None; 3]; g.items.len()], vec![]), 1.0);
        d.marks(&mut g, scene);
        tap(&mut d, &mut g, 4.0, 0.5);
        assert_eq!(d.panel.ui.chosen, None);
    }

    #[test]
    fn a_locked_graph_stays() {
        let mut g = graph(formulas(&["a=1", "\\left(a,2\\right)"]), json!({ "userLockedViewport": true }));
        let mut d = desk(&mut g, true, 1.0);
        let at = seen(&d, &g, 5.0, 1.0);
        drag(&mut d, &mut g, at, (100.0, 50.0));
        d.move_to(&mut g, at.0, at.1);
        d.wheel(&mut g, 3.0);
        assert_eq!(g.viewport, [-10.0, 10.0, -6.0, 6.0]);
        assert!(!d.moved());
        // points move all the same (as in Desmos)
        let at = seen(&d, &g, 1.0, 2.0);
        drag(&mut d, &mut g, at, (73.0, -41.0));
        assert!((value(&mut g, "a") - 2.46).abs() < 1e-9);
    }

    /// what the real Desmos (v1.13) wrote when a point was dragged 73 pixels to the right and 41 up; 0.02 a pixel
    #[test]
    fn points_are_dragged_as_in_desmos() {
        let clickable = json!({ "enabled": true, "latex": "c\\to c+1" });
        for (latex, more, at, want) in [
            ("(a,b)", json!({}), [1.0, 2.0], [2.46, 2.82]), ("(a,2)", json!({}), [1.0, 2.0], [2.46, 2.0]), ("(1,b)", json!({}), [1.0, 2.0], [1.0, 2.82]), ("(a,f(a))", json!({}), [1.0, 1.0], [2.46, 2.0]),
            ("P=(a,b)", json!({}), [1.0, 2.0], [2.46, 2.82]), ("(a,a)", json!({}), [1.0, 1.0], [2.46, 2.0]), ("([a,a+2],b)", json!({}), [1.0, 2.0], [1.0, 2.0]),
            ("(a,b)", json!({ "dragMode": "X" }), [1.0, 2.0], [2.46, 2.0]), ("(a,b)", json!({ "dragMode": "Y" }), [1.0, 2.0], [1.0, 2.82]), ("(a,b)", json!({ "dragMode": "NONE" }), [1.0, 2.0], [1.0, 2.0]),
            ("(a,b)", json!({ "dragMode": "XY" }), [1.0, 2.0], [2.46, 2.82]), ("(a,b)", json!({ "dragMode": "AUTO" }), [1.0, 2.0], [2.46, 2.82]),
            ("(a,b)", json!({ "hidden": true }), [1.0, 2.0], [1.0, 2.0]), ("(a,b)", json!({ "hidden": true, "showLabel": true, "label": "hello" }), [1.0, 2.0], [1.0, 2.0]),
            ("(a,b)", json!({ "clickableInfo": clickable }), [1.0, 2.0], [2.46, 2.82]), ("(a,2)\\left\\{a<3\\right\\}", json!({}), [1.0, 2.0], [1.0, 2.0]),
        ] {
            for scale in [1.0, 1.25, 1.5] {
                let mut list = formulas(&["a=1", "b=2", "f(x)=x^2", "c=0", latex]);
                list[2]["hidden"] = json!(true);
                more.as_object().unwrap().iter().for_each(|(k, v)| list[4][k] = v.clone());
                let mut g = graph(list, json!({ "userLockedViewport": true }));
                let mut d = desk(&mut g, true, scale);
                let from = seen(&d, &g, at[0], at[1]);
                drag(&mut d, &mut g, from, (73.0 * scale, -41.0 * scale));
                let now = [value(&mut g, "a"), value(&mut g, "b")];
                assert!((now[0] - want[0]).abs() < 1e-9 && (now[1] - want[1]).abs() < 1e-9, "{latex} {more}: {now:?}, Desmos {want:?}");
                assert_eq!(value(&mut g, "c"), 0.0, "a point that was dragged was not clicked");
            }
        }
    }
    /// tests/dragged.json: what the real Desmos wrote into a=1, b=1.5, a_1=1 and the point itself when it was dragged 100 pixels to the right and 50 up
    #[test]
    fn formulas_are_dragged_as_in_desmos() {
        let all: Json = serde_json::from_str(include_str!("../tests/dragged.json")).unwrap();
        let mut wrong = vec![];
        for row in all.as_array().unwrap() {
            let latex = row[0].as_str().unwrap();
            let mut g = graph(formulas(&["a=1", "b=1.5", "c=1+1", "a_1=1", latex]), json!({ "userLockedViewport": true }));
            let mut d = desk(&mut g, true, 1.0);
            let from = seen(&d, &g, row[1][0].as_f64().unwrap(), row[1][1].as_f64().unwrap());
            drag(&mut d, &mut g, from, (100.0, -50.0));
            let state = d.state(&g);
            let ours: Vec<String> = [0, 1, 3, 4].map(|i| state["expressions"]["list"][i]["latex"].as_str().unwrap().replace("\\left", "").replace("\\right", "")).into();
            let theirs: Vec<String> = row[2].as_array().unwrap().iter().map(|s| s.as_str().unwrap().replace("\\left", "").replace("\\right", "").replace("a_{1}", "a_1")).collect();
            if ours.iter().map(|s| s.replace("a_{1}", "a_1")).ne(theirs.iter().cloned()) {
                wrong.push(format!("{latex}: {}, Desmos {}", ours.join(" "), theirs.join(" ")));
            }
        }
        assert!(wrong.is_empty(), "{} differ:\n{}", wrong.len(), wrong.join("\n"));
    }
    /// points that are numbers and nothing else
    #[test]
    fn a_point_of_numbers() {
        for (latex, mode, want) in [("(1,2)", "AUTO", "(1,2)"), ("(1,2)", "XY", "(2.46,2.82)"), ("(1,2)", "X", "(2.46,2)"), ("P=(1,2)", "AUTO", "(2.46,2.82)"), ("P=(1,2)", "NONE", "(1,2)")] {
            let mut list = formulas(&[latex]);
            list[0]["dragMode"] = json!(mode);
            let mut g = graph(list, json!({ "userLockedViewport": true }));
            let mut d = desk(&mut g, false, 1.0);
            let from = seen(&d, &g, 1.0, 2.0);
            drag(&mut d, &mut g, from, (73.0, -41.0));
            let p = g.point_at(0).unwrap();
            assert_eq!(format!("({},{})", p[0], p[1]), want, "{latex} {mode}");
        }
    }
    #[test]
    fn a_point_that_can_be_moved_is_not_clicked() {
        // (as in Desmos, whether it is moved or not)
        let mut list = formulas(&["a=1", "c=0", "(a,2)"]);
        list[2]["clickableInfo"] = json!({ "enabled": true, "latex": "c\\to c+1" });
        let mut g = graph(list, json!({}));
        let mut d = desk(&mut g, true, 1.25);
        let at = seen(&d, &g, 1.05, 2.0);
        assert!(drag(&mut d, &mut g, at, (0.0, 0.0)).is_none());
        assert_eq!((value(&mut g, "a"), value(&mut g, "c")), (1.0, 0.0));
        drag(&mut d, &mut g, at, (30.0, 0.0));
        assert_eq!(value(&mut g, "c"), 0.0);
        assert!(value(&mut g, "a") > 1.4);
    }
    #[test]
    fn a_dragged_point_keeps_to_the_slider() {
        // (Desmos: 3, and 4.5)
        for (slider, want) in [(json!({ "min": "0", "max": "3", "hardMin": true, "hardMax": true }), 3.0), (json!({ "step": "0.5", "min": "0", "max": "10", "hardMin": true, "hardMax": true }), 4.5), (json!({ "min": "0", "max": "3" }), 4.46)] {
            let mut list = formulas(&["a=1", "b=2", "(a,b)"]);
            list[0]["slider"] = slider.clone();
            let mut g = graph(list, json!({}));
            let mut d = desk(&mut g, true, 1.0);
            let at = seen(&d, &g, 1.0, 2.0);
            drag(&mut d, &mut g, at, (173.0, -41.0));
            assert!((value(&mut g, "a") - want).abs() < 1e-9, "{slider}: {}", value(&mut g, "a"));
        }
    }

    #[test]
    fn sliders_in_the_list() {
        let hard = |min: &str, max: &str, step: &str| json!({ "hardMin": true, "hardMax": true, "min": min, "max": max, "step": step });
        // the formula, its slider, where the knob is put, what comes out
        for (latex, slider, part, want) in [
            ("a=1", json!({}), 0.0, -10.0), ("a=1", json!({}), 1.0, 10.0), ("a=1", json!({}), 0.533, 0.7), ("a=52", json!({}), 1.0, 52.0), ("a=-37.5", json!({}), 0.0, -37.5),
            ("a=3", json!({ "min": "0", "max": "7" }), 0.0, -10.0), // ends that are not hard don't count
            ("a=3", hard("0", "7", "0.5"), 0.33, 2.5), ("a=3", hard("0", "7", "2"), 1.0, 7.0), ("a=3", hard("0", "m+5", ""), 1.0, 8.0), ("a=3", hard("1", "2", ""), 0.5, 1.5), ("a=0", hard("0", "1", "0.1"), 0.3, 0.3),
            ("a=3", hard("0", "0.001", ""), 0.5, 0.0005), ("a=3", hard("3", "3", "1"), 0.7, 3.0),
        ] {
            let mut list = formulas(&["m=3", latex]);
            if slider != json!({}) {
                list[1]["slider"] = slider.clone();
            }
            let mut g = graph(list, json!({}));
            let mut d = desk(&mut g, true, 1.25);
            d.slide_to(&mut g, 1, part, 300.0);
            assert_eq!(value(&mut g, "a"), want, "{latex} {slider} at {part}");
        }
        // no number, no slider
        let mut g = graph(formulas(&["a=1+1", "f(x)=3", "5", "b=[1]", "c=(1,2)"]), json!({}));
        assert!((0..5).all(|i| g.slider(i).is_none()));
    }
    #[test]
    fn a_slider_is_dragged_with_the_mouse() {
        for scale in [1.0, 1.25, 1.5] {
            let mut list = formulas(&["a=1", "b=a+1"]);
            list[0]["slider"] = json!({ "hardMin": true, "hardMax": true, "min": "0", "max": "10", "step": "1" });
            let mut g = graph(list, json!({}));
            let mut d = desk(&mut g, true, scale);
            let (y, from, to) = d.panel.hits.iter().find_map(|h| match h.act { Act::Track(_, a, b) => Some(((h.at[1] as f64 + 11.0) * scale, a as f64 * scale, b as f64 * scale)), _ => None }).unwrap();
            drag(&mut d, &mut g, (from + (to - from) * 0.1, y), ((to - from) * 0.62, 30.0));
            assert_eq!((value(&mut g, "a"), value(&mut g, "b")), (7.0, 8.0));
            // far beyond its end
            drag(&mut d, &mut g, (from + 1.0, y), (5000.0, 0.0));
            assert_eq!(value(&mut g, "a"), 10.0);
            assert_eq!(g.viewport, [-10.0, 10.0, -6.0, 6.0], "the paper stood still");
        }
    }

    #[test]
    fn hiding_with_the_dot() {
        let list = json!([{ "type": "folder", "id": "f", "title": "F" }, { "type": "expression", "id": "1", "folderId": "f", "latex": "(1,2)", "color": "#ff0000" }, { "type": "expression", "id": "2", "folderId": "f", "latex": "y=x", "hidden": true },
            { "type": "expression", "id": "3", "latex": "(3,2)", "showLabel": true, "label": "x", "clickableInfo": { "enabled": true, "latex": "c\\to 1" } }, { "type": "expression", "id": "4", "latex": "c=0" }]);
        let mut g = graph(list, json!({}));
        let mut d = desk(&mut g, true, 1.0);
        let drawn = |g: &mut Graph| (0..4).filter(|&i| { g.show(i); !matches!(g.shown[i].as_ref().unwrap().what, What::Nothing) && !g.items[i].label_only }).collect::<Vec<_>>();
        let press = |d: &mut Desk, g: &mut Graph, i: usize| {
            d.update(g);
            let act = Act::Icon(d.doc.id(i).as_str().into(), 0);
            let h = d.panel.hits.iter().find(|h| h.act == act).unwrap_or_else(|| panic!("no sign for {i}")).at;
            drag(d, g, ((h[0] + 5.0) as f64, (h[1] + 8.0) as f64), (0.0, 0.0));
        };
        assert_eq!(drawn(&mut g), [1, 3]);
        press(&mut d, &mut g, 1);
        assert_eq!(drawn(&mut g), [3]);
        press(&mut d, &mut g, 1);
        press(&mut d, &mut g, 2);
        assert_eq!(drawn(&mut g), [1, 2, 3]);
        // a folder takes everything in it along, and gives it back as it was
        press(&mut d, &mut g, 0);
        assert_eq!(drawn(&mut g), [3]);
        press(&mut d, &mut g, 0);
        assert_eq!(drawn(&mut g), [1, 2, 3]);
        // of a hidden point its label is left, and that can be clicked
        press(&mut d, &mut g, 3);
        assert!(g.items[3].label_only && !g.items[3].hidden && g.hit(3.0, 2.0) == Some((3, 1)));
        // a number has no dot
        assert!(d.panel.hits.iter().all(|h| h.act != Act::Icon("4".into(), 0)));
    }

    fn long_graph(n: usize) -> Graph {
        let mut list = vec![];
        for f in 0..n / 10 {
            list.push(json!({ "type": "folder", "id": format!("f{f}"), "title": format!("Folder {f}"), "collapsed": f % 2 == 1 }));
            for k in 0..9 {
                list.push(json!({ "type": "expression", "id": format!("{f}.{k}"), "folderId": format!("f{f}"), "latex": format!("n_{{ame{}}}=c+{k}", f * 10 + k) }));
            }
        }
        list.push(json!({ "type": "expression", "id": "c", "latex": "c=1", "secret": true }));
        graph(list.into(), json!({}))
    }

    #[test]
    fn folders_open_and_close() {
        let mut g = long_graph(40);
        let mut d = desk(&mut g, true, 1.0);
        let shown = |d: &Desk| d.panel.rows.clone();
        // folders 1 and 3 were saved closed; behind the last item is an empty row
        assert_eq!(shown(&d), (0..=10).chain(20..=30).chain([40, 41]).collect::<Vec<_>>());
        d.step(&mut g, &json!({ "press": "Collapse: Folder 1" })).unwrap();
        assert_eq!(shown(&d), [0, 10].into_iter().chain(20..=30).chain([40, 41]).collect::<Vec<_>>());
        d.step(&mut g, &json!({ "press": "Expand: Folder 1" })).unwrap();
        assert_eq!(shown(&d).len(), 24);
        // found by name, with the folder it lies in; Enter leads to its place
        d.step(&mut g, &json!({ "key": "ctrl+f" })).unwrap();
        d.step(&mut g, &json!({ "type": "n_ame12" })).unwrap();
        assert_eq!(shown(&d), [10, 13, 41]);
        d.step(&mut g, &json!({ "key": "back" })).unwrap();
        d.step(&mut g, &json!({ "type": "3=" })).unwrap();
        assert_eq!((d.panel.ui.search.as_deref(), shown(&d)), (Some("n_{ame13}="), vec![10, 14, 41]));
        d.step(&mut g, &json!({ "key": "enter" })).unwrap();
        assert!(d.panel.ui.search.is_none() && d.panel.ui.focused("1.3", "latex"));
    }
    /// which items Desmos found for what was typed, each with the folder it lies in
    #[test]
    fn found_as_in_desmos() {
        let e = |id: &str, latex: &str| json!({ "type": "expression", "id": id, "latex": latex });
        let list = json!([e("1", "y=\\sin\\left(x\\right)"), e("2", "a_{bc}=1"), e("3", "b=\\frac{a_{bc}}{2}"), { "type": "text", "id": "4", "text": "sin note 2 abc" }, { "type": "folder", "id": "5", "title": "abc sin" },
            { "type": "expression", "id": "6", "latex": "x^{2}", "folderId": "5" }, { "type": "table", "id": "7", "columns": [{ "id": "8", "latex": "x_{1}", "values": ["1", "2"] }, { "id": "9", "latex": "y_{1}", "values": ["", "2"] }] },
            { "type": "expression", "id": "10", "latex": "\\left(1,2\\right)", "showLabel": true, "label": "hello" }, e("11", "c=5.2")]);
        let mut g = Graph::load(&json!({ "graph": {}, "expressions": { "list": list } }), (1000.0, 600.0)).unwrap();
        let mut wrong = vec![];
        for (typed, theirs) in [("sin", "1 4 5"), ("abc", "4 5"), ("a_bc", "2 3"), ("2", "3 4 5 6 7 10 11"), ("note", "4"), ("/2", ""), ("x^2", "5 6"), ("hello", "10"), ("x_1", "7"), ("5.", "11"), ("A", ""), ("sin note", ""), ("y=", "1"),
            ("\"", ""), ("=1", "2"), ("(1,2)", "10"), ("b", "2 3 4 5"), ("(", "1 10"), ("1/2", ""), ("pi", "")] {
            let mut d = desk(&mut g, true, 1.0);
            d.step(&mut g, &json!({ "key": "ctrl+f" })).unwrap();
            d.step(&mut g, &json!({ "type": typed })).unwrap();
            let ours: Vec<String> = d.panel.rows.iter().filter(|&&r| r < d.doc.list.len()).map(|&r| d.doc.id(r)).collect();
            if ours.join(" ") != theirs { wrong.push(format!("{typed}: {} not {theirs}", ours.join(" "))) }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
    #[test]
    fn other_random_numbers() {
        let mut g = graph(json!([{ "type": "expression", "id": "1", "latex": "a=\\operatorname{random}\\left(\\right)" }]), json!({}));
        let mut d = desk(&mut g, true, 1.0);
        let now = |g: &mut Graph| g.eval("a").unwrap().0.num().v();
        let first = now(&mut g);
        d.step(&mut g, &json!({ "press": "Randomize" })).unwrap();
        assert_ne!(now(&mut g), first);
        assert_eq!(d.doc.head["randomSeed"].as_str().map(str::len), Some(32));
        d.step(&mut g, &json!({ "press": "Undo" })).unwrap();
        assert_eq!(now(&mut g), first);
        // without them the button isn't there
        let mut g = graph(json!([{ "type": "expression", "id": "1", "latex": "a=1" }]), json!({}));
        assert!(desk(&mut g, true, 1.0).step(&mut g, &json!({ "press": "Randomize" })).is_err());
    }
    /// a graph without a list, as games are opened: the space bar stops the ticker, Escape closes
    #[test]
    fn keys_of_a_graph_alone() {
        let mut g = Graph::load(&json!({ "graph": {}, "expressions": { "list": [], "ticker": { "handlerLatex": "a\\to 1" } } }), (1000.0, 600.0)).unwrap();
        let mut d = Desk::new(&json!({ "graph": {}, "expressions": { "list": [] } }), &mut g, false);
        d.key(&mut g, Key::Text(" ".into()), Mods::default());
        assert!(d.panel.ui.playing);
        d.key(&mut g, Key::Escape, Mods::default());
        assert_eq!(d.wants, [Want::Close]);
    }

    /// rows are set when they are seen, and again when their value changes; nothing is worked out for the others
    #[test]
    fn only_what_is_seen_is_worked_out() {
        let mut g = long_graph(3000);
        let mut d = desk(&mut g, true, 1.0);
        d.step(&mut g, &json!({ "unfold": "all" })).unwrap();
        d.update(&mut g);
        assert_eq!(d.panel.rows.len(), 3002);
        assert!(d.panel.set < 60, "{} rows set", d.panel.set);
        assert!(g.count < 60, "{} definitions worked out", g.count);
        let (rows, worked) = (d.panel.set, g.count);
        g.now += 1;
        assert!(!d.update(&mut g));
        assert_eq!((d.panel.set, g.count), (rows, worked));
        let c = g.names.find("c").unwrap();
        g.write(vec![(c, Val::Num(crate::num::int(5)))]);
        assert!(d.update(&mut g));
        assert!(d.panel.set - rows < 30 && g.count - worked < 30, "{} rows, {} definitions", d.panel.set - rows, g.count - worked);
        // folded away it asks for nothing
        d.turn(&mut g);
        d.update(&mut g);
        let worked = g.count;
        g.write(vec![(c, Val::Num(crate::num::int(6)))]);
        assert!(!d.update(&mut g));
        assert_eq!(g.count, worked);
    }

    #[test]
    fn scrolling_stops_at_the_ends() {
        let mut g = long_graph(3000);
        let mut d = desk(&mut g, true, 1.5);
        d.step(&mut g, &json!({ "unfold": "all" })).unwrap();
        d.move_to(&mut g, 100.0, 300.0);
        d.wheel(&mut g, 5.0);
        d.update(&mut g);
        assert!(matches!(d.panel.hit(300.0, 100.0).map(|h| h.act.clone()), Some(Act::Field(p, ..)) if p == Place::new("f0", "title")));
        let before = d.panel.set;
        d.wheel(&mut g, -1e6);
        d.update(&mut g);
        // the last row is seen, with its slider and air below it
        let at = d.panel.hits.iter().find(|h| matches!(&h.act, Act::Track(id, ..) if &**id == "c")).unwrap().at;
        assert!(at[1] > 400.0 && at[1] + at[3] < 540.0, "{at:?}");
        assert!(d.panel.set - before < 150, "{} rows set on the way", d.panel.set - before);
        assert_eq!(g.viewport[0], -10.0);
    }

    #[test]
    fn width_and_folding_away() {
        let mut g = long_graph(40);
        let mut d = desk(&mut g, true, 1.25);
        assert_eq!((d.panel.pixels(d.window.0, 1.25), g.size), (475, (1000.0, 600.0)));
        // the edge
        drag(&mut d, &mut g, (473.0, 300.0), (125.0, 0.0));
        assert_eq!(d.panel.pixels(d.window.0, 1.25), 600);
        assert_eq!(g.size.0, 900.0);
        assert_eq!((g.viewport[0], g.viewport[1]), (-10.0, 10.0));
        // (Desmos: no narrower than 320, and 200 are left for the graph)
        drag(&mut d, &mut g, (598.0, 300.0), (-5000.0, 0.0));
        assert_eq!(d.panel.pixels(d.window.0, 1.25), 400);
        drag(&mut d, &mut g, (398.0, 300.0), (5000.0, 0.0));
        assert_eq!(d.panel.pixels(d.window.0, 1.25), 1725 - 250);
        // away, and back with its width
        d.turn(&mut g);
        assert_eq!((d.paper().0, g.size.0), (1725, 1380.0));
        d.step(&mut g, &json!({ "press": "Show List" })).unwrap();
        assert_eq!(d.paper().0, 250);
        // in a narrow window the list lies below the graph
        for w in [1, 100, 260, 420, 560] {
            d.resize(&mut g, (w, 300), 1.25);
            d.update(&mut g);
            assert_eq!(d.paper(), (w, 126));
        }
    }

    #[test]
    fn a_graph_without_items() {
        let mut g = graph(json!([]), json!({}));
        let mut d = desk(&mut g, true, 1.0);
        d.move_to(&mut g, 100.0, 300.0);
        d.wheel(&mut g, -3.0);
        d.press(&mut g);
        assert!(d.release(&mut g).is_none());
        d.page(&mut g, false);
        assert!(d.update(&mut g) && !d.update(&mut g));
    }

    /// kinds of items that have no value, are in error, or can't be drawn: every row is there
    #[test]
    fn every_kind_of_item_has_a_row() {
        let mut list = formulas(&["z=q_{uite}+1", "", "f(x)=x^{2}+u", "a=1", "a=2", "y>x", "s=a\\to a+1", "L=[1...40]", "[]", "c=\\operatorname{rgb}([1,2],3,4)", "\\operatorname{polygon}((1,1),(2,1),(2,2))", "1/0", "\\frac{", "h=\\operatorname{random}(3)"]);
        for more in [json!({ "type": "table", "id": "t", "columns": [{ "latex": "x_{1}" }, { "latex": "" }] }), json!({ "type": "image", "id": "i", "image_url": "", "center": "(q,1)" }), json!({ "type": "text", "id": "n" }), json!({ "type": "folder", "id": "g" }), json!({ "type": "something", "id": "?" }), json!({ "type": "simulation", "id": "m" })] {
            list.as_array_mut().unwrap().push(more);
        }
        let mut g = graph(list, json!({}));
        for wide in [320.0, 380.0, 900.0] {
            let mut d = Desk::new(&state_of(&g), &mut g, true);
            d.panel.wide = Some(wide);
            d.resize(&mut g, (1200, 4000), 1.0);
            d.update(&mut g);
            assert_eq!(d.panel.set, g.listed + 1);
            assert!(d.side().vertices.iter().all(|v| v.at.iter().all(|x| x.is_finite())));
        }
    }

    /// tests/window.json: the same steps in the real Desmos (tools/window-cases.mjs) and here, and the state after them
    /// the open menu of an item: its box, what can be pressed in it, what the keys work
    /// the button with the house shows after zooming, and leads back to where this graph began, not the one before it
    #[test]
    fn home_in_space() {
        let space = |x: f64| json!({ "graph": { "product": "graphing-3d", "threeDMode": true, "viewport": { "xmin": -x, "xmax": x, "ymin": -x, "ymax": x, "zmin": -x, "zmax": x } }, "expressions": { "list": [] } });
        let mut g = Graph::load(&space(5.0), (1000.0, 600.0)).unwrap();
        let mut d = Desk::new(&space(5.0), &mut g, true);
        d.resize(&mut g, (1400, 800), 1.0);
        d.update(&mut g);
        d.open(&mut g, &space(20.0)).unwrap();
        d.update(&mut g);
        g.space.as_mut().unwrap().view = [-1.0, 1.0, -1.0, 1.0, -1.0, 1.0];
        d.home(&mut g);
        assert_eq!(g.space.as_ref().unwrap().view, [-20.0, 20.0, -20.0, 20.0, -20.0, 20.0]);
    }
    fn menu_of(d: &mut Desk, g: &mut Graph) -> Json {
        d.update(g);
        if d.sign_of().is_none() {
            return json!({ "menu": null });
        }
        let all = d.panel.menu_hits();
        let field = d.panel.ui.focus.as_ref().map(|f| if &*f.place.path == "description" { "text" } else { "field" }.to_string());
        let stop = d.panel.ui.stop.as_ref().map(|s| match &*s.0 { "" => "sign", crate::panel::FIRST => &all.iter().find(|h| h.act != Act::Nothing).unwrap().name, n => n }.to_string());
        json!({ "menu": all[0].at, "holds": all.iter().filter(|h| !matches!(h.act, Act::Nothing | Act::Field(..) | Act::Index(_))).map(|h| h.name.to_string()).collect::<Vec<_>>(), "works": field.or(stop) })
    }
    /// the row of the ticker, as tools/window-cases.mjs says it
    fn ticker_of(d: &mut Desk, g: &mut Graph) -> Json {
        d.update(g);
        d.at(g, d.time);
        let s = d.panel.ui.ticker.clone();
        let row = crate::panel::ticker(&d.doc);
        let text = d.doc.head["expressions"]["ticker"]["handlerLatex"].as_str().unwrap_or("").to_string();
        let mut names: Vec<_> = s.names.iter().take(4).map(|n| crate::parse::shown_name(n).replace('_', "")).collect();
        if s.names.len() > 1 { names.push("all".into()) }
        if row { json!({ "ticker": s.wrong, "step": s.step, "off": s.off() || text.is_empty(), "swings": d.swings.is_some(), "names": names }) } else { json!({ "ticker": null }) }
    }
    fn other_ticker(a: &Json, b: &Json) -> Option<String> {
        // Desmos reads the formula out before it says what is wrong with it
        let same = match (a["ticker"].as_str(), b["ticker"].as_str()) { (Some(a), Some(b)) => b.ends_with(a), (a, b) => a == b };
        (!same || ["step", "off", "swings", "names"].iter().any(|k| a[k] != b[k])).then(|| format!("the ticker says\n    {a}\n  and not\n    {b}"))
    }
    fn other_menu(a: &Json, b: &Json) -> Option<String> {
        if a["menu"].is_null() || b["menu"].is_null() {
            return (a["menu"] != b["menu"]).then(|| format!("the menu is {} and not {}", a["menu"], b["menu"]));
        }
        if a["holds"] != b["holds"] || a["works"] != b["works"] {
            return Some(format!("in the menu, ours\n    {} works {}\n  theirs\n    {} works {}", a["holds"], a["works"], b["holds"], b["works"]));
        }
        (0..4).any(|k| (a["menu"][k].as_f64().unwrap() - b["menu"][k].as_f64().unwrap()).abs() > 0.6).then(|| format!("the menu lies at {} and not {}", a["menu"], b["menu"]))
    }
    #[test]
    fn the_window_as_in_desmos() {
        let all: Json = serde_json::from_str(include_str!("../tests/window.json")).unwrap();
        let only = std::env::var("CASE").ok();
        let (mut bad, mut count) = (vec![], 0);
        for case in all.as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            if only.as_ref().is_some_and(|o| o != name) {
                continue;
            }
            let mut state = crate::doc::Doc::blank();
            if !case["list"].as_array().unwrap().is_empty() { state["expressions"]["list"] = case["list"].clone() }
            if case["ticker"].is_object() { state["expressions"]["ticker"] = case["ticker"].clone() }
            let mut g = Graph::load(&state, (800.0, 800.0)).unwrap();
            let mut d = Desk::new(&state, &mut g, true);
            d.resize(&mut g, (1200, 800), 1.0);
            let mut seen = case["seen"].as_array().unwrap().iter();
            for (k, step) in case["steps"].as_array().unwrap().iter().enumerate() {
                if step == "menu" || step == "ticker" {
                    let Some(want) = seen.next() else { break };
                    count += 1;
                    if let Some(t) = if step == "menu" { other_menu(&menu_of(&mut d, &mut g), want) } else { other_ticker(&ticker_of(&mut d, &mut g), want) } {
                        bad.push(format!("{name}, after step {k}: {t}"));
                        break;
                    }
                    continue;
                }
                if step != "report" {
                    if let Err(e) = d.step(&mut g, step) {
                        bad.push(format!("{name}, step {k} {step}: {e}"));
                        break;
                    }
                    continue;
                }
                let Some(want) = seen.next() else { break };
                count += 1;
                let now = d.state(&g);
                let typing = d.panel.ui.focus.as_ref().map(|f| if d.panel.ui.menu.is_some() { String::new() } else { f.place.id.to_string() });
                let mut ours = json!({ "list": now["expressions"]["list"], "graph": now["graph"], "selected": d.panel.ui.chosen.as_deref(), "typing": typing, "undo": d.doc.can().0, "redo": d.doc.can().1 });
                if now["expressions"]["ticker"].is_object() {
                    ours["ticker"] = now["expressions"]["ticker"].clone();
                }
                let (a, b) = (same_ids(&ours, &case["list"]), same_ids(want, &case["list"]));
                let mut diff = vec![];
                differences(&a, &b, "", &mut diff);
                if case["loose"] == true { diff.retain(|d| !d.contains("latex")) }
                if !diff.is_empty() {
                    bad.push(format!("{name}, after step {k}:\n    {}", diff.join("\n    ")));
                    break;
                }
            }
        }
        assert!(bad.is_empty(), "{} differ, {count} reports the same or not:\n{}", bad.len(), bad.join("\n"));
    }
    /// The buttons below formulas; the answers are those of Desmos
    #[test]
    fn buttons_below_formulas() {
        let open = |list: Json| {
            let mut state = crate::doc::Doc::blank();
            state["expressions"]["list"] = list;
            let mut g = Graph::load(&state, (800.0, 800.0)).unwrap();
            let mut d = Desk::new(&state, &mut g, true);
            d.resize(&mut g, (1200, 800), 1.0);
            (g, d)
        };
        let latex = |d: &Desk| d.doc.list.iter().map(|e| e["latex"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
        let id = || Id::from("1");
        let table = |kind: &str, log: bool| json!({ "type": "table", "id": "1", "columns": [
            { "id": "a", "color": "#000", "hidden": true, "latex": "x_{1}", "values": ["1", "2", "3", "4", "5", "6"] },
            { "id": "b", "color": "#2d70b3", "latex": "y_{1}", "values": ["2", "3", "5", "9", "15", "28"] }],
            "regression": { "type": kind, "columnIds": { "x": "a", "y": "b" }, "id": "5", "color": "#2d70b3", "lineStyle": "SOLID", "hidden": false, "isLogMode": log, "residualVariable": "e_{1}" } });
        // what each model finds for the same numbers
        for (kind, log, want) in [
            ("linear", false, "y=4.85714x-6.66667"),
            ("quadratic", false, "y=1.35714x^{2}-4.64286x+6"),
            ("cubic", false, "y=0.277778x^{3}-1.55952x^{2}+4.1627x-1"),
            ("quartic", false, "y=0.0833333x^{4}-0.888889x^{3}+4x^{2}-6.17063x+5"),
            ("exponential", false, "y=0.884656\\cdot1.776^{x}"),
            ("exponential", true, "y=1.08182\\cdot1.70191^{x}"),
            ("logarithmic", false, "y=-2.83946+12.01303\\cdot\\ln\\left(x\\right)"),
            ("power", false, "y=0.219522\\cdot x^{2.68921}"),
            ("power", true, "y=1.44824\\cdot x^{1.43126}"),
        ] {
            let (mut g, mut d) = open(json!([table(kind, log)]));
            d.act(&mut g, Act::Fitted(id(), false));
            assert_eq!(latex(&d)[1], want, "{kind} {log}");
            assert_eq!(d.doc.list[1]["color"], "#2d70b3");
            assert_eq!(d.panel.ui.focus.as_ref().map(|f| f.place.id.to_string()), Some(d.doc.id(1)));
        }
        // as a regression of one's own, with names that are free
        let named = |l: &str, i: &str| json!({ "type": "expression", "id": i, "color": "#c74440", "latex": l });
        let (mut g, mut d) = open(json!([table("linear", false), named("m=3", "8"), named("b=3", "9")]));
        d.act(&mut g, Act::Fitted(id(), true));
        assert_eq!(latex(&d)[1], "y_{1}\\sim m_{0}x_{1}+b_{0}");
        d.act(&mut g, Act::Undo);
        assert_eq!(d.doc.list.len(), 3);
        // what is left over becomes a column in the color of the data
        d.act(&mut g, Act::PlotResiduals(id()));
        let new = d.doc.list[0]["columns"][2].clone();
        assert_eq!((&new["latex"], &new["color"]), (&json!("e_{1}"), &json!("#2d70b3")));
        d.act(&mut g, Act::Put(id(), "regression", Json::Null));
        assert!(d.doc.list[0]["regression"].is_null());
        // the drawing of a test, and a number of it
        let (mut g, mut d) = open(json!([{ "type": "expression", "id": "1", "color": "#c74440", "latex": "\\operatorname{ttest}\\left([1,2,3]\\right)", "inference": { "significance": { "show": true, "hypothesis": "1", "tails": "right" } } }]));
        d.act(&mut g, Act::Diagram(id()));
        assert_eq!(latex(&d), ["T_{1}=\\operatorname{ttest}\\left([1,2,3]\\right)", "t_{1}=T_{1}.\\operatorname{null}\\left(1\\right).\\operatorname{score}", "\\operatorname{tdist}\\left(T_{1}.\\operatorname{dof}\\right)"]);
        assert_eq!(d.doc.list[2]["cdf"], json!({ "show": true, "tails": "right", "min": "t_{1}", "max": "-t_{1}" }));
    }
    /// ids that were made on the way are named by the place where they are
    fn same_ids(state: &Json, first: &Json) -> Json {
        let old: Vec<&str> = first.as_array().unwrap().iter().flat_map(|e| std::iter::once(e["id"].as_str()).chain(e["columns"].as_array().into_iter().flatten().map(|c| c["id"].as_str()))).flatten().collect();
        let mut names: HashMap<String, String> = HashMap::new();
        for (i, e) in state["list"].as_array().unwrap().iter().enumerate() {
            let own = std::iter::once((e["id"].as_str(), format!("new {i}"))).chain(e["columns"].as_array().into_iter().flatten().enumerate().map(|(k, c)| (c["id"].as_str(), format!("new {i}.{k}"))));
            for (id, name) in own {
                if let Some(id) = id.filter(|id| !old.contains(id)) {
                    names.insert(id.into(), name);
                }
            }
        }
        fn walk(j: &Json, names: &HashMap<String, String>, key: &str) -> Json {
            match j {
                Json::Object(o) => o.iter().filter(|(k, _)| *k != "regression" || j["type"] == "table").map(|(k, v)| (k.clone(), walk(v, names, k))).collect::<serde_json::Map<_, _>>().into(),
                Json::Array(a) => a.iter().map(|v| walk(v, names, key)).collect(),
                Json::String(s) if matches!(key, "id" | "folderId" | "selected" | "typing" | "x" | "y") => json!(names.get(s).unwrap_or(s)),
                _ => j.clone(),
            }
        }
        let mut all = walk(state, &names, "");
        // written or not, this is what they are
        for e in all["list"].as_array_mut().unwrap() {
            for (k, usual) in [("hidden", json!(false)), ("latex", json!(""))] {
                if e[k] == usual { e.as_object_mut().unwrap().remove(k); }
            }
            if e["type"] != "expression" { e.as_object_mut().unwrap().remove("color"); }
            for c in e["columns"].as_array_mut().into_iter().flatten() {
                if c["latex"] == "" { c.as_object_mut().unwrap().remove("latex"); }
            }
            if let Some(s) = e["slider"].as_object_mut() {
                s.retain(|k, v| v != "" && !(k == "min" && v == "-10") && !(k == "max" && v == "10"));
            }
            if e["regression"].is_object() { e["regression"]["id"] = json!("r") }
        }
        if let Some(g) = all["graph"].as_object_mut() {
            g.retain(|k, v| !(v == true && matches!(k.as_str(), "showGrid" | "showXAxis" | "showYAxis" | "xAxisNumbers" | "yAxisNumbers" | "polarNumbers" | "squareAxes") || v == false && matches!(k.as_str(), "polarMode" | "degreeMode" | "complex")));
        }
        all
    }
    fn differences(a: &Json, b: &Json, at: &str, out: &mut Vec<String>) {
        match (a, b) {
            (Json::Object(x), Json::Object(y)) => {
                let keys: std::collections::BTreeSet<&String> = x.keys().chain(y.keys()).collect();
                for k in keys {
                    differences(&a[k], &b[k], &format!("{at}.{k}"), out);
                }
            }
            (Json::Array(x), Json::Array(y)) if x.len() == y.len() => x.iter().zip(y).enumerate().for_each(|(k, (a, b))| differences(a, b, &format!("{at}[{k}]"), out)),
            (Json::Number(x), Json::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
                if (x - y).abs() > 1e-9 * x.abs().max(y.abs()) + 1e-13 { out.push(format!("{at}: {x}, Desmos {y}")) }
            }
            _ if a != b => out.push(format!("{at}: {a}, Desmos {b}")),
            _ => {}
        }
    }
}
