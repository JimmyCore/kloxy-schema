//! Local read copy for work without the network drive.

use crate::common::{filled, who};
use kxcatalog::{Catalog, SaveError, SearchOptions};

#[test]
fn open_cached_keeps_a_copy_and_serves_it_read_only_when_the_folder_is_gone() {
    let (t, mut c) = filled("cache1");
    let d = t.path();
    let ty = kxcatalog::DeviceType { meta: kxcatalog::Meta::new("geraet.relais"), typ: "RL-24".into(), ..Default::default() };
    c.save_device_type(ty, None, &who(), "neu").unwrap();
    let cache = kxtest::Temp::new("cache1-local");
    let live = Catalog::open_cached(d, cache.path());
    assert!(live.offline_since().is_none());
    assert_eq!(live.products.len(), 3);
    assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 1, "one copy file");

    // drive disconnected
    std::fs::remove_dir_all(d).unwrap();
    let mut off = Catalog::open_cached(d, cache.path());
    assert!(off.offline_since().is_some());
    assert_eq!(off.products.len(), 3);
    assert_eq!(off.types.len(), 18);
    assert_eq!(off.device_type_for("", "RL-24").map(|t| t.meta.id.as_str()), Some("geraet.relais"), "device types offline too");
    assert!(!off.search("grundfos", &SearchOptions::default()).is_empty(), "search works offline");
    // read-only: refused, nothing written
    let ty = off.types[0].clone();
    let v = ty.meta.version;
    match off.save_type(ty, Some(v), &who(), "x") {
        Err(SaveError::Io(m)) => assert!(m.contains("nicht erreichbar"), "{m}"),
        other => panic!("{other:?}"),
    }
    assert!(!d.exists(), "offline save must not create the folder");

    // drive is back: reload goes live again
    std::fs::create_dir_all(d).unwrap();
    Catalog::init_with_seed(d, &who()).unwrap();
    off.reload();
    assert!(off.offline_since().is_none());
    assert_eq!(off.products.len(), 0);
}

#[test]
fn an_empty_mounted_folder_does_not_wipe_the_copy_and_a_fresh_start_stays_empty() {
    let (t, _c) = filled("cache2");
    let d = t.path();
    let cache = kxtest::Temp::new("cache2-local");
    let _ = Catalog::open_cached(d, cache.path());
    // wrong / empty mount
    let empty = kxtest::Temp::new("cache2-empty");
    // same path hash needed: emulate by emptying the real folder
    std::fs::remove_dir_all(d).unwrap();
    std::fs::create_dir_all(d).unwrap();
    let c = Catalog::open_cached(d, cache.path());
    assert!(c.types.is_empty() && c.offline_since().is_none());
    std::fs::remove_dir_all(d).unwrap();
    let off = Catalog::open_cached(d, cache.path());
    assert_eq!(off.types.len(), 18, "the earlier copy survived the empty mount");
    // never seen folder, no copy: simply empty
    let fresh = Catalog::open_cached(&empty.join("nie-da"), cache.path());
    assert!(fresh.types.is_empty() && fresh.offline_since().is_none());
}

#[test]
fn the_copy_is_not_rewritten_when_nothing_changed() {
    let (t, _c) = filled("cache3");
    let d = t.path();
    let cache = kxtest::Temp::new("cache3-local");
    let _ = Catalog::open_cached(d, cache.path());
    let f = std::fs::read_dir(cache.path()).unwrap().next().unwrap().unwrap().path();
    let first = std::fs::read_to_string(&f).unwrap();
    // A rewrite in the same second could produce identical bytes.
    let file = std::fs::File::options().write(true).open(&f).unwrap();
    file.set_modified(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000)).unwrap();
    let modified = file.metadata().unwrap().modified().unwrap();
    drop(file);
    let _ = Catalog::open_cached(d, cache.path());
    assert_eq!(modified, f.metadata().unwrap().modified().unwrap());
    assert_eq!(first, std::fs::read_to_string(&f).unwrap(), "saved_at must stay");
}
