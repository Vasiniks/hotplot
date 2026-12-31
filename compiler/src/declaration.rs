//! What a source is made of: one entry for each definition, drawing, picture, folder ... (plugin/skills/hotplot).
use crate::json::{self, Object};
use crate::syntax::Mistake;
use crate::tree::{Str, Tree};
use indexmap::IndexMap;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Define,
    Draw,
    Action,
    Image,
    Folder,
    Note,
    /// the ticker
    Every,
    Include,
    Raw,
    // those that stand for several: groups.rs
    Enum,
    Table,
    Record,
    When,
    // and parts.rs
    Part,
    Use,
    Sequence,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Define => "define",
            Kind::Draw => "draw",
            Kind::Action => "action",
            Kind::Image => "image",
            Kind::Folder => "folder",
            Kind::Note => "note",
            Kind::Every => "every",
            Kind::Include => "include",
            Kind::Raw => "raw",
            Kind::Enum => "enum",
            Kind::Table => "table",
            Kind::Record => "record",
            Kind::When => "when",
            Kind::Part => "part",
            Kind::Use => "use",
            Kind::Sequence => "sequence",
        }
    }

    pub fn is_group(self) -> bool {
        matches!(self, Kind::Enum | Kind::Table | Kind::Record)
    }

    pub fn holds_others(self) -> bool {
        matches!(self, Kind::Folder | Kind::When)
    }
}

/// what stands behind an option
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    Text(Str),
    /// yes, no, json "..."
    Json(Value),
    Tree(Tree),
}

impl Field {
    pub fn yes(yes: bool) -> Self {
        Field::Json(Value::Bool(yes))
    }

    pub fn is_yes(&self) -> bool {
        self.is_json(true)
    }

    pub fn is_no(&self) -> bool {
        self.is_json(false)
    }

    /// 1 is yes and 0 is no, too
    fn is_json(&self, yes: bool) -> bool {
        matches!(self, Field::Json(v) if json::equal(v, &Value::Bool(yes)))
    }

    pub fn tree(&self) -> Option<&Tree> {
        if let Field::Tree(x) = self { Some(x) } else { None }
    }
}

pub type Fields = IndexMap<Str, Field>;

/// can a name be written to? `Found`: an action does it, though nothing in front of the name says so
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Var {
    #[default]
    No,
    Yes,
    Found,
}

/// where something stands; used: where the part it comes from is used
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub file: Str,
    pub line: usize,
    pub used: Option<Str>,
}

impl Place {
    /// a mistake here
    pub fn mistake(&self, message: String) -> Mistake {
        Mistake { message: self.with_use(message), file: self.file.clone(), line: self.line }
    }

    /// a message with its place; of a part: also where that is used
    pub fn told(&self, message: &str) -> String {
        format!("{self}: {}", self.with_use(message.to_string()))
    }

    fn with_use(&self, message: String) -> String {
        match &self.used {
            Some(used) => format!("{message} (used in {used})"),
            None => message,
        }
    }
}

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}:{}", self.file, self.line)
    }
}

/// the declarations a group stands for know it: (its kind, its name, the name without that)
pub type Group = (Kind, Str, Str);
/// a step of a sequence: the wait before it, and what it does
pub type Step = (Option<Tree>, Option<Tree>);

#[derive(Clone, Debug)]
pub struct Decl {
    pub kind: Kind,
    pub at: Place,
    /// a definition's name, or the title of a picture, folder, drawing ...
    pub name: Option<Str>,
    pub params: Option<Vec<Str>>,
    pub body: Option<Tree>,
    pub fields: Fields,
    /// where options stand: [(option, line)]
    pub lines: Vec<(Str, usize)>,
    /// lowest, highest, step; empty: no slider
    pub slider: Vec<Tree>,
    pub items: Vec<Decl>,
    /// is it to be seen?
    pub shown: bool,
    pub var: Var,
    pub fcn: bool,
    /// an action that only has a title
    pub nameless: bool,
    /// of a note
    pub text: Str,
    /// of a raw item
    pub defines: Vec<Str>,
    pub json: Object,
    /// of a `when`
    pub cond: Option<Tree>,
    /// of a table: the names of its rows, and what their column is called
    pub rows: Option<Vec<Str>>,
    pub title: Option<Str>,
    /// of a part: its parameters and what they are when nothing is given
    pub takes: Vec<(Str, Option<Tree>)>,
    /// of a use: the part and what it is given
    pub of: Str,
    pub args: Vec<(Option<Str>, Tree)>,
    /// of a sequence
    pub steps: Vec<Step>,
    pub repeat: Option<Tree>,

    // how it was written
    pub type_word: Option<Str>,
    /// no type stands in front of the name
    pub bare: bool,
    /// written with `draw`, as it was before `show: yes`
    pub old: bool,
    /// the lines with `for k in list`
    pub loops: Vec<usize>,
    /// [(line, "numbers")]: types as they were called before
    pub words: Vec<(usize, Str)>,
    /// each use of the part says whether it is shown
    pub later: bool,

    // what the compiler notes
    /// what the part itself calls it
    pub own: Option<Str>,
    /// it stands in no line of the source
    pub made: bool,
    /// the action that plays a sequence: "the sequence pay"
    pub sequence: Option<Str>,
    pub group: Option<Group>,
    /// it stands in a construction, or is one
    pub object: bool,
    /// z = x * y in space
    pub surface: bool,
    /// the number of its folder among all declarations
    pub home: Option<usize>,
    /// as it stood before the short forms were written out
    pub said: Option<Box<Decl>>,
    /// yes/no values that stand as places in a list: the name, if they have one
    pub yes_places: Vec<Option<Str>>,
    /// in the graph
    pub id: Str,
}

impl Decl {
    pub fn new(kind: Kind, file: &Str, line: usize) -> Self {
        let none: Str = "".into();
        Decl {
            kind,
            at: Place { file: file.clone(), line, used: None },
            name: None,
            params: None,
            body: None,
            fields: Fields::new(),
            lines: vec![],
            slider: vec![],
            items: vec![],
            shown: false,
            var: Var::No,
            fcn: false,
            nameless: false,
            text: none.clone(),
            defines: vec![],
            json: Object::new(),
            cond: None,
            rows: None,
            title: None,
            takes: vec![],
            of: none.clone(),
            args: vec![],
            steps: vec![],
            repeat: None,
            type_word: None,
            bare: false,
            old: false,
            loops: vec![],
            words: vec![],
            later: false,
            own: None,
            made: false,
            sequence: None,
            group: None,
            object: false,
            surface: false,
            home: None,
            said: None,
            yes_places: vec![],
            id: none,
        }
    }

    pub fn is(&self, kind: Kind) -> bool {
        self.kind == kind
    }

    /// its name, for a kind that always has one
    pub fn name(&self) -> &Str {
        self.name.as_ref().unwrap_or(&self.text)
    }

    /// what its writer calls it
    pub fn own_name(&self) -> &Str {
        self.own.as_ref().unwrap_or_else(|| self.name())
    }

    /// the folder of the objects of Desmos Geometry
    pub fn is_construction(&self) -> bool {
        self.object && self.is(Kind::Folder)
    }

    /// is it a definition others can read or run?
    pub fn is_named(&self) -> bool {
        self.is(Kind::Define) || self.is(Kind::Action) && !self.nameless
    }

    /// the actions of a declaration: its own body and its click
    pub fn doings(&self) -> Vec<&Tree> {
        let own = self.body.iter().filter(|_| matches!(self.kind, Kind::Action | Kind::Every));
        own.chain(self.fields.get("click").and_then(Field::tree)).collect()
    }

    pub fn params(&self) -> &[Str] {
        self.params.as_deref().unwrap_or(&[])
    }

    pub fn has_params(&self) -> bool {
        self.params.is_some()
    }

    pub fn told(&self, message: &str) -> String {
        self.at.told(message)
    }

    /// every formula of it, to be changed (json and texts are none)
    pub fn formulas_mut(&mut self) -> Vec<&mut Tree> {
        let mut out: Vec<&mut Tree> = self.body.iter_mut().collect();
        out.extend(&mut self.slider);
        out.extend(self.fields.values_mut().filter_map(|v| if let Field::Tree(x) = v { Some(x) } else { None }));
        out.extend(&mut self.cond);
        if self.kind.is_group() {
            out.extend(self.items.iter_mut().flat_map(Decl::formulas_mut));
        }
        out
    }

    pub fn formulas(&self) -> Vec<&Tree> {
        let mut out: Vec<&Tree> = self.body.iter().chain(&self.slider).collect();
        out.extend(self.fields.values().filter_map(Field::tree));
        out.extend(&self.cond);
        out
    }
}

/// Do two programs say the same? Where it stands, and which of two ways it is written in, says nothing
pub fn say_the_same(a: &[Decl], b: &[Decl]) -> bool {
    let same = |a: &Decl, b: &Decl| {
        (a.kind, &a.at.file, &a.name, &a.params, &a.body) == (b.kind, &b.at.file, &b.name, &b.params, &b.body)
            && (&a.fields, &a.slider, a.shown, a.var, a.fcn, a.nameless) == (&b.fields, &b.slider, b.shown, b.var, b.fcn, b.nameless)
            && (&a.text, &a.defines, &a.json, &a.cond, &a.rows, &a.title) == (&b.text, &b.defines, &b.json, &b.cond, &b.rows, &b.title)
            && (&a.takes, &a.of, &a.args, &a.steps, &a.repeat, a.later, a.object) == (&b.takes, &b.of, &b.args, &b.steps, &b.repeat, b.later, b.object)
            && say_the_same(&a.items, &b.items)
    };
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
}
