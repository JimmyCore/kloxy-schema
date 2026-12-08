//! Performance probe for large projects:
//! `bigproject <sample.ewf> <work dir> [pages]`
//! Builds a project with `pages` extra schema sheets (copies of sheets
//! 11, 12, 13, 15 of the sample, devices registered with new tags), saves it
//! and times the usual whole-project operations on it.
use msformat::session::Session;
use std::path::Path;
use std::time::Instant;

fn copy_dir(a: &Path, b: &Path) {
    std::fs::create_dir_all(b).unwrap();
    for e in std::fs::read_dir(a).unwrap().flatten() {
        let t = b.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

fn time<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let r = f();
    println!("{:>9.1} ms  {what}", t.elapsed().as_secs_f64() * 1000.0);
    r
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let sample = Path::new(&a[1]);
    let work = Path::new(&a[2]);
    let n: i64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(200);
    let dir = work.join(format!("Gross_{n}.ewf"));
    if !dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
        copy_dir(sample, &dir);
        let mut s = Session::open(&dir).unwrap();
        let src = [11, 12, 13, 15];
        let t0 = Instant::now();
        for i in 0..n {
            let num = 100 + i;
            let t = Instant::now();
            s.insert_page_from(num, sample, Some(src[(i % 4) as usize]), &format!("Kopie {i}")).unwrap();
            if i % 50 == 0 || i == n - 1 {
                println!("{:>9.1} ms  insert page {num} (total {:.1} s)", t.elapsed().as_secs_f64() * 1000.0, t0.elapsed().as_secs_f64());
            }
        }
        time("save (built)", || s.save().unwrap());
    }
    println!("--- project {} ---", dir.display());
    let mut s = time("open", || Session::open(&dir).unwrap());
    let pages: Vec<i64> = s.page_list().into_iter().map(|p| p.0).collect();
    println!("           {} pages, {} syms", pages.len(), s.project().unwrap().symbols().count());
    time("load all pages", || {
        for p in &pages {
            s.ensure_loaded(*p).unwrap();
        }
    });
    time("check (consistency)", || s.check().len());
    let pot = time("potentials", || s.potentials().unwrap());
    let _ = pot;
    let f = time("check_connections", || s.check_connections().unwrap());
    println!("           {} connection findings", f.len());
    time("refresh_cross_refs", || s.refresh_cross_refs().unwrap());
    time("refresh_contact_mirror", || s.refresh_contact_mirror().unwrap());
    time("update_fields", || s.update_fields().unwrap());
    time("reassign_breaks", || s.reassign_breaks().unwrap());
    time("refresh_lists", || s.refresh_lists().unwrap());
    time("cabinet_parts", || s.cabinet_parts(&[], &Default::default()).len());
    // a small edit, then save (only dirty pages + main are written)
    let p = pages[pages.len() / 2];
    if let Some(i) = s.doc(p).unwrap().objects.iter().position(|o| o.raw_kind() == "Text") {
        s.set_object_text_slots(p, i, "geändert");
    }
    time("save after one edit", || s.save().unwrap());
    if let Some(i) = s.doc(p).unwrap().objects.iter().position(|o| o.raw_kind() == "Text") {
        s.set_object_text_slots(p, i, "nochmals");
    }
    s.update_previews = false;
    time("save after one edit, no previews", || s.save().unwrap());
    s.update_previews = true;
    {
        let pr = s.project().unwrap();
        let lists = msformat::lists::ProjectLists::new(pr, &[]);
        let docs: Vec<&msformat::doc::Doc> = pages.iter().filter_map(|n| s.doc(*n)).collect();
        let items = time("doc_items of all pages", || docs.iter().map(|d| msformat::draw::doc_items_with(d, &s.logos(), &lists)).collect::<Vec<_>>());
        let pp: Vec<msformat::pdf::PdfPage> = items.into_iter().map(|items| msformat::pdf::PdfPage { width: 1190.0, height: 842.0, items }).collect();
        let b = time("to_pdf of all pages", || msformat::pdf::to_pdf(&pp));
        println!("           {} KB", b.len() / 1024);
    }
    let d = s.doc(p).unwrap().clone();
    time("svg of one page", || msformat::svg::to_svg(&d, &()).len());
    time("page graph of one page", || msformat::session::nets::page_graph(&d).nets.len());
    time("conductors of one page", || msformat::session::nets::conductors(&msformat::session::nets::page_graph(&d)).0.len());
    time("model of one page (with conductors)", || msformat::model::sheet(&d).conductors.len());
    // das grösste Blatt
    let big = pages.iter().filter_map(|n| s.doc(*n)).max_by_key(|d| d.objects.len()).unwrap().clone();
    println!("           largest page: {} objects", big.objects.len());
    time("model of the largest page (with conductors)", || msformat::model::sheet(&big).conductors.len());
    time("conductors of the largest page", || msformat::session::nets::conductors(&msformat::session::nets::page_graph(&big)).0.len());
}
