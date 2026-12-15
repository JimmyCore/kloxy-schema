//! Text encoding. Current files are UTF-8 (pages declare `coding UTF8`,
//! main.ewm contains UTF-8 without declaring it). Older symbol files use
//! MacRoman. Decoding tries UTF-8 first and falls back to MacRoman.

pub use kxmodel::text::{decode, decode_mac_roman, encode_mac_roman};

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
