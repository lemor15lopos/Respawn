//! Notas de voz en Ogg Opus, y las WebM que graba la web antigua.
use crate::comun::HZ;
use opus_pure::{Application, OggOpusReader, OggOpusWriter, OpusDecoder, OpusEncoder, OpusHead, MAX_PACKET_BYTES, MAX_PACKET_SAMPLES};

pub const MAXIMO: usize = HZ as usize * 300;
const TRAMA: usize = HZ as usize / 50;

/// Codifica según va llegando el sonido; el resultado es el mismo que haciéndolo de una vez.
pub struct Escritor {
    opus: OpusEncoder,
    ogg: OggOpusWriter<Vec<u8>>,
    junta: Vec<f32>,
    b: Vec<u8>,
    /// Muestras recibidas.
    pub n: usize,
}
impl Escritor {
    pub fn new() -> Option<Self> {
        let mut opus = OpusEncoder::new(HZ as i32, 1, Application::Voip).ok()?;
        opus.bitrate_bps = 32_000;
        let ogg = OggOpusWriter::new(vec![], OpusHead::for_encoder(&opus, HZ)).ok()?;
        Some(Self { opus, ogg, junta: vec![], b: vec![0; MAX_PACKET_BYTES], n: 0 })
    }
    fn trama(&mut self, x: &[f32], dura: usize) -> Option<()> {
        let n = self.opus.encode(x, TRAMA, &mut self.b).ok()?;
        self.ogg.write_packet_with_duration(&self.b[..n], dura as u32).ok()
    }
    pub fn meter(&mut self, x: &[f32]) {
        let x = &x[..x.len().min(MAXIMO - self.n)];
        self.n += x.len();
        self.junta.extend(x);
        let junta = std::mem::take(&mut self.junta);
        let t = junta.chunks_exact(TRAMA);
        self.junta = t.remainder().to_vec();
        for t in t {
            let _ = self.trama(t, TRAMA);
        }
    }
    /// `None` si no llega a un cuarto de segundo.
    pub fn acabar(mut self) -> Option<Vec<u8>> {
        if self.n < HZ as usize / 4 {
            return None;
        }
        let mut t = std::mem::take(&mut self.junta);
        let mut falta = t.len() + self.opus.lookahead();
        t.resize(TRAMA, 0.0);
        while falta > 0 {
            let n = falta.min(TRAMA);
            self.trama(&t, n)?;
            falta -= n;
            t.fill(0.0);
        }
        self.ogg.finish().ok()
    }
}
#[cfg(any(test, not(target_arch = "wasm32")))]
pub fn codificar(x: &[f32]) -> Option<Vec<u8>> {
    let mut e = Escritor::new()?;
    e.meter(x);
    e.acabar()
}

fn numero(b: &[u8], i: &mut usize, marca: bool) -> Option<(u64, bool)> {
    let p = *b.get(*i)?;
    let n = p.leading_zeros() as usize + 1;
    if n > 8 {
        return None;
    }
    let mut v = if marca { p as u64 } else { p as u64 & ((1u64 << (8 - n)) - 1) };
    let mut unos = !marca && v == (1u64 << (8 - n)) - 1;
    for x in b.get(*i + 1..*i + n)? {
        v = v << 8 | *x as u64;
        unos &= *x == 255;
    }
    *i += n;
    Some((v, unos))
}
fn webm(b: &[u8]) -> Vec<&[u8]> {
    let (mut i, mut l) = (0, vec![]);
    while i < b.len() {
        let Some((id, _)) = numero(b, &mut i, true) else { break };
        let Some((n, _)) = numero(b, &mut i, false) else { break };
        if matches!(id, 0x1853_8067 | 0x1F43_B675 | 0xA0) {
            continue;
        }
        let Some(d) = usize::try_from(n).ok().and_then(|n| b.get(i..i.checked_add(n)?)) else { break };
        i += d.len();
        if matches!(id, 0xA3 | 0xA1) {
            let mut j = 0;
            if numero(d, &mut j, false).is_some() {
                l.extend(d.get(j + 3..));
            }
        }
    }
    l
}
/// Devuelve el sonido en mono a 48 kHz.
pub fn leer(b: &[u8]) -> Option<Vec<f32>> {
    let mut dec = OpusDecoder::new(HZ as i32, 1).ok()?;
    let mut t = vec![0.0; MAX_PACKET_SAMPLES];
    let mut x = vec![];
    let mut meter = |p: &[u8]| {
        if let Ok(n) = dec.decode(p, MAX_PACKET_SAMPLES, &mut t) {
            x.extend_from_slice(&t[..n]);
        }
        x.len() < MAXIMO * 2
    };
    if b.starts_with(b"OggS") {
        for p in OggOpusReader::new_strict(b).ok()?.packets() {
            if !meter(&p.ok()?.data) {
                break;
            }
        }
    } else if b.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) && b.windows(6).take(2000).any(|w| w == b"A_OPUS") {
        for p in webm(b) {
            if !meter(p) {
                break;
            }
        }
    }
    (!x.is_empty()).then_some(x)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        let x: Vec<f32> = (0..HZ).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / HZ as f32).sin() * 0.3).collect();
        let y = leer(&codificar(&x).unwrap()).unwrap();
        assert!((47_000..52_000).contains(&y.len()), "{}", y.len());
        assert!(y[10_000..40_000].iter().fold(0f32, |a, b| a.max(b.abs())) > 0.2);
        assert!(leer(b"cualquier cosa").is_none() && leer(b"OggSroto").is_none() && leer(&[0x1A, 0x45, 0xDF, 0xA3, 255, 255]).is_none());
        if let Some(b) = std::env::var("NOTA_WEBM").ok().and_then(|r| std::fs::read(r).ok()) {
            let y = leer(&b).expect("nota de la web");
            assert!(y.len() > HZ as usize && y.iter().fold(0f32, |a, b| a.max(b.abs())) > 0.01, "{}", y.len());
            println!("nota de la web: {:.1} s", y.len() as f32 / HZ as f32);
        }
    }
    #[test]
    fn a_trozos_sale_igual() {
        for n in [HZ as usize / 4, 48_000, 50_137, 960 * 53] {
            let x: Vec<f32> = (0..n).map(|i| (i as f32 * 0.03).sin() * (i as f32 * 0.0007).cos() * 0.4).collect();
            let mut o = OpusEncoder::new(HZ as i32, 1, Application::Voip).unwrap();
            o.bitrate_bps = 32_000;
            let junto = o.encode_ogg(&x, vec![]).unwrap();
            for trozo in [128, 480, 4801] {
                let mut e = Escritor::new().unwrap();
                x.chunks(trozo).for_each(|t| e.meter(t));
                assert_eq!(e.acabar().unwrap(), junto, "{n} {trozo}");
            }
        }
        assert!(codificar(&[0.1; 11_999]).is_none());
        let mut e = Escritor::new().unwrap();
        e.n = MAXIMO;
        e.meter(&[0.1; 5000]);
        assert_eq!(e.n, MAXIMO);
    }
}
