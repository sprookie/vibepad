use std::process::Command;
use std::time::Duration;

use enigo::{Direction, Enigo, Key, Keyboard, Settings};

use crate::permissions;

pub struct Injector {
    enigo: Option<Enigo>,
}

impl Injector {
    pub fn new() -> Self {
        Self { enigo: None }
    }

    fn enigo(&mut self) -> Option<&mut Enigo> {
        if self.enigo.is_none() {
            self.enigo = Enigo::new(&Settings::default()).ok();
        }
        self.enigo.as_mut()
    }

    /// Terminal.app 必须在最前，注入的按键才会落到 claude 的输入框里。
    fn ensure_terminal_front(&mut self) {
        if permissions::secure_input_active() {
            // sudo/ssh 密码输入期间注入会被系统吃掉，直接放弃
            return;
        }
        if !frontmost_is_terminal() {
            let _ = Command::new("open").args(["-a", "Terminal"]).status();
            std::thread::sleep(Duration::from_millis(150));
        }
    }

    pub fn press(&mut self, key: Key) {
        self.ensure_terminal_front();
        if let Some(e) = self.enigo() {
            let _ = e.key(key, Direction::Click);
        }
    }

    #[allow(dead_code)] // M3 轮盘/语音注入会用
    pub fn type_text(&mut self, text: &str) {
        self.ensure_terminal_front();
        if let Some(e) = self.enigo() {
            let _ = e.text(text);
        }
    }
}

fn frontmost_is_terminal() -> bool {
    // lsappinfo 是系统自带工具，避免为了一个查询引入 objc 依赖
    Command::new("lsappinfo")
        .args(["info", "-only", "bundleid", "front"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("com.apple.Terminal"))
        .unwrap_or(false)
}
