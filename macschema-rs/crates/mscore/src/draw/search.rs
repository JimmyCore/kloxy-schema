//! Suchen und Ersetzen über alle Blätter (aus `msedit::sheet::ops`, ohne Oberfläche) und „Text der Auswahl ändern“ (F2).
//!
//! `Workspace::search` liefert die Trefferliste (Blatt, Objekt, Text, Zeichenposition, Blattpunkt); die Befehle
//! `edit.find` (Treffer wählen und anspringen) und `edit.replace` (einen Treffer oder alle ersetzen) nehmen ihre Angaben
//! zeilenweise als `schlüssel=wert` (der Suchtext darf `;` enthalten):
//!
//! * `suche`, `ersatz`, `gross=ja` (Gross/Klein beachten), `ganz=ja` (nur ganzer Text)
//! * `seite` und `objekt`: genau dieser Treffer; sonst `nr` (ab 0) in der Trefferliste, bei `edit.replace` ohne beides `alle`
//!
//! Ersetzt wird nicht in Formularfeldern (Schriftfeld: kommt aus den Projektdaten), nicht in gesperrten Objekten.
//! Ein Ersetzen ist ein Rückgängig-Schritt; ohne Wirkung wird er zurückgenommen.

use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use serde::{Deserialize, Serialize};

/// Obergrenze der Trefferliste (die Oberfläche zeigt sie in einer festen Liste).
pub const MAX_HITS: usize = 1000;

#[derive(Deserialize, Serialize, Default, Clone, Debug)]
pub struct SearchQuery {
    pub text: String,
    /// Gross und Klein unterscheiden
    #[serde(default)]
    pub case: bool,
    /// nur ganzer Text (ohne Leerraum am Rand)
    #[serde(default)]
    pub whole: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct SearchHit {
    pub page: i64,
    pub obj: kxmodel::ElementId,
    pub kind: String,
    /// ganzer Text des Objekts
    pub text: String,
    /// Zeichenposition des ersten Treffers im Text
    pub start: usize,
    pub len: usize,
    /// Mitte des Objekts auf dem Blatt
    pub at: Option<[f64; 2]>,
    /// lässt sich ersetzen (kein Formularfeld, nicht gesperrt)
    pub replaceable: bool,
}

#[derive(Serialize, Default, Clone, Debug)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub truncated: bool,
}

/// Was F2 ändert: ein freier Text oder das Kennzeichen eines Geräts.
#[derive(Serialize, Clone, Debug)]
pub struct RenameTarget {
    /// "text" oder "tag"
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

/// Zeichenposition des ersten Treffers ab `from`.
fn find_chars(text: &[char], pat: &[char], case: bool, from: usize) -> Option<usize> {
    if pat.is_empty() || text.len() < pat.len() {
        return None;
    }
    (from..=text.len() - pat.len()).find(|&i| pat.iter().enumerate().all(|(k, p)| fold(text[i + k], case) == fold(*p, case)))
}

/// Erster Treffer in `text`: Zeichenposition und Länge.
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

/// Alle Treffer in `text` durch `repl` ersetzt; `None` = nichts gefunden.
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

/// Treffer auf einem Blatt vor der Auswertung: Objekt, Art, Text, Beginn und Länge des Treffers, Mitte des Objekts.
type FoundText = (kxmodel::ElementId, String, String, usize, usize, Option<[f64; 2]>);

impl Workspace {
    fn text_replaceable(&self, page: i64, obj: kxmodel::ElementId, kind: &str) -> bool {
        !kind.starts_with("Feld") && !self.locked_set(page).contains(&obj) && !self.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| d.obj(obj)).map(|o| o.is_locked()).unwrap_or(true)
    }

    /// Trefferliste über alle Blätter (Reihenfolge: Blatt, Objekt).
    pub fn search(&mut self, q: &SearchQuery) -> SearchResult {
        let mut res = SearchResult::default();
        if q.text.is_empty() || self.session.is_none() {
            return res;
        }
        let nums: Vec<i64> = self.session.as_ref().expect("Schema offen: weiter oben in dieser Funktion geprüft").page_list().iter().map(|p| p.0).collect();
        'pages: for n in nums {
            if self.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft").ensure_loaded(n).is_err() {
                continue;
            }
            let found: Vec<FoundText> = self
                .session
                .as_ref()
                .and_then(|s| Some((s.doc(n)?, s.model(n)?)))
                .map(|(d, m)| {
                    d.objects
                        .iter()
                        .zip(&m.order)
                        .filter_map(|(o, &i)| {
                            let t = o.text()?;
                            let (start, len) = locate(&t, q)?;
                            let at = o.bbox().map(|b| [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]);
                            Some((i, msformat::model::kind_name(&m, i), t, start, len, at))
                        })
                        .collect()
                })
                .unwrap_or_default();
            for (obj, kind, text, start, len, at) in found {
                if res.hits.len() >= MAX_HITS {
                    res.truncated = true;
                    break 'pages;
                }
                let replaceable = self.text_replaceable(n, obj, &kind);
                res.hits.push(SearchHit { page: n, obj, kind, text, start, len, at, replaceable });
            }
        }
        res
    }

    /// Objekt `obj` von `page` wählen und die Ansicht dorthin bitten.
    fn show_hit(&mut self, page: i64, obj: kxmodel::ElementId, message: String) {
        let b = self.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| d.obj(obj)).and_then(|o| o.bbox());
        self.select_ids(page, vec![obj]);
        self.goto = Some(crate::draw::xlink::Goto {
            page,
            selection: vec![obj],
            focus: b.map(|b| [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]),
            flash: b.map(|b| [b[0] - 4.0, b[1] - 4.0, b[2] + 4.0, b[3] + 4.0]),
            scroll: true,
            message,
            ..Default::default()
        });
    }

    /// Was F2 ändert: das Kennzeichen des ersten gewählten Geräts, sonst der erste gewählte freie Text.
    pub fn rename_target(&self) -> Option<RenameTarget> {
        let m = self.session.as_ref()?.model(self.sel_page)?;
        let mut text = None;
        for i in self.sel_ids() {
            match m.what(i) {
                kxmodel::What::Device { dev, part: kxmodel::DevPart::Text(kxmodel::Field::Tag) } => {
                    let t = m.devices[*dev].texts.iter().find(|t| t.id == i).map(|t| t.text.replace('\n', " ")).unwrap_or_default();
                    return Some(RenameTarget { kind: "tag", idx: i, text: t });
                }
                kxmodel::What::Text(k) if text.is_none() && !self.locked_set(self.sel_page).contains(&i) => {
                    text = m.texts.get(*k).map(|t| RenameTarget { kind: "text", idx: i, text: t.text.clone() });
                }
                _ => {}
            }
        }
        // ein Gerät ohne gewähltes Kennzeichenfeld: das Feld seiner Gruppe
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

/// Angaben eines Befehls: zeilenweise `schlüssel=wert`.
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

/// `edit.find`: einen Treffer wählen und anspringen.
pub fn find(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = match parse(arg) {
        Ok(a) => a,
        Err(e) => return out(w, false, e, vec![]),
    };
    // genau dieser Treffer
    if let (Some(p), Some(o)) = (a.page, a.obj) {
        let exists = w.session.as_ref().and_then(|s| s.doc(p)).and_then(|d| d.obj(o)).map(|o| o.text().is_some()).unwrap_or(false);
        if !exists {
            return out(w, false, "Der Treffer gibt es nicht mehr.", vec![]);
        }
        w.show_hit(p, o, format!("Blatt {p}, Objekt {}", msformat::model::handle(o)));
        return out(w, true, format!("Blatt {p}"), vec![]);
    }
    if a.query.text.is_empty() {
        return out(w, false, "Kein Suchtext angegeben.", vec![]);
    }
    let r = w.search(&a.query);
    if r.hits.is_empty() {
        return out(w, false, "Keine Treffer.", vec![]);
    }
    let n = a.nr.unwrap_or(0) % r.hits.len();
    let h = r.hits[n].clone();
    let m = format!("Treffer {} von {}{}: Blatt {}", n + 1, r.hits.len(), if r.truncated { "+" } else { "" }, h.page);
    w.show_hit(h.page, h.obj, m.clone());
    out(w, true, m, vec![])
}

/// `edit.replace`: einen Treffer (`seite` und `objekt`) oder alle ersetzen.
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
    // Kandidaten: ein Objekt oder alle Treffer
    let targets: Vec<(i64, kxmodel::ElementId)> = match (a.page, a.obj) {
        (Some(p), Some(o)) => vec![(p, o)],
        _ => w.search(&a.query).hits.into_iter().filter(|h| h.replaceable).map(|h| (h.page, h.obj)).collect(),
    };
    if targets.is_empty() {
        return out(w, false, "Keine Treffer zum Ersetzen.", vec![]);
    }
    w.checkpoint();
    let mut count = 0;
    let mut last = None;
    for (p, o) in targets {
        let Some(obj) = w.session.as_ref().and_then(|s| s.doc(p)).and_then(|d| d.obj(o)) else { continue };
        let kind = w.session.as_ref().and_then(|s| s.model(p)).map(|m| msformat::model::kind_name(&m, o)).unwrap_or_default();
        // der Text kann sich durch ein früheres Ersetzen schon geändert haben (Kennzeichen erscheinen mehrfach)
        let Some(cur) = obj.text() else { continue };
        if !w.text_replaceable(p, o, &kind) {
            continue;
        }
        let Some(new) = replaced(&cur, &a.query, &a.repl) else { continue };
        if new == cur {
            continue;
        }
        w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").set_object_text(p, o, &new);
        count += 1;
        last = Some((p, o));
    }
    if count == 0 {
        w.drop_checkpoint();
        return out(w, false, "Nichts ersetzt (Formularfelder und gesperrte Objekte bleiben unverändert).", vec![]);
    }
    w.touch_all();
    let pages: Vec<i64> = w.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default();
    if let (Some((p, o)), true) = (last, a.obj.is_some()) {
        w.show_hit(p, o, "Ersetzt".into());
    } else {
        w.selection.clear();
    }
    out(w, true, if count == 1 { "1 Text ersetzt.".to_string() } else { format!("{count} Texte ersetzt.") }, pages)
}
