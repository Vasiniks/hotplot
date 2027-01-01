//! The source of a project -> its graph.
//!
//! source -> checks (check.rs) -> the graph with its kept names and places (memory.json: ids, places, how a formula was
//! spelled) -> the places of the source, and the names of the source if project.json says so.
use crate::bytes::sha1_hex;
use crate::check::{both_ways, check, is_free, overwritten, rings, slow};
use crate::declaration::{Decl, Field, Kind};
use crate::formula::{self, normal, read};
use crate::functions::of_geometry;
use crate::fragile::is_fragile;
use crate::graphs::{CONSTRUCTION, FORMULAS, Kinds, MOVES, Params, Product, Trees, What, is_truthy, items, items_mut, labels, letters, product, spots, text_of, tint};
use crate::groups::joined;
use crate::json::{Object, equal};
use crate::load::load;
use crate::names::{Locals, desmos};
use crate::parts::Parts;
use crate::project::{Memory, NOTEBOOK, NamesOf, Project};
use crate::python::close_matches;
use crate::rename::rename;
use crate::room;
use crate::short::expand_all;
use crate::signs::{OBJECT, for_desmos, write_greek};
use crate::steps::{Cannot, Defs, late, merged, nested};
use crate::syntax::{self, Mistake, RANGES, show, write_one};
use crate::texts::{from_braces, in_braces, in_note};
use crate::tree::{self, Names, Node, Str, Tree, bound_in, curve_of, each, names_in, num};
use Node::*;
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};

const LOOPS: [&str; 4] = ["LOOP_FORWARD_REVERSE", "LOOP_FORWARD", "PLAY_ONCE", "PLAY_INDEFINITELY"];

/// why there is no graph
#[derive(Clone, Debug)]
pub struct Refused(pub String);

impl From<Mistake> for Refused {
    fn from(m: Mistake) -> Self {
        Refused(m.to_string())
    }
}

type Result<T> = std::result::Result<T, Refused>;

/// what Desmos calls an option
pub fn field_of(option: &str) -> &str {
    match option {
        "color" => "colorLatex",
        "hideFromStudents" => "secret",
        "showInFront" => "inFrontOfEverything",
        x => x,
    }
}

/// a mistake in a part is one mistake, however often the part is used
pub fn once(messages: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let short = |m: &str| {
        let used = m.strip_suffix(')').and_then(|s| s.rsplit_once(" (used in ")).filter(|(_, places)| !places.contains(['(', ')']));
        used.map_or(m, |(message, _)| message).to_string()
    };
    messages.into_iter().filter(|m| seen.insert(short(m))).collect()
}

/// "color,label": the fields of an item in their old order
fn order_of(was: Option<&Object>) -> Vec<&str> {
    was.map_or("", |was| text_of(was, "order")).split(',').collect()
}

fn same_keys(order: &[&str], e: &Object) -> bool {
    let order: HashSet<&&str> = order.iter().collect();
    order.len() == e.len() && order.iter().all(|key| e.contains_key(**key))
}

/// the item with these fields first
fn with_order(mut e: Object, first: &[&str]) -> Object {
    let mut out: Object = first.iter().filter_map(|key| e.shift_remove(*key).map(|v| (key.to_string(), v))).collect();
    out.extend(e);
    out
}

/// does a graph calculate with complex numbers? Then i is their unit everywhere
pub fn is_complex(state: &Object) -> bool {
    is_truthy(state.get("graph").and_then(|graph| graph.get("complex")))
}

/// Declarations -> items of the graph, with the names and ids memory.json has for them
pub struct Builder {
    pub memory: Memory,
    pub complex: bool,
    pub product: Option<Product>,
    /// letters that mean something in this product only, like z in space
    letters: Vec<&'static str>,
    /// the definitions, when there is a construction: what its objects are decides about their colors
    tints: Option<(Trees, Params)>,
    /// {what a declaration is known by: its item in memory.json}
    pub was: HashMap<Str, Object>,
    /// {source name: graph name}
    pub names: IndexMap<Str, Str>,
    /// the same for the names inside of declarations
    locals: NamesOf,
    /// how many drawings, notes ... of the same title there are so far
    pub count: HashMap<Str, usize>,
    ids: HashMap<Str, Str>,
    given_ids: HashSet<Str>,
    local: Locals,
    /// the functions of the graph
    fns: Names,
    /// the ids of the folders of memory.json
    old_folders: HashSet<Str>,
}

/// the objects of a construction are \token{1}, \token{2} ... for Desmos: the number they had, or the one their name ends with (point12), or the first that is free
fn number_objects(decls: &[Decl], names: &mut IndexMap<Str, Str>) {
    let defined = |d: &Decl| if d.is_named() { vec![d.name().clone()] } else { d.defines.clone() };
    let objects: Vec<Str> = decls.iter().filter(|d| d.object).flat_map(defined).collect();
    let is_one = |g: &str| g.starts_with(OBJECT);
    for (n, g) in names.iter_mut().filter(|(n, g)| is_one(g) && !objects.contains(n)) {
        *g = desmos(n); // it was one, and stands outside now
    }
    let numbered = |k: &str| Str::from(format!("{OBJECT}_{{{k}}}"));
    let (old, new): (Vec<Str>, Vec<Str>) = objects.into_iter().partition(|n| is_one(&names[n]));
    let mut taken: HashSet<Str> = old.iter().map(|n| names[n].clone()).collect();
    let mut later = vec![];
    for n in new {
        let digits = n[n.trim_end_matches(|c: char| c.is_ascii_digit()).len()..].trim_start_matches('0');
        let own = numbered(digits);
        if digits.is_empty() || !taken.insert(own.clone()) { later.push(n) } else { drop(names.insert(n, own)) }
    }
    let mut k = 1;
    for n in later {
        while !taken.insert(numbered(&k.to_string())) {
            k += 1;
        }
        names.insert(n, numbered(&k.to_string()));
    }
}

impl Builder {
    pub fn space(&self) -> bool {
        self.product == Some(Product::Space)
    }

    pub fn letters(&self) -> &[&'static str] {
        &self.letters
    }

    /// a letter that means something by itself in this graph
    pub fn is_free(&self, n: &str) -> bool {
        is_free(n) || self.complex && n == "i" || self.letters.contains(&n)
    }

    fn know_objects(&mut self, decls: &[Decl]) {
        if decls.iter().any(|d| d.object) {
            let own = || decls.iter().filter(|d| d.is(Kind::Define));
            let trees = own().filter_map(|d| Some((d.name().clone(), d.body.clone()?))).collect();
            self.tints = Some((trees, own().filter(|d| d.has_params()).map(|d| (d.name().clone(), d.params().to_vec())).collect()));
        }
    }

    /// rest: what graph.json says
    pub fn new(decls: &[Decl], memory: Memory, rest: &Object) -> Self {
        let complex = is_complex(rest);
        let key_of = |x: &Object| x.get("key").and_then(Value::as_str).map(Str::from);
        let mut names = IndexMap::new();
        for d in decls {
            for n in if d.is_named() { std::slice::from_ref(d.name()) } else { &d.defines } {
                names.insert(n.clone(), memory.names.get(n).cloned().unwrap_or_else(|| desmos(n)));
            }
        }
        number_objects(decls, &mut names);
        let taken = names.values().chain(memory.locals.values().flat_map(|own| own.values())).cloned().chain(complex.then(|| "i".into())).collect();
        let is_folder = |x: &&Object| key_of(x).is_some_and(|key| key.starts_with("folder:"));
        Builder {
            was: memory.items.iter().filter_map(|x| Some((key_of(x)?, x.clone()))).collect(),
            fns: decls.iter().filter(|d| d.has_params()).filter_map(|d| names.get(d.name()).cloned()).collect(),
            old_folders: memory.items.iter().filter(is_folder).map(|x| text_of(x, "id").into()).collect(),
            local: Locals::new(taken),
            locals: NamesOf::new(),
            count: HashMap::new(),
            ids: HashMap::new(),
            given_ids: HashSet::new(),
            letters: letters(rest, |n| decls.iter().any(|d| d.is_named() && &**d.name() == n)),
            product: product(rest),
            tints: None,
            names,
            memory,
            complex,
        }
    }

    /// what memory.json knows a declaration by
    pub fn key(&mut self, d: &Decl) -> Str {
        if d.is_named() {
            return d.name().clone();
        }
        if d.is_construction() {
            return format!("folder:{CONSTRUCTION}").into();
        }
        let name = d.name.as_ref().map(|name| name.to_string()).unwrap_or_else(|| {
            // a note, a drawing without a title: by what it says
            let says = if d.is(Kind::Note) { d.text.to_string() } else { d.body.as_ref().map_or("None".into(), tree::repr) };
            format!("#{}", &sha1_hex(&says)[..12])
        });
        let base: Str = format!("{}:{name}", d.kind.word()).into();
        let count = self.count.entry(base.clone()).or_insert(0);
        *count += 1;
        if *count == 1 { base } else { format!("{base}:{count}").into() }
    }

    pub fn id(&mut self, key: &Str) -> Str {
        if let Some(was) = self.was.get(key) {
            return text_of(was, "id").into();
        }
        if let Some(id) = self.ids.get(key) {
            return id.clone();
        }
        if let Some(own) = [CONSTRUCTION, NOTEBOOK].into_iter().find(|own| key.strip_prefix("folder:") == Some(own)) {
            return own.into();
        }
        let words: Vec<&str> = key.split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).collect();
        let base = format!("src-{}", words.join("-"));
        let (mut id, mut k) = (Str::from(&*base), 2);
        while !self.given_ids.insert(id.clone()) {
            id = format!("{base}-{k}").into();
            k += 1;
        }
        self.ids.insert(key.clone(), id.clone());
        id
    }

    /// the graph name of a source name inside one declaration
    fn name_in(&mut self, key: &Str, n: &Str) -> Str {
        let mine = self.memory.locals.get(key).and_then(|own| own.get(n)).cloned();
        if mine.is_none() {
            if let Some(name) = self.names.get(n) {
                return name.clone();
            }
            if self.is_free(n) {
                return n.clone();
            }
        }
        let new = mine.unwrap_or_else(|| self.local.give((key.clone(), n.clone()), n));
        self.locals.entry(key.clone()).or_default().insert(n.clone(), new.clone());
        new
    }

    /// a formula of a declaration, in the graph's names
    fn formula(&mut self, key: &Str, x: &Tree) -> String {
        formula::show(&tree::rename(x, &mut |n| self.name_in(key, n)))
    }

    /// $name and $[name] of a note
    fn words(&self, text: &str) -> String {
        in_note(text, &mut |all, n| {
            let n = self.names.get(n)?;
            Some(if all.starts_with("$[") { n.to_string() } else { n.replace(['{', '}'], "") })
        })
    }

    /// ${name} of a label
    fn label(&self, text: &str) -> String {
        in_braces(text, true, &mut |n| self.names.get(&*n.replace('_', "")).map(|n| format!("${{{}}}", write_greek(n).replace(['{', '}'], ""))))
    }

    /// json from the source: ${name} in its formulas
    fn inside(&mut self, key: &Str, mut fields: Object) -> Object {
        spots(&mut fields, &mut |_, s| *s = from_braces(&in_braces(s, false, &mut |n| Some(self.name_in(key, &n.into()).to_string()))));
        fields
    }

    fn inside_one(&mut self, key: &Str, field: &str, v: Value) -> Value {
        self.inside(key, Object::from_iter([(field.to_string(), v)])).remove(field).unwrap_or_default()
    }

    fn item(&mut self, project: &Project, d: &Decl, key: &Str) -> Result<Object> {
        let was = self.was.get(key).cloned();
        let was_there = |field: &str| was.as_ref().and_then(|w| w.get(field));
        let refuse = |message: String| Err(Refused(format!("{}: {message}", d.at)));
        let mut fields = d.fields.clone();
        let mut e = Object::new();
        let put = |e: &mut Object, field: &str, v: Value| _ = e.insert(field.into(), v);
        put(&mut e, "id", (&*self.id(key)).into());
        match d.kind {
            Kind::Folder if d.is_construction() => e.extend([("type", Value::from("folder")), ("title", (&**d.name()).into()), ("secret", true.into())].map(|(k, v)| (k.to_string(), v))),
            Kind::Folder => {
                put(&mut e, "type", "folder".into());
                put(&mut e, "title", (&**d.name()).into());
                if fields.get("open").is_none_or(Field::is_no) {
                    put(&mut e, "collapsed", true.into());
                } else if let Some(v) = was_there("collapsed") {
                    put(&mut e, "collapsed", v.clone());
                }
                fields.shift_remove("open");
                let old = order_of(was.as_ref());
                fields.retain(|x, v| !v.is_no() || old.contains(&field_of(x))); // `no` is what Desmos does anyway
            }
            Kind::Note => {
                put(&mut e, "type", "text".into());
                put(&mut e, "text", self.words(&d.text).into());
            }
            Kind::Raw => e.extend(self.inside(key, d.json.clone())),
            Kind::Image => {
                put(&mut e, "type", "image".into());
                let name = was_there("name").filter(|v| is_truthy(Some(v))).cloned();
                put(&mut e, "name", name.unwrap_or_else(|| self.label(d.name()).into()));
                put(&mut e, "image_url", picture(project, fields.shift_remove("picture"), d)?.into());
                if let Some(x) = ["center", "width", "height"].into_iter().find(|x| !fields.contains_key(*x)) {
                    return refuse(format!("image \"{}\" has no {x}", d.name()));
                }
                let inert = match fields.shift_remove("inert") {
                    None => (!fields.contains_key("click")).then_some(Value::Bool(true)),
                    Some(Field::Json(Value::Null)) => None,
                    Some(Field::Json(v)) if [true, false].iter().any(|yes| equal(&v, &(*yes).into())) => Some(v),
                    Some(_) => return refuse("inert is yes or no".into()),
                };
                let was_said = was_there("order").and_then(Value::as_str).is_some_and(|order| order.split(',').any(|x| x == "disableGraphInteractions"));
                if let Some(v) = inert.filter(|v| is_truthy(Some(v)) || was_said) {
                    put(&mut e, "disableGraphInteractions", v);
                }
            }
            _ => {
                let mut latex = if d.is_named() { self.names[d.name()].to_string() } else { String::new() };
                if let Some(params) = &d.params {
                    let params: Vec<Str> = params.iter().map(|p| self.name_in(key, p)).collect();
                    latex += &format!("\\left({}\\right)", params.join(","));
                }
                if !latex.is_empty() {
                    latex.push('=');
                }
                latex += &d.body.as_ref().map_or(String::new(), |x| self.formula(key, x));
                put(&mut e, "type", "expression".into());
                put(&mut e, "latex", latex.into());
                if !d.slider.is_empty() {
                    put(&mut e, "slider", self.slider(key, &d.slider));
                }
                // a drawing, too: Desmos keeps what a row was before y = x was typed over it
                let mut s = was_there("slider").and_then(Value::as_object).cloned().unwrap_or_default();
                let mut is_said = was_there("slider").is_some();
                s.extend(e.get("slider").and_then(Value::as_object).cloned().unwrap_or_default());
                for (word, field) in MOVES {
                    let Some(v) = fields.shift_remove(word) else { continue };
                    is_said = true;
                    s.extend(self.moving(key, word, &v).map_err(|why| Refused(format!("{}: {why}", d.at)))?.map(|v| (field.to_string(), v)));
                }
                if is_said {
                    put(&mut e, "slider", s.into());
                }
                let hidden = was_there("hidden");
                if d.is_named() && !d.shown && hidden.is_none() || is_truthy(hidden) {
                    put(&mut e, "hidden", true.into());
                }
                if fields.contains_key("label") && !fields.contains_key("showLabel") {
                    put(&mut e, "showLabel", true.into());
                }
            }
        }
        if let Some(click) = fields.shift_remove("click") {
            let Field::Tree(click) = click else { return refuse("click: needs something to do".into()) };
            let is_point = matches!(d.kind, Kind::Define | Kind::Draw) && matches!(d.body.as_deref(), Some(Group(_)));
            if is_point && !fields.contains_key("dragMode") && was_there("order").is_none() {
                put(&mut e, "dragMode", "NONE".into()); // Desmos lets a point written as (a, b) be dragged, and then ignores its click
            }
            put(&mut e, "clickableInfo", json!({"enabled": true, "latex": self.formula(key, &click)}));
        }
        if let Some(Field::Text(says)) = fields.get("clickDescription") {
            let says = says.to_string();
            fields.shift_remove("clickDescription");
            let clickable = e.entry("clickableInfo").or_insert_with(|| json!({"enabled": true}));
            clickable["description"] = says.into();
        }
        for (x, into) in [("clickOptions", "clickableInfo"), ("sliderOptions", "slider")] {
            let Some(more) = fields.shift_remove(x) else { continue };
            let Field::Json(more @ Value::Object(_)) = more else { return refuse(format!("{x} needs what Desmos has there, like `{x}: json \"{{...}}\"`")) };
            let mut all = e.get(into).and_then(Value::as_object).cloned().unwrap_or_default();
            all.extend(self.inside_one(key, into, more).as_object().cloned().unwrap_or_default());
            all.retain(|_, v| !v.is_null());
            put(&mut e, into, all.into());
        }
        for (x, v) in fields {
            let field = field_of(&x);
            match v {
                Field::Text(s) => put(&mut e, &x, if &*x == "label" { self.label(&s).into() } else { (&*s).into() }),
                Field::Json(v) => {
                    let v = self.inside_one(key, field, v);
                    put(&mut e, field, v);
                }
                Field::Tree(v) if RANGES.contains(&&*x) && matches!(&*v, List(ends) if ends.len() == 2) => {
                    let List(ends) = &*v else { unreachable!("it is a list") };
                    let ends = json!({"min": self.formula(key, &ends[0]), "max": self.formula(key, &ends[1])});
                    put(&mut e, field, ends);
                }
                Field::Tree(v) if FORMULAS.contains(&field) => put(&mut e, field, self.formula(key, &v).into()),
                Field::Tree(_) => return refuse(format!("Desmos has no formula for '{field}' (put the value in quotes, or yes / no)")),
            }
        }
        for (x, v) in was_there("also").and_then(Value::as_object).into_iter().flatten() {
            e.entry(x.clone()).or_insert_with(|| v.clone());
        }
        let colored = e.contains_key("color") || e.contains_key("colorLatex");
        if d.object && d.is(Kind::Define) && !colored && (was.is_none() || order_of(was.as_ref()).contains(&"color")) {
            put(&mut e, "color", self.tint(d.name()).into());
        }
        for (x, old) in self.memory.spelling.get(key).into_iter().flatten() {
            // its old spelling, while it says the same
            let (inside, field) = x.split_once('.').filter(|(_, b)| !b.is_empty()).map_or((None, &**x), |(a, b)| (Some(a), b));
            let at = match inside {
                Some(inside) => e.get_mut(inside).and_then(Value::as_object_mut),
                None => Some(&mut e),
            };
            if let Some(Value::String(now)) = at.and_then(|at| at.get_mut(field))
                && self.is_same(old, now, field)
            {
                *now = old.to_string();
            }
        }
        let order = order_of(was.as_ref());
        let usual = ["type", "id", "folderId", "title", "color", "latex", "name", "text", "image_url"];
        Ok(if same_keys(&order, &e) { with_order(e, &order) } else { with_order(e, &usual) })
    }

    /// the color of an object that says nothing about it
    fn tint(&self, name: &Str) -> &'static str {
        self.tints.as_ref().map_or("", |(trees, params)| tint(name, trees, params))
    }

    /// how a slider moves, as Desmos has it; None: as it is in the beginning
    fn moving(&mut self, key: &Str, word: &str, v: &Field) -> std::result::Result<Option<Value>, String> {
        Ok(match (word, v) {
            ("playing", v) if v.is_yes() => Some(true.into()),
            ("reversed", v) if v.is_yes() => Some((-1).into()),
            ("playing" | "reversed", v) if v.is_no() => None,
            ("playing" | "reversed", _) => return Err(format!("{word} is yes or no")),
            ("loopMode", Field::Text(mode)) if LOOPS.contains(&&**mode) => Some((&**mode).into()),
            ("loopMode", _) => return Err(format!("loopMode is one of {}, in quotes", LOOPS.join(", "))),
            (_, Field::Tree(v)) => {
                let text = self.formula(key, v);
                let is_number = text.starts_with(|c: char| c.is_ascii_digit() || c == '.') && text.ends_with(|c: char| c.is_ascii_digit()) && text.parse::<f64>().is_ok();
                let whole = text.parse::<u64>().ok().filter(|_| is_number).map(Value::from);
                let number = whole.or_else(|| text.parse::<f64>().ok().filter(|_| is_number).map(Value::from));
                Some(number.unwrap_or_else(|| text.into()))
            }
            _ => return Err("period is a number: so many milliseconds from one end to the other".into()),
        })
    }

    fn slider(&mut self, key: &Str, given: &[Tree]) -> Value {
        let is_endless = |v: &Tree| matches!(&**v, Word("infinity")) || matches!(&**v, Neg(a) if matches!(**a, Word("infinity")));
        let mut s = Object::new();
        for ((x, hard), v) in [("min", "hardMin"), ("max", "hardMax"), ("step", "")].into_iter().zip(given).filter(|(_, v)| !is_endless(v)) {
            if !hard.is_empty() {
                s.insert(hard.into(), true.into());
            }
            s.insert(x.into(), self.formula(key, v).into());
        }
        with_order(s, &["hardMin", "hardMax"]).into()
    }

    /// does an old formula (or label) say the same as the new one?
    fn is_same(&self, old: &str, new: &str, field: &str) -> bool {
        match field {
            "label" => labels(old, &mut |n, braces| braces.then(|| format!("${{{}}}", n.replace(['{', '}'], "")))) == new,
            "latex" => normal(old, &self.fns) == new,
            _ => formula::show(&read(old, &self.fns)) == new,
        }
    }

    /// the graph with kept names in its old order, and the ids in the order of the source with each one's folder id.
    /// state: what graph.json says
    pub fn build(&mut self, project: &Project, decls: &mut [Decl], ticker: Option<&Decl>, mut state: Object) -> Result<(Object, Order)> {
        let (mut made, mut order): (HashMap<Str, Object>, Order) = (HashMap::new(), vec![]);
        let (mut after, mut before): (HashMap<Option<Str>, Vec<Str>>, Option<Str>) = (HashMap::new(), None);
        self.count.clear();
        self.ids.clear();
        self.given_ids.clear();
        self.know_objects(decls);
        for at in 0..decls.len() {
            let key = self.key(&decls[at]);
            let e = self.item(project, &decls[at], &key)?;
            decls[at].id = text_of(&e, "id").into();
            order.push((decls[at].id.clone(), decls[at].home.map(|home| decls[home].id.clone())));
            made.insert(key.clone(), e);
            if self.was.contains_key(&key) {
                before = Some(key);
            } else {
                after.entry(before.clone()).or_default().push(key);
            }
        }
        let home: HashMap<Str, Option<Str>> = order.iter().cloned().collect();
        let put = |key: &Str, into: Option<&str>, out: &mut Vec<Object>| {
            let mut e = made[key].clone();
            let (is_folder, was) = (text_of(&e, "type") == "folder", self.was.get(key));
            if is_folder && was.is_none() {
                return; // it comes with the places of the source
            }
            if let Some(into) = into.filter(|into| !into.is_empty() && !is_folder) {
                e.insert("folderId".into(), into.into());
            }
            let order = order_of(was);
            out.push(if same_keys(&order, &e) { with_order(e, &order) } else { with_order(e, &["type", "id", "folderId"]) });
        };
        let mut out: Vec<Object> = vec![];
        for key in after.remove(&None).unwrap_or_default() {
            let into = home.get(text_of(&made[&key], "id")).cloned().flatten();
            put(&key, into.as_deref(), &mut out);
        }
        for x in &self.memory.items {
            if let Some(Value::Object(raw)) = x.get("raw") {
                if text_of(raw, "id") != CONSTRUCTION || !made.contains_key(&*format!("folder:{CONSTRUCTION}")) {
                    out.push(raw.clone()); // an empty construction stands in no source
                }
                continue;
            }
            let key = Str::from(text_of(x, "key"));
            let into = x.get("in").and_then(Value::as_str);
            let is_folder = x.contains_key("title");
            if made.contains_key(&key) {
                put(&key, into, &mut out);
            } else if is_folder {
                // a folder the source has other folders for
                let mut x = x.clone();
                x.insert("type".into(), "folder".into());
                out.push(order_of(Some(&x)).into_iter().filter_map(|k| Some((k.to_string(), x.get(k)?.clone()))).collect());
            }
            let into = if is_folder || key.starts_with("folder:") { Some(text_of(x, "id")) } else { into };
            after.remove(&Some(key)).unwrap_or_default().iter().for_each(|k| put(k, into, &mut out));
        }
        let there: HashSet<String> = out.iter().filter(|e| text_of(e, "type") == "folder").map(|e| text_of(e, "id").into()).collect();
        for e in &mut out {
            let folder = text_of(e, "folderId");
            if !folder.is_empty() && !there.contains(folder) && home.contains_key(folder) {
                e.shift_remove("folderId"); // in a new folder
            }
        }
        let old = state.shift_remove("ticker");
        let ticker = self.ticker(ticker, old.as_ref())?;
        let mut expressions = Object::from_iter([("list".to_string(), out.into_iter().map(Value::Object).collect())]);
        if !ticker.is_empty() {
            expressions.insert("ticker".into(), ticker.into());
        }
        state.insert("expressions".into(), for_desmos(expressions.into(), ""));
        Ok((state, order))
    }

    /// rest: what graph.json says of it
    fn ticker(&mut self, d: Option<&Decl>, rest: Option<&Value>) -> Result<Object> {
        let given = rest.and_then(Value::as_object).cloned().unwrap_or_default();
        let Some(d) = d else { return Ok(given) };
        let key: Str = "ticker".into();
        let every = match d.fields.get("minStep") {
            None => num("0"),
            Some(Field::Tree(x)) => x.clone(),
            Some(_) => return Err(Refused(d.told("minStep: is a number of milliseconds"))),
        };
        let mut out = Object::new();
        for (field, x) in d.body.iter().map(|x| ("handlerLatex", x)).chain([("minStepLatex", &every)]) {
            let new = self.formula(&key, x);
            let spelled = self.memory.spelling.get(&key);
            if field == "minStepLatex" && new == "0" && spelled.is_some_and(|s| !s.contains_key(field)) {
                continue; // Desmos leaves it out, too
            }
            let old = spelled.and_then(|old| old.get(field));
            let old = old.filter(|old| formula::show(&read(if old.is_empty() { "0" } else { old }, &self.fns)) == new).map(|old| old.to_string());
            out.insert(field.into(), old.unwrap_or(new).into());
        }
        if rest.is_none() {
            out.extend([("playing".to_string(), true.into()), ("open".to_string(), true.into())]);
        }
        out.extend(given);
        Ok(out)
    }

    /// what every declaration is known by, with its id
    fn all_ids(&mut self, decls: &[Decl]) -> Vec<(Str, Str)> {
        let known = self.memory.items.iter().filter(|x| x.contains_key("key"));
        let mut out: Vec<(Str, Str)> = known.map(|x| (text_of(x, "key").into(), text_of(x, "id").into())).collect();
        self.count.clear();
        for d in decls {
            let key = self.key(d);
            if !self.was.contains_key(&key) {
                let id = self.id(&key);
                out.push((key, id));
            }
        }
        out
    }
}

/// the address of a picture, or the picture itself if it is a file of the project
fn picture(project: &Project, given: Option<Field>, d: &Decl) -> Result<String> {
    let refuse = |message: String| Err(Refused(format!("{}: {message}", d.at)));
    let Some(Field::Text(pic)) = given else { return refuse(format!("image \"{}\" has no picture: \"...\"", d.name())) };
    if pic.contains(':') {
        return Ok(pic.to_string());
    }
    let web = &project.set.web_pictures;
    match project.picture(&pic) {
        Some(picture) => Ok(picture),
        None if pic.starts_with("pictures/") || web.is_empty() => refuse(format!("no such file: {pic}")),
        None => Ok(format!("{web}{pic}")),
    }
}

/// [(id, the id of its folder)]
pub type Order = Vec<(Str, Option<Str>)>;

/// A program that has no mistakes
pub struct Compiled {
    pub b: Builder,
    /// every declaration but the ticker
    pub decls: Vec<Decl>,
    pub parts: Parts,
    pub slow: Vec<String>,
    pub notes: Vec<String>,
    /// the hidden functions of Desmos it calls
    pub hidden: Vec<String>,
    /// the graph with its kept names, in its old order
    state: Object,
    order: Order,
}

/// work that walks into formulas; a formula that is too long for that is told in words
pub fn roomy<T>(work: impl FnOnce() -> Result<T>) -> Result<T> {
    room::used_up();
    let done = work();
    if room::used_up() { Err(Refused(room::TOO_DEEP.into())) } else { done }
}

/// so many steps inside each other, and no formula of Desmos's is longer
const DEEP: usize = 1500;

pub fn compile(project: &Project) -> Result<Compiled> {
    compile_with(project, project.memory()?)
}

pub fn compile_with(project: &Project, memory: Memory) -> Result<Compiled> {
    if let Some(setting) = project.set.python {
        return Err(Refused(format!("{}: \"{setting}\" works only with `python -m hotplot`", project.place("project.json"))));
    }
    roomy(|| compiled(project, memory))
}

fn compiled(project: &Project, memory: Memory) -> Result<Compiled> {
    let source = load(project)?;
    let (many, mut every) = (source.decls.len(), source.decls);
    every.extend(source.ticker); // the last one, if there is one
    let is_long = |d: &&Decl| d.formulas().into_iter().any(|x| tree::deeper_than(x, DEEP));
    let long: Vec<String> = every.iter().filter(is_long).map(|d| d.told("this formula is too long: give its parts names of their own, or use sum")).collect();
    if !long.is_empty() {
        return Err(Refused(long.join("\n")));
    }
    let mut b = Builder::new(&every[..many], memory, &source.rest);
    let mut bad: Vec<String> = expand_all(&mut every).into_iter().map(|(at, m)| every[at].told(&m)).collect();
    let both = if bad.is_empty() { both_ways(&every) } else { vec![] };
    bad.extend(check(&mut every, &mut b, project.set.source_names));
    if bad.is_empty() {
        bad = without_nested(&mut every);
    }
    if !bad.is_empty() {
        let bad = once(bad);
        let end = if bad.len() == 1 { "" } else { "s" };
        return Err(Refused(format!("{}\n{} mistake{end}", bad.join("\n"), bad.len())));
    }
    let slow = slow(&every);
    let mut notes = overwritten(&every);
    notes.extend(unseen(&every[..many], &b.names));
    notes.extend(lost(&every[..many], b.space()));
    notes.extend(once(matrices(&every[..many]).into_iter().filter(|(_, refused)| !refused).map(|(said, _)| said)));
    notes.extend(geometry(&every[..many], b.product));
    notes.extend(called_curves(&every[..many]));
    notes.extend(written_twice(&every, both));
    notes.extend(source.parts.notes());
    let hidden = hidden_used(&every);
    let ticker = every.split_off(many).pop();
    let (state, order) = b.build(project, &mut every, ticker.as_ref(), source.rest)?;
    let out = Compiled { b, decls: every, parts: source.parts, slow, notes, hidden, state, order };
    let wrong = out.wrong_types();
    if wrong.is_empty() {
        return Ok(out);
    }
    let odd = once(matrices(&out.decls).into_iter().filter(|(_, refused)| *refused).map(|(said, _)| said));
    Err(Refused(if odd.is_empty() { wrong } else { odd }.join("\n"))) // A[1] of a matrix: its type isn't what is wrong
}

/// Desmos refuses a `with` inside another one: steps.rs
fn without_nested(every: &mut [Decl]) -> Vec<String> {
    let with_value = every.iter().filter(|d| d.is(Kind::Define));
    let mut defs: Defs = with_value.filter_map(|d| Some((d.name().clone(), (d.body.clone()?, d.has_params())))).collect();
    let rings = rings_of(every);
    let mut bad = vec![];
    for d in every {
        let own: Names = rings.iter().filter(|ring| d.is(Kind::Define) && ring.contains(d.name())).flatten().cloned().collect();
        let mut work = || {
            if let Some(x) = d.body.as_mut().filter(|_| !own.is_empty()) {
                *x = late(x, &own)?;
            }
            for x in d.formulas_mut().into_iter().filter(|x| nested(x)) {
                *x = merged(x, &defs)?;
            }
            Ok(())
        };
        if let Err(Cannot(message)) = work() {
            bad.push(d.told(&message));
        }
        if let (true, Some(x)) = (d.is(Kind::Define), &d.body) {
            defs.insert(d.name().clone(), (x.clone(), d.has_params()));
        }
    }
    bad
}

/// functions that call themselves, or each other
fn rings_of(every: &[Decl]) -> Vec<Vec<Str>> {
    let fns: IndexMap<&Str, &Decl> = every.iter().filter(|d| d.is(Kind::Define) && d.has_params()).map(|d| (d.name(), d)).collect();
    let reads = |d: &Decl| {
        let names = d.body.iter().flat_map(names_in);
        names.filter(|n| fns.contains_key(n) && !d.params().contains(n)).collect::<BTreeSet<Str>>()
    };
    rings(&fns.iter().map(|(n, d)| ((*n).clone(), reads(d))).collect())
}

fn hidden_used(every: &[Decl]) -> Vec<String> {
    let mut found = BTreeSet::new();
    for x in every.iter().flat_map(Decl::formulas) {
        each(x, |y| {
            if let Builtin(f, ..) = &**y
                && is_fragile(f)
            {
                found.insert(f.to_string());
            }
        });
    }
    found.into_iter().collect()
}

/// notes: a look for something that isn't shown, and the old way to say that it is
fn unseen(decls: &[Decl], names: &IndexMap<Str, Str>) -> Vec<String> {
    const LOOK: [&str; 6] = ["color", "pointSize", "lineWidth", "pointStyle", "lineStyle", "fill"];
    let mut out = vec![];
    for d in decls.iter().filter(|d| d.is(Kind::Define) && !d.shown && !d.fields.contains_key("label")) {
        let looks = LOOK.into_iter().filter(|k| d.fields.contains_key(*k));
        out.extend(looks.map(|k| format!("{}: {} has a {k}, but isn't shown: `show: yes` under it shows it", d.at, d.name())));
    }
    for d in decls.iter().filter(|d| matches!(d.kind, Kind::Define | Kind::Draw) && d.fields.contains_key("click")) {
        let is_dragged = d.fields.get("dragMode").is_some_and(|v| *v != Field::Text("NONE".into()));
        if is_dragged && matches!(d.body.as_deref(), Some(Group(_))) {
            out.push(format!("{}: Desmos ignores the click of a point that can be dragged: leave out dragMode", d.at));
        }
    }
    for d in decls {
        if d.fields.contains_key("click") && d.fields.contains_key("description") {
            out.push(format!("{}: a screen reader says the clickDescription of what can be clicked, not its description", d.at));
        }
        let Some(Field::Text(label)) = d.fields.get("label") else { continue };
        for n in label.split("${").skip(1).filter_map(|s| s.split_once('}')).map(|(n, _)| n).filter(|n| !n.contains('{')) {
            // m_up is a name as Desmos has it
            let (head, small) = n.split_once('_').unwrap_or((n, "1"));
            let is_letter = head.strip_prefix('\\').map_or(head.chars().count() == 1 && head.chars().all(|c| c.is_alphanumeric() || c == '_'), |w| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphabetic()));
            let is_theirs = is_letter && !small.is_empty() && small.chars().all(|c| c.is_ascii_alphanumeric());
            if !is_theirs && !names.contains_key(&*n.replace('_', "")) {
                out.push(format!("{}: ${{{n}}} in a label takes the name of a number: this is shown as it is written", d.at));
            }
        }
    }
    let old = decls.iter().find(|d| d.old);
    out.extend(old.map(|d| format!("{}: instead of `draw`, write `show: yes` under the name (Tidy up does it)", d.at)));
    out
}

/// notes: what compiles, but can't be meant. A formula with x or y in it is a curve and no value, and yes is no place in a list
pub fn lost(decls: &[Decl], space: bool) -> Vec<String> {
    let mut out = vec![];
    for d in decls {
        for n in &d.yes_places {
            let (who, list) = (n.as_deref().unwrap_or("a yes/no value"), n.as_deref().unwrap_or("..."));
            out.push(d.told(&format!("{who} stands in list[ ] as a place, 1 or 0. To pick those that are yes, write list[{list} == 1]")));
        }
    }
    out.extend(matrices(decls).into_iter().filter(|(_, refused)| *refused).map(|(said, _)| said));
    let r_is_known = decls.iter().any(|d| d.is(Kind::Define) && &**d.name() == "r");
    for d in decls.iter().filter(|d| d.is(Kind::Define) && !d.has_params()) {
        let Some(x) = d.body.as_ref().filter(|x| !matches!(***x, Latex(_))) else { continue };
        let read = names_in(x);
        let is_lost = |n: &&&str| read.iter().any(|m| **m == ***n) && !bound_in(x).iter().any(|(_, m)| **m == ***n) && !(**n == "r" && r_is_known);
        let own = d.own_name();
        match (if space { ["x", "y", "z"] } else { ["x", "y", "r"] }).iter().find(is_lost) {
            None => {}
            Some(&"r") => out.push(d.told(&format!("{own} has no value: nothing defines r"))),
            Some(n) => out.push(d.told(&format!(
                "{own} has no value of its own: with {n} in it, it is a curve. For a curve write y = ... without a name, for a function fcn {own}({n}) = ..."
            ))),
        }
    }
    once(out)
}

/// so many rows or columns a matrix can have in Desmos (API v1.13)
const MOST: usize = 32;
/// and so many Desmos's own handle gives it
const BY_HAND: usize = 9;

/// what is odd about the matrices: (that, does Desmos refuse it?)
fn matrices(decls: &[Decl]) -> Vec<(String, bool)> {
    let bodies = || decls.iter().filter(|d| d.is_named()).filter_map(|d| Some((d.name().clone(), d.body.clone()?)));
    let params = decls.iter().filter(|d| d.is_named() && d.has_params()).map(|d| (d.name().clone(), d.params().to_vec())).collect();
    let (mut kinds, mut out) = (Kinds::new(bodies().collect(), params, false), vec![]);
    for d in decls {
        let own = d.params().iter().cloned().collect();
        for x in d.formulas() {
            look_at_matrices(x, &own, &mut kinds, &mut |said, refused| out.push((d.told(said), refused)));
        }
    }
    out
}

/// own: names that are no definitions
fn look_at_matrices(x: &Tree, own: &Names, kinds: &mut Kinds, say: &mut dyn FnMut(&str, bool)) {
    let Some(_room) = room::enter() else { return };
    let is_matrix = |y: &Tree, kinds: &mut Kinds| kinds.kind(y, &[]) == What::Matrix && !names_in(y).iter().any(|n| own.contains(n));
    match &**x {
        Matrix(_) | Grid(_) => {
            let (a, b) = size_of(x, kinds);
            if a.max(b) > MOST {
                say(&format!("a matrix of {a} by {b}: Desmos takes no more than {MOST} rows or columns"), true);
            } else if a.max(b) > BY_HAND {
                say(&format!("a matrix of {a} by {b} works, and its cells can be edited in Desmos, but by hand nobody can make one of this size there: Desmos's own handle ends at {BY_HAND} by {BY_HAND}"), false);
            }
        }
        List(xs) if xs.len() > 1 && xs.iter().all(|y| matches!(**y, List(_))) => {
            say("Desmos has no lists of lists. A matrix has ; between its rows: [1, 2; 3, 4]", true);
        }
        At(a, xs) if !matches!(xs.first().map(|y| &**y), Some(Cell(..))) && is_matrix(a, kinds) && !kinds.unsure(a) && !kinds.many(a, &HashMap::new()) => {
            let s = show(a);
            let (who, of) = if s.chars().count() < 40 { (&s[..], &s[..]) } else { ("this", "matrix") };
            say(&format!("{who} is a matrix: one cell of it is {of}[row; column], a row [row;], a column [; column]"), true);
        }
        Builtin(f, xs, _) if &**f == "inverse" && matches!(&xs[..], [a] if is_matrix(a, kinds)) => {
            say("inverse is for turns and stretches (rotation, dilation). Of a matrix write A^(-1)", true);
        }
        _ => {}
    }
    let more: Names;
    let own = if let For(_, binds) | With(_, binds) = &**x {
        more = own.iter().chain(binds.iter().map(|(n, _)| n)).cloned().collect();
        &more
    } else {
        own
    };
    x.children().into_iter().for_each(|y| look_at_matrices(y, own, kinds, say));
}

/// the rows and columns of a matrix where they can be seen, else 0
fn size_of(x: &Tree, kinds: &mut Kinds) -> (usize, usize) {
    match &**x {
        Matrix(rows) if x.children().into_iter().all(|y| kinds.kind(y, &[]) == What::Number) => (rows.len(), rows.iter().map(Vec::len).max().unwrap_or(0)), // not of blocks
        Grid(a) => {
            let For(_, binds) = &**a else { return (0, 0) };
            let end = |v: &Tree| {
                let List(xs) = &**v else { return None };
                let [range] = &xs[..] else { return None };
                let Range(low, Some(high)) = &**range else { return None };
                let (Num(low), Num(high)) = (&**low, &**high) else { return None };
                high.parse().ok().filter(|_| &**low == "1" && high.bytes().all(|b| b.is_ascii_digit()))
            };
            let mut ends = binds.iter().map(|(_, v)| end(v).unwrap_or(0));
            (ends.next().unwrap_or(0), ends.next().unwrap_or(0))
        }
        _ => (0, 0),
    }
}

/// notes: y(3) beside a curve y(t) = 2 * t
fn called_curves(decls: &[Decl]) -> Vec<String> {
    let curve = |d: &&Decl| {
        let mut x = d.body.as_ref()?;
        while let For(a, _) | With(a, _) = &**x {
            x = a;
        }
        match &**x {
            Compare(first, _) if !curve_of(x).is_empty() => first.own_name().cloned(),
            _ => None,
        }
    };
    let those: Names = decls.iter().filter(|d| d.is(Kind::Draw)).filter_map(|d| curve(&d)).collect();
    let mut out = vec![];
    for d in decls.iter().filter(|_| !those.is_empty()) {
        for x in d.formulas() {
            let heads: Vec<*const Node> = {
                let mut heads = vec![];
                each(x, |y| if let Compare(first, _) = &**y && !curve_of(y).is_empty() { heads.push(Tree::as_ptr(first)) });
                heads
            };
            each(x, |y| {
                if let Call(n, ..) = &**y
                    && those.contains(n)
                    && !heads.contains(&Tree::as_ptr(y))
                {
                    let said = syntax::show(y);
                    out.push(d.told(&format!("{said} is {n} times what stands in the brackets: Desmos draws the curve {n}(...) = ..., but no formula can call it. Write a function (fcn height(t) = ...) and draw that")));
                }
            });
        }
    }
    once(out)
}

/// tried in Desmos 3D, which refuses them
#[rustfmt::skip]
const NOT_IN_SPACE: [&str; 24] = ["line", "ray", "circle", "arc", "polygon", "glider", "parallel", "perpendicular", "anglebisector", "angle", "directedangle", "angles",
    "directedangles", "supplement", "coterminal", "intersection", "strictintersection", "translate", "rotate", "dilate", "reflect", "histogram", "dotplot",
    "boxplot"];
const ONLY_IN_SPACE: [&str; 2] = ["sphere", "triangle"];

/// notes: functions of Desmos's geometry tool, which its graphing calculator refuses
fn geometry(decls: &[Decl], of: Option<Product>) -> Vec<String> {
    let those: Vec<&str> = match of {
        Some(Product::Space) => NOT_IN_SPACE.to_vec(),
        Some(Product::Geometry) => ONLY_IN_SPACE.to_vec(),
        None => of_geometry().into_iter().collect(),
    };
    let mut out = vec![];
    for d in decls {
        let mut found: Option<Str> = None;
        if let Some(x) = &d.body {
            each(x, |y| {
                if let Builtin(f, ..) = &**y
                    && found.is_none()
                    && those.contains(&&f[..])
                {
                    found = Some(f.clone());
                }
            });
        }
        let Some(f) = found else { continue };
        if of == Some(Product::Space) {
            let more = if &*f == "polygon" { ": write triangle(P, Q, R)" } else { "" };
            out.push(d.told(&format!("Desmos 3D has no {f}{more}")));
            continue;
        }
        let place = if ONLY_IN_SPACE.contains(&&*f) { "Desmos 3D" } else { "Desmos's geometry tool, the graphing calculator refuses it" };
        let instead = if of.is_some() { "" } else { match &*f {
            "circle" => ": write (x - 1)^2 + (y - 2)^2 = 9",
            "triangle" => ": write polygon(P, Q, R)",
            "segment" | "line" | "vector" => ": write \"side\": [P, Q] with `lines: yes` under it",
            _ => "",
        } };
        out.push(d.told(&format!("{f} works only in {place}{instead}")));
    }
    once(out)
}

/// notes: two `if`s after each other that write the same
fn written_twice(every: &[Decl], both: Vec<(usize, Str)>) -> Vec<String> {
    once(both.into_iter().map(|(at, n)| {
        let d = &every[at];
        let who = d.own.as_ref().or(d.name.as_ref()).map_or("this", |n| n);
        d.told(&format!(
            "{who} sets {n} in two `if`s after each other. If both hold at once, Desmos refuses the whole action and says nothing: `else if` makes sure that only one does"
        ))
    }))
}

/// a graph of a notebook without the names of the page
pub fn without_page(mut state: Object) -> Object {
    let is_page = |e: &Value| e["id"] == NOTEBOOK || e["folderId"] == NOTEBOOK;
    if items(&state).iter().any(|e| e["id"] == NOTEBOOK)
        && let Some(list) = state.get_mut("expressions").and_then(|e| e.get_mut("list")).and_then(Value::as_array_mut)
    {
        list.retain(|e| !is_page(e));
    }
    state
}

impl Compiled {
    /// the finished graph; old_names: with the names it had before (memory.json)
    pub fn graph(&mut self, project: &Project, old_names: bool) -> Result<Object> {
        if old_names {
            return Ok(without_page(self.state.clone()));
        }
        Ok(without_page(self.with_page(project)?))
    }
    /// ... and with the names of the notebook's page
    fn with_page(&mut self, project: &Project) -> Result<Object> {
        let state = self.in_source_order(project)?;
        if !project.set.source_names {
            return Ok(state);
        }
        let ids = self.b.all_ids(&self.decls);
        rename(&state, &self.b.names, &self.b.locals, &ids, project.set.formula_notes.as_deref())
    }

    /// The graph with the folders and places of the source. Items the source doesn't show (blank lines) stay in front of the
    /// item they stood in front of
    fn in_source_order(&mut self, project: &Project) -> Result<Object> {
        let placed: HashSet<&str> = self.order.iter().map(|(id, _)| &**id).collect();
        let (mut waiting, mut front): (Vec<&Object>, HashMap<&str, Vec<&Object>>) = (vec![], HashMap::new());
        let old: Vec<&Object> = items(&self.state).iter().filter_map(Value::as_object).collect();
        let by_id: HashMap<&str, &Object> = old.iter().map(|e| (text_of(e, "id"), *e)).collect();
        for e in old {
            let id = text_of(e, "id");
            if placed.contains(id) {
                front.insert(id, std::mem::take(&mut waiting));
            } else if text_of(e, "type") != "folder" || !self.b.old_folders.contains(id) {
                waiting.push(e);
            }
        }
        let b = &mut self.b;
        let mut texts: HashMap<Str, (&str, String)> = HashMap::new(); // notes and picture names with the names of the source
        let mut folders: HashMap<Str, Object> = HashMap::new();
        b.count.clear();
        for d in &self.decls {
            let key = b.key(d);
            let id = b.id(&key);
            if d.is(Kind::Folder) {
                folders.insert(id.clone(), b.item(project, d, &key)?);
            }
            let mut known = |n: &str| b.names.contains_key(n).then(|| n.to_string());
            if project.set.source_names && d.is(Kind::Note) {
                texts.insert(id, ("text", in_note(&d.text, &mut |_, n| known(n))));
            } else if project.set.source_names && d.is(Kind::Image) {
                texts.insert(id, ("name", in_braces(d.name(), false, &mut known)));
            }
        }
        let is_here = |id: &str| placed.contains(id) && folders.contains_key(id);
        let mut out: Vec<Value> = vec![];
        let mut put = |e: &Object, folder: Option<&str>| {
            let mut e = e.clone();
            match folder.filter(|folder| !folder.is_empty() && text_of(&e, "type") != "folder") {
                Some(folder) if e.contains_key("folderId") => _ = e.insert("folderId".into(), folder.into()),
                Some(folder) => {
                    let behind = e.keys().position(|k| k == "id").map_or(e.len(), |at| at + 1);
                    e.shift_insert(behind, "folderId".into(), folder.into());
                }
                None => _ = e.shift_remove("folderId"),
            }
            if let Some((field, new)) = texts.get(text_of(&e, "id")).filter(|(field, _)| *field != "name" || text_of(&e, "type") != "text") {
                let is_formula = |s: &str| project.set.formula_notes.as_ref().is_some_and(|prefix| s.starts_with(&**prefix));
                if e.get(*field).is_some_and(|v| !v.as_str().is_some_and(is_formula)) {
                    e.insert((*field).into(), new.clone().into());
                }
            }
            out.push(e.into());
        };
        // what the source doesn't show stays in its folder, if that is still there
        let own_folder = |e: &Object| Some(text_of(e, "folderId")).filter(|f| is_here(f)).map(String::from);
        let mut last: Option<&str> = None;
        for (id, folder) in &self.order {
            let folder = folder.as_deref();
            for e in front.get(&**id).into_iter().flatten() {
                let around = if !is_here(id) { folder } else { last.filter(|_| is_truthy(e.get("folderId"))) };
                put(e, own_folder(e).as_deref().or(around));
            }
            if let Some(e) = by_id.get(&**id).copied().or_else(|| folders.get(id)) {
                put(e, folder);
            }
            last = if is_here(id) { Some(id) } else { folder };
        }
        for e in waiting {
            put(e, own_folder(e).as_deref().or(last.filter(|_| is_truthy(e.get("folderId")))));
        }
        let mut state = self.state.clone();
        if let Some(Value::Object(expressions)) = state.get_mut("expressions") {
            expressions.insert("list".into(), out.into());
        }
        Ok(state)
    }

    pub fn folders(&self) -> usize {
        self.decls.iter().filter(|d| d.is(Kind::Folder)).count()
    }

    /// the Desmos formula of a name (or of a drawing, picture ... by its title) as the built graph has it
    pub fn explain(&mut self, project: &Project, name: &str) -> Result<String> {
        let mut graph = self.with_page(project)?;
        let path: Vec<&str> = name.split('.').collect();
        let is_word = |s: &&str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_');
        let mut name: Str = name.into();
        if let [group, part] = path[..]
            && path.iter().all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
            && self.b.names.contains_key(&joined(group, part))
        {
            name = joined(group, part); // jokers.cost
        }
        let mut found: Vec<&Decl> = self.decls.iter().filter(|d| d.name.as_ref() == Some(&name) || d.defines.contains(&name)).collect();
        if found.is_empty() && name.contains('.') && path.iter().all(is_word) {
            // sell.spot, dialog.ok.spot
            let of = |first: Str, n: &&str| self.parts.holds.get(&first).and_then(|holds| holds.get(*n)).cloned().unwrap_or_else(|| joined(&first, n));
            let inner = path[1..].iter().fold(path[0].into(), of);
            found = self.decls.iter().filter(|d| d.name.as_ref() == Some(&inner)).collect();
        }
        if found.is_empty()
            && let Some(d) = self.parts.parts.get(&name)
        {
            let used = self.parts.uses.get(&name).copied().unwrap_or(0);
            return Ok(format!("{}\n\n{}\n\nused {used} times", d.at, write_one(d, 0).map_err(Refused)?));
        }
        if found.is_empty()
            && let Some(holds) = self.parts.holds.get(&name)
        {
            let all: Vec<String> = holds.keys().map(|n| format!("{name}.{n}")).collect();
            return Ok(format!("{name} holds {}", all.join(", ")));
        }
        if found.is_empty() {
            let near = close_matches(&name, self.b.names.keys(), 3, 0.6);
            let hint = if near.is_empty() { String::new() } else { format!(" (did you mean {}?)", near.join(", ")) };
            return Err(Refused(format!("nothing is called {name}{hint}")));
        }
        let mut out = vec![];
        for d in found {
            out.extend([d.at.to_string(), String::new()]);
            if let Some(said) = d.said.as_ref().filter(|_| !d.is(Kind::Folder)) {
                out.extend([write_one(said, 0).map_err(Refused)?, String::new()]);
            }
            let Some(e) = items_mut(&mut graph).find(|e| text_of(e, "id") == &*d.id) else { continue };
            if text_of(e, "type") == "text" {
                out.push(text_of(e, "text").into()); // written into the ticker, for one
            }
            spots(e, &mut |spot, s| out.push(if spot.is_main() { s.clone() } else { format!("{}: {s}", spot.key) }));
        }
        Ok(out.join("\n"))
    }
}
