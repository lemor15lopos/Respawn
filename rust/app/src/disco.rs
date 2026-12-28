//! Los archivos: los del disco en el programa; en la web, lo que guarda el navegador y lo que elige cada persona.
#[cfg(not(target_arch = "wasm32"))]
mod aqui {
    use std::path::Path;
    pub fn leer(p: impl AsRef<Path>) -> Option<Vec<u8>> {
        std::fs::read(p).ok()
    }
    pub async fn traer(p: impl AsRef<Path>) -> Option<Vec<u8>> {
        tokio::fs::read(p).await.ok()
    }
    pub fn escribir(p: impl AsRef<Path>, b: &[u8]) -> bool {
        std::fs::write(p, b).is_ok()
    }
    pub fn borrar(p: impl AsRef<Path>) {
        let _ = std::fs::remove_file(p);
    }
    pub fn pesa(p: impl AsRef<Path>) -> Option<u64> {
        std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| m.len())
    }
}
#[cfg(target_arch = "wasm32")]
mod aqui {
    use std::{cell::RefCell, collections::HashMap, path::{Path, PathBuf}};
    use web_sys::{File, Storage};

    thread_local!(static ELEGIDOS: RefCell<(u32, HashMap<PathBuf, File>)> = RefCell::default());
    fn almacen() -> Option<Storage> {
        web_sys::window()?.local_storage().ok()?
    }
    fn clave(p: &Path) -> String {
        p.to_string_lossy().into()
    }
    pub fn dato(k: &str) -> Option<String> {
        almacen()?.get_item(k).ok()?
    }
    pub fn olvidar(k: &str) {
        if let Some(a) = almacen() {
            let _ = a.remove_item(k);
        }
    }
    pub fn leer(p: impl AsRef<Path>) -> Option<Vec<u8>> {
        dato(&clave(p.as_ref())).map(String::into_bytes)
    }
    pub fn escribir(p: impl AsRef<Path>, b: &[u8]) -> bool {
        match (almacen(), std::str::from_utf8(b)) {
            (Some(a), Ok(t)) => a.set_item(&clave(p.as_ref()), t).is_ok(),
            _ => false,
        }
    }
    pub fn borrar(p: impl AsRef<Path>) {
        olvidar(&clave(p.as_ref()));
        ELEGIDOS.with_borrow_mut(|e| e.1.remove(p.as_ref()));
    }
    pub fn poner(f: File) -> PathBuf {
        ELEGIDOS.with_borrow_mut(|(n, m)| {
            *n += 1;
            let p = PathBuf::from(format!("elegido/{n}/{}", f.name().replace(['/', '\\'], "_")));
            m.insert(p.clone(), f);
            p
        })
    }
    pub fn archivo(p: impl AsRef<Path>) -> Option<File> {
        ELEGIDOS.with_borrow(|e| e.1.get(p.as_ref()).cloned())
    }
    pub async fn traer(p: impl AsRef<Path>) -> Option<Vec<u8>> {
        let b = wasm_bindgen_futures::JsFuture::from(archivo(p)?.array_buffer()).await.ok()?;
        Some(js_sys::Uint8Array::new(&b).to_vec())
    }
    pub fn pesa(p: impl AsRef<Path>) -> Option<u64> {
        archivo(p).map(|f| f.size() as u64)
    }
}
pub use aqui::*;
