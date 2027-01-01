//! The graph: items as Desmos lists them, and every formula in them as a definition with a number.
use crate::code::{compile_function, Code};
use crate::num::NAN;
use crate::parse::{parse, split_start, wrong, Ast, Error, Fun, Name, Names};
use crate::value::{Ty, Val};
use serde_json::Value as Json;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// one formula: a definition of the graph, or a part of an item (the center of a picture ...)
pub struct Def {
    pub ast: Option<Rc<Ast>>,
    pub params: Option<Vec<Name>>,
    /// why it can't be computed at all
    pub error: Option<Error>,
    state: State,
    pub ty: Ty,
    pub code: Option<Rc<Code>>,
    /// index of the item it stands in
    pub item: usize,
    pub val: Val,
    pub failed: Option<Rc<str>>,
    /// never changes: set by an action or a plain value
    pub fixed: bool,
    pub checked: u64,
    pub changed: u64,
    pub reads: Vec<u32>,
    pub reader: u64,
    pub spent: u64,
    pub runs: u64,
    /// which of the `varying` names it hangs on, one bit each
    varies: u128,
}

/// `index` exists only in a click, `dt` only in the ticker
#[derive(Clone, Copy, PartialEq)]
pub enum Role {
    Plain,
    Click,
    Tick,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    New,
    Busy,
    Done,
}

impl Def {
    fn new() -> Def {
        Def { ast: None, params: None, error: None, state: State::New, ty: Ty::Num, code: None, item: usize::MAX, val: Val::None, failed: None,
            fixed: false, checked: 0, changed: 0, reads: vec![], reader: 0, spent: 0, runs: 0, varies: 0 }
    }
}

/// what an item is to the engine
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// a formula, with or without a name
    Formula,
    Image,
    Folder,
    Note,
    Table,
    /// a histogram, dot plot or box plot: its parts "data" and "bin", and what else it says about itself in `vizProps`
    Plot,
    /// y_1~mx_1+b: `Graph::fitted`
    Regression,
    /// a curve, an area, a table ...: named, so that nothing goes missing silently
    NotYet(&'static str),
}

pub struct Item {
    pub id: String,
    pub kind: Kind,
    /// the definition of a formula
    pub def: Option<u32>,
    /// definitions of its other formulas: "center", "width", "click" ...
    pub parts: Vec<(&'static str, u32)>,
    /// of a table
    pub columns: Vec<crate::table::Column>,
    pub json: Json,
    pub hidden: bool,
    /// a hidden point whose label is shown: not drawn, but it can still be clicked
    pub label_only: bool,
    /// f(0)=1, where a function begins that calls itself: never drawn
    pub start: bool,
    /// a line or an area given by a formula in x, y, t or \theta
    pub curve: Option<crate::curves::Curve>,
    /// a picture in front of the graph paper
    pub front: bool,
    /// drawn after everything else: its folder is "in front of everything"
    pub over: bool,
    /// the folder it lies in, by its place in the list
    pub folder: Option<usize>,
}

/// a function for arguments of these kinds; the names are those a `with` around the call replaces (their kinds stand behind the others)
type Instance = (Name, Vec<Ty>, Vec<Name>, u64);

struct Open {
    key: Instance,
    code: u32,
    guess: Option<Ty>,
}
/// a number as it is typed
pub fn is_plain(a: &Ast) -> bool {
    matches!(a, Ast::Num(_)) || matches!(a, Ast::Neg(a) if matches!(**a, Ast::Num(_)))
}
/// what a call says whose kind can't be known yet: a branch of an `if` that says so is left out in the first round
pub const NOT_YET: &str = "This recursion doesn't reach a base case.";
/// what it says when a list decides whether it ends: then it is worked out for each element (Compiler::call)
pub const PER_ELEMENT: &str = "Sorry, I don't understand this.";

/// how it begins when a function calls itself with another kind of argument
pub const OTHER_KIND: &str = "Expected argument ";
fn other_kind(own: &[Ty], new: &[Ty]) -> Option<String> {
    let word = |t: Ty| Some(match t { Ty::Num => "Number", Ty::Point => "Point", Ty::Nums => "ListOfNumber", Ty::Points => "ListOfPoint", Ty::Color => "RGBColor", _ => return None });
    own.iter().zip(new).enumerate().find_map(|(i, (&own, &new))| {
        // a list of numbers for a number: element by element
        (own != new && !(own == Ty::Num && new == Ty::Nums)).then(|| Some(format!("{OTHER_KIND}{} to be {} but found {}.", i + 1, word(own)?, word(new)?)))?
    })
}
/// a function that calls itself with lists where they lead nowhere
pub fn no_use(name: &str, kinds: &[Ty]) -> String {
    match kinds {
        [a] => format!("Function '{name}' cannot be applied to {}.", a.text()),
        [a, b] => format!("Function '{name}' cannot be applied to {} and {}.", a.text(), b.text()),
        _ => format!("Function '{name}' cannot be applied to these arguments."),
    }
}

/// the code of a curve, what it read, and when
pub type Slowly = (Vec<Rc<Code>>, Vec<u32>, u64);
static NUMBER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
pub struct Graph {
    pub names: Names,
    /// what goes along with the mouse (carry.rs)
    pub carried: Option<crate::carry::Carried>,
    /// the box of the 3D calculator (space.rs)
    pub space: Option<crate::space::Space>,
    pub defs: Vec<Def>,
    pub items: Vec<Item>,
    pub codes: Vec<Rc<Code>>,
    instances: HashMap<Instance, (u32, Ty)>,
    /// functions being compiled, the outermost first: one of them called again is a function that calls itself
    open: Vec<Open>,
    /// calls of open functions whose kind isn't known yet (places in `open`)
    unsolved: Vec<usize>,
    /// instances in the order they were made, to take back those that relied on a wrong guess
    made: Vec<Instance>,
    /// open functions below this place belong to a definition that is itself being compiled
    floor: usize,
    /// names whose kind an action has changed (a list that became empty ...): what hangs on them is compiled for each combination once
    varying: Vec<Name>,
    pub compiled: HashMap<(Name, u64), (Option<Rc<Code>>, Ty, Option<Error>)>,
    /// who reads a name, and everything that hangs on it
    readers: Vec<Vec<Name>>,
    pub below: HashMap<Name, HashSet<Name>>,
    /// where each random number is drawn: the item, the part of it, and which one there
    pub draw_places: Vec<Rc<str>>,
    /// that text for what is read now
    pub writing: String,
    /// parameters of the function whose slope is being found
    pub own: Vec<Name>,
    /// names of functions, and all names the graph defines
    pub functions: HashSet<Name>,
    pub defined: HashSet<Name>,
    /// names that several items define: none of them counts
    pub twice: HashSet<Name>,
    /// names in the headers of tables that are typed there
    pub columns: HashSet<Name>,
    /// cells that read their own column, and which that is
    pub own_cells: HashMap<Name, Name>,
    /// regressions
    pub fits: HashMap<Name, crate::fit::Plan>,
    /// functions that call themselves; those with a start like f(0)=1; and the starts found so far
    pub recursive: HashSet<Name>,
    pub started: HashSet<Name>,
    starts: Vec<(Name, Vec<Ast>, Name)>,
    /// how often a name got a value of another kind, and what the items said then
    pub(crate) kinds_changed: u64,
    /// regressions that have found nothing
    pub(crate) lost: HashSet<Name>,
    pub said: Vec<Option<(u64, crate::check::Says)>>,
    pub ticker: Option<u32>,
    pub min_step: Option<u32>,
    pub dt: Name,
    pub index: Name,
    pub role: Role,
    /// what the state says about the graph paper
    pub graph: Json,
    /// settings of the calculator around it: projectorMode, invertedColors, darkMode, fontSize, backgroundColor, textColor
    pub options: Json,
    /// angles count in degrees
    pub degrees: bool,
    pub viewport: [f64; 4],
    pub size: (f64, f64),
    /// what each item shows, once asked
    pub shown: Vec<Option<crate::frame::Shown>>,
    /// of curves, to be used again when only the paper moves
    pub kept: HashMap<usize, crate::curves::Kept>,
    /// of those that the evaluator does: the code, what it read, and when
    pub slowly: HashMap<usize, Slowly>,
    /// both for the curve that was looked at last around the mouse only
    pub close: Option<(usize, crate::curves::Kept, Option<Slowly>)>,
    pub near_enough: Vec<crate::curves::Near>,
    /// while something is worked out for a picture: integrals that came up
    pub within: Option<Vec<crate::flat::within::Within>>,
    /// curves with too many pieces to be known as a whole: only what is near the mouse is worked out
    pub large: HashSet<usize>,
    /// the paper has just moved, in a window
    pub moving: bool,
    /// curves are worked out beside the pictures (live.rs): what has to be done for them, which are in work, what they were, and how many pixels
    /// more than can be seen are wanted
    pub live: bool,
    pub tasks: HashMap<usize, crate::curves::Task>,
    pub busy: HashSet<usize>,
    pub drawn: HashMap<usize, std::sync::Arc<Vec<crate::curves::Drawn>>>,
    pub more: f64,

    /// no other graph has the same: what was drawn for one says nothing about the next, though its items have the same ids
    pub number: u64,
    pub now: u64,
    pub count: u64,
    pub reader: u64,
    pub reading: Vec<u32>,
    pub failed: Option<Rc<str>>,
    pub slots: Vec<Val>,
    /// so many of the items are those of the list; what tables fit stands behind them
    pub listed: usize,
    pub base: usize,
    pub ix: usize,
    /// the loops that run, outermost first: over a list or not, and the round; those of what is worked out now begin at `trail_from`
    pub trail: Vec<(bool, f64)>,
    pub trail_from: usize,
    /// so many clicks and ticks were done
    pub event: u64,
    /// what is worked out now is counted in floats only (num.rs)
    pub plain: bool,
    pub seed: Rc<str>,
    /// f(1) and f(2) draw different numbers; in graphs saved before Desmos did that they don't
    pub by_params: bool,
    pub draws: u64,
    /// calls of functions that call themselves: how many are open, whether that became too many, and what the earlier ones gave
    /// (as long as `known_for` is the reader: until then no name can have another value)
    pub depth: usize,
    pub too_deep: bool,
    /// lists in a loop that goes many rounds abreast were too long for that (abreast.rs)
    pub too_long: bool,
    /// of these so many go on the stack at once; those around them, and the one that has to wait for its turn (run.rs)
    pub step: usize,
    pub around: usize,
    pub waits: Option<crate::run::Waits>,
    pub climbed: Option<crate::climb::Climbed>,
    pub rising: Option<Box<crate::abreast::Rising>>,
    /// Until when a value may be worked out (`fresh_until`), what was stopped then (and what was done before it, for the same value), and that it was: the value that is worked out now will be wrong.
    pub until: Option<web_time::Instant>,
    pub halted: Vec<crate::abreast::Halted>,
    pub halt: bool,
    pub known: HashMap<(u32, Vec<u64>), Val, crate::run::Quick>,
    /// room for such a key, used again and again
    pub key: Vec<u64>,
    /// so many calls of functions that call themselves are open, each for many places (abreast.rs)
    pub side: usize,
    pub known_for: u64,
    /// so many numbers are in `known`; and what is good for all who ask (run.rs)
    pub known_size: usize,
    pub shares: HashMap<u32, Box<crate::run::Shared>, crate::run::Quick>,
    pub acting: bool,
    /// while acting: places in `slots` that hold something drawn
    pub drawn_slots: Vec<usize>,
    /// measure how long each definition takes
    pub watch: bool,
    /// milliseconds from which a tick is told about (`--slow`), and those spent on compiling in this one
    pub slow: f64,
    pub compiling: f64,
    /// while one is measured: nanoseconds of those it had worked out for it
    pub inside: u64,
}

/// the formulas an item can have besides its own
const IMAGE_PARTS: [&str; 6] = ["center", "width", "height", "angle", "opacity", "mask"];
pub const FORMULA_PARTS: [&str; 8] = ["colorLatex", "lineWidth", "fillOpacity", "lineOpacity", "pointOpacity", "pointSize", "labelSize", "labelAngle"];

pub const DT: &str = "\\dt";
pub const INDEX: &str = "\\index";

/// where f(p,q) starts, for f(0,k)=body: p=0, body with k=q. Numbers stand in some places, names of its own in the others.
fn start_case(params: &[Name], args: &[Ast], body: Ast) -> Option<(Ast, Option<Ast>)> {
    if !args.iter().all(|a| is_plain(a) || matches!(a, Ast::Name(_))) {
        return None;
    }
    let equal = params.iter().zip(args).filter(|a| is_plain(a.1)).map(|(&p, a)| Ast::Compare(vec![Ast::Name(p), a.clone()], vec![crate::parse::Cmp::Eq]));
    let start = equal.reduce(|a, b| Ast::Logic(true, a.into(), b.into()))?;
    let own: Vec<(Name, Ast)> = params.iter().zip(args).filter_map(|(&p, a)| if let Ast::Name(n) = a { (*n != p).then_some((*n, Ast::Name(p))) } else { None }).collect();
    Some((start, Some(if own.is_empty() { body } else { Ast::With(body.into(), own) })))
}

impl Graph {
    pub fn load(json: &Json, size: (f64, f64)) -> Result<Graph, String> {
        let list = json["expressions"]["list"].as_array().ok_or("no expressions.list in this file: is it what Calc.getState() gives?")?;
        Graph::of(json, &list.iter().collect::<Vec<_>>(), size)
    }
    /// the same with the items beside the rest of the state
    pub fn of(json: &Json, list: &[&Json], size: (f64, f64)) -> Result<Graph, String> {
        let viewport = crate::look::saved(&json["graph"], size);
        let listed = list.len();
        let more = crate::models::unlisted(list);
        let all: Vec<&Json> = list.iter().copied().chain(&more).collect();
        let list = &all[..];
        let mut g = Graph { listed, names: Names::default(), carried: None, space: crate::space::Space::of(&json["graph"]), defs: vec![], items: vec![], codes: vec![], instances: HashMap::new(), open: vec![], unsolved: vec![], made: vec![], floor: 0, varying: vec![], compiled: HashMap::new(), readers: vec![], below: HashMap::new(),
            draw_places: vec![], writing: String::new(), own: vec![], functions: HashSet::new(), lost: HashSet::new(), defined: HashSet::new(), twice: HashSet::new(), columns: HashSet::new(), own_cells: HashMap::new(), fits: HashMap::new(), recursive: HashSet::new(), started: HashSet::new(), starts: vec![], kinds_changed: 0, said: vec![], ticker: None, min_step: None, dt: 0, index: 1, role: Role::Plain, graph: json["graph"].clone(), options: Json::Null, degrees: json["graph"]["degreeMode"] == true && json["graph"]["complex"] != true, viewport,
            size, shown: vec![], kept: HashMap::new(), slowly: HashMap::new(), close: None, near_enough: vec![], within: None, large: HashSet::new(), moving: false, live: false, tasks: HashMap::new(), busy: HashSet::new(), drawn: HashMap::new(), more: 0.0,
            number: NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed), now: 1, count: 0, reader: 0, reading: vec![], failed: None, slots: Vec::with_capacity(1 << 14), base: 0, ix: 0, trail: vec![], trail_from: 0, event: 0, plain: false, seed: json["randomSeed"].as_str().unwrap_or("").into(), by_params: json["includeFunctionParametersInRandomSeed"] == true, draws: 0,
            depth: 0, too_deep: false, too_long: false, step: crate::run::STEP, around: 0, waits: None, climbed: None, rising: None, until: None, halted: vec![], halt: false, known: HashMap::default(), key: vec![], side: 0, known_for: 0, known_size: 0, shares: HashMap::default(),
            acting: false, drawn_slots: vec![], watch: false, slow: 0.0, compiling: 0.0, inside: 0 };
        for (w, v) in [(DT, f64::NAN), (INDEX, f64::NAN), ("\\width", size.0), ("\\height", size.1)] {
            let n = g.names.id(w);
            g.grow();
            g.set_value(n, Val::Num(if v.is_nan() { NAN } else { crate::num::float(v) }), Ty::Num);
        }

        g.names.complex = g.graph["complex"] == true;
        g.names.geometry = g.graph["product"] == "geometry-calculator";
        g.names.space = g.space.is_some();
        if let Some(s) = &g.space { g.viewport = [s.view[0], s.view[1], s.view[2], s.view[3]] }
        if g.names.complex {
            let i = g.names.id("i");
            g.grow();
            g.defined.insert(i);
            g.put(i, None, Ok(Ast::Extra(crate::extra::find(" i").unwrap(), vec![])), usize::MAX);
        }
        // first the functions: f(x) is a call or a product, depending on them
        let mut heads = vec![];
        for &e in list {
            let head = if e["type"] == "expression" { g.names.head(e["latex"].as_str().unwrap_or("")) } else { None };
            if let Some((n, Some(_), _)) = &head {
                let n = g.names.id(n);
                g.functions.insert(n);
            }
            heads.push(head);
        }
        for head in &mut heads {
            let Some((name, params, body)) = head else { continue };
            let n = g.names.id(name);
            if params.is_none() && (name == "\\theta" || g.is_equation(n, name, body)) || params.as_ref().is_some_and(|p| p.contains(name)) {
                *head = None;
            } else if !g.defined.insert(n) {
                g.twice.insert(n);
            }
        }
        for e in list.iter().filter(|e| e["type"] == "table") {
            g.name_columns(e);
        }
        // only a start like f(0)=1 asks whether f calls itself
        if list.iter().zip(&heads).any(|(e, h)| h.is_none() && e["type"] == "expression" && split_start(e["latex"].as_str().unwrap_or("")).is_some()) {
            g.find_recursive(list);
        }
        for (&e, head) in list.iter().zip(heads) {
            g.add_item(e, head);
        }
        g.add_starts();
        let folders: HashMap<&str, usize> = list.iter().enumerate().filter(|(_, e)| e["type"] == "folder").filter_map(|(k, e)| Some((e["id"].as_str()?, k))).collect();
        for (i, e) in g.items.iter_mut().zip(list.iter()) {
            i.folder = e["folderId"].as_str().and_then(|f| folders.get(f).copied());
            i.hidden |= i.folder.is_some_and(|f| list[f]["hidden"] == true);
            i.over = i.folder.is_some_and(|f| list[f]["inFrontOfEverything"] == true);
            i.front |= i.over;
        }
        g.shown.resize_with(g.items.len(), || None);
        let ticker = &json["expressions"]["ticker"];
        if let Some(h) = ticker["handlerLatex"].as_str().filter(|h| !h.is_empty()) {
            g.writing = "iddcg_ticker_guid_internal".into(); // (Desmos's name for it)
            g.ticker = Some(g.add_formula("ticker", h, usize::MAX));
            let m = ticker["minStepLatex"].as_str().filter(|h| !h.is_empty()).unwrap_or("0");
            g.min_step = Some(g.add_formula("ticker's minimum step", m, usize::MAX));
        }
        g.grow();
        g.find_fits();
        g.find_solids();
        g.find_curves();
        g.find_tints();
        for d in 0..g.defs.len() as u32 {
            if g.defs[d as usize].params.is_none() {
                let _ = g.kind_of(d);
            }
        }
        Ok(g)
    }

    /// a name the way it is told to people
    /// definitions with something in them this engine doesn't have
    pub fn unknown(&self) -> Vec<String> {
        self.defs.iter().zip(&self.names.list).filter_map(|(d, name)| {
            let e = d.error.as_ref().filter(|e| e.unknown && !e.text.contains("' is in error: "))?;
            Some(format!("{}: {}", name.trim(), e.text))
        }).collect()
    }
    pub fn shown_name(&self, n: Name) -> String {
        crate::parse::shown_name(&self.names.list[n as usize])
    }
    pub fn twice_text(&self, n: Name) -> String {
        let name = self.shown_name(n);
        format!("You've defined '{name}' in more than one place. Try deleting some of the definitions of '{name}'.")
    }
    /// what is said about a name nobody defines
    pub fn free_text(&self, n: Name) -> String {
        format!("Too many variables. Try defining '{}'.", self.shown_name(n))
    }
    pub fn grow(&mut self) {
        while self.defs.len() < self.names.list.len() {
            self.defs.push(Def::new());
        }
    }

    /// a formula of this graph as a tree
    pub fn read(&mut self, latex: &str) -> Result<Ast, Error> {
        let (functions, defined) = (&self.functions, &self.defined);
        let from = self.draw_places.len();
        let mut count = from as u32;
        let ast = parse(latex, &mut self.names, &|n| functions.contains(&n), &|n| defined.contains(&n), &mut count);
        self.draw_places.extend((0..count as usize - from).map(|k| format!("{}::vc{k}", self.writing).into()));
        ast
    }

    pub fn add_formula(&mut self, label: &str, latex: &str, item: usize) -> u32 {
        // a label can't be a name of the graph: it has a blank or stands behind an id
        let n = self.names.id(&format!("{label} "));
        let ast = self.read(latex);
        self.grow();
        self.put(n, None, ast, item);
        n
    }
    /// a=a+1 and a=1=1 define nothing: they are equations
    pub fn is_equation(&mut self, n: Name, name: &str, body: &str) -> bool {
        if !body.contains(name.chars().next().unwrap_or(' ')) && !body.contains(['=', '<', '>']) && !name.starts_with('\\') {
            return false; // most of them: nothing to read
        }
        let draws = self.draw_places.len();
        let ast = self.read_body(name, body);
        self.grow();
        self.draw_places.truncate(draws);
        let Ok(ast) = ast else { return false };
        reads_or_sets(&ast, n) || matches!(&ast, Ast::Compare(_, how) if how[0] == crate::parse::Cmp::Eq)
    }
    /// The body of a definition. In r=\\theta\\{r>0\\} the r of the condition is what stands before it.
    pub fn read_body(&mut self, name: &str, body: &str) -> Result<Ast, Error> {
        let ast = self.read(body)?;
        if name != "r" {
            return Ok(ast);
        }
        let r = self.names.id("r");
        self.grow();
        let mut rest = vec![];
        factors(&ast, &mut |f| if !is_condition_on(f, r) { rest.push(f.clone()) });
        if rest.iter().any(|f| reads_or_sets(f, r)) {
            return Ok(ast);
        }
        let Some(rest) = rest.into_iter().reduce(|a, b| Ast::Op(crate::parse::Op::Beside, a.into(), b.into())) else { return Ok(ast) };
        fn put(a: Ast, r: Name, rest: &Ast) -> Ast {
            match a {
                Ast::Op(op @ (crate::parse::Op::Mul | crate::parse::Op::Beside), a, b) => Ast::Op(op, put(*a, r, rest).into(), put(*b, r, rest).into()),
                a if is_condition_on(&a, r) => Ast::With(a.into(), vec![(r, rest.clone())]),
                a => a,
            }
        }
        Ok(put(ast, r, &rest))
    }
    /// A row without a definition. y(t)=t^2 is y=x^2, and x(t)=t^2 is x=y^2.
    pub fn read_row(&mut self, latex: &str) -> Result<Ast, Error> {
        let Some((name, params, body)) = crate::parse::split_curve(latex).filter(|c| c.1.len() == 1) else { return self.read(latex) };
        let (to, along) = if name == "x" { ("x", "y") } else { ("y", "x") };
        let mut body = self.read(body)?;
        let [to, along, own] = [to, along, &params[0]].map(|n| self.names.id(n));
        if own != along {
            body = Ast::With(body.into(), vec![(own, Ast::Name(along))]);
        }
        Ok(Ast::Compare(vec![Ast::Name(to), body], vec![crate::parse::Cmp::Eq]))
    }
    /// f(n)=f(n-1)+1 with f(0)=5
    fn with_starts(&mut self, n: Name, params: Option<&[Name]>, all: Vec<Ast>) -> Result<Ast, Error> {
        const FORM: &str = "'with' must be followed by one or more variable definitions.";
        let Some(params) = params else { return crate::parse::wrong(FORM) };
        let mut all = all.into_iter();
        let body = all.next().unwrap();
        let mut cases = vec![];
        while let (Some(Ast::Call(f, args)), Some(value)) = (all.next(), all.next()) {
            if f != n || args.len() != params.len() {
                return crate::parse::wrong(FORM);
            }
            let Some(case) = start_case(params, &args, value) else {
                return crate::parse::wrong("Base case arguments must be simple numbers. Try using piecewise syntax.");
            };
            cases.push(case);
        }
        self.started.insert(n);
        Ok(Ast::When(cases, Some(body.into())))
    }
    pub fn put(&mut self, n: Name, params: Option<Vec<Name>>, ast: Result<Ast, Error>, item: usize) {
        let ast = match ast {
            Ok(Ast::Foreign(name, all)) if name == crate::parse::STARTS => self.with_starts(n, params.as_deref(), all),
            ast => ast,
        };
        let d = &mut self.defs[n as usize];
        d.item = item;
        d.params = params;
        match ast {
            Ok(a) => d.ast = Some(Rc::new(a)),
            Err(e) => d.error = Some(e),
        }
    }

    /// functions that call themselves or one another
    fn find_recursive(&mut self, list: &[&Json]) {
        let mut calls: HashMap<Name, HashSet<Name>> = HashMap::new();
        let draws = self.draw_places.len();
        for e in list.iter().filter(|e| e["type"] == "expression") {
            let Some((f, Some(params), body)) = self.names.head(e["latex"].as_str().unwrap_or("")) else { continue };
            let f = self.names.id(&f);
            let Ok(a) = self.read(body) else { continue };
            let mut params = params.iter().map(|p| self.names.id(p)).collect();
            names_in(&a, &mut params, calls.entry(f).or_default());
        }
        self.draw_places.truncate(draws);
        for &f in calls.keys() {
            let (mut seen, mut todo) = (HashSet::new(), vec![f]);
            while let Some(g) = todo.pop() {
                for &h in calls.get(&g).into_iter().flatten() {
                    if seen.insert(h) {
                        todo.push(h);
                    }
                }
            }
            if seen.contains(&f) {
                self.recursive.insert(f);
            }
        }
    }
    /// is f(0)=1 a start for f, no equation? Yes if f calls itself, or if nobody has defined it yet.
    pub fn is_start(&mut self, (f, args, body): &(String, Vec<&str>, &str)) -> bool {
        let n = self.names.id(f);
        self.grow();
        if self.defined.contains(&n) && !self.recursive.contains(&n) || args.iter().any(|a| a.contains('=')) {
            return false;
        }
        let mut again = false;
        if let Ok(a) = self.read(body) {
            names_in_order(&a, &mut vec![], &mut |m| again |= m == n);
        }
        !again
    }
    /// G(0)=1 goes in front of G(x)=...: {x=0:1,...}
    fn add_starts(&mut self) {
        for (f, args, n) in std::mem::take(&mut self.starts) {
            let d = &self.defs[f as usize];
            let (Some(old), Some(params), Some(body)) = (&d.ast, &d.params, &self.defs[n as usize].ast) else { continue };
            if params.len() != args.len() || params.len() > 1 && !args.iter().any(|a| matches!(a, Ast::Name(_))) {
                continue;
            }
            let Some(case) = start_case(params, &args, (**body).clone()) else { continue };
            let mut cases = vec![case];
            let other = match &**old {
                Ast::When(more, Some(other)) if self.started.contains(&f) => {
                    cases.extend(more.iter().cloned());
                    (**other).clone()
                }
                old => old.clone(),
            };
            self.defs[f as usize].ast = Some(Rc::new(Ast::When(cases, Some(other.into()))));
            self.started.insert(f);
        }
    }

    fn add_item(&mut self, e: &Json, head: Option<(String, Option<Vec<String>>, &str)>) {
        let at = self.items.len();
        let id = e["id"].as_str().map(String::from).unwrap_or_else(|| at.to_string());
        let mut item = Item { id: id.clone(), kind: Kind::Formula, def: None, curve: None, columns: vec![], parts: vec![], json: e.clone(), hidden: e["hidden"] == true && e["showLabel"] != true, label_only: e["hidden"] == true && e["showLabel"] == true, folder: None, front: e["foreground"] == true, over: false, start: false };
        self.writing = format!("id{id}");
        let mut parts: Vec<(&'static str, &str)> = vec![];
        match e["type"].as_str().unwrap_or("") {
            "folder" => item.kind = Kind::Folder,
            "text" => item.kind = Kind::Note,
            "table" => {
                item.kind = Kind::Table;
                item.columns = self.read_table(e, &id, at);
            }
            "simulation" => item.kind = Kind::NotYet("a simulation"),
            "image" => {
                item.kind = Kind::Image;
                parts.extend(IMAGE_PARTS.iter().filter_map(|&p| Some((p, e[p].as_str()?))));
            }
            "expression" => {
                let latex = e["latex"].as_str().unwrap_or("");
                if let Some((name, params, body)) = head {
                    let n = self.names.id(&name);
                    let params = params.map(|p| p.iter().map(|p| self.names.id(p)).collect());
                    let ast = if params.as_ref().is_some_and(|p: &Vec<Name>| p.iter().any(|&p| self.names.list[p as usize] == "e")) {
                        wrong("You can't use 'e' as a parameter of this function because 'e' is already defined.")
                    } else {
                        self.read_body(&name, body)
                    };
                    self.grow();
                    if self.twice.contains(&n) || self.defs[n as usize].fixed {
                        // whoever reads it gets the mistake; the definitions themselves are fine
                        if self.defs[n as usize].item == usize::MAX {
                            self.put(n, params.clone(), wrong(self.twice_text(n)), at);
                        }
                        let label = self.names.id(&format!("{name} again, item {id} "));
                        self.grow();
                        self.put(label, params, ast, at);
                        item.def = Some(label);
                    } else {
                        let ast = self.with_slider(e, params.is_some(), ast);
                        self.put(n, params, ast, at);
                        item.def = Some(n);
                    }
                } else if let Some((f, args, body)) = split_start(latex).filter(|s| self.is_start(s)) {
                    let args = args.iter().map(|a| self.read(a)).collect::<Result<Vec<Ast>, Error>>();
                    let n = self.add_formula(&format!("item {id}"), body, at);
                    let f = self.names.id(&f);
                    self.grow();
                    if let Ok(args) = args {
                        self.starts.push((f, args, n));
                    }
                    item.def = Some(n);
                    item.start = true;
                } else if crate::parse::split_curve(latex).is_some_and(|c| c.1.len() > 1) {
                    // y(a,b)=a+b: nothing to draw, nothing to say
                } else if !latex.is_empty() {
                    let n = self.names.id(&format!("item {id} "));
                    let ast = self.read_row(latex);
                    self.grow();
                    self.put(n, None, ast, at);
                    item.def = Some(n);
                    if matches!(self.defs[n as usize].ast.as_deref(), Some(Ast::Compare(..))) {
                        item.kind = Kind::NotYet("a curve or an area");
                    }
                }
                if let Some(Ast::Foreign(plot, args)) = item.def.and_then(|d| self.defs[d as usize].ast.clone()).as_deref().filter(|_| !latex.is_empty() && self.space.is_none()) {
                    if matches!(&plot[..], "histogram" | "dotplot" | "boxplot" | "stats") && args.len() <= 2 {
                        if plot != "stats" {
                            item.kind = Kind::Plot;
                        }
                        for (part, a) in ["data", "bin"].into_iter().zip(args) {
                            let n = self.names.id(&format!("item {id} {part} "));
                            self.grow();
                            self.put(n, None, Ok(a.clone()), at);
                            item.parts.push((part, n));
                        }
                        if plot == "boxplot" {
                            parts.extend([("offset", "axisOffset"), ("breadth", "breadth")].iter().filter_map(|p| Some((p.0, e["vizProps"][p.1].as_str()?))));
                        }
                    }
                }
                for (part, l) in [("level", &e["inference"]["confidence"]["confidenceLevel"]), ("against", &e["inference"]["significance"]["hypothesis"])] {
                    parts.extend(l.as_str().map(|l| (part, l)));
                }
                if e["cdf"]["show"] == true {
                    parts.extend([("least", "min"), ("most", "max"), ("chance", "p")].iter().filter_map(|p| Some((p.0, e["cdf"][p.1].as_str()?))));
                }
                for (part, key) in [("from", "min"), ("to", "max")] {
                    parts.extend(["parametricDomain", "polarDomain", "domain"].iter().filter_map(|d| Some((part, e[d][key].as_str()?))).take(1));
                }
                if self.space.is_some() {
                    for (key, names) in [("parametricDomain3Du", ["uFrom", "uTo"]), ("parametricDomain3Dv", ["vFrom", "vTo"]), ("parametricDomain3Dphi", ["vFrom", "vTo"]), ("parametricDomain3Dr", ["uFrom", "uTo"])] {
                        parts.extend(names.into_iter().zip(["min", "max"]).filter_map(|(n, end)| Some((n, e[key][end].as_str()?))));
                    }
                }
                parts.extend(FORMULA_PARTS.iter().filter_map(|&p| Some((p, e[p].as_str()?))));
            }
            _ => item.kind = Kind::NotYet("an item of a kind this engine doesn't know"),
        }
        if e["clickableInfo"]["enabled"] == true {
            if let Some(l) = e["clickableInfo"]["latex"].as_str().filter(|l| !l.is_empty()) {
                parts.push(("click", l));
            }
        }
        for (part, latex) in parts {
            if latex.is_empty() {
                continue;
            }
            self.writing = format!("id{id}{}", crate::chance::part(part, &id));
            let n = self.add_formula(&format!("item {id} {part}"), latex, at);
            item.parts.push((part, n));
        }
        self.items.push(item);
    }

    /// A plain number with a slider keeps to its steps and its hard ends.
    fn with_slider(&mut self, e: &Json, function: bool, ast: Result<Ast, Error>) -> Result<Ast, Error> {
        let ast = ast?;
        let plain = match &ast {
            Ast::Num(_) => true,
            Ast::Neg(a) => matches!(**a, Ast::Num(_)),
            _ => false,
        };
        let s = &e["slider"];
        if function || !plain || !s.is_object() {
            return Ok(ast);
        }
        let place = self.writing.clone();
        let wide = if self.names.space { 5.0 } else { 10.0 };
        let mut read = |key: &str, wanted: bool, or: f64| -> Result<Option<Ast>, Error> {
            if !wanted {
                return Ok(None);
            }
            // an item `id7` has its ends at `id7::lm7` and so on
            self.writing = format!("{place}::{}{}", match key { "min" => "lm", "max" => "lM", _ => "ls" }, place.trim_start_matches("id"));
            match s[key].as_str().filter(|l| !l.trim().is_empty()) {
                // (what is wrong with an end is said by the row alone: check.rs)
                Some(l) => {
                    let a = self.read(l);
                    self.grow();
                    Ok(a.ok())
                }
                None => Ok(Some(Ast::Num(crate::num::float(or)))),
            }
        };
        // (with a limit nobody can read the number is what is written)
        let (Ok(least), Ok(most), Ok(step)) = (read("min", s["hardMin"] == true, -wide), read("max", s["hardMax"] == true, wide), read("step", s["step"].as_str().is_some_and(|x| !x.trim().is_empty()), 0.0)) else { return Ok(ast) };
        if least.is_none() && most.is_none() && step.is_none() {
            return Ok(ast);
        }
        Ok(Ast::Slider(Box::new([Some(ast), least, most, step])))
    }

    // ---------------------------------------------------------------- who reads what

    /// the definition of f', made when it is first needed
    pub fn slope_of(&mut self, f: Name) -> Result<Name, Error> {
        self.part_of(f, 0)
    }
    /// the slope of f along its parameter number i, as a function like f
    pub fn part_of(&mut self, f: Name, i: usize) -> Result<Name, Error> {
        let (_, params) = self.formula(f)?;
        let x = params.as_ref().and_then(|p| p.get(i).copied()).ok_or(Error { text: "Sorry, I don't understand this.".into(), unknown: false })?;
        self.slope_along(f, x, if i == 0 && params.as_ref().unwrap().len() == 1 { "'()".into() } else { format!("' along {i}()") })
    }
    /// ... along a name of the graph that f reads
    pub fn moved_by(&mut self, f: Name, n: Name) -> Result<Name, Error> {
        self.slope_along(f, n, format!("' by {n}()"))
    }
    fn slope_along(&mut self, f: Name, x: Name, label: String) -> Result<Name, Error> {
        let label = format!("{}{label}", self.names.list[f as usize]);
        if let Some(n) = self.names.find(&label) {
            return Ok(n);
        }
        let (ast, params) = self.formula(f)?;
        let n = self.names.id(&label);
        self.grow();
        // the parameters of f hide names of the graph
        let mut known = vec![(x, None)];
        let before = std::mem::replace(&mut self.own, params.clone().unwrap_or_default());
        let d = crate::slope::slope(&ast, &mut known, self);
        self.own = before;
        let d = match d {
            Ok(d) => d,
            Err(e) => {
                self.put(n, params, Err(e.clone()), usize::MAX);
                return Err(e);
            }
        };
        self.grow();
        let item = self.defs[f as usize].item;
        self.readers.resize(self.defs.len(), vec![]);
        self.readers[f as usize].push(n);
        let mut found = HashSet::new();
        names_in(&d, &mut params.clone().unwrap_or_default(), &mut found);
        for r in found {
            self.readers[r as usize].push(n);
        }
        self.below.clear();
        self.put(n, params, Ok(d), item);
        Ok(n)
    }

    pub fn connect(&mut self) {
        self.readers = vec![vec![]; self.defs.len()];
        for d in 0..self.defs.len() {
            let Some(ast) = self.defs[d].ast.clone() else { continue };
            let mut found = HashSet::new();
            let mut bound = self.defs[d].params.clone().unwrap_or_default();
            names_in(&ast, &mut bound, &mut found);
            for n in found {
                self.readers[n as usize].push(d as u32);
            }
        }
    }
    /// does definition d read `name`, itself or through others?
    pub fn hangs_on(&mut self, d: Name, name: Name) -> bool {
        self.all_below(name).contains(&d)
    }
    /// does a definition draw random numbers in its own formula or in a function it calls?
    pub fn draws_itself(&self, d: Name) -> bool {
        let mut todo = vec![d];
        let mut seen = HashSet::new();
        while let Some(d) = todo.pop() {
            let Some(ast) = &self.defs[d as usize].ast else { continue };
            let mut draws = false;
            ast.walk(&mut |a| match a {
                Ast::Fn(Fun::Random | Fun::Shuffle, ..) => draws = true,
                Ast::Call(f, _) | Ast::Slope(f, ..) if seen.insert(*f) => todo.push(*f),
                _ => {}
            });
            if draws {
                return true;
            }
        }
        false
    }
    pub fn all_below(&mut self, name: Name) -> &HashSet<Name> {
        if !self.below.contains_key(&name) {
            let mut seen = HashSet::new();
            let mut todo = self.readers[name as usize].clone();
            while let Some(d) = todo.pop() {
                if seen.insert(d) {
                    todo.extend(&self.readers[d as usize]);
                }
            }
            self.below.insert(name, seen);
        }
        &self.below[&name]
    }

    // ---------------------------------------------------------------- compiling

    /// whoever reads a definition in error has the same error
    fn passed_on(&self, n: Name, e: &Error) -> Error {
        if e.unknown && !e.text.contains("' is in error: ") {
            return Error { text: format!("'{}' is in error: {}", self.names.list[n as usize].trim(), e.text), unknown: true };
        }
        e.clone()
    }
    pub fn formula(&self, n: Name) -> Result<(Rc<Ast>, Option<Vec<Name>>), Error> {
        let d = &self.defs[n as usize];
        if let Some(a) = &d.ast {
            return Ok((a.clone(), d.params.clone()));
        }
        if let Some(e) = &d.error {
            // a definition nobody can read is none
            if !e.unknown && !self.twice.contains(&n) && !self.names.list[n as usize].contains(' ') {
                return wrong(self.free_text(n));
            }
            return Err(self.passed_on(n, e));
        }
        if d.fixed {
            return wrong("this name has no formula");
        }
        wrong(self.free_text(n))
    }

    /// compiled for the present kinds?
    #[inline]
    pub fn ready(&mut self, n: Name) {
        if self.defs[n as usize].state != State::New {
            return;
        }
        let start = self.watch.then(web_time::Instant::now);
        let _ = self.kind_of(n);
        if let Some(s) = start {
            self.compiling += s.elapsed().as_secs_f64() * 1e3;
        }
    }

    /// what kind of value a definition has; compiles it when that has not been done
    pub fn kind_of(&mut self, n: Name) -> Result<Ty, Error> {
        let k = n as usize;
        match self.defs[k].state {
            State::Done => {
                return match &self.defs[k].error {
                    Some(e) => Err(self.passed_on(n, e)),
                    None => Ok(self.defs[k].ty),
                }
            }
            State::Busy => return wrong(self.circle_text(n)),
            State::New => {}
        }
        if self.defs[k].item == usize::MAX && self.defs[k].ast.is_none() && self.defs[k].error.is_none() {
            return wrong(self.free_text(n));
        }
        let kinds = self.kinds_below(n);
        if let Some((code, ty, error)) = self.compiled.get(&(n, kinds)).filter(|_| kinds != 0) {
            let d = &mut self.defs[k];
            (d.code, d.ty, d.error, d.state) = (code.clone(), *ty, error.clone(), State::Done);
            return self.kind_of(n);
        }
        self.defs[k].state = State::Busy;
        let role = if self.ticker == Some(n) { Role::Tick } else if self.names.list[k].ends_with(" click ") { Role::Click } else { Role::Plain };
        let before = std::mem::replace(&mut self.role, role);
        let floor = std::mem::replace(&mut self.floor, self.open.len());
        let done = self.formula_of_value(n).and_then(|ast| match &*ast {
            Ast::Regress(l, r) if self.fits.contains_key(&n) => self.compile_fit(n, l, r).map(crate::code::of_fit),
            _ => compile_function(self, &ast, &[], 0),
        });
        self.floor = floor;
        self.role = before;
        let d = &mut self.defs[k];
        d.state = State::Done;
        let kind = match done {
            Ok((code, ty)) => {
                d.code = Some(code);
                d.ty = ty;
                Ok(ty)
            }
            Err(e) => {
                d.error.get_or_insert(e.clone());
                Err(e)
            }
        };
        if kinds != 0 {
            self.keep(n, kinds);
        }
        kind
    }
    fn keep(&mut self, n: Name, kinds: u64) {
        let d = &self.defs[n as usize];
        self.compiled.insert((n, kinds), (d.code.clone(), d.ty, d.error.clone()));
    }
    /// the present kinds of the varying names below n, as one number; 0 if there are none
    fn kinds_below(&self, n: Name) -> u64 {
        let mut left = self.defs[n as usize].varies;
        let mut key = 0u64;
        while left != 0 {
            let bit = left.trailing_zeros() as usize;
            left &= left - 1;
            let last = if bit == 127 { self.varying.len() } else { bit + 1 };
            for i in bit..last {
                key = (key ^ (i as u64 + 1) << 8 ^ (self.defs[self.varying[i] as usize].ty.number() + 1)).wrapping_mul(0x9E3779B97F4A7C15);
                key ^= key >> 31;
            }
        }
        key
    }
    fn formula_of_value(&self, n: Name) -> Result<Rc<Ast>, Error> {
        if let Some(e) = &self.defs[n as usize].error {
            return Err(e.clone());
        }
        let (ast, params) = self.formula(n)?;
        if params.is_some() {
            return wrong(format!("'{}' is a function. Try using parentheses.", self.shown_name(n)));
        }
        Ok(ast)
    }

    /// all that hang on n and n on them
    fn circle(&mut self, n: Name) -> Vec<Name> {
        let on_n: Vec<Name> = self.all_below(n).iter().copied().collect();
        let mut all: Vec<Name> = on_n.into_iter().filter(|&m| !self.names.list[m as usize].contains(' ') && (m == n || self.hangs_on(n, m))).collect();
        all.sort_by(|a, b| self.names.list[*a as usize].cmp(&self.names.list[*b as usize]));
        all
    }
    fn circle_text(&mut self, n: Name) -> String {
        let all = self.circle(n);
        if let Some(&s) = all.iter().find(|m| matches!(self.defs[**m as usize].ast.as_deref(), Some(Ast::Slider(_)))) {
            return format!("{ON_ITSELF}'{}'.", self.shown_name(s));
        }
        let all: Vec<String> = all.into_iter().map(|m| self.shown_name(m)).collect();
        if all.len() < 2 {
            return format!("'{}' can't be defined in terms of itself.", self.shown_name(n));
        }
        format!("{} can't be defined in terms of each other.", crate::check::listed(&all, "and"))
    }
    /// what is said about functions that call themselves without an end
    pub fn endless_text(&mut self, f: Name) -> String {
        let shown = self.shown_name(f);
        let mut all = self.circle(f);
        if all.len() > 1 {
            all.reverse();
            let all: Vec<String> = all.into_iter().map(|m| self.shown_name(m)).collect();
            return format!("The definitions of functions {} depend on each other. If they are meant to be mutually recursive functions, try adding a valid base case.", crate::check::listed(&all, "and"));
        }
        // G(x)=G(x)+1 is beyond help
        let d = &self.defs[f as usize];
        let mut the_same = false;
        if let (Some(a), Some(params)) = (&d.ast, &d.params) {
            a.walk(&mut |a| the_same |= matches!(a, Ast::Call(g, args) if *g == f && args.len() == params.len() && args.iter().zip(params).all(|(a, p)| matches!(a, Ast::Name(n) if n == p))));
        }
        let text = format!("The definition of function '{shown}' depends on itself.");
        if the_same { text } else { text + &format!(" If '{shown}' is meant to be a recursive function, try adding a valid base case.") }
    }

    /// does f call itself, directly or through others?
    pub fn calls_itself(&mut self, f: Name) -> bool {
        self.hangs_on(f, f)
    }

    /// the kinds f is being compiled for, if it is
    pub fn open_with(&self, f: Name, replaced: &[Name]) -> Option<&[Ty]> {
        self.open.iter().find(|o| o.key.0 == f && o.key.2 == replaced).map(|o| &o.key.1[..])
    }
    /// The code of function f for arguments of these kinds. `replaced`: names a `with` around the call replaces, their kinds behind the others.
    ///
    /// A function that calls itself is compiled in rounds. In the first, the branches with such a call are left out: the others say what
    /// kind it gives (as in Desmos, which wants a base case). The next round takes that for granted and must come to the same.
    pub fn instance(&mut self, f: Name, params: &[Name], kinds: &[Ty], replaced: &[Name]) -> Result<(u32, Ty), Error> {
        if let Some(text) = self.open_with(f, replaced).and_then(|own| other_kind(own, kinds)) {
            return wrong(text);
        }
        let key = (f, kinds.to_vec(), replaced.to_vec(), self.kinds_below(f));
        if let Some(&i) = self.instances.get(&key) {
            return Ok(i);
        }
        if let Some(at) = self.open.iter().position(|o| o.key == key) {
            if at < self.floor {
                return wrong(self.circle_text(f));
            }
            let o = &self.open[at];
            if let Some(ty) = o.guess {
                return Ok((o.code, ty));
            }
            self.unsolved.push(at);
            return wrong(NOT_YET);
        }
        let (ast, _) = self.formula(f)?;
        // (the copies that are only checked stand around it)
        if self.open.iter().all(|o| self.names.list[o.key.0 as usize].ends_with(' ')) && kinds.iter().any(|k| *k != Ty::Num) && self.calls_itself(f) {
            // the definition itself is wrong: whoever calls it hears that
            if let Err(e) = self.instance(f, params, &vec![Ty::Num; kinds.len()], replaced) {
                if e.text.starts_with(OTHER_KIND) {
                    return Err(e);
                }
            }
        }
        let with_kinds: Vec<(Name, Ty)> = params.iter().chain(replaced).copied().zip(kinds.iter().copied()).collect();
        let again = self.calls_itself(f);
        let role = std::mem::replace(&mut self.role, Role::Plain);
        let (at, place, asked) = (self.open.len(), self.codes.len() as u32, self.unsolved.len());
        self.codes.push(Rc::default());
        self.shares.clear();
        self.open.push(Open { key: key.clone(), code: place, guess: None });
        let done = loop {
            let from = self.made.len();
            // (the variables of a curve are no parameters: y=x+random() is one straight line)
            let own = if self.names.list[f as usize].contains(" curve ") { 0 } else { params.len() };
            let round = compile_function(self, &ast, &with_kinds, with_kinds.len() - own);
            let own = self.unsolved[asked..].contains(&at);
            let mut k = 0;
            self.unsolved.retain(|&u| {
                k += 1;
                k <= asked || u != at
            });
            let guess = self.open[at].guess;
            let wrong_kind = match &round {
                Err(_) => None,
                Ok((_, ty)) if guess.map_or(!own, |g| g == *ty) => {
                    break round;
                }
                Ok((_, ty)) => Some(*ty),
            };
            for key in self.made.drain(from..) {
                self.instances.remove(&key);
            }
            match (wrong_kind, guess) {
                (None, _) => break round,
                (Some(ty), Some(g)) if ty.is_list() && !g.is_list() && ty.element() == g => break wrong(PER_ELEMENT),
                // [] may turn out to be a list of anything
                (Some(ty), None | Some(Ty::Empty)) if guess != Some(ty) => self.open[at].guess = Some(ty),
                _ => break wrong(NOT_YET),
            }
        };
        let guess = self.open.pop().and_then(|o| o.guess);
        self.role = role;
        let done = match done {
            Err(e) if e.text == NOT_YET && self.unsolved.len() == asked && !self.names.list[f as usize].contains(' ') => wrong(self.endless_text(f)),
            Err(e) if e.text == PER_ELEMENT && self.open.iter().all(|o| self.names.list[o.key.0 as usize].ends_with(' ')) && guess.is_some_and(|t| !t.is_list()) => wrong(no_use(&self.shown_name(f), kinds)),
            done => done,
        };
        let (mut code, ty) = done?;
        let (last, climb) = if again { crate::climb::way_of(self, f, params, &ast) } else { (false, None) };
        if let Some(c) = Rc::get_mut(&mut code) {
            c.again = again;
            c.rises = crate::abreast::rises(c, place).filter(|_| again && replaced.is_empty());
            (c.last, c.climb) = (last, climb.filter(|w| replaced.is_empty() && kinds[w.place] == Ty::Num));
        }
        self.codes[place as usize] = code;
        // a function further out is still in its first round: this one is compiled again in the next
        if self.unsolved.len() == asked {
            self.instances.insert(key.clone(), (place, ty));
            self.made.push(key);
        }
        if self.open.is_empty() {
            self.unsolved.clear();
            self.made.clear();
        }
        Ok((place, ty))
    }
    pub fn can_be_written(&self, n: Name) -> Result<(), Error> {
        let d = &self.defs[n as usize];
        let name = self.shown_name(n);
        if d.params.is_some() {
            return wrong(format!("'{name}' cannot be updated because it is a function."));
        }
        if ["x", "y", "\u{3b8}", "e"].contains(&name.as_str()) || self.names.is_i(n) {
            return wrong(format!("Variable '{name}' cannot be updated."));
        }
        if self.twice.contains(&n) {
            return wrong(self.twice_text(n));
        }
        if d.ast.is_none() && d.error.is_none() && d.item == usize::MAX || matches!(d.ast.as_deref(), Some(Ast::Fitted(..))) {
            return wrong(format!("Variable '{name}' must be defined to be updated."));
        }
        Ok(())
    }

    /// a formula from outside the graph
    pub fn compile(&mut self, latex: &str) -> Result<(Rc<Code>, Ty), Error> {
        let ast = self.read(latex)?;
        self.grow();
        self.readers.resize(self.defs.len(), vec![]);
        compile_function(self, &ast, &[], 0)
    }

    // ---------------------------------------------------------------- changing

    /// n is a formula that came later: it hangs on what it reads
    pub fn link(&mut self, n: Name, a: &Ast) {
        self.readers.resize(self.defs.len(), vec![]);
        let mut found = HashSet::new();
        names_in(a, &mut vec![], &mut found);
        for r in found {
            if !self.readers[r as usize].contains(&n) {
                self.readers[r as usize].push(n);
            }
        }
        self.below.clear();
    }
    /// definition d has another formula: compiled and worked out when it is next needed
    pub fn renew(&mut self, d: Name) {
        let now = self.now;
        let d = &mut self.defs[d as usize];
        if d.ast.is_some() {
            d.error = None;
        }
        (d.state, d.code, d.val, d.changed, d.checked, d.fixed, d.failed) = (State::New, None, Val::None, now, 0, false, None);
    }
    /// the code of a function that is gone or has changed
    pub fn forget(&mut self, f: Name) {
        self.instances.retain(|k, _| k.0 != f);
    }
    pub fn kinds_changed(&self) -> u64 {
        self.kinds_changed
    }

    /// a formula beside those of the graph, worked out when it is asked for
    pub fn beside(&mut self, label: &str, latex: &str) -> Name {
        let label = format!("{label} ");
        if let Some(n) = self.names.find(&label) {
            return n;
        }
        let ast = self.read(latex);
        let n = self.names.id(&label);
        self.grow();
        if let Ok(a) = &ast {
            self.link(n, a);
        }
        // it belongs to no item, but it is a formula
        self.put(n, None, ast, usize::MAX);
        n
    }

    /// what the dot in the list does: hide an item, or everything in a folder, or show it again
    pub fn hide(&mut self, i: usize, yes: bool) {
        self.items[i].json["hidden"] = yes.into();
        for k in 0..self.items.len() {
            if k != i && self.items[k].folder != Some(i) {
                continue;
            }
            let away = self.items[k].folder.is_some_and(|f| self.items[f].json["hidden"] == true);
            let e = &mut self.items[k];
            let (hidden, label) = (e.json["hidden"] == true, e.json["showLabel"] == true);
            (e.hidden, e.label_only) = (hidden && !label || away, hidden && label);
            self.shown[k] = None;
        }
    }

    /// whether equal steps on the x and the y axis are equal factors
    pub fn log_axes(&self) -> [bool; 2] {
        ["xAxisScale", "yAxisScale"].map(|k| self.graph[k] == "logarithmic")
    }
    /// another part of the paper, or paper of another size
    pub fn see(&mut self, viewport: [f64; 4], size: (f64, f64)) {
        if self.viewport == viewport && self.size == size {
            return;
        }
        if self.size != size {
            self.now += 1;
            for (w, v) in [("\\width", size.0), ("\\height", size.1)] {
                let n = self.names.id(w);
                self.set_value(n, Val::Num(crate::num::float(v)), Ty::Num);
            }
        }
        (self.viewport, self.size) = (viewport, size);
        // lines are followed only where they can be seen
        for i in 0..self.items.len() {
            if self.items[i].curve.is_some() {
                self.shown[i] = None;
            }
        }
    }

    /// a name whose formula is just a number: it has a slider, and a point can drag it
    pub fn plain_number(&self, d: Name) -> bool {
        let d = &self.defs[d as usize];
        if d.params.is_some() || d.item == usize::MAX || d.error.is_some() {
            return false;
        }
        match d.ast.as_deref() {
            _ if d.fixed => d.ty == Ty::Num,
            Some(Ast::Num(_) | Ast::Slider(_)) => true,
            Some(Ast::Neg(a)) => matches!(**a, Ast::Num(_)),
            _ => false,
        }
    }
    /// give names new values by hand, as an action would write them
    pub fn write(&mut self, all: Vec<(Name, Val)>) {
        self.now += 1;
        for (n, v) in all {
            if v.is_defined() {
                let (v, ty) = crate::print::as_written(v);
                self.set_value(n, v, ty);
            }
        }
    }

    /// give a name a value; true if that is a new one
    pub fn set_value(&mut self, n: Name, v: Val, ty: Ty) -> bool {
        let k = n as usize;
        if self.defs[k].state == State::Done && self.defs[k].ty == ty && self.defs[k].val == v {
            self.defs[k].fixed = true;
            return false;
        }
        let old = self.defs[k].ty;
        let new_kind = self.defs[k].state == State::Done && (self.defs[k].ty != ty || self.defs[k].error.is_some());
        self.shares.clear();
        let now = self.now;
        let d = &mut self.defs[k];
        (d.val, d.ty, d.fixed, d.state, d.error, d.failed) = (v, ty, true, State::Done, None, None);
        (d.changed, d.checked) = (now, now);
        if new_kind {
            self.kinds_changed += 1;
            // whoever reads it was compiled for the old kind: again when it is next needed (`ready`)
            let below: Vec<Name> = self.all_below(n).iter().copied().collect();
            if !self.varying.contains(&n) {
                self.varying.push(n);
                let bit = 1u128 << (self.varying.len() - 1).min(127);
                self.defs[k].ty = old;
                for &b in &below {
                    self.defs[b as usize].varies |= bit;
                    let d = &self.defs[b as usize];
                    if d.state == State::Done && !d.fixed && d.params.is_none() {
                        let kinds = self.kinds_below(b);
                        self.keep(b, kinds);
                    }
                }
                self.defs[k].ty = ty;
            }
            for &b in &below {
                let d = &mut self.defs[b as usize];
                if d.fixed {
                    continue;
                }
                if d.ast.is_some() {
                    d.error = None;
                }
                (d.state, d.code, d.val, d.changed) = (State::New, None, Val::None, now);
            }
        }
        true
    }
}

pub fn names_in(a: &Ast, bound: &mut Vec<Name>, out: &mut HashSet<Name>) {
    names_in_order(a, bound, &mut |n| {
        out.insert(n);
    });
}
/// every name a formula reads itself, in the order they stand in it; `bound`: those that belong to a function, a `for`, a sum around it
fn factors(a: &Ast, out: &mut dyn FnMut(&Ast)) {
    match a {
        Ast::Op(crate::parse::Op::Mul | crate::parse::Op::Beside, a, b) => {
            factors(a, out);
            factors(b, out);
        }
        a => out(a),
    }
}
/// \\{r>0\\}
fn is_condition_on(a: &Ast, n: Name) -> bool {
    matches!(a, Ast::When(c, None) if c.len() == 1 && c[0].1.is_none()) && reads_or_sets(a, n)
}
/// is n read in it, or given a new value?
pub fn reads_or_sets(a: &Ast, n: Name) -> bool {
    let mut own = false;
    names_in_order(a, &mut vec![], &mut |m| own |= m == n);
    a.walk(&mut |a| own |= matches!(a, Ast::Set(m, _) if *m == n));
    own
}
/// how the mistake of a slider that ends at itself begins
pub const ON_ITSELF: &str = "Slider limits cannot depend on the slider variable ";

pub fn names_in_order(a: &Ast, bound: &mut Vec<Name>, out: &mut dyn FnMut(Name)) {
    names_where(a, bound, &mut |n, _| out(n));
}
/// ... and with what is bound where it stands
pub fn names_where(a: &Ast, bound: &mut Vec<Name>, out: &mut dyn FnMut(Name, &[Name])) {
    let mut each = |xs: &[Ast], bound: &mut Vec<Name>| xs.iter().for_each(|x| names_where(x, bound, out));
    match a {
        Ast::Num(_) => {}
        Ast::Fitted(d, _) => out(*d, bound),
        Ast::Slider(p) => p.iter().flatten().for_each(|x| names_where(x, bound, out)),
        Ast::Name(n) => {
            if !bound.contains(n) {
                out(*n, bound);
            }
        }
        Ast::Call(f, args) | Ast::Slope(f, args, _) => {
            out(*f, bound);
            args.iter().for_each(|x| names_where(x, bound, out));
        }
        Ast::Big(_, body, v) | Ast::Along(body, v) => {
            names_where(&v.1, bound, out);
            names_where(&v.2, bound, out);
            bound.push(v.0);
            names_where(body, bound, out);
            bound.pop();
        }
        Ast::Matrix(rows) => rows.iter().for_each(|r| each(r, bound)),
        Ast::Cell(m, r, c) => {
            names_where(m, bound, out);
            r.iter().chain(c).for_each(|x| names_where(x, bound, out));
        }
        Ast::Fn(_, xs, _) | Ast::Extra(_, xs) | Ast::Foreign(_, xs) | Ast::List(xs) | Ast::Group(xs) | Ast::Bare(xs) | Ast::Cells(xs) | Ast::Compare(xs, _) => each(xs, bound),
        Ast::Op(_, a, b) | Ast::Logic(_, a, b) | Ast::Regress(a, b) => {
            names_where(a, bound, out);
            names_where(b, bound, out);
        }
        Ast::Diff(a, _) | Ast::Transposed(a, _) | Ast::Called(_, a) | Ast::Neg(a) | Ast::Dot(a) | Ast::Degree(a) | Ast::Fact(a) | Ast::Member(a, _) | Ast::Set(_, a) => names_where(a, bound, out),
        Ast::Range(a, b) => a.iter().chain(b).for_each(|x| names_where(x, bound, out)),
        Ast::At(a, xs) => {
            names_where(a, bound, out);
            xs.iter().for_each(|x| names_where(x, bound, out));
        }
        Ast::When(cases, other) => {
            for (c, v) in cases {
                names_where(c, bound, out);
                v.iter().for_each(|v| names_where(v, bound, out));
            }
            other.iter().for_each(|v| names_where(v, bound, out));
        }
        Ast::For(body, binds) | Ast::With(body, binds) => {
            for b in binds {
                names_where(&b.1, bound, out);
            }
            let n = bound.len();
            bound.extend(binds.iter().map(|b| b.0));
            names_where(body, bound, out);
            bound.truncate(n);
        }
    }
}
