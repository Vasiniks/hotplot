//! What an item says about itself in the list: its mistake in Desmos's words, and which names it offers to define with a slider.
//! Worked out when it is asked for: a graph with thousands of items has only a few of them in sight.
use crate::code::Node;
use crate::graph::{names_in_order, names_where, Graph};
use crate::parse::{split_define, split_start, Ast, Cmp, Error, Name};
use crate::value::{Thing, Ty, Val};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// what stands below an item's formula if something is missing or wrong
/// words that are offered like names of one letter, because the field has a sign of its own for them
const OFFERED: [&str; 8] = ["p", "cross", "proj", "lg", "product", "ne", "neq", "pm"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Says {
    pub error: Option<String>,
    /// a function that calls itself without an end: a button offers to add this start, "G(1)="
    pub start: Option<String>,
    /// names it offers to add with a slider, as LaTeX; with more than one there is a button "all" too
    pub offers: Vec<String>,
}

/// 'a', 'b' or 'c'
pub fn listed(names: &[String], last: &str) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("'{n}'")).collect();
    match &quoted[..] {
        [] => String::new(),
        [one] => one.clone(),
        [all @ .., end] => format!("{} {last} {end}", all.join(", ")),
    }
}
/// a mistake, and the names one could define to mend it
struct Fault {
    text: String,
    offers: Vec<Name>,
}
impl From<String> for Fault {
    fn from(text: String) -> Fault {
        Fault { text, offers: vec![] }
    }
}
impl From<&str> for Fault {
    fn from(text: &str) -> Fault {
        text.to_string().into()
    }
}
fn text_of(e: &Error) -> Fault {
    e.text.clone().into()
}

/// what the free names of an item are
struct Free {
    all: Vec<Name>,
    /// parameters that a definition it reads has free
    through: Vec<Name>,
    x: Name,
    y: Name,
    r: Name,
    turn: Name,
    t: Name,
}
impl Free {
    fn only(&self, these: &[Name]) -> bool {
        self.all.iter().all(|n| these.contains(n))
    }
    fn has(&self, n: Name) -> bool {
        self.all.contains(&n)
    }
    /// those that one would define
    fn others(&self, but: &[Name]) -> Vec<Name> {
        self.all.iter().copied().filter(|n| ![self.x, self.y, self.turn].contains(n) && !but.contains(n)).collect()
    }
}

impl Graph {
    /// it has a value although it names something nobody has defined
    fn passes_by(&mut self, n: Name) -> bool {
        self.kind_of(n).is_ok() && self.defs[n as usize].code.as_ref().is_some_and(|c| c.nodes.iter().any(|x| matches!(x, crate::code::Node::Missing(_))))
    }
    /// has this name a value? A definition that can't be read counts as none.
    pub fn is_free(&self, n: Name) -> bool {
        let d = &self.defs[n as usize];
        if let Some(Ast::Fitted(r, _)) = d.ast.as_deref() {
            return self.unfitted(*r);
        }
        !d.fixed && d.ast.is_none() && !self.twice.contains(&n) && !d.error.as_ref().is_some_and(|e| e.unknown)
    }
    /// the names without a value that a formula hangs on, in the order they are met
    pub fn free_names(&self, a: &Ast, bound: &[Name]) -> Vec<Name> {
        self.collect_free(a, bound, &mut HashMap::new())
    }
    /// `known`: what the definitions met so far hang on; one that is just being looked at counts as nothing.
    /// A parameter, `for` or `with` also gives a value to a name without one in the definitions that are read there.
    fn collect_free(&self, a: &Ast, bound: &[Name], known: &mut HashMap<Name, Vec<Name>>) -> Vec<Name> {
        let (mut out, mut found) = (vec![], vec![]);
        names_where(a, &mut bound.to_vec(), &mut |n, bound| found.push((n, bound.to_vec())));
        for (n, bound) in found {
            let mut add = |n: Name| if !out.contains(&n) { out.push(n) };
            if self.defs.len() <= n as usize {
                continue;
            }
            if self.is_free(n) {
                if !self.names.list[n as usize].ends_with(' ') {
                    add(n);
                }
                continue;
            }
            if !known.contains_key(&n) {
                known.insert(n, vec![]);
                let d = &self.defs[n as usize];
                if let Some(ast) = d.ast.clone().filter(|a| !matches!(**a, Ast::Cells(_) | Ast::Fitted(..))) {
                    // an end of a slider that is no number counts for nothing
                    let ast = match &*ast { Ast::Slider(p) => p[0].clone().unwrap().into(), _ => ast };
                    let below = self.collect_free(&ast, d.params.as_deref().unwrap_or(&[]), known);
                    known.insert(n, below);
                }
            }
            known[&n].iter().filter(|n| !bound.contains(n)).for_each(|&n| add(n));
        }
        out
    }

    /// the function of item i draws random numbers
    fn function_draws(&mut self, i: usize, params: &[Name]) -> bool {
        let Some(f) = self.items[i].def else { return false };
        self.instance(f, params, &vec![Ty::Num; params.len()], &[]).is_ok_and(|c| self.draws(c.0))
    }
    /// does what the function of item i gives hang on one of its parameters?
    fn takes(&mut self, i: usize, params: &[Name]) -> bool {
        let Some(f) = self.items[i].def else { return true };
        let Ok((code, _)) = self.instance(f, params, &vec![Ty::Num; params.len()], &[]) else { return true };
        let used = self.slots_read(code, &mut HashMap::new());
        (0..params.len() as u32).any(|k| used.contains(&k))
    }
    /// the first of these names without a value that a random draw in the formula hangs on
    fn seed_hangs_on(&mut self, a: &Ast, free: &[Name]) -> Option<Name> {
        let sides: Vec<&Ast> = match a {
            Ast::Compare(sides, _) => sides.iter().collect(),
            Ast::Along(body, _) => vec![body],
            Ast::Regress(..) | Ast::Foreign(..) => return None,
            a => vec![a],
        };
        let mut names: Vec<(Name, Ty)> = free.iter().map(|&n| (n, Ty::Num)).collect();
        if let Ast::Along(_, v) = a {
            names.push((v.0, Ty::Num));
        }
        // (of a slope there is nothing left to draw)
        let mut slope = false;
        a.walk(&mut |a| slope |= matches!(a, Ast::Diff(..) | Ast::Slope(..)));
        if names.is_empty() || slope {
            return None;
        }
        let codes: Vec<Rc<crate::code::Code>> = sides.iter().filter_map(|s| Some(crate::code::compile_function(self, s, &names, names.len()).ok()?.0)).collect();
        (0..names.len()).find(|&k| codes.iter().any(|c| self.reaches_seed(c, k as u32, &mut vec![]).0)).map(|k| names[k].0)
    }
    /// what hangs on this slot: the seed of a draw, and what comes out
    fn reaches_seed(&self, c: &crate::code::Code, slot: u32, around: &mut Vec<(u32, u32)>) -> (bool, bool) {
        let (mut slots, mut of) = (HashSet::from([slot]), vec![false; c.nodes.len()]);
        loop {
            let before = (slots.len(), of.iter().filter(|x| **x).count());
            for (k, n) in c.nodes.iter().enumerate() {
                let mut hangs = matches!(n, Node::Slot(s) | Node::Element(s) | Node::Lazy(s, _) if slots.contains(s));
                match n {
                    Node::Random(d) | Node::Shuffle(d) if d.seed.iter().chain(&d.params).any(|p| of[*p as usize]) => return (true, true),
                    Node::Call(f, args) => {
                        for (i, _) in args.iter().enumerate().filter(|a| of[*a.1 as usize]) {
                            let at = (*f, i as u32);
                            if around.contains(&at) {
                                continue;
                            }
                            around.push(at);
                            let (seed, out) = self.reaches_seed(&self.codes[*f as usize], at.1, around);
                            around.pop();
                            if seed {
                                return (true, true);
                            }
                            hangs |= out;
                        }
                    }
                    n => n.parts(&mut |p| hangs |= of[p as usize]),
                }
                of[k] = hangs;
                match n {
                    Node::Lazy(s, a) if of[*a as usize] => { slots.insert(*s); }
                    Node::Map(m) | Node::Filter(m, _) => slots.extend(m.sources.iter().filter(|s| of[s.1 as usize]).map(|s| s.0)),
                    Node::For(l) => slots.extend(l.vars.iter().filter(|s| of[s.1 as usize]).map(|s| s.0)),
                    Node::Big(b) if of[b.from as usize] || of[b.to as usize] => { slots.insert(b.slot); }
                    _ => {}
                }
            }
            if before == (slots.len(), of.iter().filter(|x| **x).count()) {
                return (false, of[c.root as usize]);
            }
        }
    }
    /// a random number is drawn in it, or in a function it calls
    pub fn draws(&self, code: u32) -> bool {
        let (mut todo, mut seen) = (vec![code], HashSet::new());
        while let Some(k) = todo.pop() {
            if seen.insert(k) {
                for n in &self.codes[k as usize].nodes {
                    match n {
                        Node::Random(_) | Node::Shuffle(_) => return true,
                        Node::Call(f, _) => todo.push(*f),
                        _ => {}
                    }
                }
            }
        }
        false
    }
    /// The list in this slot is only taken element by element (x+1, not total(x), x[2] or a `for` over it); true: what comes out is such
    /// a list as well. None: it is used as a list.
    pub fn by_elements(&self, code: u32, slot: u32, around: &mut Vec<(u32, u32)>) -> Option<bool> {
        if around.contains(&(code, slot)) {
            return Some(false);
        }
        around.push((code, slot));
        let c = self.codes[code as usize].clone();
        // (a node is made after its parts, so they are all known)
        let mut of = vec![false; c.nodes.len()];
        for (k, n) in c.nodes.iter().enumerate() {
            of[k] = match n {
                Node::Slot(s) => *s == slot,
                Node::Lazy(_, a) => of[*a as usize],
                Node::Fill(a, b) => of[*a as usize] || of[*b as usize],
                Node::If(a, b, d) if !of[*a as usize] => of[*b as usize] || of[*d as usize],
                Node::Map(m) if !of[m.body as usize] => m.sources.iter().any(|s| of[s.1 as usize]),
                Node::Call(f, args) => {
                    let mut out = false;
                    for (i, _) in args.iter().enumerate().filter(|a| of[*a.1 as usize]) {
                        out |= self.by_elements(*f, i as u32, around)?;
                    }
                    out
                }
                // (that its numbers hang on the list is what this is about)
                Node::Random(d) | Node::Shuffle(d) if ![d.count, d.seed, d.from].into_iter().flatten().any(|p| of[p as usize]) => false,
                n => {
                    let mut used = false;
                    n.parts(&mut |p| used |= of[p as usize]);
                    if used {
                        return None;
                    }
                    false
                }
            };
        }
        around.pop();
        Some(of[c.root as usize])
    }
    /// the slots a code reads, also through the functions it calls
    fn slots_read(&self, code: u32, known: &mut HashMap<u32, Rc<HashSet<u32>>>) -> Rc<HashSet<u32>> {
        if let Some(k) = known.get(&code) {
            return k.clone();
        }
        // (one that calls itself: what it hands to itself says nothing new)
        known.insert(code, Rc::default());
        let c = self.codes[code as usize].clone();
        let (mut out, mut todo, mut seen) = (HashSet::new(), vec![c.root], HashSet::new());
        while let Some(n) = todo.pop() {
            if !seen.insert(n) {
                continue;
            }
            match &c.nodes[n as usize] {
                Node::Slot(s) => { out.insert(*s); }
                Node::Call(f, args) => {
                    let used = self.slots_read(*f, known);
                    todo.extend(args.iter().enumerate().filter(|a| used.contains(&(a.0 as u32))).map(|a| *a.1));
                }
                node => node.parts(&mut |p| todo.push(p)),
            }
        }
        let out = Rc::new(out);
        known.insert(code, out.clone());
        out
    }

    /// The kind of a formula if every free name in it is a number.
    pub fn kind_with(&mut self, label: &str, a: &Ast, params: &[Name], free: &[Name]) -> Result<Ty, Error> {
        let label = format!("{label} checked ");
        let n = self.names.id(&label);
        let own: Vec<Name> = (0..free.len()).map(|k| self.names.id(&format!("free name {k} "))).collect();
        self.grow();
        self.link(n, a);
        let body = if free.is_empty() { a.clone() } else { Ast::With(a.clone().into(), free.iter().zip(&own).map(|(&f, &o)| (f, Ast::Name(o))).collect()) };
        let all: Vec<Name> = params.iter().chain(&own).copied().collect();
        self.defs[n as usize].error = None;
        self.put(n, Some(all.clone()), Ok(body), usize::MAX);
        self.fits(n, &all, own.len(), true)
    }
    /// Is there any kind of arguments a function can be called with? `more`: so many at the end are numbers in any case; `copy`: it was only made to be asked
    fn fits(&mut self, n: Name, all: &[Name], more: usize, copy: bool) -> Result<Ty, Error> {
        let params = &all[..all.len() - more];
        let numbers = vec![Ty::Num; all.len()];
        let first = self.instance(n, all, &numbers, &[]).map(|i| i.1);
        if copy { self.forget(n) }
        let own = crate::graph::no_use(&self.shown_name(n), &numbers);
        if first.as_ref().map_or_else(|e| e.text.starts_with(crate::graph::OTHER_KIND) || !copy && e.text == own, |_| true) || params.is_empty() {
            return first;
        }
        // a function can be meant for other kinds: it is wrong if it fits none of them
        const KINDS: [Ty; 13] = [Ty::Point, Ty::Nums, Ty::Points, Ty::Color, Ty::Polygon, Ty::Colors, Ty::Polygons, Ty::Thing(Thing::Matrix), Ty::Thing(Thing::Angle), Ty::Thing(Thing::Spread), Ty::Action, Ty::Thing(Thing::Space), Ty::Things(Thing::Space)];
        let mut errors = vec![first.unwrap_err()];
        let k = params.len();
        let mut tries: Vec<Vec<Ty>> = KINDS.iter().map(|&t| vec![t; k]).collect();
        if k > 1 && k <= 6 {
            // each with numbers and points and lists of them
            let few = [Ty::Num, Ty::Point, Ty::Nums, Ty::Points];
            let most = if k <= 4 { 4usize.pow(k as u32) } else { 256 };
            tries.extend((1..most).map(|mut c| (0..k).map(|_| { let t = few[c % 4]; c /= 4; t }).collect()));
            tries.extend((0..k).flat_map(|i| KINDS[3..].iter().map(move |&t| (0..k).map(|j| if i == j { t } else { Ty::Num }).collect())));
        }
        for t in tries {
            let kinds: Vec<Ty> = t.into_iter().chain(vec![Ty::Num; more]).collect();
            let done = self.instance(n, all, &kinds, &[]).map(|i| i.1);
            if copy { self.forget(n) }
            match done {
                Ok(_) => return Ok(Ty::Empty), // of a kind only a call decides
                Err(e) if e.text.starts_with(crate::graph::OTHER_KIND) => return Ok(Ty::Empty),
                Err(e) => errors.push(e),
            }
        }
        // the mistake that is there whatever it is called with
        let count = |e: &Error| errors.iter().filter(|o| o.text == e.text).count();
        let most = errors.iter().map(count).max().unwrap();
        Err(errors.iter().find(|e| count(e) == most).unwrap().clone())
    }

    /// The value Desmos knows for an item, shown below its formula: of an expression, a definition, y=2, 2=2 (true, 1, or false, 0), and
    /// of a function whose value never changes. None if it hangs on something, or if the item says a mistake.
    pub fn value_shown(&mut self, i: usize) -> Option<(Ty, Val)> {
        if self.items[i].curve.as_ref().is_some_and(|c| c.polar_area) {
            return None; // r>2 is an area even where r=1
        }
        let latex = self.items[i].json["latex"].as_str()?.to_string();
        let label = format!("value of item {} ", self.items[i].id);
        let n = match self.names.find(&label) {
            Some(n) => n,
            None => {
                let start = if self.names.head(&latex).is_some() { None } else { split_start(&latex).filter(|s| self.is_start(s)) };
                if start.as_ref().is_some_and(|s| !self.defined.contains(&self.names.find(&s.0).unwrap())) {
                    return None;
                }
                let (name, params, body) = match self.names.head(&latex) {
                    _ if start.is_some() => (None, None, start.unwrap().2.to_string()),
                    Some((n, p, b)) => (Some(n), p, b.to_string()),
                    None => (None, None, ["r(\\theta)=", "r\\left(\\theta\\right)="].iter().find_map(|h| latex.strip_prefix(h)).unwrap_or(&latex).to_string()),
                };
                self.writing = format!("id{}", self.items[i].id);
                let own = self.items[i].def.filter(|&d| name.is_some() && params.is_none() && self.defs[d as usize].item == i && self.defs[d as usize].ast.as_deref().is_some_and(|a| !matches!(a, Ast::Compare(..))));
                if let Some(d) = own {
                    d // a definition is worked out under its own name
                } else {
                    let mut ast = if name.is_none() { self.read_row(&body) } else { self.read_body(name.as_deref().unwrap_or(""), &body) };
                    self.grow();
                    // a function has a value if its parameters don't matter
                    if let (Some(p), Ok(a)) = (&params, &ast) {
                        let p: Vec<Name> = p.iter().map(|p| self.names.id(p)).collect();
                        self.grow();
                        let mut used = false;
                        names_in_order(a, &mut vec![], &mut |n| used |= p.contains(&n));
                        if used || self.by_params && self.function_draws(i, &p) {
                            // f(x)=random() and h(x)=f(x): it only hands them on to functions that don't look at them
                            let zero = |p: &Name| (*p, Ast::Num(crate::num::ZERO));
                            let plain = Ast::With(a.clone().into(), p.iter().map(zero).collect());
                            if self.takes(i, &p) {
                                return None;
                            }
                            if used {
                                ast = Ok(plain);
                            }
                        }
                    }
                    let [x, y, r] = ["x", "y", "r"].map(|n| self.names.id(n));
                    self.grow();
                    if name.is_none() {
                        ast = ast.map(|a| match a {
                            Ast::Compare(mut s, how) if how[..] == [Cmp::Eq] && matches!(s[0], Ast::Name(n) if (n == x || n == y || n == r) && !self.free_names(&s[1], &[]).contains(&n)) => s.pop().unwrap(),
                            a => a,
                        });
                    }
                    ast = ast.map(|a| if let Ast::Compare(..) = a { Ast::When(vec![(a, None)], None) } else { a });
                    let n = self.names.id(&label);
                    self.grow();
                    if let Ok(a) = &ast {
                        self.link(n, a);
                    }
                    self.put(n, None, ast, usize::MAX);
                    n
                }
            }
        };
        if self.defs[n as usize].params.is_some() {
            return None;
        }
        let ast = self.defs[n as usize].ast.clone();
        let truth = matches!(ast.as_deref(), Some(Ast::When(c, None)) if c.len() == 1 && c[0].1.is_none()) && !latex.trim_start().trim_start_matches("\\left").starts_with("\\{");
        if let Some(a) = ast.filter(|a| !self.free_names(a, &[]).is_empty() && !self.passes_by(n)) {
            if let Ast::When(cases, None) = &*a {
                if let [(Ast::Compare(sides, how), None)] = &cases[..] {
                    if how.len() > 1 && how.iter().all(|h| *h == Cmp::Eq) && self.never(sides) {
                        return Some((Ty::Cond, Val::Num(crate::num::NAN)));
                    }
                }
            }
            // nothing in it matters
            let free = self.free_names(&a, &[]);
            let ty = self.kind_with(&label, &a, &[], &free).ok()?;
            let folded = self.folded(&a);
            if let Some(a) = &folded {
                if self.kind_with(&label, a, &[], &free).is_ok_and(|t| t == Ty::Empty) {
                    return Some((ty, Val::Nums(Default::default())));
                }
            }
            if let Some(a) = folded.filter(|a| self.free_names(a, &[]).is_empty()) {
                let (code, ty) = crate::code::compile_function(self, &a, &[], 0).ok()?;
                let before = self.begin_reading();
                let v = self.run_with(&code, &[]);
                self.end_reading(before, &mut vec![]);
                return Some((ty, v));
            }
            if ty == Ty::Empty {
                return Some((ty, Val::Nums(Default::default())));
            }
            return self.unmoved(&label, &a, &free);
        }
        self.fresh(n);
        let d = &self.defs[n as usize];
        if d.error.is_some() || d.failed.is_some() || matches!(d.val, Val::None) {
            return None;
        }
        let ty = match d.ty { Ty::Num if truth => Ty::Cond, Ty::Nums if truth => Ty::Conds, t => t };
        Some((ty, d.val.clone()))
    }

    /// What item `i` says. Cheap when nothing changed since it was last asked.
    pub fn says(&mut self, i: usize) -> Says {
        self.try_fits();
        self.said.resize(self.items.len(), None);
        let mut said = match &self.said[i] {
            Some((at, said)) if *at == self.kinds_changed() => said.clone(),
            _ => {
                let said = self.says_now(i);
                self.said[i] = Some((self.kinds_changed(), said.clone()));
                said
            }
        };
        // a mistake that only the values show
        if said.error.is_none() && self.items[i].kind == crate::graph::Kind::Plot {
            said.error = self.plot_error(i);
        } else if said.error.is_none() {
            if let Some(d) = self.items[i].def.filter(|&d| self.defs[d as usize].params.is_none() && self.defs[d as usize].ast.is_some() && self.defs[d as usize].ty != Ty::Action) {
                self.fresh(d);
                said.error = self.defs[d as usize].failed.as_ref().map(|f| f.to_string());
            }
            said.error = said.error.or_else(|| self.wrong_ends(i));
        }
        said
    }
    /// what is wrong with the ends of a slider or of a curve
    fn wrong_ends(&mut self, i: usize) -> Option<String> {
        use crate::curves::Shape;
        let id = self.items[i].id.clone();
        let sliding = self.items[i].def.is_some_and(|d| matches!(self.defs[d as usize].ast.as_deref(), Some(Ast::Slider(_) | Ast::Num(_) | Ast::Neg(_)))) && self.items[i].json["slider"].is_object();
        let mut ends = [None; 2];
        if let Some(e) = self.items[i].def.and_then(|d| { self.ready(d); self.defs[d as usize].error.as_ref() }).filter(|e| e.text.starts_with(crate::graph::ON_ITSELF)) {
            return Some(e.text.clone());
        }
        if sliding {
            let s = self.items[i].json["slider"].clone();
            for (k, (key, wanted)) in [("min", s["hardMin"] == true), ("max", s["hardMax"] == true), ("step", true)].into_iter().enumerate() {
                let Some(l) = s[key].as_str().filter(|l| wanted && !l.trim().is_empty()) else { continue };
                let label = format!("item {id} slider {key} ");
                let d = match self.names.find(&label) {
                    Some(d) => d,
                    None => {
                        let id = &self.items[i].id;
                        self.writing = format!("id{id}::{}{id}", ["lm", "lM", "ls"][k]);
                        let d = self.add_formula(label.trim_end(), l, usize::MAX);
                        if let Some(a) = self.defs[d as usize].ast.clone() {
                            self.link(d, &a);
                        }
                        d
                    }
                };
                let Some(v) = self.finite(d) else { return Some(format!("Invalid slider {key}. Try using any number.")) };
                if k < 2 {
                    ends[k] = Some(v);
                }
            }
        } else if self.items[i].curve.as_ref().is_some_and(|c| matches!(c.shape, Shape::Polar | Shape::Path)) {
            // ("domain" is what it was called once; Desmos doesn't look at it)
            let now = ["parametricDomain", "polarDomain"].iter().any(|d| self.items[i].json[d].is_object());
            for (k, (part, key)) in [("from", "min"), ("to", "max")].into_iter().filter(|_| now).enumerate() {
                let Some(d) = self.items[i].parts.iter().find(|p| p.0 == part).map(|p| p.1) else { continue };
                let Some(v) = self.finite(d) else { return Some(format!("Invalid domain {key}. Try using any number.")) };
                ends[k] = Some(v);
            }
        }
        let what = if sliding { "slider" } else { "domain" };
        matches!(ends, [Some(a), Some(b)] if a > b).then(|| format!("Invalid {what} limits. Min should be less than max."))
    }
    fn finite(&mut self, d: u32) -> Option<f64> {
        self.ready(d);
        self.fresh(d);
        let d = &self.defs[d as usize];
        match d.val { Val::Num(n) if d.error.is_none() && d.failed.is_none() && d.ty == Ty::Num => Some(n.v()).filter(|v| v.is_finite()), _ => None }
    }
    fn says_now(&mut self, i: usize) -> Says {
        let e = &self.items[i].json;
        if e["type"] != "expression" {
            return Says::default();
        }
        let latex = e["latex"].as_str().unwrap_or("").to_string();
        if latex.trim().is_empty() {
            return Says::default();
        }
        if self.space.is_some() {
            let word = latex.split('{').nth(1).filter(|_| latex.trim_start().starts_with("\\operatorname{")).and_then(|w| w.split('}').next()).unwrap_or("");
            if matches!(word, "histogram" | "dotplot" | "boxplot" | "stats") && latex.trim_end().ends_with(')') {
                return Says { error: Some(format!("This calculator does not support the '{word}' function.")), ..Says::default() };
            }
        }
        if let Some(v) = self.space.as_ref().and_then(|s| s.verdicts.get(&i)).filter(|v| v.sure).cloned() {
            let error = self.solid_parts(i).into_iter().flatten().find_map(|n| { let p = self.defs[n as usize].params.clone().unwrap(); self.instance(n, &p, &vec![Ty::Num; p.len()], &[]).err() });
            let offers = v.missing.iter().map(|&n| self.names.list[n as usize].clone()).filter(|n| !n.starts_with('\\') || n.contains('_') || crate::parse::is_letter(n) || OFFERED.contains(&&n[1..])).collect();
            return Says { error: v.error.or(error.map(|e| e.text)), offers, ..Says::default() };
        }
        if let Some(start) = split_start(&latex).filter(|_| self.names.head(&latex).is_none()) {
            if self.is_start(&start) {
                return Says { error: self.judge_start(&start), ..Says::default() };
            }
            if start.1.iter().any(|a| a.contains('=')) && !self.defined.contains(&self.names.find(&start.0).unwrap_or(u32::MAX)) {
                return Says { error: Some("Sorry, I don't understand the way that '=' is used here.".into()), ..Says::default() };
            }
        }
        if self.items[i].kind == crate::graph::Kind::Regression {
            let d = self.items[i].def.unwrap();
            return Says { error: self.kind_of(d).err().map(|e| e.text), ..Says::default() };
        }
        let label = format!("item {}", self.items[i].id);
        if let Some(parts) = self.solid_parts(i) {
            let error = parts.into_iter().find_map(|n| { let p = self.defs[n as usize].params.clone().unwrap(); self.instance(n, &p, &vec![Ty::Num; p.len()], &[]).err() });
            return Says { error: error.map(|e| e.text), ..Says::default() };
        }
        if crate::parse::split_curve(&latex).is_some_and(|c| c.1.len() > 1) {
            return Says::default();
        }
        if self.names.complex {
            if let Some((_, Some(_), _)) = split_define(&latex).filter(|_| self.names.head(&latex).is_none()) {
                return Says { error: Some("You can't use 'i' as a parameter of this function because 'i' is already defined.".into()), ..Says::default() };
            }
        }
        let head = self.names.head(&latex);
        let [x, y, r, turn, t] = ["x", "y", "r", "\\theta", "t"].map(|n| self.names.id(n));
        self.grow();
        // y(x)=2+q is judged like f(x)=2+q
        let head = head.or_else(|| crate::parse::split_curve(&latex).map(|(n, p, b)| (n, Some(p), b)));
        if split_define(&latex).is_some_and(|h| h.0 == "\\theta" && h.1.is_none() && !h.2.trim().is_empty()) {
            return Says { error: Some("Sorry, you can't graph \u{3b8} as a function of anything yet.".into()), ..Says::default() };
        }
        let head = head.filter(|(n, p, b)| p.is_some() || !self.names.find(n).is_some_and(|m| self.is_equation(m, n, b)));
        if let Some((n, _, b)) = self.names.head(&latex).filter(|h| head.is_none() && h.1.is_none()) {
            let m = self.names.id(&n);
            self.grow();
            let own = self.read(b).is_ok_and(|a| crate::graph::reads_or_sets(&a, m));
            if own && !self.twice.contains(&m) {
                let polar = m == r;
                return Says { error: Some(if polar { "Polar equations must be linear in r." } else { "We only support implicit equations of x and y." }.into()), offers: if polar { vec![self.shown_name(r)] } else { vec![] }, ..Says::default() };
            }
        }
        let no = |text: String| Says { error: Some(text), ..Says::default() };
        let (name, params, body) = match head {
            Some((n, p, b)) => (Some(self.names.id(&n)), p.map(|p| p.iter().map(|p| self.names.id(p)).collect::<Vec<Name>>()), b),
            None => (None, None, &latex[..]),
        };
        self.grow();
        if let (None, Some(open)) = (name, latex.find('(')) {
            // x(x)=2
            let head = latex[..open].trim_end_matches("\\left").trim();
            if matches!(head, "x" | "y") && latex[open + 1..].trim_start().starts_with(head) && latex.contains('=') {
                return no(format!("Cannot use function name '{head}' as a function parameter."));
            }
        }
        if name.is_some() && body.trim().is_empty() {
            return no("You need something on both sides of the '=' symbol.".into());
        }
        let ast = match if let Some(n) = name { let n = self.names.list[n as usize].clone(); self.read_body(&n, body) } else { self.read_row(body) } {
            Ok(a) => a,
            Err(e) => return no(e.text),
        };
        self.grow();
        // (2)^T: nothing to turn around, so T is a name
        let ast = match ast {
            Ast::Transposed(a, t) if !self.free_names(&a, &[]).is_empty() || self.kind_with(&label, &a, &[], &[]).is_ok_and(|k| !matches!(k.element(), Ty::Empty | Ty::Thing(Thing::Matrix))) => Ast::Op(crate::parse::Op::Pow, a, Ast::Name(t).into()),
            a => a,
        };
        let bound = params.clone().unwrap_or_default();
        let mut all = self.free_names(&ast, &bound);
        let mut ast = ast;
        if !all.is_empty() {
            if let Some(a) = self.folded(&ast) {
                // what is folded away has to fit together all the same
                let around = params.clone().unwrap_or_default();
                let names: Vec<Name> = all.iter().copied().filter(|n| !around.contains(n)).collect();
                if let Some(Err(e)) = (!matches!(ast, Ast::Compare(..) | Ast::Along(..) | Ast::Regress(..) | Ast::Foreign(..))).then(|| self.kind_with(&label, &ast, &around, &names)) {
                    return Says { error: Some(text_of(&e).text), ..Says::default() };
                }
                all = self.free_names(&a, &bound);
                // a name typed alone offers nothing, one that is left of a formula does
                ast = if let Ast::Name(_) = a { Ast::Op(crate::parse::Op::Add, a.into(), Ast::Num(crate::num::ZERO).into()) } else { a };
            }
        }
        let (through, all) = all.into_iter().partition(|n| bound.contains(n)); // H(x)=b with b=x+1
        let free = Free { all, through, x, y, r, turn, t };
        let params_there = params.is_some();
        let seed = if params_there { None } else { self.seed_hangs_on(&ast, &free.all) };
        let said = match seed {
            Some(n) => Err(Fault { text: format!("Random seed cannot depend on free variable '{}'.", self.shown_name(n)), offers: free.others(&[]) }),
            None => self.judge(&label, name, params, &ast, &free),
        };
        let said = match said {
            Err(e) if !params_there && (e.text.starts_with("Too many variables") || e.text.starts_with("Can't plot a list")) => Err(self.tried(&label, &ast, &free.all).map_or(e, Fault::from)),
            other => other,
        };
        let Err(error) = said else {
            // x beside a matrix is found out only when it is worked out
            let failed = if free.all.is_empty() || params_there { None } else { self.tried(&label, &ast, &free.all) };
            return Says { error: failed, ..Says::default() };
        };
        let mut offers = error.offers;
        if let Ast::Set(n, _) = ast {
            if self.is_free(n) && ![x, y, turn].contains(&n) {
                offers = vec![n];
            }
        }
        let offers = offers.into_iter().map(|n| self.names.list[n as usize].clone()).filter(|n| !n.starts_with('\\') || n.contains('_') || crate::parse::is_letter(n) || OFFERED.contains(&&n[1..])).collect();
        if params_there && error.text.starts_with("Variable '") && error.text.ends_with("' must be defined to be updated.") {
            let mut offers = vec![];
            ast.walk(&mut |a| if let Ast::Set(n, _) = a { if self.is_free(*n) { offers.push(self.names.list[*n as usize].clone()) } });
            return Says { offers, ..Says::default() }; // it says so when it is called
        }
        let start = name.filter(|_| error.text.ends_with("try adding a valid base case.")).map(|n| format!("{}\\left(1\\right)=", self.names.list[n as usize]));
        Says { error: Some(error.text), start, offers }
    }

    /// G(0)=1
    fn judge_start(&mut self, (f, args, body): &(String, Vec<&str>, &str)) -> Option<String> {
        let read = |g: &mut Graph, l: &str| { let a = g.read(l).map_err(|e| e.text); g.grow(); a };
        let args = args.iter().map(|a| read(self, a)).collect::<Result<Vec<Ast>, String>>();
        let (args, body) = match args.and_then(|a| Ok((a, read(self, body)?))) {
            Ok(both) => both,
            Err(e) => return Some(e),
        };
        let f = self.names.find(f).unwrap();
        if !self.defined.contains(&f) {
            return None;
        }
        let own: Vec<Name> = args.iter().filter_map(|a| if let Ast::Name(n) = a { Some(*n) } else { None }).collect();
        if args.len() > 1 && own.is_empty() {
            return Some("For a recursion with multiple parameters, try using piecewise syntax.".into());
        }
        if !args.iter().all(|a| crate::graph::is_plain(a) || matches!(a, Ast::Name(_))) {
            return Some("Base case arguments must be simple numbers. Try using piecewise syntax.".into());
        }
        let free = self.free_names(&body, &own);
        free.first().map(|&n| format!("This recursion's base case can't depend on variable '{}'.", self.shown_name(n)))
    }

    fn define(&self, names: &[Name]) -> Fault {
        if names.is_empty() {
            return "Too many variables, I don't know what to do with this.".into();
        }
        let shown: Vec<String> = names.iter().map(|&n| self.shown_name(n)).collect();
        Fault { text: format!("Too many variables. Try defining {}.", listed(&shown, "or")), offers: names.to_vec() }
    }

    /// the value of a formula that doesn't change with what is free in it: d/dx 2, length(x)
    fn unmoved(&mut self, label: &str, a: &Ast, free: &[Name]) -> Option<(Ty, Val)> {
        let mut could = false;
        a.walk(&mut |a| could |= matches!(a, Ast::Diff(..) | Ast::Fn(crate::parse::Fun::Length | crate::parse::Fun::Count, ..))
            || matches!(a, Ast::When(cases, _) if cases.iter().all(|c| self.free_names(&c.0, &[]).is_empty())));
        let mut slope = false;
        a.walk(&mut |a| slope |= matches!(a, Ast::Diff(..)));
        a.walk(&mut |a| if let (false, Ast::When(cases, _)) = (slope, a) { could &= cases.iter().all(|c| self.free_names(&c.0, &[]).is_empty()) });
        if !could {
            // f(x) with f(x)=random(), in a graph where every x gives the same number
            let mut called = vec![];
            a.walk(&mut |a| if let Ast::Call(f, args) = a { called.push((*f, args.len())) });
            could = !called.is_empty() && called.into_iter().all(|(f, n)| {
                let params = self.defs[f as usize].params.clone().filter(|p| p.len() == n);
                params.is_some_and(|p| self.instance(f, &p, &vec![Ty::Num; n], &[]).is_ok_and(|c| self.draws(c.0)))
            });
        }
        if !could {
            return None;
        }
        self.kind_with(label, a, &[], free).ok()?;
        let n = self.names.find(&format!("{label} checked "))?;
        let params = self.defs[n as usize].params.clone()?;
        let (code, ty) = self.instance(n, &params, &vec![Ty::Num; params.len()], &[]).ok()?;
        let code = self.codes[code as usize].clone();
        let before = self.begin_reading();
        let mut all = [0.8137, 2.7191, -1.3377].map(|k| self.run_with(&code, &(0..params.len()).map(|i| k + i as f64 * 0.31).collect::<Vec<_>>())).into_iter();
        self.end_reading(before, &mut vec![]);
        let first = all.next().unwrap();
        (first.is_defined() && all.all(|v| v == first)).then_some((ty, first))
    }
    /// a formula worked out with 1 for all that is free in it
    fn at_ones(&mut self, label: &str, a: &Ast, free: &[Name]) -> Option<Val> {
        self.kind_with(label, a, &[], free).ok()?;
        let n = self.names.find(&format!("{label} checked "))?;
        let params = self.defs[n as usize].params.clone()?;
        let (code, _) = self.instance(n, &params, &vec![Ty::Num; params.len()], &[]).ok()?;
        let code = self.codes[code as usize].clone();
        let before = self.begin_reading();
        let v = self.run_with(&code, &vec![1.0; params.len()]);
        self.end_reading(before, &mut vec![]);
        Some(v)
    }
    /// the mistake a formula makes when all that is free in it is 1
    fn tried(&mut self, label: &str, a: &Ast, free: &[Name]) -> Option<String> {
        let mut matrix = false;
        let mut look = |a: &Ast| a.walk(&mut |a| matrix |= matches!(a, Ast::Matrix(_)));
        look(a);
        for n in self.free_free(a) {
            if let Some(a) = self.defs[n as usize].ast.clone() {
                look(&a);
            }
        }
        if !matrix {
            return None;
        }
        let a = if let Ast::Compare(..) = a { Ast::When(vec![(a.clone(), None)], None) } else { a.clone() };
        self.kind_with(label, &a, &[], free).ok()?;
        let n = self.names.find(&format!("{label} checked "))?;
        let params = self.defs[n as usize].params.clone()?;
        let (code, _) = self.instance(n, &params, &vec![Ty::Num; params.len()], &[]).ok()?;
        let code = self.codes[code as usize].clone();
        let before = self.begin_reading();
        let failed = self.mistake_with(&code, &vec![1.0; params.len()]);
        self.end_reading(before, &mut vec![]);
        failed.map(|f| f.to_string())
    }
    /// every definition a formula hangs on
    fn free_free(&self, a: &Ast) -> Vec<Name> {
        let (mut seen, mut todo) = (HashSet::new(), vec![]);
        names_in_order(a, &mut vec![], &mut |n| todo.push(n));
        while let Some(n) = todo.pop() {
            if seen.insert(n) {
                if let Some(a) = self.defs.get(n as usize).and_then(|d| d.ast.clone()) {
                    names_in_order(&a, &mut vec![], &mut |n| todo.push(n));
                }
            }
        }
        seen.into_iter().collect()
    }

    /// Err: what Desmos says about the formula
    fn judge(&mut self, label: &str, name: Option<Name>, params: Option<Vec<Name>>, a: &Ast, f: &Free) -> Result<(), Fault> {
        let (x, y) = (f.x, f.y);
        if name.is_some() && matches!(a, Ast::Regress(..)) {
            return Err("Sorry, I don't understand the way that '~' is used here.".into());
        }
        if let (Some(h), Some(params)) = (name, &params) {
            let shown = self.shown_name(h);
            for (k, p) in params.iter().enumerate() {
                if *p == h {
                    return Err(format!("Cannot use function name '{shown}' as a function parameter.").into());
                }
                if self.shown_name(*p) == "e" {
                    return Err("You can't use 'e' as a parameter of this function because 'e' is already defined.".into());
                }
                if params[..k].contains(p) {
                    return Err(format!("Cannot use '{}' for multiple parameters of this function.", self.shown_name(*p)).into());
                }
            }
            let free: Vec<Name> = f.all.iter().chain(&f.through).copied().collect();
            let kind = if free.is_empty() && self.calls_itself(h) { self.fits(h, params, 0, false) } else { self.kind_with(label, a, params, &free) };
            if let Err(e) = kind {
                if e.text == crate::graph::no_use(&shown, &vec![Ty::Num; params.len()]) {
                    // only who calls it is told
                    return Ok(());
                }
                if e.text == crate::graph::NOT_YET {
                    return Err(self.endless_text(h).into());
                }
                return Err(text_of(&e));
            }
            if f.all.is_empty() {
                return Ok(());
            }
            if !f.has(x) && !f.has(y) && !f.has(f.turn) {
                return Err(self.define(&f.all));
            }
            let missing: Vec<String> = f.all.iter().map(|&n| self.shown_name(n)).collect();
            let all: Vec<String> = params.iter().chain(&f.all).map(|&n| self.shown_name(n)).collect();
            return Err(Fault { text: format!("Try including {} as {} by defining the function as '{shown}({})'.", listed(&missing, "and"), if missing.len() == 1 { "an argument" } else { "arguments" }, all.join(",")), offers: f.others(&[]) });
        }
        match a {
            Ast::Compare(sides, how) if how[..] == [Cmp::Eq] && matches!(sides[1], Ast::Set(..)) => {
                let Ast::Set(n, _) = sides[1] else { unreachable!() };
                return match self.can_be_written(n) { Err(e) => Err(Fault { text: e.text, offers: if self.is_free(n) { vec![n] } else { vec![] } }), Ok(()) => Ok(()) };
            }
            Ast::Compare(..) if name.is_some() && f.all.is_empty() => {
                let truth = Ast::When(vec![(a.clone(), None)], None);
                return self.kind_with(label, &truth, &[], &[]).map(|_| ()).map_err(|e| text_of(&e));
            }
            // y=2, y=(1,2): the value is given to y
            Ast::Compare(sides, how) if name.is_none() && how[..] == [Cmp::Eq] && f.all.len() == 1 && matches!(sides[0], Ast::Name(n) if (n == x || n == y || n == f.r) && f.has(n)) && self.free_names(&sides[1], &[]).is_empty() => {
                let ty = self.kind_with(label, &sides[1], &[], &[]).map_err(|e| text_of(&e))?;
                return if matches!(ty, Ty::Color | Ty::Colors) && f.all[0] != f.r { Err(format!("Cannot assign a color to '{}'.", self.shown_name(f.all[0])).into()) } else { Ok(()) };
            }
            Ast::Compare(sides, how) if name.is_none() => return self.judge_equation(label, a, sides, how, f),
            Ast::Along(body, v) => {
                let inner = Free { all: f.all.clone(), through: vec![], ..*f };
                let mut names = inner.all.clone();
                names.push(v.0);
                let ty = self.kind_with(label, body, &[], &names).map_err(|e| text_of(&e))?;
                if ty.element() != Ty::Point {
                    return Err(format!("You can't use 'for' to parameterize {}.", ty.text()).into());
                }
                return if inner.all.is_empty() { Ok(()) } else { Err(self.define(&inner.others(&[]))) };
            }
            Ast::Regress(..) if name.is_none() => return Ok(()), // fit.rs
            Ast::Foreign(plot, args) if name.is_none() => {
                let kinds = args.iter().map(|x| self.kind_with(label, x, &[], &f.all)).collect::<Result<Vec<Ty>, Error>>().map_err(|e| text_of(&e))?;
                if crate::complain::stands_alone(plot, &kinds) {
                    return Ok(());
                }
            }
            _ => {}
        }
        let ty = self.kind_with(label, a, &[], &f.all).map_err(|e| text_of(&e))?;
        if name.is_none() && written_in_space(a) && !self.names.space {
            return Err(NO_SPACE.into());
        }
        let lengths = f.all.iter().copied().find(|&n| self.length_hangs_on(a, n));
        if name.is_none() && lengths.is_none() && matches!(ty, Ty::Num | Ty::Nums) && self.unmoved(label, a, &f.all).is_some() || f.all.is_empty() {
            return Ok(());
        }
        match ty {
            Ty::Empty if lengths.is_none() => Ok(()),
            Ty::Empty | Ty::Num | Ty::Nums => {
                if let Some(n) = lengths.filter(|_| ty != Ty::Num) {
                    if f.all.len() == 1 {
                        return Err(Fault { text: format!("Can't plot a list whose length depends on free variable '{}'.", self.shown_name(n)), offers: f.others(&[]) });
                    }
                }
                match f.all[..] {
                    [_] if name.is_some() => Ok(()),
                    [n] if n == x => Ok(()),
                    [n] => Err(Fault { text: format!("Try adding '{}' to the beginning of this equation.", if n == y { "x=" } else if n == f.turn { "r=" } else { "y=" }), offers: if matches!(a, Ast::Name(_)) { vec![] } else { f.others(&[]) } }),
                    _ if f.only(&[x, y]) => if name.is_some() { Ok(()) } else { Err("Try adding an equals sign to turn this into an equation.".into()) },
                    _ => Err(self.define(&f.others(&[]))),
                }
            }
            // nothing is drawn, nothing is wrong
            Ty::Thing(Thing::Tone) | Ty::Things(Thing::Tone) => Err(self.define(&f.others(&[]))),
            Ty::Thing(Thing::Matrix) | Ty::Things(Thing::Matrix) => match self.at_ones(label, a, &f.all) {
                Some(Val::Thing(d)) if matches!(&*d, crate::value::Data::Matrix { cells, .. } if cells.len() == 1) => Ok(()), // counts as a number
                _ => Err(self.define(&f.others(&[]))),
            },
            Ty::Thing(Thing::Complex) | Ty::Things(Thing::Complex) => match f.all[..] {
                [n] if n == x || n == f.t || name.is_some() => Ok(()),
                [n] if n == y || n == f.turn => Err(format!("Try adding '{}' to the beginning of this equation.", if n == y { "x=" } else { "r=" }).into()),
                _ if name.is_some() => Ok(()),
                _ if f.only(&[x, y]) => Err("Try adding an equals sign to turn this into an equation.".into()),
                _ => Err(self.define(&f.others(&[]))),
            },
            Ty::Thing(Thing::Space) | Ty::Things(Thing::Space) if name.is_none() && !self.names.space => Err(NO_SPACE.into()),
            Ty::Thing(_) | Ty::Things(_) => Ok(()),
            Ty::Point | Ty::Points if f.only(&[f.t]) => Ok(()),
            Ty::Point | Ty::Points if name.is_some() => Ok(()),
            Ty::Point | Ty::Points => Err(self.define(&f.others(&[f.t]))),
            _ => Err(self.define(&f.others(&[]))),
        }
    }

    /// x=1=2: false, whatever x is
    fn never(&mut self, sides: &[Ast]) -> bool {
        (1..sides.len()).any(|k| {
            let pair = &sides[k - 1..=k];
            if !pair.iter().all(|s| self.free_names(s, &[]).is_empty()) {
                return false;
            }
            let test = Ast::When(vec![(Ast::Compare(pair.to_vec(), vec![Cmp::Eq]), None)], None);
            let Ok((code, Ty::Num)) = crate::code::compile_function(self, &test, &[], 0) else { return false };
            let before = self.begin_reading();
            let v = self.run_with(&code, &[]);
            self.end_reading(before, &mut vec![]);
            v.num().v().is_nan()
        })
    }
    fn judge_equation(&mut self, label: &str, a: &Ast, sides: &[Ast], how: &[Cmp], f: &Free) -> Result<(), Fault> {
        let (x, y, r, turn) = (f.x, f.y, f.r, f.turn);
        const IMPLICIT: &str = "We only support implicit equations of x and y.";
        const UNEQUAL: &str = "We only plot inequalities of x and y, or r and \u{3b8}.";
        let equal = how.iter().filter(|h| **h == Cmp::Eq).count();
        if equal > 0 && equal < how.len() {
            return Err("Cannot mix inequalities and equations in a chain of comparisons.".into());
        }
        let up = |h: &Cmp| matches!(h, Cmp::Lt | Cmp::Le);
        if equal == 0 && how.iter().any(|h| up(h) != up(&how[0])) {
            return Err("Double inequalities must both go the same way, e.g. 1 < y < 2.".into());
        }
        // y=(x,1) is let through, though nothing is drawn
        if let ([one, other], [Cmp::Eq]) = (sides, how) {
            if matches!(one, Ast::Name(n) if (*n == x || *n == y) && self.is_free(*n)) && self.kind_with(label, other, &[], &f.all).is_ok_and(|t| t.element() == Ty::Point) {
                return Ok(());
            }
        }
        // as a condition: kinds that can't be compared are found there
        let tested = Ast::When(vec![(a.clone(), None)], None);
        self.kind_with(label, &tested, &[], &f.all).map_err(|e| text_of(&e))?;
        if how.len() == 2 && equal == 0 && f.all.is_empty() && sides.iter().any(|s| matches!(s, Ast::Name(_))) {
            return Err("We only plot double inequalities of x and y.".into());
        }
        if f.all.is_empty() {
            return Ok(());
        }
        if how.len() > 1 && equal > 0 {
            if self.never(sides) {
                return Ok(());
            }
            return Err("This calculator cannot plot chained equations.".into());
        }
        if how.len() > 2 {
            return Err("This calculator cannot plot chains of more than 2 inequalities.".into());
        }
        let is = |s: &Ast, n: Name| matches!(s, Ast::Name(m) if *m == n);
        let hangs = |g: &Graph, s: &Ast| g.free_names(s, &[]);
        if how.len() == 2 {
            if !f.has(x) && !f.has(y) && sides.iter().all(|s| matches!(s, Ast::Name(_))) && f.all.len() > 1 {
                return Err("We only plot double inequalities of x and y.".into());
            }
            if !f.has(x) && !f.has(y) && hangs(self, &sides[1]).is_empty() {
                return Err(self.define(&f.others(&[])));
            }
            if !f.has(x) && !f.has(y) {
                return Err(Fault { text: "We only plot double inequalities of x and y.".into(), offers: f.others(&[]) });
            }
            if !f.only(&[x, y]) {
                return Err(self.define(&f.others(&[])));
            }
            let solved = [x, y].iter().any(|&n| is(&sides[1], n) && !hangs(self, &sides[0]).contains(&n) && !hangs(self, &sides[2]).contains(&n));
            return if solved { Ok(()) } else { Err("We only support solved double inequalities. Try deleting one side of the inequality.".into()) };
        }
        let (left, right) = (&sides[0], &sides[1]);
        let (in_left, in_right) = (hangs(self, left), hangs(self, right));
        if equal == 0 {
            if f.only(&[x, y]) || f.only(&[r, turn]) && f.has(r) {
                return Ok(());
            }
            if f.has(x) && f.has(y) || f.all.len() > 2 {
                let but = [r];
                return Err(self.define(&f.others(if f.has(turn) { &but } else { &[] })));
            }
            return Err(Fault { text: UNEQUAL.into(), offers: f.others(&[]) });
        }
        if is(left, turn) && !in_right.contains(&turn) || is(right, turn) && !in_left.contains(&turn) && is(left, r) == false && f.all.len() == 1 {
            return Err("Sorry, you can't graph \u{3b8} as a function of anything yet.".into());
        }
        // solved for a name that stands alone on a side
        for (one, other) in [(left, &in_right), (right, &in_left)] {
            let Ast::Name(n) = one else { continue };
            if !f.has(*n) || other.contains(n) || !matches!(self.names.list[*n as usize].as_str(), "x" | "y" | "r") && one as *const Ast != left as *const Ast {
                continue;
            }
            let rest = Free { all: other.clone(), through: vec![], ..*f };
            if rest.all.len() <= 1 {
                return Ok(());
            }
            if *n == r || *n == x || *n == y {
                return Err(self.define(&rest.others(&[])));
            }
        }
        if f.only(&[x, y]) {
            return Ok(());
        }
        if f.has(r) && f.only(&[r, turn]) {
            return if degree(left, r).zip(degree(right, r)).is_some_and(|(a, b)| a <= 1 && b <= 1 && (a == 0 || b == 0)) { Ok(()) } else { Err(Fault { text: "Polar equations must be linear in r.".into(), offers: if f.has(turn) { vec![] } else { vec![r] } }) };
        }
        if (f.has(x) || f.has(y)) && !f.only(&[x, y, r, turn]) {
            return Err(self.define(&f.others(&[])));
        }
        Err(IMPLICIT.into())
    }

    /// is n in the bounds of a range?
    pub fn length_hangs_on(&self, a: &Ast, n: Name) -> bool {
        let mut found = false;
        let hangs = |b: &Ast| self.free_names(b, &[]).contains(&n);
        a.walk(&mut |a| match a {
            Ast::Fn(crate::parse::Fun::Unique, args, _) => found = found || args.iter().any(|b| hangs(b)),
            Ast::Fn(crate::parse::Fun::Random | crate::parse::Fun::Repeat, args, _) => found = found || args.last().is_some_and(|b| hangs(b)),
            Ast::Range(from, to) => found = found || from.iter().chain(to).any(|b| hangs(b)),
            Ast::At(_, i) => found = found || matches!(&i[..], [c @ (Ast::Compare(..) | Ast::Logic(..))] if hangs(c)),
            Ast::Call(f, args) if args.iter().any(|b| hangs(b)) => {
                // the function makes a list as long as its argument says
                if let (Some(body), Some(params)) = (&self.defs[*f as usize].ast, &self.defs[*f as usize].params) {
                    let moved: Vec<Name> = params.iter().zip(args).filter(|(_, b)| hangs(b)).map(|p| *p.0).collect();
                    body.walk(&mut |a| if let Ast::Range(from, to) = a {
                        found = found || from.iter().chain(to).any(|b| { let mut used = false; names_in_order(b, &mut vec![], &mut |m| used |= moved.contains(&m)); used });
                    });
                }
            }
            _ => {}
        });
        found
    }
}

/// how often n is multiplied with itself; None if it is in anything but sums and products
fn degree(a: &Ast, n: Name) -> Option<u32> {
    use crate::parse::Op;
    let mut there = false;
    a.walk(&mut |a| there |= matches!(a, Ast::Name(m) if *m == n));
    if !there {
        return Some(0);
    }
    match a {
        Ast::Name(_) => Some(1),
        Ast::Neg(a) => degree(a, n),
        Ast::Op(Op::Add | Op::Sub, a, b) => Some(degree(a, n)?.max(degree(b, n)?)),
        Ast::Op(Op::Mul | Op::Cross | Op::Beside, a, b) => Some(degree(a, n)? + degree(b, n)?),
        Ast::Op(Op::Div, a, b) if degree(b, n) == Some(0) => degree(a, n),
        Ast::Op(Op::Pow, a, b) => match **b {
            Ast::Num(k) if k.v() >= 0.0 && k.v().fract() == 0.0 => Some(degree(a, n)? * k.v() as u32),
            _ => None,
        },
        _ => None,
    }
}

const NO_SPACE: &str = "This calculator cannot plot a 3d point.";
/// (1,2,3), or a list of such, with nothing but numbers in it: a row of its own would have to draw that
fn written_in_space(a: &Ast) -> bool {
    let number = |a: &Ast| matches!(a, Ast::Num(n) if n.v().is_finite() && ![std::f64::consts::E, std::f64::consts::PI].contains(&n.v())) || matches!(a, Ast::Neg(a) if matches!(**a, Ast::Num(_)));
    match a {
        Ast::Group(xs) => xs.len() == 3 && xs.iter().all(number),
        Ast::List(xs) => !xs.is_empty() && xs.iter().all(|x| matches!(x, Ast::Group(_)) && written_in_space(x)),
        _ => false,
    }
}
