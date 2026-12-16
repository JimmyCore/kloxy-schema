//! Company library „Firma SPS“: PLC symbols generated from the manufacturer records (`kxplc`), drawn as in the
//! EWF format: the I/O box where a channel is used (one per number of terminals), a card symbol per module type, CPU
//! and holder symbols with their slot references, and the supply. The channel rows of a card page are drawn by the
//! card page, not taken from the library.
//!
//! Symbol ids are stable: cards and CPUs keep their number in `<library>/ids_native.json` (new types are appended),
//! so drawings that use a symbol never point to another module after an update.

use kxewf::raw::{Line, Record};
use kxewf::symwrite::{drop_groups, drop_items, write_library, DrawText, FieldSpec, GroupSpec, PinSpec, SymbolSpec};
use kxplc::model::{Channel, ModuleKind, ModuleType};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod common;
mod native;

pub use common::*;
pub use native::*;

pub const LIB_NAME: &str = "Firma SPS";
pub const SECTOR: (&str, &str) = ("SP", "SPS");
/// Bump when the drawing of the generated symbols changes: the library is written again.
pub const GENERATION: u32 = 13;

/// Does a library id belong to this library?
pub fn is_plc_symbol(id: &str) -> bool {
    ["SPB", "SPZ", "SPM", "SPR", "SPV"].iter().any(|p| id.starts_with(p))
}

/// What a PLC symbol on a page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlcRole {
    Card,
    Channel,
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

fn prefix_of(m: &ModuleType) -> &'static str {
    if matches!(m.kind, ModuleKind::Cpu | ModuleKind::Holder) {
        "SPC"
    } else {
        "SPU"
    }
}

/// Modules that get a symbol: every card with channels, every CPU and module holder with slots.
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
    // one writer at a time: parallel callers (tests, several windows) must not rewrite the same folder at once
    static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let root = library_root(company_dir);
    let mods = drawn(cat);
    let stamp = format!("{GENERATION} {}", mods.len());
    let current = std::fs::read_to_string(root.join("generation.txt")).unwrap_or_default();
    if root.join("_index.txt").is_file() && current.trim() == stamp {
        return Ok((root, false));
    }
    std::fs::create_dir_all(&root)?;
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
    let (boxes, refs) = native_fixed();
    let groups = vec![
        GroupSpec { code: "B".into(), name: "SPS-E/A".into(), symbols: boxes },
        GroupSpec { code: "M".into(), name: "SPS-Karten".into(), symbols: ncards },
        GroupSpec { code: "R".into(), name: "SPS-CPU und Träger".into(), symbols: nstations },
        GroupSpec { code: "V".into(), name: "SPS-Kartenverweis".into(), symbols: refs },
        GroupSpec { code: "N".into(), name: "Speisung".into(), symbols: vec![("001".into(), supply())] },
    ];
    let root = write_library(&company_dir.join("Symbole"), LIB_NAME, SECTOR, &groups)?;
    // station, card overview, channel tiles, channel rows and the up boxes of an older generation
    drop_groups(&root, SECTOR.0, &["C", "U", "K", "Z"])?;
    drop_items(&root, SECTOR.0, "B", &["003", "004"])?;
    let _ = std::fs::remove_file(root.join("ids.json"));
    std::fs::write(root.join("ids_native.json"), serde_json::to_string_pretty(&nids).map_err(std::io::Error::other)?)?;
    std::fs::write(root.join("generation.txt"), stamp)?;
    Ok((root, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxewf::library::SymbolFile;
    use kxmodel::library::Library;

    /// Several threads asking for the library of one new folder write it once and all find it complete.
    #[test]
    fn parallel_callers_get_one_complete_library() {
        let dir = std::env::temp_dir().join(format!("kxsdk-plcparallel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cat = kxplc::Catalog::bundled();
        let written: Vec<bool> = std::thread::scope(|s| {
            let all: Vec<_> = (0..6).map(|_| s.spawn(|| ensure_library(&dir, cat).expect("library").1)).collect();
            all.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(written.iter().filter(|w| **w).count(), 1, "{written:?}");
        assert!(native_id(&dir, "PCD2.E110").is_some());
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
        for (id, pins) in [(BOX_ONE, 1), (BOX_TWO, 2), (BOX_CHANGEOVER, 3)] {
            let b = load(id);
            assert_eq!(b.kind(), "LAbb_inp");
            assert_eq!(b.pins().len(), pins, "{id}");
            assert_eq!(box_for(pins), id);
        }
        assert_eq!(load(BOX_ONE).pins()[0].1, [0.0, 0.0], "terminal in the origin");
        assert_eq!(kxewf::symwrite::read_groups(&root, SECTOR.0).iter().filter(|g| g.0 == "B").count(), 1);
        assert_eq!(kxewf::symwrite::read_items(&root.join(SECTOR.0).join("B")), ["001", "002", "005"]);
        for pins in 1..=3 {
            let row = SymbolFile::parse(&kxewf::symwrite::symbol_bytes(&row_symbol(pins))).unwrap();
            assert_eq!((row.kind(), row.pins().len()), ("lMod_000".to_string(), pins));
        }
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

    /// Groups of an older generation go when nobody changed them; a changed one stays.
    #[test]
    fn old_groups_are_removed_unless_changed() {
        let dir = std::env::temp_dir().join(format!("kxsdk-plcold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cat = kxplc::Catalog::bundled();
        let (root, _) = ensure_library(&dir, cat).unwrap();
        let old = |code: &str| GroupSpec { code: code.into(), name: code.into(), symbols: vec![("001".into(), supply())] };
        let up = GroupSpec { code: "B".into(), name: "SPS-E/A".into(), symbols: vec![("003".into(), supply())] };
        write_library(&dir.join("Symbole"), LIB_NAME, SECTOR, &[old("K"), old("U"), up]).unwrap();
        std::fs::write(root.join(SECTOR.0).join("U").join("001.ews"), b"changed").unwrap();
        std::fs::remove_file(root.join("generation.txt")).unwrap();
        ensure_library(&dir, cat).unwrap();
        let groups: Vec<String> = kxewf::symwrite::read_groups(&root, SECTOR.0).into_iter().map(|g| g.0).collect();
        assert!(!groups.contains(&"K".to_string()) && !root.join(SECTOR.0).join("K").exists(), "{groups:?}");
        assert!(groups.contains(&"U".to_string()), "{groups:?}");
        assert!(groups.contains(&"B".to_string()));
        assert_eq!(kxewf::symwrite::read_items(&root.join(SECTOR.0).join("B")), ["001", "002", "005"], "the old up box goes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hints_name_the_box_fields() {
        assert!(is_plc_symbol(BOX_ONE) && !is_plc_symbol("SPK001"));
        assert_eq!(hint(PlcRole::Channel, &kxmodel::Field::Text(2)), Some("Funktionstext"));
        assert_eq!(hint(PlcRole::Channel, &kxmodel::kindcode::field_from_kind("sTx4").unwrap()), Some("Adresse"));
    }
}
