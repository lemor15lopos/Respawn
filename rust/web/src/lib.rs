#![cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;
#[wasm_bindgen(start)]
pub fn empezar() {
    respawn::web::empezar();
}
#[cfg(feature = "prueba")]
#[wasm_bindgen]
pub fn orden(l: &str, f: Option<web_sys::File>) -> String {
    respawn::web::orden(l, f)
}
