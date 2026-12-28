//! Lo que en el programa hace Windows y aquí hace el navegador.
use crate::disco;
use nucleo::reloj::lanzar;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{HtmlInputElement, Notification, NotificationOptions, NotificationPermission, ServiceWorkerRegistration};

pub const AL_ARRANCAR: &str = "Avisos del navegador";
pub const COMO_CERRAR: &str = "Te avisa de los mensajes y las llamadas aunque estés en otra pestaña. Con la página cerrada solo avisa la app.";
const VIEJA: &str = "sb-tzvqmxccesebwvxcjvbd-auth-token";

pub fn carpeta() -> PathBuf {
    "respawn".into()
}
pub fn cifrar(b: &[u8]) -> Option<Vec<u8>> {
    Some(b.to_vec())
}
pub fn descifrar(b: &[u8]) -> Option<Vec<u8>> {
    Some(b.to_vec())
}
/// Lo guardado aquí o, si aún no hay nada, lo que dejó la versión anterior de la web.
pub fn recordado(p: &Path) -> Option<Vec<u8>> {
    disco::leer(p).or_else(|| {
        let dato = |k: &str| disco::dato(k).and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
        let v = match p.file_name()?.to_str()? {
            "sesion" => {
                let t = disco::dato(VIEJA)?;
                disco::olvidar(VIEJA);
                disco::escribir(p, t.as_bytes());
                return Some(t.into_bytes());
            }
            "aspecto.tema" => {
                let mut t = dato("tema");
                t.as_object_mut()?.insert("fondoApp".into(), dato("fondo"));
                if t["fondoApp"].is_null() {
                    t["fondoApp"] = json!({});
                }
                t
            }
            f => {
                let uid = f.strip_suffix(".json").filter(|u| u.len() == 36)?;
                let (visto, sin) = (dato(&format!("visto:{uid}")), dato(&format!("sinleer:{uid}")));
                visto.as_i64()?;
                let mapa = |v: &Value| v.as_object().map(|o| o.iter().filter_map(|(k, n)| Some((k.clone(), n.as_u64().or(n["n"].as_u64())?))).collect::<std::collections::HashMap<_, _>>()).unwrap_or_default();
                let texto = |k: &str| dato(k).as_str().unwrap_or("").to_string();
                json!({"visto": visto, "sin_leer": mapa(&sin), "ultimo": dato(&format!("ultimo:{uid}")).as_str().unwrap_or(""), "silenciados": dato("silenciados").as_array().cloned().unwrap_or_default(), "plegadas": dato("plegadas").as_array().cloned().unwrap_or_default(),
                    "micro": texto("micro"), "altavoz": texto("altavoz"), "limpieza": texto("limpieza"), "calidad": texto("calidad")})
            }
        };
        serde_json::to_vec(&v).ok()
    })
}
pub fn abrir_web(u: &str) {
    let _ = web_sys::window().map(|w| w.open_with_url_and_target_and_features(u, "_blank", "noopener,noreferrer"));
}
pub fn activa() -> bool {
    let d = super::zonas::documento();
    !d.hidden() && d.has_focus().unwrap_or(true)
}
fn avisa() -> bool {
    Notification::permission() == NotificationPermission::Granted
}
pub fn arranca_solo() -> bool {
    avisa() && disco::dato("respawn/avisos").as_deref() != Some("0")
}
pub fn arrancar_solo(si: bool) {
    disco::escribir("respawn/avisos", if si { b"1" } else { b"0" });
    if si && !avisa() {
        let _ = Notification::request_permission();
    }
}
async fn obrero() -> Option<ServiceWorkerRegistration> {
    let s = js_sys::Reflect::get(&web_sys::window()?.navigator(), &"serviceWorker".into()).ok().filter(|s| !s.is_undefined())?;
    JsFuture::from(s.unchecked_into::<web_sys::ServiceWorkerContainer>().ready().ok()?).await.ok()?.dyn_into().ok()
}
pub fn notificar(titulo: &str, texto: &str, canal: &str, llama: bool, _: impl Fn(&str) + Send + 'static) {
    if !arranca_solo() {
        return;
    }
    let (titulo, o) = (titulo.to_string(), NotificationOptions::new());
    o.set_body(texto);
    o.set_icon("icono192.png");
    o.set_tag(canal);
    o.set_require_interaction(llama);
    let poner = |k: &str, v: Value| drop(js_sys::Reflect::set(&o, &k.into(), &js_sys::JSON::parse(&v.to_string()).unwrap_or(JsValue::NULL)));
    poner("data", json!({"canal": canal}));
    poner("renotify", json!(true));
    if llama {
        poner("actions", json!([{"action": "contestar", "title": "Contestar"}, {"action": "rechazar", "title": "Rechazar"}]));
    }
    lanzar(async move {
        if let Some(r) = obrero().await {
            if let Ok(p) = r.show_notification_with_options(&titulo, &o) {
                let _ = JsFuture::from(p).await;
            }
        }
    });
}
pub fn quitar_aviso(canal: &str, _: bool) {
    let canal = canal.to_string();
    lanzar(async move {
        let Some(r) = obrero().await else { return };
        let Ok(l) = r.get_notifications() else { return };
        for n in js_sys::Array::from(&JsFuture::from(l).await.unwrap_or(JsValue::NULL)).iter().filter_map(|n| n.dyn_into::<Notification>().ok()) {
            if n.tag().as_deref() == Some(&canal) {
                n.close();
            }
        }
    });
}
pub fn decir(t: &str) {
    voz::lectura::decir(t);
}
pub fn dentro(_: bool) {}
pub fn en_llamada(_: bool) {}
pub fn micro() -> bool {
    true
}
pub async fn pedir_archivos(_: &'static str, tipos: &'static [&'static str], varios: bool) -> Vec<PathBuf> {
    let Some(i) = super::zonas::documento().create_element("input").ok().and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) else { return vec![] };
    i.set_type("file");
    i.set_multiple(varios);
    i.set_accept(&if tipos.contains(&"png") { "image/*".into() } else { tipos.iter().map(|t| format!(".{t}")).collect::<Vec<_>>().join(",") });
    let p = js_sys::Promise::new(&mut |bien, _| {
        i.set_onchange(Some(&bien));
        let _ = i.add_event_listener_with_callback("cancel", &bien);
    });
    i.click();
    let _ = JsFuture::from(p).await;
    i.files().map(|l| elegidos(&l)).unwrap_or_default()
}
pub fn elegidos(l: &web_sys::FileList) -> Vec<PathBuf> {
    (0..l.length()).filter_map(|n| l.get(n)).map(disco::poner).collect()
}
