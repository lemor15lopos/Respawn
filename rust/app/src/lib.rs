#![allow(clippy::unit_arg)]

mod archivos;
mod caras;
mod datos;
mod estado;
mod llamadas;
#[cfg(feature = "prueba")]
mod prueba;
mod sistema;
mod temas;
#[cfg(target_os = "android")]
pub mod android;

use estado::{Accion, App, Valores};
use nucleo::{api::Api, vivo};
use slint::{ComponentHandle, Model};
use std::{cell::RefCell, sync::Arc, time::Duration};
use tokio::sync::{mpsc::{unbounded_channel, UnboundedSender}, Notify};

slint::include_modules!();

const CLAVE: &str = "sb_publishable_HwFJ-ZREaEnXYLYeJtrBPQ_IBkNMiUK";

thread_local!(static FORMULARIO: RefCell<Valores> = RefCell::default());

#[derive(Clone)]
pub struct Bus {
    pub ventana: slint::Weak<Ventana>,
    acciones: UnboundedSender<Accion>,
}
impl Bus {
    pub fn enviar(&self, a: Accion) {
        let _ = self.acciones.send(a);
    }
    pub fn mostrar(&self) {
        let _ = self.ventana.upgrade_in_event_loop(|v| {
            let _ = v.show();
            v.window().set_minimized(false);
            v.invoke_al_frente();
        });
    }
    pub fn copiar(&self, t: String) {
        if cfg!(feature = "prueba") {
            return;
        }
        let _ = self.ventana.upgrade_in_event_loop(move |v| v.invoke_copiar(t.into()));
    }
    pub fn empezar_formulario(&self, campos: &[Campo]) {
        FORMULARIO.with_borrow_mut(|f| {
            f.clear();
            for c in campos {
                let v = match c.tipo.as_str() {
                    "texto" | "area" | "color" | "barra" => c.valor.to_string(),
                    "casilla" => if c.marcado { "1" } else { "0" }.into(),
                    "lista" => c.indice.to_string(),
                    _ => continue,
                };
                f.insert(c.id.to_string(), v);
            }
        });
    }
}

fn anotar(v: &slint::Weak<Ventana>, i: i32, t: String) {
    if let Some(c) = v.upgrade().and_then(|v| v.global::<Datos>().get_campos().row_data(i as usize)) {
        FORMULARIO.with_borrow_mut(|f| f.insert(c.id.to_string(), t));
    }
}

fn motor(bus: Bus, mut acciones: tokio::sync::mpsc::UnboundedReceiver<Accion>, fin: Arc<Notify>) {
    let ruta = sistema::carpeta().join("sesion");
    let sesion = std::fs::read(&ruta).ok().and_then(|b| sistema::descifrar(&b)).and_then(|b| serde_json::from_slice(&b).ok());
    let api = Api::new(CLAVE, sesion, move |s| match s.and_then(|s| serde_json::to_vec(s).ok()).and_then(|b| sistema::cifrar(&b)) {
        Some(b) => drop(std::fs::write(&ruta, b)),
        None => drop(std::fs::remove_file(&ruta)),
    });
    let (Ok(api), Ok(rt)) = (api, tokio::runtime::Builder::new_current_thread().enable_all().build()) else { return };
    let api = Arc::new(api);
    let bucle = async {
        let (ordenes, ro) = unbounded_channel();
        let (ts, mut sucesos) = unbounded_channel();
        tokio::spawn(vivo::mantener(api.clone(), ro, ts));
        let (tv, mut voces) = unbounded_channel();
        let mut app = App::new(api, bus, ordenes, tv);
        let mut fino = tokio::time::interval(Duration::from_millis(150));
        fino.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        app.empezar().await;
        let mut reloj = tokio::time::interval(Duration::from_millis(500));
        reloj.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                a = acciones.recv() => match a { Some(a) => app.accion(a).await, None => return },
                Some(s) = sucesos.recv() => app.suceso(s).await,
                Some(a) = voces.recv() => app.voz(a),
                _ = fino.tick(), if app.llamada.is_some() || app.entrante.is_some() || app.sonando.is_some() => {
                    app.latido_nota();
                    if app.llamada.is_some() || app.entrante.is_some() {
                        app.latido_llamada().await;
                    }
                }
                _ = reloj.tick() => app.latido().await,
            }
        }
    };
    rt.block_on(async {
        tokio::select! {
            _ = fin.notified() => (),
            _ = bucle => (),
        }
    });
    rt.shutdown_background();
}

fn conectar(v: &Ventana, bus: &Bus) {
    temas::Aspecto::cargar().aplicar(&bus.ventana);
    let d = v.global::<Datos>();
    let b = bus.clone();
    d.on_entrar(move |c, k, u| b.enviar(Accion::Entrar(c.into(), k.into(), u.into())));
    let b = bus.clone();
    d.on_servidor(move |s| b.enviar(Accion::Servidor(s.into())));
    let b = bus.clone();
    d.on_fila(move |t, i| b.enviar(Accion::Fila(t.into(), i.into())));
    let b = bus.clone();
    d.on_enviar(move |t| b.enviar(Accion::Enviar(t.into())));
    let b = bus.clone();
    d.on_escribiendo_yo(move || b.enviar(Accion::Escribiendo));
    let b = bus.clone();
    d.on_saltar(move |i, p| b.enviar(Accion::Saltar(i.parse().unwrap_or(0), p)));
    d.on_tono(|t| temas::rgb(&t).map_or(slint::Color::default(), |c| slint::Color::from_rgb_u8(c[0], c[1], c[2])));
    caras::conectar(&d, bus);
    let b = bus.clone();
    d.on_llamada(move |a| b.enviar(Accion::Llamada(a.into())));
    let b = bus.clone();
    d.on_grabar(move || b.enviar(Accion::Grabar));
    let b = bus.clone();
    d.on_adjuntar(move || b.enviar(Accion::Elegir));
    let b = bus.clone();
    d.on_quitar_adjuntos(move || b.enviar(Accion::Adjuntos(vec![])));
    let b = bus.clone();
    d.on_mas(move || b.enviar(Accion::Mas));
    let b = bus.clone();
    d.on_mensaje(move |q, i| b.enviar(Accion::Mensaje(q.into(), i.into())));
    let b = bus.clone();
    d.on_pulsar(move |i| b.enviar(Accion::Pulsar(i.into(), FORMULARIO.with_borrow(|f| f.clone()))));
    let w = v.as_weak();
    d.on_campo_texto(move |i, t| anotar(&w, i, t.into()));
    let w = v.as_weak();
    d.on_campo_marcado(move |i, s| anotar(&w, i, if s { "1" } else { "0" }.into()));
    let w = v.as_weak();
    d.on_campo_indice(move |i, n| anotar(&w, i, n.to_string()));
}

#[cfg(not(target_os = "android"))]
pub fn escritorio() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let enlace = args.iter().find(|a| a.starts_with("respawn:")).cloned().unwrap_or_default();
    let Some(puerta) = sistema::unico(&enlace) else { return Ok(()) };
    if !cfg!(feature = "prueba") {
        sistema::registrar();
    }
    let v = Ventana::new()?;
    let bandeja = Bandeja::new()?;
    let (tx, rx) = unbounded_channel();
    let bus = Bus { ventana: v.as_weak(), acciones: tx };
    if let Some(l) = puerta {
        let b = bus.clone();
        sistema::escuchar(l, move |m| {
            b.mostrar();
            b.enviar(Accion::Externo(m));
        });
    }
    if !enlace.is_empty() {
        bus.enviar(Accion::Externo(enlace));
    }

    conectar(&v, &bus);
    v.window().on_close_requested(|| slint::CloseRequestResponse::HideWindow);
    let b = bus.clone();
    bandeja.on_abrir(move || b.mostrar());
    bandeja.on_salir(|| drop(slint::quit_event_loop()));
    if !cfg!(feature = "prueba") {
        bandeja.show()?;
    }
    if !args.iter().any(|a| a == "--oculto") {
        v.show()?;
    }
    #[cfg(feature = "prueba")]
    prueba::empezar(bus.clone());
    std::thread::spawn(move || motor(bus, rx, Arc::default()));
    slint::run_event_loop_until_quit()
}
