//! Contact slots of coils and library symbols: reading and numbering.

use crate::library::SymbolFile;
use crate::raw::{Line, Record};

/// Slot list of a coil Sym: (slot kind, assigned contact).
pub fn que_slots(r: &Record) -> Vec<(String, Option<i64>)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, Option<i64>)> = None;
    for l in &r.lines {
        match l.key() {
            b"que" => cur = Some((l.value_str().trim().to_string(), None)),
            b"sym" if cur.is_some() => {
                if let Some(c) = cur.as_mut() {
                    c.1 = l.value_str().trim().parse().ok();
                }
            }
            b"end" => {
                if let Some(c) = cur.take() {
                    out.push(c);
                }
            }
            _ => {}
        }
    }
    out
}

/// Master link of a Sym (the `sym` line outside `que` blocks).
pub fn master_of(r: &Record) -> Option<i64> {
    let mut in_que = false;
    for l in &r.lines {
        match l.key() {
            b"que" => in_que = true,
            b"end" => in_que = false,
            b"sym" if !in_que => return l.value_str().trim().parse().ok(),
            _ => {}
        }
    }
    None
}

/// Contact type of a contact kind (`LKon_NO` -> "NO", `LKon_3L` -> "3L").
pub(super) fn contact_type(kind: &str) -> Option<&str> {
    kind.strip_prefix("LKon_").or_else(|| kind.strip_prefix("lKon_"))
}

/// Slot type of a PLC station symbol: one slot per card position, linked to the card overview.
pub const CARD_SLOT: &str = "SK";

pub fn slot_type(slot: &str) -> &str {
    slot.split('_').next().unwrap_or(slot)
}

/// Contact slots and their terminal numbers from a library coil symbol.
pub fn library_slots(sym: &SymbolFile) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for r in &sym.objects {
        match r.head_value().as_str() {
            "sQue" => out.push((r.get_str("kind").unwrap_or_default().trim().to_string(), Vec::new())),
            "qPin" => {
                if let (Some(last), Some(t)) = (out.last_mut(), r.get("text").and_then(|l| l.payload.as_ref())) {
                    last.1.push(crate::text::decode(t));
                }
            }
            _ => {}
        }
    }
    out
}

/// Page slot kinds for library slots: `_0` gets the running number
/// (main contacts L1..L3 keep `_0`).
pub fn numbered_slots(lib: &[(String, Vec<String>)]) -> Vec<String> {
    let mut n = 0;
    lib.iter()
        .map(|(k, _)| {
            let t = slot_type(k);
            let suffix = k.rsplit('_').next().unwrap_or("0");
            if matches!(t, "L1" | "L2" | "L3") {
                k.clone()
            } else {
                n += 1;
                if suffix == "0" {
                    format!("{t}_{n}")
                } else {
                    k.clone()
                }
            }
        })
        .collect()
}

/// Page `Ext` record of a library symbol: drawing stream plus the slot
/// terminal numbers (`qPin`) as texts, as EWF stores coils on pages.
pub fn ext_with_pins(sym: &SymbolFile) -> Record {
    let mut r = sym.ext_record();
    let mut st = crate::style::Style::initial();
    let mut first = true;
    for o in &sym.objects {
        let k = o.head_value();
        crate::style::apply(o, &k, &mut st);
        if k != "qPin" {
            continue;
        }
        let (Some(rect), Some(t)) = (o.get("rect"), o.get("text")) else { continue };
        if first {
            r.lines.push(Line::new(format!("tfont {}", st.get(crate::style::Attr::Tfont).unwrap_or("Helvetica"))));
            first = false;
        }
        r.lines.push(Line::new(format!("tsize {}", crate::num::fmt_num(st.tsize()))));
        r.lines.push(Line::new(format!("tjust {}", st.tjust())));
        r.lines.push(rect.clone());
        r.lines.push(Line { text: format!("Text {}", t.payload.as_ref().map(|p| p.len()).unwrap_or(0)).into_bytes(), payload: t.payload.clone() });
    }
    r
}
