//! Envía la pantalla: captura, escala, codifica (en la tarjeta si se puede) y enseña la vista propia.
use super::{
    captura::{girar, Captura, Toma},
    cod::Cod,
    gpu::{encajar, hilo, Conversor, Gpu, Tam},
    muestra::Muestra,
};
use crate::video::{reducir, Calidad, Emisor, Que};
use openh264::{
    encoder::{BitRate, Complexity, Encoder, EncoderConfig, FrameRate, Profile, SpsPpsStrategy, UsageType},
    formats::{BgraSliceU8, YUVBuffer, YUVSlices, YUVSource},
    OpenH264API,
};
use std::{
    sync::{
        atomic::Ordering::Relaxed,
        mpsc::{sync_channel, Sender, SyncSender},
        Arc,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{Error, Result},
    Win32::Graphics::{Direct3D11::*, Dxgi::Common::*},
};

/// Cuándo se vuelve a mandar una imagen quieta: primero para que gane nitidez y luego por si se perdió por el camino.
const REPITE: [u64; 7] = [40, 50, 70, 100, 150, 250, 400];

fn suave(fps: u32, bits: u32, fluida: bool) -> Option<Encoder> {
    let uso = if fluida { UsageType::CameraVideoRealTime } else { UsageType::ScreenContentRealTime };
    let c = EncoderConfig::new().bitrate(BitRate::from_bps(bits)).max_frame_rate(FrameRate::from_hz(fps as f32)).usage_type(uso).profile(Profile::Baseline).sps_pps_strategy(SpsPpsStrategy::ConstantId).num_threads(4).complexity(Complexity::Low);
    Encoder::with_api_config(OpenH264API::from_source(), c).ok()
}

enum Codifica {
    Duro(Cod),
    /// OpenH264 con la imagen traída de la tarjeta.
    Suave(Encoder, ID3D11Texture2D, Vec<u8>),
}
/// Todo lo que depende del tamaño en que se envía.
struct Lienzo {
    tam: Tam,
    nv: [ID3D11Texture2D; 3],
    i: usize,
    conv: Option<Conversor>,
    subida: Option<(ID3D11Texture2D, Tam)>,
    cod: Codifica,
}
impl Lienzo {
    fn new(g: &Arc<Gpu>, tam: Tam, c: &Calidad, bits: u32) -> Result<Self> {
        let t = || g.textura(tam, DXGI_FORMAT_NV12, D3D11_BIND_RENDER_TARGET);
        let cod = match Cod::new(g, tam, c.fps, bits) {
            Ok(c) => Codifica::Duro(c),
            Err(e) => {
                eprintln!("codificador: {e}");
                Codifica::Suave(suave(c.fps, bits, c.fluida).ok_or_else(Error::empty)?, g.lectura(tam, DXGI_FORMAT_NV12)?, vec![])
            }
        };
        Ok(Self { tam, nv: [t()?, t()?, t()?], i: 0, conv: None, subida: None, cod })
    }
    fn poner(&mut self, g: &Gpu, t: &ID3D11Texture2D, usa: Tam) -> Result<()> {
        let mut q = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: puntero de salida local.
        unsafe { t.GetDesc(&mut q) };
        let de = (q.Width, q.Height);
        if self.conv.as_ref().is_none_or(|c| c.de != de) {
            self.conv = Some(Conversor::new(g, de, self.tam, true)?);
        }
        self.i = (self.i + 1) % 3;
        self.conv.as_ref().ok_or_else(Error::empty)?.pasar(g, t, 0, usa, &self.nv[self.i], encajar(usa, self.tam))
    }
    fn subir(&mut self, g: &Gpu, b: &[u8], t: Tam) -> Result<()> {
        if self.subida.as_ref().is_none_or(|s| s.1 != t) {
            self.subida = Some((g.textura(t, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE)?, t));
        }
        let s = self.subida.as_ref().ok_or_else(Error::empty)?.0.clone();
        // SAFETY: `b` tiene t.0 * t.1 * 4 bytes.
        unsafe { g.c.UpdateSubresource(&s, 0, None, b.as_ptr().cast(), t.0 * 4, 0) };
        self.poner(g, &s, t)
    }
    fn codificar(&mut self, g: &Gpu, clave: bool) -> Result<Vec<Vec<u8>>> {
        let t = &self.nv[self.i];
        match &mut self.cod {
            Codifica::Duro(c) => c.pasar(t, clave),
            Codifica::Suave(c, lee, b) => {
                let (w, h) = (self.tam.0 as usize, self.tam.1 as usize);
                b.resize(w * h * 3 / 2, 0);
                g.leer(t, lee, |p, paso| {
                    let (y, uv) = b.split_at_mut(w * h);
                    let (u, v) = uv.split_at_mut(w * h / 4);
                    // SAFETY: NV12 de w x h: las filas de luz y, detrás, las de color, cada una de `paso` bytes.
                    let f = |i: usize| unsafe { std::slice::from_raw_parts(p.add(i * paso), w) };
                    y.chunks_exact_mut(w).enumerate().for_each(|(i, y)| y.copy_from_slice(f(i)));
                    for (i, (u, v)) in u.chunks_exact_mut(w / 2).zip(v.chunks_exact_mut(w / 2)).enumerate() {
                        for ((u, v), c) in u.iter_mut().zip(v).zip(f(h + i).chunks_exact(2)) {
                            (*u, *v) = (c[0], c[1]);
                        }
                    }
                })?;
                if clave {
                    c.force_intra_frame();
                }
                let (y, uv) = b.split_at(w * h);
                let (u, v) = uv.split_at(w * h / 4);
                let x = c.encode(&YUVSlices::new((y, u, v), (w, h), (w, w / 2, w / 2))).map_err(|_| Error::empty())?.to_vec();
                Ok(if x.is_empty() { vec![] } else { vec![x] })
            }
        }
    }
}

/// Tamaño en que se envía una imagen de `t` puntos: cabe en la calidad elegida y es par.
fn medida(t: Tam, c: &Calidad) -> Tam {
    let en = girar(t, (c.ancho, c.alto));
    let f = (en.0 as f64 / t.0.max(1) as f64).min(en.1 as f64 / t.1.max(1) as f64).min(1.0);
    let par = |n: u32, min: u32| ((n as f64 * f).round() as u32 & !1).max(min);
    (par(t.0, 160), par(t.1, 96))
}
/// Las ventanas pequeñas no necesitan tanto caudal como una pantalla entera.
fn caudal(t: Tam, c: &Calidad, tope: u32) -> u32 {
    let parte = (t.0 * t.1) as f32 / (c.ancho * c.alto).max(1) as f32;
    ((c.bits as f32 * parte.clamp(0.3, 1.0)) as u32).min(if tope > 0 { tope } else { u32::MAX }).max(150_000)
}

/// Captura y envía hasta que se apague. Avisa por `listo` de si se ha podido empezar.
pub fn pantalla(e: &Arc<Emisor>, flujo: &str, listo: Sender<bool>) {
    hilo();
    let mut empezado = Some(listo);
    let mut g = Gpu::pedir();
    let mut fallos = 0;
    loop {
        let r = match &g {
            Some(g) => con_grafica(e, flujo, g, &mut empezado),
            None => sin_grafica(e, flujo, &mut empezado),
        };
        match r {
            // Se ha estropeado la tarjeta o su controlador: se vuelve a empezar y, si no hay manera, sin ella.
            Some(Err(x)) => {
                eprintln!("pantalla: {x}");
                fallos += 1;
                g = None;
                std::thread::sleep(Duration::from_millis(200));
                if fallos < 4 {
                    g = Gpu::pedir();
                }
            }
            _ => break,
        }
        if empezado.is_none() && !e.activo(Que::Pan) {
            break;
        }
    }
    if let Some(l) = empezado {
        let _ = l.send(false);
    }
    e.apagar(Que::Pan);
}

fn abrir(e: &Emisor, g: Option<&Arc<Gpu>>, c: &Calidad) -> Option<Captura> {
    let id = e.elegida.lock().unwrap().0.clone();
    #[cfg(feature = "prueba")]
    if std::env::var_os("PANTALLA_REAL").is_none() {
        return Some(Captura::Fingida(crate::video::fingida(&id), vec![]));
    }
    Captura::abrir(&id, g, (c.ancho, c.alto), c.fps)
}
/// Da por empezado el envío: ya hay una imagen.
fn empieza(e: &Arc<Emisor>, l: &mut Option<Sender<bool>>) {
    if let Some(l) = l.take() {
        e.quiere.send_modify(|v| v[Que::Pan as usize] = true);
        let x = e.clone();
        std::thread::spawn(move || crate::video::sonar(x));
        let _ = l.send(true);
    }
}

/// None: ya no se comparte. Error: algo de la tarjeta ha fallado.
fn con_grafica(e: &Arc<Emisor>, flujo: &str, g: &Arc<Gpu>, empezado: &mut Option<Sender<bool>>) -> Option<Result<()>> {
    let mut version = e.version.load(Relaxed);
    let mut c = *e.calidad.lock().unwrap();
    let mut cap = abrir(e, Some(g), &c)?;
    let mut l: Option<Lienzo> = None;
    let mut muestra = Muestra::new(String::new(), flujo.into(), Duration::from_millis(66));
    let (abierta, paso) = (Instant::now(), |c: &Calidad| Duration::from_micros(1_000_000 / c.fps.clamp(5, 60) as u64));
    let (mut toca, mut ultima, mut clave_en) = (abierta, abierta, abierta - Duration::from_secs(1));
    let (mut repetidas, mut bits, mut cambio) = (0, 0, None::<(Tam, Instant)>);
    loop {
        if empezado.is_none() && !e.activo(Que::Pan) {
            return None;
        }
        if empezado.is_some() && abierta.elapsed() > Duration::from_secs(5) {
            return None;
        }
        let v = e.version.load(Relaxed);
        if v != version {
            version = v;
            c = *e.calidad.lock().unwrap();
            // Si lo nuevo no se puede capturar, se sigue con lo de antes.
            if let Some(n) = abrir(e, Some(g), &c) {
                cap = n;
            }
            (bits, cambio) = (0, None);
        }
        std::thread::sleep(toca.saturating_duration_since(Instant::now()));
        let toma = cap.toma(Duration::from_millis(12));
        let nueva = match toma {
            Toma::Fin => {
                e.cerrada.store(true, Relaxed);
                return None;
            }
            Toma::Nada => false,
            Toma::Gpu { .. } | Toma::Cpu(_) => true,
        };
        let t = match &toma {
            Toma::Gpu { usa, .. } => Some(*usa),
            Toma::Cpu(t) => Some(*t),
            _ => None,
        };
        if let Some(t) = t {
            let m = medida(t, &c);
            // Mientras se cambia el tamaño de una ventana se encaja en el de antes; al quedarse quieta se pasa al nuevo.
            let ya = match &l {
                None => true,
                Some(l) if l.tam == m => {
                    cambio = None;
                    false
                }
                Some(_) => match cambio {
                    Some((a, en)) if a == m => en.elapsed() > Duration::from_millis(350) || bits == 0,
                    _ => {
                        cambio = Some((m, Instant::now()));
                        bits == 0
                    }
                },
            };
            if ya {
                drop(l.take());
                bits = caudal(m, &c, e.tope.load(Relaxed));
                cambio = None;
                l = match Lienzo::new(g, m, &c, bits) {
                    Ok(l) => Some(l),
                    Err(x) => return Some(Err(x)),
                };
            }
            let l = l.as_mut()?;
            let r = match &toma {
                Toma::Gpu { t, usa, .. } => l.poner(g, t, *usa),
                _ => l.subir(g, cap.puntos(), t),
            };
            if let Err(x) = r {
                return Some(Err(x));
            }
        }
        drop(toma);
        let Some(l) = l.as_mut() else { continue };
        let quieta = ultima.elapsed();
        if nueva {
            repetidas = 0;
        } else if cambio.is_some_and(|(_, en)| en.elapsed() > Duration::from_millis(350)) {
            // La ventana se ha quedado quieta con otro tamaño: se vuelve a pedir la imagen.
            version = version.wrapping_sub(1);
            continue;
        }
        let pide = e.clave[Que::Pan as usize].load(Relaxed) && clave_en.elapsed() > Duration::from_millis(250);
        if !nueva && !pide && quieta < Duration::from_millis(REPITE.get(repetidas).copied().unwrap_or(1000)) {
            continue;
        }
        let b = caudal(l.tam, &c, e.tope.load(Relaxed));
        if b.abs_diff(bits) > bits / 20 {
            bits = b;
            match &mut l.cod {
                Codifica::Duro(x) => x.bits(b),
                Codifica::Suave(x, ..) => drop(suave(c.fps, b, c.fluida).map(|n| *x = n)),
            }
        }
        if pide {
            e.clave[Que::Pan as usize].store(false, Relaxed);
            clave_en = Instant::now();
        }
        ultima = Instant::now();
        let paso = paso(&c);
        toca = toca.max(ultima - paso / 2) + paso;
        repetidas += 1;
        match l.codificar(g, pide) {
            Ok(v) => {
                empieza(e, empezado);
                let t = e.nacido.elapsed().as_micros() as u64 * 9 / 100;
                v.into_iter().for_each(|v| drop(e.tramas.send((Que::Pan, v.into(), t))));
            }
            Err(x) => return Some(Err(x)),
        }
        if nueva {
            muestra.poner(e, g, &l.nv[l.i], 0, l.tam);
        }
    }
}

/// Todo por procesador: GDI y OpenH264.
fn sin_grafica(e: &Arc<Emisor>, flujo: &str, empezado: &mut Option<Sender<bool>>) -> Option<Result<()>> {
    let mut version = e.version.load(Relaxed);
    let mut c = *e.calidad.lock().unwrap();
    let mut cap = abrir(e, None, &c)?;
    let paso = |c: &Calidad| Duration::from_micros(1_000_000 / c.fps.clamp(5, 60) as u64);
    let mut bits = caudal((c.ancho, c.alto), &c, e.tope.load(Relaxed));
    let mut cod = suave(c.fps, bits, c.fluida)?;
    let mut yuv = Arc::new(YUVBuffer::new(2, 2));
    let (mut toca, mut ultima, mut vista, mut clave_en, mut repetidas) = (Instant::now(), Instant::now(), None::<Instant>, None::<Instant>, 0);
    let espejo = mirador(e, flujo);
    let mut hay = false;
    loop {
        if empezado.is_none() && !e.activo(Que::Pan) {
            return None;
        }
        let v = e.version.load(Relaxed);
        if v != version {
            version = v;
            c = *e.calidad.lock().unwrap();
            if let Some(n) = abrir(e, None, &c) {
                cap = n;
            }
            cod = suave(c.fps, bits, c.fluida)?;
        }
        std::thread::sleep(toca.saturating_duration_since(Instant::now()));
        let nueva = match cap.toma(Duration::from_millis(12)) {
            Toma::Fin => {
                e.cerrada.store(true, Relaxed);
                return None;
            }
            Toma::Cpu((w, h)) => {
                let t = (w as usize, h as usize);
                if yuv.dimensions() != t || Arc::get_mut(&mut yuv).is_none() {
                    yuv = Arc::new(YUVBuffer::new(t.0, t.1));
                }
                Arc::get_mut(&mut yuv)?.read_bgra8(BgraSliceU8::new(cap.puntos(), t));
                (repetidas, hay) = (0, true);
                true
            }
            _ => false,
        };
        let pide = e.clave[Que::Pan as usize].load(Relaxed) && clave_en.is_none_or(|t| t.elapsed() > Duration::from_millis(250));
        if !hay || !nueva && !pide && ultima.elapsed() < Duration::from_millis(REPITE.get(repetidas).copied().unwrap_or(1000)) {
            continue;
        }
        let b = caudal((c.ancho, c.alto), &c, e.tope.load(Relaxed));
        if b.abs_diff(bits) > bits / 10 {
            bits = b;
            cod = suave(c.fps, bits, c.fluida)?;
        }
        if pide {
            e.clave[Que::Pan as usize].store(false, Relaxed);
            clave_en = Some(Instant::now());
            cod.force_intra_frame();
        }
        ultima = Instant::now();
        toca = toca.max(ultima - paso(&c) / 2) + paso(&c);
        repetidas += 1;
        if let Ok(x) = cod.encode(&*yuv) {
            let v = x.to_vec();
            if !v.is_empty() {
                empieza(e, empezado);
                let _ = e.tramas.send((Que::Pan, v.into(), e.nacido.elapsed().as_micros() as u64 * 9 / 100));
            }
        }
        if nueva && vista.is_none_or(|v| v.elapsed() > Duration::from_millis(60)) {
            vista = Some(Instant::now());
            let _ = espejo.try_send(yuv.clone());
        }
    }
}
/// Pinta la pantalla propia en otro hilo, para no frenar lo que se envía.
fn mirador(e: &Arc<Emisor>, flujo: &str) -> SyncSender<Arc<YUVBuffer>> {
    let (tx, rx) = sync_channel::<Arc<YUVBuffer>>(1);
    let (e, flujo) = (e.clone(), flujo.to_string());
    std::thread::spawn(move || {
        for y in rx {
            (e.pintor)("", &flujo, reducir(&*y, e.anchura.load(Relaxed)));
        }
    });
    tx
}
