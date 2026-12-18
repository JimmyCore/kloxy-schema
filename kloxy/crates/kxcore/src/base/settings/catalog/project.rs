//! The settings of a project: the tag rule, the revisions, the PLC assignment and the profile of the norm checks. A
//! project keeps them in its own files; the company may give the norm checks and the PLC assignment a start value.

use super::super::cx::Cx;
use super::super::def::{Area, Kind, Level, Meta, Placeholder, Scope};
use super::super::setting::{CompanyField, ProjectField, Setting};
use super::opt;
use crate::check::norm_rules::{default_colour_rules, default_cover_words, default_document_order, default_required_documents, default_title_block_fields, ColourRule};
use crate::commands::tag_command;
use crate::workspace::Workspace;
use kxdocs::revisions::RevSettings;
use kxproject::bus::BusRules;
use kxsdk::api::standard::sheet_structure::SheetStructure;
use kxsdk::api::wiring::kits::{default_rail_sets, RailSet};

const PROJECT_ONLY: &[Scope] = &[Scope::Project];

// ------------------------------------------------------------------------------------------------------------ tag rule

pub static TAGS_RULE: Setting<String> = Setting {
    meta: Meta::firm("tags.rule", Area::Tagging, Level::Basis, "Kennzeichnung", "Kennzeichen nach Blatt und Pfad (101M2) oder fortlaufend")
        .scopes(PROJECT_ONLY)
        .unlockable()
        .touches(super::super::def::Touch::Tags)
        .synonyms(&["BMK", "Kennzeichen", "nach Pfad", "fortlaufend", "Nummerierung"])
        .words(&["kennzeichnung"]),
    kind: Kind::Choice { options: &[opt("pfad", "Nach Blatt und Pfad"), opt("nummer", "Fortlaufend")] },
    default: || "nummer".into(),
    user: None,
    company: None,
    project: Some(ProjectField::Doc {
        get: |d| d.is_open().then(|| if d.tag_rule_on() { "pfad".to_string() } else { "nummer".to_string() }),
        set: |w, v| tag_command(w, v.as_deref().unwrap_or("nummer")),
    }),
};

// ------------------------------------------------------------------------------------------------------- plant codes

pub static PLANTS_CODE_SCOPE: Setting<String> = Setting {
    meta: Meta::firm(
        "plants.code_scope",
        Area::Tagging,
        Level::Basis,
        "Anlagenkennzeichen eindeutig",
        "Ein Anlagenkennzeichen wie =H12 gilt je Schema (ein anderes Schema des Projekts darf es auch haben) oder im ganzen Projekt",
    )
    .unlockable()
    .synonyms(&["Anlage", "Anlagenkennzeichen", "=H12", "eindeutig", "doppelt"]),
    kind: Kind::Choice { options: &[opt("schema", "Je Schema"), opt("projekt", "Im ganzen Projekt")] },
    default: || kxproject::PlantScope::Schematic.code().into(),
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Doc { get: |d| d.project.as_ref().map(|l| l.project.head().plant_scope.code().to_string()), set: |w, v| w.set_plant_scope(v.as_deref()) }),
};

pub static GENERATION_BACNET_FIRST: Setting<usize> = Setting {
    meta: Meta::firm(
        "generation.bacnet_first",
        Area::Automation,
        Level::Experte,
        "Erste BACnet-Instanz",
        "Beim Ableiten bekommt jeder Datenpunkt ein BACnet-Objekt; die Instanzen zählen je Objektart ab dieser Zahl. 0: keine BACnet-Objekte ableiten",
    )
    .section("Ableiten")
    .unlockable()
    .synonyms(&["BACnet", "Instanz", "Objekt", "Gebäudeleittechnik"]),
    kind: Kind::Number { min: 0.0, max: 4194302.0, presets: &[0.0, 1.0, 1000.0], automatic: None },
    default: || 0,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

pub static GENERATION_SHEET_STRUCTURE: Setting<SheetStructure> = Setting {
    meta: Meta::firm(
        "generation.sheet_structure",
        Area::Automation,
        Level::Experte,
        "Blattstruktur",
        "Welche Blätter ein Projekt hat, in welcher Reihenfolge und unter welchen Nummern, welcher Teil eines Bausteins auf welches Blatt kommt und wo auf dem Blatt der nächste Stromkreis steht",
    )
    .section("Generator")
    .unlockable()
    .synonyms(&["Blätter", "Reihenfolge", "Blattnummern", "Deckblatt", "Pfade", "Aufbau"]),
    kind: Kind::Record { name: "sheet_structure" },
    default: SheetStructure::default,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

pub static GENERATION_BUS_RULES: Setting<BusRules> = Setting {
    meta: Meta::firm(
        "generation.bus_rules",
        Area::Automation,
        Level::Experte,
        "Grenzen der Busarten",
        "Je Busart: Geräte je Segment, Adressbereich, grösste Länge, Abschluss an beiden Enden und die Speisung. Daran prüft das Programm die Segmente und vergibt die Adressen",
    )
    .section("Busse")
    .unlockable()
    .synonyms(&["Modbus", "MP-Bus", "M-Bus", "KNX", "DALI", "Adresse", "Segment", "Abschluss", "Länge"]),
    kind: Kind::Record { name: "bus_rules" },
    default: BusRules::default,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

pub static TAGS_PATTERN: Setting<String> = Setting {
    meta: Meta::firm("tags.pattern", Area::Tagging, Level::Basis, "Muster der Kennzeichen", "Aufbau eines Kennzeichens nach Pfad, mit {blatt}, {bk} und {pfad}")
        .scopes(PROJECT_ONLY)
        .unlockable()
        .touches(super::super::def::Touch::Tags)
        .synonyms(&["Muster", "Pattern", "Kennzeichnung", "101M2"]),
    kind: Kind::Pattern {
        placeholders: &[
            Placeholder { token: "{blatt}", label: "Blattnummer", sample: "101" },
            Placeholder { token: "{bk}", label: "Kennbuchstabe", sample: "M" },
            Placeholder { token: "{pfad}", label: "Pfad", sample: "2" },
        ],
    },
    default: || kxmodel::pathtags::DEFAULT_PATTERN.to_string(),
    user: None,
    company: None,
    project: Some(ProjectField::Doc { get: |d| d.is_open().then(|| d.tag_pattern()), set: |w, v| tag_command(w, &format!("muster={}", v.unwrap_or_default())) }),
};

pub static TAGS_REORDER: Setting<bool> = Setting {
    meta: Meta::firm("tags.reorder", Area::Tagging, Level::Experte, "Index neu ordnen", "Je Pfad .1, .2 in Lesereihenfolge, statt passende Kennzeichen zu behalten")
        .scopes(PROJECT_ONLY)
        .unlockable()
        .touches(super::super::def::Touch::Tags)
        .synonyms(&["Index", "stabil"]),
    kind: Kind::Switch,
    default: || false,
    user: None,
    company: None,
    project: Some(ProjectField::Doc { get: |d| d.is_open().then(|| d.tag_options().reorder), set: |w, v| tag_command(w, if v.unwrap_or(false) { "index=neu" } else { "index=stabil" }) }),
};

pub static TAGS_SPLIT_STRIPS: Setting<bool> = Setting {
    meta: Meta::firm("tags.split_strips", Area::Tagging, Level::Experte, "Klemmenleisten nach Pfad teilen", "Abgesetzte Klemmen in einem anderen Pfad werden eine eigene Leiste")
        .scopes(PROJECT_ONLY)
        .unlockable()
        .touches(super::super::def::Touch::Tags)
        .synonyms(&["Leisten", "Klemmenleiste"]),
    kind: Kind::Switch,
    default: || false,
    user: None,
    company: None,
    project: Some(ProjectField::Doc { get: |d| d.is_open().then(|| d.tag_options().split_strips), set: |w, v| tag_command(w, if v.unwrap_or(false) { "leisten=aufteilen" } else { "leisten=ganz" }) }),
};

pub static TAGS_RUNNING_CABLES: Setting<bool> = Setting {
    meta: Meta::firm("tags.running_cables", Area::Tagging, Level::Experte, "Kabel fortlaufend", "Kabel behalten laufende Nummern, statt nach Pfad wie die Geräte")
        .scopes(PROJECT_ONLY)
        .unlockable()
        .touches(super::super::def::Touch::Tags)
        .synonyms(&["Kabelnummer", "Kabel"]),
    kind: Kind::Switch,
    default: || false,
    user: None,
    company: None,
    project: Some(ProjectField::Doc { get: |d| d.is_open().then(|| !d.tag_options().cables), set: |w, v| tag_command(w, if v.unwrap_or(false) { "kabel=fortlaufend" } else { "kabel=pfad" }) }),
};

// ------------------------------------------------------------------------------------------------ header of an EWF project

/// The settings of the project header (an EWF project) or its record (a kloxy project): `None` for a single sheet.
fn header_of(d: &crate::workspace::Document) -> Option<kxdocs::project::ProjectSettings> {
    d.has_project().then(|| d.project_settings())
}

pub static PROJECT_NORM: Setting<String> = Setting {
    meta: Meta::firm("project.norm", Area::General, Level::Basis, "Norm des Projekts", "Die Norm, nach der das Projekt aufgebaut ist, wie sie im Schriftfeld steht")
        .section("Projekt")
        .scopes(PROJECT_ONLY)
        .unlockable()
        .synonyms(&["Standard", "DIN", "EN 61346"]),
    kind: Kind::Text,
    default: String::new,
    user: None,
    company: None,
    project: Some(ProjectField::Doc { get: |d| header_of(d).map(|h| h.norm), set: |w, v| w.project_header_set("norm", &v.unwrap_or_default()) }),
};

pub static PROJECT_TAG_FORMAT: Setting<String> = Setting {
    meta: Meta::firm(
        "project.tag_format",
        Area::Tagging,
        Level::Experte,
        "Kennzeichenformat im Kopf",
        "Der Eintrag des Projektkopfs für die Nummerierung der Kennzeichen (fortlaufend, je Anlage, nach Pfad)",
    )
    .scopes(PROJECT_ONLY)
    .unlockable()
    .touches(super::super::def::Touch::Tags)
    .synonyms(&["bmk", "knn", "nrm", "Kennzeichenformat"]),
    kind: Kind::Text,
    default: || "knn_pre_anl_upr_din".into(),
    user: None,
    company: None,
    project: Some(ProjectField::Doc { get: |d| header_of(d).map(|h| h.tag_format), set: |w, v| w.project_header_set("kennzeichen", &v.unwrap_or_else(|| "knn_pre_anl_upr_din".into())) }),
};

pub static PROJECT_MAX_SHEET: Setting<u32> = Setting {
    meta: Meta::firm("project.max_sheet", Area::General, Level::Experte, "Höchste Blattnummer", "Die grösste Nummer, die ein Blatt des Projekts haben darf")
        .section("Projekt")
        .scopes(PROJECT_ONLY)
        .unlockable()
        .synonyms(&["Blattzahl", "Seitenzahl"]),
    kind: Kind::Number { min: 1.0, max: 9999.0, presets: &[99.0, 999.0, 9999.0], automatic: None },
    default: || 999,
    user: None,
    company: None,
    project: Some(ProjectField::Doc {
        get: |d| header_of(d).and_then(|h| u32::try_from(h.max_pages).ok()).filter(|n| *n > 0),
        set: |w, v| w.project_header_set("blattzahl", &v.unwrap_or(999).to_string()),
    }),
};

pub static PROJECT_VIEW_OPTIONS: Setting<Vec<String>> = Setting {
    meta: Meta::firm("project.view_options", Area::Display, Level::Experte, "Ansichtsoptionen des Projekts", "Optionen der Ansicht im Projektkopf: snap, grid, lines, trace, color, frame, memos")
        .scopes(PROJECT_ONLY)
        .unlockable()
        .synonyms(&["Optionen", "Ansicht"]),
    kind: Kind::List,
    default: Vec::new,
    user: None,
    company: None,
    project: Some(ProjectField::Doc { get: |d| header_of(d).map(|h| h.options), set: |w, v| w.project_header_set("optionen", &v.unwrap_or_default().join(" ")) }),
};

pub static PROJECT_HIDE: Setting<String> = Setting {
    meta: Meta::firm("project.hide", Area::Display, Level::Experte, "Ausgeblendete Elemente", "Der Eintrag des Projektkopfs für ausgeblendete Elemente").scopes(PROJECT_ONLY).unlockable(),
    kind: Kind::Text,
    default: String::new,
    user: None,
    company: None,
    project: Some(ProjectField::Doc { get: |d| header_of(d).map(|h| h.hide), set: |w, v| w.project_header_set("hide", &v.unwrap_or_default()) }),
};

// ------------------------------------------------------------------------------------------------------------ revisions

/// Changes the revision settings of the open project and saves them.
fn change_revisions(w: &mut Workspace, f: impl FnOnce(&mut RevSettings)) -> Result<String, String> {
    let mut settings = w.doc.revisions().settings;
    f(&mut settings);
    w.doc.rev_settings_set(settings).map(|o| o.message)
}

/// A field of the revision settings of the project, once revision management runs.
macro_rules! revision_field {
    ($f:ident) => {
        Some(ProjectField::Doc {
            get: |d| {
                let r = d.revisions();
                r.tracking.then(|| r.settings.$f.clone())
            },
            set: |w, v| change_revisions(w, |s| s.$f = v.unwrap_or_else(|| RevSettings::default().$f)),
        })
    };
}

pub static REVISIONS_SCHEME: Setting<String> = Setting {
    meta: Meta::firm("revisions.scheme", Area::Revisions, Level::Basis, "Revisionsindex", "Buchstaben (A, B, C), Zahlen (01, 02) oder eine eigene Liste").section("Index").unlockable().synonyms(&[
        "Index",
        "Änderungsindex",
        "Revision",
    ]),
    kind: Kind::Choice { options: &[opt("letters", "Buchstaben"), opt("numbers", "Zahlen"), opt("list", "Eigene Liste")] },
    default: || RevSettings::default().scheme,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(scheme),
};

pub static REVISIONS_WIDTH: Setting<usize> = Setting {
    meta: Meta::firm("revisions.width", Area::Revisions, Level::Experte, "Stellen des Zahlenindex", "Wie viele Stellen der Index mit Zahlen hat").section("Index").unlockable(),
    kind: Kind::Number { min: 1.0, max: 6.0, presets: &[2.0, 3.0], automatic: None },
    default: || RevSettings::default().width,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(width),
};

pub static REVISIONS_LIST: Setting<String> = Setting {
    meta: Meta::firm("revisions.list", Area::Revisions, Level::Experte, "Eigene Indexliste", "Die Indizes der eigenen Liste, durch Komma getrennt").section("Index").unlockable(),
    kind: Kind::Text,
    default: || RevSettings::default().list,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(list),
};

pub static REVISIONS_STATUSES: Setting<Vec<String>> = Setting {
    meta: Meta::firm("revisions.statuses", Area::Revisions, Level::Experte, "Stufen einer Revision", "Die letzte Stufe gibt frei")
        .section("Änderungsblatt und Schriftfeld")
        .unlockable()
        .synonyms(&["Status", "Freigabe"]),
    kind: Kind::List,
    default: || RevSettings::default().statuses,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(statuses),
};

pub static REVISIONS_BASE_INDEX: Setting<String> = Setting {
    meta: Meta::firm("revisions.base_index", Area::Revisions, Level::Experte, "Index des Ausgangsstands", "Der Index, bevor etwas freigegeben ist (`-`: nichts)").section("Index").unlockable(),
    kind: Kind::Text,
    default: || RevSettings::default().base_index,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(base_index),
};

pub static REVISIONS_INDEX_CHANGED_ONLY: Setting<bool> = Setting {
    meta: Meta::firm("revisions.index_changed_only", Area::Revisions, Level::Experte, "Nur geänderte Blätter bekommen den Index", "Sonst bekommen alle Blätter den neuen Index")
        .section("Index")
        .unlockable(),
    kind: Kind::Switch,
    default: || RevSettings::default().index_changed_only,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(index_changed_only),
};

pub static REVISIONS_SHEET_ENABLED: Setting<bool> = Setting {
    meta: Meta::firm("revisions.sheet_enabled", Area::Revisions, Level::Experte, "Änderungsblatt führen", "Ein Blatt mit der Liste der Änderungen im Projekt")
        .section("Änderungsblatt und Schriftfeld")
        .unlockable()
        .synonyms(&["Änderungsliste"]),
    kind: Kind::Switch,
    default: || RevSettings::default().sheet_enabled,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(sheet_enabled),
};

pub static REVISIONS_TITLE_BLOCK: Setting<bool> = Setting {
    meta: Meta::firm("revisions.title_block", Area::Revisions, Level::Experte, "Änderungen ins Schriftfeld", "Die Zeilen Änderung, Datum und Visum des Schriftfelds ausfüllen")
        .section("Änderungsblatt und Schriftfeld")
        .unlockable()
        .synonyms(&["Schriftfeld", "Visum"]),
    kind: Kind::Switch,
    default: || RevSettings::default().title_block,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(title_block),
};

pub static REVISIONS_CLOUDS: Setting<bool> = Setting {
    meta: Meta::firm("revisions.clouds", Area::Revisions, Level::Experte, "Revisionswolken", "Beim Freigeben Wolken um die Änderungen zeichnen")
        .section("Änderungsblatt und Schriftfeld")
        .unlockable()
        .synonyms(&["Wolke", "Markierung"]),
    kind: Kind::Switch,
    default: || RevSettings::default().clouds,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(clouds),
};

pub static REVISIONS_SHEET_TITLE: Setting<String> = Setting {
    meta: Meta::firm("revisions.sheet_title", Area::Revisions, Level::Experte, "Titel des Änderungsblatts", "Der Titel, den das Änderungsblatt bekommt")
        .section("Änderungsblatt und Schriftfeld")
        .unlockable(),
    kind: Kind::Text,
    default: || RevSettings::default().sheet_title,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(sheet_title),
};

pub static REVISIONS_AUTHOR: Setting<String> = Setting {
    meta: Meta::firm("revisions.author", Area::Revisions, Level::Experte, "Name in den Revisionen", "Leer: der angemeldete Benutzer")
        .section("Änderungsblatt und Schriftfeld")
        .unlockable()
        .synonyms(&["Bearbeiter", "Visum"]),
    kind: Kind::Text,
    default: || RevSettings::default().author,
    user: None,
    company: Some(CompanyField::Own),
    project: revision_field!(author),
};

/// The settings a new revision management starts with: what the company set, else the program's.
pub fn revision_defaults() -> RevSettings {
    let cx = Cx::program();
    RevSettings {
        scheme: REVISIONS_SCHEME.resolve(&cx).value,
        width: REVISIONS_WIDTH.resolve(&cx).value,
        list: REVISIONS_LIST.resolve(&cx).value,
        statuses: REVISIONS_STATUSES.resolve(&cx).value,
        base_index: REVISIONS_BASE_INDEX.resolve(&cx).value,
        index_changed_only: REVISIONS_INDEX_CHANGED_ONLY.resolve(&cx).value,
        sheet_enabled: REVISIONS_SHEET_ENABLED.resolve(&cx).value,
        title_block: REVISIONS_TITLE_BLOCK.resolve(&cx).value,
        clouds: REVISIONS_CLOUDS.resolve(&cx).value,
        sheet_page: None,
        sheet_title: REVISIONS_SHEET_TITLE.resolve(&cx).value,
        author: REVISIONS_AUTHOR.resolve(&cx).value,
    }
}

// ------------------------------------------------------------------------------------------------------------ automation

pub static PLC_SPARE_CHANNELS: Setting<u8> = Setting {
    meta: Meta::firm("plc.spare_channels", Area::Automation, Level::Experte, "Freie Kanäle je Karte", "So viele Kanäle lässt die automatische Zuweisung auf jeder Karte frei")
        .section("SPS")
        .unit("Kanäle")
        .synonyms(&["Reserve", "Kanäle", "SPS", "Reservekanäle", "frei"])
        .words(&["reserve", "frei"]),
    kind: Kind::Number { min: 0.0, max: 32.0, presets: &[0.0, 1.0, 2.0, 4.0], automatic: None },
    default: || 0,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

pub static PLC_SET_CONFIG: Setting<bool> = Setting {
    meta: Meta::firm(
        "plc.set_config",
        Area::Automation,
        Level::Experte,
        "Kanalart bei der Zuweisung einstellen",
        "Die automatische Zuweisung stellt die Art des Kanals (Brücken, Konfiguration) selbst ein",
    )
    .section("SPS")
    .synonyms(&["Konfiguration", "Brücken", "SPS"]),
    kind: Kind::Switch,
    default: || true,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

// ------------------------------------------------------------------------------------------------------------ electrical

pub static ELECTRICAL_RAIL_SETS: Setting<Vec<RailSet>> = Setting {
    meta: Meta::firm(
        "electrical.rail_sets",
        Area::Electrical,
        Level::Experte,
        "Schienensätze",
        "Die Netze, die der Befehl Netz einfügt: Name und Potenziale von oben nach unten. Die Pakete (Abgänge) brauchen den ersten Satz mit L1, L2, L3, N und PE",
    )
    .synonyms(&["Netz", "Netzschienen", "Potenziale", "L1", "24 V", "Schienen"]),
    kind: Kind::Record { name: "rail_sets" },
    default: default_rail_sets,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

// ------------------------------------------------------------------------------------------------------------ norm checks

pub static NORM_CONDUCTOR_COLOURS: Setting<Vec<ColourRule>> = Setting {
    meta: Meta::firm(
        "norm.conductor_colours",
        Area::Checks,
        Level::Experte,
        "Farben der Leiter nach Potenzial",
        "Welche Farbe ein Leiter oder eine Kabelader je Potenzial haben muss (Voreinstellung IEC 60445)",
    )
    .section("Normprüfung")
    .synonyms(&["Aderfarben", "Leiterfarben", "Farbe", "60445", "EN 60204", "PE grüngelb"]),
    kind: Kind::Record { name: "conductor_colours" },
    default: default_colour_rules,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

pub static NORM_DOCUMENT_ORDER: Setting<Vec<Vec<String>>> = Setting {
    meta: Meta::firm(
        "norm.document_order",
        Area::Checks,
        Level::Experte,
        "Reihenfolge der Dokumentarten",
        "In welcher Reihenfolge die Dokumentarten im Projekt kommen; Arten einer Gruppe dürfen beliebig folgen",
    )
    .section("Normprüfung")
    .synonyms(&["Dokumente", "Deckblatt", "Inhaltsverzeichnis", "Reihenfolge der Blätter", "61355"]),
    kind: Kind::Record { name: "document_order" },
    default: default_document_order,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

pub static NORM_REQUIRED_DOCUMENTS: Setting<Vec<String>> = Setting {
    meta: Meta::firm("norm.required_documents", Area::Checks, Level::Experte, "Pflichtdokumente", "Dokumentarten, die das Projekt haben muss").section("Normprüfung").synonyms(&[
        "Deckblatt",
        "Pflicht",
        "Dokumente",
    ]),
    kind: Kind::List,
    default: default_required_documents,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

pub static NORM_COVER_WORDS: Setting<Vec<String>> = Setting {
    meta: Meta::firm("norm.cover_words", Area::Checks, Level::Experte, "Wörter eines Deckblatts", "Ein Blatt ohne Zeichnung gilt als Deckblatt, wenn sein Titel eines dieser Wörter enthält")
        .section("Normprüfung")
        .synonyms(&["Deckblatt", "Titelblatt"]),
    kind: Kind::List,
    default: default_cover_words,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

pub static NORM_TITLE_BLOCK_FIELDS: Setting<Vec<String>> = Setting {
    meta: Meta::firm("norm.title_block_fields", Area::Checks, Level::Experte, "Felder des Schriftfelds", "Felder, die das Schriftfeld jedes Formulars nach ISO 7200 haben muss, ausgefüllt oder nicht")
        .section("Normprüfung")
        .synonyms(&["ISO 7200", "Schriftfeld", "Titelblock"]),
    kind: Kind::List,
    default: default_title_block_fields,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

pub static NORM_FREE_TITLE_FIELDS: Setting<Vec<String>> = Setting {
    meta: Meta::firm(
        "norm.free_title_fields",
        Area::Checks,
        Level::Experte,
        "Pflichtfelder im Schriftfeld",
        "Freie Felder des Schriftfelds, nach der Beschriftung daneben, die ausgefüllt sein müssen",
    )
    .section("Normprüfung")
    .synonyms(&["Schriftfeld", "Pflichtfeld", "Titelblock"]),
    kind: Kind::List,
    default: Vec::new,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};

pub static CHECKS_STRUCTURE_CLASSES: Setting<bool> = Setting {
    meta: Meta::firm("checks.structure_classes", Area::Checks, Level::Experte, "Klassenkennzeichen Gebäudetechnik", "Prüft den Aufbau der Klassenkennzeichen von Anlagen nach ISO 81346-12.")
        .synonyms(&["Gebäude", "81346", "Struktur"]),
    kind: Kind::Switch,
    default: || false,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};
