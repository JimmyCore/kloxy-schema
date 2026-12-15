//! Number lists as the file formats write them (EWF, symbol files): `frame -4-4 20 8`, `Line 15 3 15-3`.
//! Numbers are separated by one space, except that no space is written
//! before a negative number.

/// Parses all numbers in a value (`-4-4 20 8` -> [-4, -4, 20, 8]).
pub fn parse_nums(s: &[u8]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c == b'-' || c == b'+' || c.is_ascii_digit() || c == b'.' {
            let start = i;
            i += 1;
            while i < s.len() && (s[i].is_ascii_digit() || s[i] == b'.' || s[i] == b'e' || s[i] == b'E') {
                // exponent sign
                if (s[i] == b'e' || s[i] == b'E') && i + 1 < s.len() && (s[i + 1] == b'-' || s[i + 1] == b'+') {
                    i += 1;
                }
                i += 1;
            }
            if let Some(v) = std::str::from_utf8(&s[start..i]).ok().and_then(|t| t.parse::<f64>().ok()) {
                out.push(v);
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Formats a number: integers without decimals, otherwise at most 4 decimals.
/// Nicht-endliche Werte (NaN, inf) werden nie geschrieben: sie ergeben `0`, damit keine unlesbare Datei entsteht.
pub fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let r = (v * 10000.0).round() / 10000.0;
    if r == 0.0 {
        return "0".into();
    }
    if r.fract() == 0.0 && r.abs() < 1e15 {
        return format!("{}", r as i64);
    }
    let mut s = format!("{:.4}", r);
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s
}

/// Joins numbers EWF style (no space before a minus sign).
pub fn fmt_nums(vals: &[f64]) -> String {
    let mut s = String::new();
    for (i, v) in vals.iter().enumerate() {
        let t = fmt_num(*v);
        if i > 0 && !t.starts_with('-') {
            s.push(' ');
        }
        s.push_str(&t);
    }
    s
}

/// `key nums` line text.
pub fn key_nums(key: &str, vals: &[f64]) -> String {
    format!("{} {}", key, fmt_nums(vals))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_and_format() {
        assert_eq!(parse_nums(b"-4-4 20 8"), vec![-4.0, -4.0, 20.0, 8.0]);
        assert_eq!(parse_nums(b"15 3 15-3"), vec![15.0, 3.0, 15.0, -3.0]);
        assert_eq!(parse_nums(b"5.9375-71 6.0625 7"), vec![5.9375, -71.0, 6.0625, 7.0]);
        assert_eq!(fmt_nums(&[-4.0, -4.0, 20.0, 8.0]), "-4-4 20 8");
        assert_eq!(fmt_nums(&[15.0, 3.0, 15.0, -3.0]), "15 3 15-3");
        assert_eq!(fmt_nums(&[1558.9999, 974.0]), "1558.9999 974");
        assert_eq!(fmt_nums(&[0.5]), "0.5");
    }

    #[test]
    fn nicht_endliche_werte_werden_nie_geschrieben() {
        assert_eq!(fmt_num(f64::NAN), "0");
        assert_eq!(fmt_num(f64::INFINITY), "0");
        assert_eq!(fmt_nums(&[1.0, f64::NEG_INFINITY, 2.0]), "1 0 2");
    }
}
