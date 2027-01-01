//! Imported 3D models: OBJ, and binary glTF (.glb) with skeleton and animations.
//! The files come from outside, so every index and size is checked.
use crate::model::Image;
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use serde_json::Value;
use std::sync::{Arc, OnceLock};

const MAX_VERTS: usize = 300_000;

#[derive(Clone, Copy, Default)]
struct Vert { p: Vec3, n: Vec3, uv: [f32; 2], joints: [u16; 4], weights: [f32; 4], node: usize }
#[derive(Clone)]
struct Node { parent: Option<usize>, t: Vec3, r: Quat, s: Vec3, fixed: Option<Mat4> }
struct Channel { node: usize, path: u8, times: Vec<f32>, values: Vec<Vec4>, step: bool }
pub struct Clip { pub name: String, pub seconds: f32, channels: Vec<Channel> }
pub struct Asset { verts: Vec<Vert>, nodes: Vec<Node>, order: Vec<usize>, joints: Vec<(usize, Mat4)>, pub clips: Vec<Clip>, pub texture: Option<Arc<Image>>, center: Vec3, pub extent: Vec3, rest: OnceLock<Arc<Vec<f32>>> }

impl Asset {
    fn new(mut verts: Vec<Vert>, nodes: Vec<Node>, joints: Vec<(usize, Mat4)>, clips: Vec<Clip>, texture: Option<Arc<Image>>) -> Result<Self, String> {
        if verts.is_empty() { return Err("The model has no triangles".into()); }
        // Faces without normals get the one of the triangle.
        for t in verts.chunks_mut(3) { if t.len() == 3 && t.iter().any(|v| v.n == Vec3::ZERO) { let n = (t[1].p - t[0].p).cross(t[2].p - t[0].p).normalize_or_zero(); for v in t { v.n = n; } } }
        // Parents always go before their children; nodes in a cycle are left at the root.
        let mut order = vec![]; let mut done = vec![false; nodes.len()]; let mut kids = vec![vec![]; nodes.len()]; let mut stack = vec![]; for (k, n) in nodes.iter().enumerate() { match n.parent { Some(p) => kids[p].push(k), None => stack.push(k) } }
        while let Some(k) = stack.pop() { if !done[k] { done[k] = true; order.push(k); stack.extend(&kids[k]); } }
        let mut a = Self { verts, nodes, order, joints, clips, texture, center: Vec3::ZERO, extent: Vec3::ONE, rest: OnceLock::new() };
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)); for (p, _) in a.skinned(None, 0.0) { lo = lo.min(p); hi = hi.max(p); }
        if !(lo.is_finite() && hi.is_finite()) { return Err("The model has invalid coordinates".into()); }
        a.center = (lo + hi) / 2.0; a.extent = (hi - lo).max(Vec3::splat(1e-4)); Ok(a)
    }
    fn skinned(&self, clip: Option<&Clip>, time: f32) -> Vec<(Vec3, Vec3)> {
        let mut pose: Vec<Node> = self.nodes.clone();
        if let Some(c) = clip {
            let t = if c.seconds > 0.0 { time.rem_euclid(c.seconds) } else { 0.0 };
            for ch in &c.channels {
                let Some(n) = pose.get_mut(ch.node) else { continue }; let k = ch.times.partition_point(|x| *x <= t); let (a, b) = (k.saturating_sub(1), k.min(ch.times.len().saturating_sub(1)));
                let (Some(x), Some(y)) = (ch.values.get(a), ch.values.get(b)) else { continue }; let span = ch.times[b] - ch.times[a]; let f = if ch.step || span <= 0.0 { 0.0 } else { ((t - ch.times[a]) / span).clamp(0.0, 1.0) };
                n.fixed = None; match ch.path { 0 => n.t = x.truncate().lerp(y.truncate(), f), 1 => n.r = Quat::from_vec4(*x).normalize().slerp(Quat::from_vec4(*y).normalize(), f), _ => n.s = x.truncate().lerp(y.truncate(), f) }
            }
        }
        let mut world = vec![Mat4::IDENTITY; pose.len()]; for &k in &self.order { let n = &pose[k]; let local = n.fixed.unwrap_or_else(|| Mat4::from_scale_rotation_translation(n.s, n.r, n.t)); world[k] = n.parent.map_or(local, |p| world[p] * local); }
        let bones: Vec<Mat4> = self.joints.iter().map(|(n, inv)| world.get(*n).copied().unwrap_or(Mat4::IDENTITY) * *inv).collect();
        self.verts.iter().map(|v| {
            let total: f32 = v.weights.iter().sum();
            let m = if total > 0.0 && !bones.is_empty() { let mut m = Mat4::ZERO; for k in 0..4 { m += bones.get(v.joints[k] as usize).copied().unwrap_or(Mat4::IDENTITY) * (v.weights[k] / total); } m } else { world.get(v.node).copied().unwrap_or(Mat4::IDENTITY) };
            (m.transform_point3(v.p), (Mat3::from_mat4(m) * v.n).normalize_or_zero())
        }).collect()
    }
    /// Triangles in a unit box: position, normal and texture coordinates. `clip` counts from 1; 0 is the rest pose.
    pub fn mesh(&self, clip: u32, time: f32) -> Arc<Vec<f32>> {
        let c = (clip as usize).checked_sub(1).and_then(|k| self.clips.get(k));
        let build = || { let mut o = Vec::with_capacity(self.verts.len() * 8); for ((p, n), v) in self.skinned(c, time).into_iter().zip(&self.verts) { let p = (p - self.center) / self.extent; let n = (n * self.extent).normalize_or_zero(); o.extend([p.x, p.y, p.z, n.x, n.y, n.z, v.uv[0], v.uv[1]]); } Arc::new(o) };
        if c.is_none() { self.rest.get_or_init(build).clone() } else { build() }
    }
}

/// Reads a model, keeping it so that it is only parsed once.
pub fn asset(data: &Arc<Vec<u8>>) -> Option<Arc<Asset>> {
    type Cache = std::collections::HashMap<usize, (Arc<Vec<u8>>, Option<Arc<Asset>>)>;
    thread_local! { static READ: std::cell::RefCell<Cache> = Default::default(); }
    READ.with(|r| { let mut r = r.borrow_mut(); if r.len() > 32 { r.clear(); } r.entry(Arc::as_ptr(data) as usize).or_insert_with(|| (data.clone(), load(data).ok().map(Arc::new))).1.clone() })
}
pub fn load(data: &[u8]) -> Result<Asset, String> { if data.starts_with(b"glTF") { glb(data) } else { obj(data) } }

fn obj(data: &[u8]) -> Result<Asset, String> {
    let text = String::from_utf8_lossy(data); let (mut ps, mut ns, mut ts, mut out) = (vec![], vec![], vec![], vec![]);
    for line in text.lines() {
        let mut w = line.split_whitespace(); let Some(key) = w.next() else { continue };
        let num = |w: &mut std::str::SplitWhitespace| w.next().and_then(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite()).unwrap_or(0.0);
        match key {
            "v" => ps.push(Vec3::new(num(&mut w), num(&mut w), num(&mut w))), "vn" => ns.push(Vec3::new(num(&mut w), num(&mut w), num(&mut w))), "vt" => ts.push([num(&mut w), 1.0 - num(&mut w)]),
            "f" => {
                // Indices start at 1; negative ones count from the end.
                let at = |s: Option<&str>, n: usize| s.and_then(|s| s.parse::<i64>().ok()).and_then(|k| usize::try_from(if k < 0 { n as i64 + k } else { k - 1 }).ok()).filter(|k| *k < n);
                let face: Vec<Vert> = w.filter_map(|c| { let mut f = c.split('/'); let p = ps[at(f.next(), ps.len())?]; let uv = at(f.next(), ts.len()).map_or([0.0; 2], |k| ts[k]); let n = at(f.next(), ns.len()).map_or(Vec3::ZERO, |k| ns[k]); Some(Vert { p, n, uv, ..Default::default() }) }).collect();
                for k in 2..face.len() { if out.len() + 3 > MAX_VERTS { return Err("The model has too many triangles".into()); } out.extend([face[0], face[k - 1], face[k]]); }
            }
            _ => {}
        }
    }
    Asset::new(out, vec![], vec![], vec![], None)
}

struct Gltf<'a> { json: Value, bin: &'a [u8] }
impl Gltf<'_> {
    fn view(&self, k: &Value) -> Option<(&[u8], usize)> { let v = self.json["bufferViews"].get(k.as_u64()? as usize)?; if v["buffer"].as_u64().unwrap_or(0) != 0 { return None; } let a = v["byteOffset"].as_u64().unwrap_or(0) as usize; let n = v["byteLength"].as_u64()? as usize; Some((self.bin.get(a..a.checked_add(n)?)?, v["byteStride"].as_u64().unwrap_or(0) as usize)) }
    /// Values of an accessor, `n` numbers per element.
    fn read(&self, k: &Value) -> Option<(Vec<f32>, usize)> {
        let a = self.json["accessors"].get(k.as_u64()? as usize)?; let (data, stride) = self.view(&a["bufferView"])?; let count = a["count"].as_u64()? as usize; if count > MAX_VERTS * 4 { return None; }
        let n = match a["type"].as_str()? { "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, "VEC4" => 4, "MAT4" => 16, _ => return None };
        let kind = a["componentType"].as_u64()?; let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, 5125 | 5126 => 4, _ => return None }; let normal = a["normalized"].as_bool().unwrap_or(false);
        let stride = if stride == 0 { size * n } else { stride }; let start = a["byteOffset"].as_u64().unwrap_or(0) as usize; let mut out = Vec::with_capacity(count * n);
        for e in 0..count { for c in 0..n { let at = start.checked_add(e.checked_mul(stride)?)?.checked_add(c * size)?; let b = data.get(at..at.checked_add(size)?)?;
            out.push(match kind { 5120 => { let v = b[0] as i8 as f32; if normal { v / 127.0 } else { v } } 5121 => { let v = b[0] as f32; if normal { v / 255.0 } else { v } } 5122 => { let v = i16::from_le_bytes([b[0], b[1]]) as f32; if normal { v / 32767.0 } else { v } } 5123 => { let v = u16::from_le_bytes([b[0], b[1]]) as f32; if normal { v / 65535.0 } else { v } } 5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32, _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) }); } }
        Some((out, n))
    }
}
fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], |a| a) }
fn floats<const N: usize>(v: &Value, or: [f32; N]) -> [f32; N] { let mut o = or; for (k, x) in o.iter_mut().enumerate() { *x = v.get(k).and_then(Value::as_f64).map_or(*x, |f| f as f32); } o }

fn glb(data: &[u8]) -> Result<Asset, String> {
    let bad = || "Damaged .glb file".to_string(); let word = |k: usize| data.get(k..k + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let jn = word(12).ok_or_else(bad)?; let json: Value = serde_json::from_slice(data.get(20..20usize.checked_add(jn).ok_or_else(bad)?).ok_or_else(bad)?).map_err(|e| e.to_string())?;
    let at = 20 + jn; let bin = match word(at) { Some(n) => data.get(at + 8..(at + 8).checked_add(n).ok_or_else(bad)?).ok_or_else(bad)?, None => &[] }; let g = Gltf { json, bin };
    let count = list(&g.json["nodes"]).len(); if count > 10_000 { return Err("The model has too many nodes".into()); }
    let mut nodes: Vec<Node> = list(&g.json["nodes"]).iter().map(|n| { let fixed = n.get("matrix").map(|m| Mat4::from_cols_array(&floats(m, Mat4::IDENTITY.to_cols_array()))); Node { parent: None, t: floats(&n["translation"], [0.0; 3]).into(), r: Quat::from_array(floats(&n["rotation"], [0.0, 0.0, 0.0, 1.0])).normalize(), s: floats(&n["scale"], [1.0; 3]).into(), fixed } }).collect();
    for (p, n) in list(&g.json["nodes"]).iter().enumerate() { for c in list(&n["children"]) { if let Some(c) = c.as_u64().map(|c| c as usize).filter(|c| *c < count && *c != p) { nodes[c].parent = Some(p); } } }
    let (mut out, mut joints, mut texture) = (vec![], vec![], None);
    for (ni, node) in list(&g.json["nodes"]).iter().enumerate() {
        let Some(mesh) = node["mesh"].as_u64().and_then(|m| g.json["meshes"].get(m as usize)) else { continue };
        let mut base = 0;
        if let Some(skin) = node["skin"].as_u64().and_then(|s| g.json["skins"].get(s as usize)) {
            base = joints.len(); let inv = g.read(&skin["inverseBindMatrices"]);
            for (k, j) in list(&skin["joints"]).iter().enumerate().take(1024) { let m = inv.as_ref().and_then(|(v, _)| v.get(k * 16..k * 16 + 16)).map_or(Mat4::IDENTITY, Mat4::from_cols_slice); joints.push((j.as_u64().unwrap_or(0) as usize, m)); }
        }
        for prim in list(&mesh["primitives"]) {
            if prim["mode"].as_u64().unwrap_or(4) != 4 { continue; }
            let a = &prim["attributes"]; let Some((pos, 3)) = g.read(&a["POSITION"]) else { continue };
            let norm = g.read(&a["NORMAL"]); let uv = g.read(&a["TEXCOORD_0"]); let jn = g.read(&a["JOINTS_0"]); let wt = g.read(&a["WEIGHTS_0"]);
            let total = pos.len() / 3; let index: Vec<usize> = match g.read(&prim["indices"]) { Some((v, 1)) => v.into_iter().map(|v| v as usize).collect(), _ => (0..total).collect() };
            if out.len() + index.len() > MAX_VERTS { return Err("The model has too many triangles".into()); }
            let take = |v: &Option<(Vec<f32>, usize)>, k: usize, c: usize| v.as_ref().and_then(|(v, n)| if c < *n { v.get(k * n + c).copied() } else { None }).unwrap_or(0.0);
            for tri in index.chunks_exact(3) { if tri.iter().any(|k| *k >= total) { continue; } for &k in tri {
                let skinned = jn.is_some() && wt.is_some() && node.get("skin").is_some();
                out.push(Vert { p: Vec3::new(pos[k * 3], pos[k * 3 + 1], pos[k * 3 + 2]), n: Vec3::new(take(&norm, k, 0), take(&norm, k, 1), take(&norm, k, 2)), uv: [take(&uv, k, 0), take(&uv, k, 1)], node: ni,
                    joints: std::array::from_fn(|c| if skinned { (base + take(&jn, k, c) as usize).min(u16::MAX as usize) as u16 } else { 0 }), weights: std::array::from_fn(|c| if skinned { take(&wt, k, c).max(0.0) } else { 0.0 }) });
            } }
            if texture.is_none() { texture = prim["material"].as_u64().and_then(|m| g.json["materials"].get(m as usize)).and_then(|m| m["pbrMetallicRoughness"]["baseColorTexture"]["index"].as_u64()).and_then(|t| g.json["textures"].get(t as usize)).and_then(|t| t["source"].as_u64()).and_then(|s| g.json["images"].get(s as usize)).and_then(|i| g.view(&i["bufferView"])).and_then(|(b, _)| picture(b)); }
        }
    }
    let mut clips = vec![];
    for (k, a) in list(&g.json["animations"]).iter().enumerate().take(256) {
        let (mut channels, mut seconds) = (vec![], 0.0f32);
        for c in list(&a["channels"]) {
            let Some(s) = c["sampler"].as_u64().and_then(|s| a["samplers"].get(s as usize)) else { continue };
            let path = match c["target"]["path"].as_str() { Some("translation") => 0, Some("rotation") => 1, Some("scale") => 2, _ => continue };
            let (Some((times, 1)), Some((v, n))) = (g.read(&s["input"]), g.read(&s["output"])) else { continue };
            let mut values: Vec<Vec4> = v.chunks_exact(n).map(|c| Vec4::new(c[0], *c.get(1).unwrap_or(&0.0), *c.get(2).unwrap_or(&0.0), *c.get(3).unwrap_or(&0.0))).collect();
            let mode = s["interpolation"].as_str().unwrap_or("LINEAR"); if mode == "CUBICSPLINE" { values = values.chunks_exact(3).map(|c| c[1]).collect(); }
            if times.is_empty() || values.len() < times.len() { continue; }
            seconds = seconds.max(times.last().copied().unwrap_or(0.0)); channels.push(Channel { node: c["target"]["node"].as_u64().unwrap_or(u64::MAX) as usize, path, times, values, step: mode == "STEP" });
        }
        clips.push(Clip { name: a["name"].as_str().map_or_else(|| format!("Animation {}", k + 1), String::from), seconds, channels });
    }
    Asset::new(out, nodes, joints, clips, texture)
}
fn picture(bytes: &[u8]) -> Option<Arc<Image>> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?; let mut limits = image::Limits::default(); limits.max_image_width = Some(8192); limits.max_image_height = Some(8192); r.limits(limits);
    let i = r.decode().ok()?.into_rgba8(); let (w, h) = i.dimensions(); Some(Arc::new(Image { w, h, px: i.into_raw(), hot: (0, 0), act: (0, 0) }))
}
