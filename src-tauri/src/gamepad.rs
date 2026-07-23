use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::config::Config;
use crate::haptics::HapticCmd;
use crate::hud;
use crate::injector::Injector;
use crate::speech::SpeechCmd;

#[derive(Serialize, Clone)]
struct ButtonPayload {
    button: &'static str,
    pressed: bool,
}

#[derive(Serialize, Clone)]
struct TriggerPayload {
    trigger: &'static str,
    value: f32,
}

/// 我们关心的按键集合；顺序即差分状态数组的下标。
const BUTTONS: [(sdl3::gamepad::Button, &str); 13] = {
    use sdl3::gamepad::Button;
    [
        (Button::South, "south"),
        (Button::East, "east"),
        (Button::West, "west"),
        (Button::North, "north"),
        (Button::DPadUp, "dpad_up"),
        (Button::DPadDown, "dpad_down"),
        (Button::DPadLeft, "dpad_left"),
        (Button::DPadRight, "dpad_right"),
        (Button::LeftShoulder, "left_shoulder"),
        (Button::RightShoulder, "right_shoulder"),
        (Button::RightStick, "right_stick"),
        (Button::Guide, "guide"),
        (Button::Back, "back"),
    ]
};

pub fn spawn(app: AppHandle, config: Config, speech_tx: Sender<SpeechCmd>) -> Sender<HapticCmd> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("sdl-gamepad".into())
        .spawn(move || run(app, config, speech_tx, rx))
        .expect("failed to spawn gamepad thread");
    tx
}

struct Session {
    injector: Injector,
    /// 轮盘是否展开；Some(i) 表示当前选中的扇区
    wheel: Option<Option<usize>>,
    voice_held: bool,
}

fn run(app: AppHandle, config: Config, speech_tx: Sender<SpeechCmd>, haptic_rx: Receiver<HapticCmd>) {
    // 我们的 app 永远不在前台（Accessory + 非抢焦点面板），必须允许后台事件
    sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");

    let sdl = sdl3::init().expect("sdl init failed");
    let gamepad_subsystem = sdl.gamepad().expect("sdl gamepad subsystem failed");
    let mut event_pump = sdl.event_pump().expect("sdl event pump failed");

    let mut pad: Option<sdl3::gamepad::Gamepad> = None;
    let mut held = [false; BUTTONS.len()];
    let mut lt_value: f32 = 0.0;
    let mut ticks: u64 = 0;
    let mut s = Session {
        injector: Injector::new(),
        wheel: None,
        voice_held: false,
    };

    loop {
        // 排空事件队列以驱动 SDL 内部状态更新（macOS 上 Added/Button 事件
        // 实测不可靠，所以事件本身忽略，状态一律靠轮询差分）。
        while event_pump.poll_event().is_some() {}

        // 每 2 秒轮询连接状态（权威来源），并重发连接事件供 HUD 自愈
        if ticks % 250 == 0 {
            match pad.as_ref() {
                None => {
                    if let Ok(ids) = gamepad_subsystem.gamepads() {
                        if let Some(&id) = ids.first() {
                            if let Ok(opened) = gamepad_subsystem.open(id) {
                                let name = opened.name().unwrap_or_else(|| "Gamepad".into());
                                eprintln!("[gamepad] 已连接: {name}");
                                let _ = app.emit("pad-connected", serde_json::json!({ "name": name }));
                                pad = Some(opened);
                                held = [false; BUTTONS.len()];
                                hud::show(&app);
                            }
                        }
                    }
                }
                Some(p) if !p.connected() => {
                    eprintln!("[gamepad] 已断开");
                    pad = None;
                    let _ = app.emit("pad-disconnected", ());
                }
                Some(p) => {
                    let name = p.name().unwrap_or_else(|| "Gamepad".into());
                    let _ = app.emit("pad-connected", serde_json::json!({ "name": name }));
                }
            }
        }
        ticks += 1;

        if let Some(p) = pad.as_ref() {
            // 按键差分
            for (i, (btn, name)) in BUTTONS.iter().enumerate() {
                let now = p.button(*btn);
                if now != held[i] {
                    held[i] = now;
                    let _ = app.emit("pad-button", ButtonPayload { button: name, pressed: now });
                    if now {
                        on_press(&app, &config, &mut s, *btn);
                    }
                }
            }

            // 轮盘展开时：右摇杆方向实时选择扇区
            if let Some(selected) = s.wheel {
                let x = p.axis(sdl3::gamepad::Axis::RightX) as f32 / i16::MAX as f32;
                let y = p.axis(sdl3::gamepad::Axis::RightY) as f32 / i16::MAX as f32;
                let new_sel = if x * x + y * y > 0.25 {
                    let n = config.presets.len().max(1) as f32;
                    // 12 点钟方向为第 0 扇区，顺时针
                    let angle = y.atan2(x) + std::f32::consts::FRAC_PI_2;
                    let norm = (angle / std::f32::consts::TAU).rem_euclid(1.0);
                    Some((norm * n) as usize % config.presets.len().max(1))
                } else {
                    selected
                };
                if new_sel != selected {
                    s.wheel = Some(new_sel);
                    let _ = app.emit("wheel-select", serde_json::json!({ "index": new_sel }));
                }
            }

            // 左扳机 = 语音对讲（迟滞边沿检测）
            let lt = (p.axis(sdl3::gamepad::Axis::TriggerLeft) as f32 / i16::MAX as f32)
                .clamp(0.0, 1.0);
            if (lt - lt_value).abs() > 0.02 {
                lt_value = lt;
                let _ = app.emit("pad-trigger", TriggerPayload { trigger: "left", value: lt });
            }
            if !s.voice_held && lt > 0.55 {
                s.voice_held = true;
                hud::show(&app);
                let _ = app.emit("voice-state", serde_json::json!({ "active": true }));
                let _ = speech_tx.send(SpeechCmd::Start);
            } else if s.voice_held && lt < 0.35 {
                s.voice_held = false;
                let _ = app.emit("voice-state", serde_json::json!({ "active": false }));
                let _ = speech_tx.send(SpeechCmd::Stop);
            }
        }

        while let Ok(cmd) = haptic_rx.try_recv() {
            if let Some(p) = pad.as_mut() {
                match cmd {
                    HapticCmd::Rumble { low, high, ms } => {
                        let _ = p.set_rumble(low, high, ms);
                    }
                    HapticCmd::Led { r, g, b } => {
                        let _ = p.set_led(r, g, b);
                    }
                }
            }
        }

        std::thread::sleep(Duration::from_millis(8));
    }
}

fn open_wheel(app: &AppHandle, config: &Config, s: &mut Session) {
    s.wheel = Some(None);
    hud::show(app);
    let labels: Vec<&str> = config.presets.iter().map(|p| p.label.as_str()).collect();
    let _ = app.emit("wheel-state", serde_json::json!({ "open": true, "labels": labels }));
}

fn close_wheel(app: &AppHandle, s: &mut Session) {
    s.wheel = None;
    let _ = app.emit("wheel-state", serde_json::json!({ "open": false }));
}

fn on_press(app: &AppHandle, config: &Config, s: &mut Session, button: sdl3::gamepad::Button) {
    use enigo::Key;
    use sdl3::gamepad::Button;

    // 轮盘展开时接管 A/B/Y/RS
    if let Some(selected) = s.wheel {
        match button {
            Button::South | Button::RightStick => {
                if let Some(i) = selected {
                    if let Some(preset) = config.presets.get(i) {
                        let prompt = preset.prompt.clone();
                        close_wheel(app, s);
                        s.injector.type_text(&prompt);
                        s.injector.press(Key::Return);
                        return;
                    }
                }
                close_wheel(app, s);
            }
            Button::East | Button::North => close_wheel(app, s),
            _ => {}
        }
        return;
    }

    match button {
        // Select/View 与 Home 同语义（Home 会被 macOS 游戏浮层抢占）
        Button::Guide | Button::Back => hud::toggle(app),
        // Y 或按下右摇杆：呼出指令轮盘
        Button::North | Button::RightStick => open_wheel(app, config, s),
        Button::South => s.injector.press(Key::Return),
        Button::East => s.injector.press(Key::Escape),
        // X = 打断 agent：双击 Esc
        Button::West => {
            s.injector.press(Key::Escape);
            s.injector.press(Key::Escape);
        }
        Button::DPadUp => s.injector.press(Key::UpArrow),
        Button::DPadDown => s.injector.press(Key::DownArrow),
        Button::DPadLeft => s.injector.press(Key::LeftArrow),
        Button::DPadRight => s.injector.press(Key::RightArrow),
        _ => {}
    }
}
