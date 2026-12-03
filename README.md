# AULA F108 Lighting

Dự án điều khiển đèn RGB cho bàn phím **AULA F108**, viết bằng **Rust**, gồm:

- **App desktop** (`aula.exe`, dòng lệnh) — gửi lệnh qua USB HID bằng `hidapi`.
- **Web app** — preview bàn phím 108 phím với hiệu ứng động, gửi lệnh qua **WebHID** (Chrome/Edge).
  Logic dựng gói lệnh là Rust biên dịch sang WebAssembly, dùng chung với bản desktop.

> ✅ Giao thức đèn của **AULA F108Pro (USB)** đã được sniff và kiểm chứng: gói do app tạo khớp từng byte
> với phần mềm gốc (test `f108pro_matches_captured_packets`). Chi tiết ở [docs/PROTOCOL.md](docs/PROTOCOL.md).
> Chưa hỗ trợ: dongle 2.4G, Bluetooth, màu từng phím, màn hình.

## Cấu trúc

```
crates/
  aula-core/     màu, layout 108 phím, template gói lệnh, đọc file giao thức (có unit test)
  aula-desktop/  CLI: list, raw, get-feature, apply
  aula-web/      wasm-bindgen: buildPackets, layoutJson, parseProtocol
web/             index.html, main.js, style.css  (wasm sinh ra ở web/pkg)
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

Mở <http://localhost:8080/web/> bằng Chrome hoặc Edge. Preview chạy ngay cả khi chưa kết nối bàn phím;
ở chế độ "Sáng khi gõ", gõ phím để thấy hiệu ứng.

## Lộ trình

- [x] Sniff giao thức thật, điền `protocol/aula-f108.json`
- [ ] Màu từng phím (per-key): sniff chế độ "Custom Light", dùng `led` (light_index) trong layout
- [ ] Hỗ trợ dongle 2.4G (VID `0x05AC` PID `0x024F`)
- [ ] Giao diện desktop (egui) dùng chung layout với web
- [ ] Hiệu ứng theo nhạc / nhiệt độ CPU (chạy nền trên desktop)
