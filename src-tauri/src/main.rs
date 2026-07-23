#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod claude_config;
mod gamepad;
mod haptics;
mod hooks_server;
mod hud;
mod injector;
mod permissions;
mod tray;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_nspanel::init())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            tray::setup(app.handle())?;
            hud::setup(app.handle())?;
            permissions::check_at_startup(app.handle());
            if let Err(e) = claude_config::install_hooks() {
                eprintln!("[vibepad] hooks 安装失败: {e}");
            }

            let haptic_tx = gamepad::spawn(app.handle().clone());
            hooks_server::spawn(app.handle().clone(), haptic_tx);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running vibepad");
}
