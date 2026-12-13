//! Operations as text: the log lines and the one-line summary.

use super::{count, Act, Change, Elem, Op};
use crate::{Class, FieldKind, P};

/// Number without superfluous decimals (one place).
fn num(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r:.1}")
    }
}

fn pt(p: P) -> String {
    format!("({}, {})", num(p[0]), num(p[1]))
}

/// A text in one line, shortened.
fn short(t: &str) -> String {
    let one = t.trim().replace('\n', " ");
    if one.chars().count() > 40 {
        format!("{}…", one.chars().take(39).collect::<String>())
    } else {
        one
    }
}

impl Class {
    /// German word for the class; empty for `Other`.
    pub fn word(self) -> &'static str {
        match self {
            Class::Terminal => "Klemme",
            Class::Cable => "Kabel",
            Class::Protection => "Schutz",
            Class::Coil => "Spule",
            Class::Switch => "Schalter",
            Class::Field(FieldKind::Motor) => "Motor",
            Class::Field(FieldKind::Sensor) => "Fühler",
            Class::Field(FieldKind::Actuator) => "Stellantrieb",
            Class::Field(FieldKind::Heater) => "Heizung",
            Class::PlcChannel => "SPS-Kanal",
            Class::PlcModule => "SPS-Karte",
            Class::Break => "Unterbrechungsstelle",
            Class::Equipment => "Gerät",
            Class::Other => "",
        }
    }
}

impl std::fmt::Display for Elem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Elem::Device { tag, class } => {
                let tag = if tag.is_empty() { "ohne Kennzeichen".to_string() } else { tag.clone() };
                match class.word() {
                    "" => write!(f, "Gerät {tag}"),
                    w => write!(f, "Gerät {tag} ({w})"),
                }
            }
            Elem::Wire { a, b } => write!(f, "Leitung {}–{}", pt(*a), pt(*b)),
            Elem::Junction { at } => write!(f, "Verbindungspunkt {}", pt(*at)),
            Elem::Text { text } => write!(f, "Text „{}“", short(text)),
            Elem::Shape => write!(f, "Grafik"),
            Elem::Form => write!(f, "Formular"),
            Elem::Other => write!(f, "Element"),
        }
    }
}

/// One line for the log: "neu: Gerät -K1 (Spule) [812]". The number in brackets is the AI handle.
impl std::fmt::Display for Op {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (e, id) = (&self.elem, self.id);
        match &self.act {
            Act::Add => write!(f, "neu: {e} [{id}]"),
            Act::Remove => write!(f, "gelöscht: {e} [{id}]"),
            Act::Move { by } => write!(f, "verschoben um {}: {e} [{id}]", pt(*by)),
            Act::SetText { from, to } => write!(f, "„{}“ → „{}“: {e} [{id}]", short(from), short(to)),
            Act::Change => write!(f, "geändert: {e} [{id}]"),
            Act::Reorder => write!(f, "Reihenfolge: {e} [{id}]"),
        }
    }
}

impl std::fmt::Display for Change {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Change::AddPage { page, title } => write!(f, "neues Blatt {page} „{}“", short(title)),
            Change::RemovePage { page, title } => write!(f, "Blatt {page} „{}“ gelöscht", short(title)),
            Change::RenamePage { page, from, to } => write!(f, "Blatt {page}: Titel „{}“ → „{}“", short(from), short(to)),
            Change::Page { page, ops } => write!(f, "Blatt {page}: {} Operationen", ops.len()),
            Change::Cable { tag, act } => match act {
                super::CableAct::Added => write!(f, "Kabel -{tag} angelegt"),
                super::CableAct::Removed => write!(f, "Kabel -{tag} gelöscht"),
                super::CableAct::Changed => write!(f, "Kabel -{tag} geändert"),
            },
        }
    }
}

impl Op {
    /// Short for a person, without handle: "Gerät -K1 (Spule) verschoben".
    pub fn short(&self) -> String {
        let e = &self.elem;
        match &self.act {
            Act::Add => format!("{e} neu"),
            Act::Remove => format!("{e} gelöscht"),
            Act::Move { .. } => format!("{e} verschoben"),
            Act::SetText { from, to } => format!("„{}“ → „{}“", short(from), short(to)),
            Act::Change => format!("{e} geändert"),
            Act::Reorder => format!("Reihenfolge von {e}"),
        }
    }
}

/// One line for the message (undo, redo): the one operation, else counted. Empty if nothing happened to the
/// schematic.
pub fn summary(changes: &[Change]) -> String {
    let ops: Vec<&Op> = changes
        .iter()
        .flat_map(|c| match c {
            Change::Page { ops, .. } => ops.iter().filter(|o| o.elem != Elem::Form).collect(),
            _ => Vec::new(),
        })
        .collect();
    let pages: Vec<&Change> = changes.iter().filter(|c| !matches!(c, Change::Page { .. })).collect();
    if ops.len() == 1 && pages.is_empty() {
        return ops[0].short();
    }
    if ops.is_empty() && pages.len() == 1 {
        return pages[0].to_string();
    }
    let c = count(changes);
    let mut parts: Vec<String> = Vec::new();
    for (n, w) in [(c.added, "neu"), (c.removed, "gelöscht"), (c.changed, "geändert")] {
        if n > 0 {
            parts.push(format!("{n} {w}"));
        }
    }
    if c.pages > 0 {
        parts.push(format!("{} {}", c.pages, if c.pages == 1 { "Blatt" } else { "Blätter" }));
    }
    parts.join(", ")
}

/// The changes as lines for the log, at most `max` (the rest as a number). Form parts appear only as a number.
pub fn lines(changes: &[Change], max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = 0usize;
    let multi = changes.iter().filter(|c| matches!(c, Change::Page { ops, .. } if !ops.is_empty())).count() > 1 || changes.iter().any(|c| !matches!(c, Change::Page { .. }));
    let mut push = |l: String, out: &mut Vec<String>| {
        if out.len() < max {
            out.push(l);
        } else {
            rest += 1;
        }
    };
    for ch in changes {
        match ch {
            Change::Page { page, ops } => {
                let form = ops.iter().filter(|o| o.elem == Elem::Form).count();
                for op in ops.iter().filter(|o| o.elem != Elem::Form) {
                    push(if multi { format!("Blatt {page}, {op}") } else { op.to_string() }, &mut out);
                }
                if form > 0 {
                    push(format!("Blatt {page}: {form} Formularfelder nachgeführt"), &mut out);
                }
            }
            other => push(other.to_string(), &mut out),
        }
    }
    if rest > 0 {
        out.push(format!("… und {rest} weitere"));
    }
    out
}
