use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};

use tauri::{AppHandle, Emitter};

use crate::injector::Injector;

pub enum SpeechCmd {
    Start,
    Stop,
}

pub fn spawn(app: AppHandle, locale: String) -> Sender<SpeechCmd> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("speech".into())
        .spawn(move || run(app, locale, rx))
        .expect("failed to spawn speech thread");
    tx
}

fn sidecar_path() -> String {
    // dev 路径；打包时改用 resource dir
    format!("{}/binaries/speechd", env!("CARGO_MANIFEST_DIR"))
}

fn launch(app: &AppHandle, locale: &str) -> Option<Child> {
    let mut child = Command::new(sidecar_path())
        .arg(locale)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| eprintln!("[speech] sidecar 启动失败: {e}"))
        .ok()?;

    // 读取 sidecar 的 NDJSON 事件流
    let stdout = child.stdout.take()?;
    let app = app.clone();
    std::thread::spawn(move || {
        let mut injector = Injector::new();
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(ev) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
            match ev["type"].as_str().unwrap_or_default() {
                "ready" => {
                    eprintln!("[speech] sidecar 就绪");
                    let _ = app.emit("voice-ready", ());
                }
                "partial" => {
                    let _ = app.emit(
                        "voice-partial",
                        serde_json::json!({ "text": ev["text"].as_str().unwrap_or("") }),
                    );
                }
                "final" => {
                    let text = ev["text"].as_str().unwrap_or("").to_string();
                    let _ = app.emit("voice-final", serde_json::json!({ "text": text }));
                    if !text.is_empty() {
                        // 注入到 claude 输入框但不回车——用户看一眼按 A 发送
                        injector.type_text(&text);
                    }
                }
                "error" => {
                    let msg = ev["message"].as_str().unwrap_or("未知错误").to_string();
                    eprintln!("[speech] {msg}");
                    let _ = app.emit("voice-error", serde_json::json!({ "message": msg }));
                }
                _ => {}
            }
        }
        eprintln!("[speech] sidecar 退出");
    });
    Some(child)
}

fn run(app: AppHandle, locale: String, rx: Receiver<SpeechCmd>) {
    let mut child: Option<Child> = None;

    while let Ok(cmd) = rx.recv() {
        // 懒启动 + 崩溃自愈
        if child.as_mut().map(|c| c.try_wait().ok().flatten().is_some()).unwrap_or(true) {
            child = launch(&app, &locale);
        }
        let Some(c) = child.as_mut() else {
            let _ = app.emit("voice-error", serde_json::json!({ "message": "语音进程不可用" }));
            continue;
        };
        let Some(stdin) = c.stdin.as_mut() else { continue };
        let line = match cmd {
            SpeechCmd::Start => "start\n",
            SpeechCmd::Stop => "stop\n",
        };
        let _ = stdin.write_all(line.as_bytes());
        let _ = stdin.flush();
    }
}
