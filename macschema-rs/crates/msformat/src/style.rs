//! Sticky drawing attributes.
//!
//! EWF writes style attributes (`lsize`, `tsize`, `rotate` ...) only
//! when they differ from the previous object that uses them. An attribute
//! stays in effect for all following objects until it is set again. This
//! means that inserting or removing an object can silently change the look
//! of later objects unless the writer re-inserts the attributes they need.
//!
//! Rule derived from the 11 300 file corpus:
//! * style lines are the leading lines of an object record
//! * which attributes an object "uses" depends on its kind ([`relevant`])
//! * start state: `lkind 0`, `tjust 0`, `tface 0`, `rotate 0`; all others
//!   are undefined and therefore always written on first use.

use crate::raw::{Line, Record};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Attr {
    Lkind,
    Lcaps,
    Ljoin,
    Lsize,
    Lcolor,
    Fkind,
    Fcolor,
    Tfont,
    Tface,
    Tsize,
    Tjust,
    Tline,
    Tcolor,
    Rotate,
    /// Zeichenabstand (Bruchteil der Schriftgrösse je Zeichen, negativ = enger), haftet wie die übrigen Textattribute
    Tkern,
}

pub const ALL: [Attr; 15] = [
    Attr::Lkind,
    Attr::Lcaps,
    Attr::Ljoin,
    Attr::Lsize,
    Attr::Lcolor,
    Attr::Fkind,
    Attr::Fcolor,
    Attr::Tfont,
    Attr::Tface,
    Attr::Tsize,
    Attr::Tjust,
    Attr::Tline,
    Attr::Tcolor,
    Attr::Rotate,
    Attr::Tkern,
];

impl Attr {
    pub fn key(self) -> &'static str {
        match self {
            Attr::Lkind => "lkind",
            Attr::Lcaps => "lcaps",
            Attr::Ljoin => "ljoin",
            Attr::Lsize => "lsize",
            Attr::Lcolor => "lcolor",
            Attr::Fkind => "fkind",
            Attr::Fcolor => "fcolor",
            Attr::Tfont => "tfont",
            Attr::Tface => "tface",
            Attr::Tsize => "tsize",
            Attr::Tjust => "tjust",
            Attr::Tline => "tline",
            Attr::Tcolor => "tcolor",
            Attr::Rotate => "rotate",
            Attr::Tkern => "tkern",
        }
    }

    pub fn from_key(k: &[u8]) -> Option<Attr> {
        ALL.iter().copied().find(|a| a.key().as_bytes() == k)
    }

    fn idx(self) -> usize {
        self as usize
    }

    /// Value text as EWF writes it (`fkind` is right aligned to 2).
    pub fn format_value(self, v: &str) -> String {
        match self {
            Attr::Fkind => format!("{:>2}", v.trim()),
            _ => v.trim().to_string(),
        }
    }
}

/// Attribute values (trimmed text). `None` = undefined.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Style {
    v: [Option<String>; 15],
}

impl Style {
    /// State at the start of the OBJECTS section.
    pub fn initial() -> Style {
        let mut s = Style::default();
        s.set(Attr::Lkind, "0");
        s.set(Attr::Tjust, "0");
        s.set(Attr::Tface, "0");
        s.set(Attr::Rotate, "0");
        // Colours: black. The format has no way to "unset" a colour, so a
        // defined start value lets the writer restore it after reordering.
        s.set(Attr::Lcolor, "0");
        s.set(Attr::Fcolor, "0");
        s.set(Attr::Tcolor, "0");
        s
    }

    pub fn get(&self, a: Attr) -> Option<&str> {
        self.v[a.idx()].as_deref()
    }

    pub fn set(&mut self, a: Attr, v: &str) {
        self.v[a.idx()] = Some(v.trim().to_string());
    }

    pub fn clear(&mut self, a: Attr) {
        self.v[a.idx()] = None;
    }

    pub fn num(&self, a: Attr) -> Option<f64> {
        self.get(a).and_then(|s| s.trim().parse().ok())
    }

    // Convenience accessors with rendering defaults.
    pub fn lsize(&self) -> f64 {
        self.num(Attr::Lsize).unwrap_or(1.0)
    }
    pub fn tsize(&self) -> f64 {
        self.num(Attr::Tsize).unwrap_or(12.0)
    }
    pub fn tjust(&self) -> i32 {
        self.num(Attr::Tjust).unwrap_or(0.0) as i32
    }
    pub fn tface(&self) -> i32 {
        self.num(Attr::Tface).unwrap_or(0.0) as i32
    }
    pub fn tline(&self) -> f64 {
        self.num(Attr::Tline).unwrap_or(1.0)
    }
    pub fn rotate(&self) -> f64 {
        self.num(Attr::Rotate).unwrap_or(0.0)
    }
    pub fn tkern(&self) -> f64 {
        self.num(Attr::Tkern).unwrap_or(0.0)
    }
    pub fn fkind(&self) -> i32 {
        self.num(Attr::Fkind).unwrap_or(0.0) as i32
    }
    pub fn lkind(&self) -> &str {
        self.get(Attr::Lkind).unwrap_or("0")
    }
}

/// Base kind: `Line_lck` -> `Line`, `Line_arr` -> `Line`.
pub fn base_kind(kind: &str) -> &str {
    kind.strip_suffix("_lck").or_else(|| kind.strip_suffix("_arr")).unwrap_or(kind)
}

const LINE: &[Attr] = &[Attr::Lkind, Attr::Lcaps, Attr::Ljoin, Attr::Lsize, Attr::Lcolor];
const SHAPE: &[Attr] =
    &[Attr::Lkind, Attr::Lcaps, Attr::Ljoin, Attr::Lsize, Attr::Lcolor, Attr::Fkind, Attr::Fcolor, Attr::Rotate];
const TEXT: &[Attr] = &[Attr::Tfont, Attr::Tface, Attr::Tsize, Attr::Tjust, Attr::Tline, Attr::Tcolor, Attr::Rotate, Attr::Tkern];

/// Attributes an object of this kind depends on.
pub fn relevant(kind: &str) -> &'static [Attr] {
    match base_kind(kind) {
        "Line" => LINE,
        "Rect" | "RRect" | "Oval" | "Arc" | "Poly" => SHAPE,
        "Point" => &[Attr::Lsize, Attr::Lcolor],
        "Text" | "Feld" => TEXT,
        k if k.starts_with('s') && k.len() == 4 => TEXT, // sKen sAns sBez sTyp sLge sOrt sQue sTx1 ...
        "SBeg" => &[Attr::Rotate],
        // tables draw their texts with the state they start with
        "List" => &[Attr::Lsize, Attr::Tfont, Attr::Tface, Attr::Tsize, Attr::Tjust, Attr::Tline, Attr::Rotate],
        _ => &[],
    }
}

/// Kinds whose records contain their own nested style lines after the
/// content (tables). Only their leading style lines are global.
fn has_inner_styles(kind: &str) -> bool {
    matches!(base_kind(kind), "List" | "Work")
}

/// Leading style lines of a record: (index, attr).
fn leading_styles(rec: &Record, kind: &str) -> Vec<(usize, Attr)> {
    let mut out = Vec::new();
    for (i, l) in rec.lines.iter().enumerate() {
        match Attr::from_key(l.key()) {
            Some(a) => out.push((i, a)),
            None => {
                if has_inner_styles(kind) {
                    break;
                }
            }
        }
    }
    out
}

/// Style lines *inside* tables (`List`/`Work`, after the leading block)
/// also stay in effect for all following objects: a second list without
/// any `tsize` is drawn with the size set inside the first one (verified on
/// EWF's PDF output of the sample's table of contents).
pub fn apply_inner(rec: &Record, kind: &str, state: &mut Style) {
    if !has_inner_styles(kind) {
        return;
    }
    let lead = leading_styles(rec, kind).len();
    for l in rec.lines.iter().skip(lead) {
        if let Some(a) = Attr::from_key(l.key()) {
            state.set(a, &l.value_str());
        }
    }
}

/// Applies the style lines of a record to `state` (as EWF reads them).
pub fn apply(rec: &Record, kind: &str, state: &mut Style) {
    for (i, a) in leading_styles(rec, kind) {
        let v = rec.lines[i].value_str();
        state.set(a, &v);
    }
}

/// Re-inserts style lines the record needs because the running state no
/// longer provides them. `needed` is the effective style the object had
/// when it was read (or was given when created). Existing lines are never
/// removed, so unchanged files are written back unchanged.
pub fn fix_up(rec: &mut Record, kind: &str, needed: &Style, running: &mut Style) {
    let present: Vec<Attr> = leading_styles(rec, kind).into_iter().map(|(_, a)| a).collect();
    // Effect of the lines that are present
    let mut after = running.clone();
    apply(rec, kind, &mut after);
    let mut insert: Vec<Line> = Vec::new();
    for &a in relevant(kind) {
        if present.contains(&a) {
            continue;
        }
        if let Some(v) = needed.get(a) {
            if after.get(a) != Some(v) {
                insert.push(Line::new(format!("{} {}", a.key(), a.format_value(v))));
                after.set(a, v);
            }
        }
    }
    if !insert.is_empty() {
        // insert after the leading style block, merged in canonical order
        let lead = leading_styles(rec, kind);
        let pos = lead.last().map(|(i, _)| i + 1).unwrap_or(0);
        for (k, l) in insert.into_iter().enumerate() {
            rec.lines.insert(pos + k, l);
        }
    }
    *running = after;
    apply_inner(rec, kind, running);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(lines: &[&str]) -> Record {
        let mut r = Record::new("Obj Text");
        r.lines = lines.iter().map(|l| Line::new(*l)).collect();
        r
    }

    #[test]
    fn reinserts_lost_attributes() {
        // object A sets tsize 12, B inherits it. Delete A -> B must get tsize 12.
        let a = rec(&["tsize 12", "rect 0 0 1 1"]);
        let mut b = rec(&["rect 0 0 1 1"]);
        let mut st = Style::initial();
        st.set(Attr::Tsize, "9");
        apply(&a, "Text", &mut st);
        let needed_b = st.clone();
        // write B without A, running tsize 9
        let mut running = Style::initial();
        running.set(Attr::Tsize, "9");
        fix_up(&mut b, "Text", &needed_b, &mut running);
        assert_eq!(b.lines[0].text, b"tsize 12");
        assert_eq!(running.get(Attr::Tsize), Some("12"));
    }

    #[test]
    fn keeps_unchanged() {
        let mut b = rec(&["tjust 2", "rect 0 0 1 1"]);
        let mut st = Style::initial();
        st.set(Attr::Tsize, "9");
        let mut needed = st.clone();
        apply(&b, "Text", &mut needed);
        let orig = b.clone();
        fix_up(&mut b, "Text", &needed, &mut st);
        assert_eq!(b, orig);
    }
}
