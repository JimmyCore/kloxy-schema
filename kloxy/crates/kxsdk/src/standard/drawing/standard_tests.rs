use super::{standard_dir, Standard, FILE, TEXT_KINDS};

#[test]
fn save_versions_and_refuse_stale() {
    let dir = std::env::temp_dir().join(format!("sg-std-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(Standard::load(&dir).is_none());
    let mut a = Standard::default();
    assert_eq!(a.save_new_version(&dir, 0, "Erste Fassung", "2026-11-24").unwrap(), 1);
    let mut b = Standard::load(&dir).unwrap();
    b.grid = 5.0;
    assert_eq!(b.save_new_version(&dir, 1, "Raster 5", "2026-11-24").unwrap(), 2);
    // a hat Version 1 gelesen, inzwischen gibt es 2
    a.grid = 2.5;
    assert!(a.save_new_version(&dir, 1, "", "2026-11-24").is_err());
    let c = Standard::load(&dir).unwrap();
    assert_eq!((c.version, c.grid, c.log.len()), (2, 5.0, 2));
    assert_eq!(c.log[1].note, "Raster 5");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn older_file_gets_all_text_kinds() {
    let dir = std::env::temp_dir().join(format!("sg-std-old-{}", std::process::id()));
    std::fs::create_dir_all(standard_dir(&dir)).unwrap();
    std::fs::write(standard_dir(&dir).join(FILE), r#"{"version":3,"texts":[{"kind":"sKen","size":8}]}"#).unwrap();
    let s = Standard::load(&dir).unwrap();
    assert_eq!(s.version, 3);
    assert_eq!(s.text("sKen").unwrap().size, Some(8.0));
    assert_eq!(s.texts.len(), TEXT_KINDS.len());
    assert!(s.check_grid && s.grid == 10.0, "missing fields get defaults");
    let _ = std::fs::remove_dir_all(&dir);
}
