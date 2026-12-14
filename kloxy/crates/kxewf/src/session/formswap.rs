//! Formular eines Blatts tauschen: die gesperrten
//! Formularobjekte (`…_lck`) werden ersetzt, der Inhalt bleibt, wo er ist. Papier, Rahmen und Pfadeinteilung kommen aus
//! dem neuen Formular, der Nullpunkt (Raster) bleibt der des Blatts. Ändert sich die Pfadeinteilung, bekommen die Geräte
//! des Blatts ihre neue Lage (`12.3`); Verweise darauf folgen im Nachlauf.

use super::Session;
use crate::doc::{Doc, Obj};
use crate::project::{rec_index, Project};

/// Was der Tausch eines Blatts ergeben hat.
#[derive(Clone, Debug, Default)]
pub struct FormSwap {
    /// die entfernten Formularobjekte und die Kopfwerte vorher (für den Rückweg)
    pub old_objects: Vec<Obj>,
    pub old_header: Vec<(String, String)>,
    /// Geräte, deren Lage sich geändert hat: (`Sym`, alt, neu)
    pub moved: Vec<(i64, String, String)>,
}

/// Kopfwerte, die zum Formular gehören.
pub const FORM_KEYS: [&str; 4] = ["format", "paper", "frame", "paths"];

/// Ist das ein Formularobjekt?
pub fn is_form_object(o: &Obj) -> bool {
    o.raw_kind().ends_with("_lck")
}

impl Session {
    /// Ersetzt das Formular des Blatts `num` durch `form` (siehe Modulbeschreibung).
    pub fn replace_form(&mut self, num: i64, form: &Doc) -> std::io::Result<FormSwap> {
        self.ensure_loaded(num)?;
        let header_of = |d: &Doc, k: &str| d.raw.section("HEADER").and_then(|h| h.get_str(k)).map(|v| v.trim().to_string());
        // the parts of the form are new on the sheet: they get the next free ids, never those of the form file
        let new_objs: Vec<Obj> = form
            .objects
            .iter()
            .filter(|o| is_form_object(o))
            .cloned()
            .map(|mut o| {
                o.id = 0;
                o
            })
            .collect();
        let new_head: Vec<(String, String)> = FORM_KEYS.iter().filter_map(|k| header_of(form, k).map(|v| (k.to_string(), v))).collect();
        let doc = self.doc_mut(num).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
        let mut out = FormSwap { old_header: FORM_KEYS.iter().filter_map(|k| header_of(doc, k).map(|v| (k.to_string(), v))).collect(), ..Default::default() };
        let (old, keep): (Vec<Obj>, Vec<Obj>) = std::mem::take(&mut doc.objects).into_iter().partition(is_form_object);
        out.old_objects = old;
        doc.objects = new_objs.into_iter().chain(keep).collect();
        for (k, v) in &new_head {
            doc.set_header(k, v);
        }
        out.moved = self.relocate_symbols(num);
        self.update_fields()?;
        Ok(out)
    }

    /// Setzt das alte Formular wieder ein (Rückweg nach [`Session::replace_form`]).
    pub fn restore_form(&mut self, num: i64, objects: &[Obj], header: &[(String, String)]) -> std::io::Result<Vec<(i64, String, String)>> {
        self.ensure_loaded(num)?;
        let doc = self.doc_mut(num).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
        let keep: Vec<Obj> = std::mem::take(&mut doc.objects).into_iter().filter(|o| !is_form_object(o)).collect();
        doc.objects = objects.iter().cloned().chain(keep).collect();
        for (k, v) in header {
            doc.set_header(k, v);
        }
        let moved = self.relocate_symbols(num);
        self.update_fields()?;
        Ok(moved)
    }

    /// Schreibt die Lage aller Geräte des Blatts `num` neu aus ihrer Stelle und der Pfadeinteilung des Blatts.
    /// Liefert die geänderten: (`Sym`, alt, neu).
    pub fn relocate_symbols(&mut self, num: i64) -> Vec<(i64, String, String)> {
        let Some(doc) = self.doc(num) else { return vec![] };
        let Some(p) = self.project() else { return vec![] };
        let Some(index) = p.page_by_num(num).map(|x| x.index) else { return vec![] };
        let mut todo: Vec<(i64, String, String)> = Vec::new();
        for r in p.symbols() {
            if r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()) != Some(index) {
                continue;
            }
            let Some(x) = r.get("pt").map(|l| crate::num::parse_nums(l.value())).and_then(|v| v.first().copied()) else { continue };
            let new = Project::lage(doc, num, x);
            let old = r.get_str("lage").unwrap_or_default().trim().to_string();
            if old != new {
                todo.push((rec_index(r), old, new));
            }
        }
        if todo.is_empty() {
            return todo;
        }
        if let Some(p) = self.project_mut() {
            for (s, _, new) in &todo {
                if let Some(mut r) = p.sym(*s).cloned() {
                    r.set("lage", new);
                    p.put_sym(r);
                }
            }
        }
        todo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn demo() -> Option<(Session, PathBuf)> {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Lueftung_Buero.ewf");
        if !src.exists() {
            return None;
        }
        let dir = std::env::temp_dir().join(format!("ms-formswap-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dst = dir.join("Lueftung_Buero.ewf");
        std::fs::create_dir_all(&dst).unwrap();
        for e in std::fs::read_dir(&src).unwrap().flatten() {
            std::fs::copy(e.path(), dst.join(e.file_name())).unwrap();
        }
        Some((Session::open(&dst).unwrap(), dir))
    }

    fn content(s: &Session, num: i64) -> Vec<Vec<u8>> {
        s.doc(num).unwrap().objects.iter().filter(|o| !is_form_object(o)).map(|o| o.rec.lines.iter().flat_map(|l| l.text.clone()).collect()).collect()
    }

    /// Ein Formular mit anderer Pfadeinteilung (0–9 statt 1–8): der Inhalt bleibt Byte für Byte, die Lage der Geräte
    /// folgt, die Felder sind gefüllt; zurück ergibt wieder das alte Blatt.
    #[test]
    fn swap_keeps_content_and_relocates_devices() {
        let Some((mut s, dir)) = demo() else { return };
        s.ensure_loaded(101).unwrap();
        let before = content(&s, 101);
        let lage_before: Vec<String> = s.project().unwrap().symbols().filter_map(|r| r.get_str("lage")).collect();
        // ein Formular mit Pfaden 0–9 aus einem umgebauten Kopf des Blatts selbst (der Test braucht keine fremde Datei)
        let mut form = s.doc(101).unwrap().clone();
        form.objects.retain(is_form_object);
        form.set_header("paths", "40 94 160 160");
        let sw = s.replace_form(101, &form).unwrap();
        assert_eq!(content(&s, 101), before, "Inhalt unverändert");
        assert!(!sw.old_objects.is_empty());
        assert!(!sw.moved.is_empty(), "andere Einteilung: andere Lagen");
        // bei 0–9 beginnt Pfad 0 bei x = 40, Breite 160
        let idx = s.project().unwrap().page_by_num(101).unwrap().index;
        for r in s.project().unwrap().symbols().filter(|r| r.get_str("pge").is_some_and(|v| v.trim().parse::<i64>().ok() == Some(idx))) {
            let x = crate::num::parse_nums(r.get("pt").unwrap().value())[0];
            assert_eq!(r.get_str("lage").unwrap().trim(), format!("101.{}", ((x - 40.0) / 160.0).floor() as i64), "x = {x}");
        }
        let back = s.restore_form(101, &sw.old_objects, &sw.old_header).unwrap();
        assert_eq!(back.len(), sw.moved.len());
        let lage_after: Vec<String> = s.project().unwrap().symbols().filter_map(|r| r.get_str("lage")).collect();
        assert_eq!(lage_after, lage_before);
        assert_eq!(content(&s, 101), before);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
