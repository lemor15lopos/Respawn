use crate::{api::Api, url};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::{sync::mpsc::{UnboundedReceiver, UnboundedSender}, time::Instant};
use tokio_tungstenite::{connect_async, tungstenite::Message};

/// El servidor cierra el canal a quien se anuncia más de 5 veces en 30 s: se envía menos y siempre lo último.
const CUPO: f32 = 4.0;
const RECARGA: f32 = 6.5;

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
    Rechazado(String),
    Fila { tabla: String, tipo: String, nueva: Value, vieja: Value },
    Presencia { canal: String, estado: Value },
    Cambio { canal: String, entran: Value, salen: Value },
    Mensaje { canal: String, evento: String, datos: Value },
}

#[derive(Debug, PartialEq)]
enum Llega {
    Suceso(Suceso),
    Respuesta { canal: String, num: u64, fallo: Option<String> },
    Cierre { canal: String, num: Option<u64> },
}

/// Avisos de cambios en tablas para la configuración de `Orden::Unir`.
pub fn tablas(lista: &[(&str, &str)]) -> Value {
    lista.iter().map(|(t, e)| json!({"event": e, "schema": "public", "table": t})).collect()
}

fn interpretar(v: &mut Value) -> Option<Llega> {
    let canal = v["topic"].as_str()?.strip_prefix("realtime:")?.to_string();
    let evento = v["event"].as_str()?.to_string();
    let num = v["ref"].as_str().and_then(|r| r.parse().ok());
    let p = &mut v["payload"];
    let texto = |x: &Value| x.as_str().unwrap_or_default().to_string();
    Some(Llega::Suceso(match evento.as_str() {
        "phx_reply" => return Some(Llega::Respuesta { canal, num: num?, fallo: (p["status"] != "ok").then(|| texto(&p["response"]["reason"])) }),
        "phx_close" | "phx_error" => return Some(Llega::Cierre { canal, num }),
        "postgres_changes" => {
            let d = &mut p["data"];
            Suceso::Fila { tabla: texto(&d["table"]), tipo: texto(&d["type"]), nueva: d["record"].take(), vieja: d["old_record"].take() }
        }
        "presence_state" => Suceso::Presencia { canal, estado: p.take() },
        "presence_diff" => Suceso::Cambio { canal, entran: p["joins"].take(), salen: p["leaves"].take() },
        "broadcast" => Suceso::Mensaje { canal, evento: texto(&p["event"]), datos: p["payload"].take() },
        _ => return None,
    }))
}
fn sin_permiso(motivo: &str) -> bool {
    let m = motivo.to_lowercase();
    ["unauthorized", "permission", "polic", "private"].iter().any(|x| m.contains(x)) && !m.contains("jwt") && !m.contains("expired")
}

struct Canal {
    config: Value,
    anuncio: Option<Value>,
    contado: Option<Value>,
    num: u64,
    unido: bool,
    cupo: f32,
    cuando: Instant,
    volver: Option<Instant>,
    fallos: u32,
}
impl Canal {
    fn new(config: Value) -> Self {
        Self { config, anuncio: None, contado: None, num: 0, unido: false, cupo: CUPO, cuando: Instant::now(), volver: None, fallos: 0 }
    }
    fn entrar(&mut self, nombre: &str, token: &str, num: u64) -> Message {
        (self.num, self.unido, self.volver) = (num, false, None);
        paquete(nombre, "phx_join", json!({"config": self.config, "access_token": token}), num, num)
    }
    fn unirse(&mut self) {
        (self.unido, self.contado, self.fallos, self.cupo, self.cuando) = (true, None, 0, CUPO, Instant::now());
    }
    fn caer(&mut self, ahora: Instant) {
        self.unido = false;
        self.volver = Some(ahora + Duration::from_millis((300 << self.fallos.min(6)).min(15_000)));
        self.fallos += 1;
    }
    /// Cuándo se puede contar lo que falta por contar.
    fn turno(&self) -> Option<Instant> {
        (self.unido && self.anuncio != self.contado).then(|| self.cuando + Duration::from_secs_f32(((1.0 - self.cupo) * RECARGA).max(0.0)))
    }
    fn gastar(&mut self, ahora: Instant) {
        self.cupo = (self.cupo + (ahora - self.cuando).as_secs_f32() / RECARGA).min(CUPO) - 1.0;
        self.cuando = ahora;
        self.contado = self.anuncio.clone();
    }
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
                bien &= sale.send(c.entrar(n, &token, num)).await.is_ok();
            }
            if bien {
                espera = 1;
                let _ = sucesos.send(Suceso::Conectado);
            }
            while bien {
                num += 1;
                let toca = canales.values().filter_map(|c| c.volver.or_else(|| c.turno())).min();
                tokio::select! {
                    o = ordenes.recv() => {
                        let Some(o) = o else { let _ = sale.close().await; return };
                        let m = match o {
                            Orden::Unir { canal, config } => {
                                let mut c = Canal::new(config);
                                let m = c.entrar(&canal, &token, num);
                                canales.insert(canal, c);
                                Some(m)
                            }
                            Orden::Dejar(c) => canales.remove(&c).map(|x| paquete(&c, "phx_leave", json!({}), num, x.num)),
                            Orden::Anunciar { canal, datos } => {
                                if let Some(c) = canales.get_mut(&canal) { c.anuncio = datos }
                                None
                            }
                            Orden::Emitir { canal, evento, datos } => canales.get(&canal).map(|x|
                                paquete(&canal, "broadcast", json!({"type": "broadcast", "event": evento, "payload": datos}), num, x.num)),
                        };
                        if let Some(m) = m { bien = sale.send(m).await.is_ok(); }
                    }
                    _ = tokio::time::sleep_until(toca.unwrap_or_else(Instant::now)), if toca.is_some() => {
                        let ahora = Instant::now();
                        for (n, c) in canales.iter_mut() {
                            num += 1;
                            if c.volver.is_some_and(|t| t <= ahora) {
                                if let Ok(t) = api.token().await { token = t }
                                bien &= sale.send(c.entrar(n, &token, num)).await.is_ok();
                            } else if c.turno().is_some_and(|t| t <= ahora) {
                                c.gastar(ahora);
                                bien &= sale.send(paquete(n, "presence", presencia(&c.anuncio), num, c.num)).await.is_ok();
                            }
                        }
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
                        let s = match interpretar(&mut v) {
                            None => continue,
                            Some(Llega::Suceso(s)) => s,
                            Some(Llega::Respuesta { canal, num, fallo }) => {
                                let Some(c) = canales.get_mut(&canal).filter(|c| c.num == num && !c.unido) else { continue };
                                match fallo {
                                    None => {
                                        c.unirse();
                                        Suceso::Unido(canal)
                                    }
                                    Some(f) if sin_permiso(&f) => Suceso::Rechazado(canal),
                                    Some(_) => { c.caer(Instant::now()); continue }
                                }
                            }
                            Some(Llega::Cierre { canal, num }) => {
                                if let Some(c) = canales.get_mut(&canal).filter(|c| num.is_none_or(|n| n == c.num)) { c.caer(Instant::now()) }
                                continue
                            }
                        };
                        if sucesos.send(s).is_err() { return }
                    }
                }
            }
            canales.values_mut().for_each(|c| (c.unido, c.volver) = (false, None));
            let _ = sucesos.send(Suceso::Desconectado);
        }
        let fin = Instant::now() + Duration::from_secs(espera);
        espera = (espera * 2).min(30);
        loop {
            match tokio::time::timeout_at(fin, ordenes.recv()).await {
                Err(_) => break,
                Ok(None) => return,
                Ok(Some(Orden::Unir { canal, config })) => {
                    canales.insert(canal, Canal::new(config));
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
        assert_eq!(interpretar(&mut v), Some(Llega::Suceso(Suceso::Fila { tabla: "messages".into(), tipo: "INSERT".into(), nueva: json!({"id":7}), vieja: Value::Null })));
        let mut v = json!({"topic":"realtime:l","event":"phx_reply","ref":"3","payload":{"status":"error","response":{"reason":"Unauthorized: no"}}});
        assert_eq!(interpretar(&mut v), Some(Llega::Respuesta { canal: "l".into(), num: 3, fallo: Some("Unauthorized: no".into()) }));
        assert_eq!(interpretar(&mut json!({"topic":"realtime:l","event":"phx_close","ref":"3","payload":{}})), Some(Llega::Cierre { canal: "l".into(), num: Some(3) }));
        assert_eq!(interpretar(&mut json!({"topic":"phoenix","event":"phx_reply","payload":{}})), None);
        assert!(sin_permiso("Unauthorized: You do not have permissions") && !sin_permiso("InvalidJWTToken: Token has expired") && !sin_permiso("ClientJoinRateLimitReached"));
    }
    #[test]
    fn nunca_pasa_del_cupo() {
        let mut c = Canal::new(Value::Null);
        c.unirse();
        let (inicio, mut t, mut veces) = (Instant::now(), Instant::now(), vec![]);
        for i in 0..4000 {
            c.anuncio = Some(json!(i));
            if c.turno().is_some_and(|x| x <= t) {
                c.gastar(t);
                veces.push(t);
            }
            t += Duration::from_millis(50);
        }
        // El servidor da 5 y repone uno cada 6 s.
        let (mut saldo, mut antes) = (5.0f32, inicio);
        for v in &veces {
            saldo = (saldo + (*v - antes).as_secs_f32() / 6.0).min(5.0) - 1.0;
            antes = *v;
            assert!(saldo >= 0.0);
        }
        assert!(veces.len() > 30);
    }
}
