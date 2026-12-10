//! The picture of a page: draw list and its encoding.

use kxewf::session::Session;
use kxrender::picture::{encode_page, page_items, page_picture};
use std::sync::Arc;

fn open(tag: &str) -> (kxtest::Projekt, Session, i64) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    let page = s.page_nums()[0];
    s.ensure_loaded(page).unwrap();
    (p, s, page)
}

fn count(bytes: &[u8]) -> u32 {
    // magic (4) and 11 f32 of the header, then the number of entries
    u32::from_le_bytes(bytes[48..52].try_into().unwrap())
}

#[test]
fn the_encoding_starts_with_the_header_and_counts_the_entries() {
    let (_p, s, page) = open("render-encode");
    let items = page_items(&s, page, || Arc::new(Vec::new()));
    assert!(!items.is_empty(), "the first page draws something");
    let h = s.doc(page).unwrap().header();
    let bytes = encode_page(&h, &items);
    assert_eq!(&bytes[..4], b"MSP1");
    assert_eq!(count(&bytes) as usize, items.len());
    assert_eq!(f32::from_le_bytes(bytes[12..16].try_into().unwrap()), h.paper[2] as f32);
}

#[test]
fn hints_are_added_to_the_picture_only() {
    let (_p, s, page) = open("render-hints");
    let items = page_items(&s, page, || Arc::new(Vec::new()));
    let hint = items[0].clone();
    let header = s.doc(page).unwrap().header();
    let plain = page_picture(&header, &items, vec![]);
    let with = page_picture(&header, &items, vec![hint]);
    assert_eq!(count(&plain) as usize, items.len());
    assert_eq!(count(&with) as usize, items.len() + 1);
}

#[test]
fn articles_are_read_only_for_list_pages() {
    let (_p, s, page) = open("render-articles");
    let lists = s.model(page).is_some_and(|m| !m.tables.is_empty());
    let mut asked = false;
    page_items(&s, page, || {
        asked = true;
        Arc::new(Vec::new())
    });
    assert_eq!(asked, lists && s.project().is_some());
}
