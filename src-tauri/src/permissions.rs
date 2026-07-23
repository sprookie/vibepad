use tauri::{AppHandle, Emitter};

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn IsSecureEventInputEnabled() -> bool;
}

pub fn accessibility_granted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

pub fn secure_input_active() -> bool {
    unsafe { IsSecureEventInputEnabled() }
}

pub fn check_at_startup(app: &AppHandle) {
    if !accessibility_granted() {
        let _ = app.emit(
            "claude-status",
            serde_json::json!({
                "state": "awaiting",
                "detail": "需要辅助功能权限：系统设置 → 隐私与安全性 → 辅助功能",
            }),
        );
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .status();
    }
}
