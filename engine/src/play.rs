//! Carrying out: actions, ticks, clicks, and scripts of them (`play`).
use crate::graph::Graph;
use crate::parse::Name;
use crate::print::{as_written, from_json, latex, to_json};
use crate::value::{Ty, Val};
use serde_json::{json, Map, Value as Json};
use std::rc::Rc;
use web_time::Instant;

pub struct Done {
    /// what was written, as Desmos would write it into the formulas
    pub writes: Vec<(Name, Val, bool)>,
    pub error: Option<Rc<str>>,
}

impl Done {
    /// says whose error it is
    fn of(self, who: impl FnOnce() -> String) -> Done {
        Done { error: self.error.map(|e| format!("{} is in error: {e}", who()).into()), ..self }
    }
}
impl crate::graph::Item {
    /// as a message speaks of it: by its place in the list and its first words
    fn called(&self, i: usize) -> String {
        let text = ["latex", "name", "title"].iter().find_map(|k| self.json[*k].as_str()).unwrap_or("").replace("\\left", "").replace("\\right", "");
        let short: String = text.chars().take(40).collect();
        format!("item {}{}", i + 1, if text.is_empty() { String::new() } else { format!(" ({short}{})", if short.len() < text.len() { "..." } else { "" }) })
    }
}

impl Graph {
    /// one step of the ticker, `dt` milliseconds after the last
    pub fn tick(&mut self, dt: f64) -> Done {
        let Some(t) = self.ticker else { return Done { writes: vec![], error: None } };
        self.now += 1;
        self.set_value(self.dt, Val::Num(crate::print::literal_or_float(dt)), Ty::Num);
        self.carry_out(t).of(|| "the ticker".into())
    }

    /// the time to the next tick on a screen that draws 60 times a second, in whole milliseconds: the picture nearest to the least step
    /// takes it (measured: 24 ms and less give 17, 26 to 40 give 33, 42 to 55 give 50)
    pub fn next_step(&mut self) -> f64 {
        const FRAME: f64 = 1000.0 / 60.0;
        ((self.least_step() / FRAME).round().max(1.0) * FRAME).round()
    }

    /// which definitions a slow tick spent its time on (each with what it needed itself)
    fn say_slow(&mut self, work: f64) {
        if work >= self.slow {
            let mut all: Vec<usize> = (0..self.defs.len()).filter(|&d| self.defs[d].runs > 0).collect();
            all.sort_by_key(|&d| std::cmp::Reverse(self.defs[d].spent));
            let top: Vec<String> = all.iter().take(8).map(|&d| format!("{} {:.2}", self.names.list[d].trim(), self.defs[d].spent as f64 / 1e6)).collect();
            eprintln!("a tick of {work:.2} ms: compiling {:.2}, {} definitions: {}", self.compiling, all.len(), top.join(", "));
        }
        self.compiling = 0.0;
        for d in &mut self.defs {
            (d.spent, d.runs) = (0, 0);
        }
    }

    /// bring everything on the screen up to date; how long that took, in milliseconds
    pub fn screen(&mut self) -> f64 {
        let start = Instant::now();
        for i in 0..self.items.len() {
            self.show(i);
        }
        start.elapsed().as_secs_f64() * 1e3
    }

    /// the shortest time between two ticks the graph asks for, in milliseconds
    pub fn least_step(&mut self) -> f64 {
        let Some(m) = self.min_step else { return 0.0 };
        self.fresh(m);
        let x = self.defs[m as usize].val.num().v();
        if x > 0.0 { x } else { 0.0 }
    }

    /// a click at a point of the graph: what it landed on (item and element, from 1) and what that did
    pub fn click(&mut self, x: f64, y: f64) -> (Option<(usize, u32)>, Done) {
        let Some((i, index)) = self.hit(x, y) else { return (None, Done { writes: vec![], error: None }) };
        (Some((i, index)), self.click_on(i, index))
    }
    /// a click on an element (from 1) of an item that can be clicked, as `hit` says it
    pub fn click_on(&mut self, i: usize, index: u32) -> Done {
        let d = self.items[i].parts.iter().find(|p| p.0 == "click").unwrap().1;
        self.now += 1;
        self.set_value(self.index, Val::Num(crate::num::int(index as usize)), Ty::Num);
        let done = self.carry_out(d);
        self.set_value(self.index, Val::Num(crate::num::NAN), Ty::Num);
        done.of(|| format!("a click on {}", self.items[i].called(i)))
    }

    /// the action an item is
    pub fn run_action(&mut self, d: Name) -> Done {
        self.now += 1;
        let i = self.defs[d as usize].item;
        self.carry_out(d).of(|| self.items.get(i).map_or("the action".into(), |x| x.called(i)))
    }

    /// the graph as it stands: what was written is in its formulas, as Desmos would save it
    pub fn state(&self, loaded: &Json) -> Json {
        let mut out = loaded.clone();
        for (d, def) in self.defs.iter().enumerate() {
            if self.columns.contains(&(d as u32)) {
                continue;
            }
            if let Some(e) = out["expressions"]["list"].get_mut(def.item).filter(|_| def.fixed) {
                e["latex"] = json!(format!("{}={}", self.names.list[d], latex(&def.val)));
            }
        }
        for (i, item) in self.items.iter().enumerate().filter(|i| i.1.kind == crate::graph::Kind::Table) {
            for k in 0..item.columns.len() {
                out["expressions"]["list"][i]["columns"][k] = self.column_json(i, k);
            }
        }
        out
    }

    /// everything an action sets is worked out from the values before it, then written at once
    fn carry_out(&mut self, d: u32) -> Done {
        let writes = match self.act_of(d) {
            Ok(w) => w,
            Err(e) => {
                self.event += 1;
                return Done { writes: vec![], error: Some(e) };
            }
        };
        self.now += 1;
        self.event += 1;
        let mut out = Vec::with_capacity(writes.len());
        for w in writes {
            let (v, ty) = as_written(w.value.clone());
            self.set_value(w.name, v, ty);
            out.push((w.name, w.value, w.drawn));
        }
        Done { writes: out, error: None }
    }
}

/// {"name": "latex"}: each worked out from the values before
pub fn set(g: &mut Graph, all: &Json) -> Result<(), String> {
    let mut new = vec![];
    for (name, l) in all.as_object().ok_or("\"set\" wants {\"name\": \"formula\"}")? {
        let n = g.names.find(name).filter(|&n| (n as usize) < g.defs.len()).ok_or(format!("the graph has no {name}"))?;
        let l = l.as_str().map(String::from).unwrap_or_else(|| l.to_string());
        new.push((n, g.eval(&l)?));
    }
    g.now += 1;
    for (n, (v, ty)) in new {
        g.set_value(n, v, ty);
    }
    Ok(())
}
/// [x, y] or a formula for the point
pub fn place(g: &mut Graph, p: &Json) -> Result<[f64; 2], String> {
    Ok(match p {
        Json::Array(p) => [p[0].as_f64().unwrap_or(f64::NAN), p[1].as_f64().unwrap_or(f64::NAN)],
        p => match g.eval(p.as_str().ok_or("\"click\" wants [x, y] or a formula")?)?.0 {
            Val::Point(p) => [p[0].v(), p[1].v()],
            _ => return Err(format!("{p} is no point")),
        },
    })
}
fn give(g: &mut Graph, all: &Json) -> Result<(), String> {
    if let Some(all) = all.as_object().filter(|a| !a.is_empty()) {
        g.now += 1;
        for (name, v) in all {
            let n = g.names.find(name).ok_or(format!("the graph has no {name}"))?;
            let Some((ty, v)) = from_json(v["type"].as_u64().unwrap_or(0), &v["value"]) else { continue };
            g.set_value(n, v, ty);
        }
    }
    Ok(())
}

fn near(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Array(a), Json::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a, b)),
        (Json::Number(a), Json::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs())
        }
        (a, b) => a == b,
    }
}

/// how a run went beside what Desmos did in the same one (tools/record.mjs)
#[derive(Default)]
struct Check {
    steps: usize,
    writes: usize,
    exact: usize,
    close: usize,
    drawn: usize,
    clicks: usize,
    wrong: Vec<String>,
}

impl Check {
    fn step(&mut self, g: &mut Graph, at: usize, step: &Json, hit: Option<(usize, u32)>, done: &Done) -> Result<(), String> {
        self.steps += 1;
        if step["click"].is_array() {
            self.clicks += 1;
            let ours = hit.map(|(i, k)| (g.items[i].id.clone(), k as u64));
            let theirs = step["hit"]["id"].as_str().map(|id| (id.to_string(), step["hit"]["index"].as_u64().unwrap_or(1)));
            if ours != theirs {
                self.wrong.push(format!("step {at}: the click landed on {ours:?}, in Desmos on {theirs:?}"));
            }
        }
        if let Some(e) = &done.error {
            self.wrong.push(format!("step {at}: {e}"));
        }
        let theirs: Map<String, Json> = step["writes"].as_object().cloned().unwrap_or_default();
        let mut again = vec![];
        for (n, v, drawn) in &done.writes {
            let name = &g.names.list[*n as usize];
            let Some(text) = theirs.get(name).and_then(|t| t.as_str()) else {
                self.wrong.push(format!("step {at}: sets {name}, Desmos doesn't"));
                continue;
            };
            self.writes += 1;
            if text == latex(v) {
                self.exact += 1;
                continue;
            }
            let theirs = g.eval(text)?;
            let ours = as_written(v.clone());
            if *drawn {
                self.drawn += 1;
                again.push((*n, theirs));
            } else if ours.1 == theirs.1 && near(&to_json(&ours.0), &to_json(&theirs.0)) {
                self.close += 1;
                if g.watch {
                    eprintln!("step {at}: {} {:.90} / {text:.90}", g.names.list[*n as usize], latex(v));
                }
            } else {
                let name = g.names.list[*n as usize].clone();
                self.wrong.push(format!("step {at}: {name} gets {:.150}, in Desmos {text:.150}", latex(v)));
                again.push((*n, theirs));
            }
        }
        for (name, text) in &theirs {
            let n = g.names.find(name).ok_or(format!("the graph has no {name}"))?;
            if !done.writes.iter().any(|w| w.0 == n) {
                self.wrong.push(format!("step {at}: does not set {name}, Desmos does: {:.100}", text.as_str().unwrap_or("")));
                again.push((n, g.eval(text.as_str().unwrap_or(""))?));
            }
        }
        // from here on with Desmos's values: one difference is told once
        if !again.is_empty() {
            g.now += 1;
            for (n, (v, ty)) in again {
                g.set_value(n, v, ty);
            }
        }
        Ok(())
    }
}

/// How long the steps of a script take, scene by scene. A step is the tick or click itself, then what is on the screen afterwards.
#[derive(Default)]
pub struct Clock {
    pub scenes: Vec<Scene>,
    /// with the list of the graph's items beside it: how long that takes
    pub desk: Option<crate::desk::Desk>,
}
#[derive(Default)]
pub struct Scene {
    pub name: String,
    pub runs: Vec<Run>,
}
#[derive(Default)]
pub struct Run {
    /// milliseconds: (work, screen)
    pub ticks: Vec<(f64, f64)>,
    pub clicks: Vec<(f64, f64)>,
    /// the list of the items brought up to date, after ticks and clicks
    pub lists: Vec<f64>,
    /// time in the graph
    pub played: f64,
}

impl Clock {
    /// a step was done: the list after it
    fn list(&mut self, g: &mut Graph) {
        let Some(d) = &mut self.desk else { return };
        let start = Instant::now();
        d.update(g);
        let ms = start.elapsed().as_secs_f64() * 1e3;
        // what a card would have taken
        d.side().patches.clear();
        if let Some(r) = self.scenes.last_mut().and_then(|s| s.runs.last_mut()) {
            r.lists.push(ms);
        }
    }
    fn scene(&mut self, name: &str) {
        let at = self.scenes.iter().position(|s| s.name == name).unwrap_or_else(|| {
            self.scenes.push(Scene { name: name.into(), runs: vec![] });
            self.scenes.len() - 1
        });
        let mut s = self.scenes.remove(at);
        s.runs.push(Run::default());
        self.scenes.push(s);                                                   // the last one is the one that runs
    }
    pub fn tell(&self) {
        println!("{:12} {:>5} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9} {:>10} {:>10}", "scene", "ticks", "median ms", "worst ms", "of it", "of it", "a click", "worst", "all work", "in the");
        println!("{:12} {:>5} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9} {:>10} {:>10}", "", "a run", "tick", "tick", "action", "screen", "median", "click", "a run, ms", "graph, ms");
        for s in &self.scenes {
            if s.name.is_empty() {
                continue;
            }
            let sorted = |f: &dyn Fn(&Run) -> Vec<f64>| { let mut v: Vec<f64> = s.runs.iter().flat_map(f).collect(); v.sort_by(f64::total_cmp); v };
            let (mid, last) = (|v: &[f64]| v.get(v.len() / 2).copied().unwrap_or(0.0), |v: &[f64]| v.last().copied().unwrap_or(0.0));
            let ticks = sorted(&|r| r.ticks.iter().map(|t| t.0 + t.1).collect());
            let clicks = sorted(&|r| r.clicks.iter().map(|t| t.0 + t.1).collect());
            let (work, screen) = (sorted(&|r| r.ticks.iter().map(|t| t.0).collect()), sorted(&|r| r.ticks.iter().map(|t| t.1).collect()));
            let total = sorted(&|r| vec![r.ticks.iter().chain(&r.clicks).map(|t| t.0 + t.1).sum()]);
            println!("{:12} {:5} {:9.3} {:9.3} {:9.3} {:9.3} {:9.3} {:9.3} {:10.1} {:10.0}", s.name, ticks.len() / s.runs.len(), mid(&ticks), last(&ticks), mid(&work), mid(&screen), mid(&clicks), last(&clicks),
                mid(&total), mid(&sorted(&|r| vec![r.played])));
        }
        if self.desk.is_some() {
            println!("\nthe list beside the graph, brought up to date after each step");
            println!("{:12} {:>9} {:>9}", "scene", "median ms", "worst ms");
            for s in self.scenes.iter().filter(|s| !s.name.is_empty()) {
                let mut all: Vec<f64> = s.runs.iter().flat_map(|r| r.lists.iter().copied()).collect();
                all.sort_by(f64::total_cmp);
                println!("{:12} {:9.3} {:9.3}", s.name, all.get(all.len() / 2).unwrap_or(&0.0), all.last().unwrap_or(&0.0));
            }
        }
    }
}

/// Run a script: [{"tick": 16}, {"click": [1, 2]}, {"set": {"a": "5"}}, ...], or a run recorded from Desmos, which is then compared step by step.
/// {"tick": 16, "times": 100}, {"tick": "least", "for": 5000} (as often as the graph's minimum step allows at 60 pictures a second, for 5 s),
/// {"tick": 16, "until": "a=5", "most": 1000}, {"click": "P_{lace}"} (a formula for the point).
/// {"scene": "name"}: from here on the time counts for this scene (`bench`); {"scene": ""} for none.
/// {"save": "name"} writes every value to out.name.json.
/// {"show": "m_{oney}"} or {"show": ["m_{oney}", "s_{core}+1"]} prints what these are now.
/// With `each`, one line per step: many ticks are one step, with the last value of each variable they wrote. Returns whether everything agreed.
pub fn play(g: &mut Graph, script: &Json, each: bool, out: Option<&str>, mut clock: Option<&mut Clock>) -> Result<bool, String> {
    let recorded = script["steps"].is_array();
    let steps = if recorded { &script["steps"] } else { script }.as_array().ok_or("a script is a list of steps")?;
    let mut check = Check::default();
    let mut ticks: Vec<f64> = vec![];
    give(g, &script["drawn"])?;
    let short = |v: &Val| latex(v).replace("\\left", "").replace("\\right", "").replace("NaN\\cdot 10^{0}", "undefined");
    for (at, step) in steps.iter().enumerate() {
        let mut line = json!({ "step": step, "writes": {} });
        let mut one = |g: &mut Graph, what: Json, hit: Option<(usize, u32)>, done: Done| -> Result<(), String> {
            if recorded {
                return check.step(g, at, step, hit, &done);
            }
            if each {
                line["step"] = what;
                for w in &done.writes {
                    line["writes"][&g.names.list[w.0 as usize]] = json!(short(&w.1));
                }
                if let Some((i, k)) = hit {
                    line["hit"] = json!({ "id": g.items[i].id, "index": k });
                }
                if let Some(e) = &done.error {
                    line["error"] = json!(&**e);
                }
            }
            Ok(())
        };
        if !step["tick"].is_null() {
            let asked = step["tick"].as_f64();
            let span = step["for"].as_f64();
            let mut passed = 0.0;
            let until = step["until"].as_str().map(|u| format!("\\left\\{{{u}:1,0\\right\\}}"));
            let most = step["times"].as_u64().or(step["most"].as_u64()).unwrap_or(if until.is_some() || span.is_some() { 10_000 } else { 1 });
            let mut held = until.is_none();
            let mut count = 0;
            for _ in 0..most {
                if let Some(u) = &until {
                    if g.eval(u)?.0.num().v() == 1.0 {
                        held = true;
                        break;
                    }
                }
                if span.is_some_and(|s| passed >= s) {
                    break;
                }
                let dt = asked.unwrap_or_else(|| g.next_step());
                passed += dt;
                let start = Instant::now();
                let done = g.tick(dt);
                let work = start.elapsed().as_secs_f64() * 1e3;
                ticks.push(work);
                if g.watch {
                    g.say_slow(work);
                }
                if let Some(r) = clock.as_mut().and_then(|c| c.scenes.last_mut()).and_then(|s| s.runs.last_mut()) {
                    r.ticks.push((work, g.screen()));
                    r.played += dt;
                }
                if let Some(c) = &mut clock {
                    c.list(g);
                }
                count += 1;
                one(g, json!({ "tick": dt, "times": count }), None, done)?;
            }
            if !held && g.eval(&until.unwrap())?.0.num().v() != 1.0 {
                return Err(format!("step {at}: after {most} ticks still not {}", step["until"]));
            }
        } else if !step["click"].is_null() {
            let p = place(g, &step["click"]).map_err(|e| format!("step {at}: {e}"))?;
            let start = Instant::now();
            let (hit, done) = g.click(p[0], p[1]);
            if let Some(r) = clock.as_mut().and_then(|c| c.scenes.last_mut()).and_then(|s| s.runs.last_mut()) {
                r.clicks.push((start.elapsed().as_secs_f64() * 1e3, g.screen()));
            }
            if let Some(c) = &mut clock {
                c.list(g);
            }
            one(g, json!({ "click": p }), hit, done)?;
        } else if step["set"].is_object() {
            set(g, &step["set"])?;
        } else if !step["show"].is_null() {
            let all = step["show"].as_array().cloned().unwrap_or_else(|| vec![step["show"].clone()]);
            let mut now = Map::new();
            for l in all.iter().map(|l| l.as_str().unwrap_or("")) {
                let v = g.eval(l).map_err(|e| format!("step {at}: {l}: {e}"))?.0;
                now.insert(l.into(), json!(short(&v)));
            }
            println!("{}", json!({ "show": now }));
        } else if let Some(name) = step["scene"].as_str() {
            if let Some(c) = &mut clock {
                g.screen();
                c.scene(name);
            }
        } else if let Some(name) = step["save"].as_str() {
            // as the reference is asked: index 1, dt 16
            let Some(out) = out else { continue };
            g.now += 1;
            g.set_value(g.index, Val::Num(crate::num::ONE), Ty::Num);
            g.set_value(g.dt, Val::Num(crate::num::int(16)), Ty::Num);
            crate::print::values(g, Some(&format!("{}.{name}.json", out.trim_end_matches(".json"))))?;
            g.set_value(g.index, Val::Num(crate::num::NAN), Ty::Num);
        } else if let Some(d) = clock.as_mut().and_then(|c| c.desk.as_mut()) {
            if d.step(g, step)?.is_none() {
                return Err(format!("step {at}: {step} is no step"));
            }
        } else {
            return Err(format!("step {at}: {step} is no step"));
        }
        if each && !recorded && ["tick", "click", "set"].iter().any(|k| !step[*k].is_null()) {
            println!("{line}");
        }
        give(g, &step["drawn"])?;
    }
    ticks.sort_by(f64::total_cmp);
    if clock.is_none() && !ticks.is_empty() {
        eprintln!("{} ticks: median {:.3} ms, worst {:.3} ms", ticks.len(), ticks[ticks.len() / 2], ticks[ticks.len() - 1]);
    }
    if recorded {
        let c = &check;
        println!("{} steps ({} clicks): {} values written, {} the same to the last digit, {} within 1e-9, {} drawn by chance (Desmos's taken); {} differences",
            c.steps, c.clicks, c.writes, c.exact, c.close, c.drawn, c.wrong.len());
        for w in c.wrong.iter().take(40) {
            println!("  {w}");
        }
    }
    Ok(check.wrong.is_empty())
}

/// Where the paper is after a part of a movement: a drag of a third of the paper to the left and back up, or a zoom to a third and out again.
#[cfg(not(target_arch = "wasm32"))]
pub fn moved(what: &str, [l, r, b, t]: [f64; 4], size: (f64, f64), part: f64) -> Option<[f64; 4]> {
    let (w, h) = (r - l, t - b);
    match what {
        "dragged" => {
            let turn = part * std::f64::consts::TAU;
            // whole pixels, as a mouse moves
            let (x, y) = ((turn.sin() * size.0 / 3.0).round() * w / size.0, ((1.0 - turn.cos()) * size.1 / 6.0).round() * h / size.1);
            Some([l + x, r + x, b + y, t + y])
        }
        "zoomed" => {
            let by = 3f64.powf(-(part * std::f64::consts::TAU).sin());
            // about a place beside the middle, as the mouse is
            let (x, y) = (l + w * 0.6, b + h * 0.45);
            Some([x - w * 0.6 * by, x + w * 0.4 * by, y - h * 0.45 * by, y + h * 0.55 * by])
        }
        _ => None,
    }
}

#[cfg(test)]
mod why {
    use super::*;
    #[test]
    fn errors_of_actions() {
        let one = |h: &str, l: &[&str]| {
            let list: Vec<Json> = l.iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l })).collect();
            let mut g = Graph::load(&json!({ "graph": {}, "expressions": { "list": list, "ticker": { "handlerLatex": h } } }), (1000.0, 600.0)).unwrap();
            g.tick(20.0).error.map_or(String::new(), |e| e.to_string())
        };
        assert_eq!(one("b", &["b=a\\to a+c", "a=1"]), "the ticker is in error: Too many variables. Try defining 'c'.");
        assert_eq!(one("f", &["f\\left(x\\right)=a\\to x", "a=1"]), "the ticker is in error: 'f' is a function. Try using parentheses.");
        assert_eq!(one("a\\to a+1", &["a=1"]), "");
        let list = json!([{ "type": "expression", "id": "1", "latex": "a=1" }, { "type": "expression", "id": "2", "latex": "\\left(1,2\\right)", "clickableInfo": { "enabled": true, "latex": "a\\to c" } }]);
        let mut g = Graph::load(&json!({ "graph": {}, "expressions": { "list": list } }), (1000.0, 600.0)).unwrap();
        assert_eq!(&*g.click_on(1, 1).error.unwrap(), "a click on item 2 ((1,2)) is in error: Too many variables. Try defining 'c'.");
    }
    /// what Desmos says to a name nobody has defined, inside {...}: only who comes to it fails
    #[test]
    fn names_nobody_comes_to() {
        let of = |l: &[&str]| {
            let list: Vec<Json> = l.iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l })).collect();
            let mut g = Graph::load(&json!({ "graph": {}, "expressions": { "list": list } }), (1000.0, 600.0)).unwrap();
            let u = g.names.find("u").unwrap();
            match g.kind_of(u) {
                Err(e) => e.text,
                Ok(crate::value::Ty::Action) => match g.act_of(u) { Err(e) => e.to_string(), Ok(w) => w.iter().map(|w| format!("{}={:?} ", g.names.list[w.name as usize], w.value.num().v())).collect() },
                Ok(_) => { g.fresh(u); g.defs[u as usize].failed.as_ref().map_or_else(|| format!("{:?}", g.defs[u as usize].val.num().v()), |f| f.to_string()) }
            }
        };
        let never = "Too many variables. Try defining 'q'.";
        assert_eq!(of(&["a=1", "b=2", "u=\\left\\{a=1:b\\to b+1,b\\to q\\right\\}"]), "b=3.0 ");
        assert_eq!(of(&["a=2", "b=2", "u=\\left\\{a=1:b\\to b+1,b\\to q\\right\\}"]), never);
        assert_eq!(of(&["a=1", "b=2", "u=\\left\\{a=1:b\\to 5,q=1:b\\to 6\\right\\}"]), "b=5.0 ");
        assert_eq!(of(&["a=1", "b=2", "u=\\left(a\\to a+1,b\\to q\\right)"]), never);
        assert_eq!(of(&["b=2", "u=b\\to q"]), never);
        assert_eq!(of(&["a=1", "u=\\left\\{a=1:2,q\\right\\}"]), "2.0");
        assert_eq!(of(&["a=2", "u=\\left\\{a=1:2,q\\right\\}"]), never);
        assert_eq!(of(&["f\\left(k\\right)=k+1", "u=\\left\\{f\\left(1\\right)=2:2,q\\right\\}"]), "2.0");
        assert_eq!(of(&["g\\left(k\\right)=\\left\\{k=1:2,q\\right\\}", "u=g\\left(1\\right)"]), never);
    }
}
