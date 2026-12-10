//! Device register of an EWF project: tags (`KENNZEICHEN`, `Ken i`) become devices, symbol records (`SYMBOLS`,
//! `Sym i`) their placements. What EWF needs to know for it (keys `ken`, `sym`, `abb`, `que`, `lage`, `pge` …) is only
//! here; domain logic asks `kxmodel::Devices`.

use crate::library::SymbolFile;
use crate::model::KindCode;
use crate::project::{rec_index, Project};
use crate::raw::{Line, Record};
use crate::session::xref::{self, master_of, que_slots};
use kxmodel::{Class, Device, DeviceId, Devices, PlacementId, PlacementInfo, Role};

/// Placement of symbol record `sym` (as the objects of a sheet carry it).
pub fn placement_id(sym: i64) -> PlacementId {
    PlacementId::from_i64(sym)
}

/// Device of tag record `ken`.
pub fn device_id(ken: i64) -> DeviceId {
    DeviceId::from_i64(ken)
}

/// The device register of a project.
pub fn read(p: &Project) -> Devices {
    let devices = p.kens().map(device).collect();
    let placements = p.symbols().map(|r| placement(p, r)).collect();
    Devices::new(devices, placements)
}

fn trimmed(r: &Record, key: &str) -> String {
    r.get_str(key).map(|v| v.trim().to_string()).unwrap_or_default()
}

fn num(r: &Record, key: &str) -> Option<i64> {
    r.get_str(key).and_then(|v| v.trim().parse().ok())
}

/// Channel row of a card overview (`lMod_NNN`): its `mod` names the card.
fn code_is_row(r: &Record) -> bool {
    trimmed(r, "kind").starts_with("lMod_")
}

fn device(r: &Record) -> Device {
    Device { id: device_id(rec_index(r)), tag: trimmed(r, "txt"), class: KindCode::parse(&trimmed(r, "kind")).class(), plant: trimmed(r, "anl"), place: trimmed(r, "ort"), placements: Vec::new() }
}

fn placement(p: &Project, r: &Record) -> PlacementInfo {
    let info = of_record(r);
    let page = num(r, "pge").and_then(|i| p.page_by_index(i)).map(|pg| pg.num).or_else(|| info.location.split('.').next().and_then(|n| n.parse().ok())).unwrap_or(0);
    PlacementInfo { page, ..info }
}

/// A new placement of `sym` with the pin texts `pins`, as the register reads it before it is put on a sheet: without
/// device, sheet, location or main symbol.
pub fn unplaced(sym: &SymbolFile, pins: &[String]) -> PlacementInfo {
    let mut r = Record::new("Sym 0".to_string());
    r.lines.push(Line::new(format!("sign {}", sym.id())));
    r.lines.push(Line::new(format!("kind {}", sym.kind())));
    r.lines.push(Line::new(format!("name {}", sym.name())));
    for a in pins {
        r.lines.push(Line::new(format!("ans {a}")));
    }
    for sk in xref::numbered_slots(&xref::library_slots(sym)) {
        r.lines.push(Line::new(format!("que {sk}")));
        r.lines.push(Line::new("end"));
    }
    of_record(&r)
}

/// A placement as its record reads, without the page.
fn of_record(r: &Record) -> PlacementInfo {
    let code = KindCode::parse(&trimmed(r, "kind"));
    let location = trimmed(r, "lage");
    let texts = (1..=9u8).filter_map(|n| r.get_str(&format!("tx{n}")).map(|t| (n, t.trim().to_string()))).filter(|t| !t.1.is_empty()).collect();
    let name = trimmed(r, "name");
    let pins: Vec<String> = r.get_all("ans").map(|l| l.value_str().trim().to_string()).collect();
    let class = code.class();
    let terminal = (class == Class::Terminal).then(|| crate::estimate::terminal_kind(&name, pins.first().map(String::as_str).unwrap_or("")));
    let cable = (class == Class::Cable && code.role == Role::Main).then(|| crate::estimate::cable_attrs(&trimmed(r, "typ"), &trimmed(r, "txt")));
    let channel = (class == Class::PlcChannel || code_is_row(r)).then(|| crate::estimate::channel_attrs(&trimmed(r, "txt"), &name));
    PlacementInfo {
        id: placement_id(rec_index(r)),
        device: num(r, "ken").filter(|k| *k > 0).map(device_id),
        page: 0,
        location,
        class,
        role: code.role,
        letter: code.letter.clone(),
        symbol: trimmed(r, "sign"),
        name,
        article: trimmed(r, "typ"),
        pins,
        master: master_of(r).filter(|m| *m > 0).map(placement_id),
        partner: num(r, "abb").filter(|a| *a > 0).map(placement_id),
        slots: que_slots(r).into_iter().map(|(k, s)| (k, s.filter(|s| *s > 0).map(placement_id))).collect(),
        texts,
        card: num(r, "mod").filter(|c| *c > 0 && code_is_row(r)).map(placement_id),
        terminal,
        cable,
        channel,
    }
}
