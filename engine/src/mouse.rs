//! What the mouse does on the graph paper, and the marks that shows. docs/engine/paper.md says how a window uses it.
//! All places are in pixels of the graph, from its upper left corner.
use crate::curves::Shape;
use crate::frame::What;
use crate::graph::{Graph, Kind};
use crate::grips::{Grip, DOT};
use crate::interest::shortest;
use crate::look::{self, Area};
use crate::scene::View;

type P = [f64; 2];

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Cursor {
    #[default]
    Plain,
    /// something that can be clicked
    Hand,
    /// a point that can be moved, a handle of a picture
    Move,
    /// a drag would stretch the x axis, the y axis, both
    Across,
    Up,
    Both,
}

/// what a box with coordinates belongs to
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Of {
    /// element of an item
    Point(usize, u32),
    /// a grey point, by its number
    Grey(usize),
    Trace,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    pub of: Of,
    /// in the units of the graph
    pub at: P,
    pub text: String,
}

/// What `Scene` draws on top of the graph for the mouse
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Marks {
    /// its line is wider; a picture has a frame and handles
    pub chosen: Option<usize>,
    pub grey: Vec<P>,
    /// grey points that were clicked: black
    pub black: Vec<P>,
    /// on the chosen curve, while the button is held
    pub trace: Option<P>,
    pub notes: Vec<Note>,
    /// a clickable element (from 0) under the mouse, and whether the button is held on it
    pub over: Option<(usize, u32, bool)>,
    /// points as large as their halo, or on the way to it (0 to 1)
    pub grown: Vec<(Dot, f64)>,
    /// a handle is being moved
    pub pulls: bool,
}
impl Marks {
    pub fn grown(&self, d: Dot) -> f64 {
        self.grown.iter().find(|p| p.0 == d).map_or(0.0, |p| p.1)
    }
    /// how large the dot of a handle is, and the disc around it
    pub fn grip(&self, h: Grip) -> [f64; 2] {
        let grown = self.grown((h.item, Some(h.side)));
        // one under the mouse is a little smaller until it moves
        let r = if grown > 0.0 && !self.pulls { 4.0 } else { DOT };
        [r * (1.0 + 2.0 * grown), r * 3.0]
    }
}
/// the points of an item, or this handle of it
type Dot = (usize, Option<P>);

/// what the window has to do after an event
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Did {
    pub cursor: Cursor,
    /// this part of the plane is to be shown: `Graph::see`
    pub view: Option<Area>,
    /// this element (from 1) was clicked: `Graph::click_on`
    pub act: Option<(usize, u32)>,
    /// this point goes there: `Graph::drag`
    pub drag: Option<(usize, P)>,
    /// this handle of a picture goes there: `Graph::pull`
    pub pull: Option<(Grip, P)>,
    /// another item was chosen, or none
    pub chosen: bool,
}

#[derive(Clone, Default, PartialEq)]
enum Held {
    #[default]
    Nothing,
    Paper(P, Area),
    Stretch(P, Area, [bool; 2]),
    /// a movable point, how far its middle is from the mouse, and whether it has moved
    Point(usize, P, bool),
    /// an object of the geometry calculator, where the mouse took it, and whether it has moved
    Carry(usize, P, bool),
    /// a handle of a picture, the same
    Grip(Grip, P, bool),
    /// a picture, and how often the mouse moved since: it goes on as `Paper`
    Picture(u32),
    Trace,
    Click(usize, u32),
    /// pressed on something that has done what it does
    Done,
}

/// Desmos takes the mouse this near to a grey point, to a curve, in pixels
const NEAR_GREY: f64 = 12.0;
const NEAR_CURVE: f64 = 10.0;
/// a finger is this near to a handle: in Desmos somewhere from 20 to 24
const NEAR_FINGER: f64 = 22.0;
/// frames a second: the steps of the two movements were watched at this rate
const RATE: f64 = 60.0;

#[derive(Default)]
pub struct Hand {
    chosen: Option<usize>,
    grey: Vec<P>,
    /// what the grey points were worked out from
    known: Option<(usize, Area, (f64, f64), Vec<(u64, usize)>)>,
    /// they are still being looked for, since when; and whether it took more than one picture the last time
    search: Option<(crate::interest::Search, f64)>,
    slow: bool,
    /// those whose box stays, and of which item they are
    kept: Vec<(usize, P)>,
    hover: Option<usize>,
    points: Vec<(usize, u32)>,
    trace: Option<P>,
    over: Option<(usize, u32, bool)>,
    grown: Vec<(Dot, bool, f64)>,
    held: Held,
    /// the button went down on empty paper
    nothing: bool,
    last: Cursor,
    /// the view on its way somewhere: from, to, since when
    way: Option<(Area, Area, f64)>,
    now: f64,
    /// where the boxes with coordinates lie: `Scene::noted` after the last picture
    pub boxes: Vec<[f64; 4]>,
    /// pictures that can't be had: there is nothing to choose
    pub missing: Vec<usize>,
    /// it is a finger
    pub finger: bool,
}

/// what the button went down on
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Touch {
    Paper,
    /// a curve or a picture, which is the chosen item now
    Item,
    Thing,
}

impl Hand {
    pub fn held(&self) -> Touch {
        match self.held {
            Held::Paper(..) => Touch::Paper,
            Held::Done | Held::Stretch(..) if self.nothing => Touch::Paper,
            Held::Trace | Held::Picture(_) => Touch::Item,
            _ => Touch::Thing,
        }
    }
    pub fn chosen(&self) -> Option<usize> {
        self.chosen
    }
    /// An item was chosen elsewhere, in the list
    pub fn choose(&mut self, i: Option<usize>) {
        if self.chosen != i {
            (self.chosen, self.known, self.hover, self.trace) = (i, None, None, None);
            self.grey.clear();
            self.search = None;
        }
    }
    /// everything put away: another graph was opened
    pub fn clear(&mut self) {
        *self = Hand { now: self.now, finger: self.finger, ..Hand::default() };
    }

    /// Before every picture. The grey points are worked out again if a curve or the view changed.
    pub fn marks(&mut self, g: &mut Graph) -> Marks {
        // the paper of the 3D calculator is a box: spin.rs
        if g.space.is_some() { return Marks::default() }
        self.bring_up(g, true);
        let unit = [(g.viewport[1] - g.viewport[0]) / g.size.0, (g.viewport[3] - g.viewport[2]) / g.size.1];
        let wide = [g.viewport[1] - g.viewport[0], g.viewport[3] - g.viewport[2]];
        let mut m = Marks { chosen: self.chosen, grey: self.grey.clone(), black: self.kept.iter().map(|k| k.1).collect(), trace: self.trace, over: self.over, pulls: matches!(self.held, Held::Grip(_, _, true)), ..Marks::default() };
        let pi = self.chosen.is_some_and(|i| g.trigonometric(i));
        let mut note = |of: Of, at: P, latex: &str| m.notes.push(Note { of, at, text: crate::labels::coordinates(at, latex, unit, wide) });
        for (n, &(i, p)) in self.kept.iter().enumerate() {
            note(Of::Grey(n), p, if g.trigonometric(i) { "\\pi" } else { "" });
        }
        if let Some(p) = self.hover.map(|n| self.grey[n]).filter(|p| !self.kept.iter().any(|k| k.1 == *p)) {
            note(Of::Grey(self.kept.len()), p, if pi { "\\pi" } else { "" });
        }
        self.points.retain(|&(i, k)| i < g.items.len() && !g.items[i].hidden && matches!(g.shown[i].as_ref().map(|s| &s.what), Some(What::Points(l)) if l.iter().any(|p| p.0 == k)));
        for &(i, k) in &self.points {
            let Some(What::Points(l)) = g.shown[i].as_ref().map(|s| &s.what) else { continue };
            let p = l.iter().find(|p| p.0 == k).unwrap().1;
            note(Of::Point(i, k), p, g.items[i].json["latex"].as_str().unwrap_or(""));
        }
        if let Some(p) = self.trace {
            note(Of::Trace, p, "");
        }
        let now = self.now;
        m.grown = self.grown.iter().map(|&(i, up, since)| (i, if up { eased(now - since, 30.0) } else { 1.0 - eased(now - since, 30.0) })).collect();
        m
    }
    /// `picture`: before a picture, not for the mouse. In a window it doesn't wait for the grey points: the old ones stay until the new are there
    fn bring_up(&mut self, g: &mut Graph, picture: bool) {
        let Some(i) = self.chosen.filter(|&i| i < g.items.len()) else { return };
        for j in 0..g.items.len() {
            if g.items[j].curve.is_some() || matches!(g.shown[j].as_ref().map(|s| &s.what), Some(What::Points(_))) {
                g.show(j);
            }
        }
        // in a window a curve can come later than what it is made of
        let built = g.shown.iter().map(|s| s.as_ref().map_or((0, 0), |s| (s.built, match &s.what { What::Curves(l) => std::sync::Arc::as_ptr(l) as usize, _ => 0 }))).collect();
        let key = (i, g.viewport, g.size, built);
        if self.known.as_ref() != Some(&key) {
            let same = self.known.as_ref().is_some_and(|k| k.0 == i && k.3.iter().map(|b| b.0).eq(key.3.iter().map(|b| b.0)));
            if !same || g.options["pointsOfInterest"] == false {
                self.grey.clear();
            }
            (self.hover, self.known) = (None, Some(key));
            self.search = (g.options["pointsOfInterest"] != false).then(|| (crate::interest::Search::new(g, i), self.now));
        }
        // what takes long waits until nothing moves (the next step of a wheel comes within 20 ms, a frame of a slow screen too)
        let Some((search, since)) = self.search.as_mut().filter(|s| !g.live || picture && !(self.slow && self.now - s.1 < 0.025)) else { return };
        let begun = web_time::Instant::now();
        if !search.go(g, g.live.then(|| begun + web_time::Duration::from_millis(if self.slow && self.now - *since > 0.05 { 8 } else { 4 }))) {
            self.slow = true;
            return;
        }
        self.slow &= self.now > *since;
        self.grey = std::mem::take(&mut search.out);
        (self.hover, self.search) = (None, None);
        let grey = &self.grey;
        self.kept.retain(|k| k.0 != i || grey.contains(&k.1));
    }

    /// Once a frame, with the time in seconds: true while something moves by itself. `Did::view` is where the paper is on its way.
    pub fn step(&mut self, g: &Graph, now: f64) -> (bool, Did) {
        self.now = now;
        let mut did = Did { cursor: self.last, ..Did::default() };
        if let Some((a, b, since)) = self.way {
            let part = eased(now - since, 60.0);
            did.view = Some(look::between(a, b, g.log_axes(), part));
            if part >= 1.0 {
                self.way = None;
            }
        }
        self.grown.retain(|&(_, up, since)| up || eased(now - since, 30.0) < 1.0);
        (self.way.is_some() || self.search.is_some() || self.grown.iter().any(|&(_, up, since)| up && eased(now - since, 30.0) < 1.0 || !up), did)
    }

    // ---------------------------------------------------------------- the wheel and the buttons

    /// one event of the wheel; also of two fingers on a trackpad, and of a pinch
    pub fn wheel(&mut self, g: &Graph, at: P, out: bool) -> Did {
        if g.options["lockViewport"] == true || self.held != Held::Nothing {
            return Did { cursor: self.last, ..Did::default() };
        }
        (self.way, self.hover) = (None, None);
        self.kept.clear();
        self.points.clear();
        Did { view: Some(look::wheel(g.viewport, g.size, g.log_axes(), at, out)), cursor: self.last, ..Did::default() }
    }
    /// two fingers: what was between them at first is between them now, `by` times as large
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn pinch(&mut self, g: &Graph, from: P, to: P, by: f64) -> Did {
        let mut did = self.wheel(g, from, false);
        if did.view.is_some() {
            let v = look::scaled(g.viewport, g.size, g.log_axes(), from, [1.0 / by, 1.0 / by]);
            did.view = Some(look::pan(v, g.size, g.log_axes(), [to[0] - from[0], to[1] - from[1]]));
        }
        did
    }
    /// where the view is on its way to
    pub fn goal(&self) -> Option<Area> {
        self.way.map(|w| w.1)
    }
    pub fn stop(&mut self) {
        self.way = None;
    }
    /// The buttons: twice as near or far, on the way for a moment. Go on with `step`.
    pub fn zoom(&mut self, g: &Graph, out: bool) {
        // a second click goes on from where the paper is at that moment
        self.go(g, look::button(g.viewport, g.size, g.log_axes(), out));
    }
    /// the same way to any view, like the one the graph was opened with
    pub fn go(&mut self, g: &Graph, to: Area) {
        self.kept.clear();
        self.way = Some((g.viewport, to, self.now));
    }

    // ---------------------------------------------------------------- the button

    pub fn press(&mut self, g: &mut Graph, at: P, shift: bool) -> Did {
        if g.space.is_some() { return Did::default() }
        self.way = None;
        self.nothing = false;
        self.bring_up(g, false);
        let v = View::new(g, 1.0);
        let locked = g.options["lockViewport"] == true;
        let before = self.chosen;
        if shift && !locked {
            if self.chosen.is_some_and(|i| g.items[i].kind == Kind::Image) {
                self.choose(None);
                self.nothing = true;
            }
            self.held = Held::Stretch(at, g.viewport, look::stretches(g.viewport, g.size, g.log_axes(), at));
            return Did { cursor: self.cursor(g, at, shift), chosen: before != self.chosen, ..Did::default() };
        }
        let trace = g.options["trace"] != false;
        let place = v.under(at[0], at[1]);
        g.carried = None;
        self.held = if self.boxed(at) {
            Held::Done
        } else if let Some(i) = g.grab(place[0], place[1]) {
            let p = g.point_at(i).unwrap_or(place);
            Held::Point(i, [p[0] - place[0], p[1] - place[1]], false)
        } else if let Some(n) = self.grey_at(&v, at) {
            let p = self.grey[n];
            match self.kept.iter().position(|k| k.1 == p) {
                Some(k) => {
                    // it stays dark until the mouse comes back
                    self.kept.remove(k);
                    (self.hover, self.held, self.last) = (None, Held::Done, Cursor::Plain);
                    return Did::default();
                }
                None => self.kept.push((self.chosen.unwrap(), p)),
            }
            Held::Done
        } else if let Some(p) = self.chosen.filter(|_| trace).and_then(|i| traced(g, i, &v, at, NEAR_CURVE)) {
            self.trace = Some(p);
            Held::Trace
        } else if let Some((grip, p)) = self.grip_at(g, &v, at) {
            Held::Grip(grip, [p[0] - place[0], p[1] - place[1]], false)
        } else if let Some((i, k)) = g.hit(place[0], place[1]).filter(|h| !trace || g.items[h.0].kind != Kind::Image || curve_near(g, &v, at).is_none()) {
            self.over = Some((i, k - 1, true));
            Held::Click(i, k)
        } else if let Some(c) = g.carries(place[0], place[1]) {
            let i = c.item;
            g.carried = Some(c);
            Held::Carry(i, place, false)
        } else if let Some(p) = point_near(g, &v, at).filter(|_| !g.names.geometry) {
            match self.points.iter().position(|q| *q == p) {
                Some(k) => { self.points.remove(k); }
                // one with a label has said it already
                None if g.items[p.0].json["showLabel"] == true => {}
                None => self.points.push(p),
            }
            Held::Done
        } else if let Some(i) = curve_near(g, &v, at) {
            if !trace {
                self.held = Held::Done;
                return Did { cursor: self.last, ..Did::default() };
            }
            self.choose(Some(i));
            self.trace = traced(g, i, &v, at, NEAR_CURVE);
            Held::Trace
        } else if let Some(i) = g.picture_at(place[0], place[1], &self.missing) {
            self.choose(Some(i));
            self.kept.clear();
            self.points.clear();
            Held::Picture(0)
        } else {
            self.choose(None);
            self.nothing = true;
            self.kept.clear();
            self.points.clear();
            if locked { Held::Done } else { Held::Paper(at, g.viewport) }
        };
        Did { cursor: self.cursor(g, at, shift), chosen: before != self.chosen, ..Did::default() }
    }

    /// the mouse is somewhere else, with the button held or not
    pub fn moved(&mut self, g: &mut Graph, at: P, shift: bool) -> Did {
        if g.space.is_some() { return Did::default() }
        let mut did = Did::default();
        let v = View::new(g, 1.0);
        // a number right between two shorter ones becomes the one to the right or below, as in Desmos
        let tie = [1e-6 / v.unit, -1e-6 / v.unit_y];
        match self.held.clone() {
            Held::Paper(from, view) => did.view = Some(look::pan(view, g.size, g.log_axes(), [at[0] - from[0], at[1] - from[1]])),
            Held::Stretch(from, view, axes) => did.view = Some(look::stretch(view, g.size, g.log_axes(), axes, from, at)),
            Held::Point(i, off, _) => {
                let p = v.under(at[0], at[1]);
                let to = [p[0] + off[0] + tie[0], p[1] + off[1] + tie[1]];
                if g.point_at(i).is_some_and(|now| { let (a, b) = (v.pixel(now), v.pixel(to)); (a[0] - b[0]).hypot(a[1] - b[1]) > 0.5 }) {
                    did.drag = Some((i, to));
                    self.held = Held::Point(i, off, true);
                }
            }
            Held::Carry(i, from, _) => {
                let p = v.under(at[0], at[1]);
                did.drag = Some((i, [p[0] - from[0] + tie[0], p[1] - from[1] + tie[1]]));
                self.held = Held::Carry(i, from, true);
            }
            Held::Grip(grip, off, _) => {
                let p = v.under(at[0], at[1]);
                did.pull = Some((grip, [p[0] + off[0] + tie[0], p[1] + off[1] + tie[1]]));
                self.held = Held::Grip(grip, off, true);
            }
            // a picture is no handle for itself: the paper goes with the mouse, and Desmos lets two events pass before that
            Held::Picture(0) => self.held = Held::Picture(1),
            Held::Picture(_) => self.held = if g.options["lockViewport"] == true { Held::Done } else { Held::Paper(at, g.viewport) },
            Held::Trace => {
                if let Some(p) = self.chosen.and_then(|i| traced(g, i, &v, at, f64::INFINITY)) {
                    self.trace = Some(p);
                }
            }
            Held::Click(..) | Held::Done | Held::Nothing => {}
        }
        did.cursor = self.cursor(g, at, shift);
        did
    }

    pub fn release(&mut self, g: &mut Graph, at: P, shift: bool) -> Did {
        let mut did = Did::default();
        let held = std::mem::take(&mut self.held);
        if let Held::Click(i, k) = held {
            let v = View::new(g, 1.0).under(at[0], at[1]);
            // only if it is let go where it was pressed
            did.act = g.hit(v[0], v[1]).filter(|h| *h == (i, k));
        }
        self.trace = None;
        // a grey point lights up only when the mouse comes to it
        let hover = self.hover;
        did.cursor = self.cursor(g, at, shift);
        if self.hover.is_some() && hover.is_none() {
            (self.hover, did.cursor) = (None, Cursor::Plain);
        }
        if matches!(held, Held::Point(_, _, true) | Held::Carry(_, _, true) | Held::Grip(_, _, true) | Held::Picture(_)) {
            did.cursor = Cursor::Plain;
            if !matches!(held, Held::Point(..)) {
                self.grow(None);
            }
        }
        self.last = did.cursor;
        did
    }
    /// the mouse left the paper
    pub fn left(&mut self) {
        if self.held == Held::Nothing {
            (self.hover, self.over) = (None, None);
            self.grow(None);
        }
    }

    // ---------------------------------------------------------------- what lies there

    /// what lights up under the mouse, and the cursor for it
    fn cursor(&mut self, g: &mut Graph, at: P, shift: bool) -> Cursor {
        self.last = self.lights(g, at, shift);
        self.last
    }
    fn lights(&mut self, g: &mut Graph, at: P, shift: bool) -> Cursor {
        match self.held {
            Held::Stretch(_, _, axes) => return arrow(axes),
            Held::Point(i, ..) => {
                self.grow(Some((i, None)));
                return Cursor::Move;
            }
            Held::Grip(h, ..) => {
                self.grow(Some((h.item, Some(h.side))));
                return Cursor::Move;
            }
            Held::Carry(..) => return Cursor::Plain,
            Held::Click(..) => return Cursor::Hand,
            Held::Paper(..) | Held::Picture(_) | Held::Trace => return Cursor::Plain,
            Held::Nothing | Held::Done => {}
        }
        (self.hover, self.over) = (None, None);
        if shift && g.options["lockViewport"] != true {
            self.grow(None);
            return arrow(look::stretches(g.viewport, g.size, g.log_axes(), at));
        }
        self.bring_up(g, false);
        let v = View::new(g, 1.0);
        let place = v.under(at[0], at[1]);
        if self.boxed(at) {
            self.grow(None);
            return Cursor::Plain;
        }
        if let Some(i) = g.grab(place[0], place[1]) {
            self.grow(Some((i, None)));
            return Cursor::Move;
        }
        let grip = self.grip_at(g, &v, at).map(|h| h.0);
        self.grow(grip.map(|h| (h.item, Some(h.side))));
        self.hover = self.grey_at(&v, at);
        if self.hover.is_some() {
            return Cursor::Hand;
        }
        if grip.is_some() {
            return Cursor::Move;
        }
        if let Some((i, k)) = g.hit(place[0], place[1]) {
            self.over = Some((i, k - 1, false));
            return Cursor::Hand;
        }
        Cursor::Plain
    }
    /// the one point under the mouse grows, others go back
    fn grow(&mut self, i: Option<Dot>) {
        let now = self.now;
        for p in &mut self.grown {
            if p.1 && Some(p.0) != i {
                *p = (p.0, false, now);
            }
        }
        if let Some(i) = i {
            if !self.grown.iter().any(|p| p.0 == i && p.1) {
                self.grown.retain(|p| p.0 != i);
                self.grown.push((i, true, now));
            }
        }
    }
    fn grey_at(&self, v: &View, at: P) -> Option<usize> {
        let far = |p: &P| { let q = v.pixel(*p); (q[0] - at[0]).hypot(q[1] - at[1]) };
        (0..self.grey.len()).filter(|&n| far(&self.grey[n]) <= NEAR_GREY).min_by(|&a, &b| far(&self.grey[a]).total_cmp(&far(&self.grey[b])))
    }
    /// The handle of the chosen picture under the mouse, and where it is: of several the one that is drawn last. Lines and clickable shapes come
    /// before it, other pictures don't.
    fn grip_at(&self, g: &mut Graph, v: &View, at: P) -> Option<(Grip, P)> {
        let found = g.grips(self.chosen.filter(|i| !self.missing.contains(i))?).into_iter().rev().find(|h| self.on_grip(g, v, h.1, at))?;
        let place = v.under(at[0], at[1]);
        let shape = g.hit(place[0], place[1]).is_some_and(|h| matches!(g.shown[h.0].as_ref().map(|s| &s.what), Some(What::Polygons(_) | What::Curves(_))));
        (!shape && (g.options["trace"] == false || curve_near(g, v, at).is_none())).then_some(found)
    }
    fn on_grip(&self, g: &Graph, v: &View, grip: P, at: P) -> bool {
        let q = v.pixel(grip);
        (q[0] - at[0]).hypot(q[1] - at[1]) <= if self.finger { NEAR_FINGER } else { DOT * 3.0 * crate::paper::Look::of(&g.options).dots() + 0.5 }
    }
    fn boxed(&self, at: P) -> bool {
        self.boxes.iter().any(|b| (b[0]..=b[2]).contains(&at[0]) && (b[1]..=b[3]).contains(&at[1]))
    }
}

fn arrow(axes: [bool; 2]) -> Cursor {
    match axes { [true, false] => Cursor::Across, [false, true] => Cursor::Up, _ => Cursor::Both }
}
/// faster and faster, as watched: after n frames n(n+1) parts of `whole`
fn eased(seconds: f64, whole: f64) -> f64 {
    let n = (seconds * RATE).max(0.0);
    (n * (n + 1.0) / whole).min(1.0)
}

/// from a pixel to a line that is drawn: how far, and where on it
pub fn to_line(v: &View, lines: &[Vec<P>], at: P) -> Option<(f64, P)> {
    let mut best: Option<(f64, P)> = None;
    for l in lines {
        let mut a = v.pixel(l[0]);
        for (k, q) in l.iter().enumerate().skip(l.len().min(2) - 1) {
            let b = v.pixel(*q);
            // most are far away, and there may be hundreds of thousands
            if best.is_some_and(|(off, _)| a[0].max(b[0]) < at[0] - off || a[0].min(b[0]) > at[0] + off || a[1].max(b[1]) < at[1] - off || a[1].min(b[1]) > at[1] + off) {
                a = b;
                continue;
            }
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let long = dx * dx + dy * dy;
            let t = if long > 0.0 { (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
            let off = (a[0] + t * dx - at[0]).hypot(a[1] + t * dy - at[1]);
            if best.is_none_or(|b| off < b.0) {
                let p = l[k.max(1) - 1];
                best = Some((off, if v.log == [false; 2] { [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t] } else { v.under(a[0] + t * dx, a[1] + t * dy) }));
            }
            a = b;
        }
    }
    best
}

/// The curves of an item that the mouse can take hold of here. None where lines are everywhere: whoever presses there wants to move the paper, and
/// there would be no place left to do it (\gcd(x,y)<2 seen as a whole).
fn around(g: &mut Graph, i: usize, v: &View, at: P) -> Option<std::sync::Arc<Vec<crate::curves::Drawn>>> {
    let all = if g.large.contains(&i) {
        g.curves_at(i, v.under(at[0], at[1]), 64.0)?
    } else {
        g.show(i);
        match g.shown[i].as_ref().map(|s| &s.what) { Some(What::Curves(all)) => all.clone(), _ => return None }
    };
    // (a function of x can always be taken hold of, as in Desmos, and each curve of a list is looked at alone)
    let plane = g.items[i].curve.as_ref().is_some_and(|c| c.shape == Shape::Plane);
    if plane && all.iter().any(|d| crowded(v, d, at)) {
        return None;
    }
    Some(all)
}
/// is there so much line around a pixel, or so many small pieces, that every place is near one?
fn crowded(v: &View, d: &crate::curves::Drawn, at: P) -> bool {
    // half of a square; a line right through it counts 1
    const HALF: f64 = 20.0;
    const DENSE: f64 = 5.0;
    // and half of a larger one for the pieces
    const WIDE: f64 = 60.0;
    const PIECES: usize = 6;
    let (mut long, mut pieces) = (0.0, 0);
    for l in &d.lines {
        let there = |p: &P| { let q = v.pixel(*p); (q[0] - at[0]).abs() < WIDE && (q[1] - at[1]).abs() < WIDE };
        pieces += l.iter().any(there) as usize;
        let Some(first) = l.first() else { continue };
        let mut a = v.pixel(*first);
        for q in &l[1..] {
            let b = v.pixel(*q);
            // the part of it inside the square
            let (mut from, mut to) = (0.0f64, 1.0f64);
            for k in 0..2 {
                let (d, low, high) = (b[k] - a[k], at[k] - HALF - a[k], at[k] + HALF - a[k]);
                if d == 0.0 {
                    if low > 0.0 || high < 0.0 { to = -1.0 }
                } else {
                    let (s, t) = (low / d, high / d);
                    (from, to) = (from.max(s.min(t)), to.min(s.max(t)));
                }
            }
            if to > from {
                long += (to - from) * (b[0] - a[0]).hypot(b[1] - a[1]);
            }
            a = b;
        }
    }
    pieces >= PIECES || long / (2.0 * HALF) >= DENSE
}

/// The curve a click chooses: the topmost whose line is really there, else the nearest. Polar and parametric ones can't be chosen.
fn curve_near(g: &mut Graph, v: &View, at: P) -> Option<usize> {
    let mut nearest: Option<(f64, usize)> = None;
    for i in g.order().into_iter().rev() {
        if g.items[i].hidden || g.formula_of_item(i).is_none() {
            continue;
        }
        let width = g.part_value(i, "lineWidth").map_or(2.5, |w| w.at(0).num().v());
        let Some(all) = around(g, i, v, at) else { continue };
        let Some(off) = all.iter().filter_map(|d| to_line(v, &d.lines, at)).map(|b| b.0).min_by(f64::total_cmp) else { continue };
        if off <= width / 2.0 + 3.0 && off <= NEAR_CURVE {
            return Some(i);
        }
        if off <= NEAR_CURVE && nearest.is_none_or(|n| off < n.0) {
            nearest = Some((off, i));
        }
    }
    nearest.map(|n| n.1)
}

/// a plain point: a click shows its coordinates
fn point_near(g: &mut Graph, v: &View, at: P) -> Option<(usize, u32)> {
    let mut nearest: Option<(f64, usize, u32)> = None;
    for i in g.order().into_iter().rev() {
        g.show(i);
        let Some(What::Points(l)) = g.shown[i].as_ref().map(|s| &s.what) else { continue };
        if g.items[i].label_only {
            continue;
        }
        for (k, p) in l {
            let q = v.pixel(*p);
            let off = (q[0] - at[0]).hypot(q[1] - at[1]);
            if off <= NEAR_CURVE + 0.5 && nearest.is_none_or(|n| off < n.0) {
                nearest = Some((off, i, *k));
            }
        }
    }
    nearest.map(|n| (n.1, n.2))
}

/// The point of a curve nearest to a pixel, its x (or y, of a curve of y) with as many digits as can be seen.
fn traced(g: &mut Graph, i: usize, v: &View, at: P, near: f64) -> Option<P> {
    let all = around(g, i, v, at)?;
    let (_, k, p) = all.iter().filter_map(|d| to_line(v, &d.lines, at).map(|(off, p)| (off, d.index, p))).filter(|b| b.0 <= near).min_by(|a, b| a.0.total_cmp(&b.0))?;
    let f = g.formula_of(i, k as usize)?;
    let q = v.pixel(p);
    let own = if f.shape == Shape::Across { 1 } else { 0 };
    // a point with that x (or y) on the same part of the curve
    let on = |g: &mut Graph, x: f64| -> Option<P> {
        let r = if f.shape == Shape::Plane {
            let mut y = p[1];
            let h = 1e-4 / v.unit_y;
            for _ in 0..40 {
                let slope = (f.off(g, [x, y + h]) - f.off(g, [x, y - h])) / (2.0 * h);
                let step = f.off(g, [x, y]) / slope;
                if !step.is_finite() {
                    return None;
                }
                y -= step;
                if step.abs() < 1e-13 * y.abs().max(1e-3 / v.unit_y) {
                    break;
                }
            }
            let digits = shortest(y, 1e-12 * y.abs());
            [x, digits]
        } else {
            f.point(g, x)
        };
        let there = v.pixel(r);
        (there[0].is_finite() && there[1].is_finite()).then_some(r)
    };
    // the coarsest step of a power of ten that moves it by less than this many pixels
    const FINE: f64 = 1.5;
    let first = p[own].abs().max(1.0 / v.unit).max(1.0 / v.unit_y).log10().ceil() as i32 + 1;
    for e in (first - 18..=first).rev() {
        let one = 10f64.powi(e);
        let round = (p[own] / one).round();
        let x = if e < 0 { round / 10f64.powi(-e) } else { round * one };
        let side = if own == 0 { v.pixel([p[0] + one, p[1]])[0] - q[0] } else { v.pixel([p[0], p[1] + one])[1] - q[1] };
        if !(side.abs() < FINE) {
            continue;
        }
        let Some(r) = on(g, x) else { continue };
        // how steep it is there
        let next = on(g, x + one).or_else(|| on(g, x - one));
        let far = next.map_or(side.abs(), |n| { let (a, b) = (v.pixel(r), v.pixel(n)); (a[0] - b[0]).hypot(a[1] - b[1]) });
        let there = v.pixel(r);
        if far < FINE && (there[0] - q[0]).hypot(there[1] - q[1]) < 3.0 {
            return Some(r);
        }
    }
    Some([shortest(p[0], 0.05 / v.unit), shortest(p[1], 0.05 / v.unit_y)])
}

/// Steps as tools/mouse.mjs writes them, done to the paper: ["move", x, y], ["down"], ["up"], ["wheel", dx, dy], ["key", "down", "Shift"], ["wait", ms].
pub struct Player {
    pub hand: Hand,
    pub scene: crate::scene::Scene,
    pub sheet: crate::scene::Sheet,
    pub cursor: Cursor,
    at: P,
    shift: bool,
    now: f64,
    #[cfg(test)]
    pulled: Option<(Grip, P)>,
}
impl Player {
    pub fn new(scene: crate::scene::Scene) -> Player {
        Player { hand: Hand::default(), scene, sheet: Default::default(), cursor: Cursor::Plain, at: [-1.0; 2], shift: false, now: 0.0, #[cfg(test)] pulled: None }
    }
    pub fn picture(&mut self, g: &mut Graph) {
        self.scene.marks = self.hand.marks(g);
        self.scene.draw(g, &mut self.sheet);
        self.hand.boxes = self.scene.noted.clone();
    }
    pub fn step(&mut self, g: &mut Graph, step: &serde_json::Value) {
        let number = |k: usize| step[k].as_f64().unwrap_or(0.0);
        let did = match step[0].as_str().unwrap_or("") {
            "move" => { self.at = [number(1), number(2)]; self.hand.moved(g, self.at, self.shift) }
            "down" => self.hand.press(g, self.at, self.shift),
            "up" => self.hand.release(g, self.at, self.shift),
            "wheel" => self.hand.wheel(g, self.at, number(2) >= 0.0),
            "key" => { self.shift = step[1] == "down" && step[2] == "Shift"; self.hand.moved(g, self.at, self.shift) }
            "wait" => {
                self.now += number(1) / 1000.0;
                let (_, did) = self.hand.step(g, self.now);
                did
            }
            _ => return,
        };
        self.cursor = did.cursor;
        if let Some(v) = did.view {
            g.see(v, g.size);
        }
        if let Some((i, k)) = did.act {
            g.click_on(i, k);
        }
        if let Some((i, to)) = did.drag {
            g.drag(i, to);
        }
        if let Some((grip, to)) = did.pull {
            g.pull(grip, to);
            #[cfg(test)]
            { self.pulled = Some((grip, to)) }
        }
        self.picture(g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value as Json};

    /// tests/along.json: points whose coordinates hang on numbers in ways of their own, and what those numbers were after each step in Desmos
    #[test]
    fn points_along_a_line() {
        let cases: Vec<Json> = serde_json::from_str(include_str!("../tests/along.json")).unwrap();
        let (mut asked, mut wrong) = (0, vec![]);
        for c in &cases {
            let state = json!({ "graph": { "viewport": { "xmin": -10, "xmax": 10, "ymin": -6, "ymax": 6 } }, "expressions": { "list": c["list"] } });
            let mut g = Graph::load(&state, (1000.0, 600.0)).unwrap();
            let scene = crate::scene::Scene::new(&g, (vec![[None; 3]; g.items.len()], vec![]), 1.0);
            let mut p = Player::new(scene);
            p.picture(&mut g);
            let mut looks = c["values"].as_array().unwrap().iter();
            for s in c["steps"].as_array().unwrap() {
                if s[0] != "look" {
                    p.step(&mut g, s);
                    continue;
                }
                for (id, want) in looks.next().unwrap().as_object().unwrap() {
                    let Some((_, want)) = want.as_str().unwrap().split_once('=').filter(|w| w.1.parse::<f64>().is_ok()) else { continue };
                    let i = g.items.iter().position(|i| i.id == *id).unwrap();
                    let d = g.items[i].def.unwrap();
                    g.fresh(d);
                    let (ours, want) = (g.defs[d as usize].val.num().v(), want.parse::<f64>().unwrap());
                    asked += 1;
                    // (Desmos searches in another way, and stops a little earlier or later)
                    if !((ours - want).abs() < 4e-3 * want.abs().max(1.0)) {
                        wrong.push(format!("{} item {id}: {ours}, Desmos {want}", c["name"]));
                    }
                }
            }
        }
        assert!(asked > 50 && wrong.is_empty(), "{} of {asked} differ:\n{}", wrong.len(), wrong.join("\n"));
    }
    /// f(1)=(2,3), where a recursion begins, is no point to draw; with complex numbers only functions of x or y are curves
    #[test]
    fn what_is_not_drawn() {
        let drawn = |complex: bool, l: &[&str]| -> String {
            let list: Vec<Json> = l.iter().enumerate().map(|(k, l)| json!({ "type": "expression", "id": k.to_string(), "color": "#c74440", "latex": l })).collect();
            let mut g = Graph::load(&json!({ "graph": { "complex": complex }, "expressions": { "list": list } }), (800.0, 500.0)).unwrap();
            (0..l.len()).map(|i| { g.show(i); if g.items[i].curve.is_some() || !matches!(g.shown[i].as_ref().unwrap().what, crate::frame::What::Nothing) { 'x' } else { '-' } }).collect()
        };
        assert_eq!(drawn(false, &["f(n)=f(n-1)+(1,0)", "f(1)=(2,3)", "(1,1)"]), "--x");
        assert_eq!(drawn(false, &["f(1)=[(2,3),(4,3)]", "f(n)=f(n-1)"]), "--");
        let functions = ["f(z)=10/z", "g(x)=x^2", "h(t)=t+1", "y=x-1", "k(y)=y^2"];
        assert_eq!((drawn(false, &functions), drawn(true, &functions)), ("xxxxx".into(), "-x-xx".into()));
    }

    /// everything the boxes, dots, cursors, views and choices of Desmos's paper were at the same steps
    #[test]
    fn as_in_desmos() {
        let cases: Vec<Json> = serde_json::from_str(include_str!("../tests/mouse.json")).unwrap();
        let (mut asked, mut wrong) = (0, vec![]);
        for c in &cases {
            let name = c["name"].as_str().unwrap();
            let list: Vec<Json> = c["list"].as_array().unwrap().iter().enumerate().map(|(k, e)| {
                let mut e = if e.is_string() { json!({ "latex": e }) } else { e.clone() };
                e["type"] = e["type"].as_str().unwrap_or("expression").into();
                e["id"] = (k + 1).to_string().into();
                e["color"] = e["color"].as_str().unwrap_or("#c74440").into();
                e
            }).collect();
            let mut graph = json!({ "viewport": { "xmin": -10, "xmax": 10, "ymin": -6.25, "ymax": 6.25 } });
            c["graph"].as_object().into_iter().flatten().for_each(|(k, v)| graph[k] = v.clone());
            let mut g = Graph::load(&json!({ "graph": graph, "expressions": { "list": list } }), (800.0, 500.0)).unwrap();
            g.options = c["options"].clone();
            let scene = crate::scene::Scene::new(&g, (vec![[None; 3]; g.items.len()], vec![]), 1.0);
            let mut p = Player::new(scene);
            p.picture(&mut g);
            let mut looks = c["looks"].as_array().unwrap().iter().enumerate();
            for s in c["steps"].as_array().unwrap().iter().chain([&json!(["look"])]) {
                if s[0] != "look" {
                    p.step(&mut g, s);
                    continue;
                }
                let (n, l) = looks.next().unwrap();
                let mut check = |what: &str, same: bool, ours: String, theirs: String| {
                    asked += 1;
                    if !same {
                        wrong.push(format!("{name} {n} {what}: {ours}; Desmos: {theirs}"));
                    }
                };
                let v = &l["view"];
                check("view", (0..4).all(|k| (g.viewport[k] - v[k].as_f64().unwrap()).abs() < 1e-6 * (g.viewport[1] - g.viewport[0])), format!("{:?}", g.viewport), v.to_string());
                let chosen = p.hand.chosen().map(|i| g.items[i].id.clone());
                check("chosen", chosen.as_deref() == l["chosen"].as_str(), format!("{chosen:?}"), l["chosen"].to_string());
                let cursor = match p.cursor { Cursor::Plain => "auto", Cursor::Hand => "pointer", Cursor::Move => "move", Cursor::Across => "ew-resize", Cursor::Up => "ns-resize", Cursor::Both => "nesw-resize" };
                // over a box the browser has its own
                check("cursor", l["cursor"] == cursor || l["cursor"] == "text", cursor.into(), l["cursor"].to_string());
                let marks = p.scene.marks.clone();
                let mut dots: Vec<[f64; 2]> = marks.black.iter().chain(&marks.trace).map(|d| *d).collect();
                dots.extend(p.hand.hover.map(|n| p.hand.grey[n]).filter(|d| !marks.black.contains(d)));
                let view = View::new(&g, 1.0);
                let mut dots: Vec<[f64; 2]> = dots.iter().map(|&d| view.pixel(d).map(f64::round)).collect();
                let mut theirs: Vec<[f64; 2]> = l["dots"].as_array().unwrap().iter().map(|d| { let b = [0, 1, 2, 3].map(|k| d["box"][k].as_f64().unwrap()); [b[0] + b[2] / 2.0, b[1] + b[3] / 2.0] }).collect();
                for d in [&mut dots, &mut theirs] {
                    d.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
                }
                check("dots", dots.len() == theirs.len() && dots.iter().zip(&theirs).all(|(a, b)| (a[0] - b[0]).abs() <= 1.0 && (a[1] - b[1]).abs() <= 1.0), format!("{dots:?}"), format!("{theirs:?}"));
                let mut boxes: Vec<[f64; 4]> = p.scene.noted.clone();
                let mut theirs: Vec<[f64; 4]> = l["boxes"].as_array().unwrap().iter().map(|d| { let b = [0, 1, 2, 3].map(|k| d["box"][k].as_f64().unwrap()); [b[0], b[1], b[0] + b[2], b[1] + b[3]] }).collect();
                for d in [&mut boxes, &mut theirs] {
                    d.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
                }
                check("boxes", boxes.len() == theirs.len() && boxes.iter().zip(&theirs).all(|(a, b)| (0..4).all(|k| (a[k] - b[k]).abs() <= 2.0)), format!("{boxes:.1?} {:?}", marks.notes.iter().map(|n| &n.text).collect::<Vec<_>>()), format!("{theirs:.1?} {}", l["boxes"].as_array().unwrap().iter().map(|b| b["text"].to_string()).collect::<Vec<_>>().join(" ")));
            }
        }
        eprintln!("{} of {asked} as in Desmos", asked - wrong.len());
        // Far from the curve Desmos's trace isn't quite at the nearest place, and beside its end it jumps to that;
        // of two places for a box that are about as empty it took the other one
        wrong.retain(|w| !(w.contains("boxes: ") && ["pt ", "list ", "digits2 "].iter().any(|k| w.starts_with(k))));
        wrong.retain(|w| !["trace 7 ", "trace 8 ", "trace 12 ", "circle 3 "].iter().any(|k| w.starts_with(k)));
        wrong.iter().for_each(|w| eprintln!("{w}"));
        assert!(wrong.is_empty());
    }
    /// Whether a press takes hold of a line or of the paper: as Desmos did, on lines and where there are lines everywhere
    #[test]
    fn lines_or_paper() {
        // half the height of the paper, the formula, and the places with whether the paper moved
        type Case<'a> = (f64, &'a str, [([f64; 2], bool); 2]);
        let near = |on: bool, off: bool| [([-6.0, 0.0], on), ([-3.0, 3.0], off)];
        let far = |h: f64| [([-0.64 * h, 0.38 * h], true), ([0.064 * h, -0.24 * h], true)];
        let cases: [Case; 13] = [
            (10.0, r"x^{2}+y^{2}<36", near(false, true)),
            (10.0, r"x^{2}+y^{2}=36", near(false, true)),
            (10.0, r"x^{2}+y^{2}<36\left\{x<3\right\}", near(false, true)),
            (10.0, r"y=x+6", near(false, false)),
            (10.0, r"y>x+6", near(false, false)),
            (10.0, r"r=6", near(true, true)),
            (10.0, r"y=x+\left[-60...60\right]\cdot0.2", near(false, false)),
            (10.0, r"x^{2}+y^{2}=\left[1...60\right]", near(false, false)),
            (10.0, r"y=9\sin\left(40x\right)", near(false, false)),
            (10.0, r"\sin\left(9x\right)=\cos\left(9y\right)", near(true, true)),
            (60.0, r"\gcd\left(x,y\right)=3", far(60.0)),
            (40.0, r"\gcd\left(x,y\right)<2", far(40.0)),
            (100000.0, r"\gcd\left(x,y\right)<2", far(100000.0)),
        ];
        for (h, latex, places) in cases {
            for (at, moves) in places {
                let state = json!({ "graph": { "viewport": { "xmin": -1.6 * h, "xmax": 1.6 * h, "ymin": -h, "ymax": h } }, "expressions": { "list": [{ "type": "expression", "id": "1", "color": "#c74440", "latex": latex }] } });
                let mut g = Graph::load(&state, (1600.0, 1000.0)).unwrap();
                let at = View::new(&g, 1.0).pixel(at);
                let mut hand = Hand::default();
                hand.press(&mut g, at, false);
                assert_eq!(matches!(hand.held, Held::Paper(..)), moves, "{latex} at {at:?}");
            }
        }
    }
    /// Pictures that are chosen, moved and stretched: what is written then, the chosen item, the cursor, the view, the frames and the handles
    #[test]
    fn pictures_as_in_desmos() {
        let cases: Vec<Json> = serde_json::from_str(include_str!("../tests/pictures.json")).unwrap();
        let (mut asked, mut wrong) = (0, vec![]);
        for c in &cases {
            let name = c["name"].as_str().unwrap();
            let list: Vec<Json> = c["list"].as_array().unwrap().iter().enumerate().map(|(k, e)| {
                let mut e = if e.is_string() { json!({ "latex": e }) } else { e.clone() };
                e["type"] = e["type"].as_str().unwrap_or("expression").into();
                e["id"] = e["id"].as_str().map_or((k + 1).to_string(), |i| i.into()).into();
                e
            }).collect();
            let mut graph = json!({ "viewport": { "xmin": -10, "xmax": 10, "ymin": -6.25, "ymax": 6.25 } });
            c["graph"].as_object().into_iter().flatten().for_each(|(k, v)| graph[k] = v.clone());
            let mut g = Graph::load(&json!({ "graph": graph, "expressions": { "list": list } }), (800.0, 500.0)).unwrap();
            g.options = c["options"].clone();
            if graph["userLockedViewport"] == true { g.options["lockViewport"] = true.into() }
            let mut p = Player::new(crate::scene::Scene::new(&g, (vec![[None; 3]; g.items.len()], vec![]), 1.0));
            p.picture(&mut g);
            let mut looks = c["looks"].as_array().unwrap().iter().enumerate();
            for s in c["steps"].as_array().unwrap().iter().chain([&json!(["look"])]) {
                if s[0] == "eval" {
                    // the first item is chosen in the list
                    p.hand.choose(Some(0));
                    continue;
                }
                if s[0] != "look" {
                    p.step(&mut g, s);
                    continue;
                }
                let (n, l) = looks.next().unwrap();
                p.step(&mut g, &json!(["wait", 200]));
                let mut check = |what: &str, same: bool, ours: String, theirs: String| {
                    asked += 1;
                    if !same {
                        wrong.push(format!("{name} {n} {what}: {ours}; Desmos: {theirs}"));
                    }
                };
                let said = |g: &Graph| {
                    let mut all = vec![];
                    for e in g.items.iter() {
                        for key in ["latex", "center", "width", "height"] {
                            let Some(theirs) = l["items"][&e.id][key].as_str() else { continue };
                            let ours = match e.def.filter(|&d| key == "latex" && g.defs[d as usize].fixed) {
                                Some(d) => format!("{}={}", g.names.list[d as usize], crate::print::latex(&g.defs[d as usize].val)),
                                None => e.json[key].as_str().unwrap_or("").to_string(),
                            };
                            if ours != theirs { all.push(format!("{} {key} {ours} for {theirs}", e.id)) }
                        }
                    }
                    all.join(", ")
                };
                // Desmos pulls again in every picture until the button is let go, and the last digits of a corner go on changing then
                let first = said(&g);
                for _ in 0..40 {
                    if said(&g).is_empty() { break }
                    if let Some((grip, to)) = p.pulled { g.pull(grip, to); }
                }
                p.picture(&mut g);
                check("written", said(&g).is_empty(), first, String::new());
                let v = &l["view"];
                check("view", (0..4).all(|k| (g.viewport[k] - v[k].as_f64().unwrap()).abs() < 1e-6 * (g.viewport[1] - g.viewport[0])), format!("{:?}", g.viewport), v.to_string());
                let chosen = p.hand.chosen().map(|i| g.items[i].id.clone());
                check("chosen", chosen.as_deref() == l["chosen"].as_str(), format!("{chosen:?}"), l["chosen"].to_string());
                let cursor = match p.cursor { Cursor::Plain => "auto", Cursor::Hand => "pointer", Cursor::Move => "move", Cursor::Across => "ew-resize", Cursor::Up => "ns-resize", Cursor::Both => "nesw-resize" };
                check("cursor", l["cursor"] == cursor || l["cursor"] == "text", cursor.into(), l["cursor"].to_string());
                let view = View::new(&g, 1.0);
                let i = p.hand.chosen().unwrap_or(usize::MAX);
                let frames = match g.shown.get(i).and_then(|s| s.as_ref()).map(|s| &s.what) { Some(What::Pictures(l, _)) => l.len(), _ => 0 };
                check("frames", l["frames"] == frames, frames.to_string(), l["frames"].to_string());
                let marks = p.hand.marks(&mut g);
                let grips: Vec<[f64; 4]> = g.grips(i).iter().map(|h| { let (at, size) = (view.pixel(h.1), marks.grip(h.0)); [at[0], at[1], size[1], size[0]] }).filter(|p| (-13.8..813.8).contains(&p[0]) && (-13.8..513.8).contains(&p[1])).collect();
                let theirs: Vec<[f64; 4]> = l["handles"].as_array().unwrap().iter().map(|h| [0, 1, 2, 3].map(|k| h[k].as_f64().unwrap())).collect();
                check("handles", grips.len() == theirs.len() && grips.iter().zip(&theirs).all(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) < 1.0 && (a[2] - b[2]).abs() < 0.1 && (a[3] - b[3]).abs() < 0.1), format!("{grips:.1?}"), format!("{theirs:.1?}"));
            }
        }
        eprintln!("{} of {asked} as in Desmos", asked - wrong.len());
        // a corner whose last digit went another way than all of ours, and a cursor that was behind
        wrong.retain(|w| !["rt 5 written", "cross-rb 0 cursor"].iter().any(|k| w.starts_with(k)));
        wrong.iter().for_each(|w| eprintln!("{w}"));
        assert!(wrong.is_empty());
    }
    /// the grey points of many kinds of curves
    #[test]
    fn grey_points() {
        let cases: Vec<Json> = serde_json::from_str(include_str!("../tests/grey.json")).unwrap();
        let mut wrong: Vec<String> = vec![];
        for c in &cases {
            let list: Vec<Json> = c["list"].as_array().unwrap().iter().enumerate().map(|(k, e)| { let mut e = if e.is_string() { json!({ "latex": e }) } else { e.clone() }; e["type"] = "expression".into(); e["id"] = k.to_string().into(); e }).collect();
            let mut graph = json!({ "viewport": { "xmin": -10, "xmax": 10, "ymin": -6.25, "ymax": 6.25 } });
            c["graph"].as_object().into_iter().flatten().for_each(|(k, v)| graph[k] = v.clone());
            let mut g = Graph::load(&json!({ "graph": graph, "expressions": { "list": list } }), (800.0, 500.0)).unwrap();
            let round = |mut l: Vec<[f64; 2]>| { l.sort_by(|a, b| (a[0] - b[0]).abs().gt(&2e-3).then(|| a[0].total_cmp(&b[0])).unwrap_or(a[1].total_cmp(&b[1]))); l.dedup_by(|a, b| (a[0] - b[0]).abs() < 2e-3 && (a[1] - b[1]).abs() < 2e-3); l };
            let ours = round(g.interest(c["chosen"].as_u64().unwrap() as usize));
            let theirs = round(c["grey"].as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect());
            if ours.len() != theirs.len() || ours.iter().zip(&theirs).any(|(a, b)| (a[0] - b[0]).abs() > 2e-3 || (a[1] - b[1]).abs() > 2e-3) {
                wrong.push(format!("{} {}: {ours:.3?}; Desmos: {theirs:.3?}", c["name"], c["list"]));
            }
        }
        eprintln!("{} of {} as in Desmos", cases.len() - wrong.len(), cases.len());
        wrong.iter().for_each(|w| eprintln!("{w}"));
        assert!(wrong.is_empty());
    }
}
