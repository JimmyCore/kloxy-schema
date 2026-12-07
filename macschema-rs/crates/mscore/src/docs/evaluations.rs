//! Auswertungen als Kernfunktionen (Logik aus `msedit`: panels/evalui.rs, panels/wirelistui.rs, panels/datapointui.rs,
//! shell/devices.rs; die Fachlogik liegt in `msformat::session::{cabinet, wirelist, datapoints}` und `lists`).
//!
//! Eine Auswertung ist eine Tabelle (Kopf, Zeilen) aus dem Projekt, die das Fenster zeigt und die als CSV
//! (Semikolon, UTF-8 mit BOM, Excel-tauglich) ausgegeben wird. Ändert das Schema nicht (nur das Tabellenblatt der
//! Bauteilliste, ein Rückgängig-Schritt).
//!
//! * Aus `lists::list_data`: Geräteliste (`geraete`), Stückliste (`stueck`), Klemmen (`klemmen`), Kabel (`kabel`),
//!   Anlagenliste (`anlagen`).
//! * Kabelliste mit Adern (`adern`: Kabel, Typ, Querschnitt, Ader, Farbe, Von, Nach, Potential, Blatt), Verbindungsliste
//!   (`verbindungen`), Datenpunktliste (`datenpunkte`, die Steuergeräte legt `io.module` fest).
//! * Bauteilliste je Schaltschrank mit Preisen (`bauteile`): Artikeldaten der Hersteller und der Artikelstamm (Katalog)
//!   geben Preis, Lieferant, Artikelnummer, Breite, Masse; als Ansicht je Schrank, als CSV und als Tabellenblatt.

use crate::base::args::parse_args;
use crate::docs::articles::{articles_data, price_map, ArtSources};
use crate::docs::lists::ListData;
use crate::out::out;
use crate::workspace::Workspace;
use msformat::session::cabinet::CabinetParts;
use msformat::session::tables::TableSpec;
use msformat::session::wirelist::Numbering;
use serde::Serialize;
use std::path::Path;

/// Eine Auswertung zur Auswahl.
#[derive(Serialize, Clone, Debug)]
pub struct EvalKind {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// als Tabellenblatt ins Schema schreibbar
    pub sheet: bool,
}

pub fn eval_kinds() -> Vec<EvalKind> {
    let k = |id, title, description, sheet| EvalKind { id, title, description, sheet };
    vec![
        k("geraete", "Geräteliste", "ein Eintrag je Kennzeichen mit Anlage, Ort, Benennung, Artikel und Lage", false),
        k("stueck", "Stückliste", "Artikel mit Anzahl, Benennung und Kennzeichen", false),
        k("klemmen", "Klemmen", "Klemmen je Leiste mit Anschluss, Artikel und Lage", false),
        k("kabel", "Kabel", "ein Eintrag je Kabel (Gerät) mit Artikel und Lage", false),
        k("anlagen", "Anlagen", "Anlagen, Orte, Blätter und Funktionen", false),
        k("adern", "Kabelliste (Adern)", "Adern der Kabel mit Farbe, Querschnitt und Von / Nach", false),
        k("verbindungen", "Verbindungsliste", "verdrahtete Geräteanschlüsse mit Leiternummer und Adern", false),
        k("datenpunkte", "Datenpunktliste", "Datenpunkte je Steuergerät und Kanal (Steuergeräte: Befehl MODUL)", false),
        k("bauteile", "Bauteilliste", "Bauteile je Schaltschrank mit Preisen, Breite und Masse", true),
    ]
}

fn money(v: f64) -> String {
    format!("{v:.2}")
}

fn data(id: &str, title: &str, headers: &[&str], rows: Vec<Vec<String>>) -> ListData {
    ListData { kind: id.to_string(), title: title.to_string(), headers: headers.iter().map(|s| s.to_string()).collect(), widths: vec![1.0; headers.len()], rows, ..Default::default() }
}

// ================================================================== Bauteile je Schrank

/// Eine Zeile der Bauteilliste.
#[derive(Serialize, Clone, Debug)]
pub struct PartInfo {
    pub typ: String,
    pub name: String,
    pub maker: String,
    pub supplier: String,
    pub etim: String,
    /// Artikelnummer des Artikelstamms
    pub article_no: String,
    pub qty: usize,
    pub price: Option<f64>,
    pub total: Option<f64>,
    pub width: Option<f64>,
    pub mass: Option<f64>,
    pub mount: String,
    pub tags: Vec<String>,
    /// der Typ steht nicht in den Artikeldaten
    pub unknown: bool,
}

/// Bauteile eines Schranks mit Summen.
#[derive(Serialize, Clone, Debug)]
pub struct PartsCabinet {
    /// Ort ohne `+`, leer: Geräte ohne Ort
    pub cabinet: String,
    pub label: String,
    pub parts: Vec<PartInfo>,
    pub total_price: f64,
    pub total_mass: f64,
    pub total_width: f64,
    pub missing_price: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct PartsOverview {
    pub cabinets: Vec<PartsCabinet>,
    /// Zahl der Typen im Artikelstamm
    pub price_entries: usize,
    /// Zahl der Artikel in den Artikeldaten der Hersteller
    pub articles: usize,
}

fn cab_label(c: &str) -> String {
    if c.is_empty() {
        "(ohne Ort)".to_string()
    } else {
        format!("+{c}")
    }
}

fn cabinets_of(list: Vec<CabinetParts>) -> Vec<PartsCabinet> {
    list.into_iter()
        .map(|c| PartsCabinet {
            label: cab_label(&c.cabinet),
            total_price: c.total_price(),
            total_mass: c.total_mass(),
            total_width: c.total_width(),
            missing_price: c.missing_price(),
            parts: c
                .parts
                .iter()
                .map(|p| PartInfo {
                    typ: p.typ.clone(),
                    name: p.name.clone(),
                    maker: p.maker.clone(),
                    supplier: p.supplier.clone(),
                    etim: p.etim.clone(),
                    article_no: p.article_no.clone(),
                    qty: p.qty,
                    price: p.price,
                    total: p.total(),
                    width: p.width,
                    mass: p.mass,
                    mount: p.mount.clone(),
                    tags: p.tags.clone(),
                    unknown: p.unknown,
                })
                .collect(),
            cabinet: c.cabinet,
        })
        .collect()
}

/// Tabellenzeilen der Bauteilliste (Schrank, Anzahl, Typ, Bezeichnung, Hersteller, Lieferant, Preis, Gesamt, Breite,
/// Masse, Kennzeichen, ETIM, Artikelnr.) mit einer Summenzeile je Schrank.
fn parts_rows(cabs: &[PartsCabinet]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for c in cabs {
        for p in &c.parts {
            rows.push(vec![
                c.label.clone(),
                p.qty.to_string(),
                p.typ.clone(),
                p.name.clone(),
                p.maker.clone(),
                p.supplier.clone(),
                p.price.map(money).unwrap_or_default(),
                p.total.map(money).unwrap_or_default(),
                p.width.map(|w| format!("{w:.0}")).unwrap_or_default(),
                p.mass.map(|m| format!("{m:.2}")).unwrap_or_default(),
                p.tags.join(" "),
                p.etim.clone(),
                p.article_no.clone(),
            ]);
        }
        rows.push(vec![
            c.label.clone(),
            String::new(),
            "Summe".into(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            money(c.total_price),
            format!("{:.0}", c.total_width),
            format!("{:.2}", c.total_mass),
            if c.missing_price > 0 { format!("{} ohne Preis", c.missing_price) } else { String::new() },
            String::new(),
            String::new(),
        ]);
    }
    rows
}

const PARTS_HEAD: [&str; 13] = ["Schrank", "Anzahl", "Typ", "Bezeichnung", "Hersteller", "Lieferant", "Preis", "Gesamt", "Breite mm", "Masse kg", "Kennzeichen", "ETIM", "Artikelnr."];

impl Workspace {
    fn eval_guard(&self) -> Result<(), String> {
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Auswertungen gibt es nur für Projekte (.ewf).".into());
        }
        Ok(())
    }

    /// Bauteile je Schaltschrank mit Preisen (Artikeldaten der Hersteller, Artikelstamm).
    pub fn parts_overview(&self, src: &ArtSources) -> Result<PartsOverview, String> {
        self.eval_guard()?;
        let arts = articles_data(src);
        let prices = price_map(src);
        let list = self.session.as_ref().expect("Projekt offen: eval_guard weiter oben").cabinet_parts(&arts, &prices);
        Ok(PartsOverview { cabinets: cabinets_of(list), price_entries: prices.len(), articles: arts.len() })
    }

    /// Tabellenblatt der Bauteilliste (alle Schränke untereinander).
    pub fn parts_table_spec(&self, src: &ArtSources) -> Result<TableSpec, String> {
        let ov = self.parts_overview(src)?;
        if ov.cabinets.is_empty() {
            return Err("Keine Geräte im Projekt.".into());
        }
        let rows: Vec<Vec<String>> =
            parts_rows(&ov.cabinets).into_iter().map(|r| vec![r[0].clone(), r[1].clone(), r[2].clone(), r[3].clone(), r[5].clone(), r[6].clone(), r[7].clone(), r[10].clone()]).collect();
        Ok(TableSpec {
            title: "Bauteilliste".into(),
            headers: ["Schrank", "Anz.", "Typ", "Bezeichnung", "Lieferant", "Preis", "Gesamt", "Kennzeichen"].iter().map(|s| s.to_string()).collect(),
            widths: vec![1.3, 0.8, 2.5, 3.5, 2.0, 1.2, 1.2, 4.0],
            rows,
        })
    }

    /// Bauteilliste als Tabellenblatt ins Schema schreiben (ersetzt das Blatt der letzten Ausführung). Ein Rückgängig-Schritt.
    pub fn parts_write_sheet(&mut self, src: &ArtSources) -> Result<crate::docs::lists::TableOut, String> {
        let spec = self.parts_table_spec(src)?;
        self.list_write_table("parts", &spec)
    }

    // ============================================================== Auswertungen als Tabelle

    /// Eine Auswertung als Tabelle (Kopf und Zeilen).
    pub fn eval_data(&mut self, id: &str, src: &ArtSources) -> Result<ListData, String> {
        self.eval_guard()?;
        match id {
            "geraete" | "stueck" | "klemmen" | "kabel" | "anlagen" => self.list_data(id),
            "adern" => {
                let cores = crate::docs::terms::cable_cores(self);
                let rows = cores
                    .iter()
                    .map(|c| vec![c.cable.clone(), c.typ.clone(), c.section.clone(), c.core.clone(), c.color.clone(), c.from.clone(), c.to.clone(), c.potential.clone(), c.page.to_string()])
                    .collect();
                Ok(data(id, "Kabelliste (Adern)", &["Kabel", "Typ", "Querschnitt", "Ader", "Farbe", "Von", "Nach", "Potential", "Blatt"], rows))
            }
            "verbindungen" => {
                let num = match self.kp.as_ref().map(|k| &k.numbering) {
                    Some(n) if n.start > 0 => Numbering { prefix: n.prefix.clone(), start: n.start, keep_names: !n.no_names },
                    _ => Numbering::default(),
                };
                let conns = self.session.as_mut().expect("Projekt offen: eval_guard weiter oben").connections(&num).map_err(|e| format!("Verbindungen konnten nicht gebildet werden: {e}"))?;
                let rows = conns.iter().map(|c| vec![c.page.to_string(), c.number.clone(), c.potential.clone(), c.from.clone(), c.to.clone(), c.cores.clone()]).collect();
                Ok(data(id, "Verbindungsliste", &["Blatt", "Nr.", "Potential", "Von", "Nach", "Adern"], rows))
            }
            "datenpunkte" => {
                let pats = crate::plant::io::patterns(self);
                let pts = self.session.as_mut().expect("Projekt offen: eval_guard weiter oben").data_points(&pats).map_err(|e| format!("Datenpunkte konnten nicht gebildet werden: {e}"))?;
                let mut all = msformat::session::datapoints::rows_for_csv(&pts);
                let head = all.remove(0);
                Ok(ListData { kind: id.to_string(), title: "Datenpunktliste".into(), widths: vec![1.0; head.len()], headers: head, rows: all, ..Default::default() })
            }
            "bauteile" => {
                let ov = self.parts_overview(src)?;
                Ok(data(id, "Bauteilliste", &PARTS_HEAD, parts_rows(&ov.cabinets)))
            }
            other => Err(format!("Auswertung „{other}“ gibt es nicht.")),
        }
    }

    /// Eine Auswertung als CSV schreiben (Semikolon, UTF-8 mit BOM). Liefert die Zahl der Datenzeilen.
    pub fn eval_export_csv(&mut self, id: &str, to: &Path, src: &ArtSources) -> Result<usize, String> {
        let d = self.eval_data(id, src)?;
        let mut text = String::from("\u{feff}");
        for r in std::iter::once(&d.headers).chain(d.rows.iter()) {
            text.push_str(&r.iter().map(|c| msformat::pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
            text.push_str("\r\n");
        }
        std::fs::write(to, text).map_err(|e| format!("{}: {e}", to.display()))?;
        Ok(d.rows.len())
    }
}

// ================================================================== Befehl

/// `eval.list` (Auswertungen, Befehlszeile): `art=<Id>` zeigt eine Auswertung als Meldung (Zeilenzahl, erste Zeilen),
/// `art=<Id>;csv=<Datei>` schreibt die CSV, `art=bauteile;blatt=ja` das Tabellenblatt. Ohne Angabe die Arten.
pub fn eval_command(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    let args = parse_args(arg);
    let get = |keys: &[&str]| args.iter().find(|(k, _)| keys.contains(&k.as_str())).map(|(_, v)| v.clone());
    let src = ArtSources { articles_dir: get(&["artikeldaten"]).map(Into::into), company_dir: get(&["firma"]).map(Into::into), catalog_dir: None };
    let Some(id) = get(&["art", "liste"]).or_else(|| args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.clone())) else {
        let list: Vec<String> = eval_kinds().iter().map(|k| format!("{} ({})", k.title, k.id)).collect();
        return out(w, true, format!("Auswertungen: {}. Mit art=<Id>, dazu csv=<Datei> oder (Bauteilliste) blatt=ja.", list.join(", ")), vec![]);
    };
    let id = id.to_lowercase();
    if get(&["blatt"]).map(|v| matches!(v.to_lowercase().as_str(), "ja" | "j" | "1" | "true")).unwrap_or(false) {
        if id != "bauteile" {
            return out(w, false, "Als Tabellenblatt lässt sich nur die Bauteilliste schreiben (art=bauteile).", vec![]);
        }
        return match w.parts_write_sheet(&src) {
            Ok(o) => out(w, true, o.message, o.changed),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    if let Some(to) = get(&["csv", "ziel", "datei"]) {
        return match w.eval_export_csv(&id, Path::new(&to), &src) {
            Ok(n) => out(w, true, format!("{n} Zeilen → {to}"), vec![]),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    match w.eval_data(&id, &src) {
        Ok(d) => out(w, true, format!("{}: {} Zeilen ({})", d.title, d.rows.len(), d.headers.join(", ")), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}
