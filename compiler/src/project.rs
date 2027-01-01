//! A project: the files that make one graph (plugin/skills/hotplot/manual/projects.md).
//!
//! ```text
//! project.json    what is special here                  names.txt    names and folders for taking a graph over (names.rs)
//! main.plot, *.plot  the source                         memory.json  how the graph was written: ids, old names, spellings
//! graph.settings  the graph's own settings (settings.rs)  graph.json  the rest of what Desmos keeps with it
//! pictures/       pictures that sit inside the graph
//! ```
use crate::build::Refused;
use crate::bytes::base64;
use crate::graphs::is_truthy;
use crate::json::{self, Object};
use crate::python::plain_line_ends;
use crate::tree::Str;
use indexmap::IndexMap;
use serde_json::Value;

/// Where the files of a project are. Names have a / between folder and file
pub trait Files {
    fn text(&self, name: &str) -> Option<String>;
    /// a picture as its data address: data:image/png;base64,...
    fn picture(&self, name: &str) -> Option<String>;
    /// how messages call a file
    fn place(&self, name: &str) -> String;
}

/// {name: text}; the text of a picture in the folder "pictures" is its data address
pub type Texts = IndexMap<String, String>;

impl Files for Texts {
    fn text(&self, name: &str) -> Option<String> {
        self.get(name).cloned()
    }

    fn picture(&self, name: &str) -> Option<String> {
        let text = self.get(name)?;
        let data = if name.rsplit_once('/').is_some_and(|(folder, _)| folder.split('/').any(|part| part == "pictures")) { text.split_once(',').map_or("", |(_, data)| data).into() } else { base64(text.as_bytes()) };
        Some(data_address(name, &data))
    }

    fn place(&self, name: &str) -> String {
        format!("/{name}")
    }
}

/// data: in base64
pub fn data_address(name: &str, data: &str) -> String {
    let kind = match name.rsplit('.').next().unwrap_or("") {
        "jpg" => "jpeg",
        "svg" => "svg+xml",
        kind => kind,
    };
    format!("data:image/{kind};base64,{data}")
}

/// the folder of a graph in a notebook that holds the names of the page (notebook.rs); it is never in the finished graph
pub const NOTEBOOK: &str = "**notebook**";

/// project.json
pub struct Settings {
    /// the graph file to make
    pub output: String,
    /// the folder the paths of "output" and "builds" start from
    pub root: String,
    /// the graph gets the names of the source, not those it had before
    pub source_names: bool,
    /// what stands before the picture addresses of the source
    pub web_pictures: String,
    /// how notes start that hold a definition for a later step
    pub formula_notes: Option<String>,
    /// other versions of the graph, made by programs
    pub builds: Vec<Value>,
    /// what it uses that only Python can do: "hooks" (a file with functions) or "extraNames" (regular expressions)
    pub python: Option<&'static str>,
}

const KNOWN: [&str; 9] = ["output", "root", "graphNames", "webPictures", "formulaNotes", "builds", "extraNames", "hooks", "about"];

impl Settings {
    fn read(own: &Object, place: &str) -> Result<Self, Refused> {
        let mut strange: Vec<&str> = own.keys().map(|k| &**k).filter(|k| !KNOWN.contains(k)).collect();
        if !strange.is_empty() {
            strange.sort_unstable();
            return Err(Refused(format!("{place}: unknown settings: {}", strange.join(", "))));
        }
        let text = |key: &str| own.get(key).and_then(Value::as_str).map(String::from);
        let given = |key: &str| text(key).filter(|_| is_truthy(own.get(key)));
        Ok(Settings {
            output: text("output").unwrap_or_else(|| "graph.txt".into()),
            root: text("root").unwrap_or_else(|| ".".into()),
            source_names: own.get("graphNames").is_none_or(|v| v == "source"),
            web_pictures: text("webPictures").unwrap_or_default(),
            formula_notes: given("formulaNotes"),
            builds: own.get("builds").and_then(Value::as_array).cloned().unwrap_or_default(),
            python: ["hooks", "extraNames"].into_iter().find(|key| is_truthy(own.get(*key))),
        })
    }
}

/// {what a declaration is known by: {name: name}}
pub type NamesOf = IndexMap<Str, IndexMap<Str, Str>>;

/// memory.json: how the graph was written that a source comes from
#[derive(Clone, Default)]
pub struct Memory {
    /// every item in its old order: {"key", "id", "order", ...}
    pub items: Vec<Object>,
    /// {source name: graph name}
    pub names: IndexMap<Str, Str>,
    pub locals: NamesOf,
    /// formulas that were spelled in another way: {key: {field: formula}}
    pub spelling: NamesOf,
}

impl Memory {
    pub fn read(v: &Value) -> Self {
        let texts = |v: &Value| {
            let all = v.as_object().into_iter().flatten();
            all.filter_map(|(k, v)| Some((Str::from(&**k), Str::from(v.as_str()?)))).collect::<IndexMap<Str, Str>>()
        };
        let nested = |key: &str| v[key].as_object().into_iter().flatten().map(|(k, v)| (Str::from(&**k), texts(v))).collect();
        Memory {
            items: v["items"].as_array().into_iter().flatten().filter_map(Value::as_object).cloned().collect(),
            names: texts(&v["names"]),
            locals: nested("locals"),
            spelling: nested("spelling"),
        }
    }

    pub fn to_json(&self) -> Value {
        let texts = |xs: &IndexMap<Str, Str>| Value::Object(xs.iter().map(|(k, v)| (k.to_string(), (&**v).into())).collect());
        let nested = |xs: &NamesOf| Value::Object(xs.iter().map(|(k, v)| (k.to_string(), texts(v))).collect());
        let mut out = Object::new();
        out.insert("items".into(), self.items.iter().cloned().map(Value::Object).collect());
        out.insert("names".into(), texts(&self.names));
        out.insert("locals".into(), nested(&self.locals));
        out.insert("spelling".into(), nested(&self.spelling));
        Value::Object(out)
    }
}

pub struct Project<'a> {
    files: &'a dyn Files,
    /// has it a project.json?
    pub known: bool,
    pub set: Settings,
}

impl<'a> Project<'a> {
    pub fn new(files: &'a dyn Files) -> Result<Self, Refused> {
        let mut out = Project { files, known: false, set: Settings::read(&Object::new(), "")? };
        if let Some(own) = out.json("project.json")? {
            out.known = true;
            out.set = Settings::read(own.as_object().unwrap_or(&Object::new()), &files.place("project.json"))?;
        }
        Ok(out)
    }

    pub fn text(&self, name: &str) -> Option<String> {
        self.files.text(name).map(|s| plain_line_ends(&s))
    }

    pub fn picture(&self, name: &str) -> Option<String> {
        self.files.picture(name)
    }

    pub fn place(&self, name: &str) -> String {
        self.files.place(name)
    }

    pub fn json(&self, name: &str) -> Result<Option<Value>, Refused> {
        self.text(name).map(|s| json::parse(&s).map_err(|e| Refused(format!("{}: {e}", self.place(name))))).transpose()
    }

    pub fn memory(&self) -> Result<Memory, Refused> {
        Ok(self.json("memory.json")?.map_or_else(Memory::default, |v| Memory::read(&v)))
    }
}
