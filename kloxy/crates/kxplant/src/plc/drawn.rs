//! PLC symbols drawn in the schematic: stations, card overviews and channel boxes, where they are and which are loose.

use super::plug::PlcBind;
use kxewf::session::Session;
use kxmodel::{ElementId, Field};
use kxplc::layout::layout;
use kxplc::{Catalog, ModuleType, PlcProject, Station};
use kxsdk::library::plc::{self as ps, PlcRole};
use serde::Serialize;
use std::collections::HashMap;

/// A PLC symbol in the schematic.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub sym: kxmodel::PlacementId,
    pub page: i64,
    pub role: PlcRole,
    /// Tag without prefix, upper case ("A1.3"), plant and place
    pub txt: String,
    pub anl: String,
    pub ort: String,
    pub lage: String,
    /// Symbol id ("SPU003")
    pub sign: String,
}

/// All PLC symbols of the project (from the project file, without loading pages).
pub fn drawn(s: &Session) -> Vec<Drawn> {
    let devs = s.devices();
    devs.placements()
        .iter()
        .filter(|p| p.page != 0)
        .filter_map(|p| {
            let role = ps::role_of(&p.symbol).filter(|_| ps::is_plc_symbol(&p.symbol))?;
            let dev = p.device.and_then(|d| devs.device(d));
            let g = |f: fn(&kxmodel::Device) -> &String| dev.map(|d| f(d).clone()).unwrap_or_default();
            Some(Drawn { sym: p.id, page: p.page, role, txt: g(|d| &d.tag).to_uppercase(), anl: g(|d| &d.plant), ort: g(|d| &d.place), lage: p.location.clone(), sign: p.symbol.clone() })
        })
        .collect()
}

/// Where things are drawn (location "12.3"): stations and cards by tag, channels by (tag, channel).
#[derive(Default)]
pub struct DrawnIndex {
    /// Location per symbol (station and card are bound to their symbol)
    pub by_sym: HashMap<kxmodel::PlacementId, String>,
    pub stations: HashMap<String, String>,
    pub cards: HashMap<String, String>,
    pub channels: HashMap<(String, String), String>,
}

impl DrawnIndex {
    pub fn card(&self, tag: &str) -> String {
        self.cards.get(&plain_tag(tag)).cloned().unwrap_or_default()
    }
    /// Location through the binding, else through the tag
    pub fn bound(&self, sym: Option<kxmodel::PlacementId>, tag: &str, card: bool) -> String {
        sym.and_then(|s| self.by_sym.get(&s).cloned()).unwrap_or_else(|| if card { self.card(tag) } else { self.stations.get(&plain_tag(tag)).cloned().unwrap_or_default() })
    }
    pub fn channel(&self, tag: &str, ch: &str) -> String {
        self.channels.get(&(plain_tag(tag), ch.trim().to_uppercase())).cloned().unwrap_or_default()
    }
}

/// All drawn PLC symbols with location. Channel boxes only from loaded pages (the channel is in the field).
pub fn drawn_index(s: &Session, proj: &PlcProject) -> DrawnIndex {
    let mut x = DrawnIndex::default();
    for d in drawn(s) {
        x.by_sym.insert(d.sym, d.lage.clone());
        // a symbol bound to data belongs to exactly that station or card (through `by_sym`), not to another one
        // with the same tag by chance
        if d.role != PlcRole::Channel && is_bound(proj, d.sym) {
            continue;
        }
        match d.role {
            PlcRole::Station => {
                x.stations.insert(d.txt, d.lage);
            }
            PlcRole::Card => {
                x.cards.insert(d.txt, d.lage);
            }
            PlcRole::Channel => {
                let ch = parts(s, d.page, d.sym).0.get(&Field::Desc).map(|i| text_of(s, d.page, *i)).unwrap_or_default();
                if !ch.trim().is_empty() {
                    x.channels.insert((d.txt, ch.trim().to_uppercase()), d.lage);
                }
            }
        }
    }
    x
}

/// Tag with plant and place for input ("=H01+SGK-A1.3").
pub fn full_tag(anl: &str, ort: &str, txt: &str) -> String {
    let mut s = String::new();
    if !anl.is_empty() {
        s.push_str(&format!("={anl}"));
    }
    if !ort.is_empty() {
        s.push_str(&format!("+{ort}"));
    }
    s.push_str(&format!("-{txt}"));
    s
}

/// Where the station lives (plant, place): where its station symbol or one of its card overviews is drawn.
pub fn home(all: &[Drawn], st: &Station, slots: &[String]) -> Option<(String, String)> {
    let t = plain_tag(&st.tag);
    all.iter().find(|d| d.role == PlcRole::Station && d.txt == t).or_else(|| all.iter().find(|d| d.role == PlcRole::Card && slots.contains(&d.txt))).map(|d| (d.anl.clone(), d.ort.clone()))
}

/// Objects of a placed symbol on its page: element per field kind, pins in order.
pub fn parts(s: &Session, page: i64, sym: kxmodel::PlacementId) -> (HashMap<Field, ElementId>, Vec<ElementId>) {
    s.model(page).map(|m| m.parts_of(sym)).map(|(f, pins)| (f.into_iter().collect(), pins)).unwrap_or_default()
}

/// Text of an element on a page.
pub fn text_of(s: &Session, page: i64, i: ElementId) -> String {
    s.doc(page).and_then(|d| d.obj(i)).and_then(|o| o.text()).unwrap_or_default()
}

/// Is the symbol already drawn? Every station, card and channel has exactly one representation of this kind
/// (main representation once, channel once). Returns the location.
pub fn already(s: &Session, st: &Station, b: &PlcBind, skip: Option<kxmodel::PlacementId>) -> Option<String> {
    let txt = match b.slot {
        None => plain_tag(&st.tag),
        Some(slot) => plain_tag(&st.module_tag(slot)),
    };
    let role = match (&b.slot, &b.channel) {
        (None, _) => PlcRole::Station,
        (Some(_), None) => PlcRole::Card,
        (Some(_), Some(_)) => PlcRole::Channel,
    };
    drawn(s)
        .into_iter()
        .filter(|d| Some(d.sym) != skip && d.role == role && d.txt == txt)
        .find(|d| match &b.channel {
            None => true,
            Some(c) => parts(s, d.page, d.sym).0.get(&Field::Desc).is_some_and(|i| text_of(s, d.page, *i).trim().eq_ignore_ascii_case(c)),
        })
        .map(|d| d.lage)
}

/// Message for a symbol that is already drawn.
pub fn already_msg(st: &Station, b: &PlcBind, lage: &str) -> String {
    match (&b.slot, &b.channel) {
        (None, _) => format!("Die Station {} ist schon gezeichnet (/{lage}).", st.tag),
        (Some(s), None) => format!("Die Kartenübersicht {} ist schon gezeichnet (/{lage}). Sie steht nur einmal im Schema.", st.module_tag(*s)),
        (Some(s), Some(c)) => format!("{c} von {} ist schon gezeichnet (/{lage}). Jeder Kanal steht nur einmal im Schema.", st.module_tag(*s)),
    }
}

/// Tag without prefix, upper case.
pub fn plain_tag(tag: &str) -> String {
    tag.trim().trim_start_matches(['-', '=', '+']).to_uppercase()
}

/// Whether a station or card is bound to this symbol.
pub fn is_bound(proj: &PlcProject, sym: kxmodel::PlacementId) -> bool {
    proj.stations.iter().any(|st| st.sym == Some(sym) || st.modules.iter().any(|p| p.sym == Some(sym)))
}

/// Overview of an E-Line module (a station itself)?
pub fn rio_symbol(cat: &Catalog, types: &HashMap<String, String>, d: &Drawn) -> bool {
    types.get(&d.sign).and_then(|t| cat.get(t).map(|m| m.kind == kxplc::ModuleKind::Rio)).unwrap_or(false)
}

/// Where a card is plugged: (station, slot) for the tag.
pub fn card_of(cat: &Catalog, proj: &PlcProject, txt: &str) -> Option<(u32, u16)> {
    for st in &proj.stations {
        let l = layout(cat, st);
        for sl in &l.slots {
            if kxplc::assign::module_type(cat, st, &l, sl.slot).is_some() && plain_tag(&st.module_tag(sl.slot)) == txt {
                return Some((st.id, sl.slot));
            }
        }
        if l.rio && (plain_tag(&st.tag) == txt || plain_tag(&st.module_tag(0)) == txt) {
            return Some((st.id, 0));
        }
    }
    None
}

/// Drawn PLC symbols that are not (yet) a PLC: the next follow-up adopts them.
pub fn orphans(s: &Session, cat: &Catalog, proj: &PlcProject, types: &HashMap<String, String>) -> usize {
    drawn(s).iter().filter(|d| d.role == PlcRole::Station && !is_bound(proj, d.sym) && !proj.stations.iter().any(|st| st.sym.is_none() && plain_tag(&st.tag) == d.txt)).count()
        + drawn(s).iter().filter(|d| d.role == PlcRole::Card && !is_bound(proj, d.sym) && card_of(cat, proj, &d.txt).is_none() && rio_symbol(cat, types, d)).count()
}

/// Pages where PLC symbols lie on a principle diagram (loaded pages only): there they are not devices.
pub fn on_principle(s: &Session) -> Vec<i64> {
    s.page_list()
        .iter()
        .map(|p| p.0)
        .filter(|n| s.is_principle_sheet(*n))
        .filter(|n| s.doc(*n).is_some() && s.model(*n).is_some_and(|m| m.devices.iter().any(|d| ps::is_plc_symbol(&d.symbol_name))))
        .collect()
}

/// A channel box in the schematic without a channel (placed from the symbols, copied, card removed).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LooseBox {
    pub sym: kxmodel::PlacementId,
    pub page: i64,
    pub lage: String,
    /// Card overview that is not plugged into any PLC (else: channel box without channel)
    pub card: bool,
    /// Card: tag, type and why it is not plugged
    pub tag: String,
    pub typ: String,
    pub why: String,
}

/// Why a card is not plugged into any PLC (short, for tab, menu and message).
pub fn unplugged_why(cat: &Catalog, proj: &PlcProject, m: &ModuleType) -> String {
    let fit: Vec<&Station> = proj.stations.iter().filter(|s| takes(s, m) && !layout(cat, s).rio).collect();
    if proj.stations.iter().all(|s| layout(cat, s).rio) {
        return "keine SPS im Schema".into();
    }
    match fit.len() {
        0 => format!("passt in keine SPS ({})", m.family.trim_start_matches("saia.").to_uppercase()),
        1 => "SPS voll".into(),
        _ => "mehrere SPS: Rechtsklick".into(),
    }
}

/// Cards and channel boxes in the schematic that belong to no PLC.
pub fn loose(s: &Session, cat: &Catalog, proj: &PlcProject, types: &HashMap<String, String>) -> Vec<LooseBox> {
    let all = drawn(s);
    let cards = all.iter().filter(|d| d.role == PlcRole::Card && !is_bound(proj, d.sym) && card_of(cat, proj, &d.txt).is_none()).map(|d| {
        let m = types.get(&d.sign).and_then(|t| cat.get(t));
        LooseBox {
            sym: d.sym,
            page: d.page,
            lage: d.lage.clone(),
            card: true,
            tag: if d.txt.is_empty() { String::new() } else { format!("-{}", d.txt) },
            typ: m.map(|m| m.typ.clone()).unwrap_or_default(),
            why: m.map(|m| unplugged_why(cat, proj, m)).unwrap_or_default(),
        }
    });
    let boxes = all
        .iter()
        .filter(|d| d.role == PlcRole::Channel)
        .filter(|d| {
            if d.txt.is_empty() || card_of(cat, proj, &d.txt).is_none() {
                return true;
            }
            // empty channel (only visible on loaded pages)
            let (f, _) = parts(s, d.page, d.sym);
            f.get(&Field::Desc).is_some_and(|i| text_of(s, d.page, *i).trim().is_empty())
        })
        .map(|d| LooseBox { sym: d.sym, page: d.page, lage: d.lage.clone(), card: false, tag: String::new(), typ: String::new(), why: String::new() });
    cards.chain(boxes).collect()
}

/// Does the station take this card? Same family or one whose I/O modules take the family (PCD1 takes PCD2).
pub fn takes(st: &Station, m: &ModuleType) -> bool {
    st.family == m.family || kxplc::catalog::family(&st.family).is_some_and(|f| f.io_from.contains(&m.family.as_str()))
}
