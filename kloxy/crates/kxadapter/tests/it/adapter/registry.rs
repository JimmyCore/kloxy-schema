use kxadapter::{Adapter, Basis, Capability, Converted, Format, Registry, Report};
use kxkxp::file::{ProjectData, SheetFile};
use std::path::Path;

#[test]
fn the_standard_registry_finds_ewf_by_extension_in_any_case() {
    let r = Registry::standard();
    for name in ["Halle.ewf", "dir/Halle.EWF", "C:/x/y.Ewf"] {
        assert_eq!(r.find(Path::new(name)).map(|a| a.format().name), Some("EWF"), "{name}");
    }
    assert!(r.find(Path::new("Halle.kxs")).is_none());
    assert!(r.find(Path::new("Halle")).is_none());
    assert_eq!(r.all().count(), 1);
}

/// A format that only exists to show that a second adapter is one registration.
struct Other;

#[derive(serde::Serialize, serde::Deserialize)]
struct OtherSheet {
    head: kxkxp::file::SheetHead,
    items: Vec<kxkxp::file::Item>,
}

impl Adapter for Other {
    fn format(&self) -> Format {
        Format { name: "Other", extension: "oth" }
    }
    fn holds(&self) -> &'static [Capability] {
        &[Capability::Sheets]
    }
    fn read(&self, path: &Path) -> Result<Converted, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let (project, sheets): (kxkxp::file::ProjectFile, Vec<OtherSheet>) = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let data = ProjectData {
            project,
            forms: vec![],
            devices: vec![],
            cables: vec![],
            placements: vec![],
            potentials: vec![],
            symbols: vec![],
            plant: Default::default(),
            checks: Default::default(),
            objects: String::new(),
        };
        let sheets = sheets.into_iter().map(|s| SheetFile { head: s.head, items: s.items }).collect();
        Ok(Converted { data, sheets, report: Report::default() })
    }
    fn write(&self, data: &ProjectData, sheets: &[SheetFile], target: &Path, _: &Basis) -> Result<Report, String> {
        let file = std::fs::File::create_new(target).map_err(|e| e.to_string())?;
        let records: Vec<_> = sheets.iter().map(|s| OtherSheet { head: s.head.clone(), items: s.items.clone() }).collect();
        serde_json::to_writer(file, &(&data.project, records)).map_err(|e| e.to_string())?;
        Ok(Report { sheets: sheets.len(), notes: vec!["Keine Symbolbibliothek".into()], ..Default::default() })
    }
}

#[test]
fn another_adapter_is_found_by_its_own_extension() {
    let r = Registry::standard().with(Other);
    assert_eq!(r.find(Path::new("a.oth")).map(|a| a.format().extension), Some("oth"));
    assert_eq!(r.find(Path::new("a.ewf")).map(|a| a.format().extension), Some("ewf"));
    assert_eq!(r.all().count(), 2);
}

#[test]
fn registered_sheet_exchange_preserves_typed_edits_and_refuses_overwrite() {
    use kxkxp::store::Project;
    use kxmodel::edit::{Book, SheetEdit};
    let temp = kxtest::Temp::new("registry");
    let dir = temp.path();
    let source = dir.join("source.kxs");
    Project::create_native(&source, "H01", "Pump", None).unwrap();
    let registry = Registry::standard().with(Other);
    let file = dir.join("first.oth");
    let basis = Basis::default();
    let mut folder = kxkxp::Folder::open(&source).unwrap();
    assert!(registry.export(&mut folder, &dir.join("a.unknown"), &basis).is_err());
    assert_eq!(registry.find(&file).unwrap().holds(), &[Capability::Sheets]);
    let declined = registry.export_reviewed(&mut folder, &file, &basis, |holds, report| {
        assert_eq!(holds, &[Capability::Sheets]);
        assert_eq!(report.notes, ["Keine Symbolbibliothek"]);
        assert!(!file.exists());
        Err("declined".into())
    });
    assert_eq!(declined.unwrap_err(), "declined");
    assert!(!file.exists());
    let race = dir.join("race.oth");
    assert!(registry
        .export_reviewed(&mut folder, &race, &basis, |_, _| {
            std::fs::write(&race, b"newer").unwrap();
            Ok(())
        })
        .is_err());
    assert_eq!(std::fs::read(&race).unwrap(), b"newer");
    assert!(!std::fs::read_dir(dir).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(".kloxy-import-")));
    let report = registry.export(&mut folder, &file, &basis).unwrap();
    assert_eq!(report.notes, ["Keine Symbolbibliothek"]);
    let mut broken: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let missing = broken[1].as_array_mut().unwrap().pop().unwrap();
    let incomplete = dir.join("partial.oth");
    let retry = dir.join("retry.kxs");
    for _ in 0..2 {
        std::fs::write(&incomplete, serde_json::to_vec(&broken).unwrap()).unwrap();
        assert!(registry.import(&incomplete, &retry).is_err());
        assert!(!retry.exists());
        broken[1] = serde_json::json!([missing, missing]);
    }
    registry.import(&file, &retry).unwrap();
    let edit = dir.join("edit.kxs");
    registry.import(&file, &edit).unwrap();
    let mut book = Project::open_native(&edit, &|_| panic!("unexpected legacy symbol")).unwrap();
    let sheet = book.open_sheet(1).unwrap();
    book.apply_sheet(&SheetEdit::Renumber { sheet, number: 42 }).unwrap();
    let original = std::fs::read(&file).unwrap();
    assert!(registry.export(&mut book.folder, &file, &basis).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), original);
    let second = dir.join("second.oth");
    registry.export(&mut book.folder, &second, &basis).unwrap();
    let back = dir.join("back.kxs");
    registry.import(&second, &back).unwrap();
    let mut folder = kxkxp::Folder::open(&back).unwrap();
    assert_eq!(folder.read(1).unwrap().head.number, 42);
}

#[test]
fn registered_ewf_exchange_preserves_renumbering_and_the_source() {
    use kxkxp::store::Project;
    use kxmodel::edit::{Book, SheetEdit};
    let sample = kxtest::Projekt::mehrzweckhalle("registry-renumber");
    let original = crate::twin::snapshot(sample.path());
    let registry = Registry::standard();
    let native = sample.dir().join("edit.kxs");
    assert!(registry
        .import_reviewed(sample.path(), &native, |_, report| {
            assert!(report.sheets > 0);
            Err("Abbruch".into())
        })
        .is_err());
    assert!(!native.exists());
    let imported = registry.import(sample.path(), &native).unwrap();
    let mut book = Project::open_native(&native, &|_| panic!("unexpected legacy symbol")).unwrap();
    let sheet = book.open_sheet(102).unwrap();
    book.apply_sheet(&SheetEdit::Renumber { sheet, number: 942 }).unwrap();
    let basis = Basis { template: Some(sample.path().to_path_buf()), form: Some(kxtest::vendor("MacSchema_Data/Formulare/A3-Formular_1.ewp")) };
    let export = sample.dir().join("edited.ewf");
    let report = registry.export(&mut book.folder, &export, &basis).unwrap();
    assert_eq!(report.sheets, imported.sheets);
    assert!(!report.notes.is_empty());
    assert!(registry.export(&mut book.folder, &export, &basis).is_err());
    let back = sample.dir().join("back.kxs");
    registry.import(&export, &back).unwrap();
    let mut copy = Project::open_native(&back, &|_| panic!("unexpected legacy symbol")).unwrap();
    assert!(copy.open_sheet(942).is_some());
    assert!(copy.open_sheet(102).is_none());
    assert_eq!(crate::twin::snapshot(sample.path()), original);
}
