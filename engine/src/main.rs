//! hotplot-engine <command> graph.json ...: see docs/engine.md
mod code;
mod colour;
mod curves;
mod extra;
mod frame;
mod gpu;
mod graph;
mod num;
mod parse;
mod pictures;
mod play;
mod print;
mod run;
mod scene;
mod slope;
mod value;
mod window;
mod words;

use graph::{Graph, Kind};
use std::time::Instant;

fn main() {
    // definitions that need definitions that need definitions ...: a deep stack
    let t = std::thread::Builder::new().stack_size(512 << 20).spawn(|| {
        if let Err(e) = command() {
            eprintln!("hotplot-engine: {e}");
            std::process::exit(1);
        }
    });
    t.unwrap().join().unwrap();
}

fn command() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut option = |name: &str| -> Option<String> {
        let i = args.iter().position(|a| a == name)?;
        args.remove(i);
        (i < args.len()).then(|| args.remove(i))
    };
    let asked = option("--size").map(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).ok_or("--size is written 1000x600")).transpose()?;
    let size = asked.unwrap_or((1000.0, 600.0));
    let folder = option("--pictures").map(Into::into).unwrap_or_else(|| std::env::temp_dir().join("hotplot-pictures"));
    let seconds = option("--seconds").and_then(|n| n.parse().ok());
    let clicks = option("--script");
    let picture = option("--shot");
    let state = option("--state");
    let set = option("--set");
    let out = option("--json");
    let runs: Option<usize> = option("--runs").and_then(|n| n.parse().ok());
    let slow = option("--slow").and_then(|n| n.parse().ok());
    let each = args.iter().position(|a| a == "--each").map(|i| args.remove(i)).is_some();
    let partly = args.iter().position(|a| a == "--partly").map(|i| args.remove(i)).is_some();
    let [what, file, rest @ ..] = args.as_slice() else {
        return Err("write: hotplot-engine run|values|frame|time|draws graph.json, shot graph.json picture.png, or play|bench graph.json script.json (options in docs/engine.md)".into());
    };
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let json = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
    let start = Instant::now();
    let mut g = Graph::load(&json, size)?;
    if let Some(file) = set {
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
        print::set_values(&mut g, &serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?)?;
    }
    let loaded = start.elapsed();
    complain(&g, partly)?;
    match what.as_str() {
        "values" => print::values(&mut g, out.as_deref())?,
        "time" => {
            let start = Instant::now();
            for d in 0..g.defs.len() as u32 {
                g.fresh(d);
            }
            println!("loaded in {:.1} ms, every value worked out in {:.1} ms ({} definitions computed)", loaded.as_secs_f64() * 1e3, start.elapsed().as_secs_f64() * 1e3, g.count);
        }
        "frame" => {
            let f = g.frame();
            match out {
                Some(file) => std::fs::write(&file, f.to_string()).map_err(|e| format!("{file}: {e}"))?,
                None => println!("{f}"),
            }
        }
        // the definitions that draw random numbers: tools/record.mjs asks Desmos for these
        "draws" => {
            let all: Vec<&str> = (0..g.defs.len() as u32).filter(|&d| g.draws_itself(d) && g.defs[d as usize].params.is_none() && g.defs[d as usize].ty != value::Ty::Action).map(|d| g.names.list[d as usize].trim()).collect();
            println!("{}", serde_json::json!(all));
        }
        "play" => {
            (g.watch, g.slow) = (slow.is_some(), slow.unwrap_or(0.0));
            let file = rest.first().ok_or("play wants a script: play graph.json script.json")?;
            let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            let same = play::play(&mut g, &serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?, each, out.as_deref(), None)?;
            if let Some(out) = out {
                print::values(&mut g, Some(&out))?;
            }
            if let Some(file) = state {
                std::fs::write(&file, g.state(&json).to_string()).map_err(|e| format!("{file}: {e}"))?;
            }
            if let Some(file) = picture {
                window::shot(&mut g, &folder, &file, 0)?;
            }
            if !same {
                std::process::exit(1);
            }
        }
        "run" => {
            let script = match clicks {
                Some(file) => serde_json::from_str(&std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?).map_err(|e| format!("{file}: {e}"))?,
                None => vec![],
            };
            let playing = json["expressions"]["ticker"]["playing"] == true;
            if g.ticker.is_some() && !playing {
                eprintln!("the ticker stands still, as it was saved: the space bar starts it");
            }
            window::run(&mut g, window::Options { folder, seconds, script, shot: picture }, asked, playing)?;
        }
        "shot" => window::shot(&mut g, &folder, rest.first().ok_or("shot wants a file: shot graph.json picture.png")?, runs.unwrap_or(0))?,
        "bench" => {
            let file = rest.first().ok_or("bench wants a script: bench graph.json script.json")?;
            let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            let script = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
            let mut clock = play::Clock::default();
            let runs = runs.unwrap_or(5);
            for _ in 0..runs {
                play::play(&mut Graph::load(&json, size)?, &script, false, None, Some(&mut clock))?;
            }
            println!("{runs} runs, loaded in {:.1} ms", loaded.as_secs_f64() * 1e3);
            clock.tell();
        }
        _ => return Err(format!("{what} is no command ({rest:?})")),
    }
    Ok(())
}

/// what this engine can't do is said, with the item's name, before anything runs
fn complain(g: &Graph, partly: bool) -> Result<(), String> {
    for i in &g.items {
        if let Kind::NotYet(what) = i.kind {
            eprintln!("not drawn yet: item {} is {what}", i.id);
        }
    }
    for i in g.items.iter().filter(|i| i.curve.is_some() && i.parts.iter().any(|p| p.0 == "click")) {
        eprintln!("clicks on a curve or an area are not taken: item {}", i.id);
    }
    for i in &g.items {
        if i.json["showLabel"] == true && i.json["label"].as_str().is_some_and(|l| l.contains('`')) {
            eprintln!("formulas in labels are written as plain text: item {}", i.id);
        }
        if i.json["slider"]["isPlaying"] == true {
            eprintln!("sliders don't move on their own: item {}", i.id);
        }
    }
    let bad: Vec<String> = (0..g.defs.len()).filter_map(|d| {
        let e = g.defs[d].error.as_ref().filter(|e| e.unknown && !e.text.contains("' is in error: "))?;
        Some(format!("  {}: {}", g.names.list[d].trim(), e.text))
    }).collect();
    if bad.is_empty() {
        return Ok(());
    }
    let text = format!("this graph uses parts of Desmos the engine doesn't have:\n{}", bad.join("\n"));
    if partly {
        eprintln!("{text}");
        return Ok(());
    }
    Err(format!("{text}\n(--partly runs the rest without them)"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value as Json};

    fn graph(latex: Vec<String>) -> Graph {
        let list: Vec<Json> = latex.iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l })).collect();
        Graph::load(&json!({ "expressions": { "list": list }, "graph": { "viewport": {} } }), (1000.0, 600.0)).unwrap()
    }

    fn near(a: &Json, b: &Json, close: f64) -> bool {
        match (a, b) {
            (Json::Array(a), Json::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a, b, close)),
            (Json::Number(a), Json::Number(b)) => {
                let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
                a == b || (a - b).abs() <= close * a.abs().max(b.abs()) || close > 1e-12 && (a - b).abs() < 1e-9
            }
            (a, b) => a == b,
        }
    }

    /// tests/formulas.json: several hundred small formulas with what the real Desmos (API v1.13) made of them
    #[test]
    fn formulas_as_in_desmos() {
        let groups: Json = serde_json::from_str(include_str!("../tests/formulas.json")).unwrap();
        let (mut bad, mut count) = (vec![], 0);
        for group in groups.as_array().unwrap() {
            let setup: Vec<String> = group["setup"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().into()).collect();
            let probes = group["probes"].as_array().unwrap();
            // chances, integrals and colours are worked out in another way than Desmos does it
            let close = group["close"].as_f64().unwrap_or(1e-12);
            let all = setup.iter().cloned().chain(probes.iter().enumerate().map(|(i, p)| format!("Z_{{q{i}}}={}", p["latex"].as_str().unwrap()))).collect();
            let mut g = graph(all);
            for (i, p) in probes.iter().enumerate() {
                count += 1;
                let d = g.items[setup.len() + i].def.unwrap();
                let ours = if let Some(e) = &g.defs[d as usize].error {
                    json!({ "error": format!("{}{}", if e.unknown { "UNKNOWN " } else { "" }, e.text) })
                } else if g.defs[d as usize].ty == value::Ty::Action {
                    match g.act_of(d) {
                        Err(e) => json!({ "error": &*e }),
                        Ok(set) => json!({ "type": 5, "value": set.iter().map(|w| (g.names.list[w.name as usize].clone(), print::to_json(&w.value))).collect::<serde_json::Map<_, _>>() }),
                    }
                } else {
                    g.fresh(d);
                    match &g.defs[d as usize].failed {
                        Some(e) => json!({ "error": &**e }),
                        None => json!({ "type": print::code_of(g.defs[d as usize].ty), "value": print::to_json(&g.defs[d as usize].val) }),
                    }
                };
                let same = if p["error"].is_string() { ours["error"].is_string() && !ours["error"].as_str().unwrap().starts_with("UNKNOWN") } else if p["type"] == 5 {
                    let (a, b) = (ours["value"].as_object(), p["value"].as_object().unwrap());
                    a.is_some_and(|a| a.len() == b.len() && b.iter().all(|(k, v)| a.get(k).is_some_and(|x| near(x, &v["value"], close))))
                } else {
                    ours["type"] == p["type"] && near(&ours["value"], &p["value"], close)
                };
                if !same {
                    bad.push(format!("{}\n   here   {ours}\n   Desmos {}", p["latex"].as_str().unwrap(), if p["error"].is_string() { p["error"].clone() } else { json!([p["type"], p["value"]]) }));
                }
            }
        }
        assert!(bad.is_empty(), "{} of {count} differ:\n{}", bad.len(), bad.join("\n"));
    }

    /// (value, hard least, hard most, step, what Desmos makes of it)
    #[test]
    fn sliders_as_in_desmos() {
        for (v, least, most, step, want) in [("3.7", "0", "10", "1", 4.0), ("3.7", "0.5", "10", "1", 3.5), ("3.7", "0", "3", "2", 3.0), ("3.7", "0", "3", "", 3.0), ("9.9", "0", "9.9", "2", 9.9),
            ("0.33", "0", "1", "0.1", 0.3), ("14", "1", "m", "1", 3.0), ("-14", "-3", "3", "", -3.0), ("4", "3", "3", "", 3.0), ("4", "0", "9", "-1", 4.0), ("4", "0", "[1]", "", 1.0), ("2+12", "0", "3", "", 14.0)] {
            let mut g = Graph::load(&json!({ "graph": {}, "expressions": { "list": [{ "type": "expression", "id": "m", "latex": "m=3" },
                { "type": "expression", "id": "v", "latex": format!("v={v}"), "slider": { "hardMin": true, "hardMax": true, "min": least, "max": most, "step": step } }] } }), (1000.0, 600.0)).unwrap();
            let d = g.items[1].def.unwrap();
            g.fresh(d);
            assert_eq!(g.defs[d as usize].val.num().v(), want, "{v} {least} {most} {step}");
        }
    }

    /// tests/clicks.json: small graphs, clicked at points; what the real Desmos landed on, and what that wrote
    #[test]
    fn clicks_as_in_desmos() {
        let all: Json = serde_json::from_str(include_str!("../tests/clicks.json")).unwrap();
        let (mut bad, mut count) = (vec![], 0);
        for case in all.as_array().unwrap() {
            let mut g = Graph::load(&json!({ "graph": { "viewport": { "xmin": -10, "xmax": 10, "ymin": -6, "ymax": 6 } }, "expressions": { "list": case["list"] } }), (1000.0, 600.0)).unwrap();
            for step in case["steps"].as_array().unwrap() {
                count += 1;
                let (hit, done) = g.click(step["click"][0].as_f64().unwrap(), step["click"][1].as_f64().unwrap());
                let hit = hit.map_or(Json::Null, |(i, k)| json!({ "id": g.items[i].id, "index": k }));
                let writes: serde_json::Map<String, Json> = done.writes.iter().map(|w| (g.names.list[w.0 as usize].clone(), json!(print::latex(&w.1)))).collect();
                if hit != step["hit"] || json!(writes) != step["writes"] {
                    bad.push(format!("{} at {}: {hit} {}, Desmos {} {}", case["name"], step["click"], json!(writes), step["hit"], step["writes"]));
                }
            }
        }
        assert!(bad.is_empty(), "{} of {count} differ:\n{}", bad.len(), bad.join("\n"));
    }

    /// the same, numbers up to their last digits (1 is 1.0), also those within a text
    fn alike(a: &Json, b: &Json) -> bool {
        match (a, b) {
            (Json::Number(a), Json::Number(b)) => close(a.as_f64().unwrap(), b.as_f64().unwrap()),
            (Json::Array(a), Json::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(a, b)),
            (Json::Object(a), Json::Object(b)) => a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| alike(a, b))),
            (Json::String(a), Json::String(b)) => {
                let parts = |s: &str| {
                    let digit = |c: char| c.is_ascii_digit() || c == '.';
                    let numbers: Vec<f64> = s.split(|c| !digit(c)).filter_map(|n| n.parse().ok()).collect();
                    (s.replace(digit, ""), numbers)
                };
                let (a, b) = (parts(a), parts(b));
                a.0 == b.0 && a.1.len() == b.1.len() && a.1.iter().zip(&b.1).all(|(a, b)| close(*a, *b))
            }
            _ => a == b,
        }
    }
    fn close(a: f64, b: f64) -> bool {
        a == b || (a - b).abs() <= 1e-14 * a.abs().max(b.abs())
    }

    /// tests/writes.json: how an action writes a value into the formula of its name, and what that text is worth when read again
    #[test]
    fn writes_as_in_desmos() {
        let all: Json = serde_json::from_str(include_str!("../tests/writes.json")).unwrap();
        let mut bad = vec![];
        for w in all.as_array().unwrap() {
            let json = json!({ "graph": {}, "expressions": { "list": [{ "type": "expression", "id": "1", "latex": "c=0" }, { "type": "expression", "id": "2", "latex": "q=c" }],
                "ticker": { "handlerLatex": format!("c\\to {}", w["latex"].as_str().unwrap()) } } });
            let mut g = Graph::load(&json, (1000.0, 600.0)).unwrap();
            let done = g.tick(16.0);
            let text = done.writes.first().map_or(Json::Null, |w| json!(print::latex(&w.1)));
            let q = g.items[1].def.unwrap();
            g.fresh(q);
            let again = json!({ "type": print::code_of(g.defs[q as usize].ty), "value": print::to_json(&g.defs[q as usize].val) });
            if !alike(&text, &w["written"]) || !alike(&again, &w["again"]) {
                bad.push(format!("{}: {text} worth {again}, Desmos {} worth {}", w["latex"], w["written"], w["again"]));
            }
        }
        assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    }

    /// the pieces of what one formula draws
    fn lines(latex: &str) -> Vec<Vec<[f64; 2]>> {
        let mut g = graph(vec!["a=x+1".into(), latex.into()]);
        g.show(1);
        match &g.shown[1].as_ref().unwrap().what {
            frame::What::Curves(c) => c[0].lines.clone(),
            _ => panic!("{latex} is no curve"),
        }
    }

    #[test]
    fn curves() {
        let on = |latex: &str, off: &dyn Fn(f64, f64) -> f64| {
            let l = lines(latex);
            assert!(!l.is_empty(), "{latex} draws nothing");
            for p in l.iter().flatten() {
                assert!(off(p[0], p[1]).abs() < 0.02, "{latex} goes through {p:?}");
            }
            l.len()
        };
        assert_eq!(on("y=x^2-3", &|x, y| x * x - 3.0 - y), 1);
        assert_eq!(on("y=a", &|x, y| x + 1.0 - y), 1);
        assert_eq!(on("x=0.1y^2", &|x, y| 0.1 * y * y - x), 1);
        assert_eq!(on("x^2+y^2=25", &|x, y| x.hypot(y) - 5.0), 1);
        assert_eq!(on("r=2", &|x, y| x.hypot(y) - 2.0), 1);
        assert_eq!(on("(3\\cos(7t),3\\sin(7t))", &|x, y| x.hypot(y) - 3.0), 1);
        // broken where it jumps
        assert_eq!(on("y=\\frac{1}{x}", &|x, y| if y.abs() > 20.0 { 0.0 } else { 1.0 / x - y }), 2);
        assert_eq!(on("y=\\operatorname{floor}(x)\\left\\{0<x<5\\right\\}", &|x, y| (x - 0.5 - y).max(0.5) - 0.5), 5);
        // xy=1 has a jump of no kind, 1/x+y=0 crosses zero only on the curve
        assert_eq!(on("xy=1", &|x, y| x * y - 1.0), 2);
        let ends = lines("y=\\sqrt{x+3}")[0][0];
        assert!((ends[0] + 3.0).abs() < 1e-4 && ends[1].abs() < 0.01, "a root begins at {ends:?}");
    }
}
