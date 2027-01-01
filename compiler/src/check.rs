//! What the compiler refuses, with the file and the line: plugin/skills/hotplot/manual/testing.md, "What mistakes mean".
use crate::build::Builder;
use crate::declaration::{Decl, Field, Kind, Place, Var};
use crate::fragile::FRAGILE;
use crate::graphs::{FORMULAS, INSIDE, ONLY_THERE};
use crate::names::desmos;
use crate::python::close_matches;
use crate::room;
use crate::steps::{endless, late};
use crate::syntax::{BUILTINS, COLORS, is_type};
use crate::tree::{Names, Node, Sign, Str, Tree, any, bound_in, compare, name, names_in, num, over, rename, repr};
use Node::*;
use indexmap::IndexMap;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// how many values a function of Desmos takes: (name, fewest, most)
#[rustfmt::skip]
const ARGS: [(&str, usize, Option<usize>); 34] = [("max", 1, None), ("min", 1, None), ("sin", 1, Some(1)), ("cos", 1, Some(1)), ("tan", 1, Some(1)),
    ("log", 1, Some(2)), ("ln", 1, Some(1)), ("exp", 1, Some(1)), ("floor", 1, Some(1)), ("ceil", 1, Some(1)), ("round", 1, Some(2)), ("mod", 2, Some(2)),
    ("sign", 1, Some(1)), ("join", 1, None), ("sort", 1, Some(2)), ("shuffle", 1, Some(2)), ("unique", 1, Some(1)), ("random", 0, Some(3)),
    ("total", 1, Some(1)), ("length", 1, Some(1)), ("polygon", 1, None), ("rgb", 3, Some(3)), ("hsv", 3, Some(3)), ("mean", 1, None), ("distance", 2, Some(2)),
    ("nthroot", 2, Some(2)), ("det", 1, Some(1)), ("trace", 1, Some(1)), ("rref", 1, Some(1)), ("rank", 1, Some(1)), ("rows", 1, Some(1)),
    ("columns", 1, Some(1)), ("transpose", 1, Some(1)), ("derivative", 2, Some(2))];

/// letters that mean something to Desmos by themselves
pub fn is_free(n: &str) -> bool {
    matches!(n, "e" | "x" | "y" | "t" | "r")
}

/// What may stand under a line as `word: value`, with FORMULAS and INSIDE: the fields Desmos's own code lists for its items
/// (API v1.13), and the language's own words
#[rustfmt::skip]
const OPTIONS: [&str; 47] = ["show", "color", "label", "click", "slider", "step", "open", "picture", "inert", "clickOptions", "clickDescription",
    "sliderOptions", "playing", "reversed", "loopMode", "period", "hidden",
    "hideFromStudents", "showInFront", "readonly", "disableGraphInteractions", "foreground", "draggable", "description", "showLabel", "showAngleLabel",
    "placeImageBehindGraph", "fill", "points", "lines", "extendTo3D", "lineStyle", "arrowMode", "pointStyle", "dragMode", "labelOrientation",
    "suppressTextOutline", "pointOutline", "interactiveLabel", "editableLabelMode", "residualVariable", "regressionParameters", "isLogModeRegression",
    "displayEvaluationAsFraction", "strictIntersection", "inference", "minStep"];
const ON_FOLDERS: [&str; 6] = ["open", "hidden", "showInFront", "hideFromStudents", "readonly", "disableGraphInteractions"];
#[rustfmt::skip]
const MEANT: [(&str, &str); 17] = [("labelon", "showLabel"), ("labelvisible", "showLabel"), ("size", "pointSize"), ("radius", "pointSize"), ("text", "label"),
    ("colour", "color"), ("visible", "show"), ("draw", "show"), ("image", "picture"), ("onclick", "click"), ("thickness", "lineWidth"), ("fontsize", "labelSize"),
    ("textsize", "labelSize"), ("rotation", "angle"), ("secret", "hideFromStudents"), ("infrontofeverything", "showInFront"), ("collapsed", "open")];
/// how other languages say it; a definition of that name comes first
#[rustfmt::skip]
const ELSEWHERE: [(&str, &str); 24] = [("len", "write list.length"), ("size", "write list.length for the length of a list"), ("append", "write join(list, value)"),
    ("push", "write join(list, value)"), ("concat", "write join(a, b)"), ("pow", "write a^b"), ("atan2", "write arctan(y, x)"), ("atan", "write arctan(x)"),
    ("asin", "write arcsin(x)"), ("acos", "write arccos(x)"), ("return", "leave it out, the last line of a function is its value"), ("lerp", "write a + (b - a) * t"),
    ("range", "write [1...n]"), ("avg", "write mean(list)"), ("average", "write mean(list)"), ("rand", "write random()"), ("randint", "write floor(random() * n) + 1"),
    ("null", "leave out the else for no value"), ("none", "leave out the else for no value"), ("None", "leave out the else for no value"),
    ("undefined", "leave out the else for no value"), ("True", "write yes"), ("False", "write no"), ("print", "show a value with a label: \"${name}\"")];

/// all options of an item, sorted
pub fn all_options() -> Vec<&'static str> {
    let inside = INSIDE.iter().map(|(word, _)| *word).filter(|word| *word != "clickableInfo");
    let mut out: Vec<&str> = OPTIONS.into_iter().chain(FORMULAS.into_iter().filter(|word| *word != "colorLatex")).chain(inside).collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn is_option(x: &str) -> bool {
    let inside = x != "clickableInfo" && INSIDE.iter().any(|(word, _)| *word == x);
    OPTIONS.contains(&x) || x != "colorLatex" && FORMULAS.contains(&x) || inside
}

/// what is wrong with the name of an option
fn option(x: &str, kind: Kind) -> Option<String> {
    let folder = kind == Kind::Folder;
    let known = |x: &str| if folder { ON_FOLDERS.contains(&x) } else { is_option(x) };
    if known(x) {
        let wrong = x == "showInFront" && kind == Kind::Image;
        return wrong.then(|| "showInFront is for folders; for one picture write `foreground: yes`".into());
    }
    let small = x.to_lowercase();
    let meant = MEANT.iter().find(|(word, _)| *word == small).map(|(_, meant)| *meant);
    let meant = if folder && matches!(&*small, "show" | "visible") { Some("hidden") } else { meant };
    let near = meant.filter(|x| known(x)).or_else(|| {
        let options = if folder { ON_FOLDERS.to_vec() } else { all_options() };
        let near = close_matches(&small, options.iter().map(|o| o.to_lowercase()), 1, 0.7);
        near.first().and_then(|near| options.into_iter().find(|o| o.to_lowercase() == *near))
    });
    let hint = near.map_or(String::new(), |near| format!(" (did you mean {near}?)"));
    Some(format!("there is no option '{x}'{}{hint}", if folder { " for a folder" } else { "" }))
}

/// [(what, formula, is it an action)] of a declaration
fn formulas(d: &Decl) -> Vec<(Str, &Tree, bool)> {
    let does = matches!(d.kind, Kind::Action | Kind::Every);
    let mut out: Vec<(Str, &Tree, bool)> = d.body.iter().map(|x| ("body".into(), x, does)).collect();
    out.extend(d.slider.iter().map(|x| ("slider".into(), x, false)));
    for (k, v) in d.fields.iter().filter(|(k, _)| is_option(k)) {
        out.extend(v.tree().map(|v| (k.clone(), v, &**k == "click")));
    }
    out
}

/// the names of the source: the number of what defines them
type Defs = IndexMap<Str, usize>;

/// a name like n that nothing has: n2, n3 ...
fn unused(n: &str, defs: &Defs, d: &Decl) -> Str {
    let read = d.body.as_ref().map(names_in).unwrap_or_default();
    let is_new = |new: &Str| !defs.contains_key(new) && !d.params().contains(new) && !read.contains(new);
    (2..).map(|k| Str::from(format!("{n}{k}"))).find(is_new).unwrap_or_default()
}

/// `for n in ...` where n is a definition, too: inside the loop it means the loop's own (Desmos refuses the same name).
/// clashes: is this the name of a definition; unused: a name for the loop then
fn loops_apart(x: &Tree, clashes: &dyn Fn(&Str) -> bool, unused: &dyn Fn(&str) -> Str) -> Tree {
    let Some(_room) = room::enter() else { return x.clone() };
    let x = over(x, &mut |y| loops_apart(y, clashes, unused));
    let For(body, binds) = &*x else { return x };
    if !binds.iter().any(|(n, _)| clashes(n)) {
        return x;
    }
    let (mut body, mut out) = (body.clone(), vec![]);
    for (n, v) in binds {
        let mut new = n.clone();
        if clashes(n) {
            new = unused(n);
            body = rename(&body, &mut |y| if y == n { new.clone() } else { y.clone() });
        }
        out.push((new, v.clone()));
    }
    Tree::new(For(body, out))
}

/// `for i in ...` in a graph with complex numbers, where Desmos takes i for nothing but their unit: the loop's own gets another name
fn without_unit(x: &Tree, unused: &dyn Fn(&str) -> Str) -> Tree {
    let Some(_room) = room::enter() else { return x.clone() };
    let x = over(x, &mut |y| without_unit(y, unused));
    let (For(body, binds) | With(body, binds)) = &*x else { return x };
    if !binds.iter().any(|(n, _)| &**n == "i") {
        return x;
    }
    let new = unused("i");
    let to = |n: &Str| if &**n == "i" { new.clone() } else { n.clone() };
    let body = rename(body, &mut |n| to(n));
    let binds = binds.iter().map(|(n, v)| (to(n), v.clone())).collect();
    Tree::new(if matches!(*x, For(..)) { For(body, binds) } else { With(body, binds) })
}

/// What one run of an action writes. Two `if`s after each other that write the same name are left alone: their conditions
/// may exclude each other
#[derive(Clone, Default)]
pub struct Sets {
    pub always: Names,
    /// on some path
    pub some: Names,
    /// some path writes them twice
    pub twice: Names,
}

/// {action: what it does}
pub type Actions = HashMap<Str, Tree>;

pub fn sets_of(x: &Tree, actions: &Actions) -> Sets {
    sets_in(x, actions, &[])
}

/// seen: the actions this stands in
fn sets_in(x: &Tree, actions: &Actions, seen: &[Str]) -> Sets {
    let mut out = Sets::default();
    let Some(_room) = room::enter() else { return out };
    match &**x {
        Set(n, _) => {
            out.always.insert(n.clone());
            out.some.insert(n.clone());
        }
        Name(n) | Call(n, ..) if !seen.contains(n) => {
            if let Some(body) = actions.get(n) {
                return sets_in(body, actions, &[seen, std::slice::from_ref(n)].concat());
            }
        }
        Group(xs) => {
            for y in xs {
                let now = sets_in(y, actions, seen);
                out.twice.extend(now.twice);
                out.twice.extend(out.always.intersection(&now.some).chain(out.some.intersection(&now.always)).cloned());
                out.always.extend(now.always);
                out.some.extend(now.some);
            }
        }
        When(cases, other) => {
            let mut ways: Vec<Sets> = cases.iter().map(|(_, v)| v).chain(other).map(|v| sets_in(v, actions, seen)).collect();
            if other.is_none() {
                ways.push(Sets::default());
            }
            out.always = ways[0].always.clone();
            out.always.retain(|n| ways.iter().all(|way| way.always.contains(n)));
            for way in ways {
                out.some.extend(way.some);
                out.twice.extend(way.twice);
            }
        }
        With(a, _) | For(a, _) => return sets_in(a, actions, seen),
        _ => {}
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Relation {
    Is(Sign),
    Differs,
}

/// something a condition says; the sides are known by how they are written
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Fact {
    Plain(Rc<str>, Relation, Rc<str>),
    /// one of these holds
    Or(BTreeSet<Facts>),
}

type Facts = BTreeSet<Fact>;

/// a = b says as much about b as about a
fn both_sides(a: &Tree, relation: Relation, b: &Tree) -> Facts {
    let (a, b): (Rc<str>, Rc<str>) = (repr(a).into(), repr(b).into());
    [Fact::Plain(a.clone(), relation, b.clone()), Fact::Plain(b, relation, a)].into()
}

/// what a condition says: of an `and` all of it
fn facts(c: &Tree) -> Facts {
    let Some(_room) = room::enter() else { return Facts::new() };
    let (a, rest) = match &**c {
        And(xs) => return xs.iter().flat_map(facts).collect(),
        Or(xs) => return [Fact::Or(xs.iter().map(facts).collect())].into(),
        Differs(a, b) => return both_sides(a, Relation::Differs, b),
        Compare(a, rest) => (a, rest),
        _ => return Facts::new(),
    };
    let [(sign, b)] = &rest[..] else { return Facts::new() };
    match (sign, &**a) {
        // an `or` as short.rs writes it
        (Sign::Equal, When(cases, other)) if b.is_one() && other.as_ref().is_none_or(|v| v.is_zero()) => {
            let ways = cases.iter().filter(|(_, v)| !v.is_zero()).map(|(y, v)| {
                if v.is_one() { y.clone() } else { Tree::new(And(vec![y.clone(), compare(v.clone(), Sign::Equal, num("1"))])) }
            });
            [Fact::Or(ways.map(|way| facts(&way)).collect())].into()
        }
        // a `not`
        (Sign::Equal, When(cases, Some(other))) if b.is_one() && other.is_one() && cases.iter().all(|(_, v)| v.is_zero()) => {
            cases.iter().flat_map(|(y, _)| otherwise(y)).collect()
        }
        // abs(a - b) > 0
        (Sign::More, Abs(d)) if b.is_zero() && let Op('-', a, b, _) = &**d => both_sides(a, Relation::Differs, b),
        (Sign::Equal, _) => both_sides(a, Relation::Is(Sign::Equal), b),
        _ => [Fact::Plain(repr(a).into(), Relation::Is(*sign), repr(b).into())].into(),
    }
}

/// what holds where a condition doesn't (not a < b isn't a >= b: a may be undefined)
fn otherwise(c: &Tree) -> Facts {
    match &**c {
        Compare(a, rest) if let [(Sign::Equal, b)] = &rest[..] => both_sides(a, Relation::Differs, b),
        _ => Facts::new(),
    }
}

/// {a name or number as it is written: the number it always is}
type Numbers = HashMap<Rc<str>, f64>;

/// can two sets of facts never hold together? a = 1 and a = 2, a > 1 and a <= 1
fn exclude(one: &Facts, other: &Facts, numbers: &Numbers) -> bool {
    use Relation::{Differs, Is};
    use Sign::*;
    let Some(_room) = room::enter() else { return false };
    let mut plain = Facts::new();
    let mut choices = vec![];
    for f in one.union(other) {
        match f {
            Fact::Plain(..) => _ = plain.insert(f.clone()),
            Fact::Or(ways) => choices.push(ways),
        }
    }
    let against = |s: Relation, t: Relation| match s {
        Is(Equal) => matches!(t, Differs | Is(Less | More)),
        Differs => t == Is(Equal),
        Is(Less) => matches!(t, Is(Equal | More | AtLeast)),
        Is(More) => matches!(t, Is(Equal | Less | AtMost)),
        Is(AtMost) => t == Is(More),
        Is(AtLeast) => t == Is(Less),
    };
    let never = |f: &Fact, g: &Fact| {
        let (Fact::Plain(a, s, b), Fact::Plain(c, t, d)) = (f, g) else { return false };
        let differ = || matches!((numbers.get(b), numbers.get(d)), (Some(b), Some(d)) if b != d);
        a == c && if b == d { against(*s, *t) } else { *s == Is(Equal) && s == t && differ() }
    };
    plain.iter().any(|f| plain.iter().any(|g| never(f, g))) || choices.iter().any(|ways| ways.iter().all(|way| exclude(&plain, way, numbers)))
}

/// {name: the facts under which it is written, each time}, and the names that two `if`s after each other write where nothing
/// shows that only one of them can hold
type Meeting = (HashMap<Str, Vec<Facts>>, BTreeSet<Str>);

fn meeting(x: &Tree, actions: &Actions, numbers: &Numbers, known: &Facts, seen: &[Str]) -> Meeting {
    let (mut out, mut twice) = Meeting::default();
    let Some(_room) = room::enter() else { return (out, twice) };
    match &**x {
        Set(n, _) => _ = out.insert(n.clone(), vec![known.clone()]),
        Name(n) | Call(n, ..) if !seen.contains(n) => {
            if let Some(body) = actions.get(n) {
                return meeting(body, actions, numbers, known, &[seen, std::slice::from_ref(n)].concat());
            }
        }
        Group(xs) => {
            for y in xs {
                let (now, two) = meeting(y, actions, numbers, known, seen);
                twice.extend(two);
                for (n, ways) in now {
                    let before = out.entry(n.clone()).or_default();
                    if ways.iter().any(|a| before.iter().any(|b| !exclude(a, b, numbers))) {
                        twice.insert(n);
                    }
                    before.extend(ways);
                }
            }
        }
        When(cases, other) => {
            let mut known = known.clone();
            for (c, v) in cases.iter().map(|(c, v)| (Some(c), v)).chain(other.iter().map(|v| (None, v))) {
                let here = c.map_or_else(|| known.clone(), |c| &known | &facts(c));
                let (now, two) = meeting(v, actions, numbers, &here, seen);
                known.extend(c.map(otherwise).unwrap_or_default());
                twice.extend(two);
                now.into_iter().for_each(|(n, ways)| out.entry(n).or_default().extend(ways));
            }
        }
        With(a, _) | For(a, _) => return meeting(a, actions, numbers, known, seen),
        _ => {}
    }
    (out, twice)
}

/// [(the declaration's number, name)]: two `if`s after each other that write the same; where both hold, Desmos refuses the
/// whole action and says nothing
pub fn both_ways(decls: &[Decl]) -> Vec<(usize, Str)> {
    let actions = crate::short::actions_of(decls.iter());
    let mut numbers: Numbers = (0..100).map(|n| (repr(&num(&n.to_string())).into(), f64::from(n))).collect();
    for d in decls.iter().filter(|d| d.is(Kind::Define) && d.var == Var::No) {
        if let Some(Num(n)) = d.body.as_deref() {
            numbers.insert(repr(&name(d.name().clone())).into(), n.parse().unwrap_or(f64::NAN));
        }
    }
    let (mut out, mut told) = (vec![], HashSet::new());
    for (at, d) in decls.iter().enumerate().filter(|(_, d)| d.sequence.is_none()) {
        for (_, x, _) in formulas(d).into_iter().filter(|(_, _, does)| *does) {
            let twice = meeting(x, &actions, &numbers, &Facts::new(), &[]).1;
            out.extend(twice.into_iter().filter(|n| told.insert(n.clone())).map(|n| (at, n)));
        }
    }
    out
}

/// What is wrong with a source. decls: every declaration, tables already taken apart; new_names: the graph gets the names of
/// the source (builder knows those an earlier graph gave)
pub fn check(decls: &mut [Decl], builder: &mut Builder, new_names: bool) -> Vec<String> {
    let kept = !new_names && !builder.names.is_empty();
    let unit = builder.complex; // i is no name, but the unit of the complex numbers
    let (mut bad, mut defs, mut graph) = (vec![], Defs::new(), HashMap::<Str, Str>::new());
    for (at, d) in decls.iter().enumerate() {
        let is_raw = d.is(Kind::Raw);
        if !is_raw && !d.is_named() {
            continue;
        }
        for n in if is_raw { &d.defines[..] } else { std::slice::from_ref(d.name()) } {
            if &**n == "i" && unit && !is_raw {
                bad.push(d.told("i is the imaginary unit here, this graph calculates with complex numbers (complex: yes in graph.settings): choose another name"));
            }
            if builder.space() && ONLY_THERE.contains(&&**n) && !is_raw {
                bad.push(d.told(&format!("{n} means something to Desmos 3D by itself: choose another name (a surface is `z = ...`, without a type in front)")));
            }
            if matches!(&**n, "x" | "y" | "e") && !is_raw {
                let means = if &**n == "e" { "2.718..." } else { "curves use it" };
                bad.push(d.told(&format!("{n} means something to Desmos by itself ({means}): choose another name")));
            }
            if let Some(&other) = defs.get(n) {
                bad.push(d.told(&format!("{n} is defined twice (also {})", decls[other].at)));
                continue;
            }
            defs.insert(n.clone(), at);
            let g = builder.names.get(n).filter(|_| kept).cloned().unwrap_or_else(|| desmos(n));
            if let Some(other) = graph.insert(g.clone(), n.clone()) {
                bad.push(d.told(&format!("{n} and {other} would get the same graph name {g}")));
            }
        }
    }
    builder.count.clear();
    let actions = crate::short::actions_of(defs.values().map(|&at| &decls[at]));
    let source = Source::new(&defs, decls);
    let (mut reads, mut told) = (IndexMap::new(), HashSet::new());
    for (at, d) in decls.iter_mut().enumerate() {
        if d.params().iter().enumerate().any(|(n, p)| d.params()[..n].contains(p)) {
            bad.push(d.told("two parameters have the same name"));
        }
        let key = if d.is(Kind::Every) { None } else { Some(builder.key(d)) }; // once: it counts items of the same title
        let locals = key.as_ref().filter(|_| kept).and_then(|key| builder.memory.locals.get(key));
        own_names_apart(d, &defs, &|n| locals.is_some_and(|locals| locals.contains_key(n)), unit);
        let was = key.as_ref().and_then(|key| builder.was.get(key)).and_then(|w| w.get("order")).and_then(Value::as_str).unwrap_or("");
        for (x, v) in &d.fields {
            let setting = matches!(v, Field::Json(v) if !v.is_boolean()); // json "{...}", as Desmos has it
            let old = || was.split(',').any(|old| *old == **x); // the imported graph had it
            if let Some(wrong) = option(x, d.kind).filter(|_| !setting && !old()) {
                bad.push(say(d, x, &wrong));
            }
        }
        for (what, x, act) in formulas(d) {
            if let ("color", Name(n)) = (&*what, &**x)
                && !defs.contains_key(n)
            {
                let known: Vec<&str> = COLORS.iter().map(|(word, _)| *word).collect();
                bad.push(say(d, &what, &format!("there is no colour {n}: {}, or rgb(255, 120, 0)", known.join(", "))));
                continue;
            }
            let mut known: Names = d.params().iter().cloned().chain(bound_in(x).into_iter().map(|(_, n)| n)).collect();
            known.extend(unit.then(|| "i".into()));
            known.extend(builder.letters().iter().map(|n| Str::from(*n)));
            let mut said = vec![];
            source.walk(x, act, d.params(), &known, &mut said);
            bad.extend(said.into_iter().map(|m| say(d, &what, &m)));
            // not a drawing whose title is the name of a definition
            if &*what == "body" && d.name.as_ref().is_some_and(|n| defs.get(n) == Some(&at)) {
                let written = only_written(x);
                let read = names_in(x).into_iter().filter(|n| defs.contains_key(n) && !known.contains(n) && !written.contains(n));
                reads.insert(d.name().clone(), read.collect::<BTreeSet<Str>>());
            }
            let twice: BTreeSet<Str> = if act { sets_of(x, &actions).twice.into_iter().collect() } else { BTreeSet::new() };
            for n in twice {
                if d.is(Kind::Every) && told.contains(&n) {
                    continue; // the ticker plays the sequence that was named already
                }
                let who = match &d.sequence {
                    _ if &*what == "click" => "click",
                    _ if d.is(Kind::Every) => "the ticker",
                    Some(sequence) => sequence,
                    None => d.own_name(),
                };
                bad.push(say(d, &what, &format!("{who} sets {n} twice in one go; Desmos would refuse the whole action and say nothing")));
                if d.sequence.is_some() {
                    told.insert(n);
                }
            }
        }
    }
    for ring in rings(&reads) {
        let of = |n: &Str| &decls[defs[n]];
        let all: Names = ring.iter().cloned().collect();
        if ring.iter().all(|n| of(n).is(Kind::Define) && of(n).has_params()) {
            // functions may call themselves and each other
            let never_ends = |n: &Str| of(n).body.as_ref().is_some_and(|x| late(x, &all).is_ok_and(|x| endless(&x, &all)));
            if ring.iter().all(never_ends) {
                let (calls, come) = if ring.len() == 1 { ("calls itself", "comes") } else { ("call each other", "come") };
                let who = ring.join(" and ");
                let message = format!("{who} {calls} every time and never {come} to an end: start with a case that doesn't, like `if n == 0 then 1`");
                bad.push(of(&ring[0]).told(&message));
            }
            continue;
        }
        bad.push(of(&ring[0]).told(&format!("these need each other: {} -> {}", ring.join(" -> "), ring[0])));
    }
    bad
}

/// a message about an option (or the body) of a declaration
fn say(d: &Decl, what: &str, message: &str) -> String {
    let line = d.lines.iter().rfind(|(option, _)| **option == *what).map_or(d.at.line, |(_, line)| *line);
    Place { line, ..d.at.clone() }.told(message)
}

/// Parameters and loops with the name of a definition get another one: inside, the name means their own. mine: these names
/// stay (memory.json has them for this declaration). unit: nor can they be i
fn own_names_apart(d: &mut Decl, defs: &Defs, mine: &dyn Fn(&str) -> bool, unit: bool) {
    let clashes = |n: &Str| defs.contains_key(n) && !mine(n);
    for p in d.params().to_vec() {
        if !clashes(&p) && !(unit && &*p == "i" && !mine("i")) {
            continue;
        }
        let n = unused(&p, defs, d);
        let new = |x: &Str| if *x == p { n.clone() } else { x.clone() };
        d.params = d.params.as_ref().map(|params| params.iter().map(new).collect());
        d.body = d.body.as_ref().map(|x| rename(x, &mut |x| new(x)));
    }
    if d.formulas().into_iter().any(|x| any(x, |y| matches!(**y, For(..)))) {
        each_apart(d, &|x, before| loops_apart(x, &clashes, &|n| unused(n, defs, before)));
    }
    if unit && !mine("i") {
        each_apart(d, &|x, before| without_unit(x, &|n| unused(n, &Defs::new(), before)));
    }
}

/// f over the formulas of a declaration, with the declaration as it is then: its body comes first
fn each_apart(d: &mut Decl, f: &dyn Fn(&Tree, &Decl) -> Tree) {
    d.body = d.body.as_ref().map(|x| f(x, d));
    let before = d.clone();
    let has_body = usize::from(d.body.is_some());
    for x in d.formulas_mut().into_iter().skip(has_body) {
        *x = f(x, &before);
    }
}

/// the names a tree writes and doesn't read
fn only_written(x: &Tree) -> Names {
    let (mut written, mut read) = (Names::new(), Names::new());
    crate::tree::each(x, |y| match &**y {
        Set(n, _) => _ = written.insert(n.clone()),
        Name(n) | Call(n, ..) | Slope(n, _) => _ = read.insert(n.clone()),
        _ => {}
    });
    written.retain(|n| !read.contains(n));
    written
}

/// What the names of a source are
struct Source<'a> {
    defs: &'a Defs,
    /// how many values a function takes
    fns: HashMap<Str, usize>,
    actions: Names,
    /// what no action can write, and why
    fixed: HashMap<Str, &'static str>,
}

impl<'a> Source<'a> {
    fn new(defs: &'a Defs, decls: &[Decl]) -> Self {
        let mut out = Source { defs, fns: HashMap::new(), actions: Names::new(), fixed: HashMap::new() };
        for (n, d) in defs.iter().map(|(n, &at)| (n, &decls[at])) {
            if d.has_params() {
                out.fns.insert(n.clone(), d.params().len());
            }
            if d.is(Kind::Action) {
                out.actions.insert(n.clone());
            }
            if d.var == Var::No {
                let what = if d.is(Kind::Action) { "an action" } else if d.has_params() { "a function" } else { "a fixed number of an enum" };
                out.fixed.insert(n.clone(), what);
            }
        }
        out
    }

    /// what is wrong in a formula. act: it is something that happens; known: names that are no definitions
    fn walk(&self, x: &Tree, act: bool, params: &[Str], known: &Names, said: &mut Vec<String>) {
        if !act {
            return self.walk_value(x, known, said);
        }
        let Some(_room) = room::enter() else { return };
        match &**x {
            Latex(_) => self.walk_value(x, known, said),
            Set(n, v) => {
                if !self.defs.contains_key(n) {
                    said.push(self.unknown(n));
                } else if let Some(what) = self.fixed.get(n) {
                    said.push(format!("{n} can't be written: it is {what}"));
                }
                self.walk_value(v, known, said);
            }
            Name(n) if params.contains(n) => {} // an action handed over: scored(whatThen)
            Name(n) if known.contains(n) => said.push(format!("{n} is a value, not an action")),
            Name(n) | Call(n, ..) if !self.defs.contains_key(n) => said.push(self.unknown(n)),
            Name(n) | Call(n, ..) if !self.actions.contains(n) => said.push(format!("{n} is a value, not an action")),
            Name(n) => said.extend(self.miscounted(n, None)),
            Call(n, xs, _) => {
                said.extend(self.miscounted(n, Some(xs.len())));
                for y in xs {
                    let hands_over = matches!(&**y, Name(n) if self.actions.contains(n));
                    self.walk(y, hands_over, params, known, said);
                }
            }
            Builtin(f, ..) => said.push(self.unknown(&format!("\\{f}"))),
            Group(xs) => xs.iter().for_each(|y| self.walk(y, true, params, known, said)),
            When(cases, other) => {
                for (c, v) in cases {
                    self.walk_value(c, known, said);
                    self.walk(v, true, params, known, said);
                }
                other.iter().for_each(|v| self.walk(v, true, params, known, said));
            }
            With(a, binds) | For(a, binds) => {
                self.walk(a, true, params, known, said);
                binds.iter().for_each(|(_, v)| self.walk_value(v, known, said));
            }
            _ => said.push("a value stands where an action is needed".into()),
        }
    }

    fn walk_value(&self, x: &Tree, known: &Names, said: &mut Vec<String>) {
        let mut open = vec![x];
        while let Some(x) = open.pop() {
            match &**x {
                Latex(_) => {
                    // Desmos's own writing: only its ${names} are known here
                    let names = x.children().into_iter().filter_map(|y| y.own_name());
                    said.extend(names.filter(|n| !known.contains(*n) && !self.defs.contains_key(*n)).map(|n| self.unknown(n)));
                    continue;
                }
                Set(..) => said.push("an action (->) stands inside a value".into()),
                Builtin(f, xs, _) => {
                    let wrong = miscounted_builtin(f, xs.len());
                    if wrong.is_none() && &**f == "derivative" && !matches!(*xs[1], Name(_) | Word("theta")) {
                        said.push("derivative(x^2, x) wants a name behind the comma: what the slope is along".into());
                    }
                    said.extend(wrong);
                }
                Dot(_, f, xs) => said.extend(miscounted_builtin(f, xs.len() + 1)),
                Name(n) | Slope(n, _) if known.contains(n) => {}
                Call(n, ..) if known.contains(n) => said.push(format!("{n} is not a function (write {n} * (...) for a product)")),
                Name(n) | Call(n, ..) | Slope(n, _) => {
                    if !self.defs.contains_key(n) {
                        said.extend((!is_free(n)).then(|| self.unknown(n)));
                    } else if self.actions.contains(n) {
                        said.push(format!("the action {n} stands inside a value"));
                    } else if let Call(_, xs, _) = &**x {
                        said.extend(self.miscounted(n, Some(xs.len())));
                    } else if matches!(**x, Name(_)) && self.fns.contains_key(n) {
                        said.push(format!("{n} is a function: write {n}(...)"));
                    }
                }
                _ => {}
            }
            let from = open.len();
            open.extend(x.children());
            open[from..].reverse();
        }
    }

    /// given: how many values stand behind the name, if it has brackets
    fn miscounted(&self, n: &str, given: Option<usize>) -> Option<String> {
        match (self.fns.get(n), given) {
            (None, Some(_)) => Some(format!("{n} is not a function (write {n} * (...) for a product)")),
            (Some(want), given) if given != Some(*want) => {
                Some(format!("{n} takes {want} value{}, not {}", if *want == 1 { "" } else { "s" }, given.unwrap_or(0)))
            }
            _ => None,
        }
    }

    fn unknown(&self, n: &str) -> String {
        if let "true" | "false" = n {
            return format!("write {} instead of {n}", if n == "true" { "yes" } else { "no" });
        }
        if is_type(n) {
            // points spots, with options under it
            return format!("`{n} NAME` needs its value behind it: {n} NAME = ... (options like `color:` stand under that one line, not under a second one)");
        }
        if let Some((_, say)) = ELSEWHERE.iter().find(|(word, _)| *word == n) {
            return format!("nothing is called {n}: {say}");
        }
        let is_value = |rest: &str| self.defs.contains_key(rest) || matches!(rest, "x" | "y");
        let glued = BUILTINS.iter().filter(|f| f.len() > 1 && n.strip_prefix(**f).is_some_and(is_value)).max_by_key(|f| f.len());
        if let Some(f) = glued {
            return format!("nothing is called {n} (write {f}({}))", &n[f.len()..]); // tanhx
        }
        let near = close_matches(n, self.defs.keys(), 1, 0.75);
        format!("nothing is called {n}{}", near.first().map_or(String::new(), |near| format!(" (did you mean {near}?)")))
    }
}

fn miscounted_builtin(f: &str, given: usize) -> Option<String> {
    let (_, low, high) = FRAGILE.iter().map(|(f, low, high, ..)| (*f, *low, *high)).chain(ARGS).find(|(name, ..)| *name == f)?;
    if given >= low && high.is_none_or(|high| given <= high) {
        return None;
    }
    let many = match high {
        Some(high) if high == low => low.to_string(),
        Some(high) => format!("{low} to {high}"),
        None => format!("{low} or more"),
    };
    Some(format!("{f}() takes {many} values, not {given}"))
}

const SHAPES: [&str; 17] = [
    "polygon", "segment", "line", "ray", "vector", "circle", "arc", "angle", "triangle", "midpoint", "center", "translate", "rotate", "dilate", "reflect", "glider",
    "intersection",
];

/// Which values are points or shapes (or lists of them), as far as the source shows it
struct Shapes {
    /// {name: (its value, its parameters)}
    defs: HashMap<Str, (Tree, Vec<Str>)>,
    /// for a function, by which of its values are shapes
    known: HashMap<(Str, Vec<bool>), bool>,
}

impl Shapes {
    /// own: which names that are no definitions are shapes
    fn is_shape(&mut self, x: &Tree, own: &HashMap<Str, bool>) -> bool {
        let Some(_room) = room::enter() else { return false };
        match &**x {
            Group(_) => true,
            Name(n) if own.contains_key(n) => own[n],
            Name(n) => self.is_defined_shape(n, vec![]),
            Call(n, xs, _) => {
                let takes = self.defs.get(n).map_or(0, |(_, params)| params.len());
                let given = xs.iter().take(takes).map(|y| self.is_shape(y, own)).collect();
                self.is_defined_shape(n, given)
            }
            Builtin(f, xs, _) => {
                let keeps = matches!(&**f, "join" | "sort" | "shuffle" | "unique" | "random" | "repeat" | "mean" | "total"); // of points they give points
                SHAPES.contains(&&**f) || keeps && xs.iter().any(|y| self.is_shape(y, own))
            }
            Op(..) => {
                let (mut parts, mut at) = (vec![], x);
                while let Op(sign, a, b, _) = &**at {
                    parts.push((*sign, b));
                    at = a;
                }
                let first = self.is_shape(at, own);
                parts.into_iter().rev().fold(first, |a, (sign, b)| {
                    let b = self.is_shape(b, own);
                    if sign == '*' { a != b } else { a || b } // a point times a point is a number
                })
            }
            Neg(a) | At(a, _) => self.is_shape(a, own),
            List(xs) => xs.iter().any(|y| self.is_shape(y, own)),
            When(cases, other) => cases.iter().map(|(_, v)| v).chain(other).any(|v| self.is_shape(v, own)),
            For(a, binds) | With(a, binds) => {
                let mut inner = own.clone();
                for (n, v) in binds {
                    let shape = !matches!(**v, Range(..)) && self.is_shape(v, own);
                    inner.insert(n.clone(), shape);
                }
                self.is_shape(a, &inner)
            }
            _ => false,
        }
    }

    fn is_defined_shape(&mut self, n: &Str, given: Vec<bool>) -> bool {
        let Some((body, params)) = self.defs.get(n).cloned() else { return false };
        let key = (n.clone(), given);
        if let Some(known) = self.known.get(&key) {
            return *known;
        }
        self.known.insert(key.clone(), false); // while it is looked at: a definition that needs itself
        let own = params.into_iter().zip(key.1.iter().copied()).collect();
        let shape = self.is_shape(&body, &own);
        self.known.insert(key, shape);
        shape
    }
}

/// a formula that an action writes over, unless `var` says that is meant
pub fn overwritten(decls: &[Decl]) -> Vec<String> {
    let can_change: Names = decls.iter().filter(|d| d.is(Kind::Define) && d.var != Var::No).map(|d| d.name().clone()).collect();
    let mut out = vec![];
    for d in decls.iter().filter(|d| d.var == Var::Found) {
        let n = d.name();
        if let Some(read) = d.body.iter().flat_map(names_in).find(|m| can_change.contains(m) && m != n) {
            out.push(format!("{}: {n} follows {read} only until an action writes to it. If that is meant, write `var {n} = ...`", d.at));
        }
    }
    out
}

/// what works but costs time on every update
pub fn slow(decls: &[Decl]) -> Vec<String> {
    let defs = decls.iter().filter(|d| d.is(Kind::Define)).filter_map(|d| Some((d.name().clone(), (d.body.clone()?, d.params().to_vec())))).collect();
    let (mut shapes, mut out) = (Shapes { defs, known: HashMap::new() }, vec![]);
    for d in decls.iter().filter(|d| matches!(d.kind, Kind::Define | Kind::Draw) && !d.has_params() && !d.object) {
        let Some(x) = &d.body else { continue };
        let Call(f, ..) = &**x else { continue };
        if shapes.defs.contains_key(f) && shapes.is_shape(x, &HashMap::new()) {
            let who = d.name.as_deref().unwrap_or("this drawing");
            out.push(format!(
                "{}: slow: {who} is nothing but a call of {f}, which gives a point or a shape: desmos.com then goes through every item after \
                 each update. Write `... + (0, 0)`, or `if 1 > 0 then ...` for a shape",
                d.at
            ));
        }
    }
    out
}

/// definitions that need each other; reads: what each one reads
pub fn rings(reads: &IndexMap<Str, BTreeSet<Str>>) -> Vec<Vec<Str>> {
    let (mut done, mut out): (Names, Vec<Vec<Str>>) = (Names::new(), vec![]);
    let next_of = |n: &Str| reads.get(n).into_iter().flatten();
    for start in reads.keys().cloned() {
        if done.contains(&start) {
            continue;
        }
        let mut path = vec![(start.clone(), next_of(&start))]; // the definitions on the way here, each with what is left to look at
        while let Some((n, left)) = path.last_mut() {
            let Some(m) = left.next() else {
                done.insert(n.clone());
                path.pop();
                continue;
            };
            if let Some(at) = path.iter().position(|(n, _)| n == m) {
                out.push(path[at..].iter().map(|(n, _)| n.clone()).collect());
            } else if !done.contains(m) {
                path.push((m.clone(), next_of(m)));
            }
        }
    }
    out
}
