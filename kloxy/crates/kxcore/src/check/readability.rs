//! Check rotated text bounds against other visible labels and model connection points.
use kxmodel::{
    draw::{Item, Prim},
    Class, ElementId, Sheet,
};

#[derive(Clone, Copy)]
struct Bounds {
    center: [f64; 2],
    axes: [[f64; 2]; 2],
    half: [f64; 2],
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Axis-aligned extent of the actual printed label, including justification and rotation.
pub(crate) fn printed_extent(prim: &Prim) -> Option<[f64; 4]> {
    let (origin, size, angle) = kxprint::pdf::printed_text_box(prim)?;
    let bounds = Bounds::new(origin, size, angle)?;
    let [x, y] = bounds.center;
    let dx = bounds.radius([1., 0.]);
    let dy = bounds.radius([0., 1.]);
    Some([x - dx, y - dy, x + dx, y + dy])
}

impl Bounds {
    fn new(origin: [f64; 2], size: [f64; 2], angle: f64) -> Option<Self> {
        if !angle.is_finite() || origin.iter().any(|x| !x.is_finite()) || size.iter().any(|x| !x.is_finite() || *x == 0.0) {
            return None;
        }
        let (s, c) = angle.to_radians().sin_cos();
        let half = size.map(|x| x.abs() / 2.);
        let center = [origin[0] + c * half[0] - s * half[1], origin[1] + s * half[0] + c * half[1]];
        Some(Self { center, axes: [[c, s], [-s, c]], half })
    }
    fn distance(&self, p: [f64; 2], axis: [f64; 2]) -> f64 {
        dot([p[0] - self.center[0], p[1] - self.center[1]], axis).abs()
    }
    fn contains(&self, p: [f64; 2]) -> bool {
        self.axes.iter().enumerate().all(|(i, a)| self.distance(p, *a) + 1e-8 < self.half[i])
    }
    fn radius(&self, axis: [f64; 2]) -> f64 {
        self.axes.iter().enumerate().map(|(i, a)| dot(*a, axis).abs() * self.half[i]).sum()
    }
    fn overlaps(&self, other: &Self) -> bool {
        self.axes.iter().chain(&other.axes).all(|&axis| self.distance(other.center, axis) + 1e-8 < self.radius(axis) + other.radius(axis))
    }
}

fn bounds(item: &Item) -> Option<Bounds> {
    if let Prim::Text { origin, w, h, rotate, text, .. } = &item.prim {
        if !text.trim().is_empty() {
            return Bounds::new(*origin, [*w, *h], *rotate);
        }
    }
    None
}

pub(crate) fn rendered(items: &[Item], label: ElementId) -> bool {
    items.iter().any(|item| item.obj == Some(label) && bounds(item).is_some())
}

pub(crate) fn check(sheet: &Sheet, page: i64, items: &[Item], label: ElementId) -> Vec<String> {
    let mut findings = Vec::new();
    let mut visible = false;
    for target in items.iter().filter(|item| item.obj == Some(label)).filter_map(bounds) {
        visible = true;
        for item in items.iter().filter(|item| item.obj != Some(label)) {
            let Some(id) = item.obj else { continue };
            if bounds(item).is_some_and(|other| target.overlaps(&other)) {
                findings.push(format!("Blatt {page} · Beschriftung {} überdeckt Text {}.", label.as_u32(), id.as_u32()));
            }
        }
        if sheet.kind.value == kxmodel::SheetKind::Principle {
            for (port, at, _) in kxsdk::api::principle::ports::points_of(sheet) {
                if port != label && target.contains(at) {
                    findings.push(format!("Blatt {page} · Beschriftung {} verdeckt Prozessanschluss {}.", label.as_u32(), port.as_u32()));
                }
            }
        }
        for device in sheet.devices.iter().chain(&sheet.locked_devices).filter(|d| d.class == Class::Terminal) {
            for pin in &device.pins {
                if pin.id != label && target.contains(pin.at) {
                    findings.push(format!("Blatt {page} · Beschriftung {} verdeckt Klemme {} ({}).", label.as_u32(), device.tag(), pin.id.as_u32()));
                }
            }
        }
    }
    if !visible {
        findings.push(format!("Blatt {page} · Beschriftung {} nicht sichtbar.", label.as_u32()));
    }
    findings.sort();
    findings.dedup();
    findings
}

/// Try local offsets against the rendered sheet, with the same rotated bounds as the verifier.
pub(crate) fn offset(sheet: &Sheet, page: i64, items: &[Item], label: ElementId) -> Option<[f64; 2]> {
    let mut candidates = items.iter().enumerate().filter(|(_, i)| i.obj == Some(label) && bounds(i).is_some());
    let (index, _) = candidates.next()?;
    if candidates.next().is_some() || check(sheet, page, items, label).is_empty() {
        return None;
    }
    let mut trial = items.to_vec();
    let Prim::Text { origin: base, .. } = items[index].prim else { return None };
    let [left, bottom, width, height] = sheet.header.paper;
    let (right, top) = (left + width, bottom + height);
    for step in [5., 10., 15., 20., 25., 30.] {
        for by in [[0., step], [0., -step], [step, 0.], [-step, 0.]] {
            if let Prim::Text { origin, .. } = &mut trial[index].prim {
                *origin = [base[0] + by[0], base[1] + by[1]];
            }
            let rect = bounds(&trial[index])?;
            let rx = rect.radius([1., 0.]);
            let ry = rect.radius([0., 1.]);
            let [x, y] = rect.center;
            if x - rx >= left && x + rx <= right && y - ry >= bottom && y + ry <= top && check(sheet, page, &trial, label).is_empty() {
                return Some(by);
            }
        }
    }
    None
}

/// Warnings on the actual page primitives used by the PDF writer. No manual edit is blocked.
pub(crate) fn print_warnings(devices: &kxmodel::Devices, sheet: &Sheet, items: &[Item], scale: f64, min_pt: f64) -> Vec<String> {
    scoped_warnings(devices, sheet, items, scale, min_pt, None)
}

/// Restrict both primitives and model geometry to the same disclosure set.
pub(crate) fn scoped_warnings(devices: &kxmodel::Devices, sheet: &Sheet, items: &[Item], scale: f64, min_pt: f64, scope: Option<&std::collections::BTreeSet<ElementId>>) -> Vec<String> {
    print_findings(devices, sheet, items, scale, min_pt, scope).into_keys().collect()
}

pub(crate) fn print_findings(
    devices: &kxmodel::Devices,
    sheet: &Sheet,
    items: &[Item],
    scale: f64,
    min_pt: f64,
    scope: Option<&std::collections::BTreeSet<ElementId>>,
) -> std::collections::BTreeMap<String, Option<ElementId>> {
    let visible = |id: ElementId| scope.is_none_or(|set| set.contains(&id));
    let [left, bottom, width, height] = sheet.header.paper;
    let (right, top) = (left + width, bottom + height);
    if !scale.is_finite() || scale <= 0. || right <= left || top <= bottom {
        return std::collections::BTreeMap::from([("Papierformat oder Massstab fehlt.".into(), None)]);
    }
    let mut warnings = std::collections::BTreeMap::new();
    let mut labels = vec![];
    let mut shapes = vec![];
    for item in items {
        if scope.is_some() && !item.obj.is_some_and(visible) {
            continue;
        }
        let id = item.obj.map(|v| v.as_u32().to_string()).unwrap_or_else(|| "Rahmen".into());
        match &item.prim {
            Prim::Text { font, size, text, .. } if !text.trim().is_empty() => {
                if font.trim().is_empty() {
                    warnings.insert(format!("{id}: Schrift nicht angegeben"), item.obj);
                }
                if !size.is_finite() || size * scale < min_pt {
                    warnings.insert(format!("{id}: Schrift im Ausdruck zu klein"), item.obj);
                }
                let Some(rect) = kxprint::pdf::printed_text_box(&item.prim).and_then(|(p, size, angle)| Bounds::new(p, size, angle)) else {
                    warnings.insert(format!("{id}: Textausdehnung fehlt"), item.obj);
                    continue;
                };
                let dx = rect.radius([1., 0.]);
                let dy = rect.radius([0., 1.]);
                let [x, y] = rect.center;
                if x - dx < left - 1e-6 || x + dx > right + 1e-6 || y - dy < bottom - 1e-6 || y + dy > top + 1e-6 {
                    warnings.insert(format!("{id}: Text beschnitten"), item.obj);
                }
                labels.push((x - dx, x + dx, id, rect, item.obj));
            }
            Prim::Placeholder { .. } => {
                warnings.insert(format!("{id}: Ersatzdarstellung"), item.obj);
            }
            _ => {}
        }
    }
    for d in sheet.devices.iter().chain(&sheet.locked_devices).filter(|d| visible(d.id)) {
        if let Some([x, y, r, t]) = d.frame.or(d.bbox) {
            if let Some(b) = Bounds::new([x, y], [r - x, t - y], 0.) {
                shapes.push((d, b))
            }
        }
    }
    labels.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (i, (_, end, id, b, obj)) in labels.iter().enumerate() {
        for (_, _, other, c, _) in labels[i + 1..].iter().take_while(|v| v.0 < *end) {
            if b.overlaps(c) {
                warnings.insert(format!("{id}: Text überschneidet {other}"), *obj);
            }
        }
        let card = obj.and_then(|id| sheet.group_of(id)).and_then(|row| row.placement).and_then(|id| devices.placement(id)).filter(|row| kxplant::plc::draw::is_row(row)).and_then(|row| row.card);
        for (device, rect) in &shapes {
            if card.is_some() && device.placement == card {
                continue;
            }
            if b.overlaps(rect) && !obj.is_some_and(|o| device.id == o || device.members.contains(&o) || device.texts.iter().any(|t| t.id == o)) {
                warnings.insert(format!("{id}: Text über Symbol {}", device.tag()), *obj);
            }
        }
    }
    let dots: std::collections::BTreeSet<_> = sheet.junctions.iter().filter(|d| visible(d.id)).map(|d| kxmodel::graph::key(d.at)).collect();
    let mut wires: Vec<_> = sheet.wires.iter().filter(|w| visible(w.id)).collect();
    wires.sort_by(|a, b| a.a[0].min(a.b[0]).total_cmp(&b.a[0].min(b.b[0])));
    for (i, a) in wires.iter().enumerate() {
        for b in wires[i + 1..].iter().take_while(|b| b.a[0].min(b.b[0]) <= a.a[0].max(a.b[0])) {
            if let Some(p) = crossing(a.a, a.b, b.a, b.b) {
                if !dots.contains(&kxmodel::graph::key(p)) {
                    warnings.insert(format!("Kreuzung ohne Knoten {} / {}", a.id.as_u32(), b.id.as_u32()), Some(a.id));
                }
            }
        }
    }
    warnings
}
fn crossing(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> Option<[f64; 2]> {
    let sub = |p: [f64; 2], q: [f64; 2]| [p[0] - q[0], p[1] - q[1]];
    let cross = |p: [f64; 2], q: [f64; 2]| p[0] * q[1] - p[1] * q[0];
    let (x, y, z) = (sub(b, a), sub(d, c), sub(c, a));
    let den = cross(x, y);
    if den.abs() < 1e-9 {
        return None;
    }
    let (t, u) = (cross(z, y) / den, cross(z, x) / den);
    (t > 0. && t < 1. && u > 0. && u < 1.).then_some([a[0] + x[0] * t, a[1] + x[1] * t])
}
#[test]
fn crossings_exclude_tees_and_near_misses() {
    let at = |x| crossing([0., 0.], [10., 0.], [x, -1.], [x, 1.]);
    assert_eq!(at(4.), Some([4., 0.]));
    assert_eq!(at(10.), None);
    assert_eq!(at(10.01), None);
}
#[test]
fn rotated_labels_cross_but_touching_edges_are_readable() {
    let a = Bounds::new([10., 10.], [6., 2.], 90.).unwrap();
    assert!(a.contains([9., 14.]));
    assert!(!a.contains([10., 11.]));
    assert!(!a.contains([14., 11.]));
    let b = Bounds::new([6., 12.], [8., 1.], 0.).unwrap();
    assert!(a.overlaps(&b) && b.overlaps(&a));
    for i in 0..40 {
        let nearby = Bounds::new([10. + f64::from(i), 11.], [1., 1.], 0.).unwrap();
        assert!(!a.overlaps(&nearby));
    }
    assert!(Bounds::new([0., 0.], [0., 3.], 45.).is_none());
}

#[test]
fn rendered_process_port_and_label_are_identified_individually() {
    use kxmodel::{draw::Color, DevText, Field, Known, SheetKind};
    let id = ElementId::from_u32;
    let mut sheet = Sheet { kind: Known::set(SheetKind::Principle), ..Default::default() };
    sheet.loose_texts.push(DevText { id: id(3), field: Field::Point, at: Some([9., 14.]), text: String::new(), font: String::new(), bold: false, size: 1., align: None, placement: None });
    let text = |n, x| Item {
        obj: Some(id(n)),
        prim: Prim::Text {
            origin: [x, 10.],
            w: 6.,
            h: 2.,
            text: "X1".into(),
            size: 2.,
            just: 0,
            bold: false,
            italic: false,
            line: 1.,
            rotate: 90.,
            color: Color(0, 0, 0),
            font: String::new(),
            kern: 0.,
        },
    };
    let issues = check(&sheet, 1, &[text(1, 10.), text(2, 11.), text(4, 12.)], id(1));
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert!(issues.iter().any(|msg| msg.contains("Prozessanschluss 3")));
    assert!(issues.iter().any(|msg| msg.contains("Text 2")));
    assert_eq!(check(&sheet, 1, &[], id(1)).len(), 1);
    assert_eq!(offset(&sheet, 1, &[], id(1)), None);
    sheet.header.paper = [0., 0., 100., 100.];
    assert!(offset(&sheet, 1, &[text(1, 10.), text(2, 11.)], id(1)).is_some());
    sheet.header.paper = [7., 9., 5., 8.];
    let warnings = print_warnings(&Default::default(), &sheet, &[text(1, 14.)], 0.01, 4.);
    assert!(warnings.iter().any(|s| s.contains("Schrift nicht angegeben")));
    let mut title = text(1, 10.);
    title.obj = None;
    if let Prim::Text { text, font, .. } = &mut title.prim {
        *text = "Ablufttemperatur nach Wärmerückgewinnung / 207.4".into();
        *font = "Helvetica".into();
    }
    sheet.header.paper = [0., 0., 100., 20.];
    assert!(print_warnings(&Default::default(), &sheet, &[title], 1., 1.).iter().any(|s| s.contains("Rahmen: Text beschnitten")));
    sheet.header.paper = [7., 9., 5., 8.];
    assert!(warnings.iter().any(|s| s.contains("klein")));
    assert!(warnings.iter().any(|s| s.contains("beschnitten")));
    assert_eq!(offset(&sheet, 1, &[text(1, 10.), text(2, 11.)], id(1)), None);
}

#[test]
fn a_marked_junction_is_not_an_ambiguous_crossing() {
    use kxmodel::{Junction, Wire};
    let mut sheet = Sheet::default();
    sheet.header.paper = [0., 0., 100., 100.];
    let id = ElementId::from_u32;
    sheet.wires = vec![Wire { id: id(1), a: [10., 20.], b: [30., 20.], width: 1. }, Wire { id: id(2), a: [20., 10.], b: [20., 30.], width: 1. }];
    assert_eq!(print_warnings(&Default::default(), &sheet, &[], 1., 4.).len(), 1);
    sheet.junctions.push(Junction { id: id(3), at: [20., 20.] });
    assert!(print_warnings(&Default::default(), &sheet, &[], 1., 4.).is_empty());
    assert!(scoped_warnings(&Default::default(), &sheet, &[], 1., 4., Some(&[id(1)].into())).is_empty());
    assert_eq!(scoped_warnings(&Default::default(), &sheet, &[], 1., 4., Some(&[id(1), id(2)].into())).len(), 1);
}

#[test]
fn only_seated_channel_labels_belong_to_their_card() {
    let _settings = crate::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("channel-labels");
    let _company = crate::projdata::CompanyDirHere::enter(temp.path().join("company"));
    let mut w = crate::jobs::open_training_copy(temp.path(), "card", "h01-ch").unwrap();
    let sheet = w.doc.model(102).unwrap();
    let devices = w.doc.devices();
    let items = w.doc.page_items(102);
    let row = sheet.devices.iter().find(|d| d.placement.and_then(|p| devices.placement(p)).is_some_and(kxplant::plc::draw::is_row)).unwrap();
    let label = items.iter().find(|i| i.obj.is_some_and(|id| row.contains(id)) && bounds(i).is_some()).unwrap();
    assert!(print_warnings(&devices, &sheet, std::slice::from_ref(label), 1., 4.).is_empty());
    let mut foreign = label.clone();
    foreign.obj = None;
    assert!(print_warnings(&devices, &sheet, &[foreign], 1., 4.).iter().any(|s| s.contains("Text über Symbol")));
    assert!(print_warnings(&devices, &sheet, &[label.clone(), label.clone()], 1., 4.).iter().any(|s| s.contains("Text überschneidet")));
}
