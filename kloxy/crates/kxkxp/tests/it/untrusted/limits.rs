//! Limits of the readers: what is over one is refused with a message that names it.

use crate::format::fixture::{project, sheet, Dir};
use kxkxp::drawing::Drawing;
use kxkxp::io::{self, ReadError, MAX_DEPTH, MAX_FILE_BYTES, MAX_LINE_BYTES, MAX_ROWS};
use kxkxp::template::SheetTemplate;
use kxkxp::Folder;

fn limit_message(e: Result<impl std::fmt::Debug, ReadError>) -> String {
    match e {
        Err(ReadError::Limit(_, what)) => what,
        other => panic!("expected a limit, got {other:?}"),
    }
}

#[test]
fn a_file_over_the_size_limit_is_refused_with_the_limit_named() {
    let text = " ".repeat(MAX_FILE_BYTES + 1);
    let m = limit_message(io::read_sheet("sheets/1.jsonl", &text));
    assert!(m.contains("zu gross") && m.contains(&format!("höchstens {} MB", MAX_FILE_BYTES / 1024 / 1024)), "{m}");
    assert!(limit_message(io::parse_lines::<kxkxp::file::DeviceRec>("devices.jsonl", &text)).contains("zu gross"));
    assert!(Drawing::from_text(&text).unwrap_err().contains("zu gross"));
    assert!(SheetTemplate::from_text(&text).unwrap_err().contains("Vorlage ist zu gross"));
}

#[test]
fn a_file_with_too_many_rows_is_refused_with_the_limit_named() {
    let text = "1\n".repeat(MAX_ROWS + 1);
    let m = limit_message(io::parse_lines::<u32>("devices.jsonl", &text));
    assert!(m.contains("zu viele Zeilen") && m.contains(&MAX_ROWS.to_string()), "{m}");
    // the limit itself is read
    assert_eq!(io::parse_lines::<u32>("devices.jsonl", &"1\n".repeat(MAX_ROWS)).unwrap().len(), MAX_ROWS);
}

#[test]
fn a_row_over_the_length_limit_is_refused_with_the_limit_named() {
    let row = format!("\"{}\"", "a".repeat(MAX_LINE_BYTES));
    let m = limit_message(io::parse_lines::<String>("devices.jsonl", &row));
    assert!(m.contains("Zeile 1 ist zu lang") && m.contains(&format!("höchstens {} MB", MAX_LINE_BYTES / 1024 / 1024)), "{m}");
}

#[test]
fn nesting_is_refused_at_the_limit_not_by_a_crash() {
    let nest = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    assert!(io::parse_lines::<serde_json::Value>("a.jsonl", &nest(MAX_DEPTH)).is_ok());
    let m = limit_message(io::parse_lines::<serde_json::Value>("a.jsonl", &nest(MAX_DEPTH + 1)));
    assert!(m.contains("zu tief verschachtelt") && m.contains(&MAX_DEPTH.to_string()), "{m}");
    // far deeper than the stack of a recursive reader would take
    assert!(io::parse_lines::<serde_json::Value>("a.jsonl", &nest(200_000)).is_err());
    assert!(Drawing::from_text(&nest(200_000)).unwrap_err().contains("zu tief verschachtelt"));
    assert!(SheetTemplate::from_text(&nest(200_000)).unwrap_err().contains("zu tief verschachtelt"));
    // brackets inside strings do not count
    assert_eq!(io::depth(r#"{"a":"[[[[\"[[["}"#), 1);
}

#[test]
fn a_project_with_a_file_over_a_limit_does_not_open() {
    let d = Dir::new("limit-open");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    std::fs::write(d.path().join("devices.jsonl"), "1\n".repeat(MAX_ROWS + 1)).unwrap();
    let e = Folder::open(d.path()).err().unwrap();
    assert!(e.to_string().starts_with("devices.jsonl: Die Datei hat zu viele Zeilen"), "{e}");
    std::fs::write(d.path().join("devices.jsonl"), "").unwrap();
    std::fs::write(d.path().join("sheets/101.jsonl"), format!("{}\n", "[".repeat(100_000))).unwrap();
    let mut g = Folder::open(d.path()).unwrap();
    assert!(g.sheet(1).err().unwrap().to_string().contains("zu tief verschachtelt"));
}

#[test]
fn read_limited_refuses_a_file_over_the_limit_before_reading_it() {
    let d = Dir::new("limit-read");
    let p = d.path().join("big.jsonl");
    let f = std::fs::File::create(&p).unwrap();
    f.set_len(MAX_FILE_BYTES as u64 + 1).unwrap();
    drop(f);
    let e = io::read_limited(&p).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);
    assert!(e.to_string().contains("höchstens"), "{e}");
}
