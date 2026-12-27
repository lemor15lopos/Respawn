#[cfg(not(target_os = "android"))]
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    time::Duration,
};

#[cfg(not(target_os = "android"))]
fn puerto() -> u16 {
    if cfg!(feature = "prueba") { std::env::var("RESPAWN_PUERTO").ok().and_then(|p| p.parse().ok()).unwrap_or(47654) } else { 47653 }
}

#[cfg(target_os = "android")]
pub use crate::android::carpeta;
#[cfg(not(target_os = "android"))]
pub fn carpeta() -> PathBuf {
    let c = std::env::var_os("RESPAWN_DATOS")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Respawn-Rust")))
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&c);
    c
}

#[cfg(not(target_os = "android"))]
/// Si ya hay un Respawn abierto le pasa el mensaje y devuelve None.
pub fn unico(mensaje: &str) -> Option<Option<TcpListener>> {
    if let Ok(l) = TcpListener::bind((Ipv4Addr::LOCALHOST, puerto())) {
        return Some(Some(l));
    }
    let dir = (Ipv4Addr::LOCALHOST, puerto()).into();
    let hecho = TcpStream::connect_timeout(&dir, Duration::from_secs(1)).and_then(|mut s| {
        s.set_read_timeout(Some(Duration::from_secs(1)))?;
        s.write_all(format!("respawn {mensaje}\n").as_bytes())?;
        let mut r = [0; 2];
        s.read_exact(&mut r)?;
        Ok(&r == b"ok")
    });
    if hecho.unwrap_or(false) { None } else { Some(None) }
}

#[cfg(not(target_os = "android"))]
pub fn escuchar(l: TcpListener, hacer: impl Fn(String) + Send + 'static) {
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut s = s;
            let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
            let mut b = [0; 300];
            let n = s.read(&mut b).unwrap_or(0);
            if let Some(m) = std::str::from_utf8(&b[..n]).ok().and_then(|t| t.strip_prefix("respawn ")) {
                let _ = s.write_all(b"ok");
                hacer(m.trim().into());
            }
        }
    });
}

#[cfg(windows)]
mod so {
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB},
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    const APP: &str = "app.respawn.chat";
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    fn dpapi(b: &[u8], cifrar: bool) -> Option<Vec<u8>> {
        let e = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
        let mut s = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let n = std::ptr::null();
        // SAFETY: `e` apunta a `b`, que vive toda la llamada; `s` lo reserva Windows y se libera aquí.
        unsafe {
            let bien = if cifrar {
                CryptProtectData(&e, n, n.cast(), n.cast(), n.cast(), 1, &mut s)
            } else {
                CryptUnprotectData(&e, std::ptr::null_mut(), n.cast(), n.cast(), n.cast(), 1, &mut s)
            };
            if bien == 0 || s.pbData.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(s.pbData, s.cbData as usize).to_vec();
            LocalFree(s.pbData.cast());
            Some(v)
        }
    }
    pub fn cifrar(b: &[u8]) -> Option<Vec<u8>> {
        dpapi(b, true)
    }
    pub fn descifrar(b: &[u8]) -> Option<Vec<u8>> {
        dpapi(b, false)
    }

    pub fn registrar() {
        let Ok(exe) = std::env::current_exe() else { return };
        let u = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok((k, _)) = u.create_subkey(format!(r"Software\Classes\AppUserModelId\{APP}")) {
            let _ = k.set_value("DisplayName", &"Respawn");
        }
        if let Ok((k, _)) = u.create_subkey(r"Software\Classes\respawn") {
            let _ = k.set_value("", &"URL:Respawn");
            let _ = k.set_value("URL Protocol", &"");
        }
        if let Ok((k, _)) = u.create_subkey(r"Software\Classes\respawn\shell\open\command") {
            let _ = k.set_value("", &format!("\"{}\" \"%1\"", exe.display()));
        }
    }
    pub fn arranca_solo() -> bool {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN).is_ok_and(|k| k.get_value::<String, _>("Respawn").is_ok())
    }
    pub fn arrancar_solo(si: bool) {
        let (Ok((k, _)), Ok(exe)) = (RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN), std::env::current_exe()) else { return };
        let _ = if si { k.set_value("Respawn", &format!("\"{}\" --oculto", exe.display())) } else { k.delete_value("Respawn") };
    }
    pub fn activa() -> bool {
        let mut p = 0;
        // SAFETY: llamadas sin requisitos previos; `p` es una variable local válida.
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut p) };
        p == std::process::id()
    }
    pub fn notificar(titulo: &str, texto: &str, _: &str, llama: bool, al_pulsar: impl Fn(&str) + Send + 'static) {
        if cfg!(feature = "prueba") {
            let _ = std::fs::write(super::carpeta().join("aviso.txt"), format!("{titulo}\n{texto}"));
            return;
        }
        use tauri_winrt_notification::{Duration, Sound, Toast};
        let mut t = Toast::new(APP).title(titulo).text1(texto);
        t = if llama { t.sound(None).duration(Duration::Long).add_button("Contestar", "contestar").add_button("Rechazar", "rechazar") } else { t.sound(Some(Sound::Default)) };
        let _ = t
            .on_activated(move |a| {
                al_pulsar(a.as_deref().unwrap_or(""));
                Ok(())
            })
            .show();
    }
}
#[cfg(not(any(windows, target_os = "android")))]
mod so {
    pub fn cifrar(b: &[u8]) -> Option<Vec<u8>> {
        Some(b.to_vec())
    }
    pub fn descifrar(b: &[u8]) -> Option<Vec<u8>> {
        Some(b.to_vec())
    }
    pub fn registrar() {}
    pub fn arranca_solo() -> bool {
        false
    }
    pub fn arrancar_solo(_: bool) {}
    pub fn activa() -> bool {
        true
    }
    pub fn notificar(_: &str, _: &str, _: &str, _: bool, _: impl Fn(&str) + Send + 'static) {}
}
#[cfg(not(target_os = "android"))]
mod comun {
    use std::path::PathBuf;

    pub const AL_ARRANCAR: &str = "Abrir con Windows, en segundo plano, para que lleguen los avisos";
    pub const COMO_CERRAR: &str = "Al cerrar la ventana, Respawn sigue junto al reloj y te avisa de los mensajes. Para cerrarlo del todo: clic derecho en su icono > Salir.";
    pub fn elegir(titulo: &str, tipos: &[&str], varios: bool) -> Vec<PathBuf> {
        let mut d = rfd::FileDialog::new().set_title(titulo);
        if !tipos.is_empty() {
            d = d.add_filter(titulo, tipos);
        }
        if varios { d.pick_files().unwrap_or_default() } else { d.pick_file().into_iter().collect() }
    }
    pub fn quitar_aviso(_: &str, _: bool) {}
    pub fn dentro(_: bool) {}
    pub fn en_llamada(_: bool) {}
    pub fn micro() -> bool {
        true
    }
}
#[cfg(not(target_os = "android"))]
pub use comun::*;
#[cfg(target_os = "android")]
mod so {
    use crate::android::pedir;
    use std::path::{Path, PathBuf};

    pub const AL_ARRANCAR: &str = "Recibir avisos con la aplicación cerrada";
    pub const COMO_CERRAR: &str = "Con esta opción, Respawn sigue conectado aunque lo cierres y verás un aviso fijo en la barra. Si no te llegan los mensajes, quita Respawn del ahorro de batería.";
    fn uno(si: bool) -> &'static str {
        if si { "1" } else { "" }
    }
    pub fn cifrar(b: &[u8]) -> Option<Vec<u8>> {
        Some(b.to_vec())
    }
    pub fn descifrar(b: &[u8]) -> Option<Vec<u8>> {
        Some(b.to_vec())
    }
    pub fn arranca_solo() -> bool {
        pedir("fondo", "", "", "") == "1"
    }
    pub fn arrancar_solo(si: bool) {
        if si != arranca_solo() {
            pedir("poner-fondo", uno(si), "", "");
        }
    }
    pub fn activa() -> bool {
        crate::android::visible()
    }
    pub fn notificar(titulo: &str, texto: &str, canal: &str, llama: bool, _: impl Fn(&str) + Send + 'static) {
        pedir(if llama { "llama" } else { "avisar" }, titulo, texto, canal);
    }
    pub fn quitar_aviso(canal: &str, llama: bool) {
        pedir("quitar", canal, if llama { "llama" } else { "" }, "");
    }
    pub fn dentro(si: bool) {
        pedir("dentro", uno(si), "", "");
    }
    pub fn en_llamada(si: bool) {
        pedir("llamada", uno(si), "", "");
    }
    pub fn micro() -> bool {
        pedir("micro", "", "", "") == "1"
    }
    pub fn elegir(_: &str, tipos: &[&str], varios: bool) -> Vec<PathBuf> {
        crate::android::elegir(tipos.contains(&"png"), varios)
    }
    pub fn guardar_descarga(p: &Path, nombre: &str, tipo: &str) -> bool {
        pedir("guardar", &p.to_string_lossy(), nombre, tipo) == "1"
    }
}
pub use so::*;
