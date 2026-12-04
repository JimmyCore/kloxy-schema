//! Inspektor der Auswahl (Logik aus `msedit`: panels/inspector.rs, ohne Oberfläche).
//!
//! `inspect_full` liefert zur Auswahl die Abschnitte, die die rechte Spalte zeigt: Kopf (Art, Name), Gerät mit
//! Feldern, Anschlüssen, Kontaktspiegel und Verweisen, Text, Rahmen (Grösse), Position, Darstellung (Linie, Füllung),
//! bei Leitungen die Geometrie (nur lesend). Änderungen laufen über Befehle mit Argument (jede ein Rückgängig-Schritt):
//!
//! * `sel.set`   `blatt=N;ids=1,2,3` oder `blatt=N;sym=S`: Auswahl setzen (Gruppen werden ergänzt, Gesperrtes fällt weg)
//! * `obj.text`  erste Zeile Objektnummer (optional `N;seite=S`), danach der Text: Feld eines Geräts oder freier Text
//! * `obj.style` `attr=lsize;wert=0.5` (lsize, lkind, lcolor, fkind, fcolor, tsize, tjust) für die Auswahl
//! * `obj.pos`   `x=…;y=…`: linke untere Ecke der Auswahl setzen, Leitungen folgen
//! * `obj.size`  `obj=N;b=…;h=…`: Rahmen eines Rechtecks, Ovals, Bogens oder Texts
//!
//! Auswahl-Signatur: `obj.pos` und `obj.style` nehmen optional `obj=1,2,3;seite=S` (Objekte der Auswahl und Blatt),
//! `obj.text` und `obj.size` optional `seite=S`. Weicht die Signatur von der aktuellen Auswahl ab (die Oberfläche
//! übernimmt Eingaben erst beim Verlassen des Feldes, da kann die Auswahl schon eine andere sein), lehnt der Kern ab:
//! „Auswahl hat sich geändert“. Ohne Signatur (Befehlszeile) wirkt der Befehl auf die aktuelle Auswahl.
//! * `dev.type` (Artikeltyp) gehört zu `articles.rs`; der Inspektor ruft ihn auf

use crate::out::{out};
use crate::base::args::{get, parse_args};
use crate::commands::{CommandOut, Inspect};
use crate::draw::tools::{follow_route, Tool};
use crate::workspace::Workspace;
use msformat::session::nav::LinkTarget;
use msformat::session::objgeom::has_rect;
use msformat::style::{base_kind, Attr};
use msproject::geom::prim_bbox;
use serde::Serialize;
use std::collections::BTreeSet;

// ------------------------------------------------------------------ Daten

#[derive(Serialize, Clone, Debug)]
pub struct FieldRow {
    pub obj: usize,
    pub label: &'static str,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct PinRow {
    pub obj: usize,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct LinkRow {
    pub label: String,
    pub page: i64,
    pub sym: i64,
    pub at: Option<[f64; 2]>,
}

impl From<&LinkTarget> for LinkRow {
    fn from(t: &LinkTarget) -> Self {
        LinkRow { label: t.label.clone(), page: t.page, sym: t.sym, at: t.pt }
    }
}

/// Ein Gerät: Felder, Anschlüsse, Kontaktspiegel, Verweise.
#[derive(Serialize, Clone, Debug, Default)]
pub struct DevDetail {
    /// erstes Objekt der Gruppe
    pub first: usize,
    pub tag: String,
    /// Artikeltyp (`typ` des Symbols)
    pub typ: String,
    pub name: String,
    /// Symbolname und Art
    pub sub: String,
    pub lage: String,
    pub fields: Vec<FieldRow>,
    pub pins: Vec<PinRow>,
    /// Kontaktspiegel: (Platz, Lage des Kontakts oder „frei“)
    pub slots: Vec<(String, String)>,
    pub links: Vec<LinkRow>,
    /// Spule eines Schützkontakts: `Ok` = Lage, `Err` = keine Spule zugeordnet
    pub coil: Option<Result<String, ()>>,
    /// Projekt (.ewf): Artikeltyp ist änderbar
    pub project: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct TextDetail {
    pub obj: usize,
    pub text: String,
    pub size: f64,
    /// 0 links, 1 mittig, 2 rechts
    pub just: i32,
}

#[derive(Serialize, Clone, Debug)]
pub struct LineDetail {
    pub obj: usize,
    pub line: [f64; 4],
    /// Enden an freien Stellen (sonst an einem Geräteanschluss)
    pub free: [bool; 2],
    pub length: f64,
    pub angle: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct WireDetail {
    pub runs: usize,
    pub segments: usize,
    pub length: f64,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct StrokeDetail {
    pub lsize: Option<f64>,
    pub lkind: Option<String>,
    pub lcolor: Option<String>,
    /// Füllung nur, wenn alle gewählten Objekte geschlossen sind
    pub fill: bool,
    pub fkind: Option<i32>,
    pub fcolor: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Palette {
    pub dashes: Vec<(&'static str, &'static str)>,
    /// (Code, Name, Farbe als `#rrggbb`)
    pub colors: Vec<(&'static str, &'static str, &'static str)>,
}

/// Die Abschnitte des Inspektors zur Auswahl.
#[derive(Serialize, Clone, Debug, Default)]
pub struct InspectDetail {
    /// `device`, `wire`, `text`, `shape`, `point`, `many`, `other`
    pub kind: &'static str,
    /// Blatt und Objektnummern der Auswahl: die Oberfläche schickt sie mit jedem Änderungsbefehl mit (Auswahl-Signatur)
    pub page: i64,
    pub sel: Vec<usize>,
    pub title: String,
    pub sub: String,
    pub units: usize,
    pub n_dev: usize,
    pub n_line: usize,
    pub n_text: usize,
    pub n_shape: usize,
    pub n_point: usize,
    pub n_other: usize,
    pub bbox: Option<[f64; 4]>,
    pub device: Option<DevDetail>,
    pub text: Option<TextDetail>,
    /// Rahmen eines einzelnen Rechtecks, Ovals, Bogens oder Texts: Objekt und (x, y, b, h)
    pub rect: Option<(usize, [f64; 4])>,
    pub line: Option<LineDetail>,
    pub point: Option<[f64; 2]>,
    pub wire: Option<WireDetail>,
    pub stroke: Option<StrokeDetail>,
    pub palette: Palette,
}

const DASHES: &[(&str, &str)] = &[("0", "Durchgezogen"), ("13_3", "Gestrichelt"), ("16_3_1_3", "Strichpunkt"), ("5_3", "Kurz gestrichelt")];
/// Aderfarben wie im Schaltschrank (IEC 60445 und Praxis).
const COLORS: &[(&str, &str, &str)] = &[
    ("0", "Schwarz", "#000000"),
    ("&00C00000", "Rot", "#c00000"),
    ("&000050C8", "Blau", "#0050c8"),
    ("&007A4A1E", "Braun", "#7a4a1e"),
    ("&00808080", "Grau", "#808080"),
    ("&00008040", "Grün", "#008040"),
    ("&00E07000", "Orange", "#e07000"),
];

fn same<T: PartialEq + Clone>(v: &[T]) -> Option<T> {
    let f = v.first()?.clone();
    v.iter().all(|x| *x == f).then_some(f)
}

fn num(v: &str) -> Option<f64> {
    crate::base::num::parse_f64(v)
}

/// Zahl zu einem Schlüssel: fehlt er (oder ist leer), `Ok(None)`; steht dort etwas, das keine endliche Zahl ist (Text,
/// `nan`, `inf`), ein Fehler mit Meldung, damit nie ein halber Befehl mit dem Rest der Angaben läuft.
fn opt_num(a: &[(String, String)], keys: &[&str], what: &str) -> Result<Option<f64>, String> {
    match get(a, keys).map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => crate::base::num::parse_f64_for(what, v).map(Some),
    }
}

const STALE: &str = "Auswahl hat sich geändert";

/// Prüft die Auswahl-Signatur (`seite=S`, bei `with_ids` auch `obj=1,2,3`) gegen die aktuelle Auswahl.
/// `Some(Antwort)` = abgelehnt; fehlt die Signatur, wird nichts geprüft.
pub(crate) fn stale(w: &Workspace, a: &[(String, String)], with_ids: bool) -> Option<CommandOut> {
    if let Some(v) = get(a, &["seite", "blatt", "page"]) {
        if v.trim().parse::<i64>().ok() != Some(w.sel_page) {
            return Some(out(w, false, STALE, vec![]));
        }
    }
    if with_ids {
        if let Some(v) = get(a, &["obj"]) {
            let want: Option<BTreeSet<usize>> = v.split(',').map(|t| t.trim().parse::<usize>().ok()).collect();
            let have: BTreeSet<usize> = w.selection.iter().copied().collect();
            if want.as_ref() != Some(&have) {
                return Some(out(w, false, STALE, vec![]));
            }
        }
    }
    None
}

// ------------------------------------------------------------------ Lesen

/// Eigenschaften der Auswahl mit allen Abschnitten (`detail`); sonst wie `commands::inspect`.
pub fn inspect_full(w: &mut Workspace) -> Inspect {
    let mut i = crate::commands::inspect(w);
    i.detail = detail(w);
    i
}

pub(crate) fn detail(w: &mut Workspace) -> Option<InspectDetail> {
    let page = w.sel_page;
    if w.selection.is_empty() {
        return None;
    }
    let items = w.page_items(page);
    let sess = w.session.as_ref()?;
    let doc = sess.doc(page)?;
    let sel: Vec<usize> = w.selection.iter().copied().filter(|i| *i < doc.objects.len()).collect();
    if sel.is_empty() {
        return None;
    }
    let selset: BTreeSet<usize> = sel.iter().copied().collect();
    let mut d = InspectDetail { palette: Palette { dashes: DASHES.to_vec(), colors: COLORS.to_vec() }, kind: "other", page, sel: w.selection.clone(), ..Default::default() };
    // Umriss der ganzen Auswahl
    for it in items.iter() {
        if it.obj.map(|o| selset.contains(&o)).unwrap_or(false) {
            let b = prim_bbox(&it.prim);
            if b.iter().all(|v| v.is_finite()) {
                d.bbox = Some(match d.bbox {
                    Some(x) => [x[0].min(b[0]), x[1].min(b[1]), x[2].max(b[2]), x[3].max(b[3])],
                    None => b,
                });
            }
        }
    }
    // Einheiten: Geräte (Gruppen) und einzelne Objekte
    let groups = doc.groups();
    let mut seen_groups: BTreeSet<usize> = BTreeSet::new();
    let mut singles: Vec<usize> = Vec::new();
    for &i in &sel {
        match groups.iter().position(|(a, b)| *a <= i && i <= *b) {
            Some(g) => {
                seen_groups.insert(g);
            }
            None => singles.push(i),
        }
    }
    d.n_dev = seen_groups.len();
    let (mut lsizes, mut lkinds, mut lcolors, mut fkinds, mut fcolors) = (vec![], vec![], vec![], vec![], vec![]);
    let (mut stroke, mut fill): (Vec<usize>, Vec<usize>) = (vec![], vec![]);
    for &i in &singles {
        let o = &doc.objects[i];
        let k = o.kind();
        let base = base_kind(&k).to_string();
        match base.as_str() {
            "Line" if !k.ends_with("_arr") => d.n_line += 1,
            "Text" | "Feld" => d.n_text += 1,
            "Point" => d.n_point += 1,
            "Rect" | "RRect" | "Oval" | "Arc" | "Poly" | "Line" => d.n_shape += 1,
            _ => d.n_other += 1,
        }
        if matches!(base.as_str(), "Line" | "Rect" | "RRect" | "Oval" | "Arc" | "Poly") {
            stroke.push(i);
            lsizes.push((o.style.lsize() * 100.0).round() as i64);
            lkinds.push(o.style.lkind().to_string());
            lcolors.push(o.style.get(Attr::Lcolor).unwrap_or("0").to_string());
        }
        if matches!(base.as_str(), "Rect" | "RRect" | "Oval" | "Poly") {
            fill.push(i);
            fkinds.push(o.style.fkind());
            fcolors.push(o.style.get(Attr::Fcolor).unwrap_or("0").to_string());
        }
    }
    d.units = d.n_dev + d.n_line + d.n_text + d.n_shape + d.n_point + d.n_other;
    // nur Leitungen: Züge zählen (ein Zug aus mehreren Stücken ist eine Leitung)
    let mut wire_runs = 0;
    if seen_groups.is_empty() && !singles.is_empty() && d.n_line == singles.len() - d.n_point {
        let mut runs: Vec<Vec<usize>> = Vec::new();
        for &i in &singles {
            if doc.objects[i].kind() != "Line" || runs.iter().any(|r| r.contains(&i)) {
                continue;
            }
            runs.push(sess.wire_chain(page, i));
        }
        wire_runs = runs.len();
        let length: f64 = singles.iter().filter_map(|i| doc.objects[*i].nums("line")).filter(|v| v.len() >= 4).map(|v| ((v[2] - v[0]).powi(2) + (v[3] - v[1]).powi(2)).sqrt()).sum();
        d.wire = Some(WireDetail { runs: wire_runs, segments: d.n_line, length });
    }
    if !stroke.is_empty() && stroke.len() == d.units {
        d.stroke = Some(StrokeDetail { lsize: same(&lsizes).map(|v| v as f64 / 100.0), lkind: same(&lkinds), lcolor: same(&lcolors), fill: !fill.is_empty() && fill.len() == d.units, fkind: same(&fkinds), fcolor: same(&fcolors) });
    }

    // ein einzelnes Gerät
    if seen_groups.len() == 1 && singles.is_empty() {
        let (a, b) = groups[*seen_groups.iter().next().expect("genau eine Gruppe gesehen: weiter oben mit len() == 1 geprüft")];
        let mut dev = DevDetail { first: a, project: sess.project().is_some(), ..Default::default() };
        for i in a..=b {
            let o = &doc.objects[i];
            let label = match o.kind().as_str() {
                "sKen" => "Kennzeichen",
                "sBez" => "Bezeichnung",
                "sOrt" => "Ort",
                "sTx1" => "Text 1",
                "sTx2" => "Text 2",
                "sTx3" => "Text 3",
                "sTx4" => "Text 4",
                "sLge" => "Verweislage",
                "sAns" => {
                    dev.pins.push(PinRow { obj: i, text: o.text().unwrap_or_default() });
                    continue;
                }
                _ => continue,
            };
            let t = o.text().unwrap_or_default();
            if label == "Kennzeichen" {
                dev.tag = t.replace('\n', " ");
            }
            dev.fields.push(FieldRow { obj: i, label, text: t });
        }
        if let Some(sy) = doc.objects[a..=b].iter().find(|o| o.kind() == "Symb") {
            let kind = sy.get("kind").unwrap_or_default().to_string();
            dev.sub = kind.clone();
            dev.typ = sy.get("typ").unwrap_or_default().trim().to_string();
            if let (Some(id), Some(p)) = (sy.int("sym"), sess.project()) {
                if let Some(r) = p.sym(id) {
                    let sign = r.get_str("sign").unwrap_or_default();
                    dev.name = r.get_str("name").unwrap_or_default().trim().to_string();
                    dev.sub = format!("{}, {}", sign.trim(), kind);
                    dev.lage = format!("{}, Sym {}", r.get_str("lage").unwrap_or_default().trim(), id);
                    for (k, c) in msformat::session::xref::que_slots(r) {
                        let t = c.and_then(|c| p.sym(c)).and_then(|x| x.get_str("lage")).map(|l| format!("/{}", l.trim())).unwrap_or_else(|| "frei".into());
                        dev.slots.push((k.to_string(), t));
                    }
                    if r.get_str("kind").map(|k| k.starts_with('L') && k.contains("Kon")).unwrap_or(false) {
                        dev.coil = Some(msformat::session::xref::master_of(r).and_then(|m| p.sym(m)).map(|m| format!("/{}", m.get_str("lage").unwrap_or_default().trim())).ok_or(()));
                    }
                }
            }
            dev.links = sess.link_targets(page, a).iter().map(LinkRow::from).collect();
        }
        d.kind = "device";
        d.title = if dev.tag.trim().is_empty() { "(ohne Kennzeichen)".to_string() } else { dev.tag.clone() };
        d.sub = if dev.name.is_empty() { dev.sub.clone() } else { format!("{}, {}", dev.name, dev.sub) };
        d.device = Some(dev);
        return Some(d);
    }
    // ein einzelnes Objekt
    if seen_groups.is_empty() && singles.len() == 1 {
        let i = singles[0];
        let o = &doc.objects[i];
        let k = o.kind();
        let mut line_sub = None;
        if k == "Line" {
            if let Some(v) = o.nums("line").filter(|v| v.len() >= 4) {
                let (len, ang) = msproject::linemode::length_angle([v[0], v[1]], [v[2], v[3]]);
                d.line = Some(LineDetail { obj: i, line: [v[0], v[1], v[2], v[3]], free: [sess.wire_end_free(page, i, 0), sess.wire_end_free(page, i, 1)], length: len, angle: ang });
                line_sub = Some(format!("{} pt, {}°", (len * 10.0).round() / 10.0, (ang * 10.0).round() / 10.0));
            }
        }
        if base_kind(&k) == "Text" {
            let t = o.text().unwrap_or_default();
            d.sub = t.lines().next().unwrap_or_default().chars().take(40).collect();
            d.text = Some(TextDetail { obj: i, text: t, size: o.style.tsize(), just: o.style.tjust() });
        }
        if has_rect(&k) {
            d.rect = sess.obj_rect(page, i).map(|r| (i, r));
        }
        if base_kind(&k) == "Point" {
            d.point = o.nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]);
        }
        let (kind, name) = match base_kind(&k) {
            "Line" if k.ends_with("_arr") => ("shape", "Pfeillinie"),
            "Line" => ("wire", "Leitung"),
            "Text" => ("text", "Text"),
            "Feld" => ("text", "Feld"),
            "Point" => ("point", "Verbindungspunkt"),
            "Rect" => ("shape", "Rechteck"),
            "RRect" => ("shape", "Rundeck"),
            "Oval" => ("shape", "Oval"),
            "Arc" => ("shape", "Bogen"),
            "Poly" => ("shape", "Vieleck"),
            _ => ("other", "Objekt"),
        };
        d.kind = kind;
        d.title = name.to_string();
        if let Some(s) = line_sub {
            d.sub = s;
        } else if d.sub.is_empty() {
            d.sub = k.clone();
        }
        return Some(d);
    }
    // mehrere
    if wire_runs > 0 {
        d.kind = "wire";
        d.title = if wire_runs == 1 { "Leitung".to_string() } else { format!("{wire_runs} Leitungen") };
        d.sub = format!("{} Segmente, {} pt", d.n_line, d.wire.as_ref().map(|w| w.length.round()).unwrap_or(0.0));
        return Some(d);
    }
    let mut parts = Vec::new();
    for (n, one, many) in [(d.n_dev, "Gerät", "Geräte"), (d.n_line, "Leitung", "Leitungen"), (d.n_text, "Text", "Texte"), (d.n_shape, "Form", "Formen"), (d.n_point, "Punkt", "Punkte"), (d.n_other, "Objekt", "Objekte")] {
        if n > 0 {
            parts.push(format!("{n} {}", if n == 1 { one } else { many }));
        }
    }
    d.kind = "many";
    d.title = format!("{} Objekte", d.units);
    d.sub = parts.join(", ");
    Some(d)
}

// ------------------------------------------------------------------ Befehle

fn selected_unit_ids(w: &Workspace, obj: usize) -> bool {
    // das Objekt gehört zur Auswahl (selbst oder über sein Gerät)
    let Some(doc) = w.session.as_ref().and_then(|s| s.doc(w.sel_page)) else { return false };
    if w.selection.contains(&obj) {
        return true;
    }
    doc.group_of(obj).map(|(a, b)| (a..=b).any(|i| w.selection.contains(&i))).unwrap_or(false)
}

/// `sel.set`: Auswahl setzen (aus Gerätebaum, Objektliste, Verweisen).
pub fn sel_set(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let Some(page) = get(&a, &["blatt", "page"]).and_then(|v| v.trim().parse::<i64>().ok()) else { return out(w, false, "Blatt fehlt: blatt=N;ids=1,2,3 oder blatt=N;sym=S.", vec![]) };
    let ids: Vec<usize> = if let Some(sym) = get(&a, &["sym"]).and_then(|v| v.trim().parse::<i64>().ok()) {
        w.locate_symbol(page, sym)
    } else {
        let len = w.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.objects.len());
        let Some(len) = len else { return out(w, false, format!("Blatt {page} gibt es nicht."), vec![]) };
        let raw: Vec<usize> = get(&a, &["ids"]).unwrap_or("").split(',').filter_map(|v| v.trim().parse::<usize>().ok()).filter(|i| *i < len).collect();
        w.session.as_ref().map(|s| s.expand_groups(page, &raw)).unwrap_or_default()
    };
    let ids: Vec<usize> = {
        let ok = w.selectable(page);
        ids.into_iter().filter(|i| ok(*i)).collect()
    };
    if ids.is_empty() {
        return out(w, false, "Nichts zu wählen: das Objekt ist gesperrt oder steht nicht (mehr) auf dem Blatt.", vec![]);
    }
    w.set_tool(Tool::Select);
    w.selection = ids;
    w.sel_page = page;
    w.set_view_page(page);
    let n = w.sel_units();
    out(w, true, format!("{n} {} gewählt", if n == 1 { "Objekt" } else { "Objekte" }), vec![])
}

/// `obj.text`: erste Zeile Objektnummer, danach der neue Text.
pub fn obj_text(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let raw = arg.unwrap_or("");
    let (head, text) = raw.split_once('\n').unwrap_or((raw, ""));
    let (num_part, sig) = head.split_once(';').unwrap_or((head, ""));
    let Ok(obj) = num_part.trim().parse::<usize>() else { return out(w, false, "Objektnummer fehlt (erste Zeile).", vec![]) };
    if let Some(r) = stale(w, &parse_args(Some(sig)), false) {
        return r;
    }
    let page = w.sel_page;
    if w.selection.is_empty() || !selected_unit_ids(w, obj) {
        return out(w, false, "Dieses Objekt ist nicht gewählt.", vec![]);
    }
    let text = text.trim_end_matches(['\r', '\n']).replace("\r\n", "\n");
    let (kind, old) = {
        let Some(o) = w.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| d.objects.get(obj)) else { return out(w, false, "Objekt gibt es nicht.", vec![]) };
        (o.kind(), o.text().unwrap_or_default())
    };
    let editable = matches!(kind.as_str(), "sKen" | "sBez" | "sOrt" | "sTx1" | "sTx2" | "sTx3" | "sTx4" | "sLge" | "sAns") || kind == "Text";
    if !editable {
        return out(w, false, "Dieser Text lässt sich hier nicht ändern.", vec![]);
    }
    if !w.selectable(page)(obj) && kind == "Text" {
        return out(w, false, "Gesperrt (Strg+Umschalt+L entsperrt)", vec![]);
    }
    let mut text = if kind == "sKen" { text.replace('\n', " ").trim().to_string() } else { text };
    if kind == "sKen" {
        if text.is_empty() {
            return out(w, false, "Kennzeichen darf nicht leer sein.", vec![]);
        }
        if !text.starts_with(['-', '=', '+']) {
            text = w.session.as_ref().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").tag_text(&text);
        }
    } else if kind == "Text" && text.trim().is_empty() {
        return out(w, false, "Der Text darf nicht leer sein (Löschen: Entf).", vec![]);
    }
    if text == old {
        return out(w, true, "Text unverändert.", vec![]);
    }
    w.checkpoint();
    w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").set_object_text(page, obj, &text);
    w.touch(page);
    out(w, true, if kind == "sKen" { format!("Kennzeichen {text}") } else { "Text geändert.".to_string() }, vec![page])
}

/// Objekte der Auswahl, auf die eine Darstellungs-Eigenschaft wirkt.
fn style_targets(w: &Workspace, attr: Attr) -> Vec<usize> {
    let page = w.sel_page;
    let Some(doc) = w.session.as_ref().and_then(|s| s.doc(page)) else { return vec![] };
    let ok = w.selectable(page);
    let groups = doc.groups();
    w.selection
        .iter()
        .copied()
        .filter(|i| *i < doc.objects.len() && ok(*i) && !groups.iter().any(|(a, b)| *a <= *i && *i <= *b))
        .filter(|i| {
            let k = doc.objects[*i].kind();
            let base = base_kind(&k);
            match attr {
                Attr::Lsize | Attr::Lkind | Attr::Lcolor => matches!(base, "Line" | "Rect" | "RRect" | "Oval" | "Arc" | "Poly"),
                Attr::Fkind | Attr::Fcolor => matches!(base, "Rect" | "RRect" | "Oval" | "Poly"),
                Attr::Tsize | Attr::Tjust => base == "Text",
                _ => false,
            }
        })
        .collect()
}

/// `obj.style`: `attr=lsize;wert=0.5`.
pub fn obj_style(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    if let Some(r) = stale(w, &a, true) {
        return r;
    }
    let (Some(name), Some(raw)) = (get(&a, &["attr", "eigenschaft"]), get(&a, &["wert", "value"])) else { return out(w, false, "Eigenschaft und Wert fehlen: attr=lsize;wert=0.5.", vec![]) };
    let (attr, value): (Attr, String) = match name.trim().to_lowercase().as_str() {
        "lsize" => match num(raw).filter(|v| (0.25..=10.0).contains(v)) {
            Some(v) => (Attr::Lsize, msformat::num::fmt_num(v)),
            None => return out(w, false, "Linienstärke: 0,25 bis 10 pt.", vec![]),
        },
        "lkind" => {
            if !DASHES.iter().any(|d| d.0 == raw.trim()) {
                return out(w, false, "Linientyp: 0, 13_3, 16_3_1_3 oder 5_3.", vec![]);
            }
            (Attr::Lkind, raw.trim().to_string())
        }
        "lcolor" | "fcolor" => {
            let r = raw.trim();
            if !COLORS.iter().any(|c| c.0 == r) {
                return out(w, false, "Farbe: einer der Farbcodes (0, &00C00000, …).", vec![]);
            }
            (if name.trim().eq_ignore_ascii_case("lcolor") { Attr::Lcolor } else { Attr::Fcolor }, r.to_string())
        }
        "fkind" => match raw.trim() {
            "0" | "1" | "8" => (Attr::Fkind, raw.trim().to_string()),
            _ => return out(w, false, "Füllung: 0 (keine), 8 (weiss) oder 1 (Farbe).", vec![]),
        },
        "tsize" => match num(raw).filter(|v| (4.0..=72.0).contains(v)) {
            Some(v) => (Attr::Tsize, msformat::num::fmt_num(v)),
            None => return out(w, false, "Schriftgrösse: 4 bis 72 pt.", vec![]),
        },
        "tjust" => match raw.trim() {
            "0" | "1" | "2" => (Attr::Tjust, raw.trim().to_string()),
            _ => return out(w, false, "Ausrichtung: 0 links, 1 mittig, 2 rechts.", vec![]),
        },
        other => return out(w, false, format!("Eigenschaft „{other}“ kennt der Befehl nicht."), vec![]),
    };
    let page = w.sel_page;
    let targets = style_targets(w, attr);
    if targets.is_empty() {
        return out(w, false, "Dafür ist nichts Passendes gewählt (oder es ist gesperrt).", vec![]);
    }
    let differs = {
        let doc = w.session.as_ref().and_then(|s| s.doc(page)).expect("Blatt vorhanden: style_targets war oben nicht leer");
        targets.iter().any(|i| doc.objects[*i].style.get(attr).map(|v| v.trim()) != Some(value.as_str()))
    };
    if !differs {
        return out(w, true, "Darstellung unverändert.", vec![]);
    }
    w.checkpoint();
    {
        let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        for i in &targets {
            s.set_obj_style(page, *i, attr, &value);
        }
    }
    w.touch(page);
    out(w, true, format!("Darstellung geändert ({} Objekte).", targets.len()), vec![page])
}

/// `obj.pos`: `x=…;y=…`: linke untere Ecke der Auswahl; was fehlt, bleibt.
pub fn obj_pos(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    if let Some(r) = stale(w, &a, true) {
        return r;
    }
    let (x, y) = match (opt_num(&a, &["x"], "Position x"), opt_num(&a, &["y"], "Position y")) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(e), _) | (_, Err(e)) => return out(w, false, e, vec![]),
    };
    if x.is_none() && y.is_none() {
        return out(w, false, "Position fehlt: x=…;y=….", vec![]);
    }
    let page = w.sel_page;
    if w.selection.is_empty() {
        return out(w, false, "Nichts gewählt.", vec![]);
    }
    let items = w.page_items(page);
    let sel: BTreeSet<usize> = w.selection.iter().copied().collect();
    let mut bb: Option<[f64; 4]> = None;
    for it in items.iter() {
        if it.obj.map(|o| sel.contains(&o)).unwrap_or(false) {
            let b = prim_bbox(&it.prim);
            if b.iter().all(|v| v.is_finite()) {
                bb = Some(match bb {
                    Some(c) => [c[0].min(b[0]), c[1].min(b[1]), c[2].max(b[2]), c[3].max(b[3])],
                    None => b,
                });
            }
        }
    }
    let Some(bb) = bb else { return out(w, false, "Die Auswahl hat keine Lage.", vec![]) };
    let d = [x.map(|v| v - bb[0]).unwrap_or(0.0), y.map(|v| v - bb[1]).unwrap_or(0.0)];
    if d[0].abs() < 1e-9 && d[1].abs() < 1e-9 {
        return out(w, true, "Position unverändert.", vec![]);
    }
    if d[0].abs() > 1e5 || d[1].abs() > 1e5 {
        return out(w, false, "Die Position liegt weit ausserhalb des Blatts.", vec![]);
    }
    let moved = w.selection.clone();
    let intact = w.locks_intact(page);
    w.checkpoint();
    let map = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").move_with_wires(page, &moved, d, &follow_route, true);
    if intact && !w.locks_intact(page) {
        w.rollback();
        return out(w, false, "Verschieben nicht möglich: eine gesperrte Leitung hängt daran. Erst entsperren.", vec![]);
    }
    w.selection = moved.iter().filter_map(|i| map.get(*i).copied().flatten()).collect();
    w.touch(page);
    out(w, true, format!("Verschoben um {} / {} pt.", (d[0] * 100.0).round() / 100.0, (d[1] * 100.0).round() / 100.0), vec![page])
}

/// `obj.size`: `obj=N;b=…;h=…` (Breite, Höhe; mindestens 1).
pub fn obj_size(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let Some(obj) = get(&a, &["obj"]).and_then(|v| v.trim().parse::<usize>().ok()) else { return out(w, false, "Objektnummer fehlt: obj=N.", vec![]) };
    if let Some(r) = stale(w, &a, false) {
        return r;
    }
    let (b, h) = match (opt_num(&a, &["b", "w"], "Breite"), opt_num(&a, &["h"], "Höhe")) {
        (Ok(b), Ok(h)) => (b, h),
        (Err(e), _) | (_, Err(e)) => return out(w, false, e, vec![]),
    };
    if b.is_none() && h.is_none() {
        return out(w, false, "Breite oder Höhe fehlt: b=…;h=….", vec![]);
    }
    if b.map(|v| !(1.0..=10_000.0).contains(&v)).unwrap_or(false) || h.map(|v| !(1.0..=10_000.0).contains(&v)).unwrap_or(false) {
        return out(w, false, "Grösse: 1 bis 10000 pt.", vec![]);
    }
    let page = w.sel_page;
    if !w.selection.contains(&obj) {
        return out(w, false, "Dieses Objekt ist nicht gewählt.", vec![]);
    }
    if !w.selectable(page)(obj) {
        return out(w, false, "Gesperrt (Strg+Umschalt+L entsperrt)", vec![]);
    }
    let Some(r) = w.session.as_ref().and_then(|s| s.obj_rect(page, obj)) else { return out(w, false, "Dieses Objekt hat keinen Rahmen.", vec![]) };
    let new = [r[0], r[1], b.unwrap_or(r[2]), h.unwrap_or(r[3])];
    if new == r {
        return out(w, true, "Grösse unverändert.", vec![]);
    }
    w.checkpoint();
    if !w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").set_obj_rect(page, obj, new) {
        w.drop_checkpoint();
        return out(w, false, "Die Grösse liess sich nicht ändern.", vec![]);
    }
    w.touch(page);
    out(w, true, "Grösse geändert.", vec![page])
}
