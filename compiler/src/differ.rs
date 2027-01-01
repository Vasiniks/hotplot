//! What differs between two graphs.
use crate::graphs::{items, text_of};
use crate::json::{self, Object};
use crate::python::{head, value_repr};
use indexmap::IndexMap;
use serde_json::Value;

/// what differs between two graphs, exactly
pub fn differences(a: &Object, b: &Object) -> Vec<String> {
    let none = Object::new();
    let of = |state: &'_ Object| state.get("expressions").and_then(Value::as_object).cloned().unwrap_or_default();
    let (xa, xb) = (of(a), of(b));
    let mut out = fields(a, b, "", 100, "expressions");
    out.extend(fields(&xa, &xb, "", 200, "list"));
    let by_id = |state| -> IndexMap<String, Object> { items(state).iter().filter_map(Value::as_object).map(|e| (text_of(e, "id").into(), e.clone())).collect() };
    let (la, lb) = (by_id(a), by_id(b));
    for id in lb.keys().chain(la.keys().filter(|id| !lb.contains_key(*id))) {
        match (la.get(id), lb.get(id)) {
            (Some(x), Some(y)) => out.extend(fields(x, y, &format!("item {id} "), 120, "")),
            (x, _) => out.push(format!("item {id}: only in the {}", if x.is_none() { "second" } else { "first" })),
        }
    }
    let order = |state| items(state).iter().map(|e| text_of(e.as_object().unwrap_or(&none), "id").to_string()).collect::<Vec<_>>();
    if out.is_empty() && order(a) != order(b) {
        out.push("the items stand in another order".into());
    }
    out
}

pub fn fields(a: &Object, b: &Object, of: &str, width: usize, but: &str) -> Vec<String> {
    let get = |o: &Object, k: &str| o.get(k).cloned().unwrap_or(Value::Null);
    let said = |v: &Value| head(&if let Value::String(s) = v { s.clone() } else { value_repr(v) }, width).to_string();
    let keys = a.keys().chain(b.keys().filter(|k| !a.contains_key(*k)));
    let pairs = keys.filter(|k| *k != but).map(|k| (k, get(a, k), get(b, k))).filter(|(_, x, y)| !json::equal(x, y));
    pairs.map(|(k, x, y)| format!("{of}{k}: {} | {}", said(&x), said(&y))).collect()
}
