//! ZIP archives without a further library (`miniz_oxide` packs and unpacks): read by name, write deflated.
//! Used for Excel workbooks (`.xlsx`) and symbol packages (`.kloxysym`).

use std::collections::BTreeMap;

/// Largest unpacked entry that is read (a sheet with 100 000 rows or a symbol library stays far below).
pub const MAX_PART: usize = 50 * 1024 * 1024;

/// Entries of a ZIP archive by name (`/` as separator) → (method, packed bytes).
pub struct Archive<'a> {
    entries: BTreeMap<String, (u16, &'a [u8])>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

impl<'a> Archive<'a> {
    /// Reads the directory. `not`: error text when the bytes are no ZIP archive (e.g. "keine Excel-Datei (.xlsx)").
    pub fn open(b: &'a [u8], not: &str) -> Result<Archive<'a>, String> {
        let not = || not.to_string();
        // end of central directory: at the end, before a comment of at most 64 KB
        let lo = b.len().saturating_sub(22 + 65_535);
        let eocd = (lo..b.len().saturating_sub(21)).rev().find(|&i| u32_at(b, i) == Some(0x0605_4b50)).ok_or_else(not)?;
        let count = u16_at(b, eocd + 10).ok_or_else(not)? as usize;
        let mut at = u32_at(b, eocd + 16).ok_or_else(not)? as usize;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            if u32_at(b, at) != Some(0x0201_4b50) {
                return Err(not());
            }
            let method = u16_at(b, at + 10).ok_or_else(not)?;
            let size = u32_at(b, at + 20).ok_or_else(not)? as usize;
            let (n, e, c) = (u16_at(b, at + 28).ok_or_else(not)? as usize, u16_at(b, at + 30).ok_or_else(not)? as usize, u16_at(b, at + 32).ok_or_else(not)? as usize);
            let local = u32_at(b, at + 42).ok_or_else(not)? as usize;
            let name = String::from_utf8_lossy(b.get(at + 46..at + 46 + n).ok_or_else(not)?).replace('\\', "/");
            at += 46 + n + e + c;
            // the local header repeats name and extra field with its own lengths
            if u32_at(b, local) != Some(0x0403_4b50) {
                return Err(not());
            }
            let start = local + 30 + u16_at(b, local + 26).ok_or_else(not)? as usize + u16_at(b, local + 28).ok_or_else(not)? as usize;
            let data = b.get(start..start + size).ok_or_else(|| format!("{}: Datei ist abgeschnitten", not()))?;
            entries.insert(name, (method, data));
        }
        Ok(Archive { entries })
    }

    /// Names of all entries (folders end with `/`), sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(|s| s.as_str())
    }

    /// Unpacked bytes of an entry, `None` when it does not exist.
    pub fn bytes(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        let Some((method, data)) = self.entries.get(name.trim_start_matches('/')) else { return Ok(None) };
        let bytes = match method {
            0 if data.len() > MAX_PART => return Err(format!("{name} ist zu gross (höchstens {} MB je Teil)", MAX_PART / 1048576)),
            0 => data.to_vec(),
            8 => {
                miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_PART).map_err(|_| format!("{name} lässt sich nicht entpacken oder ist entpackt grösser als {} MB", MAX_PART / 1048576))?
            }
            m => return Err(format!("{name}: Packverfahren {m} wird nicht unterstützt")),
        };
        Ok(Some(bytes))
    }

    /// Unpacked entry as text (invalid UTF-8 replaced), `None` when it does not exist.
    pub fn text(&self, name: &str) -> Result<Option<String>, String> {
        Ok(self.bytes(name)?.map(|b| String::from_utf8_lossy(&b).into_owned()))
    }
}

/// CRC-32 (IEEE) of the bytes, as the ZIP format wants it.
pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *t = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for b in data {
        c = table[((c ^ *b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

/// ZIP archive of the files (deflated, names with `/`).
pub fn write(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in files {
        let packed = miniz_oxide::deflate::compress_to_vec(data, 6);
        let crc = crc32(data);
        let at = out.len() as u32;
        let head = |sig: u32, central_entry: bool| {
            let mut h: Vec<u8> = Vec::new();
            h.extend_from_slice(&sig.to_le_bytes());
            if central_entry {
                h.extend_from_slice(&20u16.to_le_bytes()); // made by
            }
            h.extend_from_slice(&20u16.to_le_bytes()); // needed
            h.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
            h.extend_from_slice(&8u16.to_le_bytes()); // deflate
            h.extend_from_slice(&0u16.to_le_bytes()); // time
            h.extend_from_slice(&0x21u16.to_le_bytes()); // date 1980-01-01
            h.extend_from_slice(&crc.to_le_bytes());
            h.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            h.extend_from_slice(&(data.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes()); // extra
            if central_entry {
                h.extend_from_slice(&0u16.to_le_bytes()); // comment
                h.extend_from_slice(&0u16.to_le_bytes()); // disk
                h.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
                h.extend_from_slice(&0u32.to_le_bytes()); // external attributes
                h.extend_from_slice(&at.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            h
        };
        out.extend(head(0x0403_4b50, false));
        out.extend_from_slice(&packed);
        central.extend(head(0x0201_4b50, true));
    }
    let cd_at = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_archive_reads_back() {
        let files = vec![("a/_index.txt".to_string(), b"SYMBOLS 1\r\n".to_vec()), ("a/b.ews".to_string(), vec![0u8, 1, 2, 255, 7])];
        let z = write(&files);
        let a = Archive::open(&z, "kein Archiv").unwrap();
        assert_eq!(a.names().collect::<Vec<_>>(), vec!["a/_index.txt", "a/b.ews"]);
        assert_eq!(a.bytes("a/b.ews").unwrap().unwrap(), vec![0u8, 1, 2, 255, 7]);
        assert_eq!(a.text("a/_index.txt").unwrap().unwrap(), "SYMBOLS 1\r\n");
        assert!(a.bytes("fehlt").unwrap().is_none());
        assert_eq!(Archive::open(b"hallo", "kein Archiv").err().unwrap(), "kein Archiv");
    }
}
