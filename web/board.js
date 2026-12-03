// Vẽ bàn phím F108Pro: bản lớn (DOM, tô màu được) và bản nhỏ (canvas, cho thư viện mẫu).

export const hexToRgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
export const rgbToHex = (c) => "#" + c.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("");

/**
 * Bàn phím lớn. `onPaint(id, button)` được gọi khi bấm / kéo qua phím (button 0 = trái, 2 = phải).
 */
export function createBoard(container, layout, { onPaint } = {}) {
  const els = layout.map((k) => {
    const el = document.createElement("button");
    el.type = "button";
    el.className = "key";
    el.textContent = k.label;
    el.title = k.name;
    Object.assign(el.style, {
      left: `calc(var(--u) * ${k.x} + 2px)`,
      top: `calc(var(--u) * ${k.y} + 2px)`,
      width: `calc(var(--u) * ${k.w} - 4px)`,
      height: `calc(var(--u) * ${k.h} - 4px)`,
    });
    container.append(el);
    return el;
  });

  let painting = -1;
  const paint = (e) => {
    const i = els.indexOf(e.target.closest?.(".key"));
    if (i >= 0 && painting >= 0) onPaint?.(i, painting);
  };
  container.addEventListener("pointerdown", (e) => {
    if (!onPaint || !e.target.closest(".key")) return;
    painting = e.button;
    container.setPointerCapture?.(e.pointerId);
    paint(e);
    e.preventDefault();
  });
  container.addEventListener("pointermove", (e) => {
    if (painting < 0) return;
    // khi đã capture con trỏ, e.target là container → tìm phím dưới con trỏ
    const el = document.elementFromPoint(e.clientX, e.clientY);
    paint({ target: el ?? e.target });
  });
  const stop = () => (painting = -1);
  container.addEventListener("pointerup", stop);
  container.addEventListener("pointercancel", stop);
  container.addEventListener("contextmenu", (e) => e.preventDefault());

  return {
    els,
    /** colors: mảng [r,g,b] hoặc "#hex" cho từng phím */
    set(colors) {
      colors.forEach((c, i) => {
        const [r, g, b] = typeof c === "string" ? hexToRgb(c) : c;
        const on = r + g + b > 12;
        els[i].style.setProperty("--led", on ? `rgb(${r | 0},${g | 0},${b | 0})` : "#23252d");
        els[i].style.setProperty("--glow", on ? `rgba(${r | 0},${g | 0},${b | 0},.5)` : "transparent");
      });
    },
    setEditable(on) {
      container.classList.toggle("editable", on);
    },
  };
}

/** Bàn phím nhỏ trên canvas. */
export function drawMini(canvas, layout, colors) {
  const u = canvas.width / 22.5;
  canvas.height = Math.round(u * 6.25);
  const ctx = canvas.getContext("2d");
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  layout.forEach((k, i) => {
    ctx.fillStyle = colors[i];
    ctx.beginPath();
    ctx.roundRect(k.x * u + 1, k.y * u + 1, k.w * u - 2, k.h * u - 2, Math.max(1, u * 0.15));
    ctx.fill();
  });
}
