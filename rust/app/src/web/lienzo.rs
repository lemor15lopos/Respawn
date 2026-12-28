//! Fotos: las abre, recorta y guarda el navegador.
use crate::{archivos::{self, Foto}, disco};
use nucleo::{Fallo, Res};
use std::path::PathBuf;
use wasm_bindgen::{closure::Closure, Clamped, JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement, ImageBitmap, ImageData};

fn mal() -> Fallo {
    Fallo("No se pudo leer esa imagen".into())
}
fn lienzo(w: u32, h: u32) -> Option<(HtmlCanvasElement, CanvasRenderingContext2d)> {
    let c: HtmlCanvasElement = super::zonas::documento().create_element("canvas").ok()?.unchecked_into();
    c.set_width(w);
    c.set_height(h);
    let x = c.get_context("2d").ok()??.unchecked_into();
    Some((c, x))
}
async fn mapa(b: &Blob) -> Option<ImageBitmap> {
    JsFuture::from(web_sys::window()?.create_image_bitmap_with_blob(b).ok()?).await.ok()?.dyn_into().ok()
}
async fn a_blob(c: &HtmlCanvasElement, tipo: &str, calidad: f64) -> Option<Blob> {
    let p = js_sys::Promise::new(&mut |bien, _| {
        let f = Closure::once_into_js(move |b: JsValue| drop(bien.call1(&JsValue::NULL, &b)));
        let _ = c.to_blob_with_type_and_encoder_options(f.unchecked_ref(), tipo, &calidad.into());
    });
    JsFuture::from(p).await.ok()?.dyn_into().ok()
}
pub async fn bytes(b: &Blob) -> Option<Vec<u8>> {
    Some(js_sys::Uint8Array::new(&JsFuture::from(b.array_buffer()).await.ok()?).to_vec())
}
pub async fn abrir(url: &str) -> Option<HtmlImageElement> {
    let i = HtmlImageElement::new().ok()?;
    i.set_src(url);
    JsFuture::from(i.decode()).await.ok()?;
    Some(i)
}
/// Una foto descargada: se queda en el navegador y aquí solo se guarda su dirección y su tamaño.
pub async fn foto(b: &Blob) -> Option<Foto> {
    let f = Foto::de_url(web_sys::Url::create_object_url_with_blob(b).ok()?, 1, 1);
    let url = slint::Image::from_rgba8(f.clone()).url().to_string();
    let i = abrir(&url).await?;
    Some(Foto::medida(f, i.natural_width(), i.natural_height()))
}
/// La extensión y la imagen lista para subir; `e` es el encuadre: centro (de 0 a 1) y aumento.
pub async fn lista(p: PathBuf, w: u32, h: u32, e: (f32, f32, f32)) -> Res<(&'static str, Vec<u8>)> {
    let f = disco::archivo(&p).ok_or_else(mal)?;
    if f.size() > 25e6 {
        return Err(Fallo("Elige una imagen de 25 MB como máximo".into()));
    }
    if archivos::tipo(&p) == "image/gif" && f.size() <= 1048576.0 {
        return Ok(("gif", disco::traer(&p).await.ok_or_else(mal)?));
    }
    let i = mapa(&f).await.ok_or_else(mal)?;
    let (iw, ih) = (i.width() as f32, i.height() as f32);
    let k = (w as f32 / iw).max(h as f32 / ih) * e.2.clamp(1.0, 4.0);
    let (cw, ch) = ((w as f32 / k).min(iw), (h as f32 / k).min(ih));
    let (x, y) = ((e.0 * iw - cw / 2.0).clamp(0.0, iw - cw), (e.1 * ih - ch / 2.0).clamp(0.0, ih - ch));
    let (c, x2) = lienzo(w, h).ok_or_else(mal)?;
    x2.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(&i, x as f64, y as f64, cw as f64, ch as f64, 0.0, 0.0, w as f64, h as f64).map_err(|_| mal())?;
    i.close();
    let d = x2.get_image_data(0.0, 0.0, w as f64, h as f64).map_err(|_| mal())?.data();
    let (e, t) = if d.chunks_exact(4).any(|p| p[3] < 255) { ("png", "image/png") } else { ("jpeg", "image/jpeg") };
    let b = a_blob(&c, t, 0.9).await.ok_or_else(mal)?;
    Ok((e, bytes(&b).await.ok_or_else(mal)?))
}
/// La imagen de fondo, dentro del propio tema.
pub async fn imagen(p: PathBuf) -> Res<String> {
    let f = disco::archivo(&p).ok_or_else(mal)?;
    let i = mapa(&f).await.ok_or_else(mal)?;
    let k = (1920.0 / i.width() as f64).min(1080.0 / i.height() as f64).min(1.0);
    let (w, h) = (i.width() as f64 * k, i.height() as f64 * k);
    let (c, x) = lienzo(w as u32, h as u32).ok_or_else(mal)?;
    x.draw_image_with_image_bitmap_and_dw_and_dh(&i, 0.0, 0.0, w, h).map_err(|_| mal())?;
    c.to_data_url_with_type_and_encoder_options("image/jpeg", &0.85.into()).map_err(|_| mal())
}
pub async fn muestra(t: &str) -> Option<Vec<[u8; 3]>> {
    let (i, (_, x)) = (abrir(t).await?, lienzo(72, 72)?);
    x.draw_image_with_html_image_element_and_dw_and_dh(&i, 0.0, 0.0, 72.0, 72.0).ok()?;
    Some(x.get_image_data(0.0, 0.0, 72.0, 72.0).ok()?.data().chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect())
}
pub fn dato_a_imagen(t: &str, _: u32) -> Option<Foto> {
    (t.starts_with("data:image/") && !t.contains(['"', '\\', '\n', '<'])).then(|| Foto::de_url(t, 1, 1))
}
pub async fn png(w: u32, h: u32, rgba: &[u8]) -> Option<Blob> {
    let (c, x) = lienzo(w, h)?;
    x.put_image_data(&ImageData::new_with_u8_clamped_array_and_sh(Clamped(rgba), w, h).ok()?, 0.0, 0.0).ok()?;
    a_blob(&c, "image/png", 1.0).await
}
