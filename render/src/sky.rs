//! Sky data built at start-up: the cloud volume, its detail noise, the reflection environment and the specular lookup table.
use crate::gpu::*; use half::f16; use wgpu::*;
pub fn halves(v: &[f32]) -> Vec<u8> { v.iter().flat_map(|v| f16::from_f32(*v).to_le_bytes()).collect() }
/// 512 x 16 x 512: signed distance to the cloud surface, and how much sun gets there.
pub fn volume(d: &Device, q: &Queue, sdf: &image::RgbaImage, sun: &image::RgbaImage) -> TextureView {
    let (n, ny, cols) = (512u32, 16u32, 4u32); let (a, b, w) = (sdf.as_raw(), sun.as_raw(), n * cols); let mut v = vec![0u8; (n * n * ny * 2) as usize];
    for y in 0..ny { let (cx, cy) = ((y % cols) * n, y / cols * n); for z in 0..n { for x in 0..n { let s = (((cy + z) * w + cx + x) * 4) as usize; let o = ((x + n * (y + ny * z)) * 2) as usize; v[o] = a[s]; v[o + 1] = b[s] } } } upload(d, q, [n, ny, n], TextureFormat::Rg8Unorm, &v)
}
/// Tileable cell noise, two octaves.
pub fn detail(d: &Device, q: &Queue) -> TextureView {
    const N: i32 = 32; let cells = |k: i32, seed: i64| { let mut s = seed; let mut r = || { s = s * 16807 % 2147483647; s as f64 / 2147483647.0 }; (0..k * k * k).map(|_| [r(), r(), r()]).collect::<Vec<_>>() }; let oct = [(4, cells(4, 11), 0.62), (8, cells(8, 77), 0.38)]; let mut v = vec![0u8; (N * N * N) as usize];
    for z in 0..N { for y in 0..N { for x in 0..N { let mut sum = 0.0; for (k, p, w) in &oct { let at = [x, y, z].map(|c| c as f64 / N as f64 * *k as f64); let i = at.map(|c| c as i32); let mut m = 9.0f64;
        for c in -1..2 { for b in -1..2 { for a in -1..2 { let o = [a, b, c]; let g: [i32; 3] = std::array::from_fn(|j| (i[j] + o[j] + k) % k); let r = p[(g[0] + k * (g[1] + k * g[2])) as usize]; m = m.min((0..3).map(|j| ((i[j] + o[j]) as f64 + r[j] - at[j]).powi(2)).sum()) } } } sum += w * (1.0 - m.sqrt()).max(0.0) } v[(x + N * (y + N * z)) as usize] = (sum * 255.0) as u8 } } } upload(d, q, [32, 32, 32], TextureFormat::R8Unorm, &v)
}
/// The sky with the sunlit cloud sea under it, as a 1024 x 512 map; row 0 is straight down.
fn surroundings(sky: &image::RgbaImage) -> Vec<f32> {
    const W: usize = 1024; const H: usize = 512; let s = image::imageops::resize(sky, W as u32, 512, image::imageops::FilterType::CatmullRom); let mut env = vec![0f32; W * H * 4];
    for y in 0..H { let el = 90.0 - (y as f64 + 0.5) / H as f64 * 180.0; for x in 0..W {
        let mut c: [f64; 3] = if el > 0.0 { let t = ((el + 3.0) / 93.0).powf(1.0 / 1.7); let p = s.get_pixel(x as u32, (((1.0 - t) * 512.0) as u32).min(511)); let hz = (-el / 3.2).exp() * 0.62; let far = [0.7, 0.8, 0.9]; std::array::from_fn(|i| (p[i] as f64 / 255.0).powf(2.2) * 1.6 * (1.0 - hz) + far[i] * hz) }
            else { let k = (-el / 40.0).min(1.0); let a = x as f64 / W as f64 * 6.2832; let w = 0.5 + 0.5 * (a * 9.0 + (el * 0.3).sin() * 2.0).sin() * (el * 0.35 + a * 3.0).sin(); let l = 0.62 + 0.18 * w; [0.70 * (1.0 - k) + l * k, 0.775 * (1.0 - k) + (l + 0.035) * k, 0.87 * (1.0 - k) + (l + 0.09) * k] };
        let m = (c[0] + c[1] + c[2]) / 3.0; for v in &mut c { *v += (m - *v) * 0.42 } let o = ((H - 1 - y) * W + x) * 4; for i in 0..3 { env[o + i] = c[i] as f32 } env[o + 3] = 1.0; // skylight a little less blue than the sky itself
    } } env
}
/// Cube map whose mips hold the surroundings blurred for rougher and rougher surfaces; the last serves as diffuse light.
pub fn environment(d: &Device, q: &Queue, post: &Post, sky: &image::RgbaImage) -> TextureView {
    let map = upload(d, q, [1024, 512, 1], HDR, &halves(&surroundings(sky))); let cube = |mips| target(d, Desc { w: 256, h: 256, layers: 6, mips, samples: 1, format: HDR }); let (src, out) = (cube(9), cube(6));
    let face = |t: &Texture, m, f| t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2), base_mip_level: m, mip_level_count: Some(1), base_array_layer: f, array_layer_count: Some(1), ..Default::default() });
    let whole = |t: &Texture, m: u32, n: u32| t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), base_mip_level: m, mip_level_count: Some(n), ..Default::default() });
    let [first, mip, ggx, rough] = ["env_face", "env_mip", "env_ggx", "env_rough"].map(|e| post.pipeline(d, e, &[HDR], false)); let mut e = d.create_command_encoder(&Default::default()); let clear = LoadOp::Clear(Color::BLACK); let sz = |m: u32| [(256 >> m) as f32, 0.0, 0.0, 0.0];
    for f in 0..6 { post.draw(d, &[&map], Extra::None, [sz(0), [f as f32, 0.0, 0.0, 0.0], [0.0; 4]]).run(&mut e, &first, &[&face(&src, 0, f)], clear) }
    for m in 1..9 { for f in 0..6 { post.draw(d, &[], Extra::Cube(&whole(&src, m - 1, 1)), [sz(m), [f as f32, 0.0, 0.0, 0.0], [0.0; 4]]).run(&mut e, &mip, &[&face(&src, m, f)], clear) } }
    let all = whole(&src, 0, 9);
    for m in 0..6u32 { let r = 1.0 - (1.0 - m as f32 / 5.0).sqrt(); let (p, k) = if m > 2 { (&rough, 4.0) } else { (&ggx, if r > 0.0 { 8.0 + 0.5 * (6.0 / (256.0 * r.powi(4))).log2() + 0.5 } else { 0.0 }) }; for f in 0..6 { post.draw(d, &[], Extra::Cube(&all), [sz(m), [f as f32, r, k, 0.0], [0.0; 4]]).run(&mut e, p, &[&face(&out, m, f)], clear) } }
    q.submit([e.finish()]); whole(&out, 0, 6)
}
/// Share of light a rough surface reflects: x = roughness, y = facing ratio, for the split-sum approximation.
pub fn dfg() -> Vec<f32> {
    const N: usize = 16; const S: u32 = 4096; let mut out = vec![];
    for y in 0..N { for x in 0..N { let (r, nv) = ((x as f64 + 0.5) / N as f64, (y as f64 + 0.5) / N as f64); let a = r * r; let a2 = a * a; let v = [(1.0 - nv * nv).sqrt(), nv]; let (mut sa, mut sb) = (0.0, 0.0);
        for i in 0..S { let (u, w) = (i as f64 / S as f64, i.reverse_bits() as f64 / 4294967296.0); let c2 = (1.0 - w) / (1.0 + (a2 - 1.0) * w); let (nh, st) = (c2.sqrt(), (1.0 - c2).max(0.0).sqrt()); let vh = (v[0] * st * (u * std::f64::consts::TAU).cos() + v[1] * nh).max(0.0); let nl = 2.0 * vh * nh - nv;
            if nl > 0.0 { let vis = 0.5 / (nl * (nv * nv * (1.0 - a2) + a2).sqrt() + nv * (nl * nl * (1.0 - a2) + a2).sqrt()); let k = vis * 4.0 * nl * vh / nh; let f = (1.0 - vh).powi(5); sa += (1.0 - f) * k; sb += f * k } }
        out.extend([(sa / S as f64) as f32, (sb / S as f64) as f32]) } } out
}
#[test] fn dfg_is_sane() { let v = dfg(); println!("{:?}", &v[..12]); for t in v.chunks(2) { assert!(t[0] >= 0.0 && t[1] >= 0.0 && t[0] + t[1] <= 1.02) } }
