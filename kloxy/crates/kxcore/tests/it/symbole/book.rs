//! The symbol book: libraries found, the quick choice, the search and the preview of a symbol.

use kxcore::Workspace;

#[test]
fn symbol_book_finds_libraries_and_searches() {
    let proj = kxtest::Projekt::mehrzweckhalle("symbol-book");
    let mut w = Workspace::open(proj.path());
    assert!(!w.doc.book.is_empty(), "no symbol library found");
    let quick = w.doc.book.quick(false);
    assert!(quick.len() >= 5, "everyday symbols: {}", quick.len());
    assert!(quick.iter().any(|h| h.label == "Klemme"));
    let motors = w.doc.book.search("motor", false, 101);
    assert!(!motors.is_empty());
    assert!(motors.iter().take(3).any(|h| h.name.to_lowercase().contains("motor")), "{motors:?}");
    // search without hits and empty search
    assert!(w.doc.book.search("qqqxyz", false, 101).is_empty());
    assert!(w.doc.book.search("   ", false, 101).is_empty());
    // the preview of a symbol has drawing elements
    let id = motors[0].id.clone();
    let bytes = w.doc.symbol_bytes(&id).expect("preview");
    assert!(bytes.len() > 64 && &bytes[..4] == b"MSP1");
}
