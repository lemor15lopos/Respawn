//! La conexión con cada persona. Negociación «perfecta» con los mismos mensajes que el programa y la web 18:
//! empieza quien tiene la sesión mayor; si los dos ofrecen a la vez, cede quien la tiene menor.
use super::{
    audio::Altavoz,
    util::*,
    video::{poner_medio, preferir, quitar_medio},
    Dentro,
};
use crate::{
    sdp::{nombrar, partes},
    Aviso,
};
use js_sys::{Array, Map, Object};
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};
use tokio::sync::{
    mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender},
    Notify,
};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{MediaStream, MediaStreamTrack, RtcConfiguration, RtcPeerConnection, RtcPeerConnectionState as Union, RtcRtpTransceiver, RtcRtpTransceiverDirection as Sentido, RtcSignalingState as Trato};

#[derive(Clone)]
pub enum Orden {
    Senal(Value),
    /// Ha cambiado lo que se manda.
    Pistas,
    /// Ha cambiado la calidad o la gente entre la que se reparte.
    Afinar,
}
enum Suceso {
    Negociar,
    Camino(Value),
    Union,
}

/// Lo que se ve desde fuera de cada conexión.
pub struct Vista {
    ses: String,
    unido: Cell<bool>,
    pub red: Cell<Option<(u32, f32)>>,
    /// Identificador de la conexión de la otra persona: si cambia, ha empezado de cero.
    pub sesion: RefCell<Option<String>>,
    /// Lo que llega por cada parte (`mid`).
    pub altavoces: RefCell<HashMap<String, Altavoz>>,
    videos: RefCell<HashMap<String, String>>,
}
impl Vista {
    fn vaciar(&self) {
        self.red.take();
        self.altavoces.take();
        self.videos.take().values().for_each(|f| quitar_medio(f, &self.ses));
    }
}
pub struct Par {
    ordenes: UnboundedSender<Orden>,
    pub v: Rc<Vista>,
    fin: Rc<Notify>,
}
impl Drop for Par {
    fn drop(&mut self) {
        self.fin.notify_one();
        self.v.vaciar();
    }
}
impl Par {
    pub fn new(d: &Rc<Dentro>, ses: &str) -> Self {
        let (ordenes, rx) = unbounded_channel();
        let v = Rc::new(Vista { ses: ses.into(), unido: Cell::default(), red: Cell::default(), sesion: RefCell::default(), altavoces: RefCell::default(), videos: RefCell::default() });
        let fin = Rc::new(Notify::new());
        let (d, v2, f2) = (d.clone(), v.clone(), fin.clone());
        lanzar(async move {
            // Una promesa de una conexión cerrada puede no cumplirse nunca: por eso se corta desde aquí.
            tokio::select! { biased; _ = f2.notified() => {}, _ = vivir(d, v2, rx) => {} }
        });
        Self { ordenes, v, fin }
    }
    pub fn mandar(&self, o: Orden) {
        let _ = self.ordenes.send(o);
    }
}

async fn vivir(d: Rc<Dentro>, v: Rc<Vista>, mut ordenes: UnboundedReceiver<Orden>) {
    d.preparado().await;
    loop {
        match Conexion::new(&d, &v) {
            Ok((c, s)) => c.intentar(s, &mut ordenes).await,
            Err(e) => {
                aviso("conexión", &e);
                espera(5000.0).await;
            }
        }
        v.vaciar();
        v.sesion.take();
        d.pintar();
    }
}

struct Conexion {
    d: Rc<Dentro>,
    v: Rc<Vista>,
    pc: RtcPeerConnection,
    _orejas: Vec<Oreja>,
    educado: bool,
    /// Si ya se ha recibido alguna descripción.
    descrito: bool,
    /// Por donde se manda cada cosa de `Dentro::pistas`.
    mias: [Option<RtcRtpTransceiver>; 4],
    puesto: [String; 4],
    /// Caminos propios por contar, juntos para no saturar, y cuándo toca.
    caminos: (Vec<Value>, f64),
    ajenos: Vec<Value>,
    intento: f64,
    veces: u32,
    medido: (f64, f64, f64),
}
impl Drop for Conexion {
    fn drop(&mut self) {
        self.pc.close();
        if self.v.unido.replace(false) {
            self.d.avisar(Aviso::Estado { ses: self.v.ses.clone(), unido: false });
        }
    }
}
fn ice() -> JsValue {
    let mut l = vec![json!({"urls": ["stun:stun.l.google.com:19302", "stun:stun.cloudflare.com:3478"]})];
    RELEVO.with_borrow(|r| l.extend(r.iter().filter(|s| s["username"].is_string()).cloned()));
    js(json!(l))
}
thread_local!(static RELEVO: RefCell<Vec<Value>> = const { RefCell::new(vec![]) });
/// Los servidores intermedios, con el formato `iceServers`.
pub fn relevo(v: &Value) {
    RELEVO.set(v.as_array().cloned().unwrap_or_default());
}
impl Conexion {
    fn new(d: &Rc<Dentro>, v: &Rc<Vista>) -> Res<(Self, UnboundedReceiver<Suceso>)> {
        let c = RtcConfiguration::new();
        c.set_ice_servers(&ice());
        if cfg!(feature = "prueba") && ver(&ventana(), "SOLO_RELEVO").is_truthy() {
            poner(&c, "iceTransportPolicy", "relay");
        }
        let pc = RtcPeerConnection::new_with_configuration(&c)?;
        let (tx, sucesos) = unbounded_channel();
        let (n, u) = (tx.clone(), tx.clone());
        let _orejas = vec![
            oir(&pc, "negotiationneeded", move |_| drop(n.send(Suceso::Negociar))),
            oir(&pc, "connectionstatechange", move |_| drop(u.send(Suceso::Union))),
            oir(&pc, "icecandidate", move |e| {
                let c = ver(&e, "candidate");
                if c.is_object() {
                    let _ = tx.send(Suceso::Camino(de_js(&c)));
                }
            }),
        ];
        let educado = d.yo < v.ses;
        Ok((Self { d: d.clone(), v: v.clone(), pc, _orejas, educado, descrito: false, mias: [const { None }; 4], puesto: Default::default(), caminos: (vec![], 0.0), ajenos: vec![], intento: ahora(), veces: 0, medido: Default::default() }, sucesos))
    }
    /// Acaba si hay que empezar otra vez de cero.
    async fn intentar(mut self, mut sucesos: UnboundedReceiver<Suceso>, ordenes: &mut UnboundedReceiver<Orden>) {
        if !self.educado {
            self.ajustar().await;
        }
        let mut mirado = ahora();
        loop {
            let plazo = if self.caminos.0.is_empty() { mirado + 1000.0 } else { self.caminos.1.min(mirado + 1000.0) } - ahora();
            tokio::select! {
                o = ordenes.recv() => match o {
                    Some(Orden::Senal(s)) => self.senal(s).await,
                    Some(Orden::Pistas) if self.descrito || !self.educado => self.ajustar().await,
                    Some(_) => self.afinar().await,
                    None => return std::future::pending().await,
                },
                Some(s) = sucesos.recv() => match s {
                    Suceso::Negociar => self.negociar().await,
                    Suceso::Union => self.union(),
                    Suceso::Camino(c) => {
                        if self.caminos.0.is_empty() {
                            self.caminos.1 = ahora() + 120.0;
                        }
                        self.caminos.0.push(c);
                    }
                },
                _ = espera(plazo.max(0.0)) => {}
            }
            if !self.caminos.0.is_empty() && ahora() >= self.caminos.1 {
                let l = std::mem::take(&mut self.caminos.0);
                self.avisar(json!({"cand": l}));
            }
            if ahora() - mirado >= 1000.0 {
                mirado = ahora();
                if !self.vigilar().await {
                    return;
                }
            }
        }
    }
    fn avisar(&self, datos: Value) {
        self.d.avisar(Aviso::Senal { para: self.v.ses.clone(), datos });
    }
    fn union(&mut self) {
        let e = self.pc.connection_state();
        let unido = e == Union::Connected;
        if self.v.unido.replace(unido) != unido {
            self.d.avisar(Aviso::Estado { ses: self.v.ses.clone(), unido });
        }
        if e == Union::Failed && !self.educado {
            self.reiniciar();
        }
    }
    fn reiniciar(&self) {
        if let Err(e) = llamar(&self.pc, "restartIce", &[]) {
            aviso("reinicio", &e);
        }
    }
    /// Las señales pueden perderse: si en unos segundos no hay conexión o respuesta, se vuelve a intentar.
    async fn vigilar(&mut self) -> bool {
        let sin_respuesta = self.pc.signaling_state() == Trato::HaveLocalOffer;
        if self.v.unido.get() {
            self.veces = 0;
            self.medir().await;
            self.afinar().await;
            if !sin_respuesta {
                self.intento = ahora();
            }
        }
        if ahora() - self.intento < 6000.0 || self.educado && !sin_respuesta {
            return true;
        }
        self.intento = ahora();
        if sin_respuesta {
            self.mandar();
        } else {
            self.veces += 1;
            if self.veces > 3 {
                return false;
            }
            self.reiniciar();
        }
        true
    }

    async fn negociar(&mut self) {
        if self.pc.signaling_state() == Trato::Stable && (self.descrito || !self.educado) {
            self.describir().await;
        }
    }
    async fn describir(&mut self) {
        match hecho(llamar(&self.pc, "setLocalDescription", &[])).await {
            Ok(_) => {
                self.intento = ahora();
                self.mandar();
            }
            Err(e) => aviso("negociación", &e),
        }
    }
    /// La descripción propia, con los nombres que esperan los demás.
    fn mandar(&self) {
        let Some(d) = self.pc.local_description() else { return };
        let n: Vec<_> = self.mias.iter().enumerate().filter_map(|(i, t)| Some((t.as_ref()?.mid()?, self.d.nombre(i)))).collect();
        let sdp = nombrar(&d.sdp(), |m| n.iter().find(|n| n.0 == m).map(|n| n.1.clone()));
        self.avisar(json!({"desc": {"type": texto(&d, "type"), "sdp": sdp}}));
    }
    async fn senal(&mut self, mut s: Value) {
        if let Some(tipo) = s["desc"]["type"].as_str() {
            let (trato, oferta) = (self.pc.signaling_state(), tipo == "offer");
            // Los dos han ofrecido a la vez, o la respuesta ha llegado repetida.
            if if oferta { trato != Trato::Stable && !self.educado } else { trato != Trato::HaveLocalOffer } {
                return;
            }
            if let Err(e) = hecho(llamar(&self.pc, "setRemoteDescription", &[&js(s["desc"].take())])).await {
                return aviso("señal", &e);
            }
            self.descrito = true;
            if oferta {
                self.ajustar().await;
                self.describir().await;
            }
            self.repasar();
            self.afinar().await;
        }
        if let Value::Array(l) = s["cand"].take() {
            self.ajenos.extend(l.into_iter().take(50));
        }
        if self.descrito {
            for c in std::mem::take(&mut self.ajenos) {
                if let Err(e) = hecho(llamar(&self.pc, "addIceCandidate", &[&js(c)])).await {
                    aviso("camino", &e);
                }
            }
        }
    }

    fn remoto(&self) -> String {
        self.pc.remote_description().map(|d| d.sdp()).unwrap_or_default()
    }
    fn vias(&self) -> Vec<RtcRtpTransceiver> {
        self.pc.get_transceivers().iter().map(JsCast::unchecked_into).collect()
    }
    /// Deja lo que se manda como tiene que estar; si hay que volver a negociar, lo dice el navegador.
    async fn ajustar(&mut self) {
        let (quiere, sdp) = (self.d.pistas(), self.remoto());
        let remoto = partes(&sdp);
        if self.mias[0].is_none() {
            // Quien contesta habla por el primer sonido que le ofrecen.
            let m = remoto.iter().find(|p| p.audio).map(|p| p.mid);
            self.mias[0] = self.vias().into_iter().find(|t| m.is_some() && t.mid().as_deref() == m);
        }
        for (i, p) in quiere.iter().enumerate() {
            let t = self.mias[i].take().filter(|t| !matches!(texto(t, "currentDirection").as_str(), "stopped") && !t.stopped());
            self.mias[i] = match t {
                Some(t) => {
                    // La web 18 manda su cámara por donde le llega la nuestra: hay que dejarle.
                    let manda = t.mid().is_some_and(|m| remoto.iter().any(|p| p.mid == m && p.envia));
                    let s = match (i == 0 || p.is_some(), i == 0 || manda) {
                        (true, true) => Sentido::Sendrecv,
                        (true, false) => Sentido::Sendonly,
                        (false, true) => Sentido::Recvonly,
                        (false, false) => Sentido::Inactive,
                    };
                    if t.direction() != s {
                        t.set_direction(s);
                    }
                    Some(t)
                }
                None if i == 0 || p.is_some() => self.nueva(i, p.as_ref()).map_err(|e| aviso("pista", &e)).ok(),
                None => None,
            };
        }
        for (t, p) in self.mias.iter().zip(&quiere) {
            let Some(s) = t.as_ref().map(RtcRtpTransceiver::sender) else { continue };
            let p: JsValue = p.clone().map_or(JsValue::NULL, Into::into);
            if !Object::is(&ver(&s, "track"), &p) {
                if let Err(e) = hecho(llamar(&s, "replaceTrack", &[&p])).await {
                    aviso("pista", &e);
                }
            }
        }
        self.afinar().await;
    }
    fn nueva(&self, i: usize, p: Option<&MediaStreamTrack>) -> Res<RtcRtpTransceiver> {
        let que: JsValue = p.map_or("audio".into(), |p| JsValue::from(p));
        let t = llamar(&self.pc, "addTransceiver", &[&que, &js(json!({"direction": if i == 0 { "sendrecv" } else { "sendonly" }}))])?;
        if i == 2 {
            preferir(&t);
        }
        Ok(t.unchecked_into())
    }
    /// Con mucha gente se reparte la subida: cada persona recibe su propia copia.
    async fn afinar(&mut self) {
        let ((c, pedida), n) = (self.d.calidad.get(), self.d.gente().max(3) as f64);
        for i in 1..4 {
            let Some(s) = self.mias[i].as_ref().map(RtcRtpTransceiver::sender) else { continue };
            let Some(p) = s.track() else { continue };
            let e = match i {
                1 => json!({"maxBitrate": (6e6 / n) as u32}),
                2 => {
                    let alto = ver(&p.get_settings(), "height").as_f64().unwrap_or(0.0);
                    json!({"maxBitrate": (c.bits as f64 * pedida.max(3) as f64 / n) as u32, "maxFramerate": c.fps, "scaleResolutionDownBy": (alto / c.alto as f64).max(1.0), "priority": "high"})
                }
                _ => json!({"maxBitrate": 128_000}),
            };
            let marca = format!("{}{e}{}", p.id(), c.fluida);
            let d = s.get_parameters();
            let uno = ver(&ver(&d, "encodings"), "0");
            if marca == self.puesto[i] || !uno.is_object() {
                continue;
            }
            Object::<JsValue>::assign(uno.unchecked_ref(), js(e).unchecked_ref());
            if i == 2 {
                poner(&d, "degradationPreference", if c.fluida { "maintain-framerate" } else { "maintain-resolution" });
            }
            self.puesto[i] = marca;
            if let Err(e) = hecho(llamar(&s, "setParameters", &[&d])).await {
                aviso("calidad", &e);
            }
        }
    }

    /// Compara lo que llega con lo que se está oyendo y viendo.
    fn repasar(&self) {
        if self.pc.signaling_state() != Trato::Stable {
            return;
        }
        let sdp = self.remoto();
        let remoto = partes(&sdp);
        let llega: Vec<_> = self
            .vias()
            .into_iter()
            .filter(|t| matches!(t.current_direction(), Some(Sentido::Sendrecv | Sentido::Recvonly)))
            .filter_map(|t| {
                let m = t.mid()?;
                Some((remoto.iter().find(|p| p.mid == m && p.envia)?, t.receiver().track()))
            })
            .collect();
        let mut altavoces = self.v.altavoces.borrow_mut();
        altavoces.retain(|m, _| llega.iter().any(|(p, _)| p.mid == m));
        for (p, pista) in llega.iter().filter(|(p, _)| p.audio) {
            if !altavoces.contains_key(p.mid) {
                match MediaStream::new_with_tracks(&Array::of1(pista)).and_then(Altavoz::new) {
                    Ok(a) => drop(altavoces.insert(p.mid.into(), a)),
                    Err(e) => aviso("altavoz", &e),
                }
            }
            if let Some(a) = altavoces.get(p.mid) {
                a.pantalla.set(p.flujo.starts_with("pan-") || llega.iter().any(|(q, _)| !q.audio && q.flujo == p.flujo));
            }
        }
        drop(altavoces);
        let propio = format!("-{}", self.d.yo);
        let ya: HashMap<String, String> = llega.iter().filter(|(p, _)| !p.audio && !p.flujo.is_empty() && !p.flujo.ends_with(&propio)).map(|(p, _)| (p.mid.into(), p.flujo.into())).collect();
        let antes = self.v.videos.replace(ya.clone());
        if antes != ya {
            antes.iter().filter(|(m, f)| ya.get(*m) != Some(f)).for_each(|(_, f)| quitar_medio(f, &self.v.ses));
            for (p, pista) in &llega {
                if ya.contains_key(p.mid) && antes.get(p.mid).map(String::as_str) != Some(p.flujo) {
                    poner_medio(p.flujo, &self.v.ses, pista);
                }
            }
            self.d.pintar();
        }
        self.d.volumen(&self.v.ses);
    }
    /// Ida y vuelta en milisegundos y parte de lo que se pierde por el camino.
    async fn medir(&mut self) {
        let ya = ahora();
        if ya - self.medido.0 < 1900.0 {
            return;
        }
        let Ok(l) = hecho(llamar(&self.pc, "getStats", &[])).await else { return };
        let (mut ida, mut perdidos, mut llegados) = ((-1.0, None), 0.0, 0.0);
        l.unchecked_into::<Map>().for_each(&mut |s, _| {
            let n = |k: &str| ver(&s, k).as_f64();
            match texto(&s, "type").as_str() {
                "candidate-pair" if texto(&s, "state") == "succeeded" && n("currentRoundTripTime").is_some() => {
                    let visto = n("lastPacketReceivedTimestamp").unwrap_or(0.0);
                    if visto >= ida.0 {
                        ida = (visto, n("currentRoundTripTime"));
                    }
                }
                "remote-inbound-rtp" if ida.1.is_none() => ida.1 = n("roundTripTime"),
                "inbound-rtp" => {
                    perdidos += n("packetsLost").unwrap_or(0.0);
                    llegados += n("packetsReceived").unwrap_or(0.0);
                }
                _ => {}
            }
        });
        let (p, t) = ((perdidos - self.medido.1).max(0.0), (llegados - self.medido.2).max(0.0));
        self.medido = (ya, perdidos, llegados);
        if let Some(s) = ida.1 {
            self.v.red.set(Some(((s * 1000.0) as u32, if p + t > 0.0 { (p / (p + t)) as f32 } else { 0.0 })));
        }
    }
}
