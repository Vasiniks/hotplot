//! graph.settings: the graph's own settings, one on each line under the name Desmos has for it. They count more than what graph.json says.
//!
//! ```text
//! viewport: x -10 to 10, y -7.5 to 7.5
//! showGrid: no
//! xAxisLabel: "seconds"
//! randomSeed: "4fb60753e26dda14ebb332e2fbf33115"
//! ```
use crate::json::{self, Object, dump};
use serde_json::Value;

pub const FILE: &str = "graph.settings";

#[derive(Clone, Copy, PartialEq)]
enum Want {
    View,
    Switch,
    Step,
    Whole,
    Text,
    One(&'static [&'static str]),
    Numbers(usize),
    Any,
    Positive,
}
use Want::*;

const ARROWS: Want = One(&["NONE", "POSITIVE", "BOTH"]);
const SCALES: Want = One(&["linear", "logarithmic"]);
const PRODUCTS: Want = One(&[GEOMETRY, SPACE]);
pub const GEOMETRY: &str = "geometry-calculator";
pub const SPACE: &str = "graphing-3d";
const KNOWN: [(&str, Want); 37] = [
    ("product", PRODUCTS),
    ("viewport", View), ("showGrid", Switch), ("showXAxis", Switch), ("showYAxis", Switch), ("xAxisNumbers", Switch), ("yAxisNumbers", Switch), ("polarNumbers", Switch),
    ("xAxisStep", Step), ("yAxisStep", Step), ("xAxisMinorSubdivisions", Whole), ("yAxisMinorSubdivisions", Whole), ("xAxisArrowMode", ARROWS), ("yAxisArrowMode", ARROWS),
    ("xAxisLabel", Text), ("yAxisLabel", Text), ("xAxisScale", SCALES), ("yAxisScale", SCALES), ("polarMode", Switch), ("degreeMode", Switch), ("squareAxes", Switch),
    ("restrictGridToFirstQuadrant", Switch), ("userLockedViewport", Switch), ("complex", Switch), ("randomSeed", Text),
    ("measureAnglesInDegrees", Switch),
    ("worldRotation3D", Numbers(9)), ("axis3D", Numbers(3)), ("speed3D", Any), ("perspectiveDistortion", Positive), ("showAxis3D", Switch), ("showNumbers3D", Switch),
    ("showAxisLabels3D", Switch), ("showPlane3D", Switch), ("showBox3D", Switch), ("disableLighting", Switch), ("userLockedRotation", Switch),
];
/// the settings from here on belong to one product each
const IN_GEOMETRY: [&str; 1] = ["measureAnglesInDegrees"];
#[rustfmt::skip]
const IN_SPACE: [&str; 11] = ["worldRotation3D", "axis3D", "speed3D", "perspectiveDistortion", "showAxis3D", "showNumbers3D", "showAxisLabels3D", "showPlane3D", "showBox3D",
    "disableLighting", "userLockedRotation"];
const SIDES: [&str; 6] = ["xmin", "ymin", "zmin", "xmax", "ymax", "zmax"];
/// Desmos keeps the view a second time, as text
const SECOND: &str = "__v12ViewportLatexStash";

impl Want {
    fn text(self) -> String {
        match self {
            View => "what is seen: x -10 to 10, y -10 to 10".into(),
            Switch => "yes or no".into(),
            Step => "a number above 0".into(),
            Whole => "a whole number".into(),
            Text => "a text in quotes: \"abc\"".into(),
            Numbers(9) => "nine numbers between commas".into(),
            Numbers(_) => "three numbers between commas".into(),
            Any => "a number".into(),
            Positive => "a number, 0 or more".into(),
            One(all) => all.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(" or "),
        }
    }

    fn fits(self, v: &Value) -> bool {
        match self {
            View => v.as_object().is_some_and(|v| {
                let [left, low, near, right, high, far] = SIDES.map(|s| v.get(s).and_then(number));
                let flat = left.zip(right).is_some_and(|(a, b)| a < b) && low.zip(high).is_some_and(|(a, b)| a < b);
                flat && (v.len() == 4 && near.is_none() && far.is_none() || v.len() == 6 && near.zip(far).is_some_and(|(a, b)| a < b))
            }),
            Switch => v.is_boolean(),
            Step => number(v).is_some_and(|x| x > 0.0),
            Whole => matches!(v, Value::Number(n) if n.to_string().bytes().all(|b| b.is_ascii_digit())),
            Text => v.is_string(),
            Numbers(many) => v.as_array().is_some_and(|v| v.len() == many && v.iter().all(|x| number(x).is_some())),
            Any => number(v).is_some(),
            Positive => number(v).is_some_and(|x| x >= 0.0),
            One(all) => v.as_str().is_some_and(|v| all.contains(&v)),
        }
    }
}

fn number(v: &Value) -> Option<f64> {
    let Value::Number(n) = v else { return None };
    let text = n.to_string();
    let x: f64 = text.parse().ok()?;
    // a whole number is never too large
    (x.is_finite() || !text.contains(['.', 'e', 'E', 'n', 'N'])).then_some(x)
}

/// -?[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?
fn read_number(text: &str) -> Option<Value> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let bare = text.strip_prefix('-').unwrap_or(text);
    let (body, power) = bare.split_once(['e', 'E']).map_or((bare, None), |(b, p)| (b, Some(p)));
    let (whole, part) = body.split_once('.').map_or((body, None), |(w, p)| (w, Some(p)));
    let written = digits(whole) && part.is_none_or(digits) && power.is_none_or(|p| digits(p.strip_prefix(['+', '-']).unwrap_or(p)));
    if written { json::parse(text).ok() } else { None }
}

/// what stands behind the colon; None: nothing that could be meant
fn value(want: Want, text: &str) -> Option<Value> {
    if want == View {
        let parts: Vec<Vec<&str>> = text.split(',').map(|p| p.split_whitespace().collect()).collect();
        if !(2..=3).contains(&parts.len()) || parts.iter().zip(["x", "y", "z"]).any(|(p, axis)| p.len() != 4 || p[0] != axis || p[2] != "to") {
            return None;
        }
        let ends = [("min", 1), ("max", 3)].into_iter().flat_map(|(end, k)| parts.iter().map(move |p| (format!("{}{end}", p[0]), p[k])));
        return ends.map(|(s, n)| Some((s, read_number(n)?))).collect::<Option<Object>>().map(Value::Object);
    }
    if let Numbers(_) = want {
        return text.split(',').map(|n| read_number(crate::python::strip(n))).collect::<Option<Vec<_>>>().map(Value::Array);
    }
    match text {
        "yes" | "true" => Some(true.into()),
        "no" | "false" => Some(false.into()),
        _ if text.starts_with('"') => json::parse(text).ok(),
        _ => read_number(text),
    }
}

/// {name: value}, or the line and what is wrong there
pub fn read(text: &str) -> Result<Object, (usize, String)> {
    let mut out = Object::new();
    for (n, line) in text.split('\n').enumerate() {
        let wrong = |what: String| Err((n + 1, what));
        let line = line.trim_matches([' ', '\t']);
        if line.is_empty() {
            continue;
        }
        let Some((name, said)) = line.split_once(':') else { return wrong("a setting is written like showGrid: no".into()) };
        let name = name.trim_matches([' ', '\t']);
        let Some((_, want)) = KNOWN.iter().find(|k| k.0 == name) else {
            let near = KNOWN.iter().find(|k| k.0.to_lowercase() == name.to_lowercase()).map_or(String::new(), |k| format!("; did you mean {}?", k.0));
            return wrong(format!("there is no setting {name}{near}"));
        };
        if out.contains_key(name) {
            return wrong(format!("{name} stands here twice"));
        }
        let Some(v) = value(*want, said.trim_matches([' ', '\t'])).filter(|v| want.fits(v)) else { return wrong(format!("{name} wants {}", want.text())) };
        out.insert(name.into(), v);
    }
    if let Some((name, what)) = misplaced(&out) {
        let line = text.split('\n').position(|line| line.split(':').next().is_some_and(|s| s.trim_matches([' ', '\t']) == name));
        return Err((line.unwrap_or(0) + 1, what));
    }
    Ok(out)
}

/// a setting this product doesn't have, and what to say about it
fn misplaced(told: &Object) -> Option<(String, String)> {
    let product = told.get("product").and_then(Value::as_str);
    for k in told.keys() {
        for (those, of) in [(&IN_GEOMETRY[..], GEOMETRY), (&IN_SPACE[..], SPACE)] {
            if those.contains(&&**k) && product != Some(of) {
                return Some((k.clone(), format!("only a graph with `product: \"{of}\"` has {k}")));
            }
        }
    }
    let space = product == Some(SPACE);
    let wrong = told.get("viewport").is_some_and(|v| v.get("zmin").is_some() != space);
    let what = if space { "a graph in space needs z, too: x -5 to 5, y -5 to 5, z -5 to 5".into() } else { format!("z -5 to 5 is only for a graph with `product: \"{SPACE}\"`") };
    wrong.then(|| ("viewport".into(), what))
}

pub fn write(told: &Object) -> String {
    let line = |(k, v): (&String, &Value)| match v {
        Value::Object(v) => {
            let axis = |a: &str| Some(format!("{a} {} to {}", dump(v.get(&format!("{a}min"))?), dump(&v[&format!("{a}max")])));
            format!("{k}: {}\n", ["x", "y", "z"].into_iter().filter_map(axis).collect::<Vec<_>>().join(", "))
        }
        Value::Array(v) => format!("{k}: {}\n", v.iter().map(dump).collect::<Vec<_>>().join(", ")),
        Value::Bool(b) => format!("{k}: {}\n", if *b { "yes" } else { "no" }),
        v => format!("{k}: {}\n", dump(v)),
    };
    told.iter().map(line).collect()
}

/// graph.json with the settings in it
pub fn put(rest: &mut Object, told: Object) {
    let mut paper = rest.get("graph").and_then(Value::as_object).cloned().unwrap_or_default();
    if let (Some(Value::Object(kept)), Some(view)) = (paper.get_mut(SECOND), told.get("viewport")) {
        for s in ["xmin", "ymin", "xmax", "ymax", "zmin", "zmax"].into_iter().filter(|s| view.get(s).is_some()) {
            let same = kept.get(s).and_then(|v| v.as_str().map_or_else(|| number(v), |t| t.trim().parse().ok())).is_some_and(|x| Some(x) == number(&view[s]));
            if !same {
                kept.insert(s.into(), dump(&view[s]).into());
            }
        }
    }
    let (mut seed, space) = (None, told.get("product").is_some_and(|p| p == SPACE));
    for (k, v) in told {
        if k == "randomSeed" { seed = Some(v) } else { drop(paper.insert(k, v)) }
    }
    if space {
        paper.insert("threeDMode".into(), true.into()); // Desmos says it twice
    }
    rest.insert("graph".into(), paper.into());
    if let Some(seed) = seed {
        rest.insert("randomSeed".into(), seed);
    }
}

/// is an end of the viewport a formula, or not where its text says?
fn elsewhere(text: &str, there: Option<f64>) -> bool {
    let bare = text.strip_prefix('-').unwrap_or(text);
    let (body, power) = bare.split_once('e').map_or((bare, None), |(b, p)| (b, Some(p.strip_prefix('-').unwrap_or(p))));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let written = digits(&body.replacen('.', "", 1)) && body.ends_with(|c: char| c.is_ascii_digit()) && power.is_none_or(|p| !p.is_empty() && digits(p));
    let Some(v) = text.parse::<f64>().ok().filter(|_| written) else { return true };
    there.is_some_and(|there| (v - there).abs() > 1e-9 * v.abs().max(1.0))
}

/// the settings of a graph; what is left is for graph.json
pub fn take(rest: &mut Object) -> Object {
    let mut told = Object::new();
    let Some(Value::Object(paper)) = rest.get_mut("graph") else { return told };
    for (k, want) in KNOWN.iter().filter(|k| k.0 != "randomSeed") {
        if let Some(v) = paper.get(*k).filter(|v| want.fits(v)) {
            told.insert((*k).into(), v.clone());
        }
    }
    let space = |told: &Object| told.get("product").is_some_and(|p| p == SPACE);
    if space(&told) && paper.get("threeDMode") != Some(&Value::Bool(true)) {
        told.shift_remove("product"); // nothing Desmos writes
    }
    let there = |k: &str| paper.get("viewport").and_then(|v| v.get(k)).and_then(number);
    if paper.get(SECOND).and_then(Value::as_object).is_some_and(|ends| ends.iter().any(|(k, v)| v.as_str().is_some_and(|v| elsewhere(v, there(k))))) {
        told.shift_remove("viewport"); // an end is a formula, like \frac{s_{ize}}{2}, and changes with it: only Desmos's own text says that
    }
    while let Some((k, _)) = misplaced(&told) {
        told.shift_remove(&k);
    }
    paper.retain(|k, _| !told.contains_key(k) && !(k == "threeDMode" && space(&told)));
    if rest.get("randomSeed").is_some_and(|v| Text.fits(v)) {
        told.insert("randomSeed".into(), rest.shift_remove("randomSeed").unwrap());
    }
    told
}
