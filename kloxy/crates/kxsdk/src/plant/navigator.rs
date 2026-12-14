//! Device navigator: one row per AKS with everything that
//! represents the device in the schema.
//!
//! * **Elektro**: the electrical devices that carry the AKS (a text field such as Text 1),
//! * **Prinzip**: the principle symbols that have a text group for the AKS (`princlabel`),
//! * **Kanal**: the I/O boxes wired to those devices,
//! * **Artikel**: the article type of the electrical device, and whether the article data know it.
//!
//! Read only: the rows are made from the sheets, the plant model and the channel report. The
//! rows are what a person needs to see which device is missing in which place, and to jump there.

use crate::plant::aggregates::PlantModel;
use crate::principle::label::aggregate_for;
use kxewf::library::Article;
use kxewf::session::chantext::ChanReport;
use kxewf::session::Session;
use kxmodel::edit::Edit;
use kxmodel::{Field, ProjectIndex};
use std::collections::BTreeMap;

/// A symbol on a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevRef {
    pub page: i64,
    pub sym: kxmodel::PlacementId,
    /// BMK of an electrical device (`-B1`), empty otherwise
    pub tag: String,
}

/// The cabinet of an electrical device: its `+Ort`, the cabinet view of it and whether the device is
/// in the device list of the cabinet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CabRef {
    pub sym: kxmodel::PlacementId,
    pub ort: String,
    /// page and object of the cabinet view (`Work`) of this Ort, if the project has one
    pub view: Option<(i64, kxmodel::ElementId)>,
    /// the device (or the main device it belongs to) is in the cabinet list
    pub listed: bool,
}

/// An I/O box and its data point text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChanRef {
    pub page: i64,
    pub sym: kxmodel::PlacementId,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavRow {
    /// empty: an aggregate of the plant model that no device or text group uses yet
    pub aks: String,
    /// aggregate name, else the designation of the electrical device
    pub title: String,
    /// id of the aggregate in the plant model
    pub aggregate: Option<u32>,
    /// catalog product of the aggregate (`prod.siemens-qae2120`)
    pub product: Option<String>,
    pub electrical: Vec<DevRef>,
    pub principle: Vec<DevRef>,
    pub channels: Vec<ChanRef>,
    /// the cabinets of the electrical devices that have an Ort
    pub cabinet: Vec<CabRef>,
    /// article type written at the electrical device
    pub article: Option<String>,
    /// the article data have this type
    pub article_known: bool,
    /// AKS an aggregate without a device would have (`L01.PU01`), empty where there is a device or no aggregate
    pub suggest: String,
}

impl NavRow {
    pub fn has_electrical(&self) -> bool {
        !self.electrical.is_empty()
    }

    pub fn has_principle(&self) -> bool {
        !self.principle.is_empty()
    }

    pub fn has_channel(&self) -> bool {
        !self.channels.is_empty()
    }

    pub fn has_article(&self) -> bool {
        self.article.is_some()
    }

    /// A device of the row is in the device list of a cabinet (and so in its cabinet view).
    pub fn has_cabinet(&self) -> bool {
        self.cabinet.iter().any(|c| c.listed)
    }

    /// The row is expected to be in a cabinet view: a device has an Ort that has one.
    pub fn cabinet_expected(&self) -> bool {
        self.cabinet.iter().any(|c| c.view.is_some())
    }

    /// The AKS a new representation of this row gets: its own, else the one of the aggregate.
    pub fn target_aks(&self) -> Option<&str> {
        [self.aks.as_str(), self.suggest.as_str()].into_iter().find(|s| !s.is_empty())
    }

    /// The plant (`L01`): the AKS without its last level. Empty if the AKS has one level only.
    pub fn anlage(&self) -> String {
        self.target_aks().and_then(|a| a.rsplit_once('.')).map(|(p, _)| p.trim().to_string()).unwrap_or_default()
    }

    /// The device lacks its schematic or its principle representation.
    pub fn incomplete(&self) -> bool {
        !self.has_electrical() || !self.has_principle()
    }

    /// The label of the row: AKS, else the aggregate.
    pub fn label(&self) -> String {
        if self.aks.is_empty() {
            self.title.clone()
        } else {
            self.aks.clone()
        }
    }
}

/// Sort key that puts `TF2` before `TF10` and `L01.TF21` before `L01.TF30`.
fn natural_key(s: &str) -> Vec<(bool, String, u64)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut digit = false;
    for c in s.to_lowercase().chars().chain(std::iter::once('\0')) {
        let d = c.is_ascii_digit();
        if !cur.is_empty() && (d != digit || c == '\0') {
            out.push((digit, if digit { String::new() } else { cur.clone() }, if digit { cur.parse().unwrap_or(0) } else { 0 }));
            cur.clear();
        }
        if c != '\0' {
            cur.push(c);
            digit = d;
        }
    }
    out
}

/// What the rows are made from, as either store gives it.
pub struct NavSource<'a> {
    pub index: &'a ProjectIndex,
    pub devices: &'a kxmodel::Devices,
    /// the tag of a placement as a sheet shows it
    pub tag_of: Box<dyn Fn(kxmodel::PlacementId, i64) -> String + 'a>,
    /// the cabinet list (place) that holds a placement or its main symbol
    pub cabinet_listing: Box<dyn Fn(kxmodel::PlacementId) -> Option<String> + 'a>,
    /// the place of a sheet, with or without its sign
    pub page_place: Box<dyn Fn(i64) -> Option<String> + 'a>,
}

/// The cabinet of a device: the cabinet list that has it (or its main device), else the cabinet of
/// the Ort of its tag or page. `None` without both.
pub fn cabinet_of(s: &Session, sym: kxmodel::PlacementId) -> Option<CabRef> {
    let (ix, devs) = (s.index(), s.devices());
    let src = session_source(s, &ix, &devs);
    cabinet_in(&src, sym)
}

/// The source of a session; `ix` and `devs` are what `s.index()` and `s.devices()` gave.
fn session_source<'a>(s: &'a Session, ix: &'a ProjectIndex, devs: &'a kxmodel::Devices) -> NavSource<'a> {
    NavSource {
        index: ix,
        devices: devs,
        tag_of: Box::new(move |sym, page| s.tag_of(sym, page)),
        cabinet_listing: Box::new(move |sym| s.cabinet_listing(sym)),
        page_place: Box::new(move |page| s.page_settings(page).map(|ps| ps.ort)),
    }
}

fn cabinet_in(src: &NavSource, sym: kxmodel::PlacementId) -> Option<CabRef> {
    let devs = src.devices;
    let info = devs.placement(sym)?;
    let in_list = (src.cabinet_listing)(sym);
    let clean = |o: &str| o.trim().trim_matches('-').to_string();
    let own = || {
        let ken_ort = info.device.and_then(|d| devs.device(d)).map(|d| clean(&d.place)).filter(|o| !o.is_empty());
        ken_ort.or_else(|| (src.page_place)(info.page).map(|o| clean(&o)).filter(|o| !o.is_empty()))
    };
    let listed = in_list.is_some();
    let ort = in_list.or_else(own)?;
    let view = src.index.cabinet_view(&ort);
    Some(CabRef { sym, ort, view, listed })
}

/// All rows of the project, sorted by AKS; aggregates without an AKS at the end.
pub fn build(s: &Session, plant: &PlantModel, chan: &ChanReport, articles: &[Article]) -> Vec<NavRow> {
    let (ix, devs) = (s.index(), s.devices());
    let src = session_source(s, &ix, &devs);
    build_from(&src, plant, chan, articles)
}

/// [`build`] over what either store gives.
pub fn build_from(src: &NavSource, plant: &PlantModel, chan: &ChanReport, articles: &[Article]) -> Vec<NavRow> {
    let mut rows: BTreeMap<String, NavRow> = BTreeMap::new();
    let key = |aks: &str| aks.trim().to_ascii_uppercase();
    let ix = src.index;
    let page_of = |sym: kxmodel::PlacementId| ix.page_of(sym).unwrap_or(0);
    let text = |sym: kxmodel::PlacementId, f: Field| ix.text(sym, &f).unwrap_or_default().trim().to_string();
    for (dev, aks) in &chan.devices {
        let page = page_of(*dev);
        let tag = (src.tag_of)(*dev, page);
        let tag = if tag.starts_with("Sym ") { String::new() } else { tag };
        let r = rows.entry(key(aks)).or_insert_with(|| NavRow { aks: aks.clone(), ..Default::default() });
        r.electrical.push(DevRef { page, sym: *dev, tag });
        if let Some(c) = cabinet_in(src, *dev) {
            r.cabinet.push(c);
        }
    }
    for l in plant.princ_labels.iter().filter(|l| !l.aks.trim().is_empty()) {
        let r = rows.entry(key(&l.aks)).or_insert_with(|| NavRow { aks: l.aks.clone(), ..Default::default() });
        r.principle.push(DevRef { page: l.page, sym: l.sym, tag: String::new() });
    }
    for r in rows.values_mut() {
        r.electrical.sort_by_key(|d| (d.page, d.sym));
        r.principle.sort_by_key(|d| (d.page, d.sym));
        if let Some(a) = aggregate_for(plant, &r.aks) {
            r.aggregate = Some(a.id);
            r.product = a.product_id.clone();
            r.title = a.name.clone();
        }
        if let Some(first) = r.electrical.first() {
            if r.title.is_empty() {
                r.title = text(first.sym, Field::Desc);
            }
            let typ = text(first.sym, Field::Type);
            if !typ.is_empty() {
                r.article_known = articles.iter().any(|a| a.typ.trim().eq_ignore_ascii_case(&typ));
                r.article = Some(typ);
            }
        }
        for (ch, dev) in &chan.wired {
            if r.electrical.iter().any(|d| d.sym == *dev) {
                r.channels.push(ChanRef { page: page_of(*ch), sym: *ch, text: chan.tokens.get(ch).cloned().flatten().unwrap_or_default() });
            }
        }
        r.channels.sort_by_key(|c| (c.page, c.sym));
    }
    let mut out: Vec<NavRow> = rows.into_values().collect();
    out.sort_by_key(|r| natural_key(&r.aks));
    // aggregates nothing refers to yet
    let mut free: Vec<NavRow> = plant
        .aggregates
        .iter()
        .filter(|a| !out.iter().any(|r| r.aggregate == Some(a.id)))
        .map(|a| NavRow {
            title: a.title(),
            aggregate: Some(a.id),
            product: a.product_id.clone(),
            suggest: if a.anl.is_empty() { a.tag() } else { format!("{}.{}", a.anl, a.tag()) },
            ..Default::default()
        })
        .collect();
    free.sort_by_key(|r| natural_key(&r.title));
    out.extend(free);
    out
}

/// The rows (indices) by plant, in natural order of the plants; rows without a plant come last.
pub fn group_by_anlage(rows: &[NavRow]) -> Vec<(String, Vec<usize>)> {
    type PlantKey = Vec<(bool, String, u64)>;
    let mut by: BTreeMap<PlantKey, (String, Vec<usize>)> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        let a = r.anlage();
        // no plant: a key that sorts after every plant
        let key = if a.is_empty() { vec![(true, "zzzz".to_string(), u64::MAX)] } else { natural_key(&a) };
        by.entry(key).or_insert_with(|| (a, Vec::new())).1.push(i);
    }
    by.into_values().collect()
}

/// What [`delete_representations`] removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Deleted {
    /// devices of the schematic (symbol with its texts)
    pub symbols: usize,
    /// texts of principle groups
    pub texts: usize,
    /// principle groups
    pub groups: usize,
}

/// Deletes representations of a device: the symbols of the schematic with their texts, and the text
/// groups at principle symbols (the principle symbol itself stays). I/O boxes, the aggregate of the
/// plant model and the other representations stay; the navigator then shows the gap.
pub fn delete_representations(s: &mut Session, plant: &mut PlantModel, electrical: &[DevRef], principle: &[DevRef]) -> Deleted {
    let mut out = Deleted::default();
    for d in electrical {
        if let Some(ids) = s.device_objects(d.page, d.sym) {
            if crate::ops::apply(s, d.page, |sheet| Edit::Delete { sheet, ids }).is_ok() {
                out.symbols += 1;
            }
        }
    }
    for d in principle {
        if let Some(pos) = plant.princ_labels.iter().position(|l| l.page == d.page && l.sym == d.sym) {
            let label = plant.princ_labels.remove(pos);
            out.texts += crate::principle::label::remove(s, &label);
            out.groups += 1;
        }
    }
    out
}

/// What a filter of the navigator shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NavFilter {
    #[default]
    All,
    NoPrinciple,
    NoElectrical,
    NoChannel,
    NoArticle,
    NoCabinet,
}

impl NavFilter {
    pub const ALL: [(NavFilter, &'static str); 6] = [
        (NavFilter::All, "Alle"),
        (NavFilter::NoPrinciple, "Ohne Prinzip"),
        (NavFilter::NoElectrical, "Ohne Elektro"),
        (NavFilter::NoChannel, "Ohne Kanal"),
        (NavFilter::NoArticle, "Ohne Artikel"),
        (NavFilter::NoCabinet, "Ohne Schrank"),
    ];

    pub fn keeps(self, r: &NavRow) -> bool {
        match self {
            NavFilter::All => true,
            NavFilter::NoPrinciple => !r.has_principle(),
            NavFilter::NoElectrical => !r.has_electrical(),
            NavFilter::NoChannel => !r.has_channel(),
            // an article can only be missing where there is an electrical device to carry it
            NavFilter::NoArticle => r.has_electrical() && !r.has_article(),
            // only where a cabinet view exists to be in
            NavFilter::NoCabinet => r.cabinet_expected() && !r.has_cabinet(),
        }
    }
}

/// The counts for the header: (rows, without principle, without electrical, without article).
pub fn counts(rows: &[NavRow]) -> (usize, usize, usize, usize) {
    (rows.len(), rows.iter().filter(|r| !r.has_principle()).count(), rows.iter().filter(|r| !r.has_electrical()).count(), rows.iter().filter(|r| NavFilter::NoArticle.keeps(r)).count())
}

#[cfg(test)]
#[path = "navigator_tests.rs"]
mod tests;
