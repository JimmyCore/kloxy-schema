//! The core's clipboard: copy, cut, paste (at the pointer or at the original position).
//! The logic is in the stores (`kxewf::session::{copy, paste}`, `kxkxp::store::Project::{copy, paste}`); here are
//! selection, undo and the follow-up of the pasted devices (fresh tags, terminal numbers counted on).
//!
//! Commands: `edit.copy`, `edit.cut`, `edit.paste` (argument `seite=12;x=100;y=200`: lower left corner at the pointer,
//! else offset by two grid steps), `edit.paste.orig` (same coordinates on the page shown).
//! Every change is one undo step; while an AI proposal is open it is blocked (`BLOCKED`).

use crate::base::geometry::snap_grid;
use crate::commands::CommandOut;
use crate::out::{no, ok};
use crate::workspace::Workspace;
use kxewf::session::Clipboard;

/// What was copied, in the format of the schematic it came from.
#[derive(Clone)]
pub enum Clip {
    Ewf(Clipboard),
    Kloxy(kxkxp::store::Clip),
}

impl Clip {
    fn len(&self) -> usize {
        match self {
            Clip::Ewf(c) => c.objs.len(),
            Clip::Kloxy(c) => c.len(),
        }
    }

    pub(crate) fn bbox(&self) -> [f64; 4] {
        match self {
            Clip::Ewf(c) => c.bbox,
            Clip::Kloxy(c) => c.bbox,
        }
    }
}

/// What the core holds in the clipboard.
pub struct ClipState {
    pub clip: Clip,
    /// page it was copied from
    pub from: i64,
    /// made by cutting
    pub cut: bool,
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
        self.view.clip().map(|c| c.clip.len())
    }

    /// The selection as a clip, with its sheet; devices come along complete. `Err` = message.
    pub(crate) fn clip_of_selection(&self) -> Result<(i64, Clip), String> {
        if self.view.selection().is_empty() {
            return Err("Nichts gewählt.".into());
        }
        let page = self.view.sel_page();
        let sel = self.sel_ids();
        let clip = match (&self.doc.session, &self.doc.kloxy) {
            (Some(s), _) => s.copy(page, &sel).map(Clip::Ewf),
            (None, Some(k)) => k.sheet_numbered(page).and_then(|sheet| k.copy(sheet, &sel)).map(Clip::Kloxy),
            _ => return Err("Kein Schema geöffnet.".into()),
        }
        .ok_or("Kopieren nicht möglich.")?;
        if clip.len() == 0 {
            return Err("Nichts gewählt.".into());
        }
        Ok((page, clip))
    }

    /// Selection into the clipboard. `Err` = message.
    fn take_copy(&mut self, cut: bool) -> Result<usize, String> {
        let (page, clip) = self.clip_of_selection()?;
        let n = clip.len();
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

/// `mod.copy`: the selection once more, 20 pt to the right and up, as a paste makes it; the clipboard stays.
pub fn duplicate(w: &mut Workspace) -> CommandOut {
    let (page, clip) = match w.clip_of_selection() {
        Ok(c) => c,
        Err(e) => return no(w, e),
    };
    let fresh = crate::base::settings::retag();
    let made = paste_clip(w, page, &clip, &[[20.0, -20.0]], fresh);
    match made {
        Ok((new, _, _)) => {
            w.select_ids(page, new);
            w.doc.touch_all();
            ok(w, "Kopie eingefügt (20 pt versetzt).", vec![page])
        }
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
    if let Err(e) = w.doc.edit(page, |s| kxsdk::ops::delete(s, page, &sel)) {
        return no(w, e.to_string());
    }
    w.view.clear_selection();
    w.doc.touch_all();
    ok(w, format!("{n} Objekte ausgeschnitten."), w.doc.loaded_pages())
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
    if w.doc.model(page).is_none() {
        return no(w, "Kein Blatt zum Einfügen gewählt.");
    }
    let (grid, zero) = w.doc.grid_of(page);
    let bbox = clip.bbox();
    let (dx, dy) = if original {
        (0.0, 0.0)
    } else if let (Some(x), Some(y)) = (at.x, at.y) {
        let snap = |p: [f64; 2]| if w.grid_snap() { snap_grid(p, zero, grid) } else { p };
        let (c, a) = (snap([x, y]), snap([bbox[0], bbox[1]]));
        (c[0] - a[0], c[1] - a[1])
    } else {
        (2.0 * grid, -2.0 * grid)
    };
    // "Neue Kennzeichen beim Einfügen" (setting): off = the copy keeps the tag of the original
    let fresh = crate::base::settings::retag();
    let pasted = paste_clip(w, page, &clip, &[[dx, dy]], fresh);
    let (new, tags, terms) = match pasted {
        Ok(p) => p,
        Err(e) => return no(w, e),
    };
    w.select_ids(page, new);
    w.doc.touch_all();
    let mut m = if original { "An der Originalposition eingefügt".to_string() } else { "Eingefügt".to_string() };
    if tags > 0 {
        m.push_str(&format!(", {tags} Gerät(e) mit neuem Kennzeichen"));
    }
    if terms > 0 {
        m.push_str(&format!(", {terms} Klemme(n) weiter nummeriert"));
    }
    m.push('.');
    let pages = w.doc.loaded_pages();
    w.view.go_to(crate::draw::xlink::Goto { page, selection: w.sel_ids(), message: m.clone(), ..Default::default() });
    ok(w, m, pages)
}

const OTHER_FORMAT: &str = "Die Zwischenablage stammt aus einem Schema im anderen Format.";

/// What a paste made: the new elements, devices with a new tag, terminals numbered on.
pub(crate) type Made = (Vec<kxmodel::ElementId>, usize, usize);

/// Pastes `clip` once for every offset of `at` on page `page`, all in one undo step; with `fresh` the copies of
/// devices still placed elsewhere get new tags. Terminals are numbered on.
pub(crate) fn paste_clip(w: &mut Workspace, page: i64, clip: &Clip, at: &[[f64; 2]], fresh: bool) -> Result<Made, String> {
    match clip {
        Clip::Ewf(clip) => paste_ewf(w, page, clip, at, fresh),
        Clip::Kloxy(clip) => paste_kloxy(w, page, clip, at, fresh),
    }
}

/// [`paste_clip`] of an EWF clip on the EWF session.
fn paste_ewf(w: &mut Workspace, page: i64, clip: &Clipboard, at: &[[f64; 2]], fresh: bool) -> Result<Made, String> {
    if w.doc.session.is_none() {
        return Err(OTHER_FORMAT.into());
    }
    w.doc.checkpoint();
    let s = w.doc.session.as_mut().ok_or(OTHER_FORMAT)?;
    let (mut new, mut tags, mut terms) = (Vec::new(), 0, 0);
    for by in at {
        let Some(r) = s.paste(page, clip, by[0], by[1]) else { break };
        tags += if fresh { s.retag_pasted(page, &r) } else { 0 };
        terms += s.number_pasted_terminals(page, &r);
        new.extend(r);
    }
    if new.is_empty() {
        w.doc.drop_checkpoint();
        return Err("Einfügen nicht möglich.".into());
    }
    Ok((new, tags, terms))
}

/// [`paste_clip`] of a kloxy clip on the kloxy project.
fn paste_kloxy(w: &mut Workspace, page: i64, clip: &kxkxp::store::Clip, at: &[[f64; 2]], fresh: bool) -> Result<Made, String> {
    if w.doc.kloxy.is_none() {
        return Err(OTHER_FORMAT.into());
    }
    let done = w.doc.edit_kloxy(page, false, |k| {
        let sheet = k.sheet_numbered(page).ok_or(kxmodel::edit::EditError::Refused("Kein Blatt zum Einfügen gewählt.".into()))?;
        let (mut new, mut tags, mut terms) = (Vec::new(), 0, 0);
        for by in at {
            let p = k.paste(sheet, clip, *by, fresh)?;
            new.extend(p.new);
            tags += p.retagged;
            terms += p.numbered;
        }
        Ok((new, tags, terms))
    });
    done.map(|d| d.value).map_err(|e| e.to_string())
}
