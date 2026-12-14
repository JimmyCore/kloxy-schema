//! Commands on the kloxy twin of an EWF project: written back with the project, the EWF files read as after the same
//! command on the EWF project itself.

use super::twin::{changed, snapshot, switch, switch_in_firm};
use kxcore::settings::SettingsHere;
use kxcore::{exec, exec_arg, CommandOut, Workspace};
use kxmodel::{Class, ElementId, P};
use std::collections::BTreeMap;

pub(super) const PAGE: i64 = 102;

/// What the command `run` leaves of the sample, saved: the EWF files (main file and sheets) and the answer. The project is
/// opened as EWF (`twin` false) or as its kloxy twin, which writes the EWF project back when it is saved.
fn after(tag: &str, twin: bool, run: impl FnOnce(&mut Workspace) -> CommandOut) -> (BTreeMap<String, Vec<u8>>, CommandOut) {
    after_in(&kxtest::Projekt::mehrzweckhalle(tag), twin, run)
}

/// As [`after`], on a project that is already there.
pub(crate) fn after_in(p: &kxtest::Projekt, twin: bool, run: impl FnOnce(&mut Workspace) -> CommandOut) -> (BTreeMap<String, Vec<u8>>, CommandOut) {
    switch(twin);
    after_switched(p, twin, run)
}

/// As [`after_in`] in the company folder of the thread, which the switch would drop.
pub(crate) fn after_in_firm(p: &kxtest::Projekt, twin: bool, run: impl FnOnce(&mut Workspace) -> CommandOut) -> (BTreeMap<String, Vec<u8>>, CommandOut) {
    let _firm = switch_in_firm(twin);
    after_switched(p, twin, run)
}

fn after_switched(p: &kxtest::Projekt, twin: bool, run: impl FnOnce(&mut Workspace) -> CommandOut) -> (BTreeMap<String, Vec<u8>>, CommandOut) {
    let mut w = Workspace::open(p.path());
    assert_eq!(w.doc.twin.is_some(), twin, "{:?}", w.info().error);
    let r = run(&mut w);
    assert!(r.ok, "{}", r.message);
    w.save().expect("saved");
    let files = snapshot(p.path())
        .into_iter()
        .filter(|(n, _)| n.ends_with(".ewm") || n.ends_with(".ewd"))
        .map(|(n, b)| (n.clone(), if n.ends_with(".ewd") { without_preview(&without_dates(&b)) } else { without_dates(&b) }))
        .collect();
    let mut files: BTreeMap<String, Vec<u8>> = files;
    files.insert("<carried>".into(), carried(p.path()).into_bytes());
    files.insert("<plc>".into(), plc_carried(p.path()).into_bytes());
    (files, r)
}

/// What the project file beside the EWF project holds of the names of plants and places, the letter profile and the path
/// rule, as text.
fn carried(ewf: &std::path::Path) -> String {
    let kp = kxsdk::project::sidecar::KProject::load(&kxsdk::project::sidecar::sidecar_path(ewf)).unwrap_or_default();
    format!(
        "{:?}",
        (&kp.anlagen, &kp.functions, &kp.locations, &kp.tag_profile, &kp.tag_rule, &kp.tag_pattern, kp.tag_reorder, kp.tag_split_strips, kp.tag_cables_serial, &kp.fixed_tags, &kp.table_pages)
    )
}

/// What the project file beside the EWF project holds of the PLC: the record, the controllers and the seats.
fn plc_carried(ewf: &std::path::Path) -> String {
    let kp = kxsdk::project::sidecar::KProject::load(&kxsdk::project::sidecar::sidecar_path(ewf)).unwrap_or_default();
    format!("{:?}", (&kp.plc, &kp.controllers, &kp.seats))
}

/// The file without the lines that carry the day of the last change (the day the test runs, not what the command did).
pub(super) fn without_dates(bytes: &[u8]) -> Vec<u8> {
    bytes.split_inclusive(|b| *b == 10).filter(|l| !l.starts_with(b"mod ") && !l.starts_with(b"modify ") && !l.starts_with(b"secs ")).flatten().copied().collect()
}

/// A sheet without its preview picture (`data <n>` and the n bytes after it): EWF draws it again for every sheet it
/// touched, a twin only for the sheets whose content it wrote.
pub(super) fn without_preview(bytes: &[u8]) -> Vec<u8> {
    let Some(at) = bytes.windows(6).position(|w| w == b"\ndata ") else { return bytes.to_vec() };
    let start = at + 6;
    let digits = bytes[start..].iter().take_while(|b| b.is_ascii_digit()).count();
    let n: usize = std::str::from_utf8(&bytes[start..start + digits]).ok().and_then(|d| d.parse().ok()).unwrap_or(0);
    let end = (start + digits + 1 + n).min(bytes.len());
    [&bytes[..at], &bytes[end..]].concat()
}

/// The same command on the EWF project and on its twin leaves the same EWF files.
fn same_files(tag: &str, run: impl Fn(&mut Workspace) -> CommandOut) -> (CommandOut, CommandOut) {
    same_files_with(tag, false, run)
}

/// [`same_files`] for a test that works in a company folder of its own: the thread keeps it across the switch.
fn same_files_in_firm(tag: &str, run: impl Fn(&mut Workspace) -> CommandOut) -> (CommandOut, CommandOut) {
    same_files_with(tag, true, run)
}

fn same_files_with(tag: &str, in_firm: bool, run: impl Fn(&mut Workspace) -> CommandOut) -> (CommandOut, CommandOut) {
    let go = |tag: String, twin: bool| {
        let p = kxtest::Projekt::mehrzweckhalle(&tag);
        if in_firm {
            after_in_firm(&p, twin, &run)
        } else {
            after_in(&p, twin, &run)
        }
    };
    let (ewf, a) = go(format!("{tag}-ewf"), false);
    let (twin, b) = go(format!("{tag}-twin"), true);
    assert_eq!(changed(&ewf, &twin), Vec::<String>::new(), "the EWF files differ");
    (a, b)
}

/// A spot on the sheet with nothing around it.
pub(super) fn free_spot(w: &Workspace) -> P {
    let m = w.doc.model(PAGE).expect("the sheet");
    let f = m.header.frame;
    let busy = |p: P| {
        let near = |q: P| (q[0] - p[0]).abs() < 130.0 && (q[1] - p[1]).abs() < 90.0;
        m.devices.iter().any(|d| near(d.at) || d.bbox.is_some_and(|b| near([b[0], b[1]]) || near([b[2], b[3]]))) || m.wires.iter().any(|x| near(x.a) || near(x.b))
    };
    let mut y = f[1] + 40.0;
    while y < f[1] + f[3] - 100.0 {
        let mut x = f[0] + 40.0;
        while x < f[0] + f[2] - 160.0 {
            if !busy([x, y]) {
                return [x, y];
            }
            x += 20.0;
        }
        y += 20.0;
    }
    panic!("no free spot on the sheet");
}

/// Crooked, doubled and branching wires from `at`, drawn and selected.
pub(super) fn draw_untidy_wires(w: &mut Workspace, at: P) {
    let pieces = [
        (at, [at[0] + 50.0, at[1] + 3.0]),
        ([at[0] + 50.0, at[1] + 3.0], [at[0] + 100.0, at[1] + 3.0]),
        ([at[0] + 100.0, at[1] + 3.0], [at[0] + 50.0, at[1] + 3.0]),
        ([at[0] + 75.0, at[1] + 3.0], [at[0] + 75.0, at[1] + 60.0]),
    ];
    let new: Vec<ElementId> = w.doc.edit(PAGE, |s| Ok(kxsdk::ops::add_wires(s, PAGE, &pieces, None, false))).expect("wires drawn").value;
    w.view.set_sel_page(PAGE);
    w.select_ids(PAGE, new);
}

#[test]
fn switching_the_designation_letters_is_written_back_as_ewf_does_it() {
    let _settings = SettingsHere::enter();
    let (a, b) = same_files("twin-desig", |w| exec_arg(w, "proj.designations.apply", Some("81346-2009")));
    assert!(a.message.contains("umgestellt") && b.message == a.message, "{} / {}", a.message, b.message);
}

/// Crooked, doubled and branching wires on a free spot, selected: arranged on both stores to the same wires and dots.
#[test]
fn arranged_wires_are_written_back_as_ewf_arranges_them() {
    let _settings = SettingsHere::enter();
    let (a, b) = same_files("twin-tidy", |w| {
        draw_untidy_wires(w, free_spot(w));
        exec(w, "arr.wires")
    });
    assert!(a.message.contains("Leitungen geordnet") && b.message == a.message, "{} / {}", a.message, b.message);
}

/// A wire taken away from a terminal changes where the terminal leads to: the terminal plan of the EWF project follows when
/// the twin is written back, as after the command on EWF; without the command EWF keeps the plan as it was.
#[test]
fn the_terminal_plan_follows_the_wiring_when_the_twin_is_written_back() {
    let _settings = SettingsHere::enter();
    let cut = |w: &mut Workspace, plan: bool| {
        // the first wire that ends on a pin of a terminal, on whatever sheet
        let (page, wire) = w
            .doc
            .page_nums()
            .into_iter()
            .find_map(|page| {
                let m = w.doc.model(page)?;
                let ends: Vec<P> = m.devices.iter().filter(|d| d.class == Class::Terminal).flat_map(|d| d.pins.iter().map(|p| p.at)).collect();
                m.wires.iter().find(|x| ends.iter().any(|e| kxmodel::same(x.a, *e) || kxmodel::same(x.b, *e))).map(|x| (page, x.id))
            })
            .expect("a wire on a terminal");
        w.doc.edit(page, |s| kxsdk::ops::delete(s, page, &[wire]).map(|_| ())).expect("deleted");
        if plan {
            exec(w, "term.plan")
        } else {
            CommandOut { ok: true, ..Default::default() }
        }
    };
    let (ewf, _) = after("twin-plan-ewf", false, |w| cut(w, true));
    let (twin, _) = after("twin-plan-twin", true, |w| cut(w, true));
    assert_eq!(changed(&ewf, &twin), Vec::<String>::new(), "the EWF files differ");
    let (only_cut, _) = after("twin-plan-cut", false, |w| cut(w, false));
    assert_eq!(changed(&only_cut, &ewf), vec!["main.ewm".to_string()], "the plan is rebuilt in the main file only");
}

#[test]
fn the_ported_commands_answer_on_a_twin_without_a_project_change_when_nothing_is_to_do() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-quiet");
    let mut w = Workspace::open(p.path());
    w.view.set_sel_page(PAGE);
    let r = exec(&mut w, "arr.wires");
    assert!(r.message.contains("schon sauber") && r.changed.is_empty(), "arr.wires: {}", r.message);
    assert!(!w.info().dirty && !w.flags().can_undo);
    // a profile once applied and saved leaves nothing to do the second time
    let r = exec_arg(&mut w, "proj.designations.apply", Some("81346-2009"));
    assert!(r.ok && r.message.contains("umgestellt"), "{}", r.message);
    w.save().expect("saved");
    let r = exec_arg(&mut w, "proj.designations.apply", Some("81346-2009"));
    assert!(r.ok && r.changed.is_empty() && !w.info().dirty, "{}", r.message);
    // the sample keeps a terminal plan that is behind its wiring: the twin takes it over when saved, once
    let r = exec(&mut w, "term.plan");
    assert!(r.ok && r.message.contains("beim Speichern"), "{}", r.message);
    assert!(w.info().dirty);
    w.save().expect("saved");
    let r = exec(&mut w, "term.plan");
    assert!(r.ok && r.message.contains("schon aktuell") && !w.info().dirty, "{}", r.message);
}

/// Project attributes aimed at a free field of the form are written into every sheet of the EWF project as EWF writes them.
#[test]
fn project_attributes_with_a_free_field_are_written_back_as_ewf_writes_them() {
    use kxsdk::project::sidecar::{Attribute, Target};
    let _settings = SettingsHere::enter();
    let (a, b) = same_files("twin-attrs", |w| {
        let d = w.project_data();
        let field = d.fields.first().expect("a free field");
        let mut rows = d.attributes.clone();
        rows.iter_mut().find(|a| a.label == "Projektnummer").expect("the number").value = "P-77".into();
        let author = rows.iter_mut().find(|a| a.label == "Bearbeiter").expect("the author");
        author.value = "A. Muster".into();
        author.target = Target::Field { rect: field.rect, label: field.label.clone() };
        rows.push(Attribute { label: "Bauherr".into(), value: "Gemeinde".into(), target: Target::None });
        w.project_data_set(rows, true)
    });
    assert!(a.ok && b.ok, "{} / {}", a.message, b.message);
}

/// An attribute without a field is kept in the sidecar of the EWF project, next to the three project texts, as EWF keeps it.
#[test]
fn a_project_attribute_without_a_field_is_written_to_the_sidecar_as_ewf_writes_it() {
    use kxsdk::project::sidecar::{sidecar_path, Attribute, KProject, Target};
    let _settings = SettingsHere::enter();
    let run = |tag: &str, twin: bool| {
        switch(twin);
        let p = kxtest::Projekt::mehrzweckhalle(tag);
        let mut w = Workspace::open(p.path());
        let mut rows = w.project_data().attributes.clone();
        rows.iter_mut().find(|a| a.label == "Projektnummer").expect("the number").value = "P-78".into();
        rows.push(Attribute { label: "Bauherr".into(), value: "Gemeinde".into(), target: Target::None });
        assert!(w.project_data_set(rows, false).ok);
        w.save().expect("saved");
        KProject::load(&sidecar_path(p.path())).expect("a sidecar").attributes
    };
    let (ewf, twin) = (run("twin-sidecar-ewf", false), run("twin-sidecar-twin", true));
    assert!(twin.iter().any(|a| a.label == "Bauherr" && a.value == "Gemeinde"), "{twin:?}");
    assert_eq!(twin, ewf, "the same rows");
}

/// The company logo, as a text or a picture, is written back as EWF writes it.
#[test]
fn the_company_logo_is_written_back_as_ewf_writes_it() {
    let _settings = SettingsHere::enter();
    let firm = kxtest::Temp::new("twin-logo-dir");
    let _firm = kxcore::projdata::CompanyDirHere::enter(firm.path());
    let mut profile = kxsdk::standard::company::CompanyProfile { logo_lines: vec!["Muster AG".into(), "Haustechnik".into()], logo_size: 20.0, ..Default::default() };
    profile.save(firm.path()).expect("profile saved");
    let apply = |w: &mut Workspace| exec_arg(w, "proj.company", Some("anwenden"));
    let (a, b) = same_files_in_firm("twin-logo-text", apply);
    assert!(a.ok && b.ok && a.message == b.message, "{} / {}", a.message, b.message);
    // a picture
    let raster = kxewf::image::Raster { w: 4, h: 2, rgba: (0..8).flat_map(|i| [i * 30, 120, 200, 255]).collect() };
    std::fs::write(firm.path().join("Logo.png"), kxewf::image::encode_png(&raster)).unwrap();
    profile.logo_image = Some("Logo.png".into());
    profile.save(firm.path()).expect("profile saved");
    let (a, b) = same_files_in_firm("twin-logo-picture", apply);
    assert!(a.ok && b.ok, "{} / {}", a.message, b.message);
}

/// The fixed texts of the forms in translation are written back as EWF writes them.
#[test]
fn translated_form_texts_are_written_back_as_ewf_writes_them() {
    let _settings = SettingsHere::enter();
    let (a, b) = same_files("twin-translate", |w| {
        let dir = w.doc.path.as_ref().and_then(|p| p.parent()).expect("a folder").to_path_buf();
        let word = w
            .doc
            .model(PAGE)
            .unwrap()
            .form_items
            .iter()
            .filter(|f| f.kind == kxmodel::FormKind::Other)
            .filter_map(|f| f.text.clone())
            .find(|t| t.chars().count() > 3 && t.chars().all(char::is_alphabetic))
            .expect("a fixed form text");
        let table = dir.join("Texte_zz.txt");
        std::fs::write(&table, format!("Zweitsprache\n\n*{word}\n>Translated\n")).unwrap();
        exec_arg(w, "proj.translate", Some(&format!("sprache={}", table.display())))
    });
    assert!(a.message.contains("übersetzt") && b.message == a.message, "{} / {}", a.message, b.message);
}

/// A release (index, rows of the title block, change sheet) is written back as EWF writes it. The files are the same but
/// the one of the new change sheet, which a twin makes from the form like any new sheet; what that sheet shows is the same.
/// The clouds are left out: their size follows the extent of the text, which the stores measure alike but not to the point.
#[test]
fn a_release_is_written_back_as_ewf_writes_it() {
    use kxdocs::revisions::RevSettings;
    use kxmodel::edit::Edit;
    use std::cell::RefCell;
    let _settings = SettingsHere::enter();
    let release = |shown: &RefCell<Vec<String>>, w: &mut Workspace| {
        w.rev_start().expect("started");
        w.doc.rev_settings_set(RevSettings { clouds: false, author: "AW".into(), ..RevSettings::default() }).expect("settings");
        w.doc.rev_new("Test", Some("2026-01-05"), Some("AW")).expect("a new revision");
        w.doc
            .edit(PAGE, |s| {
                let sheet = s.open_sheet(PAGE).expect("the sheet");
                s.apply(&Edit::AddText { sheet, at: [120.0, 60.0], text: "Änderung".into(), size: 9.0 }).map(|_| ())
            })
            .expect("a new text");
        w.doc.rev_refresh().expect("changes recorded");
        let o = w.rev_release().expect("released");
        let sheet = w.doc.revisions().settings.sheet_page.expect("a change sheet");
        let mut texts: Vec<String> = w.doc.model(sheet).expect("the change sheet").texts.iter().map(|t| t.text.clone()).collect();
        texts.sort();
        *shown.borrow_mut() = texts;
        CommandOut { ok: true, message: o.message, ..Default::default() }
    };
    let (on_ewf, on_twin) = (RefCell::new(Vec::new()), RefCell::new(Vec::new()));
    let (ewf, a) = after("twin-release-ewf", false, |w| release(&on_ewf, w));
    let (twin, b) = after("twin-release-twin", true, |w| release(&on_twin, w));
    assert_eq!(changed(&ewf, &twin), vec!["0106.ewd".to_string()], "the EWF files differ");
    assert!(a.message.contains("freigegeben") && b.message == a.message, "{} / {}", a.message, b.message);
    assert!(on_ewf.borrow().iter().any(|t| t == "Test"), "{:?}", on_ewf.borrow());
    assert_eq!(on_twin.borrow().clone(), on_ewf.borrow().clone(), "the change sheet shows the same");
}

/// The table sheets of a list are written back as EWF writes them: the main file and the sheet numbers kept in the project
/// file are the same, the new sheets (made from the form like any new sheet) show the same texts.
#[test]
fn table_sheets_are_written_back_as_ewf_writes_them() {
    use std::cell::RefCell;
    let _settings = SettingsHere::enter();
    let run = |shown: &RefCell<Vec<(i64, Vec<String>)>>, w: &mut Workspace| {
        let before = w.doc.page_nums();
        let r = exec_arg(w, "eval.list", Some("art=bauteile;blatt=ja"));
        let new: Vec<i64> = w.doc.page_nums().into_iter().filter(|n| !before.contains(n)).collect();
        *shown.borrow_mut() = new
            .into_iter()
            .map(|n| {
                let mut texts: Vec<String> = w.doc.model(n).expect("a new sheet").texts.iter().map(|t| t.text.clone()).collect();
                texts.sort();
                (n, texts)
            })
            .collect();
        r
    };
    let (on_ewf, on_twin) = (RefCell::new(Vec::new()), RefCell::new(Vec::new()));
    let (ewf, a) = after("twin-tables-ewf", false, |w| run(&on_ewf, w));
    let (twin, b) = after("twin-tables-twin", true, |w| run(&on_twin, w));
    let new: Vec<String> = on_ewf.borrow().iter().map(|(n, _)| format!("{n:04}.ewd")).collect();
    assert!(!new.is_empty() && a.message.contains("geschrieben") && b.message == a.message, "{} / {}", a.message, b.message);
    assert!(changed(&ewf, &twin).iter().all(|n| new.contains(n)), "{:?} differ, only {new:?} may", changed(&ewf, &twin));
    assert_eq!(on_twin.borrow().clone(), on_ewf.borrow().clone(), "the sheets show the same");
    assert!(on_ewf.borrow().iter().any(|(_, t)| t.iter().any(|x| x == "Bauteilliste (1/1)" || x == "Schrank")), "{:?}", on_ewf.borrow());
}

/// A picture logo replaced by no logo is written back as EWF does it.
#[test]
fn a_picture_logo_replaced_by_no_logo_is_written_back_as_ewf_writes_it() {
    let _settings = SettingsHere::enter();
    let firm = kxtest::Temp::new("twin-logo-none-dir");
    let _firm = kxcore::projdata::CompanyDirHere::enter(firm.path());
    let raster = kxewf::image::Raster { w: 4, h: 2, rgba: (0..8).flat_map(|i| [i * 30, 120, 200, 255]).collect() };
    std::fs::write(firm.path().join("Logo.png"), kxewf::image::encode_png(&raster)).unwrap();
    let (a, b) = same_files_in_firm("twin-logo-none", |w| {
        let picture = kxsdk::standard::company::CompanyProfile { logo_image: Some("Logo.png".into()), ..Default::default() };
        picture.save(firm.path()).expect("profile saved");
        assert!(exec_arg(w, "proj.company", Some("anwenden")).ok);
        kxsdk::standard::company::CompanyProfile::default().save(firm.path()).expect("profile saved");
        exec_arg(w, "proj.company", Some("anwenden"))
    });
    assert!(a.ok && b.ok, "{} / {}", a.message, b.message);
}

/// The names of plants and places are written back to the project file as EWF writes them.
#[test]
fn the_names_of_plants_and_places_are_written_back_as_ewf_writes_them() {
    let _settings = SettingsHere::enter();
    let set = |w: &mut Workspace| {
        let info = w.doc.levels();
        let (plant, place) = (info.plants.first().expect("a plant").anl.clone(), info.places.first().expect("a place").ort.clone());
        exec_arg(w, "proj.levels", Some(&format!("name:{plant}=Heizgruppe Nord;fn:{plant}=H0;ort:{place}=B1")))
    };
    let (ewf, a) = after("twin-levels-ewf", false, set);
    let (twin, b) = after("twin-levels-twin", true, set);
    assert_eq!(changed(&ewf, &twin), Vec::<String>::new(), "the EWF files differ");
    assert!(b.message == a.message, "{} / {}", a.message, b.message);
    assert!(String::from_utf8_lossy(&twin["<carried>"]).contains("Heizgruppe Nord"), "the name is in the project file");
}

/// Every setting of the path rule, the rule off and on again and a tag set by hand are written back as EWF writes them.
#[test]
fn the_settings_of_the_path_rule_are_written_back_as_ewf_writes_them() {
    let _settings = SettingsHere::enter();
    for (tag, arg) in [
        ("twin-rule-off", "nummer"),
        ("twin-rule-pattern", "muster={bk}{blatt}{pfad}"),
        ("twin-rule-reorder", "index=neu"),
        ("twin-rule-split", "leisten=aufteilen"),
        ("twin-rule-cables", "kabel=fortlaufend"),
    ] {
        let (a, b) = same_files(tag, |w| exec_arg(w, "proj.tagrule", Some(arg)));
        assert!(a.ok && b.ok, "{arg}: {} / {}", a.message, b.message);
    }
    // off, then on again with the options kept
    let (a, b) = same_files("twin-rule-off-on", |w| {
        assert!(exec_arg(w, "proj.tagrule", Some("kabel=fortlaufend")).ok);
        assert!(exec_arg(w, "proj.tagrule", Some("nummer")).ok);
        exec_arg(w, "proj.tagrule", Some("pfad"))
    });
    assert!(a.ok && b.ok, "{} / {}", a.message, b.message);
}

/// A tag set by hand stays against the path rule: the project file of the twin names the device as EWF does. (The tag
/// itself is a sheet matter, which EWF enters as a new tag record and the twin as a changed one.)
#[test]
fn a_tag_set_by_hand_is_fixed_in_the_project_file_as_on_ewf() {
    let _settings = SettingsHere::enter();
    let set = |w: &mut Workspace| {
        let id = w.doc.model(PAGE).unwrap().devices.iter().find(|d| d.class == Class::Field(kxmodel::FieldKind::Motor) && d.placement.is_some()).expect("a motor").id;
        w.select_ids(PAGE, [id]);
        exec_arg(w, "dev.tag", Some("-M9"))
    };
    let (ewf, _) = after("twin-fixed-ewf", false, set);
    let (twin, _) = after("twin-fixed-twin", true, set);
    assert_eq!(ewf["<carried>"], twin["<carried>"]);
    assert!(!String::from_utf8_lossy(&twin["<carried>"]).ends_with("[])"), "a device is fixed");
}
