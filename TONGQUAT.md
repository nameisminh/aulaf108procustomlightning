# Tổng quan dự án AULA F108Pro Studio

Tài liệu một trang để nắm toàn bộ dự án: làm được gì, cấu trúc ra sao, giao thức thế nào, chạy và đưa lên web như thế nào,
cái gì đã kiểm chứng và cái gì còn chưa xong.

- **Dùng ngay:** <https://ming-dev.id.vn/aula/> (Chrome hoặc Edge trên máy tính, cắm dây USB)
- **Mã nguồn:** <https://github.com/nameisminh/aulaf108procustomlightning>
- **Chi tiết giao thức:** [docs/PROTOCOL.md](docs/PROTOCOL.md) · **Cách sniff USB:** [docs/SNIFFING.md](docs/SNIFFING.md) · **Cách dùng:** [README.md](README.md)

---

## 1. Dự án là gì

Phần mềm thay thế phần mềm gốc của AULA để chỉnh đèn RGB và màn hình của bàn phím **AULA F108Pro**, viết bằng **Rust**:

| Bản | Chạy ở đâu | Gửi lệnh bằng |
|---|---|---|
| **Web app** (AULA F108Pro Studio) | Trình duyệt Chrome/Edge, host tại ming-dev.id.vn/aula | WebHID, logic Rust biên dịch sang WebAssembly |
| **App dòng lệnh** (`aula.exe`) | Windows | `hidapi` |

Hai bản dùng chung một thư viện lõi (`aula-core`), nên gói lệnh gửi đi giống hệt nhau.

## 2. Tính năng

| Tính năng | Web | CLI | Trạng thái |
|---|---|---|---|
| 20 hiệu ứng có sẵn của firmware (màu, độ sáng, tốc độ, nhiều màu) | Tab **Hiệu ứng** | `apply` | ✅ Đã kiểm chứng cả 20 mã trên phím thật |
| Tô màu từng phím (104 phím) | Tab **Tô màu phím**: bấm/kéo, chuột phải lấy màu, tô nhanh theo nhóm, hoàn tác | `perkey --hold <giây>` | ✅ Đã kiểm chứng (thử chỉ bật W → đúng W sáng) |
| Thư viện mẫu đèn: 10 mẫu sẵn, nhóm, yêu thích, tìm, sắp xếp, nhập/xuất JSON | Tab **Thư viện mẫu** | `presets`, `perkey <tên>` | ✅ |
| Nhập mẫu của bàn phím khác (QMK/VIA, OpenRGB, Linux, Windows) | Nút **Nhập mẫu** | `perkey file.json` | ✅ Phím không có trên F108Pro được báo ra |
| Hoạt ảnh đèn từng phím từ GIF/video vẽ trên bàn phím khác (tự nhận ô phím, ghép sang F108Pro; ảnh thường thì kéo giãn) | Nút **Nhập hoạt ảnh** ở Thư viện mẫu | `anim file.gif --hold <giây>` (chỉ GIF) | ✅ CLI đã phát trên phím thật (~10 khung/giây); web chưa thử với phím thật |
| Đưa GIF lên màn hình 240×135 (tự thu nhỏ, gộp khung, chỉnh tốc độ) | Tab **Màn hình GIF** | `screen file.gif` | ✅ CLI đã chạy trên phím thật; web chưa thử với phím thật |
| Dongle 2.4G, Bluetooth | | | ⏳ Chưa làm |

## 3. Cấu trúc thư mục

```
crates/
  aula-core/      thư viện lõi, không phụ thuộc USB (có unit test)
    color.rs        màu "#rrggbb"
    layout.rs       104 phím: vị trí, tên, mã LED (khớp thứ tự của phần mềm gốc)
    protocol.rs     đọc protocol/aula-f108.json, dựng gói hiệu ứng
    template.rs     template hex có biến {effect} {r} {g} {b}…
    perkey.rs       gói màu từng phím
    screen.rs       giải mã GIF, đổi cỡ, RGB565, chia khối 4096 byte
    presets.rs      mẫu đèn, ánh xạ tên phím của bàn phím khác, nhóm @wasd…
    anim.rs         GIF/video → hoạt ảnh 104 phím: tìm ô phím trong ảnh, xếp hàng, ghép theo vị trí
  aula-desktop/   CLI aula.exe (hidapi)
  aula-web/       cầu nối wasm-bindgen cho web
web/              index.html, main.js, hid.js (WebHID), board.js (vẽ bàn phím), style.css; wasm sinh ra ở web/pkg
protocol/         aula-f108.json – mô tả gói lệnh (được đóng gói sẵn vào wasm)
presets/          10 mẫu đèn JSON
tools/            serve.mjs (server thử), build-site.mjs (chép app sang trang cá nhân), make-test-gif.mjs
docs/             PROTOCOL.md, SNIFFING.md
```

## 4. Giao thức (tóm tắt)

USB `VID 0x0C45 PID 0x800A` (SONiX). Hai interface được dùng:

- **Interface 3, usage page `0xFF13`**: lệnh, Feature report ID 0, 64 byte.
- **Interface 2, usage page `0xFF68`**: dữ liệu màn hình, Output report 4096 byte, bàn phím trả Input report `01 5a 02` sau mỗi khối.

| Việc | Chuỗi gói |
|---|---|
| Đặt hiệu ứng | `04 18` → `04 13 … 01` → `MM RR GG BB … CF BR SP DR … aa 55` → `04 f0`, cách nhau 35 ms |
| Màu từng phím | `04 02` + đọc lại → `04 20 … 08` + đọc lại → 8 gói `[led, R, G, B] × 16`. **Phải gửi lặp lại liên tục** (~20 lần/giây) thì màu mới hiện |
| GIF màn hình | `04 18` + đọc lại → `04 72 SLOT … LL HH` + đọc lại → các khối 4096 byte trên `0xFF68`, chờ `01 5a 02` sau mỗi khối |

Dữ liệu GIF: header 256 byte `[số khung, delay…]` (đơn vị 2 ms), rồi từng khung RGB565 little-endian 240×135, đệm `ff`. Tối đa 141 khung.

Cách tìm ra: ghi gói USB bằng USBPcap trong lúc dùng phần mềm gốc, lọc bằng tshark, so từng byte. Các gói app tạo ra được
unit test so khớp từng byte với gói đã chụp.

## 5. Chạy thử

```powershell
cargo test --workspace
```
```powershell
cargo run -p aula-desktop -- apply --effect rolling --colorful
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

Web app trên máy:

```powershell
wasm-pack build crates/aula-web --target web --out-dir ../../web/pkg
```
```powershell
node tools/serve.mjs
```

Rồi mở <http://localhost:8080/web/>.

## 6. Đưa lên ming-dev.id.vn

Trang cá nhân nằm ở repo `steamapikey` (Cloudflare Pages, tự deploy khi push lên `main`). App nằm ở thư mục `aula/` của repo đó.

1. Build wasm (lệnh ở mục 5).
2. Chép app sang trang:
   ```powershell
   node tools/build-site.mjs ../steamapikey/aula
   ```
3. Commit và push repo `steamapikey`. Khoảng 30 giây sau trang thật cập nhật.

Trên trang chủ, thẻ giới thiệu nằm trong mục **Dự án** (`#app` trong `index.html`), có nút "Mở AULA Studio" và "Mã nguồn".
`sw.js` của trang bỏ qua đường dẫn `/aula/` để service worker không ghi đè bản lưu offline của trang chủ.

## 7. Lưu ý khi dùng

- **Tắt phần mềm AULA gốc** (`DeviceDriver.exe`) khi dùng app này. Nó liên tục gửi lệnh cho bàn phím nên có thể chen vào lệnh và ghi đè màu.
- **Hoạt ảnh từng phím** chạy bằng cách gửi màu liên tục, nên tốc độ thật khoảng 10–20 khung/giây; GIF nhanh hơn sẽ bị bỏ bớt khung (vẫn đúng thời lượng). Cụm Ins/Del và cụm số lấy màu từ phần bên phải khối chính của bàn phím trong ảnh.
- **Màu từng phím chỉ giữ khi app còn chạy.** Đóng trang hoặc dừng lệnh là bàn phím quay về hiệu ứng thường; áp dụng một hiệu ứng cũng dừng màu từng phím.
- Khi kết nối trên web, **cho phép cả hai mục** trong hộp chọn thiết bị (lệnh `0xFF13` và màn hình `0xFF68`), nếu không sẽ không tải được GIF.
- Ánh sáng loang qua khe phím nên nhìn nghiêng có thể tưởng màu bị lệch một hàng; thứ tự LED đã đối chiếu khớp phần mềm gốc ở cả 104 phím.

## 8. Còn chưa biết / chưa xong

- Ý nghĩa byte `SLOT` khi tải GIF (phần mềm gốc lúc dùng 1, lúc dùng 2; app dùng 1).
- Web app chưa thử gửi lệnh với phím thật (CLI đã thử tất cả).
- Chưa hỗ trợ dongle 2.4G (`05AC:024F`) và Bluetooth.

## 9. Hướng tiếp theo

- **Trình sửa GIF** trong tab Màn hình GIF: cắt vùng, cắt khung đầu/cuối, chạy ngược, chỉnh sáng/màu, thêm chữ.
- **Thư viện GIF riêng** lưu trong trình duyệt (không đưa lên mạng) và vài GIF mẫu tự tạo.
  GIF của người khác (ví dụ thư viện cộng đồng của Hoàng Phúc Keyboard) chỉ nên tải về dùng riêng, không đăng lại lên trang công khai khi chưa được phép.
- App nền cho Windows (khay hệ thống, tự chạy khi mở máy) để giữ màu từng phím mà không cần mở trình duyệt.
- Đèn theo nhạc, theo nhiệt độ CPU; hỗ trợ dongle 2.4G.

## 10. Lịch sử chính

| Commit | Nội dung |
|---|---|
| `bf19483` | Khởi tạo: CLI + web app WebHID |
| `8bf5b7a` | Kiểm chứng cả 20 mã hiệu ứng với gói USB chụp được |
| `01173b4` | Tô màu từng phím, đưa GIF lên màn hình, thư viện mẫu |
| `b092246` | Sửa màu từng phím: bắt tay + gửi liên tục (đã kiểm chứng trên phím thật) |
| `68de240` | Giao diện theo phong cách ming-dev.id.vn |
| `a354253` | Đóng gói app để host trên trang cá nhân |
