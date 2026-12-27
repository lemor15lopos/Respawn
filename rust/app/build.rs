fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new().set_icon("icono.ico").set("ProductName", "Respawn").set("FileDescription", "Respawn").compile().unwrap();
    }
    let ui = if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") { "ui/app.slint" } else { "ui/escritorio.slint" };
    slint_build::compile_with_config(ui, slint_build::CompilerConfiguration::new().with_style("fluent-dark".into())).unwrap();
}
