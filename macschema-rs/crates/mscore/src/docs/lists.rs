//! Listen als Kernfunktionen (Logik aus `msedit`: panels/evalui.rs, shell/devices.rs; die Fachlogik liegt in
//! `msformat::session::{tables, listrows}`). Die Revisionen stehen in `revisions.rs` und sind hier erneut
//! ausgeführt, damit die Pfade `mscore::lists::…` gleich bleiben.
//!
//! Listenblätter gibt es in zwei Arten: *Listenobjekte* (EWF-`List`: Inhaltsverzeichnis, Stückliste,
//! Klemmenplan, Kabelliste, Schaltschrank; die Zeilen folgen dem Projekt, `refresh_lists`) und *Tabellenblätter* aus
//! Text und Linien (Geräteliste, E/A-Liste, Bauteilliste; `write_table_pages`, werden beim Wiederholen ersetzt).

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::docs::projdata::sidecar_save;
pub use crate::docs::revisions::{revision, ChangeRec, RevEdit, RevInfo, RevOut, RevRow, RevSettings, Revision, Store};
use crate::out::{all_pages, out};
use crate::workspace::Workspace;
use msformat::project::Project;
use msformat::session::tables::TableSpec;
use serde::Serialize;
use std::path::{Path, PathBuf};

// ================================================================== Listen

/// Eine Listenart.
#[derive(Serialize, Clone, Debug)]
pub struct ListKindInfo {
    pub id: &'static str,
    pub title: &'static str,
    /// "objekt": EWF-Listenobjekt, Zeilen folgen dem Projekt; "tabelle": Blatt aus Text und Linien (wird ersetzt)
    pub how: &'static str,
    /// Familie des Listenobjekts (Anfang von `kind`: Pge, Stk, Kle, Kab, Dev), bei Tabellen leer
    pub family: &'static str,
    /// Schlüssel in `table_pages` des Sidecars (Tabellenblätter)
    pub table_key: &'static str,
    /// kann als Blatt neu angelegt werden (`list_add_sheet` / `list_write_table`)
    pub can_create: bool,
    /// Daten für CSV und Anzeige (`list_data`)
    pub has_data: bool,
    pub description: &'static str,
}

/// Alle Listenarten.
pub fn list_kinds() -> Vec<ListKindInfo> {
    let k = |id, title, how, family, table_key, can_create, has_data, description| ListKindInfo { id, title, how, family, table_key, can_create, has_data, description };
    vec![
        k("inhalt", "Inhaltsverzeichnis", "objekt", "Pge", "", true, false, "Blätter des Projekts mit Nummer, Index, Anlage, Ort, Titel (feste Zeilen: Blattnummern)"),
        k("stueck", "Stückliste", "objekt", "Stk", "", true, true, "Artikel mit Anzahl und Bezeichnung"),
        k("klemmen", "Klemmenplan", "objekt", "Kle", "", true, true, "Klemmen mit Kabeladern und Zielen (Klemmenplan aufbauen: term.plan)"),
        k("kabel", "Kabelliste", "objekt", "Kab", "", true, true, "ein Eintrag je Kabel mit Typ und Lage"),
        k("schrank", "Schaltschrank", "objekt", "Dev", "", false, false, "Geräteliste der Schaltschrank-Ansicht (Schaltkasten-Blatt mit Gehäuse und Tragschienen)"),
        k("geraete", "Geräteliste", "tabelle", "", "devices", true, true, "ein Eintrag je Kennzeichen mit voller Kennzeichnung"),
        k("eingabe", "E/A-Liste", "tabelle", "", "io", true, true, "Datenpunkte je Steuergerät und Kanal"),
        k("bauteile", "Bauteilliste", "tabelle", "", "parts", true, true, "Bauteile je Schaltschrank mit Preis, Breite und Masse (Artikeldaten der Hersteller und Firmenliste)"),
        k("anlagen", "Anlagenliste", "csv", "", "", false, true, "Anlagen, Orte, Blätter und Funktionen (nur als CSV)"),
    ]
}

fn kind_by_id(id: &str) -> Option<ListKindInfo> {
    let q = id.trim().to_lowercase();
    let alias = match q.as_str() {
        "inhaltsverzeichnis" | "pge" => "inhalt",
        "stückliste" | "stueckliste" | "stk" | "bom" => "stueck",
        "klemmenplan" | "klemmenliste" | "kle" => "klemmen",
        "kabelliste" | "kab" => "kabel",
        "schaltschrank" | "dev" => "schrank",
        "geräteliste" | "geraeteliste" | "devices" => "geraete",
        "e/a-liste" | "ealiste" | "io" | "datenpunktliste" => "eingabe",
        "bauteilliste" | "parts" => "bauteile",
        "anlagenliste" => "anlagen",
        x => x,
    };
    list_kinds().into_iter().find(|k| k.id == alias)
}

fn family_of(kind: &str) -> &str {
    kind.trim().split('_').next().unwrap_or("")
}

/// Ein Listenobjekt auf einem Blatt.
#[derive(Serialize, Clone, Debug)]
pub struct ListObj {
    /// Index des Objekts im Blatt
    pub obj: usize,
    /// `kind` roh, z. B. `Kle_box_col_row`
    pub kind: String,
    /// erster Eintrag der Familie, den diese Liste zeigt
    pub first: usize,
    /// Zahl der Zeilen (fest, wie gedruckt)
    pub rows: usize,
    /// davon mit Inhalt
    pub filled: usize,
}

/// Ein Listenblatt.
#[derive(Serialize, Clone, Debug)]
pub struct ListSheet {
    pub page: i64,
    pub title: String,
    /// Id der Listenart (`list_kinds`), „unbekannt“ bei fremden Listen
    pub kind: String,
    pub kind_title: String,
    pub how: &'static str,
    pub lists: Vec<ListObj>,
}

/// Wie viele Einträge eine Familie braucht und wie viele Zeilen die Blätter bieten.
#[derive(Serialize, Clone, Debug)]
pub struct FamilyStat {
    pub kind: String,
    pub title: String,
    pub needed: usize,
    pub capacity: usize,
    /// alles passt
    pub fits: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct ListOverview {
    pub sheets: Vec<ListSheet>,
    pub stats: Vec<FamilyStat>,
}

/// Ergebnis „Tabellenblatt schreiben“.
#[derive(Serialize)]
pub struct TableOut {
    pub message: String,
    pub pages: Vec<i64>,
    pub rows: usize,
    pub changed: Vec<i64>,
    pub info: crate::workspace::WorkspaceInfo,
}

/// Ergebnis „Listenblatt anlegen“.
#[derive(Serialize)]
pub struct SheetOut {
    pub message: String,
    pub page: i64,
    pub changed: Vec<i64>,
    pub info: crate::workspace::WorkspaceInfo,
}

/// Daten einer Liste (Kopf, relative Spaltenbreiten, Zeilen) für Anzeige, CSV und Tabellenblatt.
#[derive(Serialize, Clone, Debug)]
pub struct ListData {
    pub kind: String,
    pub title: String,
    pub headers: Vec<String>,
    pub widths: Vec<f64>,
    pub rows: Vec<Vec<String>>,
}

fn category(kind: &str) -> usize {
    match kind.get(1..4).unwrap_or("") {
        "Ger" => 0,
        "Abb" => 1,
        "Kle" => 2,
        "Kab" => 3,
        _ => 4,
    }
}

/// Sortiert "Q2" vor "Q10".
fn natural_key(s: &str) -> (String, u64, String) {
    let letters: String = s.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let rest = &s[letters.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let tail = rest[digits.len()..].to_string();
    (letters.to_lowercase(), digits.parse().unwrap_or(0), tail)
}

/// Zeilen (Kopf zuerst) einer Liste aus `main.ewm`: Geräte, Stückliste, Klemmen, Kabel.
fn project_list_rows(p: &Project, kind: &str) -> Vec<Vec<String>> {
    struct Tag {
        txt: String,
        kind: String,
        anl: String,
        ort: String,
    }
    struct Sym {
        ken: i64,
        master: bool,
        name: String,
        typ: String,
        lage: String,
        kle: String,
        ans: String,
    }
    let mut tags: std::collections::BTreeMap<i64, Tag> = std::collections::BTreeMap::new();
    for k in p.kens() {
        tags.insert(
            msformat::project::rec_index(k),
            Tag {
                txt: k.get_str("txt").unwrap_or_default().trim().to_string(),
                kind: k.get_str("kind").unwrap_or_default(),
                anl: k.get_str("anl").unwrap_or_default().trim().to_string(),
                ort: k.get_str("ort").unwrap_or_default().trim().to_string(),
            },
        );
    }
    let syms: Vec<Sym> = p
        .symbols()
        .filter_map(|s| {
            let ken = s.get_str("ken")?.trim().parse::<i64>().ok()?;
            Some(Sym {
                ken,
                master: s.get_str("kind").map(|k| k.starts_with('M')).unwrap_or(false),
                name: s.get_str("name").unwrap_or_default(),
                typ: s.get_str("typ").unwrap_or_default().trim().to_string(),
                lage: s.get_str("lage").unwrap_or_default().trim().to_string(),
                kle: s.get_str("kle").unwrap_or_default().trim().to_string(),
                ans: s.get_str("ans").unwrap_or_default().trim().to_string(),
            })
        })
        .collect();
    let label = |t: &Tag| if t.txt.is_empty() { String::new() } else { format!("-{}", t.txt) };
    let mut rows: Vec<Vec<String>> = Vec::new();
    match kind {
        "geraete" | "kabel" => {
            let want_cables = kind == "kabel";
            rows.push(["Kennzeichen", "Anlage", "Ort", "Benennung", "Artikel", "Lage", "Symbole"].into_iter().map(String::from).collect());
            for (id, t) in &tags {
                let c = category(&t.kind);
                if (c == 3) != want_cables || c == 2 {
                    continue;
                }
                let own: Vec<&Sym> = syms.iter().filter(|s| s.ken == *id).collect();
                if own.is_empty() {
                    continue;
                }
                let m = own.iter().find(|s| s.master).unwrap_or(&own[0]);
                let lagen: Vec<&str> = own.iter().map(|s| s.lage.as_str()).collect();
                rows.push(vec![label(t), t.anl.clone(), t.ort.clone(), m.name.clone(), m.typ.clone(), lagen.join(", "), own.len().to_string()]);
            }
        }
        "stueck" => {
            rows.push(["Artikel", "Anzahl", "Benennung", "Kennzeichen"].into_iter().map(String::from).collect());
            let mut by_typ: std::collections::BTreeMap<String, (usize, String, Vec<String>)> = std::collections::BTreeMap::new();
            for s in syms.iter().filter(|s| s.master && !s.typ.is_empty()) {
                let e = by_typ.entry(s.typ.clone()).or_insert((0, s.name.clone(), Vec::new()));
                e.0 += 1;
                if let Some(t) = tags.get(&s.ken) {
                    let l = label(t);
                    if !l.is_empty() && !e.2.contains(&l) {
                        e.2.push(l);
                    }
                }
            }
            for (typ, (n, name, tags)) in by_typ {
                rows.push(vec![typ, n.to_string(), name, tags.join(", ")]);
            }
        }
        _ => {
            rows.push(["Klemmleiste", "Anlage", "Ort", "Klemme", "Anschluss", "Artikel", "Benennung", "Lage"].into_iter().map(String::from).collect());
            let mut list: Vec<(&Tag, &Sym)> = syms.iter().filter_map(|s| tags.get(&s.ken).filter(|t| category(&t.kind) == 2).map(|t| (t, s))).collect();
            list.sort_by(|a, b| natural_key(&a.0.txt).cmp(&natural_key(&b.0.txt)).then_with(|| natural_key(&a.1.kle).cmp(&natural_key(&b.1.kle))));
            for (t, s) in list {
                rows.push(vec![label(t), t.anl.clone(), t.ort.clone(), s.kle.clone(), s.ans.clone(), s.typ.clone(), s.name.clone(), s.lage.clone()]);
            }
        }
    }
    rows
}

/// Wie viele Einträge eine Familie im Projekt hat (gleiche Regeln wie `refresh_lists`).
fn entries_needed(s: &msformat::session::Session, family: &str) -> Option<usize> {
    let p = s.project()?;
    Some(match family {
        "Pge" => p.pages.len(),
        "Stk" => p.main.section("TYPES").map(|t| t.records().filter(|r| r.get_str("cnt").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0) > 0).count()).unwrap_or(0),
        "Kle" => p.main.section("KLEMMEN").map(|t| t.records().count()).unwrap_or(0),
        "Kab" => {
            let mut keys: std::collections::BTreeSet<String> = Default::default();
            for r in p.symbols().filter(|r| r.get_str("kind").map(|k| k.trim().starts_with("MKab")).unwrap_or(false)) {
                keys.insert(r.get_str("ken").unwrap_or_else(|| format!("sym{}", msformat::project::rec_index(r))));
            }
            keys.len()
        }
        _ => return None,
    })
}

impl Workspace {
    /// Alle Listenblätter des Schemas (Listenobjekte und von uns geschriebene Tabellenblätter) und ob die Zeilen reichen.
    pub fn list_overview(&self) -> ListOverview {
        let Some(s) = self.session.as_ref() else { return ListOverview { sheets: vec![], stats: vec![] } };
        let kinds = list_kinds();
        let mut sheets: Vec<ListSheet> = Vec::new();
        for (num, title) in s.page_list() {
            let Some(doc) = s.doc(num) else { continue };
            let mut lists: Vec<ListObj> = Vec::new();
            for (i, o) in doc.objects.iter().enumerate().filter(|(_, o)| o.raw_kind() == "List") {
                let rows: Vec<i64> = o.rec.lines.iter().filter(|l| l.key() == b"row").map(|l| l.value_str().trim().parse().unwrap_or(0)).collect();
                lists.push(ListObj {
                    obj: i,
                    kind: o.raw_get("kind").unwrap_or_default().trim().to_string(),
                    first: o.raw_int("first").unwrap_or(1).max(1) as usize,
                    rows: rows.len(),
                    filled: rows.iter().filter(|r| **r != 0).count(),
                });
            }
            let has_work = doc.objects.iter().any(|o| o.raw_kind() == "Work");
            if lists.is_empty() && !has_work {
                continue;
            }
            let fam = lists.first().map(|l| family_of(&l.kind).to_string()).unwrap_or_else(|| "Dev".into());
            let k = kinds.iter().find(|k| k.how == "objekt" && k.family == fam);
            sheets.push(ListSheet { page: num, title, kind: k.map(|k| k.id).unwrap_or("unbekannt").to_string(), kind_title: k.map(|k| k.title).unwrap_or("Liste").to_string(), how: "objekt", lists });
        }
        if let Some(kp) = &self.kp {
            for (key, pages) in &kp.table_pages {
                let Some(k) = kinds.iter().find(|k| k.table_key == key) else { continue };
                for p in pages {
                    if let Some((_, title)) = s.page_list().into_iter().find(|x| x.0 == *p) {
                        sheets.push(ListSheet { page: *p, title, kind: k.id.to_string(), kind_title: k.title.to_string(), how: "tabelle", lists: vec![] });
                    }
                }
            }
        }
        sheets.sort_by_key(|s| s.page);
        let mut stats = Vec::new();
        for k in kinds.iter().filter(|k| k.how == "objekt") {
            let capacity: usize = sheets.iter().filter(|s| s.kind == k.id).flat_map(|s| &s.lists).map(|l| l.rows).sum();
            let present = sheets.iter().any(|s| s.kind == k.id);
            if let Some(needed) = entries_needed(s, k.family) {
                if present || needed > 0 {
                    stats.push(FamilyStat { kind: k.id.to_string(), title: k.title.to_string(), needed, capacity, fits: capacity >= needed });
                }
            }
        }
        ListOverview { sheets, stats }
    }

    /// Daten einer Liste: `geraete`, `stueck`, `klemmen`, `kabel`, `anlagen`, `eingabe` (E/A-Liste). Kopf zuerst
    /// in `headers`, Zeilen ohne Kopf.
    pub fn list_data(&mut self, kind: &str) -> Result<ListData, String> {
        let k = kind_by_id(kind).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht."))?;
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listen gibt es nur für Projekte (.ewf).".into());
        }
        let data = |rows: Vec<Vec<String>>, widths: Vec<f64>| {
            let mut it = rows.into_iter();
            let headers = it.next().unwrap_or_default();
            ListData { kind: k.id.to_string(), title: k.title.to_string(), headers, widths, rows: it.collect() }
        };
        match k.id {
            "geraete" | "stueck" | "klemmen" | "kabel" => {
                let rows = project_list_rows(self.session.as_ref().and_then(|s| s.project()).expect("Projekt offen: weiter oben in dieser Funktion geprüft"), k.id);
                let n = rows.first().map(|r| r.len()).unwrap_or(0);
                Ok(data(rows, vec![1.0; n]))
            }
            "anlagen" => {
                let s = self.session.as_ref().expect("Projekt offen: weiter oben in dieser Funktion geprüft");
                let names = self.kp.as_ref().map(|k| k.anlagen.clone()).unwrap_or_default();
                let mut rows: Vec<Vec<String>> = vec![["Anlage", "Bezeichnung", "Ort", "Blatt", "Blatttitel", "Spalte", "Funktion / Aggregat"].iter().map(|x| x.to_string()).collect()];
                for g in s.page_groups() {
                    for (n, t) in &g.pages {
                        let fns = s.page_functions(*n);
                        let base = vec![g.anl.clone(), names.get(&g.anl).cloned().unwrap_or_default(), g.ort.clone(), n.to_string(), t.clone()];
                        if fns.is_empty() {
                            rows.push([base.clone(), vec![String::new(), String::new()]].concat());
                        }
                        for f in fns {
                            rows.push([base.clone(), vec![f.column.to_string(), f.title]].concat());
                        }
                    }
                }
                Ok(data(rows, vec![1.0; 7]))
            }
            "eingabe" => {
                let rows: Vec<Vec<String>> = self
                    .io_rows()
                    .into_iter()
                    .map(|p| {
                        vec![
                            p.anl.clone(),
                            p.aggregate.clone(),
                            p.code.clone(),
                            p.function.to_string(),
                            self.designation(&p.anl, "", &p.device),
                            format!("{} {}", p.channel, p.controller),
                            p.page.to_string(),
                        ]
                    })
                    .collect();
                let mut all = vec![["Anlage", "Aggregat", "Datenpunkt", "Funktion", "Gerät", "Kanal", "Blatt"].iter().map(|s| s.to_string()).collect()];
                all.extend(rows);
                Ok(data(all, vec![1.5, 3.0, 1.5, 2.0, 3.0, 3.0, 1.0]))
            }
            "bauteile" => self.eval_data("bauteile", &crate::docs::articles::ArtSources::default()),
            _ => Err(format!("Für „{}“ gibt es keine Daten (Listenobjekt: die Zeilen folgen dem Projekt).", k.title)),
        }
    }

    /// Kennzeichen mit voller Kennzeichnung (==Funktion =Anlage ++Ort +Ort -Gerät) aus dem Anlagenmodell.
    fn designation(&self, anl: &str, ort: &str, tag: &str) -> String {
        match &self.kp {
            Some(k) => k.full_designation(anl, ort, tag),
            None => msproject::kproject::KProject::default().full_designation(anl, ort, tag),
        }
    }

    /// Liste als CSV schreiben (Semikolon, UTF-8 mit BOM, Excel-tauglich). Liefert die Zahl der Datenzeilen.
    pub fn list_export_csv(&mut self, kind: &str, to: &Path) -> Result<usize, String> {
        let d = self.list_data(kind)?;
        let mut text = String::from("\u{feff}");
        for r in std::iter::once(&d.headers).chain(d.rows.iter()) {
            text.push_str(&r.iter().map(|c| msformat::pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
            text.push_str("\r\n");
        }
        std::fs::write(to, text).map_err(|e| format!("{}: {e}", to.display()))?;
        Ok(d.rows.len())
    }

    /// Tabelle für ein Tabellenblatt: `geraete` (Kennzeichen mit voller Kennzeichnung, Benennung, Artikel, Lage) oder
    /// `eingabe` (E/A-Liste).
    pub fn list_table_spec(&mut self, kind: &str) -> Result<TableSpec, String> {
        let k = kind_by_id(kind).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht."))?;
        match k.id {
            "geraete" => {
                let d = self.list_data("geraete")?;
                let rows: Vec<Vec<String>> = d.rows.iter().map(|r| vec![self.designation(&r[1], &r[2], &r[0]), r[3].clone(), r[4].clone(), r[5].clone()]).collect();
                Ok(TableSpec { title: "Geräteliste".into(), headers: ["Kennzeichen", "Benennung", "Artikel", "Lage"].iter().map(|s| s.to_string()).collect(), widths: vec![3.0, 4.0, 2.5, 1.5], rows })
            }
            "eingabe" => {
                let d = self.list_data("eingabe")?;
                if d.rows.is_empty() {
                    return Err("Keine Datenpunkte gefunden. Steuergeräte (DDC/SPS) müssen im Projekt benannt sein.".into());
                }
                Ok(TableSpec { title: "E/A-Liste".into(), headers: d.headers, widths: d.widths, rows: d.rows })
            }
            "bauteile" => self.parts_table_spec(&crate::docs::articles::ArtSources::default()),
            _ => Err(format!("„{}“ ist kein Tabellenblatt, das der Kern selbst füllt (Zeilen mit list_write_table übergeben).", k.title)),
        }
    }

    /// Tabellenblatt schreiben oder ersetzen: die Blätter der letzten Ausführung (`table_pages[key]`) werden
    /// wiederverwendet, überzählige entfernt, neue hinter dem letzten Blatt angelegt. `key`: `devices`, `io`, `parts`.
    /// Ein Rückgängig-Schritt; die Blattnummern kommen in den Sidecar.
    pub fn list_write_table(&mut self, key: &str, spec: &TableSpec) -> Result<TableOut, String> {
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listenblätter gibt es nur in Projekten (.ewf).".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let form = self.default_form().ok_or("Kein Formular gefunden (Ordner „Formulare“ neben den Symbolen).")?;
        let existing = self.kp.as_ref().and_then(|k| k.table_pages.get(key).cloned()).unwrap_or_default();
        let first = self.next_page_num();
        // Gibt es noch kein Anlagenmodell, entsteht es jetzt aus den Vorgaben, BEVOR der Schritt seinen Stand merkt: sonst
        // hielte der Schritt leere Blattarten/Anlagen/Kennzeichenprofile fest, und Rückgängig leerte die Vorgaben des neuen Modells.
        let kp_was_none = self.kp.is_none();
        let sidecar_file = self.path.as_ref().map(|p| msproject::kproject::sidecar_path(p));
        let sidecar_existed = sidecar_file.as_ref().map(|p| p.exists()).unwrap_or(false);
        if kp_was_none {
            crate::docs::projdata::ensure_kp(self);
        }
        self.checkpoint();
        // die Blattnummern der Listenblätter (`table_pages`) gehören zum Schritt
        self.mark_side();
        match self.session.as_mut().expect("Projekt offen: weiter oben in dieser Funktion geprüft").write_table_pages(first, &existing, spec, &form) {
            Ok(pages) => {
                self.touch_all();
                if let Some(kp) = self.kp.as_mut() {
                    kp.table_pages.insert(key.to_string(), pages.clone());
                }
                // Die Blätter sind geschrieben: schlägt nur die Projektdatei fehl, ist das eine Warnung, kein Misserfolg
                // (der Schritt bleibt, Rückgängig nimmt Blätter und Eintrag zusammen zurück)
                let warn = match sidecar_save(self) {
                    Ok(()) => String::new(),
                    Err(e) => format!(" Warnung: {e}. Die Blätter sind geschrieben, die Blattnummern fehlen noch in der Projektdatei – erneut ausführen schreibt sie nach."),
                };
                let list = pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
                let message = format!("{} auf Blatt {list} geschrieben ({} Zeilen). Erneut ausführen ersetzt das Blatt.{warn}", spec.title, spec.rows.len());
                Ok(TableOut { message, rows: spec.rows.len(), changed: all_pages(self), pages, info: self.info() })
            }
            Err(e) => {
                self.rollback();
                // das nur für diesen Versuch angelegte Anlagenmodell wieder wegnehmen (samt Datei, die der Rollback schrieb)
                if kp_was_none {
                    self.kp = None;
                    if !sidecar_existed {
                        if let Some(p) = &sidecar_file {
                            let _ = std::fs::remove_file(p);
                        }
                    }
                }
                Err(format!("Blatt konnte nicht geschrieben werden: {e}"))
            }
        }
    }

    /// Geräteliste oder E/A-Liste als Tabellenblatt schreiben (`geraete`, `eingabe`).
    pub fn list_write(&mut self, kind: &str) -> Result<TableOut, String> {
        let k = kind_by_id(kind).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht."))?;
        let spec = self.list_table_spec(k.id)?;
        self.list_write_table(k.table_key, &spec)
    }

    /// Mögliche Vorlagen für ein Listenblatt der Familie: das offene Projekt (auf der Platte), Projekte im Firmenordner,
    /// das Beispielprojekt neben der Bibliothek.
    pub fn list_templates(&self, family: &str) -> Vec<PathBuf> {
        let mut cands: Vec<PathBuf> = Vec::new();
        if let Some(p) = &self.path {
            cands.push(p.clone());
        }
        if let Ok(rd) = std::fs::read_dir(crate::docs::projdata::company_dir()) {
            let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.extension().map(|e| e.eq_ignore_ascii_case("ewf")).unwrap_or(false)).collect();
            v.sort();
            cands.extend(v);
        }
        if let Some(lib) = crate::base::symbols::library_paths().first() {
            for anc in lib.ancestors().take(3) {
                let pkg = anc.join("MacSchema_Package");
                for a in std::fs::read_dir(&pkg).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
                    for b in std::fs::read_dir(&a).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
                        for c in std::fs::read_dir(&b).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
                            let f = c.join("Schema_A3.ewf");
                            if f.is_dir() {
                                cands.push(f);
                            }
                        }
                    }
                }
            }
        }
        cands.into_iter().filter(|c| template_page(c, family).is_some()).collect()
    }

    /// Listenblatt einer Art neu anlegen (`inhalt`, `stueck`, `klemmen`, `kabel`): die Seite mit dem Listenobjekt kommt
    /// aus einem Projekt (`template`; Vorgabe: das erste aus `list_templates`). Hat das Projekt schon Blätter dieser
    /// Art, zeigt die neue Liste die nächsten Einträge (`first` hinter den vorhandenen Zeilen). Danach werden die Zeilen
    /// neu aufgebaut. `num`: Blattnummer (Vorgabe: nächste freie), `title`: Titel (Vorgabe: der der Vorlage). Ein
    /// Rückgängig-Schritt.
    pub fn list_add_sheet(&mut self, kind: &str, num: Option<i64>, title: Option<&str>, template: Option<&Path>) -> Result<SheetOut, String> {
        let k = kind_by_id(kind).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht."))?;
        if k.how != "objekt" || !k.can_create {
            return Err(match k.id {
                "schrank" => "Die Schaltschrank-Ansicht legt „Schaltschrank-Ansicht anlegen“ an (braucht Ort und Gehäuse), nicht ein Listenblatt.".to_string(),
                _ => format!("„{}“ ist kein Listenobjekt; Tabellenblätter schreibt list_write.", k.title),
            });
        }
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listenblätter gibt es nur in Projekten (.ewf).".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let (src, src_page, tpl_title) = match template {
            Some(t) => {
                let (n, tt) = template_page(t, k.family).ok_or_else(|| format!("{} enthält kein Blatt mit einer {}.", t.display(), k.title))?;
                (t.to_path_buf(), n, tt)
            }
            None => {
                let t = self.list_templates(k.family).into_iter().next().ok_or_else(|| format!("Keine Vorlage mit einer {} gefunden (Projekt mit einem solchen Blatt angeben).", k.title))?;
                // die Vorlage wird erneut gelesen: zwischen Suchen und Öffnen kann sie sich geändert haben
                let (n, tt) = template_page(&t, k.family).ok_or_else(|| format!("{} enthält kein Blatt mit einer {} mehr.", t.display(), k.title))?;
                (t, n, tt)
            }
        };
        // Zahl der Zeilen der vorhandenen Listen dieser Art: die neue beginnt dahinter
        let ov = self.list_overview();
        let taken: usize = ov.sheets.iter().filter(|s| s.kind == k.id).flat_map(|s| &s.lists).map(|l| l.first + l.rows - 1).max().unwrap_or(0);
        let num = match num {
            Some(n) => n,
            None => self.next_page_num(),
        };
        let title = title.map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).unwrap_or(tpl_title);
        let family = k.family;
        self.checkpoint();
        let r: Result<(), String> = (|| {
            let s = self.session.as_mut().expect("Projekt offen: weiter oben in dieser Funktion geprüft");
            s.insert_page_from(num, &src, Some(src_page), &title).map_err(|e| e.to_string())?;
            if taken > 0 {
                s.ensure_loaded(num).map_err(|e| e.to_string())?;
                let doc = s.doc_mut(num).ok_or("Blatt nicht geladen")?;
                let mut next = taken + 1;
                for o in doc.objects.iter_mut().filter(|o| o.raw_kind() == "List" && family_of(&o.raw_get("kind").unwrap_or_default()) == family) {
                    let rows = o.rec.lines.iter().filter(|l| l.key() == b"row").count();
                    o.rec.set("first", &next.to_string());
                    next += rows;
                }
            }
            s.refresh_lists().map_err(|e| e.to_string())?;
            Ok(())
        })();
        match r {
            Ok(()) => {
                self.touch_all();
                self.selection.clear();
                let first = if taken > 0 { format!(", beginnt bei Eintrag {}", taken + 1) } else { String::new() };
                Ok(SheetOut { message: format!("{} als Blatt {num} angelegt{first}.", k.title), page: num, changed: all_pages(self), info: self.info() })
            }
            Err(e) => {
                self.rollback();
                Err(format!("Nicht möglich: {e}"))
            }
        }
    }

    /// Zeilen aller Listenobjekte neu aufbauen (Stückliste, Klemmenplan, Kabelliste folgen dem Projekt) und melden, ob
    /// die Zeilen reichen. Ändert sich nichts, bleibt kein Rückgängig-Schritt.
    pub fn list_rebuild(&mut self) -> Result<(usize, ListOverview), String> {
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listen gibt es nur in Projekten (.ewf).".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        self.checkpoint();
        match self.session.as_mut().expect("Projekt offen: weiter oben in dieser Funktion geprüft").refresh_lists() {
            Ok(0) => {
                self.drop_checkpoint();
                Ok((0, self.list_overview()))
            }
            Ok(n) => {
                self.touch_all();
                Ok((n, self.list_overview()))
            }
            Err(e) => {
                self.rollback();
                Err(format!("Listen konnten nicht aufgebaut werden: {e}"))
            }
        }
    }
}

/// Erste Seite eines Projekts mit einem Listenobjekt der Familie: Blattnummer und Titel.
fn template_page(project: &Path, family: &str) -> Option<(i64, String)> {
    if !project.is_dir() || !project.join("main.ewm").is_file() {
        return None;
    }
    let p = Project::open(project).ok()?;
    for info in &p.pages {
        let Ok(doc) = p.load_page(info.num) else { continue };
        if doc.objects.iter().any(|o| o.raw_kind() == "List" && family_of(&o.raw_get("kind").unwrap_or_default()) == family) {
            return Some((info.num, info.txt.trim().to_string()));
        }
    }
    None
}

/// Listen als Befehl (Befehlszeile, KI; kein Menüband-Befehl). `arg`: ohne Argument die Listenblätter und ob die Zeilen
/// reichen; `aufbauen` (Zeilen der Listenobjekte neu); `neu=<Art>` (Listenblatt anlegen: `inhalt`, `stueck`, `klemmen`,
/// `kabel`; dazu `blatt=<Nr>;titel=<Text>;vorlage=<Projekt>`); `schreiben=<Art>` (Tabellenblatt `geraete` oder
/// `eingabe`); `csv=<Art>;ziel=<Datei>` (Liste als CSV).
pub fn lists(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    // Aufrufe der KI: Vorlage und Ziel der CSV nur in den erlaubten Ordnern
    if crate::docs::projdata::ai_origin() {
        for (k, p) in &args {
            if ["vorlage", "template", "ziel", "datei"].contains(&k.as_str()) && !p.trim().is_empty() {
                if let Err(e) = crate::docs::projdata::path_allowed(w, Path::new(p.trim())) {
                    return out(w, false, e, vec![]);
                }
            }
        }
    }
    let bare = args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.to_lowercase()).unwrap_or_default();
    if let Some(kind) = get(&args, &["neu", "anlegen"]) {
        let num = match get(&args, &["blatt", "nr", "num"]).map(|v| v.parse::<i64>()) {
            Some(Ok(n)) => Some(n),
            Some(Err(_)) => return out(w, false, "Blatt: eine Zahl.", vec![]),
            None => None,
        };
        let tpl = get(&args, &["vorlage", "template"]).map(PathBuf::from);
        let r = w.list_add_sheet(kind, num, get(&args, &["titel", "title"]), tpl.as_deref());
        return match r {
            Ok(o) => out(w, true, o.message, o.changed),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    if let Some(kind) = get(&args, &["schreiben", "tabelle"]) {
        return match w.list_write(kind) {
            Ok(o) => out(w, true, o.message, o.changed),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    if let Some(kind) = get(&args, &["csv"]) {
        let Some(to) = get(&args, &["ziel", "datei"]) else { return out(w, false, "Für die CSV fehlt „ziel=<Datei>“.", vec![]) };
        return match w.list_export_csv(kind, Path::new(to)) {
            Ok(n) => out(w, true, format!("{n} Zeilen → {to}"), vec![]),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    if bare == "aufbauen" || bare == "neuaufbau" {
        return match w.list_rebuild() {
            Ok((0, ov)) => out(w, true, format!("Listen sind schon aktuell.{}", overflow_note(&ov)), vec![]),
            Ok((n, ov)) => {
                let ch = all_pages(w);
                out(w, true, format!("{n} Listen neu aufgebaut.{}", overflow_note(&ov)), ch)
            }
            Err(e) => out(w, false, e, vec![]),
        };
    }
    let ov = w.list_overview();
    if ov.sheets.is_empty() {
        return out(w, true, "Keine Listenblätter im Projekt.", vec![]);
    }
    let sheets: Vec<String> = ov.sheets.iter().map(|s| format!("{} (Blatt {})", s.kind_title, s.page)).collect();
    out(w, true, format!("Listenblätter: {}.{}", sheets.join(", "), overflow_note(&ov)), vec![])
}

fn overflow_note(ov: &ListOverview) -> String {
    let bad: Vec<String> = ov.stats.iter().filter(|s| !s.fits).map(|s| format!("{}: {} Einträge, {} Zeilen", s.title, s.needed, s.capacity)).collect();
    if bad.is_empty() {
        String::new()
    } else {
        format!(" Zu wenig Zeilen – {}; ein weiteres Listenblatt anlegen.", bad.join("; "))
    }
}
