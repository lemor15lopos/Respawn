//! Lo que sale con el clic derecho (o al dejar el dedo puesto).
use crate::{datos::*, emojis, estado::{color, App, ESTADOS}, Cosa, Fila, Menu};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

struct Carta {
    titulo: String,
    l: Vec<Cosa>,
    emojis: Vec<String>,
    mensaje: String,
    uid: String,
    volumen: i32,
    corte: bool,
}
impl Carta {
    fn new() -> Self {
        Self { titulo: String::new(), l: vec![], emojis: vec![], mensaje: String::new(), uid: String::new(), volumen: -1, corte: false }
    }
    fn pon(&mut self, id: impl Into<SharedString>, texto: impl Into<SharedString>, icono: &str) -> &mut Cosa {
        let corte = std::mem::take(&mut self.corte) && !self.l.is_empty();
        self.l.push(Cosa { id: id.into(), texto: texto.into(), icono: icono.into(), corte, ..Default::default() });
        self.l.last_mut().unwrap()
    }
    fn mal(&mut self, id: impl Into<SharedString>, texto: impl Into<SharedString>, icono: &str) {
        self.pon(id, texto, icono).peligro = true;
    }
    fn mas(&mut self, id: impl Into<SharedString>, texto: impl Into<SharedString>, icono: &str) {
        self.pon(id, texto, icono).fija = true;
    }
}

impl App {
    pub fn menu(&self, tipo: &str, id: &str) {
        let mut c = Carta::new();
        match tipo {
            "mensaje" => self.menu_mensaje(&mut c, id),
            "canal" => self.menu_canal(&mut c, id),
            "grupo" => self.menu_grupo(&mut c, id),
            "titulo" => self.menu_categoria(&mut c, id),
            "servidor" => self.menu_servidor(&mut c, id),
            "persona" => self.menu_persona(&mut c, id),
            "rangos" => self.menu_rangos(&mut c, id),
            "silenciar" => {
                c.mas(format!("menu:persona:{id}"), "Volver", "izquierda");
                c.corte = true;
                for (n, t) in [(5, "5 minutos"), (10, "10 minutos"), (60, "1 hora"), (1440, "1 día"), (10080, "1 semana")] {
                    c.pon(format!("silenciar:{n}:{id}"), t, "reloj");
                }
            }
            "yo" => self.menu_yo(&mut c),
            _ => {}
        }
        let abre = !c.l.is_empty();
        let _ = self.bus.ventana.upgrade_in_event_loop(move |v| {
            let m = v.global::<Menu>();
            m.set_titulo(c.titulo.into());
            m.set_mensaje(c.mensaje.into());
            m.set_uid(c.uid.into());
            m.set_volumen(c.volumen);
            m.set_emojis(ModelRc::new(VecModel::from(c.emojis.into_iter().map(Into::into).collect::<Vec<SharedString>>())));
            m.set_l(ModelRc::new(VecModel::from(c.l)));
            m.set_abierto(abre);
        });
    }
    fn menu_mensaje(&self, c: &mut Carta, id: &str) {
        let Some(m) = self.mensajes.iter().find(|m| m.id.to_string() == id) else { return };
        let (mio, modera, escribe) = (m.user_id == self.yo.id, self.detalle.as_ref().is_some_and(|d| d.puede("messages")), self.puede_escribir().is_ok());
        c.mensaje = id.into();
        c.emojis = emojis::rapidas();
        c.emojis.extend(["🔥", "👀", "🎉"].iter().filter(|e| !c.emojis.iter().any(|x| x == *e)).take(1).map(|e| e.to_string()).collect::<Vec<_>>());
        let texto = !partir(&m.content).1.is_empty();
        if escribe {
            c.pon(format!("responder:{id}"), "Responder", "responder");
        }
        if mio && escribe {
            c.pon(format!("editando:{id}"), "Editar", "editar");
        }
        c.corte = true;
        if texto {
            c.pon(format!("copiar:{id}"), "Copiar el texto", "copiar");
            c.pon(format!("leer:{id}"), "Leer en voz alta", "altavoz");
        }
        if m.file_path.is_some() {
            c.pon(format!("bajar:{id}"), "Guardar el archivo", "bajar");
        }
        c.corte = true;
        if modera || (escribe && self.detalle.is_none()) {
            c.pon(format!("fijar:{id}"), if m.pinned { "Quitar de fijados" } else { if self.detalle.is_some() { "Fijar en el canal" } else { "Fijar el mensaje" } }, "fijar");
        }
        c.pon(format!("sin-leer:{id}"), "Marcar como no leído", "chat");
        if !mio {
            c.pon(format!("miembro:{}", m.user_id), format!("Ver a {}", self.nombre(&m.user_id)), "persona");
        }
        if mio || modera {
            c.corte = true;
            c.mal(format!("confirmar:borrar:{id}"), "Borrar el mensaje", "borrar");
        }
    }
    fn menu_grupo(&self, c: &mut Carta, id: &str) {
        let Some(x) = self.canales.get(id).filter(|x| x.es_grupo()) else { return };
        c.titulo = self.titulo(x);
        if self.guardado.sin_leer.contains_key(id) {
            c.pon(format!("leido:{id}"), "Marcar como leído", "leido");
        }
        let mudo = self.guardado.silenciados.contains(id);
        c.pon(format!("mudo:{id}"), if mudo { "Volver a avisar" } else { "Silenciar el grupo" }, if mudo { "campana" } else { "silencio" });
        c.pon(format!("grupo:{id}"), "Nombre, imagen y miembros", "amigos");
        c.pon(format!("grupo-mas:{id}"), "Añadir gente", "invitar");
        c.corte = true;
        c.mal(format!("confirmar:grupo-salir:{id}"), "Salir del grupo", "salir");
    }
    fn menu_canal(&self, c: &mut Carta, id: &str) {
        let (Some(d), Some(x)) = (&self.detalle, self.canales.get(id)) else { return };
        if self.guardado.sin_leer.contains_key(id) {
            c.pon(format!("leido:{id}"), "Marcar como leído", "leido");
        }
        if x.voz() {
            if self.en_llamada_de(id) { c.pon("colgar", "Salir de la voz", "telefono"); } else { c.pon(format!("hablar:{id}"), "Entrar en la voz", "voz"); }
        }
        let mudo = self.guardado.silenciados.contains(id);
        c.pon(format!("mudo:{id}"), if mudo { "Volver a avisar" } else { "Silenciar el canal" }, if mudo { "campana" } else { "silencio" });
        if d.s.invites_open || d.puede("invite") {
            c.pon("abrir:invitar", "Invitar a gente", "invitar");
        }
        if d.puede("channels") {
            c.corte = true;
            c.pon(format!("canal:{id}"), "Editar el canal", "ajustes");
            c.pon(format!("canal-mover:-1:{id}"), "Subir", "arriba");
            c.pon(format!("canal-mover:1:{id}"), "Bajar", "abajo");
            c.pon("abrir:crear", "Crear otro canal", "mas");
            c.corte = true;
            c.mal(format!("confirmar:canal-borrar:{id}"), "Borrar el canal", "borrar");
        }
    }
    fn menu_categoria(&self, c: &mut Carta, id: &str) {
        let Some(d) = self.detalle.as_ref().filter(|d| d.categorias.iter().any(|k| k.id == id)) else { return };
        c.pon(format!("plegar:{id}"), if self.guardado.plegadas.contains(id) { "Desplegar" } else { "Plegar" }, "derecha");
        c.pon("plegar-todo", "Plegar todas las categorías", "categoria");
        if d.puede("channels") {
            c.corte = true;
            c.pon("abrir:canal", "Crear un canal", "mas");
            c.pon(format!("categoria:{id}"), "Editar la categoría", "ajustes");
            c.pon(format!("categoria-subir:{id}"), "Subir", "arriba");
            c.corte = true;
            c.mal(format!("confirmar:categoria-borrar:{id}"), "Borrar la categoría", "borrar");
        }
    }
    fn menu_servidor(&self, c: &mut Carta, id: &str) {
        let id = if id.is_empty() { self.detalle.as_ref().map_or("", |d| &d.s.id) } else { id };
        let Some(s) = self.servidores.iter().find(|s| s.id == id) else { return };
        let suyo = s.owner == self.yo.id;
        let de = self.detalle.as_ref().or(self.detalles.get(id)).filter(|d| d.s.id == id);
        c.titulo = s.name.clone();
        if self.canales.values().any(|x| x.server_id.as_deref() == Some(id) && self.guardado.sin_leer.contains_key(&x.id)) {
            c.pon(format!("servidor-leido:{id}"), "Marcar todo como leído", "leido");
        }
        let mudo = self.guardado.silenciados.contains(id);
        c.pon(format!("mudo:{id}"), if mudo { "Volver a avisar" } else { "Silenciar el servidor" }, if mudo { "campana" } else { "silencio" });
        c.corte = true;
        if suyo || s.invites_open || de.is_some_and(|d| d.puede("invite")) {
            c.pon(format!("en:{id}:abrir:invitar"), "Invitar a gente", "invitar");
        }
        if suyo || de.is_some_and(|d| d.puede("channels")) {
            c.pon(format!("en:{id}:abrir:crear"), "Crear canal o categoría", "mas");
        }
        c.pon(format!("en:{id}:ajustes:General"), "Ajustes del servidor", "ajustes");
        if !suyo {
            c.corte = true;
            c.mal(format!("en:{id}:confirmar:servidor-salir"), "Salir del servidor", "salir");
        }
    }
    fn menu_persona(&self, c: &mut Carta, u: &str) {
        let Some(p) = self.perfiles.get(u) else { return };
        let yo = u == self.yo.id;
        c.titulo = p.nombre().into();
        c.uid = u.into();
        c.pon(format!("miembro:{u}"), if yo { "Ver mi perfil" } else { "Ver su perfil" }, "persona");
        let amistad = self.amistades.iter().find(|a| a.otro(&self.yo.id) == u);
        let amigo = amistad.is_some_and(|a| a.accepted);
        if amigo && !yo {
            c.pon(format!("dm:{u}"), "Enviar un mensaje", "chat");
            c.pon(format!("llamar:{u}"), "Llamar", "telefono");
        }
        if !yo && (self.detalle.is_some() || self.grupo_abierto().is_some()) && self.canal.is_some() && self.puede_escribir().is_ok() {
            c.pon(format!("mencionar:{u}"), "Mencionar", "arroba");
        }
        c.pon(format!("copiar-usuario:{u}"), "Copiar su usuario", "copiar");
        if yo {
            return;
        }
        if let Some(x) = self.dm(u).filter(|x| self.guardado.sin_leer.contains_key(&x.id)) {
            c.pon(format!("leido:{}", x.id), "Marcar como leído", "leido");
        }
        if let Some(x) = self.dm(u) {
            let mudo = self.guardado.silenciados.contains(&x.id);
            c.pon(format!("mudo:{}", x.id), if mudo { "Volver a avisarme" } else { "Silenciar sus mensajes" }, if mudo { "campana" } else { "silencio" });
        }
        if self.en_mi_llamada(u) {
            c.volumen = self.guardado.volumenes.get(u).copied().unwrap_or(100) as i32;
        }
        if p.is_bot {
            return;
        }
        c.corte = true;
        match amistad {
            Some(a) if a.accepted => c.mal(format!("confirmar:quitar:{}", a.id), "Quitar de amigos", "cerrar"),
            Some(a) if a.addressee == self.yo.id => drop(c.pon(format!("aceptar:{}", a.id), "Aceptar su solicitud", "si")),
            Some(a) => drop(c.pon(format!("quitar:{}", a.id), "Cancelar la solicitud", "cerrar")),
            None => drop(c.pon(format!("pedir:{u}"), "Añadir a amigos", "invitar")),
        }
        if self.bloqueados.contains(u) { c.pon(format!("desbloquear:{u}"), "Desbloquear", "si"); } else { c.mal(format!("confirmar:bloquear:{u}"), "Bloquear", "prohibido"); }
        if let Some(g) = self.grupo_abierto().filter(|g| g.owner.as_ref() == Some(&self.yo.id) && self.del_grupo(&g.id).contains(&u)) {
            c.corte = true;
            c.pon(format!("confirmar:grupo-dar:{}:{u}", g.id), "Dejar el grupo a su cargo", "estrella");
            c.mal(format!("confirmar:grupo-sacar:{}:{u}", g.id), "Sacar del grupo", "salir");
        }
        let Some(d) = self.detalle.as_ref().filter(|d| d.miembros.iter().any(|m| m.user_id == u)) else { return };
        c.corte = true;
        if self.rangos_mios().next().is_some() {
            c.mas(format!("menu:rangos:{u}"), "Rangos", "derecha");
        }
        if d.rango(u) < d.rango(&d.yo) {
            if d.puede("mute") {
                let callado = d.miembros.iter().any(|m| m.user_id == u && m.muted_until.as_deref().map(fecha).is_some_and(|f| f > chrono::Local::now()));
                if callado { c.pon(format!("silenciar:0:{u}"), "Quitarle el silencio", "campana"); } else { c.mas(format!("menu:silenciar:{u}"), "Silenciar en el servidor", "derecha"); }
            }
            if d.puede("kick") {
                c.mal(format!("confirmar:expulsar:{u}"), "Expulsar", "salir");
            }
            if d.puede("ban") {
                c.mal(format!("confirmar:banear:{u}"), "Banear", "prohibido");
            }
        }
    }
    /// Los rangos que puedo dar o quitar.
    fn rangos_mios(&self) -> impl Iterator<Item = &Rol> {
        self.detalle.iter().flat_map(|d| d.roles.iter().filter(|r| d.puede("roles") && r.position < d.rango(&d.yo)))
    }
    fn menu_rangos(&self, c: &mut Carta, u: &str) {
        let Some(d) = &self.detalle else { return };
        c.mas(format!("menu:persona:{u}"), "Volver", "izquierda");
        c.corte = true;
        for r in self.rangos_mios() {
            let x = c.pon(format!("rango:{}:{u}", r.id), &r.name, "punto");
            (x.tono, x.marcada, x.fija) = (color(&r.color), d.roles_de(u).any(|y| y.id == r.id), true);
        }
    }
    fn menu_yo(&self, c: &mut Carta) {
        for (e, t) in ESTADOS {
            let x = c.pon(format!("estado:{e}"), t, "punto");
            x.tono = color(match e { "online" => "#22c55e", "ausente" => "#f5b301", "ocupado" => "#ef4444", _ => "#6b7280" });
            x.marcada = self.yo.status == e;
            x.detalle = match e { "ocupado" => "No te llegan avisos ni llamadas", "invisible" => "Nadie sabe que estás", _ => "" }.into();
        }
        c.corte = true;
        c.pon("abrir:frase", if self.guardado.frase.is_empty() { "Poner un estado".to_string() } else { format!("Estado: {}", self.guardado.frase) }, "frase");
        c.corte = true;
        c.pon("abrir:yo", "Mi perfil y ajustes", "persona");
        c.pon("guia:0", "Cómo usar Respawn", "estrella");
        c.pon("abrir:atajos", "Atajos de teclado", "teclado");
        c.pon(format!("copiar-usuario:{}", self.yo.id), "Copiar mi usuario", "copiar");
    }
}

/// Una línea del registro, contada como la diría una persona, y su dibujo.
pub fn suceso(a: &str, t: &str) -> (String, &'static str) {
    let (verbo, cosa) = a.split_once(' ').unwrap_or((a, ""));
    match (verbo, cosa) {
        ("crear", x) => (format!("ha creado el {x} «{t}»"), "mas"),
        ("editar", x) => (format!("ha cambiado el {x} «{t}»"), "editar"),
        ("borrar", "avisos") => (format!("ha borrado los avisos de @{t}"), "borrar"),
        ("borrar", x) if x.ends_with(" mensajes") => (format!("ha borrado {x} en «{t}»"), "borrar"),
        ("borrar", x) => (format!("ha borrado el {x} «{t}»"), "borrar"),
        ("expulsar", _) => (format!("ha expulsado a @{t}"), "salir"),
        ("banear", _) => (format!("ha baneado a @{t}"), "prohibido"),
        ("silenciar", x) => (format!("ha silenciado {x} a @{t}"), "silencio"),
        ("quitar", "silencio") => (format!("ha quitado el silencio a @{t}"), "campana"),
        ("quitar", "ban") => (format!("ha quitado el ban a @{t}"), "si"),
        ("pasar", "servidor") => (format!("ha cedido el servidor a @{t}"), "estrella"),
        _ => (format!("{a} {t}"), "registro"),
    }
}

/// Dónde está cada ajuste, para poder buscarlo: lo que se lee, otras formas de llamarlo y su apartado.
const SITIO_DE: [(&str, &str, &str); 33] = [
    ("Cambiar foto", "avatar imagen perfil", "Mi perfil"), ("Cambiar portada", "banner cabecera", "Mi perfil"), ("Nombre visible", "apodo mote", "Mi perfil"), ("Sobre ti", "biografia descripcion", "Mi perfil"), ("Estado", "en linea ausente ocupado invisible", "Mi perfil"), ("Marco de la foto", "borde neon fuego arcoiris", "Mi perfil"), ("Color de tu nombre", "tono", "Mi perfil"),
    ("Tu usuario", "copiar arroba", "Cuenta"), ("Cambiar la contraseña", "clave seguridad", "Cuenta"), ("Sesiones abiertas", "aparatos dispositivos cerrar movil", "Cuenta"), ("Cómo usar Respawn", "guia tutorial ayuda", "Cuenta"), ("Eliminar mi cuenta", "borrar", "Cuenta"),
    ("Quién puede mandarte solicitudes", "amistad amigos", "Privacidad"), ("Que te metan en grupos", "amigos", "Privacidad"), ("Bloqueados", "desbloquear bloquear", "Privacidad"),
    ("Imagen de fondo", "foto", "Apariencia"), ("Temas", "claro oscuro neon", "Apariencia"), ("Tus colores", "principal botones barras", "Apariencia"), ("Letra", "fuente tipografia", "Apariencia"), ("Tamaño de los mensajes", "texto grande pequeno", "Apariencia"), ("Redondez", "esquinas bordes", "Apariencia"),
    ("Micrófono", "entrada dispositivo", "Voz y micrófono"), ("Auriculares o altavoces", "cascos salida dispositivo", "Voz y micrófono"), ("Quitar el ruido", "aislamiento fondo teclado ventilador", "Voz y micrófono"), ("Cuándo se te oye", "pulsar para hablar tecla", "Voz y micrófono"), ("Volumen mínimo", "sensibilidad umbral", "Voz y micrófono"), ("Probar el micrófono", "grabar escuchar", "Voz y micrófono"),
    ("Estilo de los sonidos", "cristal tono", "Sonidos y avisos"), ("Volumen de los sonidos", "bajo alto", "Sonidos y avisos"), ("Sonar al recibir mensajes", "silenciar notificacion", "Sonidos y avisos"), ("Sonido de las menciones", "arroba", "Sonidos y avisos"), ("Enseñar lo que dice el mensaje", "notificaciones aviso privacidad", "Sonidos y avisos"), ("Abrir Respawn al encender", "arrancar inicio windows", "Sonidos y avisos"),
];
pub fn buscar_ajuste(q: &str) -> Vec<Fila> {
    let q = emojis::llano(q.trim());
    if q.is_empty() {
        return vec![];
    }
    SITIO_DE.iter().filter(|x| q.split_whitespace().all(|p| emojis::llano(&format!("{} {} {}", x.0, x.1, x.2)).contains(p))).take(9).map(|x| Fila { id: format!("ajustes:{}", x.2).into(), texto: x.0.into(), detalle: x.2.into(), ..Default::default() }).collect()
}

impl App {
    /// Qué se va a hacer, qué pasa después y el botón que lo hace.
    pub fn confirmacion(&self, x: &str) -> (String, String, &'static str) {
        let p: Vec<&str> = x.split(':').collect();
        let ultimo = p.last().copied().unwrap_or("");
        let alguien = || self.nombre(ultimo);
        let servidor = || self.detalle.as_ref().map_or(String::new(), |d| d.s.name.clone());
        let canal = |i: &str| self.canales.get(i).map_or("el canal".to_string(), |c| format!("«{}»", c.nombre()));
        let (t, n, b): (String, String, &'static str) = match p[0] {
            "expulsar" => (format!("Expulsar a {}", alguien()), "Saldrá del servidor, pero podrá volver con una invitación.".into(), "Expulsar"),
            "banear" => (format!("Banear a {}", alguien()), "Saldrá del servidor y no podrá volver hasta que le quites el ban.".into(), "Banear"),
            "bloquear" => (format!("Bloquear a {}", alguien()), "No podrá escribirte ni llamarte. Puedes desbloquearle en Ajustes, en Privacidad.".into(), "Bloquear"),
            "quitar" => {
                let quien = self.amistades.iter().find(|a| a.id.to_string() == ultimo).map_or("esta persona".into(), |a| self.nombre(a.otro(&self.yo.id)));
                (format!("Quitar a {quien} de tus amigos"), "Los mensajes que tenéis no se borran.".into(), "Quitar de amigos")
            }
            "borrar" => {
                let m = self.mensajes.iter().find(|m| m.id.to_string() == ultimo).map(|m| m.content.chars().take(140).collect::<String>()).unwrap_or_default();
                ("Borrar el mensaje".into(), if m.trim().is_empty() { "Se borra para todos y no se puede recuperar.".into() } else { format!("«{}»\n\nSe borra para todos y no se puede recuperar.", m.trim()) }, "Borrar")
            }
            "canal-borrar" => (format!("Borrar {}", canal(ultimo)), "Se borran también todos sus mensajes y archivos. No se puede recuperar.".into(), "Borrar canal"),
            "categoria-borrar" => ("Borrar la categoría".into(), "Sus canales no se borran: se quedan sueltos arriba.".into(), "Borrar categoría"),
            "rol-borrar" => ("Borrar el rango".into(), "Quien lo tenga perderá su color y sus permisos.".into(), "Borrar rango"),
            "bot-borrar" => (format!("Borrar a {}", alguien()), "Su token dejará de valer. No se puede recuperar.".into(), "Borrar bot"),
            "grupo-dar" => (format!("Dejar el grupo a cargo de {}", alguien()), "Será quien pueda sacar a gente del grupo. Tú seguirás dentro.".into(), "Dejar a su cargo"),
            "grupo-sacar" => (format!("Sacar a {} del grupo", alguien()), "Dejará de ver los mensajes nuevos.".into(), "Sacar del grupo"),
            "grupo-salir" => (format!("Salir de {}", p.get(1).and_then(|g| self.canales.get(*g)).map_or("el grupo".into(), |g| self.titulo(g))), "Para volver, alguien del grupo tendrá que meterte.".into(), "Salir del grupo"),
            "servidor-borrar" => (format!("Borrar {}", servidor()), "Se borran para todos sus canales, mensajes y archivos. No se puede recuperar.".into(), "Borrar servidor"),
            "servidor-salir" => (format!("Salir de {}", servidor()), "Para volver necesitarás una invitación.".into(), "Salir del servidor"),
            "servidor-dar" => (format!("Ceder {} a {}", servidor(), alguien()), "Pasará a ser su dueño y podrá hasta borrarlo. Tú seguirás dentro, pero no podrás recuperarlo si no te lo devuelve.".into(), "Ceder el servidor"),
            "enlace-anular" => ("Anular el enlace permanente".into(), "Quien lo tenga ya no podrá entrar con él. La gente que ya está dentro sigue.".into(), "Anular el enlace"),
            "tema-original" => ("Volver al tema original".into(), "Se pierden los colores, la letra y el fondo que has puesto.".into(), "Volver al original"),
            _ => ("¿Seguro?".into(), "Esto no se puede deshacer.".into(), "Sí, continuar"),
        };
        (t, n, b)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn registro_y_buscador() {
        assert_eq!(suceso("crear canal", "general").0, "ha creado el canal «general»");
        assert_eq!(suceso("borrar 12 mensajes", "general").0, "ha borrado 12 mensajes en «general»");
        assert_eq!(suceso("silenciar 10 min", "bru").0, "ha silenciado 10 min a @bru");
        assert_eq!(suceso("bot: avisado", "bru").0, "bot: avisado bru");
        assert_eq!(buscar_ajuste("microfono ruido").len(), 1);
        assert_eq!(buscar_ajuste("CONTRASEÑA")[0].id, "ajustes:Cuenta");
        assert!(buscar_ajuste(" ").is_empty() && buscar_ajuste("zzz").is_empty());
    }
}
