use openh264::{
    encoder::{BitRate, Complexity, Encoder, EncoderConfig, FrameRate, Profile, SpsPpsStrategy, UsageType},
    formats::{BgraSliceU8, YUVBuffer, YUVSource},
    OpenH264API,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TrySendError},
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
pub type TramaV = (Que, Arc<[u8]>, u64);
type Fuente = Box<dyn FnMut(&mut Vec<u8>) -> Option<(usize, usize)>>;

pub struct Emisor {
    pub tramas: broadcast::Sender<TramaV>,
    pub quiere: watch::Sender<[bool; 2]>,
    pub clave: [AtomicBool; 2],
    /// Anchura a la que se ven las imágenes, para no preparar más píxeles de los necesarios.
    pub anchura: Arc<AtomicU32>,
    pub pintor: Pintor,
    pub calidad: Mutex<Calidad>,
}
impl Emisor {
    pub fn new(pintor: Pintor) -> Arc<Self> {
        Arc::new(Self { tramas: broadcast::channel(64).0, quiere: watch::channel([false; 2]).0, clave: Default::default(), anchura: Arc::new(AtomicU32::new(960)), pintor, calidad: Mutex::new(Calidad { ancho: 1920, alto: 1080, fps: 30, bits: 5_000_000, fluida: true }) })
    }
    pub fn activo(&self, q: Que) -> bool {
        self.quiere.borrow()[q as usize]
    }
    pub fn apagar(&self, q: Que) {
        self.quiere.send_if_modified(|v| std::mem::replace(&mut v[q as usize], false));
    }
    /// Empieza a capturar. Devuelve false si no hay cámara o no se puede capturar.
    pub fn encender(self: &Arc<Self>, q: Que, flujo: String) -> bool {
        if self.activo(q) {
            return true;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let e = self.clone();
        std::thread::spawn(move || {
            let mut b = vec![];
            let c = *e.calidad.lock().unwrap();
            let listo = abrir(q, c).and_then(|mut f| (0..50).find_map(|_| f(&mut b)).map(|t| (f, t)));
            let Some((fuente, tam)) = listo else { return tx.send(false).unwrap_or(()) };
            e.quiere.send_modify(|v| v[q as usize] = true);
            let _ = tx.send(true);
            emitir(&e, q, c, &flujo, fuente, b, tam);
            e.apagar(q);
        });
        rx.recv_timeout(Duration::from_secs(8)).unwrap_or(false)
    }
}

fn emitir(e: &Emisor, q: Que, cal: Calidad, flujo: &str, mut fuente: Fuente, mut b: Vec<u8>, mut tam: (usize, usize)) -> Option<()> {
    let (fps, bits, uso) = match q {
        Que::Cam => (24, 900_000, UsageType::CameraVideoRealTime),
        Que::Pan => (cal.fps.clamp(5, 60), cal.bits, if cal.fluida { UsageType::CameraVideoRealTime } else { UsageType::ScreenContentRealTime }),
    };
    let c = EncoderConfig::new().bitrate(BitRate::from_bps(bits)).max_frame_rate(FrameRate::from_hz(fps as f32)).usage_type(uso).profile(Profile::Baseline).sps_pps_strategy(SpsPpsStrategy::ConstantId).num_threads(if q == Que::Pan { 4 } else { 1 }).complexity(Complexity::Low);
    let mut cod = Encoder::with_api_config(OpenH264API::from_source(), c).ok()?;
    let mut yuv = YUVBuffer::new(tam.0, tam.1);
    let (inicio, paso) = (Instant::now(), Duration::from_micros(1_000_000 / fps as u64));
    let mut toca = inicio;
    let mut vista = inicio - Duration::from_secs(1);
    let (libres, muestra) = mirador(e, flujo);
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
                let _ = e.tramas.send((q, v.into(), inicio.elapsed().as_micros() as u64 * 9 / 100));
            }
        }
        if q == Que::Cam {
            (e.pintor)("", flujo, reducir(&yuv, 480));
        } else if vista.elapsed() > Duration::from_millis(30) {
            if let Ok(libre) = libres.try_recv() {
                vista = Instant::now();
                let _ = muestra.send(std::mem::replace(&mut yuv, libre));
            }
        }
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

/// Pinta la pantalla propia en otro hilo, para no frenar lo que se envía. Los búferes van y vuelven sin copiarse.
fn mirador(e: &Emisor, flujo: &str) -> (Receiver<YUVBuffer>, Sender<YUVBuffer>) {
    let ((devuelve, libres), (muestra, rx)) = (channel(), channel::<YUVBuffer>());
    let _ = devuelve.send(YUVBuffer::new(2, 2));
    let (pintor, ancho, flujo) = (e.pintor.clone(), e.anchura.clone(), flujo.to_string());
    std::thread::spawn(move || {
        for y in rx {
            pintor("", &flujo, reducir(&y, ancho.load(Relaxed)));
            if devuelve.send(y).is_err() {
                break;
            }
        }
    });
    (libres, muestra)
}

/// Pasa la imagen a RGBA ya al tamaño en que se va a ver.
fn reducir(y: &impl YUVSource, tope: u32) -> Cuadro {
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

/// Descodifica en su propio hilo; `meter` devuelve false si hay que pedir una imagen completa.
pub struct Receptor {
    cola: SyncSender<Arc<[u8]>>,
    mal: Arc<AtomicBool>,
}
impl Receptor {
    pub fn new(ses: String, flujo: String, e: Arc<Emisor>) -> Self {
        let (cola, rx) = sync_channel::<Arc<[u8]>>(90);
        let mal = Arc::new(AtomicBool::new(false));
        let m = mal.clone();
        std::thread::spawn(move || {
            let Ok(mut d) = openh264::decoder::Decoder::new() else { return };
            let mut ultimo = Instant::now() - Duration::from_secs(1);
            let mut primero = rx.recv().ok();
            while let Some(b) = primero.take() {
                let sigue = rx.try_recv().ok();
                match d.decode(&b) {
                    Ok(Some(y)) if sigue.is_none() && ultimo.elapsed() > Duration::from_millis(15) => {
                        ultimo = Instant::now();
                        (e.pintor)(&ses, &flujo, reducir(&y, e.anchura.load(Relaxed)));
                    }
                    Ok(_) => {}
                    Err(_) => m.store(true, Relaxed),
                }
                primero = sigue.or_else(|| rx.recv().ok());
            }
        });
        Self { cola, mal }
    }
    pub fn meter(&self, b: Arc<[u8]>) -> bool {
        let lleno = matches!(self.cola.try_send(b), Err(TrySendError::Full(_)));
        !self.mal.swap(false, Relaxed) && !lleno
    }
}

/// Una foto de la pantalla: ancho, alto y RGBA.
pub fn captura() -> Option<(u32, u32, Vec<u8>)> {
    let mut b = vec![];
    let (w, h) = abrir(Que::Pan, Calidad { ancho: 3840, alto: 2160, fps: 1, bits: 0, fluida: false })?(&mut b)?;
    b.chunks_exact_mut(4).for_each(|p| {
        p.swap(0, 2);
        p[3] = 255;
    });
    Some((w as u32, h as u32, b))
}
fn abrir(q: Que, c: Calidad) -> Option<Fuente> {
    #[cfg(feature = "prueba")]
    {
        use crate::marca;
        let mut n = 0usize;
        if q == Que::Pan && std::env::var_os("PANTALLA_REAL").is_some() {
            let mut f = captura::abrir(q, c)?;
            return Some(Box::new(move |b| {
                let t = marca::ahora();
                let (w, h) = f(b)?;
                marca::poner(b, w, h, t);
                Some((w, h))
            }));
        }
        if q == Que::Pan && std::env::var_os("PANTALLA_GRANDE").is_some() {
            return Some(Box::new(move |b| {
                n += 1;
                b.clear();
                for y in 0..1080usize {
                    for x in 0..1920usize {
                        let v = if ((x + n * 6) / 7 * 31 + y / 11 * 17) % 5 < 2 { 235 } else { 25 };
                        b.extend([v, v, if x < 960 { 220 } else { v }, 255]);
                    }
                }
                marca::poner(b, 1920, 1080, marca::ahora());
                Some((1920, 1080))
            }));
        }
        return Some(Box::new(move |b| {
            n += 4;
            let base = if q == Que::Cam { [40, 40, 220, 255] } else { [220, 120, 30, 255] };
            b.clear();
            (0..360 * 640).for_each(|i| b.extend(if (i % 640usize).abs_diff(n % 640) < 40 { [255; 4] } else { base }));
            Some((640, 360))
        }));
    }
    #[cfg(not(feature = "prueba"))]
    captura::abrir(q, c)
}

#[cfg(not(windows))]
mod captura {
    pub fn abrir(_: super::Que, _: super::Calidad) -> Option<super::Fuente> {
        None
    }
}
#[cfg(windows)]
mod captura {
    use super::{Calidad, Fuente, Que};
    use windows::{
        core::Interface,
        Win32::{Graphics::Gdi::*, Media::MediaFoundation::*, System::Com::*, UI::WindowsAndMessaging::*},
    };

    pub fn abrir(q: Que, c: Calidad) -> Option<Fuente> {
        if q == Que::Pan { Pantalla::abrir(c.ancho, c.alto).map(|mut p| Box::new(move |b: &mut Vec<u8>| p.foto(b)) as Fuente) } else { Camara::abrir().ok().map(|mut c| Box::new(move |b: &mut Vec<u8>| c.foto(b)) as Fuente) }
    }

    pub struct Pantalla {
        pantalla: HDC,
        memoria: HDC,
        mapa: HBITMAP,
        antes: HGDIOBJ,
        puntos: *mut u8,
        real: (i32, i32),
        tam: (i32, i32),
    }
    impl Pantalla {
        pub fn abrir(ancho: u32, alto: u32) -> Option<Self> {
            // SAFETY: todos los objetos GDI se crean aquí, se comprueban y se liberan en Drop.
            unsafe {
                let real = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
                if real.0 < 2 || real.1 < 2 {
                    return None;
                }
                let f = (ancho as f32 / real.0 as f32).min(alto as f32 / real.1 as f32).min(1.0);
                let tam = ((real.0 as f32 * f) as i32 & !1, (real.1 as f32 * f) as i32 & !1);
                let pantalla = GetDC(None);
                let memoria = CreateCompatibleDC(Some(pantalla));
                let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: tam.0, biHeight: -tam.1, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                let mut puntos = std::ptr::null_mut();
                let Ok(mapa) = CreateDIBSection(Some(pantalla), &i, DIB_RGB_COLORS, &mut puntos, None, 0) else {
                    let _ = DeleteDC(memoria);
                    ReleaseDC(None, pantalla);
                    return None;
                };
                let antes = SelectObject(memoria, mapa.into());
                SetStretchBltMode(memoria, HALFTONE);
                Some(Self { pantalla, memoria, mapa, antes, puntos: puntos.cast(), real, tam })
            }
        }
        pub fn foto(&mut self, b: &mut Vec<u8>) -> Option<(usize, usize)> {
            // SAFETY: `puntos` apunta a la sección de `mapa`, de tam.0 * tam.1 * 4 bytes, viva mientras viva `self`.
            unsafe {
                let (r, t) = (self.real, self.tam);
                if r == t {
                    BitBlt(self.memoria, 0, 0, t.0, t.1, Some(self.pantalla), 0, 0, SRCCOPY).ok()?;
                } else {
                    StretchBlt(self.memoria, 0, 0, t.0, t.1, Some(self.pantalla), 0, 0, r.0, r.1, SRCCOPY).ok().ok()?;
                }
                let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
                if GetCursorInfo(&mut c).is_ok() && c.flags == CURSOR_SHOWING {
                    let _ = DrawIconEx(self.memoria, c.ptScreenPos.x * t.0 / r.0, c.ptScreenPos.y * t.1 / r.1, c.hCursor.into(), 0, 0, 0, None, DI_NORMAL);
                }
                let _ = GdiFlush();
                b.clear();
                b.extend_from_slice(std::slice::from_raw_parts(self.puntos, (t.0 * t.1 * 4) as usize));
                Some((t.0 as usize, t.1 as usize))
            }
        }
    }
    impl Drop for Pantalla {
        fn drop(&mut self) {
            // SAFETY: se liberan una sola vez los objetos creados en `abrir`.
            unsafe {
                SelectObject(self.memoria, self.antes);
                let _ = DeleteObject(self.mapa.into());
                let _ = DeleteDC(self.memoria);
                ReleaseDC(None, self.pantalla);
            }
        }
    }

    pub struct Camara {
        lector: IMFSourceReader,
        fuente: IMFMediaSource,
        tam: (usize, usize),
        paso: isize,
    }
    const FLUJO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    impl Camara {
        pub fn abrir() -> windows::core::Result<Self> {
            // SAFETY: llamadas COM normales en un hilo propio; los punteros devueltos por MFEnumDeviceSources se toman y se liberan aquí.
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
                let mut a = None;
                MFCreateAttributes(&mut a, 1)?;
                let a = a.ok_or_else(windows::core::Error::empty)?;
                a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
                let (mut lista, mut n) = (std::ptr::null_mut(), 0);
                MFEnumDeviceSources(&a, &mut lista, &mut n)?;
                let camaras: Vec<Option<IMFActivate>> = (0..n as usize).map(|i| std::ptr::read(lista.add(i))).collect();
                CoTaskMemFree(Some(lista as *const _));
                let c = camaras.into_iter().flatten().next().ok_or_else(windows::core::Error::empty)?;
                let fuente: IMFMediaSource = c.ActivateObject()?;
                let mut o = None;
                MFCreateAttributes(&mut o, 1)?;
                let o = o.ok_or_else(windows::core::Error::empty)?;
                o.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
                let lector = MFCreateSourceReaderFromMediaSource(&fuente, &o)?;
                let mut mejor: Option<(u64, IMFMediaType)> = None;
                for i in 0..200 {
                    let Ok(t) = lector.GetNativeMediaType(FLUJO, i) else { break };
                    let (Ok(s), Ok(f)) = (t.GetUINT64(&MF_MT_FRAME_SIZE), t.GetUINT64(&MF_MT_FRAME_RATE)) else { continue };
                    let (w, h, fps) = ((s >> 32), s & 0xffff_ffff, (f >> 32) / (f & 0xffff_ffff).max(1));
                    let nota = (w * h).abs_diff(640 * 480) + if fps < 20 { 10_000_000 } else { 0 };
                    if mejor.as_ref().is_none_or(|m| nota < m.0) {
                        mejor = Some((nota, t));
                    }
                }
                if let Some((_, t)) = mejor {
                    lector.SetCurrentMediaType(FLUJO, None, &t)?;
                }
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
                lector.SetCurrentMediaType(FLUJO, None, &t)?;
                let t = lector.GetCurrentMediaType(FLUJO)?;
                let s = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
                let tam = ((s >> 32) as usize, (s & 0xffff_ffff) as usize);
                let paso = t.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(tam.0 as isize * 4, |p| p as i32 as isize);
                Ok(Self { lector, fuente, tam, paso })
            }
        }
        pub fn foto(&mut self, b: &mut Vec<u8>) -> Option<(usize, usize)> {
            // SAFETY: Lock da un puntero válido para `n` bytes hasta Unlock, y solo se lee dentro de ese margen.
            unsafe {
                let mut m = None;
                self.lector.ReadSample(FLUJO, 0, None, None, None, Some(&mut m)).ok()?;
                let buf = m?.ConvertToContiguousBuffer().ok()?;
                let (mut p, mut n) = (std::ptr::null_mut(), 0);
                buf.Lock(&mut p, None, Some(&mut n)).ok()?;
                let d = std::slice::from_raw_parts(p, n as usize);
                let (w, h, paso) = (self.tam.0 & !1, self.tam.1 & !1, self.paso.unsigned_abs());
                b.clear();
                for y in 0..h {
                    let f = if self.paso < 0 { self.tam.1 - 1 - y } else { y } * paso;
                    if let Some(l) = d.get(f..f + w * 4) {
                        b.extend_from_slice(l);
                    }
                }
                let _ = buf.Unlock();
                (b.len() == w * h * 4).then_some((w, h))
            }
        }
    }
    impl Drop for Camara {
        fn drop(&mut self) {
            // SAFETY: apaga la cámara; no se vuelve a usar después.
            unsafe {
                let _ = self.fuente.cast::<IMFMediaSource>().and_then(|f| f.Shutdown());
            }
        }
    }

    #[cfg(test)]
    mod pruebas {
        #[test]
        fn pantalla() {
            let mut p = super::Pantalla::abrir(1920, 1080).unwrap();
            let mut b = vec![];
            let t = std::time::Instant::now();
            let (w, h) = p.foto(&mut b).unwrap();
            println!("pantalla {w}x{h} en {:?}", t.elapsed());
            assert_eq!(b.len(), w * h * 4);
        }
    }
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
                r.meter(b);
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
}
