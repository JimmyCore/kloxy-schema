//! Tagessumme und Tagesgrenze der KI-Kosten (K4, docs/ki-agenten-konzept.md 3.7).
//!
//! Der Zähler läuft über alle Aufträge und Projekte und steht in `%APPDATA%\SchemaGPT\auftraege\heute.json`. Ein Tag
//! beginnt um Mitternacht Ortszeit: die Oberfläche meldet den Versatz zur UTC ([`Workspace::ai_set_clock`]), der Kern hat
//! selbst keine Zeitzone. Gelesen wird beim ersten Gebrauch, geschrieben in [`Workspace::ai_persist`].

use crate::workspace::Workspace;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const FILE: &str = "heute.json";

/// Kosten des laufenden Tages.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Ledger {
    /// Tage seit 1970 (Ortszeit)
    pub day: i64,
    /// Kosten in Dollar seit Mitternacht
    pub cost: f64,
    /// für heute angehobene Grenze („Weiter“ an der Tagesgrenze), 0 = die Einstellung gilt
    pub raised: f64,
    #[serde(skip)]
    pub loaded: bool,
    #[serde(skip)]
    pub dirty: bool,
    /// Versatz Ortszeit − UTC in Minuten
    #[serde(skip)]
    pub tz_min: i32,
}

/// Für die Oberfläche: Tagessumme und gültige Grenze (0 = keine).
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct DayInfo {
    pub cost: f64,
    pub limit: f64,
}

fn today(tz_min: i32) -> i64 {
    (super::agents::now_secs() as i64 + tz_min as i64 * 60).div_euclid(86_400)
}

impl Workspace {
    fn ledger_file(&self) -> Option<PathBuf> {
        self.ai.tasks_dir.as_ref().map(|d| d.join(FILE))
    }

    /// Der Zähler, auf heute gestellt (ein neuer Tag beginnt bei 0).
    pub(crate) fn ledger(&mut self) -> &mut Ledger {
        if !self.ai.day.loaded {
            let tz = self.ai.day.tz_min;
            let mut l = self.ledger_file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str::<Ledger>(&t).ok()).unwrap_or_default();
            // was vor dem Laden schon gezählt wurde, kommt dazu
            if l.day == today(tz) {
                l.cost += self.ai.day.cost;
            } else {
                l = Ledger { day: today(tz), cost: self.ai.day.cost, ..Default::default() };
            }
            l.loaded = true;
            l.dirty = self.ai.day.dirty;
            l.tz_min = tz;
            self.ai.day = l;
        }
        let d = today(self.ai.day.tz_min);
        if self.ai.day.day != d {
            let tz = self.ai.day.tz_min;
            self.ai.day = Ledger { day: d, loaded: true, dirty: true, tz_min: tz, ..Default::default() };
        }
        &mut self.ai.day
    }

    pub(crate) fn add_day_cost(&mut self, c: f64) {
        let l = self.ledger();
        l.cost += c;
        l.dirty = true;
    }

    /// Gültige Tagesgrenze (für heute angehoben oder aus den Einstellungen), 0 = keine.
    pub(crate) fn day_limit(&mut self) -> f64 {
        let set = crate::base::settings::with(|x| x.tasks.day_limit);
        let raised = self.ledger().raised;
        if set <= 0.0 {
            0.0
        } else {
            raised.max(set)
        }
    }

    /// Tagesgrenze erreicht? Liefert die Grenze.
    pub(crate) fn day_hit(&mut self) -> Option<f64> {
        let l = self.day_limit();
        (l > 0.0 && self.ledger().cost >= l).then_some(l)
    }

    /// „Weiter“ an der Tagesgrenze: für heute verdoppeln, bis sie über der Tagessumme liegt.
    pub(crate) fn raise_day_limit(&mut self) -> f64 {
        let l = self.day_limit();
        let cost = self.ledger().cost;
        let r = super::flow::raised(l, cost);
        let led = self.ledger();
        led.raised = r;
        led.dirty = true;
        r
    }

    pub fn ai_day(&mut self) -> DayInfo {
        let limit = self.day_limit();
        DayInfo { cost: self.ledger().cost, limit }
    }

    /// Versatz der Ortszeit zur UTC in Minuten (von der Oberfläche, `-Date.getTimezoneOffset()`).
    pub fn ai_set_clock(&mut self, tz_min: i32) {
        let tz = tz_min.clamp(-14 * 60, 14 * 60);
        if self.ai.day.tz_min != tz {
            self.ai.day.tz_min = tz;
            if self.ai.day.loaded {
                // der Tag kann sich damit ändern; die Summe bleibt beim Tag, an dem sie entstand
                self.ai.day.day = today(tz);
            }
            self.ai.bump();
        }
    }

    pub(crate) fn persist_day(&mut self) -> Option<String> {
        if !self.ai.day.dirty {
            return None;
        }
        let file = self.ledger_file()?;
        let text = serde_json::to_string(&self.ai.day).unwrap_or_default();
        match super::tasks::write_atomic(&file, &text) {
            Ok(()) => {
                self.ai.day.dirty = false;
                None
            }
            Err(e) => Some(format!("Tagessumme nicht gespeichert: {e}")),
        }
    }
}
