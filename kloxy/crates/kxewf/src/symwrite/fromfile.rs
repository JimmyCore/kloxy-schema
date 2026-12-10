//! Reading an existing symbol into its editable form.

use super::spec::{FieldSpec, PinSpec, SymbolSpec};
use crate::library::SymbolFile;
use crate::num::parse_nums;
use crate::style::{Attr, Style};

pub(crate) const FIELD_KINDS: &[&str] = &["sKen", "sOrt", "sTyp", "sBez", "sTx1", "sTx2", "sTx3", "sTx4", "sBem", "sLge"];

/// An existing symbol in editable form: fields and connections with their resolved sizes (style
/// values are sticky in the object list), the drawing and any other objects taken over verbatim.
pub fn spec_from_file(sym: &SymbolFile) -> SymbolSpec {
    // drawing: everything after `stream` (the default style lines are written again anyway)
    let mut raw_stream = Vec::new();
    let mut in_stream = false;
    for l in &sym.graphic {
        if in_stream {
            // the origin line is written by `symbol_bytes`
            if raw_stream.is_empty() && l.is("pt 0 0") {
                continue;
            }
            raw_stream.push(l.clone());
        } else if l.is("stream") {
            in_stream = true;
        }
    }
    let mut st = Style::initial();
    let (mut fields, mut pins, mut extra, mut ports) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut typ = String::new();
    for r in &sym.objects {
        let k = r.head_value();
        crate::style::apply(r, &k, &mut st);
        let rect = r.get("rect").map(|l| parse_nums(l.value())).filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]]);
        let text = r.get("text").and_then(|l| l.payload.as_ref()).map(|p| crate::text::payload_to_display(&crate::text::decode(p))).unwrap_or_default();
        let size = st.get(Attr::Tsize).and_then(|v| v.trim().parse().ok()).unwrap_or(12.0);
        let just = st.get(Attr::Tjust).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        match k.as_str() {
            "Symb" => typ = r.get_str("typ").map(|t| t.trim().to_string()).unwrap_or_default(),
            "sPnt" => {
                if let Some(pt) = r.get("pt").map(|l| parse_nums(l.value())).filter(|v| v.len() >= 2) {
                    ports.push([pt[0], pt[1]]);
                }
            }
            "sAns" => {
                let pt = r.get("pt").map(|l| parse_nums(l.value())).filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]).unwrap_or([0.0, 0.0]);
                pins.push(PinSpec { name: text, pt, rect: rect.unwrap_or([pt[0] + 2.0, pt[1] - 13.0, 15.0, 12.0]), size, just, style: Some(st.clone()) });
            }
            k if FIELD_KINDS.contains(&k) => fields.push(FieldSpec { kind: k.to_string(), rect: rect.unwrap_or([0.0, 0.0, 60.0, size]), size, just, sample: text, style: Some(st.clone()) }),
            _ => extra.push(r.clone()),
        }
    }
    SymbolSpec { id: sym.id(), name: sym.name(), kind: sym.kind(), frame: sym.frame(), stream: Vec::new(), texts: Vec::new(), typ, fields, pins, raw_stream, shapes: None, extra, ports }
}
