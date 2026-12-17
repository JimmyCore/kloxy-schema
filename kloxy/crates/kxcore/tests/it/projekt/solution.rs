//! The open schematic in its project: made from the status bar, a second schematic joins, project changes reach it
//! when it opens, deviations are asked for, and a project field edited alone is told apart.

use kxcore::Workspace;
use kxsdk::api::project::solution::{Choice, Fact};
use std::path::{Path, PathBuf};

fn open(path: &Path) -> Workspace {
    let w = Workspace::open(path);
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w
}

/// The three project texts the title block shows, from either store.
fn header(w: &Workspace) -> [String; 3] {
    w.project_data().header
}

fn same_file(a: Option<&str>, b: &Path) -> bool {
    a.and_then(|a| Path::new(a).canonicalize().ok()) == b.canonicalize().ok()
}

/// Gives plant `code` another name in the plant levels of the open schematic, as the person does in the structure dialog.
fn rename_plant(w: &mut Workspace, code: &str, name: &str) {
    let mut info = w.doc.levels();
    info.plants.iter_mut().filter(|p| p.anl == code).for_each(|p| p.name = name.into());
    w.doc.levels_set(&info.plants, &info.places).unwrap();
}

/// The sample, a project made from it, and a second schematic (a copy without sidecar) in a subfolder that joined.
/// Plant codes are unique in the whole project, so both schematics share their plants.
fn two_schematics(tag: &str) -> (kxtest::Projekt, PathBuf, PathBuf) {
    two_schematics_where(tag, "projekt")
}

/// [`two_schematics`] with plant codes unique in `scope`: `schema` or `projekt`.
pub(crate) fn two_schematics_where(tag: &str, scope: &str) -> (kxtest::Projekt, PathBuf, PathBuf) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let second = p.dir().join("Schrank 2").join("Halle_Sued.ewf");
    kxtest::copy_dir(p.path(), &second);
    let mut w = open(p.path());
    let r = w.project_create();
    assert!(r.ok, "{}", r.message);
    let r = w.setting_set("plants.code_scope", kxcore::settings::Scope::Project, Some(serde_json::json!(scope)), "");
    assert!(r.ok, "{}", r.message);
    w.save().unwrap();
    let file = p.path().with_extension("kxp");
    let mut w2 = open(&second);
    assert_eq!(w2.project_state().file, None, "not listed yet");
    let r = w2.project_add_to(&file);
    assert!(r.ok, "{}", r.message);
    w2.save().unwrap();
    (p, second, file)
}

#[test]
fn a_project_is_made_from_the_open_schematic_and_found_when_it_opens_again() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-solution-make");
    let mut w = open(p.path());
    let st = w.project_state();
    assert!(st.open && st.file.is_none() && !st.was_in_project, "{st:?}");
    let r = w.project_create();
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Anlagen"), "{}", r.message);
    let file = p.path().with_extension("kxp");
    assert!(file.is_file());
    let st = w.project_state();
    assert!(same_file(st.file.as_deref(), &file), "{:?}", st.file);
    assert_eq!(st.schematics.len(), 1);
    assert!(st.schematics[0].this && st.schematics[0].found);
    assert!(st.deviations.is_empty(), "{:?}", st.deviations);
    assert!(!w.project_create().ok, "only once");
    w.save().unwrap();
    // opened again, the schematic finds its project and has nothing to ask
    drop(w);
    let mut w = open(p.path());
    let st = w.project_state();
    assert!(same_file(st.file.as_deref(), &file), "{:?}", st.file);
    assert!(st.deviations.is_empty());
    assert!(!w.flags().can_undo, "nothing to take over");
}

#[test]
fn a_second_schematic_joins_and_a_project_field_changed_in_one_reaches_the_other() {
    let (p, second, _file) = two_schematics("kxcore-solution-join");
    let mut w2 = open(&second);
    let st = w2.project_state();
    assert_eq!(st.schematics.len(), 2, "{st:?}");
    assert!(st.schematics.iter().all(|s| s.found));
    assert!(st.deviations.is_empty(), "{:?}", st.deviations);
    drop(w2);

    // the project name changed in the first schematic changes the project
    let mut w = open(p.path());
    let mut attrs = w.project_data().attributes;
    let i = attrs.iter().position(|a| a.label == "Projektname").unwrap();
    attrs[i].value = "Mehrzweckhalle Nord, Etappe 2".into();
    let r = w.project_data_set(attrs, true);
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("ändert das Projekt, betrifft 2 Schemas"), "{}", r.message);
    w.save().unwrap();
    drop(w);

    // the second schematic takes it over when it opens, as one undo step
    let mut w2 = open(&second);
    let m = w2.take_message();
    assert!(m.contains("Projektwerte ins Schema übernommen"), "{m}");
    assert_eq!(header(&w2)[1], "Mehrzweckhalle Nord, Etappe 2");
    assert!(w2.flags().can_undo);
    let st = w2.project_state();
    assert!(st.deviations.is_empty() && st.taken == 1, "{st:?}");
}

#[test]
fn a_plant_renamed_without_the_project_is_asked_for() {
    let (_p, second, file) = two_schematics("kxcore-solution-ask");
    // edited by hand while the project was elsewhere

    let mut w2 = open(&second);
    rename_plant(&mut w2, "L01", "Lüftung Turnhalle");
    let st = w2.project_state();
    assert_eq!(st.deviations.len(), 1, "{:?}", st.deviations);
    let d = &st.deviations[0];
    assert_eq!((d.fact.clone(), d.schematic.as_str(), d.project.as_deref()), (Fact::PlantName("L01".into()), "Lüftung Turnhalle", Some("Lüftung Halle")));
    let r = w2.project_resolve(&d.fact, Choice::Later);
    assert!(r.ok && w2.project_state().deviations.len() == 1, "{}", r.message);
    let r = w2.project_resolve(&d.fact, Choice::IntoProject);
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("gilt für 2 Schemas"), "{}", r.message);
    assert!(w2.project_state().deviations.is_empty());
    let project = kxproject::Project::read(&file).unwrap();
    assert!(project.objects().plants.iter().any(|(_, x)| x.code == "L01" && x.name == "Lüftung Turnhalle"), "saved in the project file");
}

#[test]
fn a_plant_name_taken_into_the_project_makes_an_older_read_stale() {
    let (_p, second, _file) = two_schematics("kxcore-solution-stale");
    let mut w2 = open(&second);
    w2.ai.agents = kxagents::agents::Store::default();
    w2.ai.store_path = None;
    w2.ai.tasks_dir = None;
    rename_plant(&mut w2, "L01", "Lüftung Turnhalle");
    let t = w2.ai_new_task(1).unwrap();
    w2.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = 102;
    let table = w2.ai_tool(t, "engineering_table", &serde_json::json!({ "kind": "plant" })).unwrap().0;
    let base = table["revision"]["project"].as_u64().unwrap();
    let row = table["items"].as_array().unwrap().iter().find(|r| r["cells"]["code"] == "L01").expect("L01 in the table").clone();
    assert_eq!(row["cells"]["name"], "Lüftung Halle");
    let fact = w2.project_state().deviations[0].fact.clone();
    assert!(w2.project_resolve(&fact, Choice::IntoProject).ok);
    let cells = serde_json::json!({ "base": base, "cells": [{ "object": row["id"], "key": "name", "text": "Lüftung Nord", "was": "Lüftung Halle" }] });
    let e = w2.ai_tool(t, "engineering_cells_set", &cells).expect_err("the name read was replaced");
    assert!(e.contains("\"stale\""), "{e}");
}

#[test]
fn a_project_field_edited_alone_is_said_to_differ() {
    let (p, _second, file) = two_schematics("kxcore-solution-alone");
    // the project is not there: the schematic opens on its own
    let away = file.with_extension("kxp-weg");
    std::fs::rename(&file, &away).unwrap();
    let mut w = open(p.path());
    let st = w.project_state();
    assert!(st.file.is_none() && st.was_in_project, "{st:?}");
    let mut attrs = w.project_data().attributes;
    let i = attrs.iter().position(|a| a.label == "Projektnummer").unwrap();
    attrs[i].value = "E-2026-99".into();
    let r = w.project_data_set(attrs, true);
    assert!(r.message.contains("weicht jetzt vom Projekt ab"), "{}", r.message);
    w.save().unwrap();
    drop(w);
    // back in the project, the change is asked for
    std::fs::rename(&away, &file).unwrap();
    let mut w = open(p.path());
    let st = w.project_state();
    assert_eq!(st.deviations.len(), 1, "{:?}", st.deviations);
    assert_eq!(st.deviations[0].fact, Fact::Attribute("Projektnummer".into()));
}

#[test]
fn a_schematic_outside_the_project_folder_cannot_join() {
    let (p, _second, file) = two_schematics("kxcore-solution-outside");
    let other = kxtest::Projekt::mehrzweckhalle("kxcore-solution-outside-2");
    let mut w = open(other.path());
    let r = w.project_add_to(&file);
    assert!(!r.ok && r.message.contains("im Ordner des Projekts"), "{}", r.message);
    drop(p);
}

fn plant_name(file: &Path, code: &str) -> Option<String> {
    let project = kxproject::Project::read(file).unwrap();
    let name = project.objects().plants.iter().find(|(_, x)| x.code == code).map(|(_, x)| x.name.clone());
    name
}

#[test]
fn a_deviation_taken_into_the_project_is_undone_and_redone_in_the_project_file() {
    let (_p, second, file) = two_schematics("kxcore-solution-undo");
    let mut w2 = open(&second);
    rename_plant(&mut w2, "L01", "Lüftung Turnhalle");
    let fact = w2.project_state().deviations[0].fact.clone();
    assert!(w2.project_resolve(&fact, Choice::IntoProject).ok);
    assert_eq!(plant_name(&file, "L01").as_deref(), Some("Lüftung Turnhalle"));

    assert!(w2.undo());
    assert_eq!(plant_name(&file, "L01").as_deref(), Some("Lüftung Halle"), "the project file goes back");
    assert_eq!(w2.project_state().deviations.len(), 1, "and the deviation is there again");
    assert!(w2.redo());
    assert_eq!(plant_name(&file, "L01").as_deref(), Some("Lüftung Turnhalle"));
    assert!(w2.project_state().deviations.is_empty());
}

#[test]
fn a_project_field_changed_in_the_project_data_is_undone_in_the_project_file_and_the_title_block() {
    let (p, _second, file) = two_schematics("kxcore-solution-undo-data");
    let mut w = open(p.path());
    let mut attrs = w.project_data().attributes;
    let i = attrs.iter().position(|a| a.label == "Projektname").unwrap();
    let before = attrs[i].value.clone();
    attrs[i].value = "Halle Nord, Umbau".into();
    let r = w.project_data_set(attrs, true);
    assert!(r.message.contains("ändert das Projekt"), "{}", r.message);
    let name = |f: &Path| kxsdk::api::project::solution::project_values(&kxproject::Project::read(f).unwrap(), None).get(&Fact::Attribute("Projektname".into())).cloned().unwrap_or_default();
    assert_eq!(name(&file), "Halle Nord, Umbau");
    assert!(w.undo());
    assert_eq!(name(&file), before, "the project file goes back");
    assert_eq!(header(&w)[1], before, "the title block");
    assert_eq!(w.project_data().attributes.iter().find(|a| a.label == "Projektname").unwrap().value, before, "and the sidecar");
    assert!(w.project_state().deviations.is_empty());
}

#[test]
fn undoing_the_creation_of_a_project_deletes_its_file_at_the_next_save_and_redo_brings_it_back() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-solution-undo-create");
    let file = p.path().with_extension("kxp");
    let mut w = open(p.path());
    assert!(w.project_create().ok);
    assert!(file.is_file());
    assert!(w.undo());
    assert_eq!(w.project_state().file, None, "the schematic is on its own again");
    w.save().unwrap();
    assert!(!file.exists(), "undone and saved: no project file is left");
    // redo makes the project again, with its file
    assert!(w.redo());
    assert!(same_file(w.project_state().file.as_deref(), &file));
    assert!(file.is_file());
    w.save().unwrap();
    assert!(file.is_file(), "a project file that is back stays");
    // undone and made again before any save: the file is made anew and stays
    assert!(w.undo());
    assert!(w.project_create().ok, "the file of the undone creation does not stand in the way");
    w.save().unwrap();
    assert!(file.is_file());
    assert!(!w.flags().can_redo, "a new project step leaves no redo");
}

#[test]
fn joining_a_project_is_undone_and_redone() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-solution-undo-join");
    let second = p.dir().join("Schrank 2").join("Halle_Sued.ewf");
    kxtest::copy_dir(p.path(), &second);
    let mut w = open(p.path());
    assert!(w.project_create().ok);
    drop(w);
    let file = p.path().with_extension("kxp");
    let count = |f: &Path| kxproject::Project::read(f).unwrap().objects().schematics.iter().count();
    let mut w2 = open(&second);
    assert!(w2.project_add_to(&file).ok);
    assert_eq!(count(&file), 2);
    assert!(w2.undo());
    assert_eq!(count(&file), 1, "undo takes the schematic out of the project");
    assert_eq!(w2.project_state().file, None);
    assert!(w2.redo());
    assert_eq!(count(&file), 2);
    assert!(same_file(w2.project_state().file.as_deref(), &file));
}

#[test]
fn project_data_saved_without_writing_them_is_one_step() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-solution-undo-save");
    let mut w = open(p.path());
    let mut attrs = w.project_data().attributes;
    let before = attrs[0].value.clone();
    attrs[0].value = format!("{before} (neu)");
    assert!(w.project_data_set(attrs.clone(), false).ok);
    assert!(w.flags().can_undo);
    assert!(w.undo());
    assert_eq!(w.project_data().attributes[0].value, before);
    // nothing changed: no step
    let mut w = open(p.path());
    assert!(w.project_data_set(w.project_data().attributes, false).ok);
    assert!(!w.flags().can_undo);
}

#[test]
fn a_plant_code_is_unique_per_schematic_and_in_the_whole_project_only_when_the_project_says_so() {
    use kxcore::settings::Scope;
    use serde_json::json;
    let _einst = kxcore::settings::SettingsHere::enter();
    let (_p, second, file) = two_schematics_where("plant-scope", "schema");
    let codes = |s: kxproject::PlantScope| kxproject::Project::read(&file).unwrap().plant_clashes(s);
    assert!(codes(kxproject::PlantScope::Schematic).is_empty(), "each schematic has its own plants with the same codes");
    assert!(!codes(kxproject::PlantScope::Project).is_empty());

    let mut w = open(&second);
    assert!(w.project_state().deviations.is_empty(), "its own plants came in when it joined: {:?}", w.project_state().deviations);
    let r = w.setting_set("plants.code_scope", Scope::Project, Some(json!("projekt")), "");
    assert!(!r.ok && r.message.contains("mehrfach"), "{}", r.message);
    assert_eq!(kxproject::Project::read(&file).unwrap().head().plant_scope, kxproject::PlantScope::Schematic, "nothing changed");
    let r = w.setting_set("plants.code_scope", Scope::Project, Some(json!("dorf")), "");
    assert!(!r.ok, "{}", r.message);
}
