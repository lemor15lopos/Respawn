const GRAVES: &[&str] = &[
    "gilipollas", "subnormal", "maricon", "maricona", "mariconazo", "hijo de puta", "hija de puta", "hijoputa", "hdp", "malparido",
    "malparida", "mongolo", "mongola", "imbecil", "zorra", "sudaca", "panchito", "chupapollas", "soplapollas", "comemierda",
    "tu puta madre", "me cago en tu madre", "me cago en tus muertos", "puto negro", "puta negra", "muerete", "suicidate",
];
const DUDOSOS: &[&str] = &[
    "tonto", "tonta", "idiota", "estupido", "estupida", "payaso", "payasa", "pringado", "pringada", "inutil", "capullo", "capulla",
    "puta", "puto", "mierda", "cabron", "cabrona", "retrasado", "retrasada", "basura", "asqueroso", "asquerosa", "perra", "mamon",
    "mamona", "matate",
];
const SEGUROS: &[&str] = &[
    "discord.com", "discord.gg", "discordapp.com", "discordapp.net", "steamcommunity.com", "steampowered.com", "tenor.com", "giphy.com",
];

#[derive(Debug, PartialEq)]
pub enum Juicio {
    Limpio,
    Dudoso(&'static str),
    Malo(String),
}

fn llano(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            c => c,
        })
        .collect()
}

fn normalizar(t: &str) -> String {
    let limpio: String = llano(t)
        .chars()
        .map(|c| match c {
            '0' => 'o', '1' | '!' => 'i', '3' => 'e', '4' | '@' => 'a', '5' | '$' => 's', '7' => 't', '8' => 'b',
            'a'..='z' | 'ñ' => c,
            _ => ' ',
        })
        .collect();
    let mut palabras: Vec<String> = vec![];
    let mut sueltas = String::new();
    for p in limpio.split_whitespace().chain(["", ""]) {
        if p.chars().count() == 1 {
            sueltas += p;
            continue;
        }
        if !sueltas.is_empty() {
            if sueltas.chars().count() >= 3 {
                palabras.push(std::mem::take(&mut sueltas));
            } else {
                palabras.extend(sueltas.drain(..).map(String::from));
            }
        }
        if !p.is_empty() {
            palabras.push(p.into());
        }
    }
    let mut s = String::from(" ");
    for c in palabras.join(" ").chars() {
        if !s.ends_with(c) {
            s.push(c);
        }
    }
    s + " "
}

fn contiene(texto: &str, lista: &[&'static str]) -> Option<&'static str> {
    lista.iter().copied().find(|p| {
        let n = normalizar(p);
        let n = n.trim();
        ["", "s", "es"].iter().any(|f| texto.contains(&format!(" {n}{f} ")))
    })
}

fn estafa(texto: &str) -> bool {
    let t = llano(texto);
    let dominios: Vec<&str> = t
        .split("://")
        .skip(1)
        .filter_map(|r| r.split(|c: char| c.is_whitespace() || "/?#".contains(c)).next())
        .map(|h| h.strip_prefix("www.").unwrap_or(h))
        .collect();
    let falso = |h: &&str| {
        let n = h.replace(['1', '!'], "i").replace('0', "o").replace('3', "e");
        !SEGUROS.iter().any(|s| h == s || h.ends_with(&format!(".{s}"))) && ["discord", "dlscord", "discrd", "nitro", "steam", "gift"].iter().any(|m| n.contains(m))
    };
    dominios.iter().any(falso)
        || !dominios.is_empty() && t.contains("nitro") && (t.contains("gratis") || t.contains("free"))
}

/// `recientes`: mensajes de esa persona en los últimos 6 s, incluido este; `iguales`: cuántos dicen lo mismo.
pub fn juzgar(texto: &str, recientes: u32, iguales: u32) -> Juicio {
    if estafa(texto) {
        return Juicio::Malo("Enlace de estafa".into());
    }
    if texto.split_whitespace().filter(|p| p.starts_with('@') && p.len() > 3).count() >= 5 {
        return Juicio::Malo("Demasiadas menciones".into());
    }
    if recientes >= 6 || iguales >= 3 {
        return Juicio::Malo("Spam".into());
    }
    let n = normalizar(texto);
    match (contiene(&n, GRAVES), contiene(&n, DUDOSOS)) {
        (Some(p), _) => Juicio::Malo(format!("Insulto ({p})")),
        (_, Some(p)) => Juicio::Dudoso(p),
        _ => Juicio::Limpio,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn insultos() {
        for t in ["eres un GILIPOLLAS", "g i l i p o l l a s", "g.1.l.1.p.0.l.l.4.s", "giliiiipollaaas", "sois unos imbéciles subnormales"] {
            assert!(matches!(juzgar(t, 1, 1), Juicio::Malo(_)), "{t}: {:?}", juzgar(t, 1, 1));
        }
        assert_eq!(juzgar("qué mierda de juego", 1, 1), Juicio::Dudoso("mierda"));
        for t in ["hola, ¿qué tal?", "voy a computar esto", "la disputa del partido", "a ver si y o no", "sin 100 monedas"] {
            assert_eq!(juzgar(t, 1, 1), Juicio::Limpio, "{t}");
        }
    }

    #[test]
    fn estafas_y_spam() {
        for t in ["https://disc0rd-gift.ru/x", "entra: http://steamcommunnity.com/a", "nitro gratis https://abc.xyz"] {
            assert_eq!(juzgar(t, 1, 1), Juicio::Malo("Enlace de estafa".into()), "{t}");
        }
        for t in ["https://discord.gg/abc", "https://www.youtube.com/watch?v=1", "https://cdn.discordapp.com/a.png", "quiero nitro gratis"] {
            assert_eq!(juzgar(t, 1, 1), Juicio::Limpio, "{t}");
        }
        assert!(matches!(juzgar("hola", 6, 1), Juicio::Malo(_)));
        assert!(matches!(juzgar("hola", 3, 3), Juicio::Malo(_)));
        assert!(matches!(juzgar("@ana1 @bru2 @car3 @dan4 @eva5", 1, 1), Juicio::Malo(_)));
    }
}
