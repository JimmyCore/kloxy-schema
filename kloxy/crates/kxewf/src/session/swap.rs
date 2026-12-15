//! Replacing a device by another library symbol ("Symbol tauschen") and
//! pasting a group with fresh tags.
//!
//! Swap: the device keeps its place, tag, article type, connection texts
//! and the assigned contacts; wires stay connected where the new
//! connections lie on them (EWF's own break/close rules do the rest).
//! Only symbols of the same group (`MGer`, `MKon`, `mKle` …) may replace
//! each other, so the structure of main.ewm stays valid.

use super::xref::{master_of, que_slots};
use super::Session;
use crate::library::SymbolFile;
use crate::project::{rec_index, SYM_ORDER};
use kxmodel::placing::split_tag;
use std::collections::{BTreeMap, BTreeSet};

const TEXT_KINDS: &[&str] = &["sAns", "sBez", "sTx1", "sTx2", "sTx3", "sTx4", "sOrt"];

/// Same group: `MGer_M` and `MGer_B` are compatible, `MGer_M` and `MKon_K` are not. Principle symbols (no kind in
/// the library, `LGer` once linked to a device) replace each other.
pub fn compatible(old_kind: &str, new_kind: &str) -> bool {
    let (a, b) = (old_kind.trim(), new_kind.trim());
    let principle = |k: &str| k.is_empty() || k == super::sublink::SUB_KIND;
    if principle(a) && principle(b) {
        return true;
    }
    let (ka, kb) = (crate::model::KindCode::parse(a), crate::model::KindCode::parse(b));
    kxmodel::placing::same_group((ka.role, &ka.family()), (kb.role, &kb.family()))
}

/// The symbol kind a device of this role and family has (`MGer_M`): the inverse of reading it.
pub fn kind_of(role: kxmodel::Role, family: &kxmodel::Family) -> String {
    let letter = match role {
        kxmodel::Role::Main => "M",
        kxmodel::Role::Part => "m",
        kxmodel::Role::Linked => "L",
        kxmodel::Role::LinkedPart => "l",
        kxmodel::Role::Other => "",
    };
    format!("{letter}{}", family.as_str())
}

impl Session {
    /// Replaces the device containing object `id` of page `num` by `new`.
    /// Returns the ids of the objects of the new device.
    pub fn swap_symbol(&mut self, num: i64, id: kxmodel::ElementId, new: &SymbolFile) -> Result<Vec<kxmodel::ElementId>, String> {
        if self.project().is_none() {
            return Err("Symbol tauschen gibt es nur in einem Schema, nicht im Einzelblatt.".into());
        }
        self.ensure_loaded(num).map_err(|e| e.to_string())?;
        let doc = self.doc(num).ok_or("Blatt nicht geladen")?;
        let idx = doc.slots_of(&[id]).first().copied().ok_or("Das Objekt gibt es nicht mehr.")?;
        let (gs, ge) = doc.group_of(idx).ok_or("Das ist kein Gerät.")?;
        let symb = doc.objects[gs..=ge].iter().find(|o| o.raw_kind() == "Symb").ok_or("Gerät ohne Symbol.")?;
        let old_id = symb.raw_int("sym").filter(|s| *s > 0).ok_or("Gerät ohne Eintrag im Projekt.")?;
        let old_kind = symb.raw_get("kind").unwrap_or_default();
        let at = symb.raw_nums("pt").filter(|p| p.len() >= 2).map(|p| [p[0], p[1]]).ok_or("Gerät ohne Position.")?;
        let typ_old = symb.raw_get("typ").unwrap_or_default();
        if !compatible(&old_kind, &new.kind()) {
            return Err(format!("{} kann nicht durch {} ersetzt werden (andere Gruppe). Gewählt: {}.", old_kind.trim(), new.kind().trim(), new.name()));
        }
        // texts of the old device
        let mut texts: Vec<(String, String)> = Vec::new();
        for o in &doc.objects[gs..=ge] {
            let k = o.raw_kind();
            if TEXT_KINDS.contains(&k.as_str()) {
                texts.push((k, o.text().unwrap_or_default()));
            }
        }
        let p = self.project().ok_or("kein Projekt")?;
        let rec = p.sym(old_id).ok_or("Gerät nicht im Projekt gefunden.")?.clone();
        let dependents: Vec<i64> = p.symbols().filter(|s| master_of(s) == Some(old_id) && s.get_str("kind").map(|k| k.trim().starts_with('m')).unwrap_or(false)).map(rec_index).collect();
        if !dependents.is_empty() {
            return Err(format!("Das Gerät hat {} Teilsymbol(e) (z.B. Hilfskontaktblöcke). Erst diese löschen oder neu zuordnen, dann tauschen.", dependents.len()));
        }
        // a principle symbol linked to a device: link the new one again, its fields where the old ones stood
        let sub_master = (old_kind.trim() == super::sublink::SUB_KIND).then(|| master_of(&rec)).flatten().filter(|m| *m > 0);
        let sub_fields: Vec<(&'static str, [f64; 2], f64)> = match sub_master {
            Some(_) => doc.objects[gs..=ge]
                .iter()
                .filter_map(|o| {
                    let k = super::sublink::SUB_FIELDS.iter().find(|f| o.raw_kind() == **f)?;
                    let r = o.raw_nums("rect").filter(|r| r.len() >= 4)?;
                    Some((*k, [r[0], r[1]], r[3].max(6.0)))
                })
                .collect(),
            None => Vec::new(),
        };
        let contacts: Vec<i64> = que_slots(&rec).iter().filter_map(|(_, c)| *c).collect();
        // the new device must offer a contact slot for every assigned contact
        if !contacts.is_empty() {
            let new_slots: Vec<String> = super::xref::library_slots(new).iter().map(|(k, _)| super::xref::slot_type(k).to_string()).collect();
            let mut free = new_slots.clone();
            for (slot, c) in que_slots(&rec) {
                if c.is_none() {
                    continue;
                }
                let t = super::xref::slot_type(&slot).to_string();
                match free.iter().position(|x| *x == t) {
                    Some(i) => {
                        free.remove(i);
                    }
                    None => {
                        return Err(format!(
                            "Das neue Symbol ({}) hat zu wenige Kontakte: für {} fehlt ein Kontakt vom Typ {t}. Tausch abgebrochen, damit keine Zuordnung verloren geht.",
                            new.name(),
                            rec.get_str("name").unwrap_or_default()
                        ))
                    }
                }
            }
        }
        let master_kind = old_kind.trim().starts_with('M');
        // the tag stays only for the same kind of device; another kind (lamp instead of motor) gets its own letter
        let tag = if master_kind && old_kind.trim() == new.kind().trim() {
            rec.get_str("ken")
                .and_then(|k| k.trim().parse::<i64>().ok())
                .and_then(|k| p.ken(k))
                .map(|k| self.tag_text(k.get_str("txt").unwrap_or_default().trim()))
                .filter(|t| !t.trim_start_matches('-').is_empty())
        } else {
            None
        };
        let kens_before: Vec<(i64, i64)> = rec.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).into_iter().map(|k| (k, 0)).collect();
        let _ = kens_before;
        // swap
        self.delete_objects_slots(num, &(gs..=ge).collect::<Vec<_>>());
        let r = self.place_symbol_range(num, new, at, tag.as_deref()).ok_or("Das neue Symbol konnte nicht gesetzt werden.")?;
        // texts back (same kinds in the same order)
        let mut by_kind: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (k, t) in texts {
            by_kind.entry(k).or_default().push(t);
        }
        let targets: Vec<(usize, String)> = {
            let doc = self.doc(num).ok_or("Blatt nicht geladen")?;
            let mut seen: BTreeMap<String, usize> = BTreeMap::new();
            let mut v = Vec::new();
            for i in r.clone() {
                let k = doc.objects[i].raw_kind();
                if let Some(list) = by_kind.get(&k) {
                    let n = seen.entry(k.clone()).or_default();
                    if let Some(t) = list.get(*n) {
                        if !t.trim().is_empty() && doc.objects[i].text().as_deref() != Some(t.as_str()) {
                            v.push((i, t.clone()));
                        }
                    }
                    *n += 1;
                }
            }
            v
        };
        for (i, t) in targets {
            self.set_object_text_slots(num, i, &t);
        }
        // article type
        if !typ_old.trim().is_empty() {
            let doc = self.doc(num).ok_or("Blatt nicht geladen")?;
            if let Some(si) = r.clone().find(|i| doc.objects[*i].raw_kind() == "Symb") {
                self.set_device_type_slots(num, si, typ_old.trim());
            }
        }
        if let Some(master) = sub_master {
            let new_sym = self.doc(num).and_then(|d| r.clone().find_map(|i| (d.objects[i].raw_kind() == "Symb").then(|| d.objects[i].raw_int("sym")).flatten()));
            if let Some(sub) = new_sym {
                let (sub, master) = (crate::devices::placement_id(sub), crate::devices::placement_id(master));
                let missing = self.link_sub(sub, master, None)?;
                let add: Vec<_> = sub_fields.into_iter().filter(|f| missing.contains(&f.0)).collect();
                self.add_sub_fields(sub, &add);
            }
        }
        // contacts back to the coil
        for c in contacts {
            self.assign_contact(c);
        }
        let _ = self.renumber_que();
        Ok(self.ids_in(num, r))
    }

    /// Redraws the device containing object `id` of page `num` with `new`, in place: the project entry stays (tag,
    /// strip, terminal number, article), only the drawing, the places of its texts and the library reference change.
    /// Unlike [`Session::swap_symbol`] this also works for the first terminal of a strip. `new` must be of the same kind
    /// and have its pins where the placed device has them, so every wire stays connected; otherwise nothing changes and
    /// the error says why. Returns the ids of the new objects.
    pub fn restyle_symbol(&mut self, num: i64, id: kxmodel::ElementId, new: &SymbolFile) -> Result<Vec<kxmodel::ElementId>, String> {
        if self.project().is_none() {
            return Err("Symbole umstellen gibt es nur in einem Schema, nicht im Einzelblatt.".into());
        }
        self.ensure_loaded(num).map_err(|e| e.to_string())?;
        let doc = self.doc(num).ok_or("Blatt nicht geladen")?;
        let idx = doc.slots_of(&[id]).first().copied().ok_or("Das Objekt gibt es nicht mehr.")?;
        let (gs, ge) = doc.group_of(idx).ok_or("Das ist kein Gerät.")?;
        let symb = doc.objects[gs..=ge].iter().find(|o| o.raw_kind() == "Symb").ok_or("Gerät ohne Symbol.")?;
        let sym_id = symb.raw_int("sym").filter(|s| *s > 0).ok_or("Gerät ohne Eintrag im Projekt.")?;
        let old_kind = symb.raw_get("kind").unwrap_or_default();
        let typ = symb.raw_get("typ").filter(|t| !t.trim().is_empty() && !t.trim_start().starts_with('<'));
        if old_kind.trim() != new.kind().trim() {
            return Err(format!("{} kann nicht als {} gezeichnet werden (andere Art).", old_kind.trim(), new.kind().trim()));
        }
        if doc.objects[gs..=ge].iter().any(|o| o.raw_kind() == "sQue") || !super::xref::library_slots(new).is_empty() {
            return Err("Geräte mit Kontaktspiegel werden nicht an Ort und Stelle umgestellt.".into());
        }
        let m = crate::model::sheet(doc);
        let d = m.device_of(id).ok_or("Das ist kein Gerät.")?;
        let at = d.at;
        let old_pins: Vec<[f64; 2]> = d.pins.iter().map(|p| [p.at[0] - at[0], p.at[1] - at[1]]).collect();
        let new_pins: Vec<[f64; 2]> = new.pins().iter().map(|p| p.1).collect();
        let same = old_pins.len() == new_pins.len() && old_pins.iter().zip(&new_pins).all(|(a, b)| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01);
        if !same {
            return Err(format!("Die Anschlüsse von {} liegen anders als die des gesetzten Geräts.", new.name()));
        }
        // texts of the device, by kind in drawing order
        let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for o in &doc.objects[gs..=ge] {
            let k = o.raw_kind();
            if k == "sKen" || k == "sTyp" || TEXT_KINDS.contains(&k.as_str()) {
                texts.entry(k).or_default().push(o.text().unwrap_or_default());
            }
        }
        let doc = self.doc_mut(num).ok_or("Blatt nicht geladen")?;
        let ext_n = doc.intern_ext(super::xref::ext_with_pins(new));
        let enc = doc.enc;
        let mut group = super::symbols::device_group(new, sym_id, ext_n, at, enc, &|k, n| texts.get(k).and_then(|v| v.get(n)).cloned());
        if let (Some(t), Some(s)) = (typ, group.iter_mut().find(|o| o.raw_kind() == "Symb")) {
            s.rec.set("typ", t.trim());
        }
        let n = group.len();
        doc.objects.splice(gs..=ge, group);
        if let Some(p) = self.project_mut() {
            if let Some(mut r) = p.sym(sym_id).cloned() {
                r.set("sign", &new.id());
                r.set("name", &new.name());
                p.put_sym(r);
            }
            p.mark_modified();
        }
        Ok(self.ids_in(num, gs..gs + n))
    }

    /// After a paste: devices whose tag is already used elsewhere get the
    /// next free number of their letter (a copied circuit becomes -K2 next
    /// to -K1). Contacts without their coil in the pasted part keep the tag
    /// (they belong to the original coil), as do terminals and cables.
    /// Returns the number of new tags.
    pub fn retag_pasted(&mut self, num: i64, ids: &[kxmodel::ElementId]) -> usize {
        let Some(doc) = self.doc(num) else { return 0 };
        let pasted: BTreeSet<i64> = doc.slots_of(ids).into_iter().map(|i| &doc.objects[i]).filter(|o| o.raw_kind() == "Symb").filter_map(|o| o.raw_int("sym")).filter(|s| *s > 0).collect();
        let Some(p) = self.project() else { return 0 };
        // old Ken -> pasted symbols
        let mut by_ken: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        for id in &pasted {
            if let Some(k) = p.sym(*id).and_then(|s| s.get_str("ken")).and_then(|k| k.trim().parse::<i64>().ok()) {
                by_ken.entry(k).or_default().push(*id);
            }
        }
        struct Plan {
            old: i64,
            syms: Vec<i64>,
            kind: String,
            txt: String,
            anl: String,
            ort: String,
        }
        let mut plans: Vec<Plan> = Vec::new();
        for (k, syms) in &by_ken {
            let has_master = syms.iter().any(|s| {
                p.sym(*s)
                    .and_then(|r| r.get_str("kind"))
                    .map(|kd| {
                        let kd = kd.trim().to_string();
                        kd.starts_with('M') && !kd.contains("Kle") && !kd.contains("Kab") && !kd.contains("Abb") && !kd.contains("Com")
                    })
                    .unwrap_or(false)
            });
            if !has_master {
                continue;
            }
            let elsewhere = p.symbols().any(|s| !pasted.contains(&rec_index(s)) && s.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) == Some(*k));
            if !elsewhere {
                continue;
            }
            let Some(kr) = p.ken(*k) else { continue };
            let master_kind = syms.iter().filter_map(|s| p.sym(*s).and_then(|r| r.get_str("kind"))).find(|kd| kd.trim().starts_with('M')).unwrap_or_default();
            plans.push(Plan {
                old: *k,
                syms: syms.clone(),
                kind: master_kind,
                txt: kr.get_str("txt").unwrap_or_default(),
                anl: kr.get_str("anl").unwrap_or_default(),
                ort: kr.get_str("ort").unwrap_or_default(),
            });
        }
        if plans.is_empty() {
            return 0;
        }
        let mut count = 0;
        let mut news: Vec<(Vec<i64>, i64)> = Vec::new();
        let Some(p) = self.project_mut() else { return 0 };
        for pl in &plans {
            let (letters, _) = split_tag(&pl.txt);
            let max = p
                .kens()
                .filter_map(|r| {
                    let (l, n) = split_tag(&r.get_str("txt").unwrap_or_default());
                    (l == letters).then(|| n.unwrap_or(0))
                })
                .max()
                .unwrap_or(0);
            let txt = format!("{letters}{}", max + 1);
            let nk = p.intern_ken(&txt, &pl.kind, pl.anl.trim(), pl.ort.trim());
            for s in &pl.syms {
                if let Some(mut r) = p.sym(*s).cloned() {
                    r.set_ordered("ken", &nk.to_string(), SYM_ORDER);
                    p.put_sym(r);
                    p.ken_used_delta(pl.old, -1);
                    p.ken_used_delta(nk, 1);
                }
            }
            news.push((pl.syms.clone(), nk));
            count += 1;
        }
        // tags shown on the page
        let shown: Vec<(usize, String)> = {
            let Some(doc) = self.doc(num) else { return count };
            let Some(p) = self.project() else { return count };
            let mut v = Vec::new();
            for i in doc.slots_of(ids) {
                let o = &doc.objects[i];
                if o.raw_kind() != "sKen" {
                    continue;
                }
                let Some(s) = o.raw_int("sym") else { continue };
                if let Some((_, nk)) = news.iter().find(|(syms, _)| syms.contains(&s)) {
                    if let Some(kr) = p.ken(*nk) {
                        v.push((i, self.display_tag(kr, num)));
                    }
                }
            }
            v
        };
        if let Some(doc) = self.doc_mut(num) {
            let enc = doc.enc;
            for (i, t) in shown {
                let o = &mut doc.objects[i];
                o.set_text(&t, enc);
                super::fit_rect(o, &t);
            }
        }
        count
    }
}
