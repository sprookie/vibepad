import { listen } from "@tauri-apps/api/event";

const $ = (id) => document.getElementById(id);

// button name (from Rust) → element id
const BTN_EL = {
  south: "btn-south",
  east: "btn-east",
  west: "btn-west",
  north: "btn-north",
  dpad_up: "btn-dpup",
  dpad_down: "btn-dpdown",
  dpad_left: "btn-dpleft",
  dpad_right: "btn-dpright",
  left_shoulder: "btn-lb",
  right_shoulder: "btn-rb",
  right_stick: "btn-rightstick",
  guide: "btn-guide",
  back: "btn-guide", // Select/View 与 Home 同语义
};

const STATUS_TEXT = {
  idle: "待命",
  working: "Claude 工作中…",
  awaiting: "等待你批准 — 按 A 同意 / B 拒绝",
  done: "任务完成 ✓",
};

function setStatus(state, text) {
  $("status").dataset.state = state;
  $("status-text").textContent = text ?? STATUS_TEXT[state] ?? state;
}

function replayEntrance() {
  const hud = $("hud");
  hud.classList.remove("enter");
  // force reflow so the animation restarts
  void hud.offsetWidth;
  hud.classList.add("enter");
}

listen("hud-visible", replayEntrance);

listen("pad-connected", (e) => {
  const info = $("pad-info");
  info.dataset.connected = "true";
  $("pad-name").textContent = e.payload.name;
});

listen("pad-disconnected", () => {
  const info = $("pad-info");
  info.dataset.connected = "false";
  $("pad-name").textContent = "未连接手柄";
});

listen("pad-button", (e) => {
  const { button, pressed } = e.payload;
  const el = $(BTN_EL[button] ?? "");
  if (el) el.classList.toggle("pressed", pressed);
});

listen("pad-trigger", (e) => {
  // { trigger: "left"|"right", value: 0..1 }
  if (e.payload.trigger === "left") {
    $("btn-lt").querySelector(".trig-fill").style.width =
      `${Math.round(e.payload.value * 100)}%`;
  }
});

listen("claude-status", (e) => {
  // { state: "working"|"awaiting"|"done"|"idle", detail?: string }
  setStatus(e.payload.state, e.payload.detail);
});

// ── 径向指令轮盘 ──────────────────────────
const DEFAULT_CAPTION = $("caption").innerHTML;

listen("wheel-state", (e) => {
  const wheel = $("wheel");
  if (!e.payload.open) {
    wheel.classList.remove("open");
    wheel.hidden = true;
    return;
  }
  const labels = e.payload.labels;
  const box = $("wheel-labels");
  box.innerHTML = "";
  const n = labels.length;
  labels.forEach((text, i) => {
    const el = document.createElement("div");
    el.className = "wheel-label";
    el.id = `wheel-label-${i}`;
    el.textContent = text;
    // 第 0 扇区在 12 点钟方向，顺时针（与 Rust 侧扇区计算一致）
    const angle = ((i + 0.5) / n) * Math.PI * 2;
    const r = 104;
    el.style.left = `${132 + r * Math.sin(angle)}px`;
    el.style.top = `${132 - r * Math.cos(angle)}px`;
    box.appendChild(el);
  });
  wheel.hidden = false;
  requestAnimationFrame(() => wheel.classList.add("open"));
});

listen("wheel-select", (e) => {
  document
    .querySelectorAll(".wheel-label.selected")
    .forEach((el) => el.classList.remove("selected"));
  if (e.payload.index !== null && e.payload.index !== undefined) {
    $(`wheel-label-${e.payload.index}`)?.classList.add("selected");
  }
});

// ── 语音对讲 ──────────────────────────────
function setCaption(html, voice) {
  const c = $("caption");
  c.innerHTML = html;
  c.classList.toggle("voice", !!voice);
}

listen("voice-state", (e) => {
  if (e.payload.active) {
    setCaption("🎤 听写中… 松开 LT 结束", true);
  }
});

listen("voice-partial", (e) => {
  setCaption(`🎤 ${e.payload.text}`, true);
});

listen("voice-final", (e) => {
  if (e.payload.text) {
    setCaption(`已填入：「${e.payload.text}」 — 按 <b>A</b> 发送`, false);
  } else {
    setCaption(DEFAULT_CAPTION, false);
  }
  setTimeout(() => setCaption(DEFAULT_CAPTION, false), 8000);
});

listen("voice-error", (e) => {
  setCaption(`⚠️ 语音不可用：${e.payload.message}`, false);
  setTimeout(() => setCaption(DEFAULT_CAPTION, false), 6000);
});

replayEntrance();
