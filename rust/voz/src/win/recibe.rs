//! Descodifica lo que llega: en la tarjeta si es una pantalla y se puede; si no, con OpenH264.
use super::{
    deco::Deco,
    gpu::{hilo, Gpu},
    muestra::Muestra,
};
use crate::video::{es_clave, partes, reducir, Emisor, Trozo};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        mpsc::Receiver,
        Arc,
    },
    time::{Duration, Instant},
};

enum D {
    Nada,
    Gpu(Arc<Gpu>, Deco),
    Cpu(openh264::decoder::Decoder),
}
/// Nivel de H.264: crece con el tamaño de la imagen.
fn nivel(b: &[u8]) -> u8 {
    partes(b).take(4).find(|n| n.len() > 3 && n[0] & 31 == 7).map_or(0, |n| n[3])
}

pub fn recibir(e: Arc<Emisor>, ses: String, flujo: String, rx: Receiver<Trozo>, cola: Arc<AtomicUsize>, mal: Arc<AtomicBool>) {
    hilo();
    let mut muestra = Muestra::new(ses.clone(), flujo.clone(), Duration::from_millis(15));
    let (mut d, mut fallos, mut espera, mut pedida) = (D::Nada, 0, true, None::<Instant>);
    let mut ultimo = Instant::now() - Duration::from_secs(1);
    while let Ok((b, seguida)) = rx.recv() {
        let atrasada = cola.fetch_sub(1, Relaxed) > 1;
        let clave = es_clave(&b);
        // Tras perder algo, mejor quieta que con manchas: se espera a la siguiente completa.
        espera = !clave && (espera || !seguida);
        if espera {
            if pedida.is_none_or(|t| t.elapsed() > Duration::from_millis(400)) {
                pedida = Some(Instant::now());
                mal.store(true, Relaxed);
            }
            continue;
        }
        if clave {
            let dura = fallos < 3 && (flujo.starts_with("pan-") || nivel(&b) >= 31);
            if !matches!((&d, dura), (D::Gpu(..), true) | (D::Cpu(_), false)) {
                d = D::Nada;
                if let Some(g) = if dura { Gpu::pedir() } else { None } {
                    match Deco::new(&g) {
                        Ok(x) => d = D::Gpu(g, x),
                        Err(x) => {
                            eprintln!("descodificador: {x}");
                            fallos = 9;
                        }
                    }
                }
                if matches!(d, D::Nada) {
                    fallos = if dura { 9 } else { fallos };
                    let Ok(x) = openh264::decoder::Decoder::new() else { return };
                    d = D::Cpu(x);
                }
            }
        }
        match &mut d {
            D::Gpu(g, x) => match x.pasar(&b) {
                Ok(Some(c)) if !atrasada => muestra.poner(&e, g, &c.t, c.trozo, c.tam),
                Ok(_) => {}
                Err(x) => {
                    eprintln!("descodificar: {x}");
                    fallos += 1;
                    (d, espera) = (D::Nada, true);
                }
            },
            D::Cpu(x) => match x.decode(&b) {
                Ok(Some(y)) if !atrasada && ultimo.elapsed() > Duration::from_millis(15) => {
                    ultimo = Instant::now();
                    let a = e.anchura.load(Relaxed);
                    if a > 0 {
                        (e.pintor)(&ses, &flujo, reducir(&y, a));
                    }
                }
                Ok(_) => {}
                Err(_) => espera = true,
            },
            D::Nada => espera = true,
        }
    }
}
