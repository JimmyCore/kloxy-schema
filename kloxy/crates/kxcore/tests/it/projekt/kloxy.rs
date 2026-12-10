//! Converting the open project into the kloxy format, and opening the result.

use kxcore::{exec, Workspace};

#[test]
fn the_project_is_converted_next_to_itself_and_never_over_an_existing_one() {
    let p = kxtest::Projekt::mehrzweckhalle("tokloxy");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let r = exec(&mut w, "file.tokloxy");
    assert!(r.ok, "{}", r.message);
    let dir = p.path().with_extension("kxs");
    assert!(r.message.contains("In kloxy umgewandelt"), "{}", r.message);
    let back = kxkxp::Folder::open(&dir).expect("a kloxy schematic");
    assert_eq!(back.data.project.sheets.len(), w.doc.session.as_ref().unwrap().page_nums().len());
    let again = exec(&mut w, "file.tokloxy");
    assert!(!again.ok && again.message.contains("gibt es schon"), "{}", again.message);
}

/// What the page list shows of a page: number, title, paper, kind, columns.
type PageRow = (i64, String, [f64; 4], &'static str, Option<[f64; 3]>);

fn pages(w: &Workspace) -> Vec<PageRow> {
    w.info().pages.into_iter().map(|p| (p.num, p.title, p.paper, p.kind, p.columns)).collect()
}

#[test]
fn a_converted_project_opens_with_the_pages_drawings_and_model_of_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-open");
    let mut ewf = Workspace::open(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(k.doc.is_open() && k.doc.session.is_none() && k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    assert_eq!(pages(&k), pages(&ewf));
    for num in ewf.doc.page_nums() {
        let (a, b) = (ewf.doc.model(num).expect("model"), k.doc.model(num).expect("model"));
        assert_eq!((&a.order, &a.what), (&b.order, &b.what), "the elements of sheet {num}");
        // the company logo is not kept with a kloxy project
        let logos: Vec<_> = a.form_items.iter().filter(|f| f.kind == kxmodel::FormKind::Logo).map(|f| f.id).collect();
        let drawn = |items: &[kxmodel::draw::Item]| items.iter().filter(|i| !i.obj.is_some_and(|o| logos.contains(&o))).map(|i| i.obj).collect::<Vec<_>>();
        let (da, db) = (ewf.doc.page_items(num), k.doc.page_items(num));
        assert_eq!(drawn(&da), drawn(&db), "the draw list of sheet {num}");
        let (pa, pb) = (ewf.doc.page_bytes(num).0, k.doc.page_bytes(num).0);
        assert_eq!(pa[..4 + 8 * 11], pb[..4 + 8 * 11], "the head of the picture of sheet {num}");
        let device = b.devices.first().map(|d| d.symbol);
        assert_eq!(device.map(|d| k.doc.selectable(num)(d)), device.map(|d| ewf.doc.selectable(num)(d)));
    }
    // what still needs the EWF session says so; view commands work
    k.select_ids(102, [k.doc.model(102).unwrap().devices[0].symbol]);
    let r = exec(&mut k, "mod.delete");
    assert!(!r.ok && r.message == kxcore::commands::EWF_ONLY, "{}", r.message);
    assert!(exec(&mut k, "view.grid").ok);
}
