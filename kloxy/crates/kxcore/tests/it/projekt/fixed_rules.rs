//! What companies do differently is a setting; what is left of the constants is a decided fixed rule with a row in the list
//! of fixed rules. The inventory below names each such constant and where it went; the tests check that the code, the
//! registry and the list agree. The number of entries left fixed must not grow without a decision.

use kxcore::settings;
use std::path::{Path, PathBuf};

enum Decision {
    /// the constant is the default of this setting, or went into it
    Setting(&'static str),
    /// stays fixed, with a row in the list of fixed rules
    Fixed,
}
use Decision::*;

/// (name in the source, file below `crates/`, decision)
const INVENTORY: [(&str, &str, Decision); 20] = [
    ("default_rail_sets", "kxsdk/src/wiring/rails.rs", Setting("electrical.rail_sets")),
    ("SIGNALS", "kxcatalog/src/model.rs", Setting("catalog.signal_kinds")),
    ("ConductorColours", "kxmodel/src/norm_rules/colours.rs", Setting("norm.conductor_colours")),
    ("DocumentProfile", "kxmodel/src/norm_rules/documents.rs", Setting("norm.document_order")),
    ("AksRule", "kxmodel/src/chantext/aks.rs", Setting("channels.aks")),
    ("DEFAULT_TREE", "kxsdk/src/project/folders.rs", Setting("standard.folders")),
    ("starter_templates", "kxsdk/src/symbols/labels.rs", Setting("symbols.label_templates")),
    ("DEFAULT_PATTERN", "kxmodel/src/pathtags.rs", Setting("tags.pattern")),
    ("RevSettings", "kxdocs/src/revisions/mod.rs", Setting("revisions.scheme")),
    ("Profile", "kxewf/src/session/designation.rs", Setting("standard.tag_profile")),
    ("core_types", "kxmodel/src/cable_type.rs", Fixed),
    ("COLOR_NAMES", "kxmodel/src/wirelist.rs", Fixed),
    ("CORE_COLORS", "kxproject/src/fields/model.rs", Fixed),
    ("RAIL_STEP", "kxsdk/src/wiring/rails.rs", Fixed),
    ("SLOT_ADDRESSES", "kxplc/src/layout.rs", Fixed),
    ("WATCHDOG_ADDRESS", "kxplc/src/layout.rs", Fixed),
    ("WATCHDOG_BASE", "kxplc/src/layout.rs", Fixed),
    ("TEXT_KINDS", "kxsdk/src/standard/drawing/config.rs", Fixed),
    ("OPTION_WORDS", "kxdocs/src/project/settings.rs", Fixed),
    ("MAX_COPIES", "kxsdk/src/editing/array.rs", Fixed),
];

/// Constants that were moved into settings and must not come back under their old name.
const GONE: [(&str, &str); 1] = [("RAIL_SETS", "kxsdk/src")];

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates folder").to_path_buf()
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn list() -> String {
    std::fs::read_to_string(crates().join("../../docs/reference/fixed-rules.md")).expect("docs/reference/fixed-rules.md")
}

#[test]
fn every_constant_of_the_inventory_is_still_there_and_decided() {
    let doc = list();
    let keys: Vec<&str> = settings::definitions(None).iter().map(|d| d.meta().key).collect();
    for (name, file, decision) in &INVENTORY {
        let text = std::fs::read_to_string(crates().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert!(text.contains(name), "{name} is no longer in {file}: update the inventory");
        match decision {
            Setting(key) => assert!(keys.contains(key), "{name}: the setting {key} does not exist"),
            Fixed => assert!(doc.contains(&format!("| `{name}` |")), "{name} is fixed but has no row in the list of fixed rules"),
        }
    }
}

#[test]
fn the_list_of_fixed_rules_and_the_inventory_have_the_same_entries() {
    let fixed: Vec<&str> = INVENTORY.iter().filter(|e| matches!(e.2, Fixed)).map(|e| e.0).collect();
    let rows: Vec<String> = list().lines().filter(|l| l.starts_with("| `")).map(|l| l.split('`').nth(1).unwrap_or("").to_string()).collect();
    assert_eq!(rows.len(), fixed.len(), "the fixed rules left: the list {rows:?} and the inventory {fixed:?} differ");
    for r in &rows {
        assert!(fixed.contains(&r.as_str()), "{r} is in the list but not in the inventory");
    }
}

#[test]
fn constants_that_moved_into_settings_do_not_come_back() {
    for (name, dir) in GONE {
        let mut files = Vec::new();
        rs_files(&crates().join(dir), &mut files);
        let hits: Vec<_> =
            files.iter().filter(|f| std::fs::read_to_string(f).is_ok_and(|t| t.lines().any(|l| l.contains(&format!("const {name}")) || l.contains(&format!("static {name}"))))).collect();
        assert!(hits.is_empty(), "{name} is a setting now: {hits:?}");
    }
}
