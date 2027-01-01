//! What the list and the menus are written with: places in pixels of the graph from the upper left, sizes and colours as measured in Desmos.
use crate::boxes;
use crate::field::{Field, Laid};
use crate::glyphs::{Face, Glyphs, Icon, Ink, Mark};
use crate::maths;
use crate::scene::Vertex;
use serde_json::Value as Json;
use std::rc::Rc;

pub type Color = [f32; 4];
pub type Id = Rc<str>;
/// x, y, width, height
pub type Rect = [f32; 4];

pub const fn grey(v: u8) -> Color {
    let v = v as f32 / 255.0;
    [v, v, v, 1.0]
}
/// black, so strong
pub const fn ink(a: f32) -> Color {
    [0.0, 0.0, 0.0, a]
}
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
}
pub fn faint(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], c[3] * a]
}
pub const WHITE: Color = grey(255);
pub const BLACK: Color = ink(1.0);
pub const BLUE: Color = rgb(47, 114, 220);
pub const EDGE: Color = [206.0 / 255.0, 206.0 / 255.0, 206.0 / 255.0, 0.8];

/// something that can be typed into: a value in the JSON of an item ("" for the graph itself), at a path like "slider/min"
#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub id: Id,
    pub path: Rc<str>,
}
impl Place {
    pub fn new(id: &str, path: &str) -> Place {
        Place { id: id.into(), path: path.into() }
    }
    /// names that are written upright only here
    pub fn words(&self) -> Vec<String> {
        match &*self.path { "expressions/ticker/handlerLatex" => vec!["dt".into()], "clickableInfo/latex" => vec!["index".into()], _ => vec![] }
    }
    /// text as it is, not a formula
    pub fn plain(&self) -> bool {
        matches!(&*self.path, "text" | "title" | "name" | "label" | "description" | "clickableInfo/description" | "graph/xAxisLabel" | "graph/yAxisLabel" | "randomSeed")
    }
}

/// what a press does
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// it is taken, nothing more
    Nothing,
    /// the handle of a matrix that is typed into, and how many rows and columns it has
    Matrix(Place, usize, usize),
    /// the triangle of an item in error
    Warning(Id),
    /// the same of a cell or column, and what is wrong with it
    Wrong(Id, Rc<str>),
    /// a picture that couldn't be had is asked for again
    Retry(Id),
    /// the drawing of a test becomes items
    Diagram(Id),
    Plus,
    Undo,
    Redo,
    Gear,
    Done,
    DeleteAll,
    /// other random numbers
    Randomize,
    /// all tones, or none
    Mute,
    /// the button of a narrow window for the keypad
    Keypad,
    FoldAway,
    BringBack,
    /// a new item of this kind, from the menu
    New(&'static str),
    /// the empty row behind the last
    After,
    /// the space of an item
    Row(Id),
    /// the gutter: pulled, it takes the item to another place
    Grip(Id),
    /// the coloured sign: a press hides or shows, a long one opens the menu. The number is the column of a table
    Icon(Id, usize),
    Caret(Id),
    Delete(Id),
    Duplicate(Id),
    MakeTable(Id),
    Picture(Id),
    /// a field, its words' upper left corner (in the pixels its hit is in) and the size they are written in
    Field(Place, [f32; 2], f32),
    /// a slider's track from left to right
    Track(Id, f32, f32),
    Knob(Id, f32, f32),
    Play(Id),
    Modes(Id),
    Faster(Id, bool),
    /// the limits are shown, to be typed
    Limits(Id),
    AddSlider(Id, Option<Rc<str>>),
    Run(Id),
    Link(Rc<str>),
    /// a value of an item, or of the graph (""), becomes this one; null: it is taken away
    Put(Id, &'static str, Json),
    /// several at once
    PutAll(Id, Vec<(&'static str, Json)>),
    ZoomFit(Id),
    Regression(Id),
    /// a picture that can be moved, or no longer
    Draggable(Id),
    PlotResiduals(Id),
    /// the paper shows what is left over
    FitResiduals(Id),
    /// a formula goes into the list below the item; "@" is the item's name, which it gets if it has none
    Export(Id, Rc<str>),
    /// this point becomes the last item, in the color of the chosen curve
    Point(Rc<str>),
    /// the exact numbers behind a small button (`Graph::numbers`)
    Numbers(Id, u8),
    /// the menu of an item, at what a click does
    Edit(Id),
    Column(Id, usize),
    /// the lists and options of a table's regression: 0 the models, 1 the columns, 2 the options
    Fitting(Id, u8),
    /// what a table fitted goes into the list: with its numbers, or as a regression of one's own
    Fitted(Id, bool),
    MoreValues(Id),
    Zoom(bool),
    Home,
    Wrench,
    More,
    Large(bool),
    Contrast,
    /// of the 3D calculator: the box as it was at first, or seen from above (true); the limits of each side for itself
    Turn(bool),
    Sides,
    /// the objects that the tools of Desmos Geometry made are shown above the list, or not
    Objects,
    /// all sides of its box as long as that of x (true), or (0,0,0) in its middle
    Box(bool),
    TickerPlay,
    TickerGone,
    CloseMenu,
    /// the answers to "save the changes?"
    Save,
    Drop,
    Stay,
    Scroll,
    Edge,
    Found(Id),
    CloseSearch,
    Keys,
    /// the word "index" goes into what a click does
    Index(Id),
    /// another picture for a state of this one: "hoveredImage"
    State(Id, &'static str),
}

impl Act {
    /// the item it belongs to
    pub fn item(&self) -> Option<&Id> {
        use Act::*;
        match self {
            Warning(i) | Wrong(i, _) | Diagram(i) | Row(i) | Grip(i) | Icon(i, _) | Caret(i) | Delete(i) | Duplicate(i) | MakeTable(i) | Picture(i) | Track(i, ..) | Knob(i, ..) | Play(i) | Modes(i) | Faster(i, _) | Limits(i) | AddSlider(i, _) | Run(i) | Put(i, ..)
            | PutAll(i, _) | ZoomFit(i) | Regression(i) | Draggable(i) | PlotResiduals(i) | FitResiduals(i) | Export(i, _) | Numbers(i, _) | Edit(i) | Fitting(i, _) | Fitted(i, _) | Column(i, _) | MoreValues(i) | Found(i) | Index(i) | State(i, _) => Some(i),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cursor {
    Plain,
    /// can be clicked
    Hand,
    /// can be dragged, is being dragged
    Grab,
    Grabbing,
    Text,
    Edge,
    Move,
    /// the paper is stretched upwards, both ways
    Up,
    Both,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Hit {
    pub at: Rect,
    pub act: Act,
    /// what a reader of the screen says, the same as in Desmos
    pub name: Rc<str>,
    pub cursor: Cursor,
    /// shown when the mouse rests here
    pub tip: &'static str,
    /// of buttons of which one is chosen: how many they are, how many stand in a line, and whether it is this one
    pub one: Option<(usize, usize, bool)>,
}
impl Hit {
    pub fn has(&self, x: f32, y: f32) -> bool {
        let [a, b, w, h] = self.at;
        x >= a && x < a + w && y >= b && y < b + h
    }
}

/// marks and hits being written
pub struct Pen<'a> {
    pub g: &'a mut Glyphs,
    pub marks: Vec<Mark>,
    pub hits: Vec<Hit>,
    /// from this mark on only what lies in the frame is seen (None: all of it)
    pub frames: Vec<(usize, Option<Rect>)>,
}

/// how high a line of plain letters is where nothing else is said: as high as the letters, in whole pixels of the screen
pub fn lines(size: f32) -> f32 {
    let s = maths::SCREEN.get();
    [0.90527, 0.21191, 0.03271].map(|k: f32| (k * size * s).round()).iter().sum::<f32>() / s
}

/// how much higher than its foot the middle of a sign is
pub fn half_sign(size: f32) -> f32 {
    let s = maths::SCREEN.get();
    ((0.9375 * size * s).round() - (0.0625 * size * s).round()) / 2.0 / s
}

/// where the foot of plain letters stands in a line so high
pub fn foot(high: f32, size: f32) -> f32 {
    // as a browser does it: how far letters go up and down is whole pixels of the screen, and so is the room above
    let s = maths::SCREEN.get();
    let (up, down) = ((0.9053 * size * s).round(), (0.2119 * size * s).round());
    (((high * s - up - down) / 2.0).floor() + up) / s
}

impl<'a> Pen<'a> {
    pub fn new(g: &'a mut Glyphs) -> Pen<'a> {
        Pen { g, marks: vec![], hits: vec![], frames: vec![] }
    }
    pub fn frame(&mut self, at: Option<Rect>) {
        self.frames.push((self.marks.len(), at));
    }
    /// as triangles; `s`: pixels of the screen for one of ours
    pub fn draw(self, s: f32, out: &mut Vec<Vertex>) -> Vec<Hit> {
        self.draw_at(s, 0.0, out)
    }
    /// the same, so many pixels of the screen lower
    pub fn draw_at(self, s: f32, lower: f32, out: &mut Vec<Vertex>) -> Vec<Hit> {
        let mut from = 0;
        let mut frame: Option<Rect> = None;
        for (to, next) in self.frames.iter().copied().chain([(self.marks.len(), None)]) {
            let start = out.len();
            self.g.put(&self.marks[from..to], s, 0.0, lower, out);
            if let Some([x, y, w, h]) = frame {
                boxes::clip(out, start, [x * s, y * s + lower, (x + w) * s, (y + h) * s + lower].map(f32::round));
            }
            (from, frame) = (to, next);
        }
        self.hits
    }

    pub fn mark(&mut self, x: f32, y: f32, ink: Ink, color: Color) {
        self.marks.push(Mark { x, y, ink, color });
    }
    pub fn rect(&mut self, [x, y, w, h]: Rect, color: Color) {
        self.mark(x, y, Ink::Box { w, h }, color);
    }
    pub fn round(&mut self, [x, y, w, h]: Rect, r: f32, color: Color) {
        self.mark(x, y, Ink::Round { w, h, r: [r; 4], line: 0.0 }, color);
    }
    pub fn corners(&mut self, [x, y, w, h]: Rect, r: [f32; 4], color: Color) {
        self.mark(x, y, Ink::Round { w, h, r, line: 0.0 }, color);
    }
    pub fn rim(&mut self, [x, y, w, h]: Rect, r: [f32; 4], line: f32, color: Color) {
        self.mark(x, y, Ink::Round { w, h, r, line }, color);
    }
    pub fn shadow(&mut self, [x, y, w, h]: Rect, r: f32, blur: f32, color: Color) {
        self.mark(x, y, Ink::Shadow { w, h, r, blur }, color);
    }
    /// one colour going over into another from above to below
    pub fn fade(&mut self, [x, y, w, h]: Rect, from: Color, to: Color, steps: usize) {
        for k in 0..steps {
            let t = (k as f32 + 0.5) / steps as f32;
            let c = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t);
            self.rect([x, y + h * k as f32 / steps as f32, w, h / steps as f32], c);
        }
    }
    /// the same from left to right
    pub fn fade_across(&mut self, [x, y, w, h]: Rect, from: Color, to: Color, steps: usize) {
        for k in 0..steps {
            let t = (k as f32 + 0.5) / steps as f32;
            let c = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t);
            self.rect([x + w * k as f32 / steps as f32, y, w / steps as f32, h], c);
        }
    }
    /// the middle of the sign
    pub fn icon(&mut self, icon: Icon, size: f32, x: f32, y: f32, color: Color) {
        self.mark(x, y, Ink::Sign { icon, size }, color);
    }
    /// a filled circle
    pub fn turned(&mut self, icon: Icon, size: f32, x: f32, y: f32, by: f32, color: Color) {
        self.mark(x, y, Ink::Turned { icon, size, by: by.rem_euclid(360.0) as u16 }, color);
    }
    pub fn disc(&mut self, x: f32, y: f32, r: f32, color: Color) {
        self.round([x - r, y - r, 2.0 * r, 2.0 * r], r, color);
    }
    /// the shadow inside the edge of a round picture
    pub fn dent(&mut self, x: f32, y: f32) {
        for (k, dark) in [0.297, 0.174, 0.081, 0.031].into_iter().enumerate() {
            self.ring(x, y, 14.5 - k as f32, 1.0, ink(dark));
        }
    }
    pub fn ring(&mut self, x: f32, y: f32, r: f32, line: f32, color: Color) {
        self.rim([x - r, y - r, 2.0 * r, 2.0 * r], [r; 4], line, color);
    }
    /// plain letters with their foot at y; where they end
    pub fn text(&mut self, face: Face, text: &str, size: f32, color: Color, mut x: f32, y: f32) -> f32 {
        for c in text.chars() {
            self.mark(x, y, Ink::Letter { face, c, size, tall: 1.0 }, color);
            x += self.g.wide(face, c, size);
        }
        x
    }
    /// letters in a line whose top and height are given
    pub fn line(&mut self, text: &str, size: f32, color: Color, x: f32, top: f32, high: f32) -> f32 {
        self.text(Face::Plain, text, size, color, x, top + foot(high, size))
    }
    pub fn middle(&mut self, text: &str, size: f32, color: Color, [x, y, w, h]: Rect) {
        let wide = self.width(text, size);
        self.line(text, size, color, x + (w - wide) / 2.0, y, h);
    }
    pub fn width(&mut self, text: &str, size: f32) -> f32 {
        self.g.width(Face::Plain, text, size)
    }
    /// A formula nobody types into, in so much room. Long ones are kept: the ticker's action can take 14 ms to set, and the head of the list is drawn at every change.
    pub fn still(&mut self, latex: &str, size: f32, color: Color, room: f32) -> Rc<maths::Set> {
        self.still_with(latex, size, color, room, &[])
    }
    /// `words`: names besides Desmos's own
    pub fn still_with(&mut self, latex: &str, size: f32, color: Color, room: f32, words: &[String]) -> Rc<maths::Set> {
        let field = || { let mut f = Field::new(latex); f.words(words); f };
        if latex.len() < 200 {
            return Rc::new(field().lay(self.g, size, color, room, false).set);
        }
        let key = (words.join(" ") + "\n" + latex, [size, room, color[0], color[1], color[2], color[3]].map(f32::to_bits));
        if let Some(set) = self.g.sets.get(&key) {
            return set.clone();
        }
        let mut set = field().lay(self.g, size, color, room, false).set;
        // what is far behind the end is never seen
        set.marks.retain(|m| m.x < room + 2.0 * size);
        let set = Rc::new(set);
        if self.g.sets.len() >= 100 {
            self.g.sets.clear();
        }
        self.g.sets.insert(key, set.clone());
        set
    }
    /// a formula on one line with its upper left corner there, as wide as it is
    pub fn maths(&mut self, latex: &str, size: f32, color: Color, x: f32, y: f32) -> Laid {
        let l = Field::new(latex).lay(self.g, size, color, f32::MAX, false);
        self.put(&l.set, x, y);
        l
    }
    /// a point in a box of values: commas stand a little freer there; how wide it is, and its marks
    pub fn tuple(&mut self, latex: &str, size: f32, color: Color) -> maths::Set {
        let mut l = Field::new(latex).lay(self.g, size, color, f32::MAX, false).set;
        let commas: Vec<f32> = l.marks.iter().filter(|m| matches!(m.ink, Ink::Letter { c: ',', .. })).map(|m| m.x).collect();
        for m in &mut l.marks {
            m.x += commas.iter().filter(|c| **c <= m.x).count() as f32 * 0.1 * size;
        }
        l.end += commas.len() as f32 * 0.1 * size;
        l
    }
    /// how far below its top its line is
    pub fn foot(&mut self, latex: &str, size: f32) -> f32 {
        Field::new(latex).lay(self.g, size, BLACK, f32::MAX, false).set.foot
    }
    /// the ends of a slider: a formula with its digits in the letters of the window
    pub fn limit(&mut self, latex: &str, size: f32, color: Color) -> maths::Set {
        maths::PLAIN.set(true);
        let l = Field::new(latex).lay(self.g, size, color, f32::MAX, false).set;
        maths::PLAIN.set(false);
        l
    }
    /// how high a formula will be, and how far below its top it stands
    pub fn stands(&mut self, latex: &str, size: f32) -> (f32, f32) {
        let set = Field::new(latex).lay(self.g, size, BLACK, f32::MAX, false).set;
        (set.height, set.foot)
    }
    /// how wide and high a formula will be
    pub fn measure(&mut self, latex: &str, size: f32) -> (f32, f32) {
        let set = self.still(latex, size, BLACK, f32::MAX);
        (set.end, set.height)
    }
    pub fn put(&mut self, set: &maths::Set, x: f32, y: f32) {
        self.marks.extend(set.marks.iter().map(|m| Mark { x: m.x + x, y: m.y + y, ..*m }));
    }

    pub fn hit(&mut self, at: Rect, act: Act, name: impl Into<Rc<str>>) {
        let cursor = match act {
            Act::Field(..) => Cursor::Text,
            Act::Nothing | Act::Warning(_) | Act::Wrong(..) | Act::Row(_) | Act::After | Act::Scroll => Cursor::Plain,
            Act::Edge => Cursor::Edge,
            Act::Matrix(..) => Cursor::Move,
            _ => Cursor::Hand,
        };
        self.hits.push(Hit { at, act, name: name.into(), cursor, tip: "", one: None });
    }
    pub fn one_of(&mut self, all: usize, line: usize, chosen: bool) {
        if let Some(h) = self.hits.last_mut() { h.one = Some((all, line, chosen)) }
    }
    pub fn tip(&mut self, tip: &'static str) {
        if let Some(h) = self.hits.last_mut() {
            h.tip = tip;
        }
    }

    // ---------------------------------------------------------------- pieces that come back

    /// a grey button with a light edge, as "a", "b" beside "add slider"
    pub fn button(&mut self, at: Rect, hover: bool) {
        let [x, y, w, h] = at;
        self.round(at, 3.0, grey(if hover { 228 } else { 242 }));
        let (a, b) = if hover { (grey(235), grey(224)) } else { (grey(246), rgb(239, 242, 243)) };
        self.fade([x + 1.0, y + 2.0, w - 2.0, h - 4.0], a, b, 8);
        self.rim(at, [3.0; 4], 1.0, EDGE);
    }
    pub fn blue_button(&mut self, at: Rect, hover: bool) {
        self.round(at, 3.0, if hover { rgb(36, 90, 176) } else { BLUE });
    }
    /// the switch at the right of a menu's title: 40 x 24
    pub fn switch(&mut self, x: f32, y: f32, on: bool, over: bool) {
        self.round([x + 5.0, y + 7.0, 30.0, 10.0], 5.0, grey(221));
        let knob = x + if on { 17.0 } else { 5.0 };
        self.shadow([knob, y + 5.0, 18.0, 18.0], 9.0, 2.0, ink(0.2));
        self.shadow([knob, y + 3.0, 18.0, 18.0], 9.0, 3.0, ink(0.2));
        self.disc(knob + 9.0, y + 12.0, 9.0, grey(match (on, over) { (true, false) => 102, (true, true) => 85, (false, false) => 245, _ => 238 }));
    }
    /// a box to tick, so wide
    pub fn check(&mut self, x: f32, y: f32, w: f32, on: bool) {
        self.rim([x, y, w, w], [3.0; 4], 1.0, grey(187));
        if on {
            self.icon(crate::glyphs::Icon::Check, w * 1.046, x + w * 0.105 + w * 0.523 + 0.9, y - w * 0.157 + w * 0.523 + 0.9, BLUE);
        }
    }
    /// the box a menu lies in, with its arrow pointing left at `arrow` (below its top), or up at `arrow` (from its left)
    pub fn popover(&mut self, at: Rect, arrow: Option<(bool, f32)>) {
        let [x, y, w, h] = at;
        self.shadow([x, y + 5.0, w, h], 6.0, 10.0, ink(0.2));
        self.round(at, 6.0, WHITE);
        self.rim(at, [6.0; 4], 1.0, grey(187));
        match arrow {
            Some((true, t)) => {
                for k in 0..8 {
                    let k = k as f32;
                    self.rect([x - k - 0.0, y + t - 8.0 + k, 1.0, 16.0 - 2.0 * k], WHITE);
                    self.rect([x - k - 1.0, y + t - 8.0 + k, 1.0, 1.0], grey(187));
                    self.rect([x - k - 1.0, y + t + 7.0 - k, 1.0, 1.0], grey(187));
                }
            }
            Some((false, t)) => {
                for k in 0..8 {
                    let k = k as f32;
                    self.rect([x + t - 8.0 + k, y - k, 16.0 - 2.0 * k, 1.0], WHITE);
                    self.rect([x + t - 8.0 + k, y - k - 1.0, 1.0, 1.0], grey(187));
                    self.rect([x + t + 7.0 - k, y - k - 1.0, 1.0, 1.0], grey(187));
                }
            }
            None => {}
        }
        self.hit(at, Act::Nothing, "");
    }
}
