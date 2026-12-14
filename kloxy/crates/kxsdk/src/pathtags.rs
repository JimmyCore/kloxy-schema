//! Tagging by path on any store: every device is named at its main symbol by [`kxmodel::pathtags::names`] and renamed
//! through [`Edit::RenameDevice`], so every view follows. Breaks that carry the tag of a renamed device follow it.
//!
//! Not by path: cables when they stay running, breaks, symbols on principle sheets, devices without a tag letter and the
//! fixed ones. With the option to split strips, terminals standing apart in another path become a strip of their own
//! ([`Edit::SplitStrip`]), and the terminals of every changed strip are numbered again. A strip with several main
//! terminals is split by them; once a strip has two or more blocks, a block in path column 0 is named like any other.

use crate::plant::numbering::{self, Numbered, Strip};
use crate::project::sidecar::{schema_path, sidecar_path, KProject};
use kxewf::session::Session;
use kxkxp::file::PathTags;
use kxmodel::edit::{Edit, EditError, Schematic};
use kxmodel::pathtags::{self, mode_pattern, strip_blocks, tag_key, PathTagOptions, PathTagReport, PlaceKey, TagKey, Unit, DEFAULT_PATTERN};
use kxmodel::placing::split_tag;
use kxmodel::{Class, DeviceId, ElementId, PlacementId, Role, SheetId, SheetKind, Tagged};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Where a device can be named: a part of one of its views.
type Handle = (SheetId, ElementId);

/// Terminals that become a strip of their own: the first one is its main terminal, the others follow it.
struct Cut {
    terminal: Handle,
    rest: Vec<ElementId>,
    /// the first terminal is a main terminal of the strip already (not a further terminal)
    main: bool,
}

/// A symbol of a terminal strip: where it stands and how to reach it.
type Member = (PlacementId, Handle, PlaceKey);

/// What the rule works on: the units it names, where each can be renamed, and the tags that stay taken.
struct Gathered {
    devs: std::sync::Arc<kxmodel::Devices>,
    /// a part of every placement on its sheet
    handle: HashMap<kxmodel::PlacementId, (Handle, kxmodel::P)>,
    units: Vec<Unit>,
    handles: Vec<Handle>,
    /// per unit: the terminals that leave the strip for a device of their own (a block apart from the main terminal)
    cuts: Vec<Option<Cut>>,
    /// per unit: is it (a piece of) a terminal strip
    strips: Vec<bool>,
    /// the tags of what does not take part
    reserved: HashSet<TagKey>,
}

/// The units of a terminal strip: one per block of terminals that stand together, the first block of the first main
/// terminal keeps the strip and every other one is cut off. A strip that stands in one block is one unit, named only
/// inside the paths; once it is split every block is named, one outside the paths too.
fn strip_units(unit: &Unit, mains: &[Member], parts: &HashMap<PlacementId, Vec<Member>>, principle: &HashSet<i64>) -> Vec<(Unit, Handle, Option<Cut>, bool)> {
    // (terminal that leads the block, the others, a main terminal of the strip leads it, it keeps the strip)
    let mut blocks: Vec<(Member, Vec<Member>, bool, bool)> = Vec::new();
    for (g, main) in mains.iter().enumerate() {
        let mut members = vec![*main];
        members.extend(parts.get(&main.0).cloned().unwrap_or_default());
        let outside = members.iter().any(|m| principle.contains(&m.2 .0) || m.2 .0 == 0);
        let places: Vec<PlaceKey> = members.iter().map(|m| m.2).collect();
        let cut = if outside { vec![(0..members.len()).collect()] } else { strip_blocks(&places) };
        for block in cut {
            let lead = if block.contains(&0) { 0 } else { block[0] };
            let rest = block.iter().filter(|i| **i != lead).map(|i| members[*i]).collect();
            blocks.push((members[lead], rest, lead == 0, lead == 0 && g == 0));
        }
    }
    let single = blocks.len() == 1;
    let mut out = Vec::new();
    for (lead, rest, main, keeps) in blocks {
        if single && lead.2 .1 == 0 {
            continue;
        }
        let piece = Unit { age: lead.0.as_i64(), key: lead.2, ..unit.clone() };
        let cut = (!keeps).then(|| Cut { terminal: lead.1, rest: rest.iter().map(|m| m.1 .1).collect(), main });
        out.push((piece, lead.1, cut, true));
    }
    out
}

/// Reads the project: every device at its first main symbol that the rule names.
fn gather(s: &mut dyn Schematic, fixed: &HashSet<DeviceId>, opts: &PathTagOptions) -> Gathered {
    let numbers: Vec<i64> = s.sheets().iter().map(|i| i.number).collect();
    let mut sheets: HashMap<i64, SheetId> = HashMap::new();
    for n in numbers {
        if let Some(id) = s.open_sheet(n) {
            sheets.insert(n, id);
        }
    }
    let models: HashMap<i64, _> = sheets.iter().filter_map(|(n, id)| s.sheet(*id).map(|m| (*n, m))).collect();
    let devs = s.devices();
    let mut handle: HashMap<kxmodel::PlacementId, (Handle, kxmodel::P)> = HashMap::new();
    for (n, m) in &models {
        for d in m.devices.iter().chain(&m.locked_devices) {
            if let Some(p) = d.placement {
                handle.insert(p, ((sheets[n], d.id), d.at));
            }
        }
    }
    // a housing is no device: its tag text is where it can be named, it stands where its view says
    let views: HashMap<PlacementId, kxmodel::P> = s.cabinets().views.iter().map(|v| (v.housing, v.at)).collect();
    for (n, m) in &models {
        for t in m.loose_texts.iter().filter(|t| t.field == kxmodel::Field::Tag) {
            if let Some((p, at)) = t.placement.and_then(|p| views.get(&p).map(|at| (p, *at))) {
                handle.entry(p).or_insert(((sheets[n], t.id), at));
            }
        }
    }
    let principle: HashSet<i64> = models.iter().filter(|(_, m)| m.kind.value == SheetKind::Principle).map(|(n, _)| *n).collect();
    // devices and cables share their numbers, so the fixed tags name either
    let fixed: HashSet<i64> = fixed.iter().map(|d| d.as_i64()).collect();
    let col_of = |location: &str| -> i64 { location.split('.').nth(1).and_then(|c| c.trim().parse().ok()).unwrap_or(0) };
    let mut parts: HashMap<PlacementId, Vec<Member>> = HashMap::new();
    if opts.split_strips {
        for p in devs.placements().iter().filter(|p| p.class == Class::Terminal && p.role == Role::Part) {
            if let (Some(master), Some((h, at))) = (p.master, handle.get(&p.id)) {
                parts.entry(master).or_default().push((p.id, *h, (p.page, col_of(&p.location), -at[1], at[0])));
            }
        }
    }
    let mut mains: Vec<(Unit, Handle, Option<Cut>, bool)> = Vec::new();
    let mut seen: HashSet<i64> = HashSet::new();
    // with split strips: the main terminals of every strip, each with the terminals that belong to it
    let mut strips: BTreeMap<i64, (Unit, Vec<Member>)> = BTreeMap::new();
    let mut ordered: Vec<_> = devs.placements().iter().filter_map(|p| handle.get(&p.id).map(|(h, at)| (p, *h, *at))).collect();
    // the first main symbol of a device counts
    ordered.sort_by(|a, b| (a.0.page, col_of(&a.0.location), -a.2[1], a.2[0]).partial_cmp(&(b.0.page, col_of(&b.0.location), -b.2[1], b.2[0])).unwrap_or(std::cmp::Ordering::Equal));
    for (p, h, at) in ordered {
        let (number, dev, class) = match (p.device.and_then(|d| devs.device(d)), p.cable.and_then(|c| devs.cable(c))) {
            (Some(d), _) => (d.id.as_i64(), Tagged::Device(d), d.class),
            (None, Some(c)) => (c.id.as_i64(), Tagged::Cable(c), Class::Cable),
            (None, None) => continue,
        };
        let col = col_of(&p.location);
        let split = opts.split_strips && class == Class::Terminal;
        if p.role != Role::Main || fixed.contains(&number) || class == Class::Break || (class == Class::Cable && !opts.cables) || principle.contains(&p.page) || p.page == 0 || (col == 0 && !split) {
            continue;
        }
        let (letter, _) = split_tag(dev.tag());
        if letter.is_empty() || !letter.chars().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        // reading order: from the top
        let key = (p.page, col, -at[1], at[0]);
        let unit = Unit { device: number, age: p.id.as_i64(), letter, plant: dev.plant().to_string(), place: dev.place().to_string(), key, current: dev.tag().trim().to_string() };
        if split {
            strips.entry(number).or_insert_with(|| (unit, Vec::new())).1.push((p.id, h, key));
        } else if seen.insert(number) {
            mains.push((unit, h, None, class == Class::Terminal));
        }
    }
    for (unit, groups) in strips.into_values() {
        mains.extend(strip_units(&unit, &groups, &parts, &principle));
    }
    mains.sort_by(|a, b| a.0.key.partial_cmp(&b.0.key).unwrap_or(std::cmp::Ordering::Equal));
    let units: Vec<Unit> = mains.iter().map(|m| m.0.clone()).collect();
    let handles: Vec<Handle> = mains.iter().map(|m| m.1).collect();
    let strips: Vec<bool> = mains.iter().map(|m| m.3).collect();
    let cuts: Vec<Option<Cut>> = mains.into_iter().map(|m| m.2).collect();
    let taking: HashSet<i64> = units.iter().map(|u| u.device).collect();
    // breaks carry the tag of their source device and occupy nothing
    let devices = devs.devices().iter().filter(|d| !taking.contains(&d.id.as_i64()) && d.class != Class::Break).map(|d| tag_key(&d.tag, &d.plant, &d.place));
    let cables = devs.cables().iter().filter(|c| !taking.contains(&c.id.as_i64())).map(|c| tag_key(&c.tag, &c.plant, &c.place));
    let reserved: HashSet<TagKey> = devices.chain(cables).collect();
    Gathered { devs, handle, units, handles, cuts, strips, reserved }
}

/// Applies the rule to the whole project; empty when every tag is right already.
pub fn apply(s: &mut dyn Schematic, fixed: &HashSet<DeviceId>, opts: &PathTagOptions) -> Result<PathTagReport, EditError> {
    let Gathered { devs, handle, units, handles, cuts, strips, reserved } = gather(s, fixed, opts);
    let naming = pathtags::names(&units, &reserved, opts);
    let changes: Vec<usize> = naming.changes(&units).collect();
    let mut rep = PathTagReport::default();
    if changes.is_empty() && cuts.iter().all(Option::is_none) {
        return Ok(rep);
    }
    // a break follows the device whose tag it carries
    let view_of = |d: &kxmodel::Device| d.placements.iter().find_map(|p| handle.get(p)).map(|x| x.0);
    let mut renames: Vec<(Handle, String)> = Vec::new();
    for &i in &changes {
        let u = &units[i];
        rep.renamed.push((u.current.clone(), naming.names[i].clone()));
        // a block that leaves its strip is named when it is split off
        if cuts[i].is_some() {
            continue;
        }
        renames.push((handles[i], naming.names[i].clone()));
        let old = tag_key(&u.current, &u.plant, &u.place);
        for b in devs.devices().iter().filter(|d| d.class == Class::Break && tag_key(&d.tag, &d.plant, &d.place) == old) {
            if let Some(h) = view_of(b) {
                renames.push((h, naming.names[i].clone()));
            }
        }
    }
    // first free every tag that changes, then give the new ones: two devices never meet on one tag
    for (k, ((sheet, device), _)) in renames.iter().enumerate() {
        s.apply(&Edit::RenameDevice { sheet: *sheet, device: *device, tag: format!("~{k}") })?;
    }
    for ((sheet, device), tag) in &renames {
        s.apply(&Edit::RenameDevice { sheet: *sheet, device: *device, tag: tag.clone() })?;
    }
    let mut numbered: Vec<DeviceId> = Vec::new();
    if opts.split_strips {
        numbered.extend(changes.iter().filter(|i| strips[**i]).map(|i| DeviceId::from_i64(units[*i].device)));
    }
    // further terminals first: they leave the main terminal they belong to before that one leaves its strip
    let order = cuts.iter().enumerate().filter_map(|(i, c)| c.as_ref().map(|c| (i, c)));
    let (apart, main): (Vec<_>, Vec<_>) = order.partition(|(_, c)| !c.main);
    for (i, cut) in apart.into_iter().chain(main) {
        let name = &naming.names[i];
        s.apply(&Edit::SplitStrip { sheet: cut.terminal.0, terminal: cut.terminal.1, rest: cut.rest.clone(), tag: name.clone() })?;
        let u = &units[i];
        let key = tag_key(name, &u.plant, &u.place);
        numbered.push(DeviceId::from_i64(u.device));
        numbered.extend(s.devices().devices().iter().filter(|d| tag_key(&d.tag, &d.plant, &d.place) == key).map(|d| d.id));
    }
    numbered.sort();
    numbered.dedup();
    for id in numbered {
        rep.terminals += numbering::number(s, Numbered::Terminals, Some(Strip::Terminals(id)), 1, true, "")?;
    }
    rep.renamed.retain(|(a, b)| a != b);
    Ok(rep)
}

/// The tag by the rule of a new device of a symbol whose tag would be `default` (`-K36`), put at `at` on `page`; what
/// the device gets once the rule has run. `None` when the rule leaves it: a device that takes the tag of another one
/// (a contact) or has no tag letter, a sheet of the principle diagram or a place outside the paths.
pub fn preview(s: &mut dyn Schematic, page: i64, at: kxmodel::P, default: &str, fixed: &HashSet<DeviceId>, opts: &PathTagOptions) -> Option<String> {
    let tag = default.trim().trim_start_matches(['-', '=', '+']);
    let (letter, _) = split_tag(tag);
    if letter.is_empty() || !letter.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let sheet = s.open_sheet(page)?;
    let m = s.sheet(sheet)?;
    let col = m.header.path_at(at[0]);
    let head = s.head(sheet)?;
    let mut g = gather(s, fixed, opts);
    // a main device has a tag nobody else carries; a contact takes the tag of its coil
    if m.kind.value == SheetKind::Principle || col == 0 || g.devs.by_tag(tag).is_some() {
        return None;
    }
    g.units.push(Unit { device: i64::MIN, age: i64::MAX, letter, plant: head.plant, place: head.place, key: (page, col, -at[1], at[0]), current: tag.to_string() });
    let naming = pathtags::names(&g.units, &g.reserved, opts);
    naming.names.last().cloned()
}

/// The path rule of an EWF project: on when the header `bmk` says so (`bks…`, `kbs…`) or the project file `kp` carries
/// `tag_rule = pfad`; the pattern from the project file, else by the header. `None`: tags stay as given.
pub fn ewf_rule(mode: &str, kp: Option<&KProject>) -> Option<PathTags> {
    ewf_settings(mode, kp).filter(|r| !r.off)
}

/// What an EWF project keeps of the path rule, on or off: the pattern, the options and the tags given by hand stay in
/// its project file while the rule is off. `None` when the rule is off and there is nothing to keep.
pub fn ewf_settings(mode: &str, kp: Option<&KProject>) -> Option<PathTags> {
    let on = mode_pattern(mode).is_some() || kp.is_some_and(|k| k.tag_rule == "pfad");
    let pattern = kp.map(|k| k.tag_pattern.trim()).filter(|p| !p.is_empty()).or_else(|| mode_pattern(mode)).unwrap_or(DEFAULT_PATTERN);
    let settings = PathTags {
        off: !on,
        pattern: if pattern == DEFAULT_PATTERN { String::new() } else { pattern.to_string() },
        reorder: kp.is_some_and(|k| k.tag_reorder),
        split_strips: kp.is_some_and(|k| k.tag_split_strips),
        running_cables: kp.is_some_and(|k| k.tag_cables_serial),
        fixed: kp.map(|k| k.fixed_tags.iter().map(|d| d.as_i64()).collect()).unwrap_or_default(),
    };
    (on || settings != PathTags { off: true, ..Default::default() }).then_some(settings)
}

/// Sets the numbering kind in the header `bmk` (first part; additions like `_pre_upr` stay). `false`: nothing changed.
pub fn set_mode(s: &mut Session, mode: &str) -> bool {
    let Some(p) = s.project_mut() else { return false };
    let cur = p.header("bmk").unwrap_or_else(|| "knn_pre_upr".into());
    let mut parts: Vec<&str> = cur.trim().split('_').collect();
    if parts.first() == Some(&mode) {
        return false;
    }
    if parts.is_empty() || parts[0].is_empty() {
        parts = vec!["knn", "pre", "upr"];
    }
    parts[0] = mode;
    let v = parts.join("_");
    if let Some(h) = p.main_mut().section_mut("HEADER") {
        h.set("bmk", &v);
    }
    p.mark_modified();
    true
}

/// [`ewf_settings`] of the session `s` with the project file stored next to it.
pub fn settings_of(s: &Session) -> Option<PathTags> {
    let kp = schema_path(s).and_then(|p| KProject::load(&sidecar_path(&p)));
    ewf_settings(&s.tag_format().mode, kp.as_ref())
}
