//! Electrical typicals: a group in one tool call instead of symbol by symbol.
//!
//! - **Typical** = named recipe of parts: a package under the rails (`insert.kit`: protection, terminals, load)
//!   and/or a field feeder (terminals, cable, field device in the bands of the company standard). Delivered are the
//!   usual feeders (pump/motor/fan 3~, heater 3~, feeder 1~/3~); every field device of the library (sensor PT100,
//!   actuator …) also counts as a typical. Own ones lie in the company folder under `Typicals/*.json`
//!   (`{ "name": "Pumpe Biral 1~", "beschreibung": "…", "alias": ["…"], "teile": [{ "paket": "Abgang 1~" }, { "feldgeraet": "Motor 1~" }] }`)
//!   and take precedence.
//! - **`build_typicals`** places a list of typicals from left to right on free paths (on request a new
//!   sheet first), creates missing rails, puts field feeders on the terminal row of the packages and returns everything as one
//!   proposal. What no longer fits on the sheet is in the result (the agent takes a further sheet).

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

/// A part: exactly one of the two.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Part {
    /// Paket unter den Schienen (Name aus `kxsdk::wiring::kits::KITS`)
    pub paket: String,
    /// Feldgerät der Bibliothek (Name oder Teil davon)
    pub feldgeraet: String,
}

/// Input of `build_typicals`.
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

/// A typical of the list: just the name or with a purpose (models write both).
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

// How the model sees a typical of the list; schema only.
#[derive(schemars::JsonSchema)]
#[allow(dead_code)] // schema only
struct ItemSchema {
    /// Name aus list_typicals, z. B. 'Pumpe 3~' oder 'Fühler PT100'; ein Feldgerät auch nach Rolle ('Stellventil', 'Frostschutzthermostat')
    typical: String,
    /// wofür, z. B. 'Vorlaufpumpe'
    label: Option<String>,
}

fn t(name: &str, desc: &str, alias: &[&str], kit: &str) -> Typical {
    Typical { name: name.into(), beschreibung: desc.into(), alias: alias.iter().map(|a| a.to_string()).collect(), teile: vec![Part { paket: kit.into(), feldgeraet: String::new() }] }
}

/// Delivered typicals.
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

/// Own typicals in the folder (`*.json`, one or a list per file); broken files do not count.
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

/// Folder of the own typicals: `<company>/Typicals`.
pub fn company_typicals_dir() -> std::path::PathBuf {
    crate::base::settings::company_dir().join("Typicals")
}

/// Own before delivered (same name: the own one wins).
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

/// Typical for a name: exact (name or alias), then contained.
pub fn find<'a>(list: &'a [Typical], want: &str) -> Option<&'a Typical> {
    let w = norm(want);
    let names = |t: &'a Typical| std::iter::once(t.name.as_str()).chain(t.alias.iter().map(|a| a.as_str())).map(norm);
    list.iter().find(|t| names(t).any(|n| n == w)).or_else(|| list.iter().find(|t| names(t).any(|n| w.contains(&n) || n.contains(&w))))
}

/// Field device for a request: exact, contained, else the one with the most words in common.
pub fn best_device<'a>(devices: &'a [String], want: &str) -> Option<&'a String> {
    let w = norm(want);
    if let Some(d) = devices.iter().find(|d| norm(d) == w).or_else(|| devices.iter().find(|d| norm(d).contains(&w) || w.contains(&norm(d)))) {
        return Some(d);
    }
    let words: Vec<&str> = w.split(' ').filter(|x| x.chars().count() >= 3).collect();
    devices.iter().map(|d| (words.iter().filter(|x| norm(d).contains(**x)).count(), d)).filter(|(n, _)| *n > 0).max_by_key(|(n, _)| *n).map(|(_, d)| d)
}

/// Width of a package: its cores in the rail grid and air up to the next.
fn kit_width(k: usize) -> f64 {
    RAIL_STEP * (KITS[k].phases.len() + KITS[k].extras.len()) as f64 + 40.0
}
/// Space of a field feeder around its left core (`team::FEEDER_SPACE`): 40 left, 170 right, plus air.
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

    /// Field devices of the libraries with their kind (for the choice by role).
    fn field_devices_kinds(&mut self, si: usize) -> Vec<(String, String)> {
        self.run_tool(si, "list_field_devices", &json!({}))
            .ok()
            .and_then(|(v, _)| v["devices"].as_array().map(|a| a.iter().filter_map(|d| Some((d["device"].as_str()?.to_string(), d["kind"].as_str().unwrap_or("").to_string()))).collect()))
            .unwrap_or_default()
    }

    /// Models for the font of new symbols on sheet `page`: the up to twelve nearest circuit sheets that already existed before
    /// the proposal (not the sheet itself). Several, so that a single odd sheet does not set the tone:
    /// per text kind the most frequent style over all applies. Empty: the project has none.
    fn style_model(&mut self, page: i64) -> Vec<i64> {
        let before: Option<Vec<i64>> = self.doc.proposal.current.as_ref().map(|p| p.tx.base_pages().collect());
        let Some(s) = self.doc.session.as_mut() else { return Vec::new() };
        let mut nums: Vec<i64> = s.page_list().iter().map(|p| p.0).filter(|n| *n != page && before.as_ref().is_none_or(|b| b.contains(n))).collect();
        nums.sort_by_key(|n| ((*n - page).abs(), *n > page));
        nums.into_iter().take(60).filter(|n| s.ensure_loaded(*n).is_ok() && s.model(*n).is_some_and(|m| !m.terminal_rows().is_empty())).take(12).collect()
    }

    /// `list_typicals`: what there is (own, delivered, field devices).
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

    /// `build_typicals`: see module header.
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
        // resolve everything before anything is drawn
        let list = all_in(&company_typicals_dir());
        let kinds = self.field_devices_kinds(si);
        let devices: Vec<String> = kinds.iter().map(|(n, _)| n.clone()).collect();
        let pairs: Vec<(&str, &str)> = kinds.iter().map(|(n, k)| (n.as_str(), k.as_str())).collect();
        // a field device by name, else by the role the word means ("Stellventil" → the valve of the library)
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
            // chosen by role: say which device it became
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
        // new sheet (form like the sheet of the task)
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
            let on_sheet = rails_of(&*s.model(page).ok_or("Blatt nicht gefunden")?);
            let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
            let f = doc.header().frame;
            // start right of what exists in the drawing frame (form and rails do not count)
            let rails: Vec<f64> = on_sheet.iter().map(|r| r.y).collect();
            let used = doc
                .objects
                .iter()
                .filter(|o| !o.is_locked())
                .filter_map(|o| o.bbox())
                .filter(|b| b[0] >= f[0] - 1.0 && b[2] <= f[0] + f[2] + 1.0 && b[1] >= f[1] - 1.0 && b[3] <= f[1] + f[3] + 1.0)
                // horizontal rails over the full width do not count as occupied
                .filter(|b| !((b[3] - b[1]).abs() < 0.5 && rails.iter().any(|y| (y - b[1]).abs() < 0.5)))
                .map(|b| b[2])
                .fold(f64::MIN, f64::max);
            let start = if used > f64::MIN { used + 40.0 } else { f[0] + 60.0 };
            // packages hang on the rails: not left of their start (existing ones or those the first package creates)
            let rail_x0 = on_sheet.iter().map(|r| r.x0).fold(f64::MAX, f64::min);
            let rail_x0 = if rail_x0 < f64::MAX { rail_x0 } else { kxsdk::wiring::kits::rail_geometry(s, page).0 };
            let start = start.max(rail_x0 + 20.0);
            // path 0 is the margin (references of the rails): devices only from the first numbered path, otherwise they get
            // no tag by path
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
                        // onto the terminal line of the sheet layout (low in the sheet, field devices below): the tool knows it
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
        // font like in the project: new symbols bring the font of the library (often larger and in another typeface
        // than the sheets of the project). So the new things get the style of the nearest existing circuit sheet at once.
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
