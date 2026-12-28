//! Notas de voz: se graban en Ogg Opus, igual que en el programa, y se leen también las WebM y MP4 de antes.
use super::{
    audio::{contexto, fuente, Uso},
    micro::{Micro, Obrero},
    util::*,
    aparatos::ajustes,
};
pub use crate::ogg::leer;
use crate::{
    comun::{Cambio, HZ},
    ogg::Escritor,
};
use js_sys::{Float32Array, Uint8Array};
use std::{cell::RefCell, future::Future, rc::Rc};
use wasm_bindgen::JsCast;
use web_sys::{AudioBuffer, OfflineAudioContext};

struct Graba {
    escritor: Option<Escritor>,
    cambio: Cambio,
    entero: bool,
}
impl Graba {
    fn meter(&mut self, x: Vec<f32>) {
        let Some(e) = &mut self.escritor else { return };
        if self.entero {
            return e.meter(&x);
        }
        let mut y = Vec::with_capacity(x.len() * 2);
        x.into_iter().for_each(|s| self.cambio.pasar(s, |s| y.push(s)));
        e.meter(&y);
    }
}
pub struct Grabadora {
    graba: Rc<RefCell<Graba>>,
    /// Lo que tiene abierto el micrófono; se cierra al soltarla.
    abierto: Rc<RefCell<Option<Abierto>>>,
}
struct Abierto {
    _orejas: Oreja,
    _nodos: Vec<Obrero>,
    _micro: Rc<Micro>,
    _uso: Uso,
}
impl Drop for Grabadora {
    fn drop(&mut self) {
        self.graba.borrow_mut().escritor = None;
        self.abierto.take();
    }
}
impl Grabadora {
    pub fn empezar() -> Self {
        let hz = contexto().map_or(HZ, |c| c.sample_rate() as u32);
        let graba = Rc::new(RefCell::new(Graba { escritor: Escritor::new(), cambio: Cambio::new(hz, HZ), entero: hz == HZ }));
        let abierto = Rc::new(RefCell::new(None));
        let (g, a) = (graba.clone(), abierto.clone());
        lanzar(async move {
            match Self::abrir(g.clone()).await {
                Ok(x) if g.borrow().escritor.is_some() => *a.borrow_mut() = Some(x),
                Ok(_) => {}
                Err(e) => aviso("grabar", &e),
            }
        });
        Self { graba, abierto }
    }
    async fn abrir(g: Rc<RefCell<Graba>>) -> Res<Abierto> {
        let _uso = Uso::new();
        let micro = Micro::abrir().await?;
        let mut entra = fuente(&micro.flujo)?;
        let mut nodos = vec![];
        if ajustes().modo == 2 {
            match Obrero::new(entra.clone(), Some((2, 0.0))).await {
                Ok(o) => {
                    entra = Clone::clone(&*o).into();
                    nodos.push(o);
                }
                Err(e) => aviso("aislamiento de voz", &e),
            }
        }
        let o = Obrero::new(entra, None).await?;
        let p = o.port()?;
        let _orejas = oir(&p, "message", move |e| g.borrow_mut().meter(Float32Array::from(ver(&e, "data")).to_vec()));
        p.start();
        // Sin salida Chrome no lo hace funcionar; lo que da es silencio.
        o.connect_with_audio_node(&contexto()?.destination())?;
        nodos.push(o);
        Ok(Abierto { _orejas, _nodos: nodos, _micro: micro, _uso })
    }
    /// `None` si no hay micrófono o no se grabó nada.
    pub fn terminar(self) -> impl Future<Output = Option<Vec<u8>>> {
        let e = self.graba.borrow_mut().escritor.take();
        async { e?.acabar() }
    }
}

/// Cualquier nota: lo que no entienda el navegador se lee aquí.
pub async fn leer_todo(b: &[u8]) -> Option<Vec<f32>> {
    match descodificar(b).await {
        Ok(x) if !x.is_empty() => Some(x),
        _ => leer(b),
    }
}
async fn descodificar(b: &[u8]) -> Res<Vec<f32>> {
    let c = OfflineAudioContext::new_with_number_of_channels_and_length_and_sample_rate(1, 1, HZ as f32)?;
    let s: AudioBuffer = hecho(c.decode_audio_data(&Uint8Array::from(b).buffer())).await?.unchecked_into();
    let n = s.number_of_channels();
    let mut x = s.get_channel_data(0)?;
    for i in 1..n {
        x.iter_mut().zip(s.get_channel_data(i)?).for_each(|(a, b)| *a += b);
    }
    x.iter_mut().for_each(|a| *a /= n as f32);
    Ok(x)
}
