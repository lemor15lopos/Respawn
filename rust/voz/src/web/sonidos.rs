//! Sonidos suaves creados al momento, los mismos que en el programa.
use super::{
    audio::{contexto, suena, Uso},
    util::*,
};
use crate::sintesis::{cada, crear, HZ};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use web_sys::{AudioBuffer, AudioBufferSourceNode, GainNode};

/// Algo que está sonando; al soltarlo se apaga en un instante, sin chasquido.
struct Suena {
    n: AudioBufferSourceNode,
    g: GainNode,
    _uso: Uso,
}
impl Drop for Suena {
    fn drop(&mut self) {
        let ya = self.g.context().current_time();
        let _ = self.g.gain().set_target_at_time(0.0, ya, 0.03);
        #[allow(deprecated)]
        let _ = self.n.stop_with_when(ya + 0.2);
    }
}
impl Suena {
    async fn new(b: &AudioBuffer, fuerza: f32) -> Res<Self> {
        let _uso = Uso::new();
        let c = suena().await?;
        let (n, g) = (c.create_buffer_source()?, c.create_gain()?);
        n.set_buffer(Some(b));
        g.gain().set_value(fuerza);
        n.connect_with_audio_node(&g)?.connect_with_audio_node(&c.destination())?;
        n.start()?;
        Ok(Self { n, g, _uso })
    }
}
fn guardar(x: &[f32]) -> Res<AudioBuffer> {
    let b = contexto()?.create_buffer(1, x.len().max(1) as u32, HZ)?;
    b.copy_to_channel(x, 0)?;
    Ok(b)
}
/// Los iPhone callan la web con el interruptor de silencio salvo que se diga que esto es para escucharlo.
fn sesion(tipo: &str) {
    let s = ver(&ventana().navigator(), "audioSession");
    if !s.is_undefined() {
        poner(&s, "type", tipo);
    }
}

#[derive(Default)]
struct Dentro {
    hechos: RefCell<Vec<(String, AudioBuffer)>>,
    /// Cambian al parar: lo que estuviera en marcha lo ve y se calla.
    vuelta: Cell<u32>,
    turno: Cell<u32>,
    bucle: RefCell<Option<Suena>>,
    nota: RefCell<Option<Suena>>,
}
impl Dentro {
    fn sonido(&self, nombre: &str, estilo: &str, volumen: f32) -> Res<AudioBuffer> {
        let clave = format!("{nombre}/{estilo}/{volumen}");
        if let Some(b) = self.hechos.borrow().iter().find(|h| h.0 == clave) {
            return Ok(b.1.clone());
        }
        let b = guardar(&crear(nombre, estilo, volumen))?;
        let mut h = self.hechos.borrow_mut();
        if h.len() > 11 {
            h.remove(0);
        }
        h.push((clave, b.clone()));
        Ok(b)
    }
}
pub struct Sonidos(Rc<Dentro>);
impl Default for Sonidos {
    fn default() -> Self {
        super::audio::preparar();
        Self(Rc::default())
    }
}
impl Sonidos {
    pub fn tocar(&self, nombre: &str, estilo: &str, volumen: f32) {
        let Ok(b) = self.0.sonido(nombre, estilo, volumen) else { return };
        lanzar(async move {
            if let Ok(_s) = Suena::new(&b, 1.0).await {
                espera(b.duration() * 1000.0 + 200.0).await;
            }
        });
    }
    pub fn repetir(&self, nombre: &str, estilo: &str, volumen: f32) {
        self.parar();
        let Ok(b) = self.0.sonido(nombre, estilo, volumen) else { return };
        let (d, mia, cada, sube) = (self.0.clone(), self.0.vuelta.get(), cada(nombre) as f64, nombre == "entrante");
        lanzar(async move {
            let mut fuerza = if sube { 0.4 } else { 1.0f32 };
            loop {
                let s = Suena::new(&b, fuerza.min(1.0)).await.ok();
                if d.vuelta.get() != mia {
                    return;
                }
                *d.bucle.borrow_mut() = s;
                fuerza += 0.2;
                espera(cada).await;
                if d.vuelta.get() != mia {
                    return;
                }
            }
        });
    }
    pub fn parar(&self) {
        self.0.vuelta.set(self.0.vuelta.get() + 1);
        self.0.bucle.take();
    }
    /// Reproduce una grabación y la corta `parar_nota`.
    pub fn nota(&self, x: Vec<f32>) {
        self.parar_nota();
        let Ok(b) = guardar(&x) else { return };
        let (d, mia) = (self.0.clone(), self.0.turno.get());
        sesion("playback");
        lanzar(async move {
            let s = Suena::new(&b, 1.0).await.ok();
            if d.turno.get() != mia {
                return;
            }
            *d.nota.borrow_mut() = s;
            espera(b.duration() * 1000.0 + 200.0).await;
            if d.turno.get() == mia {
                d.nota.take();
                sesion("auto");
            }
        });
    }
    pub fn parar_nota(&self) {
        self.0.turno.set(self.0.turno.get() + 1);
        if self.0.nota.take().is_some() {
            sesion("auto");
        }
    }
}
