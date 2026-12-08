//! Der Projekt-Index (Tempo-Plan P1, `docs/tempo-plan.md`) gibt dieselben Antworten wie die Suche über alle Blätter, die
//! er ersetzt: das Blatt eines Symbols und die Texte seines Geräts. Die Suche ist hier in einem Durchgang nachgebildet
//! (erstes Blatt in Projektreihenfolge, erstes Objekt auf dem Blatt).

use kxmodel::{Field, What};
use msformat::devices::placement_id;
use msformat::model::field_from_kind;
use msformat::session::Session;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn projects() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut v = vec![root.join("../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf")];
    if let Ok(rd) = std::fs::read_dir(root.join("testdata")) {
        v.extend(rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ewf")));
    }
    v.into_iter().filter(|p| p.exists()).collect()
}

/// Was die alte Suche fand: Blatt je Verweis, (Blatt, Objekt) je Verweis und Textart.
type Search = (HashMap<i64, i64>, HashMap<(i64, String), (i64, usize)>);

fn old_search(s: &Session) -> Search {
    let (mut page, mut text) = (HashMap::new(), HashMap::new());
    for (num, _) in s.page_list() {
        let Some(doc) = s.doc(num) else { continue };
        for (i, o) in doc.objects.iter().enumerate() {
            let Some(sym) = o.raw_int("sym").filter(|x| *x > 0) else { continue };
            let kind = o.raw_kind();
            if kind == "Symb" {
                page.entry(sym).or_insert(num);
            } else if kind.starts_with('s') && field_from_kind(&kind).is_some() {
                text.entry((sym, kind)).or_insert((num, i));
            }
        }
    }
    (page, text)
}

#[test]
fn the_index_answers_like_the_search_over_all_sheets() {
    let list = projects();
    assert!(!list.is_empty(), "Beispielprojekt fehlt");
    for p in list {
        let mut s = Session::open(&p).unwrap();
        for (n, _) in s.page_list() {
            s.ensure_loaded(n).unwrap();
        }
        let ix = s.index();
        let (pages, texts) = old_search(&s);
        for (sym, page) in &pages {
            assert_eq!(ix.page_of(placement_id(*sym)), Some(*page), "{}: Blatt von Sym {sym}", p.display());
        }
        let mut stray = 0;
        for ((sym, kind), (page, obj)) in &texts {
            let field: Field = field_from_kind(kind).unwrap();
            let old = s.doc(*page).unwrap().objects[*obj].text().unwrap_or_default();
            let new = ix.text(placement_id(*sym), &field).unwrap_or_default();
            if old == new {
                continue;
            }
            // anders nur, wo die Suche einen losen Text fand, der zu keinem Gerät gehört: der Index nennt die Texte
            // des Geräts selbst
            let m = s.model(*page).unwrap();
            let what = m.what(m.at_pos(*obj).unwrap()).clone();
            assert!(!matches!(what, What::Device { .. }), "{}: {kind} von Sym {sym}: Suche {old:?}, Index {new:?}", p.display());
            stray += 1;
        }
        assert!(stray * 100 <= texts.len().max(1), "{}: {stray} lose Texte von {}", p.display(), texts.len());
    }
}
