#![allow(clippy::unit_arg)]
#[cfg(web)]
extern crate pantalla as slint;

#[cfg(not(web))]
mod actualizar;
#[cfg(not(web))]
mod animaciones;
mod archivos;
mod caras;
mod chats;
mod datos;
mod disco;
mod emojis;
mod estado;
mod juegos;
mod llamadas;
mod menus;
mod oido;
mod ordenes;
#[cfg(feature = "prueba")]
mod prueba;
mod sistema;
mod temas;
mod texto;
#[cfg(web)]
pub mod web;
#[cfg(target_os = "android")]
pub mod android;

use estado::{Accion, App, Valores};
use nucleo::{api::Api, reloj::{interval, lanzar, Duration, MissedTickBehavior}, vivo};
use slint::{ComponentHandle, Model};
use std::{cell::RefCell, sync::Arc};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
#[cfg(not(web))]
use tokio::sync::Notify;

#[cfg(not(web))]
slint::include_modules!();
#[cfg(web)]
include!(concat!(env!("OUT_DIR"), "/pantalla.rs"));
#[cfg(web)]
pub use web::Ventana;

const CLAVE: &str = "sb_publishable_HwFJ-ZREaEnXYLYeJtrBPQ_IBkNMiUK";

thread_local! {
    static FORMULARIO: RefCell<Valores> = RefCell::default();
    static BORRADORES: RefCell<std::collections::HashMap<String, slint::SharedString>> = RefCell::default();
    static SITIOS: RefCell<Vec<Fila>> = RefCell::default();
    static ORDENES: RefCell<Vec<ordenes::Orden>> = RefCell::default();
}

/// Guarda lo que se estaba escribiendo en un chat y pone lo que había en el otro.
fn cambiar_borrador(d: &Datos, viejo: &str, nuevo: &str) {
    BORRADORES.with_borrow_mut(|b| {
        let t = d.get_borrador();
        if t.is_empty() { b.remove(viejo) } else { b.insert(viejo.into(), t) };
        d.set_borrador(b.remove(nuevo).unwrap_or_default());
    });
}
/// Devuelve al cuadro lo que no se pudo enviar.
fn devolver(d: &Datos, canal: &str, t: String) {
    if t.is_empty() {
        return;
    }
    let junta = |b: &str| if b.is_empty() { t.clone() } else { format!("{t}\n{b}") }.into();
    if d.get_canal() == canal {
        return d.set_borrador(junta(&d.get_borrador()));
    }
    BORRADORES.with_borrow_mut(|b| {
        let x = junta(b.get(canal).map_or("", |x| x));
        b.insert(canal.into(), x);
    });
}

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
                    "texto" | "area" | "color" | "barra" | "secreto" | "fuentes" => c.valor.to_string(),
                    "casilla" => if c.marcado { "1" } else { "0" }.into(),
                    "lista" | "opcion" => c.indice.to_string(),
                    _ => continue,
                };
                f.insert(c.id.to_string(), v);
            }
            for c in campos.iter().filter(|c| c.tipo == "colores") {
                let o: Vec<_> = c.opciones.iter().collect();
                o.chunks_exact(3).for_each(|o| drop(f.insert(o[0].to_string(), o[2].to_string())));
            }
        });
    }
}

/// Hay algo sin guardar: sale la barra de abajo.
fn tocado(v: &slint::Weak<Ventana>) {
    if let Some(v) = v.upgrade() {
        let d = v.global::<Datos>();
        d.set_cambiado(!d.get_guarda().is_empty());
        d.set_insiste(false);
    }
}
fn anotar(v: &slint::Weak<Ventana>, i: i32, t: String) {
    if let Some(c) = v.upgrade().and_then(|v| v.global::<Datos>().get_campos().row_data(i as usize)) {
        FORMULARIO.with_borrow_mut(|f| f.insert(c.id.to_string(), t));
        tocado(v);
    }
}

async fn bucle(bus: Bus, mut acciones: UnboundedReceiver<Accion>) {
    let ruta = sistema::carpeta().join("sesion");
    let sesion = sistema::recordado(&ruta).and_then(|b| sistema::descifrar(&b)).and_then(|b| serde_json::from_slice(&b).ok());
    let api = Api::new(CLAVE, sesion, move |s| match s.and_then(|s| serde_json::to_vec(s).ok()).and_then(|b| sistema::cifrar(&b)) {
        Some(b) => drop(disco::escribir(&ruta, &b)),
        None => disco::borrar(&ruta),
    });
    let Ok(api) = api.map(Arc::new) else { return };
    let (ordenes, ro) = unbounded_channel();
    let (ts, mut sucesos) = unbounded_channel();
    #[cfg(not(web))]
    lanzar(actualizar::vigilar(bus.clone()));
    lanzar(vivo::mantener(api.clone(), ro, ts));
    let (tv, mut voces) = unbounded_channel();
    let mut app = App::new(api, bus, ordenes, tv);
    let mut fino = interval(Duration::from_millis(150));
    fino.set_missed_tick_behavior(MissedTickBehavior::Skip);
    app.empezar().await;
    let mut reloj = interval(Duration::from_millis(500));
    reloj.set_missed_tick_behavior(MissedTickBehavior::Skip);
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
}
#[cfg(not(web))]
fn motor(bus: Bus, acciones: UnboundedReceiver<Accion>, fin: Arc<Notify>) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    rt.block_on(async {
        tokio::select! {
            _ = fin.notified() => (),
            _ = bucle(bus, acciones) => (),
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
    d.set_mi_version(env!("CARGO_PKG_VERSION").into());
    d.on_campo_suelto(|k, t| FORMULARIO.with_borrow_mut(|f| drop(f.insert(k.into(), t.into()))));
    let w = v.as_weak();
    d.on_sugerir(move |t, n| {
        let l = w.upgrade().map_or(vec![], |v| ORDENES.with_borrow(|o| ordenes::sugerir(&t, n, v.global::<Datos>().get_gente().iter(), o)));
        slint::ModelRc::new(slint::VecModel::from(l))
    });
    d.on_completar(|t, n, f| ordenes::completar(&t, n, &f));
    emojis::cargar();
    #[cfg(not(web))]
    let _ = std::fs::remove_dir_all(archivos::temporal());
    let rapidas = |d: &Datos| d.set_rapidas(slint::ModelRc::new(slint::VecModel::from(emojis::rapidas().into_iter().map(Into::into).collect::<Vec<slint::SharedString>>())));
    rapidas(&d);
    d.on_emoji_fila(|t, n| emojis::filas("", n.max(1) as usize).iter().position(|x| x.0 == t.as_str()).unwrap_or(0) as i32);
    d.on_emoji_nombre(|e| emojis::todos().find(|x| x.0 == e.as_str()).map_or("", |x| x.1).into());
    d.on_emojis(|q, n| {
        let l: Vec<Grupo> = emojis::filas(&q, n.max(1) as usize).into_iter().map(|(t, l)| Grupo { titulo: t.into(), l: slint::ModelRc::new(slint::VecModel::from(l.into_iter().map(Into::into).collect::<Vec<slint::SharedString>>())) }).collect();
        slint::ModelRc::new(slint::VecModel::from(l))
    });
    #[cfg(not(web))]
    d.on_animada(|r, f, _| animaciones::actual(&r).unwrap_or(f));
    d.on_sitios(|q| {
        let q = emojis::llano(&q);
        let l = SITIOS.with_borrow(|s| s.iter().filter(|f| emojis::llano(&format!("{} {}", f.texto, f.detalle)).contains(&q)).take(30).cloned().collect::<Vec<_>>());
        slint::ModelRc::new(slint::VecModel::from(l))
    });
    let w = v.as_weak();
    d.on_emoji_usado(move |e| {
        emojis::usado(&e);
        if let Some(v) = w.upgrade() {
            rapidas(&v.global::<Datos>());
        }
    });
    let b = bus.clone();
    v.global::<Menu>().on_pide(move |t, i| b.enviar(Accion::Menu(t.into(), i.into())));
    let b = bus.clone();
    d.on_quitar_adjunto(move |i| b.enviar(Accion::QuitarAdjunto(i as usize)));
    let b = bus.clone();
    d.on_corregir(move |i, t| b.enviar(Accion::Pulsar(format!("editar:{i}"), [("texto".to_string(), t.to_string())].into())));
    #[cfg(not(web))]
    let b = bus.clone();
    #[cfg(not(web))]
    d.on_pegar(move || {
        let l = sistema::pegado();
        let hay = !l.is_empty();
        if hay {
            b.enviar(Accion::Adjuntos(l));
        }
        hay
    });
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
    #[cfg(not(web))]
    actualizar::conectar(v);
    let b = bus.clone();
    d.on_mensaje(move |q, i| b.enviar(Accion::Mensaje(q.into(), i.into())));
    let (b, w) = (bus.clone(), v.as_weak());
    d.on_pulsar(move |i| {
        let mut i = i;
        if let Some(v) = w.upgrade() {
            let d = v.global::<Datos>();
            if i == "descartar" {
                i = format!("ajustes:{}", d.get_pestanas().row_data(d.get_pestana() as usize).unwrap_or_default()).into();
            } else if i.starts_with("ajustes:") && d.get_dialogo() && d.get_cambiado() {
                return d.set_insiste(true);
            }
        }
        let mut f = FORMULARIO.with_borrow(|f| f.clone());
        if let Some(v) = w.upgrade().filter(|_| i == "hallar") {
            let d = v.global::<Datos>();
            f.extend([("busca".into(), d.get_hallar().into()), ("todo".into(), if d.get_hallar_todo() { "1" } else { "0" }.into())]);
        }
        b.enviar(Accion::Pulsar(i.into(), f));
    });
    let w = v.as_weak();
    d.on_fuera(move || if let Some(v) = w.upgrade() {
        let d = v.global::<Datos>();
        if d.get_cambiado() { d.set_insiste(true) } else { d.set_dialogo(false) }
    });
    let w = v.as_weak();
    d.on_campo_intro(move |i| if let Some(v) = w.upgrade() {
        let d = v.global::<Datos>();
        if let Some(c) = d.get_campos().iter().skip(i as usize + 1).find(|c| matches!(c.tipo.as_str(), "boton" | "peligro")) {
            d.invoke_pulsar(c.id);
        }
    });
    d.on_ajustes_que(|q| slint::ModelRc::new(slint::VecModel::from(menus::buscar_ajuste(&q))));
    let w = v.as_weak();
    d.on_campo_texto(move |i, t| anotar(&w, i, t.into()));
    let w = v.as_weak();
    d.on_campo_marcado(move |i, s| anotar(&w, i, if s { "1" } else { "0" }.into()));
    let w = v.as_weak();
    d.on_campo_indice(move |i, n| anotar(&w, i, n.to_string()));
}

#[cfg(not(any(web, target_os = "android")))]
pub fn escritorio() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let enlace = args.iter().find(|a| a.starts_with("respawn:")).cloned().unwrap_or_default();
    let Some(puerta) = sistema::unico(&enlace) else { return Ok(()) };
    if !cfg!(feature = "prueba") {
        sistema::registrar();
    }
    #[cfg(feature = "prueba")]
    prueba::preparar();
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
    use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
    let (b, w) = (bus.clone(), v.as_weak());
    let mut barra = false;
    v.window().on_winit_window_event(move |_, e| {
        if !barra || matches!(e, WindowEvent::Focused(true)) {
            barra = w.upgrade().is_some_and(|v| temas::pintar_barra(&v));
        }
        let poner = |si| if let Some(v) = w.upgrade() { v.global::<Datos>().set_soltando(si) };
        match e {
            #[cfg(feature = "prueba")]
            WindowEvent::RedrawRequested => slint::Timer::single_shot(Duration::ZERO, prueba::pintada),
            WindowEvent::HoveredFile(_) => poner(true),
            WindowEvent::HoveredFileCancelled => poner(false),
            WindowEvent::DroppedFile(p) => {
                poner(false);
                b.enviar(Accion::Adjuntos(vec![p.clone()]));
            }
            _ => {}
        }
        EventResult::Propagate
    });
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
