//! Màu từng phím ("Real-time Lighting" trong phần mềm gốc). Xem docs/PROTOCOL.md.
//!
//! Gói 1: `04 20 00 00 00 00 00 00 08`, sau đó 8 gói × 64 byte = 128 mục `[led, R, G, B]`,
//! theo thứ tự layout; mục thừa để 0. Gửi qua Feature report, interface 3.

use crate::{f108_layout, Rgb};
use std::collections::HashMap;

pub const PERKEY_DATA_PACKETS: usize = 8;
const REPORT_LEN: usize = 64;

/// Phần mềm gốc không bao giờ gửi 0xFF (màu 255 thành 0xFE), nên làm theo cho chắc.
fn clamp(v: u8) -> u8 {
    v.min(0xfe)
}

/// Dựng 9 gói (chưa gồm report ID) từ bảng `led -> màu`. Phím không có trong bảng sẽ tắt.
pub fn perkey_packets(colors: &HashMap<u8, Rgb>) -> Vec<Vec<u8>> {
    let mut header = vec![0u8; REPORT_LEN];
    header[0] = 0x04;
    header[1] = 0x20;
    header[8] = PERKEY_DATA_PACKETS as u8;

    let mut data = Vec::with_capacity(PERKEY_DATA_PACKETS * REPORT_LEN);
    for key in f108_layout() {
        let c = colors.get(&key.led).copied().unwrap_or(Rgb::new(0, 0, 0));
        data.extend_from_slice(&[key.led, clamp(c.r), clamp(c.g), clamp(c.b)]);
    }
    data.resize(PERKEY_DATA_PACKETS * REPORT_LEN, 0);

    std::iter::once(header).chain(data.chunks(REPORT_LEN).map(<[u8]>::to_vec)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Khớp gói chụp được: tất cả đỏ, W (led 0x27) xanh lá, Esc (led 0x01) xanh dương.
    #[test]
    fn matches_captured_stream() {
        let mut colors: HashMap<u8, Rgb> =
            f108_layout().iter().map(|k| (k.led, Rgb::new(255, 0, 0))).collect();
        colors.insert(0x27, Rgb::new(0, 255, 0));
        colors.insert(0x01, Rgb::new(0, 0, 255));
        let p = perkey_packets(&colors);
        assert_eq!(p.len(), 9);
        assert_eq!(&p[0][..9], &[0x04, 0x20, 0, 0, 0, 0, 0, 0, 0x08]);
        assert_eq!(&p[1][..8], &[0x01, 0, 0, 0xfe, 0x02, 0xfe, 0, 0]);
        // gói dữ liệu thứ 3 bắt đầu bằng mục thứ 33 ("76fe0000" = PgUp), mục 39 là W ("2700fe00")
        assert_eq!(&p[3][..4], &[0x76, 0xfe, 0, 0]);
        assert_eq!(&p[3][28..32], &[0x27, 0, 0xfe, 0]);
        // 104 phím × 4 byte = 416 byte; phần còn lại của 512 byte là 0
        assert!(p[7][416 - 6 * 64..].iter().all(|&b| b == 0));
        assert!(p.iter().all(|x| x.len() == 64));
    }
}
