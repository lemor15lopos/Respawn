use crate::{conectar, estado::Accion, motor, Bus, Ventana, T};
use jni::{
    jni_sig, jni_str,
    objects::{Global, JClass, JObject, JString, JValue},
    EnvUnowned, JavaVM,
};
use slint::ComponentHandle;
use std::{
    path::PathBuf,
    sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc, Arc, Mutex, OnceLock},
    thread::JoinHandle,
};
use tokio::sync::{mpsc::{unbounded_channel, UnboundedSender}, Notify};

struct Motor(UnboundedSender<Accion>, Arc<Notify>, JoinHandle<()>);

static CARPETA: OnceLock<PathBuf> = OnceLock::new();
static PUENTE: OnceLock<Global<JClass<'static>>> = OnceLock::new();
static APLICACION: OnceLock<Global<JObject<'static>>> = OnceLock::new();
static MOTOR: Mutex<Option<Motor>> = Mutex::new(None);
static PENDIENTE: Mutex<Option<Accion>> = Mutex::new(None);
static ELEGIDOS: Mutex<Option<mpsc::Sender<Vec<PathBuf>>>> = Mutex::new(None);
static VENTANA: Mutex<Option<slint::Weak<Ventana>>> = Mutex::new(None);
static VISIBLE: AtomicBool = AtomicBool::new(false);
static CONTEXTO: AtomicBool = AtomicBool::new(false);
static HUBO_VENTANA: AtomicBool = AtomicBool::new(false);

pub fn carpeta() -> PathBuf {
    CARPETA.get().cloned().unwrap_or_default()
}
pub fn visible() -> bool {
    VISIBLE.load(SeqCst)
}

pub fn pedir(orden: &str, a: &str, b: &str, c: &str) -> String {
    let (Some(p), Ok(vm)) = (PUENTE.get(), JavaVM::singleton()) else { return String::new() };
    vm.attach_current_thread(|env| -> jni::errors::Result<String> {
        let x = [env.new_string(orden)?, env.new_string(a)?, env.new_string(b)?, env.new_string(c)?];
        let v = [JValue::Object(&x[0]), JValue::Object(&x[1]), JValue::Object(&x[2]), JValue::Object(&x[3])];
        let r = env.call_static_method(p, jni_str!("pedir"), jni_sig!((java.lang.String, java.lang.String, java.lang.String, java.lang.String) -> java.lang.String), &v)?.l()?;
        let r = env.cast_local::<JString>(r)?;
        r.try_to_string(env)
    })
    .unwrap_or_default()
}

pub fn elegir(foto: bool, varios: bool) -> Vec<PathBuf> {
    let (tx, rx) = mpsc::channel();
    *ELEGIDOS.lock().unwrap() = Some(tx);
    if pedir("elegir", if foto { "image/*" } else { "*/*" }, if varios { "1" } else { "" }, "") != "1" {
        return vec![];
    }
    rx.recv().unwrap_or_default()
}

fn arrancar(ventana: slint::Weak<Ventana>) -> Bus {
    let (tx, rx) = unbounded_channel();
    let bus = Bus { ventana, acciones: tx.clone() };
    if let Some(a) = PENDIENTE.lock().unwrap().take() {
        bus.enviar(a);
    }
    let fin = Arc::new(Notify::new());
    let (b, f) = (bus.clone(), fin.clone());
    let h = std::thread::spawn(move || motor(b, rx, f));
    *MOTOR.lock().unwrap() = Some(Motor(tx, fin, h));
    bus
}
fn parar() {
    let m = MOTOR.lock().unwrap().take();
    if let Some(Motor(_, fin, h)) = m {
        fin.notify_one();
        let _ = h.join();
    }
}
fn externo(t: String) {
    let a = Accion::Externo(t);
    match &*MOTOR.lock().unwrap() {
        Some(m) => drop(m.0.send(a)),
        None => *PENDIENTE.lock().unwrap() = Some(a),
    }
}

fn recibir(orden: &str, dato: &str) {
    match orden {
        "sin-ventana" => {
            if MOTOR.lock().unwrap().is_some() {
                return;
            }
            if let (false, Some(a), Ok(vm)) = (HUBO_VENTANA.load(SeqCst), APLICACION.get(), JavaVM::singleton()) {
                if !CONTEXTO.swap(true, SeqCst) {
                    // SAFETY: la referencia global a la aplicación no se libera nunca y nadie más ha puesto el contexto.
                    unsafe { ndk_context::initialize_android_context(vm.get_raw().cast(), a.as_raw().cast()) };
                }
            }
            arrancar(slint::Weak::default());
        }
        "con-ventana" => {
            parar();
            HUBO_VENTANA.store(true, SeqCst);
            if CONTEXTO.swap(false, SeqCst) {
                // SAFETY: lo pusimos nosotros y el motor que lo usaba ya ha terminado; ahora lo pone la ventana.
                unsafe { ndk_context::release_android_context() };
            }
        }
        "visible" => VISIBLE.store(dato == "1", SeqCst),
        "enlace" => externo(dato.into()),
        "canal" => externo(format!("canal:{dato}")),
        "elegidos" => {
            if let Some(t) = ELEGIDOS.lock().unwrap().take() {
                let _ = t.send(dato.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect());
            }
        }
        "atras" => {
            if let Some(v) = &*VENTANA.lock().unwrap() {
                let _ = v.upgrade_in_event_loop(|v| {
                    if !v.invoke_atras() {
                        std::thread::spawn(|| pedir("al-fondo", "", "", ""));
                    }
                });
            }
        }
        _ => {}
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_respawn_chat_Puente_empezar<'l>(mut env: EnvUnowned<'l>, clase: JClass<'l>, aplicacion: JObject<'l>, carpeta: JString<'l>) {
    env.with_env(|env| -> jni::errors::Result<()> {
        env.get_java_vm()?;
        let _ = CARPETA.set(PathBuf::from(carpeta.try_to_string(env)?));
        let _ = PUENTE.set(env.new_global_ref(clase)?);
        let _ = APLICACION.set(env.new_global_ref(aplicacion)?);
        Ok(())
    })
    .resolve::<jni::errors::LogErrorAndDefault>()
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_respawn_chat_Puente_recibir<'l>(mut env: EnvUnowned<'l>, _: JClass<'l>, orden: JString<'l>, dato: JString<'l>) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let (o, d) = (orden.try_to_string(env)?, dato.try_to_string(env)?);
        recibir(&o, &d);
        Ok(())
    })
    .resolve::<jni::errors::LogErrorAndDefault>()
}

pub fn principal(app: slint::android::AndroidApp) {
    if slint::android::init(app).is_err() {
        return;
    }
    let Ok(v) = Ventana::new() else { return };
    let t = v.global::<T>();
    t.set_movil(true);
    t.set_letra("Roboto".into());
    *VENTANA.lock().unwrap() = Some(v.as_weak());
    let bus = arrancar(v.as_weak());
    conectar(&v, &bus);
    if v.show().is_ok() {
        let _ = slint::run_event_loop();
    }
    *VENTANA.lock().unwrap() = None;
    parar();
}
