//! A setting that touches sheets that exist says what it would touch before it is set, and is applied as one undo step or
//! kept off the existing sheets. The tag rule and the letter profile are the two kinds.

use kxcore::settings::{self, Existing, Preview, Scope, SettingsHere, Touch};
use kxcore::{projdata::CompanyDirHere, Workspace};
use serde_json::json;
use std::collections::BTreeMap;

fn open(tag: &str) -> (Workspace, CompanyDirHere, kxtest::Projekt, SettingsHere) {
    let here = SettingsHere::enter();
    let sample = kxtest::Projekt::mehrzweckhalle(tag);
    let company = CompanyDirHere::enter(sample.firma());
    (Workspace::open(sample.path()), company, sample, here)
}

/// Every device and cable tag by number.
fn tags(w: &Workspace) -> BTreeMap<String, String> {
    w.doc
        .devices()
        .tagged()
        .map(|t| {
            (
                match t.id() {
                    kxmodel::TagId::Device(d) => format!("device-{}", d.as_i64()),
                    kxmodel::TagId::Cable(c) => format!("cable-{}", c.as_i64()),
                },
                t.tag().to_string(),
            )
        })
        .collect()
}

#[test]
fn delivery_tag_preview_matches_applied_and_reopened_drawing() {
    let (mut w, _company, _sample, _here) = open("delivery-letters");
    // Protect the hand-selected article independently of the letter rule.
    let device = w.doc.model(102).unwrap().devices.iter().find(|d| d.tag() == "-102Q4").unwrap().id;
    super::apply_edit(&mut w, 102, |sheet| kxmodel::edit::Edit::SetArticle { sheet, device, article: "MANUAL-Q4".into() });
    let article = |w: &Workspace| w.doc.model(102).unwrap().devices.iter().find(|d| d.id == device).unwrap().article.clone();
    let before = tags(&w);
    let preview = w.profile_preview("iec09").unwrap();
    assert_eq!(tags(&w), before);
    assert!(!preview.targets.is_empty());
    let result = w.profile_apply(preview.clone(), false, false);
    assert!(result.ok, "{}", result.message);
    let after = tags(&w);
    assert_ne!(after, before);
    assert_eq!(preview.targets.len(), before.iter().filter(|(id, old)| after.get(*id) != Some(*old)).count());
    for t in &preview.targets {
        assert_eq!(t.from, format!("-{}", before[&t.object]));
        assert_eq!(t.to, format!("-{}", after[&t.object]));
    }
    assert!(w.undo());
    assert_eq!(tags(&w), before);
    assert!(w.redo());
    w.save().unwrap();
    let reopened = Workspace::open(w.doc.path.as_ref().unwrap());
    assert_eq!(tags(&reopened), after);
    assert_eq!(article(&reopened), "MANUAL-Q4");
}

const PATTERN: &str = "{bk}{blatt}.{pfad}";

#[test]
fn the_registry_marks_what_touches_sheets_in_one_place() {
    for d in settings::definitions(None) {
        let m = d.meta();
        assert_eq!(m.touches.is_some(), m.effect == settings::Effect::ExistingSheets, "{}: the effect and the kind it touches go together", m.key);
        if m.touches.is_some() {
            assert!(d.has_scope(Scope::Project), "{}: only a project holds sheets", m.key);
        }
        if m.preview.is_some() {
            assert!(matches!(d.kind(), settings::Kind::Number { .. } | settings::Kind::Choice { .. }), "{}: a sample needs a plain value", m.key);
        }
    }
    let kind = |key: &str| settings::find(key).and_then(|d| d.meta().touches);
    assert_eq!(kind("tags.pattern"), Some(Touch::Tags));
    assert_eq!(kind("standard.tag_profile"), Some(Touch::Letters));
    assert_eq!(kind("sheet.grid"), None, "the grid of the screen touches no sheet");
    let preview = |key: &str| settings::find(key).and_then(|d| d.meta().preview);
    assert_eq!((preview("sheet.grid"), preview("standard.wire_width"), preview("standard.pin_grid")), (Some(Preview::Grid), Some(Preview::Wire), Some(Preview::Pins)));
}

#[test]
fn a_new_tag_pattern_shows_what_it_touches_and_changes_nothing() {
    let (mut w, _company, _p, _here) = open("effect-look");
    assert!(w.doc.tag_rule_on());
    let start = tags(&w);
    let flags = w.flags();
    let effect = w.setting_effect("tags.pattern", Some(json!(PATTERN))).unwrap().expect("the pattern touches tags");
    assert_eq!(effect.touches, Touch::Tags);
    assert!(effect.count > 5 && effect.count == effect.items.len(), "{}", effect.count);
    assert!(effect.items.iter().any(|t| t.to == "-M102.4"), "{:?}", effect.items.iter().map(|t| &t.to).collect::<Vec<_>>());
    assert!(effect.items.iter().all(|t| t.page > 0 && !t.objs.is_empty() && t.from != t.to), "every thing touched is on a sheet and can be selected");
    assert!(effect.sheets.len() > 1 && effect.sheets.windows(2).all(|p| p[0] < p[1]) && effect.items.iter().all(|t| effect.sheets.contains(&t.page)));
    // the look left no trace: no tag, no step, not unsaved, and the pattern is the old one
    assert_eq!(tags(&w), start);
    assert_eq!(w.doc.tag_pattern(), kxmodel::pathtags::DEFAULT_PATTERN);
    let now = w.flags();
    assert_eq!((now.can_undo, now.can_redo, now.dirty), (flags.can_undo, flags.can_redo, flags.dirty));
    // the same value again touches nothing
    let same = w.setting_effect("tags.pattern", Some(json!(kxmodel::pathtags::DEFAULT_PATTERN))).unwrap().unwrap();
    assert_eq!((same.count, same.items.len()), (0, 0));
    // a value the core refuses is a reason, and a setting without a kind touches nothing
    assert!(w.setting_effect("tags.pattern", Some(json!("{blatt}{gibtsnicht}"))).is_err());
    assert!(w.setting_effect("tags.nichts", None).is_err());
    assert_eq!(w.setting_effect("project.norm", Some(json!("IEC"))).unwrap(), None);
}

#[test]
fn a_new_tag_pattern_applies_to_the_sheets_in_one_undo_step() {
    let (mut w, _company, _p, _here) = open("effect-follow");
    let start = tags(&w);
    let effect = w.setting_effect("tags.pattern", Some(json!(PATTERN))).unwrap().unwrap();
    let out = w.setting_apply("tags.pattern", Some(json!(PATTERN)), Existing::Follow);
    assert!(out.ok, "{}", out.message);
    assert!(!out.changed.is_empty(), "the sheets are told to draw again");
    let after = tags(&w);
    let renamed = after.iter().filter(|(k, v)| start.get(*k) != Some(*v)).count();
    assert_eq!(renamed, effect.count, "the look counted what the change did");
    assert_eq!(w.doc.tag_pattern(), PATTERN);
    // one step takes every tag and the pattern back
    assert!(w.undo());
    assert_eq!(tags(&w), start);
    assert_eq!(w.doc.tag_pattern(), kxmodel::pathtags::DEFAULT_PATTERN);
    assert!(!w.flags().can_undo, "it was one step");
    assert!(w.redo());
    assert_eq!(tags(&w), after);
}

#[test]
fn for_new_work_only_leaves_every_existing_tag_and_still_sets_the_pattern() {
    let (mut w, _company, _p, _here) = open("effect-keep");
    let start = tags(&w);
    let out = w.setting_apply("tags.pattern", Some(json!(PATTERN)), Existing::Keep);
    assert!(out.ok, "{}", out.message);
    assert_eq!(tags(&w), start, "no existing tag changed");
    assert_eq!(w.doc.tag_pattern(), PATTERN, "the value is set for what is made from now on");
    // later edits do not catch up with the pattern
    assert!(w.setting_set("tags.reorder", Scope::Project, Some(json!(true)), "").ok);
    assert_eq!(tags(&w), start);
    assert!(w.undo() && w.undo());
    assert_eq!(w.doc.tag_pattern(), kxmodel::pathtags::DEFAULT_PATTERN);
    assert!(!w.flags().can_undo, "the value was one step");
}

#[test]
fn the_letter_profile_is_the_second_kind_and_works_the_same_way() {
    let (mut w, _company, _p, _here) = open("effect-letters");
    let profile = "81346-2009";
    let start = tags(&w);
    let effect = w.setting_effect("standard.tag_profile", Some(json!(profile))).unwrap().expect("the profile touches tags");
    assert_eq!(effect.touches, Touch::Letters);
    assert!(effect.count > 0, "the sample has letters the profile writes differently");
    assert_eq!(tags(&w), start, "the look changed nothing");
    assert!(!w.flags().can_undo);
    // for new work only: the profile is stored, the tags stay
    let out = w.setting_apply("standard.tag_profile", Some(json!(profile)), Existing::Keep);
    assert!(out.ok, "{}", out.message);
    assert_eq!((tags(&w), w.doc.tag_profile().as_str()), (start.clone(), profile));
    assert!(w.undo());
    assert_ne!(w.doc.tag_profile(), profile);
    // following: the tags are renamed as the look said, in one step
    let out = w.setting_apply("standard.tag_profile", Some(json!(profile)), Existing::Follow);
    assert!(out.ok, "{}", out.message);
    let after = tags(&w);
    assert_eq!(after.iter().filter(|(k, v)| start.get(*k) != Some(*v)).count(), effect.count);
    assert!(w.undo());
    assert_eq!(tags(&w), start);
    assert!(!w.flags().can_undo);
}
