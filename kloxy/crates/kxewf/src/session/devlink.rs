//! Linking a symbol to a device or cable, as EWF stores it.
//!
//! A further terminal of a strip (`mKle_X`) points to the strip's first terminal (`sym`) and shares its tag record
//! (`ken`). A contact (`LKon_…`) has the tag record of its coil and takes a place in the coil's contact mirror. Any
//! other part symbol (`LGer`, `LAbb` …) has the device's tag record; a device part (`LGer`) also points to the
//! device's main symbol, if there is one. A further core of a cable (`mKab_W`) points to the cable's main symbol and
//! has its tag record. The tag field of the symbol shows the tag.

use super::Session;
use crate::devices::placement_id;
use crate::project::{rec_index, SYM_ORDER};
use kxmodel::{Class, PlacementId, TagId};

fn num(r: &crate::raw::Record, key: &str) -> Option<i64> {
    r.get_str(key).and_then(|v| v.trim().parse().ok())
}

impl Session {
    /// Makes the symbol `view` a view of the device or cable `to` (see the module). Gives the tag the symbol shows now.
    pub fn link_view(&mut self, view: PlacementId, to: TagId) -> Result<String, String> {
        let is_cable = |kind: &str| crate::model::KindCode::parse(kind).class() == Class::Cable;
        let (sym, ken) = match to {
            TagId::Device(d) => (view.as_i64(), d.as_i64()),
            TagId::Cable(c) => (view.as_i64(), c.as_i64()),
        };
        let p = self.project().ok_or("Das gibt es nur in einem Schema, nicht im Einzelblatt.")?;
        let mut r = p.sym(sym).ok_or("Symbol nicht gefunden.")?.clone();
        p.ken(ken).ok_or("Gerät oder Kabel nicht gefunden.")?;
        let kind = r.get_str("kind").unwrap_or_default().trim().to_string();
        match (is_cable(&kind), to) {
            (true, TagId::Device(_)) => return Err("Ein Kabelsymbol zeigt ein Kabel, kein Gerät.".into()),
            (false, TagId::Cable(_)) => return Err("Nur ein Kabelsymbol zeigt ein Kabel.".into()),
            _ => {}
        }
        if kind.starts_with('M') {
            return Err("Das Symbol ist selbst ein Hauptsymbol: zum Umbenennen das Kennzeichen ändern.".into());
        }
        if !kind.starts_with(['m', 'L', 'l']) {
            return Err("Dieses Symbol gehört zu keinem Gerät (Prinzip- oder Zeichensymbol).".into());
        }
        let family = kind.get(1..).unwrap_or_default().to_string();
        let main_of = |p: &crate::project::Project, same_family: bool| {
            p.symbols()
                .find(|m| num(m, "ken") == Some(ken) && m.get_str("kind").is_some_and(|k| k.trim().starts_with('M') && (!same_family || k.trim().get(1..) == Some(family.as_str()))))
                .map(rec_index)
        };
        let part = kind.starts_with('m');
        let main = main_of(p, part);
        if part && main.is_none() {
            return Err("Das Gerät hat kein Hauptsymbol dieser Art (eine weitere Klemme braucht die erste der Leiste).".into());
        }
        let contact = kind.starts_with('L') && kind.contains("Kon");
        if contact {
            self.unassign_contact(sym);
        }
        let old = num(&r, "ken");
        let p = self.project_mut().ok_or("kein Projekt")?;
        if let Some(m) = main.filter(|_| part) {
            r.set_ordered("sym", &m.to_string(), SYM_ORDER);
        }
        r.set_ordered("ken", &ken.to_string(), SYM_ORDER);
        p.put_sym(r);
        if old != Some(ken) {
            if let Some(o) = old {
                p.ken_used_delta(o, -1);
            }
            p.ken_used_delta(ken, 1);
        }
        if contact {
            self.assign_contact(sym);
        }
        if let (true, Some(m)) = (kind.contains("Ger"), main) {
            self.link_sub(placement_id(sym), placement_id(m), None)?;
        }
        // the tag field of the symbol (a further terminal of a strip keeps an empty one)
        let (page, objs) = self.locate_sym_slots(sym).ok_or("Das Symbol steht auf keinem Blatt.")?;
        let shown = {
            let p = self.project().ok_or("kein Projekt")?;
            self.display_tag(p.ken(ken).ok_or("Gerät oder Kabel nicht gefunden.")?, page)
        };
        let doc = self.doc_mut(page).ok_or("Blatt nicht geladen")?;
        let enc = doc.enc;
        for i in objs {
            let o = &mut doc.objects[i];
            if o.raw_kind() == "sKen" && o.raw_int("sym") == Some(sym) && !(part && o.text().is_none_or(|t| t.trim().is_empty())) {
                o.set_text(&shown, enc);
                super::fit_rect(o, &shown);
            }
        }
        Ok(shown)
    }
}
