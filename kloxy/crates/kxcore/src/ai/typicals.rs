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
//! - An item may name an article of the catalogue (found with `search_article_master`), a signal and a variant. Before
//!   anything is drawn the candidate is checked against what the request names explicitly (`binding`); afterwards the
//!   function (label) goes into the description of its device and the article into its type.
//! - Every item of the list is tracked in the task ([`kxagents::requests`]) by a key from the request: the same list again
//!   draws only what is not placed yet, and a replay draws nothing. An item is drawn as a whole under the rules: if a part
//!   fails, the whole item is taken back and the others stay.

use super::binding;
use crate::workspace::Workspace;
use kxagents::fit::{Requirement, Variant};
use kxagents::requests::{self, ItemState};
use kxcatalog::Product;
use kxmodel::op::{Act, Change};
use kxsdk::api::wiring::group::{kit_width, FEEDER_LEFT, FEEDER_WIDTH};
use kxsdk::api::wiring::kits::{rails_of, KITS};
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
    /// Paket unter den Schienen (Name aus `kxsdk::api::wiring::kits::KITS`)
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

/// Input of `drop_requests`.
#[derive(Deserialize, schemars::JsonSchema)]
pub(crate) struct DropRequests {
    /// Schlüssel der Teile (aus dem Ergebnis von build_typicals); leer = alle offenen
    #[serde(default)]
    pub keys: Vec<String>,
    /// true nimmt das Streichen zurück
    #[serde(default)]
    pub restore: bool,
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
        #[serde(default)]
        key: String,
        #[serde(default)]
        article: String,
        #[serde(default)]
        signal: String,
        #[serde(default)]
        variant: Option<Variant>,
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
    /// eigener Schlüssel des Teils, wenn gleiche Teile sonst nicht zu unterscheiden sind; ohne Angabe aus Typical, Zweck und Reihenfolge
    key: Option<String>,
    /// 'id' eines Artikels aus search_article_master, der gesetzt werden soll; er muss freigegeben sein und belegen, was verlangt ist
    article: Option<String>,
    /// verlangtes Signal, wenn es nicht schon im Namen steht
    signal: Option<kxmodel::Signal>,
    /// verlangt stetig (modulating) oder Auf/Zu (on_off)
    variant: Option<Variant>,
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
    offered(&CompanyTypicals(dir))
}

struct CompanyTypicals<'a>(&'a Path);

impl kxcatalog::repository::TypicalRepository for CompanyTypicals<'_> {
    type Typical = Typical;

    fn typicals(&self) -> Vec<Typical> {
        company(self.0)
    }
}

fn offered(source: &dyn kxcatalog::repository::TypicalRepository<Typical = Typical>) -> Vec<Typical> {
    let mut v = source.typicals();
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

/// Field device for a request: exact, else the longest name contained in it or containing it (`Fühler PT1000` takes
/// `Fühler PT100` before `Fühler`), else the one with the most words in common.
pub fn best_device<'a>(devices: &'a [String], want: &str) -> Option<&'a String> {
    let w = norm(want);
    let contained = || devices.iter().filter(|d| norm(d).contains(&w) || w.contains(&norm(d))).max_by_key(|d| norm(d).chars().count());
    if let Some(d) = devices.iter().find(|d| norm(d) == w).or_else(contained) {
        return Some(d);
    }
    let words: Vec<&str> = w.split(' ').filter(|x| x.chars().count() >= 3).collect();
    devices.iter().map(|d| (words.iter().filter(|x| norm(d).contains(**x)).count(), d)).filter(|(n, _)| *n > 0).max_by_key(|(n, _)| *n).map(|(_, d)| d)
}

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
        let before: Option<Vec<i64>> = self.doc.proposal.current.as_ref().map(|p| p.base_pages());
        let mut nums: Vec<i64> = self.doc.page_nums().into_iter().filter(|n| *n != page && before.as_ref().is_none_or(|b| b.contains(n))).collect();
        nums.sort_by_key(|n| ((*n - page).abs(), *n > page));
        nums.into_iter().take(60).filter(|n| self.doc.have_page(*n) && self.doc.model(*n).is_some_and(|m| !m.terminal_rows().is_empty())).take(12).collect()
    }

    /// `list_typicals`: what there is (own, delivered, field devices).
    pub(crate) fn ai_list_typicals(&mut self, si: usize) -> Result<(Value, String), String> {
        let list = all_in(&company_typicals_dir());
        let devices: Vec<_> = self.field_device_names(si).into_iter().filter(|n| self.declared(si, n, true)).collect();
        let v: Vec<Value> = list.iter().filter(|t| self.declared(si, &t.name, true)).map(|t| json!({ "name": t.name, "description": t.beschreibung, "alias": t.alias })).collect();
        let n = v.len() + devices.len();
        Ok((
            json!({ "typicals": v, "field_devices": devices, "note": "Jedes Feldgerät ist auch ein Typical (Feldabgang: Klemmen, Kabel, Gerät). build_typicals setzt eine ganze Liste in einem Aufruf." }),
            format!("Typicals gelesen ({n})"),
        ))
    }

    /// `build_typicals`: see module header.
    pub(crate) fn ai_build_typicals(&mut self, si: usize, a: BuildTypicals) -> Result<(Value, String), String> {
        let items: Vec<Asked> = a.items.iter().map(Asked::of).collect::<Result<Vec<_>, _>>()?.into_iter().filter(|it| !it.what.is_empty()).collect();
        if items.is_empty() || items.len() > 16 {
            return Err("1 bis 16 Typicals angeben.".into());
        }
        let keys = requests::keys(&items.iter().map(|it| (it.what.as_str(), it.label.as_str(), it.key.as_str())).collect::<Vec<_>>())?;
        let cat = items.iter().any(|it| !it.article.is_empty()).then(|| kxcatalog::store::company(&crate::base::settings::catalog_dir()));
        // resolve everything before anything is drawn
        let list = all_in(&company_typicals_dir());
        let kinds = self.field_devices_kinds(si);
        let devices: Vec<String> = kinds.iter().map(|(n, _)| n.clone()).collect();
        let pairs: Vec<(&str, &str)> = kinds.iter().map(|(n, k)| (n.as_str(), k.as_str())).collect();
        // a field device by name, else by the role the word means ("Stellventil" → the valve of the library)
        let device = |want: &str| best_device(&devices, want).cloned().or_else(|| kxsdk::api::wiring::feeder::by_role(&pairs, want).map(str::to_string));
        let mut plan: Vec<Item> = Vec::new();
        let mut unknown = Vec::new();
        for (asked, key) in items.iter().zip(keys) {
            let (want, label) = (&asked.what, &asked.label);
            let article = match (&cat, asked.article.as_str()) {
                (Some(cat), a) if !a.is_empty() => Some(binding::article(cat, a)?),
                _ => None,
            };
            let typical = find(&list, want);
            let mut steps: Option<Vec<Step>> = match typical {
                Some(t) => t
                    .teile
                    .iter()
                    .map(|p| if !p.paket.trim().is_empty() { KITS.iter().position(|k| k.name.eq_ignore_ascii_case(p.paket.trim())).map(Step::Kit) } else { device(&p.feldgeraet).map(Step::Feeder) })
                    .collect(),
                None => device(want).map(|d| vec![Step::Feeder(d)]),
            };
            let canonical = match (typical, steps.as_deref()) {
                (Some(t), _) => &t.name,
                (None, Some([Step::Feeder(d)])) => d,
                _ => want,
            };
            if !self.declared(si, canonical, true) {
                return Err(format!("Typical '{canonical}' ist für diesen Auftrag nicht freigegeben."));
            }
            // chosen by role: say which device it became
            let chosen = match steps.as_deref() {
                Some([Step::Feeder(d)]) if find(&list, want).is_none() && !d.eq_ignore_ascii_case(want) => format!(" → {d}"),
                _ => String::new(),
            };
            // an article with a symbol of the library is drawn with that symbol
            let drawn_as = article.as_ref().and_then(|p| p.connection.as_ref()).map(|c| c.symbol.trim()).filter(|s| kinds.iter().any(|(n, _)| n == s));
            if let (Some(sym), Some(Step::Feeder(d))) = (drawn_as, steps.as_mut().and_then(|s| s.iter_mut().rev().find(|x| matches!(x, Step::Feeder(_))))) {
                *d = sym.to_string();
            }
            match steps {
                Some(steps) => {
                    // the device that carries what the request names: the last field device of the item
                    let device = steps.iter().rev().find_map(|s| if let Step::Feeder(d) = s { Some(d.as_str()) } else { None });
                    let req = Requirement::of(want, asked.signal, asked.variant);
                    // a named typical stands for a group: of its words only the technical ones bind its field device
                    let req = if typical.is_some() && article.is_none() { Requirement { role: None, ..req } } else { req };
                    let (unmet, evidence) = match device {
                        Some(d) if req.is_technical() || req.role.is_some() || article.is_some() => {
                            let kind = kinds.iter().find(|(n, _)| n == d).map(|(_, k)| k.as_str()).unwrap_or("");
                            let c = match (&article, &cat) {
                                (Some(p), Some(cat)) => binding::article_candidate(cat, p, d, kind),
                                _ => binding::symbol_candidate(d, kind),
                            };
                            (binding::shortfall(&req, &c), kxagents::fit::evidence(&req, &c))
                        }
                        None if req.is_technical() || article.is_some() => (Some(format!("{want} hat kein Feldgerät, das belegt, was verlangt ist")), Vec::new()),
                        _ => (None, Vec::new()),
                    };
                    let chosen = match (&article, drawn_as) {
                        (Some(p), _) => format!(" → Artikel {}", p.typ),
                        _ => chosen,
                    };
                    plan.push(Item {
                        key,
                        what: want.clone(),
                        label: label.clone(),
                        name: if label.is_empty() { format!("{want}{chosen}") } else { format!("{want} ({label}){chosen}") },
                        steps,
                        article,
                        unmet,
                        evidence,
                    })
                }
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
        // the items in the task that owns the proposal: what is placed already is not drawn again
        let owner = self.session_index(self.owner_of(si)).ok_or("Sitzung gibt es nicht.")?;
        self.refresh_requests(owner);
        let asked = &mut self.ai.sessions[owner].requests;
        for it in &plan {
            asked.ask(&it.key, &it.what, &it.label);
        }
        // what is placed is not drawn again, what the user dropped not at all
        let (todo, done): (Vec<Item>, Vec<Item>) = plan.into_iter().partition(|it| asked.get(&it.key).is_none_or(|r| r.is_open()));
        let (dropped, already): (Vec<Item>, Vec<Item>) = done.into_iter().partition(|it| asked.get(&it.key).is_some_and(|r| r.is_dropped()));
        let already: Vec<String> = already.into_iter().map(|it| it.name).collect();
        let dropped: Vec<String> = dropped.into_iter().map(|it| it.name).collect();
        if todo.is_empty() {
            let line = match dropped.len() {
                0 => format!("Alle {} Typicals stehen schon, nichts gesetzt", already.len()),
                n => format!("Nichts gesetzt: {} stehen schon, {n} gestrichen", already.len()),
            };
            return Ok((
                json!({ "ok": true, "placed": [], "already": already, "dropped": dropped, "errors": [], "no_room": [], "next": "Nichts mehr zu setzen. Prüfe mit check_consistency und berichte kurz." }),
                line,
            ));
        }
        // new sheet (form like the sheet of the task)
        let mut lines: Vec<String> = Vec::new();
        if let Some(title) = a.new_page.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            let (_, l) = self.run_tool(si, "add_page", &json!({ "title": title }))?;
            lines.push(l);
        } else if let Some(p) = a.page {
            if !self.doc.have_page(p) {
                return Err(format!("Blatt {p} gibt es nicht."));
            }
            self.ai.sessions[si].ctx_page = p;
        }
        let page = self.ai.sessions[si].ctx_page;
        let (frame, mut x) = {
            if !self.doc.have_page(page) {
                return Err("Blatt nicht gefunden".into());
            }
            let m = self.doc.model(page).ok_or("Blatt nicht gefunden")?;
            let looks = self.doc.appearances(page);
            let on_sheet = rails_of(&m);
            let h = m.header.clone();
            let f = h.frame;
            // start right of what exists in the drawing frame (form and rails do not count)
            let rails: Vec<f64> = on_sheet.iter().map(|r| r.y).collect();
            let used = m
                .order
                .iter()
                .filter(|id| !m.is_form(**id))
                .filter_map(|id| looks.get(id).and_then(|a| a.outline).or_else(|| m.extent(*id)))
                .filter(|b| b[0] >= f[0] - 1.0 && b[2] <= f[0] + f[2] + 1.0 && b[1] >= f[1] - 1.0 && b[3] <= f[1] + f[3] + 1.0)
                // horizontal rails over the full width do not count as occupied
                .filter(|b| !((b[3] - b[1]).abs() < 0.5 && rails.iter().any(|y| (y - b[1]).abs() < 0.5)))
                .map(|b| b[2])
                .fold(f64::MIN, f64::max);
            let start = if used > f64::MIN { used + 40.0 } else { f[0] + 60.0 };
            // packages hang on the rails: not left of their start (existing ones or those the first package creates)
            let rail_x0 = on_sheet.iter().map(|r| r.x0).fold(f64::MAX, f64::min);
            let rail_x0 = if rail_x0 < f64::MAX { rail_x0 } else { self.doc.with_schematic(|s| kxsdk::api::wiring::kits::rail_geometry(s, page).0).ok_or("Kein Schema geöffnet.")? };
            let start = start.max(rail_x0 + 20.0);
            // path 0 is the margin (references of the rails): devices only from the first numbered path, otherwise they get
            // no tag by path
            let start = if h.path_at(start) <= 0 { start.max(h.zero[0] + h.path_width() * (1 - h.first_path()) as f64 + 20.0) } else { start };
            (f, (start / 10.0).ceil() * 10.0)
        };
        let right = frame[0] + frame[2] - 20.0;
        let mut placed: Vec<Value> = Vec::new();
        let mut errors: Vec<String> = Vec::new();
        let mut left_over: Vec<String> = Vec::new();
        for it in todo {
            // a candidate that does not satisfy the request is not drawn
            if let Some(u) = &it.unmet {
                self.ai.sessions[owner].requests.set(&it.key, ItemState::Failed { reason: u.clone() });
                errors.push(format!("{}: {u}", it.name));
                continue;
            }
            let need: f64 = it
                .steps
                .iter()
                .map(|s| match s {
                    Step::Kit(k) => kit_width(*k),
                    Step::Feeder(_) => FEEDER_WIDTH,
                })
                .sum();
            if x + need > right {
                self.ai.sessions[owner].requests.set(&it.key, ItemState::Pending { reason: format!("kein Platz mehr auf Blatt {page}") });
                left_over.push(it.name);
                continue;
            }
            match self.build_item(si, page, x, &it) {
                Ok((done, ids)) => {
                    self.ai.sessions[owner].requests.set(&it.key, ItemState::Placed { page, ids });
                    self.ai.sessions[owner].requests.cite(&it.key, it.evidence.clone());
                    placed.push(json!({ "key": it.key, "typical": it.name, "done": done }));
                    x += need;
                }
                Err(e) => {
                    self.ai.sessions[owner].requests.set(&it.key, ItemState::Failed { reason: e.clone() });
                    errors.push(format!("{}: {e}", it.name));
                }
            }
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
        let mut line = format!("{} Typicals gesetzt auf Blatt {page}{styled}", placed.len());
        for (n, what) in [(already.len(), "standen schon"), (dropped.len(), "gestrichen"), (left_over.len(), "passen nicht mehr"), (errors.len(), "fehlgeschlagen")] {
            if n > 0 {
                line.push_str(&format!(", {n} {what}"));
            }
        }
        lines.push(line);
        let next = match (left_over.is_empty(), errors.is_empty()) {
            (true, true) => "Prüfe mit check_consistency und berichte kurz.",
            (false, true) => "Was nicht passt: build_typicals noch einmal mit derselben Liste und new_page; was schon steht, wird übersprungen.",
            _ => "Fehlgeschlagenes ist ganz zurückgenommen. Ursache beheben und build_typicals mit derselben Liste noch einmal; was schon steht, wird übersprungen.",
        };
        Ok((json!({ "ok": errors.is_empty(), "page": page, "placed": placed, "already": already, "dropped": dropped, "errors": errors, "no_room": left_over, "next": next }), lines.join("; ")))
    }

    /// Drops open requested items of task `id` (all open ones without keys) or, with `restore`, takes dropping back: for
    /// the user. A dropped item is not drawn and does not block accepting; the task notes what was dropped.
    pub fn ai_task_drop_items(&mut self, id: u64, keys: &[String], restore: bool) -> Result<String, String> {
        self.ai_open_task(id)?;
        let i = self.session_index(id).ok_or("Den Auftrag gibt es nicht mehr.")?;
        self.drop_items(i, keys, restore, "Nutzer")
    }

    /// `drop_requests`: the same for the agent, on the items of the task that owns its proposal.
    pub(crate) fn ai_drop_requests(&mut self, si: usize, a: DropRequests) -> Result<(Value, String), String> {
        let owner = self.session_index(self.owner_of(si)).ok_or("Sitzung gibt es nicht.")?;
        let by = self.ai.agents.get(self.ai.sessions[si].agent).map(|a| a.name.clone()).unwrap_or_else(|| "KI".into());
        let line = self.drop_items(owner, &a.keys, a.restore, &by)?;
        let r = &self.ai.sessions[owner].requests;
        let open: Vec<String> = r.open().map(|i| i.key.clone()).collect();
        Ok((json!({ "ok": true, "message": line, "open": open, "next": "Sag dem Nutzer kurz, was gestrichen ist." }), line))
    }

    fn drop_items(&mut self, i: usize, keys: &[String], restore: bool, by: &str) -> Result<String, String> {
        self.refresh_requests(i);
        let s = &mut self.ai.sessions[i];
        let names = if restore { s.requests.restore(keys)? } else { s.requests.drop_open(keys, by)? };
        if names.is_empty() {
            return Err(if restore { "Nichts ist gestrichen." } else { "Nichts ist offen." }.into());
        }
        let line = format!("{} ({by}): {}", if restore { "Wieder angefragt" } else { "Gestrichen" }, names.join(", "));
        s.push(kxagents::agents::Who::System, line.clone(), vec![]);
        self.ai.bump();
        Ok(line)
    }

    /// Draws the parts of one item from `x` as a whole under the rules: the lines of what each part did and the handles of
    /// what is new on `page`. If a part fails or the item breaks a rule, everything of the item is taken back.
    fn build_item(&mut self, si: usize, page: i64, mut x: f64, it: &Item) -> Result<(Vec<String>, Vec<u64>), String> {
        let mark = self.doc.tool_mark().ok_or("Kein Schema geöffnet.")?;
        let mut done = Vec::new();
        let mut drawn: Result<(), String> = Ok(());
        for st in &it.steps {
            let r = match st {
                Step::Kit(k) => {
                    let r = self.ai_run_command(si, super::commands::RunCommand { id: "insert.kit".into(), target: Some(KITS[*k].name.to_string()), x: Some(x), ..Default::default() });
                    x += kit_width(*k);
                    r.map(|(_, l)| vec![l])
                }
                Step::Feeder(dev) => {
                    // onto the terminal line of the sheet layout (low in the sheet, field devices below): the tool knows it
                    let r = self.run_tool(si, "place_field_feeder", &json!({ "device": dev, "x": x + FEEDER_LEFT, "stub": false }));
                    x += FEEDER_WIDTH;
                    r.map(|(v, l)| std::iter::once(l).chain(v["device_tag"].as_str().map(|t| format!("Gerät {t}"))).collect())
                }
            };
            match r {
                Ok(lines) => done.extend(lines),
                Err(e) => {
                    drawn = Err(e);
                    break;
                }
            }
        }
        let drawn = drawn.and_then(|()| self.bind_item(page, &mark, it));
        let checked = drawn.and_then(|()| self.doc.tool_rules(&mark).map_err(|r| r.text));
        if let Err(e) = checked {
            self.doc.tool_rollback(mark);
            return Err(e);
        }
        let ids = self.added_since(&mark, page).into_iter().map(kxmodel::handle).collect();
        Ok((done, ids))
    }

    /// What is new on `page` since `mark`.
    fn added_since(&self, mark: &super::toolmark::ToolMark, page: i64) -> Vec<kxmodel::ElementId> {
        self.doc
            .tool_changes(mark)
            .into_iter()
            .filter_map(|c| if let Change::Page { page: p, ops } = c { (p == page).then_some(ops) } else { None })
            .flatten()
            .filter(|o| o.act == Act::Add)
            .map(|o| o.id)
            .collect()
    }

    /// Binds what the item was asked for to its device: the last new field device of the item gets the function and the
    /// article. An item without a field device keeps its function in the result only.
    fn bind_item(&mut self, page: i64, mark: &super::toolmark::ToolMark, it: &Item) -> Result<(), String> {
        if it.label.is_empty() && it.article.is_none() {
            return Ok(());
        }
        let new = self.added_since(mark, page);
        let m = self.doc.model(page).ok_or("Blatt nicht gefunden")?;
        let device = m.devices.iter().filter(|d| d.class.is_field() && new.contains(&d.id)).max_by_key(|d| m.pos_of(d.id)).map(|d| d.id);
        match device {
            Some(id) => self.bind_device(page, id, &it.label, it.article.as_ref()),
            None if it.article.is_some() => Err("Das gesetzte Typical hat kein Feldgerät für den Artikel.".into()),
            None => Ok(()),
        }
    }
}

/// One item of a `build_typicals` list, resolved.
struct Item {
    key: String,
    what: String,
    label: String,
    /// as the result names it
    name: String,
    steps: Vec<Step>,
    /// the article its field device is
    article: Option<Product>,
    /// what the candidate does not satisfy of the request; such an item is not drawn
    unmet: Option<String>,
    /// what proves the candidate satisfies what the request names
    evidence: Vec<String>,
}

/// One item as the request writes it.
struct Asked {
    what: String,
    label: String,
    key: String,
    article: String,
    signal: Option<kxmodel::Signal>,
    variant: Option<Variant>,
}

impl Asked {
    fn of(it: &ItemIn) -> Result<Asked, String> {
        Ok(match it {
            ItemIn::Name(s) => Asked { what: s.trim().into(), label: String::new(), key: String::new(), article: String::new(), signal: None, variant: None },
            ItemIn::Full { typical, label, key, article, signal, variant } => Asked {
                what: typical.trim().into(),
                label: label.trim().into(),
                key: key.trim().into(),
                article: article.trim().into(),
                signal: match signal.trim() {
                    "" => None,
                    s => Some(kxmodel::Signal::parse_loose(s).ok_or_else(|| format!("Signal „{s}“ kenne ich nicht, z. B. 'Pt1000', '0-10V', '4-20mA'."))?),
                },
                variant: *variant,
            },
        })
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
        let sensors = vec!["Fühler".to_string(), "Fühler PT100".to_string()];
        assert_eq!(best_device(&sensors, "Fühler PT1000").unwrap(), "Fühler PT100", "the most specific name");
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
