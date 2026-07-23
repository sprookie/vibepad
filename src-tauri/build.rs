use std::path::Path;
use std::process::Command;

fn main() {
    // 编译语音 sidecar（swiftc 会自动链接 import 的系统框架）
    println!("cargo:rerun-if-changed=speech/speechd.swift");
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let out = format!("{manifest}/binaries/speechd");
    std::fs::create_dir_all(format!("{manifest}/binaries")).unwrap();
    let src = format!("{manifest}/speech/speechd.swift");
    let need_build = match (Path::new(&out).metadata(), Path::new(&src).metadata()) {
        (Ok(o), Ok(s)) => s.modified().unwrap() > o.modified().unwrap(),
        _ => true,
    };
    if need_build {
        let status = Command::new("swiftc")
            .args(["-O", &src, "-o", &out])
            .status()
            .expect("swiftc not found — Xcode Command Line Tools required");
        assert!(status.success(), "speechd.swift 编译失败");
    }

    tauri_build::build()
}
