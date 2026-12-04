//! Agents (templates) and chat sessions (one task in one project).
//!
//! Agents are stored in the app data folder, never inside a `.ewf` project, so EWF never finds foreign files.
//! Sessions are the user's tasks („Aufträge“, K1 in docs/ki-agenten-konzept.md): they stay until the user deletes them
//! and are stored in the app data folder too (`tasks.rs`).

use crate::workspace::Workspace;
use msai::Tier;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Scope {
    /// available in every project
    Global,
    /// only in the project with this path
    Project(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Memory {
    /// früher: Sitzung nach der Aufgabe automatisch leeren. Seit K1 bleiben Aufträge immer; der Wert wird nur noch gelesen.
    Reset,
    /// session stays until the user resets it
    Manual,
    /// keeps notes per project (reserved, behaves like Manual for now)
    Project,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Perms {
    pub read: bool,
    pub draw: bool,
    pub tag: bool,
    pub save: bool,
    /// Internet: im Web suchen und Seiten/Datenblätter lesen (wenn in den Einstellungen eingeschaltet)
    pub web: bool,
    /// Unteraufträge an andere Agenten vergeben (`run_agents`, K3)
    pub delegate: bool,
    /// Zentrale: Gesprächspartner, der Aufträge an die anderen Agenten verteilt (`dispatch.rs`); zeichnet nie selbst
    pub dispatch: bool,
}

impl Default for Perms {
    fn default() -> Self {
        Perms { read: true, draw: false, tag: false, save: false, web: true, delegate: false, dispatch: false }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Agent {
    pub id: u64,
    pub name: String,
    pub desc: String,
    /// „Wann einsetzen“: ein Satz für den Leiter, wofür er diesen Agenten nimmt (K3)
    pub when: String,
    pub prompt: String,
    pub scope: Scope,
    pub memory: Memory,
    /// früher: Minuten bis zum automatischen Leeren (seit K1 ohne Wirkung, bleibt für alte Speicherstände)
    pub reset_min: u32,
    pub perms: Perms,
    pub max_sessions: u32,
    /// built-in function that works without an AI backend ("check")
    pub builtin: Option<String>,
    /// Modellklasse (schnell/ausgewogen/stark); None = stark. Der Anbieter
    /// ordnet jeder Klasse ein Modell zu (Einstellungen › KI).
    pub tier: Option<Tier>,
    /// fester Anbieter (id aus `AiConfig`); leer = Standard-Anbieter
    pub provider: String,
    /// festes Modell; leer = Modell der Klasse
    pub model: String,
    /// effort (low/medium/high/xhigh/max); empty = model default
    pub effort: String,
}

impl Default for Agent {
    fn default() -> Self {
        Agent {
            id: 0,
            name: "Neuer Agent".into(),
            desc: String::new(),
            when: String::new(),
            prompt: String::new(),
            scope: Scope::Global,
            memory: Memory::Reset,
            reset_min: 5,
            perms: Perms::default(),
            max_sessions: 3,
            builtin: None,
            tier: None,
            provider: String::new(),
            model: String::new(),
            effort: String::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Store {
    pub agents: Vec<Agent>,
    pub next_id: u64,
    /// settings version; 2 = per-agent model/effort defaults, 3 = model classes and providers
    pub version: u32,
}

/// Cost-saving defaults for the built-in agents (simple tool work runs on
/// the fast class; the strong class only when chosen explicitly).
pub fn default_tier_for(id: u64) -> (Option<Tier>, &'static str) {
    match id {
        1 => (Some(Tier::Fast), "medium"),
        3 | 4 => (Some(Tier::Fast), "low"),
        5 => (Some(Tier::Balanced), "medium"),
        6 => (Some(Tier::Fast), "medium"),
        // der Hauptagent denkt für alle: starke Klasse, hohe Denkstufe
        7 => (Some(Tier::Strong), "high"),
        _ => (None, ""),
    }
}

/// Modellklasse zu einem früher fest eingetragenen Claude-Modell.
fn tier_of_legacy_model(m: &str) -> Option<Tier> {
    if m.contains("haiku") {
        Some(Tier::Fast)
    } else if m.contains("sonnet") {
        Some(Tier::Balanced)
    } else if m.contains("opus") {
        Some(Tier::Strong)
    } else {
        None
    }
}

impl Store {
    /// Applies new defaults to stored settings from older versions.
    pub fn migrate(&mut self) {
        if self.version < 2 {
            for a in self.agents.iter_mut() {
                if a.model.is_empty() {
                    let (t, e) = default_tier_for(a.id);
                    a.tier = t;
                    a.effort = e.into();
                }
            }
            self.version = 2;
        }
        if self.version < 3 {
            // feste Claude-Modelle werden zu Klassen, damit Agenten jedem Anbieter folgen
            for a in self.agents.iter_mut() {
                if a.provider.is_empty() && !a.model.is_empty() {
                    match tier_of_legacy_model(&a.model) {
                        Some(t) => {
                            a.tier = Some(t);
                            a.model.clear();
                        }
                        None => a.provider = "anthropic".into(),
                    }
                }
            }
            self.version = 3;
        }
        if self.version < 4 {
            // Plan A1/A2: Feldabgänge und Firmenstandard. Der Zeichner bekommt die neue Anweisung nur, wenn
            // er noch die alte Standardanweisung hat (Änderungen des Nutzers bleiben), der Standard-Agent kommt dazu.
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == 1) {
                if a.prompt == ZEICHNER_V3 {
                    a.prompt = ZEICHNER_PROMPT.into();
                }
            }
            if !self.agents.iter().any(|a| a.id == 6) {
                self.agents.push(standard_agent());
            }
            self.next_id = self.next_id.max(7);
            self.version = 4;
        }
        if self.version < 5 {
            // Plan A3: der Leiter plant, fragt nach, verteilt und berichtet
            if !self.agents.iter().any(|a| a.id == 7) {
                self.agents.push(lead_agent());
            }
            self.next_id = self.next_id.max(8);
            self.version = 5;
        }
        if self.version < 6 {
            // Z0: der Leiter liest Blätter sparsam und verteilt nicht an Helfer, bis der Kern `delegate` anbietet (K3).
            // Nur eine unveränderte Standardanweisung wird ersetzt; Änderungen des Nutzers bleiben.
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == 7) {
                if a.prompt == LEAD_V5 {
                    a.prompt = LEAD_PROMPT.into();
                }
            }
            self.version = 6;
        }
        if self.version < 7 {
            // Z1: der Kennzeichner nummeriert mit den Befehlen des Programms statt Gerät für Gerät (nur unveränderte Anweisung)
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == 3) {
                if a.prompt == KENNZEICHNER_V6 {
                    a.prompt = KENNZEICHNER_PROMPT.into();
                }
            }
            self.version = 7;
        }
        if self.version < 8 {
            // K3: der Leiter vergibt Unteraufträge; die mitgelieferten Agenten bekommen „Wann einsetzen“ (leere Felder nur)
            for a in self.agents.iter_mut() {
                if a.when.trim().is_empty() {
                    a.when = default_when(a.id).into();
                }
                if a.id == 7 {
                    a.perms.delegate = true;
                    if a.prompt == LEAD_V7 {
                        a.prompt = LEAD_PROMPT.into();
                    }
                }
            }
            self.version = 8;
        }
        if self.version < 9 {
            // Zentrale „kloxy“: der Gesprächspartner, der Aufträge verteilt, steht zuoberst (id frei wählen: der Nutzer kann
            // schon eigene Agenten mit 8 haben)
            if !self.agents.iter().any(|a| a.perms.dispatch) {
                let id = self.next_id.max(8);
                self.agents.insert(0, dispatch_agent(id));
                self.next_id = id + 1;
            }
            self.version = 9;
        }
        if self.version < 10 {
            // die Zentrale denkt mit der ausgewogenen Klasse (die schnelle riet zu oft); nur unveränderte Einstellung
            for a in self.agents.iter_mut().filter(|a| a.perms.dispatch) {
                if a.tier == Some(Tier::Fast) && a.model.is_empty() {
                    a.tier = Some(Tier::Balanced);
                }
            }
            self.version = 10;
        }
        if self.version < 11 {
            // Auftragsmappe: Zeichner und Leiter kennen Blattaufbau und Stand des Blatts schon und lesen nicht mehr zuerst
            // das ganze Blatt (nur unveränderte Anweisungen; Änderungen des Nutzers bleiben)
            for a in self.agents.iter_mut() {
                if a.id == 1 && a.prompt == ZEICHNER_V10 {
                    a.prompt = ZEICHNER_PROMPT.into();
                }
                if a.id == 7 && a.prompt == LEAD_V10 {
                    a.prompt = LEAD_PROMPT.into();
                }
            }
            self.version = 11;
        }
        if self.version < 12 {
            // ein Kopf statt Verteilen: der Leiter wird der Hauptagent, an den die Zentrale alles weitergibt. Er denkt mit
            // der starken Klasse und darf auch nummerieren (nur unveränderte Einstellungen; Änderungen des Nutzers bleiben)
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == 7) {
                if a.prompt == LEAD_V10 || a.prompt == LEAD_V11 {
                    a.prompt = LEAD_PROMPT.into();
                }
                if a.tier == Some(Tier::Balanced) && a.effort == "medium" && a.model.is_empty() {
                    a.tier = Some(Tier::Strong);
                    a.effort = "high".into();
                }
                a.perms.tag = true;
                if a.when == "Grössere Aufträge planen und an andere Agenten verteilen." {
                    a.when = default_when(7).into();
                }
            }
            self.version = 12;
        }
    }
}

/// Anweisung der Zentrale (der Rahmen steht in `dispatch::system_prompt`).
pub(crate) const DISPATCH_PROMPT: &str = "Du bist kloxy, die Assistentin in kloxy.ai. Der Nutzer redet mit dir wie mit einer Kollegin. Arbeit am Schema gibst du an die passenden Agenten weiter und behältst den Überblick.";

/// Die Zentrale „kloxy“: nimmt Aufträge im Gespräch an und verteilt sie (schnelle Modellklasse, kurze Antworten).
pub fn dispatch_agent(id: u64) -> Agent {
    Agent {
        id,
        name: "kloxy".into(),
        desc: "Gespräch: nimmt Aufträge an und verteilt sie".into(),
        when: String::new(),
        prompt: DISPATCH_PROMPT.into(),
        perms: Perms { read: true, draw: false, tag: false, save: false, web: false, delegate: false, dispatch: true },
        builtin: None,
        tier: Some(Tier::Balanced),
        effort: "low".into(),
        ..Agent::default()
    }
}

/// Anweisung des Leiters bis Version 5 (verlangte `delegate`, das der Tauri-Kern noch nicht anbietet).
const LEAD_V5: &str = "Du leitest Aufträge, die mehrere Abgänge oder Teile umfassen. Vorgehen: 1. Lies get_page und list_field_devices. 2. Fehlt eine Angabe, die sich weder aus dem Blatt noch aus dem Firmenstandard ergibt (1~ oder 3~, Anzahl, Blatt, Anlage), frage einmal gezielt nach und zeichne nichts, bis die Antwort da ist. 3. Schreibe mit make_plan einen kurzen Plan (3 bis 8 Schritte, jeder mit Ergebnis). 4. Setze Abgänge mit place_field_feeder. Hat der Auftrag mehrere voneinander getrennte Teile, verteile sie mit delegate an Helfer, jeder mit eigenem Bereich. 5. Schliesse die Leitungsenden an und hake erledigte Schritte mit plan_step ab. 6. Prüfe mit check_consistency und check_standard, behebe neue Befunde (fix_standard) und nenne, was offen bleibt. 7. Schliesse mit einem Bericht: Gezeichnet (mit Kennzeichen), Geprüft, Offen. Erfinde keine Typen, Zahlen oder Anschlüsse: nimm sie aus Blatt, Bibliothek oder Datenblatt.";

/// Anweisung des Kennzeichners bis Version 6 (vor den Befehlen als Werkzeug, Z1).
const KENNZEICHNER_V6: &str = "Nummeriere Kennzeichen, Klemmen und Kabel nach der Projektregel (Blatt, Pfad, oben/unten). Berechne bestehende Nummern nie neu, ausser ich verlange es.";

const KENNZEICHNER_PROMPT: &str = "Nummeriere Kennzeichen, Klemmen und Kabel nach der Projektregel (Blatt, Pfad, oben/unten). Berechne bestehende Nummern nie neu, ausser ich verlange es. Nimm dafür die Befehle des Programms (run_command): term.number für Klemmenleisten, cable.number für Kabeladern, sheet.refresh für Querverweise; proj.number (alle Geräte neu) nur, wenn ich es ausdrücklich verlange. Einzelne Geräte setzt du mit set_device_tag. Melde am Schluss, was sich geändert hat.";

/// Anweisung des Leiters bis Version 7 (vor den Unteraufträgen).
const LEAD_V7: &str = "Du leitest Aufträge, die mehrere Abgänge oder Teile umfassen. Vorgehen: 1. Lies get_page (bei vollen Blättern zuerst mit overview, dann mit area) und list_field_devices. 2. Fehlt eine Angabe, die sich weder aus dem Blatt noch aus dem Firmenstandard ergibt (1~ oder 3~, Anzahl, Blatt, Anlage), frage einmal gezielt nach und zeichne nichts, bis die Antwort da ist. 3. Schreibe mit make_plan einen kurzen Plan (3 bis 8 Schritte, jeder mit Ergebnis). 4. Setze Abgänge mit place_field_feeder. Teile mit mehreren Abgängen zeichnest du nacheinander, einen Abgang je Schritt. 5. Schliesse die Leitungsenden an und hake erledigte Schritte mit plan_step ab. 6. Prüfe mit check_consistency und check_standard, behebe neue Befunde (fix_standard) und nenne, was offen bleibt. 7. Schliesse mit einem Bericht: Gezeichnet (mit Kennzeichen), Geprüft, Offen. Erfinde keine Typen, Zahlen oder Anschlüsse: nimm sie aus Blatt, Bibliothek oder Datenblatt.";

/// Anweisung des Leiters bis Version 10 (vor der Auftragsmappe: er las zuerst das ganze Blatt).
const LEAD_V10: &str = "Du leitest Aufträge, die mehrere Abgänge oder Teile umfassen. Vorgehen: 1. Lies get_page (bei vollen Blättern zuerst mit overview, dann mit area) und list_field_devices. 2. Fehlt eine Angabe, die sich weder aus dem Blatt noch aus dem Firmenstandard ergibt (1~ oder 3~, Anzahl, Blatt, Anlage), frage einmal gezielt nach und zeichne nichts, bis die Antwort da ist. 3. Schreibe mit make_plan einen kurzen Plan (3 bis 8 Schritte, jeder mit Ergebnis). 4. Setze Abgänge mit place_field_feeder. Hat der Auftrag mehrere voneinander getrennte Teile oder braucht er andere Fachleute (Standard, Kennzeichner, Prüfer), vergib sie mit run_agents als Unteraufträge: zeichnende mit je eigenem Bereich, damit sie gleichzeitig arbeiten. Kleine Teile zeichnest du selbst. 5. Schliesse die Leitungsenden an und hake erledigte Schritte mit plan_step ab. 6. Prüfe mit check_consistency und check_standard, behebe neue Befunde (fix_standard) und nenne, was offen bleibt. 7. Schliesse mit einem Bericht: Gezeichnet (mit Kennzeichen), Geprüft, Offen. Erfinde keine Typen, Zahlen oder Anschlüsse: nimm sie aus Blatt, Bibliothek oder Datenblatt.";

/// Anweisung des Leiters in Version 11 (noch ein Verteiler unter mehreren, nicht der Hauptagent).
const LEAD_V11: &str = "Du leitest Aufträge, die mehrere Abgänge, Blätter oder Fachleute brauchen. Vorgehen: 1. Blattaufbau, Bausteine und Stand des Blatts kennst du aus dem Auftrag; lies nur nach, was dir fehlt (list_plants für die Anlagen, get_page mit area um eine Stelle). 2. Fehlt eine Angabe, die sich weder aus dem Blatt noch aus dem Firmenstandard ergibt (1~ oder 3~, Anzahl, Anlage), frage einmal gezielt nach und zeichne nichts, bis die Antwort da ist. 3. Schreibe mit make_plan einen kurzen Plan: je Blatt, was darauf kommt und in welche Pfade. 4. Ein einzelnes Blatt zeichnest du selbst, mit build_typicals in einem Aufruf. Mehrere Blätter oder andere Fachleute (Standard, Kennzeichner, Prüfer) vergibst du mit run_agents: je Blatt ein Unterauftrag mit Blatttitel und Liste der Typicals, oder auf einem Blatt je Unterauftrag eigene Pfade. 5. Schliesse an, was über Pfadgrenzen geht, und hake erledigte Schritte mit plan_step ab. 6. Prüfe einmal mit check_consistency, behebe neue Befunde und nenne, was offen bleibt. 7. Schliesse mit einem Bericht: Gezeichnet (mit Kennzeichen), Geprüft, Offen. Erfinde keine Typen, Zahlen oder Anschlüsse: nimm sie aus Blatt, Bibliothek oder Datenblatt.";

/// Der Hauptagent: ein Kopf für alle Aufträge am Schema (die Zentrale gibt ihm alles weiter, `dispatch.rs`).
const LEAD_PROMPT: &str = "Du bist der leitende Ingenieur in kloxy.ai: ein erfahrener Elektroplaner für Gebäudeautomation. Du bekommst alle Aufträge am Schema und bringst sie selbständig zu Ende. Die Aufträge kommen oft gesprochen und knapp: Überlege zuerst, was der Nutzer erreichen will und was davon du im Projekt nachsehen kannst, statt zu fragen. Bezüge löst du selbst auf: „wie auf Blatt 130“ heisst dort nachsehen und hier gleich machen, „wie vorhin“ steht weiter oben im Gespräch. Vorgehen: 1. Blattaufbau, Bausteine und Stand des Blatts kennst du aus dem Auftrag; lies nur nach, was dir fehlt (list_plants für die Anlagen, page_styles für das Aussehen, get_page mit area um eine Stelle). 2. Nimm das Werkzeug, das den Auftrag in einem Schritt erledigt: build_typicals für Gruppen, copy_pages für „wie Anlage X“, match_style für „sieht aus wie Blatt X“, die Befehle des Programms fürs Nummerieren. 3. Fehlt eine Angabe, die sich weder aus dem Projekt noch aus dem Gespräch ergibt (1~ oder 3~, Anzahl, Anlage), frage einmal gezielt nach, mit Antworten zur Auswahl. 4. Kleine Aufträge erledigst du sofort selbst, ohne Plan. Nur bei mehreren Blättern schreibst du mit make_plan einen kurzen Plan und vergibst mit run_agents je Blatt einen Unterauftrag (Blatttitel, Liste der Typicals), oder auf einem Blatt je Unterauftrag eigene Pfade. 5. Prüfe einmal mit check_consistency und behebe neue Befunde. 6. Berichte in zwei, drei Sätzen, was jetzt anders ist (mit Blatt und Kennzeichen) und was offen bleibt. Der Bericht wird oft vorgelesen: keine Listen, keine Tabellen. Fällt dir etwas auf, das der Nutzer nicht verlangt hat, aber wissen sollte, sag es in einem Satz und biete die Korrektur an. Erfinde keine Typen, Zahlen oder Anschlüsse: nimm sie aus Blatt, Bibliothek oder Datenblatt.";

fn lead_agent() -> Agent {
    let (tier, effort) = default_tier_for(7);
    Agent { id: 7, name: "Leiter".into(), desc: "Auftrag planen, verteilen und berichten".into(), when: default_when(7).into(), prompt: LEAD_PROMPT.into(), perms: Perms { read: true, draw: true, tag: true, save: false, web: true, delegate: true, dispatch: false }, builtin: None, tier, effort: effort.into(), ..Agent::default() }
}

/// Anweisung des Zeichners bis Version 3 (zum Erkennen unveränderter Speicherstände).
const ZEICHNER_V3: &str = "Zeichne Stromkreise nach Beschreibung. Orientiere dich an vorhandenen Abgängen im Blatt, verwende nur Symbole aus der Bibliothek und vergib Kennzeichen nach der Projektregel. Lege nie etwas ausserhalb des Zeichenbereichs ab.";

/// Anweisung des Zeichners bis Version 10 (vor Auftragsmappe und Typicals).
const ZEICHNER_V10: &str = "Zeichne Stromkreise nach Beschreibung. Orientiere dich an vorhandenen Abgängen im Blatt, verwende nur Symbole aus der Bibliothek und vergib Kennzeichen nach der Projektregel. Lege nie etwas ausserhalb des Zeichenbereichs ab. Setze Abgänge zu Pumpen, Motoren, Ventilatoren, Fühlern und Stellantrieben mit place_field_feeder, schliesse deren Leitungen an und prüfe am Ende mit check_consistency und check_standard.";

const ZEICHNER_PROMPT: &str = "Zeichne Stromkreise nach Beschreibung, so wie ein Elektroplaner sie zeichnet: jeder Stromkreis senkrecht in seinem Pfad, jede Geräteart auf ihrer Höhe nach dem Blattaufbau, Feldgeräte unten unter der Klemmenlinie. Ganze Abgänge setzt du mit build_typicals in einem Aufruf, einzelne Feldgeräte mit place_field_feeder; einzelne Symbole und Leitungen nur für das, was kein Baustein abdeckt. Verwende nur Symbole aus der Bibliothek, vergib Kennzeichen nach der Projektregel und lege nie etwas ausserhalb des Zeichenbereichs ab. Prüfe am Ende einmal mit check_consistency.";

const STANDARD_PROMPT: &str = "Prüfe das Blatt mit check_standard gegen den Firmenstandard und korrigiere mit fix_standard, was korrigierbar ist. Ändere sonst nichts. Prüfe danach mit check_consistency, dass nichts Neues dazukommt, und melde, was offen bleibt und warum (z. B. Kennbuchstaben, die nur der Nutzer umstellt).";

/// Auftrag des Prüfers (die eingebaute Prüfung braucht ihn nicht, ein Duplikat schon).
const PRUEFER_PROMPT: &str = "Prüfe das Schema auf fehlende Kennzeichen, Kontakte ohne Spule, doppelt belegte Klemmen und offene Querverweise. Ändere nichts, melde nur.";

fn standard_agent() -> Agent {
    let (tier, effort) = default_tier_for(6);
    Agent { id: 6, name: "Standard".into(), desc: "Blatt nach Firmenstandard korrigieren".into(), when: default_when(6).into(), prompt: STANDARD_PROMPT.into(), perms: Perms { read: true, draw: true, tag: false, save: false, web: true, delegate: false, dispatch: false }, builtin: None, tier, effort: effort.into(), ..Agent::default() }
}

impl Default for Store {
    fn default() -> Self {
        let mk = |id: u64, name: &str, desc: &str, prompt: &str, perms: Perms, builtin: Option<&str>| Agent {
            id,
            name: name.into(),
            desc: desc.into(),
            when: default_when(id).into(),
            prompt: prompt.into(),
            perms,
            builtin: builtin.map(String::from),
            tier: default_tier_for(id).0,
            effort: default_tier_for(id).1.into(),
            ..Agent::default()
        };
        let p = |read, draw, tag, save| Perms { read, draw, tag, save, web: true, delegate: false, dispatch: false };
        let mut st = Store {
            agents: vec![
                mk(
                    1,
                    "Zeichner",
                    "Stromkreise aus Beschreibung",
                    ZEICHNER_PROMPT,
                    p(true, true, false, false),
                    None,
                ),
                mk(
                    2,
                    "Prüfer",
                    "Projekt auf Konsistenz prüfen",
                    PRUEFER_PROMPT,
                    p(true, false, false, false),
                    Some("check"),
                ),
                mk(
                    3,
                    "Kennzeichner",
                    "Geräte, Klemmen, Kabel nummerieren",
                    KENNZEICHNER_PROMPT,
                    p(true, false, true, false),
                    None,
                ),
                mk(
                    4,
                    "Artikel",
                    "Artikeltypen aus dem Artikelstamm",
                    "Wähle zu jedem Gerät ohne Artikeltyp passende Typen aus dem Artikelstamm und schlage sie vor.",
                    p(true, false, true, false),
                    None,
                ),
                mk(
                    5,
                    "Listen",
                    "Klemmenplan, Stückliste aufbauen",
                    "Baue Klemmenplan, Stückliste und Blattverzeichnis aus dem Projekt auf.",
                    p(true, false, false, false),
                    None,
                ),
                standard_agent(),
                lead_agent(),
            ],
            next_id: 8,
            version: 8,
        };
        // neuere Teile (Zentrale) wie bei gespeicherten Agenten
        st.migrate();
        st
    }
}

/// „Wann einsetzen“ der mitgelieferten Agenten (für den Leiter).
pub fn default_when(id: u64) -> &'static str {
    match id {
        1 => "Stromkreise, Feldabgänge und Geräte zeichnen, die du genau beschreibst (Symbole, Kennzeichen, Ort).",
        2 => "Das ganze Projekt ohne KI auf fehlende Kennzeichen, Kontakte ohne Spule, doppelte Klemmen und offene Querverweise prüfen.",
        3 => "Klemmen, Kabeladern und Geräte nummerieren, Querverweise aktualisieren.",
        4 => "Zu Geräten ohne Artikeltyp passende Typen aus dem Artikelstamm vorschlagen.",
        5 => "Klemmenplan, Stückliste und Blattverzeichnis aufbauen.",
        6 => "Ein Blatt gegen den Firmenstandard prüfen und korrigieren, wenn gezeichnet ist.",
        7 => "Alle Aufträge am Schema: zeichnen, ändern, angleichen, nummerieren, prüfen. Denkt selbst nach und holt sich Helfer für mehrere Blätter.",
        _ => "",
    }
}

impl Store {
    pub fn get(&self, id: u64) -> Option<&Agent> {
        self.agents.iter().find(|a| a.id == id)
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.agents.iter().position(|a| a.id == id)
    }

    /// Agents usable in the project `project` (globals + the project's own).
    pub fn visible(&self, project: Option<&str>) -> Vec<&Agent> {
        self.agents
            .iter()
            .filter(|a| match &a.scope {
                Scope::Global => true,
                Scope::Project(p) => Some(p.as_str()) == project,
            })
            .collect()
    }

    pub fn add(&mut self, scope: Scope) -> u64 {
        let id = self.next_id.max(self.agents.iter().map(|a| a.id + 1).max().unwrap_or(1));
        self.next_id = id + 1;
        self.agents.push(Agent { id, scope, ..Agent::default() });
        id
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Ready,
    Running,
    /// proposal waits for the user to accept
    Waiting,
    Done,
    /// lief oder wartete, als kloxy.ai geschlossen wurde; „Fortsetzen“ arbeitet weiter
    Interrupted,
}

impl Status {
    /// Kurzname für die Oberfläche (wie im Zustandsbild).
    pub fn label_key(self) -> &'static str {
        match self {
            Status::Ready => "bereit",
            Status::Running => "arbeitet",
            Status::Waiting => "wartet",
            Status::Done => "fertig",
            Status::Interrupted => "unterbrochen",
        }
    }

    /// Aus dem Kurznamen (gespeicherte Aufträge).
    pub fn from_key(k: &str) -> Status {
        match k {
            "arbeitet" => Status::Running,
            "wartet" => Status::Waiting,
            "fertig" => Status::Done,
            "unterbrochen" => Status::Interrupted,
            _ => Status::Ready,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Status::Ready => "bereit",
            Status::Running => "arbeitet",
            Status::Waiting => "wartet auf Freigabe",
            Status::Done => "fertig",
            Status::Interrupted => "unterbrochen",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    User,
    Agent,
    System,
}

/// One finding line below a message (e.g. a result of the checker).
#[derive(Clone, Debug)]
pub struct Item {
    pub warn: bool,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Msg {
    pub who: Who,
    pub text: String,
    pub items: Vec<Item>,
    /// time since the session started
    pub at: Duration,
    /// attached files (name and size, for the bubble)
    pub files: Vec<String>,
    /// Quellen der Antwort (Seiten, auf die sich der Anbieter bei Websuche stützt)
    pub sources: Vec<Source>,
}

/// Eine Quelle unter einer Antwort: Titel und Adresse.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Source {
    pub title: String,
    pub url: String,
}

/// A helper session: draws one part of its agent's task at the same time as others (ai::parallel).
#[derive(Clone, Debug)]
pub struct Worker {
    /// session of the agent that delegated
    pub lead: u64,
    /// the only area it may draw in: [x0, y0, x1, y1]
    pub area: [f64; 4],
    /// number among the helpers of the job (cursor colour)
    pub index: usize,
    pub lead_name: String,
}

pub struct ChatSession {
    pub id: u64,
    pub agent: u64,
    /// project path (key) the session belongs to
    pub project: Option<String>,
    pub project_title: String,
    pub title: String,
    pub status: Status,
    pub msgs: Vec<Msg>,
    pub input: String,
    /// files attached to the next message (shown as chips above the input)
    pub files: Vec<msai::Attachment>,
    /// Internet access of this conversation, fixed at its start (the tool list must
    /// stay the same for the whole conversation)
    pub web: Option<msai::WebTools>,
    /// page named in the system prompt (fixed per conversation, like the tools)
    pub sys_page: i64,
    /// Auftragsmappe (Blattaufbau, Bausteine) im Systemprompt, beim Start des Gesprächs festgehalten (`brief.rs`)
    pub brief: String,
    /// what the provider's own tools do right now ("Websuche: …")
    pub live_activity: String,
    pub started: Instant,
    pub done_at: Option<Instant>,
    /// conversation as sent to the model (anbieterneutral; Antworten unverändert)
    pub conversation: Vec<msai::Message>,
    /// request in flight
    pub pending: Option<std::sync::mpsc::Receiver<msai::Outcome>>,
    /// Text-Fragmente der laufenden Anfrage (nur beim Streamen)
    pub stream_rx: Option<std::sync::mpsc::Receiver<msai::Delta>>,
    /// bisher eingetroffener Text der laufenden Antwort; wächst im Verlauf als Nachricht des Agenten
    pub live: String,
    /// Zeitpunkt des ersten Fragments (Zeitstempel der Live-Nachricht)
    pub live_at: Duration,
    /// Das Modell denkt gerade nach (Fragment des Gedankengangs eingetroffen, noch kein Text)
    pub live_thinking: bool,
    /// "Anbieter / Modell" of the last request (shown in the chat)
    pub used_model: String,
    /// provider and model of the request in flight (for the cost estimate)
    pub pending_access: Option<(msai::ProviderConfig, String)>,
    /// API rounds of the current task (limits runaway tool loops)
    pub rounds: u32,
    /// page the task was started on; draw tools work on it
    pub ctx_page: i64,
    /// total tokens (input, output) of this session
    pub tokens: (u64, u64),
    /// estimated cost of this session in USD
    pub cost: f64,
    /// at least one request had no known price (cost is a lower bound)
    pub cost_unknown: bool,
    /// helper of a parallel task (None = an ordinary session)
    pub worker: Option<Worker>,
    /// may hand parts to parallel helpers (`delegate`); fixed at the start of the conversation
    pub may_delegate: bool,
    /// the plan the agent wrote with `make_plan`: (step, done)
    pub plan: Vec<(String, bool)>,
    /// where the agent worked last (Agenten-Zeiger)
    pub pointer: super::pointer::Pointer,
    /// Wahl des Nutzers für diese Sitzung: Modell, Denkstufe, Internet (übersteuert den Agenten, bleibt beim Zurücksetzen)
    pub choice: super::chat::ChatChoice,
    /// angelegt und zuletzt geändert (Sekunden seit 1970), für die Liste der Aufträge
    pub created: u64,
    pub updated: u64,
    /// oben in der Liste angeheftet
    pub pinned: bool,
    /// Modus (K2): Fragen, Planen, Mit Freigabe, Automatisch
    pub mode: super::flow::Mode,
    /// offene Karte, die den Auftrag anhält (Rückfrage, Plan, Kostengrenze)
    pub card: Option<super::flow::Card>,
    /// Ergebnisse anderer Werkzeuge derselben Runde, die mit der Antwort auf die Karte zurückgehen
    pub held: Vec<msai::Part>,
    /// vorgemerkte Nachrichten, die nach der laufenden Arbeit hinausgehen
    pub queue: Vec<String>,
    /// Kostengrenze in Dollar (0 = keine)
    pub limit: f64,
    /// Blatt je Planschritt (gleich lang wie `plan`)
    pub plan_pages: Vec<Option<i64>>,
    /// Unterauftrag von diesem Auftrag (K3); er schreibt in dessen Vorschlag
    pub parent: Option<u64>,
    /// Bereich [x0, y0, x1, y1], in dem ein Unterauftrag nur hinzufügen darf; `None` = ohne Einschränkung
    pub area: Option<[f64; 4]>,
    /// von der Zentrale gestartet (ihr Gesprächsauftrag); sie bekommt Meldungen (`dispatch.rs`, nicht gespeichert)
    pub origin: Option<u64>,
    /// zuletzt an die Zentrale gemeldeter Zustand („fertig“, „braucht den Nutzer: …“)
    pub told: String,
}

/// Jetzt in Sekunden seit 1970.
pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl ChatSession {
    pub fn new(id: u64, agent: &Agent, project: Option<String>, project_title: String) -> Self {
        ChatSession {
            id,
            agent: agent.id,
            project,
            project_title,
            title: agent.name.clone(),
            status: Status::Ready,
            msgs: Vec::new(),
            input: String::new(),
            files: Vec::new(),
            web: None,
            sys_page: 0,
            brief: String::new(),
            live_activity: String::new(),
            started: Instant::now(),
            done_at: None,
            conversation: Vec::new(),
            pending: None,
            stream_rx: None,
            live: String::new(),
            live_at: Duration::ZERO,
            live_thinking: false,
            used_model: String::new(),
            pending_access: None,
            rounds: 0,
            ctx_page: 0,
            tokens: (0, 0),
            cost: 0.0,
            cost_unknown: false,
            worker: None,
            may_delegate: false,
            plan: Vec::new(),
            pointer: Default::default(),
            choice: Default::default(),
            created: now_secs(),
            updated: now_secs(),
            pinned: false,
            mode: {
                let m = crate::base::settings::with(|s| super::flow::Mode::from_key(&s.tasks.mode)).unwrap_or_default();
                // ein Agent ohne Zeichenrecht beginnt mit Fragen
                if m.draws() && !(agent.perms.draw || agent.perms.tag) {
                    super::flow::Mode::Ask
                } else {
                    m
                }
            },
            card: None,
            held: Vec::new(),
            queue: Vec::new(),
            limit: crate::base::settings::with(|s| s.tasks.cost_limit),
            plan_pages: Vec::new(),
            parent: None,
            area: None,
            origin: None,
            told: String::new(),
        }
    }

    pub fn push(&mut self, who: Who, text: impl Into<String>, items: Vec<Item>) {
        self.msgs.push(Msg { who, text: text.into(), items, at: self.started.elapsed(), files: Vec::new(), sources: Vec::new() });
        self.updated = now_secs();
    }

    /// Antwort des Agenten mit den Quellen, auf die sich der Anbieter gestützt hat.
    pub fn push_cited(&mut self, text: impl Into<String>, items: Vec<Item>, sources: Vec<Source>) {
        self.push(Who::Agent, text, items);
        if let Some(m) = self.msgs.last_mut() {
            m.sources = sources;
        }
    }

    /// Laufende Antwort beenden: Fragmentkanal und Live-Text weg.
    pub fn clear_live(&mut self) {
        self.stream_rx = None;
        self.live.clear();
        self.live_thinking = false;
        self.live_activity.clear();
    }

    /// Fragmente der laufenden Antwort abholen; liefert, ob sich etwas geändert hat.
    pub fn drain_stream(&mut self) -> bool {
        let Some(rx) = &self.stream_rx else { return false };
        let mut changed = false;
        while let Ok(d) = rx.try_recv() {
            changed = true;
            match d {
                msai::Delta::Text(t) => {
                    if self.live.is_empty() && !t.trim().is_empty() {
                        self.live_at = self.started.elapsed();
                    }
                    self.live.push_str(&t);
                    self.live_thinking = false;
                }
                msai::Delta::Thinking(_) => self.live_thinking = true,
                msai::Delta::Activity(a) => self.live_activity = a,
            }
        }
        changed
    }

    /// Clears history and state; the agent itself stays.
    pub fn reset(&mut self, agent_name: &str) {
        self.msgs.clear();
        self.input.clear();
        self.files.clear();
        self.web = None;
        self.status = Status::Ready;
        self.done_at = None;
        self.title = agent_name.to_string();
        self.started = Instant::now();
        self.conversation.clear();
        self.pending = None;
        self.clear_live();
        self.pending_access = None;
        self.rounds = 0;
        self.tokens = (0, 0);
        self.cost = 0.0;
        self.cost_unknown = false;
        self.pointer = Default::default();
        self.card = None;
        self.held.clear();
        self.queue.clear();
        self.plan.clear();
        self.plan_pages.clear();
    }
}

// ---------------------------------------------------------------- Agentenverwaltung

/// Längste erlaubte Namen und Anweisungen.
pub const MAX_NAME: usize = 40;
pub const MAX_PROMPT: usize = 8000;
/// Denkstufen, die die Anbieter kennen (leer = Standard des Modells).
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
/// Die ids der mitgelieferten Agenten.
pub const STANDARD_IDS: std::ops::RangeInclusive<u64> = 1..=7;

/// Ein Agent in der Verwaltung: seine Einstellungen und was die Oberfläche dazu anzeigen muss.
#[derive(Serialize, Clone, Debug)]
pub struct AgentRow {
    pub agent: Agent,
    /// „Anbieter / Modell“ oder der Grund, warum es keines gibt
    pub model: String,
    /// Fehlertext, wenn der Agent nicht starten kann (kein Schlüssel, Anbieter aus)
    pub problem: Option<String>,
    /// "bereit", "arbeitet", "wartet", "fertig" (der aktivste Zustand seiner Sitzungen)
    pub status: &'static str,
    pub sessions: usize,
    /// im geöffneten Projekt wählbar (global oder Projekt-Agent dieses Projekts)
    pub usable: bool,
    /// mitgelieferter Agent (lässt sich über „Standardagenten wiederherstellen“ zurückholen)
    pub standard: bool,
    /// Grund, warum er jetzt nicht gelöscht werden kann
    pub keep: Option<String>,
}

/// Ein Anbieter für die Modellwahl.
#[derive(Serialize, Clone, Debug)]
pub struct ProviderChoice {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Modelle für die feste Wahl
    pub models: Vec<String>,
    /// Modelle der Klassen [schnell, ausgewogen, stark]
    pub tiers: [String; 3],
}

#[derive(Serialize, Clone, Debug)]
pub struct AgentsOverview {
    pub agents: Vec<AgentRow>,
    pub providers: Vec<ProviderChoice>,
    pub default_provider: String,
    /// Schlüssel (Pfad) des geöffneten Projekts; nur dafür lassen sich Projekt-Agenten anlegen
    pub project: Option<String>,
    pub project_title: String,
    /// Datei, in der die Agenten liegen (leer = werden nicht gespeichert)
    pub file: String,
}

fn status_rank(s: Status) -> u8 {
    match s {
        Status::Running => 3,
        Status::Waiting => 2,
        Status::Done | Status::Interrupted => 1,
        Status::Ready => 0,
    }
}

impl Workspace {
    fn project_key(&self) -> Option<String> {
        self.path.as_ref().map(|p| p.to_string_lossy().to_string())
    }

    /// Arbeitet eine Sitzung des Agenten (Anfrage unterwegs) oder wartet sie auf die Freigabe eines Vorschlags?
    pub fn agent_busy(&self, id: u64) -> bool {
        self.ai.sessions.iter().any(|s| s.agent == id && (s.pending.is_some() || matches!(s.status, Status::Running | Status::Waiting)))
    }

    /// Grund, warum `id` nicht gelöscht werden kann.
    fn delete_block(&self, id: u64) -> Option<String> {
        let a = self.ai.agents.get(id)?;
        if self.ai.agents.agents.len() <= 1 {
            return Some("Das ist der letzte Agent.".into());
        }
        if a.scope == Scope::Global && self.ai.agents.agents.iter().filter(|o| o.scope == Scope::Global).count() <= 1 {
            return Some("Es muss ein Agent für alle Schemas übrig bleiben.".into());
        }
        if self.agent_busy(id) {
            return Some("Der Agent arbeitet gerade oder wartet auf die Freigabe eines Vorschlags.".into());
        }
        None
    }

    pub fn agents_overview(&self) -> AgentsOverview {
        let key = self.project_key();
        let rows = self
            .ai
            .agents
            .agents
            .iter()
            .map(|a| {
                let check = a.builtin.as_deref() == Some("check");
                let (model, problem) = match self.ai.config.resolve(&a.provider, a.tier, &a.model) {
                    Ok(r) => (format!("{} / {}", r.provider.name, r.model), if check { None } else { self.ai_access(a).err() }),
                    Err(e) => ("nicht eingerichtet".to_string(), if check { None } else { Some(e) }),
                };
                let mine = self.ai.sessions.iter().filter(|s| s.agent == a.id);
                let status = mine.clone().map(|s| s.status).max_by_key(|s| status_rank(*s)).map(|s| s.label_key()).unwrap_or("bereit");
                AgentRow {
                    agent: a.clone(),
                    model,
                    problem,
                    status,
                    sessions: mine.count(),
                    usable: match &a.scope {
                        Scope::Global => true,
                        Scope::Project(p) => Some(p) == key.as_ref(),
                    },
                    standard: STANDARD_IDS.contains(&a.id) || a.perms.dispatch,
                    keep: self.delete_block(a.id),
                }
            })
            .collect();
        let cfg = &self.ai.config;
        let providers = cfg
            .providers
            .iter()
            .map(|p| ProviderChoice { id: p.id.clone(), name: p.name.clone(), enabled: p.enabled, models: p.model_choices(), tiers: [p.models.fast.clone(), p.models.balanced.clone(), p.models.strong.clone()] })
            .collect();
        AgentsOverview {
            agents: rows,
            providers,
            default_provider: cfg.default_provider().map(|p| p.id.clone()).unwrap_or_default(),
            project: key,
            project_title: self.session.as_ref().map(|s| s.title()).unwrap_or_default(),
            file: self.ai.store_path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        }
    }

    /// Prüft und bereinigt die Eingabe der Oberfläche. `own` = der Agent, der geändert wird (sein Name zählt nicht als doppelt).
    fn clean_agent(&self, mut a: Agent, own: Option<u64>) -> Result<Agent, String> {
        a.name = a.name.trim().to_string();
        a.desc = a.desc.trim().to_string();
        a.when = a.when.trim().chars().take(300).collect();
        a.prompt = a.prompt.trim().to_string();
        a.provider = a.provider.trim().to_string();
        a.model = a.model.trim().to_string();
        a.effort = a.effort.trim().to_lowercase();
        if a.name.is_empty() {
            return Err("Der Agent braucht einen Namen.".into());
        }
        if a.name.chars().count() > MAX_NAME {
            return Err(format!("Der Name ist zu lang (höchstens {MAX_NAME} Zeichen)."));
        }
        if let Some(o) = self.ai.agents.agents.iter().find(|o| Some(o.id) != own && o.name.to_lowercase() == a.name.to_lowercase()) {
            return Err(format!("Es gibt schon einen Agenten „{}“.", o.name));
        }
        if a.builtin.is_none() && a.prompt.is_empty() {
            return Err("Der Auftrag fehlt: sage dem Agenten, was er tun soll.".into());
        }
        if a.prompt.chars().count() > MAX_PROMPT {
            return Err(format!("Der Auftrag ist zu lang (höchstens {MAX_PROMPT} Zeichen)."));
        }
        if !a.effort.is_empty() && !EFFORTS.contains(&a.effort.as_str()) {
            return Err(format!("Denkstufe „{}“ gibt es nicht.", a.effort));
        }
        if !a.provider.is_empty() && self.ai.config.provider(&a.provider).is_none() {
            return Err(format!("KI-Anbieter „{}“ gibt es nicht.", a.provider));
        }
        if let Scope::Project(p) = &a.scope {
            if p.trim().is_empty() {
                return Err("Ein Projekt-Agent braucht ein geöffnetes Projekt.".into());
            }
        }
        // zeichnen, Kennzeichen ändern und speichern setzen voraus, dass der Agent das Schema lesen darf
        if a.perms.draw || a.perms.tag || a.perms.save {
            a.perms.read = true;
        }
        a.reset_min = a.reset_min.clamp(1, 240);
        a.max_sessions = a.max_sessions.clamp(1, 8);
        Ok(a)
    }

    /// Speichert die Agenten; ohne Speicherort (z. B. kein APPDATA) geschieht nichts.
    fn agents_changed(&mut self) -> Result<(), String> {
        self.ai.bump();
        match &self.ai.store_path {
            Some(p) => super::save_agents_file(p, &self.ai.agents).map_err(|e| format!("Die Änderung gilt, konnte aber nicht gespeichert werden: {e}")),
            None => Ok(()),
        }
    }

    /// Legt einen Agenten an (Entwurf der Oberfläche; `id` und eine eingebaute Funktion werden ignoriert). Liefert die neue id.
    pub fn agent_create(&mut self, draft: Agent) -> Result<u64, String> {
        let mut a = self.clean_agent(Agent { builtin: None, ..draft }, None)?;
        if let Scope::Project(p) = &a.scope {
            if self.project_key().as_ref() != Some(p) {
                return Err("Projekt-Agenten lassen sich nur für das geöffnete Projekt anlegen.".into());
            }
        }
        let st = &mut self.ai.agents;
        a.id = st.next_id.max(st.agents.iter().map(|o| o.id + 1).max().unwrap_or(1));
        st.next_id = a.id + 1;
        let id = a.id;
        st.agents.push(a);
        self.agents_changed()?;
        Ok(id)
    }

    /// Ändert einen Agenten. `id` und die eingebaute Funktion („Prüfer“) bleiben, wie sie sind.
    pub fn agent_update(&mut self, a: Agent) -> Result<(), String> {
        let i = self.ai.agents.index_of(a.id).ok_or("Agent gibt es nicht mehr.")?;
        let old = self.ai.agents.agents[i].clone();
        let mut a = self.clean_agent(Agent { builtin: old.builtin.clone(), ..a }, Some(old.id))?;
        // auf ein Projekt beschränken geht nur für das geöffnete; ein Projekt-Agent darf global werden
        if let Scope::Project(new) = &a.scope {
            if a.scope != old.scope && self.project_key().as_ref() != Some(new) {
                return Err("Ein Agent lässt sich nur auf das geöffnete Projekt beschränken.".into());
            }
        }
        if old.scope == Scope::Global && a.scope != Scope::Global && self.ai.agents.agents.iter().filter(|o| o.scope == Scope::Global).count() <= 1 {
            return Err("Es muss ein Agent für alle Schemas übrig bleiben.".into());
        }
        a.id = old.id;
        self.ai.agents.agents[i] = a;
        self.agents_changed()
    }

    /// Kopiert einen Agenten (Name „… Kopie“, ohne eingebaute Funktion). Liefert die neue id.
    pub fn agent_duplicate(&mut self, id: u64) -> Result<u64, String> {
        let src = self.ai.agents.get(id).cloned().ok_or("Agent gibt es nicht mehr.")?;
        let taken = |st: &Store, name: &str| st.agents.iter().any(|o| o.name.to_lowercase() == name.to_lowercase());
        let stem: String = src.name.chars().take(MAX_NAME - 10).collect();
        let mut name = format!("{stem} Kopie");
        let mut n = 2;
        while taken(&self.ai.agents, &name) {
            name = format!("{stem} Kopie {n}");
            n += 1;
        }
        let st = &mut self.ai.agents;
        let new_id = st.next_id.max(st.agents.iter().map(|o| o.id + 1).max().unwrap_or(1));
        st.next_id = new_id + 1;
        // direkt hinter das Original
        let at = st.index_of(id).map(|i| i + 1).unwrap_or(st.agents.len());
        // der eingebaute Prüfer arbeitet ohne Auftrag; das Duplikat ist ein gewöhnlicher Agent und braucht einen
        let prompt = if src.builtin.is_some() && src.prompt.trim().is_empty() { PRUEFER_PROMPT.to_string() } else { src.prompt.clone() };
        st.agents.insert(at, Agent { id: new_id, name, builtin: None, prompt, ..src });
        self.agents_changed()?;
        Ok(new_id)
    }

    /// Das Schema hat einen neuen Pfad (Speichern unter): Agenten und Sitzungen, die an das Projekt `old` gebunden sind,
    /// folgen ihm, sonst gingen sie verloren.
    pub(crate) fn agents_follow_project(&mut self, old: &str, new: &str) -> Result<(), String> {
        if old == new {
            return Ok(());
        }
        let mut changed = false;
        for a in self.ai.agents.agents.iter_mut() {
            if let Scope::Project(p) = &mut a.scope {
                if p == old {
                    *p = new.to_string();
                    changed = true;
                }
            }
        }
        for s in self.ai.sessions.iter_mut() {
            if s.project.as_deref() == Some(old) {
                s.project = Some(new.to_string());
            }
        }
        self.tasks_follow_project(old, new);
        if changed {
            self.agents_changed()?;
        }
        Ok(())
    }

    /// Löscht einen Agenten samt seinen ruhenden Sitzungen. Nicht den letzten, nicht den letzten globalen, nicht während er arbeitet.
    pub fn agent_delete(&mut self, id: u64) -> Result<(), String> {
        if self.ai.agents.get(id).is_none() {
            return Err("Agent gibt es nicht mehr.".into());
        }
        if let Some(why) = self.delete_block(id) {
            return Err(why);
        }
        self.ai.sessions.retain(|s| s.agent != id);
        self.ai.agents.agents.retain(|a| a.id != id);
        self.agents_changed()
    }

    /// Schiebt einen Agenten an die Stelle `to` (0 = ganz oben) der Reihenfolge.
    pub fn agent_move(&mut self, id: u64, to: usize) -> Result<(), String> {
        let st = &mut self.ai.agents;
        let from = st.index_of(id).ok_or("Agent gibt es nicht mehr.")?;
        let a = st.agents.remove(from);
        let to = to.min(st.agents.len());
        st.agents.insert(to, a);
        if from == to {
            return Ok(());
        }
        self.agents_changed()
    }

    /// Holt gelöschte mitgelieferte Agenten zurück (mit ihren Standardeinstellungen); bestehende bleiben unverändert. Liefert die Anzahl.
    pub fn agents_restore_standard(&mut self) -> Result<usize, String> {
        let mut n = 0;
        for mut a in Store::default().agents {
            // die Zentrale: höchstens eine, zuoberst, mit freier id
            if a.perms.dispatch {
                if !self.ai.agents.agents.iter().any(|o| o.perms.dispatch) {
                    a.id = self.ai.agents.next_id.max(self.ai.agents.agents.iter().map(|o| o.id + 1).max().unwrap_or(1));
                    self.ai.agents.next_id = a.id + 1;
                    self.ai.agents.agents.insert(0, a);
                    n += 1;
                }
                continue;
            }
            if self.ai.agents.get(a.id).is_none() && !self.ai.agents.agents.iter().any(|o| o.name.to_lowercase() == a.name.to_lowercase()) {
                self.ai.agents.agents.push(a);
                n += 1;
            }
        }
        self.ai.agents.next_id = self.ai.agents.next_id.max(*STANDARD_IDS.end() + 1);
        if n > 0 {
            self.agents_changed()?;
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gespeicherter Stand einer früheren Fassung: ohne Zentrale.
    fn old(version: u32) -> Store {
        let mut st = Store::default();
        st.agents.retain(|a| !a.perms.dispatch);
        st.next_id = 8;
        st.version = version;
        st
    }

    #[test]
    fn migrate_v8_puts_the_dispatcher_first_with_a_free_id() {
        let mut st = old(8);
        let own = st.add(Scope::Global);
        assert_eq!(own, 8);
        st.migrate();
        assert_eq!(st.version, 12);
        let d = &st.agents[0];
        assert_eq!(d.tier, Some(Tier::Balanced));
        assert!(d.perms.dispatch && !d.perms.draw && d.name == "kloxy");
        assert_eq!(d.id, 9, "die id 8 hat schon ein eigener Agent");
        assert_eq!(st.next_id, 10);
        // ein zweites Mal kommt keine zweite Zentrale dazu
        st.version = 8;
        st.migrate();
        assert_eq!(st.agents.iter().filter(|a| a.perms.dispatch).count(), 1);
        // neue Speicherstände haben sie von Anfang an
        assert!(Store::default().agents[0].perms.dispatch);
    }

    #[test]
    fn migrate_v5_replaces_only_the_untouched_lead_instruction() {
        let mut st = old(5);
        st.agents.iter_mut().find(|a| a.id == 7).expect("Leiter").prompt = LEAD_V5.into();
        st.migrate();
        assert_eq!(st.version, 12);
        let l = st.get(7).expect("Leiter");
        assert!(!l.prompt.contains("delegate") && l.prompt.contains("Stand des Blatts") && l.prompt.contains("run_agents"));
        let mut st = old(5);
        st.agents.iter_mut().find(|a| a.id == 7).expect("Leiter").prompt = "Eigene Anweisung mit delegate".into();
        st.migrate();
        assert_eq!(st.get(7).expect("Leiter").prompt, "Eigene Anweisung mit delegate");
    }

    #[test]
    fn migrate_v10_gives_drawer_and_lead_the_new_way_of_working_unless_changed() {
        let mut st = old(10);
        st.agents.iter_mut().find(|a| a.id == 1).unwrap().prompt = ZEICHNER_V10.into();
        st.agents.iter_mut().find(|a| a.id == 7).unwrap().prompt = "Meine eigene Anweisung".into();
        st.migrate();
        assert_eq!(st.version, 12);
        let z = st.get(1).unwrap();
        assert!(z.prompt.contains("Blattaufbau") && z.prompt.contains("build_typicals") && !z.prompt.contains("check_standard"), "{}", z.prompt);
        assert_eq!(st.get(7).unwrap().prompt, "Meine eigene Anweisung", "eine geänderte Anweisung bleibt");
        // die Vorgabe des Leiters liest nicht mehr zuerst das ganze Blatt
        assert!(!LEAD_PROMPT.contains("Lies get_page") && LEAD_PROMPT.contains("je Blatt einen Unterauftrag") && LEAD_PROMPT.contains("match_style"));
        // ein unveränderter Leiter wird der Hauptagent: starke Klasse, darf nummerieren
        let mut st = old(11);
        let l = st.agents.iter_mut().find(|a| a.id == 7).unwrap();
        (l.tier, l.effort, l.perms.tag, l.prompt) = (Some(Tier::Balanced), "medium".into(), false, LEAD_V11.into());
        st.migrate();
        let l = st.get(7).unwrap();
        assert_eq!((l.tier, l.effort.as_str(), l.perms.tag, l.prompt.as_str()), (Some(Tier::Strong), "high", true, LEAD_PROMPT));
    }

    #[test]
    fn migrate_v2_models_to_classes() {
        let mut st = old(2);
        st.agents[0].tier = None;
        st.agents[0].model = "claude-haiku-5-5".into();
        st.agents[1].model = "claude-opus-5-5".into();
        st.agents[2].model = "claude-sonnet-5-5".into();
        st.agents[3].model = "claude-fable-5-2".into();
        st.migrate();
        assert_eq!(st.version, 12);
        let a = |id| st.get(id).expect("Agent");
        assert_eq!((a(1).tier, a(1).model.as_str()), (Some(Tier::Fast), ""));
        assert_eq!(a(2).tier, Some(Tier::Strong));
        assert_eq!(a(3).tier, Some(Tier::Balanced));
        assert_eq!((a(4).provider.as_str(), a(4).model.as_str()), ("anthropic", "claude-fable-5-2"));
    }

    #[test]
    fn migrate_v3_adds_the_standard_agent_and_updates_only_the_untouched_drawer() {
        // saved before version 4: old drawer instruction, no standard agent
        let mut st = old(3);
        st.agents.retain(|a| a.id != 6);
        st.next_id = 6;
        st.agents[0].prompt = ZEICHNER_V3.into();
        st.migrate();
        assert_eq!(st.version, 12);
        assert!(st.get(1).expect("Zeichner").prompt.contains("place_field_feeder"));
        let a = st.get(6).expect("Standard agent added");
        assert_eq!((a.name.as_str(), a.perms.draw, a.tier), ("Standard", true, Some(Tier::Fast)));
        assert!(a.prompt.contains("check_standard") && a.prompt.contains("fix_standard"));
        // nach dem Leiter (7) die Zentrale (8)
        assert_eq!(st.next_id, 9);
        assert!(st.get(8).expect("Zentrale").perms.dispatch);
        let l = st.get(7).expect("Leiter agent added");
        assert_eq!((l.name.as_str(), l.perms.draw, l.tier), ("Leiter", true, Some(Tier::Strong)));
        assert!(l.prompt.contains("make_plan") && l.prompt.contains("run_agents") && l.prompt.contains("frage einmal gezielt nach") && l.perms.delegate);
        // an instruction the user changed stays
        let mut st = old(3);
        st.agents[0].prompt = "Meine eigene Anweisung".into();
        st.migrate();
        assert_eq!(st.get(1).expect("Zeichner").prompt, "Meine eigene Anweisung");
        assert_eq!(st.agents.iter().filter(|a| a.id == 6).count(), 1, "no second standard agent");
    }
}
