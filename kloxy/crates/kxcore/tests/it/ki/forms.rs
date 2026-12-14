//! The AI and the forms: a new sheet takes the form the company standard gives circuit diagrams and the agent reads its
//! path grid and title block, the same on EWF and on its kloxy twin.

use super::both::{ai_task, on_both, PAGE};
use kxmodel::form::SheetType;
use kxsdk::standard::company::{CompanyProfile, SheetTypeRule};
use kxsdk::standard::forms::{bytes, Division, FormSpec, TitleStyle};
use serde_json::json;

#[test]
fn a_new_sheet_of_the_ai_takes_the_form_of_its_type_and_the_agent_reads_its_paths() {
    let (ewf, kloxy) = on_both("forms", |mut w| {
        let company = kxtest::Temp::new("kxcore-ai-forms");
        let _here = kxcore::projdata::CompanyDirHere::enter(company.path());
        let ten = FormSpec { title: TitleStyle::Block, division: Division::Ten };
        let form = company.join(ten.file_name());
        std::fs::write(&form, bytes(ten)).unwrap();
        let profile = CompanyProfile { sheet_types: vec![SheetTypeRule { sheet: SheetType::Circuit, form: Some(form), dcc: String::new() }], ..CompanyProfile::default() };
        profile.save(company.path()).unwrap();

        let z = ai_task(&mut w);
        let (model, _) = w.ai_tool(z, "read_form", &json!({"page": PAGE})).unwrap();
        assert!(model["title_block"].as_array().is_some_and(|f| !f.is_empty()), "{model}");
        assert!(model["missing"].is_array());

        let (v, msg) = w.ai_tool(z, "add_page", &json!({"title": "Heizgruppe 2"})).unwrap();
        assert!(msg.contains("Blattart Stromlaufplan"), "{msg}");
        assert_eq!((v["paths"]["first"].as_i64(), v["paths"]["count"].as_i64()), (Some(0), Some(10)), "{v}");
        let new = v["page"].as_i64().unwrap();
        let (read, _) = w.ai_tool(z, "read_form", &json!({"page": new})).unwrap();
        assert_eq!(read["paths"], v["paths"]);

        // a model sheet named by the agent keeps its form
        let (like, _) = w.ai_tool(z, "add_page", &json!({"title": "Heizgruppe 3", "like_page": PAGE})).unwrap();
        assert_eq!(like["paths"], model["paths"]);
        (model["paths"].clone(), v["paths"].clone())
    });
    assert_eq!(ewf, kloxy);
}
