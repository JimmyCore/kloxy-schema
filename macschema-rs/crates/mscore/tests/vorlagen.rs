//! Firmenvorlagen bauen (Einspeisung, SPS-Station, Feldabgang): von Hand gestartet, nicht im normalen Testlauf.
//! `VORLAGEN_FIRMA=<Firmenordner> cargo test -p mscore --test vorlagen -- --ignored --nocapture`

use mscore::Workspace;
use std::path::{Path, PathBuf};

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn firm() -> PathBuf {
    PathBuf::from(std::env::var("VORLAGEN_FIRMA").expect("VORLAGEN_FIRMA setzen"))
}

#[test]
#[ignore]
fn pins_dump() {
    mscore::projdata::set_company_dir(Some(firm()));
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dir = std::env::temp_dir().join(format!("mscore-vorlagen-pins-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src, &dir.join("S.ewf"));
    let mut w = Workspace::open(&dir.join("S.ewf"));
    mscore::plc::ensure_symbols_now(&mut w);
    for id in [
        "ET1008", "ET1009", "ET1010", "ET1017", "ETQ002", "ETF005", "ETF008", "ETF007", "ETT017", "ETX001", "ETX002", "ETX003", "ETX004", "ETQ007", "ETK001", "ET1007", "ET1001", "ETM005", "ETS007",
        "SPK001", "SPK005", "SPK003",
    ] {
        match w.book.find(id) {
            Some(e) => {
                let f = w.book.symbol(&e.path).unwrap();
                println!("{id} {:?} [{}] frame {:?} pins {:?}", f.name(), f.kind(), f.frame(), f.pins());
            }
            None => println!("{id} fehlt"),
        }
    }
    let lib = mscore::projdata::company_dir();
    for t in ["PCD2.M5560", "PCD2.E110", "PCD2.A400", "PCD2.A200", "PCD2.W340", "PCD2.W610", "PCD2.W605"] {
        match msproject::plcsymbols::overview_id(&lib, t).and_then(|id| w.book.find(&id).map(|e| (id, e.path.clone()))) {
            Some((id, p)) => {
                let f = w.book.symbol(&p).unwrap();
                println!("SPS {t} {id} frame {:?} pins {:?}", f.frame(), f.pins());
            }
            None => println!("SPS {t} fehlt"),
        }
    }
    for m in mscore::plc::catalog_search("", Some("saia.pcd2"), Some("ea"), Some("AO"), None, false) {
        println!("AO {} {}", m.typ, m.summary);
    }
    println!("Formulare {:?}", w.forms().iter().map(|f| f.path.clone()).collect::<Vec<_>>());
    for id in ["ETK001", "ETK002", "ETK003", "ETK005"] {
        let e = w.book.find(id).unwrap();
        let f = w.book.symbol(&e.path.clone()).unwrap();
        println!("SLOTS {id} {:?}", msformat::session::xref::library_slots(&f));
    }
    // Verweis-Symbole der Schienen und die Blattgeometrie
    let s = w.session.as_mut().unwrap();
    println!("rail geometry {:?}", msproject::kits::rail_geometry(s, 12));
    let d = s.doc(12).unwrap();
    let h = d.header();
    println!("paper {:?} frame {:?} paths {:?}", h.paper, h.frame, h.paths);
}
