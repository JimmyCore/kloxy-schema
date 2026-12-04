//! Vom EWF-Blatt zum Modell (`kxmodel::Sheet`). Die einzige Stelle, an der die Fachlogik ihre Sicht auf ein Blatt aus
//! den Rohzeilen bekommt: Objektarten (`Symb`, `sAns`, `Line` …), Schlüssel (`pt`, `line`, `rect`, `kind`, `sym`) und
//! Gruppen (`SBeg` … `SEnd`) werden hier gelesen, darüber nur noch das Modell.
//!
//! Was EWF ist, bleibt hier (Regel M2, `docs/kloxy-engine-plan.md` 3.6): Symbolart (`KindCode`) und ihre Klasse, Namen der
//! Objektarten (`kind_name`, `field_kind`), Rahmen wie in der Datei und Verweise auf Zeichnungen stehen in der
//! Seitentabelle `Ewf` zu einem Blatt, nicht im Modell. Wer sie braucht, schreibt EWF; Fachlogik fragt `Class` und
//! `Role`.

use crate::doc::{Doc, Obj};
use crate::style::{self, Attr};
use kxmodel::{Align, Class, DevPart, DevText, Device, DeviceId, ElementId, Field, FieldKind, FormItem, FormKind, FreeText, Junction, Pin, Role, Shape, ShapeKind, Sheet, What, Wire};
use std::collections::HashMap;

/// Symbolart in ihren Teilen: `MGer_M` = Rolle `Main`, Familie `Ger`, Kennbuchstabe `M`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct KindCode {
    pub role: Role,
    /// `Ger`, `Kon`, `Kle`, `Kab`, `Abb`, `Mod`, `Zus` …
    pub family: String,
    /// nach dem Unterstrich: `M`, `X`, `K`, `inp`, `nxt` …
    pub letter: String,
    /// die Symbolart, wie sie im Blatt steht (ohne Leerzeichen)
    pub raw: String,
}

impl KindCode {
    pub fn parse(kind: &str) -> KindCode {
        let raw = kind.trim().to_string();
        let mut chars = raw.chars();
        let role = match chars.next() {
            Some('M') => Role::Main,
            Some('m') => Role::Part,
            Some('L') => Role::Linked,
            Some('l') => Role::LinkedPart,
            _ => Role::Other,
        };
        let rest: &str = if role == Role::Other { &raw } else { &raw[1..] };
        let (family, letter) = match rest.split_once('_') {
            Some((f, l)) => (f.to_string(), l.to_string()),
            None => (rest.to_string(), String::new()),
        };
        KindCode { role, family, letter, raw }
    }

    /// Klasse des Geräts.
    pub fn class(&self) -> Class {
        match (self.family.as_str(), self.letter.as_str()) {
            ("Kle", _) => Class::Terminal,
            ("Kab", _) => Class::Cable,
            ("Ger", "F") | ("Kon", "Q") | ("Kon", "F") => Class::Protection,
            ("Kon", "K") => Class::Coil,
            ("Kon", _) => Class::Switch,
            ("Ger", "M") => Class::Field(FieldKind::Motor),
            ("Ger", "B") | ("Ger", "R") => Class::Field(FieldKind::Sensor),
            ("Ger", "Y") => Class::Field(FieldKind::Actuator),
            ("Ger", "E") => Class::Field(FieldKind::Heater),
            ("Ger", _) => Class::Equipment,
            ("Abb", "inp") | ("Abb", "out") => Class::PlcChannel,
            ("Abb", _) => Class::Break,
            ("Mod", _) => Class::PlcModule,
            _ => Class::Other,
        }
    }
}

/// Textart eines Gerätetexts aus seiner Objektart (`sKen` …); `None`, wenn es keiner ist.
pub fn field_from_kind(kind: &str) -> Option<Field> {
    let k = kind.trim();
    if k == "Text" {
        return Some(Field::Label);
    }
    if !(k.len() == 4 && k.starts_with('s')) {
        return None;
    }
    Some(match k {
        "sKen" => Field::Tag,
        "sTyp" => Field::Type,
        "sBez" => Field::Desc,
        "sOrt" => Field::Place,
        "sLge" => Field::Location,
        "sAns" => Field::Pin,
        "sBem" => Field::Note,
        "sQue" => Field::Source,
        "sPnt" => Field::Point,
        other => match other.strip_prefix("sTx").and_then(|n| n.parse::<u8>().ok()) {
            Some(n) => Field::Text(n),
            None => Field::Other(other.to_string()),
        },
    })
}

/// Objektart einer Textart in EWF (`sKen` …), für Schreibwege, die noch Rohzeilen brauchen.
pub fn field_kind(f: &Field) -> String {
    match f {
        Field::Tag => "sKen".into(),
        Field::Type => "sTyp".into(),
        Field::Desc => "sBez".into(),
        Field::Text(n) => format!("sTx{n}"),
        Field::Place => "sOrt".into(),
        Field::Location => "sLge".into(),
        Field::Pin => "sAns".into(),
        Field::Note => "sBem".into(),
        Field::Source => "sQue".into(),
        Field::Point => "sPnt".into(),
        Field::Label => "Text".into(),
        Field::Other(s) => s.clone(),
    }
}

/// Was ein Gerät in EWF zusätzlich hat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EwfDevice {
    /// Symbolart (`MGer_M`)
    pub code: KindCode,
    /// Verweis auf die Zeichnung im Blatt (`Ext n`)
    pub ext: Option<i64>,
    /// Rahmen der Gruppe, wie er in der Datei steht, als x0, y0, x1, y1
    pub bound: Option<kxmodel::Rect>,
}

/// Seitentabelle eines Blatts: was EWF-Schreibwege brauchen, das Modell aber nicht kennt (Regel M2).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ewf {
    devices: HashMap<ElementId, EwfDevice>,
    rects: HashMap<ElementId, [f64; 4]>,
}

impl Ewf {
    /// EWF-Daten eines Geräts (Kennung des Geräts, auch einer gesperrten Gruppe).
    pub fn device(&self, id: ElementId) -> Option<&EwfDevice> {
        self.devices.get(&id)
    }

    /// Symbolart eines Geräts (`MGer_M`), leer, wenn es keine hat.
    pub fn kind(&self, id: ElementId) -> &str {
        self.devices.get(&id).map(|d| d.code.raw.as_str()).unwrap_or("")
    }

    /// Rahmen eines Objekts wie in der Datei: x, y, Breite, Höhe (Texte, Symbole, Formularteile).
    pub fn rect(&self, id: ElementId) -> Option<[f64; 4]> {
        self.rects.get(&id).copied()
    }
}

/// Kennung des Objekts an Platz `pos` der Objektliste. In E1 ist die Kennung der Platz; Etappe E2 gibt jedem Objekt eine
/// feste Kennung, dann ändert sich nur dies hier. Wer zwischen Kennung und Platz umrechnet, ist eine Stelle für E2:
/// `tests/raw_access.rs` zählt sie.
pub fn id(pos: usize) -> ElementId {
    ElementId::from_u32(pos as u32)
}

/// Platz eines Elements in der Objektliste des Blatts (Gegenstück zu `id`).
pub fn pos(id: ElementId) -> usize {
    id.as_u32() as usize
}

/// Umrechnung zwischen Handle (Listenplatz, wie ihn Werkzeuge, Auswahl und Oberfläche führen) und Kennung: `h.eid()`,
/// `id.slot()`. Nur in E1, solange die Werkzeuge Listenplätze führen; jede Stelle ist eine für E2 (`tests/raw_access.rs`
/// zählt sie).
pub trait Slot: Copy {
    /// Kennung des Elements
    fn eid(self) -> ElementId;
    /// Platz in der Objektliste des Blatts
    fn slot(self) -> usize;
}

impl Slot for usize {
    fn eid(self) -> ElementId {
        id(self)
    }
    fn slot(self) -> usize {
        self
    }
}

impl Slot for ElementId {
    fn eid(self) -> ElementId {
        self
    }
    fn slot(self) -> usize {
        pos(self)
    }
}

/// Umrechnung zwischen Symboldatensatz der Projektdatenbank und Gerät: `sym.dev()`, `device.sym()`. Wie `Slot` eine
/// Stelle am Rand zum Format, gezählt in `tests/raw_access.rs`.
pub trait Sym: Copy {
    /// Gerät
    fn dev(self) -> DeviceId;
    /// Symboldatensatz
    fn sym(self) -> i64;
}

impl Sym for i64 {
    fn dev(self) -> DeviceId {
        device_id(self)
    }
    fn sym(self) -> i64 {
        self
    }
}

impl Sym for DeviceId {
    fn dev(self) -> DeviceId {
        self
    }
    fn sym(self) -> i64 {
        sym(self)
    }
}

/// Gerät zum Symboldatensatz `sym` der Projektdatenbank.
pub fn device_id(sym: i64) -> DeviceId {
    DeviceId::from_i64(sym)
}

/// Symboldatensatz eines Geräts (Gegenstück zu `device_id`).
pub fn sym(device: DeviceId) -> i64 {
    device.as_i64()
}

fn pt(o: &Obj) -> Option<[f64; 2]> {
    o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])
}

fn font(o: &Obj) -> String {
    o.style.get(Attr::Tfont).unwrap_or("").trim().to_string()
}

fn rect4(o: &Obj) -> Option<[f64; 4]> {
    o.raw_nums("rect").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]])
}

fn align(o: &Obj) -> Option<Align> {
    match o.raw_int("tjust")? {
        0 => Some(Align::Left),
        1 => Some(Align::Center),
        2 => Some(Align::Right),
        _ => None,
    }
}

fn dev_text(o: &Obj, obj: usize, field: Field, text: String) -> DevText {
    DevText { id: id(obj), field, text, size: o.style.tsize(), bold: o.style.tface() & 1 == 1, font: font(o), device: o.raw_int("sym").map(device_id), align: align(o) }
}

fn device(doc: &Doc, first: usize, last: usize, ewf: &mut Ewf) -> Option<Device> {
    let objs = &doc.objects[first..=last];
    let symbol = (first..=last).find(|i| style::base_kind(&doc.objects[*i].raw_kind()) == "Symb")?;
    let sy = &doc.objects[symbol];
    let code = KindCode::parse(&sy.raw_get("kind").unwrap_or_default());
    let at = pt(sy)?;
    let bound = objs[0].raw_nums("bound").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[0] + v[2], v[1] + v[3]]);
    let mut pins = Vec::new();
    let mut texts = Vec::new();
    let mut bbox: Option<kxmodel::Rect> = None;
    for (k, o) in objs.iter().enumerate() {
        let obj = first + k;
        let kind = o.raw_kind();
        if !matches!(style::base_kind(&kind), "SBeg" | "SEnd") {
            if let Some(b) = o.bbox() {
                bbox = Some(match bbox {
                    None => b,
                    Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
                });
            }
        }
        // Gerätetexte (`sKen` …); ein gewöhnlicher Text im Symbol zählt als eigene Art (`Field::Label`)
        let Some(field) = field_from_kind(style::base_kind(&kind)) else { continue };
        let text = o.text().unwrap_or_default();
        if field == Field::Pin {
            if let Some(p) = pt(o) {
                pins.push(Pin { id: id(obj), name: text.trim().to_string(), at: p });
            }
        }
        texts.push(dev_text(o, obj, field, text));
    }
    let symbol_name = sy.raw_get("symbol").map(|s| s.trim().to_string()).unwrap_or_default();
    let article = sy.raw_get("typ").map(|s| s.trim().to_string()).unwrap_or_default();
    let (class, role) = (code.class(), code.role);
    ewf.devices.insert(id(first), EwfDevice { code, ext: sy.raw_int("ext"), bound });
    Some(Device {
        id: id(first),
        members: (first..=last).map(id).collect(),
        symbol: id(symbol),
        symbol_name,
        article,
        class,
        role,
        at,
        bbox,
        device: sy.raw_int("sym").map(device_id),
        master: sy.raw_int("ref").filter(|r| *r > 0).map(device_id),
        pins,
        texts,
    })
}

/// Das Modell eines Blatts. Geräte sind die offenen Symbolgruppen; gesperrte Gruppen und Objekte gehören zum Formular.
pub fn sheet(doc: &Doc) -> Sheet {
    read(doc).0
}

/// Die EWF-Seitentabelle eines Blatts (Symbolarten, Rahmen wie in der Datei, Verweise auf Zeichnungen).
pub fn ewf(doc: &Doc) -> Ewf {
    read(doc).1
}

/// Modell und EWF-Seitentabelle eines Blatts in einem Durchgang.
pub fn read(doc: &Doc) -> (Sheet, Ewf) {
    let mut ewf = Ewf::default();
    for (i, o) in doc.objects.iter().enumerate() {
        if let Some(r) = rect4(o) {
            ewf.rects.insert(id(i), r);
        }
    }
    let mut s = Sheet { header: doc.header(), what: vec![What::Other; doc.objects.len()], ..Default::default() };
    let mut in_group = vec![false; doc.objects.len()];
    for (a, b) in doc.all_groups() {
        for g in in_group.iter_mut().take(b + 1).skip(a) {
            *g = true;
        }
        if doc.objects[a].is_locked() {
            // gesperrte Symbolgruppe: Formular, aber als Gerät lesbar (z. B. Kanalzeilen einer SPS-Karte)
            if let Some(d) = device(doc, a, b, &mut ewf) {
                s.locked_devices.push(d);
            }
            continue;
        }
        if let Some(d) = device(doc, a, b, &mut ewf) {
            let dev = s.devices.len();
            for i in a..=b {
                let part = if id(i) == d.symbol {
                    DevPart::Symbol
                } else if let Some(t) = d.texts.iter().find(|t| t.id == id(i)) {
                    DevPart::Text(t.field.clone())
                } else if i == a || i == b {
                    DevPart::Frame
                } else {
                    DevPart::Other
                };
                s.what[i] = What::Device { dev, part };
            }
            s.devices.push(d);
        }
    }
    for (i, o) in doc.objects.iter().enumerate() {
        if o.is_locked() {
            s.what[i] = What::Form;
            s.form.push(id(i));
            if let Some(b) = o.bbox() {
                s.form_boxes.push(b);
            }
            let kind = o.raw_kind();
            let fk = if kind.starts_with("Feld") {
                FormKind::Field(o.raw_get("kind").unwrap_or_default().trim().to_string())
            } else if kind.starts_with("Logo") {
                FormKind::Logo
            } else {
                FormKind::Other
            };
            s.form_items.push(FormItem { id: id(i), kind: fk, text: o.text() });
            continue;
        }
        if in_group[i] {
            continue;
        }
        let kind = o.raw_kind();
        match style::base_kind(&kind) {
            "Line" => {
                let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) else { continue };
                if kind.ends_with("_arr") {
                    // Pfeil (Grafik, z. B. Richtung im Prinzipschema): weder Leitung noch Linie zum Anschliessen
                    s.what[i] = What::Shape(s.shapes.len());
                    s.shapes.push(Shape { id: id(i), kind: ShapeKind::Arrow, bbox: o.bbox(), ends: Some(([v[0], v[1]], [v[2], v[3]])) });
                } else if crate::session::nets::is_wire(o) {
                    s.what[i] = What::Wire(s.wires.len());
                    s.wires.push(Wire { id: id(i), a: [v[0], v[1]], b: [v[2], v[3]], width: o.style.lsize() });
                } else {
                    s.what[i] = What::Line(s.shapes.len());
                    s.shapes.push(Shape { id: id(i), kind: ShapeKind::Line, bbox: o.bbox(), ends: Some(([v[0], v[1]], [v[2], v[3]])) });
                }
            }
            t @ ("List" | "Work") => {
                s.what[i] = What::Table;
                s.tables.push(id(i));
                if t == "Work" {
                    s.works.push(id(i));
                }
            }
            "Point" => {
                if let Some(p) = pt(o) {
                    s.what[i] = What::Junction(s.junctions.len());
                    s.junctions.push(Junction { id: id(i), at: p });
                }
            }
            "Text" => {
                let (Some(t), Some(r)) = (o.text(), o.raw_nums("rect").filter(|v| v.len() >= 2)) else { continue };
                s.what[i] = What::Text(s.texts.len());
                s.texts.push(FreeText {
                    id: id(i),
                    text: t,
                    at: [r[0], r[1]],
                    size: o.style.tsize(),
                    bold: o.style.tface() & 1 == 1,
                    font: font(o),
                    device: o.raw_int("sym").filter(|x| *x > 0).map(device_id),
                });
            }
            k if field_from_kind(k).is_some() => {
                // ein Gerätetext ohne Gruppe
                let field = field_from_kind(k).unwrap_or(Field::Other(k.to_string()));
                s.what[i] = What::Loose(s.loose_texts.len());
                s.loose_texts.push(dev_text(o, i, field, o.text().unwrap_or_default()));
            }
            k @ ("Rect" | "RRect" | "Oval" | "Poly" | "Arc") => {
                let kind = match k {
                    "Rect" => ShapeKind::Rect,
                    "RRect" => ShapeKind::RoundRect,
                    "Oval" => ShapeKind::Oval,
                    "Poly" => ShapeKind::Poly,
                    _ => ShapeKind::Arc,
                };
                s.what[i] = What::Shape(s.shapes.len());
                s.shapes.push(Shape { id: id(i), kind, bbox: o.bbox(), ends: None });
            }
            _ => {}
        }
    }
    (s, ewf)
}

/// Name der Objektart in EWF, gleich bleibend über Lesen und Schreiben (für Trefferlisten, Sprungmarken und die
/// Werkzeuge der KI): `Symb`, `SBeg`, `SEnd`, die Textart eines Geräts (`sKen` …), `Line`, `Point`, `Text`, `Feld`,
/// `Logo`, `Form` …
pub fn kind_name(m: &Sheet, id: ElementId) -> String {
    match m.what(id) {
        What::Form => match m.form_items.iter().find(|f| f.id == id).map(|f| &f.kind) {
            Some(FormKind::Field(_)) => "Feld".into(),
            Some(FormKind::Logo) => "Logo".into(),
            _ => "Form".into(),
        },
        What::Device { dev, part } => match part {
            DevPart::Symbol => "Symb".into(),
            DevPart::Text(f) => field_kind(f),
            DevPart::Frame if m.devices.get(*dev).is_some_and(|d| d.last() == id) => "SEnd".into(),
            DevPart::Frame => "SBeg".into(),
            DevPart::Other => "Teil".into(),
        },
        What::Wire(_) | What::Line(_) => "Line".into(),
        What::Junction(_) => "Point".into(),
        What::Text(_) => "Text".into(),
        What::Loose(i) => m.loose_texts.get(*i).map(|t| field_kind(&t.field)).unwrap_or_default(),
        What::Shape(i) => match m.shapes.get(*i).map(|s| &s.kind) {
            Some(ShapeKind::Rect) => "Rect".into(),
            Some(ShapeKind::RoundRect) => "RRect".into(),
            Some(ShapeKind::Oval) => "Oval".into(),
            Some(ShapeKind::Poly) => "Poly".into(),
            Some(ShapeKind::Arc) => "Arc".into(),
            Some(ShapeKind::Arrow) => "Line_arr".into(),
            _ => "Shape".into(),
        },
        What::Table => "List".into(),
        What::Other => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::FieldKind;

    fn sample(page: i64) -> Option<Doc> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        let mut s = crate::session::Session::open(&p).ok()?;
        s.ensure_loaded(page).ok()?;
        s.doc(page).cloned()
    }

    #[test]
    fn the_model_of_a_sheet_matches_its_raw_lines() {
        let doc = sample(102).expect("Beispielprojekt Mehrzweckhalle Nord, Blatt 102");
        let m = sheet(&doc);
        // jede offene Symbolgruppe ist ein Gerät
        assert_eq!(m.devices.len(), doc.groups().len());
        // Leistungsteil: drei Motoren, drei Motorschutzschalter, eine Klemmenreihe mit zwölf Klemmen
        assert_eq!(m.field_devices().filter(|d| d.class == Class::Field(FieldKind::Motor)).count(), 3);
        assert_eq!(m.of_class(Class::Protection).count(), 3);
        assert_eq!(m.terminal_rows(), vec![(730.0, vec![380.0, 400.0, 420.0, 440.0, 780.0, 800.0, 820.0, 840.0, 1180.0, 1200.0, 1220.0, 1240.0])]);
        let q = m.devices.iter().find(|d| d.tag() == "-102Q2").expect("Motorschutz -102Q2");
        let x = ewf(&doc);
        assert_eq!((q.at, x.kind(q.id), q.role), ([400.0, 860.0], "MKon_Q", Role::Main));
        assert_eq!(x.rect(q.symbol), rect4(&doc.objects[pos(q.symbol)]));
        assert!(q.pins.len() >= 6 && q.device.is_some(), "{q:?}");
        // die Schienen sind Leitungen, Formular und Leitungen getrennt
        assert!(m.wires.iter().filter(|w| w.horizontal() && (w.a[1] - 1000.0).abs() < 0.5).count() >= 1);
        assert!(!m.form.is_empty() && m.form.iter().all(|i| doc.objects[pos(*i)].is_locked()));
        assert!(m.has(id(doc.objects.len() - 1)) && !m.has(id(doc.objects.len())));
        // nichts doppelt: jedes Objekt höchstens in einem Element
        let mut seen = vec![0u8; doc.objects.len()];
        for i in m.devices.iter().flat_map(|d| d.members.iter().copied()) {
            seen[pos(i)] += 1;
        }
        for i in m.wires.iter().map(|w| w.id).chain(m.junctions.iter().map(|j| j.id)).chain(m.texts.iter().map(|t| t.id)).chain(m.shapes.iter().map(|s| s.id)).chain(m.form.iter().copied()) {
            seen[pos(i)] += 1;
        }
        assert!(seen.iter().all(|n| *n <= 1));
        // je Objekt, was es ist, passend zu den Listen
        assert_eq!(m.what.len(), doc.objects.len());
        for w in &m.wires {
            assert_eq!(m.what(w.id), &What::Wire(m.wires.iter().position(|x| x.id == w.id).unwrap()));
        }
        for (k, d) in m.devices.iter().enumerate() {
            assert!(matches!(m.what(d.symbol), What::Device { dev, part: DevPart::Symbol } if *dev == k));
            assert_eq!(m.device_of(d.id).map(|x| x.id), Some(d.id));
        }
        assert!(m.form.iter().all(|i| m.what(*i) == &What::Form));
        assert_eq!(m.lines().len(), m.wires.len() + m.shapes.iter().filter(|s| s.kind == ShapeKind::Line).count());
    }

    #[test]
    fn pins_and_texts_keep_names_and_fonts() {
        let doc = sample(104).expect("Beispielprojekt Mehrzweckhalle Nord, Blatt 104");
        let m = sheet(&doc);
        let sensors: Vec<&Device> = m.field_devices().filter(|d| d.class == Class::Field(FieldKind::Sensor)).collect();
        assert_eq!(sensors.len(), 2);
        assert!(sensors.iter().all(|d| d.at[1] == 704.0 && d.pins.len() >= 2));
        // die Klemmen tragen ihre Nummer als Anschluss
        let numbers: Vec<String> = m.of_class(Class::Terminal).filter_map(|d| d.pins.first().map(|p| p.name.clone())).collect();
        assert!(numbers.iter().all(|n| !n.is_empty()), "{numbers:?}");
        assert!(m.devices.iter().flat_map(|d| d.texts.iter()).all(|t| t.size > 0.0));
    }

    #[test]
    fn symbol_kinds_become_classes() {
        let c = |k: &str| KindCode::parse(k).class();
        assert_eq!(c("MKle_X"), Class::Terminal);
        assert_eq!(c("mKle_X"), Class::Terminal);
        assert_eq!(c("MKab_W"), Class::Cable);
        assert_eq!(c(" MGer_M "), Class::Field(FieldKind::Motor));
        assert_eq!(c("MGer_R"), Class::Field(FieldKind::Sensor));
        assert_eq!(c("MGer_B"), Class::Field(FieldKind::Sensor));
        assert_eq!(c("MGer_Y"), Class::Field(FieldKind::Actuator));
        assert_eq!(c("MGer_E"), Class::Field(FieldKind::Heater));
        assert_eq!(c("MGer_F"), Class::Protection);
        assert_eq!(c("mGer_F"), Class::Protection);
        assert_eq!(c("MKon_Q"), Class::Protection);
        assert_eq!(c("MKon_K"), Class::Coil);
        assert_eq!(c("LKon_NS"), Class::Switch);
        assert_eq!(c("LAbb_inp"), Class::PlcChannel);
        assert_eq!(c("lAbb_nxt"), Class::Break);
        assert_eq!(c("MMod_D"), Class::PlcModule);
        assert_eq!(c("LGer"), Class::Equipment);
        assert_eq!(c("MGer_T"), Class::Equipment);
        assert_eq!(c("MZus"), Class::Other);
        let k = KindCode::parse("mKab_W");
        assert_eq!((k.role, k.family.as_str(), k.letter.as_str(), k.role.is_part()), (Role::Part, "Kab", "W", true));
    }

    #[test]
    fn device_texts_have_a_field() {
        assert_eq!(field_from_kind("sKen"), Some(Field::Tag));
        assert_eq!(field_from_kind("sTx2"), Some(Field::Text(2)));
        assert_eq!(field_from_kind("sTx4"), Some(Field::Text(4)));
        assert_eq!(field_from_kind("sXyz"), Some(Field::Other("sXyz".into())));
        assert_eq!(field_from_kind("Text"), Some(Field::Label));
        assert_eq!(field_from_kind("Symb"), None);
        for f in ["sKen", "sTyp", "sBez", "sTx1", "sTx4", "sOrt", "sLge", "sAns", "sBem", "sQue", "sPnt", "Text"] {
            assert_eq!(field_kind(&field_from_kind(f).unwrap()), f);
        }
    }
}
