//! Values in and out: for people, and as JSON the way the comparison with Desmos reads them.
use crate::row::Row;
use crate::graph::Graph;
use crate::num::{float, literal, Num};
use crate::parse::{Ast, Names};
use crate::value::{Data, Fact, Point, Thing, Ty, Val};
use serde_json::{json, Value as Json};
use std::rc::Rc;

/// the numbers Desmos itself gives its kinds
pub fn code_of(ty: Ty) -> u32 {
    match ty {
        Ty::Num => 1,
        Ty::Point => 3,
        Ty::Action => 5,
        Ty::Nums => 7,
        Ty::Points => 9,
        Ty::Empty => 11,
        Ty::Color => 14,
        Ty::Colors => 15,
        Ty::Polygon => 16,
        Ty::Polygons => 17,
        Ty::Segment => 18,
        Ty::Segments => 19,
        Ty::Turn => 32,
        Ty::Turns => 33,
        Ty::Cond => 2,
        Ty::Conds => 8,
        Ty::Thing(t) => of_thing(t),
        Ty::Things(t) => of_thing(t) + 1,
    }
}
const THINGS: [(Thing, u32); 25] = [(Thing::Complex, 38), (Thing::Matrix, 42), (Thing::Angle, 46), (Thing::Tone, 50), (Thing::Spread, 58), (Thing::Interval, 60), (Thing::MeanT, 62), (Thing::MeansT, 64),
    (Thing::MeanZ, 66), (Thing::MeansZ, 68), (Thing::PartZ, 70), (Thing::PartsZ, 72), (Thing::Fit, 78), (Thing::Independence, 80), (Thing::ZTest, 82), (Thing::TTest, 84), (Thing::SlopeT, 76), (Thing::Space, 100),
    (Thing::Circle, 20), (Thing::Arc, 22), (Thing::Line, 24), (Thing::Ray, 26), (Thing::Corner, 28), (Thing::Turning, 30), (Thing::Vector, 44)];
fn of_thing(t: Thing) -> u32 {
    THINGS.iter().find(|x| x.0 == t).map_or(0, |x| x.1)
}

fn number(n: Num) -> Json {
    let x = n.v();
    if x.is_nan() { json!("nan") } else if x.is_infinite() { json!(if x > 0.0 { "inf" } else { "-inf" }) } else { json!(x) }
}
fn points(l: &[Point]) -> Json {
    l.iter().map(|p| Json::from(vec![number(p[0]), number(p[1])])).collect()
}
pub fn to_json(v: &Val) -> Json {
    match v {
        Val::None => Json::Null,
        Val::Num(n) => number(*n),
        Val::Point(p) => p.iter().map(|&n| number(n)).collect(),
        Val::Color(p) => p.iter().map(|&n| number(n)).collect(),
        Val::Nums(l) => l.iter().map(|&n| number(n)).collect(),
        Val::Points(l) => points(l),
        Val::Polygon(l) => points(l),
        Val::Polygons(l) => l.iter().map(|p| points(p)).collect(),
        Val::Colors(l) => l.iter().map(|p| p.iter().map(|&n| number(n)).collect::<Json>()).collect(),
        Val::Thing(d) => thing_to_json(d),
        Val::Things(l) => l.iter().map(|d| thing_to_json(d)).collect(),
    }
}
fn thing_to_json(d: &Data) -> Json {
    match d {
        Data::Facts(Thing::Angle, f) => f.iter().map(|f| if let Fact::One(n) = f { number(*n) } else { Json::Null }).next().unwrap_or(Json::Null),
        Data::Facts(t, _) if crate::shapes::is_shape(*t) => {
            let mut at = 0;
            crate::shapes::groups(*t).iter().map(|&n| { at += n; if n == 1 { number(d.fact(at - 1)) } else { (at - n..at).map(|i| number(d.fact(i))).collect() } }).collect()
        }
        Data::Facts(_, f) => f.iter().map(|f| match f { Fact::One(n) => number(*n), Fact::Many(l) => l.iter().map(|&x| number(float(x))).collect() }).collect(),
        Data::Matrix { wide, cells } => cells.chunks((*wide).max(1)).map(|r| r.iter().map(|&n| number(n)).collect::<Json>()).collect(),
        Data::Spread(_) | Data::Fitted(_) | Data::None => Json::Null,
    }
}

fn read_number(j: &Json) -> Num {
    match j {
        Json::Number(n) => literal_or_float(n.as_f64().unwrap_or(f64::NAN)),
        Json::String(s) if s == "inf" => float(f64::INFINITY),
        Json::String(s) if s == "-inf" => float(f64::NEG_INFINITY),
        _ => crate::num::NAN,
    }
}
/// a number that comes as text or from an action counts as the fraction it is written as
pub fn literal_or_float(x: f64) -> Num {
    let s = format!("{}", x.abs());
    if !x.is_finite() || s.len() > 17 {
        return float(x);
    }
    let n = literal(&s);
    if x < 0.0 { n.neg() } else { n }
}

// ---------------------------------------------------------------- what an action writes

/// A number as Desmos writes it into a formula: like JavaScript, 2e21 as 2\\cdot 10^{21}.
pub fn number_text(n: Num) -> String {
    let x = n.v();
    if x == 0.0 {
        return "0".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "\\infty" } else { "-\\infty" }.into();
    }
    if (1e-6..1e21).contains(&x.abs()) {
        return format!("{x}");
    }
    let s = format!("{x:e}");
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    if m == "1" { format!("10^{{{e}}}") } else { format!("{m}\\cdot 10^{{{e}}}") }
}
/// what that text is worth when it is read again: the same number, or for very large and small ones the product
fn number_again(n: Num) -> Num {
    let x = n.v();
    if n.d == 1.0 {
        return if x == 0.0 { crate::num::ZERO } else { n };
    }
    if !x.is_finite() || (1e-6..1e21).contains(&x.abs()) {
        return literal_or_float(x);
    }
    let s = format!("{x:e}");
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let power = |e: &str| crate::num::int(10).pow(float(e.parse().unwrap_or(0.0)));
    let size = literal(m.trim_start_matches('-')).mul(power(e));
    if x < 0.0 { size.neg() } else { size }
}

/// a value as the text an action writes into the formula of its name
pub fn latex(v: &Val) -> String {
    let point = |p: &Point| format!("\\left({},{}\\right)", number_text(p[0]), number_text(p[1]));
    let polygon = |p: &[Point]| format!("\\operatorname{{polygon}}\\left({}\\right)", p.iter().map(point).collect::<Vec<_>>().join(","));
    let color = |c: &[Num; 3]| format!("\\operatorname{{rgb}}\\left({}\\right)", c.iter().map(|n| number_text(float(n.v().clamp(0.0, 255.0)))).collect::<Vec<_>>().join(","));
    let list = |l: Vec<String>| format!("\\left[{}\\right]", l.join(","));
    match v {
        Val::None => String::new(),
        Val::Num(n) => number_text(*n),
        Val::Point(p) => point(p),
        Val::Polygon(p) => polygon(p),
        Val::Color(c) => color(c),
        Val::Nums(l) => list(l.iter().map(|&n| number_text(n)).collect()),
        Val::Points(l) => list(l.iter().map(point).collect()),
        Val::Polygons(l) => list(l.iter().map(|p| polygon(p)).collect()),
        Val::Colors(l) => list(l.iter().map(color).collect()),
        Val::Thing(d) => thing_text(d),
        Val::Things(l) => list(l.iter().map(|d| thing_text(d)).collect()),
    }
}

fn thing_text(d: &Data) -> String {
    match d {
        Data::Facts(Thing::Angle, _) => format!("{}\\degree", number_text(d.fact(0))),
        Data::Facts(Thing::Space, _) => format!("\\left({}\\right)", [0, 1, 2].map(|k| number_text(d.fact(k))).join(",")),
        Data::Facts(Thing::Tone, _) => format!("\\operatorname{{tone}}\\left({},{}\\right)", number_text(d.fact(0)), number_text(d.fact(1))),
        Data::Facts(Thing::Complex, _) => complex_text(d.fact(0).v(), d.fact(1).v(), &|x| number_text(float(x))),
        Data::Matrix { wide, cells } => {
            let rows: Vec<String> = cells.chunks((*wide).max(1)).map(|r| r.iter().map(|&n| number_text(n)).collect::<Vec<_>>().join("&")).collect();
            format!("\\begin{{bmatrix}}{}\\end{{bmatrix}}", rows.join("\\\\"))
        }
        _ => String::new(),
    }
}
/// a number in a cell of a table, as LaTeX: 8 digits, or 7 with a power of ten
pub fn cell(v: &Val) -> String {
    let one = |x: f64| -> String {
        if !x.is_finite() {
            return "\\mathrm{undefined}".into();
        }
        let trimmed = |s: String| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
        if x != 0.0 && !(1e-3..=1e6).contains(&x.abs()) {
            let s = format!("{x:.6e}");
            let (m, e) = s.split_once('e').unwrap();
            return format!("{}\\times10^{{{e}}}", trimmed(m.to_string()));
        }
        let whole = if x == 0.0 { 0 } else { x.abs().log10().floor() as i32 };
        trimmed(format!("{x:.*}", (7 - whole).max(0) as usize))
    };
    match v {
        Val::Thing(d) if d.is_complex() => complex_text(d.fact(0).v(), d.fact(1).v(), &one),
        v => one(v.num().v()),
    }
}
/// 1+2i, from its two numbers and a way to write one of them
pub fn complex_text(a: f64, b: f64, one: &dyn Fn(f64) -> String) -> String {
    if !a.is_finite() || !b.is_finite() {
        return one(f64::NAN);
    }
    let (re, im) = (one(a), one(b.abs()));
    let im = if im == "1" { "i".to_string() } else { im + "i" };
    match (a == 0.0, b == 0.0) {
        (_, true) => re,
        (true, _) => if b < 0.0 { format!("-{im}") } else { im },
        _ => format!("{re}{}{im}", if b < 0.0 { "-" } else { "+" }),
    }
}
/// a_{1} as "a_1"
#[cfg(test)]
pub fn shown_plain(n: &str) -> String {
    n.replace(['{', '}'], "")
}
/// a small formula as people write it, for hints in mistakes
pub fn plain(a: &Ast, names: &Names) -> String {
    match a {
        Ast::Num(n) => shown(n.v()),
        Ast::Neg(a) => format!("-{}", plain(a, names)),
        Ast::Name(n) => crate::parse::shown_name(&names.list[*n as usize]),
        Ast::Call(f, xs) => format!("{}({})", crate::parse::shown_name(&names.list[*f as usize]), xs.iter().map(|x| plain(x, names)).collect::<Vec<_>>().join(",")),
        _ => "...".into(),
    }
}

/// The value a name has after an action wrote it: Desmos writes text and reads that again. An empty list loses its kind.
pub fn as_written(v: Val) -> (Val, Ty) {
    let points = |l: &[Point]| l.iter().map(|p| p.map(number_again)).collect::<Vec<Point>>();
    let color = |c: &[Num; 3]| c.map(|n| number_again(float(n.v().clamp(0.0, 255.0))));
    if v.len() == 0 {
        return (Val::undefined(Ty::Empty), Ty::Empty);
    }
    match v {
        Val::None => (Val::undefined(Ty::Num), Ty::Num),
        Val::Num(n) => (Val::Num(number_again(n)), Ty::Num),
        Val::Point(p) => (Val::Point(p.map(number_again)), Ty::Point),
        Val::Polygon(p) => (Val::Polygon(Rc::new(points(&p))), Ty::Polygon),
        Val::Color(c) => (Val::Color(Rc::new(color(&c))), Ty::Color),
        Val::Nums(l) => {
            if l.iter().all(|n| n.d == 1.0) {
                return (Val::Nums(l), Ty::Nums);
            }
            (Val::Nums(Row::new(l.iter().map(|&n| number_again(n)).collect())), Ty::Nums)
        }
        Val::Points(l) => (Val::Points(Row::new(points(&l))), Ty::Points),
        Val::Polygons(l) => (Val::Polygons(Rc::new(l.iter().map(|p| Rc::new(points(p))).collect())), Ty::Polygons),
        Val::Colors(l) => (Val::Colors(Rc::new(l.iter().map(color).collect())), Ty::Colors),
        Val::Thing(d) if d.space().is_some() => (written_again(&d), Ty::Thing(Thing::Space)),
        Val::Things(l) if l[0].space().is_some() => (Val::collect(Ty::Thing(Thing::Space), l.iter().map(|d| written_again(d))), Ty::Things(Thing::Space)),
        Val::Thing(d) => {
            let ty = Ty::Thing(kind_of_data(&d));
            (Val::Thing(d), ty)
        }
        Val::Things(l) => {
            let ty = Ty::Things(kind_of_data(&l[0]));
            (Val::Things(l), ty)
        }
    }
}

fn written_again(d: &Data) -> Val {
    Val::of_space(d.space().unwrap_or([crate::num::NAN; 3]).map(number_again))
}
fn kind_of_data(d: &Data) -> Thing {
    match d { Data::Facts(t, _) => *t, Data::Spread(_) => Thing::Spread, _ => Thing::Matrix }
}

/// a value as Desmos's own kind number and JSON -> kind and value
pub fn from_json(code: u64, j: &Json) -> Option<(Ty, Val)> {
    let list = || j.as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    let two = |p: &Json| [read_number(&p[0]), read_number(&p[1])];
    let three = |p: &Json| [read_number(&p[0]), read_number(&p[1]), read_number(&p[2])];
    let many = |p: &Json| p.as_array().map(|a| a.iter().map(two).collect::<Vec<Point>>()).unwrap_or_default();
    Some(match code {
        1 => (Ty::Num, Val::Num(read_number(j))),
        3 => (Ty::Point, Val::Point(two(j))),
        7 => (Ty::Nums, Val::Nums(Row::new(list().iter().map(read_number).collect()))),
        9 => (Ty::Points, Val::Points(Row::new(list().iter().map(two).collect()))),
        11 => (Ty::Empty, Val::undefined(Ty::Empty)),
        100 => (Ty::Thing(Thing::Space), Val::of_space(three(j))),
        101 => (Ty::Things(Thing::Space), Val::collect(Ty::Thing(Thing::Space), list().iter().map(|p| Val::of_space(three(p))))),
        14 => (Ty::Color, Val::Color(Rc::new(three(j)))),
        15 => (Ty::Colors, Val::Colors(Rc::new(list().iter().map(three).collect()))),
        16 => (Ty::Polygon, Val::Polygon(Rc::new(many(j)))),
        17 => (Ty::Polygons, Val::Polygons(Rc::new(list().iter().map(|p| Rc::new(many(p))).collect()))),
        _ => return None,
    })
}

/// {"name": {"type": 7, "value": [1, 2]}, ...}: these names get these values, whatever their formulas say
pub fn set_values(g: &mut Graph, j: &Json) -> Result<(), String> {
    let all = j.as_object().ok_or("--set wants {\"name\": {\"type\": 1, \"value\": 5}}")?;
    g.now += 1;
    for (name, v) in all {
        let n = g.names.find(name).filter(|&n| (n as usize) < g.defs.len()).ok_or(format!("--set: the graph has no {name}"))?;
        let (ty, v) = from_json(v["type"].as_u64().unwrap_or(0), &v["value"]).ok_or(format!("--set: no value for {name}"))?;
        g.set_value(n, v, ty);
    }
    Ok(())
}

pub fn short(v: &Val) -> String {
    let s = to_json(v).to_string().replace('"', "");
    if s.chars().count() > 200 { format!("{}... ({} elements)", s.chars().take(200).collect::<String>(), v.len()) } else { s }
}

/// every definition with its value; with a file also as JSON: {name: {type, value} or {error}}
pub fn values(g: &mut Graph, file: Option<&str>) -> Result<(), String> {
    let mut out = serde_json::Map::new();
    let draws: Vec<u32> = (0..g.defs.len() as u32).filter(|&d| g.draws_itself(d)).collect();
    let mut below = std::collections::HashSet::new();
    for &d in &draws {
        below.extend(g.all_below(d).iter().copied());
    }
    for d in 0..g.defs.len() as u32 {
        let k = d as usize;
        if g.defs[k].item == usize::MAX && g.defs[k].ast.is_none() || g.defs[k].params.is_some() {
            continue;
        }
        if !g.defs[k].fixed {
            g.ready(d);
        }
        let name = g.names.list[k].trim().to_string();
        let mut y = if let Some(e) = &g.defs[k].error {
            json!({ "error": e.text })
        } else if g.defs[k].ty == Ty::Action {
            match g.act_of(d) {
                Err(e) => json!({ "type": 5, "error": &*e }),
                Ok(set) => {
                    let set: serde_json::Map<String, Json> = set.iter().map(|w| (g.names.list[w.name as usize].clone(), to_json(&w.value))).collect();
                    json!({ "type": 5, "value": set })
                }
            }
        } else {
            g.fresh(d);
            match &g.defs[k].failed {
                Some(e) => json!({ "error": &**e }),
                None => json!({ "type": code_of(g.defs[k].ty), "value": to_json(&g.defs[k].val) }),
            }
        };
        if file.is_none() {
            match (&y["error"], g.defs[k].ty) {
                // a=x+1 is no mistake
                (Json::String(e), _) if e.starts_with("Too many variables") && g.defs[k].item < g.items.len() && g.says(g.defs[k].item).error.is_none() => println!("{name}: no value of its own, it hangs on a free variable (a curve)"),
                (Json::String(e), _) => println!("{name}: error: {e}"),
                (_, Ty::Action) => println!("{name}: an action"),
                _ => println!("{name} = {}", short(&g.defs[k].val)),
            }
        }
        if draws.contains(&d) {
            y["random"] = json!("draws");
        } else if below.contains(&d) {
            y["random"] = json!("below");
        }
        out.insert(name, y);
    }
    if let Some(f) = file {
        std::fs::write(f, Json::Object(out).to_string()).map_err(|e| format!("{f}: {e}"))?;
    }
    Ok(())
}

/// a number the way Desmos shows it to people
pub fn shown(x: f64) -> String {
    if !x.is_finite() {
        return "undefined".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    let short = |t: String| if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t };
    let size = |x: f64| x.abs().log10().floor() as i32;
    if (0.001..1e7).contains(&x.abs()) {
        return short(format!("{x:.*}", (7 - size(x)).max(0) as usize));
    }
    let t = format!("{x:.6e}");
    let (m, e) = t.split_once('e').unwrap();
    format!("{} * 10^{e}", short(m.into()))
}

impl Graph {
    /// a label with its ${names} filled in; `k`: which element of the item it stands at
    pub fn label(&mut self, written: &str, k: usize) -> String {
        let mut out = String::new();
        let mut rest = written;
        while let Some(at) = rest.find("${") {
            out += &rest[..at];
            rest = &rest[at + 2..];
            // the name can have braces of its own: ${a_{bc}}
            let mut deep = 1;
            let end = rest.find(|c| { deep += (c == '{') as i32 - (c == '}') as i32; deep == 0 }).unwrap_or(rest.len());
            let name = &rest[..end];
            rest = rest.get(end + 1..).unwrap_or("");
            // ${a_bc} is ${a_{bc}}
            let whole = match name.split_once('_') {
                Some((a, b)) if !b.starts_with('{') => format!("{a}_{{{b}}}"),
                _ => name.to_string(),
            };
            let Some(n) = self.names.find(&whole).filter(|&n| self.defs.get(n as usize).is_some_and(|d| d.item != usize::MAX && d.params.is_none())) else {
                // what can't be a name stays as it is written
                let first = name.strip_prefix('\\').map_or(1, |n| n.chars().take_while(|c| c.is_alphabetic()).count() + 1);
                let rest: String = name.chars().skip(first).collect();
                let could = name.starts_with(|c: char| c.is_alphabetic() || c == '\\') && (rest.is_empty() || rest.starts_with('_'));
                out += &match name { "e" => shown(std::f64::consts::E), "\\pi" => shown(std::f64::consts::PI), _ if could => "?".into(), _ => format!("${{{name}}}") };
                continue;
            };
            self.fresh(n);
            let d = &self.defs[n as usize];
            out += &match &d.val {
                _ if d.error.is_some() || d.failed.is_some() => "undefined".into(),
                Val::Num(x) => shown(x.v()),
                Val::Nums(l) => l.get(k).map_or("undefined".into(), |x| shown(x.v())),
                _ => "?".into(),
            };
        }
        out + rest
    }
}
