// AULA F108Pro Studio – web app. Logic giao thức nằm trong Rust (crates/aula-web → web/pkg).
import init, {
  AnimBuilder, buildPackets, builtinPresets, f108Protocol, GifJob, keyAnimFromGif, layoutJson, parseProtocol, perkeyPackets, resolvePreset,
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
const protocolText = f108Protocol();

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
  if (previewAnim) {
    const d = animData(previewAnim.a);
    const i = animIndex(d, now);
    if (i !== previewAnim.i) {
      previewAnim.i = i;
      board.set(d.colors[i]);
      drawMini(previewAnim.canvas, layout, d.colors[i]);
    }
  } else if (tab === "effects" && !preview) {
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
      await kb.sendPerkey(typeof held === "function" ? held() : held);
      errors = 0;
    } catch (e) {
      if (++errors >= 5) { fail(e); held = null; break; } // lỗi lẻ tẻ thì bỏ qua lượt đó
    }
    await new Promise((r) => setTimeout(r, 30));
  }
  holding = false;
}
/** Phát hoạt ảnh: mỗi lượt gửi lấy khung ứng với thời điểm hiện tại, lặp vô hạn. */
async function sendAnim(a) {
  const d = animData(a);
  const packets = d.colors.map((c) => perkeyPackets(JSON.stringify(c)));
  const t0 = performance.now();
  held = () => packets[animIndex(d, performance.now() - t0)];
  await kb.sendPerkey(held());
  if (!holding) holdLoop();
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
const CAT_ORDER = ["Hoạt ảnh", "Gaming", "Làm việc", "Trang trí", "Từ bàn phím khác", "Của tôi"];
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
  try {
    saveUser();
  } catch {
    user.pop();
    throw new Error("bộ nhớ trình duyệt đã đầy, hãy xóa bớt mẫu hoặc hoạt ảnh");
  }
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
    const canvas = el.querySelector("canvas");
    const d = p.frames ? animData(p) : null;
    const r = d ? null : resolveP(p);
    const still = d ? d.colors[d.still] : r.colors;
    drawMini(canvas, layout, still);
    el.onmouseenter = () => {
      if (d) previewAnim = { a: p, canvas, i: -1 };
      else { preview = r.colors; board.set(preview); }
    };
    el.onmouseleave = () => {
      if (d) { previewAnim = null; drawMini(canvas, layout, still); }
      preview = null;
      refreshBoard();
    };
    el.querySelector("[data-act=fav]").onclick = () => {
      favs.has(p.id) ? favs.delete(p.id) : favs.add(p.id);
      saveUser(); renderLibrary();
    };
    el.querySelector("[data-act=edit]")?.addEventListener("click", () => {
      undo.push([...paint]);
      paint = [...r.colors];
      store.set("aula.paint", paint);
      preview = null;
      setTab("paint");
      log(`Đã mở "${p.name}" trong trình tô màu.`);
    });
    el.querySelector("[data-act=send]").onclick = async () => {
      try {
        if (d) { await sendAnim(p); log(`Đang phát hoạt ảnh "${p.name}" (giữ trang này mở).`); }
        else { await sendColors(r.colors); log(`Đã gửi mẫu "${p.name}".`); }
      } catch (e) { fail(e); }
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
  const r = p.frames ? null : resolveP(p);
  const foreign = p.source && !p.source.startsWith("AULA F108Pro");
  const report = p.frames
    ? `<p class="report">${animSummary(p)}</p>`
    : foreign || r.unknown.length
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
        ${p.frames ? "" : `<button data-act="edit">Sửa</button>`}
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
        if (Array.isArray(p.frames)) {
          addUserPreset({ ...p, category: p.category || "Hoạt ảnh" });
          log(`Nhập hoạt ảnh "${p.name}": ${p.frames.length} khung.`);
          continue;
        }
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

// ---------------------------------------------------------------- Hoạt ảnh đèn từng phím (GIF / video)
// Mỗi hoạt ảnh: { frames: [{ d: ms, c: "rrggbb" × 104 }], mode: "keys" | "stretch", sourceKeys }, lưu chung với mẫu.
let previewAnim = null; // { a, canvas, i } khi rê chuột lên thẻ hoạt ảnh
const animCache = new Map();
function animData(a) {
  if (!animCache.has(a.id)) {
    let t = 0;
    const ends = a.frames.map((f) => (t += Math.max(1, f.d)));
    const colors = a.frames.map((f) => f.c.match(/.{6}/g).map((h) => "#" + h));
    // ảnh tĩnh của thẻ: khung nhiều màu nhất (tổng độ bão hòa), dễ nhận ra hơn khung toàn trắng
    const vivid = colors.map((c) => c.reduce((s, h) => {
      const [r, g, b] = hexToRgb(h);
      return s + Math.max(r, g, b) - Math.min(r, g, b);
    }, 0));
    const still = vivid.indexOf(Math.max(...vivid));
    animCache.set(a.id, { colors, ends, total: t, still });
  }
  return animCache.get(a.id);
}
/** Chỉ số khung đang hiện tại thời điểm `ms` (lặp vòng). */
function animIndex(d, ms) {
  const t = ms % d.total;
  let i = 0;
  while (i < d.ends.length - 1 && d.ends[i] <= t) i++;
  return i;
}
function animSummary(p) {
  const total = p.frames.reduce((s, f) => s + f.d, 0);
  return `Hoạt ảnh · ${p.frames.length} khung · ${(total / 1000).toFixed(1)} s · ` +
    (p.mode === "keys" ? `ghép theo ${p.sourceKeys} ô phím` : "kéo giãn cả ảnh");
}

const VIDEO_STEP_MS = 50; // 20 khung/giây, gần nhịp gửi màu từng phím
const MAX_FRAMES = 1000;
const status = (t) => ($("#anim-status").textContent = t);
const tick = () => new Promise((r) => setTimeout(r, 0));

/** Video → hoạt ảnh: trình duyệt giải mã, Rust tìm ô phím và lấy màu (2 lượt tua qua video). */
async function animFromVideo(file, mode) {
  const v = document.createElement("video");
  v.muted = true;
  v.preload = "auto";
  v.src = URL.createObjectURL(file);
  try {
    await new Promise((ok, no) => {
      v.onloadeddata = ok;
      v.onerror = () => no(new Error("trình duyệt không mở được video này"));
    });
    if (!isFinite(v.duration) || !v.videoWidth) throw new Error("không đọc được thời lượng video");
    const step = Math.max(VIDEO_STEP_MS, (v.duration * 1000) / MAX_FRAMES);
    const n = Math.max(1, Math.floor((v.duration * 1000) / step));
    const scale = Math.min(1, 960 / v.videoWidth); // đủ nét để thấy khe giữa phím
    const w = Math.round(v.videoWidth * scale), h = Math.round(v.videoHeight * scale);
    const g = new OffscreenCanvas(w, h).getContext("2d", { willReadFrequently: true });
    const grab = async (i) => {
      v.currentTime = (i * step + 1) / 1000;
      await new Promise((r) => (v.onseeked = r));
      g.drawImage(v, 0, 0, w, h);
      return g.getImageData(0, 0, w, h).data;
    };
    const b = new AnimBuilder(w, h);
    try {
      for (let i = 0; i < n; i++) {
        b.scan(await grab(i));
        if (i % 10 === 0) status(`${file.name}: tìm ô phím ${Math.round((i * 50) / n)}%`);
      }
      b.fit(mode);
      for (let i = 0; i < n; i++) {
        b.sample(await grab(i), Math.round(step));
        if (i % 10 === 0) status(`${file.name}: lấy màu ${50 + Math.round((i * 50) / n)}%`);
      }
      return JSON.parse(b.finish(n));
    } finally {
      b.free();
    }
  } finally {
    URL.revokeObjectURL(v.src);
  }
}

$("#anim-import").onchange = async (e) => {
  const mode = $("#anim-map").value;
  for (const f of e.target.files) {
    try {
      status(`Đang đọc ${f.name}…`);
      await tick();
      const a = f.type === "image/gif" || /\.gif$/i.test(f.name)
        ? JSON.parse(keyAnimFromGif(new Uint8Array(await f.arrayBuffer()), mode))
        : await animFromVideo(f, mode);
      if (!a.frames.length) throw new Error("không có khung nào");
      addUserPreset({
        name: f.name.replace(/\.[^.]+$/, ""), category: "Hoạt ảnh", source: f.name, description: "", tags: [],
        mode: a.mode, sourceKeys: a.sourceKeys, frames: a.frames,
      });
      log(`Nhập hoạt ảnh "${f.name}": ${a.frames.length} khung, ` +
        (a.mode === "keys" ? `ghép theo ${a.sourceKeys} ô phím tìm thấy.` : "kéo giãn cả ảnh (không thấy ô phím)."));
    } catch (err) {
      log(`Không đọc được ${f.name}: ${err.message ?? err}`);
    }
  }
  status("");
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
