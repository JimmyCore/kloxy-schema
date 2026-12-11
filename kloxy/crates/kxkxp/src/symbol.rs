//! A symbol definition kept as a file of its own: one JSON object. A library keeps one per symbol, next to the symbols
//! of other formats; the project keeps the ones it uses in `symbols.jsonl` (see [`crate::file::SymbolRec`]).
//!
//! The file may come from outside: text over [`crate::io::MAX_FILE_BYTES`] or nested deeper than
//! [`crate::io::MAX_DEPTH`] is refused with a message that names the limit.

use kxmodel::symbol::SymbolDefinition;
use std::path::Path;

/// Extension of a symbol definition kept as a file.
pub const EXTENSION: &str = "kxsym";

/// The text of the file of `def`: the same definition gives the same text, numbers keep every decimal.
pub fn to_text(def: &SymbolDefinition) -> String {
    let mut text = serde_json::to_string_pretty(def).expect("a symbol definition always serializes");
    text.push('\n');
    text
}

/// The definition in the text of a file.
pub fn from_text(text: &str) -> Result<SymbolDefinition, String> {
    if text.len() > crate::io::MAX_FILE_BYTES {
        return Err(format!("Das Symbol ist zu gross: {} MB, erlaubt sind höchstens {} MB.", text.len().div_ceil(1024 * 1024), crate::io::MAX_FILE_BYTES / (1024 * 1024)));
    }
    if crate::io::depth(text) > crate::io::MAX_DEPTH {
        return Err(format!("Das Symbol ist zu tief verschachtelt, erlaubt sind höchstens {} Ebenen.", crate::io::MAX_DEPTH));
    }
    serde_json::from_str(text).map_err(|e| format!("Kein Symbol: {e}"))
}

/// The definition in a file, read within the limits of the files.
pub fn load(path: &Path) -> Result<SymbolDefinition, String> {
    let data = crate::io::read_limited(path).map_err(|e| e.to_string())?;
    from_text(&String::from_utf8(data).map_err(|_| "Das Symbol ist kein gültiger UTF-8-Text.".to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::symbol::{Form, Graphic, Look};
    use kxmodel::{Family, Role};

    fn definition() -> SymbolDefinition {
        SymbolDefinition {
            id: "FEM001".into(),
            name: "Motor".into(),
            role: Role::Main,
            family: Family::new("Ger_M"),
            device: true,
            frame: [-10.0, -10.0, 20.0, 20.0],
            drawing: vec![Graphic { form: Form::Line { from: [0.0, 1.40625], to: [5.0, 0.0] }, radius: None, look: Look { width: Some(1.0), ..Default::default() } }],
            ..Default::default()
        }
    }

    #[test]
    fn a_definition_reads_back_from_its_text_with_every_decimal() {
        let d = definition();
        assert_eq!(from_text(&to_text(&d)), Ok(d.clone()));
        assert_eq!(to_text(&d), to_text(&d));
    }

    #[test]
    fn text_that_is_no_symbol_or_over_a_limit_is_refused() {
        assert!(from_text("{}").unwrap_err().starts_with("Kein Symbol"));
        assert!(from_text(&format!("{}{}", "[".repeat(crate::io::MAX_DEPTH + 1), "]".repeat(crate::io::MAX_DEPTH + 1))).unwrap_err().contains("zu tief"));
        assert!(from_text(&" ".repeat(crate::io::MAX_FILE_BYTES + 1)).unwrap_err().contains("zu gross"));
    }
}
