//! `run`: a window that draws the graph, runs its ticker and takes clicks; `shot`: the same picture into a file.
use crate::gpu::{Gpu, FORMAT};
use crate::graph::{Graph, Kind};
use crate::scene::{Scene, Sheet};
use serde_json::Value as Json;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{CursorIcon, Window, WindowId};

pub struct Options {
    pub folder: std::path::PathBuf,
    /// play this for so long, tell how long frames and ticks took, and close
    pub seconds: Option<f64>,
    /// steps as for `play`, done while the window is open; it closes after the last
    pub script: Vec<Json>,
    /// the window as it was at the end
    pub shot: Option<String>,
}

/// the pictures of a graph on the card; what can't be had is told, with the item's name
pub fn pictures(g: &Graph, gpu: &mut Gpu, folder: &Path) -> (Vec<Option<usize>>, Vec<(u32, u32)>) {
    let mut known: HashMap<&str, usize> = HashMap::new();
    let mut urls: Vec<String> = vec![];
    for i in g.items.iter().filter(|i| i.kind == Kind::Image) {
        let url = i.json["image_url"].as_str().unwrap_or("");
        known.entry(url).or_insert_with(|| { urls.push(url.into()); urls.len() - 1 });
    }
    let mut at = vec![None; urls.len()];
    let mut sizes = vec![];
    for (k, p) in crate::pictures::all(&urls, folder).into_iter().enumerate() {
        match p.and_then(|p| gpu.add_picture(&p).map(|_| (p.width, p.height))) {
            Ok(size) => { at[k] = Some(sizes.len()); sizes.push(size); }
            Err(e) => {
                let who: Vec<&str> = g.items.iter().filter(|i| i.kind == Kind::Image && i.json["image_url"].as_str().unwrap_or("") == urls[k]).map(|i| i.json["name"].as_str().unwrap_or(&i.id)).collect();
                eprintln!("a picture is missing ({}): {:.120}: {e}", who.join(", "), urls[k]);
            }
        }
    }
    let of = g.items.iter().map(|i| if i.kind == Kind::Image { at[known[i.json["image_url"].as_str().unwrap_or("")]] } else { None }).collect();
    (of, sizes)
}

pub fn shot(g: &mut Graph, folder: &Path, file: &str, times: usize) -> Result<(), String> {
    let (mut gpu, _) = Gpu::new(&wgpu::Instance::default(), None)?;
    let p = pictures(g, &mut gpu, folder);
    let mut scene = Scene::new(g, p, 1.0);
    let mut sheet = Sheet::default();
    scene.draw(g, &mut sheet);
    if times > 0 {
        let t = gpu.times(&mut sheet, g.size.0 as u32, g.size.1 as u32, times);
        println!("{}: {} triangles in {} calls, drawn {times} times: median {:.3} ms, worst {:.3} ms", gpu.name, sheet.indices.len() / 3, sheet.parts.len(), t[times / 2], t[times - 1]);
    }
    save(&mut gpu, &mut sheet, g.size.0 as u32, g.size.1 as u32, file)
}
fn save(gpu: &mut Gpu, sheet: &mut Sheet, w: u32, h: u32, file: &str) -> Result<(), String> {
    let data = gpu.picture_of(sheet, w, h);
    image::save_buffer(file, &data, w, h, image::ColorType::Rgba8).map_err(|e| format!("{file}: {e}"))
}

struct Running {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    scene: Scene,
}

struct App<'a> {
    g: &'a mut Graph,
    o: Options,
    /// the sides of the graph as saved; the window shows its width
    saved: [f64; 4],
    running: Option<Running>,
    sheet: Sheet,
    last: Sheet,
    playing: bool,
    last_tick: Option<Instant>,
    mouse: PhysicalPosition<f64>,
    /// what the button went down on: it is clicked when it comes up on the same
    pressed: Option<(usize, u32)>,
    again: bool,
    began: Instant,
    step: usize,
    since: Instant,
    scene: String,
    failed: Option<String>,
    told: String,
    /// milliseconds, by scene: ticks, clicks, frames made, frames drawn by the card, from picture to picture
    times: Vec<(String, [Vec<f64>; 5])>,
    last_frame: Option<Instant>,
}

pub fn run(g: &mut Graph, o: Options, size: Option<(f64, f64)>, playing: bool) -> Result<(), String> {
    let v = g.viewport;
    let saved = |k: &str, or: f64| g.graph["viewport"][k].as_f64().unwrap_or(or);
    // the window has the proportions the graph was saved with
    let (x, y) = ([saved("xmin", -10.0), saved("xmax", 10.0)], [saved("ymin", -10.0), saved("ymax", 10.0)]);
    let shape = ((x[1] - x[0]) / (y[1] - y[0])).clamp(0.4, 3.0);
    let size = size.unwrap_or(if shape > 1.3 { (1200.0, (1200.0 / shape).round()) } else { ((850.0 * shape).round(), 850.0) });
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
    let mut a = App {
        g, o, saved: [x[0], x[1], (v[2] + v[3]) / 2.0, 0.0], running: None, sheet: Sheet::default(), last: Sheet::default(), playing, last_tick: None, mouse: PhysicalPosition::new(-1.0, -1.0), pressed: None, again: true, began: Instant::now(),
        step: 0, since: Instant::now(), scene: String::new(), failed: None, told: String::new(), times: vec![], last_frame: None,
    };
    a.saved[3] = size.1;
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
        let (w, h) = self.g.size;
        let looks = Window::default_attributes().with_title("Hotplot").with_inner_size(LogicalSize::new(w, h)).with_active(!self.measuring()).with_visible(false);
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
        let p = pictures(self.g, &mut gpu, &self.o.folder);
        eprintln!("drawing with {}; {} pictures ready in {:.0} ms", gpu.name, p.1.len(), start.elapsed().as_secs_f64() * 1e3);
        let scene = Scene::new(self.g, p, window.scale_factor());
        window.set_visible(true);
        Ok(Running { window, surface, config, gpu, scene })
    }

    /// the graph keeps its width; the window decides how much of its height is seen
    fn fit(&mut self) {
        let Some(r) = &mut self.running else { return };
        let size = r.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        (r.config.width, r.config.height) = (size.width, size.height);
        r.surface.configure(&r.gpu.device, &r.config);
        r.scene.scale = r.window.scale_factor();
        let (w, h) = (size.width as f64 / r.scene.scale, size.height as f64 / r.scene.scale);
        let [left, right, middle, _] = self.saved;
        let half = (right - left) / 2.0 * h / w;
        self.g.viewport = [left, right, middle - half, middle + half];
        self.g.size = (w, h);
        self.again = true;
    }

    /// the place under the mouse, in the graph; a mouse is on whole pixels
    fn place(&self) -> (f64, f64) {
        let v = self.g.viewport;
        let s = self.running.as_ref().map_or(1.0, |r| r.scene.scale);
        let unit = self.g.size.0 / (v[1] - v[0]);
        (v[0] + (self.mouse.x / s).floor() / unit, v[3] - (self.mouse.y / s).floor() / unit)
    }

    fn click(&mut self, x: f64, y: f64) {
        let start = Instant::now();
        let (_, done) = self.g.click(x, y);
        self.note(1, start.elapsed().as_secs_f64() * 1e3);
        self.say(done.error);
        self.again = true;
    }
    /// an action in error writes nothing: told once
    fn say(&mut self, error: Option<std::rc::Rc<str>>) {
        if let Some(e) = error.filter(|e| **e != *self.told) {
            eprintln!("the action is in error: {e}");
            self.told = e.to_string();
        }
    }

    /// how long until the next tick is due, in milliseconds
    fn due(&mut self) -> f64 {
        match self.last_tick {
            _ if !self.playing || self.g.ticker.is_none() => f64::INFINITY,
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
            self.again = true;
        }
        if std::mem::take(&mut self.again) {
            self.draw();
        }
        if done || self.o.seconds.is_some_and(|s| time >= s) {
            if let (Some(file), Some(r)) = (&self.o.shot, &mut self.running) {
                self.failed = save(&mut r.gpu, &mut self.sheet, r.config.width, r.config.height, file).err();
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
                self.again = true;
            } else if !step["click"].is_null() {
                let step = step.clone();
                let [x, y] = crate::play::place(self.g, &step["click"])?;
                self.click(x, y);
            } else if let Some(until) = step["until"].as_str() {
                if self.g.eval(&format!("\\left\\{{{until}:1,0\\right\\}}"))?.0.num().v() != 1.0 {
                    if self.since.elapsed().as_secs() > 60 {
                        return Err(format!("after a minute still not {until}"));
                    }
                    return Ok(false);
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
        r.scene.draw(self.g, &mut self.sheet);
        if self.sheet.same(&self.last) && self.last_frame.is_some() && self.sheet.new_words.is_empty() {
            return self.note(2, start.elapsed().as_secs_f64() * 1e3);
        }
        let made = start.elapsed();
        use wgpu::CurrentSurfaceTexture::*;
        let texture = match r.surface.get_current_texture() {
            Success(t) => t,
            Suboptimal(_) | Outdated | Lost => {
                r.surface.configure(&r.gpu.device, &r.config);
                self.again = true;
                self.last_frame = None;
                return;
            }
            _ => {
                self.last_frame = None;                                        // not to be seen now
                return;
            }
        };
        let card = Instant::now();
        r.gpu.draw(&mut self.sheet, &texture.texture.create_view(&Default::default()), r.config.width, r.config.height);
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

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.fit(),
            WindowEvent::RedrawRequested => {
                self.last_frame = None;
                self.again = true;
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = position;
                let (x, y) = self.place();
                let hand = self.g.hit(x, y).is_some();
                if let Some(r) = &self.running {
                    r.window.set_cursor(if hand { CursorIcon::Pointer } else { CursorIcon::Default });
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let (x, y) = self.place();
                let on = self.g.hit(x, y);
                if state == ElementState::Pressed {
                    self.pressed = on;
                } else if on.is_some() && self.pressed.take() == on {
                    self.click(x, y);
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => match event.logical_key {
                Key::Named(NamedKey::Space) => {
                    self.playing = !self.playing;
                    self.last_tick = None;
                }
                Key::Named(NamedKey::Escape) => events.exit(),
                _ => {}
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if self.running.is_none() {
            return;
        }
        self.frame(events);
        // sleep until there is something to do; a picture that was shown has waited for the screen already
        let mut wait = if self.again { 1.0 } else { self.due().max(1.0) };
        if self.measuring() {
            wait = wait.min(2.0);
        }
        events.set_control_flow(if wait.is_finite() { ControlFlow::WaitUntil(Instant::now() + Duration::from_secs_f64(wait / 1e3)) } else { ControlFlow::Wait });
    }
}
