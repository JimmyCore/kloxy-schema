//! Auftragsmappe: was jeder Agent weiss, bevor er den ersten Strich zeichnet.
//!
//! Früher musste sich ein Agent den Aufbau eines Blatts selbst zusammenlesen (get_page, list_typicals,
//! list_field_devices, search_symbols) und hat ihn dabei oft falsch erraten: Motoren unter dem Schutz statt unten im
//! Feld. Jetzt bekommt er drei Dinge fertig mit:
//!
//! - den **Blattaufbau** des Projekts (`kxsdk::standard::sheet_layout`): auf welcher Höhe Schienen, Schutz, SPS-Kanäle, Schütze,
//!   Klemmen, Kabel und Feldgeräte liegen. Einmal je Projekt aus den Stromlaufblättern abgelesen; ohne solche Blätter
//!   der Aufbau aus dem Firmenstandard, sonst die Vorgabe. Steht im Systemprompt (fest je Gespräch).
//! - die **Bausteine**: Typicals und Feldgeräte beim Namen, damit `build_typicals` der erste Aufruf sein kann.
//! - den **Stand des Blatts** (Schienen, belegte und freie Pfade, Klemmenleisten) mit jeder Nachricht des Nutzers.
//!
//! Dieselben Höhen halten die Zeichenwerkzeuge ein (`ToolCtx::layout`): Wissen und Durchsetzen kommen aus einer Quelle.

use crate::workspace::Workspace;
use kxsdk::standard::sheet_layout::Aufbau;

impl Workspace {
    /// Blattaufbau des Projekts: einmal abgelesen (um Blatt `near`), danach aus dem Zwischenspeicher.
    pub(crate) fn sheet_layout(&mut self, near: i64) -> Aufbau {
        let key = self.doc.task_key();
        if let Some((k, a)) = &self.ai.layout {
            if *k == key {
                return a.clone();
            }
        }
        let learned = self.doc.session.as_mut().map(|s| kxsdk::standard::sheet_layout::learn(s, near));
        let a = match learned {
            // ein Projekt mit einheitlichen Stromlaufblättern ist sein eigenes Vorbild
            Some(a) if a.sheets >= 2 && a.is_learned(kxsdk::standard::sheet_layout::Band::Terminals) => a,
            // sonst der Aufbau aus dem Firmenstandard, sonst was sich ablesen liess (oder die Vorgabe)
            other => self.std_load().and_then(|s| s.layout).or(other).unwrap_or_default(),
        };
        self.ai.layout = Some((key, a.clone()));
        a
    }

    /// Der Blattaufbau soll neu abgelesen werden (anderes Projekt, Firmenstandard geändert).
    pub fn forget_sheet_layout(&mut self) {
        self.ai.layout = None;
    }

    /// Klemmenlinie und Abstand des Feldgeräts darunter für Blatt `page`, nach dem Blattaufbau.
    pub(crate) fn terminal_line(&mut self, page: i64) -> Option<(f64, f64)> {
        let base = self.sheet_layout(page);
        let s = self.doc.session.as_mut()?;
        s.ensure_loaded(page).ok()?;
        let doc = s.doc(page)?;
        let a = base.for_page(doc);
        // von Hand gesetzt reiht sich ein Paket in die Klemmenreihe des Blatts ein, wo immer sie liegt; die KI hält
        // sich an den Aufbau des Projekts (ein verzeichnetes Blatt ist kein Vorbild)
        let h = doc.header();
        if !self.ai_command {
            if let Some((k, b)) = kxsdk::wiring::feeder::layout_of(doc) {
                return Some((k, b.map(|b| b.device).unwrap_or(a.bands_at(&h, k).device)));
            }
        }
        let k = a.y(&h, kxsdk::standard::sheet_layout::Band::Terminals);
        Some((k, a.bands_at(&h, k).device))
    }

    /// Höhe des Schutzes (Einfügepunkt) für Blatt `page`, nach dem Blattaufbau.
    pub(crate) fn protect_line(&mut self, page: i64) -> Option<f64> {
        let base = self.sheet_layout(page);
        // nur eine abgelesene Höhe: die Vorgabe bleibt bei 60 pt unter den Schienen des Pakets
        if !base.is_learned(kxsdk::standard::sheet_layout::Band::Protect) {
            return None;
        }
        let s = self.doc.session.as_mut()?;
        s.ensure_loaded(page).ok()?;
        let doc = s.doc(page)?;
        Some(base.for_page(doc).y(&doc.header(), kxsdk::standard::sheet_layout::Band::Protect))
    }

    /// Text der Auftragsmappe für den Systemprompt eines zeichnenden Agenten, der auf Blatt `page` beginnt.
    pub(crate) fn agent_brief(&mut self, si: usize, page: i64) -> String {
        let base = self.sheet_layout(page);
        let mut out = String::new();
        if let Some(s) = self.doc.session.as_mut() {
            // Höhen des Projekts (nicht die eines einzelnen Blatts): genau die setzen die Werkzeuge auf einem neuen Blatt. Das
            // Vorbild-Blatt liefert nur das Formular (Rahmen, Nullpunkt), nicht das Deckblatt, auf dem der Nutzer vielleicht steht.
            let model = kxsdk::standard::sheet_layout::model_sheet(s, page);
            if let Some(doc) = s.doc(model) {
                out.push_str(&base.brief(&doc.header()));
            }
        }
        let typicals = super::typicals::all_in(&super::typicals::company_typicals_dir());
        let devices = self.field_device_names(si);
        if !typicals.is_empty() || !devices.is_empty() {
            let names: Vec<String> = typicals.iter().map(|t| if t.beschreibung.trim().is_empty() { t.name.clone() } else { format!("{} ({})", t.name, t.beschreibung.trim()) }).collect();
            out.push_str(&format!(
                "\nBausteine für build_typicals (du musst sie nicht erst auflisten). Typicals: {}. Feldgeräte, jedes ist auch ein Typical (Klemmen, Kabel, Gerät): {}.",
                names.join("; "),
                devices.join(", ")
            ));
        }
        out
    }

    /// Die Auftragsmappe, wie sie ein zeichnender Auftrag `task` für Blatt `page` bekäme: Systemprompt-Teil und die Zeile
    /// zum Stand des Blatts. Zum Nachsehen (Probe, später „Was der Agent weiss“ in der Oberfläche).
    pub fn ai_brief(&mut self, task: u64, page: i64) -> Option<(String, String)> {
        let i = self.session_index(task)?;
        Some((self.agent_brief(i, page), self.page_state_line(page)))
    }

    /// Der Blattaufbau des Projekts, wie ihn die Agenten bekommen (für Prüfungen von aussen, z. B. die Messlatte).
    pub fn ai_sheet_layout(&mut self, near: i64) -> Aufbau {
        self.sheet_layout(near)
    }

    /// Stand von Blatt `page` in einer Zeile für den Kontext einer Nachricht: Titel, Schienen, freie Pfade, Leisten.
    pub(crate) fn page_state_line(&mut self, page: i64) -> String {
        let base = self.sheet_layout(page);
        let Some(s) = self.doc.session.as_mut() else { return String::new() };
        let title = s.page_list().into_iter().find(|p| p.0 == page).map(|p| p.1).unwrap_or_default();
        if s.ensure_loaded(page).is_err() {
            return String::new();
        }
        let Some(doc) = s.doc(page) else { return String::new() };
        let mut line = format!(" Blatt {page} „{}“: {}", title.trim(), kxsdk::standard::sheet_layout::page_state(doc));
        // eigene Höhen des Blatts, wo die Werkzeuge ihnen folgen (gleiche Quelle wie `for_page` in den Werkzeugen)
        let h = doc.header();
        let own = base.for_page(doc);
        use kxsdk::standard::sheet_layout::Band;
        let differ: Vec<String> = [Band::Protect, Band::Switch, Band::Terminals, Band::Cable, Band::Field]
            .into_iter()
            .filter(|b| (own.y(&h, *b) - base.y(&h, *b)).abs() > 0.5)
            .map(|b| format!("{} y {:.0}", b.name(), own.y(&h, b)))
            .collect();
        if !differ.is_empty() {
            line.push_str(&format!(" Auf diesem Blatt setzen die Werkzeuge Neues auf seine eigenen Höhen: {}.", differ.join(", ")));
        }
        // was dem Agenten auffallen soll, ohne dass er danach sucht
        if let Some(d) = kxsdk::standard::sheet_layout::deviations(&base, doc) {
            line.push_str(&format!(" Auffällig, neben dem Blattaufbau: {d}."));
        }
        line
    }
}
