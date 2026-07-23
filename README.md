# 🎮 VibePad

**用游戏手柄指挥 Claude Code。** 躺在沙发上，A 键批准、B 键拒绝、按住扳机说话下指令——agent 打字，你指挥。

> 手柄之禅：vibecoding 时代，人的角色从"打字"变成了"指挥"。批准、否决、引导、切换——这些离散的决策型操作，恰好是手柄最擅长的输入模式。

## 它是什么

一个 macOS 菜单栏常驻的轻量守护进程 + 手柄召唤式 HUD：

- **不包装、不替代 claude CLI**——你用的始终是原生 Claude Code TUI
- 手柄信号 → 键盘事件注入 Terminal.app（转译层）
- Claude Code hooks → 本地守护进程 → **手柄震动/DualSense 灯条**（状态回传）
- 半透明游戏 HUD 按 Home 键召唤，不抢焦点

```
 ⌂  Home     召唤 / 收起 HUD          A   批准 / 回车 / 发送
 🎤 LT 按住   语音下指令（松开转文字）    B   拒绝 / Esc
 ◎  RS 按住   径向指令轮盘             X   打断 agent（双击 Esc）
 ✛  十字键    方向键 / 选权限选项       Y   （预留）
```

**手柄本身就是通知设备**：agent 每调一次工具轻微 tick；需要批准时双脉冲 + 橙色灯条；任务完成胜利震动 + 绿灯。闭着眼都知道它在干活。

## 运行

```bash
npm install
npm run tauri dev
```

首次启动会：

1. 请求 **辅助功能** 权限（按键注入需要）
2. 自动往 `~/.claude/settings.json` 写入 hooks 转发（托盘菜单可一键卸载）
3. 连上蓝牙手柄即弹出 HUD（Xbox 手柄请用蓝牙，macOS 有线震动已知损坏）

然后在 Terminal.app 里正常跑 `claude`，拿起手柄。

## 架构

```
手柄 ──SDL3──▶ vibepad 守护进程 ──CGEvent──▶ Terminal.app (原生 claude)
  ▲                  ▲
  └──震动/灯条────────┘
                     │
claude hooks ──curl──▶ 127.0.0.1:48923/hook
```

MVP：macOS + Terminal.app + 单会话。路线图：多会话切换（LB/RB）、iTerm2/Ghostty、Codex/Gemini 适配、语音、径向轮盘。
