//! Revisions of a schematic: how indexes are counted, what a detected difference is and how a revision is shown on the
//! change sheet. Independent of the format the schematic is kept in.

/// How revision indexes are counted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexScheme {
    /// A, B … Z, AA …
    Letters,
    /// 01, 02 … (width digits)
    Numbers(usize),
    /// freely defined sequence, e.g. "A", "B", "C1"
    List(Vec<String>),
}

impl IndexScheme {
    /// The index after `current` ("-", "", or "0" = nothing released yet).
    pub fn next(&self, current: &str) -> String {
        let cur = current.trim();
        let none = cur.is_empty() || cur == "-" || cur == "0" || cur == "00";
        match self {
            IndexScheme::Letters => {
                if none {
                    return "A".into();
                }
                let mut v: Vec<u8> = cur.to_ascii_uppercase().bytes().collect();
                let mut i = v.len();
                loop {
                    if i == 0 {
                        v.insert(0, b'A');
                        break;
                    }
                    i -= 1;
                    if v[i] == b'Z' {
                        v[i] = b'A';
                    } else {
                        v[i] += 1;
                        break;
                    }
                }
                String::from_utf8(v).unwrap_or_default()
            }
            IndexScheme::Numbers(w) => {
                let n: u64 = if none { 0 } else { cur.parse().unwrap_or(0) };
                format!("{:0w$}", n + 1, w = *w)
            }
            IndexScheme::List(list) => {
                if none {
                    return list.first().cloned().unwrap_or_else(|| "A".into());
                }
                match list.iter().position(|x| x == cur) {
                    Some(i) => list.get(i + 1).cloned().unwrap_or_else(|| format!("{cur}+")),
                    None => list.first().cloned().unwrap_or_else(|| "A".into()),
                }
            }
        }
    }

    pub fn describe(&self) -> String {
        match self {
            IndexScheme::Letters => "A, B, C …".into(),
            IndexScheme::Numbers(w) => format!("{:0w$}, {:0w$} …", 1, 2, w = *w),
            IndexScheme::List(l) => l.join(", "),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_schemes() {
        let l = IndexScheme::Letters;
        assert_eq!(l.next("-"), "A");
        assert_eq!(l.next("A"), "B");
        assert_eq!(l.next("Z"), "AA");
        assert_eq!(l.next("AZ"), "BA");
        let n = IndexScheme::Numbers(2);
        assert_eq!(n.next("-"), "01");
        assert_eq!(n.next("09"), "10");
        let f = IndexScheme::List(vec!["0".into(), "A".into(), "B1".into()]);
        assert_eq!(f.next("A"), "B1");
        assert_eq!(f.next(""), "0");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChangeKind {
    New,
    Changed,
    Moved,
    Removed,
    PageNew,
    PageRemoved,
}

impl ChangeKind {
    pub fn label(self) -> &'static str {
        match self {
            ChangeKind::New => "neu",
            ChangeKind::Changed => "geändert",
            ChangeKind::Moved => "verschoben",
            ChangeKind::Removed => "entfallen",
            ChangeKind::PageNew => "Blatt neu",
            ChangeKind::PageRemoved => "Blatt entfallen",
        }
    }
}

/// One detected difference.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub page: i64,
    pub kind: ChangeKind,
    pub what: String,
    /// stable id for overrides (page, kind, device or place)
    pub key: String,
    /// area in the new state / in the old state (x0, y0, x1, y1)
    pub new_box: Option<[f64; 4]>,
    pub old_box: Option<[f64; 4]>,
    /// objects (ids in the new / old page) that make up the change,
    /// for colouring the real lines and symbols
    pub new_objs: Vec<crate::ElementId>,
    pub old_objs: Vec<crate::ElementId>,
}

/// One revision as shown on the change sheet.
#[derive(Clone, Debug, Default)]
pub struct SheetRevision {
    pub index: String,
    pub date: String,
    pub author: String,
    pub title: String,
    /// "Blatt 12: Schütz -K11 neu" …
    pub lines: Vec<String>,
}
