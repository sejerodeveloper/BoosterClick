//! Mensajes TCP sin bloqueo: cada mensaje es una línea con un texto JSON.
use std::{io::{ErrorKind::WouldBlock, Read, Write}, net::{TcpListener, TcpStream, ToSocketAddrs}, sync::mpsc, time::Duration};
pub enum Ev { Open, Closed, Msg(usize, String), Error(String) }
struct Peer { id: usize, s: TcpStream, inb: Vec<u8>, out: Vec<u8> }
#[derive(Default)] pub struct Net { listen: Option<TcpListener>, joining: Option<mpsc::Receiver<Result<TcpStream, String>>>, peers: Vec<Peer>, next: usize }
const LIMIT: usize = 4 << 20;
impl Net {
    pub fn host(port: u16) -> Result<Self, String> { let l = TcpListener::bind(("0.0.0.0", port)).map_err(|e| e.to_string())?; l.set_nonblocking(true).map_err(|e| e.to_string())?; Ok(Self { listen: Some(l), ..Default::default() }) }
    pub fn port(&self) -> u16 { self.listen.as_ref().and_then(|l| l.local_addr().ok()).map_or(0, |a| a.port()) }
    pub fn join(host: String, port: u16) -> Self { let (tx, rx) = mpsc::channel(); std::thread::spawn(move || { let r = (host.as_str(), port).to_socket_addrs().map_err(|e| e.to_string()).and_then(|mut a| a.next().ok_or("Dirección no encontrada".to_string())).and_then(|a| TcpStream::connect_timeout(&a, Duration::from_secs(5)).map_err(|e| e.to_string())); let _ = tx.send(r); }); Self { joining: Some(rx), ..Default::default() } }
    pub fn peers(&self) -> usize { self.peers.len() }
    fn add(&mut self, s: TcpStream) { let _ = s.set_nonblocking(true); let _ = s.set_nodelay(true); self.next += 1; self.peers.push(Peer { id: self.next, s, inb: vec![], out: vec![] }); }
    pub fn send(&mut self, to: Option<usize>, t: &str) { let mut b = serde_json::to_vec(t).unwrap_or_default(); b.push(b'\n'); for p in &mut self.peers { if to.map_or(true, |i| i == p.id) { p.out.extend(&b); } } }
    pub fn poll(&mut self) -> Vec<Ev> {
        let mut ev = vec![]; while let Some(Ok((s, _))) = self.listen.as_ref().map(|l| l.accept()) { self.add(s); ev.push(Ev::Open); }
        if let Some(r) = self.joining.as_ref().and_then(|r| r.try_recv().ok()) { self.joining = None; match r { Ok(s) => { self.add(s); ev.push(Ev::Open) } Err(e) => { ev.push(Ev::Error(e)); ev.push(Ev::Closed) } } }
        self.peers.retain_mut(|p| { let mut ok = true; let mut b = [0; 16384];
            loop { match p.s.read(&mut b) { Ok(0) => { ok = false; break } Ok(n) => { p.inb.extend(&b[..n]); if p.inb.len() > LIMIT { ok = false; break } } Err(e) if e.kind() == WouldBlock => break, Err(_) => { ok = false; break } } }
            while let Some(i) = p.inb.iter().position(|c| *c == b'\n') { let l: Vec<u8> = p.inb.drain(..=i).collect(); if let Ok(t) = serde_json::from_slice(&l) { ev.push(Ev::Msg(p.id, t)); } }
            while ok && !p.out.is_empty() { match p.s.write(&p.out) { Ok(0) => ok = false, Ok(n) => { p.out.drain(..n); } Err(e) if e.kind() == WouldBlock => break, Err(_) => ok = false } } if p.out.len() > LIMIT { ok = false; }
            if !ok { ev.push(Ev::Closed); } ok }); ev
    }
}
