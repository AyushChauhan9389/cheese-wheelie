//! Reads the game's glTF files (JSON with one embedded buffer).
use base64::Engine; use serde_json::Value;
pub struct Model { pub json: Value, bin: Vec<u8> }
impl Model {
    pub fn parse(text: &[u8]) -> Self {
        let json: Value = serde_json::from_slice(text).expect("model is valid JSON");
        let b64 = json["buffers"][0]["uri"].as_str().and_then(|u| u.split(',').nth(1)).expect("model has an embedded buffer");
        Model { bin: base64::engine::general_purpose::STANDARD.decode(b64).expect("model buffer is base64"), json }
    }
    pub fn view(&self, i: usize) -> &[u8] { let v = &self.json["bufferViews"][i]; let o = v["byteOffset"].as_u64().unwrap_or(0) as usize; &self.bin[o..o + v["byteLength"].as_u64().unwrap() as usize] }
    /// Encoded bytes of the image behind a texture.
    pub fn texture(&self, i: usize) -> &[u8] { let img = self.json["textures"][i]["source"].as_u64().unwrap() as usize; self.view(self.json["images"][img]["bufferView"].as_u64().unwrap() as usize) }
    /// An accessor as plain numbers, normalised types expanded to -1..1 / 0..1.
    pub fn accessor(&self, i: usize) -> Vec<f64> {
        let a = &self.json["accessors"][i]; let v = &self.json["bufferViews"][a["bufferView"].as_u64().unwrap() as usize]; let u = |v: &Value| v.as_u64().unwrap_or(0) as usize;
        let n = match a["type"].as_str().unwrap() { "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, "VEC4" => 4, "MAT4" => 16, t => panic!("accessor type {t}") };
        let ty = u(&a["componentType"]); let size = match ty { 5120 | 5121 => 1, 5122 | 5123 => 2, _ => 4 }; let norm = a["normalized"].as_bool().unwrap_or(false);
        let stride = match u(&v["byteStride"]) { 0 => n * size, s => s }; let base = u(&v["byteOffset"]) + u(&a["byteOffset"]); let mut out = Vec::with_capacity(n * u(&a["count"]));
        for k in 0..u(&a["count"]) { for c in 0..n {
            let b = &self.bin[base + k * stride + c * size..]; let (x, max) = match ty { 5120 => (b[0] as i8 as f64, 127.0), 5121 => (b[0] as f64, 255.0), 5122 => (i16::from_le_bytes([b[0], b[1]]) as f64, 32767.0), 5123 => (u16::from_le_bytes([b[0], b[1]]) as f64, 65535.0),
                5125 => (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64, 1.0), 5126 => (f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64, 1.0), t => panic!("component type {t}") };
            out.push(if norm { (x / max).max(-1.0) } else { x });
        } }
        out
    }
    pub fn primitive(&self, mesh: usize, prim: usize) -> Primitive<'_> { Primitive { m: self, p: &self.json["meshes"][mesh]["primitives"][prim] } }
}
pub struct Primitive<'a> { m: &'a Model, p: &'a Value }
impl Primitive<'_> {
    pub fn attr(&self, name: &str) -> Vec<f64> { self.m.accessor(self.p["attributes"][name].as_u64().unwrap_or_else(|| panic!("model lacks {name}")) as usize) }
    pub fn f32s(&self, name: &str) -> Vec<f32> { self.attr(name).into_iter().map(|v| v as f32).collect() }
    pub fn index(&self) -> Vec<u32> { self.m.accessor(self.p["indices"].as_u64().unwrap() as usize).into_iter().map(|v| v as u32).collect() }
}
