//! Momento escrito dentro de la imagen con cuadros claros y oscuros, para medir el retraso en las pruebas.
use std::time::{SystemTime, UNIX_EPOCH};

const N: usize = 40;

/// Décimas de milisegundo; da la vuelta cada 119 horas.
pub fn ahora() -> u32 {
    (SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_micros() / 100) as u32
}
pub fn bits(t: u32) -> u64 {
    let suma = t.to_le_bytes().iter().fold(5u8, |a, b| a.wrapping_mul(3).wrapping_add(*b)) & 15;
    0b1010 << 36 | (t as u64) << 4 | suma as u64
}
/// Ocupa la mitad izquierda de arriba: cada cuadro mide 1/80 del ancho.
pub fn poner(b: &mut [u8], w: usize, h: usize, t: u32) {
    let (l, v) = (w / 80, bits(t));
    for y in 0..(l * 2).min(h) {
        for x in 0..l * N {
            let c = if v >> (N - 1 - x / l) & 1 == 1 { 255 } else { 0 };
            b[(y * w + x) * 4..][..4].copy_from_slice(&[c, c, c, 255]);
        }
    }
}
pub fn leer(b: &[u8], w: usize, h: usize) -> Option<u32> {
    let l = w as f32 / 80.0;
    let y = l as usize;
    if l < 2.0 || y >= h {
        return None;
    }
    let v = (0..N).fold(0u64, |v, i| v << 1 | (b[(y * w + ((i as f32 + 0.5) * l) as usize) * 4 + 1] > 127) as u64);
    let t = (v >> 4) as u32;
    (bits(t) == v).then_some(t)
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn va_y_vuelve() {
        let mut b = vec![90; 640 * 360 * 4];
        assert!(super::leer(&b, 640, 360).is_none());
        for t in [0, 123_456_789, u32::MAX] {
            super::poner(&mut b, 640, 360, t);
            assert_eq!(super::leer(&b, 640, 360), Some(t));
        }
    }
}
