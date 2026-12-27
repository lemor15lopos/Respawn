//! Pasa el formato de los mensajes al del texto con estilo de la interfaz.
use slint::StyledText;

pub type Quien<'a> = &'a dyn Fn(&str) -> Option<(String, String)>;

fn llano(t: &str) -> String {
    let mut s = String::with_capacity(t.len() + 8);
    for c in t.chars().filter(|c| *c != '\u{e541}') {
        if c.is_ascii_punctuation() {
            s.push('\\');
        }
        s.push(c);
    }
    s
}
fn codigo(t: &str) -> String {
    let t: String = t.chars().filter(|c| *c != '\u{e541}').collect();
    let mut n = 1;
    while t.contains(&"`".repeat(n)) {
        n += 1;
    }
    let (v, e) = ("`".repeat(n), if t.starts_with(['`', ' ']) || t.ends_with(['`', ' ']) { " " } else { "" });
    if t.trim().is_empty() { "\u{a0}".into() } else { format!("{v}{e}{t}{e}{v}") }
}
fn letra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
/// Lo que hay entre dos marcas iguales al principio de `t`.
fn entre<'a>(t: &'a str, marca: &str, varias: bool) -> Option<(&'a str, usize)> {
    let r = t.strip_prefix(marca)?;
    let n = r.char_indices().skip(1).find(|(i, _)| r[*i..].starts_with(marca))?.0;
    (!r[..n].trim().is_empty() && (varias || !r[..n].contains('\n'))).then_some((&r[..n], n + 2 * marca.len()))
}
fn envolver(dentro: &str, a: &str, z: &str) -> String {
    let (i, f) = (dentro.len() - dentro.trim_start().len(), dentro.trim_end().len());
    format!("{}{a}{}{z}{}", &dentro[..i], &dentro[i..f], &dentro[f..])
}
fn linea(t: &str, visto: bool, quien: Quien, tono: &str, nivel: u8) -> String {
    if nivel > 5 {
        return llano(t);
    }
    let (mut s, mut i, mut desde, mut antes) = (String::new(), 0, 0, ' ');
    while let Some(c) = t[i..].chars().next() {
        let r = &t[i..];
        let mas = |x: &str| linea(x, visto, quien, tono, nivel + 1);
        let hecho = match c {
            '`' => entre(r, "`", false).map(|(x, n)| (codigo(x), n)),
            '|' => entre(r, "||", true).map(|(x, n)| (if visto { mas(x) } else { x.split('\n').map(|l| "▒".repeat(l.chars().count().clamp(1, 60))).collect::<Vec<_>>().join("\n") }, n)),
            '~' => entre(r, "~~", true).map(|(x, n)| (envolver(&mas(x), "~~", "~~"), n)),
            '*' => entre(r, "**", true).map(|(x, n)| (envolver(&mas(x), "**", "**"), n)).or_else(|| entre(r, "*", false).filter(|x| !x.0.starts_with('*')).map(|(x, n)| (envolver(&mas(x), "*", "*"), n))),
            '_' => entre(r, "__", true)
                .map(|(x, n)| (envolver(&mas(x), "<u>", "</u>"), n))
                .or_else(|| entre(r, "_", false).filter(|x| !letra(antes) && !r[x.1..].starts_with(letra)).map(|(x, n)| (envolver(&mas(x), "*", "*"), n))),
            'h' if r.starts_with("http://") || r.starts_with("https://") => {
                let f = r.find(|c: char| c.is_whitespace() || c == '<').unwrap_or(r.len());
                let mut u = r[..f].trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '"', '*', '_', '~', '|']);
                if !u.contains('(') {
                    u = u.trim_end_matches(')');
                }
                (u.len() > 10).then(|| (format!("[{}]({})", llano(u), llano(u)), u.len()))
            }
            '@' if !letra(antes) && antes != '.' && antes != '@' => {
                let n = r[1..].find(|c: char| !c.is_ascii_alphanumeric() && c != '_').map_or(r.len(), |n| n + 1);
                quien(&r[1..n].to_lowercase()).map(|(id, nombre)| (format!("[<font color=\"{tono}\">**{}**</font>](persona:{id})", llano(&format!("@{}", nombre.trim()))), n))
            }
            _ => None,
        };
        match hecho {
            Some((x, n)) => {
                s += &llano(&t[desde..i]);
                s += &x;
                i += n;
                desde = i;
                antes = t[..i].chars().next_back().unwrap_or(' ');
            }
            None => {
                i += c.len_utf8();
                antes = c;
            }
        }
    }
    s + &llano(&t[desde..])
}
/// Lo mismo, para leerlo en voz alta.
pub fn hablado(t: &str) -> String {
    let t: String = t.split("||").step_by(2).collect();
    let t: Vec<&str> = t.split_whitespace().map(|p| if p.starts_with("http://") || p.starts_with("https://") { "un enlace" } else { p }).collect();
    t.join(" ").chars().filter(|c| !"*_~`|".contains(*c)).take(300).collect::<String>().trim().into()
}
fn renglones(t: &str) -> String {
    t.split('\n')
        .map(|l| {
            let n = l.len() - l.trim_start().len();
            if l.trim().is_empty() { "\u{a0}".into() } else { format!("{}{}", "\u{a0}".repeat(n), &l[n..]) }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn rico(t: &str, visto: bool, quien: Quien, tono: &str, cola: &str) -> StyledText {
    let mut s = String::new();
    for (i, x) in t.split("```").enumerate() {
        let x = if i % 2 == 1 {
            let x = x.split_once('\n').filter(|(l, r)| !r.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || "+#-".contains(c))).map_or(x, |x| x.1);
            x.trim_matches('\n').split('\n').map(codigo).collect::<Vec<_>>().join("\n")
        } else {
            let x = if i > 0 { x.trim_start_matches('\n') } else { x };
            let x = x.split('\n').map(|l| l.strip_prefix("> ").map_or(l.to_string(), |l| format!("▎ {l}"))).collect::<Vec<_>>().join("\n");
            linea(x.trim_end_matches('\n'), visto, quien, tono, 0)
        };
        if !x.is_empty() {
            if !s.is_empty() {
                s.push('\n');
            }
            s += &renglones(&x);
        }
    }
    StyledText::from_markdown(&format!("{s}{cola}")).unwrap_or_else(|_| StyledText::from_plain_text(t))
}
pub fn enorme(t: &str) -> bool {
    let mut n = 0;
    t.chars().filter(|c| !c.is_whitespace() && !matches!(*c as u32, 0xfe0f | 0x200d | 0x1f3fb..=0x1f3ff)).all(|c| {
        n += 1;
        matches!(c as u32, 0x1f000..=0x1faff | 0x2600..=0x27bf | 0x2b50 | 0x2b55 | 0x231a | 0x231b | 0x23e9..=0x23fa)
    }) && (1..=6).contains(&n)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn md(t: &str, visto: bool) -> String {
        linea(t, visto, &|u| (u == "ana").then(|| ("1".into(), "Ana".into())), "#fff000", 0)
    }

    #[test]
    fn formato() {
        assert_eq!(md("a **b** *c* _d_ __e__ ~~f~~ `g*`", false), "a **b** *c* *d* <u>e</u> ~~f~~ `g*`");
        assert_eq!(md("un_nombre_raro 2*3", false), "un\\_nombre\\_raro 2\\*3");
        assert_eq!((md("||ab||", false), md("||ab||", true)), ("▒▒".into(), "ab".into()));
        assert_eq!(md("ve a https://a.es/x_y.", false), "ve a [https\\:\\/\\/a\\.es\\/x\\_y](https\\:\\/\\/a\\.es\\/x\\_y)\\.");
        assert!(md("hola @Ana!", false).contains("persona:1") && !md("correo@ana @nadie", false).contains("persona"));
        assert_eq!(md("<u>x</u> [a](b)", false), "\\<u\\>x\\<\\/u\\> \\[a\\]\\(b\\)");
    }
    #[test]
    fn siempre_valido() {
        for t in ["", " ", "****", "**", "a ** b", "```", "```js\nlet a = 1;\n\n  b\n```\nfin", "> cita\nno\n\n\nx", "    cuatro", "1. uno\n- dos\n# tres", "__**x__**", "||a\nb||", "``", "**hola!**x", "<font color=red>", "&amp; \\"] {
            let m = linea(t, true, &|_| None, "#fff000", 0);
            assert!(StyledText::from_markdown(&renglones(&m)).is_ok(), "{t:?} -> {m:?}");
        }
    }
    #[test]
    fn emojis() {
        assert!(enorme("🔥🔥") && enorme("❤️ 👍🏽") && !enorme("hola 🔥") && !enorme("") && !enorme("12"));
    }
}
