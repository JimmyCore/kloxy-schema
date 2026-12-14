//! Device register of an EWF project: tags (`KENNZEICHEN`, `Ken i`) become devices or cables, symbol records
//! (`SYMBOLS`, `Sym i`) their placements. A tag is a cable when it or its main symbol is of the cable kind; its type
//! data are the type and text of that main symbol. What EWF needs to know for it (keys `ken`, `sym`, `abb`, `que`, `lage`, `pge` …) is only
//! here; domain logic asks `kxmodel::Devices`.

use crate::library::SymbolFile;
use crate::model::KindCode;
use crate::project::{rec_index, Project};
use crate::raw::{Line, Record};
use crate::session::xref::{self, master_of, que_slots};
use kxmodel::{Cable, CableAttrs, CableId, Class, Device, DeviceId, Devices, PlacementId, PlacementInfo, Role};
use std::collections::HashMap;

/// Placement of symbol record `sym` (as the objects of a sheet carry it).
pub fn placement_id(sym: i64) -> PlacementId {
    PlacementId::from_i64(sym)
}

/// Device of tag record `ken`.
pub fn device_id(ken: i64) -> DeviceId {
    DeviceId::from_i64(ken)
}

/// Cable of tag record `ken`.
pub fn cable_id(ken: i64) -> CableId {
    CableId::from_i64(ken)
}

/// The device register of a project.
pub fn read(p: &Project) -> Devices {
    read_with(p, &|_, _| None)
}

/// Do the symbols of the library `symbol` is of carry the type of their device (a PLC unit of the company library)?
pub fn has_library_type(symbol: &str) -> bool {
    symbol.starts_with("SPR")
}

/// The register, where a PLC unit of the library without a type in its `Sym` record takes the type of its symbol on the sheet
/// (`typ_on_sheet(page, symbol)`; set when it comes from the library).
pub fn read_with(p: &Project, typ_on_sheet: &dyn Fn(i64, i64) -> Option<String>) -> Devices {
    let mut placements: Vec<PlacementInfo> = Vec::new();
    // type data of each cable tag, from its first main symbol
    let mut cable_attrs: HashMap<i64, CableAttrs> = HashMap::new();
    for r in p.symbols() {
        let mut info = placement(p, r);
        if info.article.is_empty() && info.role == Role::Main && has_library_type(&info.symbol) {
            info.article = typ_on_sheet(info.page, rec_index(r)).filter(|t| !t.starts_with('<')).unwrap_or_default();
        }
        if let (Some(ken), Class::Cable, Role::Main) = (info.device, info.class, info.role) {
            cable_attrs.entry(ken.as_i64()).or_insert_with(|| crate::estimate::cable_attrs(&trimmed(r, "typ"), &trimmed(r, "txt")));
        }
        placements.push(info);
    }
    let mut devices = Vec::new();
    let mut cables = Vec::new();
    for r in p.kens() {
        let d = device(r);
        let ken = d.id.as_i64();
        if d.class == Class::Cable || cable_attrs.contains_key(&ken) {
            let attrs = cable_attrs.remove(&ken).unwrap_or_default();
            cables.push(Cable { id: cable_id(ken), tag: d.tag, plant: d.plant, place: d.place, attrs, cores: Vec::new(), placements: Vec::new() });
        } else {
            devices.push(d);
        }
    }
    let is_cable: std::collections::HashSet<CableId> = cables.iter().map(|c: &Cable| c.id).collect();
    for pl in &mut placements {
        if let Some(c) = pl.device.map(|d| cable_id(d.as_i64())).filter(|c| is_cable.contains(c)) {
            pl.device = None;
            pl.cable = Some(c);
        }
    }
    Devices::new(devices, cables, placements)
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
    // a PLC unit of the library is of the type its symbol shows
    if has_library_type(&sym.id()) {
        if let Some(t) = sym.objects.iter().find(|o| o.head_value() == "Symb").and_then(|o| o.get_str("typ")).map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && !t.starts_with('<')) {
            r.lines.push(Line::new(format!("typ {t}")));
        }
    }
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
    let channel = (class == Class::PlcChannel || code_is_row(r)).then(|| crate::estimate::channel_attrs(&trimmed(r, "txt"), &name));
    PlacementInfo {
        id: placement_id(rec_index(r)),
        device: num(r, "ken").filter(|k| *k > 0).map(device_id),
        cable: None,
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
        channel,
    }
}
