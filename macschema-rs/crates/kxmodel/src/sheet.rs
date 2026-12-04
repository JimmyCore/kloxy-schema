//! Ein Blatt als Modell: Geräte, Leitungen, Verbindungspunkte, freie Texte, Grafik, Formular.
//!
//! Jedes Element nennt die Objekte, aus denen es in der Datei besteht (`obj`, `first..=last`). Das sind heute noch
//! Listenplätze (die „Handles“ der Werkzeuge); feste Kennungen kommen mit Etappe E2.

use crate::{Class, Field, KindCode, PageHeader, Rect, P};

/// Anschluss eines Geräts.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub obj: usize,
    /// Anschlussbezeichnung (`13`, `L1`, `PE`; bei Klemmen die Klemmennummer)
    pub name: String,
    pub at: P,
}

/// Text eines Geräts (Kennzeichen, Typ, Anschluss …) mit seiner Schrift.
#[derive(Clone, Debug, PartialEq)]
pub struct DevText {
    pub obj: usize,
    pub field: Field,
    pub text: String,
    pub size: f64,
    pub bold: bool,
    pub font: String,
    /// Verweis in die Projektdatenbank (derselbe wie beim Symbol des Geräts)
    pub sym: Option<i64>,
    /// Rahmen wie in der Datei: x, y, Breite, Höhe
    pub rect: Option<[f64; 4]>,
    /// Ausrichtung (`tjust`: 0 links, 1 Mitte, 2 rechts …), wenn angegeben
    pub just: Option<i64>,
}

/// Ein Gerät auf dem Blatt (eine Symbolgruppe).
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// erstes und letztes Objekt der Gruppe; `first` ist das Handle des Geräts
    pub first: usize,
    pub last: usize,
    /// das Objekt des Symbols selbst
    pub symbol: usize,
    /// Name des Symbols in der Bibliothek (EWF `symbol`), leer wenn keiner steht
    pub name: String,
    /// Typ / Artikel am Symbol (EWF `typ`), leer wenn keiner steht
    pub typ: String,
    pub code: KindCode,
    pub class: Class,
    /// Einfügepunkt
    pub at: P,
    /// Rahmen der Gruppe, wie er in der Datei steht (x0, y0, x1, y1)
    pub bound: Option<Rect>,
    /// Rahmen des Symbols wie in der Datei: x, y, Breite, Höhe
    pub rect: Option<[f64; 4]>,
    /// Umriss aus allen Teilen des Geräts (Symbol, Texte, Anschlüsse), x0, y0, x1, y1
    pub bbox: Option<Rect>,
    /// Verweis in die Projektdatenbank (Symboldatensatz)
    pub sym: Option<i64>,
    /// Verweis auf die Zeichnung im Blatt (`Ext n`)
    pub ext: Option<i64>,
    /// Teilsymbol: Verweis auf das Hauptsymbol (EWF `ref` > 0), z. B. ein Kontakt auf seine Spule
    pub master: Option<i64>,
    pub pins: Vec<Pin>,
    pub texts: Vec<DevText>,
}

impl Device {
    /// Text einer Art (der erste, wenn es mehrere gibt).
    pub fn text(&self, field: &Field) -> Option<&DevText> {
        self.texts.iter().find(|t| &t.field == field)
    }

    /// Kennzeichen, eine Zeile, ohne Rand; leer, wenn das Gerät keines zeigt (Teilsymbole).
    pub fn tag(&self) -> String {
        self.text(&Field::Tag).map(|t| t.text.trim().replace('\n', " ")).unwrap_or_default()
    }

    /// Gehört das Objekt zu diesem Gerät?
    pub fn contains(&self, obj: usize) -> bool {
        (self.first..=self.last).contains(&obj)
    }

    /// Anschluss nach Namen.
    pub fn pin(&self, name: &str) -> Option<&Pin> {
        self.pins.iter().find(|p| p.name.trim() == name)
    }
}

/// Elektrische Leitung (ein gerades Stück).
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub obj: usize,
    pub a: P,
    pub b: P,
    /// Strichstärke in pt
    pub width: f64,
}

impl Wire {
    pub fn horizontal(&self) -> bool {
        (self.a[1] - self.b[1]).abs() < 0.01
    }
    pub fn vertical(&self) -> bool {
        (self.a[0] - self.b[0]).abs() < 0.01
    }
    /// Endet die Leitung in `p`?
    pub fn ends_at(&self, p: P) -> bool {
        crate::same(self.a, p) || crate::same(self.b, p)
    }
    /// Kleinstes und grösstes x.
    pub fn x_span(&self) -> (f64, f64) {
        (self.a[0].min(self.b[0]), self.a[0].max(self.b[0]))
    }
}

/// Verbindungspunkt (Abzweig).
#[derive(Clone, Debug, PartialEq)]
pub struct Junction {
    pub obj: usize,
    pub at: P,
}

/// Freier Text (nicht Teil eines Geräts, nicht Formular).
#[derive(Clone, Debug, PartialEq)]
pub struct FreeText {
    pub obj: usize,
    pub text: String,
    /// Ecke des Textrahmens
    pub at: P,
    pub size: f64,
    pub bold: bool,
    pub font: String,
    /// Verweis auf ein Gerät, wenn der Text zu einem gehört (Beschriftung im Prinzipschema)
    pub sym: Option<i64>,
    /// Rahmen wie in der Datei: x, y, Breite, Höhe
    pub rect: Option<[f64; 4]>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShapeKind {
    /// Linie, die keine Leitung ist (dünn oder gestrichelt)
    Line,
    /// Pfeil (`Line_arr`): Grafik, keine Leitung, nicht zum Anschliessen
    Arrow,
    Rect,
    /// Rechteck mit runden Ecken (`RRect`)
    RoundRect,
    Oval,
    Poly,
    Arc,
    Other(String),
}

/// Grafik ohne elektrische Bedeutung.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub obj: usize,
    pub kind: ShapeKind,
    pub bbox: Option<Rect>,
    /// Anfang und Ende, bei einer Linie
    pub ends: Option<(P, P)>,
}

/// Art eines Formularteils.
#[derive(Clone, Debug, PartialEq)]
pub enum FormKind {
    /// Datenfeld mit seiner Kennung (Projektname, Blattnummer …); leer bei freien Feldern
    Field(String),
    /// Firmenlogo
    Logo,
    Other,
}

/// Ein Teil des Formulars (Rahmen, Schriftfeld), gesperrt.
#[derive(Clone, Debug, PartialEq)]
pub struct FormItem {
    pub obj: usize,
    pub kind: FormKind,
    /// Rahmen wie in der Datei: x, y, Breite, Höhe
    pub rect: Option<[f64; 4]>,
    pub text: Option<String>,
}

/// Welcher Teil eines Geräts ein Objekt ist.
#[derive(Clone, Debug, PartialEq)]
pub enum DevPart {
    /// Anfang oder Ende der Gruppe
    Frame,
    /// das Symbol selbst
    Symbol,
    /// ein Text des Geräts (auch ein Anschluss: `Field::Pin`)
    Text(Field),
    Other,
}

/// Was ein Objekt der Datei im Modell ist (`Sheet::what`).
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Teil des Formulars (gesperrt)
    Form,
    /// Teil eines Geräts: Platz in `devices` und welcher Teil
    Device {
        dev: usize,
        part: DevPart,
    },
    /// Leitung: Platz in `wires`
    Wire(usize),
    /// dünne Linie: Platz in `shapes`
    Line(usize),
    /// Verbindungspunkt: Platz in `junctions`
    Junction(usize),
    /// freier Text: Platz in `texts`
    Text(usize),
    /// Gerätetext ausserhalb einer Gruppe: Platz in `loose_texts`
    Loose(usize),
    /// andere Grafik: Platz in `shapes`
    Shape(usize),
    /// Listen- oder Arbeitsfeld
    Table,
    Other,
}

/// Ein Blatt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub header: PageHeader,
    pub devices: Vec<Device>,
    /// gesperrte Symbolgruppen: gehören zum Formular (`form`), lassen sich aber wie Geräte lesen, z. B. die Kanalzeilen
    /// einer SPS-Karte, die mit der Karte gesperrt sind
    pub locked_devices: Vec<Device>,
    pub wires: Vec<Wire>,
    pub junctions: Vec<Junction>,
    pub texts: Vec<FreeText>,
    pub shapes: Vec<Shape>,
    /// Objekte des Formulars (Rahmen, Schriftfeld): gesperrt, nie Teil eines Vorschlags
    pub form: Vec<usize>,
    /// Listen- und Arbeitsfelder (Klemmenplan, Stückliste …): das Blatt ist ein Listenblatt
    pub tables: Vec<usize>,
    /// davon die Arbeitsfelder (Schaltschrank-Ansicht)
    pub works: Vec<usize>,
    /// Formularteile mit ihrer Art (alle gesperrten Objekte, wie `form`)
    pub form_items: Vec<FormItem>,
    /// Gerätetexte ausserhalb einer Gruppe (selten, z. B. ein Kennzeichen, das allein steht)
    pub loose_texts: Vec<DevText>,
    /// Umrisse der Formularteile (je Objekt mit Umriss, in derselben Reihenfolge wie die Objekte)
    pub form_boxes: Vec<Rect>,
    /// Zahl der Objekte in der Datei (für „neu seit Objekt n“)
    pub objects: usize,
    /// je Objekt der Datei, was es im Modell ist
    pub what: Vec<What>,
}

impl Sheet {
    /// Was Objekt `obj` ist; `What::Other` für eine Nummer, die es nicht gibt.
    pub fn what(&self, obj: usize) -> &What {
        self.what.get(obj).unwrap_or(&What::Other)
    }

    /// Das Gerät, zu dem ein Objekt gehört.
    pub fn device_of(&self, obj: usize) -> Option<&Device> {
        // ein von Hand gebautes Blatt (Tests) hat keine Zuordnung je Objekt: dann über die Bereiche der Geräte
        if self.what.is_empty() {
            return self.devices.iter().find(|d| d.contains(obj));
        }
        match self.what(obj) {
            What::Device { dev, .. } => self.devices.get(*dev),
            _ => None,
        }
    }

    /// Ist das Objekt eine Leitung oder eine dünne Linie (nicht Formular, nicht in einem Gerät)?
    pub fn is_line(&self, obj: usize) -> bool {
        matches!(self.what(obj), What::Wire(_) | What::Line(_))
    }

    /// Name der Objektart, gleich bleibend über Lesen und Schreiben (für Trefferlisten und Sprungmarken):
    /// `Symb`, `SBeg`, `SEnd`, die Textart eines Geräts (`sKen` …), `Line`, `Point`, `Text`, `Feld`, `Logo`, `Form` …
    pub fn kind_name(&self, obj: usize) -> String {
        match self.what(obj) {
            What::Form => match self.form_items.iter().find(|f| f.obj == obj).map(|f| &f.kind) {
                Some(FormKind::Field(_)) => "Feld".into(),
                Some(FormKind::Logo) => "Logo".into(),
                _ => "Form".into(),
            },
            What::Device { dev, part } => match part {
                DevPart::Symbol => "Symb".into(),
                DevPart::Text(f) => f.code(),
                DevPart::Frame if self.devices.get(*dev).is_some_and(|d| d.last == obj) => "SEnd".into(),
                DevPart::Frame => "SBeg".into(),
                DevPart::Other => "Teil".into(),
            },
            What::Wire(_) | What::Line(_) => "Line".into(),
            What::Junction(_) => "Point".into(),
            What::Text(_) => "Text".into(),
            What::Loose(i) => self.loose_texts.get(*i).map(|t| t.field.code()).unwrap_or_default(),
            What::Shape(i) => match self.shapes.get(*i).map(|s| &s.kind) {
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

    /// Das Gerät mit diesem Verweis (sein Symbol trägt `sym`).
    pub fn device_by_sym(&self, sym: i64) -> Option<&Device> {
        self.devices.iter().find(|d| d.sym == Some(sym))
    }

    /// Alle Gerätetexte mit diesem Verweis: die des Geräts und lose, die ihn tragen.
    pub fn texts_of_sym(&self, sym: i64) -> impl Iterator<Item = &DevText> {
        self.dev_texts().filter(move |t| t.sym == Some(sym))
    }

    /// Alle Gerätetexte des Blatts: die der Geräte, dann die losen.
    pub fn dev_texts(&self) -> impl Iterator<Item = &DevText> {
        self.devices.iter().flat_map(|d| d.texts.iter()).chain(self.loose_texts.iter())
    }

    /// Textart eines Gerätetexts (im Gerät oder lose); `None` für alles andere.
    pub fn field_of(&self, obj: usize) -> Option<&Field> {
        match self.what(obj) {
            What::Device { part: DevPart::Text(f), .. } => Some(f),
            What::Loose(i) => self.loose_texts.get(*i).map(|t| &t.field),
            _ => None,
        }
    }

    /// Gerät oder gesperrte Symbolgruppe, zu der ein Objekt gehört.
    pub fn group_of(&self, obj: usize) -> Option<&Device> {
        self.device_of(obj).or_else(|| self.locked_devices.iter().find(|d| d.contains(obj)))
    }

    /// Gerät oder gesperrte Symbolgruppe mit diesem Verweis.
    pub fn group_by_sym(&self, sym: i64) -> Option<&Device> {
        self.device_by_sym(sym).or_else(|| self.locked_devices.iter().find(|d| d.sym == Some(sym)))
    }

    /// Verweis (`sym`) des ersten Geräts, zu dem eines der Objekte gehört.
    pub fn sym_of(&self, objs: impl IntoIterator<Item = usize>) -> Option<i64> {
        objs.into_iter().find_map(|i| self.device_of(i)).and_then(|d| d.sym)
    }

    /// Teile eines Verweises auf dem Blatt: das erste Objekt je Textart und die Anschlüsse in Reihenfolge.
    pub fn parts_of_sym(&self, sym: i64) -> (std::collections::HashMap<Field, usize>, Vec<usize>) {
        let mut f = std::collections::HashMap::new();
        let mut pins = Vec::new();
        let mut all: Vec<&DevText> = self.texts_of_sym(sym).collect();
        all.sort_by_key(|t| t.obj);
        for t in all {
            if t.field == Field::Pin {
                pins.push(t.obj);
            } else {
                f.entry(t.field.clone()).or_insert(t.obj);
            }
        }
        (f, pins)
    }

    /// Ein Anschluss: der Pin selbst (Objekt eines `sAns`).
    pub fn pin_at_obj(&self, obj: usize) -> Option<&Pin> {
        self.device_of(obj).and_then(|d| d.pins.iter().find(|p| p.obj == obj))
    }

    /// Ist das Objekt ein freier Text (nicht Formular, nicht in einem Gerät)?
    pub fn is_free_text(&self, obj: usize) -> bool {
        matches!(self.what(obj), What::Text(_))
    }

    /// Anfang und Ende einer Leitung oder dünnen Linie.
    pub fn line_ends(&self, obj: usize) -> Option<(P, P)> {
        match self.what(obj) {
            What::Wire(i) => self.wires.get(*i).map(|w| (w.a, w.b)),
            What::Line(i) => self.shapes.get(*i).and_then(|s| s.ends),
            _ => None,
        }
    }

    /// Alle Linien (Leitungen und dünne Linien) mit Objekt und Enden, in der Reihenfolge der Datei.
    pub fn lines(&self) -> Vec<(usize, P, P)> {
        let mut v: Vec<(usize, P, P)> = self.wires.iter().map(|w| (w.obj, w.a, w.b)).collect();
        v.extend(self.shapes.iter().filter(|s| s.kind == ShapeKind::Line).filter_map(|s| s.ends.map(|(a, b)| (s.obj, a, b))));
        v.sort_by_key(|l| l.0);
        v
    }

    /// Geräte einer Klasse.
    pub fn of_class(&self, class: Class) -> impl Iterator<Item = &Device> {
        self.devices.iter().filter(move |d| d.class == class)
    }

    /// Feldgeräte.
    pub fn field_devices(&self) -> impl Iterator<Item = &Device> {
        self.devices.iter().filter(|d| d.class.is_field())
    }

    /// Klemmenreihen: Höhe und x-Lagen der Klemmen (Einfügepunkte), von oben nach unten, je Reihe von links nach rechts.
    pub fn terminal_rows(&self) -> Vec<(f64, Vec<f64>)> {
        let mut rows: Vec<(f64, Vec<f64>)> = Vec::new();
        for d in self.of_class(Class::Terminal) {
            match rows.iter_mut().find(|r| (r.0 - d.at[1]).abs() < 0.5) {
                Some(r) => r.1.push(d.at[0]),
                None => rows.push((d.at[1], vec![d.at[0]])),
            }
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        for r in rows.iter_mut() {
            r.1.sort_by(f64::total_cmp);
        }
        rows
    }

    /// Alle Anschlüsse mit ihrem Gerät.
    pub fn pins(&self) -> impl Iterator<Item = (&Device, &Pin)> {
        self.devices.iter().flat_map(|d| d.pins.iter().map(move |p| (d, p)))
    }

    /// Ist `obj` ein Teil des Formulars?
    pub fn is_form(&self, obj: usize) -> bool {
        self.form.binary_search(&obj).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FieldKind;

    fn dev(first: usize, kind: &str, at: P) -> Device {
        let code = KindCode::parse(kind);
        Device {
            first,
            last: first + 2,
            symbol: first + 1,
            name: String::new(),
            typ: String::new(),
            class: Class::of(&code),
            code,
            at,
            bound: None,
            rect: None,
            bbox: None,
            sym: None,
            ext: None,
            master: None,
            pins: vec![],
            texts: vec![],
        }
    }

    #[test]
    fn terminal_rows_and_queries() {
        let mut s =
            Sheet { devices: vec![dev(0, "MKle_X", [120.0, 434.0]), dev(3, "mKle_X", [100.0, 434.0]), dev(6, "mKle_X", [400.0, 830.0]), dev(9, "MGer_M", [100.0, 274.0])], ..Default::default() };
        s.devices[0].texts.push(DevText { obj: 1, field: Field::Tag, text: " -X1\n".into(), size: 12.0, bold: false, font: String::new(), sym: None, rect: None, just: None });
        assert_eq!(s.terminal_rows(), vec![(830.0, vec![400.0]), (434.0, vec![100.0, 120.0])]);
        assert_eq!(s.device_of(4).map(|d| d.first), Some(3));
        assert_eq!(s.devices[0].tag(), "-X1");
        assert_eq!(s.field_devices().count(), 1);
        assert_eq!(s.devices[3].class, Class::Field(FieldKind::Motor));
        let w = Wire { obj: 20, a: [100.0, 434.0], b: [100.0, 274.0], width: 1.0 };
        assert!(w.vertical() && !w.horizontal() && w.ends_at([100.0, 274.0]));
    }

    fn text(obj: usize, field: Field, sym: i64) -> DevText {
        DevText { obj, field, text: String::new(), size: 10.0, bold: false, font: String::new(), sym: Some(sym), rect: None, just: None }
    }

    #[test]
    fn locked_groups_and_parts_of_a_reference() {
        let mut card = dev(0, "MMod_D", [100.0, 500.0]);
        card.sym = Some(7);
        card.texts = vec![text(2, Field::Text(4), 7), text(1, Field::Tag, 7), text(2, Field::Pin, 7)];
        let mut row = dev(10, "lMod_E", [140.0, 480.0]);
        row.sym = Some(8);
        let s = Sheet { devices: vec![card], locked_devices: vec![row], loose_texts: vec![text(20, Field::Desc, 7), text(21, Field::Pin, 7)], ..Default::default() };
        // gesperrte Gruppe: kein Gerät, aber als Gruppe lesbar
        assert!(s.device_of(11).is_none() && s.device_by_sym(8).is_none());
        assert_eq!(s.group_of(11).and_then(|d| d.sym), Some(8));
        assert_eq!(s.group_by_sym(8).map(|d| d.first), Some(10));
        assert_eq!(s.sym_of([5, 1]), Some(7));
        let (f, pins) = s.parts_of_sym(7);
        assert_eq!((f.get(&Field::Tag), f.get(&Field::Text(4)), f.get(&Field::Desc)), (Some(&1), Some(&2), Some(&20)));
        assert_eq!(pins, vec![2, 21]);
        assert_eq!(Field::of("sTx4"), Some(Field::Text(4)));
        assert_eq!(Field::Text(4).code(), "sTx4");
    }
}
