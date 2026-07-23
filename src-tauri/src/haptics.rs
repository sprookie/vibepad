use std::sync::mpsc::Sender;
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub enum HapticCmd {
    Rumble { low: u16, high: u16, ms: u32 },
    Led { r: u8, g: u8, b: u8 },
}

#[derive(Clone, Copy, Debug)]
pub enum Pattern {
    /// agent 调了一次工具：轻微 tick
    Tick,
    /// 需要你批准：双脉冲 + 橙灯
    NeedsApproval,
    /// 回答完成：胜利三连 + 绿灯
    Victory,
}

/// 在 tokio 上下文里播放一段震动模式（时序靠 sleep 编排）。
pub async fn play(tx: Sender<HapticCmd>, pattern: Pattern) {
    let send = |cmd| {
        let _ = tx.send(cmd);
    };
    match pattern {
        Pattern::Tick => {
            send(HapticCmd::Rumble { low: 0, high: 0x1800, ms: 40 });
            send(HapticCmd::Led { r: 30, g: 100, b: 255 });
        }
        Pattern::NeedsApproval => {
            send(HapticCmd::Led { r: 255, g: 140, b: 20 });
            send(HapticCmd::Rumble { low: 0xa000, high: 0xa000, ms: 130 });
            tokio::time::sleep(Duration::from_millis(200)).await;
            send(HapticCmd::Rumble { low: 0xa000, high: 0xa000, ms: 130 });
        }
        Pattern::Victory => {
            send(HapticCmd::Led { r: 30, g: 220, b: 110 });
            for (strength, ms, gap) in [(0x4000u16, 70u32, 110u64), (0x7000, 70, 110), (0xb000, 160, 0)] {
                send(HapticCmd::Rumble { low: strength, high: strength, ms });
                if gap > 0 {
                    tokio::time::sleep(Duration::from_millis(gap)).await;
                }
            }
        }
    }
}
