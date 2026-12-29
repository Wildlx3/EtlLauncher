#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod assets {
    include!(concat!(env!("OUT_DIR"), "/generated_assets.rs"));
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod core;

#[cfg(target_os = "windows")]
mod win_ui;

fn main() {
    #[cfg(target_os = "windows")]
    {
        win_ui::run();
    }

    #[cfg(not(target_os = "windows"))]
    {
        println!(
            "EternalLauncher Sakura Installer v{} (Modrinth {}) solo se ejecuta en Windows.",
            assets::ETERNAL_VERSION,
            assets::UPSTREAM_TAG
        );
    }
}
