//! La voz en el navegador, con la misma interfaz que en el programa: aquí lo que tarda es asíncrono y el vídeo lo pinta un `<video>`.
mod aparatos;
mod audio;
pub mod lectura;
mod micro;
pub mod notas;
mod par;
pub mod sonidos;
mod util;
mod video;

use crate::{Aviso, Calidad, Que};
use aparatos::{ajustes, deja_hablar, firma, Ajustes};
pub use aparatos::{aparatos, camaras, elegir, elegir_camara, hablar, limpiar, nombre_tecla, pulsada};
use audio::pico;
use micro::Voz;
pub use par::relevo;
use par::{Orden, Par};
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    future::Future,
    rc::{Rc, Weak},
};
use tokio::sync::{mpsc::UnboundedSender, watch};
use util::*;
use video::Toma;
pub use video::{captura, medio};
use wasm_bindgen::JsCast;
use web_sys::MediaStreamTrack;

/// Se llama cuando aparece, cambia o desaparece un flujo de vídeo.
pub type Pintor = Rc<dyn Fn()>;
/// Una pantalla o una ventana que se puede compartir.
#[derive(Clone)]
pub struct Fuente {
    pub id: String,
    pub nombre: String,
    pub pantalla: bool,
    pub ancho: u32,
    pub alto: u32,
    pub rgba: Vec<u8>,
}
/// Vacío: en la web lo pregunta el navegador.
pub fn fuentes() -> Vec<Fuente> {
    vec![]
}

thread_local!(static VIVAS: RefCell<Vec<Weak<Dentro>>> = const { RefCell::new(vec![]) });
fn vivas() -> Vec<Rc<Dentro>> {
    VIVAS.with_borrow(|v| v.iter().filter_map(Weak::upgrade).collect())
}
/// Lo que se elige en los ajustes vale también en mitad de una llamada.
fn al_cambiar(antes: &Ajustes, ya: &Ajustes) {
    if antes.altavoz != ya.altavoz {
        audio::salida(&ya.altavoz);
    }
    if antes.modo != ya.modo || antes.umbral != ya.umbral {
        micro::arreglar();
    }
    for d in vivas() {
        let filtra = d.voz.borrow().as_ref().is_some_and(|v| v.obrero.is_some());
        if antes.micro != ya.micro || antes.modo != ya.modo || (ya.umbral > 0.0 && !filtra) {
            d.pide_micro();
        } else if antes.umbral != ya.umbral {
            d.voz.borrow().iter().filter_map(|v| v.obrero.as_ref()).for_each(|o| o.ajustar(ya.modo, ya.umbral));
        }
        if antes.camara != ya.camara && d.emite(Que::Cam) {
            let d2 = d.clone();
            lanzar(d2.otra_camara());
        }
        d.callar();
    }
}

pub(crate) struct Dentro {
    yo: String,
    avisos: UnboundedSender<Aviso>,
    pintor: Pintor,
    fin: Cell<bool>,
    pares: RefCell<HashMap<String, Par>>,
    voz: RefCell<Option<Voz>>,
    tomas: [RefCell<Option<Toma>>; 2],
    /// Con cuánta gente se pidió: el caudal que llega ya viene repartido.
    calidad: Cell<(Calidad, usize)>,
    con_sonido: Cell<bool>,
    /// Voz y pantalla de cada persona.
    volumenes: RefCell<HashMap<String, [f32; 2]>>,
    mudo: Cell<bool>,
    sordo: Cell<bool>,
    sin_micro: Cell<bool>,
    /// Si ya se sabe si hay micrófono.
    listo: watch::Sender<bool>,
    pide: Cell<bool>,
    abriendo: Cell<bool>,
    /// Última vez que se miró y cuánto se lleva hablando con el micrófono silenciado.
    fuerte: Cell<(f64, u32)>,
    _oreja: RefCell<Option<Oreja>>,
}
impl Dentro {
    fn emite(&self, q: Que) -> bool {
        self.tomas[q as usize].borrow().is_some()
    }
    fn flujo(&self, q: Que) -> String {
        format!("{}-{}", if q == Que::Cam { "cam" } else { "pan" }, self.yo)
    }
    fn pintar(&self) {
        if !self.fin.get() {
            let p = self.pintor.clone();
            lanzar(async move { p() });
        }
    }
    fn avisar(&self, a: Aviso) {
        let _ = self.avisos.send(a);
    }
    fn gente(&self) -> usize {
        self.pares.borrow().len()
    }
    fn a_todos(&self, o: Orden) {
        self.pares.borrow().values().for_each(|p| p.mandar(o.clone()));
    }

    /// Abre el micrófono elegido y cambia el que se manda; si se pide mientras se abre, se vuelve a abrir al acabar.
    fn pide_micro(self: &Rc<Self>) {
        self.pide.set(true);
        if self.abriendo.replace(true) {
            return;
        }
        let d = self.clone();
        lanzar(async move {
            while d.pide.replace(false) && !d.fin.get() {
                let w = Rc::downgrade(&d);
                let otra_vez = Rc::new(move || {
                    let w = w.clone();
                    lanzar(async move {
                        espera(700.0).await;
                        w.upgrade().iter().for_each(Self::pide_micro);
                    });
                });
                match Voz::abrir(otra_vez).await {
                    Ok(_) if d.fin.get() => return,
                    Ok(v) => {
                        d.sin_micro.set(false);
                        d.voz.replace(Some(v));
                    }
                    Err(e) => {
                        aviso("micrófono", &e);
                        let muerto = d.voz.borrow().as_ref().is_none_or(|v| v.micro.pista.ready_state() == web_sys::MediaStreamTrackState::Ended);
                        if muerto {
                            d.voz.take();
                            d.sin_micro.set(true);
                        }
                    }
                }
                d.callar();
                d.a_todos(Orden::Pistas);
            }
            d.abriendo.set(false);
            d.listo.send_replace(true);
        });
    }
    /// Espera a saber si hay micrófono: solo con permiso enseña el navegador las direcciones de la red de casa.
    async fn preparado(&self) {
        let mut l = self.listo.subscribe();
        tokio::select! { _ = l.wait_for(|x| *x) => {}, _ = espera(8000.0) => {} }
    }
    fn se_oye(&self) -> bool {
        !self.mudo.get() && deja_hablar()
    }
    fn callar(&self) {
        self.voz.borrow().iter().for_each(|v| v.pista.set_enabled(self.se_oye()));
    }
    /// Lo que hay que mandar: la voz, la cámara, la pantalla y su sonido.
    fn pistas(&self) -> [Option<MediaStreamTrack>; 4] {
        let video = |q: Que| self.tomas[q as usize].borrow().as_ref().map(|t| Clone::clone(&t.video));
        let sonido = self.tomas[1].borrow().as_ref().filter(|_| self.con_sonido.get()).and_then(|t| Clone::clone(&t.sonido));
        [self.voz.borrow().as_ref().map(|v| Clone::clone(&v.pista)), video(Que::Cam), video(Que::Pan), sonido]
    }
    /// Cómo se llama (flujo y pista) cada cosa de `pistas`, igual que en el programa.
    fn nombre(&self, i: usize) -> String {
        match i {
            0 => "respawn voz".into(),
            1 => format!("{0} {0}-v", self.flujo(Que::Cam)),
            2 => format!("{0} {0}-v", self.flujo(Que::Pan)),
            _ => format!("{0} {0}-a", self.flujo(Que::Pan)),
        }
    }
    fn volumen(&self, ses: &str) {
        if let Some(p) = self.pares.borrow().get(ses) {
            let v = self.volumenes.borrow().get(ses).copied().unwrap_or([1.0; 2]);
            p.v.altavoces.borrow().values().for_each(|a| a.volumen(v[a.pantalla.get() as usize], self.sordo.get()));
        }
    }

    /// Espera el permiso y empieza a mandar; cancelar al elegir la pantalla no es un fallo.
    async fn encender(self: Rc<Self>, q: Que, permiso: Res) -> bool {
        let m = match hecho(permiso).await {
            Ok(m) => m.unchecked_into::<web_sys::MediaStream>(),
            Err(e) => {
                aviso("vídeo", &e);
                return q == Que::Pan && texto(&e, "name") == "NotAllowedError";
            }
        };
        let w = Rc::downgrade(&self);
        let acaba = move || {
            let w = w.clone();
            lanzar(async move { w.upgrade().iter().for_each(|d| d.apagar(q)) });
        };
        let Some(t) = Toma::new(&m, acaba) else { return false };
        if self.fin.get() {
            return true;
        }
        if q == Que::Pan {
            pinta(&t.video, self.calidad.get().0);
        }
        video::poner_medio(&self.flujo(q), &self.yo, &t.video);
        self.tomas[q as usize].replace(Some(t));
        self.a_todos(Orden::Pistas);
        self.pintar();
        true
    }
    fn apagar(&self, q: Que) {
        if self.tomas[q as usize].take().is_some() {
            video::quitar_medio(&self.flujo(q), &self.yo);
            self.a_todos(Orden::Pistas);
            self.pintar();
        }
    }
    /// Los móviles no abren dos cámaras a la vez: si la nueva no se puede, se suelta la que había.
    async fn otra_camara(self: Rc<Self>) {
        let pedir = || video::pedir(Que::Cam, self.calidad.get().0, false);
        let m = match hecho(pedir()).await {
            Err(_) => {
                self.tomas[0].borrow().iter().for_each(|t| t.video.stop());
                hecho(pedir()).await
            }
            m => m,
        };
        if !self.emite(Que::Cam) {
            m.iter().for_each(|m| drop(Toma::new(m.unchecked_ref(), || ())));
        } else if !self.clone().encender(Que::Cam, m).await {
            self.apagar(Que::Cam);
        }
    }
}

/// Lo que más importa de la imagen: que se mueva bien o que se lea.
fn pinta(t: &MediaStreamTrack, c: Calidad) {
    poner(t, "contentHint", if c.fluida { "motion" } else { "detail" });
}

pub struct Llamada {
    pub ses: String,
    d: Rc<Dentro>,
}
impl Drop for Llamada {
    fn drop(&mut self) {
        self.d.fin.set(true);
        self.d.pares.take();
        self.d.voz.take();
        self.d._oreja.take();
        self.apagar(Que::Cam);
        self.apagar(Que::Pan);
        VIVAS.with_borrow_mut(|v| v.retain(|w| !std::ptr::eq(w.as_ptr(), &*self.d)));
    }
}
impl Llamada {
    pub fn new(ses: String, avisos: UnboundedSender<Aviso>, pintor: Pintor) -> Self {
        audio::preparar();
        micro::arreglar();
        let d = Rc::new(Dentro {
            yo: ses.clone(), avisos, pintor, fin: Cell::default(), pares: RefCell::default(), voz: RefCell::default(), tomas: Default::default(), calidad: Cell::new((Calidad::default(), 0)), con_sonido: Cell::new(true),
            volumenes: RefCell::default(), mudo: Cell::default(), sordo: Cell::default(), sin_micro: Cell::default(), listo: watch::channel(false).0, pide: Cell::default(), abriendo: Cell::default(), fuerte: Cell::default(), _oreja: RefCell::default(),
        });
        VIVAS.with_borrow_mut(|v| v.push(Rc::downgrade(&d)));
        let w = Rc::downgrade(&d);
        let enchufan = move |_| {
            let w = w.clone();
            lanzar(async move {
                espera(500.0).await;
                let f = firma(&ajustes().micro).await;
                w.upgrade().iter().filter(|d| d.sin_micro.get() || d.voz.borrow().as_ref().is_some_and(|v| v.micro.firma != f)).for_each(Dentro::pide_micro);
            });
        };
        if let Ok(m) = ver(&ventana().navigator(), "mediaDevices").dyn_into() {
            *d._oreja.borrow_mut() = Some(oir(&m, "devicechange", enchufan));
        }
        d.pide_micro();
        Self { ses, d }
    }
    pub fn flujo(&self, q: Que) -> String {
        self.d.flujo(q)
    }
    /// Vale también para la pantalla que ya se esté compartiendo.
    pub fn calidad(&self, c: Calidad) {
        self.d.calidad.set((c, self.d.gente()));
        self.d.tomas[1].borrow().iter().for_each(|t| pinta(&t.video, c));
        self.d.a_todos(Orden::Afinar);
    }
    /// Pide permiso en el acto (hay que llamarla justo después del toque del usuario) y enciende cuando se da.
    /// `false`: no se ha podido. Si quien elige la pantalla cancela, devuelve `true` y sigue apagada.
    pub fn encender(&self, q: Que) -> impl Future<Output = bool> + 'static {
        let d = self.d.clone();
        let p = (!d.emite(q)).then(|| video::pedir(q, d.calidad.get().0, d.con_sonido.get()));
        async move {
            match p {
                Some(p) => d.encender(q, p).await,
                None => true,
            }
        }
    }
    /// La pantalla la elige el navegador: aquí solo cuenta si va con sonido, también si ya se está compartiendo.
    pub fn compartir(&self, _: &str, sonido: bool) {
        let d = self.d.clone();
        d.con_sonido.set(sonido);
        let falta = sonido && d.tomas[1].borrow().as_ref().is_some_and(|t| t.sonido.is_none());
        if falta {
            let p = video::pedir(Que::Pan, d.calidad.get().0, true);
            lanzar(async move {
                d.encender(Que::Pan, p).await;
            });
        } else {
            d.a_todos(Orden::Pistas);
        }
    }
    pub fn apagar(&self, q: Que) {
        self.d.apagar(q);
    }
    pub fn emite(&self, q: Que) -> bool {
        self.d.emite(q)
    }
    /// El navegador ya adapta la imagen a su hueco.
    pub fn anchura(&self, _: u32) {}
    pub fn par(&mut self, ses: &str) {
        if !self.d.pares.borrow().contains_key(ses) {
            let p = Par::new(&self.d, ses);
            self.d.pares.borrow_mut().insert(ses.into(), p);
            self.d.a_todos(Orden::Afinar);
        }
    }
    pub fn recibir(&mut self, ses: &str, senal: Value) {
        if let Some(id) = senal["desc"]["sdp"].as_str().and_then(crate::sdp::sesion) {
            let otra = self.d.pares.borrow().get(ses).is_some_and(|p| p.v.sesion.borrow().as_ref().is_some_and(|v| v != id));
            if otra {
                self.quitar(ses);
                self.d.avisar(Aviso::Estado { ses: ses.into(), unido: false });
                // Quien ofrece empieza también de nuevo y no contesta a lo anterior.
                if self.ses.as_str() > ses {
                    return self.par(ses);
                }
            }
            self.par(ses);
            *self.d.pares.borrow()[ses].v.sesion.borrow_mut() = Some(id.into());
        }
        self.par(ses);
        self.d.pares.borrow()[ses].mandar(Orden::Senal(senal));
    }
    pub fn quitar(&mut self, ses: &str) {
        let p = self.d.pares.borrow_mut().remove(ses);
        if p.is_some() {
            drop(p);
            self.d.pintar();
            self.d.a_todos(Orden::Afinar);
        }
    }
    pub fn mudo(&self, v: bool) {
        self.d.mudo.set(v);
        self.d.callar();
        if !v && self.d.sin_micro.get() {
            self.d.pide_micro();
        }
    }
    pub fn sordo(&self, v: bool) {
        self.d.sordo.set(v);
        self.d.pares.borrow().keys().for_each(|s| self.d.volumen(s));
    }
    pub fn volumen(&self, ses: &str, v: f32) {
        self.poner_volumen(ses, 0, v);
    }
    /// Lo que suena en la pantalla que comparte esa persona, aparte de su voz.
    pub fn volumen_pantalla(&self, ses: &str, v: f32) {
        self.poner_volumen(ses, 1, v);
    }
    fn poner_volumen(&self, ses: &str, i: usize, v: f32) {
        self.d.volumenes.borrow_mut().entry(ses.into()).or_insert([1.0; 2])[i] = v.clamp(0.0, 4.0);
        self.d.volumen(ses);
    }
    /// Si la pantalla que comparte esa persona llega con sonido.
    pub fn pantalla_suena(&self, ses: &str) -> bool {
        self.d.pares.borrow().get(ses).is_some_and(|p| p.v.altavoces.borrow().values().any(|a| a.pantalla.get()))
    }
    /// Nivel propio (clave vacía) y de cada sesión.
    pub fn niveles(&self) -> HashMap<String, f32> {
        let mio = if self.d.se_oye() { self.d.voz.borrow().as_ref().and_then(|v| Some(pico(&v.medidor.as_ref()?.onda()))).unwrap_or(0.0) } else { 0.0 };
        let mut n = HashMap::from([(String::new(), mio)]);
        for (s, p) in &*self.d.pares.borrow() {
            let a = p.v.altavoces.borrow();
            if !a.is_empty() {
                n.insert(s.clone(), a.values().filter(|a| !a.pantalla.get()).filter_map(|a| a.medidor.as_ref()).fold(0.0, |n, m| n.max(pico(&m.onda()))));
            }
        }
        n
    }
    pub fn sin_micro(&self) -> bool {
        self.d.sin_micro.get()
    }
    /// Si se ha hablado con el micrófono silenciado desde la última vez.
    pub fn habla_mudo(&self) -> bool {
        let ((antes, mut fuerte), ya) = (self.d.fuerte.get(), ahora());
        if let Some(m) = self.d.voz.borrow().as_ref().and_then(|v| v.medidor.as_ref()).filter(|_| self.d.mudo.get()) {
            let x = m.onda();
            let nuevas = ((ya - antes) * 48.0).min(x.len() as f64) as usize;
            for t in x[x.len() - nuevas..].chunks_exact(480) {
                fuerte = if pico(t) > 0.08 { fuerte + 2 } else { fuerte.saturating_sub(1) };
            }
        } else {
            fuerte = 0;
        }
        let si = fuerte > 160;
        self.d.fuerte.set((ya, if si { 0 } else { fuerte }));
        si
    }
    pub fn red(&self, ses: &str) -> Option<(u32, f32)> {
        self.d.pares.borrow().get(ses)?.v.red.get()
    }
}
