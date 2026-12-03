//! Thư viện mẫu đèn từng phím.
//!
//! Một mẫu là file JSON:
//! ```json
//! {
//!   "name": "WASD Gaming",
//!   "category": "Gaming",
//!   "description": "…",
//!   "source": "AULA F108Pro",            // bàn phím gốc của mẫu
//!   "tags": ["fps"],
//!   "background": { "type": "gradient", "from": "#000000", "to": "#202040", "direction": "horizontal" },
//!   "keys": { "@wasd": "#ff0000", "Space": "#ff8800", "KC_LSFT": "#ff8800" }
//! }
//! ```
//! Tên phím được chuẩn hóa nên dùng được tên của bàn phím/phần mềm khác:
//! tên F108Pro ("LShift", "Num7"), QMK/VIA ("KC_LSFT", "KC_P7"), OpenRGB ("Key: Left Shift"),
//! Linux ("KEY_LEFTSHIFT")… Tên bắt đầu bằng `@` là nhóm phím (xem [`GROUPS`]).
//! Thứ tự áp dụng: nền → nhóm → từng phím (cụ thể hơn thì thắng).

use crate::{f108_layout, Error, Key, Rgb};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Horizontal,
    Vertical,
    Diagonal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Background {
    Solid { color: Rgb },
    Gradient { from: Rgb, to: Rgb, #[serde(default)] direction: Direction },
    Rainbow { #[serde(default)] direction: Direction },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub background: Option<Background>,
    #[serde(default)]
    pub keys: BTreeMap<String, Rgb>,
}

impl Preset {
    pub fn from_json(s: &str) -> Result<Self, Error> {
        Ok(serde_json::from_str(s)?)
    }
}

/// Kết quả áp mẫu lên F108Pro.
#[derive(Debug, Clone, Serialize)]
pub struct Resolved {
    /// Màu của từng phím, theo thứ tự layout (id 0..103)
    pub colors: Vec<Rgb>,
    /// Tên trong mẫu → tên phím F108Pro đã khớp
    pub matched: BTreeMap<String, String>,
    /// Tên trong mẫu không có trên F108Pro (ví dụ phím media của bàn phím khác)
    pub unknown: Vec<String>,
}

/// Nhóm phím dùng được trong mẫu với tiền tố `@`.
pub const GROUPS: &[(&str, &[&str])] = &[
    ("wasd", &["W", "A", "S", "D"]),
    ("arrows", &["Up", "Down", "Left", "Right"]),
    ("frow", &["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"]),
    ("numbers", &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]),
    ("numpad", &[
        "NumLock", "NumSlash", "NumStar", "NumMinus", "Num7", "Num8", "Num9", "NumPlus", "Num4",
        "Num5", "Num6", "Num1", "Num2", "Num3", "NumEnter", "Num0", "NumDot",
    ]),
    ("letters", &[
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R",
        "S", "T", "U", "V", "W", "X", "Y", "Z",
    ]),
    ("modifiers", &[
        "LShift", "RShift", "LCtrl", "RCtrl", "LAlt", "RAlt", "Win", "Fn", "Menu", "Caps", "Tab",
    ]),
    ("nav", &["Ins", "Home", "PgUp", "Del", "End", "PgDn"]),
    ("system", &["Esc", "PrtSc", "ScrLk", "Pause"]),
    ("symbols", &["`", "-", "=", "[", "]", "\\", ";", "'", ",", ".", "/"]),
];

/// Chuẩn hóa tên: bỏ tiền tố (KC_, KEY_, VK_, "Key:"), viết hoa, bỏ khoảng trắng và gạch.
fn normalize(raw: &str) -> String {
    let t = raw.trim();
    if t.chars().count() == 1 {
        return t.to_uppercase();
    }
    let up = t.to_uppercase();
    let mut s = up.as_str();
    for p in ["KEY:", "KC_", "KEY_", "VK_"] {
        if let Some(rest) = s.strip_prefix(p) {
            s = rest.trim();
        }
    }
    if s.chars().count() == 1 {
        return s.to_string();
    }
    s.chars().filter(|c| !matches!(c, ' ' | '_' | '-')).collect()
}

/// Bí danh (đã chuẩn hóa) → tên phím F108Pro.
const ALIASES: &[(&str, &str)] = &[
    ("ESCAPE", "Esc"), ("BACKSPACE", "Bksp"), ("BSPC", "Bksp"), ("BKSP", "Bksp"),
    ("RETURN", "Enter"), ("ENT", "Enter"), ("SHIFT", "LShift"), ("LSFT", "LShift"),
    ("LEFTSHIFT", "LShift"), ("RSFT", "RShift"), ("RIGHTSHIFT", "RShift"), ("CTRL", "LCtrl"),
    ("LCTL", "LCtrl"), ("LCONTROL", "LCtrl"), ("LEFTCTRL", "LCtrl"), ("LEFTCONTROL", "LCtrl"),
    ("RCTL", "RCtrl"), ("RCONTROL", "RCtrl"), ("RIGHTCTRL", "RCtrl"), ("RIGHTCONTROL", "RCtrl"),
    ("ALT", "LAlt"), ("LEFTALT", "LAlt"), ("RIGHTALT", "RAlt"), ("ALTGR", "RAlt"),
    ("LGUI", "Win"), ("LWIN", "Win"), ("WINDOWS", "Win"), ("LEFTWINDOWS", "Win"), ("META", "Win"),
    ("LEFTMETA", "Win"), ("SUPER", "Win"), ("GUI", "Win"), ("APP", "Menu"), ("APPS", "Menu"),
    ("COMPOSE", "Menu"), ("CONTEXTMENU", "Menu"), ("SPC", "Space"), ("SPACEBAR", "Space"),
    ("CAPSLOCK", "Caps"), ("CAPS", "Caps"), ("GRAVE", "`"), ("GRV", "`"), ("TILDE", "`"),
    ("BACKTICK", "`"), ("MINUS", "-"), ("MINS", "-"), ("EQUAL", "="), ("EQL", "="),
    ("EQUALS", "="), ("LBRC", "["), ("LBRACKET", "["), ("LEFTBRACKET", "["), ("LEFTBRACE", "["),
    ("RBRC", "]"), ("RBRACKET", "]"), ("RIGHTBRACKET", "]"), ("RIGHTBRACE", "]"),
    ("BSLS", "\\"), ("BACKSLASH", "\\"), ("SCLN", ";"), ("SEMICOLON", ";"), ("QUOT", "'"),
    ("QUOTE", "'"), ("APOSTROPHE", "'"), ("COMM", ","), ("COMMA", ","), ("DOT", "."),
    ("PERIOD", "."), ("SLSH", "/"), ("SLASH", "/"), ("FORWARDSLASH", "/"),
    ("PSCR", "PrtSc"), ("PRINT", "PrtSc"), ("PRINTSCREEN", "PrtSc"), ("SYSRQ", "PrtSc"),
    ("SLCK", "ScrLk"), ("SCRL", "ScrLk"), ("SCROLLLOCK", "ScrLk"), ("PAUS", "Pause"),
    ("BREAK", "Pause"), ("PAUSEBREAK", "Pause"), ("INS", "Ins"), ("INSERT", "Ins"),
    ("PGUP", "PgUp"), ("PAGEUP", "PgUp"), ("DEL", "Del"), ("DELETE", "Del"), ("PGDN", "PgDn"),
    ("PAGEDOWN", "PgDn"), ("UPARROW", "Up"), ("DOWNARROW", "Down"), ("LEFTARROW", "Left"),
    ("RIGHTARROW", "Right"), ("NLCK", "NumLock"), ("NUM", "NumLock"), ("NUMLOCK", "NumLock"),
    ("PSLS", "NumSlash"), ("KPSLASH", "NumSlash"), ("NUMPADSLASH", "NumSlash"),
    ("NUMPADDIVIDE", "NumSlash"), ("PAST", "NumStar"), ("KPASTERISK", "NumStar"),
    ("NUMPADMULTIPLY", "NumStar"), ("NUMPADASTERISK", "NumStar"), ("PMNS", "NumMinus"),
    ("KPMINUS", "NumMinus"), ("NUMPADMINUS", "NumMinus"), ("NUMPADSUBTRACT", "NumMinus"),
    ("PPLS", "NumPlus"), ("KPPLUS", "NumPlus"), ("NUMPADPLUS", "NumPlus"), ("NUMPADADD", "NumPlus"),
    ("PENT", "NumEnter"), ("KPENTER", "NumEnter"), ("NUMPADENTER", "NumEnter"),
    ("PDOT", "NumDot"), ("KPDOT", "NumDot"), ("NUMPADPERIOD", "NumDot"),
    ("NUMPADDECIMAL", "NumDot"), ("NUMPADDOT", "NumDot"), ("NUMPAD.", "NumDot"),
    ("NUMPAD/", "NumSlash"), ("NUMPAD*", "NumStar"), ("NUMPAD+", "NumPlus"),
    ("RGHT", "Right"), ("RIGHTARROW", "Right"),
];

/// Tìm phím F108Pro theo tên bất kỳ (đã hỗ trợ bí danh). Trả về id trong layout.
pub fn find_key(layout: &[Key], raw: &str) -> Option<usize> {
    // OpenRGB: "Number Pad 7" → NUMPAD7
    let n = normalize(raw).replacen("NUMBERPAD", "NUMPAD", 1);
    if let Some(i) = layout.iter().position(|k| normalize(k.name) == n) {
        return Some(i);
    }
    // NUMPAD7 / KP7 / P7 / NUM7
    for p in ["NUMPAD", "KP", "P", "NUM"] {
        if let Some(d) = n.strip_prefix(p) {
            if d.len() == 1 && d.chars().all(|c| c.is_ascii_digit()) {
                return layout.iter().position(|k| k.name == format!("Num{d}"));
            }
        }
    }
    // 1..0 kiểu "N1" hoặc "DIGIT1"
    if let Some(d) = n.strip_prefix("DIGIT").or_else(|| n.strip_prefix('N').filter(|d| d.len() == 1)) {
        if d.len() == 1 {
            return layout.iter().position(|k| k.name == d);
        }
    }
    let target = ALIASES.iter().find(|(a, _)| *a == n).map(|(_, t)| *t)?;
    layout.iter().position(|k| k.name == target)
}

fn hue(h: f32) -> Rgb {
    let f = |n: f32| {
        let k = (n + h / 60.0) % 6.0;
        let v = 1.0 - (k.min(4.0 - k).clamp(0.0, 1.0));
        (v * 255.0).round() as u8
    };
    Rgb::new(f(5.0), f(3.0), f(1.0))
}

fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Rgb::new(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b))
}

/// Vị trí 0..1 của phím theo hướng.
fn position(k: &Key, d: Direction) -> f32 {
    let x = (k.x + k.w / 2.0) / 22.5;
    let y = (k.y + k.h / 2.0) / 6.25;
    match d {
        Direction::Horizontal => x,
        Direction::Vertical => y,
        Direction::Diagonal => (x * 22.5 + y * 6.25) / (22.5 + 6.25),
    }
}

/// Áp mẫu lên layout F108Pro.
pub fn resolve(preset: &Preset) -> Resolved {
    let layout = f108_layout();
    let mut colors: Vec<Rgb> = layout
        .iter()
        .map(|k| match &preset.background {
            None => Rgb::new(0, 0, 0),
            Some(Background::Solid { color }) => *color,
            Some(Background::Gradient { from, to, direction }) => lerp(*from, *to, position(k, *direction)),
            Some(Background::Rainbow { direction }) => hue(position(k, *direction) * 300.0),
        })
        .collect();

    let mut matched = BTreeMap::new();
    let mut unknown = Vec::new();
    let (groups, singles): (Vec<_>, Vec<_>) = preset.keys.iter().partition(|(n, _)| n.starts_with('@'));
    for (name, color) in groups {
        match GROUPS.iter().find(|(g, _)| *g == name[1..].to_lowercase()) {
            Some((_, members)) => {
                for m in members.iter() {
                    if let Some(i) = layout.iter().position(|k| k.name == *m) {
                        colors[i] = *color;
                    }
                }
                matched.insert(name.clone(), format!("nhóm {} phím", members.len()));
            }
            None => unknown.push(name.clone()),
        }
    }
    for (name, color) in singles {
        match find_key(&layout, name) {
            Some(i) => {
                colors[i] = *color;
                matched.insert(name.clone(), layout[i].name.to_string());
            }
            None => unknown.push(name.clone()),
        }
    }
    Resolved { colors, matched, unknown }
}

/// Các mẫu có sẵn (file trong thư mục `presets/`).
pub fn builtin_presets() -> Vec<Preset> {
    const FILES: &[&str] = &[
        include_str!("../../../presets/wasd-gaming.json"),
        include_str!("../../../presets/lien-minh-moba.json"),
        include_str!("../../../presets/valorant-fps.json"),
        include_str!("../../../presets/lap-trinh.json"),
        include_str!("../../../presets/cau-vong.json"),
        include_str!("../../../presets/hoang-hon.json"),
        include_str!("../../../presets/dai-duong.json"),
        include_str!("../../../presets/co-do-sao-vang.json"),
        include_str!("../../../presets/tu-tkl-qmk.json"),
        include_str!("../../../presets/tu-openrgb.json"),
    ];
    FILES.iter().filter_map(|s| Preset::from_json(s).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_keys_by_foreign_names() {
        let l = f108_layout();
        let name = |raw: &str| find_key(&l, raw).map(|i| l[i].name);
        assert_eq!(name("KC_LSFT"), Some("LShift"));
        assert_eq!(name("Key: Left Shift"), Some("LShift"));
        assert_eq!(name("KEY_LEFTSHIFT"), Some("LShift"));
        assert_eq!(name("KC_P7"), Some("Num7"));
        assert_eq!(name("Numpad 7"), Some("Num7"));
        assert_eq!(name("7"), Some("7"));
        assert_eq!(name("KC_7"), Some("7"));
        assert_eq!(name("w"), Some("W"));
        assert_eq!(name("KC_SPC"), Some("Space"));
        assert_eq!(name("Key: Escape"), Some("Esc"));
        assert_eq!(name("KC_PENT"), Some("NumEnter"));
        assert_eq!(name("Enter"), Some("Enter"));
        assert_eq!(name("KC_BSLS"), Some("\\"));
        assert_eq!(name("KC_MPLY"), None);
        assert_eq!(name("Key: Number Pad 7"), Some("Num7"));
        assert_eq!(name("Key: Number Pad Enter"), Some("NumEnter"));
        assert_eq!(name("KC_RGHT"), Some("Right"));
        assert_eq!(name("Key: Left Control"), Some("LCtrl"));
    }

    #[test]
    fn resolves_background_groups_and_keys() {
        let p = Preset::from_json(
            r##"{"name":"t","background":{"type":"solid","color":"#010101"},
                "keys":{"@wasd":"#ff0000","W":"#00ff00","KC_MPLY":"#ffffff"}}"##,
        )
        .unwrap();
        let r = resolve(&p);
        let l = f108_layout();
        let at = |n: &str| r.colors[l.iter().position(|k| k.name == n).unwrap()];
        assert_eq!(at("W"), Rgb::new(0, 255, 0)); // phím cụ thể thắng nhóm
        assert_eq!(at("A"), Rgb::new(255, 0, 0));
        assert_eq!(at("Q"), Rgb::new(1, 1, 1));
        assert_eq!(r.unknown, vec!["KC_MPLY".to_string()]);
    }

    #[test]
    fn all_builtin_presets_parse_and_resolve() {
        let all = builtin_presets();
        assert_eq!(all.len(), 10, "có file mẫu bị lỗi JSON");
        for p in &all {
            let r = resolve(p);
            assert_eq!(r.colors.len(), 104);
            // mẫu F108Pro gốc không được có tên phím lạ
            if p.source.starts_with("AULA F108Pro") {
                assert!(r.unknown.is_empty(), "{}: {:?}", p.name, r.unknown);
            }
        }
        // hai mẫu nhập từ bàn phím khác: chỉ phím media là không khớp
        let unknown = |n: &str| resolve(all.iter().find(|p| p.name.contains(n)).unwrap()).unknown;
        assert_eq!(unknown("QMK"), vec!["KC_MPLY", "KC_MUTE"]);
        assert_eq!(unknown("OpenRGB"), vec!["Key: Media Play/Pause"]);
    }
}
