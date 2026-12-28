use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
};
use opus_pure::{Application, OpusEncoder};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::sync::broadcast;

/// Paquete de Opus y su momento, en muestras.
pub type Trama = (Arc<[u8]>, u64);
pub const HZ: u32 = 48_000;
pub const PASO: usize = 480;
const LLENO: usize = PASO * 6;
const TOPE: usize = PASO * 25;
/// Delante de la sesión, en las pistas con el sonido de una pantalla.
pub const PAN: &str = "pan:";

#[derive(Default)]
struct Pista {
    cola: VecDeque<f32>,
    suena: bool,
    nivel: f32,
    ultima: Option<Instant>,
}
#[derive(Default)]
pub struct Mesa {
    pub mudo: AtomicBool,
    pub sordo: AtomicBool,
    pub sin_micro: AtomicBool,
    pub habla_mudo: AtomicBool,
    fin: AtomicBool,
    nivel: AtomicU32,
    pistas: Mutex<HashMap<String, Pista>>,
    volumen: Mutex<HashMap<String, f32>>,
    eco: Mutex<VecDeque<f32>>,
}

fn pico(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |a, b| a.max(b.abs()))
}
impl Mesa {
    /// `pista` es «sesión/medio».
    pub fn meter(&self, pista: &str, x: &[f32]) {
        let mut p = self.pistas.lock().unwrap();
        let p = p.entry(pista.into()).or_default();
        p.ultima = Some(Instant::now());
        p.nivel = pico(x).max(p.nivel * 0.8);
        p.cola.extend(x);
        if p.cola.len() > TOPE {
            p.cola.drain(..p.cola.len() - LLENO);
        }
    }
    pub fn quitar(&self, ses: &str) {
        self.pistas.lock().unwrap().retain(|k, _| k.split('/').next().map(|k| k.trim_start_matches(PAN)) != Some(ses));
    }
    /// Si llega sonido de lo que comparte esa persona.
    pub fn pantalla_suena(&self, ses: &str) -> bool {
        let q = format!("{PAN}{ses}/");
        self.pistas.lock().unwrap().iter().any(|(k, p)| k.starts_with(&q) && p.ultima.is_some_and(|t| t.elapsed() < Duration::from_secs(3)))
    }
    pub fn volumen(&self, ses: &str, v: f32) {
        self.volumen.lock().unwrap().insert(ses.into(), v.clamp(0.0, 4.0));
    }
    /// Nivel propio (clave vacía) y de cada sesión.
    pub fn niveles(&self) -> HashMap<String, f32> {
        let mut n = HashMap::from([(String::new(), f32::from_bits(self.nivel.load(Relaxed)))]);
        for (k, p) in self.pistas.lock().unwrap().iter_mut().filter(|(k, _)| !k.starts_with(PAN)) {
            let v = n.entry(k.split('/').next().unwrap_or_default().into()).or_insert(0.0);
            *v = v.max(p.nivel);
            p.nivel *= 0.7;
        }
        n
    }
    fn mezclar(&self, sale: &mut [f32]) {
        sale.fill(0.0);
        let volumen = self.volumen.lock().unwrap();
        for (k, p) in self.pistas.lock().unwrap().iter_mut() {
            p.suena = if p.suena { !p.cola.is_empty() } else { p.cola.len() >= LLENO };
            if !p.suena {
                continue;
            }
            let v = volumen.get(k.split('/').next().unwrap_or_default()).copied().unwrap_or(1.0);
            let n = p.cola.len().min(sale.len());
            for (s, x) in sale.iter_mut().zip(p.cola.drain(..n)) {
                *s += x * v;
            }
        }
        let calla = self.sordo.load(Relaxed);
        sale.iter_mut().for_each(|s| *s = if calla { 0.0 } else { limitar(*s) });
    }
}

/// Redondea los picos en vez de cortarlos: al 400 % la voz no chirría.
fn limitar(s: f32) -> f32 {
    let a = s.abs();
    if a <= 0.8 { s } else { s.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh()) }
}

struct Cambio {
    paso: f64,
    pos: f64,
    antes: f32,
}
impl Cambio {
    fn new(de: u32, a: u32) -> Self {
        Self { paso: de as f64 / a as f64, pos: 0.0, antes: 0.0 }
    }
    fn pasar(&mut self, x: f32, mut sale: impl FnMut(f32)) {
        while self.pos < 1.0 {
            sale(self.antes + (x - self.antes) * self.pos as f32);
            self.pos += self.paso;
        }
        self.pos -= 1.0;
        self.antes = x;
    }
}

fn entrada<T: SizedSample>(d: &cpal::Device, c: StreamConfig, tx: mpsc::Sender<Vec<f32>>) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let n = c.channels as usize;
    let mut r = Cambio::new(c.sample_rate, HZ);
    d.build_input_stream(
        c,
        move |x: &[T], _: &_| {
            let mut v = Vec::with_capacity(x.len());
            for t in x.chunks_exact(n) {
                let m = t.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / n as f32;
                r.pasar(m, |y| v.push(y));
            }
            let _ = tx.send(v);
        },
        |e| otra_vez("micrófono", e),
        None,
    )
}
fn salida<T: SizedSample + FromSample<f32>>(d: &cpal::Device, c: StreamConfig, mesa: Arc<Mesa>) -> Result<Stream, cpal::Error> {
    let n = c.channels as usize;
    let mut r = Cambio::new(HZ, c.sample_rate);
    let mut hecho: VecDeque<f32> = VecDeque::new();
    let mut b = [0.0; PASO];
    d.build_output_stream(
        c,
        move |x: &mut [T], _: &_| {
            while hecho.len() < x.len() / n {
                mesa.mezclar(&mut b);
                {
                    let mut eco = mesa.eco.lock().unwrap();
                    eco.extend(b);
                    let sobra = eco.len().saturating_sub(HZ as usize / 2);
                    eco.drain(..sobra);
                }
                b.iter().for_each(|s| r.pasar(*s, |y| hecho.push_back(y)));
            }
            for (t, s) in x.chunks_exact_mut(n).zip(hecho.drain(..)) {
                t.fill(T::from_sample(s));
            }
        },
        |e| otra_vez("altavoz", e),
        None,
    )
}
macro_rules! segun {
    ($f:expr, $g:ident, $($a:expr),*) => {
        match $f {
            SampleFormat::I16 => $g::<i16>($($a),*),
            SampleFormat::I32 => $g::<i32>($($a),*),
            _ => $g::<f32>($($a),*),
        }
    };
}

/// Se ha desconectado un aparato: se vuelve a abrir el que haya.
fn otra_vez(que: &str, e: cpal::Error) {
    eprintln!("{que}: {e}");
    CAMBIOS.fetch_add(1, Relaxed);
}

/// Quita el eco y el ruido de tramas de 10 ms e iguala el volumen de la voz.
pub struct Limpieza {
    eco: Option<aec3::pipelines::linear::LinearPipeline>,
    ruido: limpia::Limpia,
    fuerza: f32,
}
impl Default for Limpieza {
    fn default() -> Self {
        let f = aec3::nodes::audio::AudioFormat::ten_ms(HZ, 1);
        Self { eco: aec3::pipelines::linear::builder(f, f).build().ok(), ruido: Default::default(), fuerza: 1.0 }
    }
}
impl Limpieza {
    pub fn suena(&mut self, x: &[f32]) {
        if let Some(e) = &mut self.eco {
            let _ = e.handle_render_frame(x);
        }
    }
    pub fn pasar(&mut self, x: &mut [f32]) {
        if let Some(e) = &mut self.eco {
            let mut y = vec![0.0; x.len()];
            if matches!(e.process_capture_frame(x, &mut y), Ok(true)) {
                x.copy_from_slice(&y);
            }
        }
        let modo = MODO.load(Relaxed);
        self.ruido.pasar(x, modo.into());
        if modo > 0 {
            self.igualar(x);
        }
    }
    /// Sube despacio a quien se oye bajo y baja deprisa a quien se oye fuerte.
    fn igualar(&mut self, x: &mut [f32]) {
        let r = (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt();
        if r > 0.006 {
            let meta = (0.1 / r).clamp(0.5, 5.0);
            self.fuerza += (meta - self.fuerza) * if meta < self.fuerza { 0.04 } else { 0.004 };
        }
        x.iter_mut().for_each(|s| *s = limitar(*s * self.fuerza));
    }
}

struct Codificador {
    opus: OpusEncoder,
    junta: Vec<f32>,
    sale: broadcast::Sender<Trama>,
    tiempo: u64,
    abierto: u32,
    callado: u32,
}
impl Codificador {
    fn new(sale: broadcast::Sender<Trama>) -> Option<Self> {
        let mut opus = OpusEncoder::new(HZ as i32, 1, Application::Voip).ok()?;
        opus.bitrate_bps = 40_000;
        opus.use_inband_fec = true;
        opus.packet_loss_perc = 5;
        Some(Self { opus, junta: vec![], sale, tiempo: 0, abierto: 0, callado: 0 })
    }
    fn abre(&mut self, x: &[f32]) -> bool {
        let (t, u) = (TECLA.load(Relaxed), f32::from_bits(UMBRAL.load(Relaxed)));
        let si = if t > 0 { pulsada(t) } else { pico(x) >= u };
        self.abierto = if si { 25 } else { self.abierto.saturating_sub(1) };
        self.abierto > 0
    }
    fn pasar(&mut self, mesa: &Mesa, x: &[f32]) {
        let mudo = !self.abre(x) || mesa.mudo.load(Relaxed);
        let antes = f32::from_bits(mesa.nivel.load(Relaxed));
        mesa.nivel.store(if mudo { 0.0 } else { pico(x).max(antes * 0.85) }.to_bits(), Relaxed);
        self.junta.extend(x.iter().map(|s| if mudo { 0.0 } else { *s }));
        if self.junta.len() >= PASO * 2 {
            self.callado = if mudo { self.callado + 1 } else { 0 };
            // En silencio basta un paquete por segundo.
            if self.callado < 5 || self.callado % 50 == 0 {
                let mut b = [0u8; 1275];
                if let Ok(n) = self.opus.encode(&self.junta, PASO * 2, &mut b) {
                    let _ = self.sale.send((b[..n].into(), self.tiempo));
                }
            }
            self.tiempo += PASO as u64 * 2;
            self.junta.clear();
        }
    }
}

static ELEGIDOS: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
static CAMBIOS: AtomicU32 = AtomicU32::new(0);
static MODO: AtomicU32 = AtomicU32::new(1);
static TECLA: AtomicU32 = AtomicU32::new(0);
static UMBRAL: AtomicU32 = AtomicU32::new(0);

/// Tecla que hay que mantener para hablar (0: ninguna) y volumen mínimo para que se oiga (0: siempre).
pub fn hablar(tecla: u32, umbral: f32) {
    TECLA.store(tecla, Relaxed);
    UMBRAL.store(umbral.to_bits(), Relaxed);
}
#[cfg(windows)]
pub fn pulsada(t: u32) -> bool {
    // SAFETY: solo consulta el estado de una tecla.
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(t as i32) < 0 }
}
#[cfg(windows)]
pub fn nombre_tecla(t: u32) -> String {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyNameTextW, MapVirtualKeyW, MAPVK_VK_TO_VSC_EX};
    if let Some(n) = [(4, "botón central del ratón"), (5, "botón 4 del ratón"), (6, "botón 5 del ratón")].iter().find(|x| x.0 == t) {
        return n.1.into();
    }
    let mut b = [0u16; 64];
    // SAFETY: el búfer es local y lleva su tamaño.
    let n = unsafe {
        let c = MapVirtualKeyW(t, MAPVK_VK_TO_VSC_EX);
        GetKeyNameTextW(((c & 0xff) << 16 | if c >> 8 > 0 { 1 << 24 } else { 0 }) as i32, &mut b)
    };
    if n > 0 { String::from_utf16_lossy(&b[..n as usize]) } else { format!("tecla {t}") }
}
#[cfg(not(windows))]
pub fn pulsada(_: u32) -> bool {
    true
}
#[cfg(not(windows))]
pub fn nombre_tecla(_: u32) -> String {
    String::new()
}

/// 0: no quita nada; 1: quita el ruido; 2: deja solo la voz de quien habla.
pub fn limpiar(modo: u32) {
    MODO.store(modo, Relaxed);
}

/// Micrófono y altavoz que se usan desde ahora (vacío: el del sistema).
pub fn elegir(micro: &str, altavoz: &str) {
    let mut e = ELEGIDOS.lock().unwrap();
    if (e.0.as_str(), e.1.as_str()) != (micro, altavoz) {
        *e = (micro.into(), altavoz.into());
        CAMBIOS.fetch_add(1, Relaxed);
    }
}
type Aparatos = Vec<(String, String)>;
/// Identificador y nombre de los micrófonos y de los altavoces conectados.
pub fn aparatos() -> (Aparatos, Aparatos) {
    if cfg!(feature = "prueba") {
        let l = |t: &str| (1..=2).map(|i| (format!("{t}{i}"), format!("{t} {i}"))).collect();
        return (l("Micro"), l("Cascos"));
    }
    let h = cpal::default_host();
    let ver = |d: cpal::Device| Some((d.id().ok()?.to_string(), d.description().ok()?.name().to_string()));
    (h.input_devices().map_or(vec![], |l| l.filter_map(ver).collect()), h.output_devices().map_or(vec![], |l| l.filter_map(ver).collect()))
}
fn aparato(id: &str) -> Option<cpal::Device> {
    if id.is_empty() { None } else { cpal::default_host().device_by_id(&id.parse().ok()?) }
}
pub(crate) fn altavoz() -> Option<cpal::Device> {
    let id = ELEGIDOS.lock().unwrap().1.clone();
    aparato(&id).or_else(|| cpal::default_host().default_output_device())
}
fn micro() -> Option<cpal::Device> {
    let id = ELEGIDOS.lock().unwrap().0.clone();
    aparato(&id).or_else(|| cpal::default_host().default_input_device())
}

fn abrir_salida(mesa: &Arc<Mesa>) -> Option<Stream> {
    let d = altavoz()?;
    let c = d.default_output_config().ok()?;
    let s = segun!(c.sample_format(), salida, &d, c.config(), mesa.clone()).ok()?;
    s.play().ok()?;
    Some(s)
}
fn abrir_entrada(tx: mpsc::Sender<Vec<f32>>) -> Option<Stream> {
    let d = micro()?;
    let c = d.default_input_config().ok()?;
    let s = segun!(c.sample_format(), entrada, &d, c.config(), tx).ok()?;
    s.play().ok()?;
    Some(s)
}

/// Abre el micrófono (en las pruebas, un tono fingido). Se cierra al soltar lo devuelto.
pub fn escuchar(tx: mpsc::Sender<Vec<f32>>) -> Option<Option<Stream>> {
    if !cfg!(feature = "prueba") {
        return abrir_entrada(tx).map(Some);
    }
    std::thread::spawn(move || {
        let mut n = 0u32;
        while tx.send((0..PASO as u32).map(|i| ((n + i) as f32 * 440.0 * std::f32::consts::TAU / HZ as f32).sin() * 0.3).collect()).is_ok() {
            n += PASO as u32;
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    Some(None)
}

/// Los aparatos que tocaría usar ahora: cambia al enchufar unos cascos o elegir otros en Windows.
fn firma() -> [Option<String>; 2] {
    [micro(), altavoz()].map(|d| d.and_then(|d| d.id().ok()).map(|i| i.to_string()))
}
fn real(mesa: Arc<Mesa>, mut cod: Codificador) {
    let (mut tx, mut rx) = mpsc::channel();
    let mut cambios = CAMBIOS.load(Relaxed);
    let mut _s = abrir_salida(&mesa);
    let mut e = abrir_entrada(tx);
    mesa.sin_micro.store(e.is_none(), Relaxed);
    let mut limpia = Limpieza::default();
    let mut junta: Vec<f32> = vec![];
    let (mut puestos, mut mirado, mut fuerte) = (firma(), Instant::now(), 0u32);
    while !mesa.fin.load(Relaxed) {
        let n = CAMBIOS.load(Relaxed);
        let mira = mirado.elapsed() > Duration::from_secs(2);
        if mira {
            mirado = Instant::now();
        }
        if mira && (n != cambios || e.is_none() || _s.is_none() || firma() != puestos) {
            cambios = n;
            puestos = firma();
            drop((_s.take(), e.take()));
            (tx, rx) = mpsc::channel();
            _s = abrir_salida(&mesa);
            e = abrir_entrada(tx);
            mesa.sin_micro.store(e.is_none(), Relaxed);
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(x) => junta.extend(x),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        }
        let mut i = 0;
        while junta.len() - i >= PASO {
            loop {
                let r: Vec<f32> = {
                    let mut eco = mesa.eco.lock().unwrap();
                    if eco.len() < PASO {
                        break;
                    }
                    eco.drain(..PASO).collect()
                };
                limpia.suena(&r);
            }
            limpia.pasar(&mut junta[i..i + PASO]);
            if mesa.mudo.load(Relaxed) && pico(&junta[i..i + PASO]) > 0.08 { fuerte += 2 } else { fuerte = fuerte.saturating_sub(1) }
            if fuerte > 160 {
                fuerte = 0;
                mesa.habla_mudo.store(true, Relaxed);
            }
            cod.pasar(&mesa, &junta[i..i + PASO]);
            i += PASO;
        }
        junta.drain(..i);
    }
}
fn fingido(mesa: Arc<Mesa>, mut cod: Codificador) {
    let (mut n, empieza) = (0u64, Instant::now());
    let mut b = [0.0; PASO];
    while !mesa.fin.load(Relaxed) {
        mesa.mezclar(&mut b);
        let x: Vec<f32> = (0..PASO as u64).map(|i| ((n * PASO as u64 + i) as f32 * 440.0 * std::f32::consts::TAU / HZ as f32).sin() * 0.3).collect();
        cod.pasar(&mesa, &x);
        n += 1;
        std::thread::sleep((empieza + Duration::from_millis(10 * n)).saturating_duration_since(Instant::now()));
    }
}

pub struct Audio {
    pub mesa: Arc<Mesa>,
    pub tramas: broadcast::Sender<Trama>,
}
impl Audio {
    pub fn abrir() -> Self {
        let mesa = Arc::new(Mesa::default());
        let (tramas, _) = broadcast::channel(16);
        if let Some(c) = Codificador::new(tramas.clone()) {
            let m = mesa.clone();
            std::thread::spawn(move || if cfg!(feature = "prueba") { fingido(m, c) } else { real(m, c) });
        }
        Self { mesa, tramas }
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        self.mesa.fin.store(true, Relaxed);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn quita_el_eco() {
        let mut l = Limpieza::default();
        let mut azar = 7u32;
        let mut ruido = || {
            azar = azar.wrapping_mul(1664525).wrapping_add(1013904223);
            (azar >> 16) as f32 / 65536.0 - 0.5
        };
        let (mut antes, mut despues) = (0.0, 0.0);
        for t in 0..600 {
            let x: Vec<f32> = (0..PASO).map(|_| ruido() * 0.4).collect();
            l.suena(&x);
            let mut y: Vec<f32> = x.iter().map(|s| s * 0.5).collect();
            if t > 400 {
                antes += y.iter().map(|s| s * s).sum::<f32>();
            }
            l.pasar(&mut y);
            if t > 400 {
                despues += y.iter().map(|s| s * s).sum::<f32>();
            }
        }
        assert!(despues < antes / 100.0, "{antes} -> {despues}");
    }
    #[test]
    fn cambia_la_frecuencia() {
        let mut c = Cambio::new(44_100, HZ);
        let mut n = 0;
        (0..44_100).for_each(|_| c.pasar(0.0, |_| n += 1));
        assert!((47_990..=48_010).contains(&n), "{n}");
    }
    #[test]
    fn mezcla() {
        let m = Mesa::default();
        let mut b = [0.0; PASO];
        m.meter("a/0", &[0.4; PASO]);
        m.mezclar(&mut b);
        assert_eq!(b[0], 0.0);
        m.meter("a/0", &[0.4; LLENO]);
        m.meter("b/0", &[0.2; LLENO]);
        m.volumen("b", 0.5);
        m.mezclar(&mut b);
        assert!((b[0] - 0.5).abs() < 1e-6);
        m.volumen("b", 4.0);
        m.meter("b/0", &[0.1; LLENO]);
        m.quitar("a");
        m.mezclar(&mut b);
        assert!(b.iter().all(|x| *x > 0.39 && *x <= 1.0));
        m.sordo.store(true, Relaxed);
        m.mezclar(&mut b);
        assert_eq!(b[0], 0.0);
    }
}
