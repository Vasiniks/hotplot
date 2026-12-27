//! The graph: items as Desmos lists them, and every formula in them as a definition with a number.
use crate::code::{compile_function, Code};
use crate::num::NAN;
use crate::parse::{parse, split_define, unknown, wrong, Ast, Error, Fun, Name, Names};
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
    pub json: Json,
    pub hidden: bool,
    /// a hidden point whose label is shown: not drawn, but it can still be clicked
    pub label_only: bool,
    /// a line or an area given by a formula in x, y, t or \theta
    pub curve: Option<crate::curves::Curve>,
    /// a picture in front of the graph paper
    pub front: bool,
}

pub struct Graph {
    pub names: Names,
    pub defs: Vec<Def>,
    pub items: Vec<Item>,
    pub codes: Vec<Rc<Code>>,
    instances: HashMap<(Name, Vec<Ty>, u64), (u32, Ty)>,
    /// names whose kind an action has changed (a list that became empty ...): what hangs on them is compiled for each combination once
    varying: Vec<Name>,
    compiled: HashMap<(Name, u64), (Option<Rc<Code>>, Ty, Option<Error>)>,
    /// who reads a name, and everything that hangs on it
    readers: Vec<Vec<Name>>,
    pub below: HashMap<Name, HashSet<Name>>,
    pub draw_places: u32,
    pub ticker: Option<u32>,
    pub min_step: Option<u32>,
    pub dt: Name,
    pub index: Name,
    pub role: Role,
    /// what the state says about the graph paper
    pub graph: Json,
    pub viewport: [f64; 4],
    pub size: (f64, f64),
    /// what each item shows, once asked
    pub shown: Vec<Option<crate::frame::Shown>>,

    pub now: u64,
    pub count: u64,
    pub reader: u64,
    pub reading: Vec<u32>,
    pub failed: Option<Rc<str>>,
    pub slots: Vec<Val>,
    pub base: usize,
    pub ix: usize,
    pub loop_key: u64,
    pub seed: u64,
    pub draws: u64,
    pub acting: bool,
    /// while acting: places in `slots` that hold something drawn
    pub drawn_slots: Vec<usize>,
    /// measure how long each definition takes
    pub watch: bool,
    /// milliseconds from which a tick is told about (`--slow`), and those spent on compiling in this one
    pub slow: f64,
    pub compiling: f64,
}

/// the formulas an item can have besides its own
const IMAGE_PARTS: [&str; 6] = ["center", "width", "height", "angle", "opacity", "mask"];
const FORMULA_PARTS: [&str; 8] = ["colorLatex", "lineWidth", "fillOpacity", "lineOpacity", "pointOpacity", "pointSize", "labelSize", "labelAngle"];

pub const DT: &str = "\\dt";
pub const INDEX: &str = "\\index";

impl Graph {
    pub fn load(json: &Json, size: (f64, f64)) -> Result<Graph, String> {
        let list = json["expressions"]["list"].as_array().ok_or("no expressions.list in this file: is it what Calc.getState() gives?")?;
        if json["graph"]["degreeMode"] == true {
            return Err("this graph counts angles in degrees, which the engine can't do yet".into());
        }
        if ["xAxisScale", "yAxisScale"].iter().any(|k| json["graph"][k] == "logarithmic") {
            return Err("this graph has a logarithmic axis, which the engine can't do yet".into());
        }
        for k in ["polarMode", "threeDMode"] {
            if json["graph"][k] == true {
                eprintln!("the graph paper is drawn as if {k} were off");
            }
        }
        let view = &json["graph"]["viewport"];
        let side = |k: &str, or: f64| view[k].as_f64().unwrap_or(or);
        // Desmos keeps the width and makes both axes equally long
        let (x, mut y) = ([side("xmin", -10.0), side("xmax", 10.0)], [side("ymin", -10.0), side("ymax", 10.0)]);
        if json["graph"]["squareAxes"] != false {
            let (middle, half) = ((y[0] + y[1]) / 2.0, (x[1] - x[0]) / 2.0 * size.1 / size.0);
            // sides saved with rounded numbers stay as they are
            if (half * 2.0 / (y[1] - y[0]) - 1.0).abs() > 0.005 {
                y = [middle - half, middle + half];
            }
        }
        let mut g = Graph { names: Names::default(), defs: vec![], items: vec![], codes: vec![], instances: HashMap::new(), varying: vec![], compiled: HashMap::new(), readers: vec![], below: HashMap::new(),
            draw_places: 0, ticker: None, min_step: None, dt: 0, index: 1, role: Role::Plain, graph: json["graph"].clone(), viewport: [x[0], x[1], y[0], y[1]],
            size, shown: vec![],
            now: 1, count: 0, reader: 0, reading: vec![], failed: None, slots: Vec::with_capacity(1 << 14), base: 0, ix: 0, loop_key: 0, seed: 0, draws: 0,
            acting: false, drawn_slots: vec![], watch: false, slow: 0.0, compiling: 0.0 };
        for b in json["randomSeed"].as_str().unwrap_or("").bytes() {
            g.seed = (g.seed ^ b as u64).wrapping_mul(0x100000001B3);
        }
        for (w, v) in [(DT, f64::NAN), (INDEX, f64::NAN), ("\\width", size.0), ("\\height", size.1)] {
            let n = g.names.id(w);
            g.grow();
            g.set_value(n, Val::Num(if v.is_nan() { NAN } else { crate::num::float(v) }), Ty::Num);
        }

        // first the functions: f(x) is a call or a product, depending on them
        let mut heads = vec![];
        let mut functions = HashSet::new();
        for e in list {
            let head = if e["type"] == "expression" { split_define(e["latex"].as_str().unwrap_or("")) } else { None };
            if let Some((n, Some(_), _)) = &head {
                functions.insert(g.names.id(n));
            }
            heads.push(head);
        }
        for (e, head) in list.iter().zip(heads) {
            g.add_item(e, head, &functions);
        }
        let away: HashSet<&str> = list.iter().filter(|e| e["type"] == "folder" && e["hidden"] == true).filter_map(|e| e["id"].as_str()).collect();
        for (i, e) in g.items.iter_mut().zip(list) {
            i.hidden |= e["folderId"].as_str().is_some_and(|f| away.contains(f));
        }
        g.shown.resize_with(g.items.len(), || None);
        let ticker = &json["expressions"]["ticker"];
        if let Some(h) = ticker["handlerLatex"].as_str().filter(|h| !h.is_empty()) {
            g.ticker = Some(g.add_formula("ticker", h, usize::MAX, &functions));
            let m = ticker["minStepLatex"].as_str().filter(|h| !h.is_empty()).unwrap_or("0");
            g.min_step = Some(g.add_formula("ticker's minimum step", m, usize::MAX, &functions));
        }
        g.grow();
        g.find_curves();
        for d in 0..g.defs.len() as u32 {
            if g.defs[d as usize].params.is_none() {
                let _ = g.kind_of(d);
            }
        }
        Ok(g)
    }

    pub fn grow(&mut self) {
        while self.defs.len() < self.names.list.len() {
            self.defs.push(Def::new());
        }
    }

    fn add_formula(&mut self, label: &str, latex: &str, item: usize, functions: &HashSet<Name>) -> u32 {
        // a label can't be a name of the graph: it has a blank or stands behind an id
        let n = self.names.id(&format!("{label} "));
        let ast = parse(latex, &mut self.names, &|n| functions.contains(&n), &mut self.draw_places);
        self.grow();
        self.put(n, None, ast, item);
        n
    }
    pub fn put(&mut self, n: Name, params: Option<Vec<Name>>, ast: Result<Ast, Error>, item: usize) {
        let d = &mut self.defs[n as usize];
        d.item = item;
        d.params = params;
        match ast {
            Ok(a) => d.ast = Some(Rc::new(a)),
            Err(e) => d.error = Some(e),
        }
    }

    fn add_item(&mut self, e: &Json, head: Option<(String, Option<Vec<String>>, &str)>, functions: &HashSet<Name>) {
        let at = self.items.len();
        let id = e["id"].as_str().map(String::from).unwrap_or_else(|| at.to_string());
        let mut item = Item { id: id.clone(), kind: Kind::Formula, def: None, curve: None, parts: vec![], json: e.clone(), hidden: e["hidden"] == true && e["showLabel"] != true, label_only: e["hidden"] == true && e["showLabel"] == true, front: e["foreground"] == true };
        let mut parts: Vec<(&'static str, &str)> = vec![];
        match e["type"].as_str().unwrap_or("") {
            "folder" => item.kind = Kind::Folder,
            "text" => item.kind = Kind::Note,
            "table" => item.kind = Kind::NotYet("a table"),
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
                    let ast = parse(body, &mut self.names, &|n| functions.contains(&n), &mut self.draw_places);
                    self.grow();
                    if self.defs[n as usize].item != usize::MAX || self.defs[n as usize].fixed {
                        let twice = wrong(format!("'{name}' is defined more than once."));
                        let label = self.names.id(&format!("{name} again, item {id} "));
                        self.grow();
                        self.put(label, None, twice, at);
                        item.def = Some(label);
                    } else {
                        let ast = self.with_slider(e, params.is_some(), ast, functions);
                        self.put(n, params, ast, at);
                        item.def = Some(n);
                    }
                } else if !latex.is_empty() {
                    let n = self.add_formula(&format!("item {id}"), latex, at, functions);
                    item.def = Some(n);
                    if matches!(self.defs[n as usize].ast.as_deref(), Some(Ast::Compare(..))) {
                        item.kind = Kind::NotYet("a curve or an area");
                    }
                }
                for (part, key) in [("from", "min"), ("to", "max")] {
                    parts.extend(["parametricDomain", "polarDomain", "domain"].iter().filter_map(|d| Some((part, e[d][key].as_str()?))).take(1));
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
            let n = self.add_formula(&format!("item {id} {part}"), latex, at, functions);
            item.parts.push((part, n));
        }
        self.items.push(item);
    }

    /// A plain number with a slider keeps to its steps and its hard ends.
    fn with_slider(&mut self, e: &Json, function: bool, ast: Result<Ast, Error>, functions: &HashSet<Name>) -> Result<Ast, Error> {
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
        let mut read = |key: &str, wanted: bool, or: f64| -> Result<Option<Ast>, Error> {
            if !wanted {
                return Ok(None);
            }
            match s[key].as_str().filter(|l| !l.trim().is_empty()) {
                Some(l) => {
                    let a = parse(l, &mut self.names, &|n| functions.contains(&n), &mut self.draw_places);
                    self.grow();
                    a.map(Some)
                }
                None => Ok(Some(Ast::Num(crate::num::float(or)))),
            }
        };
        let least = read("min", s["hardMin"] == true, -10.0)?;
        let most = read("max", s["hardMax"] == true, 10.0)?;
        let step = read("step", s["step"].as_str().is_some_and(|x| !x.trim().is_empty()), 0.0)?;
        if least.is_none() && most.is_none() && step.is_none() {
            return Ok(ast);
        }
        Ok(Ast::Slider(Box::new([Some(ast), least, most, step])))
    }

    // ---------------------------------------------------------------- who reads what

    /// the definition of f', made when it is first needed
    pub fn slope_of(&mut self, f: Name) -> Result<Name, Error> {
        let label = format!("{}'()", self.names.list[f as usize]);
        if let Some(n) = self.names.find(&label) {
            return Ok(n);
        }
        let (ast, params) = self.formula(f)?;
        let Some([x]) = params.as_deref() else { return unknown("the slope of a function with more than one value") };
        let mut known = vec![(*x, None)];
        let d = crate::slope::slope(&ast, &mut known, &mut self.names)?;
        let n = self.names.id(&label);
        self.grow();
        let item = self.defs[f as usize].item;
        self.readers.resize(self.defs.len(), vec![]);
        self.readers[f as usize].push(n);
        let mut found = HashSet::new();
        names_in(&d, &mut vec![*x], &mut found);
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
                Ast::Call(f, _) | Ast::Slope(f, _) if seen.insert(*f) => todo.push(*f),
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

    pub fn formula(&self, n: Name) -> Result<(Rc<Ast>, Option<Vec<Name>>), Error> {
        let d = &self.defs[n as usize];
        if let Some(a) = &d.ast {
            return Ok((a.clone(), d.params.clone()));
        }
        if let Some(e) = &d.error {
            return Err(Error { text: format!("'{}' is in error: {}", self.names.list[n as usize], e.text), unknown: e.unknown });
        }
        if d.fixed {
            return wrong("this name has no formula");
        }
        wrong(format!("Too many variables. Try defining '{}'.", self.names.list[n as usize]))
    }

    /// compiled for the present kinds?
    #[inline]
    pub fn ready(&mut self, n: Name) {
        if self.defs[n as usize].state != State::New {
            return;
        }
        let start = self.watch.then(std::time::Instant::now);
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
                    Some(e) => Err(Error { text: format!("'{}' is in error: {}", self.names.list[k].trim(), e.text), unknown: e.unknown }),
                    None => Ok(self.defs[k].ty),
                }
            }
            State::Busy => return wrong(format!("'{}' can't be defined in terms of itself.", self.names.list[k])),
            State::New => {}
        }
        if self.defs[k].item == usize::MAX && self.defs[k].ast.is_none() && self.defs[k].error.is_none() {
            return wrong(format!("Too many variables. Try defining '{}'.", self.names.list[k]));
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
        let done = self.formula_of_value(n).and_then(|ast| compile_function(self, &ast, &[]));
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
                key = (key ^ (i as u64 + 1) << 8 ^ (self.defs[self.varying[i] as usize].ty as u64 + 1)).wrapping_mul(0x9E3779B97F4A7C15);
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
            return wrong(format!("'{}' is a function. Try using parentheses.", self.names.list[n as usize]));
        }
        Ok(ast)
    }

    /// the code of function f for arguments of these kinds
    pub fn instance(&mut self, f: Name, params: &[Name], kinds: &[Ty]) -> Result<(u32, Ty), Error> {
        let key = (f, kinds.to_vec(), self.kinds_below(f));
        if let Some(&i) = self.instances.get(&key) {
            return Ok(i);
        }
        if self.defs[f as usize].state == State::Busy {
            return unknown(format!("'{}' calls itself", self.names.list[f as usize]));
        }
        let (ast, _) = self.formula(f)?;
        self.defs[f as usize].state = State::Busy;
        let with_kinds: Vec<(Name, Ty)> = params.iter().copied().zip(kinds.iter().copied()).collect();
        let role = std::mem::replace(&mut self.role, Role::Plain);
        let done = compile_function(self, &ast, &with_kinds);
        self.role = role;
        self.defs[f as usize].state = State::New;
        let (code, ty) = done?;
        self.codes.push(code);
        let i = (self.codes.len() as u32 - 1, ty);
        self.instances.insert(key, i);
        Ok(i)
    }
    pub fn can_be_written(&self, n: Name) -> Result<(), Error> {
        let d = &self.defs[n as usize];
        if d.params.is_some() || d.ast.is_none() && d.error.is_none() && d.item == usize::MAX {
            return wrong(format!("'{}' can't be set: it is no variable of the graph.", self.names.list[n as usize]));
        }
        Ok(())
    }

    /// a formula from outside the graph
    pub fn compile(&mut self, latex: &str) -> Result<(Rc<Code>, Ty), Error> {
        let defs = &self.defs;
        let ast = parse(latex, &mut self.names, &|n| defs.get(n as usize).is_some_and(|d| d.params.is_some()), &mut self.draw_places)?;
        self.grow();
        self.readers.resize(self.defs.len(), vec![]);
        compile_function(self, &ast, &[])
    }

    // ---------------------------------------------------------------- changing

    /// give a name a value; true if that is a new one
    pub fn set_value(&mut self, n: Name, v: Val, ty: Ty) -> bool {
        let k = n as usize;
        if self.defs[k].state == State::Done && self.defs[k].ty == ty && self.defs[k].val == v {
            self.defs[k].fixed = true;
            return false;
        }
        let old = self.defs[k].ty;
        let new_kind = self.defs[k].state == State::Done && (self.defs[k].ty != ty || self.defs[k].error.is_some());
        let now = self.now;
        let d = &mut self.defs[k];
        (d.val, d.ty, d.fixed, d.state, d.error, d.failed) = (v, ty, true, State::Done, None, None);
        (d.changed, d.checked) = (now, now);
        if new_kind {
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
    let mut each = |xs: &[Ast], bound: &mut Vec<Name>| xs.iter().for_each(|x| names_in(x, bound, out));
    match a {
        Ast::Num(_) => {}
        Ast::Slider(p) => p.iter().flatten().for_each(|x| names_in(x, bound, out)),
        Ast::Name(n) => {
            if !bound.contains(n) {
                out.insert(*n);
            }
        }
        Ast::Call(f, args) | Ast::Slope(f, args) => {
            each(args, bound);
            out.insert(*f);
        }
        Ast::Big(_, body, v) => {
            names_in(&v.1, bound, out);
            names_in(&v.2, bound, out);
            bound.push(v.0);
            names_in(body, bound, out);
            bound.pop();
        }
        Ast::Fn(_, xs, _) | Ast::Extra(_, xs) | Ast::List(xs) | Ast::Group(xs) | Ast::Compare(xs, _) => each(xs, bound),
        Ast::Op(_, a, b) => {
            names_in(a, bound, out);
            names_in(b, bound, out);
        }
        Ast::Neg(a) | Ast::Fact(a) | Ast::Member(a, _) | Ast::Set(_, a) => names_in(a, bound, out),
        Ast::Range(a, b) => a.iter().chain(b).for_each(|x| names_in(x, bound, out)),
        Ast::At(a, xs) => {
            each(xs, bound);
            names_in(a, bound, out);
        }
        Ast::When(cases, other) => {
            for (c, v) in cases {
                names_in(c, bound, out);
                v.iter().for_each(|v| names_in(v, bound, out));
            }
            other.iter().for_each(|v| names_in(v, bound, out));
        }
        Ast::For(body, binds) | Ast::With(body, binds) => {
            for b in binds {
                names_in(&b.1, bound, out);
            }
            let n = bound.len();
            bound.extend(binds.iter().map(|b| b.0));
            names_in(body, bound, out);
            bound.truncate(n);
        }
    }
}
