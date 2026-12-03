//! Hoạt ảnh đèn từng phím từ GIF.
//!
//! Hai cách ánh xạ GIF lên 104 phím của F108Pro:
//! - `Keys`: GIF vẽ một bàn phím (ô phím trên nền tối, như ảnh xem trước hiệu ứng của các hãng).
//!   Tìm từng ô phím trong GIF, xếp thành hàng, rồi ghép mỗi phím F108Pro với ô cùng hàng,
//!   cùng vị trí ngang (tính theo đơn vị phím). Khối chính (rộng 15u) khớp thẳng; cụm Ins/Del
//!   và cụm số được dàn vào phần bên phải khối chính của bàn phím trong GIF (nếu có).
//! - `Stretch`: kéo giãn cả ảnh lên toàn bàn phím, mỗi phím lấy màu trung bình vùng ảnh nằm dưới nó.
//!
//! `Auto` thử `Keys` trước, không nhận ra bàn phím thì dùng `Stretch`.

use crate::{f108_layout, Error, Rgb};
use image::RgbaImage;
use serde::Serialize;

/// Giới hạn số khung giữ lại (GIF dài hơn bị cắt).
pub const MAX_ANIM_FRAMES: usize = 1000;
/// Thời gian tối thiểu mỗi khung; GIF ghi 0 thì dùng 100 ms như trình duyệt.
const MIN_DELAY_MS: u32 = 20;
/// Ít hơn số ô này thì không coi là ảnh bàn phím.
const MIN_KEYS: usize = 30;
const F108_W: f32 = 22.5;
const F108_H: f32 = 6.25;
/// Bề rộng khối chính (Esc…Bksp, Ctrl…RCtrl) của bàn phím chuẩn ANSI.
const MAIN_W: f32 = 15.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MapMode {
    Auto,
    Keys,
    Stretch,
}

impl std::str::FromStr for MapMode {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Error> {
        match s {
            "auto" => Ok(MapMode::Auto),
            "keys" => Ok(MapMode::Keys),
            "stretch" => Ok(MapMode::Stretch),
            _ => Err(Error::BadToken(format!("map '{s}' (dùng auto | keys | stretch)"))),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AnimFrame {
    pub delay_ms: u32,
    /// 104 màu theo thứ tự layout
    pub colors: Vec<Rgb>,
}

#[derive(Debug, Clone, Serialize)]
pub struct KeyAnimation {
    /// Cách đã dùng (`keys` hoặc `stretch`, không bao giờ `auto`)
    pub mode: MapMode,
    /// Số ô phím tìm thấy trong GIF (0 nếu kéo giãn)
    pub source_keys: usize,
    /// Số khung của GIF gốc
    pub source_frames: usize,
    pub frames: Vec<AnimFrame>,
}

/// Hình chữ nhật [x0, x1) × [y0, y1) theo điểm ảnh.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
}

impl Rect {
    fn w(&self) -> u32 {
        self.x1 - self.x0
    }
    fn h(&self) -> u32 {
        self.y1 - self.y0
    }
    /// Phần giữa (bỏ 25% mỗi bên), để không lấy nhầm viền, chữ in hay ánh sáng loang.
    fn inner(&self) -> Rect {
        let (dx, dy) = (self.w() / 4, self.h() / 4);
        Rect { x0: self.x0 + dx, y0: self.y0 + dy, x1: (self.x1 - dx).max(self.x0 + dx + 1), y1: (self.y1 - dy).max(self.y0 + dy + 1) }
    }
}

/// Đọc GIF thành hoạt ảnh 104 phím.
pub fn animation_from_gif(bytes: &[u8], mode: MapMode) -> Result<KeyAnimation, Error> {
    let walk = |visit: &mut dyn FnMut(&RgbaImage, u32)| walk_gif(bytes, visit);
    let mut m: Option<KeyMapper> = None;
    walk(&mut |img, _| {
        let m = m.get_or_insert_with(|| KeyMapper::new(img.width(), img.height()));
        m.scan(img.as_raw());
    })?;
    let mut m = m.ok_or_else(|| Error::Image("GIF không có khung nào".into()))?;
    m.fit(mode)?;
    let n = walk(&mut |img, delay| m.sample(img.as_raw(), delay))?;
    Ok(m.finish(n))
}

/// Duyệt từng khung (ảnh đầy đủ đã ghép, thời gian ms). Trả về số khung của GIF.
fn walk_gif(bytes: &[u8], visit: &mut dyn FnMut(&RgbaImage, u32)) -> Result<usize, Error> {
    use image::{codecs::gif::GifDecoder, AnimationDecoder};
    let dec = GifDecoder::new(std::io::Cursor::new(bytes)).map_err(|e| Error::Image(e.to_string()))?;
    let mut n = 0;
    for f in dec.into_frames() {
        let f = f.map_err(|e| Error::Image(e.to_string()))?;
        if n < MAX_ANIM_FRAMES {
            let (num, den) = f.delay().numer_denom_ms();
            let delay = if den == 0 || num == 0 { 100 } else { num / den };
            visit(f.buffer(), delay.max(MIN_DELAY_MS));
        }
        n += 1;
    }
    Ok(n)
}

/// Dựng hoạt ảnh từ các khung RGBA cùng cỡ, theo hai lượt (dùng được cho GIF và video):
/// 1. [`scan`](Self::scan) mọi khung: điểm nào từng sáng → mặt nạ các ô phím;
/// 2. [`fit`](Self::fit) chọn cách ánh xạ, rồi [`sample`](Self::sample) lại mọi khung để lấy màu.
#[derive(Debug, Clone)]
pub struct KeyMapper {
    w: u32,
    h: u32,
    /// độ sáng cao nhất của từng điểm qua mọi khung
    peak: Vec<u8>,
    regions: Vec<Rect>,
    mode: MapMode,
    source_keys: usize,
    frames: Vec<AnimFrame>,
}

impl KeyMapper {
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            peak: vec![0; (w * h) as usize],
            regions: Vec::new(),
            mode: MapMode::Auto,
            source_keys: 0,
            frames: Vec::new(),
        }
    }

    /// Lượt 1. `rgba`: w × h × 4 byte; khung sai cỡ bị bỏ qua.
    pub fn scan(&mut self, rgba: &[u8]) {
        if rgba.len() != self.peak.len() * 4 {
            return;
        }
        for (m, px) in self.peak.iter_mut().zip(rgba.as_chunks::<4>().0) {
            *m = (*m).max(brightness(px));
        }
    }

    /// Chọn cách ánh xạ. Trả về cách đã dùng (`Keys` hoặc `Stretch`).
    pub fn fit(&mut self, mode: MapMode) -> Result<MapMode, Error> {
        let keys = if mode == MapMode::Stretch { None } else { match_keys(&components(&key_mask(&self.peak, self.w, self.h), self.w, self.h)) };
        (self.regions, self.mode, self.source_keys) = match (keys, mode) {
            (Some((r, n)), _) => (r, MapMode::Keys, n),
            (None, MapMode::Keys) => {
                return Err(Error::Image("không nhận ra ô phím nào trong ảnh; thử cách kéo giãn (stretch)".into()))
            }
            (None, _) => (stretch_regions(self.w, self.h), MapMode::Stretch, 0),
        };
        Ok(self.mode)
    }

    /// Lượt 2: thêm một khung (gọi sau [`fit`](Self::fit)).
    pub fn sample(&mut self, rgba: &[u8], delay_ms: u32) {
        if rgba.len() != self.peak.len() * 4 || self.regions.is_empty() || self.frames.len() >= MAX_ANIM_FRAMES {
            return;
        }
        let colors = self.regions.iter().map(|r| average(rgba, self.w, r.inner())).collect();
        self.frames.push(AnimFrame { delay_ms, colors });
    }

    pub fn finish(self, source_frames: usize) -> KeyAnimation {
        KeyAnimation { mode: self.mode, source_keys: self.source_keys, source_frames, frames: self.frames }
    }
}

/// Kênh màu lớn nhất, đã trộn với nền đen theo alpha.
fn brightness(px: &[u8]) -> u8 {
    (px[0].max(px[1]).max(px[2]) as u32 * px[3] as u32 / 255) as u8
}

/// Điểm thuộc ô phím: từng sáng (> 16) và sáng ít nhất bằng nửa điểm sáng nhất xung quanh.
/// Điều kiện sau giữ lại khe tối giữa các phím khi ảnh bị nhòe (video nén, ảnh thu nhỏ),
/// vì khe chỉ sáng lên một chút so với phím hai bên.
fn key_mask(peak: &[u8], w: u32, h: u32) -> Vec<bool> {
    let (w, h) = (w as usize, h as usize);
    let r = (w.min(h) / 100).max(2);
    // lọc max tách đôi: theo hàng rồi theo cột, cửa sổ (2r+1)²
    let mut rows = vec![0u8; peak.len()];
    for y in 0..h {
        for x in 0..w {
            let line = &peak[y * w + x.saturating_sub(r)..y * w + (x + r + 1).min(w)];
            rows[y * w + x] = *line.iter().max().unwrap_or(&0);
        }
    }
    (0..peak.len())
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let near = (y.saturating_sub(r)..(y + r + 1).min(h)).map(|yy| rows[yy * w + x]).max().unwrap_or(0);
            peak[i] > 16 && peak[i] as u32 * 2 >= near as u32
        })
        .collect()
}

fn average(rgba: &[u8], w: u32, r: Rect) -> Rgb {
    let h = rgba.len() as u32 / 4 / w.max(1);
    let (mut s, mut n) = ([0u64; 3], 0u64);
    for y in r.y0..r.y1.min(h) {
        for x in r.x0..r.x1.min(w) {
            let i = ((y * w + x) * 4) as usize;
            let a = rgba[i + 3] as u64;
            for c in 0..3 {
                s[c] += rgba[i + c] as u64 * a / 255;
            }
            n += 1;
        }
    }
    let n = n.max(1);
    Rgb::new((s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8)
}

/// Vùng ảnh nằm dưới mỗi phím khi kéo giãn ảnh lên toàn bàn phím.
fn stretch_regions(w: u32, h: u32) -> Vec<Rect> {
    let sx = w as f32 / F108_W;
    let sy = h as f32 / F108_H;
    f108_layout()
        .iter()
        .map(|k| {
            let x0 = (k.x * sx) as u32;
            let y0 = (k.y * sy) as u32;
            let x1 = (((k.x + k.w) * sx) as u32).clamp(x0 + 1, w.max(1));
            let y1 = (((k.y + k.h) * sy) as u32).clamp(y0 + 1, h.max(1));
            Rect { x0, y0, x1, y1 }
        })
        .collect()
}

/// Các vùng sáng liền nhau (4 hướng) có dạng gần chữ nhật: ứng viên ô phím.
fn components(mask: &[bool], w: u32, h: u32) -> Vec<Rect> {
    let (wu, hu) = (w as usize, h as usize);
    let min_side = (w.min(h) / 60).max(3);
    let mut seen = vec![false; mask.len()];
    let mut stack = Vec::new();
    let mut out = Vec::new();
    for start in 0..mask.len() {
        if !mask[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let mut r = Rect { x0: u32::MAX, y0: u32::MAX, x1: 0, y1: 0 };
        let mut n = 0u64;
        while let Some(i) = stack.pop() {
            n += 1;
            let (x, y) = (i % wu, i / wu);
            r.x0 = r.x0.min(x as u32);
            r.y0 = r.y0.min(y as u32);
            r.x1 = r.x1.max(x as u32 + 1);
            r.y1 = r.y1.max(y as u32 + 1);
            let mut push = |j: usize| {
                if mask[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                push(i - 1);
            }
            if x + 1 < wu {
                push(i + 1);
            }
            if y > 0 {
                push(i - wu);
            }
            if y + 1 < hu {
                push(i + wu);
            }
        }
        let area = r.w() as u64 * r.h() as u64;
        // đủ lớn, gần chữ nhật (góc bo vẫn đạt), và không phải cả tấm ảnh
        if r.w() >= min_side && r.h() >= min_side && n * 10 >= area * 7 && area * 8 < w as u64 * h as u64 {
            out.push(r);
        }
    }
    out
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

/// Ghép 104 phím F108Pro với các ô phím tìm thấy. Trả về vùng ảnh cho từng phím và số ô.
fn match_keys(rects: &[Rect]) -> Option<(Vec<Rect>, usize)> {
    if rects.len() < MIN_KEYS {
        return None;
    }
    // Chiều cao 1u: trung vị chiều cao ô (phím cao 2u như Num+ không làm lệch trung vị).
    let key_h = median(rects.iter().map(|r| r.h() as f32).collect());
    // Gom hàng theo tâm của 1u trên cùng của ô.
    let mut order: Vec<&Rect> = rects.iter().collect();
    order.sort_by_key(|r| r.y0);
    let mut rows: Vec<(f32, Vec<Rect>)> = Vec::new();
    for r in order {
        let cy = r.y0 as f32 + key_h / 2.0;
        match rows.last_mut() {
            Some((ry, keys)) if (cy - *ry).abs() < key_h / 2.0 => keys.push(*r),
            _ => rows.push((cy, vec![*r])),
        }
    }
    if !(4..=8).contains(&rows.len()) {
        return None;
    }
    // 1u = khoảng cách giữa hai hàng liền nhau (đã gồm khe giữa phím).
    let unit = median(rows.windows(2).map(|p| p[1].0 - p[0].0).collect());
    if unit < key_h * 0.9 || unit > key_h * 1.6 {
        return None;
    }
    let gap = unit - key_h;
    let left = rects.iter().map(|r| r.x0).min()? as f32;
    let to_u = |px: f32| (px - left) / unit;
    let src_w = rects.iter().map(|r| to_u(r.x1 as f32 + gap)).fold(0.0, f32::max);

    let layout = f108_layout();
    let mut f_rows: Vec<f32> = layout.iter().map(|k| k.y).collect();
    f_rows.sort_by(|a, b| a.total_cmp(b));
    f_rows.dedup();

    let regions = layout
        .iter()
        .map(|k| {
            // ghép hàng tính từ dưới lên: bàn phím thiếu hàng F thì hàng F dùng hàng trên cùng
            let from_bottom = f_rows.len() - 1 - f_rows.iter().position(|&y| y == k.y).unwrap_or(0);
            let row = &rows[rows.len().saturating_sub(1 + from_bottom)].1;
            let cx = k.x + k.w / 2.0;
            let sx = if cx < MAIN_W || src_w <= MAIN_W + 0.5 {
                cx.min(src_w)
            } else {
                MAIN_W + (cx - MAIN_W) / (F108_W - MAIN_W) * (src_w - MAIN_W)
            };
            let span = |r: &Rect| (to_u(r.x0 as f32), to_u(r.x1 as f32 + gap));
            *row.iter()
                .find(|r| {
                    let (a, b) = span(r);
                    a <= sx && sx < b
                })
                .or_else(|| {
                    row.iter().min_by(|a, b| {
                        let d = |r: &Rect| (to_u((r.x0 + r.x1) as f32 / 2.0) - sx).abs();
                        d(a).total_cmp(&d(b))
                    })
                })
                .expect("hàng không rỗng")
        })
        .collect();
    Some((regions, rects.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const U: f32 = 20.0;
    const BG: Rgba<u8> = Rgba([0, 0, 0, 255]);

    /// Vẽ chính layout F108Pro: phím i có màu riêng, khe 2px giữa các phím.
    fn draw_f108(color: impl Fn(usize) -> [u8; 3]) -> RgbaImage {
        let mut img = RgbaImage::from_pixel((F108_W * U) as u32 + 10, (F108_H * U) as u32 + 10, BG);
        for (i, k) in f108_layout().iter().enumerate() {
            let [r, g, b] = color(i);
            for y in (k.y * U) as u32 + 6..((k.y + k.h) * U) as u32 + 4 {
                for x in (k.x * U) as u32 + 6..((k.x + k.w) * U) as u32 + 4 {
                    img.put_pixel(x, y, Rgba([r, g, b, 255]));
                }
            }
        }
        img
    }

    fn run(frames: Vec<(RgbaImage, u32)>, mode: MapMode) -> Result<KeyAnimation, Error> {
        let (w, h) = frames[0].0.dimensions();
        let mut m = KeyMapper::new(w, h);
        frames.iter().for_each(|(img, _)| m.scan(img.as_raw()));
        m.fit(mode)?;
        frames.iter().for_each(|(img, d)| m.sample(img.as_raw(), *d));
        Ok(m.finish(frames.len()))
    }

    fn key_color(i: usize) -> [u8; 3] {
        [40 + i as u8 * 2, 200 - i as u8, 90]
    }

    #[test]
    fn keyboard_gif_maps_each_key_to_itself() {
        let a = run(vec![(draw_f108(key_color), 60)], MapMode::Auto).unwrap();
        assert_eq!(a.mode, MapMode::Keys);
        assert_eq!(a.source_keys, 104);
        for (i, c) in a.frames[0].colors.iter().enumerate() {
            let [r, g, b] = key_color(i);
            assert_eq!(*c, Rgb::new(r, g, b), "phím {}", f108_layout()[i].name);
        }
    }

    #[test]
    fn keys_found_from_any_frame() {
        // khung 1 tắt hết, khung 2 mới sáng: vẫn tìm ra ô phím, khung 1 cho màu đen
        let dark = RgbaImage::from_pixel((F108_W * U) as u32 + 10, (F108_H * U) as u32 + 10, BG);
        let a = run(vec![(dark, 50), (draw_f108(key_color), 70)], MapMode::Auto).unwrap();
        assert_eq!(a.mode, MapMode::Keys);
        assert!(a.frames[0].colors.iter().all(|c| *c == Rgb::new(0, 0, 0)));
        assert_eq!(a.frames[1].delay_ms, 70);
    }

    #[test]
    fn blurred_gaps_still_split_keys() {
        // như video nén: khe giữa phím không đen hẳn
        let mut img = draw_f108(|_| [250, 250, 250]);
        img.pixels_mut().filter(|p| p.0[0] == 0).for_each(|p| *p = Rgba([40, 40, 40, 255]));
        let a = run(vec![(img, 50)], MapMode::Auto).unwrap();
        assert_eq!((a.mode, a.source_keys), (MapMode::Keys, 104));
    }

    #[test]
    fn plain_picture_is_stretched() {
        // nửa trái đỏ, nửa phải xanh: Esc đỏ, cụm số xanh
        let img = RgbaImage::from_fn(200, 60, |x, _| if x < 100 { Rgba([255, 0, 0, 255]) } else { Rgba([0, 0, 255, 255]) });
        let a = run(vec![(img, 0)], MapMode::Auto).unwrap();
        assert_eq!(a.mode, MapMode::Stretch);
        let layout = f108_layout();
        let at = |name: &str| a.frames[0].colors[layout.iter().position(|k| k.name == name).unwrap()];
        assert_eq!(at("Esc"), Rgb::new(255, 0, 0));
        assert_eq!(at("Num5"), Rgb::new(0, 0, 255));
        assert_eq!(a.frames[0].delay_ms, 0); // `run` không qua walk_gif nên giữ nguyên
        assert!(run(vec![(RgbaImage::from_pixel(50, 50, BG), 10)], MapMode::Keys).is_err());
    }

    #[test]
    fn decodes_real_gif() {
        use image::codecs::gif::GifEncoder;
        let mut bytes = Vec::new();
        {
            let mut enc = GifEncoder::new(&mut bytes);
            let f = image::Frame::from_parts(draw_f108(|_| [255, 255, 255]), 0, 0, image::Delay::from_numer_denom_ms(80, 1));
            enc.encode_frames([f.clone(), f]).unwrap();
        }
        let a = animation_from_gif(&bytes, MapMode::Auto).unwrap();
        assert_eq!((a.mode, a.source_frames, a.frames.len()), (MapMode::Keys, 2, 2));
        assert_eq!(a.frames[0].delay_ms, 80);
        assert!(a.frames[1].colors.iter().all(|c| *c == Rgb::new(255, 255, 255)));
    }
}
