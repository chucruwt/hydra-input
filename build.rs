//! Script de build.
//!
//! O sistema de features do Cargo não expressa "feature X só funciona
//! na plataforma Y". A feature `linux` ativa dependências gateadas por
//! `cfg(target_os = "linux")`; fora do Linux o Cargo as ignora em
//! silêncio. Este script transforma esse silêncio em um erro explícito
//! e compreensível.

fn main() {
    let linux_feature = std::env::var_os("CARGO_FEATURE_LINUX").is_some();
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    if linux_feature && target_os != "linux" {
        println!(
            "cargo::error=the `linux` feature is only available on Linux: its dependencies \
             (evdev, input-linux) are gated by cfg(target_os = \"linux\") and are silently \
             ignored on this system (target_os = \"{target_os}\"). Build without \
             `--features linux`, or build on a Linux machine."
        );
        std::process::exit(1);
    }

    println!("cargo::rerun-if-changed=build.rs");
}
