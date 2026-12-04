//! Zwischenablage des Kerns: Kopieren, Ausschneiden, Einfügen (an der Zeigerstelle oder an der Originalposition).
//! Die Logik liegt in `msformat::session::{copy, paste, Clipboard}`; hier stehen Auswahl, Rückgängig und die
//! Nachbehandlung der eingefügten Geräte (frische Kennzeichen, weitergezählte Klemmennummern) wie beim Makro.
//!
//! Befehle: `edit.copy`, `edit.cut`, `edit.paste` (Argument `seite=12;x=100;y=200`: linke untere Ecke an den Zeiger,
//! sonst um zwei Rasterschritte versetzt), `edit.paste.orig` (gleiche Koordinaten auf dem gezeigten Blatt).
//! Jede Änderung ist ein Rückgängig-Schritt, bei offenem KI-Vorschlag ist sie gesperrt (`BLOCKED`).

use crate::base::geometry::snap_grid;
use crate::commands::CommandOut;
use crate::out::{no, ok};
use crate::workspace::Workspace;
use msformat::session::Clipboard;

/// Was der Kern in der Zwischenablage hält.
pub struct ClipState {
    pub clip: Clipboard,
    /// Blatt, von dem kopiert wurde
    pub from: i64,
    /// durch Ausschneiden entstanden
    pub cut: bool,
}

fn all_pages(w: &Workspace) -> Vec<i64> {
    w.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default()
}

/// Argument `schlüssel=wert;…` als Zahlen lesen (nur `seite`, `x`, `y`).
struct At {
    page: Option<i64>,
    x: Option<f64>,
    y: Option<f64>,
}

fn parse_at(arg: Option<&str>) -> Result<At, String> {
    let mut at = At { page: None, x: None, y: None };
    for part in arg.unwrap_or("").split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let (k, v) = part.split_once('=').ok_or_else(|| format!("Ungültiges Argument „{part}“."))?;
        let v = v.trim().replace(',', ".");
        match k.trim() {
            "seite" => at.page = Some(v.parse().map_err(|_| format!("Ungültige Seite „{v}“."))?),
            "x" | "y" => {
                let n: f64 = v.parse().map_err(|_| format!("Ungültige Zahl „{v}“."))?;
                if !n.is_finite() {
                    return Err(format!("Ungültige Zahl „{v}“."));
                }
                if k.trim() == "x" {
                    at.x = Some(n);
                } else {
                    at.y = Some(n);
                }
            }
            other => return Err(format!("Unbekannte Angabe „{other}“.")),
        }
    }
    Ok(at)
}

impl Workspace {
    /// Hält die Zwischenablage etwas?
    pub fn clip_info(&self) -> Option<usize> {
        self.clip.as_ref().map(|c| c.clip.objs.len())
    }

    /// Auswahl in die Zwischenablage; Geräte kommen vollständig mit. `Err` = Meldung.
    fn take_copy(&mut self, cut: bool) -> Result<usize, String> {
        if self.selection.is_empty() {
            return Err("Nichts gewählt.".into());
        }
        let page = self.sel_page;
        let sel = self.selection.clone();
        let clip = self.session.as_ref().ok_or("Kein Schema geöffnet.")?.copy(page, &sel).ok_or("Kopieren nicht möglich.")?;
        let n = clip.objs.len();
        if n == 0 {
            return Err("Nichts gewählt.".into());
        }
        self.clip = Some(ClipState { clip, from: page, cut });
        Ok(n)
    }
}

/// `edit.copy`: Auswahl in die Zwischenablage (das Blatt bleibt unverändert).
pub fn copy(w: &mut Workspace) -> CommandOut {
    match w.take_copy(false) {
        Ok(n) => ok(w, format!("{n} Objekte kopiert."), vec![]),
        Err(e) => no(w, e),
    }
}

/// `edit.cut`: kopieren und die Auswahl löschen (ein Rückgängig-Schritt).
pub fn cut(w: &mut Workspace) -> CommandOut {
    let page = w.sel_page;
    let n = match w.take_copy(true) {
        Ok(n) => n,
        Err(e) => return no(w, e),
    };
    let sel = w.selection.clone();
    w.checkpoint();
    w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").delete_objects(page, &sel);
    w.selection.clear();
    w.touch_all();
    ok(w, format!("{n} Objekte ausgeschnitten."), all_pages(w))
}

/// `edit.paste` und `edit.paste.orig`. `original`: gleiche Koordinaten, sonst an die Zeigerstelle (Argument) oder
/// um zwei Rasterschritte versetzt. Neue Geräte bekommen frische Kennzeichen, Klemmen die nächsten Nummern.
pub fn paste(w: &mut Workspace, arg: Option<&str>, original: bool) -> CommandOut {
    let Some(state) = w.clip.as_ref() else { return no(w, "Die Zwischenablage ist leer (erst Strg+C oder Strg+X).") };
    let clip = state.clip.clone();
    let at = match parse_at(arg) {
        Ok(a) => a,
        Err(e) => return no(w, e),
    };
    let page = at.page.filter(|p| *p > 0).or(Some(w.view_page).filter(|p| *p > 0)).unwrap_or(w.sel_page);
    if w.session.as_ref().and_then(|s| s.doc(page)).is_none() {
        return no(w, "Kein Blatt zum Einfügen gewählt.");
    }
    let (grid, zero) = w.grid_of(page);
    let (dx, dy) = if original {
        (0.0, 0.0)
    } else if let (Some(x), Some(y)) = (at.x, at.y) {
        let snap = |p: [f64; 2]| if w.grid_snap() { snap_grid(p, zero, grid) } else { p };
        let (c, a) = (snap([x, y]), snap([clip.bbox[0], clip.bbox[1]]));
        (c[0] - a[0], c[1] - a[1])
    } else {
        (2.0 * grid, -2.0 * grid)
    };
    w.checkpoint();
    let Some(r) = w.session.as_mut().and_then(|s| s.paste(page, &clip, dx, dy)) else {
        w.drop_checkpoint();
        return no(w, "Einfügen nicht möglich.");
    };
    let s = w.session.as_mut().expect("Schema offen: das Blatt wurde weiter oben gelesen");
    // „Neue Kennzeichen beim Einfügen“ (Einstellung): aus = die Kopie behält das Kennzeichen des Originals
    let tags = if crate::base::settings::retag() { s.retag_pasted(page, r.clone()) } else { 0 };
    let terms = s.number_pasted_terminals(page, r.clone());
    w.selection = r.collect();
    w.sel_page = page;
    w.touch_all();
    let mut m = if original { "An der Originalposition eingefügt".to_string() } else { "Eingefügt".to_string() };
    if tags > 0 {
        m.push_str(&format!(", {tags} Gerät(e) mit neuem Kennzeichen"));
    }
    if terms > 0 {
        m.push_str(&format!(", {terms} Klemme(n) weiter nummeriert"));
    }
    m.push('.');
    let pages = all_pages(w);
    w.goto = Some(crate::draw::xlink::Goto { page, selection: w.selection.clone(), message: m.clone(), ..Default::default() });
    ok(w, m, pages)
}
