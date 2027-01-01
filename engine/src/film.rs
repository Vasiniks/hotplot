//! A film of a graph: picture after picture, each exactly one step after the last, however long making it takes.
//! It is made of a graph of its own, read from the state of the one that is shown; that one isn't touched.
use crate::desk::Desk;
use crate::graph::Graph;
use crate::value::Ty;
use serde_json::{json, Value as Json};

pub struct Film {
    pub g: Graph,
    pub desk: Desk,
    /// milliseconds since it began, in the graph's own time
    pub time: f64,
}

/// sliders that play go this far at once, in milliseconds (`Desk::at`)
const STRIDE: f64 = 250.0;

impl Film {
    /// `state` as the engine keeps it. `scale`: pixels of the film for one of the graph. `range`: left, right, bottom, top; without it what is seen
    /// now, its width kept and its height as the size wants it
    pub fn new(state: &Json, like: &Graph, (width, height): (u32, u32), scale: f64, range: Option<[f64; 4]>) -> Result<Film, String> {
        if width == 0 || height == 0 || !(scale > 0.0) {
            return Err(format!("a picture can't be {width} x {height} pixels large"));
        }
        let mut state = state.clone();
        if let Some([left, right, bottom, top]) = range {
            if !(right > left && top > bottom && [left, right, bottom, top].iter().all(|v| v.is_finite())) {
                return Err("the range goes from left to right and from bottom to top".into());
            }
            state["graph"]["viewport"] = json!({ "xmin": left, "xmax": right, "ymin": bottom, "ymax": top });
            state["graph"]["squareAxes"] = false.into();
        }
        let mut g = Graph::load(&state, (width as f64 / scale, height as f64 / scale))?;
        g.options = like.options.clone();
        // the next action draws what it would have drawn there
        g.event = like.event;
        let mut desk = Desk::new(&state, &mut g, false);
        desk.shows(&mut g, false, false);
        desk.resize(&mut g, (width, height), scale);
        Ok(Film { g, desk, time: 0.0 })
    }
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub fn step(&mut self, how: &Json) -> Result<Option<String>, String> {
        step(&mut self.g, &mut self.desk, &mut self.time, how)
    }
}

/// What lies between two pictures: {"tick": milliseconds}, {"set": {"a": "1.5"}}, {"act": id or name of an action}, or {} for nothing.
/// An action in error writes nothing, as in the running graph; what is wrong comes back.
pub fn step(g: &mut Graph, desk: &mut Desk, time: &mut f64, how: &Json) -> Result<Option<String>, String> {
    let done = if let Some(ms) = how["tick"].as_f64() {
        let to = *time + ms;
        while *time < to {
            *time = if to - *time > STRIDE { *time + STRIDE } else { to };
            desk.at(g, *time);
        }
        g.tick(ms)
    } else if how["set"].is_object() {
        crate::play::set(g, &how["set"])?;
        return Ok(None);
    } else if let Some(name) = how["act"].as_str() {
        let d = action(g, name).ok_or(format!("the graph has no action {name}"))?;
        g.run_action(d)
    } else {
        return Ok(None);
    };
    Ok(done.error.map(|e| e.to_string()))
}

/// the definition of an action, by the item's id or its name: a_{ct}, act
fn action(g: &Graph, name: &str) -> Option<u32> {
    let is = |d: u32| g.defs[d as usize].ty == Ty::Action && g.defs[d as usize].params.is_none();
    let of = |f: &dyn Fn(&crate::graph::Item, u32) -> bool| g.items.iter().find_map(|i| i.def.filter(|&d| is(d) && f(i, d)));
    of(&|i, _| i.id == name).or_else(|| of(&|_, d| named(g, d, name)))
}
/// a name as it is written in the graph, or as it is read
fn named(g: &Graph, d: u32, name: &str) -> bool {
    let n = &g.names.list[d as usize];
    n == name || word(n) == word(name)
}
/// a_{ct}: act
pub fn word(name: &str) -> String {
    crate::parse::shown_name(name).replace(['_', '{', '}'], "")
}
/// the name of a slider as the graph writes it
#[cfg(not(target_arch = "wasm32"))]
pub fn slider(g: &mut Graph, name: &str) -> Option<String> {
    let all: Vec<u32> = (0..g.items.len()).filter_map(|i| g.slider(i)).map(|s| s.def).filter(|&d| d != u32::MAX).collect();
    all.into_iter().find(|&d| named(g, d, name)).map(|d| g.names.list[d as usize].clone())
}

/// What a film can be made of, for a page that asks: whether something runs by itself, at how many pictures a second it does so on a screen, the sliders and the actions
#[cfg(any(test, target_arch = "wasm32"))]
pub fn things(g: &mut Graph, desk: &Desk) -> Json {
    const FRAME: f64 = 1000.0 / 60.0;
    let own = if g.ticker.is_some() { 60.0 / (g.least_step() / FRAME).round().max(1.0) } else { 60.0 };
    let short = |t: String| if t.chars().count() > 40 { t.chars().take(39).chain(['…']).collect() } else { t };
    let sliders: Vec<Json> = (0..g.listed).filter_map(|i| {
        let s = g.slider(i).filter(|s| s.def != u32::MAX)?;
        let name = &g.names.list[s.def as usize];
        Some(json!({ "name": name, "shown": word(name), "now": s.now, "from": s.from, "to": s.to, "step": s.step }))
    }).collect();
    let actions: Vec<Json> = (0..g.listed).filter_map(|i| {
        let d = g.items[i].def?;
        let def = &g.defs[d as usize];
        if def.ty != Ty::Action || def.params.is_some() || def.error.is_some() {
            return None;
        }
        let name = &g.names.list[d as usize];
        let shown = if name.contains(' ') { short(crate::panel::readable(g.items[i].json["latex"].as_str().unwrap_or("")).replace("\\to ", "\\to").replace("\\to", " → ").replace("\\left", "").replace("\\right", "")) } else { word(name) };
        Some(json!({ "id": g.items[i].id, "shown": shown }))
    }).collect();
    json!({ "ticker": g.ticker.is_some(), "plays": desk.moves(), "own": own, "sliders": sliders, "actions": actions, "range": g.viewport, "space": g.space.is_some(), "size": [g.size.0, g.size.1] })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> Json {
        json!({ "graph": { "viewport": { "xmin": -10, "xmax": 10, "ymin": -6, "ymax": 6 } }, "expressions": {
            "list": [
                { "type": "expression", "id": "1", "latex": "a=0" },
                { "type": "expression", "id": "2", "latex": "b_{ig}=1", "slider": { "hardMin": true, "hardMax": true, "min": "0", "max": "4", "isPlaying": true, "loopMode": "LOOP_FORWARD" } },
                { "type": "expression", "id": "3", "latex": "g_{o}=a\\to a+10" },
                { "type": "expression", "id": "4", "latex": "a\\to 0" },
                { "type": "expression", "id": "5", "latex": "R=\\left[\\right]" }],
            "ticker": { "handlerLatex": "a\\to a+\\dt,R\\to\\operatorname{join}\\left(R,\\operatorname{random}\\left(\\right)\\right)", "minStepLatex": "50", "open": true } } })
    }
    fn start() -> (Json, Graph) {
        let s = state();
        let g = Graph::load(&s, (1000.0, 600.0)).unwrap();
        (s, g)
    }
    fn value(g: &mut Graph, l: &str) -> f64 {
        g.eval(l).unwrap().0.num().v()
    }

    #[test]
    fn every_picture_is_one_step() {
        let (s, mut g) = start();
        g.tick(1000.0);
        let before = value(&mut g, "a");
        let mut f = Film::new(&g.state(&s), &g, (640, 360), 0.64, None).unwrap();
        for _ in 0..30 {
            assert_eq!(f.step(&json!({ "tick": 1000.0 / 30.0 })).unwrap(), None);
        }
        assert!((value(&mut f.g, "a") - 2000.0).abs() < 1e-6, "one second later");
        // a slider that plays goes along: 4 in 4 seconds
        assert!((value(&mut f.g, "b_{ig}") - 2.0).abs() < 0.02);
        // the graph itself knows nothing of it, and would have drawn the same by chance
        assert_eq!(value(&mut g, "a"), before);
        for _ in 0..30 {
            g.tick(1000.0 / 30.0);
        }
        assert_eq!(crate::print::to_json(&g.eval("R").unwrap().0), crate::print::to_json(&f.g.eval("R").unwrap().0));
    }
    #[test]
    fn a_slow_film_plays_sliders_in_full() {
        let (s, g) = start();
        let mut f = Film::new(&s, &g, (640, 360), 1.0, None).unwrap();
        f.step(&json!({ "tick": 1000 })).unwrap();
        assert!((value(&mut f.g, "b_{ig}") - 2.0).abs() < 0.02, "{}", value(&mut f.g, "b_{ig}"));
    }
    #[test]
    fn sliders_and_actions() {
        let (s, g) = start();
        let mut f = Film::new(&s, &g, (640, 360), 1.0, None).unwrap();
        f.step(&json!({ "set": { "b_{ig}": "2.5" } })).unwrap();
        assert_eq!(value(&mut f.g, "b_{ig}"), 2.5);
        for name in ["g_{o}", "go", "3"] {
            f.step(&json!({ "act": name })).unwrap();
        }
        assert_eq!(value(&mut f.g, "a"), 30.0);
        assert!(f.step(&json!({ "act": "a" })).is_err());
        assert_eq!(slider(&mut f.g, "big").as_deref(), Some("b_{ig}"));
        let t = things(&mut f.g, &f.desk);
        assert_eq!((t["own"].as_f64(), &t["sliders"][1]["shown"], &t["sliders"][1]["to"]), (Some(20.0), &json!("big"), &json!(4.0)));
        assert_eq!(t["actions"], json!([{ "id": "3", "shown": "go" }, { "id": "4", "shown": "a → 0" }]));
    }
    #[test]
    fn the_range() {
        let (s, g) = start();
        // the same width on paper of another shape
        let f = Film::new(&s, &g, (500, 500), 0.5, None).unwrap();
        assert_eq!((f.g.viewport, f.g.size), ([-10.0, 10.0, -10.0, 10.0], (1000.0, 1000.0)));
        // or just what was asked for
        let f = Film::new(&s, &g, (500, 500), 1.0, Some([0.0, 1.0, 5.0, 25.0])).unwrap();
        assert!(f.g.viewport.iter().zip([0.0, 1.0, 5.0, 25.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{:?}", f.g.viewport);
        assert!(Film::new(&s, &g, (500, 500), 1.0, Some([1.0, 1.0, 0.0, 1.0])).is_err());
    }
}
