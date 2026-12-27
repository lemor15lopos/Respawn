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
fn miniatura(b: Vec<u8>) -> Option<Foto> {
    let i = abrir(b)?;
    let i = if i.width() > 420 || i.height() > 300 { i.thumbnail(420, 300) } else { i }.into_rgba8();
    Some(Foto::clone_from_slice(&i, i.width(), i.height()))
}
pub async fn foto(api: &Api, ruta: &str) -> Option<Foto> {
    let b = api.bajar("archivos", ruta, 15 * 1024 * 1024).await.ok()?;
    tokio::task::spawn_blocking(|| miniatura(b)).await.ok()?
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
        assert!(miniatura(b"esto no es una foto".to_vec()).is_none());
    }
}
