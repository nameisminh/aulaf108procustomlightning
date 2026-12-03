//! Màn hình TFT 240×135 của F108Pro: đổi GIF thành dữ liệu tải lên. Xem docs/PROTOCOL.md.
//!
//! Lệnh (Feature report, interface 3): `04 18`, rồi `04 72 SS 00 00 00 00 00 LL HH`
//! (`HHLL` = số khối 4096 byte). Dữ liệu (Output report, interface 2) gồm:
//!   - header 256 byte: [số khung, trễ khung 1, trễ khung 2, …] (đơn vị 2 ms), phần còn lại 0xFF
//!   - từng khung 240×135 điểm RGB565 little-endian, quét theo hàng từ góc trên-trái
//!   - đệm 0xFF cho đủ bội số 4096
//! Sau mỗi khối, bàn phím trả Input report bắt đầu bằng `01 5a 02` trên interface 2.

use crate::Error;

pub const SCREEN_W: u32 = 240;
pub const SCREEN_H: u32 = 135;
pub const MAX_FRAMES: usize = 141;
pub const HEADER_LEN: usize = 256;
pub const CHUNK_LEN: usize = 4096;
pub const FRAME_BYTES: usize = (SCREEN_W * SCREEN_H * 2) as usize;
/// Gói xác nhận bàn phím gửi sau mỗi khối.
pub const CHUNK_ACK: [u8; 3] = [0x01, 0x5a, 0x02];

/// Cách đưa ảnh có tỉ lệ khác vào màn hình 240×135.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Phủ kín, cắt bớt phần thừa
    Cover,
    /// Giữ trọn ảnh, viền đen
    Contain,
    /// Kéo giãn
    Stretch,
}

impl std::str::FromStr for Fit {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Error> {
        match s {
            "cover" => Ok(Fit::Cover),
            "contain" => Ok(Fit::Contain),
            "stretch" => Ok(Fit::Stretch),
            _ => Err(Error::BadToken(format!("fit '{s}' (dùng cover | contain | stretch)"))),
        }
    }
}

/// Một khung đã chuẩn hóa: RGBA 240×135.
#[derive(Debug, Clone)]
pub struct ScreenFrame {
    pub rgba: Vec<u8>,
    pub delay_ms: u32,
}

/// Giải mã GIF, chuẩn hóa về 240×135, tối đa 141 khung (nếu nhiều hơn thì lấy mẫu đều,
/// cộng dồn thời gian để giữ tốc độ tổng).
pub fn frames_from_gif(bytes: &[u8], fit: Fit) -> Result<Vec<ScreenFrame>, Error> {
    Ok(frames_from_gif_counted(bytes, fit)?.0)
}

/// Như [`frames_from_gif`], kèm số khung gốc của GIF (trước khi gộp).
pub fn frames_from_gif_counted(bytes: &[u8], fit: Fit) -> Result<(Vec<ScreenFrame>, usize), Error> {
    use image::{codecs::gif::GifDecoder, AnimationDecoder};
    let dec = GifDecoder::new(std::io::Cursor::new(bytes)).map_err(|e| Error::Image(e.to_string()))?;
    let frames = dec.into_frames().collect_frames().map_err(|e| Error::Image(e.to_string()))?;
    if frames.is_empty() {
        return Err(Error::Image("GIF không có khung nào".into()));
    }

    let total = frames.len();
    let keep = total.min(MAX_FRAMES);
    let mut out: Vec<ScreenFrame> = Vec::with_capacity(keep);
    for (i, f) in frames.into_iter().enumerate() {
        let (n, d) = f.delay().numer_denom_ms();
        let delay = if d == 0 { 100 } else { (n / d).max(10) };
        // khung i thuộc về khung đích (i * keep / total)
        let slot = i * keep / total;
        if slot < out.len() {
            out[slot].delay_ms += delay;
            continue;
        }
        let img = image::DynamicImage::ImageRgba8(f.into_buffer());
        out.push(ScreenFrame { rgba: fit_image(&img, fit), delay_ms: delay });
    }
    Ok((out, total))
}

fn fit_image(img: &image::DynamicImage, fit: Fit) -> Vec<u8> {
    use image::{imageops::FilterType, GenericImageView, RgbaImage};
    let filter = FilterType::Triangle;
    let resized = match fit {
        Fit::Stretch => img.resize_exact(SCREEN_W, SCREEN_H, filter),
        Fit::Cover => img.resize_to_fill(SCREEN_W, SCREEN_H, filter),
        Fit::Contain => {
            let small = img.resize(SCREEN_W, SCREEN_H, filter);
            let mut canvas = RgbaImage::from_pixel(SCREEN_W, SCREEN_H, image::Rgba([0, 0, 0, 255]));
            let (sw, sh) = small.dimensions();
            image::imageops::overlay(
                &mut canvas,
                &small.to_rgba8(),
                ((SCREEN_W - sw) / 2) as i64,
                ((SCREEN_H - sh) / 2) as i64,
            );
            image::DynamicImage::ImageRgba8(canvas)
        }
    };
    resized.to_rgba8().into_raw()
}

/// Ghép dữ liệu tải lên: header + các khung RGB565, đệm 0xFF cho đủ bội số 4096.
pub fn screen_payload(frames: &[ScreenFrame]) -> Result<Vec<u8>, Error> {
    if frames.is_empty() || frames.len() > MAX_FRAMES {
        return Err(Error::Image(format!("cần 1..={MAX_FRAMES} khung, có {}", frames.len())));
    }
    let mut out = vec![0xffu8; HEADER_LEN];
    out[0] = frames.len() as u8;
    for (i, f) in frames.iter().enumerate() {
        out[1 + i] = (f.delay_ms / 2).clamp(1, 255) as u8;
    }
    for f in frames {
        if f.rgba.len() != (SCREEN_W * SCREEN_H * 4) as usize {
            return Err(Error::Image("khung không đúng kích thước 240×135".into()));
        }
        for px in f.rgba.chunks_exact(4) {
            let (r, g, b, a) = (px[0] as u16, px[1] as u16, px[2] as u16, px[3] as u16);
            // trộn với nền đen theo alpha
            let (r, g, b) = (r * a / 255, g * a / 255, b * a / 255);
            let v = ((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3);
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    let padded = out.len().div_ceil(CHUNK_LEN) * CHUNK_LEN;
    out.resize(padded, 0xff);
    Ok(out)
}

/// Hai lệnh Feature (chưa gồm report ID, mỗi gói 64 byte) gửi trước dữ liệu.
/// `slot`: byte thứ 3 của lệnh `04 72`. Phần mềm gốc đã dùng 1 rồi 2 ở hai lần tải liên tiếp,
/// chưa rõ ý nghĩa; cả hai đều được bàn phím nhận.
pub fn screen_commands(payload_len: usize, slot: u8) -> Vec<Vec<u8>> {
    let chunks = (payload_len / CHUNK_LEN) as u16;
    let mut start = vec![0u8; 64];
    start[..2].copy_from_slice(&[0x04, 0x18]);
    let mut upload = vec![0u8; 64];
    upload[..3].copy_from_slice(&[0x04, 0x72, slot]);
    upload[8..10].copy_from_slice(&chunks.to_le_bytes());
    vec![start, upload]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(r: u8, g: u8, b: u8, delay_ms: u32) -> ScreenFrame {
        let rgba = [r, g, b, 255].repeat((SCREEN_W * SCREEN_H) as usize);
        ScreenFrame { rgba, delay_ms }
    }

    /// Khớp lần tải GIF thử nghiệm đã sniff: 4 khung 500 ms (đỏ, xanh lá, xanh dương, ô trắng).
    #[test]
    fn matches_captured_test_gif_upload() {
        let mut corner = solid(0, 0, 0, 500);
        for y in 0..8 {
            for x in 0..16 {
                let i = ((y * SCREEN_W + x) * 4) as usize;
                corner.rgba[i..i + 3].copy_from_slice(&[255, 255, 255]);
            }
        }
        let frames = [solid(255, 0, 0, 500), solid(0, 255, 0, 500), solid(0, 0, 255, 500), corner];
        let p = screen_payload(&frames).unwrap();
        assert_eq!(p.len(), 64 * CHUNK_LEN);
        assert_eq!(&p[..6], &[0x04, 0xfa, 0xfa, 0xfa, 0xfa, 0xff]);
        assert_eq!(&p[HEADER_LEN..HEADER_LEN + 4], &[0x00, 0xf8, 0x00, 0xf8]);
        assert_eq!(&p[HEADER_LEN + FRAME_BYTES..][..2], &[0xe0, 0x07]);
        assert_eq!(&p[HEADER_LEN + 2 * FRAME_BYTES..][..2], &[0x1f, 0x00]);
        let f4 = HEADER_LEN + 3 * FRAME_BYTES;
        assert_eq!(&p[f4..f4 + 2], &[0xff, 0xff]);
        assert_eq!(&p[f4 + 32..f4 + 34], &[0x00, 0x00]);
        assert!(p[HEADER_LEN + 4 * FRAME_BYTES..].iter().all(|&b| b == 0xff));

        let cmds = screen_commands(p.len(), 2);
        assert_eq!(&cmds[0][..2], &[0x04, 0x18]);
        assert_eq!(&cmds[1][..10], &[0x04, 0x72, 0x02, 0, 0, 0, 0, 0, 0x40, 0x00]);
    }

    fn encode_gif(n: usize, w: u32, h: u32, delay_ms: u32) -> Vec<u8> {
        use image::{codecs::gif::GifEncoder, Delay, Frame, RgbaImage};
        let mut buf = Vec::new();
        {
            let mut enc = GifEncoder::new(&mut buf);
            for i in 0..n {
                let c = if i % 2 == 0 { [255, 0, 0, 255] } else { [0, 0, 255, 255] };
                let img = RgbaImage::from_pixel(w, h, image::Rgba(c));
                let d = Delay::from_numer_denom_ms(delay_ms, 1);
                enc.encode_frame(Frame::from_parts(img, 0, 0, d)).unwrap();
            }
        }
        buf
    }

    #[test]
    fn decodes_and_resizes_gif() {
        let frames = frames_from_gif(&encode_gif(2, 480, 270, 100), Fit::Cover).unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].rgba.len(), (SCREEN_W * SCREEN_H * 4) as usize);
        assert_eq!(&frames[0].rgba[..3], &[255, 0, 0]);
        assert_eq!(&frames[1].rgba[..3], &[0, 0, 255]);
        assert_eq!(frames[0].delay_ms, 100);

        // ảnh vuông + contain → có viền đen hai bên
        let f = frames_from_gif(&encode_gif(1, 100, 100, 100), Fit::Contain).unwrap();
        assert_eq!(&f[0].rgba[..3], &[0, 0, 0]);
        let mid = ((67 * SCREEN_W + 120) * 4) as usize;
        assert_eq!(&f[0].rgba[mid..mid + 3], &[255, 0, 0]);
    }

    #[test]
    fn too_many_frames_are_merged_keeping_total_time() {
        let frames = frames_from_gif(&encode_gif(200, 24, 14, 20), Fit::Stretch).unwrap();
        assert_eq!(frames.len(), MAX_FRAMES);
        let total: u32 = frames.iter().map(|f| f.delay_ms).sum();
        assert_eq!(total, 200 * 20);
    }

    #[test]
    fn first_capture_chunk_count() {
        // lần tải 141 khung: phần mềm gốc báo 0x08b7 khối
        let len = (HEADER_LEN + 141 * FRAME_BYTES).div_ceil(CHUNK_LEN) * CHUNK_LEN;
        assert_eq!(&screen_commands(len, 1)[1][8..10], &[0xb7, 0x08]);
    }
}
