//! Aviso de versión nueva y su instalación.
use crate::{archivos, sistema, Bus, Datos, Ventana};
use nucleo::version::{self, Nueva};
use slint::ComponentHandle;
use std::{sync::Mutex, time::Duration};
use tokio::sync::Notify;

const ARCHIVO: &str = if cfg!(target_os = "android") { "Respawn.apk" } else { "Respawn-Instalar.exe" };
static NUEVA: Mutex<Option<Nueva>> = Mutex::new(None);
static YA: Notify = Notify::const_new();

/// Las ventanas que se abren después también tienen que enterarse.
pub fn conectar(v: &Ventana) {
    let d = v.global::<Datos>();
    if let Some(n) = &*NUEVA.lock().unwrap() {
        d.set_version_nueva(n.version.as_str().into());
    }
    d.on_actualizar(|| YA.notify_one());
}

pub async fn vigilar(bus: Bus) {
    if !cfg!(any(windows, target_os = "android")) {
        return;
    }
    let ui = |f: Box<dyn FnOnce(Datos) + Send>| drop(bus.ventana.upgrade_in_event_loop(move |v| f(v.global::<Datos>())));
    loop {
        let espera = match version::buscar(env!("CARGO_PKG_VERSION"), ARCHIVO).await {
            Ok(n) => {
                if let Some(n) = n {
                    let v = n.version.clone();
                    if NUEVA.lock().unwrap().replace(n).is_none_or(|a| a.version != v) {
                        ui(Box::new(move |d| d.set_version_nueva(v.into())));
                    }
                }
                6 * 3600
            }
            Err(_) => 600,
        };
        let limite = tokio::time::sleep(Duration::from_secs(espera));
        tokio::pin!(limite);
        loop {
            tokio::select! {
                _ = &mut limite => break,
                _ = YA.notified() => {}
            }
            let Some(n) = NUEVA.lock().unwrap().clone() else { continue };
            ui(Box::new(|d| {
                d.set_actualizar_error("".into());
                d.set_actualizando(0.0);
            }));
            let p = archivos::temporal();
            let _ = std::fs::create_dir_all(&p);
            let p = p.join(ARCHIVO);
            let mut antes = 0.0;
            let r = version::bajar(&n, &p, |x| if x - antes >= 0.01 {
                antes = x;
                ui(Box::new(move |d| d.set_actualizando(x)));
            }).await.map_err(|f| f.0).and_then(|_| sistema::instalar(&p));
            if let Err(e) = r {
                ui(Box::new(move |d| {
                    d.set_actualizando(-1.0);
                    d.set_actualizar_error(e.into());
                }));
            }
        }
    }
}
