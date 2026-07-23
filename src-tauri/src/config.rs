use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct Preset {
    pub label: String,
    pub prompt: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    /// 语音识别语言，如 "zh-CN" / "en-US"
    pub locale: String,
    /// 径向轮盘的预设指令（建议 6 个）
    pub presets: Vec<Preset>,
}

impl Default for Config {
    fn default() -> Self {
        let p = |label: &str, prompt: &str| Preset {
            label: label.into(),
            prompt: prompt.into(),
        };
        Self {
            locale: "zh-CN".into(),
            presets: vec![
                p("继续", "继续"),
                p("跑测试", "运行项目的测试，修复失败项"),
                p("修报错", "修复当前的报错"),
                p("解释", "简明扼要地解释一下你刚才做了什么"),
                p("提交", "把当前改动提交为一个合理的 git commit"),
                p("总结", "停下来，总结当前进度和下一步计划"),
            ],
        }
    }
}

fn config_path() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".config").join("vibepad").join("config.json"))
}

/// 读取配置；不存在则写入默认配置（方便用户直接改文件自定义）。
pub fn load() -> Config {
    let Some(path) = config_path() else { return Config::default() };
    match std::fs::read_to_string(&path) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
            eprintln!("[config] {} 解析失败: {e}，使用默认配置", path.display());
            Config::default()
        }),
        Err(_) => {
            let cfg = Config::default();
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
                let _ = std::fs::write(&path, serde_json::to_string_pretty(&cfg).unwrap());
            }
            cfg
        }
    }
}
