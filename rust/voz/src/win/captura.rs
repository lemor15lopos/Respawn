//! Lo que se puede compartir y cómo se captura: Windows Graphics Capture y, si no se puede, GDI.
use super::gpu::{Gpu, Tam};
use crate::video::Fuente;
use std::{
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};
use windows::{
    core::{factory, Error, IInspectable, Interface, Ref, Result, BOOL},
    Foundation::{TimeSpan, TypedEventHandler},
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
        SizeInt32,
    },
    Win32::{
        Foundation::*,
        Graphics::{Direct3D11::*, Dwm::*, Dxgi::IDXGIDevice, Gdi::*},
        Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS},
        System::{
            Threading::GetCurrentProcessId,
            WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop},
        },
        UI::WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy, PartialEq)]
pub enum Origen {
    Pantalla(HMONITOR),
    Ventana(HWND),
}
// SAFETY: son identificadores del sistema, válidos en cualquier hilo.
unsafe impl Send for Origen {}

struct Monitor {
    h: HMONITOR,
    aparato: String,
    sitio: RECT,
    principal: bool,
}
fn texto(t: &[u16]) -> String {
    String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())])
}
fn datos(h: HMONITOR) -> Option<Monitor> {
    let mut i = MONITORINFOEXW::default();
    i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: estructura local con su tamaño puesto.
    unsafe { GetMonitorInfoW(h, (&raw mut i).cast()).as_bool() }.then(|| Monitor { h, aparato: texto(&i.szDevice), sitio: i.monitorInfo.rcMonitor, principal: i.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0 })
}
/// Las pantallas conectadas, la principal primero.
fn monitores() -> Vec<Monitor> {
    unsafe extern "system" fn uno(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        // SAFETY: `l` es el vector de quien llama, vivo mientras dura la enumeración.
        unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(h) };
        true.into()
    }
    let mut v: Vec<HMONITOR> = vec![];
    // SAFETY: la función de vuelta solo toca `v`.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(uno), LPARAM(&raw mut v as isize)) };
    let mut v: Vec<_> = v.into_iter().filter_map(datos).collect();
    v.sort_by(|a, b| b.principal.cmp(&a.principal).then_with(|| a.aparato.cmp(&b.aparato)));
    v
}
fn atributo<T: Default>(v: HWND, q: DWMWINDOWATTRIBUTE) -> Option<T> {
    let mut x = T::default();
    // SAFETY: se pasa el tamaño justo de `x`.
    unsafe { DwmGetWindowAttribute(v, q, (&raw mut x).cast(), size_of::<T>() as u32) }.ok().map(|_| x)
}
/// Lo que se ve de la ventana, sin el borde invisible.
fn marco(v: HWND) -> Option<RECT> {
    atributo::<RECT>(v, DWMWA_EXTENDED_FRAME_BOUNDS).filter(|r| r.right > r.left && r.bottom > r.top)
}
fn titulo(v: HWND) -> String {
    let mut t = [0u16; 256];
    // SAFETY: el búfer lleva su tamaño.
    let n = unsafe { GetWindowTextW(v, &mut t) };
    texto(&t[..n.max(0) as usize])
}
fn compartible(v: HWND) -> bool {
    // SAFETY: solo consultas sobre una ventana.
    unsafe {
        let (mut pid, estilo) = (0, GetWindowLongPtrW(v, GWL_EXSTYLE) as u32);
        GetWindowThreadProcessId(v, Some(&mut pid));
        IsWindowVisible(v).as_bool() && !IsIconic(v).as_bool() && v != GetShellWindow() && pid != GetCurrentProcessId() && (estilo & WS_EX_TOOLWINDOW.0 == 0 || estilo & WS_EX_APPWINDOW.0 != 0) && estilo & WS_EX_NOACTIVATE.0 == 0 && atributo::<u32>(v, DWMWA_CLOAKED).unwrap_or(0) == 0
    }
}
/// Las ventanas abiertas, de la de delante a la de detrás.
fn ventanas() -> Vec<HWND> {
    unsafe extern "system" fn una(v: HWND, l: LPARAM) -> BOOL {
        // SAFETY: como en `monitores`.
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(v) };
        true.into()
    }
    let mut v: Vec<HWND> = vec![];
    // SAFETY: la función de vuelta solo toca `v`.
    let _ = unsafe { EnumWindows(Some(una), LPARAM(&raw mut v as isize)) };
    v.retain(|v| compartible(*v));
    v
}

pub fn fuentes() -> Vec<Fuente> {
    const MINI: Tam = (320, 180);
    let pon = |id: String, nombre: String, pantalla: bool, o: Origen| {
        let (ancho, alto, rgba) = mini(o, MINI).unwrap_or_default();
        Some(Fuente { id, nombre, pantalla, ancho, alto, rgba })
    };
    let m = monitores().into_iter().enumerate().filter_map(|(i, m)| pon(format!("p:{}", m.aparato), format!("Pantalla {} ({} × {})", i + 1, m.sitio.right - m.sitio.left, m.sitio.bottom - m.sitio.top), true, Origen::Pantalla(m.h)));
    let v = ventanas().into_iter().filter_map(|v| {
        let n = titulo(v);
        if n.is_empty() { None } else { pon(format!("v:{}", v.0 as usize), n, false, Origen::Ventana(v)) }
    });
    m.chain(v).collect()
}

fn mini(o: Origen, tope: Tam) -> Option<(u32, u32, Vec<u8>)> {
    let mut g = Gdi::abrir(o, tope)?;
    let (w, h) = g.foto()?;
    let mut b = g.puntos().to_vec();
    b.chunks_exact_mut(4).for_each(|p| {
        p.swap(0, 2);
        p[3] = 255;
    });
    Some((w, h, b))
}
/// La pantalla principal: ancho, alto y RGBA.
#[cfg(not(feature = "prueba"))]
pub fn foto() -> Option<(u32, u32, Vec<u8>)> {
    mini(Origen::de("")?, (3840, 2160))
}

impl Origen {
    /// Vacío o una pantalla que ya no está: la principal.
    pub fn de(id: &str) -> Option<Self> {
        if let Some(v) = id.strip_prefix("v:") {
            let v = HWND(v.parse::<usize>().ok()? as *mut _);
            // SAFETY: solo comprueba si existe.
            return unsafe { IsWindow(Some(v)) }.as_bool().then_some(Self::Ventana(v));
        }
        let m = monitores();
        m.iter().find(|m| id.strip_prefix("p:") == Some(&m.aparato)).or(m.first()).map(|m| Self::Pantalla(m.h))
    }
    fn sitio(self) -> Option<RECT> {
        match self {
            Self::Pantalla(m) => datos(m).map(|m| m.sitio),
            Self::Ventana(v) => marco(v),
        }
    }
    pub fn tam(self) -> Option<Tam> {
        self.sitio().map(|r| ((r.right - r.left) as u32, (r.bottom - r.top) as u32))
    }
    /// El programa de esa ventana, para compartir solo su sonido.
    pub fn programa(self) -> Option<u32> {
        let Self::Ventana(v) = self else { return None };
        unsafe extern "system" fn hija(v: HWND, l: LPARAM) -> BOOL {
            // SAFETY: `l` es la pareja de quien llama.
            unsafe {
                let p = l.0 as *mut (u32, u32);
                let mut pid = 0;
                GetWindowThreadProcessId(v, Some(&mut pid));
                if pid != 0 && pid != (*p).0 {
                    (*p).1 = pid;
                }
                ((*p).1 == 0).into()
            }
        }
        // Las aplicaciones de la tienda van dentro de una ventana de otro programa.
        // SAFETY: consultas sobre una ventana; la función de vuelta solo toca `p`.
        unsafe {
            let mut p = (0u32, 0u32);
            GetWindowThreadProcessId(v, Some(&mut p.0));
            let mut c = [0u16; 64];
            let n = GetClassNameW(v, &mut c);
            if texto(&c[..n.max(0) as usize]) == "ApplicationFrameWindow" {
                let _ = EnumChildWindows(Some(v), Some(hija), LPARAM(&raw mut p as isize));
            }
            Some(if p.1 != 0 { p.1 } else { p.0 }).filter(|p| *p != 0)
        }
    }
}

pub enum Toma {
    Nada,
    /// Lo que se compartía ya no está.
    Fin,
    /// La textura es del marco, que se guarda con ella.
    Gpu { t: ID3D11Texture2D, usa: Tam, _marco: Direct3D11CaptureFrame },
    /// BGRA en `Captura::puntos`.
    Cpu(Tam),
}
pub enum Captura {
    Wgc(Wgc),
    Gdi(Gdi, Vec<u8>),
    #[cfg(feature = "prueba")]
    Fingida(crate::video::Imagenes, Vec<u8>),
}
impl Captura {
    pub fn abrir(id: &str, g: Option<&Arc<Gpu>>, tope: Tam, fps: u32) -> Option<Self> {
        let o = Origen::de(id)?;
        if let Some(g) = g.filter(|_| !cfg!(feature = "prueba") || std::env::var_os("SIN_WGC").is_none()) {
            match Wgc::abrir(g, o, tope, fps) {
                Ok(w) => return Some(Self::Wgc(w)),
                Err(e) => eprintln!("captura: {e}"),
            }
        }
        Self::gdi(o, tope)
    }
    fn gdi(o: Origen, tope: Tam) -> Option<Self> {
        Gdi::abrir(o, girar(o.tam()?, tope)).map(|g| Self::Gdi(g, vec![]))
    }
    /// Espera como mucho `t` a que haya una imagen distinta.
    pub fn toma(&mut self, t: Duration) -> Toma {
        match self {
            // Si a los dos segundos no ha dado ninguna imagen, no la va a dar.
            Self::Wgc(w) if w.muerta() => {
                if let Some(g) = Self::gdi(w.o, w.tope) {
                    *self = g;
                }
                Toma::Nada
            }
            Self::Wgc(w) => w.toma(t),
            Self::Gdi(g, antes) => {
                if let Origen::Ventana(v) = g.de {
                    // SAFETY: solo consultas.
                    if !unsafe { IsWindow(Some(v)) }.as_bool() {
                        return Toma::Fin;
                    }
                    if unsafe { IsIconic(v) }.as_bool() {
                        std::thread::sleep(t);
                        return Toma::Nada;
                    }
                }
                match g.foto() {
                    Some(t) if antes[..] != *g.puntos() => {
                        antes.clear();
                        antes.extend_from_slice(g.puntos());
                        Toma::Cpu(t)
                    }
                    _ => {
                        std::thread::sleep(t);
                        Toma::Nada
                    }
                }
            }
            #[cfg(feature = "prueba")]
            Self::Fingida(f, b) => match f(b) {
                None => Toma::Fin,
                Some((0, _)) => {
                    std::thread::sleep(t);
                    Toma::Nada
                }
                Some((w, h)) => Toma::Cpu((w as u32, h as u32)),
            },
        }
    }
    pub fn puntos(&self) -> &[u8] {
        match self {
            Self::Wgc(_) => &[],
            Self::Gdi(_, b) => b,
            #[cfg(feature = "prueba")]
            Self::Fingida(_, b) => b,
        }
    }
}
/// Pone el tope de pie si la imagen es más alta que ancha.
pub fn girar(t: Tam, tope: Tam) -> Tam {
    if t.1 > t.0 { (tope.0.min(tope.1), tope.0.max(tope.1)) } else { tope }
}

#[derive(Default)]
struct Buzon {
    /// Última imagen y si se ha cerrado lo que se capturaba.
    s: Mutex<(Option<Direct3D11CaptureFrame>, bool)>,
    c: Condvar,
}
pub struct Wgc {
    dev: IDirect3DDevice,
    bolsa: Direct3D11CaptureFramePool,
    sesion: GraphicsCaptureSession,
    tam: SizeInt32,
    buzon: Arc<Buzon>,
    o: Origen,
    tope: Tam,
    mirado: Instant,
    abierta: Option<Instant>,
}
const BGRA: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;
impl Wgc {
    fn abrir(g: &Arc<Gpu>, o: Origen, tope: Tam, fps: u32) -> Result<Self> {
        let f: IGraphicsCaptureItemInterop = factory::<GraphicsCaptureItem, _>()?;
        // SAFETY: el identificador se acaba de comprobar; si ya no vale, da error.
        let (dev, item): (IDirect3DDevice, GraphicsCaptureItem) = unsafe {
            let d = CreateDirect3D11DeviceFromDXGIDevice(&g.d.cast::<IDXGIDevice>()?)?.cast()?;
            (d, match o { Origen::Pantalla(m) => f.CreateForMonitor(m)?, Origen::Ventana(v) => f.CreateForWindow(v)? })
        };
        let tam = item.Size()?;
        if tam.Width < 1 || tam.Height < 1 {
            return Err(Error::empty());
        }
        let bolsa = Direct3D11CaptureFramePool::CreateFreeThreaded(&dev, BGRA, 3, tam)?;
        let sesion = bolsa.CreateCaptureSession(&item)?;
        let _ = sesion.SetIsBorderRequired(false);
        let _ = sesion.SetIsCursorCaptureEnabled(true);
        let _ = sesion.SetMinUpdateInterval(TimeSpan { Duration: 5_000_000 / fps.max(1) as i64 });
        let buzon = Arc::new(Buzon::default());
        let b = buzon.clone();
        bolsa.FrameArrived(&TypedEventHandler::new(move |p: Ref<Direct3D11CaptureFramePool>, _: Ref<IInspectable>| {
            let mut ultima = None;
            while let Some(f) = p.as_ref().and_then(|p| p.TryGetNextFrame().ok()) {
                ultima = Some(f);
            }
            if ultima.is_some() {
                b.s.lock().unwrap().0 = ultima;
                b.c.notify_all();
            }
            Ok(())
        }))?;
        let b = buzon.clone();
        item.Closed(&TypedEventHandler::new(move |_: Ref<GraphicsCaptureItem>, _: Ref<IInspectable>| {
            b.s.lock().unwrap().1 = true;
            b.c.notify_all();
            Ok(())
        }))?;
        sesion.StartCapture()?;
        Ok(Self { dev, bolsa, sesion, tam, buzon, o, tope, mirado: Instant::now(), abierta: Some(Instant::now()) })
    }
    fn muerta(&self) -> bool {
        self.abierta.is_some_and(|t| t.elapsed() > Duration::from_secs(2))
    }
    fn toma(&mut self, t: Duration) -> Toma {
        let s = self.buzon.s.lock().unwrap();
        let (mut s, _) = self.buzon.c.wait_timeout_while(s, t, |s| s.0.is_none() && !s.1).unwrap();
        let (f, fin) = (s.0.take(), s.1);
        drop(s);
        let Some(f) = f else {
            // El aviso de cierre no siempre llega.
            if self.mirado.elapsed() > Duration::from_secs(1) {
                self.mirado = Instant::now();
                // SAFETY: solo comprueba si existe.
                if matches!(self.o, Origen::Ventana(v) if !unsafe { IsWindow(Some(v)) }.as_bool()) {
                    return Toma::Fin;
                }
            }
            return if fin { Toma::Fin } else { Toma::Nada };
        };
        self.imagen(f).unwrap_or(Toma::Nada)
    }
    fn imagen(&mut self, f: Direct3D11CaptureFrame) -> Result<Toma> {
        self.abierta = None;
        let c = f.ContentSize()?;
        // SAFETY: la textura es de la imagen, que se guarda con ella.
        let t: ID3D11Texture2D = unsafe { f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
        let mut q = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: puntero de salida local.
        unsafe { t.GetDesc(&mut q) };
        if c != self.tam && c.Width > 0 && c.Height > 0 {
            self.tam = c;
            self.bolsa.Recreate(&self.dev, BGRA, 3, c)?;
        }
        Ok(Toma::Gpu { t, usa: ((c.Width.max(1) as u32).min(q.Width), (c.Height.max(1) as u32).min(q.Height)), _marco: f })
    }
}
impl Drop for Wgc {
    fn drop(&mut self) {
        let _ = self.sesion.Close();
        let _ = self.bolsa.Close();
        self.buzon.s.lock().unwrap().0 = None;
    }
}

/// Copia por GDI, ya reducida a `tope`.
pub struct Gdi {
    de: Origen,
    tope: Tam,
    pantalla: HDC,
    /// La ventana entera, antes de reducirla.
    entera: Option<Mapa>,
    mapa: Option<Mapa>,
}
struct Mapa {
    dc: HDC,
    mapa: HBITMAP,
    antes: HGDIOBJ,
    puntos: *mut u8,
    tam: Tam,
}
impl Mapa {
    fn new(pantalla: HDC, tam: Tam) -> Option<Self> {
        let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: tam.0 as i32, biHeight: -(tam.1 as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut puntos = std::ptr::null_mut();
        // SAFETY: los objetos GDI se crean aquí y se liberan en Drop.
        unsafe {
            let mapa = CreateDIBSection(Some(pantalla), &i, DIB_RGB_COLORS, &mut puntos, None, 0).ok()?;
            let dc = CreateCompatibleDC(Some(pantalla));
            let antes = SelectObject(dc, mapa.into());
            SetStretchBltMode(dc, HALFTONE);
            Some(Self { dc, mapa, antes, puntos: puntos.cast(), tam })
        }
    }
    fn puntos(&self) -> &[u8] {
        // SAFETY: la sección tiene ese tamaño y vive tanto como `self`.
        unsafe { std::slice::from_raw_parts(self.puntos, (self.tam.0 * self.tam.1 * 4) as usize) }
    }
}
impl Drop for Mapa {
    fn drop(&mut self) {
        // SAFETY: se liberan una sola vez los objetos creados en `new`.
        unsafe {
            SelectObject(self.dc, self.antes);
            let _ = DeleteObject(self.mapa.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
impl Gdi {
    pub fn abrir(de: Origen, tope: Tam) -> Option<Self> {
        de.sitio()?;
        // SAFETY: se libera en Drop.
        Some(Self { de, tope, pantalla: unsafe { GetDC(None) }, entera: None, mapa: None })
    }
    pub fn puntos(&self) -> &[u8] {
        self.mapa.as_ref().map_or(&[], |m| m.puntos())
    }
    pub fn foto(&mut self) -> Option<Tam> {
        let r = self.de.sitio()?;
        let real = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
        let f = (self.tope.0 as f32 / real.0 as f32).min(self.tope.1 as f32 / real.1 as f32).min(1.0);
        let tam = (((real.0 as f32 * f) as u32).max(2) & !1, ((real.1 as f32 * f) as u32).max(2) & !1);
        if self.mapa.as_ref().is_none_or(|m| m.tam != tam) {
            self.mapa = Some(Mapa::new(self.pantalla, tam)?);
        }
        let (mut de, mut x, mut y) = (self.pantalla, r.left, r.top);
        // SAFETY: los mapas están vivos y tienen el tamaño que se usa.
        unsafe {
            if let Origen::Ventana(v) = self.de {
                let mut e = RECT::default();
                GetWindowRect(v, &mut e).ok()?;
                let t = ((e.right - e.left).max(2) as u32, (e.bottom - e.top).max(2) as u32);
                if self.entera.as_ref().is_none_or(|m| m.tam != t) {
                    self.entera = Some(Mapa::new(self.pantalla, t)?);
                }
                de = self.entera.as_ref()?.dc;
                if IsHungAppWindow(v).as_bool() || !PrintWindow(v, de, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool() {
                    return None;
                }
                (x, y) = (r.left - e.left, r.top - e.top);
            }
            let m = self.mapa.as_ref()?;
            let (t, n) = ((tam.0 as i32, tam.1 as i32), (real.0 as i32, real.1 as i32));
            if t == n {
                BitBlt(m.dc, 0, 0, t.0, t.1, Some(de), x, y, SRCCOPY).ok()?;
            } else {
                StretchBlt(m.dc, 0, 0, t.0, t.1, Some(de), x, y, n.0, n.1, SRCCOPY).ok().ok()?;
            }
            let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
            if GetCursorInfo(&mut c).is_ok() && c.flags == CURSOR_SHOWING && self.tope.0 > 320 {
                let mut i = ICONINFO::default();
                let mut p = c.ptScreenPos;
                if GetIconInfo(c.hCursor.into(), &mut i).is_ok() {
                    (p.x, p.y) = (p.x - i.xHotspot as i32, p.y - i.yHotspot as i32);
                    let _ = DeleteObject(i.hbmMask.into());
                    let _ = DeleteObject(i.hbmColor.into());
                }
                let _ = DrawIconEx(m.dc, (p.x - r.left) * t.0 / n.0, (p.y - r.top) * t.1 / n.1, c.hCursor.into(), 0, 0, 0, None, DI_NORMAL);
            }
            let _ = GdiFlush();
        }
        Some(tam)
    }
}
impl Drop for Gdi {
    fn drop(&mut self) {
        // SAFETY: el que se pidió en `abrir`.
        unsafe { ReleaseDC(None, self.pantalla) };
    }
}
