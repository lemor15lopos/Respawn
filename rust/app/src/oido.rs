//! Micrófono, altavoces y notas: en el programa se esperan en otro hilo; el navegador ya los da así.
use voz::notas::Grabadora;
type Aparatos = Vec<(String, String)>;

#[cfg(not(web))]
mod aqui {
    use super::*;
    use nucleo::reloj::aparte;
    pub async fn aparatos() -> (Aparatos, Aparatos) {
        aparte(voz::aparatos).await.unwrap_or_default()
    }
    pub async fn terminar(g: Grabadora) -> Option<Vec<u8>> {
        aparte(|| g.terminar()).await.ok().flatten()
    }
    pub async fn leer(b: Vec<u8>) -> Option<Vec<f32>> {
        aparte(move || voz::notas::leer(&b)).await.ok().flatten()
    }
    pub fn al_encender(f: impl FnOnce() -> bool + Send + 'static, hacer: impl FnOnce(bool) + Send + 'static) {
        std::thread::spawn(move || hacer(f()));
    }
}
#[cfg(web)]
mod aqui {
    use super::*;
    pub async fn aparatos() -> (Aparatos, Aparatos) {
        voz::aparatos().await
    }
    pub async fn terminar(g: Grabadora) -> Option<Vec<u8>> {
        g.terminar().await
    }
    pub async fn leer(b: Vec<u8>) -> Option<Vec<f32>> {
        voz::notas::leer_todo(&b).await
    }
    pub fn al_encender(f: impl std::future::Future<Output = bool> + 'static, hacer: impl FnOnce(bool) + 'static) {
        nucleo::reloj::lanzar(async move { hacer(f.await) });
    }
}
pub use aqui::*;
