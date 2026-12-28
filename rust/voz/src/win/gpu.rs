//! La tarjeta gráfica, compartida por la captura, el códec y el visor: se crea al necesitarla y se suelta cuando nadie la usa.
use std::{
    mem::ManuallyDrop,
    sync::{Arc, Mutex, Once, Weak},
    time::{Duration, Instant},
};
use windows::{
    core::{Error, Interface, Result},
    Win32::{
        Foundation::{HMODULE, RECT},
        Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, DXGI_ERROR_WAS_STILL_DRAWING}},
        Media::MediaFoundation::*,
        System::Com::{CoInitializeEx, COINIT_MULTITHREADED},
    },
};

pub type Tam = (u32, u32);
pub struct Gpu {
    pub d: ID3D11Device,
    pub c: ID3D11DeviceContext,
    pub gestor: IMFDXGIDeviceManager,
    v: ID3D11VideoDevice,
    vc: ID3D11VideoContext1,
}
// SAFETY: el dispositivo se crea protegido para usarlo desde varios hilos.
unsafe impl Send for Gpu {}
unsafe impl Sync for Gpu {}

/// Prepara COM y Media Foundation para este hilo.
pub fn hilo() {
    static MF: Once = Once::new();
    // SAFETY: se puede llamar varias veces en el mismo hilo.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MF.call_once(|| drop(MFStartup(MF_VERSION, MFSTARTUP_LITE)));
    }
}

static UNICA: Mutex<Weak<Gpu>> = Mutex::new(Weak::new());
impl Gpu {
    pub fn pedir() -> Option<Arc<Self>> {
        if cfg!(feature = "prueba") && std::env::var_os("SIN_GPU").is_some() {
            return None;
        }
        let mut u = UNICA.lock().unwrap();
        // SAFETY: solo pregunta si el controlador sigue vivo.
        if let Some(g) = u.upgrade().filter(|g| unsafe { g.d.GetDeviceRemovedReason() }.is_ok()) {
            return Some(g);
        }
        let g = Arc::new(Self::new().inspect_err(|e| eprintln!("gráfica: {e}")).ok()?);
        *u = Arc::downgrade(&g);
        Some(g)
    }
    fn new() -> Result<Self> {
        hilo();
        // SAFETY: todos los punteros de salida son locales.
        unsafe {
            let (mut d, mut c) = (None, None);
            let f = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), f, Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0]), D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
            let (d, c) = (d.ok_or_else(Error::empty)?, c.ok_or_else(Error::empty)?);
            let _ = d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            let (mut n, mut g) = (0, None);
            MFCreateDXGIDeviceManager(&mut n, &mut g)?;
            let gestor = g.ok_or_else(Error::empty)?;
            gestor.ResetDevice(&d, n)?;
            Ok(Self { v: d.cast()?, vc: c.cast()?, d, c, gestor })
        }
    }
    pub fn textura(&self, t: Tam, formato: DXGI_FORMAT, para: D3D11_BIND_FLAG) -> Result<ID3D11Texture2D> {
        self.crear(t, formato, D3D11_USAGE_DEFAULT, para.0 as u32, 0)
    }
    /// Textura que se puede leer desde el procesador.
    pub fn lectura(&self, t: Tam, formato: DXGI_FORMAT) -> Result<ID3D11Texture2D> {
        self.crear(t, formato, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32)
    }
    fn crear(&self, (w, h): Tam, formato: DXGI_FORMAT, uso: D3D11_USAGE, para: u32, cpu: u32) -> Result<ID3D11Texture2D> {
        let q = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: formato, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: uso, BindFlags: para, CPUAccessFlags: cpu, MiscFlags: 0 };
        let mut t = None;
        // SAFETY: descripción y puntero de salida locales.
        unsafe { self.d.CreateTexture2D(&q, None, Some(&mut t))? };
        t.ok_or_else(Error::empty)
    }
    /// Copia `de` a `lee` y la da al terminar, sin tener ocupada la tarjeta mientras espera: primer byte y bytes por fila.
    pub fn leer(&self, de: &ID3D11Texture2D, lee: &ID3D11Texture2D, f: impl FnOnce(*const u8, usize)) -> Result<()> {
        // SAFETY: `lee` es de lectura; el puntero vale hasta Unmap.
        unsafe {
            self.c.CopyResource(lee, de);
            self.c.Flush();
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            let fin = Instant::now() + Duration::from_millis(500);
            while let Err(e) = self.c.Map(lee, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut m)) {
                if e.code() != DXGI_ERROR_WAS_STILL_DRAWING || Instant::now() > fin {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_micros(300));
            }
            f(m.pData.cast(), m.RowPitch as usize);
            self.c.Unmap(lee, 0);
        }
        Ok(())
    }
}

/// El mayor hueco con las proporciones de `t` que cabe en `en`.
pub fn encajar(t: Tam, en: Tam) -> RECT {
    let f = (en.0 as f64 / t.0.max(1) as f64).min(en.1 as f64 / t.1.max(1) as f64);
    let (w, h) = (((t.0 as f64 * f).round() as i32).clamp(1, en.0 as i32), ((t.1 as f64 * f).round() as i32).clamp(1, en.1 as i32));
    let (x, y) = ((en.0 as i32 - w) / 2, (en.1 as i32 - h) / 2);
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

/// Escala y cambia de colores en la tarjeta. El vídeo va siempre en BT.601 limitado, como hacen los demás clientes.
pub struct Conversor {
    en: ID3D11VideoProcessorEnumerator,
    p: ID3D11VideoProcessor,
    pub de: Tam,
    pub a: Tam,
}
// SAFETY: como `Gpu`.
unsafe impl Send for Conversor {}
impl Conversor {
    /// `a_video`: de RGB a NV12; si no, al revés.
    pub fn new(g: &Gpu, de: Tam, a: Tam, a_video: bool) -> Result<Self> {
        let hz = DXGI_RATIONAL { Numerator: 60, Denominator: 1 };
        let q = D3D11_VIDEO_PROCESSOR_CONTENT_DESC { InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, InputFrameRate: hz, InputWidth: de.0, InputHeight: de.1, OutputFrameRate: hz, OutputWidth: a.0, OutputHeight: a.1, Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL };
        // SAFETY: objetos recién creados y estructuras locales.
        unsafe {
            let en = g.v.CreateVideoProcessorEnumerator(&q)?;
            let p = g.v.CreateVideoProcessor(&en, 0)?;
            let (rgb, yuv) = (DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601);
            let (x, y) = if a_video { (rgb, yuv) } else { (yuv, rgb) };
            g.vc.VideoProcessorSetStreamFrameFormat(&p, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
            g.vc.VideoProcessorSetStreamAutoProcessingMode(&p, 0, false);
            g.vc.VideoProcessorSetStreamColorSpace1(&p, 0, x);
            g.vc.VideoProcessorSetOutputColorSpace1(&p, y);
            let negro = if a_video { D3D11_VIDEO_COLOR_0 { YCbCr: D3D11_VIDEO_COLOR_YCbCrA { Y: 16.0 / 255.0, Cb: 0.5, Cr: 0.5, A: 1.0 } } } else { D3D11_VIDEO_COLOR_0 { RGBA: D3D11_VIDEO_COLOR_RGBA { R: 0.0, G: 0.0, B: 0.0, A: 1.0 } } };
            g.vc.VideoProcessorSetOutputBackgroundColor(&p, a_video, &D3D11_VIDEO_COLOR { Anonymous: negro });
            Ok(Self { en, p, de, a })
        }
    }
    /// Pinta `usa` (lo que vale de la imagen, desde arriba a la izquierda) dentro de `sitio`; el resto queda en negro.
    pub fn pasar(&self, g: &Gpu, de: &ID3D11Texture2D, trozo: u32, usa: Tam, a: &ID3D11Texture2D, sitio: RECT) -> Result<()> {
        // SAFETY: las vistas se crean y se sueltan aquí; `pInputSurface` no se suelta solo.
        unsafe {
            let mut e = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { FourCC: 0, ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() };
            e.Anonymous.Texture2D = D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: trozo };
            let (mut ve, mut vs) = (None, None);
            g.v.CreateVideoProcessorInputView(de, &self.en, &e, Some(&mut ve))?;
            g.v.CreateVideoProcessorOutputView(a, &self.en, &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() }, Some(&mut vs))?;
            let usa = RECT { left: 0, top: 0, right: usa.0.min(self.de.0) as i32, bottom: usa.1.min(self.de.1) as i32 };
            let mut s = [D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(ve), ..Default::default() }];
            // El procesador es de cada conversor, pero su configuración pasa por el contexto común.
            let _uno = PASO.lock().unwrap();
            g.vc.VideoProcessorSetStreamSourceRect(&self.p, 0, true, Some(&usa));
            g.vc.VideoProcessorSetStreamDestRect(&self.p, 0, true, Some(&sitio));
            let r = g.vc.VideoProcessorBlt(&self.p, vs.as_ref(), 0, &s);
            ManuallyDrop::drop(&mut s[0].pInputSurface);
            r
        }
    }
}
static PASO: Mutex<()> = Mutex::new(());
