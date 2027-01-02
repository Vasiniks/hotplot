//! Curves and areas in a window: a picture never waits for them. What they look like is worked out beside it, by other threads or (in a web page)
//! a few milliseconds in every picture, and until that is done the last one is drawn moved and scaled as the paper is.
use crate::areas::{Area, Numbers, Part, Program};
use crate::curves::{Drawn, Kept, Steps, Task};
use crate::flat::Plan;
use crate::frame::{Shown, What};
use crate::graph::Graph;
use crate::scene::{Mesh, Style, View};
use crate::tiles::Grid;
use std::sync::Arc;
use web_time::{Duration, Instant};

/// so much more than can be seen is worked out while the paper moves, in pixels of the graph: it is there already when it comes into sight
pub const MORE: f64 = 128.0;
/// what is ready in so many milliseconds is worked out at once
const AT_ONCE: f64 = 3.0;
/// milliseconds in one picture for what can't be done beside it, while the paper moves and while it stands still
const PART: f64 = 3.0;
const PART_STILL: f64 = 12.0;
/// ... and to come to the end where nothing is seen yet
#[cfg(target_arch = "wasm32")]
const NEARLY: f64 = 24.0;
/// ... which begins as soon as nobody would feel it
const SOON: Duration = Duration::from_millis(40);
/// when nothing is there for so long, a coarse picture is made first
const PATIENCE: Duration = Duration::from_millis(120);
/// the paper stands still
pub const STILL: Duration = Duration::from_millis(100);
/// ... and long enough for the processor to begin where the card's numbers aren't good enough: nobody should see that for long
const RESTS: Duration = Duration::from_millis(15);
/// (while it moves a new one is begun when half of what is there beyond the edges is used up)
const ALL_OF_IT: f64 = 1.9;

pub struct Job {
    card: Option<wgpu::Device>,
    task: Task,
    kept: Option<Kept>,
    drawn: Arc<Vec<Drawn>>,
    /// None: something a mesh can't show
    style: Option<Style>,
    mesh: Option<Arc<Mesh>>,
    paper: ([f64; 4], (f64, f64)),
    view: View,
    more: f64,
    built: u64,
    used: Vec<u32>,
    took: f64,
    /// it has too many pieces
    over: bool,
    on_card: bool,
}
impl Job {
    /// false: there was not enough time
    fn go(&mut self, until: Option<Instant>) -> bool {
        let start = Instant::now();
        let done = self.task.go(until);
        if done {
            self.over = self.task.over();
            let (drawn, kept) = std::mem::replace(&mut self.task, Task::Ready(Arc::default())).done();
            (self.drawn, self.kept) = (drawn, kept);
            // (if the card draws it, that stays)
            self.mesh = self.style.as_ref().filter(|_| !(self.over && self.on_card)).map(|s| {
                let mut m = Mesh::new(&self.drawn, s, &self.view, self.more);
                m.card = self.card.as_ref().map(|c| crate::gpu::Rooms::new(c, &m.vertices, &m.indices));
                Arc::new(m)
            });
        }
        self.took += start.elapsed().as_secs_f64() * 1e3;
        done
    }
}

/// the last picture of an item
struct Made {
    mesh: Option<Arc<Mesh>>,
    style: Option<Style>,
    view: View,
    more: f64,
    /// what it was made of, and when
    built: u64,
    used: Vec<u32>,
    /// it was made for another graph (a formula was edited, a file opened): seen until there is a new one, but never taken for it
    old: bool,
}
impl Made {
    /// The paper has only been moved, and not so far that its edge comes near: this one can be shown moved. `scale`: pixels of the screen for one of the graph.
    fn holds(&self, v: &View, scale: f64) -> bool {
        self.mesh.is_some() && covers(&self.view, self.more, v, scale)
    }
}
/// what was worked out for a view, and so much more on each side, is right for this one too
fn covers(m: &View, more: f64, v: &View, scale: f64) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs();
    m.log == v.log && near(m.unit, v.unit) && near(m.unit_y, v.unit_y) && ((m.left - v.left) * v.unit).abs().max(((m.top - v.top) * v.unit_y).abs()) <= more * scale / 2.0
}

#[derive(Default)]
pub struct Item {
    /// the graph it was last drawn for, and the formula it had there
    of: Option<(u64, String)>,
    /// `made` is old, but of the same formula
    alike: bool,
    made: Option<Made>,
    #[cfg(not(target_arch = "wasm32"))]
    running: Option<std::sync::mpsc::Receiver<Box<Job>>>,
    #[cfg(target_arch = "wasm32")]
    running: Option<Box<Job>>,
    back: Option<Box<Job>>,
    /// the evaluator has to say something first: a few milliseconds in every picture
    asking: Option<Box<Job>>,
    /// what it had said was for values that have changed since: now it goes on to the end, or there would never be a picture
    hurried: bool,
    /// the card draws it, and at this view it has more pieces than there is room for
    large: Option<View>,
    /// how many milliseconds it took the last time
    took: Option<f64>,
    /// since when something is worked out, a coarse picture for as long as that takes, and whether there was one already
    since: Option<Instant>,
    first: Option<Box<Job>>,
    looked: bool,
    /// the paper as it was in the last picture, and when it moved
    at: Option<(View, Instant)>,
    /// pixels of the screen for one of the graph
    scale: f64,
    pub seen: u64,
    /// what the card draws of it itself
    pub card: Option<Card>,
}

/// an item that the card draws: here its form is only worked out for the mouse, once nothing about it changes anymore
pub struct Card {
    pub steps: Option<Steps>,
    /// for each program the steps it was made of; None: they have no such form
    pub programs: Vec<(Arc<Plan>, Option<Arc<Program>>)>,
    /// the same with numbers of two parts, for where the others aren't good enough; their numbers, and how much would be wrong with them
    pub fine: Vec<(Arc<Plan>, Option<Arc<Program>>)>,
    pub fine_numbers: Vec<(Numbers, Numbers)>,
    pub fine_wrong: Vec<(Arc<Plan>, View, [f64; 2])>,
    pub grid: Grid,
    pub areas: Vec<Arc<Area>>,
    /// for each element the steps and the view that it was looked at with, and how much would have been wrong
    pub wrong: Vec<(Arc<Plan>, View, [f64; 2])>,
    /// the part of the grid that is worked out, for each element where its dashes begin, and whether that is for a paper that moves
    pub part: Option<Part>,
    pub numbers: Vec<Numbers>,
    pub sights: Vec<[f64; 4]>,
    pub loose: bool,
    /// the size and scale of the graph at which there is no room for more than can be seen
    pub tight: Option<((f64, f64), f64)>,
    /// where the graph was on the grid in the last picture, and where it is going: pixels for one picture
    pub heads: ([f64; 2], [f64; 2]),
    /// more of it is worked out than can be seen
    pub wide: bool,
    /// ... by so many pixels on each side
    pub more: f64,
    /// the paper as it was in the last picture, and when it moved
    pub at: Option<(View, Instant)>,
    /// a program is still being made
    pub waits: bool,
    /// whether its numbers are good enough here still has to be looked at
    pub unsure: bool,
    /// it is drawn by the card now, and since when it looks like this
    pub draws: bool,
    /// ... but not quite right: the processor's picture will take its place
    pub rough: bool,
    since: Instant,
    known: bool,
}
impl Default for Card {
    fn default() -> Card {
        Card { steps: None, programs: vec![], fine: vec![], fine_numbers: vec![], fine_wrong: vec![], grid: Grid::default(), areas: vec![], wrong: vec![], part: None, numbers: vec![], sights: vec![], loose: false, tight: None, heads: ([0.0; 2], [0.0; 2]), wide: false, more: MORE, at: None, waits: false, unsure: false, draws: false, rough: false, since: Instant::now(), known: false }
    }
}

impl Item {
    /// what is there was made for a paper that moves, and doesn't reach over the one that is seen now
    fn coarse(&self) -> bool {
        self.made.as_ref().is_some_and(|m| m.more > 0.0 && !self.at.as_ref().is_some_and(|a| m.holds(&a.0, self.scale * ALL_OF_IT)))
    }
    /// the last picture isn't what it should be
    pub fn behind(&self) -> bool {
        match &self.card { Some(c) if c.draws => c.rough, Some(c) if c.waits => true, _ => self.busy() || self.coarse() }
    }
    /// Before anything else in a picture. In another graph nothing that was begun for the last one is waited for: it could take seconds, and what comes
    /// out would be taken for the new formula's. (A thread goes on to its end.)
    pub fn belongs(&mut self, g: &Graph, i: usize) {
        if self.of.as_ref().is_some_and(|o| o.0 == g.number) {
            return;
        }
        let formula = g.items[i].json["latex"].as_str().unwrap_or("").to_string();
        if let Some((_, was)) = self.of.replace((g.number, formula.clone())) {
            self.alike = was == formula && (self.alike || self.made.as_ref().is_some_and(|m| !m.old));
            (self.running, self.back, self.asking, self.hurried, self.large) = (None, None, None, false, None);
            (self.since, self.first, self.looked) = (None, None, false);
            if let Some(m) = &mut self.made { m.old = true }
            if let Some(c) = &mut self.card { c.known = false }
        }
    }
    /// the processor's picture is there, for this view, and nothing has changed since
    pub fn is_whole(&self, g: &mut Graph, view: &View, style: &Option<Style>) -> bool {
        !self.busy() && self.made.as_ref().is_some_and(|m| !m.old && (m.mesh.is_some() && m.view == *view || m.holds(view, view.width / g.size.0)) && m.style == *style && !g.changed(&m.used, m.built))
    }
    /// Its areas for this picture. `rough`: only until the processor has drawn it, as `look` says.
    #[allow(clippy::too_many_arguments)]
    pub fn on_card(&mut self, g: &mut Graph, i: usize, view: View, new: Vec<Arc<Area>>, left: &mut f64, rough: bool, card: &Option<wgpu::Device>, look: Option<Style>) {
        let c = self.card.get_or_insert_default();
        if c.rough != rough {
            c.known = false;
        }
        c.rough = rough;
        if !rough {
            // what was begun before the card was ready isn't wanted anymore: it may be millions of triangles
            let shows = |j: &Box<Job>| j.style.is_some();
            #[cfg(target_arch = "wasm32")]
            let old = self.running.take_if(|j| shows(j)).is_some();
            #[cfg(not(target_arch = "wasm32"))]
            let old = false;
            if self.asking.take_if(|j| shows(j)).is_some() || old {
                g.busy.remove(&i);
                g.shown[i] = None;
            }
        }
        if !c.draws || c.areas.len() != new.len() || c.areas.iter().zip(&new).any(|(a, b)| !a.same(b)) {
            (c.since, c.known) = (Instant::now(), false);
        }
        (c.areas, c.draws) = (new, true);
        if c.since.elapsed() >= if rough { RESTS } else { STILL } && (!c.known || self.busy()) {
            if rough {
                // begun when the paper rested for a moment somewhere else
                let (scale, old) = (view.width / g.size.0, |j: &mut Box<Job>, scale: f64| j.view != view && !covers(&j.view, j.more, &view, scale));
                #[cfg(target_arch = "wasm32")]
                let gone = self.running.take_if(|j| old(j, scale)).is_some();
                #[cfg(not(target_arch = "wasm32"))]
                let gone = false;
                if self.asking.take_if(|j| old(j, scale)).is_some() || gone {
                    g.busy.remove(&i);
                    g.shown[i] = None;
                }
            }
            let busy = self.busy();
            let c = self.card.as_mut().unwrap();
            c.known = true;
            if self.large.is_some_and(|v| v.log == view.log && (0.5..2.0).contains(&(v.unit / view.unit))) && g.large.contains(&i) && !busy {
                return;
            }
            // so that no more than can be seen is worked out
            self.at = Some((view, c.since));
            self.picture(g, i, view, left, if rough { card } else { &None }, |_, _| look.clone());
        }
    }
    /// The processor will take a while: it isn't worth waiting for.
    #[cfg(target_arch = "wasm32")]
    pub fn takes_long(&self) -> bool {
        self.asking.as_ref().or(self.running.as_ref()).and_then(|j| Some(j.took * j.task.rest()?)).is_some_and(|ms| ms.is_nan() || ms > 15.0)
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn takes_long(&self) -> bool {
        self.busy()
    }
    /// The processor's picture was there first, and nothing has moved since: the card's would be the same, but its dashes begin elsewhere, and single
    /// pixels at the borders are another shade. `late`: the card needed another program first (twofold.rs), so that one may have taken longer.
    pub fn stays(&self, g: &mut Graph, view: &View, look: &Option<Style>, late: bool) -> bool {
        look.is_some() && !self.card.as_ref().is_some_and(|c| c.draws) && self.took.is_some_and(|t| late || t < 100.0) && self.is_whole(g, view, look)
    }
    /// something is still being worked out
    pub fn busy(&self) -> bool {
        self.running.is_some() || self.back.is_some() || self.asking.is_some()
    }
    /// it will be worked out once more, for a paper that stands still
    pub fn rough(&self) -> Option<Duration> {
        if let Some(c) = self.card.as_ref().filter(|c| c.draws) {
            let own = (!c.known).then(|| if c.rough { RESTS } else { STILL }.saturating_sub(c.since.elapsed()));
            if let Some((_, at)) = c.at.filter(|_| c.loose) {
                let looser = STILL.saturating_sub(at.elapsed());
                return Some(own.filter(|_| c.rough).map_or(looser, |o| o.min(looser)));
            }
            return own;
        }
        let since = self.at.as_ref()?.1.elapsed();
        Some(()).filter(|_| self.coarse() && !self.busy()).map(|_| STILL.saturating_sub(since))
    }
    /// there is something new
    pub fn arrived(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(r) = &self.running {
            use std::sync::mpsc::TryRecvError::*;
            match r.try_recv() {
                Ok(j) => (self.back, self.running) = (Some(j), None),
                Err(Empty) => {}
                // it ended in a mistake
                Err(Disconnected) => self.running = None,
            }
        }
        #[cfg(target_arch = "wasm32")]
        return self.busy();
        #[cfg(not(target_arch = "wasm32"))]
        return self.back.is_some() || self.asking.is_some();
    }
    fn take_back(&mut self, g: &mut Graph, i: usize, mut j: Box<Job>) {
        g.busy.remove(&i);
        // The paper has come to rest, and what is shown reaches everywhere: the new one would only have its dashes elsewhere, and come late.
        if self.rests() && !j.on_card && !self.coarse() && self.made.as_ref().is_some_and(|m| m.more > 0.0 && !m.old && m.style == j.style && m.holds(&self.at.as_ref().unwrap().0, self.scale * ALL_OF_IT) && !g.changed(&m.used, m.built)) {
            self.took = Some(j.took);
            return;
        }
        g.large.remove(&i);
        let kept = j.kept.take();
        self.large = (j.over && j.on_card).then_some(j.view);
        if self.large.is_some() {
            g.large.insert(i);
            j.drawn = Arc::default();
        } else {
            g.kept.extend(kept.map(|k| (i, k)));
        }
        g.shown[i] = None;
        let (old, used) = (g.drawn.insert(i, j.drawn.clone()), j.used.clone());
        // the paper has moved on since: then it is asked for again
        g.shown[i] = (j.paper == (g.viewport, g.size)).then(|| Shown { what: What::Curves(j.drawn.clone()), built: j.built, used: std::mem::take(&mut j.used) });
        self.took = Some(j.took);
        self.made = Some(Made { mesh: j.mesh, style: j.style, view: j.view, more: j.more, built: j.built, used, old: false });
        crate::crew::away(old);
    }
    /// the paper hasn't moved for some pictures
    fn rests(&self) -> bool {
        self.at.as_ref().is_some_and(|a| a.1.elapsed() >= RESTS)
    }
    fn ask(&mut self, g: &mut Graph, i: usize, left: &mut f64) {
        let Some(mut j) = self.asking.take() else { return };
        // it is of another graph, or of other values
        let (here, start) = (g.busy.contains(&i), Instant::now());
        let changed = here && (g.changed(&j.used, j.built) || g.changed(j.task.reads(), j.built));
        let ms = if self.at.as_ref().is_some_and(|a| a.1.elapsed() < SOON) { PART.min(*left) } else { PART_STILL };
        let until = (!self.hurried).then(|| start + Duration::from_secs_f64(ms.max(0.0) / 1e3));
        let done = if here && !changed { g.answer(i, &mut j.task, until, &mut j.used) } else { None };
        *left -= start.elapsed().as_secs_f64() * 1e3;
        match done {
            Some(true) => { self.hurried = false; self.begin(g, i, j, left) }
            Some(false) => self.asking = Some(j),
            None => {
                self.hurried = changed;
                g.busy.remove(&i);
                g.shown[i] = None;
            }
        }
    }
    /// What takes long and has nothing to show gets a coarse picture first. True: that is what the time of this picture went into.
    fn look_first(&mut self, g: &mut Graph, i: usize, view: View, left: &mut f64) -> bool {
        #[cfg(target_arch = "wasm32")]
        let own = self.asking.as_ref().or(self.running.as_ref());
        #[cfg(not(target_arch = "wasm32"))]
        let own = self.asking.as_ref();
        let Some(j) = own.filter(|_| g.busy.contains(&i) && !self.card.as_ref().is_some_and(|c| c.draws)) else {
            (self.since, self.first, self.looked) = (None, None, false);
            return false;
        };
        let since = *self.since.get_or_insert_with(Instant::now);
        if self.first.is_none() {
            // is there a picture that shows about the same?
            let (style, near) = (j.style.clone(), |a: f64, b: f64, most: f64| (a - b).abs() < most);
            let fits = |m: &Made| m.mesh.is_some() && m.view.log == view.log && (0.4..2.5).contains(&(m.view.unit / view.unit)) && near(m.view.left, view.left, view.width / view.unit / 3.0)
                && near(m.view.top, view.top, view.height / view.unit_y / 3.0) && if m.old { self.alike } else { !g.changed(&m.used, m.built) };
            if self.looked || since.elapsed() < PATIENCE || self.made.as_ref().is_some_and(fits) {
                return false;
            }
            self.looked = true;
            let (card, built) = (j.card.clone(), g.now);
            let Some((task, used)) = g.coarsely(i) else { return false };
            self.first = Some(Box::new(Job { card, task, kept: None, drawn: Arc::default(), style, mesh: None, paper: (g.viewport, g.size), view, more: 0.0, built, used, took: 0.0, over: false, on_card: false }));
        }
        let mut j = self.first.take().unwrap();
        if g.changed(&j.used, j.built) {
            self.looked = false;
            return false;
        }
        let start = Instant::now();
        let part = if self.at.as_ref().is_some_and(|a| a.1.elapsed() < SOON) { PART } else { PART_STILL };
        let until = Some(start + Duration::from_secs_f64(part.min(*left).max(0.0) / 1e3));
        let done = g.answer(i, &mut j.task, until, &mut j.used);
        if done == Some(true) && j.go(until) {
            if j.mesh.is_some() {
                self.made = Some(Made { mesh: j.mesh, style: j.style, view: j.view, more: 0.0, built: j.built, used: j.used, old: false });
            } else {
                g.drawn.entry(i).or_insert(j.drawn);
            }
        } else if done.is_some() {
            self.first = Some(j);
        }
        *left -= start.elapsed().as_secs_f64() * 1e3;
        true
    }
    fn begin(&mut self, g: &mut Graph, i: usize, mut j: Box<Job>, left: &mut f64) {
        j.on_card = self.card.as_ref().is_some_and(|c| c.draws);
        if j.on_card && j.style.is_none() {
            j.task.limit(crate::curves::FOR_THE_MOUSE);
        }
        if j.task.asks() {
            g.busy.insert(i);
            self.asking = Some(j);
            return self.ask(g, i, left);
        }
        if self.took.is_some_and(|t| t < AT_ONCE.min(*left)) {
            // (the last time may have been that of another formula: this one may take seconds, and a page has no other threads)
            let until = cfg!(target_arch = "wasm32").then(|| Instant::now() + Duration::from_secs_f64((AT_ONCE * 2.0).min(*left) / 1e3));
            let done = j.go(until);
            *left -= j.took;
            if done {
                return self.take_back(g, i, j);
            }
        }
        g.busy.insert(i);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (to, from) = std::sync::mpsc::channel();
            crate::crew::later(move || {
                j.go(None);
                let _ = to.send(j);
            });
            // what turns out to be quick is in this picture already
            let wait = if self.took.is_none_or(|t| t < AT_ONCE * 1.5) { (AT_ONCE * 2.0).min(*left) } else { 0.0 };
            let start = Instant::now();
            match from.recv_timeout(Duration::from_secs_f64(wait.max(0.0) / 1e3)) {
                Ok(j) => self.take_back(g, i, j),
                Err(_) => self.running = Some(from),
            }
            *left -= start.elapsed().as_secs_f64() * 1e3;
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.running = Some(j);
            self.further(g, i, left);
        }
    }
    #[cfg(target_arch = "wasm32")]
    fn further(&mut self, g: &mut Graph, i: usize, left: &mut f64) {
        if let Some(mut j) = self.running.take() {
            let start = Instant::now();
            let part = if self.at.as_ref().is_some_and(|a| a.1.elapsed() < SOON) { PART } else { PART_STILL };
            let mut done = *left > 0.0 && j.go(Some(start + Duration::from_secs_f64(part.min(*left) / 1e3)));
            // Nothing is seen of it yet, and it is nearly there: this picture comes a little later instead of two or three without it. (What takes
            // longer isn't held on to: meanwhile the card may have its program.)
            if !done && *left > 0.0 && self.made.as_ref().is_none_or(|m| m.old) {
                let rest = j.task.rest().map_or(f64::NAN, |r| j.took * r);
                if rest < NEARLY { done = j.go(Some(start + Duration::from_secs_f64((part + NEARLY) / 1e3))) }
            }
            if done { self.take_back(g, i, j) } else { self.running = Some(j) }
            *left -= start.elapsed().as_secs_f64() * 1e3;
        }
    }

    /// Item i as it is now, or as it was: a mesh and the view it was made for; None: nothing yet, or the scene has to draw `g.shown[i]` itself.
    /// `left`: milliseconds that this picture still has for all of them. `style`: for so many elements.
    pub fn picture(&mut self, g: &mut Graph, i: usize, view: View, left: &mut f64, card: &Option<wgpu::Device>, style: impl Fn(&mut Graph, usize) -> Option<Style>) -> Option<(Arc<Mesh>, View)> {
        if self.large.is_some() && !self.card.as_ref().is_some_and(|c| c.draws) {
            // now all of it is needed
            self.large = None;
            g.large.remove(&i);
            g.drawn.remove(&i);
            g.shown[i] = None;
        }
        let moved = self.at.as_ref().is_some_and(|a| a.0 != view);
        if moved || self.at.is_none() {
            // (what is new didn't move: nobody would feel it)
            let now = Instant::now();
            self.at = Some((view, if moved { now } else { now.checked_sub(STILL).unwrap_or(now) }));
        }
        self.arrived();
        if let Some(j) = self.back.take() {
            self.take_back(g, i, j);
        }
        // The paper stands still, and what is being worked out is for another place: nobody waits for that anymore. (A thread goes on to its end.)
        let scale = view.width / g.size.0;
        self.scale = scale;
        let old = |j: &mut Box<Job>| j.view != view && !covers(&j.view, j.more, &view, scale);
        if self.at.as_ref().unwrap().1.elapsed() >= STILL {
            #[cfg(target_arch = "wasm32")]
            let gone = self.running.take_if(old).is_some();
            #[cfg(not(target_arch = "wasm32"))]
            let gone = false;
            if self.asking.take_if(old).is_some() || gone {
                g.busy.remove(&i);
                g.shown[i] = None;
            }
        }
        if !self.look_first(g, i, view, left) {
            #[cfg(target_arch = "wasm32")]
            self.further(g, i, left);
            self.ask(g, i, left);
        }
        let moving = self.at.as_ref().unwrap().1.elapsed() < STILL;
        let enough = (moving || self.made.as_ref().is_some_and(|m| m.more > 0.0)) && !g.items[i].hidden && g.items[i].curve.is_some() && self.made.as_ref().is_some_and(|m| !m.old && m.holds(&view, view.width / g.size.0 * if self.rests() { ALL_OF_IT } else { 1.0 }) && !g.changed(&m.used, m.built) && m.style.as_ref().is_some_and(|s| style(g, s.each.len()).as_ref() == Some(s)));
        if self.running.is_none() && self.asking.is_none() && !enough {
            let rough = self.coarse() && self.at.as_ref().unwrap().1.elapsed() >= STILL;
            if rough {
                g.shown[i] = None;
            }
            // a paper that has just moved goes on moving
            g.more = if self.at.as_ref().unwrap().1.elapsed() < STILL && self.made.as_ref().is_some_and(|m| m.view != view || m.more > 0.0) { MORE } else { 0.0 };
            // if somebody else asked before, it is there already
            g.show(i);
            let more = g.more;
            let task = g.tasks.remove(&i);
            let own = |g: &Graph| match g.shown[i].as_ref().map(|s| &s.what) { Some(What::Curves(d)) => Some(d.clone()), _ => None };
            match task {
                None if own(g).is_none() => {
                    // it is no curve anymore, or in error
                    (self.made, self.took) = (None, None);
                    g.drawn.remove(&i);
                    return None;
                }
                None => {
                    let d = own(g).unwrap();
                    let s = style(g, d.len());
                    if self.made.as_ref().is_none_or(|m| m.old || m.style != s || m.view != view && m.mesh.is_some()) {
                        let s2 = g.shown[i].as_ref().unwrap();
                        let j = Job { card: card.clone(), task: Task::Ready(d), kept: None, drawn: Arc::default(), style: s, mesh: None, paper: (g.viewport, g.size), view, more: 0.0, built: s2.built, used: s2.used.clone(), took: 0.0, over: false, on_card: false };
                        self.begin(g, i, Box::new(j), left);
                    }
                }
                Some(task) => {
                    let s = style(g, task.many());
                    let s2 = g.shown[i].as_ref().unwrap();
                    let j = Job { card: card.clone(), task, kept: None, drawn: Arc::default(), style: s, mesh: None, paper: (g.viewport, g.size), view, more, built: s2.built, used: s2.used.clone(), took: 0.0, over: false, on_card: false };
                    self.begin(g, i, Box::new(j), left);
                }
            }
        }
        let m = self.made.as_ref()?;
        Some((m.mesh.clone()?, m.view))
    }
}
