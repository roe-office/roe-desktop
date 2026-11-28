fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/app.slint", config).unwrap();
    println!("cargo:rerun-if-changed=lang");
    println!("cargo:rerun-if-changed=roe.ico");

    // 仅在目标平台是 Windows 时注入 exe 图标资源
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let mut res = winresource::WindowsResource::new();
        // 这里的路径相对于 crates/slint-shell
        res.set_icon("roe.ico");
        res.compile().unwrap();
    }
}
