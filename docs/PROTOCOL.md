# Giao thức đèn AULA F108Pro (USB)

Sniff bằng USBPcap từ phần mềm gốc "AULA F108Pro 三模机械键盘 Driver" Beta 1.0.0.1, firmware 120, ngày 2026-12-03.

## Kênh

- Thiết bị: VID `0x0C45`, PID `0x800A` (SONiX)
- Interface **3**, usage page `0xFF13`
- HID **SET_REPORT Feature**, report ID `0`, **64 byte** (`wValue = 0x0300`, `wIndex = 3`)
- Phần mềm gốc đọc lại (GET_REPORT) sau mỗi gói, và chờ khoảng 35 ms giữa các lệnh

## Đặt hiệu ứng: 4 gói (phần còn lại của 64 byte là `00`)

```
1)  04 18                                   bắt đầu
2)  04 13 00 00 00 00 00 00 01              lệnh "đặt đèn", theo sau là 1 gói dữ liệu
3)  MM RR GG BB 00 00 00 00 CF BR SP DR 00 00 aa 55
4)  04 f0                                   kết thúc / lưu
```

| byte | ý nghĩa |
|---|---|
| `MM` | mã hiệu ứng (bảng dưới) |
| `RR GG BB` | màu |
| `CF` | `01` = nhiều màu (ô "Colorful"), `00` = một màu |
| `BR` | độ sáng 0..5 |
| `SP` | tốc độ 0..5 (giao diện gốc cho chọn từ 1) |
| `DR` | hướng: `00` / `01` |
| `aa 55` | đuôi cố định |

"LED Off" trong phần mềm gốc gửi gói dữ liệu toàn `00` (chỉ có `aa 55` ở cuối).

## Mã hiệu ứng

Mã bằng số thứ tự trong danh sách của phần mềm gốc (Static = 1). **Cả 20 mã đều đã đối chiếu** với gói chụp
từ phần mềm gốc (test `f108pro_matches_captured_packets` và `f108pro_all_effect_codes_match_capture`).

| mã | hiệu ứng | | mã | hiệu ứng |
|---|---|---|---|---|
| 0 | LED Off | | 10 | Scrolling |
| 1 | Static | | 11 | Rolling (mặc định) |
| 2 | SingleOn | | 12 | Rotating |
| 3 | SingleOff | | 13 | Explode |
| 4 | Glittering | | 14 | Launch |
| 5 | Falling | | 15 | Ripples |
| 6 | Colourful | | 16 | Flowing |
| 7 | Breath | | 17 | Pulsating |
| 8 | Spectrum | | 18 | Tilt |
| 9 | Outward | | 19 | Shuttle |

## Gói khác thấy được (không cần cho đèn)

- `04 f5 00 00 00 00 00 00 09` và `04 02`: phần mềm gửi liên tục khi đang mở, có lẽ để hỏi trạng thái hoặc pin.
- `04 28 … 01` rồi `00 01 5a 1a 0c 03 0c 07 0b …aa 55`: gửi một lần lúc mở phần mềm. Có vẻ là đồng bộ
  ngày giờ cho màn hình (`1a 0c 03` = 26-12-03, `0c 07 0b` = 12:07:11).
