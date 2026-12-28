fn main() {
    println!("cargo:rustc-check-cfg=cfg(web)");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo:rustc-cfg=web\ncargo:rerun-if-changed=ui/app.slint");
        let t = std::fs::read_to_string("ui/app.slint").unwrap();
        return std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("pantalla.rs"), web::generar(&t)).unwrap();
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new().set_icon("icono.ico").set("ProductName", "Respawn").set("FileDescription", "Respawn").compile().unwrap();
    }
    let ui = if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") { "ui/app.slint" } else { "ui/escritorio.slint" };
    slint_build::compile_with_config(ui, slint_build::CompilerConfiguration::new().with_style("fluent-dark".into())).unwrap();
}

/// En la web la interfaz es HTML: de la de Slint solo se sacan las estructuras y las propiedades que usa la lógica.
mod web {
    fn nombre(t: &str) -> String {
        t.trim().replace('-', "_")
    }
    fn tipo(t: &str) -> String {
        match t.trim() {
            "string" => "slint::SharedString".into(),
            "int" => "i32".into(),
            "float" | "length" => "f32".into(),
            "bool" => "bool".into(),
            "color" => "slint::Color".into(),
            "image" => "slint::Image".into(),
            "styled-text" => "slint::StyledText".into(),
            t if t.starts_with('[') => format!("slint::ModelRc<{}>", tipo(&t[1..t.len() - 1])),
            t => t.into(),
        }
    }
    fn valor(t: &str, v: &str) -> String {
        match t {
            "slint::SharedString" if v.starts_with('"') => format!("{v}.into()"),
            "f32" => format!("({v}) as f32"),
            "i32" | "bool" => v.into(),
            "slint::Color" if v.len() == 7 => format!("slint::Color::from_argb_encoded(0xff{})", &v[1..]),
            _ => "Default::default()".into(),
        }
    }
    pub fn generar(t: &str) -> String {
        let mut s = String::new();
        let mut global: Option<(String, [String; 3])> = None;
        for l in t.lines() {
            if let Some((n, r)) = l.strip_prefix("export struct ").and_then(|l| l.split_once('{')) {
                let campos: String = r.trim_end().trim_end_matches('}').split(',').filter_map(|c| c.split_once(':')).map(|(k, v)| format!("pub {}: {}, ", nombre(k), tipo(v))).collect();
                s += &format!("#[derive(Clone, Default, PartialEq)]\npub struct {} {{ {campos}}}\n", n.trim());
            } else if let Some(n) = l.strip_prefix("export global ") {
                global = Some((n.trim_end_matches('{').trim().into(), Default::default()));
            } else if l == "}" {
                let Some((n, [campos, inicio, metodos])) = global.take() else { continue };
                s += &format!("struct G{n} {{ {campos}}}\nthread_local!(static G_{}: G{n} = G{n} {{ {inicio}}});\npub struct {n};\nimpl slint::Global for {n} {{ fn tomar() -> Self {{ {n} }} }}\n#[allow(dead_code)]\nimpl {n} {{\n{metodos}}}\n", n.to_uppercase());
            } else if let (Some((g, [campos, inicio, metodos])), true) = (&mut global, l.starts_with("    ") && !l.starts_with("     ")) {
                let m = g.to_uppercase();
                let l = l.trim().trim_end_matches(';').replace("pure callback", "callback");
                if let Some((n, resto)) = l.strip_prefix("callback ").and_then(|l| l.split_once('(')) {
                    let (a, r) = resto.split_once(')').unwrap();
                    let (n, args) = (nombre(n), a.split(',').filter(|x| !x.trim().is_empty()).map(|x| tipo(x.rsplit(':').next().unwrap())).collect::<Vec<_>>());
                    let r = r.split_once("->").map_or("()".into(), |x| tipo(x.1));
                    let firma = format!("dyn Fn({}) -> {r}", args.join(", "));
                    *campos += &format!("c_{n}: std::cell::RefCell<Option<std::rc::Rc<{firma}>>>, ");
                    *inicio += &format!("c_{n}: Default::default(), ");
                    let (con, sin): (Vec<_>, Vec<_>) = args.iter().enumerate().map(|(i, t)| (format!("a{i}: {t}"), format!("a{i}"))).unzip();
                    *metodos += &format!("pub fn on_{n}(&self, f: impl Fn({}) -> {r} + 'static) {{ G_{m}.with(|g| *g.c_{n}.borrow_mut() = Some(std::rc::Rc::new(f))) }}\npub fn invoke_{n}(&self, {}) -> {r} {{ let f = G_{m}.with(|g| g.c_{n}.borrow().clone()); f.map_or_else(Default::default, |f| f({})) }}\n", args.join(", "), con.join(", "), sin.join(", "));
                } else if let Some((_, r)) = l.split_once("property <").filter(|x| x.0 != "out ") {
                    let (t, r) = r.split_once('>').unwrap();
                    let (n, v) = r.split_once(':').unwrap_or((r, ""));
                    let (n, t) = (nombre(n), tipo(t));
                    let v = if v.trim().is_empty() { "Default::default()".into() } else { valor(&t, v.trim()) };
                    *campos += &format!("p_{n}: slint::Prop<{t}>, ");
                    *inicio += &format!("p_{n}: slint::Prop::new({v}), ");
                    *metodos += &format!("pub fn get_{n}(&self) -> {t} {{ G_{m}.with(|g| g.p_{n}.get()) }}\npub fn set_{n}(&self, v: {t}) {{ G_{m}.with(|g| g.p_{n}.set(v)) }}\n");
                }
            }
        }
        s
    }
}
