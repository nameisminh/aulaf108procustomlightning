// Web app: preview hiệu ứng + gửi lệnh qua WebHID (Chrome/Edge).
// Phần dựng gói lệnh nằm trong Rust (crates/aula-web) biên dịch ra WebAssembly.
import init, { buildPackets, layoutJson, parseProtocol } from "./pkg/aula_web.js";

const $ = (id) => document.getElementById(id);
const log = (msg) => { $("log").textContent = `${new Date().toLocaleTimeString()}  ${msg}\n` + $("log").textContent; };

let device = null;
const keyEls = [];
const pressed = new Map(); // id phím -> thời điểm nhấn (cho hiệu ứng reactive)

await init();

// ---------- Bàn phím preview ----------
const layout = JSON.parse(layoutJson());
for (const k of layout) {
  const el = document.createElement("div");
  el.className = "key";
  el.textContent = k.label;
  Object.assign(el.style, {
    left: `calc(var(--u) * ${k.x} + 2px)`,
    top: `calc(var(--u) * ${k.y} + 2px)`,
    width: `calc(var(--u) * ${k.w} - 4px)`,
    height: `calc(var(--u) * ${k.h} - 4px)`,
  });
  $("board").append(el);
  keyEls.push({ el, k });
}

// Map phím vật lý của trình duyệt -> nhãn trên layout (đủ dùng cho demo reactive)
const codeToLabel = (e) => {
  const map = { Escape: "Esc", Backspace: "Bksp", Tab: "Tab", CapsLock: "Caps", Enter: "Enter",
    ShiftLeft: "Shift", ShiftRight: "Shift", ControlLeft: "Ctrl", ControlRight: "Ctrl",
    AltLeft: "Alt", AltRight: "Alt", MetaLeft: "Win", Space: "Space", ArrowUp: "↑",
    ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Delete: "Del", Insert: "Ins",
    Home: "Home", End: "End", PageUp: "PgUp", PageDown: "PgDn", ContextMenu: "Menu" };
  if (map[e.code]) return map[e.code];
  if (/^F\d+$/.test(e.code)) return e.code;
  if (e.key.length === 1) return e.key.toUpperCase();
  return null;
};
window.addEventListener("keydown", (e) => {
  if (e.target.tagName === "TEXTAREA") return;
  const label = codeToLabel(e);
  for (const { k } of keyEls) if (k.label === label) pressed.set(k.id, performance.now());
});

// ---------- Hiệu ứng preview ----------
const hexToRgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const hsv = (h, s = 1, v = 1) => {
  const f = (n) => { const k = (n + h / 60) % 6; return v - v * s * Math.max(0, Math.min(k, 4 - k, 1)); };
  return [f(5) * 255, f(3) * 255, f(1) * 255];
};

// Preview gần đúng: gom 20 hiệu ứng của firmware về vài kiểu mô phỏng.
const previewKind = {
  static: "static", breathing: "breathing", pulsating: "breathing", spectrum: "spectrum",
  off: "off", single_on: "reactive", ripples: "reactive", explode: "reactive", launch: "reactive",
};

function frame(now) {
  const effect = previewKind[$("effect").value] ?? "wave";
  const colorful = $("colorful").checked;
  const base = hexToRgb($("color").value);
  const bright = $("brightness").value / 5;
  const speed = 0.4 + $("speed").value * 0.35;
  const t = (now / 1000) * speed;

  for (const { el, k } of keyEls) {
    let c = [0, 0, 0];
    // Ở chế độ nhiều màu, mỗi phím lấy màu theo vị trí thay vì màu đã chọn.
    const keyBase = colorful ? hsv((k.x * 16) % 360) : base;
    switch (effect) {
      case "static": c = keyBase; break;
      case "breathing": { const a = 0.5 - 0.5 * Math.cos(t * 2); c = keyBase.map((v) => v * a); break; }
      case "wave": c = hsv((((k.x + k.w / 2) * 16 - t * 120) % 360 + 360) % 360); break;
      case "spectrum": c = hsv((t * 60) % 360); break;
      case "reactive": {
        const at = pressed.get(k.id);
        const a = at ? Math.max(0, 1 - (now - at) / (900 / speed)) : 0;
        c = keyBase.map((v) => v * a);
        break;
      }
    }
    const [r, g, b] = c.map((v) => Math.round(v * bright));
    const on = r + g + b > 8;
    el.style.setProperty("--led", on ? `rgb(${r},${g},${b})` : "#222");
    el.style.setProperty("--glow", on ? `rgba(${r},${g},${b},.55)` : "transparent");
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);

// ---------- Giao thức ----------
try {
  $("protocol").value = await (await fetch("../protocol/aula-f108.json")).text();
} catch {
  log("Không tải được protocol/aula-f108.json – hãy chạy server ở thư mục gốc dự án.");
}
const protocol = () => JSON.parse(parseProtocol($("protocol").value));

// ---------- WebHID ----------
$("connect").onclick = async () => {
  if (!("hid" in navigator)) return log("Trình duyệt không hỗ trợ WebHID. Dùng Chrome hoặc Edge.");
  try {
    const p = protocol();
    const filter = {};
    if (p.vendor_id != null) filter.vendorId = p.vendor_id;
    if (p.product_id != null) filter.productId = p.product_id;
    if (p.usage_page != null) filter.usagePage = p.usage_page;
    const filters = Object.keys(filter).length ? [filter] : [];
    const devices = await navigator.hid.requestDevice({ filters });
    // Một bàn phím có nhiều interface; ưu tiên đúng usage page trong file giao thức (F108Pro: 0xFF13).
    const want = p.usage_page ?? 0xff00;
    device =
      devices.find((d) => d.collections.some((c) => c.usagePage === want)) ??
      devices.find((d) => d.collections.some((c) => c.usagePage >= 0xff00)) ??
      devices[0];
    if (!device) return log("Chưa chọn thiết bị.");
    if (!device.opened) await device.open();
    const vid = device.vendorId.toString(16).padStart(4, "0");
    const pid = device.productId.toString(16).padStart(4, "0");
    $("status").textContent = `${device.productName} (VID 0x${vid} PID 0x${pid})`;
    log(`Đã kết nối. Collections: ${device.collections.map((c) => "0x" + c.usagePage.toString(16)).join(", ")}`);
  } catch (e) {
    log(`Lỗi kết nối: ${e.message ?? e}`);
  }
};

$("apply").onclick = async () => {
  try {
    const p = protocol();
    const cfg = {
      effect: $("effect").value,
      color: $("color").value,
      brightness: +$("brightness").value,
      speed: +$("speed").value,
      direction: 0,
      colorful: $("colorful").checked,
    };
    const packets = buildPackets($("protocol").value, JSON.stringify(cfg));
    for (const pk of packets) {
      log(`[${p.report_id.toString(16).padStart(2, "0")}] ${[...pk].map((b) => b.toString(16).padStart(2, "0")).join(" ")}`);
    }
    if (!device) return log("Chưa kết nối bàn phím – chỉ hiển thị gói (preview).");
    if (!p.verified) return log('Giao thức chưa xác minh ("verified": false) – không gửi. Xem docs/SNIFFING.md.');
    for (const pk of packets) {
      if (p.transport === "feature") await device.sendFeatureReport(p.report_id, pk);
      else await device.sendReport(p.report_id, pk);
      await new Promise((r) => setTimeout(r, p.delay_ms ?? 0));
    }
    log(`Đã gửi ${packets.length} gói.`);
  } catch (e) {
    log(`Lỗi: ${e.message ?? e}`);
  }
};
