//! Geräteverzeichnis eines EWF-Projekts (Regel M3): Kennzeichen (`KENNZEICHEN`, `Ken i`) werden Geräte,
//! Symboldatensätze (`SYMBOLS`, `Sym i`) ihre Darstellungen. Was EWF dazu wissen muss (Schlüssel `ken`, `sym`, `abb`,
//! `que`, `lage`, `pge` …), steht nur hier; die Fachlogik fragt `kxmodel::Devices`.

use crate::model::KindCode;
use crate::project::{rec_index, Project};
use crate::raw::{RawFile, Record, Section};
use crate::session::xref::{master_of, que_slots};
use kxmodel::{Device, DeviceId, Devices, PlacementId, PlacementInfo};

/// Darstellung zum Symboldatensatz `sym` (wie ihn die Objekte eines Blatts tragen).
pub fn placement_id(sym: i64) -> PlacementId {
    PlacementId::from_i64(sym)
}

/// Gerät zum Kennzeichen `ken`.
pub fn device_id(ken: i64) -> DeviceId {
    DeviceId::from_i64(ken)
}

/// Die Abschnitte der Projektdatei, aus denen das Verzeichnis entsteht; ändern sie sich, ist es neu zu bauen.
pub(crate) const SECTIONS: [&str; 3] = ["PAGES", "KENNZEICHEN", "SYMBOLS"];

/// Abschnitte, aus denen `read` liest (für den Zwischenspeicher der `Session`).
pub(crate) fn sources(main: &RawFile) -> Vec<Option<Section>> {
    SECTIONS.iter().map(|s| main.section(s).cloned()).collect()
}

/// Das Geräteverzeichnis eines Projekts.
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

/// Kanalzeile einer Kartenübersicht (`lMod_NNN`): ihr `mod` nennt die Karte.
fn code_is_row(r: &Record) -> bool {
    trimmed(r, "kind").starts_with("lMod_")
}

fn device(r: &Record) -> Device {
    Device { id: device_id(rec_index(r)), tag: trimmed(r, "txt"), class: KindCode::parse(&trimmed(r, "kind")).class(), plant: trimmed(r, "anl"), place: trimmed(r, "ort"), placements: Vec::new() }
}

fn placement(p: &Project, r: &Record) -> PlacementInfo {
    let code = KindCode::parse(&trimmed(r, "kind"));
    let location = trimmed(r, "lage");
    let page = num(r, "pge").and_then(|i| p.page_by_index(i)).map(|pg| pg.num).or_else(|| location.split('.').next().and_then(|n| n.parse().ok())).unwrap_or(0);
    let texts = (1..=9u8).filter_map(|n| r.get_str(&format!("tx{n}")).map(|t| (n, t.trim().to_string()))).filter(|t| !t.1.is_empty()).collect();
    PlacementInfo {
        id: placement_id(rec_index(r)),
        device: num(r, "ken").filter(|k| *k > 0).map(device_id),
        page,
        location,
        class: code.class(),
        role: code.role,
        letter: code.letter.clone(),
        symbol: trimmed(r, "sign"),
        name: trimmed(r, "name"),
        article: trimmed(r, "typ"),
        pins: r.get_all("ans").map(|l| l.value_str().trim().to_string()).collect(),
        master: master_of(r).filter(|m| *m > 0).map(placement_id),
        partner: num(r, "abb").filter(|a| *a > 0).map(placement_id),
        slots: que_slots(r).into_iter().map(|(k, s)| (k, s.filter(|s| *s > 0).map(placement_id))).collect(),
        texts,
        card: num(r, "mod").filter(|c| *c > 0 && code_is_row(r)).map(placement_id),
    }
}
