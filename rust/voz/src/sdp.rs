//! Lo poco que hay que leer y retocar en las descripciones de WebRTC.

#[derive(Debug, PartialEq)]
pub struct Parte<'a> {
    pub mid: &'a str,
    pub audio: bool,
    /// Flujo al que pertenece lo que se manda; vacío si no lo dice.
    pub flujo: &'a str,
    /// Si quien la escribió manda algo por aquí.
    pub envia: bool,
}
fn campo<'a>(m: &[&'a str], c: &str) -> Option<&'a str> {
    m.iter().find_map(|l| l.strip_prefix(c))
}
fn envia(m: &[&str]) -> bool {
    !m.iter().any(|l| matches!(*l, "a=recvonly" | "a=inactive"))
}
pub fn partes(sdp: &str) -> Vec<Parte<'_>> {
    let l: Vec<&str> = sdp.lines().collect();
    l.chunk_by(|_, b| !b.starts_with("m="))
        .filter_map(|m| {
            let flujo = campo(m, "a=msid:").and_then(|f| f.split_whitespace().next()).filter(|f| *f != "-").unwrap_or_default();
            Some(Parte { mid: campo(m, "a=mid:")?, audio: m[0].starts_with("m=audio"), flujo, envia: envia(m) })
        })
        .collect()
}
/// Cambia en cada otra conexión, aunque sea con la misma persona.
pub fn sesion(sdp: &str) -> Option<&str> {
    sdp.lines().find_map(|l| l.strip_prefix("o="))?.split_whitespace().nth(1)
}
/// Pone a lo que se manda por cada parte (`mid`) el flujo y la pista que diga `nombre`.
pub fn nombrar(sdp: &str, nombre: impl Fn(&str) -> Option<String>) -> String {
    let l: Vec<&str> = sdp.lines().collect();
    let mut sale = String::with_capacity(sdp.len() + 200);
    for m in l.chunk_by(|_, b| !b.starts_with("m=")) {
        let n = campo(m, "a=mid:").filter(|_| envia(m)).and_then(&nombre);
        for x in m {
            if n.is_some() && (x.starts_with("a=msid:") || x.starts_with("a=ssrc:") && x.contains(" msid:")) {
                continue;
            }
            sale.extend([x, "\r\n"]);
            if let Some(n) = n.as_ref().filter(|_| x.starts_with("a=mid:")) {
                sale.extend(["a=msid:", n, "\r\n"]);
            }
        }
    }
    sale
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const S: &str = "v=0\r\no=- 4611 2 IN IP4 127.0.0.1\r\ns=-\r\na=group:BUNDLE 0 1 2\r\na=msid-semantic: WMS\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\na=mid:0\r\na=sendrecv\r\na=msid:- aa\r\na=ssrc:1 cname:x\r\na=ssrc:1 msid:- aa\r\nm=video 9 UDP/TLS/RTP/SAVPF 96\r\na=mid:1\r\na=sendonly\r\na=msid:uno dos\r\na=ssrc:2 msid:uno dos\r\nm=video 9 UDP/TLS/RTP/SAVPF 96\r\na=mid:2\r\na=inactive\r\n";

    #[test]
    fn lee_y_nombra() {
        assert_eq!(sesion(S), Some("4611"));
        assert_eq!(sesion("nada"), None);
        let p = partes(S);
        assert_eq!(p[0], Parte { mid: "0", audio: true, flujo: "", envia: true });
        assert_eq!(p[1], Parte { mid: "1", audio: false, flujo: "uno", envia: true });
        assert_eq!(p[2], Parte { mid: "2", audio: false, flujo: "", envia: false });
        let n = nombrar(S, |m| Some(format!("f{m} p{m}")));
        assert_eq!(partes(&n).iter().map(|p| p.flujo).collect::<Vec<_>>(), ["f0", "f1", ""]);
        assert!(!n.contains("uno") && !n.contains("msid:-") && n.contains("a=ssrc:1 cname:x") && !n.contains("\r\n\r\n") && n.ends_with("a=inactive\r\n"));
        assert_eq!(n.matches("a=msid:").count(), 2);
        assert_eq!(nombrar(S, |_| None), S);
        assert_eq!(nombrar(&S.replace("a=msid:- aa\r\n", ""), |m| (m == "0").then(|| "respawn voz".into())).matches("a=msid:respawn voz\r\n").count(), 1);
    }
}
