// The regression of a table: ready-made models that are picked from a list. The graph gets each of them as an item
// behind those of the list, written like a regression of one's own.
use serde_json::{Value as Json, json};

pub struct Model {
    pub kind: &'static str,
    pub name: &'static str,
    /// "@" stands before a parameter, "#" for the values across
    pub body: &'static str,
    /// it can be fitted to the logarithms
    pub log: bool,
}

const fn model(kind: &'static str, name: &'static str, body: &'static str, log: bool) -> Model {
    Model { kind, name, body, log }
}
pub const MODELS: [Model; 9] = [
    model("linear", "Linear Regression", "@m#+@b", false),
    model("quadratic", "Quadratic Regression", "@a#^{2}+@b#+@c", false),
    model("cubic", "Cubic Regression", "@a#^{3}+@b#^{2}+@c#+@d", false),
    model("quartic", "Quartic Regression", "@a#^{4}+@b#^{3}+@c#^{2}+@d#+@f", false),
    model("exponential", "Exponential Regression", "@a\\cdot@b^{#}", true),
    model("logarithmic", "Logarithmic Regression", "@a+@b\\cdot\\ln\\left(#\\right)", true),
    model("power", "Power Regression", "@a\\cdot#^{@b}", true),
    model("logistic", "Logistic Regression", "\\frac{@a}{1+e^{-\\left(@b#+@c\\right)}}", false),
    model("sinusoidal", "Sinusoidal Regression", "@a\\cdot\\sin\\left(@b#+@c\\right)+@d", false),
];
pub const NO_HEAD: &str = "Table headers must be simple expressions. This type of expression is not allowed.";

pub fn of(table: &Json) -> Option<&'static Model> {
    let kind = table["regression"]["type"].as_str()?;
    MODELS.iter().find(|m| m.kind == kind)
}
/// the names above the column across and the one upwards
pub fn heads(table: &Json) -> [&str; 2] {
    ["x", "y"].map(|k| {
        let id = &table["regression"]["columnIds"][k];
        table["columns"].as_array().into_iter().flatten().find(|c| c["id"] == *id).and_then(|c| c["latex"].as_str()).unwrap_or("").trim()
    })
}
impl Model {
    pub fn letters(&self) -> impl Iterator<Item = char> {
        self.body.split('@').skip(1).filter_map(|p| p.chars().next())
    }
    /// the formula with these in place of its parameters
    pub fn write(&self, across: &str, parameter: impl Fn(char) -> String) -> String {
        let mut out = String::new();
        let mut rest = self.body.chars();
        while let Some(c) = rest.next() {
            match c {
                '@' => {
                    let p = rest.next().map(&parameter).unwrap_or_default();
                    if p.starts_with('-') && out.ends_with('+') {
                        out.pop();
                    }
                    join(&mut out, &p);
                }
                '#' => join(&mut out, across),
                _ => out.push(c),
            }
        }
        out
    }
    /// the same curve with other numbers: Desmos has the sine go forwards
    pub fn tidy(&self, p: &mut [f64]) {
        use std::f64::consts::PI;
        if let ("sinusoidal", [_, b, c, _]) = (self.kind, p) {
            if *b < 0.0 {
                (*b, *c) = (-*b, PI - *c);
            }
            *c -= 2.0 * PI * ((*c - PI) / 2.0 / PI).ceil();
        }
    }
}

/// a letter behind a command like \cdot would become a part of its name
pub fn join(out: &mut String, more: &str) {
    let command = out.rfind('\\').is_some_and(|k| out[k + 1..].chars().all(|c| c.is_ascii_alphabetic()) && k + 1 < out.len());
    if command && more.starts_with(|c: char| c.is_ascii_alphabetic()) {
        out.push(' ');
    }
    *out += more;
}
pub fn sim(left: &str, right: &str) -> String {
    let mut out = format!("{left}\\sim");
    join(&mut out, right);
    out
}
/// a formula in lines so wide, each beginning with a sign
pub fn lines(latex: &str, width: f32, mut wide: impl FnMut(&str) -> f32) -> Vec<String> {
    let (mut out, mut from, mut last, mut depth) = (vec![], 0, 0, 0);
    for (k, c) in latex.char_indices() {
        match c {
            '{' | '(' => depth += 1,
            '}' | ')' => depth -= 1,
            '+' | '-' if depth == 0 && k > from && !latex[..k].ends_with(['=', 't']) => {
                if last > from && wide(&latex[from..k]) > width {
                    out.push(latex[from..last].to_string());
                    from = last;
                }
                last = k;
            }
            _ => {}
        }
    }
    if last > from && wide(&latex[from..]) > width {
        out.push(latex[from..last].to_string());
        from = last;
    }
    out.push(latex[from..].to_string());
    out
}

/// the items the graph has besides those of the list; "table" says to which one each belongs
pub fn unlisted(list: &[&Json]) -> Vec<Json> {
    let mut out = vec![];
    for (i, e) in list.iter().enumerate().filter(|(_, e)| e["type"] == "table") {
        let (Some(m), [x, y]) = (of(e), heads(e)) else { continue };
        if x.is_empty() || y.is_empty() {
            continue;
        }
        let r = &e["regression"];
        let mut item = json!({ "type": "expression", "id": format!("{} regression", e["id"].as_str().unwrap_or("")), "table": i, "latex": sim(y, &m.write(x, |c| format!("{c}_{{zz{i}}}"))),
            "color": r["color"], "lineStyle": r["lineStyle"], "hidden": r["hidden"] == true, "isLogModeRegression": m.log && r["isLogMode"] == true });
        for (to, from) in [("residualVariable", &r["residualVariable"]), ("folderId", &e["folderId"])] {
            if from.is_string() {
                item[to] = from.clone();
            }
        }
        out.push(item);
    }
    out
}
