//! Navigation along the links of a project ("Verweise"):
//! * coil → contacts: every `sQue` slot of a coil points to the contact in
//!   that slot (`que <TYPE>_<n>` / `sym <contact>` in the coil's `Sym`);
//! * contact → coil, interruption point → counterpart, sub symbol → main
//!   symbol: the `sym` line of the `Sym` (outside `que` blocks);
//! * back links: every `Sym` whose master is the clicked one (e.g. the
//!   counterpart of an interruption point that points back).
//!
//! Only reads data; nothing here changes the project.

use super::xref::{master_of, que_slots};
use super::Session;
use crate::project::rec_index;
use crate::raw::Record;

/// A place a link leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkTarget {
    /// what it is, e.g. "Kontakt -K1 /12.3"
    pub label: String,
    pub page: i64,
    pub placement: kxmodel::PlacementId,
    /// position of the symbol on its page (page coordinates, y up)
    pub pt: Option<[f64; 2]>,
}

/// Plain role of a symbol kind, for labels.
pub fn role_of(kind: &str) -> &'static str {
    let k = kind.trim();
    if is_reference_kind(k) {
        "Verweis"
    } else if k.contains("Kon") {
        "Kontakt"
    } else if k.contains("Spu") || k.starts_with("LSpu") || k.starts_with("MSpu") {
        "Spule"
    } else if k.contains("Kle") {
        "Klemme"
    } else if k.contains("Kab") {
        "Kabel"
    } else {
        "Symbol"
    }
}

/// Interruption points and page references: `lAbb_*` / `LAbb_*` (EWF
/// writes both), `lVer*` / `LVer*`.
pub fn is_reference_kind(kind: &str) -> bool {
    let k = kind.trim().to_ascii_lowercase();
    k.starts_with("labb") || k.starts_with("lver")
}

/// The first web address in a text ("https://…", "http://…", "www.…"), with
/// trailing punctuation removed; "www." gets "https://".
pub fn url_in(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let start = ["https://", "http://", "www."].iter().filter_map(|p| lower.find(p)).min()?;
    let rest = &text[start..];
    let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>' | '«' | '»')).unwrap_or(rest.len());
    let url = rest[..end].trim_end_matches(['.', ',', ';', ':', ')', ']', '!', '?']);
    if url.len() < 8 || !url[4..].contains('.') {
        return None;
    }
    Some(if url.to_ascii_lowercase().starts_with("www.") { format!("https://{url}") } else { url.to_string() })
}

/// X of the middle of column `col` of a sheet (numbered as the form numbers its paths, 1–8 or 0–9).
pub fn column_x(doc: &crate::doc::Doc, col: i64) -> f64 {
    doc.header().path_mid(col)
}

/// A clickable place of a sheet in the PDF: area (x0, y0, x1, y1, y up),
/// page number of the target and the point there.
#[derive(Clone, Debug, PartialEq)]
pub struct PageLink {
    pub rect: [f64; 4],
    pub page: i64,
    pub at: [f64; 2],
}

impl Session {
    /// Is object `idx` of page `num` a link the user would click (contact
    /// mirror slot, place text "/12.3", interruption point)?
    pub fn is_link_object(&self, num: i64, id: kxmodel::ElementId) -> bool {
        let Some(o) = self.doc(num).and_then(|d| d.obj(id)) else { return false };
        match o.raw_kind().as_str() {
            "sQue" | "sLge" => true,
            "Symb" => o.raw_get("kind").map(|k| is_reference_kind(&k)).unwrap_or(false),
            _ => false,
        }
    }

    /// Page and column of a place text like "/12.3" (only existing pages).
    pub fn place_of_text(&self, text: &str) -> Option<(i64, i64)> {
        let t = text.trim().strip_prefix('/')?;
        let (p, c) = t.split_once('.').unwrap_or((t, "1"));
        let page: i64 = p.trim().parse().ok()?;
        let col: i64 = c.trim().chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(1);
        self.page_list().iter().any(|(n, _)| *n == page).then_some((page, col))
    }

    /// The place text of object `idx` (the object itself or the `sLge` of its group).
    pub fn place_text_of(&self, num: i64, id: kxmodel::ElementId) -> Option<String> {
        let doc = self.doc(num)?;
        let idx = doc.slot_of(id.as_u32())?;
        let o = doc.objects.get(idx)?;
        if matches!(o.raw_kind().as_str(), "sLge" | "sQue") {
            return o.text().filter(|t| t.trim().starts_with('/'));
        }
        let (s, e) = doc.groups().into_iter().find(|(s, e)| *s <= idx && idx <= *e)?;
        doc.objects[s..=e].iter().filter(|x| x.raw_kind() == "sLge").find_map(|x| x.text().filter(|t| t.trim().starts_with('/')))
    }

    /// Web address of object `idx` (a text with a link like "https://…").
    pub fn url_of(&self, num: i64, id: kxmodel::ElementId) -> Option<String> {
        self.doc(num)?.obj(id)?.text().and_then(|t| url_in(&t))
    }

    /// Texts with a web address on a page: area and address (for the PDF).
    pub fn url_links(&mut self, num: i64) -> Vec<([f64; 4], String)> {
        if self.ensure_loaded(num).is_err() {
            return Vec::new();
        }
        let Some(d) = self.doc(num) else { return Vec::new() };
        d.objects
            .iter()
            .filter_map(|o| {
                let url = url_in(&o.text()?)?;
                let bb = o.bbox()?;
                Some(([bb[0] - 1.0, bb[1] - 1.0, bb[2] + 1.0, bb[3] + 1.0], url))
            })
            .collect()
    }

    /// The clickable references of a page for the PDF: contact mirror slots
    /// and place texts lead to their counterpart; a place text without
    /// counterpart to the page and column it shows.
    pub fn page_links(&mut self, num: i64) -> Vec<PageLink> {
        if self.ensure_loaded(num).is_err() || self.project().is_none() {
            return Vec::new();
        }
        let idxs: Vec<usize> = match self.doc(num) {
            Some(d) => (0..d.objects.len()).filter(|i| matches!(d.objects[*i].raw_kind().as_str(), "sQue" | "sLge")).collect(),
            None => return Vec::new(),
        };
        let mut out = Vec::new();
        for i in idxs {
            let Some(d) = self.doc(num) else { break };
            let o = &d.objects[i];
            let text = o.text().unwrap_or_default();
            if text.trim().is_empty() {
                continue;
            }
            let Some(bb) = o.bbox() else { continue };
            let target = self.link_targets_slots(num, i).into_iter().find_map(|t| Some((t.page, t.pt?)));
            let target = match target {
                Some(t) => Some(t),
                None => match self.place_of_text(&text) {
                    Some((page, col)) => {
                        let _ = self.ensure_loaded(page);
                        self.doc(page).map(|d| {
                            let h = d.header();
                            (page, [column_x(d, col), h.paper[3] / 2.0])
                        })
                    }
                    None => None,
                },
            };
            if let Some((page, at)) = target {
                out.push(PageLink { rect: [bb[0] - 1.0, bb[1] - 1.0, bb[2] + 1.0, bb[3] + 1.0], page, at });
            }
        }
        out
    }

    /// Objekte (ganze Gruppe) der Darstellung `p` auf Blatt `num`; `None`, wenn sie dort nicht steht.
    pub fn device_objects(&self, num: i64, p: kxmodel::PlacementId) -> Option<Vec<kxmodel::ElementId>> {
        Some(self.model(num)?.placement(p)?.members.clone())
    }

    /// Objekt des Symbols der Darstellung `p` auf Blatt `num`.
    pub fn device_symbol(&self, num: i64, p: kxmodel::PlacementId) -> Option<kxmodel::ElementId> {
        self.model(num)?.placement(p).map(|d| d.symbol)
    }

    /// Anschlüsse (`sAns`) der Darstellung `p` auf Blatt `num`, in der Reihenfolge des Symbols.
    pub fn device_pins(&self, num: i64, p: kxmodel::PlacementId) -> Vec<kxmodel::ElementId> {
        self.model(num).and_then(|m| m.placement(p).map(|d| d.pins.iter().map(|p| p.id).collect())).unwrap_or_default()
    }

    /// Darstellung, zu deren Gruppe Objekt `id` gehört (auch ein Objekt, das selbst die Kennung trägt).
    pub fn placement_of_object(&self, num: i64, id: kxmodel::ElementId) -> Option<kxmodel::PlacementId> {
        self.sym_of_object_slots(num, self.doc(num)?.slot_of(id.as_u32())?).map(crate::devices::placement_id)
    }

    /// `Sym` der Gruppe am Platz `idx` der Objektliste.
    pub(crate) fn sym_of_object_slots(&self, num: i64, idx: usize) -> Option<i64> {
        let doc = self.doc(num)?;
        if let Some(s) = doc.objects.get(idx)?.raw_int("sym").filter(|s| *s > 0) {
            return Some(s);
        }
        let (s, e) = doc.groups().into_iter().find(|(s, e)| *s <= idx && idx <= *e)?;
        doc.objects[s..=e].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")).filter(|s| *s > 0)
    }

    pub(crate) fn target_of(&self, sym: i64) -> Option<LinkTarget> {
        let p = self.project()?;
        let r = p.sym(sym)?;
        let page = p.page_by_index(r.get_str("pge")?.trim().parse().ok()?)?.num;
        let pt = r.get_str("pt").map(|t| crate::num::parse_nums(t.as_bytes())).filter(|v| v.len() >= 2).map(|v| {
            // Sym positions are stored with y from the top of the sheet
            let h = self.doc(page).map(crate::project::Project::paper_height);
            match h {
                Some(h) => [v[0], h - v[1]],
                None => [v[0], v[1]],
            }
        });
        Some(LinkTarget { label: self.sym_label(r, page), page, placement: crate::devices::placement_id(sym), pt })
    }

    /// Bezeichnung einer Darstellung für Meldungen und Listen: "Kontakt -K1 (13) /12.3"; leer, wenn es sie nicht gibt.
    pub fn placement_label(&self, p: kxmodel::PlacementId, page: i64) -> String {
        self.project().and_then(|pr| pr.sym(p.as_i64())).map(|r| self.sym_label(r, page)).unwrap_or_default()
    }

    /// Symbolart der Darstellung, wie EWF sie führt (`mKon_K`), nur zum Anzeigen; leer, wenn es sie nicht gibt.
    pub fn kind_label(&self, p: kxmodel::PlacementId) -> String {
        self.project().and_then(|pr| pr.sym(p.as_i64())).and_then(|r| r.get_str("kind")).map(|k| k.trim().to_string()).unwrap_or_default()
    }

    /// "Kontakt -K1 /12.3"
    pub(crate) fn sym_label(&self, r: &Record, page: i64) -> String {
        let kind = r.get_str("kind").unwrap_or_default();
        let mut role = role_of(&kind).to_string();
        if role == "Verweis" || role == "Symbol" {
            if let Some(n) = r.get_str("name").filter(|n| !n.trim().is_empty()) {
                role = n.trim().to_string();
            }
        }
        let tag = r.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| self.project()?.ken(k).cloned()).map(|k| self.display_tag(&k, page).replace('\n', "")).unwrap_or_default();
        let mut s = role;
        if !tag.is_empty() {
            s.push(' ');
            s.push_str(&tag);
        }
        if let Some(a) = r.get_str("ans").filter(|a| !a.trim().is_empty()) {
            s.push_str(&format!(" ({})", a.trim()));
        }
        if let Some(l) = r.get_str("lage").filter(|l| !l.trim().is_empty()) {
            s.push_str(&format!(" /{}", l.trim()));
        }
        s
    }

    /// Where object `idx` of page `num` links to. A click on a contact
    /// mirror slot (`sQue`) gives only the contact of that slot.
    pub fn link_targets(&self, num: i64, id: kxmodel::ElementId) -> Vec<LinkTarget> {
        match self.doc(num).and_then(|d| d.slot_of(id.as_u32())) {
            Some(idx) => self.link_targets_slots(num, idx),
            None => vec![],
        }
    }

    /// Wie `link_targets`, mit dem Platz in der Objektliste.
    pub fn link_targets_slots(&self, num: i64, idx: usize) -> Vec<LinkTarget> {
        let (Some(p), Some(doc)) = (self.project(), self.doc(num)) else { return vec![] };
        let Some(sym) = self.sym_of_object_slots(num, idx) else { return vec![] };
        let Some(r) = p.sym(sym) else { return vec![] };
        let slots = que_slots(r);
        let obj = &doc.objects[idx];
        if obj.raw_kind() == "sQue" && !slots.is_empty() {
            let kind = obj.raw_get("kind").unwrap_or_default();
            let kind = kind.trim();
            let hit = slots.iter().find(|(k, _)| k == kind).map(|(_, c)| *c).or_else(|| {
                // positional: n-th sQue of the group = n-th slot
                let (s, _) = doc.groups().into_iter().find(|(s, e)| *s <= idx && idx <= *e)?;
                let n = (s..idx).filter(|i| doc.objects[*i].raw_kind() == "sQue").count();
                slots.get(n).map(|(_, c)| *c)
            });
            return hit.flatten().and_then(|c| self.target_of(c)).into_iter().collect();
        }
        let mut out: Vec<LinkTarget> = Vec::new();
        let mut push = |t: Option<LinkTarget>| {
            if let Some(t) = t {
                if t.placement.as_i64() != sym && !out.iter().any(|o| o.placement == t.placement) {
                    out.push(t);
                }
            }
        };
        push(master_of(r).and_then(|m| self.target_of(m)));
        for (_, c) in &slots {
            push(c.and_then(|c| self.target_of(c)));
        }
        for s in p.symbols() {
            if master_of(s) == Some(sym) {
                push(self.target_of(rec_index(s)));
            }
        }
        out
    }

    /// Blatt und Objekte (die ganze Gruppe) der Darstellung `p`. Lädt das Blatt.
    pub fn locate(&mut self, p: kxmodel::PlacementId) -> Option<(i64, Vec<kxmodel::ElementId>)> {
        let (page, v) = self.locate_sym_slots(p.as_i64())?;
        Some((page, self.doc(page)?.ids_at(&v)))
    }

    /// Wie `locate`, mit dem Symboldatensatz und Plätzen.
    pub(crate) fn locate_sym_slots(&mut self, sym: i64) -> Option<(i64, Vec<usize>)> {
        let t = self.target_of(sym)?;
        self.ensure_loaded(t.page).ok()?;
        let doc = self.doc(t.page)?;
        let i = doc.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(sym))?;
        Some((t.page, self.expand_groups_slots(t.page, &[i])))
    }
}
