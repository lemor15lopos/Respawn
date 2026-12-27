//! Versiones nuevas publicadas en GitHub: buscarlas y bajarlas comprobando su huella.
use crate::{Fallo, Res};
use sha2::{Digest, Sha256};
use std::{io::Write, path::Path, time::Duration};

const TOPE: u64 = 150 << 20;
const DE_AQUI: &str = "https://github.com/lemor15lopos/Respawn/releases/download/";

#[derive(Clone, Debug)]
pub struct Nueva {
    pub version: String,
    pub url: String,
    pub huella: String,
    pub tam: u64,
}

fn consulta() -> Option<String> {
    if cfg!(feature = "prueba") {
        return std::env::var("RESPAWN_VERSIONES").ok();
    }
    Some("https://api.github.com/repos/lemor15lopos/Respawn/releases/latest".into())
}
fn cliente() -> Res<reqwest::Client> {
    Ok(reqwest::Client::builder().user_agent("Respawn").https_only(!cfg!(feature = "prueba")).connect_timeout(Duration::from_secs(10)).read_timeout(Duration::from_secs(30)).build()?)
}
fn numeros(v: &str) -> Option<[u32; 3]> {
    let mut n = v.trim_start_matches('v').split('.').map(|x| x.parse().ok());
    let r = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(r)
}
fn elegir(j: &serde_json::Value, actual: &str, archivo: &str) -> Option<Nueva> {
    let v = j["tag_name"].as_str()?;
    if numeros(v)? <= numeros(actual)? {
        return None;
    }
    let a = j["assets"].as_array()?.iter().find(|a| a["name"] == archivo)?;
    let url = a["browser_download_url"].as_str()?;
    let huella = a["digest"].as_str()?.strip_prefix("sha256:")?;
    let tam = a["size"].as_u64()?;
    let bien = (url.starts_with(DE_AQUI) || cfg!(feature = "prueba")) && huella.len() == 64 && tam <= TOPE;
    bien.then(|| Nueva { version: v.trim_start_matches('v').into(), url: url.into(), huella: huella.to_lowercase(), tam })
}

pub async fn buscar(actual: &str, archivo: &str) -> Res<Option<Nueva>> {
    let Some(u) = consulta() else { return Ok(None) };
    let r = cliente()?.get(u).send().await?.error_for_status()?;
    Ok(elegir(&r.json().await?, actual, archivo))
}

fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
pub async fn bajar(n: &Nueva, destino: &Path, mut progreso: impl FnMut(f32)) -> Res<()> {
    let disco = |_| Fallo("No se pudo guardar la actualización. ¿Queda sitio en el disco?".into());
    if std::fs::read(destino).is_ok_and(|b| hex(Sha256::new_with_prefix(b)) == n.huella) {
        return Ok(());
    }
    let mut r = cliente()?.get(&n.url).send().await?.error_for_status()?;
    let mut f = std::fs::File::create(destino).map_err(disco)?;
    let (mut h, mut van) = (Sha256::new(), 0u64);
    while let Some(c) = r.chunk().await? {
        van += c.len() as u64;
        if van > n.tam {
            break;
        }
        h.update(&c);
        f.write_all(&c).map_err(disco)?;
        progreso(van as f32 / n.tam.max(1) as f32);
    }
    f.sync_all().map_err(disco)?;
    drop(f);
    if van != n.tam || hex(h) != n.huella {
        let _ = std::fs::remove_file(destino);
        return Err(Fallo("La descarga llegó dañada y no se ha instalado. Prueba otra vez".into()));
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn versiones() {
        assert!(numeros("v4.10.0") > numeros("4.9.9"));
        assert_eq!(numeros("4.2"), None);
        let j = |v: &str, u: &str| serde_json::json!({"tag_name": v, "assets": [{"name": "a.exe", "browser_download_url": u, "digest": format!("sha256:{}", "a".repeat(64)), "size": 5}]});
        let buena = format!("{DE_AQUI}v4.3.0/a.exe");
        assert!(elegir(&j("v4.3.0", &buena), "4.2.0", "a.exe").is_some());
        assert!(elegir(&j("v4.2.0", &buena), "4.2.0", "a.exe").is_none());
        assert!(elegir(&j("v4.1.0", &buena), "4.2.0", "a.exe").is_none());
        assert!(elegir(&j("v4.3.0", &buena), "4.2.0", "b.exe").is_none());
        assert!(cfg!(feature = "prueba") || elegir(&j("v4.3.0", "https://otro.sitio/a.exe"), "4.2.0", "a.exe").is_none());
    }
}
