//! What a Desmos graph (its JSON) is made of: which fields hold formulas, and what a definition is.
use crate::formula::{normal, proper, read, show, split_define};
use crate::fragile::is_fragile;
use crate::json::{self, Object, dump};
use crate::python::{is_space, strip, without_backslashes};
use crate::tree::{Names, Node, Piece, Str, Tree, any, called, names_in};
use Node::*;
use serde_json::Value;
use std::collections::HashMap;

/// fields of an item that hold a formula
#[rustfmt::skip]
pub const FORMULAS: [&str; 15] = ["center", "width", "height", "angle", "opacity", "mask", "colorLatex", "fillOpacity", "lineOpacity", "lineWidth",
    "pointOpacity", "pointSize", "movablePointSize", "labelSize", "labelAngle"];
/// formulas one level further down
#[rustfmt::skip]
pub const INSIDE: [(&str, &[&str]); 11] = [("clickableInfo", &["latex"]), ("slider", &["min", "max", "step", "animationPeriod"]), ("domain", &["min", "max"]),
    ("parametricDomain", &["min", "max"]), ("polarDomain", &["min", "max"]), ("parametricDomain3Du", &["min", "max"]), ("parametricDomain3Dv", &["min", "max"]),
    ("parametricDomain3Dr", &["min", "max"]), ("parametricDomain3Dphi", &["min", "max"]), ("cdf", &["min", "max"]), ("vizProps", &["binAlignment", "breadth", "axisOffset"])];

/// has it something no graph of Desmos has: a slider that is a number, a formula that is a list?
pub fn is_odd(e: &Object) -> bool {
    INSIDE.iter().any(|(k, _)| e.get(*k).is_some_and(|v| !v.is_object() && (!v.is_null() || *k == "slider"))) || e.get("latex").is_some_and(|v| is_truthy(Some(v)) && !v.is_string())
}

/// a text of an item; "" if it has none
pub fn text_of<'a>(e: &'a Object, key: &str) -> &'a str {
    e.get(key).and_then(Value::as_str).unwrap_or("")
}

/// `if x` of Python
pub fn is_truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(yes)) => *yes,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(xs)) => !xs.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// a graph file: its JSON, or that JSON as a quoted text (what copying Calc.getState() out of a console gives)
pub fn load(text: &str) -> Result<Object, String> {
    let text = strip(text);
    let quote = text.chars().next().filter(|c| matches!(c, '\'' | '"') && text.ends_with(*c));
    let mut state = None;
    if quote.is_some() {
        let inside = text.get(1..text.len() - 1).unwrap_or("");
        state = Some(match json::parse(text) {
            Ok(Value::String(s)) => s,
            _ if inside.contains("\\\\") => without_backslashes(inside),
            _ => inside.into(),
        });
    }
    match json::parse(state.as_deref().unwrap_or(text))? {
        Value::Object(state) => Ok(whole(state)),
        _ => Err("this is no graph".into()),
    }
}

/// how a slider moves: the word of the source, and what Desmos calls it
pub const MOVES: [(&str, &str); 4] = [("playing", "isPlaying"), ("reversed", "playDirection"), ("loopMode", "loopMode"), ("period", "animationPeriod")];

/// the ends of a slider that Desmos leaves out because they are as in the beginning
pub fn say_ends(e: &mut Object) {
    let Some(Value::Object(s)) = e.get_mut("slider") else { return };
    for (end, hard, usual) in [("min", "hardMin", "-10"), ("max", "hardMax", "10")] {
        if is_truthy(s.get(hard)) && !is_truthy(s.get(end)) {
            s.insert(end.into(), usual.into());
        }
    }
}

/// what Desmos leaves out, a program says: also where a picture is and how large
pub fn whole(mut state: Object) -> Object {
    items_mut(&mut state).for_each(say_ends);
    for e in items_mut(&mut state).filter(|e| text_of(e, "type") == "image") {
        for (key, usual) in [("center", "\\left(0,0\\right)"), ("width", "10"), ("height", "10")] {
            e.entry(key).or_insert_with(|| usual.into());
        }
    }
    if items(&state).is_empty() {
        return state;
    }
    let mut spell = |s: &mut String| if let Some(new) = proper(s) { *s = new };
    for e in items_mut(&mut state) {
        spots(e, &mut |_, s| spell(s));
    }
    ticker_spots(&mut state, &mut spell);
    state
}

/// the text of a graph file: one item per line, so that a diff shows what changed
pub fn save(state: &Object) -> String {
    let rows: Vec<String> = state.iter().map(|(k, v)| match v {
        Value::Object(parts) if k == "expressions" => {
            let inner: Vec<String> = parts.iter().map(|(a, b)| match b {
                Value::Array(list) if a == "list" => {
                    let items: Vec<String> = list.iter().map(|e| format!("      {}", dump(e))).collect();
                    format!("    {}: [\n{}\n    ]", quoted(a), items.join(",\n"))
                }
                b => format!("    {}: {}", quoted(a), dump(b)),
            }).collect();
            format!("  \"expressions\": {{\n{}\n  }}", inner.join(",\n"))
        }
        v => format!("  {}: {}", quoted(k), dump(v)),
    }).collect();
    format!("{{\n{}\n}}\n", rows.join(",\n"))
}

fn quoted(s: &str) -> String {
    dump(&Value::from(s))
}

/// a place in an item that holds a formula
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    /// of a table: the number of its column
    pub column: Option<usize>,
    /// "slider", "domain" ...: the formula stands in there
    pub inside: Option<&'static str>,
    pub key: String,
}

impl Spot {
    /// is it the formula of the item itself?
    pub fn is_main(&self) -> bool {
        self.key == "latex" && self.column.is_none() && self.inside.is_none()
    }
}

/// every formula of an item, in order, to be read or changed
pub fn spots(e: &mut Object, f: &mut dyn FnMut(&Spot, &mut String)) {
    spots_of(e, None, f);
}

fn spots_of(e: &mut Object, column: Option<usize>, f: &mut dyn FnMut(&Spot, &mut String)) {
    let mut at = |e: &mut Object, inside, key: &str| {
        if let Some(Value::String(s)) = e.get_mut(key) {
            f(&Spot { column, inside, key: key.into() }, s);
        }
    };
    for key in ["latex"].into_iter().chain(FORMULAS) {
        at(e, None, key);
    }
    for (inside, keys) in INSIDE {
        if let Some(Value::Object(o)) = e.get_mut(inside) {
            keys.iter().for_each(|key| at(o, Some(inside), key));
        }
    }
    let Some(Value::Array(columns)) = e.get_mut("columns") else { return };
    for (n, c) in columns.iter_mut().enumerate() {
        let Value::Object(c) = c else { continue };
        spots_of(c, Some(n), f);
        if let Some(Value::Array(values)) = c.get_mut("values") {
            for (i, v) in values.iter_mut().enumerate() {
                if let Value::String(s) = v {
                    f(&Spot { column: Some(n), inside: Some("values"), key: i.to_string() }, s);
                }
            }
        }
    }
}

/// the formulas of an item, to be read only
pub fn formulas_of(e: &Object) -> Vec<(Spot, String)> {
    let mut out = vec![];
    spots(&mut e.clone(), &mut |spot, s| out.push((spot.clone(), std::mem::take(s))));
    out
}

pub fn items(state: &Object) -> &[Value] {
    state.get("expressions").and_then(|x| x.get("list")).and_then(Value::as_array).map_or(&[], |list| list)
}

pub fn items_mut(state: &mut Object) -> impl Iterator<Item = &mut Object> {
    let list = state.get_mut("expressions").and_then(|x| x.get_mut("list")).and_then(Value::as_array_mut);
    list.into_iter().flatten().filter_map(Value::as_object_mut)
}

pub fn ticker_spots(state: &mut Object, f: &mut dyn FnMut(&mut String)) {
    let Some(Value::Object(ticker)) = state.get_mut("expressions").and_then(|x| x.get_mut("ticker")) else { return };
    for key in ["handlerLatex", "minStepLatex"] {
        if let Some(Value::String(s)) = ticker.get_mut(key) {
            f(s);
        }
    }
}

/// the names defined with parameters. prefix: how notes that keep a definition start
pub fn functions(state: &Object, prefix: Option<&str>) -> Names {
    let (mut out, mut curves) = (Names::new(), 0);
    for formula in items(state).iter().filter_map(Value::as_object).map(|e| formula_of(e, prefix)) {
        let d = split_define(formula);
        curves += usize::from(d.name.as_deref() == Some("r") || starts_radius(formula));
        out.extend(d.name.filter(|_| d.params.is_some()));
    }
    if curves > 1 {
        out.remove("r"); // r(t)=... beside r=...: two curves, and r(2) is a mistake in Desmos
    }
    out
}

/// r=...
fn starts_radius(formula: &str) -> bool {
    let after = |mut s: &str| {
        while let Some(rest) = s.strip_prefix("\\ ").or_else(|| s.strip_prefix(is_space)) {
            s = rest;
        }
        s.to_string()
    };
    after(formula).strip_prefix('r').is_some_and(|s| after(s).starts_with('='))
}

pub fn formula_of<'a>(e: &'a Object, prefix: Option<&str>) -> &'a str {
    let kind = text_of(e, "type");
    if let Some(prefix) = prefix.filter(|p| !p.is_empty())
        && kind == "text"
        && let Some(formula) = text_of(e, "text").strip_prefix(prefix)
    {
        return formula;
    }
    if kind == "expression" { text_of(e, "latex") } else { "" }
}

/// the same graph with every formula in its normal form; nothing else changes
pub fn normal_state(state: &Object, prefix: Option<&str>) -> Object {
    let mut state = state.clone();
    let fns = functions(&state, prefix);
    for e in items_mut(&mut state) {
        spots(e, &mut |spot, s| *s = if spot.is_main() { normal(s, &fns) } else { show(&read(s, &fns)) });
        if let Some(Value::String(label)) = e.get_mut("label") {
            *label = labels(label, &mut |n, _| Some(format!("${{{}}}", n.replace(['{', '}'], ""))));
        }
        let formula = formula_of(e, prefix).to_string();
        if text_of(e, "type") == "text" && !formula.is_empty() {
            e.insert("text".into(), format!("{}{}", prefix.unwrap_or(""), normal(&formula, &fns)).into());
        }
    }
    ticker_spots(&mut state, &mut |s| *s = show(&read(s, &fns)));
    state
}

/// a label with every ${R_ound} or ${R_{ound}} replaced by f(name, had it braces?); None: it stays
pub fn labels(text: &str, f: &mut dyn FnMut(&str, bool) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find("${") {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match graph_name(&rest[2..]) {
            Some((name, braces, size)) => {
                out.push_str(&f(&name, braces).filter(|s| !s.is_empty()).unwrap_or_else(|| rest[..2 + size].into()));
                rest = &rest[2 + size..];
            }
            None => {
                out.push_str("${");
                rest = &rest[2..];
            }
        }
    }
    out + rest
}

/// `R_{ound}}`, `R_ound}` or `R}` at the start of a text: (the name, has it braces, how long that is)
fn graph_name(s: &str) -> Option<(String, bool, usize)> {
    let letter = s.chars().next().filter(char::is_ascii_alphabetic)?;
    let rest = &s[1..];
    if rest.starts_with('}') {
        return Some((letter.into(), false, 2));
    }
    let index = rest.strip_prefix('_')?;
    let inside = index.strip_prefix('{').unwrap_or(index);
    let size = inside.bytes().take_while(u8::is_ascii_alphanumeric).count();
    let braces = inside.len() < index.len();
    if size == 0 || !inside[size..].starts_with(if braces { "}}" } else { "}" }) {
        return None;
    }
    Some((format!("{letter}_{{{}}}", &inside[..size]), braces, 3 + size + 2 * usize::from(braces)))
}

/// `data:image/png;base64,` at the start of an address: (png, what follows)
pub fn picture_in(url: &str) -> Option<(&str, &str)> {
    let (kind, data) = url.strip_prefix("data:image/")?.split_once(";base64,")?;
    (!kind.is_empty() && kind.bytes().all(|b| b.is_ascii_lowercase() || b == b'+')).then_some((kind, data))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Number,
    Point,
    Shape,
    Color,
    Matrix,
    Action,
    Equation,
}

impl What {
    pub fn word(self) -> &'static str {
        match self {
            What::Number => "number",
            What::Point => "point",
            What::Shape => "shape",
            What::Color => "color",
            What::Matrix => "matrix",
            What::Action => "action",
            What::Equation => "equation",
        }
    }
}

/// what Desmos calls the products a graph belongs to
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Product {
    Geometry,
    Space,
}

/// None: the graphing calculator
pub fn product(state: &Object) -> Option<Product> {
    match state.get("graph")?.get("product")?.as_str()? {
        crate::settings::GEOMETRY => Some(Product::Geometry),
        crate::settings::SPACE => Some(Product::Space),
        _ => None,
    }
}

/// the folder of the objects of a construction
pub const CONSTRUCTION: &str = "**dcg_geo_folder**";
/// z = x * y is a surface in space, as y = x^2 is a curve everywhere
pub const SURFACE: [&str; 3] = ["z", "ρ", "r"];
/// letters that mean something in space, and can't be defined there
pub const ONLY_THERE: [&str; 3] = ["z", "ρ", "φ"];
/// (u, v, u * v) is a surface, too, unless they are defined
const OF_SURFACES: [&str; 2] = ["u", "v"];

/// the letters that mean something by themselves in this product, beside those of every graph
pub fn letters(rest: &Object, defined: impl Fn(&str) -> bool) -> Vec<&'static str> {
    if product(rest) != Some(Product::Space) {
        return vec![];
    }
    ONLY_THERE.into_iter().chain(OF_SURFACES.into_iter().filter(|n| !defined(n))).collect()
}

/// what a function of a construction makes
fn makes(f: &str) -> Option<&'static str> {
    Some(match f {
        "midpoint" | "glider" | "intersection" | "strictintersection" | "center" | "start" | "end" => "point",
        "segment" => "segment",
        "line" | "parallel" | "perpendicular" => "line",
        "ray" | "anglebisector" => "ray",
        "vector" => "vector",
        "polygon" => "polygon",
        "circle" => "circle",
        "arc" => "arc",
        "angle" | "directedangle" | "coterminal" | "supplement" => "angle",
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Makes {
    /// "point", "segment", "circle" ...
    Is(&'static str),
    /// what the function is given at this place
    Given(usize),
}

pub type Trees = HashMap<Str, Tree>;
pub type Params = HashMap<Str, Vec<Str>>;

/// what a formula of a construction makes. seen: the definitions this stands in
pub fn object_of(x: &Tree, trees: &Trees, params: &Params, seen: &[Str]) -> Option<Makes> {
    use Makes::*;
    let _room = crate::room::enter()?;
    let x = &called(x);
    let given = seen.last().and_then(|n| params.get(n));
    let takes = |n: &Str| params.get(n).is_some_and(|own| !own.is_empty());
    let inner = |n: &Str| object_of(trees.get(n).filter(|_| !seen.contains(n))?, trees, params, &[seen, std::slice::from_ref(n)].concat());
    match &**x {
        Group(xs) => (xs.len() == 2).then_some(Is("point")),
        Name(n) => match given.and_then(|own| own.iter().position(|p| p == n)) {
            Some(place) => Some(Given(place)),
            None => inner(n).filter(|_| !takes(n)),
        },
        Builtin(f, xs, _) => match (&**f, xs.first()) {
            ("translate" | "rotate" | "dilate" | "reflect", Some(y)) => object_of(y, trees, params, seen), // gives what it is given, elsewhere
            (f, _) => makes(f).map(Is),
        },
        Call(n, xs, _) => match inner(n)? {
            Given(place) => object_of(xs.get(place)?, trees, params, seen),
            made => Some(made),
        },
        Member(_, part) => makes(part).map(Is),
        _ => None,
    }
}

/// the color Desmos gives a new object of a construction
pub fn tint(name: &Str, trees: &Trees, params: &Params) -> &'static str {
    if params.get(name).is_some_and(|own| !own.is_empty()) {
        return "#aaaaaa";
    }
    match trees.get(name).and_then(|x| object_of(x, trees, params, &[])) {
        Some(Makes::Is("point")) => "#6042a6",
        Some(Makes::Is("circle" | "arc")) => "#388c46",
        Some(Makes::Is("angle")) => "#000000",
        _ => "#2d70b3",
    }
}

/// names that are no definitions: is it a list?
pub type Lists = HashMap<Str, bool>;

/// what the definitions are: numbers, points, actions ... or lists of them
#[derive(Default)]
pub struct Kinds {
    pub trees: Trees,
    pub params: Params,
    /// points have three parts
    pub space: bool,
    known: HashMap<Str, What>,
    /// is a function's result a list, when these of its values are?
    given: HashMap<(Str, Vec<bool>), bool>,
    /// is a definition a list, whatever its values are?
    lists: HashMap<Str, bool>,
    /// how often that was asked while it was looked at: a definition that needs itself
    cut: usize,
    strange: HashMap<Str, bool>,
}

fn first_decides(f: &str) -> bool {
    matches!(f, "join" | "sort" | "shuffle" | "unique" | "random" | "mean" | "total" | "repeat" | "max" | "min" | "median")
}

fn made_by(f: &str) -> Option<What> {
    Some(match f {
        "polygon" | "segment" | "line" | "ray" | "vector" | "circle" | "arc" | "triangle" | "histogram" | "dotplot" | "boxplot" | "rotate" | "dilate"
        | "translate" | "reflect" | "parallel" | "perpendicular" | "anglebisector" | "segments" | "sphere" => What::Shape,
        "rgb" | "hsv" | "okhsv" | "oklab" | "oklch" | "lab" => What::Color,
        "midpoint" | "glider" | "intersection" | "center" | "start" | "end" | "vertices" => What::Point,
        "transpose" | "rref" | "rows" | "columns" => What::Matrix,
        _ => return None,
    })
}

/// one value made of a list
fn makes_one(f: &str) -> bool {
    matches!(
        f,
        "total" | "length" | "count" | "mean" | "median" | "max" | "min" | "stdev" | "stdevp" | "var" | "varp" | "mad" | "cov" | "covp" | "corr" | "spearman" | "polygon"
            | "discretedist" | "ztest" | "ttest" | "zproptest" | "chisqtest" | "chisqgof" | "tscore"
    )
}

/// a part of an object: ball.center
fn is_part(f: &str) -> bool {
    matches!(f, "center" | "start" | "end" | "vertices" | "segments")
}

/// parts of a polygon, a list
fn is_piece(f: &str) -> bool {
    matches!(f, "vertices" | "segments" | "angles" | "directedangles")
}

/// a list of matrices
fn makes_matrices(f: &str) -> bool {
    matches!(f, "rows" | "columns")
}

impl Kinds {
    pub fn new(trees: Trees, params: Params, space: bool) -> Self {
        Kinds { trees, params, space, ..Kinds::default() }
    }

    pub fn of(&mut self, name: &Str) -> What {
        if let Some(known) = self.known.get(name) {
            return *known;
        }
        let mut what = What::Number;
        self.known.insert(name.clone(), what); // a name that needs itself
        if let Some(tree) = self.trees.get(name).cloned() {
            let own = self.params.get(name).cloned().unwrap_or_default();
            what = self.kind(&tree, &own);
            self.known.insert(name.clone(), what);
        }
        what
    }

    fn first_special<'a>(&mut self, xs: impl IntoIterator<Item = &'a Tree>, own: &[Str]) -> What {
        xs.into_iter().map(|x| self.kind(x, own)).find(|what| *what != What::Number).unwrap_or(What::Number)
    }

    /// own: names that are no definitions
    pub fn kind(&mut self, x: &Tree, own: &[Str]) -> What {
        let Some(_room) = crate::room::enter() else { return What::Number };
        let x = &called(x);
        match &**x {
            Set(..) => What::Action,
            Name(n) => if own.contains(n) { What::Number } else { self.of(n) },
            Call(f, ..) => self.of(f),
            Builtin(f, xs, _) => match (made_by(f), xs.first()) {
                (Some(what), _) => what,
                (None, Some(x)) if first_decides(f) => self.kind(x, own),
                _ => What::Number,
            },
            Op(..) => {
                let (mut parts, mut at) = (vec![], x);
                while let Op(_, a, b, _) = &**at {
                    parts.push(b);
                    at = a;
                }
                parts.push(at);
                let kinds: Vec<What> = parts.into_iter().rev().map(|y| self.kind(y, own)).filter(|what| *what != What::Number).collect();
                let other = kinds.iter().find(|what| **what != What::Matrix); // a matrix times a point is a point
                other.or(kinds.first()).copied().unwrap_or(What::Number)
            }
            Matrix(_) | Grid(_) => What::Matrix,
            At(_, xs) if let Some(Cell(rows, columns)) = xs.first().map(|x| &**x) && [rows, columns].iter().all(|ys| matches!(&ys[..], [y] if !self.several(y, own))) => What::Number,
            Member(_, part) if is_part(part) || made_by(part) == Some(What::Matrix) => made_by(part).unwrap_or(What::Matrix),
            Neg(a) | At(a, _) | For(a, _) | With(a, _) => self.kind(a, own),
            List(xs) => xs.first().map_or(What::Number, |x| self.kind(x, own)),
            Group(xs) => {
                if xs.iter().any(|y| self.kind(y, own) == What::Action) {
                    What::Action
                } else if xs.len() == 2 || self.space && xs.len() == 3 {
                    What::Point
                } else {
                    What::Number
                }
            }
            When(cases, other) => self.first_special(cases.iter().map(|(_, v)| v).chain(other), own),
            Compare(..) => What::Equation,
            Latex(pieces) if pieces.iter().any(|p| matches!(p, Piece::Name(n) if matches!(&**n, Name(n) if matches!(&**n, "x" | "y")))) => What::Equation,
            _ => What::Number,
        }
    }

    /// A[x; 1] takes several rows when x is a list
    fn several(&mut self, x: &Tree, own: &[Str]) -> bool {
        matches!(**x, Range(..)) || self.many(x, &own.iter().map(|n| (n.clone(), false)).collect())
    }

    /// is this a list? What a parameter is isn't known: it counts as one value
    pub fn many(&mut self, x: &Tree, own: &Lists) -> bool {
        self.many_in(x, own, &[])
    }

    /// seen: the functions this stands in
    fn many_in(&mut self, x: &Tree, own: &Lists, seen: &[Str]) -> bool {
        let Some(_room) = crate::room::enter() else { return false };
        let x = &called(x);
        match &**x {
            List(_) | For(..) | Range(..) => true,
            Name(n) => own.get(n).copied().unwrap_or_else(|| self.defined_many(n, seen)),
            Call(n, xs, _) => {
                let params = self.params.get(n).filter(|p| !p.is_empty() && p.len() == xs.len()).cloned();
                if let (Some(params), Some(tree)) = (params, self.trees.get(n).filter(|_| !seen.contains(n)).cloned()) {
                    let given: Vec<bool> = xs.iter().map(|y| self.many_in(y, own, seen)).collect(); // with what it is given here
                    if let Some(known) = self.given.get(&(n.clone(), given.clone())) {
                        return *known;
                    }
                    let inner = params.into_iter().zip(given.iter().copied()).collect();
                    let many = self.many_in(&tree, &inner, &[seen, std::slice::from_ref(n)].concat());
                    self.given.insert((n.clone(), given), many);
                    return many;
                }
                self.defined_many(n, seen) || self.any_many(xs, own, seen)
            }
            Slope(n, xs) => self.defined_many(n, seen) || self.any_many(xs, own, seen),
            Builtin(f, xs, _) => match (&**f, &xs[..]) {
                ("sum" | "prod" | "int", [x]) if matches!(**x, For(..)) => x.children().first().is_some_and(|y| self.many_in(y, own, seen)), // one sum, unless what is added is a list
                ("max" | "min", [_, _, ..]) => self.any_many(xs, own, seen), // max(1, list) compares each with 1
                ("join" | "sort" | "shuffle" | "unique" | "repeat", _) => true,
                ("quantile" | "quartile", [_, shares @ ..]) => self.any_many(shares, own, seen), // quantile(list, [0.1, 0.9]): one for each share
                ("gcd" | "lcm", [_]) => false,
                ("random", [from]) => !self.many_in(from, own, seen), // random(list) picks one, random(3) and random(list, 1) make a list
                ("random", [_, ..]) => true,
                (f, _) => makes_matrices(f) || is_piece(f) || !makes_one(f) && self.any_many(xs, own, seen),
            },
            With(a, binds) => {
                let mut inner = own.clone();
                for (n, v) in binds {
                    let many = self.many_in(v, own, seen);
                    inner.insert(n.clone(), many);
                }
                self.many_in(a, &inner, seen)
            }
            At(a, xs) => if matches!(xs.first().map(|x| &**x), Some(Cell(..))) { self.many_in(a, own, seen) } else { self.any_many(xs, own, seen) },
            Grid(_) => false,
            Member(a, part) => makes_matrices(part) || is_piece(part) || !makes_one(part) && &**part != "random" && self.many_in(a, own, seen),
            Op(..) => {
                let (mut parts, mut at) = (vec![], x);
                while let Op(_, a, b, _) = &**at {
                    parts.push(b);
                    at = a;
                }
                self.many_in(at, own, seen) || parts.into_iter().rev().any(|b| self.many_in(b, own, seen))
            }
            _ => x.children().into_iter().any(|y| self.many_in(y, own, seen)),
        }
    }

    fn any_many(&mut self, xs: &[Tree], own: &Lists, seen: &[Str]) -> bool {
        xs.iter().any(|y| self.many_in(y, own, seen))
    }

    /// is this definition a list, by itself?
    fn defined_many(&mut self, n: &Str, seen: &[Str]) -> bool {
        let Some(tree) = self.trees.get(n).cloned() else { return false };
        if seen.contains(n) {
            self.cut += 1;
            return false;
        }
        if let Some(known) = self.lists.get(n) {
            return *known;
        }
        let cut = self.cut;
        let inner = self.params.get(n).into_iter().flatten().map(|p| (p.clone(), false)).collect();
        let many = self.many_in(&tree, &inner, &[seen, std::slice::from_ref(n)].concat());
        if self.cut == cut || seen.is_empty() {
            self.lists.insert(n.clone(), many); // else known only for this way here
        }
        many
    }

    /// does this need something whose type isn't known: a hidden function, or a formula left as latex?
    pub fn unsure(&mut self, x: &Tree) -> bool {
        let Some(_room) = crate::room::enter() else { return false };
        any(x, |y| match &**y {
            Latex(_) => true,
            Builtin(f, ..) => is_fragile(f),
            Name(n) | Call(n, ..) | Slope(n, _) => self.is_strange(n),
            _ => false,
        })
    }

    fn is_strange(&mut self, n: &Str) -> bool {
        if let Some(known) = self.strange.get(n) {
            return *known;
        }
        let Some(tree) = self.trees.get(n).cloned() else { return false };
        self.strange.insert(n.clone(), false); // a name that needs itself
        let strange = self.unsure(&tree);
        self.strange.insert(n.clone(), strange);
        strange
    }

    /// does Desmos draw this when it isn't hidden? Of functions those that make a number out of one number, whatever that is called
    pub fn draws(&mut self, x: &Tree, params: Option<&[Str]>, complex: bool) -> bool {
        let kind = self.kind(x, params.unwrap_or(&[]));
        if params.is_none() && object_of(x, &self.trees, &self.params, &[]) == Some(Makes::Is("angle")) {
            return true;
        }
        if self.space {
            // functions of x, y or both are surfaces there; formulas behind a name are not
            return match params {
                Some(own) => kind == What::Number && !own.is_empty() && own.iter().all(|p| matches!(&**p, "x" | "y")),
                None => matches!(kind, What::Point | What::Shape | What::Equation),
            };
        }
        match params {
            Some([p]) => kind == What::Number && (&**p == "x" || !complex) && !opens(x, p),
            Some(_) => false,
            None => {
                let is_plot = matches!(&**x, Builtin(f, ..) if matches!(&**f, "normaldist" | "tdist" | "chisqdist" | "uniformdist" | "binomialdist" | "poissondist" | "geodist"));
                let mut free = names_in(x).into_iter().filter(|n| matches!(&**n, "x" | "y" | "t" | "\\theta") || complex && &**n == "i");
                is_plot || matches!(kind, What::Point | What::Shape | What::Equation) || free.any(|n| !self.trees.contains_key(&n))
            }
        }
    }
}

/// is something of `own` read, an element or .x? Then it is a list or a point
fn opens(x: &Tree, own: &Str) -> bool {
    any(x, |y| matches!(&**y, At(a, _) | Member(a, _) if matches!(&**a, Name(n) if n == own)))
}
