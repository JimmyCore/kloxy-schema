//! Prinzip-Symbol als Teilsymbol eines Elektro-Geräts, so wie EWF es speichert.
//!
//! Im Referenzprojekt ist ein Fühler im Prinzipschema ein Symbol der Art `LGer`, dessen `Sym` auf das Hauptsymbol
//! zeigt (`sym 1535`), dessen Kennzeichen teilt (`ken 82`) und die Texte `tx1`–`tx3` des Geräts trägt. Auf dem Blatt
//! zeigt `Symb ref` auf das Hauptsymbol, die Felder `sKen` („-260B1“), `sLge` („/260.1“), `sTyp` und `sTx3` zeigen
//! Kennzeichen, Lage, Typ und AKS. Ein unverknüpftes `LGer` hat weder `sym` noch `ken` noch `ref`, seine Felder sind
//! leer.
//!
//! Kennzeichen und Lage folgen danach über dieselben Wege wie bei Kontakten (Kennzeichnung nach Pfad,
//! `refresh_cross_refs`). Ein Prinzip-Symbol ohne Art (HLK-Bibliothek) wird beim Verknüpfen zum `LGer`.

use super::xref::master_of;
use super::{default_text_style, fit_rect, Session};
use crate::doc::Obj;
use crate::project::rec_index;
use crate::raw::Line;
use crate::style::Attr;

/// Art eines Prinzip-Symbols, das zu einem Gerät gehört.
pub use kxmodel::kindcode::SUB_KIND;

/// Texte des Geräts, die das Teilsymbol mitträgt.
const TEXT_KEYS: [&str; 3] = ["tx1", "tx2", "tx3"];

/// Reihenfolge der Zeilen eines `Sym` (wie EWF).
const ORDER: &[&str] = &["sign", "kind", "lage", "pt", "pge", "sym", "ken", "typ", "txt", "tx1", "tx2", "tx3", "tx4", "tx5", "tx6", "tx7", "tx8", "tx9", "name", "ans"];
const SYMB_ORDER: &[&str] = &["pt", "kind", "rect", "sym", "ref", "ext", "typ"];

/// Felder, die ein verknüpftes Prinzip-Symbol zeigt, in der Reihenfolge von oben nach unten.
pub const SUB_FIELDS: [&str; 4] = ["sTx3", "sKen", "sLge", "sTyp"];

fn num(r: &crate::raw::Record, key: &str) -> Option<i64> {
    r.get_str(key).and_then(|v| v.trim().parse().ok())
}

impl Session {
    /// A part symbol placed with the tag of a device becomes a view of the device's main symbol, as a contact goes to
    /// its coil. Gives the main symbol.
    pub(crate) fn link_to_tag_device(&mut self, sub: i64) -> Option<i64> {
        let p = self.project()?;
        let r = p.sym(sub)?;
        if master_of(r).is_some() {
            return None;
        }
        let ken = num(r, "ken")?;
        let main = p.symbols().find(|m| rec_index(m) != sub && num(m, "ken") == Some(ken) && m.get_str("kind").is_some_and(|k| k.trim().starts_with('M')))?;
        let main = rec_index(main);
        self.link_sub(crate::devices::placement_id(sub), crate::devices::placement_id(main), None).ok()?;
        Some(main)
    }

    /// Macht das Symbol `sub` zum Teilsymbol des Hauptsymbols `master`: Art `LGer` (falls es keine hat), `sym`, `ken`
    /// und die Texte `tx1`–`tx3` des Geräts; `aks` kommt in `tx3`, wenn das Gerät dort nichts hat (bei Gerät und
    /// Teilsymbol, wie im Referenzprojekt tragen beide dieselben Texte). Auf dem Blatt `Symb ref` und die Texte der
    /// vorhandenen Felder. Gibt die Felder zurück, die das Symbol nicht hat, aber etwas zeigen würden (zum Setzen mit
    /// [`Session::add_sub_fields`]).
    pub fn link_sub(&mut self, sub: kxmodel::PlacementId, master: kxmodel::PlacementId, aks: Option<&str>) -> Result<Vec<&'static str>, String> {
        let (sub, master) = (sub.as_i64(), master.as_i64());
        let p = self.project().ok_or("Das gibt es nur in einem Schema, nicht im Einzelblatt.")?;
        let sr = p.sym(sub).ok_or("Symbol nicht gefunden.")?.clone();
        let mut mr = p.sym(master).ok_or("Gerät nicht gefunden.")?.clone();
        let mk = mr.get_str("kind").unwrap_or_default();
        if !mk.trim().starts_with('M') {
            return Err("Verknüpfen geht nur mit einem Hauptsymbol (Gerät, Fühler, Antrieb).".into());
        }
        let sk = sr.get_str("kind").unwrap_or_default();
        let sk = sk.trim();
        if sk.starts_with('M') {
            return Err("Das Symbol ist selbst ein Hauptsymbol.".into());
        }
        let ken = num(&mr, "ken").ok_or("Das Gerät hat kein Kennzeichen.")?;
        // AKS ins Gerät, wenn es keine hat
        let aks = aks.map(str::trim).filter(|a| !a.is_empty());
        let master_changed = match aks {
            Some(a) if mr.get_str("tx3").is_none_or(|t| t.trim().is_empty()) => {
                mr.set_ordered("tx3", a, ORDER);
                true
            }
            _ => false,
        };
        let old_ken = num(&sr, "ken");
        let mut r = sr.clone();
        if sk.is_empty() {
            r.set_ordered("kind", SUB_KIND, ORDER);
        }
        r.set_ordered("sym", &master.to_string(), ORDER);
        r.set_ordered("ken", &ken.to_string(), ORDER);
        for key in TEXT_KEYS {
            match mr.get_str(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
                Some(v) => r.set_ordered(key, &v, ORDER),
                None => r.remove(key),
            }
        }
        {
            let p = self.project_mut().ok_or("kein Projekt")?;
            if master_changed {
                p.put_sym(mr.clone());
            }
            p.put_sym(r);
            if old_ken != Some(ken) {
                if let Some(o) = old_ken {
                    p.ken_used_delta(o, -1);
                }
                p.ken_used_delta(ken, 1);
            }
        }
        // Blatt: Art, Verweis aufs Hauptsymbol, Texte der vorhandenen Felder
        let (page, objs) = self.locate_sym_slots(sub).ok_or("Das Symbol steht auf keinem Blatt.")?;
        let have: Vec<String> = {
            let d = self.doc(page).ok_or("Blatt nicht geladen")?;
            objs.iter().map(|i| d.objects[*i].raw_kind()).collect()
        };
        {
            let d = self.doc_mut(page).ok_or("Blatt nicht geladen")?;
            if let Some(i) = objs.iter().copied().find(|i| d.objects[*i].raw_kind() == "Symb" && d.objects[*i].raw_int("sym") == Some(sub)) {
                if sk.is_empty() {
                    d.objects[i].rec.set_ordered("kind", SUB_KIND, SYMB_ORDER);
                }
                d.objects[i].rec.set_ordered("ref", &master.to_string(), SYMB_ORDER);
            }
        }
        if master_changed {
            // das Feld AKS am Gerät
            if let Some((mp, mo)) = self.locate_sym_slots(master) {
                let hit = self.doc(mp).and_then(|d| mo.iter().copied().find(|i| d.objects[*i].raw_kind() == "sTx3" && d.objects[*i].raw_int("sym") == Some(master)));
                if let (Some(i), Some(a)) = (hit, aks) {
                    let d = self.doc_mut(mp).ok_or("Blatt nicht geladen")?;
                    let enc = d.enc;
                    d.objects[i].set_text(a, enc);
                    fit_rect(&mut d.objects[i], a);
                }
            }
        }
        self.refresh_sub_texts(crate::devices::placement_id(sub));
        Ok(SUB_FIELDS.into_iter().filter(|k| !have.iter().any(|h| h == k)).filter(|k| !self.sub_field_text(crate::devices::placement_id(sub), k).is_empty()).collect())
    }

    /// Was das Feld `kind` des Teilsymbols `sub` zeigt: Kennzeichen, „/Lage“ des Hauptsymbols, Typ des Geräts, Texte.
    pub fn sub_field_text(&self, sub: kxmodel::PlacementId, kind: &str) -> String {
        let sub = sub.as_i64();
        let Some(p) = self.project() else { return String::new() };
        let Some(r) = p.sym(sub) else { return String::new() };
        let master = master_of(r).filter(|m| *m > 0).and_then(|m| p.sym(m));
        match kind {
            "sKen" => {
                let page = self.target_of(sub).map(|t| t.page).unwrap_or(0);
                num(r, "ken").and_then(|k| p.ken(k)).map(|k| self.display_tag(k, page).replace('\n', "")).unwrap_or_default()
            }
            "sLge" => master.and_then(|m| m.get_str("lage")).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).map(|l| format!("/{l}")).unwrap_or_default(),
            "sTyp" => master.and_then(|m| m.get_str("typ")).map(|t| t.trim().to_string()).unwrap_or_default(),
            "sTx1" | "sTx2" | "sTx3" => r.get_str(&format!("tx{}", &kind[3..])).map(|t| t.trim().to_string()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Texte der Felder `sKen`, `sLge`, `sTyp` (Art `typ`) und `sTx1`–`sTx3` des Teilsymbols nachführen. Gibt die Zahl
    /// geänderter Felder zurück.
    pub fn refresh_sub_texts(&mut self, sub: kxmodel::PlacementId) -> usize {
        let sub = sub.as_i64();
        let Some((page, objs)) = self.locate_sym_slots(sub) else { return 0 };
        let Some(d) = self.doc(page) else { return 0 };
        let mut upd: Vec<(usize, String)> = Vec::new();
        for i in objs {
            let o = &d.objects[i];
            let k = o.raw_kind();
            if o.raw_int("sym") != Some(sub) || !matches!(k.as_str(), "sKen" | "sLge" | "sTyp" | "sTx1" | "sTx2" | "sTx3") {
                continue;
            }
            // nur das Typ-Feld, nicht Hersteller, Spannung …
            if k == "sTyp" && o.raw_get("kind").is_some_and(|v| v.trim() != "typ") {
                continue;
            }
            let want = self.sub_field_text(crate::devices::placement_id(sub), &k);
            if o.text().unwrap_or_default() != want {
                upd.push((i, want));
            }
        }
        let n = upd.len();
        if n > 0 {
            let Some(d) = self.doc_mut(page) else { return 0 };
            let enc = d.enc;
            for (i, t) in upd {
                let o = &mut d.objects[i];
                if t.is_empty() {
                    o.rec.remove("text");
                } else {
                    o.set_text(&t, enc);
                    fit_rect(o, &t);
                }
            }
        }
        n
    }

    /// Setzt neue Felder an das Teilsymbol `sub` (in seine Gruppe): Art, linke untere Ecke, Schriftgrösse. Der Text
    /// kommt aus [`Session::sub_field_text`]. Gibt die Zahl gesetzter Felder zurück.
    pub fn add_sub_fields(&mut self, sub_id: kxmodel::PlacementId, fields: &[(&str, [f64; 2], f64)]) -> usize {
        let sub = sub_id.as_i64();
        let Some((page, _)) = self.locate_sym_slots(sub) else { return 0 };
        let texts: Vec<String> = fields.iter().map(|f| self.sub_field_text(sub_id, f.0)).collect();
        let Some(d) = self.doc_mut(page) else { return 0 };
        let enc = d.enc;
        let Some(si) = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(sub)) else { return 0 };
        let Some((beg, end)) = d.all_groups().into_iter().find(|(s, e)| *s <= si && si <= *e) else { return 0 };
        let mut n = 0;
        let mut bb: Option<[f64; 4]> = d.objects[beg].raw_nums("bound").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[0] + v[2], v[1] + v[3]]);
        for ((kind, at, size), text) in fields.iter().zip(texts) {
            let mut o = Obj::new(kind, default_text_style(*size));
            if *kind == "sTyp" {
                o.rec.lines.push(Line::new("kind typ"));
            } else if kind.starts_with("sTx") {
                o.rec.lines.push(Line::new("kind 0"));
            }
            o.rec.lines.push(Line::new(format!("sym {sub}")));
            o.rec.lines.push(Line::new(crate::num::key_nums("rect", &[at[0], at[1], 10.0, size.ceil()])));
            if !text.is_empty() {
                o.set_text(&text, enc);
                fit_rect(&mut o, &text);
            }
            if let Some(r) = o.raw_nums("rect").filter(|v| v.len() >= 4) {
                let b = bb.get_or_insert([r[0], r[1], r[0] + r[2], r[1] + r[3]]);
                *b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[0] + r[2]), b[3].max(r[1] + r[3])];
            }
            // vor `SEnd`, also in die Gruppe
            d.objects.insert(end + n, o);
            n += 1;
        }
        if let (Some(b), true) = (bb, d.objects[beg].raw_kind() == "SBeg") {
            d.objects[beg].raw_set_nums("bound", &[b[0].floor(), b[1].floor(), (b[2] - b[0]).ceil(), (b[3] - b[1]).ceil()]);
        }
        n
    }

    /// Setzt ein Textfeld (`sBez`, `sTx1` …) mit `text` an die Darstellung `id`, eine Zeile unter ihr Kennzeichen, in
    /// dessen Schrift (ohne Kennzeichen links unter das Symbol). Für Geräte, deren Symbol das Feld nicht mitbringt
    /// (Bezeichnung in der Geräteliste). Hat sie das Feld schon, bleibt alles, wie es ist. Liefert die Kennung des
    /// Felds; `None`, wenn die Darstellung nicht auf einem Blatt steht.
    pub fn add_device_field(&mut self, id: kxmodel::PlacementId, field: &kxmodel::Field, text: &str) -> Option<kxmodel::ElementId> {
        let sym = id.as_i64();
        let kind = crate::model::field_kind(field);
        let (page, objs) = self.locate_sym_slots(sym)?;
        let d = self.doc(page)?;
        let of = |k: &str| objs.iter().copied().find(|&i| d.objects[i].raw_kind() == k && d.objects[i].raw_int("sym") == Some(sym));
        if let Some(i) = of(&kind) {
            return d.ids_at(&[i]).first().copied();
        }
        let si = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(sym))?;
        let (beg, end) = d.all_groups().into_iter().find(|(s, e)| *s <= si && si <= *e)?;
        let rect = |i: usize| d.objects[i].raw_nums("rect").filter(|v| v.len() >= 4);
        // in 10 pt (wie die Felder der Bibliotheken) unter das Kennzeichen, bündig wie dieses (y wächst nach oben);
        // ohne Kennzeichen unter den Rahmen der Gruppe
        const SIZE: f64 = 10.0;
        let mut style = default_text_style(SIZE);
        let at = match of("sKen").and_then(rect) {
            Some(r) => {
                let just = of("sKen").map(|i| d.objects[i].style.tjust()).unwrap_or(0);
                style.set(Attr::Tjust, &just.to_string());
                [r[0], r[1] - SIZE - 2.0, r[2], SIZE]
            }
            None => {
                let b = d.objects[beg].raw_nums("bound").filter(|v| v.len() >= 4)?;
                [b[0], b[1] - SIZE - 2.0, 10.0, SIZE]
            }
        };
        let mut o = Obj::new(&kind, style);
        o.rec.lines.push(Line::new(format!("sym {sym}")));
        o.rec.lines.push(Line::new(crate::num::key_nums("rect", &at)));
        let d = self.doc_mut(page)?;
        let enc = d.enc;
        o.set_text(text, enc);
        fit_rect(&mut o, text);
        // ein rechtsbündiger Text, der links über das Blatt liefe: linksbündig ab dem Kennzeichen
        if o.raw_nums("rect").is_some_and(|r| r.len() >= 4 && r[0] < 0.0) {
            o.style.set(Attr::Tjust, "0");
            o.raw_set_nums("rect", &[at[0].max(0.0), at[1], at[2], at[3]]);
            fit_rect(&mut o, text);
        }
        let r = o.raw_nums("rect").filter(|v| v.len() >= 4);
        // vor `SEnd`, also in die Gruppe, und ihren Rahmen erweitern
        let new = d.insert_obj(end, o);
        if let (Some(r), Some(b), true) = (r, d.objects[beg].raw_nums("bound").filter(|v| v.len() >= 4), d.objects[beg].raw_kind() == "SBeg") {
            let (x0, y0) = (b[0].min(r[0]), b[1].min(r[1]));
            let (x1, y1) = ((b[0] + b[2]).max(r[0] + r[2]), (b[1] + b[3]).max(r[1] + r[3]));
            d.objects[beg].raw_set_nums("bound", &[x0.floor(), y0.floor(), (x1 - x0).ceil(), (y1 - y0).ceil()]);
        }
        Some(new)
    }

    /// Setzt den Text `key` (`tx1`–`tx3`) eines Symbols im Projekt und im Feld `sTx1`–`sTx3` auf seinem Blatt. Gibt 1
    /// zurück, wenn sich etwas geändert hat.
    pub fn set_sym_text(&mut self, sym: kxmodel::PlacementId, key: &str, value: &str) -> usize {
        let sym = sym.as_i64();
        let value = value.trim();
        let Some(mut r) = self.project().and_then(|p| p.sym(sym)).cloned() else { return 0 };
        if r.get_str(key).map(|v| v.trim().to_string()).unwrap_or_default() == value {
            return 0;
        }
        if value.is_empty() {
            r.remove(key);
        } else {
            r.set_ordered(key, value, ORDER);
        }
        if let Some(p) = self.project_mut() {
            p.put_sym(r);
        }
        let field = format!("sTx{}", key.trim_start_matches("tx"));
        if let Some((page, objs)) = self.locate_sym_slots(sym) {
            if let Some(d) = self.doc_mut(page) {
                let enc = d.enc;
                for i in objs {
                    let o = &mut d.objects[i];
                    if o.raw_kind() == field && o.raw_int("sym") == Some(sym) {
                        if value.is_empty() {
                            o.rec.remove("text");
                        } else {
                            o.set_text(value, enc);
                            fit_rect(o, value);
                        }
                    }
                }
            }
        }
        1
    }

    /// Löst das Teilsymbol `sub` von seinem Gerät, wie ein unverknüpftes `LGer` im Referenzprojekt: ohne `sym`, `ken`
    /// und Texte, auf dem Blatt ohne `ref`, Felder leer. Die Art bleibt.
    pub fn unlink_sub(&mut self, sub: kxmodel::PlacementId) -> Result<(), String> {
        let sub = sub.as_i64();
        let p = self.project().ok_or("Das gibt es nur in einem Schema, nicht im Einzelblatt.")?;
        let mut r = p.sym(sub).ok_or("Symbol nicht gefunden.")?.clone();
        if master_of(&r).filter(|m| *m > 0).is_none() {
            return Err("Das Symbol gehört zu keinem Gerät.".into());
        }
        let ken = num(&r, "ken");
        r.remove("sym");
        r.remove("ken");
        for key in TEXT_KEYS {
            r.remove(key);
        }
        {
            let p = self.project_mut().ok_or("kein Projekt")?;
            p.put_sym(r);
            if let Some(k) = ken {
                p.ken_used_delta(k, -1);
            }
        }
        if let Some((page, objs)) = self.locate_sym_slots(sub) {
            if let Some(d) = self.doc_mut(page) {
                for i in objs {
                    let o = &mut d.objects[i];
                    if o.raw_int("sym") != Some(sub) {
                        continue;
                    }
                    if o.raw_kind() == "Symb" {
                        o.rec.remove("ref");
                    } else if matches!(o.raw_kind().as_str(), "sKen" | "sLge" | "sTyp" | "sTx1" | "sTx2" | "sTx3") {
                        o.rec.remove("text");
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Option<Session> {
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
        p.exists().then(|| Session::open(&p).unwrap())
    }

    /// Ein Symbol ohne Art wird zum Teilsymbol eines Geräts und wieder gelöst.
    #[test]
    fn link_and_unlink_like_ewf() {
        let Some(mut s) = sample() else { return };
        let pages: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
        for n in &pages {
            s.ensure_loaded(*n).unwrap();
        }
        let p = s.project().unwrap();
        // ein Hauptsymbol mit Kennzeichen und Lage
        let master = p
            .symbols()
            .find(|r| r.get_str("kind").is_some_and(|k| k.trim().starts_with("MGer")) && r.get_str("ken").is_some() && r.get_str("lage").is_some())
            .map(crate::project::rec_index)
            .expect("Gerät");
        let lage = p.sym(master).unwrap().get_str("lage").unwrap().trim().to_string();
        let ken = num(p.sym(master).unwrap(), "ken").unwrap();
        let used = p.ken(ken).and_then(|k| num(k, "used")).unwrap_or(0);
        // ein zweites Hauptsymbol wird hier zum Symbol ohne Art umgebaut (wie ein HLK-Prinzip-Symbol)
        let sub = p
            .symbols()
            .map(crate::project::rec_index)
            .find(|i| *i != master && p.sym(*i).is_some_and(|r| r.get_str("kind").is_some_and(|k| k.trim().starts_with("MGer")) && r.get_str("ken").is_some()))
            .unwrap();
        {
            let other = num(s.project().unwrap().sym(sub).unwrap(), "ken");
            let pm = s.project_mut().unwrap();
            let mut r = pm.sym(sub).unwrap().clone();
            r.remove("kind");
            r.remove("ken");
            pm.put_sym(r);
            if let Some(o) = other {
                pm.ken_used_delta(o, -1);
            }
        }
        let missing = s.link_sub(crate::devices::placement_id(sub), crate::devices::placement_id(master), Some("L01.TF11")).unwrap();
        let p = s.project().unwrap();
        let r = p.sym(sub).unwrap();
        assert_eq!(r.get_str("kind").unwrap().trim(), SUB_KIND);
        assert_eq!(s.devices().placement(crate::devices::placement_id(sub)).and_then(|p| p.master), Some(crate::devices::placement_id(master)));
        assert_eq!(num(r, "ken"), Some(ken));
        assert_eq!(p.ken(ken).and_then(|k| num(k, "used")), Some(used + 1));
        assert_eq!(s.sub_field_text(crate::devices::placement_id(sub), "sLge"), format!("/{lage}"));
        assert_eq!(s.sub_field_text(crate::devices::placement_id(sub), "sTx3"), "L01.TF11", "AKS bei Gerät und Teilsymbol");
        assert!(missing.contains(&"sLge") && missing.contains(&"sTx3"), "{missing:?}");
        let (page, objs) = s.locate_sym_slots(sub).unwrap();
        let d = s.doc(page).unwrap();
        let symb = objs.iter().map(|i| &d.objects[*i]).find(|o| o.raw_kind() == "Symb").unwrap();
        assert_eq!(symb.raw_int("ref"), Some(master));
        assert_eq!(symb.raw_get("kind").unwrap().trim(), SUB_KIND);
        // fehlende Felder setzen: sie zeigen Lage und AKS
        let at = symb.raw_nums("pt").unwrap();
        let add: Vec<(&str, [f64; 2], f64)> = missing.iter().enumerate().map(|(i, k)| (*k, [at[0] + 20.0, at[1] - 12.0 * i as f64], 9.0)).collect();
        assert_eq!(s.add_sub_fields(crate::devices::placement_id(sub), &add), add.len());
        let (page, objs) = s.locate_sym_slots(sub).unwrap();
        let d = s.doc(page).unwrap();
        let shown: Vec<(String, String)> =
            objs.iter().map(|i| &d.objects[*i]).filter(|o| o.raw_int("sym") == Some(sub) && o.raw_kind() != "Symb").map(|o| (o.raw_kind(), o.text().unwrap_or_default())).collect();
        assert!(shown.contains(&("sLge".into(), format!("/{lage}"))), "{shown:?}");
        assert!(shown.contains(&("sTx3".into(), "L01.TF11".into())), "{shown:?}");
        // lösen
        s.unlink_sub(crate::devices::placement_id(sub)).unwrap();
        assert_eq!(s.devices().placement(crate::devices::placement_id(sub)).and_then(|p| p.master), None);
        assert_eq!(s.project().unwrap().ken(ken).and_then(|k| num(k, "used")), Some(used));
        let (page, objs) = s.locate_sym_slots(sub).unwrap();
        let d = s.doc(page).unwrap();
        assert!(objs.iter().map(|i| &d.objects[*i]).filter(|o| o.raw_int("sym") == Some(sub) && o.raw_kind() == "sLge").all(|o| o.text().is_none()));
        assert!(objs.iter().map(|i| &d.objects[*i]).find(|o| o.raw_kind() == "Symb").unwrap().raw_int("ref").is_none());
        // ein Hauptsymbol lässt sich nicht unterordnen
        assert!(s.link_sub(crate::devices::placement_id(master), crate::devices::placement_id(master), None).is_err());
    }
}
