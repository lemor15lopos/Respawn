//! El micrófono: lo que llega, cómo se limpia y lo que se manda de él.
use super::{
    aparatos::{ajustes, firma},
    audio::{contexto, fuente, suena, Medidor, Uso},
    util::*,
};
use js_sys::Uint8Array;
use serde_json::json;
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{AudioNode, AudioWorkletNode, AudioWorkletNodeOptions, Blob, BlobPropertyBag, MediaStream, MediaStreamTrack, MediaStreamTrackState, Response, Url};

thread_local! {
    static ABIERTO: RefCell<Weak<Micro>> = const { RefCell::new(Weak::new()) };
    static LIMPIA: RefCell<Option<Uint8Array>> = const { RefCell::new(None) };
    static OBRERO: Cell<bool> = const { Cell::new(false) };
    /// Aquí no se puede filtrar: queda lo que haga el propio navegador.
    static ROTO: Cell<bool> = const { Cell::new(false) };
}
fn modo() -> u32 {
    let m = ajustes().modo;
    if m == 2 && ROTO.get() { 1 } else { m }
}

/// El micrófono abierto, que comparten la llamada y las notas de voz.
pub struct Micro {
    pub flujo: MediaStream,
    pub pista: MediaStreamTrack,
    con: (String, u32),
    pub firma: String,
}
impl Drop for Micro {
    fn drop(&mut self) {
        self.pista.stop();
    }
}
impl Micro {
    pub async fn abrir() -> Res<Rc<Self>> {
        let con = (ajustes().micro, modo());
        let ya = ABIERTO.with_borrow(Weak::upgrade).filter(|m| m.con == con && m.pista.ready_state() == MediaStreamTrackState::Live);
        if let Some(m) = ya {
            return Ok(m);
        }
        // En los modos 0 y 2 el navegador solo quita el eco.
        let mut a = json!({"echoCancellation": true, "noiseSuppression": con.1 == 1, "autoGainControl": con.1 == 1});
        if !con.0.is_empty() {
            a["deviceId"] = json!({"ideal": con.0});
        }
        let flujo: MediaStream = hecho(llamar(&ver(&ventana().navigator(), "mediaDevices"), "getUserMedia", &[&js(json!({"audio": a}))])).await?.unchecked_into();
        let pista = flujo.get_audio_tracks().get(0).unchecked_into();
        let firma = firma(&con.0).await;
        let m = Rc::new(Self { flujo, pista, con, firma });
        ABIERTO.with_borrow_mut(|x| *x = Rc::downgrade(&m));
        Ok(m)
    }
}

/// Lo que en el programa hace otro hilo: pasa el sonido por `limpia` o, sin ajuste, lo entrega según llega.
pub struct Obrero {
    n: AudioWorkletNode,
    fuente: AudioNode,
}
impl Drop for Obrero {
    fn drop(&mut self) {
        let _ = (self.n.port().and_then(|p| p.post_message(&JsValue::NULL)), self.fuente.disconnect_with_audio_node(&self.n), self.n.disconnect());
    }
}
impl std::ops::Deref for Obrero {
    type Target = AudioWorkletNode;
    fn deref(&self) -> &AudioWorkletNode {
        &self.n
    }
}
impl Obrero {
    pub async fn new(fuente: AudioNode, ajuste: Option<(u32, f32)>) -> Res<Self> {
        let limpia = if ajuste.is_some() { limpia().await?.into() } else { JsValue::UNDEFINED };
        let c = suena().await?;
        if !OBRERO.get() {
            let o = BlobPropertyBag::new();
            o.set_type("text/javascript");
            let u = Url::create_object_url_with_blob(&Blob::new_with_str_sequence_and_options(&js(json!([include_str!("obrero.js")])), &o)?)?;
            let r = hecho(c.audio_worklet()?.add_module(&u)).await;
            Url::revoke_object_url(&u)?;
            r?;
            OBRERO.set(true);
        }
        let o = AudioWorkletNodeOptions::new();
        o.set_output_channel_count(&js(json!([1])));
        o.set_channel_count(1);
        poner(&o, "channelCountMode", "explicit");
        let p = js(json!({"ajuste": ajuste.map(|a| [a.0 as f32, a.1])}));
        poner(&p, "limpia", limpia);
        o.set_processor_options(Some(p.unchecked_ref()));
        let n = AudioWorkletNode::new_with_options(&c, "respawn", &o)?;
        fuente.connect_with_audio_node(&n)?;
        Ok(Self { n, fuente })
    }
    pub fn ajustar(&self, modo: u32, umbral: f32) {
        let _ = self.n.port().and_then(|p| p.post_message(&js(json!([modo, umbral]))));
    }
}
/// `limpia.wasm` se baja la primera vez que hace falta. El número cambia con cada versión.
async fn limpia() -> Res<Uint8Array> {
    if let Some(b) = LIMPIA.with_borrow(Clone::clone) {
        return Ok(b);
    }
    let r: Response = hecho(Ok(ventana().fetch_with_str("limpia.wasm?2"))).await?.unchecked_into();
    let b = Uint8Array::new(&hecho(r.array_buffer()).await?);
    // Una página de error no se puede compilar dentro del obrero: se mira antes.
    if !r.ok() || b.length() < 4 || b.subarray(0, 4).to_vec() != *b"\0asm" {
        return Err("falta limpia.wasm".into());
    }
    LIMPIA.with_borrow_mut(|x| *x = Some(b.clone()));
    Ok(b)
}
fn romper(e: &JsValue) {
    aviso("aislamiento de voz", e);
    ROTO.set(true);
    LIMPIA.take();
}
/// Al cambiar algo o entrar en otra llamada se vuelve a probar.
pub fn arreglar() {
    ROTO.set(false);
}

/// Lo que se manda en la llamada.
pub struct Voz {
    pub pista: MediaStreamTrack,
    pub micro: Rc<Micro>,
    pub medidor: Option<Medidor>,
    pub obrero: Option<Obrero>,
    _orejas: Vec<Oreja>,
    _uso: Uso,
}
impl Drop for Voz {
    fn drop(&mut self) {
        self.pista.stop();
    }
}
impl Voz {
    /// `otra_vez`: el aparato se ha ido y hay que abrir el que haya.
    pub async fn abrir(otra_vez: Rc<dyn Fn()>) -> Res<Self> {
        let _uso = Uso::new();
        loop {
            let (m, umbral) = (modo(), ajustes().umbral);
            let baja = async {
                if m == 2 {
                    let _ = limpia().await.map_err(|e| romper(&e));
                }
            };
            let micro = tokio::join!(Micro::abrir(), baja).0?;
            if modo() != m {
                continue;
            }
            let f = otra_vez.clone();
            let mut _orejas = vec![oir(&micro.pista, "ended", move |_| f())];
            let entra = fuente(&micro.flujo);
            if (m == 2 || umbral > 0.0) && !ROTO.get() {
                match Self::filtrar(entra.clone(), m, umbral).await {
                    Ok((obrero, pista)) => {
                        // Chrome lo llama «error».
                        for que in ["processorerror", "error"] {
                            let f = otra_vez.clone();
                            _orejas.push(oir(&obrero, que, move |e| {
                                romper(&e);
                                f();
                            }));
                        }
                        let medidor = Medidor::new(obrero.n.clone().into()).ok();
                        return Ok(Self { pista, micro, medidor, obrero: Some(obrero), _orejas, _uso });
                    }
                    Err(e) => romper(&e),
                }
                if modo() != m {
                    continue;
                }
            }
            return Ok(Self { pista: micro.pista.clone(), medidor: entra.and_then(Medidor::new).ok(), micro, obrero: None, _orejas, _uso });
        }
    }
    async fn filtrar(entra: Res<AudioNode>, modo: u32, umbral: f32) -> Res<(Obrero, MediaStreamTrack)> {
        let o = Obrero::new(entra?, Some((modo, umbral))).await?;
        let d = contexto()?.create_media_stream_destination()?;
        d.set_channel_count(1);
        o.connect_with_audio_node(&d)?;
        Ok((o, d.stream().get_audio_tracks().get(0).unchecked_into()))
    }
}
