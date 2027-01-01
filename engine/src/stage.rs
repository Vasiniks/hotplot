//! What a window and a web page have in common: the pictures of the graph, when its ticker is due, and drawing when there is something new.
use crate::desk::Desk;
use crate::gpu::Gpu;
use crate::graph::{Graph, Kind};
use crate::numbers::{Numbers, Of};
use crate::pictures::Picture;
use crate::play::Done;
use crate::scene::{Scene, Sheet};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use web_time::Instant;

/// tells the window that pictures have come
#[cfg(not(target_arch = "wasm32"))]
pub type Wake = Arc<dyn Fn() + Send + Sync>;
#[cfg(target_arch = "wasm32")]
pub type Wake = std::rc::Rc<dyn Fn()>;

/// the pictures of a graph on the card, by their addresses; one that can't be had is told once, with the item's name
#[derive(Default)]
pub struct Pictures {
    known: HashMap<String, Option<usize>>,
    sizes: Vec<(u32, u32)>,
    /// where those of the web are kept
    folder: PathBuf,
    /// a window that doesn't wait for pictures of the web, and what has come for it since
    wake: Option<Wake>,
    /// the rows of those that can't be had say so
    pub tells: bool,
    come: Arc<Mutex<Vec<(String, Result<Picture, String>)>>>,
    failed: Vec<String>,
    /// so many are still on their way
    waits: usize,
}
impl Pictures {
    pub fn new(folder: PathBuf, wake: Option<Wake>) -> Pictures {
        Pictures { folder, wake, ..Pictures::default() }
    }
    /// for each item its picture, those for the mouse over it and the button held on it, and how large they are; new ones are fetched, and small ones made for the list
    pub fn of(&mut self, g: &Graph, gpu: &mut Gpu, mut desk: Option<&mut Desk>) -> (Vec<[Option<usize>; 3]>, Vec<(u32, u32)>) {
        if let Some(d) = desk.as_ref().filter(|_| self.tells) {
            // those that are asked for again
            for u in self.failed.extract_if(.., |u| !d.panel.ui.failed.contains(u)) {
                self.known.remove(&u);
            }
        }
        let of = |i: &crate::graph::Item| [&i.json["image_url"], &i.json["clickableInfo"]["hoveredImage"], &i.json["clickableInfo"]["depressedImage"]].map(|u| u.as_str().unwrap_or("").to_string());
        let mut urls: Vec<String> = vec![];
        for i in g.items.iter().filter(|i| i.kind == Kind::Image) {
            for (k, url) in of(i).into_iter().enumerate() {
                if (k == 0 || !url.is_empty()) && !self.known.contains_key(&url) && !urls.contains(&url) {
                    urls.push(url);
                }
            }
        }
        let come = std::mem::take(&mut *self.come.lock().unwrap());
        if let Some(wake) = &self.wake {
            let far: Vec<String>;
            (far, urls) = urls.into_iter().partition(|u| crate::pictures::far(u, &self.folder));
            self.known.extend(far.iter().map(|u| (u.clone(), None)));
            self.waits = (self.waits + far.len()).saturating_sub(come.len());
            let (come, wake) = (self.come.clone(), wake.clone());
            crate::pictures::later(far, &self.folder, move |url, p| {
                come.lock().unwrap().push((url, p));
                wake();
            });
        }
        let mut small = vec![];
        let here: Vec<(String, Result<Picture, String>)> = urls.iter().cloned().zip(crate::pictures::all(&urls, &self.folder)).collect();
        for (url, p) in here.into_iter().chain(come) {
            let at = match p.map(|p| p.within(gpu.device.limits().max_texture_dimension_2d)).and_then(|p| gpu.add_picture(&p).map(|_| p)) {
                Ok(p) => {
                    self.sizes.push((p.width, p.height));
                    if desk.is_some() {
                        small.push((url.clone(), p.width, p.height, p.pixels));
                    }
                    Some(self.sizes.len() - 1)
                }
                Err(e) => {
                    let who: Vec<&str> = g.items.iter().filter(|i| i.kind == Kind::Image && i.json["image_url"].as_str().unwrap_or("") == url).map(|i| i.json["name"].as_str().unwrap_or(&i.id)).collect();
                    if let Some(d) = desk.as_mut().filter(|_| self.tells) {
                        self.failed.push(url.clone());
                        d.panel.ui.failed.insert(url.clone());
                        d.panel.all_again();
                    }
                    crate::tell(&format!("a picture is missing ({}): {:.120}: {e}", who.join(", "), url));
                    None
                }
            };
            self.known.insert(url, at);
        }
        if let Some(d) = desk {
            for (url, w, h, pixels) in small {
                d.panel.thumb(url, w, h, &pixels);
            }
        }
        let all = g.items.iter().map(|i| if i.kind == Kind::Image { of(i).map(|u| self.known.get(&u).copied().flatten()) } else { [None; 3] }).collect();
        (all, self.sizes.clone())
    }
    /// some have come
    fn new_ones(&self) -> bool {
        !self.come.lock().unwrap().is_empty()
    }
}

/// what is drawn on
pub struct Screen {
    surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub gpu: Gpu,
    scene: Scene,
    pictures: Pictures,
}
impl Screen {
    pub async fn card(instance: &wgpu::Instance, surface: &wgpu::Surface<'static>, size: (u32, u32)) -> Result<(Gpu, wgpu::SurfaceConfiguration), String> {
        let (gpu, adapter) = Gpu::new(instance, Some(surface)).await?;
        let mut config = surface.get_default_config(&adapter, size.0.max(1), size.1.max(1)).ok_or("this graphics card can't draw into a window")?;
        (config.format, config.present_mode, config.desired_maximum_frame_latency) = (gpu.format, wgpu::PresentMode::AutoVsync, 1);
        Ok((gpu, config))
    }
    pub fn new(g: &mut Graph, desk: &mut Desk, surface: wgpu::Surface<'static>, (mut gpu, config): (Gpu, wgpu::SurfaceConfiguration), mut pictures: Pictures, scale: f64) -> Screen {
        surface.configure(&gpu.device, &config);
        desk.panel.new_card();
        let p = pictures.of(g, &mut gpu, Some(desk));
        let mut scene = Scene::new(g, p, scale);
        scene.for_window(&gpu);
        gpu.areas.at_once = false;
        Screen { surface, config, gpu, scene, pictures }
    }
    /// how large they are
    pub fn pictures(&self) -> &[(u32, u32)] {
        &self.pictures.sizes
    }
    /// some haven't come yet
    #[cfg(target_arch = "wasm32")]
    pub fn waits(&self) -> bool {
        self.pictures.waits > 0
    }
}

/// how long a picture took, in milliseconds
pub struct Took {
    /// to make it, or to see that nothing is new, and to hand it to the card
    pub made: f64,
    /// until the card was done, if that was waited for, and since the picture before
    pub drawn: Option<(f64, Option<f64>)>,
}

pub struct Stage {
    /// the list, the part of the graph that is seen, the mouse
    pub desk: Desk,
    pub screen: Option<Screen>,
    pub sheet: Sheet,
    last: Sheet,
    last_tick: Option<Instant>,
    last_frame: Option<Instant>,
    told: String,
    /// somebody wants to know what it costs
    pub numbers: Option<Box<Numbers>>,
}

/// a picture this much before a tick is due is the one that gets it, in milliseconds
const SOONER: f64 = 8.0;

impl Stage {
    pub fn new(desk: Desk) -> Stage {
        Stage { desk, screen: None, sheet: Sheet::default(), last: Sheet::default(), last_tick: None, last_frame: None, told: String::new(), numbers: None }
    }
    /// the window has another size, in pixels of the screen
    pub fn fit(&mut self, g: &mut Graph, (width, height): (u32, u32), scale: f64) {
        let Some(s) = &mut self.screen else { return };
        if width == 0 || height == 0 {
            return;
        }
        (s.config.width, s.config.height) = (width, height);
        s.surface.configure(&s.gpu.device, &s.config);
        s.scene.scale = scale;
        self.desk.resize(g, (width, height), scale);
        self.last_frame = None;
    }
    /// everything is drawn again, new or not
    pub fn refresh(&mut self) {
        self.last_frame = None;
        self.desk.again = true;
    }
    /// Another graph takes the place of this one, for a film, or this one comes back: the ticker's clock begins anew
    #[cfg(target_arch = "wasm32")]
    pub fn change(&mut self, desk: &mut Desk) {
        std::mem::swap(&mut self.desk, desk);
        self.last_tick = None;
        self.desk.other = true;
        self.refresh();
    }
    /// an action in error writes nothing: told once
    pub fn say(&mut self, error: Option<std::rc::Rc<str>>) {
        if let Some(e) = error.filter(|e| **e != *self.told) {
            crate::tell(&e);
            self.told = e.to_string();
        }
    }

    /// how long until the next tick is due, in milliseconds
    fn due(&mut self, g: &mut Graph) -> f64 {
        match self.last_tick {
            _ if !self.desk.panel.ui.playing || g.ticker.is_none() => f64::INFINITY,
            None => 0.0,
            Some(t) => g.least_step() - SOONER - t.elapsed().as_secs_f64() * 1e3,
        }
    }
    /// how long until there is something to do; a picture that was shown has waited for the screen already
    pub fn rest(&mut self, g: &mut Graph) -> f64 {
        let curves = self.screen.as_ref().and_then(|s| s.scene.due()).unwrap_or(f64::INFINITY);
        let areas = self.screen.as_ref().is_some_and(|s| s.gpu.areas.behind() || s.gpu.solids.as_ref().is_some_and(|s| s.waits()));
        if areas || self.desk.again || !self.desk.wants.is_empty() { 1.0 } else { self.due(g).min(self.desk.due()).min(curves).max(1.0) }
    }
    /// the ticker, if it is due; what the tick did and how many milliseconds that took
    pub fn tick(&mut self, g: &mut Graph) -> Option<(Done, f64)> {
        if !self.desk.panel.ui.playing {
            self.last_tick = None;
        }
        if self.due(g) > 0.0 {
            return None;
        }
        let now = Instant::now();
        self.desk.again = true;
        // the first one only starts the clock
        let last = self.last_tick.replace(now)?;
        let mut numbers = self.numbers.as_mut().filter(|_| g.watch);
        if let Some(n) = &mut numbers { n.begin(g.count) }
        let done = g.tick(((now - last).as_secs_f64() * 1e3).round());
        self.desk.panel.ui.idle = Some(done.writes.is_empty() && done.error.is_none());
        let ms = now.elapsed().as_secs_f64() * 1e3;
        if let Some(n) = &mut numbers { n.note(Of::Tick, ms) }
        Some((done, ms))
    }

    /// Draws if something changed. `wait`: until the card is done; `shown`: just before it comes to the screen
    pub fn draw(&mut self, g: &mut Graph, wait: bool, shown: impl FnOnce()) -> Option<Took> {
        // the program of a colour in the box is there: what stands on the sheet is the same, but it looks different
        let news = self.screen.as_mut().and_then(|s| s.gpu.solids.as_mut()).is_some_and(|s| s.arrived());
        self.desk.again |= news | self.screen.as_mut().is_some_and(|s| s.scene.arrived() | s.gpu.areas.behind());
        if !std::mem::take(&mut self.desk.again) {
            return None;
        }
        let r = self.screen.as_mut()?;
        let start = Instant::now();
        std::mem::swap(&mut self.sheet, &mut self.last);
        if std::mem::take(&mut self.desk.other) || r.pictures.new_ones() {
            let p = r.pictures.of(g, &mut r.gpu, Some(&mut self.desk));
            r.scene.renew(g, p);
        }
        self.desk.marks(g, &mut r.scene);
        // apart from drawing only while somebody looks (a film doesn't count)
        let mut numbers = self.numbers.as_mut().filter(|_| g.watch);
        let work = numbers.as_mut().map(|n| {
            let ms = g.screen();
            n.note(Of::Work, ms);
            ms
        });
        r.scene.draw(g, &mut self.sheet);
        self.desk.drawn(&r.scene);
        let list = self.desk.update(g);
        if let Some(n) = &mut numbers { n.end(g.count) }
        if !list && !news && !r.gpu.areas.behind() && self.sheet.same(&self.last) && self.last_frame.is_some() && self.sheet.new_words.is_empty() {
            return Some(Took { made: start.elapsed().as_secs_f64() * 1e3, drawn: None });
        }
        let made = start.elapsed();
        use wgpu::CurrentSurfaceTexture::*;
        let texture = match r.surface.get_current_texture() {
            Success(t) => t,
            Suboptimal(_) | Outdated | Lost => {
                r.surface.configure(&r.gpu.device, &r.config);
                self.desk.again = true;
                self.last_frame = None;
                return None;
            }
            _ => {
                self.last_frame = None;                                        // not to be seen now
                return None;
            }
        };
        let card = Instant::now();
        r.gpu.draw(&mut self.sheet, Some(self.desk.side()), &texture.texture.create_view(&Default::default()), r.config.width, r.config.height);
        let sent = (made + card.elapsed()).as_secs_f64() * 1e3;
        if let (Some(n), Some(work)) = (&mut numbers, work) { n.note(Of::Draw, sent - work) }
        if wait {
            r.gpu.wait();
        }
        let drawn = card.elapsed().as_secs_f64() * 1e3;
        shown();
        r.gpu.queue.present(texture);
        let since = self.last_frame.replace(Instant::now()).map(|l| l.elapsed().as_secs_f64() * 1e3);
        Some(Took { made: sent, drawn: Some((drawn, since)) })
    }
}
