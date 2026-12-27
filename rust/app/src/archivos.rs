use image::ImageDecoder;
use nucleo::{api::Api, Fallo, Res};
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::path::{Path, PathBuf};

pub type Foto = SharedPixelBuffer<Rgba8Pixel>;
pub const TOPE: u64 = 50 * 1024 * 1024;
const TIPOS: [(&str, &str); 14] = [("png", "image/png"), ("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("gif", "image/gif"), ("webp", "image/webp"), ("mp4", "video/mp4"), ("webm", "video/webm"), ("mp3", "audio/mpeg"),
    ("ogg", "audio/ogg"), ("wav", "audio/wav"), ("pdf", "application/pdf"), ("txt", "text/plain"), ("zip", "application/zip"), ("json", "application/json")];

pub fn extension(p: &Path) -> String {
    let e: String = p.extension().and_then(|e| e.to_str()).unwrap_or("bin").chars().filter(char::is_ascii_alphanumeric).take(8).collect();
    if e.is_empty() { "bin".into() } else { e.to_lowercase() }
}
pub fn tipo(p: &Path) -> &'static str {
    let e = extension(p);
    TIPOS.iter().find(|t| t.0 == e).map_or("application/octet-stream", |t| t.1)
}
pub fn nombre(p: &Path) -> String {
    p.file_name().map_or("archivo".into(), |n| n.to_string_lossy().chars().take(200).collect())
}
pub fn tamano(b: i64) -> String {
    match b {
        0..1024 => format!("{b} B"),
        1024..1_048_576 => format!("{} KB", b / 1024),
        _ => format!("{:.1} MB", b as f64 / 1_048_576.0).replace('.', ","),
    }
}

pub fn abrir(b: Vec<u8>) -> Option<image::DynamicImage> {
    let mut l = image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?;
    let mut limites = image::Limits::default();
    limites.max_image_width = Some(10_000);
    limites.max_image_height = Some(10_000);
    limites.max_alloc = Some(120 * 1024 * 1024);
    l.limits(limites);
    let mut d = l.into_decoder().ok()?;
    if d.total_bytes() > 120 * 1024 * 1024 {
        return None;
    }
    let giro = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut i = image::DynamicImage::from_decoder(d).ok()?;
    i.apply_orientation(giro);
    Some(i)
}
fn miniatura(b: Vec<u8>, w: u32, h: u32) -> Option<Foto> {
    let i = abrir(b)?;
    let i = if i.width() > w || i.height() > h { i.thumbnail(w, h) } else { i }.into_rgba8();
    Some(Foto::clone_from_slice(&i, i.width(), i.height()))
}
pub async fn foto(api: &Api, bus: &crate::Bus, ruta: &str) -> Option<Foto> {
    let b = api.bajar("archivos", ruta, 15 * 1024 * 1024).await.ok()?;
    if b.starts_with(b"GIF8") {
        let (bus, r, b) = (bus.clone(), ruta.to_string(), b.clone());
        let _ = tokio::task::spawn_blocking(move || {
            let l = crate::animaciones::leer(&b, |i| {
                let i = if i.width() > 300 || i.height() > 220 { i.thumbnail(300, 220) } else { i }.into_rgba8();
                Some(Foto::clone_from_slice(&i, i.width(), i.height()))
            });
            l.map(|l| crate::animaciones::poner(&bus, r, l))
        }).await;
    }
    tokio::task::spawn_blocking(|| miniatura(b, 420, 300)).await.ok()?
}
#[derive(Clone)]
pub struct Vista {
    pub sitio: String,
    pub titulo: String,
    pub texto: String,
    pub foto: Option<Foto>,
}
pub async fn vista(api: &Api, u: &str) -> Option<Vista> {
    static TURNO: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);
    let _t = TURNO.acquire().await.ok()?;
    let v = api.funcion("vista", serde_json::json!({"url": u})).await.ok()?;
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let b = v["foto"].as_str().and_then(|f| base64::Engine::decode(&base64::engine::general_purpose::STANDARD, f.split_once(";base64,")?.1).ok());
    let foto = match b {
        Some(b) => tokio::task::spawn_blocking(|| miniatura(b, 400, 240)).await.ok()?,
        None => None,
    };
    let v = Vista { sitio: t("sitio"), titulo: t("titulo"), texto: t("texto"), foto };
    (!v.titulo.is_empty() || v.foto.is_some()).then_some(v)
}
pub async fn foto_grande(api: &Api, ruta: &str) -> Option<Foto> {
    let b = api.bajar("archivos", ruta, 15 * 1024 * 1024).await.ok()?;
    tokio::task::spawn_blocking(|| miniatura(b, 1920, 1440)).await.ok()?
}
/// La miniatura de un archivo elegido, si es una imagen.
pub fn previa(p: &Path) -> Option<Foto> {
    previa_de(p, 200, 150)
}
pub fn previa_de(p: &Path, w: u32, h: u32) -> Option<Foto> {
    let cabe = tipo(p).starts_with("image/") && std::fs::metadata(p).is_ok_and(|m| m.len() < 25 << 20);
    miniatura(cabe.then(|| std::fs::read(p).ok())??, w, h)
}
/// Capturas e imágenes pegadas: se borran al enviarlas y al arrancar.
pub fn temporal() -> PathBuf {
    crate::sistema::carpeta().join("temporal")
}
pub fn guardar_png(nombre: &str, w: u32, h: u32, rgba: Vec<u8>) -> Option<PathBuf> {
    let _ = std::fs::create_dir_all(temporal());
    let p = temporal().join(format!("{nombre}-{}.png", chrono::Local::now().format("%H%M%S%3f")));
    image::RgbaImage::from_raw(w, h, rgba)?.save_with_format(&p, image::ImageFormat::Png).ok()?;
    Some(p)
}
pub fn captura() -> Option<PathBuf> {
    let (w, h, b) = voz::captura()?;
    guardar_png("captura", w, h, b)
}

#[cfg(not(target_os = "android"))]
fn descargas() -> PathBuf {
    let casa = std::env::var("RESPAWN_DATOS").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
    let c = Path::new(&casa).join("Downloads");
    let _ = std::fs::create_dir_all(&c);
    c
}
#[cfg(any(test, not(target_os = "android")))]
fn libre(carpeta: &Path, nombre: &str) -> PathBuf {
    let n: String = nombre.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let n = n.trim_matches([' ', '.']);
    let n = if n.is_empty() { "archivo" } else { n };
    let (base, ext) = n.rsplit_once('.').map_or((n, String::new()), |(b, e)| (b, format!(".{e}")));
    let reservado = ["con", "prn", "aux", "nul"].contains(&base.to_lowercase().as_str());
    let base = if reservado { format!("_{base}") } else { base.into() };
    (0..).map(|i| carpeta.join(if i == 0 { format!("{base}{ext}") } else { format!("{base} ({i}){ext}") })).find(|p| !p.exists()).unwrap_or_default()
}
pub async fn guardar(api: &Api, ruta: &str, nombre: &str) -> Res<String> {
    let b = api.bajar("archivos", ruta, TOPE as usize).await?;
    escribir(nombre, &b)
}
#[cfg(target_os = "android")]
pub fn escribir(nombre: &str, b: &[u8]) -> Res<String> {
    let n: String = nombre.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let p = crate::sistema::carpeta().join(format!("bajando-{}", uuid::Uuid::new_v4()));
    let bien = std::fs::write(&p, b).is_ok() && crate::sistema::guardar_descarga(&p, &n, tipo(Path::new(&n)));
    let _ = std::fs::remove_file(&p);
    if bien { Ok(n) } else { Err(Fallo("No se pudo guardar en Descargas".into())) }
}
#[cfg(not(target_os = "android"))]
pub fn escribir(nombre: &str, b: &[u8]) -> Res<String> {
    let p = libre(&descargas(), nombre);
    std::fs::write(&p, b).map_err(|_| Fallo("No se pudo guardar en Descargas".into()))?;
    Ok(self::nombre(&p))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres() {
        let c = Path::new("Z:/no-existe");
        assert_eq!(libre(c, "../../malo.exe"), c.join("_.._malo.exe"));
        assert_eq!(libre(c, "nul.txt"), c.join("_nul.txt"));
        assert_eq!(libre(c, "..."), c.join("archivo"));
        assert_eq!((tipo(Path::new("a.PNG")), extension(Path::new("a"))), ("image/png", "bin".into()));
        assert_eq!((tamano(900), tamano(2048), tamano(1_572_864)), ("900 B".into(), "2 KB".into(), "1,5 MB".into()));
        assert!(miniatura(b"esto no es una foto".to_vec(), 9, 9).is_none());
    }
}
