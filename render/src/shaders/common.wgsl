struct Globals {
    view_proj: mat4x4f, view: mat4x4f, cam_world: mat4x4f, light_vp: mat4x4f,
    cam: vec4f,        // xyz position, w time
    cam_local: vec4f,  // camera in the mouse's space
    sun_dir: vec4f, sun_col: vec4f,
    cloud_r: vec4f, cloud_u: vec4f, cloud_f: vec4f, wind: vec4f,
    screen: vec4f,     // width, height, projection x and y scale
    life: vec4f,       // breath, blink, whisker phase, whisker push
    drag: vec4f,       // xyz fur drag, w hair width
    flags: vec4f,      // anisotropic steel, glowing cheese, shadow map size, shadow blur
    sky_low: vec4f, sky_high: vec4f, env_tint: vec4f, sun_tint: vec4f, // time of day; w of the last: lamp glow
}
struct Object { model: mat4x4f, normal: mat3x3f, extra: vec4f }
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<storage, read> objects: array<Object>;
@group(0) @binding(2) var<storage, read> bones: array<mat4x4f>;

const PI = 3.141592653589793;
fn sstep(a: f32, b: f32, x: f32) -> f32 { let t = saturate((x - a) / (b - a)); return t * t * (3.0 - 2.0 * t); } // unlike smoothstep, a may exceed b
