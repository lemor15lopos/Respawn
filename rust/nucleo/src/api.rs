use crate::{reloj::{sleep, Duration, SystemTime, UNIX_EPOCH}, traducir, Fallo, Res, url};
use reqwest::{Client, Method, Response};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::Mutex;

#[derive(Clone, Serialize, Deserialize)]
pub struct Sesion {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
    pub user: Usuario,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Usuario {
    pub id: String,
}

pub struct Api {
    http: Client,
    clave: String,
    sesion: Mutex<Option<Sesion>>,
    guardar: Box<dyn Fn(Option<&Sesion>) + Send + Sync>,
}

fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Si ni siquiera llegó a salir, se puede repetir sin miedo a hacerlo dos veces.
fn no_salio(_e: &reqwest::Error) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    return _e.is_connect();
    #[cfg(target_arch = "wasm32")]
    false
}

async fn leer(r: Response) -> Res<Response> {
    if r.status().is_success() {
        return Ok(r);
    }
    let codigo = r.status().as_u16();
    Err(leer_fallo(codigo, &r.json().await.unwrap_or_default()))
}
fn leer_fallo(codigo: u16, v: &Value) -> Fallo {
    let t = ["message", "msg", "error_description", "error"].iter().find_map(|k| v[*k].as_str());
    Fallo(t.map_or_else(|| format!("Error {codigo}"), traducir))
}

impl Api {
    pub fn new(clave: &str, sesion: Option<Sesion>, guardar: impl Fn(Option<&Sesion>) + Send + Sync + 'static) -> Res<Self> {
        let http = Client::builder();
        #[cfg(not(target_arch = "wasm32"))]
        let http = http.user_agent(format!("Respawn/{} ({})", env!("CARGO_PKG_VERSION"), if cfg!(target_os = "android") { "Android" } else { "Windows" })).connect_timeout(Duration::from_secs(10)).read_timeout(Duration::from_secs(30)).pool_max_idle_per_host(2);
        let http = http.build()?;
        Ok(Self { http, clave: clave.into(), sesion: Mutex::new(sesion), guardar: Box::new(guardar) })
    }

    pub fn clave(&self) -> &str {
        &self.clave
    }

    async fn auth(&self, ruta: &str, cuerpo: Value) -> Res<Value> {
        let r = self.http.post(format!("{}/auth/v1/{ruta}", url())).header("apikey", &self.clave).json(&cuerpo).send().await?;
        Ok(leer(r).await?.json().await?)
    }

    fn sesion_de(v: Value) -> Option<Sesion> {
        let mut v = v;
        if v["expires_at"].is_null() {
            v["expires_at"] = json!(ahora() + v["expires_in"].as_u64().unwrap_or(3600));
        }
        serde_json::from_value(v).ok()
    }

    async fn poner(&self, s: Option<Sesion>) {
        (self.guardar)(s.as_ref());
        *self.sesion.lock().await = s;
    }

    pub async fn entrar(&self, email: &str, clave: &str) -> Res<()> {
        let v = self.auth("token?grant_type=password", json!({"email": email, "password": clave})).await?;
        let s = Self::sesion_de(v).ok_or_else(|| Fallo("Respuesta inesperada del servidor".into()))?;
        self.poner(Some(s)).await;
        Ok(())
    }

    /// Vuelve a entrar con la contraseña de ahora: así la sesión es reciente y se sabe que es quien dice.
    pub async fn comprobar_clave(&self, clave: &str) -> Res<()> {
        let t = self.token().await?;
        let r = self.http.get(format!("{}/auth/v1/user", url())).header("apikey", &self.clave).bearer_auth(t).send().await?;
        let yo: Value = leer(r).await?.json().await?;
        let vieja = self.token().await?;
        self.entrar(yo["email"].as_str().unwrap_or(""), clave).await.map_err(|e| if e.0.contains("contraseña") { Fallo("La contraseña de ahora no es correcta".into()) } else { e })?;
        let _ = self.http.post(format!("{}/auth/v1/logout?scope=local", url())).header("apikey", &self.clave).bearer_auth(vieja).send().await;
        Ok(())
    }
    pub async fn cambiar_clave(&self, vieja: &str, nueva: &str) -> Res<()> {
        self.comprobar_clave(vieja).await?;
        let r = self.http.put(format!("{}/auth/v1/user", url())).header("apikey", &self.clave).bearer_auth(self.token().await?).json(&json!({"password": nueva})).send().await?;
        leer(r).await.map(drop)
    }

    /// Devuelve false si falta confirmar el correo.
    pub async fn registrar(&self, email: &str, clave: &str, usuario: &str) -> Res<bool> {
        let v = self.auth("signup", json!({"email": email, "password": clave, "data": {"username": usuario}})).await?;
        let s = Self::sesion_de(v);
        let dentro = s.is_some();
        if dentro {
            self.poner(s).await;
        }
        Ok(dentro)
    }

    pub async fn salir(&self) {
        if let Ok(t) = self.token().await {
            let _ = self.http.post(format!("{}/auth/v1/logout?scope=local", url())).header("apikey", &self.clave).bearer_auth(t).send().await;
        }
        self.poner(None).await;
    }

    pub async fn yo(&self) -> Option<String> {
        self.sesion.lock().await.as_ref().map(|s| s.user.id.clone())
    }

    pub async fn token(&self) -> Res<String> {
        let mut g = self.sesion.lock().await;
        let s = g.as_ref().ok_or_else(|| Fallo("Sesión cerrada".into()))?;
        if s.expires_at > ahora() + 60 {
            return Ok(s.access_token.clone());
        }
        let r = self
            .http
            .post(format!("{}/auth/v1/token?grant_type=refresh_token", url()))
            .header("apikey", &self.clave)
            .json(&json!({"refresh_token": s.refresh_token}))
            .send()
            .await?;
        if matches!(r.status().as_u16(), 400 | 401 | 403) {
            *g = None;
            (self.guardar)(None);
            return Err(Fallo("Tu sesión ha caducado. Vuelve a entrar".into()));
        }
        let n = Self::sesion_de(leer(r).await?.json().await?).ok_or_else(|| Fallo("Respuesta inesperada del servidor".into()))?;
        (self.guardar)(Some(&n));
        let t = n.access_token.clone();
        *g = Some(n);
        Ok(t)
    }

    async fn pedir(&self, m: Method, ruta: &str, q: &[(&str, &str)], cuerpo: Option<Value>) -> Res<Response> {
        let unica = m == Method::POST;
        let mut r = self
            .http
            .request(m, format!("{}/rest/v1/{ruta}", url()))
            .query(q)
            .header("apikey", &self.clave)
            .header("Prefer", "return=representation")
            .bearer_auth(self.token().await?);
        if let Some(c) = cuerpo {
            r = r.json(&c);
        }
        for espera in [200, 800] {
            let Some(otra) = r.try_clone() else { break };
            match otra.send().await {
                Err(e) if !e.is_timeout() && (!unica || no_salio(&e)) => sleep(Duration::from_millis(espera)).await,
                x => return leer(x?).await,
            }
        }
        leer(r.send().await?).await
    }

    pub async fn leer<T: DeserializeOwned>(&self, tabla: &str, q: &[(&str, &str)]) -> Res<Vec<T>> {
        Ok(self.pedir(Method::GET, tabla, q, None).await?.json().await?)
    }
    pub async fn crear<T: DeserializeOwned>(&self, tabla: &str, fila: Value) -> Res<Vec<T>> {
        Ok(self.pedir(Method::POST, tabla, &[], Some(fila)).await?.json().await?)
    }
    /// Sin filtro no hace nada: evita cambiar o borrar una tabla entera.
    pub async fn cambiar<T: DeserializeOwned>(&self, tabla: &str, q: &[(&str, &str)], cambios: Value) -> Res<Vec<T>> {
        if q.is_empty() {
            return Err(Fallo("Falta el filtro".into()));
        }
        Ok(self.pedir(Method::PATCH, tabla, q, Some(cambios)).await?.json().await?)
    }
    pub async fn borrar(&self, tabla: &str, q: &[(&str, &str)]) -> Res<()> {
        if q.is_empty() {
            return Err(Fallo("Falta el filtro".into()));
        }
        self.pedir(Method::DELETE, tabla, q, None).await.map(drop)
    }
    pub async fn rpc(&self, funcion: &str, datos: Value) -> Res<Value> {
        let t = self.pedir(Method::POST, &format!("rpc/{funcion}"), &[], Some(datos)).await?.text().await?;
        Ok(serde_json::from_str(&t).unwrap_or(Value::Null))
    }

    pub async fn funcion(&self, nombre: &str, datos: Value) -> Res<Value> {
        let r = self.http.post(format!("{}/functions/v1/{nombre}", url())).header("apikey", &self.clave).json(&datos).bearer_auth(self.token().await?).send().await?;
        Ok(serde_json::from_slice(&recibir(r, 3 << 20).await?).unwrap_or(Value::Null))
    }

    pub async fn subir(&self, cubo: &str, ruta: &str, tipo: &str, datos: Vec<u8>) -> Res<()> {
        let r = self
            .http
            .post(format!("{}/storage/v1/object/{cubo}/{ruta}", url()))
            .header("apikey", &self.clave)
            .header("Content-Type", tipo)
            .header("Cache-Control", "max-age=31536000")
            .bearer_auth(self.token().await?)
            .body(datos)
            .send()
            .await?;
        leer(r).await.map(drop)
    }
    pub async fn quitar_archivos(&self, cubo: &str, rutas: &[&str]) -> Res<()> {
        let r = self
            .http
            .delete(format!("{}/storage/v1/object/{cubo}", url()))
            .header("apikey", &self.clave)
            .bearer_auth(self.token().await?)
            .json(&json!({"prefixes": rutas}))
            .send()
            .await?;
        leer(r).await.map(drop)
    }
    pub async fn publico(&self, cubo: &str, ruta: &str, tope: usize) -> Res<Vec<u8>> {
        recibir(self.http.get(format!("{}/storage/v1/object/public/{cubo}/{ruta}", url())).send().await?, tope).await
    }
    pub async fn bajar(&self, cubo: &str, ruta: &str, tope: usize) -> Res<Vec<u8>> {
        let r = self
            .http
            .get(format!("{}/storage/v1/object/authenticated/{cubo}/{ruta}", url()))
            .header("apikey", &self.clave)
            .bearer_auth(self.token().await?)
            .send()
            .await?;
        recibir(r, tope).await
    }
}
#[cfg(not(target_arch = "wasm32"))]
async fn recibir(r: Response, tope: usize) -> Res<Vec<u8>> {
    let mut r = leer(r).await?;
    let mut b = Vec::new();
    while let Some(t) = r.chunk().await? {
        if b.len() + t.len() > tope {
            return Err(Fallo("El archivo es demasiado grande".into()));
        }
        b.extend_from_slice(&t);
    }
    Ok(b)
}
#[cfg(target_arch = "wasm32")]
async fn recibir(r: Response, tope: usize) -> Res<Vec<u8>> {
    let r = leer(r).await?;
    if r.content_length().is_some_and(|n| n > tope as u64) {
        return Err(Fallo("El archivo es demasiado grande".into()));
    }
    Ok(r.bytes().await?.to_vec())
}

/// Los archivos grandes no pasan por la memoria del programa: se quedan en el navegador.
#[cfg(target_arch = "wasm32")]
mod navegador {
    use super::{leer_fallo, Api, Res};
    use crate::{url, Fallo};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Blob, File, Headers, RequestInit, Response};

    fn mal(_: JsValue) -> Fallo {
        Fallo("No hay conexión con el servidor".into())
    }
    async fn pedir(metodo: &str, dir: &str, cabeceras: &[(&str, &str)], cuerpo: Option<&JsValue>) -> Res<Response> {
        let (i, h) = (RequestInit::new(), Headers::new().map_err(mal)?);
        for (k, v) in cabeceras {
            h.set(k, v).map_err(mal)?;
        }
        i.set_method(metodo);
        i.set_headers(&h);
        if let Some(c) = cuerpo {
            i.set_body(c);
        }
        let v = web_sys::window().ok_or_else(|| mal(JsValue::NULL))?;
        let r: Response = JsFuture::from(v.fetch_with_str_and_init(dir, &i)).await.map_err(mal)?.unchecked_into();
        if r.ok() {
            return Ok(r);
        }
        let t = match r.text() {
            Ok(t) => JsFuture::from(t).await.ok().and_then(|t| t.as_string()).unwrap_or_default(),
            Err(_) => String::new(),
        };
        Err(leer_fallo(r.status(), &serde_json::from_str(&t).unwrap_or_default()))
    }
    impl Api {
        pub async fn bajar_blob(&self, cubo: &str, ruta: &str, tope: usize) -> Res<Blob> {
            let (t, dir) = (format!("Bearer {}", self.token().await?), format!("{}/storage/v1/object/authenticated/{cubo}/{ruta}", url()));
            let r = pedir("GET", &dir, &[("apikey", self.clave()), ("Authorization", &t)], None).await?;
            let b: Blob = JsFuture::from(r.blob().map_err(mal)?).await.map_err(mal)?.unchecked_into();
            if b.size() > tope as f64 { Err(Fallo("El archivo es demasiado grande".into())) } else { Ok(b) }
        }
        pub async fn subir_archivo(&self, cubo: &str, ruta: &str, tipo: &str, f: &File) -> Res<()> {
            let (t, dir) = (format!("Bearer {}", self.token().await?), format!("{}/storage/v1/object/{cubo}/{ruta}", url()));
            pedir("POST", &dir, &[("apikey", self.clave()), ("Authorization", &t), ("Content-Type", tipo), ("Cache-Control", "max-age=31536000")], Some(f)).await.map(drop)
        }
    }
}
