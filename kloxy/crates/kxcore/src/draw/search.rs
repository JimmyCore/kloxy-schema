//! Find and replace over all pages and "change the text of the selection" (F2).
//!
//! `Workspace::search` gives the hit list (page, object, text, character position, page point); the commands
//! `edit.find` (select a hit and jump to it) and `edit.replace` (replace one hit or all) take their arguments
//! line by line as `key=value` (the search text may contain `;`):
//!
//! * `suche`, `ersatz`, `gross=ja` (match case), `ganz=ja` (whole text only)
//! * `seite` and `objekt`: exactly this hit; else `nr` (from 0) in the hit list, for `edit.replace` without both `alle`
//!
//! Nothing is replaced in form fields (title block: comes from the project data) or in locked objects.
//! A replace is one undo step; without effect it is taken back.

use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use serde::{Deserialize, Serialize};

/// Upper limit of the hit list (the UI shows it in a fixed list).
pub const MAX_HITS: usize = 1000;

#[derive(Deserialize, Serialize, Default, Clone, Debug)]
pub struct SearchQuery {
    pub text: String,
    /// match case
    #[serde(default)]
    pub case: bool,
    /// whole text only (without white space at the ends)
    #[serde(default)]
    pub whole: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct SearchHit {
    pub page: i64,
    pub obj: kxmodel::ElementId,
    pub kind: String,
    /// whole text of the object
    pub text: String,
    /// character position of the first hit in the text
    pub start: usize,
    pub len: usize,
    /// middle of the object on the page
    pub at: Option<[f64; 2]>,
    /// can be replaced (no form field, not locked)
    pub replaceable: bool,
}

#[derive(Serialize, Default, Clone, Debug)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub truncated: bool,
}

/// What F2 changes: a free text or the tag of a device.
#[derive(Serialize, Clone, Debug)]
pub struct RenameTarget {
    /// "text" or "tag"
    pub kind: &'static str,
    pub idx: kxmodel::ElementId,
    pub text: String,
}

fn fold(c: char, case: bool) -> char {
    if case {
        c
    } else {
        c.to_lowercase().next().unwrap_or(c)
    }
}

/// Character position of the first hit from `from`.
fn find_chars(text: &[char], pat: &[char], case: bool, from: usize) -> Option<usize> {
    if pat.is_empty() || text.len() < pat.len() {
        return None;
    }
    (from..=text.len() - pat.len()).find(|&i| pat.iter().enumerate().all(|(k, p)| fold(text[i + k], case) == fold(*p, case)))
}

/// First hit in `text`: character position and length.
fn locate(text: &str, q: &SearchQuery) -> Option<(usize, usize)> {
    let pat: Vec<char> = q.text.chars().collect();
    if q.whole {
        let t = text.trim();
        let lead = text.chars().count() - text.trim_start().chars().count();
        let tc: Vec<char> = t.chars().collect();
        return (tc.len() == pat.len() && find_chars(&tc, &pat, q.case, 0) == Some(0)).then_some((lead, pat.len()));
    }
    let tc: Vec<char> = text.chars().collect();
    find_chars(&tc, &pat, q.case, 0).map(|i| (i, pat.len()))
}

/// All hits in `text` replaced by `repl`; `None` = nothing found.
fn replaced(text: &str, q: &SearchQuery, repl: &str) -> Option<String> {
    let pat: Vec<char> = q.text.chars().collect();
    if q.whole {
        return locate(text, q).map(|_| repl.to_string());
    }
    let tc: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let (mut at, mut any) = (0, false);
    while let Some(i) = find_chars(&tc, &pat, q.case, at) {
        out.extend(&tc[at..i]);
        out.push_str(repl);
        at = i + pat.len();
        any = true;
    }
    if !any {
        return None;
    }
    out.extend(&tc[at..]);
    Some(out)
}

/// A text of a sheet as the search sees it.
struct PageText {
    id: kxmodel::ElementId,
    kind: &'static str,
    text: String,
    /// part of the form or of a locked device: never replaced
    fixed: bool,
}

/// What a device text is, in the hit list.
fn field_kind(f: &kxmodel::Field) -> &'static str {
    match f {
        kxmodel::Field::Tag => "Kennzeichen",
        kxmodel::Field::Desc => "Bezeichnung",
        kxmodel::Field::Type => "Typ",
        kxmodel::Field::Place => "Ort",
        kxmodel::Field::Location => "Verweislage",
        kxmodel::Field::Pin => "Anschluss",
        _ => "Gerätetext",
    }
}

/// Every text of the sheet in drawing order: free texts, texts of devices (locked ones too) with their pins, device
/// texts outside a group, form fields.
fn page_texts(m: &kxmodel::Sheet) -> Vec<PageText> {
    let mut v: Vec<PageText> = m.texts.iter().map(|t| PageText { id: t.id, kind: "Text", text: t.text.clone(), fixed: false }).collect();
    for (d, fixed) in m.devices.iter().map(|d| (d, false)).chain(m.locked_devices.iter().map(|d| (d, true))) {
        v.extend(d.texts.iter().map(|t| PageText { id: t.id, kind: field_kind(&t.field), text: t.text.clone(), fixed }));
    }
    v.extend(m.loose_texts.iter().map(|t| PageText { id: t.id, kind: field_kind(&t.field), text: t.text.clone(), fixed: false }));
    v.extend(m.form_items.iter().filter_map(|f| Some(PageText { id: f.id, kind: "Formularfeld", text: f.text.clone()?, fixed: true })));
    v.sort_by_key(|t| m.pos_of(t.id));
    v
}

impl Document {
    /// Hit list over all pages (order: page, then drawing order), on either store.
    pub fn search(&mut self, q: &SearchQuery) -> SearchResult {
        let mut res = SearchResult::default();
        if q.text.is_empty() {
            return res;
        }
        'pages: for n in self.page_nums() {
            if let Some(s) = self.session.as_mut() {
                if s.ensure_loaded(n).is_err() {
                    continue;
                }
            }
            let Some(m) = self.model(n) else { continue };
            let found: Vec<(PageText, usize, usize)> = page_texts(&m).into_iter().filter_map(|t| locate(&t.text, q).map(|(start, len)| (t, start, len))).collect();
            if found.is_empty() {
                continue;
            }
            let locked = self.locked_set(n);
            let looks = self.appearances(n);
            for (t, start, len) in found {
                if res.hits.len() >= MAX_HITS {
                    res.truncated = true;
                    break 'pages;
                }
                let at = looks.get(&t.id).and_then(|a| a.outline.or(a.text_box)).map(|b| [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]);
                let replaceable = !t.fixed && !locked.contains(&t.id);
                res.hits.push(SearchHit { page: n, obj: t.id, kind: t.kind.to_string(), text: t.text, start, len, at, replaceable });
            }
        }
        res
    }

    /// The text `obj` of page `page` and whether it may be replaced (no form field, not locked).
    fn page_text(&self, page: i64, obj: kxmodel::ElementId) -> Option<(String, bool)> {
        let m = self.model(page)?;
        let t = page_texts(&m).into_iter().find(|t| t.id == obj)?;
        let replaceable = !t.fixed && !self.locked_set(page).contains(&obj);
        Some((t.text, replaceable))
    }
}

impl Workspace {
    /// Selects object `obj` of `page` and asks the view to go there.
    fn show_hit(&mut self, page: i64, obj: kxmodel::ElementId, message: String) {
        let b = self.doc.appearances(page).get(&obj).and_then(|a| a.outline.or(a.text_box));
        self.select_ids(page, vec![obj]);
        self.view.go_to(crate::draw::xlink::Goto {
            page,
            selection: vec![obj],
            focus: b.map(|b| [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]),
            flash: b.map(|b| [b[0] - 4.0, b[1] - 4.0, b[2] + 4.0, b[3] + 4.0]),
            scroll: true,
            message,
            ..Default::default()
        });
    }

    /// What F2 changes: the tag of the first selected device, else the first selected free text.
    pub fn rename_target(&self) -> Option<RenameTarget> {
        let m = self.doc.model(self.view.sel_page())?;
        let mut text = None;
        for i in self.sel_ids() {
            match m.what(i) {
                kxmodel::What::Device { dev, part: kxmodel::DevPart::Text(kxmodel::Field::Tag) } => {
                    let t = m.devices[*dev].texts.iter().find(|t| t.id == i).map(|t| t.text.replace('\n', " ")).unwrap_or_default();
                    return Some(RenameTarget { kind: "tag", idx: i, text: t });
                }
                kxmodel::What::Text(k) if text.is_none() && !self.doc.locked_set(self.view.sel_page()).contains(&i) => {
                    text = m.texts.get(*k).map(|t| RenameTarget { kind: "text", idx: i, text: t.text.clone() });
                }
                _ => {}
            }
        }
        // a device without a selected tag field: the field of its group
        if text.is_none() {
            for i in self.sel_ids() {
                if let Some(t) = m.device_of(i).and_then(|d| d.text(&kxmodel::Field::Tag)) {
                    return Some(RenameTarget { kind: "tag", idx: t.id, text: t.text.replace('\n', " ") });
                }
            }
        }
        text
    }
}

/// Arguments of a command: line by line `key=value`.
#[derive(Default)]
struct Args {
    query: SearchQuery,
    repl: String,
    page: Option<i64>,
    obj: Option<kxmodel::ElementId>,
    nr: Option<usize>,
}

fn parse(arg: Option<&str>) -> Result<Args, String> {
    let mut a = Args::default();
    for line in arg.unwrap_or("").lines().filter(|l| !l.trim().is_empty()) {
        let (k, v) = line.split_once('=').ok_or_else(|| format!("Ungültige Angabe „{line}“."))?;
        match k.trim() {
            "suche" => a.query.text = v.to_string(),
            "ersatz" => a.repl = v.to_string(),
            "gross" => a.query.case = v.trim() == "ja",
            "ganz" => a.query.whole = v.trim() == "ja",
            "seite" => a.page = Some(v.trim().parse().map_err(|_| "Ungültige Seite.".to_string())?),
            "objekt" => a.obj = Some(crate::plant::inspector::obj_of(v).ok_or_else(|| "Ungültiges Objekt.".to_string())?),
            "nr" => a.nr = Some(v.trim().parse().map_err(|_| "Ungültige Trefferzahl.".to_string())?),
            other => return Err(format!("Unbekannte Angabe „{other}“.")),
        }
    }
    Ok(a)
}

/// `edit.find`: selects a hit and jumps to it.
pub fn find(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = match parse(arg) {
        Ok(a) => a,
        Err(e) => return out(w, false, e, vec![]),
    };
    // exactly this hit
    if let (Some(p), Some(o)) = (a.page, a.obj) {
        if w.doc.page_text(p, o).is_none() {
            return out(w, false, "Der Treffer gibt es nicht mehr.", vec![]);
        }
        w.show_hit(p, o, format!("Blatt {p}, Objekt {}", kxewf::model::handle(o)));
        return out(w, true, format!("Blatt {p}"), vec![]);
    }
    if a.query.text.is_empty() {
        return out(w, false, "Kein Suchtext angegeben.", vec![]);
    }
    let r = w.doc.search(&a.query);
    if r.hits.is_empty() {
        return out(w, false, "Keine Treffer.", vec![]);
    }
    let n = a.nr.unwrap_or(0) % r.hits.len();
    let h = r.hits[n].clone();
    let m = format!("Treffer {} von {}{}: Blatt {}", n + 1, r.hits.len(), if r.truncated { "+" } else { "" }, h.page);
    w.show_hit(h.page, h.obj, m.clone());
    out(w, true, m, vec![])
}

/// `edit.replace`: replaces one hit (`seite` and `objekt`) or all.
pub fn replace(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = match parse(arg) {
        Ok(a) => a,
        Err(e) => return out(w, false, e, vec![]),
    };
    if a.query.text.is_empty() {
        return out(w, false, "Kein Suchtext angegeben.", vec![]);
    }
    if a.query.text == a.repl {
        return out(w, false, "Suchtext und Ersatz sind gleich.", vec![]);
    }
    // candidates: one object or all hits
    let targets: Vec<(i64, kxmodel::ElementId)> = match (a.page, a.obj) {
        (Some(p), Some(o)) => vec![(p, o)],
        _ => w.doc.search(&a.query).hits.into_iter().filter(|h| h.replaceable).map(|h| (h.page, h.obj)).collect(),
    };
    if targets.is_empty() {
        return out(w, false, "Keine Treffer zum Ersetzen.", vec![]);
    }
    // the new texts first: an earlier replace may change a text again (tags appear several times)
    let mut plan: Vec<(i64, kxmodel::ElementId, String)> = Vec::new();
    for (p, o) in targets {
        let Some((cur, true)) = w.doc.page_text(p, o) else { continue };
        let cur = plan.iter().rev().find(|x| x.0 == p && x.1 == o).map(|x| x.2.clone()).unwrap_or(cur);
        match replaced(&cur, &a.query, &a.repl) {
            Some(new) if new != cur => plan.push((p, o, new)),
            _ => {}
        }
    }
    let Some(&(first, _, _)) = plan.first() else { return out(w, false, "Nichts ersetzt (Formularfelder und gesperrte Objekte bleiben unverändert).", vec![]) };
    // a replaced tag stays as it is typed against the path rule
    let by_hand = plan.iter().any(|(p, o, _)| w.doc.is_tag_text(*p, *o));
    type Replaced = (Vec<(i64, kxmodel::ElementId)>, Vec<kxmodel::DeviceId>);
    let replace_all = |s: &mut dyn kxmodel::edit::Schematic| -> Result<Replaced, kxmodel::edit::EditError> {
        let (mut done, mut fixed) = (Vec::new(), Vec::new());
        for (p, o, new) in &plan {
            if let Ok(device) = kxsdk::ops::set_text_by_hand(s, *p, *o, new) {
                done.push((*p, *o));
                fixed.extend(device);
            }
        }
        Ok((done, fixed))
    };
    let done = if by_hand { w.edit_by_hand(first, replace_all) } else { w.doc.edit(first, |s| replace_all(s).map(|(done, _)| done)).map(|d| d.value) };
    let done = done.unwrap_or_default();
    let (count, last) = (done.len(), done.last().copied());
    if count == 0 {
        return out(w, false, "Nichts ersetzt (Formularfelder und gesperrte Objekte bleiben unverändert).", vec![]);
    }
    w.doc.touch_all();
    let pages = w.doc.page_nums();
    if let (Some((p, o)), true) = (last, a.obj.is_some()) {
        w.show_hit(p, o, "Ersetzt".into());
    } else {
        w.view.clear_selection();
    }
    out(w, true, if count == 1 { "1 Text ersetzt.".to_string() } else { format!("{count} Texte ersetzt.") }, pages)
}
