//! Participante de prueba por la entrada y salida estándar: `puente <mi sesión> <la otra>`
use serde_json::{json, Value};
use std::{collections::HashMap, sync::{Arc, Mutex}};
use tokio::io::{AsyncBufReadExt, BufReader};

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    let vistos: Arc<Mutex<HashMap<String, (u32, u32, u32)>>> = Arc::default();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut l = voz::Llamada::new(a[1].clone(), tx, {
        let v = vistos.clone();
        Arc::new(move |s: &str, f: &str, c: voz::Cuadro| {
            let mut v = v.lock().unwrap();
            let n = v.entry(format!("{s}/{f}")).or_insert((0, 0, 0));
            *n = (n.0 + 1, c.ancho, c.alto);
        })
    });
    l.par(&a[2]);
    let mut lineas = BufReader::new(tokio::io::stdin()).lines();
    let mut reloj = tokio::time::interval(std::time::Duration::from_millis(200));
    loop {
        tokio::select! {
            Some(x) = rx.recv() => match x {
                voz::Aviso::Senal { datos, .. } => println!("{datos}"),
                voz::Aviso::Estado { unido, .. } => println!("{}", json!({"unido": unido})),
            },
            t = lineas.next_line() => match t { Ok(Some(t)) => {
                let v = serde_json::from_str::<Value>(&t).unwrap();
                let q = |k: &str| v[k].as_str().map(|x| if x == "cam" { voz::Que::Cam } else { voz::Que::Pan });
                if let Some(q) = q("enciende") {
                    std::thread::spawn(l.encender(q));
                } else if let Some(q) = q("apaga") {
                    l.apagar(q);
                } else {
                    l.recibir(&a[2], v);
                }
            }, _ => return },
            _ = reloj.tick() => println!("{}", json!({"nivel": l.niveles().get(&a[2]).copied().unwrap_or(0.0), "vistos": *vistos.lock().unwrap()})),
        }
    }
}
