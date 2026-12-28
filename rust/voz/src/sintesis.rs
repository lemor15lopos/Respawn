//! Los sonidos de la aplicación, creados al momento.
use std::f32::consts::TAU;

pub const HZ: f32 = 48_000.0;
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
/// Cada cuántos milisegundos se repite un tono.
pub fn cada(nombre: &str) -> u64 {
    if nombre == "entrante" { 5200 } else { 6000 }
}
pub fn crear(nombre: &str, estilo: &str, volumen: f32) -> Vec<f32> {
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
