//! Qué se ve en cada zona de la página. Todo el texto pasa por maud, que lo escapa.
use super::{local::l, zonas::{como, documento, lista, uno, Trozos}};
use crate::{caras, datos::{CARA_BOT, PORTADA_BOT}, Campo, Datos, Fila, Hablante, Mensaje, Menu, T};
use maud::{html, Markup, PreEscaped};
use nucleo::reloj::{lanzar, sleep, Duration};
use slint::{Color, Model, SharedString};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlDialogElement, HtmlElement, HtmlTextAreaElement, HtmlVideoElement};

macro_rules! iconos {
    ($($n:literal),* $(,)?) => { const ICONOS: &[(&str, &str)] = &[$(($n, include_str!(concat!("../../ui/iconos/", $n, ".svg")))),*]; };
}
iconos!("abajo", "ajustes", "almohadilla", "altavoz", "amigos", "ampliar", "archivo", "arriba", "arroba", "bajar", "borrar", "bot", "buscar", "camara", "campana", "candado", "cara", "cascos-no", "cascos", "cerrar", "chat", "clip", "colgar", "copiar", "derecha", "desplegar", "editar", "enlace", "enviar", "escudo", "estrella", "fijar", "frase", "invitar", "izquierda", "juego", "leido", "mas", "menu", "micro-no", "micro", "mundo", "ojo-no", "ojo", "paleta", "pantalla", "parar", "pausa", "persona", "plegar", "prohibido", "puntos", "rayo", "reaccion", "reducir", "registro", "reloj", "responder", "salir", "senal", "si", "silencio", "teclado", "telefono", "tocar", "ventana", "video", "voz");

/// Los dibujos se guardan una vez y se usan por su nombre.
pub fn dibujos() -> String {
    let mut s = String::from("<svg hidden>");
    for (n, t) in ICONOS {
        let Some((cab, dentro)) = t.split_once("viewBox").and_then(|x| x.1.split_once('>')) else { continue };
        let lleno = cab.contains("fill=\"#fff\"");
        s += &format!("<symbol id=\"i-{n}\" viewBox=\"0 0 24 24\"{}>{}</symbol>", if lleno { " fill=\"currentColor\" stroke=\"none\"" } else { "" }, dentro.trim_end().trim_end_matches("</svg>").replace("#fff", "currentColor"));
    }
    s + "</svg>"
}
pub fn ico(n: &str) -> PreEscaped<String> {
    let n = if n == "categoria" { "plegar" } else if ICONOS.iter().any(|x| x.0 == n) { n } else { "almohadilla" };
    PreEscaped(format!("<svg class=\"ico\" aria-hidden=\"true\"><use href=\"#i-{n}\"/></svg>"))
}
fn dir(ruta: &str) -> Option<String> {
    match ruta {
        CARA_BOT => Some("bot.png".into()),
        PORTADA_BOT => Some("bot-portada.png".into()),
        r => caras::valida(r).then(|| format!("{}/storage/v1/object/public/perfiles/{r}", nucleo::url())),
    }
}
pub struct Cara<'a> {
    pub letra: &'a str,
    pub tono: Color,
    pub ruta: &'a str,
    pub marco: &'a str,
    pub estado: &'a str,
}
fn cara(c: Cara, hace: Option<String>, carta: Option<String>) -> Markup {
    let foto = dir(c.ruta);
    let estilo = format!("color:{}{}", c.tono, foto.as_ref().map_or(String::new(), |f| format!(";background-image:url(\"{f}\")")));
    html! { span.ava.{(c.marco)} style=(estilo) data-a=[hace] data-menu=[carta] { @if foto.is_none() { (c.letra) } @if !c.estado.is_empty() { i.{(c.estado)} {} } } }
}
fn de_fila(f: &Fila) -> Cara<'_> {
    Cara { letra: &f.icono, tono: f.color, ruta: &f.cara, marco: &f.marco, estado: &f.estado }
}
fn globo(n: i32) -> Markup {
    html! { @if n > 0 { span.globo.fuerte { (if n > 99 { "99+".into() } else { n.to_string() }) } } }
}
/// Un botón que solo es un dibujo, con su nombre al pasar por encima.
fn plano(i: &str, nombre: &str, hace: &str, clase: &str) -> Markup {
    html! { button type="button" class=(format!("plano {clase}")) data-a=(hace) data-t=(nombre) aria-label=(nombre) { (ico(i)) } }
}
fn t(clave: &str, m: Markup) -> (String, String) {
    (clave.into(), m.into_string())
}
fn estrecho() -> bool {
    l().ancho.get() <= 700
}
pub fn quieto() {}

pub fn tema() -> Trozos {
    let Some(b) = documento().body() else { return vec![] };
    let (s, lleno) = (b.style(), |c: Color| Color { a: 255, ..c });
    let pon = |k: &str, v: String| drop(s.set_property(k, &v));
    for (k, c) in [("--fondo", T.get_base()), ("--fondo2", T.get_fondo2()), ("--panel", T.get_panel()), ("--texto", T.get_texto()), ("--suave", T.get_suave()), ("--acento", T.get_acento()), ("--acento2", T.get_verde())] {
        pon(k, lleno(c).to_string());
    }
    let (f, ajuste) = (Datos.get_fondo(), Datos.get_ajuste());
    pon("--radio", format!("{}px", T.get_radio()));
    pon("--tam", format!("{}px", T.get_tam()));
    pon("--fuente", T.get_letra().into());
    pon("--imagen", if f.url().is_empty() { "none".into() } else { format!("url(\"{}\")", f.url()) });
    pon("--alfa", format!("{}%", T.get_fondo2().a as u32 * 100 / 255));
    pon("--oscuro", Datos.get_oscuro().to_string());
    pon("--borroso", format!("{}px", l().borroso.get()));
    pon("--ajuste", ajuste.to_string());
    pon("--repite", if ajuste == "auto" { "repeat" } else { "no-repeat" }.into());
    let e = T.get_efecto();
    for x in ["cristal", "translucido", "synthwave"] {
        let _ = b.class_list().toggle_with_force(&format!("fx-{x}"), e == x);
    }
    let _ = b.class_list().toggle_with_force("compacto", T.get_compacto());
    let _ = b.class_list().toggle_with_force("con-fondo", !f.url().is_empty());
    if let Some(m) = uno("meta[name=theme-color]") {
        let _ = m.set_attribute("content", &lleno(T.get_base()).to_string());
    }
    vec![]
}
fn ver(sel: &str, si: bool) {
    if let Some(e) = uno(sel) {
        let _ = if si { e.remove_attribute("hidden") } else { e.set_attribute("hidden", "") };
    }
}
fn clase(sel: &str, c: &str, si: bool) {
    if let Some(e) = uno(sel) {
        let _ = e.class_list().toggle_with_force(c, si);
    }
}
/// Qué partes se enseñan según dónde se esté.
pub fn armazon() -> Trozos {
    let (p, canal, teatro) = (Datos.get_pantalla(), Datos.get_canal(), Datos.get_teatro() && aqui());
    ver("#carga", p == "cargando");
    ver("#login", p == "entrada");
    ver("#app", p == "app");
    ver("#conexion", Datos.get_sin_conexion());
    ver("#llamada", aqui());
    ver("#vacio", canal.is_empty());
    ver("#hilo", !canal.is_empty() && !teatro);
    ver("#pie", !canal.is_empty() && !teatro);
    clase("main", "teatro", teatro);
    clase("#app", "abierto", l().abierta.get());
    let n = Datos.get_nuevos_amigos() + lista(Datos.get_servidores()).iter().map(|s| s.nuevos).sum::<i32>();
    documento().set_title(&if n > 0 { format!("({n}) Respawn") } else { "Respawn".into() });
    vec![]
}
fn aqui() -> bool {
    Datos.get_en_llamada() && Datos.get_llamada_canal() == Datos.get_canal().as_str()
}

pub fn entrada() -> Trozos {
    let (crear, error, espera) = (l().crear.get(), Datos.get_error_entrada(), l().espera.get());
    let ventaja = |i: &str, a: &str, b: &str| html! { li { (ico(i)) b { (a) } small { (b) } } };
    let clave = |id: &str, nombre: &str, auto: &str| html! { label { (nombre) span.secreto { input id=(id) type="password" required minlength="6" autocomplete=(auto); button type="button" data-a="x:ver-clave" aria-label="Ver la contraseña" data-suya { (ico("ojo")) } } } };
    vec![
        t("presenta", html! { section.presenta {
            div.insignia { img src="icono.svg" alt="" width="44" height="44"; "Respawn" }
            h2 { "Tu escuadrón" br; "te espera." }
            ul { (ventaja("micro", "Voz, cámara y pantalla", "Con aislamiento del ruido de casa")) (ventaja("amigos", "Servidores para tu gente", "Canales, roles, bots y comandos")) (ventaja("rayo", "Consume muy poco", "La app: 130 MB como máximo")) }
        } }),
        t("datos", html! { section.datos {
            img.solo src="icono.svg" alt="" width="64" height="64";
            h1 { (if crear { "Crea tu cuenta" } else { "¡Hola otra vez!" }) }
            p { (if crear { "Es gratis y se tarda un minuto" } else { "Entra para seguir donde lo dejaste" }) }
            div.pestanas { button.sec[crear] type="button" data-a="x:modo:entrar" { "Entrar" } button.sec[!crear] type="button" data-a="x:modo:crear" { "Crear cuenta" } }
            @if crear { label data-k="usuario" { "Nombre de usuario" input #usuario autocomplete="username" autocapitalize="none" maxlength="20" required; } }
            label data-k="correo" { "Correo" input #email type="email" required autocomplete="email"; }
            (clave("clave", "Contraseña", if crear { "new-password" } else { "current-password" }))
            @if crear { (clave("repite", "Repite la contraseña", "new-password")) }
            output #aviso .bien[error.starts_with("Revisa")] { (error) }
            button #acceder disabled[espera] { (if espera { "Un momento…" } else if crear { "Crear cuenta" } else { "Entrar" }) }
        } }),
    ]
}
/// Cuando llega un fallo se puede volver a intentar.
pub fn tras_entrada() {
    if !Datos.get_error_entrada().is_empty() || Datos.get_pantalla() != "entrada" {
        l().espera.set(false);
    }
}

pub fn carril() -> Trozos {
    let boton = |nombre: &str, hace: String, activo: bool, dentro: Markup, n: i32, sin: bool, foto: Option<String>, carta: Option<String>| html! {
        button type="button" .activo[activo] .sinleer[sin] data-a=(hace) data-t=(nombre) data-lado="1" aria-label=(nombre) data-menu=[carta] style=[foto.map(|f| format!("background:center/cover url(\"{f}\")"))] { (dentro) (globo(n)) }
    };
    let mut s = vec![t("directos", boton("Mensajes directos", "s:".into(), Datos.get_en_amigos(), ico("amigos").into(), Datos.get_nuevos_amigos(), false, None, None)), t("raya", html! { hr; })];
    s.extend(lista(Datos.get_servidores()).iter().map(|x| {
        let foto = dir(&x.cara);
        t(&x.id, boton(&x.nombre, format!("s:{}", x.id), x.activo, html! { @if foto.is_none() { (x.siglas) } }, x.nuevos, x.sin_leer, foto, Some(format!("servidor|{}", x.id))))
    }));
    s.push(t("mas", boton("Crear o unirse a un servidor", "p:abrir:servidores".into(), false, ico("mas").into(), 0, false, None, None)));
    s.push(t("hueco", html! { span.hueco {} }));
    s.push(t("ir", boton("Ir a un chat · Ctrl+K", "p:abrir:ir".into(), false, ico("buscar").into(), 0, false, None, None)));
    s.push(t("tema", boton("Personalizar fondo y colores", "p:abrir:tema".into(), false, ico("paleta").into(), 0, false, None, None)));
    s
}
pub fn cartel() -> Trozos {
    if !Datos.get_en_servidor() {
        return vec![t("m", html! { div.cabecera { h2 { "Mensajes" } (plano("amigos", "Grupo nuevo", "p:abrir:grupo", "")) (plano("mas", "Añadir amigo", "p:abrir:amigo", "")) } })];
    }
    let foto = dir(&Datos.get_cara_servidor());
    vec![t("s", html! { div.cartel {
        button.cartel-abre type="button" data-a="x:carta:servidor|" {
            span.placa.grande style=[foto.as_ref().map(|f| format!("background:center/cover url(\"{f}\")"))] { @if foto.is_none() { (Datos.get_siglas_servidor()) } }
            span.cartel-texto { b.corto { (Datos.get_titulo_lista()) } small.corto { (Datos.get_gente_servidor()) } }
        }
        (plano("invitar", "Invitar", "p:abrir:invitar", "")) (plano("ajustes", "Ajustes del servidor", "p:ajustes:General", ""))
    } })]
}
fn iconos_voz(f: &Fila) -> Markup {
    html! { @if f.directo { b.vivo { "EN VIVO" } } @if f.mudo { (ico("micro-no")) } @if f.sordo { (ico("cascos-no")) } }
}
fn fila(f: &Fila, miembro: bool) -> Markup {
    let carta = (!f.id.is_empty()).then(|| format!("{}|{}", f.tipo, f.id));
    let hace = format!("f:{}|{}", if miembro { "miembro" } else { f.tipo.as_str() }, f.id);
    match f.tipo.as_str() {
        "titulo" if f.icono.is_empty() => html! { h3 { (f.texto) } },
        "titulo" => html! { button.categoria type="button" data-a=(hace) data-menu=[carta] aria-expanded=(f.icono != "cerrada") { (ico(if f.icono == "cerrada" { "derecha" } else { "plegar" })) (f.texto) } },
        "canal" => html! { button.sec.canal .activo[f.activo] .nuevo[f.nuevos > 0 || f.sin_leer] .mudo[f.apagada] type="button" data-a=(hace) data-menu=[carta.filter(|_| f.id != "nuevo")] { (ico(&f.icono)) span.corto { (f.texto) } (globo(f.nuevos)) } },
        _ if f.detalle == "Hablando" => html! { button.en-voz type="button" data-a=(format!("f:miembro|{}", f.id)) data-menu=[carta] { (cara(Cara { marco: "", estado: "", ..de_fila(f) }, None, None)) span.corto style=(format!("color:{}", f.color)) { (f.texto) } (iconos_voz(f)) } },
        _ => {
            let debajo = if f.detalle.is_empty() { &f.previa } else { &f.detalle };
            html! { div.sec.persona .activo[f.activo] .nuevo[f.nuevos > 0] .fuera[f.apagada && !f.activo] role="button" tabindex="0" data-a=(hace) data-menu=[carta] {
                (cara(Cara { estado: if f.viva { &f.estado } else { "no" }, ..de_fila(f) }, None, None))
                span.dos { span.renglon1 { b.corto style=(format!("color:{}", f.color)) { (f.texto) @if f.corona { " 👑" } } @if !f.cuando.is_empty() { time { (f.cuando) } } } @if !debajo.is_empty() { small.corto { (debajo) } } }
                (globo(f.nuevos))
                @if f.extra == "mia" { (plano("si", "Aceptar", &format!("p:aceptar:{}", f.solicitud), "bien")) }
                @if !f.solicitud.is_empty() { (plano("cerrar", if f.extra == "mia" { "Rechazar" } else { "Cancelar solicitud" }, &format!("p:quitar:{}", f.solicitud), "")) }
            } }
        }
    }
}
fn filas(l: Vec<Fila>, miembro: bool) -> Trozos {
    l.iter().map(|f| t(&format!("{}{}{}", f.tipo, f.id, if f.id.is_empty() { f.texto.as_str() } else { f.detalle.as_str() }), fila(f, miembro))).collect()
}
pub fn chats() -> Trozos {
    filas(lista(Datos.get_lista()), false)
}
pub fn yo() -> Trozos {
    let mut s = vec![];
    if Datos.get_en_llamada() {
        let (e, tiempo, red) = (Datos.get_llamada_estado(), Datos.get_llamada_tiempo(), Datos.get_llamada_red());
        s.push(t("voz", html! { div #barra-voz .regular[red == 2 || e != "En llamada"] .mala[red == 3] {
            span.senal data-t=(Datos.get_llamada_ping()) { (ico("senal")) }
            button.plano.donde type="button" data-a=(format!("p:ir:{}", Datos.get_llamada_canal())) { b { (e) } small { (tiempo) @if !tiempo.is_empty() { " · " } (Datos.get_llamada_sitio()) } }
            @if hay_pantalla() { (plano("pantalla", if Datos.get_pantalla_compartida() { "Dejar de compartir" } else { "Compartir pantalla" }, "x:pantalla", if Datos.get_pantalla_compartida() { "bien" } else { "" })) }
            (plano("colgar", "Colgar", "l:colgar", "mal"))
        } }));
    }
    let (letra, ruta, marco, estado) = (Datos.get_mi_letra(), Datos.get_mi_cara(), Datos.get_mi_marco(), Datos.get_mi_presencia());
    s.push(t("yo", html! { div.yo {
        button.quien-soy type="button" data-a="x:carta-arriba:yo|" aria-label="Tu estado y tu perfil" {
            (cara(Cara { letra: &letra, tono: Datos.get_mi_color(), ruta: &ruta, marco: &marco, estado: &estado }, None, None))
            span.dos { b.corto style=(format!("color:{}", Datos.get_mi_color())) { (Datos.get_yo()) } small.corto { (Datos.get_mi_estado()) } }
        }
        (plano(if Datos.get_mudo() { "micro-no" } else { "micro" }, if Datos.get_mudo() { "Activar el micrófono" } else { "Silenciarte" }, "l:mudo", if Datos.get_mudo() { "mal" } else { "" }))
        (plano(if Datos.get_sordo() { "cascos-no" } else { "cascos" }, if Datos.get_sordo() { "Volver a oír" } else { "Ensordecerte" }, "l:sordo", if Datos.get_sordo() { "mal" } else { "" }))
        (plano("ajustes", "Ajustes", "p:abrir:yo", ""))
    } }));
    s
}
pub fn hay_pantalla() -> bool {
    web_sys::window().map(|w| w.navigator()).and_then(|n| js_sys::Reflect::get(&n, &"mediaDevices".into()).ok()).is_some_and(|m| js_sys::Reflect::get(&m, &"getDisplayMedia".into()).is_ok_and(|f| f.is_function()))
}
pub fn cabecera() -> Trozos {
    let (canal, panel, en, c) = (Datos.get_canal(), Datos.get_panel(), Datos.get_en_servidor(), Datos.get_cara_chat());
    let gente = en || Datos.get_en_grupo();
    let hay = !canal.is_empty();
    let tema = Datos.get_tema();
    vec![t("c", html! { div.barra-chat {
        (plano("menu", "Menú", "x:lista", "menu"))
        @if hay { span #emblema { @if c.id.is_empty() { span.placa { (ico(&Datos.get_icono_canal())) } } @else { (cara(de_fila(&c), Some(format!("f:miembro|{}", c.id)), Some(format!("{}|{}", c.tipo, c.id)))) } } }
        b { (if hay { Datos.get_titulo() } else { "Respawn".into() }) }
        @if !tema.is_empty() { span #tema-canal { (tema) } }
        span.hueco {}
        @if hay {
            @if Datos.get_puede_llamar() { @if aqui() { (plano("colgar", "Colgar", "l:colgar", "mal")) } @else { (plano("telefono", if en { "Entrar a la voz de este canal" } else { "Llamar" }, "l:entrar", "bien")) } }
            (plano("buscar", "Buscar · Ctrl+F", "x:buscar", if panel == "buscar" { "activo" } else { "" }))
            (plano(if Datos.get_silenciado() { "silencio" } else { "campana" }, if Datos.get_silenciado() { "Volver a avisar de este chat" } else { "Silenciar este chat" }, &format!("p:mudo:{canal}"), "ancho"))
            (plano("fijar", "Mensajes fijados", "x:fijados", if panel == "fijados" { "ancho activo" } else { "ancho" }))
            @if gente { (plano("amigos", if l().gente.get() && panel.is_empty() { "Ocultar miembros" } else { "Ver miembros" }, "x:gente", if l().gente.get() && panel.is_empty() { "activo" } else { "" })) }
        }
    } })]
}

fn rotulo(texto: &str, mudo: bool, sordo: bool) -> Markup {
    html! { span.rotulo { @if mudo { (ico("micro-no")) } @if sordo { (ico("cascos-no")) } span.corto { (texto) } } }
}
fn volumen(uid: &str, v: i32) -> Markup {
    html! { label.nivel title="Volumen" { (ico("altavoz")) input type="range" min="0" max="400" value=(v) data-i=(format!("volumen:{uid}")); b { (v) " %" } } }
}
fn ficha_voz(h: &Hablante) -> Markup {
    html! { div.ficha .hablando[h.habla] .lejos[!h.unido] data-k=(h.id) style=(format!("--tono:{}", h.color)) data-menu=(format!("persona|{}", h.id)) {
        span.ondas { (cara(Cara { letra: &h.letra, tono: h.color, ruta: &h.cara, marco: "", estado: "" }, Some(format!("f:miembro|{}", h.id)), None)) }
        (rotulo(&h.nombre, h.mudo, h.sordo))
        @if h.volumen >= 0 { (volumen(&h.id, h.volumen)) }
    } }
}
fn mando(i: &str, nombre: &str, hace: &str, clase: &str) -> Markup {
    html! { button type="button" class=(format!("mando {clase}")) data-a=(hace) data-t=(nombre) aria-label=(nombre) { (ico(i)) } }
}
pub fn llamada() -> Trozos {
    if !aqui() {
        return vec![];
    }
    let (videos, gente, e) = (lista(Datos.get_videos()), lista(Datos.get_hablantes()), Datos.get_llamada_estado());
    let (mudo, sordo, cam, pan, teatro) = (Datos.get_mudo(), Datos.get_sordo(), Datos.get_camara(), Datos.get_pantalla_compartida(), Datos.get_teatro());
    vec![
        t("cinta", html! { div.cinta { i.punto .vivo[e == "En llamada"] {} b { (Datos.get_llamada_titulo()) } span { (e) } time { (Datos.get_llamada_tiempo()) } } }),
        t("escena", html! { @if videos.is_empty() { div.rejilla data-n=(gente.len()) { @for h in &gente { (ficha_voz(h)) } } } @else { div.escena { @for v in &videos {
            div.ficha.grande data-k=(v.flujo) data-a=(format!("x:grande:{}", v.flujo)) { video data-flujo=(v.flujo) .espejo[v.nombre == "Tú"] autoplay playsinline muted {} (rotulo(&v.nombre, false, false)) }
        } } } }),
        t("tira", html! { div.rejilla.tira hidden[videos.is_empty()] { @if !videos.is_empty() { @for h in &gente { (ficha_voz(h)) } } } }),
        t("mandos", html! { div.mandos {
            (mando(if mudo { "micro-no" } else { "micro" }, if mudo { "Activar micrófono" } else { "Silenciar micrófono" }, "l:mudo", if mudo { "apagado" } else { "" }))
            (mando(if sordo { "cascos-no" } else { "cascos" }, if sordo { "Volver a oír" } else { "Dejar de oír" }, "l:sordo", if sordo { "apagado" } else { "" }))
            (mando("camara", if cam { "Apagar cámara" } else { "Encender cámara" }, "l:cam", if cam { "encendido" } else { "" }))
            @if hay_pantalla() { (mando("pantalla", if pan { "Dejar de compartir" } else { "Compartir pantalla" }, "x:pantalla", if pan { "encendido" } else { "" })) }
            (mando("ajustes", "Micrófono y auriculares", "p:abrir:voz", ""))
            (mando(if teatro { "reducir" } else { "ampliar" }, if teatro { "Ver también el chat" } else { "Ampliar la llamada" }, "x:teatro", ""))
            (mando("colgar", "Colgar", "l:colgar", "rojo"))
        } }),
    ]
}
/// Cada vídeo, con lo que llega por la llamada.
pub fn videos() {
    l().medios.get();
    let Ok(todos) = documento().query_selector_all("video[data-flujo]") else { return };
    for v in (0..todos.length()).filter_map(|i| todos.get(i)?.dyn_into::<HtmlVideoElement>().ok()) {
        let m = voz::medio(&v.get_attribute("data-flujo").unwrap_or_default());
        if v.src_object().map(|x| x.id()) != m.as_ref().map(|x| x.id()) {
            v.set_src_object(m.as_ref());
            v.set_muted(true);
            let _ = v.play();
        }
    }
}

pub fn vacio() -> Trozos {
    if !Datos.get_canal().is_empty() {
        return vec![];
    }
    vec![
        t("saludo", html! { div.saludo { h2 { (Datos.get_saludo()) } p { (Datos.get_saludo2()) } } }),
        t("amigos", html! { div.amigos { @for a in lista(Datos.get_amigos()) {
            div.amigo .fuera[a.estado == "no"] data-k=(a.id) data-a=(format!("f:miembro|{}", a.id)) data-menu=(format!("persona|{}", a.id)) {
                (portada(&a.portada, a.tinte, a.color))
                (cara(Cara { letra: &a.letra, tono: a.color, ruta: &a.cara, marco: &a.marco, estado: &a.estado }, None, None))
                b.corto { (a.nombre) } small.corto { (a.detalle) }
                div.fila { button.sec type="button" data-a=(format!("p:dm:{}", a.id)) aria-label="Enviar mensaje" { (ico("chat")) } button type="button" data-a=(format!("p:llamar:{}", a.id)) aria-label="Llamar" { (ico("telefono")) } }
            }
        } } }),
        t("atajos", html! { div.fila.atajos { button.sec type="button" data-a="p:abrir:amigo" { "Añadir amigo" } button.sec type="button" data-a="p:abrir:grupo" { "Crear un grupo" } button.sec type="button" data-a="p:abrir:servidores" { "Crear o unirse a un servidor" } button.sec.ancho type="button" data-a="p:abrir:ir" { "Ir a un chat · Ctrl+K" } } }),
    ]
}
fn portada(ruta: &str, tinte: Color, tono: Color) -> Markup {
    html! { div.portada style=(match dir(ruta) { Some(f) => format!("background-image:url(\"{f}\")"), None => format!("background-color:{tinte};--tono:{tono}") }) {} }
}
pub fn principio() -> Trozos {
    if !Datos.get_principio() {
        return vec![];
    }
    let (c, n) = (Datos.get_cara_chat(), Datos.get_titulo());
    vec![t("i", html! { div.principio {
        @if c.id.is_empty() { span.placa.grande { (ico(&Datos.get_icono_canal())) } } @else { (cara(Cara { estado: "", ..de_fila(&c) }, Some(format!("f:miembro|{}", c.id)), None)) }
        h2 { (n) } p { @if Datos.get_en_servidor() { "Este es el principio del canal " (n) "." } @else if Datos.get_en_grupo() { "Este es el principio del grupo " (n) "." } @else { "Este es el principio de tu conversación con " (n) "." } }
    } })]
}

fn nota(m: &Mensaje) -> Markup {
    let v = Datos.get_version();
    let (onda, mia) = (lista(Datos.invoke_onda(m.ruta.clone(), v)), Datos.get_nota_id() == m.id.as_str());
    let (p, suena) = if mia { (Datos.get_nota_p() * onda.len() as f32, Datos.get_nota_suena()) } else { (0.0, false) };
    html! { div.nota-voz {
        button type="button" data-a=(format!("m:archivo|{}", m.id)) aria-label=(if suena { "Pausar" } else { "Reproducir la nota de voz" }) { (ico(if suena { "pausa" } else { "tocar" })) }
        div.medio { div.onda data-a=(format!("x:nota:{}", m.id)) { @for (i, x) in onda.iter().enumerate() { i.oida[(i as f32) < p] style=(format!("height:{}%", (x * 100.0).max(12.0) as i32)) {} } } small { (if mia { Datos.get_nota_t() } else { Datos.invoke_dura(m.ruta.clone(), v) }) } }
        (cara(Cara { letra: &m.letra, tono: m.color, ruta: &m.cara, marco: "", estado: "" }, None, None))
    } }
}
fn mensaje(m: &Mensaje, editando: bool) -> Markup {
    let (id, quien) = (&m.id, format!("f:miembro|{}", m.autor_id));
    let persona = format!("persona|{}", m.autor_id);
    let medida = |i: &slint::Image| { let (w, h) = i.medida(); (w > 1).then_some((w, h)) };
    html! { li #{"m" (id)} .seguido[m.seguido] .corte[m.corte] .nombrado[m.nombrado] .pendiente-de[m.pendiente] data-suya data-dia=[(!m.dia.is_empty()).then_some(&m.dia)] data-menu=[(!m.pendiente && !m.tapado).then(|| format!("mensaje|{id}"))] {
        @if m.seguido { span.alado { (m.hora) } } @else { (cara(Cara { letra: &m.letra, tono: m.color, ruta: &m.cara, marco: &m.marco, estado: "" }, Some(quien.clone()), Some(persona.clone()))) }
        div.cuerpo {
            @if !m.uso.is_empty() { small.uso { (m.uso) } }
            @if !m.cita.is_empty() { button.cita type="button" data-a=(format!("p:saltar:{}", m.cita_id)) { (ico("responder")) span.corto { (m.cita) } } }
            @if !m.seguido { div.cabeza { button.quien type="button" style=(format!("color:{}", m.color)) data-a=(quien) data-menu=(persona) { (m.autor) } @if m.bot { b.es-bot { "BOT" } } time { (m.hora) } @if m.fijado { (ico("fijar")) } } }
            @if editando { div.contenido.editor data-k="editor" { textarea data-i=(format!("edita:{id}")) data-foco rows="1" { (m.crudo) } div.fila.edicion { button.sec type="button" data-a="x:editar:" { "Cancelar" } button type="button" data-a=(format!("x:corregir:{id}")) { "Guardar" } } } }
            @else if m.tapado { button.tapado type="button" data-a=(format!("m:destapar|{id}")) { (m.texto) } }
            @else if !m.texto.is_empty() { div.contenido .enorme[m.enorme] { (PreEscaped(m.rico.0.to_string())) } }
            @if !m.foto.url().is_empty() { div.adjunto { button.foto type="button" data-a=(format!("m:ampliar|{id}")) { img src=(m.foto.url()) alt=(m.archivo) width=[medida(&m.foto).map(|x| x.0)] height=[medida(&m.foto).map(|x| x.1)]; } } }
            @if m.nota { (nota(m)) }
            @else if !m.archivo.is_empty() && m.foto.url().is_empty() { div.adjunto { button.archivo type="button" data-a=(format!("m:archivo|{id}")) data-t="Descargar" { (ico("archivo")) span.corto { (m.archivo) } } } }
            @if !m.v_url.is_empty() { a.vista href=(m.v_url) target="_blank" rel="noopener noreferrer" { small { (m.v_sitio) } @if !m.v_titulo.is_empty() { b { (m.v_titulo) } } @if !m.v_texto.is_empty() { p { (m.v_texto) } } @if !m.v_foto.url().is_empty() { img src=(m.v_foto.url()) alt="" width=[medida(&m.v_foto).map(|x| x.0)] height=[medida(&m.v_foto).map(|x| x.1)]; } } }
            @if m.botones.row_count() > 0 { div.botones { @for b in m.botones.iter() { button type="button" class=(match b.color.as_str() { "verde" => "b-verde", "rojo" => "b-rojo", "azul" => "", _ => "b-gris" }) disabled[b.apagado] data-a=(format!("p:bot-pulsa:{id}:{}", b.id)) { (b.texto) } } } }
            @if m.reacciones.row_count() > 0 { div.reacciones { @for c in m.reacciones.iter() { button.reaccion .mia[c.mia] type="button" data-k=(c.emoji) data-a=(format!("p:reaccion:{id}:{}", c.emoji)) { (c.emoji) b { (c.n) } } } button.reaccion data-k="+" type="button" data-a=(format!("x:reaccionar:{id}")) aria-label="Otra reacción" { (ico("reaccion")) } } }
        }
    } }
}
pub fn mensajes() -> Trozos {
    let editando = Datos.get_editando();
    lista(Datos.get_mensajes()).iter().map(|m| t(&m.id, mensaje(m, !editando.is_empty() && editando == m.id.as_str()))).collect()
}
/// La barra que sale al pasar por encima de un mensaje.
pub fn acciones(id: &str) -> String {
    let m = Datos.get_mensajes().iter().find(|m| m.id == id);
    let Some(m) = m.filter(|m| !m.pendiente && !m.tapado && Datos.get_editando() != m.id.as_str()) else { return String::new() };
    let escribe = Datos.get_puede_escribir();
    html! { div.acciones data-ajeno {
        @for e in lista(Datos.get_rapidas()) { button.plano type="button" data-a=(format!("p:reaccion:{id}:{e}")) data-t=(format!("Reaccionar con {e}")) { (e) } }
        (plano("reaccion", "Otra reacción", &format!("x:reaccionar:{id}"), ""))
        @if escribe { (plano("responder", "Responder", &format!("m:responder|{id}"), "")) }
        @if escribe && m.mio { (plano("editar", "Editar", &format!("x:editar:{id}"), "")) }
        (plano("puntos", "Más", &format!("x:carta:mensaje|{id}"), ""))
    } }.into_string()
}
pub fn cola() -> Trozos {
    let mut s = vec![];
    if Datos.get_cargando_chat() {
        s.push(t("carga", html! { div { @for _ in 0..7 { div.esqueleto {} } } }));
    }
    if Datos.get_hay_susurro() {
        s.push(t("susurro", html! { div #susurro { small { "RespawnIA · Solo lo ves tú" } div.contenido { (PreEscaped(Datos.get_susurro().0.to_string())) } button.plano type="button" data-a="x:susurro" { "Descartar" } } }));
    }
    s
}
/// Deja el chat donde toca: abajo del todo, donde estaba o en el mensaje buscado.
pub fn tras_mensajes() {
    let Some(h) = uno("#hilo") else { return };
    let canal = Datos.get_canal();
    if l().canal.get() != canal {
        l().canal.set(canal);
        l().pegado.set(true);
        l().emojis.set(false);
        l().sug.set(Default::default());
        Datos.set_llegados(0);
        Datos.set_panel("".into());
        if !super::tactil() {
            super::enfocar();
        }
    }
    let salto = Datos.get_salto();
    if let Some(e) = (!salto.is_empty()).then(|| documento().get_element_by_id(&format!("m{salto}"))).flatten() {
        l().pegado.set(false);
        Datos.set_destacado(salto.clone());
        Datos.set_salto("".into());
        lanzar(async move {
            sleep(Duration::from_millis(1800)).await;
            if Datos.get_destacado() == salto.as_str() {
                Datos.set_destacado("".into());
            }
        });
        let y = e.unchecked_ref::<HtmlElement>().offset_top() - h.client_height() / 2 + e.client_height() / 2;
        h.set_scroll_top(y);
        let _ = e.class_list().remove_1("destello");
        e.client_width();
        let _ = e.class_list().add_1("destello");
    } else if Datos.get_antepone() {
        Datos.set_antepone(false);
        if !l().pegado.get() {
            h.set_scroll_top(h.scroll_top() + h.scroll_height() - l().alto.get());
        }
    }
    colocar();
    if let Some(e) = documento().query_selector("#mensajes textarea[data-foco]").ok().flatten().filter(|e| !e.has_attribute("data-puesto")) {
        let _ = e.set_attribute("data-puesto", "");
        let c: HtmlTextAreaElement = e.unchecked_into();
        super::crecer(&c);
        let _ = c.focus();
        let n = c.value().encode_utf16().count() as u32;
        let _ = c.set_selection_range(n, n);
    }
}
pub fn colocar() {
    let Some(h) = uno("#hilo") else { return };
    if l().pegado.get() {
        h.set_scroll_top(h.scroll_height());
    }
    l().alto.set(h.scroll_height());
}
pub fn bajar() -> Trozos {
    let n = Datos.get_llegados();
    if l().pegado.get() || Datos.get_canal().is_empty() || Datos.get_teatro() && aqui() {
        return vec![];
    }
    vec![t("b", html! { button #bajar .hay[n > 0] type="button" data-a="x:bajar" { (ico("abajo")) (match n { 0 => "Ir a lo último".into(), 1 => "1 nuevo".to_string(), n => format!("{n} nuevos") }) } })]
}

pub fn antes() -> Trozos {
    let mut s = vec![];
    let r = Datos.get_respondiendo();
    if !r.is_empty() {
        s.push(t("r", html! { div #respondiendo { (ico("responder")) span.corto { (r) } (plano("cerrar", "Cancelar respuesta", "m:no-responder|", "")) } }));
    }
    let a = lista(Datos.get_lista_adjuntos());
    if !a.is_empty() {
        s.push(t("a", html! { div #pendientes { @for (i, a) in a.iter().enumerate() {
            div.pendiente data-k=(format!("{}{i}", a.nombre)) { @if a.foto.url().is_empty() { (ico(if a.nombre == "nota-de-voz.ogg" { "micro" } else { "archivo" })) } @else { img src=(a.foto.url()) alt=""; } span.dos { b.corto { (if a.nombre == "nota-de-voz.ogg" { "Nota de voz" } else { &a.nombre }) } small { (a.peso) } } (plano("cerrar", "Quitar", &format!("x:quitar:{i}"), "")) }
        } } }));
    }
    s
}
pub fn sugerencias() -> Trozos {
    let (l2, cual) = (lista(l().sug.get()), l().cual.get());
    ver("#sugerencias", !l2.is_empty());
    clase("#sugerencias", "ordenes", l2.first().is_some_and(|f| f.tipo == "orden"));
    l2.iter().enumerate().map(|(i, f)| t(&i.to_string(), html! { button.opcion .activo[i as i32 == cual] type="button" role="option" data-a=(format!("x:usar:{i}")) {
        @if f.tipo == "persona" { (cara(Cara { estado: "", marco: "", ..de_fila(f) }, None, None)) }
        b { (f.texto) } small.corto { @if f.tipo == "persona" { "@" } (f.detalle) } @if !f.extra.is_empty() { em { (f.extra) } }
    } })).collect()
}
pub fn emojis() -> Trozos {
    let si = l().emojis.get();
    ver("#emojis", si);
    if !si {
        return vec![];
    }
    let q = l().emoji.get();
    let g = lista(Datos.invoke_emojis(q.clone(), 9999));
    const GRUPOS: [(&str, &str); 9] = [("🕘", "Recientes"), ("😀", "Caras"), ("👋", "Gente y gestos"), ("🐻", "Animales y naturaleza"), ("🍔", "Comida"), ("🚗", "Viajes y lugares"), ("⚽", "Juegos y actividades"), ("💡", "Objetos"), ("❤️", "Símbolos")];
    vec![
        t("q", html! { input type="search" placeholder="Buscar emoji" data-i="emoji" data-foco aria-label="Buscar emoji" autocomplete="off"; }),
        t("g", html! { div.grupos { @for (e, n) in GRUPOS { button.plano type="button" data-a=(format!("x:grupo:{n}")) data-t=(n) { (e) } } } }),
        t("l", html! { div.rejas { @if g.is_empty() { p.nota { "Ningún emoji se llama así" } } @for f in &g { @if f.titulo.is_empty() { div.reja { @for e in f.l.iter() { button.plano type="button" data-a=(format!("x:emoji:{e}")) { (e) } } } } @else { h3 data-g=(f.titulo) { (f.titulo) } } } } }),
        t("p", html! { small.sobre data-fijo { "Elige un emoji" } }),
    ]
}
pub fn redactor() -> Trozos {
    let (puede, pista, graba) = (Datos.get_puede_escribir(), Datos.get_pista(), Datos.get_grabando());
    if let Some(c) = como::<HtmlTextAreaElement>("#texto") {
        c.set_disabled(!puede);
        c.set_placeholder(&pista);
        let b = Datos.get_borrador();
        if c.value() != b.as_str() {
            c.set_value(&b);
            super::crecer(&c);
        }
    }
    clase("#voz", "grabando", graba);
    if let Some(e) = uno("#voz") {
        let nombre = if graba { "Terminar la nota" } else { "Nota de voz" };
        let _ = e.set_attribute("data-t", nombre);
        let _ = e.set_attribute("aria-label", nombre);
        e.set_inner_html(&ico(if graba { "parar" } else { "micro" }).0);
    }
    clase("#pie", "soltando", Datos.get_soltando());
    clase("#hilo", "soltar", Datos.get_soltando());
    vec![]
}
pub fn escribiendo() -> Trozos {
    vec![t("e", html! { span { (Datos.get_escribiendo()) } })]
}

pub fn lado() -> Trozos {
    let (canal, panel) = (Datos.get_canal(), Datos.get_panel());
    let busca = !panel.is_empty();
    let gente = (Datos.get_en_servidor() || Datos.get_en_grupo()) && l().gente.get();
    ver("#miembros", !canal.is_empty() && (busca || gente) && (busca || l().ancho.get() > 999 || l().asomado.get()));
    clase("#miembros", "hallados", busca);
    if canal.is_empty() || !busca {
        return if gente { filas(lista(Datos.get_miembros()), true) } else { vec![] };
    }
    let (buscar, todo, nota) = (panel == "buscar", Datos.get_hallar_todo(), Datos.get_hallado_nota());
    let mut s = vec![t("cab", html! { div.cabecera { h2 { (if buscar { "Buscar" } else { "Mensajes fijados" }) } (plano("cerrar", "Cerrar", "x:panel:", "")) } })];
    if buscar {
        s.push(t("q", html! { input type="search" placeholder="Qué quieres encontrar" data-i="hallar" data-foco value=(Datos.get_hallar()) enterkeyhint="search" autocomplete="off"; }));
        if Datos.get_en_servidor() {
            s.push(t("donde", html! { div.pestanas { button.sec[todo] type="button" data-a="x:todo:0" { "Este canal" } button.sec[!todo] type="button" data-a="x:todo:1" { "Todo el servidor" } } }));
        }
    }
    if !nota.is_empty() {
        s.push(t("nota", html! { p.nota { (nota) } }));
    }
    s.extend(lista(Datos.get_hallados()).iter().map(|h| t(&h.id, html! { button.hallado type="button" data-a=(format!("p:{}", h.id)) {
        (cara(Cara { letra: &h.letra, tono: h.color, ruta: &h.cara, marco: "", estado: "" }, None, None))
        span.dos { span.renglon1 { b.corto style=(format!("color:{}", h.color)) { (h.autor) } time { (h.cuando) } } @if !h.donde.is_empty() { small { "# " (h.donde) } } span { (h.texto) } }
    } })));
    s
}
/// Pone el cursor donde se va a escribir, una sola vez.
pub fn foco(sel: &str) {
    if let Some(e) = uno(&format!("{sel} [data-foco]:not([data-puesto])")) {
        let _ = e.set_attribute("data-puesto", "");
        if !super::tactil() {
            let _ = e.unchecked_into::<HtmlElement>().focus();
        }
    }
}

const SECCIONES: [(&str, &str, &str); 14] = [("Mi perfil", "cara", "Así te ven los demás"), ("Cuenta", "persona", "Contraseña, aparatos y la guía de uso"), ("Privacidad", "candado", "Quién puede escribirte y a quién bloqueas"), ("Apariencia", "paleta", "Fondo, temas, colores y letra"), ("Voz y micrófono", "micro", "Qué micrófono usas y qué se oye de tu casa"), ("Sonidos y avisos", "campana", "Cómo suena Respawn y cuándo te avisa"),
    ("General", "ajustes", "Nombre, icono e invitaciones"), ("Canales", "almohadilla", "Pulsa en uno para cambiarlo"), ("Rangos", "escudo", "Quién puede hacer qué"), ("Miembros", "amigos", "La gente del servidor"), ("Bot", "bot", "Modera, responde dudas y da la bienvenida"), ("Bots", "bot", "Haz los tuyos, sin saber programar"),
    ("Registro", "registro", "Lo que han cambiado los moderadores"), ("Baneados", "prohibido", "Quién no puede volver a entrar")];
fn seccion(n: &str) -> (&'static str, &'static str) {
    SECCIONES.iter().find(|x| x.0 == n).map_or(("ajustes", ""), |x| (x.1, x.2))
}
fn nombre(n: &str) -> &str {
    match n { "Bot" => "RespawnIA", "Bots" => "Tus bots", n => n }
}
/// Si es un apartado de los ajustes y no algo abierto desde uno de ellos.
fn portada_de_seccion(titulo: &str) -> bool {
    titulo == "Tus ajustes" || titulo.starts_with("Ajustes de ")
}
pub fn dialogo_lados() -> Trozos {
    let (p, i) = (lista(Datos.get_pestanas()), Datos.get_pestana());
    ver("#dlg-nav", !p.is_empty());
    clase("#dlg", "ajustes", !p.is_empty());
    clase("#dlg", "lateral", Datos.get_lateral());
    let mio = p.first().is_some_and(|x| x == "Mi perfil");
    let mut s = vec![t("quien", html! { b.corto { (if mio { "Tus ajustes".into() } else { Datos.get_titulo_lista() }) } })];
    if mio {
        s.push(t("busca", html! { input type="search" id="busca-ajuste" placeholder="Buscar un ajuste" aria-label="Buscar un ajuste" data-i="ajuste" autocomplete="off"; }));
        let q = l().ajuste.get();
        if !q.trim().is_empty() {
            let r = lista(Datos.invoke_ajustes_que(q));
            s.push(t("hallados", html! { @if r.is_empty() { p.nota { "Nada coincide." } } @for f in &r { button.hallado-ajuste type="button" data-a=(format!("p:{}", f.id)) { (ico(seccion(&f.detalle).0)) span { b.corto { (f.texto) } small.corto { (f.detalle) } } } } }));
            return s;
        }
    }
    for (n, x) in p.iter().enumerate() {
        if x == "Bot" || x == "Registro" {
            s.push(t(&format!("raya{x}"), html! { hr; }));
        }
        s.push(t(x, html! { button type="button" .activo[n as i32 == i] data-a=(format!("p:ajustes:{x}")) { (ico(seccion(x).0)) (nombre(x)) } }));
    }
    if mio {
        s.extend([t("hueco", html! { span.hueco {} }), t("salir", html! { button.salir type="button" data-a="p:salir" { (ico("salir")) "Cerrar sesión" } }), t("version", html! { small.nota { "Respawn " (Datos.get_mi_version()) } })]);
    }
    s
}
pub fn dialogo() -> Trozos {
    if !Datos.get_dialogo() {
        return vec![];
    }
    let (titulo, p, ajustes) = (Datos.get_dialogo_titulo(), lista(Datos.get_pestanas()), Datos.get_pestanas().row_count() > 0);
    let s = p.get(Datos.get_pestana() as usize).cloned().unwrap_or_default();
    let dentro = ajustes && !portada_de_seccion(&titulo);
    let mut r = vec![t("cab", html! { header.cabecera {
        @if dentro { (plano("izquierda", "Volver", &format!("p:ajustes:{s}"), "")) }
        div { h2 { (if ajustes && !dentro { nombre(&s) } else { &titulo }) } @if ajustes && !dentro { small { (seccion(&s).1) } } }
        (plano("cerrar", "Cerrar", "x:cerrar", ""))
    } })];
    r.extend(lista(Datos.get_campos()).iter().enumerate().filter(|(_, c)| !(ajustes && c.id == "salir" && !estrecho()) && (c.id.is_empty() || c.id != Datos.get_guarda())).map(|(i, c)| t(&format!("{titulo}{s}{i}{}{}", c.tipo, c.id), campo(i, c))));
    if Datos.get_cambiado() {
        let mal = Datos.get_insiste();
        r.push(t("sin-guardar", html! { div.sin-guardar .mal[mal] role="status" { b { (if mal { "Guarda o descarta antes de seguir" } else { "Tienes cambios sin guardar" }) } button.sec type="button" data-a="p:descartar" { "Descartar" } button type="button" data-a=(format!("p:{}", Datos.get_guarda())) { (Datos.get_guarda_texto()) } } }));
    }
    r
}
// El aviso de cierre llega más tarde: si lo hemos cerrado nosotros, no debe cerrar la ventana que se abra después
thread_local!(pub static CERRADO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
pub fn tras_dialogo() {
    let (Some(d), si) = (como::<HtmlDialogElement>("#dlg"), Datos.get_dialogo()) else { return };
    if si && !d.open() {
        let _ = if Datos.get_lateral() { d.show_modal() } else { d.show_modal() };
        super::al_frente();
    } else if !si && d.open() {
        CERRADO.set(true);
        d.close();
    }
    if si {
        foco("#dlg-hoja");
        super::recorte::colocar();
    }
}
fn tono(v: &str) -> Color {
    Datos.invoke_tono(v.into())
}
fn campo(i: usize, c: &Campo) -> Markup {
    let o = lista(c.opciones.clone());
    let op = |n: usize| o.get(n).cloned().unwrap_or_default();
    let clave = format!("campo:{i}");
    match c.tipo.as_str() {
        "titulo" => html! { h3 { (c.texto) } },
        "vacio" => html! { div.vacio { i { (ico(&op(0))) } p { (c.texto) } } },
        "nota" => html! { p.nota { (c.texto) } },
        "texto" => html! { label { (c.texto) input value=(c.valor) placeholder=(op(0)) data-i=(clave) data-foco[i == 0] autocomplete="off" maxlength="300"; } },
        "secreto" => html! { label { (c.texto) input type="password" data-i=(clave) autocomplete=(if c.id == "nueva" { "new-password" } else { "current-password" }) maxlength="72"; } },
        "area" => html! { label { (c.texto) textarea rows="4" data-i=(clave) { (c.valor) } } },
        "color" => html! { label { (c.texto) input type="color" value=(c.valor) data-i=(clave); } },
        "casilla" => html! { label.linea { input type="checkbox" checked[c.marcado] data-i=(clave); @if op(0) == "cara" { (cara(Cara { letra: &op(2), tono: tono(&op(3)), ruta: &op(1), marco: "", estado: "" }, None, None)) } span { (c.texto) @if !c.valor.is_empty() { small { (c.valor) } } } } },
        "barra" => {
            let (min, max) = (c.indice / 1000, c.indice % 1000);
            html! { label.barra { span.par { (c.texto) output { (c.valor) } } input type="range" min=(min) max=(max) value=(c.valor) data-i=(clave) data-fin=[c.marcado.then(|| op(0))]; } }
        }
        "lista" => html! { label { (c.texto) select data-i=(clave) { @for (n, x) in o.iter().enumerate() { option selected[n as i32 == c.indice] { (x) } } } } },
        "opcion" => html! { div.opciones { @for (n, x) in o.chunks_exact(2).enumerate() { label.opcion { input type="radio" name=(clave) value=(n) checked[n as i32 == c.indice] data-i=(clave); span { b { (x[0]) } small { (x[1]) } } } } } },
        "par" => html! { div.fila { @for (n, x) in o.chunks_exact(2).enumerate() { button type="button" .sec[n > 0 || !c.valor.is_empty()] data-a=(format!("p:{}", x[0])) { (x[1]) } } } },
        "boton" | "flojo" | "peligro" => html! { button type="button" .sec[c.tipo == "flojo"] .peligro[c.tipo == "peligro"] data-a=(format!("p:{}", c.id)) { (c.texto) } },
        "fila" => {
            let clase = op(0);
            if clase == "teclado" {
                return html! { div.atajo { span { (c.texto) } kbd { (c.valor) } } };
            }
            html! { div.renglon .grupo[clase == "categoria"] { button.sec type="button" disabled[c.id.is_empty()] data-a=(format!("p:{}", c.id)) {
                @if clase == "cara" { (cara(Cara { letra: &op(2), tono: tono(&op(3)), ruta: &op(1), marco: "", estado: "" }, None, None)) } @else if clase == "punto" { i.punto style=(format!("background:{}", tono(&op(1)))) {} } @else { (ico(&clase)) }
                span { b.corto { (c.texto) } @if !c.valor.is_empty() && clase != "categoria" { small.corto { (c.valor) } } }
                @if !c.id.is_empty() && clase != "categoria" { (ico("derecha")) } @else if clase == "punto" { (ico("candado")) }
            } @if clase == "categoria" && !op(1).is_empty() { (plano("arriba", "Subir la categoría", &format!("p:{}", op(1)), "")) } } }
        }
        "cara" => {
            let que = |x: &str| (!c.id.is_empty()).then(|| format!("p:foto-elegir:{}", if c.id == "servidor" { "servidor" } else { x }));
            html! { div.ficha-cara { div.portada-boton .cambiable[!c.id.is_empty()] data-a=[que("portada")] { (portada(&op(0), tono(&op(1)), tono(&op(2)))) } (cara(Cara { letra: &c.texto, tono: tono(&op(2)), ruta: &c.valor, marco: &op(3), estado: &op(4) }, que("avatar"), None)) } }
        }
        "ficha" => html! { div.ficha-perfil { h3 style=(format!("color:{}", tono(&op(1)))) { (c.texto) } small { (c.valor) } @if !op(0).is_empty() { p { (op(0)) } } } },
        "subir" => {
            let puesta = !Datos.get_fondo().url().is_empty();
            html! { button.subir .puesta[puesta] type="button" data-a="p:fondo-elegir" { @if puesta { span { "Cambiar imagen" } } @else { b { "Poner una imagen de fondo" } small { "Pulsa aquí y elige una foto" } } } }
        }
        "temas" => html! { div.colores { @for (n, x) in o.chunks_exact(5).enumerate() { button.muestra .activo[x[0] == c.texto] type="button" data-a=(format!("p:tema-poner:{n}")) style=(format!("background:linear-gradient(135deg,{0} 55%,{1});color:{2}", tono(&x[1]), tono(&x[2]), tono(&x[4]))) { (x[0]) i style=(format!("background:{}", tono(&x[3]))) {} } } } },
        "colores" => html! { div.colores { @for x in o.chunks_exact(3) { label { (x[1]) input type="color" value=(x[2]) data-i=(format!("suelto:{}", x[0])) data-fin="tema-guardar"; } } } },
        "recorte" => html! { div class=(format!("recorte {}", c.texto)) { div.marco data-recorte { img src=(Datos.get_recorte().url()) alt="" draggable="false" data-suya; } input type="range" min="100" max="400" value="100" data-i="acercar" aria-label="Acercar"; } },
        "saltador" => {
            let (q, n) = (l().sitio.get(), l().sitio_n.get());
            let s = lista(Datos.invoke_sitios(q));
            html! { div.saltador { input type="search" placeholder="Amigo, canal o servidor" data-i="sitio" data-foco autocomplete="off"; div.resultados { @if s.is_empty() { p.nota { "Nada coincide." } } @for (i, f) in s.iter().enumerate() {
                button.opcion .activo[i as i32 == n] type="button" data-a=(format!("p:{}", f.id)) { @if f.tipo == "persona" { (cara(Cara { marco: "", ..de_fila(f) }, None, None)) } @else { (ico(&f.icono)) } b.corto { (f.texto) } small.corto { (f.detalle) } (globo(f.nuevos)) }
            } } } }
        }
        _ => html! { span hidden {} },
    }
}

pub fn visor() -> Trozos {
    let g = Datos.get_grande();
    if g.is_empty() {
        return vec![];
    }
    if g.starts_with("foto:") {
        return vec![t("foto", html! { div.foto-grande data-a="x:cerrar-grande" { img src=(Datos.get_grande_foto().url()) alt=""; } }), t("bajar", html! { div.fila { button.sec type="button" data-a="p:bajar-foto" { "Descargar" } button type="button" data-a="x:cerrar-grande" { "Cerrar" } } })];
    }
    let v = lista(Datos.get_videos()).into_iter().find(|v| v.flujo == g.as_str());
    let (mudo, sordo, llena) = (Datos.get_mudo(), Datos.get_sordo(), l().completa.get());
    vec![
        t("video", html! { video data-flujo=(g) data-a="x:nada" data-doble="x:completa" autoplay playsinline muted {} }),
        t("mandos", html! { div.mandos-video {
            b.corto { (v.map_or(SharedString::default(), |v| v.nombre)) } span.hueco {}
            (mando(if mudo { "micro-no" } else { "micro" }, if mudo { "Activar micrófono" } else { "Silenciar micrófono" }, "l:mudo", if mudo { "apagado" } else { "" }))
            (mando(if sordo { "cascos-no" } else { "cascos" }, if sordo { "Volver a oír" } else { "Dejar de oír" }, "l:sordo", if sordo { "apagado" } else { "" }))
            @if Datos.get_grande_volumen() >= 0 { label.nivel title="Sonido de la pantalla" { (ico("altavoz")) input type="range" min="0" max="200" value=(Datos.get_grande_volumen()) data-i=(format!("sonido:{g}")) aria-label="Sonido de la pantalla"; } }
            (mando(if llena { "reducir" } else { "ampliar" }, if llena { "Salir de pantalla completa · F" } else { "Pantalla completa · F" }, "x:completa", ""))
            (mando("cerrar", "Volver a la llamada · Esc", "x:cerrar-grande", ""))
        } }),
    ]
}
pub fn tras_visor() {
    videos();
    let (Some(d), g) = (como::<HtmlDialogElement>("#visor"), Datos.get_grande()) else { return };
    let _ = d.class_list().toggle_with_force("video", !g.is_empty() && !g.starts_with("foto:"));
    if !g.is_empty() && !d.open() {
        let _ = d.show_modal();
        super::al_frente();
    } else if g.is_empty() && d.open() {
        if documento().fullscreen_element().is_some() {
            documento().exit_fullscreen();
        }
        d.close();
    }
}
pub fn entrante() -> Trozos {
    let n = Datos.get_entrante();
    if n.is_empty() {
        return vec![];
    }
    vec![t("e", html! { div.llamando { span.ondas { span.ava { (ico("telefono")) } } h2 { (n) } p { "Te está llamando" } div.fila { button.con-icono.peligro type="button" data-a="l:rechazar" { (ico("colgar")) "Rechazar" } button.con-icono.contestar type="button" data-a="l:contestar" { (ico("telefono")) "Contestar" } } } })]
}
pub fn tras_entrante() {
    let (Some(d), si) = (como::<HtmlDialogElement>("#entrante"), !Datos.get_entrante().is_empty()) else { return };
    if si && !d.open() {
        let _ = d.show_modal();
    } else if !si && d.open() {
        d.close();
    }
}
pub fn asomar(sel: &str, si: bool) {
    let Some(e) = uno(sel).map(|e| e.unchecked_into::<HtmlElement>()) else { return };
    if e.matches(":popover-open").unwrap_or(false) != si {
        let _ = if si { e.show_popover() } else { e.hide_popover() };
    }
}
pub fn carta() -> Trozos {
    if !Menu.get_abierto() {
        return vec![];
    }
    let (titulo, e, m, v) = (Menu.get_titulo(), lista(Menu.get_emojis()), Menu.get_mensaje(), Menu.get_volumen());
    let mut s = vec![];
    if !e.is_empty() {
        s.push(t("e", html! { div.rapidas { @for x in &e { button.plano type="button" data-a=(format!("p:reaccion:{m}:{x}")) { (x) } } button.plano type="button" data-a=(format!("x:reaccionar:{m}")) aria-label="Otra reacción" { (ico("reaccion")) } } }));
    }
    if !titulo.is_empty() {
        s.push(t("t", html! { small.corto { (titulo) } }));
    }
    for c in lista(Menu.get_l()) {
        if c.corte {
            s.push(t(&format!("raya{}", c.id), html! { hr; }));
        }
        s.push(t(&c.id, html! { button.cosa .peligro[c.peligro] type="button" role="menuitem" data-a=(format!("p:{}", c.id)) data-sigue[c.fija] {
            @if c.icono == "punto" { i.punto style=(format!("background:{}", c.tono)) {} }
            span { (c.texto) @if !c.detalle.is_empty() { small { (c.detalle) } } }
            @if c.marcada { (ico("si")) } @else if !c.icono.is_empty() && c.icono != "punto" { (ico(&c.icono)) }
        } }));
    }
    if v >= 0 {
        s.push(t("v", html! { label.barra { span.par { "Volumen" output { (v) " %" } } input type="range" min="0" max="400" value=(v) data-i=(format!("volumen:{}", Menu.get_uid())); } }));
    }
    s
}
pub fn tras_carta() {
    let si = Menu.get_abierto();
    Menu.get_l();
    asomar("#carta", si);
    let (Some(c), Some(v)) = (uno("#carta").map(|e| e.unchecked_into::<HtmlElement>()), web_sys::window()) else { return };
    if !si {
        return;
    }
    let n = |x: Result<wasm_bindgen::JsValue, _>| x.ok().and_then(|x: wasm_bindgen::JsValue| x.as_f64()).unwrap_or(0.0);
    let (w, h) = (n(v.inner_width()), n(v.inner_height()));
    let r = c.get_bounding_client_rect();
    let movil = w <= 700.0;
    let _ = c.style().set_property("left", &format!("{}px", if movil { 8.0 } else { l().x.get().min(w - r.width() - 8.0).max(8.0) }));
    let _ = c.style().set_property("top", &format!("{}px", if movil { h - r.height() - 8.0 } else { l().y.get().min(h - r.height() - 8.0).max(8.0) }));
}
pub fn tostada() -> Trozos {
    let a = Datos.get_aviso();
    if a.is_empty() { vec![] } else { vec![t("a", html! { div { (a) } })] }
}
pub fn tras_tostada() {
    let si = !Datos.get_aviso().is_empty();
    asomar("#tostadas", false);
    asomar("#tostadas", si);
}
pub fn elemento(e: &web_sys::EventTarget) -> Option<Element> {
    e.dyn_ref::<Element>().cloned().or_else(|| e.dyn_ref::<web_sys::Node>()?.parent_element())
}
/// Coloca la pista junto a lo que explica, sin salirse de la página.
pub fn al_lado(p: &HtmlElement, x: &Element) {
    let (r, m) = (x.get_bounding_client_rect(), p.get_bounding_client_rect());
    let w = l().ancho.get() as f64;
    let (a, b) = if x.has_attribute("data-lado") { (r.right() + 12.0, r.top() + (r.height() - m.height()) / 2.0) } else { (r.left() + (r.width() - m.width()) / 2.0, if r.top() < 64.0 { r.bottom() + 7.0 } else { r.top() - m.height() - 7.0 }) };
    let _ = p.style().set_property("left", &format!("{}px", a.min(w - m.width() - 6.0).max(6.0)));
    let _ = p.style().set_property("top", &format!("{b}px"));
}
