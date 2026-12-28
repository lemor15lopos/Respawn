use openh264::{
    encoder::{BitRate, Complexity, Encoder, EncoderConfig, FrameRate, Profile, SpsPpsStrategy, UsageType},
    formats::{BgraSliceU8, YUVBuffer, YUVSource},
    OpenH264API,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed},
        mpsc::{channel, sync_channel, SyncSender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::sync::{broadcast, watch};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Que {
    Cam,
    Pan,
}
/// Puesto del sonido de la pantalla, detrás de `Que`.
pub const SON: usize = 2;
#[derive(Clone, Copy)]
pub struct Calidad {
    pub ancho: u32,
    pub alto: u32,
    pub fps: u32,
    pub bits: u32,
    /// Prioridad a la fluidez; si no, a la nitidez.
    pub fluida: bool,
}
pub struct Cuadro {
    pub ancho: u32,
    pub alto: u32,
    pub rgba: Vec<u8>,
}
/// Recibe cada imagen: sesión (vacía si es la propia), flujo e imagen.
pub type Pintor = Arc<dyn Fn(&str, &str, Cuadro) + Send + Sync>;
/// Una pantalla o una ventana que se puede compartir, con su miniatura.
#[derive(Clone)]
pub struct Fuente {
    pub id: String,
    pub nombre: String,
    pub pantalla: bool,
    pub ancho: u32,
    pub alto: u32,
    pub rgba: Vec<u8>,
}
pub type TramaV = (Que, Arc<[u8]>, u64);
/// Trama y si sigue a la anterior sin faltar nada.
pub(crate) type Trozo = (Arc<[u8]>, bool);
/// Deja en el búfer la siguiente imagen, en BGRA, y dice su tamaño (0: no hay ninguna nueva).
pub(crate) type Imagenes = Box<dyn FnMut(&mut Vec<u8>) -> Option<(usize, usize)>>;

pub struct Emisor {
    pub tramas: broadcast::Sender<TramaV>,
    /// Sonido de lo que se comparte, en Opus.
    pub sonido: broadcast::Sender<crate::audio::Trama>,
    /// Cámara, pantalla y sonido de la pantalla.
    pub quiere: watch::Sender<[bool; 3]>,
    pub clave: [AtomicBool; 2],
    /// Anchura a la que se ven las imágenes, para no preparar más píxeles de los necesarios.
    pub anchura: Arc<AtomicU32>,
    pub pintor: Pintor,
    pub calidad: Mutex<Calidad>,
    /// Qué se comparte y si va con su sonido.
    pub elegida: Mutex<(String, bool)>,
    /// Cambia cada vez que se elige otra cosa u otra calidad.
    pub version: AtomicU32,
    /// Se ha cerrado la ventana que se compartía.
    pub cerrada: AtomicBool,
    /// Bits por segundo que aguanta la conexión (0: no se sabe).
    pub tope: AtomicU32,
    pub nacido: Instant,
}
impl Emisor {
    pub fn new(pintor: Pintor) -> Arc<Self> {
        Arc::new(Self {
            tramas: broadcast::channel(64).0, sonido: broadcast::channel(64).0, quiere: watch::channel([false; 3]).0, clave: Default::default(), anchura: Arc::new(AtomicU32::new(960)), pintor, calidad: Mutex::new(Calidad { ancho: 1920, alto: 1080, fps: 30, bits: 5_000_000, fluida: true }),
            elegida: Default::default(), version: AtomicU32::new(0), cerrada: AtomicBool::new(false), tope: AtomicU32::new(0), nacido: Instant::now(),
        })
    }
    pub fn activo(&self, q: Que) -> bool {
        self.quiere.borrow()[q as usize]
    }
    pub fn apagar(&self, q: Que) {
        self.quiere.send_if_modified(|v| {
            if q == Que::Pan {
                v[SON] = false;
            }
            std::mem::replace(&mut v[q as usize], false)
        });
    }
    /// Empieza a capturar. Devuelve false si no hay cámara o no se puede capturar.
    pub fn encender(self: &Arc<Self>, q: Que, flujo: String) -> bool {
        if self.activo(q) {
            return true;
        }
        let (tx, rx) = channel();
        let e = self.clone();
        std::thread::spawn(move || {
            if q == Que::Pan {
                #[cfg(windows)]
                crate::win::transmite::pantalla(&e, &flujo, tx);
                return;
            }
            let mut b = vec![];
            let Some((fuente, tam)) = camara().and_then(|mut f| (0..50).find_map(|_| f(&mut b)).map(|t| (f, t))) else { return tx.send(false).unwrap_or(()) };
            e.quiere.send_modify(|v| v[q as usize] = true);
            let _ = tx.send(true);
            emitir(&e, &flujo, fuente, b, tam);
            e.apagar(q);
        });
        rx.recv_timeout(Duration::from_secs(8)).unwrap_or(false)
    }
}
fn camara() -> Option<Imagenes> {
    #[cfg(feature = "prueba")]
    return Some(fingida("cam"));
    #[cfg(all(windows, not(feature = "prueba")))]
    return crate::win::camara::Camara::abrir().ok().map(|mut c| Box::new(move |b: &mut Vec<u8>| c.foto(b)) as Imagenes);
    #[cfg(not(any(windows, feature = "prueba")))]
    None
}

/// Envía el sonido de lo que se comparte mientras dure y se haya pedido.
#[cfg(windows)]
pub(crate) fn sonar(e: Arc<Emisor>) {
    while e.activo(Que::Pan) {
        let (version, (id, con)) = (e.version.load(Relaxed), e.elegida.lock().unwrap().clone());
        let sigue = || e.activo(Que::Pan) && e.version.load(Relaxed) == version;
        let real = !cfg!(feature = "prueba") || std::env::var_os("SONIDO_REAL").is_some();
        let abierta = if con && real { crate::win::sonido::Escucha::abrir(&id).inspect_err(|x| eprintln!("sonido: {x}")).ok() } else { None };
        let suena = con && (abierta.is_some() || !real);
        e.quiere.send_if_modified(|v| v[Que::Pan as usize] && std::mem::replace(&mut v[SON], suena) != suena);
        let Some(mut opus) = opus_pure::OpusEncoder::new(48_000, 2, opus_pure::Application::Audio).ok().filter(|_| suena) else {
            while sigue() {
                std::thread::sleep(Duration::from_millis(100));
            }
            continue;
        };
        opus.bitrate_bps = 128_000;
        let (mut junta, mut callado, mut n) = (Vec::<f32>::new(), 0u32, 0u64);
        while sigue() {
            std::thread::sleep(Duration::from_millis(10));
            match &abierta {
                Some(a) if a.leer(&mut junta).is_err() => break,
                Some(_) => {}
                None => junta.extend((0..960).map(|i| ((n * 960 + i) as f32 / 2.0 * 330.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.2)),
            }
            n += 1;
            while junta.len() >= 1920 {
                let x: Vec<f32> = junta.drain(..1920).collect();
                callado = if x.iter().all(|s| s.abs() < 1e-4) { callado + 1 } else { 0 };
                let mut b = [0u8; 1275];
                if callado < 5 || callado % 50 == 0 {
                    if let Ok(k) = opus.encode(&x, 960, &mut b) {
                        let _ = e.sonido.send((b[..k].into(), e.nacido.elapsed().as_millis() as u64 * 48));
                    }
                }
            }
        }
    }
}

/// Envía la cámara hasta que se apague o deje de dar imagen.
fn emitir(e: &Emisor, flujo: &str, mut fuente: Imagenes, mut b: Vec<u8>, mut tam: (usize, usize)) -> Option<()> {
    let c = EncoderConfig::new().bitrate(BitRate::from_bps(900_000)).max_frame_rate(FrameRate::from_hz(24.0)).usage_type(UsageType::CameraVideoRealTime).profile(Profile::Baseline).sps_pps_strategy(SpsPpsStrategy::ConstantId).num_threads(1).complexity(Complexity::Low);
    let mut cod = Encoder::with_api_config(OpenH264API::from_source(), c).ok()?;
    let mut yuv = YUVBuffer::new(tam.0, tam.1);
    let (mut toca, paso, q) = (Instant::now(), Duration::from_micros(1_000_000 / 24), Que::Cam);
    while e.activo(q) {
        if yuv.dimensions() != tam {
            yuv = YUVBuffer::new(tam.0, tam.1);
        }
        yuv.read_bgra8(BgraSliceU8::new(&b, tam));
        if e.clave[q as usize].swap(false, Relaxed) {
            cod.force_intra_frame();
        }
        if let Ok(x) = cod.encode(&yuv) {
            let v = x.to_vec();
            if !v.is_empty() {
                let _ = e.tramas.send((q, v.into(), e.nacido.elapsed().as_micros() as u64 * 9 / 100));
            }
        }
        (e.pintor)("", flujo, reducir(&yuv, 480));
        toca = (toca + paso).max(Instant::now());
        std::thread::sleep(toca.saturating_duration_since(Instant::now()));
        let mut fallos = 0;
        tam = loop {
            match fuente(&mut b) {
                Some(t) => break t,
                None if fallos > 100 || !e.activo(q) => return None,
                None => {
                    fallos += 1;
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        };
    }
    Some(())
}

/// Pasa la imagen a RGBA ya al tamaño en que se va a ver.
pub(crate) fn reducir(y: &impl YUVSource, tope: u32) -> Cuadro {
    let (w, h) = y.dimensions();
    let an = w.min(tope.max(160) as usize);
    let al = (h * an / w).max(1);
    let (sy, su, sv) = y.strides();
    let (py, pu, pv) = (y.y(), y.u(), y.v());
    let eje = |n: usize, de: usize| -> Vec<(usize, usize, i32)> {
        (0..n)
            .map(|i| {
                let p = ((i * 2 + 1) * de * 128 / n).saturating_sub(128);
                let a = (p >> 8).min(de - 1);
                (a, (a + 1).min(de - 1), (p & 255) as i32)
            })
            .collect()
    };
    let xs = eje(an, w);
    let mut rgba = Vec::with_capacity(an * al * 4);
    for (y0, y1, fy) in eje(al, h) {
        let (a, b) = (&py[y0 * sy..y0 * sy + w], &py[y1 * sy..y1 * sy + w]);
        let (u, v) = (&pu[y0 / 2 * su..], &pv[y0 / 2 * sv..]);
        for &(x0, x1, fx) in &xs {
            let m = |f: &[u8]| f[x0] as i32 * (256 - fx) + f[x1] as i32 * fx;
            let l = (((m(a) * (256 - fy) + m(b) * fy) >> 16) - 16) * 298;
            let (cu, cv) = (u[x0 / 2] as i32 - 128, v[x0 / 2] as i32 - 128);
            let c = |n: i32| ((n + 128) >> 8).clamp(0, 255) as u8;
            rgba.extend([c(l + 409 * cv), c(l - 100 * cu - 208 * cv), c(l + 516 * cu), 255]);
        }
    }
    Cuadro { ancho: an as u32, alto: al as u32, rgba }
}

/// Las partes (NAL) de una trama H.264, sin el separador.
pub(crate) fn partes(b: &[u8]) -> impl Iterator<Item = &[u8]> {
    let busca = |d: usize| b.get(d..).and_then(|r| r.windows(3).position(|x| x == [0, 0, 1])).map(|i| d + i);
    let mut i = busca(0);
    std::iter::from_fn(move || {
        let a = i? + 3;
        i = busca(a);
        Some(&b[a..i.unwrap_or(b.len())])
    })
}
/// Si la trama se puede ver sin las anteriores.
pub(crate) fn es_clave(b: &[u8]) -> bool {
    partes(b).take(4).any(|n| n.first().is_some_and(|x| matches!(x & 31, 5 | 7)))
}

/// Descodifica en su propio hilo; `meter` devuelve false si hay que pedir una imagen completa.
pub struct Receptor {
    cola: SyncSender<Trozo>,
    /// Tramas que esperan a descodificarse.
    n: Arc<AtomicUsize>,
    mal: Arc<AtomicBool>,
}
impl Receptor {
    pub fn new(ses: String, flujo: String, e: Arc<Emisor>) -> Self {
        let (cola, rx) = sync_channel(90);
        let (n, mal) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
        let (a, b) = (n.clone(), mal.clone());
        std::thread::spawn(move || recibir(e, ses, flujo, rx, a, b));
        Self { cola, n, mal }
    }
    /// `seguida`: no falta nada entre la anterior y esta.
    pub fn meter(&self, b: Arc<[u8]>, seguida: bool) -> bool {
        self.n.fetch_add(1, Relaxed);
        let lleno = self.cola.try_send((b, seguida)).is_err();
        if lleno {
            self.n.fetch_sub(1, Relaxed);
        }
        !self.mal.swap(false, Relaxed) && !lleno
    }
}
#[cfg(windows)]
use crate::win::recibe::recibir;
#[cfg(not(windows))]
fn recibir(e: Arc<Emisor>, ses: String, flujo: String, rx: std::sync::mpsc::Receiver<Trozo>, cola: Arc<AtomicUsize>, mal: Arc<AtomicBool>) {
    let Ok(mut d) = openh264::decoder::Decoder::new() else { return };
    let (mut ultimo, mut espera) = (Instant::now() - Duration::from_secs(1), true);
    while let Ok((b, seguida)) = rx.recv() {
        let atrasada = cola.fetch_sub(1, Relaxed) > 1;
        espera = !es_clave(&b) && (espera || !seguida);
        if espera {
            mal.store(true, Relaxed);
            continue;
        }
        match d.decode(&b) {
            Ok(Some(y)) if !atrasada && ultimo.elapsed() > Duration::from_millis(15) => {
                ultimo = Instant::now();
                (e.pintor)(&ses, &flujo, reducir(&y, e.anchura.load(Relaxed)));
            }
            Ok(_) => {}
            Err(_) => espera = true,
        }
    }
}

/// Lo que se puede compartir ahora: pantallas y ventanas, con su miniatura.
pub fn fuentes() -> Vec<Fuente> {
    #[cfg(feature = "prueba")]
    if std::env::var_os("PANTALLA_REAL").is_none() {
        let f = |id: &str, nombre: &str, c: [u8; 4]| Fuente { id: id.into(), nombre: nombre.into(), pantalla: id.starts_with('p'), ancho: 160, alto: 90, rgba: c.repeat(160 * 90) };
        return vec![f("p:1", "Pantalla 1 (640 × 360)", [30, 120, 220, 255]), f("p:2", "Pantalla 2 (800 × 600)", [30, 180, 60, 255]), f("v:1", "Juego de prueba", [200, 60, 60, 255]), f("v:2", "Documento quieto", [230, 230, 230, 255])];
    }
    #[cfg(windows)]
    return crate::win::captura::fuentes();
    #[cfg(not(windows))]
    vec![]
}
/// Una foto de la pantalla: ancho, alto y RGBA.
pub fn captura() -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(feature = "prueba")]
    {
        let mut b = vec![];
        let (w, h) = fingida("p:1")(&mut b)?;
        return Some((w as u32, h as u32, b));
    }
    #[cfg(all(windows, not(feature = "prueba")))]
    return crate::win::captura::foto();
    #[cfg(not(any(windows, feature = "prueba")))]
    None
}
/// Pantallas y ventanas de mentira: una franja que se mueve, con el momento escrito.
#[cfg(feature = "prueba")]
pub(crate) fn fingida(id: &str) -> Imagenes {
    use crate::marca;
    let mut n = 0usize;
    if std::env::var_os("PANTALLA_GRANDE").is_some() {
        return Box::new(move |b| {
            n += 1;
            b.clear();
            for y in 0..99usize {
                let fila: Vec<u8> = (0..1920usize).flat_map(|x| {
                    let v = if ((x + n * 6) / 7 * 31 + y * 17) % 5 < 2 { 235 } else { 25 };
                    [v, v, if x < 960 { 220 } else { v }, 255]
                }).collect();
                (0..if y < 98 { 11 } else { 2 }).for_each(|_| b.extend_from_slice(&fila));
            }
            marca::poner(b, 1920, 1080, marca::ahora());
            Some((1920, 1080))
        });
    }
    let (w, h, c, quieta): (usize, usize, [u8; 4], bool) = match id {
        "cam" => (640, 360, [40, 40, 220, 255], false),
        "p:2" => (800, 600, [60, 180, 30, 255], false),
        "v:1" => (480, 700, [60, 60, 200, 255], false),
        "v:2" => (640, 480, [230, 230, 230, 255], true),
        "v:cerrada" => return Box::new(move |b| { n += 1; b.resize(640 * 360 * 4, 90); (n < 30).then_some((640, 360)) }),
        _ => (640, 360, [220, 120, 30, 255], false),
    };
    let id = id.to_string();
    Box::new(move |b| {
        n += 4;
        if quieta && n > 4 {
            return Some((0, 0));
        }
        b.clear();
        let fila: Vec<u8> = (0..w).flat_map(|x| if x.abs_diff(n % w) < 40 { [255; 4] } else { c }).collect();
        (0..h).for_each(|_| b.extend_from_slice(&fila));
        if id != "cam" {
            marca::poner(b, w, h, marca::ahora());
        }
        Some((w, h))
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn va_y_vuelve() {
        let (tx, rx) = std::sync::mpsc::channel();
        let e = Emisor::new(Arc::new(move |s, _, c| drop(tx.send((s.to_string(), c)))));
        let mut t = e.tramas.subscribe();
        assert!(e.encender(Que::Cam, "x".into()));
        let r = Receptor::new("otro".into(), "x".into(), e.clone());
        let fin = Instant::now() + Duration::from_secs(5);
        let mut bien = false;
        while Instant::now() < fin && !bien {
            while let Ok((_, b, _)) = t.try_recv() {
                r.meter(b, true);
            }
            while let Ok((s, c)) = rx.try_recv() {
                assert_eq!(c.rgba.len(), (c.ancho * c.alto * 4) as usize);
                let p = &c.rgba[c.rgba.len() / 2..][..4];
                bien |= s == "otro" && p[0] > 180 && p[1] < 90 && p[2] < 90;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        e.apagar(Que::Cam);
        assert!(bien);
    }

    /// Lo que ve quien mira: tamaño, color de un punto, momento escrito y retraso en milisegundos.
    #[cfg(windows)]
    #[test]
    fn pantalla_va_y_vuelve() {
        use crate::marca;
        let (tx, rx) = std::sync::mpsc::channel();
        let e = Emisor::new(Arc::new(move |s, _, c| drop(tx.send((s.to_string(), c, marca::ahora())))));
        e.anchura.store(640, Relaxed);
        *e.calidad.lock().unwrap() = Calidad { ancho: 1920, alto: 1080, fps: 60, bits: 10_000_000, fluida: true };
        let mut t = e.tramas.subscribe();
        let elige = |id: &str| {
            *e.elegida.lock().unwrap() = (id.into(), false);
            e.version.fetch_add(1, Relaxed);
        };
        let r = Receptor::new("otro".into(), "pan-x".into(), e.clone());
        let mut ver = |que: &str, tam: (u32, u32), color: Option<[u8; 3]>, seg: f32| {
            let (fin, ini) = (Instant::now() + Duration::from_secs_f32(seg), Instant::now());
            let (mut n, mut propias, mut retraso, mut bytes, mut bien) = (0, 0, vec![], 0, 0);
            while Instant::now() < fin {
                while let Ok((_, b, _)) = t.try_recv() {
                    bytes += b.len();
                    if !r.meter(b, true) {
                        e.clave[1].store(true, Relaxed);
                    }
                }
                while let Ok((s, c, en)) = rx.try_recv() {
                    if s.is_empty() {
                        propias += 1;
                        continue;
                    }
                    n += 1;
                    assert_eq!(c.rgba.len(), (c.ancho * c.alto * 4) as usize);
                    let p = &c.rgba[((c.alto * 3 / 4 * c.ancho + c.ancho / 2) * 4) as usize..][..3];
                    let blanco = p.iter().all(|x| *x > 225);
                    if (c.ancho, c.alto) == tam && (blanco || color.is_none_or(|k| k.iter().zip(p).all(|(a, b)| a.abs_diff(*b) < 14))) {
                        bien += 1;
                    }
                    if let Some(m) = marca::leer(&c.rgba, c.ancho as usize, c.alto as usize) {
                        retraso.push(en.wrapping_sub(m) as f32 / 10.0);
                    }
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            retraso.sort_by(f32::total_cmp);
            println!("{que}: {:.1} fps, bien {bien} de {n}, propias {propias}, {} kbps, retraso {:?} ms", n as f32 / ini.elapsed().as_secs_f32(), (bytes as f32 * 0.008 / seg) as u32, retraso.get(retraso.len() / 2).zip(retraso.last()));
            (n, bien, propias)
        };
        assert!(e.encender(Que::Pan, "pan-x".into()));
        let (n, bien, propias) = ver("pantalla", (640, 360), Some([30, 120, 220]), 2.0);
        assert!(n > 40 && bien > n * 8 / 10 && propias > 10, "{n} {bien} {propias}");
        elige("p:2");
        let (n, bien, _) = ver("otra sin cortar", (640, 480), Some([30, 180, 60]), 2.0);
        assert!(n > 40 && bien > n / 2, "{n} {bien}");
        elige("v:1");
        let (n, bien, _) = ver("ventana de pie", (480, 700), Some([200, 60, 60]), 2.0);
        assert!(n > 40 && bien > n / 2, "{n} {bien}");
        elige("v:2");
        let (n, bien, _) = ver("quieta", (640, 480), Some([230, 230, 230]), 2.0);
        assert!((2..30).contains(&n) && bien > 1, "{n} {bien}");
        e.clave[1].store(true, Relaxed);
        let (n, ..) = ver("quieta y piden clave", (640, 480), None, 0.3);
        assert!(n > 0);
        assert!(e.activo(Que::Pan) && !e.cerrada.load(Relaxed));
        elige("v:cerrada");
        ver("se cierra", (640, 360), None, 1.5);
        assert!(!e.activo(Que::Pan) && e.cerrada.load(Relaxed));
    }

    /// A mano, con una ventana propia: `PANTALLA_REAL=1 FUENTE=v:<ventana> SEG=6 cargo test real -- --ignored --nocapture`.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn real() {
        use crate::marca;
        let de = |k: &str, d: &str| std::env::var(k).unwrap_or(d.into());
        let (tx, rx) = std::sync::mpsc::channel();
        let e = Emisor::new(Arc::new(move |s, _, c| if !s.is_empty() { drop(tx.send((c, marca::ahora()))) }));
        e.anchura.store(960, Relaxed);
        let fps = de("FPS", "60").parse().unwrap();
        *e.calidad.lock().unwrap() = Calidad { ancho: 1920, alto: 1080, fps, bits: 10_000_000, fluida: true };
        *e.elegida.lock().unwrap() = (de("FUENTE", ""), false);
        let mut t = e.tramas.subscribe();
        let ini = Instant::now();
        assert!(e.encender(Que::Pan, "pan-x".into()));
        println!("empieza en {:?}", ini.elapsed());
        let r = Receptor::new("otro".into(), "pan-x".into(), e.clone());
        for s in 0..de("SEG", "6").parse().unwrap() {
            let fin = Instant::now() + Duration::from_secs(1);
            let (mut n, mut tramas, mut bytes, mut claves, mut tams, mut retraso, mut huecos, mut antes) = (0, 0, 0, 0, vec![], vec![], vec![], None::<u32>);
            while Instant::now() < fin {
                while let Ok((_, b, _)) = t.try_recv() {
                    (tramas, bytes, claves) = (tramas + 1, bytes + b.len(), claves + es_clave(&b) as u32);
                    if !r.meter(b, true) {
                        e.clave[1].store(true, Relaxed);
                    }
                }
                while let Ok((c, en)) = rx.try_recv() {
                    n += 1;
                    if !tams.contains(&(c.ancho, c.alto)) {
                        tams.push((c.ancho, c.alto));
                    }
                    if let Some(m) = marca::leer(&c.rgba, c.ancho as usize, c.alto as usize) {
                        retraso.push(en.wrapping_sub(m) as f32 / 10.0);
                    }
                    huecos.extend(antes.replace(en).map(|a| en.wrapping_sub(a) as f32 / 10.0));
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            retraso.sort_by(f32::total_cmp);
            huecos.sort_by(f32::total_cmp);
            println!("{s}: {n} fps, {tramas} tramas ({claves} claves) {} kbps, {tams:?}, retraso {:?}, entre imágenes {:?}, activo {}", bytes * 8 / 1000, retraso.get(retraso.len() / 2).zip(retraso.last()), huecos.get(huecos.len() / 2).zip(huecos.last()), e.activo(Que::Pan));
        }
        e.apagar(Que::Pan);
        std::thread::sleep(Duration::from_millis(300));
    }
}
