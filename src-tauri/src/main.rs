// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `--version` lets install scripts and users check the installed build without a window.
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("Pokémon Center {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    #[cfg(target_os = "linux")]
    {
        // WebKitGTK's DMA-BUF renderer can show a blank window under gamescope
        // (Steam Deck Game Mode) and some Wayland compositors. Users can override.
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }
    pokemon_center_lib::run()
}
