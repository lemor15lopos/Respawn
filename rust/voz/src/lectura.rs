//! Lectura en voz alta con la voz del sistema.
use crate::sonidos::sonar;
use std::{
    sync::{mpsc::{channel, Receiver, RecvTimeoutError, Sender}, OnceLock},
    time::{Duration, Instant},
};

static COLA: OnceLock<Sender<String>> = OnceLock::new();

/// Lee el texto cuando acabe lo anterior; vacío, se calla y olvida lo pendiente.
pub fn decir(t: &str) {
    let c = COLA.get_or_init(|| {
        let (tx, rx) = channel();
        std::thread::spawn(move || leer(rx));
        tx
    });
    let _ = c.send(t.into());
}
fn leer(rx: Receiver<String>) {
    let mut cola = std::collections::VecDeque::new();
    let mut suena: Option<(cpal::Stream, Instant, bool)> = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(if suena.is_some() || !cola.is_empty() { 100 } else { 3_600_000 })) {
            Ok(t) if t.is_empty() => {
                cola.clear();
                suena = None;
            }
            Ok(t) if cola.len() < 20 => cola.push_back(t),
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(_) => return,
        }
        suena = suena.filter(|s| s.1 > Instant::now());
        if suena.is_none() {
            suena = cola.pop_front().and_then(|t| de_wav(&sintetizar(&t)?)).and_then(|x| sonar(x, false));
        }
    }
}
#[cfg(windows)]
fn sintetizar(t: &str) -> Option<Vec<u8>> {
    use windows::{core::HSTRING, Media::SpeechSynthesis::SpeechSynthesizer, Storage::Streams::DataReader};
    let f = || -> windows::core::Result<Vec<u8>> {
        let s = SpeechSynthesizer::new()?;
        for v in SpeechSynthesizer::AllVoices()? {
            if v.Language()?.to_string().starts_with("es") {
                s.SetVoice(&v)?;
                break;
            }
        }
        let f = s.SynthesizeTextToStreamAsync(&HSTRING::from(t))?.join()?;
        let n = f.Size()? as u32;
        let l = DataReader::CreateDataReader(&f.GetInputStreamAt(0)?)?;
        l.LoadAsync(n)?.join()?;
        let mut b = vec![0; n as usize];
        l.ReadBytes(&mut b)?;
        Ok(b)
    };
    f().ok()
}
#[cfg(not(windows))]
fn sintetizar(_: &str) -> Option<Vec<u8>> {
    None
}
/// WAV de 16 bits a mono de 48 kHz.
fn de_wav(b: &[u8]) -> Option<Vec<f32>> {
    let (mut i, mut canales, mut hz) = (12, 1usize, 16_000f32);
    while let Some(c) = b.get(i..i + 8) {
        let n = u32::from_le_bytes([c[4], c[5], c[6], c[7]]) as usize;
        let d = &b[i + 8..(i + 8).saturating_add(n).min(b.len())];
        if &c[..4] == b"fmt " && d.len() >= 16 {
            canales = d[2].max(1) as usize;
            hz = u32::from_le_bytes([d[4], d[5], d[6], d[7]]) as f32;
            if d[14] != 16 {
                return None;
            }
        }
        if &c[..4] == b"data" {
            let x: Vec<f32> = d.chunks_exact(2 * canales).map(|p| i16::from_le_bytes([p[0], p[1]]) as f32 / 32768.0).collect();
            let paso = hz / 48_000.0;
            return Some((0..(x.len() as f32 / paso) as usize).map(|k| {
                let p = k as f32 * paso;
                let (a, z) = (x[(p as usize).min(x.len() - 1)], x[(p as usize + 1).min(x.len() - 1)]);
                a + (z - a) * p.fract()
            }).collect());
        }
        i += 8 + n + n % 2;
    }
    None
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn habla() {
        assert!(super::de_wav(b"RIFF").is_none());
        #[cfg(windows)]
        {
            let x = super::de_wav(&super::sintetizar("Hola, esto es una prueba.").unwrap()).unwrap();
            assert!(x.len() > 24_000 && x.iter().any(|v| v.abs() > 0.05), "{}", x.len());
        }
    }
}
