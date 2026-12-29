//! Manejo desde las pruebas (entrada estándar o página), solo con la opción `prueba`.
use crate::{estado::Accion, Bus, Datos, Menu, Ventana};
use slint::{ComponentHandle, Image, Model};
pub static CUADROS: std::sync::LazyLock<std::sync::Mutex<std::collections::BTreeMap<String, u32>>> = std::sync::LazyLock::new(Default::default);
#[cfg(not(web))]
pub use medidas::*;
#[cfg(not(web))]
mod medidas {
    use std::{cell::RefCell, collections::BTreeMap, sync::{LazyLock, Mutex}, time::Instant};
    /// Retraso de cada imagen, desde que se captura hasta que se ve, por flujo.
    pub static RETRASOS: LazyLock<Mutex<BTreeMap<String, Vec<f32>>>> = LazyLock::new(Default::default);
    thread_local! {
        static PUESTAS: RefCell<BTreeMap<String, u32>> = RefCell::default();
        static MEDIDO: RefCell<Option<(Instant, f64)>> = RefCell::default();
    }

    /// Se ha puesto una imagen en la ventana, pero aún no se ha pintado.
    pub fn puesta(f: &str, c: &voz::Cuadro) {
        if let Some(t) = voz::marca::leer(&c.rgba, c.ancho as usize, c.alto as usize) {
            PUESTAS.with_borrow_mut(|p| p.insert(f.into(), t));
        }
    }
    /// La ventana acaba de pintarse.
    pub fn pintada() {
        let ya = voz::marca::ahora();
        for (f, t) in PUESTAS.take() {
            RETRASOS.lock().unwrap().entry(f).or_default().push(ya.wrapping_sub(t) as f32 / 10.0);
        }
    }
    /// Segundos de procesador y megas: conjunto privado, reservados y máximo reservado.
    fn gasto() -> (f64, [f64; 3]) {
        use windows_sys::Win32::{Foundation::FILETIME, System::{ProcessStatus::*, Threading::*}};
        // SAFETY: estructuras locales con su tamaño; el proceso es el propio.
        unsafe {
            let (yo, mut t) = (GetCurrentProcess(), [FILETIME::default(); 4]);
            let [a, b, c, d] = &mut t;
            GetProcessTimes(yo, a, b, c, d);
            let s = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
            let mut m: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
            m.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
            K32GetProcessMemoryInfo(yo, (&raw mut m).cast(), m.cb);
            let mb = |n: usize| (n as f64 / 1048576.0 * 10.0).round() / 10.0;
            (s(&t[2]) + s(&t[3]), [mb(m.PrivateWorkingSetSize), mb(m.PrivateUsage), mb(m.PeakPagefileUsage)])
        }
    }
    /// Lo medido desde la última vez: imágenes por segundo y retraso de cada vídeo, procesador (100 = un núcleo) y memoria.
    pub fn medir() -> serde_json::Value {
        let (cpu, mem) = gasto();
        let (ya, antes) = (Instant::now(), MEDIDO.with_borrow_mut(|m| m.replace((Instant::now(), cpu))));
        let seg = antes.map_or(0.0, |a| (ya - a.0).as_secs_f64()).max(0.001);
        let r2 = |x: f64| (x * 100.0).round() / 100.0;
        let videos: BTreeMap<String, _> = std::mem::take(&mut *RETRASOS.lock().unwrap()).into_iter().map(|(f, mut l)| {
            l.sort_by(f32::total_cmp);
            let en = |p: f32| l[((l.len() - 1) as f32 * p) as usize];
            (f, serde_json::json!({"fps": r2(l.len() as f64 / seg), "mediana": en(0.5), "p95": en(0.95), "max": en(1.0)}))
        }).collect();
        serde_json::json!({"seg": r2(seg), "cpu": r2(antes.map_or(0.0, |a| cpu - a.1) * 100.0 / seg), "privada": mem[0], "reservada": mem[1], "maxima": mem[2], "videos": videos})
    }

    /// `RESPAWN_ESCRITORIO`: escritorio aparte donde abrir la ventana. `RESPAWN_FUERA`: dónde ponerla, sin activarla, para que no se vea.
    pub fn preparar() {
        use windows_sys::Win32::System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop};
        if let Ok(n) = std::env::var("RESPAWN_ESCRITORIO") {
            let n: Vec<u16> = n.encode_utf16().chain([0]).collect();
            // SAFETY: la cadena acaba en cero y este hilo aún no tiene ventanas.
            unsafe {
                let e = CreateDesktopW(n.as_ptr(), std::ptr::null(), std::ptr::null(), 0, 0x1000_0000, std::ptr::null());
                assert!(SetThreadDesktop(e) != 0, "no se pudo usar el escritorio de pruebas");
            }
        }
        let Some((x, y)) = std::env::var("RESPAWN_FUERA").ok().and_then(|t| t.split_once(',').and_then(|(x, y)| Some((x.parse::<i32>().ok()?, y.parse::<i32>().ok()?)))) else { return };
        use slint::winit_030::winit::{dpi::PhysicalPosition, platform::windows::WindowAttributesExtWindows};
        let _ = slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into()).with_winit_window_attributes_hook(move |a| a.with_active(false).with_skip_taskbar(true).with_position(PhysicalPosition::new(x, y))).select();
    }
}

#[cfg(not(web))]
fn mano(v: &Ventana, o: &str, x: &str) -> Option<Option<()>> {
    use slint::{platform::{Key, PointerEventButton, WindowEvent}, LogicalPosition, LogicalSize, SharedString};
    let w = v.window();
    let dos = || x.split_once(' ').and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?)));
    Some((|| {
        match o {
            "clic" => {
                let (a, b) = dos()?;
                let position = LogicalPosition::new(a, b);
                w.dispatch_event(WindowEvent::PointerMoved { position });
                w.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
                w.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
            }
            "raton" => {
                let (a, b) = dos()?;
                w.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(a, b) });
            }
            "esc" => w.dispatch_event(WindowEvent::KeyPressed { text: Key::Escape.into() }),
            "texto" | "intro" | "borra" => {
                let teclas: Vec<SharedString> = if o == "intro" { vec![Key::Return.into()] } else if o == "borra" { vec![Key::Backspace.into()] } else { x.chars().map(Into::into).collect() };
                for text in teclas {
                    w.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
                    w.dispatch_event(WindowEvent::KeyReleased { text });
                }
            }
            "talla" => {
                let (a, b) = dos()?;
                w.set_size(LogicalSize::new(a, b));
            }
            "foto" => {
                let f = w.take_snapshot().ok()?;
                let mut e = png::Encoder::new(std::fs::File::create(x).ok()?, f.width(), f.height());
                e.set_color(png::ColorType::Rgba);
                e.write_header().ok()?.write_image_data(f.as_bytes()).ok()?;
            }
            "salir" => drop(slint::quit_event_loop()),
            _ => return None,
        }
        Some(())
    })())
    .filter(|_| ["clic", "raton", "esc", "texto", "intro", "borra", "talla", "foto", "salir"].contains(&o))
}
#[cfg(web)]
fn mano(_: &Ventana, _: &str, _: &str) -> Option<Option<()>> {
    None
}
#[cfg(not(web))]
fn medida(i: &Image) -> (u32, u32) {
    (i.size().width, i.size().height)
}
#[cfg(web)]
fn medida(i: &Image) -> (u32, u32) {
    i.medida()
}
/// Lo que mide la cara ya pintada y el color de su centro.
#[cfg(not(web))]
fn cara(d: &Datos, r: slint::SharedString) -> (u32, Option<String>) {
    let i = d.invoke_retrato(r, 36, 36, 18, 0);
    (i.size().width, i.to_rgba8().map(|b| { let p = b.as_slice()[18 * 36 + 18]; format!("{},{},{}", p.r, p.g, p.b) }))
}
#[cfg(web)]
fn cara(_: &Datos, r: slint::SharedString) -> (u32, Option<String>) {
    (if r.is_empty() { 0 } else { 36 }, None)
}
#[cfg(not(web))]
fn video(v: &crate::Video) -> (u32, u32) {
    medida(&v.foto)
}
#[cfg(web)]
fn video(v: &crate::Video) -> (u32, u32) {
    crate::web::mide_video(&v.flujo)
}

pub fn orden(v: &Ventana, l: &str) -> Option<String> {
    let (o, x) = l.split_once(' ').unwrap_or((l, ""));
    if let Some(r) = mano(v, o, x) {
        return r.map(|_| "ok".into());
    }
    let d = v.global::<Datos>();
    match o {
        "campo" => {
            let (id, valor) = x.split_once('=')?;
            let i = d.get_campos().iter().position(|c| c.id == id)? as i32;
            match d.get_campos().row_data(i as usize)?.tipo.as_str() {
                "casilla" => d.invoke_campo_marcado(i, valor == "1"),
                "lista" | "opcion" => d.invoke_campo_indice(i, valor.parse().ok()?),
                _ => d.invoke_campo_texto(i, valor.into()),
            }
        }
        "entrar" => {
            let (c, k) = x.split_once(' ')?;
            d.invoke_entrar(c.into(), k.into(), "".into());
        }
        "llamada" => d.invoke_llamada(x.into()),
        "grabar" => d.invoke_grabar(),
        "enviar" => d.invoke_enviar(x.into()),
        "escribe" => d.invoke_escribiendo_yo(),
        "mas" => d.invoke_mas(),
        "adjunto" | "encuadrar" | "externo" | "tema" | "retrato" => {}
        "borrador" => d.set_borrador(x.into()),
        "suelto" => x.split_once('=').map(|(k, t)| d.invoke_campo_suelto(k.into(), t.into()))?,
        "teatro" => d.set_teatro(x == "1"),
        "sitios" => {
            return Some(serde_json::json!(d.invoke_sitios(x.into()).iter().map(|f| format!("{}|{}", f.texto, f.id)).collect::<Vec<_>>()).to_string());
        }
        "actualizar" => d.invoke_actualizar(),
        "quitar" => d.invoke_quitar_adjunto(x.parse().ok()?),
        "corregir" => x.split_once(' ').map(|(i, t)| d.invoke_corregir(i.into(), t.into()))?,
        "cerrar-grande" => d.set_grande("".into()),
        "grande" => {
            let g = d.get_videos().iter().find(|y| y.nombre.starts_with(x))?;
            d.set_grande_foto(g.foto);
            d.set_grande_nombre(g.nombre);
            d.set_grande_volumen(g.sonido);
            d.set_grande(g.flujo);
        }
        #[cfg(not(web))]
        "medir" => return Some(medir().to_string()),
        "boton" => {
            let (t, b) = x.split_once('|')?;
            let m = d.get_mensajes().iter().filter(|m| m.texto.starts_with(t)).last()?;
            let b = m.botones.iter().find(|y| y.texto == b)?;
            d.invoke_pulsar(format!("bot-pulsa:{}:{}", m.id, b.id).into());
        }
        "sugiere" => {
            return Some(serde_json::json!(d.invoke_sugerir(x.into(), x.len() as i32).iter().map(|f| f.texto.to_string()).collect::<Vec<_>>()).to_string());
        }
        "saltar" => d.invoke_saltar(d.get_mensajes().iter().filter(|m| m.nota).last()?.id, x.parse().ok()?),
        "oir" => d.invoke_mensaje("archivo".into(), d.get_mensajes().iter().find(|m| m.archivo.contains(x))?.id),
        "cerrar" => d.set_dialogo(false),
        "pulsar" => d.invoke_pulsar(x.into()),
        "fuera" => d.invoke_fuera(),
        "acepta" => d.invoke_campo_intro(d.get_campos().iter().position(|c| c.id == x)? as i32),
        "fila" => {
            let f = d.get_lista().iter().find(|f| f.texto == x)?;
            d.invoke_fila(f.tipo, f.id);
        }
        "miembro" => {
            let f = d.get_miembros().iter().find(|f| f.texto == x)?;
            d.invoke_fila("miembro".into(), f.id);
        }
        "servidor" => d.invoke_servidor(d.get_servidores().iter().find(|s| s.nombre == x).map(|s| s.id).unwrap_or_default()),
        "mensaje" => {
            let (que, t) = x.split_once(' ')?;
            d.invoke_mensaje(que.into(), d.get_mensajes().iter().find(|m| m.texto.starts_with(t))?.id);
        }
        "menu" => {
            let (tipo, t) = x.split_once(' ').unwrap_or((x, ""));
            let id = match tipo {
                "mensaje" => d.get_mensajes().iter().find(|m| m.texto.starts_with(t))?.id,
                "servidor" => d.get_servidores().iter().find(|s| s.nombre == t)?.id,
                "yo" => "".into(),
                _ => d.get_lista().iter().chain(d.get_miembros().iter()).find(|f| f.texto == t && f.tipo == tipo)?.id,
            };
            v.global::<Menu>().invoke_pide(tipo.into(), id);
        }
        "elige" => {
            let c = v.global::<Menu>().get_l().iter().find(|c| c.texto == x)?;
            v.global::<Menu>().set_abierto(c.fija);
            d.invoke_pulsar(c.id);
        }
        "hallar" => {
            d.set_hallar_todo(x.starts_with("todo "));
            d.set_hallar(x.trim_start_matches("todo ").into());
            d.invoke_pulsar("hallar".into());
        }
        "ver" => {
            let filas = |m: slint::ModelRc<crate::Fila>| m.iter().map(|f| format!("{}{}{}{}", f.texto, if f.viva { "*" } else { "" }, if f.nuevos > 0 { format!("({})", f.nuevos) } else if f.sin_leer { "•".into() } else { String::new() }, if f.detalle.is_empty() { String::new() } else { format!(" — {}", f.detalle) })).collect::<Vec<_>>();
            let campos: Vec<_> = d.get_campos().iter().map(|c| format!("{}|{}|{}|{}", c.tipo, c.id, c.texto, c.valor)).collect();
            let mensajes: Vec<_> = d.get_mensajes().iter().map(|m| format!("{}: {}{}{}{}", m.autor, m.texto, if m.archivo.is_empty() { String::new() } else { format!("{{{}|{}x{}}}", m.archivo, medida(&m.foto).0, medida(&m.foto).1) }, if m.cita.is_empty() { String::new() } else { format!(" <{}>", m.cita) }, if m.reacciones.row_count() == 0 { String::new() } else { format!(" [{}]", m.reacciones.iter().map(|c| format!("{} {}", c.emoji, c.n)).collect::<Vec<_>>().join("   ")) })).collect();
            let s: Vec<_> = d.get_servidores().iter().map(|s| format!("{}({})", s.nombre, s.nuevos)).collect();
            let mia = cara(&d, d.get_mi_cara());
            let mi_cara = format!("{}|{}", d.get_mi_cara(), mia.0);
            let m = v.global::<Menu>();
            let menu: Vec<_> = m.get_l().iter().filter(|_| m.get_abierto()).map(|c| format!("{}{}", c.texto, if c.marcada { " ✓" } else { "" })).collect();
            let hallados: Vec<_> = d.get_hallados().iter().map(|h| format!("{}: {}|{}|{}", h.autor, h.texto, h.donde, h.id)).collect();
            let previas: Vec<_> = d.get_lista().iter().chain(d.get_miembros().iter()).filter(|f| !f.previa.is_empty()).map(|f| format!("{}: {}", f.texto, f.previa)).collect();
            let mut todo = serde_json::json!({"pantalla": d.get_pantalla().as_str(), "aviso": d.get_aviso().as_str(), "error": d.get_error_entrada().as_str(), "lista": filas(d.get_lista()), "miembros": filas(d.get_miembros()),
                "servidores": s, "titulo": d.get_titulo().as_str(), "pista": d.get_pista().as_str(), "escribiendo": d.get_escribiendo().as_str(), "mensajes": mensajes, "dialogo": d.get_dialogo(), "dialogoTitulo": d.get_dialogo_titulo().as_str(), "campos": campos, "temas": d.get_campos().iter().find(|c| c.id == "temas").map(|c| c.opciones.iter().map(|o| o.to_string()).collect::<Vec<_>>()),
                "borrador": d.get_borrador().as_str(), "adjuntos": d.get_adjuntos().as_str(), "grabando": d.get_grabando(), "nota": format!("{}|{:.2}|{}", d.get_nota_suena(), d.get_nota_p(), d.get_nota_t()), "duraciones": d.get_mensajes().iter().filter(|m| m.nota).map(|m| d.invoke_dura(m.ruta, 0).to_string()).collect::<Vec<_>>(),
                "miCara": mi_cara, "extra": {"ritmo": CUADROS.lock().unwrap().clone(), "nombrado": d.get_mensajes().iter().last().is_some_and(|m| m.nombrado), "carasBot": d.get_miembros().iter().find(|m| m.texto == "RespawnIA").map(|m| cara(&d, m.cara).0), "vistas": d.get_mensajes().iter().filter(|m| !m.v_url.is_empty()).map(|m| format!("{}|{}|{}|{}", m.v_url, m.v_sitio, m.v_titulo, medida(&m.v_foto).0)).collect::<Vec<_>>(), "susurro": d.get_hay_susurro(), "destacado": d.get_destacado().as_str(), "editando": d.get_editando().as_str(), "principio": d.get_principio(), "adjuntos": d.get_lista_adjuntos().iter().map(|a| format!("{}|{}", a.nombre, medida(&a.foto).0)).collect::<Vec<_>>(), "grande": format!("{}|{}", d.get_grande(), medida(&d.get_grande_foto()).0), "botones": d.get_mensajes().iter().last().map(|m| format!("{}|{}", m.uso, m.botones.iter().map(|b| b.texto.to_string()).collect::<Vec<_>>().join(","))), "color": mia.1, "nueva": d.get_version_nueva().as_str(), "fallo": d.get_actualizar_error().as_str(), "tiempo": d.get_llamada_tiempo().as_str(), "aqui": d.get_en_llamada() && d.get_llamada_canal() == d.get_canal(), "volumen": d.get_hablantes().iter().map(|h| h.volumen).collect::<Vec<_>>(), "corona": d.get_miembros().iter().find(|m| m.corona).map(|m| m.texto.to_string()), "corte": d.get_mensajes().iter().find(|m| m.corte).map(|m| m.texto.to_string())}, "iconoServidor": d.get_servidores().iter().next().map(|s| s.cara.to_string()), "conFondo": medida(&d.get_fondo()).0 > 0, "llamada": if d.get_en_llamada() { d.get_llamada_estado().to_string() } else { String::new() }, "entrante": d.get_entrante().as_str(), "puedeLlamar": d.get_puede_llamar(),
                "videos": d.get_videos().iter().map(|v| format!("{} {}x{}", v.nombre, video(&v).0, video(&v).1)).collect::<Vec<_>>(), "hablantes": d.get_hablantes().iter().map(|h| format!("{}{}{}{}", h.nombre, if h.unido { "+" } else { "" }, if h.habla { "!" } else { "" }, if h.mudo { "-" } else { "" })).collect::<Vec<_>>(), "sinConexion": d.get_sin_conexion()});
            #[cfg(not(web))]
            {
                todo["extra"]["completa"] = v.window().is_fullscreen().into();
            }
            for (k, x) in [("sonidoPantalla", d.get_grande_volumen().into()), ("cambiado", d.get_cambiado().into()), ("insiste", d.get_insiste().into()), ("fuentes", serde_json::json!(d.get_fuentes().iter().map(|f| f.nombre.to_string()).collect::<Vec<_>>()))] {
                todo["extra"][k] = x;
            }
            for (k, x) in [("menu", serde_json::json!(menu)), ("panel", d.get_panel().as_str().into()), ("hallados", serde_json::json!(hallados)), ("previas", serde_json::json!(previas)), ("cargando", d.get_cargando_chat().into()), ("pendientes", d.get_mensajes().iter().filter(|m| m.pendiente).count().into())] {
                todo[k] = x;
            }
            return Some(todo.to_string());
        }
        _ => return None,
    }
    Some("ok".into())
}
fn con_archivo(que: &str, p: std::path::PathBuf) -> Option<Accion> {
    let (que, x) = que.split_once(' ').unwrap_or((que, ""));
    Some(match que {
        "adjunto" => Accion::Adjuntos(vec![p]),
        "encuadrar" => Accion::Encuadrar("avatar", p),
        "tema" => Accion::Imagen(p),
        "retrato" => Accion::Retrato(match x { "portada" => "portada", "servidor" => "servidor", _ => "avatar" }, p),
        _ => return None,
    })
}

#[cfg(not(web))]
pub fn empezar(bus: Bus) {
    use std::io::{BufRead, Write};
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines().map_while(Result::ok) {
            let (o, r) = l.trim().split_once(' ').unwrap_or((l.trim(), ""));
            let a = match (o, r.split_once(' ')) {
                ("retrato", Some((q, r))) => con_archivo(&format!("retrato {q}"), r.into()),
                ("externo", _) => Some(Accion::Externo(r.into())),
                _ => con_archivo(o, r.into()),
            };
            if let Some(a) = a {
                bus.enviar(a);
            }
            let _ = bus.ventana.upgrade_in_event_loop(move |v| {
                println!("{}", orden(&v, l.trim_end_matches(['\r', '\n'])).unwrap_or_else(|| format!("mal {l}")));
                let _ = std::io::stdout().flush();
            });
        }
        let _ = slint::quit_event_loop();
    });
}
#[cfg(web)]
thread_local!(static BUS: std::cell::RefCell<Option<Bus>> = const { std::cell::RefCell::new(None) });
#[cfg(web)]
pub fn empezar(bus: Bus) {
    BUS.set(Some(bus));
}
#[cfg(web)]
pub fn de_fuera(l: &str, f: Option<web_sys::File>) -> String {
    let a = match (l.split_once(' '), f) {
        (_, Some(f)) => con_archivo(l, crate::disco::poner(f)),
        (Some(("externo", x)), _) => Some(Accion::Externo(x.into())),
        _ => None,
    };
    if let Some(a) = a {
        BUS.with_borrow(|b| b.as_ref().unwrap().enviar(a));
        return "ok".into();
    }
    orden(&Ventana, l).unwrap_or_else(|| format!("mal {l}"))
}
