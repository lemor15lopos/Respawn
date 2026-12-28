//! Encuadrar una foto: se arrastra y se acerca.
use super::zonas::uno;
use crate::Datos;
use std::cell::Cell;
use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::{HtmlElement, HtmlImageElement, PointerEvent};

thread_local! {
    static AHORA: Cell<(f64, f64, f64)> = const { Cell::new((0.5, 0.5, 1.0)) };
    static DESDE: Cell<Option<(f64, f64, f64, f64)>> = const { Cell::new(None) };
    static LISTA: Closure<dyn FnMut()> = Closure::new(colocar);
}
/// Lo que mide la imagen a este aumento y lo que mide el marco.
fn medidas() -> Option<(HtmlImageElement, f64, f64, f64, f64)> {
    let m: HtmlElement = uno("[data-recorte]")?.unchecked_into();
    let i: HtmlImageElement = m.first_element_child()?.unchecked_into();
    let (w, h, iw, ih) = (m.client_width() as f64, m.client_height() as f64, i.natural_width() as f64, i.natural_height() as f64);
    if iw < 1.0 {
        LISTA.with(|f| i.set_onload(Some(f.as_ref().unchecked_ref())));
        return None;
    }
    let k = (w / iw).max(h / ih) * AHORA.get().2;
    Some((i, iw * k, ih * k, w, h))
}
pub fn colocar() {
    let Some(m) = uno("[data-recorte]") else { return };
    if !m.has_attribute("data-puesto") {
        let _ = m.set_attribute("data-puesto", "");
        AHORA.set((0.5, 0.5, 1.0));
    }
    mover(AHORA.get().0, AHORA.get().1);
}
fn mover(x: f64, y: f64) {
    let Some((i, iw, ih, w, h)) = medidas() else { return };
    let (a, b) = (w / iw / 2.0, h / ih / 2.0);
    let (x, y) = (x.max(a).min(1.0 - a), y.max(b).min(1.0 - b));
    AHORA.set((x, y, AHORA.get().2));
    for (k, v) in [("width", iw), ("height", ih), ("left", w / 2.0 - x * iw), ("top", h / 2.0 - y * ih)] {
        let _ = i.style().set_property(k, &format!("{v}px"));
    }
    for (k, v) in [("rx", x), ("ry", y), ("rz", AHORA.get().2)] {
        Datos.invoke_campo_suelto(k.into(), v.to_string().into());
    }
}
pub fn acercar(z: f64) {
    let (x, y, _) = AHORA.get();
    AHORA.set((x, y, z.clamp(1.0, 4.0)));
    mover(x, y);
}
pub fn rueda(delta: f64) {
    acercar(AHORA.get().2 + if delta < 0.0 { 0.1 } else { -0.1 });
    if let Some(b) = uno("[data-i=acercar]") {
        b.unchecked_into::<web_sys::HtmlInputElement>().set_value(&(AHORA.get().2 * 100.0).to_string());
    }
}
pub fn empezar(e: &PointerEvent) {
    let (x, y, _) = AHORA.get();
    DESDE.set(Some((e.client_x() as f64, e.client_y() as f64, x, y)));
}
pub fn seguir(e: &PointerEvent) -> bool {
    let (Some((x, y, cx, cy)), Some((_, iw, ih, ..))) = (DESDE.get(), medidas()) else { return false };
    mover(cx - (e.client_x() as f64 - x) / iw, cy - (e.client_y() as f64 - y) / ih);
    true
}
pub fn soltar() {
    DESDE.set(None);
}
