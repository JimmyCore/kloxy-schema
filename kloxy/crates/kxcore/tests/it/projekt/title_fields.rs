//! Title block fields that show a value of the field catalog: the client from the parties of the project and a company
//! attribute of the plant fill on «Aktualisieren», the same on EWF and on its kloxy twin.

use kxcore::settings::SettingsHere;
use kxcore::{exec, Workspace};
use kxmodel::edit::Edit;
use kxmodel::form::{DataField, FieldFormat, FieldKey};
use kxmodel::FormKind;
use kxproject::addressbook::BookCompany;
use kxproject::{AttributeDef, Company, Holder, ObjectKind, PartyRole, ValueType};
use serde_json::json;

const PAGE: i64 = 102;

/// The text of the form field `id` on `PAGE`.
fn field_text(w: &Workspace, id: kxmodel::ElementId) -> String {
    w.doc.model(PAGE).unwrap().form_items.iter().find(|f| f.id == id).and_then(|f| f.text.clone()).unwrap_or_default()
}

fn set_key(w: &mut Workspace, field: kxmodel::ElementId, path: &str, format: FieldFormat) {
    let key = FieldKey::Data(DataField { path: path.into(), format });
    w.doc.edit(PAGE, |s| kxsdk::ops::apply(s, PAGE, |sheet| Edit::FieldKey { sheet, field, key }).map(|_| ())).expect("the field takes the key");
}

#[test]
fn a_title_block_shows_the_client_and_a_plant_attribute_from_the_project_on_both_stores() {
    let _settings = SettingsHere::enter();
    for kloxy in [false, true] {
        kxcore::settings::update(&json!({ "sheet": { "work_on_kloxy": kloxy } })).expect("settings");
        let p = kxtest::Projekt::mehrzweckhalle(&format!("kxcore-title-fields-{kloxy}"));
        let _company = kxcore::projdata::CompanyDirHere::enter(p.firma());
        let mut w = Workspace::open(p.path());
        assert!(w.doc.is_open(), "{:?}", w.doc.error);
        assert_eq!(w.doc.kloxy.is_some(), kloxy);
        if let Some(s) = w.doc.session.as_mut() {
            s.ensure_loaded(PAGE).unwrap();
        }
        assert!(w.project_create().ok);
        let book = BookCompany { company: Company { name: "Gemeinde Musterlingen".into(), ..Company::default() }, ..BookCompany::default() };
        let key = w.address_book_set("", book).unwrap().key;
        assert!(w.project_party_add(PartyRole::Client, &key, &[]).ok);
        let warranty = AttributeDef { key: "warranty_until".into(), label: "Garantie bis".into(), applies_to: ObjectKind::Plant.into(), value_type: ValueType::Date, required: false };
        w.company_attribute_set(None, warranty).unwrap();
        for plant in w.project_structure().plants {
            let attribute = w.attribute_values(Holder::Object(plant.id))[0].attribute;
            assert!(w.attribute_value_set(Holder::Object(plant.id), attribute, "30.6.28").ok);
        }

        // two fields the person filled in now show values of the project
        let free: Vec<kxmodel::ElementId> = w.doc.model(PAGE).unwrap().form_items.iter().filter(|f| f.kind == FormKind::Field("0".into())).map(|f| f.id).take(2).collect();
        assert_eq!(free.len(), 2, "the sample form has free fields");
        set_key(&mut w, free[0], "project.client.company.name", FieldFormat::Upper);
        set_key(&mut w, free[1], "plant.attr.warranty_until", FieldFormat::Date("MM/yyyy".into()));
        let r = exec(&mut w, "sheet.refresh");
        assert!(r.ok, "{}", r.message);
        assert_eq!(field_text(&w, free[0]), "GEMEINDE MUSTERLINGEN", "kloxy {kloxy}");
        assert_eq!(field_text(&w, free[1]), "06/2028", "kloxy {kloxy}");
        let key = w.doc.model(PAGE).unwrap().form_items.iter().find(|f| f.id == free[0]).map(|f| f.kind.clone());
        assert_eq!(key, Some(FormKind::Field("kx:project.client.company.name|upper".into())));

        // a free text is not a field
        let text = w.doc.model(PAGE).unwrap().form_items.iter().find(|f| f.kind == FormKind::Other).map(|f| f.id).expect("a fixed text");
        let key = FieldKey::Free;
        assert!(w.doc.edit(PAGE, |s| kxsdk::ops::apply(s, PAGE, |sheet| Edit::FieldKey { sheet, field: text, key }).map(|_| ())).is_err());
    }
}
