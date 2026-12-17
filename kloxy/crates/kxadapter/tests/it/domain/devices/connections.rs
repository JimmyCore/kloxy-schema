//! The devices of the sample project with their views: strips, a device in parts on two sheets, linking loose views.

use super::super::open_sample;
use kxewf::session::Session;
use kxmodel::{PlacementId, Role, TagId};
use kxsdk::api::devices::{connections, findings, link, link_candidates, DeviceFinding};

#[test]
fn sample_project_strips_and_their_loose_terminals() {
    let (_b, s) = open_sample("devices-sample");
    let devs = s.devices();
    let x2 = devs.by_tag("102X2").expect("strip 102X2 in the sample");
    let names: Vec<String> = connections(&devs, x2.id).into_iter().map(|s| s.name).collect();
    assert_eq!(names, (1..=12).map(|n| n.to_string()).collect::<Vec<_>>(), "all terminals of 102X2 belong to the strip");
    let loose: Vec<i64> = findings(&devs)
        .into_iter()
        .map(|f| match f {
            DeviceFinding::Loose { view } => view.as_i64(),
            other => panic!("unexpected finding on the sample project: {other:?}"),
        })
        .collect();
    // the strip 101X1 of the feed was written without the reference of its further terminals to the first
    assert_eq!(loose, vec![2, 3, 4, 5]);
}

/// Places a symbol of Firma Elektro (built from its description, without writing the library) with a tag and gives its
/// placement on the sheet.
fn place(s: &mut Session, id: &str, page: i64, at: [f64; 2], tag: &str) -> kxmodel::ElementId {
    let def = kxsdk::api::library::electrical::groups().into_iter().flat_map(|g| g.symbols).map(|(_, x)| x).find(|x| x.id == id).unwrap();
    let new = kxsdk::api::ops::place(s, page, &def, at, Some(tag)).unwrap();
    s.model(page).unwrap().device_of(new[0]).unwrap().id
}

/// Names the pins of a placement in order.
fn name_pins(s: &mut Session, page: i64, dev: kxmodel::ElementId, names: &[&str]) {
    let pins: Vec<kxmodel::ElementId> = s.model(page).unwrap().devices.iter().find(|d| d.id == dev).unwrap().texts.iter().filter(|t| t.field == kxmodel::Field::Pin).map(|t| t.id).collect();
    assert_eq!(pins.len(), names.len(), "pins of {dev:?}");
    for (pin, name) in pins.into_iter().zip(names) {
        kxsdk::api::ops::apply(s, page, |sheet| kxmodel::edit::Edit::SetPinName { sheet, pin, name: name.to_string() }).unwrap();
    }
}

fn shown(s: &Session, tag: &str) -> Vec<String> {
    let devs = s.devices();
    let d = devs.by_tag(tag).unwrap_or_else(|| panic!("{tag} in the register"));
    connections(&devs, d.id).into_iter().map(|c| c.name).collect()
}

/// Heat pump -WP1: supply on sheet 102, only its fault contact 11/14 as device terminals on sheet 103. It is one
/// device; renaming it renames every view; the EWF file round-trips.
#[test]
fn a_heat_pump_shown_in_parts_on_two_sheets_is_one_device() {
    let (b, mut s) = open_sample("devices-heat-pump");
    s.ensure_loaded(103).unwrap();
    let supply = place(&mut s, "FEL003", 102, [1500.0, 300.0], "-WP1");
    name_pins(&mut s, 102, supply, &["L", "N", "PE"]);
    let t11 = place(&mut s, "FEX007", 103, [1500.0, 300.0], "-WP1");
    let t14 = place(&mut s, "FEX007", 103, [1500.0, 400.0], "-WP1");
    name_pins(&mut s, 103, t11, &["11"]);
    name_pins(&mut s, 103, t14, &["14"]);
    assert_eq!(shown(&s, "WP1"), vec!["L", "N", "PE", "11", "14"]);
    let wp = s.devices().by_tag("WP1").unwrap().id;
    assert!(findings(&s.devices()).iter().all(|f| !matches!(f, DeviceFinding::ShownTwice { device, .. } if *device == wp)));

    // the tag typed at one terminal renames the device, as F2 and the AI do it
    let tag_text = s.model(103).unwrap().devices.iter().find(|d| d.id == t11).unwrap().text(&kxmodel::Field::Tag).unwrap().id;
    kxsdk::api::ops::set_text(&mut s, 103, tag_text, "-WP2").unwrap();
    assert!(s.devices().by_tag("WP1").is_none(), "no view keeps the old name");
    assert_eq!(shown(&s, "WP2"), vec!["L", "N", "PE", "11", "14"]);
    let tag_on = |s: &Session, page: i64, dev: kxmodel::ElementId| s.model(page).unwrap().devices.iter().find(|d| d.id == dev).unwrap().tag().to_string();
    assert_eq!(tag_on(&s, 103, t11), "-WP2");
    assert_eq!(tag_on(&s, 103, t14), "-WP2");

    s.save().unwrap();
    let again = Session::open(b.path()).unwrap();
    assert_eq!(shown(&again, "WP2"), vec!["L", "N", "PE", "11", "14"]);
}

/// The four loose terminals of strip 101X1 on the sample project are linked to it: the device check is clean, the
/// strip has all its terminals, and the EWF file round-trips.
#[test]
fn linking_repairs_the_loose_terminals_of_the_sample_project() {
    let (b, mut s) = open_sample("devices-link");
    s.ensure_loaded(101).unwrap();
    let devs = s.devices();
    let loose: Vec<PlacementId> = findings(&devs).into_iter().filter_map(|f| if let DeviceFinding::Loose { view } = f { Some(view) } else { None }).collect();
    assert_eq!(loose.len(), 4);
    let strip = devs.by_tag("101X1").expect("strip 101X1").id;
    for v in &loose {
        assert_eq!(link_candidates(&devs, *v).first(), Some(&TagId::Device(strip)), "101X1 first for {v:?}");
        let el = s.model(101).unwrap().devices.iter().find(|d| d.placement == Some(*v)).unwrap().symbol;
        link(&mut s, 101, el, TagId::Device(strip)).unwrap();
    }
    let after = s.devices();
    assert!(findings(&after).is_empty(), "{:?}", findings(&after));
    let names: Vec<String> = connections(&after, strip).into_iter().map(|c| c.name).collect();
    assert_eq!(names.len(), 5, "{names:?}");
    // a main symbol is not linked
    let main = s.model(101).unwrap().devices.iter().find(|d| d.placement.is_some_and(|p| after.placement(p).is_some_and(|x| x.role == Role::Main && x.device == Some(strip)))).unwrap().symbol;
    assert!(link(&mut s, 101, main, TagId::Device(strip)).is_err());
    s.save().unwrap();
    let again = Session::open(b.path()).unwrap();
    assert!(findings(&again.devices()).is_empty());
}
