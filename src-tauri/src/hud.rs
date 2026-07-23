use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};
use tauri_nspanel::{tauri_panel, CollectionBehavior, ManagerExt, PanelLevel, StyleMask, WebviewWindowExt};

tauri_panel! {
    panel!(HudPanel {
        config: {
            can_become_key_window: false,
            can_become_main_window: false,
            is_floating_panel: true,
            hides_on_deactivate: false
        }
    })
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let window = app
        .get_webview_window("hud")
        .ok_or("hud window missing from tauri.conf.json")?;

    position_bottom_center(&window)?;

    let panel = window.to_panel::<HudPanel>()?;
    panel.set_level(PanelLevel::Status.into());
    panel.set_style_mask(StyleMask::empty().nonactivating_panel().into());
    panel.set_collection_behavior(
        CollectionBehavior::new()
            .can_join_all_spaces()
            .full_screen_auxiliary()
            .into(),
    );
    Ok(())
}

fn position_bottom_center(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    if let Some(monitor) = window.primary_monitor()? {
        let screen = monitor.size();
        let win = window.outer_size()?;
        let margin = (48.0 * monitor.scale_factor()) as u32;
        let x = monitor.position().x + ((screen.width.saturating_sub(win.width)) / 2) as i32;
        let y = monitor.position().y + (screen.height.saturating_sub(win.height + margin)) as i32;
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    Ok(())
}

// NSPanel 的操作必须在主线程执行（SDL 线程直接调用会被 AppKit SIGTRAP 打崩），
// 所以这里统一经 run_on_main_thread 派发。
pub fn toggle(app: &AppHandle) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Ok(panel) = app.get_webview_panel("hud") {
            if panel.is_visible() {
                panel.hide();
            } else {
                let _ = app.emit("hud-visible", ());
                panel.show();
            }
        }
    });
}

pub fn show(app: &AppHandle) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Ok(panel) = app.get_webview_panel("hud") {
            if !panel.is_visible() {
                let _ = app.emit("hud-visible", ());
                panel.show();
            }
        }
    });
}
