//! PLC channels: the channel rows of a card and the boxes linked with them. Row and box show the same address, texts and
//! terminals, so a change of one is a change of both, on every sheet: the register holds it, the sheets follow in
//! [`refresh`].

use super::text::{put_part_text, refresh_outline};
use super::{owner, set_owner, Register};
use crate::file::{self, ChannelRec, Class, Item, Known, Origin, Part, PlacementRec, Role};
use kxmodel::edit::EditError;
use kxmodel::{ElementId, IoClass, PlacementId, Sheet, Signal};

fn refuse(text: &str) -> EditError {
    EditError::Refused(text.into())
}

/// A channel row of a card (`lMod_*`): a part symbol of the card.
fn is_row(p: &PlacementRec) -> bool {
    p.card.is_some() && p.class == Class::PlcModule && p.role == Role::LinkedPart
}

/// A box showing a channel (`LAbb_*`).
fn is_box(p: &PlacementRec) -> bool {
    p.class == Class::PlcChannel && p.role == Role::Linked
}

fn at(reg: &Register, id: i64) -> Option<usize> {
    reg.placements.iter().position(|p| p.id == id)
}

fn text_of(p: &PlacementRec, n: u8) -> String {
    p.texts.iter().find(|t| t.number == n).map(|t| t.text.trim().to_string()).unwrap_or_default()
}

fn put_number(p: &mut PlacementRec, n: u8, text: &str) {
    let text = text.trim();
    let i = p.texts.iter().position(|t| t.number == n);
    match (i, text.is_empty()) {
        (Some(i), true) => {
            p.texts.remove(i);
        }
        (Some(i), false) => p.texts[i].text = text.to_string(),
        (None, true) => {}
        (None, false) => {
            let i = p.texts.iter().position(|t| t.number > n).unwrap_or(p.texts.len());
            p.texts.insert(i, file::NumberedText { number: n, text: text.to_string() });
        }
    }
}

/// The address of a channel as the register keeps it: with the class its last part names.
fn put_address(p: &mut PlacementRec, address: &str) {
    let a = address.trim();
    let signal = p.channel.take().and_then(|c| c.signal).or_else(|| Signal::parse_loose(&p.title).map(|s| Known { value: s.code().to_string(), origin: Origin::Estimated }));
    let class = a.rsplit('.').next().and_then(IoClass::of_channel_name).map(|c| Known { value: c.code().to_string(), origin: Origin::Estimated });
    p.channel = Some(ChannelRec { address: (!a.is_empty()).then(|| Known { value: a.to_string(), origin: Origin::Set }), class, signal });
}

fn address_of(p: &PlacementRec) -> String {
    p.channel.as_ref().and_then(|c| c.address.as_ref()).map(|a| a.value.trim().to_string()).unwrap_or_default()
}

/// Sets the text `field` (`desc` is the address, `text1` to `text3` the data point, plant and function) of the channel
/// row or box `pid` and of its partner. `false` when the field is no channel text.
pub(super) fn set_text(reg: &mut Register, pid: i64, field: &str, text: &str) -> bool {
    let number = match field {
        "desc" => None,
        f => match f.strip_prefix("text").and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=3).contains(n)) {
            Some(n) => Some(n),
            None => return false,
        },
    };
    let Some(i) = at(reg, pid) else { return false };
    let partner = reg.placements[i].master.and_then(|m| at(reg, m)).filter(|j| is_row(&reg.placements[*j]) || is_box(&reg.placements[*j]));
    for k in std::iter::once(i).chain(partner) {
        let p = &mut reg.placements[k];
        match number {
            None => put_address(p, text),
            Some(n) => put_number(p, n, text),
        }
        reg.channels.push(p.id);
    }
    true
}

/// Releases the channel row or box `pid` and its partner from each other; a box loses what it took from the channel.
fn release(reg: &mut Register, pid: i64) -> usize {
    let Some(i) = at(reg, pid).filter(|i| is_row(&reg.placements[*i]) || is_box(&reg.placements[*i])) else { return 0 };
    let partner = reg.placements[i].master.and_then(|m| at(reg, m));
    let mut released = 0usize;
    for k in std::iter::once(i).chain(partner) {
        let p = &mut reg.placements[k];
        p.master = None;
        if is_box(p) {
            set_owner(p, None);
            p.texts.retain(|t| t.number > 3);
            p.pins.clear();
            put_address(p, "");
        }
        reg.channels.push(p.id);
        released += 1;
    }
    released.saturating_sub(1)
}

/// Links the box `view` with the channel row `row`, or releases `view` from its partner.
pub(super) fn link(reg: &mut Register, m: &Sheet, view: ElementId, row: Option<PlacementId>) -> Result<(), EditError> {
    let pid = m.device_of(view).and_then(|d| d.placement).ok_or(EditError::WrongElement(view, "kein Teil eines Geräts"))?.as_i64();
    let Some(row) = row else {
        release(reg, pid);
        return Ok(());
    };
    let row = row.as_i64();
    let (Some(r), Some(b)) = (at(reg, row), at(reg, pid)) else { return Err(refuse("Kanalzeile nicht gefunden.")) };
    if !is_row(&reg.placements[r]) {
        return Err(refuse("Das Ziel ist keine Kanalzeile."));
    }
    if !is_box(&reg.placements[b]) {
        return Err(refuse("Das gewählte Symbol ist keine SPS-Box."));
    }
    // an empty data point, plant or function of the row takes the box's, as the box shows them before it is released
    let from_box: Vec<(u8, String)> = (1..=3).filter(|n| text_of(&reg.placements[r], *n).is_empty()).map(|n| (n, text_of(&reg.placements[b], n))).filter(|(_, t)| !t.is_empty()).collect();
    if let Some(old) = reg.placements[r].master.filter(|o| *o != pid) {
        release(reg, old);
    }
    if let Some(old) = reg.placements[b].master.filter(|o| *o != row) {
        release(reg, old);
    }
    for (n, t) in &from_box {
        put_number(&mut reg.placements[r], *n, t);
    }
    let (device, address, pins) = (owner(&reg.placements[r]), address_of(&reg.placements[r]), reg.placements[r].pins.clone());
    let texts: Vec<String> = (1..=3).map(|n| text_of(&reg.placements[r], n)).collect();
    let bx = &mut reg.placements[b];
    bx.master = Some(row);
    set_owner(bx, device);
    for (n, t) in (1..=3).zip(&texts) {
        put_number(bx, n, t);
    }
    bx.pins = pins;
    put_address(bx, &address);
    reg.placements[r].master = Some(pid);
    reg.channels.extend([row, pid]);
    Ok(())
}

/// The symbol `row` becomes channel `_index` of `card` with `address` and the terminals `pins`.
pub(super) fn seat(reg: &mut Register, m: &Sheet, row: ElementId, card: PlacementId, address: &str, pins: &[String]) -> Result<(), EditError> {
    let pid = m.device_of(row).and_then(|d| d.placement).ok_or(EditError::WrongElement(row, "kein Teil eines Geräts"))?.as_i64();
    let i = at(reg, pid).ok_or_else(|| refuse("Symbol nicht gefunden."))?;
    let p = &mut reg.placements[i];
    p.card = Some(card.as_i64());
    p.pins = pins.to_vec();
    put_address(p, address);
    reg.channels.push(pid);
    Ok(())
}

/// Every view of the channels `ids` on every sheet shows what the register says: address, texts, terminals, where its
/// partner is, and on a box the tag of its card.
pub(super) fn refresh(folder: &mut crate::Folder, ids: &[i64]) {
    let placements: std::collections::HashMap<i64, PlacementRec> = folder.data.placements.iter().filter(|p| ids.contains(&p.id)).map(|p| (p.id, p.clone())).collect();
    let locations: std::collections::HashMap<i64, String> = folder.data.placements.iter().map(|p| (p.id, p.location.clone())).collect();
    let tags: std::collections::HashMap<i64, String> = folder.data.devices.iter().map(|d| (d.id, d.tag.clone())).collect();
    let sheets: Vec<u32> = folder.data.project.sheets.iter().map(|s| s.id).collect();
    for id in sheets {
        let Ok(f) = folder.sheet(id) else { continue };
        for item in f.items.iter_mut() {
            let Item::Device(d) = item else { continue };
            let Some(p) = d.placement.and_then(|x| placements.get(&x)) else { continue };
            // the tag of the card as it is, without plant and place: the box shows the card it belongs to
            let tag = owner(p)
                .and_then(|x| tags.get(&x))
                .map(|t| t.trim())
                .filter(|t| !t.is_empty())
                .map(|t| if t.starts_with(['-', '=', '+']) { t.to_string() } else { format!("-{t}") })
                .unwrap_or_default();
            let place = p.master.and_then(|m| locations.get(&m)).filter(|l| !l.is_empty()).map(|l| format!("/{l}")).unwrap_or_default();
            let mut pin = 0;
            for part in d.parts.iter_mut() {
                let want = match part {
                    Part::Text { field, .. } => match field.as_str() {
                        "tag" if is_box(p) => Some(tag.clone()),
                        "desc" => Some(address_of(p)),
                        "location" => Some(place.clone()),
                        f => f.strip_prefix("text").and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=3).contains(n)).map(|n| text_of(p, n)),
                    },
                    Part::Pin { label: Some(_), .. } => {
                        pin += 1;
                        Some(p.pins.get(pin - 1).cloned().unwrap_or_default())
                    }
                    _ => None,
                };
                let differs = match (&want, &*part) {
                    (Some(w), Part::Text { text, .. }) => text.trim() != w.trim(),
                    (Some(w), Part::Pin { label: Some(l), .. }) => l.text.trim() != w.trim(),
                    _ => false,
                };
                if let (Some(w), true) = (want, differs) {
                    put_part_text(part, &w);
                }
            }
            refresh_outline(d);
        }
    }
}
