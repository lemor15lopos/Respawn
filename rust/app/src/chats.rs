//! Abrir chats al momento, enviar sin esperar, buscar y moverse entre conversaciones.
use crate::{datos::*, estado::{color, letra, Accion, App}, Hallado};
use nucleo::{api::Api, reloj::lanzar, vivo::Orden, Fallo, Res};
use serde_json::{json, Value};
use slint::{ModelRc, VecModel};
use std::collections::{HashMap, HashSet};

const PAGINA: usize = 50;
const GUARDADOS: usize = 12;
const RECUERDA: usize = 100;
const TEMPORAL: i64 = i64::MAX - (1 << 40);

#[derive(Default)]
pub struct Pagina {
    pub mensajes: Vec<Mensaje>,
    pub reacciones: Vec<Reaccion>,
    pub hay_mas: bool,
}
pub type Traida = Res<(Pagina, Vec<Perfil>)>;
pub struct Envio {
    pub id: i64,
    pub canal: String,
    pub contenido: String,
    pub texto: String,
}

pub async fn perfiles(api: &Api, ids: HashSet<String>) -> Res<Vec<Perfil>> {
    let mut l = vec![];
    for t in ids.into_iter().collect::<Vec<_>>().chunks(100) {
        l.extend(api.leer::<Perfil>("profiles", &[("id", &format!("in.({})", t.join(",")))]).await?);
    }
    Ok(l)
}
async fn traer(api: &Api, canal: &str, tramo: &[(&str, String)], limite: usize, hay: &HashSet<String>) -> Traida {
    let (c, n) = (format!("eq.{canal}"), limite.to_string());
    let mut q = vec![("channel_id", c.as_str()), ("order", "id.desc"), ("limit", n.as_str())];
    q.extend(tramo.iter().map(|x| (x.0, x.1.as_str())));
    let mut mensajes: Vec<Mensaje> = api.leer("messages", &q).await?;
    let hay_mas = mensajes.len() == limite;
    mensajes.reverse();
    let faltan = mensajes.iter().flat_map(|m| [Some(&m.user_id), m.card.as_ref().map(|t| &t.by)]).flatten().filter(|u| !u.is_empty() && !hay.contains(*u)).cloned().collect();
    let (a, b) = (format!("gte.{}", mensajes.first().map_or(0, |m| m.id)), format!("lte.{}", mensajes.last().map_or(0, |m| m.id)));
    let filtro = [("channel_id", c.as_str()), ("message_id", a.as_str()), ("message_id", b.as_str())];
    let (reacciones, gente) = tokio::join!(api.leer::<Reaccion>("reactions", &filtro), perfiles(api, faltan));
    Ok((Pagina { mensajes, reacciones: reacciones.unwrap_or_default(), hay_mas }, gente?))
}
/// Los servidores enteros se guardan para cambiar de uno a otro sin esperas.
pub async fn detalle(api: &Api, s: Servidor, yo: String, hay: &HashSet<String>) -> Res<(Detalle, Vec<Perfil>)> {
    let f = format!("eq.{}", s.id);
    let q = [("server_id", f.as_str())];
    let qr = [("server_id", f.as_str()), ("order", "position.desc")];
    let qc = [("server_id", f.as_str()), ("order", "position")];
    let (roles, miembros, de, categorias, permitidos) =
        tokio::try_join!(api.leer::<Rol>("roles", &qr), api.leer::<Miembro>("members", &q), api.leer::<RolDe>("member_roles", &q), api.leer::<Categoria>("categories", &qc), api.leer::<RolCanal>("channel_roles", &[]))?;
    let gente = perfiles(api, miembros.iter().map(|m| m.user_id.clone()).filter(|u| !hay.contains(u)).collect()).await?;
    Ok((Detalle { s, yo, roles, miembros, de, categorias, permitidos }, gente))
}
/// Quien envía varios seguidos los ve en su orden.
pub fn cola(api: std::sync::Arc<Api>, bus: crate::Bus) -> tokio::sync::mpsc::UnboundedSender<Envio> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Envio>();
    lanzar(async move {
        while let Some(e) = rx.recv().await {
            let r = api.crear::<Mensaje>("messages", json!({"channel_id": e.canal, "content": e.contenido})).await;
            bus.enviar(Accion::Mandado(e, r));
        }
    });
    tx
}

impl App {
    pub fn conocidos(&self) -> HashSet<String> {
        self.perfiles.keys().cloned().collect()
    }
    pub fn conocer(&mut self, l: Vec<Perfil>) {
        self.perfiles.extend(l.into_iter().map(|p| (p.id.clone(), p)));
    }
    pub async fn abrir_servidor(&mut self, id: &str, fresco: bool) -> Res<()> {
        let Some(s) = self.servidores.iter().find(|s| s.id == id).cloned() else {
            self.detalle = None;
            return Ok(());
        };
        let (api, yo, hay) = (self.api.clone(), self.yo.id.clone(), self.conocidos());
        if let Some(d) = self.detalles.get(id).filter(|_| !fresco) {
            self.detalle = Some(Detalle { s: s.clone(), ..d.clone() });
            let bus = self.bus.clone();
            lanzar(async move {
                if let Ok((d, gente)) = detalle(&api, s, yo, &hay).await {
                    bus.enviar(Accion::Detalle(Box::new(d), gente));
                }
            });
            return Ok(());
        }
        let (d, gente) = detalle(&api, s, yo, &hay).await?;
        self.llega_detalle(d, gente, true);
        Ok(())
    }
    pub fn llega_detalle(&mut self, d: Detalle, gente: Vec<Perfil>, abrir: bool) {
        self.conocer(gente);
        self.detalles.insert(d.s.id.clone(), d.clone());
        if abrir || self.detalle.as_ref().is_some_and(|x| x.s.id == d.s.id) {
            self.detalle = Some(d);
        }
    }
    /// Deja listos los demás servidores para que se abran al momento.
    pub fn adelantar(&self) {
        let (api, bus, yo, hay) = (self.api.clone(), self.bus.clone(), self.yo.id.clone(), self.conocidos());
        let l: Vec<Servidor> = self.servidores.iter().filter(|s| !self.detalles.contains_key(&s.id)).take(15).cloned().collect();
        lanzar(async move {
            for s in l {
                if let Ok((d, gente)) = detalle(&api, s, yo.clone(), &hay).await {
                    bus.enviar(Accion::Detalle(Box::new(d), gente));
                }
            }
        });
    }
    pub fn pedir_ultimos(&self) {
        let (api, bus) = (self.api.clone(), self.bus.clone());
        lanzar(async move {
            if let Ok(l) = api.rpc("last_messages", json!({})).await.and_then(|v| serde_json::from_value::<Vec<Ultimo>>(v).map_err(|e| Fallo(e.to_string()))) {
                bus.enviar(Accion::Ultimos(l));
            }
        });
    }

    pub async fn ir(&mut self, id: &str) -> Res<()> {
        let Some(c) = self.canales.get(id).cloned() else { return Err(Fallo("Ese chat ya no está disponible".into())) };
        match &c.server_id {
            Some(s) if self.detalle.as_ref().is_none_or(|d| d.s.id != *s) => self.abrir_servidor(s, false).await?,
            None => {
                self.detalle = None;
                self.traer_perfiles(c.dm_a.iter().chain(&c.dm_b).cloned().collect::<Vec<_>>()).await?;
            }
            _ => {}
        }
        let nuevos = self.guardado.sin_leer.remove(id).unwrap_or(0) as usize;
        self.guardado.menciones.remove(id);
        self.no_leido = None;
        if self.canal.as_deref() != Some(id) {
            let viejo = self.canal.replace(id.into());
            if let Some(v) = &viejo {
                let _ = self.vivo.send(Orden::Dejar(format!("sala:{v}")));
                self.guardar_pagina(v);
            }
            self.guardar_borrador(viejo, id);
            let _ = self.vivo.send(Orden::Unir { canal: format!("sala:{id}"), config: json!({"broadcast": {"self": false}, "presence": {"enabled": false}, "postgres_changes": [], "private": false}) });
            self.escribiendo.clear();
            self.fotos.clear();
            self.destapados.clear();
            self.primer_nuevo = None;
            self.salto = None;
            self.cargando_mas = false;
            self.traer_ordenes(id, c.server_id.is_some());
            let p = self.paginas.iter().position(|x| x.0 == id).map(|i| self.paginas.remove(i).1);
            self.cargando = p.is_none();
            let p = p.unwrap_or(Pagina { hay_mas: true, ..Default::default() });
            (self.mensajes, self.reacciones, self.hay_mas) = (p.mensajes, p.reacciones, p.hay_mas);
            self.por_marcar = nuevos;
            self.marcar_nuevos();
        }
        self.pedir_pagina(None);
        self.guardado.ultimo = id.into();
        if let Some(s) = c.server_id.filter(|_| !c.kind.eq("voz")) {
            self.guardado.ultimos.insert(s, id.into());
        }
        self.guardar();
        self.pintar();
        Ok(())
    }
    /// Lo que se estaba viendo se guarda para volver sin esperas; en vivo se mantiene al día.
    pub fn guardar_pagina(&mut self, canal: &str) {
        let mut p = Pagina { mensajes: std::mem::take(&mut self.mensajes), reacciones: std::mem::take(&mut self.reacciones), hay_mas: self.hay_mas };
        if self.cargando {
            return;
        }
        let sobran = p.mensajes.len().saturating_sub(RECUERDA);
        if sobran > 0 {
            p.mensajes.drain(..sobran);
            p.hay_mas = true;
            let desde = p.mensajes[0].id;
            p.reacciones.retain(|r| r.message_id >= desde);
        }
        self.paginas.push((canal.into(), p));
        if self.paginas.len() > GUARDADOS {
            self.paginas.remove(0);
        }
    }
    pub fn marcar_nuevos(&mut self) {
        if self.por_marcar > 0 && !self.mensajes.is_empty() {
            self.primer_nuevo = self.mensajes.iter().rev().filter(|m| m.user_id != self.yo.id && !m.pendiente).take(self.por_marcar).last().map(|m| m.id);
            self.por_marcar = 0;
        }
    }
    /// Trae lo último del chat abierto o lo que va antes de un mensaje.
    pub fn pedir_pagina(&mut self, antes: Option<i64>) {
        let Some(canal) = self.canal.clone() else { return };
        self.cargando_mas |= antes.is_some();
        let (api, bus, hay) = (self.api.clone(), self.bus.clone(), self.conocidos());
        lanzar(async move {
            let tramo: Vec<_> = antes.map(|a| ("id", format!("lt.{a}"))).into_iter().collect();
            let r = traer(&api, &canal, &tramo, PAGINA, &hay).await;
            bus.enviar(Accion::Pagina(canal, antes, r));
        });
    }
    pub async fn llega_pagina(&mut self, canal: String, antes: Option<i64>, r: Traida) -> Res<()> {
        let aqui = self.canal.as_ref() == Some(&canal);
        if aqui {
            if antes.is_some() { self.cargando_mas = false } else { self.cargando = false }
        }
        let (p, gente) = match r {
            Ok(x) => x,
            Err(e) => {
                if aqui {
                    self.pintar_chat();
                }
                return Err(e);
            }
        };
        self.conocer(gente);
        if !aqui {
            return Ok(());
        }
        if antes.is_some() {
            self.anteponer(p);
        } else {
            let (a, b) = (p.mensajes.first().map_or(0, |m| m.id), p.mensajes.last().map_or(0, |m| m.id));
            let viejos = std::mem::take(&mut self.mensajes);
            let enlaza = p.hay_mas && viejos.iter().any(|m| (a..=b).contains(&m.id));
            let (mut l, nuevos): (Vec<_>, Vec<_>) = viejos.into_iter().filter(|m| m.id > b || enlaza && m.id < a).partition(|m| m.id < a);
            if l.is_empty() {
                self.hay_mas = p.hay_mas;
            }
            l.extend(p.mensajes);
            l.extend(nuevos);
            self.mensajes = l;
            self.reacciones.retain(|r| !(a..=b).contains(&r.message_id));
            self.reacciones.extend(p.reacciones);
            self.marcar_nuevos();
        }
        self.pintar_chat();
        if let Some(id) = self.salto.take_if(|_| antes.is_none()) {
            return self.saltar(id).await;
        }
        Ok(())
    }
    fn anteponer(&mut self, p: Pagina) {
        let mut m = p.mensajes;
        m.append(&mut self.mensajes);
        self.mensajes = m;
        self.reacciones.extend(p.reacciones);
        self.hay_mas = p.hay_mas;
        self.ui(|d| d.set_antepone(true));
    }
    pub async fn saltar_a(&mut self, x: &str) -> Res<()> {
        let (canal, id) = x.split_once(':').unwrap_or(("", x));
        let id = id.parse().unwrap_or(0);
        if canal.is_empty() || self.canal.as_deref() == Some(canal) {
            return self.saltar(id).await;
        }
        self.ir(canal).await?;
        self.salto = Some(id);
        Ok(())
    }
    async fn saltar(&mut self, id: i64) -> Res<()> {
        self.cerrar_dialogo();
        if let (Some(canal), Some(primero)) = (self.canal.clone(), self.mensajes.first().map(|m| m.id).filter(|p| id < *p && self.hay_mas)) {
            let hay = self.conocidos();
            let (tramo, previo) = ([("id", format!("gte.{id}")), ("id", format!("lt.{primero}"))], [("id", format!("lt.{id}"))]);
            let (a, b) = tokio::join!(traer(&self.api, &canal, &tramo, 1000, &hay), traer(&self.api, &canal, &previo, 25, &hay));
            let ((p, g), (q, h)) = (a?, b?);
            if p.hay_mas {
                return Err(Fallo("Ese mensaje es demasiado antiguo".into()));
            }
            self.conocer(g);
            self.conocer(h);
            self.anteponer(p);
            self.anteponer(q);
        }
        if !self.mensajes.iter().any(|m| m.id == id) {
            return Err(Fallo("Ese mensaje ya no existe".into()));
        }
        self.pintar_chat();
        Ok(self.ui(move |d| d.set_salto(id.to_string().into())))
    }

    pub fn mandar(&mut self, canal: String, cita: &str, t: &str) {
        self.enviados += 1;
        let e = Envio { id: TEMPORAL + self.enviados, canal: canal.clone(), contenido: format!("{cita}{t}"), texto: t.into() };
        let m = Mensaje { id: e.id, channel_id: canal.clone(), user_id: self.yo.id.clone(), content: e.contenido.clone(), created_at: chrono::Utc::now().to_rfc3339(), pendiente: true, ..Default::default() };
        self.en_chat(&canal, |l, _| l.push(m));
        let _ = self.cola.send(e);
        self.primer_nuevo = None;
        self.sonar("enviar");
        self.pintar_chat();
    }
    pub fn mandado(&mut self, e: Envio, r: Res<Vec<Mensaje>>) -> Res<()> {
        self.en_chat(&e.canal, |l, _| l.retain(|m| m.id != e.id));
        let mal = match r {
            Ok(l) => {
                l.into_iter().for_each(|m| self.poner(m));
                None
            }
            Err(x) => Some(x),
        };
        if self.canal.as_ref() == Some(&e.canal) {
            self.pintar_chat();
        }
        self.pintar_lateral();
        let Some(x) = mal else { return Ok(()) };
        self.ui(move |d| crate::devolver(d, &e.canal, e.texto));
        Err(x)
    }
    /// Los mensajes de un chat, esté abierto o guardado.
    pub fn en_chat<R>(&mut self, canal: &str, f: impl FnOnce(&mut Vec<Mensaje>, &mut Vec<Reaccion>) -> R) -> Option<R> {
        if self.canal.as_deref() == Some(canal) {
            return Some(f(&mut self.mensajes, &mut self.reacciones));
        }
        self.paginas.iter_mut().find(|p| p.0 == canal).map(|(_, p)| f(&mut p.mensajes, &mut p.reacciones))
    }
    pub fn poner(&mut self, m: Mensaje) {
        self.guardado.visto = self.guardado.visto.max(m.id);
        if self.canales.get(&m.channel_id).is_some_and(|c| c.server_id.is_none()) && self.ultimos.get(&m.channel_id).is_none_or(|u| u.id <= m.id) {
            self.ultimos.insert(m.channel_id.clone(), Ultimo::de(&m));
        }
        let (yo, canal) = (self.yo.id.clone(), m.channel_id.clone());
        self.en_chat(&canal, |l, _| {
            if m.user_id == yo {
                if let Some(i) = l.iter().position(|x| x.pendiente && x.content == m.content) {
                    l.remove(i);
                }
            }
            match l.binary_search_by_key(&m.id, |x| x.id) {
                Ok(i) => l[i] = m,
                Err(0) if l.first().is_some_and(|x| !x.pendiente) => {}
                Err(i) => l.insert(i, m),
            }
        });
    }
    pub fn quitar(&mut self, id: i64) {
        self.mensajes.retain(|m| m.id != id);
        self.reacciones.retain(|r| r.message_id != id);
        for (_, p) in &mut self.paginas {
            p.mensajes.retain(|m| m.id != id);
        }
        if self.ultimos.values().any(|u| u.id == id) {
            self.pedir_ultimos();
        }
        self.pintar_chat();
    }

    pub fn callado(&self, c: &str) -> bool {
        let s = &self.guardado.silenciados;
        s.contains(c) || self.canales.get(c).and_then(|c| c.server_id.as_ref()).is_some_and(|x| s.contains(x))
    }
    pub fn leido(&mut self, id: &str) -> bool {
        let habia = self.guardado.sin_leer.remove(id).is_some();
        self.guardado.menciones.remove(id);
        if self.no_leido.as_deref() == Some(id) {
            self.no_leido = None;
        }
        if habia {
            crate::sistema::quitar_aviso(id, false);
        }
        habia
    }
    /// Deja un chat sin leer desde ese mensaje, también si está abierto.
    pub fn sin_leer_desde(&mut self, id: i64) {
        let Some(c) = self.canal.clone() else { return };
        let n = self.mensajes.iter().filter(|m| m.id >= id && !m.pendiente).count() as u32;
        self.guardado.sin_leer.insert(c.clone(), n.max(1));
        self.no_leido = Some(c);
        self.primer_nuevo = Some(id);
        self.guardar();
        self.pintar();
    }
    /// Las conversaciones, la última primero, y los amigos con los que aún no se ha hablado.
    pub fn directos(&self) -> (Vec<(&Canal, &str, Option<&Ultimo>)>, Vec<&str>) {
        let mut l: Vec<_> = self.canales.values().filter(|c| c.server_id.is_none()).filter_map(|c| {
            if c.es_grupo() {
                return Some((c, "", self.ultimos.get(&c.id)));
            }
            let u = if c.dm_a.as_ref() == Some(&self.yo.id) { &c.dm_b } else { &c.dm_a }.as_deref()?;
            Some((c, u, Some(self.ultimos.get(&c.id)?)))
        }).collect();
        l.sort_by_key(|x| std::cmp::Reverse(x.2.map_or(i64::MAX, |m| m.id)));
        let hablados: HashSet<&str> = l.iter().map(|x| x.1).collect();
        let resto = self.amistades.iter().filter(|a| a.accepted).map(|a| a.otro(&self.yo.id)).filter(|u| !hablados.contains(u)).collect();
        (l, resto)
    }
    /// Los canales del servidor como se ven: sueltos y luego por categorías.
    pub fn canales_de<'a>(&'a self, d: &'a Detalle) -> Vec<(Option<&'a Categoria>, Vec<&'a Canal>)> {
        let mut l: Vec<&Canal> = self.canales.values().filter(|c| c.server_id.as_ref() == Some(&d.s.id)).collect();
        l.sort_by(|a, b| (a.position, &a.name).cmp(&(b.position, &b.name)));
        let hay: HashMap<&str, &Categoria> = d.categorias.iter().map(|k| (k.id.as_str(), k)).collect();
        let de = |k: Option<&str>| l.iter().filter(|c| c.category_id.as_deref().filter(|x| hay.contains_key(x)) == k).copied().collect::<Vec<_>>();
        std::iter::once((None, de(None))).chain(d.categorias.iter().map(|k| (Some(k), de(Some(&k.id))))).collect()
    }
    fn en_orden(&self) -> Vec<String> {
        match &self.detalle {
            Some(d) => self.canales_de(d).into_iter().flat_map(|x| x.1).filter(|c| !c.voz()).map(|c| c.id.clone()).collect(),
            None => self.directos().0.into_iter().map(|x| x.0.id.clone()).collect(),
        }
    }
    pub async fn vecino(&mut self, x: &str) -> Res<()> {
        let (paso, nuevos) = (if x.starts_with('-') { -1 } else { 1 }, x.ends_with("nuevo"));
        let l = self.en_orden();
        let n = l.len() as i32;
        let desde = l.iter().position(|c| Some(c) == self.canal.as_ref()).map_or(if paso > 0 { -1 } else { 0 }, |i| i as i32);
        match (1..=n).map(|k| &l[(desde + paso * k).rem_euclid(n) as usize]).find(|c| !nuevos || self.guardado.sin_leer.contains_key(*c) && !self.callado(c)) {
            Some(c) if Some(c) != self.canal.as_ref() => self.ir(c).await,
            _ => Ok(()),
        }
    }
    pub async fn servidor_vecino(&mut self, x: &str) -> Res<()> {
        let l: Vec<String> = std::iter::once(String::new()).chain(self.servidores.iter().map(|s| s.id.clone())).collect();
        let i = self.detalle.as_ref().and_then(|d| l.iter().position(|s| *s == d.s.id)).unwrap_or(0) as i32;
        let s = l[(i + if x.starts_with('-') { -1 } else { 1 }).rem_euclid(l.len() as i32) as usize].clone();
        self.ir_a_servidor(&s).await
    }
    pub async fn mover_canal(&mut self, x: &str) -> Res<()> {
        let (paso, id) = x.split_once(':').unwrap_or_default();
        let Some(d) = &self.detalle else { return Ok(()) };
        let mut l: Vec<Vec<(String, i64)>> = self.canales_de(d).into_iter().map(|x| x.1.into_iter().map(|c| (c.id.clone(), c.position)).collect()).collect();
        let Some(g) = l.iter_mut().find(|g| g.iter().any(|c| c.0 == id)) else { return Ok(()) };
        let i = g.iter().position(|c| c.0 == id).unwrap_or(0);
        let j = if paso == "-1" { i.wrapping_sub(1) } else { i + 1 };
        if j >= g.len() {
            return Ok(());
        }
        g.swap(i, j);
        for (n, (c, antes)) in l.into_iter().flatten().enumerate() {
            if antes != n as i64 {
                self.api.cambiar::<Value>("channels", &[("id", &format!("eq.{c}"))], json!({"position": n})).await?;
            }
        }
        self.recargar().await
    }

    /// Busca en el chat o en todo el servidor. Entiende «de:ana» y «tiene:foto», «tiene:enlace», «tiene:archivo» o «tiene:nota».
    pub fn hallar(&mut self, t: Option<&str>, todo: bool) -> Res<()> {
        let Some(canal) = self.canal.clone() else { return Ok(()) };
        let mut q: Vec<(&'static str, String)> = vec![("order", "id.desc".into()), ("limit", "60".into())];
        q.push(("channel_id", match &self.detalle {
            Some(d) if todo => format!("in.({})", self.canales.values().filter(|c| c.server_id.as_ref() == Some(&d.s.id)).map(|c| c.id.as_str()).collect::<Vec<_>>().join(",")),
            _ => format!("eq.{canal}"),
        }));
        let Some(t) = t else {
            q.push(("pinned", "is.true".into()));
            self.ui(|d| {
                d.set_panel("fijados".into());
                d.set_hallados(ModelRc::default());
                d.set_hallado_nota("Buscando…".into());
            });
            return Ok(self.traer_hallados(q));
        };
        let mut libre = vec![];
        for p in t.split_whitespace() {
            match p.split_once(':').map(|(k, v)| (k.to_lowercase(), v.to_lowercase())) {
                Some((k, v)) if k == "de" && !v.is_empty() => {
                    let v = v.trim_start_matches('@');
                    let u = self.perfiles.values().find(|p| p.username == v).or_else(|| self.perfiles.values().find(|p| p.nombre().to_lowercase().starts_with(v)));
                    q.push(("user_id", format!("eq.{}", u.ok_or_else(|| Fallo(format!("No conozco a nadie que se llame «{v}»")))?.id)));
                }
                Some((k, v)) if k == "tiene" => q.push(match v.as_str() {
                    "foto" | "imagen" => ("file_type", "ilike.image/*".into()),
                    "nota" | "voz" => ("file_type", "ilike.audio/*".into()),
                    "enlace" | "link" => ("content", "ilike.*http*".into()),
                    _ => ("file_name", "ilike.*".into()),
                }),
                _ => libre.push(p),
            }
        }
        let libre = libre.join(" ").replace(['*', '%', '\\', ','], "").replace('_', "\\_");
        if !libre.is_empty() {
            q.push(("content", format!("ilike.*{libre}*")));
        }
        if q.len() == 3 {
            return Err(Fallo("Escribe lo que buscas".into()));
        }
        self.ui(|d| d.set_hallado_nota("Buscando…".into()));
        Ok(self.traer_hallados(q))
    }
    fn traer_hallados(&self, q: Vec<(&'static str, String)>) {
        let (api, bus, hay) = (self.api.clone(), self.bus.clone(), self.conocidos());
        lanzar(async move {
            let q: Vec<(&str, &str)> = q.iter().map(|x| (x.0, x.1.as_str())).collect();
            let r = async {
                let m: Vec<Mensaje> = api.leer("messages", &q).await?;
                let g = perfiles(&api, m.iter().map(|m| m.user_id.clone()).filter(|u| !hay.contains(u)).collect()).await?;
                Ok((m, g))
            };
            bus.enviar(Accion::Hallados(r.await));
        });
    }
    pub fn llegan_hallados(&mut self, r: Res<(Vec<Mensaje>, Vec<Perfil>)>) -> Res<()> {
        let (m, g) = match r {
            Ok(x) => x,
            Err(e) => {
                self.ui(|d| d.set_hallado_nota("".into()));
                return Err(e);
            }
        };
        self.conocer(g);
        let l: Vec<Hallado> = m.iter().filter(|m| !self.bloqueados.contains(&m.user_id)).map(|m| {
            let (p, n) = (self.perfiles.get(&m.user_id).cloned().unwrap_or_default(), self.nombre(&m.user_id));
            let f = fecha(&m.created_at);
            Hallado {
                id: format!("saltar:{}:{}", m.channel_id, m.id).into(), letra: letra(&n).into(), autor: n.into(), color: color(&p.color), cara: p.cara().into(),
                cuando: f.format("%d/%m/%Y %H:%M").to_string().into(), texto: resumen(m).into(),
                donde: if self.canal.as_ref() == Some(&m.channel_id) { "" } else { self.canales.get(&m.channel_id).map_or("", |c| c.nombre()) }.into(),
            }
        }).collect();
        Ok(self.ui(move |d| {
            let fijos = d.get_panel() == "fijados";
            d.set_hallado_nota(if !l.is_empty() { "" } else if fijos { "Aquí no hay mensajes fijados. Fija uno desde su menú y todos lo tendrán a mano." } else { "No hay mensajes así." }.into());
            d.set_hallados(ModelRc::new(VecModel::from(l)));
        }))
    }
}
