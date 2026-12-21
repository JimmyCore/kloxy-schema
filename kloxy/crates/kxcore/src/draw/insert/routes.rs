//! Bind each reviewed port to a unique pin of its generated part. Never look up a global tag.
use super::Drawn;
use kxkxp::{file::GeneratedRec, store::Project};
use kxmodel::{
    edit::{Book, History, Store, Stroke},
    ElementId, SheetId,
};
use kxsdk::api::{
    plant::assembly::{Connection, End},
    wiring::{
        connect::connect_pins,
        rails::{put_break, BreakSyms},
    },
};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Anchor {
    page: i64,
    sheet: SheetId,
    pin: ElementId,
    at: kxmodel::P,
}

fn anchor(s: &Project, rec: &GeneratedRec, end: &End) -> Result<Anchor, String> {
    let o = &end.origin;
    let mut parts = rec.parts.iter().filter(|p| p.aggregate == o.aggregate.code() && p.typical == o.typical && p.version == o.version && p.part == o.part);
    let (Some(part), None) = (parts.next(), parts.next()) else { return Err(format!("{} · Teil {} fehlt oder ist nicht eindeutig.", end.plant, o.part)) };
    let sheet = SheetId::from_u32(part.sheet);
    let page = s.sheets().into_iter().find(|p| s.sheet_numbered(p.number) == Some(sheet)).ok_or("Blatt fehlt.")?.number;
    let model = s.sheet(sheet).ok_or("Zeichnung fehlt.")?;
    let owns = |d: &kxmodel::Placement| part.elements.contains(&d.id.as_u32()) || d.members.iter().any(|id| part.elements.contains(&id.as_u32()));
    let mut pins = model
        .devices
        .iter()
        .filter(|d| owns(d) && !matches!(d.class, kxmodel::Class::Cable | kxmodel::Class::Terminal))
        .flat_map(|d| d.pins.iter().enumerate().map(move |(n, p)| (d, n, p)))
        .filter(|(_, _, p)| p.name.trim() == end.pin);
    let (Some((device, _, pin)), None) = (pins.next(), pins.next()) else { return Err(format!("{} · Anschluss {} fehlt oder ist mehrdeutig.", o.part, end.pin)) };
    let Some(field) = &end.field else {
        if device.class.is_field() && model.devices.iter().any(|d| owns(d) && d.class == kxmodel::Class::Cable) {
            return Err("Kabelbündel ohne bestätigte Einzelader.".into());
        }
        return Ok(Anchor { page, sheet, pin: pin.id, at: pin.at });
    };
    let id = field.terminal(&model, &Book::devices(s), pin.id, owns)?;
    let term = model.devices.iter().flat_map(|d| &d.pins).find(|p| p.id == id).ok_or("Klemmenanschluss fehlt.")?;
    Ok(Anchor { page, sheet, pin: id, at: term.at })
}

fn bridge(s: &mut Project, a: Anchor, b: Anchor) -> Result<Vec<ElementId>, String> {
    if a.sheet != b.sheet || a.pin == b.pin {
        return Err("Ungültiges Anschlusspaar.".into());
    }
    let m = s.sheet(a.sheet).ok_or("Blatt fehlt.")?;
    if m.net_of(a.pin).is_some() && m.net_of(a.pin) == m.net_of(b.pin) {
        return Ok(Vec::new());
    }
    Ok(connect_pins(s, a.page, [a.pin, b.pin], &Stroke::default(), 10.)?.wires)
}

fn continuation(s: &mut Project, a: Anchor, name: &str, onward: bool, syms: &BreakSyms) -> Result<Vec<ElementId>, String> {
    let sym = if onward { &syms.onward } else { &syms.back };
    let model = s.sheet(a.sheet).ok_or("Blatt fehlt.")?;
    let [x, y, w, h] = model.header.frame;
    let pos = [if onward { x + w - 30. } else { x + 30. }, a.at[1]];
    if w <= 60.
        || pos[1] < y + 10.
        || pos[1] > y + h - 10.
        || model.devices.iter().chain(&model.locked_devices).filter_map(|d| d.frame).any(|[l, t, r, b]| l - 10. <= pos[0] && pos[0] <= r + 10. && t - 10. <= pos[1] && pos[1] <= b + 10.)
    {
        return Err("Kein freier Platz für den Blattverweis.".into());
    }
    put_break(s, (a.page, a.sheet), sym, pos, name, onward);
    let points = s.break_points();
    let point = points.iter().find(|b| b.page == a.page && b.onward == onward && b.potential == name).ok_or("Blattverweis fehlt.")?;
    let m = s.sheet(a.sheet).ok_or("Blatt fehlt.")?;
    let d = m.devices.iter().find(|d| d.placement == Some(point.id)).ok_or("Verweissymbol fehlt.")?;
    let [pin] = d.pins.as_slice() else { return Err("Verweis ohne eindeutigen Anschluss.".into()) };
    let mut objects = d.members.clone();
    objects.extend(bridge(s, a, Anchor { pin: pin.id, at: pin.at, ..a })?);
    Ok(objects)
}

fn wire(s: &mut Project, ends: &[Anchor], name: &str, syms: Option<&BreakSyms>) -> Result<BTreeMap<i64, Vec<ElementId>>, String> {
    let mut grouped = BTreeMap::<i64, Vec<Anchor>>::new();
    for &a in ends {
        grouped.entry(a.page).or_default().push(a);
    }
    let mut made = BTreeMap::<i64, Vec<ElementId>>::new();
    let first = *grouped.keys().next().ok_or("Keine Anschlüsse.")?;
    let last = *grouped.keys().next_back().unwrap();
    if first != last && s.break_points().iter().any(|b| b.potential == name) {
        return Err("Blattverweis bereits belegt.".into());
    }
    for (page, anchors) in grouped {
        let ids = made.entry(page).or_default();
        for pair in anchors.windows(2) {
            ids.extend(bridge(s, pair[0], pair[1])?);
        }
        for (required, onward) in [(page != first, false), (page != last, true)] {
            if required {
                ids.extend(continuation(s, anchors[0], name, onward, syms.ok_or("Verweissymbole fehlen.")?)?);
            }
        }
    }
    if first != last {
        s.link_potential(name).map_err(String::from)?;
    }
    Ok(made)
}

fn verified(s: &Project, ends: &[Anchor], name: &str) -> Result<(), String> {
    let mut nets = BTreeMap::new();
    for a in ends {
        let m = s.sheet(a.sheet).ok_or("Blatt fehlt.")?;
        let net = m.net_of(a.pin).ok_or("Anschluss ohne Netz.")?;
        if nets.insert(a.page, (a.sheet, net)).is_some_and(|old| old != (a.sheet, net)) {
            return Err("Anschlüsse nicht verbunden.".into());
        }
    }
    if nets.len() <= 1 {
        return Ok(());
    }
    let points = s.break_points().into_iter().filter(|b| b.potential == name).collect::<Vec<_>>();
    if points.len() != 2 * (nets.len() - 1) {
        return Err("Blattverweise fehlen oder sind mehrfach belegt.".into());
    }
    let pairs = kxmodel::breaks::pair(&points);
    let pages = nets.keys().copied().collect::<Vec<_>>();
    for span in pages.windows(2) {
        let mut previous = None;
        for (&page, onward) in span.iter().zip([true, false]) {
            let point = points.iter().find(|p| p.page == page && p.onward == onward).ok_or("Blattverweis fehlt.")?;
            if !onward && !pairs.iter().any(|p| p.id == point.id && p.across == previous && previous.is_some()) {
                return Err("Falsches Verweisziel.".into());
            }
            previous = Some(point.id);
            let (sheet, net) = nets[&page];
            let m = s.sheet(sheet).ok_or("Blatt fehlt.")?;
            let d = m.devices.iter().find(|d| d.placement == Some(point.id)).ok_or("Verweis fehlt.")?;
            if d.pins.len() != 1 || m.net_of(d.pins[0].id) != Some(net) {
                return Err("Verweis nicht angeschlossen.".into());
            }
        }
    }
    Ok(())
}

pub(in crate::draw::insert) fn check(s: &Project, rec: &GeneratedRec, link: &Connection) -> Result<(), String> {
    let ends = link.ends.iter().map(|e| anchor(s, rec, e)).collect::<Result<Vec<_>, _>>()?;
    verified(s, &ends, &link.id)
}

pub(super) fn route(s: &mut Project, rec: &GeneratedRec, link: &Connection, syms: Option<&BreakSyms>, drawn: &mut [Drawn]) -> Result<(), String> {
    let ends = link.ends.iter().map(|e| anchor(s, rec, e)).collect::<Result<Vec<_>, _>>()?;
    let mut owners = BTreeMap::new();
    for (end, a) in link.ends.iter().zip(&ends) {
        if let Some(i) = drawn.iter().position(|d| d.origin == end.origin) {
            owners.insert(a.page, i);
        }
    }
    if owners.is_empty() {
        return verified(s, &ends, &link.id);
    }
    if link.ends.iter().any(|e| !drawn.iter().any(|d| d.origin == e.origin)) {
        return Err("Bestehendes Blatt braucht eine separate Freigabe.".into());
    }
    let mark = s.mark();
    match wire(s, &ends, &link.id, syms).and_then(|pages| verified(s, &ends, &link.id).map(|()| pages)) {
        Ok(pages) => {
            for (page, ids) in pages {
                drawn[owners[&page]].elements.extend(ids);
            }
            Ok(())
        }
        Err(e) => {
            s.rewind(mark);
            Err(e)
        }
    }
}

#[test]
fn repeated_tags_on_two_pages_keep_their_own_pins_and_link_only_through_a_paired_reference() {
    use crate::workspace::Workspace;
    use kxsdk::api::plant::generate::Origin;
    let _settings = crate::settings::SettingsHere::enter();
    let sample = kxtest::Projekt::mehrzweckhalle("cross-page-pair");
    let mut w = Workspace::open(sample.path());
    let form = w.doc.structure_info().default_form;
    let name = w.doc.book.search("Schütz", false, 5)[0].id.clone();
    let symbol = w.doc.book.named_definition(&name).unwrap();
    let syms = w.doc.rail_break_syms().unwrap();
    let mut rec = GeneratedRec::default();
    let mut drawn = Vec::new();
    let mut link = Connection { id: "Test-R01".into(), version: 1, ends: Vec::new() };
    let first = w.doc.next_page_num();
    w.page_new(first, "Verbindung", &form).unwrap();
    let second = w.doc.next_page_num();
    w.page_new(second, "Verbindung", &form).unwrap();
    for n in 1..=3 {
        let page = if n == 1 { first } else { second };
        let k = w.doc.kloxy.as_mut().unwrap();
        let sheet = k.open_sheet(page).unwrap();
        let [x, y, width, height] = k.sheet(sheet).unwrap().header.frame;
        let shift = if n == 3 { 140. } else { 0. };
        let elements = kxsdk::api::ops::place(k, page, &symbol, [x + width / 2. + shift, y + height / 2.], Some(if n == 3 { "-K2" } else { "-K1" })).unwrap();
        let origin = Origin { aggregate: kxproject::ObjectId::Aggregate(kxproject::Id::from_u32(n)), typical: "pump".into(), part: "coil".into(), version: 1 };
        rec.parts.push(kxkxp::file::GeneratedPart {
            plant: format!("H{n}"),
            equipment: Default::default(),
            aggregate: origin.aggregate.code(),
            typical: origin.typical.clone(),
            version: 1,
            part: origin.part.clone(),
            sheet: sheet.as_u32(),
            elements: elements.iter().map(|e| e.as_u32()).collect(),
            script: String::new(),
            drawn: String::new(),
        });
        link.ends.push(End { field: None, origin: origin.clone(), pin: format!("A{}", n.min(2)), point: "R".into(), plant: format!("H{n}"), example: "reviewed".into() });
        drawn.push(Drawn { origin, sheet: page, elements, look: String::new(), script: String::new() });
    }
    let k = w.doc.kloxy.as_mut().unwrap();
    let existing = k.break_points();
    let before = existing.len();
    assert!(route(k, &rec, &link, None, &mut drawn).is_err());
    assert_eq!(k.break_points().len(), before);
    route(k, &rec, &link, Some(&syms), &mut drawn).unwrap();
    check(k, &rec, &link).unwrap();
    route(k, &rec, &link, None, &mut []).unwrap();
    assert_eq!(k.break_points().len(), before + 2);
    assert_eq!(k.break_points().into_iter().filter(|b| b.potential != "Test-R01").collect::<Vec<_>>(), existing);
    link.ends[0].pin = "A2".into();
    assert!(check(k, &rec, &link).is_err());

    use crate::ai::evidence::inspect_path;
    use kxsdk::api::tools::Endpoint;
    let mut endpoints = [Endpoint { page: drawn[0].sheet, tag: "-K1".into(), pin: "A1".into() }, Endpoint { page: drawn[1].sheet, tag: "-K1".into(), pin: "A2".into() }];
    let model = k.sheet(k.sheet_numbered(first).unwrap()).unwrap();
    let device = model.devices.iter().find(|d| d.tag() == "-K1").unwrap();
    let anchor = device.pins.iter().find(|p| p.name == "A1").unwrap().at;
    let last = model.wires.iter().find(|wire| wire.ends_at(anchor)).unwrap();
    let fixed = if last.a == anchor { last.b } else { last.a };
    let pos = if last.vertical() { [device.at[0] - 120., device.at[1] + fixed[1] - anchor[1]] } else { [device.at[0] + fixed[0] - anchor[0], device.at[1] - 120.] };
    kxsdk::api::ops::place(k, first, &symbol, pos, Some("-K8")).unwrap();
    w.save().unwrap();
    drop(w);
    let mut reopened = Workspace::open(sample.path());
    let (trace, errors) = inspect_path(&mut reopened, &endpoints, false).unwrap();
    assert!(errors.is_empty(), "{trace} {errors:?}");
    assert!(!inspect_path(&mut reopened, &endpoints, true).unwrap().1.is_empty());
    crate::ai::check_continuation_repair(&mut reopened, first, second);
    endpoints[0].pin = "A2".into();
    assert!(!inspect_path(&mut reopened, &endpoints, false).unwrap().1.is_empty());
}
