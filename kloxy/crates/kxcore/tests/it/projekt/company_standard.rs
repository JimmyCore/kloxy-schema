//! The company standard as a versioned whole: its log, the version a project follows and what is newer, taking a version over
//! as one undo step, a standard as one file, and the assistant that sets up a new company.

use kxcore::settings::admin::{self, Colours, Letters, NewCompany};
use kxcore::settings::{self, Cx, Existing, Scope, SettingsHere};
use kxcore::users::{Role, SignedIn, SignedInHere};
use kxcore::{projdata::CompanyDirHere, Workspace};
use kxsdk::api::standard::drawing::ChangeKind;
use kxsdk::api::standard::forms::Paper;
use serde_json::json;
use std::collections::BTreeMap;

/// The person who maintains the standard, named Anna, signed in with settings of her own.
fn manager() -> (SettingsHere, SignedInHere) {
    (SettingsHere::enter(), SignedInHere::enter(SignedIn::named("anna", "Anna Muster", &[Role::Standard])))
}

struct Fx {
    w: Workspace,
    firma: kxtest::Temp,
    _company: CompanyDirHere,
    _p: kxtest::Projekt,
    _here: (SettingsHere, SignedInHere),
}

/// The sample project with a company folder of its own that already holds version 1 of a standard.
fn open(tag: &str) -> Fx {
    let here = manager();
    let firma = kxtest::Temp::new(&format!("cs-{tag}"));
    let company = CompanyDirHere::enter(firma.path());
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    settings::STANDARD_WIRE_WIDTH.set_company(firma.path(), Some(1.5), "Start").unwrap();
    Fx { w: Workspace::open(p.path()), firma, _company: company, _p: p, _here: here }
}

fn tags(w: &Workspace) -> BTreeMap<String, String> {
    w.doc.devices().tagged().map(|t| (format!("{:?}", t.id()), t.tag().to_string())).collect()
}

fn width_in(w: &Workspace) -> f64 {
    settings::STANDARD_WIRE_WIDTH.resolve(&Cx::of(&w.doc)).value
}

#[test]
fn delivery_company_lock_consent_survives_offline_work_but_not_a_changed_rule() {
    use settings::{Origin, CHANNELS_AKS};
    let mut f = open("delivery-company");
    let dir = f.firma.path();
    let mut rule = CHANNELS_AKS.value_in(&f.w.doc);
    rule.separator = ".".into();
    CHANNELS_AKS.set_company(dir, Some(rule.clone()), "Firma").unwrap();
    settings::find("channels.aks").unwrap().lock_company(dir, true, "Gesperrt").unwrap();
    let bundle = kxtest::Temp::new("delivery-transfer");
    let transfer = bundle.join("Firma.kxstd");
    admin::export_to(&transfer).unwrap();
    let second = kxtest::Temp::new("delivery-second");
    {
        let _other = CompanyDirHere::enter(second.path());
        admin::import_from(&transfer).unwrap();
        assert_eq!(CHANNELS_AKS.resolve(&Cx::program()).value, rule);
        assert!(CHANNELS_AKS.resolve(&Cx::program()).locked);
    }
    assert!(f.w.standard_update(Existing::Keep).ok);
    let mark = f.w.doc.step_mark();
    assert!(f.w.standard_update(Existing::Keep).ok);
    assert_eq!(f.w.doc.step_mark(), mark);
    let conflict = f.w.profile_preview("bern").unwrap();
    assert!(conflict.conflict);
    assert!(!f.w.profile_apply(conflict.clone(), false, false).ok);
    assert_eq!(CHANNELS_AKS.value_in(&f.w.doc), rule);
    let applied = f.w.profile_apply(conflict, false, true);
    assert!(applied.ok, "{}", applied.message);
    assert_eq!(CHANNELS_AKS.resolve(&f.w.settings_cx()).origin, Origin::ClientProfile);
    f.w.save().unwrap();
    let path = f.w.doc.path.clone().unwrap();
    {
        let offline = kxtest::Temp::new("delivery-offline");
        let _disconnected = CompanyDirHere::enter(offline.path());
        let mut local = Workspace::open(&path);
        assert_eq!(CHANNELS_AKS.value_in(&local.doc).separator, "-");
        let preview = local.profile_preview("order-principle").unwrap();
        assert!(local.profile_apply(preview, false, false).ok);
        local.save().unwrap();
    }
    rule.separator = "_".into();
    CHANNELS_AKS.set_company(dir, Some(rule.clone()), "Neuer Standard").unwrap();
    let mut synced = Workspace::open(&path);
    assert!(synced.profile_preview("order-principle").unwrap().active);
    assert_eq!(CHANNELS_AKS.value_in(&synced.doc).separator, "-");
    assert!(synced.standard_update(Existing::Keep).ok);
    assert_eq!(CHANNELS_AKS.value_in(&synced.doc), rule);
    let again = synced.profile_preview("bern").unwrap();
    assert!(again.conflict);
    assert!(synced.profile_apply(again, false, true).ok);
    assert_eq!(CHANNELS_AKS.value_in(&synced.doc).separator, "-");
}

#[test]
fn every_change_of_the_company_standard_is_a_version_with_the_person_and_old_and_new() {
    let _here = manager();
    let firma = kxtest::Temp::new("cs-log");
    let _c = CompanyDirHere::enter(firma.path());
    let dir = firma.path();
    settings::STANDARD_WIRE_WIDTH.set_company(dir, Some(2.0), "Strichstärke").unwrap();
    settings::find("standard.tag_profile").unwrap().lock_company(dir, true, "Buchstaben festgelegt").unwrap();
    settings::COMPANY_LOGO_SIZE.set_company(dir, Some(30.0), "").unwrap();
    let o = admin::overview().unwrap();
    assert_eq!((o.exists, o.version, o.log.len(), o.author.as_str(), o.manager), (true, 3, 3, "Anna Muster", true));
    // newest first
    let [third, second, first] = &o.log[..] else { panic!("{:?}", o.log) };
    assert_eq!((first.version, first.author.as_str(), first.note.as_str()), (1, "Anna Muster", "Strichstärke"));
    let width = first.changes.iter().find(|c| c.key == "standard.wire_width" && c.kind == ChangeKind::Value).expect("the value");
    assert_eq!((width.old.clone(), width.new.clone()), (Some(json!(1.0)), Some(json!(2.0))));
    assert_eq!(second.changes.iter().map(|c| (c.key.as_str(), c.kind, c.new.clone())).collect::<Vec<_>>(), [("standard.tag_profile", ChangeKind::Lock, Some(json!(true)))]);
    let logo = &third.changes[0];
    assert_eq!((logo.key.as_str(), logo.old.clone(), logo.new.clone(), third.note.as_str()), ("company.logo_size", Some(json!(24.0)), Some(json!(30.0)), "Einstellung geändert"));
    // a read changes nothing
    assert_eq!(admin::overview().unwrap().version, 3);
}

#[test]
fn a_file_changed_by_hand_is_noted_as_a_version_once() {
    let _here = manager();
    let firma = kxtest::Temp::new("cs-files");
    let _c = CompanyDirHere::enter(firma.path());
    let dir = firma.path();
    settings::STANDARD_WIRE_WIDTH.set_company(dir, Some(2.0), "").unwrap();
    std::fs::create_dir_all(dir.join("Formulare")).unwrap();
    std::fs::write(dir.join("Formulare").join("A3.ewp"), b"form").unwrap();
    let o = admin::overview().unwrap();
    assert_eq!(o.version, 2);
    let entry = &o.log[0];
    assert_eq!((entry.note.as_str(), entry.author.as_str()), ("Datei Formulare/A3.ewp: neu", "Anna Muster"));
    assert_eq!((entry.changes[0].kind, entry.changes[0].old.is_none(), entry.changes[0].new.is_some()), (ChangeKind::File, true, true));
    assert_eq!(admin::overview().unwrap().version, 2, "noted once");
    // a change by hand of the same file is the next version, and the profile is no file of the company's forms
    std::fs::write(dir.join("Formulare").join("A3.ewp"), b"other").unwrap();
    let o = admin::overview().unwrap();
    assert_eq!((o.version, o.log[0].note.as_str()), (3, "Datei Formulare/A3.ewp: geändert"));
}

#[test]
fn a_project_without_a_version_follows_none_until_it_takes_one() {
    let mut f = open("cs-first");
    let s = f.w.standard_status();
    assert_eq!((s.project, s.exists, s.version, s.followed, s.newer, s.offered), (true, true, 1, None, false, false));
    assert_eq!(s.text, "Firmenstandard 1, das Projekt folgt keiner Version");
    assert_eq!(width_in(&f.w), 1.5, "it reads the folder");
    let out = f.w.standard_update(Existing::Keep);
    assert!(out.ok, "{}", out.message);
    assert_eq!(f.w.standard_status().followed, Some(1));
    // one undo step takes the version back
    assert!(f.w.undo());
    assert_eq!(f.w.standard_status().followed, None);
}

#[test]
fn a_project_shows_a_newer_standard_with_its_differences_and_keeps_its_own_version_until_it_takes_it() {
    let mut f = open("cs-newer");
    assert!(f.w.standard_update(Existing::Keep).ok);
    let dir = f.firma.path().to_path_buf();
    settings::STANDARD_WIRE_WIDTH.set_company(&dir, Some(3.0), "dicker").unwrap();
    settings::STANDARD_TAG_PROFILE.set_company(&dir, Some("81346-2009".into()), "Buchstaben").unwrap();
    // the project follows 1, the folder has 3
    let s = f.w.standard_status();
    assert_eq!((s.version, s.followed, s.newer, s.offered), (3, Some(1), true, true));
    assert_eq!(s.text, "Firmenstandard 3 verfügbar (Projekt folgt 1)");
    assert_eq!(width_in(&f.w), 1.5, "the project resolves against the version it follows");
    assert_eq!(settings::STANDARD_WIRE_WIDTH.value(), 3.0, "the program reads the folder");
    let view = f.w.setting_view(None, "Strichstärke");
    let row = view.iter().find(|v| v.meta.key == "standard.wire_width").unwrap();
    assert_eq!((row.value.clone(), row.company.clone(), row.followed.clone()), (json!(1.5), Some(json!(3.0)), Some(json!(1.5))));
    // the differences, setting by setting, with what the sheets would do
    let diff = f.w.standard_diff().unwrap();
    let item = |key: &str| diff.items.iter().find(|i| i.key == key).unwrap_or_else(|| panic!("{key}: {:?}", diff.items.iter().map(|i| &i.key).collect::<Vec<_>>()));
    let (width, letters) = (item("standard.wire_width"), item("standard.tag_profile"));
    assert_eq!((width.old.clone(), width.new.clone(), width.overridden, width.kind), (Some(json!(1.5)), Some(json!(3.0)), false, ChangeKind::Value));
    assert_eq!(width.label, "Strichstärke der Leitungen");
    let effect = letters.effect.as_ref().expect("the letters touch tags");
    assert!(effect.count > 0 && !letters.overridden, "{letters:?}");
    assert_eq!(letters.touches, Some(settings::Touch::Letters));
    // the look changes nothing: the project still follows 1 and has no step more
    assert_eq!(f.w.standard_status().followed, Some(1));
}

#[test]
fn taking_a_version_over_is_one_undo_step_and_the_tags_follow_the_letters() {
    let mut f = open("cs-follow");
    assert!(f.w.standard_update(Existing::Keep).ok);
    let dir = f.firma.path().to_path_buf();
    settings::STANDARD_WIRE_WIDTH.set_company(&dir, Some(3.0), "dicker").unwrap();
    settings::STANDARD_TAG_PROFILE.set_company(&dir, Some("81346-2009".into()), "Buchstaben").unwrap();
    let start = tags(&f.w);
    let count = f.w.standard_diff().unwrap().items.iter().find_map(|i| i.effect.as_ref().map(|e| e.count)).expect("an effect");
    let steps = f.w.flags().can_undo;
    assert!(steps, "the first version is a step");
    let out = f.w.standard_update(Existing::Follow);
    assert!(out.ok, "{}", out.message);
    assert!(out.message.contains("Firmenstandard 3 übernommen") && out.message.contains(&format!("{count} Kennzeichen umbenannt")), "{}", out.message);
    let after = tags(&f.w);
    assert_eq!(after.iter().filter(|(k, v)| start.get(*k) != Some(*v)).count(), count, "the look counted what the change did");
    assert_eq!((f.w.doc.tag_profile().as_str(), width_in(&f.w), f.w.standard_status().followed), ("81346-2009", 3.0, Some(3)));
    assert!(!f.w.standard_status().newer);
    // one step takes everything back: tags, letter profile and the version
    assert!(f.w.undo());
    assert_eq!(tags(&f.w), start);
    assert_eq!((f.w.doc.tag_profile().as_str(), width_in(&f.w), f.w.standard_status().followed), ("din40719", 1.5, Some(1)));
    assert!(f.w.standard_status().newer, "it is offered again");
    assert!(f.w.redo());
    assert_eq!((tags(&f.w), f.w.standard_status().followed), (after, Some(3)));
}

#[test]
fn taking_a_version_over_for_new_work_only_leaves_every_tag_as_it_is() {
    let mut f = open("cs-keep");
    assert!(f.w.standard_update(Existing::Keep).ok);
    let dir = f.firma.path().to_path_buf();
    settings::STANDARD_TAG_PROFILE.set_company(&dir, Some("81346-2009".into()), "Buchstaben").unwrap();
    let start = tags(&f.w);
    let out = f.w.standard_update(Existing::Keep);
    assert!(out.ok, "{}", out.message);
    assert_eq!((tags(&f.w), f.w.doc.tag_profile().as_str(), f.w.standard_status().followed), (start, "81346-2009", Some(2)));
}

#[test]
fn a_value_the_project_set_itself_stays_and_is_named_as_overriding() {
    let mut f = open("cs-override");
    assert!(f.w.standard_update(Existing::Keep).ok);
    let own = json!([{ "potential": "L1", "colour": "BK" }]);
    assert!(f.w.setting_set("norm.conductor_colours", Scope::Project, Some(own.clone()), "").ok);
    settings::NORM_CONDUCTOR_COLOURS.set_company(f.firma.path(), Some(Colours::Ch.rules()), "Farben").unwrap();
    let diff = f.w.standard_diff().unwrap();
    let colours = diff.items.iter().find(|i| i.key == "norm.conductor_colours").expect("the colours");
    assert_eq!((colours.overridden, colours.project.clone()), (true, Some(own.clone())));
    assert!(f.w.standard_update(Existing::Follow).ok);
    let now = settings::NORM_CONDUCTOR_COLOURS.resolve(&Cx::of(&f.w.doc));
    assert_eq!((now.origin, now.value.len()), (settings::Origin::Project, 1), "the project's own colours still apply");
    // a lock of the company masks the project's value
    settings::find("norm.conductor_colours").unwrap().lock_company(f.firma.path(), true, "").unwrap();
    let diff = f.w.standard_diff().unwrap();
    let lock = diff.items.iter().find(|i| i.key == "norm.conductor_colours" && i.kind == ChangeKind::Lock).expect("the lock");
    assert!(lock.masked, "{lock:?}");
}

#[test]
fn a_project_can_keep_its_version_and_is_asked_again_for_a_newer_one() {
    let mut f = open("cs-decline");
    assert!(f.w.standard_update(Existing::Keep).ok);
    let dir = f.firma.path().to_path_buf();
    assert!(!f.w.standard_decline().ok, "nothing newer to decline");
    settings::STANDARD_WIRE_WIDTH.set_company(&dir, Some(3.0), "").unwrap();
    assert!(f.w.standard_decline().ok);
    let s = f.w.standard_status();
    assert_eq!((s.followed, s.newer, s.offered, s.declined), (Some(1), true, false, Some(2)));
    assert_eq!(f.w.standard_notice(), "", "no notice for what was declined");
    assert_eq!(width_in(&f.w), 1.5);
    settings::STANDARD_WIRE_WIDTH.set_company(&dir, Some(4.0), "").unwrap();
    assert!(f.w.standard_status().offered);
    // a decision is an undo step like the others
    assert!(f.w.undo());
    assert_eq!(f.w.standard_status().declined, None);
}

#[test]
fn the_version_a_project_follows_is_kept_with_the_project_and_said_when_it_opens() {
    let mut f = open("cs-saved");
    assert!(f.w.standard_update(Existing::Keep).ok);
    f.w.save().unwrap();
    settings::STANDARD_WIRE_WIDTH.set_company(f.firma.path(), Some(3.0), "dicker").unwrap();
    let mut again = Workspace::open(f._p.path());
    assert_eq!(again.standard_status().followed, Some(1));
    assert_eq!(width_in(&again), 1.5);
    assert!(again.take_message().contains("Firmenstandard 2 verfügbar (Projekt folgt 1)"));
}

#[test]
fn the_check_runs_against_the_version_the_project_follows() {
    let mut f = open("cs-check");
    assert!(f.w.standard_update(Existing::Keep).ok);
    assert_eq!(f.w.doc.std_info().version, 1);
    settings::STANDARD_WIRE_WIDTH.set_company(f.firma.path(), Some(3.0), "").unwrap();
    let pinned = f.w.doc.std_load().expect("the standard the project follows");
    assert_eq!((pinned.version, pinned.wire_width), (1, 1.5));
}

#[test]
fn the_company_and_its_files_make_one_file_and_back_the_same_standard() {
    let _here = manager();
    let a = kxtest::Temp::new("cs-export-a");
    let b = kxtest::Temp::new("cs-export-b");
    let created = {
        let _c = CompanyDirHere::enter(a.path());
        let spec = NewCompany {
            dir: a.path().to_path_buf(),
            name: "Muster AG".into(),
            address: "Hauptstrasse 1, 8000 Zürich".into(),
            logo: None,
            manager: "Anna Muster".into(),
            letters: Letters::Iec2020,
            colours: Colours::En60204,
            paper: Paper::A3Landscape,
        };
        admin::set_up_company(&spec).unwrap()
    };
    assert_eq!(created.version, 1);
    let file = kxtest::Temp::new("cs-export-file");
    let target = file.join("Muster.kxstd");
    let manifest = {
        let _c = CompanyDirHere::enter(a.path());
        settings::PLC_SPARE_CHANNELS.set_company(a.path(), Some(2), "Freie Kanäle").unwrap();
        admin::export_to(&target).unwrap()
    };
    assert_eq!((manifest.company.as_str(), manifest.standard_version, manifest.author.as_str(), manifest.format.as_str()), ("Muster AG", 2, "Anna Muster", "kloxy-company-standard"));
    let imported = {
        let _c = CompanyDirHere::enter(b.path());
        admin::import_from(&target).unwrap()
    };
    assert_eq!((imported.version, imported.from.company.as_str()), (1, "Muster AG"));
    let _c = CompanyDirHere::enter(b.path());
    let (sa, sb) = (settings::company::standard_in(a.path()).unwrap(), settings::company::standard_in(b.path()).unwrap());
    // the same values, locks and rules; the log is the folder's own and says where it came from
    assert_eq!((&sa.values, &sa.locks, sa.tag_profile.as_str(), sa.wire_width), (&sb.values, &sb.locks, sb.tag_profile.as_str(), sb.wire_width));
    assert_eq!(sb.log.len(), 1);
    assert_eq!((sb.log[0].note.clone(), sb.log[0].author.as_str()), (format!("importiert aus Muster AG, Version 2 vom {}", kxmodel::form::today()), "Anna Muster"));
    assert!(sb.log[0].changes.iter().any(|c| c.key == "plc.spare_channels" && c.new == Some(json!(2))), "{:?}", sb.log[0].changes);
    // the same files; the profile names the form below its own folder
    let (fa, fb) = (admin::tracked_files(a.path()), admin::tracked_files(b.path()));
    let names = |m: &BTreeMap<String, String>| m.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(&fa), names(&fb));
    for (k, v) in &fa {
        if k != kxsdk::api::files::COMPANY_FILE {
            assert_eq!(fb.get(k), Some(v), "{k}");
        }
    }
    let (pa, pb) = (settings::company::profile_in(a.path()).unwrap(), settings::company::profile_in(b.path()).unwrap());
    assert_eq!(pb.form, pa.form.as_ref().map(|f| b.path().join(f.strip_prefix(a.path()).unwrap())));
    assert_eq!(pa.attributes, pb.attributes);
    // importing again changes no file and is a version of its own
    let again = admin::import_from(&target).unwrap();
    assert_eq!((again.version, again.files), (2, 0));
}

/// A standard file made by hand: the manifest with these files, compressed after it.
fn handmade(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let manifest = admin::Manifest {
        format: "kloxy-company-standard".into(),
        version: 1,
        company: "X".into(),
        standard_version: 1,
        author: "".into(),
        date: "2026-12-15".into(),
        files: entries.iter().map(|(p, b)| admin_entry(p, b)).collect(),
    };
    let head = serde_json::to_vec(&manifest).unwrap();
    let body: Vec<u8> = entries.iter().flat_map(|(_, b)| b.iter().copied()).collect();
    let mut out = b"KXSTD001".to_vec();
    out.extend_from_slice(&(head.len() as u32).to_le_bytes());
    out.extend_from_slice(&head);
    out.extend_from_slice(&miniz_oxide::deflate::compress_to_vec_zlib(&body, 6));
    out
}

fn admin_entry(path: &str, bytes: &[u8]) -> admin::BundleEntry {
    admin::BundleEntry { path: path.into(), size: bytes.len() as u64, hash: admin::fingerprint(bytes) }
}

#[test]
fn a_broken_or_foreign_standard_file_is_refused_before_anything_is_written() {
    let _here = manager();
    let a = kxtest::Temp::new("cs-broken-a");
    let b = kxtest::Temp::new("cs-broken-b");
    let good = {
        let _c = CompanyDirHere::enter(a.path());
        admin::create_company(&NewCompany {
            dir: a.path().to_path_buf(),
            name: "Muster AG".into(),
            address: String::new(),
            logo: None,
            manager: "Anna".into(),
            letters: Letters::Iec2009,
            colours: Colours::Ch,
            paper: Paper::A3Landscape,
        })
        .unwrap();
        admin::export(a.path()).unwrap()
    };
    let _c = CompanyDirHere::enter(b.path());
    let refused = |bytes: &[u8]| admin::import(b.path(), bytes).unwrap_err();
    assert!(refused(b"hello").contains("keine Standarddatei"));
    assert!(refused(&good[..good.len() / 2]).contains("beschädigt"), "cut off");
    let mut flipped = good.clone();
    let last = flipped.len() - 5;
    flipped[last] ^= 0x55;
    assert!(refused(&flipped).contains("beschädigt"), "a byte changed");
    assert!(refused(&handmade(&[("Standard/standard.json", b"{}"), ("../evil.txt", b"x")])).contains("nicht dazugehört"));
    assert!(refused(&handmade(&[("Symbole/lib.ewl", b"x"), ("Standard/standard.json", b"{}")])).contains("nicht dazugehört"));
    assert!(refused(&handmade(&[("kloxy-firma.json", b"{}")])).contains("Standard fehlt"));
    let mut newer = good.clone();
    let text = String::from_utf8_lossy(&newer[12..12 + u32::from_le_bytes(newer[8..12].try_into().unwrap()) as usize]).replace("\"version\": 1,", "\"version\": 9,");
    let mut rebuilt = b"KXSTD001".to_vec();
    rebuilt.extend_from_slice(&(text.len() as u32).to_le_bytes());
    rebuilt.extend_from_slice(text.as_bytes());
    rebuilt.extend_from_slice(&newer.split_off(12 + u32::from_le_bytes(newer[8..12].try_into().unwrap()) as usize));
    assert!(refused(&rebuilt).contains("Format 9"), "{}", refused(&rebuilt));
    assert!(!b.path().join("Formulare").exists() && settings::company::standard_in(b.path()).is_none(), "nothing was written");
    // a person who does not maintain the standard does not import
    let _no = SignedInHere::enter(SignedIn::named("ben", "Ben Keller", &[Role::Draw]));
    let file = kxtest::Temp::new("cs-broken-file");
    std::fs::write(file.join("x.kxstd"), &good).unwrap();
    assert!(admin::import_from(&file.join("x.kxstd")).unwrap_err().contains("ändert nur, wer ihn pflegt"));
}

#[test]
fn the_assistant_makes_a_company_a_new_project_can_use() {
    let _here = manager();
    let base = kxtest::Temp::new("cs-assistant");
    let dir = base.join("Muster AG");
    let spec = NewCompany {
        dir: dir.clone(),
        name: "Muster AG".into(),
        address: "Hauptstrasse 1".into(),
        logo: None,
        manager: "Anna Muster".into(),
        letters: Letters::Iec2009,
        colours: Colours::Ch,
        paper: Paper::A3Landscape,
    };
    let created = admin::set_up_company(&spec).unwrap();
    assert_eq!((created.version, created.forms.len(), created.templates.len(), created.lists.len()), (1, 2, 3, 3));
    let _c = CompanyDirHere::enter(&dir);
    let o = admin::overview().unwrap();
    assert_eq!((o.version, o.name.as_str(), o.log[0].author.as_str(), o.log[0].note.as_str()), (1, "Firmenstandard Muster AG", "Anna Muster", "Firma eingerichtet"));
    assert_eq!(settings::STANDARD_TAG_PROFILE.value(), "81346-2009");
    let colours = settings::NORM_CONDUCTOR_COLOURS.resolve(&Cx::program());
    assert_eq!((colours.origin, colours.value[0].potential.as_str(), colours.value[0].colour.as_str()), (settings::Origin::Company, "L1", "BN"));
    assert_eq!(settings::COMPANY_ATTRIBUTES.value().iter().find(|a| a.label == "Firma").map(|a| a.value.as_str()), Some("Muster AG"));
    let form = settings::SHEETS_FORM.value();
    assert!(form.starts_with(&dir) && form.is_file(), "{}", form.display());
    let lists = kxdocs::lists::entries(&kxdocs::lists::DefDirs::below(Some(&dir), None));
    for id in &created.lists {
        assert!(lists.iter().any(|e| &e.def.id == id && e.origin == kxdocs::lists::Origin::Company), "{id}");
    }
    let pipeline = kxcore::layers::load(&kxcore::layers::Dirs { project: None, company: dir.clone() }).unwrap().company.expect("a pipeline of the company");
    assert_eq!(pipeline.profile, "iec-basis");
    // a new sheet from the company's template takes the company's form
    let p = kxtest::Projekt::mehrzweckhalle("cs-assistant-sheet");
    let mut w = Workspace::open(p.path());
    let before = w.info().pages.len();
    let out = w.page_from_template(300, &dir.join("Vorlagen").join("Stromlaufplan.kxt"), "").unwrap();
    assert!(out.message.contains("angelegt"), "{}", out.message);
    assert_eq!(w.info().pages.len(), before + 1);
    assert_eq!(w.doc.form_for(kxmodel::form::SheetType::Circuit).as_deref(), Some(form.as_path()));
    // the same folder is not set up twice, and the answers are checked
    assert!(admin::set_up_company(&spec).unwrap_err().contains("schon einen Firmenstandard"));
    assert!(admin::set_up_company(&NewCompany { name: " ".into(), dir: base.join("x"), ..spec.clone() }).unwrap_err().contains("Firmenname"));
    assert!(admin::set_up_company(&NewCompany { manager: "".into(), dir: base.join("y"), ..spec }).unwrap_err().contains("Name der Person"));
}

#[test]
fn the_ai_neither_imports_a_standard_nor_sets_up_a_company() {
    let _here = manager();
    let _ai = kxcore::projdata::AiOrigin::enter();
    let dir = kxtest::Temp::new("cs-ai");
    let spec = NewCompany {
        dir: dir.path().to_path_buf(),
        name: "A".into(),
        address: String::new(),
        logo: None,
        manager: "B".into(),
        letters: Letters::Din40719,
        colours: Colours::Ch,
        paper: Paper::A4Portrait,
    };
    assert!(admin::set_up_company(&spec).unwrap_err().contains("KI"));
    assert!(admin::import_from(&dir.join("x.kxstd")).unwrap_err().contains("KI"));
}
