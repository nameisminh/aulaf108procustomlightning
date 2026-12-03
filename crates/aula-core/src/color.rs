use crate::Error;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// Màu RGB, đọc/ghi dưới dạng chuỗi "#rrggbb".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

impl FromStr for Rgb {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Error> {
        let hex = s.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.is_ascii() {
            return Err(Error::BadColor(s.to_string()));
        }
        let p = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| Error::BadColor(s.into()));
        Ok(Rgb::new(p(0)?, p(2)?, p(4)?))
    }
}

impl TryFrom<String> for Rgb {
    type Error = Error;
    fn try_from(s: String) -> Result<Self, Error> {
        s.parse()
    }
}

impl From<Rgb> for String {
    fn from(c: Rgb) -> String {
        format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format() {
        let c: Rgb = "#FF8000".parse().unwrap();
        assert_eq!(c, Rgb::new(255, 128, 0));
        assert_eq!(String::from(c), "#ff8000");
        assert!("#12345".parse::<Rgb>().is_err());
    }
}
