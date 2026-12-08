//! Etappe E2.5, Regel M3: Gerät und Darstellung getrennt. Das Geräteverzeichnis des Projekts (`Session::devices`) und
//! die Modelle der Blätter erzählen dieselbe Geschichte: Jede Darstellung auf einem Blatt steht im Verzeichnis, auf
//! diesem Blatt; jedes Gerät hat so viele Darstellungen mit Kennzeichen, wie EWF zählt (`used`).

mod common;
use common::*;
use kxmodel::{Class, Role};
use msformat::session::Session;
use std::collections::BTreeSet;
use std::path::Path;

fn demo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf")
}

/// Verzeichnis und Blätter stimmen überein; liefert (Geräte, Darstellungen).
fn agree(dir: &Path, name: &str) -> (usize, usize) {
    let mut s = Session::open(dir).unwrap();
    let d = s.devices();
    // EWF zählt je Kennzeichen die Symbole, die es tragen
    for k in s.project().unwrap().kens() {
        let id = msformat::devices::device_id(msformat::project::rec_index(k));
        let used: usize = k.get_str("used").and_then(|u| u.trim().parse().ok()).unwrap_or(0);
        let dev = d.device(id).unwrap_or_else(|| panic!("{name}: Kennzeichen {id:?} fehlt"));
        if dev.placements.is_empty() {
            // verwaistes Kennzeichen, das EWF stehen liess (Schema_A3: sechsmal F2 mit `used 1`, ohne Symbol)
            continue;
        }
        assert_eq!(dev.placements.len(), used, "{name}: {} hat {} Darstellungen, EWF zählt {used}", dev.tag, dev.placements.len());
    }
    let nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    for n in nums {
        s.ensure_loaded(n).unwrap();
        let m = s.model(n).unwrap();
        let on_sheet: BTreeSet<_> = m.devices.iter().chain(&m.locked_devices).filter_map(|g| g.placement).collect();
        for g in m.devices.iter().chain(&m.locked_devices) {
            let Some(pid) = g.placement else { continue };
            let info = d.placement(pid).unwrap_or_else(|| panic!("{name} Blatt {n}: Darstellung {pid:?} fehlt im Verzeichnis"));
            assert_eq!(info.page, n, "{name}: {pid:?} steht auf Blatt {n}, das Verzeichnis sagt {}", info.page);
            assert_eq!((info.class, info.role), (g.class, g.role), "{name} Blatt {n}: {pid:?}");
            if !g.tag().is_empty() && g.role == Role::Main {
                let dev = d.device_of(pid).unwrap_or_else(|| panic!("{name} Blatt {n}: {} ohne Gerät", g.tag()));
                assert!(g.tag().ends_with(&dev.tag), "{name} Blatt {n}: Blatt zeigt {}, Gerät heisst {}", g.tag(), dev.tag);
            }
        }
        // was nicht als Symbolgruppe steht (Schrankteile `MCom` in einer Schaltschrank-Ansicht), trägt seine Kennung an
        // einem Objekt des Blatts
        let carried: BTreeSet<_> = s.doc(n).unwrap().objects.iter().filter_map(|o| o.raw_int("sym")).filter(|x| *x > 0).map(msformat::devices::placement_id).collect();
        let listed: BTreeSet<_> = d.on_page(n).map(|p| p.id).collect();
        let missing: Vec<_> = listed.iter().filter(|p| !on_sheet.contains(p) && !carried.contains(p)).collect();
        assert!(missing.is_empty(), "{name} Blatt {n}: im Verzeichnis, aber nicht auf dem Blatt: {missing:?}");
    }
    (d.devices().len(), d.placements().len())
}

#[test]
fn the_project_and_its_sheets_know_the_same_devices() {
    let (devs, places) = agree(&demo(), "Mehrzweckhalle Nord");
    eprintln!("Mehrzweckhalle Nord: {devs} Geräte, {places} Darstellungen");
    assert!(devs >= 18 && places >= 72, "{devs} {places}");
    if let Some((_base, dir)) = setup("devices") {
        let (devs, places) = agree(&dir, "Schema_A3");
        eprintln!("Schema_A3: {devs} Geräte, {places} Darstellungen");
        assert!(devs > 20, "{devs}");
    }
}

#[test]
fn a_sensor_is_one_device_in_the_principle_diagram_and_the_schematic() {
    let s = Session::open(&demo()).unwrap();
    let d = s.devices();
    let r = d.by_tag("-104R2").expect("Fühler 104R2");
    assert_eq!(r.class, Class::Field(kxmodel::FieldKind::Sensor));
    // wie es auf den Blättern steht: im eigenen Blatt ohne Anlage und Ort, Kennbuchstabe und Art der Hauptdarstellung
    assert_eq!(s.device_tag(r.id, 104), "-104R2");
    let main = d.placements_of(r.id).find(|p| p.role == Role::Main).expect("Hauptdarstellung");
    assert_eq!((main.letter.as_str(), s.kind_label(main.id).as_str()), ("R", "MGer_R"));
    assert_eq!(s.device_tag(kxmodel::DeviceId::from_i64(-1), 104), "");
    let pages: BTreeSet<i64> = d.placements_of(r.id).map(|p| p.page).collect();
    assert_eq!(pages, BTreeSet::from([100, 104]), "Prinzipschema und Stromlaufplan");
    // das Prinzipsymbol verweist auf die Darstellung im Stromlaufplan, beide zeigen dasselbe Gerät
    let box_ = d.placements_of(r.id).find(|p| p.page == 100).unwrap();
    assert_eq!(box_.text(2), "Aussenlufttemperatur");
    let master = box_.master.expect("Verweis ins Stromlaufschema");
    assert_eq!((d.placement(master).map(|p| p.page), d.device_of(master).map(|x| x.id)), (Some(104), Some(r.id)));
    assert!(d.parts_of(master).any(|p| p.id == box_.id));
    // die Klemmen einer Leiste: nur die erste trägt das Kennzeichen, die anderen gehören über sie zum Gerät
    let x1 = d.by_tag("101X1").unwrap();
    let first = x1.placements[0];
    let strip: Vec<_> = d.on_page(101).filter(|p| p.class == Class::Terminal).collect();
    assert_eq!(strip.len(), 5);
    assert_eq!(strip.iter().filter(|p| p.device == Some(x1.id)).count(), 1);
    assert_eq!(d.placement(first).map(|p| p.pins.clone()), Some(vec!["L1".to_string()]));
    // Seitenverweise kennen ihr Gegenstück
    let arrow = d.on_page(103).find(|p| p.class == Class::Break && p.partner.is_some()).expect("Verweis mit Gegenstück");
    assert_eq!(d.placement(arrow.partner.unwrap()).map(|p| p.page), Some(103));
}

#[test]
fn the_directory_follows_changes_of_the_project_file() {
    let s = Session::open(&demo()).unwrap();
    let mut s = s;
    let before = s.devices();
    assert!(std::sync::Arc::ptr_eq(&before, &s.devices()), "unverändert: aus dem Zwischenspeicher");
    let p = s.project_mut().unwrap();
    let k = std::sync::Arc::make_mut(&mut p.main).section_mut("KENNZEICHEN").unwrap().records_mut().find(|r| r.get_str("txt").is_some_and(|t| t.trim() == "101Q1")).unwrap();
    k.set("txt", "101Q9");
    let after = s.devices();
    assert!(after.by_tag("101Q9").is_some() && after.by_tag("101Q1").is_none());
}
