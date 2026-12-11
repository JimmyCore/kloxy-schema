//! An EWF symbol file as a `kxmodel::symbol::SymbolDefinition` and back.
//!
//! EWF states style values only where they change and lets them stay in effect for the objects that follow
//! (`style`). Reading resolves them: every drawing command and every text carries the look it is drawn in. Writing
//! states what the definition says for every object, so no object depends on the one before it.
//!
//! What a definition does not keep: the date in the header, the number of the preview, the length counts the format
//! derives itself (`Poly 11`, `OBJECTS 36`), the order of the style lines, and numbers beyond four
//! decimals. A symbol that has a part the model has no type for in a place where it needs one is refused with a message.

use crate::library::SymbolFile;
use crate::model::{field_from_kind, field_kind, KindCode};
use crate::num::parse_nums;
use crate::raw::{Line, Record};
use crate::style::{self, Attr, Style};
use crate::symdraw::{parse_shapes, shape_lines, Shape, ShapeKind};
use crate::symwrite::{header, FIELD_KINDS};
use crate::text::{decode, display_to_payload, payload_to_display};
use kxmodel::symbol::{Area, Component, Filling, Form, Graphic, Lettering, Look, Member, Paint, Slot, SlotPart, SlotText, SymbolDefinition, SymbolPin, SymbolPort, TextField, Unmodelled};
use kxmodel::{Family, Role, P};

/// The date every written symbol file carries in its header: the same definition always gives the same bytes.
const HEADER_DATE: &str = "01.01.2000 00:00:00";

/// What the kind string of a symbol file is for a role and a family.
pub fn kind_of(role: Role, family: &Family) -> String {
    let prefix = match role {
        Role::Main => "M",
        Role::Part => "m",
        Role::Linked => "L",
        Role::LinkedPart => "l",
        Role::Other => "",
    };
    format!("{prefix}{}", family.as_str())
}

/// A number with every decimal it has (the shortest text that reads back as the same number).
fn exact(v: f64) -> String {
    if !v.is_finite() || v == 0.0 {
        "0".into()
    } else {
        format!("{v}")
    }
}

/// Numbers after a key, a negative one without a space before it as EWF writes them.
fn key_nums(key: &str, vals: &[f64]) -> String {
    let mut s = format!("{key} ");
    for (i, v) in vals.iter().enumerate() {
        let t = exact(*v);
        if i > 0 && !t.starts_with('-') {
            s.push(' ');
        }
        s.push_str(&t);
    }
    s
}

fn num(st: &Style, a: Attr) -> Result<Option<f64>, String> {
    st.get(a).map(|v| v.trim().parse::<f64>().map_err(|_| format!("{}: «{v}» ist keine Zahl", a.key()))).transpose()
}

fn whole<T: TryFrom<i64>>(st: &Style, a: Attr) -> Result<Option<T>, String> {
    st.get(a).map(|v| v.trim().parse::<i64>().ok().and_then(|n| T::try_from(n).ok()).ok_or_else(|| format!("{}: «{v}» ist keine ganze Zahl", a.key()))).transpose()
}

fn paint(st: &Style, a: Attr) -> Result<Option<Paint>, String> {
    st.get(a)
        .map(|v| {
            let v = v.trim();
            if v == "0" {
                return Ok(Paint::Auto);
            }
            let hex = v.strip_prefix("&00").filter(|h| h.len() == 6 && h.is_ascii());
            hex.and_then(|h| Some(Paint::Rgb(u8::from_str_radix(&h[0..2], 16).ok()?, u8::from_str_radix(&h[2..4], 16).ok()?, u8::from_str_radix(&h[4..6], 16).ok()?)))
                .ok_or_else(|| format!("{}: «{v}» ist keine Farbe", a.key()))
        })
        .transpose()
}

fn dash(st: &Style) -> Result<Option<Vec<f64>>, String> {
    st.get(Attr::Lkind)
        .map(|v| {
            let parts: Result<Vec<f64>, _> = v.trim().split('_').map(str::parse::<f64>).collect();
            let parts = parts.map_err(|_| format!("lkind: «{v}» ist kein Strichmuster"))?;
            Ok(if parts == [0.0] { Vec::new() } else { parts })
        })
        .transpose()
}

fn filling(st: &Style) -> Option<Filling> {
    st.get(Attr::Fkind).map(|v| match v.trim() {
        "0" => Filling::Clear,
        "1" => Filling::Solid,
        t => t.parse::<u32>().map(Filling::Pattern).unwrap_or_else(|_| Filling::Hatch(t.to_string())),
    })
}

/// Which attributes a command depends on.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Stroke,
    Area,
    Text,
}

fn look_of(st: &Style, uses: Use) -> Result<Look, String> {
    let mut l = Look::default();
    if uses != Use::Text {
        l.dash = dash(st)?;
        l.cap = whole(st, Attr::Lcaps)?;
        l.join = whole(st, Attr::Ljoin)?;
        l.width = num(st, Attr::Lsize)?;
        l.stroke = paint(st, Attr::Lcolor)?;
    }
    if uses == Use::Area {
        l.fill = filling(st);
        l.fill_color = paint(st, Attr::Fcolor)?;
    }
    if uses != Use::Stroke {
        l.rotate = num(st, Attr::Rotate)?;
    }
    if uses == Use::Text {
        l.font = st.get(Attr::Tfont).map(|v| v.trim().to_string());
        l.face = whole(st, Attr::Tface)?;
        l.size = num(st, Attr::Tsize)?;
        l.just = whole(st, Attr::Tjust)?;
        l.spacing = num(st, Attr::Tline)?;
        l.color = paint(st, Attr::Tcolor)?;
        l.kern = num(st, Attr::Tkern)?;
    }
    Ok(l)
}

fn style_of(l: &Look) -> Style {
    let mut st = Style::default();
    if let Some(d) = &l.dash {
        st.set(Attr::Lkind, &if d.is_empty() { "0".to_string() } else { d.iter().map(|v| exact(*v)).collect::<Vec<_>>().join("_") });
    }
    let mut set = |a: Attr, v: Option<String>| {
        if let Some(v) = v {
            st.set(a, &v);
        }
    };
    set(Attr::Lcaps, l.cap.map(|v| v.to_string()));
    set(Attr::Ljoin, l.join.map(|v| v.to_string()));
    set(Attr::Lsize, l.width.map(exact));
    set(Attr::Lcolor, l.stroke.map(color_text));
    set(
        Attr::Fkind,
        l.fill.as_ref().map(|f| match f {
            Filling::Clear => "0".into(),
            Filling::Solid => "1".into(),
            Filling::Pattern(n) => n.to_string(),
            Filling::Hatch(h) => h.clone(),
        }),
    );
    set(Attr::Fcolor, l.fill_color.map(color_text));
    set(Attr::Tfont, l.font.clone());
    set(Attr::Tface, l.face.map(|v| v.to_string()));
    set(Attr::Tsize, l.size.map(exact));
    set(Attr::Tjust, l.just.map(|v| v.to_string()));
    set(Attr::Tline, l.spacing.map(exact));
    set(Attr::Tcolor, l.color.map(color_text));
    set(Attr::Rotate, l.rotate.map(exact));
    set(Attr::Tkern, l.kern.map(exact));
    st
}

fn color_text(p: Paint) -> String {
    match p {
        Paint::Auto => "0".into(),
        Paint::Rgb(r, g, b) => format!("&00{r:02X}{g:02X}{b:02X}"),
    }
}

fn area(n: &[f64], what: &str) -> Result<Area, String> {
    match n {
        [a, b, c, d, ..] => Ok([*a, *b, *c, *d]),
        _ => Err(format!("{what}: vier Zahlen erwartet")),
    }
}

fn point(n: &[f64], what: &str) -> Result<P, String> {
    match n {
        [a, b, ..] => Ok([*a, *b]),
        _ => Err(format!("{what}: zwei Zahlen erwartet")),
    }
}

fn payload_text(l: &Line) -> String {
    l.payload.as_ref().map(|p| payload_to_display(&decode(p))).unwrap_or_default()
}

fn graphic(s: &Shape) -> Result<Graphic, String> {
    let n = s.nums();
    let name = |k: &str| k.to_string();
    let (form, uses) = match &s.kind {
        ShapeKind::Line => (Form::Line { from: point(&n, "Line")?, to: point(n.get(2..).unwrap_or(&[]), "Line")? }, Use::Stroke),
        ShapeKind::Rect => (Form::Rect { area: area(&n, "Rect")? }, Use::Area),
        ShapeKind::Oval => (Form::Oval { area: area(&n, "Oval")? }, Use::Area),
        ShapeKind::Text => {
            let text = s.lines.get(1).map(payload_text).unwrap_or_default();
            (Form::Text { area: area(&n, "Text")?, text }, Use::Text)
        }
        ShapeKind::Other(k) => match k.as_str() {
            "RRect" => (Form::RoundRect { area: area(&n, "RRect")? }, Use::Area),
            "Arc" if n.len() >= 6 => (Form::Arc { area: area(&n, "Arc")?, start: n[4], sweep: n[5] }, Use::Area),
            "Comp" => {
                let component = match s.lines.get(1).map(|l| l.value_str()).as_deref().map(str::trim) {
                    Some("rail") => Component::Rail,
                    Some("cond") => Component::Conduit,
                    other => return Err(format!("Bauteil «{}» nicht abgebildet", other.unwrap_or(""))),
                };
                (Form::Component { component, area: area(&n, "Comp")? }, Use::Area)
            }
            "Point" => (Form::Dot { at: point(&n, "Point")? }, Use::Stroke),
            "Poly" => (Form::Poly { points: s.points() }, Use::Area),
            "CPath" => (Form::Bezier { points: s.points() }, Use::Area),
            "QPath" => (Form::Spline { points: s.points() }, Use::Area),
            k => return Err(format!("Zeichenbefehl «{}» nicht abgebildet", name(k))),
        },
    };
    let mut radius = None;
    for l in &s.pre {
        match (l.key_str(), parse_nums(l.value()).first()) {
            ("radius", Some(r)) => radius = Some(*r),
            _ => return Err(format!("Zeile «{}» in der Zeichnung nicht abgebildet", decode(&l.text))),
        }
    }
    Ok(Graphic { form, radius, look: look_of(&s.style, uses)? })
}

fn lettering(r: &Record, st: &Style) -> Result<Lettering, String> {
    let size = num(st, Attr::Tsize)?.unwrap_or(12.0);
    let area = r.get("rect").map(|l| parse_nums(l.value())).filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]]).unwrap_or([0.0, 0.0, 60.0, size]);
    Ok(Lettering { area, look: look_of(st, Use::Text)? })
}

fn record_text(r: &Record) -> String {
    r.get("text").map(payload_text).unwrap_or_default()
}

/// The time stamp of a symbol file (`secs`), 0 when it has none.
pub fn stamp_of(sym: &SymbolFile) -> u64 {
    sym.graphic.iter().find(|l| l.key() == b"secs").and_then(|l| l.value_str().trim().parse().ok()).unwrap_or(0)
}

/// The definition of a symbol file.
pub fn definition_of(sym: &SymbolFile) -> Result<SymbolDefinition, String> {
    let kind = KindCode::parse(&sym.kind());
    let mut def = SymbolDefinition { id: sym.id(), name: sym.name(), role: kind.role, family: kind.family(), device: sym.is_device(), frame: sym.frame(), ..Default::default() };
    def.stamp = stamp_of(sym);
    let stream: Vec<Line> = sym.graphic.iter().skip_while(|l| !l.is("stream")).skip(1).cloned().collect();
    for s in parse_shapes(&stream) {
        def.drawing.push(graphic(&s).map_err(|e| format!("{}: {e}", sym.id()))?);
    }
    let mut st = Style::initial();
    for r in &sym.objects {
        let k = r.head_value();
        style::apply(r, &k, &mut st);
        style::apply_inner(r, &k, &mut st);
        let at = |key: &str| r.get(key).map(|l| parse_nums(l.value())).filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]);
        let text_of = || -> Result<Lettering, String> { lettering(r, &st) };
        match k.as_str() {
            "Symb" => def.article_group = r.get_str("typ").map(|t| t.trim().to_string()).unwrap_or_default(),
            "sPnt" => {
                def.order.push(Member::Port(def.ports.len() as u32));
                let look = if r.lines.iter().any(|l| Attr::from_key(l.key()).is_some()) { Some(look_of(&st, Use::Text)?) } else { None };
                def.ports.push(SymbolPort { at: at("pt").unwrap_or([0.0, 0.0]), look });
            }
            "sAns" => {
                def.order.push(Member::Pin(def.pins.len() as u32));
                def.pins.push(SymbolPin { name: record_text(r), at: at("pt").unwrap_or([0.0, 0.0]), lettering: text_of()? });
            }
            "sQue" => {
                def.order.push(Member::Slot(def.slots.len() as u32));
                def.slots.push(Slot { contact: r.get_str("kind").unwrap_or_default().trim().to_string(), lettering: text_of()?, parts: Vec::new() });
            }
            "qPin" | "qBez" => {
                let index = r.get_str("kind").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                let part = SlotText { index, lettering: text_of()?, text: record_text(r) };
                let slot = def.slots.last_mut().ok_or_else(|| format!("{}: {k} ohne Anschlussplatz davor", sym.id()))?;
                slot.parts.push(if k == "qPin" { SlotPart::Pin(part) } else { SlotPart::Label(part) });
            }
            "Work" => {
                if r.lines.iter().any(|l| l.payload.is_some()) {
                    return Err(format!("{}: Schrankansicht mit Text nicht abgebildet", sym.id()));
                }
                def.unmodelled.push(Unmodelled { kind: k.clone(), lines: r.lines.iter().map(|l| decode(&l.text)).collect() });
            }
            f if FIELD_KINDS.contains(&f) => {
                let field = field_from_kind(f).ok_or_else(|| format!("{}: Feld {f} nicht abgebildet", sym.id()))?;
                def.order.push(Member::Field(def.fields.len() as u32));
                def.fields.push(TextField { field, lettering: text_of()?, sample: record_text(r) });
            }
            other => return Err(format!("{}: Objekt {other} nicht abgebildet", sym.id())),
        }
    }
    def.article_group = def.article_group.trim().to_string();
    Ok(def)
}

fn shape_of(g: &Graphic) -> Shape {
    let shape = |kind: ShapeKind, lines: Vec<Line>| Shape { kind, style: style_of(&g.look), pre: g.radius.map(|r| vec![Line::new(format!("radius {}", exact(r)))]).unwrap_or_default(), lines };
    let pts = |key: &str, points: &[P]| -> Vec<Line> {
        let mut v = vec![Line::new(format!("{key} {}", points.len()))];
        v.extend(points.iter().map(|p| Line::new(key_nums("pt", p))));
        v.push(Line::new("end"));
        v
    };
    let other = |k: &str| ShapeKind::Other(k.to_string());
    match &g.form {
        Form::Line { from, to } => shape(ShapeKind::Line, vec![Line::new(key_nums("Line", &[from[0], from[1], to[0], to[1]]))]),
        Form::Rect { area } => shape(ShapeKind::Rect, vec![Line::new(key_nums("Rect", area))]),
        Form::Oval { area } => shape(ShapeKind::Oval, vec![Line::new(key_nums("Oval", area))]),
        Form::RoundRect { area } => shape(other("RRect"), vec![Line::new(key_nums("RRect", area))]),
        Form::Arc { area, start, sweep } => shape(other("Arc"), vec![Line::new(key_nums("Arc", &[area[0], area[1], area[2], area[3], *start, *sweep]))]),
        Form::Poly { points } => shape(other("Poly"), pts("Poly", points)),
        Form::Bezier { points } => shape(other("CPath"), pts("CPath", points)),
        Form::Spline { points } => shape(other("QPath"), pts("QPath", points)),
        Form::Dot { at } => shape(other("Point"), vec![Line::new(key_nums("Point", at))]),
        Form::Component { component, area } => {
            let name = if *component == Component::Rail { "rail" } else { "cond" };
            shape(other("Comp"), vec![Line::new(key_nums("rect", area)), Line::new(format!("Comp {name}"))])
        }
        Form::Text { area, text } => shape(ShapeKind::Text, vec![Line::new(key_nums("rect", area)), Line::with_payload("Text", display_to_payload(text).into_bytes())]),
    }
}

/// The text attributes of a look as the lines an object states.
fn text_lines(rec: &mut Record, l: &Lettering) {
    let st = style_of(&l.look);
    for a in [Attr::Tfont, Attr::Tface, Attr::Tsize, Attr::Tjust, Attr::Tline, Attr::Tcolor, Attr::Rotate, Attr::Tkern] {
        if let Some(v) = st.get(a) {
            rec.lines.push(Line::new(format!("{} {}", a.key(), a.format_value(v))));
        }
    }
}

fn object(kind: &str, l: &Lettering, text: &str, pt: Option<P>, key_kind: Option<String>) -> Record {
    let mut r = Record::new(format!("Obj {kind}"));
    text_lines(&mut r, l);
    if let Some(p) = pt {
        r.lines.push(Line::new(key_nums("pt", &p)));
    }
    if let Some(k) = key_kind {
        r.lines.push(Line::new(format!("kind {k}")));
    }
    r.lines.push(Line::new(key_nums("rect", &l.area)));
    if !text.is_empty() {
        r.lines.push(Line::with_payload("text", display_to_payload(text).into_bytes()));
    }
    r
}

/// The bytes of the symbol file of `def`: the same definition always gives the same bytes.
pub fn definition_bytes(def: &SymbolDefinition) -> Vec<u8> {
    let kind = kind_of(def.role, &def.family);
    let mut out = header(HEADER_DATE);
    fn line(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(s.as_bytes());
        out.push(b'\n');
    }
    line(&mut out, "PREVIEW pdf");
    line(&mut out, "END");
    line(&mut out, "GRAPHIC");
    line(&mut out, &format!("symbol {}", def.id));
    line(&mut out, &format!("secs {}", def.stamp));
    if !kind.is_empty() {
        line(&mut out, &format!("kind {kind}"));
    }
    line(&mut out, "unit pt");
    line(&mut out, "scale 0");
    line(&mut out, &key_nums("frame", &def.frame));
    line(&mut out, &format!("name {}", def.name));
    line(&mut out, "stream");
    line(&mut out, "pt 0 0");
    let shapes: Vec<Shape> = def.drawing.iter().map(shape_of).collect();
    for l in shape_lines(&shapes) {
        l.write(&mut out);
    }
    line(&mut out, "End");
    line(&mut out, "END");
    let mut objects: Vec<Record> = Vec::new();
    for u in &def.unmodelled {
        let mut r = Record::new(format!("Obj {}", u.kind));
        r.lines = u.lines.iter().map(|l| Line::new(l.as_bytes())).collect();
        objects.push(r);
    }
    let cabinet = def.unmodelled.iter().any(|u| u.kind == "Work");
    if def.device && !cabinet {
        let mut r = Record::new("Obj Symb");
        r.lines.push(Line::new("pt 0 0"));
        if !kind.is_empty() {
            r.lines.push(Line::new(format!("kind {kind}")));
        }
        r.lines.push(Line::new(key_nums("rect", &def.frame)));
        if !def.article_group.is_empty() {
            r.lines.push(Line::new(format!("typ {}", def.article_group)));
        }
        objects.push(r);
    }
    let field = |f: &TextField| {
        let key = field_kind(&f.field);
        let key_kind = match key.as_str() {
            "sTyp" => Some("typ".to_string()),
            "sBez" | "sTx1" | "sTx2" | "sTx3" | "sTx4" => Some("0".to_string()),
            _ => None,
        };
        object(&key, &f.lettering, &f.sample, None, key_kind)
    };
    for m in def.members() {
        match m {
            Member::Port(i) => {
                let port = &def.ports[i as usize];
                let mut r = Record::new("Obj sPnt");
                if let Some(look) = &port.look {
                    text_lines(&mut r, &Lettering { area: [0.0; 4], look: look.clone() });
                }
                r.lines.push(Line::new(key_nums("pt", &port.at)));
                objects.push(r);
            }
            Member::Field(i) => objects.push(field(&def.fields[i as usize])),
            Member::Pin(i) => {
                let p = &def.pins[i as usize];
                objects.push(object("sAns", &p.lettering, &p.name, Some(p.at), Some(i.to_string())));
            }
            Member::Slot(i) => {
                let s = &def.slots[i as usize];
                objects.push(object("sQue", &s.lettering, "", None, Some(s.contact.clone())));
                for part in &s.parts {
                    let (key, t) = match part {
                        SlotPart::Pin(t) => ("qPin", t),
                        SlotPart::Label(t) => ("qBez", t),
                    };
                    objects.push(object(key, &t.lettering, &t.text, None, Some(t.index.to_string())));
                }
            }
        }
    }
    line(&mut out, &format!("OBJECTS {}", objects.len()));
    for r in &objects {
        r.write(&mut out);
    }
    line(&mut out, "END");
    if def.article_group.is_empty() {
        line(&mut out, "TYPES 0");
    } else {
        line(&mut out, "TYPES 1");
        line(&mut out, &format!("typ {}", def.article_group));
    }
    line(&mut out, "END");
    line(&mut out, "EOF");
    out
}

/// The symbol file of `def`, read again from its bytes.
pub fn symbol_file_of(def: &SymbolDefinition) -> Result<SymbolFile, String> {
    SymbolFile::parse(&definition_bytes(def)).map_err(|e| format!("Symbol {} nicht lesbar: {e}", def.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symwrite::{symbol_bytes, FieldSpec, PinSpec, SymbolSpec};

    #[test]
    fn the_kind_is_made_of_role_and_family() {
        for kind in ["MGer_M", "mKle_X", "LKon_NS", "lAbb_nxt", "MMod_D", "MZus", "Zus_x", ""] {
            let k = KindCode::parse(kind);
            assert_eq!(kind_of(k.role, &k.family()), kind);
        }
    }

    #[test]
    fn a_written_symbol_reads_into_its_definition_and_back() {
        let spec = SymbolSpec {
            id: "FHB001".into(),
            name: "Fühler".into(),
            kind: "MGer_B".into(),
            frame: [-12.0, -42.0, 44.0, 44.0],
            stream: vec!["Rect -10-40 40 30".into(), "Line 0 0 0-10".into()],
            typ: "<B-PASSIV>".into(),
            fields: vec![FieldSpec { kind: "sKen".into(), rect: [-120.0, -18.0, 108.0, 18.0], size: 18.0, just: 2, ..Default::default() }],
            pins: vec![PinSpec { name: "1".into(), pt: [0.0, 0.0], rect: [3.0, -12.0, 15.0, 12.0], ..Default::default() }],
            ..Default::default()
        };
        let def = definition_of(&SymbolFile::parse(&symbol_bytes(&spec)).unwrap()).unwrap();
        assert_eq!((def.id.as_str(), def.role, def.family.as_str(), def.article_group.as_str()), ("FHB001", Role::Main, "Ger_B", "<B-PASSIV>"));
        assert_eq!((def.drawing.len(), def.fields.len(), def.pin_list()), (2, 1, vec![("1".to_string(), [0.0, 0.0])]));
        let back = symbol_file_of(&def).unwrap();
        assert_eq!(definition_of(&back).unwrap(), def);
        assert_eq!((back.kind(), back.pins(), back.frame()), ("MGer_B".to_string(), vec![("1".to_string(), [0.0, 0.0])], [-12.0, -42.0, 44.0, 44.0]));
    }

    #[test]
    fn the_order_of_fields_and_pins_is_kept() {
        let field = |kind: &str| FieldSpec { kind: kind.into(), rect: [-120.0, -18.0, 108.0, 18.0], size: 18.0, ..Default::default() };
        let spec =
            SymbolSpec { id: "FHB002".into(), kind: "MGer_B".into(), fields: vec![field("sKen"), field("sTyp")], pins: vec![PinSpec { name: "1".into(), ..Default::default() }], ..Default::default() };
        let mut def = definition_of(&SymbolFile::parse(&symbol_bytes(&spec)).unwrap()).unwrap();
        // fields around the pin, as many library symbols have them
        def.order = vec![Member::Field(0), Member::Pin(0), Member::Field(1)];
        let back = definition_of(&symbol_file_of(&def).unwrap()).unwrap();
        assert_eq!(back.order, def.order);
        assert_eq!(back.members(), def.order);
    }

    #[test]
    fn a_port_keeps_the_text_look_it_states() {
        let mut def = SymbolDefinition { id: "FHP040".into(), role: Role::Part, device: true, frame: [-10.0, -10.0, 20.0, 20.0], ..Default::default() };
        let look = Look { font: Some("Helvetica".into()), size: Some(9.0), just: Some(1), ..Default::default() };
        def.ports = vec![SymbolPort { at: [1.0, 2.0], look: Some(look.clone()) }, SymbolPort { at: [3.0, 4.0], look: None }];
        let back = definition_of(&symbol_file_of(&def).unwrap()).unwrap();
        assert_eq!(back.ports[0].at, [1.0, 2.0]);
        assert_eq!(back.ports[0].look.as_ref().map(|l| (l.font.clone(), l.size, l.just)), Some((Some("Helvetica".to_string()), Some(9.0), Some(1))));
        assert_eq!(back.ports[1], def.ports[1]);
    }

    #[test]
    fn a_symbol_with_a_command_the_model_lacks_is_refused_with_a_message() {
        let bytes = symbol_bytes(&SymbolSpec { id: "X".into(), kind: "MGer_B".into(), stream: vec!["Wobble 1 2".into()], ..Default::default() });
        let e = definition_of(&SymbolFile::parse(&bytes).unwrap()).unwrap_err();
        assert!(e.contains("nicht abgebildet"), "{e}");
    }
}
