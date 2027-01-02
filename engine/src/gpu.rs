//! Draws a `Sheet` with the graphics card, into a window or into a file.
use crate::glyphs::SIDE;
use crate::panel::Side;
use crate::pictures::Picture;
use crate::scene::{Cover, Dot, Paint, Sheet, Vertex};
use wgpu::util::DeviceExt;

/// as many places in each pixel are looked at for the edges of shapes
const SAMPLES: u32 = 4;
/// colours are mixed as they are written, as browsers do
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
/// the same in the other order, for WebGL
const OTHER: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// milliseconds of work that may wait for the card before it gets more
#[cfg(target_arch = "wasm32")]
const MOST_WAITING: f64 = 12.0;

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub name: String,
    pub format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    /// for see-through lines, into a picture of their own
    alone: wgpu::RenderPipeline,
    /// for discs and squares, and room for them
    round: wgpu::RenderPipeline,
    dots: wgpu::Buffer,
    covers: Vec<Covered>,
    layout: wgpu::BindGroupLayout,
    how: wgpu::Sampler,
    /// how large the graph is, and the whole window
    screens: [(wgpu::Buffer, wgpu::BindGroup); 2],
    /// corners and triangles of the graph: more than one pair only when they are too many for a buffer
    rooms: Vec<(wgpu::Buffer, wgpu::Buffer)>,
    /// meshes that were in the last picture, and how they lie on the screen
    meshes: std::collections::HashMap<u64, (Rooms, wgpu::Buffer, wgpu::BindGroup)>,
    screen_layout: wgpu::BindGroupLayout,
    pub areas: crate::areas::Slots,
    /// when the last picture was handed over, and how much work was in it
    #[cfg(not(target_arch = "wasm32"))]
    sent: Option<(web_time::Instant, f64)>,
    /// ... and whether the browser says when that is done
    #[cfg(target_arch = "wasm32")]
    told_when_done: bool,
    #[cfg(target_arch = "wasm32")]
    asked: Option<(std::sync::Arc<std::sync::OnceLock<f64>>, f64, bool, web_time::Instant, Option<(std::sync::Arc<crate::areas::Program>, usize)>)>,
    #[cfg(target_arch = "wasm32")]
    clock: Option<Clock>,
    /// milliseconds until a page hears that the card is done, at the least
    #[cfg(target_arch = "wasm32")]
    trip: f64,
    /// work of areas that it got since then, and what it still has to do of that
    #[cfg(target_arch = "wasm32")]
    given: f64,
    /// that a picture has too much in it was said
    told: bool,
    /// the list beside the graph: its triangles, and the picture with its letters; None until there is a list
    side: Option<(wgpu::Buffer, wgpu::Buffer, wgpu::Texture, wgpu::BindGroup)>,
    /// for the 3D calculator
    pub solids: Option<crate::solid::Solids>,
    white: wgpu::BindGroup,
    pictures: Vec<wgpu::BindGroup>,
    words: Vec<Option<wgpu::BindGroup>>,
    smooth: Option<(u32, u32, wgpu::TextureView)>,
}

/// see-through lines on the card
struct Covered {
    of: Cover,
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
    screen: (wgpu::Buffer, wgpu::BindGroup),
    rooms: (wgpu::Buffer, wgpu::Buffer),
}

/// How long the card itself took for a picture. A page only hears of that some milliseconds later, however little it was.
#[cfg(target_arch = "wasm32")]
struct Clock {
    times: wgpu::QuerySet,
    found: wgpu::Buffer,
    back: wgpu::Buffer,
    dot: wgpu::TextureView,
}
#[cfg(target_arch = "wasm32")]
impl Clock {
    fn new(device: &wgpu::Device) -> Clock {
        let room = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage, mapped_at_creation: false });
        let dot = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Clock {
            times: device.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 2 }),
            found: room(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            back: room(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            dot: dot.create_view(&Default::default()),
        }
    }
    /// times can only be taken where a pass begins or ends: one that draws nothing
    fn mark(&self, e: &mut wgpu::CommandEncoder, k: u32) {
        e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.dot, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
            timestamp_writes: Some(wgpu::RenderPassTimestampWrites { query_set: &self.times, beginning_of_pass_write_index: None, end_of_pass_write_index: Some(k) }),
            ..Default::default()
        });
    }
    fn begin(&self, e: &mut wgpu::CommandEncoder) {
        self.mark(e, 0);
    }
    fn end(&self, e: &mut wgpu::CommandEncoder) {
        self.mark(e, 1);
        e.resolve_query_set(&self.times, 0..2, &self.found, 0);
        e.copy_buffer_to_buffer(&self.found, 0, &self.back, 0, 16);
    }
    /// milliseconds; None: the card's clock was set anew meanwhile
    fn read(&self, queue: &wgpu::Queue) -> Option<f64> {
        let t: [u64; 2] = {
            let all = self.back.slice(..).get_mapped_range().ok()?;
            [0, 8].map(|k| u64::from_le_bytes(all[k..k + 8].try_into().unwrap()))
        };
        self.back.unmap();
        let ms = t[1].checked_sub(t[0])? as f64 * queue.get_timestamp_period() as f64 / 1e6;
        (ms < 2000.0).then_some(ms)
    }
}

impl Gpu {
    /// draws the pictures of see-through lines that are new
    fn cover(&mut self, e: &mut wgpu::CommandEncoder, all: &[Cover]) {
        self.covers.drain(all.len().min(self.covers.len())..).for_each(|c| c.view.texture().destroy());
        for (i, c) in all.iter().enumerate() {
            if self.covers.get(i).is_some_and(|o| o.of == *c) {
                continue;
            }
            if self.covers.get(i).is_none_or(|o| o.of.size != c.size) {
                let t = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: c.size[0], height: c.size[1], depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                let view = t.create_view(&Default::default());
                let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.how) }] });
                let screen = screen(&self.device, &self.screen_layout);
                self.queue.write_buffer(&screen.0, 0, bytemuck::cast_slice(&[c.size[0] as f32, c.size[1] as f32, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0]));
                let rooms = (room(&self.device, 1 << 16, wgpu::BufferUsages::VERTEX), room(&self.device, 1 << 14, wgpu::BufferUsages::INDEX));
                let new = Covered { of: Cover::default(), view, group, screen, rooms };
                if i < self.covers.len() { std::mem::replace(&mut self.covers[i], new).view.texture().destroy() } else { self.covers.push(new) }
            }
            let most = self.device.limits().max_buffer_size.min(LARGEST);
            let fits = size_of_val(&c.vertices[..]) as u64 <= most && size_of_val(&c.indices[..]) as u64 <= most;
            if !fits {
                self.too_much();
            }
            let o = &mut self.covers[i];
            o.of.clone_from(c);
            let (v, n): (&[u8], &[u8]) = (bytemuck::cast_slice(&c.vertices), bytemuck::cast_slice(&c.indices));
            // room for twice as much, so that it isn't made anew all the time
            for (b, bytes, usage) in [(&mut o.rooms.0, v, wgpu::BufferUsages::VERTEX), (&mut o.rooms.1, n, wgpu::BufferUsages::INDEX)] {
                if fits && bytes.len() as u64 > b.size() {
                    *b = room(&self.device, (bytes.len() as u64 * 2).min(most) as usize, usage);
                }
                if fits {
                    self.queue.write_buffer(b, 0, bytes);
                }
            }
            let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &o.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.alone);
            pass.set_bind_group(0, &o.screen.1, &[]);
            pass.set_bind_group(1, &self.white, &[]);
            pass.set_vertex_buffer(0, o.rooms.0.slice(..));
            pass.set_index_buffer(o.rooms.1.slice(..), wgpu::IndexFormat::Uint32);
            let mut from = 0;
            for &(to, cut) in c.cuts.iter().filter(|_| fits) {
                let [x, y, w, h] = cut.unwrap_or([0, 0, c.size[0], c.size[1]]);
                pass.set_scissor_rect(x, y, w, h);
                pass.draw_indexed(from..to, 0, 0..1);
                from = to;
            }
        }
    }
    pub async fn new(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<(Gpu, wgpu::Adapter), String> {
        // Chrome on Windows can't choose and says so each time it is asked to
        #[cfg(target_arch = "wasm32")]
        let chooses = !web_sys::window().and_then(|w| w.navigator().user_agent().ok()).is_some_and(|a| a.contains("Windows"));
        #[cfg(not(target_arch = "wasm32"))]
        let chooses = true;
        let power_preference = if chooses { wgpu::PowerPreference::HighPerformance } else { wgpu::PowerPreference::None };
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference, compatible_surface: surface, ..Default::default() }).await
            .map_err(|e| format!("no graphics card to draw with: {e}"))?;
        let format = match surface.map(|s| s.get_capabilities(&adapter).formats) {
            Some(all) => [FORMAT, OTHER].into_iter().find(|f| all.contains(f)).ok_or(format!("the window doesn't take the colours as {FORMAT:?}"))?,
            None => FORMAT,
        };
        let least = if cfg!(target_arch = "wasm32") && adapter.get_info().backend == wgpu::Backend::Gl { wgpu::Limits::downlevel_webgl2_defaults() } else { wgpu::Limits::default() };
        // (a window asks the card itself how long it took: see `Clock`)
        let required_features = if cfg!(target_arch = "wasm32") { adapter.features() & wgpu::Features::TIMESTAMP_QUERY } else { wgpu::Features::empty() };
        let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor { required_features, required_limits: least.using_resolution(adapter.limits()), ..Default::default() }).await.map_err(|e| e.to_string())?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()) });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let screen_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None })],
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(1, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let groups = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&screen_layout), Some(&layout)], immediate_size: 0 });
        let make = |blend: wgpu::BlendState, count: u32| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&groups),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x3, 3 => Float32x4],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("pixel"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState { count, ..Default::default() },
            multiview_mask: None,
            cache: None,
        });
        let pipeline = make(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, SAMPLES);
        let alone = make(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, 1);
        let round = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&groups),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("around"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Dot>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("disc"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
            multiview_mask: None,
            cache: None,
        });
        let how = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let screens = [(); 2].map(|_| screen(&device, &screen_layout));
        let rooms = vec![(room(&device, 1 << 20, wgpu::BufferUsages::VERTEX), room(&device, 1 << 18, wgpu::BufferUsages::INDEX))];
        let info = adapter.get_info();
        // many faint areas are added up: eight bits for each would be too few, if the card can do better
        let fine = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
        let finer = if fine.allowed_usages.contains(wgpu::TextureUsages::RENDER_ATTACHMENT) && fine.flags.contains(wgpu::TextureFormatFeatureFlags::BLENDABLE) { wgpu::TextureFormat::Rgba16Float } else { format };
        let areas = crate::areas::Slots::new(crate::areas::Programs::new(&device, format, finer, SAMPLES));
        // it takes the browser's driver a while, and the first area would wait for it
        #[cfg(target_arch = "wasm32")]
        areas.programs.begin(adapter.get_info().backend != wgpu::Backend::Gl, adapter.get_info().backend != wgpu::Backend::Dx12);
        let mut g = Gpu {
            #[cfg(not(target_arch = "wasm32"))]
            sent: None,
            #[cfg(target_arch = "wasm32")]
            told_when_done: info.backend == wgpu::Backend::BrowserWebGpu,
            #[cfg(target_arch = "wasm32")]
            asked: None,
            #[cfg(target_arch = "wasm32")]
            clock: device.features().contains(wgpu::Features::TIMESTAMP_QUERY).then(|| Clock::new(&device)),
            #[cfg(target_arch = "wasm32")]
            trip: f64::INFINITY,
            #[cfg(target_arch = "wasm32")]
            given: 0.0,
            white: Gpu::texture(&device, &queue, &layout, &how, &Picture { width: 1, height: 1, pixels: vec![255; 4] }, false),
            name: format!("{} ({})", info.name, info.backend),
            dots: room(&device, 1 << 16, wgpu::BufferUsages::VERTEX), round, format, device, queue, pipeline, alone, covers: vec![], layout, how, screens, rooms, meshes: Default::default(), screen_layout, areas, told: false, side: None, solids: None, pictures: vec![], words: vec![], smooth: None,
        };
        g.device.on_uncaptured_error(std::sync::Arc::new(|e| crate::give_up(&format!("the graphics card: {e}"))));
        g.words.clear();
        Ok((g, adapter))
    }

    pub fn texture(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout, how: &wgpu::Sampler, p: &Picture, smaller: bool) -> wgpu::BindGroup {
        let (mut data, mut levels) = (std::borrow::Cow::Borrowed(&p.pixels), 1);
        if smaller {
            levels = halves(data.to_mut(), p.width as usize, p.height as usize);
        }
        let t = device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: p.width, height: p.height, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        }, wgpu::util::TextureDataOrder::LayerMajor, &data);
        let view = t.create_view(&Default::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(how) }] })
    }

    pub fn add_picture(&mut self, p: &Picture) -> Result<(), String> {
        let most = self.device.limits().max_texture_dimension_2d;
        if p.width > most || p.height > most {
            return Err(format!("{} x {} pixels are more than this graphics card takes ({most})", p.width, p.height));
        }
        self.pictures.push(Gpu::texture(&self.device, &self.queue, &self.layout, &self.how, p, true));
        Ok(())
    }

    /// the triangles of the list to the card, if they are new
    fn bring(&mut self, side: &mut Side) {
        if !std::mem::take(&mut side.changed) || side.indices.is_empty() {
            return;
        }
        let (v, i): (&[u8], &[u8]) = (bytemuck::cast_slice(&side.vertices), bytemuck::cast_slice(&side.indices));
        let (device, queue) = (&self.device, &self.queue);
        let s = self.side.get_or_insert_with(|| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = t.create_view(&Default::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.how) }] });
            (room(device, v.len() * 2, wgpu::BufferUsages::VERTEX), room(device, i.len() * 2, wgpu::BufferUsages::INDEX), t, group)
        });
        for p in side.patches.drain(..) {
            let to = wgpu::TexelCopyTextureInfo { texture: &s.2, mip_level: 0, origin: wgpu::Origin3d { x: p.at[0], y: p.at[1], z: 0 }, aspect: wgpu::TextureAspect::All };
            queue.write_texture(to, &p.pixels, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(p.size[0] * 4), rows_per_image: None }, wgpu::Extent3d { width: p.size[0], height: p.size[1], depth_or_array_layers: 1 });
        }
        if v.len() as u64 > s.0.size() {
            s.0 = room(device, v.len() * 2, wgpu::BufferUsages::VERTEX);
        }
        if i.len() as u64 > s.1.size() {
            s.1 = room(device, i.len() * 2, wgpu::BufferUsages::INDEX);
        }
        queue.write_buffer(&s.0, 0, v);
        queue.write_buffer(&s.1, 0, i);
    }

    fn too_much(&mut self) {
        if !std::mem::replace(&mut self.told, true) {
            crate::tell("this picture has more in it than fits on the graphics card: the rest isn't drawn");
        }
    }

    /// Hand a sheet to the card, and what stands beside it: the graph begins at `side.left`. Width and height are those of the whole window.
    pub fn draw(&mut self, sheet: &mut Sheet, mut side: Option<&mut Side>, target: &wgpu::TextureView, width: u32, height: u32) {
        if let Some(s) = &mut side {
            self.bring(s);
        }
        let left = side.as_ref().map_or(0, |s| s.left.min(width));
        let high = side.as_ref().map_or(height, |s| if s.high == 0 { height } else { s.high.min(height) });
        let graph = width - left;
        for (i, p) in sheet.new_words.drain(..) {
            if self.words.len() <= i {
                self.words.resize_with(i + 1, || None);
            }
            self.words[i] = Some(Gpu::texture(&self.device, &self.queue, &self.layout, &self.how, &p, false));
        }
        for (k, (w, h)) in [(graph, high), (width, height)].into_iter().enumerate() {
            self.queue.write_buffer(&self.screens[k].0, 0, bytemuck::cast_slice(&[w as f32, h as f32, sheet.inverted as u32 as f32, 0.0, 1.0, 1.0, 0.0, 0.0]));
        }
        let mut loads = loads(&sheet.vertices, &sheet.indices, self.device.limits().max_buffer_size.min(LARGEST) as usize);
        if loads.len() > MOST_ROOMS {
            loads.truncate(MOST_ROOMS);
            self.too_much();
        }
        self.meshes.retain(|id, _| sheet.meshes.iter().any(|m| m.0.id == *id));
        for (m, place) in &sheet.meshes {
            if !self.meshes.contains_key(&m.id) {
                let rooms = m.card.clone().unwrap_or_else(|| Rooms::new(&self.device, &m.vertices, &m.indices));
                if rooms.more {
                    self.too_much();
                }
                let (b, group) = screen(&self.device, &self.screen_layout);
                self.meshes.insert(m.id, (rooms, b, group));
            }
            self.queue.write_buffer(&self.meshes[&m.id].1, 0, bytemuck::cast_slice(&[graph as f32, high as f32, sheet.inverted as u32 as f32, 0.0, place[0], place[1], place[2], place[3]]));
        }
        for (k, l) in loads.iter().enumerate() {
            let own: Vec<u32>;
            let indices = &sheet.indices[l.indices.clone()];
            // counted from the first corner of this buffer
            let indices = if l.vertices.start == 0 { indices } else { own = indices.iter().map(|i| i - l.vertices.start as u32).collect(); &own };
            let (v, i): (&[u8], &[u8]) = (bytemuck::cast_slice(&sheet.vertices[l.vertices.clone()]), bytemuck::cast_slice(indices));
            // room for twice as much, so that it isn't made anew all the time
            let new = |bytes: &[u8], usage| room(&self.device, (bytes.len() * 2).min(self.device.limits().max_buffer_size.min(LARGEST) as usize).max(bytes.len()), usage);
            if self.rooms.len() == k {
                self.rooms.push((new(v, wgpu::BufferUsages::VERTEX), new(i, wgpu::BufferUsages::INDEX)));
            }
            if v.len() as u64 > self.rooms[k].0.size() {
                self.rooms[k].0 = new(v, wgpu::BufferUsages::VERTEX);
            }
            if i.len() as u64 > self.rooms[k].1.size() {
                self.rooms[k].1 = new(i, wgpu::BufferUsages::INDEX);
            }
            self.queue.write_buffer(&self.rooms[k].0, 0, v);
            self.queue.write_buffer(&self.rooms[k].1, 0, i);
        }
        self.rooms.truncate(loads.len().max(1));
        let most = self.device.limits().max_buffer_size.min(LARGEST) as usize / size_of::<Dot>();
        if sheet.dots.len() > most {
            self.too_much();
        }
        let dots: &[u8] = bytemuck::cast_slice(&sheet.dots[..sheet.dots.len().min(most)]);
        if dots.len() as u64 > self.dots.size() {
            self.dots = room(&self.device, (dots.len() * 2).min(most * size_of::<Dot>()), wgpu::BufferUsages::VERTEX);
        }
        if !dots.is_empty() {
            self.queue.write_buffer(&self.dots, 0, dots);
        }
        if self.smooth.as_ref().is_none_or(|s| (s.0, s.1) != (width, height)) {
            let t = self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: SAMPLES,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            texture_binding_view_dimension: None,
            });
            // (a browser gives the room of an old one back much later otherwise)
            if let Some(old) = self.smooth.replace((width, height, t.create_view(&Default::default()))) { old.2.texture().destroy() }
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(ms) = self.asked.as_ref().and_then(|a| a.0.get().copied()) {
            // the answer of a card that did nothing takes some milliseconds too: the shortest way there and back so far
            self.trip = self.trip.min(ms);
            let ms = match &self.clock { Some(c) => c.read(&self.queue), None => Some((ms - self.trip).max(0.1)) };
            let (_, did, read, _, only) = self.asked.take().unwrap();
            self.given = (self.given - did).max(0.0);
            if let Some(ms) = ms {
                self.areas.programs.took(did, ms, read, only.as_ref().map(|o| (&*o.0, o.1)));
            }
        }
        let mut e = self.device.create_command_encoder(&Default::default());
        // areas with nothing between them
        let (mut runs, mut open): (Vec<Vec<_>>, _) = (vec![], false);
        for &(paint, _) in &sheet.parts {
            let Paint::Area(i) = paint else { open = false; continue };
            if !std::mem::replace(&mut open, true) { runs.push(vec![]) }
            runs.last_mut().unwrap().push(sheet.areas[i].clone());
        }
        #[cfg(target_arch = "wasm32")]
        {
            // (by the speed it showed so far, and only when its answer is late)
            let late = self.asked.as_ref().is_some_and(|a| a.3.elapsed().as_secs_f64() * 1e3 > (self.trip + 8.0).clamp(10.0, 20.0));
            let known = self.areas.programs.known_by_now.load(std::sync::atomic::Ordering::Relaxed);
            // (nobody knows yet how fast it is: one picture, and then its answer)
            self.areas.full = !known && self.given > 0.0 && self.asked.is_some() || late && self.areas.programs.time_for(self.given) > MOST_WAITING * if self.areas.plays() { 2.0 } else { 1.0 };
        }
        #[cfg(target_arch = "wasm32")]
        let timed = self.asked.is_none() && !runs.is_empty();
        #[cfg(target_arch = "wasm32")]
        if let Some(c) = self.clock.as_ref().filter(|_| timed) {
            c.begin(&mut e);
        }
        self.areas.prepare(&self.queue, &mut e, &runs, sheet.scale as f32, sheet.inverted, left as f32, [graph as f32, high as f32]);
        self.cover(&mut e, &sheet.covers);
        if let Some(s) = sheet.solid.as_ref().filter(|_| graph > 0 && high > 0) {
            self.solids.get_or_insert_with(|| crate::solid::Solids::new(&self.device, &self.queue, self.format, SAMPLES)).draw(&self.device, &self.queue, &mut e, s, sheet.inverted, [graph, high]);
        }
        let [r, g, b] = if sheet.inverted { sheet.paper.map(|c| 1.0 - c) } else { sheet.paper };
        let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.smooth.as_ref().unwrap().2,
                depth_slice: None,
                resolve_target: Some(target),
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }), store: wgpu::StoreOp::Discard },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.screens[0].1, &[]);
        if (left > 0 || high < height) && graph > 0 {
            pass.set_viewport(left as f32, 0.0, graph as f32, high as f32, 0.0, 1.0);
            pass.set_scissor_rect(left, 0, graph, high);
        }
        if let Some(s) = self.solids.as_ref().filter(|_| sheet.solid.is_some() && graph > 0 && high > 0) {
            s.lay(&mut pass);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.screens[0].1, &[]);
        }
        let (mut from, mut k) = (0, usize::MAX);
        let (mut run, mut open) = (0, false);
        for &(paint, to) in sheet.parts.iter().filter(|_| graph > 0) {
            let first = !std::mem::replace(&mut open, matches!(paint, Paint::Area(_)));
            let group = match paint {
                Paint::Mesh(i) => {
                    let (rooms, _, group) = &self.meshes[&sheet.meshes[i].0.id];
                    pass.set_bind_group(0, group, &[]);
                    pass.set_bind_group(1, &self.white, &[]);
                    for r in &rooms.all {
                        pass.set_vertex_buffer(0, r.0.slice(..));
                        pass.set_index_buffer(r.1.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..r.2, 0, 0..1);
                    }
                    pass.set_bind_group(0, &self.screens[0].1, &[]);
                    k = usize::MAX;
                    continue;
                }
                Paint::Area(_) => {
                    if !first { continue }
                    self.areas.draw(&mut pass, run, [left, 0, graph, high]);
                    run += 1;
                    pass.set_pipeline(&self.pipeline);
                    pass.set_bind_group(0, &self.screens[0].1, &[]);
                    continue;
                }
                Paint::Dots(a, b) => {
                    let (a, b) = (a.min(most as u32), b.min(most as u32));
                    if a < b {
                        pass.set_pipeline(&self.round);
                        pass.set_bind_group(1, &self.white, &[]);
                        pass.set_vertex_buffer(0, self.dots.slice(a as u64 * size_of::<Dot>() as u64..));
                        pass.draw(0..6, 0..b - a);
                        pass.set_pipeline(&self.pipeline);
                        k = usize::MAX;
                    }
                    continue;
                }
                Paint::Plain => &self.white,
                Paint::Cover(i) => &self.covers[i].group,
                Paint::Picture(i) => &self.pictures[i],
                Paint::Words(i) => self.words[i].as_ref().unwrap(),
            };
            pass.set_bind_group(1, group, &[]);
            while from < to {
                // the buffer in which the next triangle lies
                let Some(n) = loads.iter().position(|l| (from as usize) < l.indices.end) else { break };
                if n != k {
                    k = n;
                    pass.set_vertex_buffer(0, self.rooms[k].0.slice(..));
                    pass.set_index_buffer(self.rooms[k].1.slice(..), wgpu::IndexFormat::Uint32);
                }
                let (first, end) = (loads[k].indices.start as u32, to.min(loads[k].indices.end as u32));
                pass.draw_indexed(from - first..end - first, 0, 0..1);
                from = end;
            }
            from = to;
        }
        if let (Some(s), Some((vertices, indices, _, letters))) = (side.filter(|s| !s.indices.is_empty()), &self.side) {
            pass.set_bind_group(0, &self.screens[1].1, &[]);
            pass.set_bind_group(1, letters, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
            pass.set_scissor_rect(0, 0, width, height);
            pass.draw_indexed(0..s.indices.len() as u32, 0, 0..1);
        }
        drop(pass);
        #[cfg(target_arch = "wasm32")]
        if let Some(c) = self.clock.as_ref().filter(|_| timed && self.areas.did > 0.0) {
            c.end(&mut e);
        }
        self.queue.submit([e.finish()]);
        let sent = Some((web_time::Instant::now(), self.areas.did)).filter(|s| s.1 > 0.0 && !self.areas.at_once);
        // A page is told when the card is done. Elsewhere one has to ask, and by the time of the next picture the answer says nothing.
        #[cfg(target_arch = "wasm32")]
        if let Some((start, did)) = sent.filter(|_| self.told_when_done) {
            if self.asked.is_none() { self.given = 0.0 }
            self.given += did;
            let took = std::sync::Arc::new(std::sync::OnceLock::new());
            // one at a time: those behind it would wait for it too
            if self.asked.is_none() {
                self.asked = Some((took.clone(), did, self.areas.programs.reading.load(std::sync::atomic::Ordering::Relaxed), start, self.areas.only.clone()));
                let done = move || { let _ = took.set(start.elapsed().as_secs_f64() * 1e3); };
                match &self.clock {
                    Some(c) => c.back.map_async(wgpu::MapMode::Read, .., move |_| done()),
                    None => self.queue.on_submitted_work_done(done),
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        { self.sent = sent }
    }

    /// until the card has done everything it was given
    pub fn wait(&mut self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((start, did)) = self.sent.take() {
            self.areas.programs.took(did, start.elapsed().as_secs_f64() * 1e3, self.areas.programs.reading.load(std::sync::atomic::Ordering::Relaxed), self.areas.only.as_ref().map(|o| (&*o.0, o.1)));
        }
    }

    /// draw it so many times without a window; milliseconds until the card was done, sorted
    pub fn times(&mut self, sheet: &mut Sheet, width: u32, height: u32, runs: usize) -> Vec<f64> {
        let view = self.canvas(width, height).create_view(&Default::default());
        let mut all: Vec<f64> = (0..runs).map(|_| {
            let start = web_time::Instant::now();
            self.draw(sheet, None, &view, width, height);
            self.wait();
            start.elapsed().as_secs_f64() * 1e3
        }).collect();
        all.sort_by(f64::total_cmp);
        all
    }
    pub fn canvas(&self, width: u32, height: u32) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// what the sheet looks like: red, green, blue, opacity
    pub fn picture_of(&mut self, sheet: &mut Sheet, side: Option<&mut Side>, width: u32, height: u32) -> Vec<u8> {
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let t = self.canvas(width, height);
        let patient = !std::mem::replace(&mut self.areas.at_once, true);
        self.draw(sheet, side, &t.create_view(&Default::default()), width, height);
        self.areas.at_once = !patient;
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let b = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &b, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, size);
        self.queue.submit([e.finish()]);
        b.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.wait();
        let data = b.slice(..).get_mapped_range().unwrap();
        let [red, blue] = if self.format == OTHER { [0, 2] } else { [2, 0] };
        data.chunks(row as usize).flat_map(|r| r[..width as usize * 4].chunks(4).flat_map(|p| [p[red], p[1], p[blue], p[3]])).collect()
    }
}

/// triangles that stay on the card: their buffers and how many corners the triangles in each have
#[derive(Clone)]
pub struct Rooms {
    all: Vec<(wgpu::Buffer, wgpu::Buffer, u32)>,
    /// they didn't all fit
    more: bool,
}
impl Rooms {
    /// also from another thread than the one that draws
    pub fn new(device: &wgpu::Device, vertices: &[Vertex], indices: &[u32]) -> Rooms {
        let loads = loads(vertices, indices, device.limits().max_buffer_size.min(LARGEST) as usize);
        let new = |contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents, usage });
        let all = loads.iter().take(MOST_ROOMS).map(|l| {
            let own: Vec<u32>;
            let indices = &indices[l.indices.clone()];
            let indices = if l.vertices.start == 0 { indices } else { own = indices.iter().map(|i| i - l.vertices.start as u32).collect(); &own };
            (new(bytemuck::cast_slice(&vertices[l.vertices.clone()]), wgpu::BufferUsages::VERTEX), new(bytemuck::cast_slice(indices), wgpu::BufferUsages::INDEX), indices.len() as u32)
        }).collect();
        Rooms { all, more: loads.len() > MOST_ROOMS }
    }
}

/// one buffer is at most so large, whatever the card says it can, and there are at most so many
const LARGEST: u64 = 256 << 20;
const MOST_ROOMS: usize = 8;

/// what goes into one pair of buffers
#[derive(Debug, PartialEq)]
struct Load {
    vertices: std::ops::Range<usize>,
    indices: std::ops::Range<usize>,
}
/// Corners and triangles in as many parts as it takes for each to fit into a buffer. Triangles come in the order of their corners, so that each
/// part has a stretch of these.
fn loads(vertices: &[Vertex], indices: &[u32], most: usize) -> Vec<Load> {
    let (corners, triangles) = (most / size_of::<Vertex>(), most / 12);
    if vertices.len() <= corners && indices.len() <= triangles * 3 {
        return if indices.is_empty() { vec![] } else { vec![Load { vertices: 0..vertices.len(), indices: 0..indices.len() }] };
    }
    let mut out = vec![];
    let (mut from, mut low, mut high) = (0, usize::MAX, 0);
    for (k, t) in indices.chunks_exact(3).enumerate() {
        let (a, b) = (*t.iter().min().unwrap() as usize, *t.iter().max().unwrap() as usize + 1);
        if k * 3 > from && (high.max(b) - low.min(a) > corners || k - from / 3 >= triangles) {
            out.push(Load { vertices: low..high, indices: from..k * 3 });
            (from, low, high) = (k * 3, usize::MAX, 0);
        }
        (low, high) = (low.min(a), high.max(b));
    }
    if from < indices.len() {
        out.push(Load { vertices: low..high, indices: from..indices.len() });
    }
    out
}

/// how large something is and where it lies
fn screen(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> (wgpu::Buffer, wgpu::BindGroup) {
    let b = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 32, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() }] });
    (b, group)
}
fn room(device: &wgpu::Device, size: usize, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size.next_multiple_of(4) as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
}

/// smaller and smaller copies of a picture behind it: each half as wide and high as the last; how many there are with it
fn halves(data: &mut Vec<u8>, mut w: usize, mut h: usize) -> u32 {
    let (mut from, mut levels) = (0, 1);
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let to = data.len();
        data.reserve(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                let at = |x: usize, y: usize| from + (y.min(h - 1) * w + x.min(w - 1)) * 4;
                let all = [at(2 * x, 2 * y), at(2 * x + 1, 2 * y), at(2 * x, 2 * y + 1), at(2 * x + 1, 2 * y + 1)];
                for c in 0..4 {
                    let sum: u32 = all.iter().map(|a| data[a + c] as u32).sum();
                    data.push(((sum + 2) / 4) as u8);
                }
            }
        }
        (w, h, from, levels) = (nw, nh, to, levels + 1);
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_much_for_one_buffer_goes_into_several() {
        let v = |n: usize| vec![Vertex { at: [0.0; 2], uv: [0.0; 2], size: [0.0; 3], color: [0.0; 4] }; n];
        // squares of four corners, as the scene makes them
        let squares = |n: u32| (0..n).flat_map(|k| [0, 1, 2, 0, 2, 3].map(|c| 4 * k + c)).collect::<Vec<u32>>();
        assert_eq!(loads(&v(0), &[], 1000), vec![]);
        assert_eq!(loads(&v(8), &squares(2), 1000), vec![Load { vertices: 0..8, indices: 0..12 }]);
        let (corners, triangles) = (v(4000), squares(1000));
        let all = loads(&corners, &triangles, 10_000);
        assert!(all.len() > 10);
        let mut next = 0;
        for l in &all {
            assert_eq!(l.indices.start, next, "every triangle once");
            next = l.indices.end;
            assert!(l.vertices.len() * size_of::<Vertex>() <= 10_000 && l.indices.len() * 4 <= 10_000 && l.indices.len() % 3 == 0);
            assert!(triangles[l.indices.clone()].iter().all(|&i| l.vertices.contains(&(i as usize))));
        }
        assert_eq!(next, triangles.len());
    }
}
