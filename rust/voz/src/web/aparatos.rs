//! Micrófonos, altavoces, cámaras y teclas, y lo que se ha elegido de cada cosa.
use super::{al_cambiar, util::*};
use js_sys::Array;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};
use wasm_bindgen::JsCast;
use web_sys::{KeyboardEvent, MouseEvent};

#[derive(Clone, PartialEq)]
pub struct Ajustes {
    pub micro: String,
    pub altavoz: String,
    pub camara: String,
    pub modo: u32,
    pub tecla: u32,
    pub umbral: f32,
}
thread_local! {
    static AJUSTES: RefCell<Ajustes> = const { RefCell::new(Ajustes { micro: String::new(), altavoz: String::new(), camara: String::new(), modo: 1, tecla: 0, umbral: 0.0 }) };
    static PULSADAS: RefCell<[bool; 256]> = const { RefCell::new([false; 256]) };
    static NOMBRES: RefCell<HashMap<u32, String>> = RefCell::default();
    static OREJAS: RefCell<Vec<Oreja>> = const { RefCell::new(vec![]) };
    static SOLTADA: Cell<f64> = const { Cell::new(-1e9) };
}
pub fn ajustes() -> Ajustes {
    AJUSTES.with_borrow(Clone::clone)
}
fn cambiar(f: impl FnOnce(&mut Ajustes)) {
    let antes = ajustes();
    AJUSTES.with_borrow_mut(f);
    let ya = ajustes();
    if antes != ya {
        al_cambiar(&antes, &ya);
    }
}
/// Micrófono y altavoz que se usan desde ahora (vacío: el del sistema).
pub fn elegir(micro: &str, altavoz: &str) {
    cambiar(|a| (a.micro, a.altavoz) = (micro.into(), altavoz.into()));
}
pub fn elegir_camara(id: &str) {
    cambiar(|a| a.camara = id.into());
}
/// Tecla que hay que mantener para hablar (0: ninguna) y volumen mínimo para que se oiga (0: siempre).
/// Solo llega lo que se pulsa con la página delante.
pub fn hablar(tecla: u32, umbral: f32) {
    if tecla > 0 {
        teclas();
    }
    cambiar(|a| (a.tecla, a.umbral) = (tecla, umbral));
}
/// 0: no quita nada; 1: quita el ruido; 2: deja solo la voz de quien habla.
pub fn limpiar(modo: u32) {
    cambiar(|a| a.modo = modo);
}

type Aparatos = Vec<(String, String)>;
async fn todos() -> Vec<[String; 4]> {
    let l = hecho(llamar(&ver(&ventana().navigator(), "mediaDevices"), "enumerateDevices", &[])).await;
    let l = l.map(|l| l.unchecked_into::<Array>()).unwrap_or_default();
    l.iter().map(|d| ["kind", "deviceId", "label", "groupId"].map(|k| texto(&d, k))).collect()
}
async fn de(clase: &str, nombre: &str) -> Aparatos {
    let l = todos().await.into_iter().filter(|d| d[0] == clase && !matches!(d[1].as_str(), "" | "default" | "communications"));
    l.enumerate().map(|(i, [_, id, n, _])| (id, if n.is_empty() { format!("{nombre} {}", i + 1) } else { n })).collect()
}
/// Identificador y nombre de los micrófonos y de los altavoces conectados; vacío mientras no se haya dado permiso.
pub async fn aparatos() -> (Aparatos, Aparatos) {
    (de("audioinput", "Micrófono").await, de("audiooutput", "Altavoz").await)
}
pub async fn camaras() -> Aparatos {
    de("videoinput", "Cámara").await
}
/// El micrófono que tocaría usar: cambia al enchufar unos cascos o elegir otros en el sistema.
pub async fn firma(id: &str) -> String {
    let l: Vec<_> = todos().await.into_iter().filter(|d| d[0] == "audioinput").collect();
    let d = l.iter().find(|d| !id.is_empty() && d[1] == id).or_else(|| l.iter().find(|d| d[1] == "default")).or(l.first());
    d.map(|d| d[1..].concat()).unwrap_or_default()
}

/// Las teclas se cuentan con el número que les da Windows, que es el mismo `keyCode` del navegador.
fn teclas() {
    if OREJAS.with_borrow(|o| !o.is_empty()) {
        return;
    }
    fn poner(t: usize, si: bool) {
        let cambia = PULSADAS.with_borrow_mut(|p| p.get_mut(t).is_some_and(|p| std::mem::replace(p, si) != si));
        if cambia && t == ajustes().tecla as usize {
            if !si {
                SOLTADA.set(ahora());
                lanzar(async {
                    espera(260.0).await;
                    super::vivas().iter().for_each(|d| d.callar());
                });
            }
            super::vivas().iter().for_each(|d| d.callar());
        }
    }
    fn tecla(e: &KeyboardEvent, si: bool) {
        let t = e.key_code();
        let lado = match e.code().as_str() {
            "ShiftLeft" => 160,
            "ShiftRight" => 161,
            "ControlLeft" => 162,
            "ControlRight" => 163,
            "AltLeft" => 164,
            "AltRight" => 165,
            _ => 0,
        };
        for t in [t, lado].into_iter().filter(|t| *t > 0) {
            NOMBRES.with_borrow_mut(|n| {
                n.entry(t).or_insert_with(|| e.key().to_uppercase());
            });
            poner(t as usize, si);
        }
    }
    let raton = |e: &MouseEvent, si| poner([1, 4, 2, 5, 6].get(e.button() as usize).copied().unwrap_or(0), si);
    let w = ventana();
    let l = vec![
        oir(&w, "keydown", |e| tecla(e.unchecked_ref(), true)),
        oir(&w, "keyup", |e| tecla(e.unchecked_ref(), false)),
        oir(&w, "mousedown", move |e| raton(e.unchecked_ref(), true)),
        oir(&w, "mouseup", move |e| raton(e.unchecked_ref(), false)),
        // Lo que se suelta en otra ventana no llega.
        oir(&w, "blur", |_| (0..256).for_each(|t| poner(t, false))),
    ];
    OREJAS.with_borrow_mut(|o| *o = l);
}
pub fn pulsada(t: u32) -> bool {
    teclas();
    PULSADAS.with_borrow(|p| p.get(t as usize).is_some_and(|p| *p))
}
/// Si la tecla de hablar deja que se oiga; al soltarla se oye un cuarto de segundo más.
pub fn deja_hablar() -> bool {
    let t = ajustes().tecla;
    t == 0 || pulsada(t) || ahora() - SOLTADA.get() < 250.0
}
pub fn nombre_tecla(t: u32) -> String {
    let fijo = match t {
        4 => "botón central del ratón",
        5 => "botón 4 del ratón",
        6 => "botón 5 del ratón",
        8 => "RETROCESO",
        9 => "TAB",
        13 => "ENTRAR",
        16 | 160 => "MAYÚS",
        161 => "MAYÚS DERECHA",
        17 | 162 => "CTRL",
        163 => "CTRL DERECHA",
        18 | 164 => "ALT",
        165 => "ALT GR",
        19 => "PAUSA",
        20 => "BLOQ MAYÚS",
        27 => "ESC",
        32 => "BARRA ESPACIADORA",
        33 => "RE PÁG",
        34 => "AV PÁG",
        35 => "FIN",
        36 => "INICIO",
        37 => "FLECHA IZQUIERDA",
        38 => "FLECHA ARRIBA",
        39 => "FLECHA DERECHA",
        40 => "FLECHA ABAJO",
        45 => "INSERT",
        46 => "SUPR",
        91 | 92 => "WINDOWS",
        93 => "MENÚ",
        144 => "BLOQ NUM",
        145 => "BLOQ DESPL",
        _ => "",
    };
    match t {
        _ if !fijo.is_empty() => fijo.into(),
        48..=57 | 65..=90 => char::from(t as u8).into(),
        96..=105 => format!("NUM {}", t - 96),
        112..=135 => format!("F{}", t - 111),
        _ => NOMBRES.with_borrow(|n| n.get(&t).cloned()).unwrap_or_else(|| format!("tecla {t}")),
    }
}
