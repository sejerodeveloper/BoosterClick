//! Mezclador de 32 canales con volumen, balance, velocidad y pausa.
use rodio::{source::UniformSourceIterator, Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::{io::Cursor, sync::{atomic::{AtomicU32, Ordering::Relaxed}, Arc}, time::Duration};
#[derive(Clone)] struct Bytes(Arc<Vec<u8>>);
impl AsRef<[u8]> for Bytes { fn as_ref(&self) -> &[u8] { &self.0 } }
struct Pan<S> { s: S, g: Arc<(AtomicU32, AtomicU32)>, right: bool }
impl<S: Iterator<Item = f32>> Iterator for Pan<S> { type Item = f32; fn next(&mut self) -> Option<f32> { let v = self.s.next()?; let g = f32::from_bits(if self.right { self.g.1.load(Relaxed) } else { self.g.0.load(Relaxed) }); self.right = !self.right; Some(v * g) } }
impl<S: Source<Item = f32>> Source for Pan<S> { fn current_frame_len(&self) -> Option<usize> { None } fn channels(&self) -> u16 { 2 } fn sample_rate(&self) -> u32 { 44100 } fn total_duration(&self) -> Option<Duration> { None } }
#[derive(Default)] pub struct Channel { sink: Option<Sink>, pub name: String, pub vol: f32, pub pan: f32, pub freq: f32, pub locked: bool, gain: Arc<(AtomicU32, AtomicU32)>, data: Option<Arc<Vec<u8>>>, loops: i32, base: f64 }
pub struct Mixer { out: Option<(OutputStream, OutputStreamHandle)>, tried: bool, headless: bool, pub ch: Vec<Channel>, pub vol: f32, muted: bool }
impl Mixer {
    pub fn new(headless: bool) -> Self { Self { out: None, tried: false, headless, ch: (0..32).map(|_| Channel { vol: 100.0, freq: 100.0, ..Default::default() }).collect(), vol: 100.0, muted: false } }
    fn idx(n: i32) -> Option<usize> { (1..=32).contains(&n).then(|| n as usize - 1) }
    /// `ch` 0 elige un canal libre. `loops` 0 repite sin fin.
    pub fn play(&mut self, name: &str, data: Arc<Vec<u8>>, ch: i32, loops: i32) -> Result<(), String> {
        let i = match Self::idx(ch) { Some(i) => i, None => match (0..32).find(|i| !self.ch[*i].locked && !self.busy(*i)).or_else(|| (0..32).find(|i| !self.ch[*i].locked)) { Some(i) => i, None => return Ok(()) } };
        self.start(i, name.into(), data, loops, 0.0)
    }
    fn start(&mut self, i: usize, name: String, data: Arc<Vec<u8>>, loops: i32, from: f64) -> Result<(), String> {
        if let Some(s) = self.ch[i].sink.take() { s.stop(); } self.ch[i].name = name; self.ch[i].data = Some(data.clone()); self.ch[i].loops = loops; self.ch[i].base = from;
        if !self.tried && !self.headless { self.tried = true; self.out = OutputStream::try_default().ok(); } let Some((_, h)) = &self.out else { return Ok(()) };
        let sink = Sink::try_new(h).map_err(|e| e.to_string())?; let dec = || Decoder::new(Cursor::new(Bytes(data.clone()))).map(|d| d.convert_samples::<f32>()).map_err(|e| e.to_string()); let g = self.ch[i].gain.clone();
        let wrap = |s: Box<dyn Source<Item = f32> + Send>| Pan { s: UniformSourceIterator::new(s, 2, 44100), g: g.clone(), right: false };
        sink.append(wrap(Box::new(dec()?.skip_duration(Duration::from_secs_f64(from / 1000.0)))));
        if loops == 0 { sink.append(wrap(Box::new(dec()?.buffered().repeat_infinite()))); } else { for _ in 1..loops.clamp(1, 1000) { sink.append(wrap(Box::new(dec()?))); } }
        self.ch[i].sink = Some(sink); self.apply(i); Ok(())
    }
    fn apply(&mut self, i: usize) { let c = &self.ch[i]; let v = if self.muted { 0.0 } else { (self.vol * c.vol / 10000.0).clamp(0.0, 1.0) }; c.gain.0.store((v * (1.0 - c.pan / 100.0).clamp(0.0, 1.0)).to_bits(), Relaxed); c.gain.1.store((v * (1.0 + c.pan / 100.0).clamp(0.0, 1.0)).to_bits(), Relaxed); if let Some(s) = &c.sink { s.set_speed((c.freq / 100.0).clamp(0.05, 10.0)); } }
    pub fn busy(&self, i: usize) -> bool { self.ch[i].sink.as_ref().is_some_and(|s| !s.empty()) }
    pub fn mute(&mut self, m: bool) { self.muted = m; for i in 0..32 { self.apply(i); } }
    pub fn stop_all(&mut self) { for c in &mut self.ch { if let Some(s) = c.sink.take() { s.stop(); } } }
    pub fn stop_named(&mut self, n: &str) { for c in &mut self.ch { if c.name == n { if let Some(s) = c.sink.take() { s.stop(); } } } }
    pub fn stop(&mut self, n: i32) { if let Some(i) = Self::idx(n) { if let Some(s) = self.ch[i].sink.take() { s.stop(); } } }
    pub fn pause(&mut self, n: Option<i32>, p: bool) { for i in 0..32 { if n.map_or(true, |n| Self::idx(n) == Some(i)) { if let Some(s) = &self.ch[i].sink { if p { s.pause() } else { s.play() } } } } }
    pub fn paused(&self, n: i32) -> bool { Self::idx(n).is_some_and(|i| self.ch[i].sink.as_ref().is_some_and(|s| s.is_paused())) }
    pub fn playing(&self, n: i32) -> bool { Self::idx(n).is_some_and(|i| self.busy(i)) }
    pub fn name_playing(&self, n: &str) -> bool { (0..32).any(|i| self.ch[i].name == n && self.busy(i)) }
    pub fn any(&self) -> bool { (0..32).any(|i| self.busy(i)) }
    pub fn set_vol(&mut self, v: f64) { self.vol = v.clamp(0.0, 100.0) as f32; for i in 0..32 { self.apply(i); } }
    pub fn set(&mut self, n: i32, f: impl Fn(&mut Channel)) { if let Some(i) = Self::idx(n) { f(&mut self.ch[i]); self.apply(i); } }
    pub fn get(&self, n: i32) -> Option<&Channel> { Self::idx(n).map(|i| &self.ch[i]) }
    pub fn pos(&self, n: i32) -> f64 { self.get(n).and_then(|c| c.sink.as_ref().map(|s| c.base + s.get_pos().as_secs_f64() * 1000.0)).unwrap_or(0.0) }
    pub fn seek(&mut self, n: i32, ms: f64) -> Result<(), String> { if let Some(i) = Self::idx(n) { if let (Some(d), true) = (self.ch[i].data.clone(), self.busy(i)) { let (nm, l) = (self.ch[i].name.clone(), self.ch[i].loops); return self.start(i, nm, d, l, ms.clamp(0.0, 86_400_000.0)); } } Ok(()) }
}
