//! Firmenstandard: die Zeichenregeln einer Firma als Datei, und die Prüfung eines Schemas dagegen.
//!
//! Ablage: `<Firmenordner>/Standard/standard.json` (Netzlaufwerk möglich). Jede gespeicherte
//! Änderung erhöht die Version und kommt mit einer Notiz ins Änderungslog der Datei. Das Projekt
//! merkt sich in `<Name>.schemagpt/standard.json`, mit welcher Version es zuletzt geprüft wurde.
//!
//! Regeln (jede einzeln abschaltbar):
//! - **Texte**: Grösse, Schrift, fett je Textart des Geräts (BMK, Typ, Bezeichnung, AKS …)
//! - **Leitungen**: Strichstärke der Leitungen
//! - **Raster**: Geräte mit dem ersten Anschluss im Raster (vom Blatt-Nullpunkt aus)
//! - **Klemmen**: Klemmen einer Leiste auf einem Blatt liegen auf einer Linie
//! - **Kennzeichnung**: Kennbuchstaben nach Profil (DIN 40719, IEC 81346-2)
//! - **Symbolstil**: alte Symbole gegen Firmensymbole tauschen (`crate::symbols::style`)
//!
//! Befunde werden je Blatt und Regel zusammengefasst und tragen ihre Korrektur mit sich
//! ([`StdFix`]); ausgeführt wird sie vom Editor (ein Rückgängig-Schritt).

use kxewf::doc::Doc;
use kxewf::library::SymbolFile;
use kxewf::session::designation::Profile;
use kxewf::session::nets::is_wire;
use kxewf::session::Session;
use kxewf::style::Attr;
use kxmodel::{Class, ElementId, Field, Placement, Sheet};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const DIR: &str = "Standard";
pub const FILE: &str = "standard.json";

/// Textarten der Geräte, die der Standard kennt: (Objektart, Anzeigename).
pub const TEXT_KINDS: [(&str, &str); 7] =
    [("sKen", "Kennzeichen (BMK)"), ("sTyp", "Typ"), ("sBez", "Bezeichnung"), ("sTx1", "Text 1 / AKS"), ("sOrt", "Ort"), ("sLge", "Lage / Verweis"), ("sAns", "Anschlüsse")];

pub fn text_kind_name(kind: &str) -> &'static str {
    TEXT_KINDS.iter().find(|k| k.0 == kind).map(|k| k.1).unwrap_or("Text")
}

/// Sollwerte einer Textart. `None` = beliebig.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    pub kind: String,
    pub size: Option<f64>,
    pub font: Option<String>,
    pub bold: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    pub version: u32,
    pub date: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Standard {
    pub version: u32,
    pub name: String,
    pub check_texts: bool,
    pub texts: Vec<TextStyle>,
    pub check_wires: bool,
    /// Strichstärke der Leitungen in pt (≥ 1, sonst zählt EWF die Linie nicht als Leitung)
    pub wire_width: f64,
    pub check_grid: bool,
    /// Raster der Geräteanschlüsse in pt
    pub grid: f64,
    pub check_terminals: bool,
    /// grösster Versatz, der noch als „neben der Linie“ gilt (grösser = bewusst eigene Reihe)
    pub terminal_tolerance: f64,
    /// Feldabgänge: mehradrige Kabel in festem Abstand unter der Klemmenlinie, Feldgeräte darunter
    pub check_bands: bool,
    pub bands: crate::wiring::feeder::Bands,
    pub check_tags: bool,
    /// Kennbuchstaben-Profil (`Profile::id`)
    pub tag_profile: String,
    /// Symbolstil: alte Symbole gegen Firmensymbole tauschen (nur bei gleichen Anschlüssen)
    pub check_symbols: bool,
    pub symbol_map: Vec<crate::symbols::style::StyleMap>,
    /// Rolle → Symbol-Id, wo der Firmenstandard von der Vorgabe abweicht ([`crate::symbols::roles`])
    pub symbol_roles: std::collections::BTreeMap<String, String>,
    /// Ordnervorlage für neue Projekte (Reiter Blätter › Ordner)
    pub folders: Vec<String>,
    pub log: Vec<LogEntry>,
    /// Blattaufbau (Höhe je Geräteart) für Projekte, die noch keine Stromlaufblätter haben; aus einem guten Schema
    /// abgelesen ([`learn`]). `None`: Vorgabe.
    pub layout: Option<crate::standard::sheet_layout::Aufbau>,
}

impl Default for Standard {
    fn default() -> Self {
        Standard {
            version: 0,
            name: "Firmenstandard".into(),
            check_texts: true,
            texts: TEXT_KINDS.iter().map(|(k, _)| TextStyle { kind: k.to_string(), ..Default::default() }).collect(),
            check_wires: true,
            wire_width: 1.0,
            check_grid: true,
            grid: 10.0,
            check_terminals: true,
            terminal_tolerance: 20.0,
            check_bands: true,
            bands: Default::default(),
            check_tags: false,
            tag_profile: Profile::Din40719.id().into(),
            check_symbols: true,
            symbol_map: Vec::new(),
            symbol_roles: Default::default(),
            folders: crate::project::folders::DEFAULT_TREE.iter().map(|s| s.to_string()).collect(),
            log: Vec::new(),
            layout: None,
        }
    }
}

pub fn standard_dir(company: &Path) -> PathBuf {
    company.join(DIR)
}

/// `<Name>.schemagpt/standard.json`: mit welcher Version das Projekt geprüft wurde.
pub fn project_stamp_path(schema: &Path) -> PathBuf {
    let name = schema.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Schema".into());
    let stem = name.trim_end_matches(".ewf").trim_end_matches(".ewd").to_string();
    schema.parent().unwrap_or(Path::new(".")).join(format!("{stem}.schemagpt")).join("standard.json")
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectStamp {
    /// Version des Standards bei der letzten Prüfung
    pub checked: u32,
    pub date: String,
}

impl ProjectStamp {
    pub fn load(path: &Path) -> ProjectStamp {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)
    }
}

impl Standard {
    /// Liest den Standard; `None`, wenn es noch keinen gibt.
    pub fn load(company: &Path) -> Option<Standard> {
        let b = std::fs::read(standard_dir(company).join(FILE)).ok()?;
        let mut s: Standard = serde_json::from_slice(&b).ok()?;
        s.complete();
        Some(s)
    }

    /// Fehlende Textarten ergänzen (ältere Datei, von Hand bearbeitet).
    fn complete(&mut self) {
        for (k, _) in TEXT_KINDS {
            if !self.texts.iter().any(|t| t.kind == k) {
                self.texts.push(TextStyle { kind: k.to_string(), ..Default::default() });
            }
        }
    }

    /// Speichert als neue Version mit Notiz. `expected` ist die Version, die beim Öffnen
    /// gelesen wurde: hat inzwischen jemand anderes gespeichert, wird abgelehnt (keine
    /// Sperrdateien, wie beim Katalog).
    pub fn save_new_version(&mut self, company: &Path, expected: u32, note: &str, date: &str) -> std::io::Result<u32> {
        let cur = Standard::load(company).map(|s| s.version).unwrap_or(0);
        if cur != expected {
            return Err(std::io::Error::other(format!("Der Standard wurde inzwischen geändert (Version {cur}). Bitte neu laden.")));
        }
        self.version = cur + 1;
        let note = if note.trim().is_empty() { "ohne Notiz".to_string() } else { note.trim().to_string() };
        self.log.push(LogEntry { version: self.version, date: date.to_string(), note });
        let dir = standard_dir(company);
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!("{FILE}.tmp~"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(tmp, dir.join(FILE))?;
        Ok(self.version)
    }

    pub fn text(&self, kind: &str) -> Option<&TextStyle> {
        self.texts.iter().find(|t| t.kind == kind)
    }

    pub fn profile(&self) -> Profile {
        Profile::from_id(&self.tag_profile)
    }
}

// ---------------------------------------------------------------------------------------- Prüfen

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StdRule {
    Text,
    Wire,
    Grid,
    Terminal,
    Tag,
    Symbol,
    Band,
}

impl StdRule {
    pub fn name(self) -> &'static str {
        match self {
            StdRule::Band => "Feldabgänge",
            StdRule::Symbol => "Symbolstil",
            StdRule::Text => "Texte",
            StdRule::Wire => "Leitungen",
            StdRule::Grid => "Raster",
            StdRule::Terminal => "Klemmen",
            StdRule::Tag => "Kennzeichnung",
        }
    }
}

/// Korrektur eines Befunds.
#[derive(Clone, Debug, PartialEq)]
pub enum StdFix {
    /// Stilwerte setzen: (Objekt, Attribut, Wert)
    Styles { page: i64, changes: Vec<(ElementId, Attr, String)> },
    /// Geräte mit ihren Leitungen verschieben
    Moves { page: i64, moves: Vec<(ElementId, [f64; 2])> },
    /// Kennbuchstaben des ganzen Projekts nach Profil umstellen
    TagProfile(String),
    /// Geräte eines Blatts nach der Zuordnung tauschen
    SymbolStyle { page: i64, map: Vec<crate::symbols::style::StyleMap> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct StdFinding {
    pub rule: StdRule,
    pub page: i64,
    pub objs: Vec<ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
    pub fix: Option<StdFix>,
}

fn num(v: f64) -> String {
    kxewf::num::fmt_num(v)
}

/// Kennzeichen eines Geräts, wenn es eines hat.
fn tag_text(d: &Placement) -> Option<String> {
    d.text(&Field::Tag).map(|t| t.text.trim().to_string()).filter(|t| !t.is_empty())
}

/// Bezugspunkt eines Geräts: erster Anschluss.
fn ref_point(d: &Placement) -> Option<[f64; 2]> {
    d.pins.first().map(|p| p.at)
}

/// Gerätetexte des Blatts in Zeichenreihenfolge, mit ihrer Textart, wie der Standard sie nennt (`sKen` …).
fn texts_by_kind(m: &Sheet) -> Vec<(&kxmodel::DevText, String)> {
    let mut v: Vec<(&kxmodel::DevText, String)> = m.dev_texts().map(|t| (t, kxewf::model::field_kind(&t.field))).collect();
    v.sort_by_key(|t| t.0.id);
    v
}

/// Prüft ein Blatt (`doc` mit seinem Modell `m`) gegen den Standard (ohne Kennzeichnung, die gilt fürs Projekt).
/// `strip_of` gibt zu einer Klemme (Darstellung) ihre Leiste (Gerät), `tag_of` den Namen einer Klemme.
pub fn check_page(
    std: &Standard,
    page: i64,
    doc: &Doc,
    m: &Sheet,
    strip_of: &dyn Fn(kxmodel::PlacementId) -> Option<kxmodel::DeviceId>,
    tag_of: &dyn Fn(kxmodel::PlacementId) -> String,
) -> Vec<StdFinding> {
    let mut out = Vec::new();
    // ---- Texte, je Textart zusammengefasst
    if std.check_texts {
        type TextGroup = (Vec<ElementId>, Vec<(ElementId, Attr, String)>, BTreeMap<String, usize>);
        let mut by_kind: BTreeMap<&str, TextGroup> = BTreeMap::new();
        for (t, kind) in texts_by_kind(m) {
            let i = t.id;
            let Some(o) = doc.obj(i) else { continue };
            let Some(want) = std.text(kind.as_str()) else { continue };
            if o.is_locked() || o.text().map(|t| t.trim().is_empty()).unwrap_or(true) {
                continue;
            }
            let k = TEXT_KINDS.iter().find(|t| t.0 == kind).map(|t| t.0).unwrap_or("");
            let e = by_kind.entry(k).or_default();
            let mut bad = Vec::new();
            if let Some(sz) = want.size {
                if (o.style.tsize() - sz).abs() > 0.01 {
                    bad.push((i, Attr::Tsize, num(sz)));
                    *e.2.entry(format!("{} pt statt {} pt", num(o.style.tsize()), num(sz))).or_default() += 1;
                }
            }
            if let Some(f) = want.font.as_ref().filter(|f| !f.trim().is_empty()) {
                let cur = o.style.get(Attr::Tfont).unwrap_or("").trim().to_string();
                if !cur.eq_ignore_ascii_case(f.trim()) {
                    bad.push((i, Attr::Tfont, f.trim().to_string()));
                    *e.2.entry(format!("Schrift {} statt {}", if cur.is_empty() { "Standard" } else { cur.as_str() }, f.trim())).or_default() += 1;
                }
            }
            if let Some(b) = want.bold {
                let face = o.style.tface();
                if (face & 1 == 1) != b {
                    bad.push((i, Attr::Tface, ((face & !1) | b as i32).to_string()));
                    *e.2.entry(if b { "nicht fett".to_string() } else { "fett".to_string() }).or_default() += 1;
                }
            }
            if !bad.is_empty() {
                e.0.push(i);
                e.1.extend(bad);
            }
        }
        for (kind, (objs, changes, why)) in by_kind.into_iter().filter(|e| !e.1 .0.is_empty()) {
            let mut why: Vec<(String, usize)> = why.into_iter().collect();
            why.sort_by(|a, b| b.1.cmp(&a.1));
            let detail = why.iter().take(2).map(|w| w.0.clone()).collect::<Vec<_>>().join(", ");
            let n = objs.len();
            let at = doc.obj(objs[0]).and_then(|o| o.bbox()).map(|b| [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]);
            out.push(StdFinding { rule: StdRule::Text, page, objs, at, text: format!("{n} × {}: {detail}", text_kind_name(kind)), fix: Some(StdFix::Styles { page, changes }) });
        }
    }
    // ---- Leitungen
    if std.check_wires && std.wire_width >= 0.99 {
        let mut objs = Vec::new();
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for (i, o) in doc.ids().into_iter().map(ElementId::from_u32).zip(&doc.objects) {
            if is_wire(o) && !o.is_locked() && (o.style.lsize() - std.wire_width).abs() > 0.01 {
                objs.push(i);
                *seen.entry(num(o.style.lsize())).or_default() += 1;
            }
        }
        if !objs.is_empty() {
            let at = doc.obj(objs[0]).and_then(|o| o.bbox()).map(|b| [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]);
            let widths = seen.keys().map(|w| format!("{w} pt")).collect::<Vec<_>>().join(", ");
            let changes = objs.iter().map(|i| (*i, Attr::Lsize, num(std.wire_width))).collect();
            out.push(StdFinding {
                rule: StdRule::Wire,
                page,
                text: format!("{} Leitungen in {widths} statt {} pt", objs.len(), num(std.wire_width)),
                objs,
                at,
                fix: Some(StdFix::Styles { page, changes }),
            });
        }
    }
    let zero = doc.header().zero;
    // ---- Raster
    if std.check_grid && std.grid > 0.0 {
        let g = std.grid;
        let snap = |v: f64, z: f64| z + ((v - z) / g).round() * g;
        let mut moves = Vec::new();
        let mut objs = Vec::new();
        let mut moved: Vec<&Placement> = Vec::new();
        for dev in &m.devices {
            // Klemmen richtet die Klemmenprüfung aus, Verweise stehen am Rand
            if dev.class == Class::Terminal || dev.class.is_reference() || doc.obj(dev.symbol).is_none_or(|o| o.is_locked()) {
                continue;
            }
            let Some(p) = ref_point(dev) else { continue };
            let d = [snap(p[0], zero[0]) - p[0], snap(p[1], zero[1]) - p[1]];
            if d[0].abs() > 0.05 || d[1].abs() > 0.05 {
                moves.push((dev.id, d));
                objs.push(dev.symbol);
                moved.push(dev);
            }
        }
        if !moves.is_empty() {
            let at = ref_point(moved[0]);
            let names: Vec<String> = moved.iter().take(4).filter_map(|d| tag_text(d)).collect();
            let more = if moves.len() > names.len() && !names.is_empty() { " …" } else { "" };
            let list = if names.is_empty() { String::new() } else { format!(" ({}{more})", names.join(", ")) };
            out.push(StdFinding { rule: StdRule::Grid, page, text: format!("{} Geräte nicht im {}-pt-Raster{list}", moves.len(), num(g)), objs, at, fix: Some(StdFix::Moves { page, moves }) });
        }
    }
    // ---- Klemmen einer Leiste auf einer Linie
    if std.check_terminals {
        // Leiste (Gerät; ohne Gerät jede Klemme für sich) → Klemmen: (Gruppenanfang, Symb, Bezugspunkt); erste
        // Darstellung je Leiste für den Namen
        type Strip = Result<kxmodel::DeviceId, ElementId>;
        let mut strips: BTreeMap<Strip, Vec<(ElementId, ElementId, [f64; 2])>> = BTreeMap::new();
        let mut strip_sym: BTreeMap<Strip, kxmodel::PlacementId> = BTreeMap::new();
        for d in m.of_class(Class::Terminal) {
            let si = d.symbol;
            if doc.obj(si).is_none_or(|o| o.is_locked()) {
                continue;
            }
            let strip = d.placement.and_then(strip_of).ok_or(d.id);
            if let Some(sym) = d.placement {
                strip_sym.entry(strip).or_insert(sym);
            }
            if let Some(p) = ref_point(d) {
                strips.entry(strip).or_default().push((d.id, si, p));
            }
        }
        for (strip, list) in strips.into_iter().filter(|s| s.1.len() >= 3) {
            // Linie = häufigste Höhe (auf 0.1 pt)
            let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
            for t in &list {
                *counts.entry((t.2[1] * 10.0).round() as i64).or_default() += 1;
            }
            let (line_k, n_line) = counts.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|(k, n)| (*k, *n)).unwrap_or((0, 0));
            if n_line < 2 {
                continue;
            }
            let line = line_k as f64 / 10.0;
            let off: Vec<&(ElementId, ElementId, [f64; 2])> = list.iter().filter(|t| (t.2[1] - line).abs() > 0.05 && (t.2[1] - line).abs() <= std.terminal_tolerance).collect();
            if off.is_empty() {
                continue;
            }
            let tag = strip_sym.get(&strip).map(|p| tag_of(*p)).unwrap_or_default();
            out.push(StdFinding {
                rule: StdRule::Terminal,
                page,
                text: format!("Klemmenleiste {tag}: {} Klemmen neben der Linie (y {} von {} Klemmen)", off.len(), num(line - zero[1]), list.len()),
                objs: off.iter().map(|t| t.1).collect(),
                at: Some(off[0].2),
                fix: Some(StdFix::Moves { page, moves: off.iter().map(|t| (t.0, [0.0, line - t.2[1]])).collect() }),
            });
        }
    }
    // ---- Feldabgänge: Kabel unter der Klemmenlinie
    if std.check_bands {
        for f in crate::wiring::feeder::check_bands(doc, &std.bands) {
            out.push(StdFinding { rule: StdRule::Band, page, objs: f.objs, at: Some(f.at), text: f.text, fix: Some(StdFix::Moves { page, moves: f.moves }) });
        }
    }
    out
}

/// Leitungen beim Verschieben nachziehen: rechtwinklig (`axis`) oder gerade; wie im Editor.
pub fn follow_route(a: P2, c: P2, axis: bool) -> Vec<P2> {
    if axis {
        crate::wiring::linemode::route(crate::wiring::linemode::LineMode::Ortho, false, a, c, &[], 10.0)
    } else {
        vec![a, c]
    }
}

type P2 = [f64; 2];

/// Prüft alle geladenen Blätter und die Kennzeichnung des Projekts (ohne Symbolstil, siehe
/// [`check_with`]).
pub fn check(std: &Standard, s: &Session) -> Vec<StdFinding> {
    check_with(std, s, &|_| None)
}

/// Symbolstil-Befunde eines Blatts: tauschbare Geräte als ein Befund mit Korrektur, die übrigen
/// je Grund ohne Korrektur.
fn symbol_findings(std: &Standard, page: i64, doc: &Doc, find: &dyn Fn(&str) -> Option<SymbolFile>) -> Vec<StdFinding> {
    let hits = crate::symbols::style::scan_page(doc, page, &std.symbol_map, find);
    let mut out = Vec::new();
    let ok: Vec<&crate::symbols::style::Hit> = hits.iter().filter(|h| h.skip.is_none()).collect();
    if !ok.is_empty() {
        let mut pairs: BTreeMap<(String, String), usize> = BTreeMap::new();
        for h in &ok {
            *pairs.entry((h.from.clone(), h.to.clone())).or_default() += 1;
        }
        let list = pairs.iter().map(|((a, b), n)| format!("{a} → {b}{}", if *n > 1 { format!(" ({n})") } else { String::new() })).collect::<Vec<_>>().join(", ");
        out.push(StdFinding {
            rule: StdRule::Symbol,
            page,
            objs: ok.iter().map(|h| h.obj).collect(),
            at: Some(ok[0].at),
            text: format!("{} Symbole im alten Stil: {list}", ok.len()),
            fix: Some(StdFix::SymbolStyle { page, map: std.symbol_map.clone() }),
        });
    }
    for h in hits.iter().filter(|h| h.skip.is_some()) {
        let who = if h.tag.is_empty() { h.from.clone() } else { h.tag.clone() };
        out.push(StdFinding {
            rule: StdRule::Symbol,
            page,
            objs: vec![h.obj],
            at: Some(h.at),
            text: format!("{who}: {} → {} nicht tauschbar, {}", h.from, h.to, h.skip.as_ref().map(|s| s.text()).unwrap_or_default()),
            fix: None,
        });
    }
    out
}

/// Wie [`check`], mit Symbolstil: `find` liefert ein Symbol zu seiner Id (aus den Bibliotheken).
pub fn check_with(std: &Standard, s: &Session, find: &dyn Fn(&str) -> Option<SymbolFile>) -> Vec<StdFinding> {
    let mut out = Vec::new();
    for (n, _) in s.page_list() {
        let Some(doc) = s.doc(n) else { continue };
        let devs = s.devices();
        let strip_of = |sym: kxmodel::PlacementId| devs.placement(sym).and_then(|p| p.device);
        // pipes of a principle diagram are no wires: the wire width does not apply there
        let page_std;
        let std_here = if std.check_wires && s.is_principle_sheet(n) {
            page_std = Standard { check_wires: false, ..std.clone() };
            &page_std
        } else {
            std
        };
        let Some(m) = s.model(n) else { continue };
        out.extend(check_page(std_here, n, doc, &m, &strip_of, &|sym| s.tag_of(sym, n)));
        if std.check_symbols && s.project().is_some() {
            out.extend(symbol_findings(std, n, doc, find));
        }
    }
    if std.check_tags && s.project().is_some() {
        let prof = std.profile();
        for issue in s.check_designations(prof) {
            out.push(StdFinding {
                rule: StdRule::Tag,
                page: issue.page,
                objs: Vec::new(),
                at: None,
                text: format!("{} sollte nach {} mit {} beginnen", issue.tag, prof.name(), issue.expected),
                fix: Some(StdFix::TagProfile(prof.id().to_string())),
            });
        }
    }
    out
}

/// Übernimmt die Werte, die in einem (guten) Schema am häufigsten vorkommen: Textgrössen,
/// Schriften und fett je Textart, Strichstärke der Leitungen. Die Schalter der Regeln bleiben.
pub fn learn(base: &Standard, s: &Session) -> Standard {
    let mut out = learn_pages(base, s, None);
    // Blattaufbau: auf welcher Höhe Schienen, Schutz, Klemmen, Kabel und Feldgeräte liegen (ab zwei Stromlaufblättern)
    let docs: Vec<&Doc> = s.page_list().iter().filter_map(|(n, _)| s.doc(*n)).collect();
    let layout = crate::standard::sheet_layout::learn_docs(&docs, None, 200);
    if layout.sheets >= 2 {
        out.bands = layout.bands();
        out.layout = Some(layout);
    }
    out
}

/// Wie [`learn`], aber nur Textstile und Strichstärke, und nur von den Blättern `pages` (`None`: alle geladenen). Für
/// „mach es wie auf Blatt 130“: das Vorbild ist ein Blatt, nicht das ganze Schema.
pub fn learn_pages(base: &Standard, s: &Session, pages: Option<&[i64]>) -> Standard {
    let mut out = base.clone();
    let mut texts: BTreeMap<String, BTreeMap<(i64, String, bool), usize>> = BTreeMap::new();
    let mut wires: BTreeMap<i64, usize> = BTreeMap::new();
    for (n, _) in s.page_list() {
        if pages.is_some_and(|p| !p.contains(&n)) {
            continue;
        }
        let (Some(doc), Some(m)) = (s.doc(n), s.model(n)) else { continue };
        let principle = s.is_principle_sheet(n);
        for (t, kind) in texts_by_kind(&m) {
            let Some(o) = doc.obj(t.id) else { continue };
            if !o.is_locked() && TEXT_KINDS.iter().any(|k| k.0 == kind) && !t.text.trim().is_empty() {
                let key = ((o.style.tsize() * 100.0).round() as i64, o.style.get(Attr::Tfont).unwrap_or("").trim().to_string(), o.style.tface() & 1 == 1);
                *texts.entry(kind).or_default().entry(key).or_default() += 1;
            }
        }
        for o in doc.objects.iter().filter(|o| !o.is_locked() && !principle && is_wire(o)) {
            *wires.entry((o.style.lsize() * 100.0).round() as i64).or_default() += 1;
        }
    }
    for t in out.texts.iter_mut() {
        if let Some(((sz, font, bold), _)) = texts.get(&t.kind).and_then(|m| m.iter().max_by(|a, b| a.1.cmp(b.1))) {
            t.size = Some(*sz as f64 / 100.0);
            t.font = if font.is_empty() { None } else { Some(font.clone()) };
            t.bold = Some(*bold);
        }
    }
    if let Some((w, _)) = wires.iter().max_by(|a, b| a.1.cmp(b.1)) {
        out.wire_width = (*w as f64 / 100.0).max(1.0);
    }
    out
}

/// Führt Korrekturen aus: erst alle Stilwerte, dann die Verschiebungen je Blatt (Leitungen gehen
/// mit; Indizes werden über die Rückgabe von `move_with_wires` nachgeführt), zuletzt die
/// Kennbuchstaben. Gibt die Zahl der geänderten Objekte, Geräte und Kennzeichen zurück.
pub fn apply_fixes(s: &mut Session, fixes: &[StdFix], route: &dyn Fn([f64; 2], [f64; 2], bool) -> Vec<[f64; 2]>, auto_dots: bool) -> std::io::Result<usize> {
    apply_fixes_with(s, fixes, route, auto_dots, &|_| None).map(|r| r.0)
}

/// Wie [`apply_fixes`], tauscht zusätzlich Symbole (nach den Verschiebungen, vor den
/// Kennbuchstaben). Gibt (Änderungen, Meldungen abgelehnter Täusche) zurück.
pub fn apply_fixes_with(
    s: &mut Session,
    fixes: &[StdFix],
    route: &dyn Fn([f64; 2], [f64; 2], bool) -> Vec<[f64; 2]>,
    auto_dots: bool,
    find: &dyn Fn(&str) -> Option<SymbolFile>,
) -> std::io::Result<(usize, Vec<String>)> {
    let mut n = apply_geometry(s, fixes, route, auto_dots);
    let mut errors = Vec::new();
    for f in fixes {
        if let StdFix::SymbolStyle { page, map } = f {
            let (k, e) = crate::symbols::style::apply_page(s, *page, map, find);
            n += k;
            errors.extend(e);
        }
    }
    if let Some(id) = fixes.iter().find_map(|f| if let StdFix::TagProfile(p) = f { Some(p.clone()) } else { None }) {
        n += s.apply_designation_profile(Profile::from_id(&id))?;
    }
    Ok((n, errors))
}

/// Stilwerte, dann Verschiebungen.
fn apply_geometry(s: &mut Session, fixes: &[StdFix], route: &dyn Fn([f64; 2], [f64; 2], bool) -> Vec<[f64; 2]>, auto_dots: bool) -> usize {
    let mut n = 0;
    for f in fixes {
        if let StdFix::Styles { page, changes } = f {
            for (i, attr, v) in changes {
                if s.doc(*page).is_some_and(|d| d.obj(*i).is_some()) {
                    s.set_obj_style(*page, *i, *attr, v);
                    n += 1;
                }
            }
        }
    }
    let mut by_page: BTreeMap<i64, Vec<(ElementId, [f64; 2])>> = BTreeMap::new();
    for f in fixes {
        if let StdFix::Moves { page, moves } = f {
            by_page.entry(*page).or_default().extend(moves.iter().copied());
        }
    }
    for (page, moves) in by_page {
        for (dev, d) in moves {
            let ids = s.expand_groups(page, &[dev]);
            if ids.is_empty() {
                continue;
            }
            s.move_with_wires(page, &ids, d, route, auto_dots);
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;

    fn straight(a: [f64; 2], b: [f64; 2], _: bool) -> Vec<[f64; 2]> {
        vec![a, b]
    }

    fn open_all_a3(name: &str) -> (testutil::Scratch, Session) {
        load_all(testutil::setup_a3(name))
    }

    fn open_all_sample(name: &str) -> (testutil::Scratch, Session) {
        load_all(testutil::sample(name))
    }

    fn load_all((base, dir): (testutil::Scratch, std::path::PathBuf)) -> (testutil::Scratch, Session) {
        let mut s = Session::open(&dir).unwrap();
        for (n, _) in s.page_list() {
            s.ensure_loaded(n).unwrap();
        }
        (base, s)
    }

    #[test]
    fn learned_standard_fixes_its_own_findings() {
        let (_b, mut s) = open_all_a3("std-learn");
        let std = learn(&Standard::default(), &s);
        assert_eq!(std.text("sAns").and_then(|t| t.size), Some(9.0));
        let f = check(&std, &s);
        assert!(f.iter().any(|x| x.rule == StdRule::Text && x.page == 11 && x.text.contains("Anschlüsse")), "{f:#?}");
        let fixes: Vec<StdFix> = f.iter().filter_map(|x| x.fix.clone()).collect();
        assert!(apply_fixes(&mut s, &fixes, &straight, false).unwrap() > 0);
        let again = check(&std, &s);
        assert!(again.iter().all(|x| x.rule != StdRule::Text), "{again:#?}");
        // die Datei bleibt lesbar und zeigt die neuen Grössen
        let dir = s.project().unwrap().dir.clone();
        s.save().unwrap();
        let mut s2 = Session::open(&dir).unwrap();
        s2.ensure_loaded(11).unwrap();
        assert!(check(&std, &s2).iter().all(|x| !(x.rule == StdRule::Text && x.page == 11)));
    }

    #[test]
    fn device_off_grid_is_found_and_moved_back() {
        let (_b, mut s) = open_all_a3("std-grid");
        let std = Standard::default();
        assert!(check(&std, &s).iter().all(|x| x.rule != StdRule::Grid), "Original liegt im Raster");
        // ein Gerät auf Blatt 12 um 3 pt nach rechts schieben
        let m = s.model(12).unwrap();
        let d = m.devices.iter().find(|d| d.role == kxmodel::Role::Main && d.class != Class::Terminal && !d.class.is_reference() && ref_point(d).is_some()).unwrap();
        s.move_with_wires(12, &d.members, [3.0, 0.0], &straight, false);
        let f = check(&std, &s);
        let g: Vec<&StdFinding> = f.iter().filter(|x| x.rule == StdRule::Grid).collect();
        assert_eq!(g.len(), 1, "{f:#?}");
        assert!(g[0].text.starts_with("1 Geräte"));
        apply_fixes(&mut s, &[g[0].fix.clone().unwrap()], &straight, false).unwrap();
        assert!(check(&std, &s).iter().all(|x| x.rule != StdRule::Grid));
    }

    #[test]
    fn wire_width_rule() {
        let (_b, s) = open_all_sample("std-wire");
        let std = Standard { wire_width: 2.0, check_texts: false, ..Default::default() };
        let f = check(&std, &s);
        assert!(f.iter().any(|x| x.rule == StdRule::Wire && x.text.contains("statt 2 pt")));
        // dünner als 1 pt wäre keine Leitung mehr: Regel greift dann nicht
        let thin = Standard { wire_width: 0.5, ..Default::default() };
        assert!(check(&thin, &s).iter().all(|x| x.rule != StdRule::Wire));
    }

    #[test]
    fn save_versions_and_refuse_stale() {
        let dir = std::env::temp_dir().join(format!("sg-std-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(Standard::load(&dir).is_none());
        let mut a = Standard::default();
        assert_eq!(a.save_new_version(&dir, 0, "Erste Fassung", "2026-11-24").unwrap(), 1);
        let mut b = Standard::load(&dir).unwrap();
        b.grid = 5.0;
        assert_eq!(b.save_new_version(&dir, 1, "Raster 5", "2026-11-24").unwrap(), 2);
        // a hat Version 1 gelesen, inzwischen gibt es 2
        a.grid = 2.5;
        assert!(a.save_new_version(&dir, 1, "", "2026-11-24").is_err());
        let c = Standard::load(&dir).unwrap();
        assert_eq!((c.version, c.grid, c.log.len()), (2, 5.0, 2));
        assert_eq!(c.log[1].note, "Raster 5");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn older_file_gets_all_text_kinds() {
        let dir = std::env::temp_dir().join(format!("sg-std-old-{}", std::process::id()));
        std::fs::create_dir_all(standard_dir(&dir)).unwrap();
        std::fs::write(standard_dir(&dir).join(FILE), r#"{"version":3,"texts":[{"kind":"sKen","size":8}]}"#).unwrap();
        let s = Standard::load(&dir).unwrap();
        assert_eq!(s.version, 3);
        assert_eq!(s.text("sKen").unwrap().size, Some(8.0));
        assert_eq!(s.texts.len(), TEXT_KINDS.len());
        assert!(s.check_grid && s.grid == 10.0, "fehlende Felder bekommen Vorgabewerte");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
