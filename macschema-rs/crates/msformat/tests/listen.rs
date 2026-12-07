//! Eigene Listenblätter und Klemmenplan nach Leiste und Nummer (Plan `docs/symbolbibliothek-plan.md`, S5: B4, B16), am
//! Beispielprojekt Mehrzweckhalle Nord (eigenes Projekt, ohne fremde Vorlage).

mod common;
use common::copy_dir;
use msformat::project::Project;
use msformat::session::listobj::ListFamily;
use msformat::session::listrows::{natural_key, terminal_entries, terminal_of, TerminalOrder};
use msformat::session::Session;
use std::path::{Path, PathBuf};

fn demo(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    let dir = std::env::temp_dir().join(format!("msformat-listen-{tag}-{}", std::process::id())).join("Mehrzweckhalle_Nord.ewf");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src, &dir);
    dir
}

fn rows_of(s: &Session, num: i64) -> Vec<i64> {
    let doc = s.doc(num).unwrap();
    let o = doc.objects.iter().find(|o| o.raw_kind() == "List").expect("Liste auf dem Blatt");
    o.rec.get_all("row").map(|l| l.value_str().trim().parse().unwrap()).collect()
}

#[test]
fn natural_order_counts_numbers_as_numbers() {
    let mut v = vec!["X1:10", "X1:2", "x1:1", "X10:1", "X2:1"];
    v.sort_by_key(|s| natural_key(s));
    assert_eq!(v, ["x1:1", "X1:2", "X1:10", "X2:1", "X10:1"]);
}

#[test]
fn the_terminal_plan_sorts_by_strip_and_number() {
    let dir = demo("sort");
    let p = Project::open(&dir).unwrap();
    let ewf = terminal_entries(&p, TerminalOrder::Ewf);
    let sorted = terminal_entries(&p, TerminalOrder::Strip);
    assert!(ewf.len() > 10, "Beispielprojekt hat Klemmen: {}", ewf.len());
    let mut a = ewf.clone();
    a.sort();
    let mut b = sorted.clone();
    b.sort();
    assert_eq!(a, b, "gleiche Einträge, nur andere Reihenfolge");
    let sec = p.main.section("KLEMMEN").unwrap();
    let keys: Vec<(String, String)> = sorted.iter().map(|i| terminal_of(&p, sec.records().find(|r| msformat::project::rec_index(r) == *i).unwrap()).unwrap()).collect();
    // Folgeklemmen ohne Kennzeichen (L2, L3, N, PE nach -101X1:L1) bleiben bei ihrer Leiste, stehen nicht vorne
    assert!(!keys[0].0.is_empty(), "erste Zeile hat eine Leiste: {:?}", &keys[..5]);
    let x1 = keys.iter().position(|k| k.1 == "L1").unwrap();
    assert_eq!(keys[x1 + 1].1, "L2", "{:?}", &keys[..6]);
    let keys: Vec<(String, String)> = keys.into_iter().filter(|k| !k.0.is_empty()).collect();
    for w in keys.windows(2) {
        let (x, y) = (&w[0], &w[1]);
        assert!((natural_key(&x.0), natural_key(&x.1)) <= (natural_key(&y.0), natural_key(&y.1)), "{x:?} vor {y:?}");
    }
}

#[test]
fn an_own_terminal_list_sheet_shows_the_sorted_terminals_and_survives_saving() {
    let dir = demo("blatt");
    let mut s = Session::open(&dir).unwrap();
    s.terminal_order = TerminalOrder::Strip;
    let form = dir.join("0001.ewd");
    s.add_list_page(900, &form, "Klemmenplan", ListFamily::Terminals, 1).unwrap();
    assert!(s.refresh_lists().unwrap() >= 1);
    let want = terminal_entries(s.project().unwrap(), TerminalOrder::Strip);
    let rows = rows_of(&s, 900);
    assert!(rows.len() > want.len(), "ein Blatt reicht für das Beispiel: {} Zeilen, {} Klemmen", rows.len(), want.len());
    assert_eq!(&rows[..want.len()], &want[..]);
    assert!(rows[want.len()..].iter().all(|r| *r == 0), "übrige Zeilen leer");
    // die Liste zeichnet Kopf und Zellen
    let p = s.project().unwrap();
    let lists = msformat::lists::ProjectLists::new(p, &[]);
    let svg = msformat::svg::to_svg_with(s.doc(900).unwrap(), &(), &lists);
    assert!(svg.contains("Leiste") && svg.contains("Klemme"), "Spaltentitel gezeichnet");
    s.save().unwrap();
    let s2 = Session::open(&dir).unwrap();
    let mut s2 = s2;
    s2.ensure_loaded(900).unwrap();
    assert_eq!(rows_of(&s2, 900), rows, "nach dem Speichern gleich");
    s2.terminal_order = TerminalOrder::Strip;
    assert_eq!(s2.refresh_lists().unwrap(), 0, "nichts zu tun");
}

#[test]
fn the_table_of_contents_holds_fixed_page_numbers() {
    let dir = demo("weiter");
    let mut s = Session::open(&dir).unwrap();
    let form = dir.join("0001.ewd");
    s.add_list_page(900, &form, "Blätter 1", ListFamily::Pages, 1).unwrap();
    s.add_list_page(901, &form, "Blätter 2", ListFamily::Pages, 3).unwrap();
    // Inhaltsverzeichnis wie bei EWF: feste Blattnummern ab `first`, `refresh_lists` lässt sie stehen
    s.refresh_lists().unwrap();
    let a = rows_of(&s, 900);
    let b = rows_of(&s, 901);
    assert_eq!(a[..3], [1, 2, 3]);
    assert_eq!(b[..2], [3, 4]);
}
