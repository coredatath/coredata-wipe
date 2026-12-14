// SPDX-FileCopyrightText: 2026 CoreData LLC
// SPDX-License-Identifier: GPL-3.0-or-later
fn main() {
    // Los textos de la interfaz están en español; las traducciones van en
    // translations/<idioma>/LC_MESSAGES/coredata-wipe-gui.po y se incluyen en el ejecutable.
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent-light".into())
        .with_bundled_translations("translations")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    println!("cargo:rerun-if-changed=translations");
    slint_build::compile_with_config("ui/app.slint", config).expect("compilar la interfaz Slint");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("recursos/app.rc", embed_resource::NONE)
            .manifest_required()
            .expect("compilar los recursos de Windows");
    }
}
