//! Layout 104 phím của AULA F108Pro, lấy từ `layouts/rgb-keyboard.xml` trong phần mềm gốc.
//! Đơn vị: 1u = một phím chữ cái. `led` = `light_index` của phần mềm gốc (số LED trong firmware).
//! `name` là tên duy nhất của phím, dùng cho thư viện mẫu (xem `presets.rs`).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Key {
    /// Thứ tự phím trên layout (0..103), cũng là thứ tự phần mềm gốc gửi màu từng phím
    pub id: u16,
    /// `light_index` trong phần mềm gốc
    pub led: u8,
    /// Tên duy nhất, ví dụ "LShift", "Num7", "W"
    pub name: &'static str,
    /// Chữ in trên phím (có thể trùng, ví dụ hai phím "Shift")
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// (nhãn, tên, rộng, cao, led). Nhãn rỗng = khoảng trống.
type Cell = (&'static str, &'static str, f32, f32, u8);

/// Phím 1u, tên = nhãn
const fn k(l: &'static str, led: u8) -> Cell {
    (l, l, 1.0, 1.0, led)
}
/// Phím 1u có tên riêng
const fn kn(l: &'static str, name: &'static str, led: u8) -> Cell {
    (l, name, 1.0, 1.0, led)
}
const fn w(l: &'static str, name: &'static str, w: f32, led: u8) -> Cell {
    (l, name, w, 1.0, led)
}
const fn tall(l: &'static str, name: &'static str, led: u8) -> Cell {
    (l, name, 1.0, 2.0, led)
}
const fn gap(w: f32) -> Cell {
    ("", "", w, 1.0, 0)
}

const ROWS: &[(f32, &[Cell])] = &[
    (0.0, &[
        k("Esc", 1), gap(1.0), k("F1", 2), k("F2", 3), k("F3", 4), k("F4", 5), gap(0.5),
        k("F5", 6), k("F6", 7), k("F7", 8), k("F8", 9), gap(0.5),
        k("F9", 10), k("F10", 11), k("F11", 12), k("F12", 13), gap(0.25),
        k("PrtSc", 112), k("ScrLk", 113), k("Pause", 115),
    ]),
    (1.25, &[
        k("`", 19), k("1", 20), k("2", 21), k("3", 22), k("4", 23), k("5", 24), k("6", 25),
        k("7", 26), k("8", 27), k("9", 28), k("0", 29), k("-", 30), k("=", 31),
        w("Bksp", "Bksp", 2.0, 103), gap(0.25),
        k("Ins", 116), k("Home", 117), k("PgUp", 118), gap(0.25),
        kn("Num", "NumLock", 32), kn("/", "NumSlash", 33), kn("*", "NumStar", 34), kn("-", "NumMinus", 122),
    ]),
    (2.25, &[
        w("Tab", "Tab", 1.5, 37), k("Q", 38), k("W", 39), k("E", 40), k("R", 41), k("T", 42),
        k("Y", 43), k("U", 44), k("I", 45), k("O", 46), k("P", 47), k("[", 48), k("]", 49),
        w("\\", "\\", 1.5, 67), gap(0.25),
        k("Del", 119), k("End", 120), k("PgDn", 121), gap(0.25),
        kn("7", "Num7", 50), kn("8", "Num8", 51), kn("9", "Num9", 52), tall("+", "NumPlus", 123),
    ]),
    (3.25, &[
        w("Caps", "Caps", 1.75, 55), k("A", 56), k("S", 57), k("D", 58), k("F", 59), k("G", 60),
        k("H", 61), k("J", 62), k("K", 63), k("L", 64), k(";", 65), k("'", 66),
        w("Enter", "Enter", 2.25, 85), gap(3.5),
        kn("4", "Num4", 68), kn("5", "Num5", 69), kn("6", "Num6", 70),
    ]),
    (4.25, &[
        w("Shift", "LShift", 2.25, 73), k("Z", 74), k("X", 75), k("C", 76), k("V", 77), k("B", 78),
        k("N", 79), k("M", 80), k(",", 81), k(".", 82), k("/", 83), w("Shift", "RShift", 2.75, 84),
        gap(1.25), kn("↑", "Up", 101), gap(1.25),
        kn("1", "Num1", 86), kn("2", "Num2", 87), kn("3", "Num3", 88), tall("Enter", "NumEnter", 106),
    ]),
    (5.25, &[
        w("Ctrl", "LCtrl", 1.25, 91), w("Win", "Win", 1.25, 92), w("Alt", "LAlt", 1.25, 93),
        w("Space", "Space", 6.25, 94), w("Alt", "RAlt", 1.25, 95), w("Fn", "Fn", 1.25, 96),
        w("Menu", "Menu", 1.25, 97), w("Ctrl", "RCtrl", 1.25, 98), gap(0.25),
        kn("←", "Left", 99), kn("↓", "Down", 100), kn("→", "Right", 102), gap(0.25),
        w("0", "Num0", 2.0, 104), kn(".", "NumDot", 105),
    ]),
];

pub fn f108_layout() -> Vec<Key> {
    let mut keys = Vec::with_capacity(104);
    for (y, row) in ROWS {
        let mut x = 0.0;
        for &(label, name, cw, ch, led) in row.iter() {
            if !label.is_empty() {
                keys.push(Key { id: keys.len() as u16, led, name, label, x, y: *y, w: cw, h: ch });
            }
            x += cw;
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_104_keys_unique_leds_names_and_fits_width() {
        let keys = f108_layout();
        assert_eq!(keys.len(), 104);
        let mut leds: Vec<u8> = keys.iter().map(|k| k.led).collect();
        leds.sort_unstable();
        leds.dedup();
        assert_eq!(leds.len(), 104, "light_index bị trùng");
        let mut names: Vec<&str> = keys.iter().map(|k| k.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 104, "tên phím bị trùng");
        let max_x = keys.iter().map(|k| k.x + k.w).fold(0.0f32, f32::max);
        assert!((max_x - 22.5).abs() < 1e-3, "rộng = {max_x}");
    }

    /// Thứ tự LED theo layout phải khớp thứ tự phần mềm gốc gửi trong gói màu từng phím (sniff 12/2026).
    #[test]
    fn led_order_matches_captured_perkey_stream() {
        let captured: [u8; 24] = [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x70, 0x71,
            0x73, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a,
        ];
        let leds: Vec<u8> = f108_layout().iter().take(24).map(|k| k.led).collect();
        assert_eq!(leds, captured);
    }
}
