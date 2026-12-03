# Tìm giao thức đèn của AULA F108 (sniff USB)

> Giao thức đặt hiệu ứng của F108Pro đã giải xong, xem [PROTOCOL.md](PROTOCOL.md). File này để tham khảo
> khi sniff thêm tính năng mới (màu từng phím, dongle 2.4G, màn hình).
>
> Cách đã dùng: chạy `USBPcapCMD.exe -d \\.\USBPcap1 -A --inject-descriptors -o aula.pcap` (cần quyền admin),
> đổi đèn trong phần mềm gốc, rồi lọc bằng
> `tshark -r aula.pcap -Y "usb.device_address == 5 && usbhid.setup.bRequest == 0x09" -T fields -e frame.time_relative -e usbhid.setup.wIndex -e usb.data_fragment`.

AULA không công bố giao thức. Cách làm: để phần mềm gốc của AULA gửi lệnh, ghi lại gói USB,
so sánh các gói khi đổi từng thông số, rồi điền vào `protocol/aula-f108.json`.

## 1. Chuẩn bị

- Phần mềm driver chính hãng của AULA cho F108 (tải từ trang chính thức của AULA).
- [Wireshark](https://www.wireshark.org/) — khi cài, **tick chọn USBPcap**. Khởi động lại máy sau khi cài.
- Bản build của dự án này (`cargo build --release`).

## 2. Tìm VID / PID và interface

```powershell
cargo run -p aula-desktop -- list --all
```

Rút bàn phím ra, chạy lại, xem dòng nào biến mất — đó là F108. Thường bàn phím có nhiều interface:

| usage page | ý nghĩa |
|---|---|
| `0x0001` usage `0x0006` | bàn phím chuẩn (gõ phím) — **không** gửi lệnh đèn vào đây |
| `0x000C` | phím media |
| `0xFF00`–`0xFFFF` | vendor-defined — **lệnh đèn thường đi vào đây** |

Ghi lại VID, PID, usage page của interface vendor-defined.

### Đã biết về F108Pro (12/2026)

Từ `aula list --all`, `aula descriptor` và file cấu hình của phần mềm gốc
(`C:\Program Files (x86)\AULA F108Pro 三模机械键盘\`):

| | |
|---|---|
| USB | VID `0x0C45` PID `0x800A` (chip SONiX) |
| Dongle 2.4G | VID `0x05AC` PID `0x024F`, interface 3 |
| **Kênh lệnh** | interface 3, usage page `0xFF13`: Feature/Input/Output **64 byte**, report ID 0 |
| interface 2 | usage page `0xFF68`: Output 4096 byte — có lẽ để gửi GIF lên màn hình 240×135 |
| interface 1 | usage page `0xFFFF`: Input 3 byte, report ID 5 — có lẽ thông báo |
| Độ sáng / tốc độ | 0..5 (mặc định 5 / 3), hiệu ứng mặc định số 11 |
| Trễ giữa các lệnh | 35 ms (`cmd_delaytime`) |
| LED từng phím | `light_index` trong `layouts\rgb-keyboard.xml` (đã chép vào `crates/aula-core/src/layout.rs`) |

Danh sách hiệu ứng trong phần mềm gốc (thứ tự hiển thị, **mã byte chưa biết**): Static, SingleOn, SingleOff,
Glittering, Falling, Colourful, Breath, Spectrum, Outward, Scrolling, Rolling, Rotating, Explode, Launch,
Ripples, Flowing, Pulsating, Tilt, Shuttle, LED Off.

Trong Wireshark, gói lệnh sẽ là SET_REPORT tới **interface 3** (`wIndex` = 3), dài 64 byte.
Còn thiếu: mã lệnh, mã từng hiệu ứng, vị trí byte màu/độ sáng/tốc độ, checksum (nếu có).

Khi gói dựng bằng `--dry-run` đã khớp từng byte với gói sniff được, đặt `"verified": true` —
trước đó app sẽ không gửi gì tới bàn phím.

## 3. Ghi gói tin

1. Mở Wireshark, chọn interface `USBPcap1` (hoặc 2, 3 — thử cái nào có lưu lượng khi gõ phím).
2. Gõ bộ lọc hiển thị:
   ```
   usb.idVendor == 0xVVVV || usbhid.setup.bRequest == 0x09
   ```
   `bRequest 0x09` = HID **SET_REPORT** — gói lệnh đèn gần như chắc chắn là loại này.
3. Trong phần mềm AULA, **mỗi lần chỉ đổi một thứ** và ghi chú lại:
   - đổi màu tĩnh: đỏ `#ff0000` → xanh lá `#00ff00` → xanh dương `#0000ff`
   - đổi hiệu ứng: tĩnh → thở → sóng → ...
   - đổi độ sáng 0 → 4, tốc độ 0 → 4

## 4. Đọc gói

Với mỗi gói SET_REPORT, xem:

- `wValue`: byte cao `0x03` = **Feature** → `"transport": "feature"`; `0x02` = Output → `"output"`.
  Byte thấp = **report ID** → `"report_id"`.
- `wLength`: tổng độ dài. `report_len` = `wLength` − 1 nếu có report ID ≠ 0, ngược lại = `wLength`.
- Phần **Data fragment**: copy ra dạng hex.

So sánh các gói: byte nào đổi khi bạn đổi màu → đó là `{r} {g} {b}`; byte nào đổi khi đổi hiệu ứng → `{effect}`.
Nếu có byte cuối cứ thay đổi theo mọi thứ khác, thử xem có phải tổng (`{sum8}`) hay XOR (`{xor8}`) của các byte trước không.

Ví dụ (giả định) bạn thấy hai gói khi chọn màu đỏ và xanh lá:

```
08 01 04 02 00 ff 00 00 0e ...
08 01 04 02 00 00 ff 00 0e ...
```

→ template: `"08 {effect} {brightness} {speed} {direction} {r} {g} {b} {sum8}"`.

Nhiều bàn phím cần **vài gói liên tiếp** (ví dụ gói "bắt đầu", gói dữ liệu, gói "lưu").
Cứ ghi tất cả theo đúng thứ tự vào mảng `set_lighting`.

## 5. Thử nghiệm

Gửi đúng một gói đã chụp để xác nhận:

```powershell
cargo run -p aula-desktop -- raw --vid 0xVVVV --pid 0xPPPP --usage-page 0xFF00 --report-id 0 "08 01 04 02 00 ff 00 00 0e"
```

Rồi kiểm tra template bằng `--dry-run` (so với gói đã chụp) trước khi gửi thật:

```powershell
cargo run -p aula-desktop -- apply --effect static --color "#ff0000" --dry-run
```

## An toàn

- Chỉ gửi lại những gói **bạn đã thấy phần mềm gốc gửi**, chỉ thay các byte màu/hiệu ứng.
- **Không** đoán bừa opcode, và tuyệt đối không phát lại gói lúc phần mềm gốc **cập nhật firmware**
  (thường có chữ "update"/"upgrade", hoặc bàn phím ngắt kết nối rồi hiện lại với PID khác — đó là chế độ bootloader).
  Gửi nhầm loại gói đó có thể làm hỏng firmware.
- Nếu bàn phím bị treo đèn lạ: rút ra cắm lại, hoặc dùng phần mềm gốc để reset.
