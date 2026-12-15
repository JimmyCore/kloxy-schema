//! Text encodings of the files kloxy reads from other programs: MacRoman, and UTF-8 with MacRoman as the fallback.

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
    s.chars().map(|c| if (c as u32) < 0x80 { c as u8 } else { MAC_ROMAN_HIGH.iter().position(|&m| m == c).map(|i| 0x80 + i as u8).unwrap_or(b'?') }).collect()
}

/// Decode bytes: UTF-8 if valid, MacRoman otherwise.
pub fn decode(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => decode_mac_roman(b),
    }
}

/// Largest file [`read_limited`] takes, in bytes.
pub const MAX_FILE_BYTES: u64 = 128 * 1024 * 1024;

/// Reads a file from outside: refused with `InvalidData` when it is over [`MAX_FILE_BYTES`].
pub fn read_limited(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let too_large = || std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{}: Datei über {} MB", path.display(), MAX_FILE_BYTES / 1024 / 1024));
    if file.metadata().map(|m| m.len() > MAX_FILE_BYTES).unwrap_or(false) {
        return Err(too_large());
    }
    // a file that grows while it is read is cut at the limit and refused
    let mut d = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut d)?;
    if d.len() as u64 > MAX_FILE_BYTES {
        return Err(too_large());
    }
    Ok(d)
}
