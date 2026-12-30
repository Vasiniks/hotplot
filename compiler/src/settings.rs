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
}
use Want::*;

const ARROWS: Want = One(&["NONE", "POSITIVE", "BOTH"]);
const SCALES: Want = One(&["linear", "logarithmic"]);
const KNOWN: [(&str, Want); 24] = [
    ("viewport", View), ("showGrid", Switch), ("showXAxis", Switch), ("showYAxis", Switch), ("xAxisNumbers", Switch), ("yAxisNumbers", Switch), ("polarNumbers", Switch),
    ("xAxisStep", Step), ("yAxisStep", Step), ("xAxisMinorSubdivisions", Whole), ("yAxisMinorSubdivisions", Whole), ("xAxisArrowMode", ARROWS), ("yAxisArrowMode", ARROWS),
    ("xAxisLabel", Text), ("yAxisLabel", Text), ("xAxisScale", SCALES), ("yAxisScale", SCALES), ("polarMode", Switch), ("degreeMode", Switch), ("squareAxes", Switch),
    ("restrictGridToFirstQuadrant", Switch), ("userLockedViewport", Switch), ("complex", Switch), ("randomSeed", Text),
];
const SIDES: [&str; 4] = ["xmin", "ymin", "xmax", "ymax"];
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
            One(all) => all.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(" or "),
        }
    }

    fn fits(self, v: &Value) -> bool {
        match self {
            View => v.as_object().is_some_and(|v| {
                let [Some(left), Some(low), Some(right), Some(high)] = SIDES.map(|s| v.get(s).and_then(number)) else { return false };
                v.len() == 4 && left < right && low < high
            }),
            Switch => v.is_boolean(),
            Step => number(v).is_some_and(|x| x > 0.0),
            Whole => matches!(v, Value::Number(n) if n.to_string().bytes().all(|b| b.is_ascii_digit())),
            Text => v.is_string(),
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
        let [x, y] = &parts[..] else { return None };
        let ([a, from, to, till], [b, low, to2, high]) = (<[&str; 4]>::try_from(&x[..]).ok()?, <[&str; 4]>::try_from(&y[..]).ok()?);
        if (a, to, b, to2) != ("x", "to", "y", "to") {
            return None;
        }
        return SIDES.iter().zip([from, low, till, high]).map(|(s, n)| Some((s.to_string(), read_number(n)?))).collect::<Option<Object>>().map(Value::Object);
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
    Ok(out)
}

pub fn write(told: &Object) -> String {
    let line = |(k, v): (&String, &Value)| match v {
        Value::Object(v) => format!("{k}: x {} to {}, y {} to {}\n", dump(&v["xmin"]), dump(&v["xmax"]), dump(&v["ymin"]), dump(&v["ymax"])),
        Value::Bool(b) => format!("{k}: {}\n", if *b { "yes" } else { "no" }),
        v => format!("{k}: {}\n", dump(v)),
    };
    told.iter().map(line).collect()
}

/// graph.json with the settings in it
pub fn put(rest: &mut Object, told: Object) {
    let mut paper = rest.get("graph").and_then(Value::as_object).cloned().unwrap_or_default();
    if let (Some(Value::Object(kept)), Some(view)) = (paper.get_mut(SECOND), told.get("viewport")) {
        for s in SIDES {
            let same = kept.get(s).and_then(|v| v.as_str().map_or_else(|| number(v), |t| t.trim().parse().ok())).is_some_and(|x| Some(x) == number(&view[s]));
            if !same {
                kept.insert(s.into(), dump(&view[s]).into());
            }
        }
    }
    let mut seed = None;
    for (k, v) in told {
        if k == "randomSeed" { seed = Some(v) } else { drop(paper.insert(k, v)) }
    }
    rest.insert("graph".into(), paper.into());
    if let Some(seed) = seed {
        rest.insert("randomSeed".into(), seed);
    }
}

/// the settings of a graph; what is left is for graph.json
pub fn take(rest: &mut Object) -> Object {
    let mut told = Object::new();
    let Some(Value::Object(paper)) = rest.get_mut("graph") else { return told };
    for (k, want) in KNOWN.iter().filter(|k| k.0 != "randomSeed") {
        if paper.get(*k).is_some_and(|v| want.fits(v)) {
            told.insert((*k).into(), paper.shift_remove(*k).unwrap());
        }
    }
    if rest.get("randomSeed").is_some_and(|v| Text.fits(v)) {
        told.insert("randomSeed".into(), rest.shift_remove("randomSeed").unwrap());
    }
    told
}
