// AULA F108Pro Studio – web app. Logic giao thức nằm trong Rust (crates/aula-web → web/pkg).
import init, {
  buildPackets, builtinPresets, GifJob, layoutJson, parseProtocol, perkeyPackets, resolvePreset,
} from "./pkg/aula_web.js";
import { Keyboard } from "./hid.js";
import { createBoard, drawMini, hexToRgb } from "./board.js";

await init();

const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];
const log = (msg) => {
  $("#log").textContent = `${new Date().toLocaleTimeString()}  ${msg}\n` + $("#log").textContent;
};
const store = {
  get: (k, d) => { try { return JSON.parse(localStorage.getItem(k)) ?? d; } catch { return d; } },
  set: (k, v) => localStorage.setItem(k, JSON.stringify(v)),
};
const fail = (e) => log(`Lỗi: ${e.message ?? e}`);

const layout = JSON.parse(layoutJson());
const N = layout.length;
const BLACK = "#000000";
const kb = new Keyboard();
let protocolText = "";
try {
  protocolText = await (await fetch("../protocol/aula-f108.json")).text();
} catch {
  log("Không tải được protocol/aula-f108.json – hãy chạy server ở thư mục gốc dự án (node tools/serve.mjs).");
}

// ---------------------------------------------------------------- kết nối
function showStatus() {
  $("#status").textContent = kb.connected
    ? `${kb.name}${kb.screen ? "" : " (thiếu interface màn hình)"}`
    : "Chưa kết nối";
  $("#connect").textContent = kb.connected ? "Kết nối lại" : "Kết nối bàn phím";
}
$("#connect").onclick = async () => {
  try {
    await kb.connect();
    log("Đã kết nối.");
  } catch (e) {
    fail(e);
  }
  showStatus();
};
kb.reconnect().then(showStatus, () => {});

// ---------------------------------------------------------------- tab
let tab = "effects";
let preview = null; // màu xem thử khi rê chuột trên thư viện
function setTab(t) {
  tab = t;
  $$("[role=tab]").forEach((b) => b.setAttribute("aria-selected", b.dataset.tab === t));
  $$("[data-panel]").forEach((p) => (p.hidden = p.dataset.panel !== t));
  $("#board-wrap").hidden = t === "screen";
  board.setEditable(t === "paint");
  if (t === "library") renderLibrary();
  refreshBoard();
}
$$("[role=tab]").forEach((b) => (b.onclick = () => setTab(b.dataset.tab)));

// ---------------------------------------------------------------- bàn phím lớn
let paint = store.get("aula.paint", Array(N).fill(BLACK));
if (paint.length !== N) paint = Array(N).fill(BLACK);
const undo = [];
let stroke = false;

const board = createBoard($("#board"), layout, {
  onPaint(i, button) {
    if (tab !== "paint") return;
    if (button === 2) { // lấy màu
      $("#brush").value = paint[i];
      return;
    }
    const c = $("#brush").value;
    if (paint[i] === c) return;
    if (!stroke) { undo.push([...paint]); stroke = true; }
    paint[i] = c;
    paintChanged();
  },
});
window.addEventListener("pointerup", () => (stroke = false));

function refreshBoard() {
  if (preview) board.set(preview);
  else if (tab !== "effects") board.set(paint);
}

// ---------------------------------------------------------------- Hiệu ứng (xem trước động)
const hsv = (h) => {
  const f = (n) => { const k = (n + h / 60) % 6; return 255 * (1 - Math.max(0, Math.min(k, 4 - k, 1))); };
  return [f(5), f(3), f(1)];
};
const previewKind = {
  static: "static", breathing: "breathing", pulsating: "breathing", spectrum: "spectrum", off: "off",
  single_on: "reactive", ripples: "reactive", explode: "reactive", launch: "reactive",
};
const pressed = new Map();
window.addEventListener("keydown", (e) => {
  if (tab !== "effects" || e.target.matches("input, textarea, select")) return;
  const label = e.key.length === 1 ? e.key.toUpperCase() : e.code.replace(/Left|Right$/, "");
  layout.forEach((k, i) => { if (k.label.toUpperCase() === label || k.name === e.code) pressed.set(i, performance.now()); });
});
function frame(now) {
  if (tab === "effects" && !preview) {
    const kind = previewKind[$("#effect").value] ?? "wave";
    const colorful = $("#colorful").checked;
    const base = hexToRgb($("#color").value);
    const bright = $("#brightness").value / 5;
    const speed = 0.4 + $("#speed").value * 0.35;
    const t = (now / 1000) * speed;
    board.set(layout.map((k, i) => {
      const kc = colorful ? hsv((k.x * 16) % 360) : base;
      let c = [0, 0, 0];
      if (kind === "static") c = kc;
      else if (kind === "breathing") c = kc.map((v) => v * (0.5 - 0.5 * Math.cos(t * 2)));
      else if (kind === "wave") c = hsv((((k.x + k.w / 2) * 16 - t * 120) % 360 + 360) % 360);
      else if (kind === "spectrum") c = hsv((t * 60) % 360);
      else if (kind === "reactive") {
        const at = pressed.get(i);
        c = kc.map((v) => v * (at ? Math.max(0, 1 - (now - at) / (900 / speed)) : 0));
      }
      return c.map((v) => v * bright);
    }));
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);

$("#apply").onclick = async () => {
  try {
    const cfg = {
      effect: $("#effect").value, color: $("#color").value, colorful: $("#colorful").checked,
      brightness: +$("#brightness").value, speed: +$("#speed").value, direction: 0,
    };
    const p = JSON.parse(parseProtocol(protocolText));
    stopHolding();
    await kb.sendFeatures(buildPackets(protocolText, JSON.stringify(cfg)), p.delay_ms ?? 35);
    log(`Đã áp dụng hiệu ứng ${cfg.effect}.`);
  } catch (e) {
    fail(e);
  }
};

// ---------------------------------------------------------------- Tô màu phím
const SWATCHES = ["#ff2d55", "#ff7a00", "#ffd000", "#33ff66", "#00e5ff", "#2f6bff", "#9b4dff", "#ff4fd8", "#ffffff", "#000000"];
for (const c of SWATCHES) {
  const b = document.createElement("button");
  b.className = "swatch";
  b.style.background = c;
  b.title = c;
  b.onclick = () => ($("#brush").value = c);
  $("#swatches").append(b);
}

/** Chỉ số các phím trong một nhóm (@wasd…), lấy từ Rust để không lặp định nghĩa. */
const groupCache = {};
function groupKeys(g) {
  if (!groupCache[g]) {
    const r = JSON.parse(resolvePreset(JSON.stringify({ name: g, keys: { [g]: "#ffffff" } })));
    groupCache[g] = r.colors.flatMap((c, i) => (c === "#ffffff" ? [i] : []));
  }
  return groupCache[g];
}
$$("[data-fill]").forEach((b) => (b.onclick = () => {
  undo.push([...paint]);
  const f = b.dataset.fill;
  const c = f === "black" ? BLACK : $("#brush").value;
  const ids = f === "all" || f === "black" ? layout.map((_, i) => i) : groupKeys(f);
  ids.forEach((i) => (paint[i] = c));
  paintChanged();
}));
$("#paint-undo").onclick = () => {
  if (undo.length) { paint = undo.pop(); paintChanged(); }
};

let sendTimer = 0;
function paintChanged() {
  store.set("aula.paint", paint);
  refreshBoard();
  if ($("#live").checked && kb.connected) {
    clearTimeout(sendTimer);
    sendTimer = setTimeout(() => sendPaint(false), 60);
  }
}
// Bàn phím chỉ giữ màu từng phím khi được gửi liên tục (phần mềm gốc gửi ~20 lần/giây),
// nên sau khi gửi, trang tiếp tục gửi lại cho tới khi chọn hiệu ứng khác hoặc đóng trang.
let held = null;
let holding = false;
async function sendColors(colors) {
  held = perkeyPackets(JSON.stringify(colors));
  await kb.sendPerkey(held);
  if (!holding) holdLoop();
}
async function holdLoop() {
  holding = true;
  let errors = 0;
  while (held && kb.connected) {
    try {
      await kb.sendPerkey(held);
      errors = 0;
    } catch (e) {
      if (++errors >= 5) { fail(e); held = null; break; } // lỗi lẻ tẻ thì bỏ qua lượt đó
    }
    await new Promise((r) => setTimeout(r, 30));
  }
  holding = false;
}
function stopHolding() {
  held = null;
}
async function sendPaint(verbose = true) {
  try {
    await sendColors(paint);
    if (verbose) log("Đã gửi màu từng phím.");
  } catch (e) {
    fail(e);
  }
}
$("#paint-send").onclick = () => sendPaint();

/** Đổi bảng màu hiện tại thành mẫu: nền = màu phổ biến nhất, chỉ ghi các phím khác nền. */
function paintToPreset(meta) {
  const count = {};
  paint.forEach((c) => (count[c] = (count[c] ?? 0) + 1));
  const bg = Object.entries(count).sort((a, b) => b[1] - a[1])[0][0];
  const keys = {};
  layout.forEach((k, i) => { if (paint[i] !== bg) keys[k.name] = paint[i]; });
  return { ...meta, source: "AULA F108Pro", tags: [], background: { type: "solid", color: bg }, keys };
}
function download(name, obj) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([JSON.stringify(obj, null, 2)], { type: "application/json" }));
  a.download = name;
  a.click();
  URL.revokeObjectURL(a.href);
}
$("#paint-export").onclick = () => download("mau-den.json", paintToPreset({ name: "Mẫu của tôi", category: "Của tôi", description: "" }));
$("#paint-save").onclick = () => {
  $("#cat-list").innerHTML = categories().map((c) => `<option value="${esc(c)}">`).join("");
  $("#save-dialog").showModal();
};
$("#save-dialog").addEventListener("close", () => {
  if ($("#save-dialog").returnValue !== "ok") return;
  const p = paintToPreset({
    name: $("#save-name").value.trim() || "Mẫu không tên",
    category: $("#save-cat").value.trim() || "Của tôi",
    description: $("#save-desc").value.trim(),
  });
  addUserPreset(p);
  log(`Đã lưu "${p.name}" vào nhóm "${p.category}".`);
});

// ---------------------------------------------------------------- Thư viện mẫu
const builtins = JSON.parse(builtinPresets()).map((p) => ({ ...p, id: `b:${p.name}`, builtin: true, added: 0 }));
let user = store.get("aula.user", []);
const favs = new Set(store.get("aula.favs", []));
const CAT_ORDER = ["Gaming", "Làm việc", "Trang trí", "Từ bàn phím khác", "Của tôi"];
let catFilter = "";
const resolved = new Map();

const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const all = () => [...builtins, ...user];
const categories = () => {
  const cs = [...new Set(all().map((p) => p.category || "Khác"))];
  return cs.sort((a, b) => (CAT_ORDER.indexOf(a) + 1 || 99) - (CAT_ORDER.indexOf(b) + 1 || 99) || a.localeCompare(b, "vi"));
};
const strip = ({ id, builtin, added, ...p }) => p;
function resolveP(p) {
  if (!resolved.has(p.id)) resolved.set(p.id, JSON.parse(resolvePreset(JSON.stringify(strip(p)))));
  return resolved.get(p.id);
}
function saveUser() {
  store.set("aula.user", user);
  store.set("aula.favs", [...favs]);
}
function addUserPreset(p) {
  const item = { ...p, id: `u:${Date.now()}:${Math.random().toString(36).slice(2, 6)}`, added: Date.now() };
  user.push(item);
  saveUser();
  if (tab === "library") renderLibrary();
  return item;
}

function renderLibrary() {
  const q = $("#lib-search").value.trim().toLowerCase();
  const sort = $("#lib-sort").value;
  // chip nhóm
  const cats = categories();
  $("#lib-cats").innerHTML = ["", "★", ...cats]
    .map((c) => `<button class="chip" aria-pressed="${c === catFilter}" data-cat="${esc(c)}">${c === "" ? "Tất cả" : c === "★" ? "★ Yêu thích" : esc(c)}</button>`)
    .join("");
  $$("#lib-cats .chip").forEach((b) => (b.onclick = () => { catFilter = b.dataset.cat; renderLibrary(); }));

  let items = all().filter((p) => {
    if (catFilter === "★" && !favs.has(p.id)) return false;
    if (catFilter && catFilter !== "★" && (p.category || "Khác") !== catFilter) return false;
    const hay = [p.name, p.description, p.source, p.category, ...(p.tags ?? [])].join(" ").toLowerCase();
    return !q || hay.includes(q);
  });

  // nhóm hiển thị
  let groups;
  if (sort === "category") {
    const favItems = items.filter((p) => favs.has(p.id));
    groups = [
      ...(favItems.length && catFilter !== "★" ? [["★ Yêu thích", favItems]] : []),
      ...cats.map((c) => [c, items.filter((p) => (p.category || "Khác") === c)]),
    ];
  } else if (sort === "name") {
    groups = [["", [...items].sort((a, b) => a.name.localeCompare(b.name, "vi"))]];
  } else {
    groups = [["", [...items].sort((a, b) => b.added - a.added)]];
  }
  groups = groups.filter(([, xs]) => xs.length);

  $("#lib-list").innerHTML = groups.length
    ? groups.map(([title, xs]) => `
      ${title ? `<h3>${esc(title)} <small>${xs.length}</small></h3>` : ""}
      <div class="cards">${xs.map(card).join("")}</div>`).join("")
    : `<p class="hint">Không có mẫu nào khớp.</p>`;

  $$("#lib-list .card").forEach((el) => {
    const p = all().find((x) => x.id === el.dataset.id);
    const r = resolveP(p);
    drawMini(el.querySelector("canvas"), layout, r.colors);
    el.onmouseenter = () => { preview = r.colors; board.set(preview); };
    el.onmouseleave = () => { preview = null; refreshBoard(); };
    el.querySelector("[data-act=fav]").onclick = () => {
      favs.has(p.id) ? favs.delete(p.id) : favs.add(p.id);
      saveUser(); renderLibrary();
    };
    el.querySelector("[data-act=edit]").onclick = () => {
      undo.push([...paint]);
      paint = [...r.colors];
      store.set("aula.paint", paint);
      preview = null;
      setTab("paint");
      log(`Đã mở "${p.name}" trong trình tô màu.`);
    };
    el.querySelector("[data-act=send]").onclick = async () => {
      try { await sendColors(r.colors); log(`Đã gửi mẫu "${p.name}".`); } catch (e) { fail(e); }
    };
    el.querySelector("[data-act=export]").onclick = () => download(`${p.name}.json`, strip(p));
    el.querySelector("[data-act=move]")?.addEventListener("click", () => {
      const c = prompt(`Chuyển "${p.name}" sang nhóm:`, p.category);
      if (c?.trim()) { p.category = c.trim(); saveUser(); renderLibrary(); }
    });
    el.querySelector("[data-act=del]")?.addEventListener("click", () => {
      if (!confirm(`Xóa mẫu "${p.name}"?`)) return;
      user = user.filter((x) => x.id !== p.id);
      favs.delete(p.id);
      saveUser(); renderLibrary();
    });
  });
}

function card(p) {
  const r = resolveP(p);
  const foreign = p.source && !p.source.startsWith("AULA F108Pro");
  const report = foreign || r.unknown.length
    ? `<p class="report">Khớp ${Object.keys(r.matched).length} tên phím${r.unknown.length ? ` · <span class="warn">không có trên F108Pro: ${esc(r.unknown.join(", "))}</span>` : ""}</p>`
    : "";
  return `
    <article class="card" data-id="${esc(p.id)}">
      <canvas width="270"></canvas>
      <div class="card-head">
        <strong>${esc(p.name)}</strong>
        <button class="icon" data-act="fav" title="Yêu thích" aria-pressed="${favs.has(p.id)}">${favs.has(p.id) ? "★" : "☆"}</button>
      </div>
      <p class="src">${esc(p.source || "")}${p.builtin ? "" : " · của bạn"}</p>
      <p class="desc">${esc(p.description || "")}</p>
      ${report}
      <div class="actions">
        <button data-act="send" class="primary">Gửi</button>
        <button data-act="edit">Sửa</button>
        <button data-act="export">Xuất</button>
        ${p.builtin ? "" : `<button data-act="move">Đổi nhóm</button><button data-act="del">Xóa</button>`}
      </div>
    </article>`;
}

$("#lib-search").oninput = renderLibrary;
$("#lib-sort").onchange = renderLibrary;
$("#lib-import").onchange = async (e) => {
  for (const f of e.target.files) {
    try {
      const data = JSON.parse(await f.text());
      for (const p of Array.isArray(data) ? data : [data]) {
        const r = JSON.parse(resolvePreset(JSON.stringify(p))); // kiểm tra định dạng
        if (!p.category) p.category = p.source && !p.source.startsWith("AULA F108Pro") ? "Từ bàn phím khác" : "Của tôi";
        addUserPreset(p);
        log(`Nhập "${p.name}": khớp ${Object.keys(r.matched).length} tên` +
          (r.unknown.length ? `, không có trên F108Pro: ${r.unknown.join(", ")}` : ""));
      }
    } catch (err) {
      log(`Không đọc được ${f.name}: ${err.message ?? err}`);
    }
  }
  e.target.value = "";
};

// ---------------------------------------------------------------- Màn hình GIF
let gifBytes = null, job = null, origDelays = null, gifTimer = 0;
const ctx = $("#screen-canvas").getContext("2d");

async function loadGif(bytes) {
  gifBytes = bytes;
  clearTimeout(gifTimer);
  $("#gif-info").textContent = "Đang xử lý GIF…";
  await new Promise((r) => setTimeout(r, 20)); // cho giao diện kịp vẽ
  try {
    job?.free();
    job = new GifJob(bytes, $("#gif-fit").value);
    origDelays = Uint32Array.from({ length: job.frameCount }, (_, i) => job.delayMs(i));
    applySpeed();
    $("#drop-hint").hidden = true;
    $("#gif-upload").disabled = false;
    play(0);
  } catch (e) {
    job = null;
    $("#gif-upload").disabled = true;
    $("#gif-info").textContent = `Không đọc được GIF: ${e.message ?? e}`;
  }
}
function applySpeed() {
  const f = +$("#gif-speed").value;
  $("#gif-speed-val").textContent = `${f}×`;
  if (!job) return;
  job.setSpeed(origDelays, f);
  let total = 0;
  for (let i = 0; i < job.frameCount; i++) total += job.delayMs(i);
  const merged = job.sourceFrameCount > job.frameCount ? ` (gộp từ ${job.sourceFrameCount} khung)` : "";
  $("#gif-info").textContent = `${job.frameCount} khung${merged}, dài ${(total / 1000).toFixed(1)} s.`;
}
function play(i) {
  if (!job || tab !== "screen") { gifTimer = setTimeout(() => play(i), 300); return; }
  const rgba = job.frameRgba(i);
  ctx.putImageData(new ImageData(new Uint8ClampedArray(rgba.buffer, rgba.byteOffset, rgba.length), 240, 135), 0, 0);
  gifTimer = setTimeout(() => play((i + 1) % job.frameCount), job.delayMs(i));
}
$("#gif-file").onchange = async (e) => e.target.files[0] && loadGif(new Uint8Array(await e.target.files[0].arrayBuffer()));
$("#gif-fit").onchange = () => gifBytes && loadGif(gifBytes);
$("#gif-speed").oninput = applySpeed;
const drop = $("#drop");
drop.addEventListener("dragover", (e) => { e.preventDefault(); drop.classList.add("over"); });
drop.addEventListener("dragleave", () => drop.classList.remove("over"));
drop.addEventListener("drop", async (e) => {
  e.preventDefault();
  drop.classList.remove("over");
  const f = e.dataTransfer.files[0];
  if (f) loadGif(new Uint8Array(await f.arrayBuffer()));
});
$("#gif-upload").onclick = async () => {
  if (!job) return;
  const btn = $("#gif-upload"), bar = $("#gif-progress");
  btn.disabled = true;
  bar.hidden = false;
  try {
    const payload = job.payload();
    const t0 = performance.now();
    await kb.uploadScreen(job.commands(payload.length, 1), payload, (i, n) => {
      bar.value = (i * 100) / n;
      btn.textContent = `Đang tải ${Math.round((i * 100) / n)}%`;
    });
    log(`Đã tải GIF lên màn hình (${((performance.now() - t0) / 1000).toFixed(0)} s).`);
  } catch (e) {
    fail(e);
  } finally {
    btn.disabled = false;
    btn.textContent = "Tải lên bàn phím";
    bar.hidden = true;
  }
};

setTab("effects");
