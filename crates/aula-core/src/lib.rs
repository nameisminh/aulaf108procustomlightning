//! Lõi dùng chung cho cả app desktop và web app.
//!
//! - `protocol`: hiệu ứng đèn (mô tả bằng file JSON `protocol/aula-f108.json`)
//! - `perkey`: màu từng phím
//! - `screen`: GIF cho màn hình 240×135
//! - `anim`: hoạt ảnh đèn từng phím từ GIF/video
//! - `presets`: thư viện mẫu đèn, nhập được tên phím của bàn phím khác

mod anim;
mod color;
mod error;
mod layout;
mod perkey;
mod presets;
mod protocol;
mod screen;
mod template;

pub use anim::{animation_from_gif, AnimFrame, KeyAnimation, KeyMapper, MapMode, MAX_ANIM_FRAMES};
pub use color::Rgb;
pub use error::Error;
pub use layout::{f108_layout, Key};
pub use perkey::{perkey_packets, PERKEY_DATA_PACKETS};
pub use presets::{builtin_presets, find_key, resolve, Background, Direction, Preset, Resolved, GROUPS};
pub use protocol::{build_packets, LightingConfig, Protocol, Transport};
pub use screen::{
    frames_from_gif, frames_from_gif_counted, screen_commands, screen_payload, Fit, ScreenFrame, CHUNK_ACK, CHUNK_LEN,
    FRAME_BYTES, MAX_FRAMES, SCREEN_H, SCREEN_W,
};
pub use template::{parse_hex_bytes, render, Vars};
