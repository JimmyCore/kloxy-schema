//! EWF eigene SPS-Darstellung lesen (gemessen an einem echten Anwenderschema, docs/sps-plan.md
//! „Umbau 2026-12-01“):
//!
//! * Karte = Hauptsymbol `MMod_D` mit Kennzeichen und Typ;
//! * je Kanal eine Zeile `lMod_NNN` (NNN = Kanal), `mod` = Karte, `sym` = Box;
//! * Box im Feldschema `LAbb_inp`, `sym` = Zeile; beide tragen dasselbe Kennzeichen (das der Karte) und dieselben
//!   Texte: `txt` Adresse (`AS2.Slot11.DI00`), `tx1` Datenpunkt, `tx2` Anlage, `tx3` Beschreibung, `ans` Klemmen;
//! * CPU, Träger und Steckkarten sind gewöhnliche Hauptsymbole mit Typ (`MMod_K`, `MGer_*`).
//!
//! Nur lesen; was daraus für die SPS-Daten folgt, entscheidet der Aufrufer.

use super::Session;
use crate::project::{rec_index, Project};
use crate::raw::Record;
use std::collections::HashMap;

/// Box im Feldschema.
#[derive(Clone, Debug, PartialEq)]
pub struct NatBox {
    pub sym: kxmodel::PlacementId,
    pub page: i64,
    /// „210.2“
    pub lage: String,
    /// Bibliotheksname („SPS unten“)
    pub name: String,
    /// Felder, deren Text auf dem Blatt nicht dem `Sym`-Satz entspricht (alter Stand): „Adresse“, „Datenpunkt“ …
    pub stale: Vec<&'static str>,
}

/// Ein Kanal einer Karte (eine Zeile auf dem Kartenblatt).
#[derive(Clone, Debug, PartialEq)]
pub struct NatChannel {
    pub row: kxmodel::PlacementId,
    /// Kanal (aus `lMod_NNN`)
    pub index: u16,
    pub address: String,
    pub dp: String,
    pub plant: String,
    pub text: String,
    pub terminals: Vec<String>,
    pub lage: String,
    /// Zeile für potentialfreie Kontakte („SPS DP (Pot.frei) NO“)
    pub potential_free: bool,
    pub boxed: Option<NatBox>,
    /// Felder der Kanalzeile mit altem Text auf dem Kartenblatt
    pub stale: Vec<&'static str>,
}

/// Eine Karte mit ihren Kanalzeilen (nach Kanal sortiert).
#[derive(Clone, Debug, PartialEq)]
pub struct NatCard {
    pub sym: kxmodel::PlacementId,
    pub tag: String,
    pub typ: String,
    pub name: String,
    pub page: i64,
    pub lage: String,
    pub channels: Vec<NatChannel>,
}

/// Ein Hauptsymbol mit Typ (CPU, Träger, Steckkarte …), für die Zuordnung zu Stationen.
#[derive(Clone, Debug, PartialEq)]
pub struct NatDevice {
    pub sym: kxmodel::PlacementId,
    pub kind: String,
    pub tag: String,
    pub typ: String,
    pub page: i64,
    pub lage: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NativePlc {
    pub cards: Vec<NatCard>,
    pub devices: Vec<NatDevice>,
    /// Boxen ohne Kanalzeile
    pub loose: Vec<NatBox>,
}

impl NativePlc {
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty() && self.loose.is_empty()
    }
}

/// „AS2.Slot11.DI00“ → (Station 2, Steckplatz 11, „DI“, Kanal 0). Gross-/Kleinschreibung egal.
pub fn parse_address(s: &str) -> Option<(u32, u16, String, u16)> {
    let up = s.trim().to_ascii_uppercase();
    let mut it = up.split('.');
    let st: u32 = it.next()?.strip_prefix("AS")?.parse().ok()?;
    let slot: u16 = it.next()?.strip_prefix("SLOT")?.parse().ok()?;
    let ch = it.next()?;
    let split = ch.find(|c: char| c.is_ascii_digit())?;
    let (kind, num) = ch.split_at(split);
    (!kind.is_empty()).then_some(())?;
    Some((st, slot, kind.to_string(), num.parse().ok()?))
}

/// `Sym`-Schlüssel der vier Kanaltexte in der Reihenfolge Adresse, Datenpunkt, Anlage, Beschreibung.
pub const TEXT_KEYS: [&str; 4] = ["txt", "tx1", "tx2", "tx3"];

/// Feld auf dem Blatt → `Sym`-Schlüssel des Kanaltexts.
pub fn text_key(field_kind: &str) -> Option<&'static str> {
    match field_kind {
        "sBez" => Some("txt"),
        "sTx1" => Some("tx1"),
        "sTx2" => Some("tx2"),
        "sTx3" => Some("tx3"),
        _ => None,
    }
}

/// Namen der Kanaltexte in der Reihenfolge von [`TEXT_KEYS`].
pub const TEXT_NAMES: [&str; 4] = ["Adresse", "Datenpunkt", "Anlage", "Beschreibung"];

/// Reihenfolge der Schlüssel im `Sym`-Satz von Kanalzeile und Box (wie EWF sie schreibt).
pub const SYM_ORDER: &[&str] = &["sign", "kind", "lage", "pt", "pge", "sym", "ken", "typ", "txt", "tx1", "tx2", "tx3", "name", "ans", "mod"];

/// Klemmen (`ans`) eines `Sym`-Satzes ersetzen, an ihrem Platz nach `name`.
pub fn set_ans(r: &mut Record, ans: &[String]) {
    let at = r.lines.iter().position(|l| l.key() == b"ans").or_else(|| r.lines.iter().position(|l| l.key() == b"name").map(|i| i + 1)).unwrap_or(r.lines.len());
    r.remove("ans");
    let at = at.min(r.lines.len());
    for (k, a) in ans.iter().enumerate() {
        r.lines.insert(at + k, crate::raw::Line::new(format!("ans {a}")));
    }
}

fn field(r: &Record, key: &str) -> String {
    r.get_str(key).map(|v| v.trim().to_string()).unwrap_or_default()
}

/// Kennzeichen eines Symbols mit Vorzeichen („-841D3“).
fn tag_of(p: &Project, r: &Record) -> String {
    let txt = r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()).and_then(|k| p.ken(k)).map(|k| field(k, "txt")).unwrap_or_default();
    if txt.is_empty() || txt.starts_with(['-', '=', '+']) {
        txt
    } else {
        format!("-{txt}")
    }
}

impl Session {
    /// SPS-Karten, Kanalzeilen, Boxen und SPS-Geräte des Projekts in EWF eigener Darstellung.
    pub fn native_plc(&self) -> NativePlc {
        let Some(p) = self.project() else { return NativePlc::default() };
        let page_of = |r: &Record| r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()).and_then(|i| p.page_by_index(i)).map(|x| x.num).unwrap_or(0);
        let num = |r: &Record, k: &str| r.get_str(k).and_then(|v| v.trim().parse::<i64>().ok());
        let kind_of = |r: &Record| field(r, "kind");
        let mut cards: Vec<NatCard> = Vec::new();
        let mut card_at: HashMap<i64, usize> = HashMap::new();
        let mut devices = Vec::new();
        let mut boxes: HashMap<i64, NatBox> = HashMap::new();
        let mut rows: Vec<(i64, NatChannel)> = Vec::new();
        for r in p.symbols() {
            let kind = kind_of(r);
            let id = rec_index(r);
            if kind == "MMod_D" {
                card_at.insert(id, cards.len());
                cards.push(NatCard {
                    sym: crate::devices::placement_id(id),
                    tag: tag_of(p, r),
                    typ: field(r, "typ"),
                    name: field(r, "name"),
                    page: page_of(r),
                    lage: field(r, "lage"),
                    channels: Vec::new(),
                });
            } else if let Some(n) = kind.strip_prefix("lMod_") {
                let name = field(r, "name");
                let ch = NatChannel {
                    row: crate::devices::placement_id(id),
                    index: n.trim().parse().unwrap_or(0),
                    address: field(r, "txt"),
                    dp: field(r, "tx1"),
                    plant: field(r, "tx2"),
                    text: field(r, "tx3"),
                    terminals: r.get_all("ans").map(|l| l.value_str().trim().to_string()).collect(),
                    lage: field(r, "lage"),
                    potential_free: name.to_ascii_lowercase().contains("pot"),
                    boxed: num(r, "sym").map(|b| NatBox { sym: crate::devices::placement_id(b), page: 0, lage: String::new(), name: String::new(), stale: Vec::new() }),
                    stale: Vec::new(),
                };
                rows.push((num(r, "mod").unwrap_or(0), ch));
            } else if kind.starts_with("LAbb_") {
                boxes.insert(id, NatBox { sym: crate::devices::placement_id(id), page: page_of(r), lage: field(r, "lage"), name: field(r, "name"), stale: Vec::new() });
            } else if kind.starts_with('M') {
                // Typ im `Sym`-Satz, sonst am Symbol auf dem Blatt (aus der Bibliothek gesetzt)
                let typ = Some(field(r, "typ")).filter(|t| !t.is_empty()).or_else(|| {
                    let d = self.doc(page_of(r))?;
                    d.objects
                        .iter()
                        .find(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(id))
                        .and_then(|o| o.rec.get_str("typ"))
                        .map(|t| t.trim().to_string())
                        .filter(|t| !t.is_empty() && !t.starts_with('<'))
                });
                if let Some(typ) = typ {
                    devices.push(NatDevice { sym: crate::devices::placement_id(id), kind, tag: tag_of(p, r), typ, page: page_of(r), lage: field(r, "lage") });
                }
            }
        }
        // Die Texte stehen im `Sym`-Satz; Kanalzeile und Box teilen sie (im echten Schema in allen 700 Feldern gleich).
        // Das Blatt zeigt sie, aber nicht immer den neuesten Stand (dort 111 alte Feldtexte): das wird gemeldet.
        let (stale, only_page) = self.stale_plc_fields(rows.iter().map(|(_, c)| c.row.as_i64()).chain(boxes.keys().copied()));
        for (_, ch) in &mut rows {
            ch.stale = stale.get(&ch.row.as_i64()).cloned().unwrap_or_default();
            // ohne Eintrag im `Sym`-Satz gilt das Blatt
            for (k, slot) in [&mut ch.address, &mut ch.dp, &mut ch.plant, &mut ch.text].into_iter().enumerate() {
                if let Some(v) = only_page.get(&(ch.row.as_i64(), TEXT_KEYS[k])) {
                    *slot = v.clone();
                }
            }
        }
        for b in boxes.values_mut() {
            b.stale = stale.get(&b.sym.as_i64()).cloned().unwrap_or_default();
        }
        let mut used = std::collections::HashSet::new();
        for (card, mut ch) in rows {
            ch.boxed = ch.boxed.and_then(|b| boxes.get(&b.sym.as_i64()).cloned());
            if let Some(b) = &ch.boxed {
                used.insert(b.sym);
            }
            if let Some(&i) = card_at.get(&card) {
                cards[i].channels.push(ch);
            }
        }
        for c in &mut cards {
            c.channels.sort_by_key(|x| x.index);
        }
        cards.sort_by(|a, b| (a.page, &a.lage).cmp(&(b.page, &b.lage)));
        devices.sort_by(|a, b| (a.page, &a.lage).cmp(&(b.page, &b.lage)));
        let mut loose: Vec<NatBox> = boxes.into_values().filter(|b| !used.contains(&b.sym)).collect();
        loose.sort_by(|a, b| (a.page, &a.lage).cmp(&(b.page, &b.lage)));
        NativePlc { cards, devices, loose }
    }
}

impl Session {
    /// Blatt und Objekte (Symbol und Felder) mit `sym` = `sym`. Anders als `locate_sym` auch in gesperrten Gruppen
    /// (`SBeg_lck`, so stehen die Kanalzeilen im echten Schema).
    pub(crate) fn sym_objects(&mut self, sym: i64) -> Option<(i64, Vec<usize>)> {
        let (pg, _) = self.locate_sym_slots(sym)?;
        let doc = self.doc(pg)?;
        Some((pg, doc.objects.iter().enumerate().filter(|(_, o)| o.raw_int("sym") == Some(sym)).map(|(i, _)| i).collect()))
    }

    /// Je Symbol die Kanaltexte, die auf dem Blatt anders stehen als im `Sym`-Satz; dazu die Blatttexte der Felder, die
    /// der `Sym`-Satz gar nicht führt (dort gilt das Blatt).
    #[allow(clippy::type_complexity)]
    fn stale_plc_fields(&self, syms: impl Iterator<Item = i64>) -> (HashMap<i64, Vec<&'static str>>, HashMap<(i64, &'static str), String>) {
        let wanted: std::collections::HashSet<i64> = syms.collect();
        let (mut stale, mut only_page): (HashMap<i64, Vec<&'static str>>, HashMap<(i64, &'static str), String>) = Default::default();
        let Some(p) = self.project() else { return (stale, only_page) };
        for pg in p.pages.iter().map(|x| x.num) {
            let Some(doc) = self.doc(pg) else { continue };
            for o in &doc.objects {
                let Some(key) = text_key(&o.raw_kind()) else { continue };
                let Some(s) = o.raw_int("sym").filter(|s| wanted.contains(s)) else { continue };
                let shown = o.text().unwrap_or_default().trim().to_string();
                match p.sym(s).and_then(|r| r.get_str(key)) {
                    None => {
                        only_page.insert((s, key), shown);
                    }
                    Some(want) if want.trim() != shown => stale.entry(s).or_default().push(TEXT_NAMES[TEXT_KEYS.iter().position(|k| *k == key).unwrap_or(0)]),
                    Some(_) => {}
                }
            }
        }
        (stale, only_page)
    }

    /// Blattfelder des Symbols `sym` (Kanalzeile oder Box) auf den Text des `Sym`-Satzes bringen. Gibt die Zahl geänderter
    /// Felder zurück.
    pub fn plc_show_sym_texts(&mut self, sym: kxmodel::PlacementId) -> usize {
        let sym = sym.as_i64();
        let Some(r) = self.project().and_then(|p| p.sym(sym)).cloned() else { return 0 };
        let Some((pg, objs)) = self.sym_objects(sym) else { return 0 };
        let todo: Vec<(usize, String)> = match self.doc(pg) {
            Some(d) => objs
                .into_iter()
                .filter(|i| d.objects[*i].raw_int("sym") == Some(sym))
                .filter_map(|i| {
                    // ein Feld, das der `Sym`-Satz nicht führt, bleibt, wie es ist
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
            super::fit_rect(&mut doc.objects[*i], t);
        }
        todo.len()
    }

    /// Ein Kanaltext (Feld `sBez`, `sTx1`–`sTx3`) einer Kanalzeile `lMod_*` oder Box `LAbb_*` wurde auf dem Blatt gesetzt:
    /// im eigenen `Sym`-Satz festhalten und die Gegenseite (Blatt und `Sym`-Satz) gleich setzen, wie EWF beide
    /// führt. Andere Symbole bleiben unberührt. Teil derselben Änderung (gleicher Rückgängig-Schritt).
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
        // nur Felder, die abweichen: unverändert bleibt die Seite unberührt (kein Speichern nötig)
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
            super::fit_rect(o, text);
        }
        todo.len()
    }

    /// Kanalzeile `row` (`lMod_*`) und Box `bx` (`LAbb_*`) verknüpfen, wie EWF sie führt: beide `Sym`-Sätze zeigen
    /// aufeinander (`sym`), die Box bekommt Kennzeichen (das der Karte), Adresse, Texte und Klemmen der Zeile, auf den
    /// Blättern zeigt `Symb ref` den Partner und `sLge` seine Lage. Frühere Partner beider Seiten werden gelöst.
    /// Teil der laufenden Änderung (ein Rückgängig-Schritt beim Aufrufer).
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
        // Texte: die der Zeile; ein leerer Datenpunkt/Text der Zeile nimmt den der Box (z.B. „Betrieb“ aus einer Vorlage)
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

    /// Kanaltext (`txt`, `tx1`–`tx3`) einer Kanalzeile oder Box setzen: eigenes Blatt, beide `Sym`-Sätze und das Blatt
    /// der Gegenseite. Teil der laufenden Änderung.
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
                            super::fit_rect(o, text.trim());
                        }
                    }
                }
            }
        }
        self.plc_text_changed(sym, fk, text);
    }

    /// Eine eben gesetzte Karte (`MMod_D`) bekommt ihren Typ in `Sym`-Satz und Blatt-Symbol.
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

    /// Eine eben gesetzte Kanalzeile gehört zur Karte `card`: Kanal `index` (`lMod_NNN` in `Sym`-Satz und Blatt), `mod` =
    /// Karte, Adresse und Klemmen.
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

    /// Verknüpfung einer Kanalzeile oder Box lösen (beide Seiten). Die Box verliert Kennzeichen, Adresse, Texte und
    /// Klemmen (sie gehören dem Kanal), die Kanalzeile behält ihre. Gibt die Zahl gelöster Partner zurück.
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

    /// Blatt eines SPS-Symbols nachführen: `Symb ref`, Verweis `sLge` (leer ohne Partner), wahlweise Kennzeichen, Kanaltexte
    /// und Klemmen (`sAns` in ihrer Reihenfolge).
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
                        super::fit_rect(o, &t);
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

#[cfg(test)]
mod tests {
    use super::parse_address;

    #[test]
    fn addresses() {
        assert_eq!(parse_address("AS2.Slot11.DI00"), Some((2, 11, "DI".into(), 0)));
        assert_eq!(parse_address(" as1.slot05.ai07 "), Some((1, 5, "AI".into(), 7)));
        assert_eq!(parse_address("L01.VE21.SM01"), None);
        assert_eq!(parse_address("AS2.Slot11"), None);
    }
}
