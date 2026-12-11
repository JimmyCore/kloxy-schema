//! Tagging by path on any store: every device is named at its main symbol by [`kxmodel::pathtags::names`] and renamed
//! through [`Edit::RenameDevice`], so every view follows. Breaks that carry the tag of a renamed device follow it.
//!
//! Not by path: cables when they stay running, breaks, symbols on principle sheets, devices without a tag letter and the
//! fixed ones. Pieces of a strip standing apart stay with their strip.

use crate::project::sidecar::{schema_path, sidecar_path, KProject};
use kxewf::session::Session;
use kxkxp::file::PathTags;
use kxmodel::edit::{Edit, EditError, Schematic};
use kxmodel::pathtags::{self, mode_pattern, tag_key, PathTagOptions, PathTagReport, TagKey, Unit, DEFAULT_PATTERN};
use kxmodel::placing::split_tag;
use kxmodel::{Class, DeviceId, ElementId, Role, SheetId, SheetKind, Tagged};
use std::collections::{HashMap, HashSet};

/// Where a device can be named: a part of one of its views.
type Handle = (SheetId, ElementId);

/// Applies the rule to the whole project; empty when every tag is right already.
pub fn apply(s: &mut dyn Schematic, fixed: &HashSet<DeviceId>, opts: &PathTagOptions) -> Result<PathTagReport, EditError> {
    let numbers: Vec<i64> = s.sheets().iter().map(|i| i.number).collect();
    let mut sheets: HashMap<i64, SheetId> = HashMap::new();
    for n in numbers {
        if let Some(id) = s.open_sheet(n) {
            sheets.insert(n, id);
        }
    }
    let models: HashMap<i64, _> = sheets.iter().filter_map(|(n, id)| s.sheet(*id).map(|m| (*n, m))).collect();
    let devs = s.devices();
    // a part of every placement on its sheet
    let mut handle: HashMap<kxmodel::PlacementId, (Handle, kxmodel::P)> = HashMap::new();
    for (n, m) in &models {
        for d in m.devices.iter().chain(&m.locked_devices) {
            if let Some(p) = d.placement {
                handle.insert(p, ((sheets[n], d.id), d.at));
            }
        }
    }
    let principle: HashSet<i64> = models.iter().filter(|(_, m)| m.kind.value == SheetKind::Principle).map(|(n, _)| *n).collect();
    // devices and cables share their numbers, so the fixed tags name either
    let fixed: HashSet<i64> = fixed.iter().map(|d| d.as_i64()).collect();
    let mut mains: Vec<(Unit, Handle)> = Vec::new();
    for p in devs.placements() {
        let Some((h, at)) = handle.get(&p.id) else { continue };
        let (number, dev, class) = match (p.device.and_then(|d| devs.device(d)), p.cable.and_then(|c| devs.cable(c))) {
            (Some(d), _) => (d.id.as_i64(), Tagged::Device(d), d.class),
            (None, Some(c)) => (c.id.as_i64(), Tagged::Cable(c), Class::Cable),
            (None, None) => continue,
        };
        let col: i64 = p.location.split('.').nth(1).and_then(|c| c.trim().parse().ok()).unwrap_or(0);
        if p.role != Role::Main || fixed.contains(&number) || class == Class::Break || (class == Class::Cable && !opts.cables) || principle.contains(&p.page) || p.page == 0 || col == 0 {
            continue;
        }
        let (letter, _) = split_tag(dev.tag());
        if letter.is_empty() || !letter.chars().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        // reading order: from the top
        let key = (p.page, col, -at[1], at[0]);
        let unit = Unit { device: number, age: p.id.as_i64(), letter, plant: dev.plant().to_string(), place: dev.place().to_string(), key, current: dev.tag().trim().to_string() };
        mains.push((unit, *h));
    }
    // the first main symbol of a device counts
    mains.sort_by(|a, b| a.0.key.partial_cmp(&b.0.key).unwrap_or(std::cmp::Ordering::Equal));
    let mut seen: HashSet<i64> = HashSet::new();
    mains.retain(|(u, _)| seen.insert(u.device));
    let (units, handles): (Vec<Unit>, Vec<Handle>) = mains.into_iter().unzip();
    let taking: HashSet<i64> = units.iter().map(|u| u.device).collect();
    // breaks carry the tag of their source device and occupy nothing
    let devices = devs.devices().iter().filter(|d| !taking.contains(&d.id.as_i64()) && d.class != Class::Break).map(|d| tag_key(&d.tag, &d.plant, &d.place));
    let cables = devs.cables().iter().filter(|c| !taking.contains(&c.id.as_i64())).map(|c| tag_key(&c.tag, &c.plant, &c.place));
    let reserved: HashSet<TagKey> = devices.chain(cables).collect();
    let naming = pathtags::names(&units, &reserved, opts);
    let changes: Vec<usize> = naming.changes(&units).collect();
    let mut rep = PathTagReport::default();
    if changes.is_empty() {
        return Ok(rep);
    }
    // a break follows the device whose tag it carries
    let view_of = |d: &kxmodel::Device| d.placements.iter().find_map(|p| handle.get(p)).map(|x| x.0);
    let mut renames: Vec<(Handle, String)> = Vec::new();
    for &i in &changes {
        let u = &units[i];
        renames.push((handles[i], naming.names[i].clone()));
        let old = tag_key(&u.current, &u.plant, &u.place);
        for b in devs.devices().iter().filter(|d| d.class == Class::Break && tag_key(&d.tag, &d.plant, &d.place) == old) {
            if let Some(h) = view_of(b) {
                renames.push((h, naming.names[i].clone()));
            }
        }
        rep.renamed.push((u.current.clone(), naming.names[i].clone()));
    }
    // first free every tag that changes, then give the new ones: two devices never meet on one tag
    for (k, ((sheet, device), _)) in renames.iter().enumerate() {
        s.apply(&Edit::RenameDevice { sheet: *sheet, device: *device, tag: format!("~{k}") })?;
    }
    for ((sheet, device), tag) in &renames {
        s.apply(&Edit::RenameDevice { sheet: *sheet, device: *device, tag: tag.clone() })?;
    }
    rep.renamed.retain(|(a, b)| a != b);
    Ok(rep)
}

/// The path rule of an EWF project: on when the header `bmk` says so (`bks…`, `kbs…`) or the project file `kp` carries
/// `tag_rule = pfad`; the pattern from the project file, else by the header. `None`: tags stay as given.
pub fn ewf_rule(mode: &str, kp: Option<&KProject>) -> Option<PathTags> {
    if mode_pattern(mode).is_none() && kp.is_none_or(|k| k.tag_rule != "pfad") {
        return None;
    }
    let pattern = kp.map(|k| k.tag_pattern.trim()).filter(|p| !p.is_empty()).or_else(|| mode_pattern(mode)).unwrap_or(DEFAULT_PATTERN);
    Some(PathTags {
        pattern: if pattern == DEFAULT_PATTERN { String::new() } else { pattern.to_string() },
        reorder: kp.is_some_and(|k| k.tag_reorder),
        running_cables: kp.is_some_and(|k| k.tag_cables_serial),
        fixed: kp.map(|k| k.fixed_tags.iter().map(|d| d.as_i64()).collect()).unwrap_or_default(),
    })
}

/// [`ewf_rule`] of the session `s` with the project file stored next to it.
pub fn rule_of(s: &Session) -> Option<PathTags> {
    let kp = schema_path(s).and_then(|p| KProject::load(&sidecar_path(&p)));
    ewf_rule(&s.tag_format().mode, kp.as_ref())
}
