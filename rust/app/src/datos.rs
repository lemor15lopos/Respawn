use serde::{Deserialize, Serialize};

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
}
impl Perfil {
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
}
pub const VOZ: &str = "🔊";
impl Canal {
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
#[derive(Clone, Deserialize)]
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
}
impl Guardado {
    pub fn usar_voz(&self) {
        voz::elegir(&self.micro, &self.altavoz);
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
