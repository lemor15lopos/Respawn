use crate::{api::Api, url};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio_tungstenite::{connect_async, tungstenite::Message};

pub enum Orden {
    Unir { canal: String, config: Value },
    Dejar(String),
    Anunciar { canal: String, datos: Option<Value> },
    Emitir { canal: String, evento: String, datos: Value },
}

#[derive(Debug, PartialEq)]
pub enum Suceso {
    Conectado,
    Desconectado,
    Unido(String),
    Rechazado(String, String),
    Fila { tabla: String, tipo: String, nueva: Value, vieja: Value },
    Presencia { canal: String, estado: Value },
    Cambio { canal: String, entran: Value, salen: Value },
    Mensaje { canal: String, evento: String, datos: Value },
}

/// Avisos de cambios en tablas para la configuración de `Orden::Unir`.
pub fn tablas(lista: &[(&str, &str)]) -> Value {
    lista.iter().map(|(t, e)| json!({"event": e, "schema": "public", "table": t})).collect()
}

fn interpretar(v: &mut Value) -> Option<Suceso> {
    let canal = v["topic"].as_str()?.strip_prefix("realtime:")?.to_string();
    let evento = v["event"].as_str()?.to_string();
    let p = &mut v["payload"];
    let texto = |x: &Value| x.as_str().unwrap_or_default().to_string();
    Some(match evento.as_str() {
        "phx_reply" if p["status"] == "error" => Suceso::Rechazado(canal, texto(&p["response"]["reason"])),
        "phx_reply" if p["response"].get("postgres_changes").is_some() => Suceso::Unido(canal),
        "phx_error" => Suceso::Rechazado(canal, "error".into()),
        "postgres_changes" => {
            let d = &mut p["data"];
            Suceso::Fila { tabla: texto(&d["table"]), tipo: texto(&d["type"]), nueva: d["record"].take(), vieja: d["old_record"].take() }
        }
        "presence_state" => Suceso::Presencia { canal, estado: p.take() },
        "presence_diff" => Suceso::Cambio { canal, entran: p["joins"].take(), salen: p["leaves"].take() },
        "broadcast" => Suceso::Mensaje { canal, evento: texto(&p["event"]), datos: p["payload"].take() },
        _ => return None,
    })
}

struct Canal {
    config: Value,
    anuncio: Option<Value>,
    num: u64,
}

fn paquete(canal: &str, evento: &str, datos: Value, num: u64, union: u64) -> Message {
    Message::text(json!({"topic": format!("realtime:{canal}"), "event": evento, "payload": datos, "ref": num.to_string(), "join_ref": union.to_string()}).to_string())
}
fn presencia(d: &Option<Value>) -> Value {
    match d {
        Some(d) => json!({"type": "presence", "event": "track", "payload": d}),
        None => json!({"type": "presence", "event": "untrack"}),
    }
}

/// Mantiene la conexión y vuelve a unirse a todo tras un corte. Termina al soltar el emisor de órdenes.
pub async fn mantener(api: Arc<Api>, mut ordenes: UnboundedReceiver<Orden>, sucesos: UnboundedSender<Suceso>) {
    let mut canales: HashMap<String, Canal> = HashMap::new();
    let mut num = 0u64;
    let mut espera = 1;
    let dir = format!("{}/realtime/v1/websocket?apikey={}&vsn=1.0.0", url().replacen("http", "ws", 1), api.clave());
    loop {
        let conexion = async {
            let t = api.token().await.ok()?;
            let c = tokio::time::timeout(Duration::from_secs(15), connect_async(&dir)).await.ok()?.ok()?;
            Some((t, c.0))
        };
        if let Some((mut token, ws)) = conexion.await {
            let (mut sale, mut entra) = ws.split();
            let mut pulso = tokio::time::interval(Duration::from_secs(25));
            let mut vivo = true;
            let mut bien = true;
            for (n, c) in canales.iter_mut() {
                num += 1;
                c.num = num;
                bien &= sale.send(paquete(n, "phx_join", json!({"config": c.config, "access_token": token}), num, num)).await.is_ok();
            }
            if bien {
                espera = 1;
                let _ = sucesos.send(Suceso::Conectado);
            }
            while bien {
                num += 1;
                tokio::select! {
                    o = ordenes.recv() => {
                        let Some(o) = o else { let _ = sale.close().await; return };
                        let m = match o {
                            Orden::Unir { canal, config } => {
                                let m = paquete(&canal, "phx_join", json!({"config": config, "access_token": token}), num, num);
                                canales.insert(canal, Canal { config, anuncio: None, num });
                                Some(m)
                            }
                            Orden::Dejar(c) => canales.remove(&c).map(|x| paquete(&c, "phx_leave", json!({}), num, x.num)),
                            Orden::Anunciar { canal, datos } => canales.get_mut(&canal).map(|x| {
                                x.anuncio = datos;
                                paquete(&canal, "presence", presencia(&x.anuncio), num, x.num)
                            }),
                            Orden::Emitir { canal, evento, datos } => canales.get(&canal).map(|x|
                                paquete(&canal, "broadcast", json!({"type": "broadcast", "event": evento, "payload": datos}), num, x.num)),
                        };
                        if let Some(m) = m { bien = sale.send(m).await.is_ok(); }
                    }
                    _ = pulso.tick() => {
                        if !vivo { break }
                        vivo = false;
                        bien = sale.send(Message::text(json!({"topic": "phoenix", "event": "heartbeat", "payload": {}, "ref": num.to_string()}).to_string())).await.is_ok();
                        if let Ok(t) = api.token().await {
                            if t != token {
                                token = t;
                                for (n, c) in &canales {
                                    bien &= sale.send(paquete(n, "access_token", json!({"access_token": token}), num, c.num)).await.is_ok();
                                }
                            }
                        }
                    }
                    m = entra.next() => {
                        let Some(Ok(m)) = m else { break };
                        vivo = true;
                        let Ok(mut v) = m.to_text().map_err(drop).and_then(|t| serde_json::from_str::<Value>(t).map_err(drop)) else { continue };
                        let Some(s) = interpretar(&mut v) else { continue };
                        if let Suceso::Unido(c) = &s {
                            if let Some(x) = canales.get(c).filter(|x| x.anuncio.is_some()) {
                                bien = sale.send(paquete(c, "presence", presencia(&x.anuncio), num, x.num)).await.is_ok();
                            }
                        }
                        if sucesos.send(s).is_err() { return }
                    }
                }
            }
            let _ = sucesos.send(Suceso::Desconectado);
        }
        let fin = tokio::time::Instant::now() + Duration::from_secs(espera);
        espera = (espera * 2).min(30);
        loop {
            match tokio::time::timeout_at(fin, ordenes.recv()).await {
                Err(_) => break,
                Ok(None) => return,
                Ok(Some(Orden::Unir { canal, config })) => {
                    canales.insert(canal, Canal { config, anuncio: None, num: 0 });
                    espera = 1;
                    break;
                }
                Ok(Some(Orden::Dejar(c))) => drop(canales.remove(&c)),
                Ok(Some(Orden::Anunciar { canal, datos })) => {
                    if let Some(x) = canales.get_mut(&canal) {
                        x.anuncio = datos;
                    }
                }
                Ok(Some(Orden::Emitir { .. })) => {}
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn interpreta() {
        let mut v = json!({"topic":"realtime:vivo","event":"postgres_changes","payload":{"data":{"table":"messages","type":"INSERT","record":{"id":7}}}});
        assert_eq!(interpretar(&mut v), Some(Suceso::Fila { tabla: "messages".into(), tipo: "INSERT".into(), nueva: json!({"id":7}), vieja: Value::Null }));
        let mut v = json!({"topic":"realtime:l","event":"phx_reply","payload":{"status":"error","response":{"reason":"Unauthorized"}}});
        assert_eq!(interpretar(&mut v), Some(Suceso::Rechazado("l".into(), "Unauthorized".into())));
        assert_eq!(interpretar(&mut json!({"topic":"phoenix","event":"phx_reply","payload":{}})), None);
    }
}
