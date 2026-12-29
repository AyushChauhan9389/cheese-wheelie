// Photographic sky and the ray-marched sea of clouds beneath it. Shared by the cloud pass and the scene background.
const SUN = vec3f(-0.6213, 0.4209, -0.6613);
fn tone(k: f32) -> vec3f { return g.sky_high.rgb + (g.sky_low.rgb - g.sky_high.rgb) * k; } // written so that two equal colours come back exactly
fn haze_at(d: vec3f) -> vec3f { let s = max(dot(normalize(vec3f(d.x, 0.05, d.z)), normalize(vec3f(SUN.x, 0.05, SUN.z))), 0.0); return mix(vec3f(0.52, 0.665, 0.83), vec3f(0.86, 0.86, 0.85), pow(s, 5.0) * 0.5); }
