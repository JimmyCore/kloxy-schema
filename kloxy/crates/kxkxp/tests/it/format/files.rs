//! The files of a `.kxs` folder: canonical, read back to the same data, saved only where something changed.

use kxkxp::file::*;
use kxkxp::{io, Folder};
use std::path::{Path, PathBuf};

/// An empty folder for one test, removed when it ends.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("kxkxp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn look() -> TextLook {
    TextLook { size_pt: 10.0, font: "Arial".into(), bold: false, italic: false, color: "#000000".into(), align: None, turn_deg: 0.0, line_spacing: 1.0, char_spacing: 0.0 }
}

fn stroke(w: f64) -> Stroke {
    Stroke { width_pt: w, color: "#000000".into(), dash_pt: vec![] }
}

fn sheet(id: u32, number: i64) -> SheetFile {
    let header = Header {
        number: number.to_string(),
        format: "A3".into(),
        paper: [0.0, 0.0, 1190.0, 842.0],
        frame: [20.0, 20.0, 1150.0, 800.0],
        paths: [-160.0, 800.0, 200.0, 0.0],
        zero: [40.0, 40.0],
        grid_pt: 10.0,
    };
    let head = SheetHead {
        id,
        number,
        next_id: 9,
        header,
        kind: Known { value: SheetKind::Electrical, origin: Origin::Estimated },
        terminal_line_pt: Some(Known { value: 434.0, origin: Origin::Estimated }),
        bands: None,
        wire_origin: Origin::Rule,
        plant: "L01".into(),
        place: String::new(),
        title: "Steuerung".into(),
        index: "a".into(),
        created: "2026-12-10".into(),
        form: Some("A3 quer".into()),
        order: vec![1, 8, 2, 5, 6, 7],
    };
    let device = Device {
        id: 2,
        placement: Some(10),
        master: None,
        symbol: "ETR016".into(),
        article: "A9F".into(),
        class: Class::Protection,
        role: Role::Main,
        family: "Ger_F".into(),
        at: [300.0, 600.0],
        turn: 1,
        mirror: true,
        outline: Some([280.0, 560.0, 340.0, 640.0]),
        frame: Some([290.0, 570.0, 310.0, 630.0]),
        locked: false,
        parts: vec![
            Part::Frame { id: 2, outline: None },
            Part::Symbol { id: 3, outline: Some([290.0, 570.0, 310.0, 630.0]) },
            Part::Text { id: 4, field: "tag".into(), text: "-102F1".into(), at: Some([312.0, 610.0]), look: look(), outline: None },
            Part::Pin { id: 5, name: "1".into(), at: [300.0, 640.0], label: Some(PinLabel { text: "1".into(), at: None, area: Some([300.0, 640.0, 308.0, 652.0]), look: look() }), outline: None },
        ],
    };
    // written out of order on purpose: the file is sorted by id
    let items = vec![
        Item::Junction { id: 8, at: [300.0, 700.0] },
        Item::Wire {
            id: 1,
            a: [300.0, 640.0],
            b: [300.0, 700.0 + 1e-9],
            stroke: stroke(1.0),
            potential: Some(1),
            conductor: Some(ConductorRec { cross_section_mm2: Some(Known { value: 1.5, origin: Origin::Set }), color: None }),
        },
        Item::Device(device),
        Item::Text {
            id: 6,
            at: [100.0, 100.0],
            text: "Zuleitung «Halle»\n2. Zeile".into(),
            look: TextLook { turn_deg: 90.0, line_spacing: 1.5, char_spacing: -0.05, ..look() },
            area: Some([100.0, 100.0, 180.0, 124.0]),
            placement: None,
        },
        Item::Shape {
            id: 7,
            figure: Figure::Polygon { points: vec![[0.0, 0.0], [10.0, 0.0], [5.0, -0.0]] },
            stroke: stroke(0.25),
            fill: Fill::Paper,
            fill_color: Some("#0066cc".into()),
            outline: None,
        },
    ];
    SheetFile { head, items }
}

fn project() -> ProjectData {
    ProjectData {
        project: ProjectFile {
            format: FORMAT.into(),
            version: VERSION,
            name: "Test".into(),
            next_sheet: 3,
            next_placement: 11,
            next_device: 2,
            next_potential: 2,
            sheets: vec![SheetEntry { id: 1, number: 101 }, SheetEntry { id: 2, number: 102 }],
            tag_rule: TagRule { prefix: false, upper: true },
            path_tags: Some(PathTags { pattern: "{bk}{blatt}{pfad}".into(), reorder: true, running_cables: false, fixed: vec![1] }),
            texts: ["Mehrzweckhalle".into(), String::new(), "Nord".into()],
            levels: Levels {
                plant_names: [("H12".to_string(), "Heizgruppe".to_string())].into(),
                plant_functions: Default::default(),
                place_parents: [("SGK01".to_string(), "B1".to_string())].into(),
            },
        },
        devices: vec![DeviceRec { id: 1, tag: "102F1".into(), class: Class::Protection, plant: String::new(), place: String::new(), attrs: Default::default() }],
        placements: vec![PlacementRec {
            id: 10,
            device: Some(1),
            sheet: 2,
            location: "102.2".into(),
            class: Class::Protection,
            role: Role::Main,
            letter: "F".into(),
            symbol: "ETR016".into(),
            title: "LS".into(),
            article: "A9F".into(),
            pins: vec!["1".into(), "2".into()],
            master: None,
            partner: None,
            card: None,
            slots: vec![],
            texts: vec![],
            terminal: None,
            cable: None,
            channel: Some(ChannelRec { address: None, class: Some(Known { value: "DI".into(), origin: Origin::Estimated }), signal: None }),
        }],
        potentials: vec![PotentialRec {
            id: 1,
            name: Known { value: "L1".into(), origin: Origin::Stored },
            kind: Known { value: PotentialKind::L1, origin: Origin::Estimated },
            volts: Some(Known { value: 230.0, origin: Origin::Estimated }),
        }],
        symbols: vec![SymbolRec { name: "ETR016".into(), library: Some("Elektrotechnik".into()), format: "ewf".into(), body: "GRAPHIC\r\nEnd\r\n".into() }],
        forms: vec![FormRec { name: "A3 quer".into(), format: "ewf".into(), body: "OBJECTS 0\r\nEND\r\n".into() }],
    }
}

fn text_of(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

#[test]
fn writing_reading_and_writing_again_gives_the_same_bytes() {
    let d = Dir::new("same");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    let first: Vec<String> = ["project.json", "devices.jsonl", "placements.jsonl", "potentials.jsonl", "symbols.jsonl", "forms.jsonl", "sheets/101.jsonl", "sheets/102.jsonl"]
        .iter()
        .map(|n| text_of(d.path(), n))
        .collect();

    let mut g = Folder::open(d.path()).unwrap();
    assert_eq!(g.data, project());
    let s = g.sheet(2).unwrap().clone();
    assert_eq!(s.items.iter().map(|i| i.id()).collect::<Vec<_>>(), vec![1, 2, 6, 7, 8], "sorted by id");
    assert!(matches!(&s.items[0], Item::Wire { b, .. } if *b == [300.0, 700.0]), "numbers rounded");
    let other = Dir::new("same-again");
    let mut h = Folder::create(other.path(), g.data.clone());
    h.put_sheet(g.sheet(1).unwrap().clone());
    h.put_sheet(s);
    h.save().unwrap();
    let again: Vec<String> = ["project.json", "devices.jsonl", "placements.jsonl", "potentials.jsonl", "symbols.jsonl", "forms.jsonl", "sheets/101.jsonl", "sheets/102.jsonl"]
        .iter()
        .map(|n| text_of(other.path(), n))
        .collect();
    assert_eq!(first, again);

    let sheet_text = &first[7];
    assert!(sheet_text.lines().next().unwrap().starts_with(r#"{"id":2,"number":102,"next_id":9,"#), "head first, keys in the order of the type: {sheet_text}");
    assert!(sheet_text.contains(r#"{"type":"wire","id":1,"a":[300,640],"b":[300,700],"#), "{sheet_text}");
    assert!(sheet_text.contains(r#""points":[[0,0],[10,0],[5,0]]"#), "no -0: {sheet_text}");
    assert!(sheet_text.ends_with('\n') && !sheet_text.contains('\r'));
}

#[test]
fn saving_writes_only_what_changed_and_renames_sheets_that_got_another_number() {
    let d = Dir::new("changed");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    assert_eq!(f.save().unwrap().written.len(), 8);
    assert_eq!(f.save().unwrap(), kxkxp::Saved::default(), "nothing changed, nothing written");

    // the two sheets swap their numbers; neither is read
    let mut g = Folder::open(d.path()).unwrap();
    g.data.project.sheets = vec![SheetEntry { id: 2, number: 101 }, SheetEntry { id: 1, number: 102 }];
    let saved = g.save().unwrap();
    assert_eq!(saved.written, vec!["project.json".to_string()]);
    assert_eq!(saved.renamed.len(), 2);
    let mut h = Folder::open(d.path()).unwrap();
    assert_eq!(h.sheet(2).unwrap().head.id, 2);
    assert_eq!(h.sheet(1).unwrap().head.id, 1);

    // a read sheet that changed is written under its number; a sheet that left the book goes
    h.sheet(2).unwrap().items.push(Item::Junction { id: 9, at: [0.0, 0.0] });
    h.data.project.sheets.retain(|s| s.id == 2);
    let saved = h.save().unwrap();
    assert_eq!(saved.written, vec!["sheets/101.jsonl".to_string(), "project.json".to_string()]);
    assert_eq!(saved.removed, vec!["sheets/102.jsonl".to_string()]);
    let sheet = io::read_sheet("101", &text_of(d.path(), "sheets/101.jsonl")).unwrap();
    assert_eq!((sheet.head.id, sheet.head.number, sheet.items.len()), (2, 101, 6), "the head carries its number");
    assert!(!d.path().join("sheets/101.tmp").exists());
}

#[test]
fn the_facts_of_the_forms_are_written_when_known_and_files_without_them_still_read() {
    let d = Dir::new("facts");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.save().unwrap();
    assert!(text_of(d.path(), "project.json").contains(r#""texts":["Mehrzweckhalle","","Nord"]"#));
    assert!(text_of(d.path(), "sheets/101.jsonl").lines().next().unwrap().contains(r#""title":"Steuerung","index":"a","created":"2026-12-10""#));
    // a project and a sheet without them: no keys written, read back empty
    let mut data = project();
    data.project.texts = Default::default();
    let mut s = sheet(1, 101);
    (s.head.title, s.head.index, s.head.created) = (String::new(), String::new(), String::new());
    let e = Dir::new("facts-none");
    let mut g = Folder::create(e.path(), data.clone());
    g.put_sheet(s.clone());
    g.save().unwrap();
    let (pj, sh) = (text_of(e.path(), "project.json"), text_of(e.path(), "sheets/101.jsonl"));
    assert!(
        !pj.contains("texts") && !sh.contains("title") && !sh.contains("created"),
        "{pj}
{sh}"
    );
    let mut h = Folder::open(e.path()).unwrap();
    assert_eq!(h.data, data);
    assert_eq!(h.sheet(1).unwrap().head, s.head);
}

#[test]
fn a_folder_of_another_format_or_a_broken_line_is_refused_with_the_place() {
    let d = Dir::new("refused");
    std::fs::write(d.path().join("project.json"), r#"{"format":"ewf","version":1,"name":"x","next_sheet":1,"next_placement":1,"next_device":1,"next_potential":1,"sheets":[]}"#).unwrap();
    let e = Folder::open(d.path()).err().unwrap().to_string();
    assert!(e.starts_with("Kein kloxy-Schema"), "{e}");

    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    std::fs::write(d.path().join("devices.jsonl"), "{\"id\":1,\"tag\":\"F1\",\"class\":\"protection\"}\n{\"id\":2}\n").unwrap();
    let e = Folder::open(d.path()).err().unwrap().to_string();
    assert!(e.starts_with("devices.jsonl, Zeile 2:"), "{e}");
}

/// The schema of the files is generated from the types and stands in `docs/reference/kxs.schema.json`. Write it anew:
/// `KX_WRITE_SCHEMA=1 cargo test -p kxkxp --test it`.
#[test]
fn the_schema_file_follows_the_types() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/reference/kxs.schema.json");
    let now = kxkxp::schema();
    assert!(now.contains("\"project.json\"") && now.contains("cross_section_mm2"), "{now}");
    if std::env::var_os("KX_WRITE_SCHEMA").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    let file = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(file == now, "docs/reference/kxs.schema.json ist veraltet: KX_WRITE_SCHEMA=1 cargo test -p kxkxp --test it");
}

#[test]
fn a_form_is_kept_once_for_all_its_sheets() {
    let mut data = project();
    let body = "OBJECTS 0\r\nEND\r\n".to_string();
    let form = |name: &str, body: &str| FormRec { name: name.into(), format: "ewf".into(), body: body.into() };
    assert_eq!(form("Firma", &body).keep(&mut data.forms), "A3 quer", "the same drawing is the kept form");
    assert_eq!(form("A3 quer", "OBJECTS 1\r\n").keep(&mut data.forms), "A3 quer 2", "another drawing under a taken name");
    assert_eq!(form("A4", "OBJECTS 2\r\n").keep(&mut data.forms), "A4");
    assert_eq!(data.forms.len(), 3);
    let def = data.forms[0].definition().expect("an EWF form");
    assert_eq!(def.body, kxmodel::edit::SymbolBody::Ewf(body.into_bytes()));
    assert!(FormRec { format: "dxf".into(), ..data.forms[0].clone() }.definition().is_none(), "a format no reader knows");
}

#[test]
fn the_files_of_a_folder_are_listed_and_put_back_exactly() {
    let d = Dir::new("files");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    // strangers in the folder do not belong to the schematic
    std::fs::write(d.path().join("notes.txt"), "mine").unwrap();
    std::fs::write(d.path().join("sheets/readme.md"), "mine").unwrap();
    let files = io::folder_files(d.path()).unwrap();
    assert_eq!(
        files.keys().map(String::as_str).collect::<Vec<_>>(),
        ["devices.jsonl", "forms.jsonl", "placements.jsonl", "potentials.jsonl", "project.json", "sheets/101.jsonl", "sheets/102.jsonl", "symbols.jsonl"]
    );
    assert_eq!(files["sheets/102.jsonl"], text_of(d.path(), "sheets/102.jsonl").into_bytes());
    assert_eq!((io::sheet_number("sheets/102.jsonl"), io::sheet_number("sheets/x.jsonl"), io::sheet_number("102.jsonl")), (Some(102), None, None));

    // another state: sheet 102 gone, 103 new, 101 changed
    let mut other = files.clone();
    other.remove("sheets/102.jsonl");
    other.insert("sheets/103.jsonl".into(), b"{}\n".to_vec());
    other.insert("sheets/101.jsonl".into(), b"changed\n".to_vec());
    io::put_folder_files(d.path(), &other).unwrap();
    assert_eq!(io::folder_files(d.path()).unwrap(), other);
    assert_eq!(text_of(d.path(), "notes.txt"), "mine");
    assert!(d.path().join("sheets/readme.md").is_file());
    io::put_folder_files(d.path(), &files).unwrap();
    assert_eq!(io::folder_files(d.path()).unwrap(), files, "back to the first state");
    other.insert("elsewhere.txt".into(), vec![]);
    assert!(io::put_folder_files(d.path(), &other).is_err(), "a file that is no part of the format is refused");
}

#[test]
fn saving_as_writes_the_whole_project_elsewhere_and_leaves_the_old_folder_alone() {
    let d = Dir::new("save-as");
    let first = d.path().join("a.kxs");
    let mut f = Folder::create(&first, project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    // one sheet is read and changed, the other is not read
    let mut g = Folder::open(&first).unwrap();
    g.sheet(1).unwrap().items.push(Item::Junction { id: 9, at: [0.0, 0.0] });
    let second = d.path().join("b.kxs");
    let saved = g.save_as(&second).unwrap();
    assert_eq!(saved.written.len(), 8);
    assert_eq!(g.dir(), second);
    let (a, b) = (io::folder_files(&first).unwrap(), io::folder_files(&second).unwrap());
    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
    assert_ne!(a["sheets/101.jsonl"], b["sheets/101.jsonl"], "the change is only in the copy");
    assert_eq!(a["sheets/102.jsonl"], b["sheets/102.jsonl"], "an unread sheet is copied as it is");
    assert_eq!(g.save().unwrap(), kxkxp::Saved::default(), "the copy is the folder of the project now");
    // an existing target is refused and the folder stays where it was
    let e = g.save_as(&first).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(g.dir(), second);
}
