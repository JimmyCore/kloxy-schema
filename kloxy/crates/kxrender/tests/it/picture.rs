//! The picture of a page: draw list and its encoding.

use kxmodel::draw::{Color, Fill, Item, Prim, Stroke};
use kxmodel::{ElementId, PageHeader};
use kxrender::picture::{encode_page, page_picture};

fn header() -> PageHeader {
    PageHeader { paper: [0.0, 0.0, 420.0, 297.0], frame: [10.0, 10.0, 400.0, 277.0], grid: 10.0, ..Default::default() }
}

/// A closed rectangle of the object `obj` (`None`: the form).
fn rect(obj: Option<u32>, x: f64) -> Item {
    Item {
        obj: obj.map(ElementId::from_u32),
        prim: Prim::Path {
            pts: vec![[x, 0.0], [x + 10.0, 0.0], [x + 10.0, 10.0], [x, 10.0]],
            closed: true,
            stroke: Some(Stroke { width: 1.0, color: Color(0, 0, 0), dash: vec![] }),
            fill: Some(Fill::Solid(Color(200, 200, 200))),
        },
    }
}

fn items() -> Vec<Item> {
    vec![rect(Some(7), 0.0), rect(None, 20.0), rect(Some(9), 40.0)]
}

fn count(bytes: &[u8]) -> u32 {
    // magic (4) and 11 f32 of the header, then the number of entries
    u32::from_le_bytes(bytes[48..52].try_into().unwrap())
}

#[test]
fn the_encoding_starts_with_the_header_and_counts_the_entries() {
    let (h, items) = (header(), items());
    let bytes = encode_page(&h, &items);
    assert_eq!(&bytes[..4], b"MSP1");
    assert_eq!(count(&bytes) as usize, items.len());
    assert_eq!(f32::from_le_bytes(bytes[12..16].try_into().unwrap()), h.paper[2] as f32);
}

#[test]
fn an_entry_carries_the_handle_of_its_object_and_minus_one_for_the_form() {
    let bytes = encode_page(&header(), &items()[..2]);
    // entry: kind (u8), object (i32)
    assert_eq!(i32::from_le_bytes(bytes[53..57].try_into().unwrap()), 7);
    let second = bytes.windows(5).skip(57).position(|w| w[0] == 0 && w[1..] == (-1i32).to_le_bytes()).is_some();
    assert!(second, "the item of the form has object -1");
}

#[test]
fn hints_are_added_to_the_picture_only() {
    let (h, items) = (header(), items());
    let hint = items[0].clone();
    let plain = page_picture(&h, &items, vec![]);
    let with = page_picture(&h, &items, vec![hint]);
    assert_eq!(count(&plain) as usize, items.len());
    assert_eq!(count(&with) as usize, items.len() + 1);
}
