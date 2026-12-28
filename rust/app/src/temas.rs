#[cfg(not(web))]
use crate::archivos;
use crate::{sistema, Datos, Ventana, T};
#[cfg(not(web))]
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use nucleo::{Fallo, Res};
use serde::{Deserialize, Serialize};
use slint::{Color, ComponentHandle};

pub const COLORES: [(&str, &str); 7] = [("fondo", "Fondo"), ("fondo2", "Barras"), ("panel", "Botones"), ("texto", "Texto"), ("suave", "Texto suave"), ("acento", "Principal"), ("acento2", "Secundario")];

pub const FUENTES: [(&str, &str); 5] = [("respawn", "Respawn"), ("sistema", "Del sistema"), ("mono", "Monoespaciada"), ("serif", "Con serifa"), ("redonda", "Redonda")];
#[cfg(web)]
const LETRAS: [(&str, &str); 5] = [("respawn", "'Onest Variable',system-ui,sans-serif"), ("sistema", "system-ui,sans-serif"), ("mono", "ui-monospace,Consolas,monospace"), ("serif", "Georgia,serif"), ("redonda", "'Trebuchet MS',Verdana,sans-serif")];
#[cfg(not(any(web, target_os = "android")))]
const LETRAS: [(&str, &str); 5] = [("respawn", "Onest"), ("sistema", "Segoe UI"), ("mono", "Consolas"), ("serif", "Georgia"), ("redonda", "Trebuchet MS")];
#[cfg(target_os = "android")]
const LETRAS: [(&str, &str); 5] = [("respawn", "Onest"), ("sistema", "Roboto"), ("mono", "Droid Sans Mono"), ("serif", "Noto Serif"), ("redonda", "Roboto")];
pub const AJUSTES: [(&str, &str); 3] = [("cover", "Llenar la ventana"), ("contain", "Ver entera"), ("auto", "Repetir en mosaico")];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Tema {
    pub nombre: String,
    pub fondo: String,
    pub fondo2: String,
    pub panel: String,
    pub texto: String,
    pub suave: String,
    pub acento: String,
    pub acento2: String,
    pub efecto: String,
    pub fuente: String,
    pub compacto: bool,
    pub radio: f32,
    pub tamano: f32,
}
impl Default for Tema {
    fn default() -> Self {
        let t = |x: &str| x.to_string();
        Self { nombre: t("Neón"), fondo: t("#0d0f17"), fondo2: t("#141826"), panel: t("#1b2033"), texto: t("#eef0ff"), suave: t("#8b91b3"), acento: t("#7c5cff"), acento2: t("#00e5c3"), efecto: t("ninguno"), fuente: t("respawn"), compacto: false, radio: 14.0, tamano: 15.0 }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Fondo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imagen: Option<String>,
    pub oscuro: u32,
    pub paneles: u32,
    pub borroso: u32,
    pub ajuste: String,
}
impl Default for Fondo {
    fn default() -> Self {
        Self { imagen: None, oscuro: 35, paneles: 72, borroso: 0, ajuste: "cover".into() }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Aspecto {
    #[serde(flatten)]
    pub tema: Tema,
    #[serde(rename = "fondoApp")]
    pub fondo: Fondo,
}

pub fn rgb(t: &str) -> Option<[u8; 3]> {
    let h = t.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let n = u32::from_str_radix(h, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
fn mezcla(a: [u8; 3], b: [u8; 3], p: f32) -> String {
    format!("#{}", (0..3).map(|i| format!("{:02x}", (b[i] as f32 + (a[i] as f32 - b[i] as f32) * p) as u8)).collect::<String>())
}
#[cfg(not(web))]
type Tinta = [u8; 3];
#[cfg(not(web))]
static BARRA: std::sync::Mutex<Option<(Tinta, Tinta)>> = std::sync::Mutex::new(None);

/// La barra de título de Windows, del color del tema.
#[cfg(windows)]
pub fn pintar_barra(v: &Ventana) -> bool {
    use slint::{winit_030::{winit::platform::windows::{Color, WindowExtWindows}, WinitWindowAccessor}, ComponentHandle};
    let Some((f, t)) = *BARRA.lock().unwrap() else { return false };
    let c = |x: Tinta| Color::from_rgb(x[0], x[1], x[2]);
    v.window().with_winit_window(|w| {
        w.set_title_background_color(Some(c(f)));
        w.set_border_color(Some(c(f)));
        w.set_title_text_color(c(t));
    }).is_some()
}
#[cfg(not(any(windows, web)))]
pub fn pintar_barra(_: &Ventana) -> bool {
    true
}
impl Tema {
    pub fn color(&mut self, k: &str) -> &mut String {
        match k {
            "fondo" => &mut self.fondo,
            "fondo2" => &mut self.fondo2,
            "panel" => &mut self.panel,
            "texto" => &mut self.texto,
            "suave" => &mut self.suave,
            "acento" => &mut self.acento,
            _ => &mut self.acento2,
        }
    }
    pub fn validar(mut self) -> Self {
        let mut base = Tema::default();
        self.nombre = self.nombre.chars().take(30).collect();
        for (k, _) in COLORES {
            if rgb(self.color(k)).is_none() {
                *self.color(k) = base.color(k).clone();
            }
        }
        self.tamano = if self.tamano.is_finite() { self.tamano.clamp(12.0, 24.0) } else { 15.0 };
        self.radio = if self.radio.is_finite() { self.radio.clamp(0.0, 24.0) } else { 14.0 };
        if !["cristal", "translucido", "synthwave"].contains(&self.efecto.as_str()) {
            self.efecto = "ninguno".into();
        }
        self
    }
    /// «Cristal» usa blancos transparentes: aquí se mezclan con el fondo.
    fn a_la_vista(mut self) -> Self {
        if self.efecto == "cristal" {
            let f = rgb(&self.fondo).unwrap_or_default();
            for (k, a) in [("fondo2", 0.1), ("panel", 0.18)] {
                let c = rgb(self.color(k)).unwrap_or_default();
                *self.color(k) = mezcla(c, f, a);
            }
        }
        self
    }
    pub fn claro(&self) -> bool {
        rgb(&self.fondo).is_some_and(|c| c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11 > 150.0)
    }
}
pub fn listos() -> Vec<Tema> {
    serde_json::from_str::<Vec<Tema>>(include_str!("temas.json")).unwrap_or_default().into_iter().map(Tema::validar).collect()
}
fn ruta() -> std::path::PathBuf {
    sistema::carpeta().join("aspecto.tema")
}
pub fn leer(b: &[u8]) -> Res<Aspecto> {
    let mut a: Aspecto = serde_json::from_slice(b).map_err(|_| Fallo("Ese archivo no es un tema de Respawn".into()))?;
    a.tema = a.tema.validar();
    a.fondo.oscuro = a.fondo.oscuro.min(90);
    a.fondo.paneles = a.fondo.paneles.clamp(15, 100);
    a.fondo.borroso = a.fondo.borroso.min(30);
    Ok(a)
}
#[cfg(web)]
pub use crate::web::lienzo::{dato_a_imagen, imagen, muestra};
#[cfg(not(web))]
pub async fn imagen(p: std::path::PathBuf) -> Res<String> {
    let b = crate::disco::traer(&p).await.unwrap_or_default();
    nucleo::reloj::aparte(move || imagen_a_dato(&b)).await.map_err(|_| Fallo("No se pudo leer esa imagen".into()))?
}
/// Los colores de una imagen, en pequeño.
#[cfg(not(web))]
async fn muestra(t: &str) -> Option<Vec<[u8; 3]>> {
    Some(archivos::abrir(B64.decode(t.split_once(";base64,")?.1).ok()?)?.thumbnail_exact(72, 72).into_rgb8().pixels().map(|p| p.0).collect())
}
#[cfg(not(web))]
pub fn imagen_a_dato(b: &[u8]) -> Res<String> {
    let i = archivos::abrir(b.to_vec()).ok_or_else(|| Fallo("No se pudo leer esa imagen".into()))?;
    let i = if i.width() > 1920 || i.height() > 1080 { i.thumbnail(1920, 1080) } else { i }.into_rgb8();
    let mut s = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut s, 85).encode_image(&i).map_err(|_| Fallo("No se pudo leer esa imagen".into()))?;
    Ok(format!("data:image/jpeg;base64,{}", B64.encode(s)))
}
#[cfg(not(web))]
fn dato_a_imagen(t: &str, borroso: u32) -> Option<archivos::Foto> {
    let b = B64.decode(t.strip_prefix("data:image/")?.split_once(";base64,")?.1).ok()?;
    let i = archivos::abrir(b)?;
    let i = if i.width() > 1920 || i.height() > 1080 { i.thumbnail(1920, 1080) } else { i };
    let i = if borroso > 0 { i.thumbnail(960, 540).fast_blur(borroso as f32 / 2.0) } else { i }.into_rgba8();
    Some(archivos::Foto::clone_from_slice(&i, i.width(), i.height()))
}
fn hsl(h: f32, s: f32, l: f32) -> String {
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", f(0.0), f(8.0), f(4.0))
}
pub async fn de_imagen(t: &str, base: &Tema) -> Option<Tema> {
    muestra(t).await.map(|l| de_tonos(&l, base))
}
fn de_tonos(l: &[[u8; 3]], base: &Tema) -> Tema {
    let mut tonos = [(0f32, 0usize); 24];
    tonos.iter_mut().enumerate().for_each(|(i, t)| t.1 = i);
    for p in l {
        let [r, v, a] = p.map(|x| x as f32 / 255.0);
        let (m, x) = (r.max(v).max(a), r.max(v).max(a) - r.min(v).min(a));
        if x < 0.08 {
            continue;
        }
        let h = if m == r { ((v - a) / x + 6.0) % 6.0 } else if m == v { (a - r) / x + 2.0 } else { (r - v) / x + 4.0 };
        tonos[(h * 4.0) as usize % 24].0 += x * x * m;
    }
    tonos.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (hay, k) = (tonos[0].0 > 0.0, tonos[0].1);
    let (h, s) = (if hay { k } else { 17 } as f32 * 15.0 + 7.0, if hay { 1.0 } else { 0.15 });
    let h2 = tonos.iter().find(|t| t.0 > tonos[0].0 * 0.08 && { let d = t.1.abs_diff(k); d.min(24 - d) >= 4 }).map_or((h + 150.0) % 360.0, |t| t.1 as f32 * 15.0 + 7.0);
    Tema { nombre: "Mi imagen".into(), fondo: hsl(h, 0.34 * s, 0.065), fondo2: hsl(h, 0.30 * s, 0.115), panel: hsl(h, 0.27 * s, 0.18), texto: hsl(h, 0.5 * s, 0.96), suave: hsl(h, 0.22 * s, 0.70),
        acento: hsl(h, 0.72 * s, 0.56), acento2: hsl(h2, 0.8 * s, 0.62), efecto: "ninguno".into(), ..base.clone() }
}
impl Aspecto {
    pub fn cargar() -> Self {
        sistema::recordado(&ruta()).and_then(|b| leer(&b).ok()).unwrap_or_default()
    }
    pub fn guardar(&self) {
        if let Ok(b) = serde_json::to_vec(self) {
            crate::disco::escribir(ruta(), &b);
        }
    }
    pub fn aplicar(&self, v: &slint::Weak<Ventana>) {
        #[cfg(web)]
        crate::web::poner_borroso(self.fondo.borroso);
        let foto = self.fondo.imagen.as_deref().and_then(|i| dato_a_imagen(i, self.fondo.borroso));
        let ajuste = self.fondo.ajuste.clone();
        let alfa = if foto.is_some() { self.fondo.paneles as f32 / 100.0 } else { 1.0 };
        let (mut t, claro, oscuro) = (self.tema.clone().a_la_vista(), self.tema.claro(), self.fondo.oscuro as f32 / 100.0);
        let de = |t: &mut Tema, k: &str| rgb(t.color(k)).unwrap_or_default();
        let (a, a2, f, f2) = (de(&mut t, "acento"), de(&mut t, "acento2"), de(&mut t, "fondo"), de(&mut t, "fondo2"));
        let (marca2, sup, vent) = (mezcla(a, a2, 0.72), mezcla(f2, f, 0.62), mezcla(f2, a, 0.94));
        #[cfg(not(web))]
        let cielo = foto.as_ref().map(|f| {
            let n = (f.width() * f.height().min(24)) as usize;
            let s = f.as_slice()[..n].iter().fold([0u64; 3], |s, p| [s[0] + p.r as u64, s[1] + p.g as u64, s[2] + p.b as u64]);
            s.map(|x| (x / n.max(1) as u64) as u8)
        });
        #[cfg(not(web))]
        let barra = rgb(&cielo.map_or_else(|| mezcla(f, a, 0.94), |c| mezcla(f, c, oscuro))).unwrap_or(f);
        #[cfg(not(web))]
        let _ = BARRA.lock().unwrap().replace((barra, rgb(t.color("texto")).unwrap_or_default()));
        let _ = v.upgrade_in_event_loop(move |v| {
            #[cfg(not(web))]
            pintar_barra(&v);
            let pinta = |t: &str| rgb(t).map_or(Color::default(), |c| Color::from_rgb_u8(c[0], c[1], c[2]));
            let mut c = |k: &str| rgb(t.color(k)).map_or(Color::default(), |c| Color::from_rgb_u8(c[0], c[1], c[2]));
            let g = v.global::<T>();
            g.set_base(c("fondo"));
            g.set_fondo(c("fondo").with_alpha(alfa));
            g.set_fondo2(c("fondo2").with_alpha(alfa));
            g.set_panel(c("panel").with_alpha(alfa.max(0.6)));
            g.set_ventana(pinta(&vent));
            g.set_marca2(pinta(&marca2));
            g.set_sup(pinta(&sup).with_alpha(alfa));
            g.set_texto(c("texto"));
            g.set_suave(c("suave"));
            g.set_acento(c("acento"));
            g.set_verde(c("acento2"));
            let d = v.global::<Datos>();
            if let Some((_, l)) = LETRAS.iter().find(|l| l.0 == t.fuente) {
                g.set_letra((*l).into());
            }
            g.set_efecto(t.efecto.as_str().into());
            g.set_compacto(t.compacto);
            g.set_radio(t.radio);
            g.set_tam(t.tamano);
            d.set_ajuste(ajuste.into());
            d.set_oscuro(oscuro);
            d.set_fondo(foto.map(slint::Image::from_rgba8).unwrap_or_default());
            v.invoke_claro(claro);
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn temas() {
        let l = listos();
        assert!(l.len() >= 3 && l.iter().any(|t| t.claro()));
        let a = leer(br##"{"nombre":"X","fondo":"#ffffff","panel":"url(malo)","fondoApp":{"imagen":"https://malo.es/a.png","paneles":3}}"##).unwrap();
        assert_eq!((a.tema.claro(), a.tema.panel.as_str(), a.fondo.paneles), (true, "#1b2033", 15));
        assert!(dato_a_imagen(a.fondo.imagen.as_deref().unwrap(), 0).is_none() && leer(b"nada").is_err());
        let d = imagen_a_dato(include_bytes!("../ui/icono.png")).unwrap();
        assert!(dato_a_imagen(&d, 5).is_some());
        let l: Vec<_> = archivos::abrir(include_bytes!("../ui/icono.png").to_vec()).unwrap().thumbnail_exact(72, 72).into_rgb8().pixels().map(|p| p.0).collect();
        let t = de_tonos(&l, &Tema::default());
        assert!(t.nombre == "Mi imagen" && rgb(&t.acento).is_some() && !t.claro());
    }
}
