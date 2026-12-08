//! Was die Agenten wissen und dürfen: Systemprompt und Werkzeugliste.
//! Anbieterneutral (`msai::ToolSpec`); jeder Adapter übersetzt sie selbst.

use super::agents::Perms;
use msai::ToolSpec;
use serde_json::{json, Value};

// ------------------------------------------------------------------ prompts

/// What the agent can do beyond the drawing tools (fixed per conversation).
#[derive(Clone, Copy, Debug, Default)]
pub struct Abilities {
    /// Websuche / Seitenabruf beim Anbieter
    pub web: bool,
    /// Dateien des Nutzers (PDF, Bilder) liest der Anbieter selbst
    pub reads_pdf: bool,
    /// darf zeichnen (neue Blätter, Links)
    pub draw: bool,
}

/// Who the conversation is (fixed per conversation, like the tools).
#[derive(Clone, Copy, Debug)]
pub enum Role<'a> {
    /// draws alone
    Solo,
    /// may hand parts to other agents (`run_agents`, K3); `team` = the agents with „Wann einsetzen“
    Lead { team: &'a str },
    /// helper of a parallel task: its name, its area, the agent that delegated
    Helper { name: &'a str, area: [f64; 4], lead: &'a str },
}

/// `brief` = Auftragsmappe des Gesprächs (`brief.rs`: Blattaufbau und Bausteine), leer für Agenten, die nicht zeichnen.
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
            "Du bist Helfer „{name}“ von {lead} und zeichnest gleichzeitig mit anderen Helfern auf Blatt {page}. Dein Bereich: x {}…{}, y {}…{}. Zeichne nur darin, alles ausserhalb wird abgelehnt (dort arbeiten andere). Du darfst nur hinzufügen (place_symbol, draw_wire, add_junction, add_text, add_link, set_device_tag, place_field_feeder), nichts löschen oder verschieben. Ein Feldabgang braucht etwa 210 pt Breite. Die Höhen gibt der Blattaufbau vor. Frage nicht nach – entscheide selbst und halte dich an den Auftrag. Schliesse mit einem kurzen Bericht: was gezeichnet ist (Kennzeichen, Handles), und welche Anschlusspunkte am Bereichsrand noch eine Verbindung brauchen (mit Koordinaten).
",
            area[0], area[2], area[1], area[3]
        )),
        _ => {}
    }
    if a.draw {
        extra.push_str("Typicals zuerst: Ganze Gruppen und Anlagen (Pumpen, Motoren, Heizungen, Fühler, Stellantriebe) zeichnest du mit build_typicals in einem einzigen Aufruf, auf Wunsch auf einem neuen Blatt. Danach einmal check_consistency und ein kurzer Bericht, das ist alles. Einzelne Symbole und Leitungen nur für das, was kein Typical abdeckt. Lies Blätter nicht vorher ganz, wenn build_typicals den Platz selbst findet.
");
        extra.push_str("Feldabgänge: Für Pumpen, Motoren, Ventilatoren, Fühler und Stellantriebe nimmst du place_field_feeder (Geräte siehe Bausteine), statt Klemmen, Kabel und Gerät einzeln zu zeichnen. Du nennst nur das Gerät und x im Pfad; er setzt alles auf die Höhen des Blattaufbaus und nummeriert Klemmen und Adern; die Leitungen enden 20 pt über den Klemmen, dort schliesst du mit draw_wire an. Firmenstandard: check_standard zeigt die Abweichungen des Blatts, fix_standard korrigiert sie. Übernehmen kann der Nutzer deinen Vorschlag nur, wenn check_consistency keine neuen Befunde meldet (Konsistenz, Verbindungen, Standard): prüfe darum vor dem Bericht, behebe neue Befunde und nenne verbleibende.\n");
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
Symbole: Suche zuerst mit search_symbols, lies dann get_symbol (Anschlusspunkte relativ zum Einfügepunkt). place_symbol gibt die absoluten Anschlusspunkte zurück. Verwende ausschliesslich Symbol-IDs, die search_symbols geliefert hat, und erfinde keine.\n\
Leitungen: draw_wire von Anschlusspunkt zu Anschlusspunkt, mit exakt den Koordinaten aus place_symbol bzw. get_page, nur waagrechte und senkrechte Segmente. Abzweige mit add_junction.\n\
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

/// Tools the agent may use, by permission and role.
pub fn tool_specs(p: &Perms, role: Role) -> Vec<ToolSpec> {
    let v = base_tool_specs(p);
    match role {
        Role::Solo => v,
        Role::Helper { .. } => v.into_iter().filter(|t| super::parallel::HELPER_TOOLS.contains(&t.name.as_str())).collect(),
        Role::Lead { .. } => {
            let mut v = v;
            v.push(tool(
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
            ));
            v
        }
    }
}

fn base_tool_specs(p: &Perms) -> Vec<ToolSpec> {
    let mut v = Vec::new();
    // Ablauf (K2): Rückfrage und Plan haben alle Agenten, auch die, die nur lesen
    v.push(tool(
        "ask_user",
        "Fragt den Nutzer, wenn eine Angabe fehlt, die du weder aus dem Blatt, dem Firmenstandard noch einem Datenblatt ableiten kannst. Der Nutzer sieht die Frage als Karte mit Knöpfen; die Antwort kommt als Ergebnis zurück. Eine Frage zugleich, kurz und gezielt, mit 2–4 Antworten zur Auswahl, wenn es sie gibt.",
        json!({
            "question": { "type": "string" },
            "options": { "type": "array", "items": { "type": "string" }, "maxItems": 6, "description": "mögliche Antworten, z. B. ['1~', '3~']" },
            "multi": { "type": "boolean", "description": "mehrere Antworten erlaubt" }
        }),
        &["question"],
    ));
    v.push(tool(
        "make_plan",
        "Schreibt zu Beginn eines Auftrags mit mehreren Teilen einen kurzen Plan (2 bis 10 Schritte, jeder mit seinem Ergebnis und dem Blatt). Er steht angeheftet über dem Gespräch. Im Modus Planen, und wenn er mehrere Blätter betrifft, geht er erst zur Freigabe an den Nutzer; das Ergebnis sagt, ob er freigegeben ist. Ändert nichts am Blatt. Danach mit plan_step abhaken.",
        json!({ "steps": { "type": "array", "minItems": 2, "maxItems": 10, "items": { "type": "object", "properties": { "text": { "type": "string", "description": "z. B. 'Vorlaufpumpe 1~ als Abgang bei x=400 setzen'" }, "page": { "type": "integer", "description": "Blatt des Schritts" } }, "required": ["text"] } } }),
        &["steps"],
    ));
    v.push(tool(
        "plan_step",
        "Hakt einen Schritt des Plans ab (Nummer ab 1) oder öffnet ihn wieder (status 'offen').",
        json!({ "step": { "type": "integer" }, "status": { "type": "string", "enum": ["erledigt", "offen"] } }),
        &["step"],
    ));
    if p.read {
        v.push(tool("list_pages", "Listet alle Blätter des Projekts (Nummer und Titel).", json!({}), &[]));
        v.push(tool(
            "get_page",
            "Liefert den Inhalt eines Blatts: Papier, Zeichenrahmen ('frame'), gesperrte Formularteile ('locked'), Geräte mit Handle, Kennzeichen, Rahmen und Anschlusspunkten, Leitungen und Texte. Jede Leitung nennt unter 'ends', woran ihr Leiter an beiden Enden hängt ('-K1:13', 'Punkt', 'Durchgang', 'Stoss'); 'frei' oder 'auf Leitung ohne Punkt' heisst: dort ist nichts verbunden. Ohne page das Blatt des Nutzers. Ein volles Blatt ist gross: lies zuerst mit overview=true (Geräte ohne Anschlüsse, Leitungen und Texte nur gezählt) und dann mit 'area' nur den Bereich, in dem du arbeitest.",
            json!({
                "page": { "type": "integer", "description": "Blattnummer" },
                "area": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4, "description": "Nur dieser Bereich [x0, y0, x1, y1]: Geräte, Leitungen, Punkte und Texte, die ihn berühren" },
                "overview": { "type": "boolean", "description": "Übersicht: Geräte mit Kennzeichen und Rahmen, ohne Einzelheiten" }
            }),
            &[],
        ));
        v.push(tool(
            "search_symbols",
            "Sucht Symbole nach Name, Kennung, Art oder Fachbegriff (z. B. 'motor', 'pumpe', 'ls', 'schütz', 'ETM005', '-M' für den Kennbuchstaben). Liefert bis zu 20 Treffer mit Fachgruppe; Symbole der eigenen Bibliotheken ('own': true) und der Blattart stehen vorne und gehen vor. Hat ein Symbol Varianten (Schütz -10/-01/-11, LS 1L/3L), steht die Familie einmal da, mit 'family' und 'variants' (Kennung und Name je Variante): wähle die passende Kennung daraus.",
            json!({ "query": { "type": "string" } }),
            &["query"],
        ));
        v.push(tool("get_symbol", "Liefert Details eines Symbols: Name, Art, Rahmen und Anschlusspunkte relativ zum Einfügepunkt.", json!({ "symbol_id": { "type": "string" } }), &["symbol_id"]));
        v.push(tool(
            "check_consistency",
            "Prüft, ob dein Vorschlag übernommen werden darf: Konsistenz (Geräte gegen die Projektdatenbank), Verbindungen und Firmenstandard, einschliesslich deiner ungespeicherten Änderungen. Liefert die neuen Befunde seit Beginn des Vorschlags. Übernehmen ist nur ohne neue Befunde möglich.",
            json!({}),
            &[],
        ));
        v.push(tool(
            "list_field_devices",
            "Listet die Feldgeräte, für die place_field_feeder einen Abgang setzen kann (Pumpe, Motor, Ventilator, Fühler, Stellantrieb): Name, Anschlüsse mit Abstand von der linken Ader und die Abstände der Bänder unter der Klemmenlinie.",
            json!({}),
            &[],
        ));
        v.push(tool(
            "page_styles",
            "Wie ein Blatt aussieht: je Textart (Kennzeichen, Typ, Bezeichnung, Anschlüsse, freier Text …) die übliche Schriftgrösse, fett und Schriftart, was davon abweicht, und die Strichstärke der Leitungen. Nimm das, wenn der Nutzer sich auf das Aussehen eines Blatts bezieht („wie auf Blatt 130“) oder nach Schriftgrössen fragt.",
            json!({ "page": { "type": "integer", "description": "Blattnummer; ohne Angabe das Blatt des Auftrags" } }),
            &[],
        ));
        v.push(tool(
            "check_standard",
            "Prüft ein Blatt gegen den Firmenstandard (Textgrössen, Leitungsstärke, Raster, Klemmen auf einer Linie, Kabel unter der Klemmenlinie, Symbolstil). Liefert je Abweichung Regel, Text, Handles und ob fix_standard sie korrigieren kann.",
            json!({ "page": { "type": "integer", "description": "Blattnummer; ohne Angabe das Blatt des Nutzers" } }),
            &[],
        ));
    }
    if p.draw {
        v.push(tool(
            "place_symbol",
            "Platziert ein Symbol auf dem Blatt des Auftrags (Vorschlag), im Raster des Blatts. Klemmen, Kabel, Feldgeräte, Schutz, Schütze und SPS-Kanäle kommen dabei auf die Höhe ihrer Art nach dem Blattaufbau, auch wenn du ein anderes y nennst ('moved' im Ergebnis sagt es). Gibt Handle, Kennzeichen, Rahmen und die absoluten Anschlusspunkte zurück: schliesse immer dort an.",
            json!({
                "symbol_id": { "type": "string" },
                "x": { "type": "number", "description": "x im Pfad des Stromkreises" },
                "y": { "type": "number", "description": "Höhe nach dem Blattaufbau; für Arten ohne feste Höhe (Kontakte, Kästen) frei" },
                "tag": { "type": "string", "description": "Kennzeichen, z. B. K2. Weglassen für automatische Vergabe." },
                "free": { "type": "boolean", "description": "true = genau auf y setzen, neben dem Blattaufbau. Nur wenn der Auftrag diese Lage ausdrücklich verlangt." }
            }),
            &["symbol_id", "x", "y"],
        ));
        v.push(tool(
            "draw_wire",
            "Zeichnet eine Leitung als Linienzug durch die Punkte. Nur waagrechte oder senkrechte Segmente. Enden müssen exakt auf Anschlusspunkten liegen.",
            json!({ "points": { "type": "array", "minItems": 2, "items": { "type": "array", "minItems": 2, "maxItems": 2, "items": { "type": "number" } } } }),
            &["points"],
        ));
        v.push(tool("add_junction", "Setzt einen Verbindungspunkt (Abzweig) auf eine Leitung.", json!({ "x": { "type": "number" }, "y": { "type": "number" } }), &["x", "y"]));
        v.push(tool(
            "add_text",
            "Setzt einen freien Text.",
            json!({ "x": { "type": "number" }, "y": { "type": "number" }, "text": { "type": "string" }, "size": { "type": "number", "description": "Schriftgrösse, Standard 10" } }),
            &["x", "y", "text"],
        ));
    }
    if p.draw {
        v.push(tool(
            "place_field_feeder",
            "Setzt einen Feldabgang in einem Zug: Leitungen, Klemmen (setzen die Leiste des Blatts fort, nummeriert), Kabel (Adern 1…n) und das Feldgerät, übereinander auf den Höhen des Blattaufbaus (Klemmenlinie, Kabel, Feldgerät). Du nennst nur Gerät und x. Die Leitungen enden 20 pt über den Klemmen (stub_top_y): schliesse sie dort mit draw_wire an. Bevorzuge dies gegenüber einzelnen place_symbol-Aufrufen für Klemmen, Kabel und Gerät.",
            json!({
                "device": { "type": "string", "description": "Name eines Feldgeräts, z. B. 'Fühler PT100'" },
                "x": { "type": "number", "description": "x-Lage der linken Ader im Pfad (Raster 10 vom Blattnullpunkt)" },
                "y": { "type": "number", "description": "Weglassen: die Klemmenlinie des Blattaufbaus. Eine andere Höhe gilt nur mit free=true." },
                "free": { "type": "boolean", "description": "true = eigene Klemmenreihe auf y, wenn der Auftrag das ausdrücklich verlangt" }
            }),
            &["device", "x"],
        ));
        v.push(tool(
            "fix_standard",
            "Korrigiert die Abweichungen vom Firmenstandard auf dem Blatt des Nutzers (Texte, Leitungen, Raster, Klemmenlinie, Kabelbänder, Symbolstil) als Teil des Vorschlags. Mit rule nur eine Regel (z. B. 'Leitungen'). Ersetzte Symbole (Symbolstil) bekommen dabei neue Handles; die übrigen bleiben gültig.",
            json!({ "rule": { "type": "string", "description": "Texte, Leitungen, Raster, Klemmen, Feldabgänge oder Symbolstil; ohne Angabe alle" } }),
            &[],
        ));
    }
    if p.draw {
        let handles = json!({ "type": "array", "minItems": 1, "items": { "type": "integer" }, "description": "Handles aus get_page (Gerät, Leitung, Text, Verbindungspunkt)" });
        v.push(tool(
            "delete_objects",
            "Löscht Objekte des Blatts (Vorschlag): Geräte komplett mit Kennzeichen-Nachführung, Leitungen, Texte, Verbindungspunkte. Die Handles der übrigen Objekte bleiben gültig.",
            json!({ "handles": handles }),
            &["handles"],
        ));
        v.push(tool(
            "move_objects",
            "Verschiebt Objekte um dx/dy (auf Raster 10 gerundet). Angeschlossene Leitungen werden nachgezogen.",
            json!({ "handles": handles, "dx": { "type": "number" }, "dy": { "type": "number" } }),
            &["handles", "dx", "dy"],
        ));
        v.push(tool(
            "match_style",
            "Macht Blätter im Aussehen gleich wie ein Vorbild-Blatt, in EINEM Aufruf: Schriftgrösse, fett und Schriftart der Gerätetexte je Textart (Kennzeichen, Typ, Bezeichnung, Anschlüsse …) und die Strichstärke der Leitungen. Für „mach die Schrift wie auf Blatt 130“, „gleiche Schriftgrösse wie …“, „sieht anders aus als Blatt …“. Das Ergebnis nennt, was das Vorbild hat und was geändert wurde.",
            json!({
                "like_page": { "type": "integer", "description": "das Vorbild, z. B. 130" },
                "pages": { "type": "array", "items": { "type": "integer" }, "description": "Blätter, die angeglichen werden; ohne Angabe das Blatt des Auftrags" },
                "what": { "type": "array", "items": { "type": "string", "enum": ["texte", "leitungen"] }, "description": "ohne Angabe beides" }
            }),
            &["like_page"],
        ));
        v.push(tool(
            "set_style",
            "Ändert die Schrift einzelner Texte: freie Texte (Handle aus get_page 'texts') oder die Texte eines Geräts (Handle des Geräts; mit 'kind' nur eine Textart). Für ganze Blätter nimm match_style.",
            json!({
                "handles": handles,
                "size": { "type": "number", "description": "Schriftgrösse in pt" },
                "bold": { "type": "boolean" },
                "font": { "type": "string", "description": "Schriftart, z. B. Helvetica" },
                "kind": { "type": "string", "enum": ["sKen", "sTyp", "sBez", "sTx1", "sOrt", "sLge", "sAns"], "description": "nur diese Textart eines Geräts: sKen Kennzeichen, sTyp Typ, sBez Bezeichnung, sTx1 Text 1/AKS, sOrt Ort, sLge Lage/Verweis, sAns Anschlüsse" }
            }),
            &["handles"],
        ));
        v.push(tool("set_text", "Ändert einen freien Text (Handle aus get_page 'texts').", json!({ "handle": { "type": "integer" }, "text": { "type": "string" } }), &["handle", "text"]));
    }
    v.push(tool(
        "list_plants",
        "Listet die Anlagen des Projekts nach den Blatttiteln (z. B. H12 Gruppe FBH: Blätter 130, 131, 132). Eine Anlage umfasst alle Blätter, deren Titel mit ihrem Kürzel beginnt.",
        json!({}),
        &[],
    ));
    v.push(tool(
        "list_typicals",
        "Listet die Typicals (fertige Abgänge wie Pumpe 3~, Heizung 3~, Abgang 1~, und alle Feldgeräte wie Fühler PT100 oder Stellantriebe), die build_typicals setzen kann.",
        json!({}),
        &[],
    ));
    if p.draw {
        v.push(tool(
            "build_typicals",
            "Zeichnet eine ganze Gruppe in EINEM Aufruf: setzt die genannten Typicals von links nach rechts in freie Pfade (Schutz, Klemmen, Kabel, Geräte nach Firmenstandard, fehlende Schienen dazu), auf Wunsch zuerst ein neues Blatt. Nimm das für jede Anlage oder Gruppe (z. B. Heizgruppe: Pumpe 3~, Fühler PT100, Stellantrieb) statt einzelner Symbole. Was nicht mehr passt, steht in 'no_room'.",
            json!({
                "items": { "type": "array", "minItems": 1, "maxItems": 16, "items": { "type": "object", "properties": { "typical": { "type": "string", "description": "Name aus list_typicals, z. B. 'Pumpe 3~' oder 'Fühler PT100'" }, "label": { "type": "string", "description": "wofür, z. B. 'Vorlaufpumpe'" } }, "required": ["typical"] } },
                "new_page": { "type": "string", "description": "Titel eines neuen Blatts, auf das gezeichnet wird" },
                "page": { "type": "integer", "description": "bestehendes Blatt; ohne Angabe das des Auftrags" }
            }),
            &["items"],
        ));
        v.push(tool(
            "add_page",
            "Legt ein neues, leeres Blatt an (Vorschlag) – mit dem Formular (Rahmen, Schriftfeld) eines bestehenden Blatts. Danach arbeiten alle Zeichenwerkzeuge auf dem neuen Blatt. Liefert Nummer, Papier und Zeichenrahmen.",
            json!({
                "title": { "type": "string", "description": "Blatttitel, z. B. 'Klappenantriebe'" },
                "number": { "type": "integer", "description": "Blattnummer; weglassen = nächste freie nach like_page" },
                "like_page": { "type": "integer", "description": "Formular von diesem Blatt; Standard: Blatt des Nutzers" }
            }),
            &["title"],
        ));
        v.push(tool(
            "copy_pages",
            "Kopiert ganze Blätter in EINEM Aufruf (Vorschlag): eine ganze Anlage ('plant': 'H12', 'new_plant': 'H13') oder einzelne Blätter ('pages'). Alle Texte, AKS und Titel bekommen den neuen Namen, Kennzeichen folgen den neuen Blattnummern, Netzschienen werden verknüpft. Ziel: der nächste freie Zehnerblock oder 'start'. Nimm das für 'mach H13 gleich wie H12' statt nachzuzeichnen.",
            json!({
                "plant": { "type": "string", "description": "Kürzel der Anlage, deren Blätter kopiert werden, z. B. 'H12'" },
                "new_plant": { "type": "string", "description": "neues Kürzel, z. B. 'H13'" },
                "pages": { "type": "array", "items": { "type": "integer" }, "description": "einzelne Blätter (statt oder zusätzlich zu 'plant')" },
                "start": { "type": "integer", "description": "Nummer des ersten neuen Blatts; ohne Angabe der nächste freie Zehnerblock" },
                "replace": { "type": "array", "items": { "type": "object", "properties": { "from": { "type": "string" }, "to": { "type": "string" } }, "required": ["from", "to"] }, "description": "weitere Wörter ersetzen, z. B. Gruppe FBH → Gruppe Halle" }
            }),
            &[],
        ));
        v.push(tool(
            "delete_pages",
            "Löscht ganze Blätter mit allem darauf (Vorschlag; Verweise dorthin werden gelöst). Nur wenn der Auftrag das verlangt.",
            json!({ "pages": { "type": "array", "items": { "type": "integer" } } }),
            &["pages"],
        ));
        v.push(tool(
            "add_link",
            "Setzt einen Link als Text, z. B. auf ein Datenblatt. Im Editor (Doppelklick, Strg+Klick) und im PDF öffnet er die Adresse.",
            json!({
                "x": { "type": "number" },
                "y": { "type": "number" },
                "url": { "type": "string", "description": "vollständige Adresse mit https://" },
                "label": { "type": "string", "description": "Zeile über der Adresse, z. B. 'Datenblatt NV24A-MP-TPC'" },
                "size": { "type": "number", "description": "Schriftgrösse, Standard 8" }
            }),
            &["x", "y", "url"],
        ));
    }
    if p.read {
        v.push(tool(
            "list_symbol_libraries",
            "Listet die geladenen Symbolbibliotheken in der Reihenfolge des Nutzers: Name, Ordner, Zahl der Symbole, ob ausgeschaltet (off: nicht angeboten), wie viele Doppel ausgeblendet sind, Sektoren mit Gruppen (Code, Name, Zahl) und ob sie beschreibbar sind (Firmenbibliotheken ja, Grundbibliotheken nein). Für Fragen zu Bibliotheken und vor export_symbols oder import_symbols.",
            json!({}),
            &[],
        ));
    }
    let import_props = json!({
        "source": { "type": "string", "description": "ganzer Pfad zu einem Paket (.kloxysym), einem Bibliotheksordner (.ewl) oder einem Symbol (.ews); 'projekt' = die Symbole, die im offenen Projekt stecken (Kundenschema ohne Bibliothek)" },
        "library": { "type": "string", "description": "Ziel: Name einer beschreibbaren Bibliothek (z. B. 'Firma Elektro'), ein neuer Name (neue Bibliothek im Firmenordner, Kennungen bleiben) oder ein Ordner; leer = neue Bibliothek mit dem Namen der Quelle" },
        "group": { "type": "string", "description": "Gruppe im Ziel (1–3 Grossbuchstaben/Ziffern, z. B. 'IK'); leer = die Gruppen der Quelle" },
        "group_name": { "type": "string", "description": "Name einer neuen Gruppe, z. B. 'Import Kunde'" },
        "only": { "type": "array", "items": { "type": "string" }, "description": "nur diese Kennungen der Quelle" },
        "replace": { "type": "array", "items": { "type": "string" }, "description": "diese Kennungen im Ziel ersetzen. Nur, wenn der Nutzer das Ersetzen ausdrücklich verlangt." },
        "skip": { "type": "array", "items": { "type": "string" }, "description": "diese Kennungen nicht einlesen" }
    });
    if p.read {
        v.push(tool(
            "preview_symbol_import",
            "Zeigt, was import_symbols täte, ohne zu schreiben: je Symbol Kennung, Name, Art, ob die Kennung im Ziel besetzt oder das Symbol dort gleich ist, die Handlung und die Kennung im Ziel. Nimm das vor jedem Einlesen in eine bestehende Bibliothek.",
            import_props.clone(),
            &["source"],
        ));
    }
    if p.draw {
        v.push(tool(
            "import_symbols",
            "Liest Symbole in eine Bibliothek ein und schreibt sie gleich (kein Vorschlag im Blatt, nicht verwerfbar). Ohne Angabe bekommt ein Symbol mit besetzter Kennung die nächste freie Nummer ab 101, gleiche Symbole werden übersprungen, nichts wird ersetzt. Danach sind die Symbole in search_symbols und place_symbol da. Melde dem Nutzer, welche Symbole eine neue Nummer bekamen.",
            import_props,
            &["source"],
        ));
        v.push(tool(
            "export_symbols",
            "Gibt Symbole aus: eine ganze Bibliothek oder darin einen Sektor, eine Gruppe oder ein Symbol. 'to' auf .kloxysym = Paket (eine Datei zum Weitergeben, mit Anschlüssen und Prüfsummen), sonst ein Ordner, in den der .ewl-Bibliotheksordner kommt (den EWF so liest). Überschreibt nie.",
            json!({
                "library": { "type": "string", "description": "Name einer geladenen Bibliothek, z. B. 'Firma Elektro'" },
                "sector": { "type": "string", "description": "Sektor-Code, z. B. 'FE'" },
                "group": { "type": "string", "description": "Gruppen-Code, z. B. 'K'" },
                "symbol": { "type": "string", "description": "Kennung eines Symbols, z. B. 'FEK001'" },
                "to": { "type": "string", "description": "ganzer Pfad: Datei auf .kloxysym oder Ordner" }
            }),
            &["library", "to"],
        ));
    }
    if p.read {
        v.push(tool(
            "search_article_master",
            "Sucht im Artikelstamm der Firma (Katalog) und in den Artikeldaten der Hersteller nach Wörtern in Hersteller, Typ, Artikelnummer, Bezeichnung, Artikelgruppe, Lieferant, ETIM. Liefert je Artikel 'id', Herkunft, Preis mit Stand, Status. Leere Suche: alle (höchstens 40).",
            json!({ "query": { "type": "string", "description": "z. B. 'Siemens 3RT', 'Schütz', 'Belimo NV24'" } }),
            &[],
        ));
        v.push(tool(
            "read_list",
            "Liest die Listen des Projekts. Ohne 'kind': Listenarten, Listenblätter und ob deren Zeilen für alle Einträge reichen. Mit 'kind' (geraete, stueck, klemmen, kabel, eingabe, bauteile, anlagen): Kopf, welche Spalten sich ändern lassen ('editable' mit 'field') und die Zeilen mit 'syms' (die Geräte der Zeile) und Blatt. 'query' filtert nach Wörtern in den Zellen (höchstens 60 Zeilen).",
            json!({ "kind": { "type": "string" }, "query": { "type": "string", "description": "z. B. '-X1', 'Schütz', '3RT2015'" } }),
            &[],
        ));
        v.push(tool(
            "preview_price_list",
            "Liest eine Preisliste (Excel, CSV oder BMEcat .xml) und sagt, was ein Import täte, ohne zu schreiben: Tabellenblätter, Kopfzeile, je Spalte Titel, geratene Bedeutung und Beispielwerte, dazu je Zeile neu, geändert, unverändert oder übersprungen. Prüfe die Bedeutungen an den Beispielwerten (z. B. Netto- statt Bruttopreis, Artikelnummer des Lieferanten statt Typ) und gib sie mit 'columns' neu an, bis die Vorschau stimmt.",
            price_list_props(),
            &["file"],
        ));
    }
    if p.draw {
        let set = json!({
            "type": "object",
            "description": "Felder und neue Werte: maker, typ, article_no, name (Bezeichnung), group (Artikelgruppe), price (Zahl; setzt den Preisstand auf heute), price_date, supplier, etim, note, status (entwurf, freigegeben, abgekündigt)"
        });
        v.push(tool(
            "add_article",
            "Legt einen Artikel im Artikelstamm an (freigegeben) und schreibt ihn gleich (kein Vorschlag im Blatt). Hersteller und Typ zusammen sind eindeutig.",
            json!({ "maker": { "type": "string" }, "typ": { "type": "string" }, "set": set.clone() }),
            &["typ"],
        ));
        v.push(tool(
            "edit_article",
            "Ändert Felder eines Artikels (Preis, Bezeichnung, Artikelnummer, Lieferant, Status …) und schreibt gleich. Ein Artikel der Artikeldaten wird dabei in den Katalog übernommen.",
            json!({ "id": { "type": "string", "description": "'id' aus search_article_master, sonst der Typ" }, "set": set }),
            &["id", "set"],
        ));
        v.push(tool(
            "delete_articles",
            "Löscht Artikel aus dem Artikelstamm. Artikel, die im offenen Projekt verwendet werden, werden nur abgekündigt. Nur, wenn der Nutzer das Löschen ausdrücklich verlangt; nenne vorher, was gelöscht wird.",
            json!({ "ids": { "type": "array", "minItems": 1, "items": { "type": "string" }, "description": "'id' aus search_article_master" } }),
            &["ids"],
        ));
        v.push(tool(
            "take_project_articles",
            "Übernimmt die Typen der Geräte im offenen Projekt, die der Artikelstamm noch nicht kennt, als Artikel (mit dem, was die Artikeldaten wissen).",
            json!({}),
            &[],
        ));
        v.push(tool(
            "set_list_cells",
            "Setzt in Zeilen einer Liste einen Wert, wie im Reiter Listen: 'typ' (Artikel: Geräteliste, Stückliste mit allen Geräten des Typs, Klemmenplan), 'bezeichnung' (Geräteliste) oder 'klemme' (Klemmennummer im Klemmenplan). Alle Geräte aus 'syms' bekommen denselben Wert; die Listenblätter folgen. Geht in den Vorschlag.",
            json!({
                "field": { "type": "string", "enum": ["typ", "bezeichnung", "klemme"] },
                "syms": { "type": "array", "minItems": 1, "items": { "type": "integer" }, "description": "'syms' der Zeilen aus read_list" },
                "value": { "type": "string" }
            }),
            &["field", "syms", "value"],
        ));
        v.push(tool(
            "add_list_sheets",
            "Legt ein Listenblatt an ('kind': inhalt, stueck, klemmen, kabel; mit Vorlage der Firma) oder hängt mit 'fill': true Blätter an, bis die Zeilen aller Listen reichen (read_list ohne 'kind' zeigt, wo sie fehlen). Geht in den Vorschlag.",
            json!({
                "kind": { "type": "string" },
                "fill": { "type": "boolean" },
                "page": { "type": "integer", "description": "Blattnummer; fehlt = nächste freie" },
                "title": { "type": "string" }
            }),
            &[],
        ));
        v.push(tool(
            "export_lists",
            "Gibt Listen als Excel-Datei aus, jede Art ein Arbeitsblatt ('kinds' wie bei read_list). Überschreibt nie.",
            json!({ "kinds": { "type": "array", "minItems": 1, "items": { "type": "string" } }, "to": { "type": "string", "description": "ganzer Pfad der neuen .xlsx-Datei" } }),
            &["kinds", "to"],
        ));
        v.push(tool(
            "import_price_list",
            "Übernimmt eine Preisliste in den Artikelstamm, mit denselben Angaben wie die letzte preview_price_list. Neue Artikel werden angelegt, vorhandene ergänzt (neuer Preis mit Preisstand); leere Zellen löschen nie etwas. Schreibt gleich (kein Vorschlag im Blatt). Die Zuordnung der Spalten gilt beim nächsten Mal für dieselbe Kopfzeile.",
            price_list_props(),
            &["file"],
        ));
        v.push(tool(
            "export_articles",
            "Gibt Artikel des Katalogs aus: Endung von 'to' .xlsx (Excel), .csv oder .xml (BMEcat). Ohne 'ids' alle. Überschreibt nie.",
            json!({ "to": { "type": "string", "description": "ganzer Pfad der neuen Datei" }, "ids": { "type": "array", "items": { "type": "string" } } }),
            &["to"],
        ));
    }
    if p.draw || p.tag {
        v.push(tool(
            "run_command",
            &super::commands::tool_description(p.draw),
            json!({
                "id": { "type": "string", "enum": super::commands::allowed_for(p.draw).iter().map(|(k, _)| *k).collect::<Vec<_>>() },
                "arg": { "type": "string", "description": "Argument des Befehls (siehe Liste), leer wenn keines" },
                "handles": { "type": "array", "items": { "type": "integer" }, "description": "Auswahl vor dem Befehl (Handles aus get_page)" }
            }),
            &["id"],
        ));
        v.push(tool(
            "set_device_tag",
            "Setzt das Kennzeichen eines Geräts (auch vorhandener Geräte, Handle aus get_page).",
            json!({ "handle": { "type": "integer" }, "tag": { "type": "string" } }),
            &["handle", "tag"],
        ));
    }
    v
}

/// Eingabe von `preview_price_list` und `import_price_list` (gleich, damit die Vorschau genau das zeigt, was übernommen wird).
fn price_list_props() -> Value {
    json!({
        "file": { "type": "string", "description": "ganzer Pfad der Preisliste" },
        "sheet": { "type": "integer", "description": "Tabellenblatt, 0 = erstes" },
        "header_row": { "type": "integer", "description": "Zeile mit den Spaltentiteln (0-basiert im Blatt); fehlt = geraten" },
        "columns": { "type": "object", "description": "Spaltennummer ('col') → Bedeutung ('key' aus meanings, z. B. hersteller, typ, artikelnr, bezeichnung, preis, lieferant, skip). Fehlt = gemerkte oder nach Titel geratene Zuordnung" },
        "price_date": { "type": "string", "description": "Stand der Preise, z. B. 2027-01-15; fehlt = Datum der Datei" },
        "default_code": { "type": "string", "description": "Aggregattyp (AKS-Code) für Zeilen ohne eigenen; meist leer" },
        "skip_rows": { "type": "array", "items": { "type": "integer" }, "description": "Zeilen ('row' der Vorschau), die nicht übernommen werden" }
    })
}
