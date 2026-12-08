//! Revisionen auf dem Blatt (Paket D): Farbmarken der Änderungen, Seite-an-Seite-Vergleich mit einem früheren Index,
//! die Rückfrage beim Öffnen eines freigegebenen Schemas, Revisions-PDF (geänderte Blätter mit Markierung und
//! Änderungsliste) und SVG-Export je Blatt. Logik aus `msedit::panels::revisionui` (Marken, Vergleich, PDF); die Daten
//! der Revisionen führt `revisions` (`revisions.json`, Stände in `snapshots/`), die Vergleiche `kxewf::revision`.
//!
//! Nichts hier ändert das Schema oder den Rückgängig-Verlauf. Das Revisions-PDF erneuert wie im alten Programm die
//! Änderungsliste der offenen Revision in `revisions.json`.

use crate::base::args::{get, parse_args};
use crate::out::out;
use crate::workspace::Workspace;
use kxdocs::revisions::{open_index, ChangeRec, Revision};
use kxewf::draw::{doc_items, Color, Item, Prim};
use kxewf::project::Project;
use kxewf::raw::Record;
use kxewf::revision::{diff_docs, extract_snapshot, ChangeKind};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Zwischenspeicher der Revisionsansicht: Farbmarken je Stand und der entpackte alte Stand.
#[derive(Default)]
pub struct RevRt {
    marks: Option<(u64, String, RevMarks)>,
    old: Option<OldState>,
}

/// Ein alter Stand (Schnappschuss einer freigegebenen Revision), in den Temp-Ordner entpackt.
struct OldState {
    id: String,
    dir: PathBuf,
    project: Project,
    logos: Vec<Record>,
    /// Blätter des alten Stands, einmal gelesen (der Vergleich läuft nach jeder Änderung neu)
    docs: std::collections::HashMap<i64, kxewf::doc::Doc>,
}

impl Drop for OldState {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Eine Änderung mit ihrem Ort auf dem Blatt (Rahmen x0, y0, x1, y1 im neuen und im alten Stand).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RevMark {
    pub page: i64,
    /// "neu", "geändert", "verschoben", "entfallen", "Blatt neu", "Blatt entfallen"
    pub kind: String,
    pub what: String,
    pub new_box: Option<[f64; 4]>,
    pub old_box: Option<[f64; 4]>,
    pub manual: bool,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct RevMarks {
    pub gen: u64,
    /// Revision, deren Änderungen die Marken zeigen ("" = keine)
    pub id: String,
    pub index: String,
    /// die Revision ist noch offen: die Änderungen sind frisch gegen den letzten freigegebenen Stand gerechnet
    pub open: bool,
    pub marks: Vec<RevMark>,
    /// warum es nichts zu zeigen gibt
    pub message: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct RevCompare {
    pub id: String,
    pub index: String,
    pub date: String,
    /// Änderungen dieses Blatts zwischen dem alten Stand und heute
    pub changes: Vec<RevMark>,
    /// das Blatt gab es im alten Stand
    pub existed: bool,
}

/// Rückfrage beim Öffnen eines freigegebenen Schemas.
#[derive(Serialize, Clone, Debug, Default)]
pub struct RevOpenAsk {
    pub ask: bool,
    pub last_index: String,
    pub last_date: String,
    pub next_index: String,
    /// Änderungen seit dem freigegebenen Stand (das Schema wurde nach der Freigabe noch bearbeitet)
    pub differs: usize,
}

fn mark_of(c: &ChangeRec) -> RevMark {
    RevMark { page: c.page, kind: c.kind.clone(), what: c.what.clone(), new_box: c.new_box, old_box: c.old_box, manual: c.manual }
}

fn kind_of(label: &str) -> ChangeKind {
    [ChangeKind::New, ChangeKind::Changed, ChangeKind::Moved, ChangeKind::Removed, ChangeKind::PageNew, ChangeKind::PageRemoved].into_iter().find(|k| k.label() == label).unwrap_or(ChangeKind::Changed)
}

/// Farbe einer Art von Änderung (Wolken im PDF).
fn kind_rgb(k: ChangeKind) -> Color {
    match k {
        ChangeKind::New | ChangeKind::PageNew => Color(0, 160, 70),
        ChangeKind::Changed => Color(235, 130, 0),
        ChangeKind::Moved => Color(30, 110, 230),
        ChangeKind::Removed | ChangeKind::PageRemoved => Color(214, 48, 49),
    }
}

impl Workspace {
    /// Der entpackte alte Stand und die Marken sind veraltet (ein Stand wurde ersetzt): beim nächsten Mal neu laden.
    pub(crate) fn rev_forget_old(&mut self) {
        self.chk.rev.old = None;
        self.chk.rev.marks = None;
    }

    /// Revision `id` (oder die offene, sonst die letzte) und ihr Platz im Speicher.
    fn rev_pick(st: &kxdocs::revisions::Store, id: Option<&str>) -> Option<usize> {
        match id {
            Some(id) => st.revisions.iter().position(|r| r.id == id),
            None => open_index(st).or_else(|| st.revisions.iter().rposition(|r| r.frozen)),
        }
    }

    /// Farbmarken der Änderungen. Ohne `id` die der offenen Revision, frisch gegen den letzten freigegebenen Stand
    /// gerechnet (Handeinträge und Ausnahmen bleiben); mit `id` die gespeicherten Einträge dieser Revision.
    /// Zwischengespeichert nach Stand des Schemas. Gibt es nichts zu zeigen, sagt `message` warum.
    pub fn rev_marks(&mut self, id: Option<&str>) -> RevMarks {
        // der Stand von revisions.json gehört zum Schlüssel: Handeinträge und neue Revisionen ändern `gen` nicht
        let stamp = self.rev_dir().and_then(|d| std::fs::metadata(d.join("revisions.json")).ok()).map(|m| format!("{}:{:?}", m.len(), m.modified().ok())).unwrap_or_default();
        let key = format!("{}|{}", id.unwrap_or(""), stamp);
        if let Some((g, k, m)) = &self.chk.rev.marks {
            if *g == self.gen && *k == key {
                return m.clone();
            }
        }
        let m = self.rev_marks_now(id);
        self.chk.rev.marks = Some((self.gen, key, m.clone()));
        m
    }

    fn rev_marks_now(&mut self, id: Option<&str>) -> RevMarks {
        let gen = self.gen;
        let none = |message: String| RevMarks { gen, message, ..Default::default() };
        if self.session.is_none() {
            return none("Kein Schema geöffnet.".into());
        }
        if self.rev_dir().is_none() {
            return none("Revisionen gibt es nur in Projekten (.ewf).".into());
        }
        let st = match self.rev_folder().map_or(Ok(None), |f| f.read()) {
            Ok(Some(st)) => st,
            Ok(None) => return none("Die Revisionsverwaltung läuft noch nicht.".into()),
            Err(e) => return none(e),
        };
        let Some(i) = Self::rev_pick(&st, id) else { return none("Keine Revision vorhanden.".into()) };
        let open = !st.revisions[i].frozen && id.is_none();
        let changes: Vec<ChangeRec> = if open {
            // frisch rechnen (gegen den gemerkten alten Stand), aber nicht in die Datei schreiben: nur ansehen
            match self.rev_fresh_changes(&st, i) {
                Ok(c) => c,
                Err(e) => return none(e),
            }
        } else {
            st.revisions[i].changes.clone()
        };
        let r = &st.revisions[i];
        let marks: Vec<RevMark> = changes.iter().filter(|c| !c.excluded).map(mark_of).collect();
        let message = if marks.is_empty() { format!("Index {}: keine Änderungen erfasst.", r.index) } else { String::new() };
        RevMarks { gen, id: r.id.clone(), index: r.index.clone(), open, marks, message }
    }

    /// Änderungen der offenen Revision `i` frisch gegen den letzten freigegebenen Stand; Handeinträge, Ausnahmen und
    /// umformulierte Texte der gespeicherten Liste bleiben (wie `rev_refresh_in`, ohne zu schreiben).
    fn rev_fresh_changes(&mut self, st: &kxdocs::revisions::Store, i: usize) -> Result<Vec<ChangeRec>, String> {
        let base = st.revisions[..i].iter().rev().find(|r| r.frozen).map(|r| r.id.clone()).ok_or("Kein freigegebener Stand zum Vergleichen.")?;
        self.rev_old(&base)?;
        let skip: Vec<i64> = st.settings.sheet_page.into_iter().collect();
        let old = self.chk.rev.old.as_mut().expect("Stand geladen: rev_old weiter oben");
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        let fresh = s.diff_against_cached(&old.project, &skip, &mut old.docs).map_err(|e| format!("Vergleich fehlgeschlagen: {e}"))?;
        let old_changes = &st.revisions[i].changes;
        let mut merged: Vec<ChangeRec> = Vec::new();
        for c in fresh {
            let rec = ChangeRec {
                page: c.page,
                kind: c.kind.label().into(),
                what: c.what.clone(),
                key: c.key.clone(),
                new_box: c.new_box,
                old_box: c.old_box,
                manual: false,
                excluded: false,
                edited: false,
                new_objs: c.new_objs.clone(),
                old_objs: c.old_objs.clone(),
            };
            match old_changes.iter().find(|o| !o.manual && o.key == c.key) {
                Some(o) => merged.push(ChangeRec { what: if o.edited { o.what.clone() } else { rec.what.clone() }, excluded: o.excluded, edited: o.edited, ..rec }),
                None => merged.push(rec),
            }
        }
        merged.extend(old_changes.iter().filter(|o| o.manual).cloned());
        merged.sort_by(|a, b| a.page.cmp(&b.page).then(a.kind.cmp(&b.kind)).then(a.what.cmp(&b.what)));
        Ok(merged)
    }

    // -------------------------------------------------------------- alter Stand

    /// Den Stand einer freigegebenen Revision laden (einmal entpackt, bis ein anderer gewählt wird).
    fn rev_old(&mut self, id: &str) -> Result<&OldState, String> {
        if self.chk.rev.old.as_ref().map(|o| o.id != id).unwrap_or(true) {
            self.chk.rev.old = None;
            let st = self.rev_required()?.store()?;
            if !st.revisions.iter().any(|r| r.id == id && r.frozen) {
                return Err(format!("Revision „{id}“ ist nicht freigegeben: es gibt keinen gesicherten Stand."));
            }
            // eigener Ordner: `rev_old_project` räumt seinen Ordner nach Gebrauch weg
            let rdir = self.rev_dir().ok_or("Revisionen gibt es nur in Projekten (.ewf).")?;
            let key = rdir.to_string_lossy().bytes().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
            let dir = std::env::temp_dir().join(format!("schemagpt-revview-{key:x}-{id}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            extract_snapshot(&rdir.join("snapshots").join(id), &dir).map_err(|e| format!("Stand {id} nicht lesbar: {e}"))?;
            let project = match Project::open(&dir) {
                Ok(p) => p,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(format!("Stand {id} nicht lesbar: {e}"));
                }
            };
            let logos: Vec<Record> = project.main.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default();
            self.chk.rev.old = Some(OldState { id: id.to_string(), dir, project, logos, docs: Default::default() });
        }
        Ok(self.chk.rev.old.as_ref().expect("Stand geladen: oben gesetzt"))
    }

    /// Das Blatt `page` im Stand der Revision `id` als Zeichenliste (wie `page_bytes`, ohne die Zeitangabe am Ende).
    pub fn rev_old_page_bytes(&mut self, id: &str, page: i64) -> Result<Vec<u8>, String> {
        let old = self.rev_old(id)?;
        if old.project.page_by_num(page).is_none() {
            return Err(format!("Das Blatt {page} gab es in diesem Stand noch nicht."));
        }
        let doc = old.project.load_page(page).map_err(|e| format!("Blatt {page}: {e}"))?;
        let items = doc_items(&doc, &old.logos);
        Ok(crate::draw::wire::encode_page(&doc.header(), &items))
    }

    /// Änderungen des Blatts `page` zwischen dem Stand `id` und heute.
    pub fn rev_compare(&mut self, id: &str, page: i64) -> Result<RevCompare, String> {
        let (index, date) = {
            let st = self.rev_required()?.store()?;
            let r = st.revisions.iter().find(|r| r.id == id).ok_or_else(|| format!("Revision „{id}“ gibt es nicht."))?;
            (r.index.clone(), r.date.clone())
        };
        self.session.as_mut().ok_or("Kein Schema geöffnet.")?.ensure_loaded(page).map_err(|e| format!("Blatt {page}: {e}"))?;
        self.rev_old(id)?;
        let old = self.chk.rev.old.as_ref().expect("Stand geladen: rev_old weiter oben");
        let s = self.session.as_ref().expect("Schema offen: oben mit ok_or geprüft");
        let Some(new_doc) = s.doc(page) else { return Err(format!("Blatt {page} gibt es nicht.")) };
        if old.project.page_by_num(page).is_none() {
            return Ok(RevCompare { id: id.into(), index, date, changes: vec![], existed: false });
        }
        let old_doc = old.project.load_page(page).map_err(|e| format!("Blatt {page}: {e}"))?;
        let changes = diff_docs(&old_doc, &old.logos, new_doc, &s.logos(), page)
            .into_iter()
            .map(|c| RevMark { page: c.page, kind: c.kind.label().into(), what: c.what, new_box: c.new_box, old_box: c.old_box, manual: false })
            .collect();
        Ok(RevCompare { id: id.into(), index, date, changes, existed: true })
    }

    // -------------------------------------------------------------- Rückfrage beim Öffnen

    /// Ist das Schema freigegeben (die letzte Revision ist freigegeben, keine ist offen), soll die Oberfläche fragen, ob
    /// eine neue Revision beginnt. `differs` zählt die Änderungen seit der Freigabe.
    pub fn rev_open_ask(&mut self) -> RevOpenAsk {
        let Ok(Some(st)) = self.rev_folder().map_or(Ok(None), |f| f.read()) else { return RevOpenAsk::default() };
        if open_index(&st).is_some() {
            return RevOpenAsk::default();
        }
        let Some(last) = st.revisions.last().filter(|r| r.frozen) else { return RevOpenAsk::default() };
        let next_index = st.settings.scheme().next(&last.index);
        let (last_index, last_date, last_id) = (last.index.clone(), last.date.clone(), last.id.clone());
        let skip: Vec<i64> = st.settings.sheet_page.into_iter().collect();
        let differs = match self.rev_required().and_then(|f| f.old_project(&last_id)) {
            Ok((old, tmp)) => {
                let r = self.session.as_mut().map(|s| s.diff_against(&old, &skip));
                let _ = std::fs::remove_dir_all(&tmp);
                r.and_then(|r| r.ok()).map(|v| v.len()).unwrap_or(0)
            }
            Err(_) => 0,
        };
        RevOpenAsk { ask: true, last_index, last_date, next_index, differs }
    }

    // -------------------------------------------------------------- Revisions-PDF und SVG

    /// Revisions-PDF: Änderungsliste, dann die Blätter mit Änderungen, jede Änderung als Wolke mit Dreieck und Index.
    /// Ohne `id` die offene Revision (ihre Änderungsliste wird zuerst erneuert), sonst die letzte freigegebene.
    /// Liefert die Zahl der Seiten und den Index.
    pub fn rev_pdf(&mut self, path: &Path, id: Option<&str>) -> Result<(usize, String), String> {
        use kxewf::pdf::PdfPage;
        self.rev_guard_pub()?;
        let mut st = self.rev_required()?.store()?;
        if id.is_none() && open_index(&st).is_some() {
            self.rev_refresh_in(&mut st)?;
            self.rev_required()?.write(&st)?;
        }
        let i = Self::rev_pick(&st, id).ok_or("Keine Revision vorhanden.")?;
        let rev: Revision = st.revisions[i].clone();
        let mut pages: Vec<i64> = rev.changes.iter().filter(|c| !c.excluded && c.page > 0).map(|c| c.page).collect();
        pages.sort();
        pages.dedup();
        if pages.is_empty() {
            return Err("Keine Änderungen zum Ausgeben.".into());
        }
        let mut sheets: Vec<PdfPage> = Vec::new();
        for n in &pages {
            if let Some(s) = self.session.as_mut() {
                if s.ensure_loaded(*n).is_err() {
                    continue;
                }
            }
            let mut items: Vec<Item> = self.page_items(*n).as_ref().clone();
            let Some(h) = self.session.as_ref().and_then(|s| s.doc(*n)).map(|d| d.header()) else { continue };
            for c in rev.changes.iter().filter(|c| c.page == *n && !c.excluded) {
                let Some(b) = c.new_box.or(c.old_box) else { continue };
                let col = kind_rgb(kind_of(&c.kind));
                let r = [b[0] - 5.0, b[1] - 5.0, b[2] + 5.0, b[3] + 5.0];
                let w = (r[2] - r[0]).abs().max((r[3] - r[1]).abs());
                items.push(Item {
                    obj: None,
                    prim: Prim::Path {
                        pts: kxewf::cloud::cloud_pts(r, (w / 14.0).clamp(7.0, 14.0)),
                        closed: true,
                        stroke: Some(kxewf::draw::Stroke { width: 1.3, color: col, dash: if c.new_box.is_none() { vec![5.0, 3.0] } else { vec![] } }),
                        fill: None,
                    },
                });
                // Dreieck mit dem Index an der oberen rechten Ecke der Wolke
                let (tx, ty, ts) = (r[2] + 4.0, r[3] + 4.0, 16.0);
                items.push(Item {
                    obj: None,
                    prim: Prim::Path {
                        pts: vec![[tx, ty], [tx + ts, ty], [tx + ts / 2.0, ty + ts * 0.87]],
                        closed: true,
                        stroke: Some(kxewf::draw::Stroke { width: 0.8, color: col, dash: vec![] }),
                        fill: None,
                    },
                });
                items.push(pdf_text(tx + ts / 2.0 - kxewf::draw::text_width(&rev.index, 8.0) / 2.0, ty + 1.5, 8.0, &rev.index, true));
            }
            sheets.push(PdfPage { width: h.paper[2], height: h.paper[3], items });
        }
        let project = self.session.as_ref().map(|s| s.title().trim_end_matches(".ewf").to_string()).unwrap_or_default();
        let mut all = change_list_pages(&rev, &project);
        all.append(&mut sheets);
        std::fs::write(path, kxewf::pdf::to_pdf(&all)).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok((all.len(), rev.index))
    }

    /// Vorschlag für den Dateinamen des Revisions-PDF.
    pub fn rev_pdf_name(&self, id: Option<&str>) -> String {
        let t = self.session.as_ref().map(|s| s.title()).unwrap_or_else(|| "Schema".into());
        let t = t.trim_end_matches(".ewf").trim_end_matches(".ewd").to_string();
        let index = self.rev_folder().map_or(Ok(None), |f| f.read()).ok().flatten().and_then(|st| Self::rev_pick(&st, id).map(|i| st.revisions[i].index.clone()));
        match index {
            Some(i) => format!("{t}_Index_{i}.pdf"),
            None => format!("{t}_Revision.pdf"),
        }
    }

    fn rev_guard_pub(&self) -> Result<(), String> {
        if self.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if self.rev_dir().is_none() {
            return Err("Revisionen gibt es nur in Projekten (.ewf).".into());
        }
        Ok(())
    }

    /// Ein Blatt als SVG (Listen mit ihrem Inhalt, Ansichten von Schaltschrank und Klemmenplan eingeschlossen).
    pub fn export_svg(&mut self, path: &Path, page: i64) -> Result<(), String> {
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        s.ensure_loaded(page).map_err(|e| format!("Blatt {page}: {e}"))?;
        let s = self.session.as_ref().expect("Schema offen: oben mit ok_or geprüft");
        let doc = s.doc(page).ok_or("Blatt nicht gefunden.")?;
        let lists = s.model(page).is_some_and(|m| !m.tables.is_empty());
        let svg = match s.project() {
            Some(p) if lists => {
                let arts = kxdocs::articles::articles_data(&crate::docs::articles::default_paths());
                let lookup = |id: &str| s.symbol_lookup.as_ref().and_then(|f| f(id));
                kxewf::svg::to_svg_with(doc, &s.logos(), &kxewf::lists::ProjectLists::new(p, &arts).with_symbols(&lookup))
            }
            _ => kxewf::svg::to_svg(doc, &s.logos()),
        };
        std::fs::write(path, svg).map_err(|e| format!("{}: {e}", path.display()))
    }
}

// ------------------------------------------------------------------ PDF-Bausteine (aus msedit)

fn pdf_text(x: f64, y: f64, size: f64, text: &str, bold: bool) -> Item {
    Item {
        obj: None,
        prim: Prim::Text {
            origin: [x, y],
            w: kxewf::draw::text_width(text, size) + 2.0,
            h: size * 1.2,
            text: text.to_string(),
            size,
            just: 0,
            bold,
            italic: false,
            line: 1.0,
            rotate: 0.0,
            color: Color::BLACK,
            font: "Helvetica".into(),
            kern: 0.0,
        },
    }
}

/// Schneidet einen Text so, dass er in die Breite passt.
fn fit_text(text: &str, size: f64, width: f64) -> String {
    if kxewf::draw::text_width(text, size) <= width {
        return text.to_string();
    }
    let mut s = String::new();
    for c in text.chars() {
        if kxewf::draw::text_width(&format!("{s}{c}…"), size) > width {
            break;
        }
        s.push(c);
    }
    format!("{s}…")
}

/// A4-Seiten mit der Liste der Änderungen einer Revision, nach Blatt geordnet.
fn change_list_pages(rev: &Revision, project: &str) -> Vec<kxewf::pdf::PdfPage> {
    let (w, h) = (595.28, 841.89);
    let mut entries: Vec<&ChangeRec> = rev.changes.iter().filter(|c| !c.excluded).collect();
    entries.sort_by(|a, b| a.page.cmp(&b.page).then(a.what.cmp(&b.what)));
    let mut pages: Vec<kxewf::pdf::PdfPage> = Vec::new();
    let mut items: Vec<Item> = Vec::new();
    let mut y = h - 70.0;
    let head = |items: &mut Vec<Item>, y: &mut f64, first: bool| {
        if first {
            items.push(pdf_text(50.0, h - 60.0, 18.0, "Änderungsliste", true));
            items.push(pdf_text(50.0, h - 82.0, 11.0, &format!("{project}, Index {}", rev.index), false));
            let sub = [rev.title.trim(), &rev.date, &rev.author].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ");
            items.push(pdf_text(50.0, h - 98.0, 10.0, &fit_text(&sub, 10.0, 490.0), false));
            *y = h - 128.0;
        } else {
            *y = h - 60.0;
        }
        items.push(pdf_text(50.0, *y, 10.0, "Blatt", true));
        items.push(pdf_text(100.0, *y, 10.0, "Änderung", true));
        *y -= 16.0;
    };
    head(&mut items, &mut y, true);
    if entries.is_empty() {
        items.push(pdf_text(50.0, y, 10.0, "Keine Änderungen erfasst.", false));
    }
    let mut last_page = i64::MIN;
    for c in entries {
        if y < 60.0 {
            pages.push(kxewf::pdf::PdfPage { width: w, height: h, items: std::mem::take(&mut items) });
            head(&mut items, &mut y, false);
            last_page = i64::MIN;
        }
        if c.page != last_page {
            items.push(pdf_text(50.0, y, 10.0, &if c.page > 0 { c.page.to_string() } else { "–".into() }, false));
            last_page = c.page;
        }
        items.push(pdf_text(100.0, y, 10.0, &fit_text(&c.what, 10.0, 440.0), false));
        y -= 14.0;
    }
    pages.push(kxewf::pdf::PdfPage { width: w, height: h, items });
    pages
}

// ------------------------------------------------------------------ Befehle

/// `out.svg`: ein Blatt als SVG schreiben. `arg`: `datei=<Pfad>;blatt=<Nr>` (ohne Blatt das zuletzt gezeigte).
pub fn out_svg_cmd(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let a = parse_args(arg);
    let Some(file) = get(&a, &["datei", "file", "pfad"]).filter(|f| !f.is_empty()) else { return out(w, false, "Keine Zieldatei angegeben (datei=…).", vec![]) };
    let page = match get(&a, &["blatt", "seite", "page"]) {
        Some(p) => match p.parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("Blatt „{p}“ ist keine Zahl."), vec![]),
        },
        None => {
            if w.view_page != 0 {
                w.view_page
            } else {
                w.session.as_ref().and_then(|s| s.page_list().first().map(|p| p.0)).unwrap_or(0)
            }
        }
    };
    match w.export_svg(Path::new(file), page) {
        Ok(()) => out(w, true, format!("SVG gespeichert (Blatt {page}): {file}"), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `out.revpdf`: Revisions-PDF schreiben. `arg`: `datei=<Pfad>;id=<Revision>` (ohne Id die offene, sonst die letzte).
pub fn out_revpdf_cmd(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let a = parse_args(arg);
    let Some(file) = get(&a, &["datei", "file", "pfad"]).filter(|f| !f.is_empty()) else { return out(w, false, "Keine Zieldatei angegeben (datei=…).", vec![]) };
    match w.rev_pdf(Path::new(file), get(&a, &["id", "revision"]).filter(|i| !i.is_empty())) {
        Ok((n, index)) => out(w, true, format!("Revisions-PDF (Index {index}): {n} Seiten → {file}"), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}
