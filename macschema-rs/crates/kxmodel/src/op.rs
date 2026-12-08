//! Operationen (Etappe E2.3, Abschnitt 3.2 in `docs/kloxy-engine-plan.md`): was eine Änderung am Schema getan hat, als
//! Datensatz statt als Schnappschuss.
//!
//! Eine Operation nennt das Element mit seiner festen Kennung, was es im Modell ist (Gerät mit Kennzeichen und Klasse,
//! Leitung mit Enden …) und was geschah (neu, gelöscht, verschoben, Text geändert). `diff` leitet die Operationen aus
//! zwei Ständen eines Blatts ab; weil die Kennungen fest sind (E2.1), bleibt ein verschobenes Gerät dasselbe Gerät und
//! erscheint nicht als gelöscht und neu. Daraus entstehen das Protokoll der Agenten, die Zählung eines Vorschlags der KI
//! und später Rückgängig ohne Schnappschuss.

use crate::{Class, ElementId, FieldKind, Placement, Sheet, What, P};
use std::collections::HashMap;

/// Was das Element im Modell ist, mit dem, was ein Mensch zum Wiedererkennen braucht.
#[derive(Clone, Debug, PartialEq)]
pub enum Elem {
    /// Gerät (die ganze Symbolgruppe: Symbol, Texte, Anschlüsse)
    Device {
        tag: String,
        class: Class,
    },
    Wire {
        a: P,
        b: P,
    },
    Junction {
        at: P,
    },
    /// freier Text oder ein Gerätetext ausserhalb einer Gruppe
    Text {
        text: String,
    },
    /// Grafik ohne elektrische Bedeutung (dünne Linie, Rechteck, Pfeil …)
    Shape,
    /// Teil des Formulars (Rahmen, Schriftfeld)
    Form,
    Other,
}

/// Was mit dem Element geschah.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Add,
    Remove,
    /// ganz verschoben, um `by`
    Move {
        by: P,
    },
    /// Text geändert; bei einem Gerät das Kennzeichen
    SetText {
        from: String,
        to: String,
    },
    /// anders geändert: Form, Schrift, Anschlüsse, ein Ende einer Leitung
    Change,
    /// nur die Zeichenreihenfolge (nach vorn, nach hinten)
    Reorder,
}

/// Eine Operation an einem Element eines Blatts.
#[derive(Clone, Debug, PartialEq)]
pub struct Op {
    pub id: ElementId,
    pub elem: Elem,
    pub act: Act,
}

/// Eine Änderung am Projekt: ein Blatt neu, gelöscht oder umbenannt, oder Operationen auf einem Blatt.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    AddPage { page: i64, title: String },
    RemovePage { page: i64, title: String },
    RenamePage { page: i64, from: String, to: String },
    Page { page: i64, ops: Vec<Op> },
}

/// Gezählt nach Elementen (ein Gerät zählt einmal); Formularteile zählen nicht (Felder wie die Blattzahl führt das
/// Programm selbst nach).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    /// Blätter neu oder gelöscht
    pub pages: usize,
}

impl Count {
    pub fn is_empty(&self) -> bool {
        *self == Count::default()
    }
}

/// Zählt Änderungen: je Element höchstens einmal, neu und gelöscht vor geändert.
pub fn count(changes: &[Change]) -> Count {
    let mut c = Count::default();
    for ch in changes {
        match ch {
            Change::AddPage { .. } | Change::RemovePage { .. } => c.pages += 1,
            Change::RenamePage { .. } => {}
            Change::Page { ops, .. } => {
                let mut seen: HashMap<ElementId, u8> = HashMap::new();
                for op in ops.iter().filter(|o| o.elem != Elem::Form) {
                    let rank = match op.act {
                        Act::Add => 2,
                        Act::Remove => 1,
                        _ => 0,
                    };
                    let e = seen.entry(op.id).or_insert(rank);
                    *e = (*e).max(rank);
                }
                for r in seen.values() {
                    match r {
                        2 => c.added += 1,
                        1 => c.removed += 1,
                        _ => c.changed += 1,
                    }
                }
            }
        }
    }
    c
}

/// Die Operationen von `before` nach `after` desselben Blatts. Reihenfolge: Geräte, Leitungen, Verbindungspunkte, Texte,
/// Grafik, Formular, Zeichenreihenfolge; je Art nach Kennung. Formularteile erscheinen nur als geändert, nie als neu
/// oder gelöscht (ein neues Blatt bringt sein Formular mit).
pub fn diff(before: &Sheet, after: &Sheet) -> Vec<Op> {
    let mut out = Vec::new();
    diff_devices(before, after, &mut out);
    diff_by_id(
        &before.wires,
        &after.wires,
        |w| w.id,
        |w| Elem::Wire { a: w.a, b: w.b },
        |a, b| {
            let (da, db) = (sub(b.a, a.a), sub(b.b, a.b));
            if a == b {
                None
            } else if crate::same(da, db) && a.width == b.width {
                Some(Act::Move { by: da })
            } else {
                Some(Act::Change)
            }
        },
        &mut out,
    );
    diff_by_id(&before.junctions, &after.junctions, |j| j.id, |j| Elem::Junction { at: j.at }, |a, b| (a != b).then(|| Act::Move { by: sub(b.at, a.at) }), &mut out);
    let texts = |s: &Sheet| -> Vec<(ElementId, String, P, String)> {
        let free = s.texts.iter().map(|t| (t.id, t.text.clone(), t.at, format!("{} {} {}", t.size, t.bold, t.font)));
        let loose = s.loose_texts.iter().map(|t| (t.id, t.text.clone(), t.at.unwrap_or_default(), format!("{} {} {}", t.size, t.bold, t.font)));
        free.chain(loose).collect()
    };
    let (tb, ta) = (texts(before), texts(after));
    let start = out.len();
    diff_by_id(
        &tb,
        &ta,
        |t| t.0,
        |t| Elem::Text { text: t.1.clone() },
        |a, b| {
            if a.1 != b.1 {
                Some(Act::SetText { from: a.1.clone(), to: b.1.clone() })
            } else if !crate::same(a.2, b.2) {
                Some(Act::Move { by: sub(b.2, a.2) })
            } else {
                (a.3 != b.3).then_some(Act::Change)
            }
        },
        &mut out,
    );
    // ein Text, der zugleich verschoben wurde: die Verschiebung als eigene Operation
    let moved: Vec<Op> = out[start..]
        .iter()
        .filter(|o| matches!(o.act, Act::SetText { .. }))
        .filter_map(|o| {
            let (a, b) = (tb.iter().find(|t| t.0 == o.id)?, ta.iter().find(|t| t.0 == o.id)?);
            (!crate::same(a.2, b.2)).then(|| Op { id: o.id, elem: o.elem.clone(), act: Act::Move { by: sub(b.2, a.2) } })
        })
        .collect();
    out.extend(moved);
    diff_by_id(
        &before.shapes,
        &after.shapes,
        |s| s.id,
        |_| Elem::Shape,
        |a, b| {
            if a == b {
                return None;
            }
            match (a.bbox, b.bbox) {
                (Some(x), Some(y)) if crate::same(sub([y[0], y[1]], [x[0], x[1]]), sub([y[2], y[3]], [x[2], x[3]])) && a.kind == b.kind && a.filled == b.filled => {
                    Some(Act::Move { by: sub([y[0], y[1]], [x[0], x[1]]) })
                }
                _ => Some(Act::Change),
            }
        },
        &mut out,
    );
    // Formular: nur geänderte Teile (Text eines Felds)
    let form_b: HashMap<ElementId, &crate::FormItem> = before.form_items.iter().map(|f| (f.id, f)).collect();
    for f in &after.form_items {
        if let Some(b) = form_b.get(&f.id) {
            if b.text != f.text {
                out.push(Op { id: f.id, elem: Elem::Form, act: Act::SetText { from: b.text.clone().unwrap_or_default(), to: f.text.clone().unwrap_or_default() } });
            }
        }
    }
    // Zeichenreihenfolge der gebliebenen Elemente: das erste, das seinen Rang gewechselt hat
    let kept_b: Vec<ElementId> = before.order.iter().copied().filter(|i| after.has(*i)).collect();
    let kept_a: Vec<ElementId> = after.order.iter().copied().filter(|i| before.has(*i)).collect();
    if let Some((x, _)) = kept_b.iter().zip(&kept_a).find(|(x, y)| x != y) {
        let id = *kept_a.iter().find(|y| kept_b.iter().position(|v| v == *y) != kept_a.iter().position(|v| v == *y)).unwrap_or(x);
        out.push(Op { id, elem: elem_of(after, id), act: Act::Reorder });
    }
    out
}

/// Ein Element, wie `Op` es nennt (ein Teil eines Geräts nennt das Gerät).
pub fn elem_of(s: &Sheet, id: ElementId) -> Elem {
    match s.what(id) {
        What::Device { dev, .. } => s.devices.get(*dev).map(device_elem).unwrap_or(Elem::Other),
        What::Wire(i) => s.wires.get(*i).map(|w| Elem::Wire { a: w.a, b: w.b }).unwrap_or(Elem::Other),
        What::Junction(i) => s.junctions.get(*i).map(|j| Elem::Junction { at: j.at }).unwrap_or(Elem::Other),
        What::Text(i) => s.texts.get(*i).map(|t| Elem::Text { text: t.text.clone() }).unwrap_or(Elem::Other),
        What::Loose(i) => s.loose_texts.get(*i).map(|t| Elem::Text { text: t.text.clone() }).unwrap_or(Elem::Other),
        What::Line(_) | What::Shape(_) => Elem::Shape,
        What::Form => Elem::Form,
        What::Table | What::Other => Elem::Other,
    }
}

fn device_elem(d: &Placement) -> Elem {
    Elem::Device { tag: d.tag(), class: d.class }
}

fn diff_devices(before: &Sheet, after: &Sheet, out: &mut Vec<Op>) {
    let b: HashMap<ElementId, &Placement> = before.devices.iter().map(|d| (d.id, d)).collect();
    let a: HashMap<ElementId, &Placement> = after.devices.iter().map(|d| (d.id, d)).collect();
    let mut ops: Vec<Op> = Vec::new();
    for d in &after.devices {
        let Some(old) = b.get(&d.id) else {
            ops.push(Op { id: d.id, elem: device_elem(d), act: Act::Add });
            continue;
        };
        if *old == d {
            continue;
        }
        let (tag0, tag1) = (old.tag(), d.tag());
        let by = sub(d.at, old.at);
        if tag0 != tag1 {
            ops.push(Op { id: d.id, elem: device_elem(d), act: Act::SetText { from: tag0, to: tag1 } });
        }
        if !crate::same(by, [0.0, 0.0]) {
            ops.push(Op { id: d.id, elem: device_elem(d), act: Act::Move { by } });
        } else if old.tag() == d.tag() || other_change(old, d) {
            ops.push(Op { id: d.id, elem: device_elem(d), act: Act::Change });
        }
    }
    for d in before.devices.iter().filter(|d| !a.contains_key(&d.id)) {
        ops.push(Op { id: d.id, elem: device_elem(d), act: Act::Remove });
    }
    ops.sort_by_key(|o| o.id);
    out.extend(ops);
}

/// Hat sich am Gerät mehr geändert als das Kennzeichen (Typ, Anschlüsse, Symbol, Schrift)?
fn other_change(a: &Placement, b: &Placement) -> bool {
    let strip = |d: &Placement| {
        let mut d = d.clone();
        d.texts.retain(|t| t.field != crate::Field::Tag);
        d.bbox = None;
        d
    };
    strip(a) != strip(b)
}

fn diff_by_id<T>(before: &[T], after: &[T], id: impl Fn(&T) -> ElementId, elem: impl Fn(&T) -> Elem, changed: impl Fn(&T, &T) -> Option<Act>, out: &mut Vec<Op>) {
    let b: HashMap<ElementId, &T> = before.iter().map(|x| (id(x), x)).collect();
    let a: HashMap<ElementId, &T> = after.iter().map(|x| (id(x), x)).collect();
    let mut ops: Vec<Op> = Vec::new();
    for x in after {
        match b.get(&id(x)) {
            None => ops.push(Op { id: id(x), elem: elem(x), act: Act::Add }),
            Some(old) => {
                if let Some(act) = changed(old, x) {
                    ops.push(Op { id: id(x), elem: elem(x), act });
                }
            }
        }
    }
    for x in before.iter().filter(|x| !a.contains_key(&id(x))) {
        ops.push(Op { id: id(x), elem: elem(x), act: Act::Remove });
    }
    ops.sort_by_key(|o| o.id);
    out.extend(ops);
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

/// Zahl ohne überflüssige Nachkommastellen (eine Stelle).
fn num(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r:.1}")
    }
}

fn pt(p: P) -> String {
    format!("({}, {})", num(p[0]), num(p[1]))
}

/// Ein Text in einer Zeile, gekürzt.
fn short(t: &str) -> String {
    let one = t.trim().replace('\n', " ");
    if one.chars().count() > 40 {
        format!("{}…", one.chars().take(39).collect::<String>())
    } else {
        one
    }
}

impl Class {
    /// Deutsches Wort für die Klasse; leer bei `Other`.
    pub fn word(self) -> &'static str {
        match self {
            Class::Terminal => "Klemme",
            Class::Cable => "Kabel",
            Class::Protection => "Schutz",
            Class::Coil => "Spule",
            Class::Switch => "Schalter",
            Class::Field(FieldKind::Motor) => "Motor",
            Class::Field(FieldKind::Sensor) => "Fühler",
            Class::Field(FieldKind::Actuator) => "Stellantrieb",
            Class::Field(FieldKind::Heater) => "Heizung",
            Class::PlcChannel => "SPS-Kanal",
            Class::PlcModule => "SPS-Karte",
            Class::Break => "Unterbrechungsstelle",
            Class::Equipment => "Gerät",
            Class::Other => "",
        }
    }
}

impl std::fmt::Display for Elem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Elem::Device { tag, class } => {
                let tag = if tag.is_empty() { "ohne Kennzeichen".to_string() } else { tag.clone() };
                match class.word() {
                    "" => write!(f, "Gerät {tag}"),
                    w => write!(f, "Gerät {tag} ({w})"),
                }
            }
            Elem::Wire { a, b } => write!(f, "Leitung {}–{}", pt(*a), pt(*b)),
            Elem::Junction { at } => write!(f, "Verbindungspunkt {}", pt(*at)),
            Elem::Text { text } => write!(f, "Text „{}“", short(text)),
            Elem::Shape => write!(f, "Grafik"),
            Elem::Form => write!(f, "Formular"),
            Elem::Other => write!(f, "Element"),
        }
    }
}

/// Eine Zeile fürs Protokoll: „neu: Gerät -K1 (Spule) [812]“. Die Zahl in Klammern ist das Handle der KI.
impl std::fmt::Display for Op {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (e, id) = (&self.elem, self.id);
        match &self.act {
            Act::Add => write!(f, "neu: {e} [{id}]"),
            Act::Remove => write!(f, "gelöscht: {e} [{id}]"),
            Act::Move { by } => write!(f, "verschoben um {}: {e} [{id}]", pt(*by)),
            Act::SetText { from, to } => write!(f, "„{}“ → „{}“: {e} [{id}]", short(from), short(to)),
            Act::Change => write!(f, "geändert: {e} [{id}]"),
            Act::Reorder => write!(f, "Reihenfolge: {e} [{id}]"),
        }
    }
}

impl std::fmt::Display for Change {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Change::AddPage { page, title } => write!(f, "neues Blatt {page} „{}“", short(title)),
            Change::RemovePage { page, title } => write!(f, "Blatt {page} „{}“ gelöscht", short(title)),
            Change::RenamePage { page, from, to } => write!(f, "Blatt {page}: Titel „{}“ → „{}“", short(from), short(to)),
            Change::Page { page, ops } => write!(f, "Blatt {page}: {} Operationen", ops.len()),
        }
    }
}

impl Op {
    /// Kurz für einen Menschen, ohne Handle: „Gerät -K1 (Spule) verschoben“.
    pub fn short(&self) -> String {
        let e = &self.elem;
        match &self.act {
            Act::Add => format!("{e} neu"),
            Act::Remove => format!("{e} gelöscht"),
            Act::Move { .. } => format!("{e} verschoben"),
            Act::SetText { from, to } => format!("„{}“ → „{}“", short(from), short(to)),
            Act::Change => format!("{e} geändert"),
            Act::Reorder => format!("Reihenfolge von {e}"),
        }
    }
}

/// Eine Zeile für die Meldung (Rückgängig, Wiederholen): die eine Operation, sonst gezählt. Leer, wenn nichts am
/// Schema geschah.
pub fn summary(changes: &[Change]) -> String {
    let ops: Vec<&Op> = changes
        .iter()
        .flat_map(|c| match c {
            Change::Page { ops, .. } => ops.iter().filter(|o| o.elem != Elem::Form).collect(),
            _ => Vec::new(),
        })
        .collect();
    let pages: Vec<&Change> = changes.iter().filter(|c| !matches!(c, Change::Page { .. })).collect();
    if ops.len() == 1 && pages.is_empty() {
        return ops[0].short();
    }
    if ops.is_empty() && pages.len() == 1 {
        return pages[0].to_string();
    }
    let c = count(changes);
    let mut parts: Vec<String> = Vec::new();
    for (n, w) in [(c.added, "neu"), (c.removed, "gelöscht"), (c.changed, "geändert")] {
        if n > 0 {
            parts.push(format!("{n} {w}"));
        }
    }
    if c.pages > 0 {
        parts.push(format!("{} {}", c.pages, if c.pages == 1 { "Blatt" } else { "Blätter" }));
    }
    parts.join(", ")
}

/// Die Änderungen als Zeilen fürs Protokoll, höchstens `max` (der Rest als Zahl). Formularteile kommen nur als Zahl vor.
pub fn lines(changes: &[Change], max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = 0usize;
    let multi = changes.iter().filter(|c| matches!(c, Change::Page { ops, .. } if !ops.is_empty())).count() > 1 || changes.iter().any(|c| !matches!(c, Change::Page { .. }));
    let mut push = |l: String, out: &mut Vec<String>| {
        if out.len() < max {
            out.push(l);
        } else {
            rest += 1;
        }
    };
    for ch in changes {
        match ch {
            Change::Page { page, ops } => {
                let form = ops.iter().filter(|o| o.elem == Elem::Form).count();
                for op in ops.iter().filter(|o| o.elem != Elem::Form) {
                    push(if multi { format!("Blatt {page}, {op}") } else { op.to_string() }, &mut out);
                }
                if form > 0 {
                    push(format!("Blatt {page}: {form} Formularfelder nachgeführt"), &mut out);
                }
            }
            other => push(other.to_string(), &mut out),
        }
    }
    if rest > 0 {
        out.push(format!("… und {rest} weitere"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DevText, Field, FreeText, Junction, Role, Wire};

    fn dev(id: u32, tag: &str, at: P) -> Placement {
        Placement {
            id: ElementId::from_u32(id),
            members: vec![ElementId::from_u32(id), ElementId::from_u32(id + 1)],
            symbol: ElementId::from_u32(id),
            symbol_name: "S".into(),
            article: String::new(),
            class: Class::Coil,
            role: Role::Main,
            at,
            bbox: None,
            frame: None,
            placement: None,
            master: None,
            pins: vec![],
            texts: vec![DevText { id: ElementId::from_u32(id + 1), field: Field::Tag, text: tag.into(), size: 10.0, bold: false, font: String::new(), placement: None, align: None, at: Some(at) }],
        }
    }

    fn sheet(devices: Vec<Placement>, wires: Vec<Wire>, texts: Vec<FreeText>, junctions: Vec<Junction>) -> Sheet {
        let mut s = Sheet { devices, wires, texts, junctions, ..Default::default() };
        let mut order: Vec<ElementId> = s.devices.iter().flat_map(|d| d.members.clone()).collect();
        order.extend(s.wires.iter().map(|w| w.id));
        order.extend(s.texts.iter().map(|t| t.id));
        order.extend(s.junctions.iter().map(|j| j.id));
        s.set_order(order);
        s
    }

    fn wire(id: u32, a: P, b: P) -> Wire {
        Wire { id: ElementId::from_u32(id), a, b, width: 1.0 }
    }

    #[test]
    fn a_moved_device_stays_one_device_and_a_new_wire_is_new() {
        let before = sheet(vec![dev(1, "-K1", [100.0, 200.0])], vec![wire(5, [0.0, 0.0], [0.0, 50.0])], vec![], vec![]);
        let mut moved = dev(1, "-K1", [120.0, 200.0]);
        moved.texts[0].at = Some([120.0, 200.0]);
        let after = sheet(vec![moved], vec![wire(5, [0.0, 0.0], [0.0, 50.0]), wire(9, [10.0, 0.0], [10.0, 50.0])], vec![], vec![]);
        let ops = diff(&before, &after);
        assert_eq!(
            ops,
            vec![
                Op { id: ElementId::from_u32(1), elem: Elem::Device { tag: "-K1".into(), class: Class::Coil }, act: Act::Move { by: [20.0, 0.0] } },
                Op { id: ElementId::from_u32(9), elem: Elem::Wire { a: [10.0, 0.0], b: [10.0, 50.0] }, act: Act::Add },
            ]
        );
        assert_eq!(ops[0].to_string(), "verschoben um (20, 0): Gerät -K1 (Spule) [1]");
        assert_eq!(ops[1].to_string(), "neu: Leitung (10, 0)–(10, 50) [9]");
        assert_eq!(count(&[Change::Page { page: 1, ops }]), Count { added: 1, removed: 0, changed: 1, pages: 0 });
    }

    #[test]
    fn a_new_tag_is_a_text_change_of_the_device_and_deletions_are_listed() {
        let t = FreeText { id: ElementId::from_u32(7), text: "alt".into(), at: [0.0, 0.0], size: 10.0, bold: false, font: String::new(), placement: None };
        let j = Junction { id: ElementId::from_u32(8), at: [5.0, 5.0] };
        let before = sheet(vec![dev(1, "-K1", [0.0, 0.0])], vec![wire(5, [0.0, 0.0], [0.0, 50.0])], vec![t.clone()], vec![j]);
        let after = sheet(vec![dev(1, "-K2", [0.0, 0.0])], vec![wire(5, [0.0, 0.0], [0.0, 80.0])], vec![FreeText { text: "neu".into(), ..t }], vec![]);
        let lines: Vec<String> = diff(&before, &after).iter().map(|o| o.to_string()).collect();
        assert_eq!(lines, vec!["„-K1“ → „-K2“: Gerät -K2 (Spule) [1]", "geändert: Leitung (0, 0)–(0, 80) [5]", "gelöscht: Verbindungspunkt (5, 5) [8]", "„alt“ → „neu“: Text „neu“ [7]",]);
    }

    #[test]
    fn same_sheet_has_no_ops_and_only_the_order_is_a_reorder() {
        let s = sheet(vec![dev(1, "-K1", [0.0, 0.0])], vec![wire(5, [0.0, 0.0], [0.0, 50.0])], vec![], vec![]);
        assert!(diff(&s, &s).is_empty());
        let mut back = s.clone();
        let mut order = back.order.clone();
        order.rotate_right(1);
        back.set_order(order);
        let ops = diff(&s, &back);
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].act, Act::Reorder);
    }

    #[test]
    fn the_summary_names_one_operation_or_counts() {
        let mv = Op { id: ElementId::from_u32(1), elem: Elem::Device { tag: "-K1".into(), class: Class::Coil }, act: Act::Move { by: [20.0, 0.0] } };
        assert_eq!(summary(&[Change::Page { page: 3, ops: vec![mv.clone()] }]), "Gerät -K1 (Spule) verschoben");
        let add = Op { id: ElementId::from_u32(9), elem: Elem::Junction { at: [0.0, 0.0] }, act: Act::Add };
        assert_eq!(summary(&[Change::Page { page: 3, ops: vec![mv, add] }]), "1 neu, 1 geändert");
        assert_eq!(summary(&[]), "");
    }

    #[test]
    fn lines_are_capped_and_name_the_page_when_there_are_several() {
        let ops: Vec<Op> = (1..=5).map(|i| Op { id: ElementId::from_u32(i), elem: Elem::Junction { at: [0.0, i as f64] }, act: Act::Add }).collect();
        let l = lines(&[Change::AddPage { page: 12, title: "H12 Lüftung".into() }, Change::Page { page: 12, ops }], 3);
        assert_eq!(l, vec!["neues Blatt 12 „H12 Lüftung“", "Blatt 12, neu: Verbindungspunkt (0, 1) [1]", "Blatt 12, neu: Verbindungspunkt (0, 2) [2]", "… und 3 weitere"]);
    }
}
