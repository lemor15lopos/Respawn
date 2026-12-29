use crate::{sistema, 
    datos::*,
    estado::{color, letra, App},
    Bus, Datos, Hablante, Video,
};
use nucleo::{reloj::{Duration, Instant}, vivo::Orden, Fallo, Res};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
#[cfg(not(web))]
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};
#[cfg(not(web))]
use std::sync::{Arc, Mutex};

static ANCHURA: AtomicU32 = AtomicU32::new(960);
thread_local!(static FOTOS: RefCell<HashMap<String, Image>> = RefCell::default());

pub const CALIDADES: [(&str, &str); 4] = [("2k60", "2K · 60 fps"), ("1080p60", "1080p · 60 fps"), ("1080p30", "1080p · 30 fps"), ("720p30", "720p · 30 fps (poca conexión)")];
fn calidad(n: &str, nitida: bool, gente: usize) -> voz::Calidad {
    let (ancho, alto, fps, bits) = match n {
        "2k60" => (2560, 1440, 60, 18_000_000),
        "1080p60" => (1920, 1080, 60, 10_000_000),
        "720p30" => (1280, 720, 30, 2_500_000),
        _ => (1920, 1080, 30, 5_000_000),
    };
    // Con mucha gente se reparte la subida: cada persona recibe su propia copia.
    voz::Calidad { ancho, alto, fps, bits: bits * 3 / gente.max(3) as u32, fluida: !nitida }
}
/// Cambia las filas sin rehacerlas, para no soltar la barra que se esté moviendo.
fn poner_hablantes(d: &Datos, l: Vec<Hablante>) {
    let m = d.get_hablantes();
    if m.row_count() == l.len() && m.iter().zip(&l).all(|(a, b)| a.id == b.id) {
        l.into_iter().enumerate().for_each(|(i, h)| m.set_row_data(i, h));
    } else {
        d.set_hablantes(ModelRc::new(VecModel::from(l)));
    }
}

/// Lo que se espera a solas en una llamada privada o de grupo antes de salir.
const ESPERA: Duration = Duration::from_secs(if cfg!(feature = "prueba") { 20 } else { 180 });
const LLAMANDO: &str = "📞 Llamando…";
const EN_CURSO: &str = "📞 Llamada en curso";
const PERDIDA: &str = "📞 Llamada perdida";
const RECHAZADA: &str = "📞 Llamada rechazada";

#[derive(PartialEq)]
struct Persona {
    uid: String,
    mudo: bool,
    sordo: bool,
    cam: String,
    pan: String,
    /// Número de cambio: el anuncio de presencia puede llegar más tarde que el aviso directo.
    n: u64,
}
impl Persona {
    fn de(m: &Value) -> Self {
        let t = |k: &str| m[k].as_str().unwrap_or_default().to_string();
        Self { uid: t("u"), mudo: m["mudo"] == true, sordo: m["sordo"] == true, cam: t("cam"), pan: t("pan"), n: m["n"].as_u64().unwrap_or(0) }
    }
}
pub struct EnLlamada {
    pub canal: String,
    sala: String,
    v: voz::Llamada,
    gente: HashMap<String, Persona>,
    unidos: HashSet<String>,
    ausentes: HashMap<String, Instant>,
    permitidos: HashSet<String>,
    hablan: HashSet<String>,
    n: u64,
    /// Entre los aparatos de la misma cuenta, sigue en la llamada el del turno más alto.
    turno: u64,
    dentro: bool,
    mensaje: Option<i64>,
    inicio: Option<Instant>,
    llamar: Option<Instant>,
    limite: Option<Instant>,
    /// Desde cuándo no hay nadie más; en los servidores no cuenta.
    solo: Option<Instant>,
    contestando: bool,
    sin_micro: bool,
    emite: [bool; 2],
    desde: Option<Instant>,
    segundos: u64,
    /// De 1, bien, a 3, mal; 0 si aún no se sabe.
    red: (i32, String),
    avisado: Option<Instant>,
    /// Volumen puesto al sonido de cada pantalla.
    sonidos: HashMap<String, i32>,
    suenan: HashSet<String>,
}
impl EnLlamada {
    pub fn en_directo(&self) -> bool {
        self.emite[1]
    }
}
pub struct Entrante {
    pub id: i64,
    canal: String,
    hasta: Instant,
}

/// Lleva cada imagen a la ventana; si aún no ha pintado la anterior de ese vídeo, se salta.
#[cfg(not(web))]
fn pintor(bus: &Bus) -> voz::Pintor {
    let (v, ocupados) = (bus.ventana.clone(), Arc::new(Mutex::new(HashSet::<String>::new())));
    Arc::new(move |_, flujo, c| {
        if !ocupados.lock().unwrap().insert(flujo.into()) {
            return;
        }
        let (f, o) = (flujo.to_string(), ocupados.clone());
        let r = v.upgrade_in_event_loop(move |v| {
            o.lock().unwrap().remove(&f);
            let foto = Image::from_rgba8_premultiplied(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&c.rgba, c.ancho, c.alto));
            let d = v.global::<Datos>();
            let grande = d.get_grande() == f.as_str();
            let w = v.window().size().width;
            // Justo los píxeles que ocupa en la ventana: ni borroso ni gasto de más.
            let hueco = d.get_hueco_video();
            let cabe = hueco.width.min(hueco.height * c.ancho as f32 / c.alto.max(1) as f32) * v.window().scale_factor();
            ANCHURA.store(if d.get_grande().is_empty() { cabe.clamp(320.0, 1920.0) as u32 } else { w.min(2560) }, Relaxed);
            let m = d.get_videos();
            if grande {
                d.set_grande_foto(foto.clone());
            } else if let Some((i, mut x)) = m.iter().enumerate().find(|(_, x)| x.flujo == f.as_str()) {
                x.foto = foto.clone();
                m.set_row_data(i, x);
            }
            #[cfg(feature = "prueba")]
            {
                *crate::prueba::CUADROS.lock().unwrap().entry(f.clone()).or_insert(0u32) += 1;
                crate::prueba::puesta(&f, &c);
            }
            FOTOS.with_borrow_mut(|m| m.insert(f, foto));
        });
        if r.is_err() {
            ocupados.lock().unwrap().remove(flujo);
        }
    })
}

/// En la web el vídeo lo pinta el navegador: aquí solo se avisa de que hay uno nuevo.
#[cfg(web)]
fn pintor(_: &Bus) -> voz::Pintor {
    std::rc::Rc::new(crate::web::otros_videos)
}

pub fn huella(canal: &str) -> String {
    Sha256::digest(format!("voz:{canal}")).iter().take(12).map(|b| format!("{b:02x}")).collect()
}

impl App {
    pub fn sonar(&self, n: &str) {
        let a = &self.guardado.sonido;
        if a.volumen > 0 && !self.guardado.callados.contains(if n == "activar" { "silenciar" } else { n }) {
            self.sonidos.tocar(n, &a.estilo, a.volumen as f32 / 100.0);
        }
    }
    fn repetir(&self, n: &str) {
        let a = &self.guardado.sonido;
        if a.volumen > 0 {
            self.sonidos.repetir(n, &a.estilo, a.volumen as f32 / 100.0);
        }
    }
    pub fn en_llamada_de(&self, canal: &str) -> bool {
        self.llamada.as_ref().is_some_and(|l| l.canal == canal)
    }
    pub fn en_mi_llamada(&self, uid: &str) -> bool {
        self.llamada.as_ref().is_some_and(|l| l.gente.values().any(|p| p.uid == uid))
    }
    async fn miembros_de(&self, c: &Canal) -> Res<HashSet<String>> {
        if c.es_grupo() {
            return Ok(self.del_grupo(&c.id).into_iter().map(Into::into).collect());
        }
        let Some(s) = &c.server_id else { return Ok(c.dm_a.iter().chain(&c.dm_b).cloned().collect()) };
        let m: Vec<Value> = self.api.leer("members", &[("server_id", &format!("eq.{s}")), ("select", "user_id")]).await?;
        Ok(m.iter().filter_map(|m| m["user_id"].as_str().map(Into::into)).collect())
    }
    /// Los datos del servidor intermedio para redes que no dejan conectar directamente. Sin ellos se llama igual.
    async fn pedir_relevo(&mut self) {
        if self.relevo.is_some_and(|t| t > Instant::now()) {
            return;
        }
        let r = tokio::select! { r = self.api.rpc("relevo", json!({})) => r.ok(), _ = nucleo::reloj::sleep(Duration::from_secs(3)) => None };
        if let Some(v) = r {
            voz::relevo(&v);
            self.relevo = Some(Instant::now() + Duration::from_secs(if v.as_array().is_some_and(|l| !l.is_empty()) { 3600 } else { 300 }));
        }
    }
    fn unir_sala(&mut self, sala: String) {
        let Some(l) = &mut self.llamada else { return };
        l.sala = sala.clone();
        let config = json!({"private": sala.starts_with("llamada:"), "presence": {"enabled": true, "key": l.v.ses}, "broadcast": {"self": false}, "postgres_changes": []});
        let _ = self.vivo.send(Orden::Unir { canal: sala, config });
    }
    pub async fn entrar_llamada(&mut self, canal: &str, contestando: bool) -> Res<()> {
        if self.llamada.as_ref().is_some_and(|l| l.canal == canal) {
            return Ok(());
        }
        if !sistema::micro() {
            self.avisar("Permite el micrófono para que te oigan");
        }
        self.colgar().await;
        let c = self.canales.get(canal).cloned().ok_or_else(|| Fallo("Ese chat ya no está disponible".into()))?;
        let permitidos = self.miembros_de(&c).await?;
        self.traer_perfiles(permitidos.iter().cloned()).await?;
        self.pedir_relevo().await;
        let v = voz::Llamada::new(nucleo::reloj::nuevo_id(), self.voz.clone(), pintor(&self.bus));
        v.mudo(self.mudo);
        v.sordo(self.sordo);
        self.ui(|d| {
            d.set_llamada_tiempo("".into());
            d.set_teatro(false);
        });
        self.turno = (self.turno + 1).max(chrono::Utc::now().timestamp_millis() as u64);
        self.llamada = Some(EnLlamada {
            canal: canal.into(), sala: String::new(), v, gente: HashMap::new(), unidos: HashSet::new(), ausentes: HashMap::new(), permitidos, hablan: HashSet::new(), n: 0, turno: self.turno, dentro: false,
            mensaje: None, inicio: None, llamar: None, limite: Some(Instant::now() + Duration::from_secs(20)), solo: None, contestando, sin_micro: false, emite: [false; 2], desde: None, segundos: u64::MAX, red: Default::default(), avisado: None, sonidos: HashMap::new(), suenan: HashSet::new(),
        });
        sistema::en_llamada(true);
        self.unir_sala(format!("llamada:{canal}"));
        self.pintar_llamada();
        Ok(())
    }
    /// La presencia va con cupo; el aviso directo llega al momento.
    fn contarme(&mut self) {
        let Some(l) = &mut self.llamada else { return };
        l.n += 1;
        let mut datos = json!({"u": self.yo.id, "mudo": self.mudo, "sordo": self.sordo, "cam": l.emite[0].then(|| l.v.flujo(voz::Que::Cam)), "pan": l.emite[1].then(|| l.v.flujo(voz::Que::Pan)), "n": l.n});
        let _ = self.vivo.send(Orden::Anunciar { canal: l.sala.clone(), datos: Some(datos.clone()) });
        datos["de"] = json!(l.v.ses);
        let _ = self.vivo.send(Orden::Emitir { canal: l.sala.clone(), evento: "estado".into(), datos });
        if l.dentro {
            self.anunciar();
        }
    }
    pub fn unido_a(&mut self, canal: &str) {
        let Some(l) = self.llamada.as_mut().filter(|l| l.sala == canal) else { return };
        let primera = !l.dentro;
        if primera {
            l.dentro = true;
            l.limite = None;
            if self.canales.get(&l.canal).is_some_and(|c| c.server_id.is_none()) {
                if l.gente.is_empty() {
                    l.solo = Some(Instant::now());
                }
                if !l.contestando {
                    l.llamar = Some(Instant::now() + Duration::from_millis(900));
                }
            }
            self.anunciar();
        }
        self.contarme();
        self.pintar_llamada();
        if primera {
            self.tomar_llamada();
        }
    }
    fn mi_sala(&self) -> String {
        format!("yo:{}", self.yo.id)
    }
    /// Canal privado con los demás aparatos de la cuenta.
    pub fn unir_aparatos(&self) {
        let config = json!({"private": true, "presence": {"enabled": true, "key": nucleo::reloj::nuevo_id()}, "broadcast": {"self": false}, "postgres_changes": []});
        let _ = self.vivo.send(Orden::Unir { canal: self.mi_sala(), config });
    }
    pub fn dejar_aparatos(&self) {
        let _ = self.vivo.send(Orden::Dejar(self.mi_sala()));
    }
    fn tomar_llamada(&self) {
        let Some(l) = &self.llamada else { return };
        let datos = json!({"ses": l.v.ses, "n": l.turno, "canal": l.canal});
        let _ = self.vivo.send(Orden::Emitir { canal: self.mi_sala(), evento: "llamada".into(), datos: datos.clone() });
        let _ = self.vivo.send(Orden::Anunciar { canal: self.mi_sala(), datos: Some(datos) });
    }
    pub async fn presencia_aparatos(&mut self, v: &Value) {
        for x in v.as_object().into_iter().flatten().filter_map(|(_, x)| x["metas"].as_array()).flatten() {
            self.otro_aparato(x).await;
        }
    }
    pub async fn evento_aparatos(&mut self, evento: &str, datos: Value) {
        match evento {
            "llamada" => self.otro_aparato(&datos).await,
            "relevo" => self.relevar(&datos).await,
            _ => {}
        }
    }
    async fn otro_aparato(&mut self, d: &Value) {
        let (Some(ses), Some(n), Some(canal)) = (d["ses"].as_str(), d["n"].as_u64(), d["canal"].as_str()) else { return };
        self.turno = self.turno.max(n);
        if self.entrante.as_ref().is_some_and(|e| e.canal == canal) {
            self.fin_entrante();
        }
        let Some(l) = self.llamada.as_mut().filter(|l| l.v.ses != ses && (l.turno, l.v.ses.as_str()) < (n, ses)) else { return };
        let misma = l.canal == canal;
        if let Some(m) = l.mensaje.take_if(|_| misma) {
            let datos = json!({"para": ses, "mensaje": m, "suena": l.limite.is_some(), "lleva": l.inicio.map(|i| i.elapsed().as_secs())});
            let _ = self.vivo.send(Orden::Emitir { canal: self.mi_sala(), evento: "relevo".into(), datos });
        }
        // Sin «adiós», la otra persona no cuelga antes de ver entrar al aparato nuevo.
        self.salir_llamada(!misma).await;
        self.avisar("Has seguido la llamada en otro dispositivo");
    }
    /// El aparato anterior pasa el mensaje de la llamada, para cerrarlo al colgar.
    async fn relevar(&mut self, d: &Value) {
        let Some(m) = d["mensaje"].as_i64() else { return };
        let Some(l) = self.llamada.as_mut().filter(|l| d["para"] == l.v.ses.as_str() && l.mensaje.is_none()) else { return };
        l.mensaje = Some(m);
        l.llamar = None;
        if let Some(s) = d["lleva"].as_u64() {
            l.inicio = Instant::now().checked_sub(Duration::from_secs(s)).or(l.inicio);
        } else if l.inicio.is_some() {
            self.anotar(m, EN_CURSO).await;
        } else if d["suena"] == true {
            l.limite = Some(Instant::now() + Duration::from_secs(40));
            self.repetir("saliente");
        }
        self.pintar_llamada();
    }
    pub async fn rechazado(&mut self, canal: &str) {
        let Some(l) = self.llamada.as_ref().filter(|l| l.sala == canal) else { return };
        if l.dentro {
            self.colgar().await;
            self.avisar("Has salido de la llamada: ya no tienes acceso a ese canal");
        } else if canal.starts_with("llamada:") {
            let sala = format!("llamada-abierta:{}", l.canal);
            let _ = self.vivo.send(Orden::Dejar(canal.into()));
            self.unir_sala(sala);
        } else {
            self.colgar().await;
            self.avisar("No se pudo entrar en la llamada");
        }
    }
    pub async fn presencia_llamada(&mut self, canal: &str, entran: &Value, salen: Option<&Value>) {
        let yo = self.yo.id.clone();
        let Some(l) = self.llamada.as_mut().filter(|l| l.sala == canal) else { return };
        let vacio = serde_json::Map::new();
        let entran = entran.as_object().unwrap_or(&vacio);
        let fuera: Vec<String> = match salen {
            Some(s) => s.as_object().unwrap_or(&vacio).keys().cloned().collect(),
            None => l.gente.keys().filter(|k| !entran.contains_key(*k)).cloned().collect(),
        };
        for s in fuera {
            if l.gente.contains_key(&s) {
                let margen = if l.unidos.contains(&s) { 8 } else { 2 };
                l.ausentes.entry(s).or_insert_with(|| Instant::now() + Duration::from_secs(margen));
            }
        }
        let mut nuevos = false;
        let antes: Vec<(String, String)> = l.gente.iter().map(|(s, p)| (s.clone(), p.uid.clone())).collect();
        let mut relevados = vec![];
        for (ses, x) in entran {
            let Some(p) = x["metas"].as_array().and_then(|m| m.last()).map(Persona::de) else { continue };
            if *ses == l.v.ses || p.uid == yo || !l.permitidos.contains(&p.uid) {
                continue;
            }
            l.ausentes.remove(ses);
            match l.gente.get_mut(ses) {
                Some(a) if p.n > 0 && p.n < a.n => {}
                Some(a) => *a = p,
                None => {
                    nuevos = true;
                    l.solo = None;
                    relevados.extend(antes.iter().filter(|a| a.1 == p.uid).map(|a| a.0.clone()));
                    l.v.par(ses);
                    l.v.volumen(ses, self.guardado.volumenes.get(&p.uid).copied().unwrap_or(100) as f32 / 100.0);
                    l.gente.insert(ses.clone(), p);
                }
            }
        }
        for s in relevados {
            self.fuera(&s).await;
        }
        if nuevos {
            self.contarme();
            self.sonar("entra");
            self.contestada().await;
        }
        self.pintar_llamada();
    }
    async fn anotar(&mut self, id: i64, t: &str) {
        let r = self.api.cambiar::<Mensaje>("messages", &[("id", &format!("eq.{id}"))], json!({"content": t})).await;
        for m in r.unwrap_or_default() {
            self.poner(m);
        }
        self.pintar_chat();
    }
    async fn contestada(&mut self) {
        let Some(l) = self.llamada.as_mut().filter(|l| l.inicio.is_none()) else { return };
        l.inicio = Some(Instant::now());
        l.limite = None;
        l.llamar = None;
        let m = l.mensaje;
        self.sonidos.parar();
        if let Some(m) = m {
            self.anotar(m, EN_CURSO).await;
        }
    }
    pub async fn colgar(&mut self) {
        self.salir_llamada(true).await;
    }
    async fn salir_llamada(&mut self, despedirse: bool) {
        let Some(l) = self.llamada.take() else { return };
        sistema::en_llamada(false);
        self.sonidos.parar();
        self.sonar("colgar");
        if despedirse {
            let _ = self.vivo.send(Orden::Emitir { canal: l.sala.clone(), evento: "adios".into(), datos: json!({"de": l.v.ses}) });
        }
        let _ = self.vivo.send(Orden::Anunciar { canal: self.mi_sala(), datos: None });
        let _ = self.vivo.send(Orden::Dejar(l.sala.clone()));
        self.anunciar();
        self.pintar_llamada();
        if let Some(m) = l.mensaje {
            let t = l.inicio.map_or(PERDIDA.into(), |i| match l.solo.unwrap_or_else(Instant::now).saturating_duration_since(i).as_secs() {
                s @ 0..60 => format!("📞 Llamada de {s} s"),
                s => format!("📞 Llamada de {} min", (s + 30) / 60),
            });
            self.anotar(m, &t).await;
        }
    }
    async fn fuera(&mut self, ses: &str) {
        let Some(l) = &mut self.llamada else { return };
        l.ausentes.remove(ses);
        if l.gente.remove(ses).is_none() {
            return;
        }
        let hablamos = l.unidos.remove(ses);
        l.v.quitar(ses);
        if l.gente.is_empty() && self.canales.get(&l.canal).is_none_or(|c| c.server_id.is_none()) {
            l.solo = Some(Instant::now());
            // Parecía dentro, pero ya se iba: hay que llamarle.
            if !hablamos && l.mensaje.is_none() && !l.contestando && l.desde.is_none_or(|t| t.elapsed() < Duration::from_secs(12)) {
                (l.llamar, l.inicio, l.desde) = (Some(Instant::now()), None, None);
            }
            self.ui(|d| {
                d.set_llamada_tiempo("".into());
                d.set_llamada_red(0);
                d.set_llamada_ping("".into());
            });
        }
        self.sonar("sale");
        self.pintar_llamada();
    }
    pub async fn evento_llamada(&mut self, canal: &str, evento: &str, mut datos: Value) {
        let yo = self.yo.id.clone();
        let Some(l) = self.llamada.as_mut().filter(|l| l.sala == canal) else { return };
        let de = datos["de"].as_str().unwrap_or_default().to_string();
        let uid = datos["u"].as_str().unwrap_or_default();
        match evento {
            "adios" => self.fuera(&de).await,
            "estado" if uid != yo && l.permitidos.contains(uid) => {
                let p = Persona::de(&datos);
                if let Some(a) = l.gente.get_mut(&de).filter(|a| a.uid == p.uid && a.n < p.n) {
                    *a = p;
                    self.pintar_llamada();
                }
            }
            "senal" if datos["para"] == l.v.ses.as_str() && uid != yo && l.permitidos.contains(uid) && l.gente.get(&de).is_none_or(|p| p.uid == uid) => {
                l.v.recibir(&de, json!({"desc": datos["desc"].take(), "cand": datos["cand"].take()}))
            }
            _ => {}
        }
    }
    pub fn voz(&mut self, a: voz::Aviso) {
        let Some(l) = &mut self.llamada else { return };
        match a {
            voz::Aviso::Senal { para, mut datos } => {
                datos["de"] = json!(l.v.ses);
                datos["u"] = json!(self.yo.id);
                datos["para"] = json!(para);
                let _ = self.vivo.send(Orden::Emitir { canal: l.sala.clone(), evento: "senal".into(), datos });
            }
            voz::Aviso::Estado { ses, unido } => {
                if unido { l.unidos.insert(ses) } else { l.unidos.remove(&ses) };
                self.pintar_llamada();
            }
        }
    }

    pub async fn mensaje_de_llamada(&mut self, m: &Mensaje, nuevo: bool) {
        let grupo = self.canales.get(&m.channel_id).is_some_and(|c| c.es_grupo());
        if !nuevo {
            if m.content != LLAMANDO && !(grupo && m.content == EN_CURSO) && self.entrante.as_ref().is_some_and(|e| e.id == m.id) {
                self.fin_entrante();
            }
            return;
        }
        if m.user_id == self.yo.id {
            return;
        }
        let aqui = self.llamada.as_ref().filter(|l| l.canal == m.channel_id);
        if m.content == RECHAZADA && !grupo && aqui.is_some_and(|l| l.inicio.is_none()) {
            if let Some(l) = &mut self.llamada {
                l.limite = None;
            }
            self.sonidos.parar();
            self.pintar_llamada();
            return self.avisar("Ha rechazado la llamada");
        }
        let privado = self.canales.get(&m.channel_id).is_some_and(|c| c.server_id.is_none());
        let reciente = (chrono::Local::now() - fecha(&m.created_at)).num_seconds() < 40;
        if m.content != LLAMANDO || !privado || !reciente || self.llamada.as_ref().is_some_and(|l| l.canal == m.channel_id) || self.entrante.is_some() {
            return;
        }
        if self.yo.status == "ocupado" || self.callado(&m.channel_id) || self.bloqueados.contains(&m.user_id) {
            return;
        }
        self.entrante = Some(Entrante { id: m.id, canal: m.channel_id.clone(), hasta: Instant::now() + Duration::from_secs(40) });
        if sistema::activa() || cfg!(not(target_os = "android")) {
            self.repetir("entrante");
        }
        let mut n = self.nombre(&m.user_id);
        if let Some(c) = self.canales.get(&m.channel_id).filter(|c| c.es_grupo()) {
            n = format!("{n} · {}", self.titulo(c));
        }
        self.ui(move |d| d.set_entrante(n.into()));
    }
    fn fin_entrante(&mut self) {
        if let Some(e) = self.entrante.take() {
            sistema::quitar_aviso(&e.canal, true);
            self.sonidos.parar();
            self.ui(|d| d.set_entrante("".into()));
        }
    }
    pub async fn accion_llamada(&mut self, a: &str) -> Res<()> {
        match a {
            "entrar" => {
                let Some(c) = self.canal.clone() else { return Ok(()) };
                return self.entrar_llamada(&c, false).await;
            }
            "colgar" => self.colgar().await,
            "contestar" => {
                let Some(c) = self.entrante.as_ref().map(|e| e.canal.clone()) else { return Ok(()) };
                self.fin_entrante();
                self.ir(&c).await?;
                return self.entrar_llamada(&c, true).await;
            }
            "rechazar" => {
                let Some(c) = self.entrante.as_ref().map(|e| e.canal.clone()) else { return Ok(()) };
                self.fin_entrante();
                if self.canales.get(&c).is_some_and(|c| c.es_grupo()) {
                    return Ok(());
                }
                for m in self.api.crear::<Mensaje>("messages", json!({"channel_id": c, "content": RECHAZADA})).await? {
                    self.poner(m);
                }
                self.pintar_chat();
            }
            "cam" | "pan" => {
                let Some(l) = &self.llamada else { return Ok(()) };
                let q = if a == "cam" { voz::Que::Cam } else { voz::Que::Pan };
                if l.v.emite(q) {
                    l.v.apagar(q);
                    return Ok(());
                }
                l.v.calidad(calidad(&self.guardado.calidad, self.guardado.nitidez, l.gente.len()));
                let (f, bus) = (l.v.encender(q), self.bus.clone());
                crate::oido::al_encender(f, move |bien| {
                    if !bien {
                        bus.enviar(crate::estado::Accion::Aviso(if q == voz::Que::Cam { "No se pudo usar la cámara. Mira que esté conectada y que no la use otro programa" } else { "No se pudo compartir la pantalla" }.into()));
                    }
                });
            }
            _ if a.starts_with("sonido:") => {
                if let (Some(l), Some((f, n))) = (&mut self.llamada, a[7..].rsplit_once(':')) {
                    let n = n.parse().unwrap_or(100).min(200);
                    if let Some((s, _)) = l.gente.iter().find(|(_, p)| p.pan == f) {
                        l.v.volumen_pantalla(s, n as f32 / 100.0);
                        l.sonidos.insert(f.into(), n);
                    }
                    self.pintar_llamada();
                }
            }
            _ if a.starts_with("volumen:") => {
                if let Some((u, n)) = a[8..].split_once(':') {
                    self.poner_volumen(u, n.parse().unwrap_or(100));
                }
            }
            "mudo" | "sordo" => {
                if a == "sordo" {
                    self.sordo = !self.sordo;
                    self.mudo = if self.sordo { self.mudo_antes = self.mudo; true } else { self.mudo_antes };
                } else {
                    self.mudo = !self.mudo && !self.sordo;
                    self.sordo = false;
                }
                if let Some(l) = &self.llamada {
                    l.v.mudo(self.mudo);
                    l.v.sordo(self.sordo);
                }
                self.sonar(if self.mudo { "silenciar" } else { "activar" });
                self.contarme();
                self.pintar_llamada();
            }
            _ => {}
        }
        Ok(())
    }
    /// Empieza a compartir o, si ya se compartía, cambia de fuente sin cortar.
    pub async fn compartir(&mut self, fuente: &str) -> Res<()> {
        let Some(l) = &self.llamada else { return Ok(()) };
        l.v.calidad(calidad(&self.guardado.calidad, self.guardado.nitidez, l.gente.len()));
        l.v.compartir(fuente, !self.guardado.pantalla_muda);
        if l.v.emite(voz::Que::Pan) { Ok(()) } else { self.accion_llamada("pan").await }
    }
    pub fn poner_volumen(&mut self, uid: &str, n: u32) {
        let n = n.min(400);
        self.guardado.volumenes.insert(uid.into(), n);
        if let Some(l) = &self.llamada {
            for (s, _) in l.gente.iter().filter(|(_, p)| p.uid == uid) {
                l.v.volumen(s, n as f32 / 100.0);
            }
        }
        self.guardar();
    }
    pub async fn revisar_llamada(&mut self) -> Res<()> {
        let Some(id) = self.llamada.as_ref().map(|l| l.canal.clone()) else { return Ok(()) };
        let Some(c) = self.canales.get(&id).cloned() else {
            self.colgar().await;
            return Err(Fallo("Has salido de la llamada: ya no tienes acceso a ese canal".into()));
        };
        let p = self.miembros_de(&c).await?;
        self.traer_perfiles(p.iter().cloned()).await?;
        let Some(l) = &mut self.llamada else { return Ok(()) };
        l.permitidos = p;
        let sobran: Vec<String> = l.gente.iter().filter(|(_, p)| !l.permitidos.contains(&p.uid)).map(|(s, _)| s.clone()).collect();
        for s in sobran {
            self.fuera(&s).await;
        }
        Ok(())
    }
    pub async fn latido_llamada(&mut self) {
        let ahora = Instant::now();
        if self.entrante.as_ref().is_some_and(|e| e.hasta < ahora) {
            self.fin_entrante();
        }
        let Some(l) = &mut self.llamada else { return };
        let idos: Vec<String> = l.ausentes.iter().filter(|(s, t)| **t < ahora && !l.unidos.contains(*s)).map(|(s, _)| s.clone()).collect();
        let vencida = l.limite.is_some_and(|t| t < ahora);
        let (dentro, canal, mensaje) = (l.dentro, l.canal.clone(), l.mensaje);
        let nadie = l.solo.is_some_and(|t| t + ESPERA < ahora);
        if l.solo.is_none() && (l.inicio.is_some() || !l.gente.is_empty()) {
            let s = l.desde.get_or_insert(ahora).elapsed().as_secs();
            if s != l.segundos {
                l.segundos = s;
                let t = if s < 3600 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) };
                let peor = l.gente.keys().filter_map(|s| l.v.red(s)).fold(None, |a: Option<(u32, f32)>, b| Some(a.map_or(b, |a| (a.0.max(b.0), a.1.max(b.1)))));
                l.red = peor.map_or((0, "Midiendo la conexión…".into()), |(ms, p)| {
                    let n = if ms > 300 || p > 0.1 { 3 } else if ms > 150 || p > 0.03 { 2 } else { 1 };
                    (n, format!("{} · {ms} ms{}", ["Buena conexión", "Conexión regular", "Mala conexión"][n as usize - 1], if p > 0.005 { format!(" · se pierde el {:.0} %", (p * 100.0).max(1.0)) } else { String::new() }))
                });
                let (red, ping) = l.red.clone();
                let _ = self.bus.ventana.upgrade_in_event_loop(move |v| {
                    let d = v.global::<Datos>();
                    d.set_llamada_tiempo(t.into());
                    d.set_llamada_red(red);
                    d.set_llamada_ping(ping.into());
                });
            }
        }
        let niveles = l.v.niveles();
        let hablan: HashSet<String> = niveles.into_iter().filter(|(_, n)| *n > 0.03).map(|(s, _)| s).collect();
        let sin_micro = l.v.sin_micro();
        let suenan: HashSet<String> = l.gente.iter().filter(|(s, p)| !p.pan.is_empty() && l.v.pantalla_suena(s)).map(|(_, p)| p.pan.clone()).collect();
        let mut cambia = hablan != l.hablan || sin_micro != l.sin_micro || suenan != l.suenan;
        l.suenan = suenan;
        l.v.anchura(ANCHURA.load(Relaxed));
        #[cfg(windows)]
        let cerrada = l.v.cerrada();
        #[cfg(not(windows))]
        let cerrada = false;
        let emite = [l.v.emite(voz::Que::Cam), l.v.emite(voz::Que::Pan)];
        let cuenta = emite != l.emite;
        l.emite = emite;
        cambia |= cuenta;
        l.hablan = hablan;
        let avisa = sin_micro && !l.sin_micro;
        let hablando = l.v.habla_mudo() && self.mudo && l.avisado.is_none_or(|t| t.elapsed() > Duration::from_secs(60));
        if hablando {
            l.avisado = Some(ahora);
        }
        l.sin_micro = sin_micro;
        let llama = l.llamar.is_some_and(|t| t < ahora);
        if llama {
            l.llamar = None;
        }
        if cuenta {
            self.contarme();
        }
        if cerrada {
            self.avisar("Has dejado de compartir: se cerró la ventana");
        }
        if avisa {
            self.avisar("Sin micrófono: entras solo para escuchar");
        }
        if hablando {
            self.avisar("Tienes el micrófono silenciado: no te oye nadie");
        }
        for s in idos {
            self.fuera(&s).await;
        }
        if nadie || vencida && !dentro {
            self.colgar().await;
            return self.avisar(if dentro { "Has salido de la llamada: no se ha unido nadie" } else { "No se pudo entrar en la llamada" });
        }
        if vencida {
            if let Some(l) = &mut self.llamada {
                l.limite = None;
            }
            self.sonidos.parar();
            self.avisar("No contesta");
            if let Some(m) = mensaje {
                self.anotar(m, PERDIDA).await;
            }
            return self.pintar_llamada();
        }
        if llama {
            match self.api.crear::<Mensaje>("messages", json!({"channel_id": canal, "content": LLAMANDO})).await {
                Ok(m) => {
                    if let (Some(l), Some(m)) = (&mut self.llamada, m.first()) {
                        l.mensaje = Some(m.id);
                        l.limite = Some(ahora + Duration::from_secs(40));
                    }
                    m.into_iter().for_each(|m| self.poner(m));
                    self.pintar_chat();
                    self.repetir("saliente");
                    self.pintar_llamada();
                }
                Err(e) => {
                    self.colgar().await;
                    self.avisar(e.0);
                }
            }
        } else if cambia {
            self.pintar_llamada();
        }
    }
    pub fn pintar_llamada(&self) {
        let (mudo, sordo) = (self.mudo, self.sordo);
        let Some(l) = &self.llamada else {
            return self.ui(move |d| {
                d.set_mudo(mudo);
                d.set_sordo(sordo);
                d.set_en_llamada(false);
                d.set_teatro(false);
                d.set_llamada_canal("".into());
                d.set_grande("".into());
                d.set_videos(ModelRc::default());
                FOTOS.with_borrow_mut(|m| m.clear());
            });
        };
        let uno = |ses: &str, uid: &str, mudo: bool, sordo: bool, unido: bool| {
            let p = self.perfiles.get(uid).cloned().unwrap_or_default();
            Hablante { id: uid.into(), nombre: p.nombre().into(), letra: letra(p.nombre()).into(), color: color(&p.color), cara: p.cara().into(), marco: p.frame.as_str().into(), mudo, sordo, habla: !mudo && l.hablan.contains(ses), unido, volumen: if ses.is_empty() { -1 } else { self.guardado.volumenes.get(uid).copied().unwrap_or(100) as i32 } }
        };
        let mut g = vec![uno("", &self.yo.id, mudo || l.sin_micro, sordo, l.dentro)];
        let mut otros: Vec<_> = l.gente.iter().collect();
        otros.sort_by(|a, b| a.0.cmp(b.0));
        g.extend(otros.into_iter().map(|(s, p)| uno(s, &p.uid, p.mudo, p.sordo, l.unidos.contains(s))));
        let mut videos: Vec<(String, String, bool)> = vec![];
        if l.emite[0] {
            videos.push((l.v.flujo(voz::Que::Cam), "Tú".into(), false));
        }
        if l.emite[1] {
            videos.push((l.v.flujo(voz::Que::Pan), "Tu pantalla".into(), false));
        }
        for p in l.gente.values() {
            let n = self.nombre(&p.uid);
            if !p.pan.is_empty() {
                videos.push((p.pan.clone(), format!("Pantalla de {n}"), true));
            }
            if !p.cam.is_empty() {
                videos.push((p.cam.clone(), n, false));
            }
        }
        videos.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        let emite = l.emite;
        let sonidos: HashMap<String, i32> = l.suenan.iter().map(|f| (f.clone(), l.sonidos.get(f).copied().unwrap_or(100))).collect();
        let titulo = self.canales.get(&l.canal).map(|c| self.titulo(c)).unwrap_or_default();
        let estado = if !l.dentro { "Conectando…" } else if l.mensaje.is_some() && l.inicio.is_none() && l.limite.is_some() { "Llamando…" } else if l.gente.is_empty() && (l.desde.is_none() || l.solo.is_some()) { "Esperando a alguien" } else { "En llamada" };
        let canal = l.canal.clone();
        let sitio = match self.canales.get(&l.canal).and_then(|c| c.server_id.as_ref()).and_then(|s| self.servidores.iter().find(|x| x.id == *s)) {
            Some(s) => format!("{titulo} · {}", s.name),
            None => titulo.clone(),
        };
        self.ui(move |d: &Datos| {
            poner_hablantes(d, g);
            d.set_llamada_sitio(sitio.into());
            d.set_llamada_canal(canal.into());
            d.set_llamada_titulo(titulo.into());
            d.set_llamada_estado(estado.into());
            d.set_mudo(mudo);
            d.set_sordo(sordo);
            d.set_camara(emite[0]);
            d.set_pantalla_compartida(emite[1]);
            FOTOS.with_borrow_mut(|m| {
                m.retain(|k, _| videos.iter().any(|v| v.0 == *k));
                if !d.get_grande().is_empty() && !videos.iter().any(|v| v.0 == d.get_grande().as_str()) {
                    d.set_grande("".into());
                }
                d.set_grande_volumen(sonidos.get(d.get_grande().as_str()).copied().unwrap_or(-1));
                let l: Vec<Video> = videos.into_iter().map(|(f, n, _)| Video { foto: m.get(&f).cloned().unwrap_or_default(), sonido: sonidos.get(&f).copied().unwrap_or(-1), flujo: f.into(), nombre: n.into() }).collect();
                let viejos = d.get_videos();
                if viejos.row_count() == l.len() && viejos.iter().zip(&l).all(|(a, b)| a.flujo == b.flujo && a.nombre == b.nombre && a.sonido == b.sonido) {
                    return;
                }
                d.set_videos(ModelRc::new(VecModel::from(l)));
            });
            d.set_en_llamada(true);
        });
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn huella_como_la_web() {
        assert_eq!(super::huella("abc"), "b5e5acea67d360bfdae048e1");
    }
}
