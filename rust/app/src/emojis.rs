//! Emojis del selector, los usados hace poco y los que más se usan.
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::HashMap};

const LISTA: &str = include_str!("emojis.txt");
const RAPIDAS: [&str; 3] = ["👍", "❤️", "😂"];
/// Los que más usa la gente, para que salgan antes al buscar.
const FAMOSOS: &str = "😂 ❤️ 🤣 👍 😭 🙏 😘 🥰 😍 😊 🎉 😁 💕 🥺 😅 🔥 🤦 🤷 🙄 😆 🤗 😉 🎂 🤔 👏 🙂 😳 🥳 😎 👌 💜 😔 💪 ✨ 💖 👀 😋 😏 😢 👉 💗 😩 💯 🌹 💞 🎈 💙 😃 😡 😜 🙈 🤞 😄 🤤 🙌 🤪 😀 💋 💀 👇 💔 😌 💓 🤩 🙃 😬 😱 😴 🤭 😐 😒 😇 😈 🎶 ✌️ 🥵 😞 💚 ☀️ 🖤 💰 👑 🎁 💥 😑 💩 ✅ 👋 🤮 😤 🤢 🌟 ❗ 🌈 💛 😝 😫 😲 🔴 🤯 💃 👊 🤬 😕 ⚡ ☕ 🍀 ⭐ 🤨 🤘 💝 💤 🤝 💘 🍻 🧐 😠 🤠 😻 🌙 😛 🤙 🎮 ⚽ 🍕 🐶 🐱";

#[derive(Default, Serialize, Deserialize)]
struct Usos {
    recientes: Vec<String>,
    veces: HashMap<String, u32>,
}
thread_local!(static USOS: RefCell<Usos> = RefCell::default());

/// Cada emoji con su nombre y sus otras palabras, separadas por comas.
pub fn todos() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    LISTA.lines().filter_map(|l| {
        let mut p = l.split('\t');
        Some((p.next()?, p.next()?, p.next()?))
    })
}
pub fn llano(t: &str) -> String {
    t.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'ä' => 'a', 'é' | 'è' | 'ë' => 'e', 'í' | 'ì' | 'ï' => 'i', 'ó' | 'ò' | 'ö' => 'o', 'ú' | 'ù' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect()
}
/// Los que tienen alguna palabra que empieza así, con los de nombre exacto primero.
pub fn encontrar(q: &str) -> Vec<(&'static str, &'static str)> {
    let q = llano(q.trim());
    let mut l: Vec<_> = todos().filter_map(|(e, n, t)| {
        let (n2, t2) = (llano(n), llano(t));
        let nota = if t2.split(',').next() == Some(&q) || n2 == q { 0 } else if t2.split(',').any(|x| x == q) { 1 } else if n2.starts_with(&q) || t2.split(',').next().is_some_and(|x| x.starts_with(&q)) { 2 } else if n2.split([' ', '-']).chain(t2.split([',', ' '])).any(|x| x.starts_with(&q)) { 3 } else { return None };
        Some((nota, e, n))
    }).collect();
    l.sort_by_cached_key(|x| (x.0, FAMOSOS.split(' ').position(|e| e == x.1).unwrap_or(usize::MAX)));
    l.into_iter().map(|x| (x.1, x.2)).collect()
}
fn archivo() -> std::path::PathBuf {
    crate::sistema::carpeta().join("emojis.json")
}
pub fn cargar() {
    let b = crate::disco::leer(archivo()).unwrap_or_default();
    let mut u: Usos = serde_json::from_slice(&b).unwrap_or_else(|_| Usos { recientes: serde_json::from_slice(&b).unwrap_or_default(), ..Default::default() });
    let hay: std::collections::HashSet<&str> = todos().map(|x| x.0).collect();
    u.recientes.retain(|e| hay.contains(e.as_str()));
    u.recientes.truncate(32);
    USOS.set(u);
}
pub fn usado(e: &str) {
    USOS.with_borrow_mut(|u| {
        u.recientes.retain(|x| x != e);
        u.recientes.insert(0, e.into());
        u.recientes.truncate(32);
        *u.veces.entry(e.into()).or_default() += 1;
        crate::disco::escribir(archivo(), &serde_json::to_vec(u).unwrap_or_default());
    });
}
/// Los tres que más se usan, para reaccionar de un clic.
pub fn rapidas() -> Vec<String> {
    USOS.with_borrow(|u| {
        let mut l: Vec<_> = u.veces.iter().filter(|x| *x.1 > 1).collect();
        l.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let mut r: Vec<String> = l.into_iter().map(|x| x.0.clone()).take(3).collect();
        r.extend(RAPIDAS.iter().filter(|e| !r.iter().any(|x| x == *e)).map(|e| e.to_string()).collect::<Vec<_>>());
        r.truncate(3);
        r
    })
}
/// Las filas del selector: un título o una tira de emojis, todas igual de altas.
pub fn filas(q: &str, columnas: usize) -> Vec<(String, Vec<String>)> {
    let mut l = vec![];
    let mut meter = |t: &str, e: Vec<String>| {
        if !e.is_empty() {
            l.push((t.to_string(), vec![]));
            l.extend(e.chunks(columnas.max(1)).map(|c| (String::new(), c.to_vec())));
        }
    };
    if !q.trim().is_empty() {
        meter("Resultados", encontrar(q).into_iter().map(|x| x.0.into()).collect());
        return l;
    }
    meter("Recientes", USOS.with_borrow(|u| u.recientes.clone()));
    let (mut titulo, mut grupo) = ("", vec![]);
    for x in LISTA.lines().chain([""]) {
        match x.split_once('\t') {
            Some((e, _)) => grupo.push(e.to_string()),
            None => {
                meter(titulo, std::mem::take(&mut grupo));
                titulo = x.trim_start_matches('#');
            }
        }
    }
    l
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_encuentran() {
        assert!(todos().count() > 1500);
        assert_eq!((encontrar("fuego")[0].0, encontrar("vale")[0].0, encontrar("Corazon")[0].0, encontrar("facepalm")[0].0), ("🔥", "👍", "❤️", "🤦"));
        assert!(encontrar("zzzzzz").is_empty());
        let f = filas("", 8);
        assert!(f.iter().any(|x| x.0 == "Banderas") && f.iter().all(|x| x.1.len() <= 8) && f.iter().flat_map(|x| &x.1).all(|e| !e.contains('\t')));
        assert_eq!(rapidas(), ["👍", "❤️", "😂"]);
    }
}
