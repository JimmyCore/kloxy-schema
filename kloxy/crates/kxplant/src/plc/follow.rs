//! PLC data and PLC symbols follow each other: deleted symbols take their data along, stations and cards stay bound
//! to their symbol, new symbols are adopted, and the texts of all PLC symbols follow the data. Functions take the
//! session and the PLC data and return the new data; the caller saves it and makes the undo step.

use super::drawn::{self, card_of, full_tag, home, plain_tag, takes, Drawn};
use super::plug::{plug, plug_auto};
use super::texts::{card_texts, channel_texts};
use kxewf::session::Session;
use kxmodel::{DeviceId, ElementId, Field, PlacementId};
use kxplc::layout::layout;
use kxplc::{Catalog, PlcProject, Station};
use kxsdk::library::plc::{self as ps, PlcRole};
use std::collections::HashMap;

/// What [`adopt`] took over: the new PLC data, a line per adopted symbol and the tags to write.
#[derive(Clone, Debug, Default)]
pub struct Adopted {
    pub proj: PlcProject,
    pub took: Vec<String>,
    pub retag: Vec<(i64, PlacementId, String)>,
}

/// Sets a text only if it differs. Returns whether something changed.
pub fn put(s: &mut Session, page: i64, i: Option<ElementId>, t: &str) -> bool {
    let Some(i) = i else { return false };
    if drawn::text_of(s, page, i) == t {
        return false;
    }
    s.set_object_text(page, i, t);
    true
}

/// Card or PLC whose symbol is no longer in the schematic: the card is dropped (with its assignment). A PLC is
/// dropped when none of its cards is drawn any more; else it stays without a symbol (placing it again binds it). Never
/// drawn data (AI, table) stays. If the symbol shows another type (swapped in the schematic), the type follows;
/// `strict` (on opening): then the number belongs to another symbol (drawing not saved), so drop it. Returns the
/// new PLC data if something changed.
pub fn drop_deleted(s: &Session, before: &PlcProject, cat: &Catalog, types: &HashMap<String, String>, strict: bool) -> Option<PlcProject> {
    let here: HashMap<PlacementId, (PlcRole, String)> = drawn::drawn(s).into_iter().map(|d| (d.sym, (d.role, types.get(&d.sign).cloned().unwrap_or_default()))).collect();
    let valid = |sym: PlacementId, role: PlcRole, typ: &str| here.get(&sym).is_some_and(|(r, t)| *r == role && (!strict || t.is_empty() || t == typ));
    let mut proj = before.clone();
    // swapped in the schematic: the type follows the symbol
    if !strict {
        for st in proj.stations.iter_mut() {
            if let Some((_, t)) = st.sym.and_then(|s| here.get(&s)).filter(|(_, t)| !t.is_empty() && cat.get(t).is_some()) {
                st.head = t.clone();
            }
            for p in st.modules.iter_mut() {
                if let Some((PlcRole::Card, t)) = p.sym.and_then(|s| here.get(&s)).filter(|(_, t)| !t.is_empty() && cat.get(t).is_some()) {
                    p.typ = t.clone();
                }
            }
        }
    }
    // a PLC that is (also) in the schematic through drawn cards: dropped with the last one if it has no symbol
    let drawn_cards: std::collections::HashSet<u32> = proj.stations.iter().filter(|st| st.modules.iter().any(|p| p.sym.is_some())).map(|st| st.id).collect();
    for st in proj.stations.iter_mut() {
        let lost: Vec<u16> = st.modules.iter().filter(|p| p.sym.is_some_and(|s| !valid(s, PlcRole::Card, &p.typ))).map(|p| p.slot).collect();
        st.modules.retain(|p| !lost.contains(&p.slot));
        st.uses.retain(|u| !lost.contains(&u.slot));
    }
    proj.stations.retain_mut(|st| {
        let role = if layout(cat, st).rio { PlcRole::Card } else { PlcRole::Station };
        let still = st.modules.iter().any(|p| p.sym.is_some());
        match st.sym {
            Some(s) if !valid(s, role, &st.head) => {
                st.sym = None;
                // an RIO station is its symbol; a PLC stays while cards of it are drawn
                role == PlcRole::Station && still
            }
            None if drawn_cards.contains(&st.id) && !still => false,
            _ => true,
        }
    });
    (proj != *before).then_some(proj)
}

/// Station and card are bound to their symbol (`sym`): the tag on the page (by hand, by path) rules, the
/// data follows. Deleted symbols release the binding (the data stays). Unbound ones are bound through the tag
/// (older projects). Tags of PLC symbols are not fixed (the path rule may change them).
/// Returns the new PLC data and the PLC tags to free from `fixed_tags`, if something changes.
pub fn bind_identity(s: &Session, before: &PlcProject, fixed_tags: &[DeviceId], cat: &Catalog, types: &HashMap<String, String>) -> Option<(PlcProject, Vec<DeviceId>)> {
    let all = drawn::drawn(s);
    let mut proj = before.clone();
    let role_of_station = |st: &Station| if layout(cat, st).rio { PlcRole::Card } else { PlcRole::Station };
    // 1. bound ones: tag from the page
    for st in proj.stations.iter_mut() {
        let role = role_of_station(st);
        if let Some(s) = st.sym {
            match all.iter().find(|d| d.sym == s && d.role == role) {
                Some(d) if !d.txt.is_empty() && plain_tag(&st.tag) != d.txt => st.tag = format!("-{}", d.txt),
                Some(_) => {}
                None => st.sym = None,
            }
        }
        for p in st.modules.iter_mut() {
            if let Some(s) = p.sym {
                match all.iter().find(|d| d.sym == s && d.role == PlcRole::Card) {
                    Some(d) if !d.txt.is_empty() && plain_tag(&p.tag) != d.txt => p.tag = format!("-{}", d.txt),
                    Some(_) => {}
                    None => p.sym = None,
                }
            }
        }
    }
    // 2. unbound ones through the tag (before and after step 1), only with the same type: an inserted "-A1" is
    //    not the old PLC "-A1" of another type
    let same_typ = |d: &Drawn, typ: &str| types.get(&d.sign).is_none_or(|t| t == typ);
    let mut bound: std::collections::HashSet<PlacementId> = proj.stations.iter().flat_map(|st| st.sym.into_iter().chain(st.modules.iter().filter_map(|p| p.sym))).collect();
    for (k, st) in proj.stations.iter_mut().enumerate() {
        let role = role_of_station(st);
        let old = before.stations.get(k).filter(|o| o.id == st.id);
        if st.sym.is_none() {
            let names: Vec<String> = [Some(plain_tag(&st.tag)), old.map(|o| plain_tag(&o.tag))].into_iter().flatten().collect();
            if let Some(d) = all.iter().find(|d| d.role == role && !bound.contains(&d.sym) && names.contains(&d.txt) && same_typ(d, &st.head)) {
                st.sym = Some(d.sym);
                bound.insert(d.sym);
            }
        }
        let tags: Vec<(usize, Vec<String>)> = st
            .modules
            .iter()
            .enumerate()
            .filter(|(_, p)| p.sym.is_none())
            .map(|(i, p)| (i, [Some(plain_tag(&st.module_tag(p.slot))), old.map(|o| plain_tag(&o.module_tag(p.slot)))].into_iter().flatten().collect()))
            .collect();
        for (i, names) in tags {
            let typ = st.modules[i].typ.clone();
            if let Some(d) = all.iter().find(|d| d.role == PlcRole::Card && !bound.contains(&d.sym) && names.contains(&d.txt) && same_typ(d, &typ)) {
                st.modules[i].sym = Some(d.sym);
                if st.modules[i].tag.is_empty() {
                    st.modules[i].tag = format!("-{}", d.txt);
                }
                bound.insert(d.sym);
            }
        }
    }
    // 3. tags that earlier versions fixed (-A1, -A1.2): free again for the path rule
    let plc_kens: Vec<DeviceId> = all.iter().filter(|d| d.role != PlcRole::Channel && auto_tag(&d.txt)).filter_map(|d| kxsdk::principle::xrefs::ken_of_sym(s, d.sym)).collect();
    let unfix = fixed_tags.iter().any(|f| plc_kens.contains(f));
    (proj != *before || unfix).then_some((proj, plc_kens))
}

/// After saving renumbered the symbols: stations and cards point to their symbol again. Returns whether something
/// changed.
pub fn renumber(proj: &mut PlcProject, map: &HashMap<PlacementId, PlacementId>) -> bool {
    let mut changed = false;
    let mut remap = |v: &mut Option<PlacementId>| {
        if let Some(old) = *v {
            let new = map.get(&old).copied();
            if new != Some(old) {
                *v = new;
                changed = true;
            }
        }
    };
    for st in proj.stations.iter_mut() {
        remap(&mut st.sym);
        for p in st.modules.iter_mut() {
            remap(&mut p.sym);
        }
    }
    changed
}

/// "A1" or "A1.2": how an earlier version named station and card and fixed the tag.
pub fn auto_tag(txt: &str) -> bool {
    let Some(rest) = txt.strip_prefix('A') else { return false };
    let mut parts = rest.split('.');
    let num = |x: Option<&str>| x.is_some_and(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()));
    let (a, b, c) = (parts.next(), parts.next(), parts.next());
    num(a) && (b.is_none() || num(b)) && c.is_none()
}

/// Channel boxes follow their card through the contact slot (not only through the text): if a box is in the slot of a
/// channel of the card overview, it gets the tag (with plant and place) of the card and the channel of the slot.
/// Returns the page of each changed text.
pub fn boxes_follow_cards(s: &mut Session, proj: &PlcProject, cat: &Catalog) -> Vec<i64> {
    let all = drawn::drawn(s);
    let mut jobs: Vec<(i64, PlacementId, String, String)> = Vec::new();
    for c in all.iter().filter(|d| d.role == PlcRole::Card && !d.txt.is_empty()) {
        let Some((id, slot)) = card_of(cat, proj, &c.txt) else { continue };
        let st = proj.station(id).expect("card_of gives stations of the project");
        let Some(m) = kxplc::assign::module_type(cat, st, &layout(cat, st), slot) else { continue };
        let slots = s.devices().placement(c.sym).map(|p| p.slots.clone()).unwrap_or_default();
        for (i, (_, b)) in slots.iter().enumerate() {
            let (Some(b), Some(ch)) = (b, ps::slot_channel(m, i)) else { continue };
            let Some(bd) = all.iter().find(|d| d.sym == *b && d.role == PlcRole::Channel) else { continue };
            if bd.txt != c.txt || bd.anl != c.anl || bd.ort != c.ort {
                jobs.push((bd.page, bd.sym, full_tag(&c.anl, &c.ort, &c.txt), ch.name.clone()));
            }
        }
    }
    let mut pages = Vec::new();
    for (page, sym, tag, ch) in jobs {
        let _ = s.ensure_loaded(page);
        let (f, _) = drawn::parts(s, page, sym);
        for (k, t) in [(Field::Desc, &ch), (Field::Tag, &tag)] {
            if put(s, page, f.get(&k).copied(), t) {
                pages.push(page);
            }
        }
    }
    pages
}

/// Updates all PLC symbols to the PLC data: tag (plant and place of the card), slot of the channel on the
/// card overview, terminals, texts, slot rows of the station. Returns the number of changes and whether all pages
/// need drawing again.
pub fn sync(s: &mut Session, proj: &PlcProject, cat: &Catalog) -> (usize, bool) {
    let mut n = 0;
    let mut touch_all = false;
    let mut all = drawn::drawn(s);
    if all.is_empty() {
        return (0, false);
    }
    for p in all.iter().map(|d| d.page).collect::<std::collections::BTreeSet<_>>() {
        let _ = s.ensure_loaded(p);
    }
    // 1. channel boxes: tag like the card overview (plant, place), so they belong together
    for d in all.clone().iter().filter(|d| d.role == PlcRole::Channel && !d.txt.is_empty()) {
        let card = all.iter().find(|c| c.role == PlcRole::Card && c.txt == d.txt).cloned();
        let want = match card {
            Some(c) => (c.anl, c.ort),
            None => match card_of(cat, proj, &d.txt).and_then(|(id, _)| proj.station(id)).and_then(|st| home(&all, st, &[])) {
                Some(h) => h,
                None => continue,
            },
        };
        if (d.anl.clone(), d.ort.clone()) != want {
            let (f, _) = drawn::parts(s, d.page, d.sym);
            if put(s, d.page, f.get(&Field::Tag).copied(), &full_tag(&want.0, &want.1, &d.txt)) {
                n += 1;
            }
        }
    }
    all = drawn::drawn(s);
    // 2. contents
    for d in &all {
        let (f, pins) = drawn::parts(s, d.page, d.sym);
        match d.role {
            PlcRole::Channel => {
                let Some((id, slot)) = card_of(cat, proj, &d.txt) else { continue };
                let st = proj.station(id).expect("card_of gives stations of the project");
                let l = layout(cat, st);
                let Some(m) = kxplc::assign::module_type(cat, st, &l, slot) else { continue };
                let name = f.get(&Field::Desc).map(|i| drawn::text_of(s, d.page, *i)).unwrap_or_default();
                let Some(ch) = m.channel(name.trim()) else { continue };
                let [sig, addr, dp, txt] = channel_texts(cat, st, slot, ch);
                for (k, t) in [(Field::Desc, ch.name.clone()), (Field::Text(4), addr), (Field::Text(3), sig), (Field::Text(1), dp), (Field::Text(2), txt)] {
                    n += put(s, d.page, f.get(&k).copied(), &t) as usize;
                }
                // into the slot of the channel on the card overview (brings terminals and reference)
                let card = all.iter().find(|c| c.role == PlcRole::Card && c.txt == d.txt && c.anl == d.anl && c.ort == d.ort);
                let want = ps::channel_slot(m, &ch.name);
                if let (Some(c), Some(i)) = (card, want) {
                    let here = s.devices().placement(c.sym).is_some_and(|p| p.slots.get(i).map(|x| x.1) == Some(Some(d.sym)));
                    if !here {
                        if s.assign_contact_at(d.sym, i).is_some() {
                            n += 1;
                        }
                        touch_all = true;
                    }
                }
                // terminal numbers from the data (the same as in the slot of the overview; also without an overview)
                let (_, terms) = ps::tile_for(m, ch);
                for (p, t) in pins.iter().zip(&terms) {
                    n += put(s, d.page, Some(*p), t) as usize;
                }
            }
            PlcRole::Card => {
                let Some((id, slot)) = card_of(cat, proj, &d.txt) else { continue };
                let st = proj.station(id).expect("card_of gives stations of the project");
                let l = layout(cat, st);
                let Some(m) = kxplc::assign::module_type(cat, st, &l, slot) else { continue };
                let (head, foot) = card_texts(cat, st, slot, m);
                let at = all.iter().find(|s| s.role == PlcRole::Station && s.txt == plain_tag(&st.tag)).map(|s| format!("Station /{}", s.lage)).unwrap_or_default();
                for (k, t) in [(Field::Text(4), head), (Field::Note, foot), (Field::Location, at)] {
                    n += put(s, d.page, f.get(&k).copied(), &t) as usize;
                }
            }
            PlcRole::Station => {
                let Some(st) = proj.stations.iter().find(|s| plain_tag(&s.tag) == d.txt) else { continue };
                let bus = st.bus_addr.map(|a| format!("Bus-Adr {a}")).unwrap_or_default();
                n += put(s, d.page, f.get(&Field::Desc).copied(), &st.name) as usize;
                n += put(s, d.page, f.get(&Field::Text(4)).copied(), &bus) as usize;
                // row k = slot k of the CPU: points to the overview of the card there
                let rows = s.devices().placement(d.sym).map(|p| p.slots.len()).unwrap_or(0);
                for k in 0..rows {
                    let tag = plain_tag(&st.module_tag(k as u16));
                    let filled = st.module_at(k as u16).is_some();
                    let target = all.iter().find(|c| filled && c.role == PlcRole::Card && c.txt == tag).map(|c| c.sym);
                    if s.set_que_link(d.sym, k, target) {
                        n += 1;
                        touch_all = true;
                    }
                }
            }
        }
    }
    if n > 0 {
        let _ = s.refresh_contact_mirror();
        touch_all = true;
    }
    (n, touch_all)
}

/// Adopts drawn PLC and card symbols without data (placed from the library, pasted, copied). PLC:
/// one per symbol (or the PLC without a symbol of the same type). Card: a known unbound card of the same type,
/// else the slot from the tag ("-A1.3"), else the single fitting PLC; else it stays unplugged.
/// Returns the new PLC data, what was adopted and the tags to write (page, symbol, full tag).
pub fn adopt(s: &Session, proj: &PlcProject, cat: &Catalog, types: &HashMap<String, String>) -> Adopted {
    let mut took = Vec::new();
    let all = drawn::drawn(s);
    let mut proj = proj.clone();
    let bound: std::collections::HashSet<PlacementId> = proj.stations.iter().flat_map(|st| st.sym.into_iter().chain(st.modules.iter().filter_map(|p| p.sym))).collect();
    let mut retag: Vec<(i64, PlacementId, String, String, String)> = Vec::new();
    // 1. station symbols: one station per symbol, tag from the page
    for d in all.iter().filter(|d| d.role == PlcRole::Station && !bound.contains(&d.sym)) {
        let Some(m) = types.get(&d.sign).and_then(|t| cat.get(t)) else { continue };
        // a PLC without a symbol of the same type (symbol deleted and placed again, cut and pasted): bind
        let free: Vec<u32> = proj.stations.iter().filter(|s| s.sym.is_none() && s.head == m.typ).map(|s| s.id).collect();
        if let [id] = free[..] {
            let st = proj.station_mut(id).expect("just read");
            st.sym = Some(d.sym);
            if !d.txt.is_empty() {
                st.tag = format!("-{}", d.txt);
            }
            took.push(format!("{} {} verbunden", st.tag, m.typ));
            continue;
        }
        let taken = proj.stations.iter().any(|s| plain_tag(&s.tag) == d.txt);
        let tag = if d.txt.is_empty() || taken { proj.next_tag() } else { format!("-{}", d.txt) };
        let id = proj.next_id();
        proj.stations.push(Station { id, tag: tag.clone(), family: m.family.clone(), head: m.typ.clone(), sym: Some(d.sym), ..Default::default() });
        if plain_tag(&tag) != d.txt {
            retag.push((d.page, d.sym, d.anl.clone(), d.ort.clone(), plain_tag(&tag)));
        }
        took.push(format!("{tag} {}", m.typ));
    }
    // 2. card overviews: into the PLC from the tag ("-A1.3") or into the single fitting one; else unplugged
    //    (right click: plug into PLC). Never create a PLC by itself.
    for d in all.iter().filter(|d| d.role == PlcRole::Card && !bound.contains(&d.sym)) {
        let Some(m) = types.get(&d.sign).and_then(|t| cat.get(t)).cloned() else { continue };
        if m.kind == kxplc::ModuleKind::Rio {
            // an E-Line module is the station itself
            let taken = proj.stations.iter().any(|s| plain_tag(&s.tag) == d.txt);
            let tag = if d.txt.is_empty() || taken { proj.next_tag() } else { format!("-{}", d.txt) };
            let id = proj.next_id();
            proj.stations.push(Station { id, tag: tag.clone(), family: m.family.clone(), head: m.typ.clone(), sym: Some(d.sym), ..Default::default() });
            if plain_tag(&tag) != d.txt {
                retag.push((d.page, d.sym, d.anl.clone(), d.ort.clone(), plain_tag(&tag)));
            }
            took.push(format!("{tag} {}", m.typ));
            continue;
        }
        // the data already knows the card (same type, bound to no symbol): bind instead of plugging anew
        let known: Vec<(u32, u16)> = proj.stations.iter().flat_map(|st| st.modules.iter().filter(|p| p.sym.is_none() && p.typ == m.typ).map(move |p| (st.id, p.slot))).collect();
        if let [(id, slot)] = known[..] {
            let st = proj.station_mut(id).expect("just read");
            if let Some(p) = st.module_at_mut(slot) {
                p.sym = Some(d.sym);
                if !d.txt.is_empty() {
                    p.tag = format!("-{}", d.txt);
                }
            }
            let tag = st.module_tag(slot);
            if plain_tag(&tag) != d.txt {
                retag.push((d.page, d.sym, d.anl.clone(), d.ort.clone(), plain_tag(&tag)));
            }
            took.push(format!("{tag} {} verbunden", m.typ));
            continue;
        }
        let mut placed: Option<(u32, u16)> = None;
        let wish = d.txt.rsplit_once('.').and_then(|(st, sl)| Some((proj.stations.iter().find(|s| plain_tag(&s.tag) == st && takes(s, &m))?.id, sl.parse::<u16>().ok()?)));
        if let Some((id, slot)) = wish {
            let mut p = proj.clone();
            if plug(cat, &mut p, id, &m.typ, Some(slot), "", false).is_ok() {
                proj = p;
                placed = Some((id, slot));
            }
        }
        if placed.is_none() {
            let fit: Vec<u32> = proj.stations.iter().filter(|s| takes(s, &m) && !layout(cat, s).rio).map(|s| s.id).collect();
            if let [id] = fit[..] {
                let mut p = proj.clone();
                if let Ok((slot, _)) = plug_auto(cat, &mut p, id, &m.typ) {
                    proj = p;
                    placed = Some((id, slot));
                }
            }
        }
        let Some((id, slot)) = placed else { continue };
        // the tag from the page, unless it already belongs to another card (inserted template, copy) or
        // is a "-A1.2" of another PLC: then the PLC's ("-A2.0")
        let stag = plain_tag(&proj.station(id).expect("just plugged").tag);
        let taken = proj.stations.iter().any(|s| s.modules.iter().any(|p| !(s.id == id && p.slot == slot) && plain_tag(&s.module_tag(p.slot)) == d.txt));
        let foreign = auto_tag(&d.txt) && !d.txt.starts_with(&format!("{stag}."));
        let own = !d.txt.is_empty() && !taken && !foreign;
        let st = proj.station_mut(id).expect("just plugged");
        if let Some(p) = st.module_at_mut(slot) {
            p.sym = Some(d.sym);
            p.tag = if own { format!("-{}", d.txt) } else { String::new() };
        }
        let tag = st.module_tag(slot);
        if plain_tag(&tag) != d.txt {
            retag.push((d.page, d.sym, d.anl.clone(), d.ort.clone(), plain_tag(&tag)));
        }
        took.push(format!("{tag} {} in {}", m.typ, st.tag));
    }
    let retag = retag.into_iter().map(|(page, sym, anl, ort, txt)| (page, sym, full_tag(&anl, &ort, &txt))).collect();
    Adopted { proj, took, retag }
}
