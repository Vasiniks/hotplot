//! `run`: a window that draws the graph and the list of its items, runs its ticker and takes clicks; `shot`: the same picture into a file.
use crate::desk::{Desk, Want};
use crate::field::{Key as Typed, Mods};
use crate::gpu::{Gpu, FORMAT};
use crate::graph::{Graph, Kind};
use crate::panel::Side;
use crate::pen::Cursor;
use crate::pictures::Picture;
use crate::scene::{Scene, Sheet};
use serde_json::Value as Json;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Window, WindowId};

pub struct Options {
    pub folder: std::path::PathBuf,
    /// play this for so long, tell how long frames and ticks took, and close
    pub seconds: Option<f64>,
    /// steps as for `play`, done while the window is open; it closes after the last
    pub script: Vec<Json>,
    /// the window as it was at the end
    pub shot: Option<String>,
    /// with the list of the graph's items
    pub panel: bool,
    /// where the graph came from
    pub file: Option<std::path::PathBuf>,
}

/// the pictures of a graph on the card, by their addresses; one that can't be had is told once, with the item's name
#[derive(Default)]
pub struct Pictures {
    known: HashMap<String, Option<usize>>,
    sizes: Vec<(u32, u32)>,
    /// a window that doesn't wait for pictures of the web, and what has come for it since
    window: Option<Arc<Window>>,
    come: Arc<Mutex<Vec<(String, Result<Picture, String>)>>>,
}
impl Pictures {
    /// for each item its picture, those for the mouse over it and the button held on it, and how large they are; new ones are fetched, and small ones made for the list
    pub fn of(&mut self, g: &Graph, gpu: &mut Gpu, folder: &Path, desk: Option<&mut Desk>) -> (Vec<[Option<usize>; 3]>, Vec<(u32, u32)>) {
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
        if let Some(window) = &self.window {
            let far: Vec<String>;
            (far, urls) = urls.into_iter().partition(|u| crate::pictures::far(u, folder));
            self.known.extend(far.iter().map(|u| (u.clone(), None)));
            let (come, window) = (self.come.clone(), window.clone());
            crate::pictures::later(far, folder, move |url, p| {
                come.lock().unwrap().push((url, p));
                window.request_redraw();
            });
        }
        let mut small = vec![];
        let here: Vec<(String, Result<Picture, String>)> = urls.iter().cloned().zip(crate::pictures::all(&urls, folder)).collect();
        for (url, p) in here.into_iter().chain(come) {
            let at = match p.and_then(|p| gpu.add_picture(&p).map(|_| p)) {
                Ok(p) => {
                    self.sizes.push((p.width, p.height));
                    if desk.is_some() {
                        small.push((url.clone(), p.width, p.height, p.pixels));
                    }
                    Some(self.sizes.len() - 1)
                }
                Err(e) => {
                    let who: Vec<&str> = g.items.iter().filter(|i| i.kind == Kind::Image && i.json["image_url"].as_str().unwrap_or("") == url).map(|i| i.json["name"].as_str().unwrap_or(&i.id)).collect();
                    eprintln!("a picture is missing ({}): {:.120}: {e}", who.join(", "), url);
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
    fn new(&self) -> bool {
        !self.come.lock().unwrap().is_empty()
    }
}

pub fn shot(g: &mut Graph, folder: &Path, file: &str, scale: f64, times: usize, mouse: &[Json]) -> Result<(), String> {
    let (mut gpu, _) = Gpu::new(&wgpu::Instance::default(), None)?;
    let p = Pictures::default().of(g, &mut gpu, folder, None);
    let mut scene = Scene::new(g, p, scale);
    let mut sheet = Sheet::default();
    scene.draw(g, &mut sheet);
    if !mouse.is_empty() {
        let mut player = crate::mouse::Player::new(scene);
        std::mem::swap(&mut player.sheet, &mut sheet);
        mouse.iter().for_each(|s| player.step(g, s));
        std::mem::swap(&mut player.sheet, &mut sheet);
        scene = player.scene;
    }
    let (w, h) = ((g.size.0 * scale).round() as u32, (g.size.1 * scale).round() as u32);
    if times > 0 {
        // the triangles again, as in a window
        let mut t: Vec<f64> = (0..times).map(|_| { let start = std::time::Instant::now(); scene.draw(g, &mut sheet); start.elapsed().as_secs_f64() * 1e3 }).collect();
        t.sort_by(f64::total_cmp);
        println!("triangles: median {:.3} ms, worst {:.3} ms", t[times / 2], t[times - 1]);
        let t = gpu.times(&mut sheet, w, h, times);
        println!("{}: {} triangles in {} calls, drawn {times} times: median {:.3} ms, worst {:.3} ms", gpu.name, sheet.indices.len() / 3, sheet.parts.len(), t[times / 2], t[times - 1]);
    }
    save(&mut gpu, &mut sheet, None, w, h, file)
}
/// The whole window as `run` would show it, the list and a graph of g.size beside it, on a screen with this scaling, after the steps of a script.
/// {"picture": "name"} and {"state": "name"} in it write name.png and name.json beside `file`.
pub fn shot_of_window(g: &mut Graph, state: &Json, folder: &Path, file: &str, window: Option<(f64, f64)>, scale: f64, script: &[Json]) -> Result<(), String> {
    let (mut gpu, _) = Gpu::new(&wgpu::Instance::default(), None)?;
    let mut pictures = Pictures::default();
    let mut desk = Desk::new(state, g, true);
    let (w, h) = window.unwrap_or_else(|| (beside(g.size.0), g.size.1));
    desk.resize(g, ((w * scale).round() as u32, (h * scale).round() as u32), scale);
    let p = pictures.of(g, &mut gpu, folder, Some(&mut desk));
    let mut scene = Scene::new(g, p, scale);
    let mut sheet = Sheet::default();
    let beside = |name: &str| Path::new(file).with_file_name(name).to_string_lossy().to_string();
    for step in script {
        let mut picture = |desk: &mut Desk, g: &mut Graph, file: &str| -> Result<(), String> {
            if std::mem::take(&mut desk.other) {
                let p = pictures.of(g, &mut gpu, folder, Some(desk));
                scene.renew(g, p);
            }
            desk.marks(g, &mut scene);
            scene.draw(g, &mut sheet);
            desk.drawn(&scene);
            desk.update(g);
            let (w, h) = desk.window;
            save(&mut gpu, &mut sheet, Some(desk.side()), w, h, file)
        };
        if let Some(name) = step["picture"].as_str() {
            picture(&mut desk, g, &beside(&format!("{name}.png")))?;
        } else if let Some(name) = step["state"].as_str() {
            crate::versions::write(desk.state(g), std::path::Path::new(&beside(&format!("{name}.json"))))?;
        } else if desk.step(g, step)?.is_none() {
            crate::play::play(g, &Json::from(vec![step.clone()]), false, None, None)?;
        }
    }
    if std::mem::take(&mut desk.other) {
        let p = pictures.of(g, &mut gpu, folder, Some(&mut desk));
        scene.renew(g, p);
    }
    desk.marks(g, &mut scene);
    scene.draw(g, &mut sheet);
    desk.update(g);
    let (w, h) = desk.window;
    save(&mut gpu, &mut sheet, Some(desk.side()), w, h, file)
}
/// how wide a window is whose graph is so wide, with the list beside it
pub fn beside(graph: f64) -> f64 {
    // the list is a fifth of the window and 160 pixels, between 320 and 500
    [(graph + 160.0) / 0.8, graph + 320.0, graph + 500.0].into_iter().find(|w| (w - (w * 0.2 + 160.0).clamp(320.0, 500.0) - graph).abs() < 0.5).unwrap_or(graph + 400.0)
}
fn save(gpu: &mut Gpu, sheet: &mut Sheet, side: Option<&mut Side>, w: u32, h: u32, file: &str) -> Result<(), String> {
    let data = gpu.picture_of(sheet, side, w, h);
    image::save_buffer(file, &data, w, h, image::ColorType::Rgba8).map_err(|e| format!("{file}: {e}"))
}

struct Running {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    scene: Scene,
    pictures: Pictures,
}

struct App<'a> {
    g: &'a mut Graph,
    o: Options,
    /// the list, the part of the graph that is seen, the mouse
    desk: Desk,
    /// the file it was opened from, or was last saved to
    file: Option<std::path::PathBuf>,
    /// that file may be written over: it was saved here before
    own: bool,
    /// a size was asked for: the window has it, however large the screen is
    asked: bool,
    running: Option<Running>,
    sheet: Sheet,
    last: Sheet,
    last_tick: Option<Instant>,
    began: Instant,
    step: usize,
    since: Instant,
    scene: String,
    failed: Option<String>,
    told: String,
    /// milliseconds, by scene: ticks, clicks, frames made, frames drawn by the card, from picture to picture
    times: Vec<(String, [Vec<f64>; 5])>,
    last_frame: Option<Instant>,
    /// Ctrl, Alt ...
    held: ModifiersState,
}

pub fn run(g: &mut Graph, state: &Json, o: Options, asked: Option<(f64, f64)>) -> Result<(), String> {
    let saved = |k: &str, or: f64| g.graph["viewport"][k].as_f64().unwrap_or(or);
    // the window has the proportions the graph was saved with
    let (x, y) = ([saved("xmin", -10.0), saved("xmax", 10.0)], [saved("ymin", -10.0), saved("ymax", 10.0)]);
    let shape = ((x[1] - x[0]) / (y[1] - y[0])).clamp(0.4, 3.0);
    let size = asked.unwrap_or(if shape > 1.3 { (1200.0, (1200.0 / shape).round()) } else { ((850.0 * shape).round(), 850.0) });
    let mut events = EventLoop::builder();
    // this runs on the thread with the deep stack
    #[cfg(windows)]
    winit::platform::windows::EventLoopBuilderExtWindows::with_any_thread(&mut events, true);
    #[cfg(target_os = "linux")]
    {
        winit::platform::x11::EventLoopBuilderExtX11::with_any_thread(&mut events, true);
        winit::platform::wayland::EventLoopBuilderExtWayland::with_any_thread(&mut events, true);
    }
    let events = events.build().map_err(|e| e.to_string())?;
    let desk = Desk::new(state, g, o.panel);
    let file = o.file.clone();
    let mut a = App {
        g, o, desk, file, own: false, asked: asked.is_some(), running: None, sheet: Sheet::default(), last: Sheet::default(), last_tick: None, began: Instant::now(),
        step: 0, since: Instant::now(), scene: String::new(), failed: None, told: String::new(), times: vec![], last_frame: None, held: ModifiersState::empty(),
    };
    a.g.size = size;
    events.run_app(&mut a).map_err(|e| e.to_string())?;
    if let Some(e) = a.failed {
        return Err(e);
    }
    if a.measuring() {
        println!("milliseconds, median / worst; how many");
        println!("{:12} {:>22} {:>22} {:>22} {:>22} {:>22}", "scene", "tick", "click", "frame, processor", "frame, graphics card", "picture to picture");
        for (scene, times) in &mut a.times {
            let mut line = format!("{:12}", if scene.is_empty() { "(between)" } else { scene });
            for t in times {
                t.sort_by(f64::total_cmp);
                line += &t.last().map_or(format!(" {:>22}", "-"), |last| format!(" {:7.3} /{:7.3} {:5}", t[(t.len() - 1) / 2], last, t.len()));
            }
            println!("{line}");
        }
    }
    Ok(())
}

impl App<'_> {
    fn open(&mut self, events: &ActiveEventLoop) -> Result<Running, String> {
        // the graph keeps its proportions, the list comes beside it; all of it fits the screen
        let (mut w, mut h) = self.g.size;
        let list = if self.desk.panel.open { beside(w) - w } else { 0.0 };
        if let Some(m) = events.primary_monitor().or_else(|| events.available_monitors().next()).filter(|_| !self.asked) {
            let (most, s) = (m.size(), m.scale_factor());
            let fits = ((most.width as f64 / s * 0.97 - list) / w).min((most.height as f64 / s - 90.0) / h);
            if fits > 0.2 && fits < 1.0 {
                (w, h) = ((w * fits).round(), (h * fits).round());
            }
        }
        let looks = Window::default_attributes().with_title("Hotplot").with_inner_size(LogicalSize::new(w + list, h)).with_active(!self.measuring()).with_visible(false);
        let window = Arc::new(events.create_window(looks).map_err(|e| e.to_string())?);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(Box::new(events.owned_display_handle())));
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let (mut gpu, adapter) = Gpu::new(&instance, Some(&surface))?;
        let size = window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("this graphics card can't draw into a window")?;
        if !surface.get_capabilities(&adapter).formats.contains(&FORMAT) {
            return Err(format!("the window doesn't take the colours as {FORMAT:?}"));
        }
        (config.format, config.present_mode, config.desired_maximum_frame_latency) = (FORMAT, wgpu::PresentMode::AutoVsync, 1);
        surface.configure(&gpu.device, &config);
        let start = Instant::now();
        // times are only told with everything there
        let mut all = Pictures { window: (!self.measuring()).then(|| window.clone()), ..Default::default() };
        let p = all.of(self.g, &mut gpu, &self.o.folder, Some(&mut self.desk));
        eprintln!("drawing with {}; {} pictures ready in {:.0} ms", gpu.name, p.1.len(), start.elapsed().as_secs_f64() * 1e3);
        let scene = Scene::new(self.g, p, window.scale_factor());
        window.set_visible(true);
        Ok(Running { window, surface, config, gpu, scene, pictures: all })
    }

    /// the window has another size
    fn fit(&mut self) {
        let Some(r) = &mut self.running else { return };
        let size = r.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        (r.config.width, r.config.height) = (size.width, size.height);
        r.surface.configure(&r.gpu.device, &r.config);
        r.scene.scale = r.window.scale_factor();
        self.desk.resize(self.g, (size.width, size.height), r.scene.scale);
        self.last_frame = None;
    }

    /// what a click did
    fn clicked(&mut self, done: Option<crate::play::Done>) {
        for ms in std::mem::take(&mut self.desk.clicks) {
            self.note(1, ms);
        }
        if let Some(d) = done {
            self.say(d.error);
        }
    }
    /// an action in error writes nothing: told once
    fn say(&mut self, error: Option<std::rc::Rc<str>>) {
        if let Some(e) = error.filter(|e| **e != *self.told) {
            eprintln!("the action is in error: {e}");
            self.told = e.to_string();
        }
    }

    /// What the list asked of the window; true if it is to be closed.
    fn do_wanted(&mut self) -> bool {
        for w in std::mem::take(&mut self.desk.wants) {
            let ask = || rfd::FileDialog::new().add_filter("Desmos graph (JSON)", &["json"]);
            match w {
                Want::Close => return true,
                Want::Copy(text) => {
                    if let Err(e) = arboard::Clipboard::new().and_then(|mut c| c.set_text(text)) {
                        eprintln!("nothing was copied: {e}");
                    }
                }
                Want::Link(url) => link(&url),
                Want::Save(other) => {
                    // the file it was opened from isn't written over without being asked
                    let to = if self.own && !other { self.file.clone() } else {
                        let name = self.file.as_ref().and_then(|f| f.file_name()).map_or("graph.json".into(), |n| n.to_string_lossy().to_string());
                        let d = ask().set_file_name(name);
                        match self.file.as_ref().and_then(|f| f.parent()).filter(|p| p.is_dir()) { Some(p) => d.set_directory(p), None => d }.save_file()
                    };
                    let how = match &to {
                        None => Err("The graph was not saved.".into()),
                        Some(f) => {
                            let state = self.desk.state(self.g);
                            crate::versions::write(state, f).map(|_| f.file_name().unwrap_or_default().to_string_lossy().to_string())
                        }
                    };
                    if how.is_ok() {
                        (self.file, self.own) = (to, true);
                        self.title();
                    }
                    self.desk.saved(how);
                }
                Want::Open => {
                    let Some(f) = ask().pick_file() else { continue };
                    match crate::versions::read(&f).and_then(|j| self.desk.open(self.g, &j).map_err(|e| format!("{}: {e}", f.display()))) {
                        Ok(()) => (self.file, self.own) = (Some(f), false),
                        Err(e) => self.desk.saved(Err(e)),
                    }
                    self.title();
                }
                Want::New => {
                    let _ = self.desk.open(self.g, &crate::doc::Doc::blank());
                    (self.file, self.own) = (None, false);
                    self.title();
                }
                Want::Picture(id) => {
                    let Some(f) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "gif", "webp"]).pick_file() else { continue };
                    match crate::pictures::written(&f) {
                        Ok((url, size)) => self.desk.picture(self.g, &id, &f.file_stem().unwrap_or_default().to_string_lossy(), url, size),
                        Err(e) => self.desk.saved(Err(e)),
                    }
                }
            }
        }
        false
    }
    fn title(&self) {
        if let Some(r) = &self.running {
            r.window.set_title(&self.file.as_ref().and_then(|f| f.file_stem()).map_or("Hotplot".into(), |n| format!("{} - Hotplot", n.to_string_lossy())));
        }
    }

    /// how long until the next tick is due, in milliseconds
    fn due(&mut self) -> f64 {
        match self.last_tick {
            _ if !self.desk.panel.ui.playing || self.g.ticker.is_none() => f64::INFINITY,
            None => 0.0,
            Some(t) => self.g.least_step() - SOONER - t.elapsed().as_secs_f64() * 1e3,
        }
    }

    fn frame(&mut self, events: &ActiveEventLoop) {
        let time = self.began.elapsed().as_secs_f64();
        let done = match self.steps() {
            Ok(done) => done,
            Err(e) => {
                self.failed = Some(e);
                return events.exit();
            }
        };
        self.desk.at(self.g, time * 1e3);
        if self.do_wanted() {
            return events.exit();
        }
        if !self.desk.panel.ui.playing {
            self.last_tick = None;
        }
        if self.due() <= 0.0 {
            let now = Instant::now();
            // the first one only starts the clock
            if let Some(last) = self.last_tick {
                let dt = (now - last).as_secs_f64() * 1e3;
                let done = self.g.tick(dt.round());
                self.note(0, now.elapsed().as_secs_f64() * 1e3);
                self.say(done.error);
            }
            self.last_tick = Some(now);
            self.desk.again = true;
        }
        if std::mem::take(&mut self.desk.again) {
            self.draw();
        }
        if done || self.o.seconds.is_some_and(|s| time >= s) {
            if let (Some(file), Some(r)) = (&self.o.shot, &mut self.running) {
                self.desk.update(self.g);
                self.failed = save(&mut r.gpu, &mut self.sheet, Some(self.desk.side()), r.config.width, r.config.height, file).err();
            }
            events.exit();
        }
    }

    /// the script, in the time of the clock on the wall; true when it is over
    fn steps(&mut self) -> Result<bool, String> {
        while let Some(step) = self.o.script.get(self.step) {
            if let Some(name) = step["scene"].as_str() {
                self.scene = name.into();
            } else if step["set"].is_object() {
                crate::play::set(self.g, &step["set"])?;
                self.desk.again = true;
            } else if !step["click"].is_null() {
                let step = step.clone();
                let [x, y] = crate::play::place(self.g, &step["click"])?;
                let done = self.desk.click(self.g, x, y);
                self.clicked(Some(done));
            } else if let Some(until) = step["until"].as_str() {
                if self.g.eval(&format!("\\left\\{{{until}:1,0\\right\\}}"))?.0.num().v() != 1.0 {
                    if self.since.elapsed().as_secs() > 60 {
                        return Err(format!("after a minute still not {until}"));
                    }
                    return Ok(false);
                }
            } else if step["tick"].is_null() {
                let step = step.clone();
                if let Some(done) = self.desk.step(self.g, &step)? {
                    self.clicked(done);
                }
            } else if self.since.elapsed().as_secs_f64() * 1e3 < step["for"].as_f64().unwrap_or(0.0) {
                return Ok(false);
            }
            self.step += 1;
            self.since = Instant::now();
        }
        Ok(!self.o.script.is_empty())
    }
    fn note(&mut self, what: usize, ms: f64) {
        if self.measuring() {
            let at = self.times.iter().position(|t| t.0 == self.scene).unwrap_or_else(|| {
                self.times.push((self.scene.clone(), Default::default()));
                self.times.len() - 1
            });
            self.times[at].1[what].push(ms);
        }
    }
    fn measuring(&self) -> bool {
        self.o.seconds.is_some() || !self.o.script.is_empty()
    }

    fn draw(&mut self) {
        let Some(r) = &mut self.running else { return };
        let start = Instant::now();
        std::mem::swap(&mut self.sheet, &mut self.last);
        if std::mem::take(&mut self.desk.other) || r.pictures.new() {
            let p = r.pictures.of(self.g, &mut r.gpu, &self.o.folder, Some(&mut self.desk));
            r.scene.renew(self.g, p);
        }
        self.desk.marks(self.g, &mut r.scene);
        r.scene.draw(self.g, &mut self.sheet);
        self.desk.drawn(&r.scene);
        let list = self.desk.update(self.g);
        if !list && self.sheet.same(&self.last) && self.last_frame.is_some() && self.sheet.new_words.is_empty() {
            return self.note(2, start.elapsed().as_secs_f64() * 1e3);
        }
        let made = start.elapsed();
        use wgpu::CurrentSurfaceTexture::*;
        let texture = match r.surface.get_current_texture() {
            Success(t) => t,
            Suboptimal(_) | Outdated | Lost => {
                r.surface.configure(&r.gpu.device, &r.config);
                self.desk.again = true;
                self.last_frame = None;
                return;
            }
            _ => {
                self.last_frame = None;                                        // not to be seen now
                return;
            }
        };
        let card = Instant::now();
        r.gpu.draw(&mut self.sheet, Some(self.desk.side()), &texture.texture.create_view(&Default::default()), r.config.width, r.config.height);
        let sent = (made + card.elapsed()).as_secs_f64() * 1e3;
        let measuring = self.o.seconds.is_some() || !self.o.script.is_empty();
        if measuring {
            r.gpu.wait();
        }
        let drawn = card.elapsed().as_secs_f64() * 1e3;
        r.window.pre_present_notify();
        r.gpu.queue.present(texture);
        if measuring {
            self.note(2, sent);
            self.note(3, drawn);
            if let Some(l) = self.last_frame {
                self.note(4, l.elapsed().as_secs_f64() * 1e3);
            }
        }
        self.last_frame = Some(Instant::now());
    }
}

/// a picture this much before a tick is due is the one that gets it, in milliseconds
const SOONER: f64 = 8.0;

impl ApplicationHandler for App<'_> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        match self.open(events) {
            Ok(r) => self.running = Some(r),
            Err(e) => {
                self.failed = Some(e);
                return events.exit();
            }
        }
        self.fit();
        self.began = Instant::now();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => self.desk.close(self.g),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.fit(),
            WindowEvent::RedrawRequested => {
                self.last_frame = None;
                self.desk.again = true;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let icon = match self.desk.move_to(self.g, position.x, position.y) {
                    Cursor::Plain => CursorIcon::Default,
                    Cursor::Hand => CursorIcon::Pointer,
                    Cursor::Grab => CursorIcon::Grab,
                    Cursor::Grabbing => CursorIcon::Grabbing,
                    Cursor::Text => CursorIcon::Text,
                    Cursor::Edge => CursorIcon::EwResize,
                    Cursor::Move => CursorIcon::Move,
                    Cursor::Up => CursorIcon::NsResize,
                    Cursor::Both => CursorIcon::NeswResize,
                };
                if let Some(r) = &self.running {
                    r.window.set_cursor(icon);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if state == ElementState::Pressed {
                    self.desk.press(self.g);
                } else {
                    let done = self.desk.release(self.g);
                    self.clicked(done);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => self.desk.wheel(self.g, match delta {
                MouseScrollDelta::LineDelta(_, y) => y as f64,
                MouseScrollDelta::PixelDelta(p) => p.y / self.desk.scale / 100.0,
            }),
            WindowEvent::ModifiersChanged(m) => {
                self.held = m.state();
                self.desk.shift(self.g, self.held.shift_key());
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                // the right Alt key writes signs: Windows says Ctrl and Alt then
                let (ctrl, alt) = (self.held.control_key() || self.held.super_key(), self.held.alt_key());
                let sign = ctrl && alt && event.text.as_ref().is_some_and(|t| t.chars().all(|c| !c.is_control() && !c.is_ascii_alphanumeric() && !matches!(c, '=' | '+' | '-')));
                let m = Mods { shift: self.held.shift_key(), ctrl: ctrl && !sign, alt: alt && !sign };
                let key = match &event.logical_key {
                    Key::Named(n) => match n {
                        NamedKey::Backspace => Typed::Back,
                        NamedKey::Delete => Typed::Delete,
                        NamedKey::ArrowLeft => Typed::Left,
                        NamedKey::ArrowRight => Typed::Right,
                        NamedKey::ArrowUp => Typed::Up,
                        NamedKey::ArrowDown => Typed::Down,
                        NamedKey::Home => Typed::Home,
                        NamedKey::End => Typed::End,
                        NamedKey::Tab => Typed::Tab,
                        NamedKey::Enter => Typed::Enter,
                        NamedKey::Escape if !event.repeat => Typed::Escape,
                        NamedKey::Space if !event.repeat || self.desk.typing() => Typed::Text(" ".into()),
                        NamedKey::PageUp | NamedKey::PageDown => return self.desk.page(self.g, *n == NamedKey::PageUp),
                        _ => return,
                    },
                    Key::Character(c) if m.ctrl && !m.alt && c.eq_ignore_ascii_case("v") => {
                        if let Ok(t) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                            self.desk.paste(self.g, &t);
                        }
                        return;
                    }
                    // with Ctrl the text is a control sign; the key itself says which
                    Key::Character(c) if m.ctrl => match event.physical_key {
                        winit::keyboard::PhysicalKey::Code(k) if m.alt => Typed::Text(plain_key(k).map_or(c.to_string(), String::from)),
                        _ => Typed::Text(c.to_string()),
                    },
                    Key::Character(c) => Typed::Text(event.text.as_ref().map_or(c.to_string(), |t| t.to_string())),
                    _ => return,
                };
                self.desk.key(self.g, key, m);
            }
            WindowEvent::DroppedFile(f) => {
                if crate::pictures::written(&f).is_ok() {
                    if let Ok((url, size)) = crate::pictures::written(&f) {
                        self.desk.picture(self.g, &"".into(), &f.file_stem().unwrap_or_default().to_string_lossy(), url, size);
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if self.running.is_none() {
            return;
        }
        self.frame(events);
        // sleep until there is something to do; a picture that was shown has waited for the screen already
        let mut wait = if self.desk.again || !self.desk.wants.is_empty() { 1.0 } else { self.due().min(self.desk.due()).max(1.0) };
        if self.measuring() {
            wait = wait.min(2.0);
        }
        events.set_control_flow(if wait.is_finite() { ControlFlow::WaitUntil(Instant::now() + Duration::from_secs_f64(wait / 1e3)) } else { ControlFlow::Wait });
    }
}

/// letters under Ctrl and Alt, whatever the keyboard writes with them
fn plain_key(k: winit::keyboard::KeyCode) -> Option<&'static str> {
    use winit::keyboard::KeyCode::*;
    Some(match k { KeyX => "x", KeyT => "t", KeyF => "f", KeyO => "o", KeyN => "n", KeyD => "d", KeyP => "p", KeyG => "g", Equal | NumpadAdd => "=", Minus | NumpadSubtract => "-", Digit0 | Numpad0 => "0", _ => return None })
}
/// an address of a note, in the browser of the system; only those of the web
fn link(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    #[cfg(windows)]
    let done = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let done = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let done = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(e) = done {
        eprintln!("{url} was not opened: {e}");
    }
}
