//! Template gói lệnh dạng hex, ví dụ: `"08 {effect} {r} {g} {b} {sum8}"`.
//!
//! - `08`, `ff`, ... : một byte hex cố định
//! - `{ten}`         : thay bằng giá trị biến (effect, r, g, b, brightness, speed, direction)
//! - `{sum8}`        : tổng các byte đứng trước nó, lấy mod 256 (checksum hay gặp)
//! - `{xor8}`        : XOR các byte đứng trước nó
//!
//! Gói được đệm thêm byte 0 cho đủ `report_len`.

use crate::Error;
use std::collections::BTreeMap;

pub type Vars = BTreeMap<String, u8>;

pub fn render(template: &str, vars: &Vars, report_len: usize) -> Result<Vec<u8>, Error> {
    let mut out = Vec::with_capacity(report_len);
    for tok in template.split_whitespace() {
        if let Some(name) = tok.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
            let byte = match name {
                "sum8" => out.iter().fold(0u8, |a: u8, b| a.wrapping_add(*b)),
                "xor8" => out.iter().fold(0u8, |a, b| a ^ b),
                _ => *vars.get(name).ok_or_else(|| Error::UnknownVar(name.into()))?,
            };
            out.push(byte);
        } else {
            out.push(parse_byte(tok)?);
        }
    }
    if out.len() > report_len {
        return Err(Error::TooLong { len: out.len(), max: report_len });
    }
    out.resize(report_len, 0);
    Ok(out)
}

/// Đọc chuỗi hex dạng "04 1a ff" hoặc "041aff".
pub fn parse_hex_bytes(s: &str) -> Result<Vec<u8>, Error> {
    let compact: String = s.split_whitespace().collect();
    if compact.len() % 2 != 0 {
        return Err(Error::BadToken(s.into()));
    }
    (0..compact.len())
        .step_by(2)
        .map(|i| parse_byte(compact.get(i..i + 2).ok_or_else(|| Error::BadToken(s.into()))?))
        .collect()
}

fn parse_byte(tok: &str) -> Result<u8, Error> {
    let t = tok.trim_start_matches("0x");
    if t.len() > 2 {
        return Err(Error::BadToken(tok.into()));
    }
    u8::from_str_radix(t, 16).map_err(|_| Error::BadToken(tok.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_vars_checksum_and_padding() {
        let mut v = Vars::new();
        v.insert("r".into(), 0x10);
        let p = render("01 02 {r} {sum8} {xor8}", &v, 8).unwrap();
        assert_eq!(p, vec![1, 2, 0x10, 0x13, 1 ^ 2 ^ 0x10 ^ 0x13, 0, 0, 0]);
    }

    #[test]
    fn rejects_unknown_and_too_long() {
        let v = Vars::new();
        assert_eq!(render("{nope}", &v, 4), Err(Error::UnknownVar("nope".into())));
        assert!(matches!(render("01 02 03", &v, 2), Err(Error::TooLong { .. })));
        assert!(render("zz", &v, 2).is_err());
    }

    #[test]
    fn parses_hex() {
        assert_eq!(parse_hex_bytes("04 1a ff").unwrap(), vec![4, 0x1a, 0xff]);
        assert_eq!(parse_hex_bytes("041aff").unwrap(), vec![4, 0x1a, 0xff]);
        assert!(parse_hex_bytes("041").is_err());
    }
}
