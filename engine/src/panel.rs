//! The list beside the graph, the buttons on it and what opens over both. Only rows that are seen are set, and again only when something they show
//! has a new value; what no row shows is never worked out for it.
use crate::boxes;
use crate::doc::Doc;
use crate::edit::Line;
use crate::field::Field;
use crate::glyphs::{Glyphs, Icon, Patch};
use crate::graph::Graph;
use crate::keypad::{self, Keypad};
use crate::maths;
use crate::pen::*;
use crate::rows::{Row, GUTTER};
use crate::scene::Vertex;
use serde_json::Value as Json;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// what the card draws beside and over the graph, in pixels of the window
#[derive(Default)]
pub struct Side {
    /// where the graph begins, and how high it is (0: as the window)
    pub left: u32,
    pub high: u32,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub patches: Vec<Patch>,
    /// the card doesn't have this yet
    pub changed: bool,
}

#[derive(Clone)]
pub enum Edit {
    Maths(Field),
    Plain(Line),
}
/// what is being typed
#[derive(Clone)]
pub struct Focus {
    pub place: Place,
    pub edit: Edit,
    /// how far it has moved to the left, so that the cursor is seen
    pub scroll: f32,
}

/// where words below the mouse stand
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tip {
    Below,
    Left,
    /// what is wrong: grey, and wider
    Error,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Menu {
    Plus,
    /// of an item, and the column of a table
    Style(Id, usize),
    Modes(Id),
    /// of the regression of a table (`Act::Fitting`), and its colours: 3
    Fitting(Id, u8),
    /// numbers of an item (`Graph::numbers`)
    Numbers(Id, u8),
    Settings,
    /// the shortcuts
    Keys,
    /// save the changes before something else is opened (or the window closed)?
    Ask,
}

/// what the user does in the window, apart from the graph
#[derive(Default)]
pub struct Ui {
    /// the list with buttons to copy and delete
    pub edit: bool,
    pub focus: Option<Focus>,
    pub chosen: Option<Id>,
    pub hover: Option<Act>,
    pub menu: Option<Menu>,
    /// how far what a menu holds is moved up, and how far it could be: in low windows
    pub menu_off: f32,
    pub menu_room: f32,
    /// what the keys work in an open menu, by its name ("": the sign it belongs to), and whether that is shown
    pub stop: Option<(Rc<str>, bool)>,
    /// the settings below "More Options" are open
    pub more: bool,
    /// the box of the 3D calculator: each side has limits of its own
    pub sides: bool,
    /// upright words that only this calculator has: segment, sphere ...
    pub words: Vec<String>,
    /// the slider whose limits are typed
    pub limits: Option<Id>,
    /// the slider that keys move, and whether the mouse holds it
    pub thumb: Option<(Id, bool)>,
    /// how far the middles of the knobs have grown that the mouse is on or was on, 0 to 1
    pub swell: Vec<(Id, f32)>,
    /// the button that keys press
    pub ring: Option<Act>,
    /// the cursor is seen
    pub blink: bool,
    /// an item on its way: how far below its top the mouse holds it, where the mouse is, and where it would go (before this item, in this folder)
    pub moving: Option<(Id, f32, f32, usize, Option<Id>)>,
    /// tables moved to the side
    pub sideways: HashMap<Id, f32>,
    /// pictures for the gutter
    pub thumbs: HashMap<String, u16>,
    /// addresses of pictures that can't be had, for a page: their rows say so
    pub failed: HashSet<String>,
    /// some formula draws random numbers
    pub random: bool,
    /// some formula makes a tone; and nobody has allowed them yet, or not any more
    pub tones: bool,
    pub muted: bool,
    /// the buttons in the boxes of grey points: their middles in the window, and what they write
    pub exports: Vec<([f32; 2], Rc<str>)>,
    pub errors: HashMap<Id, String>,
    /// words below the mouse
    pub tip: Option<(String, Rect, Tip)>,
    /// only items with this in them are shown
    pub search: Option<String>,
    pub keypad: Keypad,
    /// the handle of a matrix is held
    pub pulled: bool,
    /// how much of its way in the keypad has gone, 0 to 1
    pub risen: f32,
    /// where the mouse is, and whether it is held down
    pub mouse: (f32, f32, bool),
    /// a message at the foot of the window, and until when
    pub toast: Option<(String, f64)>,
    pub large: bool,
    pub contrast: bool,
    pub playing: bool,
    /// how far the needle of the ticker's metronome leans to the right, in whole degrees
    pub swing: f32,
    /// what the ticker's row says, and of which state of the graph that is
    pub ticker: crate::rows::TickerSays,
    pub ticker_at: Option<(u64, u64)>,
    /// the last step of the ticker had nothing to do
    pub idle: Option<bool>,
    /// the objects of Desmos Geometry are shown above the list; how many there are, and of which state of the graph that is
    pub objects: bool,
    pub counted: Option<usize>,
    pub counted_at: Option<(u64, u64)>,
    /// lists shown with all they have
    pub whole: HashSet<Id>,
}
impl Ui {
    /// the keys are there while a formula is typed into
    pub fn keys(&self) -> bool {
        self.keypad.open && matches!(&self.focus, Some(Focus { edit: Edit::Maths(_), .. }))
    }
    pub fn focused(&self, id: &str, path: &str) -> bool {
        self.focus.as_ref().is_some_and(|f| *f.place.id == *id && *f.place.path == *path)
    }
}

/// a row, set
struct Laid {
    corners: Vec<Vertex>,
    height: f32,
    hits: Vec<Hit>,
    /// how far below a whole pixel of the screen its top is: what is in it is brought onto whole pixels from there
    part: f32,
    used: Vec<(u32, bool)>,
    built: u64,
    looked: u64,
}

/// how far a place is below a whole pixel, in the steps a browser counts in
fn part(y: f32) -> f32 {
    ((y - y.floor()) * 64.0).round().rem_euclid(64.0) / 64.0
}

pub struct Panel {
    pub open: bool,
    /// there is a list: with `--panel no` there is none, and nothing lies on the graph
    pub tab: bool,
    /// folded away for good, by the page around it: no button brings it back, the others stay
    pub gone: bool,
    /// as wide as somebody drew it, in pixels of the graph; else Desmos's width for this window
    pub wide: Option<f32>,
    /// how high the row of the ticker is, in pixels of the graph
    ticker: f32,
    pub ui: Ui,
    glyphs: Glyphs,
    /// the items there is a row for, in order
    pub rows: Vec<usize>,
    /// the first row that is seen, and how much of it is not (pixels of the screen)
    first: usize,
    off: f32,
    /// of every item, in pixels of the screen; guessed until it was set
    heights: Vec<f32>,
    laid: HashMap<usize, Laid>,
    /// where the row that is set next will probably be (`Laid::part`)
    part: f32,
    dirty: bool,
    s: f32,
    window: (u32, u32),
    home: bool,
    pub hits: Vec<Hit>,
    /// from this one on they belong to what is open over everything
    over: usize,
    pub side: Side,
    /// how many rows were set, for tests
    pub set: usize,
}

/// the first thing in a menu (`Ui::stop`)
pub const FIRST: &str = "\u{1}";
pub const HEAD: f32 = 48.0;
const SEARCH: f32 = 46.0;
/// in a window that is less wide the list lies below the graph
pub const NARROW: f32 = 450.0;

impl Panel {
    pub fn new(doc: &Doc, open: bool) -> Panel {
        let mut p = Panel { open, tab: open, gone: false, wide: None, ticker: 0.0, ui: Ui { blink: true, muted: true, ..Default::default() }, glyphs: Glyphs::new(), rows: vec![], first: 0, off: 0.0, heights: vec![], laid: HashMap::new(), part: 0.0, dirty: true,
            s: 1.0, window: (0, 0), home: false, hits: vec![], over: 0, side: Side::default(), set: 0 };
        p.renew(doc);
        p
    }

    fn below(&self, window: (u32, u32), scale: f64) -> bool {
        (window.0 as f64 / scale) < NARROW as f64
    }
    /// what is left of a window for the graph: where it begins, its width and height, in pixels of the screen
    pub fn paper(&self, window: (u32, u32), scale: f64) -> (u32, u32, u32) {
        if !self.open {
            return (0, window.0, window.1);
        }
        if self.below(window, scale) {
            return (0, window.0, (window.1 as f64 * 0.42).round() as u32);
        }
        let left = self.pixels(window.0, scale);
        (left, window.0 - left, window.1)
    }
    /// how wide the list is beside the graph
    pub fn pixels(&self, window: u32, scale: f64) -> u32 {
        let w = window as f64 / scale;
        let own = (w * 0.2 + 160.0).clamp(320.0, 500.0);
        let wide = self.wide.map_or(own, |x| (x as f64).max(320.0)).min(w - 40.0);
        (wide * scale).round() as u32
    }

    // ---------------------------------------------------------------- which rows

    /// the document has other items, or their order changed
    pub fn renew(&mut self, doc: &Doc) {
        let anchor = self.rows.get(self.first).copied();
        let closed: HashSet<&str> = doc.list.iter().filter(|e| e["type"] == "folder" && e["collapsed"] == true).filter_map(|e| e["id"].as_str()).collect();
        self.rows.clear();
        // what the tools of Geometry made isn't in the list, but above it when it is asked for
        let made = crate::tokens::folder(doc).unwrap_or(0..0);
        self.ui.counted_at = None;
        match self.ui.search.as_deref().map(plain).map(|s| s.strip_suffix("()").map_or(s.clone(), |t| format!("{t}("))).filter(|s| !s.is_empty()) {
            None => self.rows.extend((0..doc.list.len()).filter(|i| !made.contains(i)).filter(|&i| doc.list[i]["folderId"].as_str().is_none_or(|f| !closed.contains(f)))),
            Some(s) => {
                // what was found, below the folder it lies in
                let found = |e: &Json| {
                    let cells = |c: &Json| c["values"].as_array().into_iter().flatten().chain([&c["latex"]]).filter_map(|v| v.as_str()).any(|t| plain(t).contains(&s));
                    ["title", "text", "label", "name"].iter().filter_map(|k| e[k].as_str()).any(|t| t.contains(&s))
                        || e["latex"].as_str().into_iter().chain(e["clickableInfo"]["latex"].as_str()).any(|t| plain(t).contains(&s))
                        || e["columns"].as_array().into_iter().flatten().any(cells)
                };
                for i in (0..doc.list.len()).filter(|i| !made.contains(i)) {
                    if found(&doc.list[i]) {
                        if let Some(f) = doc.folder(i).filter(|f| !self.rows.contains(f)) {
                            self.rows.push(f);
                        }
                        self.rows.push(i);
                    }
                }
            }
        }
        if self.ui.objects && !made.is_empty() { self.rows.insert(0, made.start) }
        // the empty row behind them
        self.rows.push(doc.list.len());
        let draws = |t: &Json| t.as_str().is_some_and(|t| t.contains("\\operatorname{random}") || t.contains("\\operatorname{shuffle}"));
        self.ui.tones = doc.list.iter().any(|e| crate::sound::speaks(&e["latex"]));
        self.ui.random = doc.list.iter().any(|e| draws(&e["latex"]) || draws(&e["clickableInfo"]["latex"]) || e["columns"].as_array().into_iter().flatten().any(|c| draws(&c["latex"]))) || draws(&doc.head["expressions"]["ticker"]["handlerLatex"]);
        let s = self.s;
        self.heights = doc.list.iter().map(|e| guess(e) * s).chain([56.0 * s]).collect();
        for (&i, l) in &self.laid {
            if let Some(h) = self.heights.get_mut(i) {
                *h = l.height;
            }
        }
        self.laid.clear();
        if let Some(a) = anchor {
            self.first = self.rows.partition_point(|&r| r < a).min(self.rows.len() - 1);
        }
        self.dirty = true;
    }
    /// this row has to be set anew
    pub fn again(&mut self, i: usize) {
        self.laid.remove(&i);
        self.dirty = true;
    }
    pub fn all_again(&mut self) {
        self.laid.clear();
        self.dirty = true;
    }
    pub fn touch(&mut self) {
        self.dirty = true;
    }
    pub fn scroll(&mut self, pixels: f32) {
        self.off += pixels.round();
        self.dirty = true;
    }
    /// moved to its beginning
    pub fn top_again(&mut self) {
        (self.first, self.off, self.dirty) = (0, 0.0, true);
    }
    /// a small round picture for the gutter
    pub fn thumb(&mut self, url: String, w: u32, h: u32, pixels: &[u8]) {
        // as large as it is ever shown on a screen with twice the pixels
        let side = 120u32;
        let f = (side as f32 / w.min(h).max(1) as f32).min(1.0);
        let (nw, nh) = (((w as f32 * f) as u32).clamp(1, 8 * side), ((h as f32 * f) as u32).clamp(1, 8 * side));
        let small = image::RgbaImage::from_raw(w, h, pixels.to_vec()).map(|i| image::imageops::thumbnail(&i, nw, nh).into_raw());
        if let Some(p) = small {
            self.ui.thumbs.insert(url, self.glyphs.thumbs.len() as u16);
            self.glyphs.thumbs.push((nw, nh, p));
            self.all_again();
        }
    }
    /// another graphics card, which knows no letters yet
    pub fn new_card(&mut self) {
        self.glyphs.anew();
        self.all_again();
    }
    pub fn glyphs(&mut self) -> &mut Glyphs {
        &mut self.glyphs
    }
    /// where the rows begin, in pixels of the graph
    fn top(&self, doc: &Doc) -> f32 {
        let y = if self.below(self.window, self.s as f64) { (self.window.1 as f64 * 0.42).round() as f32 / self.s + 1.0 } else { 0.0 };
        y + maths::cut(HEAD) + if ticker(doc) { self.ticker } else { 0.0 } + if self.ui.search.is_some() { SEARCH } else { 0.0 } - maths::cut(1.0)
    }
    fn space(&self, doc: &Doc) -> f32 {
        let keys = if self.ui.keys() { keypad::HIGH * self.s } else { 0.0 };
        (self.window.1 as f32 - keys - self.top(doc) * self.s).max(0.0)
    }
    /// what the keypad needs to know: the window in pixels of the graph, whether the keys are there. None: there is no keypad
    pub fn keypad(&self) -> Option<(f32, f32, bool)> {
        (self.tab && self.open).then(|| (self.window.0 as f32 / self.s, self.window.1 as f32 / self.s, self.ui.keys()))
    }
    /// moved so far that a row is seen as a whole, if it can be
    pub fn reveal(&mut self, g: &mut Graph, doc: &Doc, i: usize) {
        let Some(k) = self.rows.iter().position(|&r| r == i) else { return };
        let _screen = maths::Screen::new(self.s);
        let foot = 60.0 * self.s;
        let space = self.space(doc) - foot;
        if k <= self.first {
            let part = k == self.first && self.off < 1.0;
            if !part {
                (self.first, self.off) = (k, 0.0);
                self.dirty = true;
            }
            return;
        }
        let mut y = -self.off;
        for n in self.first..=k {
            y += self.high(g, doc, n);
        }
        if y > space {
            self.off += y - space;
            self.dirty = true;
        }
    }
    /// at the top of the list
    pub fn show(&mut self, i: usize) {
        if let Some(k) = self.rows.iter().position(|&r| r == i) {
            (self.first, self.off, self.dirty) = (k, 0.0, true);
        }
    }
    pub fn hit(&self, x: f64, y: f64) -> Option<&Hit> {
        let (x, y) = (x as f32 / self.s, y as f32 / self.s);
        self.hits.iter().rev().find(|h| h.has(x, y))
    }
    /// what is open over the list
    pub fn menu_hits(&self) -> &[Hit] {
        &self.hits[self.over.min(self.hits.len())..]
    }
    /// is this place on something that is open over the list?
    pub fn in_menu(&self, x: f32, y: f32) -> bool {
        self.hits[self.over.min(self.hits.len())..].iter().any(|h| h.has(x, y))
    }
    /// Where an item (with all in it) would go if its top was at `y`: before which one, and into which folder. The nearest place between two rows;
    /// at the end of a folder it is still in it as long as it doesn't reach below that.
    pub fn slot(&self, doc: &Doc, i: usize, y: f32) -> (usize, Option<Id>) {
        let own = i..doc.end_of(i);
        let folder = doc.kind(i) == "folder";
        let mut at = self.top(doc) * self.s - self.off;
        let y = y * self.s;
        let mut best: Option<(f32, usize, Option<Id>)> = None;
        let id = |k: usize| Id::from(doc.id(k).as_str());
        let mut before: Option<usize> = self.rows[..self.first.min(self.rows.len())].iter().rev().find(|r| !own.contains(r)).copied();
        for &r in &self.rows[self.first.min(self.rows.len())..] {
            if own.contains(&r) {
                continue;
            }
            // the row above says which folder is open here, the one below whether it goes on
            let open = before.and_then(|b| if doc.kind(b) == "folder" && doc.list[b]["collapsed"] != true { Some(id(b)) } else { doc.folder(b).map(id) });
            let goes_on = r < doc.list.len() && doc.folder(r).map(id) == open && open.is_some();
            let into = if goes_on || y < at { open.clone() } else { None };
            let place = if r < doc.list.len() { r } else { doc.list.len() };
            if !(folder && goes_on) && best.as_ref().is_none_or(|b| (at - y).abs() < b.0) {
                best = Some(((at - y).abs(), place, into.filter(|_| !folder)));
            }
            if r >= doc.list.len() || at > self.window.1 as f32 {
                break;
            }
            at += self.heights[r];
            before = Some(r);
        }
        best.map_or((i, None), |b| (b.1, b.2))
    }
    pub fn named(&self, name: &str) -> Option<&Hit> {
        self.hits.iter().find(|h| *h.name == *name).or_else(|| self.hits.iter().find(|h| h.name.starts_with(name)))
    }
    pub fn field(&self, place: &Place) -> Option<&Hit> {
        self.hits.iter().rev().find(|h| matches!(&h.act, Act::Field(p, ..) if p == place))
    }
    /// where a row is on the screen, in pixels of the graph: its top and height
    pub fn row_at(&self, doc: &Doc, i: usize) -> Option<[f32; 2]> {
        let mut y = self.top(doc) * self.s - self.off;
        for &r in &self.rows[self.first.min(self.rows.len())..] {
            if r == i {
                return Some([y / self.s, self.heights[r] / self.s]);
            }
            y += self.heights[r];
            if y > self.window.1 as f32 {
                break;
            }
        }
        None
    }

    // ---------------------------------------------------------------- what is seen

    /// Bring what is seen up to date, for a window of so many pixels; true if there is something new to draw.
    pub fn update(&mut self, g: &mut Graph, doc: &Doc, window: (u32, u32), scale: f64, home: bool) -> bool {
        if self.dirty { self.ui.words = crate::complain::words_of(g) }
        let _screen = maths::Screen::new(scale as f32);
        let (left, _, high) = self.paper(window, scale);
        if (self.s, self.side.left, self.window.0) != (scale as f32, left, window.0) {
            // rows are as high as their text needs in this width
            self.all_again();
        }
        self.dirty |= (self.window, self.home) != (window, home);
        (self.s, self.window, self.home, self.side.left, self.side.high) = (scale as f32, window, home, left, high);
        for _ in 0..3 {
            let epoch = self.glyphs.epoch;
            if self.open && ticker(doc) && (self.dirty || self.ui.ticker_at != Some((g.now, g.kinds_changed()))) {
                let says = crate::rows::ticker_says(g, self.ui.idle.filter(|_| self.ui.playing));
                self.ui.ticker_at = Some((g.now, g.kinds_changed()));
                self.dirty |= says != self.ui.ticker;
                self.ui.ticker = says;
            }
            if self.open && g.names.geometry && self.ui.counted_at != Some((g.now, g.kinds_changed())) {
                let n = crate::tokens::count(g, doc);
                self.ui.counted_at = Some((g.now, g.kinds_changed()));
                self.dirty |= n != self.ui.counted;
                self.ui.counted = n;
            }
            if self.open && self.dirty && ticker(doc) {
                let w = self.width();
                self.ticker = crate::menus::Ticker::new(&mut Pen::new(&mut self.glyphs), &self.ui, doc, w).high();
            }
            if self.open {
                self.settle(g, doc);
            }
            if !self.dirty {
                return false;
            }
            self.build(g, doc);
            if self.glyphs.epoch == epoch {
                break;
            }
            // the picture with the letters was full and began anew
            self.laid.clear();
            self.dirty = true;
        }
        self.side.patches.append(&mut self.glyphs.patches);
        self.dirty = false;
        self.side.changed = true;
        true
    }

    /// set the rows that are seen, and keep the list from being moved past its ends
    fn settle(&mut self, g: &mut Graph, doc: &Doc) {
        let space = self.space(doc);
        if self.first >= self.rows.len() {
            (self.first, self.off) = (self.rows.len() - 1, 0.0);
        }
        // far away: past the rows on the way without setting them
        while self.off > self.heights[self.rows[self.first]] + space && self.first + 1 < self.rows.len() {
            self.off -= self.heights[self.rows[self.first]];
            self.first += 1;
        }
        while self.first > 0 && -self.off > self.heights[self.rows[self.first - 1]] + space {
            self.first -= 1;
            self.off += self.heights[self.rows[self.first]];
        }
        self.part = part(self.top(doc) * self.s - self.off);
        self.back(g, doc);
        loop {
            let h = self.high(g, doc, self.first);
            if self.off < h || self.first + 1 >= self.rows.len() {
                self.off = self.off.min(h);
                break;
            }
            self.off -= h;
            self.first += 1;
        }
        let (mut y, mut k) = (-self.off, self.first);
        let top = self.top(doc) * self.s;
        while y < space && k < self.rows.len() {
            self.part = part(top + y);
            y += self.high(g, doc, k);
            k += 1;
        }
        // there is some air below the last one
        let space = space - 86.0 * self.s;
        if y < space && (self.first > 0 || self.off > 0.0) {
            self.off -= (space - y).round();
            self.back(g, doc);
        }
        if self.laid.len() > 400 {
            let seen: HashSet<usize> = self.rows[self.first..k.max(self.first)].iter().copied().collect();
            self.laid.retain(|i, _| seen.contains(i));
        }
    }
    fn back(&mut self, g: &mut Graph, doc: &Doc) {
        while self.off < 0.0 {
            if self.first == 0 {
                self.off = 0.0;
                break;
            }
            self.first -= 1;
            self.off += self.high(g, doc, self.first);
        }
    }
    /// how high a row is; it is set if it isn't, or not any more
    fn high(&mut self, g: &mut Graph, doc: &Doc, k: usize) -> f32 {
        let i = self.rows[k];
        if let Some(l) = self.laid.get_mut(&i) {
            if l.looked == g.now {
                return l.height;
            }
            l.looked = g.now;
            let built = l.built;
            let stale = l.used.iter().any(|&(d, value)| {
                if value { g.fresh(d) } else { g.ready(d) }
                g.defs[d as usize].changed > built
            });
            if !stale {
                return l.height;
            }
        }
        let part = self.laid.get(&i).map_or(self.part, |l| l.part);
        let new = self.lay(g, doc, i, part);
        let h = new.height;
        self.heights[i] = h;
        self.dirty = true;
        self.laid.insert(i, new);
        h
    }
    /// how wide the list is, in pixels of the graph
    fn width(&self) -> f32 {
        if self.below(self.window, self.s as f64) { self.window.0 as f32 / self.s } else { self.side.left as f32 / self.s }
    }

    fn lay(&mut self, g: &mut Graph, doc: &Doc, i: usize, part: f32) -> Laid {
        self.set += 1;
        let (s, w) = (self.s, self.width());
        let built = g.now;
        let mut corners = vec![];
        let (height, hits, used);
        if i >= doc.list.len() {
            let mut pen = Pen::new(&mut self.glyphs);
            pen.rect([0.0, 0.0, w, 57.0], WHITE);
            pen.rect([0.0, 1.0, GUTTER, 26.0], grey(238));
            pen.fade([0.0, 27.0, GUTTER, 26.0], grey(238), WHITE, 26);
            pen.rect([GUTTER - 1.0, 1.0, 1.0, 36.0], ink(0.04));
            pen.rect([0.0, 0.0, w - 1.0, 1.0], EDGE);
            pen.text(crate::glyphs::Face::Plain, &crate::tokens::number(doc, i).to_string(), 10.4, ink(0.65), 2.0, 2.0 + foot(11.0, 10.4));
            pen.hit([0.0, 0.0, w, 57.0], Act::After, "");
            (height, used) = (56.0, vec![]);
            hits = pen.draw_at(s, part, &mut corners);
        } else {
            let id: Id = doc.id(i).as_str().into();
            let mut row = Row { pen: Pen::new(&mut self.glyphs), g, doc, ui: &mut self.ui, i, id, w, used: vec![], zoom: false, high: 0.0 };
            let more = row.out();
            height = row.write() + 2.0 * more + 1.0 - maths::cut(1.0) + maths::cut(6.0) - 6.0;
            used = std::mem::take(&mut row.used);
            hits = row.pen.draw_at(s, part + more * s, &mut corners);
        }
        Laid { corners, height: height * s, hits, part, used, built, looked: g.now }
    }

    /// everything that is seen, as triangles
    fn build(&mut self, g: &mut Graph, doc: &Doc) {
        let s = self.s;
        let (width, height) = (self.window.0 as f32 / s, self.window.1 as f32 / s);
        let mut out = std::mem::take(&mut self.side.vertices);
        out.clear();
        self.hits.clear();
        let below = self.below(self.window, s as f64);
        let w = self.width();
        let y0 = if self.open && below { self.side.high as f32 / s } else { 0.0 };
        if self.open {
            let top = self.top(doc) * s;
            let mut pen = Pen::new(&mut self.glyphs);
            pen.rect([0.0, y0, w, height - y0], WHITE);
            pen.hit([0.0, y0, w, height - y0], Act::After, "");
            let hits = pen.draw(s, &mut out);
            self.hits.extend(hits);
            let mut y = top - self.off;
            let start = out.len();
            let moving = self.ui.moving.as_ref().and_then(|m| doc.find(&m.0)).map(|i| i..doc.end_of(i));
            let mut lifted = vec![];
            let mut last = None;
            // the others make room where it would go
            let gap = self.ui.moving.as_ref().map(|m| m.3);
            let room: f32 = moving.iter().flat_map(|m| m.clone()).filter(|i| self.rows.contains(i)).map(|i| self.heights[i]).sum();
            for k in self.first.min(self.rows.len())..self.rows.len() {
                let i = self.rows[k];
                let at = if gap == Some(i) { y + room } else { y };
                y = (at + 0.5 / 64.0).floor();
                if y >= self.window.1 as f32 {
                    break;
                }
                // what is in a row is brought onto whole pixels from where it really is
                let part = part(at);
                if self.laid.get(&i).is_some_and(|l| l.part != part) {
                    let new = self.lay(g, doc, i, part);
                    self.laid.insert(i, new);
                }
                let Some(l) = self.laid.get(&i) else { break };
                if moving.as_ref().is_some_and(|m| m.contains(&i)) {
                    lifted.push(i);
                    continue;
                } else {
                    out.extend(l.corners.iter().map(|c| Vertex { at: [c.at[0], c.at[1] + y], ..*c }));
                    let dy = y / s;
                    self.hits.extend(l.hits.iter().map(|h| {
                        let mut h = h.clone();
                        h.at[1] += dy;
                        if let Act::Field(_, at, _) = &mut h.act {
                            at[1] += dy;
                        }
                        h
                    }));
                    if self.ui.chosen.is_some() && i < doc.list.len() && self.ui.chosen.as_deref() == doc.list[i]["id"].as_str() {
                        last = Some((at, l.height));
                    }
                }
                y = at + l.height;
            }
            if let Some(h) = self.ui.ring.as_ref().and_then(|a| self.hits.iter().find(|h| h.act == *a)) {
                let [x, y, w, h] = if let Act::Delete(_) = h.act { [h.at[0] + h.at[2] / 2.0 - 11.0, h.at[1] + h.at[3] / 2.0 - 13.0, 22.0, 26.0] } else { h.at };
                let r = if matches!(self.ui.ring, Some(Act::Icon(..) | Act::Play(_))) { h / 2.0 } else { 3.0 };
                let mut pen = Pen::new(&mut self.glyphs);
                if h > 2.0 * r + 0.5 { pen.rim([x - 1.0, y - 1.0, w + 2.0, h + 2.0], [r + 1.0; 4], 2.0, BLACK) } else {
                    // around a sign: black, and white outside
                    pen.ring(x + r, y + r, r + 1.0, 1.0, WHITE);
                    pen.ring(x + r, y + r, r, 1.0, BLACK);
                }
                pen.draw(s, &mut out);
            }
            // the lower line of the chosen one, on whole pixels
            if let Some((y, h)) = last {
                let mut pen = Pen::new(&mut self.glyphs);
                pen.rect([0.0, (y + h).round() / s - 1.0, w - 1.0, 1.0], BLUE);
                pen.draw(s, &mut out);
            }
            // how large the matrix is, below its handle
            let grip = self.hits.iter().find(|h| matches!(h.act, Act::Matrix(..)) && (self.ui.pulled || self.ui.hover.as_ref() == Some(&h.act)));
            if let Some((h, Act::Matrix(_, rows, columns))) = grip.map(|h| (h.at, h.act.clone())) {
                let (x, y) = (h[0] + 11.0, h[1] + 22.0);
                let mut pen = Pen::new(&mut self.glyphs);
                let set = pen.still(&format!("{rows}\\times {columns}"), 14.168, BLACK, f32::MAX);
                let w = set.end + 6.0;
                pen.round([x - w / 2.0, y, w, 19.17], 3.0, rgb(215, 230, 255));
                pen.put(&set, x - w / 2.0 + 3.0, y + 1.0);
                pen.draw(s, &mut out);
            }
            if !lifted.is_empty() {
                self.lifted(&lifted, &mut out);
            }
            boxes::clip(&mut out, start, [0.0, top.round() + s.round(), w * s, height * s]);
            let limit = top / s + 1.0;
            self.hits.retain(|h| h.at[1] + h.at[3] > limit || matches!(h.act, Act::After));
            self.head(doc, y0, w, &mut out);
            // the edge of the list
            let mut pen = Pen::new(&mut self.glyphs);
            if below {
                pen.rect([0.0, y0, w, 1.0], ink(0.2));
            } else {
                pen.rect([w - 1.0, 0.0, 1.0, height], ink(0.2));
                for (k, a) in [0.10, 0.07, 0.045, 0.02].into_iter().enumerate() {
                    pen.rect([w + k as f32, 0.0, 1.0, height], ink(a));
                }
                pen.hit([w - 4.0, HEAD, 8.0, height], Act::Edge, "");
            }
            let hits = pen.draw(s, &mut out);
            self.hits.extend(hits);
        }
        // on the graph
        if self.tab {
            let mut pen = Pen::new(&mut self.glyphs);
            let ui = &self.ui;
            let flat = |pen: &mut Pen, at: Rect| {
                pen.shadow(at, 5.0, 5.0, ink(0.1));
                pen.round(at, 5.0, grey(237));
                pen.rim(at, [5.0; 4], 1.0, ink(0.1));
            };
            let strong = |act: &Act, menu: bool| if ui.hover.as_ref() == Some(act) || menu { 0.9 } else { 0.6 };
            if !self.open && !self.gone {
                if width < NARROW {
                    let (x, y) = (width - 42.0, self.window.1 as f32 / s - 42.0);
                    pen.icon(Icon::BringUp, 17.6, x + 18.5, y + 18.5, ink(strong(&Act::BringBack, false)));
                    pen.hit([x, y, 37.0, 37.0], Act::BringBack, "Show List");
                } else {
                    flat(&mut pen, [5.0, 5.0, 37.0, 37.0]);
                    pen.icon(Icon::BringBack, 17.6, 23.5, 23.0, ink(strong(&Act::BringBack, false)));
                    pen.hit([5.0, 5.0, 37.0, 37.0], Act::BringBack, "Show List");
                }
            }
            for (at, latex) in &ui.exports {
                let act = Act::Point(latex.clone());
                pen.icon(Icon::Insert, 17.6, at[0], at[1], faint(grey(34), if ui.hover.as_ref() == Some(&act) { 0.8 } else { 0.4 }));
                pen.hit([at[0] - 11.8, at[1] - 13.0, 25.6, 27.6], act, "Export point to expression list");
                pen.tip("Export point to expression list");
            }
            let x = width - 42.0;
            crate::menus3::turners(&mut pen, ui, g, x);
            flat(&mut pen, [x, 5.0, 37.0, 37.0]);
            pen.icon(Icon::Wrench, 16.0, x + 18.5, 23.0, ink(strong(&Act::Wrench, false)));
            if doc.head["graph"]["userLockedViewport"] == true {
                pen.disc(x + 26.0, 30.0, 6.5, grey(237));
                pen.icon(Icon::Lock, 9.0, x + 26.0, 30.0, ink(0.7));
            }
            pen.hit([x, 5.0, 37.0, 37.0], Act::Wrench, "Graph Settings");
            pen.tip("Graph Settings");
            if doc.head["graph"]["userLockedViewport"] != true {
                let high = if self.home { 110.0 } else { 73.0 };
                flat(&mut pen, [x, 47.0, 37.0, high]);
                for (k, (icon, act, name)) in [(Icon::Plus, Act::Zoom(true), "Zoom In"), (Icon::Minus, Act::Zoom(false), "Zoom Out"), (Icon::Home, Act::Home, "Default Viewport")].into_iter().enumerate() {
                    if k == 2 && !self.home {
                        break;
                    }
                    let y = 48.0 + 36.0 * k as f32;
                    if k > 0 {
                        pen.rect([x + 1.0, y - 1.0, 35.0, 1.0], ink(0.1));
                    }
                    pen.icon(icon, if k == 2 { 15.0 } else { 12.0 }, x + 18.5, y + 19.0, ink(strong(&act, false)));
                    pen.hit([x + 1.0, y, 35.0, 35.0], act, name);
                    pen.tip(name);
                }
            }
            let hits = pen.draw(s, &mut out);
            self.hits.extend(hits);
        }
        if let Some((w, h, shown)) = self.keypad() {
            let part = self.ui.risen;
            let start = out.len();
            // on their way out the keys are still seen
            let keys = shown || part > 0.0;
            let gone = 1.0 - ease(part);
            self.ui.keypad.draw(&mut self.glyphs, w, h, keys, Some(self.ui.mouse)).put(&mut self.glyphs, s, 0.0, if keys { (1.5 * keypad::HIGH * gone * s).round() } else { 0.0 }, &mut out);
            if keys && gone > 0.0 {
                for v in &mut out[start..] {
                    v.color = v.color.map(|c| c * (1.0 - gone));
                }
            }
        }
        self.float(g, doc, &mut out);
        self.side.indices.clear();
        self.side.indices.extend((0..out.len() as u32 / 4).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|k| q * 4 + k)));
        self.side.vertices = out;
    }

    /// rows on their way to another place: they lie over the others
    fn lifted(&mut self, rows: &[usize], out: &mut Vec<Vertex>) {
        let s = self.s;
        let Some((_, off, mouse, ..)) = self.ui.moving.clone() else { return };
        let w = self.width();
        let high: f32 = rows.iter().map(|i| self.laid[i].height).sum();
        let mut pen = Pen::new(&mut self.glyphs);
        let y = mouse - off;
        pen.shadow([0.0, y, w - 1.0, high / s], 2.0, 8.0, ink(0.35));
        pen.draw(s, out);
        let mut dy = (y * s).round();
        for i in rows {
            out.extend(self.laid[i].corners.iter().map(|c| Vertex { at: [c.at[0], c.at[1] + dy], ..*c }));
            dy += self.laid[i].height;
        }
    }

    /// the bar above the list, and the row of the ticker
    fn head(&mut self, doc: &Doc, y0: f32, w: f32, out: &mut Vec<Vertex>) {
        let s = self.s;
        let moved = self.first > 0 || self.off > 0.0;
        let below = y0 > 0.0;
        let y0 = if below { y0 + 1.0 } else { 0.0 };
        let mut pen = Pen::new(&mut self.glyphs);
        let ui = &mut self.ui;
        pen.hit([0.0, y0, w, HEAD], Act::Nothing, "");
        pen.fade([0.0, y0, w, HEAD - 1.0], grey(252), grey(234), 47);
        pen.rect([0.0, y0 + HEAD - 1.0, w, 1.0], ink(0.2));
        if ticker(doc) {
            crate::menus::ticker(&mut pen, ui, doc, y0 + HEAD, w);
        }
        let mut y1 = y0 + HEAD + if ticker(doc) { self.ticker } else { 0.0 };
        if let Some(s) = ui.search.clone() {
            crate::menus::search(&mut pen, ui, &s, y1, w);
            y1 += SEARCH;
        }
        if moved {
            let y = y1;
            for (k, a) in [0.10, 0.07, 0.04, 0.02].into_iter().enumerate() {
                pen.rect([0.0, y + k as f32, w - 1.0, 1.0], ink(a));
            }
        }
        let over = |ui: &Ui, a: &Act| ui.hover.as_ref() == Some(a);
        if ui.edit {
            pen.round([5.0, y0 + 6.0, 99.6, 35.0], 3.0, if over(ui, &Act::DeleteAll) { rgb(180, 55, 51) } else { rgb(206, 73, 69) });
            pen.middle("Delete All", 16.0, WHITE, [5.0, y0 + 7.0, 99.6, 35.0]);
            pen.hit([5.0, y0 + 6.0, 99.6, 35.0], Act::DeleteAll, "Delete All");
            let at = [w - 76.25, y0 + 6.0, 70.25, 35.0];
            pen.blue_button(at, over(ui, &Act::Done));
            pen.middle("Done", 16.0, WHITE, [at[0], at[1] + 1.0, at[2], at[3]]);
            pen.hit(at, Act::Done, "Done");
        } else {
            let open = ui.menu == Some(Menu::Plus);
            if open {
                pen.round([4.0, y0 + 4.0, 40.0, 40.0], 5.0, ink(0.1));
            }
            for (x, icon, act, name) in [(24.0, Icon::Plus, Act::Plus, "Add Item"), (w - 63.0, Icon::Gear, Act::Gear, "Edit Expression List"), (w - 25.0, if below { Icon::FoldDown } else { Icon::FoldAway }, Act::FoldAway, "Hide Expression List")] {
                pen.icon(icon, 17.6, x, y0 + 24.0, ink(if over(ui, &act) || open && act == Act::Plus { 0.9 } else { 0.6 }));
                pen.hit([x - 20.0, y0 + 4.0, 40.0, 40.0], act, name);
                pen.tip(name);
            }
        }
        if below && !ui.edit {
            let on = ui.keys() || over(ui, &Act::Keypad);
            if on { pen.round([46.0, y0 + 4.0, 40.0, 40.0], 5.0, ink(0.1)) }
            pen.icon(Icon::Keyboard, 22.0, 66.0, y0 + 24.0, ink(if on { 0.8 } else { 0.6 }));
            pen.hit([46.0, y0 + 4.0, 40.0, 40.0], Act::Keypad, "toggle keypad");
        }
        // the objects that tools made: how many, and whether they are shown
        let made = ui.counted.is_some() as u8;
        if let Some(n) = ui.counted.filter(|_| !ui.edit) {
            let x = 66.0 + below as u8 as f32 * 38.0;
            let on = over(ui, &Act::Objects);
            if ui.objects || on { pen.round([x - 20.0, y0 + 4.0, 40.0, 40.0], 5.0, ink(0.1)) }
            pen.icon(Icon::Objects, 26.0, x, y0 + 20.5, ink(if on { 0.8 } else { 0.6 }));
            let text = n.to_string();
            let wide = pen.width(&text, 11.44) + 8.0;
            pen.round([x + 18.6 - wide - 1.0, y0 + 26.0, wide + 2.0, 18.0], 9.0, grey(238));
            pen.round([x + 18.6 - wide, y0 + 27.0, wide, 16.0], 8.0, grey(148));
            pen.middle(&text, 11.44, WHITE, [x + 18.6 - wide, y0 + 27.0, wide, 16.0]);
            pen.hit([x - 20.0, y0 + 4.0, 40.0, 40.0], Act::Objects, "Token Count");
        }
        if ui.random && !ui.edit {
            let x = if below { 104.0 } else { 66.0 } + made as f32 * 38.0;
            pen.icon(Icon::Shuffle, 17.6, x, y0 + 24.0, ink(if over(ui, &Act::Randomize) { 0.9 } else { 0.6 }));
            pen.hit([x - 20.0, y0 + 4.0, 40.0, 40.0], Act::Randomize, "Randomize");
            pen.tip("Randomize");
        }
        if ui.tones && !ui.edit {
            let x = 66.0 + (below as u8 + made + ui.random as u8) as f32 * 38.0;
            let on = over(ui, &Act::Mute);
            if ui.muted || on { pen.round([x - 20.0, y0 + 4.0, 40.0, 40.0], 5.0, ink(if ui.muted { 0.18 } else { 0.1 })) }
            pen.icon(Icon::Volume, 22.0, x, y0 + 24.0, ink(if on { 0.8 } else { 0.6 }));
            if ui.muted {
                // a bar with a light edge
                pen.icon(Icon::Struck, 22.0, x, y0 + 24.0, grey(238));
                pen.icon(Icon::Strike, 22.0, x, y0 + 24.0, grey(if on { 41 } else { 81 }));
            }
            let name = if ui.muted { "Unmute all" } else { "Mute all" };
            pen.hit([x - 20.0, y0 + 4.0, 40.0, 40.0], Act::Mute, name);
            pen.tip(name);
        }
        let (undo, redo) = doc.can();
        let middle = if ui.edit { 106.0 + (w - 184.0) / 2.0 } else { let more = (below as u8 + ui.random as u8 + ui.tones as u8) as f32 * 19.0 + made as f32 * 21.5; 47.0 + (w - 129.0) / 2.0 + more };
        for (x, icon, act, name, can) in [(middle - 19.0, Icon::Undo, Act::Undo, "Undo", undo), (middle + 19.0, Icon::Redo, Act::Redo, "Redo", redo)] {
            pen.icon(icon, 21.12, x, y0 + 22.2, ink(if !can { 0.18 } else if over(ui, &act) { 0.9 } else { 0.6 }));
            pen.hit([x - 20.0, y0 + 4.0, 40.0, 40.0], act, name);
            if can { pen.tip(name) } else { pen.hits.last_mut().unwrap().cursor = Cursor::Plain }
        }
        let hits = pen.draw(s, out);
        self.hits.extend(hits);
    }

    /// menus, words below the mouse, the message at the foot
    fn float(&mut self, g: &mut Graph, doc: &Doc, out: &mut Vec<Vertex>) {
        let s = self.s;
        let window = [self.window.0 as f32 / s, self.window.1 as f32 / s];
        let mut room = [0.0; 2];
        let anchor = match &self.ui.menu {
            Some(Menu::Style(id, c)) => doc.find(id).and_then(|i| {
                let act = Act::Icon(id.clone(), *c);
                let _ = i;
                self.hits.iter().find(|h| h.act == act).map(|h| [h.at[0] + 14.5, h.at[1] + 14.5])
            }),
            Some(Menu::Modes(id)) => self.hits.iter().find(|h| h.act == Act::Play(id.clone())).map(|h| [h.at[0] + 14.5, h.at[1] + 14.5]),
            Some(Menu::Numbers(id, which)) => self.hits.iter().find(|h| h.act == Act::Numbers(id.clone(), *which)).map(|h| [h.at[0] + if *which < 2 { 8.0 } else { h.at[2] - 10.0 }, h.at[1] + h.at[3]]),
            Some(Menu::Fitting(id, which)) => {
                let act = if *which == 3 { Act::Icon(id.clone(), crate::below::FITTED) } else { Act::Fitting(id.clone(), *which) };
                self.hits.iter().find(|h| h.act == act).map(|h| [h.at[0], h.at[1], h.at[2], h.at[3]]).map(|r| { room = [r[2], r[3]]; [r[0], r[1]] })
            }
            Some(Menu::Plus) => self.hits.iter().find(|h| h.act == Act::Plus).map(|h| [h.at[0], h.at[1]]),
            _ => Some([0.0, 0.0]),
        };
        // a sign that is moved out of sight takes its menu with it
        if anchor.is_none() && matches!(self.ui.menu, Some(Menu::Style(..) | Menu::Modes(_))) {
            (self.ui.menu, self.ui.stop) = (None, None);
        }
        self.over = self.hits.len();
        let mut pen = Pen::new(&mut self.glyphs);
        if let (Some(menu), Some(at)) = (self.ui.menu.clone(), anchor) {
            match menu {
                Menu::Fitting(id, which) => crate::below::fitting(&mut pen, &self.ui, g, doc, &id, which, [at[0], at[1], room[0], room[1]], window),
                menu => crate::menus::menu(&mut pen, &mut self.ui, g, doc, menu, at, window),
            }
            // what the keys work
            if let Some(h) = self.ui.stop.as_ref().filter(|s| s.1).and_then(|s| pen.hits.iter().find(|h| h.name == s.0 || &*s.0 == FIRST && h.act != Act::Nothing)).cloned() {
                let ([x, y, w, h], act) = (h.at, h.act);
                let path = match &act { Act::Put(_, p, _) => *p, _ => "" };
                let last = path.rsplit('/').next().unwrap_or("");
                match last {
                    "pointOutline" | "suppressTextOutline" | "foreground" | "draggable" => pen.rim([x - 4.0, y - 4.0, 25.6, 25.6], [7.0; 4], 2.0, BLUE),
                    "lines" | "points" | "hidden" | "fill" | "showLabel" | "enabled" => pen.rim([x - 5.0, y - 5.0, w + 10.0, h + 10.0], [0.0; 4], 2.0, BLUE),
                    "dragMode" if w == 40.0 => pen.rim([x - 5.0, y - 5.0, w + 10.0, h + 10.0], [0.0; 4], 2.0, BLUE),
                    "labelOrientation" => pen.ring(x + 13.0, y + 13.0, 14.0, 1.0, BLACK),
                    "opacity" | "dragMode" => pen.ring(x + 14.5, y + 14.5, 15.5, 1.0, BLACK),
                    "colorLatex" => pen.rim([x - 2.0, y - 2.0, w + 4.0, h + 4.0], [0.0; 4], 2.0, faint(BLUE, 0.5)),
                    _ if matches!(act, Act::PutAll(..)) => pen.rim([x - 2.0, y - 2.0, w + 4.0, h + 4.0], [0.0; 4], 2.0, faint(BLUE, 0.5)),
                    _ => pen.rim([x - 1.0, y - 1.0, w + 2.0, h + 2.0], [4.0; 4], 2.0, BLACK),
                }
            }
        }
        if let Some((text, at, below)) = self.ui.tip.clone() {
            crate::menus::tip(&mut pen, &text, at, below, window);
        }
        if let Some((text, _)) = self.ui.toast.clone() {
            crate::menus::toast(&mut pen, &text, if self.side.left > 0 { self.side.left as f32 / s } else { 0.0 }, window);
        }
        let hits = pen.draw(s, out);
        self.hits.extend(hits);
    }
}

pub fn ticker(doc: &Doc) -> bool {
    let t = &doc.head["expressions"]["ticker"];
    t["open"] == true || t["handlerLatex"].as_str().is_some_and(|l| !l.is_empty())
}

/// names as they are read, in a message
pub fn readable(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("_{") {
        let Some(end) = rest[at..].find('}').map(|e| e + at) else { break };
        // the letter before it, or a Greek one
        let from = rest[..at].rfind(|c: char| !c.is_ascii_alphabetic()).map_or(0, |p| p + rest[p..].chars().next().unwrap().len_utf8());
        let from = if from > 0 && rest[..from].ends_with('\\') { from - 1 } else { rest[..at].char_indices().next_back().map_or(at, |c| c.0) };
        out += &rest[..from];
        out += &maths::plain(&maths::read(&rest[from..=end]));
        rest = &rest[end + 1..];
    }
    out + rest
}

/// a formula as the search sees it
fn plain(t: &str) -> String {
    t.replace("\\operatorname", "").replace("\\left", "").replace("\\right", "").chars().filter(|c| !matches!(c, '\\' | '{' | '}' | ' ')).collect()
}

/// how high a row may be, before it was set
/// the way of CSS's "ease": how far after such a part of the time
pub fn ease(t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return t.clamp(0.0, 1.0);
    }
    let at = |a: f32, b: f32, u: f32| 3.0 * (1.0 - u) * (1.0 - u) * u * a + 3.0 * (1.0 - u) * u * u * b + u * u * u;
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..20 {
        let m = (low + high) / 2.0;
        if at(0.25, 0.25, m) < t { low = m } else { high = m }
    }
    at(0.1, 1.0, low)
}
fn guess(e: &Json) -> f32 {
    match e["type"].as_str().unwrap_or("") {
        "folder" => 49.0,
        "image" => 143.95,
        "table" => 118.0 + 34.0 * e["columns"][0]["values"].as_array().map_or(0, |v| v.len()) as f32,
        "text" => 31.0 + 18.0 * e["text"].as_str().unwrap_or("").lines().map(|l| (l.chars().count() as f32 / 40.0).ceil().max(1.0)).sum::<f32>().max(1.0),
        _ => 62.0,
    }
}
