//! Sonidos suaves creados al momento, los mismos que en la web.
use crate::sintesis::{cada, crear, HZ};
use cpal::traits::{DeviceTrait, StreamTrait};
use std::{
    sync::mpsc::{channel, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};

enum Orden {
    Tocar(Vec<f32>),
    Repetir(Vec<f32>, Duration),
    Parar,
    Nota(Vec<f32>),
}
pub struct Sonidos(Sender<Orden>);
impl Default for Sonidos {
    fn default() -> Self {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let mut sonando: Vec<(cpal::Stream, Instant, bool)> = vec![];
            let mut bucle: Option<(Vec<f32>, Duration, Instant)> = None;
            let mut nota: Option<(cpal::Stream, Instant, bool)> = None;
            loop {
                let espera = if sonando.is_empty() && nota.is_none() && bucle.is_none() { Duration::from_secs(3600) } else { Duration::from_millis(100) };
                match rx.recv_timeout(espera) {
                    Ok(Orden::Tocar(x)) => sonando.extend(sonar(x, false)),
                    Ok(Orden::Repetir(x, cada)) => {
                        sonando.retain(|s| !s.2);
                        bucle = Some((x, cada, Instant::now()));
                    }
                    Ok(Orden::Parar) => {
                        bucle = None;
                        sonando.retain(|s| !s.2);
                    }
                    Ok(Orden::Nota(x)) => {
                        nota = None;
                        if !x.is_empty() {
                            nota = sonar(x, false);
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(_) => return,
                }
                let ahora = Instant::now();
                sonando.retain(|s| s.1 > ahora);
                nota = nota.filter(|s| s.1 > ahora);
                if let Some((x, cada, toca)) = &mut bucle {
                    if *toca <= ahora {
                        *toca = ahora + *cada;
                        sonando.extend(sonar(x.clone(), true));
                    }
                }
            }
        });
        Self(tx)
    }
}
pub(crate) fn sonar(x: Vec<f32>, bucle: bool) -> Option<(cpal::Stream, Instant, bool)> {
    let d = crate::audio::altavoz()?;
    let c = d.default_output_config().ok()?;
    if c.sample_format() != cpal::SampleFormat::F32 {
        return None;
    }
    let c = c.config();
    let (n, paso, dura) = (c.channels as usize, HZ as f64 / c.sample_rate as f64, x.len() as f32 / HZ);
    let mut pos = 0.0f64;
    let s = d
        .build_output_stream(
            c,
            move |b: &mut [f32], _: &_| {
                for t in b.chunks_mut(n) {
                    let i = pos as usize;
                    let (a, z) = (x.get(i).copied().unwrap_or(0.0), x.get(i + 1).copied().unwrap_or(0.0));
                    t.fill(a + (z - a) * pos.fract() as f32);
                    pos += paso;
                }
            },
            |_| {},
            None,
        )
        .ok()?;
    s.play().ok()?;
    Some((s, Instant::now() + Duration::from_secs_f32(dura + 0.2), bucle))
}
impl Sonidos {
    pub fn tocar(&self, nombre: &str, estilo: &str, volumen: f32) {
        self.mandar(Orden::Tocar(crear(nombre, estilo, volumen)));
    }
    pub fn repetir(&self, nombre: &str, estilo: &str, volumen: f32) {
        self.mandar(Orden::Repetir(crear(nombre, estilo, volumen), Duration::from_millis(cada(nombre))));
    }
    /// Reproduce una grabación y la corta `parar_nota`.
    pub fn nota(&self, x: Vec<f32>) {
        self.mandar(Orden::Nota(x));
    }
    pub fn parar_nota(&self) {
        self.mandar(Orden::Nota(vec![]));
    }
    pub fn parar(&self) {
        self.mandar(Orden::Parar);
    }
    fn mandar(&self, o: Orden) {
        if !cfg!(feature = "prueba") {
            let _ = self.0.send(o);
        }
    }
}
