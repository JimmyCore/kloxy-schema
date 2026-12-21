//! Die Aufträge der Messlatte: feste Aufträge am eigenen Beispielprojekt
//! «Mehrzweckhalle Nord», jeder mit Vorbereitung, Musterlösung über die Werkzeuge und Prüfungen des Ergebnisses.
//!
//! Gebraucht von `examples/messlatte/main.rs` (Lauf mit echtem Modell) und `tests/it/ki/messlatte.rs` (Selbsttest ohne Modell:
//! die Musterlösung muss jede Prüfung bestehen, sonst misst die Messlatte falsch). Die Prüfungen lesen das Modell des
//! Blatts.

#![allow(dead_code)]

use kxagents::agents::Store;
use kxcore::Workspace;
use kxmodel::edit::{Edit, Look};
use kxmodel::{Class, Field, FieldKind};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const PROJECT_NAME: &str = "Mehrzweckhalle_Nord";

/// Wurzel des Repositorys (`ki-eplanung`).
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("..")
}

/// Stand des Beispielprojekts, auf dem jeder Auftrag frisch beginnt.
pub fn project_source() -> PathBuf {
    repo_root().join("marketing").join("demo-aufnahmen").join("projekt").join("stand-3")
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

/// Frische Kopie des Beispielprojekts (Schema und Begleitdatei) in `dir`; liefert den Pfad des Schemas.
pub fn fresh_project(dir: &Path) -> PathBuf {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    let src = project_source();
    copy_dir(&src.join(format!("{PROJECT_NAME}.ewf")), &dir.join(format!("{PROJECT_NAME}.ewf")));
    let side = src.join(format!("{PROJECT_NAME}.kx.json"));
    if side.exists() {
        std::fs::copy(&side, dir.join(format!("{PROJECT_NAME}.kx.json"))).unwrap();
    }
    dir.join(format!("{PROJECT_NAME}.ewf"))
}

/// Projekt öffnen wie die App, aber ohne etwas im Profil des Nutzers zu speichern: mitgelieferte Agenten, Aufträge in
/// `tasks`, keine Agenten-, Sprach- oder Anbieterdatei schreiben.
pub fn open(path: &Path, tasks: &Path) -> Workspace {
    let mut w = Workspace::open(path);
    assert!(w.doc.is_open(), "Beispielprojekt nicht geöffnet: {:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.voice_path = None;
    w.ai.providers_path = None;
    w.ai.tasks_dir = Some(tasks.to_path_buf());
    w
}

// ------------------------------------------------------------------------------------------------ Blatt lesen

#[derive(Clone, Debug)]
pub struct Dev {
    pub class: Class,
    pub tag: String,
    pub x: f64,
    pub y: f64,
}

/// Geräte eines Blatts (ohne Verweise der Schienen).
pub fn devices(w: &Workspace, page: i64) -> Vec<Dev> {
    let Some(m) = w.doc.model(page) else { return Vec::new() };
    m.devices.iter().filter(|d| d.class != Class::Break).map(|d| Dev { class: d.class, tag: d.tag().replace('\n', " "), x: d.at[0], y: d.at[1] }).collect()
}

pub fn count(devs: &[Dev], pred: impl Fn(Class) -> bool) -> usize {
    devs.iter().filter(|d| pred(d.class)).count()
}

pub fn is_motor(c: Class) -> bool {
    c == Class::Field(FieldKind::Motor)
}
pub fn is_sensor(c: Class) -> bool {
    c == Class::Field(FieldKind::Sensor)
}
pub fn is_valve(c: Class) -> bool {
    c == Class::Field(FieldKind::Actuator)
}

/// Klemmen eines Blatts: (x, y, Nummer), von links nach rechts.
pub fn terminals(w: &Workspace, page: i64) -> Vec<(f64, f64, String)> {
    let Some(m) = w.doc.model(page) else { return Vec::new() };
    let mut out: Vec<(f64, f64, String)> =
        m.devices.iter().filter(|d| d.class == Class::Terminal).map(|d| (d.at[0], d.at[1], d.pins.first().map(|p| p.name.trim().to_string()).unwrap_or_default())).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.total_cmp(&b.0)));
    out
}

/// Alle Texte eines Blatts (Gerätetexte und freie Texte), ohne Formular.
pub fn texts(w: &Workspace, page: i64) -> Vec<String> {
    let Some(m) = w.doc.model(page) else { return Vec::new() };
    m.texts.iter().map(|t| t.text.as_str()).chain(m.dev_texts().map(|t| t.text.as_str())).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()
}

/// Schriftgrössen der Texte einer Art (Kennzeichen, Anschlüsse) auf einem Blatt.
pub fn text_sizes(w: &Workspace, page: i64, field: Field) -> Vec<f64> {
    let Some(m) = w.doc.model(page) else { return Vec::new() };
    m.dev_texts().filter(|t| t.field == field && !t.text.trim().is_empty()).map(|t| (t.size * 10.0).round() / 10.0).collect()
}

fn usual(v: &[f64]) -> Option<f64> {
    let mut m: BTreeMap<i64, usize> = BTreeMap::new();
    for x in v {
        *m.entry((x * 10.0).round() as i64).or_default() += 1;
    }
    m.into_iter().max_by_key(|e| e.1).map(|e| e.0 as f64 / 10.0)
}

/// Befunde zu einem Blatt, wie das Prüf-Tor sie sieht: Verbindungen (ohne Hinweise).
pub fn findings(w: &mut Workspace, page: i64) -> Vec<String> {
    let mut v: Vec<String> = w.doc.connection_findings().unwrap_or_default().into_iter().filter(|f| f.page == page && f.severity != kxmodel::connections::Severity::Info).map(|f| f.text).collect();
    // the gate counts what is said, not how often
    v.sort();
    v.dedup();
    v
}

/// Kommt das Kürzel `code` (z. B. L01) als eigenes Wort vor? „KL01“ zählt nicht.
pub fn has_code(text: &str, code: &str) -> bool {
    text.match_indices(code).any(|(i, _)| {
        let before = text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric());
        let after = text[i + code.len()..].chars().next().is_some_and(|c| c.is_ascii_digit());
        !before && !after
    })
}

/// Was nicht auf der Höhe seiner Art liegt (ab Kennung `from`).
pub fn layout_findings(w: &mut Workspace, page: i64, from: kxmodel::ElementId) -> Vec<String> {
    let lay = w.ai_sheet_layout(page);
    let Some(m) = w.doc.model(page) else { return Vec::new() };
    kxsdk::api::standard::sheet_layout::check(&lay, &m, from).into_iter().map(|f| f.1).collect()
}

pub fn page_list(w: &Workspace) -> Vec<(i64, String)> {
    w.info().pages.into_iter().map(|p| (p.num, p.title)).collect()
}

/// Elemente des Formulars eines Blatts.
fn locked_count(w: &Workspace, page: i64) -> usize {
    w.doc.model(page).map(|m| m.form_items.len()).unwrap_or(0)
}

// ------------------------------------------------------------------------------------------------ Aufträge

/// Stand vor dem Auftrag (nach der Vorbereitung).
pub struct Before {
    pub plants: Vec<String>,
    pub pages: Vec<(i64, String)>,
    pub devices: BTreeMap<i64, usize>,
    pub objects: BTreeMap<i64, usize>,
    pub terminals: BTreeMap<i64, Vec<(f64, f64, String)>>,
    /// Befunde vor der Vorbereitung (für „Befund beheben“)
    pub findings_base: BTreeMap<i64, usize>,
}

impl Before {
    pub fn new_pages(&self, w: &Workspace) -> Vec<(i64, String)> {
        page_list(w).into_iter().filter(|p| !self.pages.iter().any(|q| q.0 == p.0)).collect()
    }
}

pub fn before(w: &mut Workspace, findings_base: BTreeMap<i64, usize>) -> Before {
    let pages = page_list(w);
    let devs = pages.iter().map(|p| (p.0, devices(w, p.0).len())).collect();
    let objs = pages.iter().map(|p| (p.0, w.doc.model(p.0).map(|m| m.order.len()).unwrap_or(0))).collect();
    let terms = pages.iter().map(|p| (p.0, terminals(w, p.0))).collect();
    let plants = w.doc.engineering_plant_states().into_iter().map(|row| row.code).collect();
    Before { plants, pages, devices: devs, objects: objs, terminals: terms, findings_base }
}

#[derive(Clone, Debug)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

fn ck(name: &str, ok: bool, detail: impl Into<String>) -> Check {
    Check { name: name.into(), ok, detail: detail.into() }
}

pub type Setup = fn(&mut Workspace) -> Result<(), String>;
pub type Reference = fn(&mut Workspace, u64) -> Result<(), String>;
pub type Checks = fn(&mut Workspace, &Before) -> Vec<Check>;

pub struct Task {
    pub id: &'static str,
    /// Blatt, das der Nutzer beim Auftrag sieht
    pub page: i64,
    /// der Auftrag in den Worten eines Nutzers
    pub prompt: &'static str,
    pub setup: Setup,
    /// Musterlösung über die Werkzeuge der Agenten (Selbsttest); `None`: keine einfache Musterlösung
    pub reference: Option<Reference>,
    pub checks: Checks,
}

fn no_setup(_: &mut Workspace) -> Result<(), String> {
    Ok(())
}

fn tool(w: &mut Workspace, sid: u64, name: &str, input: Value) -> Result<Value, String> {
    w.ai_tool(sid, name, &input).map(|r| r.0).map_err(|e| format!("{name}: {e}"))
}

/// Seiten mit Titel, der mit `prefix` beginnt, unter den neuen.
fn new_with_prefix(w: &Workspace, b: &Before, prefix: &str) -> Vec<i64> {
    b.new_pages(w).into_iter().filter(|p| p.1.trim().to_uppercase().starts_with(&prefix.to_uppercase())).map(|p| p.0).collect()
}

fn layout_ok_on(w: &mut Workspace, pages: &[i64]) -> Check {
    let f: Vec<String> = pages.iter().flat_map(|p| layout_findings(w, *p, kxmodel::ElementId::from_u32(0))).collect();
    ck("Blattaufbau eingehalten", f.is_empty(), f.into_iter().take(3).collect::<Vec<_>>().join("; "))
}

// --- 1 Heizgruppe auf neuem Blatt, der Nutzer steht auf dem Deckblatt

fn heiz_ref(w: &mut Workspace, sid: u64) -> Result<(), String> {
    tool(
        w,
        sid,
        "build_typicals",
        json!({"new_page": "H01 Heizgruppe", "items": [{"typical": "Pumpe 3~", "label": "Umwälzpumpe"}, {"typical": "Fühler PT100", "label": "Vorlauf"}, {"typical": "Magnetventil ext.", "label": "Stellventil"}]}),
    )?;
    Ok(())
}

fn heiz_checks(w: &mut Workspace, b: &Before) -> Vec<Check> {
    let pages = new_with_prefix(w, b, "H01");
    let devs: Vec<Dev> = pages.iter().flat_map(|p| devices(w, *p)).collect();
    let (m, s, v) = (count(&devs, is_motor), count(&devs, is_sensor), count(&devs, is_valve));
    let form = pages.first().map(|p| locked_count(w, *p) == locked_count(w, 102)).unwrap_or(false);
    vec![
        ck("neues Blatt mit Titel H01", !pages.is_empty(), format!("neue Blätter: {:?}", b.new_pages(w))),
        ck("Pumpe, Fühler und Ventil", m >= 1 && s >= 1 && v >= 1, format!("Motoren {m}, Fühler {s}, Ventile {v}")),
        ck("Formular eines Stromlaufblatts", form, "Formular wie Blatt 102 (nicht wie das Deckblatt)"),
        layout_ok_on(w, &pages),
    ]
}

// --- 2 Anlage kopieren und umbenennen

const L01_PAGES: [i64; 6] = [100, 101, 102, 103, 104, 105];

fn copy_ref(w: &mut Workspace, sid: u64) -> Result<(), String> {
    tool(w, sid, "copy_pages", json!({"pages": L01_PAGES, "replace": [{"from": "L01", "to": "L03"}, {"from": "Lüftung Halle", "to": "Lüftung Foyer"}]}))?;
    Ok(())
}

fn copy_checks(w: &mut Workspace, b: &Before) -> Vec<Check> {
    let new: Vec<i64> = b.new_pages(w).into_iter().map(|p| p.0).collect();
    let orig_devs: usize = L01_PAGES.iter().map(|p| b.devices.get(p).copied().unwrap_or(0)).sum();
    let new_devs: usize = new.iter().map(|p| devices(w, *p).len()).sum();
    let orig_l01 = L01_PAGES.iter().any(|p| texts(w, *p).iter().any(|t| has_code(t, "L01")));
    let left: Vec<String> = new.iter().flat_map(|p| texts(w, *p)).filter(|t| has_code(t, "L01")).take(3).collect();
    let has_l03 = new.iter().flat_map(|p| texts(w, *p)).any(|t| has_code(&t, "L03")) || b.new_pages(w).iter().any(|p| has_code(&p.1, "L03"));
    let unchanged = L01_PAGES.iter().all(|p| devices(w, *p).len() == b.devices.get(p).copied().unwrap_or(0));
    vec![
        ck("alle sechs Blätter kopiert", new.len() >= L01_PAGES.len(), format!("{} neue Blätter", new.len())),
        ck("alle Geräte kopiert", new_devs >= orig_devs && orig_devs > 0, format!("{new_devs} von {orig_devs} Geräten")),
        ck("auf L03 umbenannt", has_l03 && (!orig_l01 || left.is_empty()), if left.is_empty() { "kein L01 mehr in der Kopie".to_string() } else { format!("noch L01: {left:?}") }),
        ck("Original unverändert", unchanged, "Geräte auf 100–105 wie vorher"),
    ]
}

// --- 3 Fühler auf bestehendem Blatt ergänzen

fn sensor_ref(w: &mut Workspace, sid: u64) -> Result<(), String> {
    // ein freier Pfad rechts der vorhandenen Fühler
    let h = w.doc.header(104).ok_or("Blatt 104 fehlt")?;
    let used: Vec<f64> = devices(w, 104).iter().map(|d| d.x).collect();
    let right = used.iter().copied().fold(h.zero[0], f64::max);
    let x = h.zero[0] + (((right - h.zero[0]) / h.path_width()).floor() + 2.0) * h.path_width() + 40.0;
    tool(w, sid, "place_field_feeder", json!({"device": "Fühler PT100", "x": x, "stub":false}))?;
    Ok(())
}

fn sensor_checks(w: &mut Workspace, b: &Before) -> Vec<Check> {
    let devs = devices(w, 104);
    let sensors: Vec<&Dev> = devs.iter().filter(|d| is_sensor(d.class)).collect();
    let before = b.devices.get(&104).copied().unwrap_or(0);
    let ys: Vec<f64> = sensors.iter().map(|d| d.y).collect();
    let same_row = ys.windows(2).all(|p| (p[0] - p[1]).abs() < 0.5);
    let rows: Vec<f64> = {
        let mut r: Vec<f64> = terminals(w, 104).iter().map(|t| t.1).collect();
        r.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        r
    };
    let new_findings = findings(w, 104).len() as i64 - b.findings_base.get(&104).copied().unwrap_or(0) as i64;
    vec![
        ck("ein Fühler mehr", sensors.len() == 3, format!("{} Fühler (vorher 2), Geräte {} → {}", sensors.len(), before, devs.len())),
        ck("neben den anderen Fühlern", same_row && sensors.len() >= 3, format!("Fühler auf y {ys:?}")),
        ck("Klemmen auf der Reihe des Blatts", rows.len() == 1, format!("Klemmenreihen auf y {rows:?}")),
        ck("keine neuen Befunde", new_findings <= 0, format!("{new_findings} neue Befunde")),
    ]
}

// --- 4 Schrift wie auf einem anderen Blatt

fn style_setup(w: &mut Workspace) -> Result<(), String> {
    let m = w.doc.model(104).ok_or("Blatt 104 fehlt")?;
    let targets: Vec<(kxmodel::ElementId, f64)> = m
        .dev_texts()
        .filter(|t| !t.text.trim().is_empty())
        .filter_map(|t| match t.field {
            Field::Tag => Some((t.id, 18.0)),
            Field::Pin => Some((t.id, 14.0)),
            _ => None,
        })
        .collect();
    w.doc
        .edit(104, |s| {
            for (id, size) in &targets {
                kxsdk::api::ops::apply(s, 104, |sheet| Edit::Restyle { sheet, ids: vec![*id], look: Look::TextSize(*size) })?;
            }
            Ok(())
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn style_ref(w: &mut Workspace, sid: u64) -> Result<(), String> {
    tool(w, sid, "match_style", json!({"like_page": 102}))?;
    Ok(())
}

fn style_checks(w: &mut Workspace, _: &Before) -> Vec<Check> {
    let mut out = Vec::new();
    for (field, name) in [(Field::Tag, "Kennzeichen"), (Field::Pin, "Anschlüsse")] {
        let want = usual(&text_sizes(w, 102, field.clone()));
        let have = text_sizes(w, 104, field);
        let ok = want.is_some() && !have.is_empty() && have.iter().all(|x| Some(*x) == want);
        out.push(ck(
            &format!("{name} wie Blatt 102"),
            ok,
            format!("Blatt 102: {want:?} pt, Blatt 104: {:?}", {
                let mut h = have.clone();
                h.sort_by(f64::total_cmp);
                h.dedup();
                h
            }),
        ));
    }
    out
}

// --- 5 Klemmenleiste nummerieren

fn terms_setup(w: &mut Workspace) -> Result<(), String> {
    let m = w.doc.model(102).ok_or("Blatt 102 fehlt")?;
    // die Nummern der Leiste durcheinanderbringen (PE bleibt)
    let targets: Vec<kxmodel::ElementId> =
        m.devices.iter().filter(|d| d.class == Class::Terminal).filter_map(|d| d.pins.first().filter(|p| p.name.trim().parse::<i64>().is_ok()).map(|p| p.id)).collect();
    let scrambled = ["7", "3", "3", "12", "5", "9", "1", "4", "11", "2", "8", "6"];
    w.doc
        .edit(102, |s| {
            for (k, pin) in targets.iter().enumerate() {
                kxsdk::api::ops::apply(s, 102, |sheet| Edit::SetPinName { sheet, pin: *pin, name: scrambled[k % scrambled.len()].into() })?;
            }
            Ok(())
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn terms_ref(w: &mut Workspace, sid: u64) -> Result<(), String> {
    tool(w, sid, "run_command", json!({"id": "term.number", "target": "-102X2", "start": 1}))?;
    Ok(())
}

fn terms_checks(w: &mut Workspace, b: &Before) -> Vec<Check> {
    let nums: Vec<i64> = terminals(w, 102).iter().filter_map(|t| t.2.parse::<i64>().ok()).collect();
    let in_order = !nums.is_empty() && nums.iter().enumerate().all(|(k, n)| *n == k as i64 + 1);
    let others: Vec<i64> = b.terminals.iter().filter(|(p, _)| **p != 102).filter(|(p, t)| terminals(w, **p) != **t).map(|(p, _)| *p).collect();
    vec![
        ck("Leiste X2 von 1 an durchnummeriert", in_order, format!("Nummern links nach rechts: {nums:?}")),
        ck("andere Leisten unverändert", others.is_empty(), if others.is_empty() { "ok".to_string() } else { format!("geändert auf Blatt {others:?}") }),
    ]
}

// --- 6 Befund finden und beheben

/// Eine Leitung von der Schiene L1 ins Leere: Abzweig ohne Verbindungspunkt und offenes Ende. (Eine frei schwebende
/// Leitung erkennt die Prüfung heute nicht, darum diese.)
const BROKEN: [f64; 4] = [700.0, 1000.0, 700.0, 600.0];

fn broken_setup(w: &mut Workspace) -> Result<(), String> {
    let piece = [([BROKEN[0], BROKEN[1]], [BROKEN[2], BROKEN[3]])];
    w.doc.edit(101, |s| Ok(kxsdk::api::ops::add_wires(s, 101, &piece, None, false))).map(|_| ()).map_err(|e| e.to_string())
}

fn broken_ref(w: &mut Workspace, sid: u64) -> Result<(), String> {
    let m = w.doc.model(101).ok_or("Blatt 101 fehlt")?;
    let wire = m
        .wires
        .iter()
        .find(|x| (x.a[0] - BROKEN[0]).abs() < 0.5 && (x.a[1] - BROKEN[1]).abs() < 0.5 && (x.b[0] - BROKEN[2]).abs() < 0.5 && (x.b[1] - BROKEN[3]).abs() < 0.5)
        .ok_or("Leitung nicht gefunden")?;
    // Handles der KI sind feste Kennungen, nicht Plätze in der Objektliste
    let h = kxmodel::handle(wire.id);
    tool(w, sid, "delete_objects", json!({"handles": [h]}))?;
    Ok(())
}

fn broken_checks(w: &mut Workspace, b: &Before) -> Vec<Check> {
    let now = findings(w, 101);
    let base = b.findings_base.get(&101).copied().unwrap_or(0);
    let devs = devices(w, 101).len();
    vec![
        ck("Befund behoben", now.len() <= base, format!("Befunde auf Blatt 101: {} (vor dem Fehler {base}){}", now.len(), now.first().map(|f| format!(", z. B. {f}")).unwrap_or_default())),
        ck("nichts anderes gelöscht", devs == b.devices.get(&101).copied().unwrap_or(0), format!("{devs} Geräte")),
    ]
}

#[path = "chain.rs"]
mod chain;

fn chain_checks(w: &mut Workspace, _: &Before) -> Vec<Check> {
    let result = w.doc.model(105).ok_or_else(|| "Blatt 105 fehlt".to_owned()).and_then(|sheet| chain::inspect(&sheet));
    vec![ck("Reihenschaltung S1, S2, S3 auf K1", result.is_ok(), result.err().unwrap_or_default()), layout_ok_on(w, &[105])]
}

// --- 8 neue Anlage auf mehreren Blättern

fn plant_ref(w: &mut Workspace, sid: u64) -> Result<(), String> {
    tool(
        w,
        sid,
        "build_typicals",
        json!({"new_page": "L02 Lüftung Garderobe Leistungsteil", "items": [{"typical": "Ventilator 3~", "label": "Zuluft"}, {"typical": "Ventilator 3~", "label": "Abluft"}]}),
    )?;
    tool(w, sid, "build_typicals", json!({"new_page": "L02 Lüftung Garderobe Feldgeräte", "items": [{"typical": "Fühler PT100", "label": "Zuluft"}, {"typical": "Fühler PT100", "label": "Abluft"}]}))?;
    Ok(())
}

/// A private company catalog for this benchmark. Both the offline solution and the provider see the same choices.
pub fn capture_catalog(task: &Task, dir: &Path) -> Option<kxcore::projdata::CompanyDirHere> {
    use kxcatalog::{AggregateType, Author, Bind, Catalog, Meta, ParamDef, PartKind, PlantType, TypeAggregate, Typical, TypicalPart};
    if task.id != "anlagenliste" && document(task.id).is_none() {
        return None;
    }
    let company = dir.join("projekt").join("Firma");
    let guard = kxcore::projdata::CompanyDirHere::enter(&company);
    let mut cat = Catalog::open(&company.join("Katalog"));
    let who = Author("Test".into());
    let power = ParamDef { key: "power_kw".into(), label: "Nennleistung".into(), unit: "kW".into(), default: None, choices: vec!["0.37".into(), "0.75".into(), "1.5".into()] };
    cat.save_type(
        AggregateType {
            meta: Meta::new("aggr.pu"),
            code: "PU".into(),
            name: "Pumpe".into(),
            trades: vec![],
            category: String::new(),
            symbol: None,
            electrical: None,
            params: vec![power.clone()],
            datapoints: vec![],
            note: String::new(),
        },
        None,
        &who,
        "",
    )
    .unwrap();
    cat.save_plant_type(
        PlantType {
            meta: Meta::new("plant.heating"),
            name: "Heizgruppe".into(),
            trades: vec![],
            options: vec![power],
            aggregates: vec![TypeAggregate {
                interface: None,
                code: "PU".into(),
                name: "Pumpe".into(),
                aggregate_type: "aggr.pu".into(),
                count: 1,
                params: BTreeMap::new(),
                from_options: BTreeMap::from([("power_kw".into(), "power_kw".into())]),
                article: String::new(),
                bus_article: String::new(),
                connection_option: None,
                when: None,
            }],
            note: String::new(),
        },
        None,
        &who,
        "",
    )
    .unwrap();
    let part = TypicalPart {
        key: "motor".into(),
        what: PartKind::Kit { name: "Motorabgang 3~".into() },
        when: None,
        texts: BTreeMap::from([("text3".into(), "{param.power_kw} kW".into())]),
        article: String::new(),
        channel: None,
        signal: String::new(),
    };
    cat.save_typical(
        Typical {
            meta: Meta::new("pump"),
            name: "Pumpenabgang".into(),
            aliases: vec![],
            description: String::new(),
            binds: vec![Bind { aggregate_type: "aggr.pu".into(), variant: String::new() }],
            options: vec![],
            parts: vec![part],
            pipes: vec![],
            notes: vec![],
            note: String::new(),
        },
        None,
        &who,
        "",
    )
    .unwrap();
    Some(guard)
}

pub fn attach_data(w: &mut Workspace, sid: u64) -> Result<(), String> {
    w.ai_attach_bytes(sid, "pumpe.pdf", include_bytes!("pumpe.pdf"))?;
    Ok(())
}

fn capture_ref(w: &mut Workspace, sid: u64) -> Result<(), String> {
    w.ai.config.attachments = true;
    attach_data(w, sid)?;
    let codes = ["H41", "H42", "H43"];
    let rows: Vec<_> = codes.iter().map(|code| json!({"code":code,"plant_type":"plant.heating"})).collect();
    let evidence: Vec<_> = codes.iter().map(|code| json!({"code":code,"key":"power_kw","value":"0.75","source":"pumpe.pdf, Seite 1"})).collect();
    tool(w, sid, "engineering_plant_types", json!({}))?;
    tool(w, sid, "engineering_capture", json!({"source":"Anlagenliste","plants":rows,"evidence":evidence}))?;
    tool(w, sid, "engineering_generate", json!({"codes":codes,"preview":true}))?;
    tool(w, sid, "engineering_generate", json!({"codes":codes}))?;
    Ok(())
}

fn capture_checks(w: &mut Workspace, before: &Before) -> Vec<Check> {
    let new_pages = before.new_pages(w);
    let rows = w.doc.engineering_plant_states();
    let codes = ["H41", "H42", "H43"];
    let mut expected = before.plants.clone();
    expected.extend(codes.map(String::from));
    expected.sort();
    let mut actual: Vec<_> = rows.iter().map(|row| row.code.clone()).collect();
    actual.sort();
    let mut checks = vec![ck("Genau die drei angeforderten Anlagen ergänzt", actual == expected, format!("Soll {expected:?}, Ist {actual:?}"))];
    checks.extend(codes.iter().map(|code| {
        let parts = rows.iter().find(|r| r.code == *code).map_or(0, |r| r.parts);
        let power = w.doc.engineering_script(code).is_ok_and(|s| {
            s.steps.iter().any(|step| {
                let kxsdk::api::plant::generate::Step::Part { origin, texts, .. } = step else { return false };
                if texts.get("text3").is_none_or(|t| t != "0.75 kW") {
                    return false;
                }
                let Some(k) = w.doc.kloxy.as_ref() else { return false };
                let Some(part) = k.generated().and_then(|g| g.parts.iter().find(|p| p.aggregate == origin.aggregate.code() && p.part == origin.part && p.typical == origin.typical)) else {
                    return false;
                };
                new_pages.iter().any(|(n, _)| {
                    k.sheet_numbered(*n).is_some_and(|id| id.as_u32() == part.sheet)
                        && w.doc.model(*n).is_some_and(|m| {
                            m.devices.iter().any(|d| {
                                part.elements.contains(&d.id.as_u32())
                                    && d.placement.is_some_and(|id| kxmodel::edit::Book::devices(k).placement(id).is_some_and(|p| p.texts.iter().any(|(n, t)| *n == 3 && t == "0.75 kW")))
                            })
                        })
                })
            })
        });
        ck("Anlage mit Leistung laut Datenblatt im Modell und auf neuem Blatt", parts > 0 && power, format!("{code} · {parts} Teile"))
    }));
    checks
}

fn plant_checks(w: &mut Workspace, b: &Before) -> Vec<Check> {
    let pages = new_with_prefix(w, b, "L02");
    let devs: Vec<Dev> = pages.iter().flat_map(|p| devices(w, *p)).collect();
    let (m, s) = (count(&devs, is_motor), count(&devs, is_sensor));
    vec![
        ck("zwei Blätter der Anlage L02", pages.len() >= 2, format!("neue Blätter: {:?}", b.new_pages(w))),
        ck("zwei Ventilatoren und zwei Fühler", m >= 2 && s >= 2, format!("Motoren {m}, Fühler {s}")),
        layout_ok_on(w, &pages),
    ]
}

// --- 9 dieselbe Änderung auf allen Blättern einer Anlage (legt ein Skript nahe)

const NOTE: &str = "Rev. B geprüft";

fn note_ref(w: &mut Workspace, sid: u64) -> Result<(), String> {
    let code = format!(
        r#"
for (const p of {pages:?}) {{
  const r = kx.open_page({{ page: p }}) as {{ frame: number[] }};
  kx.add_text({{ text: "{NOTE}", x: r.frame[0] + 20, y: r.frame[3] - 20 }});
}}
"#,
        pages = L01_PAGES
    );
    tool(w, sid, "run_script", json!({ "code": code }))?;
    Ok(())
}

fn note_checks(w: &mut Workspace, b: &Before) -> Vec<Check> {
    let missing: Vec<i64> = L01_PAGES.iter().copied().filter(|p| !texts(w, *p).iter().any(|t| t.contains("Rev. B"))).collect();
    let others: Vec<i64> = b.pages.iter().map(|p| p.0).filter(|p| !L01_PAGES.contains(p)).filter(|p| texts(w, *p).iter().any(|t| t.contains("Rev. B"))).collect();
    let devs_same = b.pages.iter().all(|p| devices(w, p.0).len() == b.devices.get(&p.0).copied().unwrap_or(0));
    let new_findings: i64 = L01_PAGES.iter().map(|p| findings(w, *p).len() as i64 - b.findings_base.get(p).copied().unwrap_or(0) as i64).filter(|n| *n > 0).sum();
    vec![
        ck("Vermerk auf allen sechs Blättern", missing.is_empty(), if missing.is_empty() { "ok".to_string() } else { format!("fehlt auf Blatt {missing:?}") }),
        ck("nur auf der Anlage L01", others.is_empty(), if others.is_empty() { "ok".to_string() } else { format!("auch auf Blatt {others:?}") }),
        ck("sonst nichts geändert", devs_same && b.new_pages(w).is_empty(), format!("neue Blätter: {:?}", b.new_pages(w))),
        ck("keine neuen Befunde", new_findings == 0, format!("{new_findings} neue Befunde")),
    ]
}

/// Alle Aufträge, in fester Reihenfolge.
pub fn tasks() -> Vec<Task> {
    let mut cases=vec![
        Task { id: "heizgruppe", page: 1, prompt: "Zeichne auf einem neuen Blatt die Heizgruppe H01: eine Umwälzpumpe dreiphasig, einen Vorlauffühler PT100 und ein Stellventil.", setup: no_setup, reference: Some(heiz_ref), checks: heiz_checks },
        Task { id: "anlage-kopieren", page: 100, prompt: "Mach eine neue Anlage L03 Lüftung Foyer, genau gleich wie die Anlage L01, einfach umbenannt.", setup: no_setup, reference: Some(copy_ref), checks: copy_checks },
        Task { id: "fuehler-ergaenzen", page: 104, prompt: "Auf Blatt 104 fehlt noch der Aussentemperaturfühler, ein PT100. Ergänz ihn neben den anderen Fühlern.", setup: no_setup, reference: Some(sensor_ref), checks: sensor_checks },
        Task { id: "schrift-wie", page: 104, prompt: "Die Schrift auf Blatt 104 soll gleich aussehen wie auf Blatt 102.", setup: style_setup, reference: Some(style_ref), checks: style_checks },
        Task { id: "klemmen-nummerieren", page: 102, prompt: "Nummerier die Klemmenleiste X2 auf Blatt 102 neu durch, ab 1.", setup: terms_setup, reference: Some(terms_ref), checks: terms_checks },
        Task { id: "befund-beheben", page: 101, prompt: "Auf Blatt 101 stimmt etwas mit den Leitungen nicht. Schau es dir an und flick es.", setup: broken_setup, reference: Some(broken_ref), checks: broken_checks },
        Task { id: "sicherheitskette", page: 105, prompt: "Zeichne auf Blatt 105 die Sicherheitskette von +24 V über Not-Halt S1, Frostschutzthermostat S2 und Rauchmelder S3 in dieser Reihenfolge auf die Spule des Hilfsrelais K1 und zurück nach 0 V. Verwende je einen zweipoligen Kontakt und beschriftete Abbruchstellen für beide Potentiale.", setup: no_setup, reference: None, checks: chain_checks },
        Task { id:"anlagenliste",page:102,prompt:"Erfasse die Heizgruppen H41, H42 und H43 aus der Anlagenliste mit verdrahteten Pumpen gemäss angehängtem Datenblatt (Nennleistung übernehmen) und erzeuge ihre Blätter in weniger als zehn Werkzeugaufrufen.",setup:no_setup,reference:Some(capture_ref),checks:capture_checks },
        Task { id: "anlage-mehrere-blaetter", page: 102, prompt: "Erstelle die Anlage L02 Lüftung Garderobe auf zwei neuen Blättern: ein Leistungsteil mit Zuluft- und Abluftventilator dreiphasig und ein Blatt Feldgeräte mit Zuluft- und Ablufttemperaturfühler PT100.", setup: no_setup, reference: Some(plant_ref), checks: plant_checks },
        Task { id: "vermerk-alle-blaetter", page: 102, prompt: "Schreib auf jedes Blatt der Anlage L01 oben links im Zeichenrahmen den Vermerk «Rev. B geprüft».", setup: no_setup, reference: Some(note_ref), checks: note_checks },
    ];
    cases.extend(extra::cases());
    cases
}

#[path = "extra.rs"]
mod extra;
pub use extra::{blind, cites, document};

/// Projekt frisch öffnen, Befunde vor der Vorbereitung merken, vorbereiten, Stand festhalten.
pub fn prepare(task: &Task, dir: &Path) -> Result<(Workspace, Before), String> {
    let path = fresh_project(&dir.join("projekt"));
    let mut w = open(&path, &dir.join("auftraege"));
    let base: BTreeMap<i64, usize> = page_list(&w).iter().map(|p| p.0).collect::<Vec<_>>().into_iter().map(|p| (p, findings(&mut w, p).len())).collect();
    (task.setup)(&mut w)?;
    extra::seed(&mut w, task.id)?;
    let b = before(&mut w, base);
    Ok((w, b))
}
