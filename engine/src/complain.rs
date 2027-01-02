//! What Desmos says when a function gets the wrong things. Compiling only finds that nothing fits; the words are chosen here.
//! The texts and which function has which were recorded from Desmos (tests/errors.json).
use crate::value::{Thing, Ty};

/// how many values a function wants, as far as its texts tell
#[derive(Clone, Copy, PartialEq)]
enum Wants {
    One,
    /// a second one if you like
    OneOrTwo,
    Two,
    /// two or more
    TwoUp,
    /// "at least one", said with two numbers
    Any,
    /// the same said like `One`
    OneUp,
}

/// the functions that can stand behind a dot
const DOTTED: [&str; 37] = ["total", "length", "count", "mean", "median", "quantile", "inversecdf", "quartile", "stdev", "stdevp", "mad", "var", "varp", "lcm", "gcd",
    "min", "max", "midpoint", "sort", "shuffle", "join", "unique", "tscore", "pdf", "cdf", "random", "det", "transpose", "rref", "trace", "rows", "columns", "rank",
    "score", "conf", "null", "contains"];
const DOTTED_FACTS: [&str; 7] = ["pleft", "pright", "dof", "estimate", "stderr", "upper", "lower"];

pub fn goes_with_a_dot(name: &str) -> bool {
    let name = match name {
        "stddev" | "stdDev" => "stdev",
        "stddevp" | "stdDevP" => "stdevp",
        "variance" => "var",
        "mcm" => "lcm",
        "mcd" | "gcf" => "gcd",
        "TScore" => "tscore",
        "inverseCdf" => "inversecdf",
        _ => name,
    };
    DOTTED.contains(&name) || DOTTED_FACTS.contains(&name)
}

/// functions of the geometry calculator, and what they ask for before this calculator says that it doesn't have them
const GEOMETRY: [(&str, &str); 38] = [
    ("triangle", "three 3d points"), ("vertices", "a polygon"), ("segments", "a polygon"), ("angles", "a polygon"), ("directedangles", "a polygon"), ("area", "a polygon"),
    ("perimeter", "a polygon"), ("angle", "3 points"), ("directedangle", "3 points"), ("center", "a circle or arc"), ("radius", "a circle or arc"), ("start", "a vector"), ("end", "a vector"),
    ("segment", "2 points"), ("line", "2 points"), ("ray", "2 points"), ("vector", "a start point and end point"), ("circle", "a center point and another point, segment, or radius value"),
    ("arc", "3 points"), ("glider", "an object, then a number"), ("intersection", "2 objects (lines, circles, or arcs)"), ("parallel", "a line and a point"), ("perpendicular", "a line and a point"),
    ("translate", "an object, then 2 points or a vector"), ("rotate", ""), ("dilate", "an object, then a point and a number"), ("reflect", "an object, then a line, segment, ray, or vector"),
    ("coterminal", "an angle"), ("supplement", "a directed angle"), ("sphere", "a center point and a radius value"), ("surface", ""), ("image", ""), ("inv", ""),
    ("translation", ""), ("reflection", ""), ("restriction", ""), ("strokeWidth", ""), ("slopeOf", ""),
];
/// what a function of the geometry calculator asks for
pub fn wanted(name: &str) -> Option<&'static str> {
    GEOMETRY.iter().find(|g| g.0 == name).map(|g| g.1)
}
pub fn of_geometry(name: &str, kinds: &[Ty]) -> Option<String> {
    let (_, wants) = GEOMETRY.iter().find(|g| g.0 == name)?;
    let first = kinds.first().map(|k| k.element());
    let fits = match (*wants, kinds.len()) {
        ("", _) => true,
        _ if !matches!(name, "area" | "perimeter" | "line" | "circle" | "angle" | "directedangle" | "coterminal" | "glider") && kinds.iter().any(|k| k.element() == Ty::Thing(crate::value::Thing::Space)) => true,
        ("a polygon", 1) => first == Some(Ty::Polygon) || first == Some(Ty::Empty) && matches!(name, "area" | "perimeter"),
        ("a circle or arc" | "a vector", 1) => first == Some(Ty::Empty),
        ("3 points", 3) | ("2 points", 2) => kinds.iter().all(|k| k.element() == Ty::Point),
        ("a center point and another point, segment, or radius value", 2) => first == Some(Ty::Point) && matches!(kinds[1].element(), Ty::Num | Ty::Point),
        ("a start point and end point", 2) => kinds.iter().all(|k| k.element() == Ty::Point),
        ("an object, then 2 points or a vector", 2) => first == Some(Ty::Point) && kinds[1].element() == Ty::Point,
        ("an object, then a point and a number", 3) => kinds[1].element() == Ty::Point && kinds[2].element() == Ty::Num,
        _ => false,
    };
    if matches!(name, "area" | "perimeter") && first == Some(Ty::Polygon) && kinds.len() > 1 {
        return Some(format!("Function '{name}' requires only 1 argument. "));
    }
    Some(if fits { format!("This calculator does not support the '{name}' function.") } else { format!("Function '{name}' requires {wants}.") })
}
/// functions of the geometry calculator that make or read its objects (shapes.rs): so many values at most, and what they ask for
const SHAPES: [(&str, usize, &str); 29] = [
    ("start", 1, "a vector"), ("end", 1, "a vector"), ("center", 1, "a circle or arc"), ("radius", 1, "a circle or arc"), ("perimeter", 1, "a polygon"), ("area", 1, "a polygon"),
    ("vertices", 1, "a polygon"), ("segments", 1, "a polygon"), ("angles", 1, "a polygon"), ("directedangles", 1, "a polygon"), ("coterminal", 1, "an angle"), ("supplement", 1, "a directed angle"),
    ("anglebisector", 1, "an angle"), ("segment", 2, "2 points"), ("line", 2, "2 points"), ("ray", 2, "2 points"), ("vector", 3, "a start point and end point, a point, or coordinates"),
    ("circle", 2, "a center point and another point, segment, or radius value"), ("arc", 3, "3 points"), ("angle", 3, "3 points"), ("directedangle", 3, "3 points"),
    ("glider", 2, "an object, then a number"), ("intersection", 2, "2 objects (lines, circles, or arcs)"), ("parallel", 2, "a line and a point"), ("perpendicular", 2, "a line and a point"),
    ("translate", 3, "an object, then 2 points or a vector"), ("rotate", 3, "an object, then a point and a number"), ("dilate", 3, "an object, then a point and a number"),
    ("reflect", 2, "an object, then a line, segment, ray, or vector"),
];
/// ... and those of the 3D calculator (space.rs)
pub fn makes_solids(name: &str) -> bool {
    matches!(name, "segment" | "vector" | "triangle" | "sphere")
}
/// the names of functions that only the calculator of this graph has
pub fn words_of(g: &crate::graph::Graph) -> Vec<String> {
    let all: Vec<&str> = if g.space.is_some() { vec!["segment", "vector", "triangle", "sphere", "start", "end"] } else if g.names.geometry { SHAPES.iter().map(|s| s.0).collect() } else { vec![] };
    all.into_iter().map(String::from).collect()
}
pub fn makes_shapes(name: &str) -> bool {
    name == "strictintersection" || SHAPES.iter().any(|s| s.0 == name)
}
/// what the geometry calculator says when nothing in shapes.rs fits
pub fn of_shapes(name: &str, kinds: &[Ty]) -> String {
    use crate::shapes::{is_line, is_object, is_round};
    let n = kinds.len();
    let is = |i: usize, t: Ty| kinds.get(i).is_some_and(|k| k.element() == t);
    let vector = Ty::Thing(Thing::Vector);
    if name == "strictintersection" {
        return if n == 2 { format!("Function '{name}' cannot be applied to {} and {}.", kinds[0].text(), kinds[1].text()) } else { format!("Function '{name}' requires 2 arguments.{}", example(name, "1, 2")) };
    }
    if matches!(name, "midpoint" | "distance") {
        return match kinds {
            [a, b] if name == "midpoint" && a.element() == Ty::Segment && b.element() == Ty::Segment => cannot(name, kinds),
            [_, _, _, ..] => format!("Function '{name}' requires 2 arguments. "),
            _ => format!("Function '{name}' requires {}.", if name == "midpoint" { "a segment or 2 points" } else { "2 points" }),
        };
    }
    let Some((_, most, wants)) = SHAPES.iter().find(|s| s.0 == name) else { return complain(name, kinds, false) };
    let defined = |what: &str, wrong: String, better: &str| format!("A {what} cannot be defined using {wrong}. Try using {better}.");
    let two = || format!("{} and {}", kinds[1].text(), kinds[2].text());
    let refused = || format!("Transformation '{name}' cannot be applied to {}.", kinds[0].text());
    let number = |i: usize| kinds.get(i).is_some_and(|k| k.element() == Ty::Num || k.element() == Ty::Thing(Thing::Angle) || crate::shapes::is_corner(k.element()));
    match (name, n) {
        ("vector", 3) if kinds.iter().all(|k| k.element() == Ty::Num) => return "This calculator cannot plot a 3d vector.".into(),
        ("vector", 1) if is(0, Ty::Thing(Thing::Space)) => return "This calculator cannot plot a 3d vector.".into(),
        ("vector", 2 | 3) if is(0, Ty::Point) || is(0, vector) =>
            return if n == 2 { format!("Function '{name}' cannot be applied to {} and {}.", kinds[0].text(), kinds[1].text()) } else { cannot(name, kinds) },
        ("reflect", 2) if !is_line(kinds[1].element()) => return defined("reflection", kinds[1].text().into(), "a segment"),
        ("translate", 2) if is(1, Ty::Point) => return defined("translation", "just a point".into(), "a point and a point"),
        ("translate", 2) if !is(1, vector) => return defined("translation", kinds[1].text().into(), "a vector"),
        ("translate", 3) if !is(1, Ty::Point) || !is(2, Ty::Point) => return defined("translation", two(), "a point and a point"),
        ("rotate", 3) if !is(1, Ty::Point) || !number(2) => return defined("rotation", two(), "a point and a number"),
        ("dilate", 3) if !is(1, Ty::Point) || !number(2) => return defined("dilation", two(), "a point and a number"),
        ("reflect", 2) | ("translate", 2 | 3) | ("rotate" | "dilate", 3) if !is_object(kinds[0].element()) => return refused(),
        _ => {}
    }
    // too many, but the first of them were right
    let line = |i: usize| kinds.get(i).is_some_and(|k| is_line(k.element()));
    let round = |i: usize| kinds.get(i).is_some_and(|k| is_round(k.element()));
    let right = match name {
        "start" | "end" => is(0, vector),
        "center" | "radius" => round(0),
        "coterminal" => kinds.first().is_some_and(|k| crate::shapes::is_corner(k.element())),
        "supplement" => is(0, Ty::Thing(Thing::Turning)),
        "anglebisector" => false,
        "perimeter" | "area" | "vertices" | "segments" | "angles" | "directedangles" => is(0, Ty::Polygon),
        "segment" | "line" | "ray" => is(0, Ty::Point) && is(1, Ty::Point),
        "circle" => is(0, Ty::Point) && (is(1, Ty::Point) || is(1, Ty::Segment) || number(1)),
        "vector" | "arc" | "angle" | "directedangle" => (0..3).all(|i| is(i, Ty::Point)),
        "glider" => (line(0) || round(0) || is(0, Ty::Polygon)) && number(1),
        "intersection" => (line(0) || round(0)) && (line(1) || round(1)),
        "parallel" | "perpendicular" => line(0) && is(1, Ty::Point),
        "translate" => is(1, Ty::Point) && is(2, Ty::Point),
        "rotate" | "dilate" => is(1, Ty::Point) && number(2),
        "reflect" => line(1),
        _ => false,
    };
    if n > *most && right { format!("Function '{name}' requires {}. ", if *most == 1 { "only 1 argument".to_string() } else { format!("{most} arguments") }) } else { format!("Function '{name}' requires {wants}.") }
}
/// `length` measures there, and counts nothing
pub fn no_length(kinds: &[Ty], dot: bool) -> String {
    let point = if dot { "." } else { "" };
    match kinds {
        [k] if dot && matches!(k, Ty::Point | Ty::Num) => format!("Cannot call '.length' on {}.", k.text()),
        [k] if k.is_list() || *k == Ty::Empty => format!("Function '{point}length' cannot be applied to {} in the geometry calculator. Use '{point}count' to find the number of elements in a list.", k.text()),
        [k, _, ..] if matches!(k.element(), Ty::Segment | Ty::Thing(Thing::Vector | Thing::Arc)) => "Function 'length' requires only 1 argument. ".into(),
        _ => "Function 'length' requires a segment.".into(),
    }
}
/// `kinds`: first of what stands before the dot
pub fn shape_behind_a_dot(name: &str, kinds: &[Ty]) -> Option<String> {
    if !matches!(name, "start" | "end" | "center" | "radius" | "perimeter" | "vertices" | "segments" | "angles" | "directedangles" | "translate" | "rotate" | "dilate" | "reflect") {
        return Some(format!("Function '{name}' cannot be called with dot notation."));
    }
    (cannot_have_dots(kinds[0]) && !(kinds[0] == Ty::Point && matches!(name, "translate" | "rotate" | "dilate" | "reflect"))).then(|| format!("Cannot call '.{name}' on {}.", kinds[0].text()))
}
/// histogram(L), histogram(L,2) ...: right, if nothing else is in the row
pub fn stands_alone(name: &str, kinds: &[Ty]) -> bool {
    let list = |k: Ty| matches!(k, Ty::Nums | Ty::Empty);
    match kinds {
        [l] => matches!(name, "histogram" | "dotplot" | "boxplot" | "stats") && list(*l) && (name != "stats" || *l == Ty::Nums),
        [l, Ty::Num] => list(*l) && matches!(name, "histogram" | "dotplot"),
        _ => false,
    }
}

/// a function of Desmos that extra.rs doesn't work out: it is no value by itself, or this calculator doesn't have it
pub fn is_known(name: &str) -> bool {
    matches!(name, "histogram" | "dotplot" | "boxplot" | "stats" | "contains" | "real" | "imag" | "conj" | "arg") || GEOMETRY.iter().any(|g| g.0 == name)
}

/// a function of the graph called with the wrong number of values
pub fn own_function(name: &str, wanted: usize, got: usize) -> String {
    match (wanted, got) {
        (1, 0) => format!("Function '{name}' requires an argument.{}", example(name, "x")),
        (1, _) => format!("Function '{name}' requires only 1 argument.{}", example(name, "x")),
        _ => format!("Function '{name}' requires {wanted} arguments.{}", example(name, &(1..=wanted).map(|k| k.to_string()).collect::<Vec<_>>().join(", "))),
    }
}

fn wants(name: &str) -> Wants {
    match name {
        "round" | "arctan" | "sort" | "shuffle" | "discretedist" | "chisqgof" | "tone" | "binomialdist" | "ttest" => Wants::OneOrTwo,
        "nCr" | "nPr" | "mod" | "nthroot" | "conf" | "null" | "repeat" | "quantile" | "inversecdf" | "inverseCdf" | "quartile" | "tscore" | "TScore" | "lowerQuantileIndex" | "upperQuantileIndex" | "quartileIndex" | "lowerQuartileIndex" | "upperQuartileIndex" | "cov" | "covp" | "corr"
        | "spearman" | "hypot" => Wants::Two,
        "ztest" | "zproptest" | "join" => Wants::TwoUp,
        "total" | "count" | "stdevp" | "stddevp" | "stdDevP" | "mad" | "lcm" | "mcm" | "gcd" | "mcd" | "gcf" | "varp" | "mean" | "median" | "stdev" | "stddev" | "stdDev" | "var"
        | "variance" | "listMin" | "listMax" | "argmin" | "argmax" => Wants::Any,
        "min" | "max" | "length" => Wants::OneUp,
        _ => Wants::One,
    }
}

/// functions that name a list as a list; the others say what is in it
fn whole(name: &str) -> bool {
    matches!(name, "elementsAt" | "chisqIndependenceExpectedValues" | "length" | "sort" | "shuffle" | "unique" | "join" | "repeat" | "ttest" | "ztest" | "zproptest" | "normaldist" | "binomialdist" | "uniformdist" | "poissondist" | "chisqdist" | "geodist" | "discretedist" | "chisqgof"
        | "pdf" | "cdf" | "rows" | "columns" | "score" | "pleft" | "pright" | "dof" | "estimate" | "stderr" | "conf" | "null" | "upper" | "lower" | "stats" | "real" | "imag" | "conj")
}

/// what to write inside the brackets instead: for one value, for two
fn examples(name: &str) -> (&'static str, &'static str) {
    match name {
        "sort" => ("[3,2,1]", "[1,2,3],[3,2,1]"),
        "shuffle" => ("[1,2,3]", "[1,2,3],2"),
        "unique" => ("[1,2,3]", ""),
        "join" => ("", "[1,2],[3,4]"),
        "quantile" | "inversecdf" | "inverseCdf" | "quartile" | "tscore" | "TScore" | "lowerQuantileIndex" | "upperQuantileIndex" | "quartileIndex" | "lowerQuartileIndex" | "upperQuartileIndex" => ("", "[1,2,3], 1"),
        "cov" | "covp" | "corr" | "spearman" => ("", "[1,2,3], [3,2,1]"),
        "tone" => ("440", "440, 0.5"),
        _ => ("x", "1, 2"),
    }
}

fn example(name: &str, inside: &str) -> String {
    format!(" For example, try typing: {name}({inside}).")
}

/// `kinds`: of the values it got, for a function behind a dot with what stands before the dot
pub fn complain(name: &str, kinds: &[Ty], dot: bool) -> String {
    let n = kinds.len();
    if dot {
        return behind_a_dot(name, kinds);
    }
    if let Some(text) = of_geometry(name, kinds) {
        return text;
    }
    if name == "logbase" {
        return if n == 1 { own_function("log", 1, 0) } else { complain("log", kinds, false) };
    }
    // functions of older calculators: only their number of values is told
    const OLD: [&str; 21] = ["polyGamma", "normalcdf", "normalpdf", "tcdf", "tpdf", "invT", "chisqcdf", "chisqpdf", "invChisq", "binompdf", "binomcdf", "invBinom", "poissonpdf", "poissoncdf",
        "invPoisson", "geopdf", "geocdf", "invGeo", "uniformpdf", "uniformcdf", "invUniform"];
    let of_lists = matches!(name, "elementsAt" | "chisqIndependenceExpectedValues");
    if of_lists && n == 2 {
        return cannot(name, kinds);
    }
    if OLD.contains(&name) || of_lists {
        let e = &crate::extra::ALL[crate::extra::find(name).unwrap()];
        let wanted = if n > e.takes.len() { e.takes.len() } else { e.least };
        return own_function(name, wanted, if wanted == 1 { 0 } else { n });
    }
    let same_kinds = |wanted: Ty| kinds.iter().all(|k| k.element() == wanted);
    let try_list = |inside: &str| format!("'{name}' requires a list.{}", example(name, inside));
    match name {
        "real" | "imag" | "conj" | "arg" if n == 1 && matches!(kinds[0], Ty::Num | Ty::Nums | Ty::Empty) => return format!("The '{name}' function is only available in complex mode."),
        "discretedist" if n > 0 && kinds.contains(&Ty::Empty) => return "Each argument of 'discretedist' must be a list with at least 1 element.".into(),
        "zproptest" if n > 4 => return format!("Function 'zproptest' requires 4 arguments.{}", example(name, "1, 2, 3, 4")),
        "stats" | "histogram" | "dotplot" | "boxplot" => {
            if name == "stats" && kinds == [Ty::Empty] {
                return cannot(name, kinds);
            }
            if n > 1 && kinds[1] != Ty::Num && name != "boxplot" && name != "stats" {
                return format!("The second argument to '{name}' must be a positive number.");
            }
            return try_list("[1,2,3]");
        }
        "rgb" | "hsv" | "okhsv" | "oklab" | "oklch" => {
            let numbers = kinds.iter().any(|k| matches!(k.element(), Ty::Num | Ty::Empty | Ty::Thing(Thing::Matrix)));
            if n == 1 && kinds[0].element() == Ty::Point {
                return format!("Function '{name}' cannot be applied to a 2d point.");
            }
            if n == 3 || n == 1 && !numbers {
                return cannot(name, kinds);
            }
            let inside = match name {
                "rgb" => "150, 30, 100",
                "oklab" => "0.7, 0.2, 0",
                "oklch" => "0.8, 0.1, 8",
                _ => "180, 0.5, 0.5",
            };
            return format!("'{name}' should be called with 3 arguments.{}", example(name, inside));
        }
        "polygon" => return if n == 2 && same_kinds(Ty::Num) { "Cannot make a polygon from two numbers." } else if n > 2 && kinds.iter().any(|k| k.is_list()) { "Function 'polygon' cannot be applied to these arguments." } else { "Function 'polygon' requires several points." }.into(),
        "distance" => return "Function 'distance' requires 2 points.".into(),
        "midpoint" => return "Function 'midpoint' requires a segment or 2 points.".into(),
        "random" => return "'random' should be called with no arguments, or an optional number of samples. For example, try random() or random(10).".into(),
        "chisqtest" => return "Function 'chisqtest' requires at least two lists.".into(),
        "log" if n == 2 && !kinds.iter().all(|k| matches!(k.element(), Ty::Num | Ty::Empty)) => return cannot(name, &[kinds[0].element(), kinds[1].element()]),
        "contains" => return "'contains' can only be used as part of a condition.".into(),
        "pdf" if n != 2 => return "'pdf' should be called on a distribution with a number. For example, try typing: D.pdf(x) where D=normaldist().".into(),
        "cdf" if n < 2 => return "'cdf' should be called on a distribution with at least one number. For example, try typing: D.cdf(x) where D=normaldist().".into(),
        "cdf" if n > 3 => return "'cdf' should be called on a distribution with at most two numbers. For example, try typing: D.cdf(-1,1) where D=normaldist().".into(),
        "pdf" | "cdf" => return cannot(name, kinds),
        "normaldist" | "uniformdist" if n == 1 => return format!("Function '{name}' requires 0 arguments. For example, try typing: {name}()."),
        "normaldist" | "uniformdist" if n == 2 => return cannot(name, kinds),
        "normaldist" | "uniformdist" if n > 2 => return format!("Function '{name}' requires 2 arguments.{}", example(name, "1, 2")),
        "tdist" => return match n {
            0 | 1 => format!("Function 'tdist' requires an argument.{}", example(name, "x")),
            2 => format!("Function 'tdist' requires only 1 argument.{}", example(name, "x")),
            _ => format!("Function 'tdist' requires 3 arguments.{}", example(name, "1, 2, 3")),
        },
        _ => {}
    }
    let (one, two_example) = examples(name);
    let few = || format!("Function '{name}' requires an argument.{}", example(name, one));
    let two = || format!("Function '{name}' requires 2 arguments.{}", example(name, two_example));
    match wants(name) {
        Wants::One | Wants::OneOrTwo | Wants::OneUp if n == 0 => few(),
        Wants::Any if n == 0 => format!("Function '{name}' requires at least one argument.{}", example(name, "1, 2")),
        Wants::One if n > 1 => format!("Function '{name}' requires only 1 argument.{}", example(name, one)),
        Wants::OneOrTwo if n > 2 && name != "ttest" => two(),
        Wants::OneOrTwo if n == 1 && matches!(name, "binomialdist" | "tone") => few(),
        Wants::Two if n != 2 => two(),
        Wants::TwoUp if n < 2 => two(),
        Wants::Two if matches!(name, "quartile" | "quantile" | "inversecdf") && kinds[0].is_list() && kinds[0].element() != Ty::Num && kinds[1] == Ty::Num =>
            format!("Function '{name}' cannot be applied to {} and {}.", kinds[0].text(), kinds[1].text()),
        Wants::Two if two_example == "[1,2,3], 1" =>
            format!("The first argument of '{name}' must be a list.{}", example(name, "[1,2,3], 1")),
        Wants::Two if matches!(name, "cov" | "covp" | "corr" | "spearman") =>
            format!("Both arguments of '{name}' must be lists.{}", example(name, "[1,2,3], [3,2,1]")),
        Wants::Any if n > 1 && kinds[0].element() == Ty::Thing(Thing::Spread) && matches!(name, "mean" | "median" | "stdev" | "stddev" | "stdDev" | "variance" | "var" | "varp") =>
            format!("Function '{name}' requires only 1 argument.{}", example(name, "x")),
        _ => cannot(name, kinds),
    }
}

fn cannot(name: &str, kinds: &[Ty]) -> String {
    let bare = name.trim_start_matches('.');
    let text = |k: &Ty| if whole(bare) { k.text() } else { k.element().text() };
    match kinds {
        [a] => format!("Function '{name}' cannot be applied to {}.", text(a)),
        [a, b] => format!("Function '{name}' cannot be applied to {} and {}.", text(a), text(b)),
        _ => format!("Function '{name}' cannot be applied to these arguments."),
    }
}

/// 3.total, (1,2).total
pub fn cannot_have_dots(k: Ty) -> bool {
    matches!(k, Ty::Point | Ty::Num | Ty::Color | Ty::Action | Ty::Thing(Thing::Space))
}
fn behind_a_dot(name: &str, kinds: &[Ty]) -> String {
    if name == "p" {
        return "Sorry, I don't understand the way that '.' is used here.".into();
    }
    let n = kinds.len() - 1;
    if GEOMETRY.iter().any(|g| g.0 == name) {
        return "Sorry, I don't understand the way that '.' is used here.".into();
    }
    if !goes_with_a_dot(name) {
        if name == "polygon" {
            return match kinds {
                [k, ..] if cannot_have_dots(*k) && *k != Ty::Point => format!("Cannot call '.{name}' on {}.", k.text()),
                [_, Ty::Num, Ty::Num] => "Cannot make a polygon from two numbers.".into(),
                [k] if k.element() != Ty::Point => complain(name, kinds, false),
                [k, _] if !k.is_list() => complain(name, kinds, false),
                _ => format!("Function '{name}' cannot be called with dot notation."),
            };
        }
        return if n == 0 && is_plain(name) { format!("Function '{name}' requires an argument.{}", example(name, "x")) } else {
            format!("Function '{name}' cannot be called with dot notation.")
        };
    }
    if name == "mad" && kinds[0] == Ty::Num {
        return format!("Function '{name}' cannot be called with dot notation.");
    }
    if cannot_have_dots(kinds[0]) && (name != "midpoint" || n == 0) {
        return format!("Cannot call '.{name}' on {}.", kinds[0].text());
    }
    let dotted = format!(".{name}");
    let none = |inside: &str| format!("Function '{dotted}' requires 0 arguments.{}", example(&dotted, inside));
    let one = |inside: &str| format!("Function '{dotted}' requires {} argument.{}", if n == 0 { "an" } else { "only 1" }, example(&dotted, inside));
    match name {
        "midpoint" if n < 2 => "Function 'midpoint' requires a segment or 2 points.".into(),
        "midpoint" => one("x"),
        "random" => complain(name, kinds, false),
        "contains" if n == 0 => one("(1,2)"),
        "contains" => complain(name, kinds, false),
        "join" if n == 0 => one("[3,4]"),
        "join" => cannot(name, kinds),
        "sort" if n > 1 => one("[3,4]"),
        "shuffle" if n > 1 => one("2"),
        "unique" if n > 0 => none("[1,2,3]"),
        "tscore" | "TScore" if n == 0 => none(""),
        "varp" if n == 0 && kinds[0].element() == Ty::Thing(Thing::Spread) => cannot(name, kinds),
        "mad" if matches!(kinds[0], Ty::Nums | Ty::Empty) => format!("Function '{name}' cannot be called with dot notation."),
        "tscore" | "TScore" | "inverseCdf" | "quantile" | "inversecdf" | "quartile" | "pdf" | "conf" | "null" if n != 1 => one("x"),
        "cdf" if n == 0 => one("x"),
        "mean" | "median" | "stdev" | "stddev" | "stdDev" | "variance" | "var" | "varp" if n > 0 && kinds[0].element() == Ty::Thing(Thing::Spread) => none(""),
        "det" | "transpose" | "rref" | "trace" | "rows" | "columns" | "rank" | "score" if n > 0 => none(""),
        _ if DOTTED_FACTS.contains(&name) && n > 0 => none(""),
        _ => cannot(&dotted, kinds),
    }
}

/// ln, sin, cosh ...
pub fn is_plain(name: &str) -> bool {
    matches!(name, "ln" | "log" | "sin" | "cos" | "tan" | "csc" | "sec" | "cot") || name.starts_with("arc") || name.starts_with("ar") || matches!(name, "sinh" | "cosh" | "tanh" | "csch" | "sech" | "coth")
}
