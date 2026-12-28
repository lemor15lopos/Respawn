//! Atajos para hablar con el navegador.
use js_sys::{Array, Function, Promise, Reflect, JSON};
use serde_json::Value;
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{EventTarget, Window};

pub use wasm_bindgen_futures::spawn_local as lanzar;
pub type Res<T = JsValue> = Result<T, JsValue>;

pub fn ventana() -> Window {
    web_sys::window().expect("sin ventana")
}
pub fn ahora() -> f64 {
    ventana().performance().map_or(0.0, |p| p.now())
}
pub fn ver(o: &JsValue, k: &str) -> JsValue {
    Reflect::get(o, &k.into()).unwrap_or(JsValue::UNDEFINED)
}
pub fn texto(o: &JsValue, k: &str) -> String {
    ver(o, k).as_string().unwrap_or_default()
}
pub fn poner(o: &JsValue, k: &str, v: impl Into<JsValue>) {
    let _ = Reflect::set(o, &k.into(), &v.into());
}
pub fn js(v: Value) -> JsValue {
    JSON::parse(&v.to_string()).unwrap_or(JsValue::NULL)
}
pub fn de_js(v: &JsValue) -> Value {
    JSON::stringify(v).ok().and_then(|t| serde_json::from_str(&String::from(t)).ok()).unwrap_or_default()
}
/// Llama a lo que puede faltar o fallar sin que se rompa todo lo demás.
pub fn llamar(o: &JsValue, que: &str, con: &[&JsValue]) -> Res {
    ver(o, que).dyn_into::<Function>()?.apply(o, &con.iter().copied().collect::<Array>())
}
pub async fn hecho(p: Res<impl Into<JsValue>>) -> Res {
    JsFuture::from(Promise::resolve(&p?.into())).await
}
/// Lo que da igual si falla.
pub fn suelta(p: Res<impl Into<JsValue> + 'static>) {
    lanzar(async { drop(hecho(p).await) });
}
pub fn aviso(que: &str, e: &JsValue) {
    let e = e.dyn_ref::<js_sys::Error>().map_or_else(|| format!("{e:?}"), |e| String::from(e.to_string()));
    web_sys::console::info_1(&format!("{que}: {e}").into());
}
pub async fn espera(ms: f64) {
    struct Reloj(i32, #[allow(dead_code)] Closure<dyn FnMut()>);
    impl Drop for Reloj {
        fn drop(&mut self) {
            ventana().clear_timeout_with_handle(self.0);
        }
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    let f = Closure::once(move || {
        let _ = tx.send(());
    });
    let n = ventana().set_timeout_with_callback_and_timeout_and_arguments_0(f.as_ref().unchecked_ref(), ms as i32).unwrap_or(0);
    let _r = Reloj(n, f);
    let _ = rx.await;
}

/// Escucha un suceso hasta que se suelta.
pub struct Oreja(EventTarget, &'static str, Closure<dyn FnMut(JsValue)>);
pub fn oir(o: &EventTarget, que: &'static str, f: impl FnMut(JsValue) + 'static) -> Oreja {
    let f = Closure::new(f);
    let _ = o.add_event_listener_with_callback_and_bool(que, f.as_ref().unchecked_ref(), true);
    Oreja(o.clone(), que, f)
}
impl Drop for Oreja {
    fn drop(&mut self) {
        let _ = self.0.remove_event_listener_with_callback_and_bool(self.1, self.2.as_ref().unchecked_ref(), true);
    }
}
