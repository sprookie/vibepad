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

pub fn spawn(app: AppHandle) -> Sender<HapticCmd> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("sdl-gamepad".into())
        .spawn(move || run(app, rx))
        .expect("failed to spawn gamepad thread");
    tx
}

fn run(app: AppHandle, haptic_rx: Receiver<HapticCmd>) {
    // Our app is never focused (Accessory + non-activating panel), so SDL must
    // deliver gamepad events while "in background".
    sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");

    let sdl = sdl3::init().expect("sdl init failed");
    let gamepad_subsystem = sdl.gamepad().expect("sdl gamepad subsystem failed");
    let mut event_pump = sdl.event_pump().expect("sdl event pump failed");

    let mut pad: Option<sdl3::gamepad::Gamepad> = None;
    let mut injector = Injector::new();
    let mut lt_down = false;

    loop {
        while let Some(event) = event_pump.poll_event() {
            use sdl3::event::Event;
            match event {
                Event::ControllerDeviceAdded { which, .. } => {
                    let id = sdl3::sys::joystick::SDL_JoystickID(which);
                    if let Ok(opened) = gamepad_subsystem.open(id) {
                        let name = opened.name().unwrap_or_else(|| "Gamepad".into());
                        let _ = app.emit("pad-connected", serde_json::json!({ "name": name }));
                        pad = Some(opened);
                        hud::show(&app);
                    }
                }
                Event::ControllerDeviceRemoved { .. } => {
                    pad = None;
                    let _ = app.emit("pad-disconnected", ());
                }
                Event::ControllerButtonDown { button, .. } => {
                    handle_button(&app, &mut injector, button, true);
                }
                Event::ControllerButtonUp { button, .. } => {
                    handle_button(&app, &mut injector, button, false);
                }
                Event::ControllerAxisMotion { axis, value, .. } => {
                    let norm = (value as f32 / i16::MAX as f32).clamp(0.0, 1.0);
                    use sdl3::gamepad::Axis;
                    if axis == Axis::TriggerLeft {
                        let _ = app.emit(
                            "pad-trigger",
                            TriggerPayload { trigger: "left", value: norm },
                        );
                        // push-to-talk edge detection (voice lands in M3)
                        let down = norm > 0.5;
                        if down != lt_down {
                            lt_down = down;
                        }
                    }
                }
                _ => {}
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

fn handle_button(
    app: &AppHandle,
    injector: &mut Injector,
    button: sdl3::gamepad::Button,
    pressed: bool,
) {
    use sdl3::gamepad::Button;

    let name = match button {
        Button::South => "south",
        Button::East => "east",
        Button::West => "west",
        Button::North => "north",
        Button::DPadUp => "dpad_up",
        Button::DPadDown => "dpad_down",
        Button::DPadLeft => "dpad_left",
        Button::DPadRight => "dpad_right",
        Button::LeftShoulder => "left_shoulder",
        Button::RightShoulder => "right_shoulder",
        Button::RightStick => "right_stick",
        Button::Guide => "guide",
        _ => return,
    };

    let _ = app.emit("pad-button", ButtonPayload { button: name, pressed });

    if !pressed {
        return;
    }

    use enigo::Key;
    match button {
        Button::Guide => hud::toggle(app),
        Button::South => injector.press(Key::Return),
        Button::East => injector.press(Key::Escape),
        // X = interrupt: double-Esc is Claude Code's "stop what you're doing"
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
