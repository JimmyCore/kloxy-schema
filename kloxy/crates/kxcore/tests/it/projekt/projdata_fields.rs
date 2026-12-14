//! Project attributes written into the free fields of the forms, on a kloxy project and on its EWF original.

use kxcore::{exec, Workspace};
use kxsdk::project::sidecar::{Attribute, Target};

/// A converted sample next to its original, both open.
fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    (ewf, k, p)
}

/// The free fields of a sheet: place and text.
type Fields = Vec<([i64; 4], String)>;

/// What every sheet shows in its free fields.
fn fields(w: &Workspace) -> Vec<(i64, Fields)> {
    w.doc
        .page_nums()
        .into_iter()
        .map(|n| {
            let m = w.doc.model(n).unwrap();
            (n, kxmodel::form::free_fields(&m).into_iter().map(|f| (f.rect.map(|x| x.round() as i64), f.text)).collect())
        })
        .collect()
}

/// What the dialog lists: label, value and target of every attribute.
fn attributes(w: &Workspace) -> Vec<(String, String, String)> {
    let d = w.project_data();
    d.attributes.iter().zip(&d.target_texts).map(|(a, t)| (a.label.clone(), a.value.clone(), t.clone())).collect()
}

/// The attribute table as the dialog sends it: "Bearbeiter" aims at the first free field of the first sheet, "Bauherr" is new.
fn table(w: &Workspace) -> Vec<Attribute> {
    let d = w.project_data();
    let field = d.fields.first().expect("the sample form has free fields");
    let mut rows = d.attributes.clone();
    for a in rows.iter_mut() {
        match a.label.as_str() {
            "Kunde" => a.value = "Muster AG".into(),
            "Bearbeiter" => {
                a.value = "A. Muster".into();
                a.target = Target::Field { rect: field.rect, label: field.label.clone() };
            }
            _ => {}
        }
    }
    rows.push(Attribute { label: "Bauherr".into(), value: "Gemeinde".into(), target: Target::None });
    rows
}

#[test]
fn project_attributes_with_a_free_field_are_written_into_every_sheet_as_on_the_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-attributes");
    let start = attributes(&k);
    assert_eq!(start, attributes(&ewf), "the defaults come from the form");
    let before = fields(&k);
    assert_eq!(before, fields(&ewf));
    for w in [&mut ewf, &mut k] {
        let rows = table(w);
        let r = w.project_data_set(rows, true);
        assert!(r.ok, "{}", r.message);
    }
    for w in [&ewf, &k] {
        let shown = attributes(w);
        for (label, value) in [("Kunde", "Muster AG"), ("Bearbeiter", "A. Muster"), ("Bauherr", "Gemeinde")] {
            assert!(shown.iter().any(|a| a.0 == label && a.1 == value), "{label} in {shown:?}");
        }
    }
    assert_eq!(attributes(&k), attributes(&ewf));
    let after = fields(&k);
    assert_eq!(after, fields(&ewf), "the same field texts on every sheet");
    assert_ne!(after, before);
    assert!(after.iter().all(|(_, f)| f.iter().any(|x| x.1 == "A. Muster")), "the author stands on every sheet");
    // one undo step takes everything back, one redo brings it again
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!((attributes(&k), fields(&k)), (start, before));
    assert!(!k.flags().can_undo, "one step");
    assert!(exec(&mut k, "edit.redo").ok);
    assert_eq!(fields(&k), after);
    // kept by saving
    assert!(exec(&mut k, "file.save").ok);
    let again = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert_eq!(attributes(&again), attributes(&k));
    assert_eq!(fields(&again), after);
}

#[test]
fn attributes_without_applying_stay_in_the_project() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (_ewf, mut k, _p) = pair("kxs-attributes-keep");
    let before = fields(&k);
    let r = kxcore::exec_arg(&mut k, "proj.data", Some("Bearbeiter=B. Beispiel;anwenden=nein"));
    assert!(r.ok, "{}", r.message);
    assert!(attributes(&k).iter().any(|a| a.0 == "Bearbeiter" && a.1 == "B. Beispiel"));
    assert_eq!(fields(&k), before, "not written into the sheets");
}

#[test]
fn a_company_text_aimed_at_a_free_field_is_written_into_every_sheet_as_on_the_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-company-field");
    let firm = kxtest::Temp::new("kxs-company-field-dir");
    let _firm = kxcore::projdata::CompanyDirHere::enter(firm.path());
    let field = k.project_data().fields.first().cloned().expect("a free field");
    let mut profile = kxsdk::standard::company::CompanyProfile::default();
    profile.attributes.push(Attribute { label: "Firma".into(), value: "Muster AG".into(), target: Target::Field { rect: field.rect, label: field.label } });
    profile.save(firm.path()).expect("profile saved");
    let before = fields(&k);
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "proj.company", Some("anwenden"));
        assert!(r.ok, "{}", r.message);
    }
    let after = fields(&k);
    assert_eq!(after, fields(&ewf), "the same field texts on every sheet");
    assert!(after.iter().all(|(_, f)| f.iter().any(|x| x.1 == "Muster AG")));
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(fields(&k), before, "one step");
}
