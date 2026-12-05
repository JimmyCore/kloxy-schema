//! Ergebnisse der Befehle (`CommandOut`) und Blattlisten: gemeinsame Helfer, vorher in fast jedem Befehlsmodul kopiert.

use crate::workspace::Workspace;
use serde::Serialize;

/// Ergebnis eines Befehls (geht als Antwort an die Oberfläche).
#[derive(Serialize, Default)]
pub struct CommandOut {
    pub ok: bool,
    pub message: String,
    /// Stand nach dem Befehl (die Oberfläche holt geänderte Blätter ab)
    pub gen: u64,
    /// Blätter, die sich geändert haben
    pub changed: Vec<i64>,
    pub selection: Vec<kxmodel::ElementId>,
    pub flags: Option<crate::workspace::Flags>,
    /// Symbol-Id für das Schattenbild des Werkzeugs (Feldabgang: das Feldgerät)
    pub ghost: Option<String>,
    /// offene Verbindungsvorschläge (Blatt, Leitungen): Enter zieht sie (`auto.accept`)
    pub auto_links: Option<(i64, Vec<[f64; 4]>)>,
}

/// Ergebnis mit Meldung und den geänderten Blättern; Stand und Auswahl kommen aus dem Arbeitsbereich.
pub(crate) fn out(w: &Workspace, ok: bool, message: impl Into<String>, changed: Vec<i64>) -> CommandOut {
    CommandOut { ok, message: message.into(), gen: w.gen, changed, selection: w.sel_ids(), flags: Some(w.flags()), ghost: None, auto_links: w.auto_links() }
}

/// Wie [`out`], aber ohne geänderte Blätter.
pub(crate) fn out_plain(w: &Workspace, ok: bool, message: impl Into<String>) -> CommandOut {
    out(w, ok, message, vec![])
}

/// Erfolg mit den geänderten Blättern.
pub(crate) fn ok(w: &Workspace, message: impl Into<String>, changed: Vec<i64>) -> CommandOut {
    out(w, true, message, changed)
}

/// Fehlschlag (nichts geändert).
pub(crate) fn no(w: &Workspace, message: impl Into<String>) -> CommandOut {
    out(w, false, message, vec![])
}

/// Nummern aller Blätter des Projekts in Reihenfolge (leer ohne Schema).
pub(crate) fn all_pages(w: &Workspace) -> Vec<i64> {
    w.session.as_ref().map(|s| s.page_list().into_iter().map(|p| p.0).collect()).unwrap_or_default()
}

/// Das Blatt, auf das sich ein Befehl ohne Blattangabe bezieht: das gezeigte, sonst das der Auswahl, sonst das erste.
pub(crate) fn current_page(w: &Workspace) -> i64 {
    [w.view_page, w.sel_page].into_iter().find(|n| *n > 0).or_else(|| w.session.as_ref().and_then(|s| s.page_list().first().map(|p| p.0))).unwrap_or(0)
}
