//! What the functions and words of the language are, for the editor. about/functions.txt: name | template | what it is |
//! example | what the example gives in Desmos. A function without an example belongs to the geometry tool, or wants a mode
//! of its own. about/words.txt: name | template | what it is.
use crate::fragile::FRAGILE;
use crate::json::Object;
use serde_json::{Value, json};

const FUNCTIONS: &str = include_str!("about/functions.txt");
const WORDS: &str = include_str!("about/words.txt");
/// they have no example, but the graphing calculator knows them
const NO_GEOMETRY: [&str; 6] = ["var", "lab", "real", "imag", "conj", "arg"];

/// {name: {"kind", "template", "text", "example", "value"}}
pub fn about() -> Object {
    let mut out = Object::new();
    for row in WORDS.lines() {
        if let [name, template, text] = row.split(" | ").collect::<Vec<_>>()[..] {
            out.insert(name.into(), json!({"kind": "word", "template": template.replace("\\n", "\n"), "text": text}));
        }
    }
    for (name, fewest, most, text) in FRAGILE {
        let given = &["a", "b", "c", "d", "e", "f", "g", "h"][..fewest.clamp(1, 8)];
        let template = format!("{name}({}{})", given.join(", "), if most.is_none() { ", ..." } else { "" });
        let text = format!("{}{}", text[..1].to_uppercase(), &text[1..]);
        out.insert(name.into(), json!({"kind": "hidden", "template": template, "text": text}));
    }
    for row in FUNCTIONS.lines() {
        if let [name, template, text, example, value] = format!("{row} ").split(" | ").map(str::trim).collect::<Vec<_>>()[..] {
            let card = if example.is_empty() {
                json!({"kind": "function", "template": template, "text": text, "geometry": !NO_GEOMETRY.contains(&name)})
            } else {
                let value = if value.is_empty() { Value::Null } else { value.into() };
                json!({"kind": "function", "template": template, "text": text, "example": example, "value": value})
            };
            out.insert(name.into(), card);
        }
    }
    out
}
