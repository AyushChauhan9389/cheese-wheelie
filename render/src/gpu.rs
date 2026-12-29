//! Small helpers over wgpu: buffers, images with mips, full-screen passes.
use wgpu::*; use wgpu::util::DeviceExt;
pub const HDR: TextureFormat = TextureFormat::Rgba16Float;

pub struct Mesh { pub vb: Buffer, pub ib: Buffer, pub count: u32, /// centre and radius of a sphere around it
    pub bounds: glam::Vec4 }
pub fn mesh<T: bytemuck::Pod>(d: &Device, verts: &[T], idx: &[u32]) -> Mesh {
    let buf = |contents: &[u8], usage| d.create_buffer_init(&util::BufferInitDescriptor { label: None, contents, usage });
    Mesh { vb: buf(bytemuck::cast_slice(verts), BufferUsages::VERTEX), ib: buf(bytemuck::cast_slice(idx), BufferUsages::INDEX), count: idx.len() as u32, bounds: bounds(verts) }
}
/// Every vertex layout starts with its position.
fn bounds<T: bytemuck::Pod>(verts: &[T]) -> glam::Vec4 {
    let at = |v: &T| glam::Vec3::from_slice(bytemuck::cast_slice::<u8, f32>(&bytemuck::bytes_of(v)[..12])); let (lo, hi) = verts.iter().map(at).fold((glam::Vec3::INFINITY, glam::Vec3::NEG_INFINITY), |(l, h), p| (l.min(p), h.max(p))); ((lo + hi) / 2.0).extend((hi - lo).length() / 2.0)
}
pub fn buffer(d: &Device, size: u64, usage: BufferUsages) -> Buffer { d.create_buffer(&BufferDescriptor { label: None, size, usage: usage | BufferUsages::COPY_DST, mapped_at_creation: false }) }
pub struct Desc { pub w: u32, pub h: u32, pub layers: u32, pub mips: u32, pub samples: u32, pub format: TextureFormat }
pub fn target(d: &Device, t: Desc) -> Texture {
    d.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: t.w.max(1), height: t.h.max(1), depth_or_array_layers: t.layers }, mip_level_count: t.mips, sample_count: t.samples, dimension: TextureDimension::D2, format: t.format, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[] })
}
pub fn view(t: &Texture) -> TextureView { t.create_view(&Default::default()) }
pub fn color(d: &Device, w: u32, h: u32, format: TextureFormat) -> TextureView { view(&target(d, Desc { w, h, layers: 1, mips: 1, samples: 1, format })) }
pub fn sampler(d: &Device, u: AddressMode, v: AddressMode, aniso: u16) -> Sampler {
    d.create_sampler(&SamplerDescriptor { address_mode_u: u, address_mode_v: v, address_mode_w: u, mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: MipmapFilterMode::Linear, anisotropy_clamp: aniso, ..Default::default() })
}
/// Uploads raw texels; `size` depth > 1 makes a volume.
pub fn upload(d: &Device, q: &Queue, size: [u32; 3], format: TextureFormat, data: &[u8]) -> TextureView {
    let volume = size[2] > 1;
    view(&d.create_texture_with_data(q, &TextureDescriptor { label: None, size: Extent3d { width: size[0], height: size[1], depth_or_array_layers: size[2] }, mip_level_count: 1, sample_count: 1, dimension: if volume { TextureDimension::D3 } else { TextureDimension::D2 }, format, usage: TextureUsages::TEXTURE_BINDING, view_formats: &[] }, Default::default(), data))
}
pub fn layout(d: &Device, vis: ShaderStages, entries: &[BindingType]) -> BindGroupLayout {
    d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &entries.iter().enumerate().map(|(i, ty)| BindGroupLayoutEntry { binding: i as u32, visibility: vis, ty: *ty, count: None }).collect::<Vec<_>>() })
}
pub fn group(d: &Device, l: &BindGroupLayout, res: &[BindingResource]) -> BindGroup { d.create_bind_group(&BindGroupDescriptor { label: None, layout: l, entries: &res.iter().enumerate().map(|(i, r)| BindGroupEntry { binding: i as u32, resource: r.clone() }).collect::<Vec<_>>() }) }
pub const TEX: BindingType = tex(TextureViewDimension::D2); pub const SAMP: BindingType = BindingType::Sampler(SamplerBindingType::Filtering);
pub const fn tex(view_dimension: TextureViewDimension) -> BindingType { BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension, multisampled: false } }
pub const fn depth_tex(multisampled: bool) -> BindingType { BindingType::Texture { sample_type: TextureSampleType::Depth, view_dimension: TextureViewDimension::D2, multisampled } }
pub const UNIFORM: BindingType = BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
pub const STORAGE: BindingType = BindingType::Buffer { ty: BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None };
pub fn pipeline_layout(d: &Device, groups: &[&BindGroupLayout]) -> PipelineLayout { d.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &groups.iter().map(|g| Some(*g)).collect::<Vec<_>>(), immediate_size: 0 }) }
pub fn attach(view: &TextureView, load: LoadOp<Color>) -> Option<RenderPassColorAttachment<'_>> { Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } }) }

/// One full-screen draw at a time, each with its own small uniform block.
pub struct Post { module: ShaderModule, base: BindGroupLayout, depth: BindGroupLayout, cube: BindGroupLayout, layouts: [PipelineLayout; 3], samp: Sampler, blank: TextureView }
#[derive(Clone, Copy)] pub enum Extra<'a> { None, Depth(&'a TextureView), Cube(&'a TextureView) }
impl Post {
    pub fn new(d: &Device, q: &Queue) -> Self {
        let frag = ShaderStages::FRAGMENT; let base = layout(d, frag, &[UNIFORM, SAMP, TEX, TEX, TEX]); let depth = layout(d, frag, &[depth_tex(true)]);
        let cube = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[BindGroupLayoutEntry { binding: 1, visibility: frag, ty: tex(TextureViewDimension::Cube), count: None }] });
        let layouts = [pipeline_layout(d, &[&base]), pipeline_layout(d, &[&base, &depth]), pipeline_layout(d, &[&base, &cube])];
        Post { module: d.create_shader_module(ShaderModuleDescriptor { label: Some("post"), source: ShaderSource::Wgsl((kernels() + include_str!("shaders/post.wgsl")).into()) }), samp: sampler(d, AddressMode::ClampToEdge, AddressMode::ClampToEdge, 1), blank: upload(d, q, [1, 1, 1], TextureFormat::Rgba8Unorm, &[0; 4]), base, depth, cube, layouts }
    }
    pub fn pipeline(&self, d: &Device, entry: &str, formats: &[TextureFormat], add: bool) -> RenderPipeline {
        let layout = if entry == "dof_coc" { 1 } else if entry.starts_with("env_") && entry != "env_face" { 2 } else { 0 }; let one = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        d.create_render_pipeline(&RenderPipelineDescriptor { label: Some(entry), layout: Some(&self.layouts[layout]), vertex: VertexState { module: &self.module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(FragmentState { module: &self.module, entry_point: Some(entry), compilation_options: Default::default(), targets: &formats.iter().map(|f| Some(ColorTargetState { format: *f, blend: add.then_some(BlendState { color: one, alpha: one }), write_mask: ColorWrites::ALL })).collect::<Vec<_>>() }), multiview_mask: None, cache: None })
    }
    /// A draw whose inputs do not change; its uniforms can be rewritten each frame.
    pub fn draw(&self, d: &Device, tex: &[&TextureView], extra: Extra, uniform: [[f32; 4]; 3]) -> Draw {
        let u = d.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&uniform), usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST }); let t = |i: usize| BindingResource::TextureView(tex.get(i).copied().unwrap_or(&self.blank));
        let g0 = group(d, &self.base, &[u.as_entire_binding(), BindingResource::Sampler(&self.samp), t(0), t(1), t(2)]);
        let g1 = match extra { Extra::None => None, Extra::Depth(v) => Some(group(d, &self.depth, &[BindingResource::TextureView(v)])), Extra::Cube(v) => Some(d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.cube, entries: &[BindGroupEntry { binding: 1, resource: BindingResource::TextureView(v) }] })) }; Draw { u, g0, g1 }
    }
}
pub struct Draw { pub u: Buffer, g0: BindGroup, g1: Option<BindGroup> }
impl Draw {
    pub fn run(&self, e: &mut CommandEncoder, p: &RenderPipeline, targets: &[&TextureView], load: LoadOp<Color>) {
        let mut r = e.begin_render_pass(&RenderPassDescriptor { color_attachments: &targets.iter().map(|t| attach(t, load)).collect::<Vec<_>>(), ..Default::default() }); r.set_pipeline(p); r.set_bind_group(0, &self.g0, &[]); if let Some(g) = &self.g1 { r.set_bind_group(1, g, &[]) } r.draw(0..3, 0..1);
    }
}
/// Blur kernels written out as WGSL. The loops are unrolled with their numbers in place, which some graphics cards run far faster than table lookups.
fn kernels() -> String {
    let gauss = |n: usize| { let s = n as f64 / 3.0; (0..n).map(move |i| (-0.5 * (i * i) as f64 / (s * s)).exp()).collect::<Vec<_>>() }; let v2 = |x: f64, y: f64| format!("vec2f({x:.8}, {y:.8})");
    let disc = |keep: bool| (0..80).filter(move |i| (i % 5 == 0) == keep).map(|i| { let (s, c) = (i as f64 * 2.39996323).sin_cos(); let r = (i as f64 / 80.0).sqrt(); (r * c, r * s) }).map(|(x, y)| v2(x, y)); let mut out = String::from("fn disc_sum(uv: vec2f, s: vec2f) -> vec3f { var c = vec3f(0.0);\n");
    for o in disc(false) { out += &format!(" c += tap(uv + s * {o}).rgb;\n") } out += " return c; }\nfn disc_max(uv: vec2f, s: vec2f, first: vec3f) -> vec3f { var c = first;\n"; for o in disc(true) { out += &format!(" c = max(c, tap(uv + s * {o}).rgb);\n") } out += " return c; }\n";
    let g = gauss(7); let sum: f64 = 1.0 + 2.0 * g[1..].iter().sum::<f64>(); out += &format!("@fragment fn dof_soften(v: V) -> @location(0) vec4f {{ var c = tap(v.uv).r * {:.8};", 1.0 / sum); for (i, w) in g.iter().enumerate().skip(1) { out += &format!(" {{ let o = u.a.xy * {i}.0; c += (tap(v.uv + o).r + tap(v.uv - o).r) * {:.8}; }}", w / sum) } out += " return vec4f(c); }\n";
    for (m, n) in [6usize, 10, 14, 18, 22].into_iter().enumerate() { let k: Vec<f64> = gauss(n).iter().map(|w| 0.39894 * w / (n as f64 / 3.0)).collect(); out += &format!("@fragment fn bloom_blur{m}(v: V) -> @location(0) vec4f {{ var c = tap(v.uv).rgb * {:.8};", k[0]);
        for i in (1..n).step_by(2) { let (a, b) = (k[i], k.get(i + 1).copied().unwrap_or(0.0)); out += &format!(" {{ let o = u.a.xy * {:.8}; c += (tap(v.uv + o).rgb + tap(v.uv - o).rgb) * {:.8}; }}", (i as f64 * a + (i + 1) as f64 * b) / (a + b), a + b) } out += " return vec4f(c, 1.0); }\n" }
    out
}

/// Uploads an image with a full mip chain, each level averaged in linear light.
pub fn image(d: &Device, q: &Queue, post: &Post, img: &image::RgbaImage, srgb: bool) -> TextureView {
    let format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm }; let (w, h) = img.dimensions(); let mips = w.max(h).ilog2() + 1;
    let t = d.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: mips, sample_count: 1, dimension: TextureDimension::D2, format, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[] });
    q.write_texture(t.as_image_copy(), img, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None }, Extent3d { width: w, height: h, depth_or_array_layers: 1 });
    let p = post.pipeline(d, "copy", &[format], false); let mut e = d.create_command_encoder(&Default::default()); let level = |m| t.create_view(&TextureViewDescriptor { base_mip_level: m, mip_level_count: Some(1), ..Default::default() });
    for m in 1..mips { post.draw(d, &[&level(m - 1)], Extra::None, [[0.0; 4]; 3]).run(&mut e, &p, &[&level(m)], LoadOp::Clear(Color::BLACK)) } q.submit([e.finish()]); view(&t)
}

/// Times the stages of a frame on the GPU. Only the benchmark turns it on.
pub struct Profiler { set: QuerySet, resolve: Buffer, read: Buffer, names: Vec<&'static str>, period: f32 }
impl Profiler {
    pub const FEATURES: Features = Features::TIMESTAMP_QUERY.union(Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
    pub fn new(d: &Device, q: &Queue) -> Self { let buf = |usage| d.create_buffer(&BufferDescriptor { label: None, size: 256, usage, mapped_at_creation: false }); Profiler { set: d.create_query_set(&QuerySetDescriptor { label: None, ty: QueryType::Timestamp, count: 32 }), resolve: buf(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC), read: buf(BufferUsages::COPY_DST | BufferUsages::MAP_READ), names: vec![], period: q.get_timestamp_period() } }
    /// Ends the previous stage; `name` labels the one that starts here.
    pub fn mark(&mut self, e: &mut CommandEncoder, name: &'static str) { if name == "start" { self.names.clear() } e.write_timestamp(&self.set, self.names.len() as u32); self.names.push(name) }
    pub fn finish(&mut self, e: &mut CommandEncoder) { let n = self.names.len() as u32; e.resolve_query_set(&self.set, 0..n, &self.resolve, 0); e.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, n as u64 * 8) }
    /// Milliseconds per stage of the frame just submitted; waits for the GPU.
    pub fn results(&self, d: &Device) -> Vec<(&'static str, f64)> { self.read.slice(..).map_async(MapMode::Read, |r| r.expect("timer buffer maps")); d.poll(PollType::Wait { submission_index: None, timeout: None }).expect("GPU finishes"); let t: Vec<u64> = { let v = self.read.slice(..).get_mapped_range().expect("timer buffer is mapped"); bytemuck::pod_collect_to_vec(&v[..]) }; self.read.unmap(); (1..self.names.len()).map(|i| (self.names[i], t[i].saturating_sub(t[i - 1]) as f64 * self.period as f64 / 1e6)).collect() }
}
