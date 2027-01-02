//! 3D scenes: parts, camera math and the OpenGL renderer.
use eframe::glow::{self, HasContext};
pub use glam::{EulerRot, Mat3, Mat4, Quat, Vec3, Vec4};
use serde::{Deserialize, Serialize};

pub const SHAPES: [&str; 11] = ["Block", "Sphere", "Cylinder", "Wedge", "Cone", "Terrain", "Model", "Pyramid", "Torus", "Capsule", "Stairs"];
pub const MATERIALS: [&str; 16] = ["Plastic", "Wood", "Brick", "Grass", "Metal", "Neon", "Checker", "Concrete", "Water", "Glass", "Gold", "Ice", "Lava", "Sand", "Snow", "Fabric"];
pub const WATER: usize = 8;
/// An object placed in a 3D frame. Y points up; angles are in degrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Part3 { pub uid: u32, pub obj: u32, pub name: String, pub pos: [f32; 3], pub rot: [f32; 3], pub size: [f32; 3], pub color: [u8; 3], pub shape: usize, pub material: usize, pub alpha: f32, pub anchored: bool, pub solid: bool, pub bounce: f32, pub texture: u32, pub tile: f32, pub seed: u32, pub hills: f32, pub model: u32, pub clip: u32, pub speed: f32,
    /// `uid` of the part this one is attached to, or 0. A child follows its parent.
    pub parent: u32 }
impl Default for Part3 { fn default() -> Self { Self { uid: 0, obj: 0, name: "Part".into(), pos: [0.0, 1.0, 0.0], rot: [0.0; 3], size: [2.0; 3], color: [163, 162, 165], shape: 0, material: 0, alpha: 1.0, anchored: true, solid: true, bounce: 0.1, texture: 0, tile: 4.0, seed: 1, hills: 4.0, model: 0, clip: 0, speed: 1.0, parent: 0 } } }
impl Part3 {
    pub fn quat(&self) -> Quat { let r = self.rot.map(f32::to_radians); Quat::from_euler(EulerRot::YXZ, r[1], r[0], r[2]) }
    pub fn set_quat(&mut self, q: Quat) { let (y, x, z) = q.to_euler(EulerRot::YXZ); self.rot = [x, y, z].map(f32::to_degrees); }
    pub fn draw(&self) -> Draw { Draw { mesh: (self.shape == TERRAIN).then(|| terrain(self.seed, self.hills)), texture: None, tile: self.tile, shape: self.shape.min(SHAPES.len() - 1), pos: self.pos.into(), rot: self.quat(), size: self.size.into(), color: self.color, alpha: self.alpha, material: self.material } }
    /// Distance along a ray to the box around the part.
    pub fn ray(&self, o: Vec3, d: Vec3) -> Option<f32> {
        let q = self.quat().inverse(); let (o, d) = (q * (o - Vec3::from(self.pos)), q * d); let h = Vec3::from(self.size) / 2.0; let (mut a, mut b) = (0.0f32, f32::MAX);
        for k in 0..3 { if d[k].abs() < 1e-7 { if o[k].abs() > h[k] { return None; } } else { let (t, u) = ((-h[k] - o[k]) / d[k], (h[k] - o[k]) / d[k]); a = a.max(t.min(u)); b = b.min(t.max(u)); } } (a <= b).then_some(a)
    }
}
#[derive(Clone)] pub struct Draw { pub shape: usize, pub pos: Vec3, pub rot: Quat, pub size: Vec3, pub color: [u8; 3], pub alpha: f32, pub material: usize, pub mesh: Option<std::sync::Arc<Vec<f32>>>, pub texture: Option<std::sync::Arc<crate::model::Image>>, pub tile: f32 }
#[derive(Clone)] pub struct Light { pub pos: Vec3, pub color: Vec3, pub range: f32 }
#[derive(Clone, Copy, PartialEq, Debug)] pub struct Cam { pub eye: Vec3, pub at: Vec3, pub fov: f32 }
impl Cam {
    pub fn new(eye: Vec3, at: Vec3) -> Self { Self { eye, at, fov: 60.0 } }
    pub fn matrix(&self, aspect: f32) -> Mat4 { Mat4::perspective_rh_gl(self.fov.clamp(15.0, 120.0).to_radians(), aspect.max(0.01), 0.1, 800.0) * Mat4::look_at_rh(self.eye, self.at, if (self.at - self.eye).normalize_or_zero().y.abs() > 0.999 { -Vec3::Z } else { Vec3::Y }) }
    /// Ray through a point of the view; both coordinates go from 0 to 1, from the top left.
    pub fn ray(&self, x: f32, y: f32, aspect: f32) -> (Vec3, Vec3) { let m = self.matrix(aspect).inverse(); let p = m.project_point3(Vec3::new(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.5)); (self.eye, (p - self.eye).normalize_or_zero()) }
    pub fn project(&self, p: Vec3, aspect: f32) -> Option<(f32, f32)> { let v = self.matrix(aspect) * p.extend(1.0); (v.w > 0.05).then(|| ((v.x / v.w + 1.0) / 2.0, (1.0 - v.y / v.w) / 2.0)) }
}
#[derive(Clone)] pub struct Scene { pub cam: Cam, pub sky: [u8; 3], pub fog: f32, pub draws: Vec<Draw>, pub lights: Vec<Light>, pub env: Env }
/// Sun, clouds and shadows of a scene.
#[derive(Clone, Copy, PartialEq, Debug)] pub struct Env { pub sun: Vec3, pub sun_color: Vec3, pub ambient: f32, pub clouds: f32, pub shadows: bool, pub day: f32, pub time: f32 }
impl Default for Env { fn default() -> Self { Self { sun: Vec3::new(0.5, 1.0, 0.35).normalize(), sun_color: Vec3::new(1.0, 0.95, 0.85), ambient: 1.0, clouds: 0.35, shadows: true, day: 1.0, time: 0.0 } } }
impl Env {
    /// The sun at an hour of the day; before 6 and after 18 it is night.
    pub fn at_hour(hour: f32, color: [u8; 3]) -> Self {
        let a = (hour.rem_euclid(24.0) - 6.0) / 12.0 * std::f32::consts::PI; let h = a.sin(); let night = h < 0.0;
        let sun = if night { Vec3::new(-0.4, 0.7, 0.35) } else { Vec3::new(a.cos() * 0.9, h.max(0.12), 0.35) }.normalize();
        let tint = Vec3::from(color.map(|c| c as f32 / 255.0)); let low = Vec3::new(1.0, 0.55, 0.3);
        let sun_color = if night { Vec3::new(0.18, 0.24, 0.4) } else { low.lerp(tint, (h * 2.0).min(1.0)) };
        Self { sun, sun_color, day: if night { 0.12 } else { (h * 2.5 + 0.2).min(1.0) }, ..Default::default() }
    }
}

pub const TERRAIN: usize = 5;
pub const MODEL: usize = 6;
/// Hills in a unit box, as position, normal and texture coordinates per vertex. Kept so it is built once.
pub fn terrain(seed: u32, hills: f32) -> std::sync::Arc<Vec<f32>> {
    thread_local! { static MADE: std::cell::RefCell<std::collections::HashMap<(u32, u32), std::sync::Arc<Vec<f32>>>> = Default::default(); }
    let hills = hills.clamp(0.5, 16.0);
    MADE.with(|m| { let mut m = m.borrow_mut(); if m.len() > 64 { m.clear(); } m.entry((seed, hills.to_bits())).or_insert_with(|| {
        const N: usize = 48; let shift = (seed % 10_000) as f64 * 17.31;
        let height = |x: f32, z: f32| { let (x, z) = (x as f64 * hills as f64 + shift, z as f64 * hills as f64 + shift * 0.7); (crate::expr::noise(x, z) * 0.75 + crate::expr::noise(x * 3.1, z * 3.1) * 0.25) as f32 - 0.5 };
        let at = |i: usize, j: usize| { let (u, v) = (i as f32 / N as f32, j as f32 / N as f32); let (x, z) = (u - 0.5, v - 0.5); let e = 1.0 / N as f32; let n = Vec3::new(height(x - e, z) - height(x + e, z), 2.0 * e, height(x, z - e) - height(x, z + e)).normalize(); [x, height(x, z).clamp(-0.5, 0.5), z, n.x, n.y, n.z, u, v] };
        let mut o = Vec::with_capacity(N * N * 48); for i in 0..N { for j in 0..N { for (a, b) in [(0, 0), (0, 1), (1, 1), (0, 0), (1, 1), (1, 0)] { o.extend(at(i + a, j + b)); } } }
        std::sync::Arc::new(o) }).clone() })
}

/// Unit shape as triangles: position and normal of every vertex.
pub fn mesh(shape: usize) -> Vec<f32> {
    let mut o = vec![]; let mut tri = |p: [Vec3; 3], n: Option<[Vec3; 3]>| { let f = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero(); let n = n.unwrap_or([f; 3]); for k in 0..3 { o.extend(p[k].to_array()); o.extend(n[k].to_array()); } };
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z); let n = 32; let ring = |i: usize| { let a = i as f32 / n as f32 * std::f32::consts::TAU; (a.cos(), a.sin()) };
    match shape {
        1 => { let p = |i: usize, j: usize| { let (c, s) = ring(i); let a = j as f32 / 16.0 * std::f32::consts::PI; v(c * a.sin(), a.cos(), s * a.sin()) }; for i in 0..n { for j in 0..16 { let q = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]; for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] { tri(t.map(|x| x * 0.5), Some(t)); } } } }
        2 | 4 => for i in 0..n { let ((a, b), (c, d)) = (ring(i), ring(i + 1)); let top = if shape == 4 { 0.0 } else { 0.5 }; let up = if shape == 4 { 0.5 } else { 0.0 }; let (n0, n1) = (v(a, up, b).normalize(), v(c, up, d).normalize()); let (p, q, r, s) = (v(a * 0.5, -0.5, b * 0.5), v(c * 0.5, -0.5, d * 0.5), v(c * top, 0.5, d * top), v(a * top, 0.5, b * top)); tri([p, r, q], Some([n0, n1, n1])); tri([p, s, r], Some([n0, n0, n1])); tri([v(0.0, -0.5, 0.0), p, q], None); if shape == 2 { tri([v(0.0, 0.5, 0.0), r, s], None); } },
        7 => { let (h, top) = (0.5, v(0.0, 0.5, 0.0)); let c = [v(-h, -h, -h), v(h, -h, -h), v(h, -h, h), v(-h, -h, h)]; tri([c[0], c[1], c[2]], None); tri([c[0], c[2], c[3]], None); for i in 0..4 { tri([c[(i + 1) % 4], c[i], top], None); } }
        8 => { let p = |i: usize, j: usize| { let (c, s) = ring(i); let (k, l) = ring(j * 2); (v(c * (0.35 + 0.15 * k), 0.5 * l, s * (0.35 + 0.15 * k)), v(c * k / 0.15, l / 0.5, s * k / 0.15).normalize()) }; for i in 0..n { for j in 0..16 { let q = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]; for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] { tri(t.map(|x| x.0), Some(t.map(|x| x.1))); } } } }
        9 => { let p = |i: usize, j: usize, up: f32| { let (c, s) = ring(i); let a = j as f32 / 16.0 * std::f32::consts::PI; (v(c * a.sin() * 0.5, a.cos() * 0.25 + up, s * a.sin() * 0.5), v(c * a.sin() / 0.5, a.cos() / 0.25, s * a.sin() / 0.5).normalize()) }; for i in 0..n { for j in 0..16 { let up = if j < 8 { 0.25 } else { -0.25 }; let q = [p(i, j, up), p(i + 1, j, up), p(i + 1, j + 1, up), p(i, j + 1, up)]; for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] { tri(t.map(|x| x.0), Some(t.map(|x| x.1))); } } let q = [p(i, 8, 0.25).0, p(i + 1, 8, 0.25).0, p(i + 1, 8, -0.25).0, p(i, 8, -0.25).0]; let (a, b) = (p(i, 8, 0.0).1, p(i + 1, 8, 0.0).1); tri([q[0], q[1], q[2]], Some([a, b, b])); tri([q[0], q[2], q[3]], Some([a, b, a])); } }
        10 => for k in 0..5 { let (x, y0, y1, z0, z1) = (0.5, -0.5, -0.5 + (k + 1) as f32 * 0.2, 0.5 - (k + 1) as f32 * 0.2, 0.5 - k as f32 * 0.2); let c = [v(-x, y0, z0), v(x, y0, z0), v(x, y0, z1), v(-x, y0, z1), v(-x, y1, z0), v(x, y1, z0), v(x, y1, z1), v(-x, y1, z1)]; for f in [[0, 1, 2, 3], [4, 7, 6, 5], [3, 2, 6, 7], [1, 0, 4, 5], [2, 1, 5, 6], [0, 3, 7, 4]] { tri([c[f[0]], c[f[1]], c[f[2]]], None); tri([c[f[0]], c[f[2]], c[f[3]]], None); } },
        _ => { let h = 0.5; let mut quad = |a, b, c, d| { tri([a, b, c], None); tri([a, c, d], None); };
            quad(v(-h, -h, -h), v(h, -h, -h), v(h, -h, h), v(-h, -h, h)); quad(v(-h, -h, -h), v(-h, h, -h), v(h, h, -h), v(h, -h, -h));
            if shape == 3 { quad(v(-h, -h, h), v(h, -h, h), v(h, h, -h), v(-h, h, -h)); tri([v(h, -h, -h), v(h, h, -h), v(h, -h, h)], None); tri([v(-h, -h, -h), v(-h, -h, h), v(-h, h, -h)], None); }
            else { quad(v(-h, h, -h), v(-h, h, h), v(h, h, h), v(h, h, -h)); quad(v(-h, -h, h), v(h, -h, h), v(h, h, h), v(-h, h, h)); quad(v(h, -h, -h), v(h, h, -h), v(h, h, h), v(h, -h, h)); quad(v(-h, -h, -h), v(-h, -h, h), v(-h, h, h), v(-h, h, -h)); } }
    }
    o
}

const VS: &str = "layout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in vec2 t; out vec2 tc; uniform mat4 vp, model, sunvp; uniform vec3 size; out vec3 w, nn, lp, ln; out vec4 sp; void main(){ vec4 q=model*vec4(p,1.); w=q.xyz; nn=mat3(model)*(n/(size*size)); lp=p*size; ln=n; tc=t; sp=sunvp*q; gl_Position=vp*q; }";
/// Colour of the sky in a direction: gradient, sun disc and drifting clouds. Shared by the background and reflections.
const SKY: &str = "uniform vec3 sky, sundir, suncol; uniform float clouds, day, time;
float h(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5);} float ns(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
vec3 horizon(){return pow(mix(sky,vec3(1.),.35),vec3(2.2))*day;}
vec3 skycol(vec3 d){ float u=clamp(d.y,0.,1.); vec3 c=mix(horizon(),pow(sky*vec3(.62,.72,.92),vec3(2.2))*day,pow(u,.55));
 float s=max(dot(d,sundir),0.); c+=suncol*(pow(s,900.)*6.+pow(s,8.)*.18)*max(day,.4);
 if(day<.3){float st=h(floor(d.xz/(d.y+.2)*220.)); c+=vec3(step(.997,st))*u;}
 if(clouds>0.&&d.y>0.02){vec2 q=d.xz/(d.y+.12)*1.6+vec2(time*.012,0.); float f=ns(q)*.55+ns(q*2.3)*.3+ns(q*5.1)*.15; float k=smoothstep(1.-clouds*.85,1.25-clouds*.6,f)*smoothstep(0.,.18,d.y); c=mix(c,mix(horizon(),vec3(1.)*day,.6)+suncol*.08,k);} return c; }";
const FILM: &str = "vec3 film(vec3 r){ r*=.85; r=clamp((r*(2.51*r+.03))/(r*(2.43*r+.59)+.14),0.,1.); return pow(r,vec3(1./2.2)); }";
const SKY_VS: &str = "out vec2 q; void main(){ q=vec2(float((gl_VertexID<<1)&2),float(gl_VertexID&2))*2.-1.; gl_Position=vec4(q,0.,1.); }";
const SKY_FS: &str = "in vec2 q; out vec4 o; uniform mat4 ivp; uniform vec3 eye; void main(){ vec4 p=ivp*vec4(q,.5,1.); o=vec4(film(skycol(normalize(p.xyz/p.w-eye))),1.); }";
const FS: &str = "in vec3 w, nn, lp, ln; in vec4 sp; out vec4 o; uniform vec4 color; uniform vec3 eye; uniform float fog, ambient; uniform int mat, nl, shadows; uniform sampler2D sh, tx; uniform int textured; uniform float tile; in vec2 tc; uniform vec4 lpos[8]; uniform vec3 lcol[8];
void main(){ vec3 N=normalize(nn), V=normalize(eye-w), S=sundir; vec3 a=abs(ln); vec2 u=a.y>a.x&&a.y>a.z?lp.xz:(a.x>a.z?lp.zy:lp.xy); vec3 c=pow(color.rgb,vec3(2.2)); float gl=.25, shine=40., mirror=0., alpha=color.a; vec3 glow=vec3(0.);
 if(textured>0){vec2 q=textured==2?tc:vec2(u.x,-u.y)/max(tile,.01); vec4 k=texture(tx,q); c=mix(c,pow(k.rgb,vec3(2.2)),k.a);}
 if(mat==1){c*=.7+.4*ns(vec2(u.x*1.5+ns(u*3.),u.y*14.));gl=.1;} else if(mat==2){vec2 b=u*vec2(1.,2.);b.x+=.5*mod(floor(b.y),2.);vec2 f=fract(b);c=(f.x<.05||f.y<.1)?vec3(.45):c*(.75+.35*h(floor(b)));gl=.05;} else if(mat==3){c*=.6+.4*ns(u*3.)+.35*ns(u*25.);gl=0.;} else if(mat==4){c*=.8+.2*ns(vec2(u.x*2.,u.y*60.));gl=1.;mirror=.35;} else if(mat==6){c*=mod(floor(u.x*.5)+floor(u.y*.5),2.)<1.?.65:1.;} else if(mat==7){c*=.75+.2*ns(u*2.)+.15*ns(u*40.);gl=.03;}
 else if(mat==8){vec2 p=w.xz*.9; float e=.15; float f0=ns(p+time*.6)+ns(p*2.3-time*.9)*.5, fx=ns(p+vec2(e,0.)+time*.6)+ns((p+vec2(e,0.))*2.3-time*.9)*.5, fz=ns(p+vec2(0.,e)+time*.6)+ns((p+vec2(0.,e))*2.3-time*.9)*.5; N=normalize(N+vec3(f0-fx,0.,f0-fz)*.9); gl=1.6;shine=160.;mirror=.25+.6*pow(1.-max(dot(N,V),0.),3.);alpha=min(alpha,.72);}
 else if(mat==9){gl=1.5;shine=200.;mirror=.15+.8*pow(1.-max(dot(N,V),0.),4.);alpha=min(alpha,.35+mirror*.5);} else if(mat==10){c*=vec3(1.15,.95,.55);gl=1.8;shine=60.;mirror=.4;} else if(mat==11){c=mix(c,vec3(.5,.7,.9),.4+.2*ns(u*4.));gl=1.2;shine=90.;mirror=.2;} else if(mat==12){float f=ns(u*1.5+time*.35)*.6+ns(u*4.-time*.5)*.4; glow=mix(c*.25,vec3(2.4,1.,.12),smoothstep(.38,.75,f));c*=.15;gl=0.;} else if(mat==13){c*=.85+.2*ns(u*50.)+.08*sin(u.x*7.+ns(u*2.)*4.);gl=.02;} else if(mat==14){c=mix(c,vec3(.85,.89,.95),.75)*(.93+.07*ns(u*20.));gl=.3;shine=20.;} else if(mat==15){c*=.75+.25*abs(sin(u.x*40.)*sin(u.y*40.))+.15*ns(u*8.);gl=0.;}
 float lit=1.; vec3 q=sp.xyz/sp.w*.5+.5; if(shadows>0&&q.x>0.&&q.x<1.&&q.y>0.&&q.y<1.&&q.z<1.){lit=0.; float r0=h(w.xz*91.)*6.283; for(int i=0;i<16;i++){float r=sqrt((float(i)+.5)/16.)*2.2, t=float(i)*2.39996+r0; lit+=texture(sh,q.xy+vec2(cos(t),sin(t))*r/3072.).r<q.z-.0015?0.:1.;} lit/=16.;}
 float d=max(dot(N,S),0.)*lit; vec3 amb=mix(vec3(.2,.18,.16),horizon()*.5+pow(sky,vec3(2.2))*.25+.1,N.y*.5+.5)*ambient*mix(.35,1.,day); vec3 L=suncol*1.75*d+amb; vec3 r=c*L+suncol*gl*d*pow(max(dot(N,normalize(S+V)),0.),shine)+glow;
 r+=horizon()*pow(1.-max(dot(N,V),0.),3.)*.16*ambient; if(mirror>0.) r=mix(r,skycol(reflect(-V,N))*(mat==10?c*1.6:vec3(1.)),mirror);
 for(int i=0;i<nl;i++){vec3 t=lpos[i].xyz-w;float k=max(1.-length(t)/lpos[i].w,0.);r+=c*lcol[i]*max(dot(N,normalize(t)),0.)*k*k*4.;} if(mat==5) r=c*2.4;
 r=mix(r,skycol(normalize(vec3(-V.x,max(-V.y,0.)*.3,-V.z))),fog<=0.?0.:clamp(1.-exp(-pow(length(eye-w)/fog,2.)),0.,1.)); o=vec4(film(r)*alpha,alpha); }";
struct Gpu { prog: glow::Program, back: glow::Program, empty: glow::VertexArray, meshes: Vec<(glow::VertexArray, i32)>, made: std::collections::HashMap<usize, (std::sync::Arc<Vec<f32>>, glow::VertexArray, glow::Buffer, i32)>, images: std::collections::HashMap<usize, (std::sync::Arc<crate::model::Image>, glow::Texture)>, fbo: glow::Framebuffer, tex: glow::Texture }
impl Gpu {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let es = gl.version().is_embedded; let head = if es { "#version 300 es\nprecision highp float; precision highp int; precision highp sampler2D;\n" } else { "#version 330 core\n" };
        let build = |vs: &str, fs: &str| -> Result<glow::Program, String> { let prog = gl.create_program()?; for (k, s) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] { let h = gl.create_shader(k)?; gl.shader_source(h, &format!("{head}{s}")); gl.compile_shader(h); if !gl.get_shader_compile_status(h) { return Err(gl.get_shader_info_log(h)); } gl.attach_shader(prog, h); } gl.link_program(prog); if !gl.get_program_link_status(prog) { return Err(gl.get_program_info_log(prog)); } Ok(prog) };
        let prog = build(VS, &format!("{SKY}\n{FILM}\n{FS}"))?; let back = build(SKY_VS, &format!("{SKY}\n{FILM}\n{SKY_FS}"))?; let empty = gl.create_vertex_array()?;
        let mut meshes = vec![]; for s in 0..SHAPES.len() { let m = mesh(s); let a = gl.create_vertex_array()?; gl.bind_vertex_array(Some(a)); let b = gl.create_buffer()?; gl.bind_buffer(glow::ARRAY_BUFFER, Some(b)); let bytes: Vec<u8> = m.iter().flat_map(|f| f.to_ne_bytes()).collect(); gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW); for k in 0..2 { gl.enable_vertex_attrib_array(k); gl.vertex_attrib_pointer_f32(k, 3, glow::FLOAT, false, 24, k as i32 * 12); } meshes.push((a, m.len() as i32 / 6)); }
        let tex = gl.create_texture()?; gl.bind_texture(glow::TEXTURE_2D, Some(tex)); gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::DEPTH_COMPONENT24 as i32, 3072, 3072, 0, glow::DEPTH_COMPONENT, glow::UNSIGNED_INT, glow::PixelUnpackData::Slice(None)); for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::NEAREST), (glow::TEXTURE_MAG_FILTER, glow::NEAREST), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] { gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32); }
        let fbo = gl.create_framebuffer()?; gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo)); gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::TEXTURE_2D, Some(tex), 0); gl.draw_buffers(&[glow::NONE]); gl.read_buffer(glow::NONE);
        Ok(Self { prog, back, empty, meshes, fbo, tex, made: Default::default(), images: Default::default() })
    }
    /// Uploads the meshes and textures of the scene that are not on the card yet.
    unsafe fn upload(&mut self, gl: &glow::Context, s: &Scene) {
        // Animated meshes are new in every frame: drop the ones nobody else holds.
        let old: Vec<usize> = self.made.iter().filter(|(_, m)| std::sync::Arc::strong_count(&m.0) == 1).map(|(k, _)| *k).collect(); for k in old { if let Some((_, a, b, _)) = self.made.remove(&k) { gl.delete_vertex_array(a); gl.delete_buffer(b); } }
        if self.images.len() > 128 { for (_, (_, t)) in self.images.drain() { gl.delete_texture(t); } }
        for d in &s.draws {
            if let Some(m) = &d.mesh { let key = std::sync::Arc::as_ptr(m) as usize; if !self.made.contains_key(&key) { let (Ok(a), Ok(b)) = (gl.create_vertex_array(), gl.create_buffer()) else { continue }; gl.bind_vertex_array(Some(a)); gl.bind_buffer(glow::ARRAY_BUFFER, Some(b)); let bytes: Vec<u8> = m.iter().flat_map(|f| f.to_ne_bytes()).collect(); gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW); for (k, n, at) in [(0, 3, 0), (1, 3, 12), (2, 2, 24)] { gl.enable_vertex_attrib_array(k); gl.vertex_attrib_pointer_f32(k, n, glow::FLOAT, false, 32, at); } self.made.insert(key, (m.clone(), a, b, m.len() as i32 / 8)); } }
            if let Some(i) = &d.texture { let key = std::sync::Arc::as_ptr(i) as usize; if !self.images.contains_key(&key) { let Ok(t) = gl.create_texture() else { continue }; gl.bind_texture(glow::TEXTURE_2D, Some(t)); gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, i.w as i32, i.h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&i.px))); gl.generate_mipmap(glow::TEXTURE_2D); for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::REPEAT), (glow::TEXTURE_WRAP_T, glow::REPEAT)] { gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32); } self.images.insert(key, (i.clone(), t)); } }
        }
        gl.bind_vertex_array(None); gl.bind_buffer(glow::ARRAY_BUFFER, None);
    }
    unsafe fn draw(&self, gl: &glow::Context, s: &Scene, info: &eframe::egui::PaintCallbackInfo, target: Option<glow::Framebuffer>) {
        let u = |n: &str| gl.get_uniform_location(self.prog, n); let m4 = |n: &str, m: Mat4| gl.uniform_matrix_4_f32_slice(u(n).as_ref(), false, &m.to_cols_array());
        let (vp, clip) = (info.viewport_in_pixels(), info.clip_rect_in_pixels()); let sky = s.sky.map(|c| c as f32 / 255.0);
        gl.use_program(Some(self.prog)); gl.uniform_1_i32(u("tx").as_ref(), 1); gl.enable(glow::DEPTH_TEST); gl.depth_func(glow::LEQUAL); gl.depth_mask(true); gl.disable(glow::CULL_FACE); gl.active_texture(glow::TEXTURE0);
        let dir = (s.cam.at - s.cam.eye).normalize_or_zero(); let c = ((s.cam.eye + dir * 25.0) / 4.0).round() * 4.0; let sun = Mat4::orthographic_rh_gl(-50.0, 50.0, -50.0, 50.0, 1.0, 300.0) * Mat4::look_at_rh(c + s.env.sun * 150.0, c, Vec3::Y);
        let one = |d: &Draw| { m4("model", Mat4::from_scale_rotation_translation(d.size, d.rot, d.pos)); gl.uniform_3_f32(u("size").as_ref(), d.size.x, d.size.y, d.size.z); let k = d.color.map(|c| c as f32 / 255.0); gl.uniform_4_f32(u("color").as_ref(), k[0], k[1], k[2], d.alpha); gl.uniform_1_i32(u("mat").as_ref(), d.material as i32); let image = d.texture.as_ref().and_then(|i| self.images.get(&(std::sync::Arc::as_ptr(i) as usize))); gl.uniform_1_i32(u("textured").as_ref(), if image.is_none() { 0 } else if d.mesh.is_some() && d.shape != TERRAIN { 2 } else { 1 }); gl.uniform_1_f32(u("tile").as_ref(), d.tile); if let Some((_, t)) = image { gl.active_texture(glow::TEXTURE1); gl.bind_texture(glow::TEXTURE_2D, Some(*t)); gl.active_texture(glow::TEXTURE0); } let m = d.mesh.as_ref().and_then(|m| self.made.get(&(std::sync::Arc::as_ptr(m) as usize))).map_or_else(|| self.meshes[d.shape.min(SHAPES.len() - 1)], |m| (m.1, m.3)); gl.bind_vertex_array(Some(m.0)); gl.draw_arrays(glow::TRIANGLES, 0, m.1); };
        gl.disable(glow::SCISSOR_TEST); gl.bind_texture(glow::TEXTURE_2D, None); gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo)); gl.viewport(0, 0, 3072, 3072); gl.clear(glow::DEPTH_BUFFER_BIT); m4("vp", sun); if s.env.shadows { for d in s.draws.iter().filter(|d| d.alpha > 0.9 && !matches!(d.material, 5 | 8 | 9)) { one(d); } }
        gl.bind_framebuffer(glow::FRAMEBUFFER, target); gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px); gl.enable(glow::SCISSOR_TEST); gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px, clip.height_px);
        gl.clear_color(sky[0], sky[1], sky[2], 1.0); gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        // The sky first, without writing depth.
        let e = s.env; let aspect = vp.width_px as f32 / vp.height_px.max(1) as f32;
        let env = |p: glow::Program| { let u = |n: &str| gl.get_uniform_location(p, n); gl.uniform_3_f32(u("sky").as_ref(), sky[0], sky[1], sky[2]); gl.uniform_3_f32(u("sundir").as_ref(), e.sun.x, e.sun.y, e.sun.z); gl.uniform_3_f32(u("suncol").as_ref(), e.sun_color.x, e.sun_color.y, e.sun_color.z); gl.uniform_1_f32(u("clouds").as_ref(), e.clouds); gl.uniform_1_f32(u("day").as_ref(), e.day); gl.uniform_1_f32(u("time").as_ref(), e.time % 10_000.0); gl.uniform_3_f32(u("eye").as_ref(), s.cam.eye.x, s.cam.eye.y, s.cam.eye.z); };
        gl.use_program(Some(self.back)); env(self.back); gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.back, "ivp").as_ref(), false, &s.cam.matrix(aspect).inverse().to_cols_array()); gl.depth_mask(false); gl.disable(glow::BLEND); gl.bind_vertex_array(Some(self.empty)); gl.draw_arrays(glow::TRIANGLES, 0, 3); gl.depth_mask(true);
        gl.use_program(Some(self.prog)); env(self.prog); gl.uniform_1_f32(u("ambient").as_ref(), e.ambient); gl.uniform_1_i32(u("shadows").as_ref(), e.shadows as i32); gl.bind_texture(glow::TEXTURE_2D, Some(self.tex)); m4("vp", s.cam.matrix(aspect)); m4("sunvp", sun);
        gl.uniform_1_f32(u("fog").as_ref(), s.fog); let n = s.lights.len().min(8); gl.uniform_1_i32(u("nl").as_ref(), n as i32); for (i, l) in s.lights.iter().take(8).enumerate() { gl.uniform_4_f32(u(&format!("lpos[{i}]")).as_ref(), l.pos.x, l.pos.y, l.pos.z, l.range); gl.uniform_3_f32(u(&format!("lcol[{i}]")).as_ref(), l.color.x, l.color.y, l.color.z); }
        let clear = |d: &Draw| d.alpha < 1.0 || matches!(d.material, 8 | 9);
        gl.disable(glow::BLEND); for d in s.draws.iter().filter(|d| !clear(d)) { one(d); }
        gl.enable(glow::BLEND); gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA); gl.depth_mask(false); let mut t: Vec<&Draw> = s.draws.iter().filter(|d| clear(d) && d.alpha > 0.0).collect(); t.sort_by(|a, b| b.pos.distance(s.cam.eye).total_cmp(&a.pos.distance(s.cam.eye))); for d in t { one(d); }
        gl.depth_mask(true); gl.disable(glow::DEPTH_TEST); gl.bind_vertex_array(None);
    }
}
thread_local! { static GPU: std::cell::RefCell<Option<Result<Gpu, String>>> = const { std::cell::RefCell::new(None) }; }
/// Paints a scene in a rectangle of the interface.
pub fn paint(ui: &eframe::egui::Ui, rect: eframe::egui::Rect, scene: Scene) {
    let f = eframe::egui_glow::CallbackFn::new(move |info, p| GPU.with(|g| unsafe { let gl = p.gl(); let mut g = g.borrow_mut(); match g.get_or_insert_with(|| { let r = Gpu::new(gl); if let Err(e) = &r { eprintln!("3D graphics: {e}"); } r }) { Ok(g) => { g.upload(gl, &scene); g.draw(gl, &scene, &info, p.intermediate_fbo()) } Err(_) => { gl.clear_color(0.5, 0.0, 0.2, 1.0); gl.clear(glow::COLOR_BUFFER_BIT); } } }));
    // Clipped to the view: clearing it must not paint over the panels around.
    ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).add(eframe::egui::PaintCallback { rect, callback: std::sync::Arc::new(f) });
}
