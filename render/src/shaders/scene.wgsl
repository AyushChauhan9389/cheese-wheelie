@group(0) @binding(3) var shadow_map: texture_depth_2d;
@group(0) @binding(4) var shadow_samp: sampler_comparison;
@group(0) @binding(5) var env: texture_cube<f32>;
@group(0) @binding(6) var linear: sampler;
@group(0) @binding(7) var dfg_lut: texture_2d<f32>;
@group(0) @binding(8) var clouds: texture_2d<f32>;
@group(0) @binding(9) var sky: texture_2d<f32>;
@group(0) @binding(10) var sky_samp: sampler;
@group(1) @binding(0) var ta: texture_2d<f32>;
@group(1) @binding(1) var tb: texture_2d<f32>;
@group(1) @binding(2) var tc: texture_2d<f32>;
@group(1) @binding(3) var samp: sampler;
const ENV_INTENSITY = 0.62; const ENV_MAX_LOD = 5.0; const NORMAL_BIAS = 0.006; const SHADOW_BIAS = -0.00015;

// ---------------------------------------------------------------- vertices
struct V { @builtin(position) clip: vec4f, @location(0) world: vec3f, @location(1) view: vec3f, @location(2) n: vec3f, @location(3) uv: vec2f, @location(4) tint: vec4f, @location(5) aux: vec2f, @location(6) local: vec3f, @location(7) extra: vec4f }
struct In { @location(0) pos: vec3f, @location(1) nor: vec3f, @location(2) uv: vec2f, @location(3) tint: vec4f, @location(4) aux: vec2f, @builtin(instance_index) id: u32 }
fn project(pos: vec3f, nor: vec3f, id: u32) -> V {
    let o = objects[id]; var v: V; let w = o.model * vec4f(pos, 1.0); v.world = w.xyz; v.clip = g.view_proj * w; v.view = (g.view * w).xyz; v.n = normalize((g.view * vec4f(o.normal * nor, 0.0)).xyz); v.local = pos; v.extra = o.extra; return v;
}
fn shadowed(pos: vec3f, id: u32) -> vec4f { return g.light_vp * objects[id].model * vec4f(pos, 1.0); }
@vertex fn vs(i: In) -> V { var v = project(i.pos, i.nor, i.id); v.uv = i.uv; v.tint = i.tint; v.aux = i.aux; return v; }
@vertex fn vs_shadow(i: In) -> @builtin(position) vec4f { return shadowed(i.pos, i.id); }
fn flap(p: vec3f, a: vec2f) -> vec3f { let ph = g.cam.w * 3.4 + a.y; let amp = a.x * (a.x * 0.5 + 0.5); let wz = (sin(ph - a.x * 3.2) * 0.085 + sin(ph * 1.7 + 1.0) * 0.03 + 0.05) * amp; return p + vec3f(sin(ph * 0.63) * 0.03 * amp, abs(wz) * 0.35, wz); }
@vertex fn vs_flag(i: In) -> V { var v = project(flap(i.pos, i.aux), i.nor, i.id); v.uv = i.uv; v.tint = i.tint; v.aux = i.aux; return v; }
@vertex fn vs_flag_shadow(i: In) -> @builtin(position) vec4f { return shadowed(flap(i.pos, i.aux), i.id); }
@vertex fn vs_flame(i: In) -> V { var v = project(i.pos + vec3f(sin(g.cam.w * 9.0) * 0.006 * i.pos.y * 12.0, 0.0, 0.0), i.nor, i.id); v.uv = i.uv; v.tint = i.tint; v.aux = i.aux; return v; }
@vertex fn vs_sky(@builtin(vertex_index) i: u32) -> V { var v: V; let p = vec2f(f32(i32(i & 1u) * 4 - 1), f32(i32(i & 2u) * 2 - 1)); v.clip = vec4f(p, 1.0, 1.0); v.world = (g.cam_world * vec4f(p.x / g.screen.z, p.y / g.screen.w, -1.0, 0.0)).xyz; return v; }

struct SkinIn { @location(0) pos: vec3f, @location(1) nor: vec3f, @location(2) uv: vec2f, @location(3) len_ao: vec2f, @location(4) joints: vec4u, @location(5) weights: vec4f, @builtin(instance_index) id: u32 }
fn blend(j: vec4u, w: vec4f) -> mat4x4f { return bones[j.x] * w.x + bones[j.y] * w.y + bones[j.z] * w.z + bones[j.w] * w.w; }
fn mat3(m: mat4x4f) -> mat3x3f { return mat3x3f(m[0].xyz, m[1].xyz, m[2].xyz); }
fn breathe(p: vec3f) -> f32 { return g.life.x * sstep(0.30, 0.05, p.z) * sstep(-0.2, -0.02, p.z) * sstep(0.06, 0.14, p.y); }
fn skinned(i: SkinIn, cut: f32) -> array<vec3f, 2> { let m = blend(i.joints, i.weights); let n = mat3(m) * i.nor; let u = normalize(n); return array(((m * vec4f(i.pos, 1.0)).xyz + u * breathe(i.pos) - u * i.len_ao.x * cut), n); } // hide lies below the coat
@vertex fn vs_skin(i: SkinIn) -> V { let s = skinned(i, 0.17); var v = project(s[0], s[1], i.id); v.uv = i.uv; v.aux = i.len_ao; return v; }
@vertex fn vs_skin_shadow(i: SkinIn) -> @builtin(position) vec4f { return shadowed(skinned(i, 0.17)[0], i.id); }
@vertex fn vs_eye(i: SkinIn) -> V { let m = blend(i.joints, i.weights); var v = project((m * vec4f(i.pos + i.nor * max(-g.life.y, 0.0) * 0.006, 1.0)).xyz, mat3(m) * i.nor, i.id); v.aux = i.len_ao; return v; } // a blink below 0 is a wide eye

struct FurV { @builtin(position) clip: vec4f, @location(0) view: vec3f, @location(1) world: vec3f, @location(2) lit_at: vec3f, @location(3) col: vec3f, @location(4) occ: vec3f, @location(5) t: vec3f, @location(6) n: vec3f }
fn pixel(d: f32) -> f32 { return d * 2.0 / (g.screen.w * g.screen.y); } // size of one pixel at distance d
fn ribbon(p: vec3f, t: vec3f, w: f32, side: f32, min_px: f32) -> vec3f { let c = g.cam_local.xyz - p; return p + normalize(cross(t, c)) * (side - 0.5) * max(w, pixel(length(c)) * min_px); } // faces the camera, never thinner than about a pixel
fn dir_view(n: vec3f, id: u32) -> vec3f { return normalize((g.view * vec4f(objects[id].normal * n, 0.0)).xyz); }
fn finish_fur(v: ptr<function, FurV>, p: vec3f, id: u32) { let w = objects[id].model * vec4f(p, 1.0); (*v).world = w.xyz; (*v).view = (g.view * w).xyz; (*v).clip = g.view_proj * w; }
struct FurIn { @location(0) pos: vec3f, @location(1) nor: vec4f, @location(2) tan: vec4f, @location(3) aux: vec4f, @location(4) coat: vec4f, @location(5) joints: vec4u, @location(6) weights: vec4f, @builtin(instance_index) id: u32 }
@vertex fn vs_fur(i: FurIn) -> FurV {
    var v: FurV; let m = blend(i.joints, i.weights); let t = i.aux.x; let lift = i.aux.w; let len = i.tan.w * 0.1; let n = normalize(mat3(m) * i.nor.xyz);
    let root = (m * vec4f(i.pos, 1.0)).xyz + n * breathe(i.pos); v.lit_at = (objects[i.id].model * vec4f(root + n * 0.035, 1.0)).xyz;
    var t0 = mat3(m) * i.tan.xyz + g.drag.xyz; t0 = normalize(t0 - n * min(dot(t0, n), 0.25));
    let p = root + (t0 * (t * 0.94) + n * (lift * t - lift * 0.36 * t * t)) * len; let along = normalize(t0 * 0.94 + n * (lift - lift * 0.72 * t));
    let ao = saturate((i.coat.w - select(0.0, 0.502, i.coat.w > 0.5)) * 2.01); let tint = i.coat.rgb * i.coat.rgb * vec3f(0.90, 0.865, 0.82) * (i.aux.z * 0.10 + 0.95);
    v.col = mix(tint * vec3f(0.80, 0.765, 0.735), tint, sstep(0.0, 0.6, t)); let sharp = sstep(0.0055, 0.0012, pixel(length(g.cam_local.xyz - root))) * 0.8 + 0.2;
    v.occ = vec3f(mix(0.86, max(mix(0.72, 1.0, sstep(0.0, 0.8, t)), sstep(0.02, 0.006, len)), sharp), ao, sharp); v.t = dir_view(along, i.id); v.n = dir_view(normalize(n + along * 0.10), i.id);
    let w = 0.0023 * g.drag.w * (1.0 - t * t * 0.75) * min(len * 9.0 + 0.62, 1.0) * select(1.0, 0.12, t > 0.99); finish_fur(&v, ribbon(p, along, w, i.aux.y, mix(0.4, 0.85, sstep(0.006, 0.012, len))), i.id); return v;
}
struct WhiskIn { @location(0) pos: vec3f, @location(1) nor: vec3f, @location(2) tan: vec4f, @location(3) aux: vec4f, @builtin(instance_index) id: u32 }
override HEAD: u32 = 0u;
@vertex fn vs_whisker(i: WhiskIn) -> FurV {
    var v: FurV; let m = bones[HEAD]; let t = i.aux.x; let n = normalize(mat3(m) * i.nor); let along = normalize(mat3(m) * i.tan.xyz); let sw = (sin(i.aux.z * 2.0 + g.life.z) * 0.035 + g.life.w * 0.10) * t;
    let p = (m * vec4f(i.pos, 1.0)).xyz + normalize(cross(cross(along, n), along)) * sw * 0.35 + g.drag.xyz * t * t * 0.05;
    v.t = dir_view(along, i.id); v.n = dir_view(n, i.id); v.col = vec3f(0.42, 0.39, 0.36); v.occ = vec3f(1.0); finish_fur(&v, ribbon(p, along, 0.00125 * (1.0 - t * 0.8), i.aux.y, 0.42), i.id); v.lit_at = v.world; return v;
}

// ---------------------------------------------------------------- light
fn to_world(v: vec3f) -> vec3f { return normalize((g.cam_world * vec4f(v, 0.0)).xyz); }
fn shadow(world: vec3f, nw: vec3f, frag: vec2f) -> f32 {
    let c = g.light_vp * vec4f(world + nw * NORMAL_BIAS, 1.0); let p = vec3f(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5, c.z + SHADOW_BIAS); if (any(p.xy < vec2f(0.0)) || any(p.xy > vec2f(1.0)) || p.z > 1.0) { return 1.0; }
    let phi = fract(52.9829189 * fract(dot(frag, vec2f(0.06711056, 0.00583715)))) * 6.28318530718; let r = g.flags.w / g.flags.z; var s = 0.0;
    for (var i = 0; i < 5; i++) { let a = f32(i) * 2.399963229728653 + phi; s += textureSampleCompareLevel(shadow_map, shadow_samp, p.xy + vec2f(cos(a), sin(a)) * sqrt((f32(i) + 0.5) / 5.0) * r, p.z); } return s * 0.2;
}
fn env_at(d: vec3f, rough: f32) -> vec3f { let r = saturate(rough); return textureSampleLevel(env, linear, d, ENV_MAX_LOD * r * (2.0 - r)).rgb * ENV_INTENSITY * g.env_tint.rgb; }
fn fresnel(f0: vec3f, vh: f32) -> vec3f { let f = exp2((vh * -5.55473 - 6.98316) * vh); return f0 * (1.0 - f) + f; }
fn rough_aa(r: f32, n: vec3f) -> f32 { let d = max(abs(dpdx(n)), abs(dpdy(n))); return min(max(r, 0.045) + max(max(d.x, d.y), d.z), 1.0); }
fn frame(p: vec3f, uv: vec2f, n: vec3f) -> mat3x3f { // tangent frame from screen derivatives
    let q1 = cross(-dpdy(p), n); let q0 = cross(n, dpdx(p)); let u0 = dpdx(uv); let u1 = -dpdy(uv); let t = q1 * u0.x + q0 * u1.x; let b = q1 * u0.y + q0 * u1.y; let d = max(dot(t, t), dot(b, b)); let s = select(inverseSqrt(d), 0.0, d == 0.0); return mat3x3f(t * s, b * s, n);
}
fn unpack(xy: vec2f, k: f32) -> vec3f { let n = (xy * 2.0 - 1.0) * k; return vec3f(n, sqrt(max(1.0 - dot(n, n), 0.05))); }

struct Surface { albedo: vec3f, metal: f32, rough: f32, ao: f32, n: vec3f, sun: f32, emit: vec3f, extra: vec3f, ibl_tint: vec3f, refl: f32, brush: f32, along: vec3f, across: vec3f } // brushed metal: strength and the two surface directions in view space
fn surface(albedo: vec3f, rough: f32, ao: f32, n: vec3f) -> Surface { return Surface(albedo, 0.0, rough, ao, n, 1.0, vec3f(0.0), vec3f(0.0), vec3f(1.0), 1.0, 0.0, vec3f(0.0), vec3f(0.0)); }
fn shade(s: Surface, view: vec3f) -> vec3f {
    let N = s.n; let E = normalize(-view); let L = normalize((g.view * vec4f(g.sun_dir.xyz, 0.0)).xyz); let nv = saturate(dot(N, E)); let nl = saturate(dot(N, L)); let h = normalize(L + E); let vh = saturate(dot(E, h)); let nh = saturate(dot(N, h));
    let f0 = vec3f(0.04); let spec = mix(f0, s.albedo, s.metal); let diff = s.albedo * (1.0 - s.metal); let dfg = textureSampleLevel(dfg_lut, linear, vec2f(s.rough, nv), 0.0).xy; let sum = dfg.x + dfg.y; let light = nl * g.sun_col.rgb * s.sun;
    var dd = light * diff / PI * (1.0 - fresnel(f0, vh)) + s.extra;
    let a = pow(max(s.rough, 0.045), 2.0); let a2 = a * a; var lobe = 0.0; var bent = N; let strength = s.brush;
    if (strength > 0.0) {
        let T = s.along; let B = s.across; let at = max(mix(s.rough * s.rough, 1.0, strength * strength), a);
        let vis = 0.5 / max(nl * length(vec3f(at * dot(T, E), a * dot(B, E), nv)) + nv * length(vec3f(at * dot(T, L), a * dot(B, L), nl)), 1e-6);
        let k = at * a; let v = vec3f(a * dot(T, h), at * dot(B, h), k * nh); let w = k / dot(v, v); lobe = vis * k * w * w / PI;
        let q = 1.0 - strength * (1.0 - s.rough); bent = normalize(mix(normalize(cross(cross(B, E), B)), N, q * q * q * q));
    } else { let d = 1.0 - nh * nh * (1.0 - a2); lobe = 0.5 / max(nl * sqrt(a2 + (1.0 - a2) * nv * nv) + nv * sqrt(a2 + (1.0 - a2) * nl * nl), 1e-6) * a2 / (d * d) / PI; }
    let ds = light * fresnel(spec, vh) * lobe * (spec * (1.0 / sum - 1.0) + 1.0);
    // sky light, with energy lost to repeated bounces put back
    let r = to_world(normalize(mix(reflect(-E, bent), bent, pow(s.rough, 4.0)))); let radiance = env_at(r, s.rough) * s.refl; let irr = env_at(to_world(N), 1.0) * s.ibl_tint;
    let ss_d = f0 * dfg.x + dfg.y; let ms = 1.0 - sum; let fa = f0 + (1.0 - f0) * 0.047619; let ms_d = ss_d * fa / (1.0 - ms * fa) * ms;
    let ss_m = s.albedo * dfg.x + dfg.y; let fb = s.albedo + (1.0 - s.albedo) * 0.047619; let ms_m = ss_m * fb / (1.0 - ms * fb) * ms;
    let id = diff * (1.0 - (ss_d + ms_d)) * irr * s.ao; let so = saturate(s.ao - (1.0 - pow(nv + s.ao, exp2(-(1.0 - s.rough * -16.0))))); let is = (radiance * mix(ss_d, ss_m, s.metal) + mix(ms_d, ms_m, s.metal) * irr) * so;
    return max(dd + id + ds + is + s.emit, vec3f(0.0));
}
fn fog(c: vec3f, world: vec3f) -> vec3f { return mix(c, vec3f(0.52, 0.61, 0.73) * g.sky_low.rgb, max(sstep(-5.5, -13.0, world.y), 1.0 - exp(length(world - g.cam.xyz) / -900.0))); }
fn lit(s_: Surface, v: V) -> vec4f { var s = s_; if (dot(s.n, normalize((g.view * vec4f(g.sun_dir.xyz, 0.0)).xyz)) > 0.0) { s.sun = shadow(v.world, to_world(s.n), v.clip.xy); } // facing away, no sun arrives anyway
    return vec4f(fog(shade(s, v.view), v.world), 1.0); }
fn bump(v: V, n: vec3f) -> vec3f { return normalize(frame(v.view, v.uv, normalize(v.n)) * n); }

// ---------------------------------------------------------------- decks
@fragment fn fs_wood(v: V) -> @location(0) vec4f {
    let c = textureSample(ta, samp, v.uv).rgb; let n = textureSample(tb, samp, v.uv); let grime = textureSample(tc, samp, v.world.xz * 0.043).r * 0.5 + textureSample(tc, samp, v.world.zx * 0.17).r * 0.5;
    return lit(surface(c * v.tint.rgb * vec3f(1.14, 0.98, 0.80) * mix(0.80, 1.06, grime), rough_aa(clamp(n.b * 0.72 + 0.10 - grime * 0.06, 0.34, 1.0), normalize(v.n)), v.tint.a, bump(v, unpack(n.xy, 1.25))), v);
}
@fragment fn fs_paint(v: V) -> @location(0) vec4f { // white paint over wood (aux.y = 0) or steel (1), chipped along the grain
    let c = textureSample(ta, samp, v.uv).rgb; let n = textureSample(tb, samp, v.uv); let chip = textureSample(tc, samp, v.uv * vec2f(5.2, 3.6)).r; let fine = textureSample(tc, samp, v.uv * vec2f(19.0, 11.0)).r; let l = dot(c, vec3f(0.2126, 0.7152, 0.0722)); let fresh = step(1.5, v.aux.y); let steel = v.aux.y * (1.0 - fresh); let granite = step(2.5, v.aux.y); // 2: new paint, hardly chipped; 3: no paint but polished granite
    let k = sstep(0.30, 0.46, chip * 0.62 + fine * 0.30 + l * 0.9 - 0.02 + steel * 0.10 + fresh * 0.5); let base = mix(c * vec3f(0.62, 0.46, 0.33), vec3f(0.62, 0.63, 0.64), steel);
    var s = surface(mix(base, v.tint.rgb * mix(mix(0.86, 1.02, fine) * (l * 0.55 + 0.86), mix(0.45, 1.35, fine * 0.65 + chip * 0.35), granite), max(k, granite)), rough_aa(mix(mix(mix(0.75, 0.3, steel), 0.52, k), 0.13, granite), normalize(v.n)), v.tint.a, bump(v, unpack(n.xy, mix(1.0, 0.25, steel) * (1.0 - granite)))); s.metal = steel * (1.0 - k); return lit(s, v);
}
@fragment fn fs_deck_steel(v: V) -> @location(0) vec4f { // brushed or chequer plate
    let b = textureSample(ta, samp, v.uv); let q = textureSample(tb, samp, v.uv); let s = mix(b, q, v.aux.y); let smudge = textureSample(tc, samp, v.uv * 0.37 + 0.21).r; let scuff = textureSample(tc, samp, v.uv * vec2f(0.9, 7.0) + 0.4).r; let wob = textureSample(tc, samp, v.uv * 0.23).r - textureSample(tc, samp, v.uv * 0.23 + 0.012).r; // sheet metal is never quite flat
    let rough = clamp(mix(0.17, 0.18, v.aux.y) + (s.b - 0.5) * 0.3 + (1.0 - smudge) * 0.16 + (1.0 - scuff) * 0.12 - v.aux.x * 0.04, 0.09, 0.6);
    var o = surface(v.tint.rgb * mix(0.93, 1.0, smudge) * mix(0.90, 1.0, scuff) + v.aux.x * 0.04, rough_aa(rough, normalize(v.n)), v.tint.a, bump(v, unpack(s.xy + wob * 0.035, mix(1.5, 0.95, v.aux.y)))); o.metal = 1.0; return lit(o, v);
}
@fragment fn fs_rope(v: V) -> @location(0) vec4f { let n = textureSample(tb, samp, v.uv); return lit(surface(textureSample(ta, samp, v.uv).rgb * vec3f(1.15, 1.02, 0.82), rough_aa(max(n.b, 0.7), normalize(v.n)), 1.0, bump(v, unpack(n.xy, 1.3))), v); }
@fragment fn fs_deck_lantern(v: V, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let c = textureSample(ta, samp, v.uv).rgb; let m = textureSample(tc, samp, v.uv); let face = select(-1.0, 1.0, front); let n0 = normalize(v.n) * face; let f = frame(v.view, v.uv, n0); let t = textureSample(tb, samp, v.uv).xyz * 2.0 - 1.0;
    var s = surface(c, rough_aa(m.g, normalize(v.n)), 1.0, normalize(f[0] * face * t.x + f[1] * face * t.y + n0 * t.z)); s.metal = m.b; s.sun = shadow(v.world, to_world(s.n), v.clip.xy); return vec4f(fog(shade(s, v.view), v.world), 1.0);
}
@fragment fn fs_deck_glass(v: V) -> @location(0) vec4f { var s = surface(vec3f(1.0, 0.8714, 0.6867), rough_aa(0.1, normalize(v.n)), 1.0, normalize(v.n)); s.emit = vec3f(1.0, 0.4564, 0.1022) * 0.7 * g.sun_tint.w; return vec4f(lit(s, v).rgb, 0.55); }

@fragment fn fs_belt(v: V) -> @location(0) vec4f { // rubber slats with yellow arrows, running along the deck
    let dir = v.tint.r * 2.0 - 1.0; let run = -v.local.z - v.extra.x; let slat = fract(run * 4.0); let groove = sstep(0.0, 0.07, slat) * sstep(1.0, 0.93, slat); let a = fract((run * dir + abs(v.local.x) * 0.75) / 1.5); let arrow = sstep(0.0, 0.02, a) * sstep(0.30, 0.28, a) * step(abs(v.local.x), 0.62);
    let wear = textureSample(tc, samp, v.world.xz * 0.31).r; return lit(surface(mix(vec3f(0.055, 0.057, 0.062), vec3f(0.95, 0.56, 0.05) * mix(0.55, 1.0, wear), arrow) * mix(0.25, 1.0, groove), rough_aa(mix(0.62, 0.5, arrow), normalize(v.n)), v.tint.a, normalize(v.n)), v);
}
fn melt(v: V, albedo: vec3f, rough: f32, n: vec3f, soft: vec3f) -> vec4f { // light sinks in and comes out tinted
    var s = surface(albedo, rough_aa(rough, normalize(v.n)), v.tint.a, n); let L = normalize((g.view * vec4f(g.sun_dir.xyz, 0.0)).xyz); let nl = dot(n, L); s.extra = g.sun_col.rgb / PI * soft * (saturate((nl + 0.55) / 1.55) - saturate(nl) + 0.10); return lit(s, v);
}
fn soft_noise(p: vec2f) -> f32 { return textureSampleBias(tc, samp, p, 3.5).r - 0.5; }
@fragment fn fs_goo(v: V) -> @location(0) vec4f { // slow swells catch the sky; thin places glow
    let p = v.world.xz * 0.9 + v.world.yy * 0.7; let e = 0.03; let q = p * 0.16; let h = soft_noise(q); let slope = vec2f(soft_noise(q + vec2f(e, 0.0)) - h, soft_noise(q + vec2f(0.0, e)) - h) + 0.5 * vec2f(soft_noise(p * 0.45) , soft_noise(p.yx * 0.45 + 0.37));
    let n = normalize(normalize(v.n) - (g.view * vec4f(slope.x, 0.0, slope.y, 0.0)).xyz * 0.9); return melt(v, mix(vec3f(0.80, 0.33, 0.02), vec3f(0.98, 0.60, 0.09), saturate(h * 1.6 + 0.55)), 0.10, n, vec3f(0.95, 0.40, 0.04));
}
@fragment fn fs_ice(v: V) -> @location(0) vec4f { // clear blue with drifts of frost and a few hairline cracks
    let p = v.world.xz + v.world.yy * 0.6; let drift = soft_noise(p * 0.10) + 0.5 * soft_noise(p.yx * 0.27); let line = abs(textureSampleBias(tc, samp, p * vec2f(0.045, 0.07) + 0.2, 1.5).r - 0.5); let vein = sstep(0.035, 0.0, line) * 0.55; let frost = saturate(sstep(-0.25, 0.75, drift) * 0.55 + vein);
    let n = normalize(normalize(v.n) + (g.view * vec4f(soft_noise(p * 0.6), 0.0, soft_noise(p.yx * 0.6), 0.0)).xyz * 0.10); return melt(v, mix(vec3f(0.10, 0.36, 0.52), vec3f(0.66, 0.83, 0.90), frost), mix(0.05, 0.26, frost), n, vec3f(0.12, 0.42, 0.55));
}
// ---------------------------------------------------------------- props
@fragment fn fs_cheese(v: V) -> @location(0) vec4f {
    let a = textureSample(ta, samp, v.uv).rgb * vec3f(1.03, 1.07, 1.0); let o = textureSample(tb, samp, v.uv); let ng = normalize(v.n); var s = surface(a, rough_aa(o.g, ng), o.r, bump(v, textureSample(tc, samp, v.uv).xyz * 2.0 - 1.0));
    s.emit = a * vec3f(1.0, 0.58, 0.18) * o.b * 0.11; s.sun = shadow(v.world + to_world(ng) * 0.022, to_world(s.n), v.clip.xy); // light bled through from inside; the offset keeps stipple out of the holes
    let L = normalize((g.view * vec4f(g.sun_dir.xyz, 0.0)).xyz); let thru = pow(saturate(dot(normalize(-v.view), -normalize(L + s.n * 0.35))), 3.0) * 1.6 + 0.16; s.extra = thru * a * vec3f(1.0, 0.78, 0.42) * o.b * 0.35 * g.sun_col.rgb * s.sun * g.flags.y;
    return vec4f(fog(shade(s, v.view), v.world), 1.0);
}
@fragment fn fs_treat(v: V) -> @location(0) vec4f { // wheels to eat: occlusion, roughness and glow in one picture; whatever is smooth has a clear coat
    let o = textureSample(tb, samp, v.uv); let a = textureSample(ta, samp, v.uv).rgb; let ng = normalize(v.n); let n = bump(v, textureSample(tc, samp, v.uv).xyz * 2.0 - 1.0); let coat = 1.0 - sstep(0.18, 0.42, o.g); var s = surface(a, rough_aa(mix(o.g, 0.42, coat), ng), o.r, n); s.sun = shadow(v.world + to_world(ng) * 0.012, to_world(n), v.clip.xy);
    let L = normalize((g.view * vec4f(g.sun_dir.xyz, 0.0)).xyz); let thru = pow(saturate(dot(normalize(-v.view), -normalize(L + n * 0.35))), 3.0) * 1.3 + 0.20 * saturate(dot(n, L) * 0.5 + 0.5); s.emit = a * a * o.b * o.r * 0.10; s.extra = thru * a * sqrt(a) * o.b * 0.40 * g.sun_col.rgb * mix(0.35, 1.0, s.sun) * o.r; var c = shade(s, v.view);
    if (coat > 0.01) { var k = surface(vec3f(0.0), rough_aa(0.10, ng), o.r, normalize(mix(n, ng, 0.35))); k.sun = s.sun; c += min(shade(k, v.view), vec3f(2.0)) * coat * 0.55; } return vec4f(fog(c, v.world), 1.0);
}
@fragment fn fs_wheel(v: V) -> @location(0) vec4f { // wheels of metal: occlusion, roughness and metal in one picture
    let o = textureSample(tb, samp, v.uv); var s = surface(textureSample(ta, samp, v.uv).rgb, rough_aa(o.g, normalize(v.n)), o.r, bump(v, textureSample(tc, samp, v.uv).xyz * 2.0 - 1.0)); s.metal = o.b; return lit(s, v);
}
@fragment fn fs_timber(v: V) -> @location(0) vec4f { // aux = wear, paint
    let c = textureSample(ta, samp, v.uv).rgb; let n = textureSample(tb, samp, v.uv); let blot = textureSample(tc, samp, (v.local.xz + v.local.y * 0.7) * 0.55).g; let lum = (c.g - 0.25) * 0.9; let paint = v.aux.y * sstep(0.20, 0.30, blot + lum * 0.45 - v.aux.x * 0.16 + 0.06); let t = unpack(n.xy, 1.0);
    return lit(surface(mix(c * v.tint.rgb, vec3f(0.80, 0.785, 0.74) * (lum * 0.35 + 0.86) * (blot * 0.22 + 0.86), paint), rough_aa(clamp(mix(n.b * 0.9 + 0.06, blot * 0.2 + 0.42, paint), 0.2, 1.0), normalize(v.n)), v.tint.a, bump(v, vec3f(t.xy * mix(1.0, 0.45, paint), t.z))), v);
}
override CHEQ: bool = false; override SATIN: bool = false;
@fragment fn fs_steel(v: V) -> @location(0) vec4f { // aux.y paints it white
    let d = textureSample(ta, samp, v.uv * vec2f(0.6, 2.2)).r; let b = textureSample(ta, samp, v.uv * 0.37 + 0.2); let c = textureSample(tb, samp, v.uv); let paint = v.aux.y * sstep(0.2, 0.3, b.g + d * 0.12 - v.aux.x * 0.2); let ng = normalize(v.n);
    let rough = clamp(mix(d * 0.22 + (b.g - 0.5) * 0.22 + select(0.12, 0.13, CHEQ), 0.42, paint) + select(0.0, 0.16, SATIN), 0.12, 0.75); let f = frame(v.view, v.uv, ng); var n = ng; if (CHEQ) { n = normalize(f * unpack(c.xy, 1.15)); }
    var s = surface(mix(vec3f(0.60, 0.61, 0.62) * select(0.92, 0.52, SATIN) * v.tint.rgb * (b.g * 0.14 + 0.92), vec3f(0.80, 0.785, 0.74) * (b.g * 0.16 + 0.9), paint), rough_aa(rough, ng), v.tint.a, n); s.metal = 1.0 - paint; if (!CHEQ) { s.brush = 0.55 * g.flags.x; s.along = f[0]; s.across = f[1]; }
    return vec4f(min(lit(s, v).rgb, vec3f(select(1.6, 1.25, CHEQ || SATIN))), 1.0); // sun glints stay below what bloom would smear
}
fn simple(v: V, tint: vec3f, rough: f32, ao: f32) -> vec4f { let n = textureSample(tb, samp, v.uv); return lit(surface(textureSample(ta, samp, v.uv).rgb * tint, rough_aa(rough, normalize(v.n)), mix(1.0, n.b, ao), bump(v, unpack(n.xy, 1.0))), v); }
@fragment fn fs_bark(v: V) -> @location(0) vec4f { return simple(v, vec3f(1.45, 1.3, 1.16), 0.92, 1.0); }
@fragment fn fs_log_end(v: V) -> @location(0) vec4f { return simple(v, vec3f(1.12, 1.06, 0.98), 0.72, 0.0); }
@fragment fn fs_gate_rope(v: V) -> @location(0) vec4f { return simple(v, vec3f(1.5, 1.42, 1.3), 0.85, 0.0); }
@fragment fn fs_flag(v: V, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let face = select(-1.0, 1.0, front); let ng = normalize(v.n) * face; let f = frame(v.view, v.uv, ng); let t = textureSample(ta, samp, v.uv * vec2f(1.0, 1.2)).xyz * 2.0 - 1.0; let hem = sstep(0.0, 0.035, v.aux.x) * 0.12 + 0.88; let sl = cos(g.cam.w * 3.4 + v.aux.y - v.aux.x * 3.2);
    var s = surface(vec3f(0.84, 0.82, 0.765) * hem * (sl * 0.07 * v.aux.x + 0.96), rough_aa(0.88, normalize(v.n)), 1.0, normalize(f[0] * face * t.x * 1.3 + f[1] * face * t.y * 1.3 + ng * t.z)); s.emit = vec3f(0.8, 0.74, 0.62) * 0.34; return lit(s, v);
}
@fragment fn fs_silk(v: V, @builtin(front_facing) front: bool) -> @location(0) vec4f { // balloon cloth, lit through from behind and by its burner
    let n = normalize(v.n) * select(-1.0, 1.0, front); var s = surface(v.tint.rgb, rough_aa(0.7, n), v.tint.a, n); let L = normalize((g.view * vec4f(g.sun_dir.xyz, 0.0)).xyz); s.extra = v.tint.rgb * g.sun_col.rgb / PI * saturate(-dot(n, L)) * 0.35; s.emit = v.tint.rgb * vec3f(1.0, 0.62, 0.28) * (g.sun_tint.w - 1.0) * 0.16 * sstep(6.6, 2.4, v.local.y); return lit(s, v);
}
@fragment fn fs_gate_lantern(v: V) -> @location(0) vec4f { let a = textureSample(tb, samp, v.uv); var s = surface(textureSample(ta, samp, v.uv).rgb * 1.7, rough_aa(a.g * 0.8, normalize(v.n)), a.r, normalize(v.n)); s.metal = a.b; return lit(s, v); }
@fragment fn fs_gate_glass(v: V) -> @location(0) vec4f { let n = normalize(v.n); let fr = abs(dot(n, normalize(-v.view))); var s = surface(vec3f(1.0, 0.86, 0.62), rough_aa(0.08, n), 1.0, n); s.emit = vec3f(1.0, 0.55, 0.18) * (pow(fr, 1.5) * 1.7 + 0.15) * g.sun_tint.w; return vec4f(lit(s, v).rgb, pow(1.0 - fr, 2.0) * 0.5 + 0.22); }
@fragment fn fs_flame(v: V) -> @location(0) vec4f { return vec4f(fog(mix(vec3f(6.0, 2.2, 0.5), vec3f(9.0, 6.4, 3.0), saturate(1.0 - v.local.y * 9.0)), v.world), 1.0); }

// ---------------------------------------------------------------- particles (extra.x = strength)
@fragment fn fs_crumb(v: V) -> @location(0) vec4f { var s = surface(textureSample(ta, samp, v.uv).rgb * 1.15, rough_aa(0.7, normalize(v.n)), 1.0, normalize(v.n)); s.emit = vec3f(0.05, 0.025, 0.005); return lit(s, v); }
@fragment fn fs_dust(v: V) -> @location(0) vec4f {
    let c = vec3f(0.80, 0.70, 0.56); let n = normalize(v.n); let L = normalize((g.view * vec4f(g.sun_dir.xyz, 0.0)).xyz); let col = c / PI * saturate(dot(n, L)) * g.sun_col.rgb + c * env_at(to_world(n), 1.0) + vec3f(0.26, 0.22, 0.17);
    return vec4f(fog(col, v.world), pow(sstep(1.0, 0.0, length(v.uv - 0.5) * 2.0), 1.6) * v.extra.x);
}
@fragment fn fs_spark(v: V) -> @location(0) vec4f { let h = v.extra.x; return vec4f(fog(mix(vec3f(2.2, 0.35, 0.04), vec3f(9.0, 5.2, 2.0), h * h), v.world), saturate(h)); }

// ---------------------------------------------------------------- the mouse
@fragment fn fs_skin(v: V) -> @location(0) vec4f { // skin: blood-tinted wrap, and light through ears, toes and tail
    let a = textureSample(ta, samp, v.uv).rgb; let art = textureSample(tb, samp, v.uv); let bare = saturate(1.0 - v.aux.x * 120.0); var s = surface(a, rough_aa(art.g, normalize(v.n)), v.aux.y * 0.9 + 0.1, bump(v, textureSample(tc, samp, v.uv).xyz * 2.0 - 1.0));
    s.sun = shadow(v.world, to_world(s.n), v.clip.xy); let L = normalize((g.view * vec4f(g.sun_dir.xyz, 0.0)).xyz); let ndl = dot(s.n, L); let wrap = max(saturate((ndl + 0.4) / 1.4) - saturate(ndl), 0.0);
    let through = (saturate(-ndl) * 0.55 + pow(saturate(dot(normalize(-v.view), -L)), 5.0) * 0.9) * sstep(0.1, -0.25, ndl);
    s.extra = g.sun_col.rgb * a / PI * (s.sun * vec3f(0.75, 0.26, 0.16) * wrap * bare + vec3f(1.05, 0.42, 0.27) * through * art.b); s.ibl_tint = mix(vec3f(1.0), vec3f(1.30, 0.93, 0.84), bare); s.refl = mix(1.0, 0.6, bare);
    return vec4f(fog(shade(s, v.view), v.world), 1.0);
}
@fragment fn fs_eye(v: V) -> @location(0) vec4f { let lid = sstep(-0.06, 0.06, v.aux.x - (g.life.y * -2.3 + 1.15)); return lit(surface(mix(vec3f(0.0035, 0.0026, 0.0022), vec3f(0.62, 0.45, 0.39), lid), rough_aa(mix(0.045, 0.75, lid), normalize(v.n)), 1.0, normalize(v.n)), v); }
// Hair: the coat as a volume, two shifted highlights along the strand, and a glow when lit from behind.
fn hair(v: FurV, back: f32) -> vec4f {
    let N = normalize(v.n); let T = normalize(v.t); let E = normalize(-v.view); let L = normalize((g.view * vec4f(g.sun_dir.xyz, 0.0)).xyz); let nw = to_world(N); let ndl = dot(N, L); let wrap = saturate((ndl + 0.35) / 1.35); let occ = v.occ.x; let H = normalize(L + E);
    let sun = g.sun_col.rgb * mix(shadow(v.lit_at, nw, v.clip.xy), 1.0, sstep(0.35, -0.05, ndl) * 0.78 + 0.22); // light scatters between hairs, so shadow edges on fur are never hard
    let h1 = dot(normalize(T + N * 0.10), H); let h2 = dot(normalize(T - N * 0.16), H); let graze = saturate(1.0 - abs(dot(N, E)));
    let tt = pow(saturate(dot(E, -L)), 4.0) * pow(graze, 1.6) * sstep(-0.75, 0.25, ndl); var c = sun * v.col * wrap * wrap * occ / PI;
    c += sun * occ * ((pow(max(1.0 - h1 * h1, 1e-4), 60.0) * 0.045 * v.occ.z + v.col * pow(max(1.0 - h2 * h2, 1e-4), 11.0) * 0.13) * sstep(-0.15, 0.45, ndl) + sqrt(v.col) * vec3f(1.0, 0.9, 0.78) * tt * back);
    let o = occ * v.occ.y * mix(0.78, 1.04, sstep(-0.8, 0.75, nw.y)); let r = 0.55; c += env_at(nw, 1.0) * v.col * o + env_at(to_world(normalize(mix(reflect(-E, N), N, r * r * r * r))), r) * (pow(graze, 3.0) * 0.09 + 0.02) * o;
    return vec4f(fog(max(c, vec3f(0.0)), v.world), 1.0);
}
@fragment fn fs_fur(v: FurV) -> @location(0) vec4f { return hair(v, 1.6); }
@fragment fn fs_whisker(v: FurV) -> @location(0) vec4f { return hair(v, 0.8); }

// ---------------------------------------------------------------- background
@fragment fn fs_sky(v: V) -> @location(0) vec4f {
    let d = normalize(v.world); let blend = sstep(-0.0035, 0.0035, d.y); var up = vec3f(0.0); var low = vec3f(0.0); // away from the horizon only one of the two shows
    if (blend > 0.0) {
        let el = asin(clamp(d.y, -1.0, 1.0)) * 180.0 / PI; let es = el + exp(max(el, 0.0) / -30.0) * -4.5 + 9.0; let t = pow(clamp((es + 3.0) / 93.0, 0.0, 1.0), 1.0 / 1.7);
        let c = pow(textureSampleLevel(sky, sky_samp, vec2f(atan2(d.z, d.x) / (2.0 * PI) + 0.5, 1.0 - t), 0.0).rgb, vec3f(2.2)) * 1.6; let s = max(dot(d, SUN), 0.0);
        up = mix(c * 0.80, haze_at(d), exp(max(el, 0.0) / -3.4) * 0.92) * tone(exp(max(el, 0.0) / -14.0)) + vec3f(1.0, 0.93, 0.8) * g.sun_tint.rgb * (pow(s, 900.0) * 1.6 + pow(s, 60.0) * 0.22 + pow(s, 9.0) * 0.10 + sstep(0.99985, 0.99995, s) * 24.0);
    }
    if (blend < 1.0) {
        let px = 0.75 / vec2f(g.cloud_r.w, g.cloud_u.w); let z = dot(d, g.cloud_f.xyz); let r = g.cloud_r.xyz / dot(g.cloud_r.xyz, g.cloud_r.xyz); let u = g.cloud_u.xyz / dot(g.cloud_u.xyz, g.cloud_u.xyz); let q = vec2f(dot(d, r), -dot(d, u)) / z * 0.5 + 0.5;
        low = (textureSampleLevel(clouds, linear, q + px, 0.0) + textureSampleLevel(clouds, linear, q - px, 0.0) + textureSampleLevel(clouds, linear, q + vec2f(px.x, -px.y), 0.0) + textureSampleLevel(clouds, linear, q + vec2f(-px.x, px.y), 0.0)).rgb * 0.25;
    }
    return vec4f(mix(low, up, blend), 1.0);
}
