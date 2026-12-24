//! Speed of the core on large projects: a generated project, timing of the core commands, a replay of recorded input
//! and the budgets they must keep.

mod budget;
mod commands;
mod equipment;
mod project;
mod replay;
mod stats;

#[test]
#[ignore = "tool for humans: release drawing cache and hot lookup comparison"]
fn drawing_cache_replay() {
    use project::{firm, generated, Scale, FULL, SMALL};
    use std::time::Instant;

    let _firm = firm();
    let scale = match std::env::var("KX_DRAW_SIZE").as_deref() {
        Ok("500") => FULL,
        Ok("173") => Scale { name: "s173", sheets: 173 },
        _ => SMALL,
    };
    let g = generated(scale);
    let p = g.working_copy("tempo-draw");
    let page = g.middle_plant().sheet(102);
    for path in [p.kxs(), p.ewf()] {
        let start = Instant::now();
        let mut w = kxcore::Workspace::open(&path);
        assert!(w.doc.is_open(), "{:?}", w.doc.error);
        let opened = start.elapsed();
        let pages = w.doc.page_nums();
        let first = w.doc.page_bytes(page).0;
        let start = Instant::now();
        let mut keep = Vec::new();
        for num in &pages {
            let items = w.doc.page_items(*num);
            keep.push(std::sync::Arc::downgrade(&items));
        }
        let scan = start.elapsed();
        let retained = keep.iter().filter(|p| p.strong_count() > 0).count();
        assert_eq!(w.doc.page_bytes(page).0, first);
        let start = Instant::now();
        for _ in 0..1000 {
            std::hint::black_box(w.doc.page_items(page));
        }
        let hot = start.elapsed();
        println!("drawing {:?} {} sheets, open {opened:?}, scan {scan:?}, retained {retained}, 1000 lookups {hot:?}", path.extension().unwrap(), pages.len());
    }
}

#[test]
#[ignore = "tief: cold and warm page scans on a native book and its linked source"]
fn tief_office_book_reuses_unchanged_models_and_reopens_identically() {
    use project::{firm, generated, FULL};
    use sha2::{Digest, Sha256};
    let _settings = kxcore::settings::SettingsHere::enter();
    let _firm = firm();
    let g = generated(FULL);
    let p = g.working_copy("cold-warm-pages");
    let page = g.middle_plant().sheet(102);
    let scan = |w: &mut kxcore::Workspace| {
        let mut output = Vec::new();
        for (id, n, m) in w.doc.sheet_models() {
            assert_eq!(id, m.id);
            output.push((n, Sha256::digest(w.doc.page_bytes(n).0)));
        }
        assert!(output.len() >= FULL.sheets);
        output
    };
    for path in [p.kxs(), p.ewf()] {
        let mut w = kxcore::Workspace::open(&path);
        let first = scan(&mut w);
        let cold = w.doc.resource_counts();
        assert!(cold.drawing_entries <= cold.drawing_limit && cold.model_entries <= 512);
        assert_eq!(w.doc.sheet_models().len(), first.len());
        assert_eq!(cold.models, w.doc.resource_counts().models);
        let before = w.doc.page_bytes(page).0;
        let warm = w.doc.resource_counts();
        for _ in 0..100 {
            assert_eq!(w.doc.page_bytes(page).0, before);
        }
        assert_eq!(warm.drawings, w.doc.resource_counts().drawings);
        drop(w);
        let mut restarted = kxcore::Workspace::open(&path);
        assert_eq!(first, scan(&mut restarted));
        eprintln!("format={:?} pages={} retained={} models={} drawing builds={}", path.extension(), first.len(), cold.drawing_entries, cold.model_entries, cold.drawings);
    }
}
