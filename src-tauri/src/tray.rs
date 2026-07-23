use tauri::{
    menu::{MenuBuilder, MenuItem},
    tray::TrayIconBuilder,
    AppHandle,
};

use crate::{claude_config, hud};

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let toggle = MenuItem::with_id(app, "toggle", "显示 / 隐藏 HUD", true, None::<&str>)?;
    let unhook = MenuItem::with_id(app, "unhook", "卸载 Claude hooks", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 VibePad", true, None::<&str>)?;
    let menu = MenuBuilder::new(app)
        .items(&[&toggle, &unhook, &quit])
        .build()?;

    TrayIconBuilder::with_id("main")
        .icon(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/tray.png"
        ))?)
        .icon_as_template(true)
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => hud::toggle(app),
            "unhook" => {
                if let Err(e) = claude_config::uninstall_hooks() {
                    eprintln!("[vibepad] hooks 卸载失败: {e}");
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
