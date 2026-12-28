//! El sonido del navegador: un solo contexto, que duerme cuando nadie lo usa, y los altavoces.
use super::util::*;
use std::cell::{Cell, RefCell};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{AnalyserNode, AudioContext, AudioContextOptions, AudioContextState, AudioNode, GainNode, HtmlAudioElement, MediaStream};

thread_local! {
    static CONTEXTO: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
    static USOS: Cell<u32> = const { Cell::new(0) };
    static OREJAS: RefCell<Vec<Oreja>> = const { RefCell::new(vec![]) };
    static SALIDA: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Todo va a 48 kHz, lo que esperan `limpia` y Opus; Firefox no deja mezclar frecuencias y ahí se queda la del sistema.
fn crear() -> Res<AudioContext> {
    let c = AudioContext::new()?;
    if c.sample_rate() == 48_000.0 {
        return Ok(c);
    }
    let o = AudioContextOptions::new();
    o.set_sample_rate(48_000.0);
    let Ok(otro) = AudioContext::new_with_context_options(&o) else { return Ok(c) };
    let vale = c.create_media_stream_destination().and_then(|d| otro.create_media_stream_source(&d.stream())).is_ok();
    let (queda, sobra) = if vale { (otro, c) } else { (c, otro) };
    suelta(sobra.close());
    Ok(queda)
}
pub fn contexto() -> Res<AudioContext> {
    if let Some(c) = CONTEXTO.with_borrow(Clone::clone) {
        return Ok(c);
    }
    let c = crear()?;
    CONTEXTO.with_borrow_mut(|x| *x = Some(c.clone()));
    salida(&SALIDA.with_borrow(Clone::clone));
    Ok(c)
}
/// Altavoz por el que suena todo desde ahora.
pub fn salida(id: &str) {
    SALIDA.with_borrow_mut(|s| id.clone_into(s));
    for o in CONTEXTO.with_borrow(Clone::clone).map(JsValue::from).into_iter().chain(audios().map(JsValue::from)) {
        if texto(&o, "sinkId") != id {
            suelta(llamar(&o, "setSinkId", &[&id.into()]));
        }
    }
}
fn audios() -> impl Iterator<Item = HtmlAudioElement> {
    let l = ventana().document().and_then(|d| d.query_selector_all("audio[data-voz]").ok());
    (0..l.as_ref().map_or(0, |l| l.length())).filter_map(move |i| l.as_ref()?.get(i)?.dyn_into().ok())
}

/// Mientras exista, el contexto suena.
pub struct Uso(());
impl Uso {
    pub fn new() -> Self {
        USOS.set(USOS.get() + 1);
        seguir();
        Self(())
    }
}
impl Drop for Uso {
    fn drop(&mut self) {
        USOS.set(USOS.get() - 1);
        lanzar(async {
            espera(3000.0).await;
            if USOS.get() == 0 {
                CONTEXTO.with_borrow(|c| c.iter().for_each(|c| suelta(c.suspend())));
            }
        });
    }
}
fn seguir() {
    if let Some(c) = contexto().ok().filter(|c| USOS.get() > 0 && c.state() != AudioContextState::Running) {
        suelta(c.resume());
    }
}
/// Si suena, o si empieza a sonar enseguida: antes del primer toque el navegador no deja.
pub async fn suena() -> Res<AudioContext> {
    let c = contexto()?;
    if c.state() != AudioContextState::Running {
        let r = c.resume();
        tokio::select! { r = hecho(r) => drop(r?), _ = espera(700.0) => {} }
    }
    if c.state() == AudioContextState::Running { Ok(c) } else { Err("el navegador aún no deja sonar".into()) }
}
/// El iPhone solo deja sonar a lo que empieza con un toque: cada toque despierta lo que esté parado.
pub fn preparar() {
    if OREJAS.with_borrow(|o| !o.is_empty()) {
        return;
    }
    let toque = || {
        if CONTEXTO.with_borrow(Option::is_none) {
            drop(Uso::new());
        }
        if USOS.get() > 0 {
            seguir();
            audios().filter(|a| a.paused()).for_each(|a| suelta(a.play()));
        }
    };
    let w = ventana();
    let mut l: Vec<_> = ["pointerdown", "touchend", "click", "keydown"].into_iter().map(|e| oir(&w, e, move |_| toque())).collect();
    if let Some(d) = w.document() {
        l.push(oir(&d, "visibilitychange", |_| seguir()));
    }
    OREJAS.with_borrow_mut(|o| *o = l);
}

pub fn pico(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |a, b| a.max(b.abs()))
}
/// Lo último que ha sonado, unas 17 centésimas.
pub struct Medidor {
    fuente: AudioNode,
    a: AnalyserNode,
    _uso: Uso,
}
impl Medidor {
    pub fn new(fuente: AudioNode) -> Res<Self> {
        let a = contexto()?.create_analyser()?;
        a.set_fft_size(8192);
        fuente.connect_with_audio_node(&a)?;
        Ok(Self { fuente, a, _uso: Uso::new() })
    }
    pub fn onda(&self) -> Vec<f32> {
        let mut x = vec![0.0; 8192];
        self.a.get_float_time_domain_data(&mut x);
        x
    }
}
impl Drop for Medidor {
    fn drop(&mut self) {
        let _ = self.fuente.disconnect_with_audio_node(&self.a);
    }
}
pub fn fuente(m: &MediaStream) -> Res<AudioNode> {
    Ok(contexto()?.create_media_stream_source(m)?.into())
}
fn audio(m: &MediaStream, mudo: bool) -> Res<HtmlAudioElement> {
    let d = ventana().document().ok_or("sin documento")?;
    let a: HtmlAudioElement = d.create_element("audio")?.unchecked_into();
    a.set_attribute("data-voz", "")?;
    a.set_attribute("playsinline", "")?;
    a.set_hidden(true);
    a.set_muted(mudo);
    a.set_autoplay(true);
    a.set_src_object(Some(m));
    if let Some(r) = d.document_element() {
        r.append_child(&a)?;
    }
    suelta(a.play());
    Ok(a)
}
fn quitar(a: &HtmlAudioElement) {
    a.set_src_object(None);
    a.remove();
}

/// Lo que se oye de una persona o de su pantalla.
pub struct Altavoz {
    flujo: MediaStream,
    a: HtmlAudioElement,
    pub medidor: Option<Medidor>,
    sube: RefCell<Option<Sube>>,
    pub pantalla: Cell<bool>,
}
/// Por encima del 100 % se amplifica, con un limitador para que no chirríe.
struct Sube {
    fuente: AudioNode,
    ganancia: GainNode,
    limite: AudioNode,
    /// Chrome no da sonido a WebAudio si el flujo no se reproduce también tal cual.
    crudo: HtmlAudioElement,
    _uso: Uso,
}
impl Drop for Sube {
    fn drop(&mut self) {
        for n in [&self.fuente, &self.ganancia, &self.limite] {
            let _ = n.disconnect();
        }
        quitar(&self.crudo);
    }
}
impl Sube {
    fn new(m: &MediaStream) -> Res<(Self, MediaStream)> {
        let c = contexto()?;
        let (fuente, ganancia, k, d) = (fuente(m)?, c.create_gain()?, c.create_dynamics_compressor()?, c.create_media_stream_destination()?);
        for (p, v) in [(k.threshold(), -3.0), (k.knee(), 3.0), (k.ratio(), 20.0), (k.attack(), 0.002), (k.release(), 0.1)] {
            p.set_value(v);
        }
        fuente.connect_with_audio_node(&ganancia)?.connect_with_audio_node(&k)?.connect_with_audio_node(&d)?;
        Ok((Self { fuente, ganancia, limite: k.into(), crudo: audio(m, true)?, _uso: Uso::new() }, d.stream()))
    }
}
impl Altavoz {
    pub fn new(m: MediaStream) -> Res<Self> {
        let a = audio(&m, false)?;
        SALIDA.with_borrow(|s| if !s.is_empty() { suelta(llamar(&a, "setSinkId", &[&s.into()])) });
        Ok(Self { medidor: fuente(&m).and_then(Medidor::new).map_err(|e| aviso("medidor", &e)).ok(), flujo: m, a, sube: RefCell::default(), pantalla: Cell::new(false) })
    }
    pub fn volumen(&self, v: f32, sordo: bool) {
        self.a.set_muted(sordo);
        if self.sube.borrow().is_none() {
            self.a.set_volume(v.min(1.0).into());
            // En el iPhone el volumen de un audio no se puede cambiar.
            if (self.a.volume() as f32 - v).abs() < 0.01 {
                return;
            }
            match Sube::new(&self.flujo) {
                Ok((s, m)) => {
                    self.a.set_src_object(Some(&m));
                    self.a.set_volume(1.0);
                    suelta(self.a.play());
                    *self.sube.borrow_mut() = Some(s);
                }
                Err(e) => return aviso("volumen", &e),
            }
        }
        if let Some(s) = &*self.sube.borrow() {
            s.ganancia.gain().set_value(v);
        }
    }
}
impl Drop for Altavoz {
    fn drop(&mut self) {
        quitar(&self.a);
    }
}
