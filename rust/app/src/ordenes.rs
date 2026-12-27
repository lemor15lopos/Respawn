//! Sugerencias mientras se escribe: @personas, :emojis y /comandos.
use crate::{emojis::{llano, todos}, Fila, Hecho};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Orden {
    pub n: String,
    pub d: String,
    pub b: String,
    pub o: Option<Vec<Opcion>>,
}
#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Opcion {
    pub n: String,
    pub d: String,
    pub t: String,
    pub r: Value,
    pub v: Option<Vec<String>>,
}
impl Opcion {
    fn obligada(&self) -> bool {
        !matches!(self.r, Value::Null | Value::Bool(false))
    }
}

/// Lo que se está escribiendo tras `marca` justo antes del cursor.
fn a_medias(t: &str, marca: char) -> Option<(usize, &str)> {
    let i = t.rfind(marca)?;
    let q = &t[i + marca.len_utf8()..];
    (q.chars().all(|c| c.is_alphanumeric() || c == '_') && t[..i].chars().next_back().is_none_or(char::is_whitespace)).then_some((i, q))
}
/// `id` lleva cuántos bytes sustituye y por qué texto; `viva`, que Intro envía en vez de completar.
fn opcion(borra: usize, pone: String, texto: String, detalle: &str, extra: &str, envia: bool) -> Fila {
    Fila { tipo: "orden".into(), id: format!("{borra}|{pone}").into(), texto: texto.into(), detalle: detalle.into(), extra: extra.into(), viva: envia, ..Default::default() }
}
fn puesta(t: &str, n: &str) -> Option<usize> {
    let (t, n) = (llano(t), llano(n));
    t.match_indices(&format!(" {n}")).filter(|(i, m)| t[i + m.len()..].trim_start().starts_with(':')).last().map(|x| x.0)
}
fn de_orden(t: &str, antes: &str, l: &[Orden]) -> Vec<Fila> {
    let q = &t[1..];
    let Some((n, _)) = q.split_once(char::is_whitespace) else {
        let q = llano(q);
        return l.iter().filter(|x| x.n.starts_with(&q)).take(8).map(|x| {
            let o = x.o.as_deref().unwrap_or_default();
            opcion(antes.len(), format!("/{}{}", x.n, if o.is_empty() { "" } else { " " }), format!("/{}", x.n), &x.d, &x.b, q == x.n && !o.iter().any(Opcion::obligada))
        }).collect();
    };
    let Some(o) = l.iter().find(|x| x.n == n.to_lowercase()).and_then(|x| x.o.as_ref()) else { return vec![] };
    let ultima = &antes[antes.rfind(char::is_whitespace).map_or(0, |i| i + 1)..];
    let palabra = llano(ultima.rsplit(':').next().unwrap_or(""));
    let abierta = o.iter().filter_map(|x| Some((puesta(antes, &x.n)?, x))).max_by_key(|x| x.0).map(|x| x.1).or(if o.len() == 1 { o.first() } else { None });
    if let Some((x, v)) = abierta.filter(|x| x.t == "opcion").and_then(|x| Some((x, x.v.as_ref()?))).filter(|x| !x.1.iter().any(|v| llano(v) == palabra)) {
        let largo = ultima.rsplit(':').next().unwrap_or("").len();
        return v.iter().filter(|v| llano(v).starts_with(&palabra)).take(8).map(|v| opcion(largo, format!("{v} "), v.clone(), &x.d, "", true)).collect();
    }
    o.iter().filter(|x| puesta(t, &x.n).is_none() && x.n.starts_with(&llano(ultima))).take(8).map(|x| opcion(ultima.len(), format!("{}: ", x.n), x.n.clone(), &x.d, if x.obligada() { "obligatorio" } else { "opcional" }, true)).collect()
}
pub fn sugerir(t: &str, n: i32, gente: impl Iterator<Item = Fila>, l: &[Orden]) -> Vec<Fila> {
    let Some(antes) = t.get(..n.max(0) as usize) else { return vec![] };
    if let Some((_, q)) = a_medias(antes, '@') {
        let q = q.to_lowercase();
        let mut l: Vec<Fila> = gente.filter(|f| f.detalle.starts_with(q.as_str()) || f.detalle != "todos" && llano(&f.texto).contains(&llano(&q))).collect();
        l.sort_by_key(|f| (f.detalle != "todos", !f.texto.to_lowercase().starts_with(&q) && !f.detalle.starts_with(q.as_str()), !f.viva, f.texto.to_lowercase()));
        l.truncate(6);
        return l;
    }
    if t.starts_with('/') {
        return de_orden(t, antes, l);
    }
    a_medias(antes, ':').filter(|x| x.1.chars().count() > 1).map_or(vec![], |(i, q)| {
        todos().filter(|x| x.1.starts_with(&llano(q))).take(8).map(|x| opcion(antes.len() - i, format!("{} ", x.0), format!("{}  {}", x.0, x.1), "", "", false)).collect()
    })
}
pub fn completar(t: &str, n: i32, f: &Fila) -> Hecho {
    let n = n.max(0) as usize;
    let Some(antes) = t.get(..n) else { return Hecho { texto: t.into(), fin: t.len() as i32 } };
    let (hasta, pone) = if f.tipo == "persona" {
        (a_medias(antes, '@').map_or(n, |x| x.0), format!("@{} ", f.detalle))
    } else {
        let (b, p) = f.id.split_once('|').unwrap_or(("0", ""));
        (n.saturating_sub(b.parse().unwrap_or(0)), p.to_string())
    };
    let s = format!("{}{pone}", antes.get(..hasta).unwrap_or(antes));
    let resto = if pone.ends_with(' ') { t[n..].trim_start() } else { &t[n..] };
    Hecho { fin: s.len() as i32, texto: format!("{s}{resto}").into() }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lista() -> Vec<Orden> {
        serde_json::from_str(r#"[{"n":"dado","d":"Tirar","b":"RespawnIA","o":[{"n":"caras","d":"","t":"numero"}]},{"n":"ppt","d":"","b":"","o":[{"n":"eleccion","d":"","t":"opcion","r":1,"v":["piedra","papel","tijera"]}]},
            {"n":"encuesta","d":"","b":"","o":[{"n":"pregunta","d":"","t":"texto","r":1},{"n":"opciones","d":"","t":"texto"}]},{"n":"ayuda","d":"","b":"","o":null}]"#).unwrap()
    }
    fn di(t: &str) -> Vec<String> {
        sugerir(t, t.len() as i32, [].into_iter(), &lista()).iter().map(|f| f.texto.to_string()).collect()
    }
    fn pon(t: &str) -> String {
        let f = sugerir(t, t.len() as i32, [Fila { tipo: "persona".into(), texto: "Bruno".into(), detalle: "bru".into(), ..Default::default() }].into_iter(), &lista());
        completar(t, t.len() as i32, &f[0]).texto.into()
    }
    #[test]
    fn barra() {
        assert_eq!(di("/").len(), 4);
        assert_eq!((di("/pp"), di("/ppt "), di("/ppt pa")), (vec!["/ppt".into()], vec!["piedra".into(), "papel".into(), "tijera".into()], vec!["papel".into()]));
        assert!(di("/ppt papel").is_empty() && di("hola /ppt").is_empty() && di("/nada ").is_empty() && di("/ayuda ").is_empty());
        assert_eq!((di("/encuesta "), di("/encuesta pregunta: ¿Qué? ")), (vec!["pregunta".into(), "opciones".into()], vec!["opciones".to_string()]));
        assert_eq!((pon("/pp"), pon("/ppt pie"), pon("/ayu"), pon("/encuesta ")), ("/ppt ".into(), "/ppt piedra ".into(), "/ayuda".into(), "/encuesta pregunta: ".to_string()));
        assert!(sugerir("/ayuda", 6, [].into_iter(), &lista())[0].viva && !sugerir("/ppt", 4, [].into_iter(), &lista())[0].viva);
    }
    #[test]
    fn personas_y_emojis() {
        assert_eq!((pon("hola @br"), pon("vamos :fueg"), pon("/dado @b")), ("hola @bru ".into(), "vamos 🔥 ".into(), "/dado @bru ".to_string()));
        assert!(di("correo@br").is_empty() && di("son las 10:30").is_empty() && di(":f").is_empty());
        assert_eq!(sugerir("ñ", 1, [].into_iter(), &[]).len(), 0);
    }
}
