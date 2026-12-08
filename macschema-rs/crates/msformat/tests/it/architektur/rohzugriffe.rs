//! Sperrklinke der Etappe E1 (`docs/kloxy-engine-plan.md`): Die Fachlogik fragt das Modell (`msformat::model`,
//! `kxmodel`), nicht die Rohzeilen eines EWF-Blatts. Rohzugriffe heissen darum `raw_get`, `raw_nums`, `raw_int`,
//! `raw_kind`, `raw_set_nums`, und dieser Test zählt sie ausserhalb von `msformat`. Seit Dezember 2026 ist die Zahl 0
//! und bleibt es: Fehlt dem Modell etwas, das Modell ergänzen.
//!
//! Zweite Sperrklinke (Regel M1, Abschnitt 3.6): Wo ein Werkzeug zwischen Listenplatz und fester Kennung umrechnet
//! (`h.eid(&m)`, `id.slot_in(&m)`, `slot_of_handle`, `handle_at`), führt es noch Listenplätze. Seit E2 sind Kennungen fest, Plätze nicht; auch diese Zahl darf nur
//! sinken. Seit E2.2b zählen auch die Schreibwege der `Session` mit Plätzen (`delete_objects_slots` …) und die Auswahl als
//! Plätze (`sel()`, `select(`). Seit E2.3c liefern `place_symbol`, `paste` und alle `add_…` Kennungen: Ausserhalb von
//! Tests gibt es keine Schreibwege mit Plätzen mehr. Seit E2.4 führen auch die Netze Kennungen, seit E2.5 gibt es
//! keine Umrechnung Symboldatensatz/Gerät mehr (`PlacementId` und `DeviceId` gehen durch).
//!
//! Dritte Sperrklinke (Regel M2): EWF-Begriffe ausserhalb von `msformat`, also Symbolarten (`KindCode`), Namen der
//! Objektarten (`kind_name`, `field_kind`, `field_from_kind`), Listenfamilien (`list_of`) und die EWF-Seitentabelle
//! (`ewf(`, `model::read(`). Sie gehören an den Rand: Schreibwege für EWF, Anzeige der Objektart, Werkzeuge der KI.
//! Fachlogik fragt `Class` und `Role`.
//!
//! Vierte Sperrklinke (Regel M3, Etappe E2.5): Geräte und Darstellungen stehen im Verzeichnis (`Session::devices`,
//! `kxmodel::Devices`). Wer ausserhalb von `msformat` die Datensätze der Projektdatei liest (`kens()`, `symbols()`,
//! `.sym(`, `.ken(`) oder Zahlen zu Kennungen macht (`from_i64`, `placement_id(`, `device_id(`),
//! umgeht es. Auch diese Zahl darf nur sinken.

use std::path::{Path, PathBuf};

/// Höchstzahl der Umrechnungen Handle/Kennung und Datensatz/Gerät ausserhalb von `msformat` (ohne Tests und Proben).
const BRIDGE_LIMIT: usize = 3;

/// Höchstzahl der EWF-Begriffe ausserhalb von `msformat` (ohne Tests und Proben).
const EWF_LIMIT: usize = 31;

/// Die Fachlogik über dem Format.
const LOGIC: [&str; 3] = ["msproject/src", "mscore/src", "../desktop/src-tauri/src"];

/// Höchstzahl der Aufrufe von `page_list()` in der Fachlogik (Tempo-Plan P1, `docs/tempo-plan.md`). Eine Schleife über
/// alle Blätter je Gerät machte den Navigator 3 s langsam; projektweit nachschlagen heisst `Session::index()`.
const PAGE_LOOPS: usize = 59;

/// Schreib- und Lesewege der `Session`, die noch Plätze nehmen (Gegenstück mit `ElementId` ohne `_slots`).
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

/// Crates und Ordner, in denen es gar keine Rohzugriffe geben darf.
const NONE_IN: [&str; 3] = ["msplc/src", "mscatalog/src", "msai/src"];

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

/// Rohzugriffe im Programmcode einer Datei: ohne Testteile (ab `#[cfg(test)]`), die oft absichtlich die alte Logik
/// nachbilden, um die neue damit zu vergleichen.
fn count(text: &str) -> usize {
    count_of(text, &["raw_get(", "raw_nums(", "raw_int(", "raw_kind(", "raw_set_nums("])
}

/// Umrechnungen am Rand zum Format (`msformat::model::Slot`, Handle und Platz).
fn count_bridges(text: &str) -> usize {
    let code = text.split("#[cfg(test)]").next().unwrap_or("");
    count_of(text, &["eid(", "slot_in("]) + count_of(text, &SLOT_PATHS) + ["model::slot_of_handle(", "model::handle_at(", "model::slot_of("].iter().map(|k| code.matches(k).count()).sum::<usize>()
}

/// EWF-Begriffe ausserhalb des Formats (Regel M2).
fn count_ewf(text: &str) -> usize {
    let code = text.split("#[cfg(test)]").next().unwrap_or("");
    ["KindCode", "model::kind_name(", "model::field_kind(", "model::field_from_kind(", "model::list_of(", ".ewf(", "model::ewf(", "model::read("].iter().map(|k| code.matches(k).count()).sum()
}

/// Datensätze der Projektdatei statt Geräteverzeichnis, Kennungen als Zahl (Regel M3).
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
        // eigene Testdateien (`*_tests.rs`) sind Testcode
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
    let files = tally(&["msproject/src", "mscore/src", "../desktop/src-tauri/src"]);
    let list: Vec<String> = files.iter().map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(
        files.is_empty(),
        "Rohzugriffe ausserhalb von msformat. Fachlogik fragt das Modell (msformat::model); fehlt ihm etwas, das Modell ergänzen:
{}",
        list.join(
            "
"
        )
    );
}

#[test]
fn bridges_between_handles_and_ids_only_go_down() {
    let files = tally_by(&["msproject/src", "mscore/src", "../desktop/src-tauri/src"], count_bridges);
    let total: usize = files.iter().map(|f| f.1).sum();
    let top: Vec<String> = files.iter().take(15).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(
        total <= BRIDGE_LIMIT,
        "{total} Umrechnungen Handle/Kennung ausserhalb von msformat, erlaubt sind {BRIDGE_LIMIT}. Neue Fachlogik arbeitet mit ElementId und PlacementId. Die meisten:\n{}",
        top.join("\n")
    );
    if total < BRIDGE_LIMIT {
        eprintln!("Umrechnungen: {total} (BRIDGE_LIMIT in msformat/tests/it/architektur/rohzugriffe.rs auf {total} senken)");
    }
}

#[test]
fn ewf_terms_outside_the_format_only_go_down() {
    let files = tally_by(&["msproject/src", "mscore/src", "../desktop/src-tauri/src"], count_ewf);
    let total: usize = files.iter().map(|f| f.1).sum();
    let top: Vec<String> = files.iter().take(15).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(total <= EWF_LIMIT, "{total} EWF-Begriffe ausserhalb von msformat, erlaubt sind {EWF_LIMIT}. Fachlogik fragt Class und Role, nicht Symbolarten. Die meisten:\n{}", top.join("\n"));
    if total < EWF_LIMIT {
        eprintln!("EWF-Begriffe: {total} (EWF_LIMIT in msformat/tests/it/architektur/rohzugriffe.rs auf {total} senken)");
    }
}

/// Lesewege an den Projektdatensätzen vorbei und Umwandlungen Kennung/Zahl gibt es ausserhalb von `msformat` keine mehr
/// (ohne Tests und Proben, Etappe E2.5b): Fachlogik fragt `Session::devices`.
#[test]
fn no_project_records_outside_the_format() {
    let files = tally_by(&["msproject/src", "mscore/src", "../desktop/src-tauri/src"], count_records);
    let top: Vec<String> = files.iter().take(15).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(
        files.is_empty(),
        "Lesewege an den Projektdatensätzen oder Umwandlungen Kennung/Zahl ausserhalb von msformat. Fachlogik fragt Session::devices:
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
        eprintln!("Schleifen über alle Blätter: {total} (PAGE_LOOPS in msformat/tests/it/architektur/rohzugriffe.rs auf {total} senken)");
    }
}
