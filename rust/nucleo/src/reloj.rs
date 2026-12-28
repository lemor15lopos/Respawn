//! El tiempo, las tareas y los identificadores, iguales en el programa y en el navegador.
use std::future::Future;

#[cfg(not(target_arch = "wasm32"))]
mod aqui {
    use super::Future;
    pub use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    pub use tokio::time::{interval, sleep, timeout, MissedTickBehavior};

    pub fn lanzar(f: impl Future<Output = ()> + Send + 'static) {
        tokio::spawn(f);
    }
    /// Lo que tarda se hace en otro hilo.
    pub async fn aparte<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, ()> {
        tokio::task::spawn_blocking(f).await.map_err(drop)
    }
    pub type Pulso = tokio::time::Interval;
    pub fn pulso(cada: Duration) -> Pulso {
        tokio::time::interval(cada)
    }
}
#[cfg(target_arch = "wasm32")]
mod aqui {
    use super::Future;
    pub use std::time::Duration;
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};
    pub use wasmtimer::{std::{Instant, SystemTime, UNIX_EPOCH}, tokio::{interval, sleep, timeout, MissedTickBehavior}};

    pub fn lanzar(f: impl Future<Output = ()> + 'static) {
        wasm_bindgen_futures::spawn_local(f);
    }
    pub async fn aparte<T: 'static>(f: impl FnOnce() -> T + 'static) -> Result<T, ()> {
        Ok(f())
    }
    /// Con la pestaña tapada el navegador frena los relojes: los de un «worker» no.
    pub struct Pulso {
        avisos: tokio::sync::mpsc::UnboundedReceiver<()>,
        obrero: Option<web_sys::Worker>,
        _oye: Closure<dyn FnMut(JsValue)>,
    }
    impl Pulso {
        pub async fn tick(&mut self) {
            if self.avisos.recv().await.is_none() {
                std::future::pending::<()>().await;
            }
        }
    }
    impl Drop for Pulso {
        fn drop(&mut self) {
            if let Some(o) = &self.obrero {
                o.terminate();
            }
        }
    }
    pub fn pulso(cada: Duration) -> Pulso {
        let (tx, avisos) = tokio::sync::mpsc::unbounded_channel();
        let oye = Closure::new(move |_| { let _ = tx.send(()); });
        let codigo = js_sys::Array::of1(&format!("postMessage(0);setInterval(()=>postMessage(0),{})", cada.as_millis()).into());
        let obrero = web_sys::Blob::new_with_str_sequence(&codigo).and_then(|b| web_sys::Url::create_object_url_with_blob(&b)).and_then(|u| {
            let o = web_sys::Worker::new(&u);
            let _ = web_sys::Url::revoke_object_url(&u);
            o
        }).ok();
        if let Some(o) = &obrero {
            o.set_onmessage(Some(oye.as_ref().unchecked_ref()));
        }
        Pulso { avisos, obrero, _oye: oye }
    }
}
pub use aqui::*;

#[cfg(not(target_arch = "wasm32"))]
pub fn nuevo_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
#[cfg(target_arch = "wasm32")]
pub fn nuevo_id() -> String {
    let mut b = [0u8; 16];
    if let Some(c) = web_sys::window().and_then(|w| w.crypto().ok()) {
        let _ = c.get_random_values_with_u8_array(&mut b);
    }
    (b[6], b[8]) = (b[6] & 0x0f | 0x40, b[8] & 0x3f | 0x80);
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}
