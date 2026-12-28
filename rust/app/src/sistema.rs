#[cfg(not(web))]
use std::path::PathBuf;
#[cfg(not(any(web, target_os = "android")))]
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    time::Duration,
};

#[cfg(not(any(web, target_os = "android")))]
fn puerto() -> u16 {
    if cfg!(feature = "prueba") { std::env::var("RESPAWN_PUERTO").ok().and_then(|p| p.parse().ok()).unwrap_or(47654) } else { 47653 }
}

#[cfg(target_os = "android")]
pub use crate::android::carpeta;
#[cfg(not(any(web, target_os = "android")))]
pub fn carpeta() -> PathBuf {
    let c = std::env::var_os("RESPAWN_DATOS")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Respawn-Rust")))
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&c);
    c
}

#[cfg(not(any(web, target_os = "android")))]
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

#[cfg(not(any(web, target_os = "android")))]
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

/// Imagen sin comprimir del portapapeles: 24 o 32 bits.
#[cfg(any(windows, test))]
fn de_dib(b: &[u8]) -> Option<image::DynamicImage> {
    let n = |i: usize| b.get(i..i + 4).map(|x| i32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let (cab, w, h, bits, tipo) = (n(0)? as usize, n(4)?, n(8)?, n(12)? >> 16, n(16)?);
    if !(1..=10_000).contains(&w) || !(1..=10_000).contains(&h.unsigned_abs()) || !(bits == 32 || bits == 24) || !(tipo == 0 || tipo == 3) || cab < 40 {
        return None;
    }
    let (w, alto, k) = (w as usize, h.unsigned_abs() as usize, bits as usize / 8);
    let paso = (w * k).div_ceil(4) * 4;
    let d = b.get(cab + if tipo == 3 && cab == 40 { 12 } else { 0 }..)?;
    let mut s = Vec::with_capacity(w * alto * 4);
    for y in 0..alto {
        let f = if h > 0 { alto - 1 - y } else { y } * paso;
        s.extend(d.get(f..f + w * k)?.chunks_exact(k).flat_map(|p| [p[2], p[1], p[0], 255]));
    }
    image::RgbaImage::from_raw(w as u32, alto as u32, s).map(Into::into)
}
#[cfg(test)]
mod pruebas {
    #[test]
    fn dib() {
        let mut b: Vec<u8> = [40i32, 1, 2, 24 << 16 | 1, 0, 0, 0, 0, 0, 0].iter().flat_map(|x| x.to_le_bytes()).collect();
        b.extend([1, 2, 3, 0, 4, 5, 6, 0]);
        assert_eq!(super::de_dib(&b).unwrap().into_rgba8().into_raw(), [6, 5, 4, 255, 3, 2, 1, 255]);
        assert!(super::de_dib(&b[..46]).is_none() && super::de_dib(&[]).is_none());
    }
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
    /// El instalador espera a que esta copia se cierre y luego abre la nueva.
    pub fn instalar(p: &std::path::Path) -> Result<(), String> {
        if cfg!(feature = "prueba") {
            return std::fs::write(super::carpeta().join("instalar.txt"), p.to_string_lossy().as_bytes()).map_err(|e| e.to_string());
        }
        std::process::Command::new(p).args(["/S", "/ABRIR"]).spawn().map_err(|_| "No se pudo abrir el instalador")?;
        let _ = slint::quit_event_loop();
        Ok(())
    }
    pub fn abrir_web(u: &str) {
        let ancho = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (a, u, n) = (ancho("open"), ancho(u), std::ptr::null());
        // SAFETY: las cadenas acaban en cero y viven toda la llamada.
        unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), a.as_ptr(), u.as_ptr(), n, n, 1) };
    }
    /// Los archivos o la imagen que haya en el portapapeles.
    pub fn pegado() -> Vec<std::path::PathBuf> {
        if cfg!(feature = "prueba") {
            return vec![];
        }
        use windows_sys::Win32::{
            System::{DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW}, Memory::{GlobalLock, GlobalSize, GlobalUnlock}},
            UI::Shell::DragQueryFileW,
        };
        let nombre: Vec<u16> = "PNG".encode_utf16().chain([0]).collect();
        // SAFETY: el portapapeles se abre y se cierra aquí; de cada bloque solo se leen los bytes que Windows dice que tiene.
        let (archivos, png, dib) = unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return vec![];
            }
            let bytes = |f: u32| {
                let h = GetClipboardData(f);
                let p = if h.is_null() { std::ptr::null_mut() } else { GlobalLock(h) };
                (!p.is_null()).then(|| {
                    let v = std::slice::from_raw_parts(p as *const u8, GlobalSize(h).min(200 << 20)).to_vec();
                    GlobalUnlock(h);
                    v
                })
            };
            let h = GetClipboardData(15);
            let n = if h.is_null() { 0 } else { DragQueryFileW(h, u32::MAX, std::ptr::null_mut(), 0) };
            let l: Vec<std::path::PathBuf> = (0..n.min(10)).map(|i| {
                let mut b = [0u16; 1024];
                let n = DragQueryFileW(h, i, b.as_mut_ptr(), 1024) as usize;
                String::from_utf16_lossy(&b[..n]).into()
            }).collect();
            let png = l.is_empty().then(|| bytes(RegisterClipboardFormatW(nombre.as_ptr()))).flatten();
            let dib = (l.is_empty() && png.is_none()).then(|| bytes(8)).flatten();
            CloseClipboard();
            (l, png, dib)
        };
        if !archivos.is_empty() {
            return archivos;
        }
        let i = png.and_then(|b| image::load_from_memory_with_format(&b, image::ImageFormat::Png).ok()).or_else(|| dib.and_then(|b| super::de_dib(&b)));
        i.map(|i| i.into_rgba8()).and_then(|i| crate::archivos::guardar_png("imagen", i.width(), i.height(), i.into_raw())).into_iter().collect()
    }
    pub fn activa() -> bool {
        if cfg!(feature = "prueba") && std::env::var_os("RESPAWN_ATENTO").is_some() {
            return true;
        }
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
#[cfg(not(any(windows, web, target_os = "android")))]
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
    pub fn instalar(_: &std::path::Path) -> Result<(), String> {
        Err("Aquí hay que instalarla a mano".into())
    }
    pub fn abrir_web(_: &str) {}
    pub fn arrancar_solo(_: bool) {}
    pub fn pegado() -> Vec<std::path::PathBuf> {
        vec![]
    }
    pub fn activa() -> bool {
        true
    }
    pub fn notificar(_: &str, _: &str, _: &str, _: bool, _: impl Fn(&str) + Send + 'static) {}
}
#[cfg(not(any(web, target_os = "android")))]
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
    /// Lee un texto en voz alta; vacío, se calla.
    pub fn decir(t: &str) {
        if cfg!(feature = "prueba") {
            let _ = std::fs::write(super::carpeta().join("dicho.txt"), t);
            return;
        }
        voz::lectura::decir(t);
    }
    pub fn dentro(_: bool) {}
    pub fn en_llamada(_: bool) {}
    pub fn micro() -> bool {
        true
    }
}
#[cfg(not(any(web, target_os = "android")))]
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
    pub fn instalar(p: &Path) -> Result<(), String> {
        match pedir("instalar", &p.to_string_lossy(), "", "").as_str() {
            "1" => Ok(()),
            "permiso" => Err("Permite a Respawn instalar aplicaciones, vuelve aquí y pulsa Actualizar otra vez".into()),
            _ => Err("No se pudo instalar la actualización".into()),
        }
    }
    pub fn abrir_web(u: &str) {
        pedir("web", u, "", "");
    }
    pub fn activa() -> bool {
        crate::android::visible()
    }
    pub fn pegado() -> Vec<PathBuf> {
        vec![]
    }
    pub fn decir(t: &str) {
        pedir("decir", t, "", "");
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
#[cfg(web)]
pub use crate::web::sistema::*;
#[cfg(not(web))]
pub use so::*;

#[cfg(not(web))]
pub async fn pedir_archivos(titulo: &'static str, tipos: &'static [&'static str], varios: bool) -> Vec<PathBuf> {
    nucleo::reloj::aparte(move || elegir(titulo, tipos, varios)).await.unwrap_or_default()
}
#[cfg(not(web))]
pub fn recordado(p: &std::path::Path) -> Option<Vec<u8>> {
    crate::disco::leer(p)
}
