//! Projektsicht des Kerns (T6): Anlagenmodell aus dem Sidecar, Navigatorzeilen („Zu platzieren“, Aggregate),
//! Prüfbefunde (Verbindungen, Abgleich Modell ↔ Schema) und der Feldabgang.
//! Alles nur lesend, außer dem Feldabgang (ein Rückgängig-Schritt).

use crate::workspace::Workspace;
use msformat::session::chantext::AksRule;
use msformat::session::datapoints::{default_patterns, rows_for_csv, DataPoint};
use msformat::session::nets::Severity;
use msproject::devnav;
use msproject::kproject::{sidecar_path, KProject};
use msproject::plant::PlantModel;
use msproject::reconcile;
use serde::Serialize;
use std::path::Path;

/// Eine Zeile des Navigators: ein Gerät/Aggregat mit seinen Darstellungen im Schema.
#[derive(Serialize, Clone, Debug)]
pub struct NavInfo {
    pub key: String,
    pub aks: String,
    pub title: String,
    /// "offen" (im Prinzip, noch nicht im Stromlauf), "platziert" oder "abweichend" (Stromlauf ohne Prinzip)
    pub state: &'static str,
    pub principle_pages: Vec<i64>,
    pub electrical_pages: Vec<i64>,
    pub channels: usize,
    /// vorgeschlagenes AKS für ein Aggregat ohne Gerät
    pub suggest: String,
    pub anlage: String,
}

/// Ein Befund der Prüfung.
#[derive(Serialize, Clone, Debug)]
pub struct Problem {
    /// "Verbindung" oder "Abgleich"
    pub source: &'static str,
    /// "fehler", "warnung" oder "hinweis"
    pub severity: &'static str,
    pub page: i64,
    pub objs: Vec<kxmodel::ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
}

/// Feldgeräte, die der Feldabgang kennt.
#[derive(Serialize, Clone, Debug)]
pub struct FieldDevice {
    pub name: String,
    pub pins: usize,
}

/// Eine Zeile der E/A-Liste: ein Datenpunkt eines Geräts an einem Kanal des Steuergeräts.
#[derive(Serialize, Clone, Debug)]
pub struct IoRow {
    pub anl: String,
    pub aggregate: String,
    /// Datenpunkt, z. B. "A01"
    pub code: String,
    pub function: &'static str,
    pub device: String,
    pub name: String,
    pub page: i64,
    /// "DI", "DO", "AI", "AO"
    pub channel: &'static str,
    /// Steuergerät und Anschluss, z. B. "-A1:DI3"
    pub controller: String,
    pub terminals: String,
}

impl From<&DataPoint> for IoRow {
    fn from(p: &DataPoint) -> Self {
        IoRow {
            anl: p.anl.clone(),
            aggregate: p.aggregate.clone(),
            code: p.code.clone(),
            function: p.function,
            device: p.device.clone(),
            name: p.device_name.clone(),
            page: p.page,
            channel: p.channel.code(),
            controller: p.controller.clone(),
            terminals: p.terminals.join(", "),
        }
    }
}

impl Workspace {
    fn points(&mut self) -> Vec<DataPoint> {
        let pats = match self.kp.as_ref().map(|k| k.controllers.clone()) {
            Some(c) if !c.is_empty() => c,
            _ => default_patterns(),
        };
        match self.session.as_mut().map(|s| s.data_points(&pats)) {
            Some(Ok(p)) => p,
            _ => vec![],
        }
    }

    /// E/A-Liste des Projekts (Datenpunkte nach Steuergerät und Kanal). Zwischengespeichert nach Stand.
    pub fn io_rows(&mut self) -> Vec<IoRow> {
        if let Some((g, rows)) = &self.io_cache {
            if *g == self.gen {
                return rows.clone();
            }
        }
        let rows: Vec<IoRow> = self.points().iter().map(IoRow::from).collect();
        self.io_cache = Some((self.gen, rows.clone()));
        rows
    }

    /// Schreibt die E/A-Liste als CSV (Semikolon, mit BOM, Excel-tauglich). Liefert die Zahl der Datenzeilen.
    pub fn io_export(&mut self, path: &Path) -> Result<usize, String> {
        let rows = rows_for_csv(&self.points());
        // Kennzeichen wie `-K1` liest Excel sonst als Formel
        let esc = |s: &str| {
            let s = msformat::pricelist::guard_cell(s);
            if s.contains([';', '"', '\n']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s
            }
        };
        let mut out = String::from("\u{feff}");
        for r in &rows {
            out.push_str(&r.iter().map(|c| esc(c)).collect::<Vec<_>>().join(";"));
            out.push_str("\r\n");
        }
        std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(rows.len().saturating_sub(1))
    }

    /// Sidecar des Schemas (`<Name>.schemagpt.json`) lesen; fehlt er, bleibt das Modell leer.
    pub(crate) fn load_kproject(&mut self, schema: &Path) {
        self.kp = KProject::load(&sidecar_path(schema));
        // die Blattart, die der Nutzer gewählt hat, gilt gleich nach dem Öffnen
        if let (Some(kp), Some(s)) = (self.kp.as_ref(), self.session.as_mut()) {
            msproject::sheetkind::apply(kp, s);
        }
    }

    fn plant(&self) -> PlantModel {
        self.kp.as_ref().map(|k| k.plant.clone()).unwrap_or_default()
    }

    /// Navigatorzeilen des Projekts. Einzelblätter haben keine.
    pub fn nav_rows(&mut self) -> Vec<NavInfo> {
        if let Some((g, rows)) = &self.nav_cache {
            if *g == self.gen {
                return rows.clone();
            }
        }
        let plant = self.plant();
        let Some(s) = self.session.as_mut() else { return vec![] };
        if s.project().is_none() {
            return vec![];
        }
        let Ok(pot) = s.potentials() else { return vec![] };
        let chan = s.channel_report_with(&pot, &AksRule::default());
        let rows = devnav::build(s, &plant, &chan, &[]);
        let out: Vec<NavInfo> = rows
            .iter()
            .map(|r| {
                let planned = r.has_principle() || r.aggregate.is_some();
                let state = if !r.has_electrical() {
                    "offen"
                } else if planned {
                    "platziert"
                } else {
                    "abweichend"
                };
                let mut pp: Vec<i64> = r.principle.iter().map(|d| d.page).collect();
                pp.dedup();
                let mut ep: Vec<i64> = r.electrical.iter().map(|d| d.page).collect();
                ep.dedup();
                NavInfo {
                    key: r.label(),
                    aks: r.aks.clone(),
                    title: r.title.clone(),
                    state,
                    principle_pages: pp,
                    electrical_pages: ep,
                    channels: r.channels.len(),
                    suggest: r.suggest.clone(),
                    anlage: r.anlage(),
                }
            })
            .collect();
        self.nav_cache = Some((self.gen, out.clone()));
        out
    }

    /// Alle Befunde: Verbindungsprüfung über alle Blätter, dazu der Abgleich des Anlagenmodells mit dem Schema.
    pub fn problems(&mut self) -> Vec<Problem> {
        if let Some((g, p)) = &self.problems_cache {
            if *g == self.gen {
                return p.clone();
            }
        }
        let plant = self.plant();
        let mut out: Vec<Problem> = Vec::new();
        if let Some(s) = self.session.as_mut() {
            if let Ok(found) = s.check_connections() {
                for f in found {
                    out.push(Problem {
                        source: "Verbindung",
                        severity: match f.severity {
                            Severity::Error => "fehler",
                            Severity::Warning => "warnung",
                            Severity::Info => "hinweis",
                        },
                        page: f.page,
                        objs: s.model(f.page).map(|m| f.objs.iter().filter_map(|i| m.at_pos(*i)).collect()).unwrap_or_default(),
                        at: f.at,
                        text: f.text,
                    });
                }
            }
            if s.project().is_some() {
                for f in reconcile::reconcile(s, &plant, None, None) {
                    out.push(Problem { source: "Abgleich", severity: if f.severity == reconcile::Severity::Warning { "warnung" } else { "hinweis" }, page: 0, objs: vec![], at: None, text: f.text });
                }
            }
        }
        self.problems_cache = Some((self.gen, out.clone()));
        out
    }

    /// Feldgeräte (Motoren, Pumpen, Fühler, Antriebe), die der Feldabgang setzen kann.
    pub fn field_devices(&mut self) -> Vec<FieldDevice> {
        let idx = self.book.index();
        msproject::feldabgang::field_devices(&idx).into_iter().map(|s| FieldDevice { name: s.name.trim().to_string(), pins: s.pins.len() }).collect()
    }
}
