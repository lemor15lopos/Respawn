//! Página de pruebas de la voz en el navegador: `prueba.js` la abre varias veces y pasa las señales de una a otra.
#![cfg(target_arch = "wasm32")]
use js_sys::{Array, Float32Array, Function, Promise, Uint8Array};
use serde_json::json;
use std::rc::Rc;
use tokio::sync::mpsc::unbounded_channel;
use voz::{Aviso, Calidad, Llamada, Que};
use wasm_bindgen::{prelude::*, Clamped};
use wasm_bindgen_futures::{future_to_promise, spawn_local};
use web_sys::MediaStream;

fn que(q: &str) -> Que {
    if q == "cam" { Que::Cam } else { Que::Pan }
}
fn lista(l: Vec<(String, String)>) -> JsValue {
    l.into_iter().map(|(a, b)| JsValue::from(Array::of2(&a.into(), &b.into()))).collect::<Array>().into()
}

#[wasm_bindgen(start)]
fn empezar() {
    std::panic::set_hook(Box::new(|p| web_sys::console::error_1(&p.to_string().into())));
}

#[wasm_bindgen]
pub struct Prueba(Llamada);
#[wasm_bindgen]
impl Prueba {
    #[wasm_bindgen(constructor)]
    pub fn new(ses: String, avisar: Function, pintar: Function) -> Self {
        let (tx, mut rx) = unbounded_channel();
        spawn_local(async move {
            while let Some(a) = rx.recv().await {
                let t = match a {
                    Aviso::Senal { para, datos } => json!({"para": para, "datos": datos}),
                    Aviso::Estado { ses, unido } => json!({"ses": ses, "unido": unido}),
                };
                let _ = avisar.call1(&JsValue::NULL, &t.to_string().into());
            }
        });
        Self(Llamada::new(ses, tx, Rc::new(move || drop(pintar.call0(&JsValue::NULL)))))
    }
    pub fn flujo(&self, q: &str) -> String {
        self.0.flujo(que(q))
    }
    pub fn calidad(&self, ancho: u32, alto: u32, fps: u32, bits: u32, fluida: bool) {
        self.0.calidad(Calidad { ancho, alto, fps, bits, fluida });
    }
    pub fn encender(&self, q: &str) -> Promise {
        let f = self.0.encender(que(q));
        future_to_promise(async { Ok(f.await.into()) })
    }
    pub fn apagar(&self, q: &str) {
        self.0.apagar(que(q));
    }
    pub fn emite(&self, q: &str) -> bool {
        self.0.emite(que(q))
    }
    pub fn compartir(&self, sonido: bool) {
        self.0.compartir("", sonido);
    }
    pub fn par(&mut self, ses: &str) {
        self.0.par(ses);
    }
    pub fn recibir(&mut self, ses: &str, senal: &str) {
        self.0.recibir(ses, serde_json::from_str(senal).unwrap());
    }
    pub fn quitar(&mut self, ses: &str) {
        self.0.quitar(ses);
    }
    pub fn mudo(&self, v: bool) {
        self.0.mudo(v);
    }
    pub fn sordo(&self, v: bool) {
        self.0.sordo(v);
    }
    pub fn volumen(&self, ses: &str, v: f32) {
        self.0.volumen(ses, v);
    }
    pub fn volumen_pantalla(&self, ses: &str, v: f32) {
        self.0.volumen_pantalla(ses, v);
    }
    pub fn pantalla_suena(&self, ses: &str) -> bool {
        self.0.pantalla_suena(ses)
    }
    pub fn niveles(&self) -> String {
        json!(self.0.niveles()).to_string()
    }
    pub fn sin_micro(&self) -> bool {
        self.0.sin_micro()
    }
    pub fn habla_mudo(&self) -> bool {
        self.0.habla_mudo()
    }
    pub fn red(&self, ses: &str) -> Option<Vec<f32>> {
        self.0.red(ses).map(|r| vec![r.0 as f32, r.1])
    }
}

#[wasm_bindgen]
pub fn medio(flujo: &str) -> Option<MediaStream> {
    voz::medio(flujo)
}
#[wasm_bindgen]
pub fn elegir(micro: &str, altavoz: &str) {
    voz::elegir(micro, altavoz);
}
#[wasm_bindgen]
pub fn elegir_camara(id: &str) {
    voz::elegir_camara(id);
}
#[wasm_bindgen]
pub fn hablar(tecla: u32, umbral: f32) {
    voz::hablar(tecla, umbral);
}
#[wasm_bindgen]
pub fn limpiar(modo: u32) {
    voz::limpiar(modo);
}
#[wasm_bindgen]
pub fn pulsada(t: u32) -> bool {
    voz::pulsada(t)
}
#[wasm_bindgen]
pub fn nombre_tecla(t: u32) -> String {
    voz::nombre_tecla(t)
}
#[wasm_bindgen]
pub async fn aparatos() -> JsValue {
    let (m, a) = voz::aparatos().await;
    Array::of3(&lista(m), &lista(a), &lista(voz::camaras().await)).into()
}
#[wasm_bindgen]
pub fn captura() -> Promise {
    future_to_promise(async {
        let (w, h, b) = voz::captura().await.ok_or("nada")?;
        Ok(web_sys::ImageData::new_with_u8_clamped_array_and_sh(Clamped(&b), w, h)?.into())
    })
}
#[wasm_bindgen]
pub fn decir(t: &str) {
    voz::lectura::decir(t);
}

#[wasm_bindgen]
pub struct Graba(voz::notas::Grabadora);
#[wasm_bindgen]
impl Graba {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self(voz::notas::Grabadora::empezar())
    }
    pub fn terminar(self) -> Promise {
        let f = self.0.terminar();
        future_to_promise(async { Ok(f.await.map_or(JsValue::NULL, |b| Uint8Array::from(&b[..]).into())) })
    }
}
#[wasm_bindgen]
pub fn leer(b: &[u8]) -> Option<Float32Array> {
    voz::notas::leer(b).map(|x| Float32Array::from(&x[..]))
}
#[wasm_bindgen]
pub fn leer_todo(b: Vec<u8>) -> Promise {
    future_to_promise(async move { Ok(voz::notas::leer_todo(&b).await.map_or(JsValue::NULL, |x| Float32Array::from(&x[..]).into())) })
}

#[wasm_bindgen]
pub struct Sonidos(voz::sonidos::Sonidos);
#[wasm_bindgen]
impl Sonidos {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self(Default::default())
    }
    pub fn tocar(&self, n: &str, e: &str, v: f32) {
        self.0.tocar(n, e, v);
    }
    pub fn repetir(&self, n: &str, e: &str, v: f32) {
        self.0.repetir(n, e, v);
    }
    pub fn parar(&self) {
        self.0.parar();
    }
    pub fn nota(&self, x: Vec<f32>) {
        self.0.nota(x);
    }
    pub fn parar_nota(&self) {
        self.0.parar_nota();
    }
}
