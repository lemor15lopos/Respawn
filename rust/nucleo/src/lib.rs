pub mod api;
mod enchufe;
pub mod reloj;
#[cfg(not(target_arch = "wasm32"))]
pub mod version;
pub mod vivo;

const REAL: &str = "https://tzvqmxccesebwvxcjvbd.supabase.co";

pub fn url() -> &'static str {
    #[cfg(all(feature = "prueba", target_arch = "wasm32"))]
    {
        static U: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        return U.get_or_init(|| js_sys::Reflect::get(&js_sys::global(), &"RESPAWN_URL".into()).ok().and_then(|u| u.as_string()).expect("falta RESPAWN_URL"));
    }
    #[cfg(all(feature = "prueba", not(target_arch = "wasm32")))]
    {
        static U: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        return U.get_or_init(|| std::env::var("RESPAWN_URL").expect("falta RESPAWN_URL"));
    }
    #[allow(unreachable_code)]
    REAL
}

#[derive(Debug, Clone)]
pub struct Fallo(pub String);

impl std::fmt::Display for Fallo {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Fallo {}
impl From<reqwest::Error> for Fallo {
    fn from(e: reqwest::Error) -> Self {
        Fallo(if e.is_decode() { "Respuesta inesperada del servidor" } else { "No hay conexión con el servidor" }.into())
    }
}
pub type Res<T> = Result<T, Fallo>;

pub fn traducir(t: &str) -> String {
    let m = t.to_lowercase();
    for (claves, texto) in [
        (&["invalid login credentials"][..], "Correo o contraseña incorrectos"),
        (&["already registered"], "Ese correo ya tiene cuenta"),
        (&["email not confirmed"], "Confirma primero tu correo"),
        (&["rate limit", "too many"], "Demasiados intentos. Espera un poco"),
        (&["row-level security", "permission denied"], "No tienes permiso para hacer eso"),
        (&["database error saving new user"], "Ese nombre de usuario ya está cogido"),
        (&["password should be"], "La contraseña es demasiado corta o débil"),
        (&["exceeded the maximum allowed size"], "El archivo es demasiado grande"),
    ] {
        if claves.iter().any(|c| m.contains(c)) {
            return texto.into();
        }
    }
    t.into()
}

/// Acepta un enlace de invitación o el código suelto.
pub fn codigo_invitacion(t: &str) -> Option<String> {
    let t = t.trim();
    let c = match t.split_once("invitacion=") {
        Some((_, c)) => c.split(['&', '#']).next()?,
        None => t.strip_prefix("respawn://").unwrap_or(t).trim_matches('/'),
    };
    ((8..=20).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| c.into())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn invitaciones() {
        for t in ["abc123def456", " respawn://abc123def456/ ", "https://x.io/Respawn/?invitacion=abc123def456&a=1", "https://x.io/#invitacion=abc123def456"] {
            assert_eq!(codigo_invitacion(t).as_deref(), Some("abc123def456"), "{t}");
        }
        for t in ["", "corto", "https://malo.com/abc123def456", "abc123' or 1=1"] {
            assert_eq!(codigo_invitacion(t), None, "{t}");
        }
    }
}
