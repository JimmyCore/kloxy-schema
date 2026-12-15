//! Translation tables of fixed texts (`Texte_xx.txt`).

use std::collections::HashMap;
use std::path::Path;

/// A translation table (`Texte_xx.txt`: language name, then `*German` / `>Translation` pairs).
#[derive(Clone, Debug, Default)]
pub struct Translation {
    pub language: String,
    pub pairs: HashMap<String, String>,
}

impl Translation {
    pub fn parse(data: &[u8]) -> Translation {
        let text = if data.starts_with(&[0xff, 0xfe]) || data.starts_with(&[0xfe, 0xff]) {
            let be = data[0] == 0xfe;
            let u: Vec<u16> = data[2..].chunks_exact(2).map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect();
            String::from_utf16_lossy(&u)
        } else {
            crate::text::decode(data)
        };
        let mut t = Translation::default();
        let mut key: Option<String> = None;
        for (i, l) in text.replace('\r', "").split('\n').enumerate() {
            if i == 0 && !l.starts_with('*') && !l.starts_with('>') {
                t.language = l.trim().trim_start_matches('\u{feff}').to_string();
            } else if let Some(k) = l.strip_prefix('*') {
                key = Some(k.trim().to_string());
            } else if let Some(v) = l.strip_prefix('>') {
                if let Some(k) = key.take() {
                    if !v.trim().is_empty() {
                        t.pairs.insert(k, v.trim().to_string());
                    }
                }
            }
        }
        t
    }

    pub fn load(path: &Path) -> std::io::Result<Translation> {
        Ok(Translation::parse(&crate::text::read_limited(path)?))
    }

    /// Translation of a whole text, if the table knows it.
    pub fn get(&self, text: &str) -> Option<&str> {
        self.pairs.get(text.trim()).map(|s| s.as_str())
    }

    /// The same table in the other direction (first entry wins on duplicates).
    pub fn reversed(&self) -> Translation {
        let mut r = Translation { language: format!("{} (zurück)", self.language), pairs: HashMap::new() };
        let mut v: Vec<(&String, &String)> = self.pairs.iter().collect();
        v.sort();
        for (k, val) in v {
            r.pairs.entry(val.clone()).or_insert_with(|| k.clone());
        }
        r
    }
}
