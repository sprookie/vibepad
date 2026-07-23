use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::haptics::HapticCmd;
use crate::hud;
use crate::injector::Injector;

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

pub fn spawn(app: AppHandle) -> Sender<HapticCmd> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("sdl-gamepad".into())
        .spawn(move || run(app, rx))
        .expect("failed to spawn gamepad thread");
    tx
}

fn run(app: AppHandle, haptic_rx: Receiver<HapticCmd>) {
    // 我们的 app 永远不在前台（Accessory + 非抢焦点面板），必须允许后台事件
    sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");

    let sdl = sdl3::init().expect("sdl init failed");
    let gamepad_subsystem = sdl.gamepad().expect("sdl gamepad subsystem failed");
    let mut event_pump = sdl.event_pump().expect("sdl event pump failed");

    let mut pad: Option<sdl3::gamepad::Gamepad> = None;
    let mut injector = Injector::new();
    let mut held = [false; BUTTONS.len()];
    let mut lt_value: f32 = 0.0;
    let mut ticks: u64 = 0;

    loop {
        // 排空事件队列以驱动 SDL 内部状态更新（macOS 上 Added/Button 事件
        // 实测不可靠，所以事件本身忽略，状态一律靠下面的轮询差分）。
        while event_pump.poll_event().is_some() {}

        // 每 2 秒轮询连接状态（权威来源）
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
                _ => {}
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
                        on_press(&app, &mut injector, *btn);
                    }
                }
            }

            // 左扳机（M3 语音对讲用，先上报 HUD 做填充动画）
            let lt = (p.axis(sdl3::gamepad::Axis::TriggerLeft) as f32 / i16::MAX as f32)
                .clamp(0.0, 1.0);
            if (lt - lt_value).abs() > 0.02 {
                lt_value = lt;
                let _ = app.emit("pad-trigger", TriggerPayload { trigger: "left", value: lt });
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

fn on_press(app: &AppHandle, injector: &mut Injector, button: sdl3::gamepad::Button) {
    use enigo::Key;
    use sdl3::gamepad::Button;
    match button {
        // Select/View 与 Home 同语义（Home 会被 macOS 游戏浮层抢占）
        Button::Guide | Button::Back => hud::toggle(app),
        Button::South => injector.press(Key::Return),
        Button::East => injector.press(Key::Escape),
        // X = 打断 agent：双击 Esc
        Button::West => {
            injector.press(Key::Escape);
            injector.press(Key::Escape);
        }
        Button::DPadUp => injector.press(Key::UpArrow),
        Button::DPadDown => injector.press(Key::DownArrow),
        Button::DPadLeft => injector.press(Key::LeftArrow),
        Button::DPadRight => injector.press(Key::RightArrow),
        _ => {}
    }
}
