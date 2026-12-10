//! Ratchets on the boundary of the format. Domain logic asks the model (`kxewf::model`, `kxmodel`), not the raw lines
//! of an EWF sheet. Each test counts one kind of format knowledge in the logic above `kxewf`; the counts may only fall.
//!
//! - Raw access (`raw_get`, `raw_nums`, `raw_int`, `raw_kind`, `raw_set_nums`): none. If the model lacks something,
//!   extend the model.
//! - Conversions between list position and fixed id (`h.eid(&m)`, `id.slot_in(&m)`, `slot_of_handle`, `handle_at`) and
//!   the `Session` paths that still take positions (`delete_objects_slots` …, the selection as `sel()`/`select(`): ids
//!   are fixed, positions are not.
//! - EWF terms: symbol kinds (`KindCode`), names of object kinds (`kind_name`, `field_kind`, `field_from_kind`), list
//!   families (`list_of`) and the EWF page table (`ewf(`, `model::read(`). They belong at the edge: write paths for
//!   EWF, showing the object kind, AI tools. Domain logic asks `Class` and `Role`.
//! - Project records (`kens()`, `symbols()`, `.sym(`, `.ken(`) and numbers made into ids (`from_i64`,
//!   `placement_id(`, `device_id(`): none. Devices and placements are in `Session::devices` (`kxmodel::Devices`).
//! - Loops over all sheets (`page_list`): looking something up project-wide is `Session::index()`.
//! - Direct writes through the session's drawing paths (`add_line`, `place_symbol`, `set_object_text` …): the domain
//!   changes the model through operations (`kxmodel::edit::Edit` on `Store::apply`), which any store can take.
//! - Functions that take the EWF session to change it (`&mut Session`): a builder that writes through `Store` works on
//!   an EWF and a kloxy schematic alike.

use std::path::{Path, PathBuf};

/// Most conversions handle/id and record/device outside `kxewf` (without tests and probes).
const BRIDGE_LIMIT: usize = 3;

/// Most EWF terms outside `kxewf` (without tests and probes).
const EWF_LIMIT: usize = 31;

/// The domain logic above the format.
const LOGIC: [&str; 5] = ["kxsdk/src", "kxdocs/src", "kxagents/src", "kxcore/src", "../desktop/src-tauri/src"];

/// Most calls of `page_list` in the domain logic. A loop over all sheets per device made the navigator 3 s slow;
/// looking up project-wide is `Session::index()`.
const PAGE_LOOPS: usize = 46;

/// `Session` paths that still take positions (the counterpart with `ElementId` has no `_slots`).
const SLOT_PATHS: [&str; 15] = [
    "sel()",
    "set_sel(",
    "select(",
    "set_object_text_slots(",
    "set_obj_style_slots(",
    "set_device_type_slots(",
    "move_objects_slots(",
    "move_with_wires_slots(",
    "plan_move_attached_slots(",
    "delete_objects_slots(",
    "expand_groups_slots(",
    "wire_chain_slots(",
    "sym_of_object_slots(",
    "link_targets_slots(",
    "locate_sym_slots(",
];

/// The session's drawing paths that an operation (`kxmodel::edit::Edit`) replaces; the domain logic calls none of them.
const WRITE_PATHS: [&str; 15] = [
    "add_line(",
    "add_wire(",
    "add_point(",
    "add_text(",
    "auto_junctions(",
    "place_symbol(",
    "move_objects(",
    "move_with_wires(",
    "rotate_symbols(",
    "delete_objects(",
    "set_object_text(",
    "add_shape(",
    "set_obj_style(",
    "reorder(",
    "transform_graphics(",
];

/// Most functions above the format that take `&mut Session` (without tests and probes).
const SESSION_WRITERS: usize = 98;

/// The domain logic and the features above the format.
const ABOVE: [&str; 7] = ["kxsdk/src", "kxdocs/src", "kxagents/src", "kxplant/src", "kxrender/src", "kxcore/src", "../desktop/src-tauri/src"];

/// Crates and folders where there may be no format knowledge at all.
const NONE_IN: [&str; 3] = ["kxplc/src", "kxcatalog/src", "kxai/src"];

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Raw access in the code of a file, without test parts (from `#[cfg(test)]`), which often rebuild the old logic on
/// purpose to compare the new one with it.
fn count(text: &str) -> usize {
    count_of(text, &["raw_get(", "raw_nums(", "raw_int(", "raw_kind(", "raw_set_nums("])
}

/// Conversions at the edge of the format (`kxewf::model::Slot`, handle and position).
fn count_bridges(text: &str) -> usize {
    let code = text.split("#[cfg(test)]").next().unwrap_or("");
    count_of(text, &["eid(", "slot_in("]) + count_of(text, &SLOT_PATHS) + ["model::slot_of_handle(", "model::handle_at(", "model::slot_of("].iter().map(|k| code.matches(k).count()).sum::<usize>()
}

/// EWF terms outside the format.
fn count_ewf(text: &str) -> usize {
    let code = text.split("#[cfg(test)]").next().unwrap_or("");
    ["KindCode", "model::kind_name(", "model::field_kind(", "model::field_from_kind(", "model::list_of(", ".ewf(", "model::ewf(", "model::read("].iter().map(|k| code.matches(k).count()).sum()
}

/// Records of the project file instead of the device register, ids as numbers.
fn count_records(text: &str) -> usize {
    let code = text.split("#[cfg(test)]").next().unwrap_or("");
    count_of(text, &["kens()", "symbols()", "sym(", "ken(", "from_i64("]) + ["placement_id(", "device_id("].iter().map(|k| code.matches(&format!("::{k}")).count()).sum::<usize>()
}

fn count_of(text: &str, keys: &[&str]) -> usize {
    let code = text.split("#[cfg(test)]").next().unwrap_or("");
    keys.iter().map(|k| code.matches(&format!(".{k}")).count()).sum()
}

fn tally(dirs: &[&str]) -> Vec<(String, usize)> {
    tally_by(dirs, count)
}

fn tally_by(dirs: &[&str], count: fn(&str) -> usize) -> Vec<(String, usize)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    for d in dirs {
        let mut files = Vec::new();
        rs_files(&crates.join(d), &mut files);
        // own test files (`*_tests.rs`) are test code
        files.retain(|f| !f.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("_tests")));
        for f in files {
            let n = std::fs::read_to_string(&f).map(|t| count(&t)).unwrap_or(0);
            if n > 0 {
                out.push((f.strip_prefix(&crates).unwrap_or(&f).display().to_string(), n));
            }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

#[test]
fn no_raw_access_outside_the_format() {
    let files = tally(&LOGIC);
    let list: Vec<String> = files.iter().map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(
        files.is_empty(),
        "Rohzugriffe ausserhalb von kxewf. Fachlogik fragt das Modell (kxewf::model); fehlt ihm etwas, das Modell ergänzen:
{}",
        list.join(
            "
"
        )
    );
}

#[test]
fn bridges_between_handles_and_ids_only_go_down() {
    let files = tally_by(&LOGIC, count_bridges);
    let total: usize = files.iter().map(|f| f.1).sum();
    let top: Vec<String> = files.iter().take(15).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(
        total <= BRIDGE_LIMIT,
        "{total} Umrechnungen Handle/Kennung ausserhalb von kxewf, erlaubt sind {BRIDGE_LIMIT}. Neue Fachlogik arbeitet mit ElementId und PlacementId. Die meisten:\n{}",
        top.join("\n")
    );
    if total < BRIDGE_LIMIT {
        eprintln!("Umrechnungen: {total} (BRIDGE_LIMIT in kxewf/tests/it/architektur/rohzugriffe.rs auf {total} senken)");
    }
}

#[test]
fn ewf_terms_outside_the_format_only_go_down() {
    let files = tally_by(&LOGIC, count_ewf);
    let total: usize = files.iter().map(|f| f.1).sum();
    let top: Vec<String> = files.iter().take(15).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(total <= EWF_LIMIT, "{total} EWF-Begriffe ausserhalb von kxewf, erlaubt sind {EWF_LIMIT}. Fachlogik fragt Class und Role, nicht Symbolarten. Die meisten:\n{}", top.join("\n"));
    if total < EWF_LIMIT {
        eprintln!("EWF-Begriffe: {total} (EWF_LIMIT in kxewf/tests/it/architektur/rohzugriffe.rs auf {total} senken)");
    }
}

/// No reading past the project records and no id/number conversions outside `kxewf` (without tests and probes):
/// domain logic asks `Session::devices`.
#[test]
fn no_project_records_outside_the_format() {
    let files = tally_by(&LOGIC, count_records);
    let top: Vec<String> = files.iter().take(15).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(
        files.is_empty(),
        "Lesewege an den Projektdatensätzen oder Umwandlungen Kennung/Zahl ausserhalb von kxewf. Fachlogik fragt Session::devices:
{}",
        top.join(
            "
"
        )
    );
}

#[test]
fn no_raw_access_in_crates_without_format_knowledge() {
    let files = tally(&NONE_IN);
    assert!(files.is_empty(), "Rohzugriffe, wo es keine geben darf: {files:?}");
    let files = tally_by(&NONE_IN, count_bridges);
    assert!(files.is_empty(), "Umrechnungen Handle/Kennung, wo es keine geben darf: {files:?}");
    let files = tally_by(&NONE_IN, count_ewf);
    assert!(files.is_empty(), "EWF-Begriffe, wo es keine geben darf: {files:?}");
    let files = tally_by(&NONE_IN, count_records);
    assert!(files.is_empty(), "Projektdatensätze oder Kennungen als Zahl, wo es keine geben darf: {files:?}");
}

#[test]
fn loops_over_all_sheets_only_go_down() {
    let files = tally_by(&LOGIC, |t| count_of(t, &["page_list("]));
    let total: usize = files.iter().map(|f| f.1).sum();
    let top: Vec<String> = files.iter().take(10).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(
        total <= PAGE_LOOPS,
        "{total} Schleifen über alle Blätter (page_list) in der Fachlogik, erlaubt sind {PAGE_LOOPS}. Wo ein Gerät, ein Text oder ein Schrank projektweit gesucht wird: Session::index(). Die meisten:
{}",
        top.join(
            "
"
        )
    );
    if total < PAGE_LOOPS {
        eprintln!("Schleifen über alle Blätter: {total} (PAGE_LOOPS in kxewf/tests/it/architektur/rohzugriffe.rs auf {total} senken)");
    }
}

#[test]
fn domain_logic_makes_no_direct_session_writes() {
    let files = tally_by(&LOGIC, |t| count_of(t, &WRITE_PATHS));
    let total: usize = files.iter().map(|f| f.1).sum();
    let top: Vec<String> = files.iter().take(15).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(
        total == 0,
        "{total} direkte Schreibaufrufe auf die Sitzung in der Fachlogik, erlaubt sind keine. Fachlogik ändert das Modell mit Operationen (kxmodel::edit::Edit, Store::apply). Die meisten:\n{}",
        top.join("\n")
    );
}

/// `&mut Session` in the code of a file (a parameter, not `&mut SessionHere`).
fn count_session_writers(text: &str) -> usize {
    let code = text.split("#[cfg(test)]").next().unwrap_or("");
    code.match_indices("&mut Session").filter(|(i, k)| !code[i + k.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')).count()
}

#[test]
fn functions_that_change_the_ewf_session_only_go_down() {
    let files = tally_by(&ABOVE, count_session_writers);
    let total: usize = files.iter().map(|f| f.1).sum();
    let top: Vec<String> = files.iter().take(15).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(
        total <= SESSION_WRITERS,
        "{total} Funktionen ausserhalb von kxewf nehmen die EWF-Sitzung zum Ändern (&mut Session), erlaubt sind {SESSION_WRITERS}. Neue Builder schreiben über Store::apply, dann gehen sie für EWF und kloxy. Die meisten:
{}",
        top.join("
")
    );
    if total < SESSION_WRITERS {
        eprintln!("&mut Session: {total} (SESSION_WRITERS in kxewf/tests/it/architektur/rohzugriffe.rs auf {total} senken)");
    }
}
