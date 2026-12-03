//! Layout 104 phím của AULA F108Pro, lấy từ `layouts/rgb-keyboard.xml` trong phần mềm gốc.
//! Đơn vị: 1u = một phím chữ cái. `led` = `light_index` của phần mềm gốc (số LED trong firmware),
//! dùng cho màu từng phím (per-key).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Key {
    /// Thứ tự phím trên layout (0..103)
    pub id: u16,
    /// `light_index` trong phần mềm gốc
    pub led: u8,
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// (nhãn, rộng, cao, led). Nhãn rỗng = khoảng trống.
type Cell = (&'static str, f32, f32, u8);

const fn k(l: &'static str, led: u8) -> Cell {
    (l, 1.0, 1.0, led)
}
const fn w(l: &'static str, w: f32, led: u8) -> Cell {
    (l, w, 1.0, led)
}
const fn tall(l: &'static str, led: u8) -> Cell {
    (l, 1.0, 2.0, led)
}
const fn gap(w: f32) -> Cell {
    ("", w, 1.0, 0)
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
        w("Bksp", 2.0, 103), gap(0.25),
        k("Ins", 116), k("Home", 117), k("PgUp", 118), gap(0.25),
        k("Num", 32), k("/", 33), k("*", 34), k("-", 122),
    ]),
    (2.25, &[
        w("Tab", 1.5, 37), k("Q", 38), k("W", 39), k("E", 40), k("R", 41), k("T", 42),
        k("Y", 43), k("U", 44), k("I", 45), k("O", 46), k("P", 47), k("[", 48), k("]", 49),
        w("\\", 1.5, 67), gap(0.25),
        k("Del", 119), k("End", 120), k("PgDn", 121), gap(0.25),
        k("7", 50), k("8", 51), k("9", 52), tall("+", 123),
    ]),
    (3.25, &[
        w("Caps", 1.75, 55), k("A", 56), k("S", 57), k("D", 58), k("F", 59), k("G", 60),
        k("H", 61), k("J", 62), k("K", 63), k("L", 64), k(";", 65), k("'", 66),
        w("Enter", 2.25, 85), gap(3.5),
        k("4", 68), k("5", 69), k("6", 70),
    ]),
    (4.25, &[
        w("Shift", 2.25, 73), k("Z", 74), k("X", 75), k("C", 76), k("V", 77), k("B", 78),
        k("N", 79), k("M", 80), k(",", 81), k(".", 82), k("/", 83), w("Shift", 2.75, 84),
        gap(1.25), k("↑", 101), gap(1.25),
        k("1", 86), k("2", 87), k("3", 88), tall("Enter", 106),
    ]),
    (5.25, &[
        w("Ctrl", 1.25, 91), w("Win", 1.25, 92), w("Alt", 1.25, 93), w("Space", 6.25, 94),
        w("Alt", 1.25, 95), w("Fn", 1.25, 96), w("Menu", 1.25, 97), w("Ctrl", 1.25, 98),
        gap(0.25), k("←", 99), k("↓", 100), k("→", 102), gap(0.25),
        w("0", 2.0, 104), k(".", 105),
    ]),
];

pub fn f108_layout() -> Vec<Key> {
    let mut keys = Vec::with_capacity(104);
    for (y, row) in ROWS {
        let mut x = 0.0;
        for &(label, cw, ch, led) in row.iter() {
            if !label.is_empty() {
                keys.push(Key { id: keys.len() as u16, led, label, x, y: *y, w: cw, h: ch });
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
    fn has_104_keys_unique_leds_and_fits_width() {
        let keys = f108_layout();
        assert_eq!(keys.len(), 104);
        let mut leds: Vec<u8> = keys.iter().map(|k| k.led).collect();
        leds.sort_unstable();
        leds.dedup();
        assert_eq!(leds.len(), 104, "light_index bị trùng");
        let max_x = keys.iter().map(|k| k.x + k.w).fold(0.0f32, f32::max);
        assert!((max_x - 22.5).abs() < 1e-3, "rộng = {max_x}");
    }
}
