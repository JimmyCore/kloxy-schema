//! Converting projects between formats, and the kloxy store doing what the EWF store does.

mod book;
mod builders;
mod cabinet;
mod cables;
mod captured;
mod company_libraries;
mod drawing;
mod forms;
pub(crate) mod graphics;
mod kloxy;
mod ledger;
mod locks;
mod numbering;
mod parity;
mod paste;
pub(crate) mod pathtags;
mod placed;
mod placing;
mod plant;
mod plc_record;
mod principle;
mod round_trip;
mod rules;
mod settings;
mod symbols;
mod template;
mod undo;

use kxewf::session::Session;
use kxmodel::Sheet;

fn open(tag: &str) -> (Session, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("convert-{tag}"));
    let s = Session::open(p.path()).expect("sample project");
    (s, p)
}

/// The fields in which two models of a sheet differ, with the first differing entry.
fn differences(a: &Sheet, b: &Sheet) -> Vec<String> {
    fn list<T: PartialEq + std::fmt::Debug>(name: &str, a: &[T], b: &[T], out: &mut Vec<String>) {
        if a == b {
            return;
        }
        let k = a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
        out.push(format!("{name} ({} / {}), first at {k}:\n  ewf    {:?}\n  kloxy  {:?}", a.len(), b.len(), a.get(k), b.get(k)));
    }
    fn one<T: PartialEq + std::fmt::Debug>(name: &str, a: &T, b: &T, out: &mut Vec<String>) {
        if a != b {
            out.push(format!("{name}:\n  ewf    {a:?}\n  kloxy  {b:?}"));
        }
    }
    let mut out = Vec::new();
    one("id", &a.id, &b.id, &mut out);
    one("next_id", &a.next_id, &b.next_id, &mut out);
    one("header", &a.header, &b.header, &mut out);
    one("kind", &a.kind, &b.kind, &mut out);
    one("terminal_line", &a.terminal_line, &b.terminal_line, &mut out);
    one("bands", &a.bands, &b.bands, &mut out);
    one("wire_origin", &a.wire_origin, &b.wire_origin, &mut out);
    list("devices", &a.devices, &b.devices, &mut out);
    list("locked_devices", &a.locked_devices, &b.locked_devices, &mut out);
    list("wires", &a.wires, &b.wires, &mut out);
    list("junctions", &a.junctions, &b.junctions, &mut out);
    list("conductors", &a.conductors, &b.conductors, &mut out);
    list("nets", &a.nets, &b.nets, &mut out);
    one("net_index", &a.net_index, &b.net_index, &mut out);
    list("texts", &a.texts, &b.texts, &mut out);
    list("shapes", &a.shapes, &b.shapes, &mut out);
    list("graphics", &a.graphics, &b.graphics, &mut out);
    list("form", &a.form, &b.form, &mut out);
    list("tables", &a.tables, &b.tables, &mut out);
    list("form_items", &a.form_items, &b.form_items, &mut out);
    list("loose_texts", &a.loose_texts, &b.loose_texts, &mut out);
    list("form_boxes", &a.form_boxes, &b.form_boxes, &mut out);
    list("order", &a.order, &b.order, &mut out);
    list("what", &a.what, &b.what, &mut out);
    one("user_locked", &a.user_locked, &b.user_locked, &mut out);
    if out.is_empty() && a != b {
        out.push("index".into());
    }
    out
}
