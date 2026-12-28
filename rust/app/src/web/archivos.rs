//! Archivos que se envían, se ven o se guardan desde la página.
use super::lienzo;
use crate::{archivos::{tipo, Foto, Vista, TOPE}, disco};
use js_sys::{Array, Uint8Array};
use nucleo::{api::Api, Fallo, Res};
use std::path::{Path, PathBuf};
use wasm_bindgen::JsCast;
use web_sys::{Blob, BlobPropertyBag, File, HtmlAnchorElement, Url};

pub fn temporal() -> PathBuf {
    "elegido".into()
}
pub async fn foto(api: &Api, _: &crate::Bus, ruta: &str) -> Option<Foto> {
    lienzo::foto(&api.bajar_blob("archivos", ruta, 15 << 20).await.ok()?).await
}
/// Ya se tiene entera: es la misma que se ve en el chat.
pub async fn foto_grande(_: &Api, _: &str) -> Option<Foto> {
    None
}
pub async fn vista(api: &Api, u: &str) -> Option<Vista> {
    let v = api.funcion("vista", serde_json::json!({"url": u})).await.ok()?;
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let foto = match v["foto"].as_str().filter(|f| f.starts_with("data:image/") && !f.contains(['"', '<'])) {
        Some(f) => lienzo::abrir(f).await.map(|i| Foto::de_url(f, i.natural_width(), i.natural_height())),
        None => None,
    };
    let v = Vista { sitio: t("sitio"), titulo: t("titulo"), texto: t("texto"), foto };
    (!v.titulo.is_empty() || v.foto.is_some()).then_some(v)
}
pub fn previa(p: &Path) -> Option<Foto> {
    let f = disco::archivo(p).filter(|_| tipo(p).starts_with("image/"))?;
    Some(Foto::de_url(Url::create_object_url_with_blob(&f).ok()?, 1, 1))
}
pub fn previa_de(p: &Path, _: u32, _: u32) -> Option<Foto> {
    previa(p)
}
fn a_archivo(b: &Blob, nombre: &str, clase: &str) -> Option<File> {
    let o = web_sys::FilePropertyBag::new();
    o.set_type(clase);
    File::new_with_blob_sequence_and_options(&Array::of1(b), nombre, &o).ok()
}
fn blob(b: &[u8], clase: &str) -> Option<Blob> {
    let o = BlobPropertyBag::new();
    o.set_type(clase);
    Blob::new_with_u8_array_sequence_and_options(&Array::of1(&Uint8Array::from(b)), &o).ok()
}
pub fn nuevo(nombre: &str, b: &[u8]) -> Option<PathBuf> {
    let t = tipo(Path::new(nombre));
    Some(disco::poner(a_archivo(&blob(b, t)?, nombre, t)?))
}
pub async fn captura() -> Option<PathBuf> {
    let (w, h, b) = voz::captura().await?;
    let n = chrono::Local::now().format("captura-%H%M%S.png").to_string();
    Some(disco::poner(a_archivo(&lienzo::png(w, h, &b).await?, &n, "image/png")?))
}
pub async fn subir(api: &Api, ruta: &str, p: &Path) -> Res<usize> {
    let f = disco::archivo(p).ok_or_else(|| Fallo("No se pudo leer ese archivo".into()))?;
    api.subir_archivo("archivos", ruta, tipo(p), &f).await.map(|_| f.size() as usize)
}
fn descargar(b: &Blob, nombre: &str) -> Res<String> {
    let hecho = || {
        let u = Url::create_object_url_with_blob(b).ok()?;
        let a: HtmlAnchorElement = super::zonas::documento().create_element("a").ok()?.unchecked_into();
        a.set_href(&u);
        a.set_download(nombre);
        a.click();
        nucleo::reloj::lanzar(async move {
            nucleo::reloj::sleep(nucleo::reloj::Duration::from_secs(30)).await;
            let _ = Url::revoke_object_url(&u);
        });
        Some(nombre.to_string())
    };
    hecho().ok_or_else(|| Fallo("No se pudo guardar en Descargas".into()))
}
pub async fn guardar(api: &Api, ruta: &str, nombre: &str) -> Res<String> {
    descargar(&api.bajar_blob("archivos", ruta, TOPE as usize).await?, nombre)
}
pub fn escribir(nombre: &str, b: &[u8]) -> Res<String> {
    descargar(&blob(b, "application/json").ok_or_else(|| Fallo("No se pudo guardar en Descargas".into()))?, nombre)
}
