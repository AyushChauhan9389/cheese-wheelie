//! Draws the moments saved by tools/shots.mjs: cargo run --example shots -- <state dir> <out dir> [high|medium|low] [width height]
use cheese_render::*; use std::path::Path;
mod common;
fn main() {
    let a: Vec<String> = std::env::args().collect(); let tier = match a.get(3).map(String::as_str) { Some("medium") => Tier::Medium, Some("low") => Tier::Low, _ => Tier::High };
    let inst = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle()); let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).unwrap(); println!("{:?}", ad.get_info().name);
    let (d, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { required_limits: ad.limits(), ..Default::default() })).unwrap(); let t0 = std::time::Instant::now(); let fmt = wgpu::TextureFormat::Rgba8Unorm; let mut r = Renderer::new(&d, &q, Path::new("../assets"), tier, fmt, cheese_core::level::CLASSIC.clone(), &|_| ()); println!("ready in {:?}", t0.elapsed()); let num = |i: usize, d: f32| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d); let (w, h) = (num(4, 1280.0) as u32, num(5, 720.0) as u32); std::fs::create_dir_all(&a[2]).unwrap();
    let tex = d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: fmt, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] }); let view = tex.create_view(&Default::default());
    let buf = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: (w * h * 4) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }); let wait = || d.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    for f in std::fs::read_dir(&a[1]).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json")) {
        let fr = common::load(&f.path());
        let mut e = d.create_command_encoder(&Default::default()); r.render(&d, &q, &mut e, &view, (w, h), &fr, false); e.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }); q.submit([e.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap()); wait(); let px = buf.slice(..).get_mapped_range().unwrap().to_vec(); buf.unmap(); let out = Path::new(&a[2]).join(f.path().with_extension("png").file_name().unwrap()); image::RgbaImage::from_raw(w, h, px).unwrap().save(out).unwrap();
    }
    println!("done in {:?}", t0.elapsed());
}
