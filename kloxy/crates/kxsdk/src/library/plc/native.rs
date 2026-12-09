//! Symbols in the representation of EWF's own PLC kinds: box, channel row, card, card reference, CPU and holder.

use super::*;

// Dimensions from a real user schematic, own drawings.
// Box `LAbb_inp`, channel row `lMod_000`, card `MMod_D`, card reference `LGer`, CPU/holder `MMod_K`/`MGer_K`.
// Coordinates as there: y up, origin of the box = terminal bottom middle, of the channel row = top left corner.

/// Boxes (group B): down/up, 1 or 2 terminals.
pub const BOX_DOWN: &str = "SPB001";
pub const BOX_DOWN_TWO: &str = "SPB002";
pub const BOX_UP: &str = "SPB003";
pub const BOX_UP_TWO: &str = "SPB004";
/// Channel rows (group Z): 1 or 2 terminals.
pub const ROW_ONE: &str = "SPZ001";
pub const ROW_TWO: &str = "SPZ002";
/// Card reference in the slot (group V).
pub const SLOT_REF: &str = "SPV001";
/// Dimensions of the box and the channel row.
pub const BOX_W: f64 = 136.0;
pub const BOX_H: f64 = 100.0;
pub const ROW_W: f64 = 720.0;
pub const ROW_H: f64 = 20.0;

/// Text style of the new PLC symbols: Helvetica as in the user schematic.
pub(super) fn helv() -> Option<kxewf::style::Style> {
    let mut st = kxewf::style::Style::initial();
    st.set(kxewf::style::Attr::Tfont, "Helvetica");
    Some(st)
}

pub(super) fn hfield(kind: &str, rect: [f64; 4], size: f64, just: i32) -> FieldSpec {
    FieldSpec { kind: kind.into(), rect, size, just, style: helv(), ..Default::default() }
}

pub(super) fn hpin(name: &str, pt: [f64; 2], label: [f64; 4], size: f64) -> PinSpec {
    PinSpec { name: name.into(), pt, rect: label, size, just: 1, style: helv() }
}

/// Field `sTyp` with another subkind (`her` maker, `bem` remark) as a free object with fixed text.
pub(super) fn typ_field(sub: &str, rect: [f64; 4], size: f64, just: i32, text: &str) -> Record {
    obj(
        "sTyp",
        &["tfont Helvetica".into(), format!("tsize {}", n(size)), format!("tjust {just}"), "tface 2".into(), format!("kind {sub}"), format!("rect {}", kxewf::num::fmt_nums(&rect))],
        (!text.is_empty()).then_some(text),
    )
}

/// Box in the field schematic (`LAbb_inp`, also for outputs). `up`: terminals at the top (wires going up), else at the bottom;
/// `two`: two terminals side by side. Rows away from the terminal: terminal, address, reference + tag of the card,
/// data point, plant, description.
pub fn native_box(id: &str, name: &str, up: bool, two: bool) -> SymbolSpec {
    // y measured from the terminal side; mirrored at the top
    let y = |v: f64| if up { -v } else { v };
    let r = |x: f64, y0: f64, w: f64, h: f64| if up { [x, -y0 - h, w, h] } else { [x, y0, w, h] };
    let (hw, top) = (BOX_W / 2.0, BOX_H);
    let mut stream = vec!["lcaps 2".into(), "ljoin 1".into(), "lsize 1".into()];
    stream.push(format!("Rect {} {} {} {}", n(-hw), n(if up { -top } else { 0.0 }), n(BOX_W), n(top)));
    let cells: Vec<f64> = if two { vec![-20.0, 0.0] } else { vec![-10.0] };
    for x in &cells {
        stream.push(format!("Rect {} {} 20 20", n(*x), n(if up { -20.0 } else { 0.0 })));
    }
    stream.push("lsize 0.5".into());
    for v in [20.0, 40.0, 60.0, 75.0] {
        stream.push(format!("Line {} {} {} {}", n(-hw), n(y(v)), n(hw), n(y(v))));
    }
    let pins = if two {
        vec![hpin("0", [-10.0, 0.0], r(-17.5, 4.0, 15.0, 11.0), 11.0), hpin("1", [10.0, 0.0], r(2.5, 4.0, 15.0, 11.0), 11.0)]
    } else {
        vec![hpin("0", [0.0, 0.0], r(-7.5, 4.0, 15.0, 11.0), 11.0)]
    };
    let klemme_x = if two { -64.0 } else { -55.0 };
    SymbolSpec {
        id: id.into(),
        name: name.into(),
        kind: "LAbb_inp".into(),
        frame: if up { [-hw - 2.0, -top - 2.0, BOX_W + 4.0, top + 4.0] } else { [-hw - 2.0, -2.0, BOX_W + 4.0, top + 4.0] },
        stream,
        texts: vec![text(r(klemme_x, 4.0, 42.0, 11.0), 11.0, "Klemme")],
        fields: vec![
            hfield("sKen", r(-20.0, 44.0, 60.0, 11.0), 11.0, 0),
            hfield("sLge", r(-64.0, 45.0, 40.0, 9.0), 9.0, 2),
            hfield("sBez", r(-hw, 24.0, BOX_W, 11.0), 11.0, 1),
            hfield("sTx1", r(-hw, 64.0, BOX_W, 9.0), 9.0, 1),
            hfield("sTx2", r(-hw, 76.0, BOX_W, 9.0), 9.0, 1),
            hfield("sTx3", r(-hw, 86.0, BOX_W, 9.0), 9.0, 1),
        ],
        pins,
        ..Default::default()
    }
}

/// Channel row on the card page (`lMod_000`; drawing sets the number per channel). Columns: reference to the box,
/// address, data point, terminal (pin on the left in the terminal column), plant, description.
pub fn native_row(id: &str, name: &str, two: bool) -> SymbolSpec {
    let mut stream: Vec<String> = vec!["lcaps 2".into(), "ljoin 1".into(), "lsize 0.25".into()];
    for x in [40.0, 120.0, 300.0, 320.0] {
        stream.push(format!("Line {} 0 {}-{}", n(x), n(x), n(ROW_H)));
    }
    stream.extend([
        "Line 0 0 320 0".into(),
        format!("Line 0-{} 320-{}", n(ROW_H), n(ROW_H)),
        "lsize 0.0625".into(),
        format!("Line 320 0 {} 0", n(ROW_W)),
        format!("Line 320-{} {}-{}", n(ROW_H), n(ROW_W), n(ROW_H)),
    ]);
    let pins = if two {
        vec![hpin("0", [300.0, -6.0], [302.0, -10.0, 17.0, 8.0], 7.0), hpin("1", [300.0, -15.0], [302.0, -19.0, 17.0, 8.0], 7.0)]
    } else {
        vec![hpin("0", [300.0, -10.0], [302.0, -15.0, 17.0, 9.0], 9.0)]
    };
    SymbolSpec {
        id: id.into(),
        name: name.into(),
        kind: "lMod_000".into(),
        frame: [-1.0, -ROW_H - 1.0, ROW_W + 2.0, ROW_H + 2.0],
        stream,
        fields: vec![
            hfield("sLge", [4.0, -15.0, 34.0, 9.0], 9.0, 2),
            hfield("sBez", [43.0, -15.0, 75.0, 9.0], 9.0, 0),
            hfield("sTx1", [123.0, -15.0, 175.0, 9.0], 9.0, 0),
            hfield("sTx2", [324.0, -15.0, 196.0, 9.0], 9.0, 0),
            hfield("sTx3", [522.0, -15.0, 196.0, 9.0], 9.0, 0),
        ],
        pins,
        ..Default::default()
    }
}

/// "Modul (16DI)", "Modul (04AI/02AO)": channels per class, labelled as in the user schematic.
pub(super) fn module_label(m: &ModuleType) -> String {
    let parts: Vec<String> = kxplc::IoClass::ALL
        .iter()
        .filter_map(|c| match m.capacity(*c) {
            0 => None,
            k => Some(format!("{k:02}{}", serde_json::to_value(c).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())),
        })
        .collect();
    format!("Modul ({})", parts.join("/"))
}

/// Card (`MMod_D`, main symbol with tag and type): block 40 wide on the left, frame 320 wide around the channel rows (each 20
/// high, downward from the origin, indented by 40), below them the terminals no channel shows (supply, reference)
/// as pins with their labels.
pub fn native_card(id: &str, m: &ModuleType) -> SymbolSpec {
    let rows = m.channels.len().max(1) as f64;
    let body = ROW_H * rows;
    let free = foot_terminals(m);
    let foot = if free.is_empty() { 0.0 } else { 40.0 };
    let h = body + foot;
    let mut stream: Vec<String> = vec!["lcaps 2".into(), "ljoin 1".into(), "lsize 1".into(), format!("Rect 0-{} 40 {}", n(h), n(h)), format!("Rect 40-{} 320 {}", n(h), n(h))];
    let mut texts = Vec::new();
    let mut pins = Vec::new();
    if !free.is_empty() {
        stream.push("lsize 0.5".into());
        stream.push(format!("Line 40-{} 360-{}", n(h - 15.0), n(h - 15.0)));
        stream.push("lsize 1".into());
        for (k, t) in free.iter().enumerate() {
            let x = 110.0 + 20.0 * k as f64;
            stream.push(format!("Rect {}-{} 20 15", n(x), n(h)));
            texts.push(text([x, -h + 20.0, 20.0, 9.0], 9.0, &t.label));
            pins.push(hpin(&t.id, [x + 10.0, -h], [x + 2.0, -h + 3.0, 16.0, 9.0], 9.0));
        }
    }
    SymbolSpec {
        id: id.into(),
        name: format!("{}: {}", m.typ, module_label(m)),
        kind: "MMod_D".into(),
        frame: [-112.0, -h - 2.0, 474.0, h + 4.0],
        stream,
        texts,
        typ: m.typ.clone(),
        fields: vec![hfield("sKen", [-110.0, -12.0, 106.0, 11.0], 11.0, 2), FieldSpec { sample: m.typ.clone(), ..hfield("sTyp", [-110.0, -22.0, 106.0, 9.0], 9.0, 2) }],
        extra: vec![typ_field("her", [-110.0, -31.0, 106.0, 9.0], 9.0, 2, &short_maker(m)), typ_field("bem", [-110.0, -40.0, 106.0, 9.0], 9.0, 2, &module_label(m))],
        pins,
        ..Default::default()
    }
}

/// Short maker name as on the device ("SAIA" instead of "Saia-Burgess Controls (Honeywell)").
pub(super) fn short_maker(m: &ModuleType) -> String {
    m.maker.split(|c: char| c.is_whitespace() || c == '-').next().unwrap_or("").to_uppercase()
}

/// Terminals of a channel row: the channel's terminals plus its own reference. If the catalog names the reference as a
/// label ("GND", several terminals), it is the reference terminal right after the signal terminal (W380: X0.0 CH0,
/// X0.1 GND, in the user schematic "0/0 0/1"); a reference only this channel names, likewise.
pub fn row_terminals(m: &ModuleType, c: &Channel) -> Vec<String> {
    let mut out: Vec<String> = c.terminals.iter().map(|t| t.terminal.clone()).collect();
    let shared = |r: &str| m.channels.iter().filter(|o| o.reference.iter().any(|x| x == r)).count() > 1;
    for r in &c.reference {
        if m.terminals.iter().any(|t| &t.id == r) && !shared(r) && !out.contains(r) {
            out.push(r.clone());
        }
    }
    // only if the pattern holds for every channel of the card (else on the E165 the supply terminal 16 "L" would follow E15)
    let next_ref = |c: &Channel| -> Option<String> {
        let first = c.terminals.first()?;
        let i = m.terminals.iter().position(|t| t.id == first.terminal)?;
        let next = m.terminals.get(i + 1)?;
        (c.terminals.len() == 1 && c.reference.iter().any(|r| *r == next.label || *r == next.id)).then(|| next.id.clone())
    };
    if m.channels.iter().all(|o| next_ref(o).is_some()) {
        if let Some(id) = next_ref(c).filter(|id| !out.contains(id)) {
            out.push(id);
        }
    }
    out
}

/// Terminals of the card that no channel row shows: supply and common references.
pub fn foot_terminals(m: &ModuleType) -> Vec<&kxplc::model::Terminal> {
    let in_row: Vec<String> = m.channels.iter().flat_map(|c| row_terminals(m, c)).collect();
    m.terminals.iter().filter(|t| !in_row.contains(&t.id)).collect()
}

/// Card reference in the slot of a CPU or holder (`LGer`, points to the card): tag, reference, type.
pub fn slot_ref() -> SymbolSpec {
    SymbolSpec {
        id: SLOT_REF.into(),
        name: "E/A Kartenverweis".into(),
        kind: "LGer".into(),
        frame: [-1.0, -1.0, 122.0, 34.0],
        stream: vec!["lsize 0.5".into(), "Line 0 32 120 32".into()],
        fields: vec![hfield("sKen", [4.0, 14.0, 60.0, 12.0], 11.0, 0), hfield("sLge", [4.0, 4.0, 40.0, 9.0], 9.0, 0), hfield("sTyp", [56.0, 17.0, 62.0, 9.0], 9.0, 2)],
        ..Default::default()
    }
}

/// Height of the CPU/holder symbol (slot rows and terminals on the left).
pub(super) fn station_height(m: &ModuleType) -> f64 {
    (220.0f64).max(16.0 * m.terminals.len() as f64 + 120.0)
}

/// Bottom left corner of the card reference field for slot `k` in the CPU/holder symbol, relative to the insertion point (the
/// card reference [`SLOT_REF`] sits there). `None` for a slot the device does not have.
pub fn station_slot_ref_at(m: &ModuleType, k: usize) -> Option<[f64; 2]> {
    let slots = m.slots.max(1) as usize;
    if k >= slots {
        return None;
    }
    let per_row = slots.div_ceil(2).max(1);
    let (row, col) = (k / per_row, k % per_row);
    let col = if row == 0 { col } else { per_row - 1 - col };
    let h = station_height(m);
    Some([60.0 + 120.0 * col as f64, if row == 0 { -92.0 } else { -h + 60.0 }])
}

/// CPU or holder as a device (`MMod_K` or `MGer_K`): housing with the slots in two rows (top 0 … from the left,
/// bottom continuing from the right, as on the device), one field per slot for the card reference; terminals on the left.
pub fn native_station(id: &str, m: &ModuleType) -> SymbolSpec {
    let slots = m.slots.max(1) as usize;
    let per_row = slots.div_ceil(2).max(1);
    let (sw, left) = (120.0, 60.0);
    let w = left + sw * per_row as f64 + 20.0;
    let h = station_height(m);
    let mut stream: Vec<String> = vec!["lcaps 2".into(), "ljoin 1".into(), "lsize 1".into(), format!("Rect 0-{} {} {}", n(h), n(w), n(h)), "lsize 0.5".into()];
    let mut texts = Vec::new();
    for k in 0..slots {
        let (row, col) = (k / per_row, k % per_row);
        // bottom row from right to left (as the slots run around on the device)
        let col = if row == 0 { col } else { per_row - 1 - col };
        let [x, ref_y] = station_slot_ref_at(m, k).unwrap_or([left + sw * col as f64, -92.0]);
        let cell_y = if row == 0 { -60.0 } else { -h };
        stream.push(format!("Rect {} {} {} 60", n(x), n(cell_y), n(sw)));
        stream.push(format!("Rect {} {} {} 32", n(x), n(ref_y), n(sw)));
        let label_y = if row == 0 { -14.0 } else { -h + 4.0 };
        let num_y = if row == 0 { -40.0 } else { -h + 18.0 };
        texts.push(text([x, label_y, sw, 10.0], 10.0, "E/A Steckplatz"));
        texts.push(text([x, num_y, sw, 22.0], 22.0, &k.to_string()));
    }
    let mut pins = Vec::new();
    for (k, t) in m.terminals.iter().enumerate() {
        let y = -110.0 - 16.0 * k as f64;
        stream.push(format!("Rect 0 {} 18 16", n(y - 8.0)));
        pins.push(hpin(&t.id, [0.0, y], [2.0, y - 5.0, 14.0, 9.0], 9.0));
        texts.push(text([20.0, y - 5.0, 36.0, 9.0], 9.0, &t.label));
    }
    let mid = -h / 2.0;
    SymbolSpec {
        id: id.into(),
        name: format!("{}: {}", m.typ, if m.kind == ModuleKind::Holder { "Modulträger" } else { "CPU" }),
        kind: if m.kind == ModuleKind::Holder { "MGer_K".into() } else { "MMod_K".into() },
        frame: [-2.0, -h - 2.0, w + 4.0, h + 4.0],
        stream,
        texts,
        typ: m.typ.clone(),
        fields: vec![hfield("sKen", [-64.0, -12.0, 60.0, 12.0], 12.0, 2), FieldSpec { sample: m.typ.clone(), ..hfield("sTyp", [left + 10.0, mid - 2.0, 200.0, 18.0], 18.0, 0) }],
        extra: vec![typ_field("her", [left + 10.0, mid - 14.0, 120.0, 9.0], 9.0, 0, &short_maker(m))],
        pins,
        ..Default::default()
    }
}

/// Symbols of a group: (path in the library, symbol).
pub type SymbolSet = Vec<(String, SymbolSpec)>;

/// The fixed new symbols (boxes, channel rows, card reference).
pub fn native_fixed() -> (SymbolSet, SymbolSet, SymbolSet) {
    (
        vec![
            ("001".into(), native_box(BOX_DOWN, "SPS unten", false, false)),
            ("002".into(), native_box(BOX_DOWN_TWO, "SPS unten, 2 Klemmen", false, true)),
            ("003".into(), native_box(BOX_UP, "SPS oben", true, false)),
            ("004".into(), native_box(BOX_UP_TWO, "SPS oben, 2 Klemmen", true, true)),
        ],
        vec![("001".into(), native_row(ROW_ONE, "Kanalzeile", false)), ("002".into(), native_row(ROW_TWO, "Kanalzeile, 2 Klemmen", true))],
        vec![("001".into(), slot_ref())],
    )
}
