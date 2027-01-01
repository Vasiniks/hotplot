//! One item of the list, written as Desmos writes it. y = 0 is the line above it, its own space begins at 1.
use crate::curves::Shape;
use crate::doc::Doc;
use crate::edit::Line;
use crate::glyphs::{Face, Icon, Ink};
use crate::graph::{Graph, Kind};
use crate::maths;
use crate::panel::{Edit, Focus, Ui};
use crate::parse::{Ast, Fun};
use crate::pen::*;
use crate::scene::color_of;
use crate::value::{Thing, Ty, Val};
use serde_json::{json, Value as Json};

/// formulas are written in this size, what they are worth in the second, limits and labels in the third
pub const MATHS: f32 = 20.24;
const VALUE: f32 = 17.48;
pub const SMALL: f32 = 15.2;
/// the line below a field with a mistake in it
pub const WRONG: Color = rgb(225, 88, 85);
/// how wide the edge with the number and the sign is
pub const GUTTER: f32 = 38.0;
/// how much further in the items of a folder stand
const INDENT: f32 = 20.0;

pub struct Row<'a, 'g> {
    pub pen: Pen<'g>,
    pub g: &'a mut Graph,
    pub doc: &'a Doc,
    pub ui: &'a mut Ui,
    pub i: usize,
    pub id: Id,
    /// as wide as the list
    pub w: f32,
    /// the definitions it shows (false: only whether they are in error)
    pub used: Vec<(u32, bool)>,
    /// it has a button that makes the paper fit what it draws
    pub zoom: bool,
    /// how high the row has become, for what stands at its right while the list is edited
    pub high: f32,
}

/// what stands in the gutter
enum Mark {
    Nothing,
    Warning,
    Color(Color, Icon, f32),
    Hidden,
    Tone,
    Slider,
    Action,
    Fraction(bool),
}

/// a sign without a colour: the mouse on it makes it darker
fn gutter_ink(sel: bool, over: bool) -> Color {
    if sel { faint(WHITE, if over { 1.0 } else { 0.9 }) } else { ink(if over { 0.7 } else { 0.5 }) }
}
impl Row<'_, '_> {
    pub fn json(&self) -> &Json {
        &self.doc.list[self.i]
    }
    fn text(&self, k: &str) -> String {
        self.json()[k].as_str().unwrap_or("").to_string()
    }
    pub fn chosen(&self) -> bool {
        self.ui.chosen.as_ref() == Some(&self.id)
    }
    fn hover(&self, act: &Act) -> bool {
        self.ui.hover.as_ref() == Some(act)
    }
    fn kind(&self) -> &'static str {
        match self.doc.kind(self.i) {
            "folder" => "Folder",
            "text" => "Note",
            "table" => "Table",
            "image" => "Image",
            "simulation" => "Simulation",
            _ => "Expression",
        }
    }
    fn named(&self, what: &str) -> String {
        format!("{what}: {} {}", self.kind(), self.number())
    }
    fn number(&self) -> usize {
        crate::tokens::number(self.doc, self.i)
    }
    fn place(&self, path: &str) -> Place {
        Place { id: self.id.clone(), path: path.into() }
    }

    /// writes it; how high it is
    pub fn write(&mut self) -> f32 {
        if self.g.names.geometry {
            if self.doc.id(self.i) == crate::scene::objects::FOLDER {
                return crate::tokens::pane(&mut self.pen, self.g, self.doc, self.w, &mut self.used);
            }
            let texts = [&self.json()["latex"], &self.json()["clickableInfo"]["latex"]].map(|t| t.as_str().unwrap_or("").to_string());
            for t in &texts { crate::tokens::learn(self.g, t, &mut self.used) }
        }
        let inside = self.doc.folder(self.i).is_some();
        let x = if inside { INDENT } else { 0.0 };
        // what is behind comes first: room is left for it
        let behind = self.pen.marks.len();
        let (h, mark) = match self.doc.kind(self.i) {
            "folder" => (self.folder(), Mark::Nothing),
            "text" => (self.note(x), Mark::Nothing),
            "table" => (self.table(x), Mark::Nothing),
            "image" => (self.image(x), Mark::Nothing),
            _ => self.formula(x),
        };
        let front = self.pen.marks.split_off(behind);
        let frames: Vec<_> = self.pen.frames.drain(..).collect();
        self.gutter(h, mark, inside);
        let by = self.pen.marks.len();
        self.pen.marks.extend(front);
        // first the frames of what stands behind (none), then those of the text
        self.pen.frames.extend(frames.into_iter().map(|(k, f)| (k - behind + by, f)));
        self.pen.frame(None);
        self.high = h - 1.0;
        self.corner();
        if self.chosen() {
            let w = self.w;
            let out = self.out();
            for at in [[0.0, -out, w - 1.0, maths::line(2.0)], [w - 2.0, 0.0, 1.0, h]] {
                self.pen.rect(at, BLUE);
            }
        }
        h
    }

    // ---------------------------------------------------------------- the edge

    /// How much more than usual the line above a row takes: none without a zoom. (In the row that is
    /// chosen it is two pixels wide, and what stands there begins one higher in it.)
    pub fn out(&self) -> f32 {
        if self.chosen() { maths::line(2.0) - 2.0 } else { maths::thin() - 1.0 }
    }

    fn gutter(&mut self, h: f32, mark: Mark, inside: bool) {
        let (sel, w, id) = (self.chosen(), self.w, self.id.clone());
        // (the line above is outside of what stands in the row: with a zoom it is a little more or less than a pixel wide)
        let out = self.out();
        self.pen.rect([0.0, -out, w, h + 2.0 * out], WHITE);
        self.pen.rect([0.0, 1.0, GUTTER, h - 1.0], if sel { BLUE } else { grey(238) });
        if !sel {
            self.pen.rect([GUTTER - 1.0, 1.0, 1.0, h - 1.0], ink(0.06));
        }
        self.pen.rect([0.0, -out, w - 1.0, 1.0], EDGE);
        if self.doc.kind(self.i) == "folder" && self.json()["collapsed"] != true && self.doc.end_of(self.i) > self.i + 1 {
            self.pen.rect([56.0, 34.0, 1.0, h - 39.0], grey(206));
        } else if inside {
            self.pen.rect([56.0, 6.0, 1.0, h - 11.0], grey(206));
        }
        let number = self.number().to_string();
        self.pen.text(Face::Plain, &number, 10.4, if sel { WHITE } else { ink(0.65) }, 2.0, 2.0 + foot(11.0, 10.4));
        // hits that were set for the row's own things lie over these
        let own = std::mem::take(&mut self.pen.hits);
        let name = format!("{} {}", self.kind(), self.number());
        self.pen.hit([GUTTER, 0.0, w - GUTTER, h], Act::Row(id.clone()), name);
        self.pen.hit([0.0, 0.0, GUTTER, h], Act::Grip(id.clone()), "");
        self.pen.hits.last_mut().unwrap().cursor = Cursor::Grab;
        let (x, y) = (18.5, 29.0);
        let hot = [x - 14.5, y - 14.5, 29.0, 29.0];
        let hidden = self.json()["hidden"] == true;
        let tone = matches!(mark, Mark::Tone) || hidden && matches!(self.ty(), Some(Ty::Thing(Thing::Tone) | Ty::Things(Thing::Tone)));
        let show = self.named(if self.ui.edit { "Show Options" } else if tone { if hidden { "Unmute" } else { "Mute" } } else if hidden { "Show" } else { "Hide" });
        let over = self.hover(&Act::Icon(id.clone(), 0));
        match self.doc.kind(self.i) {
            "folder" => {
                if hidden {
                    self.hidden(x, y);
                } else {
                    self.outline(x, y, over, sel);
                    self.pen.icon(Icon::Folder, 11.44, x, y - 0.5, gutter_ink(sel, over));
                }
                self.pen.hit(hot, Act::Icon(id.clone(), 0), show);
            }
            "text" => self.pen.icon(Icon::Quote, 14.56, 18.78, h / 2.0 + 0.78, faint(if sel { WHITE } else { ink(0.65) }, if sel { 0.6 } else { 0.25 })),
            "image" if self.ui.failed.contains(self.json()["image_url"].as_str().unwrap_or("")) => {}
            "image" => {
                if hidden {
                    self.hidden(x, y);
                } else {
                    self.pen.disc(x, y, 14.5, WHITE);
                    if let Some(&which) = self.ui.thumbs.get(self.json()["image_url"].as_str().unwrap_or("")) {
                        self.pen.mark(x, y, Ink::Thumb { which, size: 29.0 }, WHITE);
                    }
                    self.pen.dent(x, y);
                }
                self.pen.hit(hot, Act::Icon(id.clone(), 0), show);
            }
            "table" => {
                let c = if sel { WHITE } else { ink(0.6) };
                if self.json()["regression"].is_null() {
                    self.pen.icon(Icon::Points, 20.0, 18.5, 26.0, if sel { faint(WHITE, 0.75) } else { ink(0.49) });
                    self.pen.turned(Icon::Slash, 22.5, 18.5, 25.0, 20.0, c);
                    self.pen.hit([4.0, 12.0, 29.0, 28.0], Act::Regression(id.clone()), "Add Regression");
                    self.pen.tip("Add Regression");
                }
                self.pen.icon(Icon::ZoomIn, 20.0, 18.5, h - 21.0, if sel { faint(WHITE, 0.75) } else { ink(0.49) });
                self.pen.hit([4.0, h - 35.0, 29.0, 28.0], Act::ZoomFit(id.clone()), "Zoom Fit");
                self.pen.tip("Zoom Fit");
            }
            _ => match mark {
                Mark::Nothing => {}
                Mark::Warning => {
                    self.pen.icon(Icon::Warning, 22.0, 18.48, 25.5, if sel { WHITE } else { rgb(230, 107, 60) });
                    self.pen.hit(hot, Act::Warning(id.clone()), "Error");
                }
                Mark::Hidden => {
                    self.hidden(x, y);
                    self.pen.hit(hot, Act::Icon(id.clone(), 0), show);
                }
                Mark::Color(c, sign, size) => {
                    self.colored(x, y, c, if self.ui.edit { None } else { Some((sign, size)) }, over);
                    self.pen.hit(hot, Act::Icon(id.clone(), 0), show);
                }
                Mark::Tone => {
                    let c = if sel { faint(WHITE, if self.ui.muted { 0.5 } else { 0.9 }) } else { ink(if self.ui.muted { 0.3 } else if over { 0.8 } else { 0.5 }) };
                    self.pen.ring(x, y, 14.5, 2.0, c);
                    self.pen.icon(Icon::Wave, 18.72, x, y, c);
                    self.pen.hit(hot, Act::Icon(id.clone(), 0), show);
                }
                Mark::Slider => {
                    let plays = self.json()["slider"]["isPlaying"] == true;
                    let over = self.hover(&Act::Play(id.clone()));
                    self.outline(x, y, over, sel);
                    let c = gutter_ink(sel, over);
                    self.pen.icon(if plays { Icon::Pause } else { Icon::Play }, 10.4, x + if plays { 0.0 } else { 1.5 }, y, c);
                    let name = self.left();
                    self.pen.hit(hot, Act::Play(id.clone()), format!("{} {name} Animation", if plays { "Pause" } else { "Play" }));
                    let c = if sel { WHITE } else { ink(0.65) };
                    self.pen.icon(mode_icon(self.json()), 14.56, 18.5, 47.5 + foot(29.0, 10.4) - half_sign(14.56), faint(c, 0.75));
                    self.pen.hit([6.5, 47.5, 24.0, 24.0], Act::Modes(id.clone()), "Animation Properties");
                }
                Mark::Action => {
                    let over = self.hover(&Act::Run(id.clone()));
                    self.outline(x, y, over, sel);
                    let c = gutter_ink(sel, over);
                    self.pen.icon(Icon::Minus, 9.0, x - 3.4, y + 0.5, c);
                    self.pen.icon(Icon::ChevronRight, 11.9, x + 4.3, y + 0.4, c);
                    self.pen.hit(hot, Act::Run(id.clone()), "Run Action");
                }
                Mark::Fraction(on) => {
                    let act = Act::Put(id.clone(), "displayEvaluationAsFraction", if on { Json::Null } else { json!(true) });
                    let over = self.hover(&act);
                    if on {
                        self.pen.disc(x, y, 14.5, gutter_ink(sel, over));
                    } else {
                        self.outline(x, y, over, sel);
                    }
                    let c = if !on { gutter_ink(sel, over) } else if sel { BLUE } else { grey(if over { 250 } else { 246 }) };
                    for top in [-8.5, 1.5] { self.pen.rim([x - 3.1, y + top, 6.2, 6.1], [1.4; 4], 1.1, c) }
                    self.pen.rect([x - 4.3, y - 1.0, 8.7, 1.1], c);
                    self.pen.hit(hot, act, "Convert to fraction");
                    self.pen.tip(if on { "Convert to decimal" } else { "Convert to fraction" });
                }
            },
        }
        if self.zoom {
            let act = Act::ZoomFit(id);
            let c = if sel { WHITE } else { ink(if self.hover(&act) { 0.65 } else { 0.49 }) };
            self.pen.icon(Icon::ZoomIn, 20.0, 18.5, h - 21.0, c);
            self.pen.hit([3.5, h - 36.0, 30.0, 30.0], act, "Zoom Fit");
            self.pen.tip("Zoom Fit");
        }
        self.pen.hits.extend(own);
    }
    fn outline(&mut self, x: f32, y: f32, over: bool, sel: bool) {
        self.pen.ring(x, y, 14.5, 2.0, gutter_ink(sel, over));
    }
    pub fn hidden(&mut self, x: f32, y: f32) {
        self.pen.ring(x, y, 14.5, 5.0, grey(214));
        self.pen.ring(x, y, 14.5, 1.0, ink(0.06));
    }
    /// a coloured circle with a sign, or two of which the first is pale
    pub fn colored(&mut self, x: f32, y: f32, c: Color, sign: Option<(Icon, f32)>, over: bool) {
        self.pen.disc(x, y, 14.5, c);
        self.pen.ring(x, y, 14.5, 1.0, ink(0.15));
        self.pen.ring(x, y, 13.5, 1.0, ink(0.06));
        let (area, first) = (Icon::ShadeBelow, |s: &mut Self, icon, c: Color| s.pen.mark(x, y, Ink::InCircle { icon }, faint(c, 0.5)));
        if let Some((icon, size)) = sign {
            let light = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11 > 0.85;
            let c = if light { grey(80) } else { WHITE };
            // what is filled is pale below its edge
            match icon {
                Icon::ShadeLine => first(self, area, c),
                Icon::Histogram => first(self, Icon::HistogramFilled, c),
                Icon::Bell if self.json()["cdf"]["show"] == true || self.json()["fill"] == true => first(self, Icon::BellFilled, c),
                Icon::Polygon | Icon::PolygonDashed | Icon::PolygonDotted if self.json()["fill"] != false => first(self, Icon::PolygonFilled, c),
                Icon::PolygonFilled | Icon::CurveFilled => return first(self, icon, c),
                Icon::Curve | Icon::CurveDashed | Icon::CurveDotted if self.json()["fill"] == true => first(self, Icon::CurveFilled, c),
                _ => {}
            }
            if size == 35.0 { self.pen.mark(x, y, Ink::InCircle { icon }, c) } else { self.pen.icon(icon, size, x, y, c) }
        }
        if over {
            self.pen.disc(x, y, 14.5, [1.0, 1.0, 1.0, 0.12]);
        }
    }

    /// the cross at the right, or the buttons of the edit mode
    fn corner(&mut self) {
        let (w, id) = (self.w, self.id.clone());
        if !self.ui.edit {
            let over = self.hover(&Act::Delete(id.clone()));
            self.pen.icon(Icon::Clear, 18.4, w - 16.21 - 2.0 * maths::thin(), 18.2, ink(if over { 0.6 } else { 0.2 }));
            let name = self.named("Delete");
            self.pen.hit([w - 32.4, 1.0, 30.4, 34.4], Act::Delete(id), name);
            return;
        }
        let y = 27.0;
        let table = self.can_be_table();
        // they stand on white, and what goes on below them fades out before it
        let h = self.high;
        let from = w - if table { 152.0 } else { 106.0 };
        self.pen.fade_across([from - 40.0, 1.0, 40.0, h], [1.0, 1.0, 1.0, 0.0], WHITE, 40);
        self.pen.rect([from, 1.0, w - 2.0 - from, h], WHITE);
        let mut one = |x: f32, icon: Icon, act: Act, name: String| {
            let over = self.ui.hover.as_ref() == Some(&act);
            self.pen.icon(icon, 20.0, x, y, ink(if over { 0.9 } else { 0.6 }));
            self.pen.hit([x - 22.0, y - 22.0, 44.0, 44.0], act, name);
        };
        let names = ["Delete", "Duplicate", "Create Table"].map(|n| format!("{n}: {} {}", match self.doc.kind(self.i) { "folder" => "Folder", "text" => "Note", "table" => "Table", "image" => "Image", _ => "Expression" }, self.i + 1));
        let [a, b, c] = names;
        one(w - 31.0, Icon::Clear, Act::Delete(id.clone()), a);
        one(w - 77.0, Icon::Duplicate, Act::Duplicate(id.clone()), b);
        if table {
            one(w - 123.0, Icon::Table, Act::MakeTable(id), c);
        }
    }
    fn can_be_table(&mut self) -> bool {
        if self.doc.kind(self.i) != "expression" {
            return false;
        }
        self.used.extend(self.g.items[self.i].def.map(|d| (d, true)));
        table_of(self.g, self.i).is_some()
    }

    // ---------------------------------------------------------------- fields

    /// something that can be typed: its words' corner at (x, y), seen from `x - 2` for `room`; what its hit covers; how high it is, where it ends
    #[allow(clippy::too_many_arguments)]
    pub fn field(&mut self, path: &str, latex: &str, size: f32, color: Color, x: f32, y: f32, room: f32, hit: Rect, name: &str) -> [f32; 2] {
        let place = self.place(path);
        field(&mut self.pen, self.ui, place, latex, size, color, x, y, room, hit, name)
    }
    /// the same with a line below it, 37 wide or more, and what stands there while it is empty
    #[allow(clippy::too_many_arguments)]
    fn small(&mut self, path: &str, latex: &str, or: &str, x: f32, y: f32, least: f32, name: &str) -> f32 {
        let place = self.place(path);
        small(&mut self.pen, self.ui, place, latex, or, SMALL, x, y, least, 24.2, name)
    }

    /// how large something is, and how large in the large display
    pub fn z(&self, usual: f32, large: f32) -> f32 {
        if self.ui.large { large } else { usual }
    }

    // ---------------------------------------------------------------- folders, notes, pictures

    fn folder(&mut self) -> f32 {
        let closed = self.json()["collapsed"] == true;
        let act = Act::Caret(self.id.clone());
        let c = if self.hover(&act) { grey(100) } else { grey(148) };
        if closed { self.pen.icon(Icon::CaretRight, 16.72, 55.36, 25.14, c) } else { self.pen.icon(Icon::CaretDown, 16.72, 56.36, 24.86, c) }
        let title = self.text("title");
        let count = self.doc.end_of(self.i) - self.i - 1;
        let room = self.w - 73.0 - 38.0;
        let hit = [70.0, 1.0, self.w - 72.0, 42.0];
        let name = format!("Folder {} has {count} items", self.i + 1);
        let size = self.z(15.84, 17.9);
        let line = lines(size);
        plain(&mut self.pen, self.ui, self.doc, Place { id: self.id.clone(), path: "title".into() }, &title, "Untitled folder", size, line, 73.0, 16.0, room, hit, &name);
        let name = self.named(if closed { "Expand" } else { "Collapse" });
        self.pen.hit([38.0, 1.0, 32.0, 48.0], act, name);
        line + 31.0
    }
    fn note(&mut self, x: f32) -> f32 {
        let text = self.text("text");
        let room = self.w - 2.0 - x - 53.0 - 35.0;
        let hit = [x + 38.0, 1.0, self.w - x - 40.0, 30.0];
        let name = self.named("Edit Title");
        let size = self.z(15.84, 17.9);
        let line = lines(size);
        let at = self.pen.hits.len();
        let place = self.place("text");
        let lines = plain(&mut self.pen, self.ui, self.doc, place, &text, "Empty note", size, line, x + 53.0, 16.0, room, hit, &name);
        let h = line * lines as f32 + 31.0;
        self.pen.hits[at].at[3] = h - 1.0;
        h
    }
    fn image(&mut self, x: f32) -> f32 {
        let right = self.w;
        let url = self.text("image_url");
        if self.ui.failed.contains(&url) {
            let left = x + 53.0;
            self.pen.text(Face::Leaning, "Failed to load image.", 17.6, grey(136), left, 40.0);
            // what is written into the graph stays as it is
            if !url.starts_with("data:") {
                let link = rgb(64, 123, 181);
                let end = self.pen.text(Face::Plain, "Retry.", 17.6, link, left, 70.0);
                self.pen.rect([left, 71.0, end - left, 1.0], link);
                self.pen.hit([left, 54.0, end - left, 21.0], Act::Retry(self.id.clone()), "Retry.");
            }
            return 91.0;
        }
        let name = self.text("name");
        let room = right - x - 53.0 - 60.0;
        let wide = self.pen.width(&name, 14.96).min(room - 90.0).max(20.0);
        let hit = [x + 50.0, 14.0, wide + 6.0, 22.0];
        let place = self.place("name");
        let line = lines(14.96);
        plain(&mut self.pen, self.ui, self.doc, place, &name, "Untitled image", 14.96, line, x + 53.0, 16.0, 1e6, hit, "Image Title");
        let from = x + 53.0 + wide + 13.0;
        let base = 16.0 + foot(lines(14.08), 14.08);
        let end = self.pen.text(Face::Plain, "Change Image", 14.08, ink(0.6), from, base);
        self.pen.rect([from, base + 1.0, end - from, 1.0], ink(0.6));
        self.pen.hit([from, 14.0, end - from, 25.0], Act::Picture(self.id.clone()), "Change Image");
        // (what the labels leave of the row, of 450 at the most, is shared by the left fields and the right ones: two parts and one)
        let free = (right - x - 70.0).min(450.0) - 106.3;
        let half = x + 109.7 + free * 2.0 / 3.0;
        // the fields of the row that is chosen are black, with a line below each
        let on = self.chosen();
        let c = if on { BLACK } else { ink(0.6) };
        let rad = if self.doc.head["graph"]["degreeMode"] == true { "°" } else { "rad" };
        let left = x + 53.0;
        let mut y = 27.0 + line;
        for pair in [vec![("Center:", "center", "\\left(0,0\\right)"), ("Width:", "width", "10")], vec![("Angle:", "angle", "0"), ("Height:", "height", "10")], vec![("Opacity:", "opacity", "1")]] {
            let all: Vec<_> = pair.into_iter().map(|(label, path, or)| {
                let l = self.text(path);
                let l = if l.is_empty() { or.to_string() } else { l };
                // (the letters of its unit make a line a little higher, without a zoom)
                let least = if path == "angle" && maths::SCREEN.get() == 1.0 { 20.58 } else { 20.19 };
                let below = maths::thin();
                let high = self.pen.stands(&l, 16.19).0.max(least);
                (label, path, l, high + 2.0 + below)
            }).collect();
            let tall = all.iter().map(|a| a.3).fold(0.0, f32::max);
            let middle = y + tall / 2.0;
            for (k, (label, path, latex, whole)) in all.into_iter().enumerate() {
                let (at, from) = if k == 0 { (left, left + 57.66) } else { (half, half + 50.62) };
                let room = if k == 0 { half - 9.0 } else { half + 39.6 + free / 3.0 } - from;
                let letters = lines(14.08);
                self.pen.line(label, 14.08, c, at, middle - letters / 2.0, letters);
                let top = middle - whole / 2.0;
                let to = self.field(path, &latex, 16.19, c, from + 2.0, top + 1.0, room - 4.0, [from, top, room, whole], label.trim_end_matches(':'));
                if path == "angle" {
                    let foot = top + 1.0 + self.pen.foot(&latex, 16.19);
                    self.pen.text(Face::Upright, rad, 14.57, faint(c, 0.6), to[1] - 2.0 + 3.0, foot);
                }
                if on {
                    let focused = self.ui.focused(&self.id, path);
                    let w = maths::line(if focused { 2.0 } else { 1.0 });
                    // (the blue one reaches a pixel further down)
                    self.pen.rect([from, top + whole - maths::thin(), room, w], if focused { BLUE } else { ink(0.2) });
                }
            }
            y += tall + 6.0;
        }
        y + 12.0
    }

    // ---------------------------------------------------------------- tables

    fn table(&mut self, x: f32) -> f32 {
        let (left, top) = (x + 53.0, 16.0);
        let columns: Vec<Json> = self.json()["columns"].as_array().cloned().unwrap_or_default();
        let rows = columns.iter().map(|c| c["values"].as_array().map_or(0, |v| { v.iter().rposition(|v| v != "").map_or(0, |k| k + 1) })).max().unwrap_or(0);
        let rows = rows.max(if let Some(Focus { place, .. }) = &self.ui.focus { if place.id == self.id { cell(&place.path).map_or(0, |c| c.1) } else { 0 } } else { 0 });
        let w0 = self.w;
        let seen = w0 - left - 37.0;
        let mut off = self.ui.sideways.get(&self.id).copied().unwrap_or(0.0);
        let says = self.g.table_says(self.i);
        // as high as the highest name
        let head = columns.iter().map(|c| self.pen.measure(c["latex"].as_str().unwrap_or(""), 17.02).1 + 13.0).fold(42.0, f32::max) + maths::thin() - 1.0;
        // where each row begins, and where the last one ends
        let mut tops = vec![head];
        for r in 0..=rows {
            let high = columns.iter().filter_map(|c| c["values"][r].as_str()).filter(|l| l.contains(['\\', '^', '_'])).map(|l| self.pen.measure(l, 14.72).1 + 13.0).fold(34.0, f32::max);
            tops.push(tops[r] + high);
        }
        let h = tops[rows + 1] + 1.0;
        // how wide the columns are
        let mut wide = vec![];
        let mut full = vec![];
        for (c, col) in columns.iter().enumerate() {
            let icon = if c == 0 || col["latex"].as_str().is_none_or(str::is_empty) { 0.0 } else { 34.0 };
            let mut w = 58.0f32;
            let shown = self.pen.measure(col["latex"].as_str().unwrap_or(""), 17.02).0;
            w = w.max(icon + shown + if icon > 0.0 { 25.8 } else { 22.0 });
            let mut texts = vec![];
            for r in 0..rows {
                let t = cell_text(&columns, &says, c, r);
                w = w.max(self.pen.measure(&t.0, 14.72).0 + 22.0);
                texts.push(t);
            }
            full.push(texts);
            wide.push(w + 3.0);
        }
        let all: f32 = wide.iter().sum::<f32>() + 60.0;
        let start = left + 15.0;
        off = off.min((all + 15.0 - seen).max(0.0)).max(0.0);
        self.pen.frame(Some([left, top, seen, h]));
        let clear = [1.0, 1.0, 1.0, 0.0];
        let edge = |last: bool| if last { grey(204) } else { ink(0.2) };
        let mut at = start - off;
        for c in 0..=columns.len() {
            let new = c == columns.len();
            let w = if new { 60.0 } else { wide[c] };
            // lines: black below the names and behind the first column
            let computed = !new && says.get(c).is_some_and(|s| s.computed && s.error.is_none());
            if computed {
                self.pen.rect([at, top + head, w, h - head], grey(240));
            }
            self.pen.rect([at, top + head - maths::thin(), w, 1.0], BLACK);
            for r in 0..rows {
                self.pen.rect([at, top + tops[r + 1] - 1.0, w, 1.0], edge(false));
            }
            if !new {
                self.pen.rect([at + w - 1.0, top, 1.0, h], if c == 0 { BLACK } else { edge(false) });
            }
            let path = |r: usize| if r == 0 { format!("columns/{c}/latex") } else { format!("columns/{c}/values/{}", r - 1) };
            let col = columns.get(c);
            let latex = col.and_then(|c| c["latex"].as_str()).unwrap_or("").to_string();
            let icon = if c == 0 || latex.is_empty() { 0.0 } else { 34.0 };
            let (mw, _) = self.pen.measure(&latex, 17.02);
            let room = w - 3.0 - icon;
            let x0 = if icon > 0.0 { at + 41.0 } else { at + 1.0 + ((room - mw) / 2.0).max(2.0) };
            self.field(&path(0), &latex, 17.02, BLACK, x0, top + 8.0, room - 4.0, [at + icon, top, w - icon, 42.0], "Column Header");
            if icon > 0.0 {
                let col = col.unwrap();
                let color = col["color"].as_str().and_then(color_of).unwrap_or(BLACK);
                if let Some(sign) = match col["dragMode"].as_str() { Some("X") => Some(Icon::MoveAcross), Some("Y") => Some(Icon::MoveUpDown), Some("XY") => Some(Icon::Move), _ => None } {
                    self.pen.icon(sign, 13.0, x0 + mw + 13.0, top + 20.0, faint(color, 0.5));
                }
                let (cx, cy) = (at + 20.5, top + 20.5);
                let wrong = says.get(c).and_then(|s| s.error.clone());
                if let Some(t) = wrong {
                    self.pen.icon(Icon::Warning, 22.0, at + 19.5, top + 17.0, rgb(230, 107, 60));
                    self.pen.hit([cx - 14.5, cy - 14.5, 29.0, 29.0], Act::Wrong(self.id.clone(), t.into()), "Error");
                } else if col["hidden"] == true { self.hidden(cx, cy) } else {
                    let lines = col["lines"] == true;
                    let sign = (if !lines { Icon::Points } else if col["points"] == false { Icon::LinesSolid } else { Icon::LinesPoints }, 23.8);
                    self.colored(cx, cy, color, Some(sign).filter(|_| !self.ui.edit), false);
                }
                if says.get(c).is_none_or(|s| s.error.is_none()) {
                    self.pen.hit([cx - 14.5, cy - 14.5, 29.0, 29.0], Act::Icon(self.id.clone(), c), if col["hidden"] == true { "Show Column" } else { "Hide Column" });
                }
            }
            for r in 1..=rows + 1 {
                let y = top + tops[r - 1];
                let high = tops[r] - tops[r - 1];
                if new || computed {
                    if let Some((text, _)) = full.get(c).and_then(|f| f.get(r - 1)) {
                        if text.contains("undefined") {
                            self.pen.middle("undefined", 12.8, ink(0.6), [at, y + (high - 15.0) / 2.0, w - 2.0, 15.0]);
                            continue;
                        }
                        let (tw, th) = self.pen.measure(text, 14.72);
                        self.pen.maths(text, 14.72, BLACK, at + 1.0 + (w - 3.0 - tw) / 2.0, y + 7.0 + (high - 15.28 - th) / 2.0);
                    }
                    continue;
                }
                let latex = col.and_then(|c| c["values"][r - 1].as_str()).unwrap_or("").to_string();
                let (tw, th) = self.pen.measure(&latex, 14.72);
                let x0 = at + 1.0 + ((w - 3.0 - tw) / 2.0).max(2.0);
                self.field(&path(r), &latex, 14.72, BLACK, x0, y + 7.0 + (high - 15.28 - th) / 2.0, w - 7.0, [at, y, w, high], "Cell");
                if let Some(t) = says.get(c).and_then(|s| s.cells.get(r - 1)).and_then(|t| t.clone()) {
                    self.pen.icon(Icon::Warning, 14.0, at + 13.2, y + high / 2.0 - 1.8, rgb(230, 107, 60));
                    self.pen.hit([at + 5.0, y + high / 2.0 - 9.0, 16.5, 16.5], Act::Wrong(self.id.clone(), t.into()), "Error");
                }
                if self.ui.focused(&self.id, &path(r)) {
                    self.pen.rim([at, y, w - 1.0, high - 1.0], [0.0; 4], 2.0, BLUE);
                }
            }
            if self.ui.focused(&self.id, &path(0)) {
                self.pen.rim([at + icon, top, w - 1.0 - icon, 41.0], [0.0; 4], 2.0, BLUE);
            }
            at += w;
        }
        // fades below and at the right
        self.pen.fade([left, top + h - 21.0, seen, 21.0], clear, WHITE, 21);
        if all + 15.0 - off > seen {
            self.pen.fade_across([left + seen - 20.0, top, 20.0, h], clear, WHITE, 20);
        }
        self.pen.frame(None);
        self.ui.sideways.insert(self.id.clone(), off);
        if columns.is_empty() || self.json()["regression"].is_null() { top + h + 15.0 } else { top + h + 5.0 + self.regression(left, w0 - 18.0, top + h + 5.0) }
    }
    // ---------------------------------------------------------------- formulas

    /// the name before "="
    fn left(&self) -> String {
        self.json()["latex"].as_str().and_then(|l| l.split_once('=')).map_or(String::new(), |l| l.0.trim().to_string())
    }

    fn formula(&mut self, x: f32) -> (f32, Mark) {
        let i = self.i;
        let w = self.w;
        let right = w - 5.0 - 2.0 * maths::thin();
        let left = x + 53.0;
        let mut said = Said::of(self.g, i, if self.ui.whole.contains(&self.id) { 1000 } else { 15 }, &mut self.used);
        // while it is typed the field has the word
        let latex = if self.ui.focused(&self.id, "latex") { self.text("latex") } else { said.formula.clone() };
        let trouble = trouble(self.g, i, &mut self.used);
        let end = w - 38.0;
        let hit = [x + 38.0, 1.0, w - x - 40.0, 48.2];
        let size = self.z(MATHS, 26.4);
        let at = self.pen.hits.len();
        let [high, _] = self.field("latex", &latex, size, BLACK, left, 16.0, end - left, hit, "Expression");
        let cut = maths::cut;
        let main = high.max(cut(size) + 2.0 * cut(2.0)) + 2.0 * cut(12.0);
        self.pen.hits[at].at[3] = main;
        let b = 1.0 + main;
        let blank = self.json()["latex"].as_str().unwrap_or("").trim().is_empty();
        if let Some(t) = &trouble {
            if !blank {
                self.ui.errors.insert(self.id.clone(), t.text.clone());
                if t.names.is_empty() {
                    return (b + 6.0, Mark::Warning);
                }
                self.add_sliders(left, b - 2.0, &t.names.clone());
                return (b + 33.0, Mark::Warning);
            }
        }
        self.ui.errors.remove(&self.id);
        if blank {
            return (b + 6.0, Mark::Nothing);
        }
        if self.g.slider(i).is_some() {
            let line = self.g.items[i].curve.is_some();
            let (h, bad) = self.slider(x, b);
            if bad {
                return (b + h + 6.0, Mark::Warning);
            }
            let mark = if line { self.mark() } else { Mark::Slider };
            return (b + h + 6.0, mark);
        }
        let mark = match self.plot_sign() {
            Some((sign, size)) => {
                self.zoom = true;
                if self.json()["hidden"] == true { Mark::Hidden } else { Mark::Color(color(self.g, i, &mut self.used), sign, size) }
            }
            None => self.mark(),
        };
        let mut y = b;
        for (path, name, or) in self.domains() {
            let (min, max) = (format!("{path}/min"), format!("{path}/max"));
            let get = |s: &Self, k: &str| s.json()[path][k].as_str().or(s.json()["domain"][k].as_str()).unwrap_or("").to_string();
            let (a, z) = (get(self, "min"), get(self, "max"));
            let to = left + self.small(&min, &a, &or[0], left, y, 37.0, "Domain Minimum");
            let to = self.between(name, to, y);
            self.small(&max, &z, &or[1], to, y, 37.0, "Domain Maximum");
            y += 24.2;
        }
        if self.may_rise() {
            // a curve on the plane can go up and down through the whole box
            let on = self.json()["extendTo3D"] == true;
            if y > b { y += 9.0 }
            let (box_, size, line) = (self.z(14.08, 17.59), self.z(14.0, 17.5), self.z(17.0, 20.0));
            self.pen.check(left, y + 1.5, box_, on);
            let to = self.pen.line("Extend to 3D", size, ink(0.6), left + box_ + 6.0, y + 0.5, line);
            let act = Act::Put(self.id.clone(), "extendTo3D", if on { Json::Null } else { json!(true) });
            self.pen.hit([left, y, to - left, line + 1.0], act, "Extend to 3D");
            y += 22.0;
        }
        let run = self.on_click(left, right, y);
        y += run;
        let names = self.arguments(left, b);
        if names {
            y += lines(12.8);
        }
        let domain = y > b && !names;
        // points can have a label
        let points = self.g.space.is_none() && matches!(self.ty(), Some(Ty::Point | Ty::Points));
        if points && run > 0.0 {
            y += 9.0;
        }
        let mut label = 0.0;
        if points {
            let on = self.json()["showLabel"] == true;
            let (box_, size, line) = (self.z(14.08, 17.59), self.z(12.8, 16.0), self.z(15.0, 18.0));
            self.pen.check(left, y + 2.0, box_, on);
            let act = Act::Put(self.id.clone(), "showLabel", if on { Json::Null } else { json!(true) });
            let to = self.pen.line(if on { "Label:" } else { "Label" }, size, ink(0.6), left + box_ + 5.0, y + 1.5, line);
            self.pen.hit([left, y, to - left, line + 3.0], act, "Label");
            label = to - left + 8.0;
            if on {
                let from = left + self.z(58.95, 71.19);
                // a field of one line leaves out where the label is broken
                let text = self.text("label").replace('\n', "");
                let place = self.place("label");
                self.pen.rect([from, y + line + 2.0, right - 1.0 - from, 1.0], if self.ui.focused(&self.id, "label") { BLUE } else { grey(187) });
                plain(&mut self.pen, self.ui, self.doc, place, &text, "", size, line, from + 1.0, y + 1.0, right - from - 4.0, [from, y, right - 1.0 - from, line + 3.0], "Label Text");
                label = 1e6;
            }
        }
        // the values themselves are not there while the list is edited
        if self.ui.edit && !matches!(said.value, Value::Nothing) {
            return (y + if points { self.z(18.0, 21.0) } else { 0.0 } + 6.0, mark);
        }
        if domain && !points && !matches!(said.value, Value::Nothing) {
            y += 9.0;
        }
        if matches!(said.value, Value::Nothing) {
            use crate::shown::Below;
            let what = self.g.below(i, if self.ui.whole.contains(&self.id) { 1000 } else { 15 });
            match &what {
                Below::Words(_) | Below::Values(..) if self.ui.edit => return (y + 6.0, mark),
                Below::Words(t) => said.value = Value::Words(t.clone()),
                Below::Values(all, n) => said.value = Value::Boxes(all.clone(), *n),
                _ => {}
            }
            if let Some(to) = self.below(what, left, right, y) {
                return (to + 6.0, mark);
            }
        }
        if let Some(h) = self.values(&said, left, right, y, label, points) {
            return (h + 6.0, mark);
        }
        if points {
            y += self.z(18.0, 21.0);
        }
        let mut unknown: Vec<String> = vec![];
        for (part, d) in self.g.items[i].parts.clone() {
            if part == "click" || crate::graph::FORMULA_PARTS.contains(&part) && !matches!(part, "colorLatex" | "fillOpacity") {
                let l = if part == "click" { self.json()["clickableInfo"]["latex"].as_str() } else { self.json()[part].as_str() }.unwrap_or("").to_string();
                for n in names_unknown(self.g, d, &l) { if !unknown.contains(&n) { unknown.push(n) } }
            }
        }
        if !unknown.is_empty() {
            self.add_sliders(left, y + 6.5, &unknown);
            y += 36.0;
        }
        (y + 6.0, mark)
    }
    fn ty(&mut self) -> Option<Ty> {
        let d = self.g.items[self.i].def.filter(|_| self.g.items[self.i].curve.is_none())?;
        self.g.ready(d);
        let d = &self.g.defs[d as usize];
        (d.error.is_none() && d.params.is_none()).then_some(d.ty)
    }
    /// from where to where a polar line goes, as the empty fields say
    fn turns(&mut self) -> [String; 2] {
        let mut used = vec![];
        let ends = self.g.round(self.i, &mut used).unwrap_or([0.0, 12.0 * std::f64::consts::PI]);
        self.used.extend(used.into_iter().map(|d| (d, true)));
        ends.map(|v| {
            let n = v / std::f64::consts::PI;
            match n.round() as i32 {
                k if k != 0 && (n - k as f64).abs() < 1e-9 => format!("{}\\pi", if k == 1 { String::new() } else { k.to_string() }),
                _ => {
                    let t = format!("{v:.*}", (5 - v.abs().max(1e-9).log10().floor().min(5.0) as i32).max(0) as usize);
                    if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }
                }
            }
        })
    }

    /// the fields for how far the free variables go: where it is written, the variable, what holds if nothing is written
    fn domains(&mut self) -> Vec<(&'static str, &'static str, [String; 2])> {
        let to = |a: &str, b: &str| [a.to_string(), b.to_string()];
        if let Some(form) = self.g.space.as_ref().and_then(|s| s.forms.get(&self.i)).map(|d| d.form.clone()) {
            use crate::space::Form;
            return match form {
                Form::Path => vec![("parametricDomain", "t", to("0", "1"))],
                Form::Sheet => vec![("parametricDomain3Du", "u", to("0", "1")), ("parametricDomain3Dv", "v", to("0", "1"))],
                Form::Polar => {
                    let v = self.g.space.as_ref().unwrap().view;
                    let reach = v[..4].iter().map(|v| v.abs()).fold(0.0, f64::max);
                    vec![("parametricDomain3Dr", "r", [String::from("0"), evaluated(reach, 8)]), ("polarDomain", "θ", to("0", "2\\pi"))]
                }
                Form::Tube => vec![("polarDomain", "θ", to("0", "2\\pi"))],
                Form::Globe => vec![("polarDomain", "θ", to("0", "2\\pi")), ("parametricDomain3Dphi", "ϕ", to("0", "\\pi"))],
                _ => vec![],
            };
        }
        match self.g.items[self.i].curve.as_ref().map(|c| c.shape) {
            Some(Shape::Polar) => vec![("polarDomain", "θ", if self.g.space.is_some() { to("0", "2\\pi") } else { self.turns() })],
            Some(Shape::Path) => vec![("parametricDomain", "t", to("0", "1"))],
            _ => vec![],
        }
    }
    /// is it a curve (or an area) on the xy plane of the 3D calculator that is, or could be, extended?
    fn may_rise(&self) -> bool {
        let Some(s) = &self.g.space else { return false };
        self.json()["extendTo3D"] == true && s.forms.contains_key(&self.i) || self.g.items[self.i].curve.as_ref().is_some_and(|c| c.shape != Shape::Path)
    }

    fn mark(&mut self) -> Mark {
        let i = self.i;
        let e = self.json().clone();
        let color = color(self.g, i, &mut self.used);
        if let Some(s) = &self.g.space {
            // in space nothing has a style of its own, and nothing is dragged
            let round = self.g.items[i].curve.as_ref().is_some_and(|c| c.shape == Shape::Polar);
            let form = s.forms.get(&i).map(|d| d.form == crate::space::Form::Path).or(round.then_some(false));
            let sign = match (form, self.ty()) {
                (Some(true), _) => Some(Icon::Curve),
                (Some(false), _) | (None, Some(Ty::Thing(Thing::Globe) | Ty::Things(Thing::Globe))) => Some(Icon::Surface),
                (None, Some(Ty::Thing(Thing::Stick | Thing::Arrow) | Ty::Things(Thing::Stick | Thing::Arrow))) => Some(Icon::Curve),
                (None, Some(Ty::Thing(Thing::Triangle) | Ty::Things(Thing::Triangle))) => Some(Icon::Polygon),
                (None, Some(Ty::Point | Ty::Thing(Thing::Space))) => Some(Icon::Point),
                (None, Some(Ty::Points | Ty::Things(Thing::Space))) => Some(Icon::Points),
                _ => None,
            };
            if let Some(sign) = sign {
                let size = match sign { Icon::Point => 19.25, Icon::Points => 23.8, _ => 35.0 };
                return if e["hidden"] == true { Mark::Hidden } else { Mark::Color(color, sign, size) };
            }
        }
        let style = |solid: Icon, dashed: Icon, dotted: Icon| match e["lineStyle"].as_str() { Some("DASHED") => dashed, Some("DOTTED") => dotted, _ => solid };
        let hidden = e["hidden"] == true;
        if let Some(c) = &self.g.items[i].curve {
            // a condition fills
            let area = c.parts.iter().any(|p| p.1 != crate::parse::Cmp::Eq) || c.polar_area;
            if hidden { return Mark::Hidden }
            let path = c.shape == crate::curves::Shape::Path;
            if !area && e["lines"] == false {
                return if path && e["fill"] == true { Mark::Color(color, Icon::CurveFilled, 35.0) } else { Mark::Hidden };
            }
            return if area { Mark::Color(color, Icon::ShadeLine, 35.0) } else { Mark::Color(color, style(Icon::Curve, Icon::CurveDashed, Icon::CurveDotted), 35.0) };
        }
        let ty = self.ty();
        match ty {
            Some(Ty::Point | Ty::Points | Ty::Polygon | Ty::Polygons | Ty::Segment | Ty::Segments) if hidden => Mark::Hidden,
            Some(Ty::Point) => match self.g.moves(i) {
                [true, true] => Mark::Color(color, Icon::Move, 19.25),
                [true, false] => Mark::Color(color, Icon::MoveAcross, 19.25),
                [false, true] => Mark::Color(color, Icon::MoveUpDown, 19.25),
                _ => {
                    let (sign, size) = match crate::menus::point_style(&e) {
                        "OPEN" => (Icon::PointOpen, 26.25), "CROSS" => (Icon::PointCross, 26.25), "SQUARE" => (Icon::PointSquare, 22.75), "PLUS" => (Icon::PointPlus, 26.25),
                        "TRIANGLE" => (Icon::PointTriangle, 26.25), "DIAMOND" => (Icon::PointDiamond, 28.7), "STAR" => (Icon::PointStar, 26.25), _ => (Icon::Point, 19.25),
                    };
                    Mark::Color(color, sign, size)
                }
            },
            Some(Ty::Points) if e["lines"] != true && e["points"] == false => Mark::Hidden,
            Some(Ty::Polygon | Ty::Polygons | Ty::Segment | Ty::Segments) if e["lines"] == false && e["fill"] == false => Mark::Hidden,
            Some(Ty::Points) if e["lines"] == true && e["points"] == false => Mark::Color(color, Icon::LinesSolid, 23.8),
            Some(Ty::Points) => Mark::Color(color, if e["lines"] == true { Icon::LinesPoints } else { Icon::Points }, 23.8),
            Some(Ty::Polygon | Ty::Polygons | Ty::Segment | Ty::Segments) if e["lines"] == false => Mark::Color(color, Icon::PolygonFilled, 35.0),
            Some(Ty::Polygon | Ty::Polygons | Ty::Segment | Ty::Segments) => Mark::Color(color, style(Icon::Polygon, Icon::PolygonDashed, Icon::PolygonDotted), 35.0),
            Some(Ty::Thing(Thing::Tone) | Ty::Things(Thing::Tone)) => if hidden { Mark::Hidden } else { Mark::Tone },
            Some(Ty::Action) => Mark::Action,
            Some(Ty::Num | Ty::Nums) => {
                let d = self.g.items[i].def.unwrap() as usize;
                let part = is_fraction;
                if match &self.g.defs[d].val { Val::Num(n) => part(n), Val::Nums(l) => l.iter().any(part), _ => false } { Mark::Fraction(e["displayEvaluationAsFraction"] == true) } else { Mark::Nothing }
            }
            _ => Mark::Nothing,
        }
    }

    /// "≤ a ≤" behind a small field; where the next one begins
    fn between(&mut self, name: &str, x: f32, y: f32) -> f32 {
        let l = self.pen.maths(&format!("\\le {name}\\le"), VALUE, BLACK, x, y + 0.3);
        x + l.set.end
    }

    /// how high it is, and whether a limit is in error
    fn slider(&mut self, x: f32, b: f32) -> (f32, bool) {
        let s = self.g.slider(self.i).unwrap();
        self.used.extend(s.used.iter().map(|&d| (d, true)));
        let id = self.id.clone();
        let left = x + 53.0;
        let e = self.json()["slider"].clone();
        let get = |k: &str| e[k].as_str().unwrap_or("").to_string();
        let typed = |k: &str| if k == "step" || e[if k == "min" { "hardMin" } else { "hardMax" }] == true { get(k) } else { String::new() };
        let name = self.left();
        // a limit nobody can work out: the number stays as it is, and all is shown to be put right
        let wrong = self.g.wrong_limits(self.i);
        self.used.extend(wrong.used.iter().map(|&d| (d, true)));
        match &wrong.text {
            Some(t) => { self.ui.errors.insert(id.clone(), t.clone()); }
            None => { self.ui.errors.remove(&id); }
        }
        let bad = wrong.which;
        let typing = self.ui.focus.as_ref().is_some_and(|f| f.place.id == id);
        // one that goes on and on has no ends, only a step
        let on = e["loopMode"] == "PLAY_INDEFINITELY";
        if self.ui.edit || typing || on || !bad.is_empty() {
            // all of them stand around one line through their middle; the highest begins 3 above the row's end of the formula
            let fields = ["min", "max", "step"].map(|k| if on && k != "step" || typed(k).trim().is_empty() { 24.2 } else { self.pen.stands(&typed(k), SMALL).0.max(19.2) + 5.0 });
            let between = format!("\\le {name}\\le");
            let still = self.pen.stands(&between, 18.4).0;
            let half = if on { 0.0 } else { still / 2.0 + 1.3 };
            let middle = b - 3.0 + fields.iter().map(|h| h / 2.0).fold(half, f32::max);
            let end = middle + fields.iter().map(|h| h / 2.0).fold(if on { 0.0 } else { still / 2.0 - 1.3 }, f32::max);
            let mut to = left;
            for (k, key, says) in [(0, "min", "Slider Minimum"), (1, "max", "Slider Maximum"), (2, "step", "Slider Step")] {
                if on && key != "step" {
                    continue;
                }
                if key == "max" {
                    to += self.pen.maths(&between, 18.4, BLACK, to, middle - 1.3 - still / 2.0).set.end;
                } else if key == "step" {
                    to = self.pen.text(Face::Plain, "Step:", 13.6, BLACK, to + if on { 0.0 } else { 10.0 }, middle + 3.3);
                }
                let at = self.place(&format!("slider/{key}"));
                let (y, h) = (middle - fields[k] / 2.0, fields[k]);
                let w = small(&mut self.pen, self.ui, at, &typed(key), "", SMALL, to, y, 37.0, h, says);
                if bad.contains(&key) {
                    self.pen.rect([to + 1.0, y + h - 2.0, w - 2.0, maths::line(2.0)], WRONG);
                }
                to += w;
            }
            let tall = end - b;
            if wrong.names.is_empty() {
                return (tall, !bad.is_empty());
            }
            self.add_sliders(left, end + 7.0, &wrong.names);
            return (tall + 36.0, true);
        }
        let show = |v: f64, k: &str| { let t = typed(k); if t.trim().is_empty() { end_text(v) } else { t } };
        let (min, max) = (show(s.from, "min"), show(s.to, "max"));
        let (low, high) = (self.pen.limit(&min, self.z(12.8, 24.0), ink(0.6)), self.pen.limit(&max, self.z(12.8, 24.0), ink(0.6)));
        // as high as the higher of them
        let tall = low.height.max(high.height).max(maths::cut(22.0));
        let top = b;
        let b = top + (tall - 22.0) / 2.0;
        let right = self.w - 2.0;
        // the ends stand in a line of letters of 16, whose height is a whole number of pixels
        let up = { let s = maths::SCREEN.get(); (0.90527 * 16.0 * s).round() / s };
        let place = |h: f32| top + (tall - h) / 2.0 + if h < 19.7 { up / 2.0 - h / 4.0 - 2.66 } else { -1.0 };
        let wide = (low.end + 12.0).max(26.0);
        self.pen.put(&low, x + 38.0 + (wide - low.end + 4.0) / 2.0, place(low.height));
        self.pen.hit([x + 38.0, b - 8.5, wide, 39.0], Act::Limits(id.clone()), format!("Edit \"{name}\" Limits"));
        let from = x + 38.0 + wide + 7.0;
        let wide = (high.end + 12.0).max(26.0);
        self.pen.put(&high, right - wide + (wide - high.end - 4.0) / 2.0, place(high.height));
        self.pen.hit([right - wide, b - 8.5, wide, 39.0], Act::Limits(id.clone()), format!("Slider Maximum: {max}"));
        let to = right - wide - 7.0;
        let long = to - from;
        if long > 10.0 {
            // nowhere to go
            let pale = if s.to > s.from { 1.0 } else { 0.3 };
            self.pen.round([from, b + 8.0, long, 6.0], 3.0, ink(0.1 * pale));
            let part = |v: f64| if s.to > s.from { ((v - s.from) / (s.to - s.from)).clamp(0.0, 1.0) as f32 } else { 0.0 };
            if let Some(step) = s.step {
                let count = ((s.to - s.from) / step).floor();
                // (in Desmos the places are hundredths of the way added up: sometimes the last one still is just below 100)
                let apart = 100.0 * step / (s.to - s.from);
                if apart * long as f64 >= 900.0 && count < 200.0 {
                    let mut at = apart;
                    while at < 100.0 {
                        self.pen.round([from + at as f32 / 100.0 * long - 1.0, b + 10.0, 2.0, 2.0], 1.0, WHITE);
                        at += apart;
                    }
                }
            }
            if s.from <= 0.0 && s.to >= 0.0 && s.from < s.to {
                self.pen.round([from + part(0.0) * long - 1.0, b + 10.0, 2.0, 2.0], 1.0, ink(0.35));
            }
            let knob = from + part(s.now) * long;
            // its middle grows until it fills it, in 0.2 s, when the mouse comes
            let grown = self.ui.swell.iter().find(|k| k.0 == id).map_or(0.0, |k| k.1);
            self.pen.disc(knob, b + 11.0, 11.0, faint(BLUE, 0.35 * pale));
            self.pen.disc(knob, b + 11.0, 2.75 + 8.25 * crate::menus::bend(grown as f64, [0.25, 0.1, 0.25, 1.0]) as f32, faint(BLUE, pale));
            self.pen.hit([from, b, long, 22.0], Act::Track(id.clone(), from, to), String::new());
            self.pen.hit([knob - 19.0, b - 8.0, 38.0, 33.0], Act::Knob(id, from, to), format!("\"{name}\""));
        }
        (tall, false)
    }

    fn add_sliders(&mut self, x: f32, y: f32, names: &[String]) {
        offer(&mut self.pen, self.ui, &self.id, x, y, names, ink(0.6));
    }

    // ---------------------------------------------------------------- what it is worth

    /// the boxes at the right; `label`: how much of the line is taken; where they end
    fn values(&mut self, said: &Said, left: f32, right: f32, y: f32, label: f32, points: bool) -> Option<f32> {
        let value = self.z(VALUE, 22.8);
        // the lines around the boxes
        let thin = maths::thin();
        let equals = |r: &mut Self, x: f32, base: f32| {
            let l = r.pen.maths("=", value, ink(0.55), if points { -0.1 * value } else { 0.0 }, 0.0);
            for m in r.pen.marks.iter_mut().rev().take(l.set.marks.len()) {
                (m.x, m.y) = (m.x + x, m.y + base - 1.0 - l.set.foot);
            }
        };
        let words = |r: &mut Self, t: &str, y: f32| {
            let (w, tall) = (r.pen.width(t, SMALL) + 13.0 + 2.0 * thin, lines(SMALL));
            let at = [right - w, y - 4.0, w, tall + 6.0 + 2.0 * thin];
            r.pen.round(at, 4.0, grey(245));
            r.pen.rim(at, [4.0; 4], 1.0, EDGE);
            r.pen.line(t, SMALL, BLACK, at[0] + 7.0 + thin, at[1] + 3.0 + thin, tall);
            at[1] + at[3]
        };
        let (pad, over, sign) = if points { (3.0 + thin, 2.0 + thin, self.z(21.06, 26.25)) } else { (5.0 + thin, 3.0 + thin, self.z(24.56, 30.81)) };
        if let (Value::Boxes(all, _), true) = (&said.value, self.ui.whole.contains(&self.id)) {
            let top = if points && label > 0.0 { y + self.z(23.0, 26.0) } else { y - 4.0 };
            return Some(self.all_values(all, left, right, top, pad, points));
        }
        match &said.value {
            Value::Nothing => None,
            Value::Words(t) => Some(words(self, t, if label > 1e5 { y + 27.0 } else { y })),
            Value::Colors(all, n) => {
                let w = 38.0;
                let at = [right - w, y - 4.0, w, 38.0];
                self.pen.round(at, 4.0, grey(245));
                self.pen.rim(at, [4.0; 4], 1.0, EDGE);
                let one = 30.0 / all.len() as f32;
                for (k, c) in all.iter().enumerate() {
                    self.pen.rect([at[0] + 4.0 + one * k as f32, at[1] + 4.0, one, 30.0], [c[0], c[1], c[2], 0.95 * c[3]]);
                }
                let _ = n;
                Some(y + 34.0)
            }
            Value::Boxes(all, count) => {
                let single = *count == 1 && matches!(self.g.items[self.i].def.map(|d| self.g.defs[d as usize].ty), Some(Ty::Nums | Ty::Points));
                let pad = if single { 7.0 + thin } else { pad };
                let shown: Vec<_> = all.iter().map(|t| { let plain = t == "undefined"; let (w, h) = if plain { (self.pen.width(t, SMALL), 17.0) } else if points { let l = self.pen.tuple(t, value, BLACK); (l.end, l.height) } else { self.pen.measure(t, value) }; (t, plain, w + 2.0 * pad, h) }).collect();
                let high = shown.iter().map(|s| s.3).fold(value + 4.0, f32::max) + 2.0 * (over - 1.0);
                let wide: f32 = shown.iter().map(|s| s.2 + 4.0).sum::<f32>() - 4.0;
                let whole = shown.len() == *count && wide + sign <= right - left;
                // beside the label if there is room
                let y = if points && (label > 1e5 || !whole || right - wide - sign < left + label) { y + if label > 1e5 { self.z(23.0, 26.0) } else { 23.0 } } else { y - 4.0 };
                let mut x = if whole { right - wide } else { left + sign };
                let feet: Vec<f32> = all.iter().map(|t| if t == "undefined" { 0.0 } else { self.pen.foot(t, value) }).collect();
                let base = y + over + feet.iter().copied().fold(0.0, f32::max);
                equals(self, x - sign, base);
                let link = (!whole).then(|| {
                    let t = format!("{count} element list");
                    (self.pen.width(&t, SMALL), t)
                });
                let stop = link.as_ref().map_or(right, |l| right - 5.0 - l.0);
                if link.is_some() {
                    self.pen.frame(Some([left, y - 2.0, stop - left, high + 4.0]));
                }
                for (t, plain, w, _) in shown {
                    if x >= stop {
                        break;
                    }
                    let at = [x, y, w, high];
                    self.pen.round(at, 4.0, grey(245));
                    self.pen.rim(at, [4.0; 4], 1.0, EDGE);
                    if single {
                        // a list of one is told by its brackets
                        for (x, from) in [(x + 4.0, 0.0), (x + w - 5.0, -3.0)] {
                            self.pen.rect([x, y + 5.0, 1.0, high - 10.0], ink(0.345));
                            for y in [y + 4.0, y + high - 5.0] {
                                self.pen.rect([x + from, y, 4.0, 1.0], ink(0.345));
                            }
                        }
                    }
                    if plain { self.pen.line(t, SMALL, BLACK, x + pad, y + (high - 17.0) / 2.0, 17.0); } else {
                        let l = self.pen.tuple(t, value, BLACK);
                        self.pen.put(&l, x + pad, y + over);
                    }
                    x += w + 4.0;
                }
                if let Some((w, t)) = link {
                    self.pen.fade_across([stop - 12.0, y, 12.0, high], [1.0, 1.0, 1.0, 0.0], WHITE, 12);
                    self.pen.frame(None);
                    let from = right - 5.0 - w;
                    let y = y + self.z(5.2, 8.2);
                    self.pen.line(&t, SMALL, BLUE, from, y, 17.0);
                    self.pen.rect([from, y + 15.5, w, 1.0], BLUE);
                    self.pen.hit([from, y - 5.2, w, high], Act::MoreValues(self.id.clone()), t);
                }
                Some(y + high)
            }
        }
    }

    /// every value of a list, in as many lines as they need
    fn all_values(&mut self, all: &[String], left: f32, right: f32, top: f32, pad: f32, points: bool) -> f32 {
        let value = self.z(VALUE, 22.8);
        let high = value + 4.0 + if points { 7.47 } else { 6.0 };
        let over = if points { 3.0 } else { 4.0 };
        let (mut x, mut y) = (left + if points { 21.06 } else { 24.56 }, top);
        self.pen.maths("=", value, ink(0.55), left - if points { 0.1 * value } else { 0.0 }, y + over);
        for t in all {
            let plain = t == "undefined";
            let l = self.pen.tuple(t, value, BLACK);
            let w = if plain { self.pen.width(t, SMALL) } else { l.end } + 2.0 * pad;
            if x + w > right && x > left {
                (x, y) = (left, y + high + 4.0);
            }
            let at = [x, y, w, high];
            self.pen.round(at, 4.0, grey(245));
            self.pen.rim(at, [4.0; 4], 1.0, EDGE);
            if plain { self.pen.line(t, SMALL, BLACK, x + pad, y + (high - 17.0) / 2.0, 17.0); } else {
                self.pen.put(&l, x + pad, y + over);
            }
            x += w + 4.0;
        }
        self.pen.hit([left, top, right - left, y + high - top], Act::MoreValues(self.id.clone()), "Show Less");
        y + high
    }
}

/// what a cell shows, and whether it was worked out
fn cell_text(columns: &[Json], says: &[crate::table::ColumnSays], c: usize, r: usize) -> (String, bool) {
    match says.get(c) {
        Some(s) if s.computed => (s.shown.get(r).cloned().unwrap_or_default(), true),
        _ => (columns[c]["values"][r].as_str().unwrap_or("").to_string(), false),
    }
}

// ---------------------------------------------------------------- fields, used by the menus as well

/// where it lies in a table: column, row (0 is the name)
pub fn cell(path: &str) -> Option<(usize, usize)> {
    let mut p = path.strip_prefix("columns/")?.split('/');
    let c = p.next()?.parse().ok()?;
    match p.next()? {
        "latex" => Some((c, 0)),
        "values" => Some((c, p.next()?.parse::<usize>().ok()? + 1)),
        _ => None,
    }
}
pub fn is_name(l: &str) -> bool {
    crate::parse::split_define(&format!("{l}=1")).is_some_and(|d| d.1.is_none())
}

/// A formula that can be typed. (x, y): the upper left corner of its words, `room`: how much is seen; how high it is and where it ends.
#[allow(clippy::too_many_arguments)]
pub fn field(pen: &mut Pen, ui: &mut Ui, place: Place, latex: &str, size: f32, color: Color, x: f32, y: f32, room: f32, hit: Rect, name: &str) -> [f32; 2] {
    let mut grip = None;
    let mut focus = ui.focus.take();
    let here = focus.as_mut().filter(|f| f.place == place);
    let ends = match here {
        Some(Focus { edit: Edit::Maths(f), .. }) => {
            let l = f.lay(pen.g, size, color, room, ui.blink);
            for c in &l.chosen {
                pen.rect([x + c[0], y + c[1], c[2], c[3]], rgb(180, 213, 254));
            }
            pen.put(&l.set, x, y);
            if let Some(c) = l.cursor {
                pen.rect([x + c[0], y + c[1], c[2].max(1.0), c[3]], BLACK);
            }
            if let Some(m) = l.matrix {
                grip = Some(m);
            }
            [l.set.height, x + l.set.end]
        }
        _ => {
            let set = pen.still_with(latex, size, color, room, &[place.words(), ui.words.clone()].concat());
            pen.put(&set, x, y);
            [set.height, x + set.end]
        }
    };
    ui.focus = focus;
    pen.hit(hit, Act::Field(place.clone(), [x, y], size), name);
    if let Some(m) = grip {
        // the cell with the cursor has a line below it, the corner a handle that adds and takes rows and columns
        let [cx, cy, cw, ch] = m.cell;
        pen.rect([x + cx, y + cy + ch - 2.0, cw, 2.0], BLUE);
        let (cx, cy) = (x + m.at[0] + m.at[2] - 4.0, y + m.at[1] + m.at[3] - 2.0);
        if cx < x + room + 4.0 {
            let act = Act::Matrix(place, m.rows, m.columns);
            if ui.hover.as_ref() == Some(&act) || ui.pulled {
                pen.disc(cx, cy, 9.0, BLUE);
            } else {
                pen.disc(cx, cy, 9.0, faint(BLUE, 0.2));
                pen.disc(cx, cy, 5.0, BLUE);
            }
            pen.hit([cx - 11.0, cy - 11.0, 22.0, 22.0], act, "Matrix size");
        }
    }
    ends
}

/// a small one with a line below it, at least so wide; how wide it is. One of 37 stands in a row, with a pixel of air around it.
#[allow(clippy::too_many_arguments)]
pub fn small(pen: &mut Pen, ui: &mut Ui, place: Place, latex: &str, or: &str, size: f32, x: f32, y: f32, least: f32, high: f32, name: &str) -> f32 {
    let focused = ui.focused(&place.id, &place.path);
    let now = match &ui.focus { Some(Focus { place: p, edit: Edit::Maths(f), .. }) if *p == place => f.latex(), _ => latex.to_string() };
    let air = if least == 37.0 { 1.0 } else { 0.0 };
    // (they grow with what stands in them, up to a point; the rest is reached with the cursor)
    let most = if least == 37.0 { 72.0 } else { 1e6 };
    let wide = (pen.measure(&now, size).0 + 1.0 + 5.0 * air).clamp(least, most);
    if now.is_empty() && !or.is_empty() {
        pen.maths(or, 14.44, ink(0.47), x + 2.0, y + 2.8);
    }
    field(pen, ui, place, latex, size, BLACK, x + 1.0 + 2.0 * air, y + 1.0 + air, if wide < most { 1e6 } else { most - 2.0 }, [x, y, wide, high], name);
    pen.rect([x + air, y + high - if focused { 2.0 } else { 1.0 + air }, wide - 2.0 * air, maths::line(if focused { 2.0 } else { 1.0 })], if focused { BLUE } else { ink(0.2) });
    wide
}

/// Plain text that can be typed, in lines; how many there are.
#[allow(clippy::too_many_arguments)]
pub fn plain(pen: &mut Pen, ui: &mut Ui, _doc: &Doc, place: Place, text: &str, or: &str, size: f32, high: f32, x: f32, y: f32, room: f32, hit: Rect, name: &str) -> usize {
    let mut focus = ui.focus.take();
    let on = ui.blink;
    let note = &*place.path == "text";
    // lines in a box, moved so that the cursor is seen
    let boxed = &*place.path == "description";
    let mut shown = Line::new(text);
    let here = focus.as_mut().filter(|f| f.place == place);
    let focused = here.is_some();
    let (mut scroll, mut down) = (0.0, 0.0);
    let line = match here {
        Some(Focus { edit: Edit::Plain(l), scroll: s, .. }) => {
            if boxed {
                let (_, c, _) = l.lay(pen.g, size, high, room);
                *s = s.min(c[1]).max(c[1] - high).max(0.0);
                down = *s;
            } else if !note {
                l.lay(pen.g, size, high, 1e6);
                let at = pen.g.width(Face::Plain, &l.text[..l.at], size);
                *s = s.min(at).max(at + 2.0 - room).max(0.0);
                scroll = *s;
            }
            l
        }
        _ => &mut shown,
    };
    let (lines, cursor, chosen) = line.lay(pen.g, size, high, if note || boxed { room } else { 1e6 });
    let y = y - down;
    let text = line.text.clone();
    ui.focus = focus;
    pen.hit(hit, Act::Field(place, [x - scroll, y], size), name);
    if text.is_empty() {
        pen.line(or, size, grey(117), x, y, high);
    }
    if boxed {
        pen.frame(Some([x - 1.0, y + down - 4.0, room + 2.0, 2.0 * high + 6.0]));
    } else if !note {
        pen.frame(Some([x - 1.0, y - 4.0, room + 1.0, high + 8.0]));
    }
    for c in chosen {
        pen.rect([x - scroll + c[0], y + c[1], c[2], high], rgb(180, 213, 254));
    }
    let links = if note { links(&text) } else { vec![] };
    for (k, l) in lines.iter().enumerate() {
        let top = y + k as f32 * high;
        let mut at = x - scroll;
        let mut from = l.0;
        for (a, b) in links.iter().copied().filter(|r| r.0 < l.1 && r.1 > l.0) {
            let (a, b) = (a.max(l.0), b.min(l.1));
            at = pen.line(&text[from..a], size, BLACK, at, top, high);
            let to = pen.line(&text[a..b], size, BLUE, at, top, high);
            if !focused {
                pen.hit([at, top, to - at, high], Act::Link(text[a..b].into()), &text[a..b]);
            }
            (at, from) = (to, b);
        }
        pen.line(&text[from..l.1.max(from)], size, BLACK, at, top, high);
    }
    if focused && on {
        pen.rect([x - scroll + cursor[0], y + cursor[1], 1.0, high], BLACK);
    }
    if !note {
        pen.frame(None);
    }
    lines.len()
}
/// where addresses stand in a text
fn links(text: &str) -> Vec<(usize, usize)> {
    let mut all = vec![];
    let mut at = 0;
    while let Some(k) = ["http://", "https://"].iter().filter_map(|h| text[at..].find(h)).min() {
        let from = at + k;
        let end = text[from..].find(char::is_whitespace).map_or(text.len(), |e| from + e);
        let end = from + text[from..end].trim_end_matches(['.', ',', ')', ';', ':', '!', '?', '"', '\'']).len();
        all.push((from, end));
        at = end.max(from + 1);
    }
    all
}

pub fn mode_icon(e: &Json) -> Icon {
    match e["slider"]["loopMode"].as_str() {
        Some("LOOP_FORWARD") => Icon::LoopOneWay,
        Some("PLAY_ONCE") => Icon::PlayOnce,
        Some("PLAY_INDEFINITELY") => Icon::PlayOn,
        _ => Icon::LoopBothWays,
    }
}

// ---------------------------------------------------------------- what an item says

pub enum Value {
    Nothing,
    /// "undefined", "empty list", "3 element list"
    Words(String),
    /// numbers and points in LaTeX, and how many there are of them
    Boxes(Vec<String>, usize),
    Colors(Vec<Color>, usize),
}
/// the formula as it is now, and what it is worth
pub struct Said {
    pub formula: String,
    pub value: Value,
}

/// a number as Desmos shows what something is worth: `digits` is 12 alone and in lists, 8 in a point, 4 in a list of points
pub fn evaluated(x: f64, digits: i32) -> String {
    if !x.is_finite() {
        return "undefined".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    let short = |t: String| if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t };
    let size = x.abs();
    let (most, few, least) = match digits { 12 => (1e9, 10, 1e-6), 8 => (1e6, 4, 1e-4), _ => (1e4, 2, 1e-6) };
    let least = if digits == 12 { least * (1.0 - 1e-9) } else { least };
    if size > most || size < least {
        let t = format!("{x:.*e}", few as usize);
        let (m, e) = t.split_once('e').unwrap();
        return format!("{}\\times 10^{{{e}}}", short(m.into()));
    }
    let e = size.log10().floor() as i32;
    let places = match digits { 12 => 11 - e, 8 => (8 - e).min(8), _ => 3 - e };
    short(format!("{x:.*}", places.max(0) as usize))
}
/// an end of a slider that isn't set
fn end_text(v: f64) -> String {
    let short = |t: String| if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t };
    if v.abs() < 1e7 {
        return short(format!("{v:.5}"));
    }
    let t = format!("{v:.6e}");
    let (m, e) = t.split_once('e').unwrap();
    format!("{}\\times 10^{{{e}}}", short(m.into()))
}
/// larger ones Desmos only knows as decimals
fn is_fraction(n: &crate::num::Num) -> bool {
    n.d > 1.0 && n.n.abs() * n.d < 1e12
}
fn fraction(n: &crate::num::Num) -> String {
    if is_fraction(n) { format!("{}\\frac{{{}}}{{{}}}", if n.n < 0.0 { "-" } else { "" }, n.n.abs(), n.d) } else { evaluated(n.v(), 12) }
}

impl Said {
    /// `most`: how many values of a list are asked for
    pub fn of(g: &mut Graph, i: usize, most: usize, used: &mut Vec<(u32, bool)>) -> Said {
        let mut y = Said { formula: g.items[i].json["latex"].as_str().unwrap_or("").to_string(), value: Value::Nothing };
        let curve = g.items[i].curve.as_ref().and_then(|c| c.parts.first()).map(|p| p.0);
        let Some(own) = g.items[i].def.or(curve) else { return y };
        let mut d = own;
        if curve.is_some() || g.defs[d as usize].params.is_some() {
            // y=1+1 is worth 2, and so is a function that never changes
            used.push((d, false));
            if g.slider(i).is_some() || g.value_shown(i).is_none() {
                return y;
            }
            let Some(n) = g.names.find(&format!("value of item {} ", g.items[i].id)) else { return y };
            d = n;
        } else if g.defs[d as usize].item != i {
            return y;
        }
        let k = d as usize;
        g.ready(d);
        if g.defs[k].error.is_some() || g.defs[k].params.is_some() || matches!(g.defs[k].ty, Ty::Action | Ty::Conds) {
            used.push((d, false));
            return y;
        }
        used.push((d, true));
        g.fresh(d);
        let def = &g.defs[k];
        let named = d == own && !g.names.list[k].ends_with(' ');
        if def.fixed && named || matches!(def.ast.as_deref(), Some(Ast::Slider(_))) {
            // the value has taken the formula's place
            let text = crate::print::latex(&def.val);
            // a list that long is not read, and it would take long to set
            y.formula = format!("{}={}", g.names.list[k], if text.len() > 2000 { text[..text.char_indices().map(|c| c.0).take_while(|&c| c <= 2000).last().unwrap_or(0)].to_string() } else { text });
        }
        if def.failed.is_some() {
            return y;
        }
        let as_fraction = g.items[i].json["displayEvaluationAsFraction"] == true;
        let plain = def.fixed && named || def.ast.as_deref().is_some_and(literal);
        let undefined = || Value::Words("undefined".into());
        let count = |n: usize| Value::Words(if n == 1 { "1 element list".into() } else { format!("{n} element list") });
        let number = |n: &crate::num::Num| if as_fraction { fraction(n) } else { evaluated(n.v(), 12) };
        let point = |p: &[crate::num::Num; 2], digits: i32| if p.iter().any(|n| !n.v().is_finite()) { "undefined".to_string() } else { format!("\\left({},{}\\right)", evaluated(p[0].v(), digits), evaluated(p[1].v(), digits)) };
        let space = |v: &Val, digits: i32| {
            let p = v.space();
            if p.iter().any(|n| !n.v().is_finite()) { "undefined".to_string() } else { format!("\\left({}\\right)", p.map(|n| evaluated(n.v(), digits)).join(",")) }
        };
        y.value = match (def.ty, &def.val) {
            (Ty::Empty, _) => Value::Words("empty list".into()),
            (Ty::Cond, Val::Num(n)) => Value::Words(if n.v() == 1.0 { "true" } else { "false" }.into()),
            (_, Val::Num(n)) if !n.v().is_finite() => undefined(),
            (_, Val::Num(_) | Val::Point(_)) if plain => Value::Nothing,
            (_, Val::Num(n)) => Value::Boxes(vec![number(n)], 1),
            (_, Val::Point(p)) => { let t = point(p, 8); if t == "undefined" { undefined() } else { Value::Boxes(vec![t], 1) } }
            (Ty::Thing(Thing::Space), _) if plain => Value::Nothing,
            (Ty::Thing(Thing::Space), v) => { let t = space(v, 8); if t == "undefined" { undefined() } else { Value::Boxes(vec![t], 1) } }
            (Ty::Things(Thing::Space), v) if v.len() == 0 => Value::Words("empty list".into()),
            (Ty::Things(Thing::Space), v) if plain && v.len() > 30 => Value::Nothing,
            (Ty::Things(Thing::Space), v) => Value::Boxes((0..v.len().min(most)).map(|k| space(&v.at(k), 4)).collect(), v.len()),
            (_, v @ (Val::Nums(_) | Val::Points(_))) if v.len() == 0 => Value::Words("empty list".into()),
            (_, Val::Nums(l)) if plain => count(l.len()),
            (_, Val::Nums(l)) => Value::Boxes(l.iter().take(most).map(number).collect(), l.len()),
            (_, Val::Points(l)) if plain && l.len() > 30 => Value::Nothing,
            (_, Val::Points(l)) => Value::Boxes(l.iter().take(most).map(|p| point(p, 4)).collect(), l.len()),
            (_, Val::Color(c)) => if !named { Value::Nothing } else if c.iter().any(|n| n.v().is_nan()) { undefined() } else { Value::Colors(colors(&def.val), 1) },
            (_, Val::Colors(l)) if l.is_empty() => Value::Words("empty list".into()),
            (_, Val::Colors(_)) if !named => undefined(),
            (_, Val::Colors(l)) => Value::Colors(colors(&def.val), l.len()),
            _ => Value::Nothing,
        };
        y
    }
}
/// nothing to work out: its value is what is written
fn literal(a: &Ast) -> bool {
    match a {
        Ast::Num(_) => true,
        Ast::Neg(a) => matches!(**a, Ast::Num(_)),
        Ast::List(l) | Ast::Group(l) | Ast::Fn(Fun::Polygon, l, _) => l.iter().all(literal),
        _ => false,
    }
}
pub fn colors(v: &Val) -> Vec<Color> {
    let one = |c: &crate::value::Color| { let [r, g, b] = [0, 1, 2].map(|k| (c[k].v() / 255.0).clamp(0.0, 1.0) as f32); [r, g, b, 1.0] };
    match v {
        Val::Color(c) if c.iter().all(|n| !n.v().is_nan()) => vec![one(c)],
        Val::Colors(l) => l.iter().take(15).map(one).collect(),
        _ => vec![],
    }
}

/// the colour of an item
pub fn color(g: &mut Graph, i: usize, used: &mut Vec<(u32, bool)>) -> Color {
    let part = g.items[i].parts.iter().find(|p| p.0 == "colorLatex").map(|p| p.1);
    if let Some(d) = part {
        used.push((d, true));
        if let Some(c) = g.part_value(i, "colorLatex").and_then(|v| colors(&v).first().copied()) {
            return c;
        }
    }
    g.items[i].json["color"].as_str().and_then(color_of).unwrap_or(BLACK)
}

pub struct Trouble {
    pub text: String,
    /// names that aren't known: they could be sliders
    pub names: Vec<String>,
}
/// what is wrong with an item
pub fn trouble(g: &mut Graph, i: usize, used: &mut Vec<(u32, bool)>) -> Option<Trouble> {
    if let Kind::NotYet(what) = g.items[i].kind {
        // (a list of conditions is a value)
        if g.items[i].json["type"] != "expression" || matches!(g.value_shown(i), Some((Ty::Conds, _))) {
            return None;
        }
        let says = g.says(i);
        // (1<2: Desmos has nothing to say about it)
        if what == "a curve or an area" && says.error.is_none() && g.items[i].json["latex"].as_str().is_some_and(|l| !l.contains(['x', 'y']) && !l.contains("theta") && !l.contains("r=")) {
            return None;
        }
        return Some(match says.error {
            Some(text) => Trouble { text, names: says.offers },
            None => Trouble { text: format!("The engine doesn't draw this yet ({what})."), names: vec![] },
        });
    }
    if let Some(d) = g.items[i].def {
        used.push((d, false));
    }
    let says = g.says(i);
    let mut found = says.error;
    // (wrong limits of a slider are shown with the slider)
    if found.is_some() && g.slider(i).is_some() && g.wrong_limits(i).text == found {
        found = None;
    }
    // (what is wrong with its looks or with a click says nothing: names nobody defines are offered)
    for (name, d) in g.items[i].parts.clone() {
        if g.items[i].json["type"] == "expression" && (matches!(name, "click" | "from" | "to") || crate::graph::FORMULA_PARTS.contains(&name)) {
            continue;
        }
        g.ready(d);
        used.push((d, false));
        if found.is_none() {
            found = g.defs[d as usize].error.as_ref().map(|e| e.text.clone());
        }
    }
    Some(Trouble { text: found?, names: says.offers })
}
/// "add slider: a b all": a slider for every name that nothing defines
pub fn offer(pen: &mut Pen, ui: &Ui, id: &Id, x: f32, y: f32, names: &[String], c: Color) {
    // (in the row of the ticker all of it is a little smaller)
    let by = if id.is_empty() { 0.95 } else { 1.0 };
    pen.line("add slider:", 12.8 * by, c, x, y + 7.0 + if id.is_empty() { 0.5 } else { 0.0 }, 15.0 * by);
    let mut at = x + 61.06 * by + 3.06;
    // letters of 24 between two lines
    let tall = 24.0 + 2.0 * maths::thin();
    let one = names.len() == 1;
    for n in names.iter().take(4) {
        let (tw, th) = pen.measure(n, 15.64 * by);
        let w = (tw + 10.0).max(35.0);
        let act = Act::AddSlider(id.clone(), Some(n.as_str().into()));
        let over = ui.hover.as_ref() == Some(&act);
        let r = [at, y + 1.5, w, tall];
        if one { pen.blue_button(r, over) } else { pen.button(r, over) }
        pen.maths(n, 15.64 * by, if one { WHITE } else { BLACK }, at + (w - tw) / 2.0, y + 1.5 + (tall - th) / 2.0);
        pen.hit(r, act, n.as_str());
        at += w + 3.0;
    }
    if !one {
        let act = Act::AddSlider(id.clone(), None);
        let r = [at, y + 1.5, 35.0, tall];
        pen.blue_button(r, ui.hover.as_ref() == Some(&act));
        let w = pen.g.width(Face::Upright, "all", 13.6);
        pen.text(Face::Upright, "all", 13.6, WHITE, at + (35.0 - w) / 2.0, y + 1.5 + 17.5);
        pen.hit(r, act, "all");
    }
}

/// what the row of the ticker has to say
#[derive(Clone, Default, PartialEq, Debug)]
pub struct TickerSays {
    /// what is wrong with what it runs
    pub wrong: Option<String>,
    /// the least time between two steps is no number above zero
    pub step: bool,
    /// it has nothing to do as things are: its condition isn't fulfilled
    pub idle: bool,
    /// names nothing defines, and how many of them stand in what it runs; those behind are in the time
    pub names: Vec<String>,
    pub first: usize,
}
impl TickerSays {
    /// it can't be started
    pub fn off(&self) -> bool {
        self.wrong.is_some() || self.step || self.idle
    }
}
/// names nothing defines in a formula: those it reads as they stand there, then those it writes to
fn unknown_in(g: &Graph, d: u32) -> [Vec<crate::parse::Name>; 2] {
    let Some(ast) = &g.defs[d as usize].ast else { return Default::default() };
    let mut all = [vec![], vec![]];
    let free = |n: crate::parse::Name| {
        let d = &g.defs[n as usize];
        let name = &g.names.list[n as usize];
        d.ast.is_none() && !d.fixed && d.error.is_none() && !name.starts_with("\\dt") && !name.starts_with("\\index")
    };
    crate::graph::names_in_order(ast, &mut vec![], &mut |n| if free(n) && !all[0].contains(&n) { all[0].push(n) });
    ast.walk(&mut |a| if let Ast::Set(n, _) = a { if free(*n) && !all[0].contains(n) && !all[1].contains(n) { all[1].push(*n) } });
    all
}
/// What the row of the ticker says of the graph's one. `runs`: it runs, whether it is idle was seen by its last step.
pub fn ticker_says(g: &mut Graph, idle: Option<bool>) -> TickerSays {
    let mut says = TickerSays::default();
    let Some(d) = g.ticker else { return says };
    let plane = |n: &str| matches!(n, "x" | "y");
    g.ready(d);
    let [reads, writes] = unknown_in(g, d);
    let names: Vec<_> = reads.iter().chain(&writes).copied().collect();
    let def = &g.defs[d as usize];
    if let Some(e) = &def.error {
        let unknown = e.text.starts_with("Too many variables") || e.text.starts_with("Variable '") && e.text.ends_with("defined to be updated.");
        // a formula that writes nothing: that comes first
        let mut acts = false;
        if let Some(a) = &def.ast { a.walk(&mut |a| acts |= matches!(a, Ast::Set(..))) }
        says.wrong = Some(if unknown && !acts {
            "This should be an action. Try 'a\u{2192}a+1'.".into()
        } else if e.text == "Sorry, I don't understand the way that '=' is used here." {
            "Sorry, I don't understand this.".into()
        } else if unknown && !reads.is_empty() {
            format!("Too many variables. Try defining {}.", crate::check::listed(&names.iter().map(|&n| g.shown_name(n)).collect::<Vec<_>>(), "or"))
        } else { e.text.clone() });
    } else if def.ty != Ty::Action {
        says.wrong = Some("This should be an action. Try 'a\u{2192}a+1'.".into());
    } else {
        says.idle = match idle {
            Some(idle) => idle,
            // only a condition can leave it with nothing to do
            None => matches!(def.ast.as_deref(), Some(Ast::When(..))) && g.act_of(d).is_ok_and(|w| w.is_empty()),
        };
    }
    let shown = |g: &Graph, all: Vec<crate::parse::Name>| all.into_iter().map(|n| g.names.list[n as usize].clone()).filter(|n| !plane(n)).collect::<Vec<_>>();
    if says.wrong.as_ref().is_some_and(|w| w.starts_with("Too many") || w.starts_with("Variable '")) { says.names = shown(g, names) }
    says.first = says.names.len();
    if let Some(m) = g.min_step {
        g.fresh(m);
        let def = &g.defs[m as usize];
        says.step = def.error.is_some() || def.ty != Ty::Num || !(def.val.num().v() >= 0.0);
        let [names, _] = unknown_in(g, m);
        for n in shown(g, names) { if !says.names.contains(&n) { says.names.push(n) } }
    }
    says
}

/// names in a formula that nothing defines, in the order they stand there
pub fn names_unknown(g: &mut Graph, d: u32, latex: &str) -> Vec<String> {
    let Some(ast) = g.defs[d as usize].ast.clone() else { return vec![] };
    let mut all = vec![];
    let mut bound = std::collections::HashSet::new();
    crate::graph::names_in(&ast, &mut g.defs[d as usize].params.clone().unwrap_or_default(), &mut bound);
    ast.walk(&mut |a| if let Ast::Set(n, _) = a { bound.insert(*n); });
    for n in bound {
        let def = &g.defs[n as usize];
        let name = g.names.list[n as usize].clone();
        if def.ast.is_none() && !def.fixed && def.error.is_none() && !matches!(name.as_str(), "x" | "y" | "t" | "r" | "\\theta") && !name.starts_with("\\dt") && !name.starts_with("\\index") {
            all.push((latex.find(&name).unwrap_or(usize::MAX), name));
        }
    }
    all.sort();
    all.into_iter().map(|n| n.1).collect()
}

/// the table an item would become
pub enum Tabled {
    /// some places along x, and what is worked out there
    Curve(String),
    /// points that have a name: a column for each side
    Named(String),
    /// the points themselves, which then stand in the table and nowhere else
    Points(Vec<[String; 2]>),
}
pub fn table_of(g: &mut Graph, i: usize) -> Option<Tabled> {
    let latex = g.items[i].json["latex"].as_str()?.to_string();
    let define = crate::parse::split_define(&latex).map(|(n, p, _)| (n.to_string(), p.map(|p| p.len())));
    if let Some(c) = &g.items[i].curve {
        if c.shape != Shape::Up {
            return None;
        }
        return match define {
            Some((name, Some(1))) => Some(Tabled::Curve(format!("{name}\\left(x\\right)"))),
            Some((name, None)) if name != "y" => None,
            // (the signs of a condition in braces are none of its own)
            _ if c.parts.iter().any(|p| p.1 != crate::parse::Cmp::Eq) => None,
            _ => {
                // (a name alone would be a new one)
                let body = latex.trim().strip_prefix("y=").unwrap_or(&latex).trim();
                Some(Tabled::Curve(if body == "x" || is_name(body) { format!("1{body}") } else { body.to_string() }))
            }
        };
    }
    let d = g.items[i].def.filter(|_| g.items[i].kind == Kind::Formula)?;
    g.ready(d);
    let def = &g.defs[d as usize];
    if def.error.is_some() || def.params.is_some() {
        return None;
    }
    let name = define.filter(|d| d.1.is_none()).map(|d| d.0);
    let all = match (def.ty, &def.val, name) {
        (Ty::Points, _, Some(name)) => return Some(Tabled::Named(name)),
        (Ty::Points, Val::Points(l), None) => l.to_vec(),
        // one that a slider moves stays what it is
        (Ty::Point, Val::Point(p), None) if !def.ast.as_deref().is_some_and(|a| moved(g, a)) => vec![*p],
        _ => return None,
    };
    let side = |n: crate::num::Num| if n.v().is_nan() { String::new() } else { crate::print::number_text(n) };
    (!all.is_empty()).then(|| Tabled::Points(all.iter().map(|p| [side(p[0]), side(p[1])]).collect()))
}
/// does a side of this point go straight up or down with one number of the graph, as a, 2a or a+1?
fn moved(g: &Graph, point: &Ast) -> bool {
    use crate::parse::Op;
    fn straight(g: &Graph, a: &Ast) -> bool {
        match a {
            Ast::Name(n) => g.plain_number(*n),
            Ast::Neg(a) => straight(g, a),
            Ast::Op(Op::Add | Op::Sub, a, b) => straight(g, a) || straight(g, b),
            Ast::Op(Op::Mul | Op::Beside, a, b) => straight(g, a) != straight(g, b),
            Ast::Op(Op::Div, a, _) => straight(g, a),
            _ => false,
        }
    }
    matches!(point, Ast::Group(l) if l.len() == 2 && l.iter().any(|a| straight(g, a)))
}
