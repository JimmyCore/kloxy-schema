//! Scope and payload of an equipment read on the large generated project.
use super::project::{firm, generated, FULL};
use kxcore::{exec_arg, Workspace};
use kxproject::{Aggregate, Edit, Object, ObjectId};

#[test]
#[ignore = "deep: builds the large reference project"]
fn pump_context_on_large_project() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let _firm = firm();
    let g = generated(FULL);
    let copy = g.working_copy("pump-context");
    let mut w = Workspace::open(&copy.kxs());
    assert!(w.doc.page_nums().len() >= FULL.sheets);
    let sheet = w.doc.model(100).unwrap();
    let sym = sheet.devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).unwrap().placement.unwrap();
    let paper = w.doc.header(105).unwrap().paper;
    let (x, y) = (paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.7);
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=100:{sym};aks=L01.PU001;blatt=105;x={x};y={y}")));
    assert!(r.ok, "{}", r.message);
    assert!(w.project_create().ok);
    let link = w.doc.project.as_mut().unwrap();
    let plant = link.project.objects().plants.iter().find(|(_, p)| p.code == "L01" && p.belongs_to(Some(link.schematic))).unwrap().0;
    let mut pump = Aggregate { plant, code: "PU".into(), number: "001".into(), ..Default::default() };
    let id = link.project.apply(&Edit::Add(Object::Aggregate(pump.clone()))).unwrap().new.unwrap();
    assert!(matches!(id, ObjectId::Aggregate(_)));
    for phase in ["initial", "incremental"] {
        if phase == "incremental" {
            pump.name = "Pump North".into();
            w.doc.project.as_mut().unwrap().project.apply(&Edit::Set(id, Object::Aggregate(pump.clone()))).unwrap();
        }
        let v = w.equipment_context(id, None).unwrap();
        let pages = v["pages"].as_array().unwrap();
        eprintln!("{phase} sheets={pages:?} bytes={}", serde_json::to_vec(&v).unwrap().len());
        assert!(pages.contains(&100.into()) && pages.contains(&105.into()) && pages.len() < 6, "{v}");
    }
}
