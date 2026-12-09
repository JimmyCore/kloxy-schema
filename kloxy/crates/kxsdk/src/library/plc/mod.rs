//! Company library „Firma SPS“: PLC symbols generated from the manufacturer records (`kxplc`), drawn like the
//! representation of distributed devices in IEC 61082-1: one **main representation** per device with the
//! cross-references to its parts, and **secondary representations** where the parts are used.
//!
//! - Group C, station: one symbol per CPU and module holder type ([`MAIN_KIND`]). A row per slot; every row is a
//!   contact slot of type [`kxewf::session::xref::CARD_SLOT`] that points to the overview of the card in that
//!   slot and shows its tag, type and place („-A1.3 PCD3.W340  /31.2“).
//! - Group U, card overviews: one symbol per module type ([`MAIN_KIND`]), main representation of the card: header
//!   with tag, type, slot and address range; a row per terminal (terminal, channel, possible signals); a contact
//!   slot per channel whose text is the place where the channel is drawn; supply and common terminals that no
//!   channel uses are real connection points on the left edge.
//! - Group K, channel boxes: secondary representation of one channel in a dash-dot PLC box (IEC 60617-02-01-04,
//!   boundary of a functional unit). Kinds `LKon_S1` … : a box with the card's tag goes to the slot of its channel
//!   on the card overview (the native contact mirror of the format), takes the terminal numbers from there and
//!   shows the place of the overview (`sLge`).
//!
//! Fields of a box: `sKen` card tag, `sLge` place of the card overview, `sBez` channel, `sTx4` address, `sTx3`
//! signal and setting, `sTx1` data point, `sTx2` function text. Empty fields show a grey hint on the screen
//! ([`hint`]), never on paper.
//!
//! Symbol ids are stable: overviews and station symbols keep their number in `<library>/ids.json` (new types are
//! appended), so drawings that use a symbol never point to another module after an update.

use kxewf::raw::{Line, Record};
use kxewf::symwrite::{write_library, DrawText, FieldSpec, GroupSpec, PinSpec, SymbolSpec};
use kxplc::model::{Channel, Kind, ModuleKind, ModuleType, Role};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod iec;
mod native;

pub use iec::*;
pub use native::*;

pub const LIB_NAME: &str = "Firma SPS";
pub const SECTOR: (&str, &str) = ("SP", "SPS");
/// Bump when the drawing of the generated symbols changes: the library is written again.
pub const GENERATION: u32 = 11;

/// Channel boxes (group K).
pub const TILE_ONE: &str = "SPK001";
pub const TILE_TWO: &str = "SPK002";
pub const TILE_RELAY: &str = "SPK003";
pub const TILE_CHANGEOVER: &str = "SPK004";
/// DO and AO: same shape as DI and AI, own symbol (the box says what it is)
pub const TILE_DO: &str = "SPK005";
pub const TILE_AO: &str = "SPK006";
/// all channel boxes
pub const TILES: [&str; 6] = [TILE_ONE, TILE_DO, TILE_TWO, TILE_AO, TILE_RELAY, TILE_CHANGEOVER];

/// Does a channel of this kind fit the box? Inputs on DI/AI, outputs on DO/AO/relay; the shape (number of pins) is
/// swapped when assigning, the direction is not.
pub fn box_fits(tile: &str, kind: Kind) -> bool {
    match tile.trim() {
        TILE_ONE => matches!(kind, Kind::Di | Kind::Ui | Kind::Uio),
        TILE_TWO => matches!(kind, Kind::Ai | Kind::Ui),
        TILE_AO => matches!(kind, Kind::Ao),
        TILE_DO | TILE_RELAY | TILE_CHANGEOVER => matches!(kind, Kind::Do | Kind::Relay | Kind::Triac | Kind::Uio),
        _ => false,
    }
}

/// Kind of the main representations (station, card): a device with contact slots.
pub const MAIN_KIND: &str = "MKon_A";

/// Contact type of a box shape (kind `LKon_<type>`, slot `<type>_0` on the card overview).
pub fn slot_type(tile: &str) -> &'static str {
    match tile {
        TILE_TWO | TILE_AO => "S2",
        TILE_RELAY => "SR",
        TILE_CHANGEOVER => "SW",
        _ => "S1",
    }
}

/// Does a library id belong to this library?
pub fn is_plc_symbol(id: &str) -> bool {
    id.starts_with("SPK") || id.starts_with("SPU") || id.starts_with("SPC")
}

/// What a PLC symbol on a page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlcRole {
    Station,
    Card,
    Channel,
}

pub fn role_of(id: &str) -> Option<PlcRole> {
    match id.get(..3)? {
        "SPC" => Some(PlcRole::Station),
        "SPU" => Some(PlcRole::Card),
        "SPK" => Some(PlcRole::Channel),
        _ => None,
    }
}

/// Grey screen hint for an empty field of a PLC symbol (what belongs there).
pub fn hint(role: PlcRole, field: &kxmodel::Field) -> Option<&'static str> {
    use kxmodel::Field as F;
    Some(match (role, field) {
        (PlcRole::Channel, F::Tag) => "BMK Karte",
        (PlcRole::Channel, F::Location) => "/Karte",
        (PlcRole::Channel, F::Desc) => "Kanal",
        (PlcRole::Channel, F::Text(4)) => "Adresse",
        (PlcRole::Channel, F::Text(3)) => "Signal",
        (PlcRole::Channel, F::Text(1)) => "Datenpunkt",
        (PlcRole::Channel, F::Text(2)) => "Funktionstext",
        (PlcRole::Card, F::Tag) => "BMK Karte",
        (PlcRole::Card, F::Text(4)) => "Steckplatz, Adressen",
        (PlcRole::Card, F::Location) => "/Station",
        (PlcRole::Station, F::Tag) => "BMK Station",
        (PlcRole::Station, F::Desc) => "Bezeichnung",
        (PlcRole::Station, F::Text(4)) => "Busadresse",
        _ => return None,
    })
}

/// Ids of the card symbols (`SPM…`) and CPU/holder symbols (`SPR…`) per type, in `<root>/ids_native.json` (stable).
fn native_ids(root: &Path, mods: &[&ModuleType]) -> BTreeMap<String, String> {
    let file = root.join("ids_native.json");
    let mut ids: BTreeMap<String, String> = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for (pre, station) in [("SPM", false), ("SPR", true)] {
        let mut next = ids.values().filter_map(|v| v.strip_prefix(pre).and_then(|x| x.parse::<u32>().ok())).max().unwrap_or(0) + 1;
        for m in mods.iter().filter(|m| (prefix_of(m) == "SPC") == station) {
            let key = format!("{pre}:{}", m.typ);
            if let std::collections::btree_map::Entry::Vacant(e) = ids.entry(key) {
                e.insert(format!("{pre}{next:03}"));
                next += 1;
            }
        }
    }
    ids
}

/// Symbol id of the card (`SPM…`) or CPU/holder (`SPR…`) in the new representation (after [`ensure_library`]).
pub fn native_id(company_dir: &Path, typ: &str) -> Option<String> {
    let t = std::fs::read_to_string(library_root(company_dir).join("ids_native.json")).ok()?;
    let ids: BTreeMap<String, String> = serde_json::from_str(&t).ok()?;
    ids.get(&format!("SPM:{typ}")).or_else(|| ids.get(&format!("SPR:{typ}"))).cloned()
}

/// Ids of overviews (`SPU001` …) and station symbols (`SPC001` …), kept in `<root>/ids.json`.
fn symbol_ids(root: &Path, mods: &[&ModuleType]) -> BTreeMap<String, String> {
    let file = root.join("ids.json");
    let mut ids: BTreeMap<String, String> = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for pre in ["SPU", "SPC"] {
        let mut next = ids.values().filter_map(|v| v.strip_prefix(pre).and_then(|x| x.parse::<u32>().ok())).max().unwrap_or(0) + 1;
        for m in mods.iter().filter(|m| prefix_of(m) == pre) {
            if !ids.contains_key(&m.typ) {
                ids.insert(m.typ.clone(), format!("{pre}{next:03}"));
                next += 1;
            }
        }
    }
    ids
}

fn prefix_of(m: &ModuleType) -> &'static str {
    if matches!(m.kind, ModuleKind::Cpu | ModuleKind::Holder) {
        "SPC"
    } else {
        "SPU"
    }
}

/// Modules that get a symbol: everything with terminals that sits in a slot or is a RIO module (overview), every CPU
/// and module holder with slots (station symbol).
fn drawn(cat: &kxplc::Catalog) -> Vec<&ModuleType> {
    let mut v: Vec<&ModuleType> =
        cat.all().iter().filter(|m| ((m.kind.slotted() || m.kind == ModuleKind::Rio) && !m.terminals.is_empty()) || (matches!(m.kind, ModuleKind::Cpu | ModuleKind::Holder) && m.slots > 0)).collect();
    v.sort_by(|a, b| a.typ.cmp(&b.typ));
    v
}

/// Library folder of the generated PLC symbols.
pub fn library_root(company_dir: &Path) -> PathBuf {
    company_dir.join("Symbole").join(format!("{LIB_NAME}.ewl"))
}

/// Writes the library when it is missing, older than [`GENERATION`] or when the catalog has new module types.
/// Returns the library folder and whether it was written.
pub fn ensure_library(company_dir: &Path, cat: &kxplc::Catalog) -> std::io::Result<(PathBuf, bool)> {
    let root = library_root(company_dir);
    let mods = drawn(cat);
    let stamp = format!("{GENERATION} {}", mods.len());
    let current = std::fs::read_to_string(root.join("generation.txt")).unwrap_or_default();
    if root.join("_index.txt").is_file() && current.trim() == stamp {
        return Ok((root, false));
    }
    std::fs::create_dir_all(&root)?;
    let ids = symbol_ids(&root, &mods);
    let (mut cards, mut stations) = (Vec::new(), Vec::new());
    for m in &mods {
        let id = ids[&m.typ].clone();
        match prefix_of(m) {
            "SPC" => stations.push((id[3..].to_string(), station_symbol(&id, m))),
            _ => cards.push((id[3..].to_string(), overview(&id, m))),
        }
    }
    let nids = native_ids(&root, &mods);
    let (mut ncards, mut nstations) = (Vec::new(), Vec::new());
    for m in &mods {
        if prefix_of(m) == "SPC" {
            let id = nids[&format!("SPR:{}", m.typ)].clone();
            nstations.push((id[3..].to_string(), native_station(&id, m)));
        } else if m.kind.slotted() && !m.channels.is_empty() {
            let id = nids[&format!("SPM:{}", m.typ)].clone();
            ncards.push((id[3..].to_string(), native_card(&id, m)));
        }
    }
    let (boxes, rows, refs) = native_fixed();
    let groups = vec![
        GroupSpec { code: "B".into(), name: "SPS-Boxen".into(), symbols: boxes },
        GroupSpec { code: "Z".into(), name: "SPS-Kanalzeilen".into(), symbols: rows },
        GroupSpec { code: "M".into(), name: "SPS-Karten".into(), symbols: ncards },
        GroupSpec { code: "R".into(), name: "SPS-CPU und Träger".into(), symbols: nstations },
        GroupSpec { code: "V".into(), name: "SPS-Kartenverweis".into(), symbols: refs },
        GroupSpec { code: "C".into(), name: "SPS-Station".into(), symbols: stations },
        GroupSpec { code: "U".into(), name: "SPS-Kartenübersicht".into(), symbols: cards },
        GroupSpec { code: "K".into(), name: "SPS-Kanäle".into(), symbols: tiles() },
        GroupSpec { code: "N".into(), name: "Speisung".into(), symbols: vec![("001".into(), supply())] },
    ];
    let root = write_library(&company_dir.join("Symbole"), LIB_NAME, SECTOR, &groups)?;
    std::fs::write(root.join("ids.json"), serde_json::to_string_pretty(&ids).map_err(std::io::Error::other)?)?;
    std::fs::write(root.join("ids_native.json"), serde_json::to_string_pretty(&nids).map_err(std::io::Error::other)?)?;
    std::fs::write(root.join("generation.txt"), stamp)?;
    Ok((root, true))
}

/// Symbol id of the card overview of a module type (after [`ensure_library`]).
pub fn overview_id(company_dir: &Path, typ: &str) -> Option<String> {
    let t = std::fs::read_to_string(library_root(company_dir).join("ids.json")).ok()?;
    let ids: BTreeMap<String, String> = serde_json::from_str(&t).ok()?;
    ids.get(typ).cloned()
}

/// All symbol ids with their module type (card overviews and stations), from `ids.json`: read once, ask often.
pub fn symbol_types(company_dir: &Path) -> std::collections::HashMap<String, String> {
    std::fs::read_to_string(library_root(company_dir).join("ids.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<BTreeMap<String, String>>(&t).ok())
        .map(|ids| ids.into_iter().map(|(typ, id)| (id, typ)).collect())
        .unwrap_or_default()
}

/// Inverse: which module type a symbol id belongs to (card overview or station), from `ids.json`.
pub fn typ_of_symbol(company_dir: &Path, id: &str) -> Option<String> {
    let t = std::fs::read_to_string(library_root(company_dir).join("ids.json")).ok()?;
    let ids: BTreeMap<String, String> = serde_json::from_str(&t).ok()?;
    ids.into_iter().find(|(_, v)| v == id.trim()).map(|(k, _)| k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxewf::library::{Library, SymbolFile};
    use kxewf::session::xref::{library_slots, CARD_SLOT};

    #[test]
    fn library_is_written_readable_and_stable() {
        let dir = std::env::temp_dir().join(format!("kxsdk-plcsym-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cat = kxplc::Catalog::bundled();
        let (root, written) = ensure_library(&dir, cat).unwrap();
        assert!(written);
        let lib = Library::open(&root);
        for id in TILES {
            let p = lib.find(id).unwrap_or_else(|| panic!("{id} fehlt"));
            let s = SymbolFile::load(&p).unwrap();
            assert_eq!(s.raw.to_bytes(), std::fs::read(&p).unwrap(), "round trip {id}");
            assert!(s.kind().starts_with("LKon_S"), "{id}: {}", s.kind());
        }
        // card overview: one slot per channel with the channel's terminals, common terminals not as pins
        let w340 = overview_id(&dir, "PCD3.W340").unwrap();
        let s = SymbolFile::load(&lib.find(&w340).unwrap()).unwrap();
        assert_eq!(s.kind(), MAIN_KIND);
        let slots = library_slots(&s);
        assert_eq!(slots.len(), 8);
        assert_eq!(slots[3], ("S2_0".to_string(), vec!["3".to_string(), "8".to_string()]));
        let pins: Vec<String> = s.pins().into_iter().map(|(n, _)| n).collect();
        assert!(!pins.iter().any(|p| p == "3" || p == "8"), "{pins:?}");
        // DO card: supply terminals are connection points
        let a400 = SymbolFile::load(&lib.find(&overview_id(&dir, "PCD3.A400").unwrap()).unwrap()).unwrap();
        let pins: Vec<String> = a400.pins().into_iter().map(|(n, _)| n).collect();
        assert_eq!(pins, ["8", "9"]);
        // station symbol: a card slot per slot
        let cpu = SymbolFile::load(&lib.find(&overview_id(&dir, "PCD3.M5540").unwrap()).unwrap()).unwrap();
        let cs = library_slots(&cpu);
        assert_eq!(cs.len(), 4);
        assert!(cs.iter().all(|(k, _)| k == &format!("{CARD_SLOT}_0")));
        // second call: nothing to do, ids unchanged
        let (_, again) = ensure_library(&dir, cat).unwrap();
        assert!(!again);
        assert_eq!(overview_id(&dir, "PCD3.W340").unwrap(), w340);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Representation as in the user schematic: kinds, pins, terminals of the channel rows and at the bottom of the card.
    #[test]
    fn native_symbols_have_the_kinds_and_terminals_of_the_user_schema() {
        let dir = std::env::temp_dir().join(format!("kxsdk-plcnative-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cat = kxplc::Catalog::bundled();
        let (root, _) = ensure_library(&dir, cat).unwrap();
        let lib = Library::open(&root);
        let load = |id: &str| {
            let p = lib.find(id).unwrap_or_else(|| panic!("{id} fehlt"));
            let s = SymbolFile::load(&p).unwrap();
            assert_eq!(s.raw.to_bytes(), std::fs::read(&p).unwrap(), "round trip {id}");
            s
        };
        for (id, pins) in [(BOX_DOWN, 1), (BOX_DOWN_TWO, 2), (BOX_UP, 1), (BOX_UP_TWO, 2)] {
            let b = load(id);
            assert_eq!(b.kind(), "LAbb_inp");
            assert_eq!(b.pins().len(), pins, "{id}");
        }
        assert_eq!(load(BOX_DOWN).pins()[0].1, [0.0, 0.0], "Box unten: Klemme im Ursprung");
        assert_eq!(load(ROW_ONE).kind(), "lMod_000");
        assert_eq!(load(ROW_TWO).pins().len(), 2);
        assert_eq!(load(SLOT_REF).kind(), "LGer");
        // card W380: channel row with signal and own GND, at the bottom the four common GND
        let w380 = cat.get("PCD2.W380").unwrap();
        assert_eq!(row_terminals(w380, &w380.channels[0]), vec!["X0.0".to_string(), "X0.1".to_string()]);
        let card = load(&native_id(&dir, "PCD2.W380").unwrap());
        assert_eq!(card.kind(), "MMod_D");
        let pins: Vec<String> = card.pins().into_iter().map(|(n, _)| n).collect();
        assert_eq!(pins, ["X0.8", "X0.9", "X1.8", "X1.9"]);
        // E165: 16 channels with one terminal, at the bottom L L - -
        let e165 = cat.get("PCD2.E165").unwrap();
        assert!(e165.channels.iter().all(|c| row_terminals(e165, c).len() == 1));
        assert_eq!(load(&native_id(&dir, "PCD2.E165").unwrap()).pins().len(), 4);
        // CPU and holder
        assert_eq!(load(&native_id(&dir, "PCD2.M5560").unwrap()).kind(), "MMod_K");
        assert_eq!(load(&native_id(&dir, "PCD2.C2000").unwrap()).kind(), "MGer_K");
        // ids stay on the next write
        let before = native_id(&dir, "PCD2.W380");
        std::fs::remove_file(root.join("generation.txt")).unwrap();
        ensure_library(&dir, cat).unwrap();
        assert_eq!(native_id(&dir, "PCD2.W380"), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn channel_slots_follow_the_channel_order() {
        let cat = kxplc::Catalog::bundled();
        let w340 = cat.get("PCD3.W340").unwrap();
        assert_eq!(channel_slot(w340, "E0"), Some(0));
        assert_eq!(channel_slot(w340, "e7"), Some(7));
        assert_eq!(channel_slot(w340, "E9"), None);
        assert_eq!(role_of("SPK002"), Some(PlcRole::Channel));
        assert_eq!(hint(PlcRole::Channel, &kxmodel::Field::Text(2)), Some("Funktionstext"));
        assert_eq!(hint(PlcRole::Channel, &kxewf::model::field_from_kind("sTx4").unwrap()), Some("Adresse"));
    }

    #[test]
    fn tiles_follow_the_channel() {
        let cat = kxplc::Catalog::bundled();
        let w340 = cat.get("PCD3.W340").unwrap();
        assert_eq!(tile_for(w340, w340.channel("E3").unwrap()), (TILE_TWO, vec!["3".to_string(), "8".to_string()]));
        let w305 = cat.get("PCD3.W305").unwrap();
        assert_eq!(tile_for(w305, w305.channel("E3").unwrap()).1, vec!["6".to_string(), "7".to_string()]);
        let e110 = cat.get("PCD3.E110").unwrap();
        assert_eq!(tile_for(e110, e110.channel("E0").unwrap()), (TILE_ONE, vec!["0".to_string()]));
        let a251 = cat.get("PCD3.A251").unwrap();
        assert_eq!(tile_for(a251, a251.channel("A1").unwrap()), (TILE_CHANGEOVER, vec!["5".to_string(), "4".to_string(), "3".to_string()]));
        let a200 = cat.get("PCD3.A200").unwrap();
        assert_eq!(tile_for(a200, a200.channel("A1").unwrap()), (TILE_RELAY, vec!["2".to_string(), "3".to_string()]));
        let w525 = cat.get("PCD3.W525").unwrap();
        assert_eq!(tile_for(w525, w525.channel("A1").unwrap()), (TILE_AO, vec!["10".to_string(), "11".to_string()]));
    }
}
