//! Recover only explicit bus labels. Never infer an address from the order of symbols.
use super::engineering::Takeover;
use crate::workspace::Document;
use kxproject::{
    bus::{address_ok, BusRules},
    BusDevice, BusKind, BusSegment, DataPoint, Delta, Edit, Id, IoKind, Object, ObjectId, PointFunction, Project, Schematic,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Label {
    source: String,
    kind: BusKind,
    segment: String,
    name: String,
    address: String,
    point: Option<(String, String)>,
}

fn protocol(text: &str) -> Option<BusKind> {
    BusKind::ALL.iter().copied().find(|k| k.label().eq_ignore_ascii_case(text) || k.code().eq_ignore_ascii_case(text))
}

fn canonical(address: &str) -> String {
    let address = address.trim();
    address.parse::<u32>().map(|v| v.to_string()).unwrap_or_else(|_| address.into())
}

fn fields(text: &str) -> Vec<&str> {
    text.split(['·', ';']).map(str::trim).collect()
}

pub(super) fn scan(doc: &Document, report: &mut Takeover) -> Vec<Label> {
    let mut result = vec![];
    for page in doc.page_nums() {
        if doc.kloxy.as_ref().is_some_and(|k| k.sheet_numbered(page).is_some_and(|id| k.generated().is_some_and(|g| g.sheets.contains(&id.as_u32())))) {
            continue;
        }
        let Some(model) = doc.model(page) else { continue };
        let headers: Vec<_> = model
            .texts
            .iter()
            .filter_map(|t| match fields(&t.text).as_slice() {
                [kind, name] if !name.is_empty() => Some((protocol(kind)?, *name)),
                _ => None,
            })
            .collect();
        for t in &model.texts {
            if !t.text.contains(['·', ';']) {
                continue;
            }
            let source = format!("Blatt {page} · Objekt {}", kxmodel::handle(t.id));
            let cells = fields(&t.text);
            let (kind, segment, name, address, link) = match cells.as_slice() {
                [kind, segment, name, address, tail @ ..] if protocol(kind).is_some() => (protocol(kind).unwrap(), *segment, *name, *address, tail),
                [position, name, address, _article] if position.parse::<u32>().is_ok() && address.starts_with("Adresse ") => {
                    let [(kind, segment)] = headers.as_slice() else {
                        report.open.push(format!("{source}: Bussegment nicht eindeutig."));
                        continue;
                    };
                    (*kind, *segment, *name, *address, &[][..])
                }
                [kind, _, _] if protocol(kind).is_some() => {
                    report.open.push(format!("{source}: Busangabe unvollständig."));
                    continue;
                }
                _ => continue,
            };
            let point = match link {
                [] => None,
                [key, register] if !key.is_empty() && !register.is_empty() => Some((key.to_string(), register.to_string())),
                _ => {
                    report.open.push(format!("{source}: Datenpunkt oder Register fehlt."));
                    continue;
                }
            };
            let address = address.strip_prefix("Adresse ").unwrap_or(address).trim();
            if segment.is_empty() || name.is_empty() || address.is_empty() {
                report.open.push(format!("{source}: Busangabe unvollständig."));
                continue;
            }
            let address = canonical(address);
            result.push(Label { source, kind, segment: segment.into(), name: name.into(), address, point });
        }
    }
    result
}

pub(super) fn recover(p: &mut Project, schematic: Option<Id<Schematic>>, labels: &[Label], rules: &BusRules, changes: &mut Vec<Delta>, report: &mut Takeover) -> Result<(), String> {
    let mut kinds = BTreeMap::<_, BTreeSet<_>>::new();
    let mut devices = BTreeMap::<_, BTreeSet<_>>::new();
    let mut addresses = BTreeMap::<_, BTreeSet<_>>::new();
    let mut points = BTreeMap::<_, usize>::new();
    for l in labels {
        let seg = l.segment.to_lowercase();
        let name = l.name.to_lowercase();
        kinds.entry(seg.clone()).or_default().insert(l.kind.code());
        devices.entry(name.clone()).or_default().insert((seg.clone(), &l.address));
        addresses.entry((seg, &l.address)).or_default().insert(name);
        let key = l.point.as_ref().map_or_else(|| format!("device:{}", l.name), |(key, _)| key.clone());
        *points.entry(key.to_lowercase()).or_default() += 1;
    }
    let cabinet = schematic.and_then(|id| p.objects().schematics.get(id)).and_then(|s| s.cabinet);
    for l in labels {
        let seg = l.segment.to_lowercase();
        let name = l.name.to_lowercase();
        let key = l.point.as_ref().map_or_else(|| format!("device:{}", l.name), |(key, _)| key.clone());
        let message = |why: &str| format!("{} · {} · {}: {why}", l.source, l.segment, l.name);
        if kinds[&seg].len() != 1 || devices[&name].len() != 1 || addresses[&(seg, &l.address)].len() != 1 || points[&key.to_lowercase()] != 1 {
            report.open.push(message("Mehrdeutige oder doppelte Busangabe."));
            continue;
        }
        if let Err(e) = address_ok(l.kind, &l.address, &rules.of(l.kind)) {
            report.open.push(message(&e));
            continue;
        }
        let segments: Vec<_> = p.objects().bus_segments.iter().filter(|(_, s)| s.name.eq_ignore_ascii_case(&l.segment)).collect();
        let segment = match segments.as_slice() {
            [] => None,
            [(id, s)] if s.kind == l.kind => Some(*id),
            _ => {
                report.open.push(message(&format!("Bestehendes Segment prüfen: {}", segments.iter().map(|(id, _)| ObjectId::BusSegment(*id).code()).collect::<Vec<_>>().join(", "))));
                continue;
            }
        };
        let found: Vec<_> =
            p.objects().bus_devices.iter().filter(|(_, d)| d.name.eq_ignore_ascii_case(&l.name) || segment.is_some() && d.segment == segment && canonical(&d.address) == l.address).collect();
        let existing = match found.as_slice() {
            [] => None,
            [(id, d)] if d.name.eq_ignore_ascii_case(&l.name) && (d.segment.is_none() || d.segment == segment) && (d.address.is_empty() || d.address == l.address) => Some((*id, (*d).clone())),
            _ => {
                report.open.push(message(&format!("Bestehende Zuordnung prüfen: {}", found.iter().map(|(id, _)| ObjectId::BusDevice(*id).code()).collect::<Vec<_>>().join(", "))));
                continue;
            }
        };
        if let Some((id, d)) = &existing {
            if d.aggregate
                .is_some_and(|a| p.objects().aggregates.get(a).and_then(|agg| p.objects().plants.get(agg.plant)).is_none_or(|plant| !crate::plant::plc::in_plc_scope(plant, schematic, cabinet)))
            {
                report.open.push(message(&format!("{} gehört nicht zum aktuellen Schema.", ObjectId::BusDevice(*id).code())));
                continue;
            }
        }
        let mut device = existing.as_ref().map(|(_, d)| d.clone()).unwrap_or_else(|| BusDevice { name: l.name.clone(), ..Default::default() });
        let mut link = None;
        if let Some((key, reg)) = &l.point {
            let resolve = || {
                let mut parts = key.split('.');
                let owner = p.point_plant(parts.next()?, schematic).ok()??;
                let plant = p.objects().plants.get(owner)?;
                if !crate::plant::plc::in_plc_scope(plant, schematic, cabinet) {
                    return None;
                }
                let tag = parts.next()?;
                let code = parts.next()?;
                if parts.next().is_some() {
                    return None;
                }
                let mut aggs = p.objects().aggregates.iter().filter(|(_, a)| a.plant == owner && a.tag() == tag);
                let agg = aggs.next()?.0;
                if aggs.next().is_some() || device.aggregate.is_some_and(|id| id != agg) {
                    return None;
                }
                let function = PointFunction::from_code(code.get(..1)?)?;
                let number = code.get(1..)?.parse::<u32>().ok().filter(|n| *n > 0)?;
                let mut matches = p.objects().data_points.iter().filter(|(_, d)| d.plant == owner && d.key(&plant.code) == *key);
                let (id, point) = match matches.next() {
                    Some((id, d)) if d.io == IoKind::Bus && (d.device.is_none() || d.device == existing.as_ref().map(|x| x.0)) && (d.address.is_empty() || d.address == *reg) => (Some(id), d.clone()),
                    None => (None, DataPoint { plant: owner, aggregate: tag.into(), function, number, io: IoKind::Bus, ..Default::default() }),
                    _ => return None,
                };
                (matches.next().is_none() && point.key(&plant.code) == *key).then_some((agg, id, point))
            };
            let Some((agg, id, point)) = resolve() else {
                report.open.push(message(&format!("{key}: Datenpunkt nicht eindeutig oder bereits manuell belegt.")));
                continue;
            };
            device.aggregate = Some(agg);
            link = Some((id, point, reg));
        }
        let mut apply = |e| -> Result<_, String> {
            let a = p.apply(&e).map_err(|e| e.to_string())?;
            changes.push(a.delta);
            Ok(a.new)
        };
        let segment = if let Some(id) = segment {
            id
        } else {
            let Some(ObjectId::BusSegment(id)) = apply(Edit::Add(Object::BusSegment(BusSegment { name: l.segment.clone(), kind: l.kind, ..Default::default() })))? else {
                return Err(message("Segment fehlt."));
            };
            id
        };
        device.segment = Some(segment);
        device.address.clone_from(&l.address);
        let id = if let Some((id, old)) = existing {
            if device != old {
                apply(Edit::Set(ObjectId::BusDevice(id), Object::BusDevice(device)))?;
                report.bus_devices += 1;
            }
            id
        } else {
            let Some(ObjectId::BusDevice(id)) = apply(Edit::Add(Object::BusDevice(device)))? else {
                return Err(message("Gerät fehlt."));
            };
            report.bus_devices += 1;
            id
        };
        if let Some((old, mut point, reg)) = link {
            if point.device == Some(id) && point.address == *reg {
                continue;
            }
            point.device = Some(id);
            point.address.clone_from(reg);
            let obj = Object::DataPoint(point);
            apply(match old {
                Some(old) => Edit::Set(ObjectId::DataPoint(old), obj),
                None => Edit::Add(obj),
            })?;
            report.bus_points += 1;
        }
    }
    Ok(())
}
