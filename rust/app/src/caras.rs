use crate::{Accion, Bus, Datos, Ventana};
#[cfg(not(web))]
use crate::{animaciones, archivos::{self, Foto}};
use nucleo::{api::Api, reloj::lanzar};
#[cfg(not(web))]
use nucleo::{reloj::aparte, Fallo, Res};
#[cfg(not(web))]
use slint::Image;
use slint::{ComponentHandle, ModelRc, VecModel};
#[cfg(not(web))]
use std::path::{Path, PathBuf};
use std::{cell::RefCell, collections::HashMap, sync::Arc};
use tokio::sync::Semaphore;

pub type Medida = (String, u32, u32, u32);
const BARRAS: usize = 40;
const TOPE_NOTA: usize = 1_500_000;

#[cfg(not(web))]
thread_local!(static IMAGENES: RefCell<HashMap<Medida, Image>> = RefCell::default());
thread_local! {
    static ONDAS: RefCell<HashMap<String, (ModelRc<f32>, f32)>> = RefCell::default();
}
static TURNOS: Semaphore = Semaphore::const_new(4);

pub fn tiempo(s: f32) -> String {
    let s = s.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}
pub fn valida(r: &str) -> bool {
    r.len() < 200 && !r.contains("..") && r.contains('/') && r.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_./".contains(&c))
}

pub fn conectar(d: &Datos, bus: &Bus) {
    #[cfg(not(web))]
    let b = bus.clone();
    #[cfg(not(web))]
    d.on_retrato(move |ruta, w, h, r, _| {
        if !valida(&ruta) || !(1..=2000).contains(&w) || !(1..=2000).contains(&h) {
            return Image::default();
        }
        let k = (ruta.to_string(), w as u32, h as u32, r.max(0) as u32);
        if let Some(i) = ruta.ends_with(".gif").then(|| animaciones::actual(&animaciones::clave(&k))).flatten() {
            return i;
        }
        IMAGENES.with_borrow_mut(|m| {
            if m.len() > 600 {
                m.clear();
            }
            m.entry(k.clone()).or_insert_with(|| {
                b.enviar(Accion::Cara(k));
                Image::default()
            }).clone()
        })
    });
    let b = bus.clone();
    d.on_onda(move |ruta, _| onda(&b, &ruta).0);
    let b = bus.clone();
    d.on_dura(move |ruta, _| {
        let s = onda(&b, &ruta).1;
        if s > 0.0 { tiempo(s).into() } else { "".into() }
    });
}
fn onda(bus: &Bus, ruta: &str) -> (ModelRc<f32>, f32) {
    ONDAS.with_borrow_mut(|m| {
        if m.len() > 300 {
            m.clear();
        }
        m.entry(ruta.into()).or_insert_with(|| {
            if !ruta.is_empty() {
                bus.enviar(Accion::Onda(ruta.into()));
            }
            (ModelRc::new(VecModel::from(vec![0.0; BARRAS])), 0.0)
        }).clone()
    })
}
fn otra(v: &Ventana) {
    let d = v.global::<Datos>();
    d.set_version(d.get_version() + 1);
}

#[cfg(web)]
pub use crate::web::lienzo::lista;
#[cfg(web)]
pub fn traer_cara(_: Arc<Api>, _: Bus, _: Medida) {}
#[cfg(not(web))]
pub fn traer_cara(api: Arc<Api>, bus: Bus, k: Medida) {
    lanzar(async move {
        let Ok(_t) = TURNOS.acquire().await else { return };
        let datos = match k.0.as_str() {
            crate::datos::CARA_BOT => Ok(include_bytes!("../ui/bot.png").to_vec()),
            crate::datos::PORTADA_BOT => Ok(include_bytes!("../ui/bot-portada.png").to_vec()),
            r => api.publico("perfiles", r, 6 << 20).await,
        };
        let f = match datos {
            Ok(b) => {
                let (w, h, r) = (k.1, k.2, k.3);
                let (k, bus) = (animaciones::clave(&k), bus.clone());
                aparte(move || {
                    if let Some(l) = animaciones::leer(&b, |i| redondear(i, w, h, r)) {
                        animaciones::poner(&bus, k, l);
                    }
                    recortada(b, w, h, r)
                }).await.ok().flatten()
            }
            Err(_) => None,
        };
        let _ = bus.ventana.upgrade_in_event_loop(move |v| match f {
            Some(f) => {
                IMAGENES.with_borrow_mut(|m| m.insert(k, Image::from_rgba8(f)));
                otra(&v);
            }
            None => drop(IMAGENES.with_borrow_mut(|m| m.remove(&k))),
        });
    });
}
pub fn traer_onda(api: Arc<Api>, bus: Bus, ruta: String) {
    lanzar(async move {
        let Ok(_t) = TURNOS.acquire().await else { return };
        let Ok(b) = api.bajar("archivos", &ruta, TOPE_NOTA).await else { return };
        if let Some(x) = crate::oido::leer(b).await {
            poner_onda(&bus, ruta, &x);
        }
    });
}
pub fn poner_onda(bus: &Bus, ruta: String, x: &[f32]) {
    let (l, s) = (barras(x), x.len() as f32 / 48_000.0);
    let _ = bus.ventana.upgrade_in_event_loop(move |v| {
        ONDAS.with_borrow_mut(|m| m.insert(ruta, (ModelRc::new(VecModel::from(l)), s)));
        otra(&v);
    });
}
fn barras(x: &[f32]) -> Vec<f32> {
    let n = x.len().div_ceil(BARRAS).max(1);
    let mut l: Vec<f32> = x.chunks(n).map(|t| (t.iter().map(|v| v * v).sum::<f32>() / t.len() as f32).sqrt()).collect();
    l.resize(BARRAS, 0.0);
    let m = l.iter().copied().fold(0.004, f32::max);
    l.iter().map(|v| (v / m).sqrt()).collect()
}

#[cfg(not(web))]
fn recortada(b: Vec<u8>, w: u32, h: u32, r: u32) -> Option<Foto> {
    redondear(archivos::abrir(b)?, w, h, r)
}
#[cfg(not(web))]
fn redondear(i: image::DynamicImage, w: u32, h: u32, r: u32) -> Option<Foto> {
    let mut i = i.resize_to_fill(w, h, image::imageops::FilterType::CatmullRom).into_rgba8();
    let r = r.min(w / 2).min(h / 2) as f32;
    if r > 0.0 {
        let (mx, my) = (w as f32 / 2.0, h as f32 / 2.0);
        for (x, y, p) in i.enumerate_pixels_mut() {
            let dx = ((x as f32 + 0.5 - mx).abs() - (mx - r)).max(0.0);
            let dy = ((y as f32 + 0.5 - my).abs() - (my - r)).max(0.0);
            p[3] = (p[3] as f32 * (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0)) as u8;
        }
    }
    Some(Foto::clone_from_slice(&i, w, h))
}
#[cfg(not(web))]
pub async fn lista(p: PathBuf, w: u32, h: u32, e: (f32, f32, f32)) -> Res<(&'static str, Vec<u8>)> {
    aparte(move || preparar(&p, w, h, e)).await.map_err(|_| Fallo("No se pudo leer esa imagen".into()))?
}
/// Devuelve la extensión y la imagen lista para subir
/// `e` es el encuadre: centro (de 0 a 1) y aumento.
#[cfg(not(web))]
pub fn preparar(p: &Path, w: u32, h: u32, e: (f32, f32, f32)) -> Res<(&'static str, Vec<u8>)> {
    let mal = || Fallo("No se pudo leer esa imagen".into());
    if std::fs::metadata(p).map_err(|_| mal())?.len() > 25 << 20 {
        return Err(Fallo("Elige una imagen de 25 MB como máximo".into()));
    }
    let b = std::fs::read(p).map_err(|_| mal())?;
    let i = archivos::abrir(b.clone()).ok_or_else(mal)?;
    if b.starts_with(b"GIF8") && b.len() <= 1 << 20 {
        return Ok(("gif", b));
    }
    let i = {
        let (iw, ih) = (i.width() as f32, i.height() as f32);
        let k = (w as f32 / iw).max(h as f32 / ih) * e.2.clamp(1.0, 4.0);
        let (cw, ch) = ((w as f32 / k).min(iw), (h as f32 / k).min(ih));
        let (x, y) = ((e.0 * iw - cw / 2.0).clamp(0.0, iw - cw), (e.1 * ih - ch / 2.0).clamp(0.0, ih - ch));
        i.crop_imm(x as u32, y as u32, (cw as u32).max(1), (ch as u32).max(1)).resize_to_fill(w, h, image::imageops::FilterType::Lanczos3)
    };
    let mut s = vec![];
    if i.color().has_alpha() && i.to_rgba8().pixels().any(|p| p[3] < 255) {
        i.write_to(&mut std::io::Cursor::new(&mut s), image::ImageFormat::Png).map_err(|_| mal())?;
        return Ok(("png", s));
    }
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut s, 90).encode_image(&i.into_rgb8()).map_err(|_| mal())?;
    Ok(("jpeg", s))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn redonda() {
        let f = recortada(include_bytes!("../ui/icono.png").to_vec(), 40, 40, 20).unwrap();
        assert_eq!((f.width(), f.height(), f.as_slice()[0].a), (40, 40, 0));
        assert!(valida("a-1/avatar-2.png") && !valida("../x/y") && !valida("a/b?c") && !valida(""));
        assert!(preparar(Path::new("ui/icono.png"), 256, 256, (0.2, 0.9, 2.5)).unwrap().1.len() < 3 << 20);
        let b = barras(&vec![0.5; 48_000]);
        assert!(b.len() == BARRAS && b[0] > 0.9 && barras(&[]).len() == BARRAS && tiempo(65.4) == "1:05");
    }
}
