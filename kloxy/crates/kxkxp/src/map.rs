//! Values of the files to values of the model and back.

use crate::file;
use kxmodel::edit::{Figure, Fill, Rgb, Stroke, TextLook};
use kxmodel::{
    Align, CableAttrs, ChannelAttrs, Class, ConductorAttrs, CoreColor, Field, FieldKind, IoClass, Known, ListOf, Origin, PageHeader, Potential, PotentialKind, Role, SheetBands, SheetKind, Signal,
    TableKind, TerminalKind,
};

pub fn origin(o: file::Origin) -> Origin {
    match o {
        file::Origin::Set => Origin::Set,
        file::Origin::Stored => Origin::Stored,
        file::Origin::Rule => Origin::Rule,
        file::Origin::Estimated => Origin::Estimated,
    }
}

pub fn origin_rec(o: Origin) -> file::Origin {
    match o {
        Origin::Set => file::Origin::Set,
        Origin::Stored => file::Origin::Stored,
        Origin::Rule => file::Origin::Rule,
        Origin::Estimated => file::Origin::Estimated,
    }
}

pub fn known<T, U>(k: &file::Known<T>, f: impl FnOnce(&T) -> U) -> Known<U> {
    Known::new(f(&k.value), origin(k.origin))
}

pub fn known_rec<T, U>(k: &Known<T>, f: impl FnOnce(&T) -> U) -> file::Known<U> {
    file::Known { value: f(&k.value), origin: origin_rec(k.origin) }
}

/// A known value read back; `None` when `f` cannot read it.
fn known_opt<T, U>(k: &file::Known<T>, f: impl FnOnce(&T) -> Option<U>) -> Option<Known<U>> {
    f(&k.value).map(|v| Known::new(v, origin(k.origin)))
}

pub fn attrs(a: &file::DeviceAttrs) -> kxmodel::DeviceAttrs {
    kxmodel::DeviceAttrs { foreign: a.foreign, options: a.options.clone(), addons: a.addons.clone(), seat: a.seat.as_ref().map(|s| (kxmodel::DeviceId::from_i64(s.carrier), s.slot.clone())) }
}

pub fn attrs_rec(a: &kxmodel::DeviceAttrs) -> file::DeviceAttrs {
    file::DeviceAttrs { foreign: a.foreign, options: a.options.clone(), addons: a.addons.clone(), seat: a.seat.as_ref().map(|(c, slot)| file::SeatRec { carrier: c.as_i64(), slot: slot.clone() }) }
}

pub fn class(c: file::Class) -> Class {
    match c {
        file::Class::Terminal => Class::Terminal,
        file::Class::Cable => Class::Cable,
        file::Class::Protection => Class::Protection,
        file::Class::Coil => Class::Coil,
        file::Class::Switch => Class::Switch,
        file::Class::Motor => Class::Field(FieldKind::Motor),
        file::Class::Sensor => Class::Field(FieldKind::Sensor),
        file::Class::Actuator => Class::Field(FieldKind::Actuator),
        file::Class::Heater => Class::Field(FieldKind::Heater),
        file::Class::PlcChannel => Class::PlcChannel,
        file::Class::PlcModule => Class::PlcModule,
        file::Class::Break => Class::Break,
        file::Class::Equipment => Class::Equipment,
        file::Class::Other => Class::Other,
    }
}

pub fn class_rec(c: Class) -> file::Class {
    match c {
        Class::Terminal => file::Class::Terminal,
        Class::Cable => file::Class::Cable,
        Class::Protection => file::Class::Protection,
        Class::Coil => file::Class::Coil,
        Class::Switch => file::Class::Switch,
        Class::Field(FieldKind::Motor) => file::Class::Motor,
        Class::Field(FieldKind::Sensor) => file::Class::Sensor,
        Class::Field(FieldKind::Actuator) => file::Class::Actuator,
        Class::Field(FieldKind::Heater) => file::Class::Heater,
        Class::PlcChannel => file::Class::PlcChannel,
        Class::PlcModule => file::Class::PlcModule,
        Class::Break => file::Class::Break,
        Class::Equipment => file::Class::Equipment,
        Class::Other => file::Class::Other,
    }
}

pub fn role(r: file::Role) -> Role {
    match r {
        file::Role::Main => Role::Main,
        file::Role::Part => Role::Part,
        file::Role::Linked => Role::Linked,
        file::Role::LinkedPart => Role::LinkedPart,
        file::Role::Other => Role::Other,
    }
}

pub fn role_rec(r: Role) -> file::Role {
    match r {
        Role::Main => file::Role::Main,
        Role::Part => file::Role::Part,
        Role::Linked => file::Role::Linked,
        Role::LinkedPart => file::Role::LinkedPart,
        Role::Other => file::Role::Other,
    }
}

pub fn sheet_kind(k: file::SheetKind) -> SheetKind {
    match k {
        file::SheetKind::Electrical => SheetKind::Electrical,
        file::SheetKind::Principle => SheetKind::Principle,
        file::SheetKind::List => SheetKind::List,
    }
}

pub fn sheet_kind_rec(k: SheetKind) -> file::SheetKind {
    match k {
        SheetKind::Electrical => file::SheetKind::Electrical,
        SheetKind::Principle => file::SheetKind::Principle,
        SheetKind::List => file::SheetKind::List,
    }
}

pub fn terminal(k: file::TerminalKind) -> TerminalKind {
    match k {
        file::TerminalKind::Through => TerminalKind::Through,
        file::TerminalKind::Disconnect => TerminalKind::Disconnect,
        file::TerminalKind::Fuse => TerminalKind::Fuse,
        file::TerminalKind::Pe => TerminalKind::PE,
        file::TerminalKind::N => TerminalKind::N,
    }
}

pub fn terminal_rec(k: TerminalKind) -> file::TerminalKind {
    match k {
        TerminalKind::Through => file::TerminalKind::Through,
        TerminalKind::Disconnect => file::TerminalKind::Disconnect,
        TerminalKind::Fuse => file::TerminalKind::Fuse,
        TerminalKind::PE => file::TerminalKind::Pe,
        TerminalKind::N => file::TerminalKind::N,
    }
}

pub fn potential_kind(k: file::PotentialKind) -> PotentialKind {
    match k {
        file::PotentialKind::L1 => PotentialKind::L1,
        file::PotentialKind::L2 => PotentialKind::L2,
        file::PotentialKind::L3 => PotentialKind::L3,
        file::PotentialKind::N => PotentialKind::N,
        file::PotentialKind::Pe => PotentialKind::PE,
        file::PotentialKind::Pen => PotentialKind::PEN,
        file::PotentialKind::DcPlus => PotentialKind::DcPlus,
        file::PotentialKind::DcZero => PotentialKind::DcZero,
        file::PotentialKind::Other => PotentialKind::Other,
    }
}

pub fn potential_kind_rec(k: PotentialKind) -> file::PotentialKind {
    match k {
        PotentialKind::L1 => file::PotentialKind::L1,
        PotentialKind::L2 => file::PotentialKind::L2,
        PotentialKind::L3 => file::PotentialKind::L3,
        PotentialKind::N => file::PotentialKind::N,
        PotentialKind::PE => file::PotentialKind::Pe,
        PotentialKind::PEN => file::PotentialKind::Pen,
        PotentialKind::DcPlus => file::PotentialKind::DcPlus,
        PotentialKind::DcZero => file::PotentialKind::DcZero,
        PotentialKind::Other => file::PotentialKind::Other,
    }
}

pub fn potential(p: &file::PotentialRec) -> Potential {
    Potential { name: known(&p.name, |n| n.clone()), kind: known(&p.kind, |k| potential_kind(*k)), volts: p.volts.as_ref().map(|v| known(v, |x| *x)) }
}

pub fn potential_rec(id: u32, p: &Potential) -> file::PotentialRec {
    file::PotentialRec { id, name: known_rec(&p.name, |n| n.clone()), kind: known_rec(&p.kind, |k| potential_kind_rec(*k)), volts: p.volts.as_ref().map(|v| known_rec(v, |x| *x)) }
}

pub fn align(a: file::Align) -> Align {
    match a {
        file::Align::Left => Align::Left,
        file::Align::Center => Align::Center,
        file::Align::Right => Align::Right,
    }
}

pub fn align_rec(a: Align) -> file::Align {
    match a {
        Align::Left => file::Align::Left,
        Align::Center => file::Align::Center,
        Align::Right => file::Align::Right,
    }
}

pub fn table_kind(k: file::TableKind) -> TableKind {
    match k {
        file::TableKind::Pages => TableKind::List(ListOf::Pages),
        file::TableKind::Parts => TableKind::List(ListOf::Parts),
        file::TableKind::Terminals => TableKind::List(ListOf::Terminals),
        file::TableKind::Cables => TableKind::List(ListOf::Cables),
        file::TableKind::Cabinet => TableKind::List(ListOf::Cabinet),
        file::TableKind::OtherList => TableKind::List(ListOf::Other),
        file::TableKind::Work => TableKind::Work,
    }
}

pub fn table_kind_rec(k: TableKind) -> file::TableKind {
    match k {
        TableKind::List(ListOf::Pages) => file::TableKind::Pages,
        TableKind::List(ListOf::Parts) => file::TableKind::Parts,
        TableKind::List(ListOf::Terminals) => file::TableKind::Terminals,
        TableKind::List(ListOf::Cables) => file::TableKind::Cables,
        TableKind::List(ListOf::Cabinet) => file::TableKind::Cabinet,
        TableKind::List(ListOf::Other) => file::TableKind::OtherList,
        TableKind::Work => file::TableKind::Work,
    }
}

pub fn form_kind(k: &file::FormKind) -> kxmodel::FormKind {
    match k {
        file::FormKind::Field(key) => kxmodel::FormKind::Field(key.clone()),
        file::FormKind::Logo => kxmodel::FormKind::Logo,
        file::FormKind::Other => kxmodel::FormKind::Other,
    }
}

pub fn form_kind_rec(k: &kxmodel::FormKind) -> file::FormKind {
    match k {
        kxmodel::FormKind::Field(key) => file::FormKind::Field(key.clone()),
        kxmodel::FormKind::Logo => file::FormKind::Logo,
        kxmodel::FormKind::Other => file::FormKind::Other,
    }
}

/// A text field as written in the files: `tag`, `type`, `desc`, `text1` …, `place`, `location`, `pin`, `note`,
/// `source`, `point`, `label`, `other:<name>`.
pub fn field_rec(f: &Field) -> String {
    match f {
        Field::Tag => "tag".into(),
        Field::Type => "type".into(),
        Field::Desc => "desc".into(),
        Field::Text(n) => format!("text{n}"),
        Field::Place => "place".into(),
        Field::Location => "location".into(),
        Field::Pin => "pin".into(),
        Field::Note => "note".into(),
        Field::Source => "source".into(),
        Field::Point => "point".into(),
        Field::Label => "label".into(),
        Field::Other(s) => format!("other:{s}"),
    }
}

pub fn field(s: &str) -> Field {
    match s {
        "tag" => Field::Tag,
        "type" => Field::Type,
        "desc" => Field::Desc,
        "place" => Field::Place,
        "location" => Field::Location,
        "pin" => Field::Pin,
        "note" => Field::Note,
        "source" => Field::Source,
        "point" => Field::Point,
        "label" => Field::Label,
        other => match other.strip_prefix("text").and_then(|n| n.parse::<u8>().ok()) {
            Some(n) => Field::Text(n),
            None => Field::Other(other.strip_prefix("other:").unwrap_or(other).to_string()),
        },
    }
}

pub fn color_rec(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

/// `#rrggbb`; anything else is black.
pub fn color(s: &str) -> Rgb {
    let h = s.trim().trim_start_matches('#');
    let byte = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(0);
    Rgb(byte(0), byte(2), byte(4))
}

pub fn stroke(s: &file::Stroke) -> Stroke {
    Stroke { width: s.width_pt, color: color(&s.color), dash: s.dash_pt.clone() }
}

pub fn stroke_rec(s: &Stroke) -> file::Stroke {
    file::Stroke { width_pt: s.width, color: color_rec(s.color), dash_pt: s.dash.clone() }
}

pub fn fill(f: &file::Fill) -> Fill {
    match f {
        file::Fill::None => Fill::None,
        file::Fill::Paper => Fill::Paper,
        file::Fill::Color(c) => Fill::Color(color(c)),
    }
}

pub fn fill_rec(f: Fill) -> file::Fill {
    match f {
        Fill::None => file::Fill::None,
        Fill::Paper => file::Fill::Paper,
        Fill::Color(c) => file::Fill::Color(color_rec(c)),
    }
}

pub fn figure(f: &file::Figure) -> Figure {
    match f {
        file::Figure::Rect { a, b } => Figure::Rect { a: *a, b: *b },
        file::Figure::RoundRect { a, b } => Figure::RoundRect { a: *a, b: *b },
        file::Figure::Oval { a, b } => Figure::Oval { a: *a, b: *b },
        file::Figure::Arc { from, to } => Figure::Arc { from: *from, to: *to },
        file::Figure::Polygon { points } => Figure::Polygon(points.clone()),
        file::Figure::Arrow { from, to } => Figure::Arrow { from: *from, to: *to },
    }
}

pub fn figure_rec(f: &Figure) -> file::Figure {
    match f {
        Figure::Rect { a, b } => file::Figure::Rect { a: *a, b: *b },
        Figure::RoundRect { a, b } => file::Figure::RoundRect { a: *a, b: *b },
        Figure::Oval { a, b } => file::Figure::Oval { a: *a, b: *b },
        Figure::Arc { from, to } => file::Figure::Arc { from: *from, to: *to },
        Figure::Polygon(points) => file::Figure::Polygon { points: points.clone() },
        Figure::Arrow { from, to } => file::Figure::Arrow { from: *from, to: *to },
    }
}

pub fn text_look(t: &file::TextLook) -> TextLook {
    TextLook {
        size: t.size_pt,
        font: t.font.clone(),
        bold: t.bold,
        italic: t.italic,
        color: color(&t.color),
        align: t.align.map(align),
        turn: t.turn_deg,
        line: t.line_spacing,
        spacing: t.char_spacing,
    }
}

pub fn text_look_rec(t: &TextLook) -> file::TextLook {
    file::TextLook {
        size_pt: t.size,
        font: t.font.clone(),
        bold: t.bold,
        italic: t.italic,
        color: color_rec(t.color),
        align: t.align.map(align_rec),
        turn_deg: t.turn,
        line_spacing: t.line,
        char_spacing: t.spacing,
    }
}

pub fn header(h: &file::Header) -> PageHeader {
    PageHeader { number: h.number.clone(), format: h.format.clone(), paper: h.paper, frame: h.frame, paths: h.paths, zero: h.zero, grid: h.grid_pt }
}

pub fn header_rec(h: &PageHeader) -> file::Header {
    file::Header { number: h.number.clone(), format: h.format.clone(), paper: h.paper, frame: h.frame, paths: h.paths, zero: h.zero, grid_pt: h.grid }
}

pub fn bands(b: &file::Bands) -> SheetBands {
    SheetBands { cable: b.cable_pt, device: b.device_pt }
}

pub fn bands_rec(b: &SheetBands) -> file::Bands {
    file::Bands { cable_pt: b.cable, device_pt: b.device }
}

pub fn conductor(c: &file::ConductorRec) -> ConductorAttrs {
    ConductorAttrs {
        cross_section_mm2: c.cross_section_mm2.as_ref().map(|k| known(k, |x| *x)),
        color: c.color.as_ref().and_then(|k| known_opt(k, |code| CoreColor::from_code(code))),
        core: c.core.as_ref().map(|k| known(k, |r| kxmodel::CoreRef { cable: kxmodel::CableId::from_i64(r.cable), core: r.core.clone() })),
    }
}

/// `None` when the conductor has no attribute.
pub fn conductor_rec(c: &ConductorAttrs) -> Option<file::ConductorRec> {
    let rec = file::ConductorRec {
        cross_section_mm2: c.cross_section_mm2.as_ref().map(|k| known_rec(k, |x| *x)),
        color: c.color.as_ref().map(|k| known_rec(k, |c| c.code().to_string())),
        core: c.core.as_ref().map(|k| known_rec(k, |r| file::CoreRefRec { cable: r.cable.as_i64(), core: r.core.clone() })),
    };
    (rec != file::ConductorRec::default()).then_some(rec)
}

/// The type data of a cable record.
pub fn cable_attrs(c: &file::CableRec) -> CableAttrs {
    CableAttrs {
        article: c.article.as_ref().map(|k| known(k, |x| x.clone())),
        text: c.text.as_ref().map(|k| known(k, |x| x.clone())),
        cores: c.cores.as_ref().map(|k| known(k, |x| *x)),
        cross_section_mm2: c.cross_section_mm2.as_ref().map(|k| known(k, |x| *x)),
        shielded: c.shielded.as_ref().map(|k| known(k, |x| *x)),
        from: c.from.as_ref().map(|k| known(k, cable_end)),
        to: c.to.as_ref().map(|k| known(k, cable_end)),
        length_m: c.length_m.as_ref().map(|k| known(k, |x| *x)),
        laying: c.laying.as_ref().map(|k| known(k, |x| x.clone())),
        purpose: c.purpose.as_ref().map(|k| known(k, |x| x.clone())),
        outer_diameter_mm: c.outer_diameter_mm.as_ref().map(|k| known(k, |x| *x)),
    }
}

/// The cores of a cable record, what was set at each.
pub fn cores(c: &file::CableRec) -> Vec<kxmodel::Core> {
    c.core_list
        .iter()
        .map(|k| kxmodel::Core {
            name: k.name.clone(),
            color: k.color.as_ref().and_then(|x| known_opt(x, |code| CoreColor::from_code(code))),
            cross_section_mm2: k.cross_section_mm2.as_ref().map(|x| known(x, |v| *v)),
            usage: k.usage.as_ref().and_then(|x| known_opt(x, |code| kxmodel::CoreUse::from_code(code))),
        })
        .collect()
}

fn core_rec(k: &kxmodel::Core) -> file::CoreRec {
    file::CoreRec {
        name: k.name.clone(),
        color: k.color.as_ref().map(|x| known_rec(x, |c| c.code().to_string())),
        cross_section_mm2: k.cross_section_mm2.as_ref().map(|x| known_rec(x, |v| *v)),
        usage: k.usage.as_ref().map(|x| known_rec(x, |u| u.code().to_string())),
    }
}

fn cable_end(e: &file::CableEnd) -> kxmodel::CableEnd {
    match e {
        file::CableEnd::Device(id) => kxmodel::CableEnd::Device(kxmodel::DeviceId::from_i64(*id)),
        file::CableEnd::Place(code) => kxmodel::CableEnd::Place(code.clone()),
    }
}

fn cable_end_rec(e: &kxmodel::CableEnd) -> file::CableEnd {
    match e {
        kxmodel::CableEnd::Device(id) => file::CableEnd::Device(id.as_i64()),
        kxmodel::CableEnd::Place(code) => file::CableEnd::Place(code.clone()),
    }
}

/// A cable as its record; its placements name it.
pub fn cable_rec(cable: &kxmodel::Cable) -> file::CableRec {
    let mut rec = file::CableRec { id: cable.id.as_i64(), tag: cable.tag.clone(), plant: cable.plant.clone(), place: cable.place.clone(), ..file::CableRec::default() };
    put_cable_data(&mut rec, &cable.attrs, &cable.cores);
    rec
}

/// Writes the data of a cable and of its single cores into its record; id, tag, plant and place stay.
pub fn put_cable_data(rec: &mut file::CableRec, c: &CableAttrs, cores: &[kxmodel::Core]) {
    rec.article = c.article.as_ref().map(|k| known_rec(k, |x| x.clone()));
    rec.text = c.text.as_ref().map(|k| known_rec(k, |x| x.clone()));
    rec.cores = c.cores.as_ref().map(|k| known_rec(k, |x| *x));
    rec.cross_section_mm2 = c.cross_section_mm2.as_ref().map(|k| known_rec(k, |x| *x));
    rec.shielded = c.shielded.as_ref().map(|k| known_rec(k, |x| *x));
    rec.from = c.from.as_ref().map(|k| known_rec(k, cable_end_rec));
    rec.to = c.to.as_ref().map(|k| known_rec(k, cable_end_rec));
    rec.length_m = c.length_m.as_ref().map(|k| known_rec(k, |x| *x));
    rec.laying = c.laying.as_ref().map(|k| known_rec(k, |x| x.clone()));
    rec.purpose = c.purpose.as_ref().map(|k| known_rec(k, |x| x.clone()));
    rec.outer_diameter_mm = c.outer_diameter_mm.as_ref().map(|k| known_rec(k, |x| *x));
    rec.core_list = cores.iter().map(core_rec).collect();
}

pub fn channel(c: &file::ChannelRec) -> ChannelAttrs {
    ChannelAttrs {
        address: c.address.as_ref().map(|k| known(k, |x| x.clone())),
        class: c.class.as_ref().and_then(|k| known_opt(k, |code| IoClass::parse(code))),
        signal: c.signal.as_ref().and_then(|k| known_opt(k, |code| Signal::from_code(code))),
    }
}

pub fn channel_rec(c: &ChannelAttrs) -> file::ChannelRec {
    file::ChannelRec {
        address: c.address.as_ref().map(|k| known_rec(k, |x| x.clone())),
        class: c.class.as_ref().map(|k| known_rec(k, |x| x.code().to_string())),
        signal: c.signal.as_ref().map(|k| known_rec(k, |x| x.code().to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_read_back_what_they_write() {
        for f in [Field::Tag, Field::Text(3), Field::Pin, Field::Label, Field::Other("sXyz".into())] {
            assert_eq!(field(&field_rec(&f)), f);
        }
        assert_eq!(color(&color_rec(Rgb(255, 16, 0))), Rgb(255, 16, 0));
        assert_eq!(color_rec(Rgb(255, 16, 0)), "#ff1000");
        for c in [Class::Terminal, Class::Field(FieldKind::Heater), Class::Other] {
            assert_eq!(class(class_rec(c)), c);
        }
        for k in [TableKind::Work, TableKind::List(ListOf::Terminals)] {
            assert_eq!(table_kind(table_kind_rec(k)), k);
        }
        let core = kxmodel::CoreRef { cable: kxmodel::CableId::from_i64(14), core: "3".into() };
        let c = ConductorAttrs { cross_section_mm2: Some(Known::set(2.5)), color: Some(Known::estimated(CoreColor::GreenYellow)), core: Some(Known::set(core)) };
        assert_eq!(conductor(&conductor_rec(&c).unwrap()), c);
        assert!(conductor_rec(&ConductorAttrs::default()).is_none());
        let ch = ChannelAttrs { address: Some(Known::stored("AS1.DI00".into())), class: Some(Known::estimated(IoClass::Ai)), signal: Some(Known::set(Signal::Ma4to20)) };
        assert_eq!(channel(&channel_rec(&ch)), ch);
    }

    #[test]
    fn a_cable_reads_back_its_type_data_and_what_was_set_at_its_cores() {
        let core = kxmodel::Core { name: "3".into(), color: Some(Known::set(CoreColor::Black)), cross_section_mm2: Some(Known::stored(1.5)), usage: Some(Known::set(kxmodel::CoreUse::Spare)) };
        let attrs = CableAttrs { article: Some(Known::set("NYM-J 5x1,5".into())), outer_diameter_mm: Some(Known::stored(10.5)), shielded: Some(Known::set(false)), ..CableAttrs::default() };
        let cable = kxmodel::Cable { id: kxmodel::CableId::from_i64(4), tag: "W4".into(), plant: String::new(), place: String::new(), attrs, cores: vec![core], placements: vec![] };
        let rec = cable_rec(&cable);
        assert_eq!((cable_attrs(&rec), cores(&rec)), (cable.attrs.clone(), cable.cores.clone()));
        assert!(cable_rec(&kxmodel::Cable { cores: vec![], ..cable }).core_list.is_empty(), "a cable without set cores stores none");
    }
}
