use super::*;
use image::ImageDecoder;
use nucleo::{api::Api, reloj::aparte, Fallo, Res};
use std::path::PathBuf;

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
        let _ = aparte(move || {
            let l = crate::animaciones::leer(&b, |i| {
                let i = if i.width() > 300 || i.height() > 220 { i.thumbnail(300, 220) } else { i }.into_rgba8();
                Some(Foto::clone_from_slice(&i, i.width(), i.height()))
            });
            l.map(|l| crate::animaciones::poner(&bus, r, l))
        }).await;
    }
    aparte(|| miniatura(b, 420, 300)).await.ok()?
}
pub async fn vista(api: &Api, u: &str) -> Option<Vista> {
    static TURNO: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);
    let _t = TURNO.acquire().await.ok()?;
    let v = api.funcion("vista", serde_json::json!({"url": u})).await.ok()?;
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let b = v["foto"].as_str().and_then(|f| base64::Engine::decode(&base64::engine::general_purpose::STANDARD, f.split_once(";base64,")?.1).ok());
    let foto = match b {
        Some(b) => aparte(|| miniatura(b, 400, 240)).await.ok()?,
        None => None,
    };
    let v = Vista { sitio: t("sitio"), titulo: t("titulo"), texto: t("texto"), foto };
    (!v.titulo.is_empty() || v.foto.is_some()).then_some(v)
}
pub async fn foto_grande(api: &Api, ruta: &str) -> Option<Foto> {
    let b = api.bajar("archivos", ruta, 15 * 1024 * 1024).await.ok()?;
    aparte(|| miniatura(b, 1920, 1440)).await.ok()?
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
pub async fn captura() -> Option<PathBuf> {
    aparte(|| voz::captura().and_then(|(w, h, b)| guardar_png("captura", w, h, b))).await.ok().flatten()
}
/// Un archivo hecho aquí, listo para adjuntar.
pub fn nuevo(nombre: &str, b: &[u8]) -> Option<PathBuf> {
    let p = crate::sistema::carpeta().join(nombre);
    crate::disco::escribir(&p, b).then_some(p)
}
/// Sube un archivo elegido y devuelve lo que ocupa.
pub async fn subir(api: &Api, ruta: &str, p: &Path) -> Res<usize> {
    let b = crate::disco::traer(p).await.ok_or_else(|| Fallo(format!("No se pudo leer {}", nombre(p))))?;
    let n = b.len();
    api.subir("archivos", ruta, tipo(p), b).await.map(|_| n)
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
    let p = crate::sistema::carpeta().join(format!("bajando-{}", nucleo::reloj::nuevo_id()));
    let bien = std::fs::write(&p, b).is_ok() && crate::sistema::guardar_descarga(&p, &n, tipo(Path::new(&n)));
    let _ = std::fs::remove_file(&p);
    if bien { Ok(n) } else { Err(Fallo("No se pudo guardar en Descargas".into())) }
}
#[cfg(not(target_os = "android"))]
pub fn escribir(nombre: &str, b: &[u8]) -> Res<String> {
    let p = libre(&descargas(), nombre);
    std::fs::write(&p, b).map_err(|_| Fallo("No se pudo guardar en Descargas".into()))?;
    Ok(super::nombre(&p))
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
