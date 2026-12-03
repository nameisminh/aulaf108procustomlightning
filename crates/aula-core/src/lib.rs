//! Lõi dùng chung cho cả app desktop và web app.
//!
//! Giao thức USB của AULA F108 chưa được công bố, nên ở đây không có
//! opcode nào bị "viết cứng". Thay vào đó, các gói lệnh được mô tả trong
//! một file JSON (xem `protocol/aula-f108.json`) dưới dạng template hex.
//! Sau khi sniff được giao thức thật bằng Wireshark, bạn chỉ cần sửa file
//! JSON đó, không cần biên dịch lại.

mod color;
mod error;
mod layout;
mod protocol;
mod template;

pub use color::Rgb;
pub use error::Error;
pub use layout::{f108_layout, Key};
pub use protocol::{build_packets, LightingConfig, Protocol, Transport};
pub use template::{parse_hex_bytes, render, Vars};
