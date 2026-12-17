//! The settings of a project go with it through a conversion: the sidecar of an EWF project and the project file of a
//! kloxy project hold the same values by key.

use super::open;
use kxadapter::ewf as convert;
use kxsdk::api::project::sidecar::{sidecar_path, KProject};
use serde_json::json;

#[test]
fn the_settings_of_a_project_survive_the_way_to_kloxy_and_back_to_a_new_ewf_project() {
    let (mut s, p) = open("settings");
    let mut kp = KProject::load(&sidecar_path(p.path())).expect("the sample has a sidecar");
    kp.settings.insert("plc.spare_channels".into(), json!(2));
    kp.settings.insert("norm.cover_words".into(), json!(["deckblatt", "umschlag"]));
    let first = convert::to_kloxy_with(&mut s, Some(&kp));
    assert_eq!(first.data.project.settings, kp.settings, "the settings go into the project file");
    // the folder of a kloxy project keeps them
    let dir = p.dir().join("Settings.kxs");
    convert::write_kxs_with(&mut s, Some(&kp), &dir).expect("written");
    assert_eq!(kxkxp::Folder::open(&dir).expect("read back").data.project.settings, kp.settings);
    // a new EWF project gets them in its sidecar
    let form = kxtest::vendor("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    let target = p.dir().join("Settings.ewf");
    convert::to_ewf(&first.data, &first.sheets, p.path(), &form, &target).expect("written");
    assert_eq!(KProject::load(&sidecar_path(&target)).expect("the new project has a sidecar").settings, kp.settings);
}
