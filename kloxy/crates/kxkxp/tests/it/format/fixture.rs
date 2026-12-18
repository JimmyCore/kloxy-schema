//! A sheet and a project to write, read and damage in the tests.

use kxkxp::file::*;
use std::path::{Path, PathBuf};

/// An empty folder for one test, removed when it ends.
pub struct Dir(PathBuf);

impl Dir {
    pub fn new(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("kxkxp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn look() -> TextLook {
    TextLook { size_pt: 10.0, font: "Arial".into(), bold: false, italic: false, color: "#000000".into(), align: None, turn_deg: 0.0, line_spacing: 1.0, char_spacing: 0.0 }
}

pub fn stroke(w: f64) -> Stroke {
    Stroke { width_pt: w, color: "#000000".into(), dash_pt: vec![] }
}

pub fn sheet(id: u32, number: i64) -> SheetFile {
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
        next_id: 10,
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
        order: vec![1, 8, 2, 5, 6, 7, 9],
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
        user_lock: false,
    };
    // written out of order on purpose: the file is sorted by id
    let items = vec![
        Item::Junction { id: 8, at: [300.0, 700.0], user_lock: false },
        Item::Wire {
            id: 1,
            a: [300.0, 640.0],
            b: [300.0, 700.0 + 1e-9],
            stroke: stroke(1.0),
            potential: Some(1),
            conductor: Some(ConductorRec { cross_section_mm2: Some(Known { value: 1.5, origin: Origin::Set }), color: None, core: None }),
            user_lock: false,
        },
        Item::Device(device),
        Item::Text {
            id: 6,
            at: [100.0, 100.0],
            text: "Zuleitung «Halle»\n2. Zeile".into(),
            look: TextLook { turn_deg: 90.0, line_spacing: 1.5, char_spacing: -0.05, ..look() },
            area: Some([100.0, 100.0, 180.0, 124.0]),
            placement: None,
            user_lock: false,
        },
        Item::Graphic { id: 9, symbol: "FXG001".into(), at: [500.0, 300.0], turn: 3, mirror: true, frame: Some([495.0, 295.0, 545.0, 325.0]), user_lock: true },
        Item::Shape {
            id: 7,
            figure: Figure::Polygon { points: vec![[0.0, 0.0], [10.0, 0.0], [5.0, -0.0]] },
            stroke: stroke(0.25),
            fill: Fill::Paper,
            fill_color: Some("#0066cc".into()),
            outline: None,
            user_lock: false,
        },
    ];
    SheetFile { head, items }
}

pub fn project() -> ProjectData {
    ProjectData {
        project: ProjectFile {
            format: FORMAT.into(),
            version: VERSION,
            name: "Test".into(),
            next_sheet: 3,
            next_placement: 11,
            next_device: 3,
            next_potential: 2,
            sheets: vec![SheetEntry { id: 1, number: 101 }, SheetEntry { id: 2, number: 102 }],
            tag_rule: TagRule { prefix: false, upper: true },
            path_tags: Some(PathTags { off: true, pattern: "{bk}{blatt}{pfad}".into(), reorder: true, split_strips: true, running_cables: false, fixed: vec![1] }),
            texts: ["Mehrzweckhalle".into(), String::new(), "Nord".into()],
            levels: Levels {
                plant_names: [("H12".to_string(), "Heizgruppe".to_string())].into(),
                plant_functions: Default::default(),
                place_parents: [("SGK01".to_string(), "B1".to_string())].into(),
            },
            tag_profile: "81346-2009".into(),
            plc: Some(kxmodel::PlcRecord {
                stations: vec![kxmodel::StationRec { id: 1, cpu: Some(kxmodel::PlacementId::from_i64(7)), name: "Heizung".into(), bus_addr: Some(3), ..Default::default() }],
                cards: vec![kxmodel::CardRec { card: kxmodel::PlacementId::from_i64(8), config: [("E3".to_string(), "T".to_string())].into(), settings: Default::default() }],
                uses: vec![kxmodel::UseRec { card: Some(kxmodel::PlacementId::from_i64(8)), station: 1, slot: 0, channel: "E3".into(), device: "-B1".into(), signal: Some(kxmodel::Signal::Pt1000) }],
                controllers: vec!["SPS1".into()],
            }),
            generated: Some(kxkxp::file::GeneratedRec {
                parts: vec![kxkxp::file::GeneratedPart {
                    plant: String::new(),
                    equipment: Default::default(),
                    aggregate: "aggregate:2".into(),
                    typical: "pump".into(),
                    version: 3,
                    part: "motor".into(),
                    sheet: 1,
                    elements: vec![4, 5, 6],
                    script: "a1".into(),
                    drawn: "b2".into(),
                }],
                sheets: vec![1],
                ..Default::default()
            }),
            cabinets: Some(kxmodel::Cabinets {
                views: vec![kxmodel::CabinetRec {
                    place: "3E2".into(),
                    housing: kxmodel::PlacementId::from_i64(9),
                    at: [240.0, 200.0],
                    frame: [250.0, 210.0, 800.0, 600.0],
                    scale: 0.8,
                    comps: vec![
                        kxmodel::CabComp { component: kxmodel::symbol::Component::Rail, rect: [10.0, 20.0, 300.0, 35.0], color: [255, 255, 255], first: 1, count: 2 },
                        kxmodel::CabComp { component: kxmodel::symbol::Component::Conduit, rect: [10.0, 60.0, 300.0, 40.0], color: [145, 144, 137], first: 0, count: 0 },
                    ],
                    list: vec![kxmodel::CabSlot::Device(kxmodel::PlacementId::from_i64(7)), kxmodel::CabSlot::Break],
                }],
                types: vec![kxmodel::CabType { typ: "KA".into(), width: 17.5, height: 90.0, mounting: "A-B".into(), picture: Some("ESK003".into()) }],
            }),
            logo: Some(LogoRec::Text { lines: vec!["Muster AG".into(), "Zürich".into()], size_pt: 20.0, bold: true }),
            attributes: Some(vec![
                AttributeRec { label: "Kunde".into(), value: "Muster AG".into(), field: None },
                AttributeRec { label: "Bearbeiter".into(), value: "A. Muster".into(), field: Some(FieldRec { rect: [10.0, 20.0, 30.0, 8.0], label: "Bearb.".into() }) },
            ]),
            tables: [("devices".to_string(), vec![2])].into(),
            received: Some(kxkxp::file::ReceivedRec {
                stamp: "00ab".into(),
                values: vec![
                    kxkxp::file::ReceivedValue { fact: kxkxp::file::ReceivedFact::Attribute("Kunde".into()), value: "Muster AG".into() },
                    kxkxp::file::ReceivedValue { fact: kxkxp::file::ReceivedFact::PlantName("H12".into()), value: "Heizgruppe".into() },
                ],
            }),
            header: Some(kxkxp::file::ProjectHeader {
                norm: "DIN 40719-2".into(),
                tag_format: "knn_pre_upr_din".into(),
                max_pages: 999,
                options: vec!["snap".into(), "grid".into()],
                hide: String::new(),
            }),
            settings: [("standard.wire_width".to_string(), serde_json::json!(1.5)), ("numbering.terminal_insert".to_string(), serde_json::json!("between"))].into(),
        },
        devices: vec![DeviceRec { id: 1, tag: "102F1".into(), class: Class::Protection, plant: String::new(), place: String::new(), attrs: Default::default() }],
        cables: vec![CableRec {
            id: 2,
            tag: "W1".into(),
            article: Some(Known { value: "NYM-J 3x1,5".into(), origin: Origin::Stored }),
            shielded: Some(Known { value: false, origin: Origin::Estimated }),
            ..Default::default()
        }],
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
        symbols: vec![SymbolRec::ewf("ETR016", Some("Elektrotechnik".into()), b"GRAPHIC\r\nEnd\r\n")],
        forms: vec![FormRec {
            name: "A3 quer".into(),
            format: "ewf".into(),
            body: "OBJECTS 0\r\nEND\r\n".into(),
            list_areas: vec![kxmodel::form::layout::ListArea { rect: [70.0, 180.0, 1610.0, 1088.0], header_size: 10.0, size: 9.0, header_gap: 20.0, row_height: 12.5 }],
        }],
        plant: Default::default(),
        checks: Default::default(),
        objects: String::new(),
    }
}

/// A plant model with one of every record.
pub fn plant() -> kxmodel::PlantModel {
    use kxmodel::{Aggregate, DeviceId, DpMarks, LineRec, PlacementId, PrincipleLabel};
    let sym = PlacementId::from_i64(10);
    let label = |native: bool| PrincipleLabel {
        page: 102,
        sym,
        aks: "L01.PU001".into(),
        ken: Some(DeviceId::from_i64(1)),
        native,
        template: String::new(),
        at: [100, 200],
        lines: if native { vec![] } else { vec![LineRec { text: "PU001".into(), prev: String::new(), rel: [0, -100], size: 100 }] },
    };
    kxmodel::PlantModel {
        next_id: 2,
        aggregates: vec![Aggregate {
            id: 1,
            anl: "L01".into(),
            code: "PU".into(),
            num: "001".into(),
            name: "Umwälzpumpe".into(),
            type_id: "pump".into(),
            type_seen: 3,
            product_id: None,
            params: [("drive".to_string(), "fu".to_string())].into(),
        }],
        retired: vec!["L01/PU/002".into()],
        princ_labels: vec![label(false)],
        dp_marks: vec![DpMarks { page: 102, sym, aks: "L01.PU001".into(), at: [100, 200], codes: vec!["S".into(), "A".into()], frame: [0; 4] }],
        elec_refs: vec![label(true)],
    }
}
