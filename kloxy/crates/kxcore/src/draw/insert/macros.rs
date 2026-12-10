//! Macros: save the selection as `.ewd` (also for own nets) and insert a macro.

use super::rails::{macro_dir, resolve_file, safe_name};
use super::P;
use crate::commands::CommandOut;
use crate::out::{no, ok};
use crate::workspace::Workspace;
use kxewf::session::Session;
use std::path::Path;

/// Counterpart of `insert.net` (own:) and `insert.macro`: saves the selection (for nets without a selection the sheet without
/// form) as `.ewd`. `dir` = `net_dir()` or `macro_dir()`. No undo step, the schematic stays unchanged.
pub fn save_objects(w: &mut Workspace, dir: &Path, name: &str, whole_page_if_empty: bool) -> CommandOut {
    save_objects_with(w, dir, name, whole_page_if_empty, false)
}

/// Windows does not allow file names like `CON`, `NUL`, `COM1` (not even with an extension): a macro with such a name could
/// not be created or never be deleted again.
fn reserved_name(name: &str) -> bool {
    let stem = name.trim().split('.').next().unwrap_or("").trim().to_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit() && stem.as_bytes()[3] != b'0')
}

/// Like [`save_objects`]; `overwrite`: a file of the same name in the folder is replaced (else refused).
pub fn save_objects_with(w: &mut Workspace, dir: &Path, name: &str, whole_page_if_empty: bool, overwrite: bool) -> CommandOut {
    let page = w.view.sel_page();
    if safe_name(name).is_empty() {
        return no(w, "Kein Name angegeben.");
    }
    if reserved_name(&safe_name(name)) || safe_name(name).ends_with(['.', ' ']) || safe_name(name).chars().any(|c| c.is_control()) || safe_name(name).chars().count() > 100 {
        return no(w, format!("Der Name „{}“ ist als Dateiname nicht möglich (Windows-Gerätename, Punkt oder Leerzeichen am Ende, Steuerzeichen oder zu lang).", safe_name(name)));
    }
    let objs: Vec<kxmodel::ElementId> = if !w.view.selection().is_empty() {
        w.sel_ids()
    } else if whole_page_if_empty {
        let s = w.doc.session.as_ref();
        s.and_then(|s| s.doc(page).zip(s.model(page))).map(|(d, m)| d.objects.iter().zip(&m.order).filter(|(o, _)| !o.is_locked()).map(|(_, id)| *id).collect()).unwrap_or_default()
    } else {
        vec![]
    };
    if objs.is_empty() {
        return no(w, "Erst die Objekte wählen, die gespeichert werden sollen.");
    }
    let path = dir.join(format!("{}.ewd", safe_name(name)));
    if path.exists() && !overwrite {
        return no(w, format!("„{}“ gibt es schon. Zum Ersetzen ueberschreiben=ja angeben (oder einen anderen Namen wählen).", safe_name(name)));
    }
    let r = std::fs::create_dir_all(dir).and_then(|_| w.doc.session.as_ref().map(|s| s.save_macro(page, &objs, &path)).unwrap_or(Ok(0)));
    match r {
        Ok(n) => ok(w, format!("„{}“ gespeichert ({n} Objekte).", safe_name(name)), vec![]),
        Err(e) => no(w, format!("Speichern fehlgeschlagen: {e}")),
    }
}

/// `insert.macro`: inserts a macro. Argument: path of an `.ewd` file or name of a company macro
/// (`<company>/Makros/<name>.ewd`); optionally `@x,y` at the end: lower left corner of the macro at this place (rounded to the
/// grid), else at the drawn place.
pub fn insert_macro(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let a = arg.map(str::trim).unwrap_or("");
    if a.is_empty() {
        return no(w, "Kein Makro angegeben.");
    }
    let (name, at) = match a.rsplit_once('@') {
        Some((n, xy)) => match xy
            .split_once(',')
            .map(|(x, y)| (crate::base::num::parse_f64(x), crate::base::num::parse_f64(y), crate::base::num::is_nonfinite_number(x) || crate::base::num::is_nonfinite_number(y)))
        {
            Some((Some(x), Some(y), _)) => (n.trim(), Some([x, y])),
            Some((_, _, true)) => return no(w, format!("Stelle „{}“ ist keine endliche Zahl.", xy.trim())),
            _ => (a, None),
        },
        None => (a, None),
    };
    let Some(path) = resolve_file(&macro_dir(), name) else { return no(w, format!("Makro „{name}“ nicht gefunden (Ordner {}).", macro_dir().display())) };
    let page = w.view.sel_page();
    apply_macro_at(w, page, &path, at)
}

/// Inserts a macro from a file; `at` = place for the lower left corner, `None` = as drawn. New devices get
/// fresh tags, terminals the next numbers. One undo step.
pub fn apply_macro_at(w: &mut Workspace, page: i64, path: &Path, at: Option<P>) -> CommandOut {
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let clip = match Session::macro_clipboard(path) {
        Ok(c) => c,
        Err(e) => return no(w, format!("Makro konnte nicht geladen werden: {e}")),
    };
    let (dx, dy) = match at {
        Some(p) => {
            let (g, _) = w.doc.grid_of(page);
            let g = g.max(1.0);
            let snap = |v: f64| (v / g).round() * g;
            (snap(p[0]) - clip.bbox[0], snap(p[1]) - clip.bbox[1])
        }
        None => (0.0, 0.0),
    };
    w.doc.checkpoint();
    let Some(r) = w.doc.session.as_mut().and_then(|s| s.paste(page, &clip, dx, dy)) else {
        w.doc.drop_checkpoint();
        return no(w, "Einfügen nicht möglich.");
    };
    let s = w.doc.session.as_mut().expect("Schema offen: der Plan weiter oben kam aus derselben Sitzung");
    let tags = s.retag_pasted(page, &r);
    let terms = s.number_pasted_terminals(page, &r);
    w.select_ids(page, r);
    w.doc.touch_all();
    let mut m = format!("Makro {name} eingesetzt");
    if tags > 0 {
        m.push_str(&format!(", {tags} Gerät(e) mit neuem Kennzeichen"));
    }
    if terms > 0 {
        m.push_str(&format!(", {terms} Klemme(n) nummeriert"));
    }
    m.push('.');
    ok(w, m, w.doc.page_nums())
}
