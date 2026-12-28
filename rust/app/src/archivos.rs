use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::path::Path;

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

#[derive(Clone)]
pub struct Vista {
    pub sitio: String,
    pub titulo: String,
    pub texto: String,
    pub foto: Option<Foto>,
}
#[cfg(web)]
pub use crate::web::archivos::*;
#[cfg(not(web))]
#[path = "archivos_nativo.rs"]
mod nativo;
#[cfg(not(web))]
pub use nativo::*;
