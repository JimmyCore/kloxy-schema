//! The check gates: a red run of the pipeline stops the PDF, printing, a release and the write-back into the EWF project;
//! a reason passes it, and the reason is kept in the report, the revision and the revision PDF.

use super::pipeline::{last, open, put};
use super::twin::{changed, snapshot};
use kxcore::pipeline::GATE_MARK;
use kxcore::{exec, Workspace};
use kxmodel::norm::{RuleId, Severity};
use kxmodel::pipeline::{Pipeline, Step, Target, Trigger};
use std::path::{Path, PathBuf};

/// A pipeline that starts on `triggers`; red when `red`, else its only finding is a warning, which the gate lets pass.
fn gate_on(triggers: &[Trigger], red: bool) -> Pipeline {
    let mut step = Step::new(Target::Rule(RuleId::DevLoose));
    step.severity = red.then_some(Severity::Error);
    let mut p = Pipeline::new("Tor", vec![step]);
    p.triggers = triggers.to_vec();
    p
}

fn out_dir(w: &Workspace) -> PathBuf {
    w.doc.pipeline_dir().expect("a project folder").parent().expect("a folder").to_path_buf()
}

#[test]
fn a_red_gate_stops_the_pdf_and_the_print_file_until_a_reason_passes_it() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("gate-pdf");
    let w = &mut k;
    put(w, &gate_on(&[Trigger::Pdf, Trigger::Print], true));
    let (pdf, runs) = (out_dir(w).join("gate.pdf"), w.doc.check_runs().len());
    let stopped = w.export_pdf(&pdf, Some(102)).expect_err("a red gate stops the PDF");
    assert!(stopped.starts_with(GATE_MARK) && stopped.contains("dem PDF"), "{stopped}");
    assert!(!pdf.exists(), "nothing is written");
    assert_eq!((w.doc.check_runs().len(), last(w).red, last(w).trigger), (runs + 1, true, Trigger::Pdf), "the run is kept");
    assert!(w.doc.print_file(Some(102), None).expect_err("a red gate stops the print file").contains("dem Drucken"));
    assert!(w.export_pdf_with(&pdf, Some(102), Some("  ")).is_err(), "a blank reason is none");
    assert_eq!(w.export_pdf_with(&pdf, Some(102), Some("Kunde hat es so verlangt")), Ok(1));
    assert!(pdf.exists());
    let r = last(w);
    assert_eq!((r.red, r.overridden.as_deref()), (true, Some("Kunde hat es so verlangt")), "the report keeps the reason");
    let printed = w.doc.print_file(Some(102), Some("Probedruck")).expect("passed with a reason");
    assert!(printed.exists());
    let _ = std::fs::remove_file(printed);
}

#[test]
fn a_green_gate_and_a_pipeline_that_does_not_list_the_trigger_let_the_pdf_pass() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("gate-green");
    let w = &mut k;
    let pdf = out_dir(w).join("gate.pdf");
    assert_eq!(w.export_pdf(&pdf, Some(102)), Ok(1), "no pipeline, no gate");
    assert!(w.doc.check_runs().is_empty());
    put(w, &gate_on(&[Trigger::Print], true));
    assert_eq!(w.export_pdf(&pdf, Some(102)), Ok(1), "the pipeline guards printing only");
    assert!(w.doc.check_runs().is_empty(), "and does not run for the PDF");
    put(w, &gate_on(&[Trigger::Pdf], false));
    assert_eq!(w.export_pdf(&pdf, Some(102)), Ok(1));
    let r = last(w);
    assert_eq!((r.red, r.overridden, r.trigger), (false, None, Trigger::Pdf));
}

/// The revision store of the open project, read from its file.
fn revisions_of(w: &Workspace) -> kxdocs::revisions::Store {
    let dir = w.doc.revisions().dir.expect("the revision folder");
    serde_json::from_str(&std::fs::read_to_string(Path::new(&dir).join("revisions.json")).unwrap()).unwrap()
}

/// A project with a revision that has one change on sheet 102.
fn open_revision(w: &mut Workspace) {
    w.rev_start().expect("start");
    w.doc.rev_new("Tor", None, None).expect("a new revision");
    w.doc.rev_add_manual(102, "Handeintrag", Some([100.0, 100.0, 200.0, 160.0])).expect("an entry");
}

#[test]
fn a_red_gate_stops_the_release_and_the_reason_stays_with_the_revision() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("gate-release");
    let w = &mut k;
    open_revision(w);
    put(w, &gate_on(&[Trigger::Release], true));
    let stopped = w.rev_release().expect_err("a red gate stops the release");
    assert!(stopped.starts_with(GATE_MARK) && stopped.contains("der Freigabe"), "{stopped}");
    let st = revisions_of(w);
    assert!(!st.revisions.last().unwrap().frozen, "the revision stays open");
    assert!(w.rev_release_with(Some("")).is_err());

    let o = w.rev_release_with(Some("Freigabe durch den Projektleiter")).expect("passed with a reason");
    assert!(o.message.contains("freigegeben"), "{}", o.message);
    let st = revisions_of(w);
    let rev = st.revisions.last().unwrap();
    let check = rev.check.as_ref().expect("the revision keeps its check");
    assert_eq!((rev.frozen, check.red, check.overridden.as_deref()), (true, true, Some("Freigabe durch den Projektleiter")));
    assert!(w.doc.check_runs().iter().any(|r| r.trigger == Trigger::Release && r.overridden.is_some()), "the project history has it too");

    // the revision PDF carries the record: change list, the record, the changed sheet
    let pdf = out_dir(w).join("rev.pdf");
    let (pages, index) = w.doc.rev_pdf(&pdf, Some(&rev.id)).expect("revision PDF");
    assert_eq!((pages, index.as_str()), (3, "A"));
}

#[test]
fn delivery_workshop_keeps_the_authorised_exception() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = open("delivery-exception");
    open_revision(&mut w);
    put(&w, &gate_on(&[Trigger::Release], true));
    use kxcore::users::{Role, SignedIn, SignedInHere};
    let reason = Some("Reserve geprüft");
    {
        let _user = SignedInHere::enter(SignedIn::named("draw", "Draw", &[Role::Draw]));
        assert!(w.release_revision(reason, true).is_err());
    }
    let _user = SignedInHere::enter(SignedIn::named("review", "Review", &[Role::Draw, Role::Standard]));
    w.release_revision(reason, true).unwrap();
    let st = revisions_of(&w);
    let revision = st.revisions.last().unwrap();
    let report = revision.check.as_ref().unwrap();
    let path = out_dir(&w).join("exception.zip");
    w.doc.export_workshop(&revision.id, &path).unwrap();
    assert_eq!(kxdocs::revisions::issue::verify(&std::fs::read(path).unwrap(), revision), Ok(kxdocs::revisions::issue::Evidence::Exception));
    assert!(report.red);
    assert_eq!(report.overridden.as_deref(), reason);
}

#[test]
fn delivery_workshop_uses_the_released_snapshot_only() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = open("delivery-issue");
    open_revision(&mut w);
    let draft = w.preview_workshop().unwrap();
    assert_eq!(draft["issued"], false);
    assert_eq!(draft["revision"]["frozen"], false);
    assert_eq!(draft["sheets"].as_array().unwrap().len(), w.doc.page_nums().len());
    assert_eq!(draft["lists"].as_array().unwrap().len(), 4);
    assert!(w.release_revision(None, true).is_err());
    put(&w, &gate_on(&[Trigger::Release], true));
    assert!(w.release_revision(None, true).is_err());
    put(&w, &gate_on(&[Trigger::Release], false));
    w.release_revision(None, true).unwrap();
    let st = revisions_of(&w);
    let id = &st.revisions.last().unwrap().id;
    let path = out_dir(&w).join("issue.zip");
    assert!(w.doc.export_workshop("../", &path).is_err());
    w.doc.export_workshop(id, &path).unwrap();
    let issued = std::fs::read(&path).unwrap();
    let zip = kxcatalog::zip::Archive::open(&issued, "zip").unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&zip.text("Freigabe.json").unwrap().unwrap()).unwrap();
    assert_eq!(manifest["revision"]["id"], id.as_str());
    assert!(zip.bytes("Schema.pdf").unwrap().unwrap().starts_with(b"%PDF"));
    for output in manifest["outputs"].as_array().unwrap() {
        let name = output["file"].as_str().unwrap();
        assert_eq!(output["revision"], id.as_str());
        assert_eq!(output["digest"], kxdocs::versions::digest(&zip.bytes(name).unwrap().unwrap()));
    }
    assert_eq!(manifest["exception"], false);
    let revision = st.revisions.last().unwrap();
    use kxdocs::revisions::issue::{verify, Evidence};
    assert_eq!(verify(&issued, revision), Ok(Evidence::Checked));
    let mut wrong = revision.clone();
    wrong.id.push('9');
    assert!(verify(&issued, &wrong).is_err());
    let mut entries: Vec<_> = zip.names().map(|name| (name.to_string(), zip.bytes(name).unwrap().unwrap())).collect();
    assert_eq!(manifest["format"], 5);
    let changes: serde_json::Value = serde_json::from_str(&zip.text("Aenderungen.json").unwrap().unwrap()).unwrap();
    assert_eq!(changes["revision"], id.as_str());
    assert_eq!(changes["changes"], manifest["revision"]["changes"]);
    let mut unsealed = revision.clone();
    unsealed.workshop_digest = None;
    let mut previous = manifest.clone();
    previous["format"] = 3.into();
    for table in previous["lists"].as_array_mut().unwrap() {
        table.as_object_mut().unwrap().remove("records");
        table.as_object_mut().unwrap().remove("header");
    }
    previous["outputs"].as_array_mut().unwrap().retain(|o| o["file"] != "Aenderungen.json");
    let mut older = entries.clone();
    older.retain(|e| e.0 != "Aenderungen.json");
    older.iter_mut().find(|e| e.0 == "Freigabe.json").unwrap().1 = serde_json::to_vec(&previous).unwrap();
    assert_eq!(verify(&kxcatalog::zip::write(&older), &unsealed), Ok(Evidence::Legacy));
    let mut swapped = manifest.clone();
    let table = swapped["lists"].as_array_mut().unwrap().iter_mut().find(|t| t["references"].as_array().unwrap().windows(2).any(|p| p[0] != p[1])).unwrap();
    let refs = table["references"].as_array_mut().unwrap();
    let i = refs.windows(2).position(|p| p[0] != p[1]).unwrap();
    refs.swap(i, i + 1);
    let mut altered = entries.clone();
    altered.iter_mut().find(|e| e.0 == "Freigabe.json").unwrap().1 = serde_json::to_vec(&swapped).unwrap();
    assert!(verify(&kxcatalog::zip::write(&altered), &unsealed).unwrap_err().contains("Zeile"));
    for field in ["/plants", "/lists/0/rows", "/lists/0/records", "/lists/0/header", "/sheets/0/file", "/lists/0/references"] {
        let mut changed = manifest.clone();
        *changed.pointer_mut(field).unwrap() = serde_json::json!("Schema.pdf");
        let mut altered = entries.clone();
        altered.iter_mut().find(|e| e.0 == "Freigabe.json").unwrap().1 = serde_json::to_vec(&changed).unwrap();
        assert!(verify(&kxcatalog::zip::write(&altered), &unsealed).is_err(), "{field}");
    }
    entries.push(("unknown.csv".into(), vec![]));
    assert!(verify(&kxcatalog::zip::write(&entries), revision).is_err());
    entries.pop();
    entries.iter_mut().find(|e| e.0 == "Schema.pdf").unwrap().1.push(0);
    assert!(verify(&kxcatalog::zip::write(&entries), revision).is_err());
    entries.retain(|e| e.0 != "Schema.pdf");
    assert!(verify(&kxcatalog::zip::write(&entries), revision).is_err());
    assert_eq!(manifest["revision"]["check"]["red"], false);
    assert_eq!(manifest["sheets"].as_array().unwrap().len(), w.doc.page_nums().len());
    for kind in ["klemmen", "kabel"] {
        assert_eq!(zip.text(&format!("{kind}.csv")).unwrap().unwrap().trim_start_matches('\u{feff}'), kxdocs::lists::csv_text(&w.doc.table_data(kind).unwrap()).trim_start_matches('\u{feff}'));
    }
    assert!(w.doc.rev_reopen().is_err());
    let archive = Path::new(&w.doc.revisions().dir.unwrap()).join("snapshots").join(id).join("Werkstatt.zip");
    assert_eq!(st.revisions.last().unwrap().workshop_digest, Some(kxdocs::versions::digest(&issued)));
    assert!(w.doc.export_workshop(id, &archive).is_err());
    std::fs::write(&archive, b"damaged").unwrap();
    assert!(w.doc.export_workshop(id, &path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), issued);
    std::fs::remove_file(&archive).unwrap();
    assert!(w.doc.rev_reopen().is_err());
    std::fs::write(&archive, &issued).unwrap();
    w.doc.rev_new("Neue Revision", None, None).unwrap();
    w.doc.export_workshop(id, &path).unwrap();
    assert_eq!(issued, std::fs::read(path).unwrap());
}

#[test]
fn a_green_release_keeps_its_report_and_a_release_without_a_gate_keeps_none() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("gate-release-green");
    open_revision(&mut k);
    put(&k, &gate_on(&[Trigger::Release], false));
    k.rev_release().expect("a green gate lets the release pass");
    let check = revisions_of(&k).revisions.last().unwrap().check.clone().expect("the report of the run");
    assert_eq!((check.red, check.overridden), (false, None));
    let (mut k, _p) = open("gate-release-none");
    open_revision(&mut k);
    k.rev_release().expect("no gate");
    assert!(revisions_of(&k).revisions.last().unwrap().check.is_none());
    let pdf = out_dir(&k).join("rev.pdf");
    assert_eq!(k.doc.rev_pdf(&pdf, Some("r002")).map(|r| r.0), Ok(2), "no record without a check");
}

#[test]
fn a_red_gate_leaves_the_ewf_project_as_it_is_when_the_twin_is_saved() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("gate-writeback");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.twin.is_some());
    put(&w, &gate_on(&[Trigger::WriteBack], true));
    let before = snapshot(p.path());
    let sheet = w.doc.sheet_id(102).unwrap();
    let device = w.doc.model(102).unwrap().devices.iter().find(|d| d.placement.is_some()).expect("a device").id;
    let step = |w: &mut Workspace, by: kxmodel::P| {
        use kxmodel::edit::{Edit, Wires};
        w.doc.edit(102, |s| s.apply(&Edit::Move { sheet, ids: vec![device], by, wires: Wires::Follow })).expect("moved");
    };
    step(&mut w, [20.0, 0.0]);
    let r = exec(&mut w, "file.save");
    assert!(r.ok && r.message.contains("Prüftor") && r.message.contains("EWF-Schema bleibt unverändert"), "{}", r.message);
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new(), "the EWF project is not written");
    assert!(!w.flags().dirty, "the kloxy project is saved");
    let state = w.flags().check.expect("the status shows the last result");
    assert_eq!((state.red, state.trigger, state.overridden), (true, Trigger::WriteBack, None));
    drop(w);
    assert!(Workspace::open(p.path()).doc.check_runs().last().is_some_and(|r| r.red), "the report is kept with the saved project");

    // a reason passes the gate; the next save writes what was held back
    let mut w = Workspace::open(p.path());
    let r = kxcore::exec_arg(&mut w, "file.save", Some("Abnahme mit dem Kunden"));
    assert!(r.ok && !r.message.contains("bleibt unverändert"), "{}", r.message);
    assert_eq!(changed(&before, &snapshot(p.path())), ["0102.ewd", "main.ewm"].map(String::from));
    assert_eq!(w.flags().check.and_then(|c| c.overridden).as_deref(), Some("Abnahme mit dem Kunden"));
}

#[test]
fn the_status_shows_the_last_result_and_nothing_before_the_first_run() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("gate-status");
    let w = &mut k;
    assert!(w.flags().check.is_none());
    put(w, &gate_on(&[Trigger::Manual], false));
    assert!(exec(w, "check.pipeline").ok);
    let c = w.flags().check.expect("a result");
    assert_eq!((c.red, c.trigger, c.pipeline.as_str(), c.counts.error), (false, Trigger::Manual, "Tor", 0));
    assert!(c.counts.warning > 0, "the warnings are counted");
}

#[test]
fn damaged_second_issue_can_only_fall_back_by_explicit_revision() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = open("fallback");
    open_revision(&mut w);
    put(&w, &gate_on(&[Trigger::Release], false));
    w.release_revision(None, true).unwrap();
    let first = revisions_of(&w).revisions.last().unwrap().id.clone();
    w.doc.rev_new("Folge", None, None).unwrap();
    w.doc.rev_add_manual(102, "Korrektur", None).unwrap();
    w.release_revision(None, true).unwrap();
    let second = revisions_of(&w).revisions.last().unwrap().id.clone();
    let dir = PathBuf::from(w.doc.revisions().dir.unwrap());
    let folder = kxdocs::revisions::RevisionFolder::new(dir.clone());
    let bytes = folder.workshop(&first).unwrap();
    std::fs::write(dir.join("snapshots").join(&second).join("Werkstatt.zip"), b"interrupted").unwrap();
    assert!(folder.workshop(&second).is_err());
    assert_eq!(folder.previous_workshop(&second).unwrap(), Some(first.clone()));
    assert_eq!(folder.workshop(&first).unwrap(), bytes);
    assert_eq!(folder.previous_workshop(&first).unwrap(), None);
}

#[test]
fn delivery_workshop_requires_all_plant_outputs_even_when_the_remaining_digests_match() {
    use crate::listen::engineering_plants::{new_plant, write_catalog};
    use kxdocs::revisions::issue::{verify, Evidence};
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, p) = open("plant-workshop");
    std::fs::create_dir_all(p.firma.join("Standard")).unwrap();
    std::fs::write(p.firma.join("Standard/standard.json"), include_bytes!("../ki/public_planning/company/Standard/standard.json")).unwrap();
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma.clone());
    write_catalog(&p.firma.join("Katalog"));
    w.doc.engineering_plant_make(&new_plant("H01", "wired")).unwrap();
    w.save().unwrap();
    open_revision(&mut w);
    put(&w, &gate_on(&[Trigger::Release], false));
    w.release_revision(None, true).unwrap();
    let mut revision = revisions_of(&w).revisions.pop().unwrap();
    let path = out_dir(&w).join("plant.zip");
    w.doc.export_workshop(&revision.id, &path).unwrap();
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(verify(&bytes, &revision), Ok(Evidence::Checked));
    let archive = kxcatalog::zip::Archive::open(&bytes, "package").unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&archive.text("Freigabe.json").unwrap().unwrap()).unwrap();
    let standard = &manifest["drawing_standard"];
    assert_eq!(standard["name"], "Kloxy Schema CH");
    assert_eq!(standard["version"], 1);
    assert_eq!(standard["revision"], revision.id);
    let profile = w.doc.std_load().unwrap();
    assert_eq!(standard["digest"], kxdocs::versions::digest(&serde_json::to_vec(&profile).unwrap()));
    assert!(standard["findings"].is_u64());
    let plant = manifest["plants"].as_array().unwrap().iter().find(|p| p["code"] == "H01").unwrap();
    let id = plant["id"].as_u64().unwrap();
    revision.workshop_digest = None;
    for file in ["EDE.csv".to_string(), "EDE-Offen.csv".into(), "Register.json".into(), format!("Anlagen/{id}/Funktionen.json"), format!("Anlagen/{id}/Pruefungen.json")] {
        assert!(archive.bytes(&file).unwrap().is_some());
        let mut changed = manifest.clone();
        changed["outputs"].as_array_mut().unwrap().retain(|v| v["file"] != file);
        let mut entries: Vec<_> = archive.names().filter(|name| *name != "Freigabe.json" && *name != file).map(|name| (name.to_string(), archive.bytes(name).unwrap().unwrap())).collect();
        entries.push(("Freigabe.json".to_string(), serde_json::to_vec(&changed).unwrap()));
        let reason = verify(&kxcatalog::zip::write(&entries), &revision).unwrap_err();
        assert!(reason.contains(&file), "{reason}");
    }
}
