//! The core's clipboard: copy, cut, paste (at the pointer or at the original position).
//! The logic is in `kxewf::session::{copy, paste, Clipboard}`; here are selection, undo and the
//! follow-up of the pasted devices (fresh tags, terminal numbers counted on) as for macros.
//!
//! Commands: `edit.copy`, `edit.cut`, `edit.paste` (argument `seite=12;x=100;y=200`: lower left corner at the pointer,
//! else offset by two grid steps), `edit.paste.orig` (same coordinates on the page shown).
//! Every change is one undo step; while an AI proposal is open it is blocked (`BLOCKED`).

use crate::base::geometry::snap_grid;
use crate::commands::CommandOut;
use crate::out::{no, ok};
use crate::workspace::Workspace;
use kxewf::session::Clipboard;

/// What the core holds in the clipboard.
pub struct ClipState {
    pub clip: Clipboard,
    /// page it was copied from
    pub from: i64,
    /// made by cutting
    pub cut: bool,
}

fn all_pages(w: &Workspace) -> Vec<i64> {
    w.doc.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default()
}

/// Reads the argument `key=value;…` as numbers (only `seite`, `x`, `y`).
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
    /// Does the clipboard hold something?
    pub fn clip_info(&self) -> Option<usize> {
        self.view.clip().map(|c| c.clip.objs.len())
    }

    /// Selection into the clipboard; devices come along complete. `Err` = message.
    fn take_copy(&mut self, cut: bool) -> Result<usize, String> {
        if self.view.selection().is_empty() {
            return Err("Nichts gewählt.".into());
        }
        let page = self.view.sel_page();
        let sel = self.sel_ids();
        let clip = self.doc.session.as_ref().ok_or("Kein Schema geöffnet.")?.copy(page, &sel).ok_or("Kopieren nicht möglich.")?;
        let n = clip.objs.len();
        if n == 0 {
            return Err("Nichts gewählt.".into());
        }
        self.view.set_clip(ClipState { clip, from: page, cut });
        Ok(n)
    }
}

/// `edit.copy`: selection into the clipboard (the page stays unchanged).
pub fn copy(w: &mut Workspace) -> CommandOut {
    match w.take_copy(false) {
        Ok(n) => ok(w, format!("{n} Objekte kopiert."), vec![]),
        Err(e) => no(w, e),
    }
}

/// `edit.cut`: copy and delete the selection (one undo step).
pub fn cut(w: &mut Workspace) -> CommandOut {
    let page = w.view.sel_page();
    let n = match w.take_copy(true) {
        Ok(n) => n,
        Err(e) => return no(w, e),
    };
    let sel = w.sel_ids();
    w.doc.checkpoint();
    w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").delete_objects(page, &sel);
    w.view.clear_selection();
    w.doc.touch_all();
    ok(w, format!("{n} Objekte ausgeschnitten."), all_pages(w))
}

/// `edit.paste` and `edit.paste.orig`. `original`: same coordinates, else at the pointer (argument) or
/// offset by two grid steps. New devices get fresh tags, terminals the next numbers.
pub fn paste(w: &mut Workspace, arg: Option<&str>, original: bool) -> CommandOut {
    let Some(state) = w.view.clip() else { return no(w, "Die Zwischenablage ist leer (erst Strg+C oder Strg+X).") };
    let clip = state.clip.clone();
    let at = match parse_at(arg) {
        Ok(a) => a,
        Err(e) => return no(w, e),
    };
    let page = at.page.filter(|p| *p > 0).or(Some(w.view.page()).filter(|p| *p > 0)).unwrap_or(w.view.sel_page());
    if w.doc.session.as_ref().and_then(|s| s.doc(page)).is_none() {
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
    w.doc.checkpoint();
    let Some(r) = w.doc.session.as_mut().and_then(|s| s.paste(page, &clip, dx, dy)) else {
        w.doc.drop_checkpoint();
        return no(w, "Einfügen nicht möglich.");
    };
    let s = w.doc.session.as_mut().expect("Schema offen: das Blatt wurde weiter oben gelesen");
    // "Neue Kennzeichen beim Einfügen" (setting): off = the copy keeps the tag of the original
    let tags = if crate::base::settings::retag() { s.retag_pasted(page, &r) } else { 0 };
    let terms = s.number_pasted_terminals(page, &r);
    w.select_ids(page, r);
    w.doc.touch_all();
    let mut m = if original { "An der Originalposition eingefügt".to_string() } else { "Eingefügt".to_string() };
    if tags > 0 {
        m.push_str(&format!(", {tags} Gerät(e) mit neuem Kennzeichen"));
    }
    if terms > 0 {
        m.push_str(&format!(", {terms} Klemme(n) weiter nummeriert"));
    }
    m.push('.');
    let pages = all_pages(w);
    w.view.go_to(crate::draw::xlink::Goto { page, selection: w.sel_ids(), message: m.clone(), ..Default::default() });
    ok(w, m, pages)
}
