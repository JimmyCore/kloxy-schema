//! Limits of the readers: what is over one is refused with a message that names it, and what is crafted to break
//! arithmetic or to grow without bound returns an error or a result, never a panic.

use kxewf::doc::Doc;
use kxewf::library::SymbolFile;
use kxewf::raw::{RawFile, HEADER_LEN, MAX_FILE_BYTES, MAX_LINES};

fn header(magic: &[u8; 8]) -> Vec<u8> {
    let mut h = vec![0u8; HEADER_LEN];
    h[2] = 1;
    h[4..12].copy_from_slice(magic);
    h
}

#[test]
fn the_limits_are_far_above_the_real_files() {
    let mut biggest = (0usize, 0usize);
    for e in std::fs::read_dir(kxtest::mehrzweckhalle()).unwrap().flatten() {
        let d = std::fs::read(e.path()).unwrap();
        biggest = (biggest.0.max(d.len()), biggest.1.max(d.iter().filter(|b| **b == b'\n').count()));
    }
    // the corpus: the largest page, symbol and project file of the foreign library
    for rel in [
        "MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf/0012.ewd",
        "MacSchema_Package/Inhalt in “Dokumente” bewegen/03_Symbole/Symbols alt.ewl/EX/A/034.ews",
    ] {
        let d = std::fs::read(kxtest::vendor(rel)).unwrap();
        biggest = (biggest.0.max(d.len()), biggest.1.max(d.iter().filter(|b| **b == b'\n').count()));
    }
    assert!(biggest.0 * 100 < MAX_FILE_BYTES, "largest real file {} bytes", biggest.0);
    assert!(biggest.1 * 50 < MAX_LINES, "most lines of a real file {}", biggest.1);
}

#[test]
fn a_file_over_the_size_limit_is_refused_with_the_limit_named() {
    let data = vec![0u8; MAX_FILE_BYTES + 1];
    for e in [RawFile::parse(&data).unwrap_err().to_string(), Doc::parse(&data).unwrap_err().to_string(), SymbolFile::parse(&data).unwrap_err().to_string()] {
        assert!(e.contains("zu gross") && e.contains(&format!("höchstens {} MB", MAX_FILE_BYTES / 1024 / 1024)), "{e}");
    }
}

#[test]
fn a_file_with_too_many_lines_is_refused_with_the_limit_named() {
    let mut data = header(b"xDocv100");
    data.extend(std::iter::repeat_n(b'\n', MAX_LINES + 1));
    let e = Doc::parse(&data).unwrap_err().to_string();
    assert!(e.contains("zu viele Zeilen") && e.contains(&MAX_LINES.to_string()), "{e}");
    // inside a section and inside a record as well
    let mut data = header(b"xDocv100");
    data.extend_from_slice(b"OBJECTS 1\nObj Line\n");
    data.extend(std::iter::repeat_n(b'\n', MAX_LINES + 1));
    assert!(Doc::parse(&data).unwrap_err().to_string().contains("zu viele Zeilen"));
    // the limit itself is still read
    let mut data = header(b"xDocv100");
    data.extend(std::iter::repeat_n(b'\n', MAX_LINES));
    assert!(Doc::parse(&data).is_ok());
}

#[test]
fn a_payload_length_that_overflows_is_no_payload() {
    for n in ["18446744073709551615", "18446744073709551614", "9223372036854775807", "4294967296"] {
        let mut data = header(b"xDocv100");
        data.extend_from_slice(format!("OBJECTS 1\nObj Text\ntext {n}\nabc\nEnd\nEND\nEOF\n").as_bytes());
        let doc = Doc::parse(&data).unwrap();
        assert!(doc.to_bytes() == data);
        assert_eq!(doc.objects.len(), 1);
    }
}

#[test]
fn a_file_that_is_not_ewf_is_refused_not_a_panic() {
    for data in [vec![], vec![0u8; 10], vec![0u8; HEADER_LEN], vec![0xFFu8; 4000], header(b"eDocv100"), header(b"xDocv100")[..200].to_vec()] {
        let _ = RawFile::parse(&data);
        let _ = Doc::parse(&data);
        let _ = SymbolFile::parse(&data);
    }
    assert!(Doc::parse(&[0u8; 10]).is_err());
}

#[test]
fn an_index_of_a_library_cannot_lead_out_of_the_library() {
    let t = kxtest::Temp::new("library-index");
    let root = t.join("Evil.ewl");
    std::fs::create_dir_all(root.join("ET/M")).unwrap();
    std::fs::write(root.join("_index.txt"), "SECTORS 4\nname ET Elektrotechnik\nname .. Aussen\nname ../ET Aussen\nname C:/x Laufwerk\nEND\nEOF\n").unwrap();
    std::fs::write(root.join("ET/_index.txt"), "GROUPS 2\nname M Motoren\nname ..\\ET Aussen\nEND\nEOF\n").unwrap();
    std::fs::write(root.join("ET/M/_index.txt"), "SYMBOLS 2\nitem 017\nitem ../../x\nEND\nEOF\n").unwrap();
    std::fs::write(root.join("ET/M/017.ews"), b"x").unwrap();
    // a file beside the library that a name with `..` would reach
    std::fs::write(t.join("x.ews"), b"x").unwrap();
    let lib = kxewf::library::Library::open(&root);
    assert_eq!(lib.sectors.iter().map(|s| s.code.as_str()).collect::<Vec<_>>(), vec!["ET"]);
    assert_eq!(lib.sectors[0].groups.iter().map(|g| (g.code.as_str(), g.items.clone())).collect::<Vec<_>>(), vec![("M", vec!["017".to_string()])]);
}

#[test]
fn indexes_at_the_end_of_the_number_range_give_the_next_one_without_overflow() {
    let mut data = header(b"xProv100");
    data.extend_from_slice(b"SYMBOLS 1\nSym 9223372036854775807\nkind MGer_M\nEnd\nEND\nKENNZEICHEN 1\nKen 9223372036854775807\nused 1\nEnd\nEND\nEOF\n");
    let mut p = kxewf::project::Project::parse(std::path::Path::new("."), &data).unwrap();
    assert_eq!(p.next_sym_index(), i64::MAX);
    p.intern_ken("-K1", "MKon_K", "", "");
}

#[test]
fn a_color_or_a_point_far_outside_the_sheet_gives_a_net_not_a_panic() {
    let mut data = header(b"xDocv100");
    data.extend_from_slice(b"OBJECTS 2\nObj Line\nline 1e300 1e300 -1e300 5\nEnd\nObj Line\nline 9e18 0 0 9e18\nEnd\nEND\nEOF\n");
    let doc = Doc::parse(&data).unwrap();
    let _ = kxewf::session::nets::page_graph(&doc);
    let _ = kxewf::model::read(&doc);
    let _ = kxewf::draw::doc_items(&doc, &());
}

#[test]
fn a_wire_far_outside_the_sheet_does_not_stop_the_terminal_plan() {
    let p = kxtest::Projekt::mehrzweckhalle("far-wire");
    let page = p.path().join("0101.ewd");
    let text = std::fs::read(&page).unwrap();
    // every wire gets one end at the edge of what a number can hold
    let wire = b"line 360 680 1560 680";
    let at = text.windows(wire.len()).position(|w| w == wire).expect("the supply sheet has this wire");
    let mut damaged = text[..at].to_vec();
    damaged.extend_from_slice(b"line 360 -1e308 1560 9e18");
    damaged.extend_from_slice(&text[at + wire.len()..]);
    std::fs::write(&page, damaged).unwrap();
    let mut s = kxewf::session::Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    let _ = s.compute_terminal_links();
    let _ = s.potentials();
    let _ = s.check_connections();
}
