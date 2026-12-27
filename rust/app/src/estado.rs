use crate::{archivos::{self, Foto}, caras::{self, Medida}, datos::*, llamadas::{huella, CALIDADES, EnLlamada, Entrante}, sistema, temas::{self, Aspecto, AJUSTES, COLORES, FUENTES}, texto::{enorme, rico}, Adjunto, Amigo, Bus, Campo, Datos, Chip, Fila, Ventana};
use chrono::Datelike;
use nucleo::{
    api::Api,
    vivo::{tablas, Orden, Suceso},
    Fallo, Res,
};
use serde_json::{json, Value};
use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::mpsc::UnboundedSender;
use voz::sonidos::Sonidos;

const WEB: &str = "https://lemor15lopos.github.io/Respawn/";
const PAGINA: usize = 50;
const TOPE: usize = 250;
const ESTADOS: [(&str, &str); 4] = [("online", "En línea"), ("ausente", "Ausente"), ("ocupado", "Ocupado"), ("invisible", "Invisible")];
const TIPOS: [(&str, &str); 3] = [("texto", "Texto"), ("voz", "Voz"), ("anuncios", "Anuncios (solo escriben moderadores)")];
const LENTO: [(i64, &str); 7] = [(0, "Desactivado"), (5, "5 segundos"), (10, "10 segundos"), (30, "30 segundos"), (60, "1 minuto"), (300, "5 minutos"), (3600, "1 hora")];
const CADUCA: [(i64, &str); 4] = [(1, "1 hora"), (24, "1 día"), (168, "7 días"), (0, "Nunca")];
const USOS: [(i64, &str); 4] = [(0, "Sin límite"), (1, "1 uso"), (10, "10 usos"), (100, "100 usos")];
const ESTILOS: [(&str, &str); 3] = [("cristal", "Cristal"), ("madera", "Madera"), ("cuencos", "Cuencos")];
const VOLUMEN: [(u32, &str); 5] = [(0, "Sin sonido"), (25, "Bajo"), (50, "Medio"), (75, "Alto"), (100, "Máximo")];
const REACCIONES: [&str; 8] = ["👍", "❤️", "😂", "🔥", "😮", "😢", "👀", "🎉"];

pub type Valores = HashMap<String, String>;
pub enum Accion {
    Entrar(String, String, String),
    Servidor(String),
    Fila(String, String),
    Enviar(String),
    Escribiendo,
    Mas,
    Mensaje(String, String),
    Pulsar(String, Valores),
    Externo(String),
    Elegir,
    Adjuntos(Vec<PathBuf>),
    QuitarAdjunto(usize),
    Ampliada(String, Option<Foto>),
    Foto(String, Option<Foto>),
    Vista(String, Option<archivos::Vista>),
    Enviado(Res<Vec<Mensaje>>, String, Vec<PathBuf>, String),
    Aviso(String),
    Llamada(String),
    Grabar,
    Nota(i64, f32, Option<Vec<f32>>),
    Imagen(PathBuf),
    Cara(Medida),
    Onda(String),
    Saltar(i64, f32),
    Retrato(&'static str, PathBuf),
    Encuadrar(&'static str, PathBuf),
    Tema(PathBuf),
    Probado(Option<Vec<f32>>),
}

pub struct App {
    pub api: Arc<Api>,
    pub bus: Bus,
    pub vivo: UnboundedSender<Orden>,
    pub yo: Perfil,
    pub guardado: Guardado,
    pub servidores: Vec<Servidor>,
    pub canales: HashMap<String, Canal>,
    pub amistades: Vec<Amistad>,
    pub perfiles: HashMap<String, Perfil>,
    pub bloqueados: HashSet<String>,
    pub linea: HashMap<String, String>,
    pub detalle: Option<Detalle>,
    pub canal: Option<String>,
    pub mensajes: Vec<Mensaje>,
    pub reacciones: Vec<Reaccion>,
    pub escribiendo: HashMap<String, Instant>,
    pub avisado: Option<Instant>,
    pub respuesta: Option<i64>,
    pub hay_mas: bool,
    pub atento: bool,
    pub aviso_hasta: Option<Instant>,
    pub invitacion: Option<String>,
    pub refrescar: Option<Instant>,
    pub adjuntos: Vec<PathBuf>,
    recorte: Option<(&'static str, PathBuf)>,
    borradores: HashMap<String, (Vec<PathBuf>, Option<i64>)>,
    destapados: HashSet<i64>,
    primer_nuevo: Option<i64>,
    pub fotos: HashMap<String, Option<Foto>>,
    pub pidiendo: HashSet<String>,
    vistas: HashMap<String, Option<archivos::Vista>>,
    pub hablan: HashMap<String, String>,
    pub llamada: Option<EnLlamada>,
    grabadora: Option<voz::notas::Grabadora>,
    pub sonando: Option<(i64, Instant, f32)>,
    en_pausa: Option<(i64, f32)>,
    aparatos: (Vec<(String, String)>, Vec<(String, String)>),
    probando: bool,
    seccion: std::sync::Mutex<&'static str>,
    aspecto: Aspecto,
    pub entrante: Option<Entrante>,
    pub voz: UnboundedSender<voz::Aviso>,
    pub sonidos: Sonidos,
}

pub fn color(t: &str) -> Color {
    let n = u32::from_str_radix(t.trim_start_matches('#'), 16).unwrap_or(0x8b91b3);
    Color::from_argb_encoded(0xff000000 | n)
}
pub fn letra(t: &str) -> String {
    t.chars().next().map_or("?".into(), |c| c.to_uppercase().to_string())
}
fn siglas(t: &str) -> String {
    t.chars().take(2).collect::<String>().to_uppercase()
}
fn nombra(texto: &str, usuario: &str) -> bool {
    let t = texto.to_lowercase();
    let busca = format!("@{usuario}");
    let palabra = |c: char| c.is_ascii_alphanumeric() || c == '_';
    t.match_indices(&busca).any(|(i, _)| !t[..i].ends_with(palabra) && !t[i + busca.len()..].starts_with(palabra))
}
fn es_todos(u: &str) -> bool {
    matches!(u, "todos" | "everyone")
}
fn cambiar_mencion(t: &str, nombre: &str, usuario: &str) -> String {
    let (busca, palabra) = (format!("@{nombre}"), |c: char| c.is_alphanumeric() || c == '_');
    let (mut s, mut i) = (String::new(), 0);
    while let Some(c) = t[i..].chars().next() {
        let fin = t[i..].char_indices().nth(busca.chars().count()).map_or(t.len(), |x| i + x.0);
        if c == '@' && !t[..i].ends_with(palabra) && t[i..fin].to_lowercase() == busca.to_lowercase() && !t[fin..].starts_with(palabra) {
            s += &format!("@{usuario}");
            i = fin;
        } else {
            s.push(c);
            i += c.len_utf8();
        }
    }
    s
}
fn indice<T: PartialEq>(l: &[(T, &str)], v: &T) -> i32 {
    l.iter().position(|x| x.0 == *v).unwrap_or(0) as i32
}
fn elegido<T: Clone>(l: &[(T, &str)], v: &Valores, k: &str) -> T {
    l[v.get(k).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0).min(l.len() - 1)].0.clone()
}
fn valor<'a>(v: &'a Valores, k: &str) -> &'a str {
    v.get(k).map_or("", |x| x.trim())
}
fn marcado(v: &Valores, k: &str) -> bool {
    v.get(k).is_some_and(|x| x == "1")
}

const MARCOS: [(&str, &str); 4] = [("ninguno", "Sin marco"), ("neon", "Neón"), ("fuego", "Fuego"), ("arcoiris", "Arcoíris")];
pub struct C(pub String, pub String, pub String, pub String, pub bool, pub Vec<String>, pub i32);
fn c(tipo: &str, id: impl Into<String>, texto: impl Into<String>) -> C {
    C(tipo.into(), id.into(), texto.into(), String::new(), false, vec![], 0)
}
fn texto(id: &str, t: &str, v: &str) -> C {
    C("texto".into(), id.into(), t.into(), v.into(), false, vec![], 0)
}
fn area(id: &str, t: &str, v: &str) -> C {
    C("area".into(), id.into(), t.into(), v.into(), false, vec![], 0)
}
fn tinte(id: &str, t: &str, v: &str) -> C {
    C("color".into(), id.into(), t.into(), v.into(), false, vec![], 0)
}
fn barra(id: &str, t: &str, min: u32, max: u32, v: u32) -> C {
    C("barra".into(), id.into(), t.into(), v.to_string(), false, vec![], (min * 1000 + max) as i32)
}
fn viva(b: C) -> C {
    C(b.0, b.1, b.2, b.3, true, vec!["tema-guardar".into()], b.6)
}
fn con(mut x: C, detalle: &str) -> C {
    x.3 = detalle.into();
    x
}
fn fila(id: impl Into<String>, t: impl Into<String>, detalle: &str, o: &[&str]) -> C {
    C("fila".into(), id.into(), t.into(), detalle.into(), false, o.iter().map(|x| x.to_string()).collect(), 0)
}
fn par(l: &[(&str, &str)]) -> C {
    C("par".into(), "".into(), "".into(), "flojo".into(), false, l.iter().flat_map(|x| [x.0.to_string(), x.1.to_string()]).collect(), 0)
}
const MIOS: [&str; 4] = ["Mi perfil", "Apariencia", "Voz y micrófono", "Sonidos y avisos"];
fn casilla(id: impl Into<String>, t: impl Into<String>, v: bool) -> C {
    C("casilla".into(), id.into(), t.into(), String::new(), v, vec![], 0)
}
fn lista<T: PartialEq>(id: &str, t: &str, l: &[(T, &str)], v: &T) -> C {
    C("lista".into(), id.into(), t.into(), String::new(), false, l.iter().map(|x| x.1.to_string()).collect(), indice(l, v))
}

impl App {
    pub fn new(api: Arc<Api>, bus: Bus, vivo: UnboundedSender<Orden>, voz: UnboundedSender<voz::Aviso>) -> Self {
        Self {
            api, bus, vivo, yo: Perfil::default(), guardado: Guardado::default(), servidores: vec![], canales: HashMap::new(), amistades: vec![],
            perfiles: HashMap::new(), bloqueados: HashSet::new(), linea: HashMap::new(), detalle: None, canal: None, mensajes: vec![],
            reacciones: vec![], escribiendo: HashMap::new(), avisado: None, respuesta: None, hay_mas: false, atento: true, aviso_hasta: None,
            invitacion: None, refrescar: None, adjuntos: vec![], recorte: None, borradores: HashMap::new(), destapados: HashSet::new(), vistas: HashMap::new(), primer_nuevo: None, fotos: HashMap::new(), pidiendo: HashSet::new(), hablan: HashMap::new(), llamada: None, grabadora: None, sonando: None, en_pausa: None, aparatos: Default::default(), seccion: Default::default(), probando: false, aspecto: Aspecto::cargar(), entrante: None, voz, sonidos: Sonidos::default(),
        }
    }
    pub fn ui(&self, f: impl FnOnce(&Datos) + Send + 'static) {
        let _ = self.bus.ventana.upgrade_in_event_loop(move |v: Ventana| f(&v.global::<Datos>()));
    }
    pub fn avisar(&mut self, t: impl Into<String>) {
        let t = t.into();
        self.aviso_hasta = Some(Instant::now() + Duration::from_millis(4000.max(t.len() as u64 * 70)));
        self.ui(move |d| d.set_aviso(t.into()));
    }
    fn dentro(&self) -> bool {
        !self.yo.id.is_empty()
    }
    pub fn nombre(&self, id: &str) -> String {
        self.perfiles.get(id).map_or("Usuario eliminado", |p| p.nombre()).to_string()
    }
    pub fn guardar(&self) {
        if let Ok(t) = serde_json::to_vec(&self.guardado) {
            let _ = std::fs::write(sistema::carpeta().join(format!("{}.json", self.yo.id)), t);
        }
    }

    pub async fn empezar(&mut self) {
        if self.api.yo().await.is_none() {
            return self.ui(|d| d.set_pantalla("entrada".into()));
        }
        if let Err(e) = self.cargar().await {
            let cerrada = self.api.yo().await.is_none();
            self.ui(move |d| {
                d.set_error_entrada(if cerrada { e.0.into() } else { "".into() });
                d.set_pantalla(if cerrada { "entrada" } else { "cargando" }.into());
            });
            if !cerrada {
                self.refrescar = Some(Instant::now() + Duration::from_secs(5));
            }
        }
    }
    async fn cargar(&mut self) -> Res<()> {
        let id = self.api.yo().await.ok_or_else(|| Fallo("Sesión cerrada".into()))?;
        let yo: Vec<Perfil> = self.api.leer("profiles", &[("id", &format!("eq.{id}"))]).await?;
        let yo = yo.into_iter().next().ok_or_else(|| Fallo("Tu cuenta ya no existe".into()))?;
        self.guardado = std::fs::read(sistema::carpeta().join(format!("{id}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        self.guardado.usar_voz();
        self.perfiles.insert(id.clone(), yo.clone());
        self.indice().await?;
        self.amigos().await?;
        if let Ok(b) = self.api.leer::<Value>("blocks", &[("select", "blocked")]).await {
            self.bloqueados = b.iter().filter_map(|x| x["blocked"].as_str().map(Into::into)).collect();
        }
        self.yo = yo;
        self.al_dia().await?;
        let config = json!({"presence": {"enabled": true, "key": id}, "broadcast": {"self": false}, "private": false,
            "postgres_changes": tablas(&[("messages", "*"), ("friendships", "*"), ("reactions", "*"), ("channels", "*"), ("categories", "*"),
                ("members", "*"), ("roles", "*"), ("member_roles", "*"), ("channel_roles", "*")])});
        let _ = self.vivo.send(Orden::Unir { canal: "vivo".into(), config });
        self.anunciar();
        self.ui(|d| {
            d.set_error_entrada("".into());
            d.set_pantalla("app".into());
        });
        sistema::dentro(true);
        let ultimo = self.guardado.ultimo.clone();
        if self.canales.contains_key(&ultimo) {
            self.ir(&ultimo).await?;
        } else {
            self.pintar();
        }
        if let Some(i) = self.invitacion.take() {
            match i.strip_prefix("canal:") {
                Some(c) => self.ir(c).await?,
                None => self.ver_invitacion(&i).await?,
            }
        }
        Ok(())
    }
    pub fn anunciar(&self) {
        let datos = (self.yo.status != "invisible").then(|| json!({"estado": self.yo.status, "voz": self.llamada.as_ref().filter(|l| self.canales.get(&l.canal).is_some_and(|c| c.server_id.is_some())).map(|l| huella(&l.canal))}));
        let _ = self.vivo.send(Orden::Anunciar { canal: "vivo".into(), datos });
    }
    async fn indice(&mut self) -> Res<()> {
        self.servidores = self.api.leer("servers", &[("order", "name")]).await?;
        let canales: Vec<Canal> = self.api.leer("channels", &[("order", "position")]).await?;
        self.canales = canales.into_iter().map(|c| (c.id.clone(), c)).collect();
        Ok(())
    }
    pub async fn traer_perfiles(&mut self, ids: impl IntoIterator<Item = String>) -> Res<()> {
        let faltan: HashSet<String> = ids.into_iter().filter(|i| !self.perfiles.contains_key(i)).collect();
        for t in faltan.into_iter().collect::<Vec<_>>().chunks(100) {
            let p: Vec<Perfil> = self.api.leer("profiles", &[("id", &format!("in.({})", t.join(",")))]).await?;
            self.perfiles.extend(p.into_iter().map(|p| (p.id.clone(), p)));
        }
        Ok(())
    }
    async fn amigos(&mut self) -> Res<()> {
        self.amistades = self.api.leer("friendships", &[]).await?;
        let ids: Vec<String> = self.amistades.iter().flat_map(|a| [a.requester.clone(), a.addressee.clone()]).collect();
        self.traer_perfiles(ids).await
    }
    async fn al_dia(&mut self) -> Res<()> {
        if self.guardado.visto == 0 {
            let m: Vec<Value> = self.api.leer("messages", &[("select", "id"), ("order", "id.desc"), ("limit", "1")]).await?;
            self.guardado.visto = m.first().and_then(|m| m["id"].as_i64()).unwrap_or(0);
        } else {
            let desde = format!("gt.{}", self.guardado.visto);
            let m: Vec<Mensaje> = self.api.leer("messages", &[("id", &desde), ("order", "id.desc"), ("limit", "500")]).await?;
            for m in m.iter().rev() {
                self.contar(m);
            }
        }
        self.guardar();
        Ok(())
    }
    fn contar(&mut self, m: &Mensaje) -> bool {
        self.guardado.visto = self.guardado.visto.max(m.id);
        if m.user_id == self.yo.id || self.bloqueados.contains(&m.user_id) || (self.atento && self.canal.as_ref() == Some(&m.channel_id)) {
            return false;
        }
        *self.guardado.sin_leer.entry(m.channel_id.clone()).or_default() += 1;
        true
    }

    async fn abrir_servidor(&mut self, id: &str) -> Res<()> {
        let Some(s) = self.servidores.iter().find(|s| s.id == id).cloned() else {
            self.detalle = None;
            return Ok(());
        };
        let f = format!("eq.{id}");
        let q: &[(&str, &str)] = &[("server_id", &f)];
        let qr: &[(&str, &str)] = &[("server_id", &f), ("order", "position.desc")];
        let qc: &[(&str, &str)] = &[("server_id", &f), ("order", "position")];
        let (roles, miembros, de, categorias, permitidos) = tokio::try_join!(
            self.api.leer::<Rol>("roles", qr),
            self.api.leer::<Miembro>("members", q),
            self.api.leer::<RolDe>("member_roles", q),
            self.api.leer::<Categoria>("categories", qc),
            self.api.leer::<RolCanal>("channel_roles", &[]),
        )?;
        self.traer_perfiles(miembros.iter().map(|m| m.user_id.clone()).collect::<Vec<_>>()).await?;
        self.detalle = Some(Detalle { s, yo: self.yo.id.clone(), roles, miembros, de, categorias, permitidos });
        Ok(())
    }
    pub async fn ir(&mut self, id: &str) -> Res<()> {
        let Some(c) = self.canales.get(id).cloned() else { return Err(Fallo("Ese chat ya no está disponible".into())) };
        match &c.server_id {
            Some(s) if self.detalle.as_ref().is_none_or(|d| d.s.id != *s) => self.abrir_servidor(s).await?,
            None => {
                self.detalle = None;
                self.traer_perfiles(c.dm_a.iter().chain(&c.dm_b).cloned().collect::<Vec<_>>()).await?;
            }
            _ => {}
        }
        let otro = self.canal.as_deref() != Some(id);
        if otro {
            let viejo = self.canal.replace(id.into());
            if let Some(v) = &viejo {
                let _ = self.vivo.send(Orden::Dejar(format!("sala:{v}")));
            }
            self.guardar_borrador(viejo, id);
            let _ = self.vivo.send(Orden::Unir { canal: format!("sala:{id}"), config: json!({"broadcast": {"self": false}, "presence": {"enabled": false}, "postgres_changes": [], "private": false}) });
            self.escribiendo.clear();
            self.fotos.clear();
            self.destapados.clear();
            self.primer_nuevo = None;
            self.traer_ordenes(id, c.server_id.is_some());
        }
        self.mensajes.clear();
        self.reacciones.clear();
        let m = self.pagina(None).await?;
        self.mensajes = m;
        let nuevos = self.guardado.sin_leer.remove(id).unwrap_or(0) as usize;
        if otro && nuevos > 0 {
            self.primer_nuevo = self.mensajes.iter().rev().filter(|m| m.user_id != self.yo.id).take(nuevos).last().map(|m| m.id);
        }
        self.guardado.ultimo = id.into();
        self.guardar();
        self.pintar();
        Ok(())
    }
    /// Cada chat conserva su texto a medias, sus archivos y su respuesta.
    fn guardar_borrador(&mut self, viejo: Option<String>, nuevo: &str) {
        let (a, r) = (std::mem::take(&mut self.adjuntos), self.respuesta.take());
        if let Some(v) = viejo.clone().filter(|_| !a.is_empty() || r.is_some()) {
            self.borradores.insert(v, (a, r));
        }
        let (a, r) = self.borradores.remove(nuevo).unwrap_or_default();
        self.respuesta = r;
        self.adjuntar(a);
        let (v, n) = (viejo.unwrap_or_default(), nuevo.to_string());
        self.ui(move |d| {
            crate::cambiar_borrador(d, &v, &n);
            d.set_editando("".into());
            d.set_susurro(Default::default());
            d.set_hay_susurro(false);
        });
    }
    fn traer_ordenes(&self, id: &str, en_servidor: bool) {
        self.ui(|_| crate::ORDENES.with_borrow_mut(|o| o.clear()));
        if !en_servidor {
            return;
        }
        let (api, bus, id) = (self.api.clone(), self.bus.clone(), id.to_string());
        tokio::spawn(async move {
            let Ok(v) = api.rpc("bot_menu", json!({"c": id})).await else { return };
            let l: Vec<crate::ordenes::Orden> = serde_json::from_value(v).unwrap_or_default();
            let _ = bus.ventana.upgrade_in_event_loop(move |_| crate::ORDENES.with_borrow_mut(|o| *o = l));
        });
    }
    fn adjuntar(&mut self, l: Vec<PathBuf>) {
        self.adjuntos = l;
        let l = self.adjuntos.clone();
        let nombres = l.iter().map(|p| archivos::nombre(p)).collect::<Vec<_>>().join(", ");
        let poner = |d: &Datos, l: Vec<(String, String, Option<Foto>)>| {
            let l: Vec<Adjunto> = l.into_iter().map(|(n, t, f)| Adjunto { nombre: n.into(), peso: t.into(), foto: f.map(slint::Image::from_rgba8).unwrap_or_default() }).collect();
            d.set_lista_adjuntos(ModelRc::new(VecModel::from(l)));
        };
        let ficha = |p: &PathBuf| (archivos::nombre(p), archivos::tamano(std::fs::metadata(p).map_or(0, |m| m.len() as i64)));
        let sin: Vec<_> = l.iter().map(|p| ficha(p)).map(|(n, t)| (n, t, None)).collect();
        let t = nombres.clone();
        self.ui(move |d| {
            d.set_adjuntos(t.into());
            poner(d, sin);
        });
        if l.iter().any(|p| archivos::tipo(p).starts_with("image/")) {
            let bus = self.bus.clone();
            tokio::task::spawn_blocking(move || {
                let con: Vec<_> = l.iter().map(|p| (ficha(p), archivos::previa(p))).map(|((n, t), f)| (n, t, f)).collect();
                let _ = bus.ventana.upgrade_in_event_loop(move |v| {
                    let d = v.global::<Datos>();
                    if d.get_adjuntos() == nombres.as_str() {
                        poner(&d, con);
                    }
                });
            });
        }
    }
    fn enlace(&self, m: &Mensaje) -> Option<String> {
        if self.bloqueados.contains(&m.user_id) && !self.destapados.contains(&m.id) {
            return None;
        }
        enlace_de(partir(&m.content).1)
    }
    fn pedir_vistas(&mut self) {
        let hay: HashSet<String> = self.mensajes.iter().rev().filter_map(|m| self.enlace(m)).take(25).collect();
        self.vistas.retain(|k, _| hay.contains(k));
        for u in hay {
            if self.vistas.contains_key(&u) || !self.pidiendo.insert(u.clone()) {
                continue;
            }
            let (api, bus) = (self.api.clone(), self.bus.clone());
            tokio::spawn(async move {
                let v = archivos::vista(&api, &u).await;
                bus.enviar(Accion::Vista(u, v));
            });
        }
    }
    fn pedir_fotos(&mut self) {
        let vistas: HashSet<&String> = self.mensajes.iter().rev().filter(|m| m.es_foto()).filter_map(|m| m.file_path.as_ref()).take(40).collect();
        self.fotos.retain(|k, _| vistas.contains(k));
        let faltan: Vec<String> = vistas.into_iter().filter(|r| !self.fotos.contains_key(*r) && !self.pidiendo.contains(*r)).cloned().collect();
        if faltan.is_empty() {
            return;
        }
        self.pidiendo.extend(faltan.iter().cloned());
        let (api, bus) = (self.api.clone(), self.bus.clone());
        tokio::spawn(async move {
            for r in faltan {
                let f = archivos::foto(&api, &bus, &r).await;
                bus.enviar(Accion::Foto(r, f));
            }
        });
    }
    async fn pagina(&mut self, antes: Option<i64>) -> Res<Vec<Mensaje>> {
        let Some(id) = self.canal.clone() else { return Ok(vec![]) };
        let canal = format!("eq.{id}");
        let limite = PAGINA.to_string();
        let menor = format!("lt.{}", antes.unwrap_or(i64::MAX));
        let mut m: Vec<Mensaje> = self.api.leer("messages", &[("channel_id", &canal), ("id", &menor), ("order", "id.desc"), ("limit", &limite)]).await?;
        self.hay_mas = m.len() == PAGINA;
        m.reverse();
        self.traer_perfiles(m.iter().map(|m| m.user_id.clone()).collect::<Vec<_>>()).await?;
        if let (Some(a), Some(b)) = (m.first(), m.last()) {
            let (a, b) = (format!("gte.{}", a.id), format!("lte.{}", b.id));
            if let Ok(r) = self.api.leer::<Reaccion>("reactions", &[("channel_id", &canal), ("message_id", &a), ("message_id", &b)]).await {
                self.reacciones.extend(r);
            }
        }
        Ok(m)
    }

    fn cerrar_chat(&mut self) {
        if let Some(v) = self.canal.take() {
            let _ = self.vivo.send(Orden::Dejar(format!("sala:{v}")));
            self.guardar_borrador(Some(v), "");
        }
        self.mensajes.clear();
        self.reacciones.clear();
    }

    fn pintar(&mut self) {
        self.pintar_lateral();
        self.pintar_chat();
    }
    fn nuevos(&self, c: &str) -> i32 {
        if self.guardado.silenciados.contains(c) { 0 } else { self.guardado.sin_leer.get(c).copied().unwrap_or(0) as i32 }
    }
    fn persona(&self, id: &str, nuevos: i32, activo: bool, tono: Option<&str>) -> Fila {
        let p = self.perfiles.get(id).cloned().unwrap_or_default();
        Fila {
            tipo: "persona".into(),
            id: id.into(),
            texto: p.nombre().into(),
            detalle: "".into(),
            icono: letra(p.nombre()).into(),
            color: color(tono.unwrap_or(&p.color)),
            cara: p.cara().into(),
            marco: p.frame.as_str().into(),
            nuevos,
            activo,
            viva: self.linea.contains_key(id),
            estado: self.linea.get(id).map_or("no", |e| e).into(),
            ..Default::default()
        }
    }
    fn dm(&self, u: &str) -> Option<&Canal> {
        self.canales.values().find(|c| c.server_id.is_none() && (c.dm_a.as_deref() == Some(u) || c.dm_b.as_deref() == Some(u)))
    }
    fn pintar_lateral(&self) {
        let fila = |tipo: &str, id: &str, texto: &str| Fila { tipo: tipo.into(), id: id.into(), texto: texto.into(), color: color("#8b91b3"), ..Default::default() };
        let mut por: HashMap<&str, i32> = HashMap::new();
        for c in self.canales.values() {
            *por.entry(c.server_id.as_deref().unwrap_or("")).or_default() += self.nuevos(&c.id);
        }
        let actual = self.detalle.as_ref().map(|d| d.s.id.clone());
        let servidores: Vec<crate::Servidor> = self
            .servidores
            .iter()
            .map(|s| crate::Servidor {
                id: s.id.as_str().into(),
                nombre: s.name.as_str().into(),
                siglas: siglas(&s.name).into(),
                cara: s.icon_path.as_deref().unwrap_or("").into(),
                nuevos: por.get(s.id.as_str()).copied().unwrap_or(0),
                activo: actual.as_ref() == Some(&s.id),
            })
            .collect();
        let (mut l, mut gente) = (vec![], vec![]);
        if let Some(d) = &self.detalle {
            let mut suyos: Vec<&Canal> = self.canales.values().filter(|c| c.server_id.as_ref() == Some(&d.s.id)).collect();
            suyos.sort_by(|a, b| (a.position, &a.name).cmp(&(b.position, &b.name)));
            let canal = |c: &&Canal| Fila { icono: c.icono().into(), nuevos: self.nuevos(&c.id), activo: self.canal.as_ref() == Some(&c.id), ..fila("canal", &c.id, c.nombre()) };
            let con_voces = |c: &&Canal| {
                let h = if c.voz() { huella(&c.id) } else { String::new() };
                let mut f = vec![canal(c)];
                f.extend(self.hablan.iter().filter(|(u, v)| **v == h && self.perfiles.contains_key(*u)).map(|(u, _)| Fila { detalle: "Hablando".into(), ..self.persona(u, 0, false, None) }));
                f
            };
            l.extend(suyos.iter().filter(|c| c.category_id.is_none()).flat_map(con_voces));
            for k in &d.categorias {
                let cerrada = self.guardado.plegadas.contains(&k.id);
                l.push(Fila { icono: if cerrada { "cerrada" } else { "abierta" }.into(), ..fila("titulo", &k.id, &k.name) });
                l.extend(suyos.iter().filter(|c| c.category_id.as_ref() == Some(&k.id) && (!cerrada || self.nuevos(&c.id) > 0 || self.canal.as_ref() == Some(&c.id))).flat_map(con_voces));
            }
            if d.puede("channels") {
                l.push(Fila { icono: "mas".into(), ..fila("canal", "nuevo", "Canal o categoría") });
            }
            let mut hechos = HashSet::new();
            for r in d.roles.iter().map(Some).chain([None]) {
                let mut g: Vec<Fila> = vec![];
                for m in &d.miembros {
                    let suyo = r.is_none_or(|r| d.de.iter().any(|x| x.user_id == m.user_id && x.role_id == r.id));
                    if suyo && hechos.insert(&m.user_id) {
                        g.push(Fila { corona: d.s.owner == m.user_id, ..self.persona(&m.user_id, 0, false, d.roles_de(&m.user_id).next().map(|r| r.color.as_str())) });
                    }
                }
                if !g.is_empty() {
                    g.sort_by(|a, b| b.viva.cmp(&a.viva).then_with(|| a.texto.to_lowercase().cmp(&b.texto.to_lowercase())));
                    gente.push(fila("titulo", "", &format!("{} — {}", r.map_or("Miembros", |r| &r.name), g.len())));
                    gente.append(&mut g);
                }
            }
        } else {
            let mut amigos: Vec<Fila> = vec![];
            let pedidas = self.amistades.iter().filter(|a| !a.accepted).count();
            if pedidas > 0 {
                l.push(fila("titulo", "", &format!("Solicitudes — {pedidas}")));
            }
            for a in &self.amistades {
                let o = a.otro(&self.yo.id);
                if a.accepted {
                    let dm = self.dm(o).map(|c| c.id.as_str()).unwrap_or("");
                    amigos.push(self.persona(o, self.nuevos(dm), !dm.is_empty() && self.canal.as_deref() == Some(dm), None));
                } else {
                    let mia = a.addressee == self.yo.id;
                    let t = if mia { "Quiere ser tu amigo" } else { "Solicitud enviada" };
                    l.push(Fila { tipo: "persona".into(), detalle: t.into(), solicitud: a.id.to_string().into(), extra: if mia { "mia" } else { "" }.into(), ..self.persona(o, 0, false, None) });
                }
            }
            amigos.sort_by(|a, b| b.viva.cmp(&a.viva).then_with(|| a.texto.to_lowercase().cmp(&b.texto.to_lowercase())));
            if amigos.is_empty() {
                l.push(fila("titulo", "", "Añade amigos con el botón +"));
            }
            for viva in [true, false] {
                let g: Vec<Fila> = amigos.iter().filter(|a| a.viva == viva).cloned().collect();
                if !g.is_empty() {
                    l.push(fila("titulo", "", &format!("{} — {}", if viva { "En línea" } else { "Desconectados" }, g.len())));
                    l.extend(g);
                }
            }
        }
        let titulo = self.detalle.as_ref().map_or("Amigos".to_string(), |d| d.s.name.clone());
        let (en, dm) = (self.detalle.is_some(), por.get("").copied().unwrap_or(0));
        let (yo, tono) = (self.yo.nombre().to_string(), color(&self.yo.color));
        let estado = ESTADOS[indice(&ESTADOS, &self.yo.status.as_str()) as usize].1;
        let presencia = if self.yo.status == "invisible" { "no".to_string() } else { self.yo.status.clone() };
        let (ss, sc, sg) = self.detalle.as_ref().map_or(Default::default(), |d| {
            let vivos = d.miembros.iter().filter(|m| self.linea.contains_key(&m.user_id)).count();
            (siglas(&d.s.name), d.s.icon_path.clone().unwrap_or_default(), format!("{vivos} en línea de {}", d.miembros.len()))
        });
        let mut amigos: Vec<Amigo> = self.amistades.iter().filter(|a| a.accepted).filter_map(|a| self.perfiles.get(a.otro(&self.yo.id))).map(|p| {
            let e = self.linea.get(&p.id).map_or("no", |e| e);
            Amigo { id: p.id.as_str().into(), nombre: p.nombre().into(), letra: letra(p.nombre()).into(), color: color(&p.color), cara: p.cara().into(), marco: p.frame.as_str().into(), portada: p.portada().into(), tinte: color(&p.banner_color), estado: e.into(),
                detalle: ESTADOS.iter().find(|x| x.0 == e).map_or("Desconectado", |x| x.1).into() }
        }).collect();
        amigos.sort_by_key(|a| (a.estado == "no", a.nombre.to_lowercase()));
        let vivos: Vec<_> = amigos.iter().filter(|a| a.estado != "no").collect();
        let saludo2 = match vivos.len() {
            0 if amigos.is_empty() => "Añade a tus amigos para empezar a hablar.".to_string(),
            0 => "Ahora mismo no hay nadie en línea.".into(),
            1 => format!("{} está en línea.", vivos[0].nombre),
            n => format!("{n} amigos están en línea."),
        };
        let saludo = format!("{}, {}", match chrono::Timelike::hour(&chrono::Local::now()) { 6..=13 => "Buenos días", 14..=20 => "Buenas tardes", _ => "Buenas noches" }, self.yo.nombre());
        let (mc, mm, ml) = (self.yo.cara().to_string(), self.yo.frame.clone(), letra(self.yo.nombre()));
        self.ui(move |d| {
            d.set_servidores(ModelRc::new(VecModel::from(servidores)));
            d.set_lista(ModelRc::new(VecModel::from(l)));
            d.set_miembros(ModelRc::new(VecModel::from(gente)));
            d.set_titulo_lista(titulo.into());
            d.set_en_servidor(en);
            d.set_en_amigos(!en);
            d.set_nuevos_amigos(dm);
            d.set_yo(yo.into());
            d.set_mi_cara(mc.into());
            d.set_mi_marco(mm.into());
            d.set_mi_letra(ml.into());
            d.set_mi_color(tono);
            d.set_mi_estado(estado.into());
            d.set_mi_presencia(presencia.into());
            d.set_saludo(saludo.into());
            d.set_saludo2(saludo2.into());
            d.set_amigos(ModelRc::new(VecModel::from(amigos)));
            d.set_siglas_servidor(ss.into());
            d.set_cara_servidor(sc.into());
            d.set_gente_servidor(sg.into());
        });
    }
    /// Cambia «@Nombre visible» por «@usuario», que es lo que entienden los avisos y los bots.
    fn con_menciones(&self, t: &str) -> String {
        let mut t = t.to_string();
        if !t.contains('@') {
            return t;
        }
        let mut l: Vec<&Perfil> = self.perfiles.values().filter(|p| !p.display_name.is_empty() && p.display_name.to_lowercase() != p.username).collect();
        l.sort_by_key(|p| std::cmp::Reverse(p.display_name.len()));
        for p in l {
            t = cambiar_mencion(&t, &p.display_name, &p.username);
        }
        t
    }
    fn puede_escribir(&self) -> Result<(), String> {
        let Some(c) = self.canal.as_ref().and_then(|c| self.canales.get(c)) else { return Err(String::new()) };
        match &self.detalle {
            Some(d) => {
                let mudo = d.miembros.iter().find(|m| m.user_id == self.yo.id).and_then(|m| m.muted_until.as_deref()).map(fecha).filter(|f| *f > chrono::Local::now());
                if let Some(f) = mudo {
                    return Err(format!("Estás silenciado hasta las {}", f.format("%H:%M")));
                }
                if (c.readonly || c.anuncios()) && !d.puede("messages") {
                    return Err("En este canal solo escriben los moderadores".into());
                }
                Ok(())
            }
            None => {
                let amigo = self.amistades.iter().any(|a| a.accepted && [&c.dm_a, &c.dm_b].iter().any(|x| x.as_deref() == Some(a.otro(&self.yo.id))));
                if amigo { Ok(()) } else { Err("Ya no sois amigos: no podéis escribiros".into()) }
            }
        }
    }
    pub fn titulo(&self, c: &Canal) -> String {
        match &c.server_id {
            Some(_) => c.nombre().into(),
            None => self.nombre(if c.dm_a.as_ref() == Some(&self.yo.id) { c.dm_b.as_deref() } else { c.dm_a.as_deref() }.unwrap_or("")),
        }
    }
    pub fn pintar_chat(&mut self) {
        self.pedir_fotos();
        self.pedir_vistas();
        let c = self.canal.as_ref().and_then(|c| self.canales.get(c));
        let (id, titulo, tema, icono) = c.map_or(Default::default(), |c| (c.id.clone(), self.titulo(c), c.topic.clone(), if c.server_id.is_some() { c.icono() } else { "amigos" }));
        let llamable = c.is_some_and(|c| c.server_id.is_some()) || self.puede_escribir().is_ok();
        let cara_chat = c.filter(|c| c.server_id.is_none()).map(|c| if c.dm_a.as_ref() == Some(&self.yo.id) { &c.dm_b } else { &c.dm_a }).and_then(|u| u.as_deref()).map(|u| self.persona(u, 0, false, None)).unwrap_or_default();
        let (principio, modera) = (c.is_some() && !self.hay_mas, self.detalle.as_ref().is_some_and(|d| d.puede("messages")));
        let hoy = chrono::Local::now().date_naive();
        let mut antes: Option<(&Mensaje, chrono::DateTime<chrono::Local>)> = None;
        let mut filas = Vec::with_capacity(self.mensajes.len());
        let mut fotos = Vec::with_capacity(self.mensajes.len());
        for m in &self.mensajes {
            let f = fecha(&m.created_at);
            let (cita, t) = partir(&m.content);
            let nuevo = antes.as_ref().is_none_or(|a| a.1.date_naive() != f.date_naive());
            let dia = match (hoy - f.date_naive()).num_days() {
                _ if !nuevo => String::new(),
                0 => "Hoy".into(),
                1 => "Ayer".into(),
                _ if hoy.year() == f.year() => f.format("%d/%m").to_string(),
                _ => f.format("%d/%m/%Y").to_string(),
            };
            let p = self.perfiles.get(&m.user_id);
            let tono = self.detalle.as_ref().and_then(|d| d.roles_de(&m.user_id).next().map(|r| r.color.clone())).or(p.map(|p| p.color.clone()));
            let tapado = self.bloqueados.contains(&m.user_id) && !self.destapados.contains(&m.id);
            let crudo: slint::SharedString = if tapado { "" } else { t }.into();
            let mut t = if tapado { "Mensaje de alguien a quien has bloqueado. Pulsa para verlo.".into() } else { t.to_string() };
            let foto = m.file_path.as_ref().and_then(|r| self.fotos.get(r)).cloned().flatten().filter(|_| !tapado);
            let v_url = self.enlace(m).unwrap_or_default();
            let vista = self.vistas.get(&v_url).cloned().flatten();
            let v_url: slint::SharedString = if vista.is_some() { v_url } else { String::new() }.into();
            let (v_sitio, v_titulo, v_texto): (slint::SharedString, slint::SharedString, slint::SharedString) = vista.as_ref().map_or(Default::default(), |v| (v.sitio.as_str().into(), v.titulo.as_str().into(), v.texto.as_str().into()));
            fotos.push((foto, vista.and_then(|v| v.foto)));
            let archivo = m.file_name.as_ref().filter(|_| !tapado).map_or(String::new(), |n| format!("{}{n} · {}", if !m.es_nota() { "" } else if self.sonando.is_some_and(|s| s.0 == m.id) { "⏹ " } else { "▶ " }, archivos::tamano(m.file_size.unwrap_or(0))));
            let quien = |u: &str| if m.everyone && es_todos(u) { Some(("todos".into(), u.to_string())) } else { self.perfiles.values().find(|p| p.username == u).map(|p| (p.id.clone(), p.nombre().to_string())) };
            let cola = if m.edited_at.is_some() { " <font color=\"#8b91b3\">\\(editado\\)</font>" } else { "" };
            let oculto = t.matches("||").count() > 1;
            let enorme = m.edited_at.is_none() && enorme(&t);
            let tinta = self.aspecto.tema.acento2.clone();
            let ricos = rico(&t, false, &quien, &tinta, cola);
            let visto = if oculto { rico(&t, true, &quien, &tinta, cola) } else { ricos.clone() };
            if m.edited_at.is_some() {
                t += " (editado)";
            }
            let mut grupos: Vec<Chip> = vec![];
            for r in self.reacciones.iter().filter(|r| r.message_id == m.id && !tapado) {
                let mia = r.user_id == self.yo.id;
                match grupos.iter_mut().find(|g| g.emoji == r.emoji.as_str()) {
                    Some(g) => {
                        g.n += 1;
                        g.mia |= mia;
                    }
                    None => grupos.push(Chip { emoji: r.emoji.as_str().into(), n: 1, mia }),
                }
            }
            let tarjeta = m.card.as_ref().filter(|_| m.user_id == BOT);
            let uso: slint::SharedString = tarjeta.filter(|t| !t.cmd.is_empty()).map_or(String::new(), |t| format!("{} ha usado /{}", self.nombre(&t.by), t.cmd)).into();
            let botones: Vec<crate::BotonBot> = tarjeta.map_or(vec![], |t| t.buttons.iter().map(|b| crate::BotonBot { id: b.id.as_str().into(), texto: b.t.as_str().into(), color: b.c.as_str().into(), apagado: b.off }).collect());
            let cita_id: slint::SharedString = cita.map_or(String::new(), |c| c.to_string()).into();
            let (autor_id, mio, corte): (slint::SharedString, bool, bool) = (m.user_id.as_str().into(), m.user_id == self.yo.id, self.primer_nuevo == Some(m.id));
            let archivo: slint::SharedString = archivo.into();
            let gif: slint::SharedString = m.file_path.as_deref().filter(|_| m.file_type.as_deref() == Some("image/gif")).unwrap_or("").into();
            let id: slint::SharedString = m.id.to_string().into();
            let autor: slint::SharedString = self.nombre(&m.user_id).into();
            let letra: slint::SharedString = letra(&self.nombre(&m.user_id)).into();
            let tono: Color = color(tono.as_deref().unwrap_or(""));
            let hora: slint::SharedString = f.format("%H:%M").to_string().into();
            let texto: slint::SharedString = t.into();
            let cita: slint::SharedString = cita.map_or(String::new(), |c| self.mensajes.iter().find(|x| x.id == c).map_or("Mensaje anterior".into(), |x| format!("{}: {}", self.nombre(&x.user_id), resumen(x)))).into();
            let dia: slint::SharedString = dia.into();
            let seguido: bool = !nuevo && uso.is_empty() && cita.is_empty() && antes.as_ref().is_some_and(|a| a.0.user_id == m.user_id && (f - a.1).num_minutes() < 5);
            let nombrado: bool = m.user_id != self.yo.id && (m.everyone || nombra(partir(&m.content).1, &self.yo.username));
            let fijado: bool = m.pinned;
            let cara: slint::SharedString = self.perfiles.get(&m.user_id).map_or("", |p| p.cara()).into();
            let marco: slint::SharedString = self.perfiles.get(&m.user_id).map_or("", |p| &p.frame).into();
            let nota: bool = m.es_nota() && !tapado;
            let ruta: slint::SharedString = if nota && m.file_size.unwrap_or(0) < 1_500_000 { m.file_path.as_deref().unwrap_or("") } else { "" }.into();
            let bot: bool = self.perfiles.get(&m.user_id).is_some_and(|p| p.is_bot);
            filas.push(move |foto, v_foto| crate::Mensaje { v_url, v_sitio, v_titulo, v_texto, v_foto, archivo, gif, id, autor, letra, color: tono, hora, texto, cita, cita_id, autor_id, mio, corte, tapado, crudo, uso, dia, reacciones: ModelRc::new(VecModel::from(grupos)), botones: ModelRc::new(VecModel::from(botones)), seguido, nombrado, fijado, bot, cara, marco, nota, ruta, foto, rico: ricos, visto, oculto, enorme });
            antes = Some((m, f));
        }
        let (puede, pista) = match self.puede_escribir() {
            Ok(()) => (true, format!("Mensaje para {titulo}")),
            Err(e) => (false, e),
        };
        let silenciado = self.guardado.silenciados.contains(&id);
        let todos = self.detalle.as_ref().filter(|d| d.s.everyone_open || d.puede("messages")).map(|_| Fila { tipo: "persona".into(), texto: "Avisar a todo el canal".into(), detalle: "todos".into(), icono: "@".into(), color: color(&self.aspecto.tema.acento), viva: true, ..Default::default() });
        let gente: Vec<Fila> = match (&self.detalle, c) {
            (Some(d), _) => d.miembros.iter().map(|m| m.user_id.as_str()).collect(),
            (None, Some(c)) => [&c.dm_a, &c.dm_b].into_iter().flatten().map(|u| u.as_str()).collect(),
            _ => vec![],
        }.into_iter().filter(|u| *u != self.yo.id).filter_map(|u| Some(Fila { detalle: self.perfiles.get(u)?.username.as_str().into(), ..self.persona(u, 0, false, None) })).chain(todos).collect();
        let resp = self.respuesta.and_then(|r| self.mensajes.iter().find(|m| m.id == r)).map_or(String::new(), |m| format!("Respondes a {}: {}", self.nombre(&m.user_id), resumen(m)));
        self.ui(move |d| {
            let filas: Vec<crate::Mensaje> = filas.into_iter().zip(fotos).map(|(f, i)| f(i.0.map(slint::Image::from_rgba8).unwrap_or_default(), i.1.map(slint::Image::from_rgba8).unwrap_or_default())).collect();
            poner_mensajes(d, filas);
            d.set_principio(principio);
            d.set_modera(modera);
            d.set_cara_chat(cara_chat);
            d.set_titulo(titulo.into());
            d.set_tema(tema.into());
            d.set_icono_canal(icono.into());
            d.set_puede_escribir(puede);
            d.set_pista(pista.into());
            d.set_respondiendo(resp.into());
            d.set_canal(id.into());
            d.set_puede_llamar(llamable);
            d.set_silenciado(silenciado);
            d.set_gente(ModelRc::new(VecModel::from(gente)));
        });
        self.pintar_escribiendo();
    }
    fn pintar_escribiendo(&self) {
        let q: Vec<&str> = self.escribiendo.keys().map(|k| k.as_str()).collect();
        let t = match q.len() {
            0 => String::new(),
            1 => format!("{} está escribiendo…", q[0]),
            2 | 3 => format!("{} están escribiendo…", q.join(", ")),
            _ => "Varias personas están escribiendo…".into(),
        };
        self.ui(move |d| d.set_escribiendo(t.into()));
    }

    fn dialogo(&self, titulo: &str, pestanas: Vec<&'static str>, pestana: usize, campos: Vec<C>) {
        let t = titulo.to_string();
        let bus = self.bus.clone();
        *self.seccion.lock().unwrap() = pestanas.get(pestana).copied().unwrap_or("");
        self.ui(move |d| {
            let campos: Vec<Campo> = campos
                .into_iter()
                .map(|c| Campo {
                    tipo: c.0.into(),
                    id: c.1.into(),
                    texto: c.2.into(),
                    valor: c.3.into(),
                    marcado: c.4,
                    opciones: ModelRc::new(VecModel::from(c.5.into_iter().map(Into::into).collect::<Vec<slint::SharedString>>())),
                    indice: c.6,
                })
                .collect();
            bus.empezar_formulario(&campos);
            d.set_lateral(t == "Personalizar");
            d.set_dialogo_titulo(t.into());
            d.set_pestanas(ModelRc::new(VecModel::from(pestanas.into_iter().map(Into::into).collect::<Vec<slint::SharedString>>())));
            d.set_pestana(pestana as i32);
            d.set_campos(ModelRc::new(VecModel::from(campos)));
            d.set_dialogo(true);
        });
    }
    fn mios(&self, seccion: &str, campos: Vec<C>) {
        self.dialogo("Tus ajustes", MIOS.to_vec(), MIOS.iter().position(|x| *x == seccion).unwrap_or(0), campos);
    }
    fn pestanas(&self) -> Vec<&'static str> {
        let Some(d) = &self.detalle else { return vec![] };
        [("", "General"), ("channels", "Canales"), ("roles", "Rangos"), ("", "Miembros"), ("server", "Bot"), ("server", "Bots"), ("server", "Registro"), ("ban", "Baneados")].into_iter().filter(|(p, _)| p.is_empty() || d.puede(p)).map(|x| x.1).collect()
    }
    fn dentro_de(&self, seccion: &str, titulo: &str, campos: Vec<C>) {
        let p = self.pestanas();
        let i = p.iter().position(|x| *x == seccion).unwrap_or(0);
        self.dialogo(titulo, p, i, campos);
    }
    async fn abrir_seccion(&mut self, s: &str) -> Res<()> {
        match s {
            "Mi perfil" => self.mi_perfil(),
            "Apariencia" => {
                *self.seccion.lock().unwrap() = MIOS[1];
                self.personalizar();
            }
            "Voz y micrófono" => return self.ajustes_voz().await,
            "Sonidos y avisos" => self.ajustes_avisos(),
            _ => {
                if !self.ajustes_de_red(s).await? {
                    self.ajustes(s);
                }
            }
        }
        Ok(())
    }
    fn ajustes_avisos(&self) {
        self.mios("Sonidos y avisos", vec![c("titulo", "", "Sonidos"), lista("estilo", "Estilo", &ESTILOS, &self.guardado.sonido.estilo.as_str()), lista("fuerza", "Volumen", &VOLUMEN, &self.guardado.sonido.volumen),
            c("titulo", "", "Al encender"), con(casilla("solo", sistema::AL_ARRANCAR, sistema::arranca_solo()), sistema::COMO_CERRAR), c("boton", "avisos-guardar", "Guardar y escuchar")]);
    }
    fn cerrar_dialogo(&self) {
        self.ui(|d| d.set_dialogo(false));
    }
    async fn unirse(&mut self, t: &str) -> Res<()> {
        let c = nucleo::codigo_invitacion(t).ok_or_else(|| Fallo("Ese enlace de invitación no es válido".into()))?;
        let s = self.api.rpc("join_server", json!({"code": c})).await?;
        self.indice().await?;
        self.cerrar_dialogo();
        self.entrar_servidor(s.as_str().unwrap_or_default()).await
    }
    async fn entrar_servidor(&mut self, id: &str) -> Res<()> {
        self.abrir_servidor(id).await?;
        let primero = self.canales.values().filter(|c| c.server_id.as_deref() == Some(id) && !c.voz()).min_by_key(|c| c.position).map(|c| c.id.clone());
        match primero {
            Some(c) => self.ir(&c).await,
            None => {
                self.cerrar_chat();
                self.pintar();
                Ok(())
            }
        }
    }
    async fn recargar(&mut self) -> Res<()> {
        self.indice().await?;
        if let Some(id) = self.detalle.as_ref().map(|d| d.s.id.clone()) {
            self.abrir_servidor(&id).await?;
        }
        if self.canal.as_ref().is_some_and(|c| !self.canales.contains_key(c)) {
            self.cerrar_chat();
        }
        self.pintar();
        self.revisar_llamada().await
    }

    fn ajustes(&self, pestana: &str) {
        let Some(d) = &self.detalle else { return };
        let p = self.pestanas();
        let i = p.iter().position(|x| *x == pestana).unwrap_or(0);
        let mut l = vec![];
        match p[i] {
            "Canales" => {
                l.push(par(&[("nuevo:canal", "Crear canal"), ("nuevo:categoria", "Crear categoría")]));
                let mut suyos: Vec<&Canal> = self.canales.values().filter(|c| c.server_id.as_ref() == Some(&d.s.id)).collect();
                suyos.sort_by_key(|c| c.position);
                let de = |k: Option<&String>| suyos.iter().filter(|x| x.category_id.as_ref().filter(|y| d.categorias.iter().any(|z| &z.id == *y)) == k).map(|x| {
                    let detalle = [x.anuncios().then_some("Anuncios"), x.private.then_some("Privado"), x.readonly.then_some("Solo lectura")].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                    fila(format!("canal:{}", x.id), x.nombre(), &detalle, &[if x.voz() { "voz" } else if x.anuncios() { "altavoz" } else { "" }])
                }).collect::<Vec<_>>();
                l.extend(de(None));
                for (i, k) in d.categorias.iter().enumerate() {
                    let subir = if i > 0 { format!("categoria-subir:{}", k.id) } else { String::new() };
                    l.push(fila(format!("categoria:{}", k.id), &k.name, "Categoría", &["categoria", &subir]));
                    l.extend(de(Some(&k.id)));
                }
            }
            "Rangos" => {
                l.push(c("boton", "rol-nuevo", "Crear rango"));
                l.push(c("nota", "", "El de arriba manda más. Solo puedes tocar los que están por debajo del tuyo."));
                l.extend(d.roles.iter().map(|r| {
                    let n = d.de.iter().filter(|x| x.role_id == r.id).count();
                    let suyo = r.position < d.rango(&d.yo);
                    fila(if suyo { format!("rol:{}", r.id) } else { String::new() }, &r.name, &format!("{} · posición {}", if n == 1 { "1 persona".into() } else { format!("{n} personas") }, r.position), &["punto", &r.color])
                }));
            }
            "Miembros" => {
                l.push(c("nota", "", format!("{} personas. Pulsa en una para ver su ficha, darle rangos o moderarla.", d.miembros.len())));
                l.extend(d.miembros.iter().map(|m| self.persona_fila(format!("miembro:{}", m.user_id), &m.user_id, &d.roles_de(&m.user_id).map(|r| r.name.clone()).collect::<Vec<_>>().join(", "))));
            }
            _ => {
                l.push(C("cara".into(), if d.puede("server") { "servidor" } else { "" }.into(), siglas(&d.s.name), d.s.icon_path.clone().unwrap_or_default(), false, vec![String::new(), "#7c5cff".into(), "#eef0ff".into(), String::new()], 0));
                if d.puede("server") {
                    l.push(par(if d.s.icon_path.is_some() { &[("foto-elegir:servidor", "Cambiar el icono"), ("foto-quitar:servidor", "Quitar el icono")] } else { &[("foto-elegir:servidor", "Cambiar el icono")] }));
                    l.push(texto("nombre", "Nombre", &d.s.name));
                    l.push(texto("desc", "Descripción", &d.s.description));
                    l.push(c("titulo", "", "Permisos de todos"));
                    l.push(con(casilla("abierto", "Cualquier miembro puede invitar", d.s.invites_open), "Si lo quitas, solo invitan quienes tengan permiso."));
                    l.push(con(casilla("todos", "Cualquier miembro puede mencionar a @todos", d.s.everyone_open), "Avisa a todo el canal a la vez."));
                    l.push(c("boton", "servidor-guardar", "Guardar cambios"));
                } else if !d.s.description.is_empty() {
                    l.push(c("nota", "", &d.s.description));
                }
                l.push(c("titulo", "", "Invitaciones"));
                l.push(fila("abrir:invitar", "Invitar a gente", "Crea un enlace y pásaselo a quien quieras", &["invitar"]));
                if d.puede("server") {
                    l.push(fila("enlace-anular", "Anular el enlace permanente", "El que ya hayas compartido dejará de valer", &["candado"]));
                }
                l.push(c("titulo", "", "Zona peligrosa"));
                l.push(if d.s.owner == d.yo { c("peligro", "confirmar:servidor-borrar", "Borrar servidor") } else { c("peligro", "confirmar:servidor-salir", "Salir del servidor") });
            }
        }
        self.dialogo(&format!("Ajustes de {}", d.s.name), p, i, l);
    }
    async fn editar_bot(&mut self, id: &str) -> Res<()> {
        let b: Vec<Value> = self.api.leer("bots", &[("id", &format!("eq.{id}")), ("select", "ai,persona,commands")]).await?;
        let b = b.into_iter().next().ok_or_else(|| Fallo("Ese bot ya no existe".into()))?;
        self.traer_perfiles([id.to_string()]).await?;
        let p = self.perfiles.get(id).cloned().unwrap_or_default();
        self.dentro_de("Bots", &format!("Bot @{}", p.username), vec![
            texto("nombre", "Nombre visible", p.nombre()),
            area("ordenes", "Órdenes, una por línea: !hola = ¡Hola, {usuario}!", b["commands"].as_str().unwrap_or("")),
            casilla("ia", &format!("Contestar con IA cuando mencionen a @{}", p.username), b["ai"] == true),
            area("persona", "Personalidad: cómo es, cómo habla y de qué sabe", b["persona"].as_str().unwrap_or("")),
            c("boton", format!("bot-cambiar:{id}"), "Guardar"),
            c("flojo", format!("bot-token:{id}"), "Copiar un token nuevo para programarlo"),
            c("peligro", format!("confirmar:bot-borrar:{id}"), "Borrar bot"),
        ]);
        Ok(())
    }
    async fn ajustes_de_red(&mut self, pestana: &str) -> Res<bool> {
        let Some(d) = &self.detalle else { return Ok(true) };
        let f = format!("eq.{}", d.s.id);
        let mut l = vec![];
        match pestana {
            "Bot" if d.puede("server") => {
                let b: Vec<Value> = self.api.leer("bot_settings", &[("server_id", &f)]).await?;
                let b = b.into_iter().next().unwrap_or_default();
                l.push(con(casilla("moderar", "Moderar los mensajes", b["moderate"].as_bool().unwrap_or(false)), "Borra insultos, spam y estafas. A los 2 avisos silencia 10 minutos, a los 3 una hora y a los 4 banea."));
                l.push(con(casilla("responder", "Responder dudas", b["answer"].as_bool().unwrap_or(false)), "Contesta con IA a quien escriba @RespawnIA."));
                l.push(con(casilla("niveles", "Niveles", b["levels"].as_bool().unwrap_or(false)), "Da experiencia por hablar."));
                l.push(con(casilla("bienvenida", "Dar la bienvenida", b["welcome"].as_bool().unwrap_or(false)), "Saluda a quien entre, en el canal que se llame «bienvenida»."));
                l.push(c("nota", "", "Escribe / en cualquier canal para ver todos sus comandos."));
                l.push(C("area".into(), "normas".into(), "Normas del servidor (el bot las usa para responder)".into(), b["rules"].as_str().unwrap_or("").into(), false, vec![], 0));
                l.push(c("boton", "bot-guardar", "Guardar"));
            }
            "Bots" if d.puede("server") => {
                let b: Vec<Value> = self.api.leer("bots", &[("server_id", &f), ("select", "id"), ("order", "created_at")]).await?;
                let ids: Vec<String> = b.iter().filter_map(|x| x["id"].as_str().map(Into::into)).collect();
                self.traer_perfiles(ids.clone()).await?;
                l.push(c("nota", "", "Crea tus propios bots: con órdenes, con IA y con la personalidad que quieras, o prográmalos tú con su token."));
                l.extend(ids.iter().map(|b| self.persona_fila(format!("bot:{b}"), b, "Bot")));
                l.push(c("titulo", "", "Crear un bot"));
                l.push(texto("usuario", "Su nombre de usuario", ""));
                l.push(c("boton", "bot-crear", "Crear bot"));
            }
            "Registro" if d.puede("server") => {
                let r: Vec<Value> = self.api.leer("audit", &[("server_id", &f), ("order", "id.desc"), ("limit", "60")]).await?;
                let ids: Vec<String> = r.iter().filter_map(|x| x["actor"].as_str().map(Into::into)).collect();
                self.traer_perfiles(ids).await?;
                for x in &r {
                    let quien = x["actor"].as_str().map_or("RespawnIA".into(), |a| self.nombre(a));
                    let t = format!("{quien}: {} {}", x["action"].as_str().unwrap_or(""), x["target"].as_str().unwrap_or(""));
                    l.push(fila("", t, &fecha(x["at"].as_str().unwrap_or("")).format("%d/%m %H:%M").to_string(), &["registro"]));
                }
                if r.is_empty() {
                    l.push(c("nota", "", "Todavía no hay nada."));
                }
            }
            "Baneados" if d.puede("ban") => {
                let b: Vec<Value> = self.api.leer("bans", &[("server_id", &f)]).await?;
                let ids: Vec<String> = b.iter().filter_map(|x| x["user_id"].as_str().map(Into::into)).collect();
                self.traer_perfiles(ids.clone()).await?;
                l.extend(ids.iter().map(|u| self.persona_fila(format!("desbanear:{u}"), u, "Pulsa para quitarle el ban")));
                if ids.is_empty() {
                    l.push(c("nota", "", "Nadie está baneado."));
                }
            }
            _ => return Ok(false),
        }
        let Some(d) = &self.detalle else { return Ok(true) };
        let p = self.pestanas();
        let i = p.iter().position(|x| *x == pestana).unwrap_or(0);
        self.dialogo(&format!("Ajustes de {}", d.s.name), p, i, l);
        Ok(true)
    }
    fn editar_canal(&self, id: &str) {
        let (Some(d), Some(x)) = (&self.detalle, self.canales.get(id)) else { return };
        let mut cats = vec![(None, "Sin categoría")];
        cats.extend(d.categorias.iter().map(|k| (Some(k.id.clone()), k.name.as_str())));
        let mut l = vec![texto("nombre", "Nombre", x.nombre()), lista("tipo", "Tipo de canal", &TIPOS, &if x.voz() { "voz" } else if x.anuncios() { "anuncios" } else { "texto" }),
            texto("tema", "Tema", &x.topic), lista("cat", "Categoría", &cats, &x.category_id), texto("orden", "Orden (el menor va antes)", &x.position.to_string()),
            lista("lento", "Modo lento", &LENTO, &x.slowmode), c("titulo", "", "Quién puede entrar y escribir"), con(casilla("lectura", "Solo lectura", x.readonly), "Solo escriben los moderadores."), con(casilla("privado", "Canal privado", x.private), "Solo lo ven los rangos que marques aquí debajo.")];
        l.extend(d.roles.iter().map(|r| casilla(format!("r:{}", r.id), &r.name, d.permitidos.iter().any(|p| p.channel_id == x.id && p.role_id == r.id))));
        l.push(c("boton", format!("canal-guardar:{id}"), "Guardar"));
        l.push(c("peligro", format!("confirmar:canal-borrar:{id}"), "Borrar canal"));
        self.dentro_de("Canales", "Canal", l);
    }
    fn editar_rol(&self, id: &str) {
        let Some(d) = &self.detalle else { return };
        let Some(r) = d.roles.iter().find(|r| r.id == id) else { return };
        let mut l = vec![texto("nombre", "Nombre", &r.name), tinte("color", "Color", &r.color), texto("rango", "Posición: de 1 a 999, el mayor manda más", &r.position.to_string()), c("titulo", "", "Permisos")];
        l.extend(PERMISOS.iter().filter(|p| d.puede(p.0)).map(|p| casilla(format!("p_{}", p.0), p.1, r.tiene(p.0))));
        l.push(c("boton", format!("rol-guardar:{id}"), "Guardar"));
        l.push(c("peligro", format!("confirmar:rol-borrar:{id}"), "Borrar rango"));
        self.dentro_de("Rangos", "Rango", l);
    }
    fn retrato(&self, p: &Perfil, id: &str) -> C {
        C("cara".into(), id.into(), letra(p.nombre()), p.cara().into(), false, vec![p.portada().into(), p.banner_color.clone(), p.color.clone(), p.frame.clone(), if id.is_empty() { self.linea.get(&p.id).map_or("no", |e| e).into() } else { String::new() }], 0)
    }
    async fn ver_ficha(&mut self, u: &str) -> Res<()> {
        if !self.perfiles.is_empty() {
            let p: Vec<Perfil> = self.api.leer("profiles", &[("id", &format!("eq.{u}"))]).await?;
            self.perfiles.extend(p.into_iter().map(|p| (p.id.clone(), p)));
        }
        self.ficha(u);
        Ok(())
    }
    fn persona_fila(&self, id: String, u: &str, detalle: &str) -> C {
        let p = self.perfiles.get(u).cloned().unwrap_or_default();
        fila(id, self.nombre(u), detalle, &["cara", p.cara(), &letra(p.nombre()), &p.color])
    }
    fn mi_perfil(&self) {
        let y = &self.yo;
        let mut l = vec![self.retrato(y, "yo"), par(&[("foto-elegir:avatar", "Cambiar foto"), ("foto-elegir:portada", "Cambiar portada")])];
        let quitar: Vec<_> = [(y.avatar_path.is_some(), ("foto-quitar:avatar", "Quitar la foto")), (y.banner_path.is_some(), ("foto-quitar:portada", "Quitar la portada"))].into_iter().filter(|x| x.0).map(|x| x.1).collect();
        if !quitar.is_empty() {
            l.push(par(&quitar));
        }
        l.extend([texto("mote", "Nombre visible", &y.display_name), area("bio", "Sobre ti", &y.bio), lista("estado", "Estado", &ESTADOS, &y.status.as_str()), c("titulo", "", "Estilo"), lista("marco", "Marco de la foto", &MARCOS, &y.frame.as_str()),
            tinte("color", "Color de tu nombre", &y.color), tinte("portada", "Color de la portada", &y.banner_color), c("boton", "yo-guardar", "Guardar cambios"), c("peligro", "salir", "Cerrar sesión")]);
        self.mios("Mi perfil", l);
    }
    async fn poner_retrato(&mut self, que: &str, nueva: Option<PathBuf>, encuadre: (f32, f32, f32)) -> Res<()> {
        let servidor = que == "servidor";
        let (w, h) = if que == "portada" { (960, 320) } else { (256, 256) };
        let ruta = match nueva {
            None => None,
            Some(p) => {
                self.avisar("Subiendo la imagen…");
                let (e, b) = tokio::task::spawn_blocking(move || caras::preparar(&p, w, h, encuadre)).await.map_err(|_| Fallo("No se pudo leer esa imagen".into()))??;
                let r = format!("{}/{que}-{}.{e}", self.yo.id, chrono::Utc::now().timestamp_millis());
                self.api.subir("perfiles", &r, &format!("image/{e}"), b).await?;
                Some(r)
            }
        };
        let vieja = if servidor {
            let Some(d) = &self.detalle else { return Ok(()) };
            let (id, v) = (d.s.id.clone(), d.s.icon_path.clone());
            let _: Vec<Value> = self.api.cambiar("servers", &[("id", &format!("eq.{id}"))], json!({"icon_path": ruta})).await?;
            self.recargar().await?;
            self.ajustes("General");
            v
        } else {
            let campo = if que == "portada" { "banner_path" } else { "avatar_path" };
            let v = if que == "portada" { self.yo.banner_path.clone() } else { self.yo.avatar_path.clone() };
            let mut f = serde_json::Map::new();
            f.insert(campo.into(), json!(ruta));
            let p: Vec<Perfil> = self.api.cambiar("profiles", &[("id", &format!("eq.{}", self.yo.id))], Value::Object(f)).await?;
            if let Some(p) = p.into_iter().next() {
                self.perfiles.insert(p.id.clone(), p.clone());
                self.yo = p;
            }
            self.pintar();
            self.mi_perfil();
            v
        };
        if let Some(v) = vieja.filter(|v| v.starts_with(&self.yo.id)) {
            let _ = self.api.quitar_archivos("perfiles", &[&v]).await;
        }
        self.avisar("Imagen cambiada");
        Ok(())
    }
    fn pintar_nota(&self) {
        let (id, p, t, suena) = match (self.sonando, self.en_pausa) {
            (Some((id, desde, total)), _) => (id, desde.elapsed().as_secs_f32() / total, desde.elapsed().as_secs_f32().min(total), true),
            (None, Some((id, p))) => (id, p, -1.0, false),
            _ => (0, 0.0, 0.0, false),
        };
        self.ui(move |d| {
            d.set_nota_id(if id == 0 { "".into() } else { id.to_string().into() });
            d.set_nota_p(p.clamp(0.0, 1.0));
            if t >= 0.0 {
                d.set_nota_t(caras::tiempo(t).into());
            }
            d.set_nota_suena(suena);
        });
    }
    pub fn latido_nota(&mut self) {
        let Some((_, desde, total)) = self.sonando else { return };
        if desde.elapsed().as_secs_f32() >= total {
            self.sonando = None;
            self.pintar_chat();
        }
        self.pintar_nota();
    }
    fn tocar_nota(&self, id: i64, desde: f32) {
        let Some(m) = self.mensajes.iter().find(|m| m.id == id) else { return };
        let (api, bus, r) = (self.api.clone(), self.bus.clone(), m.file_path.clone().unwrap_or_default());
        tokio::spawn(async move {
            match api.bajar("archivos", &r, 15 << 20).await {
                Ok(b) => {
                    let x = tokio::task::spawn_blocking(move || voz::notas::leer(&b)).await.ok().flatten();
                    bus.enviar(Accion::Nota(id, desde, x));
                }
                Err(e) => bus.enviar(Accion::Aviso(e.0)),
            }
        });
    }
    fn ficha(&self, u: &str) {
        let Some(p) = self.perfiles.get(u) else { return };
        let mut l = vec![self.retrato(p, ""), C("ficha".into(), "".into(), p.nombre().into(), format!("@{}", p.username), false, vec![p.bio.clone(), p.color.clone()], 0)];
        if u != self.yo.id && self.llamada.is_some() {
            let mut b = barra("volumen", "Volumen en las llamadas (%)", 0, 400, self.guardado.volumenes.get(u).copied().unwrap_or(100));
            (b.4, b.5) = (true, vec![format!("volumen:{u}")]);
            l.push(b);
        }
        if u != self.yo.id && self.canal.is_some() && self.puede_escribir().is_ok() {
            l.push(c("flojo", format!("mencionar:{u}"), format!("Mencionar a {}", p.nombre())));
        }
        if u != self.yo.id {
            if self.bloqueados.contains(u) {
                l.push(c("flojo", format!("desbloquear:{u}"), "Desbloquear"));
            } else {
                match self.amistades.iter().find(|a| a.otro(&self.yo.id) == u) {
                    None => l.push(c("boton", format!("pedir:{u}"), "Añadir amigo")),
                    Some(a) if a.accepted => {
                        l.push(C("par".into(), "".into(), "".into(), "".into(), false, [format!("dm:{u}"), "Enviar mensaje".into(), format!("confirmar:quitar:{}", a.id), "Quitar amigo".into()].into(), 0));
                        l.push(c("flojo", format!("llamar:{u}"), "Llamar"));
                    }
                    Some(a) if a.addressee == self.yo.id => {
                        l.push(c("boton", format!("aceptar:{}", a.id), "Aceptar solicitud"));
                        l.push(c("flojo", format!("quitar:{}", a.id), "Rechazar"));
                    }
                    Some(a) => l.push(c("flojo", format!("quitar:{}", a.id), "Cancelar solicitud")),
                }
                l.push(c("flojo", format!("confirmar:bloquear:{u}"), "Bloquear"));
            }
        }
        if let Some(d) = self.detalle.as_ref().filter(|d| d.miembros.iter().any(|m| m.user_id == u)) {
            let debajo = u != self.yo.id && d.rango(u) < d.rango(&d.yo);
            let suyos: Vec<&Rol> = d.roles.iter().filter(|r| d.puede("roles") && r.position < d.rango(&d.yo)).collect();
            if !suyos.is_empty() {
                l.push(c("titulo", "", "Rangos"));
                l.extend(suyos.iter().map(|r| casilla(format!("r:{}", r.id), &r.name, d.roles_de(u).any(|x| x.id == r.id))));
                l.push(c("boton", format!("rangos:{u}"), "Guardar rangos"));
            }
            if debajo && d.puede("mute") {
                l.push(c("titulo", "", "Moderar"));
                l.push(c("flojo", format!("silenciar:10:{u}"), "Silenciar 10 minutos"));
                l.push(c("flojo", format!("silenciar:60:{u}"), "Silenciar 1 hora"));
                l.push(c("flojo", format!("silenciar:1440:{u}"), "Silenciar 1 día"));
                l.push(c("flojo", format!("silenciar:0:{u}"), "Quitar silencio"));
            }
            if debajo && d.puede("kick") {
                l.push(c("peligro", format!("confirmar:expulsar:{u}"), "Expulsar"));
            }
            if debajo && d.puede("ban") {
                l.push(c("peligro", format!("confirmar:banear:{u}"), "Banear"));
            }
        }
        self.dialogo(if self.detalle.is_some() { "Miembro" } else { "Perfil" }, vec![], 0, l);
    }

    async fn pulsar(&mut self, id: &str, v: &Valores) -> Res<()> {
        let (orden, x) = id.split_once(':').unwrap_or((id, ""));
        let sid = self.detalle.as_ref().map(|d| d.s.id.clone()).unwrap_or_default();
        let igual = format!("eq.{x}");
        let del = format!("eq.{sid}");
        let nada = |_: Vec<Value>| ();
        match orden {
            "ajustes" => {
                return self.abrir_seccion(x).await;
            }
            "nuevo" => {
                let s = *self.seccion.lock().unwrap();
                Box::pin(self.pulsar(&format!("abrir:{x}"), v)).await?;
                *self.seccion.lock().unwrap() = s;
                return Ok(());
            }
            "confirmar" => {
                let s = *self.seccion.lock().unwrap();
                self.dialogo("¿Seguro?", vec![], 0, vec![c("nota", "", "Esto no se puede deshacer."), c("peligro", x, "Sí, continuar")]);
                *self.seccion.lock().unwrap() = s;
                return Ok(());
            }
            "abrir" => {
                match x {
                    "tema" => {
                        *self.seccion.lock().unwrap() = "";
                        self.personalizar();
                    }
                    "voz" => return self.ajustes_voz().await,
                    "compartir" => self.dialogo("Compartir pantalla", vec![], 0, vec![lista("calidad", "Calidad", &CALIDADES, &if self.guardado.calidad.is_empty() { "1080p30" } else { self.guardado.calidad.as_str() }),
                        lista("prioridad", "Dar prioridad a", &[(false, "Fluidez (juegos y vídeos)"), (true, "Nitidez (texto y programas)")], &self.guardado.nitidez),
                        c("nota", "", "La imagen nunca supera la resolución de tu monitor. Más calidad gasta más procesador y más subida por cada persona que te vea; si no llega, bajan solos los fotogramas."), c("boton", "compartir", "Compartir mi pantalla")]),
                    "avisos" => self.ajustes_avisos(),
                    "ir" => self.saltador(),
                    "chat" => {
                        let Some(id) = self.canal.clone() else { return Ok(()) };
                        let mudo = self.guardado.silenciados.contains(&id);
                        self.dialogo("Chat", vec![], 0, vec![texto("busca", "Buscar en este chat", ""), c("boton", "buscar-mensajes", "Buscar"), c("flojo", "fijados", "Mensajes fijados"),
                            c("flojo", format!("mudo:{id}"), if mudo { "Volver a avisar de este chat" } else { "Silenciar este chat" })]);
                    }
                    "servidores" => self.dialogo("Servidores", vec![], 0, vec![texto("nombre", "Nombre del servidor nuevo", ""), c("boton", "servidor-crear", "Crear servidor"),
                        texto("enlace", "O pega un enlace de invitación", ""), c("boton", "unirse", "Unirme")]),
                    "amigo" => self.dialogo("Añadir amigo", vec![], 0, vec![texto("usuario", "Su nombre de usuario", ""), c("boton", "buscar", "Enviar solicitud")]),
                    "categoria" => self.dialogo("Crear categoría", vec![], 0, vec![texto("nombre", "Nombre", ""), c("boton", "categoria-crear", "Crear")]),
                    "crear" => self.dialogo("Crear", vec![], 0, vec![c("boton", "abrir:canal", "Canal de texto"), c("boton", "abrir:canal-voz", "Canal de voz"), c("flojo", "abrir:categoria", "Categoría")]),
                    "canal" | "canal-voz" => self.dialogo("Crear canal", vec![], 0, vec![texto("nombre", "Nombre", ""), lista("tipo", "Tipo de canal", &TIPOS, &if x == "canal-voz" { "voz" } else { "texto" }), casilla("privado", "Privado", false), c("boton", "canal-crear", "Crear")]),
                    "invitar" => self.dialogo("Invitar", vec![], 0, vec![lista("caduca", "Caduca en", &CADUCA, &168), lista("usos", "Usos", &USOS, &0), c("boton", "invitar", "Crear enlace y copiarlo")]),
                    _ => self.mi_perfil(),
                }
                return Ok(());
            }
            "canal" => return Ok(self.editar_canal(x)),
            "rol" => return Ok(self.editar_rol(x)),
            "miembro" => return self.ver_ficha(x).await,
            "categoria" => {
                let n = self.detalle.as_ref().and_then(|d| d.categorias.iter().find(|k| k.id == x)).map(|k| k.name.clone()).unwrap_or_default();
                self.dentro_de("Canales", "Categoría", vec![texto("nombre", "Nombre", &n), c("boton", format!("categoria-guardar:{x}"), "Guardar"), c("peligro", format!("confirmar:categoria-borrar:{x}"), "Borrar (sus canales se quedan)")]);
                return Ok(());
            }
            "unirse" => return self.unirse(valor(v, "enlace")).await,
            "aceptar-invitacion" => return self.unirse(&format!("{WEB}?invitacion={x}")).await,
            "saltar" => return self.saltar(x.parse().unwrap_or(0)).await,
            "bot-pulsa" => return self.pulsar_bot(x, None).await,
            "bot-form" => {
                let r: serde_json::Map<String, Value> = v.iter().filter_map(|(k, t)| Some((k.strip_prefix("f:")?.to_string(), json!(t.trim())))).collect();
                return self.pulsar_bot(x, Some(Value::Object(r))).await;
            }
            "plegar" => {
                if !self.guardado.plegadas.remove(x) {
                    self.guardado.plegadas.insert(x.into());
                }
                self.guardar();
                return Ok(self.pintar_lateral());
            }
            "editar-ultimo" => {
                let u = self.mensajes.iter().rev().find(|m| m.user_id == self.yo.id && !partir(&m.content).1.is_empty()).map(|m| m.id.to_string());
                return Ok(self.ui(move |d| d.set_editando(u.unwrap_or_default().into())));
            }
            "captura" => {
                let bus = self.bus.clone();
                let esconder = |bus: &Bus, si: bool| drop(bus.ventana.upgrade_in_event_loop(move |v| v.window().set_minimized(si && !cfg!(feature = "prueba"))));
                esconder(&bus, true);
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(350)).await;
                    let f = tokio::task::spawn_blocking(archivos::captura).await.ok().flatten();
                    esconder(&bus, false);
                    bus.enviar(f.map_or(Accion::Aviso("No se pudo capturar la pantalla".into()), |p| Accion::Adjuntos(vec![p])));
                });
                return Ok(());
            }
            "enlace-anular" => {
                self.api.rpc("new_invite", json!({"s": sid})).await?;
                self.avisar("El enlace permanente anterior ya no sirve");
                return Ok(());
            }
            "categoria-subir" => {
                let mut l: Vec<String> = self.detalle.as_ref().map_or(vec![], |d| d.categorias.iter().map(|k| k.id.clone()).collect());
                let Some(i) = l.iter().position(|k| k == x).filter(|i| *i > 0) else { return Ok(()) };
                l.swap(i, i - 1);
                for (n, k) in l.iter().enumerate() {
                    self.api.cambiar("categories", &[("id", &format!("eq.{k}"))], json!({"position": n})).await.map(nada)?;
                }
                self.recargar().await?;
                return Ok(self.ajustes("Canales"));
            }
            "servidor-crear" => {
                let n = valor(v, "nombre");
                if n.is_empty() {
                    return Err(Fallo("Escribe un nombre".into()));
                }
                let s = self.api.rpc("create_server", json!({"n": n})).await?;
                self.indice().await?;
                self.cerrar_dialogo();
                return self.entrar_servidor(s.as_str().unwrap_or_default()).await;
            }
            "invitar" => {
                let usos = elegido(&USOS, v, "usos");
                let r = self.api.rpc("create_invite", json!({"s": sid, "hours": elegido(&CADUCA, v, "caduca"), "uses": (usos > 0).then_some(usos)})).await?;
                let e = format!("{WEB}?invitacion={}", r.as_str().unwrap_or_default());
                self.dialogo("Enlace copiado", vec![], 0, vec![texto("", "Pásaselo a quien quieras", &e), c("nota", "", "Al abrirlo entrará directamente en el servidor.")]);
                self.bus.copiar(e);
                return Ok(());
            }
            "servidor-guardar" => self.api.cambiar("servers", &[("id", &del)], json!({"name": valor(v, "nombre"), "description": valor(v, "desc"), "invites_open": marcado(v, "abierto"), "everyone_open": marcado(v, "todos")})).await.map(nada)?,
            "servidor-borrar" | "servidor-salir" => {
                if orden == "servidor-borrar" {
                    self.api.borrar("servers", &[("id", &del)]).await?;
                } else {
                    self.api.borrar("members", &[("server_id", &del), ("user_id", &format!("eq.{}", self.yo.id))]).await?;
                }
                self.detalle = None;
                self.cerrar_chat();
            }
            "bot-crear" => {
                let b = self.api.rpc("create_bot", json!({"s": sid, "username": valor(v, "usuario")})).await?;
                self.recargar().await?;
                return self.editar_bot(b.as_str().unwrap_or_default()).await;
            }
            "bot" => return self.editar_bot(x).await,
            "bot-cambiar" => {
                self.api.rpc("edit_bot", json!({"b": x, "name": valor(v, "nombre"), "ai": marcado(v, "ia"), "persona": valor(v, "persona"), "commands": valor(v, "ordenes")})).await?;
                self.perfiles.remove(x);
                self.traer_perfiles([x.to_string()]).await?;
            }
            "bot-token" => {
                let t = self.api.rpc("bot_token", json!({"b": x})).await?;
                self.bus.copiar(t.as_str().unwrap_or_default().into());
                return Ok(self.avisar("Token copiado. No se vuelve a mostrar, no lo compartas y el anterior deja de valer"));
            }
            "bot-borrar" => self.api.rpc("delete_bot", json!({"b": x})).await.map(drop)?,
            "bot-guardar" => self.api.cambiar("bot_settings", &[("server_id", &del)], json!({"moderate": marcado(v, "moderar"), "answer": marcado(v, "responder"), "levels": marcado(v, "niveles"), "welcome": marcado(v, "bienvenida"), "rules": valor(v, "normas")})).await.map(nada)?,
            "categoria-crear" => {
                let n = self.detalle.as_ref().map_or(0, |d| d.categorias.len());
                self.api.crear("categories", json!({"server_id": sid, "name": valor(v, "nombre"), "position": n})).await.map(nada)?
            }
            "categoria-guardar" => self.api.cambiar("categories", &[("id", &igual)], json!({"name": valor(v, "nombre")})).await.map(nada)?,
            "categoria-borrar" => self.api.borrar("categories", &[("id", &igual)]).await?,
            "canal-crear" | "canal-guardar" => {
                let tipo = elegido(&TIPOS, v, "tipo");
                let n = valor(v, "nombre");
                if n.is_empty() {
                    return Err(Fallo("Escribe un nombre".into()));
                }
                let n = if tipo == "voz" { format!("{VOZ} {n}") } else { n.into() };
                if orden == "canal-crear" {
                    let pos = self.canales.values().filter(|c| c.server_id.as_ref() == Some(&sid)).count();
                    self.api.crear("channels", json!({"server_id": sid, "name": n, "kind": tipo, "private": marcado(v, "privado"), "position": pos})).await.map(nada)?;
                } else {
                    let i: usize = valor(v, "cat").parse().unwrap_or(0);
                    let cat = self.detalle.as_ref().and_then(|d| d.categorias.get(i.wrapping_sub(1))).map(|k| k.id.clone());
                    self.api.cambiar("channels", &[("id", &igual)], json!({"name": n, "kind": tipo, "topic": valor(v, "tema"), "category_id": cat, "position": valor(v, "orden").parse::<i64>().unwrap_or(0).clamp(0, 999),
                        "slowmode": elegido(&LENTO, v, "lento"), "readonly": marcado(v, "lectura"), "private": marcado(v, "privado")})).await.map(nada)?;
                    self.api.borrar("channel_roles", &[("channel_id", &igual)]).await?;
                    let r: Vec<Value> = v.iter().filter(|(k, y)| k.starts_with("r:") && *y == "1").map(|(k, _)| json!({"channel_id": x, "role_id": &k[2..]})).collect();
                    if !r.is_empty() {
                        self.api.crear("channel_roles", Value::Array(r)).await.map(nada)?;
                    }
                }
            }
            "canal-borrar" => self.api.borrar("channels", &[("id", &igual)]).await?,
            "rol-nuevo" => {
                let r: Vec<Value> = self.api.crear("roles", json!({"server_id": sid, "name": "Rango nuevo"})).await?;
                self.recargar().await?;
                return Ok(self.editar_rol(r.first().and_then(|r| r["id"].as_str()).unwrap_or_default()));
            }
            "rol-guardar" => {
                let mut f = json!({"name": valor(v, "nombre"), "color": valor(v, "color"), "position": valor(v, "rango").parse::<i64>().unwrap_or(1).clamp(1, 999)});
                for (k, y) in v.iter().filter(|(k, _)| k.starts_with("p_")) {
                    f[k] = json!(y == "1");
                }
                self.api.cambiar("roles", &[("id", &igual)], f).await.map(nada)?
            }
            "rol-borrar" => self.api.borrar("roles", &[("id", &igual)]).await?,
            "rangos" => {
                for (k, y) in v.iter().filter(|(k, _)| k.starts_with("r:")) {
                    let (r, si) = (&k[2..], y == "1");
                    let tiene = self.detalle.as_ref().is_some_and(|d| d.roles_de(x).any(|z| z.id == r));
                    if si && !tiene {
                        self.api.crear("member_roles", json!({"server_id": sid, "user_id": x, "role_id": r})).await.map(nada)?;
                    } else if !si && tiene {
                        self.api.borrar("member_roles", &[("user_id", &igual), ("role_id", &format!("eq.{r}"))]).await?;
                    }
                }
            }
            "silenciar" => {
                let (min, u) = x.split_once(':').unwrap_or(("0", ""));
                self.api.rpc("mute_member", json!({"s": sid, "u": u, "minutes": min.parse::<i64>().unwrap_or(0)})).await?;
            }
            "expulsar" => self.api.borrar("members", &[("server_id", &del), ("user_id", &igual)]).await?,
            "banear" => drop(self.api.rpc("ban_member", json!({"s": sid, "u": x})).await?),
            "desbanear" => self.api.borrar("bans", &[("server_id", &del), ("user_id", &igual)]).await?,
            "buscar" | "pedir" => {
                let u = if orden == "pedir" {
                    x.to_string()
                } else {
                    let n = valor(v, "usuario").trim_start_matches('@').to_lowercase();
                    let p: Vec<Perfil> = self.api.leer("profiles", &[("username", &format!("eq.{n}"))]).await?;
                    p.into_iter().find(|p| p.id != self.yo.id).map(|p| p.id).ok_or_else(|| Fallo("No hay nadie con ese nombre de usuario".into()))?
                };
                self.api.crear("friendships", json!({"requester": self.yo.id, "addressee": u})).await.map(nada)?;
                self.avisar("Solicitud enviada");
            }
            "aceptar" => self.api.cambiar("friendships", &[("id", &igual)], json!({"accepted": true})).await.map(nada)?,
            "quitar" => self.api.borrar("friendships", &[("id", &igual)]).await?,
            "bloquear" => {
                self.api.crear("blocks", json!({"blocked": x})).await.map(nada)?;
                self.bloqueados.insert(x.into());
            }
            "desbloquear" => {
                self.api.borrar("blocks", &[("blocked", &igual)]).await?;
                self.bloqueados.remove(x);
            }
            "dm" => {
                self.cerrar_dialogo();
                return self.hablar(x).await;
            }
            "foto-elegir" => {
                const T: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];
                return Ok(match x {
                    "portada" => self.elegir_archivo("Portada", &T, |p| Accion::Encuadrar("portada", p)),
                    "servidor" => self.elegir_archivo("Icono del servidor", &T, |p| Accion::Encuadrar("servidor", p)),
                    _ => self.elegir_archivo("Foto de perfil", &T, |p| Accion::Encuadrar("avatar", p)),
                });
            }
            "foto-quitar" => return self.poner_retrato(if x == "portada" { "portada" } else if x == "servidor" { "servidor" } else { "avatar" }, None, (0.5, 0.5, 1.0)).await,
            "recorte-usar" => {
                let Some((que, p)) = self.recorte.take() else { return Ok(()) };
                let n = |k: &str, d: f32| valor(v, k).parse().unwrap_or(d);
                return self.poner_retrato(que, Some(p), (n("rx", 0.5), n("ry", 0.5), n("rz", 1.0))).await;
            }
            "abrir-perfil" => return Ok(if x == "servidor" { self.ajustes("General") } else { self.mi_perfil() }),
            "yo-guardar" => {
                let f = json!({"display_name": valor(v, "mote"), "bio": valor(v, "bio"), "color": valor(v, "color"), "banner_color": valor(v, "portada"), "frame": elegido(&MARCOS, v, "marco"), "status": elegido(&ESTADOS, v, "estado")});
                let p: Vec<Perfil> = self.api.cambiar("profiles", &[("id", &format!("eq.{}", self.yo.id))], f).await?;
                if let Some(p) = p.into_iter().next() {
                    self.perfiles.insert(p.id.clone(), p.clone());
                    self.yo = p;
                }
                self.anunciar();
            }
            "avisos-guardar" => {
                sistema::arrancar_solo(marcado(v, "solo"));
                self.guardado.sonido = Sonido { estilo: elegido(&ESTILOS, v, "estilo").into(), volumen: elegido(&VOLUMEN, v, "fuerza") };
                self.guardar();
                self.sonar("mensaje");
                return Ok(self.avisar("Guardado"));
            }
            "voz-guardar" | "voz-probar" => {
                let (m, a) = self.aparatos.clone();
                let de = |l: &[(String, String)], k: &str| valor(v, k).parse::<usize>().ok().and_then(|i| l.get(i)).map_or(String::new(), |x| x.0.clone());
                let (micro, altavoz) = (de(&m, "micro"), de(&a, "altavoz"));
                (self.guardado.micro, self.guardado.altavoz) = (micro, altavoz);
                self.guardado.limpieza = LIMPIEZA[valor(v, "limpieza").parse::<usize>().unwrap_or(0).min(2)].0.into();
                self.guardado.usar_voz();
                self.guardar();
                if orden == "voz-guardar" {
                    return Ok(self.avisar("Micrófono y auriculares guardados"));
                }
                if self.probando || self.grabadora.is_some() {
                    return Ok(());
                }
                if !sistema::micro() {
                    return Ok(self.avisar("Permite el micrófono y vuelve a pulsar"));
                }
                self.probando = true;
                self.avisar("Habla ahora: grabo 3 segundos…");
                let bus = self.bus.clone();
                tokio::spawn(async move {
                    let g = voz::notas::Grabadora::empezar();
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    let x = tokio::task::spawn_blocking(move || g.terminar().and_then(|b| voz::notas::leer(&b))).await.ok().flatten();
                    bus.enviar(Accion::Probado(x));
                });
                return Ok(());
            }
            "mencionar" => {
                let Some(u) = self.perfiles.get(x).map(|p| p.username.clone()) else { return Ok(()) };
                self.ui(move |d| {
                    let b = d.get_borrador();
                    d.set_borrador(format!("{b}{}@{u} ", if b.is_empty() || b.ends_with(' ') { "" } else { " " }).into());
                });
                return Ok(self.cerrar_dialogo());
            }
            "web" => {
                if x == "persona:todos" {
                    return Ok(());
                }
                if let Some(u) = x.strip_prefix("persona:") {
                    return self.ver_ficha(u).await;
                }
                if x.starts_with("https://") || x.starts_with("http://") {
                    sistema::abrir_web(x);
                }
                return Ok(());
            }
            "compartir" => {
                self.guardado.calidad = elegido(&CALIDADES, v, "calidad").into();
                self.guardado.nitidez = valor(v, "prioridad") == "1";
                self.guardar();
                self.cerrar_dialogo();
                return self.accion_llamada("pan").await;
            }
            "llamar" => {
                self.hablar(x).await?;
                return self.accion_llamada("entrar").await;
            }
            "ir" => {
                self.cerrar_dialogo();
                return self.ir(x).await;
            }
            "volumen" => {
                self.poner_volumen(x, valor(v, "volumen").parse().unwrap_or(100));
                return Ok(self.pintar_llamada());
            }
            "salir" => {
                self.colgar().await;
                self.cerrar_dialogo();
                self.cerrar_chat();
                self.api.salir().await;
                sistema::dentro(false);
                let _ = self.vivo.send(Orden::Dejar("vivo".into()));
                let (api, bus, vivo, voz) = (self.api.clone(), self.bus.clone(), self.vivo.clone(), self.voz.clone());
                *self = App::new(api, bus, vivo, voz);
                return Ok(self.ui(|d| {
                    crate::BORRADORES.with_borrow_mut(|b| b.clear());
                    d.set_borrador("".into());
                    d.set_pantalla("entrada".into());
                }));
            }
            "reaccion" => {
                let (m, e) = x.split_once(':').unwrap_or_default();
                let m: i64 = m.parse().unwrap_or(0);
                match self.reacciones.iter().find(|r| r.message_id == m && r.user_id == self.yo.id && r.emoji == e).map(|r| r.id) {
                    Some(r) => self.api.borrar("reactions", &[("id", &format!("eq.{r}"))]).await?,
                    None => self.api.crear("reactions", json!({"message_id": m, "channel_id": self.canal, "emoji": e})).await.map(nada)?,
                }
                return Ok(self.cerrar_dialogo());
            }
            "buscar-mensajes" => {
                let t = valor(v, "busca").to_string();
                if t.chars().count() < 2 {
                    return Err(Fallo("Escribe al menos 2 letras".into()));
                }
                return self.buscar(Some(&t)).await;
            }
            "fijados" => return self.buscar(None).await,
            "tema-guardar" => {
                let t = &mut self.aspecto.tema;
                for (k, _) in COLORES {
                    *t.color(k) = valor(v, k).into();
                }
                t.fuente = elegido(&FUENTES, v, "fuente").into();
                t.compacto = marcado(v, "compacto");
                t.radio = valor(v, "radio").parse().unwrap_or(14.0);
                *t = t.clone().validar();
                let f = &mut self.aspecto.fondo;
                if f.imagen.is_some() {
                    f.paneles = 100 - valor(v, "cristal").parse().unwrap_or(28).min(85);
                    f.oscuro = valor(v, "oscuro").parse().unwrap_or(35).min(90);
                    f.borroso = valor(v, "borroso").parse().unwrap_or(0).min(30);
                    f.ajuste = elegido(&AJUSTES, v, "ajuste").into();
                }
                return Ok(self.poner_aspecto());
            }
            "tema-poner" => {
                if let Some(t) = x.parse().ok().and_then(|i| temas::listos().into_iter().nth(i)) {
                    self.aspecto.tema = t;
                }
                return Ok(self.poner_aspecto());
            }
            "tema-original" => {
                self.aspecto = Aspecto::default();
                return Ok(self.poner_aspecto());
            }
            "fondo-colores" => {
                if let Some(t) = self.aspecto.fondo.imagen.as_deref().and_then(|i| temas::de_imagen(i, &self.aspecto.tema)) {
                    self.aspecto.tema = t;
                }
                return Ok(self.poner_aspecto());
            }
            "fondo-quitar" => {
                self.aspecto.fondo.imagen = None;
                return Ok(self.poner_aspecto());
            }
            "fondo-elegir" => return Ok(self.elegir_archivo("Imagen de fondo", &["png", "jpg", "jpeg", "gif", "webp"], Accion::Imagen)),
            "tema-instalar" => return Ok(self.elegir_archivo("Tema de Respawn", &["tema", "json"], Accion::Tema)),
            "tema-exportar" => {
                let b = serde_json::to_vec(&self.aspecto).unwrap_or_default();
                let n = archivos::escribir(&format!("{}.tema", self.aspecto.tema.nombre), &b)?;
                return Ok(self.avisar(format!("Guardado en Descargas: {n}")));
            }
            "copiar" => {
                if let Some(m) = self.mensajes.iter().find(|m| m.id.to_string() == x) {
                    self.bus.copiar(partir(&m.content).1.into());
                }
                return Ok(self.cerrar_dialogo());
            }
            "bajar-foto" => {
                let bus = self.bus.clone();
                return Ok(self.ui(move |d| if let Some(i) = d.get_grande().strip_prefix("foto:") {
                    bus.enviar(Accion::Pulsar(format!("bajar:{i}"), Valores::new()));
                }));
            }
            "bajar" => {
                if let Some((r, n)) = self.mensajes.iter().find(|m| m.id.to_string() == x).and_then(|m| Some((m.file_path.clone()?, m.file_name.clone().unwrap_or_default()))) {
                    let (api, bus) = (self.api.clone(), self.bus.clone());
                    self.avisar("Descargando…");
                    tokio::spawn(async move {
                        let t = archivos::guardar(&api, &r, &n).await.map_or_else(|e| e.0, |n| format!("Guardado en Descargas: {n}"));
                        bus.enviar(Accion::Aviso(t));
                    });
                }
                return Ok(self.cerrar_dialogo());
            }
            "editar" => {
                let Some(m) = self.mensajes.iter().find(|m| m.id.to_string() == x) else { return Ok(()) };
                let prefijo = &m.content[..m.content.len() - partir(&m.content).1.len()];
                let t = valor(v, "texto");
                if t.is_empty() && m.file_path.is_none() {
                    return Err(Fallo("Escribe algo o borra el mensaje".into()));
                }
                self.api.cambiar("messages", &[("id", &igual)], json!({"content": format!("{prefijo}{}", self.con_menciones(t))})).await.map(nada)?;
                self.ui(|d| d.set_editando("".into()));
                return Ok(self.cerrar_dialogo());
            }
            "fijar" => {
                let si = self.mensajes.iter().any(|m| m.id.to_string() == x && !m.pinned);
                self.api.rpc("pin_message", json!({"m": x.parse::<i64>().unwrap_or(0), "v": si})).await?;
                return Ok(self.cerrar_dialogo());
            }
            "borrar" => {
                let ruta = self.mensajes.iter().find(|m| m.id.to_string() == x).and_then(|m| m.file_path.clone());
                self.api.borrar("messages", &[("id", &igual)]).await?;
                if let Some(r) = ruta {
                    let _ = self.api.quitar_archivos("archivos", &[&r]).await;
                }
                self.quitar(x.parse().unwrap_or(0));
                return Ok(self.cerrar_dialogo());
            }
            "mudo" => {
                if !self.guardado.silenciados.remove(x) {
                    self.guardado.silenciados.insert(x.into());
                }
                self.guardar();
            }
            _ => return Ok(()),
        }
        let s = *self.seccion.lock().unwrap();
        let sigue = !s.is_empty() && matches!(orden, "yo-guardar" | "servidor-guardar" | "bot-guardar" | "bot-cambiar" | "bot-borrar" | "categoria-crear" | "categoria-guardar" | "categoria-borrar" | "canal-crear" | "canal-guardar" | "canal-borrar" | "rol-guardar" | "rol-borrar" | "desbanear");
        if !sigue {
            self.cerrar_dialogo();
        }
        self.amigos().await?;
        self.recargar().await?;
        if sigue {
            self.abrir_seccion(s).await?;
            self.avisar("Cambios guardados");
        }
        Ok(())
    }
    fn poner_aspecto(&self) {
        self.aspecto.guardar();
        self.aspecto.aplicar(&self.bus.ventana);
        self.personalizar();
    }
    fn elegir_archivo(&self, titulo: &'static str, tipos: &'static [&'static str], que: fn(PathBuf) -> Accion) {
        let bus = self.bus.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(p) = sistema::elegir(titulo, tipos, false).pop() {
                bus.enviar(que(p));
            }
        });
    }
    fn personalizar(&self) {
        let (t, f) = (&self.aspecto.tema, &self.aspecto.fondo);
        let mut l = vec![c("titulo", "", "Fondo"), c("subir", "", "")];
        if f.imagen.is_some() {
            l.extend([c("flojo", "fondo-colores", "Sacar los colores de la imagen"), viva(barra("cristal", "Transparencia de los paneles", 0, 85, 100 - f.paneles)), viva(barra("oscuro", "Oscurecer", 0, 90, f.oscuro)), viva(barra("borroso", "Desenfocar", 0, 30, f.borroso)),
                lista("ajuste", "Colocación", &AJUSTES, &f.ajuste.as_str()), c("flojo", "fondo-quitar", "Quitar la imagen")]);
        }
        let listos = temas::listos();
        l.push(c("titulo", "", "Temas"));
        l.push(C("temas".into(), "temas".into(), t.nombre.clone(), String::new(), false, listos.iter().flat_map(|t| [t.nombre.clone(), t.fondo.clone(), t.acento.clone(), t.acento2.clone(), t.texto.clone()]).collect(), 0));
        l.push(c("titulo", "", "Tus colores"));
        l.push(C("colores".into(), "colores".into(), "".into(), "".into(), false, COLORES.iter().flat_map(|(k, n)| [k.to_string(), n.to_string(), t.clone().color(k).clone()]).collect(), 0));
        l.extend([c("titulo", "", "Estilo"), lista("fuente", "Letra", &FUENTES, &t.fuente.as_str()), viva(barra("radio", "Redondez", 0, 24, t.radio as u32)), casilla("compacto", "Mensajes compactos", t.compacto), c("boton", "tema-guardar", "Aplicar"),
            c("titulo", "", "Compartir"), c("flojo", "tema-exportar", "Guardar mi tema en Descargas"), c("flojo", "tema-instalar", "Instalar un .tema"), c("peligro", "confirmar:tema-original", "Volver al original")]);
        if *self.seccion.lock().unwrap() == MIOS[1] {
            return self.mios(MIOS[1], l);
        }
        self.dialogo("Personalizar", vec![], 0, l);
    }
    async fn buscar(&mut self, t: Option<&str>) -> Res<()> {
        let Some(id) = self.canal.clone() else { return Ok(()) };
        let canal = format!("eq.{id}");
        let patron = t.map(|t| format!("ilike.*{}*", t.replace(['*', '%', '\\'], "").replace('_', "\\_")));
        let mut f = vec![("channel_id", canal.as_str()), ("order", "id.desc"), ("limit", "40")];
        match &patron {
            Some(p) => f.push(("content", p)),
            None => f.push(("pinned", "is.true")),
        }
        let m: Vec<Mensaje> = self.api.leer("messages", &f).await?;
        self.traer_perfiles(m.iter().map(|m| m.user_id.clone()).collect::<Vec<_>>()).await?;
        let mut l = vec![];
        if t.is_some() {
            l.push(texto("busca", "Texto", t.unwrap_or_default()));
            l.push(c("boton", "buscar-mensajes", "Buscar"));
        }
        l.extend(m.iter().filter(|m| !self.bloqueados.contains(&m.user_id)).map(|m| C("resultado".into(), format!("saltar:{}", m.id), format!("{} · {}", self.nombre(&m.user_id), fecha(&m.created_at).format("%d/%m/%Y %H:%M")), resumen(m), false, vec![], 0)));
        if m.is_empty() {
            l.push(c("nota", "", if t.is_some() { "No hay mensajes con ese texto." } else { "No hay mensajes fijados." }));
        }
        Ok(self.dialogo(if t.is_some() { "Buscar" } else { "Mensajes fijados" }, vec![], 0, l))
    }
    async fn hablar(&mut self, u: &str) -> Res<()> {
        let id = match self.dm(u) {
            Some(c) => c.id.clone(),
            None => {
                let r = self.api.rpc("open_dm", json!({"friend": u})).await?;
                self.indice().await?;
                r.as_str().unwrap_or_default().into()
            }
        };
        self.ir(&id).await
    }
    fn saltador(&self) {
        let amigo = |c: &Canal| if c.dm_a.as_ref() == Some(&self.yo.id) { c.dm_b.clone() } else { c.dm_a.clone() }.unwrap_or_default();
        let mut l: Vec<Fila> = self.canales.values().map(|c| match c.server_id.as_ref().and_then(|s| self.servidores.iter().find(|x| x.id == *s)) {
            Some(s) => Fila { tipo: "canal".into(), id: format!("ir:{}", c.id).into(), texto: c.nombre().into(), detalle: s.name.as_str().into(), icono: c.icono().into(), nuevos: self.nuevos(&c.id), ..Default::default() },
            None => Fila { id: format!("ir:{}", c.id).into(), detalle: format!("@{}", self.perfiles.get(&amigo(c)).map_or("", |p| &p.username)).into(), ..self.persona(&amigo(c), self.nuevos(&c.id), false, None) },
        }).collect();
        l.extend(self.amistades.iter().filter(|a| a.accepted && self.dm(a.otro(&self.yo.id)).is_none()).map(|a| a.otro(&self.yo.id)).map(|u| Fila { id: format!("dm:{u}").into(), detalle: format!("@{}", self.perfiles.get(u).map_or("", |p| &p.username)).into(), ..self.persona(u, 0, false, None) }));
        l.sort_by_key(|f| (f.nuevos == 0, f.texto.to_lowercase()));
        self.ui(move |_| crate::SITIOS.with_borrow_mut(|s| *s = l));
        self.dialogo("Ir a un chat", vec![], 0, vec![c("saltador", "", "")]);
    }
    async fn ajustes_voz(&mut self) -> Res<()> {
        let (m, a) = tokio::task::spawn_blocking(voz::aparatos).await.unwrap_or_default();
        let sistema = || vec![(String::new(), "El del sistema".to_string())];
        self.aparatos = (sistema().into_iter().chain(m).collect(), sistema().into_iter().chain(a).collect());
        let l = |id: &str, t: &str, l: &[(String, String)], v: &str| C("lista".into(), id.into(), t.into(), String::new(), false, l.iter().map(|x| x.1.clone()).collect(), l.iter().position(|x| x.0 == v).unwrap_or(0) as i32);
        self.mios("Voz y micrófono", vec![c("titulo", "", "Dispositivos"), l("micro", "Micrófono", &self.aparatos.0, &self.guardado.micro), l("altavoz", "Auriculares o altavoces", &self.aparatos.1, &self.guardado.altavoz),
            c("titulo", "", "Ruido de fondo"), C("opcion".into(), "limpieza".into(), "Ruido de fondo".into(), "".into(), false, LIMPIEZA.iter().flat_map(|x| [x.1.to_string(), x.2.to_string()]).collect(), LIMPIEZA.iter().position(|x| x.0 == self.guardado.limpieza).unwrap_or(0) as i32),
            c("nota", "", "Los cambios valen al momento, también en mitad de una llamada."), c("flojo", "voz-probar", "Probar: graba 3 segundos y los escuchas"), c("boton", "voz-guardar", "Guardar cambios")]);
        Ok(())
    }
    async fn ver_invitacion(&mut self, t: &str) -> Res<()> {
        let Some(k) = nucleo::codigo_invitacion(t) else { return Err(Fallo("Ese enlace de invitación no es válido".into())) };
        let r = self.api.rpc("invite_info", json!({"c": k})).await?;
        let s = r.get(0).cloned().ok_or_else(|| Fallo("Esta invitación no es válida o ha caducado".into()))?;
        let n = s["members"].as_i64().unwrap_or(0);
        let nombre = s["name"].as_str().unwrap_or("un servidor");
        let mut l = vec![C("cara".into(), "".into(), siglas(nombre), s["icon_path"].as_str().unwrap_or("").into(), false, vec![String::new(), "#7c5cff".into(), "#eef0ff".into(), String::new()], 0)];
        l.extend(s["description"].as_str().filter(|d| !d.is_empty()).map(|d| c("nota", "", d)));
        l.extend([c("nota", "", format!("{n} miembro{}", if n == 1 { "" } else { "s" })), c("boton", format!("aceptar-invitacion:{k}"), "Entrar en el servidor")]);
        Ok(self.dialogo(&format!("Te han invitado a {nombre}"), vec![], 0, l))
    }
    async fn saltar(&mut self, id: i64) -> Res<()> {
        self.cerrar_dialogo();
        while self.hay_mas && self.mensajes.len() < TOPE * 4 && self.mensajes.first().is_some_and(|m| m.id > id) {
            self.antes().await?;
        }
        if !self.mensajes.iter().any(|m| m.id == id) {
            return Err(Fallo("Ese mensaje ya no existe o es demasiado antiguo".into()));
        }
        self.pintar_chat();
        Ok(self.ui(move |d| d.set_salto(id.to_string().into())))
    }
    async fn antes(&mut self) -> Res<()> {
        let Some(primero) = self.mensajes.first().map(|m| m.id) else { return Ok(()) };
        let mut m = self.pagina(Some(primero)).await?;
        m.append(&mut self.mensajes);
        self.mensajes = m;
        Ok(())
    }
    async fn pulsar_bot(&mut self, x: &str, v: Option<Value>) -> Res<()> {
        let (m, b) = x.split_once(':').unwrap_or_default();
        let r = self.api.rpc("bot_press", json!({"m": m.parse::<i64>().unwrap_or(0), "b": b, "v": v})).await?;
        let f = &r["form"];
        if f.is_object() {
            let mut l: Vec<C> = f["n"].as_str().map(|n| c("nota", "", n)).into_iter().collect();
            l.extend(f["c"].as_array().into_iter().flatten().map(|k| area(&format!("f:{}", k["id"].as_str().unwrap_or("")), k["t"].as_str().unwrap_or(""), "")));
            l.push(c("boton", format!("bot-form:{x}"), f["b"].as_str().unwrap_or("Enviar")));
            return Ok(self.dialogo(f["t"].as_str().unwrap_or("RespawnIA"), vec![], 0, l));
        }
        if v.is_some() {
            self.cerrar_dialogo();
        }
        if let Some(c) = r["ir"].as_str() {
            self.indice().await?;
            self.ir(c).await?;
        }
        if let Some(t) = r["t"].as_str() {
            self.avisar(t.replace("**", ""));
        }
        Ok(())
    }
    fn susurrar(&self, canal: &str, t: &str) {
        let quien = |u: &str| self.perfiles.values().find(|p| p.username == u).map(|p| (p.id.clone(), p.nombre().to_string()));
        let (r, canal) = (rico(t, true, &quien, &self.aspecto.tema.acento2, ""), canal.to_string());
        self.ui(move |d| {
            if d.get_canal() == canal.as_str() {
                d.set_susurro(r);
                d.set_hay_susurro(true);
            }
        });
    }
    /// Con /tts, quien está en la llamada de ese canal oye lo que se escribe.
    fn leer_voz(&self, m: &Mensaje) {
        if !self.en_llamada_de(&m.channel_id) {
            return;
        }
        if m.user_id == BOT {
            if m.content.starts_with("⏭️") || m.content.starts_with("🔇") {
                sistema::decir("");
            }
            return;
        }
        if !self.canales.get(&m.channel_id).is_some_and(|c| c.tts) || self.bloqueados.contains(&m.user_id) {
            return;
        }
        let t = crate::texto::hablado(partir(&m.content).1);
        if !t.is_empty() {
            sistema::decir(&format!("{} dice: {t}", self.nombre(&m.user_id)));
        }
    }
    fn menu_mensaje(&self, id: &str) {
        let Some(m) = self.mensajes.iter().find(|m| m.id.to_string() == id) else { return };
        let mio = m.user_id == self.yo.id;
        let modera = self.detalle.as_ref().is_some_and(|d| d.puede("messages"));
        let mut l: Vec<C> = vec![];
        if mio {
            l.push(C("area".into(), "texto".into(), "Editar mensaje".into(), partir(&m.content).1.into(), false, vec![], 0));
            l.push(c("boton", format!("editar:{id}"), "Guardar cambios"));
        } else {
            l.push(c("flojo", format!("miembro:{}", m.user_id), format!("Ver a {}", self.nombre(&m.user_id))));
        }
        l.push(c("flojo", format!("copiar:{id}"), "Copiar texto"));
        if m.file_path.is_some() {
            l.push(c("flojo", format!("bajar:{id}"), "Guardar archivo"));
        }
        if modera {
            l.push(c("flojo", format!("fijar:{id}"), if m.pinned { "Quitar de fijados" } else { "Fijar" }));
        }
        if mio || modera {
            l.push(c("peligro", format!("confirmar:borrar:{id}"), "Borrar"));
        }
        l.push(c("titulo", "", "Reaccionar"));
        l.extend(REACCIONES.iter().map(|e| c("flojo", format!("reaccion:{id}:{e}"), *e)));
        self.dialogo("Mensaje", vec![], 0, l);
    }
    fn quitar(&mut self, id: i64) {
        self.mensajes.retain(|m| m.id != id);
        self.reacciones.retain(|r| r.message_id != id);
        self.pintar_chat();
    }

    pub async fn accion(&mut self, a: Accion) {
        if let Err(e) = self.hacer(a).await {
            if self.dentro() && self.api.yo().await.is_none() {
                let _ = self.vivo.send(Orden::Dejar("vivo".into()));
                self.yo = Perfil::default();
                self.ui(move |d| {
                    d.set_error_entrada(e.0.into());
                    d.set_pantalla("entrada".into());
                });
            } else {
                self.avisar(e.0);
            }
        }
    }
    async fn hacer(&mut self, a: Accion) -> Res<()> {
        match a {
            Accion::Entrar(correo, clave, usuario) => {
                let r = async {
                    if usuario.is_empty() {
                        self.api.entrar(correo.trim(), &clave).await?;
                    } else {
                        let u = usuario.trim().to_lowercase();
                        if !(3..=20).contains(&u.len()) || !u.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
                            return Err(Fallo("Usuario: de 3 a 20 letras sin acentos, números o _".into()));
                        }
                        if es_todos(&u) {
                            return Err(Fallo("Ese nombre está reservado".into()));
                        }
                        if !self.api.registrar(correo.trim(), &clave, &u).await? {
                            return Err(Fallo("Revisa tu correo para confirmar la cuenta".into()));
                        }
                    }
                    Ok(())
                };
                if let Err(e) = r.await {
                    self.ui(move |d| d.set_error_entrada(e.0.into()));
                    return Ok(());
                }
                self.empezar().await;
                Ok(())
            }
            Accion::Externo(t) => {
                if let Some(c) = t.strip_prefix("canal:") {
                    if self.dentro() {
                        return self.ir(c).await;
                    }
                    self.invitacion = Some(t);
                    return Ok(());
                }
                if nucleo::codigo_invitacion(&t).is_none() {
                    return Ok(());
                }
                if self.dentro() {
                    return self.ver_invitacion(&t).await;
                }
                self.invitacion = Some(t);
                Ok(())
            }
            Accion::Aviso(t) => Ok(self.avisar(t)),
            _ if !self.dentro() => Ok(()),
            Accion::Grabar => {
                if self.grabadora.is_none() && !sistema::micro() {
                    return Ok(self.avisar("Permite el micrófono y vuelve a pulsar"));
                }
                match self.grabadora.take() {
                    None => self.grabadora = Some(voz::notas::Grabadora::empezar()),
                    Some(g) => match tokio::task::spawn_blocking(|| g.terminar()).await.ok().flatten() {
                        Some(b) => {
                            let p = sistema::carpeta().join("nota-de-voz.ogg");
                            std::fs::write(&p, b).map_err(|_| Fallo("No se pudo guardar la nota de voz".into()))?;
                            self.adjuntos.retain(|x| *x != p);
                            let l = self.adjuntos.iter().cloned().chain([p]).collect();
                            self.adjuntar(l);
                        }
                        None => self.avisar("No se ha grabado nada. Revisa el micrófono"),
                    },
                }
                let si = self.grabadora.is_some();
                Ok(self.ui(move |d| d.set_grabando(si)))
            }
            Accion::Cara(k) => Ok(caras::traer_cara(self.api.clone(), self.bus.clone(), k)),
            Accion::Onda(r) => Ok(caras::traer_onda(self.api.clone(), self.bus.clone(), r)),
            Accion::Retrato(que, p) => self.poner_retrato(que, Some(p), (0.5, 0.5, 1.0)).await,
            Accion::Encuadrar(que, p) => {
                let gif = archivos::tipo(&p) == "image/gif";
                let tam = std::fs::metadata(&p).map_or(0, |m| m.len());
                if gif && tam <= 1 << 20 {
                    return self.poner_retrato(que, Some(p), (0.5, 0.5, 1.0)).await;
                }
                if gif {
                    self.avisar("Los GIF animados pueden ocupar hasta 1 MB. De este se usará solo la primera imagen");
                }
                let q = p.clone();
                let f = tokio::task::spawn_blocking(move || archivos::previa_de(&q, 1000, 1000)).await.ok().flatten().ok_or_else(|| Fallo("No se pudo leer esa imagen. Elige una de 25 MB como máximo".into()))?;
                self.recorte = Some((que, p));
                self.ui(move |d| d.set_recorte(slint::Image::from_rgba8(f)));
                Ok(self.dialogo("Encuadra la imagen", vec![], 0, vec![C("recorte".into(), "".into(), que.into(), "".into(), false, vec![], 0), c("nota", "", "Arrastra para moverla y usa la rueda o la barra para acercarla."),
                    C("par".into(), "".into(), "".into(), "".into(), false, vec!["recorte-usar".into(), "Usar imagen".into(), format!("abrir-perfil:{que}"), "Cancelar".into()], 0)]))
            }
            Accion::Saltar(id, p) => Ok(self.tocar_nota(id, p.clamp(0.0, 0.98))),
            Accion::Nota(id, desde, x) => {
                let Some(mut x) = x else { return self.pulsar(&format!("bajar:{id}"), &Valores::new()).await };
                let total = x.len() as f32 / 48_000.0;
                x.drain(..(x.len() as f32 * desde) as usize);
                self.sonando = Some((id, Instant::now().checked_sub(Duration::from_secs_f32(total * desde)).unwrap_or_else(Instant::now), total));
                self.en_pausa = None;
                self.sonidos.nota(x);
                self.pintar_nota();
                Ok(self.pintar_chat())
            }
            Accion::Imagen(p) => {
                let b = tokio::fs::read(&p).await.map_err(|_| Fallo("No se pudo leer esa imagen".into()))?;
                self.aspecto.fondo.imagen = Some(tokio::task::spawn_blocking(move || temas::imagen_a_dato(&b)).await.map_err(|_| Fallo("No se pudo leer esa imagen".into()))??);
                Ok(self.poner_aspecto())
            }
            Accion::Tema(p) => {
                let b = tokio::fs::read(&p).await.unwrap_or_default();
                self.aspecto = temas::leer(if b.len() < 5_000_000 { &b } else { &[] })?;
                self.poner_aspecto();
                Ok(self.avisar(format!("Tema instalado: {}", self.aspecto.tema.nombre)))
            }
            Accion::Probado(x) => {
                self.probando = false;
                Ok(match x {
                    Some(x) => {
                        self.avisar("Esto es lo que se oye de ti");
                        self.sonidos.nota(x);
                    }
                    None => self.avisar("No llega sonido de ese micrófono. Prueba con otro"),
                })
            }
            Accion::Llamada(a) => self.accion_llamada(&a).await,
            Accion::Elegir => {
                let bus = self.bus.clone();
                tokio::task::spawn_blocking(move || {
                    let l = sistema::elegir("Enviar archivos", &[], true);
                    if !l.is_empty() {
                        bus.enviar(Accion::Adjuntos(l));
                    }
                });
                Ok(())
            }
            Accion::Adjuntos(l) if l.is_empty() => Ok(self.adjuntar(l)),
            Accion::QuitarAdjunto(i) => {
                let mut l = self.adjuntos.clone();
                if i < l.len() {
                    l.remove(i);
                }
                Ok(self.adjuntar(l))
            }
            Accion::Ampliada(id, f) => Ok(self.ui(move |d| {
                if let Some(f) = f.filter(|_| d.get_grande() == id.as_str()) {
                    d.set_grande_foto(slint::Image::from_rgba8(f));
                }
            })),
            Accion::Adjuntos(mut l) => {
                let n = l.len();
                l.retain(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= archivos::TOPE));
                if l.len() < n {
                    self.avisar("Solo se pueden enviar archivos de hasta 50 MB");
                }
                let mut todos = self.adjuntos.clone();
                todos.extend(l.into_iter().filter(|p| !self.adjuntos.contains(p)));
                todos.truncate(10);
                Ok(self.adjuntar(todos))
            }
            Accion::Vista(u, v) => {
                self.pidiendo.remove(&u);
                let hay = v.is_some();
                self.vistas.insert(u, v);
                if hay {
                    self.pintar_chat();
                }
                Ok(())
            }
            Accion::Foto(r, f) => {
                self.pidiendo.remove(&r);
                self.fotos.insert(r, f);
                Ok(self.pintar_chat())
            }
            Accion::Enviado(r, canal, resto, t) => {
                self.ui(|d| d.set_aviso("".into()));
                let (m, e) = match r {
                    Ok(m) => (m, None),
                    Err(e) => (vec![], Some(e)),
                };
                for m in m {
                    self.poner(m);
                }
                self.pintar_chat();
                let Some(e) = e else { return Ok(()) };
                if self.canal.as_ref() == Some(&canal) {
                    self.adjuntar(resto);
                } else {
                    self.borradores.entry(canal.clone()).or_default().0 = resto;
                }
                self.ui(move |d| crate::devolver(d, &canal, t));
                Err(e)
            }
            Accion::Servidor(s) if s.is_empty() => {
                self.detalle = None;
                self.cerrar_chat();
                self.pintar();
                Ok(())
            }
            Accion::Servidor(s) => self.entrar_servidor(&s).await,
            Accion::Fila(t, id) => match t.as_str() {
                "titulo" if !id.is_empty() => self.pulsar(&format!("plegar:{id}"), &Valores::new()).await,
                "canal" if id == "nuevo" => self.pulsar("abrir:crear", &Valores::new()).await,
                "canal" => {
                    self.ir(&id).await?;
                    if self.canales.get(&id).is_some_and(|c| c.voz()) { self.entrar_llamada(&id, false).await } else { Ok(()) }
                }
                "miembro" => if id.is_empty() { Ok(()) } else { self.ver_ficha(&id).await },
                "persona" if self.amistades.iter().any(|a| a.accepted && a.otro(&self.yo.id) == id) => self.hablar(&id).await,
                "persona" => self.ver_ficha(&id).await,
                _ => Ok(()),
            },
            Accion::Enviar(t) => {
                let t = &self.con_menciones(t.trim());
                let Some(canal) = self.canal.clone().filter(|_| !t.is_empty() || !self.adjuntos.is_empty()) else { return Ok(()) };
                if self.adjuntos.is_empty() && t.starts_with('/') && self.canales.get(&canal).is_some_and(|c| c.server_id.is_some()) {
                    match self.api.rpc("bot_run", json!({"c": canal, "t": t})).await {
                        Ok(Value::Null) => {}
                        Ok(r) => return Ok(if let Some(x) = r["t"].as_str() { self.susurrar(&canal, x) }),
                        Err(e) if e.0.contains("bot_run") => {}
                        Err(e) => {
                            let t = t.to_string();
                            self.ui(move |d| crate::devolver(d, &canal, t));
                            return Err(e);
                        }
                    }
                }
                let cita = self.respuesta.take().and_then(|r| self.mensajes.iter().find(|m| m.id == r)).map_or(String::new(), |m| citar(m, self.perfiles.get(&m.user_id).map_or("usuario", |p| &p.username)));
                if !self.adjuntos.is_empty() {
                    let cola = std::mem::take(&mut self.adjuntos);
                    self.adjuntar(vec![]);
                    self.avisar("Subiendo…");
                    let (api, bus, yo, t) = (self.api.clone(), self.bus.clone(), self.yo.id.clone(), t.to_string());
                    tokio::spawn(async move { mandar_archivos(api, bus, yo, canal, cita, t, cola).await });
                    self.pintar_chat();
                    return Ok(());
                }
                match self.api.crear::<Mensaje>("messages", json!({"channel_id": canal, "content": format!("{cita}{t}")})).await {
                    Ok(m) => {
                        for m in m {
                            self.poner(m);
                        }
                        self.sonar("enviar");
                        self.pintar_chat();
                        Ok(())
                    }
                    Err(e) => {
                        let t = t.to_string();
                        self.ui(move |d| crate::devolver(d, &canal, t));
                        Err(e)
                    }
                }
            }
            Accion::Escribiendo => {
                let Some(c) = &self.canal else { return Ok(()) };
                if self.yo.status != "invisible" && self.avisado.is_none_or(|a| a.elapsed() > Duration::from_millis(1500)) {
                    self.avisado = Some(Instant::now());
                    let _ = self.vivo.send(Orden::Emitir { canal: format!("sala:{c}"), evento: "escribe".into(), datos: json!({"n": self.yo.nombre()}) });
                }
                Ok(())
            }
            Accion::Mas => {
                if !self.hay_mas || self.mensajes.len() >= TOPE * 4 {
                    return Ok(());
                }
                self.antes().await?;
                self.pintar_chat();
                Ok(())
            }
            Accion::Mensaje(que, id) => {
                match que.as_str() {
                    "responder" => {
                        self.respuesta = id.parse().ok();
                        self.pintar_chat();
                    }
                    "no-responder" if self.respuesta.take().is_some() => self.pintar_chat(),
                    "menu" => self.menu_mensaje(&id),
                    "destapar" => {
                        self.destapados.insert(id.parse().unwrap_or(0));
                        self.pintar_chat();
                    }
                    "ampliar" => self.ampliar(&id),
                    "archivo" if self.sonando.is_some_and(|s| s.0.to_string() == id) => {
                        self.en_pausa = self.sonando.take().map(|(id, d, t)| (id, d.elapsed().as_secs_f32() / t));
                        self.pintar_nota();
                        self.sonidos.parar_nota();
                        self.pintar_chat();
                    }
                    "archivo" if self.mensajes.iter().any(|m| m.id.to_string() == id && m.es_nota()) => {
                        let n = id.parse().unwrap_or(0);
                        self.tocar_nota(n, self.en_pausa.filter(|p| p.0 == n).map_or(0.0, |p| p.1.clamp(0.0, 0.98)));
                    }
                    "archivo" => return self.pulsar(&format!("bajar:{id}"), &Valores::new()).await,
                    _ => {}
                }
                Ok(())
            }
            Accion::Pulsar(id, v) => self.pulsar(&id, &v).await,
        }
    }

    fn ampliar(&self, id: &str) {
        let Some(m) = self.mensajes.iter().find(|m| m.id.to_string() == id) else { return };
        let (Some(r), id) = (m.file_path.clone(), format!("foto:{id}")) else { return };
        let previa = self.fotos.get(&r).cloned().flatten();
        let (api, bus, i) = (self.api.clone(), self.bus.clone(), id.clone());
        self.ui(move |d| {
            d.set_grande_foto(previa.map(slint::Image::from_rgba8).unwrap_or_default());
            d.set_grande(i.into());
        });
        tokio::spawn(async move {
            let f = archivos::foto_grande(&api, &r).await;
            bus.enviar(Accion::Ampliada(id, f));
        });
    }
    pub fn poner(&mut self, m: Mensaje) {
        self.guardado.visto = self.guardado.visto.max(m.id);
        if self.canal.as_ref() != Some(&m.channel_id) {
            return;
        }
        match self.mensajes.binary_search_by_key(&m.id, |x| x.id) {
            Ok(i) => self.mensajes[i] = m,
            Err(i) => self.mensajes.insert(i, m),
        }
        if self.mensajes.len() > TOPE && self.hay_mas {
            self.mensajes.drain(..self.mensajes.len() - TOPE);
        }
    }
    pub async fn suceso(&mut self, s: Suceso) {
        if let Err(e) = self.recibir(s).await {
            eprintln!("tiempo real: {e}");
        }
    }
    async fn recibir(&mut self, s: Suceso) -> Res<()> {
        match s {
            Suceso::Conectado => {
                self.ui(|d| d.set_sin_conexion(false));
                if self.dentro() {
                    self.al_dia().await?;
                    self.amigos().await?;
                    self.recargar().await?;
                    if self.canal.is_some() {
                        self.reacciones.clear();
                        self.mensajes = self.pagina(None).await?;
                        self.pintar_chat();
                    }
                }
            }
            Suceso::Desconectado => self.ui(|d| d.set_sin_conexion(true)),
            Suceso::Fila { tabla, tipo, nueva, vieja } => match (tabla.as_str(), tipo.as_str()) {
                ("messages", "DELETE") => self.quitar(vieja["id"].as_i64().unwrap_or(0)),
                ("messages", _) => {
                    let Ok(m) = serde_json::from_value::<Mensaje>(nueva) else { return Ok(()) };
                    self.traer_perfiles([m.user_id.clone()]).await?;
                    if !self.canales.contains_key(&m.channel_id) {
                        self.indice().await?;
                    }
                    let nuevo = tipo == "INSERT" && !self.mensajes.iter().any(|x| x.id == m.id);
                    self.mensaje_de_llamada(&m, nuevo).await;
                    if nuevo && self.contar(&m) {
                        self.notificar(&m);
                    }
                    self.escribiendo.remove(&self.nombre(&m.user_id));
                    let aqui = self.canal.as_ref() == Some(&m.channel_id);
                    if nuevo {
                        self.leer_voz(&m);
                        if let Some(t) = m.card.as_ref().filter(|t| !t.by.is_empty()) {
                            self.traer_perfiles([t.by.clone()]).await?;
                        }
                    }
                    if nuevo && aqui && m.user_id != self.yo.id {
                        self.ui(|d| d.set_llegados(d.get_llegados() + 1));
                    }
                    if tipo == "INSERT" || self.mensajes.iter().any(|x| x.id == m.id) {
                        self.poner(m);
                    }
                    if nuevo {
                        self.guardar();
                        self.pintar_lateral();
                    }
                    if aqui {
                        self.pintar_chat();
                    }
                }
                ("reactions", "DELETE") => {
                    let id = vieja["id"].as_i64().unwrap_or(0);
                    self.reacciones.retain(|r| r.id != id);
                    self.pintar_chat();
                }
                ("reactions", _) => {
                    if let Ok(r) = serde_json::from_value::<Reaccion>(nueva) {
                        if self.mensajes.iter().any(|m| m.id == r.message_id) && !self.reacciones.iter().any(|x| x.id == r.id) {
                            self.reacciones.push(r);
                            self.pintar_chat();
                        }
                    }
                }
                ("friendships", _) => {
                    self.amigos().await?;
                    self.pintar();
                }
                _ => self.refrescar = Some(Instant::now() + Duration::from_millis(400)),
            },
            Suceso::Presencia { canal, estado } if canal == "vivo" => {
                self.linea.clear();
                self.linea.insert(BOT.into(), "online".into());
                self.hablan.clear();
                self.entran(&estado);
                self.pintar_lateral();
            }
            Suceso::Cambio { canal, entran, salen } if canal == "vivo" => {
                for (k, _) in salen.as_object().into_iter().flatten() {
                    self.linea.remove(k);
                    self.hablan.remove(k);
                }
                self.entran(&entran);
                self.pintar_lateral();
            }
            Suceso::Presencia { canal, estado } => self.presencia_llamada(&canal, &estado, None).await,
            Suceso::Cambio { canal, entran, salen } => self.presencia_llamada(&canal, &entran, Some(&salen)).await,
            Suceso::Unido(c) => self.unido_a(&c),
            Suceso::Rechazado(c, _) => self.rechazado(&c).await,
            Suceso::Mensaje { canal, evento, datos } if canal.starts_with("llamada") => self.evento_llamada(&canal, &evento, datos).await,
            Suceso::Mensaje { canal, evento, datos } if evento == "escribe" && canal.strip_prefix("sala:") == self.canal.as_deref() => {
                let n: String = datos["n"].as_str().unwrap_or("").chars().take(30).collect();
                if !n.is_empty() {
                    self.escribiendo.insert(n, Instant::now() + Duration::from_secs(3));
                    self.pintar_escribiendo();
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn entran(&mut self, v: &Value) {
        for (k, x) in v.as_object().into_iter().flatten() {
            let e = x["metas"].as_array().or(x.as_array()).and_then(|m| m.last()).and_then(|m| m["estado"].as_str()).unwrap_or("online");
            self.linea.insert(k.clone(), e.into());
            let voz = x["metas"].as_array().and_then(|m| m.iter().rev().find_map(|m| m["voz"].as_str()));
            if let Some(v) = voz {
                self.hablan.insert(k.clone(), v.into());
            } else {
                self.hablan.remove(k);
            }
        }
    }
    fn notificar(&self, m: &Mensaje) {
        let nombrado = m.everyone || nombra(partir(&m.content).1, &self.yo.username);
        if self.yo.status == "ocupado" || (self.guardado.silenciados.contains(&m.channel_id) && !nombrado) {
            return;
        }
        let llama = self.entrante.as_ref().is_some_and(|e| e.id == m.id);
        if self.entrante.is_none() && (self.atento || cfg!(not(target_os = "android"))) {
            self.sonar(if nombrado { "mencion" } else { "mensaje" });
        }
        if self.atento {
            return;
        }
        let quien = self.nombre(&m.user_id);
        let titulo = match self.canales.get(&m.channel_id) {
            Some(c) if c.server_id.is_some() => format!("{quien} en #{}", c.nombre()),
            _ => quien,
        };
        let (bus, canal) = (self.bus.clone(), m.channel_id.clone());
        let texto = if llama { "📞 Te está llamando".into() } else { resumen(m) };
        sistema::notificar(&titulo, &texto, &m.channel_id, llama, move |a| {
            if a == "contestar" || a == "rechazar" {
                bus.enviar(Accion::Llamada(a.into()));
            }
            if a == "rechazar" {
                return;
            }
            bus.mostrar();
            bus.enviar(Accion::Fila("canal".into(), canal.clone()));
        });
    }
    pub async fn latido(&mut self) {
        let ahora = Instant::now();
        self.atento = sistema::activa();
        if let Some(c) = self.canal.clone().filter(|_| self.atento) {
            if self.guardado.sin_leer.remove(&c).is_some() {
                sistema::quitar_aviso(&c, false);
                self.guardar();
                self.pintar_lateral();
            }
        }
        if self.aviso_hasta.is_some_and(|t| t < ahora) {
            self.aviso_hasta = None;
            self.ui(|d| d.set_aviso("".into()));
        }
        let n = self.escribiendo.len();
        self.escribiendo.retain(|_, t| *t > ahora);
        if n != self.escribiendo.len() {
            self.pintar_escribiendo();
        }
        if self.refrescar.is_some_and(|t| t < ahora) {
            self.refrescar = None;
            if !self.dentro() {
                self.empezar().await;
            } else if let Err(e) = self.recargar().await {
                self.avisar(e.0);
            }
        }
    }
}

/// Cambia solo las filas distintas, para no perder lo que se esté editando ni el sitio.
/// El primer enlace de un mensaje, salvo en código, tapado o entre <>.
fn enlace_de(t: &str) -> Option<String> {
    let fuera = |t: &str, m: &str| t.split(m).enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, x)| x).collect::<Vec<_>>().join(" ");
    let t = fuera(&fuera(&fuera(t, "```"), "`"), "||");
    let i = ["https://", "http://"].iter().filter_map(|p| t.find(p)).filter(|i| !t[..*i].ends_with('<')).min()?;
    let l = t[i..].split(|c: char| c.is_whitespace() || "<>\"".contains(c)).next()?.trim_end_matches(|c| ".,;:!?'*_~".contains(c));
    let l = if l.ends_with(')') && !l.contains('(') { l.trim_end_matches([')', '.', ',']) } else { l };
    (l.split("//").nth(1).is_some_and(|x| !x.is_empty()) && !l.contains("invitacion=")).then(|| l.into())
}
#[cfg(test)]
#[test]
fn enlaces() {
    let e = |t| enlace_de(t).unwrap_or_default();
    assert_eq!(e("mira https://a.es/x_y."), "https://a.es/x_y");
    assert_eq!(e("(https://a.es/x) y http://b.es"), "https://a.es/x");
    assert_eq!(e("https://a.es/x_(y)"), "https://a.es/x_(y)");
    for t in ["`https://a.es`", "||https://a.es||", "<https://a.es>", "https://a.es/?invitacion=abc", "https://", "hola"] {
        assert_eq!(e(t), "", "{t}");
    }
}

fn poner_mensajes(d: &Datos, filas: Vec<crate::Mensaje>) {
    let m = d.get_mensajes();
    let viejas = m.as_any().downcast_ref::<VecModel<crate::Mensaje>>().filter(|m| m.row_count() > 0 && m.row_count() <= filas.len() && m.iter().zip(&filas).all(|(a, b)| a.id == b.id));
    let Some(v) = viejas else { return d.set_mensajes(ModelRc::new(VecModel::from(filas))) };
    let n = v.row_count();
    for (i, f) in filas.into_iter().enumerate() {
        if i < n { v.set_row_data(i, f) } else { v.push(f) }
    }
}
async fn mandar_archivos(api: Arc<Api>, bus: Bus, yo: String, canal: String, cita: String, t: String, cola: Vec<PathBuf>) {
    for (i, p) in cola.iter().enumerate() {
        let r = async {
            let datos = tokio::fs::read(p).await.map_err(|_| Fallo(format!("No se pudo leer {}", archivos::nombre(p))))?;
            let (tam, tipo) = (datos.len(), archivos::tipo(p));
            let ruta = format!("{canal}/{yo}/{}.{}", uuid::Uuid::new_v4(), archivos::extension(p));
            api.subir("archivos", &ruta, tipo, datos).await?;
            let texto = if i == 0 { format!("{cita}{t}") } else { String::new() };
            api.crear("messages", json!({"channel_id": canal, "content": texto, "file_path": ruta, "file_name": archivos::nombre(p), "file_type": tipo, "file_size": tam})).await
        };
        let r: Res<Vec<Mensaje>> = r.await;
        let mal = r.is_err();
        if !mal && p.starts_with(archivos::temporal()) {
            let _ = std::fs::remove_file(p);
        }
        bus.enviar(Accion::Enviado(r, canal.clone(), cola[i..].to_vec(), if i == 0 { t.clone() } else { String::new() }));
        if mal {
            return;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn menciones() {
        assert!(nombra("hola @Ana, ven", "ana") && nombra("@ana", "ana"));
        assert_eq!(cambiar_mencion("hola @respawnia, y @RespawnIAs", "RespawnIA", "bot_respawn"), "hola @bot_respawn, y @RespawnIAs");
        assert!(!nombra("hola @anabel", "ana") && !nombra("correo@ana", "ana") && !nombra("ñ @an", "ana"));
    }
}
