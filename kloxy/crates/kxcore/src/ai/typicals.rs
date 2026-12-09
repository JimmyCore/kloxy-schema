//! Elektro-Typicals: eine Gruppe in einem Werkzeugaufruf statt Symbol für Symbol.
//!
//! - **Typical** = benanntes Rezept aus Teilen: ein Paket unter den Schienen (`insert.kit`: Schutz, Klemmen, Verbraucher)
//!   und/oder ein Feldabgang (Klemmen, Kabel, Feldgerät in den Bändern des Firmenstandards). Mitgeliefert sind die
//!   üblichen Abgänge (Pumpe/Motor/Ventilator 3~, Heizung 3~, Abgang 1~/3~); jedes Feldgerät der Bibliothek (Fühler PT100,
//!   Stellantrieb …) gilt zusätzlich als Typical. Eigene liegen im Firmenordner unter `Typicals/*.json`
//!   (`{ "name": "Pumpe Biral 1~", "beschreibung": "…", "alias": ["…"], "teile": [{ "paket": "Abgang 1~" }, { "feldgeraet": "Motor 1~" }] }`)
//!   und gehen vor.
//! - **`build_typicals`** setzt eine Liste von Typicals von links nach rechts in freie Pfade (auf Wunsch zuerst ein neues
//!   Blatt), legt fehlende Schienen an, setzt Feldabgänge auf die Klemmenreihe der Pakete und liefert alles als einen
//!   Vorschlag. Was nicht mehr aufs Blatt passt, steht im Ergebnis (der Agent nimmt ein weiteres Blatt).

use crate::workspace::Workspace;
use kxsdk::wiring::kits::{rails_of, KITS, RAIL_STEP};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Typical {
    pub name: String,
    pub beschreibung: String,
    pub alias: Vec<String>,
    pub teile: Vec<Part>,
}

/// Ein Teil: genau eines von beiden.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Part {
    /// Paket unter den Schienen (Name aus `kxsdk::wiring::kits::KITS`)
    pub paket: String,
    /// Feldgerät der Bibliothek (Name oder Teil davon)
    pub feldgeraet: String,
}

/// Eingabe von `build_typicals`.
#[derive(Deserialize, schemars::JsonSchema)]
pub(crate) struct BuildTypicals {
    #[schemars(with = "Vec<ItemSchema>", length(min = 1, max = 16))]
    pub items: Vec<ItemIn>,
    /// Titel eines neuen Blatts, auf das gezeichnet wird
    #[serde(default)]
    pub new_page: Option<String>,
    /// bestehendes Blatt; ohne Angabe das des Auftrags
    #[serde(default)]
    pub page: Option<i64>,
}

/// Ein Typical der Liste: nur der Name oder mit Zweck (Modelle schreiben beides).
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum ItemIn {
    Name(String),
    Full {
        typical: String,
        #[serde(default)]
        label: String,
    },
}

// So sieht das Modell ein Typical der Liste. (nur Schema; Kommentar mit // geht nicht ins Schema)
#[derive(schemars::JsonSchema)]
#[allow(dead_code)] // nur Schema
struct ItemSchema {
    /// Name aus list_typicals, z. B. 'Pumpe 3~' oder 'Fühler PT100'; ein Feldgerät auch nach Rolle ('Stellventil', 'Frostschutzthermostat')
    typical: String,
    /// wofür, z. B. 'Vorlaufpumpe'
    label: Option<String>,
}

fn t(name: &str, desc: &str, alias: &[&str], kit: &str) -> Typical {
    Typical { name: name.into(), beschreibung: desc.into(), alias: alias.iter().map(|a| a.to_string()).collect(), teile: vec![Part { paket: kit.into(), feldgeraet: String::new() }] }
}

/// Mitgelieferte Typicals.
pub fn builtin() -> Vec<Typical> {
    vec![
        t(
            "Pumpe 3~",
            "Motorschutzschalter, Klemmen U V W PE, Drehstrommotor",
            &["Motor 3~", "Ventilator 3~", "Umwälzpumpe 3~", "Drehstrompumpe", "Pumpe Drehstrom", "Ventilator Drehstrom"],
            "Motorabgang 3~",
        ),
        t("Heizung 3~", "Leitungsschutz 3-polig, Klemmen, Heizung 3PE", &["Elektroheizung", "Heizregister 3~"], "Heizung 3~"),
        t("Abgang 3~", "Leitungsschutz 3-polig, Klemmen L1 L2 L3 N PE, Abgang", &["Verbraucher 3~"], "Abgang 3~"),
        t("Abgang 1~", "Leitungsschutz 1-polig, Klemmen L N PE, Abgang", &["Pumpe 1~", "Motor 1~", "Ventilator 1~", "Verbraucher 1~", "Steckdose"], "Abgang 1~"),
    ]
}

/// Eigene Typicals im Ordner (`*.json`, je Datei eines oder eine Liste); defekte Dateien zählen nicht.
pub fn company(dir: &Path) -> Vec<Typical> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).collect();
    files.sort();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        if let Ok(v) = serde_json::from_str::<Vec<Typical>>(&text) {
            out.extend(v);
        } else if let Ok(one) = serde_json::from_str::<Typical>(&text) {
            out.push(one);
        }
    }
    out.retain(|t| !t.name.trim().is_empty() && !t.teile.is_empty());
    out
}

/// Ordner der eigenen Typicals: `<Firma>/Typicals`.
pub fn company_typicals_dir() -> std::path::PathBuf {
    crate::base::settings::company_dir().join("Typicals")
}

/// Eigene vor mitgelieferten (gleicher Name: das eigene gilt).
pub fn all_in(dir: &Path) -> Vec<Typical> {
    let mut v = company(dir);
    for b in builtin() {
        if !v.iter().any(|o| o.name.eq_ignore_ascii_case(&b.name)) {
            v.push(b);
        }
    }
    v
}

fn norm(s: &str) -> String {
    s.to_lowercase().replace(['-', '_', '/'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Typical zu einem Namen: genau (Name oder Alias), dann enthalten.
pub fn find<'a>(list: &'a [Typical], want: &str) -> Option<&'a Typical> {
    let w = norm(want);
    let names = |t: &'a Typical| std::iter::once(t.name.as_str()).chain(t.alias.iter().map(|a| a.as_str())).map(norm);
    list.iter().find(|t| names(t).any(|n| n == w)).or_else(|| list.iter().find(|t| names(t).any(|n| w.contains(&n) || n.contains(&w))))
}

/// Feldgerät zu einem Wunsch: genau, enthalten, sonst das mit den meisten gemeinsamen Wörtern.
pub fn best_device<'a>(devices: &'a [String], want: &str) -> Option<&'a String> {
    let w = norm(want);
    if let Some(d) = devices.iter().find(|d| norm(d) == w).or_else(|| devices.iter().find(|d| norm(d).contains(&w) || w.contains(&norm(d)))) {
        return Some(d);
    }
    let words: Vec<&str> = w.split(' ').filter(|x| x.chars().count() >= 3).collect();
    devices.iter().map(|d| (words.iter().filter(|x| norm(d).contains(**x)).count(), d)).filter(|(n, _)| *n > 0).max_by_key(|(n, _)| *n).map(|(_, d)| d)
}

/// Breite eines Pakets: seine Adern im Schienenraster und Luft bis zum nächsten.
fn kit_width(k: usize) -> f64 {
    RAIL_STEP * (KITS[k].phases.len() + KITS[k].extras.len()) as f64 + 40.0
}
/// Platz eines Feldabgangs um seine linke Ader (`team::FEEDER_SPACE`): 40 links, 170 rechts, dazu Luft.
const FEEDER_LEFT: f64 = 40.0;
const FEEDER_WIDTH: f64 = 230.0;

enum Step {
    Kit(usize),
    Feeder(String),
}

impl Workspace {
    pub(crate) fn field_device_names(&mut self, si: usize) -> Vec<String> {
        self.field_devices_kinds(si).into_iter().map(|(n, _)| n).collect()
    }

    /// Feldgeräte der Bibliotheken mit ihrer Art (für die Wahl nach Rolle).
    fn field_devices_kinds(&mut self, si: usize) -> Vec<(String, String)> {
        self.run_tool(si, "list_field_devices", &json!({}))
            .ok()
            .and_then(|(v, _)| v["devices"].as_array().map(|a| a.iter().filter_map(|d| Some((d["device"].as_str()?.to_string(), d["kind"].as_str().unwrap_or("").to_string()))).collect()))
            .unwrap_or_default()
    }

    /// Vorbilder für die Schrift neuer Symbole auf Blatt `page`: die bis zu zwölf nächsten Stromlaufblätter, die schon vor
    /// dem Vorschlag da waren (nicht das Blatt selbst). Mehrere, damit ein einzelnes verzeichnetes Blatt nicht den Ton
    /// angibt: es gilt je Textart der häufigste Stil über alle. Leer: das Projekt hat keine.
    fn style_model(&mut self, page: i64) -> Vec<i64> {
        let before: Option<Vec<i64>> = self.doc.proposal.current.as_ref().map(|p| p.tx.base_pages().collect());
        let Some(s) = self.doc.session.as_mut() else { return Vec::new() };
        let mut nums: Vec<i64> = s.page_list().iter().map(|p| p.0).filter(|n| *n != page && before.as_ref().is_none_or(|b| b.contains(n))).collect();
        nums.sort_by_key(|n| ((*n - page).abs(), *n > page));
        nums.into_iter().take(60).filter(|n| s.ensure_loaded(*n).is_ok() && s.doc(*n).is_some_and(|d| !kxsdk::wiring::feeder::terminal_rows(d).is_empty())).take(12).collect()
    }

    /// `list_typicals`: was es gibt (eigene, mitgelieferte, Feldgeräte).
    pub(crate) fn ai_list_typicals(&mut self, si: usize) -> Result<(Value, String), String> {
        let list = all_in(&company_typicals_dir());
        let devices = self.field_device_names(si);
        let v: Vec<Value> = list.iter().map(|t| json!({ "name": t.name, "description": t.beschreibung, "alias": t.alias })).collect();
        let n = v.len() + devices.len();
        Ok((
            json!({ "typicals": v, "field_devices": devices, "note": "Jedes Feldgerät ist auch ein Typical (Feldabgang: Klemmen, Kabel, Gerät). build_typicals setzt eine ganze Liste in einem Aufruf." }),
            format!("Typicals gelesen ({n})"),
        ))
    }

    /// `build_typicals`: siehe Modulkopf.
    pub(crate) fn ai_build_typicals(&mut self, si: usize, a: BuildTypicals) -> Result<(Value, String), String> {
        let items: Vec<(String, String)> = a
            .items
            .iter()
            .map(|it| match it {
                ItemIn::Name(s) => (s.trim().to_string(), String::new()),
                ItemIn::Full { typical, label } => (typical.trim().to_string(), label.trim().to_string()),
            })
            .filter(|(t, _)| !t.is_empty())
            .collect();
        if items.is_empty() || items.len() > 16 {
            return Err("1 bis 16 Typicals angeben.".into());
        }
        // alles auflösen, bevor etwas gezeichnet wird
        let list = all_in(&company_typicals_dir());
        let kinds = self.field_devices_kinds(si);
        let devices: Vec<String> = kinds.iter().map(|(n, _)| n.clone()).collect();
        let pairs: Vec<(&str, &str)> = kinds.iter().map(|(n, k)| (n.as_str(), k.as_str())).collect();
        // ein Feldgerät nach Namen, sonst nach der Rolle, die das Wort meint („Stellventil“ → das Ventil der Bibliothek)
        let device = |want: &str| best_device(&devices, want).cloned().or_else(|| kxsdk::wiring::feeder::by_role(&pairs, want).map(str::to_string));
        let mut plan: Vec<(String, Vec<Step>)> = Vec::new();
        let mut unknown = Vec::new();
        for (want, label) in &items {
            let steps: Option<Vec<Step>> = match find(&list, want) {
                Some(t) => t
                    .teile
                    .iter()
                    .map(|p| if !p.paket.trim().is_empty() { KITS.iter().position(|k| k.name.eq_ignore_ascii_case(p.paket.trim())).map(Step::Kit) } else { device(&p.feldgeraet).map(Step::Feeder) })
                    .collect(),
                None => device(want).map(|d| vec![Step::Feeder(d)]),
            };
            // nach Rolle gewählt: sagen, welches Gerät es wurde
            let chosen = match steps.as_deref() {
                Some([Step::Feeder(d)]) if find(&list, want).is_none() && !d.eq_ignore_ascii_case(want) => format!(" → {d}"),
                _ => String::new(),
            };
            match steps {
                Some(s) => plan.push((if label.is_empty() { format!("{want}{chosen}") } else { format!("{want} ({label}){chosen}") }, s)),
                None => unknown.push(want.clone()),
            }
        }
        if !unknown.is_empty() {
            return Err(format!(
                "Typical „{}“ gibt es nicht. Typicals: {}. Feldgeräte: {}.",
                unknown.join("“, „"),
                list.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", "),
                devices.join(", ")
            ));
        }
        // neues Blatt (Formular wie das Blatt des Auftrags)
        let mut lines: Vec<String> = Vec::new();
        if let Some(title) = a.new_page.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            let (_, l) = self.run_tool(si, "add_page", &json!({ "title": title }))?;
            lines.push(l);
        } else if let Some(p) = a.page {
            if self.doc.session.as_ref().and_then(|s| s.doc(p)).is_none() && self.doc.session.as_mut().is_some_and(|s| s.ensure_loaded(p).is_err()) {
                return Err(format!("Blatt {p} gibt es nicht."));
            }
            self.ai.sessions[si].ctx_page = p;
        }
        let page = self.ai.sessions[si].ctx_page;
        let (frame, mut x) = {
            let s = self.doc.session.as_mut().ok_or("Kein Schema geöffnet.")?;
            s.ensure_loaded(page).map_err(|e| e.to_string())?;
            let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
            let f = doc.header().frame;
            // rechts vom Bestehenden im Zeichenrahmen anfangen (Formular und Schienen zählen nicht)
            let rails: Vec<f64> = rails_of(doc).iter().map(|r| r.y).collect();
            let used = doc
                .objects
                .iter()
                .filter(|o| !o.is_locked())
                .filter_map(|o| o.bbox())
                .filter(|b| b[0] >= f[0] - 1.0 && b[2] <= f[0] + f[2] + 1.0 && b[1] >= f[1] - 1.0 && b[3] <= f[1] + f[3] + 1.0)
                // waagrechte Schienen über die ganze Breite zählen nicht als belegt
                .filter(|b| !((b[3] - b[1]).abs() < 0.5 && rails.iter().any(|y| (y - b[1]).abs() < 0.5)))
                .map(|b| b[2])
                .fold(f64::MIN, f64::max);
            let start = if used > f64::MIN { used + 40.0 } else { f[0] + 60.0 };
            // Pakete hängen an den Schienen: nicht links von deren Anfang (vorhandene oder die, die das erste Paket anlegt)
            let rail_x0 = rails_of(doc).iter().map(|r| r.x0).fold(f64::MAX, f64::min);
            let rail_x0 = if rail_x0 < f64::MAX { rail_x0 } else { kxsdk::wiring::kits::rail_geometry(s, page).0 };
            let start = start.max(rail_x0 + 20.0);
            // Pfad 0 ist der Rand (Verweise der Schienen): Geräte erst ab dem ersten nummerierten Pfad, sonst bekommen sie
            // kein Kennzeichen nach Pfad
            let h = s.doc(page).ok_or("Blatt nicht gefunden")?.header();
            let start = if h.path_at(start) <= 0 { start.max(h.zero[0] + h.path_width() * (1 - h.first_path()) as f64 + 20.0) } else { start };
            (f, (start / 10.0).ceil() * 10.0)
        };
        let right = frame[0] + frame[2] - 20.0;
        let mut placed: Vec<Value> = Vec::new();
        let mut errors: Vec<String> = Vec::new();
        let mut left_over: Vec<String> = Vec::new();
        for (name, steps) in plan {
            let need: f64 = steps
                .iter()
                .map(|s| match s {
                    Step::Kit(k) => kit_width(*k),
                    Step::Feeder(_) => FEEDER_WIDTH,
                })
                .sum();
            if x + need > right {
                left_over.push(name);
                continue;
            }
            let mut done = Vec::new();
            for st in steps {
                match st {
                    Step::Kit(k) => {
                        match self.ai_run_command(si, super::commands::RunCommand { id: "insert.kit".into(), target: Some(KITS[k].name.to_string()), x: Some(x), ..Default::default() }) {
                            Ok((_, l)) => done.push(l),
                            Err(e) => errors.push(format!("{name}: {e}")),
                        }
                        x += kit_width(k);
                    }
                    Step::Feeder(dev) => {
                        // auf die Klemmenlinie des Blattaufbaus (unten im Blatt, Feldgeräte darunter): das Werkzeug kennt sie
                        match self.run_tool(si, "place_field_feeder", &json!({ "device": dev, "x": x + FEEDER_LEFT, "stub": false })) {
                            Ok((v, l)) => {
                                done.push(l);
                                if let Some(t) = v["device_tag"].as_str() {
                                    done.push(format!("Gerät {t}"));
                                }
                            }
                            Err(e) => errors.push(format!("{name}: {e}")),
                        }
                        x += FEEDER_WIDTH;
                    }
                }
            }
            placed.push(json!({ "typical": name, "done": done }));
        }
        // Schrift wie im Projekt: Neue Symbole bringen die Schrift der Bibliothek mit (oft grösser und in anderer Schriftart
        // als die Blätter des Projekts). Das Neue bekommt darum gleich den Stil des nächsten bestehenden Stromlaufblatts.
        let mut styled = String::new();
        if !placed.is_empty() {
            let likes = self.style_model(page);
            if !likes.is_empty() {
                if let Ok((v, _)) = self.run_tool(si, "match_style", &json!({ "like_pages": likes, "what": ["texte"], "only_new": true })) {
                    if v["applied"].as_u64().unwrap_or(0) > 0 {
                        styled = ", Schrift wie im Projekt".to_string();
                    }
                }
            }
        }
        let n = placed.len();
        let line = format!("{n} Typicals gesetzt auf Blatt {page}{styled}{}", if left_over.is_empty() { String::new() } else { format!(", {} passen nicht mehr", left_over.len()) });
        lines.push(line.clone());
        Ok((
            json!({
                "ok": errors.is_empty(),
                "page": page,
                "placed": placed,
                "errors": errors,
                "no_room": left_over,
                "next": if left_over.is_empty() { "Prüfe mit check_consistency und berichte kurz." } else { "Was nicht passt: build_typicals noch einmal mit new_page für den Rest." }
            }),
            lines.join("; "),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_aliases_and_devices_are_found() {
        let list = builtin();
        assert_eq!(find(&list, "pumpe 3~").unwrap().name, "Pumpe 3~");
        assert_eq!(find(&list, "Umwälzpumpe 3~").unwrap().name, "Pumpe 3~");
        assert_eq!(find(&list, "Pumpe 1~").unwrap().name, "Abgang 1~");
        assert!(find(&list, "Fühler PT100").is_none());
        let devs = vec!["Fühler PT100".to_string(), "Drehstrom-Motor 3~".to_string(), "Stellantrieb 0-10 V".to_string()];
        assert_eq!(best_device(&devs, "PT100").unwrap(), "Fühler PT100");
        assert_eq!(best_device(&devs, "Stellantrieb 0-10V Belimo").unwrap(), "Stellantrieb 0-10 V");
        assert!(best_device(&devs, "Kaffeemaschine").is_none());
    }

    #[test]
    fn company_typicals_come_first() {
        let dir = std::env::temp_dir().join(format!("kxcore-typicals-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.json"), r#"{"name": "Pumpe 3~", "beschreibung": "eigene", "teile": [{"paket": "Abgang 3~"}]}"#).unwrap();
        std::fs::write(dir.join("b.json"), r#"[{"name": "Heizgruppe", "teile": [{"paket": "Motorabgang 3~"}, {"feldgeraet": "PT100"}]}]"#).unwrap();
        std::fs::write(dir.join("kaputt.json"), "{").unwrap();
        let all = all_in(&dir);
        assert_eq!(find(&all, "Pumpe 3~").unwrap().beschreibung, "eigene");
        assert_eq!(find(&all, "heizgruppe").unwrap().teile.len(), 2);
        assert_eq!(all.iter().filter(|t| t.name == "Pumpe 3~").count(), 1);
    }
}
