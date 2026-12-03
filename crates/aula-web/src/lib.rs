//! Xuất các hàm của aula-core sang JavaScript. Phần gửi USB do WebHID (web/hid.js) đảm nhiệm.

use aula_core::{
    build_packets, builtin_presets, f108_layout, frames_from_gif_counted, perkey_packets, resolve,
    screen_commands, screen_payload, Fit, LightingConfig, Preset, Protocol, Rgb, ScreenFrame,
};
use js_sys::{Array, Uint8Array};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

fn js_err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

fn to_array(packets: &[Vec<u8>]) -> Array {
    packets.iter().map(|p| JsValue::from(Uint8Array::from(&p[..]))).collect()
}

/// Kiểm tra file giao thức, trả về lại JSON đã chuẩn hóa (VID/PID dạng số).
#[wasm_bindgen(js_name = parseProtocol)]
pub fn parse_protocol(protocol_json: &str) -> Result<String, JsValue> {
    let p = Protocol::from_json(protocol_json).map_err(js_err)?;
    serde_json::to_string(&p).map_err(js_err)
}

/// File giao thức F108Pro đóng gói sẵn trong wasm, để web app không cần tải file riêng.
#[wasm_bindgen(js_name = f108Protocol)]
pub fn f108_protocol() -> String {
    include_str!("../../../protocol/aula-f108.json").into()
}

/// Gói đặt hiệu ứng: mảng Uint8Array (chưa gồm report ID).
#[wasm_bindgen(js_name = buildPackets)]
pub fn build_packets_js(protocol_json: &str, config_json: &str) -> Result<Array, JsValue> {
    let proto = Protocol::from_json(protocol_json).map_err(js_err)?;
    let cfg: LightingConfig = serde_json::from_str(config_json).map_err(js_err)?;
    Ok(to_array(&build_packets(&proto, &cfg).map_err(js_err)?))
}

/// Layout 104 phím: [{id, led, name, label, x, y, w, h}, ...]
#[wasm_bindgen(js_name = layoutJson)]
pub fn layout_json() -> String {
    serde_json::to_string(&f108_layout()).unwrap_or_else(|_| "[]".into())
}

/// Gói màu từng phím. `colors_json`: mảng 104 màu "#rrggbb" theo thứ tự layout.
#[wasm_bindgen(js_name = perkeyPackets)]
pub fn perkey_packets_js(colors_json: &str) -> Result<Array, JsValue> {
    let colors: Vec<Rgb> = serde_json::from_str(colors_json).map_err(js_err)?;
    let map: HashMap<u8, Rgb> = f108_layout().iter().zip(colors).map(|(k, c)| (k.led, c)).collect();
    Ok(to_array(&perkey_packets(&map)))
}

/// Các mẫu có sẵn (JSON mảng Preset).
#[wasm_bindgen(js_name = builtinPresets)]
pub fn builtin_presets_js() -> String {
    serde_json::to_string(&builtin_presets()).unwrap_or_else(|_| "[]".into())
}

/// Áp mẫu (JSON) lên F108Pro: {colors: ["#rrggbb" × 104], matched: {...}, unknown: [...]}
/// Đồng thời kiểm tra định dạng mẫu; lỗi trả về dạng exception.
#[wasm_bindgen(js_name = resolvePreset)]
pub fn resolve_preset(preset_json: &str) -> Result<String, JsValue> {
    let p = Preset::from_json(preset_json).map_err(js_err)?;
    serde_json::to_string(&resolve(&p)).map_err(js_err)
}

/// GIF đã chuẩn bị cho màn hình 240×135.
#[wasm_bindgen]
pub struct GifJob {
    frames: Vec<ScreenFrame>,
    source_frames: usize,
}

#[wasm_bindgen]
impl GifJob {
    /// `fit`: "cover" | "contain" | "stretch"
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: &[u8], fit: &str) -> Result<GifJob, JsValue> {
        let fit: Fit = fit.parse().map_err(js_err)?;
        let (frames, source_frames) = frames_from_gif_counted(bytes, fit).map_err(js_err)?;
        Ok(GifJob { frames, source_frames })
    }

    #[wasm_bindgen(getter, js_name = frameCount)]
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    #[wasm_bindgen(getter, js_name = sourceFrameCount)]
    pub fn source_frame_count(&self) -> usize {
        self.source_frames
    }

    /// RGBA 240×135 của khung `i`
    #[wasm_bindgen(js_name = frameRgba)]
    pub fn frame_rgba(&self, i: usize) -> Vec<u8> {
        self.frames.get(i).map(|f| f.rgba.clone()).unwrap_or_default()
    }

    #[wasm_bindgen(js_name = delayMs)]
    pub fn delay_ms(&self, i: usize) -> u32 {
        self.frames.get(i).map_or(0, |f| f.delay_ms)
    }

    /// Nhân tốc độ: 2.0 = nhanh gấp đôi. Thời gian mỗi khung giữ trong 2..510 ms.
    #[wasm_bindgen(js_name = setSpeed)]
    pub fn set_speed(&mut self, original_delays: &[u32], factor: f32) {
        for (f, d) in self.frames.iter_mut().zip(original_delays) {
            f.delay_ms = ((*d as f32 / factor).round() as u32).clamp(2, 510);
        }
    }

    /// Toàn bộ dữ liệu tải lên (bội số 4096 byte).
    pub fn payload(&self) -> Result<Vec<u8>, JsValue> {
        screen_payload(&self.frames).map_err(js_err)
    }

    /// Hai lệnh Feature gửi trước dữ liệu.
    pub fn commands(&self, payload_len: usize, slot: u8) -> Array {
        to_array(&screen_commands(payload_len, slot))
    }
}
