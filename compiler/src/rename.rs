//! The last step for a project whose graph gets the names of its source (project.json: "graphNames").
//!
//! Only names change: every other character of every formula stays. A name nobody knows stops it.
use crate::build::Refused;
use crate::formula::{Kind, scan, split_define, with_braces};
use crate::graphs::{ONLY_THERE, Product, formula_of, formulas_of, items, items_mut, labels, product, spots, text_of, ticker_spots};
use crate::json::Object;
use crate::names::{Locals, desmos};
use crate::project::NamesOf;
use crate::python::len;
use crate::tree::Str;
use indexmap::IndexMap;
use serde_json::Value;
use std::collections::HashMap;

/// a formula with f(name) for every name in it
fn replace_names(latex: &str, f: &mut dyn FnMut(&str) -> Result<Str, Refused>) -> Result<String, Refused> {
    let (mut out, mut at) = (String::with_capacity(latex.len()), 0);
    while at < latex.len() {
        let found = scan(latex, at);
        let end = found.map_or_else(|| at + latex[at..].chars().next().map_or(1, char::len_utf8), |(_, end)| end); // signs only a kept formula has (! ~ & ...)
        let v = &latex[at..end];
        match found {
            Some((Kind::Name | Kind::Letter, _)) => out.push_str(&f(v)?),
            _ => out.push_str(v),
        }
        at = end;
    }
    Ok(out)
}

struct Renamer {
    /// {name in the graph: its new name}
    all: IndexMap<Str, Str>,
    /// {item: {name in the graph: what this definition calls it in the source}}
    own: IndexMap<Str, IndexMap<Str, Str>>,
    /// the same for all of them: formulas can be folded in from another definition
    any: HashMap<Str, Str>,
    /// each local of the built graph (they are told apart there already) keeps one number
    local: Locals,
}

impl Renamer {
    fn name(&mut self, item: &str, v: &str) -> Result<Str, Refused> {
        let old: Str = with_braces(v).into();
        let mine = self.own.get(item).and_then(|own| own.get(&old));
        if let (Some(new), None) = (self.all.get(&old), mine) {
            return Ok(new.clone());
        }
        match mine.or_else(|| self.any.get(&old)).cloned() {
            Some(name) => Ok(self.local.give((old, name.clone()), &name)),
            None if len(&old) == 1 => Ok(v.into()), // a letter of Desmos
            None => Err(Refused(format!("rename: item {item} uses {old}, which nothing defines"))),
        }
    }

    fn formula(&mut self, item: &str, latex: &str) -> Result<String, Refused> {
        replace_names(latex, &mut |v| self.name(item, v))
    }
}

/// The graph with new names. names: {new: old}; locals: {what a declaration is known by: {new: old}}; ids: [(that, id)];
/// prefix: how notes start that keep a definition
pub fn rename(state: &Object, names: &IndexMap<Str, Str>, locals: &NamesOf, ids: &[(Str, Str)], prefix: Option<&str>) -> Result<Object, Refused> {
    let turned = |key: &Str| locals.get(key).into_iter().flatten().map(|(new, old)| (old.clone(), new.clone())).collect::<IndexMap<Str, Str>>();
    let all: IndexMap<Str, Str> = names.iter().map(|(new, old)| (old.clone(), if old.starts_with(crate::signs::OBJECT) { old.clone() } else { desmos(new) })).collect();
    let space = product(state) == Some(Product::Space); // z = x * y defines nothing there
    let mut own: IndexMap<Str, IndexMap<Str, Str>> = ids.iter().map(|(key, id)| (id.clone(), turned(key))).collect();
    own.insert("ticker".into(), turned(&"ticker".into()));
    let mut any = HashMap::new();
    for (old, new) in own.values().flatten() {
        any.entry(old.clone()).or_insert_with(|| new.clone());
    }

    let mut unknown: Vec<Str> = vec![];
    for e in items(state).iter().filter_map(Value::as_object) {
        let columns = e.get("columns").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object);
        let defined = columns.map(|c| format!("{}=", text_of(c, "latex"))).chain([formula_of(e, prefix).into()]);
        unknown.extend(defined.filter_map(|latex| split_define(&latex).name).filter(|n| !all.contains_key(n) && !(space && ONLY_THERE.contains(&&**n))));
    }
    if !unknown.is_empty() {
        unknown.sort();
        unknown.dedup();
        unknown.truncate(20);
        return Err(Refused(format!("rename: no new name for {}", unknown.join(", "))));
    }
    let taken: crate::tree::Names = all.values().cloned().collect();
    if taken.len() != all.len() {
        return Err(Refused("rename: two names became one".into()));
    }
    let mut r = Renamer { all, own, any, local: Locals::new(taken) };
    let mut state = state.clone();
    for e in items_mut(&mut state) {
        let id = text_of(e, "id").to_string();
        let note = if text_of(e, "type") == "text" { formula_of(e, prefix).to_string() } else { String::new() };
        if note.is_empty() {
            let new = formulas_of(e).into_iter().map(|(_, latex)| r.formula(&id, &latex)).collect::<Result<Vec<_>, _>>()?;
            let mut new = new.into_iter();
            spots(e, &mut |_, s| *s = new.next().unwrap_or_default());
        } else {
            let new = format!("{}{}", prefix.unwrap_or(""), r.formula(&id, &note)?);
            e.insert("text".into(), new.into());
        }
        if let Some(Value::String(label)) = e.get_mut("label") {
            *label = labels(label, &mut |n, braces| {
                let new = r.all.get(n).map_or(n, |new| new);
                Some(if braces { format!("${{{new}}}") } else { format!("${{{}}}", new.replace(['{', '}'], "")) })
            });
        }
    }
    let mut failed = None;
    ticker_spots(&mut state, &mut |s| match r.formula("ticker", s) {
        Ok(new) => *s = new,
        Err(e) => failed = failed.take().or(Some(e)),
    });
    failed.map_or(Ok(state), Err)
}
