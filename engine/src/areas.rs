//! Areas and lines of formulas in x and y that the graphics card works out itself, pixel by pixel. The formula becomes a program of the card
//! (shade.rs), made once; what changes (sliders, lists, where the paper is) are numbers that it reads. See area.wgsl for what it does.
use crate::shade;
use crate::tiles::Grid;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const OWN: &str = include_str!("area.wgsl");
const FORMULA: &str = include_str!("formula.wgsl");
/// corners around what can be seen: lines and their dashes begin a little outside
pub const AROUND: i32 = 24;
/// a line this wide or wider is left to the processor, in pixels of the graph: the card looks at every pixel that near
pub const WIDEST: f64 = 8.0;
/// what all areas together may take on the card, and how many there are at most
pub const ROOM: u64 = if cfg!(target_arch = "wasm32") { 256 << 20 } else { 512 << 20 };
pub const MOST: usize = 64;
/// numbers in a row of their texture
const ROW: usize = 1024;

/// without them everything is worked out by the processor (`--areas processor`)
pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

type Made = OnceLock<Option<wgpu::RenderPipeline>>;
/// of one formula: empty until it is ready, None if the card doesn't take it
pub struct Program(Made);
impl Program {
    pub fn ready(&self) -> Option<bool> {
        self.0.get().map(|p| p.is_some())
    }
}
/// those that don't hang on the formula
struct Common {
    ways: wgpu::RenderPipeline,
    follow_ways: wgpu::RenderPipeline,
    links: wgpu::RenderPipeline,
    follow: wgpu::RenderPipeline,
    somewhere: wgpu::RenderPipeline,
    picture: wgpu::RenderPipeline,
    /// ... to be kept, and what is kept once more
    kept: wgpu::RenderPipeline,
    again: wgpu::RenderPipeline,
}
pub struct Programs {
    device: wgpu::Device,
    format: wgpu::TextureFormat,
    samples: u32,
    groups: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    common: OnceLock<Option<Common>>,
    begun: std::sync::atomic::AtomicBool,
    known: Mutex<HashMap<String, Arc<Program>>>,
}

const CELLS: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;
const LINKS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Uint;
const BLOCKS: wgpu::TextureFormat = wgpu::TextureFormat::R8Uint;

impl Programs {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Arc<Programs> {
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
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&groups)], immediate_size: 0 });
        Arc::new(Programs { device: device.clone(), format, samples, groups, layout, common: OnceLock::new(), begun: false.into(), known: Mutex::default() })
    }
    fn pipeline(&self, module: &wgpu::ShaderModule, entry: &str, format: wgpu::TextureFormat, screen: bool) -> wgpu::RenderPipeline {
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&self.layout),
            vertex: wgpu::VertexState { module, entry_point: Some("everything"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: screen.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState { count: if screen { self.samples } else { 1 }, ..Default::default() },
            multiview_mask: None,
            cache: None,
        })
    }
    fn module(&self, text: &str) -> wgpu::ShaderModule {
        self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(text.into()) })
    }
    fn common(&self) -> Common {
        let m = self.module(OWN);
        Common { ways: self.pipeline(&m, "ways", LINKS, false), follow_ways: self.pipeline(&m, "follow_ways", LINKS, false), links: self.pipeline(&m, "links", LINKS, false), follow: self.pipeline(&m, "follow", LINKS, false), somewhere: self.pipeline(&m, "somewhere", BLOCKS, false), picture: self.pipeline(&m, "picture", self.format, true), kept: self.pipeline(&m, "picture", self.format, false), again: self.pipeline(&m, "again", self.format, true) }
    }
    /// The program of a formula. It is made beside the pictures: a card's driver may take long for it.
    pub fn of(self: &Arc<Programs>, value: String) -> Arc<Program> {
        let mut known = self.known.lock().unwrap();
        if let Some(p) = known.get(&value) {
            return p.clone();
        }
        if known.len() > 64 {
            known.retain(|_, p| Arc::strong_count(p) > 1);
        }
        let new = Arc::new(Program(OnceLock::new()));
        known.insert(value.clone(), new.clone());
        drop(known);
        if !self.begun.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.make(|all| { let c = all.common(); move |all: &Programs, fine| { let _ = all.common.set(fine.then_some(c)); } });
        }
        let to = new.clone();
        self.make(move |all| {
            let p = all.pipeline(&all.module(&format!("{OWN}\n{FORMULA}\n{value}")), "formula", CELLS, false);
            move |_: &Programs, fine| { let _ = to.0.set(fine.then_some(p)); }
        });
        new
    }
    /// Makes something for the card and then tells whether the card took it: what it doesn't take is no reason to stop.
    fn make<T: FnOnce(&Programs, bool) + 'static>(self: &Arc<Programs>, work: impl FnOnce(&Programs) -> T + crate::crew::Goes + 'static) {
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
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(asked());
    }
    /// how many corners there may be in a row: names of places on lines (area.wgsl) have 13 bits for each side
    pub fn widest(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d.min(8191)
    }
    /// everything that is needed for any area is there; None: not yet
    pub fn ready(&self) -> Option<bool> {
        self.common.get().map(|c| c.is_some())
    }
}

/// one element of an area, or of an equation, as the card has to draw it
#[derive(Clone)]
pub struct Area {
    /// of which item and element
    pub id: u64,
    pub program: Arc<Program>,
    cells: [i32; 2],
    numbers: Vec<f32>,
    element: f32,
    turn: f32,
    offset: [f32; 2],
    width: f32,
    dash: [f32; 2],
    sight: [f32; 4],
    fill: [f32; 4],
    line: [f32; 4],
    /// the paper is being moved: this will be drawn again beside where it is
    loose: bool,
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
    pub fn holds(&self, away: [f64; 2], size: (f64, f64)) -> bool {
        (0..2).all(|k| { let o = away[k] - self.from[k] as f64; o >= AROUND as f64 - 1e-6 && o + [size.0, size.1][k] + AROUND as f64 <= self.cells[k] as f64 - 1.0 })
    }
}
impl Area {
    pub fn new(id: u64, program: Arc<Program>, flat: &crate::flat::Flat, element: usize, below: bool, grid: &Grid, away: [f64; 2], Part { from, cells }: Part, loose: bool, l: Looks) -> Area {
        let mut numbers: Vec<f32> = (0..cells[0]).map(|x| grid.at(from[0] + x, 0)[0] as f32).chain((0..cells[1]).map(|y| grid.at(0, from[1] + y)[1] as f32)).collect();
        shade::numbers(flat, &mut numbers);
        let offset = [0, 1].map(|k| away[k] - from[k] as f64);
        let sight = [0, 1, 2, 3].map(|k| l.sight[k] - from[k % 2] as f64);
        Area { id, program, cells, numbers, element: element as f32, turn: if below { -1.0 } else { 1.0 }, offset: offset.map(|x| x as f32), width: l.width as f32, dash: l.dash.map(|x| x as f32), sight: sight.map(|x| x as f32), fill: l.fill, line: l.line, loose }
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
    /// bytes on the card
    pub fn room(&self, scale: f64) -> u64 {
        self.cells[0] as u64 * self.cells[1] as u64 * (if self.dashed() { 20 } else { 4 } + (4.0 * scale * scale) as u64)
    }
    /// the same border runs through the same pixels
    fn as_before(&self, o: &Area) -> bool {
        let bits = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits());
        Arc::ptr_eq(&self.program, &o.program) && self.cells == o.cells && self.element == o.element && self.turn == o.turn && bits(&self.numbers, &o.numbers)
    }
    pub fn same(&self, o: &Area) -> bool {
        self.id == o.id && self.as_before(o) && (self.offset, self.width, self.dash, self.sight, self.fill, self.line) == (o.offset, o.width, o.dash, o.sight, o.fill, o.line)
    }
    fn looks(&self) -> (f32, [f32; 2], [f32; 4], [f32; 4]) {
        (self.width, self.dash, self.fill, self.line)
    }
    fn uniform(&self, mode: i32, offset: [f32; 2], scale: f32, inverted: bool, left: f32) -> [u32; 28] {
        let f = f32::to_bits;
        let mut u = [0; 28];
        u[..8].copy_from_slice(&[self.cells[0] as u32, self.cells[1] as u32, mode as u32, (self.cells[0] + self.cells[1]) as u32, f(self.element), f(self.turn), f(scale), f(self.width)]);
        let rest = [&offset[..], &self.dash, &self.sight, &self.fill, &self.line, &[f32::NAN, f32::INFINITY, inverted as u32 as f32, left]].concat();
        u[8..].iter_mut().zip(rest).for_each(|(u, x)| *u = f(x));
        u
    }
}

/// what is kept of an area on the card
struct Slot {
    area: Arc<Area>,
    uniforms: wgpu::Buffer,
    numbers: (wgpu::Texture, u32),
    cells: wgpu::TextureView,
    blocks: wgpu::TextureView,
    links: Option<wgpu::TextureView>,
    show: wgpu::BindGroup,
    image: Option<Image>,
    /// this picture is that one, moved
    again: bool,
}
/// an area as it was drawn, with what is around the paper
struct Image {
    size: [i32; 2],
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
    /// which area it shows, at how many pixels of the screen for one of the graph, in which colours, and from which pixel on the graph began; None: it is out of date
    of: Option<(Arc<Area>, f32, bool, [f32; 2])>,
}
impl Image {
    /// where the graph begins on it now, if it shows this area; whole pixels only
    fn shift(&self, a: &Area, scale: f32, inverted: bool, seen: [f32; 2]) -> Option<[f32; 2]> {
        let (o, s, i, begin) = self.of.as_ref()?;
        if *s != scale || *i != inverted || o.looks() != a.looks() {
            return None;
        }
        let by = [0, 1].map(|k| begin[k] + (a.offset[k] - o.offset[k]) * scale);
        (0..2).all(|k| (by[k] - by[k].round()).abs() < 0.01 && by[k].round() >= 0.0 && by[k].round() + seen[k] <= self.size[k] as f32).then(|| by.map(f32::round))
    }
}
/// the areas that were in the last picture
pub struct Slots {
    pub programs: Arc<Programs>,
    all: HashMap<u64, Slot>,
    /// what is only needed on the way, for all of one size: values, and links
    spare: Option<([i32; 2], wgpu::TextureView, Option<wgpu::TextureView>)>,
    nothing: Option<[wgpu::TextureView; 2]>,
}
/// uniforms of the second step stand so far behind those of the first
const STEP: u32 = 256;

impl Slots {
    pub fn new(programs: Arc<Programs>) -> Slots {
        Slots { programs, all: HashMap::new(), spare: None, nothing: None }
    }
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
    fn target(&self, size: [i32; 2], format: wgpu::TextureFormat) -> wgpu::TextureView {
        self.texture(size, format, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default())
    }
    fn group(&self, uniforms: &wgpu::Buffer, numbers: &wgpu::Texture, uint: [&wgpu::TextureView; 3], image: &wgpu::TextureView) -> wgpu::BindGroup {
        let view = numbers.create_view(&Default::default());
        let texture = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        self.programs.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.programs.groups,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: uniforms, offset: 0, size: std::num::NonZeroU64::new(112) }) },
                texture(1, &view), texture(2, uint[0]), texture(3, uint[1]), texture(4, uint[2]), texture(5, image),
            ],
        })
    }
    /// Works out what is new in this picture. `left`: where the graph begins on the screen; `seen`: how large it is there.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&mut self, queue: &wgpu::Queue, e: &mut wgpu::CommandEncoder, areas: &[Arc<Area>], scale: f32, inverted: bool, left: f32, seen: [f32; 2]) {
        self.all.retain(|id, _| areas.iter().any(|a| a.id == *id));
        if areas.is_empty() {
            self.spare = None;
            return;
        }
        let programs = self.programs.clone();
        let Some(Some(common)) = programs.common.get() else { return };
        if self.nothing.is_none() {
            self.nothing = Some([self.target([1, 1], CELLS), self.target([1, 1], programs.format)]);
        }
        let [nothing, blank] = self.nothing.clone().unwrap();
        for a in areas {
            let Some(Some(formula)) = a.program.0.get() else { continue };
            let mut slot = self.all.remove(&a.id);
            let known = slot.as_ref().is_some_and(|s| s.area.as_before(a));
            // the way along a line is only worked out for dashes, and begins where they do
            let linked = !a.dashed() || slot.as_ref().is_some_and(|s| known && s.links.is_some() && s.area.sight == a.sight);
            if slot.as_ref().is_some_and(|s| s.area.cells != a.cells || s.links.is_some() != a.dashed()) {
                slot = None;
            }
            let rows = (a.numbers.len().div_ceil(ROW)) as u32;
            if slot.as_ref().is_some_and(|s| s.numbers.1 < rows) {
                slot = None;
            }
            let known = known && slot.is_some();
            let mut s = slot.unwrap_or_else(|| {
                let uniforms = programs.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: STEP as u64 * 4, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                let numbers = self.texture([ROW as i32, rows as i32], wgpu::TextureFormat::R32Float, wgpu::TextureUsages::COPY_DST);
                let (cells, blocks) = (self.target(a.cells, CELLS), self.target(a.cells.map(|c| (c + 7) / 8), BLOCKS));
                let links = a.dashed().then(|| self.target(a.cells, LINKS));
                let show = self.group(&uniforms, &numbers, [&cells, links.as_ref().unwrap_or(&nothing), &blocks], &blank);
                Slot { area: a.clone(), uniforms, numbers: (numbers, rows), cells, blocks, links, show, image: None, again: false }
            });
            for mode in 0..2 {
                queue.write_buffer(&s.uniforms, mode as u64 * STEP as u64, bytemuck::cast_slice(&a.uniform(mode, a.offset, scale, inverted, left)));
            }
            if self.spare.as_ref().is_none_or(|p| p.0 != a.cells || a.dashed() && p.2.is_none()) {
                self.spare = Some((a.cells, self.target(a.cells, CELLS), a.dashed().then(|| self.target(a.cells, LINKS))));
            }
            let (_, values, between) = self.spare.clone().unwrap();
            let mut step = |pipeline: &wgpu::RenderPipeline, uint: [&wgpu::TextureView; 3], mode: u32, to: &wgpu::TextureView| {
                let group = self.group(&s.uniforms, &s.numbers.0, uint, &blank);
                let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                    ..Default::default()
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &group, &[mode * STEP]);
                pass.draw(0..3, 0..1);
            };
            let linked = linked && known;
            if !known {
                let mut all = a.numbers.clone();
                all.resize(rows as usize * ROW, 0.0);
                queue.write_texture(s.numbers.0.as_image_copy(), bytemuck::cast_slice(&all), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ROW as u32 * 4), rows_per_image: None }, wgpu::Extent3d { width: ROW as u32, height: rows, depth_or_array_layers: 1 });
                step(formula, [&nothing; 3], 0, &values);
                step(formula, [&values, &nothing, &nothing], 1, &s.cells);
                step(&common.somewhere, [&s.cells, &nothing, &nothing], 0, &s.blocks);
            }
            if let (false, Some(links), Some(between)) = (linked, &s.links, &between) {
                // up to 64 and then 64 times 64 pixels straight up; 22, 22 times 22 and so on along a line: more than 10,000
                step(&common.ways, [&s.cells, &nothing, &nothing], 0, links);
                step(&common.follow_ways, [&s.cells, links, &nothing], 0, between);
                step(&common.follow_ways, [&s.cells, between, &nothing], 0, links);
                step(&common.links, [&s.cells, links, &nothing], 0, between);
                step(&common.follow, [&s.cells, between, &nothing], 0, links);
                step(&common.follow, [&s.cells, links, &nothing], 0, between);
                step(&common.follow, [&s.cells, between, &nothing], 0, links);
            }
            // what only moves, or stays, is drawn once and then shown again
            let same = known && (linked || !a.dashed());
            if let (false, Some(i)) = (same, &mut s.image) { i.of = None }
            let mut shift = s.image.as_ref().and_then(|i| i.shift(a, scale, inverted, seen));
            if shift.is_none() && (same || a.loose) {
                let begin = a.offset.map(|o| ((o - AROUND as f32) * scale).floor().max(0.0));
                let size = a.cells.map(|c| ((c - 2 * AROUND) as f32 * scale).ceil() as i32);
                if s.image.as_ref().is_none_or(|i| i.size != size) {
                    let view = self.target(size, programs.format);
                    let group = self.group(&s.uniforms, &s.numbers.0, [&nothing; 3], &view);
                    s.image = Some(Image { size, view, group, of: None });
                }
                let there = [0, 1].map(|k| a.offset[k] - begin[k] / scale);
                queue.write_buffer(&s.uniforms, 3 * STEP as u64, bytemuck::cast_slice(&a.uniform(0, there, scale, inverted, 0.0)));
                step(&common.kept, [&s.cells, s.links.as_ref().unwrap_or(&nothing), &s.blocks], 3, &s.image.as_ref().unwrap().view);
                let i = s.image.as_mut().unwrap();
                i.of = Some((a.clone(), scale, inverted, begin));
                shift = i.shift(a, scale, inverted, seen);
            }
            s.again = shift.is_some();
            if let Some(by) = shift {
                queue.write_buffer(&s.uniforms, 2 * STEP as u64, bytemuck::cast_slice(&a.uniform(0, by, scale, inverted, left)));
            }
            s.area = a.clone();
            self.all.insert(a.id, s);
        }
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass, area: &Area) {
        if let (Some(s), Some(Some(common))) = (self.all.get(&area.id), self.programs.common.get()) {
            match &s.image {
                Some(i) if s.again => {
                    pass.set_pipeline(&common.again);
                    pass.set_bind_group(0, &i.group, &[2 * STEP]);
                }
                _ => {
                    pass.set_pipeline(&common.picture);
                    pass.set_bind_group(0, &s.show, &[0]);
                }
            }
            pass.draw(0..3, 0..1);
        }
    }
}

/// a mistake in a program is found without a card
#[cfg(test)]
pub fn check(value: &str) {
    use wgpu::naga;
    for text in [OWN, &format!("{OWN}\n{FORMULA}\n{value}")] {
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
        let (steps, many) = g.steps(1, None).unwrap();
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
            "\\left\\{x<0:x^2-y^2,x+y^3\\right\\}>a", "x^2-y^2>1\\left\\{x+ay>0\\right\\}", "\\frac{a}{xy}>1", "\\tan(\\frac{x^2+y^2}{9})=a", "\\ln(xy)+\\sqrt{x}<a"] {
            // with borders, then the filled area alone: there a border that is half a pixel off shows
            for lines in [true, false] {
            let load = || Graph::load(&json!({ "expressions": { "list": [{ "type": "expression", "id": "1", "latex": "a=1" }, { "type": "expression", "id": "2", "latex": latex, "color": "#000000", "lines": latex.ends_with("=a") || lines, "fillOpacity": if lines { "0.4" } else { "1" } }] }, "graph": { "viewport": {} } }), SIZE).unwrap();
            let mut g = load();
            let mut on_card = Scene::new(&g, (vec![[None; 3]; 2], vec![]), 1.0);
            on_card.for_window(&gpu);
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
}
