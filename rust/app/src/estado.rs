use crate::{archivos::{self, Foto}, caras::{self, Medida}, datos::*, llamadas::{huella, EnLlamada, Entrante}, sistema, temas::{self, Aspecto, AJUSTES, COLORES, FUENTES}, Bus, Campo, Datos, Fila, Ventana};
use chrono::Datelike;
use nucleo::{
    api::Api,
    vivo::{tablas, Orden, Suceso},
    Fallo, Res,
};
use serde_json::{json, Value};
use slint::{Color, ComponentHandle, ModelRc, VecModel};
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
    Foto(String, Option<Foto>),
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
    Tema(PathBuf),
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
    pub fotos: HashMap<String, Option<Foto>>,
    pub pidiendo: HashSet<String>,
    pub hablan: HashMap<String, String>,
    pub llamada: Option<EnLlamada>,
    grabadora: Option<voz::notas::Grabadora>,
    pub sonando: Option<(i64, Instant, f32)>,
    en_pausa: Option<(i64, f32)>,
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
            invitacion: None, refrescar: None, adjuntos: vec![], fotos: HashMap::new(), pidiendo: HashSet::new(), hablan: HashMap::new(), llamada: None, grabadora: None, sonando: None, en_pausa: None, aspecto: Aspecto::cargar(), entrante: None, voz, sonidos: Sonidos::default(),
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
                None => drop(self.unirse(&i).await?),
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
        if self.canal.as_deref() != Some(id) {
            if let Some(v) = self.canal.replace(id.into()) {
                let _ = self.vivo.send(Orden::Dejar(format!("sala:{v}")));
            }
            let _ = self.vivo.send(Orden::Unir { canal: format!("sala:{id}"), config: json!({"broadcast": {"self": false}, "presence": {"enabled": false}, "postgres_changes": [], "private": false}) });
            self.escribiendo.clear();
            self.respuesta = None;
            self.fotos.clear();
            self.adjuntar(vec![]);
        }
        self.mensajes.clear();
        self.reacciones.clear();
        let m = self.pagina(None).await?;
        self.mensajes = m;
        self.guardado.sin_leer.remove(id);
        self.guardado.ultimo = id.into();
        self.guardar();
        self.pintar();
        Ok(())
    }
    fn adjuntar(&mut self, l: Vec<PathBuf>) {
        self.adjuntos = l;
        let t = self.adjuntos.iter().map(|p| archivos::nombre(p)).collect::<Vec<_>>().join(", ");
        self.ui(move |d| d.set_adjuntos(t.into()));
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
                let f = archivos::foto(&api, &r).await;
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
        }
        self.mensajes.clear();
        self.reacciones.clear();
        self.respuesta = None;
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
                l.push(fila("titulo", &k.id, &k.name.to_uppercase()));
                l.extend(suyos.iter().filter(|c| c.category_id.as_ref() == Some(&k.id)).flat_map(con_voces));
            }
            if d.puede("channels") {
                l.push(Fila { icono: "mas".into(), ..fila("canal", "nuevo", "Crear canal") });
            }
            let mut hechos = HashSet::new();
            for r in d.roles.iter().map(Some).chain([None]) {
                let mut g: Vec<Fila> = vec![];
                for m in &d.miembros {
                    let suyo = r.is_none_or(|r| d.de.iter().any(|x| x.user_id == m.user_id && x.role_id == r.id));
                    if suyo && hechos.insert(&m.user_id) {
                        g.push(self.persona(&m.user_id, 0, false, d.roles_de(&m.user_id).next().map(|r| r.color.as_str())));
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
            for a in &self.amistades {
                let o = a.otro(&self.yo.id);
                if a.accepted {
                    let dm = self.dm(o).map(|c| c.id.as_str()).unwrap_or("");
                    amigos.push(self.persona(o, self.nuevos(dm), !dm.is_empty() && self.canal.as_deref() == Some(dm), None));
                } else {
                    let t = if a.addressee == self.yo.id { "Quiere ser tu amigo: pulsa para responder" } else { "Solicitud enviada" };
                    l.push(Fila { tipo: "persona".into(), detalle: t.into(), ..self.persona(o, 0, false, None) });
                }
            }
            amigos.sort_by(|a, b| b.viva.cmp(&a.viva).then_with(|| a.texto.to_lowercase().cmp(&b.texto.to_lowercase())));
            if amigos.is_empty() {
                l.push(fila("titulo", "", "Añade amigos con el botón +"));
            }
            l.append(&mut amigos);
        }
        let titulo = self.detalle.as_ref().map_or("Amigos".to_string(), |d| d.s.name.clone());
        let (en, dm) = (self.detalle.is_some(), por.get("").copied().unwrap_or(0));
        let (yo, tono) = (self.yo.nombre().to_string(), color(&self.yo.color));
        let estado = ESTADOS[indice(&ESTADOS, &self.yo.status.as_str()) as usize].1;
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
        });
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
        let c = self.canal.as_ref().and_then(|c| self.canales.get(c));
        let (id, titulo, tema, icono) = c.map_or(Default::default(), |c| (c.id.clone(), self.titulo(c), c.topic.clone(), if c.server_id.is_some() { c.icono() } else { "amigos" }));
        let llamable = c.is_some_and(|c| c.voz() || c.server_id.is_none()) && self.puede_escribir().is_ok();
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
            let mut t = if self.bloqueados.contains(&m.user_id) { "Mensaje de alguien a quien has bloqueado".into() } else { t.to_string() };
            let foto = m.file_path.as_ref().and_then(|r| self.fotos.get(r)).cloned().flatten().filter(|_| !self.bloqueados.contains(&m.user_id));
            fotos.push(foto);
            let archivo = m.file_name.as_ref().map_or(String::new(), |n| format!("{}{n} · {}", if !m.es_nota() { "" } else if self.sonando.is_some_and(|s| s.0 == m.id) { "⏹ " } else { "▶ " }, archivos::tamano(m.file_size.unwrap_or(0))));
            if m.edited_at.is_some() {
                t += " (editado)";
            }
            let mut grupos: Vec<(&str, u32)> = vec![];
            for r in self.reacciones.iter().filter(|r| r.message_id == m.id) {
                match grupos.iter_mut().find(|g| g.0 == r.emoji) {
                    Some(g) => g.1 += 1,
                    None => grupos.push((&r.emoji, 1)),
                }
            }
            let archivo: slint::SharedString = archivo.into();
            let id: slint::SharedString = m.id.to_string().into();
            let autor: slint::SharedString = self.nombre(&m.user_id).into();
            let letra: slint::SharedString = letra(&self.nombre(&m.user_id)).into();
            let tono: Color = color(tono.as_deref().unwrap_or(""));
            let hora: slint::SharedString = f.format("%H:%M").to_string().into();
            let texto: slint::SharedString = t.into();
            let cita: slint::SharedString = cita.map_or(String::new(), |c| self.mensajes.iter().find(|x| x.id == c).map_or("Mensaje anterior".into(), |x| format!("{}: {}", self.nombre(&x.user_id), resumen(x)))).into();
            let dia: slint::SharedString = dia.into();
            let reacciones: slint::SharedString = grupos.iter().map(|(e, n)| format!("{e} {n}")).collect::<Vec<_>>().join("   ").into();
            let seguido: bool = !nuevo && cita.is_empty() && antes.as_ref().is_some_and(|a| a.0.user_id == m.user_id && (f - a.1).num_minutes() < 5);
            let nombrado: bool = m.user_id != self.yo.id && nombra(partir(&m.content).1, &self.yo.username);
            let fijado: bool = m.pinned;
            let cara: slint::SharedString = self.perfiles.get(&m.user_id).map_or("", |p| p.cara()).into();
            let marco: slint::SharedString = self.perfiles.get(&m.user_id).map_or("", |p| &p.frame).into();
            let nota: bool = m.es_nota() && !self.bloqueados.contains(&m.user_id);
            let ruta: slint::SharedString = if nota && m.file_size.unwrap_or(0) < 1_500_000 { m.file_path.as_deref().unwrap_or("") } else { "" }.into();
            let bot: bool = self.perfiles.get(&m.user_id).is_some_and(|p| p.is_bot);
            filas.push(move |foto| crate::Mensaje { archivo, id, autor, letra, color: tono, hora, texto, cita, dia, reacciones, seguido, nombrado, fijado, bot, cara, marco, nota, ruta, foto });
            antes = Some((m, f));
        }
        let (puede, pista) = match self.puede_escribir() {
            Ok(()) => (true, format!("Mensaje para {titulo}")),
            Err(e) => (false, e),
        };
        let resp = self.respuesta.and_then(|r| self.mensajes.iter().find(|m| m.id == r)).map_or(String::new(), |m| format!("Respondes a {}: {}", self.nombre(&m.user_id), resumen(m)));
        self.ui(move |d| {
            let filas: Vec<crate::Mensaje> = filas.into_iter().zip(fotos).map(|(f, i)| f(i.map(slint::Image::from_rgba8).unwrap_or_default())).collect();
            d.set_mensajes(ModelRc::new(VecModel::from(filas)));
            d.set_titulo(titulo.into());
            d.set_tema(tema.into());
            d.set_icono_canal(icono.into());
            d.set_puede_escribir(puede);
            d.set_pista(pista.into());
            d.set_respondiendo(resp.into());
            d.set_canal(id.into());
            d.set_puede_llamar(llamable);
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
            d.set_dialogo_titulo(t.into());
            d.set_pestanas(ModelRc::new(VecModel::from(pestanas.into_iter().map(Into::into).collect::<Vec<slint::SharedString>>())));
            d.set_pestana(pestana as i32);
            d.set_campos(ModelRc::new(VecModel::from(campos)));
            d.set_dialogo(true);
        });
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
        let mut p = vec!["General"];
        if d.puede("channels") {
            p.push("Canales");
        }
        if d.puede("roles") {
            p.push("Rangos");
        }
        p.push("Miembros");
        if d.puede("server") {
            p.extend(["Bot", "Bots", "Registro"]);
        }
        if d.puede("ban") {
            p.push("Baneados");
        }
        let i = p.iter().position(|x| *x == pestana).unwrap_or(0);
        let mut l = vec![];
        match p[i] {
            "Canales" => {
                l.push(c("boton", "abrir:canal", "Crear canal"));
                l.push(c("flojo", "abrir:categoria", "Crear categoría"));
                l.extend(d.categorias.iter().map(|k| c("flojo", format!("categoria:{}", k.id), format!("Categoría: {}", k.name))));
                let mut suyos: Vec<&Canal> = self.canales.values().filter(|c| c.server_id.as_ref() == Some(&d.s.id)).collect();
                suyos.sort_by_key(|c| c.position);
                l.extend(suyos.iter().map(|x| c("flojo", format!("canal:{}", x.id), format!("{} {}", if x.voz() { VOZ } else { "#" }, x.nombre()))));
            }
            "Rangos" => {
                l.push(c("boton", "rol-nuevo", "Crear rango"));
                l.push(c("nota", "", "El de arriba manda más. Solo puedes tocar los que están por debajo del tuyo."));
                l.extend(d.roles.iter().map(|r| if r.position < d.rango(&d.yo) { c("flojo", format!("rol:{}", r.id), &r.name) } else { c("nota", "", format!("🔒 {}", r.name)) }));
            }
            "Miembros" => l.extend(d.miembros.iter().map(|m| c("flojo", format!("miembro:{}", m.user_id), self.nombre(&m.user_id)))),
            _ => {
                l.push(C("cara".into(), if d.puede("server") { "servidor" } else { "" }.into(), siglas(&d.s.name), d.s.icon_path.clone().unwrap_or_default(), false, vec![String::new(), "#7c5cff".into(), "#eef0ff".into(), String::new()], 0));
                if d.puede("server") {
                    l.push(c("flojo", "foto-elegir:servidor", "Cambiar el icono"));
                    if d.s.icon_path.is_some() {
                        l.push(c("flojo", "foto-quitar:servidor", "Quitar el icono"));
                    }
                    l.push(texto("nombre", "Nombre", &d.s.name));
                    l.push(texto("desc", "Descripción", &d.s.description));
                    l.push(casilla("abierto", "Cualquier miembro puede invitar", d.s.invites_open));
                    l.push(c("boton", "servidor-guardar", "Guardar"));
                } else if !d.s.description.is_empty() {
                    l.push(c("nota", "", &d.s.description));
                }
                l.push(c("flojo", "abrir:invitar", "Invitar a gente"));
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
        self.dialogo(&format!("Bot @{}", p.username), vec![], 0, vec![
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
                l.push(c("nota", "", "El bot borra insultos, spam y estafas, y contesta a quien le mencione con @bot_respawn. A los 2 avisos silencia 10 minutos, a los 3 una hora y a los 4 banea."));
                l.push(casilla("moderar", "Moderar los mensajes", b["moderate"].as_bool().unwrap_or(false)));
                l.push(casilla("responder", "Responder dudas", b["answer"].as_bool().unwrap_or(false)));
                l.push(C("area".into(), "normas".into(), "Normas del servidor (el bot las usa para responder)".into(), b["rules"].as_str().unwrap_or("").into(), false, vec![], 0));
                l.push(c("boton", "bot-guardar", "Guardar"));
            }
            "Bots" if d.puede("server") => {
                let b: Vec<Value> = self.api.leer("bots", &[("server_id", &f), ("select", "id"), ("order", "created_at")]).await?;
                let ids: Vec<String> = b.iter().filter_map(|x| x["id"].as_str().map(Into::into)).collect();
                self.traer_perfiles(ids.clone()).await?;
                l.push(c("nota", "", "Crea tus propios bots: con órdenes, con IA y con la personalidad que quieras, o prográmalos tú con su token."));
                l.extend(ids.iter().map(|b| c("flojo", format!("bot:{b}"), self.nombre(b))));
                l.push(texto("usuario", "Nombre de usuario del bot nuevo", ""));
                l.push(c("boton", "bot-crear", "Crear bot"));
            }
            "Registro" if d.puede("server") => {
                let r: Vec<Value> = self.api.leer("audit", &[("server_id", &f), ("order", "id.desc"), ("limit", "60")]).await?;
                let ids: Vec<String> = r.iter().filter_map(|x| x["actor"].as_str().map(Into::into)).collect();
                self.traer_perfiles(ids).await?;
                for x in &r {
                    let quien = x["actor"].as_str().map_or("RespawnIA".into(), |a| self.nombre(a));
                    let t = format!("{} · {quien}: {} {}", fecha(x["at"].as_str().unwrap_or("")).format("%d/%m %H:%M"), x["action"].as_str().unwrap_or(""), x["target"].as_str().unwrap_or(""));
                    l.push(c("nota", "", t));
                }
                if r.is_empty() {
                    l.push(c("nota", "", "Todavía no hay nada."));
                }
            }
            "Baneados" if d.puede("ban") => {
                let b: Vec<Value> = self.api.leer("bans", &[("server_id", &f)]).await?;
                let ids: Vec<String> = b.iter().filter_map(|x| x["user_id"].as_str().map(Into::into)).collect();
                self.traer_perfiles(ids.clone()).await?;
                l.extend(ids.iter().map(|u| c("flojo", format!("desbanear:{u}"), format!("Quitar el ban a {}", self.nombre(u)))));
                if ids.is_empty() {
                    l.push(c("nota", "", "Nadie está baneado."));
                }
            }
            _ => return Ok(false),
        }
        let Some(d) = &self.detalle else { return Ok(true) };
        let mut p = vec!["General"];
        for (permiso, n) in [("channels", "Canales"), ("roles", "Rangos"), ("", "Miembros"), ("server", "Bot"), ("server", "Bots"), ("server", "Registro"), ("ban", "Baneados")] {
            if permiso.is_empty() || d.puede(permiso) {
                p.push(n);
            }
        }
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
            lista("lento", "Modo lento", &LENTO, &x.slowmode), casilla("lectura", "Solo lectura", x.readonly), casilla("privado", "Privado: solo lo ven los rangos marcados", x.private)];
        l.extend(d.roles.iter().map(|r| casilla(format!("r:{}", r.id), &r.name, d.permitidos.iter().any(|p| p.channel_id == x.id && p.role_id == r.id))));
        l.push(c("boton", format!("canal-guardar:{id}"), "Guardar"));
        l.push(c("peligro", format!("confirmar:canal-borrar:{id}"), "Borrar canal"));
        self.dialogo("Canal", vec![], 0, l);
    }
    fn editar_rol(&self, id: &str) {
        let Some(d) = &self.detalle else { return };
        let Some(r) = d.roles.iter().find(|r| r.id == id) else { return };
        let mut l = vec![texto("nombre", "Nombre", &r.name), tinte("color", "Color", &r.color), texto("rango", "Posición: de 1 a 999, el mayor manda más", &r.position.to_string()), c("titulo", "", "PERMISOS")];
        l.extend(PERMISOS.iter().filter(|p| d.puede(p.0)).map(|p| casilla(format!("p_{}", p.0), p.1, r.tiene(p.0))));
        l.push(c("boton", format!("rol-guardar:{id}"), "Guardar"));
        l.push(c("peligro", format!("confirmar:rol-borrar:{id}"), "Borrar rango"));
        self.dialogo("Rango", vec![], 0, l);
    }
    fn retrato(&self, p: &Perfil, id: &str) -> C {
        C("cara".into(), id.into(), letra(p.nombre()), p.cara().into(), false, vec![p.banner_path.clone().unwrap_or_default(), p.banner_color.clone(), p.color.clone(), p.frame.clone()], 0)
    }
    async fn ver_ficha(&mut self, u: &str) -> Res<()> {
        if !self.perfiles.is_empty() {
            let p: Vec<Perfil> = self.api.leer("profiles", &[("id", &format!("eq.{u}"))]).await?;
            self.perfiles.extend(p.into_iter().map(|p| (p.id.clone(), p)));
        }
        self.ficha(u);
        Ok(())
    }
    fn mi_perfil(&self) {
        let y = &self.yo;
        let mut l = vec![self.retrato(y, "yo"), c("boton", "foto-elegir:avatar", "Cambiar foto de perfil"), c("flojo", "foto-elegir:portada", "Cambiar portada")];
        if y.avatar_path.is_some() {
            l.push(c("flojo", "foto-quitar:avatar", "Quitar la foto"));
        }
        if y.banner_path.is_some() {
            l.push(c("flojo", "foto-quitar:portada", "Quitar la portada"));
        }
        l.extend([texto("mote", "Nombre visible", &y.display_name), area("bio", "Sobre ti", &y.bio), lista("marco", "Marco de la foto", &MARCOS, &y.frame.as_str()), tinte("color", "Color de tu nombre", &y.color), tinte("portada", "Color de la portada", &y.banner_color),
            lista("estado", "Estado", &ESTADOS, &y.status.as_str()), c("titulo", "", "SONIDOS Y ARRANQUE"), lista("estilo", "Sonidos", &ESTILOS, &self.guardado.sonido.estilo.as_str()), lista("fuerza", "Volumen de los sonidos", &VOLUMEN, &self.guardado.sonido.volumen),
            casilla("solo", sistema::AL_ARRANCAR, sistema::arranca_solo()), c("nota", "", sistema::COMO_CERRAR),
            c("boton", "yo-guardar", "Guardar"), c("flojo", "abrir:tema", "Personalizar colores y fondo"), c("peligro", "salir", "Cerrar sesión")]);
        self.dialogo("Tus ajustes", vec![], 0, l);
    }
    async fn poner_retrato(&mut self, que: &str, nueva: Option<PathBuf>) -> Res<()> {
        let servidor = que == "servidor";
        let (w, h) = if que == "portada" { (960, 320) } else { (256, 256) };
        let ruta = match nueva {
            None => None,
            Some(p) => {
                self.avisar("Subiendo la imagen…");
                let (e, b) = tokio::task::spawn_blocking(move || caras::preparar(&p, w, h)).await.map_err(|_| Fallo("No se pudo leer esa imagen".into()))??;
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
        let mut l = vec![self.retrato(p, ""), c("nota", "", format!("@{}{}", p.username, if p.bio.is_empty() { String::new() } else { format!("\n{}", p.bio) }))];
        if u != self.yo.id && self.llamada.is_some() {
            const V: [(u32, &str); 9] = [(0, "0 %"), (25, "25 %"), (50, "50 %"), (75, "75 %"), (100, "100 %"), (125, "125 %"), (150, "150 %"), (175, "175 %"), (200, "200 %")];
            l.push(lista("volumen", "Volumen en las llamadas", &V, &self.guardado.volumenes.get(u).copied().unwrap_or(100)));
            l.push(c("flojo", format!("volumen:{u}"), "Guardar volumen"));
        }
        if u != self.yo.id {
            if self.bloqueados.contains(u) {
                l.push(c("flojo", format!("desbloquear:{u}"), "Desbloquear"));
            } else {
                match self.amistades.iter().find(|a| a.otro(&self.yo.id) == u) {
                    None => l.push(c("boton", format!("pedir:{u}"), "Añadir amigo")),
                    Some(a) if a.accepted => {
                        l.push(c("boton", format!("dm:{u}"), "Enviar mensaje"));
                        l.push(c("flojo", format!("confirmar:quitar:{}", a.id), "Quitar amigo"));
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
                l.push(c("titulo", "", "RANGOS"));
                l.extend(suyos.iter().map(|r| casilla(format!("r:{}", r.id), &r.name, d.roles_de(u).any(|x| x.id == r.id))));
                l.push(c("boton", format!("rangos:{u}"), "Guardar rangos"));
            }
            if debajo && d.puede("mute") {
                l.push(c("titulo", "", "MODERAR"));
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
        self.dialogo(p.nombre(), vec![], 0, l);
    }

    async fn pulsar(&mut self, id: &str, v: &Valores) -> Res<()> {
        let (orden, x) = id.split_once(':').unwrap_or((id, ""));
        let sid = self.detalle.as_ref().map(|d| d.s.id.clone()).unwrap_or_default();
        let igual = format!("eq.{x}");
        let del = format!("eq.{sid}");
        let nada = |_: Vec<Value>| ();
        match orden {
            "ajustes" => {
                if !self.ajustes_de_red(x).await? {
                    self.ajustes(x);
                }
                return Ok(());
            }
            "confirmar" => {
                self.dialogo("¿Seguro?", vec![], 0, vec![c("nota", "", "Esto no se puede deshacer."), c("peligro", x, "Sí, continuar")]);
                return Ok(());
            }
            "abrir" => {
                match x {
                    "tema" => self.personalizar(),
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
                    "canal" => self.dialogo("Crear canal", vec![], 0, vec![texto("nombre", "Nombre", ""), lista("tipo", "Tipo de canal", &TIPOS, &"texto"), casilla("privado", "Privado", false), c("boton", "canal-crear", "Crear")]),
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
                self.dialogo("Categoría", vec![], 0, vec![texto("nombre", "Nombre", &n), c("boton", format!("categoria-guardar:{x}"), "Guardar"), c("peligro", format!("confirmar:categoria-borrar:{x}"), "Borrar (sus canales se quedan)")]);
                return Ok(());
            }
            "unirse" => return self.unirse(valor(v, "enlace")).await,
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
            "servidor-guardar" => self.api.cambiar("servers", &[("id", &del)], json!({"name": valor(v, "nombre"), "description": valor(v, "desc"), "invites_open": marcado(v, "abierto")})).await.map(nada)?,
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
            "bot-guardar" => self.api.cambiar("bot_settings", &[("server_id", &del)], json!({"moderate": marcado(v, "moderar"), "answer": marcado(v, "responder"), "rules": valor(v, "normas")})).await.map(nada)?,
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
                    "portada" => self.elegir_archivo("Portada", &T, |p| Accion::Retrato("portada", p)),
                    "servidor" => self.elegir_archivo("Icono del servidor", &T, |p| Accion::Retrato("servidor", p)),
                    _ => self.elegir_archivo("Foto de perfil", &T, |p| Accion::Retrato("avatar", p)),
                });
            }
            "foto-quitar" => return self.poner_retrato(if x == "portada" { "portada" } else if x == "servidor" { "servidor" } else { "avatar" }, None).await,
            "yo-guardar" => {
                sistema::arrancar_solo(marcado(v, "solo"));
                self.guardado.sonido = Sonido { estilo: elegido(&ESTILOS, v, "estilo").into(), volumen: elegido(&VOLUMEN, v, "fuerza") };
                self.guardar();
                self.sonar("mensaje");
                let f = json!({"display_name": valor(v, "mote"), "bio": valor(v, "bio"), "color": valor(v, "color"), "banner_color": valor(v, "portada"), "frame": elegido(&MARCOS, v, "marco"), "status": elegido(&ESTADOS, v, "estado")});
                let p: Vec<Perfil> = self.api.cambiar("profiles", &[("id", &format!("eq.{}", self.yo.id))], f).await?;
                if let Some(p) = p.into_iter().next() {
                    self.perfiles.insert(p.id.clone(), p.clone());
                    self.yo = p;
                }
                self.anunciar();
            }
            "volumen" => {
                self.poner_volumen(x, v);
                return Ok(self.cerrar_dialogo());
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
                return Ok(self.ui(|d| d.set_pantalla("entrada".into())));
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
                self.api.cambiar("messages", &[("id", &igual)], json!({"content": format!("{prefijo}{}", valor(v, "texto"))})).await.map(nada)?;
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
        self.cerrar_dialogo();
        self.amigos().await?;
        self.recargar().await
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
        let mut l = vec![c("titulo", "", "IMAGEN DE FONDO"), c("boton", "fondo-elegir", if f.imagen.is_some() { "Cambiar la imagen" } else { "Poner una imagen de fondo" })];
        if f.imagen.is_some() {
            l.extend([c("flojo", "fondo-colores", "Sacar los colores de la imagen"), barra("cristal", "Transparencia de los paneles", 0, 85, 100 - f.paneles), barra("oscuro", "Oscurecer", 0, 90, f.oscuro), barra("borroso", "Desenfocar", 0, 30, f.borroso),
                lista("ajuste", "Colocación", &AJUSTES, &f.ajuste.as_str()), c("flojo", "fondo-quitar", "Quitar la imagen")]);
        }
        let listos = temas::listos();
        l.push(c("titulo", "", "TEMAS"));
        l.push(C("temas".into(), "temas".into(), t.nombre.clone(), String::new(), false, listos.iter().flat_map(|t| [t.nombre.clone(), t.fondo.clone(), t.acento.clone(), t.acento2.clone(), t.texto.clone()]).collect(), 0));
        l.push(c("titulo", "", "TUS COLORES"));
        l.extend(COLORES.iter().map(|(k, n)| tinte(k, n, t.clone().color(k))));
        l.extend([c("titulo", "", "ESTILO"), lista("fuente", "Letra", &FUENTES, &t.fuente.as_str()), barra("radio", "Redondez", 0, 24, t.radio as u32), casilla("compacto", "Mensajes compactos", t.compacto), c("boton", "tema-guardar", "Aplicar"),
            c("titulo", "", "COMPARTIR"), c("flojo", "tema-exportar", "Guardar mi tema en Descargas"), c("flojo", "tema-instalar", "Instalar un .tema"), c("peligro", "confirmar:tema-original", "Volver al original")]);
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
        l.extend(m.iter().filter(|m| !self.bloqueados.contains(&m.user_id)).map(|m| c("nota", "", format!("{} · {}\n{}", self.nombre(&m.user_id), fecha(&m.created_at).format("%d/%m/%Y %H:%M"), resumen(m)))));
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
        l.push(c("titulo", "", "REACCIONAR"));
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
                    return self.unirse(&t).await;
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
            Accion::Retrato(que, p) => self.poner_retrato(que, Some(p)).await,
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
            Accion::Adjuntos(mut l) => {
                let n = l.len();
                l.retain(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= archivos::TOPE));
                if l.len() < n {
                    self.avisar("Solo se pueden enviar archivos de hasta 50 MB");
                }
                l.truncate(10);
                Ok(self.adjuntar(l))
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
                    self.ui(move |d| {
                        if d.get_borrador().is_empty() {
                            d.set_borrador(t.into());
                        }
                    });
                }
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
                "canal" if id == "nuevo" => self.pulsar("abrir:canal", &Valores::new()).await,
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
                let t = t.trim();
                let Some(canal) = self.canal.clone().filter(|_| !t.is_empty() || !self.adjuntos.is_empty()) else { return Ok(()) };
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
                        self.ui(move |d| {
                            if d.get_borrador().is_empty() {
                                d.set_borrador(t.into());
                            }
                        });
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
                let Some(primero) = self.mensajes.first().map(|m| m.id).filter(|_| self.hay_mas && self.mensajes.len() < TOPE * 4) else { return Ok(()) };
                self.hay_mas = false;
                let mut m = self.pagina(Some(primero)).await?;
                m.append(&mut self.mensajes);
                self.mensajes = m;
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
        let nombrado = nombra(partir(&m.content).1, &self.yo.username);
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
        assert!(!nombra("hola @anabel", "ana") && !nombra("correo@ana", "ana") && !nombra("ñ @an", "ana"));
    }
}
