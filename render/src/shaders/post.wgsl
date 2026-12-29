// Full-screen passes: texture mips, environment prefiltering, depth of field, bloom and the final grade.
struct Post { size: vec4f, a: vec4f, b: vec4f }
@group(0) @binding(0) var<uniform> u: Post;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var t0: texture_2d<f32>;
@group(0) @binding(3) var t1: texture_2d<f32>;
@group(0) @binding(4) var t2: texture_2d<f32>;
@group(1) @binding(0) var depth: texture_depth_multisampled_2d;
@group(1) @binding(1) var cube: texture_cube<f32>;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { let p = vec2f(f32(i32(i & 1u) * 4 - 1), f32(i32(i & 2u) * 2 - 1)); return V(vec4f(p, 0.0, 1.0), vec2f(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5)); }
fn tap(uv: vec2f) -> vec4f { return textureSampleLevel(t0, samp, uv, 0.0); }
@fragment fn copy(v: V) -> @location(0) vec4f { return tap(v.uv); }

// ---- environment
fn face_dir(uv: vec2f, f: i32) -> vec3f { let p = uv * 2.0 - 1.0; switch f { case 0: { return vec3f(1.0, -p.y, -p.x); } case 1: { return vec3f(-1.0, -p.y, p.x); } case 2: { return vec3f(p.x, 1.0, p.y); } case 3: { return vec3f(p.x, -1.0, -p.y); } case 4: { return vec3f(p.x, -p.y, 1.0); } default: { return vec3f(-p.x, -p.y, -1.0); } } }
fn equirect(d_: vec3f) -> vec3f { let d = normalize(d_); return tap(vec2f(atan2(d.z, d.x) / 6.283185307 + 0.5, asin(clamp(d.y, -1.0, 1.0)) / 3.141592653589793 + 0.5)).rgb; }
@fragment fn env_face(v: V) -> @location(0) vec4f { let q = 0.25 / u.size.x; let f = i32(u.a.x); var c = vec3f(0.0); for (var i = 0; i < 4; i++) { c += equirect(face_dir(v.uv + q * vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0), f)); } return vec4f(c * 0.25, 1.0); }
fn cube_at(d: vec3f, lod: f32) -> vec3f { return textureSampleLevel(cube, samp, d, lod).rgb; }
@fragment fn env_mip(v: V) -> @location(0) vec4f { let q = 0.25 / u.size.x; let f = i32(u.a.x); var c = vec3f(0.0); for (var i = 0; i < 4; i++) { c += cube_at(face_dir(v.uv + q * vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0), f), u.a.y); } return vec4f(c * 0.25, 1.0); }
@fragment fn env_ggx(v: V) -> @location(0) vec4f { // a = face, roughness, lod bias
    let n = normalize(face_dir(v.uv, i32(u.a.x))); let rough = u.a.y; if (rough < 0.001) { return vec4f(cube_at(n, 0.0), 1.0); }
    let a = rough * rough; let a2 = a * a; let t = normalize(cross(select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), abs(n.z) < 0.999), n)); let b = cross(n, t); var c = vec3f(0.0); var w = 0.0;
    for (var i = 0u; i < 256u; i++) { let x = f32(i) / 256.0; let phi = f32(reverseBits(i)) * 2.3283064365386963e-10 * 6.283185307; let q = 1.0 / (1.0 - x + a2 * x); let nl = (1.0 - x - a2 * x) * q; if (nl > 0.0) { let l = n * nl + (t * cos(phi) + b * sin(phi)) * a * 2.0 * sqrt(x * (1.0 - x)) * q; c += cube_at(l, max(log2(a2 * q) + u.a.z, 0.0)) * nl; w += nl; } }
    return vec4f(c / w, 1.0);
}
@fragment fn env_rough(v: V) -> @location(0) vec4f { // weighs every texel of a 16-pixel mip: no sampling noise in the wide lobes
    let n = normalize(face_dir(v.uv, i32(u.a.x))); let a2 = pow(u.a.y, 4.0); var c = vec3f(0.0); var tw = 0.0;
    for (var f = 0; f < 3; f++) { for (var y = 0; y < 16; y++) { for (var x = 0; x < 16; x++) {
        let p = (vec2f(f32(x), f32(y)) + 0.5) / 8.0 - 1.0; var d = vec3f(p, 1.0); if (f == 0) { d = vec3f(1.0, p); } else if (f == 1) { d = vec3f(p.x, 1.0, p.y); } let inv = inverseSqrt(dot(p, p) + 1.0); var nl = dot(n, d); if (nl < 0.0) { d = -d; } nl = abs(nl) * inv;
        let k = a2 + 1.0 + (a2 - 1.0) * nl; let w = nl * inv * inv * inv / (k * k); c += cube_at(d, u.a.z) * w; tw += w; } } } return vec4f(c / tw, 1.0);
}

// ---- depth of field: a = focus distance, focus range, blur radius. In focus, or with almost no blur, one sample gives the same picture as 64.
struct Coc { @location(0) near: f32, @location(1) far: f32 }
@fragment fn dof_coc(v: V) -> Coc { let d = textureLoad(depth, vec2i(v.pos.xy), 0); let dist = u.b.x * u.b.y / (u.b.y - d * (u.b.y - u.b.x)) - u.a.x; let c = smoothstep(0.0, u.a.y, abs(dist)); return Coc(select(0.0, c, dist <= 0.0), select(0.0, c, dist >= 0.0)); }
@fragment fn dof_blur(v: V) -> @location(0) vec4f { let coc = textureSampleLevel(t1, samp, v.uv, 0.0).r; if (u.a.z * coc < 0.05) { return vec4f(tap(v.uv).rgb, coc); } let s = u.size.zw * u.a.z * coc; return vec4f(disc_sum(v.uv, s) / 64.0, coc); }
@fragment fn dof_fill(v: V) -> @location(0) vec4f { let o = tap(v.uv); if (u.a.z * o.a < 0.05) { return o; } let s = u.size.zw * u.a.z * o.a; return vec4f(disc_max(v.uv, s, o.rgb), o.a); }
@fragment fn dof_mix(v: V) -> @location(0) vec4f { let near = textureSampleLevel(t1, samp, v.uv, 0.0); let far = textureSampleLevel(t2, samp, v.uv, 0.0); return vec4f(mix(mix(tap(v.uv).rgb, far.rgb, min(far.a, 0.5) * 2.0), near.rgb, min(near.a, 0.5) * 2.0), 1.0); }

// ---- bloom
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
@fragment fn bloom_bright(v: V) -> @location(0) vec4f { let c = tap(v.uv); return c * smoothstep(1.1, 1.11, luma(c.rgb)); }
// disc_sum, disc_max, bloom_blur0 to bloom_blur4 and dof_soften are written out by gpu.rs
@fragment fn bloom_add(v: V) -> @location(0) vec4f { return vec4f(tap(v.uv).rgb * u.a.x, 1.0); }

// ---- final image
fn agx(c_: vec3f) -> vec3f {
    var c = mat3x3f(vec3f(0.6274, 0.0691, 0.0164), vec3f(0.3293, 0.9195, 0.0880), vec3f(0.0433, 0.0113, 0.8956)) * c_;
    c = mat3x3f(vec3f(0.856627153315983, 0.137318972929847, 0.11189821299995), vec3f(0.0951212405381588, 0.761241990602591, 0.0767994186031903), vec3f(0.0482516061458583, 0.101439036467562, 0.811302368396859)) * c;
    let x = saturate((log2(max(c, vec3f(1e-10))) + 12.47393) / (4.026069 + 12.47393)); let x2 = x * x; let x4 = x2 * x2;
    c = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
    c = mat3x3f(vec3f(1.1271005818144368, -0.1413297634984383, -0.14132976349843826), vec3f(-0.11060664309660323, 1.157823702216272, -0.11060664309660294), vec3f(-0.016493938717834573, -0.016493938717834257, 1.2519364065950405)) * c;
    return saturate(mat3x3f(vec3f(1.6605, -0.1246, -0.0182), vec3f(-0.5876, 1.1329, -0.1006), vec3f(-0.0728, -0.0083, 1.1187)) * pow(max(c, vec3f(0.0)), vec3f(2.2)));
}
fn hash(x: f32) -> f32 { let s = u32(x) * 747796405u + 2891336453u; let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return f32((w >> 22u) ^ w) / 4294967296.0; }
@fragment fn grade(v: V) -> @location(0) vec4f { // a = bloom on, time, output wants linear light, extra saturation
    var o = agx(tap(v.uv).rgb + textureSampleLevel(t1, samp, v.uv, 0.0).rgb * u.a.x); o = select(1.055 * pow(o, vec3f(1.0 / 2.4)) - 0.055, o * 12.92, o <= vec3f(0.0031308));
    o = mix(vec3f(luma(o)), o, 1.34 + u.a.w); o = mix(o, o * o * (3.0 - o * 2.0), 0.5); o *= mix(1.0, 0.8, smoothstep(0.35, 0.85, length(v.uv - 0.5))); // richer colour, gentle contrast, vignette
    o = saturate(o + (hash(v.pos.x + v.pos.y * 1931.0 + floor(u.a.y * 60.0) * 7.13) - 0.5) * 0.018);
    if (u.a.z > 0.5) { o = select(pow((o + 0.055) / 1.055, vec3f(2.4)), o / 12.92, o <= vec3f(0.04045)); } return vec4f(o, 1.0);
}
