//! What opens over the list and the graph: the menus of the plus button, of an item's style, of a slider and of the graph, and the ticker's row.
use crate::doc::Doc;
use crate::glyphs::{Face, Icon};
use crate::graph::Graph;
use crate::panel::{Menu, Tip, Ui};
use crate::parse::Cmp;
use crate::pen::*;
use crate::rows::{field, plain, small, SMALL};
use crate::value::Ty;
use serde_json::{json, Value as Json};

const LINE: Color = grey(226);
/// the light blue of what is chosen
const PALE: Color = [47.0 / 255.0, 114.0 / 255.0, 220.0 / 255.0, 0.25];

/// a metronome's needle, with an edge around it: it turns about its lower end. `by`: how far it leans to the right, in degrees
fn needle(pen: &mut Pen, cx: f32, cy: f32, size: f32, by: f32, around: Color, c: Color) {
    let one = size / 13.52;
    pen.turned(Icon::BarEdge, 27.0 * one, cx, cy + 5.5 * one, by, around);
    pen.turned(Icon::Bar, 27.0 * one, cx, cy + 5.5 * one, by, c);
}
/// how far the top of a menu is above the middle of the sign it belongs to: a little less where the lines of the list are thicker than its pixels
fn beside() -> f32 {
    19.0 - 4.0 * (crate::maths::line(1.0) - 1.0)
}
/// where the needle of a metronome at rest is
pub const LEANS: f32 = -20.0;
/// The needle some milliseconds after the ticker began: to the right and back in half a second, whatever the ticker's
/// own step is, slowly at both ends (the curve that style sheets call ease-in-out)
pub fn swing(ms: f64) -> f32 {
    let half = (ms / 250.0).rem_euclid(2.0);
    let x = if half > 1.0 { 2.0 - half } else { half };
    (-20.0 + 40.0 * bend(x, [0.42, 0.0, 0.58, 1.0])) as f32
}
/// how far something has come after the part `x` of its time, on a curve as style sheets give it: its two inner points
pub fn bend(x: f64, [a, b, c, d]: [f64; 4]) -> f64 {
    let at = |t: f64, p: f64, q: f64| 3.0 * p * t * (1.0 - t).powi(2) + 3.0 * q * t * t * (1.0 - t) + t.powi(3);
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..20 {
        let t = (low + high) / 2.0;
        if at(t, a, c) < x { low = t } else { high = t }
    }
    if x >= 1.0 { 1.0 } else { at(low, b, d) }
}

/// The row of the ticker: how wide and high its two fields are, and whether "every ..." has a line of its own
pub struct Ticker {
    wide: [f32; 2],
    high: [f32; 2],
    /// how much is around each of them
    around: [f32; 2],
    below: bool,
    /// a line with buttons for sliders
    offers: bool,
}
/// where the first field begins
const RUN: f32 = 76.89;

impl Ticker {
    pub fn new(pen: &mut Pen, ui: &Ui, doc: &Doc, w: f32) -> Ticker {
        let most = (w - 40.0 - RUN).max(75.0);
        let (act, step) = (typed(ui, doc, "handlerLatex"), typed(ui, doc, "minStepLatex"));
        let act = pen.still_with(&act, 16.6, BLACK, most - 22.0, &Place::new("", "expressions/ticker/handlerLatex").words());
        let step = pen.measure(&step, 16.6);
        // (a red line below one takes the place of a thinner one and some air)
        let around = [ui.ticker.wrong.is_some(), ui.ticker.step].map(|wrong| if wrong { crate::maths::line(2.0) } else { 1.0 + crate::maths::thin() });
        let wide = [(act.end + 22.0).clamp(75.0, most), (step.0 + 4.0).max(30.0)];
        Ticker { around, wide, high: [act.height + 3.0, step.1 + 3.0], below: RUN + wide[0] + 6.0 + 88.36 + wide[1] > w - 36.0, offers: !ui.ticker.names.is_empty() }
    }
    pub fn high(&self) -> f32 {
        // the lines around the fields, below the row and around the buttons are as wide as the screen lets them be
        let (thin, cut) = (crate::maths::thin(), crate::maths::cut);
        let each = [self.high[0] + self.around[0], self.high[1] + self.around[1]];
        let fields = if self.below { each[0] + each[1] + 1.0 } else { each[0].max(each[1]) };
        fields + cut(16.0) + thin + if self.offers { cut(24.0) + 2.0 * thin + cut(8.0) } else { 0.0 }
    }
}
/// what a field of the ticker holds, also while it is typed
fn typed(ui: &Ui, doc: &Doc, name: &str) -> String {
    match &ui.focus {
        Some(crate::panel::Focus { place, edit: crate::panel::Edit::Maths(f), .. }) if *place == Place::new("", &format!("expressions/ticker/{name}")) => f.latex(),
        _ => doc.head["expressions"]["ticker"][name].as_str().unwrap_or("").to_string(),
    }
}

pub fn ticker(pen: &mut Pen, ui: &mut Ui, doc: &Doc, y: f32, w: f32) {
    let t = &doc.head["expressions"]["ticker"];
    let size = Ticker::new(pen, ui, doc, w);
    let high = size.high();
    pen.rect([0.0, y, w, high], grey(238));
    pen.rect([0.0, y + high - 1.0, w, 1.0], ink(0.2));
    pen.hit([0.0, y, w, high], Act::Nothing, "");
    let says = ui.ticker.clone();
    // it can't be started
    let off = t["handlerLatex"].as_str().unwrap_or("").is_empty() || says.off();
    let playing = ui.playing && !off;
    let c = ink(if off { 0.2 } else { 0.5 });
    let (cx, cy) = (19.5, y + 19.5);
    pen.ring(cx, cy, 14.5, 2.0, c);
    pen.icon(Icon::Metronome, 13.52, cx + 1.0, cy - 0.5, c);
    needle(pen, cx + 1.0, cy - 0.5, 13.52, ui.swing, grey(238), if off { grey(194) } else { grey(119) });
    if !off {
        pen.disc(30.25, y + 30.25, 8.0, grey(238));
        pen.ring(30.25, y + 30.25, 7.25, 1.0, c);
        pen.icon(if playing { Icon::Pause } else { Icon::Play }, 5.2, 30.75, y + 30.25, c);
        pen.hit([5.0, y + 5.0, 33.0, 33.0], Act::TickerPlay, if playing { "pause" } else { "play" });
    }
    let label = grey(102);
    let act = t["handlerLatex"].as_str().unwrap_or("").to_string();
    let step = t["minStepLatex"].as_str().unwrap_or("").to_string();
    let line = |pen: &mut Pen, x: f32, y: f32, w: f32, on: bool, wrong: bool| pen.rect([x, y - 1.0, w, crate::maths::line(if on || wrong { 2.0 } else { 1.0 })], if wrong { rgb(225, 88, 85) } else if on { BLUE } else { ink(0.2) });
    // all on a line have their middles at one height
    let ([w1, w2], [h1, h2]) = (size.wide, size.high);
    let m1 = y + 9.0 + if size.below { h1 } else { h1.max(h2) } / 2.0;
    let (x, m2) = if size.below { (44.0, y + 11.0 + h1 + h2 / 2.0) } else { (RUN + w1 + 6.0, m1) };
    pen.line("Run", SMALL, label, 44.0, m1 - 10.5, 17.0);
    let at = Place::new("", "expressions/ticker/handlerLatex");
    line(pen, RUN, m1 + h1 / 2.0, w1, ui.focused("", &at.path), says.wrong.is_some());
    field(pen, ui, at, &act, 16.6, BLACK, RUN + 2.0, m1 - h1 / 2.0 + 0.6, w1 - 22.0, [RUN, m1 - h1 / 2.0 - 3.0, w1, h1 + 4.4], "Ticker Handler");
    if let Some(t) = &says.wrong {
        pen.icon(Icon::Warning, 14.0, RUN + w1 - 5.75, m1 - 2.33, rgb(230, 107, 60));
        pen.hit([RUN + w1 - 14.0, m1 - 10.33, 16.5, 17.5], Act::Wrong("".into(), t.as_str().into()), "Error");
    }
    if !says.names.is_empty() { crate::rows::offer(pen, ui, &"".into(), 44.0, y + high - 12.0 - 24.0 - 2.0 * crate::maths::thin(), &says.names, label) }
    pen.line("every", SMALL, label, x, m2 - 10.5, 17.0);
    let x = x + 42.17;
    let at = Place::new("", "expressions/ticker/minStepLatex");
    line(pen, x, m2 + h2 / 2.0, w2, ui.focused("", &at.path), says.step);
    if typed(ui, doc, "minStepLatex").is_empty() { pen.maths("0", 14.44, ink(0.47), x + 2.0, m2 - 8.8); }
    field(pen, ui, at, &step, 16.6, BLACK, x + 2.0, m2 - h2 / 2.0 + 0.5, 1e6, [x, m2 - h2 / 2.0 - 3.0, w2, h2 + 4.4], "Ticker Minimum Step");
    pen.line("ms", SMALL, label, x + w2 + 1.0, m2 - 10.5, 17.0);
    let x = x + w2 + 33.73;
    pen.icon(Icon::Question, 12.92, x, m2 - 0.8, grey(170));
    pen.hit([x - 10.0, m2 - 17.0, 20.0, 34.0], Act::Nothing, "Ticker help");
    pen.tip("On slow computers, this might run slower. Use local variable \"dt\" to capture the actual update speed.");
    let over = ui.hover == Some(Act::TickerGone);
    pen.icon(Icon::Clear, 18.4, w - 17.21 - 1.0, y + 19.2, ink(if over { 0.6 } else { 0.2 }));
    pen.hit([w - 38.0, y, 37.0, 41.0], Act::TickerGone, "cancel");
}

/// the field above the list that finds items: Desmos has it on its site only, this is drawn as its other fields are
pub fn search(pen: &mut Pen, ui: &mut Ui, text: &str, y: f32, w: f32) {
    pen.rect([0.0, y, w, 46.0], grey(216));
    pen.hit([0.0, y, w, 46.0], Act::Nothing, "");
    let at = [5.0, y + 5.0, w - 43.4, 36.0];
    pen.round(at, 8.0, WHITE);
    let on = ui.focused("", "search");
    if on { pen.rim(at, [8.0; 4], 2.0, BLUE) } else { pen.rim(at, [8.0; 4], 1.0, ink(0.2)) }
    pen.icon(Icon::Find, 16.0, 23.0, y + 18.0 + 5.0, ink(0.2));
    let high = pen.measure(text, 16.0).1;
    field(pen, ui, Place::new("", "search"), text, 16.0, if on { BLACK } else { ink(0.5) }, 37.0, y + 23.0 - high / 2.0, w - 107.4, at, "Search Expressions");
    let over = ui.hover == Some(Act::CloseSearch);
    pen.icon(Icon::Clear, 14.4, w - 20.0, y + 23.0, ink(if over { 0.6 } else { 0.2 }));
    pen.hit([w - 38.4, y + 5.8, 33.4, 34.4], Act::CloseSearch, "Close Search");
}

#[allow(clippy::too_many_arguments)]
pub fn menu(pen: &mut Pen, ui: &mut Ui, g: &mut Graph, doc: &Doc, which: Menu, at: [f32; 2], window: [f32; 2]) {
    match which {
        Menu::Plus => plus(pen, ui, doc, at),
        Menu::Modes(id) => modes(pen, ui, doc, id, at, window),
        Menu::Fitting(..) => {}
        Menu::Numbers(id, which) => if let Some(i) = doc.find(&id) { crate::below::numbers(pen, ui, g, &id, i, which, at, window) },
        Menu::Settings if g.space.is_some() => crate::menus3::settings(pen, ui, g, doc, window),
        Menu::Settings => settings(pen, ui, g, doc, window),
        Menu::Keys => keys(pen, ui, window),
        Menu::Ask => ask(pen, ui, window),
        Menu::Style(id, column) => {
            // written once to learn how high it is, then where it fits
            let (marks, hits, frames) = (pen.marks.len(), pen.hits.len(), pen.frames.len());
            let (w, all) = style(pen, ui, g, doc, &id, column, 0.0, 0.0);
            pen.marks.truncate(marks);
            pen.hits.truncate(hits);
            pen.frames.truncate(frames);
            // no higher than the window; the rest is moved into sight
            let h = all.min((window[1] - 55.0).max(60.0));
            // beside the sign, or below that of a column
            let table = doc.find(&id).is_some_and(|i| doc.kind(i) == "table");
            let (x, y) = if table { (at[0] - 19.0, (at[1] + 21.5).min(window[1] - h - 4.0)) } else { (at[0] + 21.5, if all > h { 4.0 } else { (at[1] - beside()).min(window[1] - h - 49.0) }) };
            let (x, y) = (x.min(window[0] - w - 4.0).max(4.0), y.max(4.0));
            pen.popover([x, y, w, h], Some(if table { (false, at[0] - x) } else { (true, at[1] - y) }).filter(|a| a.1 > 0.0 && a.1 < if table { w } else { h + 8.0 }));
            ui.menu_room = (all - h).max(0.0);
            ui.menu_off = ui.menu_off.clamp(0.0, ui.menu_room);
            let (hits, frames) = (pen.hits.len(), pen.frames.len());
            let seen = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
            if ui.menu_room > 0.0 { pen.frame(Some(seen)) }
            style(pen, ui, g, doc, &id, column, x, y - ui.menu_off);
            if ui.menu_room > 0.0 {
                let both = |r: Rect| { let (a, b) = (r[0].max(seen[0]), r[1].max(seen[1])); [a, b, ((r[0] + r[2]).min(seen[0] + seen[2]) - a).max(0.0), ((r[1] + r[3]).min(seen[1] + seen[3]) - b).max(0.0)] };
                for f in &mut pen.frames[frames..] { f.1 = Some(f.1.map_or(seen, both)) }
                pen.frame(None);
                for h in &mut pen.hits[hits..] { h.at = both(h.at) }
                // how far it was moved
                let long = (h - 4.0) * h / all;
                pen.round([x + w - 9.0, y + 2.0 + (h - 4.0 - long) * ui.menu_off / ui.menu_room, 6.0, long], 3.0, ink(0.3));
            }
        }
    }
}

fn plus(pen: &mut Pen, ui: &Ui, doc: &Doc, at: [f32; 2]) {
    let (x, y) = (at[0], at[1] + 49.0);
    // there is one ticker at most
    let more = !doc.head["expressions"]["ticker"].is_object();
    pen.popover([x, y, 125.9, if more { 300.5 } else { 259.5 }], Some((false, 20.0)));
    let all: [(&'static str, &str, f32, f32, f32, Icon); 7] = [
        ("expression", "Add expression", 15.0, 26.88, 26.88, Icon::Curve), ("note", "Add note", 53.88, 26.23, 26.24, Icon::Quotes), ("table", "Add table", 96.11, 25.59, 25.6, Icon::Table),
        ("inference", "Add inference object", 137.7, 26.23, 26.24, Icon::BellLarge), ("folder", "Add folder", 179.94, 24.31, 24.32, Icon::Folder), ("image", "Add image", 220.25, 26.23, 26.24, Icon::Picture),
        ("ticker", "Add ticker", 261.9, 26.23, 26.24, Icon::Metronome)];
    for (word, name, top, high, size, icon) in all.into_iter().take(if more { 7 } else { 6 }) {
        let act = Act::New(word);
        let c = ink(if ui.hover.as_ref() == Some(&act) { 0.9 } else { 0.5 });
        let (cx, cy) = (x + 43.0 - size / 2.0, y + top + high / 2.0 - 0.5);
        if word == "expression" {
            let w = pen.g.width(Face::Slanted, "f(x)", 17.5);
            pen.text(Face::Slanted, "f(x)", 17.5, c, cx - w / 2.0, cy + 5.5);
        } else {
            pen.icon(icon, size, cx, cy, c);
            if word == "inference" { pen.icon(Icon::BellEnds, size, cx, cy, ink(0.15)) }
            if word == "ticker" { needle(pen, cx, cy, size, LEANS, WHITE, grey(128)) }
        }
        pen.line(word, 12.8, c, x + 51.0, y + top, high - 1.0);
        pen.hit([x + 1.0, y + top - 7.0, 124.0, high + 14.0], act, name);
    }
}

/// buttons side by side of which one is chosen
#[allow(clippy::too_many_arguments)]
fn segments(pen: &mut Pen, ui: &Ui, x: f32, y: f32, w: f32, h: f32, dark: Color, all: &[(Icon, f32, &str, Act, bool)]) {
    let last = all.len() - 1;
    let round = |k: usize| { let (a, b) = (if k == 0 { 3.0 } else { 0.0 }, if k == last { 3.0 } else { 0.0 }); [a, b, b, a] };
    for (k, (icon, size, name, act, on)) in all.iter().enumerate() {
        let at = [x + (w - 1.0) * k as f32, y, w, h];
        if *on {
            pen.corners(at, round(k), PALE);
        } else if ui.hover.as_ref() == Some(act) {
            pen.corners(at, round(k), ink(0.05));
        }
        pen.rim(at, round(k), 1.0, grey(187));
        pen.icon(*icon, *size, at[0] + w / 2.0, y + h / 2.0, if *on { BLUE } else { dark });
        pen.hit(at, act.clone(), *name);
        pen.one_of(all.len(), all.len(), *on);
    }
    if let Some(k) = all.iter().position(|a| a.4) {
        pen.rim([x + (w - 1.0) * k as f32, y, w, h], round(k), 1.0, BLUE);
    }
}
/// the same with words, as wide as they need
fn words(pen: &mut Pen, ui: &Ui, x: f32, y: f32, h: f32, size: f32, all: &[(&str, &str, Act, bool)]) -> f32 {
    let last = all.len() - 1;
    let round = |k: usize| { let (a, b) = (if k == 0 { 3.0 } else { 0.0 }, if k == last { 3.0 } else { 0.0 }); [a, b, b, a] };
    let mut at = x;
    let mut chosen = None;
    for (k, (word, name, act, on)) in all.iter().enumerate() {
        let w = pen.width(word, size) + 14.0;
        let r = [at, y, w, h];
        if *on {
            pen.corners(r, round(k), PALE);
            chosen = Some((r, round(k)));
        } else if ui.hover.as_ref() == Some(act) {
            pen.corners(r, round(k), ink(0.05));
        }
        pen.rim(r, round(k), 1.0, grey(187));
        pen.middle(word, size, if *on { BLUE } else { ink(0.85) }, r);
        pen.hit(r, act.clone(), *name);
        pen.one_of(all.len(), all.len(), *on);
        at += w - 1.0;
    }
    if let Some((r, c)) = chosen {
        pen.rim(r, c, 1.0, BLUE);
    }
    at
}

fn modes(pen: &mut Pen, ui: &Ui, doc: &Doc, id: Id, at: [f32; 2], window: [f32; 2]) {
    let Some(i) = doc.find(&id) else { return };
    let s = &doc.list[i]["slider"];
    // (a line of its headings, and an edge, on whole pixels of the screen)
    let (t, b) = (crate::pen::lines(16.0), crate::maths::line(1.0));
    let h = 94.0 + 2.0 * t + 4.0 * b;
    let w = 28.0 + 2.0 * b;
    let (x, y) = (at[0] + 24.5, (at[1] - beside()).min(window[1] - h - 49.0).max(4.0));
    pen.popover([x, y, 21.0 + 4.0 * w + 2.0 * b, h], Some((true, at[1] - y)));
    pen.line("Animation Mode", 16.0, grey(102), x + 12.0 + b, y + 12.0 + b, t);
    let mode = s["loopMode"].as_str().unwrap_or("");
    let one = |icon: Icon, name: &'static str, m: &str| (icon, 16.0, name, Act::Put(id.clone(), "slider/loopMode", if m.is_empty() { Json::Null } else { json!(m) }), mode == m);
    segments(pen, ui, x + 12.0 + b, y + 17.0 + b + t, w, 24.0 + 2.0 * b, ink(0.85), &[one(Icon::LoopBothWays, "Loop forwards and backwards", ""), one(Icon::LoopOneWay, "Repeat in one direction", "LOOP_FORWARD"),
        one(Icon::PlayOnce, "Play once", "PLAY_ONCE"), one(Icon::PlayOn, "Play indefinitely", "PLAY_INDEFINITELY")]);
    let y = y + 51.0 + t + 3.0 * b;
    pen.line("Speed", 16.0, grey(102), x + 12.0 + b, y, t);
    for (dx, faster, name) in [(13.0, false, "Animate Slower"), (84.0, true, "Animate Faster")] {
        let r = [x + dx - 1.0 + b, y + t + 5.0, 26.0, 26.0];
        let act = Act::Faster(id.clone(), faster);
        if ui.hover.as_ref() == Some(&act) {
            pen.round(r, 4.0, ink(0.05));
        }
        pen.rim(r, [4.0; 4], 1.0, ink(0.2));
        pen.icon(if faster { Icon::BringBack } else { Icon::FoldAway }, 10.1, r[0] + 13.0, r[1] + 13.0, grey(102));
        pen.hit(r, act, name);
    }
    let speed = 4000.0 / s["animationPeriod"].as_f64().unwrap_or(4000.0);
    let text = format!("{}x", (speed * 100.0).round() / 100.0);
    pen.middle(&text, 13.0, BLACK, [x + 38.0 + b, y + t + 10.0, 45.0, 15.0]);
}
/// the speeds the two buttons go through
pub const SPEEDS: [f64; 18] = [0.05, 0.1, 0.15, 0.2, 0.35, 0.5, 0.75, 1.0, 1.5, 2.0, 3.5, 5.0, 7.5, 10.0, 15.0, 20.0, 20.0, 20.0];

// ---------------------------------------------------------------- style

/// what an item draws, as far as its menu goes
#[derive(PartialEq, Clone, Copy)]
enum Draws {
    Line,
    Area,
    Shape,
    Point,
    Points,
    Picture,
    Column,
    Folder,
    /// a line that can be filled: (t, t^2)
    Path,
    /// a distribution with its curve, one with dots
    Bell,
    Chances,
    /// a histogram or box plot: only colours
    Bars,
    Dots,
}
/// the words of a plot's or distribution's name
pub fn plot_name(g: &Graph, i: usize) -> Option<String> {
    let item = &g.items[i];
    let d = item.def.filter(|&d| g.defs[d as usize].params.is_none())?;
    match g.defs[d as usize].ast.as_deref() {
        Some(crate::parse::Ast::Extra(f, _)) => Some(crate::extra::ALL[*f as usize].name.to_string()),
        Some(crate::parse::Ast::Foreign(n, _)) if item.kind == crate::graph::Kind::Plot => Some(n.clone()),
        _ => None,
    }
}
fn draws(g: &mut Graph, doc: &Doc, i: usize) -> Option<Draws> {
    match doc.kind(i) {
        "image" => return Some(Draws::Picture),
        "table" => return Some(Draws::Column),
        "folder" => return Some(Draws::Folder),
        "expression" => {}
        _ => return None,
    }
    if let Some(c) = &g.items[i].curve {
        return Some(if c.parts.iter().any(|p| p.1 != Cmp::Eq) || c.polar_area { Draws::Area } else if c.shape == crate::curves::Shape::Path { Draws::Path } else { Draws::Line });
    }
    match plot_name(g, i).as_deref() {
        Some("histogram" | "boxplot") => return Some(Draws::Bars),
        Some("dotplot") => return Some(Draws::Dots),
        Some("binomialdist" | "poissondist" | "geodist" | "discretedist") => return Some(Draws::Chances),
        Some(n) if n.ends_with("dist") => return Some(Draws::Bell),
        _ => {}
    }
    let d = g.items[i].def?;
    g.ready(d);
    match g.defs[d as usize].ty {
        Ty::Point => Some(Draws::Point),
        Ty::Points => Some(Draws::Points),
        Ty::Polygon | Ty::Polygons | Ty::Segment | Ty::Segments => Some(Draws::Shape),
        _ => None,
    }
}
/// what an item can draw, and whether it does so without being told
pub fn parts(g: &mut Graph, doc: &Doc, i: usize) -> &'static [(&'static str, bool)] {
    match draws(g, doc, i) {
        Some(Draws::Line) => &[("lines", true)],
        // the area is always there
        Some(Draws::Area) => &[("lines", true), ("", true)],
        Some(Draws::Path) => &[("lines", true), ("fill", false)],
        Some(Draws::Shape) => &[("lines", true), ("fill", true)],
        Some(Draws::Bell) => &[("lines", true)],
        Some(Draws::Point | Draws::Dots) => &[("points", true)],
        Some(Draws::Points | Draws::Column) => &[("points", true), ("lines", false)],
        _ => &[("", true)],
    }
}
/// is there a menu for its style?
pub fn has_style(g: &mut Graph, doc: &Doc, i: usize) -> bool {
    draws(g, doc, i).is_some_and(|d| d != Draws::Folder)
}

/// how its points look; kinds that older graphs don't know stand under a name of their own
pub fn point_style(e: &Json) -> &str {
    e["__stashed_V12PointStyle"].as_str().or(e["pointStyle"].as_str()).unwrap_or("POINT")
}

/// Desmos's own colours, by their names
pub const PALETTE: [(&str, &str); 6] = [("red", "#c74440"), ("blue", "#2d70b3"), ("green", "#388c46"), ("orange", "#fa7e19"), ("purple", "#6042a6"), ("black", "#000000")];

struct Sheet<'a, 'p, 'g> {
    pen: &'a mut Pen<'g>,
    ui: &'a mut Ui,
    id: Id,
    /// where values are: "" or "columns/1/"
    base: &'p str,
    x: f32,
    y: f32,
    w: f32,
    /// the colours stand already
    colored: bool,
}
/// paths that are the same in every menu live as long as the program does
fn path(base: &str, key: &str) -> &'static str {
    use std::cell::RefCell;
    use std::collections::HashSet;
    thread_local!(static ALL: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new()));
    let p = format!("{base}{key}");
    ALL.with(|a| {
        let mut a = a.borrow_mut();
        if let Some(k) = a.get(p.as_str()) {
            return *k;
        }
        let k: &'static str = Box::leak(p.into_boxed_str());
        a.insert(k);
        k
    })
}
impl Sheet<'_, '_, '_> {
    fn part(&mut self) {
        let b = crate::maths::line(1.0);
        self.pen.rect([self.x + 1.0, self.y, self.w - 2.0, b], LINE);
        self.y += b;
    }
    /// a heading with a switch; on: what a press puts
    fn title(&mut self, text: &str, on: Option<(bool, Act, &str)>) {
        self.heading(text, BLACK, on);
    }
    fn heading(&mut self, text: &str, color: Color, on: Option<(bool, Act, &str)>) {
        self.pen.line(text, 16.0, color, self.x + 11.0, self.y + 10.0, crate::pen::lines(16.0));
        if let Some((on, act, name)) = on {
            let (x, y) = (self.x + self.w - 46.0, self.y + 6.0);
            self.pen.switch(x, y, on, self.ui.hover.as_ref() == Some(&act));
            self.pen.hit([x, y, 40.0, 24.0], act, name);
        }
        self.y += 10.0 + crate::pen::lines(16.0);
    }
    /// the colours stand below the first part that is shown; where nothing is there are none
    fn after(&mut self, shown: bool, e: &Json, own: &[(String, Vec<Color>)]) {
        if shown && !std::mem::replace(&mut self.colored, true) {
            self.part();
            self.colors(e, own);
        }
    }
    fn put(&self, key: &str, v: Json) -> Act {
        Act::Put(self.id.clone(), path(self.base, key), v)
    }
    /// a sign, a small field and what stands in it while it is empty
    fn value(&mut self, e: &Json, icon: Icon, key: &str, or: &str, name: &str) {
        // (how much thicker a line is than one pixel of the page, where that is less than one of the screen)
        let more = crate::maths::line(1.0) - 1.0;
        let y = self.y + 3.0;
        self.pen.icon(icon, 16.0, self.x + 19.0, y + 17.0 + 5.0 * more, grey(148));
        let place = Place::new(&self.id, path(self.base, key));
        let latex = e[key].as_str().unwrap_or("").to_string();
        let now = match &self.ui.focus { Some(crate::panel::Focus { place: p, edit: crate::panel::Edit::Maths(f), .. }) if *p == place => f.latex(), _ => latex.clone() };
        let x = self.x + 30.0;
        if now.is_empty() {
            self.pen.maths(or, 14.44, ink(0.47), x + 0.5, y + 9.3);
        }
        let on = self.ui.focused(&place.id, &place.path);
        field(self.pen, self.ui, place, &latex, 14.44, BLACK, x + 0.5, y + 9.3, 41.0, [x, y + 6.0, 42.0, 24.0], name);
        self.pen.rect(if on { [x, y + 27.6, 42.0, 2.0] } else { [x, y + 28.6, 42.0, 1.0 + more] }, if on { BLUE } else { ink(0.2) });
        self.y += 31.6 + 0.85 * more;
    }
    /// (`styles`: whether it can be dashed: the edge of an area can't)
    fn lines(&mut self, e: &Json, styles: bool) {
        let top = self.y;
        self.value(e, Icon::Opacity, "lineOpacity", "1", "Line Opacity");
        self.value(e, Icon::LineThickness, "lineWidth", "2.5", "Line Width");
        self.y += 3.0;
        if !styles {
            return self.y += 10.0;
        }
        let now = e["lineStyle"].as_str().unwrap_or("SOLID");
        let one = |icon: Icon, name: &'static str, v: &str| (icon, 24.0, name, self.put("lineStyle", json!(v)), now == v);
        let all = [one(Icon::LineSolid, "Solid", "SOLID"), one(Icon::LineDashed, "Dashed", "DASHED"), one(Icon::LineDotted, "Dotted", "DOTTED")];
        segments(self.pen, self.ui, self.x + self.w - 108.0, top + 8.0, 33.0, 30.0, grey(148), &all);
        self.y += 10.0;
    }
    fn colors(&mut self, e: &Json, own: &[(String, Vec<Color>)]) {
        let now = e["color"].as_str().unwrap_or("");
        let named = e["colorLatex"].as_str().unwrap_or("");
        let (x, y) = (self.x + 11.0, self.y + 10.0);
        for (k, (name, c)) in PALETTE.iter().enumerate() {
            let at = [x + 34.0 * k as f32, y, 30.0, 30.0];
            self.pen.round(at, 3.0, crate::scene::color_of(c).unwrap());
            if now == *c && named.is_empty() {
                self.pen.icon(Icon::Check, 17.0, at[0] + 15.0, at[1] + 15.0, WHITE);
            }
            let act = Act::PutAll(self.id.clone(), vec![(path(self.base, "color"), json!(c)), (path(self.base, "colorLatex"), Json::Null)]);
            self.pen.hit(at, act, *name);
            self.pen.one_of(PALETTE.len() + own.len(), PALETTE.len(), now == *c && named.is_empty());
        }
        for (k, (name, c)) in own.iter().enumerate() {
            let at = [x + 34.0 * (k % 6) as f32, y + 34.0 * (1 + k / 6) as f32, 30.0, 30.0];
            // a list of colours side by side
            let last = c.len() - 1;
            let part = 30.0 / c.len() as f32;
            for (n, c) in c.iter().enumerate() {
                let (a, b) = (if n == 0 { 3.0 } else { 0.0 }, if n == last { 3.0 } else { 0.0 });
                self.pen.corners([at[0] + part * n as f32, at[1], part, 30.0], [a, b, b, a], *c);
            }
            if named == name {
                self.pen.icon(Icon::Check, 17.0, at[0] + 15.0, at[1] + 15.0, WHITE);
            }
            self.pen.hit(at, self.put("colorLatex", json!(name)), name.as_str());
            self.pen.one_of(PALETTE.len() + own.len(), PALETTE.len(), named == name);
        }
        self.y += 50.0 + 34.0 * own.len().div_ceil(6) as f32;
    }
    fn tick(&mut self, text: &str, on: bool, act: Act) {
        self.pen.check(self.x + 11.0, self.y, 17.59, on);
        let to = self.pen.line(text, 14.4, grey(51), self.x + 33.6, self.y + 0.8 - 2.0 * (crate::maths::line(1.0) - 1.0), crate::pen::lines(14.4));
        self.pen.hit([self.x + 11.0, self.y, to - self.x - 11.0, 18.0], act, text);
        self.y += 17.59;
    }
}

/// how wide and high it became
#[allow(clippy::too_many_arguments)]
fn style(pen: &mut Pen, ui: &mut Ui, g: &mut Graph, doc: &Doc, id: &Id, column: usize, x: f32, y: f32) -> (f32, f32) {
    let Some(i) = doc.find(id) else { return (0.0, 0.0) };
    let Some(kind) = draws(g, doc, i) else { return (222.0, 40.0) };
    let base = if kind == Draws::Column { format!("columns/{column}/") } else { String::new() };
    let whole = (*doc.list[i]).clone();
    let e = if kind == Draws::Column { whole["columns"][column].clone() } else { whole.clone() };
    let own = own_colors(g);
    // (a picture is dragged by the point its middle is called after)
    let middle = (kind == Draws::Picture).then(|| middle_of(g, i)).flatten();
    let drags = whole["draggable"] == true && middle.is_some();
    let w = if kind != Draws::Picture { 222.0 } else if whole["clickableInfo"]["enabled"] == true || drags { 197.0 } else { 187.0 };
    let toggle = |key: &'static str, on: bool| Act::Put(id.clone(), path(&base, key), json!(!on));
    let b = crate::maths::line(1.0);
    let mut s = Sheet { pen, ui, id: id.clone(), base: &base, x: x - 1.0 + b, y: y + b, w, colored: false };
    let hidden = e["hidden"] == true;
    // a click on one of many can ask which one it was
    let many = match kind {
        Draws::Points => true,
        Draws::Shape => g.items[i].def.is_some_and(|d| matches!(g.defs[d as usize].ty, Ty::Polygons | Ty::Segments)),
        Draws::Picture => g.items[i].parts.iter().any(|p| matches!(g.defs[p.1 as usize].ty, Ty::Nums | Ty::Points)),
        _ => g.items[i].curve.as_ref().is_some_and(|c| c.parts.iter().any(|p| matches!(g.defs[p.0 as usize].ty, Ty::Nums | Ty::Points))),
    };
    let clicks = whole["clickableInfo"]["enabled"] == true;
    let clickable = |s: &mut Sheet, g: &mut Graph| {
        s.part();
        let title = if kind == Draws::Picture { grey(102) } else { BLACK };
        s.heading("Clickable", title, Some((clicks, Act::Put(id.clone(), "clickableInfo/enabled", if clicks { Json::Null } else { json!(true) }), "make clickable")));
        if clicks {
            let latex = whole["clickableInfo"]["latex"].as_str().unwrap_or("").to_string();
            let place = Place::new(id, "clickableInfo/latex");
            s.pen.line("On click:", 14.4, grey(102), s.x + 11.0, s.y + 8.26, 16.0);
            let (fx, y) = (s.x + 67.22, s.y + 8.0);
            let room = s.w - 79.22;
            let on = s.ui.focused(id, "clickableInfo/latex");
            field(s.pen, s.ui, place, &latex, 13.68, BLACK, fx + 2.0, y + 1.0, room - 4.0, [fx, y - 2.0, room, 24.0], "On Click");
            let wrong = g.items[i].parts.iter().find(|p| p.0 == "click").copied().is_some_and(|p| { g.ready(p.1); g.defs[p.1 as usize].error.is_some() });
            s.pen.rect(if on || wrong { [fx, y + 19.69, room, 2.0] } else { [fx, y + 20.69, room, 1.0] }, if on { BLUE } else if wrong { rgb(225, 88, 85) } else { ink(0.2) });
            s.y += 30.69;
            if many {
                let top = s.y + 5.6;
                let to = s.pen.line("Use ", 14.4, grey(80), s.x + 11.0, top, 17.0);
                let at = [to, top + 0.4, 40.98, 17.0];
                let act = Act::Index(id.clone());
                let over = s.ui.hover.as_ref() == Some(&act);
                s.pen.round(at, 4.0, if over { grey(238) } else { WHITE });
                s.pen.rim(at, [4.0; 4], 1.0, grey(212));
                s.pen.middle("index", 12.96, grey(69), at);
                s.pen.hit(at, act, "index");
                s.pen.line(" to reference the", 14.4, grey(80), to + 40.98, top, 17.0);
                s.pen.line("clicked index in the list.", 14.4, grey(80), s.x + 11.0, top + 17.28, 17.0);
                s.y += 39.56;
            }
            if kind == Draws::Picture {
                // other pictures while the mouse is on it, and while it is pressed
                let y = s.y + 27.0;
                for (k, (word, key)) in [("Hovered", "hoveredImage"), ("Depressed", "depressedImage")].into_iter().enumerate() {
                    let x = s.x + 16.0 + 75.0 * k as f32;
                    let own = whole["clickableInfo"][key].as_str();
                    let at = [x, y, 60.0, 60.0];
                    s.pen.round(at, 10.0, WHITE);
                    if let Some(&which) = s.ui.thumbs.get(own.or(e["image_url"].as_str()).unwrap_or("")) {
                        s.pen.mark(x, y, crate::glyphs::Ink::Tile { which, size: 60.0 }, [1.0, 1.0, 1.0, if own.is_some() || k == 1 { 1.0 } else { 0.5 }]);
                    }
                    s.pen.rim(at, [10.0; 4], 1.0, ink(0.2));
                    let act = Act::State(id.clone(), key);
                    s.pen.hit(at, act, if own.is_some() { format!("Change {word} Image") } else { format!("Add {word} Image") });
                    if own.is_some() {
                        let (cx, cy) = (x + 59.5, y + 2.5);
                        let act = Act::Put(id.clone(), if k == 0 { "clickableInfo/hoveredImage" } else { "clickableInfo/depressedImage" }, Json::Null);
                        s.pen.disc(cx, cy, 12.5, faint(grey(102), if s.ui.hover.as_ref() == Some(&act) { 1.0 } else { 0.6 }));
                        s.pen.icon(Icon::Clear, 14.0, cx, cy, WHITE);
                        s.pen.hit([cx - 12.5, cy - 12.5, 25.0, 25.0], act, format!("Remove {word} Image"));
                    }
                    s.pen.middle(word, 14.4, grey(102), [x - 5.0, y + 63.0, 75.0, 16.0]);
                }
                s.y += 107.0;
            }
        }
        s.y += 10.0;
    };
    // what a reader of the screen says, for things that can be used
    let described = |s: &mut Sheet| {
        s.part();
        let at = [s.x + 11.0, s.y + 10.0, s.w - 22.0, 43.19];
        let on = s.ui.focused(id, "description");
        let text = whole["description"].as_str().unwrap_or("").to_string();
        s.pen.rim(at, [3.0; 4], if on { 2.0 } else { 1.0 }, if on { BLUE } else { grey(187) });
        plain(s.pen, s.ui, doc, Place::new(id, "description"), &text, "Add screen reader label", 14.4, 16.0, at[0] + 8.0, at[1] + 7.0, at[2] - 16.0, at, "Add screen reader label");
        // the corner a browser has there
        for k in [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0] {
            s.pen.rect([at[0] + at[2] - 11.0 + k, at[1] + at[3] - 5.0 - k, 1.0, 1.0], grey(120));
            if k < 3.0 { s.pen.rect([at[0] + at[2] - 7.0 + k, at[1] + at[3] - 5.0 - k, 1.0, 1.0], grey(120)) }
        }
        s.y += 63.19;
    };
    match kind {
        Draws::Picture => {
            s.heading("Opacity", grey(102), None);
            let now = e["opacity"].as_str().and_then(|o| o.parse::<f64>().ok()).unwrap_or(1.0);
            for (k, o) in [0.2, 0.4, 0.6, 0.8, 1.0].into_iter().enumerate() {
                let (cx, cy) = (s.x + 25.5 + 34.0 * k as f32, s.y + 19.5);
                s.pen.disc(cx, cy, 14.5, WHITE);
                if let Some(&which) = s.ui.thumbs.get(e["image_url"].as_str().unwrap_or("")) {
                    s.pen.mark(cx, cy, crate::glyphs::Ink::Thumb { which, size: 29.0 }, [1.0, 1.0, 1.0, o as f32]);
                }
                s.pen.dent(cx, cy);
                if (now - o).abs() < 0.01 {
                    s.pen.icon(Icon::Check, 17.5, cx, cy, WHITE);
                }
                s.pen.hit([cx - 14.5, cy - 14.5, 29.0, 29.0], Act::Put(id.clone(), "opacity", if o == 1.0 { Json::Null } else { json!(o.to_string()) }), format!("opacity: {o}"));
            }
            s.y += 44.0;
            s.part();
            s.y += 10.0;
            let front = e["foreground"] == true;
            s.tick("Place behind graphs", !front, Act::Put(id.clone(), "foreground", if front { Json::Null } else { json!(true) }));
            s.y += 5.0;
            if g.items[i].parts.iter().find(|p| p.0 == "center").is_none_or(|p| g.defs[p.1 as usize].ty == Ty::Point) {
                s.tick("Draggable", drags, Act::Draggable(id.clone()));
            } else {
                s.y -= 5.0;
            }
            s.y += 10.0;
            clickable(&mut s, g);
            if clicks || drags { described(&mut s) }
        }
        Draws::Bars => s.colors(&e, &own),
        Draws::Chances => {
            s.colors(&e, &own);
            distribution(&mut s, &e, "PMF");
            clickable(&mut s, g);
            if clicks { described(&mut s) }
        }
        Draws::Line | Draws::Area | Draws::Shape | Draws::Path | Draws::Bell => {
            let lines = !hidden && e["lines"] != false;
            let act = toggle("lines", lines);
            s.title("Lines", Some((lines, act, "Lines visible")));
            if lines { s.lines(&e, kind != Draws::Area) } else { s.y += 10.0 }
            s.after(lines, &e, &own);
            if matches!(kind, Draws::Area | Draws::Shape | Draws::Path) {
                s.part();
                let fill = !hidden && if kind == Draws::Path { e["fill"] == true } else { e["fill"] != false };
                s.title("Fill", (kind != Draws::Area).then(|| (fill, toggle("fill", fill), "Fill visible")));
                if fill {
                    // (closer to its title than those of the lines)
                    s.y -= 3.0;
                    s.value(&e, Icon::Opacity, "fillOpacity", "0.4", "Fill Opacity");
                    s.y += 3.0;
                }
                s.y += 10.0;
                s.after(fill, &e, &own);
            }
            if kind == Draws::Bell { distribution(&mut s, &e, "PDF") }
            clickable(&mut s, g);
            if clicks { described(&mut s) }
        }
        Draws::Point | Draws::Points | Draws::Column | Draws::Dots => {
            // (one point is there or hidden; a hidden column says what it would show)
            let points = match kind { Draws::Point => !hidden, Draws::Column => e["points"] != false, _ => !hidden && e["points"] != false };
            let act = if kind == Draws::Point { Act::Put(id.clone(), "hidden", if points { json!(true) } else { Json::Null }) } else { toggle("points", points) };
            s.title("Points", Some((points, act, "Points visible")));
            if points {
                let top = s.y;
                s.value(&e, Icon::Opacity, "pointOpacity", "1", "Point Opacity");
                // (points of a table that can be dragged have one size)
                if kind != Draws::Column || !matches!(e["dragMode"].as_str(), Some("X" | "Y" | "XY")) {
                    s.value(&e, Icon::LineThickness, "pointSize", "8", "Point Size");
                }
                let now = point_style(&e);
                let all = [("Point", "POINT", Icon::Point), ("Open", "OPEN", Icon::PointOpen), ("Cross", "CROSS", Icon::PointCross), ("Square", "SQUARE", Icon::PointSquare), ("Plus", "PLUS", Icon::PointPlus),
                    ("Triangle", "TRIANGLE", Icon::PointTriangle), ("Diamond", "DIAMOND", Icon::PointDiamond), ("Star", "STAR", Icon::PointStar)];
                let mut chosen = None;
                for (k, (name, v, icon)) in all.into_iter().enumerate() {
                    let at = [s.x + s.w - 120.0 + 27.0 * (k % 4) as f32, top + 8.0 + 27.0 * (k / 4) as f32, 28.0, 28.0];
                    let r = [[3.0, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0, 3.0, 0.0, 0.0], [0.0, 0.0, 0.0, 3.0], [0.0; 4], [0.0; 4], [0.0, 0.0, 3.0, 0.0]][k];
                    let on = now == v;
                    if on {
                        s.pen.corners(at, r, PALE);
                        chosen = Some((at, r));
                    }
                    s.pen.rim(at, r, 1.0, grey(187));
                    s.pen.icon(icon, 24.0, at[0] + 14.0, at[1] + 14.0, if on { BLUE } else { grey(148) });
                    s.pen.hit(at, s.put("pointStyle", json!(v)), name);
                    s.pen.one_of(8, 4, on);
                }
                if let Some((at, r)) = chosen {
                    s.pen.rim(at, r, 1.0, BLUE);
                }
                s.y = top + 70.0;
                let rim = e["pointOutline"] == true;
                s.tick("Point outline", rim, toggle("pointOutline", rim));
            }
            s.y += 10.0;
            s.after(points, &e, &own);
            if kind == Draws::Dots {
                return (w, s.y + b - y);
            }
            if kind != Draws::Column {
                s.part();
                let label = e["showLabel"] == true;
                s.title("Label", Some((label, toggle("showLabel", label), "Label visible")));
                if label {
                    // without its point it has its own
                    if !points { s.value(&e, Icon::Opacity, "pointOpacity", "1", "Label Opacity") }
                    let top = s.y;
                    s.pen.line("A", 16.0, grey(148), s.x + 11.0, top + 13.0, 16.0);
                    s.value(&e, Icon::Dot, "labelSize", "1", "Label Size");
                    // the letter stands for the sign
                    let n = s.pen.marks.iter().rposition(|m| matches!(m.ink, crate::glyphs::Ink::Sign { icon: Icon::Dot, .. })).unwrap();
                    s.pen.marks[n].color = [0.0; 4];
                    s.value(&e, Icon::Angle, "labelAngle", "0", "Label Angle");
                    let degrees = doc.head["graph"]["degreeMode"] == true;
                    let angle = e["labelAngle"].as_str().unwrap_or("");
                    let end = s.pen.measure(if angle.is_empty() { "0" } else { angle }, 14.44).0;
                    s.pen.text(Face::Maths, if degrees { "°" } else { "rad" }, 13.0, ink(if angle.is_empty() { 0.3 } else { 0.65 }), s.x + 32.5 + end, s.y - 7.4);
                    // it turns as the label does
                    let turn = if angle.is_empty() { 0.0 } else { g.eval(angle).ok().map_or(0.0, |v| v.0.num().v()) };
                    let turn = if !turn.is_finite() { 0.0 } else if degrees { turn.to_radians() } else { turn };
                    let (sin, cos) = (turn as f32).sin_cos();
                    let by = -(turn.to_degrees() as f32).round();
                    let (cx, cy) = (s.x + 172.0, top + 42.0);
                    let (cy, now) = if points { (cy, e["labelOrientation"].as_str().unwrap_or("default")) } else { (cy - 31.6, e["labelOrientation"].as_str().filter(|o| *o != "default").unwrap_or("center")) };
                    let around = [("Default", "default", 0.0, 0.0), ("Above", "above", 0.0, -26.0), ("Above Right", "above_right", 26.0, -26.0), ("Right", "right", 26.0, 0.0), ("Below Right", "below_right", 26.0, 26.0),
                        ("Below", "below", 0.0, 26.0), ("Below Left", "below_left", -26.0, 26.0), ("Left", "left", -26.0, 0.0), ("Above Left", "above_left", -26.0, -26.0)];
                    for (name, v, dx, dy) in around {
                        let (px, py) = (cx + dx * cos + dy * sin, cy - dx * sin + dy * cos);
                        let act = s.put("labelOrientation", if v == "default" { Json::Null } else { json!(v) });
                        if v == "default" && now == "center" {
                            s.pen.turned(Icon::Needle, 29.0, px, py, by, grey(221));
                            s.pen.disc(px, py, 6.0, BLUE);
                        } else if v == "default" {
                            s.pen.turned(Icon::Needle, 29.0, px, py, by, grey(221));
                            s.pen.disc(px, py, 5.0, WHITE);
                            s.pen.ring(px, py, 5.0, 1.0, grey(187));
                        } else {
                            let c = if now == v { BLUE } else if s.ui.hover.as_ref() == Some(&act) { grey(68) } else if dx != 0.0 && dy != 0.0 { grey(226) } else { grey(187) };
                            s.pen.turned(Icon::ChevronLeft, 16.0, px, py, by + (-dy).atan2(-dx).to_degrees(), c);
                        }
                        s.pen.hit([px - 13.0, py - 13.0, 26.0, 26.0], act, name);
                    }
                    s.y = top + if points { 77.0 } else { 65.8 };
                    let rim = e["suppressTextOutline"] != true;
                    s.tick("Text outline", rim, Act::Put(id.clone(), path(&base, "suppressTextOutline"), if rim { json!(true) } else { Json::Null }));
                }
                s.y += 10.0;
                s.after(label, &e, &own);
            }
            let mut moved = false;
            if matches!(kind, Draws::Column | Draws::Points) {
                s.part();
                let lines = (!hidden || kind == Draws::Column) && e["lines"] == true;
                s.title("Lines", Some((lines, toggle("lines", lines), "Lines visible")));
                if lines { s.lines(&e, true) } else { s.y += 10.0 }
                s.after(lines, &e, &own);
            }
            if kind != Draws::Points {
                s.part();
                let mode = e["dragMode"].as_str().unwrap_or("AUTO");
                let moves = if kind == Draws::Point { dragged(g, i) } else { [matches!(mode, "X" | "XY"), matches!(mode, "Y" | "XY")] };
                let on = moves != [false; 2];
                moved = on;
                s.title("Drag", Some((on, s.put("dragMode", json!(if on { "NONE" } else { "XY" })), "Drag Enabled")));
                if on {
                    for (k, (name, v, icon, m)) in [("X", "X", Icon::MoveAcross, [true, false]), ("Y", "Y", Icon::MoveUpDown, [false, true]), ("X and Y", "XY", Icon::Move, [true, true])].into_iter().enumerate() {
                        let (cx, cy) = (s.x + 25.5 + 33.0 * k as f32, s.y + 18.5);
                        s.pen.disc(cx, cy, 14.5, if m == moves { BLACK } else { grey(153) });
                        s.pen.icon(icon, 19.25, cx, cy, WHITE);
                        s.pen.hit([cx - 14.5, cy - 14.5, 29.0, 29.0], s.put("dragMode", json!(v)), name);
                    }
                    s.y += 33.0;
                }
                s.y += 10.0;
            }
            if kind != Draws::Column {
                // (what is dragged can't be clicked)
                if !moved { clickable(&mut s, g) }
                if clicks || moved { described(&mut s) }
            } else if whole["regression"].is_null() {
                s.part();
                let at = [s.x + 11.0, s.y + 10.0, s.w - 22.0, 29.19];
                let act = Act::Regression(id.clone());
                let over = s.ui.hover.as_ref() == Some(&act);
                s.pen.button(at, over);
                s.pen.middle("Add Regression", 14.4, BLACK, at);
                s.pen.hit(at, act, "Add Regression");
                s.y += 49.19;
            }
        }
        Draws::Folder => {}
    }
    (w, s.y + b - y)
}
/// the name a picture's middle consists of, if it is a point of the graph
pub fn middle_of(g: &Graph, i: usize) -> Option<crate::parse::Name> {
    let d = g.items[i].parts.iter().find(|p| p.0 == "center")?.1;
    match g.defs[d as usize].ast.as_deref() {
        Some(crate::parse::Ast::Name(n)) if g.defs[*n as usize].ty == Ty::Point => Some(*n),
        _ => None,
    }
}
/// which ways a point can be dragged, also while it is hidden
fn dragged(g: &mut Graph, i: usize) -> [bool; 2] {
    let was = (std::mem::take(&mut g.items[i].hidden), std::mem::take(&mut g.items[i].label_only));
    let moves = g.moves(i);
    (g.items[i].hidden, g.items[i].label_only) = was;
    moves
}
/// what a distribution shows: how likely each value is, or all up to it
fn distribution(s: &mut Sheet, e: &Json, name: &str) {
    s.part();
    s.pen.line("Plot type:", 14.4, grey(51), s.x + 11.0, s.y + 15.0, 16.0);
    let summed = e["plotType"] == "cdf";
    let (own, all) = (s.put("plotType", Json::Null), s.put("plotType", json!("cdf")));
    let to = words(s.pen, s.ui, s.x + 85.7, s.y + 10.0, 26.0, 14.4, &[(name, name, own, !summed), ("CDF", "CDF", all, summed)]);
    s.pen.icon(Icon::Question, 14.4, to + 17.0, s.y + 23.0, grey(148));
    s.y += 46.0;
}
/// names of the graph that are a colour
fn own_colors(g: &mut Graph) -> Vec<(String, Vec<Color>)> {
    let mut all = vec![];
    for i in 0..g.items.len() {
        let Some(d) = g.items[i].def else { continue };
        let k = d as usize;
        // only what is known already: a menu doesn't work out a whole graph
        if !matches!(g.defs[k].ty, Ty::Color | Ty::Colors) || g.names.list[k].ends_with(' ') || g.defs[k].params.is_some() {
            continue;
        }
        g.fresh(d);
        let c = crate::rows::colors(&g.defs[k].val);
        if !c.is_empty() {
            all.push((g.names.list[k].clone(), c));
        }
        if all.len() >= 24 {
            break;
        }
    }
    all
}

// ---------------------------------------------------------------- the graph's settings

fn settings(pen: &mut Pen, ui: &mut Ui, g: &Graph, doc: &Doc, window: [f32; 2]) {
    let paper = doc.head["graph"].clone();
    let more = if ui.more { 96.59 } else { 0.0 };
    let high = 475.6 + more;
    let (x0, y0) = (window[0] - 344.0, 5.0);
    pen.popover([x0, y0, 290.0, high], None);
    // the arrow to the wrench
    for k in 0..8 {
        let k = k as f32;
        pen.rect([x0 + 289.0 + k, y0 + 11.0 + k, 1.0, 16.0 - 2.0 * k], WHITE);
        pen.rect([x0 + 290.0 + k, y0 + 11.0 + k, 1.0, 1.0], grey(187));
        pen.rect([x0 + 290.0 + k, y0 + 26.0 - k, 1.0, 1.0], grey(187));
    }
    let me: Id = "".into();
    let x = x0 + 10.0;
    let yes = |k: &str| paper[k] != false;
    let tick = |pen: &mut Pen, x: f32, y: f32, w: f32, size: f32, text: &str, on: bool, act: Act| {
        pen.check(x, y, w, on);
        let to = pen.line(text, size, BLACK, x + w + 5.0, y - 0.2, w);
        pen.hit([x, y, to - x, w], act, text);
    };
    let flip = |k: &'static str, on: bool| Act::Put(me.clone(), k, if on { json!(false) } else { Json::Null });
    pair(pen, ui, x, y0 + 10.0, [("A", 16.0, Act::Large(false), !ui.large, "Display size: default"), ("A", 22.4, Act::Large(true), ui.large, "Display size: large")]);
    tick(pen, x, y0 + 54.2, 17.59, 16.0, "Reverse contrast", ui.contrast, Act::Contrast);
    pen.rect([x, y0 + 83.0, 270.0, 1.0], LINE);
    // Braille has its line here in Desmos: everything below lies 26 higher
    let y = y0 - 26.0;
    let grid = yes("showGrid");
    tick(pen, x, y + 122.2, 17.59, 16.0, "Grid", grid, flip("graph/showGrid", grid));
    let polar = paper["polarMode"] == true;
    for (dx, on, icon, name) in [(38.0, !polar, Icon::PaperSquare, "Cartesian Grid"), (70.45, polar, Icon::PaperRound, "Polar Grid")] {
        let (cx, cy) = (x + dx, y + 156.0);
        pen.shadow([cx - 14.0, cy - 14.0, 28.0, 28.0], 14.0, 2.0, ink(0.2));
        pen.disc(cx, cy, 14.0, grey(if on { 102 } else { 249 }));
        pen.icon(icon, 26.0, cx, cy, if on { WHITE } else { grey(119) });
        pen.ring(cx, cy, 14.0, 1.5, grey(if on { 102 } else { 249 }));
        pen.hit([cx - 14.0, cy - 14.0, 28.0, 28.0], Act::Put(me.clone(), "graph/polarMode", if polar == (icon == Icon::PaperRound) { paper["polarMode"].clone() } else if polar { Json::Null } else { json!(true) }), name);
    }
    let arrows = paper["xAxisArrowMode"].as_str().is_some_and(|m| m != "NONE") || paper["yAxisArrowMode"].as_str().is_some_and(|m| m != "NONE");
    let to = if arrows { Json::Null } else { json!("BOTH") };
    tick(pen, x, y + 178.2, 17.59, 16.0, "Arrows", arrows, Act::PutAll(me.clone(), vec![("graph/xAxisArrowMode", to.clone()), ("graph/yAxisArrowMode", to)]));
    let numbers = yes("xAxisNumbers") || yes("yAxisNumbers") || yes("polarNumbers");
    let to = if numbers { json!(false) } else { Json::Null };
    tick(pen, x + 110.0, y + 122.0, 14.95, 13.6, "Axis Numbers", numbers, Act::PutAll(me.clone(), vec![("graph/xAxisNumbers", to.clone()), ("graph/yAxisNumbers", to.clone()), ("graph/polarNumbers", to)]));
    if grid {
        let fine = !(paper["xAxisMinorSubdivisions"] == 1 && paper["yAxisMinorSubdivisions"] == 1);
        let to = if fine { json!(1) } else { Json::Null };
        tick(pen, x + 110.0, y + 140.0, 14.95, 13.6, "Minor Gridlines", fine, Act::PutAll(me.clone(), vec![("graph/xAxisMinorSubdivisions", to.clone()), ("graph/yAxisMinorSubdivisions", to)]));
    }
    pen.rect([x, y + 208.0, 270.0, 1.0], LINE);
    for (k, (axis, show, name, label, step)) in [("X", "graph/showXAxis", "x", "graph/xAxisLabel", "graph/xAxisStep"), ("Y", "graph/showYAxis", "y", "graph/yAxisLabel", "graph/yAxisStep")].into_iter().enumerate() {
        let y = y + 209.0 + 80.8 * k as f32;
        let on = yes(&show[6..]);
        tick(pen, x, y + 20.3, 16.72, 15.2, &format!("{axis}-Axis"), on, flip(show, on));
        pen.hit([x, y + 15.2, 148.5, 17.0], flip(show, on), "");
        let at = [x + 148.5, y + 14.56, 121.5, 31.0];
        let place = Place::new("", label);
        let here = ui.focused("", label);
        pen.rim(at, [5.0; 4], if here { 2.0 } else { 1.0 }, if here { BLUE } else { ink(0.42) });
        let w = pen.width("Label", 12.92);
        pen.rect([x + 150.5, y + 14.0, w + 4.0, 3.0], WHITE);
        pen.line("Label", 12.92, grey(102), x + 152.5, y + 7.0, 15.0);
        let text = paper[&label[6..]].as_str().unwrap_or("").to_string();
        plain(pen, ui, doc, place, &text, &format!("e.g. “{name}”"), 13.68, 16.0, at[0] + 8.0, at[1] + 7.5, 106.0, at, &format!("{axis} Axis Label"));
        // limits as numbers, or as they are being typed
        let view = g.viewport;
        let side = |k: usize| { let v = view[k]; crate::rows::evaluated(short(v, view[k / 2 * 2 + 1] - view[k / 2 * 2]), 8) };
        let (min, max) = (side(2 * k), side(2 * k + 1));
        let paths = [["graph/viewport/xmin", "graph/viewport/xmax"], ["graph/viewport/ymin", "graph/viewport/ymax"]][k];
        let fy = y + 49.6;
        let to = x + small(pen, ui, Place::new("", paths[0]), &min, "", SMALL, x + 1.0, fy, 35.0, 24.2, &format!("{axis} Axis Minimum"));
        let l = pen.maths(&format!("\\le {name}\\le"), 18.4, BLACK, to - 3.0, fy);
        let to = to + l.set.end - 9.0;
        small(pen, ui, Place::new("", paths[1]), &max, "", SMALL, to, fy, 35.0, 24.2, &format!("{axis} Axis Maximum"));
        if paper[if k == 0 { "xAxisScale" } else { "yAxisScale" }] != "logarithmic" {
            pen.line("Step:", 13.6, grey(69), x + 201.23, fy + 3.0, 15.0);
            let now = paper[&step[6..]].as_f64().filter(|s| *s != 0.0).map_or(String::new(), |s| crate::rows::evaluated(s, 8));
            small(pen, ui, Place::new("", step), &now, "", SMALL, x + 234.0, fy - 0.4, 35.0, 24.2, &format!("{axis} Axis Step Size"));
        }
    }
    let y = y + 373.6;
    let c = grey(if ui.more { 102 } else { 148 });
    if ui.more {
        pen.icon(Icon::CaretDown, 13.68, x + 7.0, y + 14.0, c);
    } else {
        for k in 0..8 {
            pen.rect([x + 3.5 + k as f32, y + 7.0 + k as f32 * 0.9, 1.0, 14.0 - k as f32 * 1.8], c);
        }
    }
    pen.line("More Options", 15.2, BLACK, x + 18.0, y + 5.0, 17.0);
    pen.hit([x, y, 270.0, 22.0], Act::More, "More Options");
    if ui.more {
        pen.rect([x + 6.0, y + 22.0, 1.0, 96.6], ink(0.2));
        for (k, (axis, key)) in [("X-Axis:", "graph/xAxisScale"), ("Y-Axis:", "graph/yAxisScale")].into_iter().enumerate() {
            let y = y + 29.0 + 33.0 * k as f32;
            pen.line(axis, 14.4, BLACK, x + 17.0, y + 5.0, 16.0);
            let log = paper[&key[6..]] == "logarithmic";
            words(pen, ui, x + 67.6, y, 26.0, 14.4, &[("Linear", "Linear", Act::Put(me.clone(), key, Json::Null), !log), ("Logarithmic", "Logarithmic", Act::Put(me.clone(), key, json!("logarithmic")), log)]);
        }
        let locked = paper["userLockedViewport"] == true;
        tick(pen, x + 17.0, y + 94.0, 15.83, 14.4, "Lock Viewport", locked, Act::Put(me.clone(), "graph/userLockedViewport", if locked { Json::Null } else { json!(true) }));
        pen.icon(Icon::Question, 12.24, x + 139.2, y + 101.8, grey(148));
        pen.hit([x + 131.0, y + 92.0, 18.0, 20.0], Act::Nothing, "Learn more");
        pen.tip("Lock the viewport so that dragging and scrolling don't move the graph paper.");
    }
    let y = y + 32.0 + more;
    pen.rect([x, y, 270.0, 1.0], LINE);
    pen.line("Complex Mode", 16.0, BLACK, x, y + 11.0, 18.0);
    let on = paper["complex"] == true;
    let flipped = Act::Put(me.clone(), "graph/complex", if on { Json::Null } else { json!(true) });
    pen.switch(x + 235.0, y + 7.0, on, ui.hover.as_ref() == Some(&flipped));
    pen.hit([x + 235.0, y + 7.0, 40.0, 24.0], flipped, "Complex Mode");
    pen.rect([x, y + 39.0, 270.0, 1.0], LINE);
    let degrees = paper["degreeMode"] == true;
    pair(pen, ui, x, y + 50.0, [("Radians", 16.0, Act::Put(me.clone(), "graph/degreeMode", Json::Null), !degrees, "Radians"), ("Degrees", 16.0, Act::Put(me.clone(), "graph/degreeMode", json!(true)), degrees, "Degrees")]);
}
/// two large buttons of which one is dark
pub fn pair(pen: &mut Pen, ui: &Ui, x: f32, y: f32, all: [(&str, f32, Act, bool, &str); 2]) {
    for (k, (word, size, act, on, name)) in all.into_iter().enumerate() {
        let at = [x + 134.5 * k as f32, y, 135.5, 36.0];
        let r = if k == 0 { [3.0, 0.0, 0.0, 3.0] } else { [0.0, 3.0, 3.0, 0.0] };
        if on { pen.corners(at, r, ink(0.65)) } else if ui.hover.as_ref() == Some(&act) { pen.corners(at, r, ink(0.05)) }
        pen.rim(at, r, 1.0, ink(if on { 0.65 } else { 0.42 }));
        pen.middle(word, size, if on { WHITE } else { BLACK }, at);
        pen.hit(at, act, name);
    }
}
/// with as many digits as can be seen
pub fn short(v: f64, wide: f64) -> f64 {
    let places = (5.0 - wide.abs().max(1e-300).log10().floor()).clamp(0.0, 300.0) as usize;
    format!("{v:.places$}").parse().unwrap_or(v)
}

// ---------------------------------------------------------------- words

pub const KEYS: [(&str, &str); 18] = [
    ("Undo", "Ctrl + Z"), ("Redo", "Ctrl + Y, Ctrl + Shift + Z"), ("New graph", "Ctrl + Alt + N"), ("Save", "Ctrl + S"), ("Save as", "Ctrl + Shift + S"), ("Open a graph", "Ctrl + O"),
    ("Search expressions", "Ctrl + F"), ("New expression", "Ctrl + Alt + X"), ("New table", "Ctrl + Alt + T"), ("New folder", "Ctrl + Alt + F"), ("New note", "Ctrl + Alt + O"),
    ("Edit list mode", "Ctrl + Alt + D"), ("Hide or show the list", "Ctrl + Alt + P"), ("Graph settings", "Ctrl + Alt + G"), ("Zoom in", "Ctrl + Alt + ="),
    ("Zoom out", "Ctrl + Alt + -"), ("Default zoom", "Ctrl + Alt + 0"), ("This list", "Ctrl + /")];

fn keys(pen: &mut Pen, ui: &Ui, [w, h]: [f32; 2]) {
    let (wide, high) = (460.0f32.min(w - 20.0), (74.0 + 24.0 * KEYS.len() as f32).min(h - 20.0));
    let (x, y) = ((w - wide) / 2.0, (h - high) / 2.0);
    pen.rect([0.0, 0.0, w, h], ink(0.35));
    pen.hit([0.0, 0.0, w, h], Act::CloseMenu, "");
    pen.popover([x, y, wide, high], None);
    pen.line("Keyboard Shortcuts", 20.0, BLACK, x + 24.0, y + 18.0, 24.0);
    pen.icon(Icon::Clear, 18.4, x + wide - 24.0, y + 24.0, ink(if ui.hover == Some(Act::CloseMenu) { 0.6 } else { 0.2 }));
    pen.hit([x + wide - 44.0, y + 4.0, 40.0, 40.0], Act::CloseMenu, "Close");
    pen.frame(Some([x, y + 50.0, wide, high - 56.0]));
    for (k, (what, how)) in KEYS.iter().enumerate() {
        let y = y + 54.0 + 24.0 * k as f32;
        if k % 2 == 0 {
            pen.rect([x + 14.0, y, wide - 28.0, 24.0], grey(247));
        }
        pen.line(what, 14.4, BLACK, x + 24.0, y, 24.0);
        let t = pen.width(how, 14.4);
        pen.line(how, 14.4, grey(102), x + wide - 24.0 - t, y, 24.0);
    }
    pen.frame(None);
}

fn ask(pen: &mut Pen, ui: &Ui, [w, h]: [f32; 2]) {
    pen.rect([0.0, 0.0, w, h], ink(0.35));
    pen.hit([0.0, 0.0, w, h], Act::Nothing, "");
    let (wide, high) = (400.0f32.min(w - 20.0), 148.0);
    let (x, y) = ((w - wide) / 2.0, ((h - high) / 2.5).max(10.0));
    pen.popover([x, y, wide, high], None);
    pen.line("Save your changes?", 20.0, BLACK, x + 22.0, y + 20.0, 24.0);
    pen.line("This graph has changes that are not saved.", 14.4, grey(80), x + 22.0, y + 54.0, 18.0);
    let mut to = x + wide - 20.0;
    for (word, act, blue) in [("Save", Act::Save, true), ("Don't save", Act::Drop, false), ("Cancel", Act::Stay, false)] {
        let bw = pen.width(word, 16.0) + 30.0;
        let at = [to - bw, y + high - 54.0, bw, 36.0];
        let over = ui.hover.as_ref() == Some(&act);
        if blue { pen.blue_button(at, over) } else { pen.button(at, over) }
        pen.middle(word, 16.0, if blue { WHITE } else { BLACK }, at);
        pen.hit(at, act, word);
        to -= bw + 10.0;
    }
}

/// a black box with words, beside or below what they are about
pub fn tip(pen: &mut Pen, text: &str, at: Rect, how: Tip, [w, _]: [f32; 2]) {
    let size = 14.0;
    let lines = crate::edit::wrap(pen.g, text, size, if how == Tip::Error { 180.0 } else { 236.0 });
    let wide = lines.iter().map(|l| pen.width(text[l.0..l.1].trim_end(), size)).fold(0.0, f32::max) + 16.0;
    let high = 15.4 * lines.len() as f32 + 9.0;
    let below = how != Tip::Left;
    let (cx, cy) = (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0);
    let dark = if how == Tip::Error { grey(102) } else { BLACK };
    let (x, y) = if below { ((cx - wide / 2.0).clamp(4.0, (w - wide - 4.0).max(4.0)), at[1] + at[3] + 5.0) } else { (at[0] - wide - 8.0, cy - high / 2.0) };
    pen.round([x, y, wide, high], 4.0, dark);
    for k in 0..5 {
        let k = k as f32;
        if below { pen.rect([cx - 1.0 - k, y - 5.0 + k, 2.0 + 2.0 * k, 1.0], dark) } else { pen.rect([x + wide + 4.0 - k, cy - 1.0 - k, 1.0, 2.0 + 2.0 * k], dark) }
    }
    for (k, l) in lines.iter().enumerate() {
        pen.line(text[l.0..l.1].trim_end(), size, WHITE, x + 8.0, y + 4.5 + 15.4 * k as f32, 15.4);
    }
}
pub fn toast(pen: &mut Pen, text: &str, left: f32, [w, h]: [f32; 2]) {
    let wide = pen.width(text, 15.2) + 32.0;
    let at = [left + (w - left - wide) / 2.0, h - 64.0, wide, 40.0];
    pen.shadow(at, 5.0, 10.0, ink(0.3));
    pen.round(at, 5.0, grey(51));
    pen.middle(text, 15.2, WHITE, at);
}
