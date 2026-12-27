//! GIF animados: unos pocos cuadros en memoria que se van turnando.
use crate::{archivos::Foto, Bus, Datos};
use image::AnimationDecoder;
use slint::{ComponentHandle, Image, Timer, TimerMode};
use std::{cell::RefCell, collections::HashMap, io::Cursor, time::{Duration, Instant}};

const TOPE: usize = 6 << 20;
const TOTAL: usize = 40 << 20;
struct Tira {
    cuadros: Vec<(Image, u32)>,
    dura: u32,
    desde: Instant,
    peso: usize,
    vista: std::cell::Cell<Instant>,
}
thread_local! {
    static TIRAS: RefCell<HashMap<String, Tira>> = RefCell::default();
    static RELOJ: Timer = Timer::default();
}

pub fn clave(k: &crate::caras::Medida) -> String {
    format!("{}|{}|{}|{}", k.0, k.1, k.2, k.3)
}
/// Cuadros ya a su tamaño, con lo que dura cada uno en milésimas. Nada si no se mueve.
pub fn leer(b: &[u8], mut ajustar: impl FnMut(image::DynamicImage) -> Option<Foto>) -> Option<Vec<(Foto, u32)>> {
    if !b.starts_with(b"GIF8") {
        return None;
    }
    let mut d = image::codecs::gif::GifDecoder::new(Cursor::new(b)).ok()?;
    let mut limites = image::Limits::default();
    limites.max_image_width = Some(2000);
    limites.max_image_height = Some(2000);
    limites.max_alloc = Some(64 << 20);
    image::ImageDecoder::set_limits(&mut d, limites).ok()?;
    let (mut l, mut peso): (Vec<(Foto, u32)>, usize) = (vec![], 0);
    for c in d.into_frames().take(400) {
        let Ok(c) = c else { break };
        let (n, m) = c.delay().numer_denom_ms();
        let ms = (n / m.max(1)).max(20);
        match l.last_mut() {
            // Lo que no cabe, o va demasiado seguido, alarga el cuadro anterior.
            Some(u) if peso > TOPE || u.1 < 60 => u.1 += ms,
            _ => {
                let f = ajustar(c.into_buffer().into())?;
                peso += f.as_bytes().len();
                l.push((f, ms));
            }
        }
    }
    (l.len() > 1).then_some(l)
}
pub fn poner(bus: &Bus, k: String, l: Vec<(Foto, u32)>) {
    let w = bus.ventana.clone();
    let _ = bus.ventana.upgrade_in_event_loop(move |_| {
        let ahora = Instant::now();
        let t = Tira { dura: l.iter().map(|c| c.1).sum(), peso: l.iter().map(|c| c.0.as_bytes().len()).sum(), cuadros: l.into_iter().map(|c| (Image::from_rgba8(c.0), c.1)).collect(), desde: ahora, vista: ahora.into() };
        TIRAS.with_borrow_mut(|m| {
            m.insert(k, t);
            while m.len() > 1 && m.values().map(|t| t.peso).sum::<usize>() > TOTAL {
                let Some(v) = m.iter().min_by_key(|x| x.1.vista.get()).map(|x| x.0.clone()) else { break };
                m.remove(&v);
            }
        });
        RELOJ.with(|r| if !r.running() {
            r.start(TimerMode::Repeated, Duration::from_millis(80), move || {
                let Some(v) = w.upgrade().filter(|v| v.window().is_visible() && !v.window().is_minimized()) else { return };
                let d = v.global::<Datos>();
                d.set_version(d.get_version() + 1);
                let quedan = TIRAS.with_borrow_mut(|m| {
                    m.retain(|_, t| t.vista.get().elapsed() < Duration::from_secs(120));
                    !m.is_empty()
                });
                if !quedan {
                    RELOJ.with(|r| r.stop());
                }
            });
        });
    });
}
pub fn actual(k: &str) -> Option<Image> {
    TIRAS.with_borrow(|m| {
        let t = m.get(k)?;
        t.vista.set(Instant::now());
        let mut p = (t.desde.elapsed().as_millis() % t.dura.max(1) as u128) as u32;
        t.cuadros.iter().find(|c| {
            let aqui = p < c.1;
            p = p.saturating_sub(c.1);
            aqui
        }).or(t.cuadros.first()).map(|c| c.0.clone())
    })
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn gif() {
        let mut b = vec![];
        {
            let mut e = image::codecs::gif::GifEncoder::new(&mut b);
            for c in [10u8, 200, 90] {
                e.encode_frame(image::Frame::from_parts(image::RgbaImage::from_pixel(8, 8, image::Rgba([c, c, c, 255])), 0, 0, image::Delay::from_numer_denom_ms(100, 1))).unwrap();
            }
        }
        let l = super::leer(&b, |i| Some(crate::archivos::Foto::clone_from_slice(&i.into_rgba8(), 8, 8))).unwrap();
        assert_eq!((l.len(), l[1].1), (3, 100));
        assert!(super::leer(b"nada", |_| None).is_none());
    }
}
