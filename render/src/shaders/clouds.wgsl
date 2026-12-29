@group(1) @binding(0) var volume: texture_3d<f32>;   // r signed distance, g sun transmittance
@group(1) @binding(1) var detail: texture_3d<f32>;
@group(1) @binding(2) var vol_samp: sampler;         // repeats sideways, clamps vertically
@group(1) @binding(3) var det_samp: sampler;
override STEPS: i32 = 48; override GROW: f32 = 0.016;
const ORIGIN = vec3f(-369.0, -30.0, -433.0); const Y0 = -30.0; const H = 24.0; const P = 768.0; const SD_MIN = -6.0; const SD_RANGE = 24.0;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(f32(i32(i & 1u) * 4 - 1), f32(i32(i & 2u) * 2 - 1), 0.0, 1.0); }

fn march(ro: vec3f, rd: vec3f, jit: f32) -> vec3f {
    var col = vec3f(0.0); var tr = 1.0; let dn = min(rd.y, -0.0008); var t = max((Y0 + H - ro.y) / dn, 0.0); let t_end = min((Y0 + 1.0 - ro.y) / dn, 1500.0);
    let cs = max(dot(rd, SUN), 0.0); let phase = 0.72 + pow(cs, 6.0) * 0.75 + pow(cs, 1.5) * 0.12; let haze = haze_at(rd); t += jit * (t * 0.012 + 0.35); let size = vec3f(P, H, P);
    for (var i = 0; i < STEPS; i++) {
        if (t > t_end || tr < 0.02) { break; }
        let p = ro + rd * t + g.wind.xyz; let uvw = (p - ORIGIN) / size; let s = textureSampleLevel(volume, vol_samp, uvw, 0.0); let lod = sstep(260.0, 30.0, t);
        let sd = s.r * SD_RANGE + SD_MIN; let st = max(sd * 0.8, t * GROW + 0.42);
        if (sd < 2.6) {
            let e = textureSampleLevel(detail, det_samp, p / vec3f(15.0, 11.0, 15.0), 0.0).r * 0.6 + textureSampleLevel(detail, det_samp, p / 4.3, 0.0).r * 0.4;
            let rho = sstep(0.9, -2.0, sd - (e - 0.32) * (lod * 5.2 + 0.6)) * 0.75; let a = 1.0 - exp(-rho * st); let hgt = saturate((p.y - (Y0 + 4.0)) / (H - 8.0));
            let toward = textureSampleLevel(volume, vol_samp, uvw + SUN * 3.0 / size, 0.0).r * SD_RANGE + SD_MIN; let rel = clamp((toward - sd) / 3.0 * 0.62 + 0.42, 0.06, 1.15);
            let light = pow(s.g, 0.7) * rel * phase * vec3f(1.02, 0.965, 0.89) * 1.2; let amb = mix(vec3f(0.08, 0.13, 0.215), vec3f(0.215, 0.28, 0.375), hgt * 0.75 + e * 0.25);
            col += mix(light + amb, haze, 1.0 - exp(t / -520.0)) * a * tr; tr *= 1.0 - a;
        }
        t += st;
    }
    let deep = select(vec3f(0.46, 0.53, 0.63), vec3f(0.17, 0.24, 0.35), t > t_end); // out of steps: assume average cloud, not a hole
    col += mix(deep, haze, 1.0 - exp(t / -520.0)) * tr;
    return mix(haze, col, sstep(-0.0008, -0.012, rd.y));
}
@fragment fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    let ndc = frag.xy / g.cloud_r.w * vec2f(1.0, g.cloud_r.w / g.cloud_u.w) * 2.0 - 1.0; // w of cloud_r/u: target size
    let rd = normalize(g.cloud_f.xyz + g.cloud_r.xyz * ndc.x - g.cloud_u.xyz * ndc.y); let ign = fract(fract(dot(floor(frag.xy), vec2f(0.06711056, 0.00583715))) * 52.9829189);
    var c = haze_at(rd); if (rd.y < 0.0) { c = march(g.cam.xyz, rd, ign); } return vec4f(c * tone(saturate(dot(c, vec3f(0.2126, 0.7152, 0.0722)) * 2.2 - 0.4)), 1.0); // shaded folds take the colour from overhead
}
