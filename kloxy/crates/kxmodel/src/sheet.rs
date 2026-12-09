//! Ein Blatt als Modell: Geräte, Leitungen, Verbindungspunkte, freie Texte, Grafik, Formular.
//!
//! Jedes Element trägt seine feste Kennung (`ElementId`); die Darstellung eines Geräts (`Placement`) dazu die Kennungen
//! ihrer Teile (`members`) und ihre Kennung im Projekt (`PlacementId`), die auch ihre Texte tragen. Welches Gerät sie
//! zeigt, sagt das Geräteverzeichnis des Projekts (`crate::Devices`).

use crate::{Align, Class, ElementId, Field, PageHeader, PlacementId, Rect, Role, P};

/// Anschluss eines Geräts.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub id: ElementId,
    /// Anschlussbezeichnung (`13`, `L1`, `PE`; bei Klemmen die Klemmennummer)
    pub name: String,
    pub at: P,
}

/// Text eines Geräts (Kennzeichen, Typ, Anschluss …) mit seiner Schrift.
#[derive(Clone, Debug, PartialEq)]
pub struct DevText {
    pub id: ElementId,
    pub field: Field,
    pub text: String,
    pub size: f64,
    pub bold: bool,
    pub font: String,
    /// Darstellung, zu der der Text gehört (dieselbe wie beim Symbol)
    pub placement: Option<PlacementId>,
    /// Ausrichtung, wenn angegeben
    pub align: Option<Align>,
    /// Punkt des Texts: bei Anschluss und Anschlusspunkt der Punkt selbst, sonst die Ecke des Textrahmens
    pub at: Option<P>,
}

/// Darstellung eines Geräts auf dem Blatt (eine Symbolgruppe): Spule, Kontakt, Klemme, Prinzipsymbol. Das Gerät selbst
/// (Kennzeichen, Ort, alle seine Darstellungen) steht im Geräteverzeichnis des Projekts (`crate::Devices`).
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// Kennung des Geräts auf dem Blatt (das erste seiner Teile)
    pub id: ElementId,
    /// alle Teile, in Zeichenreihenfolge: Symbol, Texte, Anschlüsse, Rahmen
    pub members: Vec<ElementId>,
    /// das Symbol selbst
    pub symbol: ElementId,
    /// Name des Symbols in der Bibliothek, leer wenn keiner steht
    pub symbol_name: String,
    /// Artikel (Typ) am Symbol, leer wenn keiner steht
    pub article: String,
    pub class: Class,
    /// Rolle dieser Darstellung im Gerät (Haupt-, Teilsymbol, Darstellung anderswo)
    pub role: Role,
    /// Einfügepunkt
    pub at: P,
    /// Umriss aus allen Teilen des Geräts (Symbol, Texte, Anschlüsse), x0, y0, x1, y1
    pub bbox: Option<Rect>,
    /// Rahmen der Zeichnung des Symbols (ohne Texte), x0, y0, x1, y1
    pub frame: Option<Rect>,
    /// Kennung dieser Darstellung im Projekt
    pub placement: Option<PlacementId>,
    /// Teilsymbol: die Darstellung des Hauptsymbols, z. B. ein Kontakt auf seine Spule
    pub master: Option<PlacementId>,
    pub pins: Vec<Pin>,
    pub texts: Vec<DevText>,
}

impl Placement {
    /// Text einer Art (der erste, wenn es mehrere gibt).
    pub fn text(&self, field: &Field) -> Option<&DevText> {
        self.texts.iter().find(|t| &t.field == field)
    }

    /// Kennzeichen, eine Zeile, ohne Rand; leer, wenn das Gerät keines zeigt (Teilsymbole).
    pub fn tag(&self) -> String {
        self.text(&Field::Tag).map(|t| t.text.trim().replace('\n', " ")).unwrap_or_default()
    }

    /// Gehört das Element zu diesem Gerät?
    pub fn contains(&self, id: ElementId) -> bool {
        self.members.contains(&id)
    }

    /// Das letzte Teil (Ende der Gruppe).
    pub fn last(&self) -> ElementId {
        self.members.last().copied().unwrap_or(self.id)
    }

    /// Anschluss nach Namen.
    pub fn pin(&self, name: &str) -> Option<&Pin> {
        self.pins.iter().find(|p| p.name.trim() == name)
    }
}

/// Elektrische Leitung (ein gerades Stück).
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub id: ElementId,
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
    /// Length of the stretch both wires cover on the same line (0 if they only touch, cross or run apart).
    pub fn overlap(&self, other: &Wire) -> f64 {
        let d = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if len < 0.01 {
            return 0.0;
        }
        // distance of a point from this wire's line, and its position along it
        let off = |p: P| (d[0] * (p[1] - self.a[1]) - d[1] * (p[0] - self.a[0])).abs() / len;
        if off(other.a) >= 0.01 || off(other.b) >= 0.01 {
            return 0.0;
        }
        let t = |p: P| (d[0] * (p[0] - self.a[0]) + d[1] * (p[1] - self.a[1])) / len;
        let (s0, s1) = (t(other.a).min(t(other.b)), t(other.a).max(t(other.b)));
        (len.min(s1) - s0.max(0.0)).max(0.0)
    }
}

/// Verbindungspunkt (Abzweig).
#[derive(Clone, Debug, PartialEq)]
pub struct Junction {
    pub id: ElementId,
    pub at: P,
}

/// Freier Text (nicht Teil eines Geräts, nicht Formular).
#[derive(Clone, Debug, PartialEq)]
pub struct FreeText {
    pub id: ElementId,
    pub text: String,
    /// Ecke des Textrahmens
    pub at: P,
    pub size: f64,
    pub bold: bool,
    pub font: String,
    /// Darstellung, zu der der Text gehört (Beschriftung im Prinzipschema)
    pub placement: Option<PlacementId>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShapeKind {
    /// Linie, die keine Leitung ist (dünn oder gestrichelt)
    Line,
    /// Pfeil: Grafik, keine Leitung, nicht zum Anschliessen
    Arrow,
    Rect,
    /// Rechteck mit runden Ecken
    RoundRect,
    Oval,
    Poly,
    Arc,
}

/// Grafik ohne elektrische Bedeutung.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub id: ElementId,
    pub kind: ShapeKind,
    pub bbox: Option<Rect>,
    /// Anfang und Ende, bei einer Linie
    pub ends: Option<(P, P)>,
    /// Ecken eines Vielecks, in Reihenfolge (geschlossen: der letzte gleich dem ersten)
    pub points: Vec<P>,
    /// mit gefüllter Fläche
    pub filled: bool,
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
    pub id: ElementId,
    pub kind: FormKind,
    pub text: Option<String>,
}

/// Was eine Liste aufzählt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListOf {
    /// Inhaltsverzeichnis: die Blätter
    Pages,
    /// Stückliste: die Artikel
    Parts,
    /// Klemmenplan
    Terminals,
    /// Kabelliste
    Cables,
    /// Geräteliste der Schaltschrank-Ansicht
    Cabinet,
    Other,
}

/// Art eines Listen- oder Arbeitsfelds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableKind {
    /// Liste mit festen Zeilen (Klemmenplan, Stückliste …)
    List(ListOf),
    /// Arbeitsfeld: Schaltschrank-Ansicht eines Orts
    Work,
}

/// Ein Listen- oder Arbeitsfeld: das Blatt ist ein Listenblatt.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub id: ElementId,
    pub kind: TableKind,
    /// erster Eintrag, den die Liste zeigt (ab 1)
    pub first: usize,
    /// Zahl der Zeilen, wie gedruckt
    pub rows: usize,
    /// davon mit Inhalt
    pub filled: usize,
    /// Ort der Schaltschrank-Ansicht (nur Arbeitsfeld), sonst leer
    pub place: String,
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

/// Was ein Element im Modell ist (`Sheet::what`).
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
    pub devices: Vec<Placement>,
    /// gesperrte Symbolgruppen: gehören zum Formular (`form`), lassen sich aber wie Geräte lesen, z. B. die Kanalzeilen
    /// einer SPS-Karte, die mit der Karte gesperrt sind
    pub locked_devices: Vec<Placement>,
    pub wires: Vec<Wire>,
    pub junctions: Vec<Junction>,
    /// Leiter: Züge von Leitungsstücken mit ihren Enden
    pub conductors: Vec<crate::Conductor>,
    /// Netze: was auf dem Blatt leitend zusammenhängt
    pub nets: Vec<crate::Net>,
    /// Netz je Leitungsstück, Verbindungspunkt und Anschluss (Platz in `nets`)
    pub net_index: std::collections::HashMap<ElementId, usize>,
    pub texts: Vec<FreeText>,
    pub shapes: Vec<Shape>,
    /// Teile des Formulars (Rahmen, Schriftfeld): gesperrt, nie Teil eines Vorschlags; aufsteigend
    pub form: Vec<ElementId>,
    /// Listen- und Arbeitsfelder (Klemmenplan, Stückliste, Schaltschrank-Ansicht): das Blatt ist ein Listenblatt
    pub tables: Vec<Table>,
    /// Formularteile mit ihrer Art (alle gesperrten Objekte, wie `form`)
    pub form_items: Vec<FormItem>,
    /// Gerätetexte ausserhalb einer Gruppe (selten, z. B. ein Kennzeichen, das allein steht)
    pub loose_texts: Vec<DevText>,
    /// Umrisse der Formularteile (je Objekt mit Umriss, in derselben Reihenfolge wie die Objekte)
    pub form_boxes: Vec<Rect>,
    /// alle Elemente in Zeichenreihenfolge (das erste liegt zuunterst)
    pub order: Vec<ElementId>,
    /// je Element, was es im Modell ist, in derselben Reihenfolge wie `order`
    pub what: Vec<What>,
    /// Platz jeder Kennung in `order` (`set_order` baut es)
    pub index: std::collections::HashMap<ElementId, usize>,
}

impl Sheet {
    /// Zeichenreihenfolge setzen und den Platz je Kennung merken.
    pub fn set_order(&mut self, order: Vec<ElementId>) {
        self.index = order.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        self.order = order;
    }

    /// Gibt es das Element auf dem Blatt?
    pub fn has(&self, id: ElementId) -> bool {
        self.index.contains_key(&id)
    }

    /// Platz des Elements in der Zeichenreihenfolge.
    pub fn pos_of(&self, id: ElementId) -> Option<usize> {
        self.index.get(&id).copied()
    }

    /// Das Element an Platz `pos` der Zeichenreihenfolge.
    pub fn at_pos(&self, pos: usize) -> Option<ElementId> {
        self.order.get(pos).copied()
    }

    /// Was Element `id` ist; `What::Other` für eine Kennung, die es nicht gibt.
    pub fn what(&self, id: ElementId) -> &What {
        self.pos_of(id).and_then(|p| self.what.get(p)).unwrap_or(&What::Other)
    }

    /// Kennungen in Zeichenreihenfolge sortieren (unbekannte zuerst, nach Kennung).
    pub fn sort_by_order(&self, ids: &mut [ElementId]) {
        ids.sort_by_key(|i| (self.pos_of(*i), *i));
    }

    /// Das Gerät, zu dem ein Element gehört.
    pub fn device_of(&self, id: ElementId) -> Option<&Placement> {
        // ein von Hand gebautes Blatt (Tests) hat keine Zuordnung je Element: dann über die Teile der Geräte
        if self.what.is_empty() {
            return self.devices.iter().find(|d| d.contains(id));
        }
        match self.what(id) {
            What::Device { dev, .. } => self.devices.get(*dev),
            _ => None,
        }
    }

    /// Ist das Element eine Leitung oder eine dünne Linie (nicht Formular, nicht in einem Gerät)?
    pub fn is_line(&self, id: ElementId) -> bool {
        matches!(self.what(id), What::Wire(_) | What::Line(_))
    }

    /// Netz (Platz in `nets`) einer Leitung, eines Verbindungspunkts oder eines Anschlusses.
    pub fn net_of(&self, id: ElementId) -> Option<usize> {
        self.net_index.get(&id).copied()
    }

    /// Der Leiter, zu dem ein Leitungsstück gehört.
    pub fn conductor_of(&self, wire: ElementId) -> Option<&crate::Conductor> {
        let net = self.nets.get(self.net_of(wire)?)?;
        net.conductors.iter().filter_map(|c| self.conductors.get(*c)).find(|c| c.wires.contains(&wire))
    }

    /// Die Leiter, die (an einem Ende oder mitten drauf) an `x` hängen.
    pub fn conductors_at(&self, x: crate::End) -> impl Iterator<Item = &crate::Conductor> {
        self.conductors.iter().filter(move |c| c.touches(x))
    }

    /// Das Gerät auf diesem Blatt.
    pub fn placement(&self, placement: PlacementId) -> Option<&Placement> {
        self.devices.iter().find(|d| d.placement == Some(placement))
    }

    /// Alle Gerätetexte eines Geräts: die in seiner Gruppe und lose, die zu ihm gehören.
    pub fn texts_of(&self, placement: PlacementId) -> impl Iterator<Item = &DevText> {
        self.dev_texts().filter(move |t| t.placement == Some(placement))
    }

    /// Alle Gerätetexte des Blatts: die der Geräte, dann die losen.
    pub fn dev_texts(&self) -> impl Iterator<Item = &DevText> {
        self.devices.iter().flat_map(|d| d.texts.iter()).chain(self.loose_texts.iter())
    }

    /// Textart eines Gerätetexts (im Gerät oder lose); `None` für alles andere.
    pub fn field_of(&self, id: ElementId) -> Option<&Field> {
        match self.what(id) {
            What::Device { part: DevPart::Text(f), .. } => Some(f),
            What::Loose(i) => self.loose_texts.get(*i).map(|t| &t.field),
            _ => None,
        }
    }

    /// Gerät oder gesperrte Symbolgruppe, zu der ein Element gehört.
    pub fn group_of(&self, id: ElementId) -> Option<&Placement> {
        self.device_of(id).or_else(|| self.locked_devices.iter().find(|d| d.contains(id)))
    }

    /// Gerät oder gesperrte Symbolgruppe eines Geräts.
    pub fn group_by_placement(&self, placement: PlacementId) -> Option<&Placement> {
        self.placement(placement).or_else(|| self.locked_devices.iter().find(|d| d.placement == Some(placement)))
    }

    /// Gerät (im Projekt) des ersten Geräts, zu dem eines der Elemente gehört.
    pub fn placement_of(&self, ids: impl IntoIterator<Item = ElementId>) -> Option<PlacementId> {
        ids.into_iter().find_map(|i| self.device_of(i)).and_then(|d| d.placement)
    }

    /// Teile eines Geräts auf dem Blatt: das erste Element je Textart und die Anschlüsse in Reihenfolge.
    pub fn parts_of(&self, placement: PlacementId) -> (std::collections::HashMap<Field, ElementId>, Vec<ElementId>) {
        let mut f = std::collections::HashMap::new();
        let mut pins = Vec::new();
        let mut all: Vec<&DevText> = self.texts_of(placement).collect();
        all.sort_by_key(|t| (self.pos_of(t.id), t.id));
        for t in all {
            if t.field == Field::Pin {
                pins.push(t.id);
            } else {
                f.entry(t.field.clone()).or_insert(t.id);
            }
        }
        (f, pins)
    }

    /// Ein Anschluss: der Pin selbst.
    pub fn pin_at(&self, id: ElementId) -> Option<&Pin> {
        self.device_of(id).and_then(|d| d.pins.iter().find(|p| p.id == id))
    }

    /// Ist das Element ein freier Text (nicht Formular, nicht in einem Gerät)?
    pub fn is_free_text(&self, id: ElementId) -> bool {
        matches!(self.what(id), What::Text(_))
    }

    /// Umriss eines Elements: ein Gerät mit allen Teilen (gleich welcher Teil genannt ist), eine Leitung oder Linie über
    /// ihre Enden, eine Grafik über ihre Ecken, ein Punkt oder Text an seiner Stelle. `None` für Formular, Listenfelder
    /// und Unbekanntes.
    pub fn extent(&self, id: ElementId) -> Option<Rect> {
        let pt = |p: P| [p[0], p[1], p[0], p[1]];
        let span = |a: P, b: P| [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
        if let Some(d) = self.device_of(id) {
            return Some(d.bbox.or(d.frame).unwrap_or(pt(d.at)));
        }
        match self.what(id) {
            What::Wire(i) => self.wires.get(*i).map(|w| span(w.a, w.b)),
            What::Line(i) | What::Shape(i) => self
                .shapes
                .get(*i)
                .and_then(|s| s.bbox.or(s.ends.map(|(a, b)| span(a, b))).or_else(|| s.points.iter().map(|p| pt(*p)).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]))),
            What::Junction(i) => self.junctions.get(*i).map(|j| pt(j.at)),
            What::Text(i) => self.texts.get(*i).map(|t| pt(t.at)),
            What::Loose(i) => self.loose_texts.get(*i).and_then(|t| t.at).map(pt),
            _ => None,
        }
    }

    /// Elemente, die nicht ganz in `area` liegen (bis auf 0,5 pt): zuerst die Geräte (je einmal, mit ihrer Kennung), dann
    /// Leitungen, Grafik, Punkte und Texte, je in Zeichenreihenfolge. Ein verschobenes Gerät zieht seine Leitungen mit;
    /// genannt wird zuerst das Gerät.
    pub fn outside(&self, area: Rect) -> Vec<ElementId> {
        let inside = |r: Rect| crate::fits(area, r);
        let mut out: Vec<ElementId> = self.devices.iter().filter(|d| self.extent(d.id).is_some_and(|r| !inside(r))).map(|d| d.id).collect();
        self.sort_by_order(&mut out);
        let others = self
            .wires
            .iter()
            .map(|w| w.id)
            .chain(self.shapes.iter().map(|s| s.id))
            .chain(self.junctions.iter().map(|j| j.id))
            .chain(self.texts.iter().map(|t| t.id))
            .chain(self.loose_texts.iter().map(|t| t.id));
        let mut rest: Vec<ElementId> = others.filter(|id| self.extent(*id).is_some_and(|r| !inside(r))).collect();
        self.sort_by_order(&mut rest);
        out.extend(rest);
        out
    }

    /// Anfang und Ende einer Leitung oder dünnen Linie.
    pub fn line_ends(&self, id: ElementId) -> Option<(P, P)> {
        match self.what(id) {
            What::Wire(i) => self.wires.get(*i).map(|w| (w.a, w.b)),
            What::Line(i) => self.shapes.get(*i).and_then(|s| s.ends),
            _ => None,
        }
    }

    /// Alle Linien (Leitungen und dünne Linien) mit Kennung und Enden, in Zeichenreihenfolge.
    pub fn lines(&self) -> Vec<(ElementId, P, P)> {
        let mut v: Vec<(ElementId, P, P)> = self.wires.iter().map(|w| (w.id, w.a, w.b)).collect();
        v.extend(self.shapes.iter().filter(|s| s.kind == ShapeKind::Line).filter_map(|s| s.ends.map(|(a, b)| (s.id, a, b))));
        v.sort_by_key(|l| (self.pos_of(l.0), l.0));
        v
    }

    /// Geräte einer Klasse.
    pub fn of_class(&self, class: Class) -> impl Iterator<Item = &Placement> {
        self.devices.iter().filter(move |d| d.class == class)
    }

    /// Feldgeräte.
    pub fn field_devices(&self) -> impl Iterator<Item = &Placement> {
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
    pub fn pins(&self) -> impl Iterator<Item = (&Placement, &Pin)> {
        self.devices.iter().flat_map(|d| d.pins.iter().map(move |p| (d, p)))
    }

    /// Die Listen des Blatts (ohne Arbeitsfelder).
    pub fn lists(&self) -> impl Iterator<Item = (&Table, ListOf)> {
        self.tables.iter().filter_map(|t| match t.kind {
            TableKind::List(of) => Some((t, of)),
            TableKind::Work => None,
        })
    }

    /// Die Arbeitsfelder (Schaltschrank-Ansichten) des Blatts.
    pub fn works(&self) -> impl Iterator<Item = &Table> {
        self.tables.iter().filter(|t| t.kind == TableKind::Work)
    }

    /// Ist das Element ein Teil des Formulars?
    pub fn is_form(&self, id: ElementId) -> bool {
        self.form.binary_search(&id).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FieldKind;

    fn e(n: u32) -> ElementId {
        ElementId::from_u32(n)
    }

    fn dev(first: u32, class: Class, role: Role, at: P) -> Placement {
        Placement {
            id: e(first),
            members: (first..=first + 2).map(e).collect(),
            symbol: e(first + 1),
            symbol_name: String::new(),
            article: String::new(),
            class,
            role,
            at,
            bbox: None,
            frame: None,
            placement: None,
            master: None,
            pins: vec![],
            texts: vec![],
        }
    }

    #[test]
    fn terminal_rows_and_queries() {
        let motor = Class::Field(FieldKind::Motor);
        let mut s = Sheet {
            devices: vec![
                dev(0, Class::Terminal, Role::Main, [120.0, 434.0]),
                dev(3, Class::Terminal, Role::Part, [100.0, 434.0]),
                dev(6, Class::Terminal, Role::Part, [400.0, 830.0]),
                dev(9, motor, Role::Main, [100.0, 274.0]),
            ],
            ..Default::default()
        };
        s.devices[0].texts.push(DevText { id: e(1), field: Field::Tag, text: " -X1\n".into(), size: 12.0, bold: false, font: String::new(), placement: None, align: None, at: None });
        assert_eq!(s.terminal_rows(), vec![(830.0, vec![400.0]), (434.0, vec![100.0, 120.0])]);
        assert_eq!(s.device_of(e(4)).map(|d| d.id), Some(e(3)));
        assert_eq!(s.devices[1].last(), e(5));
        assert_eq!(s.devices[0].tag(), "-X1");
        assert_eq!(s.field_devices().count(), 1);
        assert!(s.devices[1].role.is_part() && !s.devices[0].role.is_part());
        let w = Wire { id: e(20), a: [100.0, 434.0], b: [100.0, 274.0], width: 1.0 };
        assert!(w.vertical() && !w.horizontal() && w.ends_at([100.0, 274.0]));
        assert!(Class::Break.is_reference() && Class::PlcChannel.is_reference() && !Class::Equipment.is_reference());
    }

    #[test]
    fn wires_overlap_only_on_a_common_stretch() {
        let w = |a: P, b: P| Wire { id: e(0), a, b, width: 1.0 };
        let rail = w([0.0, 4.0], [200.0, 4.0]);
        assert_eq!(rail.overlap(&w([120.0, 4.0], [170.0, 4.0])), 50.0, "inside");
        assert_eq!(w([170.0, 4.0], [120.0, 4.0]).overlap(&rail), 50.0, "either way round");
        assert_eq!(rail.overlap(&w([180.0, 4.0], [250.0, 4.0])), 20.0, "sticking out");
        assert_eq!(rail.overlap(&w([200.0, 4.0], [250.0, 4.0])), 0.0, "end to end");
        assert_eq!(rail.overlap(&w([100.0, 4.0], [100.0, 104.0])), 0.0, "a T");
        assert_eq!(rail.overlap(&w([0.0, 14.0], [200.0, 14.0])), 0.0, "parallel");
        assert!((w([0.0, 0.0], [10.0, 10.0]).overlap(&w([5.0, 5.0], [20.0, 20.0])) - 50f64.sqrt()).abs() < 1e-9, "slanted");
        assert_eq!(rail.overlap(&w([50.0, 4.0], [50.0, 4.0])), 0.0, "a wire without length");
    }

    fn text(id: u32, field: Field, device: i64) -> DevText {
        DevText { id: e(id), field, text: String::new(), size: 10.0, bold: false, font: String::new(), placement: Some(PlacementId::from_i64(device)), align: None, at: None }
    }

    #[test]
    fn locked_groups_and_parts_of_a_device() {
        let d = PlacementId::from_i64;
        let mut card = dev(0, Class::PlcModule, Role::Main, [100.0, 500.0]);
        card.placement = Some(d(7));
        card.texts = vec![text(2, Field::Text(4), 7), text(1, Field::Tag, 7), text(2, Field::Pin, 7)];
        let mut row = dev(10, Class::PlcModule, Role::LinkedPart, [140.0, 480.0]);
        row.placement = Some(d(8));
        let s = Sheet { devices: vec![card], locked_devices: vec![row], loose_texts: vec![text(20, Field::Desc, 7), text(21, Field::Pin, 7)], ..Default::default() };
        // gesperrte Gruppe: kein Gerät, aber als Gruppe lesbar
        assert!(s.device_of(e(11)).is_none() && s.placement(d(8)).is_none());
        assert_eq!(s.group_of(e(11)).and_then(|x| x.placement), Some(d(8)));
        assert_eq!(s.group_by_placement(d(8)).map(|x| x.id), Some(e(10)));
        assert_eq!(s.placement_of([e(5), e(1)]), Some(d(7)));
        let (f, pins) = s.parts_of(d(7));
        assert_eq!((f.get(&Field::Tag), f.get(&Field::Text(4)), f.get(&Field::Desc)), (Some(&e(1)), Some(&e(2)), Some(&e(20))));
        assert_eq!(pins, vec![e(2), e(21)]);
        assert!(!s.has(e(0)), "ein von Hand gebautes Blatt hat keine Zuordnung je Element");
    }

    #[test]
    fn ids_are_not_places_in_the_drawing_order() {
        let mut s = Sheet::default();
        s.set_order(vec![e(5), e(2), e(9)]);
        s.what = vec![What::Other, What::Junction(0), What::Other];
        assert_eq!((s.pos_of(e(2)), s.at_pos(2), s.pos_of(e(1))), (Some(1), Some(e(9)), None));
        assert!(matches!(s.what(e(2)), What::Junction(0)) && s.has(e(9)) && !s.has(e(1)));
        let mut ids = vec![e(9), e(5), e(2)];
        s.sort_by_order(&mut ids);
        assert_eq!(ids, vec![e(5), e(2), e(9)]);
    }
}
