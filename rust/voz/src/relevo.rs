//! Cliente TURN: cuando dos redes no se dejan hablar, el sonido y el vídeo pasan por un servidor intermedio.
use hmac::{Hmac, KeyInit, Mac};
use md5::{Digest, Md5};
use serde_json::Value;
use sha1::Sha1;
use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    sync::mpsc::{channel, Receiver, Sender},
    time::timeout,
};
use tokio_rustls::rustls;

const GALLETA: [u8; 4] = [0x21, 0x12, 0xa4, 0x42];
const ASIGNAR: u16 = 3;
const REFRESCAR: u16 = 4;
const CANAL: u16 = 9;
const DATOS: u16 = 0x17;
const USUARIO: u16 = 6;
const FIRMA: u16 = 8;
const ERROR: u16 = 9;
const NUMERO: u16 = 0xc;
const DURA: u16 = 0xd;
const PAR: u16 = 0x12;
const DATO: u16 = 0x13;
const REINO: u16 = 0x14;
const NONCE: u16 = 0x15;
const RELEVADA: u16 = 0x16;
const TRANSPORTE: u16 = 0x19;
type Id = [u8; 12];

#[derive(Clone)]
struct Servidor {
    urls: Vec<String>,
    usuario: String,
    clave: String,
}
static SERVIDOR: Mutex<Option<Servidor>> = Mutex::new(None);

/// Los servidores que se pueden usar, con el formato `iceServers` del navegador.
pub fn relevo(v: &Value) {
    let s = v.as_array().into_iter().flatten().find_map(|s| {
        let urls: Vec<String> = s["urls"].as_array()?.iter().filter_map(|u| u.as_str()).filter(|u| u.starts_with("turn")).map(Into::into).collect();
        (!urls.is_empty()).then_some(Servidor { urls, usuario: s["username"].as_str()?.into(), clave: s["credential"].as_str()?.into() })
    });
    *SERVIDOR.lock().unwrap() = s;
}

fn azar() -> Id {
    let r = std::collections::hash_map::RandomState::new();
    let mut b = [0; 12];
    b[..8].copy_from_slice(&std::hash::BuildHasher::hash_one(&r, 0u8).to_be_bytes());
    b[8..].copy_from_slice(&std::hash::BuildHasher::hash_one(&r, 1u8).to_be_bytes()[..4]);
    b
}
fn cifra(a: SocketAddrV4) -> Vec<u8> {
    let mut v = vec![0, 1];
    v.extend((a.port() ^ 0x2112).to_be_bytes());
    v.extend(a.ip().octets().iter().zip(GALLETA).map(|(a, b)| a ^ b));
    v
}
fn descifra(v: &[u8]) -> Option<SocketAddr> {
    let [_, 1, p, q, a, b, c, d] = *v else { return None };
    let g = GALLETA;
    Some((Ipv4Addr::new(a ^ g[0], b ^ g[1], c ^ g[2], d ^ g[3]), u16::from_be_bytes([p, q]) ^ 0x2112).into())
}
fn mensaje(tipo: u16, id: &Id, campos: &[(u16, Vec<u8>)], llave: Option<&[u8]>) -> Vec<u8> {
    let mut b = tipo.to_be_bytes().to_vec();
    b.extend([0, 0]);
    b.extend(GALLETA);
    b.extend(id);
    for (t, v) in campos {
        b.extend(t.to_be_bytes());
        b.extend((v.len() as u16).to_be_bytes());
        b.extend(v);
        b.resize(b.len().next_multiple_of(4), 0);
    }
    let n = b.len() - 20 + if llave.is_some() { 24 } else { 0 };
    b[2..4].copy_from_slice(&(n as u16).to_be_bytes());
    if let Some(k) = llave {
        let mut h = Hmac::<Sha1>::new_from_slice(k).expect("vale cualquier longitud");
        h.update(&b);
        b.extend(FIRMA.to_be_bytes());
        b.extend([0, 20]);
        b.extend(h.finalize().into_bytes());
    }
    b
}
struct Leido {
    tipo: u16,
    id: Id,
    campos: HashMap<u16, Vec<u8>>,
}
impl Leido {
    fn de(b: &[u8]) -> Option<Self> {
        if b.len() < 20 || b[4..8] != GALLETA {
            return None;
        }
        let fin = 20 + u16::from_be_bytes([b[2], b[3]]) as usize;
        let mut a = b.get(20..fin)?;
        let mut campos = HashMap::new();
        while a.len() >= 4 {
            let n = u16::from_be_bytes([a[2], a[3]]) as usize;
            campos.entry(u16::from_be_bytes([a[0], a[1]])).or_insert(a.get(4..4 + n)?.to_vec());
            a = a.get(4 + n.next_multiple_of(4)..).unwrap_or_default();
        }
        Some(Self { tipo: u16::from_be_bytes([b[0], b[1]]), id: b[8..20].try_into().ok()?, campos })
    }
    fn error(&self) -> u16 {
        self.campos.get(&ERROR).filter(|e| e.len() >= 4).map_or(0, |e| (e[2] & 7) as u16 * 100 + e[3] as u16)
    }
}

enum Tubo {
    Udp(UdpSocket),
    Tcp(Box<dyn AsyncRead + Send + Unpin>, Box<dyn AsyncWrite + Send + Unpin>, Vec<u8>),
}
impl Tubo {
    async fn abrir(url: &str) -> Option<Self> {
        let (tipo, resto) = url.split_once(':')?;
        let (sitio, que) = resto.split_once('?').unwrap_or((resto, if tipo == "turns" { "transport=tcp" } else { "transport=udp" }));
        let dir = tokio::net::lookup_host(sitio).await.ok()?.find(|a| a.is_ipv4())?;
        if que == "transport=udp" {
            let s = UdpSocket::bind("0.0.0.0:0").await.ok()?;
            let _ = socket2::SockRef::from(&s).set_recv_buffer_size(2 << 20);
            s.connect(dir).await.ok()?;
            return Some(Self::Udp(s));
        }
        let t = TcpStream::connect(dir).await.ok()?;
        let _ = t.set_nodelay(true);
        if tipo != "turns" {
            let (r, w) = t.into_split();
            return Some(Self::Tcp(Box::new(r), Box::new(w), vec![]));
        }
        let raices = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        #[allow(deprecated)]
        let c = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().ok()?.with_root_certificates(raices).with_no_client_auth();
        let nombre = rustls::pki_types::ServerName::try_from(sitio.rsplit_once(':')?.0.to_string()).ok()?;
        let (r, w) = tokio::io::split(tokio_rustls::TlsConnector::from(Arc::new(c)).connect(nombre, t).await.ok()?);
        Some(Self::Tcp(Box::new(r), Box::new(w), vec![]))
    }
    async fn enviar(&mut self, b: &[u8]) -> bool {
        match self {
            Self::Udp(s) => {
                let _ = s.send(b).await;
                true
            }
            Self::Tcp(_, w, _) => {
                let mut v = b.to_vec();
                v.resize(b.len().next_multiple_of(4), 0);
                w.write_all(&v).await.is_ok() && w.flush().await.is_ok()
            }
        }
    }
    /// Se puede dejar a medias sin perder nada.
    async fn recibir(&mut self) -> Option<Vec<u8>> {
        match self {
            Self::Udp(s) => {
                let mut b = vec![0; 2000];
                loop {
                    if let Ok(n) = s.recv(&mut b).await {
                        b.truncate(n);
                        return Some(b);
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            }
            Self::Tcp(r, _, b) => loop {
                if b.len() >= 4 {
                    let n = u16::from_be_bytes([b[2], b[3]]) as usize + if b[0] & 0xc0 == 0x40 { 4 } else { 20 };
                    let lleno = n.next_multiple_of(4);
                    if b.len() >= lleno {
                        let mut m: Vec<u8> = b.drain(..lleno).collect();
                        m.truncate(n);
                        return Some(m);
                    }
                }
                if !matches!(r.read_buf(b).await, Ok(1..)) {
                    return None;
                }
            },
        }
    }
}

#[derive(Default)]
struct Canal {
    numero: u16,
    hecho: Option<Instant>,
    pedido: Option<(Id, Instant)>,
    vetado: Option<Instant>,
    espera: Option<Vec<u8>>,
}
struct Sesion {
    tubo: Tubo,
    usuario: String,
    llave: Vec<u8>,
    reino: Vec<u8>,
    nonce: Vec<u8>,
}
impl Sesion {
    fn firmado(&self, tipo: u16, mut campos: Vec<(u16, Vec<u8>)>) -> (Id, Vec<u8>) {
        let id = azar();
        campos.extend([(USUARIO, self.usuario.clone().into_bytes()), (REINO, self.reino.clone()), (NONCE, self.nonce.clone())]);
        (id, mensaje(tipo, &id, &campos, Some(&self.llave)))
    }
    fn renueva(&mut self, l: &Leido) -> bool {
        let n = l.campos.get(&NONCE).filter(|_| matches!(l.error(), 401 | 438));
        n.is_some_and(|n| {
            self.nonce = n.clone();
            true
        })
    }
    async fn preguntar(&mut self, (id, b): (Id, Vec<u8>)) -> Option<Leido> {
        for _ in 0..8 {
            if !self.tubo.enviar(&b).await {
                return None;
            }
            let espera = if matches!(self.tubo, Tubo::Udp(_)) { 300 } else { 3000 };
            let r = timeout(Duration::from_millis(espera), async {
                loop {
                    let b = self.tubo.recibir().await?;
                    if let Some(l) = Leido::de(&b).filter(|l| l.id == id) {
                        return Some(l);
                    }
                }
            });
            match r.await {
                Ok(l) => return l,
                Err(_) if espera > 300 => return None,
                Err(_) => {}
            }
        }
        None
    }
    async fn abrir(url: &str, s: &Servidor) -> Option<(Self, SocketAddr, Duration)> {
        let mut y = Self { tubo: Tubo::abrir(url).await?, usuario: s.usuario.clone(), llave: vec![], reino: vec![], nonce: vec![] };
        let udp = || vec![(TRANSPORTE, vec![17, 0, 0, 0])];
        let id = azar();
        let l = y.preguntar((id, mensaje(ASIGNAR, &id, &udp(), None))).await?;
        y.reino = l.campos.get(&REINO)?.clone();
        y.llave = Md5::digest([s.usuario.as_bytes(), b":", &y.reino, b":", s.clave.as_bytes()].concat()).to_vec();
        if !y.renueva(&l) {
            return None;
        }
        for _ in 0..2 {
            let p = y.firmado(ASIGNAR, udp());
            let l = y.preguntar(p).await?;
            if l.tipo == ASIGNAR | 0x100 {
                return Some((y, descifra(l.campos.get(&RELEVADA)?)?, dura(&l)));
            }
            if !y.renueva(&l) {
                break;
            }
        }
        None
    }
    async fn vivir(mut self, mut dura_ya: Duration, mut ordenes: Receiver<(SocketAddr, Vec<u8>)>, sale: Sender<(SocketAddr, Vec<u8>)>) {
        let mut canales: HashMap<SocketAddr, Canal> = HashMap::new();
        let mut numeros: HashMap<u16, SocketAddr> = HashMap::new();
        let mut refresca = Instant::now() + dura_ya / 2;
        let mut pulso = tokio::time::interval(Duration::from_millis(250));
        let mut bien = true;
        while bien {
            tokio::select! {
                o = ordenes.recv() => {
                    let Some((par, b)) = o else {
                        let (_, m) = self.firmado(REFRESCAR, vec![(DURA, vec![0; 4])]);
                        let _ = timeout(Duration::from_secs(1), self.tubo.enviar(&m)).await;
                        return;
                    };
                    let SocketAddr::V4(v4) = par else { continue };
                    if !canales.contains_key(&par) && canales.len() < 200 {
                        let numero = 0x4000 + canales.len() as u16;
                        numeros.insert(numero, par);
                        canales.insert(par, Canal { numero, ..Default::default() });
                    }
                    let Some(c) = canales.get_mut(&par) else { continue };
                    if c.hecho.is_some() {
                        let mut m = c.numero.to_be_bytes().to_vec();
                        m.extend((b.len() as u16).to_be_bytes());
                        m.extend(b);
                        bien = self.tubo.enviar(&m).await;
                    } else {
                        c.espera = Some(b);
                        if c.pedido.is_none() && c.vetado.is_none() {
                            bien = self.pedir_canal(c, v4).await;
                        }
                    }
                }
                b = self.tubo.recibir() => {
                    let Some(b) = b else { return };
                    if b.len() >= 4 && b[0] & 0xc0 == 0x40 {
                        let n = u16::from_be_bytes([b[2], b[3]]) as usize;
                        if let (Some(p), Some(d)) = (numeros.get(&u16::from_be_bytes([b[0], b[1]])), b.get(4..4 + n)) {
                            let _ = sale.try_send((*p, d.to_vec()));
                        }
                        continue;
                    }
                    let Some(mut l) = Leido::de(&b) else { continue };
                    match l.tipo {
                        DATOS => {
                            if let (Some(p), Some(d)) = (l.campos.get(&PAR).and_then(|p| descifra(p)), l.campos.remove(&DATO)) {
                                let _ = sale.try_send((p, d));
                            }
                        }
                        0x109 | 0x119 => {
                            let otra = l.tipo == 0x119 && self.renueva(&l);
                            let Some(c) = canales.values_mut().find(|c| c.pedido.is_some_and(|p| p.0 == l.id)) else { continue };
                            c.pedido = None;
                            if l.tipo == 0x109 {
                                c.hecho = Some(Instant::now());
                                if let Some(e) = c.espera.take() {
                                    let mut m = c.numero.to_be_bytes().to_vec();
                                    m.extend((e.len() as u16).to_be_bytes());
                                    m.extend(e);
                                    bien = self.tubo.enviar(&m).await;
                                }
                            } else if !otra {
                                (c.hecho, c.vetado) = (None, Some(Instant::now()));
                            }
                        }
                        0x104 => {
                            dura_ya = dura(&l);
                            refresca = Instant::now() + dura_ya / 2;
                        }
                        0x114 => {
                            if !self.renueva(&l) {
                                return;
                            }
                            refresca = Instant::now();
                        }
                        _ => {}
                    }
                }
                _ = pulso.tick() => {
                    let ahora = Instant::now();
                    if refresca <= ahora {
                        let (_, m) = self.firmado(REFRESCAR, vec![(DURA, 600u32.to_be_bytes().to_vec())]);
                        refresca = ahora + Duration::from_secs(1);
                        bien = self.tubo.enviar(&m).await;
                    }
                    for (p, c) in canales.iter_mut() {
                        let SocketAddr::V4(v4) = *p else { continue };
                        let pasado = |t: Option<Instant>, s: f32| t.is_some_and(|t| t.elapsed().as_secs_f32() > s);
                        if pasado(c.vetado, 20.0) {
                            c.vetado = None;
                        }
                        // El permiso dura 5 minutos: se renueva antes.
                        let toca = c.espera.is_some() || pasado(c.hecho, 200.0);
                        if toca && c.vetado.is_none() && c.pedido.is_none_or(|(_, t)| t.elapsed().as_millis() > 500) {
                            bien &= self.pedir_canal(c, v4).await;
                        }
                    }
                }
            }
        }
    }
    async fn pedir_canal(&mut self, c: &mut Canal, par: SocketAddrV4) -> bool {
        let mut n = c.numero.to_be_bytes().to_vec();
        n.extend([0, 0]);
        let (id, m) = self.firmado(CANAL, vec![(NUMERO, n), (PAR, cifra(par))]);
        c.pedido = Some((id, Instant::now()));
        self.tubo.enviar(&m).await
    }
}
fn dura(l: &Leido) -> Duration {
    let s = l.campos.get(&DURA).and_then(|v| v.as_slice().try_into().ok()).map_or(600, u32::from_be_bytes);
    Duration::from_secs(s.clamp(30, 3600) as u64)
}

pub struct Relevo {
    /// La dirección que nos presta el servidor.
    pub dir: SocketAddr,
    ordenes: Sender<(SocketAddr, Vec<u8>)>,
    llega: Receiver<(SocketAddr, Vec<u8>)>,
}
impl Relevo {
    pub async fn abrir() -> Option<Self> {
        let s = SERVIDOR.lock().unwrap().clone()?;
        // Primero lo más rápido; si esa red solo deja navegar, por donde van las páginas.
        let orden = |u: &String| if u.contains("transport=udp") { (0, u.contains(":443")) } else if u.contains(":443") { (1, false) } else { (2, !u.contains(":80")) };
        let mut urls: Vec<&String> = s.urls.iter().collect();
        urls.sort_by_key(|u| orden(u));
        let mut udp = false;
        for u in urls {
            let rapido = u.contains("transport=udp");
            if rapido && std::mem::replace(&mut udp, true) {
                continue;
            }
            if let Ok(Some((y, dir, dura))) = timeout(Duration::from_millis(if rapido { 1300 } else { 2500 }), Sesion::abrir(u, &s)).await {
                let (ordenes, o) = channel(1024);
                let (e, llega) = channel(1024);
                tokio::spawn(y.vivir(dura, o, e));
                return Some(Self { dir, ordenes, llega });
            }
        }
        None
    }
    pub fn enviar(&self, par: SocketAddr, b: Vec<u8>) {
        let _ = self.ordenes.try_send((par, b));
    }
    /// Espera para siempre si no hay servidor intermedio.
    pub async fn recibir(r: &mut Option<Self>) -> (SocketAddr, Vec<u8>) {
        if let Some(y) = r {
            if let Some(x) = y.llega.recv().await {
                return x;
            }
            *r = None;
        }
        std::future::pending().await
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El ejemplo de la RFC 5769 (§2.4): petición con credencial de larga duración.
    #[test]
    fn firma() {
        let id: Id = [0x78, 0xad, 0x34, 0x33, 0xc6, 0xad, 0x72, 0xc0, 0x29, 0xda, 0x41, 0x2e];
        let usuario = "\u{30de}\u{30c8}\u{30ea}\u{30c3}\u{30af}\u{30b9}";
        let llave = Md5::digest(format!("{usuario}:example.org:TheMatrIX"));
        let campos = [(USUARIO, usuario.as_bytes().to_vec()), (NONCE, b"f//499k954d6OL34oL9FSTvy64sA".to_vec()), (REINO, b"example.org".to_vec())];
        let b = mensaje(1, &id, &campos, Some(&llave));
        assert_eq!(b[b.len() - 20..], [0xf6, 0x70, 0x24, 0x65, 0x6d, 0xd6, 0x4a, 0x3e, 0x02, 0xb8, 0xe0, 0x71, 0x2e, 0x85, 0xc9, 0xa2, 0x8c, 0xa8, 0x96, 0x66]);
        assert_eq!(Leido::de(&b).unwrap().campos[&REINO], b"example.org");
        assert!((0..b.len()).all(|n| Leido::de(&b[..n]).is_none()));
    }
    #[test]
    fn direcciones() {
        let a: SocketAddrV4 = "192.0.2.1:32853".parse().unwrap();
        assert_eq!(cifra(a), [0, 1, 0xa1, 0x47, 0xe1, 0x12, 0xa6, 0x43]);
        assert_eq!(descifra(&cifra(a)), Some(a.into()));
        assert_eq!(descifra(&[0, 2, 1]), None);
    }
    /// Contra Cloudflare de verdad y sin clave: tiene que contestar por los tres caminos.
    #[tokio::test]
    #[ignore]
    async fn nube() {
        for u in ["turn:turn.cloudflare.com:3478?transport=udp", "turns:turn.cloudflare.com:443?transport=tcp", "turn:turn.cloudflare.com:80?transport=tcp"] {
            let mut y = Sesion { tubo: Tubo::abrir(u).await.expect(u), usuario: String::new(), llave: vec![], reino: vec![], nonce: vec![] };
            let id = azar();
            let l = y.preguntar((id, mensaje(ASIGNAR, &id, &[(TRANSPORTE, vec![17, 0, 0, 0])], None))).await.expect(u);
            assert_eq!((l.error(), l.campos.contains_key(&REINO), l.campos.contains_key(&NONCE)), (401, true, true), "{u}");
        }
    }
}
