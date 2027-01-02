//! The t-tests of older state files. Files of version 11 and before, which Desmos still writes, say `ttest(L,1)` for what is now typed as
//! `ttest(L).null(1)`, and `ittest(K,L)` for `ttest(K,L)`; what is typed now stands beside it as "latexV12".
use crate::doc::COLORS;
use serde_json::{json, Value as Json};
use std::path::Path;

/// the arguments of a call that begins `s`, and what stands behind it
fn call<'a>(s: &'a str, names: &[&str]) -> Option<(Vec<&'a str>, &'a str)> {
    let s = names.iter().find_map(|n| s.trim_start().strip_prefix("\\operatorname{")?.strip_prefix(n)?.strip_prefix('}'))?;
    let s = s.strip_prefix("\\left").unwrap_or(s).strip_prefix('(')?;
    let (mut deep, mut from, mut args) = (0, 0, vec![]);
    for (i, c) in s.char_indices() {
        match c {
            '(' | '[' | '{' => deep += 1,
            ')' if deep == 0 => {
                args.push(s[from..i].strip_suffix("\\right").unwrap_or(&s[from..i]));
                return Some((args, &s[i + 1..]));
            }
            ')' | ']' | '}' => deep -= 1,
            ',' if deep == 0 => {
                args.push(&s[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    None
}
fn whole<'a>(s: &'a str, names: &[&str]) -> Option<Vec<&'a str>> {
    call(s, names).filter(|c| c.1.trim().is_empty()).map(|c| c.0)
}

/// how many colours were given out, for those that come after; not in a file
pub const GIVEN: &str = "__given";

/// What has no colour gets the next of the five, in the order of the list; so do the columns of a table, and one more is kept for its next column.
fn colours(state: &mut Json) {
    let mut n = 0;
    let mut next = |e: &mut Json| {
        if e["color"].as_str().unwrap_or("").is_empty() {
            e["color"] = json!(COLORS[n % COLORS.len()]);
            n += 1;
        }
    };
    let mut spare = json!({});
    for e in state["expressions"]["list"].as_array_mut().into_iter().flatten().filter(|e| e.is_object()) {
        match e["type"].as_str() {
            Some("expression") | None => next(e),
            Some("table") => {
                e["columns"].as_array_mut().into_iter().flatten().filter(|c| c.is_object()).for_each(&mut next);
                spare["color"] = Json::Null;
                next(&mut spare);
            }
            _ => {}
        }
    }
    if n > 0 {
        state["expressions"][GIVEN] = json!(n);
    }
}

/// In a graph saved before f(1) and f(2) drew different random numbers they stay the same, as long as a function may draw any.
fn draws_by_params(state: &mut Json) {
    const KEY: &str = "includeFunctionParametersInRandomSeed";
    if !state.is_object() || state[KEY].is_boolean() {
        return;
    }
    let list = state["expressions"]["list"].as_array();
    let some = |f: &dyn Fn(&str) -> bool| list.into_iter().flatten().filter_map(|e| e["latex"].as_str()).any(f);
    let old = state["version"].as_u64().is_none_or(|v| v <= 11);
    let kept = old && some(&|l| l.contains("random") || l.contains("shuffle")) && some(&|l| crate::parse::split_define(l).is_some_and(|d| d.1.is_some()));
    state[KEY] = json!(!kept);
}

/// a state as it comes from a file, brought to what is typed now
pub fn opened(state: &mut Json) {
    colours(state);
    draws_by_params(state);
    if state["version"].as_u64().is_some_and(|v| v > 11) {
        return;
    }
    for e in state["expressions"]["list"].as_array_mut().into_iter().flatten().filter(|e| e["latex"].is_string()) {
        let new = match e["latexV12"].as_str() {
            Some(l) => l.to_string(),
            None => {
                let l = e["latex"].as_str().unwrap();
                if let Some([a, b]) = whole(l, &["ttest", "TTest"]).as_deref() {
                    format!("\\operatorname{{ttest}}\\left({a}\\right).\\operatorname{{null}}\\left({b}\\right)")
                } else if let Some([a, b]) = whole(l, &["ittest", "iTTest", "IndependentTTest"]).as_deref() {
                    format!("\\operatorname{{ttest}}\\left({a},{b}\\right)")
                } else {
                    continue;
                }
            }
        };
        e["latex"] = json!(new);
        e.as_object_mut().unwrap().remove("latexV12");
    }
}
/// a state as Desmos writes it, before it goes to a file
pub fn saved(state: &mut Json) {
    if let Some(e) = state["expressions"].as_object_mut() {
        e.remove(GIVEN);
    }
    for e in state["expressions"]["list"].as_array_mut().into_iter().flatten().filter(|e| e["latex"].is_string()) {
        let l = e["latex"].as_str().unwrap().to_string();
        let old = if let Some([a, b]) = whole(&l, &["ttest"]).as_deref() {
            format!("\\operatorname{{ittest}}\\left({a},{b}\\right)")
        } else {
            let Some((a, rest)) = call(&l, &["ttest"]).filter(|c| c.0.len() == 1) else { continue };
            let Some([b]) = rest.trim_start().strip_prefix('.').and_then(|r| whole(r, &["null"])).as_deref().map(|b| <[&str; 1]>::try_from(b).unwrap_or([""])).filter(|b| !b[0].is_empty()) else { continue };
            format!("\\operatorname{{ttest}}\\left({},{b}\\right)", a[0])
        };
        e["latex"] = json!(old);
        e["latexV12"] = json!(l);
    }
}

/// a file of a graph, as it is opened
pub fn read(file: &Path) -> Result<Json, String> {
    let wrong = |e: String| format!("{}: {e}", file.display());
    let text = std::fs::read_to_string(file).map_err(|e| wrong(e.to_string()))?;
    let mut state = serde_json::from_str(&text).map_err(|e| wrong(e.to_string()))?;
    opened(&mut state);
    Ok(state)
}
/// a graph becomes a file that Desmos can load: first beside the old one, so that a full disk doesn't cost that
pub fn write(mut state: Json, file: &Path) -> Result<(), String> {
    saved(&mut state);
    let new = file.with_extension("json.new");
    std::fs::write(&new, state.to_string()).and_then(|_| std::fs::rename(&new, file)).map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// opened, changed in the window, saved, opened again
    /// as Desmos gives them out when it loads these
    #[test]
    fn colours_of_items_without_one() {
        let e = |id: &str, color: &str| json!({ "type": "expression", "id": id, "color": color });
        let t = |colors: &[&str]| json!({ "type": "table", "columns": colors.iter().map(|c| json!({ "color": c })).collect::<Vec<_>>() });
        let (r, b, g, p, k) = (COLORS[0], COLORS[1], COLORS[2], COLORS[3], COLORS[4]);
        for (list, want) in [
            (vec![e("1", r), e("2", ""), e("3", g), e("4", ""), e("5", ""), e("6", "")], vec![r, r, g, b, g, p]),
            (vec![e("1", k), e("2", ""), json!({ "type": "folder" }), json!({ "type": "text" }), e("4", ""), t(&["", ""]), e("6", "")], vec![k, r, b, g, p, r]),
            (vec![t(&["#ff0000", "#ff0000"]), e("4", ""), e("5", "")], vec!["#ff0000", "#ff0000", b, g]),
            (vec![t(&["", "#ff0000"]), e("4", ""), e("5", "")], vec![r, "#ff0000", g, p]),
            (vec![t(&["", "", ""]), e("4", ""), e("5", "")], vec![r, b, g, k, r]),
        ] {
            let mut state = json!({ "version": 11, "graph": {}, "expressions": { "list": list } });
            opened(&mut state);
            let got: Vec<String> = state["expressions"]["list"].as_array().unwrap().iter().flat_map(|e| if e["columns"].is_array() { e["columns"].as_array().unwrap().clone() } else { vec![e.clone()] })
                .filter_map(|e| e["color"].as_str().map(String::from)).collect();
            assert_eq!(got, want);
            let doc = crate::doc::Doc::new(&state);
            assert!(doc.json()["expressions"][GIVEN].is_null());
        }
    }
    #[test]
    fn a_file_there_and_back() {
        let file = std::env::temp_dir().join(format!("hotplot-test-{}.json", std::process::id()));
        let old = json!({ "version": 11, "graph": { "viewport": { "xmin": -10, "ymin": -10, "xmax": 10, "ymax": 10 } }, "expressions": { "list": [
            { "type": "expression", "id": "1", "color": "#c74440", "latex": "\\operatorname{ttest}\\left([1,2,4,9],1\\right)" },
            { "type": "expression", "id": "2", "color": "#c74440", "latex": "a=1" }] } });
        std::fs::write(&file, old.to_string()).unwrap();
        let state = read(&file).unwrap();
        let new = "\\operatorname{ttest}\\left([1,2,4,9]\\right).\\operatorname{null}\\left(1\\right)";
        assert_eq!(state["expressions"]["list"][0]["latex"], new);
        let mut g = crate::graph::Graph::load(&state, (800.0, 800.0)).unwrap();
        let mut d = crate::desk::Desk::new(&state, &mut g, true);
        d.step(&mut g, &json!({ "slide": "a", "to": 0.75 })).unwrap();
        write(d.state(&g), &file).unwrap();
        let written: Json = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(written["expressions"]["list"][0]["latex"], old["expressions"]["list"][0]["latex"]);
        assert_eq!(written["expressions"]["list"][0]["latexV12"], new);
        let again = read(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(again["expressions"]["list"][0]["latex"], new);
        assert_eq!(again["expressions"]["list"][1]["latex"], "a=5");
        assert!(d.open(&mut g, &again).is_ok());
    }

    #[test]
    fn old_tests_and_back() {
        let t = |l: &str| l.replace('@', "\\operatorname{").replace('#', "}");
        // what Desmos makes of a version 11 file, and what it writes again
        for (old, new, again) in [
            ("@ttest#([1,2,4,9],1)", "@ttest#\\left([1,2,4,9]\\right).@null#\\left(1\\right)", "@ttest#\\left([1,2,4,9],1\\right)"),
            ("@ttest#\\left([1,2],\\frac{1}{2}\\right)", "@ttest#\\left([1,2]\\right).@null#\\left(\\frac{1}{2}\\right)", "@ttest#\\left([1,2],\\frac{1}{2}\\right)"),
            ("@IndependentTTest#((1,2),3)", "@ttest#\\left((1,2),3\\right)", "@ittest#\\left((1,2),3\\right)"),
            ("T=@ttest#([1,2,4,9],1)", "T=@ttest#([1,2,4,9],1)", "T=@ttest#([1,2,4,9],1)"),
            ("@ttest#([1,2,4,9],1).@score#", "@ttest#([1,2,4,9],1).@score#", "@ttest#([1,2,4,9],1).@score#"),
        ] {
            let mut s = json!({ "version": 11, "expressions": { "list": [{ "type": "expression", "latex": t(old) }] } });
            opened(&mut s);
            assert_eq!(s["expressions"]["list"][0]["latex"], t(new));
            saved(&mut s);
            assert_eq!(s["expressions"]["list"][0]["latex"], t(again));
            opened(&mut s);
            assert_eq!(s["expressions"]["list"][0], json!({ "type": "expression", "color": COLORS[0], "latex": t(new) }));
        }
    }
}
