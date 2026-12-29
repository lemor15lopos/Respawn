//! Llamadas de voz directas entre participantes, compatibles con las de la web.
mod comun;
mod ogg;
#[cfg(any(test, target_arch = "wasm32"))]
mod sdp;
mod sintesis;
pub use comun::{Aviso, Calidad, Que};

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::*;

#[cfg(not(target_arch = "wasm32"))]
mod audio;
#[cfg(not(target_arch = "wasm32"))]
pub mod lectura;
#[cfg(all(feature = "prueba", not(target_arch = "wasm32")))]
pub mod marca;
#[cfg(not(target_arch = "wasm32"))]
pub mod notas;
#[cfg(not(target_arch = "wasm32"))]
mod relevo;
#[cfg(not(target_arch = "wasm32"))]
pub mod sonidos;
#[cfg(not(target_arch = "wasm32"))]
mod video;
#[cfg(windows)]
mod win;
#[cfg(not(target_arch = "wasm32"))]
pub use nativo::*;

#[cfg(not(target_arch = "wasm32"))]
mod nativo {
use super::*;
use audio::{Audio, Mesa, Trama, PAN};
pub use audio::{aparatos, elegir, hablar, limpiar, nombre_tecla, pulsada};
pub use relevo::relevo;
use relevo::Relevo;
pub use video::{captura, fuentes, Cuadro, Fuente, Pintor};
use video::{Emisor, Receptor, TramaV, SON};
use opus_pure::{OpusDecoder, MAX_PACKET_SAMPLES};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{atomic::Ordering::Relaxed, Arc, Mutex},
    time::{Duration, Instant},
};
use str0m::{
    change::{SdpAnswer, SdpOffer, SdpPendingOffer},
    format::Codec,
    media::{Direction, Frequency, KeyframeRequestKind, MediaKind, MediaTime, Mid},
    net::{Protocol, Receive},
    Candidate, Event, IceConnectionState, Input, Output, Rtc,
};
use tokio::{
    net::UdpSocket,
    sync::{
        broadcast,
        mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender},
    },
};

const STUN: [&str; 2] = ["stun.l.google.com:19302", "stun.cloudflare.com:3478"];

pub struct Llamada {
    pub ses: String,
    audio: Audio,
    pares: HashMap<String, UnboundedSender<Value>>,
    /// Identificador de la sesión de cada persona: si cambia, ha empezado de cero.
    sesiones: HashMap<String, String>,
    redes: Redes,
    avisos: UnboundedSender<Aviso>,
    video: Arc<Emisor>,
}
/// Milisegundos de ida y vuelta y parte de los paquetes que se pierde.
type Redes = Arc<Mutex<HashMap<String, (u32, f32)>>>;
impl Drop for Llamada {
    fn drop(&mut self) {
        self.apagar(Que::Cam);
        self.apagar(Que::Pan);
    }
}
impl Llamada {
    pub fn new(ses: String, avisos: UnboundedSender<Aviso>, pintor: Pintor) -> Self {
        Self { ses, audio: Audio::abrir(), pares: HashMap::new(), sesiones: HashMap::new(), redes: Default::default(), avisos, video: Emisor::new(pintor) }
    }
    pub fn flujo(&self, q: Que) -> String {
        format!("{}-{}", if q == Que::Cam { "cam" } else { "pan" }, self.ses)
    }
    /// Vale para la próxima vez que se comparta la pantalla.
    pub fn calidad(&self, c: Calidad) {
        *self.video.calidad.lock().unwrap() = c;
    }
    /// Lo que hay que llamar (en un hilo aparte, porque puede tardar) para encender la cámara o la pantalla.
    pub fn encender(&self, q: Que) -> impl FnOnce() -> bool + Send + 'static {
        let (v, f) = (self.video.clone(), self.flujo(q));
        move || v.encender(q, f)
    }
    pub fn apagar(&self, q: Que) {
        self.video.apagar(q);
    }
    /// Qué se enviará al encender la pantalla (vacío: el monitor principal). Si ya se comparte, cambia sin cortar.
    pub fn compartir(&self, fuente: &str, sonido: bool) {
        *self.video.elegida.lock().unwrap() = (fuente.into(), sonido);
        self.video.version.fetch_add(1, Relaxed);
    }
    /// Si se ha dejado de compartir porque se cerró la ventana.
    #[cfg(windows)]
    pub fn cerrada(&self) -> bool {
        self.video.cerrada.swap(false, Relaxed)
    }
    pub fn emite(&self, q: Que) -> bool {
        self.video.activo(q)
    }
    pub fn anchura(&self, n: u32) {
        self.video.anchura.store(n, Relaxed);
    }
    pub fn par(&mut self, ses: &str) {
        if self.pares.contains_key(ses) {
            return;
        }
        let (tx, rx) = unbounded_channel();
        self.pares.insert(ses.into(), tx);
        let p = Par { yo: self.ses.clone(), ses: ses.into(), educado: self.ses.as_str() < ses, mesa: self.audio.mesa.clone(), avisos: self.avisos.clone(), redes: self.redes.clone(), pistas: HashMap::new(), mid: None, unido: false, hubo: false, video: self.video.clone(), mids: [None; 3], nuevos: [None; 3], flujos: HashMap::new(), receptores: HashMap::new(), pide: HashMap::new() };
        tokio::spawn(p.vivir(rx, self.audio.tramas.subscribe()));
    }
    pub fn recibir(&mut self, ses: &str, senal: Value) {
        let id = senal["desc"]["sdp"].as_str().and_then(|s| s.lines().find_map(|l| l.strip_prefix("o="))).and_then(|o| o.split_whitespace().nth(1)).map(String::from);
        if let Some(id) = id {
            let otra = self.sesiones.get(ses).is_some_and(|v| *v != id);
            if otra {
                self.quitar(ses);
                let _ = self.avisos.send(Aviso::Estado { ses: ses.into(), unido: false });
                // Quien ofrece empieza también de nuevo y no contesta a lo anterior.
                if self.ses.as_str() > ses {
                    return self.par(ses);
                }
            }
            self.sesiones.insert(ses.into(), id);
        }
        self.par(ses);
        let _ = self.pares[ses].send(senal);
    }
    pub fn quitar(&mut self, ses: &str) {
        self.pares.remove(ses);
        self.sesiones.remove(ses);
        self.redes.lock().unwrap().remove(ses);
        self.audio.mesa.quitar(ses);
    }
    pub fn mudo(&self, v: bool) {
        self.audio.mesa.mudo.store(v, Relaxed);
    }
    pub fn sordo(&self, v: bool) {
        self.audio.mesa.sordo.store(v, Relaxed);
    }
    pub fn volumen(&self, ses: &str, v: f32) {
        self.audio.mesa.volumen(ses, v);
    }
    /// Volumen del sonido de la pantalla de esa persona, de 0 a 4.
    pub fn volumen_pantalla(&self, ses: &str, v: f32) {
        self.audio.mesa.volumen(&format!("{PAN}{ses}"), v);
    }
    /// Si su pantalla trae sonido.
    pub fn pantalla_suena(&self, ses: &str) -> bool {
        self.audio.mesa.pantalla_suena(ses)
    }
    pub fn niveles(&self) -> HashMap<String, f32> {
        self.audio.mesa.niveles()
    }
    pub fn sin_micro(&self) -> bool {
        self.audio.mesa.sin_micro.load(Relaxed)
    }
    /// Si se ha hablado con el micrófono silenciado desde la última vez.
    pub fn habla_mudo(&self) -> bool {
        self.audio.mesa.habla_mudo.swap(false, Relaxed)
    }
    pub fn red(&self, ses: &str) -> Option<(u32, f32)> {
        self.redes.lock().unwrap().get(ses).copied()
    }
}

fn respuesta_stun(b: &[u8], id: &[u8]) -> Option<SocketAddr> {
    if b.len() < 20 || b[..2] != [1, 1] || &b[4..20] != id {
        return None;
    }
    let mut a = &b[20..];
    while a.len() >= 4 {
        let n = u16::from_be_bytes([a[2], a[3]]) as usize;
        let v = a.get(4..4 + n)?;
        if a[..2] == [0, 0x20] && n == 8 && v[1] == 1 {
            let puerto = u16::from_be_bytes([v[2] ^ id[0], v[3] ^ id[1]]);
            return Some(([v[4] ^ id[0], v[5] ^ id[1], v[6] ^ id[2], v[7] ^ id[3]], puerto).into());
        }
        a = a.get(4 + n.next_multiple_of(4)..)?;
    }
    None
}
/// Las direcciones STUN, preguntadas una vez para todas las conexiones. Si el nombre no se resuelve se espera cada vez más (de 5 s a 10 min) antes de volver a preguntar.
async fn servidores() -> Vec<SocketAddr> {
    static YA: tokio::sync::Mutex<(Vec<SocketAddr>, Option<Instant>, u32)> = tokio::sync::Mutex::const_new((vec![], None, 0));
    if cfg!(feature = "prueba") {
        return vec![];
    }
    let mut y = YA.lock().await;
    if y.1.is_none_or(|t| t <= Instant::now()) {
        let mut l = vec![];
        for h in STUN {
            let r = tokio::time::timeout(Duration::from_secs(3), tokio::net::lookup_host(h)).await;
            l.extend(r.ok().and_then(Result::ok).and_then(|mut l| l.find(|a| a.is_ipv4())));
        }
        let espera = if l.is_empty() { y.2 += 1; (5u64 << (y.2 - 1).min(7)).min(600) } else { y.2 = 0; 3600 };
        y.1 = Some(Instant::now() + Duration::from_secs(espera));
        if !l.is_empty() {
            y.0 = l;
        }
    }
    y.0.clone()
}
async fn publica(s: &UdpSocket) -> Option<SocketAddr> {
    let l = servidores().await;
    if l.is_empty() {
        return None;
    }
    let mut id = vec![0x21, 0x12, 0xa4, 0x42];
    let r = std::collections::hash_map::RandomState::new();
    for i in 0..2u8 {
        id.extend(std::hash::BuildHasher::hash_one(&r, i).to_be_bytes());
    }
    id.truncate(16);
    let pide = [&[0, 1, 0, 0][..], &id].concat();
    for a in l {
        let _ = s.send_to(&pide, a).await;
    }
    let espera = async {
        let mut b = [0; 600];
        loop {
            if let Ok((n, _)) = s.recv_from(&mut b).await {
                if let Some(a) = respuesta_stun(&b[..n], &id) {
                    return a;
                }
            }
        }
    };
    tokio::time::timeout(Duration::from_millis(1200), espera).await.ok()
}
async fn ip_local() -> std::io::Result<std::net::IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").await?;
    s.connect("8.8.8.8:53").await?; // UDP: solo elige la interfaz, no envía nada
    Ok(s.local_addr()?.ip())
}

struct Pista {
    opus: OpusDecoder,
    clave: String,
}
struct Par {
    yo: String,
    ses: String,
    educado: bool,
    mesa: Arc<Mesa>,
    avisos: UnboundedSender<Aviso>,
    redes: Redes,
    pistas: HashMap<Mid, Pista>,
    mid: Option<Mid>,
    unido: bool,
    /// Si esta conexión ha llegado a funcionar.
    hubo: bool,
    video: Arc<Emisor>,
    /// Lo que se envía además de la voz: cámara, pantalla y sonido de la pantalla.
    mids: [Option<(Mid, bool)>; 3],
    nuevos: [Option<(Mid, bool)>; 3],
    flujos: HashMap<Mid, String>,
    receptores: HashMap<Mid, (String, Receptor)>,
    pide: HashMap<Mid, Instant>,
}

/// Qué flujo (msid) lleva cada parte del SDP
fn flujos(sdp: &str) -> HashMap<Mid, String> {
    sdp.split("\nm=")
        .skip(1)
        .filter_map(|m| {
            let campo = |c: &str| m.lines().find_map(|l| l.trim().strip_prefix(c)).and_then(|v| v.split_whitespace().next());
            Some((Mid::from(campo("a=mid:")?), campo("a=msid:")?.to_string()))
        })
        .collect()
}
impl Par {
    fn senal(&self, datos: Value) {
        let _ = self.avisos.send(Aviso::Senal { para: self.ses.clone(), datos });
    }
    fn estado(&mut self, unido: bool) {
        self.hubo |= unido;
        if self.unido != unido {
            self.unido = unido;
            let _ = self.avisos.send(Aviso::Estado { ses: self.ses.clone(), unido });
        }
    }
    fn evento(&mut self, e: Event) {
        match e {
            Event::Connected => self.estado(true),
            Event::KeyframeRequest(r) => {
                for (i, m) in self.mids[..SON].iter().enumerate() {
                    if m.is_some_and(|m| m.0 == r.mid) {
                        self.video.clave[i].store(true, Relaxed);
                    }
                }
            }
            Event::MediaData(d) if d.params.spec().codec == Codec::H264 => {
                let Some(f) = self.flujos.get(&d.mid) else { return };
                if self.receptores.get(&d.mid).is_none_or(|r| r.0 != *f) {
                    self.receptores.insert(d.mid, (f.clone(), Receptor::new(self.ses.clone(), f.clone(), self.video.clone())));
                }
                if !self.receptores[&d.mid].1.meter(d.data, d.contiguous) || !d.contiguous {
                    self.pide.entry(d.mid).or_insert_with(Instant::now);
                }
            }
            Event::PeerStats(s) => {
                let ms = s.selected_candidate_pair.as_ref().and_then(|p| p.current_round_trip_time).or(s.rtt);
                if let Some(ms) = ms {
                    self.redes.lock().unwrap().insert(self.ses.clone(), (ms.as_millis() as u32, s.ingress_loss_fraction.unwrap_or(0.0)));
                }
            }
            Event::IceConnectionStateChange(s) => self.estado(matches!(s, IceConnectionState::Connected | IceConnectionState::Completed)),
            Event::MediaAdded(m) if m.kind == MediaKind::Audio => {
                self.mid.get_or_insert(m.mid);
            }
            Event::MediaData(d) => {
                // El sonido de una pantalla va en el mismo flujo que su vídeo.
                let f = self.flujos.get(&d.mid);
                let pan = self.mid != Some(d.mid) && f.is_some_and(|f| f.starts_with("pan-") || self.flujos.iter().any(|(m, g)| *m != d.mid && g == f));
                let clave = format!("{}{}/{}", if pan { PAN } else { "" }, self.ses, d.mid);
                if !self.pistas.contains_key(&d.mid) {
                    let Ok(opus) = OpusDecoder::new(48_000, 1) else { return };
                    self.pistas.insert(d.mid, Pista { opus, clave });
                }
                let p = self.pistas.get_mut(&d.mid).unwrap();
                let mut b = vec![0.0; MAX_PACKET_SAMPLES];
                if !d.contiguous {
                    if let Ok(n) = p.opus.decode_fec(&d.data, 960, &mut b) {
                        self.mesa.meter(&p.clave, &b[..n]);
                    }
                }
                if let Ok(n) = p.opus.decode(&d.data, MAX_PACKET_SAMPLES, &mut b) {
                    self.mesa.meter(&p.clave, &b[..n]);
                }
            }
            _ => {}
        }
    }
    fn ofrecer(&mut self, rtc: &mut Rtc, reinicia: bool) -> Option<(String, SdpPendingOffer)> {
        let mut c = rtc.sdp_api();
        if reinicia {
            c.ice_restart(true);
        } else {
            self.mid = Some(c.add_media(MediaKind::Audio, Direction::SendRecv, Some("respawn".into()), Some("voz".into()), None));
        }
        let (o, p) = c.apply()?;
        let sdp = o.to_sdp_string();
        self.senal(json!({"desc": {"type": "offer", "sdp": sdp}}));
        Some((sdp, p))
    }

    /// Añade, quita o reanuda la cámara y la pantalla; devuelve la oferta si hay algo que cambiar.
    fn ajustar(&mut self, rtc: &mut Rtc) -> Option<(String, SdpPendingOffer)> {
        let quiere = *self.video.quiere.borrow();
        self.nuevos = self.mids;
        let mut c = rtc.sdp_api();
        for (i, (t, clase, fin)) in [("cam", MediaKind::Video, "v"), ("pan", MediaKind::Video, "v"), ("pan", MediaKind::Audio, "a")].into_iter().enumerate() {
            match self.nuevos[i] {
                None if quiere[i] => {
                    let f = format!("{t}-{}", self.yo);
                    self.nuevos[i] = Some((c.add_media(clase, Direction::SendOnly, Some(f.clone()), Some(format!("{f}-{fin}")), None), true));
                }
                Some((m, va)) if va != quiere[i] => {
                    c.set_direction(m, if quiere[i] { Direction::SendOnly } else { Direction::Inactive });
                    self.nuevos[i] = Some((m, quiere[i]));
                }
                _ => {}
            }
        }
        if self.nuevos == self.mids {
            return None;
        }
        let (o, p) = c.apply()?;
        let sdp = o.to_sdp_string();
        self.senal(json!({"desc": {"type": "offer", "sdp": sdp}}));
        Some((sdp, p))
    }
    fn enviar_video(&self, rtc: &mut Rtc, (q, b, t): TramaV) {
        let Some((m, true)) = self.mids[q as usize] else { return };
        let Some(w) = rtc.writer(m) else { return };
        let base = |p: &&str0m::format::PayloadParams| p.spec().codec == Codec::H264 && p.spec().format.profile_level_id.is_some_and(|x| x >> 16 == 0x42);
        let Some(pt) = w.payload_params().find(base).or_else(|| w.payload_params().find(|p| p.spec().codec == Codec::H264)).map(|p| p.pt()) else { return };
        let _ = w.write(pt, Instant::now(), MediaTime::new(t, Frequency::NINETY_KHZ), b);
    }

    async fn vivir(mut self, mut ordenes: UnboundedReceiver<Value>, mut voz: broadcast::Receiver<Trama>) {
        let mut espera = 1;
        while self.intentar(&mut ordenes, &mut voz).await {
            espera = if std::mem::take(&mut self.hubo) { 1 } else { (espera * 2).min(30) };
            self.estado(false);
            (self.mid, self.mids, self.nuevos) = (None, [None; 3], [None; 3]);
            self.pistas.clear();
            self.flujos.clear();
            self.receptores.clear();
            self.pide.clear();
            // Si la otra parte da señales, no hay que esperar más.
            let fin = Instant::now() + Duration::from_secs(espera);
            while Instant::now() < fin && ordenes.is_empty() && !ordenes.is_closed() {
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
    }
    /// Devuelve true si la conexión se ha estropeado y hay que empezar otra.
    async fn intentar(&mut self, ordenes: &mut UnboundedReceiver<Value>, voz: &mut broadcast::Receiver<Trama>) -> bool {
        let mut video = self.video.tramas.subscribe();
        let mut sonido = self.video.sonido.subscribe();
        let mut quiere = self.video.quiere.subscribe();
        let Ok(s) = UdpSocket::bind("0.0.0.0:0").await else { return true };
        let _ = socket2::SockRef::from(&s).set_recv_buffer_size(2 << 20);
        let _ = socket2::SockRef::from(&s).set_send_buffer_size(1 << 20);
        let Ok(puerto) = s.local_addr().map(|a| a.port()) else { return true };
        let local = SocketAddr::new(ip_local().await.unwrap_or([127, 0, 0, 1].into()), puerto);
        let mut rtc = Rtc::builder().clear_codecs().enable_opus(true, false).enable_h264(true).set_reordering_size_audio(4).set_stats_interval(Some(Duration::from_secs(2))).build(Instant::now());
        let (publica, mut relevo) = tokio::join!(publica(&s), Relevo::abrir());
        let propias = [Candidate::host(local, "udp").ok(), publica.and_then(|a| Candidate::server_reflexive(a, local, "udp").ok())];
        if !(cfg!(feature = "prueba") && std::env::var_os("SOLO_RELEVO").is_some()) {
            propias.into_iter().flatten().for_each(|c| {
                rtc.add_local_candidate(c);
            });
        }
        if let Some(c) = relevo.as_ref().and_then(|r| Candidate::relayed(r.dir, local, "udp").ok()) {
            rtc.add_local_candidate(c);
        }
        let mut oferta = if self.educado { None } else { self.ofrecer(&mut rtc, false) };
        let mut buf = vec![0; 2000];
        let mut espera: Vec<Value> = vec![];
        let mut descrito = false;
        let mut intentos = 0;
        let mut vigia = tokio::time::interval(Duration::from_secs(6));
        vigia.reset();
        loop {
            let plazo = loop {
                match rtc.poll_output() {
                    Ok(Output::Timeout(t)) => break t,
                    Ok(Output::Transmit(t)) => match &relevo {
                        Some(r) if t.source == r.dir => r.enviar(t.destination, t.contents.to_vec()),
                        _ => drop(s.send_to(&t.contents, t.destination).await),
                    },
                    Ok(Output::Event(e)) => self.evento(e),
                    Err(e) => {
                        eprintln!("llamada: {e}");
                        return true;
                    }
                }
            };
            if !rtc.is_alive() || intentos > 3 {
                return true;
            }
            if oferta.is_none() && descrito {
                oferta = self.ajustar(&mut rtc);
                if oferta.is_some() {
                    vigia.reset();
                    continue;
                }
            }
            let ahora = Instant::now();
            if let Some(m) = self.pide.iter().find(|(_, t)| **t <= ahora).map(|(m, _)| *m) {
                self.pide.remove(&m);
                if let Some(mut w) = rtc.writer(m) {
                    let _ = w.request_keyframe(None, KeyframeRequestKind::Pli);
                }
                continue;
            }
            tokio::select! {
                r = s.recv_from(&mut buf) => {
                    let Ok((n, source)) = r else { continue };
                    let Ok(contents) = buf[..n].try_into() else { continue };
                    let _ = rtc.handle_input(Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: local, contents }));
                }
                (source, b) = Relevo::recibir(&mut relevo) => {
                    let (Some(r), Ok(contents)) = (&relevo, b.as_slice().try_into()) else { continue };
                    let _ = rtc.handle_input(Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: r.dir, contents }));
                }
                _ = tokio::time::sleep_until(plazo.into()) => drop(rtc.handle_input(Input::Timeout(Instant::now()))),
                t = voz.recv() => {
                    let Ok((t, tiempo)) = t else { continue };
                    if !self.unido { continue }
                    let Some(w) = self.mid.and_then(|m| rtc.writer(m)) else { continue };
                    let Some(pt) = w.payload_params().next().map(|p| p.pt()) else { continue };
                    let _ = w.write(pt, Instant::now(), MediaTime::new(tiempo, Frequency::FORTY_EIGHT_KHZ), t);
                }
                t = video.recv() => {
                    if let (Ok(t), true) = (t, self.unido) {
                        self.enviar_video(&mut rtc, t);
                    }
                }
                t = sonido.recv() => {
                    let (Ok((t, tiempo)), true, Some((m, true))) = (t, self.unido, self.mids[SON]) else { continue };
                    let Some(w) = rtc.writer(m) else { continue };
                    let Some(pt) = w.payload_params().next().map(|p| p.pt()) else { continue };
                    let _ = w.write(pt, Instant::now(), MediaTime::new(tiempo, Frequency::FORTY_EIGHT_KHZ), t);
                }
                _ = quiere.changed() => {}
                _ = vigia.tick() => {
                    match &oferta {
                        Some((sdp, _)) => self.senal(json!({"desc": {"type": "offer", "sdp": sdp}})),
                        None if self.unido || self.educado => intentos = 0,
                        None => {
                            intentos += 1;
                            oferta = self.ofrecer(&mut rtc, true);
                        }
                    }
                }
                o = ordenes.recv() => {
                    let Some(mut o) = o else { return false };
                    let sdp = o["desc"]["sdp"].as_str().unwrap_or_default();
                    match o["desc"]["type"].as_str() {
                        Some("offer") => {
                            if !self.educado && oferta.is_some() { continue }
                            oferta = None;
                            self.flujos = flujos(sdp);
                            match SdpOffer::from_sdp_string(sdp).map_err(|e| e.to_string()).and_then(|x| rtc.sdp_api().accept_offer(x).map_err(|e| e.to_string())) {
                                Ok(r) => {
                                    descrito = true;
                                    self.senal(json!({"desc": {"type": "answer", "sdp": r.to_sdp_string()}}));
                                }
                                Err(e) => eprintln!("oferta: {e}"),
                            }
                        }
                        Some("answer") => {
                            if let (Some((_, p)), Ok(r)) = (oferta.take(), SdpAnswer::from_sdp_string(sdp)) {
                                match rtc.sdp_api().accept_answer(p, r) {
                                    Ok(()) => {
                                        descrito = true;
                                        self.flujos = flujos(sdp);
                                        self.mids = self.nuevos;
                                        self.video.clave.iter().for_each(|c| c.store(true, Relaxed));
                                    }
                                    Err(e) => eprintln!("respuesta: {e}"),
                                }
                            }
                        }
                        _ => {}
                    }
                    if let Value::Array(l) = o["cand"].take() {
                        espera.extend(l.into_iter().take(50));
                    }
                    if descrito {
                        for c in espera.drain(..) {
                            // Los nombres .local no se pueden resolver; ese camino lo descubre la otra parte
                            if let Ok(c) = Candidate::from_sdp_string(c["candidate"].as_str().unwrap_or_default()) {
                                rtc.add_remote_candidate(c);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn stun() {
        let id = [0x21, 0x12, 0xa4, 0x42, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let mut b = vec![1, 1, 0, 12];
        b.extend(id);
        b.extend([0, 0x20, 0, 8, 0, 1, 0xa1, 0x47, 0xe1, 0x12, 0xa6, 0x43]);
        assert_eq!(respuesta_stun(&b, &id), Some("192.0.2.1:32853".parse().unwrap()));
        assert_eq!(respuesta_stun(&b[..25], &id), None);
    }
    #[tokio::test]
    async fn se_oyen() {
        let (ta, mut ra) = unbounded_channel();
        let (tb, mut rb) = unbounded_channel();
        let (mut a, mut b) = (Llamada::new("a".into(), ta, Arc::new(|_, _, _| ())), Llamada::new("b".into(), tb, Arc::new(|_, _, _| ())));
        a.par("b");
        b.par("a");
        let fin = tokio::time::Instant::now() + Duration::from_secs(8);
        let mut bien = false;
        while tokio::time::Instant::now() < fin && !bien {
            tokio::select! {
                Some(x) = ra.recv() => match x { Aviso::Senal { datos, .. } => b.recibir("a", datos), e => eprintln!("{e:?}") },
                Some(x) = rb.recv() => match x { Aviso::Senal { datos, .. } => a.recibir("b", datos), e => eprintln!("{e:?}") },
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
            let (x, y) = (a.niveles().get("b").copied().unwrap_or(0.0), b.niveles().get("a").copied().unwrap_or(0.0));
            bien = x > 0.15 && y > 0.15;
        }
        assert!(bien, "{:?} {:?} unidos {:?}", a.niveles(), b.niveles(), (ra.try_recv(), rb.try_recv()));
        b.mudo(true);
        tokio::time::sleep(Duration::from_millis(800)).await;
        (0..40).for_each(|_| drop(a.niveles()));
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(a.niveles()["b"] < 0.02);
    }
}
}
