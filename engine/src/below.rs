//! What stands below a formula in the list besides plain values: names of arguments, what a click does, distributions, tests, statistics,
//! plots of data and regressions, with their buttons and fields. The numbers come from `shown.rs`.
use crate::field::Field;
use crate::glyphs::Icon;
use crate::graph::Kind;
use crate::models;
use crate::panel::Ui;
use crate::scene::color_of;
use crate::parse::Ast;
use crate::pen::*;
use crate::rows::{small, Row, SMALL};
use crate::shown::{Below, Range, Table, Tails, Tested};
use serde_json::{json, Value as Json};

const TITLE: Color = [0.4, 0.4, 0.4, 1.0];
const SOFT: f32 = 0.6;
/// numbers and names in small print
const TINY: f32 = 14.72;
const DARK: Color = [69.0 / 255.0, 69.0 / 255.0, 69.0 / 255.0, 1.0];

/// buttons in a row that share their edges, each so wide; where they end
fn choice(pen: &mut Pen, ui: &Ui, x: f32, y: f32, high: f32, all: Vec<(&str, f32, Act, bool)>) -> f32 {
    let count = all.len();
    let (mut at, mut on_top) = (x, None);
    for (k, (name, w, act, on)) in all.into_iter().enumerate() {
        let r = [at, y, w, high];
        let (a, b) = (if k == 0 { 3.0 } else { 0.0 }, if k + 1 == count { 3.0 } else { 0.0 });
        let corners = [a, b, b, a];
        if on {
            pen.corners(r, corners, faint(BLUE, 0.25));
            on_top = Some((r, corners));
        } else if ui.hover.as_ref() == Some(&act) {
            pen.corners(r, corners, ink(0.05));
        }
        pen.rim(r, corners, 1.0, grey(187));
        pen.middle(name, 13.6, if on { BLUE } else { ink(0.85) }, [at, y + (high - 15.0) / 2.0, w, 15.0]);
        pen.hit(r, act, name);
        at += w - 1.0;
    }
    if let Some((r, corners)) = on_top {
        pen.rim(r, corners, 1.0, BLUE);
    }
    at + 1.0
}

/// a name in which formulas stand between dollars; where it ends
fn mixed(pen: &mut Pen, text: &str, size: f32, maths: f32, color: Color, mut x: f32, y: f32, high: f32) -> f32 {
    for (k, part) in text.split('$').enumerate().filter(|p| !p.1.is_empty()) {
        x = if k % 2 == 1 { x + pen.maths(part, maths, color, x, y + (high - maths - 4.0) / 2.0).set.end } else { pen.line(part, size, color, x, y, high) };
    }
    x
}
fn mixed_width(pen: &mut Pen, text: &str, size: f32, maths: f32) -> f32 {
    text.split('$').enumerate().map(|(k, part)| if k % 2 == 1 { pen.measure(part, maths).0 } else { pen.width(part, size) }).sum()
}

/// names at the left, values at the right with a button that puts each into the list; how large it is
pub fn values_table(pen: &mut Pen, ui: &Ui, id: &Id, x: f32, y: f32, all: &[[String; 3]]) -> [f32; 2] {
    let y = y - 0.7;
    let left = all.iter().map(|l| mixed_width(pen, &l[0], 14.4, SMALL)).fold(0.0, f32::max) + 12.0;
    let right = all.iter().map(|l| pen.measure(&l[1], SMALL).0).fold(0.0, f32::max) + 38.0;
    let size = [left + right + 3.0, 30.2 * all.len() as f32 + 1.0];
    pen.rect([x, y, size[0], size[1]], grey(187));
    for (k, [name, value, export]) in all.iter().enumerate() {
        let top = y + 1.0 + 30.2 * k as f32;
        pen.rect([x + 1.0, top, left, 29.2], grey(221));
        pen.rect([x + 2.0 + left, top, right, 29.2], WHITE);
        mixed(pen, name, 14.4, SMALL, BLACK, x + 6.6, top, 29.2);
        put_value(pen, value, SMALL, BLACK, x + left + 8.0, top + 5.0);
        exported(pen, ui, id, x + 2.0 + left + right - 15.5, top + 14.6, export);
    }
    size
}
/// the button that puts a value into the list, its middle there
fn exported(pen: &mut Pen, ui: &Ui, id: &Id, x: f32, y: f32, latex: &str) {
    let act = Act::Export(id.clone(), latex.into());
    let over = ui.hover.as_ref() == Some(&act);
    if over {
        pen.round([x - 14.0, y - 14.0, 28.0, 28.0], 3.0, ink(0.05));
    }
    pen.icon(Icon::Insert, 15.2, x, y, ink(if over { 0.8 } else { 0.4 }));
    pen.hit([x - 14.0, y - 14.0, 28.0, 28.0], act, "Export to the expression list");
    pen.tip("Export to the expression list");
}
/// "undefined" is a word, the rest a formula; where it ends
fn put_value(pen: &mut Pen, latex: &str, size: f32, color: Color, x: f32, y: f32) -> f32 {
    if latex.contains("undefined") { pen.line("undefined", size * 0.87, color, x, y + 1.0, size + 2.0) } else { x + pen.maths(latex, size, color, x, y).set.end }
}
fn value_width(pen: &mut Pen, latex: &str, size: f32) -> f32 {
    if latex.contains("undefined") { pen.width("undefined", size * 0.87) } else { pen.measure(latex, size).0 }
}

/// a line through these points, as dots so near to each other that they are one
fn stroke(pen: &mut Pen, x: f32, y: f32, high: f32, line: &[[f32; 2]], width: f32, color: Color) {
    pen.frame(Some([x, y, line.last().map_or(0.0, |p| p[0]), high]));
    let mut left = 0.0;
    for p in line.windows(2) {
        let [[ax, ay], [bx, by]] = [p[0], p[1]];
        let long = (bx - ax).hypot(by - ay);
        while left < long {
            let t = left / long;
            pen.disc(x + ax + (bx - ax) * t, y + ay + (by - ay) * t, width / 2.0, color);
            left += 0.6;
        }
        left -= long;
    }
    pen.frame(None);
}

impl Row<'_, '_> {
    fn over(&self, act: &Act) -> bool {
        self.ui.hover.as_ref() == Some(act)
    }
    fn put_part(&self, path: &'static str, v: Json) -> Act {
        Act::Put(self.id.clone(), path, v)
    }
    /// the title of a part that can be opened
    fn fold(&mut self, title: &str, x: f32, y: f32, open: bool, act: Act) {
        let c = if self.over(&act) { ink(0.75) } else { TITLE };
        if open { self.pen.icon(Icon::CaretDown, 12.8, x + 6.4, y + 7.7, TITLE) } else { self.pen.icon(Icon::CaretRight, 12.8, x + 5.4, y + 9.2, grey(187)) }
        let to = self.pen.line(title, 16.0, c, x + 15.0, y - 0.2, 18.0);
        self.pen.hit([x, y, to - x, 18.0], act, title);
    }
    fn capitals(&mut self, text: &str, size: f32, x: f32, y: f32) {
        self.pen.line(text, size, ink(SOFT), x, y, size + 1.1);
    }
    /// a small field, what it shows while it is empty, and red below it if its content is in error; how wide it is
    fn part(&mut self, path: &str, or: &str, x: f32, y: f32, bad: bool, name: &str) -> f32 {
        let mut e = self.json();
        for k in path.split('/') { e = &e[k] }
        let latex = e.as_str().unwrap_or("").to_string();
        let place = Place { id: self.id.clone(), path: path.into() };
        let w = small(&mut self.pen, self.ui, place, &latex, or, SMALL, x, y, 37.0, 24.2, name);
        if bad {
            self.pen.rect([x + 1.0, y + 22.2, w - 2.0, 2.0], crate::rows::WRONG);
        }
        w
    }
    /// a part that can't be read, or is no number
    fn wrong(&mut self, part: &str) -> bool {
        let Some(d) = self.g.items[self.i].parts.iter().find(|p| p.0 == part).map(|p| p.1) else { return false };
        self.used.push((d, true));
        self.g.ready(d);
        self.g.defs[d as usize].error.is_some()
    }

    /// "Run b -> b+1 on click", with a pencil that opens the menu; how high it is
    pub fn on_click(&mut self, left: f32, right: f32, y: f32) -> f32 {
        let latex = self.json()["clickableInfo"]["latex"].as_str().unwrap_or("").to_string();
        if self.json()["clickableInfo"]["enabled"] != true || latex.is_empty() {
            return 0.0;
        }
        let (size, small, line) = (self.z(13.6, 17.0), self.z(15.64, 20.4), self.z(15.0, 19.0));
        let (wide, high) = self.pen.measure(&latex, small);
        let run = self.pen.width("Run ", size);
        let end = self.pen.width(" on click ", size);
        let pencil = |r: &mut Self, x: f32, y: f32| {
            let act = Act::Edit(r.id.clone());
            let c = ink(if r.over(&act) { 0.7 } else { 0.42 });
            r.pen.icon(Icon::Pencil, size, x + size / 2.0, y + line / 2.0, c);
            r.pen.hit([x - 3.0, y - 3.0, size + 6.0, line + 6.0], act, "Edit Action");
        };
        if left + run + wide + end + size <= right {
            let top = y + high / 2.0 - line / 2.0 - 0.6;
            let x = self.pen.line("Run ", size, TITLE, left, top, line);
            self.pen.maths(&latex, small, TITLE, x, y);
            let x = self.pen.line(" on click ", size, TITLE, x + wide, top, line);
            pencil(self, x, top);
            high
        } else {
            self.pen.line("Run", size, TITLE, left, y, line);
            self.pen.frame(Some([left, y + line, right - left, high]));
            let set = self.pen.still(&latex, small, TITLE, right - left);
            self.pen.put(&set, left, y + line);
            self.pen.frame(None);
            let x = self.pen.line("on click ", size, TITLE, left, y + line + high, line);
            pencil(self, x, y + line + high);
            2.0 * line + high
        }
    }

    /// "mean, stdev = 1" below the arguments of a function; whether there are any
    pub fn arguments(&mut self, left: f32, b: f32) -> bool {
        let all = self.g.inputs(self.i);
        let mut x = left + 2.0;
        for (k, (name, usual)) in all.iter().enumerate() {
            x = self.pen.line(name, 12.8, TITLE, x, b - 9.0, 15.0);
            if let Some(v) = usual {
                x = self.pen.line(&format!(" = {v}"), 12.8, ink(SOFT), x + 0.27, b - 9.0, 15.0);
            }
            if k + 1 < all.len() {
                x = self.pen.line(", ", 12.8, TITLE, x, b - 9.0, 15.0) + 1.44;
            }
        }
        !all.is_empty()
    }

    /// the sign of an item that draws a distribution or data
    pub fn plot_sign(&mut self) -> Option<(Icon, f32)> {
        let item = &self.g.items[self.i];
        let d = item.def.filter(|&d| self.g.defs[d as usize].params.is_none())?;
        let name = match self.g.defs[d as usize].ast.as_deref() {
            Some(Ast::Extra(f, _)) => crate::extra::ALL[*f as usize].name.to_string(),
            Some(Ast::Foreign(n, _)) if item.kind == Kind::Plot => n.clone(),
            _ => return None,
        };
        Some((match &name[..] {
            "histogram" => Icon::Histogram,
            "dotplot" => match self.json()["pointStyle"].as_str() { Some("OPEN") => Icon::DotsOpen, Some("CROSS") => Icon::DotsCross, _ => Icon::Dots },
            "boxplot" => Icon::Boxplot,
            "binomialdist" | "poissondist" | "geodist" | "discretedist" => Icon::BellDots,
            n if n.ends_with("dist") => Icon::Bell,
            _ => return None,
        }, 35.0))
    }

    /// all of it from `y` on; where it ends
    pub fn below(&mut self, what: Below, left: f32, right: f32, y: f32) -> Option<f32> {
        let i = self.i;
        if !matches!(what, Below::Nothing) {
            let of = self.g.items[i].def.into_iter().chain(self.g.items[i].parts.iter().map(|p| p.1)).collect::<Vec<_>>();
            self.used.extend(of.into_iter().map(|d| (d, true)));
        }
        let open = |s: &Self, k: &str| s.json()["inference"][k]["show"] == true;
        Some(match what {
            Below::Nothing => return self.settings_of_plot(left, y),
            Below::Words(_) | Below::Values(..) => return None,
            Below::Matrix(rows) => {
                let latex = format!("\\begin{{bmatrix}}{}\\end{{bmatrix}}", rows.iter().map(|r| r.join("&")).collect::<Vec<_>>().join("\\\\"));
                let size = self.z(17.48, 22.8);
                let l = Field::new(&latex).lay(self.pen.g, size, BLACK, f32::MAX, false).set;
                let w = (l.end + 12.0).min(right - left - 24.56);
                let at = [right - w, y - 4.0, w, l.height + 6.0];
                self.pen.round(at, 4.0, grey(245));
                self.pen.rim(at, [4.0; 4], 1.0, EDGE);
                self.pen.frame(Some(at));
                self.pen.put(&l, at[0] + 6.0, at[1] + 4.0);
                self.pen.frame(None);
                let foot = self.pen.foot("=", size);
                self.pen.maths("=", size, ink(0.55), at[0] - self.z(24.56, 30.81), at[1] + 4.0 + l.foot - foot);
                y + at[3] - 4.0
            }
            Below::Interval(ends) => self.interval(left, y + 8.0, &ends, "") + 5.0,
            Below::Test(t) => {
                let y = self.tails(left, y, &t);
                self.test(left, y, &t) + 5.0
            }
            Below::Sample { interval, test, against, usual } => {
                let mut y = y;
                let on = open(self, "confidence");
                let act = self.put_part("inference/confidence/show", if on { Json::Null } else { json!(true) });
                self.fold("Confidence Interval", left, y, on, act);
                y += crate::pen::lines(16.0);
                if on {
                    let from = y;
                    self.pen.line("Confidence level:", 14.4, ink(SOFT), left + 17.0, y + 4.0, 16.0);
                    let level = self.json()["inference"]["confidence"]["confidenceLevel"].as_str().map_or(Some(0.95), |l| l.parse::<f64>().ok());
                    let bad = self.wrong("level") || level.is_some_and(|l| !(0.0..=1.0).contains(&l));
                    self.part("inference/confidence/confidenceLevel", "0.95", left + 17.0 + 116.0, y, bad, "Confidence Level");
                    if let Some(ends) = interval {
                        self.interval(left + 17.0, y + 33.0, &ends, "");
                        y += 88.0;
                    } else {
                        y += 29.0;
                    }
                    self.pen.rect([left + 6.0, from - 3.0, 1.0, y - from + 3.0], grey(187));
                }
                y += 5.0;
                let on = open(self, "significance");
                let act = self.put_part("inference/significance/show", if on { Json::Null } else { json!(true) });
                self.fold("Hypothesis Test", left, y, on, act);
                y += crate::pen::lines(16.0);
                if on {
                    let from = y;
                    let to = self.pen.line("Null hypothesis:", 14.4, ink(SOFT), left + 17.0, y + 5.0, 16.0);
                    let l = self.pen.maths(&against, 16.56, BLACK, to + 5.75, y + 1.0);
                    let bad = self.wrong("against");
                    self.part("inference/significance/hypothesis", usual, to + 5.75 + l.set.end - 5.0, y, bad, "Null Hypothesis");
                    y += 27.2;
                    if let Some(t) = test {
                        y = self.tails(left + 17.0, y, &t);
                        y = self.test(left + 17.0, y, &t);
                    }
                    y += 5.0;
                    self.pen.rect([left + 6.0, from - 3.0, 1.0, y - from + 3.0], grey(187));
                }
                y
            }
            Below::Counts { table, test, totals_differ } => {
                let mut y = y;
                let on = self.json()["inference"]["chiSquare"]["showTable"] == true;
                let act = Act::PutAll(self.id.clone(), if on { vec![("inference/chiSquare/showTable", Json::Null)] } else { vec![("inference/chiSquare/showTable", json!(true)), ("inference/chiSquare/showExpected", json!(true))] });
                self.fold("Observed (Expected)", left, y, on, act);
                y += crate::pen::lines(16.0);
                if on {
                    let to = self.counts(left + 17.0, right, y + 2.0, &table);
                    self.pen.rect([left + 6.0, y - 3.0, 1.0, to - y + 3.0], grey(187));
                    y = to;
                }
                y += 5.0;
                let on = open(self, "significance");
                let act = if on { self.put_part("inference/significance/show", Json::Null) } else { Act::PutAll(self.id.clone(), vec![("inference/significance", json!({ "tails": "outer", "hypothesis": "", "show": true }))]) };
                self.fold("Hypothesis Test", left, y, on, act);
                y += crate::pen::lines(16.0);
                if on {
                    let from = y;
                    if let Some(t) = test {
                        y = self.test(left + 17.0, y + 5.0, &t) + 5.0;
                    }
                    self.pen.rect([left + 6.0, from - 3.0, 1.0, y - from + 3.0], grey(187));
                }
                if totals_differ {
                    self.pen.icon(Icon::Warning, 14.0, left + 7.0, y + 13.0, rgb(230, 107, 60));
                    self.pen.line("Expected and observed totals don't match.", 13.6, ink(SOFT), left + 18.0, y + 5.0, 16.0);
                    y += 21.0;
                }
                y
            }
            Below::Stats { lines, five, marks } => {
                let data = self.arguments_text();
                let all: Vec<[String; 3]> = lines.iter().zip(["count", "mean", "median", "stdev", "stdevp"]).map(|(l, f)| [l.0.clone(), l.1.clone(), format!("\\operatorname{{{f}}}{data}")]).collect();
                let id = self.id.clone();
                let mut y = y + values_table(&mut self.pen, self.ui, &id, left, y, &all)[1] + 10.0;
                let on = self.json()["showSummary"] == true;
                let act = self.put_part("showSummary", if on { Json::Null } else { json!(true) });
                self.fold("Five Number Summary", left, y, on, act);
                y += crate::pen::lines(16.0);
                if on {
                    let from = y;
                    self.little_box(left + 17.0, y + 5.0, &five, &marks);
                    let inner = data.trim_start_matches("\\left(").trim_end_matches("\\right)").to_string();
                    let calls = [format!("\\min{data}"), format!("\\operatorname{{quartile}}\\left({inner},1\\right)"), format!("\\operatorname{{median}}{data}"), format!("\\operatorname{{quartile}}\\left({inner},3\\right)"), format!("\\max{data}")];
                    let all: Vec<[String; 3]> = five.iter().zip(calls).map(|(l, c)| [l.0.clone(), l.1.clone(), c]).collect();
                    y += 80.0;
                    y += values_table(&mut self.pen, self.ui, &id, left + 17.0, y, &all)[1] + 5.0;
                    self.pen.rect([left + 6.0, from - 3.0, 1.0, y - from + 3.0], grey(187));
                    y += 5.0;
                }
                y
            }
            Below::Spread { summary, sample, range } => {
                let mut y = y;
                let on = range.is_some();
                let act = self.put_part("cdf/show", if on { Json::Null } else { json!(true) });
                self.fold("Cumulative Probability", left, y, on, act);
                y += crate::pen::lines(16.0);
                if let Some(r) = range {
                    let to = self.range(left + 17.0, y, &r);
                    self.pen.rect([left + 6.0, y - 3.0, 1.0, to - y + 3.0], grey(187));
                    y = to;
                }
                y += 5.0;
                let on = self.json()["showSummary"] == true;
                let act = self.put_part("showSummary", if on { Json::Null } else { json!(true) });
                self.fold("Summary", left, y, on, act);
                y += crate::pen::lines(16.0);
                if on {
                    let from = y;
                    let mut all: Vec<[String; 3]> = summary.iter().zip(["mean", "median", "stdev", "var"]).map(|(l, f)| [l.0.clone(), l.1.clone(), format!("\\operatorname{{{f}}}\\left(@\\right)")]).collect();
                    // of the list, not of the distribution made of it
                    let data = self.arguments_text();
                    all.extend(sample.iter().zip(["count", "stdev"]).map(|(l, f)| [l.0.clone(), l.1.clone(), format!("\\operatorname{{{f}}}{data}")]));
                    let id = self.id.clone();
                    y += 1.0 + values_table(&mut self.pen, self.ui, &id, left + 17.0, y + 1.0, &all)[1];
                    self.pen.rect([left + 6.0, from - 3.0, 1.0, y - from + 3.0], grey(187));
                    y += 9.0;
                }
                y
            }
            Below::Fit { parameters, statistics, residuals, offers_log } => self.found(left, y, &parameters, &statistics, residuals, offers_log),
        })
    }
    /// "\left(L\right)": what the function of this item is called with
    fn arguments_text(&self) -> String {
        let l = self.json()["latex"].as_str().unwrap_or("");
        l.find("\\left(").or(l.find('(')).map_or(String::new(), |at| l[at..].trim().to_string())
    }

    /// what can be chosen for a histogram, a dot plot, a box plot
    fn settings_of_plot(&mut self, left: f32, y: f32) -> Option<f32> {
        if self.g.items[self.i].kind != Kind::Plot {
            return None;
        }
        let d = self.g.items[self.i].def?;
        self.used.push((d, true));
        let Some(Ast::Foreign(name, _)) = self.g.defs[d as usize].ast.as_deref() else { return None };
        let name = name.clone();
        let x = left + 2.0;
        let how = self.json()["vizProps"].clone();
        Some(match &name[..] {
            "histogram" => {
                // (their letters and edges are whole pixels of the screen)
                let more = crate::pen::lines(10.88) - 12.0;
                let under = 2.0 * crate::maths::thin() - 2.0;
                self.capitals("BAR HEIGHTS", 10.88, x, y + 0.5);
                self.pen.icon(Icon::Question, 10.88, x + 82.21, y + 5.5, ink(0.6));
                self.pen.hit([x + 75.0, y - 1.5, 14.5, 14.5], Act::Link("https://help.desmos.com/hc/en-us/articles/360022405991".into()), "Help");
                let mode = how["histogramMode"].as_str().unwrap_or("count");
                let one = |n: &'static str, v: &str| (n, 65.0, self.put_part("vizProps/histogramMode", if v == "count" { Json::Null } else { json!(v) }), mode == v);
                let all = vec![one("Count", "count"), one("Relative", "relative"), one("Density", "density")];
                choice(&mut self.pen, self.ui, x, y + 16.0 + more, 25.0, all);
                self.capitals("BIN ALIGNMENT", 10.88, x, y + 46.5 + more + under);
                let at = how["binAlignment"] == "left";
                let one = |n: &'static str, v: bool| (n, 65.0, self.put_part("vizProps/binAlignment", if v { json!("left") } else { Json::Null }), at == v);
                let all = vec![one("Center", false), one("Left", true)];
                choice(&mut self.pen, self.ui, x, y + 62.0 + 2.0 * more + under, 25.0, all);
                y + 97.0 + 2.0 * more + 2.0 * under
            }
            "boxplot" => {
                self.capitals("DISPLAY PROPERTIES", 10.88, x, y + 1.0);
                self.pen.line("Offset:", 14.28, BLACK, x, y + 18.4, 16.0);
                let bad = self.wrong("offset");
                self.part("vizProps/axisOffset", "1", x + 51.8, y + 16.0, bad, "Offset");
                self.pen.line("Height:", 14.28, BLACK, x + 98.8, y + 18.4, 16.0);
                let bad = self.wrong("breadth");
                self.part("vizProps/breadth", "1", x + 154.1, y + 16.0, bad, "Height");
                let on = how["showBoxplotOutliers"] != false;
                self.pen.check(x, y + 46.7, 14.95, on);
                let to = self.pen.line("Show Outliers as Dots", 14.28, BLACK, x + 19.95, y + 46.2, 16.0);
                let act = self.put_part("vizProps/showBoxplotOutliers", if on { json!(false) } else { Json::Null });
                self.pen.hit([x, y + 44.0, to - x, 20.0], act, "Show Outliers as Dots");
                y + 67.2
            }
            "dotplot" => y + 5.0,
            _ => return None,
        })
    }

    // ---------------------------------------------------------------- tests

    /// "Tails: Left Both Right"; where it ends
    fn tails(&mut self, x: f32, y: f32, t: &Tested) -> f32 {
        if !t.tails {
            return y;
        }
        self.pen.line("Tails:", 14.4, ink(SOFT), x, y + 3.5, 16.0);
        let now = self.json()["inference"]["significance"]["tails"].as_str().unwrap_or("outer").to_string();
        let all = [("Left", 36.69, "left"), ("Both", 41.98, "outer"), ("Right", 45.75, "right")].map(|(n, w, v)| (n, w, self.put_part("inference/significance/tails", json!(v)), now == v));
        choice(&mut self.pen, self.ui, x + 38.56, y, 23.0, all.into());
        y + 32.0 - 1.0
    }
    /// the box a small drawing stands in, with the button for its numbers
    fn frame_of(&mut self, x: f32, y: f32, w: f32, h: f32, which: Option<u8>) {
        self.pen.rim([x, y, w, h], [5.0; 4], 1.0, grey(187));
        if let Some(k) = which {
            let act = Act::Numbers(self.id.clone(), k);
            let on = self.over(&act) || matches!(&self.ui.menu, Some(crate::panel::Menu::Numbers(id, n)) if *id == self.id && *n == k);
            self.pen.icon(Icon::Ellipsis, 16.0, x + w - 12.0, y + 16.0, ink(if on { 0.8 } else { 0.4 }));
            self.pen.hit([x + w - 20.0, y + 8.0, 16.0, 19.0], act, "View Numerical Outputs");
        }
    }
    /// how likely the score is: the curve of its distribution with what counts filled; where it ends
    fn test(&mut self, x: f32, y: f32, t: &Tested) -> f32 {
        const W: f32 = 258.0;
        const FOOT: f32 = 90.77;
        let numbers = self.g.numbers(self.i, 1);
        let get = |k: usize| numbers.get(k).and_then(|n| n[1].parse::<f64>().ok()).unwrap_or(f64::NAN);
        let freedom = t.freedom.as_ref().map_or(f64::INFINITY, |_| get(0));
        let score = get(t.freedom.is_some() as usize);
        let (ox, oy) = (x + 1.0, y + 1.0);
        let chi = !t.tails;
        let s = match (chi, freedom.is_finite()) {
            (true, _) => crate::things::Spread::new(crate::things::Chance::Chi, [freedom, 0.0, 0.0]),
            (_, true) => crate::things::Spread::new(crate::things::Chance::T, [freedom, 0.0, 1.0]),
            _ => crate::things::Spread::new(crate::things::Chance::Normal, [0.0, 1.0, 0.0]),
        };
        // pixels to values, and how high one is drawn
        let (one, from) = if chi { (W as f64 / s.inverse(0.999), 0.0) } else { (21.5, 129.0) };
        let tall = if chi { FOOT as f64 / 2.0 / s.pdf((freedom - 2.0).max(0.5)) } else { 2.0 * FOOT as f64 };
        let curve = |px: f64| [px as f32, FOOT - (s.pdf((px - from) / one) * tall) as f32];
        let at = (from + score * one) as f32;
        let tails = self.json()["inference"]["significance"]["tails"].as_str().unwrap_or("").to_string();
        let mut filled = vec![];
        if score.is_finite() {
            let far = (score.abs() * one) as f32;
            match &tails[..] {
                _ if chi => filled.push([at, W]),
                "left" => filled.push([0.0, at]),
                "right" => filled.push([at, W]),
                "outer" => filled.extend([[0.0, 129.0 - far], [129.0 + far, W]]),
                _ => {}
            }
        }
        for [a, b] in filled {
            let (a, b) = (a.max(0.0), b.min(W));
            let mut px = a;
            while px < b {
                let w = (b - px).min(1.0);
                let top = curve((px + w / 2.0) as f64)[1].clamp(0.0, FOOT);
                self.pen.rect([ox + px, oy + top, w, FOOT - top], faint(BLUE, 0.3));
                px += w;
            }
        }
        self.pen.rect([ox, oy + FOOT - 0.5, W, 1.0], DARK);
        if !chi {
            for k in 1..12 {
                let c = 21.5 * k as f32;
                let (a, b) = if k == 6 { (85.3, 10.9) } else { (88.05, 5.44) };
                self.pen.rect([ox + c - 0.5, oy + a, 1.0, b], DARK);
            }
        }
        let line: Vec<[f32; 2]> = (0..=W as usize).map(|k| curve(if k == 0 && chi { 0.01 } else { k as f64 })).map(|p| [p[0], p[1].max(-200.0)]).collect();
        stroke(&mut self.pen, ox, oy, 118.0, &line, 1.5, BLUE);
        if (0.0..=W).contains(&at) {
            self.pen.disc(ox + at, oy + FOOT, 2.5, BLACK);
        }
        if &tails == "outer" && !chi && score.is_finite() {
            let other = 129.0 - (at - 129.0);
            if (0.0..=W).contains(&other) {
                self.pen.disc(ox + other, oy + FOOT, 2.5, grey(150));
                let w = self.pen.measure("-t", TINY).0;
                let letter = t.score.0.clone();
                self.pen.maths(&format!("-{letter}"), TINY, grey(130), ox + (other - w / 2.0).clamp(2.0, W - w), y + 98.3);
            }
        }
        // the numbers over it
        let left = x + if chi && freedom <= 2.0 { 26.8 } else { 6.0 };
        let to = mixed(&mut self.pen, "$p$-value ", 12.8, TINY, DARK, left, y + 5.0, 18.7);
        let p = t.p.clone();
        put_value(&mut self.pen, &p, TINY, DARK, to - 3.0, y + 5.0);
        if let Some(f) = &t.freedom {
            let to = self.pen.line("df", 12.8, DARK, left, y + 24.7, 15.0);
            put_value(&mut self.pen, &format!("={f}"), TINY, DARK, to, y + 23.7);
        }
        let label = format!("{}={}", t.score.0, t.score.1);
        let (w, h) = self.pen.measure(&label, TINY);
        let place = (at.clamp(-1e4, 1e4) + 1.0 - 10.0).clamp(1.0, (W + 1.0 - w - 5.0).max(1.0));
        if t.score.1.contains("undefined") {
            let to = ox + 10.0 + self.pen.maths(&format!("{}=", t.score.0), TINY, DARK, ox + 10.0, y + 117.0 - h).set.end;
            put_value(&mut self.pen, &t.score.1, TINY, DARK, to, y + 98.3);
        } else {
            self.pen.maths(&label, TINY, DARK, x + place, y + 117.0 - h);
        }
        self.frame_of(x, y, 260.0, 120.0, Some(1));
        y + 120.0
    }
    /// from ... to as a bar with its ends; where it ends
    fn interval(&mut self, x: f32, y: f32, ends: &[String; 2], _: &str) -> f32 {
        let wide = 129.0 * self.g.reach_of_interval(self.i) as f32;
        let broad = if wide.is_nan() { 129.0 } else { wide.min(206.4) };
        let arrows = wide > 206.4;
        let under = broad > 77.4;
        let middle = x + 130.0;
        let line = y + if under { 18.0 } else { 25.0 };
        let (a, b) = (middle - broad / 2.0, middle + broad / 2.0);
        self.pen.rect([a, line - 0.5, broad.max(1.0), 1.0], DARK);
        if arrows {
            for k in 0..8 {
                let k = k as f32;
                for (at, way) in [(a - 1.0, 1.0f32), (b, -1.0)] {
                    self.pen.rect([at + way * k, line - 0.4 * k - 0.4, 1.0, 0.8 * k + 0.8], DARK);
                }
            }
        } else {
            for at in [a, b] {
                self.pen.rect([at - 0.5, line - 3.5, 1.0, 7.0], DARK);
            }
        }
        if !self.g.numbers(self.i, 0).get(2).is_none() && broad > 3.0 {
            self.pen.disc(middle, line, 2.5, BLACK);
        }
        for (k, text) in ends.iter().enumerate() {
            let w = value_width(&mut self.pen, text, TINY);
            let at = match (under, k) { (true, 0) => a - w / 2.0, (true, _) => b - w / 2.0, (_, 0) => a - 4.0 - w, _ => b + 4.0 };
            put_value(&mut self.pen, text, TINY, DARK, at, y + if under { 26.0 } else { 16.6 });
        }
        self.frame_of(x, y, 260.0, 50.0, Some(0));
        y + 50.0
    }
    /// what was counted, what was expected and what each adds; where it ends
    fn counts(&mut self, x: f32, right: f32, y: f32, t: &Table) -> f32 {
        let how = self.json()["inference"]["chiSquare"].clone();
        let (expected, parts, totals) = (how["showExpected"] == true, how["showContributions"] == true, how["showTotals"] == true);
        for (at, name, path, on) in [(0.0, "Expected", "inference/chiSquare/showExpected", expected), (84.68, "Contributions", "inference/chiSquare/showContributions", parts), (192.77, "Totals", "inference/chiSquare/showTotals", totals)] {
            self.pen.check(x + at, y, 14.95, on);
            let to = self.pen.line(name, 13.6, BLACK, x + at + 19.95, y, 15.0);
            let act = self.put_part(path, json!(!on));
            self.pen.hit([x + at, y - 2.0, to - x - at, 19.0], act, name);
        }
        let y = y + 25.0;
        // each list is a column
        let rows = t.wide.max(1);
        let columns = (t.seen.len() / rows).max(1);
        let one = columns == 1;
        let number = |l: &[String], r: usize, c: usize| l.get(c * rows + r).cloned().unwrap_or_default();
        const BIG: f32 = 16.56;
        const LESS: f32 = 14.9;
        let sum = |l: &mut dyn Iterator<Item = String>| crate::shown::statistic(l.map(|v| v.parse::<f64>().unwrap_or(f64::NAN)).sum());
        let heads: Vec<String> = if one { vec!["Count".into()] } else { (1..=columns).map(|c| format!("Group {c}")).collect() };
        let letter = |r: usize| format!("Group {}", (b'A' + (r % 26) as u8) as char);
        // how wide each column is
        let first = if one { if totals { self.pen.width("Total", 13.6) + 43.4 } else { 0.0 } } else { self.pen.width("Group A", 13.6) + 43.4 };
        let wide: Vec<f32> = (0..columns).map(|c| {
            let mut w = self.pen.width(&heads[c], 13.6);
            for r in 0..rows {
                let v = self.pen.measure(&number(&t.seen, r, c), BIG).0 + if expected { 4.0 + self.pen.measure(&format!("\\left({}\\right)", number(&t.expected, r, c)), LESS).0 } else { 0.0 };
                w = w.max(v);
            }
            w + 40.4
        }).collect();
        let sums = totals && !one;
        let last = if sums { self.pen.width("Total", 13.6).max(30.0) + 40.4 } else { 0.0 };
        let room = right - x;
        self.pen.frame(Some([x, y, room, 32.59 + 33.39 * (rows + totals as usize) as f32]));
        let cell = |r: &mut Self, at: Rect, back: Color| {
            r.pen.rect(at, grey(187));
            r.pen.rect([at[0] + 1.0, at[1] + 1.0, at[2] - 2.0, at[3] - 2.0], back);
        };
        let head = grey(221);
        let mut at = x;
        let word = |r: &mut Self, t: &str, at: Rect| r.pen.middle(t, 13.6, BLACK, at);
        let row = |r: usize| if r == 0 { (y, 32.59) } else { (y + 31.59 + 33.39 * (r as f32 - 1.0), 34.39) };
        if first > 0.0 {
            for r in 0..=rows + totals as usize {
                let (top, h) = row(r);
                cell(self, [at, top, first, h], head);
                let text = if r == 0 || one && r <= rows { String::new() } else if r > rows { "Total".into() } else { letter(r - 1) };
                word(self, &text, [at, top, first, h]);
            }
            at += first - 1.0;
        }
        let most = t.parts.iter().filter_map(|p| p.parse::<f64>().ok()).fold(0.0, f64::max);
        for c in 0..=columns {
            let is_sum = c == columns;
            if is_sum && !sums { break }
            let w = if is_sum { last } else { wide[c] };
            let (top, h) = row(0);
            cell(self, [at, top, w, h], head);
            word(self, if is_sum { "Total" } else { &heads[c] }, [at, top, w, h]);
            for r in 0..rows + totals as usize {
                let (top, h) = row(r + 1);
                let foot = r == rows;
                cell(self, [at, top, w, h], if foot || is_sum { head } else { WHITE });
                let text = match (foot, is_sum) {
                    (true, true) => sum(&mut t.seen.iter().cloned()),
                    (true, _) => sum(&mut (0..rows).map(|r| number(&t.seen, r, c))),
                    (_, true) => sum(&mut (0..columns).map(|c| number(&t.seen, r, c))),
                    _ => number(&t.seen, r, c),
                };
                let own = !foot && !is_sum;
                if own && parts {
                    if let Ok(p) = number(&t.parts, r, c).parse::<f64>() {
                        let inside = (w - 2.0) * (p as f32).clamp(0.0, 1.0);
                        self.pen.rect([at + 1.0, top + 1.0, inside, h - 2.0], faint(BLUE, (p / most) as f32));
                    }
                }
                let aside = format!("\\left({}\\right)", number(&t.expected, r.min(rows - 1), c.min(columns - 1)));
                let (a, b) = (self.pen.measure(&text, BIG).0, if own && expected { self.pen.measure(&aside, LESS).0 + 4.0 } else { 0.0 });
                let from = at + (w - a - b) / 2.0;
                self.pen.maths(&text, BIG, BLACK, from, top + (h - BIG - 4.0) / 2.0);
                if b > 0.0 {
                    self.pen.maths(&aside, LESS, ink(0.6), from + a + 4.0, top + (h - 21.88) / 2.0);
                }
            }
            at += w - 1.0;
        }
        self.pen.frame(None);
        row(rows + totals as usize).0 + 33.39 + if one { 5.0 } else { 13.0 }
    }
    /// least, quartiles and most as a box plot
    fn little_box(&mut self, x: f32, y: f32, five: &[(String, String)], marks: &[String]) {
        let v: Vec<f64> = five.iter().map(|l| l.1.parse().unwrap_or(f64::NAN)).collect();
        self.pen.rim([x, y, 290.0, 65.0], [5.0; 4], 1.0, grey(187));
        if v.iter().any(|v| v.is_nan()) || marks.len() < 5 {
            return;
        }
        let (from, to) = (x + 63.6, x + 262.0);
        let at = |v0: f64| if v[4] > v[0] { from + (to - from) * ((v0 - v[0]) / (v[4] - v[0])) as f32 } else { (from + to) / 2.0 };
        let p: Vec<f32> = v.iter().map(|&k| at(k)).collect();
        self.pen.rect([p[0], y + 32.0, (p[4] - p[0]).max(1.0), 1.0], DARK);
        for k in [0, 4] {
            self.pen.rect([p[k], y + 28.0, 1.0, 9.0], DARK);
        }
        self.pen.rect([p[1] - 1.0, y + 23.5, p[3] - p[1] + 2.0, 18.0], DARK);
        self.pen.rect([p[1], y + 24.5, (p[3] - p[1]).max(0.0), 16.0], WHITE);
        self.pen.rect([p[2], y + 24.5, 1.0, 16.0], DARK);
        let mut say = |k: usize, top: f32, beside: bool| {
            let w = self.pen.measure(&marks[k], TINY).0;
            self.pen.maths(&marks[k], TINY, DARK, if beside { p[0] - 4.0 - w } else { p[k] - w / 2.0 }, y + top);
        };
        say(0, 23.1, true);
        say(1, 3.8, false);
        say(3, 3.8, false);
        say(2, 42.5, false);
        say(4, 42.5, false);
    }

    // ---------------------------------------------------------------- distributions

    /// which part is meant, its ends and how likely it is; where it ends
    fn range(&mut self, x: f32, y: f32, r: &Range) -> f32 {
        self.capitals("REGION", 10.88, x, y + 1.0);
        let sets = |s: &Self, v: &str| s.put_part("cdf/tails", if v.is_empty() { Json::Null } else { json!(v) });
        let all = vec![("Inner", 45.0, sets(self, ""), r.tails == Tails::Inner), ("Outer", 48.02, sets(self, "outer"), r.tails == Tails::Outer), ("Left", 36.69, sets(self, "left"), r.tails == Tails::Left), ("Right", 45.75, sets(self, "right"), r.tails == Tails::Right)];
        choice(&mut self.pen, self.ui, x, y + 17.0, 25.0, all);
        let single = self.g.items[self.i].def.and_then(|d| crate::things::spread_in(&self.g.defs[d as usize].val).map(|s| s.single())).unwrap_or(true);
        if !single {
            self.capitals("COMPUTE", 10.88, x + 182.45, y + 1.0);
            // the chance as it is goes over into the field
            let own = !self.json()["cdf"]["min"].is_null() || !self.json()["cdf"]["max"].is_null();
            let chance = if own && self.json()["cdf"]["p"].is_null() { self.g.numbers(self.i, 2).first().and_then(|n| n[1].parse::<f64>().ok()) } else { None };
            let mut bounds = vec![("cdf/compute", json!("bounds"))];
            if let Some(p) = chance {
                let t = format!("{p:.5}");
                bounds.push(("cdf/p", json!(if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t })));
            }
            let all = vec![("Area", 42.73, self.put_part("cdf/compute", Json::Null), !r.looked_for), ("Bounds", 60.14, Act::PutAll(self.id.clone(), bounds), r.looked_for)];
            choice(&mut self.pen, self.ui, x + 182.45, y + 17.0, 25.0, all);
        }
        // P( ... ) = ...
        let top = y + 52.0;
        let b = top + if r.looked_for { 0.0 } else { 1.5 };
        let line = b + 3.0;
        let mut at = x + self.pen.maths("P", TINY, BLACK, x, line).set.end;
        self.pen.maths("(", TINY * 1.4, BLACK, at, line - 4.0);
        at += 4.0;
        let less = if r.turned { "\\ge x\\ge" } else { "\\le x\\le" };
        let say = |s: &mut Self, t: &str, at: f32| at + s.pen.maths(t, TINY, BLACK, at, line).set.end;
        match r.tails {
            Tails::Inner => {
                at += self.end(0, "cdf/min", "least", r, at, b);
                at = say(self, less, at + 0.5) - 0.5;
                at += self.end(1, "cdf/max", "most", r, at, b);
            }
            Tails::Outer => {
                at = say(self, "x\\le", at) - 0.5;
                at += self.end(0, "cdf/min", "least", r, at, b);
                at = self.pen.line(" or ", 13.6, BLACK, at - 1.0, b + 4.0, 16.0);
                at = say(self, "x\\ge", at) - 0.5;
                at += self.end(1, "cdf/max", "most", r, at, b);
            }
            Tails::Left | Tails::Right => {
                at = say(self, if r.tails == Tails::Left { "x\\le" } else { "x\\ge" }, at) - 0.5;
                at += self.end(0, "cdf/min", "least", r, at, b);
            }
        }
        self.pen.maths(")", TINY * 1.4, BLACK, at - 3.0, line - 4.0);
        at = say(self, "=", at + 5.0) - 0.5;
        if r.looked_for {
            let bad = self.wrong("chance") || r.ends.iter().any(|e| e.is_nan());
            self.part("cdf/p", "0.68", at, b, bad, "Cumulative Probability");
            b + 25.2 + 10.0
        } else {
            self.shown_number(at, b - 1.5, 2, r.chance.clone());
            top + 28.2 + 10.0
        }
    }
    /// an end of the range: typed, or a button that tells what was found; how wide it is
    fn end(&mut self, k: usize, path: &str, part: &str, r: &Range, x: f32, y: f32) -> f32 {
        if r.looked_for {
            let v = r.ends[k];
            return self.shown_number(x, y - 1.0, 3 + k as u8, (!v.is_nan()).then(|| crate::shown::brief(v, 3)));
        }
        let bad = self.wrong(part);
        let or = r.usual[k].clone();
        self.part(path, &or, x, y, bad, if k == 0 { "Lower Bound:" } else { "Upper Bound:" })
    }
    /// a grey box with a number; pressed it tells more digits; how wide it is
    fn shown_number(&mut self, x: f32, y: f32, which: u8, text: Option<String>) -> f32 {
        let act = Act::Numbers(self.id.clone(), which);
        let w = text.as_ref().map_or(26.0, |t| value_width(&mut self.pen, t, SMALL) + if which == 2 { 18.6 } else { 18.6 });
        let r = [x, y + 3.5, w, 21.2];
        self.pen.round(r, 4.0, ink(if self.over(&act) { 0.08 } else { 0.04 }));
        self.pen.rim(r, [4.0; 4], 1.0, grey(206));
        match text {
            Some(t) => {
                let to = put_value(&mut self.pen, &t, SMALL, BLACK, x + 4.0, y + 4.5);
                self.pen.icon(Icon::CaretDown, 9.6, to + 6.8, y + 14.0, ink(0.3));
                self.pen.hit(r, act, if which == 2 { "Cumulative Probability:" } else if which == 3 { "Lower Bound:" } else { "Upper Bound:" });
            }
            None => self.pen.icon(Icon::Warning, 15.0, x + 13.0, y + 14.0, rgb(230, 107, 60)),
        }
        w
    }

    // ---------------------------------------------------------------- regressions

    /// what a regression has found; where it ends
    fn found(&mut self, left: f32, y: f32, parameters: &[(String, String)], statistics: &[(String, String)], residuals: Option<String>, log: bool) -> f32 {
        let mut y = y;
        if log {
            y -= 5.0;
            let on = self.json()["isLogModeRegression"] == true;
            self.pen.check(left, y + 5.45, 14.08, on);
            let to = self.pen.line("Log Mode", 12.8, DARK, left + 19.08, y + 5.0, 15.0);
            let act = self.put_part("isLogModeRegression", if on { Json::Null } else { json!(true) });
            self.pen.hit([left, y, to - left, 25.0], act, "Log Mode");
            y += 33.0;
        }
        if !parameters.is_empty() {
            self.capitals("REGRESSION PARAMETERS", 10.24, left, y);
            y += 15.0;
            for pair in parameters.chunks(2) {
                for (k, (name, value)) in pair.iter().enumerate() {
                    let latex = if value.contains("undefined") { format!("{name}=\\operatorname{{undefined}}") } else { format!("{name}={value}") };
                    self.pen.maths(&latex, TINY, grey(34), left + 130.0 * k as f32, y);
                }
                y += 21.72;
            }
            y += 4.0;
        }
        self.statistics(left, y, 10.24, statistics, residuals) + 10.0
    }
    /// the regression of a table: which model, for which column, and what was found; how high it is
    pub fn regression(&mut self, left: f32, right: f32, y: f32) -> f32 {
        let y0 = y;
        let table = self.json().clone();
        let r = &table["regression"];
        let id = self.id.clone();
        let Some(m) = models::of(&table) else { return 12.0 };
        let [across, up] = models::heads(&table);
        let i = (self.g.listed..self.g.items.len()).find(|&k| self.g.items[k].json["table"] == self.i);
        let wrong = if across.is_empty() || up.is_empty() { Some(models::NO_HEAD.to_string()) } else { i.and_then(|i| crate::rows::trouble(self.g, i, &mut self.used)).map(|t| t.text) };
        // the sign
        let (cx, cy) = (left + 14.5, y + 17.2);
        if let Some(t) = &wrong {
            self.pen.icon(Icon::Warning, 22.0, left + 13.0, y + 17.0, rgb(230, 107, 60));
            self.pen.hit([left, y + 2.7, 29.0, 29.0], Act::Wrong(id.clone(), t.as_str().into()), "Error");
        } else {
            if r["hidden"] == true { self.hidden(cx, cy) } else { self.colored(cx, cy, r["color"].as_str().and_then(color_of).unwrap_or(BLACK), Some((Icon::Curve, 35.0)), false) }
            self.pen.hit([left, y + 2.7, 29.0, 29.0], Act::Icon(id.clone(), FITTED), if r["hidden"] == true { "Show Regression" } else { "Hide Regression" });
        }
        // the lists to choose from
        let several = table["columns"].as_array().map_or(0, Vec::len) > 2;
        let (sw, th) = if several { let (w, h) = self.pen.measure(up, 16.1); ((w + 44.0).max(51.0), h) } else { (0.0, 0.0) };
        let word = self.pen.width("for", 14.0);
        let dots = right - 17.61;
        let columns = if several { sw + word + 14.0 } else { 0.0 };
        let end = dots - columns - 7.0;
        let text = self.pen.width(m.name, 14.0);
        let below = several && left + 34.0 + text + 41.5 > end;
        let end = if below { right } else { end };
        let open = |r: &Self, k: u8| matches!(&r.ui.menu, Some(crate::panel::Menu::Fitting(i, n)) if *i == r.id && *n == k);
        let frame = |r: &mut Self, at: [f32; 4], k: u8, name: &str| {
            let (now, act) = (open(r, k), Act::Fitting(r.id.clone(), k));
            r.pen.rim(at, if now { [5.0, 5.0, 0.0, 0.0] } else { [5.0; 4] }, 2.0, if now { grey(187) } else { ink(0.2) });
            r.pen.icon(if now { Icon::CaretUp } else { Icon::CaretDown }, 14.0, at[0] + at[2] - 17.0, at[1] + 18.0, grey(148));
            r.pen.hit(at, act, name);
        };
        frame(self, [left + 34.0, y, end - left - 34.0, 36.0], 0, m.name);
        self.pen.line(m.name, 14.0, grey(51), left + 44.0, y + 10.0, 16.0);
        let (mut at, line) = if below { (left, y + 43.0) } else { (end + 7.0, y) };
        if several {
            at = self.pen.line("for", 14.0, grey(51), at, line + 10.0, 16.0) + 7.0;
            frame(self, [at, line, sw, 36.0], 1, "for");
            self.pen.maths(up, 16.1, grey(51), at + 10.0, line + 17.5 - th / 2.0);
            at += sw + 7.0;
        }
        let act = Act::Fitting(id.clone(), 2);
        let c = ink(if self.over(&act) || open(self, 2) { 0.8 } else { 0.4 });
        self.pen.icon(Icon::Ellipsis, 17.6, at + 8.8, line + 16.0, c);
        self.pen.hit([at, line + 5.0, 17.61, 24.0], act, "Regression options");
        let y = line + 44.0;
        if wrong.is_some() {
            return line - y0 + 54.0;
        }
        let Some(found) = fit_of(self.g, self.i) else { return line - y0 + 54.0 };
        // what was found
        self.capitals("EQUATION", 11.2, left, y + 4.5);
        let title = self.pen.width("EQUATION", 11.2);
        let act = Act::Fitted(id.clone(), false);
        self.pen.icon(Icon::Insert, 16.0, left + title + 13.0, y + 9.5, ink(if self.over(&act) { 0.8 } else { 0.4 }));
        self.pen.hit([left + title, y - 4.0, 26.0, 26.0], act, "Export to the expression list");
        self.pen.tip("Export to the expression list");
        let parts = models::lines(&found.equation, right - left, |l| self.pen.measure(l, SMALL).0);
        let mut y = y + 19.0;
        for (k, part) in parts.iter().enumerate() {
            let high = self.pen.measure(part, SMALL).1;
            let (at, room) = if k == 0 { (left, right - left) } else { (left + 14.0, right - left - 14.0) };
            let set = Field::new(part).lay(self.pen.g, SMALL, BLACK, room, false).set;
            self.pen.put(&set, at, y + if k == 0 { (2.7 - (high - 19.2) * 0.6).max(-1.3) } else { 0.0 });
            y += if k > 0 { high + 2.9 } else if high < 23.0 { 26.08 } else { (high - 0.6).max(27.94) };
        }
        y += 8.0;
        if m.log {
            let on = r["isLogMode"] == true;
            y -= 5.0;
            self.pen.check(left, y + 5.45, 14.08, on);
            let to = self.pen.line("Log Mode", 12.8, DARK, left + 19.08, y + 5.0, 15.0);
            self.pen.hit([left, y, to - left, 25.0], self.put_part("regression/isLogMode", json!(!on)), "Log Mode");
            y += 33.0;
        }
        self.statistics(left, y - 1.0, 11.2, &found.statistics, r["residualVariable"].as_str().map(String::from)) + 11.0 - y0
    }
    /// how well it fits, and the name of what is left over; where it ends
    pub fn statistics(&mut self, left: f32, y: f32, title: f32, statistics: &[(String, String)], residuals: Option<String>) -> f32 {
        let mut foot = y;
        if !statistics.is_empty() {
            self.capitals("STATISTICS", title, left, y);
            foot += 15.0;
            for (name, value) in statistics {
                let set = self.pen.maths(&format!("{name}={value}"), TINY, grey(34), left + if name == "r" { 10.23 } else { 0.0 }, foot);
                foot += set.set.height;
            }
        }
        let Some(name) = residuals else { return foot };
        self.capitals("RESIDUALS", title, left + 130.0, y);
        let to = left + 130.0 + self.pen.maths(&name, TINY, grey(34), left + 130.0, y + 15.0).set.end;
        let (zoom, plot) = (Act::FitResiduals(self.id.clone()), Act::PlotResiduals(self.id.clone()));
        if self.doc.list.iter().any(|e| e["columns"].as_array().into_iter().flatten().any(|c| c["latex"] == *name)) {
            self.pen.icon(Icon::ZoomIn, 13.6, to + 9.8, y + 23.0, faint(grey(34), if self.over(&zoom) { 0.9 } else { 0.5 }));
            self.pen.hit([to, y + 13.0, 20.0, 20.0], zoom, "Zoom Fit");
        } else if self.table_of_fit().is_some() {
            let r = [to + 7.0, y + 15.0, 38.64, 22.0];
            let over = self.over(&plot);
            self.pen.button(r, over);
            self.pen.middle("plot", 12.8, BLACK, [r[0], r[1] + 3.0, r[2], 16.0]);
            self.pen.hit(r, plot, "plot");
        }
        foot.max(y + 37.2)
    }
    /// the table whose columns the regression is made with
    pub fn table_of_fit(&self) -> Option<usize> {
        table_of_fit(self.doc, self.i)
    }
}

/// the number that stands for "column" in the sign of what a table fits
pub const FITTED: usize = usize::MAX;
pub struct Fit {
    pub equation: String,
    pub exact: Vec<f64>,
    pub statistics: Vec<(String, String)>,
}
/// what the regression of a table found
pub fn fit_of(g: &mut crate::graph::Graph, table: usize) -> Option<Fit> {
    let m = models::of(&g.items[table].json)?;
    let i = (g.listed..g.items.len()).find(|&k| g.items[k].json["table"] == table)?;
    let Below::Fit { parameters, statistics, .. } = g.below(i, 1) else { return None };
    let exact = g.parameters(i);
    // (they come in the order in which they stand in the formula, each once)
    let mut exact: Vec<f64> = m.letters().map(|c| parameters.iter().position(|p| p.0.starts_with(c)).and_then(|k| exact.get(k).copied()).unwrap_or(f64::NAN)).collect();
    m.tidy(&mut exact);
    let value = |c: char| m.letters().position(|l| l == c).map_or(String::new(), |k| crate::shown::parameter(exact[k]));
    let statistics = statistics.into_iter().filter(|s| s.0 != "r" || m.kind == "linear").collect();
    Some(Fit { equation: format!("y={}", m.write("x", value)), exact, statistics })
}
/// the lists and options at the regression of a table; `at` is what was pressed
#[allow(clippy::too_many_arguments)]
pub fn fitting(pen: &mut Pen, ui: &Ui, g: &mut crate::graph::Graph, doc: &crate::doc::Doc, id: &Id, which: u8, at: [f32; 4], window: [f32; 2]) {
    let Some(i) = doc.find(id) else { return };
    let table = &doc.list[i];
    let Some(m) = models::of(table) else { return };
    let put = |path: &'static str, v: Json| Act::Put(id.clone(), path, v);
    let list = |pen: &mut Pen, foot: f32, all: &[(String, bool, Act, f32)], maths: bool| -> f32 {
        let h = all.iter().map(|a| a.3).sum::<f32>() + 2.0 + foot;
        let mut y = at[1] + 35.0;
        if y + h > window[1] - 2.0 && at[1] - h > 0.0 {
            y = at[1] - h + 1.0;
        }
        let r = [at[0], y, at[2], h];
        pen.corners(r, [0.0, 0.0, 5.0, 5.0], WHITE);
        pen.rim(r, [0.0, 0.0, 5.0, 5.0], 1.0, grey(187));
        pen.hit(r, Act::Nothing, "");
        y += 1.0;
        for (name, on, act, high) in all {
            let r = [at[0] + 1.0, y, at[2] - 2.0, *high];
            if *on || ui.hover.as_ref() == Some(act) {
                pen.rect(r, if *on { rgb(224, 234, 250) } else { grey(242) });
            }
            if maths { pen.maths(name, SMALL, BLACK, at[0] + 8.0, y + 7.0); } else { pen.line(name, 13.6, BLACK, at[0] + 8.0, y + 7.0, 15.0); }
            pen.hit(r, act.clone(), name.as_str());
            y += high;
        }
        y
    };
    match which {
        0 => {
            let all: Vec<_> = models::MODELS.iter().map(|k| (k.name.to_string(), k.kind == m.kind, put("regression/type", json!(k.kind)), 29.0)).collect();
            let wide = at[2] > 290.0;
            let y = list(pen, if wide { 50.0 } else { 65.0 }, &all, false);
            pen.rect([at[0] + 1.0, y, at[2] - 2.0, 1.0], grey(187));
            let words: &[&str] = if wide { &["Make a custom regression model in a new line", "using"] } else { &["Make a custom regression", "model in a new line using", ""] };
            let mut to = 0.0;
            for (k, w) in words.iter().enumerate() {
                to = pen.line(w, 13.2, grey(102), at[0] + 9.0, y + 8.0 + 16.0 * k as f32, 15.0);
            }
            let last = y + 8.0 + 16.0 * (words.len() - 1) as f32;
            let x = if words.last() == Some(&"") { at[0] + 9.0 } else { to + 4.0 };
            pen.rim([x, last - 1.0, 22.3, 18.0], [4.0; 4], 1.0, grey(187));
            pen.middle("~", 14.0, grey(102), [x, last, 22.3, 16.0]);
        }
        1 => {
            let up = table["regression"]["columnIds"]["y"].clone();
            let all: Vec<_> = table["columns"].as_array().into_iter().flatten().skip(1).map(|c| {
                let l = c["latex"].as_str().unwrap_or("").to_string();
                let high = pen.measure(&l, SMALL).1 + 18.6;
                (l, c["id"] == up, put("regression/columnIds/y", c["id"].clone()), high)
            }).collect();
            list(pen, 0.0, &all, true);
        }
        3 => {
            let (x, y) = ((at[0] - 4.5).max(5.0), at[1] + at[3] + 7.0);
            pen.popover([x, y, 222.0, 52.0], Some((false, at[0] + 14.5 - x)));
            for (k, (name, c)) in crate::menus::PALETTE.iter().enumerate() {
                let r = [x + 11.0 + 34.0 * k as f32, y + 11.0, 30.0, 30.0];
                pen.round(r, 3.0, color_of(c).unwrap());
                if table["regression"]["color"] == **c {
                    pen.icon(Icon::Check, 16.0, r[0] + 15.0, r[1] + 15.0, WHITE);
                }
                pen.hit(r, put("regression/color", json!(c)), *name);
            }
        }
        _ => {
            let [across, up] = models::heads(table);
            let i = (g.listed..g.items.len()).find(|&k| g.items[k].json["table"] == i);
            let wrong = if across.is_empty() || up.is_empty() { Some(models::NO_HEAD.to_string()) } else { i.and_then(|i| crate::rows::trouble(g, i, &mut vec![])).map(|t| t.text) };
            let form = models::sim("y", &m.write("x", |c| c.to_string()));
            let tall = pen.measure(&form, 18.4).1;
            let lines = wrong.as_ref().map(|t| crate::edit::wrap(pen.g, t, 13.6, 224.5).into_iter().map(|(a, b)| t[a..b].trim().to_string()).collect::<Vec<_>>()).unwrap_or_default();
            let first = 32.0 + tall + 10.0 + if lines.is_empty() { 0.0 } else { 15.0 * lines.len() as f32 + 10.0 };
            let (w, h) = (246.48, first + 11.0 + if lines.is_empty() { 88.0 } else { 44.0 });
            let middle = at[0] + 8.8;
            let x = (middle - w + 22.0).clamp(4.0, window[0] - w - 5.0);
            let y = (at[1] + 35.0).min(window[1] - h - 5.0);
            pen.popover([x, y, w, h], Some((false, middle - x)));
            pen.line("REGRESSION MODEL STRUCTURE", 11.2, ink(SOFT), x + 11.0, y + 11.0, 12.3);
            pen.maths(&form, 18.4, BLACK, x + 11.0, y + 33.0);
            for (k, l) in lines.iter().enumerate() {
                pen.line(l, 13.6, grey(102), x + 11.0, y + 43.0 + tall + 15.0 * k as f32, 15.0);
            }
            pen.rect([x + 1.0, y + first, w - 2.0, 1.0], grey(226));
            let mut r = [x + 11.0, y + first + 11.0, 224.48, 34.0];
            if lines.is_empty() {
                let act = Act::Fitted(id.clone(), true);
                pen.button(r, ui.hover.as_ref() == Some(&act));
                pen.middle("Export as custom regression", 14.4, BLACK, [r[0], r[1] + 8.5, r[2], 17.0]);
                pen.hit(r, act, "Export as custom regression");
                r[1] += 44.0;
            }
            let act = put("regression", Json::Null);
            pen.round(r, 3.0, if ui.hover.as_ref() == Some(&act) { rgb(186, 62, 58) } else { rgb(206, 73, 69) });
            pen.middle("Delete regression", 14.4, WHITE, [r[0], r[1] + 8.5, r[2], 17.0]);
            pen.hit(r, act, "Delete regression");
        }
    }
}

/// the table whose column stands before the "~" of an item (or that has a regression itself)
pub fn table_of_fit(doc: &crate::doc::Doc, i: usize) -> Option<usize> {
    if doc.list[i]["regression"].is_object() {
        return Some(i);
    }
    let l = doc.list[i]["latex"].as_str()?;
    let y = l.split_once("\\sim").or(l.split_once('~'))?.0.trim();
    doc.list.iter().position(|e| e["columns"].as_array().into_iter().flatten().any(|c| c["latex"].as_str().is_some_and(|l| l.trim() == y)))
}

/// the numbers behind a small button, in a box below it
pub fn numbers(pen: &mut Pen, ui: &Ui, g: &mut crate::graph::Graph, id: &Id, i: usize, which: u8, at: [f32; 2], window: [f32; 2]) {
    let all = g.numbers(i, which);
    if all.is_empty() {
        return;
    }
    if which >= 2 {
        let [name, value, export] = &all[0];
        let (w, h) = (pen.measure(value, SMALL).0.max(pen.width(name, 14.4)) + 70.0, 60.0);
        let w = if which == 2 { w.max(218.0) } else { w };
        let x = (at[0] - w * 0.9).clamp(5.0, window[0] - w - 5.0);
        let y = at[1] + 11.0;
        pen.popover([x, y, w, h], Some((false, at[0] - x)));
        pen.line(name, 14.4, BLACK, x + 10.0, y + 10.0, 17.0);
        put_value(pen, value, SMALL, BLACK, x + 12.0, y + 31.0);
        exported(pen, ui, id, x + w - 21.0, y + 40.0, export);
        return;
    }
    let left = all.iter().map(|l| mixed_width(pen, &l[0], 14.4, SMALL)).fold(0.0, f32::max);
    let right = all.iter().map(|l| pen.measure(&l[1], SMALL).0).fold(0.0, f32::max);
    let foot = 30.2 * all.len() as f32 + 21.0;
    let (w, h) = (left + right + 53.0 + 20.0, foot + if which == 1 { 45.0 } else { 0.0 });
    let x = (at[0] - w + 22.0).clamp(5.0, window[0] - w - 5.0);
    let y = (at[1] + 12.0).min(window[1] - h - 5.0);
    pen.popover([x, y, w, h], Some((false, at[0] - x)));
    values_table(pen, ui, id, x + 10.0, y + 10.7, &all);
    if which == 1 {
        let (act, r) = (Act::Diagram(id.clone()), [x + 10.0, y + foot, w - 20.0, 35.0]);
        pen.button(r, ui.hover.as_ref() == Some(&act));
        pen.middle("Export Diagram", 14.4, BLACK, [r[0], r[1] + 9.0, r[2], 17.0]);
        pen.hit(r, act, "Export Diagram");
    }
}
