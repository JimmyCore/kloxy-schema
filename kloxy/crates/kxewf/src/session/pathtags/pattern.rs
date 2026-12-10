//! The tag pattern and the options of the rule.

/// What the rule changed: (old, new) tag as text and the number of renumbered terminals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathTagReport {
    pub renamed: Vec<(String, String)>,
    pub terminals: usize,
}

/// Default pattern: sheet, tag letter, path (`101M2`).
pub const DEFAULT_PATTERN: &str = "{blatt}{bk}{pfad}";

/// Pattern for the numbering kind in the header `bmk` (first part before `_`): `bks` = sheet, tag letter, column (`101M2`),
/// `kbs` = tag letter, sheet, column (`M1012`). Other kinds (`knn`, `man` ...) are not by path: `None`.
pub fn mode_pattern(mode: &str) -> Option<&'static str> {
    match mode.trim().split('_').next().unwrap_or("") {
        "bks" => Some(DEFAULT_PATTERN),
        "kbs" => Some("{bk}{blatt}{pfad}"),
        _ => None,
    }
}

/// How the rule works (module description). `Default` = like a finished project "Nach Pfad": stable index, cables
/// by path, strips stay whole.
#[derive(Clone, Debug, PartialEq)]
pub struct PathTagOptions {
    /// pattern (`{blatt}`, `{bk}`, `{pfad}`), empty = [`DEFAULT_PATTERN`]
    pub pattern: String,
    /// reassign all indexes per path in reading order (otherwise fitting tags stay)
    pub reorder: bool,
    /// terminals standing apart in another path become a strip of their own
    pub split_strips: bool,
    /// cables by path (otherwise running, not touched by the rule)
    pub cables: bool,
}

impl Default for PathTagOptions {
    fn default() -> Self {
        PathTagOptions { pattern: String::new(), reorder: false, split_strips: false, cables: true }
    }
}

impl PathTagOptions {
    /// Only a pattern, otherwise the defaults.
    pub fn with_pattern(pattern: &str) -> Self {
        PathTagOptions { pattern: pattern.to_string(), ..Default::default() }
    }
}

/// Does `cur` fit the base name `base`: exactly it, or it with an index (`base.3`)?
pub(super) fn fits_base(cur: &str, base: &str) -> bool {
    if cur.eq_ignore_ascii_case(base) {
        return true;
    }
    cur.len() > base.len() + 1
        && cur[..base.len()].eq_ignore_ascii_case(base)
        && cur.as_bytes()[base.len()] == b'.'
        && cur[base.len() + 1..].bytes().all(|b| b.is_ascii_digit())
        && !cur[base.len() + 1..].starts_with('0')
}

/// Is this a usable pattern? Tag letter and path must occur in it, otherwise the tags could not be read
/// unambiguously. Returns the message if not.
pub fn check_pattern(pattern: &str) -> Result<(), String> {
    if !pattern.contains("{bk}") || !pattern.contains("{pfad}") {
        return Err("Das Muster braucht {bk} (Kennbuchstabe) und {pfad}, z.B. {blatt}{bk}{pfad}.".into());
    }
    let rest = pattern.replace("{blatt}", "").replace("{bk}", "").replace("{pfad}", "");
    if rest.contains(['{', '}', ' ', '=', '+', '-']) {
        return Err(format!("Im Muster ist „{rest}“ nicht erlaubt: nur {{blatt}}, {{bk}}, {{pfad}} und Zeichen wie „.“ oder „_“."));
    }
    Ok(())
}

/// Tag without index from letter, sheet and path by `pattern` (empty = [`DEFAULT_PATTERN`]).
pub fn path_base(pattern: &str, letter: &str, page: i64, col: i64) -> String {
    let p = if pattern.trim().is_empty() { DEFAULT_PATTERN } else { pattern.trim() };
    p.replace("{blatt}", &page.to_string()).replace("{bk}", letter).replace("{pfad}", &col.to_string())
}
