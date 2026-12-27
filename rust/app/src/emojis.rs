//! Emojis del selector y los usados hace poco.
use std::cell::RefCell;

pub const GRUPOS: [(&str, &str); 4] = [
    ("Caras", "😀 sonrisa,😁 dientes,😂 risa,🤣 carcajada,😅 sudor,😊 feliz,😇 angel,🙂 bien,😉 guiño,😍 enamorado,🥰 cariño,😘 beso,😋 rico,😜 broma,🤪 loco,😎 gafas,🤓 empollon,🥳 fiesta,😏 picaro,😐 neutro,🙄 ojos,😬 mueca,🤔 pensar,🤨 ceja,😴 dormir,🥱 bostezo,😢 triste,😭 llorar,😤 bufido,😡 enfado,🤬 insulto,😱 grito,😳 rojo,🥶 frio,🥵 calor,🤯 mente,😵 mareo,🤢 asco,🤮 vomito,🤡 payaso,💀 calavera,👻 fantasma,👽 alien,🤖 robot,💩 caca,🫠 derretido,🫡 saludo,🥺 porfa"),
    ("Gestos", "👍 vale,👎 mal,👏 aplauso,🙌 manos,🙏 gracias,🤝 trato,👋 hola,✌️ paz,🤞 suerte,🤘 rock,👌 perfecto,🤌 italiano,👀 mirar,💪 fuerza,🫶 amor,🖐️ cinco,👉 derecha,👈 izquierda,👆 arriba,👇 abajo,🤷 nose,🤦 facepalm"),
    ("Juego", "🎮 mando,🕹️ joystick,🏆 trofeo,🥇 oro,🥈 plata,🥉 bronce,🎯 diana,🎲 dado,⚔️ espadas,🛡️ escudo,🏹 arco,💣 bomba,🔫 pistola,🧨 petardo,👑 corona,💎 diamante,🗝️ llave,🗺️ mapa,🐉 dragon,🧟 zombi,🧙 mago,🥷 ninja,🚀 cohete,🏎️ coche,⚽ futbol,🏀 baloncesto"),
    ("Símbolos", "❤️ corazon,🧡 naranja,💛 amarillo,💚 verde,💙 azul,💜 morado,🖤 negro,💔 roto,🔥 fuego,✨ brillo,⭐ estrella,⚡ rayo,💥 explosion,💯 cien,✅ hecho,❌ no,❓ duda,❗ ojo,⚠️ aviso,💤 zzz,🎉 celebrar,🎂 tarta,🎁 regalo,🎵 musica,🍕 pizza,🍔 hamburguesa,🍟 patatas,🍿 palomitas,☕ cafe,🍺 cerveza,🌙 luna,☀️ sol,🌈 arcoiris,🐶 perro,🐱 gato,🐸 rana"),
];
thread_local!(static RECIENTES: RefCell<Vec<String>> = RefCell::default());

pub fn todos() -> impl Iterator<Item = (&'static str, &'static str)> {
    GRUPOS.iter().flat_map(|g| g.1.split(',')).filter_map(|x| x.split_once(' '))
}
pub fn llano(t: &str) -> String {
    t.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'ä' => 'a', 'é' | 'è' | 'ë' => 'e', 'í' | 'ì' | 'ï' => 'i', 'ó' | 'ò' | 'ö' => 'o', 'ú' | 'ù' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect()
}
fn archivo() -> std::path::PathBuf {
    crate::sistema::carpeta().join("emojis.json")
}
pub fn cargar() {
    let l: Vec<String> = std::fs::read(archivo()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    RECIENTES.with_borrow_mut(|r| *r = l.into_iter().filter(|e| todos().any(|x| x.0 == e)).take(16).collect());
}
pub fn usado(e: &str) {
    RECIENTES.with_borrow_mut(|r| {
        r.retain(|x| x != e);
        r.insert(0, e.into());
        r.truncate(16);
        let _ = std::fs::write(archivo(), serde_json::to_vec(r).unwrap_or_default());
    });
}
pub fn buscar(q: &str) -> Vec<(String, Vec<String>)> {
    let q = llano(q.trim());
    if !q.is_empty() {
        return vec![("Resultados".into(), todos().filter(|x| llano(x.1).contains(&q)).map(|x| x.0.into()).collect())];
    }
    let r = RECIENTES.with_borrow(|r| r.clone());
    let mut l = if r.is_empty() { vec![] } else { vec![("Recientes".to_string(), r)] };
    l.extend(GRUPOS.iter().map(|g| (g.0.to_string(), g.1.split(',').filter_map(|x| x.split_once(' ')).map(|x| x.0.to_string()).collect())));
    l
}
