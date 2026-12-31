//! The commands of the program: see docs/engine.md
use crate::graph::{Graph, Kind};
use crate::{desk, maths, play, print, reel, value, versions, window};
use web_time::Instant;

pub fn main() {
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
    let film = film(&mut args)?;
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
    let window = option("--window").map(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).ok_or("--window is written 1200x800")).transpose()?;
    let state = option("--state");
    let set = option("--set");
    let out = option("--json");
    let runs: Option<usize> = option("--runs").and_then(|n| n.parse().ok());
    let options = option("--options").map(|o| serde_json::from_str::<serde_json::Value>(&o).map_err(|e| format!("--options: {e}"))).transpose()?;
    let mouse = option("--mouse").map(|o| serde_json::from_str::<serde_json::Value>(&o).map_err(|e| format!("--mouse: {e}"))).transpose()?;
    let slow = option("--slow").and_then(|n| n.parse().ok());
    match option("--names").as_deref() {
        None | Some("index") => {}
        Some("joined") => maths::JOINED.store(true, std::sync::atomic::Ordering::Relaxed),
        _ => return Err("--names is index or joined".into()),
    }
    let areas = option("--areas");
    match areas.as_deref() {
        None => {}
        Some("card") => crate::areas::FIRST.store(true, std::sync::atomic::Ordering::Relaxed),
        // ... and any formula by its steps
        Some("steps") => [&crate::areas::FIRST, &crate::areas::READ].into_iter().for_each(|k| k.store(true, std::sync::atomic::Ordering::Relaxed)),
        Some("processor") => crate::areas::ON.store(false, std::sync::atomic::Ordering::Relaxed),
        _ => return Err("--areas is card or processor".into()),
    }
    let scale = option("--scale").map(|s| s.parse().ok().filter(|s| (0.5..=4.0).contains(s)).ok_or("--scale is written 1.25")).transpose()?;
    // "yes" or "no" behind it; alone it is yes
    let panel = args.iter().position(|a| a == "--panel").map(|i| {
        args.remove(i);
        let said = args.get(i).filter(|a| *a == "yes" || *a == "no").cloned();
        if said.is_some() {
            args.remove(i);
        }
        said.as_deref() != Some("no")
    });
    let each = args.iter().position(|a| a == "--each").map(|i| args.remove(i)).is_some();
    let partly = args.iter().position(|a| a == "--partly").map(|i| args.remove(i)).is_some();
    let [what, file, rest @ ..] = args.as_slice() else {
        return Err("write: hotplot-engine run|values|frame|time|draws|smooth graph.json, shot graph.json picture.png, play|bench graph.json script.json, or film graph.json film.mp4 --ticks 100 (options in docs/engine.md)".into());
    };
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let mut json = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
    versions::opened(&mut json);
    let start = Instant::now();
    let mut g = Graph::load(&json, size)?;
    g.options = options.unwrap_or_default();
    if let Some(file) = set {
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
        print::set_values(&mut g, &serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?)?;
    }
    let loaded = start.elapsed();
    complain(&g, partly || what == "run" || what == "shot" || what == "smooth")?;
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
                let mut state = g.state(&json);
                versions::saved(&mut state);
                std::fs::write(&file, state.to_string()).map_err(|e| format!("{file}: {e}"))?;
            }
            if let Some(file) = picture {
                window::shot(&mut g, &folder, &file, scale.unwrap_or(1.0), 0, &[], areas.is_some())?;
            }
            if !same {
                std::process::exit(1);
            }
        }
        "run" => {
            let script = script(clicks)?;
            window::run(&mut g, &json, window::Options { folder, seconds, script, shot: picture, panel: panel.unwrap_or(true), file: Some(file.into()) }, asked)?;
        }
        "film" => {
            let what = film.what.ok_or("film wants --ticks 100, --slider a 0 10 0.1 or --action name 100")?;
            let file = rest.first().ok_or("film wants a file: film graph.json film.mp4")?;
            let scale = scale.unwrap_or(1.0);
            let whole = |v: f64| (v * scale).round() as u32;
            reel::film(&g, &json, file, reel::Options { folder: &folder, size: (whole(size.0), whole(size.1)), scale, fps: film.fps, range: film.range, what })?;
        }
        "shot" if panel == Some(true) => window::shot_of_window(&mut g, &json, &folder, rest.first().ok_or("shot wants a file: shot graph.json picture.png")?, window, scale.unwrap_or(1.0), &script(clicks)?)?,
        "shot" => window::shot(&mut g, &folder, rest.first().ok_or("shot wants a file: shot graph.json picture.png")?, scale.unwrap_or(1.0), runs.unwrap_or(0), mouse.as_ref().and_then(|m| m.as_array()).map_or(&[][..], |m| m), areas.is_some())?,
        "smooth" => window::smooth(&mut g, &folder, scale.unwrap_or(1.0), runs.unwrap_or(120), seconds)?,
        "bench" => {
            let file = rest.first().ok_or("bench wants a script: bench graph.json script.json")?;
            let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            let script = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
            let mut clock = play::Clock::default();
            let runs = runs.unwrap_or(5);
            for _ in 0..runs {
                let mut g = Graph::load(&json, size)?;
                if panel == Some(true) {
                    let mut d = desk::Desk::new(&json, &mut g, true);
                    d.resize(&mut g, (window::beside(size.0) as u32, size.1 as u32), 1.0);
                    clock.desk = Some(d);
                }
                play::play(&mut g, &script, false, None, Some(&mut clock))?;
            }
            println!("{runs} runs, loaded in {:.1} ms", loaded.as_secs_f64() * 1e3);
            clock.tell();
        }
        _ => return Err(format!("{what} is no command ({rest:?})")),
    }
    Ok(())
}

struct Film {
    what: Option<reel::What>,
    fps: f64,
    range: Option<[f64; 4]>,
}
/// what is said about a film, taken out of the arguments
fn film(args: &mut Vec<String>) -> Result<Film, String> {
    let mut take = |name: &str, count: usize, how: &str| -> Result<Option<Vec<String>>, String> {
        let Some(i) = args.iter().position(|a| a == name) else { return Ok(None) };
        if i + count >= args.len() {
            return Err(format!("{name} is written {name} {how}"));
        }
        Ok(Some(args.drain(i..=i + count).skip(1).collect()))
    };
    let number = |t: &str| t.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or(format!("{t} is no number"));
    let count = |t: &str| t.parse::<usize>().map_err(|_| format!("{t} is no number of pictures"));
    let ticks = take("--ticks", 1, "100")?.map(|t| Ok::<_, String>(reel::What::Ticks(count(&t[0])?))).transpose()?;
    let slider = take("--slider", 4, "a 0 10 0.1")?.map(|t| Ok::<_, String>(reel::What::Slider { name: t[0].clone(), from: number(&t[1])?, to: number(&t[2])?, by: number(&t[3])? })).transpose()?;
    let action = take("--action", 2, "name 100")?.map(|t| Ok::<_, String>(reel::What::Action(t[0].clone(), count(&t[1])?))).transpose()?;
    let fps = take("--fps", 1, "30")?.map_or(Ok(30.0), |t| number(&t[0]))?;
    let range = take("--range", 4, "left right bottom top")?.map(|t| Ok::<_, String>([number(&t[0])?, number(&t[1])?, number(&t[2])?, number(&t[3])?])).transpose()?;
    let mut all: Vec<reel::What> = [ticks, slider, action].into_iter().flatten().collect();
    if all.len() > 1 {
        return Err("a film is made of ticks, of a slider or of an action, not of several".into());
    }
    Ok(Film { what: all.pop(), fps, range })
}

fn script(file: Option<String>) -> Result<Vec<serde_json::Value>, String> {
    let Some(file) = file else { return Ok(vec![]) };
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))
}

/// what this engine can't do is said, with the item's name, before anything runs
fn complain(g: &Graph, partly: bool) -> Result<(), String> {
    for i in &g.items {
        if let Kind::NotYet(what) = i.kind {
            eprintln!("not drawn yet: item {} is {what}", i.id);
        }
    }
    let bad = g.unknown();
    if bad.is_empty() {
        return Ok(());
    }
    let text = format!("this graph uses parts of Desmos the engine doesn't have:\n  {}", bad.join("\n  "));
    if partly {
        eprintln!("{text}");
        return Ok(());
    }
    Err(format!("{text}\n(--partly runs the rest without them)"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{frame, graph, parse};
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
        // some call themselves 10,000 times: a stack like the program's own (`main`)
        std::thread::Builder::new().stack_size(512 << 20).spawn(compare_formulas).unwrap().join().unwrap();
    }
    /// a web page has a small stack: the same comes out if only a few calls are open on it at once
    #[test]
    fn deep_calls_on_a_small_stack() {
        std::thread::Builder::new().stack_size(512 << 20).spawn(|| {
            let f = |body: &str| format!("f\\left(n\\right)=\\left\\{{n<1:0,{body}\\right\\}}");
            for (setup, ask) in [
                (vec![f("n+f\\left(n-1\\right)")], "f\\left(9999\\right)"),
                (vec![f("n+f\\left(n-1\\right)")], "f\\left(10000\\right)"),
                (vec![f("n+f\\left(n-1\\right)")], "\\sum_{k=1}^{3}f\\left(1000k\\right)"),
                (vec![f("f\\left(n-1\\right)+\\operatorname{mod}\\left(f\\left(n-2\\right),7\\right)")], "f\\left(2000\\right)"),
                (vec![f("f\\left(n+1\\right)")], "f\\left(1\\right)"),
                (vec!["b=3".into(), f("b+g\\left(n-1\\right)"), "g\\left(n\\right)=f\\left(n\\right)+1".into()], "f\\left(700\\right)"),
                (vec!["f\\left(L\\right)=\\left\\{L.\\operatorname{length}<1:0,L\\left[1\\right]+f\\left(L\\left[2...\\right]\\right)\\right\\}".into()], "f\\left(\\left[1...900\\right]\\right)"),
            ] {
                let mut all = setup;
                all.push(format!("Z={ask}"));
                let value = |step: Option<usize>| {
                    let mut g = graph(all.clone());
                    g.step = step.unwrap_or(g.step);
                    let d = g.items.last().unwrap().def.unwrap();
                    g.fresh(d);
                    (g.defs[d as usize].error.as_ref().map(|e| e.text.to_string()), print::to_json(&g.defs[d as usize].val))
                };
                assert_eq!(value(None), value(Some(20)), "{ask}");
            }
        }).unwrap().join().unwrap();
    }
    fn compare_formulas() {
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

    /// tests/answers/*.json: single formulas beside a few definitions, with everything the real Desmos said: value and kind, the words
    /// of the mistake, and the names it offers to define. ANSWERS: another file to compare with instead
    #[test]
    fn answers_as_in_desmos() {
        std::thread::Builder::new().stack_size(512 << 20).spawn(compare_answers).unwrap().join().unwrap();
    }
    fn compare_answers() {
        let mut files: Vec<std::path::PathBuf> = match std::env::var("ANSWERS") {
            Ok(f) => vec![f.into()],
            _ => std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/answers")).unwrap().map(|f| f.unwrap().path()).collect(),
        };
        files.sort();
        let (mut bad, mut count) = (vec![], 0);
        for file in files {
            let groups: Json = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            for group in groups.as_array().unwrap() {
                let settings = &group["settings"];
                let close = group["close"].as_f64().unwrap_or(1e-9);
                for p in group["probes"].as_array().unwrap() {
                    count += 1;
                    let item = if p["latex"].is_string() { json!({ "type": "expression", "latex": p["latex"] }) } else { p["latex"].clone() };
                    let mut list = vec![item];
                    list.extend(group["setup"].as_array().unwrap().iter().map(|l| if l.is_string() { json!({ "type": "expression", "latex": l }) } else { l.clone() }));
                    for (i, e) in list.iter_mut().enumerate() {
                        e["id"] = i.to_string().into();
                    }
                    let mut paper = json!({ "viewport": {} });
                    for (k, v) in settings.as_object().unwrap() {
                        paper[k] = v.clone();
                    }
                    // width(2,3,4) is a 3d point times a number: the 2d calculator shows it, this engine refuses all 3d points
                    if p["type"].as_u64() >= Some(100) {
                        continue;
                    }
                    let mut state = json!({ "expressions": { "list": list }, "graph": paper });
                    crate::versions::opened(&mut state);
                    let mut g = match Graph::load(&state, (1000.0, 600.0)) {
                        Ok(g) => g,
                        Err(e) => { bad.push(format!("{} : {e}", p["latex"])); continue }
                    };
                    let says = g.says(0);
                    let mut wrong = vec![];
                    if says.error.as_deref() != p["error"].as_str() {
                        wrong.push(format!("says {:?}, Desmos {}", says.error, p["error"]));
                    }
                    let offers: Vec<String> = says.offers.iter().map(|o| parse::shown_name(o).replace('_', "").replace("cross", "×").replace("product", "∏").replace("neq", "≠").replace("ne", "≠").replace("pm", "±")).collect();
                    if p.get("offers").is_some_and(|o| *o != json!(offers)) && says.start.is_none() {
                        wrong.push(format!("offers {offers:?}, Desmos {}", p["offers"]));
                    }
                    if p["type"].is_number() && says.error.is_none() && !(p["type"] == 5 && (g.items[0].kind != graph::Kind::Formula || g.items[0].def.is_none())) {
                        let ours = match g.value_shown(0) {
                            Some((value::Ty::Action, _)) | None if p["type"] == 5 => match g.act_of(g.items[0].def.unwrap()) {
                                Err(e) => json!(&*e),
                                Ok(set) => json!([5, set.iter().map(|w| (print::shown_plain(&g.names.list[w.name as usize]), print::to_json(&w.value))).collect::<serde_json::Map<_, _>>()]),
                            },
                            None => json!(null),
                            Some((value::Ty::Cond, v)) => json!([2, v.num().v() == 1.0]),
                            Some((value::Ty::Conds, v)) => json!([8, v.nums().iter().map(|n| n.v() == 1.0).collect::<Vec<_>>()]),
                            Some((ty, v)) => json!([print::code_of(ty), print::to_json(&v)]),
                        };
                        let want = if p["type"] == 5 { let rules = p["value"]["updateRules"].as_object().and_then(|r| r.values().next()).cloned().unwrap_or(json!({})); json!([5, rules.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v["value"].clone())).collect::<serde_json::Map<_, _>>()]) } else { json!([p["type"], p["value"]]) };
                        // these were recorded with a seed nobody wrote down (tests/chance.json has one), and the paper was of another size
                        let other = ["random", "shuffle", "{width}", "{height}"].iter().any(|w| p["latex"].as_str().is_some_and(|l| l.contains(w)));
                        if !near_all(&ours, &want, close) && !(other && ours[0] == want[0]) {
                            wrong.push(format!("here {ours}, Desmos {want}"));
                        }
                    }
                    if !wrong.is_empty() {
                        bad.push(format!("{}\n      {}", p["latex"].as_str().map_or(p["latex"].to_string(), String::from), wrong.join("\n      ")));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} of {count} differ:\n{}", bad.len(), bad.join("\n"));
    }
    fn near_all(a: &Json, b: &Json, close: f64) -> bool {
        match (a, b) {
            (Json::Object(a), Json::Object(b)) => a.len() == b.len() && b.iter().all(|(k, v)| a.get(k).is_some_and(|x| near_all(x, v, close))),
            // of several intervals the recordings have sometimes the degrees of freedom and sometimes not
            (Json::Array(a), Json::Array(b)) => (a.len() == b.len() || a.len() == 4 && b.len() == 3) && a.iter().zip(b).all(|(a, b)| near_all(a, b, close)),
            _ => near(a, b, close),
        }
    }

    /// What Desmos's own sketches of plots and distributions hold (tests/plots.json): bars, dots, boxes, curves with their ranges.
    #[test]
    fn plots_as_in_desmos() {
        use crate::plots::Plot;
        type P = [f64; 2];
        let all: Json = serde_json::from_str(include_str!("../tests/plots.json")).unwrap();
        let size = (720.0, 740.0);
        let mut bad = vec![];
        for one in all.as_array().unwrap() {
            let mut item = one["item"].clone();
            item["type"] = "expression".into();
            let mut list = vec![item];
            list.extend(one["item"]["list"].as_array().into_iter().flatten().map(|l| json!({ "type": "expression", "latex": l, "hidden": true })));
            let mut paper = json!({ "viewport": { "xmin": -5, "xmax": 15, "ymin": -5, "ymax": 10 } });
            one["item"]["graph"].as_object().into_iter().flatten().for_each(|(k, v)| paper[k] = v.clone());
            let mut g = Graph::load(&json!({ "expressions": { "list": list }, "graph": paper }), size).unwrap();
            let v = g.viewport;
            let unit = [size.0 / (v[1] - v[0]), size.1 / (v[3] - v[2])];
            // how far a place is from a line, in pixels
            let far = |p: P, line: &[P]| line.windows(2).filter(|s| !s[0][0].is_nan() && !s[1][0].is_nan()).map(|s| {
                let [a, b, p] = [s[0], s[1], p].map(|q| [q[0] * unit[0], q[1] * unit[1]]);
                let (d, e) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
                let k = ((d[0] * e[0] + d[1] * e[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-300)).clamp(0.0, 1.0);
                (e[0] - k * d[0]).hypot(e[1] - k * d[1])
            }).fold(f64::INFINITY, f64::min);
            let points = |l: &Json| -> Vec<P> { l.as_array().unwrap().chunks(2).map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect() };
            let seen = |p: &&P| p[0] >= v[0] && p[0] <= v[1] && p[1] >= v[2] && p[1] <= v[3];
            let ends = |l: &[P]| l.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |e, p| [e[0].min(p[0]), e[1].max(p[0])]);
            let mut wrong = vec![];
            let error = g.says(0).error;
            if json!(error) != one["error"] {
                wrong.push(format!("says {error:?}"));
            }
            let theirs = one["plots"].as_array().cloned().unwrap_or_default();
            let ours: Vec<Plot> = g.plots(0).into_iter().filter(|p| !matches!(p, Plot::Density { line, .. } if line.is_empty())).collect();
            let none = |p: &Json| p.as_object().unwrap().values().all(|v| v.as_array().is_some_and(|v| v.is_empty()));
            if ours.len() != theirs.len() && !(ours.is_empty() && theirs.iter().all(none)) {
                wrong.push(format!("{} instead of {}", ours.len(), theirs.len()));
            }
            for (p, t) in ours.iter().zip(&theirs) {
                let mut same = |what: &str, a: Json, b: &Json| if !near(&a, b, 1e-6) { wrong.push(format!("{what}: here {a}, Desmos {b}")) };
                match p {
                    Plot::Bars(b) => { let mut b = b.clone(); b.sort_by(|a, b| a.partial_cmp(b).unwrap()); same("bars", json!(b), &t["bars"]) }
                    Plot::Dots(d) => { let mut d = d.clone(); d.sort_by(|a, b| a.partial_cmp(b).unwrap()); same("dots", json!(d), &t["dots"]) }
                    Plot::Box { marks, outliers, offset, breadth, upright } => same("box", json!([marks, offset, breadth, upright, outliers]), &json!([t["marks"], t["offset"], t["breadth"], t["upright"], t["outliers"]])),
                    Plot::Chances { dots, chosen } => {
                        // of those of several, the first 60 are recorded; geodist has one at 0 only inside the range
                        let least = if one["item"]["latex"].as_str().unwrap().contains("geodist") { 1.0 } else { f64::NEG_INFINITY };
                        let hollow: Vec<_> = dots.iter().filter(|d| d[0] >= least).take(if chosen.is_some() { usize::MAX } else { 60 }).collect();
                        same("chances", json!(hollow), &t["chances"]);
                        let inside: Option<Vec<_>> = chosen.as_ref().map(|c| dots.iter().zip(c).filter(|d| *d.1).map(|d| d.0).collect());
                        same("chosen", json!(inside), &t["chosen"]);
                    }
                    Plot::Density { line, shaded } => {
                        let pieces: Vec<Vec<P>> = t["line"].as_array().unwrap().iter().map(points).collect();
                        let apart = pieces.iter().flatten().filter(seen).map(|p| far(*p, line)).fold(0.0, f64::max);
                        let gone = line.iter().filter(seen).map(|p| pieces.iter().map(|l| far(*p, l)).fold(f64::INFINITY, f64::min)).fold(0.0, f64::max);
                        if apart > 1.0 || gone > 2.0 {
                            wrong.push(format!("line {apart} pixels away, {gone} the other way"));
                        }
                        if shaded.is_empty() != t["shaded"].is_null() {
                            wrong.push(format!("{} areas, Desmos {}", shaded.len(), t["shaded"]));
                        } else if let Some(s) = shaded.first() {
                            let theirs = points(&t["shaded"]);
                            let (a, b) = (ends(s), ends(&theirs));
                            if (a[0] - b[0]).abs() > 1e-3 || (a[1] - b[1]).abs() > 1e-3 || theirs.iter().filter(seen).any(|p| far(*p, s) > 1.0) {
                                wrong.push(format!("area {a:?} Desmos {b:?}"));
                            }
                        }
                    }
                    Plot::Column { .. } => {}
                }
            }
            if !wrong.is_empty() {
                bad.push(format!("{}\n      {}", one["item"], wrong.join("\n      ")));
            }
        }
        assert!(bad.is_empty(), "{} of {} differ:\n{}", bad.len(), all.as_array().unwrap().len(), bad.join("\n"));
    }

    /// tests/rows.json: what the real Desmos writes below formulas: tests, statistics, distributions, regressions, matrices
    #[test]
    fn below_formulas_as_in_desmos() {
        use crate::shown::{Below, Tested};
        let graphs: Json = serde_json::from_str(include_str!("../tests/rows.json")).unwrap();
        let plain = |l: &str| [("\\mathrm{undefined}", "undefined"), ("\\times 10^{", "×10"), ("\\chi^{2}", "χ2"), ("\\mu", "μ"), ("\\infty", "∞"), ("\\degree", "°"), ("-", "−"), ("^{", ""), ("_{", ""), ("}", "")].iter().fold(l.to_string(), |l, (a, b)| l.replace(a, b));
        let (mut bad, mut count) = (vec![], 0);
        for one in graphs.as_array().unwrap() {
            let mut list = one["list"].as_array().unwrap().clone();
            for (i, e) in list.iter_mut().enumerate() {
                (e["type"], e["id"]) = ("expression".into(), i.to_string().into());
            }
            let mut state = json!({ "expressions": { "list": list }, "graph": { "viewport": {} } });
            crate::versions::opened(&mut state);
            let mut g = Graph::load(&state, (1000.0, 600.0)).unwrap();
            for (i, theirs) in one["below"].as_array().unwrap().iter().enumerate().filter(|b| !b.1.is_null()) {
                count += 1;
                let e = g.items[i].json.clone();
                let lines = |l: &[(String, String)], with: &str| l.iter().map(|(a, b)| format!("{a}{with}{b}")).collect::<Vec<_>>().join(" ");
                let tested = |t: &Tested| {
                    let of = |v: &str| if v.contains("undefined") { format!(" {v}") } else { v.to_string() };
                    [t.p.trim_start_matches('=').to_string()].into_iter().chain(t.freedom.clone()).chain([format!("{}={}", t.score.0, of(&t.score.1))]).collect::<Vec<_>>().join(" ")
                };
                let ours = match g.below(i, 15) {
                    Below::Nothing => String::new(),
                    Below::Words(w) => w,
                    Below::Values(v, n) => if n == 1 { v[0].clone() } else { format!("{} {n} element list", v.join("")) },
                    Below::Matrix(rows) => format!("{}{} × {}", rows.concat().concat(), rows.len(), rows[0].len()),
                    Below::Interval(ends) => ends.join(" "),
                    Below::Test(t) => tested(&t),
                    Below::Sample { interval, test, against, .. } => {
                        let against = if e["inference"]["significance"]["show"] == true { against } else { String::new() };
                        interval.into_iter().flatten().chain([against]).chain(test.iter().map(tested)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
                    }
                    Below::Counts { test, totals_differ, .. } => [if totals_differ { "Expected and observed totals don't match.".into() } else { String::new() }, test.iter().map(tested).collect()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" "),
                    Below::Stats { lines: all, five, marks } => lines(&all, " ") + &if e["showSummary"] == true { let mut m = marks; m.dedup(); format!(" {} {}", m.join(" "), lines(&five, " ")) } else { String::new() },
                    Below::Spread { summary, sample, range } => {
                        let range = range.map(|r| format!("{} {}", if e["cdf"]["min"].is_null() && e["cdf"]["max"].is_null() { format!("P({}≤x≤{})", r.usual[0], r.usual[1]) } else { if r.turned { "P≥" } else { "P≤" }.into() }, r.chance.unwrap_or_default()));
                        let more = if e["showSummary"] == true { lines(&[summary, sample].concat(), " ") } else { String::new() };
                        [range.unwrap_or_default(), more].join(" ").trim().to_string()
                    }
                    Below::Fit { parameters, statistics, .. } => [lines(&parameters, "="), lines(&statistics, "=")].join(" ").trim().to_string(),
                };
                let inputs = g.inputs(i).iter().map(|(n, usual)| usual.map_or(n.to_string(), |u| format!("{n}={u}"))).collect::<Vec<_>>().join(" ");
                let mut wanted = theirs[0].as_str().unwrap().to_string();
                if let Below::Fit { .. } = g.below(i, 15) {
                    wanted.truncate(wanted.rfind(' ').unwrap_or(0)); // e1: the list gives it a name
                }
                let ours = plain(&ours);
                if ours.is_empty() && matches!(g.value_shown(i), Some((crate::value::Ty::Num | crate::value::Ty::Nums, _))) {
                    continue; // a number or a list of them: the list writes those itself
                }
                if ours != wanted || json!(inputs) != theirs[1] {
                    bad.push(format!("{}\n      here   {ours} [{inputs}]\n      Desmos {wanted} [{}]", e["latex"], theirs[1].as_str().unwrap()));
                }
            }
        }
        assert!(bad.is_empty(), "{} of {count} differ:\n{}", bad.len(), bad.join("\n"));
    }

    /// a cell that is typed or dragged gives what a graph loaded with that cell gives, for all that reads the table
    #[test]
    fn written_cells_are_as_loaded_ones() {
        let graph = |x: &[&str], y: &[&str]| json!({ "expressions": { "list": [
            { "type": "table", "id": "1", "columns": [
                { "id": "2", "latex": "x_1", "values": x }, { "id": "3", "latex": "y_1", "values": y }, { "id": "4", "latex": "x_1^2+a", "values": [] }] },
            { "type": "expression", "id": "5", "latex": "a=2" },
            { "type": "expression", "id": "6", "latex": "\\operatorname{total}(y_1)" },
            { "type": "expression", "id": "7", "latex": "y_1~mx_1+b" },
            { "type": "expression", "id": "8", "latex": "m+b" },
            { "type": "expression", "id": "9", "latex": "f(3)" },
            { "type": "expression", "id": "10", "latex": "f(x)=x+y_1[1]" },
            { "type": "expression", "id": "11", "latex": "(x_1,y_1)" }] }, "graph": { "viewport": {} } });
        let load = |x: &[&str], y: &[&str]| Graph::load(&graph(x, y), (1000.0, 600.0)).unwrap();
        let all = |g: &mut Graph| {
            let mut out: Vec<String> = (0..g.items.len()).map(|i| format!("{:?} {:?}", g.says(i).error, g.value_shown(i))).collect();
            out.push(format!("{:?} {:?}", g.table_says(0), g.table_plots(0)));
            out
        };
        let (x, y) = (["1", "2", "3", "4"], ["2", "3", "5", "9"]);
        let mut g = load(&x, &y);
        all(&mut g);
        for (k, row, text) in [(1, 0, "7"), (1, 2, "a+1"), (0, 3, "\\frac{9}{2}"), (1, 3, ""), (1, 3, "9"), (0, 1, "2+"), (0, 1, "2"), (1, 4, "11"), (0, 4, "6"), (1, 1, "q"), (1, 1, "3")] {
            g.write_cell(0, k, row, text);
            let mut columns = [0, 1].map(|k| g.column_json(0, k)["values"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect::<Vec<_>>());
            let of = |c: &Vec<String>| c.clone();
            let [x, y] = [of(&columns[0]), of(&columns[1])];
            assert_eq!(columns[k][row], text);
            columns[k][row].clear();
            let mut fresh = load(&x.iter().map(|s| &s[..]).collect::<Vec<_>>(), &y.iter().map(|s| &s[..]).collect::<Vec<_>>());
            assert_eq!(all(&mut g), all(&mut fresh), "after {text:?} in column {k}, row {row}");
        }
        g.move_cell(0, 1, 0, 2.5);
        assert_eq!(g.column_json(0, 1)["values"][0], "2.5");
        let mut moved = load(&["1", "2", "\\frac{9}{2}", "4", "6"], &["2.5", "3", "a+1", "9", "11"]);
        moved.write_cell(0, 0, 2, "3");
        moved.write_cell(0, 0, 3, "\\frac{9}{2}");
        assert_eq!(all(&mut g), all(&mut moved));
    }

    /// tests/together.json: small graphs with tables and regressions, and what the real Desmos said of each of their items.
    /// TOGETHER: another file to compare with instead
    #[test]
    fn tables_and_regressions_as_in_desmos() {
        let file = std::env::var("TOGETHER").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/together.json").into());
        std::thread::Builder::new().stack_size(512 << 20).spawn(|| compare_graphs(file, 1e-6)).unwrap().join().unwrap();
    }
    /// tests/edges.json: infinity, comparisons, recursion, sliders, scope, points in space, tones ...; made with tools/cases.mjs.
    /// "differs": known not to be the same
    #[test]
    fn edges_as_in_desmos() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/edges.json").to_string();
        std::thread::Builder::new().stack_size(512 << 20).spawn(|| compare_graphs(file, 1e-6)).unwrap().join().unwrap();
    }
    /// tests/chance.json: random numbers in formulas, loops, sums, functions, actions, tables and sliders, the same to the last digits
    #[test]
    fn chance_as_in_desmos() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/chance.json").to_string();
        std::thread::Builder::new().stack_size(512 << 20).spawn(|| compare_graphs(file, 1e-14)).unwrap().join().unwrap();
    }
    /// what clicks and ticks drew in Desmos: each action has a number, the first is 1, whatever does it
    #[test]
    fn chance_in_actions() {
        let r = "\\operatorname{random}\\left(\\right)";
        let item = |id: &str, latex: String| json!({ "type": "expression", "id": id, "latex": latex });
        let load = |state: Json| Graph::load(&state, (1000.0, 600.0)).unwrap_or_else(|e| panic!("{e}"));
        let read = |g: &mut Graph, i: usize| { let d = g.items[i].def.unwrap(); g.fresh(d); print::to_json(&g.defs[d as usize].val) };
        const SEED: &str = "0123456789abcdef0123456789abcdef";
        let near = |a: Json, b: f64| assert!((a.as_f64().unwrap() - b).abs() < 1e-14, "{a} {b}");
        let mut g = load(json!({ "randomSeed": SEED, "graph": {}, "expressions": { "list": [item("1", "a=0".into()), item("2", format!("a\\to {r}")), item("3", "n=0".into()), item("4", "n\\to n+1".into())] } }));
        for (k, want) in [(1, 0.8695377251646537), (1, 0.5043376964940969), (3, 0.5043376964940969), (1, 0.01500747217814924), (3, 0.01500747217814924), (3, 0.01500747217814924), (1, 0.3467326756737287)] {
            let d = g.items[k].def.unwrap();
            assert!(g.run_action(d).error.is_none());
            near(read(&mut g, 0), want);
        }
        let mut g = load(json!({ "randomSeed": SEED, "graph": {}, "expressions": { "list": [item("1", "a=0".into()), item("3", "b=0".into()), item("4", "L=\\left[\\right]".into())],
            "ticker": { "handlerLatex": format!("a\\to {r},b\\to {r},L\\to \\operatorname{{random}}\\left(2\\right)"), "minStepLatex": "0" } } }));
        g.event = 7; // so many had been done in the page
        for (a, b, l) in [(0.2759120771474738, 0.8980405131814347, [0.6830164020074004, 0.9182140192106448]), (0.2518921240410247, 0.7444109480817933, [0.004148719103170384, 0.16048065624030416])] {
            g.tick(50.0);
            near(read(&mut g, 0), a);
            near(read(&mut g, 1), b);
            let list = read(&mut g, 2);
            (0..2).for_each(|k| near(list[k].clone(), l[k]));
        }
    }
    /// tests/table.json: every operator and function with every kind of value, and matrices; made with tools/cases.mjs
    #[test]
    fn table_as_in_desmos() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/table.json").to_string();
        std::thread::Builder::new().stack_size(512 << 20).spawn(|| compare_graphs(file, 1e-6)).unwrap().join().unwrap();
    }
    /// tests/integrals.json: integrals with what the real Desmos said: "same" to the last bits, "close" to 8 digits, "differs" where Desmos
    /// itself is off (it halves the way 30 times at most) or both miss a narrow hill
    #[test]
    fn integrals_as_in_desmos() {
        let all: Json = serde_json::from_str(include_str!("../tests/integrals.json")).unwrap();
        let mut g = Graph::load(&json!({ "expressions": { "list": [] }, "graph": { "viewport": {} } }), (1000.0, 600.0)).unwrap();
        let number = |v: &Json| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()));
        let mut bad = vec![];
        for row in all.as_array().unwrap() {
            let within = match row[2].as_str() { Some("same") => 4e-16, Some("close") => 1e-8, _ => continue };
            let ours = g.eval(row[0].as_str().unwrap()).map_or_else(|e| json!(e), |v| print::to_json(&v.0));
            let ok = number(&ours).zip(number(&row[1])).is_some_and(|(a, b)| a == b || a.is_nan() && b.is_nan() || (a - b).abs() <= within * b.abs());
            if !ok {
                bad.push(format!("{}: here {ours}, Desmos {}", row[0], row[1]));
            }
        }
        assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    }
    /// tests/exact.json: definitions, and formulas with what the real Desmos said of them, the same to the last bit: where it counts in
    /// fractions and where in floats
    #[test]
    fn exact_as_in_desmos() {
        let all: Json = serde_json::from_str(include_str!("../tests/exact.json")).unwrap();
        let list: Vec<Json> = all["given"].as_array().unwrap().iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l })).collect();
        let mut g = Graph::load(&json!({ "expressions": { "list": list }, "graph": { "viewport": {} } }), (1000.0, 600.0)).unwrap();
        let mut bad = vec![];
        fn same(a: &Json, b: &Json) -> bool {
            match (a, b) {
                (Json::Array(a), Json::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
                (a, b) => a.as_f64().zip(b.as_f64()).map_or(a == b, |(a, b)| a == b),
            }
        }
        for row in all["said"].as_array().unwrap() {
            let latex = row[0].as_str().unwrap();
            let ours = g.eval(latex).map_or_else(|e| json!(e), |v| print::to_json(&v.0));
            if !same(&ours, &row[1]) {
                bad.push(format!("{latex}: here {ours}, Desmos {}", row[1]));
            }
        }
        assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    }
    fn compare_graphs(file: String, close: f64) {
        let graphs: Json = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let (mut bad, mut count) = (vec![], 0);
        for one in graphs.as_array().unwrap() {
            let mut list = one["list"].as_array().unwrap().clone();
            for (i, e) in list.iter_mut().enumerate() {
                e["id"] = i.to_string().into();
            }
            let mut paper = json!({ "viewport": {} });
            for (k, v) in one["settings"].as_object().unwrap() {
                paper[k] = v.clone();
            }
            let mut g = match Graph::load(&json!({ "expressions": { "list": list }, "graph": paper, "randomSeed": one["seed"], "includeFunctionParametersInRandomSeed": one["state"]["includeFunctionParametersInRandomSeed"] }), (1000.0, 600.0)) {
                Ok(g) => g,
                Err(e) => { bad.push(e); continue }
            };
            for (i, p) in one["said"].as_array().unwrap().iter().enumerate().filter(|p| p.1["differs"] != true) {
                count += 1;
                let mut wrong = vec![];
                let mut same = |what: &str, ours: Json, theirs: Json, close: f64| if !near(&ours, &theirs, close) { wrong.push(format!("{what}: here {ours}, Desmos {theirs}")) };
                let says = g.says(i);
                same("says", json!(says.error), p["error"].clone(), 0.0);
                if p["type"].is_number() && p["type"] != 5 {
                    let truth = |v: &Json| json!(v == &json!(1.0));
                    let v = g.value_shown(i).map_or(json!(null), |(ty, v)| {
                        let v = print::to_json(&v);
                        json!([print::code_of(ty), if ty == value::Ty::Cond { truth(&v) } else if ty == value::Ty::Conds { v.as_array().unwrap().iter().map(truth).collect() } else { v }])
                    });
                    same("value", v, json!([p["type"], p["value"]]), close);
                }
                if let Some(columns) = p["columns"].as_array() {
                    let says = g.table_says(i);
                    let plotted = !g.table_plots(i).is_empty();
                    for (k, c) in columns.iter().enumerate() {
                        let s = &says[k];
                        same(&format!("header {k}"), json!(s.error), c["error"].clone(), 0.0);
                        let cells: Vec<&Option<String>> = s.cells.iter().rev().skip_while(|c| c.is_none()).collect::<Vec<_>>().into_iter().rev().collect();
                        same(&format!("cells {k}"), json!(cells), c["cells"].clone(), 0.0);
                        same(&format!("shown {k}"), json!(s.shown), c["shown"].clone(), 0.0);
                        same(&format!("computed {k}"), json!(s.computed), c["computed"].clone(), 0.0);
                        if k > 0 && c["values"].as_array().is_some_and(|v| !v.is_empty()) {
                            same(&format!("plotted {k}"), json!(plotted), c["plotted"].clone(), 0.0);
                        }
                    }
                }
                if p["fit"].is_object() {
                    let d = g.items[i].def.unwrap();
                    let names: Vec<String> = g.fits.get(&d).map_or(vec![], |f| f.params.iter().map(|&n| g.names.list[n as usize].clone()).collect());
                    let Some(value::Data::Fitted(f)) = g.fitted(d).as_deref().cloned() else { continue };
                    let params: serde_json::Map<String, Json> = names.into_iter().zip(&f.params).map(|(n, x)| (n, json!(x))).collect();
                    let ours = json!({ "p": params, "s": f.statistics.iter().map(|s| (s.0.to_string(), json!(s.1))).collect::<serde_json::Map<_, _>>() });
                    if !near_all(&ours, &json!({ "p": p["fit"]["params"], "s": p["fit"]["statistics"] }), 1e-6) {
                        same("fit", ours, json!({ "p": p["fit"]["params"], "s": p["fit"]["statistics"] }), 1e-6);
                    }
                    same("log", json!(f.suggests_log), p["fit"]["log"].clone(), 0.0);
                    same("linear", json!(f.linear), p["fit"]["linear"].clone(), 0.0);
                }
                if !wrong.is_empty() {
                    let l = &g.items[i].json;
                    let l = if l["columns"].is_array() { l["columns"].as_array().unwrap().iter().map(|c| format!("{}: {}", c["latex"], c["values"])).collect::<Vec<_>>().join("; ") } else { l["latex"].to_string() };
                    bad.push(format!("{l}\n      {}{}", wrong.join("\n      "), if std::env::var("PLACES").is_ok() { format!("\n      at {} {i}", one["name"]) } else { String::new() }));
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
    fn r_is_a_name_and_a_circle() {
        let load = |lines: &[&str]| {
            let list: Vec<Json> = lines.iter().enumerate().map(|(k, l)| serde_json::json!({ "type": "expression", "id": k.to_string(), "latex": l })).collect();
            Graph::load(&serde_json::json!({ "expressions": { "list": list }, "graph": { "viewport": {} } }), (1000.0, 600.0)).unwrap()
        };
        // what desmos.com says: its value, and whether it is drawn
        for (lines, values, drawn) in [
            (&["r=8", "a=r+1"][..], &["8", "9"][..], &[true, false][..]),
            (&["b=2", "r=b", "a=r"], &["2", "2", "2"], &[false, true, false]),
            (&["r=[1,2]", "a=r[1]"], &["[1,2]", "1"], &[true, false]),
            (&["r=1", "r=2"], &["1", "2"], &[true, true]),
            (&["r=1", "x^2+y^2=r^2"], &["1", ""], &[true, true]),
            (&["r=1", "r>2"], &["1", ""], &[true, true]),
            (&["r=2\\theta", "a=r+1"], &["", ""], &[true, true]),
            (&["r=x", "a=r"], &["", ""], &[true, true]),
            (&["a=z^2", "b=a+1", "y=a"], &["", "", ""], &[true, true, true]),
            (&["a=y^2", "c=x+y"], &["", ""], &[true, false]),
            (&["a=[1,2]z", "p=(z,1)"], &["", ""], &[false, false]),
        ] {
            let mut g = load(lines);
            for i in 0..lines.len() {
                assert_eq!(g.says(i).error, None, "{lines:?} {i}");
                assert_eq!(g.value_shown(i).map_or(String::new(), |v| crate::print::short(&v.1).replace(".0", "").replace(' ', "")), values[i], "{lines:?} {i}");
                assert_eq!(g.items[i].curve.is_some(), drawn[i], "{lines:?} {i}");
            }
        }
        // r=x is the line a=x is
        assert_eq!(load(&["r=x"]).items[0].curve.as_ref().map(|c| c.shape), Some(crate::curves::Shape::Up));
        let mut g = load(&["r=8", "a=r"]);
        assert!(g.slider(0).is_some_and(|s| s.now == 8.0 && s.def != u32::MAX));
        let mut g = load(&["r=1", "r=2", "a=r"]);
        assert!(g.says(2).error.unwrap().starts_with("You've defined 'r' in more than one place."));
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
        assert_eq!(on("r=-2", &|x, y| x.hypot(y) - 2.0), 1);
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
