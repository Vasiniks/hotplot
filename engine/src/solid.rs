//! What stands in the box of the 3D calculator, on the graphics card: sheets, balls, rods and writing, with a buffer for the depth.
use crate::pictures::Picture;
use crate::tint::Paint;
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;
use wgpu::util::DeviceExt;

pub type V = [f32; 3];
/// red, green, blue; the last: 255 with light on it, 0 as it is
pub type Ink = [u8; 4];

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub at: V,
    pub normal: V,
    pub ink: Ink,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Ball {
    pub center: V,
    pub size: V,
    pub ink: Ink,
}
/// a cylinder or a cone, closed at both ends
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Rod {
    pub from: V,
    pub to: V,
    pub radii: [f32; 2],
    pub ink: Ink,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Page {
    pub at: V,
    pub uv: [f32; 2],
    /// with the opacity multiplied in
    pub color: [f32; 4],
}

/// what one item puts into the box
#[derive(Clone, Default, Debug)]
pub struct Body {
    pub corners: Vec<Corner>,
    pub triangles: Vec<u32>,
    pub balls: Vec<Ball>,
    pub rods: Vec<Rod>,
    /// a colour that hangs on the place, for the triangles and balls; and u and v at the corners, if it is given by them
    pub paint: Option<Arc<Paint>>,
    pub spots: Vec<V>,
}
impl Body {
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty() && self.balls.is_empty() && self.rods.is_empty()
    }
}
/// what is on a piece of paper
#[derive(Clone)]
pub enum On {
    Colour,
    Words(Arc<Picture>),
    /// uv count the small steps, the first two parts of the colour say how many of them make a large one, the third how strong a line is at the most
    Grid,
}
/// a piece of paper in the box: four corners each, and what is on it
#[derive(Clone)]
pub struct Paper {
    pub pages: Vec<Page>,
    pub on: On,
}
impl Paper {
    fn words(&self) -> Option<&Arc<Picture>> {
        match &self.on { On::Words(p) => Some(p), _ => None }
    }
}

/// from where the box is looked at; see solid.wgsl
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable, Default)]
pub struct Eye {
    pub right: [f32; 4],
    pub up: [f32; 4],
    pub near: [f32; 4],
    pub range: [f32; 4],
    pub low: [f32; 4],
    pub wide: [f32; 4],
    pub odd: [f32; 4],
}

/// a picture of the box
#[derive(Clone, Default)]
pub struct Solid {
    /// each with a number that no other has: what is on the card already isn't brought there again
    pub bodies: Vec<(u64, Arc<Body>)>,
    pub papers: Vec<Paper>,
    pub eye: Eye,
}
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

struct Shape {
    corners: wgpu::Buffer,
    triangles: wgpu::Buffer,
    many: u32,
}
struct OnCard {
    sheet: Option<Shape>,
    spots: Option<wgpu::Buffer>,
    // small ones, and those whose corners would be seen
    balls: [Vec<(wgpu::Buffer, u32)>; 2],
    rods: Vec<(wgpu::Buffer, u32)>,
    paint: Option<(Arc<Tinted>, wgpu::BindGroup)>,
}
/// the program for a colour that hangs on the place: for sheets and for balls
struct Tinted {
    sheet: wgpu::RenderPipeline,
    ball: wgpu::RenderPipeline,
}
/// a ball that is larger than this (in halves of the box) is made of more triangles
const LARGE: f32 = 0.1;
/// as many as one buffer may hold
fn portions<T: Pod>(device: &wgpu::Device, all: &[T]) -> Vec<(wgpu::Buffer, u32)> {
    let most = (device.limits().max_buffer_size.min(1 << 28) as usize / size_of::<T>()).max(1);
    all.chunks(most).map(|l| (buffer(device, bytemuck::cast_slice(l), wgpu::BufferUsages::VERTEX), l.len() as u32)).collect()
}

pub struct Solids {
    sheet: wgpu::RenderPipeline,
    ball: wgpu::RenderPipeline,
    rod: wgpu::RenderPipeline,
    /// a colour, words, the grid
    page: [wgpu::RenderPipeline; 3],
    laid: wgpu::RenderPipeline,
    unit_balls: [Shape; 2],
    first: wgpu::BindGroupLayout,
    numbers: wgpu::BindGroupLayout,
    tinted: std::collections::HashMap<String, Option<Arc<Tinted>>>,
    unit_rod: Shape,
    eye: (wgpu::Buffer, wgpu::BindGroup),
    pictures: wgpu::BindGroupLayout,
    how: wgpu::Sampler,
    format: wgpu::TextureFormat,
    samples: u32,
    bodies: std::collections::HashMap<u64, OnCard>,
    written: Vec<(Arc<Picture>, wgpu::BindGroup)>,
    /// the picture itself, smooth and before that, for a size
    canvas: Option<([u32; 2], wgpu::TextureView, wgpu::TextureView, wgpu::BindGroup, wgpu::TextureView)>,
    white: wgpu::BindGroup,
}

fn buffer(device: &wgpu::Device, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents, usage })
}
fn shape<T: Pod>(device: &wgpu::Device, corners: &[T], triangles: &[u32]) -> Shape {
    Shape { corners: buffer(device, bytemuck::cast_slice(corners), wgpu::BufferUsages::VERTEX), triangles: buffer(device, bytemuck::cast_slice(triangles), wgpu::BufferUsages::INDEX), many: triangles.len() as u32 }
}

/// so many parts round a ball or a rod
const ROUND: u32 = 32;

fn unit_ball(round: u32) -> (Vec<V>, Vec<u32>) {
    let (mut p, mut t) = (vec![], vec![]);
    let rings = round / 2;
    for j in 0..=rings {
        let (s, c) = (std::f32::consts::PI * j as f32 / rings as f32).sin_cos();
        for i in 0..=round {
            let (a, b) = (std::f32::consts::TAU * i as f32 / round as f32).sin_cos();
            p.push([s * b, s * a, c]);
            if i < round && j < rings {
                let k = j * (round + 1) + i;
                t.extend([k, k + round + 1, k + 1, k + 1, k + round + 1, k + round + 2]);
            }
        }
    }
    (p, t)
}
fn unit_rod() -> (Vec<[f32; 4]>, Vec<u32>) {
    let (mut p, mut t) = (vec![], vec![]);
    for i in 0..=ROUND {
        let (s, c) = (std::f32::consts::TAU * i as f32 / ROUND as f32).sin_cos();
        p.extend([[c, s, 0.0, 0.0], [c, s, 1.0, 0.0], [c, s, 0.0, -1.0], [c, s, 1.0, 1.0]]);
        let k = i * 4;
        if i < ROUND {
            t.extend([k, k + 1, k + 4, k + 4, k + 1, k + 5]);
        }
        if i > 1 && i < ROUND {
            t.extend([2, k - 2, k + 2, 3, k - 1, k + 3]);
        }
    }
    (p, t)
}

const CORNER: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4];
const SPOT: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![3 => Float32x3];
const UNIT: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];
const BALL: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![1 => Float32x3, 2 => Float32x3, 3 => Unorm8x4];
fn layout<T>(attributes: &[wgpu::VertexAttribute], each: bool) -> Option<wgpu::VertexBufferLayout<'_>> {
    Some(wgpu::VertexBufferLayout { array_stride: size_of::<T>() as u64, step_mode: if each { wgpu::VertexStepMode::Instance } else { wgpu::VertexStepMode::Vertex }, attributes })
}
#[allow(clippy::too_many_arguments)]
fn pipeline(device: &wgpu::Device, m: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, names: [&str; 2], buffers: &[Option<wgpu::VertexBufferLayout>], blend: Option<wgpu::BlendState>, depth: Option<bool>, format: wgpu::TextureFormat, samples: u32) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(layout),
        vertex: wgpu::VertexState { module: m, entry_point: Some(names[0]), compilation_options: Default::default(), buffers },
        fragment: Some(wgpu::FragmentState { module: m, entry_point: Some(names[1]), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })] }),
        primitive: Default::default(),
        depth_stencil: depth.map(|write| wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(wgpu::CompareFunction::LessEqual), stencil: Default::default(), bias: Default::default() }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        multiview_mask: None,
        cache: None,
    })
}

impl Solids {
    /// the program for a colour; None: the card doesn't take it
    fn tinted(&mut self, device: &wgpu::Device, p: &Paint) -> Option<Arc<Tinted>> {
        let key = format!("{}{}", p.own, p.text);
        if let Some(t) = self.tinted.get(&key) {
            return t.clone();
        }
        let formula = include_str!("formula.wgsl").split("fn state(").next().unwrap();
        let text = format!("{}\n{formula}\n{}\n{}", include_str!("solid.wgsl"), include_str!("tint.wgsl"), p.text);
        #[cfg(not(target_arch = "wasm32"))]
        let guard = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(text.into()) });
        let place = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&self.first), Some(&self.numbers)], immediate_size: 0 });
        let own = [layout::<Corner>(&CORNER, false), layout::<V>(&SPOT, false)];
        let new = Tinted {
            sheet: pipeline(device, &m, &place, [if p.own { "named" } else { "sheet" }, "tinted"], if p.own { &own } else { &own[..1] }, None, Some(true), self.format, self.samples),
            ball: pipeline(device, &m, &place, ["ball", "tinted"], &[layout::<V>(&UNIT, false), layout::<Ball>(&BALL, true)], None, Some(true), self.format, self.samples),
        };
        #[cfg(not(target_arch = "wasm32"))]
        let fine = match pollster::block_on(guard.pop()) {
            Some(e) => { if cfg!(debug_assertions) || std::env::var_os("HOTPLOT_CARD").is_some() { crate::tell(&format!("a colour the card doesn't take: {e}")) } false }
            None => true,
        };
        #[cfg(target_arch = "wasm32")]
        let fine = true;
        let new = fine.then(|| Arc::new(new));
        self.tinted.insert(key, new.clone());
        new
    }
    fn painted(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &Paint) -> Option<(Arc<Tinted>, wgpu::BindGroup)> {
        let t = self.tinted(device, p)?;
        let high = p.numbers.len().div_ceil(1024).max(1);
        if high > device.limits().max_texture_dimension_2d as usize { return None }
        let mut all = p.numbers.clone();
        all.resize(high * 1024, 0.0);
        let texture = device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
            label: None, size: wgpu::Extent3d { width: 1024, height: high as u32, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None,
        }, wgpu::util::TextureDataOrder::LayerMajor, bytemuck::cast_slice(&all));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.numbers, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())) }] });
        Some((t, group))
    }
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, samples: u32) -> Solids {
        let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(include_str!("solid.wgsl").into()) });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let first = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None })],
        });
        let pictures = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(1, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let numbers = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[entry(0, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false })],
        });
        let plain = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&first)], immediate_size: 0 });
        let painted = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&first), Some(&pictures)], immediate_size: 0 });
        let vertex = wgpu::VertexStepMode::Vertex;
        let each = wgpu::VertexStepMode::Instance;
        let make = |layout: &wgpu::PipelineLayout, names: [&str; 2], buffers: &[Option<wgpu::VertexBufferLayout>], blend: Option<wgpu::BlendState>, depth: Option<bool>| pipeline(device, &m, layout, names, buffers, blend, depth, format, samples);
        let sheet = make(&plain, ["sheet", "pixel"], &[Some(wgpu::VertexBufferLayout { array_stride: size_of::<Corner>() as u64, step_mode: vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4] })], None, Some(true));
        let ball = make(&plain, ["ball", "pixel"], &[
            Some(wgpu::VertexBufferLayout { array_stride: 12, step_mode: vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3] }),
            Some(wgpu::VertexBufferLayout { array_stride: size_of::<Ball>() as u64, step_mode: each, attributes: &wgpu::vertex_attr_array![1 => Float32x3, 2 => Float32x3, 3 => Unorm8x4] }),
        ], None, Some(true));
        let rod = make(&plain, ["rod", "pixel"], &[
            Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x4] }),
            Some(wgpu::VertexBufferLayout { array_stride: size_of::<Rod>() as u64, step_mode: each, attributes: &wgpu::vertex_attr_array![1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Unorm8x4] }),
        ], None, Some(true));
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let page = ["painted", "inked", "ruled"].map(|how| make(&painted, ["page", how], &[Some(wgpu::VertexBufferLayout { array_stride: size_of::<Page>() as u64, step_mode: vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x4] })], over, Some(false)));
        let laid = make(&painted, ["whole", "laid"], &[], over, None);
        let b = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size_of::<Eye>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &first, entries: &[wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() }] });
        let how = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        let round = |n: u32| { let (p, t) = unit_ball(n); shape(device, &p, &t) };
        let (q, u) = unit_rod();
        let white = crate::gpu::Gpu::texture(device, queue, &pictures, &how, &Picture { width: 1, height: 1, pixels: vec![255; 4] }, false);
        Solids { sheet, ball, rod, page, laid, unit_balls: [round(ROUND), round(4 * ROUND)], first, numbers, tinted: Default::default(), unit_rod: shape(device, &q, &u), eye: (b, group), pictures, how, format, samples, bodies: Default::default(), written: vec![], canvas: None, white }
    }

    /// Draw the box into a picture of its own.
    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, e: &mut wgpu::CommandEncoder, s: &Solid, inverted: bool, [width, height]: [u32; 2]) {
        let mut eye = s.eye;
        if inverted { eye.range[3] = -eye.range[3].abs() }
        queue.write_buffer(&self.eye.0, 0, bytemuck::bytes_of(&eye));
        self.bodies.retain(|id, _| s.bodies.iter().any(|b| b.0 == *id));
        for (id, b) in &s.bodies {
            if self.bodies.contains_key(id) { continue }
            let paint = b.paint.as_ref().and_then(|p| self.painted(device, queue, p));
            let (large, small): (Vec<Ball>, Vec<Ball>) = b.balls.iter().partition(|b| b.size.iter().any(|s| *s > LARGE));
            self.bodies.insert(*id, OnCard {
                sheet: (!b.triangles.is_empty()).then(|| shape(device, &b.corners, &b.triangles)),
                spots: (!b.spots.is_empty()).then(|| buffer(device, bytemuck::cast_slice(&b.spots), wgpu::BufferUsages::VERTEX)),
                balls: [portions(device, &small), portions(device, &large)],
                rods: portions(device, &b.rods),
                paint,
            });
        }
        // programs nobody needs any more
        if self.tinted.len() > 300 { self.tinted.retain(|_, t| t.as_ref().is_some_and(|t| Arc::strong_count(t) > 1)) }
        self.written.retain(|w| s.papers.iter().any(|p| p.words().is_some_and(|q| Arc::ptr_eq(q, &w.0))));
        for p in s.papers.iter().filter_map(Paper::words) {
            if !self.written.iter().any(|w| Arc::ptr_eq(&w.0, p)) {
                self.written.push((p.clone(), crate::gpu::Gpu::texture(device, queue, &self.pictures, &self.how, p, true)));
            }
        }
        if self.canvas.as_ref().is_none_or(|c| c.0 != [width, height]) {
            let new = |samples: u32, format, more| device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | more,
                view_formats: &[],
                texture_binding_view_dimension: None,
            }).create_view(&Default::default());
            let flat = new(1, self.format, wgpu::TextureUsages::TEXTURE_BINDING);
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.pictures, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&flat) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.how) }] });
            self.canvas = Some(([width, height], new(self.samples, self.format, wgpu::TextureUsages::empty()), new(self.samples, DEPTH, wgpu::TextureUsages::empty()), group, flat));
        }
        let pages: Vec<Page> = s.papers.iter().flat_map(|p| p.pages.iter().copied()).collect();
        let corners = (!pages.is_empty()).then(|| buffer(device, bytemuck::cast_slice(&pages), wgpu::BufferUsages::VERTEX));
        let (_, smooth, depth, _, flat) = self.canvas.as_ref().unwrap();
        let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: smooth, depth_slice: None, resolve_target: Some(flat), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard } })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.eye.1, &[]);
        let all = || s.bodies.iter().filter_map(|b| self.bodies.get(&b.0));
        for b in all() {
            let Some(m) = &b.sheet else { continue };
            pass.set_pipeline(b.paint.as_ref().map_or(&self.sheet, |p| &p.0.sheet));
            if let Some(p) = &b.paint { pass.set_bind_group(1, &p.1, &[]) }
            pass.set_vertex_buffer(0, m.corners.slice(..));
            if let (Some(l), Some(_)) = (&b.spots, &b.paint) { pass.set_vertex_buffer(1, l.slice(..)) }
            pass.set_index_buffer(m.triangles.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..m.many, 0, 0..1);
        }
        for (k, unit) in self.unit_balls.iter().enumerate() {
            pass.set_vertex_buffer(0, unit.corners.slice(..));
            pass.set_index_buffer(unit.triangles.slice(..), wgpu::IndexFormat::Uint32);
            for b in all().filter(|b| !b.balls[k].is_empty()) {
                pass.set_pipeline(b.paint.as_ref().map_or(&self.ball, |p| &p.0.ball));
                if let Some(p) = &b.paint { pass.set_bind_group(1, &p.1, &[]) }
                for (l, many) in &b.balls[k] {
                    pass.set_vertex_buffer(1, l.slice(..));
                    pass.draw_indexed(0..unit.many, 0, 0..*many);
                }
            }
        }
        pass.set_pipeline(&self.rod);
        pass.set_vertex_buffer(0, self.unit_rod.corners.slice(..));
        pass.set_index_buffer(self.unit_rod.triangles.slice(..), wgpu::IndexFormat::Uint32);
        for (l, many) in all().flat_map(|b| &b.rods) {
            pass.set_vertex_buffer(1, l.slice(..));
            pass.draw_indexed(0..self.unit_rod.many, 0, 0..*many);
        }
        if let Some(b) = &corners {
            pass.set_vertex_buffer(0, b.slice(..));
            let mut from = 0;
            for p in &s.papers {
                let group = p.words().and_then(|p| self.written.iter().find(|w| Arc::ptr_eq(&w.0, p))).map_or(&self.white, |w| &w.1);
                pass.set_pipeline(&self.page[match p.on { On::Colour => 0, On::Words(_) => 1, On::Grid => 2 }]);
                pass.set_bind_group(1, group, &[]);
                pass.draw(from..from + p.pages.len() as u32, 0..1);
                from += p.pages.len() as u32;
            }
        }
    }
    /// ... and lay that on the graph
    pub fn lay(&self, pass: &mut wgpu::RenderPass) {
        let Some(c) = &self.canvas else { return };
        pass.set_pipeline(&self.laid);
        pass.set_bind_group(0, &self.eye.1, &[]);
        pass.set_bind_group(1, &c.3, &[]);
        pass.draw(0..3, 0..1);
    }
}
