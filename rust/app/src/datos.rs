use serde::{Deserialize, Serialize};

/// Una fila antigua puede traer un nulo: que no impida cargar lo demás.
fn o_vacio<'a, D: serde::Deserializer<'a>>(d: D) -> Result<String, D::Error> {
    Ok(Option::deserialize(d)?.unwrap_or_default())
}
#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Perfil {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub color: String,
    pub bio: String,
    pub status: String,
    pub is_bot: bool,
    pub avatar_path: Option<String>,
    pub banner_path: Option<String>,
    pub banner_color: String,
    pub frame: String,
    #[serde(deserialize_with = "o_vacio")]
    pub created_at: String,
}
impl Perfil {
    /// Va en la presencia: si no coincide con el que tienen los demás, vuelven a pedir el perfil.
    pub fn sello(&self) -> String {
        crate::llamadas::huella(&format!("{:?}", (&self.display_name, &self.color, &self.bio, &self.avatar_path, &self.banner_path, &self.banner_color, &self.frame)))
    }
    pub fn cara(&self) -> &str {
        self.avatar_path.as_deref().unwrap_or(if self.id == BOT { CARA_BOT } else { "" })
    }
    pub fn portada(&self) -> &str {
        self.banner_path.as_deref().unwrap_or(if self.id == BOT { PORTADA_BOT } else { "" })
    }
    pub fn nombre(&self) -> &str {
        if self.display_name.is_empty() { &self.username } else { &self.display_name }
    }
}
#[derive(Clone, Deserialize)]
pub struct Amistad {
    pub id: i64,
    pub requester: String,
    pub addressee: String,
    pub accepted: bool,
    #[serde(default)]
    pub since: Option<String>,
}
impl Amistad {
    pub fn otro(&self, yo: &str) -> &str {
        if self.requester == yo { &self.addressee } else { &self.requester }
    }
}
#[derive(Clone, Deserialize)]
pub struct Servidor {
    pub id: String,
    pub name: String,
    pub owner: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon_path: Option<String>,
    #[serde(default = "si")]
    pub invites_open: bool,
    #[serde(default = "si")]
    pub everyone_open: bool,
}
fn si() -> bool {
    true
}
#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Canal {
    pub id: String,
    pub server_id: Option<String>,
    pub name: String,
    pub dm_a: Option<String>,
    pub dm_b: Option<String>,
    pub category_id: Option<String>,
    pub topic: String,
    pub position: i64,
    pub private: bool,
    pub readonly: bool,
    pub kind: String,
    pub slowmode: i64,
    pub tts: bool,
    pub title: String,
    pub icon_path: Option<String>,
    pub owner: Option<String>,
}
#[derive(Deserialize)]
pub struct EnGrupo {
    pub id: i64,
    pub channel_id: String,
    pub user_id: String,
}
pub const VOZ: &str = "🔊";
impl Canal {
    /// Una conversación de varios amigos, sin servidor.
    pub fn es_grupo(&self) -> bool {
        self.server_id.is_none() && self.dm_a.is_none() && self.dm_b.is_none()
    }
    pub fn voz(&self) -> bool {
        self.kind == "voz" || self.name.starts_with(VOZ)
    }
    pub fn anuncios(&self) -> bool {
        self.kind == "anuncios"
    }
    pub fn nombre(&self) -> &str {
        self.name.strip_prefix(VOZ).unwrap_or(&self.name).trim()
    }
    pub fn icono(&self) -> &'static str {
        if self.voz() {
            "voz"
        } else if self.private {
            "candado"
        } else if self.readonly || self.anuncios() {
            "altavoz"
        } else {
            "almohadilla"
        }
    }
}
#[derive(Clone, Deserialize)]
pub struct Categoria {
    pub id: String,
    pub name: String,
}
#[derive(Clone, Deserialize)]
pub struct Miembro {
    pub user_id: String,
    #[serde(default)]
    pub muted_until: Option<String>,
}
#[derive(Clone, Deserialize)]
pub struct RolDe {
    pub user_id: String,
    pub role_id: String,
}
#[derive(Clone, Deserialize)]
pub struct RolCanal {
    pub channel_id: String,
    pub role_id: String,
}
pub const PERMISOS: [(&str, &str); 9] = [
    ("admin", "Administrador (todo)"),
    ("server", "Gestionar servidor"),
    ("channels", "Gestionar canales"),
    ("roles", "Gestionar rangos"),
    ("messages", "Borrar y fijar mensajes"),
    ("mute", "Silenciar miembros"),
    ("kick", "Expulsar"),
    ("ban", "Banear"),
    ("invite", "Crear invitaciones"),
];
#[derive(Clone, Deserialize)]
pub struct Rol {
    pub id: String,
    pub name: String,
    pub color: String,
    pub position: i64,
    #[serde(flatten)]
    pub resto: serde_json::Map<String, serde_json::Value>,
}
impl Rol {
    pub fn tiene(&self, p: &str) -> bool {
        self.resto.get(&format!("p_{p}")).and_then(|v| v.as_bool()).unwrap_or(false)
    }
}
#[derive(Clone, Default, Deserialize)]
pub struct Mensaje {
    pub id: i64,
    pub channel_id: String,
    pub user_id: String,
    pub content: String,
    pub created_at: String,
    #[serde(default)]
    pub edited_at: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub file_path: Option<String>,
    #[serde(default)]
    pub file_type: Option<String>,
    #[serde(default)]
    pub file_size: Option<i64>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub everyone: bool,
    #[serde(default)]
    pub card: Option<Tarjeta>,
    /// Aún no ha llegado al servidor.
    #[serde(skip)]
    pub pendiente: bool,
}
/// Lo que acompaña a los mensajes del bot: quién usó qué comando y sus botones.
#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Tarjeta {
    pub by: String,
    pub cmd: String,
    pub buttons: Vec<Boton>,
}
#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Boton {
    pub id: String,
    pub t: String,
    pub c: String,
    pub off: bool,
}
pub const PORTADA_BOT: &str = "interno/portada.png";
pub const CARA_BOT: &str = "interno/bot.png";
pub const BOT: &str = "b0700000-0000-4000-8000-000000000000";
impl Mensaje {
    pub fn es_nota(&self) -> bool {
        self.file_type.as_deref().is_some_and(|t| t.starts_with("audio/ogg") || t.starts_with("audio/webm"))
    }
    pub fn es_foto(&self) -> bool {
        self.file_type.as_deref().is_some_and(|t| t.starts_with("image/")) && self.file_size.unwrap_or(0) < 15 << 20
    }
}
#[derive(Clone, Deserialize)]
pub struct Reaccion {
    pub id: i64,
    pub message_id: i64,
    pub user_id: String,
    pub emoji: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Guardado {
    pub visto: i64,
    pub ultimo: String,
    pub ultimos: std::collections::HashMap<String, String>,
    pub sin_leer: std::collections::HashMap<String, u32>,
    pub silenciados: std::collections::HashSet<String>,
    pub volumenes: std::collections::HashMap<String, u32>,
    pub sonido: Sonido,
    pub micro: String,
    pub altavoz: String,
    pub limpieza: String,
    pub plegadas: std::collections::HashSet<String>,
    pub calidad: String,
    pub nitidez: bool,
    pub sin_sonido: bool,
    pub menciones: std::collections::HashMap<String, u32>,
    pub frase: String,
    /// Si se enseña a qué se está jugando; sin responder todavía, nada.
    pub jugar: Option<bool>,
    pub pulsar: bool,
    pub tecla: u32,
    pub umbral: u32,
    /// Los sonidos sueltos que no se quieren oír.
    pub callados: std::collections::HashSet<String>,
    /// Los avisos dicen quién escribe, pero no qué.
    pub sin_texto: bool,
    pub guia: bool,
    pub pantalla_muda: bool,
}
impl Guardado {
    pub fn tecla_de_hablar(&self) -> u32 {
        if self.tecla == 0 { b'V' as u32 } else { self.tecla }
    }
    pub fn usar_voz(&self) {
        voz::elegir(&self.micro, &self.altavoz);
        voz::hablar(if self.pulsar { self.tecla_de_hablar() } else { 0 }, if self.pulsar || self.umbral == 0 { 0.0 } else { 0.002 * 250f32.powf(self.umbral as f32 / 100.0) });
        voz::limpiar(match self.limpieza.as_str() {
            "nada" => 0,
            "voz" => 2,
            _ => 1,
        });
    }
}
pub const LIMPIEZA: [(&str, &str, &str); 3] = [
    ("ruido", "Quitar el ruido", "Calla el ventilador, el teclado y los ruidos de fondo. Va bien para casi todo el mundo."),
    ("voz", "Aislamiento de voz", "Deja pasar solo tu voz: calla también la tele y a la gente que hable más lejos que tú. Acerca el micrófono a la boca."),
    ("nada", "No quitar nada", "Tu micrófono tal cual, para música o micros de estudio."),
];
#[derive(Serialize, Deserialize)]
pub struct Sonido {
    pub estilo: String,
    pub volumen: u32,
}
impl Default for Sonido {
    fn default() -> Self {
        Self { estilo: "cristal".into(), volumen: 50 }
    }
}

/// Lo que cada persona conectada cuenta de sí misma.
#[derive(Clone, Default, PartialEq)]
pub struct Vivo {
    pub estado: String,
    pub voz: Option<String>,
    pub mudo: bool,
    pub sordo: bool,
    pub directo: bool,
    pub frase: String,
    pub juego: String,
    pub sello: String,
}
impl Vivo {
    pub fn de(metas: &[serde_json::Value]) -> Self {
        let Some(m) = metas.last() else { return Self { estado: "online".into(), ..Default::default() } };
        let t = |k: &str| metas.iter().rev().find_map(|m| m[k].as_str()).unwrap_or("").chars().filter(|c| !c.is_control()).take(60).collect::<String>();
        let v = metas.iter().rev().find(|m| m["voz"].is_string());
        let si = |k: &str| v.is_some_and(|v| v[k] == true);
        Self { estado: m["estado"].as_str().filter(|e| ["online", "ausente", "ocupado"].contains(e)).unwrap_or("online").into(), voz: v.and_then(|v| v["voz"].as_str()).map(Into::into), mudo: si("mudo"), sordo: si("sordo"), directo: si("directo"), frase: t("frase"), juego: t("juego"), sello: t("sello") }
    }
    /// Lo que se lee debajo de su nombre.
    pub fn lema(&self) -> String {
        if !self.juego.is_empty() { format!("🎮 {}", self.juego) } else { self.frase.clone() }
    }
}

#[derive(Clone)]
pub struct Detalle {
    pub s: Servidor,
    pub yo: String,
    pub roles: Vec<Rol>,
    pub miembros: Vec<Miembro>,
    pub de: Vec<RolDe>,
    pub categorias: Vec<Categoria>,
    pub permitidos: Vec<RolCanal>,
}
impl Detalle {
    pub fn roles_de<'a>(&'a self, u: &'a str) -> impl Iterator<Item = &'a Rol> + 'a {
        self.roles.iter().filter(move |r| self.de.iter().any(|x| x.user_id == u && x.role_id == r.id))
    }
    pub fn rango(&self, u: &str) -> i64 {
        if self.s.owner == u { 1_000_000 } else { self.roles_de(u).map(|r| r.position).max().unwrap_or(0) }
    }
    pub fn puede(&self, p: &str) -> bool {
        self.s.owner == self.yo || self.roles_de(&self.yo).any(|r| r.tiene("admin") || r.tiene(p))
    }
}

/// Separa la cita (id del mensaje citado) del texto.
pub fn partir(c: &str) -> (Option<i64>, &str) {
    let f = || {
        let (linea, resto) = c.strip_prefix("> ↩ @")?.split_once('\n')?;
        let n = linea.strip_suffix(']')?.rsplit_once(" [#")?.1.parse().ok()?;
        Some((Some(n), resto))
    };
    f().unwrap_or((None, c))
}
pub fn resumen(m: &Mensaje) -> String {
    let t = partir(&m.content).1.split("||").enumerate().map(|(i, x)| if i % 2 == 1 { "▒▒▒" } else { x }).collect::<String>();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() && m.es_nota() { "🎤 Nota de voz".into() } else if t.is_empty() { format!("📎 {}", m.file_name.as_deref().unwrap_or("Archivo")) } else { t.chars().take(140).collect() }
}
/// Lo último de una conversación, para la lista de mensajes.
#[derive(Clone, Deserialize)]
pub struct Ultimo {
    pub channel_id: String,
    pub id: i64,
    pub user_id: String,
    pub content: String,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub file_type: Option<String>,
    pub created_at: String,
}
impl Ultimo {
    pub fn de(m: &Mensaje) -> Self {
        Self { channel_id: m.channel_id.clone(), id: m.id, user_id: m.user_id.clone(), content: m.content.chars().take(400).collect(), file_name: m.file_name.clone(), file_type: m.file_type.clone(), created_at: m.created_at.clone() }
    }
    pub fn resumen(&self) -> String {
        resumen(&Mensaje { content: self.content.clone(), file_name: self.file_name.clone(), file_type: self.file_type.clone(), ..Default::default() })
    }
    /// «17:42», «ayer», «lun» o «03/11».
    pub fn cuando(&self) -> String {
        let (f, hoy) = (fecha(&self.created_at), chrono::Local::now().date_naive());
        match (hoy - f.date_naive()).num_days() {
            ..=0 => f.format("%H:%M").to_string(),
            1 => "ayer".into(),
            2..=6 => ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"][chrono::Datelike::weekday(&f).num_days_from_monday() as usize].into(),
            _ => f.format("%d/%m").to_string(),
        }
    }
}
pub fn citar(m: &Mensaje, usuario: &str) -> String {
    let r: String = resumen(m).replace('@', "").chars().take(50).collect();
    format!("> ↩ @{usuario}: {r} [#{}]\n", m.id)
}

pub fn fecha(iso: &str) -> chrono::DateTime<chrono::Local> {
    chrono::DateTime::parse_from_rfc3339(iso).map_or_else(|_| chrono::Local::now(), Into::into)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn citas() {
        assert_eq!(partir("> ↩ @ana: hola [#12]\nque tal"), (Some(12), "que tal"));
        assert_eq!(partir("> cita normal\nx"), (None, "> cita normal\nx"));
    }
}

#[cfg(test)]
mod reales {
    use super::*;
    fn lee<T: serde::de::DeserializeOwned>(v: &serde_json::Value, t: &str) {
        for x in v[t].as_array().into_iter().flatten() {
            if let Err(e) = serde_json::from_value::<T>(x.clone()) {
                panic!("{t} {}: {e}", x["id"]);
            }
        }
    }
    #[test]
    fn perfil_sin_fecha() {
        let p: Perfil = serde_json::from_str(r#"{"id":"a","username":"b","created_at":null}"#).unwrap();
        assert!(p.created_at.is_empty());
    }
    /// `REALES=volcado.json cargo test`: que la app entienda todas las filas de la base de verdad.
    #[test]
    fn filas_de_verdad() {
        let Ok(r) = std::env::var("REALES") else { return };
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(r).unwrap()).unwrap();
        let v = &v["rows"][0]["r"];
        assert!(v["profiles"].is_array());
        lee::<Perfil>(v, "profiles");
        lee::<Servidor>(v, "servers");
        lee::<Canal>(v, "channels");
        lee::<Amistad>(v, "friendships");
        lee::<Miembro>(v, "members");
        lee::<Rol>(v, "roles");
        lee::<RolDe>(v, "member_roles");
        lee::<Categoria>(v, "categories");
        lee::<RolCanal>(v, "channel_roles");
        lee::<Mensaje>(v, "messages");
        lee::<Reaccion>(v, "reactions");
        lee::<Ultimo>(v, "ultimos");
    }
}
