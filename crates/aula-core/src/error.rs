use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    BadColor(String),
    BadToken(String),
    UnknownVar(String),
    UnknownEffect(String),
    TooLong { len: usize, max: usize },
    Json(String),
    Image(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadColor(s) => write!(f, "màu không hợp lệ: '{s}' (dùng dạng #rrggbb)"),
            Error::BadToken(s) => write!(f, "token không hợp lệ trong template: '{s}'"),
            Error::UnknownVar(s) => write!(f, "biến không tồn tại trong template: '{{{s}}}'"),
            Error::UnknownEffect(s) => {
                write!(f, "hiệu ứng '{s}' chưa có trong mục \"effects\" của file giao thức")
            }
            Error::TooLong { len, max } => {
                write!(f, "gói dài {len} byte, vượt quá report_len = {max}")
            }
            Error::Json(s) => write!(f, "lỗi JSON: {s}"),
            Error::Image(s) => write!(f, "lỗi ảnh/GIF: {s}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Json(e.to_string())
    }
}
