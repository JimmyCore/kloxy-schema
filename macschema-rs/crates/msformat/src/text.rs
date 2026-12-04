//! Text encoding. Current files are UTF-8 (pages declare `coding UTF8`,
//! main.ewm contains UTF-8 without declaring it). Older symbol files use
//! MacRoman. Decoding tries UTF-8 first and falls back to MacRoman.

const MAC_ROMAN_HIGH: [char; 128] = [
    'Ä', 'Å', 'Ç', 'É', 'Ñ', 'Ö', 'Ü', 'á', 'à', 'â', 'ä', 'ã', 'å', 'ç', 'é', 'è', //
    'ê', 'ë', 'í', 'ì', 'î', 'ï', 'ñ', 'ó', 'ò', 'ô', 'ö', 'õ', 'ú', 'ù', 'û', 'ü', //
    '†', '°', '¢', '£', '§', '•', '¶', 'ß', '®', '©', '™', '´', '¨', '≠', 'Æ', 'Ø', //
    '∞', '±', '≤', '≥', '¥', 'µ', '∂', '∑', '∏', 'π', '∫', 'ª', 'º', 'Ω', 'æ', 'ø', //
    '¿', '¡', '¬', '√', 'ƒ', '≈', '∆', '«', '»', '…', '\u{a0}', 'À', 'Ã', 'Õ', 'Œ', 'œ', //
    '–', '—', '“', '”', '‘', '’', '÷', '◊', 'ÿ', 'Ÿ', '⁄', '€', '‹', '›', 'ﬁ', 'ﬂ', //
    '‡', '·', '‚', '„', '‰', 'Â', 'Ê', 'Á', 'Ë', 'È', 'Í', 'Î', 'Ï', 'Ì', 'Ó', 'Ô', //
    '\u{f8ff}', 'Ò', 'Ú', 'Û', 'Ù', 'ı', 'ˆ', '˜', '¯', '˘', '˙', '˚', '¸', '˝', '˛', 'ˇ',
];

pub fn decode_mac_roman(b: &[u8]) -> String {
    b.iter().map(|&c| if c < 0x80 { c as char } else { MAC_ROMAN_HIGH[(c - 0x80) as usize] }).collect()
}

pub fn encode_mac_roman(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| {
            if (c as u32) < 0x80 {
                c as u8
            } else {
                MAC_ROMAN_HIGH.iter().position(|&m| m == c).map(|i| 0x80 + i as u8).unwrap_or(b'?')
            }
        })
        .collect()
}

/// Decode bytes: UTF-8 if valid, MacRoman otherwise.
pub fn decode(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => decode_mac_roman(b),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    MacRoman,
}

impl Encoding {
    pub fn encode(self, s: &str) -> Vec<u8> {
        match self {
            Encoding::Utf8 => s.as_bytes().to_vec(),
            Encoding::MacRoman => encode_mac_roman(s),
        }
    }
}

/// Multi-line texts use CR between lines inside the payload.
pub fn payload_to_display(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn display_to_payload(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\n', "\r")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mac_roman_roundtrip() {
        let s = "Störung Ä ß µ";
        assert_eq!(decode_mac_roman(&encode_mac_roman(s)), s);
        assert_eq!(decode("Störung".as_bytes()), "Störung");
        assert_eq!(decode(&[0x9a]), "ö");
    }
}
