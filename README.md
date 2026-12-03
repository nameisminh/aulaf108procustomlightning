# AULA F108 Lighting

**Dùng ngay trên trình duyệt (Chrome/Edge):** <https://ming-dev.id.vn/aula/>

Dự án điều khiển đèn RGB cho bàn phím **AULA F108**, viết bằng **Rust**, gồm:

- **App desktop** (`aula.exe`, dòng lệnh) — gửi lệnh qua USB HID bằng `hidapi`.
- **Web app** — preview bàn phím 108 phím với hiệu ứng động, gửi lệnh qua **WebHID** (Chrome/Edge).
  Logic dựng gói lệnh là Rust biên dịch sang WebAssembly, dùng chung với bản desktop.

> ✅ Giao thức đèn của **AULA F108Pro (USB)** đã được sniff và kiểm chứng: gói do app tạo khớp từng byte
> với phần mềm gốc (test `f108pro_matches_captured_packets`). Chi tiết ở [docs/PROTOCOL.md](docs/PROTOCOL.md).
> Đã giải mã thêm: **màu từng phím** và **tải GIF lên màn hình 240×135**. Chưa hỗ trợ: dongle 2.4G, Bluetooth.

## Cấu trúc

```
crates/
  aula-core/     màu, layout, gói hiệu ứng, màu từng phím (perkey), GIF màn hình (screen), thư viện mẫu (presets), hoạt ảnh từng phím từ GIF/video (anim)
  aula-desktop/  CLI: list, raw, get-feature, apply, perkey, anim, screen, presets
  aula-web/      wasm-bindgen: buildPackets, perkeyPackets, resolvePreset, GifJob, keyAnimFromGif, AnimBuilder…
web/             index.html, main.js, hid.js, board.js, style.css  (wasm sinh ra ở web/pkg)
presets/         mẫu đèn dựng sẵn (JSON), gồm cả mẫu nhập từ bàn phím khác
protocol/        aula-f108.json – mô tả gói lệnh, sửa không cần biên dịch lại
docs/            hướng dẫn sniff giao thức
```

## Cài đặt (một lần)

1. Cài Rust: tải `rustup-init.exe` từ <https://rustup.rs> (sẽ hỏi cài **Visual Studio Build Tools** — đồng ý, chọn "Desktop development with C++").
2. Cho web app:
   ```powershell
   rustup target add wasm32-unknown-unknown
   ```
   ```powershell
   cargo install wasm-pack
   ```

## Chạy app desktop

```powershell
cargo test
```
```powershell
cargo run -p aula-desktop -- list
```
```powershell
cargo run -p aula-desktop -- apply --effect static --color "#00e5ff"
```
```powershell
cargo run -p aula-desktop -- apply --effect rolling --colorful --speed 4
```

Màu từng phím và màn hình:

```powershell
cargo run -p aula-desktop -- presets
```
```powershell
cargo run -p aula-desktop -- perkey "WASD Gaming" --hold 600
```
```powershell
cargo run -p aula-desktop -- anim hieu-ung.gif --hold 120
```
```powershell
cargo run -p aula-desktop -- screen my.gif --fit cover
```

`perkey` nhận tên mẫu dựng sẵn hoặc đường dẫn file `.json`. Bàn phím chỉ giữ màu từng phím khi được gửi liên tục, nên dùng `--hold <giây>` (web app tự gửi liên tục khi trang còn mở). Nên tắt phần mềm AULA gốc khi dùng để tránh tranh lệnh. `anim` phát một GIF lên đèn từng phím (lặp lại trong `--hold` giây, `--map auto|keys|stretch`). `screen` tự thu nhỏ GIF về 240×135 và gộp còn tối đa 141 khung.

Thêm `--dry-run` để chỉ in gói mà không gửi. Các hiệu ứng: `static`, `single_on`, `single_off`, `glittering`,
`falling`, `colourful`, `breathing`, `spectrum`, `outward`, `scrolling`, `rolling`, `rotating`, `explode`,
`launch`, `ripples`, `flowing`, `pulsating`, `tilt`, `shuttle`, `off`.
Bản release: `cargo build --release` → `target\release\aula.exe`.

## Chạy web app

```powershell
wasm-pack build crates/aula-web --target web --out-dir ../../web/pkg
```

Sau đó chạy web server tĩnh có sẵn (chỉ cần Node.js) từ **thư mục gốc dự án**:

```powershell
node tools/serve.mjs
```

Mở <http://localhost:8080/web/> bằng Chrome hoặc Edge. Các tab:

- **Hiệu ứng** – 20 hiệu ứng của firmware, có xem trước.
- **Tô màu phím** – bấm/kéo để tô, chuột phải lấy màu, tô nhanh theo nhóm (WASD, mũi tên, F1–F12…), hoàn tác, gửi ngay khi tô.
- **Thư viện mẫu** – mẫu dựng sẵn + mẫu của bạn, lọc theo nhóm / yêu thích, tìm kiếm, sắp xếp; rê chuột để xem trước;
  nhập file `.json` (kể cả mẫu của bàn phím khác), xuất, đổi nhóm.
  **Nhập hoạt ảnh (GIF/video)**: GIF hoặc video (mp4/webm) vẽ hiệu ứng đèn trên một bàn phím bất kỳ (60%, 75%, TKL…) được tự
  nhận từng ô phím và ghép sang F108Pro; ảnh không phải bàn phím thì được kéo giãn lên cả bàn phím. Rê chuột để xem chạy, bấm Gửi để phát.
- **Màn hình GIF** – kéo thả GIF, chọn cách khớp khung, chỉnh tốc độ, tải lên (khi kết nối, cho phép cả hai mục 0xFF13 và 0xFF68).

## Định dạng mẫu đèn

```json
{
  "name": "Mẫu của tôi", "category": "Gaming", "source": "Keychron K2 (QMK)",
  "background": { "type": "solid", "color": "#101010" },
  "keys": { "@wasd": "#ff0000", "KC_SPC": "#00ffff", "Key: Escape": "#ffffff", "Num7": "#00ff00" }
}
```

`background.type`: `solid` | `gradient` | `rainbow` (xem các file trong `presets/`). Tên phím chấp nhận tên F108Pro, QMK/VIA `KC_*`,
OpenRGB `Key: …`, Linux `KEY_*`, Windows `VK_*`; nhóm: `@wasd @arrows @frow @numbers @numpad @letters @modifiers @nav @system @symbols`.
Thứ tự áp dụng: nền → nhóm → từng phím. Phím không có trên F108Pro được liệt kê ra để bạn biết.

## Lộ trình

- [x] Sniff giao thức thật, điền `protocol/aula-f108.json`
- [x] Màu từng phím (per-key)
- [x] Tải GIF lên màn hình
- [x] Hoạt ảnh đèn từng phím từ GIF/video
- [ ] Hỗ trợ dongle 2.4G (VID `0x05AC` PID `0x024F`)
- [ ] Giao diện desktop (egui) dùng chung layout với web
- [ ] Hiệu ứng theo nhạc / nhiệt độ CPU (chạy nền trên desktop)
