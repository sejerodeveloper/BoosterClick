//! Software compositor: images, text and ink effects.
use crate::model::{Image, Ink};
use std::collections::HashMap;

pub struct Canvas { pub w: i32, pub h: i32, pub px: Vec<u8> }
#[derive(Clone, Copy)]
pub struct Paint { pub ink: Ink, pub alpha: f64, pub rgb: [u8; 3], pub shader: Shader, pub sp: f64 }
impl Default for Paint { fn default() -> Self { Self { ink: Ink::Normal, alpha: 1.0, rgb: [255; 3], shader: Shader::None, sp: 0.5 } } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shader { None, Gray, Sepia, Bright, Contrast, Hue, Saturate, Posterize, Noise, Scanlines, Colorize }
pub const SHADERS: [(&str, &str, Shader); 11] = [("", "None", Shader::None), ("gray", "Grayscale", Shader::Gray), ("sepia", "Sepia", Shader::Sepia), ("brightness", "Brightness", Shader::Bright), ("contrast", "Contrast", Shader::Contrast), ("hue", "Hue shift", Shader::Hue), ("saturation", "Saturation", Shader::Saturate), ("posterize", "Posterize", Shader::Posterize), ("noise", "Noise", Shader::Noise), ("scanlines", "Scanlines", Shader::Scanlines), ("silhouette", "Silhouette", Shader::Colorize)];
/// Current id of a filter; also accepts the ids used by the Spanish build.
pub fn shader_id(n: &str) -> Option<&'static str> {
    let n = match n { "gris" => "gray", "brillo" => "brightness", "contraste" => "contrast", "tono" => "hue", "saturar" => "saturation", "posterizar" => "posterize", "ruido" => "noise", "lineas" => "scanlines", "silueta" => "silhouette", n => n };
    SHADERS.iter().find(|s| s.0 == n).map(|s| s.0)
}
pub fn shader(n: &str) -> Shader { shader_id(n).and_then(|n| SHADERS.iter().find(|s| s.0 == n)).map_or(Shader::None, |s| s.2) }

fn apply_shader(s: Shader, p: f64, c: [f64; 3], x: i32, y: i32) -> [f64; 3] {
    let l = c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114;
    match s {
        Shader::None => c, Shader::Gray => c.map(|v| v + (l - v) * p), Shader::Sepia => { let t = [l * 1.07, l * 0.86, l * 0.62]; std::array::from_fn(|i| c[i] + (t[i] - c[i]) * p) }
        Shader::Bright => c.map(|v| v + (p - 0.5) * 510.0), Shader::Contrast => c.map(|v| (v - 127.5) * p * 2.0 + 127.5), Shader::Saturate => c.map(|v| l + (v - l) * p * 2.0),
        Shader::Hue => { let (sn, cs) = (p * std::f64::consts::TAU).sin_cos(); let k = (1.0 - cs) / 3.0; let q = sn * 0.57735; std::array::from_fn(|i| c[i] * (cs + k) + c[(i + 1) % 3] * (k - q) + c[(i + 2) % 3] * (k + q)) }
        Shader::Posterize => { let n = (2.0 + p * 14.0).round() - 1.0; c.map(|v| (v / 255.0 * n).round() / n * 255.0) }
        Shader::Noise => { let h = (x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263)) as u32; let h = (h ^ (h >> 13)).wrapping_mul(1274126177); let n = ((h >> 24) as f64 - 128.0) * p; c.map(|v| v + n) }
        Shader::Scanlines => if y & 1 == 0 { c } else { c.map(|v| v * (1.0 - p)) }, Shader::Colorize => [255.0; 3],
    }
}
impl Canvas {
    pub fn new(w: i32, h: i32) -> Self { let (w, h) = (w.max(1), h.max(1)); Self { w, h, px: vec![255; (w * h * 4) as usize] } }
    pub fn clear(&mut self, c: [u8; 3]) { self.px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[c[0], c[1], c[2], 255])); }
    pub fn get(&self, x: i32, y: i32) -> [u8; 3] { if x < 0 || y < 0 || x >= self.w || y >= self.h { return [0; 3]; } let i = ((y * self.w + x) * 4) as usize; [self.px[i], self.px[i + 1], self.px[i + 2]] }
    #[inline] pub fn blend(&mut self, x: i32, y: i32, s: [u8; 4], p: &Paint) {
        if s[3] == 0 || x < 0 || y < 0 || x >= self.w || y >= self.h { return; }
        let i = ((y * self.w + x) * 4) as usize;
        // Over a 3D scene the canvas starts transparent.
        let da = self.px[i + 3] as f64 / 255.0; if da < 1.0 { let a = s[3] as f64 / 255.0 * p.alpha; let o = a + da * (1.0 - a); if o <= 0.0 { return; } let c = apply_shader(p.shader, p.sp, [s[0] as f64, s[1] as f64, s[2] as f64], x, y); for k in 0..3 { let v = (c[k] * p.rgb[k] as f64 / 255.0).clamp(0.0, 255.0); self.px[i + k] = ((v * a + self.px[i + k] as f64 * da * (1.0 - a)) / o).round() as u8; } self.px[i + 3] = (o * 255.0).round() as u8; return; }
        let d = &mut self.px[i..i + 3];
        let a = s[3] as f64 / 255.0 * p.alpha;
        if p.ink == Ink::Normal && p.shader == Shader::None && p.rgb == [255; 3] && a >= 0.999 { d.copy_from_slice(&s[..3]); return; }
        let mut c = [s[0] as f64, s[1] as f64, s[2] as f64];
        if p.shader != Shader::None { c = apply_shader(p.shader, p.sp, c, x, y); }
        for k in 0..3 { c[k] = (c[k] * p.rgb[k] as f64 / 255.0).clamp(0.0, 255.0); }
        if p.ink == Ink::Mono { let l = c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114; c = [l; 3]; }
        for k in 0..3 {
            let b = d[k] as f64;
            let r = match p.ink { Ink::Normal | Ink::Mono => c[k], Ink::SemiTransparent => (c[k] + b) / 2.0, Ink::Invert => 255.0 - c[k], Ink::Add => (b + c[k]).min(255.0), Ink::Subtract => (b - c[k]).max(0.0), Ink::Xor => (d[k] ^ c[k] as u8) as f64, Ink::And => (d[k] & c[k] as u8) as f64, Ink::Or => (d[k] | c[k] as u8) as f64 };
            d[k] = (b + (r - b) * a).round() as u8;
        }
    }
    /// Draws with the hot spot at (x, y), scale, and angle in degrees (counterclockwise).
    pub fn image(&mut self, im: &Image, x: f64, y: f64, sx: f64, sy: f64, ang: f64, smooth: bool, p: &Paint) {
        if sx == 0.0 || sy == 0.0 { return; }
        if sx == 1.0 && sy == 1.0 && ang == 0.0 {
            let (x0, y0) = (x.round() as i32 - im.hot.0, y.round() as i32 - im.hot.1);
            for v in 0.max(-y0)..(im.h as i32).min(self.h - y0) { for u in 0.max(-x0)..(im.w as i32).min(self.w - x0) { self.blend(x0 + u, y0 + v, im.get(u, v), p); } }
            return;
        }
        let b = bounds(im, x, y, sx, sy, ang); let (sn, cs) = ang.to_radians().sin_cos();
        for py in (b.1.floor() as i32).max(0)..(b.3.ceil() as i32).min(self.h) { for px in (b.0.floor() as i32).max(0)..(b.2.ceil() as i32).min(self.w) {
            let (dx, dy) = (px as f64 + 0.5 - x, py as f64 + 0.5 - y);
            let u = (dx * cs - dy * sn) / sx + im.hot.0 as f64; let v = (dx * sn + dy * cs) / sy + im.hot.1 as f64;
            self.blend(px, py, if smooth { bilinear(im, u - 0.5, v - 0.5) } else { im.get(u.floor() as i32, v.floor() as i32) }, p);
        } }
    }
    pub fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 4], p: &Paint) { for y in y0.max(0)..y1.min(self.h) { for x in x0.max(0)..x1.min(self.w) { self.blend(x, y, c, p); } } }
}
fn bilinear(im: &Image, u: f64, v: f64) -> [u8; 4] {
    let (x, y) = (u.floor(), v.floor()); let (fx, fy) = (u - x, v - y); let mut a = 0.0; let mut c = [0.0; 3];
    for (dx, dy, w) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] { let q = im.get(x as i32 + dx, y as i32 + dy); let k = w * q[3] as f64; a += k; for i in 0..3 { c[i] += q[i] as f64 * k; } }
    if a < 0.5 { [0; 4] } else { [(c[0] / a) as u8, (c[1] / a) as u8, (c[2] / a) as u8, a.round() as u8] }
}
pub fn bounds(im: &Image, x: f64, y: f64, sx: f64, sy: f64, ang: f64) -> (f64, f64, f64, f64) {
    let (l, t) = (-im.hot.0 as f64 * sx, -im.hot.1 as f64 * sy); let (r, b) = (l + im.w as f64 * sx, t + im.h as f64 * sy);
    if ang == 0.0 { return (x + l.min(r), y + t.min(b), x + l.max(r), y + t.max(b)); }
    let (sn, cs) = ang.to_radians().sin_cos(); let q = [(l, t), (r, t), (l, b), (r, b)].map(|(u, v)| (x + u * cs + v * sn, y - u * sn + v * cs));
    (q.iter().map(|p| p.0).fold(f64::MAX, f64::min), q.iter().map(|p| p.1).fold(f64::MAX, f64::min), q.iter().map(|p| p.0).fold(f64::MIN, f64::max), q.iter().map(|p| p.1).fold(f64::MIN, f64::max))
}
/// Samples a pixel of a transformed image in frame coordinates.
pub fn sample(im: &Image, x: f64, y: f64, sx: f64, sy: f64, ang: f64, px: i32, py: i32) -> [u8; 4] {
    if sx == 1.0 && sy == 1.0 && ang == 0.0 { return im.get(px - x.round() as i32 + im.hot.0, py - y.round() as i32 + im.hot.1); }
    if sx == 0.0 || sy == 0.0 { return [0; 4]; }
    let (sn, cs) = ang.to_radians().sin_cos(); let (dx, dy) = (px as f64 + 0.5 - x, py as f64 + 0.5 - y);
    im.get(((dx * cs - dy * sn) / sx + im.hot.0 as f64).floor() as i32, ((dx * sn + dy * cs) / sy + im.hot.1 as f64).floor() as i32)
}
fn over(im: &mut Image, x: i32, y: i32, c: [u8; 4]) {
    if c[3] == 255 { im.set(x, y, c); return; } if c[3] == 0 { return; }
    let d = im.get(x, y); let (sa, da) = (c[3] as f64 / 255.0, d[3] as f64 / 255.0); let a = sa + da * (1.0 - sa);
    let mut r = [0; 4]; for i in 0..3 { r[i] = ((c[i] as f64 * sa + d[i] as f64 * da * (1.0 - sa)) / a).round() as u8; } r[3] = (a * 255.0).round() as u8; im.set(x, y, r);
}
pub fn line(im: &mut Image, x0: f64, y0: f64, x1: f64, y1: f64, c: [u8; 4], t: f64) {
    let r = (t / 2.0).max(0.5); let (dx, dy) = (x1 - x0, y1 - y0); let l2 = dx * dx + dy * dy;
    let (a, b) = ((x0.min(x1) - r).floor().max(0.0) as i32, (x0.max(x1) + r).ceil().min(im.w as f64) as i32); let (e, f) = ((y0.min(y1) - r).floor().max(0.0) as i32, (y0.max(y1) + r).ceil().min(im.h as f64) as i32);
    for y in e..=f { for x in a..=b { let (px, py) = (x as f64 - x0, y as f64 - y0); let k = if l2 == 0.0 { 0.0 } else { ((px * dx + py * dy) / l2).clamp(0.0, 1.0) }; if (px - k * dx).hypot(py - k * dy) <= r { im.set(x, y, c); } } }
}
pub fn rect(im: &mut Image, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) { for j in y.max(0)..(y.saturating_add(h)).min(im.h as i32) { for i in x.max(0)..(x.saturating_add(w)).min(im.w as i32) { im.set(i, j, c); } } }
pub fn ellipse(im: &mut Image, x: f64, y: f64, w: f64, h: f64, c: [u8; 4], border: Option<f64>) {
    if w <= 0.0 || h <= 0.0 { return; } let (rx, ry) = (w / 2.0, h / 2.0);
    for j in y.max(0.0) as i32..((y + h).ceil().min(im.h as f64)) as i32 { for i in x.max(0.0) as i32..((x + w).ceil().min(im.w as f64)) as i32 {
        let (dx, dy) = (i as f64 + 0.5 - x - rx, j as f64 + 0.5 - y - ry); let inside = |a: f64, b: f64| a > 0.0 && b > 0.0 && (dx / a).powi(2) + (dy / b).powi(2) <= 1.0;
        if inside(rx, ry) && border.map_or(true, |t| !inside(rx - t, ry - t)) { im.set(i, j, c); }
    } }
}
pub fn flood(im: &mut Image, x: i32, y: i32, c: [u8; 4], tol: i32) {
    if x < 0 || y < 0 || x >= im.w as i32 || y >= im.h as i32 { return; } let t = im.get(x, y); let mut seen = vec![false; (im.w * im.h) as usize]; let mut st = vec![(x, y)];
    while let Some((x, y)) = st.pop() { if x < 0 || y < 0 || x >= im.w as i32 || y >= im.h as i32 { continue; } let k = (y as u32 * im.w + x as u32) as usize; if seen[k] { continue; } seen[k] = true;
        let q = im.get(x, y); if (0..4).any(|i| (q[i] as i32 - t[i] as i32).abs() > tol) { continue; } im.set(x, y, c); st.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]); }
}
pub fn resize(im: &Image, w: u32, h: u32, smooth: bool) -> Image {
    let mut o = Image::new(w, h); let (kx, ky) = (im.w as f64 / o.w as f64, im.h as f64 / o.h as f64);
    for y in 0..o.h as i32 { for x in 0..o.w as i32 { let (u, v) = ((x as f64 + 0.5) * kx, (y as f64 + 0.5) * ky); o.set(x, y, if smooth { bilinear(im, (u - 0.5).clamp(0.0, im.w as f64 - 1.0), (v - 0.5).clamp(0.0, im.h as f64 - 1.0)) } else { im.get(u as i32, v as i32) }); } }
    o.hot = ((im.hot.0 as f64 / kx) as i32, (im.hot.1 as f64 / ky) as i32); o.act = ((im.act.0 as f64 / kx) as i32, (im.act.1 as f64 / ky) as i32); o
}
pub fn flipped(im: &Image, h: bool) -> Image { let mut o = im.clone(); let (w, hh) = (im.w as i32, im.h as i32); for y in 0..hh { for x in 0..w { o.set(x, y, if h { im.get(w - 1 - x, y) } else { im.get(x, hh - 1 - y) }); } } if h { o.hot.0 = w - 1 - im.hot.0; o.act.0 = w - 1 - im.act.0 } else { o.hot.1 = hh - 1 - im.hot.1; o.act.1 = hh - 1 - im.act.1 } o }
pub fn rotated(im: &Image, ang: f64) -> Image {
    let c = Image { hot: (0, 0), ..im.clone() }; let b = bounds(&c, 0.0, 0.0, 1.0, 1.0, ang); let (w, h) = ((b.2 - b.0 - 0.001).ceil() as u32, (b.3 - b.1 - 0.001).ceil() as u32); let mut o = Image::new(w, h); let (sn, cs) = ang.to_radians().sin_cos();
    for y in 0..h as i32 { for x in 0..w as i32 { let (dx, dy) = (x as f64 + 0.5 + b.0, y as f64 + 0.5 + b.1); o.set(x, y, im.get((dx * cs - dy * sn).floor() as i32, (dx * sn + dy * cs).floor() as i32)); } }
    let f = |p: (i32, i32)| { let (u, v) = (p.0 as f64 + 0.5, p.1 as f64 + 0.5); ((u * cs + v * sn - b.0).floor() as i32, (-u * sn + v * cs - b.1).floor() as i32) }; o.hot = f(im.hot); o.act = f(im.act); o
}

pub struct Fonts { map: HashMap<(String, bool, bool), Option<std::rc::Rc<fontdue::Font>>>, base: std::rc::Rc<fontdue::Font>, glyphs: HashMap<(usize, char, u32), std::rc::Rc<(fontdue::Metrics, Vec<u8>)>> }
#[derive(Clone, Copy, Debug)]
pub struct TextStyle<'a> { pub font: &'a str, pub size: f64, pub bold: bool, pub italic: bool, pub color: [u8; 3], pub h: i32, pub v: i32 }
impl Default for Fonts { fn default() -> Self { Self::new() } }
impl Fonts {
    pub fn new() -> Self { Self { map: HashMap::new(), glyphs: HashMap::new(), base: std::rc::Rc::new(fontdue::Font::from_bytes(epaint_default_fonts::UBUNTU_LIGHT, Default::default()).expect("bundled font")) } }
    /// Installed font files: visible name (without extension).
    pub fn installed() -> Vec<String> { let mut v: Vec<String> = font_paths().iter().filter_map(|p| { matches!(p.extension()?.to_str()?.to_lowercase().as_str(), "ttf" | "otf").then(|| p.file_stem()?.to_str().map(String::from)).flatten() }).collect(); v.sort(); v.dedup(); v }
    fn get(&mut self, s: &TextStyle) -> std::rc::Rc<fontdue::Font> {
        let f = self.map.entry((s.font.into(), s.bold, s.italic)).or_insert_with(|| {
            // With no font chosen, bold and italic use Arial if it is installed.
            let base = if s.font.is_empty() { if s.bold || s.italic { "arial" } else { return None } } else { s.font };
            if base.contains(['/', '\\']) { return None; }
            let suf: &[&str] = match (s.bold, s.italic) { (true, true) => &["bi", "z", ""], (true, false) => &["bd", "b", ""], (false, true) => &["i", ""], _ => &[""] };
            suf.iter().flat_map(|x| [format!("{base}{x}.ttf"), format!("{base}{x}.otf")]).find_map(|n| fontdue::Font::from_bytes(read_font(&n)?, Default::default()).ok()).map(std::rc::Rc::new)
        });
        f.clone().unwrap_or_else(|| self.base.clone())
    }
    pub fn wrap(&mut self, t: &str, w: f64, s: &TextStyle) -> Vec<String> {
        let f = self.get(s); let px = s.size.clamp(1.0, 500.0) as f32; let adv = |x: &str| x.chars().map(|c| f.metrics(c, px).advance_width as f64).sum::<f64>(); let mut out = vec![];
        for l in t.replace('\r', "").split('\n') { let mut cur = String::new(); let mut cw = 0.0;
            for word in l.split_inclusive(' ') { let ww = adv(word); if cw + adv(word.trim_end()) > w && !cur.is_empty() { out.push(std::mem::take(&mut cur)); cw = 0.0; }
                if ww > w && w > px as f64 { for c in word.chars() { let a = f.metrics(c, px).advance_width as f64; if cw + a > w && !cur.is_empty() { out.push(std::mem::take(&mut cur)); cw = 0.0; } cur.push(c); cw += a; } } else { cur += word; cw += ww; } }
            out.push(cur); }
        out
    }
    pub fn measure(&mut self, t: &str, s: &TextStyle) -> (f64, f64) { let f = self.get(s); let px = s.size.clamp(1.0, 500.0) as f32; (t.lines().map(|l| l.chars().map(|c| f.metrics(c, px).advance_width as f64).sum::<f64>()).fold(0.0, f64::max), t.lines().count().max(1) as f64 * self.line_h(s)) }
    pub fn line_h(&mut self, s: &TextStyle) -> f64 { let f = self.get(s); let px = s.size.clamp(1.0, 500.0) as f32; f.horizontal_line_metrics(px).map_or(px as f64 * 1.2, |m| m.new_line_size as f64).ceil() }
    /// Draws wrapped text inside a rectangle of the image.
    pub fn draw(&mut self, im: &mut Image, t: &str, x: f64, y: f64, w: f64, h: f64, s: &TextStyle) {
        let lines = self.wrap(t, w, s); let lh = self.line_h(s); let f = self.get(s); let px = s.size.clamp(1.0, 500.0) as f32; let asc = f.horizontal_line_metrics(px).map_or(px, |m| m.ascent) as f64; let id = std::rc::Rc::as_ptr(&f) as usize;
        let mut cy = y + match s.v { 1 => (h - lh * lines.len() as f64) / 2.0, 2 => h - lh * lines.len() as f64, _ => 0.0 };
        if self.glyphs.len() > 20000 { self.glyphs.clear(); }
        for l in lines {
            if cy + lh >= 0.0 && cy <= im.h as f64 {
                let l = l.trim_end(); let lw: f64 = l.chars().map(|c| f.metrics(c, px).advance_width as f64).sum(); let mut cx = x + match s.h { 1 => (w - lw) / 2.0, 2 => w - lw, _ => 0.0 };
                for c in l.chars() { let g = self.glyphs.entry((id, c, px.to_bits())).or_insert_with(|| std::rc::Rc::new(f.rasterize(c, px))).clone(); let (m, b) = (&g.0, &g.1);
                    let (gx, gy) = ((cx + m.xmin as f64).round() as i32, (cy + asc).round() as i32 - m.height as i32 - m.ymin);
                    for j in 0..m.height { for i in 0..m.width { let a = b[j * m.width + i]; if a > 0 { over(im, gx + i as i32, gy + j as i32, [s.color[0], s.color[1], s.color[2], a]); } } } cx += m.advance_width as f64; }
            }
            cy += lh;
        }
    }
}
/// Every font file installed in the system, looking inside subfolders.
fn font_paths() -> &'static [std::path::PathBuf] { static P: std::sync::OnceLock<Vec<std::path::PathBuf>> = std::sync::OnceLock::new(); P.get_or_init(|| {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()); let mut dirs = if cfg!(windows) { vec![std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts")] } else if cfg!(target_os = "macos") { vec!["/System/Library/Fonts".into(), "/Library/Fonts".into(), home.join("Library/Fonts")] } else { vec!["/usr/share/fonts".into(), "/usr/local/share/fonts".into(), home.join(".local/share/fonts"), home.join(".fonts")] };
    let mut out = vec![]; while let Some(d) = dirs.pop() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let Ok(t) = e.file_type() else { continue }; if t.is_dir() { dirs.push(e.path()); } else { out.push(e.path()); } } } out }) }
type FontFiles = Vec<(String, std::sync::Arc<Vec<u8>>)>;
static EMBEDDED: std::sync::OnceLock<FontFiles> = std::sync::OnceLock::new();
/// Fonts that travel inside an exported game.
pub fn embed_fonts(f: FontFiles) { let _ = EMBEDDED.set(f); }
fn read_font(n: &str) -> Option<Vec<u8>> { if let Some(f) = EMBEDDED.get().and_then(|l| l.iter().find(|f| f.0.eq_ignore_ascii_case(n))) { return Some((*f.1).clone()); } font_paths().iter().find(|p| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(n))).and_then(|p| std::fs::read(p).ok()) }
/// Files of a font and its bold and italic variants.
pub fn font_files(base: &str) -> Vec<(String, Vec<u8>)> { ["", "bi", "z", "bd", "b", "i"].iter().flat_map(|x| [format!("{base}{x}.ttf"), format!("{base}{x}.otf")]).filter_map(|n| read_font(&n).map(|b| (n, b))).collect() }

/// Blends two images for a transition; `t` goes from 0 to 1.
pub fn transition(kind: &str, a: &[u8], b: &[u8], w: i32, h: i32, t: f64, out: &mut Vec<u8>) {
    out.resize(a.len(), 255); if a.len() != b.len() { out.clear(); out.extend_from_slice(b); return; }
    let (fw, fh) = (w as f64, h as f64);
    for y in 0..h { for x in 0..w {
        let i = ((y * w + x) * 4) as usize; let (u, v) = (x as f64 / fw, y as f64 / fh);
        let at = |s: &[u8], x: i32, y: i32| { let k = ((y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) * 4) as usize; [s[k], s[k + 1], s[k + 2]] };
        let pick = |c: bool| if c { at(b, x, y) } else { at(a, x, y) };
        let c = match kind {
            "fade" => std::array::from_fn(|k| (a[i + k] as f64 + (b[i + k] as f64 - a[i + k] as f64) * t) as u8),
            "mosaic" => { let s = (1.0 + (1.0 - (t * 2.0 - 1.0).abs()) * 40.0) as i32; at(if t < 0.5 { a } else { b }, x / s * s, y / s * s) }
            "door" => pick((u - 0.5).abs() * 2.0 < t), "bands" => pick((v * 10.0).fract() < t), "line" => pick(u < t), "square" => pick((u - 0.5).abs().max((v - 0.5).abs()) * 2.0 < t),
            "cells" => { let n = ((x / 16).wrapping_mul(73856093) ^ (y / 16).wrapping_mul(19349663)) as u32; pick((n.wrapping_mul(2654435761) >> 16) as f64 / 65536.0 < t) }
            "zigzag" => { let r = (v * 10.0) as i32; pick(if r % 2 == 0 { u < t } else { 1.0 - u < t }) }
            "push" => { let o = (t * fw) as i32; if x < w - o { at(a, x + o, y) } else { at(b, x - (w - o), y) } }
            "zoom" => { let s = t.max(0.001); let (p, q) = ((u - 0.5) / s + 0.5, (v - 0.5) / s + 0.5); if (0.0..1.0).contains(&p) && (0.0..1.0).contains(&q) { at(b, (p * fw) as i32, (q * fh) as i32) } else { at(a, x, y) } }
            "turn" => pick((v - 0.5).atan2(u - 0.5) / std::f64::consts::TAU + 0.5 < t), _ => at(b, x, y),
        };
        out[i..i + 3].copy_from_slice(&c); out[i + 3] = (a[i + 3] as f64 + (b[i + 3] as f64 - a[i + 3] as f64) * t) as u8;
    } }
}
