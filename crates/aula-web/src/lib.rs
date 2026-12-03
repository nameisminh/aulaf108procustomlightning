//! Xuất các hàm của aula-core sang JavaScript. Phần gửi USB do WebHID (trong web/main.js) đảm nhiệm.

use aula_core::{build_packets, f108_layout, LightingConfig, Protocol};
use js_sys::{Array, Uint8Array};
use wasm_bindgen::prelude::*;

fn js_err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

/// Kiểm tra file giao thức, trả về lại JSON đã chuẩn hóa (VID/PID dạng số).
#[wasm_bindgen(js_name = parseProtocol)]
pub fn parse_protocol(protocol_json: &str) -> Result<String, JsValue> {
    let p = Protocol::from_json(protocol_json).map_err(js_err)?;
    serde_json::to_string(&p).map_err(js_err)
}

/// Trả về mảng Uint8Array, mỗi phần tử là một gói (chưa gồm report ID).
#[wasm_bindgen(js_name = buildPackets)]
pub fn build_packets_js(protocol_json: &str, config_json: &str) -> Result<Array, JsValue> {
    let proto = Protocol::from_json(protocol_json).map_err(js_err)?;
    let cfg: LightingConfig = serde_json::from_str(config_json).map_err(js_err)?;
    let packets = build_packets(&proto, &cfg).map_err(js_err)?;
    Ok(packets.iter().map(|p| JsValue::from(Uint8Array::from(&p[..]))).collect())
}

/// Layout 108 phím dạng JSON: [{id,label,x,y,w,h}, ...]
#[wasm_bindgen(js_name = layoutJson)]
pub fn layout_json() -> String {
    serde_json::to_string(&f108_layout()).unwrap_or_else(|_| "[]".into())
}
