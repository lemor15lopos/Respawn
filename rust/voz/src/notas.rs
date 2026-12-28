//! Notas de voz: grabar en Ogg Opus y leer Ogg y WebM (las que graba la web).
pub use crate::ogg::leer;
use crate::{
    audio::{escuchar, Limpieza, HZ, PASO},
    ogg::{codificar, MAXIMO},
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc, Arc,
    },
    thread::JoinHandle,
    time::Duration,
};

pub struct Grabadora {
    fin: Arc<AtomicBool>,
    hilo: JoinHandle<Option<Vec<f32>>>,
}
impl Grabadora {
    pub fn empezar() -> Self {
        let fin = Arc::new(AtomicBool::new(false));
        let f = fin.clone();
        let hilo = std::thread::spawn(move || {
            let (tx, rx) = mpsc::channel();
            let _micro = escuchar(tx)?;
            let mut x: Vec<f32> = vec![];
            while !f.load(Relaxed) && x.len() < MAXIMO {
                if let Ok(t) = rx.recv_timeout(Duration::from_millis(100)) {
                    x.extend(t);
                }
            }
            Some(x)
        });
        Self { fin, hilo }
    }
    /// `None` si no hay micrófono o no se grabó nada.
    pub fn terminar(self) -> Option<Vec<u8>> {
        self.fin.store(true, Relaxed);
        let mut x = self.hilo.join().ok()??;
        if x.len() < HZ as usize / 4 {
            return None;
        }
        if !cfg!(feature = "prueba") {
            let mut l = Limpieza::default();
            x.chunks_exact_mut(PASO).for_each(|t| l.pasar(t));
        }
        codificar(&x)
    }
}
