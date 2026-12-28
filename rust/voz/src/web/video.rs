//! Cámara, pantalla y los flujos de vídeo que se están viendo.
use super::{aparatos::ajustes, util::*};
use crate::{Calidad, Que};
use js_sys::Array;
use serde_json::json;
use std::{cell::RefCell, collections::HashMap};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlVideoElement, MediaStream, MediaStreamTrack};

thread_local!(static MEDIOS: RefCell<HashMap<String, (String, MediaStream)>> = RefCell::default());

/// Lo que hay que poner en el `<video>` de ese flujo.
pub fn medio(flujo: &str) -> Option<MediaStream> {
    MEDIOS.with_borrow(|m| m.get(flujo).map(|m| Clone::clone(&m.1)))
}
/// `de` es la sesión de quien lo manda: nadie puede ocupar el flujo de otro.
pub fn poner_medio(flujo: &str, de: &str, pista: &MediaStreamTrack) {
    if let Ok(m) = MediaStream::new_with_tracks(&Array::of1(pista)) {
        MEDIOS.with_borrow_mut(|l| {
            if l.get(flujo).is_none_or(|x| x.0 == de) {
                l.insert(flujo.into(), (de.into(), m));
            }
        });
    }
}
pub fn quitar_medio(flujo: &str, de: &str) {
    MEDIOS.with_borrow_mut(|l| {
        if l.get(flujo).is_some_and(|x| x.0 == de) {
            l.remove(flujo);
        }
    });
}

/// Lo que sale de la cámara o de la pantalla mientras está encendida.
pub struct Toma {
    pub video: MediaStreamTrack,
    pub sonido: Option<MediaStreamTrack>,
    _fin: Oreja,
}
impl Drop for Toma {
    fn drop(&mut self) {
        self.video.stop();
        self.sonido.iter().for_each(MediaStreamTrack::stop);
    }
}
impl Toma {
    pub fn new(m: &MediaStream, al_acabar: impl Fn() + 'static) -> Option<Self> {
        let video: MediaStreamTrack = m.get_video_tracks().get(0).dyn_into().ok()?;
        let _fin = oir(&video, "ended", move |_| al_acabar());
        let sonido = m.get_audio_tracks().get(0).dyn_into::<MediaStreamTrack>().ok();
        sonido.iter().for_each(|s| poner(s, "contentHint", "music"));
        Some(Self { video, sonido, _fin })
    }
}
/// Pide permiso. Se llama sin esperar a nada: la pantalla solo se puede pedir justo después de un toque.
pub fn pedir(q: Que, c: Calidad, sonido: bool) -> Res {
    let medidas = |w: u32, h: u32, f: u32| json!({"width": {"ideal": w}, "height": {"ideal": h}, "frameRate": {"ideal": f}});
    let (que, con) = if q == Que::Cam {
        let mut v = medidas(1280, 720, 30);
        let id = ajustes().camara;
        if !id.is_empty() {
            v["deviceId"] = json!({"ideal": id});
        }
        ("getUserMedia", json!({"video": v}))
    } else {
        // Sin lo que suena en esta página, para que nadie se oiga a sí mismo.
        let s = if sonido { json!({"echoCancellation": false, "noiseSuppression": false, "autoGainControl": false, "restrictOwnAudio": true}) } else { json!(false) };
        ("getDisplayMedia", json!({"video": medidas(c.ancho, c.alto, c.fps), "audio": s, "systemAudio": if sonido { "include" } else { "exclude" }}))
    };
    llamar(&ver(&ventana().navigator(), "mediaDevices"), que, &[&js(con)])
}

/// Un cuadro de la pantalla, la ventana o la pestaña que se elija.
pub async fn captura() -> Option<(u32, u32, Vec<u8>)> {
    let m: MediaStream = hecho(llamar(&ver(&ventana().navigator(), "mediaDevices"), "getDisplayMedia", &[&js(json!({"video": true}))])).await.ok()?.unchecked_into();
    let _t = Toma::new(&m, || ())?;
    cuadro(&m).await.map_err(|e| aviso("captura", &e)).ok()
}
async fn cuadro(m: &MediaStream) -> Res<(u32, u32, Vec<u8>)> {
    let d = ventana().document().ok_or("sin documento")?;
    let v: HtmlVideoElement = d.create_element("video")?.unchecked_into();
    v.set_attribute("playsinline", "")?;
    v.set_muted(true);
    v.set_src_object(Some(m));
    hecho(v.play()).await?;
    // Da tiempo a que se vaya la ventana de elegir.
    espera(300.0).await;
    let (w, h) = (v.video_width(), v.video_height());
    let c: HtmlCanvasElement = d.create_element("canvas")?.unchecked_into();
    c.set_width(w);
    c.set_height(h);
    let x: CanvasRenderingContext2d = c.get_context("2d")?.ok_or("sin lienzo")?.unchecked_into();
    x.draw_image_with_html_video_element(&v, 0.0, 0.0)?;
    v.set_src_object(None);
    Ok((w, h, x.get_image_data(0.0, 0.0, w.into(), h.into())?.data().0))
}

/// H.264 High es el que mantiene 2K a 60 usando la tarjeta gráfica; el resto queda como alternativa.
fn puesto(c: &JsValue) -> u8 {
    let (tipo, con) = (texto(c, "mimeType").to_uppercase(), texto(c, "sdpFmtpLine"));
    match () {
        _ if tipo.contains("H264") => if con.contains("profile-level-id=64") { 0 } else { 2 },
        _ if tipo.contains("VP9") && con.contains("profile-id=0") => 1,
        _ => 3,
    }
}
pub fn preferir(t: &JsValue) {
    let poner = |quien: &str| -> Res {
        let mut l: Vec<JsValue> = Array::from(&ver(&llamar(&ver(&js_sys::global(), quien), "getCapabilities", &[&"video".into()])?, "codecs")).to_vec();
        l.sort_by_key(puesto);
        llamar(t, "setCodecPreferences", &[&l.into_iter().collect::<Array>()])
    };
    if let Err(e) = poner("RTCRtpSender").or_else(|_| poner("RTCRtpReceiver")) {
        aviso("códec", &e);
    }
}
