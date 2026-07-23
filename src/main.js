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

replayEntrance();
