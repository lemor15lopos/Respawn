//! Lleva cada imagen de la tarjeta a donde se vea: el visor o, reducida, la interfaz.
use super::gpu::{encajar, Conversor, Gpu, Tam};
use crate::video::{Cuadro, Emisor};
use std::{
    sync::{atomic::Ordering::Relaxed, Arc},
    time::{Duration, Instant},
};
use windows::{
    core::Result,
    Win32::Graphics::{Direct3D11::*, Dxgi::Common::*},
};

struct Mini {
    conv: Conversor,
    sale: ID3D11Texture2D,
    lee: ID3D11Texture2D,
    desde: Instant,
}
pub struct Muestra {
    ses: String,
    flujo: String,
    paso: Duration,
    ultima: Option<Instant>,
    mini: Option<Mini>,
}
impl Muestra {
    /// `paso`: cada cuánto, como mucho, se manda a la interfaz.
    pub fn new(ses: String, flujo: String, paso: Duration) -> Self {
        Self { ses, flujo, paso, ultima: None, mini: None }
    }
    /// `t` es NV12; de ella valen `tam` puntos desde arriba a la izquierda.
    pub fn poner(&mut self, e: &Emisor, g: &Arc<Gpu>, t: &ID3D11Texture2D, trozo: u32, tam: Tam) {
        let ancho = e.anchura.load(Relaxed);
        if ancho == 0 || self.ultima.is_some_and(|u| u.elapsed() < self.paso) {
            return;
        }
        self.ultima = Some(Instant::now());
        match self.reducir(g, t, trozo, tam, ancho) {
            Ok(c) => (e.pintor)(&self.ses, &self.flujo, c),
            Err(x) => {
                eprintln!("vista: {x}");
                self.mini = None;
            }
        }
    }
    fn reducir(&mut self, g: &Gpu, t: &ID3D11Texture2D, trozo: u32, tam: Tam, ancho: u32) -> Result<Cuadro> {
        let mut q = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: puntero de salida local.
        unsafe { t.GetDesc(&mut q) };
        let (de, an) = ((q.Width, q.Height), ancho.clamp(160, tam.0.max(160)) & !1);
        let a = (an, ((tam.1 as u64 * an as u64 / tam.0.max(1) as u64) as u32).max(2) & !1);
        // Al cambiar de tamaño la ventana no se rehace en cada paso.
        let vale = self.mini.as_ref().is_some_and(|m| m.conv.de == de && (m.conv.a == a || m.desde.elapsed() < Duration::from_millis(150)));
        let m = match self.mini.take() {
            Some(m) if vale => m,
            _ => Mini { conv: Conversor::new(g, de, a, false)?, sale: g.textura(a, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET)?, lee: g.lectura(a, DXGI_FORMAT_B8G8R8A8_UNORM)?, desde: Instant::now() },
        };
        let m = self.mini.insert(m);
        let (w, h) = (m.conv.a.0 as usize, m.conv.a.1 as usize);
        m.conv.pasar(g, t, trozo, tam, &m.sale, encajar(tam, m.conv.a))?;
        let mut rgba = vec![0u8; w * h * 4];
        g.leer(&m.sale, &m.lee, |p, paso| {
            for (y, f) in rgba.chunks_exact_mut(w * 4).enumerate() {
                // SAFETY: cada fila tiene al menos w * 4 bytes.
                let o = unsafe { std::slice::from_raw_parts(p.add(y * paso), w * 4) };
                f.chunks_exact_mut(4).zip(o.chunks_exact(4)).for_each(|(a, b)| a.copy_from_slice(&[b[2], b[1], b[0], 255]));
            }
        })?;
        Ok(Cuadro { ancho: w as u32, alto: h as u32, rgba })
    }
}
