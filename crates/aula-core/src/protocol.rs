use crate::{template, Error, Rgb, Vars};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

/// Cách gửi gói tới bàn phím.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    /// HID SET_REPORT kiểu Feature (Wireshark: wValue = 0x03xx). Phổ biến nhất với bàn phím RGB.
    Feature,
    /// HID Output report (Wireshark: wValue = 0x02xx hoặc ghi lên endpoint OUT).
    Output,
}

/// Mô tả giao thức, đọc từ file JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Protocol {
    pub name: String,
    /// Chỉ đặt `true` khi các gói trong `set_lighting` đã được đối chiếu với gói sniff từ
    /// phần mềm gốc. Khi `false`, app desktop và web từ chối gửi tới bàn phím thật.
    #[serde(default)]
    pub verified: bool,
    #[serde(default, deserialize_with = "hex_u16_opt")]
    pub vendor_id: Option<u16>,
    #[serde(default, deserialize_with = "hex_u16_opt")]
    pub product_id: Option<u16>,
    /// Usage page của interface nhận lệnh đèn (thường là 0xFF00..0xFFFF – vendor defined).
    #[serde(default, deserialize_with = "hex_u16_opt")]
    pub usage_page: Option<u16>,
    #[serde(default)]
    pub interface: Option<i32>,
    pub transport: Transport,
    /// Report ID (0 nếu thiết bị không dùng report ID).
    pub report_id: u8,
    /// Độ dài dữ liệu, KHÔNG tính byte report ID.
    pub report_len: usize,
    /// Tên hiệu ứng -> mã byte.
    pub effects: BTreeMap<String, u8>,
    /// Các gói cần gửi (theo thứ tự) để đặt hiệu ứng.
    pub set_lighting: Vec<String>,
    /// Thời gian chờ giữa hai gói (ms). F108Pro: 35 (cmd_delaytime của phần mềm gốc).
    #[serde(default)]
    pub delay_ms: u64,
}

impl Protocol {
    pub fn from_json(s: &str) -> Result<Self, Error> {
        Ok(serde_json::from_str(s)?)
    }
}

/// Cấu hình đèn người dùng chọn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LightingConfig {
    pub effect: String,
    pub color: Rgb,
    /// 0..=5 (brightness_max của phần mềm gốc)
    #[serde(default = "default_brightness")]
    pub brightness: u8,
    /// 0..=5 (speed_max của phần mềm gốc)
    #[serde(default = "default_speed")]
    pub speed: u8,
    #[serde(default)]
    pub direction: u8,
    /// Chế độ nhiều màu (ô "Colorful" của phần mềm gốc); false = dùng `color`.
    #[serde(default)]
    pub colorful: bool,
}

// Mặc định của phần mềm gốc: default_brightness="5" default_speed="3"
fn default_brightness() -> u8 {
    5
}
fn default_speed() -> u8 {
    3
}

/// Dựng danh sách gói (chưa gồm byte report ID) cho cấu hình đã chọn.
pub fn build_packets(proto: &Protocol, cfg: &LightingConfig) -> Result<Vec<Vec<u8>>, Error> {
    let effect = *proto
        .effects
        .get(&cfg.effect)
        .ok_or_else(|| Error::UnknownEffect(cfg.effect.clone()))?;
    let mut vars = Vars::new();
    vars.insert("effect".into(), effect);
    vars.insert("r".into(), cfg.color.r);
    vars.insert("g".into(), cfg.color.g);
    vars.insert("b".into(), cfg.color.b);
    vars.insert("brightness".into(), cfg.brightness);
    vars.insert("speed".into(), cfg.speed);
    vars.insert("direction".into(), cfg.direction);
    vars.insert("colorful".into(), cfg.colorful as u8);
    proto
        .set_lighting
        .iter()
        .map(|t| template::render(t, &vars, proto.report_len))
        .collect()
}

/// Cho phép ghi VID/PID dạng số hoặc chuỗi "0x258A".
fn hex_u16_opt<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u16>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum V {
        N(u16),
        S(String),
    }
    match Option::<V>::deserialize(d)? {
        None => Ok(None),
        Some(V::N(n)) => Ok(Some(n)),
        Some(V::S(s)) => {
            let t = s.trim();
            let parsed = match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                Some(h) => u16::from_str_radix(h, 16),
                None => t.parse(),
            };
            parsed.map(Some).map_err(serde::de::Error::custom)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROTO: &str = r#"{
        "name": "test",
        "vendor_id": "0x258A",
        "usage_page": 65280,
        "transport": "feature",
        "report_id": 6,
        "report_len": 8,
        "effects": { "static": 1 },
        "set_lighting": ["08 {effect} {brightness} {r} {g} {b} {sum8}"]
    }"#;

    #[test]
    fn builds_packets_from_json() {
        let p = Protocol::from_json(PROTO).unwrap();
        assert_eq!(p.vendor_id, Some(0x258a));
        assert_eq!(p.usage_page, Some(0xff00));
        let cfg: LightingConfig =
            serde_json::from_str(r##"{"effect":"static","color":"#010203"}"##).unwrap();
        let pk = build_packets(&p, &cfg).unwrap();
        assert_eq!(pk, vec![vec![8, 1, 5, 1, 2, 3, 20, 0]]);
    }

    #[test]
    fn unknown_effect_is_error() {
        let p = Protocol::from_json(PROTO).unwrap();
        let cfg = LightingConfig {
            effect: "wave".into(),
            color: Rgb::new(0, 0, 0),
            brightness: 4,
            speed: 4,
            direction: 0,
            colorful: false,
        };
        assert_eq!(build_packets(&p, &cfg), Err(Error::UnknownEffect("wave".into())));
    }

    fn pad(hex: &str) -> Vec<u8> {
        let mut v = crate::parse_hex_bytes(hex).unwrap();
        v.resize(64, 0);
        v
    }

    /// So khớp từng byte với gói sniff từ phần mềm gốc AULA (12/2026).
    #[test]
    fn f108pro_matches_captured_packets() {
        let p = Protocol::from_json(include_str!("../../../protocol/aula-f108.json")).unwrap();
        let cases = [
            // (effect, màu, colorful, sáng, tốc độ, hướng, gói dữ liệu chụp được)
            ("static", "#ff0000", false, 5, 3, 0, "01ff000000000000000503000000aa55"),
            ("static", "#0000ff", false, 5, 3, 0, "010000ff00000000000503000000aa55"),
            ("static", "#ffffff", false, 3, 3, 0, "01ffffff00000000000303000000aa55"),
            ("static", "#ff0000", true, 5, 3, 0, "01ff000000000000010503000000aa55"),
            ("breathing", "#ff0000", true, 5, 1, 0, "07ff000000000000010501000000aa55"),
            ("spectrum", "#ff0000", true, 5, 3, 0, "08ff000000000000010503000000aa55"),
            ("rolling", "#ff0000", true, 5, 3, 1, "0bff000000000000010503010000aa55"),
        ];
        for (effect, color, colorful, brightness, speed, direction, data) in cases {
            let cfg = LightingConfig {
                effect: effect.into(),
                color: color.parse().unwrap(),
                brightness,
                speed,
                direction,
                colorful,
            };
            let pk = build_packets(&p, &cfg).unwrap();
            assert_eq!(pk.len(), 4);
            assert_eq!(pk[0], pad("0418"));
            assert_eq!(pk[1], pad("041300000000000001"));
            assert_eq!(pk[2], pad(data), "{effect} {color}");
            assert_eq!(pk[3], pad("04f0"));
        }
    }

    /// Mã của 15 hiệu ứng còn lại, chụp khi bấm lần lượt trong phần mềm gốc (colorful, sáng 5, tốc độ 3).
    #[test]
    fn f108pro_all_effect_codes_match_capture() {
        let p = Protocol::from_json(include_str!("../../../protocol/aula-f108.json")).unwrap();
        let captured = [
            ("single_on", 0x02), ("single_off", 0x03), ("glittering", 0x04), ("falling", 0x05),
            ("colourful", 0x06), ("outward", 0x09), ("scrolling", 0x0a), ("rotating", 0x0c),
            ("explode", 0x0d), ("launch", 0x0e), ("ripples", 0x0f), ("flowing", 0x10),
            ("pulsating", 0x11), ("tilt", 0x12), ("shuttle", 0x13),
        ];
        for (effect, code) in captured {
            let cfg = LightingConfig {
                effect: effect.into(),
                color: "#ff0000".parse().unwrap(),
                brightness: 5,
                speed: 3,
                direction: 0,
                colorful: true,
            };
            let data = format!("{code:02x}ff000000000000010503000000aa55");
            assert_eq!(build_packets(&p, &cfg).unwrap()[2], pad(&data), "{effect}");
        }
    }
}
