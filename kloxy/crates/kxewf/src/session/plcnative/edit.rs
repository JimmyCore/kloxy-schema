//! Changing the PLC representation: linking boxes to rows, texts, card setup.

use super::read::{field, set_ans, tag_of, text_key, SYM_ORDER, TEXT_KEYS};
use crate::raw::Record;
use crate::session::Session;

impl Session {
    /// Page and objects (symbol and fields) with `sym` = `sym`. Unlike `locate_sym` also in locked groups
    /// (`SBeg_lck`, which is where the channel rows are in the real schematic).
    pub(crate) fn sym_objects(&mut self, sym: i64) -> Option<(i64, Vec<usize>)> {
        let (pg, _) = self.locate_sym_slots(sym)?;
        let doc = self.doc(pg)?;
        Some((pg, doc.objects.iter().enumerate().filter(|(_, o)| o.raw_int("sym") == Some(sym)).map(|(i, _)| i).collect()))
    }

    /// Brings the sheet fields of the symbol `sym` (channel row or box) to the text of the `Sym` record. Returns the number
    /// of changed fields.
    pub fn plc_show_sym_texts(&mut self, sym: kxmodel::PlacementId) -> usize {
        let sym = sym.as_i64();
        let Some(r) = self.project().and_then(|p| p.sym(sym)).cloned() else { return 0 };
        let Some((pg, objs)) = self.sym_objects(sym) else { return 0 };
        let todo: Vec<(usize, String)> = match self.doc(pg) {
            Some(d) => objs
                .into_iter()
                .filter(|i| d.objects[*i].raw_int("sym") == Some(sym))
                .filter_map(|i| {
                    // a field the `Sym` record does not hold stays as it is
                    let want = r.get_str(text_key(&d.objects[i].raw_kind())?)?.trim().to_string();
                    (d.objects[i].text().unwrap_or_default().trim() != want).then_some((i, want))
                })
                .collect(),
            None => return 0,
        };
        if todo.is_empty() {
            return 0;
        }
        let Some(doc) = self.doc_mut(pg) else { return 0 };
        let enc = doc.enc;
        for (i, t) in &todo {
            doc.objects[*i].set_text(t, enc);
            crate::session::fit_rect(&mut doc.objects[*i], t);
        }
        todo.len()
    }

    /// A channel text (field `sBez`, `sTx1`-`sTx3`) of a channel row `lMod_*` or box `LAbb_*` was set on the sheet:
    /// keep it in the own `Sym` record and set the other side (sheet and `Sym` record) the same, as EWF holds both.
    /// Other symbols stay untouched. Part of the same change (same undo step).
    pub(crate) fn plc_text_changed(&mut self, sym: i64, field_kind: &str, text: &str) -> usize {
        let Some(key) = text_key(field_kind) else { return 0 };
        let Some(r) = self.project().and_then(|p| p.sym(sym)).cloned() else { return 0 };
        let kind = field(&r, "kind");
        if !(kind.starts_with("lMod_") || kind.starts_with("LAbb_")) {
            return 0;
        }
        let partner = r.get_str("sym").and_then(|v| v.trim().parse::<i64>().ok()).filter(|v| *v > 0 && *v != sym);
        self.put_sym_text(sym, key, text);
        let Some(q) = partner else { return 0 };
        self.put_sym_text(q, key, text);
        let Some((pg, objs)) = self.sym_objects(q) else { return 0 };
        // only fields that differ: an unchanged page stays untouched (no saving needed)
        let todo: Vec<usize> = match self.doc(pg) {
            Some(d) => objs
                .into_iter()
                .filter(|i| d.objects[*i].raw_kind() == field_kind && d.objects[*i].raw_int("sym") == Some(q) && d.objects[*i].text().map(|t| t.trim().to_string()).as_deref() != Some(text.trim()))
                .collect(),
            None => return 0,
        };
        if todo.is_empty() {
            return 0;
        }
        let Some(doc) = self.doc_mut(pg) else { return 0 };
        let enc = doc.enc;
        for &i in &todo {
            let o = &mut doc.objects[i];
            o.set_text(text, enc);
            crate::session::fit_rect(o, text);
        }
        todo.len()
    }

    /// Links channel row `row` (`lMod_*`) and box `bx` (`LAbb_*`) as EWF holds them: both `Sym` records point at
    /// each other (`sym`), the box gets the tag (the card's), address, texts and terminals of the row, on the sheets
    /// `Symb ref` shows the partner and `sLge` its position. Earlier partners of both sides are released.
    /// Part of the running change (one undo step at the caller).
    pub fn plc_link(&mut self, bx: kxmodel::PlacementId, row: kxmodel::PlacementId) -> Result<(), String> {
        let (bx, row) = (bx.as_i64(), row.as_i64());
        let p = self.project().ok_or("Kein Projekt.")?;
        let r = p.sym(row).cloned().ok_or("Kanalzeile nicht gefunden.")?;
        let b = p.sym(bx).cloned().ok_or("Box nicht gefunden.")?;
        if !field(&r, "kind").starts_with("lMod_") {
            return Err("Das Ziel ist keine Kanalzeile.".into());
        }
        if !field(&b, "kind").starts_with("LAbb_") {
            return Err("Das gewählte Symbol ist keine SPS-Box.".into());
        }
        let link = |x: &Record| x.get_str("sym").and_then(|v| v.trim().parse::<i64>().ok()).filter(|v| *v > 0);
        if let Some(old) = link(&r).filter(|o| *o != bx) {
            self.plc_unlink(crate::devices::placement_id(old));
        }
        if let Some(old) = link(&b).filter(|o| *o != row) {
            self.plc_unlink(crate::devices::placement_id(old));
        }
        let ken = r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok());
        // texts: those of the row; an empty data point/text of the row takes the box's (e.g. "Betrieb" from a template)
        let val = |x: &Record, k: &str| x.get_str(k).map(|v| v.trim().to_string()).unwrap_or_default();
        let from_box: Vec<(&str, String)> = TEXT_KEYS.iter().skip(1).filter(|k| val(&r, k).is_empty() && !val(&b, k).is_empty()).map(|k| (*k, val(&b, k))).collect();
        let r = {
            let mut r = r;
            for (k, v) in &from_box {
                r.set_ordered(k, v, SYM_ORDER);
            }
            r
        };
        let ans: Vec<String> = r.get_all("ans").map(|l| l.value_str().trim().to_string()).collect();
        let (row_lage, box_lage) = (field(&r, "lage"), field(&b, "lage"));
        let tag = self.project().map(|p| tag_of(p, &r)).unwrap_or_default();
        {
            let p = self.project_mut().ok_or("Kein Projekt.")?;
            let mut nb = p.sym(bx).cloned().ok_or("Box nicht gefunden.")?;
            let old_ken = nb.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok());
            nb.set_ordered("sym", &row.to_string(), SYM_ORDER);
            match ken {
                Some(k) => nb.set_ordered("ken", &k.to_string(), SYM_ORDER),
                None => nb.remove("ken"),
            }
            for key in TEXT_KEYS {
                match r.get_str(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
                    Some(v) => nb.set_ordered(key, &v, SYM_ORDER),
                    None => nb.remove(key),
                }
            }
            set_ans(&mut nb, &ans);
            p.put_sym(nb);
            if old_ken != ken {
                if let Some(k) = old_ken {
                    p.ken_used_delta(k, -1);
                }
                if let Some(k) = ken {
                    p.ken_used_delta(k, 1);
                }
            }
            let mut nr = r.clone();
            nr.set_ordered("sym", &bx.to_string(), SYM_ORDER);
            p.put_sym(nr);
        }
        let texts: Vec<(&str, String)> = TEXT_KEYS.iter().map(|k| (*k, r.get_str(k).map(|v| v.trim().to_string()).unwrap_or_default())).collect();
        self.show_plc(bx, Some(row), &row_lage, Some(&tag), &texts, Some(&ans));
        self.show_plc(row, Some(bx), &box_lage, None, &from_box, None);
        Ok(())
    }

    /// Sets a channel text (`txt`, `tx1`-`tx3`) of a channel row or box: own sheet, both `Sym` records and the sheet of
    /// the other side. Part of the running change.
    pub fn plc_set_text(&mut self, sym: kxmodel::PlacementId, key: &str, text: &str) {
        let sym = sym.as_i64();
        let Some(fk) = ["sBez", "sTx1", "sTx2", "sTx3"].into_iter().find(|k| text_key(k) == Some(key)) else { return };
        if let Some((pg, objs)) = self.sym_objects(sym) {
            if let Some(doc) = self.doc_mut(pg) {
                let enc = doc.enc;
                for i in objs {
                    let o = &mut doc.objects[i];
                    if o.raw_kind() == fk && o.raw_int("sym") == Some(sym) && o.text().unwrap_or_default().trim() != text.trim() {
                        if text.trim().is_empty() {
                            o.rec.remove("text");
                        } else {
                            o.set_text(text.trim(), enc);
                            crate::session::fit_rect(o, text.trim());
                        }
                    }
                }
            }
        }
        self.plc_text_changed(sym, fk, text);
    }

    /// A card (`MMod_D`) just placed gets its type in the `Sym` record and the sheet symbol.
    pub fn plc_setup_card(&mut self, card: kxmodel::PlacementId, typ: &str) {
        let card = card.as_i64();
        if let Some(p) = self.project_mut() {
            if let Some(mut r) = p.sym(card).cloned() {
                r.set_ordered("typ", typ, SYM_ORDER);
                p.put_sym(r);
            }
        }
        let Some((pg, objs)) = self.sym_objects(card) else { return };
        let Some(doc) = self.doc_mut(pg) else { return };
        for i in objs {
            if doc.objects[i].raw_kind() == "Symb" {
                doc.objects[i].rec.set("typ", typ);
            }
        }
    }

    /// A channel row just placed belongs to the card `card`: channel `index` (`lMod_NNN` in `Sym` record and sheet), `mod` =
    /// card, address and terminals.
    pub fn plc_setup_row(&mut self, row: kxmodel::PlacementId, card: kxmodel::PlacementId, index: u16, address: &str, ans: &[String]) {
        let (row, card) = (row.as_i64(), card.as_i64());
        let kind = format!("lMod_{index:03}");
        if let Some(p) = self.project_mut() {
            if let Some(mut r) = p.sym(row).cloned() {
                r.set("kind", &kind);
                if address.is_empty() {
                    r.remove("txt");
                } else {
                    r.set_ordered("txt", address, SYM_ORDER);
                }
                set_ans(&mut r, ans);
                r.set_ordered("mod", &card.to_string(), SYM_ORDER);
                p.put_sym(r);
            }
        }
        let Some((pg, _)) = self.sym_objects(row) else { return };
        if let Some(doc) = self.doc_mut(pg) {
            for o in doc.objects.iter_mut().filter(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(row)) {
                o.rec.set("kind", &kind);
            }
        }
        self.show_plc(row, None, "", None, &[("txt", address.to_string())], Some(ans));
    }

    /// Releases the link of a channel row or box (both sides). The box loses tag, address, texts and terminals
    /// (they belong to the channel), the channel row keeps its own. Returns the number of released partners.
    pub fn plc_unlink(&mut self, sym: kxmodel::PlacementId) -> usize {
        let sym = sym.as_i64();
        let Some(r) = self.project().and_then(|p| p.sym(sym)).cloned() else { return 0 };
        let partner = r.get_str("sym").and_then(|v| v.trim().parse::<i64>().ok()).filter(|v| *v > 0);
        let mut n = 0usize;
        for s in std::iter::once(sym).chain(partner) {
            let Some(mut x) = self.project().and_then(|p| p.sym(s)).cloned() else { continue };
            let kind = field(&x, "kind");
            if !(kind.starts_with("lMod_") || kind.starts_with("LAbb_")) {
                continue;
            }
            x.remove("sym");
            let is_box = kind.starts_with("LAbb_");
            if is_box {
                if let Some(k) = x.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) {
                    if let Some(p) = self.project_mut() {
                        p.ken_used_delta(k, -1);
                    }
                }
                x.remove("ken");
                for key in TEXT_KEYS {
                    x.remove(key);
                }
                x.remove("ans");
            }
            if let Some(p) = self.project_mut() {
                p.put_sym(x);
            }
            let empty: Vec<(&str, String)> = TEXT_KEYS.iter().map(|k| (*k, String::new())).collect();
            if is_box {
                self.show_plc(s, None, "", Some(""), &empty, Some(&[]));
            } else {
                self.show_plc(s, None, "", None, &[], None);
            }
            n += 1;
        }
        n.saturating_sub(1)
    }

    /// Updates the sheet of a PLC symbol: `Symb ref`, reference `sLge` (empty without partner), optionally tag, channel texts
    /// and terminals (`sAns` in their order).
    fn show_plc(&mut self, sym: i64, partner: Option<i64>, partner_lage: &str, tag: Option<&str>, texts: &[(&str, String)], ans: Option<&[String]>) {
        let Some((pg, objs)) = self.sym_objects(sym) else { return };
        let Some(doc) = self.doc_mut(pg) else { return };
        let enc = doc.enc;
        let mut pin = 0usize;
        for i in objs {
            let o = &mut doc.objects[i];
            let kind = o.raw_kind();
            let want: Option<String> = match kind.as_str() {
                "Symb" => {
                    o.rec.set("ref", &partner.unwrap_or(0).to_string());
                    None
                }
                "sLge" => Some(if partner.is_some() && !partner_lage.is_empty() { format!("/{partner_lage}") } else { String::new() }),
                "sKen" => tag.map(str::to_string),
                "sAns" => ans.map(|a| {
                    pin += 1;
                    a.get(pin - 1).cloned().unwrap_or_default()
                }),
                k => text_key(k).and_then(|key| texts.iter().find(|(t, _)| *t == key)).map(|(_, v)| v.clone()),
            };
            if let Some(t) = want {
                if o.text().unwrap_or_default().trim() != t {
                    if t.is_empty() {
                        o.rec.remove("text");
                    } else {
                        o.set_text(&t, enc);
                        crate::session::fit_rect(o, &t);
                    }
                }
            }
        }
    }

    fn put_sym_text(&mut self, sym: i64, key: &str, text: &str) {
        let Some(p) = self.project_mut() else { return };
        let Some(mut r) = p.sym(sym).cloned() else { return };
        if r.get_str(key).map(|v| v.trim().to_string()).unwrap_or_default() == text.trim() {
            return;
        }
        if text.trim().is_empty() {
            r.remove(key);
        } else {
            r.set(key, text.trim());
        }
        p.put_sym(r);
    }
}
