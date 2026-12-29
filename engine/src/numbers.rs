//! What a graph costs while it runs: for the panel of a page. Kept only while somebody looks at it.
use crate::graph::{Graph, Kind};
use crate::scene::Sheet;
use serde_json::{json, Value as Json};
use std::collections::VecDeque;
use web_time::Instant;

/// so many milliseconds are told about
const WINDOW: f64 = 5000.0;
/// the line of history has so many places
const PLACES: usize = 50;
/// so many of the dearest definitions are named
const DEAREST: usize = 5;

/// what is measured: a tick, working out what is on the screen, drawing it
#[derive(Clone, Copy)]
pub enum Of {
    Tick,
    Work,
    Draw,
}

pub struct Numbers {
    began: Instant,
    /// when, and how many milliseconds
    times: [VecDeque<(f64, f64)>; 3],
    /// what the definitions took since the last look: name, nanoseconds, how often; and when that was
    spent: VecDeque<(f64, Vec<(String, u64, u64)>)>,
    /// how many definitions were worked out before the last tick, and in it
    before: Option<u64>,
    anew: u64,
    /// one look at the clock before and after a definition, in milliseconds
    look: f64,
    /// the smallest step of the clock, in milliseconds
    grain: f64,
    /// milliseconds that `tell` itself took, and when
    own: VecDeque<(f64, f64)>,
}

impl Numbers {
    pub fn new(g: &mut Graph) -> Numbers {
        g.watch = true;
        forget(g);
        let start = Instant::now();
        const LOOKS: usize = 2000;
        for _ in 0..LOOKS {
            std::hint::black_box(Instant::now().elapsed());
        }
        let look = start.elapsed().as_secs_f64() * 1e3 / LOOKS as f64;
        // a browser makes its clock coarse
        let grain = (0..4).map(|_| {
            let from = Instant::now();
            loop {
                let d = from.elapsed().as_secs_f64() * 1e3;
                if d > 0.0 { break d }
            }
        }).fold(f64::INFINITY, f64::min);
        Numbers { began: Instant::now(), times: Default::default(), spent: VecDeque::new(), before: None, anew: 0, look, grain, own: VecDeque::new() }
    }
    fn now(&self) -> f64 {
        self.began.elapsed().as_secs_f64() * 1e3
    }
    pub fn note(&mut self, what: Of, ms: f64) {
        let now = self.now();
        let t = &mut self.times[what as usize];
        t.push_back((now, ms));
        drop_old(t, now);
    }
    /// a tick begins, `count` definitions were worked out before it
    pub fn begin(&mut self, count: u64) {
        self.before = Some(count);
    }
    /// what is on the screen after it is known
    pub fn end(&mut self, count: u64) {
        if let Some(b) = self.before.take() {
            // (another graph counts from the beginning)
            self.anew = count.saturating_sub(b);
        }
    }

    /// everything there is to say, as JSON (docs/engine.md)
    pub fn tell(&mut self, g: &mut Graph, sheet: &Sheet, pictures: &[(u32, u32)], loaded: f64) -> Json {
        let now = self.now();
        let all: Vec<(String, u64, u64)> = (0..g.defs.len()).filter(|&d| g.defs[d].runs > 0).map(|d| (d, g.defs[d].spent, g.defs[d].runs)).map(|(d, ns, runs)| (name_of(g, d), ns, runs)).collect();
        let runs: u64 = all.iter().map(|a| a.2).sum();
        forget(g);
        self.spent.push_back((now, all));
        while self.spent.front().is_some_and(|s| now - s.0 > WINDOW) {
            self.spent.pop_front();
        }
        self.times.iter_mut().for_each(|t| drop_old(t, now));
        drop_old(&mut self.own, now);
        // at first there is less than the whole window to look back on
        let seconds = now.clamp(1.0, WINDOW) / 1e3;
        let [tick, work, draw] = [0, 1, 2].map(|k| summary(&self.times[k], now, seconds));

        let mut dearest: Vec<(&str, u64, u64)> = vec![];
        for (name, ns, runs) in self.spent.iter().flat_map(|s| &s.1) {
            match dearest.iter_mut().find(|d| d.0 == name) {
                Some(d) => (d.1, d.2) = (d.1 + ns, d.2 + runs),
                None => dearest.push((name, *ns, *runs)),
            }
        }
        dearest.sort_by_key(|d| std::cmp::Reverse(d.1));
        let timed: u64 = dearest.iter().map(|d| d.2).sum();
        let frames = self.times[Of::Draw as usize].len().max(1) as f64;
        let dearest: Vec<Json> = dearest.iter().filter(|d| d.1 > 0).take(DEAREST).map(|d| json!({ "name": d.0, "ms": d.1 as f64 / 1e6 / seconds, "runs": d.2 as f64 / seconds })).collect();

        let images = g.items.iter().zip(&g.shown).filter(|(i, _)| i.kind == Kind::Image && !i.hidden).filter_map(|(_, s)| s.as_ref()).map(|s| match &s.what { crate::frame::What::Pictures(p, _) => p.len(), _ => 0 }).sum::<usize>();
        // with the smaller copies of each behind it
        let memory: f64 = pictures.iter().map(|p| p.0 as f64 * p.1 as f64 * 4.0 * 4.0 / 3.0).sum();
        let cost = (timed as f64 * self.look + self.own.iter().map(|o| o.1).sum::<f64>()) / frames;
        let out = json!({
            "tick": tick, "work": work, "draw": draw, "items": g.listed, "definitions": g.defs.len(), "anew": self.anew, "vertices": sheet.vertices.len(),
            "images": images, "pictures": pictures.len(), "memory": memory, "loaded": loaded, "dearest": dearest, "cost": cost, "grain": self.grain, "timed": runs,
        });
        self.own.push_back((now, self.now() - now));
        out
    }
}
/// nothing is timed any more
pub fn off(g: &mut Graph) {
    g.watch = false;
    forget(g);
}
fn forget(g: &mut Graph) {
    for d in &mut g.defs {
        (d.spent, d.runs) = (0, 0);
    }
    g.compiling = 0.0;
}
fn drop_old(t: &mut VecDeque<(f64, f64)>, now: f64) {
    while t.front().is_some_and(|x| now - x.0 > WINDOW) {
        t.pop_front();
    }
}
/// how often a second; the middle, the average and the worst; and the worst of each tenth of a second, the newest last
fn summary(t: &VecDeque<(f64, f64)>, now: f64, seconds: f64) -> Json {
    let mut all: Vec<f64> = t.iter().map(|x| x.1).collect();
    all.sort_by(f64::total_cmp);
    let mut line = [0.0f64; PLACES];
    for &(at, ms) in t {
        let k = PLACES as f64 - 1.0 - ((now - at) / WINDOW * PLACES as f64).floor();
        let l = &mut line[k.clamp(0.0, PLACES as f64 - 1.0) as usize];
        *l = l.max(ms);
    }
    json!({ "often": all.len() as f64 / seconds, "median": all.get(all.len() / 2).copied().unwrap_or(0.0), "mean": all.iter().fold(0.0, |s, x| s + x) / all.len().max(1) as f64, "worst": all.last().copied().unwrap_or(0.0), "line": line.to_vec() })
}
/// the name of a definition, or whose part it is: "ball", "item 3", "item 3, center"
fn name_of(g: &Graph, d: usize) -> String {
    let name = &g.names.list[d];
    let item = g.defs[d].item;
    if !name.contains(' ') {
        return crate::film::word(name);
    }
    if item == usize::MAX {
        return name.trim().into();
    }
    let own = g.items[item].def.map(|d| &g.names.list[d as usize]).filter(|n| !n.contains(' '));
    let who = own.map_or(format!("item {}", item + 1), |n| crate::film::word(n));
    match name.trim().strip_prefix(&format!("item {}", g.items[item].id)).map(str::trim) {
        Some(part) if !part.is_empty() => format!("{who}, {part}"),
        _ => who,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_tick_cost() {
        let list = json!([
            { "type": "expression", "id": "x", "latex": "a=0" },
            { "type": "expression", "id": "y", "latex": "s_{um}=\\sum_{n=1}^{200000}\\sin\\left(n+a\\right)" },
            { "type": "expression", "id": "z", "latex": "c=1+1" },
            { "type": "expression", "id": "p", "latex": "\\left(1,s_{um}\\right)", "pointSize": "a+9" }]);
        let state = json!({ "graph": { "viewport": {} }, "expressions": { "list": list, "ticker": { "handlerLatex": "a\\to a+1" } } });
        let mut g = Graph::load(&state, (1000.0, 600.0)).unwrap();
        g.screen();
        let mut n = Numbers::new(&mut g);
        for _ in 0..3 {
            n.begin(g.count);
            let start = Instant::now();
            g.tick(16.0);
            n.note(Of::Tick, start.elapsed().as_secs_f64() * 1e3);
            n.note(Of::Work, g.screen());
            n.end(g.count);
        }
        let t = n.tell(&mut g, &Sheet::default(), &[(100, 50)], 1.0);
        assert_eq!(t["dearest"][0]["name"], "sum");
        // the point waits for the sum, but that isn't its own time
        let of = |name: &str| t["dearest"].as_array().unwrap().iter().find(|d| d["name"] == name).map_or(0.0, |d| d["ms"].as_f64().unwrap());
        assert!(of("item 4") < of("sum") / 10.0, "{t}");
        // the action, the sum, the point; not c
        assert_eq!(t["anew"], 3, "{t}");
        assert_eq!(t["items"], 4);
        assert_eq!(t["memory"].as_f64().unwrap().round(), (100.0f64 * 50.0 * 16.0 / 3.0).round());
        assert_eq!(t["tick"]["line"].as_array().unwrap().len(), PLACES);
        off(&mut g);
        g.tick(16.0);
        g.screen();
        assert!(g.defs.iter().all(|d| d.runs == 0), "switched off nothing is timed");
    }
}
