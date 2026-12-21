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
