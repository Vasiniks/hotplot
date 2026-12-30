//! `run`: a window that draws the graph and the list of its items, runs its ticker and takes clicks; `shot`: the same picture into a file.
use crate::desk::{Desk, Want};
use crate::field::{Key as Typed, Mods};
use crate::gpu::Gpu;
use crate::graph::Graph;
use crate::panel::Side;
use crate::pen::Cursor;
use crate::scene::{Scene, Sheet};
use crate::stage::{Pictures, Screen, Stage};
use pollster::block_on;
use serde_json::Value as Json;
use std::path::Path;
use std::sync::Arc;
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

/// WGPU_BACKEND (vulkan, dx12, gl) chooses how the card is spoken to
fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env())
}
/// `live`: as a window shows it once everything is worked out
pub fn shot(g: &mut Graph, folder: &Path, file: &str, scale: f64, times: usize, mouse: &[Json], live: bool) -> Result<(), String> {
    let (mut gpu, _) = block_on(Gpu::new(&instance(), None))?;
    let p = Pictures::new(folder.into(), None).of(g, &mut gpu, None);
    let mut scene = Scene::new(g, p, scale);
    let mut sheet = Sheet::default();
    if live { scene.for_window(&gpu) }
    scene.draw(g, &mut sheet);
    while let Some(ms) = scene.due().filter(|_| live) {
        std::thread::sleep(Duration::from_secs_f64(ms / 1e3));
        scene.draw(g, &mut sheet);
    }
    if live { println!("{} areas drawn by the card itself", sheet.areas.len()) }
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
/// How long a picture takes while the paper is dragged, while it is zoomed, and while time goes by (sliders between two ends and the ticker):
/// `times` pictures of each, 60 a second, as tools/smooth.mjs moves Desmos. Printed: the median and the worst twentieth, what the processor did
/// of it, and in how many pictures a curve was still an older one, moved.
/// `seconds`: each movement takes so long, with as many pictures as there can be, as a browser without a screen shows them.
pub fn smooth(g: &mut Graph, folder: &Path, scale: f64, times: usize, seconds: Option<f64>) -> Result<(), String> {
    let (mut gpu, _) = block_on(Gpu::new(&instance(), None))?;
    let p = Pictures::new(folder.into(), None).of(g, &mut gpu, None);
    let mut scene = Scene::new(g, p, scale);
    scene.for_window(&gpu);
    gpu.areas.at_once = false;
    let mut sheet = Sheet::default();
    let (size, home) = (g.size, g.viewport);
    let (w, h) = ((size.0 * scale).round() as u32, (size.1 * scale).round() as u32);
    let view = gpu.canvas(w, h).create_view(&Default::default());
    println!("{} at {w} x {h}; milliseconds: median, worst twentieth", gpu.name);
    // those between two ends
    let sliders: Vec<_> = (0..g.items.len()).filter_map(|i| if g.items[i].json["slider"]["hardMin"] == true { g.slider(i) } else { None }).filter(|s| s.def != u32::MAX).collect();
    let mut picture = |g: &mut Graph| -> ([f64; 2], bool, Vec<u64>) {
        let start = Instant::now();
        scene.draw(g, &mut sheet);
        let made = start.elapsed().as_secs_f64() * 1e3;
        gpu.draw(&mut sheet, None, &view, w, h);
        gpu.wait();
        ([start.elapsed().as_secs_f64() * 1e3, made], scene.behind() || gpu.areas.behind(), sheet.meshes.iter().map(|m| m.0.id).chain(sheet.areas.iter().map(|a| a.stamp())).collect())
    };
    let settled = |g: &mut Graph, picture: &mut dyn FnMut(&mut Graph) -> ([f64; 2], bool, Vec<u64>)| -> f64 {
        let start = Instant::now();
        while picture(g).1 {
            std::thread::sleep(Duration::from_millis(1));
        }
        start.elapsed().as_secs_f64() * 1e3
    };
    println!("the first picture was whole after {:.1}", settled(g, &mut picture));
    for what in ["still", "dragged", "zoomed", "time"] {
        let mut all: Vec<[f64; 2]> = vec![];
        let (mut late, mut new, mut last) = (0, 0, vec![]);
        let start = Instant::now();
        for k in 1.. {
            let begun = Instant::now();
            let t = seconds.map_or(k as f64 / times as f64, |s| (start.elapsed().as_secs_f64() / s).min(1.0));
            if let Some(v) = crate::play::moved(what, home, size, t) {
                g.see(v, size);
            }
            if what == "time" {
                g.now += 1;
                for s in &sliders {
                    g.set_value(s.def, crate::value::Val::Num(crate::num::float(s.from + (s.to - s.from) * t)), crate::value::Ty::Num);
                }
                g.tick(1000.0 / 60.0);
            }
            let before = begun.elapsed().as_secs_f64() * 1e3;
            let (took, old, shows) = picture(g);
            all.push(took.map(|t| t + before));
            late += old as usize;
            if last != shows { new += 1 }
            last = shows;
            if t >= 1.0 { break }
            if seconds.is_none() { std::thread::sleep(Duration::from_secs_f64(1.0 / 60.0).saturating_sub(begun.elapsed())) }
        }
        let most = all.iter().map(|a| a[0]).fold(0.0, f64::max);
        let of = |k: usize| { let mut t: Vec<f64> = all.iter().map(|a| a[k]).collect(); t.sort_by(f64::total_cmp); [t[t.len() / 2], t[(t.len() * 19 / 20).min(t.len() - 1)]] };
        let ([a, b], [c, d]) = (of(0), of(1));
        println!("{what:8} {a:7.2} {b:7.2}   processor {c:7.2} {d:7.2}   longest {most:.1}, {} pictures, new curves {new} times, {late} older ones, whole again after {:.1}", all.len(), settled(g, &mut picture));
        g.see(home, size);
        settled(g, &mut picture);
    }
    Ok(())
}
/// The whole window as `run` would show it, the list and a graph of g.size beside it, on a screen with this scaling, after the steps of a script.
/// {"picture": "name"} and {"state": "name"} in it write name.png and name.json beside `file`.
pub fn shot_of_window(g: &mut Graph, state: &Json, folder: &Path, file: &str, window: Option<(f64, f64)>, scale: f64, script: &[Json]) -> Result<(), String> {
    let (mut gpu, _) = block_on(Gpu::new(&instance(), None))?;
    let mut pictures = Pictures::new(folder.into(), None);
    let mut desk = Desk::new(state, g, true);
    let (w, h) = window.unwrap_or_else(|| (beside(g.size.0), g.size.1));
    desk.resize(g, ((w * scale).round() as u32, (h * scale).round() as u32), scale);
    let p = pictures.of(g, &mut gpu, Some(&mut desk));
    let mut scene = Scene::new(g, p, scale);
    let mut sheet = Sheet::default();
    let beside = |name: &str| Path::new(file).with_file_name(name).to_string_lossy().to_string();
    for step in script {
        let mut picture = |desk: &mut Desk, g: &mut Graph, file: &str| -> Result<(), String> {
            if std::mem::take(&mut desk.other) {
                let p = pictures.of(g, &mut gpu, Some(desk));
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
        let p = pictures.of(g, &mut gpu, Some(&mut desk));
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

struct App<'a> {
    g: &'a mut Graph,
    o: Options,
    stage: Stage,
    window: Option<Arc<Window>>,
    /// the file it was opened from, or was last saved to
    file: Option<std::path::PathBuf>,
    /// that file may be written over: it was saved here before
    own: bool,
    /// a size was asked for: the window has it, however large the screen is
    asked: bool,
    began: Instant,
    step: usize,
    since: Instant,
    scene: String,
    failed: Option<String>,
    /// milliseconds, by scene: ticks, clicks, frames made, frames drawn by the card, from picture to picture
    times: Vec<(String, [Vec<f64>; 5])>,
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
        g, o, stage: Stage::new(desk), window: None, file, own: false, asked: asked.is_some(), began: Instant::now(),
        step: 0, since: Instant::now(), scene: String::new(), failed: None, times: vec![], held: ModifiersState::empty(),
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
    fn open(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        // the graph keeps its proportions, the list comes beside it; all of it fits the screen
        let (mut w, mut h) = self.g.size;
        let list = if self.stage.desk.panel.open { beside(w) - w } else { 0.0 };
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
        let size = window.inner_size();
        let card = block_on(Screen::card(&instance, &surface, (size.width, size.height)))?;
        let start = Instant::now();
        let again = window.clone();
        // times are only told with everything there
        let pictures = Pictures::new(self.o.folder.clone(), if self.measuring() { None } else { Some(Arc::new(move || again.request_redraw())) });
        let screen = Screen::new(self.g, &mut self.stage.desk, surface, card, pictures, window.scale_factor());
        eprintln!("drawing with {}; {} pictures ready in {:.0} ms", screen.gpu.name, screen.pictures().len(), start.elapsed().as_secs_f64() * 1e3);
        window.set_visible(true);
        (self.stage.screen, self.window) = (Some(screen), Some(window));
        Ok(())
    }

    /// the window has another size
    fn fit(&mut self) {
        let Some(w) = &self.window else { return };
        let size = w.inner_size();
        self.stage.fit(self.g, (size.width, size.height), w.scale_factor());
    }

    /// what a click did
    fn clicked(&mut self, done: Option<crate::play::Done>) {
        for ms in std::mem::take(&mut self.stage.desk.clicks) {
            self.note(1, ms);
        }
        if let Some(d) = done {
            self.stage.say(d.error);
        }
    }

    /// What the list asked of the window; true if it is to be closed.
    fn do_wanted(&mut self) -> bool {
        for w in std::mem::take(&mut self.stage.desk.wants) {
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
                            let state = self.stage.desk.state(self.g);
                            crate::versions::write(state, f).map(|_| f.file_name().unwrap_or_default().to_string_lossy().to_string())
                        }
                    };
                    if how.is_ok() {
                        (self.file, self.own) = (to, true);
                        self.title();
                    }
                    self.stage.desk.saved(how);
                }
                Want::Open => {
                    let Some(f) = ask().pick_file() else { continue };
                    match crate::versions::read(&f).and_then(|j| self.stage.desk.open(self.g, &j).map_err(|e| format!("{}: {e}", f.display()))) {
                        Ok(()) => (self.file, self.own) = (Some(f), false),
                        Err(e) => self.stage.desk.saved(Err(e)),
                    }
                    self.title();
                }
                Want::New => {
                    let _ = self.stage.desk.open(self.g, &crate::doc::Doc::blank());
                    (self.file, self.own) = (None, false);
                    self.title();
                }
                Want::Picture(id) => {
                    let Some(f) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "gif", "webp"]).pick_file() else { continue };
                    match crate::pictures::written(&f) {
                        Ok((url, size)) => self.stage.desk.picture(self.g, &id, &f.file_stem().unwrap_or_default().to_string_lossy(), url, size),
                        Err(e) => self.stage.desk.saved(Err(e)),
                    }
                }
            }
        }
        false
    }
    fn title(&self) {
        if let Some(w) = &self.window {
            w.set_title(&self.file.as_ref().and_then(|f| f.file_stem()).map_or("Hotplot".into(), |n| format!("{} - Hotplot", n.to_string_lossy())));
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
        self.stage.desk.at(self.g, time * 1e3);
        if self.do_wanted() {
            return events.exit();
        }
        if let Some((done, ms)) = self.stage.tick(self.g) {
            self.note(0, ms);
            self.stage.say(done.error);
        }
        self.draw();
        if done || self.o.seconds.is_some_and(|s| time >= s) {
            let s = &mut self.stage;
            if let (Some(file), Some(r)) = (&self.o.shot, &mut s.screen) {
                s.desk.update(self.g);
                self.failed = save(&mut r.gpu, &mut s.sheet, Some(s.desk.side()), r.config.width, r.config.height, file).err();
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
                self.stage.desk.again = true;
            } else if !step["click"].is_null() {
                let step = step.clone();
                let [x, y] = crate::play::place(self.g, &step["click"])?;
                let done = self.stage.desk.click(self.g, x, y);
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
                if let Some(done) = self.stage.desk.step(self.g, &step)? {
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
        let (measuring, window) = (self.measuring(), self.window.clone());
        let Some(took) = self.stage.draw(self.g, measuring, || if let Some(w) = window { w.pre_present_notify() }) else { return };
        self.note(2, took.made);
        if let Some((drawn, since)) = took.drawn {
            self.note(3, drawn);
            since.map(|ms| self.note(4, ms));
        }
    }
}

impl ApplicationHandler for App<'_> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        if let Err(e) = self.open(events) {
            self.failed = Some(e);
            return events.exit();
        }
        self.fit();
        self.began = Instant::now();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => self.stage.desk.close(self.g),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.fit(),
            WindowEvent::RedrawRequested => self.stage.refresh(),
            WindowEvent::CursorMoved { position, .. } => {
                let icon = match self.stage.desk.move_to(self.g, position.x, position.y) {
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
                if let Some(w) = &self.window {
                    w.set_cursor(icon);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if state == ElementState::Pressed {
                    self.stage.desk.press(self.g);
                } else {
                    let done = self.stage.desk.release(self.g);
                    self.clicked(done);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => self.stage.desk.wheel(self.g, match delta {
                MouseScrollDelta::LineDelta(_, y) => y as f64,
                MouseScrollDelta::PixelDelta(p) => p.y / self.stage.desk.scale / 100.0,
            }),
            WindowEvent::ModifiersChanged(m) => {
                self.held = m.state();
                self.stage.desk.shift(self.g, self.held.shift_key());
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
                        NamedKey::Space if !event.repeat || self.stage.desk.typing() => Typed::Text(" ".into()),
                        NamedKey::PageUp | NamedKey::PageDown => return self.stage.desk.page(self.g, *n == NamedKey::PageUp),
                        _ => return,
                    },
                    Key::Character(c) if m.ctrl && !m.alt && c.eq_ignore_ascii_case("v") => {
                        if let Ok(t) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                            self.stage.desk.paste(self.g, &t);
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
                self.stage.desk.key(self.g, key, m);
            }
            WindowEvent::DroppedFile(f) => {
                if crate::pictures::written(&f).is_ok() {
                    if let Ok((url, size)) = crate::pictures::written(&f) {
                        self.stage.desk.picture(self.g, &"".into(), &f.file_stem().unwrap_or_default().to_string_lossy(), url, size);
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if self.window.is_none() {
            return;
        }
        self.frame(events);
        // sleep until there is something to do
        let mut wait = self.stage.rest(self.g);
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
