//! Sonidos suaves creados al momento, los mismos que en la web.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    f32::consts::TAU,
    sync::mpsc::{channel, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};

const HZ: f32 = 48_000.0;
type Nota = (f32, f32, f32);
fn frase(n: &str) -> &'static [Nota] {
    match n {
        "mensaje" => &[(76., 0., 0.7), (79., 0.12, 0.55)],
        "mencion" => &[(72., 0., 0.7), (76., 0.13, 0.7), (79., 0.26, 0.75)],
        "enviar" => &[(67., 0., 0.3)],
        "entra" => &[(64., 0., 0.6), (67., 0.12, 0.6), (72., 0.24, 0.6)],
        "sale" => &[(72., 0., 0.55), (67., 0.13, 0.5), (64., 0.26, 0.45)],
        "silenciar" => &[(67., 0., 0.45), (60., 0.09, 0.4)],
        "activar" => &[(60., 0., 0.4), (67., 0.09, 0.45)],
        "colgar" => &[(67., 0., 0.55), (64., 0.15, 0.5), (60., 0.3, 0.5)],
        "entrante" => &[(60., 0., 0.5), (67., 0.42, 0.45), (72., 0.84, 0.5), (76., 1.26, 0.5), (74., 1.9, 0.4), (67., 2.4, 0.35)],
        "saliente" => &[(48., 0., 0.42), (55., 0.15, 0.34), (64., 0.3, 0.26), (71., 0.45, 0.12)],
        _ => &[],
    }
}
fn crear(nombre: &str, estilo: &str, volumen: f32) -> Vec<f32> {
    let (parciales, ataque, dura, eco): (&[(f32, f32)], f32, f32, f32) = match if nombre == "saliente" { "manto" } else { estilo } {
        "madera" => (&[(1., 1.), (3.93, 0.09)], 0.01, 0.65, 0.26),
        "cuencos" => (&[(1., 1.), (1.004, 0.6), (2.71, 0.1)], 0.07, 2.6, 0.5),
        "manto" => (&[(1., 1.), (1.003, 0.7), (2., 0.12)], 0.7, 3.4, 0.55),
        _ => (&[(1., 1.), (2., 0.2), (3.01, 0.05)], 0.018, 1.5, 0.42),
    };
    let notas = frase(nombre);
    let largo = notas.iter().fold(0.0f32, |a, n| a.max(n.1)) + ataque + dura * 1.6 + 0.6;
    let mut x = vec![0.0f32; (largo * HZ) as usize];
    for (n, m, v) in notas {
        for (mul, f) in parciales {
            let (hz, d) = (440.0 * 2f32.powf((n - 69.0) / 12.0) * mul, dura / mul.sqrt() / 4.0);
            for (i, s) in x[(m * HZ) as usize..].iter_mut().enumerate().take(((ataque + d * 6.4) * HZ) as usize) {
                let t = i as f32 / HZ;
                let e = if t < ataque { t / ataque } else { (-(t - ataque) / d).exp() };
                *s += (TAU * hz * t).sin() * e * v * f * 0.2;
            }
        }
    }
    for (retraso, f) in [(0.061, 0.5), (0.107, 0.35), (0.173, 0.25)] {
        let r = (retraso * HZ) as usize;
        for i in r..x.len() {
            x[i] += x[i - r] * f * eco * 0.5;
        }
    }
    let k = volumen.clamp(0.0, 1.0).powf(1.6) * 1.5;
    let (cola, n) = ((0.2 * HZ) as usize, x.len());
    x.iter_mut().enumerate().for_each(|(i, s)| *s = (*s * k * ((n - i) as f32 / cola as f32).min(1.0)).clamp(-1.0, 1.0));
    x
}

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
fn sonar(x: Vec<f32>, bucle: bool) -> Option<(cpal::Stream, Instant, bool)> {
    let d = cpal::default_host().default_output_device()?;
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
        let cada = if nombre == "entrante" { 5200 } else { 6000 };
        self.mandar(Orden::Repetir(crear(nombre, estilo, volumen), Duration::from_millis(cada)));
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

#[cfg(test)]
mod pruebas {
    #[test]
    fn suaves() {
        for n in ["mensaje", "mencion", "enviar", "entra", "sale", "silenciar", "activar", "colgar", "entrante", "saliente"] {
            for e in ["cristal", "madera", "cuencos"] {
                let x = super::crear(n, e, 0.5);
                let pico = x.iter().fold(0f32, |a, b| a.max(b.abs()));
                assert!(pico > 0.01 && pico < 0.6, "{n} {e} {pico}");
                assert!(x.windows(2).all(|w| (w[1] - w[0]).abs() < 0.08) && x.last().unwrap().abs() < 0.001, "{n} {e}");
            }
        }
    }
}
