//! Ratón, teclado, dedos y archivos: todo se escucha una vez en la página y se traduce a órdenes.
use super::{a_html, abierto_algo, estrecho, local::l, recorte, rueda, sistema, vista::{self, elemento}, zonas::{como, documento, uno}};
use crate::{estado::Accion, Bus, Datos, Fila, Menu};
use nucleo::reloj::{lanzar, sleep, Duration};
use slint::{Model, SharedString};
use std::cell::{Cell, RefCell};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{ClipboardEvent, DragEvent, Element, Event, EventTarget, HtmlDialogElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent, MessageEvent, MouseEvent, PointerEvent, WheelEvent};

thread_local! {
    static TRAGA: Cell<bool> = const { Cell::new(false) };
    static DEDO: Cell<u32> = const { Cell::new(0) };
    static PISTA: Cell<u32> = const { Cell::new(0) };
    static DEDO_EN: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static ENCIMA: RefCell<Option<Element>> = const { RefCell::new(None) };
}
fn en<E: JsCast + 'static>(o: &EventTarget, n: &str, f: impl Fn(E) + 'static) {
    let c = Closure::<dyn Fn(Event)>::new(move |e: Event| f(e.unchecked_into()));
    let _ = o.add_event_listener_with_callback_and_bool(n, c.as_ref().unchecked_ref(), ["scroll", "cancel", "close"].contains(&n));
    c.forget();
}
fn donde(e: &Event) -> Option<Element> {
    elemento(&e.target()?)
}

pub fn oir(bus: &Bus) {
    let (d, v) = (documento(), web_sys::window().unwrap());
    let b = bus.clone();
    en(&d, "click", move |e: MouseEvent| clic(&b, &e));
    let b = bus.clone();
    en(&d, "dblclick", move |e: MouseEvent| {
        if let Some((x, a)) = donde(&e).and_then(|t| rueda(&t, "[data-doble]")).and_then(|x| Some((x.clone(), x.get_attribute("data-doble")?))) {
            hacer(&b, &a, &x, 0.0);
        }
    });
    en(&d, "contextmenu", |e: MouseEvent| {
        if let Some(t) = donde(&e).filter(|t| rueda(t, "input,textarea,a,.contenido img").is_none()) {
            if pedir_carta(&t, e.client_x(), e.client_y()) {
                e.prevent_default();
            }
        }
    });
    let b = bus.clone();
    en(&d, "keydown", move |e: KeyboardEvent| tecla(&b, &e));
    en(&d, "input", entra);
    en(&d, "change", |e: Event| {
        if let Some(f) = donde(&e).and_then(|t| t.get_attribute("data-fin")) {
            Datos.invoke_pulsar(f.as_str().into());
        }
    });
    en(&d, "submit", |e: Event| {
        e.prevent_default();
        match donde(&e).map(|f| f.id()).as_deref() {
            Some("login") => entrar(),
            Some("enviar") => mandar(),
            _ => {
                if let Some(b) = uno("#dlg-hoja>button:not(.sec):not(.peligro)") {
                    a_html(b).click();
                }
            }
        }
    });
    en(&d, "cancel", |e: Event| match donde(&e).map(|f| f.id()).as_deref() {
        Some("dlg") => {
            e.prevent_default();
            Datos.set_dialogo(false);
        }
        Some("visor") => {
            e.prevent_default();
            Datos.set_grande("".into());
        }
        Some("entrante") => e.prevent_default(),
        _ => {}
    });
    en(&d, "close", |e: Event| if donde(&e).is_some_and(|f| f.id() == "dlg") && !super::vista::CERRADO.take() {
        Datos.set_dialogo(false);
    });
    en(&d, "scroll", |e: Event| {
        let Some(h) = donde(&e).filter(|h| h.id() == "hilo") else { return };
        let abajo = h.scroll_height() - h.scroll_top() - h.client_height() < 60;
        l().pegado.set(abajo);
        if abajo {
            Datos.set_llegados(0);
        }
        if h.scroll_top() < 300 {
            Datos.invoke_mas();
        }
    });
    en(&d, "pointerover", |e: PointerEvent| encima(&e));
    en(&d, "pointerout", |_: PointerEvent| quitar_pista());
    en(&d, "pointerdown", |e: PointerEvent| {
        quitar_pista();
        let Some(t) = donde(&e) else { return };
        if rueda(&t, "[data-recorte]").is_some() {
            return recorte::empezar(&e);
        }
        if e.pointer_type() == "touch" {
            let n = DEDO.get() + 1;
            DEDO.set(n);
            DEDO_EN.set((e.client_x(), e.client_y()));
            lanzar(async move {
                sleep(Duration::from_millis(450)).await;
                if DEDO.get() == n && !Menu.get_abierto() && pedir_carta(&t, DEDO_EN.get().0, DEDO_EN.get().1) {
                    TRAGA.set(true);
                }
            });
        }
    });
    en(&d, "pointermove", |e: PointerEvent| {
        let (x, y) = DEDO_EN.get();
        if (e.client_x() - x).abs() + (e.client_y() - y).abs() > 14 {
            DEDO.set(DEDO.get() + 1);
        }
        recorte::seguir(&e);
        despertar();
    });
    for n in ["pointerup", "pointercancel"] {
        en(&d, n, |_: PointerEvent| {
            DEDO.set(DEDO.get() + 1);
            recorte::soltar();
        });
    }
    en(&d, "wheel", |e: WheelEvent| if donde(&e).and_then(|t| rueda(&t, "[data-recorte]")).is_some() {
        recorte::rueda(e.delta_y());
    });
    let trae = |e: &DragEvent| e.data_transfer().is_some_and(|t| t.types().iter().any(|x| x == "Files"));
    en(&d, "dragover", move |e: DragEvent| if trae(&e) {
        e.prevent_default();
        Datos.set_soltando(!abierto_algo() && !Datos.get_canal().is_empty());
    });
    en(&d, "dragleave", |e: DragEvent| if e.related_target().is_none() {
        Datos.set_soltando(false);
    });
    let b = bus.clone();
    en(&d, "drop", move |e: DragEvent| if trae(&e) {
        e.prevent_default();
        Datos.set_soltando(false);
        adjuntar(&b, e.data_transfer());
    });
    let b = bus.clone();
    en(&d, "paste", move |e: ClipboardEvent| if e.clipboard_data().and_then(|c| c.files()).is_some_and(|f| f.length() > 0) && !abierto_algo() {
        e.prevent_default();
        adjuntar(&b, e.clipboard_data());
    });
    en(&d, "visibilitychange", |_: Event| super::zonas::repasar());
    en(&d, "fullscreenchange", |_: Event| l().completa.set(documento().fullscreen_element().is_some()));
    let medir = || {
        let v = web_sys::window().unwrap();
        l().ancho.set(v.inner_width().ok().and_then(|x| x.as_f64()).unwrap_or(1200.0) as i32);
    };
    medir();
    en(&v, "resize", move |_: Event| medir());
    if let Some(p) = v.visual_viewport() {
        // En iPhone el teclado tapa la página en vez de encogerla.
        let q = p.clone();
        en(&p, "resize", move |_: Event| {
            let _ = documento().document_element().map(|e| a_html(e).style().set_property("--alto", &format!("{}px", q.height())));
            let _ = web_sys::window().map(|v| v.scroll_to_with_x_and_y(0.0, 0.0));
            vista::colocar();
        });
    }
    let b = bus.clone();
    en(&v, "pagehide", move |_: Event| if Datos.get_en_llamada() {
        b.enviar(Accion::Llamada("colgar".into()));
    });
    en(&v, "popstate", |_: Event| {
        if Menu.get_abierto() { Menu.set_abierto(false) } else if Datos.get_dialogo() { Datos.set_dialogo(false) } else if !Datos.get_grande().is_empty() { Datos.set_grande("".into()) } else { l().abierta.set(true) }
    });
    let mira = Closure::<dyn Fn()>::new(vista::colocar);
    if let Ok(o) = web_sys::ResizeObserver::new(mira.as_ref().unchecked_ref()) {
        ["#hilo", "#mensajes"].iter().filter_map(|s| uno(s)).for_each(|e| o.observe(&e));
    }
    mira.forget();
    if let Ok(s) = js_sys::Reflect::get(&v.navigator(), &"serviceWorker".into()) {
        if !s.is_undefined() {
            let s: web_sys::ServiceWorkerContainer = s.unchecked_into();
            let _ = s.register("sw.js");
            let b = bus.clone();
            en(&s, "message", move |e: MessageEvent| {
                let t = |k: &str| js_sys::Reflect::get(&e.data(), &k.into()).ok().and_then(|x| x.as_string()).unwrap_or_default();
                match t("accion").as_str() {
                    a @ ("contestar" | "rechazar") => b.enviar(Accion::Llamada(a.into())),
                    _ => b.enviar(Accion::Fila("canal".into(), t("canal"))),
                }
            });
        }
    }
}
fn adjuntar(bus: &Bus, d: Option<web_sys::DataTransfer>) {
    let p = d.and_then(|d| d.files()).map(|f| sistema::elegidos(&f)).unwrap_or_default();
    if !p.is_empty() {
        bus.enviar(Accion::Adjuntos(p));
    }
}
fn pedir_carta(t: &Element, x: i32, y: i32) -> bool {
    let Some(a) = rueda(t, "[data-menu]").and_then(|e| e.get_attribute("data-menu")) else { return false };
    carta(&a, x as f64, y as f64);
    true
}
fn carta(a: &str, x: f64, y: f64) {
    let (t, i) = a.split_once('|').unwrap_or((a, ""));
    l().x.set(x);
    l().y.set(y);
    Menu.invoke_pide(t.into(), i.into());
}
fn quitar_pista() {
    PISTA.set(PISTA.get() + 1);
    vista::asomar("#pista", false);
}
fn encima(e: &PointerEvent) {
    let Some(t) = donde(e).filter(|_| e.pointer_type() == "mouse") else { return };
    if let Some(m) = rueda(&t, "#mensajes>li") {
        ENCIMA.with_borrow_mut(|x| {
            if x.as_ref() != Some(&m) || m.last_element_child().is_none_or(|a| !a.has_attribute("data-ajeno")) {
                if let Some(a) = x.take().and_then(|v| v.query_selector(":scope>[data-ajeno]").ok()?) {
                    a.remove();
                }
                let _ = m.insert_adjacent_html("beforeend", &vista::acciones(m.id().trim_start_matches('m')));
                *x = Some(m);
            }
        });
    }
    if let (Some(e), Some(p)) = (rueda(&t, "#emojis .reja button"), uno("#emojis .sobre")) {
        let g = e.text_content().unwrap_or_default();
        p.set_text_content(Some(&format!("{g}  {}", Datos.invoke_emoji_nombre(g.as_str().into()))));
    }
    let Some((x, texto)) = rueda(&t, "[data-t]").and_then(|x| Some((x.clone(), x.get_attribute("data-t")?))) else { return };
    let n = PISTA.get() + 1;
    PISTA.set(n);
    lanzar(async move {
        sleep(Duration::from_millis(350)).await;
        let Some(p) = uno("#pista").filter(|_| PISTA.get() == n && !texto.is_empty() && x.is_connected() && !Menu.get_abierto()) else { return };
        p.set_text_content(Some(&texto));
        vista::asomar("#pista", true);
        vista::al_lado(&a_html(p), &x);
    });
}
/// Los mandos del vídeo se esconden si no se mueve el ratón.
fn despertar() {
    thread_local!(static N: Cell<u32> = const { Cell::new(0) });
    let Some(v) = uno("#visor.video") else { return };
    let n = N.get() + 1;
    N.set(n);
    let _ = v.class_list().remove_1("quieto");
    lanzar(async move {
        sleep(Duration::from_secs(3)).await;
        if N.get() == n {
            let _ = v.class_list().add_1("quieto");
        }
    });
}

fn clic(bus: &Bus, e: &MouseEvent) {
    if TRAGA.replace(false) {
        e.prevent_default();
        return;
    }
    let Some(t) = donde(e) else { return };
    if Menu.get_abierto() && rueda(&t, "#carta").is_none() {
        Menu.set_abierto(false);
        if estrecho() {
            return e.prevent_default();
        }
    }
    if l().emojis.get() && rueda(&t, "#emojis,#cara,[data-a^='x:reaccionar']").is_none() {
        cerrar_emojis();
    }
    if let Some(d) = t.dyn_ref::<HtmlDialogElement>() {
        let r = d.get_bounding_client_rect();
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        let fuera = e.detail() > 0 && (x < r.left() || x > r.right() || y < r.top() || y > r.bottom());
        match d.id().as_str() {
            "dlg" if fuera => Datos.invoke_fuera(),
            "visor" if fuera => Datos.set_grande("".into()),
            _ => {}
        }
        return;
    }
    if let Some(s) = rueda(&t, ".spoiler:not(.visto)") {
        e.prevent_default();
        let _ = s.class_list().add_1("visto");
        return;
    }
    if let Some(a) = rueda(&t, "a[href]") {
        let u = a.get_attribute("href").unwrap_or_default();
        if u.contains("invitacion=") && nucleo::codigo_invitacion(&u).is_some() {
            e.prevent_default();
            bus.enviar(Accion::Externo(u));
        }
        return;
    }
    let Some(x) = rueda(&t, "[data-a]").filter(|x| !x.has_attribute("disabled")) else { return };
    let r = x.get_bounding_client_rect();
    hacer(bus, &x.get_attribute("data-a").unwrap_or_default(), &x, ((e.client_x() as f64 - r.left()) / r.width().max(1.0)).clamp(0.0, 1.0));
}
fn hacer(bus: &Bus, a: &str, x: &Element, parte: f64) {
    let (tipo, r) = a.split_once(':').unwrap_or((a, ""));
    let (p, q) = r.split_once('|').unwrap_or((r, ""));
    let (p, q): (SharedString, SharedString) = (p.into(), q.into());
    if rueda(x, "#carta").is_some() && !x.has_attribute("data-sigue") {
        Menu.set_abierto(false);
    }
    match tipo {
        "p" => {
            limpiar_busca();
            Datos.invoke_pulsar(r.into())
        }
        "f" => {
            let entra = estrecho() && ["canal", "persona", "grupo"].contains(&p.as_str()) && l().abierta.get();
            Datos.invoke_fila(p, q);
            if entra {
                al_chat();
            }
        }
        "s" => Datos.invoke_servidor(p),
        "l" => Datos.invoke_llamada(p),
        "m" => Datos.invoke_mensaje(p, q),
        _ => propio(bus, r, x, parte),
    }
}
/// En el móvil se ve la lista o el chat; «atrás» vuelve a la lista.
fn al_chat() {
    l().abierta.set(false);
    let _ = web_sys::window().and_then(|w| w.history().ok()).map(|h| h.push_state_with_url(&JsValue::NULL, "", None));
}
fn cerrar_emojis() {
    l().emojis.set(false);
    l().emoji.set("".into());
    Datos.set_reaccionando("".into());
}
fn propio(bus: &Bus, r: &str, x: &Element, parte: f64) {
    let (que, r) = r.split_once(':').unwrap_or((r, ""));
    let caja = x.get_bounding_client_rect();
    match que {
        "lista" => l().abierta.set(true),
        "gente" => {
            if l().ancho.get() <= 999 {
                l().asomado.set(!l().asomado.get());
                l().gente.set(true);
            } else {
                l().gente.set(!Datos.get_panel().is_empty() || !l().gente.get());
            }
            Datos.set_panel("".into());
        }
        "teatro" => Datos.set_teatro(!Datos.get_teatro()),
        "panel" => Datos.set_panel(r.into()),
        "buscar" => if Datos.get_panel() == "buscar" { Datos.set_panel("".into()) } else { Datos.invoke_pulsar("abrir:chat".into()) },
        "fijados" => if Datos.get_panel() == "fijados" { Datos.set_panel("".into()) } else { Datos.invoke_pulsar("fijados".into()) },
        "todo" => {
            Datos.set_hallar_todo(r == "1");
            if !Datos.get_hallar().is_empty() {
                Datos.invoke_pulsar("hallar".into());
            }
        }
        "carta" => carta(r, caja.left(), caja.bottom() + 6.0),
        "carta-arriba" => carta(r, caja.left(), caja.top() - 330.0),
        "pantalla" => {
            if Datos.get_pantalla_compartida() { Datos.invoke_llamada("pan".into()) } else { Datos.invoke_pulsar("abrir:compartir".into()) }
        }
        "bajar" => {
            l().pegado.set(true);
            Datos.set_llegados(0);
            vista::colocar();
        }
        "susurro" => Datos.set_hay_susurro(false),
        "editar" => Datos.set_editando(r.into()),
        "corregir" => {
            if let Some(c) = como::<HtmlTextAreaElement>("#mensajes textarea") {
                Datos.invoke_corregir(r.into(), c.value().into());
            }
        }
        "reaccionar" => {
            Datos.set_reaccionando(r.into());
            l().emojis.set(true);
        }
        "emojis" => {
            let si = !l().emojis.get();
            cerrar_emojis();
            l().emojis.set(si);
        }
        "emoji" => {
            let m = Datos.get_reaccionando();
            if !m.is_empty() {
                Datos.invoke_pulsar(format!("reaccion:{m}:{r}").into());
                cerrar_emojis();
            } else if Datos.get_puede_escribir() {
                Datos.invoke_emoji_usado(r.into());
                poner(&Fila { tipo: "orden".into(), id: format!("0|{r}").into(), ..Default::default() });
            }
        }
        "grupo" => {
            if let Some(e) = uno(&format!("#emojis [data-g='{r}']")) {
                e.scroll_into_view();
            }
        }
        "adjuntar" => if Datos.get_puede_escribir() {
            let b = bus.clone();
            lanzar(async move {
                let l = sistema::pedir_archivos("", &[], true).await;
                if !l.is_empty() {
                    b.enviar(Accion::Adjuntos(l));
                }
            });
        },
        "captura" => if Datos.get_puede_escribir() {
            Datos.invoke_pulsar("captura".into());
        },
        "grabar" => if Datos.get_puede_escribir() {
            Datos.invoke_grabar();
        },
        "quitar" => Datos.invoke_quitar_adjunto(r.parse().unwrap_or(0)),
        "usar" => usar(r.parse().unwrap_or(0)),
        "nota" => Datos.invoke_saltar(r.into(), parte as f32),
        "cerrar" => Datos.set_dialogo(false),
        "grande" => {
            Datos.set_grande_volumen(Datos.get_videos().iter().find(|v| v.flujo == r).map_or(-1, |v| v.sonido));
            Datos.set_grande(r.into());
        }
        "cerrar-grande" => Datos.set_grande("".into()),
        "completa" => {
            if documento().fullscreen_element().is_some() { documento().exit_fullscreen() } else if let Some(v) = uno("#visor") {
                let _ = v.request_fullscreen();
            }
        }
        "modo" => {
            l().crear.set(r == "crear");
            Datos.set_error_entrada("".into());
        }
        "ver-clave" => {
            if let Some(i) = x.previous_element_sibling().and_then(|i| i.dyn_into::<HtmlInputElement>().ok()) {
                let ver = i.type_() == "password";
                i.set_type(if ver { "text" } else { "password" });
                x.set_inner_html(&vista::ico(if ver { "ojo-no" } else { "ojo" }).0);
            }
        }
        _ => {}
    }
}
fn valor(id: &str) -> String {
    como::<HtmlInputElement>(id).map(|i| i.value()).unwrap_or_default()
}
fn entrar() {
    let (crear, u, c, k) = (l().crear.get(), valor("#usuario"), valor("#email"), valor("#clave"));
    if l().espera.get() {
        return;
    }
    let mal = if crear && u.trim().is_empty() { "Escribe un nombre de usuario" } else if c.trim().is_empty() || k.is_empty() { "Escribe tu correo y tu contraseña" } else if crear && k != valor("#repite") { "Las dos contraseñas no son iguales" } else { "" };
    Datos.set_error_entrada(mal.into());
    if mal.is_empty() {
        l().espera.set(true);
        Datos.invoke_entrar(c.into(), k.into(), if crear { u.into() } else { "".into() });
    }
}

fn a_bytes(t: &str, n: u32) -> i32 {
    let mut m = 0;
    t.char_indices().find(|(_, c)| {
        let aqui = m >= n;
        m += c.len_utf16() as u32;
        aqui
    }).map_or(t.len(), |x| x.0) as i32
}
fn cuadro() -> Option<(HtmlTextAreaElement, String, i32)> {
    let c = como::<HtmlTextAreaElement>("#texto")?;
    let t = c.value();
    let n = a_bytes(&t, c.selection_start().ok().flatten().unwrap_or(0));
    Some((c, t, n))
}
fn mirar() {
    if let Some((_, t, n)) = cuadro() {
        l().sug.set(Datos.invoke_sugerir(t.into(), n));
        l().cual.set(0);
        l().movida.set(false);
    }
}
fn poner(f: &Fila) {
    let Some((c, t, n)) = cuadro() else { return };
    let h = Datos.invoke_completar(t.into(), n, f.clone());
    Datos.set_borrador(h.texto.clone());
    c.set_value(&h.texto);
    let fin = h.texto[..(h.fin as usize).min(h.texto.len())].encode_utf16().count() as u32;
    let _ = c.set_selection_range(fin, fin);
    super::crecer(&c);
    if !super::tactil() {
        let _ = c.focus();
    }
}
fn usar(i: usize) {
    let Some(f) = l().sug.get().row_data(i) else { return };
    poner(&f);
    l().sug.set(Default::default());
    super::enfocar();
    if Datos.get_borrador().starts_with('/') {
        mirar();
    }
}
fn mandar() {
    let Some((c, t, _)) = cuadro() else { return };
    if (t.is_empty() && Datos.get_adjuntos().is_empty()) || !Datos.get_puede_escribir() {
        return;
    }
    Datos.invoke_enviar(t.into());
    Datos.set_borrador("".into());
    c.set_value("");
    super::crecer(&c);
    l().sug.set(Default::default());
    l().pegado.set(true);
    cerrar_emojis();
}
fn entra(e: Event) {
    let Some(t) = donde(&e) else { return };
    if t.id() == "texto" {
        let c: HtmlTextAreaElement = t.unchecked_into();
        Datos.set_borrador(c.value().into());
        super::crecer(&c);
        Datos.invoke_escribiendo_yo();
        return mirar();
    }
    let Some(i) = t.get_attribute("data-i") else { return };
    let (k, r) = i.split_once(':').unwrap_or((&i, ""));
    let n = r.parse().unwrap_or(0);
    let mut v = String::new();
    if let Some(s) = t.dyn_ref::<HtmlSelectElement>() {
        return Datos.invoke_campo_indice(n, s.selected_index());
    } else if let Some(x) = t.dyn_ref::<HtmlInputElement>() {
        v = x.value();
        match x.type_().as_str() {
            "checkbox" => return Datos.invoke_campo_marcado(n, x.checked()),
            "radio" => return Datos.invoke_campo_indice(n, v.parse().unwrap_or(0)),
            "range" => {
                if let Some(o) = rueda(&t, "label").and_then(|l| l.query_selector("output,b").ok()?) {
                    o.set_text_content(Some(&if k == "volumen" { format!("{v} %") } else { v.clone() }));
                }
            }
            _ => {}
        }
    } else if let Some(x) = t.dyn_ref::<HtmlTextAreaElement>() {
        v = x.value();
        super::crecer(x);
    }
    match k {
        "campo" => Datos.invoke_campo_texto(n, v.into()),
        "suelto" => Datos.invoke_campo_suelto(r.into(), v.into()),
        "volumen" => Datos.invoke_llamada(format!("volumen:{r}:{v}").into()),
        "sonido" => Datos.invoke_llamada(format!("sonido:{r}:{v}").into()),
        "hallar" => Datos.set_hallar(v.into()),
        "emoji" => l().emoji.set(v.into()),
        "sitio" => {
            l().sitio_n.set(0);
            l().sitio.set(v.into());
        }
        "ajuste" => l().ajuste.set(v.into()),
        "acercar" => recorte::acercar(v.parse::<f64>().unwrap_or(100.0) / 100.0),
        _ => {}
    }
}

fn limpiar_busca() {
    l().ajuste.set(Default::default());
    if let Some(e) = uno("#busca-ajuste") {
        e.unchecked_into::<HtmlInputElement>().set_value("");
    }
}
/// Los atajos valen igual se esté escribiendo o no.
fn atajo(e: &KeyboardEvent) -> bool {
    let (k, c, s, a) = (e.key().to_lowercase(), e.ctrl_key() || e.meta_key(), e.shift_key(), e.alt_key());
    let p = |x: &str| Datos.invoke_pulsar(x.into());
    match k.as_str() {
        "m" if c && s => Datos.invoke_llamada("mudo".into()),
        "d" if c && s => Datos.invoke_llamada("sordo".into()),
        "arrowup" if c && a => p("servidor-vecino:-1"),
        "arrowdown" if c && a => p("servidor-vecino:1"),
        "arrowup" if a => p(if s { "vecino:-1:nuevo" } else { "vecino:-1" }),
        "arrowdown" if a => p(if s { "vecino:1:nuevo" } else { "vecino:1" }),
        "k" if c && !s && !a => {
            l().sitio.set("".into());
            l().sitio_n.set(0);
            p("abrir:ir");
        }
        "f" if c && !s && !a && !Datos.get_canal().is_empty() => p("abrir:chat"),
        "," if c => p("abrir:yo"),
        "/" if c => p("abrir:atajos"),
        _ => return false,
    }
    true
}
fn tecla(bus: &Bus, e: &KeyboardEvent) {
    let k = e.key();
    if Datos.get_pantalla() != "app" || e.is_composing() {
        return;
    }
    if k == "Escape" && Menu.get_abierto() {
        Menu.set_abierto(false);
        return e.prevent_default();
    }
    if atajo(e) {
        return e.prevent_default();
    }
    let Some(t) = donde(e) else { return };
    if t.id() == "texto" {
        if tecla_de_escribir(&k, e.shift_key()) {
            e.prevent_default();
        }
        return;
    }
    let i = t.get_attribute("data-i").unwrap_or_default();
    let hecho = match (i.split(':').next().unwrap_or(""), k.as_str()) {
        ("edita", "Escape") => Some(Datos.set_editando("".into())),
        ("edita", "Enter") if !e.shift_key() => Some(propio(bus, &format!("corregir:{}", &i[6..]), &t, 0.0)),
        ("sitio", "ArrowDown") => Some(l().sitio_n.set((l().sitio_n.get() + 1).min(Datos.invoke_sitios(l().sitio.get()).row_count() as i32 - 1).max(0))),
        ("sitio", "ArrowUp") => Some(l().sitio_n.set((l().sitio_n.get() - 1).max(0))),
        ("sitio", "Enter") => Some(if let Some(f) = Datos.invoke_sitios(l().sitio.get()).row_data(l().sitio_n.get() as usize) { Datos.invoke_pulsar(f.id) }),
        ("campo", "Enter") if t.tag_name() == "INPUT" => Some(Datos.invoke_campo_intro(i[6..].parse().unwrap_or(0))),
        ("ajuste", "Enter") => Some(if let Some(f) = Datos.invoke_ajustes_que(l().ajuste.get()).row_data(0) {
            limpiar_busca();
            Datos.invoke_pulsar(f.id)
        }),
        ("hallar", "Enter") => Some(Datos.invoke_pulsar("hallar".into())),
        ("hallar", "Escape") => Some(Datos.set_panel("".into())),
        ("emoji", "Enter") => Some(if let Some(b) = uno("#emojis .reja button") { a_html(b).click() }),
        ("emoji", "Escape") => Some(cerrar_emojis()),
        _ => None,
    };
    if hecho.is_some() {
        return e.prevent_default();
    }
    if !Datos.get_grande().is_empty() && k.eq_ignore_ascii_case("f") {
        return propio(bus, "completa", &t, 0.0);
    }
    if rueda(&t, "input,textarea,select").is_some() || abierto_algo() {
        return;
    }
    if (k == "Enter" || k == " ") && t.get_attribute("role").as_deref() == Some("button") {
        e.prevent_default();
        return a_html(t).click();
    }
    if k == "Escape" {
        if !Datos.get_panel().is_empty() { Datos.set_panel("".into()) } else { super::enfocar() }
    } else if k.chars().count() == 1 && k != " " && !e.ctrl_key() && !e.meta_key() && !e.alt_key() {
        super::enfocar();
    }
}
fn tecla_de_escribir(k: &str, mayus: bool) -> bool {
    let s = l().sug.get();
    let n = s.row_count() as i32;
    if n > 0 {
        let i = l().cual.get();
        let mover = |j: i32| {
            l().movida.set(true);
            l().cual.set(j.rem_euclid(n));
            if let Some(e) = uno(&format!("#sugerencias>:nth-child({})", j.rem_euclid(n) + 1)) {
                e.scroll_into_view_with_bool(false);
            }
        };
        let f = s.row_data(i as usize).unwrap_or_default();
        match k {
            "ArrowDown" => return (mover(i + 1), true).1,
            "ArrowUp" => return (mover(i - 1), true).1,
            "Tab" => return (usar(i as usize), true).1,
            "Enter" if l().movida.get() || f.tipo != "orden" || !f.viva => return (usar(i as usize), true).1,
            "Escape" => return (l().sug.set(Default::default()), true).1,
            _ => {}
        }
    }
    match k {
        "Enter" if !mayus && !super::tactil() => mandar(),
        "ArrowUp" if Datos.get_borrador().is_empty() => Datos.invoke_pulsar("editar-ultimo".into()),
        "Escape" => {
            if l().emojis.get() {
                cerrar_emojis();
            } else if !Datos.get_respondiendo().is_empty() {
                Datos.invoke_mensaje("no-responder".into(), "".into());
            } else if !Datos.get_panel().is_empty() {
                Datos.set_panel("".into());
            } else {
                l().pegado.set(true);
                vista::colocar();
                Datos.invoke_pulsar("leido:".into());
            }
        }
        _ => return false,
    }
    true
}
