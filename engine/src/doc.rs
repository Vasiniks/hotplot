//! The graph as a document that can be changed: its JSON is the truth, every change goes through here, and the engine loads what comes out.
use crate::graph::Graph;
use crate::print::latex;
use crate::value::Val;
use serde_json::{json, Map, Value as Json};
use std::collections::HashMap;
use std::rc::Rc;

/// the document at one moment, and what was selected then
#[derive(Clone)]
pub struct Step {
    head: Rc<Json>,
    list: Rc<Vec<Rc<Json>>>,
    values: Rc<Values>,
    pub chosen: Option<String>,
}
/// what the engine gave to names, by the item of each: not in the formulas yet, that is done when somebody reads them
type Values = HashMap<usize, (Rc<str>, Val)>;

pub struct Doc {
    /// everything but the list of the items
    pub head: Rc<Json>,
    pub list: Rc<Vec<Rc<Json>>>,
    values: Rc<Values>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// the last step is still being made: the knob of a slider is held. Until it is let go there is nothing to take back
    pub open: bool,
    /// changes with the same mark, one right after another, are one step
    mark: String,
    at: HashMap<String, usize>,
    last_id: u64,
    color: usize,
    /// the colour the next column of a table will have: it is chosen when the table is seen first
    next: HashMap<String, &'static str>,
    /// what of the engine's values is in the formulas already
    synced: u64,
    /// goes up with every change; `kept` is what it was when the graph was last written to a file
    pub version: u64,
    kept: u64,
    /// what was chosen when it was this version
    then: Option<String>,
    told: u64,
}

/// new items get these in turn
pub const COLORS: [&str; 5] = ["#c74440", "#2d70b3", "#388c46", "#6042a6", "#000000"];

impl Doc {
    pub fn new(state: &Json) -> Doc {
        let mut head = state.clone();
        let list = head["expressions"]["list"].take();
        let mut list: Vec<Rc<Json>> = match list { Json::Array(l) => l.into_iter().map(Rc::new).collect(), _ => vec![] };
        let mut given = None;
        if let Some(e) = head["expressions"].as_object_mut() {
            e.remove("list");
            given = e.remove(crate::versions::GIVEN).and_then(|n| n.as_u64());
        }
        let mut last_id = list.iter().flat_map(|e| ids_of(e)).max().unwrap_or(0);
        for e in &mut list {
            if !e["id"].is_string() {
                last_id += 1;
                Rc::make_mut(e)["id"] = json!(last_id.to_string());
            }
        }
        let mut d = Doc { head: Rc::new(head), list: Rc::new(list), values: Rc::default(), undo: vec![], redo: vec![], open: false, mark: String::new(), at: HashMap::new(), last_id, color: (*state == Doc::blank()) as usize, next: HashMap::new(), synced: 0, version: 0, kept: 0, then: None, told: 0 };
        d.count();
        for i in 0..d.list.len() {
            d.column_color(i, false);
        }
        d.color = d.color.max(given.unwrap_or(0) as usize);
        d
    }
    /// an empty graph
    pub fn blank() -> Json {
        json!({ "version": 11, "includeFunctionParametersInRandomSeed": true, "graph": { "viewport": { "xmin": -10, "ymin": -10, "xmax": 10, "ymax": 10 } }, "expressions": { "list": [{ "type": "expression", "id": "1", "color": COLORS[0] }] } })
    }
    /// all of it, as `Calc.getState()` gives it
    pub fn json(&self) -> Json {
        let mut all = (*self.head).clone();
        all["expressions"]["list"] = Json::Array(self.list.iter().map(|e| (**e).clone()).collect());
        all
    }
    fn count(&mut self) {
        self.at = self.list.iter().enumerate().filter_map(|(i, e)| Some((e["id"].as_str()?.to_string(), i))).collect();
    }
    pub fn find(&self, id: &str) -> Option<usize> {
        self.at.get(id).copied()
    }
    pub fn id(&self, i: usize) -> String {
        self.list.get(i).and_then(|e| e["id"].as_str()).unwrap_or("").to_string()
    }
    pub fn kind(&self, i: usize) -> &str {
        self.list.get(i).and_then(|e| e["type"].as_str()).unwrap_or("")
    }
    pub fn new_id(&mut self) -> String {
        self.last_id += 1;
        self.last_id.to_string()
    }
    pub fn next_color(&mut self) -> &'static str {
        self.color += 1;
        COLORS[(self.color - 1) % COLORS.len()]
    }

    /// what the next column of this table is drawn in; `take`: it is there now
    pub fn column_color(&mut self, i: usize, take: bool) -> &'static str {
        if self.kind(i) != "table" {
            return "";
        }
        let id = self.id(i);
        let c = match self.next.get(&id) { Some(c) => c, None => self.next_color() };
        let next = if take { self.next_color() } else { c };
        self.next.insert(id, next);
        c
    }
    /// everything goes, and the counting begins anew
    pub fn clear(&mut self) {
        self.list = Rc::new(vec![]);
        (self.last_id, self.color) = (0, 0);
        self.next.clear();
        self.count();
    }

    // ---------------------------------------------------------------- undo

    /// what was chosen after the last change
    pub fn after(&mut self, chosen: impl Fn() -> Option<String>) {
        if self.told != self.version {
            self.told = self.version;
            self.then = chosen();
        }
    }
    /// before a change; `mark`: goes together with the change before it if that had the same ("" never does)
    pub fn begin(&mut self, mark: &str) {
        self.version += 1;
        self.redo.clear();
        if mark.is_empty() || mark != self.mark {
            self.undo.push(Step { head: self.head.clone(), list: self.list.clone(), values: self.values.clone(), chosen: self.then.clone() });
        }
        self.mark = mark.into();
    }
    /// the next change is a step of its own, whatever its mark
    pub fn end(&mut self) {
        self.mark.clear();
    }
    pub fn can(&self) -> (bool, bool) {
        (self.undo.len() > self.open as usize, !self.redo.is_empty())
    }
    /// one step back, or forth again; what was selected there
    pub fn back(&mut self, forth: bool) -> Option<Option<String>> {
        let (from, to) = if forth { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let step = from.pop()?;
        let now = Step { head: std::mem::replace(&mut self.head, step.head), list: std::mem::replace(&mut self.list, step.list), values: std::mem::replace(&mut self.values, step.values), chosen: std::mem::replace(&mut self.then, step.chosen.clone()) };
        to.push(now);
        self.mark.clear();
        self.version += 1;
        self.told = self.version;
        self.count();
        self.write_down();
        Some(step.chosen)
    }

    // ---------------------------------------------------------------- changes

    /// a value of an item, at a path such as ["slider", "min"]; null takes it away, and what became empty with it
    pub fn put(&mut self, i: usize, path: &[&str], v: Json) {
        if let Some(e) = Rc::make_mut(&mut self.list).get_mut(i) {
            set_at(Rc::make_mut(e), path, v);
        }
    }
    /// the same for the graph's own settings
    pub fn put_head(&mut self, path: &[&str], v: Json) {
        set_at(Rc::make_mut(&mut self.head), path, v);
    }
    pub fn insert(&mut self, i: usize, item: Json) {
        let i = i.min(self.list.len());
        Rc::make_mut(&mut self.list).insert(i, Rc::new(item));
        self.count();
        self.column_color(i, false);
    }
    pub fn remove(&mut self, from: usize, to: usize) {
        let to = to.min(self.list.len());
        Rc::make_mut(&mut self.list).drain(from..to);
        self.count();
    }
    /// one past the last item that belongs to this one: a folder's are the ones behind it
    pub fn end_of(&self, i: usize) -> usize {
        let mut k = i + 1;
        if self.kind(i) == "folder" {
            let id = &self.list[i]["id"];
            while k < self.list.len() && self.list[k]["folderId"] == *id {
                k += 1;
            }
        }
        k
    }
    pub fn folder(&self, i: usize) -> Option<usize> {
        self.list.get(i)?["folderId"].as_str().and_then(|f| self.find(f))
    }
    /// `from..to` stand before `before` afterwards, in this folder
    pub fn shift(&mut self, from: usize, to: usize, before: usize, folder: Option<String>) {
        let mut all: Vec<Rc<Json>> = Rc::make_mut(&mut self.list).drain(from..to).collect();
        if self.kind_of(&all[0]) != "folder" {
            for e in &mut all {
                set_at(Rc::make_mut(e), &["folderId"], folder.clone().map_or(Json::Null, Json::from));
            }
        }
        let at = if before > from { before - (to - from) } else { before };
        Rc::make_mut(&mut self.list).splice(at..at, all);
        self.count();
    }
    fn kind_of<'a>(&self, e: &'a Json) -> &'a str {
        e["type"].as_str().unwrap_or("")
    }
    /// a copy of an item (of a folder with all in it) behind it; the place of the copy
    pub fn double(&mut self, i: usize) -> usize {
        let to = self.end_of(i);
        let mut copies: Vec<Json> = self.list[i..to].iter().map(|e| (**e).clone()).collect();
        let folder = self.kind(i) == "folder";
        let mut own = String::new();
        for (k, e) in copies.iter_mut().enumerate() {
            let id = self.new_id();
            if k == 0 {
                own = id.clone();
            } else if folder {
                e["folderId"] = json!(own);
            }
            e["id"] = json!(id);
            for c in e["columns"].as_array_mut().into_iter().flatten() {
                c["id"] = json!(self.new_id());
            }
        }
        Rc::make_mut(&mut self.list).splice(to..to, copies.into_iter().map(Rc::new));
        self.count();
        to
    }

    // ---------------------------------------------------------------- the engine

    /// what sliders, actions, dragged points and the ticker gave to names since it was last asked
    pub fn note(&mut self, g: &Graph) {
        for (d, def) in g.defs.iter().enumerate() {
            if def.fixed && def.changed > self.synced && def.item < self.list.len() {
                Rc::make_mut(&mut self.values).insert(def.item, (g.names.list[d].as_str().into(), def.val.clone()));
            }
        }
        self.synced = g.now;
    }
    /// that, written into the formulas
    fn write_down(&mut self) {
        for (i, (name, v)) in std::mem::take(&mut self.values).iter() {
            let text = json!(format!("{name}={}", latex(v)));
            if self.list.get(*i).is_some_and(|e| e["latex"] != text) {
                self.put(*i, &["latex"], text);
            }
        }
    }
    pub fn sync(&mut self, g: &Graph) {
        self.note(g);
        self.write_down();
    }
    /// the engine has loaded this
    pub fn loaded(&mut self, g: &Graph) {
        self.synced = g.now;
    }
    /// written to a file
    pub fn keep(&mut self) {
        self.kept = self.version;
    }
    pub fn unsaved(&self) -> bool {
        self.kept != self.version
    }
}

fn ids_of(e: &Json) -> Vec<u64> {
    let own = e["id"].as_str().and_then(|i| i.parse().ok());
    own.into_iter().chain(e["columns"].as_array().into_iter().flatten().filter_map(|c| c["id"].as_str()?.parse().ok())).collect()
}

pub fn set_at(j: &mut Json, path: &[&str], v: Json) {
    let Some((k, rest)) = path.split_first() else {
        *j = v;
        return;
    };
    if let (Json::Array(a), Ok(i)) = (&mut *j, k.parse::<usize>()) {
        if i < a.len() {
            set_at(&mut a[i], rest, v);
        }
        return;
    }
    if !j.is_object() {
        *j = Json::Object(Map::new());
    }
    let o = j.as_object_mut().unwrap();
    if rest.is_empty() {
        if v.is_null() { o.remove(*k); } else { o.insert(k.to_string(), v); }
        return;
    }
    if !o.contains_key(*k) && v.is_null() {
        return;
    }
    let inner = o.entry(k.to_string()).or_insert(Json::Null);
    set_at(inner, rest, v);
    if inner.as_object().is_some_and(|i| i.is_empty()) {
        o.remove(*k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Doc {
        Doc::new(&json!({ "graph": {}, "expressions": { "list": [{ "type": "expression", "id": "1", "latex": "a=1" }, { "type": "folder", "id": "2" }, { "type": "expression", "id": "3", "folderId": "2" }, { "type": "expression", "id": "7", "folderId": "2" }, { "type": "expression", "id": "4" }], "ticker": { "handlerLatex": "a\\to 1" } } }))
    }
    fn order(d: &Doc) -> String {
        d.list.iter().map(|e| format!("{}{}", e["id"].as_str().unwrap(), if e["folderId"].is_string() { "'" } else { "" })).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn paths() {
        let mut d = doc();
        d.put(0, &["slider", "min"], json!("3"));
        assert_eq!(d.list[0]["slider"], json!({ "min": "3" }));
        d.put(0, &["slider", "min"], Json::Null);
        d.put(0, &["parametricDomain", "max"], Json::Null);
        assert_eq!(*d.list[0], json!({ "type": "expression", "id": "1", "latex": "a=1" }));
        d.put_head(&["graph", "viewport", "xmin"], json!(2));
        assert_eq!(d.json()["graph"], json!({ "viewport": { "xmin": 2 } }));
        assert_eq!(d.json()["expressions"]["ticker"]["handlerLatex"], "a\\to 1");
    }
    #[test]
    fn steps_back_and_forth() {
        let mut d = doc();
        for (text, mark) in [("a=2", ""), ("a=3", "slide"), ("a=4", "slide"), ("a=5", "")] {
            d.begin(mark);
            d.after(|| Some(text.into()));
            d.put(0, &["latex"], json!(text));
        }
        let mut seen = vec![];
        while let Some(chosen) = d.back(false) {
            seen.push((d.list[0]["latex"].as_str().unwrap().to_string(), chosen.unwrap_or_default()));
        }
        assert_eq!(seen.iter().map(|s| (s.0.as_str(), s.1.as_str())).collect::<Vec<_>>(), [("a=4", "a=4"), ("a=2", "a=2"), ("a=1", "")]);
        while d.back(true).is_some() {}
        assert_eq!((d.list[0]["latex"].as_str(), d.can()), (Some("a=5"), (true, false)));
    }
    #[test]
    fn items_move_with_their_folder() {
        let mut d = doc();
        assert_eq!((order(&d).as_str(), d.end_of(1), d.end_of(0)), ("1 2 3' 7' 4", 4, 1));
        d.shift(0, 1, 3, Some("2".into()));
        assert_eq!(order(&d), "2 3' 1' 7' 4");
        d.shift(0, 4, 5, None);
        assert_eq!(order(&d), "4 2 3' 1' 7'");
        d.shift(3, 4, 0, None);
        assert_eq!(order(&d), "1 4 2 3' 7'");
        let at = d.double(2);
        assert_eq!((order(&d).as_str(), at), ("1 4 2 3' 7' 8 9' 10'", 5));
        assert_eq!(d.list[6]["folderId"], "8");
        d.remove(2, 5);
        assert_eq!((order(&d).as_str(), d.find("8")), ("1 4 8 9' 10'", Some(2)));
    }
}
