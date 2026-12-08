//! Listen als Tabellen zum Bearbeiten (Plan `docs/symbolbibliothek-plan.md`, S5): Geräteliste, Stückliste, Klemmenplan,
//! Kabelliste mit dem Verweis jeder Zeile auf ihre Geräte. Eine Liste ist eine Sicht auf das Projekt: eine Änderung in
//! der Tabelle ruft dieselbe Kernfunktion wie die Eigenschaften im Blatt (`set_object_text`, `type_apply`), und die
//! Listenblätter folgen (`refresh_lists`). Dazu: fehlende Listenblätter ergänzen, Excel-Ausgabe, Reihenfolge des
//! Klemmenplans.
//!
//! Die Zellen des Klemmenplans kommen aus derselben Quelle wie das Listenblatt (`msformat::lists::ProjectLists`): Tabelle
//! und Blatt zeigen dasselbe.

use crate::docs::articles::ArtSources;
use crate::docs::lists::{ListData, SheetOut};
use crate::out::all_pages;
use crate::workspace::Workspace;
use kxmodel::{Class, Devices, Field, PlacementId, Role};
use msformat::lists::{ListSource, ProjectLists};
use msformat::session::listrows::{terminal_entries, terminal_placement, TerminalOrder};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Wohin eine Zeile zeigt: ihre Geräte (Sym-Nummern, das Hauptgerät zuerst) und das Blatt des ersten.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct RowRef {
    pub syms: Vec<PlacementId>,
    pub page: i64,
}

/// Was sich in einer Spalte bearbeiten lässt.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListField {
    /// Artikeltyp (`sTyp`, Stückliste)
    Typ,
    /// Bezeichnung (`sBez`)
    Bezeichnung,
    /// Klemmennummer (Anschluss der Klemme)
    Klemme,
}

impl ListField {
    fn label(self) -> &'static str {
        match self {
            ListField::Typ => "Artikel",
            ListField::Bezeichnung => "Bezeichnung",
            ListField::Klemme => "Klemmennummer",
        }
    }
}

/// Blattnummer einer Darstellung (0, wenn das Verzeichnis sie nicht kennt).
fn sym_page(devs: &Devices, sym: PlacementId) -> i64 {
    devs.placement(sym).map(|p| p.page).unwrap_or(0)
}

fn row_ref(devs: &Devices, syms: Vec<PlacementId>) -> RowRef {
    let page = syms.first().map(|s| sym_page(devs, *s)).unwrap_or(0);
    RowRef { syms, page }
}

fn label(txt: &str) -> String {
    if txt.is_empty() {
        String::new()
    } else {
        format!("-{txt}")
    }
}

impl Workspace {
    /// Bezeichnung (`sBez`) je Gerät aus den Modellen der Blätter.
    fn descriptions(&self) -> HashMap<PlacementId, String> {
        let mut out = HashMap::new();
        let Some(s) = self.session.as_ref() else { return out };
        for (num, _) in s.page_list() {
            let Some(m) = s.model(num) else { continue };
            for d in &m.devices {
                if let (Some(id), Some(t)) = (d.placement, d.text(&Field::Desc)) {
                    let t = t.text.trim().replace('\n', " ");
                    if !t.is_empty() {
                        out.insert(id, t);
                    }
                }
            }
        }
        out
    }

    /// Tabelle einer Liste mit Verweisen: `geraete`, `kabel`, `stueck`, `klemmen`.
    pub(crate) fn list_table(&self, kind: &str, title: &str) -> Option<ListData> {
        let s = self.session.as_ref()?;
        let p = s.project()?;
        let devs = s.devices();
        let h = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut refs: Vec<RowRef> = Vec::new();
        let (headers, edit): (Vec<String>, Vec<Option<ListField>>) = match kind {
            "geraete" | "kabel" => {
                let want_cables = kind == "kabel";
                let bez = self.descriptions();
                for d in devs.devices() {
                    // Klemmen haben ihren eigenen Plan, Kabel ihre eigene Liste
                    if (d.class == Class::Cable) != want_cables || d.class == Class::Terminal {
                        continue;
                    }
                    let list: Vec<&kxmodel::PlacementInfo> = d.placements.iter().filter_map(|x| devs.placement(*x)).collect();
                    let Some(first) = list.first() else { continue };
                    let m = list.iter().find(|x| x.role == Role::Main).unwrap_or(first);
                    let mut ids: Vec<PlacementId> = list.iter().map(|x| x.id).filter(|i| *i != m.id).collect();
                    ids.insert(0, m.id);
                    let lagen: Vec<&str> = list.iter().map(|x| x.location.as_str()).filter(|l| !l.is_empty()).collect();
                    let desc = ids.iter().find_map(|i| bez.get(i).cloned()).unwrap_or_default();
                    rows.push(vec![label(&d.tag), d.plant.clone(), d.place.clone(), desc, m.article.clone(), lagen.join(", "), m.name.clone(), list.len().to_string()]);
                    refs.push(row_ref(&devs, ids));
                }
                (
                    h(&["Kennzeichen", "Anlage", "Ort", "Bezeichnung", "Artikel", "Lage", "Symbol", "Teile"]),
                    vec![None, None, None, Some(ListField::Bezeichnung), Some(ListField::Typ), None, None, None],
                )
            }
            "stueck" => {
                let mut by_typ: BTreeMap<String, (String, Vec<PlacementId>, Vec<String>)> = BTreeMap::new();
                for x in devs.placements().iter().filter(|x| x.role == Role::Main && !x.article.is_empty()) {
                    let e = by_typ.entry(x.article.clone()).or_insert((x.name.clone(), Vec::new(), Vec::new()));
                    e.1.push(x.id);
                    if let Some(d) = x.device.and_then(|k| devs.device(k)) {
                        let l = label(&d.tag);
                        if !l.is_empty() && !e.2.contains(&l) {
                            e.2.push(l);
                        }
                    }
                }
                for (typ, (name, ids, tags)) in by_typ {
                    rows.push(vec![typ, ids.len().to_string(), name, tags.join(", ")]);
                    refs.push(row_ref(&devs, ids));
                }
                (h(&["Artikel", "Anzahl", "Benennung", "Kennzeichen"]), vec![Some(ListField::Typ), None, None, None])
            }
            "klemmen" => {
                let lists = ProjectLists::new(p, &[]);
                let cols = ["kle_ken", "kle_ans", "kle_typ", "int_ken", "int_ans", "ext_ken", "ext_ans", "kab_ken", "kab_ans", "kle_lge"];
                // Folgeklemmen ohne eigenes Kennzeichen zeigen die Leiste der Klemme davor (im Blatt bleibt die Zelle leer
                // wie bei EWF): so lassen sie sich nach Leiste wählen
                let mut strip = String::new();
                for i in terminal_entries(p, s.terminal_order) {
                    let mut row: Vec<String> = cols.iter().map(|c| lists.cell("Kle_box", i, c).unwrap_or_default()).collect();
                    if row[0].is_empty() {
                        row[0].clone_from(&strip);
                    } else {
                        strip.clone_from(&row[0]);
                    }
                    rows.push(row);
                    refs.push(row_ref(&devs, terminal_placement(p, i).into_iter().collect()));
                }
                (
                    h(&["Leiste", "Klemme", "Typ", "Ziel innen", "Anschluss", "Ziel aussen", "Anschluss", "Kabel", "Ader", "Lage"]),
                    vec![None, Some(ListField::Klemme), Some(ListField::Typ), None, None, None, None, None, None, None],
                )
            }
            _ => return None,
        };
        let n = headers.len();
        Some(ListData { kind: kind.to_string(), title: title.to_string(), headers, widths: vec![1.0; n], rows, refs, edit })
    }

    /// Einen Wert in Zeilen einer Liste setzen: für jedes Gerät dieselbe Kernfunktion wie in den Eigenschaften, alles
    /// in einem Rückgängig-Schritt; danach folgen die Listenblätter. Liefert die Meldung.
    pub fn list_set(&mut self, field: ListField, syms: &[PlacementId], value: &str) -> Result<String, String> {
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listen gibt es nur in Projekten (.ewf).".into());
        }
        // die KI ändert Listen in ihrem Vorschlag (`ai_command`), der Nutzer erst nach dem Übernehmen
        if self.proposal_open() && !self.ai_command {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let value = value.trim();
        if field == ListField::Klemme && value.is_empty() {
            return Err("Eine Klemmennummer darf nicht leer sein.".into());
        }
        // Gerät je Sym: Blatt und die Objekte, die das Feld tragen
        let mut todo: Vec<(kxmodel::PlacementId, i64, kxmodel::ElementId, Option<kxmodel::ElementId>)> = Vec::new();
        let mut missing = 0usize;
        {
            let s = self.session.as_ref().expect("Projekt offen: oben geprüft");
            let devs = s.devices();
            for &id in syms {
                let page = sym_page(&devs, id);
                let dev = s.model(page).and_then(|m| m.devices.iter().find(|d| d.placement == Some(id)).cloned());
                let Some(d) = dev else {
                    missing += 1;
                    continue;
                };
                let target = match field {
                    ListField::Typ => d.text(&Field::Type).map(|t| t.id),
                    ListField::Bezeichnung => d.text(&Field::Desc).map(|t| t.id),
                    ListField::Klemme => d.pins.first().map(|p| p.id),
                };
                // ohne Klemmennummer gibt es nichts zu setzen; eine fehlende Bezeichnung bekommt ihr Feld (unten)
                if target.is_none() && field == ListField::Klemme {
                    missing += 1;
                    continue;
                }
                todo.push((id, page, d.id, target));
            }
        }
        if todo.is_empty() {
            return Err(format!("{}: kein Gerät mit diesem Feld gefunden.", field.label()));
        }
        self.checkpoint();
        let src = ArtSources::default();
        for (id, page, first, target) in &todo {
            match (field, target) {
                // der Typ wie im Feld „Artikel“ der Eigenschaften (auch ohne sichtbares Typfeld)
                (ListField::Typ, _) => {
                    self.type_apply(*page, *id, *first, value, &src);
                }
                // Bezeichnung und Klemmennummer wie ein Text im Blatt (die Klemmennummer geht in die Projektdaten mit)
                (_, Some(obj)) => {
                    if let Some(s) = self.session.as_mut() {
                        s.set_object_text(*page, *obj, value);
                    }
                }
                // das Symbol bringt kein Feld „Bezeichnung“ mit: eines unter das Kennzeichen setzen
                (ListField::Bezeichnung, None) if !value.is_empty() => {
                    if let Some(s) = self.session.as_mut() {
                        s.add_device_field(*id, &Field::Desc, value);
                    }
                }
                (_, None) => {}
            }
        }
        if let Some(s) = self.session.as_mut() {
            let _ = s.refresh_lists();
        }
        self.touch_all();
        let skipped = if missing > 0 { format!(" {missing} ohne dieses Feld übersprungen.") } else { String::new() };
        Ok(format!("{} bei {} Geräten auf „{value}“ gesetzt.{skipped}", field.label(), todo.len()))
    }

    /// Listenblätter anhängen, bis die Zeilen für alle Einträge reichen (Stückliste, Klemmenplan, Kabelliste); `kind`
    /// leer: alle Arten, die schon ein Blatt haben. Ein Rückgängig-Schritt je neues Blatt.
    pub fn list_fill(&mut self, kind: Option<&str>) -> Result<SheetOut, String> {
        let mut added: Vec<i64> = Vec::new();
        for _ in 0..50 {
            let ov = self.list_overview();
            let Some(st) = ov.stats.iter().find(|s| !s.fits && s.kind != "inhalt" && kind.map(|k| k == s.kind).unwrap_or_else(|| ov.sheets.iter().any(|x| x.kind == s.kind))) else { break };
            let k = st.kind.clone();
            let before = st.capacity;
            // dasselbe Aussehen wie das letzte Blatt dieser Art: es dient als Vorlage, wenn das Projekt gespeichert ist
            let r = self.list_add_sheet(&k, None, None, None)?;
            added.push(r.page);
            let after = self.list_overview().stats.iter().find(|s| s.kind == k).map(|s| s.capacity).unwrap_or(0);
            if after <= before {
                break;
            }
        }
        if added.is_empty() {
            return Ok(SheetOut { message: "Die Listenblätter reichen schon.".into(), page: 0, changed: vec![], info: self.info() });
        }
        let pages = added.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
        Ok(SheetOut { message: format!("Listenblatt {pages} ergänzt."), page: added[0], changed: all_pages(self), info: self.info() })
    }

    /// Listen als Excel-Datei: jede Art ein Arbeitsblatt. Liefert die Zahl der Datenzeilen.
    pub fn list_export_xlsx(&mut self, kinds: &[String], to: &Path) -> Result<usize, String> {
        let mut sheets = Vec::new();
        let mut n = 0;
        for k in kinds {
            let d = self.table_data(k)?;
            n += d.rows.len();
            let mut rows = vec![d.headers.clone()];
            rows.extend(d.rows);
            sheets.push(mscatalog::xlsx::Sheet { name: d.title, rows });
        }
        if sheets.is_empty() {
            return Err("Keine Liste gewählt.".into());
        }
        std::fs::write(to, mscatalog::xlsx_write::write(&sheets)).map_err(|e| format!("{}: {e}", to.display()))?;
        Ok(n)
    }

    /// Reihenfolge des Klemmenplans: nach Leiste und Nummer oder wie eingefügt (EWF). Steht in der Projektdatei; die
    /// Listenblätter folgen gleich (ein Rückgängig-Schritt, wenn sich Zeilen ändern).
    pub fn list_set_terminal_order(&mut self, ewf: bool) -> Result<String, String> {
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listen gibt es nur in Projekten (.ewf).".into());
        }
        crate::docs::projdata::ensure_kp(self);
        if let Some(kp) = self.kp.as_mut() {
            kp.terminals_ewf_order = ewf;
        }
        if let Some(s) = self.session.as_mut() {
            s.terminal_order = if ewf { TerminalOrder::Ewf } else { TerminalOrder::Strip };
        }
        crate::docs::projdata::sidecar_save(self)?;
        let (n, _) = self.list_rebuild()?;
        let how = if ewf { "wie eingefügt" } else { "nach Leiste und Nummer" };
        Ok(if n > 0 { format!("Klemmenplan {how}; {n} Listen neu aufgebaut.") } else { format!("Klemmenplan {how}.") })
    }

    /// Klemmenplan nach Leiste und Nummer (sonst wie eingefügt)?
    pub fn list_terminals_sorted(&self) -> bool {
        self.session.as_ref().map(|s| s.terminal_order == TerminalOrder::Strip).unwrap_or(true)
    }
}
