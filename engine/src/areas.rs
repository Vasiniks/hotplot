//! Areas and lines of formulas in x and y that the graphics card works out itself, pixel by pixel. The formula becomes a program of the card
//! (shade.rs), made once; what changes (sliders, lists, where the paper is) are numbers that it reads. See area.wgsl for what it does.
use crate::flat::Plan;
use crate::shade;
use crate::tiles::Grid;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const OWN: &str = include_str!("area.wgsl");
const FORMULA: &str = include_str!("formula.wgsl");
/// formula.wgsl, but places are handed on as what they lie between: worked out there they would have only 24 bits
fn twofold() -> String {
    FORMULA.replace("common_part(at.x, at.y)", "fine_part(c, t * vec2f(f32(way != 1), f32(way != 0)))")
}
/// corners around what can be seen: lines and their dashes begin a little outside
pub const AROUND: i32 = 24;
/// a line this wide or wider is left to the processor, in pixels of the graph: the card looks at every pixel that near
pub const WIDEST: f64 = 8.0;
/// what all areas together may take on the card, at the least and for each pixel of the screen, and how many there are at most
/// (a screen of 2560 by 1440 points with one and a half pixels each takes 380 MB for an area with dashes)
pub const ROOM: [u64; 2] = [768 << 20, 128];
pub const MOST: usize = 64;
/// how much of that is kept of single areas, so that other colours need no other calculation
const KEPT: u64 = if cfg!(target_arch = "wasm32") { 128 << 20 } else { 256 << 20 };
/// Steps of formulas that the card may do for one picture while an older one can be shown instead: to begin with, and at the least and the most.
/// How long the card takes for them says what it is from then on.
const BUDGET: [u64; 3] = [200_000_000, 20_000_000, 40_000_000_000];
/// milliseconds that telling the card what to do may take in one picture: with many areas that is more than the work itself
const ORDERS: f64 = 2.0;
/// pixels of new images in one picture: the card has to find and empty the room for them
const NEW: f64 = 4e6;
/// share of the paper's width or height
const STRIP: f64 = 0.05;
/// a pixel of a coarse picture is so many wide and high: the first of these that is little enough work
const COARSE: [i32; 7] = [2, 4, 8, 16, 32, 64, 128];
/// so much more may be done for a picture while nothing moves
const EAGER: f64 = 2.5;
/// Steps in a millisecond, until the card was seen at work.
const SPEED: u64 = 250_000_000;
/// ... and the most of them in one picture until then
const UNKNOWN: f64 = 6e7;
/// ... and with fewer than these it is a slow one
const SLOW: u64 = 35_000_000;
/// ... while a slider moves and the paper doesn't
const PLAYING: f64 = 18.0;
/// With so many times as much work in one picture a coarse one is shown for each step of the slider, until it is less than the other.
const SKETCHED: [f64; 2] = [3.0, 1.5];
/// ... and while the paper moves, at the most
const SHORT: f64 = 10.0;
/// Milliseconds of work in a picture when surely nothing moves anymore
const RESTING: f64 = 22.0;
/// Milliseconds for the first picture of a formula, if nothing moves: while there is nothing at all, while an older one is seen, and while a coarse one
/// is and the formula has a program of its own by now.
const FRESH: [f64; 3] = [12.0, 4.0, 25.0];
/// ... for so many milliseconds: between two steps of a wheel there are pictures in which nothing does
const AT_REST: [f64; 2] = [18.0, 45.0];
/// share of these that a coarse one may take
const ROUGHLY: f64 = 0.7;
/// The steps of an area: 0 values at the corners, 1 borders between them, 2 where there are any, 3 to 9 the way along them for dashes. Then it can be drawn.
const DONE: usize = 10;
/// numbers in a row of their texture
const ROW: usize = 1024;

/// without them everything is worked out by the processor (`--areas processor`)
pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// ... and with `--areas card` the card draws what it can from the beginning
/// for tests: programs of their own aren't used
pub static READ: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

type Made = OnceLock<Option<wgpu::RenderPipeline>>;
/// of one formula: empty until it is ready, None if the card doesn't take it
pub struct Program {
    made: Made,
    /// the formula for the program that reads any (reader.rs), if that can
    steps: Option<crate::reader::Steps>,
    /// ... on the card
    there: OnceLock<wgpu::Buffer>,
    /// its first half is the same for all elements (shade.rs)
    shares: bool,
    /// it counts with numbers of two parts (twofold.rs)
    pub fine: bool,
    /// So many times as long as by its steps the card needs for the values and for the borders (as f32), with a program of its own and with the one that
    /// reads it: some steps are much quicker than thought, and with many borders it looks for their places nearly everywhere.
    dear: [[AtomicU32; 2]; 2],
}
impl Program {
    pub fn ready(&self) -> Option<bool> {
        self.made.get().map(|p| p.is_some())
    }
    fn dear(&self, read: bool, step: usize) -> f64 {
        f32::from_bits(self.dear[read as usize][step].load(Ordering::Relaxed)) as f64
    }
    /// it isn't there yet, but another program can read the formula
    pub fn is_read(&self) -> bool {
        self.steps.is_some() && (self.made.get().is_none() || READ.load(Ordering::Relaxed))
    }
}
/// those that don't hang on the formula
struct Common {
    ways: wgpu::RenderPipeline,
    follow_ways: wgpu::RenderPipeline,
    links: wgpu::RenderPipeline,
    follow: wgpu::RenderPipeline,
    somewhere: wgpu::RenderPipeline,
    /// one area over those below it, and all of them on the screen
    picture: wgpu::RenderPipeline,
    again: wgpu::RenderPipeline,
}
pub struct Programs {
    device: wgpu::Device,
    format: wgpu::TextureFormat,
    /// of pictures that many faint areas are added up in
    finer: wgpu::TextureFormat,
    samples: u32,
    /// of formulas with a program of their own, and of those that are read: how much slower that is hangs on the formula
    budget: [AtomicU64; 2],
    /// steps in a millisecond, as it was lately
    speed: [AtomicU64; 2],
    /// ... as far as the other kind says
    guessed: [std::sync::atomic::AtomicBool; 2],
    /// it was seen at work
    pub known_by_now: std::sync::atomic::AtomicBool,
    /// which of them is at work
    pub reading: std::sync::atomic::AtomicBool,
    groups: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    common: OnceLock<Option<Common>>,
    /// it draws any formula by its steps
    reader: Made,
    /// ... with numbers of two parts
    reader2: Made,
    begun2: std::sync::atomic::AtomicBool,
    /// no steps
    none: OnceLock<wgpu::Buffer>,
    begun: std::sync::atomic::AtomicBool,
    /// something isn't there yet that only the card shows soon
    pub hurry: std::sync::atomic::AtomicBool,
    known: Mutex<HashMap<String, Arc<Program>>>,
}

const CELLS: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;
const LINKS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Uint;
const BLOCKS: wgpu::TextureFormat = wgpu::TextureFormat::R8Uint;

impl Programs {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, finer: wgpu::TextureFormat, samples: u32) -> Arc<Programs> {
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let groups = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None }, count: None },
                texture(1, wgpu::TextureSampleType::Float { filterable: false }),
                texture(2, wgpu::TextureSampleType::Uint),
                texture(3, wgpu::TextureSampleType::Uint),
                texture(4, wgpu::TextureSampleType::Uint),
                texture(5, wgpu::TextureSampleType::Float { filterable: false }),
                wgpu::BindGroupLayoutEntry { binding: 6, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&groups)], immediate_size: 0 });
        Arc::new(Programs { device: device.clone(), format, finer, samples, budget: [(); 2].map(|_| BUDGET[0].into()), speed: [(); 2].map(|_| SPEED.into()), guessed: Default::default(), known_by_now: false.into(), reading: false.into(), groups, layout, common: OnceLock::new(), reader: OnceLock::new(), reader2: OnceLock::new(), begun2: false.into(), none: OnceLock::new(), begun: false.into(), hurry: false.into(), known: Mutex::default() })
    }
    fn pipeline(&self, module: &wgpu::ShaderModule, entry: &str, format: wgpu::TextureFormat, over: bool, samples: u32) -> wgpu::RenderPipeline {
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&self.layout),
            vertex: wgpu::VertexState { module, entry_point: Some("everything"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: over.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview_mask: None,
            cache: None,
        })
    }
    fn module(&self, text: &str) -> wgpu::ShaderModule {
        self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(text.into()) })
    }
    fn common(&self) -> Common {
        let m = self.module(OWN);
        let own = |entry| self.pipeline(&m, entry, LINKS, false, 1);
        Common {
            ways: own("ways"), follow_ways: own("follow_ways"), links: own("links"), follow: own("follow"),
            somewhere: self.pipeline(&m, "somewhere", BLOCKS, false, 1),
            picture: self.pipeline(&m, "picture", self.finer, true, 1),
            again: self.pipeline(&m, "again", self.format, true, self.samples),
        }
    }
    /// makes what doesn't hang on a formula, if nobody did yet. `reads`: also the program that reads any formula (WebGL's drivers can't compile it).
    /// `twofold`: and the one for numbers of two parts (DirectX's older compiler takes a minute for it)
    pub fn begin(self: &Arc<Programs>, reads: bool, twofold: bool) {
        if !twofold && !self.begun2.swap(true, Ordering::Relaxed) { let _ = self.reader2.set(None); }
        if !self.begun.swap(true, Ordering::Relaxed) {
            self.make(|all| { let c = all.common(); move |all: &Programs, fine| { let _ = all.common.set(fine.then_some(c)); } });
            if reads {
                self.make(|all| {
                    let p = all.pipeline(&all.module(&format!("{OWN}\n{FORMULA}\n{}", crate::reader::text())), "formula", CELLS, false, 1);
                    move |all: &Programs, fine| { let _ = all.reader.set(fine.then_some(p)); }
                });
                #[cfg(target_arch = "wasm32")]
                {
                    let all = self.clone();
                    wasm_bindgen_futures::spawn_local(async move { crate::web::pause(1000).await; all.begin_twofold() });
                }
            }
        }
    }
    /// The program that reads any formula with numbers of two parts. It takes the card's driver longest of all, and most graphs never need it: in the page
    /// it is begun when the others had their time, elsewhere when it is needed.
    fn begin_twofold(self: &Arc<Programs>) {
        if !self.begun2.swap(true, Ordering::Relaxed) {
            self.make(|all| {
                let p = all.pipeline(&all.module(&format!("{OWN}\n{}\n{}\n{}", twofold(), crate::twofold::TEXT, crate::reader::text_twofold())), "formula", CELLS, false, 1);
                move |all: &Programs, fine| { let _ = all.reader2.set(fine.then_some(p)); }
            });
        }
    }
    /// The program of a formula. It is made beside the pictures: a card's driver may take long for it.
    pub fn of(self: &Arc<Programs>, shade::Source { text: value, shares, fine }: shade::Source, flat: &crate::flat::Flat) -> Arc<Program> {
        let mut known = self.known.lock().unwrap();
        if let Some(p) = known.get(&value) {
            return p.clone();
        }
        if known.len() > 64 {
            known.retain(|_, p| Arc::strong_count(p) > 1);
        }
        let new = Arc::new(Program { made: OnceLock::new(), steps: if fine { crate::reader::Steps::twofold(flat) } else { crate::reader::Steps::of(flat) }, there: OnceLock::new(), shares, fine, dear: [(); 2].map(|_| [(); 2].map(|_| 1f32.to_bits().into())) });
        known.insert(value.clone(), new.clone());
        drop(known);
        self.begin(true, true);
        if fine { self.begin_twofold() }
        self.hurry.store(false, Ordering::Relaxed);
        let to = new.clone();
        self.make(move |all| {
            let (p, to) = (all.pipeline(&all.module(&if to.fine { format!("{OWN}\n{}\n{}\n{value}", twofold(), crate::twofold::TEXT) } else { format!("{OWN}\n{FORMULA}\n{value}") }), "formula", CELLS, false, 1), to.clone());
            move |_: &Programs, fine| { let _ = to.made.set(fine.then_some(p)); }
        });
        new
    }
    /// Makes something for the card and then tells whether the card took it: what it doesn't take is no reason to stop.
    fn make<T: FnOnce(&Programs, bool) + 'static>(self: &Arc<Programs>, work: impl Fn(&Programs) -> T + crate::crew::Goes + 'static) {
        // a browser that can makes it beside its pictures
        #[cfg(target_arch = "wasm32")]
        if let Some(raw) = self.device.as_webgpu().map(|d| wasm_bindgen::JsValue::from(d.clone())) {
            let all = self.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let (done, fine) = crate::web::beside(&raw, &all.device, || work(&all)).await;
                done(&all, fine);
            });
            return;
        }
        let all = self.clone();
        let asked = move || {
            let guard = all.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let inner = all.device.push_error_scope(wgpu::ErrorFilter::Internal);
            let done = work(&all);
            let (inner, outer) = (inner.pop(), guard.pop());
            async move {
                let e = inner.await.or(outer.await);
                if let Some(e) = &e {
                    if cfg!(debug_assertions) || std::env::var_os("HOTPLOT_CARD").is_some() { crate::tell(&format!("left to the processor: {e}")) }
                }
                done(&all, e.is_none());
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        crate::crew::later(move || pollster::block_on(asked()));
        // A browser shows nothing while its driver reads a program. What the processor has soon is seen first.
        #[cfg(target_arch = "wasm32")]
        {
            let all = self.clone();
            wasm_bindgen_futures::spawn_local(async move {
                for _ in 0..15 {
                    if all.hurry.load(Ordering::Relaxed) { break }
                    crate::web::pause(4).await;
                }
                asked().await
            });
        }
    }
    /// how many corners there may be in a row: names of places on lines (area.wgsl) have 13 bits for each side
    pub fn widest(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d.min(8191)
    }
    /// steps of formulas for one picture, if it may wait
    pub fn budget(&self) -> f64 {
        let b = self.budget[self.reading.load(Ordering::Relaxed) as usize].load(Ordering::Relaxed) as f64;
        // (elsewhere nobody asks how long it took)
        if cfg!(target_arch = "wasm32") && !self.known_by_now.load(Ordering::Relaxed) {
            return b.min(UNKNOWN);
        }
        // (the least is a lot for a card that needs 20 milliseconds for it)
        b.min((self.within(SHORT) as f64).max(BUDGET[1] as f64 / 10.0))
    }
    /// such as the graphics in a processor
    pub fn slow(&self) -> bool {
        self.within(1.0) < SLOW
    }
    /// it had nothing to do for a while: by now it runs slowly, and it takes some pictures until it is as fast as it was
    fn rested(&self) {
        for (b, s) in self.budget.iter().zip(&self.speed) {
            b.fetch_min((s.load(Ordering::Relaxed) * 3 / 2).max(BUDGET[1]), Ordering::Relaxed);
        }
    }
    /// how many milliseconds the card needs for so many steps
    #[cfg(target_arch = "wasm32")]
    pub fn time_for(&self, work: f64) -> f64 {
        work / self.within(1.0).max(1) as f64
    }
    /// what the card can do in so many milliseconds
    fn within(&self, ms: f64) -> u64 {
        (self.speed[self.reading.load(Ordering::Relaxed) as usize].load(Ordering::Relaxed) as f64 * ms) as u64
    }
    /// The card took so many milliseconds for a picture with so many of them. `only`: nothing but this step of this formula.
    pub fn took(&self, work: f64, ms: f64, read: bool, only: Option<(&Program, usize)>) {
        let (budget, speed) = (&self.budget[read as usize], &self.speed[read as usize]);
        self.known_by_now.store(true, Ordering::Relaxed);
        // (what it does first counts, whatever it was)
        if (work > BUDGET[1] as f64 || ms > 5.0) && self.guessed[read as usize].swap(false, Ordering::Relaxed) {
            speed.store((work / ms.max(1.0)).clamp(1e6, SPEED as f64) as u64, Ordering::Relaxed);
        }
        let was = only.map_or(1.0, |(p, step)| p.dear(read, step));
        let now = was * ms.max(1.0) * speed.load(Ordering::Relaxed) as f64 / work;
        // (values that are dearer than all else say that the card is slower; and less than a millisecond says only that it isn't more)
        if let Some((p, step)) = only.filter(|o| (ms > 1.0 || now < was) && (o.1 == 1 || now <= 1.0)) {
            let least = if step == 0 { 1.0 / 32.0 } else { 1.0 };
            p.dear[read as usize][step].store((if now > was { now } else { was * 0.4 + now * 0.6 }.clamp(least, 16.0) as f32).to_bits(), Ordering::Relaxed);
        } else if work > (SPEED as f64 / 4.0).min(speed.load(Ordering::Relaxed) as f64 * 2.0) && ms > 0.05 || work > BUDGET[1] as f64 && ms > 5.0 {
            // (slower counts at once)
            let (was, now) = (speed.load(Ordering::Relaxed) as f64, (work / ms).min(BUDGET[2] as f64));
            // (a card isn't busy with a few pixels: that says nothing unless it takes long)
            let now = if now < was && ms < 3.0 { was } else { now };
            speed.store(if now < was { now } else { was * 0.7 + now * 0.3 }.max(1e6) as u64, Ordering::Relaxed);
            // the other kind wasn't seen at work yet: a slow card is slow with both
            let (other, its) = (&self.speed[!read as usize], &self.budget[!read as usize]);
            if now < other.load(Ordering::Relaxed) as f64 && other.load(Ordering::Relaxed) == SPEED {
                other.store(now.max(1e6) as u64, Ordering::Relaxed);
                self.guessed[!read as usize].store(true, Ordering::Relaxed);
                its.fetch_min(((now * 3.0) as u64).max(BUDGET[1]), Ordering::Relaxed);
            }
        }
        let b = budget.load(Ordering::Relaxed) as f64;
        // a little work says nothing
        if work < b * 0.5 {
            return;
        }
        // (more is done for one while nothing moves)
        let ms = ms * (b / work).min(1.0);
        // (a slow card needs its time for the page, too)
        let ms = if speed.load(Ordering::Relaxed) < SLOW { ms * 1.5 } else { ms };
        let b = if ms < 1.6 { b * 1.6 } else if ms < 3.6 { b * 1.25 } else if ms > 9.0 { b * 0.5 } else if ms > 5.0 { b * 0.7 } else { b };
        budget.store((b as u64).clamp(BUDGET[1], BUDGET[2]), Ordering::Relaxed);
    }
    fn steps(&self) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 4 * crate::reader::MOST as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
    }
    /// everything that is needed for any area is there; None: not yet
    pub fn ready(&self) -> Option<bool> {
        self.common.get().map(|c| c.is_some())
    }
    /// ... for any formula that `is_read`
    pub fn reads(&self) -> bool {
        self.reader.get().is_some_and(|p| p.is_some())
    }
    /// whether a formula's own program with numbers of two parts is there
    pub fn own_twofold(&self, p: &Program) -> Option<bool> {
        // (whoever wants to see what the one that reads draws waits for that)
        if READ.load(Ordering::Relaxed) && p.is_read() && self.reader2.get().is_none() { None } else { p.ready() }
    }
    /// whether the one that reads any formula is there and good enough for this one (`work`: how many steps it has)
    pub fn reads_twofold(&self, p: &Program, work: f64) -> bool {
        p.is_read() && work < crate::reader::LONG / 5.0 && self.reader2.get().is_some_and(|p| p.is_some())
    }
}

/// An area that is drawn by its steps: what becomes of what they give, and whether that is shared.
#[derive(Clone, Copy)]
struct Read {
    own: [f32; 2],
    shares: bool,
    /// its borders are only guessed
    guessed: bool,
}

/// one element of an area, or of an equation, as the card has to draw it
#[derive(Clone)]
pub struct Area {
    /// of which item and element
    pub id: u64,
    pub program: Arc<Program>,
    read: Option<Read>,
    cells: [i32; 2],
    numbers: Arc<Vec<f32>>,
    element: f32,
    turn: f32,
    offset: [f32; 2],
    width: f32,
    dash: [f32; 2],
    sight: [f32; 4],
    fill: [f32; 4],
    line: [f32; 4],
    /// steps of the formula for one place
    work: f64,
    grid: Grid,
    /// how far the graph's corner is from where the grid begins, in pixels of the graph, and where dashes begin, counted from there too
    away: [f64; 2],
    begin: [f64; 4],
}
/// how it looks: colours, and the width of its line and its dashes in pixels of the graph
pub struct Looks {
    pub fill: [f32; 4],
    pub line: [f32; 4],
    pub width: f64,
    pub dash: [f64; 2],
    /// lines are cut into dashes from where they come into this: left, top, right, bottom, counted as the grid does
    pub sight: [f64; 4],
}
/// which corners of a grid are worked out: from where, and how many
#[derive(Clone, Copy, PartialEq)]
pub struct Part {
    pub from: [i32; 2],
    pub cells: [i32; 2],
}
impl Part {
    /// `away`: where the graph begins, counted in pixels from where the grid does; `more`: so much around it is wanted too
    pub fn new(away: [f64; 2], size: (f64, f64), more: i32) -> Part {
        Part { from: away.map(|x| (x + 1e-6).floor() as i32 - AROUND - more), cells: [size.0, size.1].map(|s| s.ceil() as i32 + 2 * (AROUND + more) + 2) }
    }
    /// `spare`: so much around it has to be there too
    pub fn holds(&self, away: [f64; 2], size: (f64, f64), spare: f64) -> bool {
        let around = AROUND as f64 + spare;
        (0..2).all(|k| { let o = away[k] - self.from[k] as f64; o >= around - 1e-6 && o + [size.0, size.1][k] + around <= self.cells[k] as f64 - 1.0 })
    }
}
/// what the card reads for all elements that are made in one way: where the corners are, and the numbers of the formula
#[derive(Clone)]
pub struct Numbers {
    plan: Arc<Plan>,
    grid: Grid,
    part: Part,
    all: Arc<Vec<f32>>,
    /// if it is drawn by steps: what each element does with what they give
    read: Option<Option<crate::reader::Behind>>,
    pub work: f64,
}
impl Numbers {
    /// `corners`: where they are, if that was worked out for another one already
    /// `work`: how many steps a place takes, if that is known from a view like this
    pub fn new(plan: &Arc<Plan>, grid: &Grid, part: Part, corners: &mut Option<(Grid, Part, Vec<f32>)>, work: Option<f64>, program: &Program) -> Numbers {
        if !corners.as_ref().is_some_and(|c| c.0 == *grid && c.1 == part) {
            let all = (0..2).flat_map(|k| grid.row(k, part.from[k], part.cells[k])).map(|x| x as f32).collect();
            *corners = Some((*grid, part, all));
        }
        let mut all = corners.as_ref().unwrap().2.clone();
        shade::numbers(&plan.flat, &mut all);
        let read = program.steps.as_ref().filter(|_| program.is_read()).map(|s| s.shares.then(|| crate::reader::Behind::of(&plan.flat)).flatten());
        let (xs, ys): (Vec<f64>, Vec<f64>) = shade::spread(16, part.cells.map(|c| c as f64)).into_iter().map(|p| grid.between(part.from[0] as f64 + p[0], part.from[1] as f64 + p[1])).map(|p| (p[0], p[1])).unzip();
        let work = work.unwrap_or_else(|| plan.work(&[&xs, &ys, &[0.0; 16]], 2.0 * shade::MOST_WORK));
        Numbers { plan: plan.clone(), grid: *grid, part, all: Arc::new(all), read, work }
    }
    /// ... for a program with numbers of two parts: all second ones stand behind all first ones
    pub fn twofold(&self) -> Numbers {
        let Part { from, cells } = self.part;
        let (mut all, mut low) = (vec![], vec![]);
        let mut add = |x: f64| { let [h, l] = crate::twofold::parts(x); all.push(h); low.push(l) };
        (0..2).for_each(|k| self.grid.row(k, from[k], cells[k]).into_iter().for_each(&mut add));
        let f = &self.plan.flat;
        f.given.iter().for_each(|x| add(*x));
        // (where things stand among them, and how many there are, is the same)
        let same = all.len();
        let mut rest = self.all[same..].to_vec();
        low.resize(self.all.len(), 0.0);
        let rows = 2 * f.tables.len() + 2 * f.loops.len();
        for (k, x) in f.rows.iter().enumerate() { low[same + rows + k] = crate::twofold::parts(*x)[1] }
        all.append(&mut rest);
        all.append(&mut low);
        Numbers { all: Arc::new(all), read: None, ..self.clone() }
    }
    /// for the same formula on a paper that isn't much larger or smaller
    pub fn work_like(&self, plan: &Arc<Plan>, grid: &Grid) -> Option<f64> {
        (Arc::ptr_eq(&self.plan, plan) && self.grid.log == grid.log && (self.work > crate::curves::HEAVY || (0.67..1.5).contains(&(self.grid.unit[0] / grid.unit[0])))).then_some(self.work)
    }
    pub fn same(&self, o: &Numbers) -> bool {
        Arc::ptr_eq(&self.all, &o.all)
    }
    pub fn are_of(&self, plan: &Arc<Plan>, grid: &Grid, part: Part) -> bool {
        Arc::ptr_eq(&self.plan, plan) && self.grid == *grid && self.part == part
    }
}
impl Area {
    /// `many`: elements, all of them
    #[allow(clippy::too_many_arguments)]
    pub fn new(id: u64, program: Arc<Program>, n: &Numbers, (element, many): (usize, usize), below: bool, away: [f64; 2], l: Looks) -> Area {
        let (Part { from, cells }, numbers) = (n.part, n.all.clone());
        let offset = [0, 1].map(|k| away[k] - from[k] as f64);
        let sight = [0, 1, 2, 3].map(|k| l.sight[k] - from[k % 2] as f64);
        let read = n.read.as_ref().filter(|_| program.is_read()).map(|b| Read { own: b.as_ref().map_or([1.0, 0.0], |b| b.at(element)), shares: b.is_some(), guessed: n.work * many as f64 > crate::reader::GUESSED && !READ.load(Ordering::Relaxed) });
        Area { id, program, read, cells, numbers, element: element as f32, turn: if below { -1.0 } else { 1.0 }, offset: offset.map(|x| x as f32), width: l.width as f32, dash: l.dash.map(|x| x as f32), sight: sight.map(|x| x as f32), fill: l.fill, line: l.line, work: n.work, grid: n.grid, away, begin: l.sight }
    }
    /// the same by another program with numbers of its own; `many`: elements, all of them; `read`: by its steps
    pub fn with(&self, program: Arc<Program>, n: &Numbers, many: usize, read: bool) -> Area {
        let read = read.then(|| Read { own: [1.0, 0.0], shares: false, guessed: n.work * many as f64 > crate::reader::GUESSED / 5.0 && !READ.load(Ordering::Relaxed) });
        Area { program, read, numbers: n.all.clone(), ..self.clone() }
    }
    /// another one for everything that looks otherwise
    pub fn stamp(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        self.numbers.iter().chain(&self.offset).for_each(|x| x.to_bits().hash(&mut h));
        h.finish()
    }
    fn dashed(&self) -> bool {
        self.dash[0] > 0.0 && self.line[3] > 0.0 && self.width > 0.0
    }
    fn places(&self) -> f64 {
        self.cells[0] as f64 * self.cells[1] as f64
    }
    /// Bytes on the card for the picture that it and those lying on it are drawn in; and for what is needed on the way, the next picture among that:
    /// once for all, because they are worked out one after the other.
    pub fn room(&self, scale: f64) -> [u64; 2] {
        let picture = 8.0 * scale * scale;
        [picture, if self.dashed() { 40.0 } else { 10.0 } + picture].map(|x| (x * self.places()) as u64)
    }
    /// ... for what is kept of it alone
    fn own_room(&self) -> u64 {
        (self.places() * if self.dashed() { 20.1 } else { 4.1 }) as u64
    }
    /// steps for the values at the corners, for the borders between them, for one of the steps along them, and for the picture, roughly
    fn costs(&self, scale: f64) -> [f64; 4] {
        let dear = [0, 1].map(|k| self.program.dear(self.read.is_some(), k));
        [(self.steps() + 10.0) * dear[0], (self.steps() + 20.0) * dear[1], 20.0, 30.0 * scale * scale + 10.0].map(|x| x * self.places())
    }
    /// what the first half of the formula gives is the same for the next element
    fn shares(&self) -> bool {
        self.read.map_or(self.program.shares, |r| r.shares)
    }
    fn steps(&self) -> f64 {
        self.work * if self.read.is_some() { crate::reader::SLOWER } else { 1.0 } * if self.program.fine { crate::twofold::SLOWER } else { 1.0 }
    }
    pub fn cost(&self, scale: f64) -> f64 {
        let [values, borders, way, picture] = self.costs(scale);
        values + borders + picture + if self.dashed() { (DONE - 3) as f64 * way } else { 0.0 }
    }
    /// the paper hasn't moved between them
    fn same_paper(&self, o: &Area) -> bool {
        self.grid == o.grid && self.away == o.away
    }
    /// the same border runs through the same pixels
    fn as_before(&self, o: &Area) -> bool {
        let guessed = |a: &Area| a.read.is_some_and(|r| r.guessed);
        self.cells == o.cells && self.element == o.element && self.turn == o.turn && guessed(self) == guessed(o) && self.as_shared(o)
    }
    /// the first half of the formula gives the same
    fn as_shared(&self, o: &Area) -> bool {
        Arc::ptr_eq(&self.program, &o.program) && self.cells == o.cells && self.same_numbers(o)
    }
    pub fn same(&self, o: &Area) -> bool {
        self.id == o.id && self.as_before(o) && (self.offset, self.width, self.dash, self.sight, self.fill, self.line) == (o.offset, o.width, o.dash, o.sight, o.fill, o.line)
    }
    /// the same on the same grid, but maybe worked out for another part of it. `dashes`: they have to begin in the same places too
    fn like(&self, o: &Area, dashes: bool) -> bool {
        self.id == o.id && self.grid == o.grid && Arc::ptr_eq(&self.program, &o.program) && self.element == o.element && self.turn == o.turn && self.looks() == o.looks()
            && (!dashes || !self.dashed() || self.begin == o.begin) && (Arc::ptr_eq(&self.numbers, &o.numbers) || self.same_formula(o))
    }
    /// the same for a picture with fewer pixels, its lines without dashes
    fn coarser(&self, every: i32) -> Area {
        let cells = self.cells.map(|c| (c - 1) / every + 1);
        let mut numbers = vec![];
        for all in self.numbers.chunks(self.first()) {
            let [across, down] = [(0, cells[0]), (self.cells[0], cells[1])].map(|(from, many)| (0..many).map(move |k| all[(from + k * every) as usize]));
            numbers.extend(across.chain(down).chain(all[(self.cells[0] + self.cells[1]) as usize..].iter().copied()));
        }
        let numbers = Arc::new(numbers);
        let by = every as f32;
        Area { cells, numbers, offset: self.offset.map(|o| o / by), width: self.width / by, dash: [0.0; 2], grid: Grid { unit: self.grid.unit.map(|u| u / by as f64), ..self.grid }, away: self.away.map(|a| a / by as f64), ..self.clone() }
    }
    /// how many numbers there are, without their second parts
    fn first(&self) -> usize {
        if self.program.fine { self.numbers.len() / 2 } else { self.numbers.len() }
    }
    fn same_formula(&self, o: &Area) -> bool {
        self.program.fine == o.program.fine && self.numbers.chunks(self.first()).zip(o.numbers.chunks(o.first())).all(|(a, b)| bits(&a[(self.cells[0] + self.cells[1]) as usize..], &b[(o.cells[0] + o.cells[1]) as usize..]))
    }
    fn same_numbers(&self, o: &Area) -> bool {
        Arc::ptr_eq(&self.numbers, &o.numbers) || bits(&self.numbers, &o.numbers)
    }
    fn looks(&self) -> (f32, [f32; 2], [f32; 4], [f32; 4]) {
        (self.width, self.dash, self.fill, self.line)
    }
    fn uniform(&self, mode: i32, offset: [f32; 2], scale: f32, inverted: bool) -> [u32; 28] {
        let f = f32::to_bits;
        let mut u = [0; 28];
        u[..8].copy_from_slice(&[self.cells[0] as u32, self.cells[1] as u32, mode as u32, (self.cells[0] + self.cells[1]) as u32, f(self.element), f(self.turn), f(scale), f(self.width)]);
        let rest = [&offset[..], &self.dash, &self.sight, &self.fill, &self.line, &[f32::NAN, f32::INFINITY, inverted as u32 as f32, 0.0]].concat();
        u[8..].iter_mut().zip(rest).for_each(|(u, x)| *u = f(x));
        u
    }
}

fn bits(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits())
}

/// what is worked out of one area: its borders, where there are any, and how far along they are
struct Marks {
    cells: Sheet,
    blocks: Sheet,
    links: Option<Sheet>,
}
/// ... and kept
struct Slot {
    area: Arc<Area>,
    marks: Marks,
}
/// areas that lie on each other with nothing else between them, as they are seen together
struct Image {
    areas: Vec<Arc<Area>>,
    /// pixels of the screen for one of the graph
    scale: f32,
    inverted: bool,
    /// from which pixel on the graph began; more than the graph is on it
    lead: [f32; 2],
    size: [i32; 2],
    view: Sheet,
}
/// where an image is now: its pixels for one of the screen, and which one the graph begins at
struct Place {
    by: [f64; 2],
    from: [f64; 2],
}
impl Image {
    /// None: the axes count otherwise
    fn place(&self, a: &Area, scale: f32) -> Option<Place> {
        let o = &self.areas[0];
        if o.grid.log != a.grid.log {
            return None;
        }
        let (old, new) = (self.scale as f64, scale as f64);
        let mut p = Place { by: [old / new; 2], from: [0.0; 2] };
        for k in 0..2 {
            // in pixels of its graph, from where that began
            let far = if o.grid == a.grid { a.away[k] - o.away[k] } else {
                let (sign, on) = ([1.0, -1.0][k], |x: f64| if a.grid.log[k] { x.log10() } else { x });
                p.by[k] *= o.grid.unit[k] / a.grid.unit[k];
                ((on(a.grid.from[k]) - on(o.grid.from[k])) * sign + a.away[k] / a.grid.unit[k]) * o.grid.unit[k] - o.away[k]
            };
            p.from[k] = far * old + self.lead[k] as f64;
        }
        (0..2).all(|k| p.by[k].is_finite() && p.from[k].is_finite() && p.from[k].abs() < 1e7 && (1e-3..1e3).contains(&p.by[k])).then_some(p)
    }
    /// Which part of the graph on the screen it covers now: left, top, right, bottom. A narrow strip beside it counts too: there its edge goes on for
    /// the few pictures until the next one is there.
    fn covers(&self, p: &Place, seen: [f32; 2]) -> [u32; 4] {
        let ends = [0, 1].map(|k| {
            let (all, strip) = (seen[k] as f64, STRIP * seen[k] as f64);
            let (from, to) = ((-p.from[k] / p.by[k]).ceil(), ((self.size[k] as f64 - p.from[k]) / p.by[k]).floor());
            [if from <= strip { 0.0 } else { from.min(all) }, if to >= all - strip { all } else { to.max(0.0) }].map(|x| x as u32)
        });
        [ends[0][0], ends[1][0], ends[0][1].max(ends[0][0]), ends[1][1].max(ends[1][0])]
    }
    /// it shows these areas as they have to be, moved by whole pixels at most
    fn shows(&self, areas: &[Arc<Area>], scale: f32, inverted: bool, seen: [f32; 2], dashes: bool) -> bool {
        self.scale == scale && self.inverted == inverted && self.areas.len() == areas.len() && self.areas.iter().zip(areas).all(|(a, b)| a.like(b, dashes))
            && self.place(&areas[0], scale).is_some_and(|p| (0..2).all(|k| (p.from[k] - p.from[k].round()).abs() < 0.01 && p.from[k].round() >= 0.0 && p.from[k].round() + seen[k] as f64 <= self.size[k] as f64))
    }
}
/// an image that is being made: which area is next, what of it (values, borders, picture), and how many rows of that are there
struct Work {
    to: Image,
    layer: usize,
    step: usize,
    /// which one was done last
    was: usize,
    rows: i32,
    marks: Option<Marks>,
    /// values at the corners and whose they are, and links on the way
    values: Option<([i32; 2], Sheet)>,
    of: Option<Arc<Area>>,
    between: Option<([i32; 2], Sheet)>,
}
impl Work {
    fn new(to: Image) -> Work {
        Work { to, layer: 0, step: 0, was: 0, rows: 0, marks: None, values: None, of: None, between: None }
    }
    fn left(&self, scale: f32) -> f64 {
        self.to.areas[self.layer..].iter().map(|a| a.cost(scale as f64)).sum()
    }
}
fn left_of(w: &Option<Work>, scale: f32) -> f64 {
    w.as_ref().map_or(0.0, |w| w.left(scale))
}
struct Stack {
    front: Option<Image>,
    work: Option<Work>,
    /// what was asked for the last time
    last: Vec<Arc<Area>>,
    show: Vec<Shown>,
    /// a coarse one for where the front doesn't reach
    rough: Option<Image>,
    /// a slider moves and there are only coarse ones
    sketched: bool,
}
/// an image on the screen, and in which rectangles of it (left, top, width, height); none: everywhere
struct Shown {
    group: wgpu::BindGroup,
    uniform: u32,
    within: Option<Vec<[u32; 4]>>,
}
/// the areas that were in the last picture
pub struct Slots {
    pub programs: Arc<Programs>,
    /// everything is worked out within the picture; otherwise what takes long comes later, and until then what was there before is moved
    pub at_once: bool,
    /// the card still has to do what it was given for earlier pictures: then it gets nothing new that may wait, or the picture would falter
    pub full: bool,
    /// when something else than the paper changed last, such as the value of a slider: what is seen is out of date everywhere then, and nobody drags it
    plays: Option<web_time::Instant>,
    /// steps of formulas in the last picture
    pub did: f64,
    /// ... if they were all for the values or all for the borders of one formula
    pub only: Option<(Arc<Program>, usize)>,
    behind: bool,
    /// when there was something to do for the last time
    worked: Option<web_time::Instant>,
    /// when something was another way than in the picture before
    moved: Option<web_time::Instant>,
    slots: HashMap<u64, Slot>,
    stacks: Vec<Stack>,
    desk: Desk,
    /// what coarse pictures are made in: the last one of them, without its image
    coarse: Option<Work>,
}
/// uniforms of one step stand so far behind those of the one before
const STEP: u32 = 256;
/// What the steps of one picture read. All of it is written before the first of them begins, so each has its own.
struct Desk {
    programs: Arc<Programs>,
    uniforms: Option<(wgpu::Buffer, u32)>,
    used: u32,
    /// pixels of new images in this picture
    new: std::cell::Cell<f64>,
    numbers: Vec<(wgpu::Texture, u32)>,
    fed: Vec<Arc<Area>>,
    nothing: Option<[Sheet; 2]>,
    /// images that nobody has anymore are used again: at each step of a zoom new ones would be needed, and a page stops for 20 milliseconds now and
    /// then to clear them away
    sheets: Vec<Kept>,
}
/// an image that can be drawn on
type Sheet = Arc<wgpu::TextureView>;
struct Kept {
    size: [i32; 2],
    format: wgpu::TextureFormat,
    view: Sheet,
    /// nobody had it when this picture began; and for how many pictures
    free: bool,
    idle: u32,
}
/// So many pixels wait for their next use at most, or so many images of the largest size: what one picture of an area goes through, otherwise all of them
/// would be made anew for each picture on a large screen. And for so many pictures.
const WAITING: f64 = 2.4e7;
const SHEETS: f64 = 7.0;
const PATIENT: u32 = 60;
impl Desk {
    fn texture(&self, size: [i32; 2], format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.programs.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size[0] as u32, height: size[1] as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }
    /// What is on it is whatever was drawn there before. It may be larger: while a window changes its size there would be new ones for every picture.
    fn target(&mut self, size: [i32; 2], format: wgpu::TextureFormat) -> Sheet {
        let most = self.programs.device.limits().max_texture_dimension_2d as i32;
        let size = size.map(|s| if s > 512 { ((s + 127) & !127).min(most.max(s)) } else { s });
        // (what is only read on the way is read before the next step: if nobody has it anymore it can be drawn on at once)
        let between = [CELLS, BLOCKS, LINKS].contains(&format);
        if let Some(k) = self.sheets.iter_mut().find(|k| k.size == size && k.format == format && (k.free || between && Arc::strong_count(&k.view) == 1)) {
            (k.free, k.idle) = (false, 0);
            return k.view.clone();
        }
        self.new.set(self.new.get() + size[0] as f64 * size[1] as f64);
        let view = Arc::new(self.texture(size, format, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default()));
        self.sheets.push(Kept { size, format, view: view.clone(), free: false, idle: 0 });
        view
    }
    fn marks(&mut self, a: &Area) -> Marks {
        Marks { cells: self.target(a.cells, CELLS), blocks: self.target(a.cells.map(|c| (c + 7) / 8), BLOCKS), links: a.dashed().then(|| self.target(a.cells, LINKS)) }
    }
    fn begin(&mut self) {
        self.used = 0;
        self.new.set(0.0);
        // (one that is given back within a picture may still be shown by it)
        let places = |k: &Kept| k.size[0] as f64 * k.size[1] as f64;
        let most = (self.sheets.iter().map(places).fold(0.0, f64::max) * SHEETS).max(WAITING);
        for k in &mut self.sheets {
            k.free = Arc::strong_count(&k.view) == 1;
            k.idle = if k.free { k.idle + 1 } else { 0 };
        }
        // (the one that waits longest goes first: when the size changes that is the old one)
        self.sheets.sort_by_key(|k| k.idle);
        let mut waiting = 0.0;
        self.sheets.retain(|k| {
            if k.free { waiting += places(k) }
            let kept = !k.free || k.idle < PATIENT && waiting <= most;
            // (a browser would only give its room back when it clears up, seconds later: the card was full by then)
            if !kept { k.view.texture().destroy() }
            kept
        });
        self.fed.clear();
        if self.nothing.is_none() {
            self.nothing = Some([self.target([1, 1], CELLS), self.target([1, 1], self.programs.format)]);
        }
    }
    fn uniform(&mut self, queue: &wgpu::Queue, u: [u32; 28]) -> u32 {
        if self.uniforms.as_ref().is_none_or(|b| b.1 <= self.used) {
            // steps before this keep the old one
            let many = self.uniforms.as_ref().map_or(256, |b| b.1 * 2);
            self.uniforms = Some((self.programs.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: STEP as u64 * many as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }), many));
            self.used = 0;
        }
        let at = self.used * STEP;
        queue.write_buffer(&self.uniforms.as_ref().unwrap().0, at as u64, bytemuck::cast_slice(&u));
        self.used += 1;
        at
    }
    /// which texture has the numbers of this area
    fn feed(&mut self, queue: &wgpu::Queue, a: &Arc<Area>) -> usize {
        if let Some(k) = self.fed.last().filter(|f| f.same_numbers(a)).map(|_| self.fed.len() - 1) {
            return k;
        }
        let (k, rows) = (self.fed.len(), a.numbers.len().div_ceil(ROW) as u32);
        if self.numbers.get(k).is_none_or(|n| n.1 < rows) {
            let new = (self.texture([ROW as i32, rows as i32], wgpu::TextureFormat::R32Float, wgpu::TextureUsages::COPY_DST), rows);
            if k < self.numbers.len() { self.numbers[k] = new } else { self.numbers.push(new) }
        }
        let mut all = a.numbers.to_vec();
        all.resize(rows as usize * ROW, 0.0);
        queue.write_texture(self.numbers[k].0.as_image_copy(), bytemuck::cast_slice(&all), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ROW as u32 * 4), rows_per_image: None }, wgpu::Extent3d { width: ROW as u32, height: rows, depth_or_array_layers: 1 });
        self.fed.push(a.clone());
        k
    }
    /// the steps of a program that is read
    fn steps<'a>(&self, queue: &wgpu::Queue, p: &'a Program) -> &'a wgpu::Buffer {
        p.there.get_or_init(|| {
            let b = self.programs.steps();
            queue.write_buffer(&b, 0, bytemuck::cast_slice(&p.steps.as_ref().unwrap().all));
            b
        })
    }
    fn group(&self, numbers: Option<usize>, steps: Option<&wgpu::Buffer>, uint: [Option<&wgpu::TextureView>; 3], image: Option<&wgpu::TextureView>) -> wgpu::BindGroup {
        let [nothing, blank] = self.nothing.as_ref().unwrap();
        let view = numbers.map(|k| self.numbers[k].0.create_view(&Default::default()));
        let texture = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        let uint = uint.map(|u| u.unwrap_or(nothing));
        self.programs.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.programs.groups,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &self.uniforms.as_ref().unwrap().0, offset: 0, size: std::num::NonZeroU64::new(112) }) },
                texture(1, view.as_ref().unwrap_or(blank)), texture(2, uint[0]), texture(3, uint[1]), texture(4, uint[2]), texture(5, image.unwrap_or(blank)),
                wgpu::BindGroupEntry { binding: 6, resource: steps.unwrap_or_else(|| self.programs.none.get_or_init(|| self.programs.steps())).as_entire_binding() },
            ],
        })
    }
}
/// `rows`: only from the first to before the second; `fresh`: nothing of what was there stays
fn pass(e: &mut wgpu::CommandEncoder, pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup, uniform: u32, to: &wgpu::TextureView, rows: Option<[u32; 3]>, fresh: bool) {
    let load = if fresh { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
    let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[uniform]);
    if let Some([wide, from, to]) = rows {
        pass.set_scissor_rect(0, from, wide, to - from);
    }
    pass.draw(0..3, 0..1);
}

impl Slots {
    pub fn new(programs: Arc<Programs>) -> Slots {
        let desk = Desk { programs: programs.clone(), uniforms: None, used: 0, new: Default::default(), numbers: vec![], fed: vec![], nothing: None, sheets: vec![] };
        Slots { programs, at_once: true, full: false, plays: None, did: 0.0, only: None, behind: false, worked: None, moved: None, slots: HashMap::new(), stacks: vec![], desk, coarse: None }
    }
    pub fn plays(&self) -> bool {
        self.plays.is_some_and(|p| p.elapsed().as_secs_f64() * 1e3 < AT_REST[1])
    }
    /// the last picture showed something older: another one has to follow
    pub fn behind(&self) -> bool {
        self.behind
    }
    /// Works out what is new in this picture. `runs`: areas that lie on each other with nothing between them. `left`: where the graph begins on the
    /// screen; `seen`: how large it is there.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&mut self, queue: &wgpu::Queue, e: &mut wgpu::CommandEncoder, runs: &[Vec<Arc<Area>>], scale: f32, inverted: bool, left: f32, seen: [f32; 2]) {
        (self.did, self.only, self.behind) = (0.0, None, false);
        let programs = self.programs.clone();
        let mut old = std::mem::take(&mut self.stacks);
        let Some(Some(common)) = programs.common.get() else { return };
        self.slots.retain(|id, _| runs.iter().flatten().any(|a| a.id == *id));
        if runs.is_empty() {
            return;
        }
        self.desk.begin();
        let mut stacks: Vec<Stack> = runs.iter().map(|run| {
            // whatever has an area in common
            let k = old.iter().position(|s| s.last.iter().any(|a| run.iter().any(|b| a.id == b.id)));
            k.map_or_else(|| Stack { front: None, work: None, last: vec![], show: vec![], rough: None, sketched: false }, |k| old.swap_remove(k))
        }).collect();
        let begun = web_time::Instant::now();
        programs.reading.store(runs.iter().flatten().any(|a| a.read.is_some()), Ordering::Relaxed);
        if self.worked.is_none_or(|w| w.elapsed().as_secs_f64() > 0.25) {
            programs.rested();
        }
        let still = stacks.iter().zip(runs).all(|(s, run)| s.last.len() == run.len() && s.last.iter().zip(run).all(|(a, b)| a.same(b)));
        if !still || self.moved.is_none() {
            self.moved = Some(begun);
            let paper = stacks.iter().zip(runs).all(|(s, run)| s.last.first().is_some_and(|a| a.same_paper(&run[0])));
            self.plays = (paper && !still).then_some(begun);
        }
        let since = self.moved.map_or(0.0, |m| (begun - m).as_secs_f64() * 1e3);
        let still = since > AT_REST[0];
        let full = self.full && !self.at_once;
        let mut budget = if self.at_once { f64::INFINITY } else if full { 0.0 } else if since > AT_REST[1] { (programs.budget() * EAGER).max(programs.within(RESTING) as f64) } else if self.plays() { programs.budget().max(programs.within(PLAYING) as f64) } else if still { programs.budget() * EAGER } else { programs.budget() };
        // nothing is there yet, and nothing moves that would falter: a graph that was just opened
        let mut fresh = false;
        for (s, run) in stacks.iter().zip(runs).filter(|_| !self.at_once && !full) {
            let stands = s.last.len() == run.len() && s.last.iter().zip(run).all(|(a, b)| a.same(b));
            let of_another = s.front.as_ref().is_some_and(|f| !f.areas.iter().zip(run).all(|(a, b)| Arc::ptr_eq(&a.program, &b.program)));
            if s.front.is_none() && (s.last.is_empty() || stands) || of_another && stands {
                let own = !of_another && s.rough.is_some() && run.iter().all(|a| a.read.is_none());
                budget = budget.max(programs.within(FRESH[if own { 2 } else { of_another as usize }]) as f64);
                fresh = true;
            }
        }
        // a card that nobody knows yet may be fifty times slower than thought, and one that is busy for two seconds is taken away from the page
        if cfg!(target_arch = "wasm32") && !self.at_once && !programs.known_by_now.load(Ordering::Relaxed) {
            budget = budget.min(UNKNOWN);
        }
        // (pieces are as large as the whole picture's share allows, not as what is left of it)
        let each = budget.max(programs.budget());
        // (a coarse one for each of them may be needed in the same picture)
        let share = 1.0 / runs.len() as f64;
        let mut busy = false;
        for (s, run) in stacks.iter_mut().zip(runs) {
            let whole = |i: &Image| i.shows(run, scale, inverted, seen, true);
            // (its dashes may begin elsewhere: when nothing moves anymore that is no reason for another one, which would be seen as a jump)
            let good = !self.at_once && s.front.as_ref().is_some_and(|i| i.shows(run, scale, inverted, seen, false));
            // nothing has moved: a coarse one from the last picture will do
            let stands = s.last.len() == run.len() && s.last.iter().zip(run).all(|(a, b)| a.same(b));
            s.rough = s.rough.take().filter(|r| stands && r.scale == scale && r.inverted == inverted && COARSE.iter().any(|c| r.size == Slots::coarse_size(seen, *c)));
            if s.front.as_ref().is_some_and(whole) || good && stands {
                // (the next one is only needed if it goes on)
                s.work = s.work.take().filter(|w| good && !still && !s.front.as_ref().is_some_and(whole) && whole(&w.to));
            } else {
                // nothing moves anymore, or something else is wanted at once: what was begun for another view isn't waited for
                if s.front.as_ref().is_some_and(|f| f.inverted != inverted || f.place(&run[0], scale).is_none()) {
                    s.front = None;
                }
                // (a slider has steps: what is worked out for the last one is seen before the next)
                let waits = self.plays.is_some() && since < AT_REST[1] && s.work.as_ref().is_some_and(|w| w.to.areas[0].same_paper(&run[0]));
                let all: f64 = run.iter().map(|a| a.cost(scale as f64)).sum();
                s.sketched = self.plays.is_some() && !self.at_once && since < AT_REST[1] && all > budget.max(programs.within(PLAYING) as f64) * SKETCHED[s.sketched as usize];
                if s.sketched && !stands {
                    (s.front, s.rough) = (None, None);
                }
                if (stands && !waits || s.front.is_none() || self.at_once) && s.work.as_ref().is_some_and(|w| !whole(&w.to)) {
                    s.work = None;
                }
                // the program of the formula is there: it is much faster than what goes on
                if left_of(&s.work, scale) > budget && run.iter().all(|a| a.read.is_none()) && s.work.as_ref().is_some_and(|w| w.to.areas[w.layer..].iter().any(|a| a.read.is_some())) {
                    s.work = None;
                }
                let left = s.work.as_ref().map_or_else(|| run.iter().map(|a| a.cost(scale as f64)).sum(), |w| w.left(scale));
                let reaches = s.front.as_ref().is_some_and(|i| i.place(&run[0], scale).is_some_and(|p| i.covers(&p, seen) == [0, 0, seen[0] as u32, seen[1] as u32]));
                if left > budget && !reaches && s.rough.is_none() {
                    let before = self.did;
                    let most = if fresh || s.sketched { budget * ROUGHLY } else { programs.budget() } * share;
                    s.rough = Some(self.coarsely(common, queue, e, run, scale, inverted, seen, most));
                    // it goes on nevertheless, by one step
                    budget = (budget - (self.did - before)).max(if full || busy { 0.0 } else { 1.0 });
                }
                // (one after the other: each needs as much room on the way)
                if (!busy || s.work.is_some()) && !s.sketched {
                    let work = s.work.get_or_insert_with(|| {
                        let lead = [0, 1].map(|k| run.iter().map(|a| ((a.offset[k] - AROUND as f32) * scale).floor().max(0.0)).fold(f32::INFINITY, f32::min));
                        let size = [0, 1].map(|k| run.iter().map(|a| (lead[k] + (a.cells[k] as f32 - AROUND as f32 - a.offset[k]) * scale).ceil() as i32).min().unwrap().max(1));
                        let view = self.desk.target(size, programs.finer);
                        Work::new(Image { areas: run.clone(), scale, inverted, lead, size, view })
                    });
                    while budget > 0.0 && work.layer < work.to.areas.len() && (self.at_once || begun.elapsed().as_secs_f64() * 1e3 < ORDERS && self.desk.new.get() < NEW) {
                        let of = work.to.areas[work.layer].program.clone();
                        let did = Slots::further(&mut self.desk, Some(&mut self.slots), common, queue, e, work, each, self.at_once);
                        let same = |o: &(Arc<Program>, usize)| Arc::ptr_eq(&o.0, &of) && o.1 == work.was;
                        self.only = if self.did == 0.0 { Some((of.clone(), work.was)) } else { self.only.take().filter(same) }.filter(|o| o.1 < 2);
                        self.did += did;
                        budget -= did;
                    }
                    if work.layer == work.to.areas.len() {
                        let new = s.work.take().unwrap().to;
                        s.front = Some(new);
                    }
                }
                busy |= s.work.is_some();
                self.behind |= !good && !s.front.as_ref().is_some_and(whole);
            }
            s.last = run.clone();
            s.show.clear();
            let (wide, high) = (seen[0] as u32, seen[1] as u32);
            let front = s.front.as_ref().and_then(|i| i.place(&run[0], scale).map(|p| (i, i.covers(&p, seen), i.shows(run, scale, inverted, seen, false), p)));
            let all = front.as_ref().is_some_and(|(_, c, whole, _)| *whole || *c == [0, 0, wide, high]);
            let mut show = |desk: &mut Desk, i: &Image, p: &Place, within| {
                let exact = p.by == [1.0; 2] && p.from.iter().all(|f| (f - f.round()).abs() < 0.01);
                let mut u = run[0].uniform(!exact as i32, p.from.map(|f| if exact { f.round() as f32 } else { f as f32 }), scale, false);
                u[..2].copy_from_slice(&i.size.map(|s| s as u32));
                u[10..12].copy_from_slice(&p.by.map(|b| (b as f32).to_bits()));
                u[27] = left.to_bits();
                let uniform = desk.uniform(queue, u);
                s.show.push(Shown { group: desk.group(None, None, [None; 3], Some(&i.view)), uniform, within });
            };
            let [l, t, r, b] = front.as_ref().map_or([0; 4], |f| f.1);
            if let Some((i, _, _, p)) = &front {
                show(&mut self.desk, i, p, (!all).then(|| vec![[l, t, r - l, b - t]]));
            }
            if !all {
                let i = s.rough.take().unwrap_or_else(|| self.coarsely(common, queue, e, run, scale, inverted, seen, if s.sketched { budget.max(programs.within(PLAYING) as f64) * ROUGHLY } else { programs.budget() } * share));
                if let Some(p) = i.place(&run[0], scale) {
                    // beside what is there: above, below, left, right
                    let beside = if r > l && b > t { vec![[0, 0, wide, t], [0, b, wide, high - b], [0, t, l, b - t], [r, t, wide - r, b - t]] } else { vec![[0, 0, wide, high]] };
                    show(&mut self.desk, &i, &p, Some(beside.into_iter().filter(|r| r[2] > 0 && r[3] > 0).collect()));
                }
                s.rough = Some(i);
            }
        }
        if self.did > 0.0 {
            self.worked = Some(begun);
        }
        self.stacks = stacks;
    }
    fn coarse_size(seen: [f32; 2], every: i32) -> [i32; 2] {
        seen.map(|s| (s / every as f32).ceil() as i32 + 3)
    }
    /// These areas as they are now, but coarse, for where there is nothing else yet. All of it at once: it is little.
    #[allow(clippy::too_many_arguments)]
    fn coarsely(&mut self, common: &Common, queue: &wgpu::Queue, e: &mut wgpu::CommandEncoder, run: &[Arc<Area>], scale: f32, inverted: bool, seen: [f32; 2], most: f64) -> Image {
        let all: f64 = run.iter().map(|a| a.cost(scale as f64)).sum();
        let most = if self.at_once { f64::INFINITY } else { most };
        let every = COARSE.into_iter().find(|c| all / (c * c) as f64 <= most).unwrap_or(COARSE[6]);
        // layers of one formula have the same numbers
        let mut areas: Vec<Arc<Area>> = vec![];
        for (k, a) in run.iter().enumerate() {
            let mut new = a.coarser(every);
            if let Some(last) = areas.last().filter(|_| run[k - 1].same_numbers(a) && run[k - 1].cells == a.cells) { new.numbers = last.numbers.clone() }
            areas.push(Arc::new(new));
        }
        let size = Slots::coarse_size(seen, every);
        let view = self.desk.target(size, self.programs.finer);
        // everything but the image is used again
        // one pixel more on each side: the outermost fade out
        let mut w = Work { to: Image { areas, scale, inverted, lead: [1.0; 2], size, view }, layer: 0, step: 0, rows: 0, of: None, marks: None, ..self.coarse.take().unwrap_or_else(|| Work::new(Image { areas: vec![], scale, inverted, lead: [0.0; 2], size, view: self.desk.nothing.as_ref().unwrap()[1].clone() })) };
        while w.layer < w.to.areas.len() {
            self.did += Slots::further(&mut self.desk, None, common, queue, e, &mut w, f64::INFINITY, true);
        }
        let nothing = Image { areas: vec![], scale, inverted, lead: [0.0; 2], size, view: w.to.view.clone() };
        let image = std::mem::replace(&mut w.to, nothing);
        self.coarse = Some(w);
        image
    }
    /// one step of an image that is being made; how much that was. `slots`: where single areas are kept, if they are
    #[allow(clippy::too_many_arguments)]
    fn further(desk: &mut Desk, mut slots: Option<&mut HashMap<u64, Slot>>, common: &Common, queue: &wgpu::Queue, e: &mut wgpu::CommandEncoder, w: &mut Work, budget: f64, at_once: bool) -> f64 {
        let a = w.to.areas[w.layer].clone();
        let programs = desk.programs.clone();
        let Some(Some(formula)) = (if a.read.is_some() { if a.program.fine { &programs.reader2 } else { &programs.reader } } else { &a.program.made }).get() else {
            w.layer += 1;
            return 0.0;
        };
        let (scale, inverted, places) = (w.to.scale, w.to.inverted, a.places());
        let costs = a.costs(scale as f64);
        // from which row to which: half of what one picture may do, in at most so many pieces. (Each piece takes time of its own, however small it is.)
        let piece = |from: i32, all: i32, cost: f64, most: i32| {
            let many = if at_once { all } else { (all as f64 * budget * 0.5 / cost).clamp((all as f64 / most as f64).max(1.0), all as f64) as i32 };
            [from, if all - from < many * 5 / 4 { all } else { from + many }]
        };
        if w.marks.is_none() {
            let slot = slots.as_mut().and_then(|s| s.remove(&a.id));
            let fits = |s: &Slot| s.area.cells == a.cells && s.marks.links.is_some() == a.dashed();
            // the way along a line is only worked out for dashes, and begins where they do
            w.step = if slot.as_ref().is_some_and(|s| fits(s) && s.area.as_before(&a) && (!a.dashed() || s.area.sight == a.sight)) { DONE } else { 0 };
            w.marks = Some(slot.filter(fits).map_or_else(|| desk.marks(&a), |s| s.marks));
            w.rows = 0;
            if w.step == 0 && a.shares() && w.of.as_ref().is_some_and(|o| o.read.is_some() == a.read.is_some() && o.as_shared(&a)) {
                w.step = 1;
            }
        }
        let marks = w.marks.as_ref().unwrap();
        w.was = w.step;
        if w.step < 2 {
            if w.values.as_ref().is_none_or(|v| v.0 != a.cells) {
                w.values = Some((a.cells, desk.target(a.cells, CELLS)));
            }
            let values = &w.values.as_ref().unwrap().1;
            let rows = piece(w.rows, a.cells[1], costs[w.step], 1024);
            let numbers = desk.feed(queue, &a);
            let mut u = a.uniform(w.step as i32, a.offset, scale, inverted);
            let own = a.read.map_or([1.0, 0.0], |r| r.own);
            // (nobody sees how exact a coarse one is)
            let guessed = slots.is_none() && !at_once || a.read.is_some_and(|r| r.guessed);
            u[20..23].copy_from_slice(&[own[0], own[1], guessed as u8 as f32].map(f32::to_bits));
            if a.program.fine {
                // where the second parts begin, and nothing (`kept`)
                (u[16], u[23]) = ((a.first() as f32).to_bits(), 0);
            }
            let u = desk.uniform(queue, u);
            let steps = a.read.map(|_| desk.steps(queue, &a.program));
            let (group, to) = if w.step == 0 { (desk.group(Some(numbers), steps, [None; 3], None), values) } else { (desk.group(Some(numbers), steps, [Some(values), None, None], None), &marks.cells) };
            pass(e, formula, &group, u, to, Some([a.cells[0] as u32, rows[0] as u32, rows[1] as u32]), rows[0] == 0);
            let did = costs[w.step] * (rows[1] - rows[0]) as f64 / a.cells[1] as f64;
            w.rows = rows[1];
            if w.rows == a.cells[1] {
                if w.step == 0 { w.of = Some(a.clone()) }
                (w.rows, w.step) = (0, w.step + 1);
            }
            return did.max(places);
        }
        if w.step < DONE {
            if a.dashed() && w.between.as_ref().is_none_or(|b| b.0 != a.cells) {
                w.between = Some((a.cells, desk.target(a.cells, LINKS)));
            }
            let u = desk.uniform(queue, a.uniform(0, a.offset, scale, inverted));
            let mut step = |pipeline, second: Option<&wgpu::TextureView>, to, rows, fresh| pass(e, pipeline, &desk.group(None, None, [Some(&marks.cells), second, None], None), u, to, rows, fresh);
            let Some(links) = marks.links.as_ref().filter(|_| w.step > 2) else {
                let [wide, high] = a.cells.map(|c| (c as u32).div_ceil(8));
                step(&common.somewhere, None, &marks.blocks, Some([wide, 0, high]), true);
                w.step = if a.dashed() { 3 } else { DONE };
                return places;
            };
            let between = &w.between.as_ref().unwrap().1;
            let [from_row, to_row] = piece(w.rows, a.cells[1], costs[2], 64);
            let rows = Some([a.cells[0] as u32, from_row as u32, to_row as u32]);
            // up to 64 and then 64 times 64 pixels straight up; 22, 22 times 22 and so on along a line: more than 10,000
            let (pipeline, from, to) = match w.step {
                3 => (&common.ways, None, links),
                4 => (&common.follow_ways, Some(links), between),
                5 => (&common.follow_ways, Some(between), links),
                6 => (&common.links, Some(links), between),
                8 => (&common.follow, Some(links), between),
                _ => (&common.follow, Some(between), links),
            };
            step(pipeline, from.map(|f| &**f), to, rows, from_row == 0);
            w.rows = to_row;
            if w.rows == a.cells[1] {
                (w.rows, w.step) = (0, w.step + 1);
            }
            return costs[2] * (to_row - from_row) as f64 / a.cells[1] as f64;
        }
        let there = [0, 1].map(|k| a.offset[k] - w.to.lead[k] / scale);
        let u = desk.uniform(queue, a.uniform(0, there, scale, inverted));
        let group = desk.group(None, None, [Some(&marks.cells), marks.links.as_deref(), Some(&marks.blocks)], None);
        let [wide, high] = w.to.size;
        let rows = piece(w.rows, high, costs[3], 64);
        pass(e, &common.picture, &group, u, &w.to.view, Some([wide as u32, rows[0] as u32, rows[1] as u32]), w.layer == 0 && rows[0] == 0);
        let did = costs[3] * (rows[1] - rows[0]) as f64 / high as f64;
        w.rows = rows[1];
        if w.rows < high {
            return did;
        }
        w.rows = 0;
        let marks = w.marks.take().unwrap();
        if let Some(slots) = slots.as_mut().filter(|s| s.values().map(|s| s.area.own_room()).sum::<u64>() + a.own_room() <= KEPT) {
            slots.insert(a.id, Slot { area: a, marks });
        } else if let Some(next) = w.to.areas.get(w.layer + 1).filter(|n| n.cells == a.cells && n.dashed() == a.dashed() && !slots.as_ref().is_some_and(|s| s.contains_key(&n.id))) {
            // the next one works in the same place
            let shared = next.shares() && w.of.as_ref().is_some_and(|o| o.read.is_some() == next.read.is_some() && o.as_shared(next));
            (w.marks, w.step, w.rows) = (Some(marks), shared as usize, 0);
        }
        w.layer += 1;
        did
    }
    /// `[left, top, width, height]`: where the graph is on the screen, and nothing else is drawn
    pub fn draw(&self, pass: &mut wgpu::RenderPass, run: usize, graph: [u32; 4]) {
        let (Some(s), Some(Some(common))) = (self.stacks.get(run), self.programs.common.get()) else { return };
        pass.set_pipeline(&common.again);
        for i in &s.show {
            pass.set_bind_group(0, &i.group, &[i.uniform]);
            let Some(within) = &i.within else { pass.draw(0..3, 0..1); continue };
            for [x, y, w, h] in within {
                pass.set_scissor_rect(graph[0] + x, graph[1] + y, *w, *h);
                pass.draw(0..3, 0..1);
            }
            pass.set_scissor_rect(graph[0], graph[1], graph[2], graph[3]);
        }
    }
}

/// a mistake in a program is found without a card
#[cfg(test)]
pub fn check(value: &str) {
    use wgpu::naga;
    let formula = if value.contains("fn fine_part") { twofold() } else { FORMULA.into() };
    for text in [OWN, &format!("{OWN}\n{formula}\n{value}")] {
        let m = naga::front::wgsl::parse_str(text).unwrap_or_else(|e| panic!("{}", e.emit_to_string(text)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&m).unwrap_or_else(|e| panic!("{}", e.emit_to_string(text)));
        // browsers want brackets where naga wants none: between | & ^ and shifts
        for (n, line) in text.lines().enumerate() {
            let line = line.split("//").next().unwrap().replace("||", ";").replace("&&", ";").replace("<<", "s").replace(">>", "s");
            let mut open = vec![' '];
            for (k, c) in line.char_indices() {
                let alone = line[..k].ends_with(' ') && line[k + c.len_utf8()..].starts_with(' ');
                match c {
                    '(' | '[' | '{' => open.push(' '),
                    ')' | ']' | '}' if open.len() > 1 => { open.pop(); }
                    ';' | ',' | '=' | '<' | '>' => *open.last_mut().unwrap() = ' ',
                    '|' | '&' | '^' | 's' if alone => {
                        assert!([' ', c].contains(open.last().unwrap()), "line {}: a bracket is missing: {line}", n + 1);
                        *open.last_mut().unwrap() = c;
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::gpu::Gpu;
    use crate::graph::Graph;
    use crate::scene::{Scene, Sheet};
    use serde_json::json;

    /// how light a pixel is where a black area without a border covers a part of it
    fn truth(g: &mut Graph, x: usize, y: usize) -> i32 {
        let made = g.steps(1, None).unwrap();
        let (steps, many) = (made.maker, made.many);
        let [left, right, bottom, top] = g.viewport;
        let place = |k: usize| ((k % 8) as f64 + 0.5) / 8.0;
        let xs: Vec<f64> = (0..64).map(|k| left + (x as f64 + place(k)) * (right - left) / g.size.0).collect();
        let ys: Vec<f64> = (0..64).map(|k| top - (y as f64 + place(k / 8)) * (top - bottom) / g.size.1).collect();
        let below = matches!(g.items[1].curve.as_ref().unwrap().parts[0].1, crate::parse::Cmp::Lt | crate::parse::Cmp::Le);
        let mut covered = [false; 64];
        for e in 0..many {
            let (plan, mut out) = (steps.plan(e), vec![]);
            plan.all(&mut plan.desk(), &[&xs, &ys, &[e as f64; 64]], &mut out);
            covered.iter_mut().zip(out.chunks(plan.flat.outs.len())).for_each(|(c, v)| *c |= if below { v[0] < 0.0 } else { v[0] > 0.0 });
        }
        255 - covered.iter().filter(|c| **c).count() as i32 * 255 / 64
    }

    /// While the paper moves nothing waits for the card's work: what was there before goes along. Then the picture is the same as one that was made
    /// at once.
    #[test]
    fn moving_never_waits() {
        let Ok((mut gpu, adapter)) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)) else { return };
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return;
        }
        const SIZE: (f64, f64) = (500.0, 300.0);
        let list = [json!({ "type": "expression", "id": "1", "latex": "g(u,v,a,b,n)=\\{u^2+v^2>4:n,n=0:0,g(u^2-v^2+a,2uv+b,a,b,n-1)\\}" }), json!({ "type": "expression", "id": "2", "latex": "g(0,0,x,y,40)>[1...39]", "color": "#000000", "fillOpacity": "0.06", "lines": false }),
            json!({ "type": "expression", "id": "3", "latex": "x^2+y^2<[1,2,3]", "color": "#c74440", "lineStyle": "DASHED" })];
        let home = [-2.2, 1.2, -1.02, 1.02];
        let mut g = Graph::load(&json!({ "expressions": { "list": list }, "graph": { "viewport": { "xmin": home[0], "xmax": home[1], "ymin": home[2], "ymax": home[3] } } }), SIZE).unwrap();
        let mut scene = Scene::new(&g, (vec![[None; 3]; 3], vec![]), 1.0);
        scene.for_window(&gpu);
        scene.card_first = true;
        let mut sheet = Sheet::default();
        scene.draw(&mut g, &mut sheet);
        while scene.behind() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            scene.draw(&mut g, &mut sheet);
        }
        assert_eq!(sheet.areas.len(), 42, "the processor drew it");
        let (w, h) = (SIZE.0 as u32, SIZE.1 as u32);
        let to = gpu.canvas(w, h).create_view(&Default::default());
        gpu.draw(&mut sheet, None, &to, w, h);
        let all = gpu.areas.did;
        gpu.areas.at_once = false;
        // a card that is so slow that it needs many pictures for one
        let little = all / 12.0;
        gpu.areas.programs.budget.iter().for_each(|b| b.store(little as u64, std::sync::atomic::Ordering::Relaxed));
        let mut view = home;
        for k in 0..30 {
            // also far out, where the old picture doesn't reach
            let by = if k == 7 { 3.0 } else if k == 9 { 0.3 } else if k % 2 == 0 { 0.93 } else { 1.0 };
            view = [view[0] * by + 0.01, view[1] * by + 0.01, view[2] * by, view[3] * by];
            g.see(view, SIZE);
            scene.draw(&mut g, &mut sheet);
            gpu.draw(&mut sheet, None, &to, w, h);
            assert!(gpu.areas.did <= little * 2.5, "picture {k}: {} of {all}", gpu.areas.did);
            // every pixel belongs to exactly one picture
            for s in &gpu.areas.stacks {
                let covered: u32 = s.show.iter().map(|i| i.within.as_ref().map_or(w * h, |r| r.iter().map(|r| r[2] * r[3]).sum())).sum();
                assert_eq!(covered, w * h, "picture {k}");
            }
        }
        let mut more = 0;
        while gpu.areas.behind() || scene.due().is_some() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            scene.draw(&mut g, &mut sheet);
            gpu.draw(&mut sheet, None, &to, w, h);
            more += 1;
            assert!(more < 2000, "it is never done");
        }
        let little_by_little = gpu.picture_of(&mut sheet, None, w, h);
        assert_eq!(gpu.areas.did, 0.0, "it was whole already");
        gpu.areas = super::Slots::new(gpu.areas.programs.clone());
        let at_once = gpu.picture_of(&mut sheet, None, w, h);
        let most = little_by_little.iter().zip(&at_once).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(most <= 1, "they differ by {most}");
    }

    /// Each area with a curve after it needs a picture of its own, and there is room for many of them.
    #[test]
    fn curves_between_areas() {
        let Ok((gpu, adapter)) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)) else { return };
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return;
        }
        let list: Vec<_> = (0..24).map(|k| json!({ "type": "expression", "id": k.to_string(), "color": "#c74440", "latex": if k % 2 == 0 { format!("\\sin({}xy)>\\sin(x+y)", k + 1) } else { format!("y=\\sin({k}x)") } })).collect();
        let size = (1920.0, 1080.0);
        let mut g = Graph::load(&json!({ "expressions": { "list": list }, "graph": { "viewport": {} } }), size).unwrap();
        let mut scene = Scene::new(&g, (vec![[None; 3]; 24], vec![]), 1.0);
        scene.for_window(&gpu);
        scene.card_first = true;
        let mut sheet = Sheet::default();
        for k in 0..3 {
            let v = g.viewport;
            g.see([v[0] + 0.1, v[1] + 0.1, v[2], v[3]], size);
            scene.draw(&mut g, &mut sheet);
            while scene.behind() {
                std::thread::sleep(std::time::Duration::from_millis(1));
                scene.draw(&mut g, &mut sheet);
            }
            assert_eq!(sheet.areas.len(), 12, "picture {k}");
        }
    }

    /// A slider moves, and the card is too slow for its steps: every one of them is seen at once, coarse; when it stops the picture is the right one.
    #[test]
    fn a_slider_is_followed() {
        let Ok((mut gpu, adapter)) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)) else { return };
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return;
        }
        const SIZE: (f64, f64) = (500.0, 300.0);
        let mut g = Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": "a=1" }, { "type": "expression", "id": "2", "latex": "\\sin(axy)>\\cos(x+y)", "color": "#c74440" }] }, "graph": { "viewport": {} } }), SIZE).unwrap();
        let mut scene = Scene::new(&g, (vec![[None; 3]; 2], vec![]), 1.0);
        scene.for_window(&gpu);
        scene.card_first = true;
        let mut sheet = Sheet::default();
        let (w, h) = (SIZE.0 as u32, SIZE.1 as u32);
        let to = gpu.canvas(w, h).create_view(&Default::default());
        let relaxed = std::sync::atomic::Ordering::Relaxed;
        let draw = |g: &mut Graph, scene: &mut Scene, gpu: &mut Gpu, sheet: &mut Sheet, slow: Option<f64>| {
            scene.draw(g, sheet);
            while scene.behind() {
                std::thread::sleep(std::time::Duration::from_millis(1));
                scene.draw(g, sheet);
            }
            if let Some(all) = slow {
                // it would need 200 milliseconds
                gpu.areas.programs.speed.iter().for_each(|s| s.store((all / 200.0) as u64, relaxed));
                gpu.areas.programs.budget.iter().for_each(|b| b.store((all / 100.0) as u64, relaxed));
                gpu.areas.programs.known_by_now.store(true, relaxed);
            }
            gpu.draw(sheet, None, &to, w, h);
        };
        draw(&mut g, &mut scene, &mut gpu, &mut sheet, None);
        assert_eq!(sheet.areas.len(), 1, "the processor drew it");
        let all = gpu.areas.did;
        gpu.areas.at_once = false;
        let a = g.items[0].def.unwrap();
        for k in 0..12 {
            g.now += 1;
            g.set_value(a, crate::value::Val::Num(crate::num::float(1.5 + k as f64 * 0.1)), crate::value::Ty::Num);
            for again in 0..2 {
                draw(&mut g, &mut scene, &mut gpu, &mut sheet, Some(all));
                let s = &gpu.areas.stacks[0];
                assert!(s.front.is_none() && s.rough.as_ref().is_some_and(|r| r.areas[0].turn == sheet.areas[0].turn && r.areas[0].numbers.last() == sheet.areas[0].numbers.last()), "step {k}, picture {again}");
                assert!(gpu.areas.did < all * 0.3, "step {k}: {} of {all}", gpu.areas.did);
            }
        }
        let mut more = 0;
        while gpu.areas.behind() || scene.due().is_some() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            draw(&mut g, &mut scene, &mut gpu, &mut sheet, Some(all));
            more += 1;
            assert!(more < 2000, "it is never done");
        }
        let little_by_little = gpu.picture_of(&mut sheet, None, w, h);
        gpu.areas = super::Slots::new(gpu.areas.programs.clone());
        let at_once = gpu.picture_of(&mut sheet, None, w, h);
        let most = little_by_little.iter().zip(&at_once).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(most <= 1, "they differ by {most}");
    }

    /// Points of a table that can be moved lie over what comes later in the list, others don't; and the newer name of a point's look counts.
    #[test]
    fn movable_tables_and_newer_looks() {
        let Ok((mut gpu, _)) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)) else { return };
        let mut at = |column: serde_json::Value, after: serde_json::Value, x: usize, y: usize| {
            let mut c = json!({ "id": "3", "values": ["0"], "latex": "y_{1}", "color": "#ff0000", "pointSize": "40" });
            column.as_object().unwrap().iter().for_each(|(k, v)| c[k] = v.clone());
            let list = json!([{ "type": "table", "id": "1", "columns": [{ "id": "2", "values": ["0"], "latex": "x_{1}", "hidden": true }, c] }, after]);
            let mut g = Graph::load(&json!({ "graph": { "showGrid": false, "showXAxis": false, "showYAxis": false }, "expressions": { "list": list } }), (200.0, 200.0)).unwrap();
            let (mut scene, mut sheet) = (Scene::new(&g, (vec![[None; 3]; 2], vec![]), 1.0), Sheet::default());
            scene.draw(&mut g, &mut sheet);
            let p = gpu.picture_of(&mut sheet, None, 200, 200);
            let k = (y * 200 + x) * 4;
            match (p[k] > 200, p[k + 2] > 200) { (true, true) => "paper", (true, false) => "table", (false, true) => "line", _ => "?" }
        };
        let line = json!({ "type": "expression", "id": "4", "latex": "y=0", "color": "#0000ff", "lineWidth": "10" });
        let none = json!({ "type": "expression", "id": "4", "latex": "" });
        assert_eq!(at(json!({}), line.clone(), 100, 100), "line");
        assert_eq!(at(json!({ "dragMode": "XY" }), line, 100, 100), "table");
        // the corner of a square
        assert_eq!(at(json!({}), none.clone(), 116, 116), "paper");
        assert_eq!(at(json!({ "__stashed_V12PointStyle": "SQUARE" }), none, 116, 116), "table");
    }

    /// What the processor has at once stays until the paper moves: the card's dashes begin elsewhere, and that would be seen as a jump.
    #[test]
    fn a_quick_picture_stays() {
        let Ok((gpu, adapter)) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)) else { return };
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return;
        }
        const SIZE: (f64, f64) = (500.0, 300.0);
        let mut g = Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": "x^2+y^2<9", "color": "#c74440" }] } }), SIZE).unwrap();
        let mut sheet = Sheet::default();
        let mut settled = |g: &mut Graph, scene: &mut Scene| {
            scene.draw(g, &mut sheet);
            while scene.behind() {
                std::thread::sleep(std::time::Duration::from_millis(1));
                scene.draw(g, &mut sheet);
            }
            sheet.areas.len()
        };
        // (a machine that has much to do may be slow once)
        let quick = (0..50).find_map(|_| {
            let mut scene = Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0);
            scene.for_window(&gpu);
            (settled(&mut g, &mut scene) == 0).then_some(scene)
        });
        let mut scene = quick.expect("it is the processor's");
        assert_eq!(settled(&mut g, &mut scene), 0, "... and stays that");
        let [left, right, bottom, top] = g.viewport;
        g.see([left + 0.5, right + 0.5, bottom, top], SIZE);
        assert_eq!(settled(&mut g, &mut scene), 1, "it moves: the card draws it");
        assert_eq!(settled(&mut g, &mut scene), 1, "... and goes on when it stops");
    }

    /// Where 24 bits aren't enough numbers of two parts are there while the paper still moves. (It was looked at again only when it had stopped: then the
    /// dashes jumped.)
    #[test]
    fn a_moved_area_does_not_change_when_it_stops() {
        let Ok((gpu, adapter)) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)) else { return };
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return;
        }
        const SIZE: (f64, f64) = (1600.0, 900.0);
        let mut g = Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": "\\left|\\tan(x+iy)\\right|<1", "color": "#c74440" }] }, "graph": { "viewport": {}, "complex": true } }), SIZE).unwrap();
        let mut scene = Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0);
        scene.for_window(&gpu);
        scene.card_first = true;
        let mut sheet = Sheet::default();
        // near by they are enough, at the upper edge of the other one they aren't
        let (home, away) = ([-8.0, 8.0, -4.5, 4.5], [-4.0, 12.0, -3.0, 6.0]);
        let mut fine = |g: &mut Graph, to: [f64; 4], waits: bool| {
            g.see(to, SIZE);
            scene.draw(g, &mut sheet);
            while waits && scene.behind() {
                std::thread::sleep(std::time::Duration::from_millis(1));
                scene.draw(g, &mut sheet);
            }
            sheet.areas.iter().map(|a| a.program.fine).collect::<Vec<_>>()
        };
        assert_eq!(fine(&mut g, away, true), [true]);
        std::thread::sleep(crate::live::STILL * 2);
        fine(&mut g, home, true);
        std::thread::sleep(crate::live::STILL * 2);
        assert_eq!(fine(&mut g, home, true), [false]);
        assert_eq!(fine(&mut g, away, false), [true], "at once");
        std::thread::sleep(crate::live::STILL * 2);
        assert_eq!(fine(&mut g, away, false), [true], "... and when it stands still");
    }

    /// Another graph in the same window, or a formula that was edited: its items have the ids of the old ones, but nothing that was drawn for those stays.
    /// (A picture that was there at once stayed until the paper moved, and one that was still being worked out came back into the wrong graph.)
    #[test]
    fn nothing_stays_of_another_graph() {
        const SIZE: (f64, f64) = (500.0, 300.0);
        let card = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)).ok().filter(|c| c.1.get_info().device_type != wgpu::DeviceType::Cpu);
        let load = |latex: &str| Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": latex, "color": "#c74440" }] } }), SIZE).unwrap();
        let settled = |g: &mut Graph, scene: &mut Scene, sheet: &mut Sheet| {
            scene.draw(g, sheet);
            while scene.behind() {
                std::thread::sleep(std::time::Duration::from_millis(1));
                scene.draw(g, sheet);
            }
        };
        let scene = |g: &Graph, on_card: bool| {
            let mut s = Scene::new(g, (vec![[None; 3]; 1], vec![]), 1.0);
            s.live = true;
            if let Some((gpu, _)) = card.as_ref().filter(|_| on_card) { s.for_window(gpu) }
            s
        };
        // (the card has the long one at once, but its form for the mouse takes a while)
        let (quick, slow, long) = ("x^2+y^2<9", "\\sin(x^2+y^2)=\\cos(xy)", "\\sum_{n=1}^{2000}\\frac{\\sin(nx+y)}{n}>0");
        for on_card in [false, true] {
            for (first, wait, then) in [(quick, true, "(x-4)^2+y^2<4"), (quick, true, "\\int_1^x\\frac{1}{t}dt>y"), (quick, false, "(x-4)^2+y^2<4"), (slow, false, quick), (slow, true, quick), (long, true, "\\int_1^x\\frac{1}{t}dt>y"), (long, true, quick), (long, true, "y=\\sin(x)"), ("y=x^2", true, "y=\\sin(x)")] {
                let (mut g, mut sheet, mut right) = (load(first), Sheet::default(), Sheet::default());
                let mut s = scene(&g, on_card);
                if on_card {
                    // the card knows the second formula already, as after an undo
                    let mut known = load(then);
                    let mut warm = scene(&known, true);
                    (warm.card_first, warm.programs) = (true, s.programs.clone());
                    settled(&mut known, &mut warm, &mut right);
                }
                if wait && first == long && !on_card { continue }
                if wait { settled(&mut g, &mut s, &mut sheet) } else { s.draw(&mut g, &mut sheet) }
                if first == long {
                    let from = std::time::Instant::now();
                    while from.elapsed().as_millis() < 160 {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        s.draw(&mut g, &mut sheet);
                    }
                }
                let mut g = load(then);
                s.renew(&g, (vec![[None; 3]; 1], vec![]));
                let from = std::time::Instant::now();
                settled(&mut g, &mut s, &mut sheet);
                let took = from.elapsed().as_millis();
                let mut alone = load(then);
                let mut fresh = scene(&alone, false);
                settled(&mut alone, &mut fresh, &mut right);
                let forms = |s: &Sheet| s.meshes.iter().map(|m| (m.0.vertices.len(), m.0.indices.len())).collect::<Vec<_>>();
                // (either the card draws it, or it is the processor's picture)
                assert!(!sheet.areas.is_empty() || forms(&sheet) == forms(&right) && !forms(&right).is_empty(), "{first}, then {then}, card: {on_card}: {:?} instead of {:?}", forms(&sheet), forms(&right));
                assert!(took < 500, "{first}, then {then}, card: {on_card}: nobody waits for the old one, but it took {took} ms");
            }
        }
    }

    /// The card draws what the processor does, but for the pixels beside a border; and while a slider moves its program stays. Without a real
    /// card there is nothing to try.
    #[test]
    fn the_card_draws_the_same() {
        let Ok((mut gpu, adapter)) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)) else { return };
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return;
        }
        const SIZE: (f64, f64) = (500.0, 300.0);
        for latex in ["\\sin(\\frac{x^2+y^2}{9})<\\cos(\\frac{axy}{9})", "\\frac{\\cos(x)}{\\sin(y)}+a\\frac{\\sin(x)}{\\cos(x)}<\\sin(x)", "\\sum_{n=1}^{12}\\frac{\\sin(nx)}{n}\\ge a\\cos(y)", "r<3+a\\sin(5\\theta)", "x^2+(y-[-2,0,2])^2<\\frac{a}{4}",
            "\\left\\{x<0:x^2-y^2,x+y^3\\right\\}>a", "x^2-y^2>1\\left\\{x+ay>0\\right\\}", "\\frac{a}{xy}>1", "\\tan(\\frac{x^2+y^2}{9})=a", "\\ln(xy)+\\sqrt{x}<a",
            "\\sin(\\frac{xy}{a+2})>0\\{-2<x<3\\}", "\\sin(\\frac{xy}{a+2})>0\\{x^2+y^2<49\\}\\{y>-3\\}", "(x+0.013)!>a+y", "\\operatorname{nCr}(x,3)>ay", "\\operatorname{erf}(x-y)>\\frac{y}{a+3}", "\\operatorname{arcsinh}(xy)+\\operatorname{sech}(x)>a", "\\operatorname{round}(x,a)+\\operatorname{arccot}(y)>\\operatorname{arctanh}(\\frac{y}{5})",
            "\\operatorname{median}([x,y,xy,a])>0.5", "\\operatorname{stdev}([x,y,a])>2", "\\sum_{n=1}^{\\left|x\\right|+a}\\cos(\\frac{ny}{5})>0", "\\int_{y}^{x}e^{-at^2}dt>0.1", "\\operatorname{poissondist}(4).\\operatorname{cdf}(x+y)>\\frac{a}{6}", "\\operatorname{normaldist}(a,2).\\operatorname{pdf}(\\frac{xy}{5})>0.1"] {
            // with borders, then the filled area alone: there a border that is half a pixel off shows
            for lines in [true, false] {
            let load = || Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": "a=1" }, { "type": "expression", "id": "2", "latex": latex, "color": "#000000", "lines": latex.ends_with("=a") || lines, "fillOpacity": if lines { "0.4" } else { "1" } }] }, "graph": { "viewport": {} } }), SIZE).unwrap();
            let mut g = load();
            let mut on_card = Scene::new(&g, (vec![[None; 3]; 2], vec![]), 1.0);
            on_card.for_window(&gpu);
            on_card.card_first = true;
            on_card.programs = Some(gpu.areas.programs.clone());
            let programs = |g: &Gpu| g.areas.programs.known.lock().unwrap().len();
            let mut first = None;
            for a in [1.0, 1.3, 2.9] {
                let mut other = load();
                for g in [&mut g, &mut other] {
                    let d = g.items[0].def.unwrap();
                    g.now += 1;
                    g.set_value(d, crate::value::Val::Num(crate::num::float(a)), crate::value::Ty::Num);
                }
                let mut sheet = Sheet::default();
                on_card.draw(&mut g, &mut sheet);
                while on_card.behind() {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    on_card.draw(&mut g, &mut sheet);
                }
                assert!(!sheet.areas.is_empty(), "{latex}: the processor drew it");
                assert_eq!(*first.get_or_insert(programs(&gpu)), programs(&gpu), "{latex}: another program for a={a}");
                let card = gpu.picture_of(&mut sheet, None, SIZE.0 as u32, SIZE.1 as u32);
                let mut scene = Scene::new(&other, (vec![[None; 3]; 2], vec![]), 1.0);
                scene.draw(&mut other, &mut sheet);
                let waits = gpu.picture_of(&mut sheet, None, SIZE.0 as u32, SIZE.1 as u32);
                // where neither picture changes within 3 pixels both are the same
                let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
                let at = |p: &[u8], x: usize, y: usize| p[(y * w + x) * 4 + 1] as i32;
                let (mut off, mut far) = (0, 0);
                for y in 3..h - 3 {
                    for x in 3..w - 3 {
                        if !lines && !latex.ends_with("=a") && (at(&card, x, y) - at(&waits, x, y)).abs() > 100 {
                            // the processor misses thin ends: what is right the formula itself says, at 64 places in the pixel
                            let right = truth(&mut g, x, y);
                            far += (right - at(&card, x, y)).abs().gt(&(right - at(&waits, x, y)).abs()) as usize;
                        }
                        if (at(&card, x, y) - at(&waits, x, y)).abs() > 8 {
                            let near = |p: &[u8]| { let all = (y - 3..=y + 3).flat_map(|v| (x - 3..=x + 3).map(move |u| (u, v))).map(|(u, v)| at(p, u, v)); all.clone().max().unwrap() - all.min().unwrap() > 60 };
                            off += !(near(&card) || near(&waits)) as usize;
                        }
                    }
                }
                assert!(off <= 5, "{latex}, a={a}: {off} pixels differ away from borders");
                assert!(lines || far <= 12, "{latex}, a={a}: in {far} pixels the processor is nearer to the formula");
            }
            }
        }
    }
    /// where 24 bits aren't enough the card counts with two numbers for each, and draws what the processor draws
    #[test]
    fn numbers_of_two_parts() {
        let Ok((mut gpu, adapter)) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)) else { return };
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return;
        }
        const SIZE: (f64, f64) = (500.0, 300.0);
        for (latex, x, y, wide) in [("x^2+y^2<1", 0.6, 0.8, 1e-7), ("x^2+y^2<1", 0.6, 0.8, 1e-10), ("(x+100000)^2-100000^2<200000y", 0.0, 0.0, 10.0), ("(\\sin(1000000x))^{3}<y^{3}", 1000.3, (1000000.0f64 * 1000.3).sin(), 1e-6), ("(\\sin(x))^{3}<y^{3}", 1000000.3, 1000000.3f64.sin(), 1e-3), ("(e^{x})^{3}>y^{3}", 1.0, std::f64::consts::E, 1e-8),
            ("(\\ln(x))^{3}<y^{3}", 3.0, 3f64.ln(), 1e-8), ("(\\sqrt{x})^{3}<y^{3}", 2.0, 2f64.sqrt(), 1e-8), ("(\\arctan(x))^{3}<y^{3}", 1.0, std::f64::consts::FRAC_PI_4, 1e-8), ("(x^{1.7})^{3}<y^{3}", 2.0, 2f64.powf(1.7), 1e-8),
            ("(\\frac{1}{x})^{3}<y^{3}", 3.0, 1.0 / 3.0, 1e-8), ("(\\sum_{n=1}^{9}\\frac{\\cos(nx)}{n})^{3}<y^{3}", 1.0, (1..10).map(|n| (n as f64).cos() / n as f64).sum(), 1e-8),
            ("(\\operatorname{sinh}(x)-\\operatorname{sinh}(1))^{3}<y^{3}", 1.0, 0.0, 1e-8), ("(\\tanh(x)+\\operatorname{cosh}(x)-\\tanh(0.3)-\\operatorname{cosh}(0.3))^{3}<y^{3}", 0.3, 0.0, 1e-8),
            ("(\\tan(x)+\\sec(x)-\\tan(1)-\\sec(1))^{3}<y^{3}", 1.0, 0.0, 1e-8), ("(\\cot(x)+\\csc(x)-\\cot(2)-\\csc(2))^{3}<y^{3}", 2.0, 0.0, 1e-8), ("(\\arcsin(x)-2\\arccos(x)-\\arcsin(0.4)+2\\arccos(0.4))^{3}<y^{3}", 0.4, 0.0, 1e-8),
            ("(\\arctan(x,y+2)-\\arctan(1,2))^{3}<y^{3}", 1.0, 0.0, 1e-8), ("(\\log(x)+\\log_{3}(x)-\\log(7)-\\log_{3}(7))^{3}<y^{3}", 7.0, 0.0, 1e-8), ("(x^{\\frac{1}{3}}-(-2)^{\\frac{1}{3}}+(x+3)^{\\frac{2}{3}}-1)^{3}<y^{3}", -2.0, 0.0, 1e-8),
            ("(x^{-3}-3^{-3}+x^{7}-3^{7})^{3}<(1000y)^{3}", 3.0, 0.0, 1e-8), ("(\\min(x,2)+\\max(x,0.5)+\\left|x-3\\right|-\\operatorname{sign}(x)-3)^{3}<y^{3}", 1.0, 0.0, 1e-8), ("(\\operatorname{ceil}(x+0.5)+\\operatorname{round}(x)+\\operatorname{mod}(x,0.7)-0.3-3)^{3}<y^{3}", 1.0, 0.0, 1e-8),
            ("(\\left\\{x<1:x-1,x>1.000000001:2x-2,3x-3\\right\\})^{3}<y^{3}", 1.0, 0.0, 1e-8), ("(\\left\\{x<1:4,x<2:x-1,7\\right\\}+\\sqrt{x^{2}+y^{2}}-1)^{3}<y^{3}", 1.0, 0.0, 1e-8),
            ("\\operatorname{mod}(\\operatorname{floor}(x)\\cdot 1234.567+1000\\cdot[0.3,0.77,0.51,0.13][\\operatorname{mod}(\\operatorname{floor}(y+59547.3),4)+1],1)>0.5", 60000.0, 0.0, 30.0)] {
            // (no border exactly through the corners of pixels: which side they are on is chance)
            let (x, y) = (x + wide * 0.00137, y + wide * 0.00071);
            let load = || Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": latex, "color": "#000000", "lines": false, "fillOpacity": "1" }] },
                "graph": { "viewport": { "xmin": x - wide, "xmax": x + wide, "ymin": y - wide * 0.6, "ymax": y + wide * 0.6 }, "showGrid": false, "showXAxis": false, "showYAxis": false } }), SIZE).unwrap();
            let mut g = load();
            let mut on_card = Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0);
            on_card.for_window(&gpu);
            on_card.card_first = true;
            on_card.programs = Some(gpu.areas.programs.clone());
            let mut sheet = Sheet::default();
            on_card.draw(&mut g, &mut sheet);
            while on_card.behind() {
                std::thread::sleep(std::time::Duration::from_millis(1));
                on_card.draw(&mut g, &mut sheet);
            }
            assert!(sheet.areas.first().is_some_and(|a| a.program.fine), "{latex} {wide}: not drawn with numbers of two parts");
            // (by its own program: the one that reads may have been there first)
            sheet.areas = sheet.areas.iter().map(|a| {
                while a.program.ready().is_none() { std::thread::sleep(std::time::Duration::from_millis(1)) }
                std::sync::Arc::new(super::Area { id: a.id ^ 1, read: None, ..(**a).clone() })
            }).collect();
            let card = gpu.picture_of(&mut sheet, None, SIZE.0 as u32, SIZE.1 as u32);
            // once more by the program that reads its steps
            while gpu.areas.programs.reader2.get().is_none() { std::thread::sleep(std::time::Duration::from_millis(5)) }
            // (as another program, or it would be the picture that is there)
            let read: Vec<std::sync::Arc<super::Area>> = sheet.areas.iter().map(|a| {
                let steps = a.program.steps.as_ref().map(|s| crate::reader::Steps { all: s.all.clone(), shares: false });
                let program = std::sync::Arc::new(super::Program { made: Default::default(), steps, there: Default::default(), shares: false, fine: true, dear: [(); 2].map(|_| [(); 2].map(|_| 1f32.to_bits().into())) });
                std::sync::Arc::new(super::Area { id: !a.id, read: program.is_read().then_some(super::Read { own: [1.0, 0.0], shares: false, guessed: false }), program, ..(**a).clone() })
            }).collect();
            assert!(read[0].read.is_some(), "{latex}: it can't be read");
            sheet.areas = read;
            let read = gpu.picture_of(&mut sheet, None, SIZE.0 as u32, SIZE.1 as u32);
            let others = card.chunks(4).zip(read.chunks(4)).filter(|(a, b)| (a[1] as i32 - b[1] as i32).abs() > 40).count();
            let mut other = load();
            let mut scene = Scene::new(&other, (vec![[None; 3]; 1], vec![]), 1.0);
            scene.draw(&mut other, &mut sheet);
            let waits = gpu.picture_of(&mut sheet, None, SIZE.0 as u32, SIZE.1 as u32);
            let (mut off, mut far, mut dark) = (0, 0, 0);
            for k in 0..(SIZE.0 * SIZE.1) as usize {
                let d = (card[k * 4 + 1] as i32 - waits[k * 4 + 1] as i32).abs();
                (off, far, dark) = (off + (d > 40) as usize, far + (d > 128) as usize, dark + (waits[k * 4 + 1] < 128) as usize);
            }
            println!("{latex} {wide}: {off} pixels off, {far} by more than half, {dark} dark, {others} others when it is read");
            // (there it isn't made)
            let others = if adapter.get_info().backend == wgpu::Backend::Dx12 { 0 } else { others };
            assert!(others <= 60, "{latex} {wide}: {others} pixels are others when it is read");
            assert!(dark > 2000 && dark < 148_000, "{latex} {wide}: nothing to see");
            assert!(off <= 60 && far <= 10, "{latex} {wide}: {off} pixels off, {far} by more than half");
        }
    }
    /// numbers far from nothing are a little off: a border must not be taken for one that jumps for that, or each of its pixels begins a dash
    #[test]
    fn far_borders_are_dashed() {
        let Ok((mut gpu, adapter)) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)) else { return };
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return;
        }
        const SIZE: (f64, f64) = (600.0, 400.0);
        for k in 0..12 {
            let (x, y, unit) = (100000.3, 0.4, 2.1e-7 + k as f64 * 1.7e-9);
            let load = || Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": "\\sin(x^2+y^2)<\\cos(xy)", "color": "#000000", "fillOpacity": "0" }] },
                "graph": { "viewport": { "xmin": x - unit * 300.0, "xmax": x + unit * 300.0, "ymin": y - unit * 200.0, "ymax": y + unit * 200.0 }, "showGrid": false, "showXAxis": false, "showYAxis": false } }), SIZE).unwrap();
            let mut g = load();
            let mut on_card = Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0);
            on_card.for_window(&gpu);
            on_card.card_first = true;
            on_card.programs = Some(gpu.areas.programs.clone());
            let mut sheet = Sheet::default();
            on_card.draw(&mut g, &mut sheet);
            while on_card.behind() {
                std::thread::sleep(std::time::Duration::from_millis(1));
                on_card.draw(&mut g, &mut sheet);
            }
            assert!(sheet.areas.first().is_some_and(|a| a.program.fine), "not drawn with numbers of two parts");
            let dark = |p: Vec<u8>| p.chunks(4).filter(|p| p[1] < 128).count() as f64;
            let card = dark(gpu.picture_of(&mut sheet, None, SIZE.0 as u32, SIZE.1 as u32));
            let mut other = load();
            Scene::new(&other, (vec![[None; 3]; 1], vec![]), 1.0).draw(&mut other, &mut sheet);
            let waits = dark(gpu.picture_of(&mut sheet, None, SIZE.0 as u32, SIZE.1 as u32));
            println!("{k}: {card} dark pixels, {waits} by the processor");
            assert!(waits > 1000.0 && (card / waits - 1.0).abs() < 0.03, "{k}: {card} dark pixels, {waits} by the processor");
        }
    }
    /// each function of twofold.wgsl gives what it should, to the last of its 47 bits. (A compiler that works a first guess out more exactly in one place
    /// than in another takes half of them away.)
    #[test]
    fn two_parts_are_exact() {
        let Ok((gpu, adapter)) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None)) else { return };
        // (DirectX 12 is what is left when the card's memory is full; its compiler takes minutes for these, and they aren't used there)
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu || adapter.get_info().backend == wgpu::Backend::Dx12 {
            return;
        }
        // (`i` is 1, but the compiler doesn't know)
        let p = |x: f64| { let [h, l] = crate::twofold::parts(x); format!("vec2f({h:?} * i, {l:?} * i)") };
        let one = |name: &str, x: f64, y: f64| (format!("{name}({})", p(x)), y);
        let two = |name: &str, x: f64, z: f64, y: f64| (format!("{name}({}, {})", p(x), p(z)), y);
        let mut all = vec![];
        for x in [0.3, 1.5, 0.7, 3.1, 7.7, 41.3, 1e-3] {
            all.extend([one("ln2", x, x.ln()), one("root2", x, x.sqrt()), one("exp_2", -x, (-x).exp()), one("exp_2", x, x.exp()), one("sine2", x, x.sin()), one("cosine2", x, x.cos()), one("tangent2", x, x.tan()), one("angle_2", x, x.atan()),
                one("sinus_h2", x, x.sinh()), one("cosinus_h2", -x, x.cosh()), one("tangent_h2", x, x.tanh()), two("over", 1.1, x, 1.1 / x), two("times", 1.1, x, 1.1 * x), two("plus", 1.1, x, 1.1 + x), two("minus", x, 1.1, x - 1.1),
                two("power2", x, 1.3, x.powf(1.3)), two("angle22", -x, 1.1, (-x).atan2(1.1)), two("rest2", 1000.1, x, 1000.1f64.rem_euclid(x)), one("sine2", x * 1e6, (x * 1e6).sin())]);
        }
        for x in [0.3, -0.9, 0.01] { all.extend([one("arcsine2", x, x.asin()), one("arccosine2", x, x.acos())]) }
        let cases: String = all.iter().enumerate().map(|(k, (l, _))| format!("case {k}: {{ v = {l}; }}\n")).collect();
        let n = all.len() as u32;
        let text = format!("{}\n{}\n{}\nfn fine(x0: vec2f, x1: vec2f) -> f32 {{ return 0.0; }}
@fragment fn probe(@builtin(position) p: vec4f) -> @location(0) vec4u {{ var v = vec2f(0.0); let i = area.fill.y; switch (i32(p.y)) {{ {cases} default: {{}} }} return vec4u(bitcast<u32>(v.x), bitcast<u32>(v.y), 0u, 0u); }}", super::OWN, super::twofold(), crate::twofold::TEXT);
        let programs = gpu.areas.programs.clone();
        let m = programs.module(&text);
        let pipe = programs.pipeline(&m, "probe", super::LINKS, false, 1);
        let d = &gpu.device;
        let size = wgpu::Extent3d { width: 1, height: n, depth_or_array_layers: 1 };
        let t = d.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: super::LINKS, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None });
        let mut u = [0u32; 28];
        // area.fill: 0, 1, 1.5, 0.4054651; then odd
        u[16..20].copy_from_slice(&[0.0f32, 1.0, 1.5, 0.4054651].map(f32::to_bits));
        u[24..28].copy_from_slice(&[f32::NAN, f32::INFINITY, 0.0, 0.0].map(f32::to_bits));
        let b = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 256, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        gpu.queue.write_buffer(&b, 0, bytemuck::cast_slice(&u));
        let steps = programs.steps();
        let tex = |format| d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None }).create_view(&Default::default());
        let (f, i, g) = (tex(wgpu::TextureFormat::R32Float), tex(super::CELLS), tex(wgpu::TextureFormat::R32Float));
        let e = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &programs.groups, entries: &[
            e(0, wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &b, offset: 0, size: std::num::NonZeroU64::new(112) })), e(1, wgpu::BindingResource::TextureView(&f)), e(2, wgpu::BindingResource::TextureView(&i)), e(3, wgpu::BindingResource::TextureView(&i)), e(4, wgpu::BindingResource::TextureView(&i)), e(5, wgpu::BindingResource::TextureView(&g)), e(6, steps.as_entire_binding())] });
        let r = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 256 * n as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut c = d.create_command_encoder(&Default::default());
        { let v = t.create_view(&Default::default()); let mut p = c.begin_render_pass(&wgpu::RenderPassDescriptor { color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &v, depth_slice: None, resolve_target: None, ops: Default::default() })], ..Default::default() }); p.set_pipeline(&pipe); p.set_bind_group(0, &group, &[0]); p.draw(0..3, 0..1); }
        c.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &r, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: None } }, size);
        gpu.queue.submit([c.finish()]);
        r.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        let _ = d.poll(wgpu::PollType::wait_indefinitely());
        let data = r.slice(..).get_mapped_range().unwrap().to_vec();
        for (k, (l, y)) in all.iter().enumerate() {
            let w = |j: usize| f32::from_le_bytes(data[k * 256 + 4 * j..k * 256 + 4 * j + 4].try_into().unwrap()) as f64;
            // (what is left of 1000.1 has the last digits of that)
            let off = (w(0) + w(1) - y).abs() / if l.starts_with("rest2") { 1000.1 * (1.0 / y).max(1.0) } else { y.abs().max(1e-3) };
            println!("{l}: {} is {y}, off by 2^{:.1}", w(0) + w(1), off.max(1e-30).log2());
            assert!(off < 2f64.powi(-41), "{l}: {} is {y}", w(0) + w(1));
        }
    }
}
