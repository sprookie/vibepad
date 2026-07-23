//! 向 ~/.claude/settings.json 幂等安装/卸载 VibePad 的 hooks 转发配置。

use serde_json::{json, Value};
use std::path::PathBuf;

use crate::hooks_server::PORT;

const EVENTS: [&str; 3] = ["PreToolUse", "Notification", "Stop"];

fn marker() -> String {
    format!("127.0.0.1:{PORT}/hook")
}

fn forward_command() -> String {
    // stdin 的事件 JSON 原样转发给守护进程；守护进程没跑时静默失败，不影响 claude
    format!(
        "curl -s -m 2 -X POST http://{} -H 'Content-Type: application/json' -d @- >/dev/null 2>&1 || true",
        marker()
    )
}

fn settings_path() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".claude").join("settings.json"))
}

#[allow(dead_code)] // 二期托盘状态显示会用
pub fn hooks_installed() -> bool {
    let Some(path) = settings_path() else { return false };
    std::fs::read_to_string(path)
        .map(|s| s.contains(&marker()))
        .unwrap_or(false)
}

pub fn install_hooks() -> Result<(), String> {
    let path = settings_path().ok_or("no home dir")?;
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;

    let mut root: Value = match std::fs::read_to_string(&path) {
        Ok(s) if !s.trim().is_empty() => {
            serde_json::from_str(&s).map_err(|e| format!("settings.json 解析失败: {e}"))?
        }
        _ => json!({}),
    };

    let hooks = root
        .as_object_mut()
        .ok_or("settings.json 顶层不是对象")?
        .entry("hooks")
        .or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut().ok_or("hooks 字段不是对象")?;

    let mut changed = false;
    for event in EVENTS {
        let entries = hooks.entry(event).or_insert_with(|| json!([]));
        let entries = entries.as_array_mut().ok_or("hooks 事件项不是数组")?;
        let already = entries
            .iter()
            .any(|e| e.to_string().contains(&marker()));
        if !already {
            entries.push(json!({
                "hooks": [{
                    "type": "command",
                    "command": forward_command(),
                    "timeout": 5
                }]
            }));
            changed = true;
        }
    }

    if changed {
        let pretty = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
        std::fs::write(&path, pretty).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn uninstall_hooks() -> Result<(), String> {
    let path = settings_path().ok_or("no home dir")?;
    let Ok(s) = std::fs::read_to_string(&path) else { return Ok(()) };
    let mut root: Value = match serde_json::from_str(&s) {
        Ok(v) => v,
        Err(_) => return Ok(()),
    };

    if let Some(hooks) = root.get_mut("hooks").and_then(|h| h.as_object_mut()) {
        for event in EVENTS {
            if let Some(entries) = hooks.get_mut(event).and_then(|e| e.as_array_mut()) {
                entries.retain(|e| !e.to_string().contains(&marker()));
            }
        }
        hooks.retain(|_, v| !v.as_array().map(|a| a.is_empty()).unwrap_or(false));
    }

    let pretty = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    std::fs::write(&path, pretty).map_err(|e| e.to_string())?;
    Ok(())
}
