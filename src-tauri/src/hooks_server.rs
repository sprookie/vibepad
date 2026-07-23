use std::sync::mpsc::Sender;

use axum::{extract::State, routing::post, Json, Router};
use serde_json::Value;
use tauri::{AppHandle, Emitter};

use crate::haptics::{self, HapticCmd, Pattern};

pub const PORT: u16 = 48923;

#[derive(Clone)]
struct Ctx {
    app: AppHandle,
    haptic_tx: Sender<HapticCmd>,
}

pub fn spawn(app: AppHandle, haptic_tx: Sender<HapticCmd>) {
    std::thread::Builder::new()
        .name("hooks-server".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(async move {
                let ctx = Ctx { app, haptic_tx };
                let router = Router::new().route("/hook", post(handle)).with_state(ctx);
                let listener = tokio::net::TcpListener::bind(("127.0.0.1", PORT))
                    .await
                    .expect("hooks server bind failed — port in use?");
                axum::serve(listener, router).await.expect("hooks server died");
            });
        })
        .expect("failed to spawn hooks server thread");
}

async fn handle(State(ctx): State<Ctx>, Json(event): Json<Value>) -> &'static str {
    let name = event["hook_event_name"].as_str().unwrap_or_default();

    match name {
        "PreToolUse" => {
            let tool = event["tool_name"].as_str().unwrap_or("工具");
            emit_status(&ctx.app, "working", &format!("Claude 正在使用 {tool}…"));
            haptics::play(ctx.haptic_tx.clone(), Pattern::Tick).await;
        }
        "Notification" => {
            match event["notification_type"].as_str().unwrap_or_default() {
                "permission_prompt" => {
                    emit_status(&ctx.app, "awaiting", "等待你批准 — 按 A 同意 / B 拒绝");
                    haptics::play(ctx.haptic_tx.clone(), Pattern::NeedsApproval).await;
                }
                "idle_prompt" | "agent_needs_input" => {
                    emit_status(&ctx.app, "awaiting", "Claude 在等你说话 — 按住 LT");
                    haptics::play(ctx.haptic_tx.clone(), Pattern::NeedsApproval).await;
                }
                _ => {}
            }
        }
        "Stop" => {
            emit_status(&ctx.app, "done", "任务完成 ✓");
            haptics::play(ctx.haptic_tx.clone(), Pattern::Victory).await;
        }
        _ => {}
    }
    "ok"
}

fn emit_status(app: &AppHandle, state: &str, detail: &str) {
    let _ = app.emit(
        "claude-status",
        serde_json::json!({ "state": state, "detail": detail }),
    );
}
