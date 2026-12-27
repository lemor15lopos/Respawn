//! medir <yo.f32> <otra.f32> <salida.f32>: hablo yo, luego la voz de fondo a varias distancias y vuelvo yo.
use limpia::*;
fn leer(p: &str) -> Vec<f32> {
    std::fs::read(p).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
}
fn db(x: &[f32]) -> f32 {
    10.0 * (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32 + 1e-12).log10()
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (yo, otra) = (leer(&a[1]), leer(&a[2]));
    for mio in [1.0, 0.3, 0.1] {
        for lejos in [-6.0f32, -10.0, -15.0, -20.0, -26.0] {
            let g = mio * 10f32.powf(lejos / 20.0);
            let mut x: Vec<f32> = yo.iter().map(|s| s * mio).collect();
            let i = x.len();
            x.extend(otra.iter().map(|s| s * g));
            let j = x.len();
            x.extend(yo.iter().map(|s| s * mio));
            let mut l = Limpia::default();
            let mut y = x.clone();
            y.chunks_exact_mut(PASO).for_each(|t| l.pasar(t, Modo::Voz));
            let d = PASO * 4;
            let q = |a: usize, b: usize| db(&y[a + d..(b + d).min(y.len())]) - db(&x[a..b]);
            println!("mi voz {:>4.0} dB, otra {lejos:>3} dB -> yo {:+.1}, otra {:+.1}, yo otra vez {:+.1}", db(&x[..i]), q(0, i), q(i, j), q(j, x.len()));
            if mio == 1.0 && lejos == -15.0 {
                std::fs::write(&a[3], y.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>()).unwrap();
            }
        }
    }
    let t = std::time::Instant::now();
    let mut l = Limpia::default();
    let mut y = yo.clone();
    let n = y.chunks_exact_mut(PASO).map(|t| l.pasar(t, Modo::Voz)).count();
    println!("{:.3} ms por cada 10 ms", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
}
