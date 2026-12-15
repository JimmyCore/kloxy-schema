//! The bytes of a symbol file.

use super::spec::{FieldSpec, SymbolSpec};
use crate::num::fmt_nums;
use crate::raw::Line;
use crate::style::{Attr, Style};

fn nums(key: &str, v: &[f64]) -> String {
    // EWF writes negative numbers without a space before the sign ("Rect -20-50 60 50")
    format!("{key} {}", fmt_nums(v))
}

fn payload(out: &mut Vec<u8>, key: &str, text: &str) {
    let b = crate::text::display_to_payload(text).into_bytes();
    out.extend_from_slice(format!("{key} {}\n", b.len()).as_bytes());
    out.extend_from_slice(&b);
    out.push(b'\n');
}

fn line(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(s.as_bytes());
    out.push(b'\n');
}

/// The 256 byte header.
pub(crate) fn header(date: &str) -> Vec<u8> {
    let mut h = vec![0u8, 0, 1, 0];
    let text = format!("xSymv100STRP\n{date}\n0000-P01\nkloxy.ai\nkloxy.ai\nkloxy.ai\n\nkloxy.ai\n\n");
    h.extend_from_slice(text.as_bytes());
    h.resize(256, 0);
    h
}

/// Seconds since 1904-01-01 (EWF's `secs`) and `dd.mm.yyyy hh:mm:ss` of now (UTC).
pub(crate) fn now() -> (u64, String) {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = unix / 86400;
    let rem = unix % 86400;
    // civil date from days since 1970-01-01 (Howard Hinnant)
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (unix + 2_082_844_800, format!("{d:02}.{m:02}.{y} {:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60))
}

/// The bytes of a symbol file.
pub fn symbol_bytes(s: &SymbolSpec) -> Vec<u8> {
    let (secs, date) = now();
    let mut out = header(&date);
    line(&mut out, "PREVIEW pdf");
    line(&mut out, "END");
    line(&mut out, "GRAPHIC");
    line(&mut out, &format!("symbol {}", s.id));
    line(&mut out, &format!("secs {secs}"));
    if !s.kind.is_empty() {
        line(&mut out, &format!("kind {}", s.kind));
    }
    line(&mut out, "unit pt");
    line(&mut out, "scale 0");
    line(&mut out, &nums("frame", &s.frame));
    line(&mut out, &format!("name {}", s.name));
    line(&mut out, "stream");
    line(&mut out, "pt 0 0");
    // a drawing taken from a file or edited is written as it is (it sets its own style lines);
    // a drawing made of the simple `stream` lines gets the usual defaults
    let drawn: Option<Vec<Line>> = match &s.shapes {
        Some(sh) => Some(crate::symdraw::shape_lines(sh)),
        None if !s.raw_stream.is_empty() => Some(s.raw_stream.clone()),
        None => None,
    };
    match drawn {
        Some(lines) => {
            for l in &lines {
                l.write(&mut out);
            }
        }
        None => {
            for l in ["lcaps 1", "ljoin 1", "lsize 1"] {
                line(&mut out, l);
            }
            for l in &s.stream {
                line(&mut out, l);
            }
            for t in &s.texts {
                line(&mut out, "tfont Helvetica");
                line(&mut out, &format!("tsize {}", crate::num::fmt_num(t.size)));
                line(&mut out, &nums("rect", &t.rect));
                payload(&mut out, "Text", &t.text);
            }
        }
    }
    line(&mut out, "End");
    line(&mut out, "END");
    line(&mut out, &format!("OBJECTS {}", 1 + s.ports.len() + s.fields.len() + s.pins.len() + s.extra.len()));
    line(&mut out, "Obj Symb");
    line(&mut out, "pt 0 0");
    if !s.kind.is_empty() {
        line(&mut out, &format!("kind {}", s.kind));
    }
    line(&mut out, &nums("rect", &s.frame));
    if !s.typ.is_empty() {
        line(&mut out, &format!("typ {}", s.typ));
    }
    line(&mut out, "End");
    for p in &s.ports {
        line(&mut out, "Obj sPnt");
        line(&mut out, &nums("pt", p));
        line(&mut out, "End");
    }
    // text style lines of an object: font, size, alignment, face, line, colour (the file's own
    // values when the object came from a file)
    let text_style = |out: &mut Vec<u8>, st: &Option<Style>, size: f64, just: i32, tline: Option<&str>| {
        let get = |a: Attr| st.as_ref().and_then(|s| s.get(a)).map(|v| v.to_string());
        line(out, &format!("tfont {}", get(Attr::Tfont).unwrap_or_else(|| "ArialNarrow".into())));
        line(out, &format!("tsize {}", crate::num::fmt_num(size)));
        line(out, &format!("tjust {just}"));
        line(out, &format!("tface {}", get(Attr::Tface).unwrap_or_else(|| "0".into())));
        if let Some(l) = get(Attr::Tline).or_else(|| tline.map(|v| v.to_string())) {
            line(out, &format!("tline {l}"));
        }
        if let Some(c) = get(Attr::Tcolor) {
            line(out, &format!("tcolor {c}"));
        }
        if let Some(r) = get(Attr::Rotate) {
            line(out, &format!("rotate {r}"));
        }
    };
    let field = |out: &mut Vec<u8>, f: &FieldSpec| {
        line(out, &format!("Obj {}", f.kind));
        text_style(out, &f.style, f.size, f.just, Some("1"));
        if f.kind == "sTyp" {
            line(out, "kind typ");
        } else if f.kind != "sKen" && f.kind != "sOrt" && f.kind != "sLge" {
            line(out, "kind 0");
        }
        line(out, &nums("rect", &f.rect));
        if !f.sample.is_empty() {
            payload(out, "text", &f.sample);
        }
        line(out, "End");
    };
    // the tag first (EWF's order), then the other fields, the connections, the rest
    for f in s.fields.iter().filter(|f| f.kind == "sKen" || f.kind == "sOrt") {
        field(&mut out, f);
    }
    for (k, p) in s.pins.iter().enumerate() {
        line(&mut out, "Obj sAns");
        text_style(&mut out, &p.style, p.size, p.just, None);
        line(&mut out, &nums("pt", &p.pt));
        line(&mut out, &format!("kind {k}"));
        line(&mut out, &nums("rect", &p.rect));
        if !p.name.is_empty() {
            payload(&mut out, "text", &p.name);
        }
        line(&mut out, "End");
    }
    for f in s.fields.iter().filter(|f| f.kind != "sKen" && f.kind != "sOrt") {
        field(&mut out, f);
    }
    for r in &s.extra {
        r.write(&mut out);
    }
    line(&mut out, "END");
    if s.typ.is_empty() {
        line(&mut out, "TYPES 0");
    } else {
        line(&mut out, "TYPES 1");
        line(&mut out, &format!("typ {}", s.typ));
    }
    line(&mut out, "END");
    line(&mut out, "EOF");
    out
}

/// The bytes of a symbol file that is a plain drawing: the drawing of `s` and no objects (no device, no fields, no pins).
pub fn graphic_bytes(s: &SymbolSpec) -> Vec<u8> {
    let full = symbol_bytes(s);
    let cut = full.windows(9).position(|w| w == b"\nOBJECTS ").map_or(full.len(), |p| p + 1);
    let mut out = full[..cut].to_vec();
    out.extend_from_slice(b"OBJECTS 0\nEND\nTYPES 0\nEND\nEOF\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::SymbolFile;

    #[test]
    fn a_graphic_is_a_drawing_without_objects() {
        let spec = SymbolSpec { id: "FHG001".into(), name: "Rahmen".into(), frame: [-5.0, -5.0, 50.0, 30.0], stream: vec!["Rect -5-5 50 30".into()], ..Default::default() };
        let s = SymbolFile::parse(&graphic_bytes(&spec)).unwrap();
        assert!(!s.is_device());
        assert_eq!((s.id(), s.name(), s.frame()), ("FHG001".to_string(), "Rahmen".to_string(), [-5.0, -5.0, 50.0, 30.0]));
    }
    use crate::symwrite::{DrawText, FieldSpec, PinSpec};

    #[test]
    fn written_symbol_reads_back() {
        let spec = SymbolSpec {
            id: "FHB001".into(),
            name: "Fühler passiv".into(),
            kind: "MGer_B".into(),
            frame: [-12.0, -42.0, 44.0, 44.0],
            stream: vec!["Rect -10-40 40 30".into(), "Line 0 0 0-10".into(), "Line 20 0 20-10".into()],
            texts: vec![DrawText { rect: [0.0, -32.0, 12.0, 12.0], size: 12.0, text: "ϑ".into() }],
            typ: "<B-PASSIV>".into(),
            fields: vec![
                FieldSpec { kind: "sKen".into(), rect: [-120.0, -18.0, 108.0, 18.0], size: 18.0, just: 2, ..Default::default() },
                FieldSpec { kind: "sTx1".into(), rect: [-120.0, -33.0, 108.0, 15.0], size: 15.0, just: 2, ..Default::default() },
                FieldSpec { kind: "sBez".into(), rect: [-120.0, -48.0, 108.0, 15.0], size: 15.0, just: 2, ..Default::default() },
            ],
            pins: vec![
                PinSpec { name: "1".into(), pt: [0.0, 0.0], rect: [3.0, -12.0, 15.0, 12.0], ..Default::default() },
                PinSpec { name: "2".into(), pt: [20.0, 0.0], rect: [23.0, -12.0, 15.0, 12.0], ..Default::default() },
            ],
            ..Default::default()
        };
        let b = symbol_bytes(&spec);
        assert_eq!(&b[4..12], b"xSymv100");
        let s = SymbolFile::parse(&b).unwrap();
        assert_eq!(s.id(), "FHB001");
        assert_eq!(s.name(), "Fühler passiv");
        assert_eq!(s.kind(), "MGer_B");
        assert!(s.is_device());
        assert_eq!(s.frame(), [-12.0, -42.0, 44.0, 44.0]);
        let pins = s.pins();
        assert_eq!(pins, vec![("1".to_string(), [0.0, 0.0]), ("2".to_string(), [20.0, 0.0])]);
        let kinds: Vec<String> = s.objects.iter().map(|r| r.head_value()).collect();
        assert_eq!(kinds, ["Symb", "sKen", "sAns", "sAns", "sTx1", "sBez"]);
        // byte-exact round trip through the raw reader
        assert_eq!(s.raw.to_bytes(), b);
    }
}

#[cfg(test)]
mod shape_tests {
    use super::*;
    use crate::draw::symbol_prims;
    use crate::library::SymbolFile;
    use crate::symdraw::{parse_shapes, Pen, Shape, ShapeKind};
    use crate::symwrite::spec_from_file;

    fn all_symbols() -> Vec<std::path::PathBuf> {
        fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            if let Ok(rd) = std::fs::read_dir(d) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        walk(&p, out);
                    } else if p.extension().map(|x| x == "ews").unwrap_or(false) {
                        out.push(p);
                    }
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Symbols.ewl");
        let mut v = Vec::new();
        walk(&root, &mut v);
        v.sort();
        v
    }

    /// Numbers rounded to 2 decimals (the format has 4 at most, the library has a few with 5).
    fn norm(s: &str) -> String {
        let mut out = String::new();
        let b: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < b.len() {
            if b[i].is_ascii_digit() {
                let st = i;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == '.') {
                    i += 1;
                }
                let t: String = b[st..i].iter().collect();
                match t.parse::<f64>() {
                    Ok(v) if t.contains('.') => out.push_str(&format!("{:.2}", (v * 100.0).round() / 100.0)),
                    _ => out.push_str(&t),
                }
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        out
    }

    /// Every symbol of EWF's library: parse the drawing into shapes and write it again; the
    /// picture must be the same (primitives compared one by one).
    #[test]
    fn shapes_round_trip_keeps_the_picture_for_the_whole_library() {
        let files = all_symbols();
        if files.is_empty() {
            return;
        }
        let mut n = 0;
        for f in &files {
            let orig = SymbolFile::load(f).unwrap();
            let mut spec = spec_from_file(&orig);
            let shapes = parse_shapes(&spec.raw_stream);
            spec.shapes = Some(shapes);
            let back = SymbolFile::parse(&symbol_bytes(&spec)).unwrap();
            assert_eq!(spec_from_file(&back).ports, spec.ports, "ports of {}", f.display());
            assert_eq!(spec_from_file(&back).kind, orig.kind(), "kind of {}", f.display());
            let (a, b) = (symbol_prims(&orig, [0.0, 0.0]), symbol_prims(&back, [0.0, 0.0]));
            let first = a.iter().zip(b.iter()).position(|(x, y)| norm(&format!("{x:?}")) != norm(&format!("{y:?}")));
            if a.len() != b.len() || first.is_some() {
                let short = |v: Option<&crate::draw::Prim>| v.map(|p| format!("{p:?}").chars().take(260).collect::<String>()).unwrap_or_default();
                let i = first.unwrap_or(a.len().min(b.len()));
                panic!(
                    "{}: {} vs {} prims, first difference at {i}:
  orig {}
  new  {}",
                    f.display(),
                    a.len(),
                    b.len(),
                    short(a.get(i)),
                    short(b.get(i))
                );
            }
            // and without editing the drawing is written as it was
            spec.shapes = None;
            let back = SymbolFile::parse(&symbol_bytes(&spec)).unwrap();
            assert_eq!(norm(&format!("{:?}", symbol_prims(&orig, [0.0, 0.0]))), norm(&format!("{:?}", symbol_prims(&back, [0.0, 0.0]))), "unedited {}", f.display());
            n += 1;
        }
        assert!(n > 1000, "{n}");
    }

    #[test]
    fn deleting_a_shape_does_not_change_the_look_of_the_next_ones() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Bibliotheken/Elektrotechnik.ewl/ET/B/005.ews");
        if !p.exists() {
            return;
        }
        let orig = SymbolFile::load(&p).unwrap();
        let mut spec = spec_from_file(&orig);
        let mut shapes = parse_shapes(&spec.raw_stream);
        // the dashed line (`lkind 5_3`) comes after solid ones; remove the first shape and the dash must stay
        let dashed_before = shapes.iter().position(|s| s.pen().dashed).expect("a dashed shape");
        shapes.remove(0);
        spec.shapes = Some(shapes);
        let back = SymbolFile::parse(&symbol_bytes(&spec)).unwrap();
        let again = parse_shapes(&spec_from_file(&back).raw_stream);
        assert!(again[dashed_before - 1].pen().dashed, "dash kept");
        assert!(again.iter().filter(|s| s.kind == ShapeKind::Line && s.pen().dashed).count() == 1, "only the dashed line is dashed");
    }

    #[test]
    fn new_shapes_are_written_and_read_back() {
        let mut spec = SymbolSpec { id: "FHE101".into(), name: "Test".into(), kind: "MGer_B".into(), frame: [-10.0, -40.0, 40.0, 40.0], typ: String::new(), ..Default::default() };
        let pen = Pen { width: 2.0, dashed: false, filled: false };
        spec.shapes = Some(vec![
            Shape::rect([-10.0, -40.0], [10.0, -10.0], Pen::default()),
            Shape::line([0.0, 0.0], [0.0, -10.0], pen),
            Shape::oval([-2.5, -2.5], [2.5, 2.5], Pen { filled: true, ..Pen::default() }),
            Shape::line([10.0, -25.0], [20.0, -25.0], Pen { dashed: true, ..Pen::default() }),
            Shape::text([-8.0, -30.0], "ϑ", 12.0),
        ]);
        let bytes = symbol_bytes(&spec);
        let f = SymbolFile::parse(&bytes).unwrap();
        let shapes = parse_shapes(&spec_from_file(&f).raw_stream);
        assert_eq!(shapes.len(), 5);
        assert_eq!(shapes.iter().map(|s| s.kind.clone()).collect::<Vec<_>>(), [ShapeKind::Rect, ShapeKind::Line, ShapeKind::Oval, ShapeKind::Line, ShapeKind::Text]);
        assert_eq!(shapes[1].pen().width, 2.0);
        assert!(shapes[2].is_filled() && !shapes[0].is_filled());
        assert!(shapes[3].pen().dashed && !shapes[1].pen().dashed);
        assert_eq!(shapes[1].nums(), vec![0.0, 0.0, 0.0, -10.0]);
        assert_eq!(shapes[4].describe(), "Text „ϑ“");
        // the picture has all five primitives
        assert_eq!(symbol_prims(&f, [0.0, 0.0]).len(), 5);
        // moving and hit test
        let mut l = shapes[1].clone();
        assert!(l.hit([0.0, -5.0], 1.0) && !l.hit([5.0, -5.0], 1.0));
        l.translate(5.0, 0.0);
        assert_eq!(l.nums(), vec![5.0, 0.0, 5.0, -10.0]);
        assert!(shapes[0].hit([-10.0, -25.0], 1.0), "edge of the rectangle");
        assert!(!shapes[0].hit([0.0, -25.0], 1.0), "inside an unfilled rectangle is not a hit");
        assert!(shapes[2].hit([0.0, 0.0], 1.0), "inside a filled oval");
    }
}
