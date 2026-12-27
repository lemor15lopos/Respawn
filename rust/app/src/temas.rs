use crate::{archivos, sistema, Datos, Ventana, T};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use nucleo::{Fallo, Res};
use serde::{Deserialize, Serialize};
use slint::{Color, ComponentHandle, Rgba8Pixel, SharedPixelBuffer};

pub const COLORES: [(&str, &str); 7] = [("fondo", "Fondo"), ("fondo2", "Barras"), ("panel", "Botones"), ("texto", "Texto"), ("suave", "Texto suave"), ("acento", "Principal"), ("acento2", "Secundario")];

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
}
impl Default for Tema {
    fn default() -> Self {
        let t = |x: &str| x.to_string();
        Self { nombre: t("Neón"), fondo: t("#0d0f17"), fondo2: t("#141826"), panel: t("#1b2033"), texto: t("#eef0ff"), suave: t("#8b91b3"), acento: t("#7c5cff"), acento2: t("#00e5c3"), efecto: t("ninguno") }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Fondo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imagen: Option<String>,
    pub oscuro: u32,
    pub paneles: u32,
}
impl Default for Fondo {
    fn default() -> Self {
        Self { imagen: None, oscuro: 35, paneles: 72 }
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

fn rgb(t: &str) -> Option<[u8; 3]> {
    let h = t.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let n = u32::from_str_radix(h, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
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
        // «Cristal» usa blancos transparentes: aquí se mezclan con el fondo
        if self.efecto == "cristal" {
            let f = rgb(&self.fondo).unwrap_or_default();
            for (k, a) in [("fondo2", 0.1), ("panel", 0.18)] {
                let c = rgb(self.color(k)).unwrap_or_default();
                let m: Vec<String> = (0..3).map(|i| format!("{:02x}", (f[i] as f32 + (c[i] as f32 - f[i] as f32) * a) as u8)).collect();
                *self.color(k) = format!("#{}", m.concat());
            }
            self.efecto = "ninguno".into();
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
    Ok(a)
}
pub fn imagen_a_dato(b: &[u8]) -> Res<String> {
    let i = archivos::abrir(b.to_vec()).ok_or_else(|| Fallo("No se pudo leer esa imagen".into()))?;
    let i = if i.width() > 1920 || i.height() > 1080 { i.thumbnail(1920, 1080) } else { i }.into_rgb8();
    let mut s = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut s, 85).encode_image(&i).map_err(|_| Fallo("No se pudo leer esa imagen".into()))?;
    Ok(format!("data:image/jpeg;base64,{}", B64.encode(s)))
}
fn dato_a_imagen(t: &str) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let b = B64.decode(t.strip_prefix("data:image/")?.split_once(";base64,")?.1).ok()?;
    let i = archivos::abrir(b)?;
    let i = if i.width() > 1920 || i.height() > 1080 { i.thumbnail(1920, 1080) } else { i }.into_rgba8();
    Some(SharedPixelBuffer::clone_from_slice(&i, i.width(), i.height()))
}
impl Aspecto {
    pub fn cargar() -> Self {
        std::fs::read(ruta()).ok().and_then(|b| leer(&b).ok()).unwrap_or_default()
    }
    pub fn guardar(&self) {
        if let Ok(b) = serde_json::to_vec(self) {
            let _ = std::fs::write(ruta(), b);
        }
    }
    pub fn aplicar(&self, v: &slint::Weak<Ventana>) {
        let foto = self.fondo.imagen.as_deref().and_then(dato_a_imagen);
        let alfa = if foto.is_some() { self.fondo.paneles as f32 / 100.0 } else { 1.0 };
        let (mut t, claro, oscuro) = (self.tema.clone(), self.tema.claro(), self.fondo.oscuro as f32 / 100.0);
        let _ = v.upgrade_in_event_loop(move |v| {
            let mut c = |k: &str| rgb(t.color(k)).map_or(Color::default(), |c| Color::from_rgb_u8(c[0], c[1], c[2]));
            let g = v.global::<T>();
            g.set_base(c("fondo"));
            g.set_fondo(c("fondo").with_alpha(alfa));
            g.set_fondo2(c("fondo2").with_alpha(alfa));
            g.set_panel(c("panel").with_alpha(alfa.max(0.6)));
            g.set_ventana(c("fondo2"));
            g.set_texto(c("texto"));
            g.set_suave(c("suave"));
            g.set_acento(c("acento"));
            g.set_verde(c("acento2"));
            let d = v.global::<Datos>();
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
        assert!(l.len() >= 3 && l.iter().any(|t| t.claro()) && l.iter().all(|t| t.efecto != "cristal"));
        let a = leer(br##"{"nombre":"X","fondo":"#ffffff","panel":"url(malo)","fondoApp":{"imagen":"https://malo.es/a.png","paneles":3}}"##).unwrap();
        assert_eq!((a.tema.claro(), a.tema.panel.as_str(), a.fondo.paneles), (true, "#1b2033", 15));
        assert!(dato_a_imagen(a.fondo.imagen.as_deref().unwrap()).is_none() && leer(b"nada").is_err());
        let d = imagen_a_dato(include_bytes!("../ui/icono.png")).unwrap();
        assert!(dato_a_imagen(&d).is_some());
    }
}
