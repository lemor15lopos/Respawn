//! La web: la misma lógica que el programa, pintada con HTML.
pub mod archivos;
pub mod lienzo;
mod local;
mod recorte;
pub mod sistema;
mod sucesos;
mod vista;
mod zonas;

use crate::{estado::Accion, Bus, Datos};
use local::l;
use slint::{ComponentHandle, SharedString};
use tokio::sync::mpsc::unbounded_channel;
use wasm_bindgen::JsCast;
use web_sys::{HtmlElement, HtmlTextAreaElement};
use zonas::{como, documento, uno};

#[derive(Clone, Default)]
pub struct Ventana;
impl ComponentHandle for Ventana {
    fn show(&self) -> Result<(), ()> {
        web_sys::window().and_then(|w| w.focus().ok()).ok_or(())
    }
}
impl Ventana {
    pub fn invoke_al_frente(&self) {}
    pub fn invoke_copiar(&self, t: SharedString) {
        if let Some(w) = web_sys::window() {
            let _ = w.navigator().clipboard().write_text(&t);
        }
    }
    pub fn invoke_claro(&self, si: bool) {
        if let Some(b) = documento().body() {
            let _ = b.class_list().toggle_with_force("claro", si);
        }
    }
}
pub fn poner_borroso(n: u32) {
    l().borroso.set(n);
}
pub fn otros_videos() {
    l().medios.set(l().medios.get() + 1);
}
pub fn tactil() -> bool {
    web_sys::window().and_then(|w| w.match_media("(hover:none)").ok()?).is_some_and(|m| m.matches())
}
pub fn enfocar() {
    if let Some(c) = como::<HtmlTextAreaElement>("#texto").filter(|c| !c.disabled()) {
        let _ = c.focus();
    }
}
/// El cuadro crece con lo que se escribe.
pub fn crecer(c: &HtmlTextAreaElement) {
    let s = c.style();
    let _ = s.set_property("height", "auto");
    let _ = s.set_property("height", &format!("{}px", c.scroll_height()));
}
/// Los avisos van siempre por encima de la última ventana abierta.
pub fn al_frente() {
    vista::tras_tostada();
}

pub fn empezar() {
    std::panic::set_hook(Box::new(|p| web_sys::console::error_1(&p.to_string().into())));
    if let Some(b) = documento().body() {
        let _ = b.insert_adjacent_html("afterbegin", &vista::dibujos());
    }
    for (sel, i) in [("#adjuntar", "clip"), ("#captura", "pantalla"), ("#cara", "cara"), ("#mandar", "enviar")] {
        if let Some(e) = uno(sel) {
            e.set_inner_html(&vista::ico(i).0);
        }
    }
    if !vista::hay_pantalla() {
        if let Some(e) = uno("#captura") {
            e.remove();
        }
    }
    let (tx, rx) = unbounded_channel();
    let bus = Bus { ventana: Ventana.as_weak(), acciones: tx };
    crate::conectar(&Ventana, &bus);
    use vista::*;
    zonas::montar(&[
        ("", tema, quieto), ("", armazon, quieto), ("#login", entrada, tras_entrada), ("#rail", carril, quieto), ("#cab-lista", cartel, quieto), ("#filas", chats, quieto), ("#pie-lista", yo, quieto), ("#cabecera", cabecera, quieto),
        ("#llamada", llamada, videos), ("#vacio", vacio, quieto), ("#inicio", principio, quieto), ("#mensajes", mensajes, tras_mensajes), ("#cola", cola, colocar), ("#hueco-bajar", bajar, quieto), ("#antes", antes, colocar), ("#sugerencias", sugerencias, quieto),
        ("#emojis", emojis, || foco("#emojis")), ("", redactor, quieto), ("#escribiendo", escribiendo, quieto), ("#miembros", lado, || foco("#miembros")), ("#dlg-nav", dialogo_lados, quieto), ("#dlg-hoja", dialogo, tras_dialogo), ("#visor", visor, tras_visor),
        ("#entrante", entrante, tras_entrante), ("#carta", carta, tras_carta), ("#tostadas", tostada, tras_tostada),
    ]);
    #[cfg(feature = "prueba")]
    crate::prueba::empezar(bus.clone());
    sucesos::oir(&bus);
    zonas::repasar();
    if let Some(d) = web_sys::window().and_then(|w| w.location().href().ok()).filter(|d| d.contains("invitacion=")) {
        bus.enviar(Accion::Externo(d));
        let _ = web_sys::window().and_then(|w| w.history().ok()).map(|h| h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some("./")));
    }
    nucleo::reloj::lanzar(crate::bucle(bus, rx));
}
#[cfg(feature = "prueba")]
pub fn orden(l: &str, f: Option<web_sys::File>) -> String {
    crate::prueba::de_fuera(l, f)
}
#[cfg(feature = "prueba")]
pub fn mide_video(flujo: &str) -> (u32, u32) {
    como::<web_sys::HtmlVideoElement>(&format!("video[data-flujo='{flujo}']")).map_or((0, 0), |v| (v.video_width(), v.video_height()))
}
fn rueda(e: &web_sys::Element, sel: &str) -> Option<web_sys::Element> {
    e.closest(sel).ok().flatten()
}
fn a_html(e: web_sys::Element) -> HtmlElement {
    e.unchecked_into()
}
fn estrecho() -> bool {
    l().ancho.get() <= 700
}
fn abierto_algo() -> bool {
    Datos.get_dialogo() || !Datos.get_grande().is_empty()
}
