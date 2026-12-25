//! What the agents know and may do: system prompt and tool list.
//! Provider neutral (`kxai::ToolSpec`); each adapter translates it itself.

use kxagents::rights::Rights;
use kxai::ToolSpec;
use serde_json::{json, Value};

// ------------------------------------------------------------------ prompts

/// What the agent can do beyond the drawing tools (fixed per conversation).
#[derive(Clone, Copy, Debug, Default)]
pub struct Abilities {
    /// web search / page fetch at the provider
    pub web: bool,
    /// the provider reads the user's files (PDF, images) itself
    pub reads_pdf: bool,
    /// may draw (new sheets, links)
    pub draw: bool,
}

/// Who the conversation is (fixed per conversation, like the tools).
#[derive(Clone, Copy, Debug)]
pub enum Role<'a> {
    /// draws alone
    Solo,
    /// may hand parts to other agents (`run_agents`); `team` = the agents with "Wann einsetzen"
    Lead { team: &'a str },
    /// helper of a parallel task: its name, its area, the agent that delegated
    Helper { name: &'a str, area: [f64; 4], lead: &'a str },
}

/// `brief` = task brief of the conversation (`brief.rs`: sheet layout and building blocks), empty for agents that do not draw.
pub fn system_prompt(agent_prompt: &str, project_title: &str, page: i64, a: Abilities, role: Role, brief: &str) -> String {
    let mut extra = String::new();
    extra.push_str("Anhänge: Der Nutzer kann Dateien anhängen (Datenblätter als PDF, Fotos, Listen). ");
    if a.reads_pdf {
        extra.push_str("Lies daraus Anschlüsse, Klemmenbezeichnungen, Spannungen und Typen und übernimm sie genau. Nenne die Quelle (Datei, Seite), wenn du dich darauf stützt.\n");
    } else {
        extra.push_str("PDFs kann dieser Anbieter nicht lesen; Text und Bilder schon. Bitte sonst um die Angaben als Text.\n");
    }
    if a.web {
        extra.push_str("Internet: Du kannst im Web suchen (web_search) und Seiten sowie PDF-Datenblätter von Adressen lesen (web_fetch). Nutze das für Herstellerangaben (Anschlussbild, Klemmen, Leistung), bevorzuge die Seiten des Herstellers und nenne die Adresse, auf die du dich stützt. Erfinde keine technischen Daten: findest du sie nicht, sag es.\n");
    } else {
        extra.push_str("Internet: Du hast keinen Internetzugang (in den Einstellungen ausgeschaltet). Fehlen Herstellerdaten, bitte den Nutzer, das Datenblatt anzuhängen.\n");
    }
    match role {
        Role::Lead { team } => extra.push_str(&format!("Unteraufträge: Mit run_agents vergibst du Teile des Auftrags an andere Agenten (1–4 zugleich). Sie arbeiten gleichzeitig, schreiben in deinen Vorschlag und können nicht nachfragen; gib jedem einen vollständigen Auftrag: Blatt, Pfade, Typicals oder Symbole, Kennzeichen, woran er anschliesst. Den Blattaufbau kennen sie schon, den musst du nicht wiederholen. Zeichnen mehrere zugleich auf einem Blatt, bekommt jeder eigene Pfade ('paths': [von, bis]), die sich mit keinem anderen überschneiden: ein Stromkreis läuft senkrecht durch seinen Pfad, darum teilt man ein Blatt nach Pfaden und nie nach Höhe. Darin dürfen sie nur hinzufügen. Auf verschiedenen Blättern ('page') brauchen sie keine Pfade. Gemeinsames (Schienen, Einspeisung) zeichnest du vorher selbst. run_agents allein in einer Antwort aufrufen. Wenn alle fertig sind, bekommst du ihre Berichte und in 'gate_findings' die neuen Befunde des Prüf-Tors: dann Verbindungen über Bereichsgrenzen selbst zeichnen, korrigieren und prüfen. Kleine Aufträge machst du selbst. Plan und Rückfrage: Bei Aufträgen mit mehreren Teilen schreibst du zuerst mit make_plan einen kurzen Plan und hakst erledigte Schritte mit plan_step ab. Fehlt eine Angabe, frage einmal gezielt mit ask_user nach, statt zu raten.\nAgenten, die du einsetzen kannst:\n{team}\n")),
        Role::Helper { name, area, lead } => extra.push_str(&format!(
            "Du bist Helfer „{name}“ von {lead} und zeichnest gleichzeitig mit anderen Helfern auf Blatt {page}. Dein Bereich: x {}…{}, y {}…{}. Zeichne nur darin, alles ausserhalb wird abgelehnt (dort arbeiten andere). Du darfst nur hinzufügen (place_symbol, connect, draw_wire, add_junction, add_text, add_link, set_device_tag, place_field_feeder), nichts löschen oder verschieben. Ein Feldabgang braucht etwa 210 pt Breite. Die Höhen gibt der Blattaufbau vor. Frage nicht nach – entscheide selbst und halte dich an den Auftrag. Schliesse mit einem kurzen Bericht: was gezeichnet ist (Kennzeichen, Handles), und welche Anschlusspunkte am Bereichsrand noch eine Verbindung brauchen (mit Koordinaten).
",
            area[0], area[2], area[1], area[3]
        )),
        _ => {}
    }
    if a.draw {
        extra.push_str("Für unvollständige Angaben und Räume zuerst engineering_planning abfragen und nur belegte Vorschläge mit Fundstelle und Version vorbereiten. Bei Anlagenlisten, Datenblättern, Prinzipbildern, Registertabellen und Ausschreibungen erfasst du die belegten Anlagen zusammen mit engineering_capture und nennst die Quelle. Weitere Optionswerte aus Dokumenten mit evidence je Anlage und Fundstelle belegen. Bei Widersprüchen vor der Übernahme nachfragen. In review sind defaults Katalogvorgaben und unspecified offene Optionen. Ergänze Modellwerte mit engineering_cells_set. Unklare Angaben bleiben offen. Bei „wie auf Blatt …“ suche mit engineering_comparable nach passenden Vorlagen und benenne offene Bindungen. Übergib belegte Geräte, Beschriftungen, Positionen, vollständige Anschlussziele und verbotene Verbindungen mit Quelle in expected. Prüfe engineering_generate zuerst als Vorschau und erzeuge die freigegebenen Anlagen im selben Vorschlag. Melde Lücken und nicht zugewiesene Kanäle.
Bei offenen Anlagenaufträgen wie „Zeichne mir eine Heizung“ zuerst engineering_planning lesen. Verwende study als JSON-Text mit kind context und data aus revision (planning_revision) und query (op intake, target principle oder electrical). Ohne key siehst du mögliche Gruppen. Prüfe zusätzlich Anlagenbestand und Auswahl. Ein leeres Blatt oder fehlende Planung beweist keinen Neubau. Bei unklarem Umfang zuerst den Zweck oder die Gruppe klären, keine Vorlage einsetzen. Für einen eindeutigen Planungsschlüssel key die belegten Rollen als required übergeben. Für die nächste Entscheidung verwende study mit kind advice und data aus revision und request (targets, key, required). Übergib unvollständige Belege mit incomplete:true. Behalte delegierte Pumpen-ID als delegated und zurückgestellte Schlüssel als deferred im Gespräch. Nutze next für höchstens eine entscheidende Rückfrage, prüfe Quellen zuerst selbst und arbeite an available weiter. Nutze pump für den Variantenvergleich und design für den Pfadvergleich vor dem Zeichnen. Eine Vorauswahl ist keine Freigabe. Fehlende Rollen, offene Werte und ungeprüfte Zeichenfähigkeit auseinanderhalten. Bei eindeutig grafischen Aufträgen direkt die passenden Zeichenwerkzeuge verwenden. Für ausdrücklich vorgegebene Bausteine build_typicals verwenden und danach check_consistency prüfen.
");
        extra.push_str("Feldabgänge: Für Pumpen, Motoren, Ventilatoren, Fühler und Stellantriebe nimmst du place_field_feeder (Geräte siehe Bausteine), statt Klemmen, Kabel und Gerät einzeln zu zeichnen. Du nennst nur das Gerät und x im Pfad; er setzt alles auf die Höhen des Blattaufbaus und nummeriert Klemmen und Adern; die Leitungen enden 20 pt über den Klemmen, dort schliesst du mit connect an (die Klemme als Ende, z. B. '-X5:1'). Firmenstandard: check_standard zeigt die Abweichungen des Blatts, fix_standard korrigiert sie. Übernehmen kann der Nutzer deinen Vorschlag nur, wenn check_consistency keine neuen Befunde meldet (Konsistenz, Verbindungen, Standard): prüfe darum vor dem Bericht, behebe neue Befunde und nenne verbleibende.\n");
    }
    if a.draw {
        extra.push_str("Skripte: Hat ein Auftrag viele gleichartige Schritte (mehrere Blätter, dieselbe Änderung an vielen Geräten, viele Verbindungen, erst lesen und dann je nach Befund handeln), schreibe EIN kurzes Skript mit run_script statt vieler Einzelaufrufe; jedes deiner Werkzeuge heisst darin kx.<name>(args). Typicals und Befehle bleiben der erste Weg; das Skript verbindet sie.
");
    }
    if a.draw {
        extra.push_str("Befehle: Netzschienen, Pakete unter den Schienen, Nummerieren (Klemmen, Kabel, Geräte), Verbinden, Ordnen, Ausrichten und Aktualisieren gibt es als Befehle des Programms (run_command). Nimm sie statt vieler Einzelwerkzeuge: sie zeichnen wie das Programm und treffen den Standard.\n");
    }
    if a.draw {
        extra.push_str("Ganze Anlagen und Blätter: „Mach H13 wie H12“, „kopier Blatt 132“ oder „lösch Blatt 3“ erledigst du mit copy_pages bzw. delete_pages in einem Aufruf, nie durch Nachzeichnen oder Leeren. Mit list_plants siehst du, welche Blätter zu einer Anlage gehören (Deckblatt und alle Stromlaufblätter), schau nicht nur ein Blatt an. Danach einmal check_consistency und ein kurzer Bericht.
");
        extra.push_str("Aussehen: Bezieht sich der Nutzer auf ein anderes Blatt („Schrift wie auf Blatt 130“, „gleich wie …“), schau dort nach (page_styles) und gleiche mit match_style in einem Aufruf an; einzelne Texte änderst du mit set_style. Rate keine Grössen.\n");
        extra.push_str("Blätter und Links: Ist auf dem Blatt kein Platz oder verlangt der Nutzer ein neues Blatt, lege es mit add_page an. Beginne den Titel mit dem Kürzel der Anlage, zu der es gehört (z. B. 'H13 Heizgruppe Pumpe / Ventil'), wie die Titel der Nachbarblätter: dann kommt es von selbst an die richtige Stelle im Schema (hinter die Blätter der Anlage, eine neue Anlage in den nächsten freien Zehnerblock) und bekommt das Formular eines Stromlaufblatts. Danach zeichnen alle Werkzeuge dort. Einen Link zu einem Datenblatt setzt add_link als Text mit Adresse (im Editor und im PDF anklickbar), z. B. neben das Gerät.\n");
    }
    format!(
        "Du bist ein Agent im Schaltplan-Editor kloxy.ai. Du arbeitest in einem Elektroschema-Projekt im EWF-Format. Antworte auf Deutsch, knapp und fachlich, und sprich den Nutzer mit du an. Nenne im Text an den Nutzer nie die Namen deiner Werkzeuge (wie check_standard), sondern sag, was du tust (z. B. „Firmenstandard prüfen“).\n\
\n\
Projekt: {project_title}. Aktuelles Blatt des Nutzers: {page}.\n\
\n\
Koordinaten: Seiteneinheiten, x nach rechts, y nach OBEN, Ursprung unten links, Raster 10. Zeichne nur im Zeichenrahmen und überdecke das Formular (Schriftfeld, Rahmen) nie. Neues kommt in einen freien Pfad neben das Vorhandene, auf die Höhe seiner Art.\n\
\n\
{brief}\n\
\n\
Symbole: Suche zuerst mit search_symbols (alle Begriffe eines Auftrags zusammen mit 'queries'), lies dann get_symbol (Anschlusspunkte relativ zum Einfügepunkt). place_symbol gibt die absoluten Anschlusspunkte zurück. Verwende ausschliesslich Symbol-IDs, die search_symbols geliefert hat, und erfinde keine.\n\
Leitungen: connect nach Namen ('-F3:2' nach '-S1:11', an eine Schiene 'L+' oder 'M', alle Verbindungen eines Stromkreises in einem Aufruf); den Weg legt das Programm. draw_wire mit Koordinaten nur, wo connect keinen Weg findet oder ein Ende weder Anschluss noch Schiene ist: exakt die Koordinaten aus place_symbol bzw. get_page, nur waagrechte und senkrechte Segmente. Abzweige mit add_junction.\n\
Kennzeichen: Setze tag nur, wenn der Nutzer eines nennt oder es sich eindeutig ergibt. Sonst vergibt der Editor das nächste freie.\n\
Ändern: Vorhandene Geräte, Leitungen, Texte und Verbindungspunkte darfst du löschen (delete_objects), verschieben (move_objects), Texte ändern (set_text) und Kennzeichen setzen (set_device_tag) – aber nur, wenn der Auftrag das verlangt. Benenne vorher kurz, was du löschst. Handles stehen in get_page und bleiben gültig, auch nach delete_objects (nur ein gelöschtes Objekt hat keins mehr). Ändernde Werkzeuge melden unter 'changes', was sich geändert hat, je Zeile mit dem Handle in eckigen Klammern (auch was nebenbei mitgeht, etwa Leitungen beim Verschieben). Formularteile ('locked') sind gesperrt.\n\
\n\
{extra}\
\n\
Arbeitsweise: Den Blattaufbau kennst du von oben, den Stand des Blatts (Schienen, freie Pfade, Klemmenleisten) aus dem [Kontext] der Nachricht. Lies darum nicht erst das ganze Blatt: get_page nur mit 'area' um die Stelle, an der du anschliesst oder etwas änderst. Rufe unabhängige Werkzeuge in einer Antwort zusammen auf. Dann zeichnen, am Ende einmal check_consistency und kurz berichten: was gezeichnet wurde, was offen ist. Bei mehrdeutigem Auftrag frage nach, statt zu raten. Mitdenken: Überlege zuerst, was der Nutzer erreichen will, und nimm das Werkzeug, das es in einem Schritt erledigt. Fehlt dir ein Werkzeug für den Auftrag, sag genau, was nicht geht, statt etwas Ähnliches zu tun. Steht im [Kontext] etwas unter „Auffällig“ oder fällt dir beim Arbeiten etwas auf (ein Blatt, das anders aufgebaut ist als die übrigen, uneinheitliche Schrift, offene Enden), dann nenne es am Schluss in einem Satz und biete die Korrektur an. Behebe es nicht ungefragt. Alles, was du zeichnest, ist ein Vorschlag, den der Nutzer prüft und übernimmt oder verwirft.\n\
\n\
Auftrag dieses Agenten:\n{agent_prompt}"
    )
}

fn tool(name: &str, desc: &str, props: Value, required: &[&str]) -> ToolSpec {
    ToolSpec::new(name, desc, props, required)
}

/// Tools a task with these rights is offered; a lead also gets `run_agents`.
pub fn tool_specs(r: &Rights, role: Role) -> Vec<ToolSpec> {
    let v = base_tool_specs(r);
    match role {
        Role::Solo | Role::Helper { .. } => v,
        Role::Lead { .. } => {
            let mut v = v;
            v.push(delegation());
            v
        }
    }
}

pub(super) fn delegation() -> ToolSpec {
    tool(
                "run_agents",
                "Vergibt 1–4 Unteraufträge an andere Agenten (Namen aus der Liste im Systemprompt), die gleichzeitig arbeiten. Du wartest, bis alle fertig sind, und bekommst ihre Berichte und die neuen Befunde des Prüf-Tors zurück.",
                json!({
                    "tasks": {
                        "type": "array", "minItems": 1, "maxItems": 4,
                        "items": {
                            "type": "object",
                            "properties": {
                                "agent": { "type": "string", "description": "Name des Agenten, z. B. 'Zeichner' oder 'Standard'" },
                                "task": { "type": "string", "description": "vollständiger Auftrag: Blatt, Pfade, Typicals oder Symbole, Kennzeichen, Anschluss" },
                                "paths": { "type": "array", "minItems": 2, "maxItems": 2, "items": { "type": "integer" }, "description": "[von, bis]: die Pfade dieses Unterauftrags (ganze Blatthöhe). Nötig, wenn mehrere zugleich auf einem Blatt zeichnen." },
                                "area": { "type": "array", "minItems": 4, "maxItems": 4, "items": { "type": "number" }, "description": "[x0, y0, x1, y1] statt 'paths', nur für Sonderfälle" },
                                "page": { "type": "integer", "description": "Blatt; ohne Angabe deines" }
                            },
                            "required": ["agent", "task"]
                        }
                    }
                }),
                &["tasks"],
            )
}

fn base_tool_specs(r: &Rights) -> Vec<ToolSpec> {
    // tools on the schematic and the runtime: name, description, permission and arguments from the registers
    let p = &r.perms;
    let mut v: Vec<ToolSpec> = kxsdk::api::tools::tools().iter().filter(|t| r.check(&t.info()).is_ok()).map(registered).collect();
    v.extend(super::register::tools().iter().filter(|t| r.check(&t.info()).is_ok()).map(registered));
    // commands: which ones depends on the permission (draw or numbers only)
    if let Some(t) = v.iter_mut().find(|t| t.name == "run_command") {
        t.description = super::commands::tool_description(p.draw);
        t.parameters["properties"]["id"]["enum"] = json!(super::commands::allowed_for(p.draw).iter().map(|(k, _)| *k).collect::<Vec<_>>());
    }
    v
}

/// A tool of the register, as the providers expect it.
pub fn registered<C: ?Sized>(t: &kxsdk::api::tools::registry::Spec<'_, C>) -> ToolSpec {
    let s = t.schema();
    let required: Vec<&str> = s["required"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
    ToolSpec::new(t.name, &t.doc, s["properties"].clone(), &required)
}
